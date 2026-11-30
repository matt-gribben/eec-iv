//! HX2 proofs (`docs/plans/analysis-workbench.md` Part 5 §5.1, §5.2) on A9L:
//!
//! - Checksum: the image's own word sum over 0x2000-0x9FFF (its table at 0x786A) is 0, becomes
//!   0x000F when the spark_base cell at 0x9580 goes from 0x70 to 0x7F, and is 0 again when the
//!   edit is undone.
//! - Read heat from a routine (the built-in city drive, warm start and three stop-start cycles):
//!   every ROM byte read as data is in a ledger entry or in the read-not-defined runs, and every
//!   byte of those runs is on a data line (`byte`, `word`, `struct`, `vect`, `#args`, ...) or a
//!   bare byte line of SAD's listing (`testdata/A9L_lst.txt`): never inside an instruction.
//! - Find: an instruction pattern finds the `ad3w R30,Rf6,4e` at 0x6350 that loads the purge
//!   delays; a number with a scale finds raw 2600 for 650 rpm at 0.25 per count (0x983A); bytes
//!   taken from the spark table find it.
//! - Data information: windows of tables and curves have lower entropy than windows of code.
//!
//! Heat over a census's conditions is not part of HX2.
mod common;

use eec_emu::addr::Addr;
use eec_emu::session::{Command, FindWhat, RoutineSource, Session, Value};
use std::collections::BTreeMap;

fn a9l() -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn hexv(v: &Value, k: &str) -> u16 {
    Addr::parse_loose(v.get(k).and_then(Value::as_str).unwrap_or_else(|| panic!("no {k} in {v:?}"))).unwrap().addr
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    match v.get(k) {
        Some(Value::List(l)) => l,
        _ => panic!("no {k} in {v:?}"),
    }
}

fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or_else(|| panic!("no {k} in {v:?}"))
}

