//! The debugger (`docs/plans/analysis-workbench.md` Part 2, phase DBG1): breakpoints with
//! conditions, ignore counts and log points; watchpoints on memory; stops on peripheral and CPU
//! events; step over, step out and run to; the call stack; an expression language; and the last
//! writer of every RAM, register and SFR byte.
//!
//! It lives in the core so that every front end shares one implementation: the session (and so
//! `eec-bench` and the MCP server) and the UI's machine drive a [`Debugger`] around their own run
//! loops, calling [`Debugger::before`] before each instruction and [`Debugger::after`] after it.
//!
//! **The tap.** Data accesses are seen through a [`Tap`] on the bus ([`Bus::tap`]): every write
//! below 0x2000 records its writer (the instruction's address and the machine state), and an
//! access inside a watched range is kept as a hit until the debugger collects it after the
//! instruction. Instruction fetches do not go through the bus's read path, so they never hit a
//! watchpoint. With no tap installed each access costs one branch (A9L runs as fast as without
//! the debugger, measured 2026-11-22); with one, about 18 % more, so a front end installs it only
//! while something is armed or writes are tracked ([`Debugger::wants_tap`]). [`Cpu::step`] sets
//! [`Tap::pc`] before each instruction; the PC an interrupt entry pushes is written with `pc` set
//! to the vector's cell (0x2010-0x201E), so the stack bytes it writes name the interrupt.
//!
//! **Resume.** A run that starts where the machine came to rest after a debugger stop (a
//! breakpoint, a watchpoint, a finished step) executes that instruction rather than reporting
//! its breakpoint again; a breakpoint anywhere else, including the reset address of a fresh
//! machine, fires. This is the behaviour `ui/src/machine.rs` had, moved here.
//!
//! **Step over and step out** do not rely on return addresses, which inline arguments and
//! routines that drop their own return address make unreliable (A9L `Get_par` pops, advances and
//! re-pushes its return address; `Test_IO` returns to its caller's caller). Step over a call
//! stops after the first `ret` or `reti` that leaves the stack pointer at or above where it was
//! before the call; step out stops after the first one that leaves it above where it was when
//! the step began.
//!
//! 8061 only: the 8065 core does not set [`Tap::pc`].

use std::collections::BTreeMap;
use std::fmt;

use crate::cpu::{Cpu, Event};
use crate::ledger::{self, StrategyLedger};
use crate::periph::STATES_PER_SECOND;
use crate::program::Program;
use crate::tables::Width;

// ------------------------------------------------------------------------- the tap

/// The last writer is kept for 0x0000 up to here (exclusive): the zero register, SFRs, register
/// file, RAM and Keep-Alive Memory.
pub const TAP_RANGE: usize = 0x2000;
/// Hits kept per instruction (a `stw` to a watched word gives two).
const MAX_HITS: usize = 16;

/// A watched address range and the accesses that count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchRange {
    pub lo: u16,
    pub hi: u16,
    pub read: bool,
    pub write: bool,
    /// A write that changes the byte.
    pub change: bool,
}

/// One access to a watched byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    pub addr: u16,
    pub write: bool,
    /// The byte before and after (equal for a read).
    pub old: u8,
    pub new: u8,
    /// The instruction that made it.
    pub pc: u16,
}

/// The debugger's hook on the bus (see the module docs).
#[derive(Clone)]
pub struct Tap {
    /// The instruction now executing (set by `Cpu::step`).
    pub pc: u16,
    /// Per address below [`TAP_RANGE`]: (writer PC, machine state), `NEVER` before any write.
    writers: Box<[(u16, u64)]>,
    ranges: Vec<WatchRange>,
    reads: bool,
    /// Accesses to watched ranges since the debugger last collected them.
    pub hits: Vec<Access>,
    /// Data reads per address since the session last collected them (`track_reads`), or `None`.
    pub heat: Option<Box<[u32]>>,
}

const NEVER: u64 = u64::MAX;

impl Default for Tap {
    fn default() -> Tap {
        Tap::new()
    }
}

impl Tap {
    pub fn new() -> Tap {
        Tap { pc: 0, writers: vec![(0, NEVER); TAP_RANGE].into_boxed_slice(), ranges: Vec::new(), reads: false, hits: Vec::new(), heat: None }
    }

    /// Sets the watched ranges (replacing any).
    pub fn set_ranges(&mut self, ranges: Vec<WatchRange>) {
        self.reads = ranges.iter().any(|r| r.read);
        self.ranges = ranges;
        self.hits.clear();
    }

    pub fn ranges(&self) -> &[WatchRange] {
        &self.ranges
    }

    /// Whether any range is watched (writes then need the byte they replace).
    #[inline]
    pub fn watching(&self) -> bool {
        !self.ranges.is_empty()
    }

    #[inline]
    pub fn on_write(&mut self, addr: u16, old: u8, new: u8, states: u64) {
        if let Some(w) = self.writers.get_mut(addr as usize) {
            *w = (self.pc, states);
        }
        if !self.ranges.is_empty() {
            self.check(addr, true, old, new);
        }
    }

    #[inline]
    pub fn on_read(&mut self, addr: u16, value: u8) {
        if let Some(h) = self.heat.as_deref_mut() {
            let c = &mut h[addr as usize];
            *c = c.saturating_add(1);
        }
        if self.reads {
            self.check(addr, false, value, value);
        }
    }

    #[cold]
    fn check(&mut self, addr: u16, write: bool, old: u8, new: u8) {
        let hit = self.ranges.iter().any(|r| addr >= r.lo && addr <= r.hi && if write { r.write || (r.change && old != new) } else { r.read });
        if hit && self.hits.len() < MAX_HITS {
            self.hits.push(Access { addr, write, old, new, pc: self.pc });
        }
    }

    /// The last write to `addr`: (writer PC, machine state). `None` if nothing wrote it since the
    /// tap was installed, or the address is at or above [`TAP_RANGE`].
    pub fn last_writer(&self, addr: u16) -> Option<(u16, u64)> {
        self.writers.get(addr as usize).filter(|w| w.1 != NEVER).copied()
    }
}

