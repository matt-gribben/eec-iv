//! Expressions, operands and statements (`docs/plans/assembler.md` §3).

use super::lex::Tok;
use std::collections::HashMap;

/// Deepest expression nesting accepted (AGENTS.md: recursion limits in parsers).
pub const MAX_EXPR_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    And,
    Or,
    Xor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Num(i64),
    Sym(String),
    /// `.`: the address of the statement.
    Here,
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Lo(Box<Expr>),
    Hi(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    Undefined(String),
    DivideByZero,
    Overflow,
}

impl Expr {
    pub fn eval(&self, look: &dyn Fn(&str) -> Option<i64>, here: i64) -> Result<i64, EvalError> {
        use EvalError::*;
        Ok(match self {
            Expr::Num(v) => *v,
            Expr::Sym(s) => look(s).ok_or_else(|| Undefined(s.clone()))?,
            Expr::Here => here,
            Expr::Neg(e) => e.eval(look, here)?.checked_neg().ok_or(Overflow)?,
            Expr::Not(e) => !e.eval(look, here)?,
            Expr::Lo(e) => e.eval(look, here)? & 0xFF,
            Expr::Hi(e) => (e.eval(look, here)? >> 8) & 0xFF,
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(look, here)?, b.eval(look, here)?);
                match op {
                    BinOp::Add => a.checked_add(b).ok_or(Overflow)?,
                    BinOp::Sub => a.checked_sub(b).ok_or(Overflow)?,
                    BinOp::Mul => a.checked_mul(b).ok_or(Overflow)?,
                    BinOp::Div => a.checked_div(b).ok_or(if b == 0 { DivideByZero } else { Overflow })?,
                    BinOp::Rem => a.checked_rem(b).ok_or(if b == 0 { DivideByZero } else { Overflow })?,
                    BinOp::Shl => u32::try_from(b).ok().filter(|&s| s < 63).and_then(|s| a.checked_mul(1i64 << s)).ok_or(Overflow)?,
                    BinOp::Shr => u32::try_from(b).ok().filter(|&s| s < 64).map(|s| a >> s).ok_or(Overflow)?,
                    BinOp::And => a & b,
                    BinOp::Or => a | b,
                    BinOp::Xor => a ^ b,
                }
            }
        })
    }
}

