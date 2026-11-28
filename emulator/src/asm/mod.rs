//! 8061/8065 assembler (`docs/plans/assembler.md`): the inverse of `decode`, in the syntax
//! `eec-dis --asm` prints, so disassembled code reassembles to the same bytes.
//!
//! [`assemble_str`] and [`assemble_file`] read the source, lay it out (repeating until every
//! label and every indexed form's size is stable) and return a [`Program`]: the bytes by address,
//! the symbols and a listing. Errors carry their file and line and are all reported.

pub mod encode;
pub mod lex;
pub mod parse;

use crate::cpu::CpuKind;
use encode::{FormError, ROp, ValueError};
use lex::LexError;
use parse::{Body, EvalError, Expr, Force, Operand, ParseError};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Deepest `.include` nesting.
pub const MAX_INCLUDE_DEPTH: usize = 8;
/// Layout passes before giving up (index forms only grow, so real sources settle in a few).
pub const MAX_PASSES: usize = 64;
/// Errors kept before the rest are dropped.
pub const MAX_ERRORS: usize = 200;
/// Where code starts when the source has no `.org` (the 8061/8065 reset address).
pub const DEFAULT_ORG: u16 = 0x2000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsmErrorKind {
    Lex(LexError),
    Parse(ParseError),
    Form(FormError),
    Value(ValueError),
    Eval(EvalError),
    Duplicate(String),
    UnknownDirective(String),
    BadDirective { name: String, expected: &'static str },
    /// A byte was emitted twice at this address.
    Overlap(u16),
    /// The location counter left 0x0000-0xFFFF.
    AddressOverflow(i64),
    Include { path: String, reason: String },
    IncludeDepth,
    /// `.cpu` changed after bytes were emitted.
    CpuChanged,
    NoConvergence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsmError {
    pub file: Arc<str>,
    pub line: usize,
    pub kind: AsmErrorKind,
}

impl fmt::Display for AsmErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use AsmErrorKind::*;
        match self {
            Lex(LexError::BadNumber(s)) => write!(f, "bad number `{s}`"),
            Lex(LexError::UnterminatedString) => write!(f, "unterminated string or character"),
            Lex(LexError::BadEscape(c)) => write!(f, "bad escape `\\{c}`"),
            Lex(LexError::BadChar(c)) => write!(f, "unexpected character `{c}`"),
            Parse(ParseError::Expected { what, found }) => write!(f, "expected {what}, found {found}"),
            Parse(ParseError::TooDeep) => write!(f, "expression nested too deeply"),
            Parse(ParseError::OddPointer(r)) => write!(f, "R{r:x} is odd: an indirect or indexed register must be even"),
            Form(FormError::UnknownMnemonic(m)) => write!(f, "unknown mnemonic `{m}`"),
            Form(FormError::BadOperands { mnemonic, expected }) => write!(f, "`{mnemonic}` takes {expected}"),
            Form(FormError::NotOnCpu { mnemonic, cpu }) => write!(f, "`{mnemonic}` is not an instruction of the {cpu:?}"),
            Form(FormError::CountRegister(r)) => write!(f, "shift count register R{r:x} is below R10 (those bytes are immediate counts)"),
            Value(ValueError::OutOfRange { what, value, min, max }) => write!(f, "{what} {value} (0x{value:x}) is outside {min}..={max}"),
            Value(ValueError::BranchOutOfRange { target, disp, min, max }) => {
                write!(f, "target 0x{target:x} is {disp} bytes away; this branch reaches {min}..={max}")
            }
            Eval(EvalError::Undefined(s)) => write!(f, "undefined symbol `{s}`"),
            Eval(EvalError::DivideByZero) => write!(f, "division by zero"),
            Eval(EvalError::Overflow) => write!(f, "arithmetic overflow"),
            Duplicate(s) => write!(f, "`{s}` is defined twice"),
            UnknownDirective(d) => write!(f, "unknown directive `{d}`"),
            BadDirective { name, expected } => write!(f, "`{name}` takes {expected}"),
            Overlap(a) => write!(f, "bytes overlap earlier output at 0x{a:04x}"),
            AddressOverflow(a) => write!(f, "address 0x{a:x} is outside 0x0000-0xFFFF"),
            Include { path, reason } => write!(f, "cannot read `{path}`: {reason}"),
            IncludeDepth => write!(f, "includes nested deeper than {MAX_INCLUDE_DEPTH}"),
            CpuChanged => write!(f, "`.cpu` changed after code was emitted"),
            NoConvergence => write!(f, "layout did not settle in {MAX_PASSES} passes"),
        }
    }
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.kind)
    }
}

