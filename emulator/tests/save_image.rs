//! Saving the edited image (`docs/plans/constants-editor.md` CE2): `save_image` writes the image
//! as it stands, fixes the checksum at the ledger's traced word when asked, and rebases the net
//! change on the file written. The proofs run the saved file's own checksum routine: A9L's
//! `Do_Csum` (0x7844) in its KOEO self-test, seen on the STO line as the ROM-OK burst and the
//! absence of code 15 (`research/08-emulator-notes/checksum-fix-words.md`). Strategy fixtures live
//! here, in test code only (AGENTS.md).
mod common;

use eec_emu::caledit::{CalTarget, CalValue};
use eec_emu::session::{Addr, Command, PlantKind, RoutineSource, Session, Value};
use std::path::PathBuf;

const A9L: &str = "GUFB/roms/A9L.bin";
const BBS4: &str = "CDAN4/roms/BBS4.BIN";

/// A scratch folder of this test's own.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("eec-save-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn load(bytes: Vec<u8>, name: &str) -> Session {
    let mut s = common::session();
    s.execute(Command::Load { path: name.into(), image: bytes, layout: None }).unwrap();
    s
}

fn save(s: &mut Session, path: &std::path::Path, fix: bool) -> Result<Value, String> {
    s.execute(Command::SaveImage { path: path.display().to_string(), fix_checksum: fix })
}

/// A spark cell raised: a tuner's change, the subject of the save.
fn edit_spark(s: &mut Session) {
    s.execute(Command::SetCal { edits: vec![(CalTarget::TableCell { id: "spark_base".into(), row: 2, col: 3 }, CalValue::Eng(30.0))] }).unwrap();
}

/// The KOEO self-test on the bench, as the `koeo` routine runs it: the STO blocks as
/// (class, codes).
fn koeo(s: &mut Session) -> Vec<(String, Vec<i64>)> {
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Builtin("koeo".into()), max_seconds: None }).unwrap();
    let r = s.execute(Command::Codes).unwrap();
    r.get("blocks")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .map(|b| (b.get("class").and_then(Value::as_str).unwrap().to_string(), b.get("codes").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_i64).collect()))
        .collect()
}

fn strategy(s: &Session) -> String {
    s.identity().unwrap().strategy.to_string()
}

/// An unedited image saves byte-identical, and saving it changes nothing in the session.
#[test]
fn an_unedited_save_is_byte_identical() {
    let Some(rom) = common::required(A9L) else { return };
    let dir = scratch("unedited");
    let mut s = load(rom.clone(), "A9L.bin");
    let check = s.save_check().unwrap();
    assert!(!check.unsaved && !check.sum_changed());
    assert_eq!(check.member.as_deref(), Some("openeec-a9l"), "the loaded file is a known stock image");
    let r = save(&mut s, &dir.join("copy.bin"), true).unwrap();
    assert_eq!(r.get("fixed_at"), Some(&Value::Null), "nothing to fix");
    assert_eq!(std::fs::read(dir.join("copy.bin")).unwrap(), rom);
    assert_eq!(s.save_check().unwrap().member.as_deref(), Some("openeec-a9l"), "the copy is still the stock image");
    let _ = std::fs::remove_dir_all(dir);
}

