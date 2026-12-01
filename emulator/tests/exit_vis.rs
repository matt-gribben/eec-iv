//! EXIT (ABAR0) drives the BOB's variable intake (VIS) through the plant's vacuum chain: its
//! output (LSO A bit 4, the ledger's output-only `runner` row), the normally closed solenoid,
//! the manifold's vacuum stored behind the check valve in the canister, the actuator and the
//! secondary ducts (`definitions/engines/ford-cosworth-bob-2.9-24v.toml`, `[induction] runner_*`;
//! research `05-hardware-io/abar0-definition/trace/r5-vis.md`). The plant's two conditions on the
//! chain, the solenoid held open and the hose off, are what a real car with that fault shows.
//!
//! Every run is a warm start and an idle (the canister fills from the manifold), then dyno holds
//! at full throttle, a real test-cell condition. Each hold waits until the runners have settled
//! (the same position on two reads 0.25 s apart) before it reads the plant. Nothing writes the
//! module's RAM, calibration or code.

mod common;

use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    Some(s)
}

/// One full-throttle hold.
#[derive(Debug, Clone, Copy)]
struct Hold {
    rpm: f64,
    position: f64,
    vacuum_kpa: f64,
    map_kpa: f64,
    torque: f64,
}

/// The engine plant's status.
fn status(s: &mut Session) -> Value {
    s.execute(Command::Engine(EngineSettings::default())).unwrap()
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("{k}: {v:?}"))
}

/// Speeds clear of EXIT's band edges (1950/2000, 3350/3400, 4975/5025, 6050/6100 rpm) by 150.
const SPEEDS: [f64; 16] = [1500.0, 1750.0, 2250.0, 2500.0, 2750.0, 3000.0, 3250.0, 3750.0, 4000.0, 4250.0, 4500.0, 4750.0, 5250.0, 5500.0, 5750.0, 6000.0];

/// Where EXIT's schedule closes the ducts at full throttle, warm (r5-vis.md section 1.5, FACT).
fn scheduled_closed(rpm: f64) -> bool {
    (2000.0..3400.0).contains(&rpm) || (5025.0..6100.0).contains(&rpm)
}

/// Full-throttle holds rising through `SPEEDS`.
fn sweep(s: &mut Session) -> Vec<Hold> {
    SPEEDS
        .iter()
        .map(|&rpm| {
            s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(100.0), ..Default::default() })).unwrap();
            s.execute(Command::Run(RunLength::Seconds(1.5))).unwrap();
            let mut last = num(&status(s), "runner_position");
            for _ in 0..12 {
                s.execute(Command::Run(RunLength::Seconds(0.25))).unwrap();
                let now = num(&status(s), "runner_position");
                if now == last {
                    break;
                }
                last = now;
            }
            let st = status(s);
            Hold { rpm, position: num(&st, "runner_position"), vacuum_kpa: num(&st, "runner_vacuum_kpa"), map_kpa: num(&st, "map_kpa"), torque: num(&st, "torque_nm") }
        })
        .collect()
}

/// The runners follow EXIT's bands: ducts closed (moved) at 2250-3250 and 5250-6000 rpm, open
/// (at rest) elsewhere. While closed the actuator holds a stroke's vacuum (over the file's 25 kPa)
/// with the manifold within 5 kPa of the air: the canister's, behind its check valve.
#[test]
fn exit_moves_the_bob_runners_in_its_bands_through_the_vacuum_chain() {
    let Some(mut s) = exit() else { return };
    let holds = sweep(&mut s);
    for h in &holds {
        let want = if scheduled_closed(h.rpm) { 1.0 } else { 0.0 };
        assert_eq!(h.position, want, "{h:?}: {holds:?}");
        if want == 1.0 {
            assert!(h.vacuum_kpa > 25.0 && h.map_kpa > 95.0, "{h:?}");
        } else {
            assert_eq!(h.vacuum_kpa, 0.0, "{h:?}");
        }
    }
}

/// The two conditions against the module's own schedule, sweep by sweep. Held open, the
/// solenoid feeds the actuator the canister's vacuum at every speed, so the ducts stay closed:
/// where EXIT would have them open (4000-4750 rpm) the engine breathes the closed curve and makes
/// at least 5 % less torque (the chart's open / closed ratio there is 1.09-1.20); where EXIT
/// closes them it makes the same torque within 1 %. With the hose off the actuator rests on its
/// spring, the ducts open at every speed: where EXIT closes them (2750-3250 rpm) the engine makes
/// at least 3 % less (ratio 0.92 at 3000 rpm), and the same where EXIT opens them.
#[test]
fn the_runner_solenoid_held_open_and_the_hose_off_hold_the_ducts() {
    let Some(mut s) = exit() else { return };
    let scheduled = sweep(&mut s);
    let mut held = exit().unwrap();
    held.execute(Command::Engine(EngineSettings { runner_solenoid_held_open: Some(true), ..Default::default() })).unwrap();
    let held = sweep(&mut held);
    let mut hose = exit().unwrap();
    hose.execute(Command::Engine(EngineSettings { runner_vacuum_hose_off: Some(true), ..Default::default() })).unwrap();
    let hose = sweep(&mut hose);
    for ((a, h), o) in scheduled.iter().zip(&held).zip(&hose) {
        eprintln!("{:.0} rpm: scheduled {:.1} N m ({}), held open {:.1}, hose off {:.1}", a.rpm, a.torque, a.position, h.torque, o.torque);
        assert_eq!((h.position, o.position, o.vacuum_kpa), (1.0, 0.0, 0.0), "{h:?} {o:?}");
        assert!(h.vacuum_kpa > 25.0, "{h:?}");
        if scheduled_closed(a.rpm) {
            assert!((h.torque / a.torque - 1.0).abs() < 0.01, "{a:?} {h:?}");
            if (2750.0..3400.0).contains(&a.rpm) {
                assert!(o.torque < 0.97 * a.torque, "{a:?} {o:?}");
            }
        } else {
            assert!((o.torque / a.torque - 1.0).abs() < 0.01, "{a:?} {o:?}");
            if (4000.0..4800.0).contains(&a.rpm) {
                assert!(h.torque < 0.95 * a.torque, "{a:?} {h:?}");
            }
        }
    }
}

/// The conditions are refused on an engine whose runners have no vacuum actuator: RUTH's own
/// Duratec (its runners follow the module's output directly).
#[test]
fn the_runner_conditions_need_a_vacuum_actuator() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    for set in [EngineSettings { runner_solenoid_held_open: Some(true), ..Default::default() }, EngineSettings { runner_vacuum_hose_off: Some(true), ..Default::default() }] {
        let e = s.execute(Command::Engine(set)).unwrap_err();
        assert!(format!("{e:?}").contains("no vacuum actuator"), "{e:?}");
    }
}
