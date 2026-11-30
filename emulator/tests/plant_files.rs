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
/// engine file's `ratings.curve`), on a dyno hold at full throttle, warm, at 25 degC.
///
/// The BOB file's efficiency curve is fitted to that brochure curve through the plant's own model
/// at the engine's best-torque spark and a mixture within 0.1 % of the burn's best (its src), so
/// the match is a regression guard. What the run measures beyond the fit is RUTH's own calibration
/// on this engine. Since 2026-12-01 the file's injectors flow the BOB's own 2.629 g/s (EXIT's
/// slope), about 10 % more than the placeholder the fit ran on, so RUTH, which meters for its
/// Duratec injectors, runs at lambda 0.77-0.81 at full throttle (0.85-0.88 before) and makes 2 to
/// 4.5 % less than the curve: 95.7 % at 1000 rpm, 98 % from 4000 rpm (with the switch). The
/// fitted curve stands: it is the engine at its best, and RUTH's rich mixture is RUTH's. Without the switch, RUTH's
/// runner fault path runs about 9 degrees less spark from 3500 rpm (b4-stock-ruth-on-bob.md
/// section 3.2), which on the closed-cycle torque map costs up to 2.5 % from 4000 rpm (1.6 % at the 4300 rpm peak) and nothing by 6000 rpm, not the 9-15 % of the
/// earlier stand-in spark line.
#[test]
fn ruth_on_the_bob_makes_fords_curve_with_the_runner_switch() {
    use eec_emu::session::{EngineSettings, RunLength};
    let curve: Vec<(f64, f64)> = vec![(1000.0, 198.0), (2000.0, 219.7), (3000.0, 261.5), (3500.0, 253.0), (4000.0, 275.0), (4300.0, 280.0), (5000.0, 258.5), (6000.0, 241.5)];
    let sweep = |engine: &str| -> Vec<(f64, f64, f64)> {
        let mut s = ruth().unwrap();
        s.execute(files(Some(engine), Some("ford-scorpio-24v-mt75-1995"))).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        s.execute(Command::Routine { source: RoutineSource::Text("ambient 25\nwarmup 1\nengine-temp 88\nstart\nwait 30\n".into()), max_seconds: Some(60.0) }).unwrap();
        curve
            .iter()
            .map(|&(rpm, _)| {
                s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(100.0), ..Default::default() })).unwrap();
                s.execute(Command::Run(RunLength::Seconds(4.0))).unwrap();
                let (torque, spark) = {
                    let e = s.engine().unwrap();
                    (e.state.torque_nm, e.out.spark_landed.unwrap_or(f64::NAN))
                };
                let lambda = s.execute(Command::Engine(EngineSettings::default())).unwrap().get("lambda").and_then(Value::as_list).and_then(|l| l.first().and_then(Value::as_f64)).unwrap_or(f64::NAN);
                (torque, spark, lambda)
            })
            .collect()
    };
    if common::required(RUTH).is_none() {
        return;
    }
    let switched = sweep("ford-cosworth-bob-2.9-24v-vis-switch");
    let stock = sweep("ford-cosworth-bob-2.9-24v");
    for (k, &(rpm, ford)) in curve.iter().enumerate() {
        let ((t, spark, lambda), (t0, spark0, _)) = (switched[k], stock[k]);
        eprintln!("{rpm} rpm: Ford {ford}, switched {t:.1} N m at {spark:.1} deg, lambda {lambda:.3}, stock {t0:.1} at {spark0:.1}");
        // RUTH's full-throttle mixture on the BOB's injectors: rich of the burn's best.
        assert!((0.76..0.82).contains(&lambda), "{rpm} rpm: lambda {lambda:.3}");
        // At 3500 rpm RUTH has just opened the runners (about 3275 rpm) and Ford's curve is in its
        // change-over dip: the low band holds there too. Above, RUTH's spark is within 0.7 % of
        // best torque (0.994 at 6000 rpm), its mixture costs about 2 % and one run differs from
        // the next by about 0.3 %.
        let low = if rpm <= 3500.0 { 0.95 } else { 0.965 };
        assert!((low..1.01).contains(&(t / ford)), "{rpm} rpm: {t:.1} N m against Ford's {ford}");
        if rpm >= 3500.0 {
            assert!(spark - spark0 >= 6.0, "{rpm} rpm: the runner fault path's spark, {spark0:.1} against {spark:.1}");
        }
        // At 6000 rpm the runner fault path costs nothing (stock 240.7 against switched 239.5 N m
        // with the cold burn, 2026-11-30): a run differs from the next by about 0.5 %.
        if rpm >= 4000.0 {
            assert!((0.97..1.01).contains(&(t0 / t)), "{rpm} rpm: stock {t0:.1} against switched {t:.1} N m");
        } else if rpm < 3500.0 {
            assert!((t0 - t).abs() < 0.5, "{rpm} rpm: the runners stay shut, the two files alike");
        }
    }
}
