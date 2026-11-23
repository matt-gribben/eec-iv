//! LW2 proofs (`docs/plans/analysis-workbench.md` Part 4 §4.3): the ledger draft.
//!
//! - Every entry of the GUFB, T4J1 and VET1 ledgers dropped and defined again through the draft,
//!   key by key from its values, gives the file byte for byte, and the draft loads at each step.
//! - A new entry goes in with only its own lines changed, and its diff names only them.
//! - Label rules: FACT needs evidence of a FACT kind; research evidence does not make FACT.
use eec_emu::draft::{entry_path, Draft};
use eec_emu::ledger_edit::split_path;
use eec_emu::toml::Value as T;

const LEDGERS: [&str; 3] = ["research/09-calibrations/GUFB/ledger.toml", "research/09-calibrations/CZAW0-e708e5b1/ledger.toml", "research/09-calibrations/50a1cbf8/ledger.toml"];

fn open(source: &str) -> (Draft, String) {
    let file = eec_emu::draft::resolve(source);
    let text = std::fs::read_to_string(&file).unwrap();
    let sig = eec_emu::draft::signature_beside(&text, &file);
    let builtin = eec_emu::ledger::BUILTIN.iter().any(|b| b.path == source);
    (Draft::open(&text, source, file, sig, builtin).unwrap(), text)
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

#[test]
fn every_entry_redefined_through_the_draft_gives_the_file_byte_for_byte() {
    for source in LEDGERS {
        let (mut d, text) = open(source);
        assert!(d.problems().is_empty(), "{source}: {:?}", d.problems());
        let all = entries(&text);
        assert!(all.len() > 100, "{source}: {}", all.len());
        // Drop every entry, then define each again from its values (in file order).
        let saved: Vec<(String, Vec<(String, T)>)> = all.iter().map(|e| (e.clone(), d.entry(e).unwrap())).collect();
        let mut refused = Vec::new();
        for e in all.iter().rev() {
            // Entries something else needs (an axis a table uses, RAM a profile reads, the curve
            // a capability needs) cannot be dropped: the ledger would not load. Those are rewritten in place from
            // a fresh key list instead.
            if let Err(err) = d.drop_entry(e) {
                assert!(err.starts_with("refused, the ledger would not load"), "{source}: {e}: {err}");
                // Changed instead (a note added), so the rewrite below has something to undo.
                d.define(e, vec![("note".into(), Some(T::Str("draft test".into())))], false).unwrap();
                refused.push(e.clone());
            }
        }
        eprintln!("{source}: {} entries dropped and defined again, {} rewritten in place (needed elsewhere)", all.len() - refused.len(), refused.len());
        assert_eq!(d.changes().len(), all.len());
        for (e, keys) in &saved {
            d.define(e, keys.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect(), true).unwrap_or_else(|err| panic!("{source}: {e}: {err}"));
        }
        assert_eq!(d.text(), text, "{source}");
        assert!(d.changes().is_empty(), "{source}");
        assert!(d.diff().is_empty());
        assert!(d.problems().is_empty());
        eprintln!("{source}: {} entries redefined", saved.len());
    }
}

#[test]
fn a_new_entry_changes_only_its_own_lines() {
    let (mut d, text) = open(LEDGERS[1]);
    let s = |x: &str| Some(T::Str(x.into()));
    d.define("function.f_e000", vec![("addr".into(), s("0xE000")), ("width".into(), s("byte")), ("label".into(), s("UNKNOWN"))], false).unwrap();
    let st = d.problems();
    assert!(!st.is_empty() && st.iter().all(|(_, r)| r.starts_with("missing")), "{st:?}");
    let diff = d.diff();
    let minus = diff.lines().skip(2).filter(|l| l.starts_with('-')).count();
    let plus: Vec<&str> = diff.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).collect();
    assert_eq!(minus, 0, "{diff}");
    assert_eq!(plus.first(), Some(&"+[function.f_e000]"), "{diff}");
    // Placed after the last function, before [profile].
    let t = d.text();
    let at = t.find("[function.f_e000]").unwrap();
    assert!(t[at..].find("[profile]").is_some() && !t[at + 1..].contains("[function."), "after every other function");
    // Dropping it gives the file back.
    d.drop_entry("function.f_e000").unwrap();
    assert_eq!(d.text(), text);
}

#[test]
fn label_rules_hold() {
    let (mut d, _) = open(LEDGERS[1]);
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
    // A bad entry path.
    assert!(d.define("table.Bad", vec![], false).is_err());
    let _ = split_path("x");
}

#[test]
fn reverify_catches_a_reference_the_rom_does_not_hold() {
    use eec_emu::session::{Command, Session, Value};
    if !eec_emu::draft::resolve("research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin").is_file() {
        return;
    }
    let mut s = Session::new();
    s.execute(Command::DraftOpen { path: Some(eec_emu::draft::resolve(LEDGERS[0]).display().to_string()) }).unwrap();
    let no_logs = |_: &mut Session, _: &str, _: &std::path::Path| -> Result<(String, Value), String> { unreachable!("logs off") };
    let only = vec!["function.thermistor".to_string()];
    let r = s.reverify(None, false, &only, &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(true)), "{r:?}");
    // The first pair's Y changed by one: the draft still loads, the ROM disagrees.
    let Value::Map(st) = s.execute(Command::Draft { entry: Some("function.thermistor".into()) }).unwrap() else { panic!() };
    let entry = st.iter().find(|(k, _)| k == "entry").unwrap().1.clone();
    let Some(Value::List(mut pairs)) = entry.get("reference").cloned() else { panic!("{entry:?}") };
    let Value::List(p0) = &mut pairs[0] else { panic!() };
    let Value::Int(y) = p0[1] else { panic!() };
    p0[1] = Value::Int(y + 1);
    s.execute(Command::Define { entry: "function.thermistor".into(), fields: vec![("reference".into(), Value::List(pairs))], replace: false }).unwrap();
    let r = s.reverify(None, false, &only, &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(false)));
    let Some(Value::List(failed)) = r.get("failed") else { panic!() };
    assert!(failed[0].get("detail").and_then(Value::as_str).unwrap().starts_with("pair 0:"), "{failed:?}");
}
