//! HX1 and HX2 on an 8065 image (`docs/plans/analysis-workbench.md` Part 5): RUTH's region map,
//! read heat and checksum are banked, through the session's commands.
//!
//! - Every bank-1 table in the ATAFF ledger is a bank-1 region at its address and size, with its
//!   column count as the row width; the same address in another bank is not that table.
//! - Read heat over a warm idle lands in bank-1 data: 1:2362 (read by the code, defined by no
//!   ledger entry) and the background task table at 1:84B2 (read by `push [R34+84B2]` at
//!   8:24F8, `program_ruth.rs`), and in RAM.
//! - The checksum command agrees with the image's verdict at load, breaks with a bank-1 edit and
//!   holds again when it is undone.
//! - A write watchpoint on the RAM byte 0x15C0, set at the address the inspector gives for it,
//!   stops after its one writer 8:ECDF on the dyno, as `debug_ruth.rs` finds.
mod common;

use eec_emu::addr::Addr;
use eec_emu::debug::WatchOn;
use eec_emu::regions::RegionKind;
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str) {
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
}

fn at(v: &Value, key: &str) -> Addr {
    Addr::parse_loose(v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("no {key} in {v:?}"))).unwrap()
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("no {k} in {v:?}"))
}

/// A warm engine idling for ten seconds after its start.
const IDLE: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n";
/// The dyno: rollers turning, the engine held at 3500 rpm, the throttle wide open.
const DYNO_WOT: &str = "ambient 20\nwarmup 1\nengine-temp 88\nhold 3500\nrollers 60\nstart\nwait 3\nthrottle 100\nwait 5\n";

#[test]
fn bank_one_tables_are_bank_one_regions_with_their_column_count() {
    let Some(s) = ruth() else { return };
    let m = s.region_map().unwrap();
    assert!(m.banked());
    let ledger = common::library().ledgers.iter().find(|l| l.strategy == "ATAFF").expect("the ATAFF ledger");
    let mut bad = Vec::new();
    let mut n = 0;
    for t in ledger.tables.iter().filter(|t| t.def.bank == Some(1)) {
        n += 1;
        let d = &t.def;
        let lo = m.loc(Addr::banked(1, d.addr)).unwrap();
        let hi = lo + (d.nrows() * d.ncols()) as u32 - 1;
        let r = m.at(lo).unwrap();
        if r.entry.as_deref() != Some(&format!("table.{}", t.id)) || r.lo != lo || r.hi != hi || m.row_width(lo) != Some(d.ncols() as u16) {
            bad.push(format!("table.{} {}: region {:?} {}-{}, row width {:?}", t.id, m.addr(lo), r.entry, m.addr(r.lo), m.addr(r.hi), m.row_width(lo)));
        }
        // The same address in the boot bank is something else.
        if let Some(other) = m.loc(Addr::banked(8, d.addr)).and_then(|l| m.at(l)) {
            assert_ne!(other.entry.as_deref(), Some(format!("table.{}", t.id).as_str()));
        }
    }
    eprintln!("{n} bank-1 tables");
    assert!(n >= 10, "the ATAFF ledger's tables are in bank 1");
    assert!(bad.is_empty(), "{} tables not at their region:\n{}", bad.len(), bad.join("\n"));
    // The regions command gives the table with its layout.
    let mut s = s;
    let t = &ledger.tables.iter().find(|t| t.def.bank == Some(1)).unwrap().def;
    let v = s.execute(Command::Regions { lo: Addr::banked(1, t.addr), hi: Addr::banked(1, t.addr) }).unwrap();
    let Some(Value::List(r)) = v.get("regions") else { panic!("{v:?}") };
    assert_eq!(at(&r[0], "lo"), Addr::banked(1, t.addr));
    assert_eq!(r[0].get("layout").and_then(|l| l.get("cols")).and_then(Value::as_i64), Some(t.ncols() as i64));
}

