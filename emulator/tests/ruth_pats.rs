//! RUTH full build R3, PATS route (d) (ruth-full-build.md; the trace is
//! `research/05-hardware-io/ataff-definition/r3-ebc-pats.md`): the PATS module is a node on the
//! machine's SCP bus, and RUTH's own unmodified code queries it through the bus controller and
//! judges the key. RUTH's ledger route is (c), PATS mapped out of the tune (owner, 2026-11-27);
//! these tests choose route (d) with `set_pats_route`, as a session may. Nothing here writes the module's RAM, calibration or code: the checks read
//! RAM and the plant as a datalogger would, and wait for the state they mean to test.
//!
//! RAM read (the ledger's `[ram]` entries of the same trace): 0x08F4 the PATS state, 0x08F5 the
//! verdict, 0x08F6 the module's answer, 0x08F7 the start counter (keep-alive), R60 bit 3 the
//! immobilised flag, R5F bit 2 underspeed, the fault records 0x0A78 (P1260) and 0x0A7A (U1451).

mod common;

use eec_emu::ledger::{PatsRoute, Registry, StrategyLedger};
use eec_emu::power::{KeyPosition, Transponder};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use std::sync::Arc;

const STATE: u16 = 0x08F4;
const VERDICT: u16 = 0x08F5;
const ANSWER: u16 = 0x08F6;
const STARTS: u16 = 0x08F7;
const P1260: u16 = 0x0A78;
const U1451: u16 = 0x0A7A;
/// A fault record's bits: found on this power-up (8:7A83), and stored (8:7A62; it stays over
/// key-off in keep-alive memory).
const RECORD_SET: u16 = 0x0080;
const RECORD_STORED: u16 = 0x0020;

fn ruth_on_ledger_route(registry: Arc<Registry>) -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(registry);
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

/// RUTH on route (d): the PATS module on the bus, chosen in place of the ledger's route (c).
fn ruth_in(registry: Arc<Registry>) -> Option<Session> {
    let mut s = ruth_on_ledger_route(registry)?;
    let p = s.execute(Command::SetPatsRoute { route: Some(PatsRoute::Module) }).unwrap();
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if l.is_empty()), "{p:?}");
    Some(s)
}

fn ruth() -> Option<Session> {
    ruth_in(common::library().clone())
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    u16::from(byte(s, a)) | u16::from(byte(s, a + 1)) << 8
}

fn immobilised(s: &Session) -> bool {
    byte(s, 0x60) & 0x08 != 0
}

fn underspeed(s: &Session) -> bool {
    byte(s, 0x5F) & 0x04 != 0
}

fn set(s: &Session, record: u16) -> bool {
    word(s, record) & RECORD_SET != 0
}

