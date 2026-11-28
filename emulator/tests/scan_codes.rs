//! Codes, freeze frame and clear as a technician reads them (scan-tool plan SC4). On RUTH over
//! SCP: a real fault (the cam sensor's connector pulled, as `ruth_obd.rs`), pending in the first
//! key cycle and stored after the second, the tool's list equal to the stored codes in RAM read
//! across a steady count, each code with its description; the freeze frame served; the clear,
//! then the fault back as pending. On CBAZA over DCL: command 26's list equal to `dcl_faults`'s,
//! and the clear the ledger traces acknowledged.
//!
//! Nothing writes the module's RAM, calibration or code; no input is held. The fault is a
//! connector pulled, the key cycle the key turned off and on.

mod common;

use eec_emu::obd::Reading;
use eec_emu::session::{Command, CodeClass, EngineSettings, LinkKind, PlantKind, RoutineSource, RunLength, ScanCode, ScanError, ScanOp, ScanRefusal, ScanRequest, ScanResult, ScanState, Session, Value};

const P0340_RECORD: u16 = 0x0918;
const STORED_COUNT: u16 = 0x0872;
const RECORD_STATE: u16 = 0x000F;
const RECORD_STORED: u16 = 0x0020;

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

fn word(s: &Session, a: u16) -> u16 {
    let b = &s.cpu().unwrap().bus;
    u16::from(b.peek8(a)) | u16::from(b.peek8(a + 1)) << 8
}

fn routine(s: &mut Session, text: &str) {
    let r = ok(s, Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) });
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

/// Runs in 10 ms steps until `done` holds on two reads in a row.
fn wait_for(s: &mut Session, max: f64, what: &str, done: impl Fn(&Session) -> bool) {
    let mut seen = false;
    for _ in 0..(max * 100.0) as u32 {
        if done(s) {
            if seen {
                return;
            }
            seen = true;
        } else {
            seen = false;
        }
        run(s, 0.01);
    }
    panic!("{what}: not within {max} s");
}

fn finish(s: &mut Session) -> ScanState {
    for _ in 0..20_000 {
        match s.scan_state() {
            ScanState::Busy { .. } => run(s, 0.01),
            st => return st,
        }
    }
    panic!("the job did not end");
}

fn ask(s: &mut Session, req: ScanRequest) -> ScanResult {
    s.scan_start(req.clone()).unwrap_or_else(|e| panic!("{req:?}: {e}"));
    match finish(s) {
        ScanState::Done(r) => r,
        st => panic!("{req:?}: {st:?}"),
    }
}

fn codes(s: &mut Session, class: CodeClass) -> Vec<ScanCode> {
    match ask(s, ScanRequest::Codes(class)) {
        ScanResult::Codes(c) => c,
        r => panic!("{r:?}"),
    }
}

fn names(c: &[ScanCode]) -> Vec<String> {
    let mut v: Vec<String> = c.iter().map(|c| c.code.clone()).collect();
    v.sort();
    v
}