#[test]
fn read_heat_lands_in_bank_one_data_and_in_ram() {
    let Some(mut s) = ruth() else { return };
    s.execute(Command::TrackReads { on: true }).unwrap();
    routine(&mut s, IDLE);
    let reads = |s: &mut Session, a: Addr| {
        let v = s.execute(Command::Inspect { addr: a }).unwrap();
        (num(&v, "reads"), v.get("region").and_then(|r| r.get("kind")).and_then(Value::as_str).unwrap().to_string())
    };
    let (n, kind) = reads(&mut s, Addr::banked(1, 0x2362));
    assert!(n > 0, "1:2362 is read as data at idle");
    assert_eq!(kind, "data");
    let (n, kind) = reads(&mut s, Addr::banked(1, 0x84B2));
    assert!(n > 0, "the task table is read as data");
    assert_eq!(kind, "jump cell");
    // Not in another bank: the heat is banked.
    assert_eq!(reads(&mut s, Addr::banked(0, 0x84B2)).0, 0);
    let ram = s.execute(Command::ReadHeat { lo: Some(Addr::plain(0x0100)), hi: Some(Addr::plain(0x1FFF)), undefined: false, limit: Some(10) }).unwrap();
    assert!(num(&ram, "bytes_read") > 100, "{ram:?}");
    let b1 = s.execute(Command::ReadHeat { lo: Some(Addr::banked(1, 0x2000)), hi: Some(Addr::banked(1, 0xFFFF)), undefined: true, limit: Some(20_000) }).unwrap();
    eprintln!("bank 1: {} bytes read, {} in ledger entries, {} not defined in {} runs", num(&b1, "bytes_read"), num(&b1, "in_entries"), num(&b1, "undefined_bytes"), num(&b1, "undefined_runs"));
    let Some(Value::List(runs)) = b1.get("runs") else { panic!() };
    assert!(runs.iter().all(|r| at(r, "lo").bank == Some(1) && r.get("entry").is_some_and(|e| *e == Value::Null)));
    assert!(runs.iter().any(|r| at(r, "lo").addr <= 0x2362 && 0x2362 <= at(r, "hi").addr), "1:2362 is listed as read and not defined");
    // Off again: the counts go.
    s.execute(Command::TrackReads { on: false }).unwrap();
    assert!(s.execute(Command::ReadHeat { lo: None, hi: None, undefined: false, limit: None }).is_err());
}

#[test]
fn the_checksum_agrees_with_the_verdict_at_load_and_follows_an_edit() {
    let Some(mut s) = ruth() else { return };
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("rule").and_then(Value::as_str), Some("code"), "{c:?}");
    assert_eq!(c.get("sum"), c.get("sum_at_load"), "{c:?}");
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)), "RUTH's own sum holds: {c:?}");
    let Some(Value::List(ranges)) = c.get("ranges") else { panic!("{c:?}") };
    assert!(!ranges.is_empty());
    // A bank-1 byte that the sum covers: 1:2362 (data).
    let old = s.cpu().unwrap().bus.rom_at(Addr::banked(1, 0x2362));
    s.execute(Command::PokeCal { addr: Addr::banked(1, 0x2362), bytes: vec![old.wrapping_add(1)] }).unwrap();
    let c = s.execute(Command::Checksum { lo: Some(Addr::banked(1, 0x2362)), hi: Some(Addr::banked(1, 0x2363)) }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(false)), "{c:?}");
    assert_eq!(at(&c, "sum").addr, 1);
    assert_eq!(at(&c, "fix").addr, 0xFFFF);
    assert_eq!(at(c.get("selection").unwrap(), "lo"), Addr::banked(1, 0x2362));
    s.execute(Command::UndoEdits { last: None }).unwrap();
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)));
}

#[test]
fn a_watchpoint_set_from_the_inspector_stops_after_the_runner_state_writer() {
    let Some(mut s) = ruth() else { return };
    let v = s.execute(Command::Inspect { addr: Addr::plain(0x15C0) }).unwrap();
    let a = at(&v, "addr");
    assert_eq!(a, Addr::plain(0x15C0));
    let kind = v.get("region").and_then(|r| r.get("kind")).and_then(Value::as_str).unwrap().to_string();
    assert!(["ram", "memory"].contains(&kind.as_str()), "{v:?}");
    let m = s.region_map().unwrap();
    assert!(matches!(m.at(m.loc(a).unwrap()).unwrap().kind, RegionKind::Ram | RegionKind::Memory));
    routine(&mut s, DYNO_WOT);
    s.execute(Command::Watch { addr: a, len: 1, on: WatchOn::Write, condition: None }).unwrap();
    let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    let stop = r.get("stop").unwrap_or_else(|| panic!("no stop in a second on the dyno: {r:?}"));
    assert_eq!(stop.get("kind").and_then(Value::as_str), Some("watchpoint"), "{r:?}");
    assert_eq!(at(stop, "by"), Addr::banked(8, 0xECDF), "{stop:?}");
    assert_eq!(at(stop, "addr"), Addr::plain(0x15C0));
    // The inspector names the last writer.
    let v = s.execute(Command::Inspect { addr: a }).unwrap();
    assert_eq!(at(&v, "last_writer"), Addr::banked(8, 0xECDF), "{v:?}");
}