impl std::error::Error for AsmError {}

/// One listing line: the source line with the address and bytes it produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListLine {
    pub file: Arc<str>,
    pub line: usize,
    pub addr: Option<u16>,
    pub bytes: Vec<u8>,
    pub text: String,
}

/// An assembled program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub cpu: CpuKind,
    mem: Vec<Option<u8>>,
    pub symbols: BTreeMap<String, i64>,
    pub listing: Vec<ListLine>,
}

/// Why a program cannot be written as an image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Bytes were emitted below 0x2000 (registers and devices), which an image does not hold.
    BelowRom(u16),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::BelowRom(a) => write!(f, "byte at 0x{a:04x} is below 0x2000; an image holds 0x2000-0xFFFF"),
        }
    }
}

impl Program {
    /// The byte emitted at `addr`, if any.
    pub fn byte(&self, addr: u16) -> Option<u8> {
        self.mem[addr as usize]
    }

    /// The lowest and highest addresses emitted.
    pub fn extent(&self) -> Option<(u16, u16)> {
        let lo = self.mem.iter().position(Option::is_some)?;
        let hi = self.mem.iter().rposition(Option::is_some)?;
        Some((lo as u16, hi as u16))
    }

    /// The bytes from the lowest to the highest address emitted; gaps are 0xFF.
    pub fn to_bin(&self) -> Vec<u8> {
        match self.extent() {
            Some((lo, hi)) => (lo..=hi).map(|a| self.byte(a).unwrap_or(0xFF)).collect(),
            None => Vec::new(),
        }
    }

    /// A 56 KB image of 0x2000-0xFFFF (gaps 0xFF), the layout `Bus::load_rom` maps.
    pub fn to_image(&self) -> Result<Vec<u8>, ImageError> {
        if let Some(a) = (0..0x2000u16).find(|&a| self.byte(a).is_some()) {
            return Err(ImageError::BelowRom(a));
        }
        Ok((0x2000..=0xFFFFu16).map(|a| self.byte(a).unwrap_or(0xFF)).collect())
    }

    /// The listing as text: address, up to eight bytes, source.
    pub fn listing_text(&self) -> String {
        let mut s = String::new();
        for l in &self.listing {
            let addr = l.addr.map(|a| format!("{a:04x}")).unwrap_or_else(|| "    ".into());
            let mut hex: Vec<String> = l.bytes.iter().take(8).map(|b| format!("{b:02x}")).collect();
            if l.bytes.len() > 8 {
                hex.push(format!("+{}", l.bytes.len() - 8));
            }
            s.push_str(&format!("{addr}  {:<27} {}\n", hex.join(" "), l.text));
        }
        s
    }
}

/// A statement ready for layout.
#[derive(Clone, Debug)]
enum Item {
    None,
    Instr { rombank: Option<Expr>, mnem: String, ops: Vec<Operand> },
    Equ(String, Expr),
    Org(Expr),
    Data { word: bool, ops: Vec<Operand> },
    Fill(Expr, Option<Expr>),
    Align(Expr),
    Cpu(CpuKind),
    Bytes(Vec<u8>),
}

#[derive(Clone, Debug)]
struct Line {
    file: Arc<str>,
    line: usize,
    text: String,
    labels: Vec<String>,
    item: Item,
}

/// Reads an included file (`.include`, `.incbin`).
pub type Loader<'a> = dyn FnMut(&Path) -> std::io::Result<Vec<u8>> + 'a;

struct Reader<'a, 'b> {
    load: &'a mut Loader<'b>,
    lines: Vec<Line>,
    errs: Vec<AsmError>,
    regs: HashMap<String, u8>,
    consts: HashMap<String, i64>,
    names: HashSet<String>,
}

impl Reader<'_, '_> {
    fn err(&mut self, file: &Arc<str>, line: usize, kind: AsmErrorKind) {
        if self.errs.len() < MAX_ERRORS {
            self.errs.push(AsmError { file: file.clone(), line, kind });
        }
    }

