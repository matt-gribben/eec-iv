//! EXIT (ABAR0, Scorpio Cosworth 2.9 24V BOB, EEC-V): its definition.
//!
//! The ledger's tables and curves come from the engine-plant census and one recorded drive
//! (`research/05-hardware-io/abar0-definition/r-definition.md`): every one in data bank 1, each
//! table with the column count its lookup passes. A run on the engine plant reads them where the
//! definition says, and the census finds no read lookup the ledger does not define.
//!
//! `EXIT_LEDGER_DIR` (test only) points the tests at another ledger folder, for checking a draft
//! before it is merged; without it they read the repository's ledgers.
mod common;

use eec_emu::census::CensusPlant;
use eec_emu::ledger::Registry;
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

fn registry() -> &'static Arc<Registry> {
    static REG: OnceLock<Arc<Registry>> = OnceLock::new();
    match std::env::var_os("EXIT_LEDGER_DIR") {
        Some(d) => REG.get_or_init(|| Registry::load_dir(std::path::Path::new(&d)).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()))),
        None => common::library(),
    }
}

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(registry().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[test]
fn exit_opens_with_its_definition() {
    let Some(s) = exit() else { return };
    let cpu = s.cpu().unwrap();
    let def = eec_emu::tables::definition_for(registry(), &cpu.bus).expect("EXIT's definition");
    // 57 tables and 252 curves from the first census; the traced definition of 2026-12-01
    // (research/05-hardware-io/abar0-definition/trace/) adds the gated and caller-addressed ones.
    assert_eq!((def.tables.len(), def.functions.len()), (65, 343));
    // No placeholder: every table, curve and axis carries a traced role (agent-tools.md section
    // 6.1.4), and the gearbox's entries are in their own group.
    let names = def.tables.iter().flat_map(|t| [t.name.as_str(), t.rows.name.as_str(), t.cols.name.as_str()]).chain(def.functions.iter().flat_map(|f| [f.name.as_str(), f.x_name.as_str()]));
    let placeholders: Vec<&str> = names.filter(|n| ["Unidentified", "Curve of", "Row index", "Column index", "Input at"].iter().any(|p| n.contains(p))).collect();
    assert!(placeholders.is_empty(), "{placeholders:?}");
    assert!(def.tables.iter().any(|t| t.group == eec_emu::tables::Group::Transmission));
    assert!(def.tables.iter().all(|t| t.bank == Some(1)) && def.functions.iter().all(|f| f.bank == Some(1)));
    // The base spark table: 11 x 9 signed bytes at 1:3850, the one that moved the fired advance
    // (r-definition.md section 3).
    let spark = def.tables.iter().find(|t| t.addr == 0x3850).expect("1:3850");
    assert_eq!((spark.ncols(), spark.signed), (11, true));
}

/// A warm start, part throttle and back to idle on the engine plant: dozens of EXIT's tables are
/// looked up in data bank 1, every one is defined, with the definition's column count.
#[test]
fn exit_reads_its_defined_tables_in_bank_1() {
    let Some(mut s) = exit() else { return };
    let def = eec_emu::tables::definition_for(registry(), &s.cpu().unwrap().bus).unwrap();
    let defined: BTreeMap<u16, usize> = def.tables.iter().map(|t| (t.addr, t.ncols())).collect();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\nthrottle 25\nwait 10\nthrottle 0\nwait 5\n";
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let seen = s.cursor().unwrap().tables();
    assert!(seen.len() >= 40, "{} tables looked up", seen.len());
    for (a, h) in &seen {
        assert_eq!(h.bank, Some(1), "{a:04X}");
        let n = defined.get(a).unwrap_or_else(|| panic!("1:{a:04X} looked up but not defined"));
        assert_eq!(h.ncols as usize, *n, "1:{a:04X}: the run's column count against the definition's");
    }
}

/// The census at idle and part load: every read lookup is in bank 1 and named by the ledger.
#[test]
fn exits_engine_census_is_banked_and_named() {
    let Some(mut s) = exit() else { return };
    let v = s.execute(Command::Census { wiring: Default::default(), conditions: vec!["engine-idle".into(), "engine-part".into()], plant: CensusPlant::Engine, heat: false }).unwrap();
    let Some(Value::List(rows)) = v.get("rows") else { panic!("{v:?}") };
    let read: Vec<&Value> = rows.iter().filter(|r| r.get("read").and_then(Value::as_bool) == Some(true)).collect();
    assert!(read.len() > 150, "{}", read.len());
    let addr = |r: &Value| r.get("addr").and_then(Value::as_str).unwrap_or("").to_string();
    let unbanked: Vec<String> = read.iter().map(|r| addr(r)).filter(|a| !a.starts_with("1:0x")).collect();
    assert!(unbanked.is_empty(), "{unbanked:?}");
    let unnamed: Vec<String> = read.iter().filter(|r| r.get("entry").is_none_or(|e| matches!(e, Value::Null))).map(|r| addr(r)).collect();
    assert!(unnamed.is_empty(), "read lookups EXIT's ledger does not define: {unnamed:?}");
}
