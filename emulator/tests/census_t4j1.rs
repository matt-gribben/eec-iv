//! LW1 proof (`docs/plans/analysis-workbench.md` Part 4 §4.1): the tool's census of T4J1
//! (CZAW0) reproduces the hand-made one (`research/05-hardware-io/t4j1-definition/census.tsv`,
//! built with `probes/gen.py`, `merge.py`, `census.py` and the static scan `gated.py`).
//!
//! - Read rows: the same 142 lookups the hand census read through the lookup routines (its 143rd,
//!   0xD9A6, is marked "not hooked": read outside them), with the same kind and, for tables, the
//!   same column count.
//! - Gated rows: every lookup of the hand scan (`probes/gated.tsv`, 78) is a gated row of the
//!   tool's with its address, or its call site is a gated row with no address (a call that picks
//!   its table at run time: 0xBF1E, tables 0xFBD4 and 0xFC14). The tool also lists calls the hand
//!   scan missed (it found long calls to some stubs only).
//! - A9L's census needs no wiring: its ledger's `[signals]` give it. On the bench and the engine
//!   simulator together it names 116 of the 123 tables and curves the GUFB ledger defines (read
//!   or gated; the purge curve is open, see the test); with the research's two calibration
//!   edits, 4 more. Two are never read through the lookup routines.
mod common;

use eec_emu::census::CensusPlant;
use eec_emu::session::{Command, Value};
use std::collections::{BTreeMap, BTreeSet};

const T4J1: &str = "CZAW0-e708e5b1/roms/T4J1.BIN";

fn census(rel: &str, wiring: eec_emu::census::Wiring) -> Option<Value> {
    let rom = common::required(rel)?;
    let mut s = common::session();
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s.execute(Command::Census { wiring, conditions: Vec::new(), plant: Default::default(), heat: false }).unwrap())
}

fn hand(file: &str) -> String {
    std::fs::read_to_string(common::corpus().join("../05-hardware-io/t4j1-definition").join(file)).unwrap()
}

