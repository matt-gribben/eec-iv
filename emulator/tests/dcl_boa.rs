//! The DCL link of the BOA strategy images, 1GAA (GTAS4) and BABY (7af4e252), through the session
//! (docs/plans/dcl.md; the profile: research/05-hardware-io/boa-definition/fragments/p7-dcl.toml
//! and p7-dcl-baby.toml, the trace and the runs: p7-dcl.notes.md and runs/dcl/).
//!
//! Both images carry X1L's 19200-baud DCL code at moved addresses (1GAA's external interrupt
//! 0x4C6D-0x4E3F, its command table 0x51B1; BABY's the same code + 0xDE), with a code list of
//! 16-bit words and a code generator, as ZA0's. These tests prove the profile the ledgers declare
//! as a tester would use it: the handshake and frames, status, codes (26), PIDs against the RAM
//! they name, KOEO and KOER over DCL at every rate, the restart once command 25 stops, the clear
//! (02) after a real wire fault, the pause (80) and its ways back, and the scan tool on the link.
//!
//! They need the `dcl` capability and the `[dcl]`, `[dcl.commands]`, `[dcl.error_bits]` and
//! `[dcl.pids]` sections in research/09-calibrations/GTAS4/ledger.toml and
//! research/09-calibrations/7af4e252/ledger.toml (the fragments merged), and the ledgers' `faults`,
//! `obd` and `engine` capabilities already there.
//!
//! Nothing writes the module's RAM, calibration or code. The only inputs set are what a bench or a
//! car gives: the self-test line grounded and released, a coolant sensor wire open and mended, the
//! key turned, the engine plant warm at idle in Park.

mod common;

use eec_emu::faults::{parse_spec, Clear};
use eec_emu::obd::Reading;
use eec_emu::power::KeyPosition;
use eec_emu::session::{CodeClass, Command, LinkKind, PlantKind, RoutineSource, RunLength, ScanError, ScanOp, ScanRefusal, ScanRequest, ScanResult, ScanState, SelfTestKind, Session, Value};

const GAA: &str = "GTAS4/roms/1GAA.bin";
const BABY: &str = "7af4e252/roms/BABY.bin";

struct Image {
    path: &'static str,
    /// Command 03's handler, from the command table (1GAA 0x51B1, BABY 0x528F).
    handler_03: &'static str,
}

const IMAGES: [Image; 2] = [Image { path: GAA, handler_03: "0x50A1" }, Image { path: BABY, handler_03: "0x517F" }];

/// The four CART rates.
const RATES: [u32; 4] = [19200, 9600, 4800, 2400];

/// KOEO on the bare bench (every input at its power-on value, the self-test line open): the list
/// the module builds at 0x0382 (runs/dcl/koeo, as GTAS4's koeo_sti_only plus 576, the driver
/// switch the step at 0x3B0B asks for).
const KOEO_BARE: [i64; 12] = [159, 121, 335, 522, 539, 226, 565, 556, 558, 629, 566, 576];
/// KOER on the engine plant warm at idle in Park, nobody touching the car (runs/dcl/koer).
const KOER_IDLE: [i64; 2] = [538, 536];
/// The self-test step at the code output (code_output): KOEO step 0xA, KOER step 0x16.
const KOEO_OUTPUT_STEP: i64 = 0xA;
const KOER_OUTPUT_STEP: i64 = 0x16;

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

#[track_caller]
fn refused(s: &mut Session, c: Command) -> String {
    let what = format!("{c:?}");
    match s.execute(c) {
        Ok(v) => panic!("{what}: answered {v:?}"),
        Err(e) => e,
    }
}

fn run(s: &mut Session, secs: f64) {
    ok(s, Command::Run(RunLength::Seconds(secs)));
}

fn int(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}

fn str_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_list).unwrap_or_else(|| panic!("{k} in {v:?}"))
}

