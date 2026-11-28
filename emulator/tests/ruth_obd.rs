//! RUTH full build R3, OBD-II and the self-test over the SCP bus (ruth-full-build.md; the traces
//! are `research/05-hardware-io/ataff-definition/r3-obd-selftest.md` and `r3-obd-runs.md`): a
//! tester is a node on the machine's bus, its requests reach RUTH's own unmodified code through
//! the bus controller's receive queue, and RUTH answers.
//!
//! Nothing here writes the module's RAM, calibration or code, and no input is held. The fault
//! is a real one (the cam sensor's connector pulled), the key cycle is the key turned off and
//! on with the battery connected, and the checks read the bus as a scan tool does and RAM as a
//! datalogger does, waiting for the state they mean to test.
//!
//! Requests (SAE J1979 on J1850 PWM: type 0x61 to function 0x6A from tester 0xF1, answered on
//! function 0x6B; RUTH's node address 0x10 for the physical modes, FACT 0:496F) and RAM read
//! (FACT, r3-obd-selftest.md): the P0340 record 0x0918 (1:79DA + 0x18 = 0x0340), 0x0872 the
//! stored emission codes, 0x086D the on-demand codes, 0x138C the self-test status for the link
//! (1 idle, 2 running, 3 results ready), 0x13B0 the diagnostic executive's state (0x0B the
//! engine-off test), word 0x0176 engine speed x 4.

mod common;

use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

const P0340: u16 = 0x0340;
const P0340_RECORD: u16 = 0x0918;
const STORED_COUNT: u16 = 0x0872;
const ON_DEMAND_COUNT: u16 = 0x086D;
const TEST_STATUS: u16 = 0x138C;
const DIAG_STATE: u16 = 0x13B0;
const RPM_X4: u16 = 0x0176;
/// A record's low byte: the two-trip state (1 = failed in one key cycle) and the stored bit.
const RECORD_STATE: u16 = 0x000F;
const RECORD_STORED: u16 = 0x0020;

