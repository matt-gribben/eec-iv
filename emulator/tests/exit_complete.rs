//! EXIT (ABAR0, Scorpio Cosworth 2.9 24V BOB, EEC-V, automatic): the completeness checks of
//! `docs/agent-tools.md` section 6.4 on the repository's ledger.
//!
//! - **Nothing undefined.** After each built-in routine, run from a fresh load, `undefined` lists
//!   no lookup and read heat lists no calibration byte the ledger does not define; the same after
//!   two automatic drives through EXIT's own lever (the built-in drives, written for a manual
//!   gearbox, run on it too: their `gear` steps put the lever in D or N).
//! - **Every analogue input wired.** Each analogue signal has its class and its open,
//!   short-to-ground and short-to-reference levels; the module's internal reference (VCAL, A/D 1),
//!   which has no wire, is the one exception.
//! - **Every wire fault sets its code.** On a warm idle in Park (the HEGO circuit-high tests need
//!   their exhaust model warm, about 60 s), each fault the ledger gives an `expect` code for makes
//!   EXIT's own range test report that code: its record (code table 1:5878, records from 0x0900)
//!   takes the reported bit (byte 0 bit 7, r-obd.md section 1).
//! - **`reverify` passes** (every curve's pairs, scalar references, tables inside the image).
//!
//! Nothing here writes the module's RAM, calibration or code. The faults are wiring faults a car
//! can have (a connector pulled, a wire chafed to ground or to the 5 V reference).
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