// ------------------------------------------------------------------------- expressions

/// A memory read in an expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemKind {
    Byte,
    SByte,
    Word,
    SWord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Mul,
    Div,
    Rem,
    Add,
    Sub,
    Shl,
    Shr,
    BitAnd,
    BitXor,
    BitOr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

/// The parsed form of an [`Expr`].
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Num(f64),
    /// A register-file byte (`R30.b`) or word (`R30`).
    Reg { addr: u8, byte: bool },
    Pc,
    Sp,
    Psw,
    /// A PSW flag by name (`z`, `n`, `v`, `vt`, `c`, `st`, `i`).
    Flag(&'static str),
    /// Emulated seconds since the machine was built, and machine states.
    Time,
    States,
    Mem(MemKind, Box<Node>),
    /// A ledger RAM entry (scaled, or raw) or calibration scalar.
    Ram { id: String, raw: bool },
    Scalar { id: String, raw: bool },
    Unary(UnaryOp, Box<Node>),
    Bin(BinOp, Box<Node>, Box<Node>),
}

/// An expression over the machine (`docs/plans/analysis-workbench.md` §2.4), kept with its text.
///
/// - Numbers: `1500`, `0x29A`, `12.5`.
/// - Registers: `R30` (the word at 0x30), `R30.b` (the byte); `pc`, `sp`, `psw`, and flags
///   `psw.z`, `psw.n`, `psw.v`, `psw.vt`, `psw.c`, `psw.st`, `psw.i`.
/// - Memory: `byte[a]`, `sbyte[a]`, `word[a]`, `sword[a]` (side-effect-free reads).
/// - The strategy's ledger: `ram.<id>` in its units (`ram.saftot` in degrees), `ram.<id>.raw`;
///   `scalar.<id>` and `scalar.<id>.raw` for calibration scalars with an address.
/// - Time: `t` (emulated seconds since the machine was built), `states`.
/// - Operators, loosest first: `||`, `&&`, `== !=`, `< <= > >=`, `|`, `^`, `&`, `<< >>`,
///   `+ -`, `* / %`, unary `- ! ~`; parentheses. Values are numbers; a comparison is 1 or 0, and
///   a condition holds when its value is not 0. Bit operators work on the integer part.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub text: String,
    pub node: Node,
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(&'static str),
    LBracket,
    RBracket,
    LParen,
    RParen,
}

