//! The debugger (`docs/plans/analysis-workbench.md` Part 2, phase DBG1): breakpoints with
//! conditions, ignore counts and log points; watchpoints on memory; stops on CPU events and
//! chosen interrupts; step over, step out and run to; the call stack; an expression language; and
//! the last writer of every RAM, register and SFR byte.
//!
//! It lives in the core so that every front end shares one implementation. The session owns a
//! [`Debugger`]; a run puts a [`DebugHook`] around the front end's own hook in the one stepping
//! loop ([`crate::runtime::Runtime::advance_with`]), so `eec-bench`, the UI and any later front
//! end stop, step and resume the same way.
//!
//! **Locations.** A code location is (fetch bank, address): bank 8 on an 8061, whose one space is
//! bank 8, and the bank the instruction was fetched from on an 8065. Breakpoints are kept per bank.
//! A data location below 0x2000 (registers, SFRs, RAM, device windows) has no bank; on an 8065 a
//! data access at 0x2000 or above is in the bank the access went to (the instruction's ROMBANK
//! prefix, else the data bank, or the stack bank for a push). Responses and stops give locations
//! as [`Addr`]s: banked on an 8065, plain on an 8061.
//!
//! **The tap.** Data accesses are seen through a [`Tap`] on the bus ([`crate::bus::Bus::tap`]):
//! every write below 0x2000 records its writer (the instruction's location and the machine state),
//! and an access inside a watched range is kept as a hit until the debugger collects it after the
//! instruction. Instruction fetches do not go through the tap, so they never hit a watchpoint.
//! With no tap installed each access costs one branch; a front end installs it only while a
//! watchpoint is armed, writes are tracked ([`Debugger::wants_tap`]) or read heat is counted
//! (`track_reads`, HX2: data reads per location, lent to the tap for a run and kept by the
//! session between runs, outside machine state). The bus keeps one flag per direction
//! ([`crate::bus::Bus::sync_tap`]), so a read costs one branch when only writes are wanted, and
//! a watched range is tested against a per-location bitmap before the exact check, which is out
//! of line. `Cpu::step` tells the tap the instruction before it executes; the PC an interrupt
//! entry pushes is written with the tap's PC set to the vector's cell, so the stack bytes it
//! writes name the interrupt.
//!
//! **Resume.** A run that starts where the machine came to rest after a debugger stop (a
//! breakpoint, a watchpoint, a finished step) executes that instruction rather than reporting its
//! breakpoint again; a breakpoint anywhere else, including the reset address of a fresh machine,
//! fires. A power-on edge inside a run forgets the resume point (the module restarts at its reset
//! address, where a breakpoint must fire).
//!
//! **Step over and step out** do not rely on return addresses, which inline arguments and routines
//! that drop their own return address make unreliable (A9L `Get_par` pops, advances and re-pushes
//! its return address; RUTH's 0:8525 returns past three argument bytes, called from bank 8 by a 5-byte `rombank 0; call`). Step over a call stops
//! after the first `ret`, `reti` or `retei` that leaves the stack pointer at or above where it was
//! before the call; step out stops after the first one that leaves it above where it was when the
//! step began.

use std::collections::BTreeMap;
use std::fmt;

use crate::addr::Addr;
use crate::cpu::{Cpu, Event};
use crate::decode::Kind;
use crate::ledger::{self, StrategyLedger};
use crate::program::{loc_of, Program};
use crate::runtime::StepHook;
use crate::tables::Width;

/// The bank of an 8061's one space ([`crate::image::BOOT_BANK`]).
pub const PLAIN_BANK: u8 = crate::image::BOOT_BANK;

// ------------------------------------------------------------------------- the tap

/// The last writer is kept for 0x0000 up to here (exclusive): the zero register, SFRs, register
/// file, RAM and Keep-Alive Memory.
pub const TAP_RANGE: usize = 0x2000;
/// Hits kept per instruction (a `stw` to a watched word gives two).
const MAX_HITS: usize = 16;

/// A watched address range and the accesses that count. `bank` is `None` below 0x2000 (and on an
/// 8061), else the 8065 bank the bytes are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchRange {
    pub bank: Option<u8>,
    pub lo: u16,
    pub hi: u16,
    pub read: bool,
    pub write: bool,
    /// A write that changes the byte.
    pub change: bool,
}

/// An instruction's location: its fetch bank (8 on an 8061) and address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CodeAt {
    pub bank: u8,
    pub addr: u16,
}

impl CodeAt {
    pub const fn new(bank: u8, addr: u16) -> CodeAt {
        CodeAt { bank, addr }
    }

    /// As an [`Addr`]: banked on an 8065, plain on an 8061.
    pub fn addr(self, banked: bool) -> Addr {
        if banked { Addr::banked(self.bank, self.addr) } else { Addr::plain(self.addr) }
    }

    /// As a program-database location ([`crate::program::Loc`]).
    pub fn loc(self, banked: bool) -> crate::program::Loc {
        loc_of(banked.then_some(self.bank), self.addr)
    }
}

/// One access to a watched byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    /// The byte: `bank` as [`WatchRange::bank`].
    pub bank: Option<u8>,
    pub addr: u16,
    pub write: bool,
    /// The byte before and after (equal for a read).
    pub old: u8,
    pub new: u8,
    /// The instruction that made it.
    pub by: CodeAt,
}

impl Access {
    /// The byte's location as an [`Addr`].
    pub fn at(&self) -> Addr {
        Addr { bank: self.bank, addr: self.addr }
    }
}

/// The last write to a byte: the instruction that made it and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Writer {
    pub by: CodeAt,
    pub states: u64,
}

/// The size of the tap's location space: [`crate::program::Loc`] (16 banks of 64 KB on an 8065;
/// an 8061 uses the first 64 KB).
pub const TAP_SPACE: usize = 0x10_0000;

/// A data access's location key: the address below 0x2000 and on an 8061 (`bank` is `None`),
/// else (bank, address) as a program-database location ([`crate::program::Loc`]).
#[inline(always)]
pub fn tap_key(bank: Option<u8>, addr: u16) -> usize {
    match bank {
        Some(b) => ((b as usize & 15) << 16) | addr as usize,
        None => addr as usize,
    }
}

/// One bit per location of [`TAP_SPACE`]: a watch filter the tap tests in O(1) before it looks
/// at any range.
#[derive(Clone)]
struct Bitmap(Box<[u64]>);

impl Bitmap {
    fn new() -> Bitmap {
        Bitmap(vec![0u64; TAP_SPACE / 64].into_boxed_slice())
    }

    #[inline(always)]
    fn get(&self, k: usize) -> bool {
        self.0[k >> 6] >> (k & 63) & 1 != 0
    }

    fn set_range(&mut self, lo: usize, hi: usize) {
        for k in lo..=hi {
            self.0[k >> 6] |= 1 << (k & 63);
        }
    }
}

