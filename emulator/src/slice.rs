//! Backward slices (`docs/plans/analysis-workbench.md` AN1, §1.2): from a RAM variable or a
//! register, the instructions that compute it and the calibration they read, found in the code
//! alone (the program database, [`Program`]), with no run.
//!
//! - A **register** value is traced backwards from where it is used through the control-flow
//!   graph: within the function to the instructions that write it; into a called routine's
//!   returns when that routine writes it; up to the callers' call sites when it reaches the
//!   function's entry.
//! - A **lookup call** (table, byte or word curve) that writes it is a calibration read. Its table
//!   or curve address comes from the call: a base register plus a constant formed before the call
//!   in its block, or the inline base word after it (the census's two address rules,
//!   [`crate::census::Rule`]). Its inputs (row, column, input registers, from the lookup hooks)
//!   are traced on.
//! - A register the strategy uses as a **global** (written directly in at most
//!   [`GLOBAL_WRITERS`] functions, such as A9L's spark sum in Rc2) is, where its trace reaches a
//!   function's entry, also traced through every instruction that writes it; scratch registers
//!   (written all over, like the lookup arguments) are not.
//! - **RAM** is traced through every instruction anywhere that writes it (the base registers
//!   resolve indexed writes; writes through a changing index do not count, so the slice can miss
//!   paths through pointers).
//! - **ROM** reads (an operand in the ROM, banked on an 8065 by the instruction's prefix or the
//!   data bank) are calibration reads.
//!
//! The slice over-approximates within those limits: everything on any path is in it. Locations
//! are the program database's ([`Loc`]): banked on an 8065, so a slice crosses banks with the
//! calls that do.
use crate::bus::Bus;
use crate::census::Rule;
use crate::decode::Kind;
use crate::program::{addr_of, bank_of, LookupRole, Loc, Program};
use crate::tables;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How a calibration address enters the slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Via {
    /// A table lookup call.
    Table,
    /// A curve lookup call.
    Function,
    /// An instruction reading ROM.
    Read,
}

impl Via {
    pub fn name(self) -> &'static str {
        match self {
            Via::Table => "table",
            Via::Function => "function",
            Via::Read => "read",
        }
    }
}

/// A calibration location the slice reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct CalHit {
    pub addr: Loc,
    pub via: Via,
    /// The instruction or call site.
    pub at: Loc,
    /// Steps from the target (each a writer passed through).
    pub depth: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slice {
    /// Instructions in the slice (writers and lookup calls).
    pub instructions: BTreeSet<Loc>,
    /// Calibration locations reached, each at its smallest depth.
    pub cal: BTreeMap<Loc, CalHit>,
    /// RAM bytes passed through (0x0100 up to the ROM; unbanked).
    pub ram: BTreeSet<u16>,
    /// Lookup calls whose table or curve address neither rule gives.
    pub unresolved_lookups: Vec<Loc>,
    /// The step bound was reached.
    pub truncated: bool,
}

/// A register written directly in at most this many functions is a global variable.
pub const GLOBAL_WRITERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    /// The register byte's value just before the instruction at `at` (`None`: anywhere).
    Reg { reg: u8, at: Option<Loc> },
    /// A RAM byte.
    Mem { addr: u16 },
}

/// The table or curve location a lookup call passes, by the census's address rules, and the
/// input registers it takes (row and column 8.8 positions, or the curve's input; bytes). A call
/// that carries inline argument bytes passes its address there (the inline base word: on RUTH the
/// census verifies it on every read call of the 4-byte stubs, while a base register plus a
/// constant before such a call is another lookup's, 0 of 7 on 8:26BA); any other call, by a base
/// register plus a constant before it (A9L).
pub fn lookup_call(prog: &Program, bus: &Bus, site: Loc, role: LookupRole) -> (Option<Loc>, Vec<(u8, u8)>) {
    let addr = prog.call_at(site).and_then(|c| [Rule::InlineBaseWord, Rule::BaseConstant].iter().find_map(|r| r.decode(prog, bus, c)));
    let h = tables::find_hooks(bus);
    let inputs = match role {
        LookupRole::Table => h.table.map_or_else(Vec::new, |t| vec![(t.row.wrapping_sub(1), 2), (t.col.wrapping_sub(1), 2)]),
        LookupRole::ByteFunction => h.byte_fn.map_or_else(Vec::new, |f| vec![(f.input, 1)]),
        LookupRole::WordFunction => h.word_fn.map_or_else(Vec::new, |f| vec![(f.input, 2)]),
    };
    (addr, inputs)
}

