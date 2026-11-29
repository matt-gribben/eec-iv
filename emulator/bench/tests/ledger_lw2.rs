//! LW2 proofs through the protocol (`docs/plans/analysis-workbench.md` Part 4 §4.3): `reverify`
//! passes on the GUFB, T4J1, VET1 and RUTH ledgers; a probe attached as evidence is replayed and
//! checked, and a changed expectation fails; a draft is written to a file and reads back; a
//! lookup the ledger defines cannot be defined twice. (The byte-identical rewrite is
//! `tests/ledger_draft.rs` in the core.) Every draft that is written works on a temp copy of the
//! strategy folder. Skips when the corpus is missing.
use eec_bench::handle_line;
use eec_emu::session::Session;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations")
}

fn ask(s: &mut Session, req: Json) -> Json {
    handle_line(s, &req.to_string(), Path::new(".")).unwrap()
}

fn ok(s: &mut Session, req: Json) -> Json {
    let r = ask(s, req.clone());
    assert_eq!(r["ok"], true, "{req} -> {r}");
    r
}

fn ledger(dir: &str) -> String {
    corpus().join(dir).join("ledger.toml").display().to_string()
}

/// A temp folder holding copies of strategy folders (ledger, signature, the images named), removed
/// on drop.
struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        let p = std::env::temp_dir().join(format!("eec-lw2-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Temp(p)
    }

    /// Copies `dir`'s ledger.toml, code.sig and the images `roms` names; the copy's folder.
    fn strategy(&self, dir: &str, roms: &[&str]) -> PathBuf {
        let to = self.0.join(dir);
        std::fs::create_dir_all(to.join("roms")).unwrap();
        for f in ["ledger.toml", "code.sig"] {
            std::fs::copy(corpus().join(dir).join(f), to.join(f)).unwrap();
        }
        for r in roms {
            std::fs::copy(corpus().join(dir).join("roms").join(r), to.join("roms").join(r)).unwrap();
        }
        to
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reverify_passes_on_gufb_t4j1_vet1_and_ruth() {
    if !corpus().is_dir() {
        return;
    }
    let mut s = Session::new();
    // T4J1, VET1 and RUTH: no evidence logs, so the image checks.
    for (dir, refs) in [("CZAW0-e708e5b1", 70), ("50a1cbf8", 29), ("ATAFF", 100)] {
        let r = ok(&mut s, json!({"cmd":"reverify","path":ledger(dir)}));
        assert_eq!(r["passed"], true, "{dir}: {}", r["failed"]);
        let n = r["all"].as_array().unwrap().iter().filter(|c| c["check"] == "reference").count();
        eprintln!("{dir}: {} checks, {n} reference checks", r["checks"]);
        assert!(n >= refs, "{dir}: {n} reference checks");
    }
    // GUFB: every curve, scalar and flag reference, every table, and its 28 probe logs replayed.
    let r = ok(&mut s, json!({"cmd":"reverify","path":ledger("GUFB")}));
    eprintln!("GUFB: {} checks, {} logs replayed", r["checks"], r["logs_replayed"]);
    assert_eq!(r["passed"], true, "{}", r["failed"]);
    assert_eq!(r["logs_replayed"], 28);
    assert!(r["checks"].as_u64().unwrap() > 200);
}

#[test]
fn a_probe_attached_as_evidence_is_replayed_and_checked() {
    if !corpus().is_dir() {
        return;
    }
    let tmp = Temp::new("probe");
    let dir = tmp.strategy("GUFB", &["A9L.bin"]);
    let path = dir.join("roms/A9L.bin");
    let bytes = std::fs::read(&path).unwrap();
    let mut s = Session::new();
    ok(&mut s, json!({"cmd":"ledgers","dir":tmp.0.display().to_string()}));
    ok(&mut s, json!({"cmd":"load","path":path.display().to_string()}));
    // A hot restart, then a dyno cell holding 2500 rpm at 20 % throttle.
    ok(&mut s, json!({"cmd":"plant","plant":"engine"}));
    ok(&mut s, json!({"cmd":"engine","mode":"crank","temperature":85}));
    ok(&mut s, json!({"cmd":"run","seconds":4}));
    ok(&mut s, json!({"cmd":"engine","hold":true,"rpm":2500,"throttle":20}));
    ok(&mut s, json!({"cmd":"run","seconds":3}));
    // A tuner's change, the subject of the probe: +4 on every cell of both part-throttle spark tables.
    let plus = |a: usize| -> Vec<u8> { bytes[a - 0x2000..a - 0x2000 + 80].iter().map(|b| b.saturating_add(4)).collect() };
    let p = ok(&mut s, json!({"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9574","bytes":plus(0x9574)},{"cmd":"poke_cal","addr":"0x95C4","bytes":plus(0x95C4)}],"watch":["ram.saftot"],"seconds":1}));
    assert_eq!(p["watch"][0]["delta"], 1.0);
    // The loaded image's ledger: the temp copy.
    let o = ok(&mut s, json!({"cmd":"draft_open"}));
    assert_eq!(o["file"], dir.join("ledger.toml").display().to_string());
    let d = ok(&mut s, json!({"cmd":"attach_evidence","entry":"table.spark_base","kind":"probe","field":"scale","measured":true}));
    assert_eq!(d["logs"].as_array().unwrap().len(), 1, "{d}");
    let log = d["logs"][0].as_str().unwrap().to_string();
    assert!(log.starts_with("evidence/table-spark_base-"), "{log}");
    assert_eq!(d["changes"], json!([{"entry":"table.spark_base","change":"changed"}]));
    // Only the entry's evidence and field label lines change.
    let diff = ok(&mut s, json!({"cmd":"draft_diff"}))["diff"].as_str().unwrap().to_string();
    let changed: Vec<&str> = diff.lines().skip(2).filter(|l| l.starts_with('+') || l.starts_with('-')).collect();
    assert!(changed.iter().all(|l| l.contains("evidence") || l.contains("field_labels") || l.contains("{ kind = ") || l.trim() == "+]" || l.trim() == "-]"), "{diff}");
    assert!(diff.contains("expect = \"probe: ram.saftot"), "{diff}");
    // reverify replays the draft's log (not written yet) on a fresh A9L and gets the same result.
    let r = ok(&mut s, json!({"cmd":"reverify","entries":["table.spark_base"]}));
    assert_eq!(r["passed"], true, "{}", r["failed"]);
    assert!(r["all"].as_array().unwrap().iter().any(|c| c["check"] == "expect" && c["ok"] == true), "{r}");
    let st = ok(&mut s, json!({"cmd":"draft"}));
    assert_eq!(st["valid"], true, "{st}");
    // A wrong expectation fails.
    let entry = ok(&mut s, json!({"cmd":"draft","entry":"table.spark_base"}))["entry"].clone();
    assert_eq!(entry["field_labels"]["scale"], "FACT", "{entry}");
    let mut ev = entry["evidence"].clone();
    let last = ev.as_array_mut().unwrap().last_mut().unwrap();
    last["expect"] = json!("probe: ram.saftot 1 -> 2 (1)");
    ok(&mut s, json!({"cmd":"define","entry":"table.spark_base","fields":{"evidence":ev.clone()}}));
    let r = ok(&mut s, json!({"cmd":"reverify","entries":["table.spark_base"]}));
    assert_eq!(r["passed"], false);
    assert!(r["failed"][0]["detail"].as_str().unwrap().contains("the ledger expects probe: ram.saftot 1 -> 2"), "{}", r["failed"]);
    // Put back and written: the ledger and its log land in the temp copy, and reverify of the
    // file replays the log from disk.
    let mut ev = ev;
    let last = ev.as_array_mut().unwrap().last_mut().unwrap();
    let res = last["result"].clone();
    last["expect"] = res;
    ok(&mut s, json!({"cmd":"define","entry":"table.spark_base","fields":{"evidence":ev}}));
    let w = ok(&mut s, json!({"cmd":"draft_write"}));
    assert_eq!(w["written"].as_array().unwrap().len(), 2, "{w}");
    assert!(dir.join(&log).is_file());
    let r = ok(&mut s, json!({"cmd":"reverify","path":dir.join("ledger.toml").display().to_string(),"entries":["table.spark_base"]}));
    assert_eq!(r["passed"], true, "{}", r["failed"]);
    assert_eq!(r["logs_replayed"], 1);
}

