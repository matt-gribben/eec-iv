//! Shared code for the DCL/CART window scan.
//!
//! Windows scanned (HWREF = Ford "EEC-IV Custom ICs Architecture and Hardware Reference"):
//! - 0x0900-0x09FF: mask option "A" peripherals (CART at 0900-091D/0920-092B/093A-093D, EER 091F,
//!   off-chip port 092F, ROM port 0930-0939, DUCE 0940-097F on the 81C65). HWREF Table 2-4,
//!   Table 2-6, Table 16-2 (PDF p.354), Table 17-2.
//! - 0x0C00-0x0CFF: 0C80-0CFF is the calibration console status register (HWREF Table 2-4);
//!   the EEC-V plan saw reads at 0C80-0C9F on CBR2.
//! - 0x0F00-0x0FFF: mask option "D" peripherals (same layout as 09xx; HWREF Tables 15-1, 16-2).
//! - 0x1200-0x12FF: mask option "C" peripherals (81C61/81C62 only; HWREF Tables 14-1, 16-2).
//!   Not in the original task list; added because Table 16-2 puts the CART there for option C.

use eec_emu::cpu::CpuKind;
use eec_emu::decode::{decode, AOp, AluOp, Instr, Kind, LdKind, Size};
use eec_emu::identity::{self, CodeMap};
use eec_emu::{Bus, Cpu, Event};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

/// Repository root, from this crate's location (research/06-diagnostics/dcl-research/tools).
pub fn repo() -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    p.canonicalize().unwrap_or(p)
}
/// `research/09-calibrations/`: catalog column 2 is relative to it (each member image sits beside
/// its ledger, as `<strategy folder>/roms/<file>`).
pub fn roms() -> PathBuf {
    repo().join("research/09-calibrations")
}
pub fn out_dir() -> PathBuf {
    repo().join("research/06-diagnostics/dcl-research")
}

pub struct Entry {
    pub family: String,
    pub path: String,
    /// The catalog path before the image moved beside its ledger (roms/MOVED.tsv), as the dated
    /// scan TSVs in this folder name it.
    pub old: String,
    /// Source folder (dantob, mercury64, eecanalyzer, ...).
    pub source: String,
    /// The folder below the source (catch code or strategy folder as the source named it).
    pub folder: String,
    pub bytes: Vec<u8>,
}

/// Catalog rows of `family` (`eec-iv` or `eec-v`), in catalog order.
pub fn catalog(family: &str) -> Vec<Entry> {
    let cat = std::fs::read_to_string(roms().join("roms/public/catalog.tsv")).expect("catalog.tsv");
    // Source and folder come from the image's catalog path before it moved beside its ledger
    // (roms/MOVED.tsv; images that did not move keep theirs).
    let moved = std::fs::read_to_string(roms().join("roms/MOVED.tsv")).expect("roms/MOVED.tsv");
    let old: HashMap<&str, &str> = moved.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 2).then(|| (f[1], f[0].trim_start_matches("public/")))
    }).collect();
    let mut v = Vec::new();
    for line in cat.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != family {
            continue;
        }
        let was = old.get(f[1]).copied().unwrap_or_else(|| f[1].trim_start_matches("roms/public/"));
        let parts: Vec<&str> = was.split('/').collect();
        let bytes = std::fs::read(roms().join(f[1])).unwrap_or_default();
        v.push(Entry {
            family: f[0].into(),
            path: f[1].into(),
            old: was.to_string(),
            source: parts.get(1).unwrap_or(&"").to_string(),
            folder: if parts.len() > 3 { parts[2].to_string() } else { String::new() },
            bytes,
        });
    }
    v
}

/// Identity scheme 3 keys from `emulator/tests/data/identity-golden.tsv`, by image path.
pub fn golden() -> HashMap<String, String> {
    let g = std::fs::read_to_string(repo().join("emulator/tests/data/identity-golden.tsv")).expect("golden");
    g.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() >= 3).then(|| (f[0].to_string(), format!("v{}-{}", f[1], f[2])))
        })
        .collect()
}

// ------------------------------------------------------------------------------------------
// Windows and register names

pub const WINDOWS: [(u16, u16); 4] = [(0x0900, 0x09FF), (0x0C00, 0x0CFF), (0x0F00, 0x0FFF), (0x1200, 0x12FF)];

