//! The built-in routines run headlessly against A9L with the engine simulator, and every check
//! in them passes.
mod common;

use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RunStatus};

fn run_builtin(file: &str) {
    let Some(rom) = common::a9l_image() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let r = routine::parse(text).unwrap();
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let run = host.run(r, 900.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!(run.status, RunStatus::Finished, "{file}");
    let failed: Vec<_> = run.log.iter().filter(|l| l.kind == LogKind::Fail).map(|l| format!("line {}: {}", l.line, l.text)).collect();
    assert_eq!(run.failed, 0, "{file}: {failed:#?}");
    assert!(run.passed > 0, "{file} checks something");
}

/// A built-in routine on A9L that finishes with exactly the lines `failed` failing.
fn run_builtin_failing(file: &str, failed: &[usize]) {
    let Some(rom) = common::a9l_image() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let run = host.run(routine::parse(text).unwrap(), 900.0);
    let lines: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status, lines.as_slice()), (RunStatus::Finished, failed), "{file}");
}

/// The scan tool (scan-tool SC7): A9L has no DCL or SCP link, so no link offers codes; L3 `scan
/// connect` fails with that, L4 `scan read codes` and L5 `scan disconnect` with no tool on.
#[test]
fn scan_codes() {
    run_builtin_failing("scan-codes.routine", &[3, 4, 5]);
}

/// The link KOER: A9L has no DCL or SCP link, so L8 `scan connect` fails with that, L9 `scan
/// start self-test koer` and L14 `scan disconnect` with no tool on; L11 `work switches` notes
/// A9L asks for none.
#[test]
fn scan_koer() {
    run_builtin_failing("scan-koer.routine", &[8, 9, 14]);
}

/// The operator's KOER switches: A9L declares none, so the routine notes it and checks nothing.
#[test]
fn koer_switches() {
    run_builtin_failing("koer-switches.routine", &[]);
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
/// Every check passes. The lambda check waits for the closed loop and for the module to ask for
/// stoichiometric (`wait until closed-loop`, `wait until lambse >= 0.99`, since RUTH R11's merge):
/// after the 30 s cruise A9L closes its loop at 60 s (Atmr1, hot band), and read before that, as
/// the fixed wait did, the check read its open-loop mixture at that cruise, Lambse 0.94.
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
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let r = routine::parse("ignition edis-6\nspark-out open\ncoil B open\nwait 0.1\nexpect rpm > 99999\nwait 30").unwrap();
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

/// `coil X open` for a coil the ignition does not have fails the step and changes nothing: the
/// EDIS-4 has coils A and B, the TFI one coil. The count follows an `ignition` step at once,
/// before the module is swapped at the next engine step, and under `auto` it is the
/// calibration's.
#[test]
fn a_coil_the_ignition_lacks_fails_the_step() {
    let Some(rom) = common::a9l_image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    // Lines 9-10: back to Auto with the EDIS-8 fitted; stock A9L's calibration asks for the TFI.
    let text = "wait 0.1\ncoil B open\nignition edis-4\ncoil C open\ncoil B open\nignition edis-8\ncoil D open\nwait 0.1\nignition auto\ncoil B open\n";
    let run = host.run(routine::parse(text).unwrap(), 10.0);
    let fails: Vec<(usize, &str)> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| (l.line, l.text.as_str())).collect();
    assert_eq!(fails, [(2, "coil B: the tfi has coil A only"), (4, "coil C: the edis-4 has coils A-B only"), (10, "coil B: the tfi has coil A only")], "{:#?}", run.log);
    assert_eq!(run.status, RunStatus::Finished);
    assert_eq!(host.engine.ctl.faults.coil_open, 0, "put back at the end");
    let opened: Vec<&str> = run.log.iter().filter(|l| l.text.ends_with(" open")).map(|l| l.text.as_str()).collect();
    assert_eq!(opened, ["coil B open", "coil D open"]);
}

