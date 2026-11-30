//! LW2 proofs (`docs/plans/analysis-workbench.md` Part 4 §4.3): the ledger draft.
//!
//! - Every entry of the GUFB, T4J1, VET1 and RUTH (ATAFF, 8065) ledgers dropped and defined again
//!   through the draft, key by key from its values, gives the file byte for byte, and the draft
//!   loads at each step.
//! - A new entry goes in with only its own lines changed, and its diff names only them.
//! - Label rules: FACT needs evidence of a FACT kind; research evidence does not make FACT.
//! - `reverify` catches a reference the image does not hold (an 8061 curve, and an 8065 curve
//!   read in its bank).
//! - On RUTH a lookup the run recorded is defined with its banked address (`1:0x....`) and its
//!   banked call sites, and the draft written to a temp copy loads with the entry in bank 1.
//!
//! The drafts read the repository's ledgers; every write goes to a temp copy.
mod common;

use eec_emu::addr::Addr;
use eec_emu::draft::{entry_path, Draft};
use eec_emu::session::{Command, Session, Value};
use eec_emu::toml::Value as T;
use std::path::{Path, PathBuf};

const LEDGERS: [&str; 4] = ["GUFB", "CZAW0-e708e5b1", "50a1cbf8", "ATAFF"];

fn ledger(dir: &str) -> PathBuf {
    common::corpus().join(dir).join("ledger.toml")
}

fn open(dir: &str) -> Option<(Draft, String)> {
    if !common::corpus().is_dir() {
        return None;
    }
    let file = ledger(dir);
    let text = std::fs::read_to_string(&file).unwrap();
    Some((Draft::open_file(&file).unwrap(), text))
}

fn entries(text: &str) -> Vec<String> {
    let tree = eec_emu::toml::parse_toml(text).unwrap();
    let mut out = Vec::new();
    for e in &tree.entries {
        if let T::Table(t) = &e.value {
            if eec_emu::draft::ENTRY_KINDS.contains(&e.key.as_str()) {
                for x in &t.entries {
                    let path = format!("{}.{}", e.key, x.key);
                    if entry_path(&path).is_ok() {
                        out.push(path);
                    }
                }
            }
        }
    }
    out
}

/// A temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let p = std::env::temp_dir().join(format!("eec-draft-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_entry_redefined_through_the_draft_gives_the_file_byte_for_byte() {
    for dir in LEDGERS {
        let Some((mut d, text)) = open(dir) else { return };
        assert!(d.problems().is_empty(), "{dir}: {:?}", d.problems());
        let all = entries(&text);
        assert!(all.len() > 100, "{dir}: {}", all.len());
        // Drop every entry, then define each again from its values (in file order).
        let saved: Vec<(String, Vec<(String, T)>)> = all.iter().map(|e| (e.clone(), d.entry(e).unwrap())).collect();
        let mut refused = Vec::new();
        for e in all.iter().rev() {
            // Entries something else needs (an axis a table uses, RAM a profile reads, the curve a
            // capability needs) cannot be dropped: the ledger would not load. Those are changed in
            // place instead (a note added), so the rewrite below has something to undo.
            if let Err(err) = d.drop_entry(e) {
                assert!(err.starts_with("refused, the ledger would not load"), "{dir}: {e}: {err}");
                d.define(e, vec![("note".into(), Some(T::Str("draft test".into())))], false).unwrap();
                refused.push(e.clone());
            }
        }
        eprintln!("{dir}: {} entries dropped and defined again, {} rewritten in place (needed elsewhere)", all.len() - refused.len(), refused.len());
        assert_eq!(d.changes().len(), all.len());
        for (e, keys) in &saved {
            d.define(e, keys.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect(), true).unwrap_or_else(|err| panic!("{dir}: {e}: {err}"));
        }
        assert_eq!(d.text(), text, "{dir}");
        assert!(d.changes().is_empty(), "{dir}");
        assert!(d.diff().is_empty());
        assert!(d.problems().is_empty());
    }
}