const OBD_REQUEST: u8 = 0x6A;
const OBD_RESPONSE: u8 = 0x6B;
const RUTH_NODE: u8 = 0x10;
const TESTER: u8 = 0xF5;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    u16::from(byte(s, a)) | u16::from(byte(s, a + 1)) << 8
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(120.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

/// Runs in 10 ms steps until `done` holds on two reads in a row; the seconds it took.
fn wait_for(s: &mut Session, max: f64, what: &str, done: impl Fn(&Session) -> bool) -> f64 {
    let mut seen = false;
    for n in 0..(max * 100.0) as u32 {
        if done(s) {
            if seen {
                return f64::from(n) / 100.0;
            }
            seen = true;
        } else {
            seen = false;
        }
        s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
    }
    panic!("{what}: not within {max} s");
}

/// The data of each frame RUTH sent the tester in `wait` seconds after `request`.
fn ask(s: &mut Session, request: Request, wait: f64) -> Vec<Vec<u8>> {
    let r = s.execute(Command::ScpRequest { request, wait_s: Some(wait) }).unwrap();
    let q = r.get("request").expect("request");
    assert_eq!(q.get("delivered").and_then(Value::as_bool), Some(true), "{r:?}");
    assert!(q.get("match").and_then(Value::as_f64).is_some(), "the bus controller passed the request: {r:?}");
    let Some(Value::List(frames)) = r.get("responses") else { panic!("{r:?}") };
    let bytes = |v: &Value| match v {
        Value::List(l) => l.iter().map(|b| b.as_f64().unwrap() as u8).collect::<Vec<u8>>(),
        _ => panic!("{v:?}"),
    };
    frames
        .iter()
        .map(|f| {
            // On the wire: the header, the module's address, the data and the checksum.
            let wire = bytes(f.get("wire").unwrap());
            let data = bytes(f.get("data").unwrap());
            assert_eq!((wire[2], &wire[3..wire.len() - 1]), (RUTH_NODE, &data[..]), "{wire:02X?}");
            assert_eq!(wire[wire.len() - 1], eec_emu::scp::crc(&wire[..wire.len() - 1]));
            data
        })
        .collect()
}

/// A functional OBD-II request as a scan tool sends it.
fn obd(s: &mut Session, data: &[u8]) -> Vec<Vec<u8>> {
    ask(s, Request { listen: vec![OBD_RESPONSE], ..Request::new(Target::Functional(OBD_REQUEST), data) }, 1.0)
}

/// A physical request to RUTH's node address.
fn physical(s: &mut Session, data: &[u8]) -> Vec<Vec<u8>> {
    ask(s, Request { source: TESTER, ..Request::new(Target::Physical(RUTH_NODE), data) }, 1.0)
}

/// The codes of a list answer: each frame is the mode's byte and up to three code words, high
/// byte first, zero filled (FACT 0:5925-0:59D0).
fn codes(frames: &[Vec<u8>], first: u8) -> Vec<u16> {
    let mut out = Vec::new();
    for f in frames {
        assert_eq!(f.first(), Some(&first), "{f:02X?}");
        out.extend(f[1..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from(c[0]) << 8 | u16::from(c[1])).filter(|&c| c != 0));
    }
    out
}

fn cam_sensor(s: &mut Session, open: bool) {
    s.execute(Command::Engine(EngineSettings { cam_open: Some(open), ..EngineSettings::default() })).unwrap();
}

/// A warm start with the cam sensor's connector pulled, run until RUTH holds P0340 as failed in
/// this key cycle; then the key off and on, and a second start until RUTH has stored it.
fn stored_cam_fault(s: &mut Session) {
    cam_sensor(s, true);
    routine(s, "engine-temp 88\nstart\nwait 5\n");
    wait_for(s, 90.0, "P0340 pending", |s| word(s, P0340_RECORD) & (RECORD_STATE | RECORD_STORED) == 1);
    assert_eq!(codes(&obd(s, &[0x07]), 0x47).iter().filter(|&&c| c == P0340).count(), 1, "mode 07 lists the pending code");
    assert!(!codes(&obd(s, &[0x03]), 0x43).contains(&P0340), "not stored in the first key cycle");
    // The engine stopped, the key off for three seconds (the module loses power and keeps its
    // keep-alive memory), on again, and the engine started with the sensor still disconnected.
    routine(s, "stop\nwait 3\nkey off\nwait 3\nkey on\nwait 3\nstart\nwait 5\n");
    wait_for(s, 90.0, "P0340 stored", |s| word(s, P0340_RECORD) & RECORD_STORED != 0);
}

///  repeated until RUTH's stored count stands across it; the reading and the count.
fn steady<T>(s: &mut Session, read: impl Fn(&mut Session) -> T) -> (T, u8) {
    for _ in 0..60 {
        let before = byte(s, STORED_COUNT);
        let got = read(s);
        if byte(s, STORED_COUNT) == before && byte(s, 0x1558) & 0x7F == before {
            return (got, before);
        }
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    }
    panic!("the stored count never stood");
}

#[test]
fn mode_01_gives_live_data_and_ignores_a_pid_it_does_not_have() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "engine-temp 88\nstart\nwait until closed-loop timeout 60\n");
    // PID 00: the PIDs supported, from RUTH's table 1:809F (run 2 of r3-obd-runs.md).
    assert_eq!(obd(&mut s, &[0x01, 0x00]), [vec![0x41, 0x00, 0xBF, 0x9F, 0xB1, 0x10]]);
    // PID 0C: engine speed x 4, against RUTH's own word and the plant's crankshaft.
    let before = word(&s, RPM_X4);
    let answer = obd(&mut s, &[0x01, 0x0C]);
    let after = word(&s, RPM_X4);
    let [f] = answer.as_slice() else { panic!("{answer:02X?}") };
    assert_eq!(f[..2], [0x41, 0x0C]);
    let got = u16::from(f[2]) << 8 | u16::from(f[3]);
    assert!(got.abs_diff(before) <= 200 && got.abs_diff(after) <= 200, "PID 0C {got} against {before}..{after}");
    let rpm = s.execute(Command::Engine(EngineSettings::default())).unwrap().get("rpm").and_then(Value::as_f64).unwrap();
    assert!((f64::from(got) / 4.0 - rpm).abs() < 60.0, "PID 0C {} rpm, the engine {rpm:.0} rpm", got / 4);
    // PID 0B is not in the table: a functional request for it gets no answer (0:4FD3).
    assert_eq!(obd(&mut s, &[0x01, 0x0B]), Vec::<Vec<u8>>::new());
}

#[test]
fn a_scan_tool_reads_the_stored_code_after_a_fault_and_a_key_cycle() {
    let Some(mut s) = ruth() else { return };
    stored_cam_fault(&mut s);
    // The other faults of this start store in the same seconds, each when its own test has
    // run: a reading counts when RUTH's count (and its PID 01 copy, 0x1558) is the same before
    // and after it.
    let (stored, count) = steady(&mut s, |s| codes(&obd(s, &[0x03]), 0x43));
    assert!(stored.contains(&P0340), "mode 03 lists P0340: {stored:04X?}");
    assert_eq!(stored.len(), usize::from(count), "as many codes as RUTH counts stored: {stored:04X?}");
    // The ledger's stored-code profile (R4: `[self_test]` records of 2 bytes, stored bit 0x20)
    // reads the same records as the scan tool's mode 03.
    let r = s.execute(Command::StoredCodes).unwrap();
    let Some(Value::List(l)) = r.get("codes") else { panic!("{r:?}") };
    let mut listed: Vec<String> = l.iter().filter_map(|c| c.get("code").and_then(Value::as_str).map(str::to_string)).collect();
    let mut want: Vec<String> = stored.iter().map(|&c| format!("{}{:04X}", ['P', 'C', 'B', 'U'][usize::from(c >> 14)], c & 0x3FFF)).collect();
    listed.sort();
    want.sort();
    assert_eq!(listed, want, "the session's stored codes against mode 03");
    assert!(!codes(&obd(&mut s, &[0x07]), 0x47).contains(&P0340), "a stored code is no longer pending");
    // PID 01: the count in bits 0-6 of the first byte (0x1558, 8:777F-8:7789).
    let (answer, count) = steady(&mut s, |s| obd(s, &[0x01, 0x01]));
    assert_eq!(answer.first().map(|f| (f[..2].to_vec(), f[2] & 0x7F)), Some((vec![0x41, 0x01], count)), "{answer:02X?}");
    // The physical mode 0x13 lists every code, answered to the tester that asked.
    assert!(codes(&physical(&mut s, &[0x13]), 0x53).contains(&P0340));
}

