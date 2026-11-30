//! Wire faults (faults plan F1) through the session, as a technician would make them: a
//! connector pulled or a wire shorted, then the module's self-test or a scan tool read.
//!
//! A9L: the KOEO rows the 2026-11-19/22 runs measured with `set_ad` (faults plan §1.0), re-run
//! through `fault_add`, with the engine plant owning the channel the fault is on (the overlay
//! must beat the plant's writes).
//!
//! RUTH: the circuit codes research note R13 traced (`r13-sensor-faults.md`), read as a tool
//! reads them: pending (mode 07) in the key cycle the fault appears in, stored (mode 03) after a
//! second failing cycle, and the engine-off self-test's on-demand codes. Nothing writes the
//! module's RAM, calibration or code, and no plant input is held; the fault is the wiring's.
mod common;

use eec_emu::faults::parse_spec;
use eec_emu::session::{CodeClass, Command, LinkKind, PlantKind, RoutineSource, RunLength, ScanCode, ScanError, ScanRequest, ScanResult, ScanState, SelfTestKind, Session, Value};

/// A9L on the engine plant, stopped (the plant writes every A/D channel each millisecond).
fn a9l() -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn fault(s: &mut Session, spec: &str) -> Result<Value, String> {
    s.execute(Command::FaultAdd { spec: parse_spec(spec).unwrap() })
}

/// The KOEO routine with the fast block it must send.
fn koeo_expect(s: &mut Session, codes: &str) {
    let text = format!("stop\nwait 2\nkey cycle\nsti ground\nwait until codes-sent timeout 120\nexpect codes {codes}\nsti open\n");
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(200.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!(r.get("failed").and_then(Value::as_i64), Some(0), "KOEO {codes}: {r:?}");
}

/// No fault: the clean pass (the baseline every row below is against).
#[test]
fn a9l_koeo_passes_with_no_fault() {
    let Some(mut s) = a9l() else { return };
    koeo_expect(&mut s, "11 10 11");
}

/// ECT connector pulled: the thermistor's pull-up takes the line to full scale, and KOEO sends
/// 51 (faults plan §1.0: measured 51 10 11 with the channel at 1023).
#[test]
fn a9l_ect_open_gives_51() {
    let Some(mut s) = a9l() else { return };
    let r = fault(&mut s, "ect open").unwrap();
    assert_eq!(r.get("counts").and_then(Value::as_i64), Some(1023));
    assert_eq!(r.get("level_label").and_then(Value::as_str), Some("INFERENCE"));
    koeo_expect(&mut s, "51 10 11");
}

/// ECT shorted to signal return: 61; ACT open: 54; TP shorted to VREF: 53 (§1.0 rows).
#[test]
fn a9l_wire_faults_give_their_codes() {
    for (spec, codes) in [("ect short-ground", "61 10 11"), ("act open", "54 10 11"), ("tp short-vref", "53 10 11"), ("tps short-ground", "63 10 11")] {
        let Some(mut s) = a9l() else { return };
        fault(&mut s, spec).unwrap();
        koeo_expect(&mut s, codes);
    }
}

/// A fault outlives a reset (a new machine on the same harness) and a fault cleared is gone:
/// after the clear, KOEO passes again.
#[test]
fn a9l_fault_outlives_reset_and_clears() {
    let Some(mut s) = a9l() else { return };
    fault(&mut s, "ect open as pulled").unwrap();
    s.execute(Command::Reset).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    koeo_expect(&mut s, "51 10 11");
    let c = s.execute(Command::FaultClear { which: eec_emu::faults::Clear::Label("pulled".into()) }).unwrap();
    assert_eq!(c.get("cleared"), Some(&Value::List(vec![Value::Int(1)])));
    koeo_expect(&mut s, "11 10 11");
}

/// A window: a fault `for` a time is active in it and expired after; its state says so.
#[test]
fn a9l_fault_window() {
    let Some(mut s) = a9l() else { return };
    fault(&mut s, "ect open at 1 for 2").unwrap();
    let state = |s: &mut Session| {
        let v = s.execute(Command::Faults).unwrap();
        let Some(Value::List(l)) = v.get("faults") else { panic!("{v:?}") };
        l[0].get("state").and_then(Value::as_str).unwrap().to_string()
    };
    assert_eq!(state(&mut s), "pending");
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(1.5))).unwrap();
    assert_eq!(state(&mut s), "active");
    assert_eq!(s.cpu().unwrap().bus.periph.ad_sample(8), 1023, "the module reads the fault");
    s.execute(Command::Run(eec_emu::session::RunLength::Seconds(2.0))).unwrap();
    assert_eq!(state(&mut s), "expired");
    assert_ne!(s.cpu().unwrap().bus.periph.ad_sample(8), 1023, "the plant's ECT again");
}