fn codes(v: &Value, k: &str) -> Vec<i64> {
    list(v, k).iter().map(|c| int(c, "number").unwrap()).collect()
}

fn peek(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn link_mode(s: &mut Session) -> Option<String> {
    let d = ok(s, Command::Info).get("dcl").cloned().unwrap();
    str_of(&d, "mode").map(str::to_string)
}

fn koeo(max_blocks: Option<usize>) -> Command {
    Command::DclKoeo { max_blocks, numberless: None }
}

/// Load, attach, run 2 s, handshake (19200), and change to `rate`.
fn connected_at(path: &str, rate: u32) -> Option<Session> {
    let mut s = session(path)?;
    ok(&mut s, Command::DclAttach);
    run(&mut s, 2.0);
    let h = ok(&mut s, Command::DclHandshake);
    assert_eq!((str_of(&h, "outcome"), int(&h, "echo"), int(&h, "baud"), int(&h, "design_baud")), (Some("ok"), Some(1), Some(19200), Some(19200)), "{path}: {h:?}");
    if rate != 19200 {
        let b = ok(&mut s, Command::DclBaud { baud: rate });
        assert_eq!((str_of(&b, "outcome"), int(&b, "baud")), (Some("ok"), Some(rate as i64)), "{path}: {b:?}");
    }
    Some(s)
}

/// The engine plant warm at idle in Park (the host on the wire from power-on).
fn warm_idle(s: &mut Session) {
    ok(s, Command::Plant(PlantKind::Engine));
    ok(s, Command::DclAttach);
    let r = ok(s, Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 30\n".into()), max_seconds: Some(60.0) });
    assert_eq!(str_of(&r, "status"), Some("finished"), "{r:?}");
}

/// A warm idle with the coolant sensor's wire open for 60 s, the wire mended, then a key cycle
/// (Keep-Alive Memory kept, so the code survives and the power-up's KAM code does not come).
fn stored_ect_code(s: &mut Session) {
    warm_idle(s);
    ok(s, Command::FaultAdd { spec: parse_spec("ect open").unwrap() });
    run(s, 60.0);
    ok(s, Command::FaultClear { which: Clear::All });
    run(s, 5.0);
    ok(s, Command::Key { position: KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None });
    run(s, 2.0);
    ok(s, Command::Key { position: KeyPosition::On, hold_s: None, hold: false, release: false, until: false, max_s: None });
    run(s, 3.0);
}

fn stored(s: &mut Session) -> Vec<String> {
    let r = ok(s, Command::StoredCodes);
    list(&r, "codes").iter().map(|c| str_of(c, "code").unwrap().to_string()).collect()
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

fn ask(s: &mut Session, req: ScanRequest) -> ScanResult {
    s.scan_start(req.clone()).unwrap_or_else(|e| panic!("{req:?}: {e}"));
    match finish(s) {
        ScanState::Done(r) => r,
        st => panic!("{req:?}: {st:?}"),
    }
}

/// The handshake, a status command, the code read and PIDs against the RAM each names, on both
/// images. At a first power-up the model's Keep-Alive Memory fails its check (1GAA `0x479A` sets
/// Rdb bit 6), and the code generator then sends 512 alone (`0x25F2-0x2603`).
#[test]
fn handshake_status_codes_and_pids() {
    for im in &IMAGES {
        let what = im.path;
        let Some(mut s) = connected_at(im.path, 19200) else { return };
        let c = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
        assert_eq!((str_of(&c, "outcome"), str_of(&c, "handler")), (Some("ok"), Some(im.handler_03)), "{what}: {c:?}");
        assert_eq!((int(&c, "received_echo"), int(&c, "executing_echo")), (Some(3), Some(3)), "{what}");

        let f = ok(&mut s, Command::DclFaults);
        assert_eq!(codes(&f, "codes"), [512], "{what}: {f:?}");
        assert_eq!(peek(&s, 0x00DB) & 0x40, 0x40, "{what}: Rdb bit 6, the KAM fault");

        // Every value read equals its RAM (the inputs are steady with the engine stopped). One
        // row is stored for every frame, so each of the 16 frames sends the ten PIDs.
        let p = ok(&mut s, Command::DclPids { rows: vec![vec![1, 3, 5, 6, 9, 11, 13, 15, 16, 17]] });
        let values = list(&p, "values");
        assert_eq!(values.len(), 16 * 10, "{what}: {p:?}");
        for v in values {
            let e = v.get("entry").unwrap();
            let addr = u16::from_str_radix(str_of(e, "addr").unwrap().trim_start_matches("0x"), 16).unwrap();
            let shift = int(e, "shift").unwrap();
            let ram = if str_of(e, "width") == Some("word") { u16::from(peek(&s, addr)) | u16::from(peek(&s, addr + 1)) << 8 } else { u16::from(peek(&s, addr)) };
            assert_eq!(int(v, "raw"), Some(i64::from((ram >> shift) & 0xFFF)), "{what}: {v:?}");
        }
        // Named and scaled through the profile: coolant from its byte (2 degF a count, signed).
        let ect = values.iter().find(|v| int(v, "pid") == Some(16)).unwrap();
        assert_eq!(str_of(ect, "unit"), Some("degF"));
        assert_eq!(ect.get("value").and_then(Value::as_f64), Some(2.0 * f64::from(peek(&s, 0x00AB) as i8)), "{what}");
    }
}

/// KOEO over DCL at every rate: command 25 in every block until the list comes whole, equal to
/// the list the module keeps at 0x0382, with the self-test at its code-output step. Once 25 stops
/// the module re-initialises its link (the CART back in UART mode) and blocks KOEO until a
/// power-on (koeo_release "restart"; test flags bit 4).
#[test]
fn koeo_at_every_rate() {
    std::thread::scope(|sc| {
        for im in &IMAGES {
            for rate in RATES {
                sc.spawn(move || {
                    let what = format!("{} KOEO at {rate}", im.path);
                    let Some(mut s) = connected_at(im.path, rate) else { return };
                    let k = ok(&mut s, koeo(Some(600)));
                    assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), k.get("accepted")), (Some("ok"), Some("koeo"), Some(&Value::Bool(true))), "{what}: {k:?}");
                    assert_eq!(codes(&k, "codes"), KOEO_BARE, "{what}");
                    assert_eq!(codes(&k, "ram_list"), KOEO_BARE, "{what}");
                    assert_eq!(str_of(&k, "release"), Some("restart"), "{what}");
                    let t = k.get("self_test").unwrap();
                    assert_eq!((t.get("koeo_running"), int(t, "test_index")), (Some(&Value::Bool(true)), Some(KOEO_OUTPUT_STEP)), "{what}");
                    if rate == 19200 {
                        run(&mut s, 3.0);
                        assert_eq!(link_mode(&mut s).as_deref(), Some("uart"), "{what}: re-initialised");
                        ok(&mut s, Command::DclHandshake);
                        assert_eq!(peek(&s, 0x002A) & 0x10, 0x10, "{what}: KOEO blocked");
                        let e = refused(&mut s, koeo(None));
                        assert!(e.contains("bit 4 set (KOEO blocked until a power-on"), "{what}: {e}");
                    }
                });
            }
        }
    });
}

