//! `eec-bench` end to end on A9L: a JSON-lines script through the binary, and the same script
//! through the library entry point. Skips if the A9L image is not in the research corpus.

use eec_bench::{command_json, handle_line, parse_command, replay, serve, COMMANDS};
use eec_emu::session::{image_hash, Session};
use serde_json::{json, Value as Json};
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

/// A scratch directory for one test, removed when it ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let p = std::env::temp_dir().join(format!("eec-bench-{tag}-{}", std::process::id()));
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

fn bench() -> Command {
    Command::new(env!("CARGO_BIN_EXE_eec-bench"))
}

/// The same script through the binary twice gives the same bytes on stdout.
#[test]
fn the_cli_output_is_byte_for_byte_repeatable() {
    let Some(rom) = a9l() else { return };
    let dir = TempDir::new("repeat");
    let script = dir.0.join("dyno.jsonl");
    std::fs::write(&script, format!("{SCRIPT}{{\"cmd\":\"outputs\",\"last\":20}}\n{{\"cmd\":\"log\"}}\n")).unwrap();
    let run = || bench().arg(&rom).arg("--script").arg(&script).output().unwrap();
    let (a, b) = (run(), run());
    assert_eq!(a.status.code(), Some(3));
    assert!(a.stdout.len() > 10_000, "a real run");
    assert!(a.stdout == b.stdout, "two runs of the same script differ");
}

