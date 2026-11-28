//! The scan tool's layer (scan-tool plan SC1, `docs/plans/scan-tool.md` §3.1): a scan job
//! advanced by the session's own run in slices of any size gives what one blocking call gives.
//! DCL on X1L (19200 group) and CBAZA ZA0 (9600 group): the connect (the link attached and the
//! handshake) and a command; SCP on RUTH: an OBD-II request at key-on. Then each refusal and
//! failure of the typed API, and its bounds.
//!
//! Nothing here writes the module's RAM, calibration or code, and no input is held: the tool
//! plugs in, asks, and reads what comes back, as a real one does.

mod common;

use eec_emu::dcl::CommandReply;
use eec_emu::power::KeyPosition;
use eec_emu::scp::{Request, Target};
use eec_emu::session::{
    AttachError, Command, EndReason, LinkKind, LinkStatus, RawReply, RawRequest, RunLength, ScanError, ScanOp, ScanRefusal, ScanRequest, ScanResult, ScanState, SelfTestBar, SelfTestKind, Session, Value,
};

const X1L: &str = "b35a6967/roms/X1L.bin";
const ZA0: &str = "CBAZA/roms/ZA0.BIN";
const RUTH: &str = "ATAFF/roms/RUTH.bin";
const A9L: &str = "GUFB/roms/A9L.bin";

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

/// The slices a front end might run in: a few instructions, a UI frame, a long step.
const SLICES: [RunLength; 4] = [RunLength::Instructions(1), RunLength::Instructions(997), RunLength::Seconds(0.01), RunLength::Seconds(0.25)];

/// Runs `s` in `slice` steps until the job is no longer busy; its end state.
#[track_caller]
fn finish(s: &mut Session, slice: RunLength) -> ScanState {
    for _ in 0..2_000_000 {
        match s.scan_state() {
            ScanState::Busy { .. } => {}
            st => return st,
        }
        ok(s, Command::Run(slice));
    }
    panic!("the job did not end");
}

#[track_caller]
fn done(st: ScanState) -> ScanResult {
    match st {
        ScanState::Done(r) => r,
        st => panic!("{st:?}"),
    }
}

fn int(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}

/// The DCL connect in every slice size equals `dcl_attach` then `dcl_handshake`.
fn dcl_connect_in_slices(rel: &str, baud: u32) {
    let Some(mut blocking) = session(rel) else { return };
    ok(&mut blocking, Command::DclAttach);
    let h = ok(&mut blocking, Command::DclHandshake);
    assert_eq!(h.get("outcome").and_then(Value::as_str), Some("ok"), "{rel}: {h:?}");
    let want = LinkStatus { kind: LinkKind::Dcl, baud: int(&h, "baud").map(|b| b as u32), echo: int(&h, "echo").map(|b| b as u8) };
    assert_eq!(want.baud, Some(baud), "{rel}");
    for slice in SLICES.into_iter().filter(|s| *s != RunLength::Instructions(1)) {
        let mut s = session(rel).unwrap();
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        assert!(matches!(s.scan_state(), ScanState::Busy { op: ScanOp::Connect, .. }), "{rel}: busy until the handshake ends");
        assert_eq!(done(finish(&mut s, slice)), ScanResult::Connected(want.clone()), "{rel} in {slice:?}");
        assert_eq!(s.scan_link(), Some((LinkKind::Dcl, true)), "{rel}: connected while the CART sends frames");
    }
}

#[test]
fn dcl_connect_in_slices_is_the_handshake_x1l() {
    dcl_connect_in_slices(X1L, 19200);
}

#[test]
fn dcl_connect_in_slices_is_the_handshake_za0() {
    dcl_connect_in_slices(ZA0, 9600);
}

/// A connected session at a settled point, kept as snapshot `at`.
fn connected(rel: &str) -> Option<Session> {
    let mut s = session(rel)?;
    s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
    done(finish(&mut s, RunLength::Seconds(0.01)));
    ok(&mut s, Command::Run(RunLength::Seconds(0.5)));
    ok(&mut s, Command::Snapshot { name: "at".into() });
    Some(s)
}

