//! The scan tool in routines (scan-tool plan SC7): the steps parse and their bad forms fail with
//! the usage line; the built-in scan-codes routine runs on RUTH (SCP) and CBAZA (DCL); a routine
//! reads live data, checks a value and codes, and runs RUTH's self-test; a strategy with no such
//! link fails the step with the session's reason.

mod common;

use eec_emu::routine;
use eec_emu::session::{Command, RoutineSource, Session, Value};

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn run(s: &mut Session, source: RoutineSource) -> Value {
    s.execute(Command::Routine { source, max_seconds: Some(300.0) }).unwrap()
}

fn log(r: &Value) -> String {
    format!("{r:?}")
}

fn counts(r: &Value) -> (Option<&str>, Option<i64>, Option<i64>) {
    (r.get("status").and_then(Value::as_str), r.get("passed").and_then(Value::as_i64), r.get("failed").and_then(Value::as_i64))
}

#[test]
fn scan_steps_parse_and_refuse_bad_forms() {
    let good = "scan connect\nscan connect dcl\nscan connect scp\nscan connect self-test\nscan read codes\nscan read pending\nscan read freeze\nscan clear\nscan live\nscan live 0C 05\nscan self-test koeo\nscan self-test koer\nscan start self-test koer\nscan wait\nscan start read codes\nscan disconnect\nexpect scan codes none\nexpect scan codes P0340 112\nexpect scan value 0C 600..950\nscan functional 6A 01 00\nexpect scan 41 00\n";
    routine::parse(good).unwrap_or_else(|e| panic!("{e}"));
    for bad in ["scan connect can", "scan read sideways", "scan live ZZ", "scan self-test koez", "expect scan codes", "expect scan value 0C", "expect scan value 0C 950..600", "expect scan codes P0340!", "scan start", "scan start connect", "scan wait now"] {
        let e = routine::parse(bad).err().unwrap_or_else(|| panic!("{bad}: parsed")).to_string();
        assert!(e.contains("scan"), "{bad}: {e}");
    }
}

#[test]
fn the_built_in_scan_codes_routine_runs_on_scp_and_dcl() {
    for rel in ["ATAFF/roms/RUTH.bin", "CBAZA/roms/ZA0.BIN"] {
        let Some(mut s) = session(rel) else { continue };
        let r = run(&mut s, RoutineSource::Builtin("scan-codes".into()));
        assert_eq!(counts(&r).0, Some("finished"), "{rel}: {r:?}");
        assert_eq!(counts(&r).2, Some(0), "{rel}: {r:?}");
        assert!(log(&r).contains("codes:"), "{rel}: the codes logged: {r:?}");
    }
    // CBAZA's list holds its KAM code, described.
    if let Some(mut s) = session("CBAZA/roms/ZA0.BIN") {
        let r = run(&mut s, RoutineSource::Builtin("scan-codes".into()));
        assert!(log(&r).contains("codes: 512 ("), "{r:?}");
    }
}

#[test]
fn a_routine_reads_live_data_codes_and_the_self_test_on_ruth() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    let text = "wait 5\nscan connect scp\nscan live 0C 05\nexpect scan value 0C 0..1\nexpect scan value 05 -40..215\nscan read codes\nexpect scan codes none\nscan self-test koeo\nscan disconnect\n";
    let r = run(&mut s, RoutineSource::Text(text.into()));
    assert_eq!(counts(&r), (Some("finished"), Some(3), Some(0)), "{r:?}");
    assert!(log(&r).contains("self-test codes:"), "{r:?}");
}

#[test]
fn a_strategy_without_the_link_fails_the_step() {
    let Some(mut s) = session("GUFB/roms/A9L.bin") else { return };
    let r = run(&mut s, RoutineSource::Text("scan connect scp\n".into()));
    assert_eq!(counts(&r).2, Some(1), "{r:?}");
    assert!(log(&r).contains("this strategy has no SCP link"), "{r:?}");
    // The connector is A9L's link; it carries flash codes, not a code list.
    let r = run(&mut s, RoutineSource::Text("scan connect\nscan read codes\n".into()));
    assert!(log(&r).contains("no link offers codes"), "{r:?}");
}
