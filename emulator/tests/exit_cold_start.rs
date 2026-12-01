//! EXIT (ABAR0, 1995-98 Scorpio Cosworth 2.9 24V BOB, EEC-V) started cold on its own engine
//! file: plan `bob-plant-models.md` piece 4, build B4 (pulse-mass saturation, Qi Ma 2005 Eq. 2.18,
//! with the film law refitted with it in; emulator/docs/plans/evidence/cold-start/exit-cold-stall.md
//! section 5).
//!
//! - **The built-in cold-start routine passes**, unedited (−7 °C soak, start, idle and warm-up).
//! - **The run-up is inside Ma's measured one.** From a −7 °C soak with the key held in Start, the
//!   module leaves crank (its crank flag Rdd bit 7 clears: 8:29EF, rpm above 1:3B58's 275 rpm with
//!   the PIP count past 1:3B55; trace/p01.md section 5) and the engine passes 1000 rpm within 8
//!   firing events of the first that burns: Ma Fig. 2.9 (p. 46) shows speed passing 1000 rpm within
//!   3 to 8 firing events of the first.
//!
//!   Why events, not engine cycles or time, on a V6 against Ma's I-4: Ma frames the run-up by
//!   combustion event. Fig. 2.9 plots speed against "Event", and p. 4 says "one combustion event
//!   can accelerate the crankshaft speed from 200 RPM to 800 RPM almost instantly". He gives no
//!   per-cycle or per-second measure of the run-up. The only scaling he draws between engines is
//!   qualitative: for V-8s "because of larger inertia" (p. 133). So the source does not support
//!   converting the criterion to cycles, and the 8 events stand (re-read 2026-12-01).
//!
//! The car is soaked as a cold car stands (ambient, coolant, oil and intake air at the
//! temperature) and observed as a datalogger would: the engine's speed and firings, the module's
//! RAM. Nothing writes the module's RAM, calibration or code.
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

/// EXIT's crank flag: Rdd bit 7 (ledger row at 8:29EF; trace/p06.md section 10).
const CRANK_FLAG: u16 = 0x00DD;

fn exit() -> Option<Session> {
    let rom = common::required("ABAR0/roms/EXIT.bin")?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "EXIT.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

/// The built-in `routines/cold-start.routine`, as shipped, passes on EXIT.
#[test]
fn exit_cold_start_routine_passes() {
    let Some(mut s) = exit() else { return };
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("cold-start".into()), max_seconds: Some(1800.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!(r.get("failed").and_then(Value::as_f64), Some(0.0), "{r:?}");
}

/// What a start from a `temp` soak shows, read every 2 ms from the key for up to `secs`: the
/// firing events (sparks) from the first that burns, counted to the first read with the crank
/// flag clear and to the first read at 1000 rpm or more; and whether it was running at the end.
struct RunUp {
    to_leave_crank: Option<usize>,
    to_1000_rpm: Option<usize>,
    running_at_end: bool,
}

fn run_up(temp: f64, secs: f64) -> Option<RunUp> {
    let mut s = exit()?;
    let soak = format!("ambient {temp}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n");
    s.execute(Command::Routine { source: RoutineSource::Text(soak), max_seconds: Some(30.0) }).unwrap();
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let (mut last_state, mut counted) = (0u64, None::<usize>);
    let (mut to_leave_crank, mut to_1000_rpm) = (None, None);
    let mut t = 0.0;
    while t < secs {
        s.execute(Command::Run(RunLength::Seconds(0.002))).unwrap();
        t += 0.002;
        let crank = s.cpu().unwrap().bus.peek8(CRANK_FLAG) & 0x80 != 0;
        let e = s.engine().unwrap();
        for f in e.firings().filter(|f| f.state > last_state) {
            match counted.as_mut() {
                Some(n) => *n += 1,
                None if f.burn > 0.0 => counted = Some(1),
                None => {}
            }
        }
        last_state = e.firings().next_back().map_or(last_state, |f| f.state.max(last_state));
        if let Some(n) = counted {
            if to_leave_crank.is_none() && !crank {
                to_leave_crank = Some(n);
            }
            if to_1000_rpm.is_none() && e.state.rpm >= 1000.0 {
                to_1000_rpm = Some(n);
            }
        }
    }
    let e = s.engine().unwrap();
    Some(RunUp { to_leave_crank, to_1000_rpm, running_at_end: !e.state.stalled && e.state.rpm > 400.0 })
}

/// From a −7 °C soak EXIT leaves crank and passes 1000 rpm within 8 firing events of its first
/// (Ma 2005 Fig. 2.9).
#[test]
fn exit_leaves_crank_within_the_measured_run_up() {
    let Some(r) = run_up(-7.0, 4.0) else { return };
    eprintln!("-7 C: left crank after {:?} firing events, 1000 rpm after {:?}, running {}", r.to_leave_crank, r.to_1000_rpm, r.running_at_end);
    assert!(r.running_at_end, "EXIT stalled from -7 C");
    let (Some(leave), Some(k1000)) = (r.to_leave_crank, r.to_1000_rpm) else { panic!("left crank after {:?} firings, 1000 rpm after {:?}", r.to_leave_crank, r.to_1000_rpm) };
    assert!(leave <= 8 && k1000 <= 8, "left crank after {leave} firing events, 1000 rpm after {k1000} (Ma Fig. 2.9: 3 to 8)");
}
