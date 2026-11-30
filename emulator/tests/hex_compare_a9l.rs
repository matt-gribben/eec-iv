//! HX1 proofs on A9L (`docs/plans/analysis-workbench.md` Part 5), through the session's region
//! map and commands:
//!
//! - Every GUFB table and curve is a region at its ledger address and size, and a table's row
//!   width is its column count (so each of its rows is one hex row).
//! - The inspector names the cell and its value in units; a bookmark is found at its bytes.
//!
//! The two-image compare (CMP1) is not part of HX1/HX2 and is not ported here.
mod common;

use eec_emu::addr::Addr;
use eec_emu::regions::RegionKind;
use eec_emu::session::{Command, Session, Value};
use eec_emu::tables::{self, Width};

fn a9l() -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[test]
fn every_gufb_table_and_curve_is_a_region_at_its_ledger_address() {
    let Some(s) = a9l() else { return };
    let m = s.region_map().unwrap();
    let ledger = common::gufb();
    let bus = &s.cpu().unwrap().bus;
    let mut bad = Vec::new();
    for t in &ledger.tables {
        let d = &t.def;
        let at = m.loc(Addr::plain(d.addr)).unwrap();
        let r = m.at(at).unwrap();
        let end = at + (d.nrows() * d.ncols()) as u32 - 1;
        if r.entry.as_deref() != Some(&format!("table.{}", t.id)) || r.lo != at || r.hi != end || m.row_width(at) != Some(d.ncols() as u16) {
            bad.push(format!("table.{} {at:04x}-{end:04x}: region {:?} {:04x}-{:04x}, row width {:?}", t.id, r.entry, r.lo, r.hi, m.row_width(at)));
        }
    }
    for f in &ledger.functions {
        let d = &f.def;
        let n = tables::read_function(bus, d.addr, d.width, d.x_signed, d.y_signed).len() as u32;
        let at = m.loc(Addr::plain(d.addr)).unwrap();
        let end = at + n * if d.width == Width::Word { 4 } else { 2 } - 1;
        let r = m.at(at).unwrap();
        if r.entry.as_deref() != Some(&format!("function.{}", f.id)) || r.lo != at || r.hi != end {
            bad.push(format!("function.{} {at:04x}-{end:04x}: region {:?} {:04x}-{:04x}", f.id, r.entry, r.lo, r.hi));
        }
    }
    eprintln!("{} tables, {} curves", ledger.tables.len(), ledger.functions.len());
    assert!(bad.is_empty(), "{} entries not at their region:\n{}", bad.len(), bad.join("\n"));
    assert_eq!(m.at(0x2004).unwrap().kind, RegionKind::Header);
    assert_eq!(m.at(0x2010).unwrap().kind, RegionKind::Vector);
    assert_eq!(m.describe(0x9585), "table.spark_base row 1 col 7");
}

#[test]
fn the_inspector_names_the_cell_and_a_bookmark_is_found_at_its_bytes() {
    let Some(mut s) = a9l() else { return };
    let v = s.execute(Command::Inspect { addr: Addr::plain(0x9580) }).unwrap();
    assert_eq!(v.get("u8").and_then(Value::as_i64), Some(0x70), "{v:?}");
    assert_eq!(v.get("at").and_then(Value::as_str), Some("table.spark_base row 1 col 2"));
    // The ledger's scale for spark_base: 0.25 degree per count.
    assert_eq!(v.get("value").and_then(Value::as_f64), Some(28.0));
    s.execute(Command::Bookmark { id: None, name: "Spark base".into(), addr: Addr::plain(0x9574), len: 80, comment: String::new(), color: None, this_calibration: true }).unwrap();
    let v = s.execute(Command::Inspect { addr: Addr::plain(0x95C3) }).unwrap();
    let Some(Value::List(b)) = v.get("bookmarks") else { panic!("{v:?}") };
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].get("id").and_then(Value::as_str), Some("spark_base"));
    let v = s.execute(Command::Inspect { addr: Addr::plain(0x95C4) }).unwrap();
    assert_eq!(v.get("bookmarks"), Some(&Value::List(Vec::new())));
    // The notes round-trip through their text.
    let text = s.execute(Command::Notes { text: None }).unwrap().get("text").and_then(Value::as_str).unwrap().to_string();
    s.execute(Command::Unbookmark { id: "spark_base".into() }).unwrap();
    let n = s.execute(Command::Notes { text: Some(text) }).unwrap();
    assert_eq!(n.get("bookmarks").and_then(Value::as_i64), Some(1));
}