/// Injector pulses ended so far (HSO channels 0-5).
fn pulses(s: &Session) -> u64 {
    (0..6).map(|ch| s.cpu().unwrap().bus.periph.hso_records[ch].clears).sum()
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn pats(s: &mut Session) -> Value {
    s.execute(Command::Info).unwrap().get("pats").cloned().expect("info.pats")
}

fn rpm(s: &mut Session) -> f64 {
    s.execute(Command::Engine(Default::default())).unwrap().get("rpm").and_then(Value::as_f64).unwrap()
}

/// Runs in 10 ms steps until `done` holds on two reads in a row; the seconds it took, or `None`
/// after `max` seconds.
fn wait_for(s: &mut Session, max: f64, done: impl Fn(&Session) -> bool) -> Option<f64> {
    let mut seen = false;
    for n in 0..(max * 100.0) as u32 {
        if done(s) {
            if seen {
                return Some(f64::from(n.saturating_sub(1)) / 100.0);
            }
            seen = true;
        } else {
            seen = false;
        }
        run(s, 0.01);
    }
    None
}

/// The key to START, held for `hold` seconds (the starter turns the engine that long).
fn crank(s: &mut Session, hold: f64) {
    s.execute(Command::Key { position: KeyPosition::Start, hold_s: Some(hold), hold: false, release: false, until: false, max_s: None }).unwrap();
}

/// A warm start with the valid key, until RUTH has authorised and idles.
fn valid_start(s: &mut Session) {
    routine(s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 3\n");
    wait_for(s, 5.0, |s| byte(s, STATE) == 2).expect("authorised");
}

/// Key off (the module loses power, keep-alive memory stays), `key` in the lock, key on, and one
/// second for the first query window to pass.
fn key_off_and_on_with(s: &mut Session, key: Transponder) {
    routine(s, "key off\nwait 3\n");
    s.execute(Command::SetTransponder { transponder: key }).unwrap();
    routine(s, "key on\nwait 1\n");
}

/// The valid key: the module answers RUTH's query 43 97 in-frame with 7F, RUTH authorises
/// (state 2, verdict 0x81), clears the immobilised flag and the start counter, sets neither code,
/// starts and idles. The image runs as it is: no host patch, no held RAM.
#[test]
fn a_valid_key_is_authorised_by_ruths_own_code() {
    let Some(mut s) = ruth() else { return };
    let p = pats(&mut s);
    assert_eq!((p.get("route").and_then(Value::as_str), p.get("held").and_then(Value::as_i64)), (Some("module"), Some(0)), "{p:?}");
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if l.is_empty()), "{p:?}");
    assert!(s.current_image().unwrap() == common::required("ATAFF/roms/RUTH.bin").unwrap());
    // A first power-up finds no keep-alive signatures, so RUTH starts immobilised with the
    // counter at 4 (0:47E8-4802) until the module's answer authorises it.
    wait_for(&mut s, 0.3, |s| immobilised(s) && byte(s, STARTS) == 4).expect("immobilised on a keep-alive loss");
    let t = wait_for(&mut s, 2.0, |s| byte(s, STATE) == 2 && !immobilised(s)).expect("authorised");
    assert!((0.3..0.8).contains(&(t + 0.3)), "authorised {:.2} s after power-up (the query waits 500 - 45 counts of 1/1024 s)", t + 0.3);
    assert_eq!((byte(&s, VERDICT), byte(&s, ANSWER), byte(&s, STARTS)), (0x81, 0x7F, 0));
    valid_start(&mut s);
    run(&mut s, 10.0);
    let idle = rpm(&mut s);
    assert!((600.0..1300.0).contains(&idle), "{idle} rpm");
    assert!(!immobilised(&s) && !underspeed(&s) && byte(&s, STATE) == 2 && byte(&s, STARTS) == 0);
    assert!(!set(&s, P1260) && !set(&s, U1451), "P1260 {:04X}, U1451 {:04X}", word(&s, P1260), word(&s, U1451));
    // The module on the bus: RUTH polls it about once a second while it runs.
    let p = pats(&mut s);
    let m = p.get("module").expect("the module");
    assert_eq!(m.get("answer").and_then(Value::as_i64), Some(0x7F), "{p:?}");
    assert!(m.get("queries").and_then(Value::as_i64).is_some_and(|q| q >= 10), "{p:?}");
    let scp = s.cpu().unwrap().bus.x65.as_deref().unwrap().scp.as_deref().expect("the bus controller");
    assert_eq!(scp.refused, 0);
    assert!(scp.log.iter().any(|f| f.bytes == [0x41, 0x93, 0x81, 0x7F] && f.source == 0x10), "the verdict frame: {:?}", scp.log);
}

/// One start with a key the module does not accept: the engine fires, and RUTH cuts the fuel a
/// second after it first runs above underspeed. Gives the seconds from running to the cut.
fn start_and_cut(s: &mut Session, key: Transponder) -> f64 {
    key_off_and_on_with(s, key);
    assert!(!immobilised(s), "the boot lets this start fuel");
    let before = pulses(s);
    crank(s, 1.0);
    wait_for(s, 3.0, |s| !underspeed(s) && pulses(s) > before).expect("runs above underspeed");
    let cut = wait_for(s, 3.0, immobilised).expect("the fuel cut");
    assert_eq!(byte(s, STATE), 4);
    let fed = pulses(s);
    wait_for(s, 5.0, |s| s.cpu().is_some() && underspeed(s)).expect("the engine dies");
    run(s, 1.0);
    assert!(pulses(s) <= fed + 1 && rpm(s) < 50.0, "no fuel after the cut: {} pulses, {} rpm", pulses(s) - fed, rpm(s));
    cut
}

