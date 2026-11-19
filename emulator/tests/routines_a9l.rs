//! The built-in routines run headlessly against A9L with the engine simulator, and every check
//! in them passes.
mod common;

use eec_emu::engine::EngineSim;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, LogKind, RunStatus};

fn run_builtin(file: &str) {
    let Some(rom) = common::a9l_image() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let r = routine::parse(text).unwrap();
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::a9l());
    let run = host.run(r, 900.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!(run.status, RunStatus::Finished, "{file}");
    let failed: Vec<_> = run.log.iter().filter(|l| l.kind == LogKind::Fail).map(|l| format!("line {}: {}", l.line, l.text)).collect();
    assert_eq!(run.failed, 0, "{file}: {failed:#?}");
    assert!(run.passed > 0, "{file} checks something");
}

#[test]
fn cold_start() {
    run_builtin("cold-start.routine");
}
#[test]
fn city_drive() {
    run_builtin("city-drive.routine");
}
#[test]
fn highway() {
    run_builtin("highway.routine");
}
#[test]
fn wot_pull() {
    run_builtin("wot-pull.routine");
}
#[test]
fn koeo() {
    run_builtin("koeo.routine");
}
#[test]
fn koer() {
    run_builtin("koer.routine");
}
#[test]
fn dyno_sweep() {
    run_builtin("dyno-sweep.routine");
}
#[test]
fn hot_restart() {
    run_builtin("hot-restart.routine");
}
#[test]
fn stall() {
    run_builtin("stall.routine");
}
/// A routine stopped with a wire pulled, a coil open and the ignition forced leaves none of them
/// behind, as with STI and the warm-up rate.
#[test]
fn ignition_faults_are_put_back_when_a_routine_ends() {
    let Some(rom) = common::a9l_image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::a9l());
    let r = routine::parse("spark-out open\ncoil B open\nignition edis-6\nwait 0.1\nexpect rpm > 99999\nwait 30").unwrap();
    let mut run = routine::RoutineRun::new(r);
    run.poll(&mut host);
    while run.is_running() && run.failed < 1 {
        eec_emu::harness::run_seconds(&mut host.cpu, &mut host.engine, 0.02);
        run.poll(&mut host);
    }
    assert!(host.engine.ctl.faults.spark_out_open && host.engine.ctl.faults.coil_open == 0b10);
    run.cancel(&mut host);
    assert_eq!(host.engine.ctl.faults, eec_emu::ignition::Faults::default(), "faults put back");
    assert_eq!(host.engine.ctl.ignition, eec_emu::engine::IgnitionChoice::Auto, "ignition put back");
}

/// On stock A9L (TFI) the routine checks the TFI's limp-home.
#[test]
fn edis_los_on_tfi() {
    run_builtin("edis-los.routine");
}

/// The routine it was written for: A9L with Hphidres (0x9449) = 1 drives an EDIS-8. Every
/// check passes, and the EDIS went through LOS and back.
#[test]
fn edis_los_on_edis() {
    let Some(mut rom) = common::a9l_image() else { return };
    rom[0x9449 - 0x2000] = 1; // Hphidres, in the image (the 32 KB image maps at 0x2000)
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "edis-los.routine").unwrap().1;
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::a9l());
    let run = host.run(routine::parse(text).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    let st = host.engine.ignition_status();
    assert_eq!(st.kind.name(), "edis-8");
    assert!(st.synced && !st.los && st.missing >= 5 && st.los_fires > 0, "{st:?}");
}

/// Every built-in routine has a test above.
#[test]
fn every_builtin_is_tested() {
    let src = include_str!("routines_a9l.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("run_builtin(\"{file}\")")), "{file} has no test");
    }
}

/// In the UI routines run one after another on the same machine. Each must work from where the
/// last left off, and one that ends early must not leave STI grounded or warm-up sped up.
#[test]
fn routines_run_back_to_back() {
    let Some(rom) = common::a9l_image() else { return };
    let get = |file: &str| routine::parse(routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1).unwrap();
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::a9l());
    // A self-test stopped part-way, with STI grounded and warm-up sped up.
    let interrupted = routine::parse("start\nwarmup 60\nsti ground\nwait 5\nexpect rpm > 99999\nwait until rpm > 99999 timeout 1\nwait 30").unwrap();
    let mut run = routine::RoutineRun::new(interrupted);
    run.poll(&mut host);
    while run.is_running() && run.failed < 2 {
        eec_emu::harness::run_seconds(&mut host.cpu, &mut host.engine, 0.02);
        run.poll(&mut host);
    }
    run.cancel(&mut host);
    assert_eq!(host.cpu.bus.periph.hsi_pins() & 0x08, 0x08, "STI released");
    assert_eq!(host.engine.ctl.warmup_rate, 1.0, "warm-up rate put back");
    for file in ["stall.routine", "koer.routine", "koeo.routine", "city-drive.routine"] {
        let run = host.run(get(file), 900.0);
        for l in run.log.iter().filter(|l| l.kind == LogKind::Fail) {
            eprintln!("{file} line {}: {}", l.line, l.text);
        }
        assert_eq!((run.status, run.failed), (RunStatus::Finished, 0), "{file} after the routines before it");
    }
}