/// A relative load path in a script resolves against the script's directory, wherever the
/// process runs from.
#[test]
fn relative_load_paths_resolve_against_the_script() {
    let Some(rom) = a9l() else { return };
    let dir = TempDir::new("relative");
    let sub = dir.0.join("experiments");
    std::fs::create_dir_all(sub.join("roms")).unwrap();
    std::fs::copy(&rom, sub.join("roms/A9L copy.bin")).unwrap();
    std::fs::write(sub.join("s.jsonl"), "{\"cmd\":\"load\",\"path\":\"roms/A9L copy.bin\"}\n{\"cmd\":\"run\",\"seconds\":0.1}\n").unwrap();
    // Run from the parent directory, so the path would not resolve against the working one.
    let out = bench().current_dir(&dir.0).arg("--script").arg("experiments/s.jsonl").output().unwrap();
    let lines = parse_lines(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(out.status.code(), Some(0), "{lines:?}");
    assert_eq!(lines[0]["name"], "A9L copy.bin");
    assert_eq!(lines[0]["a9l_features"], true);
    // Without --script the working directory is the base: the same request fails there.
    let mut child = bench().current_dir(&dir.0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"{\"cmd\":\"load\",\"path\":\"roms/A9L copy.bin\"}\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(3));
}

/// Every command maps JSON -> Command -> JSON -> Command and comes back equal, with every
/// field the command table lists. `variant` has no catch-all arm, so a new command does not
/// compile until it is given a sample here.
#[test]
fn every_command_round_trips_through_json() {
    use eec_emu::session::Command as C;
    fn variant(c: &C) -> &'static str {
        match c {
            C::Load { .. } => "load",
            C::Info => "info",
            C::Reset => "reset",
            C::KeyCycle => "key_cycle",
            C::Key { .. } => "key",
            C::Phase { .. } => "phase",
            C::Run(eec_emu::session::RunLength::Seconds(_)) => "run seconds",
            C::Run(eec_emu::session::RunLength::Instructions(_)) => "run instructions",
            C::SetAd { .. } => "set_ad",
            C::SetHsi { .. } => "set_hsi",
            C::SetPipRpm { .. } => "set_pip_rpm",
            C::SetHsiWave { .. } => "set_hsi_wave",
            C::Inputs => "inputs",
            C::Outputs { .. } => "outputs",
            C::Plant(_) => "plant",
            C::Engine(_) => "engine",
            C::Read { .. } => "read",
            C::ReadWord { .. } => "read_word",
            C::WriteRam { .. } => "write_ram",
            C::PokeCal { .. } => "poke_cal",
            C::Edits => "edits",
            C::UndoEdits { .. } => "undo_edits",
            C::Snapshot { .. } => "snapshot",
            C::Restore { .. } => "restore",
            C::DropSnapshot { .. } => "drop_snapshot",
            C::Snapshots => "snapshots",
            C::Diff { .. } => "diff",
            C::Lookups => "lookups",
            C::LookupDetails { kind: None, .. } => "lookup_details",
            C::LookupDetails { kind: Some(_), .. } => "lookup_details kind",
            C::Undefined { .. } => "undefined",
            C::Definition => "definition",
            C::TableCells { .. } => "table_cells",
            C::FunctionPoints { .. } => "function_points",
            C::Disassemble { .. } => "disassemble",
            C::Program => "program",
            C::Functions => "functions",
            C::Function { .. } => "function",
            C::Xrefs { .. } => "xrefs",
            C::RamVars => "ram_vars",
            C::CalReads => "cal_reads",
            C::Coverage { .. } => "coverage",
            C::Break { .. } => "break",
            C::Unbreak { addr: None } => "unbreak all",
            C::Unbreak { addr: Some(_) } => "unbreak",
            C::Watch { .. } => "watch",
            C::Unwatch { addr: None } => "unwatch all",
            C::Unwatch { addr: Some(_) } => "unwatch",
            C::BreakOn { .. } => "break_on",
            C::Breakpoints => "breakpoints",
            C::Step { .. } => "step",
            C::StepOver { .. } => "step_over",
            C::StepOut { .. } => "step_out",
            C::RunTo { .. } => "run_to",
            C::Stack => "stack",
            C::Eval { .. } => "eval",
            C::LastWriter { .. } => "last_writer",
            C::DebugLog { .. } => "debug_log",
            C::TrackWrites { .. } => "track_writes",
            C::Regions { .. } => "regions",
            C::Inspect { .. } => "inspect",
            C::Bookmark { .. } => "bookmark",
            C::Unbookmark { .. } => "unbookmark",
            C::Bookmarks => "bookmarks",
            C::Notes { .. } => "notes",
            C::CompareLoad { .. } => "compare_load",
            C::CompareBytes { .. } => "compare_bytes",
            C::CompareRegions { .. } => "compare_regions",
            C::CompareFunctions { .. } => "compare_functions",
            C::CompareFunction { .. } => "compare_function",
            C::CompareCal { .. } => "compare_cal",
            C::CompareEntry { .. } => "compare_entry",
            C::CompareCopy { .. } => "compare_copy",
            C::Census { .. } => "census",
            C::Probe { .. } => "probe",
            C::Sweep { .. } => "sweep",
            C::Axis { .. } => "axis",
            C::A9lReadings => "a9l_readings",
            C::Codes => "codes",
            C::Routine { source: eec_emu::session::RoutineSource::Text(_), .. } => "routine text",
            C::Routine { source: eec_emu::session::RoutineSource::Builtin(_), .. } => "routine builtin",
            C::Log => "log",
            C::DclAttach => "dcl_attach",
            C::DclDetach => "dcl_detach",
            C::DclHandshake => "dcl_handshake",
            C::DclSend(eec_emu::session::DclMessage::Uart { .. }) => "dcl_send bytes",
            C::DclSend(eec_emu::session::DclMessage::Block { .. }) => "dcl_send words",
            C::DclCommand { .. } => "dcl_command",
            C::DclBaud { .. } => "dcl_baud",
            C::DclPids { .. } => "dcl_pids",
            C::DclFaults => "dcl_faults",
            C::DclKoeo { .. } => "dcl_koeo",
            C::DclFrames { .. } => "dcl_frames",
            C::TrackReads { .. } => "track_reads",
            C::ReadHeat { .. } => "read_heat",
            C::DataInfo { .. } => "data_info",
            C::Find { pattern: eec_emu::datainfo::Pattern::Bytes(_), .. } => "find bytes",
            C::Find { pattern: eec_emu::datainfo::Pattern::Text(_), .. } => "find text",
            C::Find { pattern: eec_emu::datainfo::Pattern::Code(_), .. } => "find code",
            C::Find { pattern: eec_emu::datainfo::Pattern::Value { .. }, .. } => "find value",
            C::Checksum { .. } => "checksum",
            C::DraftOpen { .. } => "draft_open",
            C::Draft { .. } => "draft",
            C::Define { .. } => "define",
            C::DefineLookup { .. } => "define_lookup",
            C::SetLabel { .. } => "set_label",
            C::AttachEvidence { .. } => "attach_evidence",
            C::DropEntry { .. } => "drop_entry",
            C::DraftDiff => "draft_diff",
            C::DraftWrite { .. } => "draft_write",
            C::DraftDiscard => "draft_discard",
            C::DraftText { .. } => "draft_text",
            C::DraftPreview { .. } => "draft_preview",
            C::ViewAs { .. } => "view_as",
            C::Slice { .. } => "slice",
            C::FindValue { .. } => "find_value",
        }
    }
    let Some(rom) = a9l() else { return };
    let bytes = std::fs::read(&rom).unwrap();
    let path = rom.to_str().unwrap();
    let requests = vec![
        json!({"cmd":"load","path":path,"image_hash":image_hash(&bytes)}),
        json!({"cmd":"info"}),
        json!({"cmd":"reset"}),
        json!({"cmd":"key_cycle"}),
        json!({"cmd":"key","position":"off"}),
        json!({"cmd":"key","position":"run"}),
        json!({"cmd":"key","position":"start","hold_s":1.5}),
        json!({"cmd":"key","position":"start","hold":true}),
        json!({"cmd":"key","position":"iii","release":"running","max_s":8}),
        json!({"cmd":"key","position":"start","until":"running","max_s":10}),
        json!({"cmd":"key","position":"start","until":"running"}),
        json!({"cmd":"phase"}),
        json!({"cmd":"phase","history":true}),
        json!({"cmd":"run","seconds":0.1}),
        json!({"cmd":"run","seconds":1.0e-7}),
        json!({"cmd":"run","instructions":12345}),
        json!({"cmd":"set_ad","channel":"0xC","counts":1023}),
        json!({"cmd":"set_hsi","pins":"0xF7"}),
        json!({"cmd":"set_pip_rpm","rpm":812.5}),
        json!({"cmd":"set_pip_rpm","rpm":812.5,"pips_per_rev":3}),
        json!({"cmd":"set_hsi_wave","pin":5,"hz":0.3}),
        json!({"cmd":"inputs"}),
        json!({"cmd":"outputs"}),
        json!({"cmd":"outputs","last":7}),
        json!({"cmd":"plant","plant":"engine"}),
        json!({"cmd":"plant","plant":"bench"}),
        json!({"cmd":"plant","plant":"none"}),
        json!({"cmd":"engine"}),
        json!({"cmd":"engine","mode":"crank","hold":true,"rpm":1500.25,"throttle":12.5,"brake":3,"gear":2,"mph":30.1,"ambient":-7,"temperature":88,"warmup_rate":10}),
        json!({"cmd":"engine","mode":"run"}),
        json!({"cmd":"engine","mode":"off","hold":false}),
        json!({"cmd":"engine","ignition":"edis-6","spark_out_open":true,"coil_open":5}),
        json!({"cmd":"engine","ignition":"auto","spark_out_open":false}),
        json!({"cmd":"engine","temperature":20,"coolant":90,"intake_air":35.5,"signature_pip":false}),
        json!({"cmd":"read","addr":"0x00A0","len":32}),
        json!({"cmd":"read","addr":38260}),
        json!({"cmd":"read_word","addr":"0xAE"}),
        json!({"cmd":"write_ram","addr":"0x300","bytes":"01 02 ff"}),
        json!({"cmd":"poke_cal","addr":"0x9574","bytes":[64,"0x41"]}),
        json!({"cmd":"edits"}),
        json!({"cmd":"undo_edits"}),
        json!({"cmd":"undo_edits","last":2}),
        json!({"cmd":"snapshot","name":"warm one"}),
        json!({"cmd":"restore","name":"warm one"}),
        json!({"cmd":"drop_snapshot","name":"warm one"}),
        json!({"cmd":"snapshots"}),
        json!({"cmd":"diff","a":"x"}),
        json!({"cmd":"diff","a":"x","b":"y"}),
        json!({"cmd":"lookups"}),
        json!({"cmd":"lookup_details","addr":"0x9160"}),
        json!({"cmd":"lookup_details","addr":37192,"kind":"function"}),
        json!({"cmd":"undefined"}),
        json!({"cmd":"undefined","details":true}),
        json!({"cmd":"definition"}),
        json!({"cmd":"table_cells","addr":"0x9574","rows":8,"cols":10}),
        json!({"cmd":"table_cells","addr":"0x9710","rows":8,"cols":7,"signed":true}),
        json!({"cmd":"function_points","addr":"0x9504","word":true,"x_signed":true,"y_signed":false}),
        json!({"cmd":"function_points","addr":"0x9B30"}),
        json!({"cmd":"disassemble","addr":"0x56EC","count":3}),
        json!({"cmd":"disassemble","addr":"0x56EC"}),
        json!({"cmd":"program"}),
        json!({"cmd":"functions"}),
        json!({"cmd":"function","addr":"0x7844"}),
        json!({"cmd":"xrefs","addr":"0x9574","len":80}),
        json!({"cmd":"ram_vars"}),
        json!({"cmd":"cal_reads"}),
        json!({"cmd":"coverage","details":true}),
        json!({"cmd":"break","addr":"0x2AC8","condition":"R54 > 40","log":"saftot {ram.saftot}","temporary":true,"ignore":3}),
        json!({"cmd":"break","addr":"0x2AC8"}),
        json!({"cmd":"unbreak","addr":"0x2AC8"}),
        json!({"cmd":"unbreak"}),
        json!({"cmd":"watch","addr":"0x29A","len":2,"on":"change","condition":"t > 1"}),
        json!({"cmd":"unwatch","addr":"0x29A"}),
        json!({"cmd":"unwatch"}),
        json!({"cmd":"break_on","illegal":false,"watchdog":true,"interrupts":[1,4]}),
        json!({"cmd":"breakpoints"}),
        json!({"cmd":"step","count":5}),
        json!({"cmd":"step_over","max_seconds":2.5}),
        json!({"cmd":"step_out","max_seconds":2.5}),
        json!({"cmd":"run_to","addr":"0x2AC8","max_seconds":1.5}),
        json!({"cmd":"stack"}),
        json!({"cmd":"eval","expr":"word[0x29A] * 0.25"}),
        json!({"cmd":"last_writer","addr":"0x29A","len":2}),
        json!({"cmd":"debug_log","last":10}),
        json!({"cmd":"track_writes","on":true}),
        json!({"cmd":"regions","lo":"0x9500","hi":"0x9600"}),
        json!({"cmd":"inspect","addr":"0x9574"}),
        json!({"cmd":"bookmark","id":"spark","name":"Spark","addr":"0x9574","len":80,"comment":"base","color":"orange","this_calibration":true}),
        json!({"cmd":"unbookmark","id":"spark"}),
        json!({"cmd":"bookmarks"}),
        json!({"cmd":"notes","text":"[notes]\n"}),
        json!({"cmd":"compare_load","path":path,"image_hash":image_hash(&bytes)}),
        json!({"cmd":"compare_bytes","mask_header":false,"mask_fill":false,"masks":[["0x2004","0x200B"]],"limit":10}),
        json!({"cmd":"compare_regions","mask_header":true,"mask_fill":true,"masks":[["0x9000","0x9001"]]}),
        json!({"cmd":"compare_functions","filter":"changed","limit":20}),
        json!({"cmd":"compare_function","a":"0x222E"}),
        json!({"cmd":"compare_cal","filter":"all","limit":5}),
        json!({"cmd":"compare_entry","entry":"table.spark_base"}),
        json!({"cmd":"compare_copy","entries":["table.spark_base"],"changed":false}),
        json!({"cmd":"probe","change":[{"cmd":"poke_cal","addr":"0x9580","bytes":"7F"},{"cmd":"set_ad","channel":7,"counts":300}],"watch":["ram.saftot","R54"],"seconds":0.5}),
        json!({"cmd":"sweep","channel":8,"from":100,"to":900,"steps":4,"watch":["ram.ect"],"seconds":0.5}),
        json!({"cmd":"axis","addr":"0x9574"}),
        json!({"cmd":"draft_open","path":"x/ledger.toml"}),
        json!({"cmd":"draft","entry":"table.t_9574"}),
        json!({"cmd":"define","entry":"table.t_9574","fields":{"addr":"0x9574","scale":0.25,"decimals":1,"signed":false,"field_labels":{"addr":"FACT"},"note":null},"replace":true}),
        json!({"cmd":"define_lookup","addr":"0x9574","kind":"table","id":"t_9574"}),
        json!({"cmd":"set_label","entry":"table.t_9574","field":"addr","label":null}),
        json!({"cmd":"set_label","entry":"table.t_9574","label":"INFERENCE"}),
        json!({"cmd":"attach_evidence","entry":"table.t_9574","kind":"probe","src":"s","label":"FACT","result":"r","field":"scale","measured":true}),
        json!({"cmd":"drop_entry","entry":"table.t_9574"}),
        json!({"cmd":"draft_diff"}),
        json!({"cmd":"draft_write","path":"y/ledger.toml"}),
        json!({"cmd":"draft_discard"}),
        json!({"cmd":"draft_text","text":"schema = \"ledger/1\"\n"}),
        json!({"cmd":"draft_preview","on":true}),
        json!({"cmd":"slice","addr":"0x029A","len":2}),
        json!({"cmd":"find_value","op":"start","width":"word","signed":false}),
        json!({"cmd":"find_value","op":"ratio","value":2.0,"tolerance":0.03}),
        json!({"cmd":"find_value","op":"between","range":[100,200]}),
        json!({"cmd":"find_value","op":"equals","value":4000}),
        json!({"cmd":"find_value","op":"changed"}),
        json!({"cmd":"view_as","lo":"0x9574","hi":"0x95C3","as":"table","cols":10,"signed":false}),
        json!({"cmd":"view_as","lo":"0x8DE2","hi":"0x8E4D","as":"curve","signed":false,"width":"word","y_signed":false}),
        json!({"cmd":"view_as","lo":"0x9574","hi":"0x957B","as":"words","signed":true}),
        json!({"cmd":"census","wiring":{"vpwr":2,"maf":6,"tp":7,"ect":8,"act":9,"ego":11,"pips_per_rev":3,"bp":2,"vss":5},"conditions":["koeo"],"plant":"both","heat":true}),
        json!({"cmd":"track_reads","on":true}),
        json!({"cmd":"read_heat","lo":"0x2000","hi":"0x9FFF","limit":20}),
        json!({"cmd":"data_info","lo":"0x2000","hi":"0x9FFF","window":512}),
        json!({"cmd":"find","bytes":"45 ?? 00 F6","lo":"0x2000","hi":"0x9FFF","limit":5}),
        json!({"cmd":"find","text":"A9L","entry":"table.spark_base"}),
        json!({"cmd":"find","code":"ad3w *,Rf6,4e"}),
        json!({"cmd":"find","value":650,"scale":0.25,"width":"word","signed":false}),
        json!({"cmd":"find","raw":-2,"width":"byte","signed":true}),
        json!({"cmd":"checksum","lo":"0x9574","hi":"0x95C3"}),
        json!({"cmd":"a9l_readings"}),
        json!({"cmd":"codes"}),
        json!({"cmd":"routine","text":"name x\nwait 1 # a\n\"quoted\"\n","max_seconds":2.5}),
        json!({"cmd":"routine","builtin":"koeo"}),
        json!({"cmd":"log"}),
        json!({"cmd":"dcl_attach"}),
        json!({"cmd":"dcl_detach"}),
        json!({"cmd":"dcl_handshake"}),
        json!({"cmd":"dcl_send","bytes":"00 00 00 00 00 01 82 00 00 00 83","listen_s":0.5}),
        json!({"cmd":"dcl_send","bytes":[0, 0, 0, 0, 0, 1, "0x04", 0, 0, 0, 5]}),
        json!({"cmd":"dcl_send","words":[1, 4095, "0x26", null],"rows":[[1, null, 17], []],"blocks":2}),
        json!({"cmd":"dcl_send","words":[null, null, null, null]}),
        json!({"cmd":"dcl_command","code":"0x26","nibble":4,"param":0}),
        json!({"cmd":"dcl_command","code":3,"nibble":1}),
        json!({"cmd":"dcl_baud","baud":2400}),
        json!({"cmd":"dcl_pids","pids":[1, 17, 9]}),
        json!({"cmd":"dcl_pids","pids":[[1, 17], [6, 16]]}),
        json!({"cmd":"dcl_faults"}),
        json!({"cmd":"dcl_koeo","max_blocks":40}),
        json!({"cmd":"dcl_koeo","max_blocks":40,"numberless":"silent"}),
        json!({"cmd":"dcl_koeo","numberless":"hold"}),
        json!({"cmd":"dcl_koeo"}),
        json!({"cmd":"dcl_frames","last":2}),
        json!({"cmd":"dcl_frames"}),
    ];
    let mut seen = std::collections::BTreeSet::new();
    for req in &requests {
        let c1 = parse_command(req, Path::new(".")).unwrap_or_else(|e| panic!("{req}: {e}"));
        seen.insert(variant(&c1));
        let back = command_json(&c1);
        let c2 = parse_command(&back, Path::new(".")).unwrap_or_else(|e| panic!("{back}: {e}"));
        assert_eq!(c1, c2, "{req} -> {back}");
        // Canonical: writing it again gives the same JSON.
        assert_eq!(command_json(&c2), back);
    }
    assert_eq!(seen.len(), 116, "a sample for every command variant: {seen:?}");
    // Every command in the table has a sample, and the samples use every field it lists.
    for spec in COMMANDS.iter().filter(|c| c.name != "help") {
        for f in spec.fields {
            assert!(requests.iter().any(|r| r["cmd"] == spec.name && r.get(f.name).is_some()), "no sample uses {}.{}", spec.name, f.name);
        }
        assert!(requests.iter().any(|r| r["cmd"] == spec.name), "no sample for {}", spec.name);
    }
}

/// The command sequence the proof uses: load A9L, engine plant, a routine and runs, a
/// calibration edit, snapshot and restore, more running. `poke` is the bytes of the edit.
fn proof_script(rom: &Path, poke: &str) -> String {
    let path = serde_json::to_string(rom.to_str().unwrap()).unwrap();
    format!(
        r#"{{"cmd":"load","path":{path}}}
{{"cmd":"set_ad","channel":1,"counts":600}}
{{"cmd":"plant","plant":"engine"}}
{{"cmd":"engine","hold":true,"temperature":88,"rpm":2000,"throttle":15}}
{{"cmd":"run","seconds":1}}
{{"cmd":"engine","mode":"crank"}}
{{"cmd":"routine","text":"wait until running timeout 5\nthrottle 20 over 0.5\nwait 1\nexpect running\n","max_seconds":10}}
{{"cmd":"info"}}
{{"cmd":"snapshot","name":"base"}}
{{"cmd":"poke_cal","addr":"0x95DE","bytes":{poke}}}
{{"cmd":"run","seconds":0.7}}
{{"cmd":"snapshot","name":"edited"}}
{{"cmd":"restore","name":"base"}}
{{"cmd":"run","seconds":0.3}}
{{"cmd":"restore","name":"edited"}}
{{"cmd":"write_ram","addr":"0x0300","bytes":[9,8,7]}}
{{"cmd":"run","instructions":300000}}
{{"cmd":"key","position":"off"}}
{{"cmd":"run","seconds":0.5}}
{{"cmd":"key","position":"on"}}
{{"cmd":"run","seconds":0.3}}
{{"cmd":"key","position":"start","release":"running"}}
{{"cmd":"run","seconds":1}}
{{"cmd":"lookups"}}
"#
    )
}

/// pc, machine states, instructions, stack pointer.
type Registers = (u16, u64, u64, u16);

/// Everything a replay must reproduce: RAM, registers, ROM, outputs, and the session's view.
fn machine_state(s: &mut Session) -> (Vec<u8>, Registers, Vec<u8>, Vec<Json>) {
    let cpu = s.cpu().unwrap();
    let ram: Vec<u8> = (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect();
    let regs = (cpu.pc, cpu.states, cpu.stats.instructions, cpu.sp());
    let image = s.current_image().unwrap();
    let views = ["{\"cmd\":\"outputs\",\"last\":16384}", "{\"cmd\":\"inputs\"}", "{\"cmd\":\"lookups\"}", "{\"cmd\":\"edits\"}", "{\"cmd\":\"snapshots\"}", "{\"cmd\":\"engine\"}", "{\"cmd\":\"info\"}"]
        .iter()
        .map(|l| handle_line(s, l, Path::new(".")).unwrap())
        .collect();
    (ram, regs, image, views)
}

/// The phase 1 proof (docs/plans/definition-workbench.md): a command log, saved as text and
/// replayed into a fresh session, gives identical RAM, registers, ROM and outputs. A log with a
/// different poke gives different RAM.
#[test]
fn a_replayed_log_gives_the_same_machine() {
    let Some(rom) = a9l() else { return };
    let mut original = Session::new();
    let mut out = Vec::new();
    let served = serve(&mut original, proof_script(&rom, "[156]").as_bytes(), &mut out, Path::new(".")).unwrap();
    assert_eq!(served.errors, 0, "{}", String::from_utf8_lossy(&out));
    let log_line = handle_line(&mut original, "{\"cmd\":\"log\"}", Path::new(".")).unwrap().to_string();
    let log: Json = serde_json::from_str(&log_line).unwrap();
    let names: Vec<&str> = log["commands"].as_array().unwrap().iter().map(|c| c["cmd"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["load", "set_ad", "plant", "engine", "run", "engine", "routine", "snapshot", "poke_cal", "run", "snapshot", "restore", "run", "restore", "write_ram", "run", "key", "run", "key", "run", "key", "run"]
    );
    assert_eq!(log["commands"][0]["image_hash"], image_hash(&std::fs::read(&rom).unwrap()));
    let want = machine_state(&mut original);

    // Replay the saved text: the log response line as it is, and the same log as JSON lines.
    let as_lines: String = log["commands"].as_array().unwrap().iter().map(|c| format!("{c}\n")).collect();
    for text in [log_line.clone(), as_lines] {
        let mut fresh = Session::new();
        let mut out = Vec::new();
        let r = replay(&mut fresh, text.as_bytes(), &mut out, Path::new(".")).unwrap();
        assert_eq!((r.responses, r.errors), (22, 0), "{}", String::from_utf8_lossy(&out));
        let got = machine_state(&mut fresh);
        assert!(got.0 == want.0, "RAM differs after replay");
        assert_eq!(got.1, want.1, "registers (pc, states, instructions, sp)");
        assert!(got.2 == want.2, "ROM differs after replay");
        for (g, w) in got.3.iter().zip(&want.3) {
            assert_eq!(g, w, "session view differs after replay");
        }
        // The replay's own log is the same log.
        assert_eq!(handle_line(&mut fresh, "{\"cmd\":\"log\"}", Path::new(".")).unwrap().to_string(), log_line);
    }

    // A log with a different poke (156 -> 170 in the load-management spark table, which is in
    // use at 2000 RPM and 15-20 % throttle) gives a different machine.
    let changed = log_line.replace("\"bytes\":[156]", "\"bytes\":[170]");
    assert_ne!(changed, log_line);
    let mut other = Session::new();
    let r = replay(&mut other, changed.as_bytes(), &mut Vec::new(), Path::new(".")).unwrap();
    assert_eq!(r.errors, 0);
    let got = machine_state(&mut other);
    let differ = got.0.iter().zip(&want.0).filter(|(a, b)| a != b).count();
    assert!(differ > 0, "a different edit must give different RAM");
    assert!(got.2 != want.2);
}

/// The same with the EDIS plant: A9L's EDIS path switched on by a calibration poke (Hphidres
/// 0x9449 = 1), the SAW wire pulled and put back, a coil opened, snapshot and restore. The
/// replayed log gives the same machine, engine and ignition state.
#[test]
fn an_edis_log_replays_to_the_same_machine() {
    let Some(rom) = a9l() else { return };
    let path = serde_json::to_string(rom.to_str().unwrap()).unwrap();
    let script = format!(
        r#"{{"cmd":"load","path":{path}}}
{{"cmd":"poke_cal","addr":"0x9449","bytes":[1]}}
{{"cmd":"plant","plant":"engine"}}
{{"cmd":"engine","hold":true,"temperature":88,"rpm":1500,"throttle":10}}
{{"cmd":"run","seconds":1}}
{{"cmd":"engine","mode":"crank"}}
{{"cmd":"run","seconds":3}}
{{"cmd":"snapshot","name":"edis"}}
{{"cmd":"engine","spark_out_open":true}}
{{"cmd":"run","seconds":0.5}}
{{"cmd":"restore","name":"edis"}}
{{"cmd":"engine","coil_open":2}}
{{"cmd":"run","seconds":0.5}}
{{"cmd":"engine","coil_open":0,"spark_out_open":false}}
{{"cmd":"run","seconds":0.3}}
"#
    );
    let mut original = Session::new();
    let mut out = Vec::new();
    let served = serve(&mut original, script.as_bytes(), &mut out, Path::new(".")).unwrap();
    assert_eq!(served.errors, 0, "{}", String::from_utf8_lossy(&out));
    let status = handle_line(&mut original, "{\"cmd\":\"engine\"}", Path::new(".")).unwrap();
    let ign = &status["ignition"];
    assert_eq!(ign["kind"], "edis-8", "{ign}");
    assert_eq!((ign["from_calibration"].as_bool(), ign["hphidres"].as_i64()), (Some(true), Some(1)));
    assert!(ign["misses"].as_u64().unwrap() > 0, "coil B was open for half a second: {ign}");
    assert!(ign["defaults"].as_array().unwrap().iter().any(|d| d == "los_after"), "LOS entry is a default: {ign}");
    let log_line = handle_line(&mut original, "{\"cmd\":\"log\"}", Path::new(".")).unwrap().to_string();
    let want = machine_state(&mut original);
    let mut fresh = Session::new();
    let r = replay(&mut fresh, log_line.as_bytes(), &mut Vec::new(), Path::new(".")).unwrap();
    assert_eq!((r.responses, r.errors), (15, 0));
    let got = machine_state(&mut fresh);
    assert!(got.0 == want.0, "RAM differs after replay");
    assert_eq!(got.1, want.1, "registers (pc, states, instructions, sp)");
    for (g, w) in got.3.iter().zip(&want.3) {
        assert_eq!(g, w, "session view differs after replay");
    }
}

/// Replay refuses a log whose image is not the file it finds, and stops at the first failure.
#[test]
fn replay_checks_the_image_and_stops_at_a_failure() {
    let Some(rom) = a9l() else { return };
    let path = serde_json::to_string(rom.to_str().unwrap()).unwrap();
    let wrong = format!("{{\"cmd\":\"load\",\"path\":{path},\"image_hash\":\"fnv1a64:0000000000000000\"}}\n{{\"cmd\":\"run\",\"seconds\":0.1}}\n");
    let mut s = Session::new();
    let mut out = Vec::new();
    let r = replay(&mut s, wrong.as_bytes(), &mut out, Path::new(".")).unwrap();
    assert_eq!((r.responses, r.errors), (1, 1), "stopped after the load");
    let line: Json = serde_json::from_slice(out.split(|&b| b == b'\n').next().unwrap()).unwrap();
    assert!(line["error"].as_str().unwrap().contains("not the image the log was recorded with"), "{line}");
    // Through the binary: exit 3, and the right hash replays with exit 0.
    let dir = TempDir::new("replay");
    std::fs::write(dir.0.join("bad.jsonl"), &wrong).unwrap();
    let out = bench().arg("--replay").arg(dir.0.join("bad.jsonl")).output().unwrap();
    assert_eq!(out.status.code(), Some(3));
    let good = wrong.replace("fnv1a64:0000000000000000", &image_hash(&std::fs::read(&rom).unwrap()));
    std::fs::write(dir.0.join("good.jsonl"), &good).unwrap();
    let out = bench().arg("--replay").arg(dir.0.join("good.jsonl")).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
    assert_eq!(parse_lines(&String::from_utf8(out.stdout).unwrap()).len(), 2);
    assert_eq!(bench().arg(&rom).arg("--replay").arg(dir.0.join("good.jsonl")).output().unwrap().status.code(), Some(2));
}

/// A ROM given on the command line is logged with an absolute path, so the log replays from
/// anywhere.
#[test]
fn a_rom_argument_is_logged_with_an_absolute_path() {
    let Some(rom) = a9l() else { return };
    let mut child = bench().arg(&rom).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"{\"cmd\":\"run\",\"seconds\":0.2}\n{\"cmd\":\"log\"}\n").unwrap();
    let out = child.wait_with_output().unwrap();
    let lines = parse_lines(&String::from_utf8(out.stdout).unwrap());
    let log = &lines[2];
    let p = log["commands"][0]["path"].as_str().unwrap();
    assert!(Path::new(p).is_absolute(), "{p}");
    let dir = TempDir::new("abs");
    std::fs::write(dir.0.join("log.jsonl"), format!("{log}\n")).unwrap();
    let out = bench().current_dir(&dir.0).arg("--replay").arg("log.jsonl").output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
}

/// The strategy-ledger requests over JSON: `ledger` returns the verified ledger and its file;
/// `ledgers` loads a directory (here a GUFB copy with short name A9X and no key_cycle), is logged
/// ahead of the load, and a replay of that log in a fresh session loads the same ledgers. help
/// lists both under `ledger_commands`; `--ledgers` on the binary sends `ledgers` first.
#[test]
fn ledger_requests_through_json_and_replay() {
    let Some(rom) = a9l() else { return };
    let mut s = Session::new();
    let base = Path::new(".");
    let help = handle_line(&mut s, r#"{"cmd":"help"}"#, base).unwrap();
    let names: Vec<&str> = help["ledger_commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["ledgers", "ledger", "reverify"]);
    assert_eq!(handle_line(&mut s, r#"{"cmd":"ledger"}"#, base).unwrap()["ok"], false, "no image yet");
    let load = json!({"cmd":"load","path":rom.to_str().unwrap()}).to_string();
    handle_line(&mut s, &load, base).unwrap();
    let l = handle_line(&mut s, r#"{"cmd":"ledger","id":7}"#, base).unwrap();
    assert_eq!((l["ok"].clone(), l["id"].clone(), l["key"].clone(), l["short_name"].clone()), (json!(true), json!(7), json!("v3-2c550ab8f545f046"), json!("A9L")));
    assert_eq!(l["file"]["identity"]["key"], "v3-2c550ab8f545f046");
    assert_eq!(l["file"]["relation"]["lom_blend"]["weight"], "ram.lugtmr");
    assert_eq!(l["member"], "openeec-a9l");
    let refused = handle_line(&mut s, r#"{"cmd":"ledgers"}"#, base).unwrap();
    assert_eq!(refused["error"], "load ledgers before the image");
    assert!(handle_line(&mut s, r#"{"cmd":"ledger","bogus":1}"#, base).unwrap()["error"].as_str().unwrap().contains("unknown field"));

    // A directory of ledgers, logged and replayed.
    let dir = TempDir::new("ledgers");
    let gufb = dir.0.join("GUFB");
    std::fs::create_dir_all(&gufb).unwrap();
    let b = &eec_emu::ledger::BUILTIN[0];
    std::fs::write(gufb.join("code.sig"), b.signature).unwrap();
    let text = b.text.replacen("short_name = \"A9L\"", "short_name = \"A9X\"", 1).replacen("\"labels\", \"key_cycle\", ", "\"labels\", ", 1);
    std::fs::write(gufb.join("ledger.toml"), text).unwrap();
    let mut s = Session::new();
    let r = handle_line(&mut s, r#"{"cmd":"ledgers","dir":"."}"#, &dir.0).unwrap();
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["ledgers"][0]["builtin"], false);
    handle_line(&mut s, &load, &dir.0).unwrap();
    let kc = handle_line(&mut s, r#"{"cmd":"key_cycle"}"#, &dir.0).unwrap();
    assert!(kc["error"].as_str().unwrap().starts_with("key_cycle needs a key-cycle profile, and no strategy has one"), "{kc}");
    let log = handle_line(&mut s, r#"{"cmd":"log"}"#, &dir.0).unwrap();
    let names: Vec<&str> = log["commands"].as_array().unwrap().iter().map(|c| c["cmd"].as_str().unwrap()).collect();
    assert_eq!(names, ["ledgers", "load"]);
    let mut fresh = Session::new();
    let mut out = Vec::new();
    let served = replay(&mut fresh, log.to_string().as_bytes(), &mut out, &dir.0).unwrap();
    assert_eq!(served.errors, 0, "{}", String::from_utf8_lossy(&out));
    let l = handle_line(&mut fresh, r#"{"cmd":"ledger"}"#, &dir.0).unwrap();
    assert_eq!(l["short_name"], "A9X");
    // The binary's --ledgers.
    let out = bench().arg("--ledgers").arg(&dir.0).arg(&rom).stdin(Stdio::null()).output().unwrap();
    let lines = parse_lines(&String::from_utf8(out.stdout).unwrap());
    assert_eq!(out.status.code(), Some(0), "{lines:?}");
    assert_eq!((lines[0]["cmd"].clone(), lines[0]["ok"].clone()), (json!("ledgers"), json!(true)));
    assert_eq!(lines[1]["cmd"], "load");
    assert_eq!(lines[1]["a9l_features"], false, "the directory's GUFB has no key-cycle profile");
}

/// E7 (ledger-format.md §14.9): `help` lists the strategy queries under `strategy_commands`;
/// `strategies` and `strategy` answer over JSON before any `load`, check their fields, and are
/// not logged.
#[test]
fn strategy_requests_through_json() {
    let mut s = Session::new();
    let base = Path::new(".");
    let help = handle_line(&mut s, r#"{"cmd":"help"}"#, base).unwrap();
    let names: Vec<&str> = help["strategy_commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["strategies", "strategy"]);
    let one = handle_line(&mut s, r#"{"cmd":"help","command":"strategy"}"#, base).unwrap();
    assert_eq!(one["commands"][0]["fields"][0]["name"], "key");
    let l = handle_line(&mut s, r#"{"cmd":"strategies","id":3}"#, base).unwrap();
    assert_eq!((l["ok"].clone(), l["id"].clone()), (json!(true), json!(3)));
    assert_eq!(l["strategies"][0]["key"], "v3-2c550ab8f545f046");
    assert_eq!(l["strategies"][0]["vehicle"]["label"], "FACT");
    let d = handle_line(&mut s, r#"{"cmd":"strategy","key":"v3-2c550ab8f545f046"}"#, base).unwrap();
    assert_eq!(d["ok"], true, "{d}");
    assert_eq!(d["features"]["ignition"]["label"], "FACT");
    assert_eq!(d["catalogue"]["row"], 2);
    let bad = handle_line(&mut s, r#"{"cmd":"strategy","key":"eecv-NOPE"}"#, base).unwrap();
    assert_eq!(bad["error"], "no strategy eecv-NOPE in the session's ledgers");
    assert!(handle_line(&mut s, r#"{"cmd":"strategy"}"#, base).unwrap()["error"].as_str().unwrap().contains("key"));
    assert!(handle_line(&mut s, r#"{"cmd":"strategies","bogus":1}"#, base).unwrap()["error"].as_str().unwrap().contains("unknown field"));
    let Some(rom) = a9l() else { return };
    let load = json!({"cmd":"load","path":rom.to_str().unwrap()}).to_string();
    handle_line(&mut s, &load, base).unwrap();
    handle_line(&mut s, r#"{"cmd":"strategies"}"#, base).unwrap();
    handle_line(&mut s, r#"{"cmd":"strategy","key":"v3-2c550ab8f545f046"}"#, base).unwrap();
    let log = handle_line(&mut s, r#"{"cmd":"log"}"#, base).unwrap();
    assert_eq!(log["count"], 1, "{log}");
}

/// `lookup_details` and `undefined` over JSON: on A9L the injector-timing table's bundle names
/// its ledger entry, its call at 4d58 and its template, as data and as text, and the same request
/// gives the same line; nothing is undefined, and neither command is logged. On A9P (GUF1, no
/// ledger) every lookup read is undefined and each has its details, with a template to fill in.
#[test]
fn lookup_details_and_undefined_through_json() {
    let Some(rom) = a9l() else { return };
    let mut s = Session::new();
    let base = Path::new(".");
    let send = |s: &mut Session, line: &str| handle_line(s, line, base).unwrap();
    send(&mut s, &json!({"cmd":"load","path":rom.to_str().unwrap()}).to_string());
    for line in SCRIPT.lines().filter(|l| l.contains("\"engine\"") || l.contains("\"plant\"") || l.contains("\"run\"")) {
        send(&mut s, line);
    }
    let d = send(&mut s, r#"{"cmd":"lookup_details","addr":"0x9160","id":7}"#);
    assert_eq!((d["ok"].clone(), d["id"].clone(), d["kind"].clone(), d["entry"].clone()), (json!(true), json!(7), json!("table"), json!("table.inj_timing")), "{d}");
    assert_eq!(d["cells"].as_array().unwrap().len(), 8);
    assert_eq!((d["calls"][0]["call"].clone(), d["calls"][0]["target"].clone()), (json!("0x4D58"), json!("0x36DB")));
    assert!(d["calls"][0]["args"].as_array().unwrap().iter().any(|a| a["what"] == "row" && a["via"].as_str().unwrap().contains("0x9148")), "{}", d["calls"][0]["args"]);
    assert!(d["template"].as_str().unwrap().contains("[table.inj_timing]"));
    let text = d["text"].as_str().unwrap();
    assert!(text.starts_with("# Table 0x9160\n") && text.contains("4d58: ef 80 e9") && text.contains("```toml"), "{text}");
    assert_eq!(send(&mut s, r#"{"cmd":"lookup_details","addr":"0x9160","id":7}"#), d, "the same request gives the same response");
    let f = send(&mut s, r#"{"cmd":"lookup_details","addr":"0x9148","kind":"function"}"#);
    assert_eq!((f["word"].clone(), f["points"][0].clone()), (json!(true), json!([65535, 112])), "{f}");
    assert!(send(&mut s, r#"{"cmd":"lookup_details","addr":"0x9160","kind":"curve"}"#)["error"].as_str().unwrap().contains("\"table\" or \"function\""));
    assert!(send(&mut s, r#"{"cmd":"lookup_details","addr":"0x9161"}"#)["error"].as_str().unwrap().contains("no table or curve"));
    let u = send(&mut s, r#"{"cmd":"undefined","details":true}"#);
    assert_eq!((u["count"].clone(), u["definition"].clone()), (json!(0), json!("A9L (GUFB family)")), "{u}");
    let log = send(&mut s, r#"{"cmd":"log"}"#);
    assert!(log["commands"].as_array().unwrap().iter().all(|c| c["cmd"] != "lookup_details" && c["cmd"] != "undefined"), "queries are not logged");

    let Some(a9p) = common_rom("public/eec-iv/eecanalyzer/GUF1/A9P.BIN") else { return };
    let mut s = Session::new();
    let send = |s: &mut Session, line: &str| handle_line(s, line, base).unwrap();
    send(&mut s, &json!({"cmd":"load","path":a9p.to_str().unwrap()}).to_string());
    send(&mut s, r#"{"cmd":"run","seconds":3}"#);
    let u = send(&mut s, r#"{"cmd":"undefined","details":true}"#);
    let list = u["lookups"].as_array().unwrap();
    assert!(u["definition"].is_null() && list.len() > 10 && u["count"] == list.len(), "{u}");
    assert_eq!(list[0]["kind"], "table", "tables first");
    for e in list {
        let addr = e["addr"].as_str().unwrap();
        assert_eq!(e["details"]["addr"].as_str(), Some(addr), "{e}");
        assert!(e["details"]["template"].as_str().unwrap().contains(&format!("addr       = \"{addr}\"")), "{e}");
        assert!(!e["returns"].as_array().unwrap().is_empty());
    }
    let brief = send(&mut s, r#"{"cmd":"undefined"}"#);
    assert!(brief["lookups"].as_array().unwrap().iter().all(|e| e.get("details").is_none()));
}

fn common_rom(rel: &str) -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations/roms").join(rel);
    p.exists().then_some(p)
}

/// The DCL commands over JSON (docs/plans/dcl.md §5) on X1L with the research ledgers: help lists
/// them, each answers with its fields; dcl_koeo with the silent host restarts the module at 19200
/// (an ok response with that outcome, logged with its numberless field), and KOEO is then refused
/// until a power-on (an error naming why); after reset, KOEO at 19200 with the hold host and at
/// 2400 give the list. The log holds every DCL command but the dcl_frames query, and replaying it
/// into a fresh session gives the same responses. Through the binary, `--ledgers` and a script
/// give the same lines twice, and A9L refuses with the one template.
#[test]
fn dcl_requests_through_json_and_replay() {
    let research = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
    let x1l = research.join("roms/public/eec-iv/openeec-X1L/X1L.bin");
    let Some(a9l) = a9l() else { return };
    if !x1l.exists() {
        return;
    }
    let base = Path::new(".");
    let mut s = Session::new();
    let help = handle_line(&mut s, r#"{"cmd":"help"}"#, base).unwrap();
    let names: Vec<&str> = help["commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).filter(|n| n.starts_with("dcl_")).collect();
    assert_eq!(names, ["dcl_attach", "dcl_detach", "dcl_handshake", "dcl_send", "dcl_command", "dcl_baud", "dcl_pids", "dcl_faults", "dcl_koeo", "dcl_frames"]);
    let ledgers = json!({"cmd":"ledgers","dir":research.to_str().unwrap()}).to_string();
    assert_eq!(handle_line(&mut s, &ledgers, base).unwrap()["ok"], true);
    let script = [
        json!({"cmd":"load","path":x1l.to_str().unwrap()}),
        json!({"cmd":"dcl_attach"}),
        json!({"cmd":"dcl_handshake"}),
        json!({"cmd":"dcl_command","code":"0x03","nibble":1}),
        json!({"cmd":"dcl_send","words":[1, 4095, 259, 0],"blocks":2}),
        json!({"cmd":"dcl_pids","pids":[1, 17, 9]}),
        json!({"cmd":"dcl_faults"}),
        json!({"cmd":"dcl_koeo","numberless":"silent"}),
        json!({"cmd":"run","seconds":1}),
        json!({"cmd":"dcl_handshake"}),
        json!({"cmd":"dcl_koeo"}),
        json!({"cmd":"reset"}),
        json!({"cmd":"dcl_handshake"}),
        json!({"cmd":"dcl_koeo"}),
        json!({"cmd":"reset"}),
        json!({"cmd":"dcl_handshake"}),
        json!({"cmd":"dcl_baud","baud":2400}),
        json!({"cmd":"dcl_koeo","max_blocks":40}),
        json!({"cmd":"dcl_frames","last":1}),
        json!({"cmd":"dcl_command","code":"0x80","nibble":1}),
    ];
    let out: Vec<Json> = script.iter().map(|r| handle_line(&mut s, &r.to_string(), base).unwrap()).collect();
    let by = |cmd: &str| out.iter().find(|r| r["cmd"] == cmd).unwrap().clone();
    assert_eq!((by("dcl_handshake")["echo"].clone(), by("dcl_handshake")["baud"].clone()), (json!(1), json!(19200)));
    assert_eq!(by("dcl_command")["handler"], "0x446A");
    assert_eq!(by("dcl_command")["executing_echo"], 3);
    assert_eq!(by("dcl_send")["blocks"][1]["status"]["executing"], 3);
    assert_eq!(by("dcl_pids")["values"][0]["entry"]["addr"], "0x00A8");
    assert_eq!(by("dcl_faults")["codes"][0], json!({"hex":"15","number":15}));
    let koeo: Vec<&Json> = out.iter().filter(|r| r["cmd"] == "dcl_koeo").collect();
    assert_eq!((koeo[0]["ok"].clone(), koeo[0]["outcome"].clone(), koeo[0]["numberless"].clone()), (json!(true), json!("module_restarted"), json!("silent")));
    assert_eq!(koeo[1]["ok"], false);
    assert!(koeo[1]["error"].as_str().unwrap().starts_with("dcl_koeo: command 25 starts no self-test: test flags 0x002A = 0x10, bit 4 set (KOEO blocked until a power-on"), "{}", koeo[1]);
    let list = |r: &Json| r["codes"].as_array().unwrap().iter().map(|c| c["number"].as_i64().unwrap()).collect::<Vec<_>>();
    for k in &koeo[2..] {
        assert_eq!((k["outcome"].clone(), k["numberless"].clone(), k["release"].clone()), (json!("ok"), json!("hold"), json!("restart")), "{k}");
        assert_eq!(list(k), [22, 26, 23, 79, 85, 87]);
    }
    assert_eq!((koeo[2]["baud"].clone(), koeo[3]["baud"].clone()), (json!(19200), json!(2400)));
    assert!(koeo[2]["numberless_frames"].as_i64().unwrap() > 0);
    assert_eq!(by("dcl_frames")["blocks"].as_array().unwrap().len(), 1);
    let log = handle_line(&mut s, r#"{"cmd":"log"}"#, base).unwrap();
    let logged: Vec<&str> = log["commands"].as_array().unwrap().iter().map(|c| c["cmd"].as_str().unwrap()).collect();
    assert_eq!(
        logged,
        [
            "ledgers", "load", "dcl_attach", "dcl_handshake", "dcl_command", "dcl_send", "dcl_pids", "dcl_faults", "dcl_koeo", "run", "dcl_handshake", "reset", "dcl_handshake", "dcl_koeo", "reset", "dcl_handshake", "dcl_baud",
            "dcl_koeo", "dcl_command"
        ]
    );
    assert_eq!(log["commands"].as_array().unwrap()[8]["numberless"], "silent");
    // Command 80 (pause) straight after the KOEO blocks: command 25 has stopped, so the module
    // re-initialises (koeo_release "restart") before the pause runs. The response is ok, with that
    // outcome, and logged, so the replay below runs it too.
    let pause = out.last().unwrap();
    assert_eq!((pause["ok"].clone(), pause["outcome"].clone()), (json!(true), json!("module_restarted")));

    // Replay: the same responses, command for command.
    let mut fresh = Session::new();
    let mut buf = Vec::new();
    let served = replay(&mut fresh, log.to_string().as_bytes(), &mut buf, base).unwrap();
    assert_eq!(served.errors, 0, "{}", String::from_utf8_lossy(&buf));
    let again = parse_lines(&String::from_utf8(buf).unwrap());
    let originals: Vec<&Json> = out.iter().filter(|r| r["ok"] == true && r["cmd"] != "dcl_frames").collect();
    assert_eq!(again.len(), originals.len() + 1, "ledgers, then every logged command");
    for (a, b) in again[1..].iter().zip(&originals) {
        if a["cmd"] == "load" {
            continue; // the path is as logged
        }
        assert_eq!(&a, b);
    }

    // The binary: --ledgers, a script, twice the same bytes; A9L refuses.
    let dir = TempDir::new("dcl");
    let file = dir.0.join("dcl.jsonl");
    let lines: Vec<String> = script[1..].iter().map(|r| r.to_string()).collect();
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let run = || bench().arg("--ledgers").arg(&research).arg(&x1l).arg("--script").arg(&file).output().unwrap();
    let (a, b) = (run(), run());
    assert_eq!(a.status.code(), Some(3), "the refused dcl_koeo");
    assert!(a.stdout == b.stdout, "two runs differ");
    let lines = parse_lines(&String::from_utf8(a.stdout).unwrap());
    assert_eq!(lines.iter().filter(|l| l["ok"] == false).count(), 1);
    let out = bench().arg("--ledgers").arg(&research).arg(&a9l).arg("--script").arg(&file).output().unwrap();
    let lines = parse_lines(&String::from_utf8(out.stdout).unwrap());
    let attach = lines.iter().find(|l| l["cmd"] == "dcl_attach").unwrap();
    assert_eq!(attach["error"], "dcl_attach needs a DCL profile, and this image's strategy is not CBAZA (CBAZA) or b35a6967 (X1L) (verified: A9L (GUFB family))");
}