/// No transponder (the module answers 01, not decided: the ledger's `none`): RUTH lets the engine
/// start and run, cuts the fuel about 1 s after it runs above underspeed and sets P1260, not
/// U1451. Each such start counts 0x08F7 up in keep-alive memory; at 4 the boot leaves the engine
/// immobilised and no injector fires at all. The valid key then authorises and clears the count.
#[test]
fn no_transponder_cuts_after_a_second_and_locks_out_after_four_starts() {
    let Some(mut s) = ruth() else { return };
    valid_start(&mut s);
    for start in 1..=4u8 {
        let cut = start_and_cut(&mut s, Transponder::None);
        eprintln!("start {start}: fuel cut {cut:.2} s after running above underspeed");
        assert!((0.9..1.15).contains(&cut), "start {start}: cut after {cut:.2} s (0x400 counts of 1/1024 s)");
        assert_eq!((byte(&s, STARTS), byte(&s, ANSWER), byte(&s, VERDICT)), (start, 0x01, 0x01));
        assert!(set(&s, P1260) && !set(&s, U1451), "start {start}: P1260 {:04X}, U1451 {:04X}", word(&s, P1260), word(&s, U1451));
    }
    // The fifth: locked out from the boot.
    key_off_and_on_with(&mut s, Transponder::None);
    assert!(immobilised(&s) && byte(&s, STARTS) == 4);
    let before = pulses(&s);
    crank(&mut s, 3.0);
    run(&mut s, 4.0);
    assert!(immobilised(&s) && pulses(&s) == before && rpm(&mut s) < 50.0, "{} pulses", pulses(&s) - before);
    assert!(word(&s, P1260) & RECORD_STORED != 0 && word(&s, U1451) & RECORD_STORED == 0, "P1260 is kept over key-off: {:04X}", word(&s, P1260));
    // The valid key: authorised on its first answer, the count cleared, and it starts.
    key_off_and_on_with(&mut s, Transponder::Valid);
    wait_for(&mut s, 1.0, |s| byte(s, STATE) == 2 && !immobilised(s) && byte(s, STARTS) == 0).expect("authorised again");
    crank(&mut s, 1.0);
    wait_for(&mut s, 3.0, |s| !underspeed(s)).expect("runs");
    run(&mut s, 3.0);
    assert!(!immobilised(&s) && rpm(&mut s) > 600.0);
}

/// A key the module refuses (it answers 00, the ledger's `wrong`): RUTH immobilises on that
/// answer, in its first query window, with P1260; cranking gets no fuel.
#[test]
fn a_refused_key_is_immobilised_on_the_first_answer() {
    let Some(mut s) = ruth() else { return };
    valid_start(&mut s);
    routine(&mut s, "key off\nwait 3\n");
    s.execute(Command::SetTransponder { transponder: Transponder::Wrong }).unwrap();
    routine(&mut s, "key on\n");
    let t = wait_for(&mut s, 2.0, |s| immobilised(s) && byte(s, STATE) == 4).expect("immobilised");
    eprintln!("refused {t:.2} s after key-on");
    assert!((0.3..0.7).contains(&t), "{t:.2} s: the first query goes out 455 counts of 1/1024 s after the boot");
    assert_eq!((byte(&s, ANSWER), byte(&s, VERDICT), byte(&s, STARTS)), (0x00, 0x01, 1));
    assert!(set(&s, P1260) && !set(&s, U1451));
    let before = pulses(&s);
    crank(&mut s, 3.0);
    run(&mut s, 4.0);
    assert!(pulses(&s) == before && rpm(&mut s) < 50.0, "{} pulses", pulses(&s) - before);
}

/// A module that does not answer (RUTH's ledger with no `none` answer, so with no transponder
/// the module is silent): every query ends unanswered, the answer byte stays 0x80, and RUTH cuts
/// the fuel on the same one-second timer with U1451, not P1260.
#[test]
fn a_silent_module_sets_u1451() {
    let mut ledgers: Vec<StrategyLedger> = common::library().ledgers.iter().map(|l| (**l).clone()).collect();
    let l = ledgers.iter_mut().find(|l| l.strategy == "ATAFF").expect("RUTH's ledger");
    l.profile.pats.as_mut().and_then(|p| p.module.as_mut()).expect("its PATS module").none = None;
    let Some(mut s) = ruth_in(Registry::from_ledgers(ledgers)) else { return };
    valid_start(&mut s);
    let cut = start_and_cut(&mut s, Transponder::None);
    eprintln!("silent module: fuel cut {cut:.2} s after running above underspeed");
    assert!((0.9..1.15).contains(&cut), "cut after {cut:.2} s");
    assert_eq!((byte(&s, ANSWER), byte(&s, VERDICT), byte(&s, STARTS)), (0x80, 0x01, 1));
    assert!(set(&s, U1451) && !set(&s, P1260), "U1451 {:04X}, P1260 {:04X}", word(&s, U1451), word(&s, P1260));
    let scp = s.cpu().unwrap().bus.x65.as_deref().unwrap().scp.as_deref().unwrap();
    let last: Vec<_> = scp.log.iter().rev().filter(|f| f.bytes == [0x43, 0x97]).take(4).collect();
    assert!(last.len() == 4 && last.iter().all(|f| f.reply.is_empty()) && scp.refused == 0, "{last:?}");
}