/// Refusals name what is missing: TP's open signal wire reads the module's input bias, which no
/// source gives, so `tp open` is refused; the counts can be named instead.
#[test]
fn a9l_unknown_levels_are_refused() {
    let Some(mut s) = a9l() else { return };
    let e = fault(&mut s, "tp open").unwrap_err();
    assert!(e.contains("does not give what tp reads") && e.contains("tp counts <n>"), "{e}");
    assert!(fault(&mut s, "tp counts 0").is_ok());
    let e = fault(&mut s, "fp open").unwrap_err();
    assert!(e.contains("wire faults are on analogue inputs"), "{e}");
}

// ------------------------------------------------------------------------------ RUTH

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn run(s: &mut Session, secs: f64) {
    s.execute(Command::Run(RunLength::Seconds(secs))).unwrap();
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn finish(s: &mut Session) -> ScanState {
    for _ in 0..20_000 {
        match s.scan_state() {
            ScanState::Busy { .. } => run(s, 0.05),
            st => return st,
        }
    }
    panic!("the job did not end");
}

/// The codes of a class, read over the bus (the tool connected first).
fn codes(s: &mut Session, class: CodeClass) -> Vec<String> {
    s.scan_start(ScanRequest::Codes(class)).unwrap();
    match finish(s) {
        ScanState::Done(ScanResult::Codes(c)) => c.into_iter().map(|c: ScanCode| c.code).collect(),
        st => panic!("{class:?}: {st:?}"),
    }
}

/// Started warm and idling: the circuit checks run once the engine has run 5 s (R13 §2).
fn start_warm(s: &mut Session) {
    routine(s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n");
}

/// Each wire fault, made with the engine idling warm, is a pending code within its filter (ECT
/// and ACT 5.1 s, TP and MAF 7-8 s, R13 §3): the one R13 traced for that circuit and side.
#[test]
fn ruth_wire_faults_are_pending_codes() {
    for (spec, code) in [
        ("ect open", "P0118"),
        ("ect short-ground", "P0117"),
        ("act open", "P0113"),
        ("act short-ground", "P0112"),
        ("tp short-ground", "P0122"),
        ("tp short-vref", "P0123"),
        ("maf short-vref", "P0103"),
    ] {
        let Some(mut s) = ruth() else { return };
        start_warm(&mut s);
        fault(&mut s, spec).unwrap();
        run(&mut s, 12.0);
        s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
        finish(&mut s);
        let pending = codes(&mut s, CodeClass::Pending);
        assert!(pending.iter().any(|c| c == code), "{spec}: pending {pending:?}, want {code}");
        assert!(!codes(&mut s, CodeClass::Stored).iter().any(|c| c == code), "{spec}: not stored in its first key cycle");
    }
}

/// A fault still there in the next key cycle confirms its code (RUTH's two-trip rule, R13 §5):
/// the key off and on with the battery connected, a second start, and P0118 is stored. With the
/// ECT wire open the module reads the warm engine as very cold and fuels the hot restart for a
/// cold crank, which floods it (run 2026-11-29: λ 0.26 at 233 rpm; a failed-open coolant sensor's
/// hard hot start, INFERENCE); the driver clears the flood as Ford provides, cranking with the
/// pedal floored (RUTH cuts the fuel, 1:3E48), then starts it.
#[test]
fn ruth_ect_open_is_stored_on_the_second_trip() {
    let Some(mut s) = ruth() else { return };
    start_warm(&mut s);
    fault(&mut s, "ect open").unwrap();
    run(&mut s, 12.0);
    routine(&mut s, "stop\nwait 3\nkey off\nwait 3\nkey on\nwait 3\nstart\nwait 2\nthrottle 100\nkey start for 3\nthrottle 0\nwait 1\nstart\nwait 20\n");
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    finish(&mut s);
    let stored = codes(&mut s, CodeClass::Stored);
    assert!(stored.iter().any(|c| c == "P0118"), "stored {stored:?}");
    let ram: Vec<String> = s.stored_codes().unwrap().into_iter().map(|c| c.code).collect();
    assert!(ram.contains(&"P0118".to_string()), "RAM's stored codes {ram:?}");
    // The `faults` answer carries what the module stored.
    let v = s.execute(Command::Faults).unwrap();
    assert!(matches!(v.get("stored"), Some(Value::List(l)) if l.contains(&Value::Str("P0118".into()))), "{v:?}");
}

/// The engine-off self-test reports an open ECT wire (R13 §6, run K-series): P0118 among the
/// on-demand codes. Not pending or stored: a self-test result only.
#[test]
fn ruth_engine_off_test_reports_ect_open() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "engine-temp 88\nwait 1\n");
    fault(&mut s, "ect open").unwrap();
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    finish(&mut s);
    let mut tries = 0;
    let codes = loop {
        s.scan_start(ScanRequest::SelfTest(SelfTestKind::Koeo)).unwrap();
        match finish(&mut s) {
            ScanState::Done(ScanResult::SelfTest { codes }) => break codes,
            ScanState::Failed(ScanError::Refused(_)) if tries < 30 => {
                tries += 1;
                run(&mut s, 1.0);
            }
            st => panic!("after {tries} tries: {st:?}"),
        }
    };
    let names: Vec<&str> = codes.iter().map(|c| c.code.as_str()).collect();
    assert!(names.contains(&"P0118"), "{names:?}");
}