const OPS: &[&str] = &["||", "&&", "==", "!=", "<=", ">=", "<<", ">>", "<", ">", "|", "^", "&", "+", "-", "*", "/", "%", "!", "~"];

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            if c == '0' && b.get(i + 1).is_some_and(|&x| x == b'x' || x == b'X') {
                i += 2;
                while i < b.len() && (b[i] as char).is_ascii_hexdigit() {
                    i += 1;
                }
                let v = u64::from_str_radix(&s[start + 2..i], 16).map_err(|_| format!("bad hex number '{}'", &s[start..i]))?;
                out.push(Tok::Num(v as f64));
            } else {
                while i < b.len() && ((b[i] as char).is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                out.push(Tok::Num(s[start..i].parse().map_err(|_| format!("bad number '{}'", &s[start..i]))?));
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            out.push(Tok::Ident(s[start..i].to_string()));
        } else if c == '[' || c == ']' || c == '(' || c == ')' {
            out.push(match c {
                '[' => Tok::LBracket,
                ']' => Tok::RBracket,
                '(' => Tok::LParen,
                _ => Tok::RParen,
            });
            i += 1;
        } else if let Some(op) = OPS.iter().find(|op| s[i..].starts_with(**op)) {
            out.push(Tok::Op(op));
            i += op.len();
        } else {
            return Err(format!("unexpected '{c}'"));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

/// Binary operators by precedence level, loosest first.
const LEVELS: &[&[(&str, BinOp)]] = &[
    &[("||", BinOp::Or)],
    &[("&&", BinOp::And)],
    &[("==", BinOp::Eq), ("!=", BinOp::Ne)],
    &[("<", BinOp::Lt), ("<=", BinOp::Le), (">", BinOp::Gt), (">=", BinOp::Ge)],
    &[("|", BinOp::BitOr)],
    &[("^", BinOp::BitXor)],
    &[("&", BinOp::BitAnd)],
    &[("<<", BinOp::Shl), (">>", BinOp::Shr)],
    &[("+", BinOp::Add), ("-", BinOp::Sub)],
    &[("*", BinOp::Mul), ("/", BinOp::Div), ("%", BinOp::Rem)],
];

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn binary(&mut self, level: usize) -> Result<Node, String> {
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut lhs = self.binary(level + 1)?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(o)) => LEVELS[level].iter().find(|(s, _)| s == o).map(|&(_, b)| b),
                _ => None,
            };
            let Some(op) = op else { return Ok(lhs) };
            self.at += 1;
            let rhs = self.binary(level + 1)?;
            lhs = Node::Bin(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn unary(&mut self) -> Result<Node, String> {
        let op = match self.peek() {
            Some(Tok::Op("-")) => Some(UnaryOp::Neg),
            Some(Tok::Op("!")) => Some(UnaryOp::Not),
            Some(Tok::Op("~")) => Some(UnaryOp::BitNot),
            _ => None,
        };
        if let Some(op) = op {
            self.at += 1;
            return Ok(Node::Unary(op, Box::new(self.unary()?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Node, String> {
        match self.next() {
            Some(Tok::Num(v)) => Ok(Node::Num(v)),
            Some(Tok::LParen) => {
                let e = self.binary(0)?;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    _ => Err("missing ')'".into()),
                }
            }
            Some(Tok::Ident(name)) => {
                let mem = match name.as_str() {
                    "byte" => Some(MemKind::Byte),
                    "sbyte" => Some(MemKind::SByte),
                    "word" => Some(MemKind::Word),
                    "sword" => Some(MemKind::SWord),
                    _ => None,
                };
                if let Some(kind) = mem {
                    if self.next() != Some(Tok::LBracket) {
                        return Err(format!("'{name}' needs an address in brackets: {name}[...]"));
                    }
                    let a = self.binary(0)?;
                    if self.next() != Some(Tok::RBracket) {
                        return Err("missing ']'".into());
                    }
                    return Ok(Node::Mem(kind, Box::new(a)));
                }
                ident(&name)
            }
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("the expression ends too early".into()),
        }
    }
}

/// A name: a register, a special, or a ledger entry.
fn ident(name: &str) -> Result<Node, String> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "pc" => return Ok(Node::Pc),
        "sp" => return Ok(Node::Sp),
        "psw" => return Ok(Node::Psw),
        "t" => return Ok(Node::Time),
        "states" => return Ok(Node::States),
        _ => {}
    }
    if let Some(flag) = lower.strip_prefix("psw.") {
        let f = ["z", "n", "v", "vt", "c", "st", "i"].into_iter().find(|f| *f == flag).ok_or_else(|| format!("no flag '{flag}' (z, n, v, vt, c, st, i)"))?;
        return Ok(Node::Flag(f));
    }
    // R30, Rf8, R30.b
    let (reg, byte) = match lower.strip_suffix(".b") {
        Some(r) => (r, true),
        None => (lower.as_str(), false),
    };
    if let Some(hexpart) = reg.strip_prefix('r') {
        if (1..=2).contains(&hexpart.len()) && hexpart.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(Node::Reg { addr: u8::from_str_radix(hexpart, 16).unwrap(), byte });
        }
    }
    let ledger_name = |prefix: &str| -> Option<(String, bool)> {
        let rest = name.strip_prefix(prefix)?;
        match rest.strip_suffix(".raw") {
            Some(id) => Some((id.to_string(), true)),
            None => Some((rest.to_string(), false)),
        }
    };
    if let Some((id, raw)) = ledger_name("ram.") {
        return Ok(Node::Ram { id, raw });
    }
    if let Some((id, raw)) = ledger_name("scalar.") {
        return Ok(Node::Scalar { id, raw });
    }
    Err(format!("unknown name '{name}'"))
}

impl Expr {
    pub fn parse(text: &str) -> Result<Expr, String> {
        let toks = lex(text)?;
        if toks.is_empty() {
            return Err("the expression is empty".into());
        }
        let mut p = Parser { toks, at: 0 };
        let node = p.binary(0)?;
        if p.at < p.toks.len() {
            return Err(format!("unexpected {:?} after the expression", p.toks[p.at]));
        }
        Ok(Expr { text: text.trim().to_string(), node })
    }

    /// The value now, on `cpu`, with ledger names from `ledger`.
    pub fn eval(&self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Result<f64, String> {
        eval(&self.node, cpu, ledger)
    }

    /// Whether the condition holds (its value is not 0).
    pub fn holds(&self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Result<bool, String> {
        self.eval(cpu, ledger).map(|v| v != 0.0)
    }
}

fn eval(n: &Node, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Result<f64, String> {
    let bus = &cpu.bus;
    let addr = |e: &Node| -> Result<u16, String> { Ok(eval(e, cpu, ledger)? as i64 as u16) };
    let int = |v: f64| v as i64;
    let truth = |b: bool| if b { 1.0 } else { 0.0 };
    Ok(match n {
        Node::Num(v) => *v,
        Node::Reg { addr, byte: true } => bus.peek8(*addr as u16) as f64,
        Node::Reg { addr, byte: false } => bus.peek16(*addr as u16) as f64,
        Node::Pc => cpu.pc as f64,
        Node::Sp => cpu.sp() as f64,
        Node::Psw => cpu.f.psw() as f64,
        Node::Flag(f) => truth(match *f {
            "z" => cpu.f.z,
            "n" => cpu.f.n,
            "v" => cpu.f.v,
            "vt" => cpu.f.vt,
            "c" => cpu.f.c,
            "st" => cpu.f.st,
            _ => cpu.f.i,
        }),
        Node::Time => bus.periph.states as f64 / STATES_PER_SECOND as f64,
        Node::States => bus.periph.states as f64,
        Node::Mem(k, a) => {
            let a = addr(a)?;
            match k {
                MemKind::Byte => bus.peek8(a) as f64,
                MemKind::SByte => bus.peek8(a) as i8 as f64,
                MemKind::Word => bus.peek16(a) as f64,
                MemKind::SWord => bus.peek16(a) as i16 as f64,
            }
        }
        Node::Ram { id, raw } => {
            let e = ledger.and_then(|l| l.ram(id)).ok_or_else(|| format!("no RAM entry 'ram.{id}' in the strategy's ledger"))?;
            if *raw { e.read_raw(cpu) } else { ledger::read_ram(e, cpu) }
        }
        Node::Scalar { id, raw } => {
            let e = ledger.and_then(|l| l.scalars.iter().find(|s| s.id == *id)).ok_or_else(|| format!("no scalar 'scalar.{id}' in the strategy's ledger"))?;
            let a = e.addr.ok_or_else(|| format!("scalar.{id} has no address"))?;
            let v = match (e.width.unwrap_or(Width::Byte), e.signed) {
                (Width::Byte, false) => bus.peek8(a) as f64,
                (Width::Byte, true) => bus.peek8(a) as i8 as f64,
                (Width::Word, false) => bus.peek16(a) as f64,
                (Width::Word, true) => bus.peek16(a) as i16 as f64,
            };
            if *raw { v } else { v * e.scale.unwrap_or(1.0) }
        }
        Node::Unary(op, e) => {
            let v = eval(e, cpu, ledger)?;
            match op {
                UnaryOp::Neg => -v,
                UnaryOp::Not => truth(v == 0.0),
                UnaryOp::BitNot => !int(v) as f64,
            }
        }
        Node::Bin(op, a, b) => {
            let x = eval(a, cpu, ledger)?;
            // Short-circuit the logical operators.
            match op {
                BinOp::And if x == 0.0 => return Ok(0.0),
                BinOp::Or if x != 0.0 => return Ok(1.0),
                _ => {}
            }
            let y = eval(b, cpu, ledger)?;
            match op {
                BinOp::Mul => x * y,
                BinOp::Div => {
                    if y == 0.0 {
                        return Err("division by zero".into());
                    }
                    x / y
                }
                BinOp::Rem => {
                    if y == 0.0 {
                        return Err("division by zero".into());
                    }
                    x % y
                }
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Shl => (int(x) << (int(y) & 63)) as f64,
                BinOp::Shr => (int(x) >> (int(y) & 63)) as f64,
                BinOp::BitAnd => (int(x) & int(y)) as f64,
                BinOp::BitXor => (int(x) ^ int(y)) as f64,
                BinOp::BitOr => (int(x) | int(y)) as f64,
                BinOp::Lt => truth(x < y),
                BinOp::Le => truth(x <= y),
                BinOp::Gt => truth(x > y),
                BinOp::Ge => truth(x >= y),
                BinOp::Eq => truth(x == y),
                BinOp::Ne => truth(x != y),
                BinOp::And | BinOp::Or => truth(y != 0.0),
            }
        }
    })
}

/// Formats a number for a log line: an integer as an integer, otherwise up to 4 decimals.
pub fn show(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A log point's text: literal parts and `{expression}` parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub text: String,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Lit(String),
    Expr(Expr),
}

impl Template {
    /// `"saftot {ram.saftot} rpm {R30}"`: each `{...}` is an [`Expr`].
    pub fn parse(text: &str) -> Result<Template, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                parts.push(Part::Lit(rest[..open].to_string()));
            }
            let close = rest[open..].find('}').ok_or("a '{' with no '}' in the log text")? + open;
            parts.push(Part::Expr(Expr::parse(&rest[open + 1..close])?));
            rest = &rest[close + 1..];
        }
        if !rest.is_empty() {
            parts.push(Part::Lit(rest.to_string()));
        }
        Ok(Template { text: text.to_string(), parts })
    }

    pub fn render(&self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> String {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Lit(s) => s.clone(),
                Part::Expr(e) => e.eval(cpu, ledger).map_or_else(|err| format!("<{err}>"), show),
            })
            .collect()
    }

    fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.parts.iter().filter_map(|p| if let Part::Expr(e) = p { Some(e) } else { None })
    }
}

