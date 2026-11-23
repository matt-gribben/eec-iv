//! Backward slices (analysis-workbench AN1, §1.2): from a RAM variable, the instructions that
//! compute it and the calibration they read, found in the code alone (the program database),
//! with no run.
//!
//! - A **register** value is traced backwards from where it is used through the control-flow
//!   graph: within the function to the instructions that write it; into a called routine's
//!   returns when that routine writes it; up to the callers' call sites when it reaches the
//!   function's entry.
//! - A **lookup call** (table, byte or word curve) that writes it is a calibration read: its table
//!   or curve address comes from the call's argument trace (`details::call_arguments`, with the
//!   address formed from the program database's base registers), and its inputs (row, column,
//!   input) are traced on.
//! - A register the strategy uses as a **global** (written directly in at most
//!   [`GLOBAL_WRITERS`] functions, such as A9L's spark sum in Rc2) is, where its trace reaches a
//!   function's entry, also traced through every instruction that writes it; scratch registers
//!   (written all over, like the lookup arguments) are not.
//! - **RAM** is traced through every instruction anywhere that writes it (the base registers
//!   resolve indexed writes; writes through a changing index do not count, so the slice can miss
//!   paths through pointers).
//! - **ROM** reads (an operand at or above the ROM start) are calibration reads.
//!
//! The slice over-approximates within those limits: everything on any path is in it.
use crate::decode::Kind;
use crate::details::{self, LookupKind, Scope, Source};
use crate::program::{LookupRole, Program};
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

/// A calibration address the slice reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct CalHit {
    pub addr: u16,
    pub via: Via,
    /// The instruction or call site.
    pub at: u16,
    /// Steps from the target (each a writer passed through).
    pub depth: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slice {
    /// Instructions in the slice (writers and lookup calls).
    pub instructions: BTreeSet<u16>,
    /// Calibration addresses reached, each at its smallest depth.
    pub cal: BTreeMap<u16, CalHit>,
    /// RAM bytes passed through (0x0100 up to the ROM).
    pub ram: BTreeSet<u16>,
    /// Lookup calls whose table or curve address the trace did not find.
    pub unresolved_lookups: Vec<u16>,
    /// The step bound was reached.
    pub truncated: bool,
}

/// A register written directly in at most this many functions is a global variable.
pub const GLOBAL_WRITERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    /// The register byte's value just before the instruction at `at`.
    Reg { reg: u8, at: u16 },
    /// A RAM byte.
    Mem { addr: u16 },
}

fn role_kind(r: LookupRole) -> (LookupKind, bool) {
    match r {
        LookupRole::Table => (LookupKind::Table, false),
        LookupRole::ByteFunction => (LookupKind::Function, false),
        LookupRole::WordFunction => (LookupKind::Function, true),
    }
}

/// The table or curve address a lookup call passes (formed from the program database's base
/// registers), and the input registers it takes (row, column, input; bytes).
pub fn lookup_call(s: &Scope, prog: &Program, site: u16, role: LookupRole) -> (Option<u16>, Vec<(u8, u8)>) {
    let (kind, word) = role_kind(role);
    let args = details::call_arguments(s, kind, word, site);
    let formed = |src: &Source| match src {
        Source::Address { base, offset, addr, .. } => Some(prog.base(*base).map_or(*addr, |b| b.value.wrapping_add(*offset))),
        Source::Constant(a) => Some(*a),
        _ => None,
    };
    let addr = args.iter().find(|a| a.what.ends_with("address")).and_then(|a| formed(&a.source).or_else(|| a.via.as_ref().and_then(formed)));
    let inputs = details::lookup_registers(s, kind, word).into_iter().filter(|(w, _, _)| !w.ends_with("address") && *w != "columns").map(|(_, r, n)| (r, n)).collect();
    (addr, inputs)
}