#[test]
fn a_new_entry_changes_only_its_own_lines() {
    for (dir, addr) in [("CZAW0-e708e5b1", "0xE000"), ("ATAFF", "1:0x7E00")] {
        let Some((mut d, text)) = open(dir) else { return };
        let s = |x: &str| Some(T::Str(x.into()));
        d.define("function.f_new", vec![("addr".into(), s(addr)), ("width".into(), s("byte")), ("label".into(), s("UNKNOWN"))], false).unwrap();
        let st = d.problems();
        assert!(!st.is_empty() && st.iter().all(|(_, r)| r.starts_with("missing")), "{dir}: {st:?}");
        let diff = d.diff();
        let minus = diff.lines().skip(2).filter(|l| l.starts_with('-')).count();
        let plus: Vec<&str> = diff.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).collect();
        assert_eq!(minus, 0, "{diff}");
        assert_eq!(plus.first(), Some(&"+[function.f_new]"), "{diff}");
        assert!(plus.iter().any(|l| l.contains(&format!("\"{addr}\""))), "the address as the ledger spells it: {diff}");
        // Placed after the last function.
        let t = d.text();
        let at = t.find("[function.f_new]").unwrap();
        assert!(!t[at + 1..].contains("[function."), "{dir}: after every other function");
        // Dropping it gives the file back.
        d.drop_entry("function.f_new").unwrap();
        assert_eq!(d.text(), text);
    }
}

#[test]
fn label_rules_hold() {
    let Some((mut d, _)) = open(LEDGERS[1]) else { return };
    let first_fn = entries(&d.text()).into_iter().find(|e| e.starts_with("function.")).unwrap();
    let label = |d: &Draft| d.entry(&first_fn).unwrap().iter().find(|(k, _)| k == "label").and_then(|(_, v)| v.as_str().map(str::to_string));
    if label(&d).as_deref() != Some("FACT") {
        let e = d.set_label(&first_fn, None, Some("FACT")).unwrap_err();
        assert!(e.contains("needs evidence"), "{e}");
        let ev = |kind: &str| vec![("kind".to_string(), T::Str(kind.into())), ("src".to_string(), T::Str("test".into()))];
        d.attach(&first_fn, ev("research"), None, None).unwrap();
        assert!(d.set_label(&first_fn, None, Some("FACT")).is_err(), "research evidence does not make FACT");
        d.attach(&first_fn, ev("listing"), None, None).unwrap();
        d.set_label(&first_fn, None, Some("FACT")).unwrap();
    }
    // A field label that is not FACT or INFERENCE is refused, and an unknown key too.
    assert!(d.set_label(&first_fn, Some("addr"), Some("UNKNOWN")).is_err());
    let e = d.define(&first_fn, vec![("colour".into(), Some(T::Str("red".into())))], false).unwrap_err();
    assert!(e.contains("unknown key"), "{e}");
    // An expect needs the log it is the result of.
    let ev = vec![("kind".to_string(), T::Str("probe".into())), ("src".to_string(), T::Str("test".into())), ("expect".to_string(), T::Str("probe: x".into()))];
    let e = d.attach(&first_fn, ev, None, None).unwrap_err();
    assert!(e.contains("needs a log"), "{e}");
    // A bad entry path.
    assert!(d.define("table.Bad", vec![], false).is_err());
}