// ------------------------------------------------------------------------- the debugger

/// A breakpoint: stops before the instruction at `addr` executes.
#[derive(Clone, Debug, PartialEq)]
pub struct Breakpoint {
    pub addr: u16,
    /// Stops only when this holds (evaluated before the instruction).
    pub condition: Option<Expr>,
    /// A log point: writes this line to the debug log and does not stop.
    pub log: Option<Template>,
    /// Removed when it stops a run.
    pub temporary: bool,
    /// The first `ignore` passes (with the condition holding) do not stop.
    pub ignore: u64,
    /// Passes with the condition holding.
    pub hits: u64,
}

impl Breakpoint {
    pub fn at(addr: u16) -> Breakpoint {
        Breakpoint { addr, condition: None, log: None, temporary: false, ignore: 0, hits: 0 }
    }
}

/// What a watchpoint stops on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchOn {
    Read,
    Write,
    /// A write that changes a byte.
    Change,
    /// A read or a write.
    Access,
}

impl WatchOn {
    pub fn name(self) -> &'static str {
        match self {
            WatchOn::Read => "read",
            WatchOn::Write => "write",
            WatchOn::Change => "change",
            WatchOn::Access => "access",
        }
    }

    pub fn parse(s: &str) -> Option<WatchOn> {
        [WatchOn::Read, WatchOn::Write, WatchOn::Change, WatchOn::Access].into_iter().find(|w| w.name() == s)
    }

    fn range(self, lo: u16, hi: u16) -> WatchRange {
        let (read, write, change) = match self {
            WatchOn::Read => (true, false, false),
            WatchOn::Write => (false, true, false),
            WatchOn::Change => (false, false, true),
            WatchOn::Access => (true, true, false),
        };
        WatchRange { lo, hi, read, write, change }
    }

    fn matches(self, a: &Access) -> bool {
        match self {
            WatchOn::Read => !a.write,
            WatchOn::Write => a.write,
            WatchOn::Change => a.write && a.old != a.new,
            WatchOn::Access => true,
        }
    }
}

/// A watchpoint: stops after an instruction that accesses `lo..=hi` the way `on` says.
#[derive(Clone, Debug, PartialEq)]
pub struct Watchpoint {
    pub lo: u16,
    pub hi: u16,
    pub on: WatchOn,
    /// Stops only when this holds (evaluated after the instruction).
    pub condition: Option<Expr>,
    pub hits: u64,
}

/// Events that stop a run besides breakpoints and watchpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakOn {
    /// Breakpoints are checked at all (the UI's switch).
    pub breakpoints: bool,
    pub watchpoints: bool,
    pub illegal: bool,
    pub watchdog: bool,
    /// Interrupt vectors (bit n: vector n, cell 0x2010 + 2n) whose entry stops a run.
    pub interrupts: u8,
}

impl Default for BreakOn {
    fn default() -> Self {
        BreakOn { breakpoints: true, watchpoints: true, illegal: true, watchdog: true, interrupts: 0 }
    }
}

/// Why a run stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// PC reached a breakpoint (before the instruction executes).
    Breakpoint { addr: u16 },
    /// The instruction at `access.pc` accessed a watched byte.
    Watch { access: Access },
    /// An opcode the 8061 does not define; the CPU has moved past it.
    Illegal { addr: u16, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: u16 },
    /// An interrupt was entered after the instruction at `from`; PC is the handler.
    Interrupt { vector: u8, from: u16 },
    /// A step over or step out came back to its caller (PC is where it returned to).
    Returned,
    /// A run to an address reached it.
    Reached { addr: u16 },
    /// A condition could not be evaluated (stops so the problem is seen); the error is in
    /// [`Debugger::last_error`].
    ConditionError { addr: u16 },
    /// The module has no power (the key is Off or Acc, or VPWR browned out), so a step or an
    /// instruction-bounded run has nothing to execute. Set by the host, not the debugger.
    Unpowered,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Breakpoint { addr } => write!(f, "Breakpoint at {addr:04X}"),
            Stop::Watch { access } => {
                let what = if access.write { "Write" } else { "Read" };
                write!(f, "{what} of {:04X} at {:04X}", access.addr, access.pc)
            }
            Stop::Illegal { addr, op } => write!(f, "Illegal opcode {op:02X} at {addr:04X}"),
            Stop::WatchdogReset { at } => write!(f, "Watchdog reset at {at:04X}"),
            Stop::Interrupt { vector, from } => write!(f, "Interrupt {:04X} after {from:04X}", 0x2010 + 2 * *vector as u16),
            Stop::Returned => write!(f, "Returned"),
            Stop::Reached { addr } => write!(f, "Reached {addr:04X}"),
            Stop::ConditionError { addr } => write!(f, "Condition at {addr:04X} failed"),
            Stop::Unpowered => f.write_str("No power"),
        }
    }
}