fn routine(s: &mut Session, source: RoutineSource) -> Value {
    let r = s.execute(Command::Routine { source, max_seconds: Some(1800.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    r
}

/// The lookups `undefined` lists, and the calibration runs read heat lists that no entry
/// defines, after `source` from a fresh load.
fn undefined_after(source: RoutineSource) -> (Vec<String>, Vec<String>) {
    let Some(mut s) = exit() else { return (vec![], vec![]) };
    s.execute(Command::TrackReads { on: true }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, source);
    let u = s.execute(Command::Undefined { details: false }).unwrap();
    let lookups: Vec<String> = u.get("lookups").and_then(Value::as_list).unwrap().iter().map(|l| format!("{l:?}")).collect();
    let h = s.execute(Command::ReadHeat { lo: None, hi: None, undefined: true, limit: Some(20000) }).unwrap();
    let runs: Vec<String> = h.get("runs").and_then(Value::as_list).unwrap().iter().map(|r| format!("{}-{}", r.get("lo").and_then(Value::as_str).unwrap(), r.get("hi").and_then(Value::as_str).unwrap())).collect();
    (lookups, runs)
}

macro_rules! nothing_undefined {
    ($($name:ident => $source:expr;)*) => {$(
        #[test]
        fn $name() {
            let (lookups, runs) = undefined_after($source);
            assert!(lookups.is_empty(), "undefined lookups: {lookups:?}");
            assert!(runs.is_empty(), "calibration read and not defined: {runs:?}");
        }
    )*};
}

fn builtin(name: &str) -> RoutineSource {
    RoutineSource::Builtin(name.into())
}

/// A drive in D through the gears, a light cruise, a kickdown and an overrun to rest, then
/// reverse, manual 2 and manual 1, and back to Park.
const AUTO_DRIVE: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\nwait 40\nthrottle 12\nwait 30\nthrottle 100\nwait 8\nthrottle 0\nwait 25\nbrake 100\nwait 15\nlever N\nwait 3\nlever R\nwait 4\nlever N\nwait 2\nlever 2\nwait 2\nbrake 0\nthrottle 40\nwait 15\nthrottle 0\nbrake 100\nwait 10\nlever 1\nbrake 0\nthrottle 40\nwait 10\nthrottle 0\nbrake 100\nwait 8\nlever P\nwait 5\n";
/// A light cruise in D, a kickdown at speed and a long coast.
const AUTO_KICKDOWN: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 20\nwait 50\nthrottle 100\nwait 6\nthrottle 5\nwait 30\nthrottle 0\nwait 40\n";

nothing_undefined! {
    nothing_undefined_after_koeo => builtin("koeo");
    nothing_undefined_after_key_start => builtin("key-start");
    nothing_undefined_after_cold_start => builtin("cold-start");
    nothing_undefined_after_hot_restart => builtin("hot-restart");
    nothing_undefined_after_city_drive => builtin("city-drive");
    nothing_undefined_after_highway => builtin("highway");
    nothing_undefined_after_wot_pull => builtin("wot-pull");
    nothing_undefined_after_zero_to_sixty => builtin("zero-to-sixty");
    nothing_undefined_after_dyno_sweep => builtin("dyno-sweep");
    nothing_undefined_after_koer => builtin("koer");
    nothing_undefined_after_stall => builtin("stall");
    nothing_undefined_after_flood_clear => builtin("flood-clear");
    nothing_undefined_after_wire_fault_koeo => builtin("wire-fault-koeo");
    nothing_undefined_after_scan_codes => builtin("scan-codes");
    nothing_undefined_after_an_automatic_drive => RoutineSource::Text(AUTO_DRIVE.into());
    nothing_undefined_after_a_kickdown => RoutineSource::Text(AUTO_KICKDOWN.into());
    nothing_undefined_after_the_ac => RoutineSource::Text(AUTO_AC.into());
    nothing_undefined_after_the_ac_on_a_hot_day => RoutineSource::Text(AUTO_AC_HOT.into());
}

/// The driver's A/C (B1): at idle in P, then in D away at part throttle, a full-throttle burst
/// that cuts it, the return, a stop and the A/C off.
const AUTO_AC: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nac on\nwait 20\nbrake 100\nlever D\nwait 5\nbrake 0\nthrottle 20\nwait 20\nthrottle 100\nwait 5\nthrottle 15\nwait 15\nthrottle 0\nbrake 100\nwait 10\nac off\nwait 5\n";
/// The A/C at idle on a hot day (43 degC): the high side closes the pressure switch.
const AUTO_AC_HOT: &str = "ambient 43\nwarmup 1\nengine-temp 88\nstart\nwait 30\nac on\nwait 90\n";

/// Every analogue signal but the internal reference carries its wiring.
#[test]
fn every_analogue_input_is_wired() {
    let Some(mut s) = exit() else { return };
    let t = s.execute(Command::FaultTargets).unwrap();
    let targets = t.get("targets").and_then(Value::as_list).unwrap();
    assert!(targets.len() >= 14, "{targets:?}");
    let mut bare = Vec::new();
    for x in targets {
        let name = x.get("name").and_then(Value::as_str).unwrap();
        if name == "vcal" {
            continue;
        }
        let level = |k: &str| x.get(k).and_then(|l| l.get("counts")).and_then(Value::as_f64);
        if x.get("class").and_then(Value::as_str).is_none() || level("open").is_none() || level("short_ground").is_none() || level("short_vref").is_none() {
            bare.push(name.to_string());
        }
    }
    assert!(bare.is_empty(), "analogue inputs without class and three levels: {bare:?}");
}

/// The record of `code` (code table 1:5878, one word per record from 0x0900).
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

/// A warm idle in Park, the fault, and the seconds until EXIT reports `code` (its record's
/// reported bit, seen on two reads in a row), or `None` within `max` seconds.
fn fault_sets(target: &str, kind: &str, code: &str, max: f64) -> Option<f64> {
    let mut s = exit()?;
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    // The oxygen sensors' circuit-high tests run once the modelled exhaust passes 400 F (1:2554,
    // trace/p14.md section 13), which a warm idle does not reach: those are driven at a steady
    // 20 % in D instead.
    let setup = if target.starts_with("ego") { "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 20\nwait 30\n" } else { "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n" };
    routine(&mut s, RoutineSource::Text(setup.into()));
    let rec = record_of(&s, code);
    let reported = |s: &Session| s.cpu().unwrap().bus.peek8(rec) & 0x80 != 0;
    assert!(!reported(&s), "{code} reported before the fault");
    let spec = format!("{target} {kind}");
    let r = s.execute(Command::FaultAdd { spec: eec_emu::faults::parse_spec(&spec).unwrap() }).unwrap();
    assert_eq!(r.get("state").and_then(Value::as_str), Some("active"), "{spec}: {r:?}");
    let mut seen = false;
    for n in 0..(max * 4.0) as u32 {
        if reported(&s) {
            if seen {
                return Some(f64::from(n) / 4.0);
            }
            seen = true;
        }
        run(&mut s, 0.25);
    }
    None
}

macro_rules! wire_faults {
    ($($name:ident => ($target:expr, $kind:expr, $code:expr, $max:expr);)*) => {$(
        #[test]
        fn $name() {
            if exit().is_none() {
                return;
            }
            let t = fault_sets($target, $kind, $code, $max);
            assert!(t.is_some(), "{} {}: {} not reported within {} s", $target, $kind, $code, $max);
        }
    )*};
}

// Every `expect` code of the ledger's analogue signals, with a bound above the persistence the
// trace measured (trace/p02.md section 3: about 5 s for the temperatures and the range sensor,
// 1.1 s for TP, 6.3 s for the MAF; the HEGO circuit tests 60 s once their exhaust model is warm).
wire_faults! {
    ect_open_sets_p0118 => ("ect", "open", "P0118", 15.0);
    ect_short_ground_sets_p0117 => ("ect", "short-ground", "P0117", 15.0);
    ect_short_vref_sets_p0118 => ("ect", "short-vref", "P0118", 15.0);
    act_open_sets_p0113 => ("act", "open", "P0113", 15.0);
    act_short_ground_sets_p0112 => ("act", "short-ground", "P0112", 15.0);
    act_short_vref_sets_p0113 => ("act", "short-vref", "P0113", 15.0);
    tft_open_sets_p0713 => ("tft", "open", "P0713", 15.0);
    tft_short_ground_sets_p0712 => ("tft", "short-ground", "P0712", 15.0);
    tft_short_vref_sets_p0713 => ("tft", "short-vref", "P0713", 15.0);
    tp_open_sets_p0122 => ("tp", "open", "P0122", 10.0);
    tp_short_ground_sets_p0122 => ("tp", "short-ground", "P0122", 10.0);
    tp_short_vref_sets_p0123 => ("tp", "short-vref", "P0123", 10.0);
    maf_short_vref_sets_p0103 => ("maf", "short-vref", "P0103", 15.0);
    range_open_sets_p0708 => ("range", "open", "P0708", 15.0);
    range_short_ground_sets_p0707 => ("range", "short-ground", "P0707", 15.0);
    range_short_vref_sets_p0708 => ("range", "short-vref", "P0708", 15.0);
    dpfe_open_sets_p1400 => ("dpfe", "open", "P1400", 10.0);
    dpfe_short_ground_sets_p1400 => ("dpfe", "short-ground", "P1400", 10.0);
    dpfe_short_vref_sets_p1401 => ("dpfe", "short-vref", "P1401", 10.0);
    ego1_short_vref_sets_p0132 => ("ego1", "short-vref", "P0132", 120.0);
    ego2_short_vref_sets_p0152 => ("ego2", "short-vref", "P0152", 120.0);
    ego3_short_vref_sets_p0138 => ("ego3", "short-vref", "P0138", 180.0);
    ego4_short_vref_sets_p0158 => ("ego4", "short-vref", "P0158", 180.0);
    epc_monitor_open_sets_p1747 => ("epc_monitor", "open", "P1747", 60.0);
    epc_monitor_short_ground_sets_p1747 => ("epc_monitor", "short-ground", "P1747", 60.0);
}

/// The MAF's low-range code is tested only off idle: with the wire shorted to ground at part
/// throttle in D, EXIT reports P0102 and runs on its throttle air.
#[test]
fn maf_short_ground_off_idle_sets_p0102() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\nbrake 100\nlever D\nwait 3\nbrake 0\nthrottle 20\nwait 10\n".into()));
    let rec = record_of(&s, "P0102");
    s.execute(Command::FaultAdd { spec: eec_emu::faults::parse_spec("maf short-ground").unwrap() }).unwrap();
    let mut t = None;
    for n in 0..80 {
        if s.cpu().unwrap().bus.peek8(rec) & 0x80 != 0 {
            t = Some(n);
            break;
        }
        run(&mut s, 0.25);
    }
    assert!(t.is_some(), "P0102 not reported in 20 s at 20 % throttle with the MAF wire grounded");
}

#[test]
fn reverify_passes() {
    let Some(s) = exit() else { return };
    let no_logs = |_: &mut Session, _: &str, _: &std::path::Path| -> Result<(String, Value), String> { unreachable!("logs off") };
    let r = s.reverify(None, false, &[], &no_logs).unwrap();
    assert_eq!(r.get("passed"), Some(&Value::Bool(true)), "{:?}", r.get("failed"));
    assert!(r.get("checks").and_then(Value::as_f64).unwrap() > 1500.0);
}

/// The profiles section 6.3 asks for, beyond those exit.rs, exit_obd.rs and exit_trans.rs prove:
/// the capability list, `cal` (the plant's curves by role from the definition) and `labels`.
#[test]
fn the_profile_declares_every_capability_the_code_supports() {
    let Some(mut s) = exit() else { return };
    let info = s.execute(Command::Info).unwrap();
    let caps: Vec<&str> = info.get("capabilities").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_str).collect();
    for c in ["definition", "cal", "labels", "dashboard", "bench", "engine", "phase", "pats", "key_cycle", "obd", "scan", "faults", "hlos"] {
        assert!(caps.contains(&c), "{c} in {caps:?}");
    }
    let views = common::library().cal_ledgers();
    let v = views.iter().find(|v| v.strategy == "ABAR0").expect("EXIT's cal view");
    assert_eq!(v.catch, "EXIT");
    assert!(v.curves.len() >= 3, "the MAF, thermistor and injector offset curves by role");
}

/// The phase profile (trace/p17.md section 4): the key turned on shows power-up (0x1618 below
/// 1:30DE), then the pump's prime (R60 bit 3 with no PIP, 1 s), then key-on; the start cranks and
/// runs, and the after-start enrichment follows (1:29EC by the seconds since start): the built-in
/// key-start routine's own checks.
#[test]
fn the_key_start_routine_follows_exits_phases() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = routine(&mut s, builtin("key-start"));
    assert_eq!((r.get("failed").and_then(Value::as_f64), r.get("passed").and_then(Value::as_f64)), (Some(0.0), Some(5.0)), "{r:?}");
}

