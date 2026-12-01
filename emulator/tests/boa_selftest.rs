//! The BOA modules' self-tests with their declared prompt: GTAS4 (1GAA) and 7af4e252 (BABY) ask,
//! about 5 s into KOEO, for the kickdown switch with one slow pulse on the self-test output, and
//! post 576 when nobody works it (`research/05-hardware-io/boa-definition/GTAS4.md` sections 6 and
//! 8, GEARBOX.md section 4). Their ledgers declare the prompt (`[self_test] prompt`), so the
//! built-in `koeo` routine answers it as a technician would: the pedal floored on the car, the
//! switch closed on the bench harness. KOER asks for nothing of the kind and passes as before.
//! Skips without the research tree.

mod common;

use eec_emu::ledger::{DriverControl, PromptForm, SelfTestPrompt, StrategyLedger};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};

const AUTO: &str = "ford-scorpio-24v-auto-1991";
const ENGINE: &str = "ford-cosworth-boa-2.9-24v";

/// The two BOA modules: name, strategy key.
const MODULES: [(&str, &str); 2] = [("1GAA", "v3-dc30578a665ed111"), ("BABY", "v3-7af4e252a55a96f0")];

fn ledger(key: &str) -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(key.parse().unwrap()).expect("the BOA ledger")
}

/// The module loaded with the ledger beside its image, on `plant` (the engine plant with the
/// BOA engine and the automatic Scorpio); `None` without the research tree.
fn session(key: &str, plant: PlantKind) -> Option<Session> {
    let l = ledger(key);
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let rom = common::required(&rel)?;
    let mut s = Session::with_registry(common::library().clone());
    let info = s.execute(Command::Load { path: common::corpus().join(&rel).to_str().unwrap().into(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{info:?}");
    if plant == PlantKind::Engine {
        s.execute(Command::PlantFiles { engine: Some(ENGINE.into()), vehicle: Some(AUTO.into()) }).unwrap();
    }
    s.execute(Command::Plant(plant)).unwrap();
    Some(s)
}

/// A built-in routine run to its end: (passed, failed, the log's lines).
fn builtin(s: &mut Session, name: &str) -> (f64, f64, Vec<String>) {
    let run = s.execute(Command::Routine { source: RoutineSource::Builtin(name.into()), max_seconds: Some(300.0) }).unwrap();
    assert_eq!(run.get("status").and_then(Value::as_str), Some("finished"), "{name}: {run:?}");
    let n = |k: &str| run.get(k).and_then(Value::as_f64).unwrap();
    let log = run.get("log").and_then(Value::as_list).unwrap().iter().filter_map(|l| l.get("text").and_then(Value::as_str).map(str::to_string)).collect();
    (n("passed"), n("failed"), log)
}

/// Both ledgers declare the prompt: one slow pulse, answered by the kickdown held 1.5 s (the
/// time run gearbox/koeo_engine_kickdown held the pedal).
#[test]
fn the_boa_ledgers_declare_the_kickdown_prompt() {
    for (name, key) in MODULES {
        let t = ledger(key).profile.self_test.as_ref().expect("a self-test profile");
        assert_eq!(t.prompt, Some(SelfTestPrompt { form: PromptForm::SlowPulse, control: DriverControl::Kickdown, hold_s: 1.5 }), "{name}");
    }
}

/// KOEO on the car: the built-in routine floors the pedal at the prompt and the test passes.
#[test]
fn builtin_koeo_passes_on_the_car() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, PlantKind::Engine) else { return };
        let (passed, failed, log) = builtin(&mut s, "koeo");
        assert_eq!((passed, failed), (1.0, 0.0), "{name}: {log:?}");
        assert!(log.iter().any(|l| l == "the self-test's prompt: kickdown worked for 1.5 s"), "{name}: {log:?}");
        assert!(log.iter().any(|l| l == "kickdown released"), "{name}: {log:?}");
    }
}

/// KOEO on the bench: the routine closes the kickdown switch's input on the harness at the
/// prompt, and the test passes.
#[test]
fn builtin_koeo_passes_on_the_bench() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, PlantKind::Bench) else { return };
        let (passed, failed, log) = builtin(&mut s, "koeo");
        assert_eq!((passed, failed), (1.0, 0.0), "{name}: {log:?}");
        assert!(log.iter().any(|l| l == "the self-test's prompt: kickdown worked for 1.5 s"), "{name}: {log:?}");
    }
}

/// KOER on the car: the built-in routine (warm idle, the brake, the goose) passes; the engine
/// running self-test sends no kickdown prompt.
#[test]
fn builtin_koer_passes_on_the_car() {
    for (name, key) in MODULES {
        let Some(mut s) = session(key, PlantKind::Engine) else { return };
        let (passed, failed, log) = builtin(&mut s, "koer");
        assert_eq!((passed, failed), (2.0, 0.0), "{name}: {log:?}");
        assert!(!log.iter().any(|l| l.contains("prompt: kickdown")), "{name}: {log:?}");
    }
}