/// `reverify` of the draft of `dir` limited to `entry`, with its first reference pair's Y moved
/// by one: passes first, fails after.
fn reverify_catches(dir: &str, entry: &str) {
    if !common::corpus().is_dir() {
        return;
    }
    let mut s = Session::new();
    s.execute(Command::DraftOpen { path: Some(ledger(dir).display().to_string()) }).unwrap();
    let no_logs = |_: &mut Session, _: &str, _: &Path| -> Result<(String, Value), String> { unreachable!("logs off") };
    let only = vec![entry.to_string()];
    let r = s.reverify(None, false, &only, &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(true)), "{dir}: {r:?}");
    assert!(r.get("all").and_then(Value::as_list).unwrap().iter().any(|c| c.get("check").and_then(Value::as_str) == Some("reference")), "{r:?}");
    // The first pair's Y changed by one: the draft still loads, the image disagrees.
    let Value::Map(st) = s.execute(Command::Draft { entry: Some(entry.into()) }).unwrap() else { panic!() };
    let e = st.iter().find(|(k, _)| k == "entry").unwrap().1.clone();
    let Some(Value::List(mut pairs)) = e.get("reference").cloned() else { panic!("{e:?}") };
    let Value::List(p0) = &mut pairs[0] else { panic!() };
    let Value::Int(y) = p0[1] else { panic!() };
    p0[1] = Value::Int(y ^ 1);
    s.execute(Command::Define { entry: entry.into(), fields: vec![("reference".into(), Value::List(pairs))], replace: false }).unwrap();
    let r = s.reverify(None, false, &only, &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(false)));
    let Some(Value::List(failed)) = r.get("failed") else { panic!() };
    assert!(failed[0].get("detail").and_then(Value::as_str).unwrap().starts_with("pair 0:"), "{failed:?}");
    s.execute(Command::DraftDiscard).unwrap();
}

#[test]
fn reverify_catches_a_reference_the_image_does_not_hold() {
    reverify_catches("GUFB", "function.thermistor");
}

#[test]
fn reverify_reads_an_8065_reference_in_its_bank() {
    reverify_catches("ATAFF", "function.thermistor");
}

/// A signed scalar's `reference` is written as its signed value in some ledgers (ANTI's word -4260
/// at 0xC4F0, GTAS4's byte -40 at 0xCE7A) and as the raw one in others (GUFB's psibrn): `reverify`
/// takes either.
#[test]
fn reverify_reads_a_signed_scalar_as_signed() {
    if !common::corpus().is_dir() {
        return;
    }
    let no_logs = |_: &mut Session, _: &str, _: &Path| -> Result<(String, Value), String> { unreachable!("logs off") };
    for (dir, entry, want) in [("GHAJ0", "scalar.overboost_cut_error", -4260i64), ("GTAS4", "scalar.spark_min", -40), ("GUFB", "scalar.psibrn", 63898)] {
        let mut s = Session::new();
        s.execute(Command::DraftOpen { path: Some(ledger(dir).display().to_string()) }).unwrap();
        let Value::Map(st) = s.execute(Command::Draft { entry: Some(entry.into()) }).unwrap() else { panic!() };
        let e = st.iter().find(|(k, _)| k == "entry").unwrap().1.clone();
        assert_eq!(e.get("signed"), Some(&Value::Bool(true)), "{dir} {entry}");
        assert_eq!(e.get("reference"), Some(&Value::Int(want)), "{dir} {entry}");
        let r = s.reverify(None, false, &[entry.to_string()], &no_logs).unwrap();
        assert_eq!(r.get("passed"), Some(&Value::Bool(true)), "{dir}: {r:?}");
        s.execute(Command::DraftDiscard).unwrap();
    }
}