#[test]
fn mode_04_clears_the_stored_codes() {
    let Some(mut s) = ruth() else { return };
    stored_cam_fault(&mut s);
    assert!(byte(&s, STORED_COUNT) > 0);
    assert_eq!(obd(&mut s, &[0x04]), [vec![0x44]]);
    wait_for(&mut s, 2.0, "the records cleared", |s| byte(s, STORED_COUNT) == 0 && word(s, P0340_RECORD) & RECORD_STORED == 0);
    assert_eq!(obd(&mut s, &[0x03]), Vec::<Vec<u8>>::new(), "no stored code: mode 03 is not answered (0:4EF6)");
    assert_eq!(obd(&mut s, &[0x01, 0x01]).first().map(|f| f[2] & 0x7F), Some(0));
    // The sensor is still disconnected, so the fault comes back as failed in this key cycle.
    wait_for(&mut s, 90.0, "P0340 pending again", |s| word(s, P0340_RECORD) & (RECORD_STATE | RECORD_STORED) == 1);
    assert!(codes(&obd(&mut s, &[0x07]), 0x47).contains(&P0340));
    assert_eq!(byte(&s, STORED_COUNT), 0);
}

#[test]
fn the_engine_off_self_test_runs_and_returns_its_result() {
    let Some(mut s) = ruth() else { return };
    // Key on, engine off. Too early (0x138C is 0 for the first four seconds, 0:4A28) the start
    // is refused with code 22.
    routine(&mut s, "engine-temp 88\nwait 1\n");
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22]]);
    wait_for(&mut s, 10.0, "the self-test status idle", |s| byte(s, TEST_STATUS) == 1);
    assert_eq!(physical(&mut s, &[0x33, 0x81]), [vec![0x7F, 0x33, 0x81, 0x00, 0x00, 0x22]], "no results before a test");
    // Mode 0x31 routine 0x81 starts it: the executive's state 0x0B, and the status 2.
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x00]]);
    wait_for(&mut s, 2.0, "the test running", |s| byte(s, DIAG_STATE) == 0x0B && byte(s, TEST_STATUS) == 2);
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22]], "refused while one runs");
    // It ends by itself (13 s of output states after the memory test, r3-obd-selftest.md 5.2).
    let took = wait_for(&mut s, 40.0, "the results ready", |s| byte(s, TEST_STATUS) == 3);
    assert!((8.0..=20.0).contains(&took), "{took} s");
    assert_eq!(byte(&s, DIAG_STATE), 0);
    // Mode 0x33 gives the on-demand codes, as many as RUTH counted; a second read is refused.
    let n = usize::from(byte(&s, ON_DEMAND_COUNT));
    let result = physical(&mut s, &[0x33, 0x81]);
    let found = codes(&result, 0x73);
    assert_eq!(found.len(), n, "{result:02X?}");
    if n == 0 {
        assert_eq!(result.first().map(|f| f[..6].to_vec()), Some(vec![0x73, 0, 0, 0, 0, 0]), "a pass");
    }
    assert_eq!(physical(&mut s, &[0x33, 0x81]), [vec![0x7F, 0x33, 0x81, 0x00, 0x00, 0x22]]);
    assert_eq!(byte(&s, TEST_STATUS), 1);
}

#[test]
fn a_routine_scans_and_checks_the_answer() {
    let Some(mut s) = ruth() else { return };
    let r = s
        .execute(Command::Routine {
            source: RoutineSource::Text("tester F1 listen 6B\nwait 5\nscan functional 6A 01 1C\nwait 0.5\nexpect scan 41 1C 04\nscan functional 6A 01 0B\nwait 0.5\nexpect scan none\nexpect scan 41\n".into()),
            max_seconds: Some(30.0),
        })
        .unwrap();
    assert_eq!((r.get("passed").and_then(Value::as_f64), r.get("failed").and_then(Value::as_f64)), (Some(2.0), Some(1.0)), "{r:?}");
}
