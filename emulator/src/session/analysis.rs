//! The program database's analysis commands (analysis-workbench.md AN1): backward slices, the RAM
//! value search and the call graph.

use super::*;
use std::collections::BTreeMap;
use crate::ledger::RamLoc;
use crate::program::Loc;
use crate::slice;

/// Steps a slice may take.
const SLICE_STEPS: usize = 200_000;
/// Instructions a slice response lists (its count is always given).
const SLICE_LIST: usize = 2000;
/// Candidates a `find_value` response lists (its count is always given).
const SCAN_LIST: usize = 50;
/// Most call-graph levels each way.
const MAX_DEPTH: u8 = 8;
/// Most nodes a call graph gives.
const MAX_NODES: usize = 400;

/// The candidates of a `find_value` search (kept beside the machine; a load drops them).
#[derive(Clone, Debug)]
pub(super) struct ValueScan {
    width: u8,
    signed: bool,
    /// (address, value at the last step).
    cands: Vec<(u16, i64)>,
    steps: u32,
}

impl Session {
    /// The `ram.<id>` names of the verified ledger at `addr` (a value or bit entry there).
    fn ram_name(&self, addr: u16) -> Option<String> {
        let l = self.img().ledger.as_deref()?;
        l.ram.iter().find(|e| matches!(e.loc, RamLoc::Value { addr: a, .. } | RamLoc::Bit { addr: a, .. } if a == addr)).map(|e| format!("ram.{}", e.id))
    }

    /// `slice`: the backward slice of the `len` bytes at `addr`.
    pub(super) fn slice_cmd(&self, addr: Addr, len: u8) -> Response {
        check((1..=4).contains(&len), || "len must be 1-4 bytes".into())?;
        let prog = self.program()?;
        check(addr.addr < prog.rom_start, || format!("{addr} is in the ROM: slice a register or RAM variable"))?;
        let bus = &self.st().cpu.bus;
        let sl = slice::slice(prog, bus, addr.addr, len, SLICE_STEPS);
        let rmap = self.region_map()?;
        let cal: Vec<Value> = sl
            .cal
            .values()
            .map(|c| {
                let entry = rmap.at(c.addr).and_then(|r| r.entry.clone());
                map([
                    ("addr", prog.addr(c.addr).to_string().into()),
                    ("via", c.via.name().into()),
                    ("at", prog.addr(c.at).to_string().into()),
                    ("depth", c.depth.into()),
                    ("entry", entry.into()),
                    ("region", rmap.describe(c.addr).into()),
                ])
            })
            .collect();
        let ram: Vec<Value> = sl.ram.iter().filter_map(|&a| self.ram_name(a)).map(Value::from).collect();
        let mut entries: Vec<String> = sl.cal.values().filter_map(|c| rmap.at(c.addr).and_then(|r| r.entry.clone())).collect();
        entries.sort();
        entries.dedup();
        Ok(map([
            ("addr", addr.to_string().into()),
            ("len", len.into()),
            ("instructions", sl.instructions.len().into()),
            ("code", Value::List(sl.instructions.iter().take(SLICE_LIST).map(|&a| prog.addr(a).to_string().into()).collect())),
            ("ram_bytes", sl.ram.len().into()),
            ("ram", Value::List(ram)),
            ("entries", entries.into()),
            ("calibration", Value::List(cal)),
            ("unresolved_lookups", Value::List(sl.unresolved_lookups.iter().map(|&a| prog.addr(a).to_string().into()).collect())),
            ("truncated", sl.truncated.into()),
        ]))
    }