#[test]
fn ruths_codes_freeze_frame_and_clear_as_a_technician_reads_them() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin") else { return };
    ok(&mut s, Command::Plant(PlantKind::Engine));
    ok(&mut s, Command::Engine(EngineSettings { cam_open: Some(true), ..EngineSettings::default() }));
    routine(&mut s, "engine-temp 88\nstart\nwait 5\n");
    wait_for(&mut s, 90.0, "P0340 failed in this key cycle", |s| word(s, P0340_RECORD) & (RECORD_STATE | RECORD_STORED) == 1);
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let pending = codes(&mut s, CodeClass::Pending);
    let cam = pending.iter().find(|c| c.code == "P0340").expect("pending P0340");
    assert_eq!((cam.class, cam.raw), (CodeClass::Pending, 0x0340));
    assert!(cam.text.as_ref().is_some_and(|t| t.text.starts_with("Camshaft position sensor")), "{cam:?}");
    assert!(!names(&codes(&mut s, CodeClass::Stored)).contains(&"P0340".to_string()), "not stored in the first key cycle");
    // The key off and on with the battery connected, a second start with the sensor still open.
    s.scan_start(ScanRequest::Disconnect).unwrap();
    routine(&mut s, "stop\nwait 3\nkey off\nwait 3\nkey on\nwait 3\nstart\nwait 5\n");
    wait_for(&mut s, 90.0, "P0340 stored", |s| word(s, P0340_RECORD) & RECORD_STORED != 0);
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    // The tool's list against the codes in RAM, read when RUTH's count stands across the read.
    let mut stored = None;
    for _ in 0..60 {
        let before = s.cpu().unwrap().bus.peek8(STORED_COUNT);
        let wire = codes(&mut s, CodeClass::Stored);
        let ram = s.stored_codes().unwrap();
        if s.cpu().unwrap().bus.peek8(STORED_COUNT) == before {
            let mut want: Vec<String> = ram.into_iter().map(|c| c.code).collect();
            want.sort();
            assert_eq!(names(&wire), want, "the wire's stored codes against RAM");
            stored = Some(wire);
            break;
        }
        run(&mut s, 1.0);
    }
    let stored = stored.expect("the stored count stood");
    assert!(names(&stored).contains(&"P0340".to_string()));
    assert!(stored.iter().all(|c| c.text.is_some()), "every stored code described: {stored:?}");
    // The freeze frame: mode 02 frame 00, the code that stored it among its values.
    let ScanResult::FreezeFrame { values, .. } = ask(&mut s, ScanRequest::FreezeFrame) else { panic!() };
    let cause = values.iter().find(|v| v.pid == 0x02).expect("PID 02 in the freeze frame");
    assert!(matches!(&cause.readings[0], Reading::Code { code: Some(_), .. }), "{cause:?}");
    assert!(values.iter().any(|v| v.pid == 0x0C), "engine speed kept: {values:?}");
    // Clear, then the fault, still there, fails again in this key cycle: pending, not stored.
    assert_eq!(ask(&mut s, ScanRequest::Clear), ScanResult::Cleared);
    wait_for(&mut s, 2.0, "the records cleared", |s| s.cpu().unwrap().bus.peek8(STORED_COUNT) == 0);
    assert!(codes(&mut s, CodeClass::Stored).is_empty(), "no stored code after the clear");
    wait_for(&mut s, 90.0, "P0340 pending again", |s| word(s, P0340_RECORD) & (RECORD_STATE | RECORD_STORED) == 1);
    assert!(names(&codes(&mut s, CodeClass::Pending)).contains(&"P0340".to_string()));
}

#[test]
fn cbaza_codes_over_dcl_are_command_26s_and_its_clear_is_acknowledged() {
    let Some(mut s) = session("CBAZA/roms/ZA0.BIN") else { return };
    s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
    finish(&mut s);
    run(&mut s, 0.5);
    ok(&mut s, Command::Snapshot { name: "at".into() });
    let list = codes(&mut s, CodeClass::Stored);
    ok(&mut s, Command::Restore { name: "at".into() });
    let r = ok(&mut s, Command::DclFaults);
    let Some(Value::List(want)) = r.get("codes") else { panic!("{r:?}") };
    let want: Vec<String> = want.iter().map(|c| c.get("number").and_then(Value::as_i64).unwrap().to_string()).collect();
    assert_eq!(list.iter().map(|c| c.code.clone()).collect::<Vec<_>>(), want);
    // The model's KAM fails its check at power-up (scan-tool-links.md section 5): 512 alone,
    // described.
    assert_eq!(want, ["512"]);
    assert!(list[0].text.is_some(), "{:?}", list[0]);
    // Pending codes are not a DCL list; the clear is the ledger's traced command 02.
    assert_eq!(s.scan_start(ScanRequest::Codes(CodeClass::Pending)), Err(ScanError::NotOffered(ScanOp::Codes, ScanRefusal::NoPending)));
    assert_eq!(s.scan_start(ScanRequest::FreezeFrame), Err(ScanError::NotOffered(ScanOp::FreezeFrame, ScanRefusal::NoFreezeFrame)));
    assert_eq!(ask(&mut s, ScanRequest::Clear), ScanResult::Cleared);
}
