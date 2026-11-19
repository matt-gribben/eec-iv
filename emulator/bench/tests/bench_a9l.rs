//! `eec-bench` end to end on A9L: a JSON-lines script through the binary, and the same script
//! through the library entry point. Skips if the A9L image is not in the research corpus.

use eec_bench::serve;
use eec_emu::session::Session;
use serde_json::Value as Json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn a9l() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin");
    p.exists().then_some(p)
}

/// Start the engine on the dyno at 1800 RPM, then read the module's own RPM, run a table read and
/// a calibration edit, and finish with a deliberate error.
const SCRIPT: &str = r#"# engine on the dyno
{"cmd":"plant","plant":"engine"}
{"cmd":"engine","hold":true,"temperature":85,"rpm":1800}
{"cmd":"run","seconds":2}
{"cmd":"engine","mode":"crank"}
{"cmd":"run","seconds":4}
{"cmd":"a9l_readings","id":"rpm-check"}
{"cmd":"table_cells","addr":"0x9574","rows":8,"cols":10}
{"cmd":"snapshot","name":"warm"}
{"cmd":"poke_cal","addr":"0x9574","bytes":"40 40"}
{"cmd":"edits"}
{"cmd":"lookups"}
{"cmd":"read","addr":"0x1000","len":2}
{"cmd":"poke_cal","addr":"0x1000","bytes":[1]}
"#;

fn parse_lines(text: &str) -> Vec<Json> {
    text.lines().map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("bad JSON line {l}: {e}"))).collect()
}

fn check(lines: &[Json]) {
    // [0] is the load (binary only); find the readings by id.
    let rpm = lines.iter().find(|l| l["id"] == "rpm-check").expect("readings line");
    assert_eq!(rpm["ok"], true, "{rpm}");
    let r = rpm["rpm"].as_f64().unwrap();
    assert!((r - 1800.0).abs() < 20.0, "module RPM {r}");
    assert_eq!(rpm["synced"], true);
    let cells = lines.iter().find(|l| l["cmd"] == "table_cells").unwrap();
    assert_eq!(cells["cells"].as_array().unwrap().len(), 8);
    let edits = lines.iter().find(|l| l["cmd"] == "edits").unwrap();
    assert_eq!(edits["count"], 1);
    assert_eq!(edits["edits"][0]["addr"], "0x9574");
    let lookups = lines.iter().find(|l| l["cmd"] == "lookups").unwrap();
    assert!(lookups["tables"].as_array().unwrap().iter().any(|t| t["addr"] == "0x9BA0" && t["cols"] == 10), "{lookups}");
    let last = lines.last().unwrap();
    assert_eq!(last["ok"], false);
    assert!(last["error"].as_str().unwrap().contains("loaded image"), "{last}");
}

#[test]
fn script_through_the_binary() {
    let Some(rom) = a9l() else { return };
    let dir = std::env::temp_dir().join(format!("eec-bench-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("dyno.jsonl");
    std::fs::write(&script, SCRIPT).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_eec-bench")).arg(&rom).arg("--script").arg(&script).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(3), "one request fails on purpose\n{text}");
    let lines = parse_lines(&text);
    assert_eq!(lines.len(), 1 + SCRIPT.lines().filter(|l| l.starts_with('{')).count());
    assert_eq!(lines[0]["cmd"], "load");
    assert_eq!(lines[0]["a9l_features"], true);
    assert_eq!(lines[0]["hooks"]["table"].as_str().map(|s| s.starts_with("0x")), Some(true));
    check(&lines);
}

#[test]
fn stdin_protocol_through_the_binary() {
    let Some(rom) = a9l() else { return };
    let mut child = Command::new(env!("CARGO_BIN_EXE_eec-bench")).arg(&rom).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"{\"cmd\":\"run\",\"seconds\":0.5}\n{\"cmd\":\"info\"}\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let lines = parse_lines(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1]["ok"], true);
    assert_eq!(lines[1]["watchdog_resets"], 0);
    assert!(lines[2]["time_s"].as_f64().unwrap() >= 0.5);
}

#[test]
fn script_through_the_library() {
    let Some(rom) = a9l() else { return };
    let mut s = Session::new();
    let full = format!("{{\"cmd\":\"load\",\"path\":{}}}\n{SCRIPT}", serde_json::to_string(rom.to_str().unwrap()).unwrap());
    let mut out = Vec::new();
    let served = serve(&mut s, full.as_bytes(), &mut out, Path::new(".")).unwrap();
    assert_eq!(served.errors, 1);
    check(&parse_lines(&String::from_utf8(out).unwrap()));
}