/// An edited A9L saved with the fix: the sum is fixed at the ledger's traced word (0x200A), the
/// session's net change is empty, and the saved file, loaded as a new image, carries the edit and
/// passes its own ROM check (the ROM-OK burst, the pass codes, no 15). The strategy id is the
/// stock image's, so its ledger still applies (Q2); the calibration id is the new bytes'.
#[test]
fn an_edited_save_with_the_fix_passes_its_own_rom_check() {
    let Some(rom) = common::required(A9L) else { return };
    let dir = scratch("fixed");
    let mut s = load(rom.clone(), "A9L.bin");
    let stock = strategy(&s);
    let stock_cal = s.identity().unwrap().calibration;
    edit_spark(&mut s);
    let check = s.save_check().unwrap();
    assert!(check.unsaved && check.sum_changed());
    assert_eq!(check.fix.as_ref().map(|f| f.at), Some(Addr::from(0x200A)), "GUFB names its traced word");
    let file = dir.join("tuned.bin");
    let r = save(&mut s, &file, true).unwrap();
    assert_eq!(r.get("fixed_at").and_then(Value::as_str), Some("0x200A"));
    assert_eq!(r.get("holds"), Some(&Value::Bool(true)));
    assert!(s.net_changes().is_empty(), "the bytes written are the baseline");
    assert!(!s.unsaved());
    assert_eq!(s.save_check().unwrap().path, file.display().to_string(), "the file is the image's now");
    assert_eq!(s.save_check().unwrap().member, None, "the saved file is not a ledger member");
    assert_ne!(s.identity().unwrap().calibration, stock_cal, "the calibration id is the new bytes'");

    let saved = std::fs::read(&file).unwrap();
    assert_eq!(saved.len(), rom.len());
    let differ: Vec<usize> = (0..rom.len()).filter(|&i| rom[i] != saved[i]).collect();
    assert_eq!(differ, vec![0x200B - 0x2000, 0x958B - 0x2000], "the spark cell and the fix word's high byte");

    let mut t = load(saved, "tuned.bin");
    assert_eq!(strategy(&t), stock, "the fix word is not in the strategy id");
    assert_eq!(t.identity().unwrap().calibration, s.identity().unwrap().calibration);
    assert!(t.net_changes().is_empty(), "a fresh load has no edits");
    assert_eq!(t.cpu().unwrap().bus.rom_at(Addr::from(0x958B)), 120, "30 degrees at x0.25");
    let blocks = koeo(&mut t);
    assert!(blocks.iter().any(|(c, _)| c == "hyper"), "Do_Csum passed: the ROM-OK burst is sent: {blocks:?}");
    let fast: Vec<&Vec<i64>> = blocks.iter().filter(|(c, _)| c == "fast").map(|(_, k)| k).collect();
    assert_eq!(fast, vec![&vec![11, 10, 11]], "{blocks:?}");
    assert_eq!(s.identity().unwrap().strategy.to_string(), stock);
    let _ = std::fs::remove_dir_all(dir);
}