    fn define(&mut self, file: &Arc<str>, line: usize, name: &str) {
        if !self.names.insert(name.to_string()) {
            self.err(file, line, AsmErrorKind::Duplicate(name.to_string()));
        }
    }

    fn read(&mut self, path: &Path, text: &str, depth: usize) {
        let file: Arc<str> = Arc::from(path.display().to_string());
        for (i, raw) in text.lines().enumerate() {
            let n = i + 1;
            let toks = match lex::lex(raw) {
                Ok(t) => t,
                Err(e) => {
                    self.err(&file, n, AsmErrorKind::Lex(e));
                    continue;
                }
            };
            let st = match parse::statement(&toks, &self.regs) {
                Ok(s) => s,
                Err(e) => {
                    self.err(&file, n, AsmErrorKind::Parse(e));
                    continue;
                }
            };
            for l in &st.labels {
                self.define(&file, n, l);
            }
            let item = match st.body {
                None => Item::None,
                Some(Body::Instr { rombank, mnem, ops }) => Item::Instr { rombank, mnem, ops },
                Some(Body::Equ(name, e)) => {
                    self.define(&file, n, &name);
                    if let Ok(v) = e.eval(&|s| self.consts.get(s).copied(), 0) {
                        self.consts.insert(name.clone(), v);
                    }
                    Item::Equ(name, e)
                }
                Some(Body::Dir { name, ops }) => match self.directive(&file, n, path, &name, ops, depth) {
                    Ok(Some(item)) => item,
                    Ok(None) => continue,
                    Err(kind) => {
                        self.err(&file, n, kind);
                        Item::None
                    }
                },
            };
            self.lines.push(Line { file: file.clone(), line: n, text: raw.to_string(), labels: st.labels, item });
        }
    }

    fn load_rel(&mut self, base: &Path, rel: &[u8]) -> Result<(PathBuf, Vec<u8>), AsmErrorKind> {
        let rel = String::from_utf8_lossy(rel).into_owned();
        let p = base.parent().unwrap_or(Path::new("")).join(&rel);
        (self.load)(&p).map(|b| (p, b)).map_err(|e| AsmErrorKind::Include { path: rel, reason: e.to_string() })
    }

    /// A directive; `Ok(None)` when it has already been handled (an include's lines are added).
    fn directive(&mut self, file: &Arc<str>, n: usize, path: &Path, name: &str, ops: Vec<Operand>, depth: usize) -> Result<Option<Item>, AsmErrorKind> {
        let bad = |expected: &'static str| AsmErrorKind::BadDirective { name: name.to_string(), expected };
        let one = |ops: &[Operand], expected| match ops {
            [Operand::Val(e)] => Ok(e.clone()),
            _ => Err(bad(expected)),
        };
        Ok(Some(match name {
            ".cpu" => match ops.as_slice() {
                [Operand::Val(Expr::Num(8061))] => Item::Cpu(CpuKind::I8061),
                [Operand::Val(Expr::Num(8065))] => Item::Cpu(CpuKind::I8065),
                _ => return Err(bad("8061 or 8065")),
            },
            ".org" => Item::Org(one(&ops, "an address")?),
            ".align" => Item::Align(one(&ops, "a size")?),
            ".byte" | ".db" => Item::Data { word: false, ops },
            ".word" | ".dw" => {
                if ops.iter().any(|o| !matches!(o, Operand::Val(_))) {
                    return Err(bad("values"));
                }
                Item::Data { word: true, ops }
            }
            ".ascii" | ".asciz" => match ops.as_slice() {
                [Operand::Str(s)] => {
                    let mut b = s.clone();
                    if name == ".asciz" {
                        b.push(0);
                    }
                    Item::Bytes(b)
                }
                _ => return Err(bad("a string")),
            },
            ".fill" => match ops.as_slice() {
                [Operand::Val(c)] => Item::Fill(c.clone(), None),
                [Operand::Val(c), Operand::Val(v)] => Item::Fill(c.clone(), Some(v.clone())),
                _ => return Err(bad("count[, value]")),
            },
            ".reg" => {
                let (alias, value) = match ops.as_slice() {
                    [Operand::Val(Expr::Sym(a)), Operand::Reg(r)] => (a.clone(), *r as i64),
                    [Operand::Val(Expr::Sym(a)), Operand::Val(e)] => {
                        let v = e.eval(&|s| self.consts.get(s).copied(), 0).map_err(AsmErrorKind::Eval)?;
                        (a.clone(), v)
                    }
                    _ => return Err(bad("name, register")),
                };
                if !(0..=0xFF).contains(&value) {
                    return Err(AsmErrorKind::Value(ValueError::OutOfRange { what: "register", value, min: 0, max: 0xFF }));
                }
                self.define(file, n, &alias);
                self.regs.insert(alias, value as u8);
                Item::None
            }
            ".include" => {
                let [Operand::Str(rel)] = ops.as_slice() else { return Err(bad("a file name in quotes")) };
                if depth >= MAX_INCLUDE_DEPTH {
                    return Err(AsmErrorKind::IncludeDepth);
                }
                let (p, bytes) = self.load_rel(path, rel)?;
                let text = String::from_utf8(bytes).map_err(|_| AsmErrorKind::Include { path: p.display().to_string(), reason: "not UTF-8".into() })?;
                self.read(&p, &text, depth + 1);
                return Ok(None);
            }
            ".incbin" => {
                let [Operand::Str(rel)] = ops.as_slice() else { return Err(bad("a file name in quotes")) };
                Item::Bytes(self.load_rel(path, rel)?.1)
            }
            _ => return Err(AsmErrorKind::UnknownDirective(name.to_string())),
        }))
    }
}

