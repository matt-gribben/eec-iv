//! EXIT (ABAR0, the 1995-98 Scorpio's BOB, EEC-V): its EGR loop closed on the plant's EGR model
//! (plan `docs/plans/bob-plant-models.md` piece 2). The engine file's `[egr]` recirculates exhaust
//! through EXIT's own orifice and back-pressure figures at the duty DCO1 drives, and its DPFE puts
//! the orifice's drop on A/D 12 (`[plant.inputs] egr`). The trace is
//! `research/05-hardware-io/abar0-definition/trace/p06.md` sections 1-3.
//!
//! Nothing here writes the module's RAM, calibration or code: the checks read RAM as a datalogger
//! would, after the state they test has settled (the loop's duty steady over several reads, the
//! measured rate confirmed on a second read).
//!
//! RAM read (the ledger's entries): 0x0164 the regulator's duty word (0x8000 = 100 %, the cap
//! 1:3B66 = 29491 = 90 %), 0x1166 the measured and 0x1167 the desired EGR rate (0.25 % a count),
//! 0x083E the feedback's idle zero (A/D words, 64 a count), 0x0840 its crank zero.

mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

const DUTY: u16 = 0x0164;
const MEASURED: u16 = 0x1166;
const DESIRED: u16 = 0x1167;
const IDLE_ZERO: u16 = 0x083E;
/// The regulator's cap, 1:3B66 (90 %): where the duty sat with A/D 12 undriven (run d2-egr-drive).
const CAP: u16 = 29491;
/// The EGR codes the monitor reports (8:6B31, trace/p06.md section 1).
const EGR_CODES: [&str; 10] = ["P0400", "P0401", "P0402", "P1400", "P1401", "P1403", "P1405", "P1406", "P1408", "P1409"];

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn routine(s: &mut Session, source: RoutineSource) -> Value {
    let r = s.execute(Command::Routine { source, max_seconds: Some(600.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    r
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    let bus = &s.cpu().unwrap().bus;
    u16::from_le_bytes([bus.peek8(a), bus.peek8(a + 1)])
}

/// The record of `code` (code table 1:5878, one word per record from 0x0900), as exit_complete.rs.
fn record_of(s: &Session, code: &str) -> u16 {
    let bus = &s.cpu().unwrap().bus;
    (0..166u16)
        .find(|i| {
            let at = eec_emu::addr::Addr::banked(1, 0x5878 + 2 * i);
            eec_emu::ledger::CodeFormat::Obd2.code(u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))])).as_deref() == Some(code)
        })
        .map(|i| 0x0900 + 2 * i)
        .unwrap_or_else(|| panic!("{code} is not in the code table"))
}

/// The EGR codes whose record has its reported bit (byte 0 bit 7, r-obd.md section 1) set.
fn egr_codes_reported(s: &Session) -> Vec<&'static str> {
    EGR_CODES.iter().copied().filter(|c| byte(s, record_of(s, c)) & 0x80 != 0).collect()
}

/// The DPFE's rest, A/D counts: Ford's 0.5 V-offset transfer at no drop (the engine file's
/// `[egr.sensor]`, S-FORD-OBD04), 0.5 V of the 5 V reference.
const DPFE_REST_COUNTS: f64 = 0.5 / 5.0 * 1023.0;

/// A warm start at 20 °C and warm idle in Park: the idle zero EXIT learns with the valve shut is
/// the DPFE's rest, not the undriven line's 512 counts (32768 as a word).
fn warm_idle() -> Option<Session> {
    let mut s = exit()?;
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()));
    let zero = f64::from(word(&s, IDLE_ZERO)) / 64.0;
    assert!((zero - DPFE_REST_COUNTS).abs() <= 10.0, "idle zero {zero:.1} counts against the DPFE's rest {DPFE_REST_COUNTS:.1}");
    Some(s)
}