/// KOER over DCL at every rate, on the engine plant warm at idle in Park: the flags predict KOER
/// (engine flags 0x00E2 bits 7 and 2 clear) and the list comes at the code-output step, equal to
/// the list in RAM.
#[test]
fn koer_at_every_rate() {
    std::thread::scope(|sc| {
        for im in &IMAGES {
            for rate in RATES {
                sc.spawn(move || {
                    let what = format!("{} KOER at {rate}", im.path);
                    let Some(mut s) = session(im.path) else { return };
                    warm_idle(&mut s);
                    assert_eq!(peek(&s, 0x00E2) & 0x84, 0, "{what}: running above the KOER speed");
                    ok(&mut s, Command::DclHandshake);
                    if rate != 19200 {
                        ok(&mut s, Command::DclBaud { baud: rate });
                    }
                    let k = ok(&mut s, koeo(Some(2000)));
                    assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), k.get("accepted")), (Some("ok"), Some("koer"), Some(&Value::Bool(true))), "{what}: {k:?}");
                    assert_eq!(codes(&k, "codes"), KOER_IDLE, "{what}");
                    assert_eq!(codes(&k, "ram_list"), KOER_IDLE, "{what}");
                    let t = k.get("self_test").unwrap();
                    assert_eq!((t.get("koer_running"), int(t, "test_index")), (Some(&Value::Bool(true)), Some(KOER_OUTPUT_STEP)), "{what}");
                });
            }
        }
    });
}