/// The backward slice of the `len` bytes at `target`, in at most `max_steps` steps.
pub fn slice(prog: &Program, s: &Scope, rom_start: u16, target: u16, len: u8, max_steps: usize) -> Slice {
    let mut out = Slice::default();
    // Writers of each RAM byte, and the registers each function writes (with its callees).
    let mut writers: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for ins in &prog.instrs {
        let (_, w, _) = prog.operands(ins);
        for (a, n) in w {
            for b in 0..n as u16 {
                let x = a.wrapping_add(b);
                if x >= 0x100 && x < rom_start {
                    writers.entry(x).or_default().push(ins.addr);
                }
            }
        }
    }
    let block_of = |addr: u16| prog.blocks.partition_point(|b| b.start <= addr).checked_sub(1).filter(|&i| (addr as u32) < prog.blocks[i].end);
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); prog.blocks.len()];
    for (i, b) in prog.blocks.iter().enumerate() {
        for &t in &b.succs {
            if let Some(j) = block_of(t).filter(|&j| prog.blocks[j].start == t) {
                preds[j].push(i);
            }
        }
    }
    let mut fn_writes: BTreeMap<u16, BTreeSet<u8>> = BTreeMap::new();
    // Per register: the functions writing it directly, and every instruction writing it.
    let mut reg_fns: Vec<BTreeSet<u16>> = vec![BTreeSet::new(); 0x100];
    let mut reg_writers: Vec<Vec<u16>> = vec![Vec::new(); 0x100];
    let mut fn_calls: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    let mut rets: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for f in &prog.functions {
        let (mut regs, mut callees, mut r) = (BTreeSet::new(), Vec::new(), Vec::new());
        for &bi in &f.blocks {
            let b = &prog.blocks[bi as usize];
            let lo = prog.instrs.partition_point(|i| i.addr < b.start);
            for ins in prog.instrs[lo..].iter().take_while(|i| (i.addr as u32) < b.end) {
                match ins.kind {
                    Kind::Call { target } | Kind::Scall { target } => callees.push(target),
                    Kind::Ret | Kind::Reti | Kind::Retei => r.push(ins.addr),
                    _ => {}
                }
                for (a, n) in prog.operands(ins).1 {
                    for k in 0..n as u16 {
                        if a + k < 0x100 {
                            regs.insert((a + k) as u8);
                            reg_fns[(a + k) as usize].insert(f.entry);
                            reg_writers[(a + k) as usize].push(ins.addr);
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
    let mut queue: VecDeque<(Item, u32)> = VecDeque::new();
    let mut seen: BTreeSet<Item> = BTreeSet::new();
    for k in 0..len as u16 {
        let a = target.wrapping_add(k);
        queue.push_back((if a < 0x100 { Item::Reg { reg: a as u8, at: 0 } } else { Item::Mem { addr: a } }, 0));
    }
    let mut steps = 0usize;
    let mut global_done: BTreeSet<u8> = BTreeSet::new();
    let cal = |out: &mut Slice, addr: u16, via: Via, at: u16, depth: u32| {
        let e = out.cal.entry(addr).or_insert(CalHit { addr, via, at, depth });
        if depth < e.depth {
            *e = CalHit { addr, via, at, depth };
        }
    };
    // The reads of a writer in the slice become items.
    let take = |out: &mut Slice, queue: &mut VecDeque<(Item, u32)>, pc: u16, depth: u32| {
        out.instructions.insert(pc);
        let Some(ins) = prog.instr(pc) else { return };
        let (reads, _, _) = prog.operands(ins);
        for (a, n) in reads {
            for k in 0..n as u16 {
                let x = a.wrapping_add(k);
                if x < 0x100 {
                    if x >= 2 {
                        queue.push_back((Item::Reg { reg: x as u8, at: pc }, depth + 1));
                    }
                } else if x >= rom_start {
                    cal(out, a, Via::Read, pc, depth + 1);
                } else {
                    queue.push_back((Item::Mem { addr: x }, depth + 1));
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
                    take(&mut out, &mut queue, pc, depth);
                }
            }
            Item::Reg { reg, at } => {
                // A register target with no point: every writer of it.
                if at == 0 {
                    for ins in &prog.instrs {
                        if prog.operands(ins).1.iter().any(|&(a, n)| a <= reg as u16 && (reg as u16) < a + n as u16) {
                            take(&mut out, &mut queue, ins.addr, depth);
                        }
                    }
                    continue;
                }
                // Backwards from `at` through the blocks before it.
                let Some(b0) = block_of(at) else { continue };
                let mut work: Vec<(usize, u32)> = vec![(b0, at as u32)];
                let mut visited: BTreeSet<usize> = BTreeSet::new();
                while let Some((bi, before)) = work.pop() {
                    let b = &prog.blocks[bi];
                    let lo = prog.instrs.partition_point(|i| i.addr < b.start);
                    let hi = prog.instrs.partition_point(|i| (i.addr as u32) < b.end && (i.addr as u32) < before);
                    let mut killed = false;
                    for ins in prog.instrs[lo..hi].iter().rev() {
                        if let Kind::Call { target } | Kind::Scall { target } = ins.kind {
                            if !fn_writes.get(&target).is_some_and(|w| w.contains(&reg)) {
                                continue;
                            }
                            out.instructions.insert(ins.addr);
                            match prog.call_at(ins.addr).and_then(|c| c.lookup) {
                                Some(role) => {
                                    let (addr, inputs) = lookup_call(s, prog, ins.addr, role);
                                    match addr {
                                        Some(a) => cal(&mut out, a, if role == LookupRole::Table { Via::Table } else { Via::Function }, ins.addr, depth + 1),
                                        None => out.unresolved_lookups.push(ins.addr),
                                    }
                                    for (r, n) in inputs {
                                        for k in 0..n {
                                            queue.push_back((Item::Reg { reg: r.wrapping_add(k), at: ins.addr }, depth + 1));
                                        }
                                    }
                                }
                                None => {
                                    for &ret in rets.get(&target).map_or(&[][..], |v| v.as_slice()) {
                                        queue.push_back((Item::Reg { reg, at: ret }, depth + 1));
                                    }
                                }
                            }
                            killed = true;
                            break;
                        }
                        let (_, w, _) = prog.operands(ins);
                        if w.iter().any(|&(a, n)| a <= reg as u16 && (reg as u16) < a + n as u16) {
                            take(&mut out, &mut queue, ins.addr, depth);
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
                                queue.push_back((Item::Reg { reg, at: site }, depth + 1));
                            }
                        }
                        let r = reg as usize;
                        if !reg_fns[r].is_empty() && reg_fns[r].len() <= GLOBAL_WRITERS && global_done.insert(reg) {
                            for &pc in &reg_writers[r] {
                                take(&mut out, &mut queue, pc, depth);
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
    out
}