#[inline]
pub fn in_window(a: u16) -> bool {
    matches!(a >> 8, 0x09 | 0x0C | 0x0F | 0x12)
}

/// Pages that can hold a CART (mask options A, D, C).
pub fn cart_page(a: u16) -> bool {
    matches!(a >> 8, 0x09 | 0x0F | 0x12)
}

/// CART register range of HWREF Table 16-2: nn00-nn1D, nn20-nn2B, nn3A-nn3D.
pub fn is_cart_reg(a: u16) -> bool {
    cart_page(a) && matches!(a & 0xFF, 0x00..=0x1D | 0x20..=0x2B | 0x3A..=0x3D)
}

/// CART control and status registers nn20-nn2B.
pub fn is_cart_ctl(a: u16) -> bool {
    cart_page(a) && matches!(a & 0xFF, 0x20..=0x2B)
}

/// Register name from HWREF Table 16-2 (CART mode), Table 2-4/2-6 and Table 17-2 (DUCE).
pub fn reg_name(a: u16) -> String {
    let page = a >> 8;
    let o = (a & 0xFF) as u8;
    if page == 0x0C {
        return if o >= 0x80 { "console-status".into() } else { "-".into() };
    }
    if !cart_page(a) {
        return "-".into();
    }
    let s: String = match o {
        0x00..=0x1D => format!("CART-IW{:X}{}", o / 2, if o & 1 == 0 { "lo" } else { "hi" }),
        0x1E => "-".into(),
        0x1F => "EER".into(),
        0x20 => "CART-TCRlo".into(),
        0x21 => "CART-TCRhi".into(),
        0x22 => "CART-TVESRlo".into(),
        0x23 => "CART-TVESRhi".into(),
        0x24 => "CART-RESRlo".into(),
        0x25 => "CART-RESRhi".into(),
        0x26 => "CART-SCR".into(),
        0x27 => "CART-FLR".into(),
        0x28 => "CART-CSR".into(),
        0x29 => "CART-CCR".into(),
        0x2A => "CART-TMCR".into(),
        0x2B => "CART-2B".into(),
        0x2C..=0x2E => "81C62-unused".into(),
        0x2F => "OCP".into(),
        0x30..=0x39 => "ROMport".into(),
        0x3A..=0x3D => "CART-test".into(),
        0x40..=0x5F if page != 0x12 => format!("DUCE-DCO{}", (o - 0x40) / 4),
        0x60 if page != 0x12 => "DUCE-spare".into(),
        0x61 if page != 0x12 => "HLOS-count".into(),
        0x62 if page != 0x12 => "HLOS-key1".into(),
        0x63 if page != 0x12 => "VFS1".into(),
        0x64 | 0x65 if page != 0x12 => "HLOS-ISCper".into(),
        0x66 | 0x67 if page != 0x12 => "HLOS-ISCwid".into(),
        0x68 | 0x69 if page != 0x12 => "HLOS-width".into(),
        0x6A if page != 0x12 => "DUCE-control".into(),
        0x6B if page != 0x12 => "DUCE-output".into(),
        0x6C if page != 0x12 => "DUCE-default".into(),
        0x6E if page != 0x12 => "HLOS-key2".into(),
        0x6F if page != 0x12 => "VFS0".into(),
        0x40..=0x7F if page != 0x12 => "DUCE".into(),
        _ => "-".into(),
    };
    s
}

/// Decode a CART control register value (HWREF Figure 16-5, Table 16-3).
pub fn ccr_text(v: u8) -> String {
    let baud = [2400, 4800, 9600, 19200][(v & 3) as usize];
    let mut s = format!("{baud}bd {}", if v & 8 != 0 { "UART" } else { "CART" });
    if v & 0x10 != 0 {
        s.push_str(" int");
    }
    if v & 0x20 != 0 {
        s.push_str(" test");
    }
    if v & 0x40 != 0 {
        s.push_str(" pause");
    }
    if v & 0x80 != 0 {
        s.push_str(" reset");
    }
    s
}

/// Comma list of addresses, with runs written as `lo-hi`.
pub fn ranges(addrs: impl IntoIterator<Item = u16>) -> String {
    let v: BTreeSet<u16> = addrs.into_iter().collect();
    let mut out: Vec<String> = Vec::new();
    let mut it = v.into_iter().peekable();
    while let Some(lo) = it.next() {
        let mut hi = lo;
        while it.peek() == Some(&(hi.wrapping_add(1))) {
            hi = it.next().unwrap();
        }
        out.push(if hi == lo { format!("{lo:04x}") } else { format!("{lo:04x}-{hi:04x}") });
    }
    out.join(",")
}

