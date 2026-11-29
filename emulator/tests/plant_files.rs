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
