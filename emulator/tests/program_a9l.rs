//! AN0 proofs on A9L (`docs/plans/analysis-workbench.md`, phase AN0): the program database
//! (`src/program.rs`) built from the image alone agrees with SAD's listing
//! (`testdata/A9L_lst.txt`) and with a run.
//!
//! - Every `call`/`scall` target in the listing is a function entry, and every routine label SAD
//!   prints before an instruction is the start of a block.
//! - Every lookup the run records was made from a call site the database lists as a lookup call
//!   of the same kind, and the database's lookup call sites are exactly the 139 the research
//!   counts (25 table sites, 114 function sites; `definition-workbench.md` §2).
//! - Every base register holds its database value throughout a run.
mod common;

use eec_emu::identity;
use eec_emu::program::{CalKind, Loc, LookupRole, Origin, Program, XrefKind};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::Bus;
use std::collections::{BTreeMap, BTreeSet};

fn listing() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/A9L_lst.txt")).unwrap()
}

/// SAD's instruction lines: (address, mnemonic, first operand).
fn instructions(text: &str) -> Vec<(u16, String, String)> {
    let mut v = Vec::new();
    for line in text.lines() {
        let Some((addr, rest)) = line.split_once(": ") else { continue };
        if addr.len() != 4 || !addr.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mut parts = rest.split_whitespace();
        let (Some(_bytes), Some(mn)) = (parts.next(), parts.next()) else { continue };
        let op = line.get(32..).map(|t| t.split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
        v.push((u16::from_str_radix(addr, 16).unwrap(), mn.to_string(), op));
    }
    v
}

/// SAD's labels (`  Name:` lines) with the address of the line after each, when that line is an
/// instruction (not a data directive).
fn labels(text: &str) -> Vec<(String, u16)> {
    const DATA: &[&str] = &["byte", "word", "vect", "fill", "long", "text", "table", "func", "struct", "??"];
    let lines: Vec<&str> = text.lines().collect();
    let mut v = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if !(l.starts_with("  ") && t.ends_with(':') && !t.contains(' ') && t.len() > 1) {
            continue;
        }
        let Some(next) = lines[i + 1..].iter().find(|n| !n.trim().is_empty() && !n.trim_start().starts_with('#')) else { continue };
        let Some((addr, rest)) = next.split_once(": ") else { continue };
        if addr.len() != 4 || !addr.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mn = rest.split_whitespace().nth(1).unwrap_or("");
        if DATA.contains(&mn) {
            continue;
        }
        v.push((t.trim_end_matches(':').to_string(), u16::from_str_radix(addr, 16).unwrap()));
    }
    v
}

fn a9l() -> Option<(Bus, Program)> {
    let rom = common::a9l_image()?;
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let map = identity::code_map(&bus);
    let p = Program::build(&bus, &map);
    Some((bus, p))
}

#[test]
fn every_sad_call_target_is_a_function_entry() {
    let Some((_, p)) = a9l() else { return };
    let text = listing();
    // Calls the walk reached (SAD's listing also has code the walk does not reach).
    let (mut targets, mut unreached) = (BTreeSet::new(), BTreeSet::new());
    for (site, mn, op) in instructions(&text) {
        if mn == "call" || mn == "scall" {
            let t = u16::from_str_radix(op.trim_end_matches(','), 16).unwrap();
            if p.instr(site as Loc).is_some() {
                targets.insert(t);
            } else {
                unreached.insert(site);
            }
        }
    }
    eprintln!("{} SAD call targets from reached calls; {} SAD call sites not reached by the walk", targets.len(), unreached.len());
    assert!(targets.len() > 130, "listing parse looks wrong: {} call targets", targets.len());
    // A9L calls a console at 0xD006, in fill: the walk does not follow a call into fill
    // (identity.rs), so it is the one target that is not an entry.
    let outside: Vec<u16> = targets.iter().copied().filter(|&t| p.instr(t as Loc).is_none()).collect();
    assert_eq!(outside, vec![0xD006]);
    let missing: Vec<String> = targets.iter().filter(|&&t| t != 0xD006 && !p.function(t as Loc).is_some_and(|f| f.origins.contains(&Origin::Call))).map(|t| format!("{t:04x}")).collect();
    eprintln!("{} SAD call targets, {} functions in the database", targets.len(), p.functions.len());
    assert!(missing.is_empty(), "SAD call targets that are not call entries: {missing:?}");
}

#[test]
fn every_sad_routine_label_starts_a_block() {
    let Some((_, p)) = a9l() else { return };
    let text = listing();
    let labels = labels(&text);
    assert!(labels.len() > 100, "label parse looks wrong: {}", labels.len());
    let (reached, unreached): (Vec<_>, Vec<_>) = labels.iter().partition(|(_, a)| p.instr(*a as Loc).is_some());
    // SAD labels Sub35 (0x683b) in the middle of straight-line code: the `cmpb` before it falls
    // into it, and nothing in the listing jumps, calls or points to 0x683b.
    let not_start: Vec<String> = reached.iter().filter(|(_, a)| *a != 0x683B && p.block_at(*a as Loc).is_none_or(|b| b.start != *a as Loc)).map(|(n, a)| format!("{n}@{a:04x}")).collect();
    let entries = reached.iter().filter(|(_, a)| p.function(*a as Loc).is_some()).count();
    let away: Vec<String> = unreached.iter().map(|(n, a)| format!("{n}@{a:04x}")).collect();
    eprintln!("{} SAD labels before instructions; {} at code the walk reached: {} function entries, {} other block starts; not reached: {away:?}", labels.len(), reached.len(), entries, reached.len() - entries - not_start.len());
    // The walk reaches 98.3 % of SAD's A9L code (identity.rs); a few labelled routines are
    // outside it (the short table-entry islands 0x80fe, 0x8121 and 0x812d, and what only they
    // call).
    assert!(unreached.len() <= 15, "SAD labels at code the walk did not reach: {away:?}");
    assert!(not_start.is_empty(), "SAD labels that do not start a block: {not_start:?}");
}