/// The built-in 0-60 run, written for a manual, on EXIT's automatic: its `launch` is only noted
/// (no clutch to slip), its `gear` steps put the lever in D and then N, the box shifts itself and
/// the timer stops at 60 mph inside the routine's 30 s.
#[test]
fn the_built_in_zero_to_sixty_runs_on_the_automatic() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = routine(&mut s, builtin("zero-to-sixty"));
    assert_eq!((r.get("failed").and_then(Value::as_f64), r.get("passed").and_then(Value::as_f64)), (Some(0.0), Some(2.0)), "{r:?}");
    let log = format!("{:?}", r.get("log"));
    assert!(log.contains("gear 1: lever D") && log.contains("gear N: lever N"), "{log}");
}

/// A 20 C start: after-start (the enrichment 1:29EC by the seconds since start, whose all-zero
/// row is reached at 255 s through 1:21A4), with the chain giving the oxygen sensor wait as the
/// open-loop reason, then closed loop (Rcd bit 1) once Re7 bit 5 sets by the start coolant through
/// 1:24CA (about 110 s, trace/p03.md section 8), before the enrichment has run out: EXIT goes from
/// after-start straight to closed loop.
#[test]
fn a_cool_start_goes_from_after_start_to_closed_loop() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = "ambient 20\nwarmup 1\nengine-temp 20\nstart\nwait until phase after-start timeout 10\nexpect phase after-start\nwait 30\nexpect phase after-start\nwait until phase closed-loop timeout 300\nexpect phase closed-loop\n";
    let r = routine(&mut s, RoutineSource::Text(text.into()));
    assert_eq!(r.get("failed").and_then(Value::as_f64), Some(0.0), "{r:?}");
}