/// A DCL command in every slice size from one machine state: the same two blocks, and the
/// echoes `dcl_command` reports from that state.
fn dcl_command_in_slices(rel: &str) {
    let Some(mut s) = connected(rel) else { return };
    let status = RawRequest::Dcl { code: 0x03, nibble: 1, param: 0 };
    let blocking = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
    let mut seen: Option<CommandReply> = None;
    for slice in SLICES {
        ok(&mut s, Command::Restore { name: "at".into() });
        s.scan_start(ScanRequest::Raw(status.clone())).unwrap();
        let ScanResult::Raw(RawReply::Dcl(r)) = done(finish(&mut s, slice)) else { panic!("{rel}: not a DCL reply") };
        assert_eq!(r.received_echo().map(i64::from), int(&blocking, "received_echo"), "{rel} in {slice:?}");
        assert_eq!(r.executing_echo().map(i64::from), int(&blocking, "executing_echo"), "{rel} in {slice:?}");
        assert_eq!(r.executing_echo(), Some(0x03), "{rel}: the module ran command 03");
        match &seen {
            Some(first) => assert_eq!(&r, first, "{rel}: the blocks in {slice:?}"),
            None => seen = Some(r),
        }
    }
}

#[test]
fn dcl_command_in_slices_is_the_blocking_command_x1l() {
    dcl_command_in_slices(X1L);
}

#[test]
fn dcl_command_in_slices_is_the_blocking_command_za0() {
    dcl_command_in_slices(ZA0);
}

/// RUTH at key-on with the engine stopped, two seconds after the load: snapshot `at`.
fn ruth_at_key_on() -> Option<Session> {
    let mut s = session(RUTH)?;
    ok(&mut s, Command::Run(RunLength::Seconds(2.0)));
    ok(&mut s, Command::Snapshot { name: "at".into() });
    Some(s)
}

fn pids_request() -> Request {
    Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x00]) }
}

#[test]
fn scp_request_in_slices_is_the_blocking_request() {
    let Some(mut s) = ruth_at_key_on() else { return };
    let r = ok(&mut s, Command::ScpRequest { request: pids_request(), wait_s: Some(0.5) });
    let Some(Value::List(frames)) = r.get("responses") else { panic!("{r:?}") };
    let data = |v: &Value| match v.get("data") {
        Some(Value::List(l)) => l.iter().map(|b| b.as_f64().unwrap() as u8).collect::<Vec<u8>>(),
        _ => panic!("{v:?}"),
    };
    let want: Vec<Vec<u8>> = frames.iter().map(data).collect();
    assert!(want.iter().any(|d| d.first() == Some(&0x41)), "RUTH answers mode 01 PID 00: {want:02X?}");
    for slice in SLICES.into_iter().filter(|s| *s != RunLength::Instructions(1)) {
        ok(&mut s, Command::Restore { name: "at".into() });
        s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
        assert_eq!(s.scan_state(), ScanState::Done(ScanResult::Connected(LinkStatus { kind: LinkKind::Scp, baud: None, echo: None })));
        s.scan_start(ScanRequest::Raw(RawRequest::Scp { request: pids_request(), wait_s: 0.5 })).unwrap();
        let ScanResult::Raw(RawReply::Scp { delivered, answers }) = done(finish(&mut s, slice)) else { panic!("not an SCP reply") };
        assert!(delivered, "{slice:?}");
        assert_eq!(answers.iter().map(|a| a.frame.data().to_vec()).collect::<Vec<_>>(), want, "{slice:?}");
    }
}

#[test]
fn links_come_from_the_ledger_and_the_machine() {
    let kinds = |rel: &str| session(rel).map(|s| s.scan_links().iter().map(|o| o.kind).collect::<Vec<_>>());
    if let Some(k) = kinds(ZA0) {
        assert_eq!(k, [LinkKind::Dcl]);
    }
    if let Some(k) = kinds(RUTH) {
        assert_eq!(k, [LinkKind::Scp]);
    }
    if let Some(k) = kinds(A9L) {
        assert_eq!(k, [LinkKind::SelfTest]);
    }
    if let Some(s) = session(A9L) {
        let o = &s.scan_links()[0];
        assert_eq!(o.offers(ScanOp::Raw), Err(ScanRefusal::FlashCodesOnly));
        assert_eq!(o.offers(ScanOp::Connect), Ok(()));
    }
}