impl Stop {
    /// The protocol name.
    pub fn kind(&self) -> &'static str {
        match self {
            Stop::Breakpoint { .. } => "breakpoint",
            Stop::Watch { .. } => "watchpoint",
            Stop::Illegal { .. } => "illegal",
            Stop::WatchdogReset { .. } => "watchdog",
            Stop::Interrupt { .. } => "interrupt",
            Stop::Returned => "returned",
            Stop::Reached { .. } => "reached",
            Stop::ConditionError { .. } => "condition_error",
            Stop::Unpowered => "unpowered",
        }
    }
}

/// What the current run is trying to reach, besides the standing stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goal {
    #[default]
    None,
    /// Step over: a `ret`/`reti` that leaves SP at or above `sp`.
    Over { sp: u16 },
    /// Step out: a `ret`/`reti` that leaves SP above `sp`.
    Out { sp: u16 },
    /// Run to an address (stops before it executes).
    To(u16),
}

/// A line a log point wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub addr: u16,
    pub states: u64,
    pub text: String,
}

/// Lines kept in the debug log (the oldest are dropped).
pub const MAX_LOG: usize = 1000;

/// Breakpoints, watchpoints and the run state around them (see the module docs).
#[derive(Clone)]
pub struct Debugger {
    bits: Box<[u64; 1024]>,
    breakpoints: BTreeMap<u16, Breakpoint>,
    watchpoints: Vec<Watchpoint>,
    pub break_on: BreakOn,
    /// PC the machine came to rest at after a debugger stop or a step (see the module docs).
    resume_pc: Option<u16>,
    /// Armed by [`Debugger::begin_run`] and [`Debugger::begin_step`]: the first instruction of
    /// the run skips the breakpoint check when PC equals this.
    skip_at: Option<u16>,
    goal: Goal,
    /// Lines written by log points, oldest first, and how many were dropped.
    pub log: Vec<LogLine>,
    pub log_dropped: u64,
    /// The watch ranges changed since [`Debugger::install`] last copied them to a tap.
    dirty: bool,
    /// The error of the last condition that could not be evaluated ([`Stop::ConditionError`]).
    pub last_error: Option<String>,
    /// Keep a tap on the machine (and so the last writer of every byte) even with nothing
    /// armed. A tap costs about 18 % of run speed on A9L (2026-11-22), so it is not on by
    /// default.
    pub track_writes: bool,
    /// Count data reads per address (`track_reads`, the read heat).
    pub track_reads: bool,
}

impl Default for Debugger {
    fn default() -> Self {
        Debugger {
            bits: Box::new([0; 1024]),
            breakpoints: BTreeMap::new(),
            watchpoints: Vec::new(),
            break_on: BreakOn::default(),
            resume_pc: None,
            skip_at: None,
            goal: Goal::None,
            log: Vec::new(),
            log_dropped: 0,
            dirty: true,
            last_error: None,
            track_writes: false,
            track_reads: false,
        }
    }
}

impl fmt::Debug for Debugger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Debugger").field("breakpoints", &self.breakpoints.len()).field("watchpoints", &self.watchpoints.len()).field("break_on", &self.break_on).finish()
    }
}

impl Debugger {
    pub fn new() -> Debugger {
        Debugger::default()
    }

    // ---- breakpoints

    /// How many breakpoints are set.
    pub fn breakpoint_count(&self) -> usize {
        self.breakpoints.len()
    }

    /// Whether a breakpoint is set at `addr` (one bit test).
    #[inline]
    pub fn has_breakpoint(&self, addr: u16) -> bool {
        self.bits[(addr >> 6) as usize] & (1 << (addr & 63)) != 0
    }

    /// Sets (or replaces) a breakpoint.
    pub fn set_breakpoint(&mut self, bp: Breakpoint) {
        self.bits[(bp.addr >> 6) as usize] |= 1 << (bp.addr & 63);
        self.breakpoints.insert(bp.addr, bp);
    }

    /// Removes the breakpoint at `addr`; returns whether there was one.
    pub fn remove_breakpoint(&mut self, addr: u16) -> bool {
        self.bits[(addr >> 6) as usize] &= !(1 << (addr & 63));
        self.breakpoints.remove(&addr).is_some()
    }

    /// Toggles a plain breakpoint at `addr`; returns whether one is now set.
    pub fn toggle_breakpoint(&mut self, addr: u16) -> bool {
        if self.remove_breakpoint(addr) {
            false
        } else {
            self.set_breakpoint(Breakpoint::at(addr));
            true
        }
    }

    pub fn clear_breakpoints(&mut self) {
        self.bits.fill(0);
        self.breakpoints.clear();
    }

    pub fn breakpoints(&self) -> impl Iterator<Item = &Breakpoint> {
        self.breakpoints.values()
    }

    pub fn breakpoint(&self, addr: u16) -> Option<&Breakpoint> {
        self.breakpoints.get(&addr)
    }

    // ---- watchpoints

    /// Adds a watchpoint (replacing one on the same range).
    pub fn set_watchpoint(&mut self, w: Watchpoint) {
        self.watchpoints.retain(|x| (x.lo, x.hi) != (w.lo, w.hi));
        self.watchpoints.push(w);
        self.watchpoints.sort_by_key(|w| (w.lo, w.hi));
        self.dirty = true;
    }

