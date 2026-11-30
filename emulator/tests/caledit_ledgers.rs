//! The calibration editor's core (`docs/plans/constants-editor.md` CE0) on real ledgers: every
//! target kind on A9L's GUFB ledger, and a banked scalar on RUTH. Strategy fixtures live here, in
//! test code only (AGENTS.md).
mod common;

use eec_emu::caledit::{CalTarget, CalValue, CurveAxis};
use eec_emu::session::{Addr, Command, Session, Value};

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.rsplit('/').next().unwrap().into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn set(s: &mut Session, t: CalTarget, v: CalValue) -> Result<Value, String> {
    s.execute(Command::SetCal { edits: vec![(t, v)] })
}

fn rom(s: &Session, at: Addr, n: u16) -> Vec<u8> {
    (0..n).map(|i| s.cpu().unwrap().bus.rom_at(at.offset(i))).collect()
}

fn value(r: &Value) -> f64 {
    r.get("edits").and_then(Value::as_list).unwrap()[0].get("value").and_then(Value::as_f64).unwrap()
}

/// GUFB's entries by name: a scaled signed word, one element of a byte array, a flag's one bit, a
/// table cell, a curve point; a scalar inside an instruction is refused; the net view names each.
#[test]
fn a9l_entries_edit_by_name() {
    let Some(mut s) = session("GUFB/roms/A9L.bin") else { return };
    // ct_spark_add: word, signed, x0.25 at 0x9432. -3.6 is stored as round(-14.4) = -14.
    let r = set(&mut s, CalTarget::Scalar { id: "ct_spark_add".into(), index: 0 }, CalValue::Eng(-3.6)).unwrap();
    assert_eq!(value(&r), -3.5);
    assert_eq!(rom(&s, Addr::from(0x9432), 2), (-14i16).to_le_bytes().to_vec());
    // inj_firing_order: 8 bytes from 0x91B9; element 5 alone.
    let before = rom(&s, Addr::from(0x91B9), 8);
    set(&mut s, CalTarget::Scalar { id: "inj_firing_order".into(), index: 5 }, CalValue::Raw(3)).unwrap();
    let after = rom(&s, Addr::from(0x91B9), 8);
    assert_eq!((after[5], before[..5] == after[..5], before[6..] == after[6..]), (3, true, true));
    assert!(set(&mut s, CalTarget::Scalar { id: "inj_firing_order".into(), index: 8 }, CalValue::Raw(1)).unwrap_err().contains("element 8 is out of range"));
    // lugsw: bit 0 of 0x9440; the other bits stay.
    let b = rom(&s, Addr::from(0x9440), 1)[0];
    set(&mut s, CalTarget::Flag { id: "lugsw".into() }, CalValue::Raw(i64::from(b & 1 == 0))).unwrap();
    assert_eq!(rom(&s, Addr::from(0x9440), 1)[0], b ^ 1);
    // pump_timeout is an immediate inside an instruction (region = "code"): not editable (D9).
    assert!(set(&mut s, CalTarget::Scalar { id: "pump_timeout".into(), index: 0 }, CalValue::Raw(1)).unwrap_err().contains("code is not editable"));
    // A spark table cell, read back as the table reads it.
    let r = set(&mut s, CalTarget::TableCell { id: "spark_base".into(), row: 2, col: 3 }, CalValue::Eng(28.5)).unwrap();
    let def = common::gufb().table("spark_base").unwrap().def.clone();
    assert_eq!(def.read(&s.cpu().unwrap().bus)[2 * def.ncols() + 3], value(&r));
    // A byte curve: Y of a point is free; an X must keep X descending.
    set(&mut s, CalTarget::CurvePoint { id: "ol_fuel_act".into(), point: 1, axis: CurveAxis::Y }, CalValue::Raw(0x40)).unwrap();
    // X is a signed byte (x2 °F) stored descending (127, 38, 0, -20, -128 on A9L): one above
    // point 1's X breaks point 2's order; equal keeps it.
    let xs = eec_emu::caledit::curve_xs(Addr::from(0x9B48), eec_emu::tables::Width::Byte, true, &|a| s.cpu().unwrap().bus.rom_at(a));
    assert!(xs.len() > 3 && xs[1] < 127, "{xs:?}");
    let e = set(&mut s, CalTarget::CurvePoint { id: "ol_fuel_act".into(), point: 2, axis: CurveAxis::X }, CalValue::Raw(xs[1] + 1)).unwrap_err();
    assert!(e.contains("X descending"), "{e}");
    assert!(set(&mut s, CalTarget::CurvePoint { id: "ol_fuel_act".into(), point: 2, axis: CurveAxis::X }, CalValue::Raw(xs[1])).is_ok(), "equal to its neighbour keeps the order");
    let last = xs.len() - 1;
    assert!(set(&mut s, CalTarget::CurvePoint { id: "ol_fuel_act".into(), point: last, axis: CurveAxis::X }, CalValue::Raw(-100)).unwrap_err().contains("ends it"), "the end X is not edited");
    // The net view names each entry it holds, with its values before and after.
    let net = s.execute(Command::Edits).unwrap().get("net").cloned().unwrap();
    let entries: Vec<&str> = net.as_list().unwrap().iter().filter_map(|n| n.get("entry").and_then(Value::as_str)).collect();
    for want in ["scalar.ct_spark_add", "scalar.inj_firing_order", "flag.lugsw", "table.spark_base", "function.ol_fuel_act"] {
        assert!(entries.contains(&want), "{want} in {entries:?}");
    }
    let cell = net.as_list().unwrap().iter().find(|n| n.get("entry").and_then(Value::as_str) == Some("table.spark_base")).unwrap();
    let v = &cell.get("values").and_then(Value::as_list).unwrap()[0];
    assert_eq!((v.get("row"), v.get("col"), v.get("value").and_then(Value::as_f64)), (Some(&Value::Int(2)), Some(&Value::Int(3)), Some(28.5)));
    // Undo every action: the ROM is the image again.
    let image = s.execute(Command::UndoEdits { last: None }).map(|_| s.current_image().unwrap()).unwrap();
    assert_eq!(image, common::required("GUFB/roms/A9L.bin").unwrap());
}

