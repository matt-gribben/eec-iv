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

/// The ATAFF ledger puts MAF on ext:1 in driven_ad. An operator's request
/// must not change that sensor while the engine owns the line.
#[test]
fn a_manual_converter_setting_waits_for_the_engine_to_release_the_pin() {
    let Some(mut s) = ruth() else { return };
    let ext_word = |s: &Session| s.cpu().unwrap().bus.x65.as_ref().unwrap().converter_seen(1);
    let initial = ext_word(&s);
    let requested = initial ^ 0x1000;
    let setting = s.execute(Command::SetExt { channel: 1, counts: requested }).unwrap();
    assert_eq!(setting.get("applied").and_then(Value::as_bool), Some(false));
    assert_eq!(ext_word(&s), initial);
    let inputs = s.execute(Command::Inputs).unwrap();
    let converter = inputs.get("converter").unwrap();
    assert_ne!(converter.get("owned").and_then(Value::as_i64).unwrap() & 2, 0);
    assert_eq!(converter.get("requested").unwrap().as_list().unwrap()[1], Value::from(requested));
    s.execute(Command::Plant(PlantKind::None)).unwrap();
    assert_eq!(ext_word(&s), requested);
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

/// The A/C at a warm idle, as a routine a user runs: the request on, the module switches its
/// low fan at once and engages the compressor clutch after its 3 s on-delay (1:3816); the
/// compressor's load (the car file's `[ac]`, 15 N m, a PLACEHOLDER) is met by more idle air, and
/// the idle stays at the module's own target; the refrigerant's high side rises and, with the
/// fan running, stays under its switch's closing pressure. Request off: the clutch releases.
#[test]
fn ruth_ac_routine_raises_the_idle_air_against_the_compressor() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 90\nexpect not ac-clutch\nexpect idle-error -60..60\n", 150.0);
    let st = |s: &mut Session| s.execute(Command::Engine(Default::default())).unwrap();
    let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap();
    let before = st(&mut s);
    assert!(num(&before, "ac_head_kpa") > 500.0 && num(&before, "ac_head_kpa") < 650.0, "at rest the high side is at saturation at 20 degC: {before:?}");
    let r = s
        .execute(Command::Routine {
            source: RoutineSource::Text("ac on\nwait until ac-clutch timeout 10\nexpect fan\nwait 20\nexpect ac-clutch\nexpect not stalled\nexpect idle-error -60..60\nexpect not ac-high-pressure\n".into()),
            max_seconds: Some(60.0),
        })
        .unwrap();
    assert_eq!((r.get("status").and_then(Value::as_str), r.get("failed").and_then(Value::as_i64)), (Some("finished"), Some(0)), "{r:?}");
    // The routine put the request back when it ended; ask again through the session and read.
    s.execute(Command::Engine(EngineSettings { ac: Some(true), ..Default::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(15.0))).unwrap();
    let with = st(&mut s);
    assert_eq!(with.get("ac_clutch").and_then(Value::as_bool), Some(true), "{with:?}");
    assert!(num(&with, "airflow_kgh") > num(&before, "airflow_kgh") * 1.3, "idle air {:.1} kg/h, {:.1} with the compressor", num(&before, "airflow_kgh"), num(&with, "airflow_kgh"));
    assert!(num(&with, "ac_head_kpa") > num(&before, "ac_head_kpa") + 200.0, "the high side rises: {:.0} kPa", num(&with, "ac_head_kpa"));
    assert_eq!(byte(&s, 0x9E) & 0x04, 0, "R9E bit 2 clear: the clutch commanded");
    s.execute(Command::Engine(EngineSettings { ac: Some(false), ..Default::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    let after = st(&mut s);
    assert_eq!((after.get("ac_clutch").and_then(Value::as_bool), byte(&s, 0x9E) & 0x04), (Some(false), 0x04), "released: {after:?}");
    no_fault(&mut s, "after the A/C");
}

/// Steering against a load at idle: the pressure switch closes (R57 bit 4, 8:445F), the pump
/// loads the engine (the car file's `[steering]`, a PLACEHOLDER) and the idle holds; released,
/// the flag clears.
#[test]
fn ruth_steering_closes_its_pressure_switch_and_loads_the_engine() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 90\n", 150.0);
    assert_eq!(byte(&s, 0x57) & 0x10, 0, "wheels straight");
    let air = |s: &mut Session| s.execute(Command::Engine(Default::default())).unwrap().get("airflow_kgh").and_then(Value::as_f64).unwrap();
    let before = air(&mut s);
    routine(&mut s, "steer on\nwait 10\nexpect not stalled\nexpect idle-error -80..80\n", 30.0);
    // The routine released the wheel when it ended; steer again through the session and read.
    s.execute(Command::Engine(EngineSettings { steer: Some(true), ..Default::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(8.0))).unwrap();
    assert_eq!(byte(&s, 0x57) & 0x10, 0x10, "the steering load flag");
    let with = air(&mut s);
    assert!(with > before * 1.1, "idle air {before:.1} kg/h, {with:.1} steering");
    s.execute(Command::Engine(EngineSettings { steer: Some(false), ..Default::default() })).unwrap();
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    assert_eq!(byte(&s, 0x57) & 0x10, 0, "released");
    no_fault(&mut s, "after steering");
}

/// The runners are the engine's: on the Duratec file they move over its travel time after the
/// module's output and report their position, which the routine signal `runner` reads.
#[test]
fn ruth_runners_move_over_their_travel_time() {
    let Some(mut s) = ruth() else { return };
    routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nhold 1500\nrollers 60\nstart\nwait 3\nthrottle 20\nwait 10\nexpect runner 0..0\n", 60.0);
    routine(&mut s, "hold 4500\nthrottle 100\nwait until runner > 0 timeout 10\nwait 0.2\nexpect runner 0.1..0.9\nwait 1\nexpect runner 1..1\n", 60.0);
    assert_eq!((byte(&s, 0x9C) & 0x08, runner_pin_high(&s)), (0x08, Some(false)));
    no_fault(&mut s, "after the runners moved");
}