    /// Removes the watchpoints that start at `lo`; returns how many.
    pub fn remove_watchpoint(&mut self, lo: u16) -> usize {
        let n = self.watchpoints.len();
        self.watchpoints.retain(|w| w.lo != lo);
        self.dirty = true;
        n - self.watchpoints.len()
    }

    pub fn clear_watchpoints(&mut self) {
        self.watchpoints.clear();
        self.dirty = true;
    }

    pub fn watchpoints(&self) -> &[Watchpoint] {
        &self.watchpoints
    }

    /// Whether a run needs a tap: something is armed, or writes are tracked.
    pub fn wants_tap(&self) -> bool {
        self.track_writes || self.track_reads || self.armed()
    }

    /// Installs a tap on `cpu`'s bus if it has none, and copies the watch ranges to it when they
    /// changed (or the tap is new). Call before every run that [`Debugger::wants_tap`].
    pub fn install(&mut self, cpu: &mut Cpu) {
        let fresh = cpu.bus.tap.is_none();
        let tap = cpu.bus.tap.get_or_insert_with(|| Box::new(Tap::new()));
        if self.track_reads && tap.heat.is_none() {
            tap.heat = Some(vec![0; 0x10000].into_boxed_slice());
        }
        if fresh || self.dirty || tap.ranges().len() != self.watchpoints.len() {
            let ranges = if self.break_on.watchpoints { self.watchpoints.iter().map(|w| w.on.range(w.lo, w.hi)).collect() } else { Vec::new() };
            tap.set_ranges(ranges);
            self.dirty = false;
        }
    }

    /// Whether a run must check before and after every instruction (anything set can stop it).
    pub fn active(&self) -> bool {
        (self.break_on.breakpoints && !self.breakpoints.is_empty())
            || (self.break_on.watchpoints && !self.watchpoints.is_empty())
            || self.break_on.illegal
            || self.break_on.watchdog
            || self.break_on.interrupts != 0
            || self.goal != Goal::None
    }

    /// Whether anything besides the CPU events (illegal opcode, watchdog) can stop a run: the
    /// session runs with the debugger only then, so a plain `run` keeps its old behaviour.
    pub fn armed(&self) -> bool {
        (self.break_on.breakpoints && !self.breakpoints.is_empty()) || (self.break_on.watchpoints && !self.watchpoints.is_empty()) || self.break_on.interrupts != 0 || self.goal != Goal::None
    }

    // ---- runs

    /// The machine was rebuilt (load, reset, key cycle, restore): nothing to resume.
    pub fn machine_changed(&mut self) {
        self.resume_pc = None;
        self.skip_at = None;
        self.goal = Goal::None;
        self.dirty = true;
    }

    /// A run begins (the user pressed Run): resume where the machine came to rest, if it did.
    pub fn begin_run(&mut self) {
        self.skip_at = self.resume_pc;
    }

    /// A step begins at `pc`: the instruction there runs even on a breakpoint.
    pub fn begin_step(&mut self, pc: u16) {
        self.skip_at = Some(pc);
    }

    /// Sets what this run tries to reach (cleared when the run ends).
    pub fn set_goal(&mut self, goal: Goal) {
        self.goal = goal;
    }

    pub fn goal(&self) -> Goal {
        self.goal
    }

    /// Before the instruction at `cpu.pc` executes. `first`: the run's first instruction.
    pub fn before(&mut self, cpu: &Cpu, first: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        let pc = cpu.pc;
        if first {
            if let Some(s) = self.skip_at.take() {
                if s == pc {
                    return None;
                }
            }
        }
        if let Goal::To(a) = self.goal {
            if a == pc {
                return Some(Stop::Reached { addr: a });
            }
        }
        if !self.break_on.breakpoints || !self.has_breakpoint(pc) {
            return None;
        }
        self.check_breakpoint(cpu, ledger)
    }

    #[cold]
    fn check_breakpoint(&mut self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        let pc = cpu.pc;
        let bp = self.breakpoints.get_mut(&pc)?;
        if let Some(c) = &bp.condition {
            match c.holds(cpu, ledger) {
                Ok(true) => {}
                Ok(false) => return None,
                Err(error) => {
                    self.last_error = Some(error);
                    return Some(Stop::ConditionError { addr: pc });
                }
            }
        }
        bp.hits += 1;
        if bp.hits <= bp.ignore {
            return None;
        }
        if let Some(t) = &bp.log {
            let text = t.render(cpu, ledger);
            self.push_log(LogLine { addr: pc, states: cpu.bus.periph.states, text });
            return None;
        }
        if bp.temporary {
            self.remove_breakpoint(pc);
        }
        Some(Stop::Breakpoint { addr: pc })
    }