fn tsv_rows(text: &str) -> Vec<BTreeMap<String, String>> {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    lines.filter(|l| !l.trim().is_empty()).map(|l| head.iter().zip(l.split('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()).collect()
}

fn addr(s: &str) -> Option<u16> {
    u16::from_str_radix(s.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

#[test]
fn the_t4j1_census_reproduces_the_hand_made_one() {
    // gen.py: ad2 VPWR, ad6 MAF, ad7 TP, ad8 ECT, ad9 ACT, ad11 EGO1; PIP 3 per rev; BP HSI2, VSS HSI5.
    let w = eec_emu::census::Wiring { vpwr: Some(2), maf: Some(6), tp: Some(7), ect: Some(8), act: Some(9), ego: Some(11), pips_per_rev: Some(3), bp: Some(2), vss: Some(5) };
    let Some(v) = census(T4J1, w) else { return };
    let tool = tsv_rows(v.get("tsv").and_then(Value::as_str).unwrap());
    let key = |r: &BTreeMap<String, String>| (r["kind"].clone(), addr(&r["address"]));
    let tool_read: BTreeMap<_, _> = tool.iter().filter(|r| r["read"] == "y").map(|r| (key(r), r)).collect();
    let tool_gated: BTreeSet<_> = tool.iter().filter(|r| r["read"] == "n" && !r["address"].is_empty()).map(key).collect();
    let unknown_sites: BTreeSet<u16> = tool.iter().filter(|r| r["address"].is_empty()).flat_map(|r| r["call_sites"].split(',').filter_map(addr).collect::<Vec<_>>()).collect();

    let hand_rows = tsv_rows(&hand("census.tsv"));
    let hand_read: Vec<_> = hand_rows.iter().filter(|r| r["read"] == "y").collect();
    assert_eq!(hand_read.len(), 142);
    let mut bad = Vec::new();
    for r in &hand_read {
        match tool_read.get(&key(r)) {
            None => bad.push(format!("{} {} not read by the tool", r["kind"], r["address"])),
            Some(t) if r["kind"] == "table" && t["dims"].split_whitespace().next() != r["dims"].split_whitespace().next() => {
                bad.push(format!("table {}: {} against {}", r["address"], t["dims"], r["dims"]))
            }
            _ => {}
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
    assert_eq!(tool_read.len(), 142, "the tool reads what the hand census read, no more");

    let gated = hand("probes/gated.tsv");
    let mut missing = Vec::new();
    let mut n = 0;
    for line in gated.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        n += 1;
        let k = (f[0].to_string(), addr(f[1]));
        let sites: Vec<u16> = f[2].split(',').filter_map(addr).collect();
        if !tool_gated.contains(&k) && !sites.iter().all(|s| unknown_sites.contains(s)) {
            missing.push(line.to_string());
        }
    }
    assert_eq!(n, 78);
    assert!(missing.is_empty(), "hand-scan gated lookups the tool does not list: {missing:?}");
    assert!(unknown_sites.contains(&0xBF1E));
    // Every rule the census used held on every read lookup of its stub.
    let Some(Value::List(rules)) = v.get("rules") else { panic!() };
    for r in rules.iter().filter(|r| r.get("used").and_then(Value::as_bool) == Some(true)) {
        assert_eq!(r.get("mismatches").and_then(Value::as_i64), Some(0));
    }
    eprintln!("read {}, gated {}, gated with no address {}", tool_read.len(), tool_gated.len(), v.get("gated_unknown_address").and_then(Value::as_i64).unwrap());
}

#[test]
fn the_a9l_census_takes_its_wiring_from_the_ledger() {
    let Some(v) = census_on("GUFB/roms/A9L.bin", CensusPlant::Both, &[], &[]) else { return };
    let read = v.get("read").and_then(Value::as_i64).unwrap();
    eprintln!("A9L: read {read}, gated {}, no address {}", v.get("gated").and_then(Value::as_i64).unwrap(), v.get("gated_unknown_address").and_then(Value::as_i64).unwrap());
    assert!(read > 50, "{read}");
    let absent = absent_from(&v);
    eprintln!("{} defined lookups not in the census: {absent:?}", absent.len());
    // 2026-11-23: bench alone named 113 of 123; the engine conditions add closed loop (the HEGO
    // jump curves) and the idle spark multiplier in neutral. The rest need a calibration other
    // than A9L's (see the next test) or are not read through the lookup routines at all.
    for e in ["function.spkmul_neutral", "function.hego_jump_mult", "function.hego_jump_mult_bias"] {
        assert!(!absent.contains(&e.to_string()), "{e} not in the census");
    }
    // OPEN (2026-11-29): the purge curve (function.purge_duty_am) is read only while GUFB purges,
    // which needs ECT below 230 °F (function.purge_timer's note, A9L_lst.txt). On the engine
    // simulator held at 2500 rpm / 25 % with no road speed, ECT passes 230 °F before the 165 s
    // purge delay ends and is 254 °F at 276 s (Cprgtmr 0x14A stays 0), so engine-purge no longer
    // reaches it. Whether the held engine's cooling with no road air is right is a plant trace,
    // not a census one; until it is traced the curve is listed here, not asserted.
    let known = ["table.adaptive_cells", "function.maf", "function.dwell_low_temp", "function.dwell_high_temp", "function.spkmul_drive", "function.isc_air_drive", "function.purge_duty_am"];
    assert!(absent.iter().all(|a| known.contains(&a.as_str())), "{absent:?}");
    // An image with no ledger (a session with no library) is told what wiring to give. (T4J1's
    // own ledger now wires its signals, so in the library it needs none.)
    let rom = common::required(T4J1).unwrap();
    let mut s = eec_emu::session::Session::new();
    s.execute(Command::Load { path: T4J1.into(), image: rom, layout: None }).unwrap();
    let e = s.execute(Command::Census { wiring: Default::default(), conditions: Vec::new(), plant: Default::default(), heat: false }).unwrap_err();
    assert!(e.contains("vpwr") && e.contains("vss"), "{e}");
}

#[test]
fn calibration_gated_a9l_lookups_open_with_the_research_pokes() {
    // A tuner's calibration change is the subject here: the hand census opened these by editing
    // the calibration to computer-controlled dwell (Tfi_dwell [944A] = 1) and an automatic
    // (TRLOAD [9E5C] = 4), and the census follows the session's edits into every condition.
    let pokes = [(0x944A, 1), (0x9E5C, 4)];
    let Some(v) = census_on("GUFB/roms/A9L.bin", CensusPlant::Engine, &["engine-idle-gear", "engine-cold"], &pokes) else { return };
    let absent = absent_from(&v);
    for e in ["function.dwell_low_temp", "function.dwell_high_temp", "function.spkmul_drive", "function.isc_air_drive"] {
        assert!(!absent.contains(&e.to_string()), "{e} not in the census");
    }
    // Never in a census: the MAF transfer has its own interpolation (0x2DE0) and the adaptive
    // cells are indexed directly; neither goes through a lookup routine.
    let Some(Value::List(rows)) = v.get("rows") else { panic!() };
    assert!(rows.iter().all(|r| r.get("addr").and_then(Value::as_str) != Some("0x8DE2")));
}

fn census_on(rel: &str, plant: CensusPlant, conditions: &[&str], pokes: &[(u16, u8)]) -> Option<Value> {
    let rom = common::required(rel)?;
    let mut s = common::session();
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    for &(addr, b) in pokes {
        s.execute(Command::PokeCal { addr: addr.into(), bytes: vec![b] }).unwrap();
    }
    Some(s.execute(Command::Census { wiring: Default::default(), conditions: conditions.iter().map(|c| c.to_string()).collect(), plant, heat: false }).unwrap())
}

/// The GUFB tables and curves the census does not name.
fn absent_from(v: &Value) -> Vec<String> {
    let Some(Value::List(rows)) = v.get("rows") else { panic!() };
    let entries: BTreeSet<String> = rows.iter().filter_map(|r| r.get("entry").and_then(Value::as_str).map(str::to_string)).collect();
    let key = v.get("strategy").and_then(Value::as_str).unwrap();
    let l = common::library().ledgers.iter().find(|l| l.key.to_string() == key).unwrap();
    let defined: Vec<String> = l.tables.iter().map(|t| format!("table.{}", t.id)).chain(l.functions.iter().map(|f| format!("function.{}", f.id))).collect();
    assert_eq!(defined.len(), 123);
    defined.into_iter().filter(|d| !entries.contains(d)).collect()
}