/// What one layout pass produced.
struct Pass {
    syms: HashMap<String, i64>,
    changed: bool,
    mem: Vec<Option<u8>>,
    listing: Vec<ListLine>,
    errs: Vec<AsmError>,
    cpu: CpuKind,
}

/// One pass over the lines. `prev` holds the previous pass's symbols (for forward references);
/// `long` the indexed operands that need the long form (sticky: they only grow). Only the final
/// pass reports errors and emits.
fn pass(lines: &[Line], prev: &HashMap<String, i64>, long: &mut [bool], final_pass: bool) -> Pass {
    let mut p = Pass { syms: HashMap::new(), changed: false, mem: Vec::new(), listing: Vec::new(), errs: Vec::new(), cpu: CpuKind::I8061 };
    if final_pass {
        p.mem = vec![None; 0x10000];
    }
    let mut pc: i64 = DEFAULT_ORG as i64;
    let mut emitted = false;
    for (idx, l) in lines.iter().enumerate() {
        let mut errs: Vec<AsmErrorKind> = Vec::new();
        for lab in &l.labels {
            p.syms.insert(lab.clone(), pc);
        }
        let start = pc;
        let syms = &p.syms;
        let look = |s: &str| syms.get(s).or_else(|| prev.get(s)).copied();
        // A value, or 0 with the error noted (reported on the final pass).
        let val = |e: &Expr, errs: &mut Vec<AsmErrorKind>| -> Option<i64> {
            match e.eval(&look, start) {
                Ok(v) => Some(v),
                Err(er) => {
                    errs.push(AsmErrorKind::Eval(er));
                    None
                }
            }
        };
        let mut bytes: Vec<u8> = Vec::new();
        let mut new_sym = None;
        match &l.item {
            Item::None => {}
            Item::Equ(name, e) => {
                if let Some(v) = val(e, &mut errs) {
                    new_sym = Some((name.clone(), v));
                }
            }
            Item::Org(e) => {
                if let Some(v) = val(e, &mut errs) {
                    pc = v;
                }
            }
            Item::Cpu(k) => {
                if emitted && *k != p.cpu {
                    errs.push(AsmErrorKind::CpuChanged);
                }
                p.cpu = *k;
            }
            Item::Align(e) => {
                if let Some(n) = val(e, &mut errs) {
                    if n <= 0 || n > 0x10000 {
                        errs.push(AsmErrorKind::Value(ValueError::OutOfRange { what: "alignment", value: n, min: 1, max: 0x10000 }));
                    } else {
                        bytes = vec![0xFF; ((n - pc.rem_euclid(n)) % n) as usize];
                    }
                }
            }
            Item::Fill(c, v) => {
                let fill = v.as_ref().and_then(|v| val(v, &mut errs)).unwrap_or(0xFF);
                if !(-0x80..=0xFF).contains(&fill) {
                    errs.push(AsmErrorKind::Value(ValueError::OutOfRange { what: "fill byte", value: fill, min: -0x80, max: 0xFF }));
                }
                if let Some(n) = val(c, &mut errs) {
                    if !(0..=0x10000).contains(&n) {
                        errs.push(AsmErrorKind::Value(ValueError::OutOfRange { what: "fill count", value: n, min: 0, max: 0x10000 }));
                    } else {
                        bytes = vec![fill as u8; n as usize];
                    }
                }
            }
            Item::Bytes(b) => bytes = b.clone(),
            Item::Data { word, ops } => {
                for o in ops {
                    match o {
                        Operand::Str(s) if !word => bytes.extend_from_slice(s),
                        Operand::Val(e) => {
                            let v = val(e, &mut errs).unwrap_or(0);
                            let (what, min, max) = if *word { ("word", -0x8000, 0xFFFF) } else { ("byte", -0x80, 0xFF) };
                            if v < min || v > max {
                                errs.push(AsmErrorKind::Value(ValueError::OutOfRange { what, value: v, min, max }));
                            }
                            if *word {
                                bytes.extend_from_slice(&(v as u16).to_le_bytes());
                            } else {
                                bytes.push(v as u8);
                            }
                        }
                        _ => errs.push(AsmErrorKind::BadDirective { name: if *word { ".word" } else { ".byte" }.into(), expected: "values or strings" }),
                    }
                }
            }
            Item::Instr { rombank, mnem, ops } => {
                if let Some(e) = rombank {
                    if p.cpu != CpuKind::I8065 {
                        errs.push(AsmErrorKind::Form(FormError::NotOnCpu { mnemonic: "rombank".into(), cpu: p.cpu }));
                    } else {
                        let b = val(e, &mut errs).unwrap_or(0);
                        if !(0..=15).contains(&b) {
                            errs.push(AsmErrorKind::Value(ValueError::OutOfRange { what: "ROM bank", value: b, min: 0, max: 15 }));
                        }
                        bytes.extend_from_slice(&[0x10, b as u8 & 0x0F]);
                    }
                }
                let mut rops = Vec::with_capacity(ops.len());
                for o in ops {
                    rops.push(match o {
                        Operand::Reg(r) => ROp::Reg(*r),
                        Operand::Ind(r) => ROp::Ind(*r),
                        Operand::IndInc(r) => ROp::IndInc(*r),
                        Operand::Bit(b) => ROp::Bit(*b),
                        Operand::Str(_) => ROp::Str,
                        Operand::Imm(e) => ROp::Imm(val(e, &mut errs).unwrap_or(0)),
                        Operand::Val(e) => ROp::Val(val(e, &mut errs).unwrap_or(start & 0xFFFF)),
                        Operand::Idx(r, e, force) => {
                            let d = val(e, &mut errs);
                            let lng = match force {
                                Force::Long => true,
                                Force::Short => false,
                                Force::Auto => {
                                    if !final_pass && d.is_some_and(|d| !encode::fits_short(d)) && !long[idx] {
                                        long[idx] = true;
                                        p.changed = true;
                                    }
                                    long[idx]
                                }
                            };
                            ROp::Idx(*r, d.unwrap_or(0), lng)
                        }
                    });
                }
                if !mnem.is_empty() {
                    let mut verrs = Vec::new();
                    let at = (pc as u16).wrapping_add(bytes.len() as u16);
                    match encode::encode(mnem, &rops, p.cpu, at, &mut verrs) {
                        Ok(b) => bytes.extend_from_slice(&b),
                        Err(e) => errs.push(AsmErrorKind::Form(e)),
                    }
                    errs.extend(verrs.into_iter().map(AsmErrorKind::Value));
                }
            }
        }
        if let Some((n, v)) = new_sym {
            p.syms.insert(n, v);
        }
        if !(0..=0x10000).contains(&pc) || pc + bytes.len() as i64 > 0x10000 {
            errs.push(AsmErrorKind::AddressOverflow(pc + bytes.len() as i64));
            bytes.clear();
            pc = pc.clamp(0, 0x10000);
        }
        if final_pass {
            let mut overlap = None;
            for (i, &b) in bytes.iter().enumerate() {
                let a = pc as usize + i;
                if p.mem[a].replace(b).is_some() && overlap.is_none() {
                    overlap = Some(a as u16);
                }
            }
            if let Some(a) = overlap {
                errs.push(AsmErrorKind::Overlap(a));
            }
            let addr = (!bytes.is_empty() || !l.labels.is_empty() || matches!(l.item, Item::Instr { .. })).then_some(pc as u16);
            p.listing.push(ListLine { file: l.file.clone(), line: l.line, addr, bytes: bytes.clone(), text: l.text.clone() });
            for kind in errs {
                if p.errs.len() < MAX_ERRORS {
                    p.errs.push(AsmError { file: l.file.clone(), line: l.line, kind });
                }
            }
        }
        emitted |= !bytes.is_empty();
        pc += bytes.len() as i64;
    }
    p
}

