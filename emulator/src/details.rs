//! Lookup details: everything the emulator knows about one calibration table or curve the
//! strategy reads, as one bundle a person or an LLM can define it from (the "copy details"
//! action, `docs/plans/ledger-format.md` §4.20, `docs/plans/definition-workbench.md` §2).
//!
//! A bundle holds:
//! - the strategy key and calibration id, the image, and the ledger entry if there is one;
//! - the address, the layout the lookup record shows (columns and rows read for a table; width
//!   and signs for a curve) and the raw cells or points;
//! - every call site the run recorded ([`crate::census::lookup_returns`]: the return addresses
//!   on the stack, under the PSW image where a lookup entry pushed one first, banked on an 8065)
//!   with the disassembly around it, decoded in the call's bank,
//!   and for each lookup argument (table address, column count, row and column positions; curve
//!   address and input) the nearest instruction before the call that writes it and where its
//!   value comes from: a RAM variable with its value now, a constant, or the output of an earlier
//!   lookup call;
//! - the lookup routine's entry (the short code from the call target to the hooked routine,
//!   where a signed lookup sets the sign flags), up to the first unconditional jump;
//! - the stores after each call, with the other instructions that read the stored address;
//! - a ledger entry template in the ledger format: the ledger's own entry, every key as the file
//!   has it, when there is one; otherwise the layout pre-filled, the rest left as commented lines
//!   for the author (an unknown value is never written as a guess, ledger-format §2.3).
//!
//! Labels: the layout and the call sites are FACT (the run's lookup record and the ROM bytes).
//! The argument sources and the stores are INFERENCE: the nearest write before the call in the
//! reached code (`identity::CodeMap`), with base registers read now, not at the call. The
//! result register is not in the lookup record, so the stores after a call are candidates.
//!
//! Deterministic: the same machine state gives the same bundle, byte for byte (no hash maps, no
//! wall-clock time).

use crate::addr::Addr;
use crate::cpu::Cpu;
use crate::decode::{AOp, AluOp, Instr, Kind, LdKind, Size, UnOp};
use crate::identity::{CodeMap, Identity};
use crate::ledger::{FunctionEntry, RamEntry, RamLoc, StrategyLedger, TableEntry};
use crate::program::{addr_of, loc_of, Program};
use crate::session::{hex, Value};
use crate::tables::{self, Definition, TableCursor, Width};
use crate::toml::{Entry as TomlEntry, Value as TomlValue};
use std::fmt::Write as _;

/// A table (2-D byte cells) or a curve (1-D function of (X, Y) pairs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupKind {
    Table,
    Function,
}

impl LookupKind {
    /// The protocol name, as in the ledger's sections: `table` or `function`.
    pub fn name(self) -> &'static str {
        match self {
            LookupKind::Table => "table",
            LookupKind::Function => "function",
        }
    }

    pub fn parse(s: &str) -> Option<LookupKind> {
        match s {
            "table" => Some(LookupKind::Table),
            "function" => Some(LookupKind::Function),
            _ => None,
        }
    }
}

/// What a bundle is built from: the machine, its lookup record, its reached code and identity,
/// and the ledger verified for its strategy (if any).
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub cpu: &'a Cpu,
    pub cursor: &'a TableCursor,
    pub code: &'a CodeMap,
    pub identity: &'a Identity,
    pub ledger: Option<&'a StrategyLedger>,
    /// The ledger withholds its definition from this image (`definition_differs`,
    /// `docs/plans/ledger-format.md` §5.2): its table and curve entries are not used (no entry, no
    /// name, no entry template), and its RAM names still are.
    pub definition_withheld: bool,
    /// The image's file name.
    pub image: &'a str,
    /// The program database, when there is one: it matches return addresses to their calls
    /// (inline arguments and banks included) and finds instruction starts in any bank.
    pub prog: Option<&'a Program>,
    /// The bank code is decoded in (an 8065: a call site's); `None`: the bank fetched from now.
    pub bank: Option<u8>,
}

/// The instruction at `a`, in the scope's bank.
fn dec(s: &Scope, a: u16) -> Instr {
    match s.bank {
        Some(b) if s.cpu.bus.x65.is_some() => s.cpu.decode_in_bank(b, a),
        _ => s.cpu.decode_at(a),
    }
}

/// Whether `a` starts a reached instruction, in the scope's bank (the program database's
/// instructions where the scope names a bank, else the identity walk's).
fn is_start(s: &Scope, a: u16) -> bool {
    match (s.bank, s.prog) {
        (Some(b), Some(p)) if p.banked => p.instr(loc_of(Some(b), a)).is_some(),
        _ => s.code.is_start(a),
    }
}

/// Instructions shown before a call, and scanned for the lookup's arguments.
const BEFORE: usize = 10;
/// Instructions shown after a call (the output consumer).
const AFTER: usize = 10;
/// Longest lookup-routine entry shown (bytes from the call target to the hooked instruction).
const MAX_ENTRY: u16 = 32;
/// Reads listed per stored address.
const MAX_READS: usize = 12;

/// The lookups the run has read that the definition does not have (the UI's Undefined lists),
/// tables first, each by address.
pub fn undefined(cursor: &TableCursor, def: Option<&Definition>) -> Vec<(LookupKind, u16)> {
    let tables = cursor.tables().into_iter().filter(|(a, _)| def.is_none_or(|d| d.table_at(*a).is_none())).map(|(a, _)| (LookupKind::Table, a));
    let functions = cursor.functions().into_iter().filter(|(a, _)| def.is_none_or(|d| d.function_at(*a).is_none())).map(|(a, _)| (LookupKind::Function, a));
    tables.chain(functions).collect()
}

/// The kind of the lookup at `addr`: what the run read there, else what the ledger defines.
/// `None` when neither (or both, a table and a curve at one address, which needs `kind`).
pub fn kind_at(s: &Scope, addr: u16) -> Option<LookupKind> {
    let table = s.cursor.get(addr).is_some() || table_entry(s, addr).is_some();
    let function = s.cursor.get_fn(addr).is_some() || function_entry(s, addr).is_some();
    match (table, function) {
        (true, false) => Some(LookupKind::Table),
        (false, true) => Some(LookupKind::Function),
        _ => None,
    }
}

/// The ledger whose table and curve entries apply to this image: none when it withholds them.
fn entries<'a>(s: &Scope<'a>) -> Option<&'a StrategyLedger> {
    s.ledger.filter(|_| !s.definition_withheld)
}

/// The end of a refusal: why the ledger gives nothing at the address.
fn none_defined(s: &Scope) -> &'static str {
    if s.ledger.is_some() && s.definition_withheld { "the ledger's definition is withheld from this image" } else { "none in the ledger" }
}

fn table_entry<'a>(s: &Scope<'a>, addr: u16) -> Option<&'a TableEntry> {
    entries(s)?.tables.iter().find(|t| t.def.addr == addr)
}

fn function_entry<'a>(s: &Scope<'a>, addr: u16) -> Option<&'a FunctionEntry> {
    entries(s)?.functions.iter().find(|f| f.def.addr == addr)
}

// ------------------------------------------------------------------------------ the bundle

/// One disassembled instruction.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub addr: u16,
    pub bytes: String,
    pub text: String,
}

/// Where a lookup argument's value comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// The writer reads a register or memory location: its address, width, value now and its
    /// ledger name (`ram.<id>`, or a calibration entry for ROM).
    Memory { addr: u16, word: bool, value: u16, name: Option<String> },
    /// A constant in the instruction.
    Constant(u16),
    /// A base register plus a constant (`ad3w R38,Rf4,18a`): the address it forms now.
    Address { base: u8, base_value: u16, offset: u16, addr: u16, name: Option<String> },
    /// The register was last written by a call before this one: the lookup that call made (when
    /// the run recorded it) and the ledger entry of that lookup.
    Call { at: u16, target: u16, lookup: Option<(LookupKind, u16)>, name: Option<String> },
    /// Nothing writes it in the instructions scanned.
    NotFound,
}