/// Cleared, the circuit reads true again: the open ECT's pending code is not set again in a new
/// key cycle with the wire mended.
#[test]
fn ruth_a_mended_wire_sets_nothing_new() {
    let Some(mut s) = ruth() else { return };
    start_warm(&mut s);
    s.execute(Command::FaultAdd { spec: parse_spec("ect open").unwrap() }).unwrap();
    run(&mut s, 12.0);
    s.execute(Command::FaultClear { which: eec_emu::faults::Clear::All }).unwrap();
    routine(&mut s, "stop\nwait 3\nkey off\nwait 3\nkey on\nwait 3\nstart\nwait 20\n");
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    finish(&mut s);
    assert!(!codes(&mut s, CodeClass::Stored).iter().any(|c| c == "P0118"), "not confirmed with the wire mended");
}

// ------------------------------------------------------------------------------ routines (F2)

/// A routine run through the session; its response.
fn routine_value(s: &mut Session, source: RoutineSource) -> Value {
    s.execute(Command::Routine { source, max_seconds: Some(300.0) }).unwrap()
}

fn assert_clean(r: &Value) {
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!(r.get("failed").and_then(Value::as_i64), Some(0), "{r:?}");
    assert!(r.get("passed").and_then(Value::as_i64).unwrap_or(0) > 0, "checks something: {r:?}");
}

fn fault_count(s: &mut Session) -> usize {
    match s.execute(Command::Faults).unwrap().get("faults") {
        Some(Value::List(l)) => l.len(),
        v => panic!("{v:?}"),
    }
}

/// The built-in engine-off routine on A9L: the open ECT's code from GUFB's `expect` (51) is in
/// the fast block, and the routine's fault is gone when it ends.
#[test]
fn a9l_builtin_wire_fault_koeo() {
    let Some(mut s) = a9l() else { return };
    let r = routine_value(&mut s, RoutineSource::Builtin("wire-fault-koeo".into()));
    assert_clean(&r);
    assert_eq!(fault_count(&mut s), 0, "the routine's fault is cleared at its end");
}

/// The built-in scan routine on RUTH: P0118 (ATAFF's `expect`) is pending.
#[test]
fn ruth_builtin_wire_fault_scan() {
    let Some(mut s) = ruth() else { return };
    let r = routine_value(&mut s, RoutineSource::Builtin("wire-fault-scan".into()));
    assert_clean(&r);
    assert_eq!(fault_count(&mut s), 0);
}

/// Routine lines: `keep` leaves a fault, `clear fault` by label or target, `expect scan has` and
/// `lacks`, and a refused fault fails its step with the session's reason.
#[test]
fn ruth_routine_fault_lines() {
    let Some(mut s) = ruth() else { return };
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n\
                fault act short-ground as act-gnd\nfault tp short-vref keep\nwait 15\n\
                scan connect\nscan read pending\nexpect scan has P0112 P0123\nexpect scan lacks P0118\n\
                clear fault act-gnd\nscan disconnect\n";
    let r = routine_value(&mut s, RoutineSource::Text(text.into()));
    assert_clean(&r);
    assert_eq!(fault_count(&mut s), 1, "the kept TP fault stays");
    let r = routine_value(&mut s, RoutineSource::Text("clear fault tp\nfault tp open\n".into()));
    assert_eq!(r.get("failed").and_then(Value::as_i64), Some(1), "tp open is refused: {r:?}");
    assert_eq!(fault_count(&mut s), 0);
}

/// MAF shorted to ground at part throttle, the closed throttle learned first (R13b): RUTH runs
/// on its throttle-angle air, P0102 is pending, and the engine keeps running. (With the wire
/// pulled before the first start after a battery connect, the closed-throttle learn never runs
/// and small openings read as closed: a lean stall at 10 % throttle, which a real module would
/// show too, R13b.)
#[test]
fn ruth_maf_low_at_part_throttle_is_p0102() {
    let Some(mut s) = ruth() else { return };
    start_warm(&mut s);
    run(&mut s, 10.0);
    s.execute(Command::Engine(eec_emu::session::EngineSettings { throttle: Some(10.0), ..Default::default() })).unwrap();
    run(&mut s, 3.0);
    fault(&mut s, "maf short-ground").unwrap();
    run(&mut s, 12.0);
    let rpm = s.execute(Command::Engine(Default::default())).unwrap().get("rpm").and_then(Value::as_f64).unwrap();
    assert!(rpm > 500.0, "still running on throttle air: {rpm} rpm");
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    finish(&mut s);
    let pending = codes(&mut s, CodeClass::Pending);
    assert!(pending.iter().any(|c| c == "P0102"), "pending {pending:?}");
}
