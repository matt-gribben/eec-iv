//! Connect as a real tool (scan-tool plan SC2): the tool plugs into a running module and out
//! again, and the module runs on undisturbed (no reset, no power-on, the engine still idling);
//! a tester left silent is timed out by the strategy's own limit; the board carries the DCL
//! chip from the load; a key-off ends a request; the bus chip's frame times stay true across a
//! key-off.
//!
//! Nothing here writes the module's RAM, calibration or code, and no input is held. RUTH's
//! tester session (FACT, `r3-obd-runs.md` run 10; ATAFF ledger `ram.tester_present`,
//! `scalar.tester_timeout`): mode 0x3F sets R78 bit 0 (0:572B), and the strategy clears it 48
//! eighths of a second (6 s) after the last one (0:4A08-0:4A12).

mod common;

use eec_emu::power::KeyPosition;
use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, EndReason, LinkKind, PlantKind, RawReply, RawRequest, RoutineSource, RunLength, ScanError, ScanRequest, ScanResult, ScanState, Session, Value};

const RUTH: &str = "ATAFF/roms/RUTH.bin";
const X1L: &str = "b35a6967/roms/X1L.bin";
const ZA0: &str = "CBAZA/roms/ZA0.BIN";
const A9L: &str = "GUFB/roms/A9L.bin";
const RUTH_NODE: u8 = 0x10;
const TESTER: u8 = 0xF5;
const TESTER_PRESENT: u16 = 0x0078;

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

/// Runs in 10 ms steps until the job ends.
fn finish(s: &mut Session) -> ScanState {
    for _ in 0..10_000 {
        match s.scan_state() {
            ScanState::Busy { .. } => run(s, 0.01),
            st => return st,
        }
    }
    panic!("the job did not end");
}

fn key(s: &mut Session, position: KeyPosition) {
    ok(s, Command::Key { position, hold_s: None, hold: false, release: false, until: false, max_s: None });
}

/// RUTH started from the key on its engine and idling.
fn ruth_idling() -> Option<Session> {
    let mut s = session(RUTH)?;
    ok(&mut s, Command::Plant(PlantKind::Engine));
    let r = ok(&mut s, Command::Routine { source: RoutineSource::Text("start\nwait 10\n".into()), max_seconds: Some(30.0) });
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    Some(s)
}

fn rpm(s: &Session) -> f64 {
    s.engine().unwrap().state.rpm
}

fn tester_present(s: &Session) -> bool {
    s.cpu().unwrap().bus.peek8(TESTER_PRESENT) & 1 == 1
}

#[test]
fn an_scp_tool_plugs_into_an_idling_engine_and_out_again() {
    let Some(mut s) = ruth_idling() else { return };
    let (restarts, resets) = (s.restarts(), s.cpu().unwrap().stats.watchdog_resets);
    assert!(rpm(&s) > 600.0, "idling: {}", rpm(&s));
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let speed = Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x0C]) };
    s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: speed, wait_s: 0.5 })).unwrap();
    let ScanState::Done(ScanResult::Raw(RawReply::Scp { answers, .. })) = finish(&mut s) else { panic!() };
    let d = answers.first().expect("RUTH answers PID 0C").frame.data().to_vec();
    assert_eq!(&d[..2], &[0x41, 0x0C], "{d:02X?}");
    let reported = f64::from(u16::from(d[2]) << 8 | u16::from(d[3])) / 4.0;
    assert!((reported - rpm(&s)).abs() < 60.0, "PID 0C {reported} rpm, the engine {}", rpm(&s));
    let nodes = |s: &mut Session| ok(s, Command::ScpFrames { last: Some(1) }).get("nodes").cloned();
    assert!(format!("{:?}", nodes(&mut s)).contains("tester"), "the tester is on the bus");
    s.scan_start(ScanRequest::Disconnect).unwrap();
    assert!(!format!("{:?}", nodes(&mut s)).contains("tester"), "the tester left the bus");
    run(&mut s, 2.0);
    assert_eq!((s.restarts(), s.cpu().unwrap().stats.watchdog_resets), (restarts, resets), "the module ran on undisturbed");
    assert!(rpm(&s) > 600.0, "still idling: {}", rpm(&s));
}

