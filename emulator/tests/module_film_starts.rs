//! Build B5 (plan `bob-plant-models.md` answer 13; emulator/docs/plans/evidence/cold-start/
//! module-film-models.md and its section 6 for this build): the 5.0's and the Duratec's cold port
//! film from their own modules (A9L, RUTH), with the pulse-mass saturation refitted to Ma 2005's
//! traces with that film in to carry the cold loss.
//!
//! - **Cold starts from a −20 °C soak** (a cold-soaked vehicle: ambient, coolant, oil and intake
//!   air at the temperature), key held in Start until it runs, read as a datalogger would: EXIT
//!   (the BOB, its film unchanged) and RUTH (the Duratec, its module's film) start and still run
//!   10 s after the key. The −7 °C start of each is the built-in `cold-start` routine (its own
//!   tests); FTE1's −30 to 90 °C starts are `eec_v_plant::fte1_starts_on_combustion_from_the_key`;
//!   A9L's are `engine_a9l` and `routines_a9l`.
//! - **RUTH's cold tip-in follows its command.** From a −7 °C soak, after an 8 s idle, the dyno
//!   holds 1500 rpm at 6 % throttle (a chassis dyno's speed hold) and the throttle steps to 20 %:
//!   the plant's burning mixture over the module's commanded λ (0x120C) settles back to the ratio
//!   it holds 3 s on within 1 s of the step. Why 1 s: RUTH compensates its own film model, whose
//!   filling time constant at load is 0.77-0.88 s from −1 to −18 °C (module-film-models.md section
//!   3.2, 1:2890 x 14 / 1024 s); with that film in the plant the transient left over is the
//!   mapping's (the module's v moves with the flow) and should be gone by then. Why within 10 %: on
//!   the plant's mixture law a λ 10 % off 0.9 costs under 1 % of the torque (1 − 1.2 × 0.09²), so a
//!   mixture inside it follows the command for the engine. The steady ratio itself is not 1: it is
//!   the cold loss the command carries (the plant burns λ_cmd / (U(m) / m)).
//!
//! Nothing writes the module's RAM, calibration or code.
mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

fn session(rel: &str, name: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: name.into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

/// A key start from a `temp` soak, the key held until it runs (at most 10 s), followed for `secs`
/// from the key: (running at the end, its speed then, the lowest speed from 3 s on).
fn key_start(s: &mut Session, temp: f64, secs: f64) -> (bool, f64, f64) {
    let soak = format!("ambient {temp}\nwarmup 1\nengine-temp {temp}\nwait 0.3\n");
    s.execute(Command::Routine { source: RoutineSource::Text(soak), max_seconds: Some(30.0) }).unwrap();
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let mut low = f64::MAX;
    let mut t = 0.0;
    while t < secs {
        s.execute(Command::Run(RunLength::Seconds(0.05))).unwrap();
        t += 0.05;
        let e = s.engine().unwrap();
        if t >= 3.0 {
            low = low.min(e.state.rpm);
        }
    }
    let e = s.engine().unwrap();
    (e.mode() == eec_emu::engine::EngineMode::Run && !e.state.stalled, e.state.rpm, low)
}

/// EXIT (ABAR0, the 1995-98 Scorpio's BOB 2.9 24V) starts from a −20 °C soak and runs at 10 s.
#[test]
fn exit_starts_from_a_minus_20_soak() {
    let Some(mut s) = session("ABAR0/roms/EXIT.bin", "EXIT.bin") else { return };
    let (running, rpm, low) = key_start(&mut s, -20.0, 10.0);
    eprintln!("EXIT -20 C: running {running}, {rpm:.0} rpm at 10 s, lowest {low:.0} rpm from 3 s");
    assert!(running && (600.0..2600.0).contains(&rpm), "EXIT from -20 C: running {running} at {rpm:.0} rpm");
}

/// RUTH (ATAFF, the 1997 Mondeo's Duratec 2.5 V6) starts from a −20 °C soak and runs at 10 s.
#[test]
fn ruth_starts_from_a_minus_20_soak() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin", "RUTH.bin") else { return };
    let (running, rpm, low) = key_start(&mut s, -20.0, 10.0);
    eprintln!("RUTH -20 C: running {running}, {rpm:.0} rpm at 10 s, lowest {low:.0} rpm from 3 s");
    assert!(running && (600.0..2600.0).contains(&rpm), "RUTH from -20 C: running {running} at {rpm:.0} rpm");
}

/// RUTH's commanded λ, 0x120C / 32768 (module-film-models.md section 3; ruth_parse.py there).
fn ruth_lambda_cmd(s: &Session) -> f64 {
    let b = &s.cpu().unwrap().bus;
    (b.peek8(0x120C) as u16 | (b.peek8(0x120D) as u16) << 8) as f64 / 32768.0
}

/// From a −7 °C soak, RUTH's tip-in from 6 to 20 % throttle at a held 1500 rpm: the plant's λ over
/// the command is back within 10 % of its settled ratio within 1 s of the step (module docs above).
#[test]
fn ruths_cold_tip_in_follows_its_command() {
    let Some(mut s) = session("ATAFF/roms/RUTH.bin", "RUTH.bin") else { return };
    let text = "ambient -7\nwarmup 1\nengine-temp -7\nwait 0.3\nstart\nwait 8\nexpect running\nhold 1500\nthrottle 6\nwait 4\n";
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("failed").and_then(Value::as_f64), Some(0.0), "{r:?}");
    let before = s.engine().unwrap().state.lambda[0] / ruth_lambda_cmd(&s);
    let r = s.execute(Command::Routine { source: RoutineSource::Text("throttle 20\n".into()), max_seconds: Some(5.0) }).unwrap();
    assert_eq!(r.get("failed").and_then(Value::as_f64), Some(0.0), "{r:?}");
    let mut trace = Vec::new();
    for k in 1..=600 {
        s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
        let e = s.engine().unwrap();
        trace.push((k as f64 * 0.01, e.state.lambda[0], ruth_lambda_cmd(&s), e.state.ect_c));
    }
    let settled: f64 = trace.iter().filter(|r| r.0 > 5.5).map(|r| r.1 / r.2).sum::<f64>() / trace.iter().filter(|r| r.0 > 5.5).count() as f64;
    let peak = trace.iter().map(|r| r.1).fold(0.0, f64::max);
    let last_out = trace.iter().filter(|r| ((r.1 / r.2) / settled - 1.0).abs() > 0.10).map(|r| r.0).fold(0.0, f64::max);
    for r in trace.iter().filter(|r| (r.0 * 100.0).round() as i64 % 10 == 0) {
        eprintln!("{:.2} s: lambda {:.3}, command {:.3}, ratio {:.3}, ect {:.1}", r.0, r.1, r.2, r.1 / r.2, r.3);
    }
    eprintln!("ratio before the step {before:.3}, settled {settled:.3}, peak lambda {peak:.3}, last out of 10 % at {last_out:.2} s");
    assert!(last_out <= 1.0, "the plant's lambda over the command left its settled ratio ({settled:.3}) by more than 10 % until {last_out:.2} s");
    assert!(peak < 1.6, "the tip-in went past the plant's lean burn limit: lambda {peak:.3}");
}