/// The debugger's hook on the bus (see the module docs). Each part works only when it is on, so a
/// tap that only counts reads does a single increment per read:
/// - **last writers** (`track_writes`, or any watchpoint): one store per write below 0x2000;
/// - **watch ranges**: a bit per location for reads and one for writes; the exact range test,
///   the read of the byte a write replaces and the hit record happen only on a bit that is set;
/// - **read heat** (`track_reads`, HX2): one count per data read, per location.
#[derive(Clone)]
pub struct Tap {
    /// The instruction now executing, and its fetch bank (set by `Cpu::step`).
    pub pc: u16,
    pub bank: u8,
    /// Per address below [`TAP_RANGE`]: the last writer, `states == NEVER` before any write.
    /// Empty while last writers are not kept.
    writers: Box<[Writer]>,
    ranges: Vec<WatchRange>,
    /// Watched locations, for reads and for writes (a write or a change); `None` with no range.
    watch_reads: Option<Bitmap>,
    watch_writes: Option<Bitmap>,
    /// Accesses to watched ranges since the debugger last collected them.
    pub hits: Vec<Access>,
    /// Data reads per location of [`TAP_SPACE`] ([`tap_key`]) while read heat is on (HX2). The
    /// session lends its counts to the tap for a run and takes them back after, so they are not
    /// machine state (a restore does not take back what was read).
    pub heat: Option<Box<[u32]>>,
}

const NEVER: u64 = u64::MAX;

impl Default for Tap {
    fn default() -> Tap {
        Tap::new()
    }
}

impl Tap {
    /// A tap that keeps the last writers (the debugger's).
    pub fn new() -> Tap {
        let mut t = Tap::bare();
        t.keep_writers(true);
        t
    }

    /// A tap that does nothing until a part is turned on (read heat alone uses this).
    pub fn bare() -> Tap {
        Tap { pc: 0, bank: PLAIN_BANK, writers: Box::new([]), ranges: Vec::new(), watch_reads: None, watch_writes: None, hits: Vec::new(), heat: None }
    }

    /// Keeps (or stops keeping) the last writer of every byte below [`TAP_RANGE`]. Turning it on
    /// when it is on keeps what was recorded.
    pub fn keep_writers(&mut self, on: bool) {
        match (on, self.writers.is_empty()) {
            (true, true) => self.writers = vec![Writer { by: CodeAt::new(PLAIN_BANK, 0), states: NEVER }; TAP_RANGE].into_boxed_slice(),
            (false, false) => self.writers = Box::new([]),
            _ => {}
        }
    }

    pub fn keeps_writers(&self) -> bool {
        !self.writers.is_empty()
    }

    /// Sets the watched ranges (replacing any).
    pub fn set_ranges(&mut self, ranges: Vec<WatchRange>) {
        let mut reads = Bitmap::new();
        let mut writes = Bitmap::new();
        let (mut any_read, mut any_write) = (false, false);
        for r in &ranges {
            let (lo, hi) = (tap_key(r.bank, r.lo), tap_key(r.bank, r.hi));
            if r.read {
                reads.set_range(lo, hi);
                any_read = true;
            }
            if r.write || r.change {
                writes.set_range(lo, hi);
                any_write = true;
            }
        }
        self.watch_reads = any_read.then_some(reads);
        self.watch_writes = any_write.then_some(writes);
        self.ranges = ranges;
        self.hits.clear();
    }

    pub fn ranges(&self) -> &[WatchRange] {
        &self.ranges
    }

    /// Whether data reads need the tap (read heat, or a read watch).
    pub fn wants_reads(&self) -> bool {
        self.heat.is_some() || self.watch_reads.is_some()
    }

    /// Whether writes need the tap (last writers, or a write watch).
    pub fn wants_writes(&self) -> bool {
        self.keeps_writers() || self.watch_writes.is_some()
    }

    /// Whether any range is watched.
    #[inline]
    pub fn watching(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// Whether a write to (bank, `addr`) is watched (so the byte it replaces is needed).
    #[inline(always)]
    pub fn write_watched(&self, bank: Option<u8>, addr: u16) -> bool {
        self.watch_writes.as_ref().is_some_and(|m| m.get(tap_key(bank, addr)))
    }

    #[inline(always)]
    pub fn on_write(&mut self, bank: Option<u8>, addr: u16, old: u8, new: u8, states: u64) {
        if bank.is_none() {
            if let Some(w) = self.writers.get_mut(addr as usize) {
                *w = Writer { by: CodeAt::new(self.bank, self.pc), states };
            }
        }
        if self.write_watched(bank, addr) {
            self.check(bank, addr, true, old, new);
        }
    }

    #[inline(always)]
    pub fn on_read(&mut self, bank: Option<u8>, addr: u16, value: u8) {
        let k = tap_key(bank, addr);
        if let Some(h) = self.heat.as_deref_mut() {
            if let Some(c) = h.get_mut(k) {
                *c = c.saturating_add(1);
            }
        }
        if self.watch_reads.as_ref().is_some_and(|m| m.get(k)) {
            self.check(bank, addr, false, value, value);
        }
    }

    #[cold]
    #[inline(never)]
    fn check(&mut self, bank: Option<u8>, addr: u16, write: bool, old: u8, new: u8) {
        let hit = self.ranges.iter().any(|r| r.bank == bank && addr >= r.lo && addr <= r.hi && if write { r.write || (r.change && old != new) } else { r.read });
        if hit && self.hits.len() < MAX_HITS {
            self.hits.push(Access { bank, addr, write, old, new, by: CodeAt::new(self.bank, self.pc) });
        }
    }

    /// The last write to `addr`. `None` if nothing wrote it since the tap began keeping writers,
    /// or the address is at or above [`TAP_RANGE`].
    pub fn last_writer(&self, addr: u16) -> Option<Writer> {
        self.writers.get(addr as usize).filter(|w| w.states != NEVER).copied()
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
    /// The fetch bank (8 on an 8061).
    Bank,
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

/// Why an expression does not parse or evaluate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprError {
    Parse(String),
    /// Nested deeper than [`MAX_DEPTH`].
    TooDeep,
    /// Longer than [`MAX_EXPR_LEN`] bytes.
    TooLong,
    Eval(String),
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExprError::Parse(s) | ExprError::Eval(s) => f.write_str(s),
            ExprError::TooDeep => write!(f, "the expression nests deeper than {MAX_DEPTH} levels"),
            ExprError::TooLong => write!(f, "the expression is longer than {MAX_EXPR_LEN} bytes"),
        }
    }
}

impl std::error::Error for ExprError {}

impl From<ExprError> for String {
    fn from(e: ExprError) -> String {
        e.to_string()
    }
}