/// The backward slice of the `len` bytes at `target` (a register below 0x100 or a RAM address),
/// in at most `max_steps` steps.
pub fn slice(prog: &Program, bus: &Bus, target: u16, len: u8, max_steps: usize) -> Slice {
    let mut out = Slice::default();
    let rom_start = prog.rom_start;
    let is_ram = |l: Loc| bank_of(l) == 0 && addr_of(l) >= 0x100 && addr_of(l) < rom_start;
    let reg_of = |l: Loc| (bank_of(l) == 0 && addr_of(l) < 0x100).then_some(addr_of(l) as u8);
    let operands: Vec<_> = prog.instrs.iter().zip(&prog.locs).map(|(i, &l)| prog.operands(i, l)).collect();
    let instr_index = |l: Loc| prog.locs.binary_search(&l).ok();
    // Writers of each RAM byte.
    let mut writers: BTreeMap<u16, Vec<Loc>> = BTreeMap::new();
    for (ops, &l) in operands.iter().zip(&prog.locs) {
        for &(a, n) in &ops.writes {
            for k in 0..n as Loc {
                if is_ram(a + k) {
                    writers.entry(addr_of(a + k)).or_default().push(l);
                }
            }
        }
    }
    let block_of = |at: Loc| prog.blocks.partition_point(|b| b.start <= at).checked_sub(1).filter(|&i| at < prog.blocks[i].end);
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); prog.blocks.len()];
    for (i, b) in prog.blocks.iter().enumerate() {
        for &t in &b.succs {
            if let Some(j) = block_of(t).filter(|&j| prog.blocks[j].start == t) {
                preds[j].push(i);
            }
        }
    }
    // Per function: the registers it writes (with its callees'), its callees and its returns;
    // per register: the functions writing it directly, and every instruction writing it.
    let mut fn_writes: BTreeMap<Loc, BTreeSet<u8>> = BTreeMap::new();
    let mut reg_fns: Vec<BTreeSet<Loc>> = vec![BTreeSet::new(); 0x100];
    let mut reg_writers: Vec<Vec<Loc>> = vec![Vec::new(); 0x100];
    let mut fn_calls: BTreeMap<Loc, Vec<Loc>> = BTreeMap::new();
    let mut rets: BTreeMap<Loc, Vec<Loc>> = BTreeMap::new();
    for f in &prog.functions {
        let (mut regs, mut callees, mut r) = (BTreeSet::new(), Vec::new(), Vec::new());
        for &bi in &f.blocks {
            let b = &prog.blocks[bi as usize];
            let lo = prog.locs.partition_point(|&l| l < b.start);
            for i in lo..prog.locs.len() {
                let l = prog.locs[i];
                if l >= b.end {
                    break;
                }
                match prog.instrs[i].kind {
                    Kind::Call { .. } | Kind::Scall { .. } => callees.extend(prog.call_at(l).map(|c| c.target)),
                    Kind::Ret | Kind::Reti | Kind::Retei => r.push(l),
                    _ => {}
                }
                for &(a, n) in &operands[i].writes {
                    for k in 0..n as Loc {
                        if let Some(reg) = reg_of(a + k) {
                            regs.insert(reg);
                            reg_fns[reg as usize].insert(f.entry);
                            reg_writers[reg as usize].push(l);
                        }
                    }
                }
            }
        }
        fn_writes.insert(f.entry, regs);
        fn_calls.insert(f.entry, callees);
        rets.insert(f.entry, r);
    }
    // Callees' writes are the caller's too (a few rounds reach the call depths of these images).
    for _ in 0..6 {
        let snapshot = fn_writes.clone();
        for (e, cs) in &fn_calls {
            let add: BTreeSet<u8> = cs.iter().filter_map(|c| snapshot.get(c)).flatten().copied().collect();
            fn_writes.get_mut(e).expect("every function").extend(add);
        }
    }
    let writes_reg = |i: usize, reg: u8| operands[i].writes.iter().any(|&(a, n)| bank_of(a) == 0 && addr_of(a) <= reg as u16 && (reg as u16) < addr_of(a) + n as u16);

    let mut queue: VecDeque<(Item, u32)> = VecDeque::new();
    let mut seen: BTreeSet<Item> = BTreeSet::new();
    for k in 0..len as u16 {
        let a = target.wrapping_add(k);
        queue.push_back((if a < 0x100 { Item::Reg { reg: a as u8, at: None } } else { Item::Mem { addr: a } }, 0));
    }
    let mut steps = 0usize;
    let mut global_done: BTreeSet<u8> = BTreeSet::new();
    let cal = |out: &mut Slice, addr: Loc, via: Via, at: Loc, depth: u32| {
        let e = out.cal.entry(addr).or_insert(CalHit { addr, via, at, depth });
        if depth < e.depth {
            *e = CalHit { addr, via, at, depth };
        }
    };
    // The reads of a writer in the slice become items.
    let take = |out: &mut Slice, queue: &mut VecDeque<(Item, u32)>, i: usize, depth: u32| {
        let pc = prog.locs[i];
        out.instructions.insert(pc);
        for &(a, n) in &operands[i].reads {
            for k in 0..n as Loc {
                let x = a + k;
                if let Some(reg) = reg_of(x) {
                    if reg >= 2 {
                        queue.push_back((Item::Reg { reg, at: Some(pc) }, depth + 1));
                    }
                } else if is_ram(x) {
                    queue.push_back((Item::Mem { addr: addr_of(x) }, depth + 1));
                } else if bank_of(x) != 0 || addr_of(x) >= rom_start {
                    if k == 0 {
                        cal(out, a, Via::Read, pc, depth + 1);
                    }
                }
            }
        }
    };
    while let Some((item, depth)) = queue.pop_front() {
        if !seen.insert(item) {
            continue;
        }
        steps += 1;
        if steps > max_steps {
            out.truncated = true;
            break;
        }
        match item {
            Item::Mem { addr } => {
                out.ram.insert(addr);
                for &pc in writers.get(&addr).map_or(&[][..], |v| v.as_slice()) {
                    if let Some(i) = instr_index(pc) {
                        take(&mut out, &mut queue, i, depth);
                    }
                }
            }
            Item::Reg { reg, at: None } => {
                // A register target with no point: every writer of it.
                for i in 0..prog.instrs.len() {
                    if writes_reg(i, reg) {
                        take(&mut out, &mut queue, i, depth);
                    }
                }
            }
            Item::Reg { reg, at: Some(at) } => {
                // Backwards from `at` through the blocks before it.
                let Some(b0) = block_of(at) else { continue };
                let mut work: Vec<(usize, Loc)> = vec![(b0, at)];
                let mut visited: BTreeSet<usize> = BTreeSet::new();
                while let Some((bi, before)) = work.pop() {
                    let b = &prog.blocks[bi];
                    let lo = prog.locs.partition_point(|&l| l < b.start);
                    let hi = prog.locs.partition_point(|&l| l < b.end && l < before);
                    let mut killed = false;
                    for i in (lo..hi).rev() {
                        let l = prog.locs[i];
                        if let Kind::Call { .. } | Kind::Scall { .. } = prog.instrs[i].kind {
                            let Some(call) = prog.call_at(l) else { continue };
                            if !fn_writes.get(&call.target).is_some_and(|w| w.contains(&reg)) {
                                continue;
                            }
                            out.instructions.insert(l);
                            match call.lookup {
                                Some(role) => {
                                    let (addr, inputs) = lookup_call(prog, bus, l, role);
                                    match addr {
                                        Some(a) => cal(&mut out, a, if role == LookupRole::Table { Via::Table } else { Via::Function }, l, depth + 1),
                                        None => out.unresolved_lookups.push(l),
                                    }
                                    for (r, n) in inputs {
                                        for k in 0..n {
                                            queue.push_back((Item::Reg { reg: r.wrapping_add(k), at: Some(l) }, depth + 1));
                                        }
                                    }
                                }
                                None => {
                                    for &ret in rets.get(&call.target).map_or(&[][..], |v| v.as_slice()) {
                                        queue.push_back((Item::Reg { reg, at: Some(ret) }, depth + 1));
                                    }
                                }
                            }
                            killed = true;
                            break;
                        }
                        if writes_reg(i, reg) {
                            take(&mut out, &mut queue, i, depth);
                            killed = true;
                            break;
                        }
                    }
                    if killed || !visited.insert(bi) {
                        continue;
                    }
                    if preds[bi].is_empty() {
                        // A function entry: the value comes from the callers, and for a global
                        // register from wherever it is written.
                        if let Some(f) = prog.function(b.start) {
                            for &ci in &f.callers {
                                let site = prog.calls[ci as usize].site;
                                queue.push_back((Item::Reg { reg, at: Some(site) }, depth + 1));
                            }
                        }
                        let r = reg as usize;
                        if !reg_fns[r].is_empty() && reg_fns[r].len() <= GLOBAL_WRITERS && global_done.insert(reg) {
                            for &pc in &reg_writers[r] {
                                if let Some(i) = instr_index(pc) {
                                    take(&mut out, &mut queue, i, depth);
                                }
                            }
                        }
                    }
                    for &p in &preds[bi] {
                        work.push((p, prog.blocks[p].end));
                    }
                }
            }
        }
    }
    out.unresolved_lookups.sort_unstable();
    out.unresolved_lookups.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity;

    /// A small 8061 program: 2000 ldw R30,#2100 (a base); 2004 ldb R34,[R30+5] (a calibration
    /// byte); 2008 stb R34,180 (RAM); 200c sjmp 200c. The slice of 0x180 reaches 0x2105.
    #[test]
    fn a_store_traces_to_its_calibration_read() {
        let mut rom = vec![0xFFu8; 0x8000];
        let code = [0xA1, 0x00, 0x21, 0x30, 0xB3, 0x30, 0x05, 0x34, 0xC7, 0x01, 0x80, 0x01, 0x34, 0x27, 0xFE];
        rom[..code.len()].copy_from_slice(&code);
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let map = identity::code_map(&bus);
        let p = Program::build(&bus, &map);
        let s = slice(&p, &bus, 0x180, 1, 10_000);
        assert!(s.cal.contains_key(&0x2105), "{s:?}");
        assert_eq!(s.cal[&0x2105].via, Via::Read);
        assert!(s.instructions.contains(&0x2008));
    }
}
