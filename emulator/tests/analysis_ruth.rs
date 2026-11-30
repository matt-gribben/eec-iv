//! AN1 on an 8065 (`docs/plans/analysis-workbench.md` AN1): RUTH (ATAFF).
//!
//! - `find_value` finds RUTH's RPM word (0x0176, `ram.rpmx4`) from two PIP rates, as on A9L:
//!   RAM below 0x2000 is not banked, and the search reads it without side effects.
//! - `slice` from the spark advance word (0x121E) reaches the base-spark blend weight 1:0x4260
//!   through its call 8:0x5F91, whose inline base word names it, and every calibration address
//!   it reaches is banked: tables and curves in data bank 1, read from code in banks 0, 8 and 9.
//!   The base-spark tables' shared call 8:0x6363 takes its table address from its callers in a
//!   register, so the slice lists it as unresolved.
//! - `callgraph` around the word-curve entry 8:0x271D crosses banks: its callers are in banks 0,
//!   8 and 9 (a `rombank n; call`), each with its edge to the entry.
mod common;

use eec_emu::addr::Addr;
use eec_emu::session::{Command, RunLength, Session, Value, ValueOp};
use std::collections::BTreeSet;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn bank(a: &str) -> Option<&str> {
    a.split_once(':').map(|(b, _)| b)
}