/// The limp-home (HLOS) profile: with the module's count writes to the DUCE stopped (what a stalled
/// processor gives) the DUCE runs out and takes over.
#[test]
fn stopping_the_hlos_writes_enters_limp_home() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\n".into()));
    assert_eq!(s.hlos(), Some((false, false)));
    s.execute(Command::StopHlosWrites { on: true }).unwrap();
    run(&mut s, 0.2);
    assert_eq!(s.hlos(), Some((true, true)), "the countdown ran out");
}

/// The mode switch at rest and the driver's switches: with the winter contact open EXIT starts in
/// 1st (code 2) at rest in D, and the brake pedal reaches its input (Re8 bit 1 from LSI B bit 0,
/// trace/p13.md).
#[test]
fn the_switch_inputs_follow_the_driver() {
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\nbrake 100\nlever D\nwait 3\n".into()));
    let byte = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    assert_eq!(byte(&s, 0x1201), 0x02, "1st at rest in D");
    assert!(byte(&s, 0x00E8) & 0x02 != 0, "brake on");
    routine(&mut s, RoutineSource::Text("brake 0\nwait 1\n".into()));
    assert!(byte(&s, 0x00E8) & 0x02 == 0, "brake off");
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
        run(s, 0.01);
    }
    panic!("{what}: not within {max} s");
}

