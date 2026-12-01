//! EXIT (ABAR0, Scorpio Cosworth 2.9 24V, EEC-V): its trouble records, its keep-alive memory and
//! its diagnostic link on the SCP bus, as a scan tool and a datalogger see them. The traces are
//! `research/05-hardware-io/abar0-definition/r-obd.md`.
//!
//! Nothing here writes the module's RAM, calibration or code, and no input is held. The fault is
//! a real one (the cam sensor's connector pulled), the key cycle is the key turned off and on with
//! the battery connected, and the checks read the bus as a scan tool does and RAM as a datalogger
//! does, waiting for the state they mean to test.
//!
//! Addresses (FACT, r-obd.md): the P0340 record 0x0938 (table 1:5878 + 0x38 = 0x0340), 0x0820
//! the stored emission codes (mode 03 answers only while it is not 0, 1:7F4E), the KAM signatures
//! 0x0829 = AA, 0x0866 = C6, 0x0A4C = 75 (8:2724-8:2740) and the KAM-lost flag R58 bit 7.
//! EXIT's node is 0x10; it takes J1979 requests on function 0x6A and answers on 0x6B.

mod common;

use eec_emu::ledger::{Capability, Registry};
use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};
use std::sync::Arc;

const KEY: &str = "v4-7e0aa9cc7544d2ae";
const P0340: u16 = 0x0340;
const P0340_RECORD: u16 = 0x0938;
const STORED_COUNT: u16 = 0x0820;
const KAM_LOST: u16 = 0x0058;
/// A record's low byte: the two-trip state (1 = failed in one key cycle) and the stored bit.
const RECORD_STATE: u16 = 0x000F;
const RECORD_STORED: u16 = 0x0020;

const OBD_REQUEST: u8 = 0x6A;
const OBD_RESPONSE: u8 = 0x6B;
const NODE: u8 = 0x10;
const TESTER: u8 = 0xF5;

/// The ledgers: the repository's, or a folder `EXIT_OBD_LEDGERS` names (to check entries before
/// they are merged).
fn registry() -> Arc<Registry> {
    match std::env::var_os("EXIT_OBD_LEDGERS") {
        Some(dir) => Registry::load_dir(std::path::Path::new(&dir)).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>())),
        None => common::library().clone(),
    }
}

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(registry());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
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

/// The data of each frame EXIT sent the tester in `wait` seconds after `request`.
fn ask(s: &mut Session, request: Request, wait: f64) -> Vec<Vec<u8>> {
    let r = s.execute(Command::ScpRequest { request, wait_s: Some(wait) }).unwrap();
    let q = r.get("request").expect("request");
    assert_eq!(q.get("delivered").and_then(Value::as_bool), Some(true), "{r:?}");
    let Some(Value::List(frames)) = r.get("responses") else { panic!("{r:?}") };
    let bytes = |v: &Value| match v {
        Value::List(l) => l.iter().map(|b| b.as_f64().unwrap() as u8).collect::<Vec<u8>>(),
        _ => panic!("{v:?}"),
    };
    frames
        .iter()
        .map(|f| {
            let wire = bytes(f.get("wire").unwrap());
            let data = bytes(f.get("data").unwrap());
            assert_eq!((wire[2], &wire[3..wire.len() - 1]), (NODE, &data[..]), "{wire:02X?}");
            assert_eq!(wire[wire.len() - 1], eec_emu::scp::crc(&wire[..wire.len() - 1]));
            data
        })
        .collect()
}

/// A functional OBD-II request as a scan tool sends it.
fn obd(s: &mut Session, data: &[u8]) -> Vec<Vec<u8>> {
    ask(s, Request { listen: vec![OBD_RESPONSE], ..Request::new(Target::Functional(OBD_REQUEST), data) }, 1.0)
}

/// A physical request to EXIT's node address.
fn physical(s: &mut Session, data: &[u8]) -> Vec<Vec<u8>> {
    ask(s, Request { source: TESTER, ..Request::new(Target::Physical(NODE), data) }, 1.0)
}