/// A real fault read and cleared over DCL: the coolant sensor's wire open at idle stores 118
/// (entry 3 of the code table, bit 3 of 0x0724); after a key cycle command 26 sends it, equal to
/// the codes in RAM. Command 02 (the profile's clear) zeroes 0x0724-0x072D, and 26 then sends
/// the generator's pass code 111.
#[test]
fn a_stored_code_read_and_cleared() {
    for im in &IMAGES {
        let what = im.path;
        let Some(mut s) = session(im.path) else { return };
        stored_ect_code(&mut s);
        assert_eq!(stored(&mut s), ["118"], "{what}");
        ok(&mut s, Command::DclHandshake);
        let f = ok(&mut s, Command::DclFaults);
        assert_eq!(codes(&f, "codes"), [118], "{what}: {f:?}");
        let c = ok(&mut s, Command::DclCommand { code: 0x02, nibble: 1, param: 0 });
        assert_eq!((str_of(&c, "outcome"), int(&c, "executing_echo")), (Some("ok"), Some(2)), "{what}: {c:?}");
        assert!((0x0724..0x072E).all(|a| peek(&s, a) == 0), "{what}: the stored-code bits cleared");
        let f = ok(&mut s, Command::DclFaults);
        assert_eq!(codes(&f, "codes"), [111], "{what}: {f:?}");
        assert!(stored(&mut s).is_empty(), "{what}");
    }
}