/// The A/C at a warm idle in P (trace/p13.md sections 11 and 12, runs trace/b1-probes): the
/// driver's request reaches Re8 bit 2, the clutch request engages after 1:31B6 (Re8 bit 3), HSO 13
/// goes low and the plant's compressor engages; the module adds its A/C idle air (0x1184) and holds
/// the idle within 60 rpm against the compressor; the low fan follows the A/C. On a hot day (43
/// degC, a real summer condition) the high side closes the pressure switch (LSI B bit 1, R67 bit
/// 4), which brings the high fan with the coolant below its own high-fan threshold. Request off:
/// HSO 13 high and the compressor stops.
#[test]
fn exit_engages_its_ac_clutch() {
    let byte = |s: &Session, a: u16| s.cpu().unwrap().bus.peek8(a);
    let word = |s: &Session, a: u16| u16::from(byte(s, a)) | u16::from(byte(s, a + 1)) << 8;
    let hso13_low = |s: &Session| eec_emu::ledger::Pin::Hso(13).reading(&s.cpu().unwrap().bus) == eec_emu::ledger::PinReading::Level(false);
    let clutch = |s: &Session| s.engine().unwrap().state.ac_clutch;
    let ac = |s: &mut Session, on: bool| {
        s.execute(Command::Engine(eec_emu::session::EngineSettings { ac: Some(on), ..Default::default() })).unwrap();
    };
    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()));
    assert!(byte(&s, 0x00E8) & 0x0C == 0 && !hso13_low(&s) && !clutch(&s), "no request, no clutch");
    assert!(!s.engine().unwrap().state.fan_on && byte(&s, 0x0067) & 0x10 == 0, "fans off, the pressure switch open");
    ac(&mut s, true);
    let seen = wait_for(&mut s, 1.0, "the request", |s| byte(s, 0x00E8) & 0x04 != 0);
    assert!(seen < 0.1, "Re8 bit 2 after {seen} s");
    let engaged = wait_for(&mut s, 5.0, "the clutch", |s| byte(s, 0x00E8) & 0x08 != 0 && hso13_low(s) && clutch(s));
    assert!((1.9..2.6).contains(&engaged), "engaged {engaged} s after the request (1:31B6, 2253 ms)");
    routine(&mut s, RoutineSource::Text("wait 20\nexpect ac-clutch\nexpect not stalled\nexpect idle-error -60..60\nexpect fan\n".into()));
    assert!(word(&s, 0x1184) > 0, "the A/C idle air 0x1184");
    assert_eq!((byte(&s, 0x0064) & 0x10, word(&s, 0x0F52)), (0x10, 0xFFFF), "the low fan for the A/C");
    assert_eq!(byte(&s, 0x0067) & 0x10, 0, "the pressure switch still open at 20 degC");
    ac(&mut s, false);
    wait_for(&mut s, 1.0, "the clutch released", |s| !hso13_low(s) && !clutch(s));

    let Some(mut s) = exit() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    routine(&mut s, RoutineSource::Text("ambient 43\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()));
    ac(&mut s, true);
    wait_for(&mut s, 180.0, "the pressure switch", |s| byte(s, 0x0067) & 0x10 != 0 && s.engine().unwrap().state.ac_high_pressure);
    wait_for(&mut s, 10.0, "the high fan", |s| byte(s, 0x0064) & 0x08 != 0 && word(s, 0x0F56) == 0xFFFF);
    // Coolant (0x006A, 2 degF a count) below 1:31DC (224 degF): the switch brought the fan.
    assert!(byte(&s, 0x006A) < 112, "coolant {} degF", u16::from(byte(&s, 0x006A)) * 2);
}
