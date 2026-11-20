//! The GUFB (A9L) strategy ledger (`research/09-calibrations/GUFB/ledger.toml`) against the Rust
//! it replaces (`docs/plans/ledger-format.md` §12).
//!
//! The goldens in `tests/data/a9l-*.txt` were written from the Rust before the ledger existed
//! (step 0 of §10.1). Set `EEC_WRITE_GOLDEN=1` to rewrite them; never do that to make a
//! migration pass.
mod common;

use eec_emu::engine::{self, A9lReadings, EngineConfig, EngineMode, EngineSim, IoMap};
use eec_emu::harness;
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, Session, Value};
use std::path::PathBuf;

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

/// Compares `got` with the golden file `name`, or writes it under `EEC_WRITE_GOLDEN=1`.
#[track_caller]
fn golden(name: &str, got: &str) {
    let path = data(name);
    if std::env::var_os("EEC_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    if want != got {
        let line = want.lines().zip(got.lines()).position(|(a, b)| a != b).unwrap_or(want.lines().count().min(got.lines().count()));
        panic!(
            "{name} differs from the golden at line {}:\n want: {}\n  got: {}",
            line + 1,
            want.lines().nth(line).unwrap_or("<end>"),
            got.lines().nth(line).unwrap_or("<end>")
        );
    }
}

/// `v` without the keys `drop` (in maps at any depth).
fn without(v: &Value, drop: &[&str]) -> Value {
    match v {
        Value::Map(m) => Value::Map(m.iter().filter(|(k, _)| !drop.contains(&k.as_str())).map(|(k, v)| (k.clone(), without(v, drop))).collect()),
        Value::List(l) => Value::List(l.iter().map(|v| without(v, drop)).collect()),
        v => v.clone(),
    }
}

// ------------------------------------------------------------------------------------ goldens

/// G2: the session `definition` response for openeec A9L. `match` and `confirmed` depend on the
/// run, and `source` names where the definition is written, which the ledger changes.
#[test]
fn definition_from_the_ledger_matches_the_golden() {
    let Some(rom) = common::required(A9L) else { return };
    let mut s = Session::new();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom }).unwrap();
    let d = s.execute(Command::Definition).unwrap();
    // One line per entry, so a change shows as one line.
    let mut out = String::new();
    let Value::Map(m) = without(&d, &["match", "confirmed", "source"]) else { panic!("{d:?}") };
    for (k, v) in m {
        match v {
            Value::List(l) => l.iter().for_each(|e| out += &format!("{k} {e:?}\n")),
            v => out += &format!("{k} {v:?}\n"),
        }
    }
    golden("a9l-definition.txt", &out);
}

/// G3: the module's readings after a fixed engine run, and the plant's curve helpers over a
/// fixed grid.
#[test]
fn plant_and_readings_match_the_golden() {
    let Some(rom) = common::required(A9L) else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    e.ctl.rpm = 1500.0;
    e.ctl.throttle = 0.2;
    e.ctl.mode = EngineMode::Crank;
    harness::run_seconds(&mut cpu, &mut e, 12.0);
    let mut out = format!("readings {:?}\n", A9lReadings::read(&cpu));
    let therm: Vec<u16> = (-120..=600).map(|h| engine::thermistor_counts(h as f64 * 0.5)).collect();
    out += &format!("thermistor_counts {therm:?}\n");
    let maf: Vec<u16> = (0..=1100).map(|i| engine::maf_counts(i as f64 * 2.7)).collect();
    out += &format!("maf_counts {maf:?}\n");
    let dead: Vec<f64> = (0..=400).map(|i| engine::injector_dead_time(i as f64 * 0.05)).collect();
    out += &format!("injector_dead_time {dead:?}\n");
    golden("a9l-readings.txt", &out);
}

/// G4: the engine configuration and the A9L I/O map. The `ledger` field the migration adds to
/// `EngineConfig` is cut out before comparing.
#[test]
fn engine_config_matches_the_golden() {
    let mut cfg = format!("{:?}", EngineConfig::default());
    if let Some(i) = cfg.find("ledger: LedgerRef(") {
        let end = cfg[i..].find("), ").map_or(cfg.len(), |j| i + j + 3);
        cfg.replace_range(i..end, "");
    }
    golden("a9l-config.txt", &format!("{cfg}\n{:?}\n", IoMap::a9l()));
}
