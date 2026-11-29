//! RUTH (ATAFF) full build R9: the inputs that had no plant mechanism, each through its ledger
//! (`research/05-hardware-io/ataff-definition/r9-inputs.md`): the intake-runner and purge-valve
//! monitors following their outputs, the EGR pressure feedback at its rest level, the register
//! device, the switch inputs and the engine-off timer behind the I/O expander.
//!
//! Every check reads the module's RAM as a datalogger would, on real conditions: a warm idle, a
//! dyno pull, a drive, a key-off soak.
mod common;

use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str, max: f64) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(max) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    s.cpu().unwrap().bus.peek16(a)
}

/// The fault records of P1309 (the device behind the expander), P1518 (the intake-runner
/// monitor) and P0443 (the purge-valve monitor): 0x2800 at rest, 0x28C1 pending, 0x80A0 stored
/// (r2-io-monitors.md section 1).
const RECORDS: [(u16, &str); 3] = [(0x09E4, "P1309"), (0x0946, "P1518"), (0x0974, "P0443")];

fn no_fault(s: &mut Session, when: &str) {
    for (a, code) in RECORDS {
        assert_eq!(word(s, a), 0x2800, "{code} record at 0x{a:04X}, {when}");
    }
    let codes = s.execute(Command::StoredCodes).unwrap();
    assert!(matches!(codes.get("codes"), Some(Value::List(c)) if c.is_empty()), "{when}: {codes:?}");
}

/// The runner monitor word 0x1130 as its windows sort it (1:2374-1:237A, 8:EFEF): `Some(true)`
/// in the high window (0x51C0-0xFFC0), `Some(false)` in the low one (0-0x5180).
fn runner_pin_high(s: &Session) -> Option<bool> {
    match word(s, 0x1130) {
        0x51C0..=0xFFC0 => Some(true),
        0..=0x5180 => Some(false),
        _ => None,
    }
}

/// A warm idle sets none of P1309, P1518 and P0443, and each monitor reads what its output asks:
/// the runner line high with R9C bit 3 clear, the purge line above the module's own "valve off"
/// threshold 0x141E with the purge duty 0, the EGR feedback at the module's own rest value.
/// Before R9 all three records were pending after this idle.
#[test]
fn ruth_warm_idle_sets_no_monitor_code() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 90\n", 150.0);
    no_fault(&mut s, "after 90 s of warm idle");
    assert_eq!(byte(&s, 0x9C) & 0x08, 0, "the runner output is off at idle");
    assert_eq!(runner_pin_high(&s), Some(true), "the runner line 0x{:04X} is high with the output off", word(&s, 0x1130));
    assert_eq!(word(&s, 0x1112), 0, "no purge at this idle");
    assert!(word(&s, 0x0372) > word(&s, 0x141E), "the purge line 0x{:04X} above the off threshold 0x{:04X}", word(&s, 0x0372), word(&s, 0x141E));
    // The feedback rests where the module's own default puts it (1:484A = 0x3340), and its
    // learned rest value 0x08A0 agrees.
    assert_eq!((word(&s, 0x036C), word(&s, 0x08A0)), (0x3340, 0x3340), "the EGR feedback and its learned rest value");
}

/// On the dyno the runner output comes on at speed and load, and the monitor line follows it
/// low; back at part load it goes off and the line goes high. No code either way.
#[test]
fn ruth_runner_monitor_follows_the_runner_output() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nhold 1500\nrollers 60\nstart\nwait 3\nthrottle 20\nwait 10\n", 60.0);
    assert_eq!((byte(&s, 0x9C) & 0x08, runner_pin_high(&s)), (0, Some(true)), "1500 rpm: off and high");
    routine(&mut s, "hold 4500\nthrottle 100\nwait 6\n", 60.0);
    assert_eq!((byte(&s, 0x9C) & 0x08, runner_pin_high(&s)), (0x08, Some(false)), "4500 rpm wide open: on and low (0x{:04X})", word(&s, 0x1130));
    routine(&mut s, "hold 2000\nthrottle 15\nwait 10\n", 60.0);
    assert_eq!((byte(&s, 0x9C) & 0x08, runner_pin_high(&s)), (0, Some(true)), "2000 rpm: off and high again");
    no_fault(&mut s, "after the pull");
}

/// A drive through the gears to 45 mph, a cruise, a hard pull, a coast with the fuel cut and a
/// stop in neutral: the purge valve works (its duty word 0x1112 moves and the monitor line reads
/// the mean of the valve's two levels), and none of the three codes is set or pending.
#[test]
fn ruth_drive_sets_no_monitor_code() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 90\n", 150.0);
    routine(
        &mut s,
        "gear 1\nthrottle 25 over 1\nwait until mph >= 12 timeout 30\ngear 2\nthrottle 30\nwait until mph >= 25 timeout 30\ngear 3\nthrottle 25\nwait until mph >= 45 timeout 60\ngear 4\nthrottle 18\nwait 60\n",
        300.0,
    );
    // Purge: wait, as a datalogger would, for the module to open the valve on the cruise.
    let mut waited = 0;
    while word(&s, 0x1112) == 0 {
        s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        waited += 1;
        assert!(waited < 120, "no purge in 120 s more of cruise");
    }
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let (duty, line) = (word(&s, 0x1112), word(&s, 0x0372));
    assert!(duty > 0 && line < 0xB000, "the purge line 0x{line:04X} falls below its off level with the duty 0x{duty:04X}");
    routine(&mut s, "throttle 60\nwait 6\nthrottle 15\nwait 20\nthrottle 0\nwait 8\ngear N\nwait 20\n", 200.0);
    let st = s.execute(Command::Engine(Default::default())).unwrap();
    assert_eq!(st.get("stalled").and_then(Value::as_bool), Some(false), "{st:?}");
    no_fault(&mut s, "after the drive");
}