    fn push_log(&mut self, line: LogLine) {
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
            self.log_dropped += 1;
        }
        self.log.push(line);
    }

    /// After the instruction at `pc` executed and returned `event`. `returned`: it was a `ret` or
    /// `reti` ([`is_return`], read before it executed).
    pub fn after(&mut self, cpu: &mut Cpu, pc: u16, returned: bool, event: Event, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        // Watch hits first: they belong to the instruction just executed.
        let hits = match cpu.bus.tap.as_deref_mut() {
            Some(t) if !t.hits.is_empty() => std::mem::take(&mut t.hits),
            _ => Vec::new(),
        };
        let mut stop = None;
        for h in hits {
            if stop.is_some() {
                break;
            }
            let mut error = None;
            for w in self.watchpoints.iter_mut().filter(|w| h.addr >= w.lo && h.addr <= w.hi && w.on.matches(&h)) {
                let ok = match &w.condition {
                    None => Ok(true),
                    Some(c) => c.holds(cpu, ledger),
                };
                match ok {
                    Ok(true) => {
                        w.hits += 1;
                        stop = Some(Stop::Watch { access: h });
                        break;
                    }
                    Ok(false) => {}
                    Err(e) => {
                        error = Some(e);
                        stop = Some(Stop::ConditionError { addr: w.lo });
                        break;
                    }
                }
            }
            if error.is_some() {
                self.last_error = error;
            }
        }
        if stop.is_some() {
            return stop;
        }
        match event {
            Event::Illegal { addr, op } if self.break_on.illegal => return Some(Stop::Illegal { addr, op }),
            Event::WatchdogReset if self.break_on.watchdog => return Some(Stop::WatchdogReset { at: pc }),
            Event::Interrupt { bit, .. } if self.break_on.interrupts >> bit & 1 == 1 => return Some(Stop::Interrupt { vector: bit, from: pc }),
            _ => {}
        }
        match self.goal {
            Goal::Over { sp } if returned && cpu.sp() >= sp => Some(Stop::Returned),
            Goal::Out { sp } if returned && cpu.sp() > sp => Some(Stop::Returned),
            _ => None,
        }
    }

    /// A run ended after `ran` instructions with `stop`; `pc` is where the machine rests.
    /// `stepped`: the run was a step (a count of instructions) that ended without a stop.
    pub fn end(&mut self, ran: u64, stop: Option<&Stop>, pc: u16, stepped: bool) {
        self.skip_at = None;
        self.goal = Goal::None;
        if ran > 0 {
            self.resume_pc = None;
        }
        match stop {
            Some(Stop::Breakpoint { addr }) => self.resume_pc = Some(*addr),
            Some(Stop::Watch { .. } | Stop::Interrupt { .. } | Stop::Returned | Stop::Reached { .. } | Stop::ConditionError { .. }) => self.resume_pc = Some(pc),
            Some(Stop::Illegal { .. } | Stop::WatchdogReset { .. } | Stop::Unpowered) => {}
            None if stepped => self.resume_pc = Some(pc),
            None => {}
        }
    }

    /// Every expression a breakpoint or watchpoint uses, evaluated now: the first error, if any
    /// (so a bad name is reported when the point is set, not when it is reached).
    pub fn check_expressions(cpu: &Cpu, ledger: Option<&StrategyLedger>, condition: Option<&Expr>, log: Option<&Template>) -> Result<(), String> {
        for e in condition.into_iter().chain(log.into_iter().flat_map(|t| t.exprs())) {
            e.eval(cpu, ledger).map_err(|err| format!("{}: {err}", e.text))?;
        }
        Ok(())
    }
}

/// Whether the instruction at `pc` is `ret` or `reti` (8061 opcodes F0 and F1), from its opcode
/// alone.
#[inline]
pub fn is_return(cpu: &Cpu, pc: u16) -> bool {
    matches!(cpu.bus.peek8(pc), 0xF0 | 0xF1)
}

// ------------------------------------------------------------------------- call stack

/// One frame of the call stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The stack slot holding the return address.
    pub slot: u16,
    pub ret: u16,
    /// The call that pushed it (`None` for an address pushed as a constant).
    pub call: Option<u16>,
    /// The called entry.
    pub target: Option<u16>,
    /// The functions holding the call (or the pushed address), by entry.
    pub caller: Vec<u16>,
}