/// The scan tool on the DCL link: it offers live data, codes, clear and the self-test; connects
/// with the handshake; reads PIDs named and scaled by the profile, the stored code with its
/// description, clears it with command 02; and runs KOEO over the link (here at 9600, where 1GAA's
/// KOEO list comes within the job's block bound: see the notes' blockers for 19200).
#[test]
fn the_scan_tool_on_the_dcl_link() {
    for im in &IMAGES {
        let what = im.path;
        let Some(mut s) = session(im.path) else { return };
        stored_ect_code(&mut s);
        let links = ok(&mut s, Command::ScanLinks);
        let dcl = list(&links, "links").iter().find(|l| str_of(l, "link") == Some("dcl")).unwrap_or_else(|| panic!("{what}: {links:?}"));
        let ops = dcl.get("ops").unwrap();
        for op in ["connect", "live", "codes", "clear", "self_test"] {
            assert_eq!(ops.get(op), Some(&Value::Bool(true)), "{what}: {op}");
        }
        assert!(matches!(ask(&mut s, ScanRequest::Connect(LinkKind::Dcl)), ScanResult::Connected(st) if st.kind == LinkKind::Dcl && st.baud == Some(19200)), "{what}");

        let ScanResult::Live { values, unanswered } = ask(&mut s, ScanRequest::Live { pids: vec![1, 16, 17], repeat: false }) else { panic!("{what}") };
        assert!(unanswered.is_empty(), "{what}: {unanswered:?}");
        let ect = values.iter().find(|v| v.pid == 16).unwrap();
        let Some(Reading::Value { value: Some(degf), unit, .. }) = ect.readings.first() else { panic!("{what}: {ect:?}") };
        assert_eq!(&**unit, "degF", "{what}");
        assert!((150.0..=230.0).contains(degf), "{what}: a warm engine's coolant, {degf} degF");

        let ScanResult::Codes(c) = ask(&mut s, ScanRequest::Codes(CodeClass::Stored)) else { panic!("{what}") };
        assert_eq!(c.iter().map(|c| c.code.as_str()).collect::<Vec<_>>(), ["118"], "{what}");
        assert!(c[0].text.is_some(), "{what}: described");
        assert_eq!(ask(&mut s, ScanRequest::Clear), ScanResult::Cleared, "{what}");
        let ScanResult::Codes(c) = ask(&mut s, ScanRequest::Codes(CodeClass::Stored)) else { panic!("{what}") };
        assert_eq!(c.iter().map(|c| c.code.as_str()).collect::<Vec<_>>(), ["111"], "{what}");
        assert_eq!(s.scan_start(ScanRequest::FreezeFrame), Err(ScanError::NotOffered(ScanOp::FreezeFrame, ScanRefusal::NoFreezeFrame)), "{what}");
        ask(&mut s, ScanRequest::Disconnect);

        // KOEO through the tool, the link moved to 9600 after a power-on (the engine stopped).
        ok(&mut s, Command::Key { position: KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None });
        run(&mut s, 2.0);
        ok(&mut s, Command::Key { position: KeyPosition::On, hold_s: None, hold: false, release: false, until: false, max_s: None });
        run(&mut s, 3.0);
        ok(&mut s, Command::DclAttach);
        ok(&mut s, Command::DclHandshake);
        ok(&mut s, Command::DclBaud { baud: 9600 });
        assert!(matches!(ask(&mut s, ScanRequest::Connect(LinkKind::Dcl)), ScanResult::Connected(st) if st.baud == Some(9600)), "{what}");
        let ScanResult::SelfTest { codes } = ask(&mut s, ScanRequest::SelfTest(SelfTestKind::Koeo)) else { panic!("{what}") };
        assert!(!codes.is_empty(), "{what}: a KOEO list");
        assert!((0x0382..0x03AA).step_by(2).take(codes.len()).zip(&codes).all(|(a, c)| c.raw == u16::from(peek(&s, a)) | u16::from(peek(&s, a + 1)) << 8), "{what}: the list in RAM, {codes:?}");
    }
}

/// Command 80 pauses the link (CCR 0x40); the self-test line brings it back through the KOEO it
/// starts (grounded, then released: the module re-initialises), and after that KOEO has ended only
/// a power-on does (profile `pause`).
#[test]
fn pause_and_the_ways_back() {
    for im in &IMAGES {
        let what = im.path;
        let Some(mut s) = connected_at(im.path, 19200) else { return };
        let p = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        assert_eq!(str_of(&p, "outcome"), Some("paused"), "{what}: {p:?}");
        assert!(str_of(&p, "message").unwrap().contains("the self-test line requested and released"), "{what}: {p:?}");
        run(&mut s, 2.0);
        ok(&mut s, Command::SetHsi { pins: 0xF7 });
        run(&mut s, 2.0);
        ok(&mut s, Command::SetHsi { pins: 0xFF });
        run(&mut s, 3.0);
        assert_eq!(link_mode(&mut s).as_deref(), Some("uart"), "{what}");
        ok(&mut s, Command::DclHandshake);
        let p = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        assert!(str_of(&p, "message").unwrap().contains("bit 4 set (KOEO blocked until a power-on"), "{what}: {p:?}");
        ok(&mut s, Command::Reset);
        run(&mut s, 2.0);
        let h = ok(&mut s, Command::DclHandshake);
        assert_eq!(str_of(&h, "outcome"), Some("ok"), "{what}: {h:?}");
    }
}
