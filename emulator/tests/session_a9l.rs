//! The command layer (`src/session.rs`) against A9L: the same commands give the same responses,
//! snapshots restore exactly, calibration edits undo byte for byte, and a run through commands is
//! the same run as the harness gives directly (`docs/plans/definition-workbench.md`, phase 1).
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

fn ram(cpu: &Cpu) -> Vec<u8> {
    (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect()
}

fn load(rom: &[u8]) -> Session {
    let mut s = Session::new();
    s.execute(Command::Load { name: "A9L.bin".into(), image: rom.to_vec() }).unwrap();
    s
}

fn secs(s: f64) -> Command {
    Command::Run(RunLength::Seconds(s))
}

fn engine(f: impl FnOnce(&mut EngineSettings)) -> Command {
    let mut e = EngineSettings::default();
    f(&mut e);
    Command::Engine(e)
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or_else(|| panic!("no number '{key}' in {v:?}"))
}

/// A script that touches every kind of command: inputs, the engine, memory, edits, snapshots,
/// lookups, disassembly, readings and a routine.
fn script(rom: &[u8]) -> Vec<Command> {
    vec![
        Command::Load { name: "A9L.bin".into(), image: rom.to_vec() },
        Command::Info,
        Command::SetAd { channel: 1, counts: 600 },
        Command::Plant(PlantKind::Engine),
        engine(|e| {
            e.hold = Some(true);
            e.temperature = Some(85.0);
            e.rpm = Some(1500.0);
        }),
        secs(1.0),
        engine(|e| e.mode = Some(EngineMode::Crank)),
        secs(3.0),
        Command::Snapshot { name: "running".into() },
        Command::PokeCal { addr: 0x9574, bytes: vec![0x40, 0x41, 0x42] },
        secs(0.5),
        Command::A9lReadings,
        Command::Diff { a: "running".into(), b: None },
        Command::Restore { name: "running".into() },
        Command::Edits,
        Command::Run(RunLength::Instructions(200_000)),
        Command::Lookups,
        Command::Read { addr: 0x00A0, len: 32 },
        Command::ReadWord { addr: 0x00AE },
        Command::WriteRam { addr: 0x0300, bytes: vec![1, 2, 3] },
        Command::TableCells { addr: 0x9574, rows: 8, cols: 10, signed: false },
        Command::FunctionPoints { addr: 0x9504, word: true, x_signed: false, y_signed: false },
        Command::Disassemble { addr: 0x56EC, count: 12 },
        Command::Routine { source: RoutineSource::Text("throttle 10 over 0.5\nwait 1\nexpect running\n".into()), max_seconds: Some(5.0) },
        Command::KeyCycle,
        Command::Codes,
        Command::Info,
    ]
}

#[test]
fn the_same_commands_give_the_same_responses() {
    let Some(rom) = common::a9l_image() else { return };
    let run = || {
        let mut s = Session::new();
        let out: Vec<_> = script(&rom).into_iter().map(|c| s.execute(c)).collect();
        (out, ram(s.cpu().unwrap()))
    };
    let (a, ram_a) = run();
    let (b, ram_b) = run();
    for (i, r) in a.iter().enumerate() {
        assert!(r.is_ok(), "command {i} failed: {r:?}");
    }
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x, y, "response {i} differs");
    }
    assert_eq!(ram_a, ram_b, "RAM identical");
    // The script did something: the engine ran, the edit changed RAM, and lookups were recorded.
    assert!(num(a[11].as_ref().unwrap(), "rpm") > 1400.0, "{:?}", a[11]);
    assert!(num(a[12].as_ref().unwrap(), "count") > 0.0);
    assert!(!a[16].as_ref().unwrap().get("tables").unwrap().as_list().unwrap().is_empty());
}

#[test]
fn restore_and_diff() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(secs(1.0)).unwrap();
    s.execute(Command::Snapshot { name: "a".into() }).unwrap();
    s.execute(secs(1.0)).unwrap();
    s.execute(Command::Snapshot { name: "b".into() }).unwrap();
    let ab = s.execute(Command::Diff { a: "a".into(), b: Some("b".into()) }).unwrap();
    assert!(num(&ab, "count") > 0.0, "a second of running changes RAM");
    assert_eq!(num(&ab, "rom_bytes_differ"), 0.0);
    // Back to a: nothing differs; run the same second again and it matches b exactly.
    s.execute(Command::Restore { name: "a".into() }).unwrap();
    assert_eq!(num(&s.execute(Command::Diff { a: "a".into(), b: None }).unwrap(), "count"), 0.0);
    s.execute(secs(1.0)).unwrap();
    let again = s.execute(Command::Diff { a: "b".into(), b: None }).unwrap();
    assert_eq!(num(&again, "count"), 0.0, "{again:?}");
    assert_eq!(num(&again, "time_a"), num(&again, "time_b"));
    let list = s.execute(Command::Snapshots).unwrap();
    assert_eq!(list.get("snapshots").unwrap().as_list().unwrap().len(), 2);
}