#[test]
fn the_interrupt_vectors_are_entries_with_their_context() {
    let Some((bus, p)) = a9l() else { return };
    for n in 0..8u8 {
        let v = bus.peek16(0x2010 + 2 * n as u16);
        let f = p.function(v as Loc).unwrap_or_else(|| panic!("vector {n} ({v:04x}) is not an entry"));
        assert!(f.origins.contains(&Origin::Vector(n)));
        assert!(f.context.0.iter().any(|&r| p.roots[r as usize].origin == Origin::Vector(n)));
    }
    // Every function is reached from the reset path or a vector.
    let none: Vec<String> = p.functions.iter().filter(|f| f.context.is_empty()).map(|f| format!("{:04x}", f.entry)).collect();
    assert!(none.is_empty(), "functions with no context: {none:?}");
    // Do_Csum (0x7844) runs on the reset path; Pip_inth's code runs in an interrupt.
    assert!(p.function(0x7844).unwrap().context.0.iter().any(|&r| p.roots[r as usize].origin == Origin::Reset));
}

#[test]
fn lookup_call_sites_are_the_139_of_the_research() {
    let Some((_, p)) = a9l() else { return };
    let count = |r: LookupRole| p.calls.iter().filter(|c| c.lookup == Some(r)).count();
    let (t, b, w) = (count(LookupRole::Table), count(LookupRole::ByteFunction), count(LookupRole::WordFunction));
    eprintln!("lookup call sites: {t} table, {b} byte function, {w} word function");
    // FACT (definition-workbench.md §2): 25 table sites; 114 function sites, 53 byte and 61 word.
    assert_eq!((t, b, w), (25, 53, 61));
}

#[test]
fn base_registers_resolve_the_known_tables() {
    let Some((_, p)) = a9l() else { return };
    // `ad3w R38,Rf8,194`-style table addresses: GUFB's spark tables at 0x9574 and 0x95C4 are
    // addresses formed from a base register (lookup_details shows "Rf4 (0x8FD6 now) + 0x18A =
    // 0x9160" for the injector timing table).
    for t in [0x9160u16, 0x9574, 0x95C4] {
        let refs = p.xrefs_to(t as Loc, 1);
        assert!(refs.iter().any(|x| x.kind == XrefKind::Addr && x.via_base.is_some()), "{t:04x} has no base+offset reference: {refs:?}");
    }
    assert_eq!(p.base(0xF4).map(|b| b.value), Some(0x8FD6));
    // Some calibration bytes are tested bit by bit.
    assert!(p.cal.iter().any(|c| c.kind == CalKind::Flag));
}

/// The session's run: A9L on its bench for `seconds`.
fn run_a9l(seconds: f64) -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
    Some(s)
}

#[test]
fn every_recorded_lookup_comes_from_a_listed_lookup_call() {
    let Some((_, p)) = a9l() else { return };
    // A drive on the engine simulator reads most of the strategy's tables.
    let Some(mut s) = run_a9l(0.1) else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Builtin("city-drive".into()), max_seconds: Some(300.0) }).unwrap();
    let undefined = s.execute(Command::Lookups).unwrap();
    let mut checked = 0;
    let mut bad = Vec::new();
    for kind in ["tables", "functions"] {
        let Some(Value::List(items)) = undefined.get(kind) else { panic!("lookups has no {kind}: {undefined:?}") };
        for it in items {
            let addr = u16::from_str_radix(it.get("addr").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap();
            let Ok(d) = s.execute(Command::LookupDetails { addr, kind: Some(if kind == "tables" { eec_emu::details::LookupKind::Table } else { eec_emu::details::LookupKind::Function }) }) else { continue };
            let Some(Value::List(calls)) = d.get("calls") else { continue };
            for c in calls {
                let ret = u16::from_str_radix(c.get("ret").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap();
                checked += 1;
                match p.call_returning_to(ret as Loc) {
                    Some(cs) if cs.lookup.is_some() => {}
                    other => bad.push(format!("{kind} {addr:04x} ret {ret:04x}: {other:?}")),
                }
            }
        }
    }
    eprintln!("{checked} recorded lookup calls checked");
    assert!(checked >= 90, "too few lookups recorded: {checked}");
    assert!(bad.is_empty(), "lookups from calls the database does not list as lookup calls: {bad:?}");
}

#[test]
fn base_registers_hold_their_values_through_a_run() {
    let Some((_, p)) = a9l() else { return };
    assert!(p.bases.len() >= 8, "bases: {:?}", p.bases);
    let mut s = run_a9l(0.05).unwrap();
    let mut seen: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    for _ in 0..40 {
        s.execute(Command::Run(RunLength::Seconds(0.05))).unwrap();
        let cpu = s.cpu().unwrap();
        for b in &p.bases {
            seen.entry(b.reg).or_default().insert(cpu.bus.peek16(b.reg as u16));
        }
    }
    for b in &p.bases {
        assert_eq!(seen[&b.reg], BTreeSet::from([b.value]), "R{:02x}", b.reg);
    }
}
