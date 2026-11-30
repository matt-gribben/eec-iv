//! AN1 proofs (`docs/plans/analysis-workbench.md` AN1) on A9L:
//!
//! - `find_value` alone finds the RPM variable from two RPM settings: every word that doubles
//!   when the PIP rate doubles, after a third step back that halves it.
//! - `slice` from Saftot (0x029A) reaches both part-throttle spark tables, 0x9574 and 0x95C4,
//!   from the code alone.
//! - `callgraph` around the table lookup routine lists its callers, each calling it.
mod common;

use eec_emu::addr::Addr;
use eec_emu::session::{Command, RunLength, Session, Value, ValueOp};

fn a9l() -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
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
    // A later op before a start is refused.
    assert!(s.execute(Command::FindValue { op: ValueOp::Changed, width: 2, signed: false }).unwrap_err().contains("start first"));
    rpm(&mut s, 1000.0);
    let v = s.execute(Command::FindValue { op: ValueOp::Start, width: 2, signed: false }).unwrap();
    assert!(v.get("count").and_then(Value::as_i64).unwrap() > 4000, "{v:?}");
    rpm(&mut s, 2000.0);
    let v = s.execute(Command::FindValue { op: ValueOp::Ratio { ratio: 2.0, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    eprintln!("after doubling: {} candidates {:?}", v.get("count").and_then(Value::as_i64).unwrap(), v.get("candidates"));
    rpm(&mut s, 1000.0);
    let v = s.execute(Command::FindValue { op: ValueOp::Ratio { ratio: 0.5, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    let found = addrs(&v);
    eprintln!("after halving: {found:04X?} {:?}", v.get("candidates"));
    assert!(found.contains(&0x00AE), "Rpmx4 (0x00AE) among {found:04X?}");
    assert!(found.len() <= 4, "{found:04X?}");
    // The ledger names it, and its value is RPM x 4.
    let Some(Value::List(c)) = v.get("candidates") else { panic!() };
    let rpmx4 = c.iter().find(|c| c.get("addr").and_then(Value::as_str) == Some("0x00AE")).unwrap();
    assert_eq!(rpmx4.get("name").and_then(Value::as_str), Some("ram.rpmx4"));
    assert_eq!(rpmx4.get("value").and_then(Value::as_i64), Some(4000));
}

#[test]
fn a_slice_from_saftot_reaches_both_spark_tables() {
    let Some(mut s) = a9l() else { return };
    let v = s.execute(Command::Slice { addr: Addr { bank: None, addr: 0x029A }, len: 2 }).unwrap();
    let Some(Value::List(cal)) = v.get("calibration") else { panic!("{v:?}") };
    let at = |a: &str| cal.iter().find(|c| c.get("addr").and_then(Value::as_str) == Some(a));
    eprintln!(
        "slice: {} instructions, {} RAM bytes, {} calibration addresses, unresolved {:?}, truncated {:?}",
        v.get("instructions").and_then(Value::as_i64).unwrap(),
        v.get("ram_bytes").and_then(Value::as_i64).unwrap(),
        cal.len(),
        v.get("unresolved_lookups"),
        v.get("truncated")
    );
    for (t, entry) in [("0x9574", "table.spark_base"), ("0x95C4", "table.spark_lom_sea")] {
        let c = at(t).unwrap_or_else(|| panic!("{t} not reached"));
        assert_eq!(c.get("via").and_then(Value::as_str), Some("table"), "{c:?}");
        assert_eq!(c.get("entry").and_then(Value::as_str), Some(entry), "{c:?}");
        eprintln!("{t}: {c:?}");
    }
    assert_eq!(v.get("truncated").and_then(Value::as_bool), Some(false));
    // The RAM it passes through is named from the ledger, Saftot itself among it.
    let Some(Value::List(ram)) = v.get("ram") else { panic!() };
    assert!(ram.iter().any(|r| r.as_str() == Some("ram.saftot")), "{ram:?}");
    // A ROM address is not a variable.
    assert!(s.execute(Command::Slice { addr: Addr { bank: None, addr: 0x9574 }, len: 1 }).is_err());
}

#[test]
fn the_call_graph_lists_the_table_routines_callers() {
    let Some(mut s) = a9l() else { return };
    // Not an entry: the error names the function it is in.
    let e = s.execute(Command::CallGraph { addr: Addr { bank: None, addr: 0x36EB }, depth: 1 }).unwrap_err();
    assert!(e.contains("not a function entry") || e.contains("not in any function"), "{e}");
    let v = s.execute(Command::CallGraph { addr: Addr { bank: None, addr: 0x36EA }, depth: 1 }).unwrap();
    let Some(Value::List(nodes)) = v.get("nodes") else { panic!("{v:?}") };
    let Some(Value::List(edges)) = v.get("edges") else { panic!("{v:?}") };
    let level = |n: &Value| n.get("level").and_then(Value::as_i64).unwrap();
    let callers: Vec<&str> = nodes.iter().filter(|n| level(n) == -1).map(|n| n.get("entry").and_then(Value::as_str).unwrap()).collect();
    eprintln!("callers of 0x36EA: {callers:?}");
    assert!(callers.len() >= 5, "{callers:?}");
    let root = nodes.iter().find(|n| level(n) == 0).unwrap();
    assert_eq!(root.get("lookup").and_then(Value::as_str), Some("table"));
    // Every caller has an edge to the routine; addresses carry no bank on an 8061.
    for c in &callers {
        assert!(!c.contains(':'));
        assert!(edges.iter().any(|e| e.get("from").and_then(Value::as_str) == Some(c) && e.get("to").and_then(Value::as_str) == Some("0x36EA")), "{c}");
    }
}