/// The brake pedal and the A/C request reach the module through the expander's switch inputs:
/// LSI B bit 3 into Rc1 bit 3 and R6A bit 5 (8:3730), bit 4 into Rc1 bit 4 and Rad bit 3
/// (8:CB4C). With the A/C asked for the module raises its idle air. Both go back when released.
#[test]
fn ruth_reads_its_brake_and_ac_switches() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n", 60.0);
    assert_eq!((byte(&s, 0xC1) & 0x18, byte(&s, 0x6A) & 0x20, byte(&s, 0xAD) & 0x08), (0, 0, 0), "both switches off");
    let set = |s: &mut Session, e: EngineSettings, seconds: f64| {
        s.execute(Command::Engine(e)).unwrap();
        s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
    };
    set(&mut s, EngineSettings { brake: Some(40.0), ..Default::default() }, 1.0);
    assert_eq!((byte(&s, 0xC1) & 0x18, byte(&s, 0x6A) & 0x20), (0x08, 0x20), "the brake switch");
    let air = |s: &mut Session| s.execute(Command::Engine(Default::default())).unwrap().get("airflow_kgh").and_then(Value::as_f64).unwrap();
    let before = air(&mut s);
    set(&mut s, EngineSettings { brake: Some(0.0), ac: Some(true), ..Default::default() }, 3.0);
    assert_eq!((byte(&s, 0xC1) & 0x18, byte(&s, 0x6A) & 0x20, byte(&s, 0xAD) & 0x08), (0x10, 0, 0x08), "the A/C demand");
    let with_ac = air(&mut s);
    assert!(with_ac > before * 1.05, "idle air {before:.1} kg/h, {with_ac:.1} with the A/C asked for");
    set(&mut s, EngineSettings { ac: Some(false), ..Default::default() }, 2.0);
    assert_eq!((byte(&s, 0xC1) & 0x18, byte(&s, 0xAD) & 0x08), (0, 0), "released");
    no_fault(&mut s, "after the switches");
}

/// The engine-off timer: after ten minutes with the key off the boot reads the time from the
/// expander (0x12F0, minutes; 9 for 10: the module's arithmetic truncates, r9-inputs.md section
/// 5) and adds it to the accumulator task 44 reads (0x08EA). The plant's own soak from an 88 degC
/// idle in a 20 degC shop leaves the coolant near 84 degC and the intake air near 40 degC, where
/// the temperature term of the hot-restart factor is 0 (table 1:325E's first row), so 0x1220
/// stays 0: a mild soak, no correction.
#[test]
fn ruth_reads_its_engine_off_timer_after_a_soak() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n", 60.0);
    assert_eq!((word(&s, 0x12F0), word(&s, 0x08EA)), (0, 0), "no key cycle yet");
    routine(&mut s, "key off\nwait 600\nkey on\nwait 2\n", 700.0);
    assert_eq!((word(&s, 0x12F0), word(&s, 0x08EA)), (9, 9), "ten minutes off");
    routine(&mut s, "start\nwait 10\n", 60.0);
    assert_eq!((word(&s, 0x1220), word(&s, 0x06B8)), (0, 0x1000), "a mild soak: no hot-restart correction");
    no_fault(&mut s, "after the restart");
}

/// The hot-restart factor acts on a heat-soaked restart. The condition, named: a hot day (35
/// degC), an engine stopped at 95 degC and left 15 minutes, then restarted with its coolant at
/// 106 degC and its intake air at 92 degC, as heat soak leaves an engine bay. The plant's own
/// key-off model does not reach those temperatures (one thermal lump, no after-boil: r9-inputs.md
/// section 8), so the test sets them as the restart's condition, the session's hot-restart
/// control. With the timer at 15 minutes the factor 0x1220 is non-zero, the injector constant
/// 0x06B8 is 0x1000 plus it, and it has decayed to nothing 90 s later (table 1:3290 against the
/// time since the start).
#[test]
fn ruth_hot_restart_factor_acts_after_a_heat_soak() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 35\nwarmup 1\nengine-temp 95\nstart\nwait 30\nkey off\nwait 900\n", 1000.0);
    s.execute(Command::Engine(EngineSettings { coolant: Some(106.0), intake_air: Some(92.0), ..Default::default() })).unwrap();
    routine(&mut s, "key on\nwait 2\nstart\nwait 8\n", 60.0);
    let (minutes, factor) = (word(&s, 0x08EA), word(&s, 0x1220));
    assert_eq!(minutes, 15, "fifteen minutes off");
    assert!(factor > 100, "the hot-restart factor 0x1220 = {factor}");
    assert_eq!(word(&s, 0x06B8), 0x1000 + factor, "the injector constant carries it");
    s.execute(Command::Run(RunLength::Seconds(90.0))).unwrap();
    assert_eq!((word(&s, 0x1220), word(&s, 0x06B8)), (0, 0x1000), "gone 100 s after the start");
    let st = s.execute(Command::Engine(Default::default())).unwrap();
    assert_eq!(st.get("stalled").and_then(Value::as_bool), Some(false), "{st:?}");
}