/// The codes of a list answer: the mode's byte and up to three code words, high byte first.
fn codes(frames: &[Vec<u8>], first: u8) -> Vec<u16> {
    let mut out = Vec::new();
    for f in frames {
        assert_eq!(f.first(), Some(&first), "{f:02X?}");
        out.extend(f[1..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from(c[0]) << 8 | u16::from(c[1])).filter(|&c| c != 0));
    }
    out
}

fn name(c: u16) -> String {
    format!("{}{:04X}", ['P', 'C', 'B', 'U'][usize::from(c >> 14)], c & 0x3FFF)
}

/// The session's stored codes (the ledger's `[self_test]`), as names.
fn session_stored(s: &mut Session) -> Vec<String> {
    let r = s.execute(Command::StoredCodes).unwrap();
    let Some(Value::List(l)) = r.get("codes") else { panic!("{r:?}") };
    let mut v: Vec<String> = l.iter().filter_map(|c| c.get("code").and_then(Value::as_str).map(str::to_string)).collect();
    v.sort();
    v
}

fn cam_sensor(s: &mut Session, open: bool) {
    s.execute(Command::Engine(EngineSettings { cam_open: Some(open), ..EngineSettings::default() })).unwrap();
}

/// The key off for three seconds with the battery connected, and on again.
fn key_cycle(s: &mut Session) {
    routine(s, "stop\nwait 3\nkey off\nwait 3\nkey on\nwait 3\n");
}

#[test]
fn the_profile_declares_the_link_the_records_and_the_kam() {
    if common::required("ABAR0/roms/EXIT.bin").is_none() {
        return;
    }
    let reg = registry();
    let l = reg.by_key(KEY.parse().unwrap()).expect("EXIT's ledger");
    for c in [Capability::Obd, Capability::Scan, Capability::KeyCycle] {
        assert!(l.profile.has(c), "{c:?}");
    }
    let kam = &l.profile.key_cycle.as_ref().expect("key cycle profile").kam;
    // The records and the three signature bytes are kept; the boot's clear lists are not.
    for a in [0x0900, 0x0A4B, 0x0829, 0x0866, 0x0A4C, 0x071A, 0x073C] {
        assert!(kam.contains(a), "0x{a:04X}");
    }
    for a in [0x0700, 0x0714, 0x071E, 0x0740, 0x0743, 0x1000] {
        assert!(!kam.contains(a), "0x{a:04X} is cleared at boot");
    }
}

/// The cam sensor's connector pulled: P0340 is pending in the first key cycle, survives the key
/// cycle in the keep-alive memory, and is stored in the second; the scan tool's mode 03 and the
/// session's stored codes agree, physical mode 0x13 lists it, and mode 04 clears it.
#[test]
fn a_cam_fault_is_stored_over_two_key_cycles_and_cleared_by_mode_04() {
    let Some(mut s) = exit() else { return };
    cam_sensor(&mut s, true);
    routine(&mut s, "ambient 20\nengine-temp 88\nstart\nwait 5\n");
    wait_for(&mut s, 90.0, "P0340 pending", |s| word(s, P0340_RECORD) & (RECORD_STATE | RECORD_STORED) == 1);
    assert_eq!(byte(&s, STORED_COUNT), 0);
    assert_eq!(obd(&mut s, &[0x03]), Vec::<Vec<u8>>::new(), "no stored code: mode 03 is not answered (1:7F4E)");
    assert!(session_stored(&mut s).is_empty());
    assert!(codes(&physical(&mut s, &[0x13]), 0x53).contains(&P0340), "mode 0x13 lists a pending code");

    key_cycle(&mut s);
    assert_eq!(byte(&s, KAM_LOST) & 0x80, 0, "the signatures held: the KAM was kept");
    assert_eq!((byte(&s, 0x0829), byte(&s, 0x0866), byte(&s, 0x0A4C)), (0xAA, 0xC6, 0x75));
    assert_eq!(word(&s, P0340_RECORD) & RECORD_STATE, 1, "the first trip is remembered");

    routine(&mut s, "start\nwait 5\n");
    wait_for(&mut s, 90.0, "P0340 stored", |s| word(s, P0340_RECORD) & RECORD_STORED != 0);
    // A reading counts when the stored count stands across it.
    let (stored, count) = (0..60)
        .find_map(|_| {
            let before = byte(&s, STORED_COUNT);
            let got = codes(&obd(&mut s, &[0x03]), 0x43);
            (byte(&s, STORED_COUNT) == before).then_some((got, before))
        })
        .expect("the stored count never stood");
    assert!(stored.contains(&P0340), "mode 03: {stored:04X?}");
    assert_eq!(stored.len(), usize::from(count), "as many as EXIT counts: {stored:04X?}");
    let mut want: Vec<String> = stored.iter().map(|&c| name(c)).collect();
    want.sort();
    assert_eq!(session_stored(&mut s), want, "the session's stored codes against mode 03");
    // PID 01: the stored count in bits 0-6 of byte A; the lamp bit stays clear, this
    // calibration's lamp mode byte 1:577A being 00 (8:784B-8:7853).
    // The PID block is built by a background task, so wait for it to carry the count.
    let mut tries = 0;
    loop {
        let pid1 = obd(&mut s, &[0x01, 0x01]);
        assert_eq!(pid1.first().map(|f| f[..2].to_vec()), Some(vec![0x41, 0x01]), "{pid1:02X?}");
        if pid1[0][2] == byte(&s, STORED_COUNT) {
            break;
        }
        tries += 1;
        assert!(tries < 30, "PID 01 byte A {:02X} against the count {}", pid1[0][2], byte(&s, STORED_COUNT));
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    }

    // The fault stays stored across a further key cycle.
    key_cycle(&mut s);
    assert_ne!(word(&s, P0340_RECORD) & RECORD_STORED, 0);
    assert!(session_stored(&mut s).contains(&"P0340".to_string()));

    assert_eq!(obd(&mut s, &[0x04]), [vec![0x44]]);
    wait_for(&mut s, 2.0, "the records cleared", |s| byte(s, STORED_COUNT) == 0 && word(s, P0340_RECORD) & RECORD_STORED == 0);
    assert_eq!(obd(&mut s, &[0x03]), Vec::<Vec<u8>>::new());
    assert!(session_stored(&mut s).is_empty());
}