/// Route (c), PATS mapped out of the tune, is RUTH's ledger route (owner, 2026-11-27): with the
/// valid key the session lays the switch byte 1:2067 = 00 and the checksum balance as host
/// patches (the calibration change a tuner makes), under which RUTH's immobiliser code is off
/// (state 1) and the engine starts whatever the module says. Route (d) lifts the patches; back on
/// the ledger's route they are laid again.
#[test]
fn route_c_is_the_ledger_route_and_d_is_selectable() {
    let Some(mut s) = ruth_on_ledger_route(common::library().clone()) else { return };
    let p = s.execute(Command::Info).unwrap().get("pats").cloned().expect("pats");
    assert_eq!(p.get("route").and_then(Value::as_str), Some("switch"), "{p:?}");
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if !l.is_empty()), "{p:?}");
    assert!(s.current_image().unwrap() == common::required("ATAFF/roms/RUTH.bin").unwrap(), "host patches are not the image's");
    s.execute(Command::Reset).unwrap();
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\n");
    assert!(!immobilised(&s) && byte(&s, STATE) == 1 && rpm(&mut s) > 600.0, "state {}", byte(&s, STATE));
    assert!(s.execute(Command::SetPatsRoute { route: Some(PatsRoute::State) }).is_err(), "no data for route (b)");
    let p = s.execute(Command::SetPatsRoute { route: Some(PatsRoute::Module) }).unwrap();
    assert_eq!((p.get("route").and_then(Value::as_str), p.get("ledger_route").and_then(Value::as_str)), (Some("module"), Some("switch")), "{p:?}");
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if l.is_empty()), "{p:?}");
    let p = s.execute(Command::SetPatsRoute { route: None }).unwrap();
    assert!(matches!(p.get("patches"), Some(Value::List(l)) if !l.is_empty()) && p.get("route").and_then(Value::as_str) == Some("switch"), "{p:?}");
}

/// The calibration editor's proof (constants-editor.md CE1): a tuner switches PATS off in the
/// calibration (`set_cal` of the ledger's `scalar.pats_enable`, 1:0x2067, to 0; the edit is the
/// subject of the test) and, on route (d) with no transponder (no host patch, no held RAM), RUTH
/// starts and keeps running after a key cycle, where with the image's 1 it cuts the fuel.
#[test]
fn a_tune_with_pats_switched_off_runs_with_no_key() {
    use eec_emu::caledit::{CalTarget, CalValue};
    let Some(mut s) = ruth() else { return };
    valid_start(&mut s);
    start_and_cut(&mut s, Transponder::None);
    let r = s.execute(Command::SetCal { edits: vec![(CalTarget::Scalar { id: "pats_enable".into(), index: 0 }, CalValue::Raw(0))] }).unwrap();
    assert_eq!(r.get("written").and_then(Value::as_i64), Some(1), "{r:?}");
    key_off_and_on_with(&mut s, Transponder::None);
    let before = pulses(&s);
    crank(&mut s, 1.5);
    wait_for(&mut s, 3.0, |s| !underspeed(s) && pulses(s) > before).expect("runs above underspeed");
    run(&mut s, 4.0);
    assert!(!immobilised(&s), "no fuel cut with PATS off in the tune");
    assert!(rpm(&mut s) > 500.0 && pulses(&s) > before + 50, "still running: {} rpm", rpm(&mut s));
    assert_eq!(word(&s, P1260) & RECORD_SET, 0, "P1260 not found on this power-up");
}