/// The EDIS signals read the EDIS: on A9L with Hphidres = 1 (EDIS-8) the module is synced, the
/// SAW is A9L's 1540 − 25.6 × Saftot (about 1000-1200 µs at a warm idle), the commanded advance
/// is Saftot and there is no multi-spark; on stock A9L (TFI) `edis-synced` is false and `saw`
/// is not available.
#[test]
fn edis_signals_read_the_edis() {
    let Some(rom) = common::a9l_image() else { return };
    let mut edis = rom.clone();
    edis[0x9449 - 0x2000] = 1;
    let text = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\nexpect edis-synced\nexpect saw 600..1600\nexpect spark-cmd 5..40\nexpect spark-fired 5..40\nexpect not msd\nexpect not ign-los\n";
    let mut host = BenchHost::new(machine_with_rom(&edis).unwrap(), common::engine());
    let run = host.run(routine::parse(text).unwrap(), 60.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!((run.status, run.failed, run.passed), (RunStatus::Finished, 0, 6));
    // The SAW and the commanded advance are related as A9L sends them.
    let saw = host.engine.ignition_status().saw_us.unwrap();
    let cmd = host.readings().unwrap().spark_adv;
    assert!((saw - (1540.0 - 25.6 * cmd)).abs() < 30.0, "SAW {saw} µs, Saftot {cmd}°");
    let text = "wait 1\nexpect not edis-synced\nexpect saw 0..5000\n";
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let run = host.run(routine::parse(text).unwrap(), 10.0);
    let fails: Vec<&str> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.text.as_str()).collect();
    assert_eq!((run.passed, fails), (1, vec!["saw in 0..5000: not available"]));
}

/// From key off: power-up, the pump's prime and key-on, then a hot crank by the key into
/// after-start.
#[test]
fn key_start() {
    run_builtin("key-start.routine");
}
/// The cold start driven by the key, through warm-up into closed loop.
#[test]
fn cold_start_key() {
    run_builtin("cold-start-key.routine");
}
/// Cranking at wide-open throttle shows clear flood and does not start the engine.
#[test]
fn flood_clear() {
    run_builtin("flood-clear.routine");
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
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let run = host.run(routine::parse(text).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    let st = host.engine.ignition_status();
    assert_eq!(st.kind.name(), "edis-8");
    assert!(st.synced && !st.los && st.missing >= 5 && st.los_fires > 0, "{st:?}");
}

/// 0-60 mph on the Mustang: the stopwatch stops at 60 mph and every check passes.
#[test]
fn zero_to_sixty() {
    run_builtin("zero-to-sixty.routine");
}

/// Every built-in routine has a test above.
#[test]
fn every_builtin_is_tested() {
    let src = include_str!("routines_a9l.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("run_builtin(\"{file}\")")) || src.contains(&format!("run_builtin_failing(\"{file}\"")), "{file} has no test");
    }
}

/// In the UI routines run one after another on the same machine. Each must work from where the
/// last left off, and one that ends early must not leave STI grounded or warm-up sped up.
#[test]
fn routines_run_back_to_back() {
    let Some(rom) = common::a9l_image() else { return };
    let get = |file: &str| routine::parse(routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1).unwrap();
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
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
        let resets = host.cpu.stats.watchdog_resets;
        let run = host.run(get(file), 900.0);
        let fails: Vec<String> = run.log.iter().filter(|l| l.kind == LogKind::Fail).map(|l| format!("line {}: {}", l.line, l.text)).collect();
        let resets = host.cpu.stats.watchdog_resets - resets;
        eprintln!("{file}: {:?}, {} failed {fails:?}, {resets} watchdog resets", run.status, run.failed);
        if file == "koer.routine" {
            // Named (boost build, 2026-11-26): in the goose the engine reaches about 5800 rpm while
            // STO is sent, an STO edge lands one timer count after the 1 ms tick's event, the two
            // HSO1 events become one interrupt, the tick's STO-holdoff path leaves HSI0 masked
            // with no tick armed, and the watchdog resets the module (io-timing.md section 12.3).
            // Before the boost build: the same reset, unnoticed, then codes pass. Whether the
            // codes come out after it rests on the goose's exact timing, which the plant's fuel
            // accounting moves (the 95 % static rule: a second reset and the bare separator; the
            // injector openings: pass again). Pinned: the reset, the routine finishing, and the
            // code read either pass or the bare separator.
            // Named (cold-start plant, changes 2-4): no reset now (0, codes pass). The coincidence
            // rests on the goose's exact timing: run by hand from the same point (stall, then koer
            // up to its goose, the throttle at 60 % for 1 s) it does not reset before this step
            // either (peak 5543 rpm then, 5885 now). Pinned: at most the one reset.
            assert!(resets <= 1, "koer after stall: {resets} resets in the goose");
            assert_eq!(run.status, RunStatus::Finished, "{fails:?}");
            // Named (RUTH R11, r11-plant-physics.md section 7): L9 and L22 (L17 before the routine pressed
            // the brake) fail now. A9L enters
            // the engine-running test once its coolant reads about 170 degF (runs on both builds:
            // with STI grounded from the start and warm-up at 60x it raises the idle between
            // 166 and 172 degF). With the engine's own heat balance the coolant gets there at
            // about 6.5 s, inside the interrupted part above (1921 rpm at its cancel, 1212 before:
            // the old plant reached 166 degF at that instant), so a test has begun and been stopped
            // when this routine asks for one, and A9L starts no second test in the same key-on (the
            // same sequence with STI left open in the first part runs it: 1613 rpm, codes sent).
            let stopped_before = run.failed == 2 && fails[0].starts_with("line 9:") && fails[1].starts_with("line 22:");
            assert!(run.failed == 0 || (run.failed == 1 && fails[0].contains("got 10")) || stopped_before, "{fails:?}");
        } else {
            assert_eq!((run.status, run.failed, resets), (RunStatus::Finished, 0, 0), "{file} after the routines before it: {fails:?}");
        }
    }
}