/// Mode 01 answers the PIDs of EXIT's table 1:5E06 with the engine's own values, but its PID 00
/// map announces none.
#[test]
fn mode_01_answers_live_pids_but_announces_none() {
    let Some(mut s) = exit() else { return };
    routine(&mut s, "ambient 20\nengine-temp 88\nstart\nwait 15\n");
    assert_eq!(obd(&mut s, &[0x01, 0x00]), [vec![0x41, 0x00, 0, 0, 0, 0]]);
    let rpm = |s: &mut Session| s.execute(Command::Engine(EngineSettings::default())).unwrap().get("rpm").and_then(Value::as_f64).unwrap();
    let before = rpm(&mut s);
    let a = obd(&mut s, &[0x01, 0x0C]);
    let after = rpm(&mut s);
    let [f] = a.as_slice() else { panic!("{a:02X?}") };
    assert_eq!(f[..2], [0x41, 0x0C]);
    let got = f64::from(u16::from(f[2]) << 8 | u16::from(f[3])) / 4.0;
    assert!(got > before.min(after) - 80.0 && got < before.max(after) + 80.0, "PID 0C {got} rpm, the engine {before:.0}..{after:.0}");
    // PID 05: the coolant in degrees C + 40, against the plant's.
    let ect = s.execute(Command::Engine(EngineSettings::default())).unwrap().get("ect_c").and_then(Value::as_f64).unwrap();
    let a = obd(&mut s, &[0x01, 0x05]);
    assert_eq!(a.first().map(|f| f[..2].to_vec()), Some(vec![0x41, 0x05]), "{a:02X?}");
    assert!((f64::from(a[0][2]) - 40.0 - ect).abs() <= 3.0, "PID 05 {} against {ect:.1} C", a[0][2]);
    // PID 0B is not in the table: no answer.
    assert_eq!(obd(&mut s, &[0x01, 0x0B]), Vec::<Vec<u8>>::new());
    // The engine-off self-test is refused while the engine runs.
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22]]);
    // Modes 06 to 09 have no branch in the dispatch 1:7F16.
    for m in [0x06, 0x07, 0x08, 0x09] {
        assert_eq!(obd(&mut s, &[m, 0x00]), Vec::<Vec<u8>>::new(), "mode {m:02X}");
    }
}

