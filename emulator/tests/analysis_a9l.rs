//! AN1 proofs (`docs/plans/analysis-workbench.md` AN1) on A9L:
//!
//! - `find_value` alone finds the RPM variable from two RPM settings: every word that doubles
//!   when the PIP rate doubles, after a third step back that halves it.
//! - `slice` from Saftot (0x029A) reaches both part-throttle spark tables, 0x9574 and 0x95C4,
//!   from the code alone.
mod common;

use eec_emu::session::{Command, RunLength, ScanOp, Session, Value};

fn a9l() -> Option<Session> {
    let rom = common::required("public/eec-iv/openeec-A9L/A9L.bin")?;
    let mut s = Session::new();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom }).unwrap();
    Some(s)
}

fn addrs(v: &Value) -> Vec<u16> {
    let Some(Value::List(l)) = v.get("candidates") else { panic!("{v:?}") };
    l.iter().map(|c| u16::from_str_radix(c.get("addr").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap()).collect()
}

#[test]
fn find_value_finds_rpm_from_two_settings() {
    let Some(mut s) = a9l() else { return };
    let rpm = |s: &mut Session, r: f64| {
        s.execute(Command::SetPipRpm { rpm: r, pips_per_rev: None }).unwrap();
        s.execute(Command::Run(RunLength::Seconds(1.5))).unwrap();
    };
    rpm(&mut s, 1000.0);
    s.execute(Command::FindValue { op: ScanOp::Start, width: 2, signed: false }).unwrap();
    rpm(&mut s, 2000.0);
    let v = s.execute(Command::FindValue { op: ScanOp::Ratio { ratio: 2.0, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    eprintln!("after doubling: {} candidates {:?}", v.get("count").and_then(Value::as_i64).unwrap(), v.get("candidates"));
    rpm(&mut s, 1000.0);
    let v = s.execute(Command::FindValue { op: ScanOp::Ratio { ratio: 0.5, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    let found = addrs(&v);
    eprintln!("after halving: {found:04X?} {:?}", v.get("candidates"));
    assert!(found.contains(&0x00AE), "Rpmx4 (0x00AE) among {found:04X?}");
    assert!(found.len() <= 4, "{found:04X?}");
}

#[test]
fn a_slice_from_saftot_reaches_both_spark_tables() {
    let Some(mut s) = a9l() else { return };
    let v = s.execute(Command::Slice { addr: 0x029A, len: 2 }).unwrap();
    let Some(Value::List(cal)) = v.get("calibration") else { panic!("{v:?}") };
    let at = |a: &str| cal.iter().find(|c| c.get("addr").and_then(Value::as_str) == Some(a));
    eprintln!(
        "slice: {} instructions, {} RAM bytes, {} calibration addresses, entries {:?}, unresolved {:?}, truncated {:?}",
        v.get("instructions").and_then(Value::as_i64).unwrap(),
        v.get("ram_bytes").and_then(Value::as_i64).unwrap(),
        cal.len(),
        v.get("entries"),
        v.get("unresolved_lookups"),
        v.get("truncated")
    );
    for t in ["0x9574", "0x95C4"] {
        let c = at(t).unwrap_or_else(|| panic!("{t} not reached"));
        assert_eq!(c.get("via").and_then(Value::as_str), Some("table"), "{c:?}");
        eprintln!("{t}: {c:?}");
    }
}