#[test]
fn a_draft_is_written_and_reads_back() {
    if !corpus().is_dir() {
        return;
    }
    let tmp = Temp::new("write");
    let dir = tmp.strategy("CZAW0-e708e5b1", &[]);
    let src = dir.join("ledger.toml").display().to_string();
    let original = std::fs::read_to_string(&src).unwrap();
    let mut s = Session::new();
    ok(&mut s, json!({"cmd":"draft_open","path":src}));
    // Incomplete: refused when written, with the missing keys named.
    let st = ok(&mut s, json!({"cmd":"define","entry":"scalar.test_byte","fields":{"addr":"0xE000","label":"INFERENCE","src":"test"}}));
    assert_eq!(st["valid"], false);
    assert!(st["problems"].as_array().unwrap().iter().all(|p| p["reason"].as_str().unwrap().starts_with("missing")), "{st}");
    let e = ask(&mut s, json!({"cmd":"draft_write"}));
    assert_eq!(e["ok"], false);
    assert!(e["error"].as_str().unwrap().contains("scalar.test_byte.name: missing"), "{e}");
    assert_eq!(std::fs::read_to_string(&src).unwrap(), original, "nothing written");
    // Complete it, and the value types are checked as it goes: a string scale is refused.
    let bad = ask(&mut s, json!({"cmd":"define","entry":"scalar.test_byte","fields":{"scale":"one"}}));
    assert_eq!(bad["ok"], false, "{bad}");
    ok(&mut s, json!({"cmd":"define","entry":"scalar.test_byte","fields":{"name":"Test byte","width":"byte","signed":false,"scale":1,"unit":""}}));
    let w = ok(&mut s, json!({"cmd":"draft_write"}));
    assert_eq!(w["draft"]["changes"], json!([]), "the draft starts afresh from what it wrote");
    let written = std::fs::read_to_string(&src).unwrap();
    // The file plus the entry's lines, nothing else changed.
    assert_eq!(written.lines().count(), original.lines().count() + 10, "{written}");
    assert!(written.contains("[scalar.test_byte]\nname   = \"Test byte\"\naddr   = \"0xE000\"\nwidth  = \"byte\"\nsigned = false\nscale  = 1\nunit   = \"\"\nlabel  = \"INFERENCE\"\nsrc    = \"test\"\n"), "{written}");
    eec_emu::ledger::StrategyLedger::parse(&written, &src, &std::fs::read(dir.join("code.sig")).unwrap()).unwrap();
}