#[test]
fn a_ruth_lookup_is_defined_with_its_banks() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    // RUTH's strategy folder copied to a temp folder: every write goes there.
    let tmp = TempDir::new("ruth");
    let dir = tmp.0.join("ATAFF");
    std::fs::create_dir_all(dir.join("roms")).unwrap();
    let file = dir.join("ledger.toml");
    std::fs::copy(ledger("ATAFF"), &file).unwrap();
    std::fs::copy(common::corpus().join("ATAFF/code.sig"), dir.join("code.sig")).unwrap();
    std::fs::write(dir.join("roms/RUTH.bin"), &rom).unwrap();
    // The copy without its entry for the adaptive fuel column curve (1:0x2182), written by the
    // draft; the curve's own entry is kept to compare.
    let mut d = Draft::open_file(&file).unwrap();
    let own = d.entry("function.f_2182").unwrap();
    d.drop_entry("function.f_2182").unwrap();
    d.write(None).unwrap();
    // RUTH on its engine at part load, matched against the copy.
    let reg = eec_emu::ledger::Registry::load_dir(&tmp.0).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    let mut s = Session::with_registry(reg);
    s.execute(Command::Load { path: dir.join("roms/RUTH.bin").display().to_string(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(eec_emu::session::PlantKind::Engine)).unwrap();
    s.execute(Command::Engine(eec_emu::session::EngineSettings { mode: Some(eec_emu::engine::EngineMode::Crank), temperature: Some(85.0), ..Default::default() })).unwrap();
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(6.0))).unwrap();
    s.execute(Command::Engine(eec_emu::session::EngineSettings { hold: Some(true), rpm: Some(2500.0), throttle: Some(25.0), ..Default::default() })).unwrap();
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(3.0))).unwrap();
    s.execute(Command::DraftOpen { path: None }).unwrap();
    // A wrong bank is refused, and a curve the ledger defines.
    let e = s.execute(Command::DefineLookup { addr: Addr::parse("8:0x2182").unwrap(), kind: None, id: None }).unwrap_err();
    assert!(e.contains("in bank 1, not bank 8"), "{e}");
    let e = s.execute(Command::DefineLookup { addr: Addr::parse("1:0x20C6").unwrap(), kind: None, id: None }).unwrap_err();
    assert!(e.contains("1:0x20C6 is already defined in the ledger as function.thermistor"), "{e}");
    // Defined from the run: the banked address, the image's pairs, the banked call site.
    let st = s.execute(Command::DefineLookup { addr: Addr::parse("1:0x2182").unwrap(), kind: None, id: None }).unwrap();
    assert_eq!(st.get("entry").and_then(Value::as_str), Some("function.f_2182"));
    let new = s.draft().unwrap().entry("function.f_2182").unwrap();
    let get = |keys: &[(String, T)], k: &str| keys.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(get(&new, "addr"), Some(T::Str("1:0x2182".into())));
    assert_eq!(get(&new, "reference"), get(&own, "reference"), "the run's pairs are the ledger's");
    let src = get(&new, "src").and_then(|v| v.as_str().map(str::to_string)).unwrap();
    eprintln!("{src}");
    assert!(src.contains("called from 0:0x9A4E"), "{src}");
    // The author's keys from the original entry fill in the rest; the draft then loads and is
    // written, and the curve reads back in bank 1.
    let rest: Vec<(String, Option<T>)> = own.iter().filter(|(k, _)| get(&new, k).is_none()).map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
    s.execute(Command::Define { entry: "function.f_2182".into(), fields: rest.iter().map(|(k, v)| (k.clone(), eec_emu::draft::value_of(v.as_ref().unwrap()))).collect(), replace: false }).unwrap();
    let st = s.execute(Command::Draft { entry: None }).unwrap();
    assert_eq!(st.get("valid"), Some(&Value::Bool(true)), "{st:?}");
    s.execute(Command::DraftWrite { path: None }).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let l = eec_emu::ledger::StrategyLedger::parse(&text, &file.display().to_string(), &std::fs::read(dir.join("code.sig")).unwrap()).unwrap();
    let f = l.functions.iter().find(|f| f.id == "f_2182").unwrap();
    assert_eq!((f.def.bank, f.def.addr), (Some(1), 0x2182));
    // reverify of the written copy: its references hold in their banks.
    let no_logs = |_: &mut Session, _: &str, _: &Path| -> Result<(String, Value), String> { unreachable!("logs off") };
    let r = s.reverify(Some(&file.display().to_string()), false, &["function.f_2182".to_string()], &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(true)), "{r:?}");
}