#[test]
fn a_silent_tester_is_timed_out_by_the_strategy() {
    let Some(mut s) = ruth_idling() else { return };
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let present = Request { source: TESTER, ..Request::new(Target::Physical(RUTH_NODE), &[0x3F]) };
    s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: present, wait_s: 0.2 })).unwrap();
    assert!(matches!(finish(&mut s), ScanState::Done(_)));
    assert!(tester_present(&s), "mode 0x3F opened the tester session");
    s.scan_start(ScanRequest::Disconnect).unwrap();
    // The tool says nothing more: read the flag as a datalogger would, every 10 ms.
    let mut open_for = 0.2;
    while tester_present(&s) {
        run(&mut s, 0.01);
        open_for += 0.01;
        assert!(open_for < 8.0, "the session never closed");
    }
    assert!((5.9..6.6).contains(&open_for), "closed {open_for:.2} s after the last 0x3F (run 10: 6.18 s)");
}

#[test]
fn a_dcl_tool_plugs_in_and_out_with_the_module_running() {
    for rel in [X1L, ZA0] {
        let Some(mut s) = session(rel) else { return };
        assert!(s.cpu().unwrap().bus.cart().is_some(), "{rel}: the board carries the CART from the load");
        run(&mut s, 1.0);
        let (restarts, states) = (s.restarts(), s.cpu().unwrap().states);
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        assert!(matches!(finish(&mut s), ScanState::Done(ScanResult::Connected(_))), "{rel}");
        assert_eq!(s.restarts(), restarts, "{rel}: connecting powers nothing on");
        assert!(s.cpu().unwrap().states > states, "{rel}: the clock ran on");
        s.scan_start(ScanRequest::Disconnect).unwrap();
        assert_eq!(s.scan_link(), None);
        run(&mut s, 1.0);
        let c = s.cpu().unwrap().bus.cart().expect("the CART stays on the board");
        assert!(!c.uart_mode(), "{rel}: the module keeps its link in CART mode with the host gone");
        assert_eq!((s.restarts(), s.cpu().unwrap().stats.watchdog_resets), (restarts, 0), "{rel}");
        // Plugged in again: the frames already come, so the tool reads their rate, no handshake.
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        let ScanState::Done(ScanResult::Connected(l)) = finish(&mut s) else { panic!("{rel}") };
        assert_eq!(l.echo, None, "{rel}: no handshake");
        assert!(l.baud.is_some(), "{rel}");
    }
}

#[test]
fn a_strategy_without_dcl_has_no_cart_on_its_board() {
    let Some(s) = session(A9L) else { return };
    assert!(s.cpu().unwrap().bus.cart().is_none());
}

#[test]
fn a_key_off_ends_the_request() {
    let Some(mut s) = session(RUTH) else { return };
    run(&mut s, 2.0);
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let pids = Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x00]) };
    s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: pids, wait_s: 5.0 })).unwrap();
    key(&mut s, KeyPosition::Off);
    run(&mut s, 0.5);
    assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Unpowered)));
    key(&mut s, KeyPosition::On);
    run(&mut s, 6.0);
    assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Restart)), "a power-on since the request");
}

/// The bus chip keeps the machine's time while the module is off, so a frame's time does not move
/// when the module powers down (the "still open" item of `r3-obd-runs.md`).
#[test]
fn frame_times_hold_across_a_key_off() {
    let Some(mut s) = ruth_idling() else { return };
    let last = |s: &mut Session| {
        let f = ok(s, Command::ScpFrames { last: Some(1) });
        let Some(Value::List(sent)) = f.get("sent") else { panic!("{f:?}") };
        sent.first().and_then(|x| x.get("time_s")).and_then(Value::as_f64).expect("RUTH sent a frame")
    };
    // RUTH speaks on the bus when asked: its answer is the frame to date.
    s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
    let pids = Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x00]) };
    s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: pids, wait_s: 0.5 })).unwrap();
    finish(&mut s);
    let sent = last(&mut s);
    let at = s.now_s();
    assert!(sent <= at && sent > at - 0.6, "answered within the wait: {sent} at {at}");
    key(&mut s, KeyPosition::Off);
    run(&mut s, 3.0);
    // RUTH may send a frame as it powers down: take the newest then, and hold it across the rest.
    let off = last(&mut s);
    assert!(off >= sent && off <= at + 0.1, "{sent} {off} {at}: no frame dated in the unpowered time");
    run(&mut s, 3.0);
    let later = last(&mut s);
    assert!((later - off).abs() < 1e-6, "a frame's time stays where it was sent: {off} then {later}");
}