#[test]
fn every_refusal_is_typed() {
    // No image.
    assert_eq!(Session::new().scan_start(ScanRequest::Connect(LinkKind::Dcl)), Err(ScanError::NoImage));
    if let Some(mut s) = session(A9L) {
        assert_eq!(s.scan_start(ScanRequest::Connect(LinkKind::Dcl)), Err(ScanError::NoLink(LinkKind::Dcl)));
        assert_eq!(s.scan_start(ScanRequest::Disconnect), Err(ScanError::NotConnected));
        assert_eq!(s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 3, nibble: 1, param: 0 })), Err(ScanError::NotConnected));
        s.scan_start(ScanRequest::Connect(LinkKind::SelfTest)).unwrap();
        assert_eq!(s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 3, nibble: 1, param: 0 })), Err(ScanError::NotOffered(ScanOp::Raw, ScanRefusal::FlashCodesOnly)));
        s.scan_start(ScanRequest::Disconnect).unwrap();
        assert_eq!(s.scan_state(), ScanState::Done(ScanResult::Disconnected));
        assert_eq!(s.scan_link(), None);
    }
    if let Some(mut s) = ruth_at_key_on() {
        s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
        let raw = |wait_s| ScanRequest::Raw(RawRequest::Scp { request: pids_request(), wait_s });
        assert!(matches!(s.scan_start(raw(0.0)), Err(ScanError::Bounds(_))));
        assert!(matches!(s.scan_start(raw(60.5)), Err(ScanError::Bounds(_))), "the time limit");
        assert_eq!(s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 3, nibble: 1, param: 0 })), Err(ScanError::NotForLink(LinkKind::Scp)));
        let empty = ScanRequest::Raw(RawRequest::Scp { request: Request::new(Target::Functional(0x6A), &[]), wait_s: 0.5 });
        assert!(matches!(s.scan_start(empty), Err(ScanError::Scp(_))), "an empty frame");
        // One job at a time; Stop ends it.
        s.scan_start(raw(0.5)).unwrap();
        assert_eq!(s.scan_start(raw(0.5)), Err(ScanError::Busy));
        s.scan_start(ScanRequest::Stop).unwrap();
        assert_eq!(s.scan_state(), ScanState::Idle);
        // A reset ends the job and says why.
        s.scan_start(raw(0.5)).unwrap();
        ok(&mut s, Command::Reset);
        assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Restart)));
        // Unpowered.
        s.scan_start(ScanRequest::Disconnect).unwrap();
        ok(&mut s, Command::Key { position: KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None });
        ok(&mut s, Command::Run(RunLength::Seconds(1.0)));
        assert_eq!(s.scan_start(ScanRequest::Connect(LinkKind::Scp)), Err(ScanError::Unpowered));
    }
    if let Some(mut s) = connected(ZA0) {
        assert!(matches!(s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 3, nibble: 16, param: 0 })), Err(ScanError::Bounds(_))));
        assert!(matches!(s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 0x81, nibble: 4, param: 0 })), Err(ScanError::Bounds(_))));
        // The link detached under a job.
        s.scan_start(ScanRequest::Raw(RawRequest::Dcl { code: 3, nibble: 1, param: 0 })).unwrap();
        ok(&mut s, Command::DclDetach);
        assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Detached)));
        // Attached already by dcl_attach: the connect joins the link with the handshake.
        s.scan_start(ScanRequest::Stop).unwrap();
        ok(&mut s, Command::DclAttach);
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        assert!(matches!(done(finish(&mut s, RunLength::Seconds(0.05))), ScanResult::Connected(LinkStatus { baud: Some(9600), .. })));
        // A connect on a link already in CART mode reads the rate the frames come at.
        s.scan_start(ScanRequest::Connect(LinkKind::Dcl)).unwrap();
        assert_eq!(done(finish(&mut s, RunLength::Seconds(0.05))), ScanResult::Connected(LinkStatus { kind: LinkKind::Dcl, baud: Some(9600), echo: None }));
    }
}