#[test]
fn find_value_finds_ruths_rpm_word() {
    let Some(mut s) = ruth() else { return };
    let rpm = |s: &mut Session, r: f64| {
        s.execute(Command::SetPipRpm { rpm: r, pips_per_rev: None }).unwrap();
        s.execute(Command::Run(RunLength::Seconds(1.5))).unwrap();
    };
    rpm(&mut s, 1000.0);
    s.execute(Command::FindValue { op: ValueOp::Start, width: 2, signed: false }).unwrap();
    rpm(&mut s, 2000.0);
    s.execute(Command::FindValue { op: ValueOp::Ratio { ratio: 2.0, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    rpm(&mut s, 1000.0);
    let v = s.execute(Command::FindValue { op: ValueOp::Ratio { ratio: 0.5, tolerance: 0.03 }, width: 2, signed: false }).unwrap();
    let Some(Value::List(c)) = v.get("candidates") else { panic!("{v:?}") };
    eprintln!("RUTH after halving: {} candidates", v.get("count").and_then(Value::as_i64).unwrap());
    let rpmx4 = c.iter().find(|c| c.get("addr").and_then(Value::as_str) == Some("0x0176")).unwrap_or_else(|| panic!("0x0176 not among {c:?}"));
    assert_eq!(rpmx4.get("name").and_then(Value::as_str), Some("ram.rpmx4"));
    assert_eq!(rpmx4.get("value").and_then(Value::as_i64), Some(4000));
    // Candidates are registers and RAM only (below 0x2000, past the SFRs and stack pointers).
    for x in c {
        let a = u16::from_str_radix(x.get("addr").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap();
        assert!((0x24..0x2000).contains(&a), "{x:?}");
    }
}

#[test]
fn a_slice_from_spark_reaches_banked_calibration() {
    let Some(mut s) = ruth() else { return };
    let v = s.execute(Command::Slice { addr: Addr { bank: None, addr: 0x121E }, len: 2 }).unwrap();
    let Some(Value::List(cal)) = v.get("calibration") else { panic!("{v:?}") };
    eprintln!(
        "RUTH slice: {} instructions, {} RAM bytes, {} calibration addresses, {} unresolved lookup calls",
        v.get("instructions").and_then(Value::as_i64).unwrap(),
        v.get("ram_bytes").and_then(Value::as_i64).unwrap(),
        cal.len(),
        v.get("unresolved_lookups").and_then(Value::as_list).map_or(0, |l| l.len())
    );
    // The base-spark blend weight: the curve the call 8:5F91 names in its inline base word (the
    // ledger's call site for function.f_4260).
    let blend = cal.iter().find(|c| c.get("addr").and_then(Value::as_str) == Some("1:0x4260")).unwrap_or_else(|| panic!("1:0x4260 not reached"));
    assert_eq!(blend.get("via").and_then(Value::as_str), Some("function"), "{blend:?}");
    assert_eq!(blend.get("entry").and_then(Value::as_str), Some("function.f_4260"), "{blend:?}");
    assert_eq!(blend.get("at").and_then(Value::as_str), Some("8:0x5F91"), "{blend:?}");
    // The base-spark tables (1:0x426A, 1:0x42CD, borderline 1:0x442B) share the call 8:0x6363,
    // whose table address its callers pass in a register: the slice lists the call as
    // unresolved instead of guessing a table.
    let Some(Value::List(unresolved)) = v.get("unresolved_lookups") else { panic!() };
    assert!(unresolved.iter().any(|u| u.as_str() == Some("8:0x6363")), "{unresolved:?}");
    assert!(cal.iter().all(|c| c.get("addr").and_then(Value::as_str) != Some("1:0x42CD")));
    // Tables are reached too, through their own calls.
    let tables = cal.iter().filter(|c| c.get("via").and_then(Value::as_str) == Some("table")).count();
    assert!(tables >= 20, "{tables}");
    // Every calibration address and the code that reads it are banked.
    let cal_banks: BTreeSet<&str> = cal.iter().filter_map(|c| c.get("addr").and_then(Value::as_str)).map(|a| bank(a).unwrap_or_else(|| panic!("unbanked {a}"))).collect();
    let code_banks: BTreeSet<&str> = cal.iter().filter_map(|c| c.get("at").and_then(Value::as_str)).map(|a| bank(a).unwrap_or_else(|| panic!("unbanked {a}"))).collect();
    eprintln!("calibration in banks {cal_banks:?}, read from banks {code_banks:?}");
    assert!(cal_banks.contains("1"), "{cal_banks:?}");
    assert_eq!(code_banks, BTreeSet::from(["0", "8", "9"]));
    // The ledger names the RAM it passes through: the spark word among it.
    let Some(Value::List(ram)) = v.get("ram") else { panic!() };
    assert!(ram.iter().any(|r| r.as_str() == Some("ram.spark")), "{ram:?}");
    assert_eq!(v.get("truncated").and_then(Value::as_bool), Some(false));
}

#[test]
fn the_call_graph_crosses_banks() {
    let Some(mut s) = ruth() else { return };
    let v = s.execute(Command::CallGraph { addr: Addr { bank: Some(8), addr: 0x271D }, depth: 1 }).unwrap();
    let Some(Value::List(nodes)) = v.get("nodes") else { panic!("{v:?}") };
    let Some(Value::List(edges)) = v.get("edges") else { panic!("{v:?}") };
    let level = |n: &Value| n.get("level").and_then(Value::as_i64).unwrap();
    let root = nodes.iter().find(|n| level(n) == 0).unwrap();
    assert_eq!(root.get("entry").and_then(Value::as_str), Some("8:0x271D"));
    assert_eq!(root.get("lookup").and_then(Value::as_str), Some("word function"));
    let callers: Vec<&str> = nodes.iter().filter(|n| level(n) == -1).map(|n| n.get("entry").and_then(Value::as_str).unwrap()).collect();
    let banks: BTreeSet<&str> = callers.iter().filter_map(|c| bank(c)).collect();
    eprintln!("8:0x271D: {} callers in banks {banks:?}", callers.len());
    assert_eq!(banks, BTreeSet::from(["0", "8", "9"]));
    for c in &callers {
        assert!(edges.iter().any(|e| e.get("from").and_then(Value::as_str) == Some(c) && e.get("to").and_then(Value::as_str) == Some("8:0x271D")), "{c}");
    }
    // The same address in another bank is another place.
    assert!(s.execute(Command::CallGraph { addr: Addr { bank: Some(9), addr: 0x271D }, depth: 1 }).is_err());
}
