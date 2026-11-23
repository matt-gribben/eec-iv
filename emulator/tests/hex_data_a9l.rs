//! HX2 proofs (`docs/plans/analysis-workbench.md` Part 5 §5.1, §5.2) on A9L:
//!
//! - Checksum: the image's own word sum over 0x2000-0x9FFF is 0, becomes non-zero when one
//!   calibration byte is poked, and is 0 again when the poke is undone.
//! - Read heat: after a census of the GUFB strategy with heat, every ROM byte the strategy read
//!   as data is in a ledger entry or in the read-not-defined list, and every listed byte is in
//!   SAD's listing (`testdata/A9L_lst.txt`) on a data line (`byte`, `word`, `struct`, `vect`,
//!   `#args`, ...) or a bare byte line: never inside an instruction.
//! - Find: an instruction pattern finds the `ad3w R30,Rf6,4e` at 0x6350 that loads the purge
//!   delays (`scalar.purge_timers`, 0x93F6); a value with a scale finds raw 2600 for 650 rpm at
//!   0.25 per count; a byte pattern taken from the spark table finds it.
//! - Data information: windows of tables and curves have lower entropy than windows of code.
mod common;

use eec_emu::session::{Command, Session, Value};
use std::collections::BTreeMap;

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn a9l() -> Option<Session> {
    let rom = common::required(A9L)?;
    let mut s = Session::new();
    s.execute(Command::Load { path: A9L.into(), image: rom }).unwrap();
    Some(s)
}

fn hexv(v: &Value, k: &str) -> u16 {
    u16::from_str_radix(v.get(k).and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap()
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::List(l)) => l,
        _ => panic!("no {k} in {v:?}"),
    }
}

#[test]
fn the_checksum_holds_breaks_with_a_poke_and_holds_again() {
    let Some(mut s) = a9l() else { return };
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)), "{c:?}");
    assert_eq!(hexv(&c, "table"), 0x786A);
    assert_eq!(c.get("sha256"), c.get("sha256_now"));
    s.execute(Command::PokeCal { addr: 0x9580, bytes: vec![0x7F] }).unwrap();
    let c = s.execute(Command::Checksum { lo: Some(0x9574), hi: Some(0x95C3) }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(false)));
    // The poke added 0x7F - 0x70 to the low byte of the word at 0x9580: the sum moves by 15.
    assert_eq!(hexv(&c, "sum"), 0x000F);
    assert_eq!(hexv(&c, "fix"), 0xFFF1);
    assert_ne!(c.get("sha256"), c.get("sha256_now"));
    s.execute(Command::UndoEdits { last: None }).unwrap();
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)));
}

/// SAD's listing: per address, the directive of the line that covers it (`byte`, `word`,
/// `struct`, an instruction mnemonic, or `""` for a bare byte line).
fn listing() -> BTreeMap<u16, String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/A9L_lst.txt")).unwrap();
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let Some((addr, rest)) = line.split_once(": ") else { continue };
        let Ok(a) = u16::from_str_radix(addr, 16) else { continue };
        if addr.len() != 4 {
            continue;
        }
        let mut it = rest.split_whitespace();
        let Some(bytes) = it.next() else { continue };
        if !bytes.split(',').all(|b| b.len() == 2 && u8::from_str_radix(b, 16).is_ok()) {
            continue;
        }
        let directive = it.next().unwrap_or("").to_string();
        for i in 0..bytes.split(',').count() as u16 {
            out.insert(a + i, directive.clone());
        }
    }
    out
}