#[test]
fn a_defined_lookup_is_not_defined_twice() {
    let from = corpus().join("CZAW0-e708e5b1/roms/T4J1.BIN");
    if !from.is_file() {
        return;
    }
    // The image alone in a temp folder and no ledgers: it has no ledger, so the run's lookups
    // are the draft's to define.
    let tmp = Temp::new("lookup");
    let path = tmp.0.join("T4J1.BIN");
    std::fs::copy(&from, &path).unwrap();
    let mut s = Session::new();
    ok(&mut s, json!({"cmd":"load","path":path.display().to_string()}));
    ok(&mut s, json!({"cmd":"run","seconds":2}));
    let lookups = ok(&mut s, json!({"cmd":"lookups"}));
    let first = lookups["tables"][0]["addr"].as_str().unwrap().to_string();
    ok(&mut s, json!({"cmd":"draft_open","path":ledger("CZAW0-e708e5b1")}));
    let e = ask(&mut s, json!({"cmd":"define_lookup","addr":first,"kind":"table"}));
    assert_eq!(e["ok"], false);
    assert!(e["error"].as_str().unwrap().contains("already defined in the draft as table."), "{e}");
    // Dropped from the draft, it is defined again from the run: address, axes to fill, evidence.
    let name = e["error"].as_str().unwrap().rsplit(' ').next().unwrap().to_string();
    let dropped = ask(&mut s, json!({"cmd":"drop_entry","entry":name}));
    assert_eq!(dropped["ok"], true, "{dropped}");
    let d = ok(&mut s, json!({"cmd":"define_lookup","addr":first,"kind":"table"}));
    let id = format!("table.t_{}", first.trim_start_matches("0x").to_lowercase());
    assert_eq!(d["entry"], id.as_str());
    assert_eq!(d["valid"], false);
    let missing: Vec<&str> = d["problems"].as_array().unwrap().iter().map(|p| p["field"].as_str().unwrap()).collect();
    assert!(missing.contains(&format!("{id}.name").as_str()) && missing.iter().any(|m| m.ends_with("_rows.values")), "{missing:?}");
    let diff = ok(&mut s, json!({"cmd":"draft_diff"}))["diff"].as_str().unwrap().to_string();
    assert!(diff.contains("kind = \"lookup\"") && diff.contains("field_labels = { addr = \"FACT\" }"), "{diff}");
    // Discarded: nothing is written.
    ok(&mut s, json!({"cmd":"draft_discard"}));
}