// ------------------------------------------------------------------------------------------
// Instruction operand helpers

/// The memory operand of an instruction: (A operand, access size, 'R' or 'W').
/// Only the A operand can address memory outside the register file.
pub fn a_operand(ins: &Instr) -> Option<(AOp, Size, char)> {
    match ins.kind {
        Kind::Ld { kind, a, .. } => Some((a, if kind == LdKind::Ldw { Size::Word } else { Size::Byte }, 'R')),
        Kind::Alu2 { size, a, .. } | Kind::Alu3 { size, a, .. } => Some((a, size, 'R')),
        Kind::St { size, a, .. } => Some((a, size, 'W')),
        Kind::Push { a } => Some((a, Size::Word, 'R')),
        Kind::Pop { a } => Some((a, Size::Word, 'W')),
        _ => None,
    }
}

/// Register an instruction writes (None for stores, branches, compares).
pub fn dest_reg(ins: &Instr) -> Option<u8> {
    match ins.kind {
        Kind::Ld { b, .. } => Some(b),
        Kind::Alu2 { op, b, .. } if op != AluOp::Cmp => Some(b),
        Kind::Alu3 { d, .. } => Some(d),
        Kind::Unary { reg, .. } | Kind::Shift { reg, .. } | Kind::Norm { reg, .. } | Kind::Djnz { reg, .. } => Some(reg),
        Kind::Pop { a: AOp::Direct(r) } => Some(r),
        _ => None,
    }
}

// ------------------------------------------------------------------------------------------
// Static pass

#[derive(Clone, Debug)]
pub struct StaticHit {
    pub pc: u16,
    pub addr: u16,
    /// 'R', 'W', or '-' for an immediate constant.
    pub rw: char,
    pub size: u8,
    /// `abs` = [R0+d16]; `idx` = [Rn+d16] with d16 in a window; `imm` = word immediate;
    /// `ptr` = access through a register loaded with a window constant (best effort).
    pub mode: &'static str,
    /// For `ptr`: the instruction that loaded the constant. For `idx`: the index register.
    pub via: u16,
    pub dis: String,
}