/// The deepest an expression may nest (parentheses, unary operators, brackets), so a hostile
/// text cannot exhaust the stack.
pub const MAX_DEPTH: usize = 64;
/// The longest expression or log text accepted, bytes.
pub const MAX_EXPR_LEN: usize = 1024;

/// An expression over the machine (`docs/plans/analysis-workbench.md` §2.4), kept with its text.
///
/// - Numbers: `1500`, `0x29A`, `12.5`.
/// - Registers: `R30` (the word at 0x30), `R30.b` (the byte); `pc`, `sp`, `psw`, `bank` (the fetch
///   bank), and flags `psw.z`, `psw.n`, `psw.v`, `psw.vt`, `psw.c`, `psw.st`, `psw.i`.
/// - Memory: `byte[a]`, `sbyte[a]`, `word[a]`, `sword[a]` (side-effect-free reads; on an 8065 an
///   address at 0x2000 or above reads the data bank).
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

fn lex(s: &str) -> Result<Vec<Tok>, ExprError> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let err = |m: String| ExprError::Parse(m);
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
                let v = u64::from_str_radix(&s[start + 2..i], 16).map_err(|_| err(format!("bad hex number '{}'", &s[start..i])))?;
                out.push(Tok::Num(v as f64));
            } else {
                while i < b.len() && ((b[i] as char).is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                out.push(Tok::Num(s[start..i].parse().map_err(|_| err(format!("bad number '{}'", &s[start..i])))?));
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
            return Err(err(format!("unexpected '{c}'")));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
    depth: usize,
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

    fn enter(&mut self) -> Result<(), ExprError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ExprError::TooDeep);
        }
        Ok(())
    }

    fn binary(&mut self, level: usize) -> Result<Node, ExprError> {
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

    fn unary(&mut self) -> Result<Node, ExprError> {
        let op = match self.peek() {
            Some(Tok::Op("-")) => Some(UnaryOp::Neg),
            Some(Tok::Op("!")) => Some(UnaryOp::Not),
            Some(Tok::Op("~")) => Some(UnaryOp::BitNot),
            _ => None,
        };
        if let Some(op) = op {
            self.at += 1;
            self.enter()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Node::Unary(op, Box::new(inner)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Node, ExprError> {
        let err = |m: String| ExprError::Parse(m);
        match self.next() {
            Some(Tok::Num(v)) => Ok(Node::Num(v)),
            Some(Tok::LParen) => {
                self.enter()?;
                let e = self.binary(0)?;
                self.depth -= 1;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    _ => Err(err("missing ')'".into())),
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
                        return Err(err(format!("'{name}' needs an address in brackets: {name}[...]")));
                    }
                    self.enter()?;
                    let a = self.binary(0)?;
                    self.depth -= 1;
                    if self.next() != Some(Tok::RBracket) {
                        return Err(err("missing ']'".into()));
                    }
                    return Ok(Node::Mem(kind, Box::new(a)));
                }
                ident(&name)
            }
            Some(t) => Err(err(format!("unexpected {t:?}"))),
            None => Err(err("the expression ends too early".into())),
        }
    }
}

/// A name: a register, a special, or a ledger entry.
fn ident(name: &str) -> Result<Node, ExprError> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "pc" => return Ok(Node::Pc),
        "sp" => return Ok(Node::Sp),
        "psw" => return Ok(Node::Psw),
        "bank" => return Ok(Node::Bank),
        "t" => return Ok(Node::Time),
        "states" => return Ok(Node::States),
        _ => {}
    }
    if let Some(flag) = lower.strip_prefix("psw.") {
        let f = ["z", "n", "v", "vt", "c", "st", "i"].into_iter().find(|f| *f == flag).ok_or_else(|| ExprError::Parse(format!("no flag '{flag}' (z, n, v, vt, c, st, i)")))?;
        return Ok(Node::Flag(f));
    }
    // R30, Rf8, R30.b
    let (reg, byte) = match lower.strip_suffix(".b") {
        Some(r) => (r, true),
        None => (lower.as_str(), false),
    };
    if let Some(hexpart) = reg.strip_prefix('r') {
        if (1..=2).contains(&hexpart.len()) && hexpart.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(Node::Reg { addr: u8::from_str_radix(hexpart, 16).expect("hex digits"), byte });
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
    Err(ExprError::Parse(format!("unknown name '{name}'")))
}

impl Expr {
    pub fn parse(text: &str) -> Result<Expr, ExprError> {
        if text.len() > MAX_EXPR_LEN {
            return Err(ExprError::TooLong);
        }
        let toks = lex(text)?;
        if toks.is_empty() {
            return Err(ExprError::Parse("the expression is empty".into()));
        }
        let mut p = Parser { toks, at: 0, depth: 0 };
        let node = p.binary(0)?;
        if p.at < p.toks.len() {
            return Err(ExprError::Parse(format!("unexpected {:?} after the expression", p.toks[p.at])));
        }
        Ok(Expr { text: text.trim().to_string(), node })
    }

