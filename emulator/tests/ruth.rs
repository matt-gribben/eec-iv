//! RUTH (ATAFF, Mondeo 2.5 V6, EEC-V): the lead target image (EEC-V build plan §0.3).
//!
//! V3: its ledger carries the static census's definitions (115 tables, 466 functions, every one
//! in bank 1), the session matches the image to it, and a run reads the tables it names in
//! their bank, with the column counts the definitions give.
mod common;

use eec_emu::session::{Command, RunLength, Session};
use std::collections::BTreeMap;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[test]
fn ruth_opens_with_its_definitions() {
    let Some(s) = ruth() else { return };
    let cpu = s.cpu().unwrap();
    let def = eec_emu::tables::definition_for(common::library(), &cpu.bus).expect("RUTH's definition");
    assert_eq!((def.tables.len(), def.functions.len()), (115, 466));
    assert!(def.tables.iter().all(|t| t.bank == Some(1)) && def.functions.iter().all(|f| f.bank == Some(1)));
    // The base spark pair of ATAFF-v5r §2.2: 11 x 9 signed bytes at 1:426A and 1:42CD.
    for a in [0x426A, 0x42CD] {
        let t = def.tables.iter().find(|t| t.addr == a).unwrap_or_else(|| panic!("1:{a:04X}"));
        assert_eq!((t.ncols(), t.signed), (11, true), "1:{a:04X}");
    }
}

/// A run at 1500 rpm (3 PIPs per revolution) looks up dozens of RUTH's tables in data bank 1;
/// every one the definition names has the definition's column count.
#[test]
fn ruth_reads_its_defined_tables_in_bank_1() {
    let Some(mut s) = ruth() else { return };
    let def = eec_emu::tables::definition_for(common::library(), &s.cpu().unwrap().bus).unwrap();
    let defined: BTreeMap<u16, usize> = def.tables.iter().map(|t| (t.addr, t.ncols())).collect();
    s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    let seen = s.cursor().unwrap().tables();
    assert!(seen.len() >= 40, "{} tables looked up", seen.len());
    let mut matched = 0;
    for (a, h) in &seen {
        assert_eq!(h.bank, Some(1), "{a:04X}");
        if let Some(&n) = defined.get(a) {
            assert_eq!(h.ncols as usize, n, "1:{a:04X}: the run's column count against the definition's");
            matched += 1;
        }
    }
    assert!(matched >= 40, "{matched} of {} lookups are defined tables", seen.len());
}