/// How an indexed operand is encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Force {
    Auto,
    Short,
    Long,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operand {
    Reg(u8),
    Imm(Expr),
    Ind(u8),
    IndInc(u8),
    Idx(u8, Expr, Force),
    /// A bare value: a branch target, a count, a directive argument.
    Val(Expr),
    /// `B0`-`B7` in `jb`/`jnb`.
    Bit(u8),
    Str(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// An instruction; `mnem` empty is a ROMBANK prefix written on its own line.
    Instr { rombank: Option<Expr>, mnem: String, ops: Vec<Operand> },
    Equ(String, Expr),
    /// A directive (name lower-case, with its leading `.`).
    Dir { name: String, ops: Vec<Operand> },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stmt {
    pub labels: Vec<String>,
    pub body: Option<Body>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Expected { what: &'static str, found: String },
    TooDeep,
    /// An indirect or indexed register must be even (its low bit is the mode flag).
    OddPointer(u8),
}

/// `R<hex>`: a register number written as `eec-dis` prints it.
pub fn register_name(s: &str) -> Option<u8> {
    let h = s.strip_prefix(['R', 'r'])?;
    if h.is_empty() || h.len() > 2 {
        return None;
    }
    u8::from_str_radix(h, 16).ok()
}

fn bit_name(s: &str) -> Option<u8> {
    let b = s.strip_prefix(['B', 'b'])?;
    (b.len() == 1).then(|| b.parse::<u8>().ok()).flatten().filter(|&n| n < 8)
}

fn describe(t: Option<&Tok>) -> String {
    match t {
        None => "end of line".into(),
        Some(Tok::Ident(s)) => format!("`{s}`"),
        Some(Tok::Num(n)) => format!("`{n}`"),
        Some(Tok::Str(_)) => "a string".into(),
        Some(t) => format!("{t:?}"),
    }
}

struct P<'a> {
    t: &'a [Tok],
    i: usize,
    regs: &'a HashMap<String, u8>,
}

impl P<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.t.get(self.i + n)
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == Some(t) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, t: &Tok, what: &'static str) -> Result<(), ParseError> {
        if self.eat(t) {
            Ok(())
        } else {
            Err(self.expected(what))
        }
    }
    fn expected(&self, what: &'static str) -> ParseError {
        ParseError::Expected { what, found: describe(self.peek()) }
    }
    fn at_end(&self) -> bool {
        self.i >= self.t.len()
    }

    fn reg_of(&self, name: &str) -> Option<u8> {
        register_name(name).or_else(|| self.regs.get(name).copied())
    }

    fn register(&mut self) -> Result<u8, ParseError> {
        match self.peek() {
            Some(Tok::Ident(s)) => match self.reg_of(s) {
                Some(r) => {
                    self.i += 1;
                    Ok(r)
                }
                None => Err(self.expected("a register")),
            },
            _ => Err(self.expected("a register")),
        }
    }

    fn pointer(&mut self) -> Result<u8, ParseError> {
        let r = self.register()?;
        if r & 1 != 0 {
            return Err(ParseError::OddPointer(r));
        }
        Ok(r)
    }

    fn expr(&mut self) -> Result<Expr, ParseError> {
        self.binary(0, 0)
    }

    fn binary(&mut self, level: usize, depth: usize) -> Result<Expr, ParseError> {
        const LEVELS: [&[(Tok, BinOp)]; 6] = [
            &[(Tok::Pipe, BinOp::Or)],
            &[(Tok::Caret, BinOp::Xor)],
            &[(Tok::Amp, BinOp::And)],
            &[(Tok::Shl, BinOp::Shl), (Tok::Shr, BinOp::Shr)],
            &[(Tok::Plus, BinOp::Add), (Tok::Minus, BinOp::Sub)],
            &[(Tok::Star, BinOp::Mul), (Tok::Slash, BinOp::Div), (Tok::Percent, BinOp::Rem)],
        ];
        if depth > MAX_EXPR_DEPTH {
            return Err(ParseError::TooDeep);
        }
        if level == LEVELS.len() {
            return self.unary(depth);
        }
        let mut lhs = self.binary(level + 1, depth + 1)?;
        'outer: loop {
            for (t, op) in LEVELS[level] {
                if self.eat(t) {
                    let rhs = self.binary(level + 1, depth + 1)?;
                    lhs = Expr::Bin(*op, Box::new(lhs), Box::new(rhs));
                    continue 'outer;
                }
            }
            return Ok(lhs);
        }
    }

    fn unary(&mut self, depth: usize) -> Result<Expr, ParseError> {
        if depth > MAX_EXPR_DEPTH {
            return Err(ParseError::TooDeep);
        }
        if self.eat(&Tok::Minus) {
            return Ok(Expr::Neg(Box::new(self.unary(depth + 1)?)));
        }
        if self.eat(&Tok::Plus) {
            return self.unary(depth + 1);
        }
        if self.eat(&Tok::Tilde) {
            return Ok(Expr::Not(Box::new(self.unary(depth + 1)?)));
        }
        if self.eat(&Tok::LParen) {
            let e = self.binary(0, depth + 1)?;
            self.expect(&Tok::RParen, "`)`")?;
            return Ok(e);
        }
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.i += 1;
                Ok(Expr::Num(n))
            }
            Some(Tok::Ident(s)) if s == "." => {
                self.i += 1;
                Ok(Expr::Here)
            }
            Some(Tok::Ident(s)) => {
                let lower = s.to_ascii_lowercase();
                if (lower == "lo" || lower == "hi") && self.peek_at(1) == Some(&Tok::LParen) {
                    self.i += 2;
                    let e = Box::new(self.binary(0, depth + 1)?);
                    self.expect(&Tok::RParen, "`)`")?;
                    return Ok(if lower == "lo" { Expr::Lo(e) } else { Expr::Hi(e) });
                }
                if self.reg_of(&s).is_some() {
                    return Err(self.expected("a value (registers are not values)"));
                }
                self.i += 1;
                Ok(Expr::Sym(s))
            }
            _ => Err(self.expected("a value")),
        }
    }

    fn force(&mut self) -> Result<Force, ParseError> {
        if !self.eat(&Tok::Colon) {
            return Ok(Force::Auto);
        }
        let f = match self.peek() {
            Some(Tok::Ident(s)) => match s.to_ascii_lowercase().as_str() {
                "s" | "short" => Force::Short,
                "l" | "long" => Force::Long,
                _ => return Err(self.expected("`s` or `l`")),
            },
            _ => return Err(self.expected("`s` or `l`")),
        };
        self.i += 1;
        Ok(f)
    }

    fn operand(&mut self) -> Result<Operand, ParseError> {
        match self.peek().cloned() {
            Some(Tok::Hash) => {
                self.i += 1;
                Ok(Operand::Imm(self.expr()?))
            }
            Some(Tok::At) => {
                self.i += 1;
                Ok(Operand::Ind(self.pointer()?))
            }
            Some(Tok::LBrack) => {
                self.i += 1;
                let r = self.pointer()?;
                if self.eat(&Tok::RBrack) {
                    // `[Rx]+`: the `+` ends the operand.
                    if self.peek() == Some(&Tok::Plus) && matches!(self.peek_at(1), None | Some(Tok::Comma)) {
                        self.i += 1;
                        return Ok(Operand::IndInc(r));
                    }
                    return Ok(Operand::Ind(r));
                }
                if self.peek() == Some(&Tok::Plus) && self.peek_at(1) == Some(&Tok::Plus) && self.peek_at(2) == Some(&Tok::RBrack) {
                    self.i += 3;
                    return Ok(Operand::IndInc(r));
                }
                // `[Rx+e]` or `[Rx-e]`: a leading minus belongs to the displacement.
                if !matches!(self.peek(), Some(Tok::Plus | Tok::Minus)) {
                    return Err(self.expected("`]`, `++]`, `+` or `-`"));
                }
                self.eat(&Tok::Plus);
                let e = self.expr()?;
                self.expect(&Tok::RBrack, "`]`")?;
                Ok(Operand::Idx(r, e, self.force()?))
            }
            Some(Tok::Str(s)) => {
                self.i += 1;
                Ok(Operand::Str(s))
            }
            Some(Tok::Ident(s)) if self.reg_of(&s).is_some() => {
                self.i += 1;
                Ok(Operand::Reg(self.reg_of(&s).expect("checked")))
            }
            Some(Tok::Ident(s)) if bit_name(&s).is_some() => {
                self.i += 1;
                Ok(Operand::Bit(bit_name(&s).expect("checked")))
            }
            _ => {
                let e = self.expr()?;
                if self.eat(&Tok::LBrack) {
                    let r = self.pointer()?;
                    self.expect(&Tok::RBrack, "`]`")?;
                    return Ok(Operand::Idx(r, e, self.force()?));
                }
                Ok(Operand::Val(e))
            }
        }
    }

    fn operands(&mut self) -> Result<Vec<Operand>, ParseError> {
        let mut ops = Vec::new();
        if self.at_end() {
            return Ok(ops);
        }
        loop {
            ops.push(self.operand()?);
            if self.at_end() {
                return Ok(ops);
            }
            self.expect(&Tok::Comma, "`,` or end of line")?;
        }
    }
}