    /// The value now, on `cpu`, with ledger names from `ledger`.
    pub fn eval(&self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Result<f64, ExprError> {
        eval(&self.node, cpu, ledger, 0)
    }

    /// Whether the condition holds (its value is not 0).
    pub fn holds(&self, cpu: &Cpu, ledger: Option<&StrategyLedger>) -> Result<bool, ExprError> {
        self.eval(cpu, ledger).map(|v| v != 0.0)
    }
}

/// A data byte as an instruction would read it, without side effects: on an 8065, an address at
/// 0x2000 or above in the data bank.
pub fn peek_data(cpu: &Cpu, addr: u16) -> u8 {
    match cpu.bus.x65.as_deref() {
        Some(x) => cpu.bus.peek65(x.bank_for(crate::bus65::Space::Data), addr),
        None => cpu.bus.peek8(addr),
    }
}

/// A data word (little-endian, the second byte at `addr + 1`), as [`peek_data`].
pub fn peek_data16(cpu: &Cpu, addr: u16) -> u16 {
    if cpu.bus.x65.is_none() {
        return cpu.bus.peek16(addr);
    }
    peek_data(cpu, addr) as u16 | (peek_data(cpu, addr.wrapping_add(1)) as u16) << 8
}

fn eval(n: &Node, cpu: &Cpu, ledger: Option<&StrategyLedger>, depth: usize) -> Result<f64, ExprError> {
    if depth > 2 * MAX_DEPTH + LEVELS.len() * MAX_DEPTH {
        return Err(ExprError::TooDeep);
    }
    let bus = &cpu.bus;
    let ev = |e: &Node| eval(e, cpu, ledger, depth + 1);
    let addr = |e: &Node| -> Result<u16, ExprError> { Ok(ev(e)? as i64 as u16) };
    let int = |v: f64| v as i64;
    let truth = |b: bool| if b { 1.0 } else { 0.0 };
    let err = |m: String| ExprError::Eval(m);
    Ok(match n {
        Node::Num(v) => *v,
        Node::Reg { addr, byte: true } => peek_data(cpu, *addr as u16) as f64,
        Node::Reg { addr, byte: false } => peek_data16(cpu, *addr as u16) as f64,
        Node::Pc => cpu.pc as f64,
        Node::Sp => cpu.sp() as f64,
        Node::Psw => cpu.psw() as f64,
        Node::Bank => cpu.fetch_bank() as f64,
        Node::Flag(f) => truth(match *f {
            "z" => cpu.f.z,
            "n" => cpu.f.n,
            "v" => cpu.f.v,
            "vt" => cpu.f.vt,
            "c" => cpu.f.c,
            "st" => cpu.f.st,
            _ => cpu.f.i,
        }),
        Node::Time => bus.periph.states as f64 / bus.periph.states_per_second as f64,
        Node::States => bus.periph.states as f64,
        Node::Mem(k, a) => {
            let a = addr(a)?;
            match k {
                MemKind::Byte => peek_data(cpu, a) as f64,
                MemKind::SByte => peek_data(cpu, a) as i8 as f64,
                MemKind::Word => peek_data16(cpu, a) as f64,
                MemKind::SWord => peek_data16(cpu, a) as i16 as f64,
            }
        }
        Node::Ram { id, raw } => {
            let e = ledger.and_then(|l| l.ram(id)).ok_or_else(|| err(format!("no RAM entry 'ram.{id}' in the strategy's ledger")))?;
            if *raw { e.read_raw(cpu) } else { ledger::read_ram(e, cpu) }
        }
        Node::Scalar { id, raw } => {
            let e = ledger.and_then(|l| l.scalars.iter().find(|s| s.id == *id)).ok_or_else(|| err(format!("no scalar 'scalar.{id}' in the strategy's ledger")))?;
            let a = e.addr.ok_or_else(|| err(format!("scalar.{id} has no address")))?;
            let byte = |x: u16| match (e.bank, cpu.bus.x65.is_some()) {
                (Some(b), true) => cpu.bus.peek65(b, x),
                _ => peek_data(cpu, x),
            };
            let word = byte(a) as u16 | (byte(a.wrapping_add(1)) as u16) << 8;
            let v = match (e.width.unwrap_or(Width::Byte), e.signed) {
                (Width::Byte, false) => byte(a) as f64,
                (Width::Byte, true) => byte(a) as i8 as f64,
                (Width::Word, false) => word as f64,
                (Width::Word, true) => word as i16 as f64,
            };
            if *raw { v } else { v * e.scale.unwrap_or(1.0) }
        }
        Node::Unary(op, e) => {
            let v = ev(e)?;
            match op {
                UnaryOp::Neg => -v,
                UnaryOp::Not => truth(v == 0.0),
                UnaryOp::BitNot => !int(v) as f64,
            }
        }
        Node::Bin(op, a, b) => {
            let x = ev(a)?;
            // Short-circuit the logical operators.
            match op {
                BinOp::And if x == 0.0 => return Ok(0.0),
                BinOp::Or if x != 0.0 => return Ok(1.0),
                _ => {}
            }
            let y = ev(b)?;
            match op {
                BinOp::Mul => x * y,
                BinOp::Div => {
                    if y == 0.0 {
                        return Err(err("division by zero".into()));
                    }
                    x / y
                }
                BinOp::Rem => {
                    if y == 0.0 {
                        return Err(err("division by zero".into()));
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
    pub fn parse(text: &str) -> Result<Template, ExprError> {
        if text.len() > MAX_EXPR_LEN {
            return Err(ExprError::TooLong);
        }
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                parts.push(Part::Lit(rest[..open].to_string()));
            }
            let close = rest[open..].find('}').ok_or_else(|| ExprError::Parse("a '{' with no '}' in the log text".into()))? + open;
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

// ------------------------------------------------------------------------- breakpoints

/// A breakpoint: stops before the instruction at `at` executes.
#[derive(Clone, Debug, PartialEq)]
pub struct Breakpoint {
    pub at: CodeAt,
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
    pub fn at(at: CodeAt) -> Breakpoint {
        Breakpoint { at, condition: None, log: None, temporary: false, ignore: 0, hits: 0 }
    }
}

/// The breakpoints, per program bank: a 64K bitmap for each bank that holds one (one bit test per
/// instruction), and each breakpoint's details.
#[derive(Clone, Default)]
pub struct Breakpoints {
    banks: [Option<Box<[u64; 1024]>>; 16],
    points: BTreeMap<CodeAt, Breakpoint>,
}

impl fmt::Debug for Breakpoints {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.points.keys()).finish()
    }
}

impl Breakpoints {
    /// A breakpoint at `addr` in `bank`.
    #[inline]
    pub fn contains_at(&self, bank: u8, addr: u16) -> bool {
        self.banks[bank as usize & 15].as_ref().is_some_and(|b| b[(addr >> 6) as usize] & (1 << (addr & 63)) != 0)
    }

    /// A breakpoint at `addr` on a one-bank image (bank 8).
    pub fn contains(&self, addr: u16) -> bool {
        self.contains_at(PLAIN_BANK, addr)
    }

    fn mark(&mut self, at: CodeAt, on: bool) {
        let map = self.banks[at.bank as usize & 15].get_or_insert_with(|| Box::new([0; 1024]));
        let bit = 1u64 << (at.addr & 63);
        if on {
            map[(at.addr >> 6) as usize] |= bit;
        } else {
            map[(at.addr >> 6) as usize] &= !bit;
        }
    }

    /// Sets (or replaces) a breakpoint.
    pub fn set(&mut self, bp: Breakpoint) {
        self.mark(bp.at, true);
        self.points.insert(bp.at, bp);
    }

    /// Removes the breakpoint at `at`; returns whether there was one.
    pub fn remove(&mut self, at: CodeAt) -> bool {
        self.mark(at, false);
        self.points.remove(&at).is_some()
    }

    /// Toggles a plain breakpoint at `addr` in `bank`; returns whether one is now set.
    pub fn toggle_at(&mut self, bank: u8, addr: u16) -> bool {
        let at = CodeAt::new(bank, addr);
        if self.remove(at) {
            false
        } else {
            self.set(Breakpoint::at(at));
            true
        }
    }

    /// Toggles the breakpoint at `addr` on a one-bank image (bank 8).
    pub fn toggle(&mut self, addr: u16) -> bool {
        self.toggle_at(PLAIN_BANK, addr)
    }

    pub fn clear(&mut self) {
        self.banks = Default::default();
        self.points.clear();
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Breakpoint> {
        self.points.values()
    }

    pub fn get(&self, at: CodeAt) -> Option<&Breakpoint> {
        self.points.get(&at)
    }
}

// ------------------------------------------------------------------------- watchpoints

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

    fn range(self, bank: Option<u8>, lo: u16, hi: u16) -> WatchRange {
        let (read, write, change) = match self {
            WatchOn::Read => (true, false, false),
            WatchOn::Write => (false, true, false),
            WatchOn::Change => (false, false, true),
            WatchOn::Access => (true, true, false),
        };
        WatchRange { bank, lo, hi, read, write, change }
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

/// A watchpoint: stops after an instruction that accesses `lo..=hi` (in `bank`) the way `on`
/// says. `bank` is `None` below 0x2000 and on an 8061.
#[derive(Clone, Debug, PartialEq)]
pub struct Watchpoint {
    pub bank: Option<u8>,
    pub lo: u16,
    pub hi: u16,
    pub on: WatchOn,
    /// Stops only when this holds (evaluated after the instruction).
    pub condition: Option<Expr>,
    pub hits: u64,
}

impl Watchpoint {
    fn covers(&self, a: &Access) -> bool {
        self.bank == a.bank && a.addr >= self.lo && a.addr <= self.hi && self.on.matches(a)
    }
}

// ------------------------------------------------------------------------- stops

/// Events that stop a run besides breakpoints and watchpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakOn {
    /// Breakpoints are checked at all (the UI's switch).
    pub breakpoints: bool,
    pub watchpoints: bool,
    pub illegal: bool,
    pub watchdog: bool,
    /// Interrupt sources whose entry stops a run: bit n for interrupt n (the 8061's vector cell
    /// 0x2010 + 2n, n 0-7; the 8065's priority n, 0-39).
    pub interrupts: u64,
}

impl Default for BreakOn {
    fn default() -> Self {
        BreakOn { breakpoints: true, watchpoints: true, illegal: true, watchdog: true, interrupts: 0 }
    }
}

/// Why a run stopped. Locations are [`Addr`]s: banked on an 8065.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// PC reached a breakpoint (before the instruction executes).
    Breakpoint { at: Addr },
    /// The instruction `access.by` accessed a watched byte.
    Watch { access: Access, banked: bool },
    /// An opcode the processor does not define; the CPU has moved past it.
    Illegal { at: Addr, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: Addr },
    /// Interrupt `source` was entered after the instruction at `from`; PC is the handler.
    Interrupt { source: u8, from: Addr },
    /// A step over or step out came back to its caller (PC is where it returned to).
    Returned,
    /// A run to an address reached it.
    Reached { at: Addr },
    /// A condition could not be evaluated (stops so the problem is seen); the error is in
    /// [`Debugger::last_error`].
    ConditionError { at: Addr },
    /// The module has no power (the key is Off or Acc, or VPWR browned out), so a step or an
    /// instruction-bounded run has nothing to execute.
    Unpowered,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let short = |a: &Addr| match a.bank {
            Some(b) => format!("{b}:{:04X}", a.addr),
            None => format!("{:04X}", a.addr),
        };
        match self {
            Stop::Breakpoint { at } => write!(f, "Breakpoint at {}", short(at)),
            Stop::Watch { access, banked } => {
                let what = if access.write { "Write" } else { "Read" };
                write!(f, "{what} of {} at {}", short(&access.at()), short(&access.by.addr(*banked)))
            }
            Stop::Illegal { at, op } => write!(f, "Illegal opcode {op:02X} at {}", short(at)),
            Stop::WatchdogReset { at } => write!(f, "Watchdog reset at {}", short(at)),
            Stop::Interrupt { source, from } => write!(f, "Interrupt {source} after {}", short(from)),
            Stop::Returned => write!(f, "Returned"),
            Stop::Reached { at } => write!(f, "Reached {}", short(at)),
            Stop::ConditionError { at } => write!(f, "Condition at {} failed", short(at)),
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
    /// Step over: a return that leaves SP at or above `sp`.
    Over { sp: u16 },
    /// Step out: a return that leaves SP above `sp`.
    Out { sp: u16 },
    /// Run to a location (stops before it executes).
    To(CodeAt),
}

/// A line a log point wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub at: CodeAt,
    pub states: u64,
    pub text: String,
}

/// Lines kept in the debug log (the oldest are dropped).
pub const MAX_LOG: usize = 1000;

// ------------------------------------------------------------------------- the debugger

/// Breakpoints, watchpoints and the run state around them (see the module docs).
#[derive(Clone)]
pub struct Debugger {
    pub breakpoints: Breakpoints,
    watchpoints: Vec<Watchpoint>,
    pub break_on: BreakOn,
    /// Where the machine came to rest after a debugger stop or a step (see the module docs).
    resume_at: Option<CodeAt>,
    /// Armed by [`Debugger::begin_run`] and [`Debugger::begin_step`]: the first instruction of
    /// the run skips the breakpoint check when it is here.
    skip_at: Option<CodeAt>,
    goal: Goal,
    /// Lines written by log points, oldest first, and how many were dropped.
    pub log: Vec<LogLine>,
    pub log_dropped: u64,
    /// The watch ranges changed since [`Debugger::install`] last copied them to a tap.
    dirty: bool,
    /// The error of the last condition that could not be evaluated ([`Stop::ConditionError`]).
    pub last_error: Option<String>,
    /// Keep a tap on the machine (and so the last writer of every byte below 0x2000) even with
    /// no watchpoint armed. A tap costs run speed (see the plan's DBG1 entry), so it is off by
    /// default.
    pub track_writes: bool,
}

impl Default for Debugger {
    fn default() -> Self {
        Debugger {
            breakpoints: Breakpoints::default(),
            watchpoints: Vec::new(),
            break_on: BreakOn::default(),
            resume_at: None,
            skip_at: None,
            goal: Goal::None,
            log: Vec::new(),
            log_dropped: 0,
            dirty: true,
            last_error: None,
            track_writes: false,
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

    // ---- watchpoints

    /// Adds a watchpoint (replacing one on the same range).
    pub fn set_watchpoint(&mut self, w: Watchpoint) {
        self.watchpoints.retain(|x| (x.bank, x.lo, x.hi) != (w.bank, w.lo, w.hi));
        self.watchpoints.push(w);
        self.watchpoints.sort_by_key(|w| (w.bank, w.lo, w.hi));
        self.dirty = true;
    }

    /// Removes the watchpoints that start at `lo` (in `bank`); returns how many.
    pub fn remove_watchpoint(&mut self, bank: Option<u8>, lo: u16) -> usize {
        let n = self.watchpoints.len();
        self.watchpoints.retain(|w| (w.bank, w.lo) != (bank, lo));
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

    /// Whether a run needs a tap: a watchpoint is armed, or writes are tracked.
    pub fn wants_tap(&self) -> bool {
        self.track_writes || (self.break_on.watchpoints && !self.watchpoints.is_empty())
    }

    /// Installs a tap on `cpu`'s bus if it has none, and copies the watch ranges to it when they
    /// changed (or the tap is new). Call before every run that [`Debugger::wants_tap`].
    pub fn install(&mut self, cpu: &mut Cpu) {
        let fresh = cpu.bus.tap.is_none();
        let tap = cpu.bus.tap.get_or_insert_with(|| Box::new(Tap::bare()));
        // A tap read heat put on keeps no writers until the debugger wants them; once kept, the
        // record stays until `track_writes` goes off.
        if self.wants_tap() {
            tap.keep_writers(true);
        }
        if fresh || self.dirty {
            let ranges = if self.break_on.watchpoints { self.watchpoints.iter().map(|w| w.on.range(w.bank, w.lo, w.hi)).collect() } else { Vec::new() };
            tap.set_ranges(ranges);
            self.dirty = false;
        }
        cpu.bus.sync_tap();
    }

    /// Whether anything besides the CPU events (illegal opcode, watchdog) can stop a run: the
    /// session runs a plain `run` with the debugger only then, so it keeps its old behaviour.
    pub fn armed(&self) -> bool {
        (self.break_on.breakpoints && !self.breakpoints.is_empty()) || (self.break_on.watchpoints && !self.watchpoints.is_empty()) || self.break_on.interrupts != 0 || self.goal != Goal::None
    }

    // ---- runs

    /// The machine was rebuilt (load, reset, key cycle, restore): nothing to resume, and the
    /// watch ranges go to the new machine's tap.
    pub fn machine_changed(&mut self) {
        self.resume_at = None;
        self.skip_at = None;
        self.goal = Goal::None;
        self.dirty = true;
    }

    /// The machine's tap was removed: the watch ranges go to the next one.
    pub fn tap_dropped(&mut self) {
        self.dirty = true;
    }

    /// A run begins (the user pressed Run): resume where the machine came to rest, if it did.
    pub fn begin_run(&mut self) {
        self.skip_at = self.resume_at;
    }

    /// A step begins at `at`: the instruction there runs even on a breakpoint.
    pub fn begin_step(&mut self, at: CodeAt) {
        self.skip_at = Some(at);
    }

    /// Sets what this run tries to reach (cleared when the run ends).
    pub fn set_goal(&mut self, goal: Goal) {
        self.goal = goal;
    }

    pub fn goal(&self) -> Goal {
        self.goal
    }

    /// Where a run would resume without reporting the breakpoint there.
    pub fn resume_at(&self) -> Option<CodeAt> {
        self.resume_at
    }

    /// A power-on edge inside a run: the module restarts at its reset address, where a breakpoint
    /// must fire.
    pub fn powered_up(&mut self) {
        self.skip_at = None;
    }

    /// Before the instruction at `at` executes. `first`: the run's first instruction. The common
    /// case (not the first instruction, no goal, no breakpoint bit at `at`) is one bit test.
    #[inline(always)]
    pub fn before(&mut self, cpu: &Cpu, at: CodeAt, first: bool, banked: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        if !first && self.goal == Goal::None && !(self.break_on.breakpoints && self.breakpoints.contains_at(at.bank, at.addr)) {
            return None;
        }
        self.before_slow(cpu, at, first, banked, ledger)
    }

    #[cold]
    #[inline(never)]
    fn before_slow(&mut self, cpu: &Cpu, at: CodeAt, first: bool, banked: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        if first {
            if let Some(s) = self.skip_at.take() {
                if s == at {
                    return None;
                }
            }
        }
        if let Goal::To(a) = self.goal {
            if a == at {
                return Some(Stop::Reached { at: at.addr(banked) });
            }
        }
        if !self.break_on.breakpoints || !self.breakpoints.contains_at(at.bank, at.addr) {
            return None;
        }
        self.check_breakpoint(cpu, at, banked, ledger)
    }

    #[cold]
    fn check_breakpoint(&mut self, cpu: &Cpu, at: CodeAt, banked: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        let bp = self.breakpoints.points.get_mut(&at)?;
        if let Some(c) = &bp.condition {
            match c.holds(cpu, ledger) {
                Ok(true) => {}
                Ok(false) => return None,
                Err(error) => {
                    self.last_error = Some(error.to_string());
                    return Some(Stop::ConditionError { at: at.addr(banked) });
                }
            }
        }
        bp.hits += 1;
        if bp.hits <= bp.ignore {
            return None;
        }
        if let Some(t) = &bp.log {
            let text = t.render(cpu, ledger);
            self.push_log(LogLine { at, states: cpu.bus.periph.states, text });
            return None;
        }
        if bp.temporary {
            self.breakpoints.remove(at);
        }
        Some(Stop::Breakpoint { at: at.addr(banked) })
    }

    fn push_log(&mut self, line: LogLine) {
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
            self.log_dropped += 1;
        }
        self.log.push(line);
    }

    /// After the instruction at `at` executed and returned `event`. `returned`: it was a return
    /// ([`is_return`], read before it executed). The common case (no watch hit, no CPU event, no
    /// return under a step goal) returns at once.
    #[inline(always)]
    pub fn after(&mut self, cpu: &mut Cpu, at: CodeAt, returned: bool, event: &Event, banked: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
        if matches!(event, Event::None) && !returned && cpu.bus.tap.as_deref().is_none_or(|t| t.hits.is_empty()) {
            return None;
        }
        self.after_slow(cpu, at, returned, event, banked, ledger)
    }

    #[cold]
    #[inline(never)]
    fn after_slow(&mut self, cpu: &mut Cpu, at: CodeAt, returned: bool, event: &Event, banked: bool, ledger: Option<&StrategyLedger>) -> Option<Stop> {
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
            for w in self.watchpoints.iter_mut().filter(|w| w.covers(&h)) {
                let ok = match &w.condition {
                    None => Ok(true),
                    Some(c) => c.holds(cpu, ledger),
                };
                match ok {
                    Ok(true) => {
                        w.hits += 1;
                        stop = Some(Stop::Watch { access: h, banked });
                        break;
                    }
                    Ok(false) => {}
                    Err(e) => {
                        error = Some(e.to_string());
                        stop = Some(Stop::ConditionError { at: Addr { bank: w.bank, addr: w.lo } });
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
        match *event {
            Event::Illegal { addr, op } if self.break_on.illegal => return Some(Stop::Illegal { at: CodeAt::new(at.bank, addr).addr(banked), op }),
            Event::WatchdogReset if self.break_on.watchdog => return Some(Stop::WatchdogReset { at: at.addr(banked) }),
            Event::Interrupt { bit, .. } if bit < 64 && self.break_on.interrupts >> bit & 1 == 1 => return Some(Stop::Interrupt { source: bit, from: at.addr(banked) }),
            _ => {}
        }
        match self.goal {
            Goal::Over { sp } if returned && cpu.sp() >= sp => Some(Stop::Returned),
            Goal::Out { sp } if returned && cpu.sp() > sp => Some(Stop::Returned),
            _ => None,
        }
    }

    /// A run ended after `ran` instructions with `stop`; `rest` is where the machine rests.
    /// `stepped`: the run was a step (a count of instructions) that ended without a stop.
    pub fn end(&mut self, ran: u64, stop: Option<&Stop>, rest: CodeAt, stepped: bool) {
        self.skip_at = None;
        self.goal = Goal::None;
        if ran > 0 {
            self.resume_at = None;
        }
        match stop {
            Some(Stop::Breakpoint { at }) => self.resume_at = Some(CodeAt::new(at.bank.unwrap_or(rest.bank), at.addr)),
            Some(Stop::Watch { .. } | Stop::Interrupt { .. } | Stop::Returned | Stop::Reached { .. } | Stop::ConditionError { .. }) => self.resume_at = Some(rest),
            Some(Stop::Illegal { .. } | Stop::WatchdogReset { .. } | Stop::Unpowered) => {}
            None if stepped => self.resume_at = Some(rest),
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

/// Whether the instruction about to execute is a return (`ret`, `reti`, or the 8065's `retei`).
#[inline]
pub fn is_return(cpu: &Cpu) -> bool {
    matches!(cpu.decode_at(cpu.pc).kind, Kind::Ret | Kind::Reti | Kind::Retei)
}

/// Where the instruction about to execute is: its fetch bank and address.
#[inline]
pub fn code_at(cpu: &Cpu) -> CodeAt {
    CodeAt::new(cpu.fetch_bank(), cpu.pc)
}

// ------------------------------------------------------------------------- the hook

/// The debugger in the one stepping loop ([`StepHook`]), around a front end's own hook `inner`
/// (the UI's trace and frame deadline; [`crate::runtime::NoHook`] for the session). It checks the
/// breakpoints before each instruction and collects watch hits, CPU events and the step goal after
/// it; the first stop ends the run and is left in [`DebugHook::stop`].
pub struct DebugHook<'a, H: StepHook> {
    pub dbg: &'a mut Debugger,
    pub ledger: Option<&'a StrategyLedger>,
    pub inner: H,
    /// The image has more than one bank: stops name the bank.
    pub banked: bool,
    /// The run is bounded by instructions (a step): with the module unpowered it stops at once
    /// with [`Stop::Unpowered`], as there is nothing to execute.
    pub by_instructions: bool,
    /// The instruction about to execute (set in `exec`), and whether it is a return.
    at: CodeAt,
    returned: bool,
    pub stop: Option<Stop>,
}

impl<'a, H: StepHook> DebugHook<'a, H> {
    pub fn new(dbg: &'a mut Debugger, ledger: Option<&'a StrategyLedger>, inner: H, banked: bool, by_instructions: bool) -> DebugHook<'a, H> {
        DebugHook { dbg, ledger, inner, banked, by_instructions, at: CodeAt::new(PLAIN_BANK, 0), returned: false, stop: None }
    }
}

impl<H: StepHook> StepHook for DebugHook<'_, H> {
    #[inline]
    fn before(&mut self, cpu: &Cpu, on: bool, n: u64) -> bool {
        if self.inner.before(cpu, on, n) {
            return true;
        }
        if !on {
            if self.by_instructions {
                self.stop = Some(Stop::Unpowered);
            }
            return self.by_instructions;
        }
        let at = code_at(cpu);
        match self.dbg.before(cpu, at, n == 0, self.banked, self.ledger) {
            Some(s) => {
                self.stop = Some(s);
                true
            }
            None => false,
        }
    }

    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        self.at = code_at(cpu);
        self.returned = matches!(self.dbg.goal(), Goal::Over { .. } | Goal::Out { .. }) && is_return(cpu);
        self.inner.exec(cpu);
    }

    #[inline]
    fn event(&mut self, cpu: &mut Cpu, event: &Event, pc: u16) -> bool {
        if self.inner.event(cpu, event, pc) {
            return true;
        }
        let at = CodeAt::new(self.at.bank, pc);
        match self.dbg.after(cpu, at, self.returned, event, self.banked, self.ledger) {
            Some(s) => {
                self.stop = Some(s);
                true
            }
            None => false,
        }
    }

    fn powered_up(&mut self, cpu: &Cpu) {
        self.dbg.powered_up();
        self.inner.powered_up(cpu);
    }

    fn out_of_time(&mut self) -> bool {
        self.inner.out_of_time()
    }
}

// ------------------------------------------------------------------------- call stack

/// One frame of the call stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The stack slot holding the return address.
    pub slot: u16,
    /// The return address, in the bank of the call that pushed it.
    pub ret: crate::program::Loc,
    /// The call that pushed it (`None` for an address pushed as a constant).
    pub call: Option<crate::program::Loc>,
    /// The called entry.
    pub target: Option<crate::program::Loc>,
    /// The functions holding the call (or the pushed address), by entry.
    pub caller: Vec<crate::program::Loc>,
}

/// The call stack from SP upwards: every stack word that is the return address of a call the
/// program database lists, or an entry the code pushes as a return address, innermost first. At
/// most `depth` words are read. Other stack words (saved registers, an interrupted PC) are
/// skipped. On an 8065 a return address names no bank: it is matched in the fetch bank first,
/// then in each other bank the image holds. INFERENCE: a data word equal to a return address
/// would read as a frame.
pub fn call_stack(cpu: &Cpu, prog: &Program, depth: usize) -> Vec<Frame> {
    let mut v = Vec::new();
    let sp = cpu.sp();
    let banks: Vec<Option<u8>> = match cpu.bus.x65.as_deref() {
        None => vec![None],
        Some(x) => {
            let fb = cpu.fetch_bank();
            std::iter::once(fb).chain((0..16u8).filter(|&b| b != fb && x.has_bank(b))).map(Some).collect()
        }
    };
    for k in 0..depth {
        let slot = sp.wrapping_add(2 * k as u16);
        if slot as usize >= TAP_RANGE {
            break;
        }
        let w = peek_data16(cpu, slot);
        for &b in &banks {
            let ret = loc_of(b, w);
            if let Some(c) = prog.call_returning_to(ret) {
                v.push(Frame { slot, ret, call: Some(c.site), target: Some(c.target), caller: prog.functions_at(c.site).iter().map(|f| f.entry).collect() });
                break;
            }
            if prog.function(ret).is_some_and(|f| f.origins.contains(&crate::program::Origin::Pushed)) {
                v.push(Frame { slot, ret, call: None, target: None, caller: prog.functions_at(ret).iter().map(|f| f.entry).collect() });
                break;
            }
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

    /// Runs up to `max` instructions with `d`, as the stepping loop does.
    fn run(cpu: &mut Cpu, d: &mut Debugger, max: u64) -> (u64, Option<Stop>) {
        d.install(cpu);
        let mut n = 0;
        let mut stop = None;
        let mut hook = DebugHook::new(d, None, crate::runtime::NoHook, false, false);
        while n < max {
            if hook.before(cpu, true, n) {
                break;
            }
            hook.exec(cpu);
            let pc = cpu.pc;
            let ev = cpu.step();
            n += 1;
            if hook.event(cpu, &ev, pc) {
                break;
            }
        }
        stop = hook.stop.or(stop);
        d.end(n, stop.as_ref(), code_at(cpu), false);
        (n, stop)
    }

    /// 2000: nop; 2001: nop; 2002: sjmp 2000
    const SPIN: &[u8] = &[0xFF, 0xFF, 0x27, 0xFC];

    fn bp(addr: u16) -> Stop {
        Stop::Breakpoint { at: Addr::plain(addr) }
    }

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
        assert_eq!(v("bank"), 8.0);
        assert_eq!(v("1 < 2 || 1 / 0"), 1.0);
        assert!(Expr::parse("1 +").is_err());
        assert!(Expr::parse("byte 3").is_err());
        assert!(Expr::parse("rpm").is_err());
        assert!(Expr::parse("ram.rpm").unwrap().eval(&cpu, None).unwrap_err().to_string().contains("no RAM entry"));
        assert!(Expr::parse("1 / 0").unwrap().eval(&cpu, None).is_err());
    }

    #[test]
    fn parsing_is_bounded() {
        let deep = format!("{}1{}", "(".repeat(MAX_DEPTH + 1), ")".repeat(MAX_DEPTH + 1));
        assert_eq!(Expr::parse(&deep), Err(ExprError::TooDeep));
        let ok = format!("{}1{}", "(".repeat(MAX_DEPTH - 1), ")".repeat(MAX_DEPTH - 1));
        assert!(Expr::parse(&ok).is_ok());
        assert_eq!(Expr::parse(&"-".repeat(MAX_DEPTH + 2)), Err(ExprError::TooDeep));
        assert_eq!(Expr::parse(&"1+".repeat(MAX_EXPR_LEN)), Err(ExprError::TooLong));
    }

    #[test]
    fn breakpoints_stop_before_and_resume_once() {
        let mut cpu = machine(SPIN);
        let mut d = Debugger::new();
        d.breakpoints.toggle(0x2002);
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100), (2, Some(bp(0x2002))));
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100), (3, Some(bp(0x2002))));
        // Without begin_run the check fires at once.
        assert_eq!(run(&mut cpu, &mut d, 100), (0, Some(bp(0x2002))));
    }

    #[test]
    fn conditions_ignore_counts_temporaries_and_log_points() {
        let mut cpu = machine(SPIN);
        let mut d = Debugger::new();
        let at = |a| CodeAt::new(PLAIN_BANK, a);
        d.breakpoints.set(Breakpoint { ignore: 2, ..Breakpoint::at(at(0x2001)) });
        d.begin_run();
        // Passes 1 and 2 are ignored; the third stops (two loops of three instructions).
        assert_eq!(run(&mut cpu, &mut d, 100).0, 7);
        assert_eq!(d.breakpoints.get(at(0x2001)).unwrap().hits, 3);
        d.breakpoints.clear();
        d.breakpoints.set(Breakpoint { condition: Some(Expr::parse("t > 1").unwrap()), ..Breakpoint::at(at(0x2000)) });
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 1000).1, None, "the condition never holds this early");
        d.breakpoints.clear();
        d.breakpoints.set(Breakpoint { log: Some(Template::parse("pc={pc} sp {sp}").unwrap()), ..Breakpoint::at(at(0x2000)) });
        run(&mut cpu, &mut d, 9);
        assert_eq!(d.log.len(), 3);
        assert_eq!(d.log[0].text, format!("pc={} sp {}", 0x2000, 0x1F0));
        d.breakpoints.clear();
        d.breakpoints.set(Breakpoint { temporary: true, ..Breakpoint::at(at(0x2002)) });
        d.begin_run();
        assert_eq!(run(&mut cpu, &mut d, 100).1, Some(bp(0x2002)));
        assert!(!d.breakpoints.contains(0x2002));
    }

    #[test]
    fn watchpoints_and_the_last_writer() {
        // 2000: ldb R30,#5; 2003: stb R30,[R0+180]; 2008: stb R30,[R0+180]; 200d: ldb R31,[R0+180];
        // 2012: sjmp 2012
        let code = [0xB1, 0x05, 0x30, 0xC7, 0x01, 0x80, 0x01, 0x30, 0xC7, 0x01, 0x80, 0x01, 0x30, 0xB3, 0x01, 0x80, 0x01, 0x31, 0x27, 0xFE];
        let mut cpu = machine(&code);
        cpu.bus.write8(0x180, 0);
        let mut d = Debugger::new();
        d.set_watchpoint(Watchpoint { bank: None, lo: 0x180, hi: 0x180, on: WatchOn::Change, condition: None, hits: 0 });
        let (n, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!(n, 2);
        let by = |a| CodeAt::new(PLAIN_BANK, a);
        assert_eq!(stop, Some(Stop::Watch { access: Access { bank: None, addr: 0x180, write: true, old: 0, new: 5, by: by(0x2003) }, banked: false }));
        // The second store writes the same value: no change, no stop. The read stops a read watch.
        d.set_watchpoint(Watchpoint { bank: None, lo: 0x180, hi: 0x180, on: WatchOn::Read, condition: None, hits: 0 });
        let (_, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!(stop, Some(Stop::Watch { access: Access { bank: None, addr: 0x180, write: false, old: 5, new: 5, by: by(0x200D) }, banked: false }));
        let tap = cpu.bus.tap.as_deref().unwrap();
        assert_eq!(tap.last_writer(0x180).map(|w| w.by), Some(by(0x2008)));
        assert_eq!(tap.last_writer(0x31).map(|w| w.by), Some(by(0x200D)));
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
        d.begin_step(code_at(&cpu));
        d.set_goal(Goal::Over { sp: cpu.sp() });
        let (n, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!((n, stop, cpu.pc), (5, Some(Stop::Returned), 0x2003));
        // From inside the inner routine, step out returns to 2013.
        let mut cpu = machine(&code);
        let mut d = Debugger::new();
        d.set_goal(Goal::To(CodeAt::new(PLAIN_BANK, 0x2020)));
        run(&mut cpu, &mut d, 100);
        assert_eq!(cpu.pc, 0x2020);
        d.begin_step(code_at(&cpu));
        d.set_goal(Goal::Out { sp: cpu.sp() });
        let (_, stop) = run(&mut cpu, &mut d, 100);
        assert_eq!((stop, cpu.pc), (Some(Stop::Returned), 0x2013));
    }
}