/// RUTH's PATS enable is a scalar in bank 1 (1:0x2067): edited by name in its own bank. Its PATS
/// route patches the same byte on the bus (a host patch, route "switch"), so the edit is made
/// and reported on the image's own byte under the patch, and the export carries it.
#[test]
fn ruth_banked_scalar_edits_in_its_bank() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    let image = s.current_image().unwrap();
    let r = set(&mut s, CalTarget::Scalar { id: "pats_enable".into(), index: 0 }, CalValue::Raw(0)).unwrap();
    let e = &r.get("edits").and_then(Value::as_list).unwrap()[0];
    assert_eq!((e.get("addr").and_then(Value::as_str), e.get("old"), value(&r)), (Some("1:0x2067"), Some(&Value::from(vec![1u8])), 0.0), "PATS on in the image, off now");
    let edited = s.current_image().unwrap();
    let diff: Vec<usize> = (0..image.len()).filter(|&i| image[i] != edited[i]).collect();
    assert_eq!((diff.len(), diff.first().map(|&i| (image[i], edited[i]))), (1, Some((1, 0))), "one byte of the file");
    let net = s.execute(Command::Edits).unwrap().get("net").cloned().unwrap();
    let n = &net.as_list().unwrap()[0];
    assert_eq!((n.get("addr").and_then(Value::as_str), n.get("entry").and_then(Value::as_str)), (Some("1:0x2067"), Some("scalar.pats_enable")));
    s.execute(Command::RevertCal { targets: vec![CalTarget::Scalar { id: "pats_enable".into(), index: 0 }] }).unwrap();
    assert_eq!(s.current_image().unwrap(), image);
}

/// The constants view on A9L: every scalar element and flag of the ledger, with its value now and
/// as loaded once edited; a scalar inside an instruction and a fixed value are locked, with why.
#[test]
fn a9l_constants_list_values_and_locks() {
    let Some(mut s) = session("GUFB/roms/A9L.bin") else { return };
    let rows = s.constants();
    let row = |rows: &[eec_emu::caledit::ConstantRow], entry: &str, index: Option<usize>| rows.iter().find(|r| r.entry == entry && r.index == index).cloned().unwrap_or_else(|| panic!("{entry}"));
    assert_eq!(rows.iter().filter(|r| r.entry == "scalar.inj_firing_order").count(), 8, "one row per element");
    let spark = row(&rows, "scalar.ct_spark_add", None);
    assert!(spark.locked.is_none() && spark.was.is_none() && spark.value.is_some(), "{spark:?}");
    assert!(matches!(row(&rows, "scalar.pump_timeout", None).locked, Some(eec_emu::caledit::CalEditError::Code { .. })));
    let stoich = row(&rows, "scalar.stoich", None);
    assert!(matches!(stoich.locked, Some(eec_emu::caledit::CalEditError::NoAddress { .. })) && stoich.value.is_some(), "a fixed value shows, locked: {stoich:?}");
    assert!(rows.iter().any(|r| r.entry == "flag.lugsw"));
    set(&mut s, CalTarget::Scalar { id: "ct_spark_add".into(), index: 0 }, CalValue::Eng(-3.5)).unwrap();
    let after = row(&s.constants(), "scalar.ct_spark_add", None);
    assert_eq!((after.value, after.was), (Some(-3.5), spark.value));
}