/// Parse one lexed line. `regs` holds the `.reg` names defined so far.
pub fn statement(t: &[Tok], regs: &HashMap<String, u8>) -> Result<Stmt, ParseError> {
    let mut p = P { t, i: 0, regs };
    let mut st = Stmt::default();
    // Labels: `name:` (any number).
    while let (Some(Tok::Ident(s)), Some(Tok::Colon)) = (p.peek(), p.peek_at(1)) {
        st.labels.push(s.clone());
        p.i += 2;
    }
    let Some(tok) = p.peek().cloned() else { return Ok(st) };
    let Tok::Ident(word) = tok else { return Err(p.expected("a mnemonic, directive or label")) };
    p.i += 1;
    if p.eat(&Tok::Eq) {
        let e = p.expr()?;
        if !p.at_end() {
            return Err(p.expected("end of line"));
        }
        st.body = Some(Body::Equ(word, e));
        return Ok(st);
    }
    let lower = word.to_ascii_lowercase();
    if lower.starts_with('.') {
        let ops = p.operands()?;
        st.body = Some(match (lower.as_str(), ops.as_slice()) {
            (".equ" | ".set", [Operand::Val(Expr::Sym(n)), Operand::Val(e)]) => Body::Equ(n.clone(), e.clone()),
            (".equ" | ".set", _) => return Err(ParseError::Expected { what: "`.equ name, value`", found: "other operands".into() }),
            _ => Body::Dir { name: lower, ops },
        });
        return Ok(st);
    }
    let mut rombank = None;
    let mut mnem = lower;
    if mnem == "rombank" {
        rombank = Some(p.expr()?);
        match p.peek().cloned() {
            None => {
                st.body = Some(Body::Instr { rombank, mnem: String::new(), ops: vec![] });
                return Ok(st);
            }
            Some(Tok::Ident(m)) => {
                p.i += 1;
                mnem = m.to_ascii_lowercase();
            }
            _ => return Err(p.expected("an instruction after `rombank n`")),
        }
    }
    let ops = p.operands()?;
    st.body = Some(Body::Instr { rombank, mnem, ops });
    Ok(st)
}