pub fn dis(bus: &Bus, pc: u16) -> String {
    decode(pc, |a| bus.peek8(a)).to_string().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every reached instruction whose operand or word immediate is in a window, plus pointer-derived
/// accesses (a window constant loaded into a register that is then used as a base).
pub fn static_scan(bus: &Bus, map: &CodeMap) -> Vec<StaticHit> {
    let mut out = Vec::new();
    for pc in map.starts() {
        let ins = decode(pc, |a| bus.peek8(a));
        let Some((a, size, rw)) = a_operand(&ins) else { continue };
        match a {
            AOp::LongIdx(0, d) if in_window(d) => {
                out.push(StaticHit { pc, addr: d, rw, size: size.bytes() as u8, mode: "abs", via: 0, dis: dis(bus, pc) })
            }
            AOp::LongIdx(r, d) if in_window(d) => {
                out.push(StaticHit { pc, addr: d, rw, size: size.bytes() as u8, mode: "idx", via: r as u16, dis: dis(bus, pc) })
            }
            AOp::Imm(v) if size == Size::Word && in_window(v) => {
                out.push(StaticHit { pc, addr: v, rw: '-', size: 2, mode: "imm", via: 0, dis: dis(bus, pc) });
                // ldw Rb,#v  or  ad3w Rd,R0,#v: Rb/Rd now holds a window address.
                let reg = match ins.kind {
                    Kind::Ld { kind: LdKind::Ldw, b, .. } => Some(b),
                    Kind::Alu3 { op: AluOp::Add, b: 0, d, .. } => Some(d),
                    _ => None,
                };
                if let Some(r) = reg {
                    track_pointer(bus, map, &ins, r, v, &mut out);
                }
            }
            _ => {}
        }
    }
    out
}

/// Follow the straight-line code after `setup` (through unconditional jumps and calls,
/// fall-through on conditional branches) for uses of `reg` as a base register.
fn track_pointer(bus: &Bus, map: &CodeMap, setup: &Instr, reg: u8, val: u16, out: &mut Vec<StaticHit>) {
    let mut pc = setup.addr.wrapping_add(setup.len as u16);
    let mut cur = val;
    let mut seen = BTreeSet::new();
    for _ in 0..48 {
        if !map.is_start(pc) || !seen.insert(pc) {
            break;
        }
        let ins = decode(pc, |a| bus.peek8(a));
        if let Some((a, size, rw)) = a_operand(&ins) {
            let ea = match a {
                AOp::Indirect(r) if r == reg => Some(cur),
                AOp::IndirectInc(r) if r == reg => Some(cur),
                AOp::ShortIdx(r, d) if r == reg => Some(cur.wrapping_add(d as i16 as u16)),
                AOp::LongIdx(r, d) if r == reg && r != 0 => Some(cur.wrapping_add(d)),
                _ => None,
            };
            if let Some(ea) = ea {
                if in_window(ea) {
                    out.push(StaticHit { pc, addr: ea, rw, size: size.bytes() as u8, mode: "ptr", via: setup.addr, dis: dis(bus, pc) });
                }
            }
            if let AOp::IndirectInc(r) = a {
                if r == reg {
                    cur = cur.wrapping_add(size.bytes());
                }
            }
        }
        if let Some(d) = dest_reg(&ins) {
            if d == reg || d == reg.wrapping_add(1) {
                break;
            }
        }
        pc = match ins.kind {
            Kind::Sjmp { target } | Kind::Jump { target } | Kind::Call { target } | Kind::Scall { target } => target,
            Kind::Ret | Kind::Reti | Kind::Illegal(_) => break,
            _ => ins.addr.wrapping_add(ins.len as u16),
        };
    }
}

/// For each 8061 interrupt vector (bit 0-7 at 0x2010 + 2*bit), the reached instructions
/// statically reachable from its handler (through branches, jumps and calls; a call also falls
/// through past its inline arguments). Returned as pc -> bit mask.
pub fn isr_reach(bus: &Bus, map: &CodeMap) -> HashMap<u16, u8> {
    let args: HashMap<u16, u8> = map.arg_sites.iter().copied().collect();
    let mut reach: HashMap<u16, u8> = HashMap::new();
    for bit in 0..8u8 {
        let target = bus.peek16(0x2010 + 2 * bit as u16);
        let mut stack = vec![target];
        let mut seen = BTreeSet::new();
        while let Some(pc) = stack.pop() {
            if !map.is_start(pc) || !seen.insert(pc) {
                continue;
            }
            *reach.entry(pc).or_default() |= 1 << bit;
            let ins = decode(pc, |a| bus.peek8(a));
            let next = pc.wrapping_add(ins.len as u16);
            match ins.kind {
                Kind::Sjmp { target } | Kind::Jump { target } => stack.push(target),
                Kind::Call { target } | Kind::Scall { target } => {
                    stack.push(target);
                    stack.push(next.wrapping_add(*args.get(&pc).unwrap_or(&0) as u16));
                }
                Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => {
                    stack.push(target);
                    stack.push(next);
                }
                Kind::Ret | Kind::Reti | Kind::Retei | Kind::Illegal(_) => {}
                Kind::Skip => stack.push(pc.wrapping_add(2)),
                _ => stack.push(next),
            }
        }
    }
    reach
}

/// Addresses some reached branch, jump or call lands on.
pub fn branch_targets(bus: &Bus, starts: &[u16]) -> BTreeSet<u16> {
    let mut t = BTreeSet::new();
    for &p in starts {
        match decode(p, |a| bus.peek8(a)).kind {
            Kind::Sjmp { target } | Kind::Jump { target } | Kind::Jcc { target, .. } | Kind::JBit { target, .. } | Kind::Djnz { target, .. } => {
                t.insert(target);
            }
            _ => {}
        }
    }
    t
}

/// The value register `reg` holds at `pc`, when the reached instructions just before it (in
/// address order, up to 12) load it with an immediate and nothing in between writes it, and no
/// branch lands between the load and `pc` (so the load is on every path to `pc`).
pub fn const_before(bus: &Bus, starts: &[u16], targets: &BTreeSet<u16>, pc: u16, reg: u8) -> Option<u16> {
    let i = starts.binary_search(&pc).ok()?;
    if targets.contains(&pc) {
        return None;
    }
    for &p in starts[i.saturating_sub(12)..i].iter().rev() {
        let ins = decode(p, |a| bus.peek8(a));
        if matches!(ins.kind, Kind::Ret | Kind::Reti | Kind::Sjmp { .. } | Kind::Jump { .. }) {
            return None;
        }
        if let Kind::Ld { a: AOp::Imm(v), b, .. } = ins.kind {
            if b == reg {
                return Some(v);
            }
        }
        if let Some(d) = dest_reg(&ins) {
            if d == reg || d.wrapping_add(1) == reg || d == reg.wrapping_add(1) {
                return None;
            }
        }
        if targets.contains(&p) {
            return None;
        }
    }
    None
}

pub const VECTOR_NAMES: [&str; 8] = ["HSO2", "timer", "AD", "HSIdata", "extINT", "HSO1", "HSI1", "HSI0"];

pub fn vec_text(mask: u16) -> String {
    let mut v: Vec<&str> = Vec::new();
    if mask & 0x100 != 0 {
        v.push("main");
    }
    for b in 0..8 {
        if mask & (1 << b) != 0 {
            v.push(VECTOR_NAMES[b]);
        }
    }
    if v.is_empty() { "-".into() } else { v.join("+") }
}

// ------------------------------------------------------------------------------------------
// Dynamic pass

#[derive(Clone, Debug, Default)]
pub struct Acc {
    pub count: u64,
    pub size: u8,
    pub first_val: u32,
    pub last_val: u32,
    /// Up to 8 distinct values.
    pub vals: BTreeSet<u32>,
    /// Bit 8 = main line, bits 0-7 = inside that interrupt handler.
    pub ctx: u16,
    /// Machine state count of the first access.
    pub first_state: u64,
    /// Disassembly at the first access (8065: with the fetch bank).
    pub dis: String,
}

#[derive(Default)]
pub struct DynRun {
    /// (addr, pc, rw) -> accesses.
    pub accs: BTreeMap<(u16, u16, char), Acc>,
    /// Steps taken with SP inside a window (stack traffic there is not logged per address).
    pub stack_in_window: u64,
    /// Lowest and highest SP seen inside a window.
    pub sp_window: Option<(u16, u16)>,
    /// External interrupts (vector bit 4) forced by `trace` (see `ext_period`).
    pub ext_forced: u64,
    /// Writes to nn01 (UART transmit buffer) and nn28/nn29 (CCR) on a CART page that change the
    /// value last written there: (state, address, pc, value, size). At most 200.
    pub events: Vec<(u64, u16, u16, u32, u8)>,
    pub instructions: u64,
    pub interrupts: [u64; 8],
    pub watchdog_resets: u64,
    pub illegal: u64,
    /// Window bytes that changed without a logged write (tracer cross-check; must be empty).
    pub unlogged: Vec<u16>,
    /// 0x0100-0x1FFF bytes touched by any A-operand access, one bit per byte.
    pub ext_touched: Vec<bool>,
}

fn snapshot(bus: &Bus) -> Vec<u8> {
    WINDOWS.iter().flat_map(|&(lo, hi)| (lo..=hi).map(|a| bus.mem[a as usize])).collect()
}

fn win_index(a: u16) -> Option<usize> {
    let mut base = 0;
    for &(lo, hi) in &WINDOWS {
        if a >= lo && a <= hi {
            return Some(base + (a - lo) as usize);
        }
        base += (hi - lo + 1) as usize;
    }
    None
}

/// Effective address of an A operand from the current register contents.
/// `ptr` reads the 16-bit pointer register `r`.
fn ea_of(a: AOp, ptr: &dyn Fn(u8) -> u16) -> Option<u16> {
    match a {
        AOp::Indirect(r) | AOp::IndirectInc(r) => Some(ptr(r)),
        AOp::ShortIdx(r, d) => Some(ptr(r).wrapping_add(d as i16 as u16)),
        AOp::LongIdx(r, d) => Some(ptr(r).wrapping_add(d)),
        _ => None,
    }
}

fn peek_sized(cpu: &Cpu, addr: u16, size: Size) -> u32 {
    if cpu.kind() == CpuKind::I8065 {
        let b = |a: u16| cpu.bus.peek65(8, a) as u32;
        // Off chip the second byte toggles A0 (bus65 read65w).
        let w = |a: u16| b(a) | b(if a & 1 == 0 { a + 1 } else { a ^ 1 }) << 8;
        return match size {
            Size::Byte => b(addr),
            Size::Word => w(addr),
            Size::Dword => w(addr) | w(addr.wrapping_add(2)) << 16,
        };
    }
    match size {
        Size::Byte => cpu.bus.peek8(addr) as u32,
        Size::Word => cpu.bus.peek16(addr) as u32,
        Size::Dword => cpu.bus.peek16(addr) as u32 | (cpu.bus.peek16(addr.wrapping_add(2)) as u32) << 16,
    }
}

/// Single-step `cpu` for `states` machine states (8061) or `max_instr` instructions, logging
/// every A-operand data access that falls in a window. The effective address is computed from
/// the registers before the step; read values are taken before it, written values after it.
///
/// `ext_period`: if set, pend the external interrupt (bit 4, vector 0x2018) every that many
/// states. Nothing in the emulator raises it otherwise; on a module the CART drives it at the
/// start of each frame (HWREF Table 16-3, CCR bit 4). The CART registers stay plain RAM, so
/// what the handler does with them is not what a real CART would see.
///
/// `uart`: a synthetic DCL host (see [`Uart`]).
pub fn trace(cpu: &mut Cpu, states: u64, max_instr: u64, ext_period: Option<u64>, uart: Option<&Uart>) -> DynRun {
    let mut run = DynRun { ext_touched: vec![false; 0x2000], ..Default::default() };
    let end = cpu.states + states;
    let is65 = cpu.kind() == CpuKind::I8065;
    let mut shadow = snapshot(&cpu.bus);
    let mut ctx: Vec<u8> = Vec::new();
    let mut next_ext = ext_period.map(|p| cpu.states + p);
    let mut next_u = uart.map(|u| cpu.states + u.start);
    let mut u_idx = 0usize;
    while cpu.states < end && run.instructions < max_instr {
        if let (Some(t), Some(u)) = (next_u, uart) {
            if cpu.states >= t {
                if let Some(slot) = u.bytes.get(u_idx) {
                    if let Some(b) = *slot {
                        // UART mode CSR (HWREF Table 16-8): bit 0 receive buffer full, bit 2 UART mode.
                        for (a, v) in [(u.page | 0x28, 0x05u8), (u.page | 0x03, b)] {
                            cpu.bus.mem[a as usize] = v;
                            if let Some(i) = win_index(a) {
                                shadow[i] = v;
                            }
                        }
                        cpu.bus.periph.int_pending |= 0x10;
                        run.ext_forced += 1;
                    }
                    u_idx += 1;
                    next_u = Some(t + u.byte_period);
                } else {
                    cpu.bus.periph.int_pending |= 0x10;
                    run.ext_forced += 1;
                    next_u = Some(t + u.frame_period);
                }
            }
        }
        if let (Some(t), Some(p)) = (next_ext, ext_period) {
            if cpu.states >= t {
                if cpu.bus.periph.int_pending & 0x10 == 0 {
                    cpu.bus.periph.int_pending |= 0x10;
                    run.ext_forced += 1;
                }
                next_ext = Some(t + p);
            }
        }
        let ins = cpu.decode_at(cpu.pc);
        let pc = cpu.pc;
        let mut pend: Option<(u16, Size, char, u32)> = None;
        if let Some((a, size, rw)) = a_operand(&ins) {
            let ea = if is65 {
                let rb = cpu.r65.rb as u16;
                ea_of(a, &|r| {
                    let p = rb << 8 | (r & 0xFE) as u16;
                    cpu.bus.peek65(8, p) as u16 | (cpu.bus.peek65(8, p + 1) as u16) << 8
                })
            } else {
                ea_of(a, &|r| cpu.bus.peek16(r as u16))
            };
            if let Some(ea) = ea {
                let last = ea.wrapping_add(size.bytes() - 1);
                if (0x0100..0x2000).contains(&ea) {
                    for x in ea..=last.min(0x1FFF) {
                        run.ext_touched[x as usize] = true;
                    }
                }
                if in_window(ea) || in_window(last) {
                    let v = if rw == 'R' { peek_sized(cpu, ea, size) } else { 0 };
                    pend = Some((ea, size, rw, v));
                }
            }
        }
        let sp = cpu.sp();
        if in_window(sp.wrapping_sub(2)) {
            run.stack_in_window += 1;
            run.sp_window = Some(run.sp_window.map_or((sp, sp), |(lo, hi)| (lo.min(sp), hi.max(sp))));
        }
        let here = ctx.last().map_or(0x100u16, |&b| 1 << b);
        let state0 = cpu.states;
        let ev = cpu.step();
        run.instructions += 1;
        if let Some((ea, size, rw, mut v)) = pend {
            if rw == 'W' {
                v = peek_sized(cpu, ea, size);
                // Update the shadow with what the write left (A0-toggle aware: re-read bytes).
                let n = size.bytes();
                let mut addrs = vec![ea];
                if n >= 2 {
                    addrs.push(if ea & 1 == 0 || ea < 0x100 { ea + 1 } else { ea ^ 1 });
                }
                if n == 4 {
                    let e2 = ea.wrapping_add(2);
                    addrs.push(e2);
                    addrs.push(if e2 & 1 == 0 { e2 + 1 } else { e2 ^ 1 });
                }
                for x in addrs {
                    if let Some(i) = win_index(x) {
                        shadow[i] = cpu.bus.mem[x as usize];
                    }
                }
            }
            if rw == 'W' && cart_page(ea) && matches!(ea & 0xFF, 0x01 | 0x28 | 0x29) && run.events.len() < 200 {
                let last = run.events.iter().rev().find(|x| x.1 == ea).map(|x| x.3);
                if last != Some(v) {
                    run.events.push((state0, ea, pc, v, size.bytes() as u8));
                }
            }
            let e = run.accs.entry((ea, pc, rw)).or_default();
            if e.count == 0 {
                e.dis = if is65 {
                    format!("[bank {}] {}", cpu.fetch_bank(), ins).split_whitespace().collect::<Vec<_>>().join(" ")
                } else {
                    ins.to_string().split_whitespace().collect::<Vec<_>>().join(" ")
                };
                e.first_val = v;
                e.first_state = state0;
                e.size = size.bytes() as u8;
            }
            e.count += 1;
            e.last_val = v;
            if e.vals.len() < 8 {
                e.vals.insert(v);
            }
            e.ctx |= here;
        }
        if matches!(ins.kind, Kind::Reti | Kind::Retei) {
            ctx.pop();
        }
        match ev {
            Event::Interrupt { bit, .. } => {
                ctx.push(bit);
                run.interrupts[bit as usize] += 1;
            }
            Event::WatchdogReset => {
                ctx.clear();
                run.watchdog_resets += 1;
            }
            Event::Illegal { .. } => run.illegal += 1,
            Event::None => {}
        }
    }
    let now = snapshot(&cpu.bus);
    for &(lo, hi) in &WINDOWS {
        for a in lo..=hi {
            let i = win_index(a).unwrap();
            if now[i] != shadow[i] {
                run.unlogged.push(a);
            }
        }
    }
    run
}

/// A synthetic DCL host for the `uart` run: from `start` states after reset it delivers one
/// byte every `byte_period` states (`None` = an idle slot) by setting the UART receive buffer
/// (nn03) and the "receive buffer full" status (nn28 = 0x05) and pending the external interrupt;
/// after the last byte it pends the interrupt every `frame_period` states without touching the
/// registers. Nothing else of the CART is modelled.
pub struct Uart {
    pub page: u16,
    pub start: u64,
    pub byte_period: u64,
    pub frame_period: u64,
    pub bytes: Vec<Option<u8>>,
}

impl Uart {
    /// Echo Module ID, 100 ms idle, Go CART (tables.md §13.1), at 5 ms per byte, then 20 ms frames.
    pub fn dcl_handshake(page: u16, start: u64) -> Uart {
        let echo = [0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x82, 0x00, 0x00, 0x00, 0x83];
        let go = [0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x05];
        let mut bytes: Vec<Option<u8>> = echo.iter().map(|&b| Some(b)).collect();
        bytes.extend(std::iter::repeat(None).take(20));
        bytes.extend(go.iter().map(|&b| Some(b)));
        let ms = eec_emu::periph::STATES_PER_SECOND / 1000;
        Uart { page, start, byte_period: 5 * ms, frame_period: 20 * ms, bytes }
    }
}

/// Load an image into a fresh bus (None if the loader rejects it).
pub fn load(bytes: &[u8]) -> Result<Bus, String> {
    let mut bus = Bus::new();
    bus.load_rom(bytes)?;
    Ok(bus)
}

pub fn key_of(bus: &Bus, map: &CodeMap) -> String {
    identity::identify_with(bus, map).key().to_string()
}