/// Assemble source text. `name` names it in errors; `load` reads `.include` and `.incbin`
/// files (paths relative to the including file).
pub fn assemble_source(name: &Path, text: &str, load: &mut Loader) -> Result<Program, Vec<AsmError>> {
    let mut r = Reader { load, lines: Vec::new(), errs: Vec::new(), regs: HashMap::new(), consts: HashMap::new(), names: HashSet::new() };
    r.read(name, text, 0);
    if !r.errs.is_empty() {
        return Err(r.errs);
    }
    let lines = r.lines;
    let mut long = vec![false; lines.len()];
    let mut prev = HashMap::new();
    let mut settled = false;
    for _ in 0..MAX_PASSES {
        let p = pass(&lines, &prev, &mut long, false);
        if !p.changed && p.syms == prev {
            settled = true;
            break;
        }
        prev = p.syms;
    }
    if !settled {
        return Err(vec![AsmError { file: Arc::from(name.display().to_string()), line: 0, kind: AsmErrorKind::NoConvergence }]);
    }
    let p = pass(&lines, &prev, &mut long, true);
    if !p.errs.is_empty() {
        return Err(p.errs);
    }
    Ok(Program { cpu: p.cpu, mem: p.mem, symbols: p.syms.into_iter().collect(), listing: p.listing })
}

