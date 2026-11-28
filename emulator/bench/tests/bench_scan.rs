//! The scan tool through eec-bench (scan-tool plan SC7): each `scan_*` command's JSON on RUTH (SCP)
//! and CBAZA (DCL), the logged form of each command parsing back to itself, and the refusals.

use eec_bench::{command_json, handle_line, parse_command};
use eec_emu::ledger::Registry;
use eec_emu::session::Session;
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

fn corpus() -> Option<PathBuf> {
    let c = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/09-calibrations");
    c.is_dir().then_some(c)
}

fn session(rel: &str) -> Option<Session> {
    let c = corpus()?;
    let reg = Registry::load_dir(&c).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    let mut s = Session::with_registry(reg);
    let load = format!(r#"{{"cmd":"load","path":"{}"}}"#, c.join(rel).display());
    let r = handle_line(&mut s, &load, Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{r}");
    Some(s)
}

#[track_caller]
fn ok(s: &mut Session, line: &str) -> Json {
    let r = handle_line(s, line, Path::new(".")).unwrap();
    assert_eq!(r["ok"], true, "{line}: {r}");
    r
}

#[track_caller]
fn refused(s: &mut Session, line: &str) -> String {
    let r = handle_line(s, line, Path::new(".")).unwrap();
    assert_eq!(r["ok"], false, "{line}: {r}");
    r["error"].as_str().unwrap_or_default().to_string()
}

#[test]
fn ruths_scan_commands() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    ok(&mut s, r#"{"cmd":"run","seconds":2}"#);
    let links = ok(&mut s, r#"{"cmd":"scan_links"}"#);
    assert_eq!(links["links"][0]["link"], "scp");
    assert_eq!(links["links"][0]["ops"]["self_test"], true);
    assert_eq!(links["connected"], false);
    assert!(refused(&mut s, r#"{"cmd":"scan_codes"}"#).starts_with("scan_codes: the tool is not connected"));
    let c = ok(&mut s, r#"{"cmd":"scan_connect","link":"scp"}"#);
    assert_eq!((c["state"].as_str(), c["result"]["result"].as_str(), c["result"]["link"].as_str()), (Some("done"), Some("connected"), Some("scp")));
    let l = ok(&mut s, r#"{"cmd":"scan_live","pids":[12,5]}"#);
    assert_eq!(l["result"]["result"], "live");
    let v = l["result"]["values"].as_array().unwrap();
    assert_eq!(v.iter().map(|x| x["pid"].as_u64().unwrap()).collect::<Vec<_>>(), [5, 12]);
    assert_eq!(v[1]["readings"][0]["unit"], "rpm");
    assert!(refused(&mut s, r#"{"cmd":"scan_codes","class":"on_demand"}"#).contains("from the self-test"));
    let codes = ok(&mut s, r#"{"cmd":"scan_codes","class":"pending"}"#);
    assert_eq!(codes["result"]["result"], "codes");
    let st = ok(&mut s, r#"{"cmd":"scan_state"}"#);
    assert_eq!(st["state"], "done");
    let stream = ok(&mut s, r#"{"cmd":"scan_live","pids":[12],"repeat":true,"max_s":1}"#);
    assert_eq!((stream["state"].as_str(), stream["values"][0]["pid"].as_u64()), (Some("busy"), Some(12)), "{stream}");
    let stop = ok(&mut s, r#"{"cmd":"scan_stop"}"#);
    assert_eq!(stop["state"], "idle");
    assert!(refused(&mut s, r#"{"cmd":"scan_live","max_s":601}"#).contains("max_s must be above 0 and at most 600"));
    let d = ok(&mut s, r#"{"cmd":"scan_disconnect"}"#);
    assert_eq!(d["result"]["result"], "disconnected");
}

#[test]
fn cbazas_scan_commands() {
    let Some(mut s) = session("CBAZA/roms/ZA0.BIN") else { return };
    ok(&mut s, r#"{"cmd":"scan_connect","link":"dcl"}"#);
    let c = ok(&mut s, r#"{"cmd":"scan_codes"}"#);
    let codes = c["result"]["codes"].as_array().unwrap();
    assert_eq!(codes.len(), 1, "{c}");
    assert_eq!((codes[0]["code"].as_str(), codes[0]["class"].as_str()), (Some("512"), Some("stored")));
    assert!(codes[0]["text"].as_str().is_some_and(|t| !t.is_empty()), "described: {c}");
    let f = refused(&mut s, r#"{"cmd":"scan_freeze"}"#);
    assert!(f.contains("this link has no freeze frame"), "{f}");
    let t = ok(&mut s, r#"{"cmd":"scan_self_test","test":"koeo"}"#);
    assert_eq!(t["result"]["result"], "self_test", "{t}");
    // After command 25 the strategy re-initialises its link (the CART back in UART mode, its
    // ledger's koeo_release), so the tool connects again before the clear.
    ok(&mut s, r#"{"cmd":"run","seconds":2}"#);
    assert_eq!(ok(&mut s, r#"{"cmd":"scan_links"}"#)["connected"], false, "the link restarted");
    ok(&mut s, r#"{"cmd":"scan_connect","link":"dcl"}"#);
    assert_eq!(ok(&mut s, r#"{"cmd":"scan_clear"}"#)["result"]["result"], "cleared");
}

/// Each scan command's logged form parses back to the same command (the log replays).
#[test]
fn scan_commands_log_and_parse_back() {
    for line in [
        r#"{"cmd":"scan_links"}"#,
        r#"{"cmd":"scan_state"}"#,
        r#"{"cmd":"scan_connect","link":"dcl"}"#,
        r#"{"cmd":"scan_connect","link":"self_test","max_s":5}"#,
        r#"{"cmd":"scan_disconnect"}"#,
        r#"{"cmd":"scan_live"}"#,
        r#"{"cmd":"scan_live","pids":[12,5],"repeat":true,"max_s":2}"#,
        r#"{"cmd":"scan_codes","class":"pending"}"#,
        r#"{"cmd":"scan_clear"}"#,
        r#"{"cmd":"scan_freeze"}"#,
        r#"{"cmd":"scan_self_test","test":"koer"}"#,
        r#"{"cmd":"scan_codes","class":"on_demand"}"#,
        r#"{"cmd":"scan_raw","code":26,"nibble":4,"param":0}"#,
        r#"{"cmd":"scan_raw","physical":16,"data":[1,0],"wait_s":0.2,"max_s":1}"#,
        r#"{"cmd":"scan_raw","functional":106,"type":104,"listen":[107],"data":[1,12],"wait_s":0.2}"#,
        r#"{"cmd":"scan_stop"}"#,
    ] {
        let j: Json = serde_json::from_str(line).unwrap();
        let c = parse_command(&j, Path::new(".")).unwrap_or_else(|e| panic!("{line}: {e}"));
        let back = parse_command(&command_json(&c), Path::new(".")).unwrap();
        assert_eq!(back, c, "{line}");
    }
    for (line, why) in [(r#"{"cmd":"scan_connect","link":"can"}"#, "dcl, scp or self_test"), (r#"{"cmd":"scan_codes","class":"old"}"#, "stored, pending or on_demand"), (r#"{"cmd":"scan_raw","code":26,"nibble":4,"param":0,"data":[1]}"#, "an SCP field"), (r#"{"cmd":"scan_raw","physical":16,"param":0,"data":[1],"wait_s":1}"#, "a DCL field"), (r#"{"cmd":"scan_self_test"}"#, "test")] {
        let j: Json = serde_json::from_str(line).unwrap();
        let e = parse_command(&j, Path::new(".")).unwrap_err();
        assert!(e.contains(why), "{line}: {e}");
    }
}