#[test]
fn every_error_prints_one_text() {
    use eec_emu::dcl::DclError;
    for (e, text) in [
        (ScanError::NoImage, "no image loaded"),
        (ScanError::NoLink(LinkKind::Dcl), "this strategy has no DCL link"),
        (ScanError::OnOtherLink(LinkKind::SelfTest), "the tool is on the self-test link; disconnect it first"),
        (ScanError::NotConnected, "the tool is not connected"),
        (ScanError::Unpowered, "the ECU is unpowered"),
        (ScanError::NotOffered(ScanOp::Raw, ScanRefusal::FlashCodesOnly), "the self-test connector carries flash codes, not frames"),
        (ScanError::Busy, "the tool is busy with another request"),
        (ScanError::Attach(AttachError::Page { profile: 0x0900, machine: 0x0F00 }), "the profile's CART page 0x0900 is not this machine's (0x0F00)"),
        (ScanError::Attach(AttachError::NoCompanion(0x0F00)), "this machine's window map has no companion window at 0x0F00"),
        (ScanError::Dcl(DclError::Paused), "the module paused its CART (CCR bit 6) and serves no link until it re-initialises"),
        (ScanError::NotForLink(LinkKind::Scp), "the request is not one the SCP link carries"),
        (ScanError::Bounds("the wait is above 0 and at most 60 s"), "the wait is above 0 and at most 60 s"),
        (ScanError::Ended(EndReason::Restart), "the ECU restarted during the request"),
        (ScanError::Ended(EndReason::Detached), "the DCL link was detached during the request"),
        (ScanError::NoSelfTestNow(SelfTestBar::BelowRunningSpeed), "the engine is turning below the speed the ECU runs its engine-running test at"),
        (ScanError::NoSelfTestNow(SelfTestBar::UntilPowerOn(SelfTestKind::Koeo)), "the ECU blocks its engine-off test until it powers on again"),
        (ScanError::WrongTest { asked: SelfTestKind::Koer, runs: SelfTestKind::Koeo }, "the ECU would run its engine-off test now, not its engine-running test"),
    ] {
        assert!(e.to_string().starts_with(text), "{e:?}: {e}");
    }
}

/// A job under way when the module powers on again ends with the restart, the exchange stopped
/// (a power-on ends what the tool was asking); while one runs, the blocking DCL commands wait
/// their turn; and DCL's one self-test command is refused for the test the flags would not run.
#[test]
fn a_restart_ends_the_exchange_and_one_runs_at_a_time() {
    if let Some(mut s) = ruth_at_key_on() {
        s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
        done(finish(&mut s, RunLength::Seconds(0.05)));
        s.scan_start(ScanRequest::Live { pids: vec![0x0C], repeat: true }).unwrap();
        ok(&mut s, Command::Run(RunLength::Seconds(0.5)));
        assert!(matches!(s.scan_state(), ScanState::Busy { .. }));
        ok(&mut s, Command::Reset);
        assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Restart)));
        ok(&mut s, Command::Run(RunLength::Seconds(0.5)));
        assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Restart)), "nothing runs on after it");
        // A list the module offers nothing of ends, repeating or not.
        s.scan_start(ScanRequest::Connect(LinkKind::Scp)).unwrap();
        done(finish(&mut s, RunLength::Seconds(0.05)));
        s.scan_start(ScanRequest::Live { pids: vec![0xFE], repeat: true }).unwrap();
        assert!(matches!(done(finish(&mut s, RunLength::Seconds(0.05))), ScanResult::Live { .. }));
    }
    if let Some(mut s) = connected(ZA0) {
        // The engine stopped: command 25 would run KOEO, so KOER is refused, and no blocking
        // command cuts into a job.
        assert_eq!(s.scan_start(ScanRequest::SelfTest(SelfTestKind::Koer)), Err(ScanError::WrongTest { asked: SelfTestKind::Koer, runs: SelfTestKind::Koeo }));
        s.scan_start(ScanRequest::Codes(eec_emu::session::CodeClass::Stored)).unwrap();
        let e = s.execute(Command::DclFaults).unwrap_err().to_string();
        assert!(e.contains("scan tool's request is under way"), "{e}");
        done(finish(&mut s, RunLength::Seconds(0.05)));
        ok(&mut s, Command::DclFaults);
        // A reset in a DCL job: it ends with the restart, nothing left running.
        s.scan_start(ScanRequest::Codes(eec_emu::session::CodeClass::Stored)).unwrap();
        ok(&mut s, Command::Reset);
        assert_eq!(s.scan_state(), ScanState::Failed(ScanError::Ended(EndReason::Restart)));
        assert!(s.execute(Command::DclFaults).err().is_none_or(|e| !e.to_string().contains("under way")), "the link is free");
    }
}
