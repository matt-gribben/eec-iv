//! The BOA modules' A/C (GTAS4, 1GAA; 7af4e252, BABY): the driver's request on HSI 4
//! (`[plant.inputs] switches` `acc`) and the module's cut-out relay on LSO 6 (`ac_cutout` `wac`, cut
//! at 1), which sits in series with the request: the compressor runs while the driver asks for A/C
//! and the module does not cut it (`research/05-hardware-io/boa-definition/runs/ac/`).
//!
//! Each check waits for the state it means, as a datalogger does: a flag is taken once it reads
//! the same on two reads 10 ms apart. Nothing writes the module's RAM, calibration or code; the
//! request is the driver's switch, the full throttle the driver's foot. Skips without the
//! research tree.

mod common;

use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

const AUTO: &str = "ford-scorpio-24v-auto-1991";
const ENGINE: &str = "ford-cosworth-boa-2.9-24v";

/// The two BOA modules: name, strategy key.
const MODULES: [(&str, &str); 2] = [("1GAA", "v3-dc30578a665ed111"), ("BABY", "v3-7af4e252a55a96f0")];

/// Ree bit 7: the A/C request (HSI 4 through R89 bit 4).
const REE: u16 = 0xEE;
/// R46 bit 6: the cut-out (LSO 6 high cuts the compressor).
const R46: u16 = 0x46;
/// R98 bit 6: wide open throttle, which cuts the A/C.
const R98: u16 = 0x98;

/// The module loaded with the ledger beside its image, on the engine plant with the BOA engine
/// and the automatic Scorpio; `None` without the research tree.
fn session(key: &str) -> Option<Session> {
    let l = common::library().by_key(key.parse().unwrap()).expect("the BOA ledger");
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let rom = common::required(&rel)?;
    let mut s = Session::with_registry(common::library().clone());
    let info = s.execute(Command::Load { path: common::corpus().join(&rel).to_str().unwrap().into(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{info:?}");
    s.execute(Command::PlantFiles { engine: Some(ENGINE.into()), vehicle: Some(AUTO.into()) }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn bit(s: &Session, a: u16, b: u8) -> bool {
    byte(s, a) >> b & 1 == 1
}

fn clutch(s: &Session) -> bool {
    s.engine().unwrap().state.ac_clutch
}

fn routine(s: &mut Session, text: &str) -> Value {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(300.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
    r
}

fn engine(s: &mut Session, e: EngineSettings) {
    s.execute(Command::Engine(e)).unwrap();
}

fn now(s: &mut Session) -> f64 {
    s.execute(Command::Eval { expr: "t".into() }).unwrap().get("value").and_then(Value::as_f64).unwrap()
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

/// A hot start in P and a warm idle settled.
fn warm_idle(s: &mut Session) {
    routine(s, "ambient 25\nwarmup 1\nengine-temp 88\nlever P\nstart\nwait 10\n");
}

/// The fast codes of every block the self-output sent.
fn codes(s: &mut Session) -> Vec<u16> {
    let r = s.execute(Command::Codes).unwrap();
    let Some(Value::List(blocks)) = r.get("blocks") else { panic!("{r:?}") };
    blocks.iter().flat_map(|b| b.get("codes").and_then(Value::as_list).unwrap_or_default()).filter_map(Value::as_f64).map(|c| c as u16).collect()
}

/// The request reaches both modules at a warm idle: Ree bit 7 follows the driver's switch, the
/// module releases its cut-out (R46 bit 6) and the plant's compressor engages; with the request
/// off the cut-out returns and the compressor stops. KOEO on the car with the A/C left on sends
/// 539 (A/C on during the self-test), and passes with it off.
#[test]
fn the_ac_request_reaches_the_boa_modules() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key) else { return };
        warm_idle(&mut s);
        assert!(!bit(&s, REE, 7) && bit(&s, R46, 6) && !clutch(&s), "{name}: no request, cut, no clutch");
        engine(&mut s, EngineSettings { ac: Some(true), ..Default::default() });
        let seen = wait_for(&mut s, 1.0, "the request", |s| bit(s, REE, 7));
        assert!(seen < 0.1, "{name}: the request reached Ree bit 7 after {seen} s");
        let engaged = wait_for(&mut s, 3.0, "the compressor engaged", |s| !bit(s, R46, 6) && clutch(s));
        assert!(engaged > 0.3, "{name}: engaged after {engaged} s, not before the request's settle time");
        s.execute(Command::Run(RunLength::Seconds(5.0))).unwrap();
        assert!(clutch(&s) && !bit(&s, R46, 6), "{name}: still engaged at idle");
        engine(&mut s, EngineSettings { ac: Some(false), ..Default::default() });
        wait_for(&mut s, 1.0, "the request off", |s| !bit(s, REE, 7) && bit(s, R46, 6) && !clutch(s));

        let Some(mut s) = session(key) else { return };
        routine(&mut s, "ac on\nstop\nwait 2\nkey cycle\nsti ground\nanswer prompts\nwait until codes-sent timeout 120\nsti open\n");
        let on = codes(&mut s);
        assert!(on.contains(&539), "{name}: KOEO with the A/C on: {on:?}");
        routine(&mut s, "ac off\nstop\nwait 2\nkey cycle\nsti ground\nanswer prompts\nwait until codes-sent timeout 120\nexpect codes pass\nsti open\n");
    }
}

/// On the road in OD at 15 % the compressor runs; full throttle sets the wide-open flag (R98 bit
/// 6) and the cut-out, and the compressor drops; back at 15 % the flag holds for the calibrated
/// hold (`scalar.ac_wot_hold`) and the cut-out releases with it, so the compressor engages again.
#[test]
fn the_boa_cut_out_releases_and_re_engages() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key) else { return };
        warm_idle(&mut s);
        engine(&mut s, EngineSettings { ac: Some(true), ..Default::default() });
        wait_for(&mut s, 3.0, "the compressor engaged", clutch);
        routine(&mut s, "lever OD\nthrottle 15\nwait 8\n");
        assert!(clutch(&s) && !bit(&s, R98, 6), "{name}: engaged at part throttle");
        engine(&mut s, EngineSettings { throttle: Some(100.0), ..Default::default() });
        let cut = wait_for(&mut s, 1.0, "the wide-open cut-out", |s| bit(s, R98, 6) && bit(s, R46, 6) && !clutch(s));
        assert!(cut < 0.2, "{name}: cut {cut} s after full throttle");
        s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
        assert!(!clutch(&s), "{name}: still cut at full throttle");
        let hold = s.execute(Command::Eval { expr: "scalar.ac_wot_hold".into() }).unwrap().get("value").and_then(Value::as_f64).unwrap();
        engine(&mut s, EngineSettings { throttle: Some(15.0), ..Default::default() });
        let from = now(&mut s);
        wait_for(&mut s, hold + 2.0, "the wide-open flag cleared", |s| !bit(s, R98, 6));
        let released = now(&mut s) - from;
        assert!((released - hold).abs() < 0.3, "{name}: R98 bit 6 cleared {released:.2} s after the return, the hold is {hold} s");
        let again = wait_for(&mut s, 1.0, "engaged again", |s| !bit(s, R46, 6) && clutch(s));
        assert!(again < 0.1, "{name}: engaged {again} s after the flag cleared");
    }
}
