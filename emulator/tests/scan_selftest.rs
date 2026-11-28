//! The self-test from the scan tool (scan-tool plan SC6, RUTH full build R10): on RUTH over the
//! bus through its ledger's `[self_test.link]` (the engine-off test with the engine stopped, the
//! engine-running test idling warm), each test's codes read as a tool reads them and checked
//! against RUTH's own on-demand count in RAM; a refusal carries the module's own answer. On CBAZA
//! over DCL, command 25 through the scan layer gives `dcl_koeo`'s codes.
//!
//! Nothing writes the module's RAM, calibration or code, and no input is held.

mod common;

use eec_emu::session::{Command, LinkKind, PlantKind, RoutineSource, RunLength, ScanError, ScanRequest, ScanResult, ScanState, SelfTestKind, Session, Value};

/// RUTH's count of on-demand codes (FACT, r3-obd-selftest.md: 0x086D).
const ON_DEMAND_COUNT: u16 = 0x086D;

fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

#[track_caller]
fn ok(s: &mut Session, c: Command) -> Value {
    let what = format!("{c:?}");
    s.execute(c).unwrap_or_else(|e| panic!("{what}: {e}"))
}

fn run(s: &mut Session, secs: f64) {
    ok(s, Command::Run(RunLength::Seconds(secs)));
}

fn routine(s: &mut Session, text: &str) {
    let r = ok(s, Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) });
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

fn self_test(s: &mut Session, kind: SelfTestKind) -> ScanState {
    s.scan_start(ScanRequest::SelfTest(kind)).unwrap();
    finish(s)
}

#[test]
fn ruths_engine_off_test_from_the_tool() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    ok(&mut s, Command::Plant(PlantKind::Engine));
    routine(&mut s, "engine-temp 88\nwait 1\n");
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    // Too early: RUTH refuses with its own answer (0x138C is 0 for the first four seconds,
    // 0:4A28; r3-obd-runs.md run 7 gives the refusal's form).
    assert_eq!(self_test(&mut s, SelfTestKind::Koeo), ScanState::Failed(ScanError::Refused(vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22])));
    // A tool asks again, a second apart, until the module starts the test.
    let mut tries = 0;
    let codes = loop {
        match self_test(&mut s, SelfTestKind::Koeo) {
            ScanState::Done(ScanResult::SelfTest { codes }) => break codes,
            ScanState::Failed(ScanError::Refused(_)) if tries < 30 => {
                tries += 1;
                run(&mut s, 1.0);
            }
            st => panic!("after {tries} tries: {st:?}"),
        }
    };
    assert!(tries > 0, "refused at first, then started");
    let n = s.cpu().unwrap().bus.peek8(ON_DEMAND_COUNT);
    assert_eq!(codes.len(), usize::from(n), "as many codes as RUTH counted: {codes:?}");
    assert!(codes.iter().all(|c| c.text.is_some()), "every code described: {codes:?}");
}

#[test]
fn ruths_engine_running_test_from_the_tool() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    ok(&mut s, Command::Plant(PlantKind::Engine));
    routine(&mut s, "engine-temp 88\nstart\nwait until closed-loop timeout 60\nwait 20\n");
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    // The engine-off test is refused with the engine running (run 7).
    assert_eq!(self_test(&mut s, SelfTestKind::Koeo), ScanState::Failed(ScanError::Refused(vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22])));
    let ScanState::Done(ScanResult::SelfTest { codes }) = self_test(&mut s, SelfTestKind::Koer) else { panic!("{:?}", s.scan_state()) };
    let n = s.cpu().unwrap().bus.peek8(ON_DEMAND_COUNT);
    assert_eq!(codes.len(), usize::from(n), "{codes:?}");
    assert!(s.engine().unwrap().state.rpm > 500.0, "the engine ran through the test");
}

#[test]
fn cbazas_self_test_from_the_tool_is_dcl_koeos() {
    let Some(mut s) = session("CBAZA/roms/ZA0.BIN") else { return };
    s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
    finish(&mut s);
    run(&mut s, 0.5);
    ok(&mut s, Command::Snapshot { name: "at".into() });
    let ScanState::Done(ScanResult::SelfTest { codes }) = self_test(&mut s, SelfTestKind::Koeo) else { panic!("{:?}", s.scan_state()) };
    ok(&mut s, Command::Restore { name: "at".into() });
    let k = ok(&mut s, Command::DclKoeo { max_blocks: None, numberless: None });
    assert_eq!(k.get("outcome").and_then(Value::as_str), Some("ok"), "{k:?}");
    let Some(Value::List(want)) = k.get("codes") else { panic!("{k:?}") };
    let want: Vec<String> = want.iter().map(|c| c.get("number").and_then(Value::as_i64).unwrap().to_string()).collect();
    assert_eq!(codes.iter().map(|c| c.code.clone()).collect::<Vec<_>>(), want);
    assert!(!codes.is_empty() && codes.iter().all(|c| c.text.is_some()), "{codes:?}");
}