/// The call stack from SP upwards: every stack word that is the return address of a call the
/// program database lists, or an entry the code pushes as a return address, innermost first.
/// At most `depth` words are read. Other stack words (saved registers, an interrupted PC) are
/// skipped. INFERENCE: a data word equal to a return address would read as a frame.
pub fn call_stack(cpu: &Cpu, prog: &Program, depth: usize) -> Vec<Frame> {
    let mut v = Vec::new();
    let sp = cpu.sp();
    for k in 0..depth {
        let slot = sp.wrapping_add(2 * k as u16);
        if slot as usize >= TAP_RANGE {
            break;
        }
        let w = cpu.bus.peek16(slot);
        if let Some(c) = prog.call_returning_to(w) {
            v.push(Frame { slot, ret: w, call: Some(c.site), target: Some(c.target), caller: prog.functions_at(c.site).iter().map(|f| f.entry).collect() });
        } else if prog.function(w).is_some_and(|f| f.origins.contains(&crate::program::Origin::Pushed)) {
            v.push(Frame { slot, ret: w, call: None, target: None, caller: prog.functions_at(w).iter().map(|f| f.entry).collect() });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::Bus;

    /// A machine running `code` at 0x2000 (the rest FF), SP at 0x1F0.
    fn machine(code: &[u8]) -> Cpu {
        let mut rom = vec![0xFF; 0x8000];
        rom[..code.len()].copy_from_slice(code);
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let mut cpu = Cpu::new(bus);
        cpu.bus.write16(0x10, 0x1F0);
        cpu
    }

    /// Runs up to `max` instructions with `d`, as a front end would.
    fn run(cpu: &mut Cpu, d: &mut Debugger, max: u64) -> (u64, Option<Stop>) {
        d.install(cpu);
        let mut n = 0;
        let mut stop = None;
        while n < max {
            if let Some(s) = d.before(cpu, n == 0, None) {
                stop = Some(s);
                break;
            }
            let (pc, ret) = (cpu.pc, is_return(cpu, cpu.pc));
            let ev = cpu.step();
            n += 1;
            if let Some(s) = d.after(cpu, pc, ret, ev, None) {
                stop = Some(s);
                break;
            }
        }
        d.end(n, stop.as_ref(), cpu.pc, false);
        (n, stop)
    }

    /// 2000: nop; 2001: nop; 2002: sjmp 2000
    const SPIN: &[u8] = &[0xFF, 0xFF, 0x27, 0xFC];

    #[test]
    fn expressions_parse_and_evaluate() {
        let mut cpu = machine(SPIN);
        cpu.bus.write16(0x30, 0x1234);
        cpu.bus.write8(0x180, 0xFE);
        let v = |s: &str| Expr::parse(s).unwrap().eval(&cpu, None).unwrap();
        assert_eq!(v("R30"), 0x1234 as f64);
        assert_eq!(v("R30.b"), 0x34 as f64);
        assert_eq!(v("byte[0x180] + 1"), 255.0);
        assert_eq!(v("sbyte[0x180]"), -2.0);
        assert_eq!(v("word[0x30] == 0x1234 && R31.b == 0x12"), 1.0);
        assert_eq!(v("1 + 2 * 3"), 7.0);
        assert_eq!(v("(1 + 2) * 3"), 9.0);
        assert_eq!(v("-4 + 1"), -3.0);
        assert_eq!(v("!0 + ~0"), 0.0);
        assert_eq!(v("0x10 >> 2 | 1"), 5.0);
        assert_eq!(v("pc"), 0x2000 as f64);
        assert_eq!(v("sp"), 0x1F0 as f64);
        assert_eq!(v("1 < 2 || 1 / 0"), 1.0);
        assert!(Expr::parse("1 +").is_err());
        assert!(Expr::parse("byte 3").is_err());
        assert!(Expr::parse("rpm").is_err());
        assert!(Expr::parse("ram.rpm").unwrap().eval(&cpu, None).unwrap_err().contains("no RAM entry"));
        assert!(Expr::parse("1 / 0").unwrap().eval(&cpu, None).is_err());
    }

    #[test]
    fn breakpoints_stop_before_and_resume_once() {
        let mut cpu = machine(SPIN);
        let mut d = Debugger::new();
        d.toggle_breakpoint(0x2002);
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100), (2, Some(Stop::Breakpoint { addr: 0x2002 })));
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100), (3, Some(Stop::Breakpoint { addr: 0x2002 })));
        // Without begin_run the check fires at once.
        assert_eq!(run(&mut cpu, &mut d, 100), (0, Some(Stop::Breakpoint { addr: 0x2002 })));
    }

    #[test]
    fn conditions_ignore_counts_temporaries_and_log_points() {
        let mut cpu = machine(SPIN);
        let mut d = Debugger::new();
        d.set_breakpoint(Breakpoint { ignore: 2, ..Breakpoint::at(0x2001) });
        d.begin_run();
        // Passes 1 and 2 are ignored; the third stops (two loops of three instructions).
        assert_eq!(run(&mut cpu, &mut d, 100).0, 7);
        assert_eq!(d.breakpoint(0x2001).unwrap().hits, 3);
        d.clear_breakpoints();
        d.set_breakpoint(Breakpoint { condition: Some(Expr::parse("t > 1").unwrap()), ..Breakpoint::at(0x2000) });
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 1000).1, None, "the condition never holds this early");
        d.clear_breakpoints();
        d.set_breakpoint(Breakpoint { log: Some(Template::parse("pc={pc} sp {sp}").unwrap()), ..Breakpoint::at(0x2000) });
        run(&mut cpu, &mut d, 9);
        assert_eq!(d.log.len(), 3);
        assert_eq!(d.log[0].text, format!("pc={} sp {}", 0x2000, 0x1F0));
        d.clear_breakpoints();
        d.set_breakpoint(Breakpoint { temporary: true, ..Breakpoint::at(0x2002) });
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100).1, Some(Stop::Breakpoint { addr: 0x2002 }));
        assert!(!d.has_breakpoint(0x2002));
    }

    #[test]
    fn watchpoints_and_the_last_writer() {
        // 2000: ldb R30,#5; 2003: stb R30,[R0+180]; 2008: stb R30,[R0+180]; 200d: ldb R31,[R0+180];
        // 2012: sjmp 2012
        let code = [0xB1, 0x05, 0x30, 0xC7, 0x01, 0x80, 0x01, 0x30, 0xC7, 0x01, 0x80, 0x01, 0x30, 0xB3, 0x01, 0x80, 0x01, 0x31, 0x27, 0xFE];
        let mut cpu = machine(&code);
        cpu.bus.write8(0x180, 0);
        let mut d = Debugger::new();
        d.set_watchpoint(Watchpoint { lo: 0x180, hi: 0x180, on: WatchOn::Change, condition: None, hits: 0 });
        let (n, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!(n, 2);
        assert_eq!(stop, Some(Stop::Watch { access: Access { addr: 0x180, write: true, old: 0, new: 5, pc: 0x2003 } }));
        // The second store writes the same value: no change, no stop. The read stops a read watch.
        d.set_watchpoint(Watchpoint { lo: 0x180, hi: 0x180, on: WatchOn::Read, condition: None, hits: 0 });
        let (_, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!(stop, Some(Stop::Watch { access: Access { addr: 0x180, write: false, old: 5, new: 5, pc: 0x200D } }));
        let tap = cpu.bus.tap.as_deref().unwrap();
        assert_eq!(tap.last_writer(0x180).map(|w| w.0), Some(0x2008));
        assert_eq!(tap.last_writer(0x31).map(|w| w.0), Some(0x200D));
        assert_eq!(tap.last_writer(0x200), None);
    }

    #[test]
    fn step_over_and_out_follow_the_stack() {
        // 2000: call 2010; 2003: nop; 2004: sjmp 2004
        // 2010: call 2020; 2013: ret
        // 2020: nop; 2021: ret
        let mut code = vec![0xFF; 0x30];
        code[..6].copy_from_slice(&[0xEF, 0x0D, 0x00, 0xFF, 0x27, 0xFE]);
        code[0x10..0x14].copy_from_slice(&[0xEF, 0x0D, 0x00, 0xF0]);
        code[0x20..0x22].copy_from_slice(&[0xFF, 0xF0]);
        let mut cpu = machine(&code);
        let mut d = Debugger::new();
        d.break_on = BreakOn { illegal: false, watchdog: false, ..BreakOn::default() };
        // Step over the first call: runs 2010, 2020, 2021, 2013 and stops at 2003.
        d.begin_step(cpu.pc);
        d.set_goal(Goal::Over { sp: cpu.sp() });
        let (n, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!((n, stop, cpu.pc), (5, Some(Stop::Returned), 0x2003));
        // From inside the inner routine, step out returns to 2013.
        let mut cpu = machine(&code);
        let mut d = Debugger::new();
        d.set_goal(Goal::To(0x2020));
        run(&mut cpu, &mut d, 100);
        assert_eq!(cpu.pc, 0x2020);
        d.begin_step(cpu.pc);
        d.set_goal(Goal::Out { sp: cpu.sp() });
        let (_, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!((stop, cpu.pc), (Some(Stop::Returned), 0x2013));
    }
}
