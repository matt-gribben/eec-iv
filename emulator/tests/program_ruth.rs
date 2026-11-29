//! AN0 on an 8065 image (`docs/plans/analysis-workbench.md`, AN0 on `main`): RUTH's program
//! database (`src/program.rs`, from the wide banked walk `identity65::walk_wide`) agrees with what
//! the RUTH research traced by hand (`research/05-hardware-io/ataff-definition/`).
//!
//! - The data bank after start-up is 1, and the base registers hold the values the notes give
//!   (census-method.md: Rf0 = 2060, Rf2 = 2348, Rf4 = 25C8, Rf8 = 3EE4, ...).
//! - The background task table at 1:84B2, dispatched by `push [R34]` at 8:24F8, is scanned: its
//!   102 entries are code in bank 8, task 54 (8:E98F) among them.
//! - References land where the B5 trace found them: table 1:47CE addressed from 0:8CD0 through
//!   Rf8, the limit 1:2362 read at 8:EE7B through Rf2, the runner state 0x15C0 read at 8:EA01 (in
//!   task 54) and written at 8:ECDF.
//! - The 2-D lookup routine (8:2815, `eec_v_identity::banked_hooks_are_found_per_family`) is a
//!   lookup function, and the database lists calls to it.
//! - A run counts executions per banked location: `coverage` sees the reset path run.
mod common;

use eec_emu::identity;
use eec_emu::program::{loc_of, LookupRole, Program, XrefKind};
use eec_emu::session::{Command, RunLength, Value};

fn ruth() -> Option<Program> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let cpu = eec_emu::machine_with_rom(&rom).unwrap();
    let map = identity::code_map(&cpu.bus);
    Some(Program::build(&cpu.bus, &map))
}

#[test]
fn the_data_bank_and_the_base_registers_are_the_traced_ones() {
    let Some(p) = ruth() else { return };
    assert!(p.banked);
    assert_eq!(p.data_bank, Some(1));
    for (reg, value) in [(0xF0u8, 0x2060u16), (0xF2, 0x2348), (0xF4, 0x25C8), (0xF8, 0x3EE4), (0xFA, 0x4824), (0xFE, 0x63F4)] {
        assert_eq!(p.base(reg).map(|b| b.value), Some(value), "R{reg:02x}");
    }
}

#[test]
fn the_task_table_is_scanned() {
    let Some(p) = ruth() else { return };
    let site = loc_of(Some(8), 0x24F8);
    let f = p.functions_at(site);
    assert!(!f.is_empty(), "the dispatcher is reached");
    // The table's 102 cells (1:84B2) hold 100 distinct routines (8:F0FE and 8:2518 twice, read
    // from the image); the scan reads on past the last task while the words still walk as code,
    // so it can find a few more.
    let dispatched: std::collections::BTreeSet<u32> = f.iter().flat_map(|f| f.dispatches.iter().copied()).collect();
    assert!(dispatched.iter().all(|&e| eec_emu::program::bank_of(e) == 8));
    let rom = common::required("ATAFF/roms/RUTH.bin").unwrap();
    let cells: std::collections::BTreeSet<u32> = (0..102).map(|i| loc_of(Some(8), u16::from_le_bytes([rom[0x10000 + 0x84B2 + 2 * i], rom[0x10000 + 0x84B3 + 2 * i]]))).collect();
    let missing: Vec<String> = cells.difference(&dispatched).map(|&l| p.addr(l).to_string()).collect();
    assert!(missing.is_empty(), "task table entries not dispatched: {missing:?}");
    let task54 = p.function(loc_of(Some(8), 0xE98F)).expect("task 54 is a function");
    assert!(task54.origins.contains(&eec_emu::program::Origin::Table));
    assert!(!task54.context.is_empty());
}

#[test]
fn references_land_where_the_b5_trace_found_them() {
    let Some(p) = ruth() else { return };
    let to = |bank: Option<u8>, a: u16| p.xrefs_to(loc_of(bank, a), 1).iter().map(|x| (p.addr(x.from).to_string(), x.kind, x.via_base)).collect::<Vec<_>>();
    assert!(to(Some(1), 0x47CE).contains(&("0:0x8CD0".into(), XrefKind::Addr, Some(0xF8))));
    assert!(to(Some(1), 0x2362).contains(&("8:0xEE7B".into(), XrefKind::Read, Some(0xF2))));
    let state = to(None, 0x15C0);
    assert!(state.contains(&("8:0xEA01".into(), XrefKind::Read, Some(0xE8))), "{state:?}");
    assert!(state.contains(&("8:0xECDF".into(), XrefKind::Write, Some(0xE8))), "{state:?}");
    assert!(p.functions_at(loc_of(Some(8), 0xEA01)).iter().any(|f| f.entry == loc_of(Some(8), 0xE98F)));
    // 1:2362 is calibration data, read as a scalar.
    assert!(p.cal.iter().any(|c| c.addr == loc_of(Some(1), 0x2362)));
}

#[test]
fn the_lookup_routines_are_found_in_their_bank() {
    let Some(p) = ruth() else { return };
    let table = p.functions_at(loc_of(Some(8), 0x2815));
    assert!(table.iter().any(|f| f.lookup == Some(LookupRole::Table)), "{:?}", table.iter().map(|f| p.addr(f.entry).to_string()).collect::<Vec<_>>());
    for r in [LookupRole::Table, LookupRole::ByteFunction, LookupRole::WordFunction] {
        assert!(p.calls.iter().filter(|c| c.lookup == Some(r)).count() > 10, "{r:?} calls");
    }
}

#[test]
fn a_run_counts_executions_in_banks() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(0.5))).unwrap();
    let c = s.execute(Command::Coverage { details: false }).unwrap();
    let reached = |k: &str| c.get(k).and_then(|v| v.get("reached")).and_then(Value::as_i64).unwrap_or(0);
    assert!(reached("instructions") > 500 && reached("functions") > 20, "{c:?}");
    let f = s.execute(Command::Function { addr: eec_emu::addr::Addr::banked(8, 0x2000) }).unwrap();
    assert!(f.get("entry_executed").and_then(Value::as_i64).unwrap_or(0) >= 1, "{f:?}");
    assert_eq!(f.get("entry").and_then(Value::as_str), Some("8:0x2000"));
}