#[cfg(test)]
mod tests {
    use super::super::lex::lex;
    use super::*;

    fn op(s: &str) -> Operand {
        let regs = HashMap::from([("acc".to_string(), 0x30u8)]);
        match statement(&lex(&format!("x {s}")).unwrap(), &regs).unwrap().body {
            Some(Body::Instr { mut ops, .. }) => ops.remove(0),
            b => panic!("{b:?}"),
        }
    }

    #[test]
    fn operand_forms() {
        assert_eq!(op("R30"), Operand::Reg(0x30));
        assert_eq!(op("acc"), Operand::Reg(0x30));
        assert_eq!(op("#5"), Operand::Imm(Expr::Num(5)));
        assert_eq!(op("[R30]"), Operand::Ind(0x30));
        assert_eq!(op("@R30"), Operand::Ind(0x30));
        assert_eq!(op("[R30++]"), Operand::IndInc(0x30));
        assert_eq!(op("[R30]+"), Operand::IndInc(0x30));
        assert_eq!(op("[R30+4]:l"), Operand::Idx(0x30, Expr::Num(4), Force::Long));
        assert_eq!(op("[R30-4+2]").clone(), Operand::Idx(0x30, Expr::Bin(BinOp::Add, Box::new(Expr::Neg(Box::new(Expr::Num(4)))), Box::new(Expr::Num(2))), Force::Auto));
        assert_eq!(op("0x1234[R0]"), Operand::Idx(0, Expr::Num(0x1234), Force::Auto));
        assert_eq!(op("B3"), Operand::Bit(3));
        assert_eq!(op("label"), Operand::Val(Expr::Sym("label".into())));
    }

    #[test]
    fn eval_precedence() {
        let e = match op("1+2*3<<1") {
            Operand::Val(e) => e,
            o => panic!("{o:?}"),
        };
        assert_eq!(e.eval(&|_| None, 0), Ok(14));
    }

    #[test]
    fn odd_pointer_and_depth() {
        assert_eq!(statement(&lex("ldw R30,[R31]").unwrap(), &HashMap::new()), Err(ParseError::OddPointer(0x31)));
        let deep = format!("x {}1{}", "(".repeat(100), ")".repeat(100));
        assert_eq!(statement(&lex(&deep).unwrap(), &HashMap::new()), Err(ParseError::TooDeep));
    }
}
