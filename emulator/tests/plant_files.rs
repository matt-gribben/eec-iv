//! RUTH on BOB B3 (`docs/plans/ruth-on-bob.md`): a strategy's engine plant runs on an engine and a
//! vehicle file the user names, in place of its ledger's links, through the one session layer
//! (`plant_files`), with no name of either in the code. RUTH on the BOB engine file in the MT-75
//! Scorpio starts and idles on its own fuel and spark; an engine with another cylinder count, or a
//! name that is not a file id, is refused and changes nothing; a load drops the choice.
//!
//! Nothing writes the module's RAM, calibration or code, and no input is held.

mod common;

use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};

const RUTH: &str = "ATAFF/roms/RUTH.bin";

fn ruth() -> Option<Session> {
    let rom = common::required(RUTH)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: RUTH.into(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn files(engine: Option<&str>, vehicle: Option<&str>) -> Command {
    Command::PlantFiles { engine: engine.map(str::to_string), vehicle: vehicle.map(str::to_string) }
}

fn s_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

#[test]
fn ruth_runs_on_the_bob_engine_in_the_scorpio() {
    let Some(mut s) = ruth() else { return };
    let r = s.execute(files(Some("ford-cosworth-bob-2.9-24v"), Some("ford-scorpio-24v-mt75-1995"))).unwrap();
    assert_eq!((s_of(&r, "engine"), s_of(&r, "vehicle")), (Some("ford-cosworth-bob-2.9-24v"), Some("ford-scorpio-24v-mt75-1995")), "{r:?}");
    let offered = |k: &str| r.get(k).and_then(Value::as_list).unwrap().iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    assert!(offered("engines").contains(&"ford-duratec-2.5-24v-v6".to_string()) && offered("vehicles").contains(&"mondeo-2.5-v6-mtx75-1997".to_string()), "{r:?}");
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert_eq!(s.engine().map(|e| e.cfg.engine_id.as_str()), Some("ford-cosworth-bob-2.9-24v"));
    assert_eq!(s.engine().and_then(|e| e.cfg.vehicle.as_ref()).map(|v| v.id.as_str()), Some("ford-scorpio-24v-mt75-1995"));
    let run = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nexpect running\nexpect not stalled\nexpect idle-error -150..200\n".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!((s_of(&run, "status"), run.get("failed").and_then(Value::as_i64)), (Some("finished"), Some(0)), "{run:?}");
    // Back to the ledger's links: the Duratec in the Mondeo, rebuilt at once.
    let r = s.execute(files(None, None)).unwrap();
    assert_eq!((s_of(&r, "engine"), r.get("chosen").and_then(Value::as_bool)), (Some("ford-duratec-2.5-24v-v6"), Some(false)));
    assert_eq!(s.engine().map(|e| e.cfg.engine_id.as_str()), Some("ford-duratec-2.5-24v-v6"));
}

#[test]
fn a_mismatched_or_unnamed_file_is_refused_and_a_load_drops_the_choice() {
    let Some(mut s) = ruth() else { return };
    let e = s.execute(files(Some("ford-302-ho-1989"), None)).unwrap_err().to_string();
    assert!(e.contains("has 8 cylinders; the strategy runs 6"), "{e}");
    let e = s.execute(files(Some("../../etc/passwd"), None)).unwrap_err().to_string();
    assert!(e.contains("no engine file"), "{e}");
    let e = s.execute(files(None, Some("no-such-car"))).unwrap_err().to_string();
    assert!(e.contains("vehicle"), "{e}");
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert_eq!(s.engine().map(|e| e.cfg.engine_id.as_str()), Some("ford-duratec-2.5-24v-v6"), "a refusal changes nothing");
    s.execute(files(Some("ford-cosworth-bob-2.9-24v"), None)).unwrap();
    let rom = common::required(RUTH).unwrap();
    s.execute(Command::Load { path: RUTH.into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert_eq!(s.engine().map(|e| e.cfg.engine_id.as_str()), Some("ford-duratec-2.5-24v-v6"), "a load drops the choice");
}

/// RUTH on its Duratec in the 1987 Capri's Type 9 driveline: the 0-60 mph built-in finishes with
/// both checks passing, and its stopwatch stops at 60 mph.
#[test]
fn ruth_runs_zero_to_sixty_in_the_capri() {
    let Some(mut s) = ruth() else { return };
    let r = s.execute(files(None, Some("ford-capri-2.8i-type9-1987"))).unwrap();
    assert_eq!(s_of(&r, "vehicle"), Some("ford-capri-2.8i-type9-1987"), "{r:?}");
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    assert_eq!(s.engine().and_then(|e| e.cfg.vehicle.as_ref()).map(|v| v.id.as_str()), Some("ford-capri-2.8i-type9-1987"));
    let run = s.execute(Command::Routine { source: RoutineSource::Builtin("zero-to-sixty".into()), max_seconds: Some(200.0) }).unwrap();
    let log = run.get("log").and_then(Value::as_list).unwrap();
    let timer = log.iter().filter_map(|l| l.get("text").and_then(Value::as_str)).find(|t| t.starts_with("timer:")).map(str::to_string);
    eprintln!("Capri: {timer:?}");
    assert!(timer.is_some(), "the stopwatch stopped at 60 mph: {run:?}");
    assert_eq!((s_of(&run, "status"), run.get("passed").and_then(Value::as_i64), run.get("failed").and_then(Value::as_i64)), (Some("finished"), Some(2), Some(0)), "{run:?}");
}

/// RUTH on BOB against Ford's own curve for the BOB (the December 1994 Scorpio brochure, the
/// engine file's `ratings.curve`), on a dyno hold at full throttle, warm, at 25 degC, through the
/// BOB's VIS as the engine file now models it (build B3b, 2026-12-01).
///
/// Until B3b the file's efficiency curve was fitted to that brochure curve through the plant's
/// own model (`FIT`, below, at best-torque spark and the burn's best mixture), so the plant at
/// its best made Ford's curve and the test bounded RUTH's own spark and mixture losses against it
/// (0.95 to 1.01 to 3500 rpm, 0.965 to 1.01 above). B3b replaced the fit with EXIT's own wide-open
/// row, split by runner state, and fitted the friction to an idle log. The expectation is
/// re-derived from that, the bands unchanged:
/// - the combustion torque goes with the air at a given spark and mixture, so the engine's best
///   at a runner state is Ford's torque times the file's efficiency for that state over `FIT`
///   (both on the standard-air frame the plant converts on the same intake);
/// - the friction's `a` rose 0.20 bar (0.50 to 0.70), 4.67 N m off the brake torque at every
///   speed (0.2e5 Pa x 2.935e-3 m3 / 4 pi);
/// - the exhaust's back-pressure (now EXIT's 1:3D24) moves the air the plant's own intake
///   conversion already allows for, and the natural plant charges no exhaust pumping;
/// - with the ducts closed (above 3500 rpm with the switch) the air falls 8-17 % below the fit's
///   state, where scaling Ford's curve by the air ignores how the map's best torque per gram moves
///   with load: there the best is the plant's own closed-cycle model at the run's air, best-torque
///   spark and the burn's best mixture, less the running loss it charged.
///
/// RUTH's runner command reaches the BOB's VIS solenoid (its `imrc` output, the swap's wiring as
/// the ledger and the engine file give it): energised, the solenoid feeds the actuator the
/// canister's vacuum and the secondary ducts close. So RUTH, which opens its own engine's runners
/// from about 3275 rpm, closes the BOB's ducts there, the state EXIT holds only at 2000-3400 and
/// 5025-6100 rpm; below it they rest open, where EXIT closes them from 2000 rpm. That is what a
/// swap wired straight would do (INFERENCE: how the swaps wired it is UNKNOWN,
/// b0-bob-swap-evidence.md Y4). Without the switch RUTH's runner fault path drops the command and
/// the ducts rest open at every speed. The test checks the runners' state on both files, and
/// each file's torque against the engine's best in its own state.
///
/// Without the switch, RUTH's runner fault path runs about 9 degrees less spark from 3500 rpm
/// (b4-stock-ruth-on-bob.md section 3.2), which on the closed-cycle torque map costs up to 2.5 %
/// from 4000 rpm and nothing by 6000 rpm.
#[test]
fn ruth_on_the_bob_makes_fords_curve_with_the_runner_switch() {
    use eec_emu::defs::{Doc, IntakeDef};
    use eec_emu::session::{EngineSettings, RunLength};
    let curve: Vec<(f64, f64)> = vec![(1000.0, 198.0), (2000.0, 219.7), (3000.0, 261.5), (3500.0, 253.0), (4000.0, 275.0), (4300.0, 280.0), (5000.0, 258.5), (6000.0, 241.5)];
    // The fit B3b replaced, on the standard-air frame (the file's curve before 2026-12-01).
    const FIT: [(f64, f64); 12] = [(1000.0, 0.750), (1500.0, 0.781), (2000.0, 0.800), (3000.0, 0.932), (3500.0, 0.913), (4000.0, 0.984), (4300.0, 1.004), (4550.0, 0.996), (5000.0, 0.952), (5500.0, 0.928), (6000.0, 0.922), (6250.0, 0.882)];
    let fit = eec_emu::induction::VeCurve::new(&FIT).unwrap();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-cosworth-bob-2.9-24v.toml");
    let d = IntakeDef::from_doc(&Doc::parse(&std::fs::read_to_string(path).unwrap(), "bob").unwrap()).unwrap().unwrap();
    let (rest, moved) = (d.volumetric_efficiency_curve.unwrap(), d.volumetric_efficiency_curve_moved.unwrap());
    let friction_nm = 0.20e5 * 2.935e-3 / (4.0 * std::f64::consts::PI);
    // The engine's best through the plant's own torque model at the air the run took: the
    // closed-cycle map's torque per gram at its best-torque spark for this speed, load and burn,
    // times the air of a cycle, less the running loss the plant charged (combustion less brake
    // torque: rubbing friction and throttle pumping, no belt load on the dyno).
    let model_best = |e: &eec_emu::engine::EngineSim| -> f64 {
        let st = &e.state;
        let load = st.cyl_air_kgh / 3.6 / (st.rpm / 120.0) / (eec_emu::cycle::TorqueMap::RHO_STD * e.cfg.geometry.displacement_l);
        let burn = e.cfg.cold_burn.map_or(1.0, |c| c.k(st.ect_c, st.intake_c));
        let m = e.cfg.torque_map.as_deref().expect("the BOB file has its torque model");
        let tpg = m.torque_per_gram(st.rpm, load, m.mbt(st.rpm, load, burn), burn);
        tpg * st.cyl_air_kgh / 3.6 * 120.0 / st.rpm - (e.combustion_nm() - st.torque_nm)
    };
    let sweep = |engine: &str| -> Vec<(f64, f64, f64, f64, f64)> {
        let mut s = ruth().unwrap();
        s.execute(files(Some(engine), Some("ford-scorpio-24v-mt75-1995"))).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        s.execute(Command::Routine { source: RoutineSource::Text("ambient 25\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()), max_seconds: Some(60.0) }).unwrap();
        curve
            .iter()
            .map(|&(rpm, _)| {
                s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(100.0), ..Default::default() })).unwrap();
                s.execute(Command::Run(RunLength::Seconds(4.0))).unwrap();
                let (torque, spark, position, model) = {
                    let e = s.engine().unwrap();
                    (e.state.torque_nm, e.out.spark_landed.unwrap_or(f64::NAN), e.state.runner_position, model_best(e))
                };
                let lambda = s.execute(Command::Engine(EngineSettings::default())).unwrap().get("lambda").and_then(Value::as_list).and_then(|l| l.first().and_then(Value::as_f64)).unwrap_or(f64::NAN);
                (torque, spark, lambda, position, model)
            })
            .collect()
    };
    if common::required(RUTH).is_none() {
        return;
    }
    let switched = sweep("ford-cosworth-bob-2.9-24v-vis-switch");
    let stock = sweep("ford-cosworth-bob-2.9-24v");
    for (k, &(rpm, ford)) in curve.iter().enumerate() {
        let ((t, spark, lambda, pos, model), (t0, spark0, _, pos0, _)) = (switched[k], stock[k]);
        // RUTH closes the ducts from about 3275 rpm with the switch; without it its runner fault
        // path drops the command and they rest open (2026-12-01 run; the command's path through
        // the fault is not traced here).
        let closed = rpm >= 3500.0;
        assert_eq!((pos, pos0), (if closed { 1.0 } else { 0.0 }, 0.0), "{rpm} rpm: runner position");
        let best = |p: f64| ford * (rest.at(rpm) + p * (moved.at(rpm) - rest.at(rpm))) / fit.at(rpm) - friction_nm;
        // With the ducts closed (above 3500 rpm, switched) the air is 8-17 % below the state the
        // fit was made in, so the best is the plant's own torque model at that air, not Ford's
        // curve scaled by it; elsewhere Ford's curve through the fit.
        let (b, b0) = (if closed { model } else { best(pos) }, best(pos0));
        eprintln!("{rpm} rpm: Ford {ford}; switched {t:.1} N m at {spark:.1} deg, lambda {lambda:.3}, runners {pos}, the engine's best {b:.1} (scaled {:.1}, model {model:.1}); stock {t0:.1} at {spark0:.1}, runners {pos0}, best {b0:.1}", best(pos));
        // RUTH's full-throttle mixture on the BOB's injectors: rich of the burn's best.
        assert!((0.76..0.82).contains(&lambda), "{rpm} rpm: lambda {lambda:.3}");
        // At 3500 rpm RUTH has just closed the ducts (about 3275 rpm): the low band holds there
        // too. Above, RUTH's spark is within 0.7 % of best torque (0.994 at 6000 rpm), its mixture
        // costs about 2 % and one run differs from the next by about 0.3 %.
        let low = if rpm <= 3500.0 { 0.95 } else { 0.965 };
        assert!((low..1.01).contains(&(t / b)), "{rpm} rpm: switched {t:.1} N m against the engine's best {b:.1}");
        if rpm >= 3500.0 {
            assert!(spark - spark0 >= 6.0, "{rpm} rpm: the runner fault path's spark, {spark0:.1} against {spark:.1}");
            // Without the switch the ducts rest open and the fault path's spark costs up to 2.5 %
            // against that state's best.
            assert!((0.965..1.01).contains(&(t0 / b0)), "{rpm} rpm: stock {t0:.1} N m against the engine's best {b0:.1}");
        } else {
            assert!((t0 - t).abs() < 0.5, "{rpm} rpm: the ducts rest open, the two files alike");
        }
    }
}
