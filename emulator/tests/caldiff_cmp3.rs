//! CMP3 proofs (`docs/plans/strategy-compare.md`): the calibration compare and copy across,
//! through the session's `compare_cal`, `compare_entry` and `compare_copy`.
//!
//! - Two GUFB catch codes: copying every entry that differs from B into A leaves no difference
//!   inside any ledger entry; what still differs is the header (the checksum fix) and bytes the
//!   ledger does not define.
//! - GUFB into GUFA: GUFA has no ledger, so each GUFB table and curve is found in GUFA by the byte
//!   alignment or the matched code. Of the tables GUFB's own census lists, every one lands at an
//!   address GUFA's census lists as a table (with the ledger's column count, where a condition
//!   read it), and the curves at addresses it lists as curves; a copied table lands there byte
//!   for byte.
mod common;

use eec_emu::session::{Command, Session, Value};

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn pair(a: &str, b: &str) -> Option<Session> {
    let ra = common::required(a)?;
    let rb = common::required(b)?;
    let mut s = Session::new();
    s.execute(Command::Load { path: a.into(), image: ra }).unwrap();
    s.execute(Command::CompareLoad { path: b.into(), image: rb }).unwrap();
    Some(s)
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("no {k} in {v:?}"))
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::List(l)) => l,
        _ => panic!("no list {k} in {v:?}"),
    }
}

fn hexv(v: Option<&Value>) -> Option<u16> {
    v.and_then(Value::as_str).and_then(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).ok())
}

#[test]
fn copying_every_changed_entry_leaves_only_undefined_bytes() {
    for (a, b) in [(A9L, "public/eec-iv/eecanalyzer/GUFB/A9M.BIN"), ("public/eec-iv/eecanalyzer/GUFB/D3D.BIN", "public/eec-iv/eecanalyzer/GUFB/X3Z.BIN")] {
        let Some(mut s) = pair(a, b) else { return };
        let before = s.execute(Command::CompareCal { filter: "changed".into(), limit: 10_000 }).unwrap();
        assert_eq!(num(&before, "missing"), 0, "{a} {b}: one ledger, every entry on both sides");
        let n = num(&before, "changed");
        assert!(n > 0);
        let c = s.execute(Command::CompareCopy { entries: Vec::new(), changed: true }).unwrap();
        assert_eq!(num(&c, "count"), n);
        let after = s.execute(Command::CompareCal { filter: "changed".into(), limit: 10_000 }).unwrap();
        assert_eq!(num(&after, "changed"), 0, "{a} {b}: {after:?}");
        // Every byte still different lies outside the ledger's entries.
        let bytes = s.execute(Command::CompareBytes { mask_header: true, mask_fill: true, masks: Vec::new(), limit: 10_000 }).unwrap();
        let inside: Vec<String> = list(&bytes, "ranges")
            .iter()
            .map(|r| r.get("at").and_then(Value::as_str).unwrap_or("").to_string())
            .filter(|at| ["table.", "function.", "scalar.", "flag."].iter().any(|k| at.starts_with(k)))
            .collect();
        assert!(inside.is_empty(), "{a} {b}: still differs inside entries: {inside:?}");
        eprintln!("{a} <- {b}: {n} entries copied, {} edits, {} byte ranges left outside the ledger", num(&c, "edits"), num(&bytes, "count"));
        // The copies are poke_cal edits in the command log, so a replay needs no second image.
        let log = s.log();
        assert!(log.iter().filter(|e| e.get("cmd").and_then(Value::as_str) == Some("poke_cal")).count() as i64 >= n);
        assert!(!log.iter().any(|e| e.get("cmd").and_then(Value::as_str) == Some("compare_copy")));
    }
}