/// T44: with the key off, `start` ends the routine at once with "Ignition off", rather than
/// cranking an engine that cannot run until the start timeout; on BenchHost and in the session.
#[test]
fn start_with_the_ignition_off_aborts_at_once() {
    use eec_emu::session::{Command, PlantKind, RoutineSource, Value};
    let Some(rom) = common::a9l_image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
    let t0 = host.now_s();
    let run = host.run(routine::parse("key off\nstart\nwait 30\n").unwrap(), 60.0);
    assert_eq!(run.status, RunStatus::Aborted("Ignition off".into()));
    assert_eq!(run.log.last().map(|l| (l.line, l.text.as_str())), Some((2, "start: Ignition off")));
    assert_eq!(host.now_s(), t0, "no time passed");
    assert!(!host.power.module_on());

    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let v = s.execute(Command::Routine { source: RoutineSource::Text("key off\nstart\nwait 30\n".into()), max_seconds: None }).unwrap();
    assert_eq!((v.get("status"), v.get("reason")), (Some(&Value::from("aborted")), Some(&Value::from("Ignition off"))));
    assert_eq!(v.get("seconds").and_then(Value::as_f64), Some(0.0));
}

/// `expect phases` sees every phase since the routine started, also those before a key off and
/// on or a key cycle part-way through it, on BenchHost and in the session.
#[test]
fn expect_phases_reaches_back_past_a_power_cycle() {
    use eec_emu::session::{Command, PlantKind, RoutineSource, Value};
    let Some(rom) = common::a9l_image() else { return };
    let texts = [
        "key start\nwait 3\nkey off\nwait 1\nkey on\nwait 2\nexpect phases crank after-start unpowered power-up prime\n",
        "key start\nwait 3\nkey cycle\nwait 2\nexpect phases crank after-start power-up prime\n",
    ];
    for text in texts {
        let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), common::engine());
        let run = host.run(routine::parse(text).unwrap(), 60.0);
        for l in &run.log {
            eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
        }
        assert_eq!((run.status, run.passed, run.failed), (RunStatus::Finished, 1, 0), "BenchHost: {text}");

        let mut s = common::session();
        s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        let v = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: None }).unwrap();
        assert_eq!((v.get("status"), v.get("failed")), (Some(&Value::from("finished")), Some(&Value::from(0))), "session: {text}: {v:?}");
    }
}

/// The wire-fault built-ins (faults F2) on `BenchHost`, which has no session and so no faults:
/// L3 `fault ect open` is refused and L9 `expect fault-codes` finds no active fault. Through the
/// session the routine passes with 51 (tests/faults.rs `a9l_builtin_wire_fault_koeo`).
#[test]
fn wire_fault_koeo() {
    run_builtin_failing("wire-fault-koeo.routine", &[3, 9]);
}

/// The scan built-in on `BenchHost`: L8 is refused, and L10-L13 fail with no scan tool here.
#[test]
fn wire_fault_scan() {
    run_builtin_failing("wire-fault-scan.routine", &[8, 10, 11, 12, 13]);
}