/// One argument of a lookup call.
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    /// `table address`, `columns`, `row`, `column`, `function address`, `input`.
    pub what: &'static str,
    /// The register(s) the lookup routine takes it in, as the listing writes them.
    pub reg: String,
    /// The instruction that writes it, if one is found before the call.
    pub writer: Option<Line>,
    pub source: Source,
    /// When the writer copies another register (`ldb R32,R38`), where that one comes from.
    pub via: Option<Source>,
}

/// A store after a call, with the other instructions that read the stored address.
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub at: Line,
    pub addr: u16,
    pub word: bool,
    pub value: u16,
    pub name: Option<String>,
    /// Reached instructions that read `addr`, ascending, at most [`MAX_READS`].
    pub reads: Vec<u16>,
    pub reads_total: usize,
}

/// A call of the lookup.
#[derive(Clone, Debug, PartialEq)]
pub struct CallSite {
    /// The call instruction (`None`: the return address follows no call).
    pub call: Option<u16>,
    pub target: Option<u16>,
    /// The return address the run recorded.
    pub ret: u16,
    /// The bank the call and the return are in (an 8065, where the stack says).
    pub bank: Option<u8>,
    pub before: Vec<Line>,
    pub after: Vec<Line>,
    pub args: Vec<Arg>,
    pub stores: Vec<Store>,
}

/// The lookup record's view of one table or curve, and where the bundle stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Details {
    pub kind: LookupKind,
    pub addr: u16,
    /// The bank the strategy read it in (an 8065 image; EEC-V V3d), shown as `1:0x2132`.
    pub bank: Option<u8>,
    pub image: String,
    pub strategy: String,
    pub calibration: String,
    /// The verified ledger: (key, strategy name, source path).
    pub ledger: Option<(String, String, String)>,
    /// The ledger entry: `table.<id>` or `function.<id>`, and its name.
    pub entry: Option<(String, String)>,
    pub time_s: f64,
    /// Reads of it since the last load, reset or key cycle, and the last one's time.
    pub count: u64,
    pub last_s: Option<f64>,
    /// Tables: column count passed, rows read (highest row + 1), last position (row, column),
    /// and the rows and columns of the ledger entry.
    pub cols: Option<u8>,
    pub rows_seen: Option<usize>,
    pub position: Option<(f64, f64)>,
    pub defined_dims: Option<(usize, usize)>,
    /// Curves: word or byte pairs, input signed, output signed (when the search shows it), last
    /// raw input.
    pub word: Option<bool>,
    pub x_signed: Option<bool>,
    pub y_signed: Option<bool>,
    pub input: Option<u16>,
    /// Raw unsigned cells, row-major (tables), or raw unsigned (X, Y) pairs as stored, X
    /// descending (curves).
    pub cells: Vec<Vec<u16>>,
    pub calls: Vec<CallSite>,
    /// The lookup routine's entry, from each distinct call target to the hooked instruction.
    pub entry_code: Vec<(u16, Vec<Line>)>,
    /// The ledger entry template (TOML).
    pub template: String,
}

/// Builds the bundle for the `kind` lookup at `addr` (`None`: the kind the run or the ledger
/// gives, [`kind_at`]). Refused when the run has not read it and the ledger does not define it.
pub fn details(s: &Scope, addr: u16, kind: Option<LookupKind>) -> Result<Details, String> {
    let kind = match kind.or_else(|| kind_at(s, addr)) {
        Some(k) => k,
        None if s.cursor.get(addr).is_some() || table_entry(s, addr).is_some() => {
            return Err(format!("0x{addr:04X} is both a table and a curve; give the kind (table or function)"));
        }
        None => return Err(format!("0x{addr:04X}: no table or curve read there since the last load, reset or key cycle, and {}", none_defined(s))),
    };
    let cpu = s.cpu;
    let id = s.identity;
    let mut d = Details {
        bank: None,
        kind,
        addr,
        image: s.image.to_string(),
        strategy: id.key().to_string(),
        calibration: id.calibration.to_string(),
        ledger: s.ledger.map(|l| (l.key.to_string(), l.strategy.clone(), l.source.clone())),
        entry: None,
        time_s: cpu.bus.periph.states as f64 / cpu.states_per_second() as f64,
        count: 0,
        last_s: None,
        cols: None,
        rows_seen: None,
        position: None,
        defined_dims: None,
        word: None,
        x_signed: None,
        y_signed: None,
        input: None,
        cells: Vec::new(),
        calls: Vec::new(),
        entry_code: Vec::new(),
        template: String::new(),
    };
    let sps = cpu.states_per_second() as f64;
    let secs = |state: u64| state as f64 / sps;
    let hooks = s.cursor.hooks();
    let hook = match kind {
        LookupKind::Table => {
            let hit = s.cursor.get(addr);
            let e = table_entry(s, addr);
            if hit.is_none() && e.is_none() {
                return Err(format!("0x{addr:04X}: no table read there since the last load, reset or key cycle, and {}", none_defined(s)));
            }
            d.entry = e.map(|e| (format!("table.{}", e.id), e.def.name.clone()));
            d.defined_dims = e.map(|e| (e.def.nrows(), e.def.ncols()));
            if let Some(h) = hit {
                d.count = h.count;
                d.last_s = Some(secs(h.state));
                d.cols = Some(h.ncols);
                d.rows_seen = Some(h.max_row as usize + 1);
                d.position = Some((h.row, h.col));
            }
            let (rows, cols) = d.defined_dims.unwrap_or((d.rows_seen.unwrap_or(1), d.cols.unwrap_or(1).max(1) as usize));
            d.bank = hit.and_then(|h| h.bank).or(e.and_then(|e| e.def.bank));
            let at = crate::addr::Addr { bank: d.bank, addr };
            d.cells = (0..rows).map(|r| (0..cols).map(|c| cpu.bus.peek_at(at.offset((r * cols + c) as u16)) as u16).collect()).collect();
            hooks.table.map(|h| h.pc)
        }
        LookupKind::Function => {
            let hit = s.cursor.get_fn(addr);
            let e = function_entry(s, addr);
            if hit.is_none() && e.is_none() {
                return Err(format!("0x{addr:04X}: no curve read there since the last load, reset or key cycle, and {}", none_defined(s)));
            }
            d.entry = e.map(|e| (format!("function.{}", e.id), e.def.name.clone()));
            let word = hit.map_or_else(|| e.is_some_and(|e| e.def.width == Width::Word), |h| h.word);
            let x_signed = hit.map_or_else(|| e.is_some_and(|e| e.def.x_signed), |h| h.x_signed);
            let y_signed = match hit {
                Some(h) => h.y_signed,
                None => e.map(|e| e.def.y_signed),
            };
            d.word = Some(word);
            d.x_signed = Some(x_signed);
            d.y_signed = y_signed;
            if let Some(h) = hit {
                d.count = h.count;
                d.last_s = Some(secs(h.state));
                d.input = Some(h.input);
            }
            let width = if word { Width::Word } else { Width::Byte };
            // Raw unsigned pairs as stored (X descending), where `read_function` stops.
            d.bank = hit.and_then(|h| h.bank).or(e.and_then(|e| e.def.bank));
            let bank = d.bank;
            let n = tables::read_function(&cpu.bus, crate::addr::Addr { bank, addr }, width, x_signed, y_signed.unwrap_or(false)).len();
            let step = if word { 4u16 } else { 2 };
            let peek = |a: u16| cpu.bus.peek_at(crate::addr::Addr { bank, addr: a });
            let raw = |a: u16| match (bank, word) {
                (None, true) => cpu.bus.peek16(a),
                (None, false) => cpu.bus.peek8(a) as u16,
                (Some(_), true) => u16::from_le_bytes([peek(a), peek(a.wrapping_add(1))]),
                (Some(_), false) => peek(a) as u16,
            };
            d.cells = (0..n as u16).map(|i| addr.wrapping_add(i * step)).map(|a| vec![raw(a), raw(a.wrapping_add(step / 2))]).collect();
            if word { hooks.word_fn } else { hooks.byte_fn }.map(|h| h.entry)
        }
    };
    // Call sites, each with its code (in its bank) and the arguments' sources.
    for r in crate::census::lookup_returns(s.prog, s.cursor, addr) {
        let sb = Scope { bank: r.bank, ..*s };
        let s = &sb;
        let ret = r.addr;
        let site = match s.prog.and_then(|p| crate::census::call_for_return(p, r)) {
            Some(c) => Some((addr_of(c.site), addr_of(c.target))),
            None => hook.and_then(|h| tables::call_site_in(cpu, r.bank, ret, h)),
        };
        let (call, target) = (site.map(|c| c.0), site.map(|c| c.1));
        let before = call.map_or_else(Vec::new, |pc| back_lines(s, pc, BEFORE));
        let after = forward_lines(s, ret, AFTER);
        let args = call.map_or_else(Vec::new, |pc| arguments(s, kind, d.word.unwrap_or(false), pc));
        let stores = after.iter().filter_map(|l| store(s, l)).collect();
        if let (Some(t), Some(h)) = (target, hook) {
            if t < h && h - t <= MAX_ENTRY && !d.entry_code.iter().any(|(e, _)| *e == t) {
                d.entry_code.push((t, range_lines(s, t, h)));
            }
        }
        d.calls.push(CallSite { call, target, ret, bank: r.bank, before, after, args, stores });
    }
    d.calls.sort_by_key(|c| (c.bank, c.call.unwrap_or(c.ret), c.ret));
    d.entry_code.sort_by_key(|e| e.0);
    d.template = template(s, &d);
    Ok(d)
}