#[test]
fn a_gufb_table_lands_where_gufa_reads_it() {
    let (a, b) = ("public/eec-iv/eecanalyzer/GUFA/A9S.BIN", A9L);
    let Some(mut s) = pair(a, b) else { return };
    // GUFA has no ledger: the GUFB ledger's wiring (signals vpwr ad:2, maf ad:6, tp ad:7, ect ad:8,
    // act ad:9, ego1 ad:11, bp hsi:2, vss hsi:6; 4 PIPs per revolution).
    let wiring = eec_emu::census::Wiring { vpwr: Some(2), maf: Some(6), tp: Some(7), ect: Some(8), act: Some(9), ego: Some(11), pips_per_rev: Some(4), bp: Some(2), vss: Some(6) };
    let listed = |census: &Value| -> std::collections::BTreeMap<u16, (String, String)> {
        list(census, "rows")
            .iter()
            .filter_map(|r| Some((hexv(r.get("addr"))?, (r.get("kind").and_then(Value::as_str)?.to_string(), r.get("dims").and_then(Value::as_str).unwrap_or("").to_string()))))
            .collect()
    };
    let read = listed(&s.execute(Command::Census { wiring, conditions: Vec::new(), plant: eec_emu::session::CensusPlant::Bench, heat: false }).unwrap());
    // GUFB's own census, on the bench as well: the entries it lists are the lookups to look for.
    let gufb = {
        let mut g = Session::new();
        g.execute(Command::Load { path: b.into(), image: common::required(b).unwrap() }).unwrap();
        listed(&g.execute(Command::Census { wiring: Default::default(), conditions: Vec::new(), plant: eec_emu::session::CensusPlant::Bench, heat: false }).unwrap())
    };
    let cal = s.execute(Command::CompareCal { filter: "all".into(), limit: 10_000 }).unwrap();
    let (mut tables, mut curves, mut curves_unread, mut read_dims) = (0, 0, Vec::new(), 0);
    for e in list(&cal, "rows") {
        let kind = e.get("kind").and_then(Value::as_str).unwrap();
        let Some(at) = hexv(e.get("a").and_then(|x| x.get("lo"))) else { continue };
        let entry = e.get("entry").and_then(Value::as_str).unwrap().to_string();
        if !hexv(e.get("b").and_then(|x| x.get("lo"))).is_some_and(|lo| gufb.contains_key(&lo)) {
            continue;
        }
        match kind {
            "table" => {
                let d = s.execute(Command::CompareEntry { entry: entry.clone() }).unwrap();
                let cols = list(&d, "cols").len();
                let got = read.get(&at).unwrap_or_else(|| panic!("{entry} lands at {at:04X}, which GUFA's census does not list"));
                assert_eq!(got.0, "table", "{entry} at {at:04X}");
                // A gated row (no condition reached the call) has no dims; a read one has them.
                assert!(got.1.is_empty() || got.1.starts_with(&format!("{cols} cols")), "{entry} at {at:04X}: census reads {got:?}, the ledger has {cols} columns");
                read_dims += usize::from(!got.1.is_empty());
                tables += 1;
            }
            "curve" => match read.get(&at) {
                Some(got) => {
                    assert_eq!(got.0, "function", "{entry} at {at:04X}");
                    curves += 1;
                }
                None => curves_unread.push(entry),
            },
            _ => {}
        }
    }
    eprintln!("GUFA: {tables} tables ({read_dims} read with dims) and {curves} curves at addresses its census lists; curves not listed: {curves_unread:?}");
    assert!(tables >= 20 && curves >= 80, "{tables} tables, {curves} curves");
    assert!(curves_unread.is_empty(), "curves GUFB's census lists that land where GUFA's lists none: {curves_unread:?}");
    // Copy one across and read it back at GUFA's address.
    let c = s.execute(Command::CompareCopy { entries: vec!["table.spark_base".into()], changed: false }).unwrap();
    let at = hexv(list(&c, "copied")[0].get("addr")).unwrap();
    let d = s.execute(Command::CompareEntry { entry: "table.spark_base".into() }).unwrap();
    assert_eq!(list(&d, "a_values"), list(&d, "b_values"), "after the copy GUFA's cells at {at:04X} are GUFB's");
    assert_eq!(num(&d, "changed"), 0);
}

#[test]
fn compare_entry_gives_units_and_refuses_unknown_entries() {
    let Some(mut s) = pair(A9L, "public/eec-iv/eecanalyzer/GUFB/A9M.BIN") else { return };
    let d = s.execute(Command::CompareEntry { entry: "table.spark_base".into() }).unwrap();
    assert_eq!(d.get("unit").and_then(Value::as_str), Some("° BTDC"));
    assert_eq!(list(&d, "a_values").len(), list(&d, "rows").len() * list(&d, "cols").len());
    assert_eq!(num(&d, "changed"), 6, "CMP1: 6 spark_base cells differ between A9L and A9M");
    let deltas: Vec<f64> = list(&d, "delta").iter().filter_map(Value::as_f64).filter(|x| *x != 0.0).collect();
    assert_eq!(deltas.len(), 6);
    assert!(s.execute(Command::CompareEntry { entry: "table.nope".into() }).unwrap_err().contains("no entry"));
    assert!(s.execute(Command::CompareCopy { entries: Vec::new(), changed: false }).is_err());
}