/// Assemble text with no file access (`.include` and `.incbin` are refused).
pub fn assemble_str(text: &str) -> Result<Program, Vec<AsmError>> {
    let mut deny = |_: &Path| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "no file access"));
    assemble_source(Path::new("<source>"), text, &mut deny)
}

/// Assemble a file; includes are read with the `bounded` limits.
pub fn assemble_file(path: &Path) -> Result<Program, Vec<AsmError>> {
    let file: Arc<str> = Arc::from(path.display().to_string());
    let text = crate::bounded::read_text(path, crate::bounded::MAX_TEXT_BYTES)
        .map_err(|e| vec![AsmError { file: file.clone(), line: 0, kind: AsmErrorKind::Include { path: file.to_string(), reason: e.to_string() } }])?;
    let mut load = |p: &Path| crate::bounded::read_file(p, crate::bounded::MAX_IMAGE_BYTES);
    assemble_source(path, &text, &mut load)
}

/// Source text for `bytes` at `org`, decoded linearly for `cpu`: each instruction as its exact
/// assembler text ([`Instr::asm`](crate::decode::Instr::asm)), anything without one as `.byte`,
/// each line commented with its address and bytes. Assembled, it gives `bytes` back.
pub fn disassemble(cpu: CpuKind, org: u16, bytes: &[u8]) -> String {
    let n = bytes.len().min(0x10000 - org as usize);
    let at = |a: u16| bytes.get(a.wrapping_sub(org) as usize).copied().filter(|_| a >= org).unwrap_or(0xFF);
    let mut s = format!("    .cpu {}\n    .org 0x{org:04x}\n", if cpu == CpuKind::I8065 { 8065 } else { 8061 });
    let mut off = 0usize;
    while off < n {
        let pc = org + off as u16;
        let ins = if cpu == CpuKind::I8065 { crate::decode::decode_8065(pc, at) } else { crate::decode::decode(pc, at) };
        let len = (ins.len as usize).min(n - off);
        let b = &bytes[off..off + len];
        let text = if len == ins.len as usize { ins.asm(b) } else { None };
        let text = text.unwrap_or_else(|| format!(".byte {}", b.iter().map(|x| format!("0x{x:02x}")).collect::<Vec<_>>().join(",")));
        let hex: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
        s.push_str(&format!("    {text:<36} ; {pc:04x}: {}\n", hex.join(",")));
        off += len;
    }
    s
}

#[cfg(test)]
mod tests;