    /// `find_value`: one step of the RAM value search.
    pub(super) fn find_value(&mut self, op: ValueOp, width: u8, signed: bool) -> Response {
        let last = self.value_scan.take();
        let bus = &self.st().cpu.bus;
        let read = |a: u16, w: u8, sg: bool| -> i64 {
            match (w, sg) {
                (1, false) => bus.peek8(a) as i64,
                (1, true) => bus.peek8(a) as i8 as i64,
                (_, false) => bus.peek16(a) as i64,
                (_, true) => bus.peek16(a) as i16 as i64,
            }
        };
        let scan = match (op, last) {
            (ValueOp::Start, _) => {
                check(width == 1 || width == 2, || "width must be byte or word".into())?;
                // Registers and RAM below the ROM, past the SFRs and the stack pointer (0x00-0x17 on
                // an 8061, 0x00-0x23 on an 8065).
                let first: u16 = if bus.x65.is_some() { 0x24 } else { 0x18 };
                let top = bus.rom_start;
                let step = if width == 2 { 2 } else { 1 };
                let cands = (first..top).step_by(step).map(|a| (a, read(a, width, signed))).collect();
                ValueScan { width, signed, cands, steps: 1 }
            }
            (_, None) => return Err("find_value: start first ({\"cmd\":\"find_value\",\"op\":\"start\"})".into()),
            (op, Some(mut sc)) => {
                let (w, sg) = (sc.width, sc.signed);
                sc.cands = sc
                    .cands
                    .into_iter()
                    .filter_map(|(a, last)| {
                        let now = read(a, w, sg);
                        op.keeps(last, now).then_some((a, now))
                    })
                    .collect();
                sc.steps += 1;
                sc
            }
        };
        let rmap = self.region_map().ok();
        let list: Vec<Value> = scan
            .cands
            .iter()
            .take(SCAN_LIST)
            .map(|&(a, v)| {
                let at = rmap.as_ref().map(|m| m.describe(a as Loc));
                map([("addr", hex(a)), ("value", v.into()), ("name", self.ram_name(a).into()), ("at", at.into())])
            })
            .collect();
        let v = map([
            ("op", op.name().into()),
            ("step", scan.steps.into()),
            ("width", if scan.width == 1 { "byte" } else { "word" }.into()),
            ("count", scan.cands.len().into()),
            ("candidates", Value::List(list)),
        ]);
        self.value_scan = Some(scan);
        Ok(v)
    }

    /// `callgraph`: the functions around the one whose entry is `addr`, `depth` levels of callers
    /// and of callees, with the call edges between them.
    pub(super) fn callgraph(&self, addr: Addr, depth: u8) -> Response {
        check((1..=MAX_DEPTH).contains(&depth), || format!("depth must be 1-{MAX_DEPTH}"))?;
        let prog = self.program()?;
        let root = prog.loc(addr)?;
        let Some(f) = prog.function(root) else {
            let inside: Vec<String> = prog.functions_at(root).iter().map(|f| prog.addr(f.entry).to_string()).collect();
            return Err(if inside.is_empty() { format!("{addr} is not in any function the walk reached") } else { format!("{addr} is not a function entry; it is inside {}", inside.join(", ")) });
        };
        // Breadth-first both ways: (entry, level; negative for callers).
        let mut level: BTreeMap<Loc, i32> = BTreeMap::from([(f.entry, 0)]);
        let mut edges: BTreeMap<(Loc, Loc), usize> = BTreeMap::new();
        let mut truncated = false;
        for dir in [1i32, -1] {
            let mut frontier = vec![f.entry];
            for d in 1..=depth as i32 {
                let mut next = Vec::new();
                for e in frontier {
                    let Some(g) = prog.function(e) else { continue };
                    let links: Vec<(Loc, Loc)> = if dir > 0 {
                        g.calls.iter().map(|&ci| &prog.calls[ci as usize]).filter(|c| c.reached).map(|c| (e, c.target)).collect()
                    } else {
                        g.callers.iter().map(|&ci| prog.calls[ci as usize].site).flat_map(|s| prog.functions_at(s).into_iter().map(|h| (h.entry, e)).collect::<Vec<_>>()).collect()
                    };
                    for (from, to) in links {
                        let other = if dir > 0 { to } else { from };
                        if level.len() >= MAX_NODES && !level.contains_key(&other) {
                            truncated = true;
                            continue;
                        }
                        *edges.entry((from, to)).or_default() += 1;
                        if let std::collections::btree_map::Entry::Vacant(v) = level.entry(other) {
                            v.insert(dir * d);
                            next.push(other);
                        }
                    }
                }
                frontier = next;
            }
        }
        let hits = |l: Loc| self.executed.get(l as usize).copied().unwrap_or(0);
        let nodes: Vec<Value> = level
            .iter()
            .map(|(&e, &lv)| {
                let g = prog.function(e);
                map([
                    ("entry", prog.addr(e).to_string().into()),
                    ("level", lv.into()),
                    ("lookup", g.and_then(|g| g.lookup).map(|r| r.name()).into()),
                    ("instructions", g.map_or(0, |g| g.instructions).into()),
                    ("context", g.map(|g| prog.context_names(&g.context)).unwrap_or_default().into()),
                    ("entry_executed", hits(e).into()),
                ])
            })
            .collect();
        let edge_list: Vec<Value> = edges.iter().map(|(&(a, b), &n)| map([("from", prog.addr(a).to_string().into()), ("to", prog.addr(b).to_string().into()), ("sites", n.into())])).collect();
        Ok(map([
            ("entry", prog.addr(f.entry).to_string().into()),
            ("depth", depth.into()),
            ("nodes", Value::List(nodes)),
            ("edges", Value::List(edge_list)),
            ("truncated", truncated.into()),
        ]))
    }
}