#[test]
fn the_checksum_holds_breaks_with_an_edit_and_holds_again() {
    let Some(mut s) = a9l() else { return };
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)), "{c:?}");
    assert_eq!(c.get("rule").and_then(Value::as_str), Some("table"));
    assert_eq!(hexv(&c, "table"), 0x786A);
    assert_eq!(c.get("sha256"), c.get("sha256_now"));
    s.execute(Command::PokeCal { addr: Addr::plain(0x9580), bytes: vec![0x7F] }).unwrap();
    let c = s.execute(Command::Checksum { lo: Some(Addr::plain(0x9574)), hi: Some(Addr::plain(0x95C3)) }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(false)));
    // The edit added 0x7F - 0x70 to the low byte of the word at 0x9580: the sum moves by 15.
    assert_eq!(hexv(&c, "sum"), 0x000F);
    assert_eq!(hexv(&c, "fix"), 0xFFF1);
    assert_ne!(c.get("sha256"), c.get("sha256_now"));
    assert!(c.get("selection").is_some(), "{c:?}");
    s.execute(Command::UndoEdits { last: None }).unwrap();
    let c = s.execute(Command::Checksum { lo: None, hi: None }).unwrap();
    assert_eq!(c.get("holds"), Some(&Value::Bool(true)));
    assert_eq!(c.get("sha256"), c.get("sha256_now"));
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
fn every_byte_read_on_a_drive_is_defined_or_listed_and_the_listing_has_it_as_data() {
    let Some(mut s) = a9l() else { return };
    s.execute(Command::TrackReads { on: true }).unwrap();
    s.execute(Command::Plant(eec_emu::session::PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("city-drive".into()), max_seconds: Some(600.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    let rom = (Some(Addr::plain(0x2000)), Some(Addr::plain(0xFFFF)));
    let all = s.execute(Command::ReadHeat { lo: rom.0, hi: rom.1, undefined: false, limit: Some(20_000) }).unwrap();
    let h = s.execute(Command::ReadHeat { lo: rom.0, hi: rom.1, undefined: true, limit: Some(20_000) }).unwrap();
    assert_eq!(all.get("more"), Some(&Value::Bool(false)));
    assert_eq!(h.get("more"), Some(&Value::Bool(false)));
    let undefined = list(&h, "runs");
    let listed: i64 = undefined.iter().map(|r| num(r, "len")).sum();
    eprintln!(
        "a city drive reads {} ROM bytes ({} reads): {} in ledger entries, {} not defined in {} runs",
        num(&all, "bytes_read"),
        num(&all, "reads"),
        num(&all, "in_entries"),
        num(&all, "undefined_bytes"),
        undefined.len()
    );
    assert_eq!(listed, num(&all, "undefined_bytes"));
    assert!(num(&all, "in_entries") > 500, "the drive reads the calibration: {all:?}");
    // The other bytes read are program bytes (jump cells, inline arguments, vectors, the header
    // or code a sum loop reads as words): every byte read is counted once.
    let mut program: BTreeMap<&str, i64> = BTreeMap::new();
    for r in list(&all, "runs").iter().filter(|r| r.get("entry").and_then(Value::as_str).is_none()) {
        let kind = r.get("kind").and_then(Value::as_str).unwrap();
        if ["code", "args", "jump cell", "vector", "header"].contains(&kind) {
            *program.entry(kind).or_default() += num(r, "len");
        }
    }
    eprintln!("program bytes read as data: {program:?}");
    assert_eq!(num(&all, "in_entries") + num(&all, "undefined_bytes") + program.values().sum::<i64>(), num(&all, "bytes_read"));
    // Each byte read and not defined is on a data line of SAD's listing, or a bare byte line.
    const DATA: [&str; 10] = ["byte", "word", "long", "func", "table", "vect", "struct", "#args", "??", ""];
    let lst = listing();
    let mut by: BTreeMap<String, u32> = BTreeMap::new();
    let mut bad = Vec::new();
    for r in undefined {
        for a in hexv(r, "lo")..=hexv(r, "hi") {
            match lst.get(&a) {
                Some(d) if DATA.contains(&d.as_str()) => *by.entry(if d.is_empty() { "bare".into() } else { d.clone() }).or_default() += 1,
                Some(d) => bad.push(format!("{a:04X}: {d} ({})", r.get("kind").and_then(Value::as_str).unwrap())),
                None => bad.push(format!("{a:04X}: not in the listing")),
            }
        }
    }
    eprintln!("listing lines of the bytes read and not defined: {by:?}");
    assert!(bad.is_empty(), "read as data, but an instruction or absent in the listing: {bad:?}");
}

#[test]
fn find_instructions_numbers_and_bytes() {
    let Some(mut s) = a9l() else { return };
    let addrs = |v: &Value| list(v, "found").iter().map(|r| hexv(r, "addr")).collect::<Vec<_>>();
    let find = |s: &mut Session, what: FindWhat, lo: Option<u16>, hi: Option<u16>| s.execute(Command::Find { what, lo: lo.map(Addr::plain), hi: hi.map(Addr::plain), limit: None }).unwrap();
    let f = find(&mut s, FindWhat::Code("ad3w *,Rf6,4e".into()), None, None);
    assert_eq!(addrs(&f), [0x6350], "{f:?}");
    let f = find(&mut s, FindWhat::Value { value: 650.0, scale: 0.25, width: 2, signed: false }, Some(0x8000), Some(0x9FFF));
    assert_eq!(num(&f, "raw"), 2600);
    assert!(addrs(&f).contains(&0x983A), "{f:?}");
    let rom = common::a9l_image().unwrap();
    let head: String = rom[0x9574 - 0x2000..0x9574 - 0x2000 + 8].iter().map(|b| format!("{b:02x} ")).collect();
    let f = find(&mut s, FindWhat::Bytes(head.clone()), None, None);
    assert!(addrs(&f).contains(&0x9574), "{f:?}");
    let f = find(&mut s, FindWhat::Bytes(format!("{} ?? {}", &head[..6], &head[9..])), None, None);
    assert!(addrs(&f).contains(&0x9574), "a wildcard: {f:?}");
    assert_eq!(list(&f, "found").iter().find(|r| hexv(r, "addr") == 0x9574).and_then(|r| r.get("entry")).and_then(Value::as_str), Some("table.spark_base"));
    assert!(s.execute(Command::Find { what: FindWhat::Bytes("1g".into()), lo: None, hi: None, limit: None }).is_err());
}

#[test]
fn calibration_windows_have_lower_entropy_than_code() {
    let Some(mut s) = a9l() else { return };
    let d = s.execute(Command::DataInfo { lo: Addr::plain(0x2000), hi: Addr::plain(0x9FFF), window: Some(1024) }).unwrap();
    let mut code = Vec::new();
    let mut cal = Vec::new();
    for w in list(&d, "windows") {
        let classes = w.get("classes").unwrap();
        let get = |k: &str| classes.get(k).and_then(Value::as_i64).unwrap_or(0);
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