#[test]
fn every_byte_read_is_defined_or_listed_and_the_listing_has_it_as_data() {
    let Some(mut s) = a9l() else { return };
    s.execute(Command::Census { wiring: Default::default(), conditions: Vec::new(), plant: Default::default(), heat: true }).unwrap();
    let h = s.execute(Command::ReadHeat { lo: None, hi: None, limit: Some(10_000) }).unwrap();
    let n = |k: &str| h.get(k).and_then(Value::as_i64).unwrap();
    let undefined = list(&h, "undefined");
    let listed: i64 = undefined.iter().map(|r| r.get("bytes").and_then(Value::as_i64).unwrap()).sum();
    eprintln!("read {} ROM bytes: {} in entries, {} not defined in {} runs; by kind {:?}", n("bytes_read"), n("in_entries"), n("not_defined"), undefined.len(), h.get("not_defined_by_kind"));
    assert_eq!(h.get("truncated"), Some(&Value::Bool(false)));
    assert_eq!(n("in_entries") + listed, n("bytes_read"), "every byte read is in an entry or listed");
    assert!(n("in_entries") > 1000, "the census reads the calibration");
    // Each listed byte in the listing: on a data line, or a bare byte line; never an instruction.
    const DATA: [&str; 10] = ["byte", "word", "long", "func", "table", "vect", "struct", "#args", "??", ""];
    let lst = listing();
    let mut by: BTreeMap<String, u32> = BTreeMap::new();
    let mut bad = Vec::new();
    for r in undefined {
        let (lo, hi) = (hexv(r, "lo"), hexv(r, "hi"));
        for a in lo..=hi {
            match lst.get(&a) {
                Some(d) if DATA.contains(&d.as_str()) => *by.entry(if d.is_empty() { "bare".into() } else { d.clone() }).or_default() += 1,
                Some(d) => bad.push(format!("{a:04X}: {d} ({})", r.get("kind").and_then(Value::as_str).unwrap())),
                None => bad.push(format!("{a:04X}: not in the listing")),
            }
        }
    }
    eprintln!("listing lines of the bytes read and not defined: {by:?}");
    assert!(bad.is_empty(), "read as data, but an instruction or absent in the listing: {bad:?}");
    // 2026-11-23: the one bare byte is 0x9AA9, the high byte of the word the code reads at
    // 0x9AA8 (`R50 != [9aa8]`, the listing's own comment: 9aa8 = 256) which SAD typed as a byte.
    assert_eq!(by.get("bare"), Some(&1));
}

#[test]
fn find_instructions_values_and_bytes() {
    use eec_emu::datainfo::Pattern;
    let Some(mut s) = a9l() else { return };
    let addrs = |v: &Value| list(v, "results").iter().map(|r| hexv(r, "addr")).collect::<Vec<_>>();
    let f = s.execute(Command::Find { pattern: Pattern::Code("ad3w *,Rf6,4e".into()), lo: None, hi: None, entry: None, limit: None }).unwrap();
    assert_eq!(addrs(&f), [0x6350]);
    let raw = eec_emu::datainfo::raw_of(650.0, 0.25, 2, false).unwrap();
    assert_eq!(raw, 2600);
    let f = s.execute(Command::Find { pattern: Pattern::Value { raw, width: 2, signed: false }, lo: Some(0x8000), hi: None, entry: None, limit: None }).unwrap();
    assert!(addrs(&f).contains(&0x983A), "{f:?}");
    let rom = common::required(A9L).unwrap();
    let head: Vec<Option<u8>> = rom[0x9574 - 0x2000..0x9574 - 0x2000 + 8].iter().map(|&b| Some(b)).collect();
    let f = s.execute(Command::Find { pattern: Pattern::Bytes(head), lo: None, hi: None, entry: None, limit: None }).unwrap();
    assert!(addrs(&f).contains(&0x9574), "{f:?}");
    // Limited to an entry's bytes.
    let f = s.execute(Command::Find { pattern: Pattern::Bytes(vec![Some(rom[0x9580 - 0x2000])]), lo: None, hi: None, entry: Some("table.spark_base".into()), limit: None }).unwrap();
    assert!(addrs(&f).iter().all(|a| (0x9574..=0x95C3).contains(a)) && addrs(&f).contains(&0x9580));
}

#[test]
fn calibration_windows_have_lower_entropy_than_code() {
    let Some(mut s) = a9l() else { return };
    let d = s.execute(Command::DataInfo { lo: None, hi: None, window: Some(1024) }).unwrap();
    let mut code = Vec::new();
    let mut cal = Vec::new();
    for w in list(&d, "windows") {
        let Some(Value::Map(classes)) = w.get("classes") else { panic!() };
        let get = |k: &str| classes.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_i64()).unwrap_or(0);
        let e = w.get("entropy").and_then(Value::as_f64).unwrap();
        if get("code") > 900 {
            code.push(e);
        } else if get("table") + get("curve") > 600 {
            cal.push(e);
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    eprintln!("code windows {} mean {:.2} bits, calibration windows {} mean {:.2} bits", code.len(), mean(&code), cal.len(), mean(&cal));
    assert!(code.len() > 10 && cal.len() >= 2);
    assert!(mean(&cal) + 1.0 < mean(&code));
    assert_eq!(list(&d, "histogram").iter().map(|x| x.as_i64().unwrap()).sum::<i64>(), 0x8000);
}