#[test]
fn calibration_edits_undo_byte_for_byte() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    assert_eq!(s.current_image().unwrap(), rom, "an unedited image comes back byte-identical");
    let info = s.execute(Command::Info).unwrap();
    assert_eq!(info.get("image_last").and_then(Value::as_str), Some("0x9FFF"), "32K image");
    // Outside the image: RAM, past the end of a 32K image, and straddling its end.
    for (addr, n) in [(0x1FFE, 4), (0x0200, 1), (0xA000, 1), (0x9FFE, 3), (0xFFFE, 2)] {
        assert!(s.execute(Command::PokeCal { addr, bytes: vec![0; n] }).is_err(), "{addr:04x}+{n}");
    }
    s.execute(Command::PokeCal { addr: 0x9574, bytes: vec![0; 80] }).unwrap();
    s.execute(Command::PokeCal { addr: 0x95A0, bytes: vec![0xFF; 40] }).unwrap();
    s.execute(Command::PokeCal { addr: 0x9FFE, bytes: vec![0x12, 0x34] }).unwrap();
    s.execute(secs(0.5)).unwrap();
    s.execute(Command::Reset).unwrap();
    let edited = s.current_image().unwrap();
    assert_ne!(edited, rom);
    assert_eq!(&edited[0x7FFE..], &[0x12, 0x34], "edits survive a reset");
    s.execute(secs(0.5)).unwrap();
    s.execute(Command::UndoEdits { last: None }).unwrap();
    assert_eq!(s.current_image().unwrap(), rom, "undo restores the image byte for byte");
    let rom_in_memory: Vec<u8> = (0x2000u32..0xA000).map(|a| s.cpu().unwrap().bus.peek8(a as u16)).collect();
    assert_eq!(rom_in_memory, rom);
}

/// The engine run through commands is the run `harness::run_seconds` gives directly.
#[test]
fn an_engine_run_by_commands_matches_the_harness() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    harness::run_seconds(&mut cpu, &mut e, 2.0);
    e.ctl.mode = EngineMode::Crank;
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.1;
    harness::run_seconds(&mut cpu, &mut e, 3.0);
    harness::run_seconds(&mut cpu, &mut e, 2.0);

    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(engine(|x| {
        x.hold = Some(true);
        x.temperature = Some(85.0);
    }))
    .unwrap();
    s.execute(secs(2.0)).unwrap();
    s.execute(engine(|x| {
        x.mode = Some(EngineMode::Crank);
        x.rpm = Some(2000.0);
        x.throttle = Some(10.0);
    }))
    .unwrap();
    s.execute(secs(3.0)).unwrap();
    let last = s.execute(secs(2.0)).unwrap();
    assert_eq!(num(&last, "watchdog_resets") + num(&last, "illegal"), 0.0);

    let c = s.cpu().unwrap();
    assert_eq!((c.pc, c.states, c.stats.instructions), (cpu.pc, cpu.states, cpu.stats.instructions));
    assert_eq!(ram(c), ram(&cpu), "RAM identical");
    assert_eq!(c.bus.periph.hso_log, cpu.bus.periph.hso_log, "outputs identical");
    let se = s.engine().unwrap();
    assert_eq!(se.state.rpm.to_bits(), e.state.rpm.to_bits());
    assert_eq!(se.ctl.mode, EngineMode::Run);
    let r = s.execute(Command::A9lReadings).unwrap();
    assert!((num(&r, "rpm") - 2000.0).abs() < 20.0, "{r:?}");
}

/// The built-in KOEO routine through the routine command, on the bench: codes 11 10 11.
#[test]
fn koeo_routine_on_the_bench() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(secs(3.0)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("koeo".into()), max_seconds: None }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!((num(&r, "passed"), num(&r, "failed")), (1.0, 0.0), "{r:?}");
    // The codes command sees the same STO output.
    let codes = s.execute(Command::Codes).unwrap();
    let fast: Vec<_> = codes.get("blocks").unwrap().as_list().unwrap().iter().filter(|b| b.get("class").and_then(Value::as_str) == Some("fast")).cloned().collect();
    assert_eq!(fast.last().unwrap().get("codes"), Some(&Value::from(vec![11u16, 10, 11])));
}

#[test]
fn routines_needing_the_engine_say_so() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("city-drive".into()), max_seconds: Some(10.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("aborted"));
    assert!(r.get("reason").and_then(Value::as_str).unwrap().contains("engine"), "{r:?}");
}