/// The engine-off self-test over the bus: refused in the first second after key-on, accepted engine off, its on-demand codes once ready, and a second read refused.
#[test]
fn the_engine_off_self_test_runs_over_the_bus() {
    let Some(mut s) = exit() else { return };
    routine(&mut s, "ambient 20\nengine-temp 88\nwait 0.5\n");
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x22]], "too soon after key-on");
    s.execute(Command::Run(RunLength::Seconds(5.0))).unwrap();
    assert_eq!(physical(&mut s, &[0x33, 0x81]), [vec![0x7F, 0x33, 0x81, 0x00, 0x00, 0x22]], "no results before a test");
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x00]]);
    let mut waited = 0;
    let found = loop {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        waited += 1;
        let r = physical(&mut s, &[0x33, 0x81]);
        if r.first().is_some_and(|f| f[0] == 0x73) {
            break codes(&r, 0x73);
        }
        assert_eq!(r, [vec![0x7F, 0x33, 0x81, 0x00, 0x00, 0x22]]);
        assert!(waited < 60, "no results in 60 s");
    };
    assert!((10..=40).contains(&waited), "{waited} s");
    // The plant has no oil-pressure, heater or transmission hardware behind these pins, so the
    // test reports them; the KAM was initialised at this first power-up (P0603).
    assert!(!found.is_empty() && found.contains(&0x0603), "{found:04X?}");
    assert_eq!(physical(&mut s, &[0x33, 0x81]), [vec![0x7F, 0x33, 0x81, 0x00, 0x00, 0x22]], "a second read is refused");
}

/// The engine-off self-test's codes over the bus, once ready, with the driver's A/C switch on or
/// off throughout.
fn self_test_codes(ac: bool) -> Option<Vec<u16>> {
    let mut s = exit()?;
    routine(&mut s, "ambient 20\nengine-temp 88\nwait 0.5\n");
    s.execute(Command::Engine(EngineSettings { ac: Some(ac), ..EngineSettings::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(5.0))).unwrap();
    assert_eq!(byte(&s, 0x00E8) & 0x04 != 0, ac, "Re8 bit 2 follows the A/C switch");
    assert_eq!(physical(&mut s, &[0x31, 0x81]), [vec![0x7F, 0x31, 0x81, 0x00, 0x00, 0x00]]);
    for _ in 0..60 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let r = physical(&mut s, &[0x33, 0x81]);
        if r.first().is_some_and(|f| f[0] == 0x73) {
            return Some(codes(&r, 0x73));
        }
    }
    panic!("no self-test results in 60 s");
}

/// The A/C left on through the engine-off self-test: the A/C request (LSI B bit 4, Re8 bit 2)
/// active for longer than 1:572F (5 s) reports P1464 (trace/p13.md section 11); with it off the
/// test does not.
#[test]
fn the_ac_on_through_the_self_test_reports_p1464() {
    let Some(on) = self_test_codes(true) else { return };
    assert!(on.contains(&0x1464), "A/C on: {:?}", on.iter().map(|&c| name(c)).collect::<Vec<_>>());
    let off = self_test_codes(false).unwrap();
    assert!(!off.contains(&0x1464), "A/C off: {:?}", off.iter().map(|&c| name(c)).collect::<Vec<_>>());
}

/// Every code of EXIT's table is described by its families but these, which neither the Ford nor
/// the SAE file holds (r-obd.md section 7): the gaps to close or to add to
/// `tests/code_descriptions.rs`.
#[test]
fn the_codes_with_no_description_are_these() {
    let Some(s) = exit() else { return };
    assert!(s.code_file_errors().is_empty(), "{:?}", s.code_file_errors());
    let table = s.code_table().expect("EXIT's code table");
    // The session takes the first 98 entries, the records mode 03 lists ([self_test] stored_count).
    assert_eq!(table.len(), 98);
    let mut bare: Vec<String> = table.iter().map(|c| c.code.clone()).filter(|c| s.code_text(c).is_none()).collect();
    bare.sort();
    let mut want: Vec<String> =
        ["P0746", "P0760", "P0761", "P0765", "P1364", "P1366", "P1367", "P1368", "P1403"].iter().map(|c| c.to_string()).collect();
    want.sort();
    assert_eq!(bare, want);
}