// ------------------------------------------------------------------------------ static calls

/// A 2-D table lookup call found in the reached code, with no run: the call, the routine entry it
/// calls, and the table address and column count where the nearest instruction before the call
/// that writes them loads an immediate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaticTableCall {
    pub call: u16,
    pub target: u16,
    /// The table address: a constant (`Ok`), or the instruction text that forms it from a
    /// register (`Err`, `ad3w R38,Rfc,172`), or `Err("")` when no writer is found.
    pub addr: Result<u16, String>,
    /// The column count when it is a constant.
    pub ncols: Option<u16>,
}

/// Whether the code from `t` reaches `hook` by falling through and unconditional jumps alone,
/// within 16 instructions (an entry of the lookup routine: `UTabLu16`, `STabLookup`).
fn enters(cpu: &Cpu, t: u16, hook: u16) -> bool {
    let mut a = t;
    for _ in 0..16 {
        if a == hook {
            return true;
        }
        let i = cpu.decode_at(a);
        a = match i.kind {
            Kind::Sjmp { target } | Kind::Jump { target } => target,
            Kind::Ld { .. } | Kind::Alu2 { .. } | Kind::Alu3 { .. } | Kind::Unary { .. } | Kind::Shift { .. } | Kind::St { .. } => a.wrapping_add((i.len as u16).max(1)),
            _ => return false,
        };
    }
    false
}

/// Every call of the 2-D table lookup routine in the reached code (`s.code`), in address order,
/// with what the instructions before each call say about its arguments ([`StaticTableCall`]).
/// Empty when [`tables::find_hooks`] finds no table routine. Static: base registers are not
/// known without a run, so an address formed from one is given as its instruction.
pub fn static_table_calls(s: &Scope) -> Vec<StaticTableCall> {
    let Some(h) = s.cursor.hooks().table else { return Vec::new() };
    let mut entries: Vec<(u16, bool)> = Vec::new();
    let mut out = Vec::new();
    for pc in s.code.starts() {
        let ins = s.cpu.decode_at(pc);
        let Some(t) = is_call(&ins) else { continue };
        let entry = match entries.iter().find(|(e, _)| *e == t) {
            Some(&(_, yes)) => yes,
            None => {
                let yes = t == h.pc || (t < h.pc && h.pc - t <= MAX_ENTRY && enters(s.cpu, t, h.pc));
                entries.push((t, yes));
                yes
            }
        };
        if !entry {
            continue;
        }
        let args = arguments(s, LookupKind::Table, false, pc);
        // A constant only when the nearest writer loads an immediate (`ldw R38,9bf0`,
        // `ldzbw R34,a`); an instruction that changes the register by a constant (`an2b`,
        // `ad2w`, a shift after the load) leaves its value unknown without a run.
        let constant = |a: &Arg| match (&a.source, &a.writer) {
            (Source::Constant(v), Some(w)) if matches!(s.cpu.decode_at(w.addr).kind, Kind::Ld { a: AOp::Imm(_), .. }) => Some(*v),
            _ => None,
        };
        let addr = match args.first() {
            Some(a) => constant(a).ok_or_else(|| a.writer.as_ref().map_or_else(String::new, |w| w.text.clone())),
            None => Err(String::new()),
        };
        let ncols = args.get(1).and_then(constant);
        out.push(StaticTableCall { call: pc, target: t, addr, ncols });
    }
    out
}

// ------------------------------------------------------------------------------ code

fn line(s: &Scope, ins: &Instr) -> Line {
    let len = (ins.len as u16).max(1);
    let byte = |a: u16| match s.bank {
        Some(b) if s.cpu.bus.x65.is_some() => s.cpu.bus.peek_at(Addr { bank: Some(b), addr: a }),
        _ => s.cpu.bus.peek8(a),
    };
    let bytes: Vec<String> = (0..len).map(|i| format!("{:02x}", byte(ins.addr.wrapping_add(i)))).collect();
    Line { addr: ins.addr, bytes: bytes.join(" "), text: ins.to_string() }
}

/// The reached instruction that ends right before `pc`, if any.
fn prev_instr(s: &Scope, pc: u16) -> Option<Instr> {
    (1..=7u16).filter_map(|back| pc.checked_sub(back)).filter(|&a| is_start(s, a)).map(|a| dec(s, a)).find(|i| i.addr.wrapping_add(i.len as u16) == pc)
}

/// Up to `n` reached instructions before `pc`, then `pc` itself, in address order.
fn back_lines(s: &Scope, pc: u16, n: usize) -> Vec<Line> {
    let mut v = vec![line(s, &dec(s, pc))];
    let mut at = pc;
    while v.len() <= n {
        let Some(i) = prev_instr(s, at) else { break };
        at = i.addr;
        v.push(line(s, &i));
    }
    v.reverse();
    v
}

/// Up to `n` instructions from `pc`, stopping after a return or an unconditional jump.
fn forward_lines(s: &Scope, pc: u16, n: usize) -> Vec<Line> {
    let mut v = Vec::new();
    let mut a = pc;
    for _ in 0..n {
        let i = dec(s, a);
        v.push(line(s, &i));
        if matches!(i.kind, Kind::Ret | Kind::Reti | Kind::Jump { .. } | Kind::Sjmp { .. } | Kind::Illegal(_)) {
            break;
        }
        match a.checked_add((i.len as u16).max(1)) {
            Some(n) => a = n,
            None => break,
        }
    }
    v
}

