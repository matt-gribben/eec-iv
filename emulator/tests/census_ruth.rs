//! LW1 on an 8065 (`docs/plans/analysis-workbench.md` Part 4 §4.1): RUTH's (ATAFF) lookup census.
//!
//! - The bench conditions drive raw A/D inputs, which an 8065 reads through its external
//!   converter; the census says so and asks for the engine conditions.
//! - On the engine simulator (idle and part load), every lookup read is in data bank 1, written
//!   `1:0x....`, and every one is a table or curve RUTH's ledger defines.
//! - RUTH's lookup entries push the PSW (`pushp`, 8:0x26AA, 8:0x2802) before the hook, so the
//!   caller's return address is under the top of the stack; the census finds it there, and from
//!   the calls it returns to verifies the inline base-word rule on some stubs and decodes gated
//!   lookups by it. Call sites are in banks 0, 8 and 9.
//! - With `heat`, the conditions' data reads are added to the session's read heat.
mod common;

use eec_emu::census::CensusPlant;
use eec_emu::session::{Command, Session, Value};
use std::collections::BTreeSet;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn census(s: &mut Session, plant: CensusPlant, conditions: &[&str], heat: bool) -> Result<Value, String> {
    s.execute(Command::Census { wiring: Default::default(), conditions: conditions.iter().map(|c| c.to_string()).collect(), plant, heat })
}

fn tsv_rows(text: &str) -> Vec<std::collections::BTreeMap<String, String>> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    lines.filter(|l| !l.trim().is_empty()).map(|l| head.iter().zip(l.split('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()).collect()
}

#[test]
fn the_bench_census_is_refused_on_an_8065() {
    let Some(mut s) = ruth() else { return };
    let e = census(&mut s, CensusPlant::Bench, &[], false).unwrap_err();
    assert!(e.contains("external converter") && e.contains("plant engine"), "{e}");
}

#[test]
fn ruths_engine_census_is_banked_and_named() {
    let Some(mut s) = ruth() else { return };
    let v = census(&mut s, CensusPlant::Engine, &["engine-idle", "engine-part"], true).unwrap();
    let num = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("no {k}"));
    let rows = tsv_rows(v.get("tsv").and_then(Value::as_str).unwrap());
    let read: Vec<_> = rows.iter().filter(|r| r["read"] == "y").collect();
    eprintln!("RUTH: read {}, gated {}, gated with no address {}", num("read"), num("gated"), num("gated_unknown_address"));
    assert_eq!(read.len() as i64, num("read"));
    assert!(read.len() > 200, "{}", read.len());
    // Every lookup read is in data bank 1 and is one RUTH's ledger defines.
    let unbanked: Vec<_> = read.iter().filter(|r| !r["address"].starts_with("1:0x")).map(|r| r["address"].clone()).collect();
    assert!(unbanked.is_empty(), "{unbanked:?}");
    let unnamed: Vec<_> = read.iter().filter(|r| r["entry"].is_empty()).map(|r| r["address"].clone()).collect();
    assert!(unnamed.is_empty(), "read lookups RUTH's ledger does not define: {unnamed:?}");

    // The census verified the inline base-word rule on some stubs (in bank 8), with no mismatch
    // where it used one, and decoded gated lookups with it, all in data bank 1.
    let Some(Value::List(rules)) = v.get("rules") else { panic!("{v:?}") };
    let used: Vec<&Value> = rules.iter().filter(|r| r.get("used").and_then(Value::as_bool) == Some(true)).collect();
    assert!(!used.is_empty(), "no rule verified: {rules:?}");
    for r in &used {
        assert_eq!(r.get("mismatches").and_then(Value::as_i64), Some(0), "{r:?}");
        assert!(r.get("stub").and_then(Value::as_str).is_some_and(|s| s.starts_with("8:0x")), "{r:?}");
    }
    let gated: Vec<_> = rows.iter().filter(|r| r["read"] == "n" && !r["address"].is_empty()).collect();
    assert!(gated.len() >= 20, "{}", gated.len());
    assert!(gated.iter().all(|r| r["address"].starts_with("1:0x")), "{gated:?}");

    // Call sites name their banks; RUTH calls its lookups from banks 0, 8 and 9.
    let banks: BTreeSet<&str> = rows.iter().flat_map(|r| r["call_sites"].split(',')).filter_map(|c| c.split_once(':').map(|(b, _)| b)).collect();
    assert_eq!(banks, BTreeSet::from(["0", "8", "9"]));

    // heat: the two conditions' data reads are the session's read heat now (it never ran).
    assert!(num("heat_bytes") > 1000);
    let h = s.execute(Command::ReadHeat { lo: None, hi: None, undefined: false, limit: Some(1) }).unwrap();
    assert_eq!(h.get("bytes_read").and_then(Value::as_i64), Some(num("heat_bytes")));
}