/// The same edit saved without the fix: the module's own ROM check fails on the file (code 15,
/// no ROM-OK burst), as the save dialog warns.
#[test]
fn an_edited_save_without_the_fix_fails_its_rom_check() {
    let Some(rom) = common::required(A9L) else { return };
    let dir = scratch("unfixed");
    let mut s = load(rom, "A9L.bin");
    edit_spark(&mut s);
    let file = dir.join("tuned.bin");
    let r = save(&mut s, &file, false).unwrap();
    assert_eq!(r.get("fixed_at"), Some(&Value::Null));
    assert_eq!(r.get("holds"), Some(&Value::Bool(false)));
    assert!(s.net_changes().is_empty(), "saved as it stands");
    let mut t = load(std::fs::read(&file).unwrap(), "tuned.bin");
    let blocks = koeo(&mut t);
    assert!(!blocks.iter().any(|(c, _)| c == "hyper"), "no ROM-OK burst: {blocks:?}");
    assert!(blocks.iter().any(|(c, k)| c == "fast" && k.first() == Some(&15)), "code 15, ROM fail: {blocks:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// After a save, an undo makes the image differ from its file again; reverting it to the saved
/// value is unsaved no more. Overwriting the loaded file in place works the same way.
#[test]
fn undo_after_a_save_marks_the_image_unsaved() {
    let Some(rom) = common::required(A9L) else { return };
    let dir = scratch("undo");
    let file = dir.join("A9L.bin");
    std::fs::write(&file, &rom).unwrap();
    let mut s = load(rom, &file.display().to_string());
    edit_spark(&mut s);
    let v = s.edit_version();
    save(&mut s, &file, true).unwrap();
    assert_ne!(s.edit_version(), v, "a save changes the version the views cache on");
    assert!(!s.unsaved());
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    assert!(s.unsaved(), "undoing the fix differs from the file");
    let net = s.net_changes();
    assert_eq!(net.len(), 1);
    assert_eq!(net[0].at, Addr::from(0x200B));
    s.execute(Command::UndoEdits { last: Some(1) }).unwrap();
    assert_eq!(s.net_changes().len(), 2, "the spark cell and the fix word, against the saved file");
    // Reverting every change goes back to the file as saved.
    let targets = s.net_changes().iter().flat_map(|n| n.revert_targets()).collect();
    s.execute(Command::RevertCal { targets }).unwrap();
    assert!(!s.unsaved());
    assert_eq!(s.current_image().unwrap(), std::fs::read(&file).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

/// Without a traced word the fix is refused and nothing is written; a path that cannot be
/// written leaves the session as it was.
#[test]
fn a_save_that_cannot_be_done_writes_nothing() {
    let Some(rom) = common::required(BBS4) else { return };
    let dir = scratch("refused");
    let mut s = load(rom, "BBS4.BIN");
    s.execute(Command::PokeCal { addr: Addr::banked(1, 0x3000), bytes: vec![0x5A] }).unwrap();
    let check = s.save_check().unwrap();
    assert!(check.sum_changed() && check.fix.is_none(), "CDAN4 names no checksum word");
    let e = save(&mut s, &dir.join("x.bin"), true).unwrap_err();
    assert!(e.contains("names no checksum word"), "{e}");
    assert!(!dir.join("x.bin").exists());
    let e = save(&mut s, &dir.join("no-such-folder").join("x.bin"), false).unwrap_err();
    assert!(e.contains("cannot write"), "{e}");
    assert!(s.unsaved(), "nothing was saved");
    let _ = std::fs::remove_dir_all(dir);
}

/// An 8065 image remapped, fixed at the word the user names and saved, reloads by detection in
/// the new bank order with the edit, and passes its own checksum.
#[test]
fn an_8065_image_remapped_and_saved_reloads_to_the_same_banks() {
    let Some(rom) = common::required(BBS4) else { return };
    let dir = scratch("remap");
    let mut s = load(rom.clone(), "BBS4.BIN");
    let cal = Addr::banked(1, 0x3000);
    let old = s.cpu().unwrap().bus.rom65(1, 0x3000);
    s.execute(Command::PokeCal { addr: cal, bytes: vec![old.wrapping_add(1)] }).unwrap();
    s.execute(Command::FixChecksum { at: Addr::banked(1, 0x2004) }).unwrap();
    s.execute(Command::Remap { order: vec![8, 1] }).unwrap();
    let file = dir.join("remapped.bin");
    let r = save(&mut s, &file, false).unwrap();
    assert_eq!(r.get("holds"), Some(&Value::Bool(true)));
    assert!(!s.unsaved());
    let saved = std::fs::read(&file).unwrap();
    assert_eq!(saved.len(), rom.len());
    let t = load(saved, "remapped.bin");
    assert_eq!(t.cpu().unwrap().bus.image.as_ref().unwrap().bank_map, vec![8, 1], "detected in the new order");
    assert_eq!(t.cpu().unwrap().bus.image.as_ref().unwrap().checksum, Some(0));
    assert_eq!(t.cpu().unwrap().bus.rom65(1, 0x3000), old.wrapping_add(1));
    for b in [1u8, 8] {
        for a in (0x2000u32..0x10000).step_by(0x101) {
            assert_eq!(t.cpu().unwrap().bus.rom65(b, a as u16), s.cpu().unwrap().bus.rom65(b, a as u16), "bank {b} at {a:#x}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