/// The instructions from `from` up to (not including) `to`, stopping after a return or an
/// unconditional jump (the code after it is not on this path).
fn range_lines(s: &Scope, from: u16, to: u16) -> Vec<Line> {
    let mut v = Vec::new();
    let mut a = from;
    while a < to && v.len() < 16 {
        let i = dec(s, a);
        v.push(line(s, &i));
        if matches!(i.kind, Kind::Ret | Kind::Reti | Kind::Jump { .. } | Kind::Sjmp { .. } | Kind::Illegal(_)) {
            break;
        }
        a = a.wrapping_add((i.len as u16).max(1));
    }
    v
}

/// The register bytes an instruction writes: (first, count).
fn writes(i: &Instr) -> Option<(u8, u8)> {
    let n = |s: Size| s.bytes() as u8;
    match i.kind {
        Kind::Ld { kind: LdKind::Ldb, b, .. } => Some((b, 1)),
        Kind::Ld { b, .. } => Some((b, 2)),
        Kind::Alu3 { op: AluOp::Mul, size, d, .. } => Some((d, 2 * n(size))),
        Kind::Alu3 { size, d, .. } => Some((d, n(size))),
        Kind::Alu2 { op: AluOp::Cmp, .. } => None,
        Kind::Alu2 { op: AluOp::Mul | AluOp::Div, size, b, .. } => Some((b, 2 * n(size))),
        Kind::Alu2 { size, b, .. } => Some((b, n(size))),
        Kind::Unary { op: UnOp::Sex, size, reg } => Some((reg, 2 * n(size))),
        Kind::Unary { size, reg, .. } | Kind::Shift { size, reg, .. } => Some((reg, n(size))),
        Kind::Pop { a: AOp::Direct(r) } => Some((r, 2)),
        Kind::St { a: AOp::Direct(r), size, .. } => Some((r, n(size))),
        Kind::Djnz { reg, .. } => Some((reg, 1)),
        _ => None,
    }
}

fn overlaps(w: (u8, u8), r: (u8, u8)) -> bool {
    let (a0, a1) = (w.0 as u16, w.0 as u16 + w.1 as u16);
    let (b0, b1) = (r.0 as u16, r.0 as u16 + r.1 as u16);
    a0 < b1 && b0 < a1
}

fn is_call(i: &Instr) -> Option<u16> {
    match i.kind {
        Kind::Call { target } | Kind::Scall { target } => Some(target),
        _ => None,
    }
}

/// The pointer register an auto-increment operand (`[R32++]`) advances.
fn inc_ptr(i: &Instr) -> Option<u8> {
    match i.kind {
        Kind::Ld { a: AOp::IndirectInc(r), .. } | Kind::Alu2 { a: AOp::IndirectInc(r), .. } | Kind::Alu3 { a: AOp::IndirectInc(r), .. } | Kind::St { a: AOp::IndirectInc(r), .. } => Some(r),
        _ => None,
    }
}

/// The register bytes a called routine writes: its code from `target` decoded in address order
/// up to the return that ends it (one with no forward branch of the routine past it), and, while
/// `depth` allows, the routines it calls. A forward jump further than 256 bytes ends the scan.
fn routine_writes(s: &Scope, target: u16, depth: u8) -> Vec<(u8, u8)> {
    let mut out = Vec::new();
    let (mut a, mut reach) = (target, target);
    for _ in 0..200 {
        let i = dec(s, a);
        out.extend(writes(&i));
        out.extend(inc_ptr(&i).map(|r| (r, 2)));
        let next = a.wrapping_add((i.len as u16).max(1));
        match i.kind {
            Kind::Jcc { target: t, .. } | Kind::JBit { target: t, .. } | Kind::Djnz { target: t, .. } | Kind::Sjmp { target: t } | Kind::Jump { target: t } if t > a => {
                if t - a > 256 {
                    break;
                }
                reach = reach.max(t);
            }
            Kind::Call { target: t } | Kind::Scall { target: t } if depth > 0 => out.extend(routine_writes(s, t, depth - 1)),
            _ => {}
        }
        if next <= a || (matches!(i.kind, Kind::Ret | Kind::Reti | Kind::Illegal(_)) && next > reach) {
            break;
        }
        a = next;
    }
    out
}

/// The nearest writer of `reg` scanning back from `pc` (not included) within `n` reached
/// instructions: the writing instruction, or a call whose routine writes the register (it may be
/// that call's result), or nothing. Calls whose routines leave the register alone are passed
/// over. Stops where the code before cannot fall through (a return or an unconditional jump).
fn find_writer(s: &Scope, pc: u16, reg: (u8, u8), n: usize) -> (Option<Instr>, Option<Instr>) {
    let mut at = pc;
    for _ in 0..n {
        let Some(i) = prev_instr(s, at) else { break };
        if matches!(i.kind, Kind::Ret | Kind::Reti | Kind::Jump { .. } | Kind::Sjmp { .. }) {
            break;
        }
        if let Some(t) = is_call(&i) {
            if routine_writes(s, t, 1).into_iter().any(|w| overlaps(w, reg)) {
                return (None, Some(i));
            }
        } else if writes(&i).is_some_and(|w| overlaps(w, reg)) {
            return (Some(i), None);
        }
        at = i.addr;
    }
    (None, None)
}

/// Whether `i` changes `reg` from its own value (a shift, an increment, `ad2w R38,...`), so the
/// value still comes from the register's earlier writer.
fn in_place(i: &Instr, reg: (u8, u8)) -> bool {
    match i.kind {
        Kind::Unary { op: UnOp::Clr, .. } => false,
        Kind::Unary { reg: r, size, .. } | Kind::Shift { reg: r, size, .. } => overlaps((r, size.bytes() as u8), reg),
        Kind::Alu2 { op, b, size, .. } if op != AluOp::Cmp => overlaps((b, size.bytes() as u8), reg),
        _ => false,
    }
}

/// Where the value `reg` holds just before `from` comes from, following in-place changes and
/// register copies back (at most four steps; the last source found when the trail ends).
fn origin(s: &Scope, from: u16, reg: (u8, u8)) -> Option<Source> {
    let (mut at, mut reg, mut last) = (from, reg, None);
    for _ in 0..4 {
        match find_writer(s, at, reg, BEFORE) {
            (Some(w), _) if in_place(&w, reg) => at = w.addr,
            (Some(w), _) => {
                let (src, copied) = source_of(s, &w);
                let copy = matches!(w.kind, Kind::Ld { a: AOp::Direct(_), .. } | Kind::St { .. });
                match copied.filter(|&r| r > 1 && copy) {
                    Some(r) => {
                        reg = (r, if matches!(src, Source::Memory { word: true, .. }) { 2 } else { 1 });
                        at = w.addr;
                        last = Some(src);
                    }
                    None => return Some(src),
                }
            }
            (None, Some(c)) => return Some(call_source(s, &c)),
            (None, None) => return last,
        }
    }
    last
}

/// The address an operand reads now (`None` for a constant).
fn operand_addr(cpu: &Cpu, a: AOp) -> Option<u16> {
    let reg = |r: u8| cpu.bus.peek16(r as u16);
    match a {
        AOp::Direct(r) => Some(r as u16),
        AOp::Imm(_) => None,
        AOp::Indirect(r) | AOp::IndirectInc(r) => Some(reg(r)),
        AOp::ShortIdx(r, d) => Some(reg(r).wrapping_add(d as i16 as u16)),
        AOp::LongIdx(r, d) => Some(reg(r).wrapping_add(d)),
    }
}

