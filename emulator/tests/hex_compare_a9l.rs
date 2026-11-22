//! HX1 and CMP1 proofs (`docs/plans/analysis-workbench.md` Part 5, `strategy-compare.md` CMP1),
//! through the session's commands and the core region map and compare.
//!
//! - Every GUFB table and curve is a region at its ledger address and size, and a table's row
//!   width is its column count (so each of its rows is one hex row).
//! - An image against itself has no differences; with one cell poked, that cell and nothing else.
//! - Two GUFB catch codes: every differing byte lies in a ledger entry once the header (the
//!   checksum fix) is masked, or in the short list of undefined bytes this test names.
mod common;

use eec_emu::regions::{RegionKind, RegionMap};
use eec_emu::session::{Command, Session, Value};
use eec_emu::tables::{self, Width};
use eec_emu::{identity, Bus};

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::new();
    s.execute(Command::Load { path: rel.into(), image: rom }).unwrap();
    Some(s)
}

fn compare(a: &str, b: &str, mask_header: bool) -> Option<Value> {
    let mut s = session(a)?;
    let image = common::required(b)?;
    s.execute(Command::CompareLoad { path: b.into(), image }).unwrap();
    Some(s.execute(Command::CompareBytes { mask_header, mask_fill: true, masks: Vec::new(), limit: 10_000 }).unwrap())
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

#[test]
fn every_gufb_table_and_curve_is_a_region_at_its_ledger_address() {
    let Some(rom) = common::required(A9L) else { return };
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let map = identity::code_map(&bus);
    let id = identity::identify_with(&bus, &map);
    let ledger = eec_emu::ledger::Registry::builtin().match_image(&bus, &map, &id).verified().expect("A9L matches GUFB");
    let m = RegionMap::build(&bus, &map, Some(ledger), None);
    let mut bad = Vec::new();
    for t in &ledger.tables {
        let d = &t.def;
        let r = m.at(d.addr);
        let end = d.addr + (d.nrows() * d.ncols()) as u16 - 1;
        if r.entry.as_deref() != Some(&format!("table.{}", t.id)) || r.lo != d.addr || r.hi != end || m.row_width(d.addr) != Some(d.ncols() as u16) {
            bad.push(format!("table.{} {:04x}-{end:04x}: region {:?} {:04x}-{:04x}, row width {:?}", t.id, d.addr, r.entry, r.lo, r.hi, m.row_width(d.addr)));
        }
    }
    for f in &ledger.functions {
        let d = &f.def;
        let n = tables::read_function(&bus, d.addr, d.width, d.x_signed, d.y_signed).len() as u16;
        let end = d.addr + n * if d.width == Width::Word { 4 } else { 2 } - 1;
        let r = m.at(d.addr);
        if r.entry.as_deref() != Some(&format!("function.{}", f.id)) || r.lo != d.addr || r.hi != end {
            bad.push(format!("function.{} {:04x}-{end:04x}: region {:?} {:04x}-{:04x}", f.id, d.addr, r.entry, r.lo, r.hi));
        }
    }
    eprintln!("{} tables, {} curves", ledger.tables.len(), ledger.functions.len());
    assert!(bad.is_empty(), "{} entries not at their region:\n{}", bad.len(), bad.join("\n"));
    assert_eq!(m.at(0x2004).kind, RegionKind::Header);
    assert_eq!(m.describe(0x9585), "table.spark_base row 1 col 7");
}

#[test]
fn an_image_against_itself_and_with_one_cell_poked() {
    let Some(v) = compare(A9L, A9L, false) else { return };
    assert_eq!(num(&v, "count"), 0, "{v:?}");
    let mut s = session(A9L).unwrap();
    s.execute(Command::CompareLoad { path: A9L.into(), image: common::a9l_image().unwrap() }).unwrap();
    s.execute(Command::PokeCal { addr: 0x9580, bytes: vec![0x7F] }).unwrap();
    let v = s.execute(Command::CompareBytes { mask_header: false, mask_fill: false, masks: Vec::new(), limit: 10 }).unwrap();
    let r = list(&v, "ranges");
    assert_eq!(r.len(), 1, "{v:?}");
    assert_eq!(r[0].get("a").and_then(Value::as_str), Some("0x9580"));
    assert_eq!(num(&r[0], "a_len"), 1);
    assert_eq!(r[0].get("at").and_then(Value::as_str), Some("table.spark_base row 1 col 2"));
    // The region view: one table, one cell, in degrees.
    let g = s.execute(Command::CompareRegions { mask_header: false, mask_fill: false, masks: Vec::new() }).unwrap();
    let regs = list(&g, "regions");
    assert_eq!(regs.len(), 1, "{g:?}");
    assert_eq!(regs[0].get("entry").and_then(Value::as_str), Some("table.spark_base"));
    assert_eq!(num(&regs[0], "cells"), 1);
}

#[test]
fn catch_codes_differ_only_in_calibration() {
    // Pairs of GUFB catch codes (same program, different calibration ids). `strict`: every
    // differing byte outside the ledger must be in `LISTED`.
    let pairs = [(A9L, "public/eec-iv/eecanalyzer/GUFB/A9M.BIN", true), (A9L, "public/eec-iv/eecanalyzer/GUFB/A3M.BIN", true), ("public/eec-iv/eecanalyzer/GUFB/D3D.BIN", "public/eec-iv/eecanalyzer/GUFB/X3Z.BIN", false)];
    // The differing bytes of the strict pairs the GUFB ledger does not define (2026-11-22): the
    // sentinel padding after a word curve (0x9CBC-0x9CC7, SAD `func -32768,25559` repeats) and
    // self-test scalars SAD names (Evpmin 0x8F0A, Vevpll 0x8F0E, Fmdtm 0x8F72, the A/C clutch
    // temperature 0x9402). A new undefined difference there fails until defined or listed.
    const LISTED: [&str; 7] = ["0x9CBC", "0x9CC2", "0x9CC6", "0x8F0A", "0x8F0E", "0x8F72", "0x9402"];
    let p = {
        let rom = common::a9l_image().unwrap();
        let mut bus = Bus::new();
        bus.load_rom(&rom).unwrap();
        let map = identity::code_map(&bus);
        eec_emu::program::Program::build(&bus, &map)
    };
    for (a, b, strict) in pairs {
        let Some(v) = compare(a, b, true) else { return };
        assert_eq!((num(&v, "only_a_bytes"), num(&v, "only_b_bytes")), (0, 0), "{a} {b}: one layout, so no shift");
        assert!(num(&v, "changed_bytes") > 0);
        let ranges = list(&v, "ranges");
        let at = |r: &Value| r.get("at").and_then(Value::as_str).unwrap_or("").to_string();
        let code: Vec<String> = ranges.iter().map(at).filter(|w| ["code", "args", "vector", "jump cell"].iter().any(|k| w.starts_with(k))).collect();
        assert!(code.is_empty(), "{a} vs {b}: one program, yet these differ: {code:?}");
        let outside: Vec<(u16, String)> = ranges
            .iter()
            .filter(|r| !["table.", "function.", "scalar.", "flag."].iter().any(|k| at(r).starts_with(k)))
            .map(|r| (u16::from_str_radix(r.get("a").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap(), at(r)))
            .collect();
        let read = outside.iter().filter(|(x, _)| p.cal.iter().any(|c| c.addr <= *x && *x < c.addr + 2)).count();
        eprintln!("{a} vs {b}: {} changed bytes in {} ranges; {} ranges outside the ledger, {read} of them read by the code as scalars", num(&v, "changed_bytes"), num(&v, "count"), outside.len());
        if strict {
            let new: Vec<String> = outside.iter().map(|(x, w)| format!("0x{x:04X} {w}")).filter(|o| !LISTED.iter().any(|l| o.starts_with(l))).collect();
            assert!(new.is_empty(), "{a} vs {b}: differing bytes outside the ledger and the list: {new:?}");
        }
    }
}