/// The loop settled where EXIT asks for EGR: over 5 s of reads every 0.5 s the duty word stays
/// off its cap and within 3 % of its mean with EGR asked for at every read, then the measured rate
/// is within 2 counts (0.5 %) of the desired on two reads in a row, and the plant passes a flow.
fn assert_loop_settled(s: &mut Session) {
    let mut duties = Vec::new();
    for _ in 0..10 {
        run(s, 0.5);
        assert!(byte(s, DESIRED) > 0, "EGR asked for: desired {}", byte(s, DESIRED));
        duties.push(word(s, DUTY));
    }
    let mean = duties.iter().map(|&d| f64::from(d)).sum::<f64>() / duties.len() as f64;
    assert!(duties.iter().all(|&d| d < CAP && d > 0), "the duty word off its cap and above 0: {duties:?}");
    assert!(duties.iter().all(|&d| (f64::from(d) - mean).abs() <= 0.03 * 32768.0), "the duty settled: {duties:?}");
    for _ in 0..2 {
        let (m, d) = (byte(s, MEASURED), byte(s, DESIRED));
        assert!((i16::from(m) - i16::from(d)).abs() <= 2, "measured {m} against desired {d} (0.25 % a count)");
        run(s, 0.5);
    }
    assert!(s.engine().unwrap().state.egr_flow().unwrap().flow > 0.0);
}

/// On the dyno, warm, held at 3000 rpm and 20 % throttle (inside the region the valve's area was
/// bounded on, S-EGR-NOTE section 8), in Park: once its EGR delay since the start has run (trace/p06.md section 1) EXIT asks for EGR, its regulator leaves the cap it sat
/// at with A/D 12 undriven (run d2-egr-drive) and settles, its measured rate meets its desired
/// one, and back at idle no EGR code is reported.
#[test]
fn exit_closes_its_egr_loop() {
    let Some(mut s) = warm_idle() else { return };
    s.execute(Command::Engine(eec_emu::session::EngineSettings { hold: Some(true), rpm: Some(3000.0), throttle: Some(20.0), ..Default::default() })).unwrap();
    // Wait, as a datalogger would, for EXIT to ask for EGR on two reads in a row (within 120 s),
    // then 15 s for the loop.
    let mut seen = 0;
    for _ in 0..120 {
        run(&mut s, 1.0);
        seen = if byte(&s, DESIRED) > 0 { seen + 1 } else { 0 };
        if seen == 2 {
            break;
        }
    }
    assert_eq!(seen, 2, "EXIT did not ask for EGR within 120 s at 3000 rpm and 20 %");
    run(&mut s, 15.0);
    assert_loop_settled(&mut s);
    s.execute(Command::Engine(eec_emu::session::EngineSettings { hold: Some(false), throttle: Some(0.0), ..Default::default() })).unwrap();
    run(&mut s, 20.0);
    assert!(egr_codes_reported(&s).is_empty(), "EGR codes reported: {:?}", egr_codes_reported(&s));
}

/// Run d2-egr-drive's own conditions (trace/p06-probes/d2-egr-drive.jsonl): D at 30 % for 34 s,
/// then a 15 % cruise (about 84 mph, 3120 rpm). BLOCKER: there the regulator limit-cycles between
/// about 15 % and its 90 % cap (period about 0.5 s) with the valve's lag at its 0.2 s
/// PLACEHOLDER (`[egr] response`, no source). As an experiment, a 0.05 s lag makes it bang-bang
/// and a 0.6 s lag holds it at 54 %: the cruise's stability rests on the unsourced lag, so it is
/// not chosen to pass this test. Open until the EVR's and valve's lag is sourced or traced.
#[test]
#[ignore = "blocker: the valve's lag ([egr] response) is an unsourced PLACEHOLDER and the d2 cruise's stability rests on it"]
fn exit_egr_loop_settles_on_the_d2_cruise() {
    let Some(mut s) = warm_idle() else { return };
    routine(&mut s, RoutineSource::Text("brake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\nwait 34\nthrottle 15\nwait 10\n".into()));
    assert_loop_settled(&mut s);
    routine(&mut s, RoutineSource::Text("throttle 0\nbrake 100\nwait 20\n".into()));
    assert!(egr_codes_reported(&s).is_empty(), "EGR codes reported after the drive: {:?}", egr_codes_reported(&s));
}

/// KOER on the car: the built-in routine, with EXIT's EGR step (self-test step 0x0A at 1600 rpm,
/// trace/p06.md section 3) seeing the DPFE's drop rise past 1:55E2 (1.12 kPa) as the valve
/// opens, so P1408 is not set.
#[test]
fn exit_koer_egr_step_passes() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Builtin("koer".into()));
    let rec = record_of(&s, "P1408");
    assert_eq!(byte(&s, rec) & 0x80, 0, "P1408 reported");
    // The monitor's own record for the step (0x157B, trace/p06.md section 3): its fault bit 5 clear.
    assert_eq!(byte(&s, 0x157B) & 0x20, 0, "P1408's monitor record failed: {:02X}", byte(&s, 0x157B));
}