/// A name for `addr` from the ledger: a RAM variable, or a calibration entry at that address.
fn name_of(s: &Scope, addr: u16) -> Option<String> {
    let l = s.ledger?;
    let ram = |r: &RamEntry| match &r.loc {
        RamLoc::Bit { addr: a, .. } | RamLoc::Value { addr: a, .. } => *a == addr,
        RamLoc::Sum(_) => false,
    };
    if let Some(r) = l.ram.iter().find(|r| ram(r)) {
        return Some(format!("ram.{} ({})", r.id, r.name));
    }
    let l = entries(s)?;
    if let Some(t) = l.tables.iter().find(|t| t.def.addr == addr) {
        return Some(format!("table.{} ({})", t.id, t.def.name));
    }
    if let Some(f) = l.functions.iter().find(|f| f.def.addr == addr) {
        return Some(format!("function.{} ({})", f.id, f.def.name));
    }
    l.scalars.iter().find(|c| c.addr == Some(addr)).map(|c| format!("scalar.{} ({})", c.id, c.name))
}

fn memory(s: &Scope, addr: u16, word: bool) -> Source {
    let b = &s.cpu.bus;
    let value = if word { b.peek16(addr) } else { b.peek8(addr) as u16 };
    Source::Memory { addr, word, value, name: name_of(s, addr) }
}

/// The lookup a call at `at` made, from the run's call record: a lookup whose recorded return
/// address is this call's (after the call, or after its inline arguments), in the scope's bank
/// where both are known. A return under the top of the stack (a `pushp` entry,
/// [`TableCursor::deeper_returns`]) counts only for a call the program database knows as a
/// lookup call ([`crate::census::lookup_returns`]'s rule).
fn lookup_by_call(s: &Scope, call: &Instr) -> Option<(LookupKind, u16)> {
    let pc = loc_of(s.bank.filter(|_| s.prog.is_some_and(|p| p.banked)), call.addr);
    let known = s.prog.and_then(|p| p.call_at(pc));
    let after = call.addr.wrapping_add(call.len as u16);
    let rets = [Some(after), known.map(|c| addr_of(c.return_to()))];
    let lookup_call = known.is_some_and(|c| c.lookup.is_some());
    let ours = |r: &Addr| rets.contains(&Some(r.addr)) && (r.bank.is_none() || s.bank.is_none() || r.bank == s.bank);
    let made = |a: u16| s.cursor.returns(a).iter().any(ours) || (lookup_call && s.cursor.deeper_returns(a).iter().any(ours));
    let t = s.cursor.tables().into_iter().find(|(a, _)| made(*a)).map(|(a, _)| (LookupKind::Table, a));
    t.or_else(|| s.cursor.functions().into_iter().find(|(a, _)| made(*a)).map(|(a, _)| (LookupKind::Function, a)))
}

fn call_source(s: &Scope, call: &Instr) -> Source {
    let lookup = lookup_by_call(s, call);
    Source::Call { at: call.addr, target: is_call(call).unwrap_or(0), lookup, name: lookup.and_then(|(_, a)| name_of(s, a)) }
}

/// Where the value an instruction writes comes from.
fn source_of(s: &Scope, i: &Instr) -> (Source, Option<u8>) {
    let word = |size: Size| size != Size::Byte;
    match i.kind {
        Kind::Ld { kind, a, .. } => {
            let w = kind == LdKind::Ldw;
            match a {
                AOp::Imm(v) => (Source::Constant(v), None),
                AOp::Direct(r) => (memory(s, r as u16, w), Some(r)),
                _ => (operand_addr(s.cpu, a).map_or(Source::NotFound, |x| memory(s, x, w)), None),
            }
        }
        Kind::Alu3 { op: AluOp::Add, a: AOp::Imm(off), b, .. } => {
            let base_value = s.cpu.bus.peek16(b as u16);
            let addr = base_value.wrapping_add(off);
            (Source::Address { base: b, base_value, offset: off, addr, name: name_of(s, addr) }, None)
        }
        Kind::Alu3 { a, size, .. } | Kind::Alu2 { a, size, .. } => match a {
            AOp::Imm(v) => (Source::Constant(v), None),
            AOp::Direct(r) => (memory(s, r as u16, word(size)), Some(r)),
            _ => (operand_addr(s.cpu, a).map_or(Source::NotFound, |x| memory(s, x, word(size))), None),
        },
        Kind::St { b, size, .. } => (memory(s, b as u16, word(size)), Some(b)),
        Kind::Shift { reg, size, .. } | Kind::Unary { reg, size, .. } => (memory(s, reg as u16, word(size)), Some(reg)),
        _ => (Source::NotFound, None),
    }
}

/// The lookup's argument registers, from the hooks.
fn arg_regs(s: &Scope, kind: LookupKind, word: bool) -> Vec<(&'static str, String, (u8, u8))> {
    let h = s.cursor.hooks();
    let r = |a: u8| format!("R{a:x}");
    let pair = |hi: u8| format!("R{:x}:R{:x}", hi, hi.wrapping_sub(1));
    match kind {
        LookupKind::Table => h.table.map_or_else(Vec::new, |t| {
            vec![
                ("table address", r(t.base), (t.base, 2)),
                ("columns", r(t.ncols), (t.ncols, 1)),
                ("row", pair(t.row), (t.row.wrapping_sub(1), 2)),
                ("column", pair(t.col), (t.col.wrapping_sub(1), 2)),
            ]
        }),
        LookupKind::Function => {
            let f = if word { h.word_fn } else { h.byte_fn };
            f.map_or_else(Vec::new, |f| vec![("function address", r(f.ptr), (f.ptr, 2)), ("input", r(f.input), (f.input, if word { 2 } else { 1 }))])
        }
    }
}

/// The arguments a lookup call at `pc` passes (the table address, the column count, the row and
/// column, or a function's address and input) and where each comes from, in the scope's bank.
pub fn call_arguments(s: &Scope, kind: LookupKind, word: bool, pc: u16) -> Vec<Arg> {
    arguments(s, kind, word, pc)
}

fn arguments(s: &Scope, kind: LookupKind, word: bool, pc: u16) -> Vec<Arg> {
    arg_regs(s, kind, word)
        .into_iter()
        .map(|(what, reg, range)| {
            let (writer, call) = find_writer(s, pc, range, BEFORE);
            match (writer, call) {
                (Some(w), _) => {
                    let (source, copied) = source_of(s, &w);
                    // A change in place (`shrw R38,4`): the value comes from the register's
                    // earlier writer. A copy of another register (`ldb R32,R38`): where that one
                    // comes from. (Not the zero register, which nothing writes.)
                    let via = if in_place(&w, range) {
                        origin(s, w.addr, range)
                    } else {
                        copied.filter(|&r| r > 1).and_then(|r| origin(s, w.addr, (r, if matches!(source, Source::Memory { word: true, .. }) { 2 } else { 1 })))
                    };
                    Arg { what, reg, writer: Some(line(s, &w)), source, via }
                }
                (None, Some(c)) => Arg { what, reg, writer: None, source: call_source(s, &c), via: None },
                (None, None) => Arg { what, reg, writer: None, source: Source::NotFound, via: None },
            }
        })
        .collect()
}

/// A store to memory in `l`: where it goes and who else reads that address.
fn store(s: &Scope, l: &Line) -> Option<Store> {
    let i = dec(s, l.addr);
    let Kind::St { a, size, .. } = i.kind else { return None };
    let addr = operand_addr(s.cpu, a)?;
    let word = size != Size::Byte;
    let value = if word { s.cpu.bus.peek16(addr) } else { s.cpu.bus.peek8(addr) as u16 };
    let mut reads: Vec<u16> = s.code.starts().filter(|&p| p != l.addr && reads_addr(s.cpu, &s.cpu.decode_at(p), addr)).collect();
    let reads_total = reads.len();
    reads.truncate(MAX_READS);
    Some(Store { at: l.clone(), addr, word, value, name: name_of(s, addr), reads, reads_total })
}

/// Whether `i` reads memory at `addr` (its source operand, or a register it reads as an input).
fn reads_addr(cpu: &Cpu, i: &Instr, addr: u16) -> bool {
    let src = |a: AOp| !matches!(a, AOp::Imm(_)) && operand_addr(cpu, a) == Some(addr);
    let reg = |r: u8| r as u16 == addr;
    match i.kind {
        Kind::Ld { a, .. } => src(a),
        Kind::Alu3 { a, b, .. } => src(a) || reg(b),
        Kind::Alu2 { a, b, .. } => src(a) || reg(b),
        Kind::St { b, .. } => reg(b),
        Kind::Push { a } => src(a),
        Kind::JBit { reg: r, .. } => reg(r),
        Kind::Unary { reg: r, .. } | Kind::Shift { reg: r, .. } => reg(r),
        _ => false,
    }
}

// ------------------------------------------------------------------------------ template

/// A TOML string.
fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(o, "\\u{:04X}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A parsed TOML value written back as TOML: floats keep a decimal point, tables are inline, and
/// an array of arrays longer than a line wraps, one indented line per group of items.
fn toml_value(v: &TomlValue) -> String {
    match v {
        TomlValue::Str(s) => q(s),
        TomlValue::Int(i) => i.to_string(),
        TomlValue::Float(f) => {
            let s = f.to_string();
            if s.contains('.') || !f.is_finite() { s } else { s + ".0" }
        }
        TomlValue::Bool(b) => b.to_string(),
        TomlValue::Array(a) => {
            let items: Vec<String> = a.iter().map(toml_value).collect();
            let one = format!("[{}]", items.join(", "));
            if one.len() <= 100 || !a.iter().all(|x| matches!(x, TomlValue::Array(_))) {
                return one;
            }
            let mut o = String::from("[\n");
            let mut row = String::new();
            for it in items {
                if !row.is_empty() && row.len() + it.len() + 2 > 100 {
                    let _ = writeln!(o, "  {}", row.trim_end());
                    row.clear();
                }
                row.push_str(&it);
                row.push_str(", ");
            }
            if !row.is_empty() {
                let _ = writeln!(o, "  {}", row.trim_end());
            }
            o.push(']');
            o
        }
        TomlValue::Table(t) if t.entries.is_empty() => "{}".into(),
        TomlValue::Table(t) => {
            let kv: Vec<String> = t.entries.iter().map(|e| format!("{} = {}", toml_key(e), toml_value(&e.value))).collect();
            format!("{{ {} }}", kv.join(", "))
        }
    }
}

fn toml_key(e: &TomlEntry) -> String {
    if e.quoted { q(&e.key) } else { e.key.clone() }
}

/// The ledger's own entry `[section.id]`, every key as the file has it, from the parsed file.
fn ledger_entry(s: &Scope, section: &str, id: &str) -> Option<String> {
    let TomlValue::Table(sec) = entries(s)?.tree.get(section)? else { return None };
    let TomlValue::Table(e) = sec.get(id)? else { return None };
    let mut t = format!("# The ledger's entry, as loaded.\n[{section}.{id}]\n");
    for x in &e.entries {
        let _ = writeln!(t, "{:<10} = {}", toml_key(x), toml_value(&x.value));
    }
    Some(t)
}

fn addr_str(a: u16) -> String {
    format!("\"0x{a:04X}\"")
}

/// `8:` before an address in a bank, nothing on an 8061.
fn bank_prefix(bank: Option<u8>) -> String {
    bank.map_or_else(String::new, |b| format!("{b}:"))
}

/// Call sites as the evidence lists them: `4d58` (or the return address, `ret 4d5b`), `8:2f01`
/// in a bank.
fn call_list(d: &Details) -> String {
    let v: Vec<String> = d.calls.iter().map(|c| bank_prefix(c.bank) + &c.call.map_or_else(|| format!("ret {:04x}", c.ret), |p| format!("{p:04x}"))).collect();
    if v.is_empty() { "none recorded".into() } else { v.join(" ") }
}

/// The source of the axis argument `what` at the first call site, as a ledger reference when it
/// is a defined function's output.
fn axis_source(d: &Details, what: &str) -> Option<String> {
    d.calls.iter().flat_map(|c| &c.args).filter(|a| a.what == what).find_map(|a| match (&a.source, &a.via) {
        (Source::Call { name: Some(n), .. }, _) | (_, Some(Source::Call { name: Some(n), .. })) => n.split(' ').next().filter(|r| r.starts_with("function.")).map(String::from),
        _ => None,
    })
}

/// The curve whose output gives the axis position `what`, when the ledger does not name it.
fn axis_curve(d: &Details, what: &str) -> Option<(u16, u16)> {
    d.calls.iter().flat_map(|c| &c.args).filter(|a| a.what == what).find_map(|a| match (&a.source, &a.via) {
        (Source::Call { at, lookup: Some((LookupKind::Function, f)), .. }, _) | (_, Some(Source::Call { at, lookup: Some((LookupKind::Function, f)), .. })) => Some((*f, *at)),
        _ => None,
    })
}

/// The ledger entry template: for a defined lookup, the ledger's own entry; otherwise the address
/// and the layout the lookup record gives, with the evidence, and the rest commented for the
/// author.
fn template(s: &Scope, d: &Details) -> String {
    let own = match d.kind {
        LookupKind::Table => table_entry(s, d.addr).map(|e| ("table", e.id.as_str())),
        LookupKind::Function => function_entry(s, d.addr).map(|e| ("function", e.id.as_str())),
    };
    if let Some((section, id)) = own {
        let src = s.ledger.map_or("", |l| l.source.as_str());
        return ledger_entry(s, section, id).unwrap_or_else(|| format!("# The ledger's entry is [{section}.{id}] in {src}.\n"));
    }
    let mut t = String::new();
    let evidence = match d.kind {
        LookupKind::Table => format!(
            "lookup record: {} columns, {}, {} reads; called from {}; image {}, calibration {}",
            d.cols.map_or("?".into(), |c| c.to_string()),
            d.rows_seen.map_or_else(|| "no rows read".into(), |r| format!("rows 0-{} read", r.saturating_sub(1))),
            d.count,
            call_list(d),
            d.image,
            d.calibration
        ),
        LookupKind::Function => format!(
            "lookup record: {} pairs, input {}, output {}, {} reads; called from {}; image {}, calibration {}",
            if d.word == Some(true) { "word" } else { "byte" },
            if d.x_signed == Some(true) { "signed" } else { "unsigned" },
            match d.y_signed {
                Some(true) => "signed",
                Some(false) => "unsigned",
                None => "sign not seen",
            },
            d.count,
            call_list(d),
            d.image,
            d.calibration
        ),
    };
    let line = |t: &mut String, k: &str, v: String| {
        let _ = writeln!(t, "{k:<10} = {v}");
    };
    let todo = |t: &mut String, k: &str, why: &str| {
        let _ = writeln!(t, "# {k:<8} =            # author: {why}");
    };
    match d.kind {
        LookupKind::Table => {
            let id = format!("t{:04x}", d.addr);
            let _ = writeln!(t, "# Pre-filled from the lookup record; commented keys are for the author. Rename the ids.");
            let rows = d.rows_seen.map_or("the rows the strategy reads".into(), |r| format!("at least {r} breakpoint{} (rows 0-{} read so far)", if r == 1 { "" } else { "s" }, r - 1));
            let cols = d.cols.map_or("one breakpoint per column".into(), |c| format!("{c} breakpoints (the column count the strategy passes)"));
            for (axis, what, n) in [(format!("{id}_rows"), "row", rows), (format!("{id}_cols"), "column", cols)] {
                let _ = writeln!(t, "[axis.{axis}]");
                todo(&mut t, "name", &format!("the {what} input's name"));
                todo(&mut t, "unit", "display unit");
                todo(&mut t, "values", &format!("{n}, ascending"));
                match (axis_source(d, what), axis_curve(d, what)) {
                    (Some(src), _) => line(&mut t, "source", q(&src)),
                    (None, Some((f, at))) => todo(&mut t, "source", &format!("the {what} position is the output of the curve at 0x{f:04X} (call at {at:04x}); define it and name it here")),
                    (None, None) => todo(&mut t, "source", &format!("the normaliser or RAM variable that gives the {what} position")),
                }
                todo(&mut t, "label", "FACT, INFERENCE or UNKNOWN");
                todo(&mut t, "src", "evidence for the breakpoints");
                t.push('\n');
            }
            let _ = writeln!(t, "[table.{id}]");
            line(&mut t, "addr", addr_str(d.addr));
            todo(&mut t, "name", "what the strategy uses it for");
            todo(&mut t, "group", "\"spark\", \"fuel\", \"air\" or \"sensor\"");
            todo(&mut t, "signed", "true when the strategy's lookup is signed (see the routine entry)");
            todo(&mut t, "scale", "engineering value = cell x scale");
            todo(&mut t, "unit", "display unit");
            todo(&mut t, "decimals", "0-6");
            line(&mut t, "rows", q(&format!("{id}_rows")));
            line(&mut t, "cols", q(&format!("{id}_cols")));
            todo(&mut t, "used_when", "the condition only, one short line, no RAM names or addresses");
            todo(&mut t, "label", "FACT, INFERENCE or UNKNOWN for the whole entry");
            line(&mut t, "src", q(&evidence));
        }
        LookupKind::Function => {
            let _ = writeln!(t, "# Pre-filled from the lookup record and the ROM; commented keys are for the author. Rename the id.");
            let _ = writeln!(t, "[function.f{:04x}]", d.addr);
            line(&mut t, "addr", addr_str(d.addr));
            todo(&mut t, "name", "what the strategy uses it for");
            todo(&mut t, "group", "\"spark\", \"fuel\", \"air\" or \"sensor\"");
            line(&mut t, "width", q(if d.word == Some(true) { "word" } else { "byte" }));
            line(&mut t, "x_signed", d.x_signed.unwrap_or(false).to_string());
            match d.y_signed {
                Some(y) => line(&mut t, "y_signed", y.to_string()),
                None => todo(&mut t, "y_signed", "the search did not show the output sign"),
            }
            todo(&mut t, "x_name", "the input's name");
            todo(&mut t, "x_scale", "input value = raw X x scale");
            todo(&mut t, "x_unit", "display unit");
            todo(&mut t, "y_scale", "output value = raw Y x scale");
            todo(&mut t, "y_unit", "display unit");
            todo(&mut t, "y_decimals", "0-6");
            let pairs: Vec<String> = d.cells.iter().map(|p| format!("[{}, {}]", p[0], p[1])).collect();
            line(&mut t, "reference", format!("[{}]", pairs.join(", ")));
            todo(&mut t, "label", "FACT, INFERENCE or UNKNOWN for the whole entry");
            line(&mut t, "src", q(&evidence));
        }
    }
    line(&mut t, "evidence", format!("[{{ kind = \"lookup\", src = {}, label = \"FACT\" }}]", q(&evidence)));
    t
}

// ------------------------------------------------------------------------------ rendering

fn source_text(src: &Source) -> String {
    let named = |n: &Option<String>| n.as_ref().map_or(String::new(), |n| format!(", {n}"));
    match src {
        Source::Memory { addr, word, value, name } => {
            let (kind, digits) = if *word { ("word", 4) } else { ("byte", 2) };
            format!("{kind} at 0x{addr:04X}{} = 0x{value:0digits$X} ({value}) now", named(name))
        }
        Source::Constant(v) => format!("constant 0x{v:X} ({v})"),
        Source::Address { base, base_value, offset, addr, name } => format!("R{base:x} (0x{base_value:04X} now) + 0x{offset:X} = 0x{addr:04X}{}", named(name)),
        Source::Call { at, target, lookup, name } => {
            let l = match lookup {
                Some((k, a)) => format!(", the {} lookup of 0x{a:04X}{}", k.name(), named(name)),
                None => String::new(),
            };
            format!("written by the call at {at:04x} (call {target:x}){l}")
        }
        Source::NotFound => format!("not written in the {BEFORE} instructions before the call (set earlier)"),
    }
}

fn listing(t: &mut String, lines: &[Line], mark: Option<u16>) {
    let w = lines.iter().map(|l| l.bytes.len()).max().unwrap_or(0);
    for l in lines {
        let m = if Some(l.addr) == mark { "  <- call" } else { "" };
        let _ = writeln!(t, "{:04x}: {:<w$}  {}{m}", l.addr, l.bytes, l.text);
    }
}

impl Details {
    /// The bundle as Markdown text, for the clipboard or an LLM prompt.
    pub fn text(&self) -> String {
        let mut t = String::new();
        let kind = match self.kind {
            LookupKind::Table => "Table",
            LookupKind::Function => "Curve",
        };
        let _ = writeln!(t, "# {kind} {}\n", crate::addr::Addr { bank: self.bank, addr: self.addr });
        let _ = writeln!(t, "- Strategy key: {}", self.strategy);
        let _ = writeln!(t, "- Calibration id: {}", self.calibration);
        let _ = writeln!(t, "- Image: {}", self.image);
        match &self.ledger {
            Some((key, strategy, src)) => {
                let _ = writeln!(t, "- Ledger: {strategy} ({key}), {src}");
            }
            None => {
                let _ = writeln!(t, "- Ledger: none verified for this strategy");
            }
        }
        match &self.entry {
            Some((id, name)) => {
                let _ = writeln!(t, "- Ledger entry: {id}, \"{name}\"");
            }
            None => {
                let _ = writeln!(t, "- Ledger entry: none (undefined)");
            }
        }
        let _ = writeln!(t, "- Emulated time: {:.3} s", self.time_s);
        let _ = writeln!(t, "\n## Layout (FACT: the run's lookup record and the ROM)\n");
        let _ = writeln!(t, "- Address: {}", crate::addr::Addr { bank: self.bank, addr: self.addr });
        match self.kind {
            LookupKind::Table => {
                let _ = writeln!(t, "- Kind: 2-D table of byte cells, row-major (bilinear lookup)");
                if let Some(c) = self.cols {
                    let _ = writeln!(t, "- Columns: {c} (the column count the strategy passes)");
                }
                if let Some(r) = self.rows_seen {
                    let _ = writeln!(t, "- Rows read: 0-{} (the table may have more rows)", r - 1);
                }
                if let Some((r, c)) = self.defined_dims {
                    let _ = writeln!(t, "- Ledger size: {r} rows x {c} columns");
                }
                let _ = writeln!(t, "- Cell sign: not in the lookup record (see the routine entry below)");
                if let Some((r, c)) = self.position {
                    let _ = writeln!(t, "- Last position: row {r:.3}, column {c:.3} (integer part = breakpoint index, fraction = weight to the next)");
                }
            }
            LookupKind::Function => {
                let w = if self.word == Some(true) { "word" } else { "byte" };
                let _ = writeln!(t, "- Kind: 1-D curve of {w} (X, Y) pairs, X descending in the ROM, ending at the X minimum (linear between points)");
                let _ = writeln!(t, "- Input (X) signed: {}", self.x_signed.unwrap_or(false));
                let _ = writeln!(t, "- Output (Y) signed: {}", self.y_signed.map_or("not seen".into(), |y| y.to_string()));
                if let Some(x) = self.input {
                    let _ = writeln!(t, "- Last raw input: 0x{x:04X} ({x})");
                }
            }
        }
        match self.last_s {
            Some(l) => {
                let _ = writeln!(t, "- Reads: {} since the last load, reset or key cycle, the last at {l:.3} s", self.count);
            }
            None => {
                let _ = writeln!(t, "- Reads: none since the last load, reset or key cycle");
            }
        }
        // Cells.
        match self.kind {
            LookupKind::Table => {
                let _ = writeln!(t, "\n## Raw cells (hex, unsigned)\n");
                let cols = self.cells.first().map_or(0, Vec::len);
                let head: Vec<String> = (0..cols).map(|c| format!("{c:>3}")).collect();
                let _ = writeln!(t, "```\n     {}", head.join(""));
                for (r, row) in self.cells.iter().enumerate() {
                    let v: Vec<String> = row.iter().map(|c| format!(" {c:02x}")).collect();
                    let _ = writeln!(t, "{r:>3}: {}", v.join(""));
                }
                let _ = writeln!(t, "```");
            }
            LookupKind::Function => {
                let _ = writeln!(t, "\n## Raw points (unsigned, as stored, X descending)\n\n```");
                let w = if self.word == Some(true) { 4 } else { 2 };
                for p in &self.cells {
                    let _ = writeln!(t, "X 0x{:0w$X} ({:>5})  Y 0x{:0w$X} ({:>5})", p[0], p[0], p[1], p[1]);
                }
                let _ = writeln!(t, "```");
            }
        }
        // Call sites.
        let _ = writeln!(t, "\n## Call sites (FACT: return addresses the run recorded)\n");
        if self.calls.is_empty() {
            let _ = writeln!(t, "None recorded (not read since the last load, reset or key cycle).");
        }
        for c in &self.calls {
            match (c.call, c.target) {
                (Some(p), Some(tg)) => {
                    let _ = writeln!(t, "### Call at {}{p:04x} (call {tg:x}, returns to {:04x})\n", bank_prefix(c.bank), c.ret);
                }
                _ => {
                    let _ = writeln!(t, "### Return to {}{:04x} (no call instruction before it)\n", bank_prefix(c.bank), c.ret);
                }
            }
            if !c.before.is_empty() {
                let _ = writeln!(t, "Before the call:\n\n```");
                listing(&mut t, &c.before, c.call);
                let _ = writeln!(t, "```\n");
            }
            if !c.args.is_empty() {
                let _ = writeln!(t, "Arguments (INFERENCE: the nearest write before the call; registers and RAM read now):\n");
                for a in &c.args {
                    let w = a.writer.as_ref().map_or(String::new(), |l| format!("`{}` at {:04x}: ", l.text.split_whitespace().collect::<Vec<_>>().join(" "), l.addr));
                    let via = a.via.as_ref().map_or(String::new(), |v| format!("; that register: {}", source_text(v)));
                    let _ = writeln!(t, "- {} ({}): {w}{}{via}", a.what, a.reg, source_text(&a.source));
                }
                t.push('\n');
            }
            let _ = writeln!(t, "After the call:\n\n```");
            listing(&mut t, &c.after, None);
            let _ = writeln!(t, "```\n");
            if !c.stores.is_empty() {
                let _ = writeln!(t, "Stores after the call (INFERENCE: the result register is not in the lookup record):\n");
                for st in &c.stores {
                    let more = if st.reads_total > st.reads.len() { format!(" and {} more", st.reads_total - st.reads.len()) } else { String::new() };
                    let reads: Vec<String> = st.reads.iter().map(|r| format!("{r:04x}")).collect();
                    let rd = if reads.is_empty() { "no other reads found".to_string() } else { format!("read at {}{more}", reads.join(" ")) };
                    let src = Source::Memory { addr: st.addr, word: st.word, value: st.value, name: st.name.clone() };
                    let _ = writeln!(t, "- {:04x} `{}`: {}; {rd}", st.at.addr, st.at.text.split_whitespace().collect::<Vec<_>>().join(" "), source_text(&src));
                }
                t.push('\n');
            }
        }
        if !self.entry_code.is_empty() {
            let _ = writeln!(t, "## Lookup routine entry (the path from the call target to the lookup routine, where a signed lookup sets its sign flags)\n");
            for (at, lines) in &self.entry_code {
                let _ = writeln!(t, "Entry {at:04x}:\n\n```");
                listing(&mut t, lines, None);
                let _ = writeln!(t, "```\n");
            }
        }
        let section = match self.kind {
            LookupKind::Table => "4.5",
            LookupKind::Function => "4.6",
        };
        let _ = writeln!(t, "## Ledger entry template (emulator/docs/plans/ledger-format.md section {section})\n\n```toml\n{}```", self.template);
        t
    }

    /// The bundle as data for the command layer, with the text as `text`.
    pub fn value(&self) -> Value {
        let m = |pairs: Vec<(&str, Value)>| Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let lines = |ls: &[Line]| Value::List(ls.iter().map(|l| m(vec![("addr", hex(l.addr)), ("bytes", l.bytes.clone().into()), ("text", l.text.clone().into())])).collect());
        let calls = self
            .calls
            .iter()
            .map(|c| {
                m(vec![
                    ("call", c.call.map(hex).into()),
                    ("target", c.target.map(hex).into()),
                    ("ret", hex(c.ret)),
                    ("bank", c.bank.into()),
                    ("before", lines(&c.before)),
                    ("after", lines(&c.after)),
                    (
                        "args",
                        Value::List(
                            c.args
                                .iter()
                                .map(|a| m(vec![("what", a.what.into()), ("reg", a.reg.clone().into()), ("writer", a.writer.as_ref().map(|l| hex(l.addr)).into()), ("source", source_text(&a.source).into()), ("via", a.via.as_ref().map(source_text).into())]))
                                .collect(),
                        ),
                    ),
                    (
                        "stores",
                        Value::List(
                            c.stores
                                .iter()
                                .map(|s| m(vec![("at", hex(s.at.addr)), ("addr", hex(s.addr)), ("word", s.word.into()), ("value", s.value.into()), ("name", s.name.clone().into()), ("reads", Value::List(s.reads.iter().map(|&r| hex(r)).collect())), ("reads_total", s.reads_total.into())]))
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect();
        let cells = Value::List(self.cells.iter().map(|r| Value::List(r.iter().map(|&c| Value::Int(c as i64)).collect())).collect());
        m(vec![
            ("kind", self.kind.name().into()),
            ("addr", hex(self.addr)),
            ("bank", self.bank.map_or(Value::Null, Value::from)),
            ("strategy", self.strategy.clone().into()),
            ("calibration", self.calibration.clone().into()),
            ("image", self.image.clone().into()),
            ("ledger", self.ledger.as_ref().map(|l| l.0.clone()).into()),
            ("entry", self.entry.as_ref().map(|e| e.0.clone()).into()),
            ("name", self.entry.as_ref().map(|e| e.1.clone()).into()),
            ("count", self.count.into()),
            ("last_s", self.last_s.into()),
            ("cols", self.cols.into()),
            ("rows_seen", self.rows_seen.into()),
            ("row", self.position.map(|p| p.0).into()),
            ("col", self.position.map(|p| p.1).into()),
            ("word", self.word.into()),
            ("x_signed", self.x_signed.into()),
            ("y_signed", self.y_signed.into()),
            ("input", self.input.into()),
            (if self.kind == LookupKind::Table { "cells" } else { "points" }, cells),
            ("calls", Value::List(calls)),
            ("entry_code", Value::List(self.entry_code.iter().map(|(a, l)| m(vec![("addr", hex(*a)), ("code", lines(l))])).collect())),
            ("template", self.template.clone().into()),
            ("text", self.text().into()),
        ])
    }
}
