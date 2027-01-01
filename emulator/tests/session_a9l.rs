//! The command layer (`src/session.rs`) against A9L: the same commands give the same responses,
//! snapshots restore exactly, calibration edits undo byte for byte, and a run through commands is
//! the same run as the harness gives directly (`docs/plans/definition-workbench.md`, phase 1).
mod common;

use eec_emu::addr::Addr;
use eec_emu::cpu::Cpu;
use eec_emu::engine::EngineMode;
use eec_emu::harness;
use eec_emu::identity;
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::phase::{Bit, ClosedTest, PhaseProfile, StartPhase};
use eec_emu::ledger::StrategyLedger;
use eec_emu::power::{KeyPosition, OffCause, PowerEvent};
use eec_emu::routine::RoutineHost;
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value, MAX_OUTPUT_HISTORY};
use eec_emu::tables;

fn ram(cpu: &Cpu) -> Vec<u8> {
    (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect()
}

fn load(rom: &[u8]) -> Session {
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom.to_vec(), layout: None }).unwrap();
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

/// The MAF backflow correction (0x9BA0) multiplies the air charge on every PIP, so an edit to
/// it changes RAM at any running point. 0xA0 is ×1.25 (stock cells are near 0x80, ×1.0).
fn maf_edit() -> Command {
    Command::PokeCal { addr: Addr::from(0x9BA0), bytes: vec![0xA0; 80] }
}

/// A script that touches every kind of command: inputs, the engine, memory, edits, snapshots,
/// lookups, disassembly, readings, outputs, the definition, a routine and the log.
fn script(rom: &[u8]) -> Vec<Command> {
    vec![
        Command::Load { path: "A9L.bin".into(), image: rom.to_vec(), layout: None },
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
        secs(0.5),
        Command::Snapshot { name: "plain".into() }, // 10: half a second unedited
        Command::Restore { name: "running".into() },
        maf_edit(),
        secs(0.5),
        Command::Readings,                                  // 14
        Command::Diff { a: "plain".into(), b: None },          // 15: edited against unedited
        Command::Restore { name: "running".into() },
        Command::Edits,                                        // 17: the restore took the edit away
        secs(0.5),
        Command::Diff { a: "plain".into(), b: None },          // 19: unedited against unedited
        Command::Run(RunLength::Instructions(200_000)),
        Command::Lookups,                                      // 21
        Command::Read { addr: Addr::from(0x00A0), len: 32 },
        Command::ReadWord { addr: 0x00AE },
        Command::WriteRam { addr: 0x0300, bytes: vec![1, 2, 3] },
        Command::TableCells { addr: 0x9574, rows: 8, cols: 10, signed: false },
        Command::FunctionPoints { addr: 0x9504, word: true, x_signed: false, y_signed: false },
        Command::Disassemble { addr: 0x56EC.into(), count: 12 },
        Command::SetHsiWave { pin: 4, hz: 50.0 },
        Command::Inputs,
        Command::Outputs { last: Some(50) },
        Command::Definition,
        Command::Routine { source: RoutineSource::Text("throttle 10 over 0.5\nwait 1\nexpect running\n".into()), max_seconds: Some(5.0) },
        Command::KeyCycle,
        Command::Codes,
        Command::DropSnapshot { name: "plain".into() },
        Command::Log,
        Command::Info,
    ]
}

#[test]
fn the_same_commands_give_the_same_responses() {
    let Some(rom) = common::a9l_image() else { return };
    let run = || {
        let mut s = common::session();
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
    let r = |i: usize| a[i].as_ref().unwrap();
    // The script did something: the engine ran and lookups were recorded.
    assert!(num(r(14), "rpm") > 1400.0, "{:?}", r(14));
    assert!(!r(21).get("tables").unwrap().as_list().unwrap().is_empty());
    // The edit changed RAM: the edited run differs from the unedited run of the same half
    // second from the same snapshot, which (19) does not differ from itself.
    assert_eq!(num(r(19), "count"), 0.0, "{:?}", r(19));
    assert_eq!(num(r(19), "rom_bytes_differ"), 0.0);
    assert!(num(r(15), "count") > 0.0, "{:?}", r(15));
    assert_eq!(num(r(15), "rom_bytes_differ"), 80.0, "the snapshot taken before the edit does not have it");
    assert_eq!(num(r(17), "count"), 0.0, "restore brought back the edit record of the snapshot");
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
        assert!(s.execute(Command::PokeCal { addr: Addr::from(addr), bytes: vec![0; n] }).is_err(), "{addr:04x}+{n}");
    }
    s.execute(Command::PokeCal { addr: Addr::from(0x9574), bytes: vec![0; 80] }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x95A0), bytes: vec![0xFF; 40] }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x9FFE), bytes: vec![0x12, 0x34] }).unwrap();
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

/// The engine run through commands is the run `harness::run_seconds_powered` gives directly. Both
/// end each run where `ModulePower::run_end` says (counted from the last run's nominal end when
/// nothing moved the machine between), which the legacy `harness::run_seconds` does not.
#[test]
fn an_engine_run_by_commands_matches_the_harness() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    let mut power = eec_emu::power::ModulePower::new(Some(common::kam()));
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    harness::run_seconds_powered(&mut cpu, &mut e, &mut power, 2.0);
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.1;
    harness::run_seconds_powered(&mut cpu, &mut e, &mut power, 3.0);
    harness::run_seconds_powered(&mut cpu, &mut e, &mut power, 2.0);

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
    // Outputs identical: the session moves the core's HSO log into its own history as it runs,
    // so compare that history, event for event, with the harness's log.
    assert!(!cpu.bus.periph.hso_log.is_empty() && cpu.bus.periph.hso_log.len() < cpu.bus.periph.hso_log_limit, "the harness log holds the whole run");
    assert_eq!(c.bus.periph.hso_fired, cpu.bus.periph.hso_fired);
    assert_eq!(c.bus.periph.lso, cpu.bus.periph.lso);
    let outs = s.execute(Command::Outputs { last: Some(MAX_OUTPUT_HISTORY) }).unwrap();
    assert_eq!(num(&outs, "hso_lost"), 0.0);
    let hso = outs.get("hso_commands").and_then(Value::as_list).unwrap();
    assert_eq!(hso.len(), cpu.bus.periph.hso_log.len(), "every HSO command");
    for (got, want) in hso.iter().zip(&cpu.bus.periph.hso_log) {
        let t = want.state as f64 / DEFAULT_STATES_PER_SECOND as f64;
        assert_eq!((got.get("t"), got.get("cmd"), got.get("time")), (Some(&Value::from(t)), Some(&Value::from(want.cmd)), Some(&Value::from(want.time))));
    }
    assert_eq!(num(&outs, "lso"), cpu.bus.periph.lso as f64);
    let se = s.engine().unwrap();
    assert_eq!(se.state.rpm.to_bits(), e.state.rpm.to_bits());
    assert_eq!(se.mode(), EngineMode::Run);
    let r = s.execute(Command::Readings).unwrap();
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
    assert_eq!(r.get("reason").and_then(Value::as_str), Some("Requires Engine vehicle"), "{r:?}");
}

fn list(v: &Value, key: &str) -> Vec<Value> {
    v.get(key).and_then(Value::as_list).unwrap_or_else(|| panic!("no list '{key}' in {v:?}")).to_vec()
}

fn fast_codes(s: &mut Session) -> Option<Value> {
    let codes = s.execute(Command::Codes).unwrap();
    list(&codes, "blocks").into_iter().rfind(|b| b.get("class").and_then(Value::as_str) == Some("fast")).and_then(|b| b.get("codes").cloned())
}

/// Identity is computed on load and shown by info exactly as `identity::identify` gives it; the
/// A9L features follow the definition verified for the strategy.
#[test]
fn identity_and_the_a9l_gate() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    let info = s.execute(Command::Info).unwrap();
    let bus = &machine_with_rom(&rom).unwrap().bus;
    let id = identity::identify(bus);
    assert_eq!(id.key(), common::gufb_key());
    let shown = info.get("identity").unwrap();
    assert_eq!(shown.get("strategy").and_then(Value::as_str), Some(id.key().to_string().as_str()));
    assert_eq!(shown.get("calibration").and_then(Value::as_str), Some(id.calibration.to_string().as_str()));
    assert_eq!(shown.get("fingerprint").and_then(Value::as_str), Some(id.fingerprint.to_string().as_str()));
    assert_eq!(shown.get("verdict").and_then(Value::as_str), Some("ok"));
    let def = tables::definition_for(common::library(), bus).expect("A9L has a definition");
    assert_eq!(info.get("definition").and_then(Value::as_str), Some(def.name.as_str()));
    let m = info.get("definition_match").unwrap();
    assert_eq!(m.get("kind").and_then(Value::as_str), Some("verified"));
    assert_eq!(s.execute(Command::Definition).unwrap().get("match"), Some(m));
    assert_eq!(info.get("a9l_features"), Some(&Value::Bool(true)));
    // Another strategy (LA3) gets no A9L features, whatever its file is called.
    if let Some(la3) = common::rom("T23B/roms/openeec-la3-la3.bin") {
        let mut s = common::session();
        let info = s.execute(Command::Load { path: "A9L.bin".into(), image: la3, layout: None }).unwrap();
        assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)));
        // The strategies with a bench profile, in registry order (ANY1 and GUFB since EDIS E4 S4).
        let bench = common::library().list_with(eec_emu::ledger::Capability::Bench);
        assert!(s.execute(Command::Plant(PlantKind::Bench)).unwrap_err().contains(&format!("not {bench}")));
        assert_eq!(s.execute(Command::Definition).unwrap().get("name"), Some(&Value::Null));
    }
}

/// A data word the walk's table scans read, edited to equal a table entry, is a calibration
/// edit: the reached program is unchanged, so the image is still verified GUFB and keeps the A9L
/// features. FACT (2026-11-19): under identity scheme 2, A9L with 0x2284 (2358) := 0x2c61 (the
/// entry of the real cell at 0x22a4) was reported only related to GUFB and refused them.
#[test]
fn a_data_word_equal_to_a_table_entry_keeps_the_a9l_features() {
    let Some(rom) = common::a9l_image() else { return };
    let mut edited = rom.clone();
    assert_eq!(u16::from_le_bytes([rom[0x284], rom[0x285]]), 0x2358);
    edited[0x284..0x286].copy_from_slice(&0x2c61u16.to_le_bytes());
    let mut s = load(&edited);
    let info = s.execute(Command::Info).unwrap();
    let id = identity::identify(&machine_with_rom(&rom).unwrap().bus);
    let shown = info.get("identity").unwrap();
    assert_eq!(shown.get("strategy").and_then(Value::as_str), Some(common::gufb_key().to_string().as_str()));
    assert_ne!(shown.get("calibration").and_then(Value::as_str), Some(id.calibration.to_string().as_str()), "the edit is calibration");
    assert_eq!(info.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str), Some("verified"));
    assert_eq!(info.get("a9l_features"), Some(&Value::Bool(true)));
    s.execute(Command::KeyCycle).unwrap();
}

/// The A9L-only commands an image that is not GUFB must refuse.
fn refuses_a9l_features(s: &mut Session, what: &str) {
    // Each refusal names the strategies with the profile, in registry order (the bench's lists
    // ANY1 too since EDIS E4 S4, the dashboard's since S5).
    for (kind, c) in [(PlantKind::Engine, eec_emu::ledger::Capability::Engine), (PlantKind::Bench, eec_emu::ledger::Capability::Bench)] {
        let e = s.execute(Command::Plant(kind)).unwrap_err();
        assert!(e.contains(&format!("not {}", common::library().list_with(c))), "{what}: {e}");
    }
    assert!(s.execute(Command::KeyCycle).is_err(), "{what}: key_cycle");
    let e = s.execute(Command::Readings).unwrap_err();
    assert!(e.contains(&format!("not {}", common::library().list_with(eec_emu::ledger::Capability::Dashboard))), "{what}: readings: {e}");
    assert!(s.execute(Command::Codes).is_err(), "{what}: codes");
    assert_eq!(s.execute(Command::Info).unwrap().get("plant").and_then(Value::as_str), Some("none"), "{what}");
    // A routine runs without a plant, but its steps that read A9L's RAM or decode A9L's STO
    // codes get nothing: A9L's addresses mean nothing in another strategy. Both images do pulse
    // A9L's STO bit in this routine (opening both STO gates, the harvest's and sto_blocks', decodes
    // codes for them), so "none sent" here comes from the gates, not from a silent line.
    let mut fails = |text: &str, secs: f64| {
        let r = s_routine(s, text, secs);
        assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{what}: {r:?}");
        assert_eq!(r.get("passed").and_then(Value::as_i64), Some(0), "{what}: {r:?}");
        let log = r.get("log").and_then(Value::as_list).unwrap();
        log.iter().filter(|l| l.get("kind").and_then(Value::as_str) == Some("fail") && l.get("line").and_then(Value::as_i64) > Some(0)).filter_map(|l| l.get("text").and_then(Value::as_str)).map(str::to_string).collect::<Vec<_>>()
    };
    let text = "expect ecu-rpm >= 0\nexpect lambse 0..10\nexpect not closed-loop\nexpect spark-cmd -90..90\nwait until synced timeout 0.2\n";
    let want = ["ecu-rpm >= 0: not available", "lambse in 0..10: not available", "closed-loop clear: not available", "spark-cmd in -90..90: not available", "Timeout: synced set (--)"];
    assert_eq!(fails(text, 5.0), want, "{what}: module-only signals");
    assert_eq!(fails("sti ground\nwait 57\nexpect codes 11 10 11\nsti open\n", 70.0), ["codes: wanted 11 10 11, none sent"], "{what}: codes");
}

fn s_routine(s: &mut Session, text: &str, max_seconds: f64) -> Value {
    s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(max_seconds) }).unwrap()
}

/// GUF1 (A9P) shares much of GUFB's code but keeps its tables elsewhere: no definition, no match,
/// and the engine plant (built for A9L's RAM) is refused.
#[test]
fn a_guf1_image_gets_no_a9l_features() {
    let Some(a9p) = common::rom("d444a58c/roms/A9P.BIN") else { return };
    let mut s = common::session();
    let info = s.execute(Command::Load { path: "A9L.bin".into(), image: a9p.clone(), layout: None }).unwrap();
    let id = identity::identify(&machine_with_rom(&a9p).unwrap().bus);
    assert_ne!(id.key(), common::gufb_key());
    assert_eq!(info.get("identity").and_then(|i| i.get("strategy")).and_then(Value::as_str), Some(id.key().to_string().as_str()));
    assert_eq!(info.get("definition"), Some(&Value::Null));
    assert_eq!(info.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str), Some("none"));
    assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)));
    refuses_a9l_features(&mut s, "A9P");
}

/// A9L2, a patched GUFB, is reported as related to GUFB (the numbers of `tables::match_definition`)
/// by info and definition, and still gets none of the A9L features: its code differs, so the A9L
/// RAM addresses are not verified for it.
#[test]
fn a_patched_gufb_is_related_and_gets_no_a9l_features() {
    let Some(a9l2) = common::rom("e449c592/roms/A9L2_220405.bin") else { return };
    let mut s = common::session();
    let info = s.execute(Command::Load { path: "A9L.bin".into(), image: a9l2, layout: None }).unwrap();
    assert_eq!(info.get("definition"), Some(&Value::Null));
    assert_eq!(info.get("a9l_features"), Some(&Value::Bool(false)));
    let m = info.get("definition_match").unwrap();
    assert_eq!(m.get("kind").and_then(Value::as_str), Some("related"), "{m:?}");
    assert_eq!(m.get("nearest").and_then(Value::as_str), Some("GUFB"));
    assert_eq!(m.get("nearest_strategy").and_then(Value::as_str), Some(common::gufb_key().to_string().as_str()));
    let n = |k: &str| m.get(k).and_then(Value::as_i64).unwrap();
    assert_eq!((n("changed"), n("changed_constant"), n("added"), n("missing")), (49, 12, 134, 12));
    let text = m.get("text").and_then(Value::as_str).unwrap();
    assert!(text.starts_with("nearest verified: GUFB") && text.contains("49 instructions changed"), "{text}");
    let d = s.execute(Command::Definition).unwrap();
    assert_eq!(d.get("name"), Some(&Value::Null));
    assert_eq!(d.get("match"), Some(m));
    assert!(d.get("tables").and_then(Value::as_list).unwrap().is_empty());
    refuses_a9l_features(&mut s, "A9L2");
    assert!(s.execute(Command::Plant(PlantKind::Engine)).unwrap_err().contains(text), "the refusal says how close it is");
}

/// The definition command lists the built-in tables and functions with their scaling, axes and
/// what the run confirmed; lookups carry the same provenance.
#[test]
fn definition_and_lookup_provenance() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(engine(|e| {
        e.hold = Some(true);
        e.temperature = Some(88.0);
        e.rpm = Some(2000.0);
        e.throttle = Some(15.0);
    }))
    .unwrap();
    s.execute(secs(1.0)).unwrap();
    s.execute(engine(|e| e.mode = Some(EngineMode::Crank))).unwrap();
    s.execute(secs(6.0)).unwrap();
    let d = s.execute(Command::Definition).unwrap();
    let def = common::a9l_definition();
    assert_eq!(d.get("name").and_then(Value::as_str), Some(def.name.as_str()));
    assert_eq!(d.get("source").and_then(Value::as_str), Some(def.source.as_str()));
    let tabs = list(&d, "tables");
    assert_eq!(tabs.len(), def.tables.len());
    let t = tabs.iter().find(|t| t.get("addr").and_then(Value::as_str) == Some("0x9574")).unwrap();
    assert_eq!((num(t, "rows"), num(t, "cols"), num(t, "scale")), (8.0, 10.0, 0.25));
    assert_eq!(t.get("unit").and_then(Value::as_str), Some("° BTDC"));
    assert_eq!(t.get("signed"), Some(&Value::Bool(false)));
    let col_axis = t.get("col_axis").unwrap();
    assert_eq!(col_axis.get("name").and_then(Value::as_str), Some("RPM"));
    assert_eq!(list(col_axis, "labels")[6], Value::Num(2000.0));
    // 0x9BA0 is read on every PIP with 10 columns: confirmed. A table never read is null.
    let maf = tabs.iter().find(|t| t.get("addr").and_then(Value::as_str) == Some("0x9BA0")).unwrap();
    assert_eq!(maf.get("confirmed"), Some(&Value::Bool(true)));
    let trq = tabs.iter().find(|t| t.get("addr").and_then(Value::as_str) == Some("0x96C0")).unwrap();
    let cursor_saw = s.execute(Command::Lookups).unwrap();
    let seen_9_6c0 = list(&cursor_saw, "tables").iter().any(|t| t.get("addr").and_then(Value::as_str) == Some("0x96C0"));
    assert_eq!(trq.get("confirmed") == Some(&Value::Null), !seen_9_6c0);
    let funs = list(&d, "functions");
    assert_eq!(funs.len(), def.functions.len());
    let inj = funs.iter().find(|f| f.get("addr").and_then(Value::as_str) == Some("0x9B30")).unwrap();
    assert_eq!(inj.get("width").and_then(Value::as_str), Some("byte"));
    assert_eq!(inj.get("confirmed"), Some(&Value::Bool(true)), "{inj:?}");
    // Lookups name the definition and say whether the call agreed with it.
    let lk = list(&cursor_saw, "tables");
    let row = lk.iter().find(|t| t.get("addr").and_then(Value::as_str) == Some("0x9BA0")).unwrap();
    assert_eq!(row.get("definition").and_then(Value::as_str), Some(def.name.as_str()));
    assert_eq!(row.get("confirmed"), Some(&Value::Bool(true)));
    for f in list(&cursor_saw, "functions") {
        let named = f.get("name") != Some(&Value::Null);
        assert_eq!(f.get("definition") != Some(&Value::Null), named, "{f:?}");
        assert_eq!(f.get("confirmed") != Some(&Value::Null), named, "{f:?}");
    }
}

/// table_cells, function_points and disassemble give what tables.rs and the decoder give, and
/// the values the research lists for A9L.
#[test]
fn reads_match_the_tables_module_and_the_decoder() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    let cells = s.execute(Command::TableCells { addr: 0x9574, rows: 8, cols: 10, signed: false }).unwrap();
    let grid: Vec<Vec<f64>> = list(&cells, "cells").iter().map(|r| r.as_list().unwrap().iter().map(|c| c.as_f64().unwrap()).collect()).collect();
    // An independent machine, read through tables.rs.
    let reference = machine_with_rom(&rom).unwrap();
    let bus = &reference.bus;
    let want = tables::read_cells(bus, 0x9574, 80, false);
    assert_eq!(grid.concat(), want);
    // Research a9l-tables-and-idle.md: row 0 starts 28°, 28°, 28°, 31°; (7, 9) is 21°; (3, 7) is 40°.
    assert_eq!(&grid[0][..4], &[112.0, 112.0, 112.0, 124.0]);
    assert_eq!((grid[7][9] * 0.25, grid[3][7] * 0.25), (21.0, 40.0));
    let signed = s.execute(Command::TableCells { addr: 0x9710, rows: 8, cols: 7, signed: true }).unwrap();
    let flat: Vec<f64> = list(&signed, "cells").iter().flat_map(|r| r.as_list().unwrap().iter().map(|c| c.as_f64().unwrap()).collect::<Vec<_>>()).collect();
    assert_eq!(flat, tables::read_cells(bus, 0x9710, 56, true));
    let pts = s.execute(Command::FunctionPoints { addr: 0x9504, word: true, x_signed: false, y_signed: false }).unwrap();
    let got: Vec<(f64, f64)> = list(&pts, "points").iter().map(|p| (p.as_list().unwrap()[0].as_f64().unwrap(), p.as_list().unwrap()[1].as_f64().unwrap())).collect();
    assert_eq!(got, tables::read_function(bus, 0x9504, tables::Width::Word, false, false));
    assert_eq!(&got[..3], &[(0.0, 32.0), (4000.0, 32.0), (7200.0, 74.0)]);
    let d = s.execute(Command::Disassemble { addr: 0x56EC.into(), count: 3 }).unwrap();
    let ins = list(&d, "instructions");
    assert_eq!(ins[0].get("bytes").and_then(Value::as_str), Some("a0 a6 30"));
    assert_eq!(ins[0].get("text").and_then(Value::as_str), Some("ldw   R30,Ra6"));
    assert_eq!(ins[2].get("addr").and_then(Value::as_str), Some("0x56F2"));
    let cpu = &reference;
    for i in &ins {
        let a = u16::from_str_radix(i.get("addr").and_then(Value::as_str).unwrap().trim_start_matches("0x"), 16).unwrap();
        assert_eq!(i.get("text").and_then(Value::as_str), Some(cpu.decode_at(a).to_string().as_str()));
    }
}

/// A snapshot holds the plant, the lookup record, the inputs and the STO record as well as the
/// CPU and the edits, and restore brings all of them back.
#[test]
fn restore_brings_back_plant_cursor_inputs_and_sto() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(secs(3.0)).unwrap();
    s.execute(Command::KeyCycle).unwrap();
    s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
    s.execute(Command::SetAd { channel: 1, counts: 777 }).unwrap();
    s.execute(secs(16.0)).unwrap();
    assert_eq!(fast_codes(&mut s), Some(Value::from(vec![11u16, 10, 11])), "KOEO codes before the snapshot");
    let before = (s.execute(Command::Inputs).unwrap(), s.execute(Command::Lookups).unwrap(), s.execute(Command::Codes).unwrap());
    s.execute(Command::Snapshot { name: "koeo".into() }).unwrap();
    // Change every part: plant, inputs, and (by a reset) the cursor and the STO record.
    s.execute(Command::Plant(PlantKind::None)).unwrap();
    s.execute(Command::SetAd { channel: 1, counts: 5 }).unwrap();
    s.execute(Command::SetHsi { pins: 0xFF }).unwrap();
    s.execute(Command::Reset).unwrap();
    assert!(list(&s.execute(Command::Lookups).unwrap(), "tables").is_empty());
    assert!(list(&s.execute(Command::Codes).unwrap(), "blocks").is_empty());
    s.execute(Command::Restore { name: "koeo".into() }).unwrap();
    assert_eq!(s.execute(Command::Info).unwrap().get("plant").and_then(Value::as_str), Some("bench"));
    assert_eq!(s.execute(Command::Inputs).unwrap(), before.0, "inputs");
    assert_eq!(s.execute(Command::Lookups).unwrap(), before.1, "lookup record");
    assert_eq!(s.execute(Command::Codes).unwrap(), before.2, "STO record");
}

/// Inputs outlive the machine: a reset and a key cycle re-apply them.
#[test]
fn inputs_survive_reset_and_key_cycle() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::SetAd { channel: 9, counts: 333 }).unwrap();
    s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 900.0, pips_per_rev: Some(4) }).unwrap();
    s.execute(Command::SetHsiWave { pin: 5, hz: 20.0 }).unwrap();
    s.execute(secs(0.5)).unwrap();
    let want = s.execute(Command::Inputs).unwrap();
    let check = |s: &Session, what: &str| {
        let p = &s.cpu().unwrap().bus.periph;
        assert_eq!(p.ad_inputs[9], 333, "{what}: A/D");
        assert_eq!(p.hsi_pins() & 0x08, 0, "{what}: STI grounded");
        assert_eq!(p.hsi_square_wave(0), eec_emu::session::pip_half_period(900.0, p.states_per_second), "{what}: PIP");
        assert_eq!(p.hsi_square_wave(5), 125_000, "{what}: HSI5 wave");
    };
    check(&s, "before");
    s.execute(Command::Reset).unwrap();
    check(&s, "after reset");
    s.execute(secs(0.5)).unwrap();
    s.execute(Command::KeyCycle).unwrap();
    check(&s, "after key cycle");
    let after = s.execute(Command::Inputs).unwrap();
    assert_eq!(after.get("ad_set"), want.get("ad_set"));
    assert_eq!(after.get("wave_hz_set"), want.get("wave_hz_set"));
    assert_eq!(after.get("hsi_set"), want.get("hsi_set"));
}

/// The STO record is moved out of the core's LSO log every million instructions inside a run;
/// a KOEO self-test in one 16 s run (about 22 such moves) still decodes to 11 10 11.
#[test]
fn sto_codes_decode_after_one_long_run() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(secs(3.0)).unwrap();
    s.execute(Command::KeyCycle).unwrap();
    s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
    let r = s.execute(secs(16.0)).unwrap();
    assert!(num(&r, "instructions") > 3_000_000.0, "several harvests inside the run: {r:?}");
    assert_eq!(fast_codes(&mut s), Some(Value::from(vec![11u16, 10, 11])));
    // The output history saw the STO line move too.
    let o = s.execute(Command::Outputs { last: Some(10) }).unwrap();
    assert!(num(&o, "lso_total") > 1000.0, "{o:?}");
    assert_eq!(list(&o, "lso_changes").len(), 10);
    // The HSO log is harvested inside the run: more commands than the core keeps between
    // harvests went through, and none were lost.
    assert!(num(&o, "hso_total") > 10_000.0, "{o:?}");
    assert_eq!(num(&o, "hso_lost"), 0.0, "{o:?}");
}

/// diff counts ROM bytes that differ once a calibration edit is made.
#[test]
fn diff_counts_rom_bytes_after_a_poke() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Snapshot { name: "stock".into() }).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x9574), bytes: vec![0, 1, 2] }).unwrap();
    let d = s.execute(Command::Diff { a: "stock".into(), b: None }).unwrap();
    assert_eq!(num(&d, "rom_bytes_differ"), 3.0);
    s.execute(Command::UndoEdits { last: None }).unwrap();
    assert_eq!(num(&s.execute(Command::Diff { a: "stock".into(), b: None }).unwrap(), "rom_bytes_differ"), 0.0);
}

/// A reset stops a running engine (the CPU it was turning is gone), and the lookup record is
/// cleared by a reset and by a key cycle.
#[test]
fn reset_stops_the_engine_and_clears_lookups() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(engine(|e| {
        e.hold = Some(true);
        e.temperature = Some(85.0);
        e.rpm = Some(1500.0);
    }))
    .unwrap();
    s.execute(secs(1.0)).unwrap();
    s.execute(engine(|e| e.mode = Some(EngineMode::Crank))).unwrap();
    s.execute(secs(3.0)).unwrap();
    assert_eq!(s.engine().unwrap().mode(), EngineMode::Run);
    assert!(!list(&s.execute(Command::Lookups).unwrap(), "tables").is_empty());
    s.execute(Command::Reset).unwrap();
    let st = s.execute(engine(|_| {})).unwrap();
    assert_eq!((st.get("mode").and_then(Value::as_str), num(&st, "rpm")), (Some("off"), 0.0));
    let lk = s.execute(Command::Lookups).unwrap();
    assert!(list(&lk, "tables").is_empty() && list(&lk, "functions").is_empty(), "{lk:?}");
    s.execute(secs(1.0)).unwrap();
    assert!(s.engine().unwrap().state.rpm < 1.0, "it stays stopped");
    assert!(!list(&s.execute(Command::Lookups).unwrap(), "tables").is_empty());
    s.execute(Command::KeyCycle).unwrap();
    let lk = s.execute(Command::Lookups).unwrap();
    assert!(list(&lk, "tables").is_empty() && list(&lk, "functions").is_empty(), "{lk:?}");
}

/// The engine command and routine steps refuse the same values with the same message
/// (`engine::Control`), and refuse NaN.
#[test]
fn engine_command_and_routines_share_ranges() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    for (set, step, part) in [
        (engine(|e| e.rpm = Some(f64::NAN)), "hold nan", "finite"),
        (engine(|e| e.rpm = Some(20_000.0)), "hold 20000", "rpm must be 0-10000"),
        (engine(|e| e.mph = Some(-1.0)), "rollers -1", "mph must be 0-200"),
        (engine(|e| e.ambient = Some(61.0)), "ambient 61", "ambient must be -40 to 60"),
        (engine(|e| e.temperature = Some(131.0)), "engine-temp 131", "temperature must be -40 to 130"),
        // The session key is warmup_rate, the routine keyword warmup (checked below).
        (engine(|e| e.warmup_rate = Some(1001.0)), "warmup 1001", "must be 0-1000"),
        (engine(|e| e.throttle = Some(100.5)), "throttle 100.5", "throttle must be 0-100"),
    ] {
        let e = s.execute(set).unwrap_err();
        let r = s.execute(Command::Routine { source: RoutineSource::Text(format!("{step}\n")), max_seconds: Some(1.0) }).unwrap_err();
        if part != "finite" {
            assert!(e.contains(part), "engine: {e}");
        } else {
            assert!(e.contains("rpm must be"), "engine: {e}");
        }
        assert!(r.contains(part), "routine '{step}': {r}");
    }
    let e = s.execute(engine(|e| e.warmup_rate = Some(1001.0))).unwrap_err();
    assert!(e.contains("warmup_rate must be 0-1000"), "engine: {e}");
    let r = s.execute(Command::Routine { source: RoutineSource::Text("warmup 1001\n".into()), max_seconds: Some(1.0) }).unwrap_err();
    assert!(r.contains("warmup must be 0-1000"), "routine: {r}");
    // Nothing reached the engine.
    let st = s.execute(engine(|_| {})).unwrap();
    assert_eq!((num(&st, "target_rpm"), num(&st, "ambient"), num(&st, "warmup_rate")), (700.0, 20.0, 1.0));
}

/// `apply_engine_settings` (the apply point the UI shares) refuses exactly what the engine
/// command refuses, with the same message, and a refused command changes nothing, even its
/// in-range fields. The fields only it and the UI send (coolant, intake air, signature PIP) take
/// effect.
#[test]
fn apply_engine_settings_refuses_what_the_engine_command_refuses() {
    use eec_emu::session::apply_engine_settings;
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    for (set, part) in [
        (engine(|e| e.rpm = Some(f64::NAN)), "rpm must be"),
        (engine(|e| e.rpm = Some(20_000.0)), "rpm must be 0-10000"),
        (engine(|e| e.throttle = Some(100.5)), "throttle must be 0-100"),
        (engine(|e| e.brake = Some(-0.5)), "brake must be 0-100"),
        (engine(|e| e.mph = Some(-1.0)), "mph must be 0-200"),
        (engine(|e| e.ambient = Some(61.0)), "ambient must be -40 to 60"),
        (engine(|e| e.temperature = Some(131.0)), "temperature must be -40 to 130"),
        (engine(|e| e.coolant = Some(131.0)), "coolant must be -40 to 130"),
        (engine(|e| e.intake_air = Some(-41.0)), "intake_air must be -40 to 130"),
        (engine(|e| e.warmup_rate = Some(1001.0)), "warmup_rate must be 0-1000"),
        (engine(|e| e.gear = Some(6)), "gear must be 0 (neutral) to 5"),
        (engine(|e| e.coil_open = Some(16)), "coil_open must be 0-15"),
        // Stock A9L is a TFI: one coil.
        (engine(|e| e.coil_open = Some(2)), "the tfi has one coil"),
        // An in-range field next to a refused one is not applied either.
        (engine(|e| { e.throttle = Some(40.0); e.signature_pip = Some(false); e.gear = Some(9); }), "gear must be"),
    ] {
        let Command::Engine(settings) = &set else { unreachable!() };
        let mut e = s.engine().unwrap().clone();
        let before = format!("{:?} {:?}", e.ctl, e.state);
        let direct = apply_engine_settings(&mut e, s.cpu().unwrap(), settings).unwrap_err();
        assert_eq!(format!("{:?} {:?}", e.ctl, e.state), before, "{part}: nothing changed");
        let via_session = s.execute(set.clone()).unwrap_err();
        assert_eq!(direct, via_session, "the same refusal");
        assert!(direct.contains(part), "{direct}");
    }
    let st = s.execute(engine(|_| {})).unwrap();
    assert_eq!((num(&st, "throttle"), num(&st, "gear")), (0.0, 0.0), "nothing reached the session's engine");
    // A hot restart, and the signature PIP off.
    let st = s.execute(engine(|e| { e.temperature = Some(20.0); e.coolant = Some(90.0); e.intake_air = Some(35.0); e.signature_pip = Some(false); })).unwrap();
    assert_eq!((num(&st, "ect_c"), num(&st, "act_c")), (90.0, 35.0), "coolant and intake air apply after temperature");
    assert!(!s.engine().unwrap().ctl.signature_pip);
}

/// A snapshot saved under a name in use replaces it.
#[test]
fn snapshot_overwrites_by_name() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(secs(0.2)).unwrap();
    s.execute(Command::Snapshot { name: "a".into() }).unwrap();
    s.execute(secs(0.3)).unwrap();
    let t2 = num(&s.execute(Command::Snapshot { name: "a".into() }).unwrap(), "time_s");
    let all = list(&s.execute(Command::Snapshots).unwrap(), "snapshots");
    assert_eq!(all.len(), 1);
    assert_eq!(num(&all[0], "time_s"), t2);
    s.execute(secs(0.3)).unwrap();
    assert_eq!(num(&s.execute(Command::Restore { name: "a".into() }).unwrap(), "time_s"), t2);
    assert!(t2 > 0.45);
}

/// When the bench (or engine) plant goes, its fuel-pump-monitor port 0x0930 goes too: the
/// strategy reads RAM there again instead of the plant's last value.
#[test]
fn removing_the_plant_removes_its_input_port() {
    let Some(rom) = common::a9l_image() else { return };
    for kind in [PlantKind::Bench, PlantKind::Engine] {
        let mut s = load(&rom);
        s.execute(Command::Plant(kind)).unwrap();
        s.execute(secs(0.5)).unwrap();
        let ports = list(&s.execute(Command::Inputs).unwrap(), "input_ports");
        assert_eq!(ports.len(), 1, "{kind:?}: {ports:?}");
        assert_eq!(ports[0].get("addr").and_then(Value::as_str), Some("0x0930"));
        s.execute(Command::WriteRam { addr: 0x0930, bytes: vec![0xA5] }).unwrap();
        let held = s.execute(Command::Read { addr: Addr::from(0x0930), len: 1 }).unwrap();
        assert_ne!(held.get("bytes"), Some(&Value::from(vec![0xA5u8])), "{kind:?}: the plant's port hides RAM");
        s.execute(Command::Plant(PlantKind::None)).unwrap();
        assert!(s.cpu().unwrap().bus.input_ports.is_empty(), "{kind:?}");
        let read = s.execute(Command::Read { addr: Addr::from(0x0930), len: 1 }).unwrap();
        assert_eq!(read.get("bytes"), Some(&Value::from(vec![0xA5u8])), "{kind:?}");
        s.execute(secs(0.2)).unwrap();
        assert!(s.cpu().unwrap().bus.input_ports.is_empty(), "{kind:?}: nothing sets it again");
    }
}

/// The engine command's ignition fields: the status reports the ignition (stock A9L: TFI from the
/// calibration), a calibration poke of Hphidres makes it EDIS-8, an override forces a kind, a
/// coil mask over 15 is refused, and the built-in edis-los routine passes on the EDIS plant.
/// `coil_open` may only name coils the ignition has once the command is applied: one on the TFI,
/// two on an EDIS-4, four on an EDIS-8, judged against an `ignition` in the same command.
#[test]
fn coil_open_bits_must_be_coils_the_ignition_has() {
    use eec_emu::engine::IgnitionChoice;
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(secs(0.1)).unwrap();
    let e = s.execute(engine(|e| e.coil_open = Some(2))).unwrap_err();
    assert_eq!(e, "coil_open 2: the tfi has one coil (bit 0)");
    s.execute(engine(|e| e.coil_open = Some(1))).unwrap();
    s.execute(engine(|e| {
        e.ignition = Some(IgnitionChoice::Edis4);
        e.coil_open = Some(2);
    }))
    .unwrap();
    let e = s.execute(engine(|e| e.coil_open = Some(4))).unwrap_err();
    assert_eq!(e, "coil_open 4: the edis-4 has 2 coils (bits 0-1)");
    let st = s.execute(engine(|e| {
        e.ignition = Some(IgnitionChoice::Edis8);
        e.coil_open = Some(8);
    }))
    .unwrap();
    assert_eq!(num(st.get("ignition").unwrap(), "coil_open"), 8.0);
    // Back to Auto in the same command, with the EDIS-8 fitted: stock A9L's calibration asks for
    // the TFI, so coil B is refused.
    s.execute(secs(0.05)).unwrap();
    let e = s.execute(engine(|e| {
        e.ignition = Some(IgnitionChoice::Auto);
        e.coil_open = Some(2);
    }))
    .unwrap_err();
    assert_eq!(e, "coil_open 2: the tfi has one coil (bit 0)");
    // The calibration as it is now, before any step has swapped the module: Hphidres = 1 asks
    // for an EDIS-8 while the TFI is still fitted.
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::PokeCal { addr: Addr::from(0x9449), bytes: vec![1] }).unwrap();
    let st = s.execute(engine(|e| e.coil_open = Some(8))).unwrap();
    assert_eq!(st.get("ignition").unwrap().get("kind").and_then(Value::as_str), Some("tfi"), "not swapped yet");
}

#[test]
fn engine_ignition_settings_and_status() {
    use eec_emu::engine::IgnitionChoice;
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(secs(0.1)).unwrap();
    let st = s.execute(engine(|_| {})).unwrap();
    let ign = st.get("ignition").unwrap();
    assert_eq!(ign.get("kind").and_then(Value::as_str), Some("tfi"));
    assert_eq!(ign.get("from_calibration").and_then(Value::as_bool), Some(true));
    assert_eq!(num(ign, "pips_per_rev"), 4.0);
    let e = s.execute(engine(|e| e.coil_open = Some(16))).unwrap_err();
    assert!(e.contains("coil_open must be 0-15"), "{e}");
    s.execute(Command::PokeCal { addr: Addr::from(0x9449), bytes: vec![1] }).unwrap();
    s.execute(secs(0.1)).unwrap();
    let st = s.execute(engine(|e| e.temperature = Some(88.0))).unwrap();
    let ign = st.get("ignition").unwrap();
    assert_eq!(ign.get("kind").and_then(Value::as_str), Some("edis-8"), "{ign:?}");
    // `selector` is the byte as read; `hphidres` stays as GUFB's name for it.
    assert_eq!((num(ign, "hphidres"), num(ign, "selector")), (1.0, 1.0));
    let defaults: Vec<&str> = ign.get("defaults").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_str).collect();
    assert!(defaults.contains(&"los_after") && defaults.contains(&"pip_rise_btdc") && !defaults.contains(&"clock_us"), "{defaults:?}");
    let unscoped: Vec<&str> = ign.get("unscoped").and_then(Value::as_list).unwrap().iter().filter_map(Value::as_str).collect();
    assert!(["read_atdc", "valid_min_us", "valid_max_us", "idm_us"].iter().all(|n| unscoped.contains(n)), "{unscoped:?}");
    assert!(!defaults.contains(&"los_exit_after") && defaults.contains(&"idm_inverted") && defaults.contains(&"los_taper_rpm"), "{defaults:?} (the recovery count has a source since EEC-V V4c)");
    let st = s.execute(engine(|e| e.ignition = Some(IgnitionChoice::Edis6))).unwrap();
    let ign = st.get("ignition").unwrap();
    assert_eq!(ign.get("choice").and_then(Value::as_str), Some("edis-6"));
    s.execute(secs(0.05)).unwrap();
    let st = s.execute(engine(|e| e.ignition = Some(IgnitionChoice::Auto))).unwrap();
    assert_eq!(st.get("ignition").unwrap().get("kind").and_then(Value::as_str), Some("edis-6"), "forced until the next step");
    s.execute(secs(0.05)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("edis-los".into()), max_seconds: None }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!(num(&r, "failed"), 0.0, "{r:?}");
    let ign = s.execute(engine(|_| {})).unwrap().get("ignition").unwrap().clone();
    assert_eq!(ign.get("kind").and_then(Value::as_str), Some("edis-8"));
    assert!(num(&ign, "los_fires") > 0.0 && num(&ign, "missing") >= 5.0, "{ign:?}");
    assert!(num(&ign, "commanded_adv") > 0.0 && (num(&ign, "fired_adv") - num(&ign, "commanded_adv")).abs() < 1.0, "{ign:?}");
    assert!((num(&ign, "landed_adv") - num(&ign, "fired_adv")).abs() < 0.05, "the spark landed where it was decided: {ign:?}");
}

/// E13 (EDIS E4 S7): `spark_only` compares the geometry's cylinders with the cylinders the
/// injectors fuel, Σ `[plant] injector_cylinders` or one per injector signal. GUFB's own profile:
/// the TFI's 8 against 8 injectors, then a forced EDIS-6's 6 (spark only). A GUFB copy with two
/// bank-fire signals of three cylinders each: the EDIS-6 is fuelled (6 = 3 + 3, where the
/// signal count, 2, would say spark only) and the TFI's 8 is not.
#[test]
fn spark_only_counts_cylinders_per_injector() {
    use eec_emu::engine::IgnitionChoice;
    use eec_emu::ledger::Registry;
    let Some(rom) = common::a9l_image() else { return };
    let mut l = StrategyLedger::clone(common::gufb());
    let e = l.profile.engine.as_mut().unwrap();
    (e.inj_hso, e.inj_bank, e.inj_cylinders) = (vec![6, 7], vec![0, 1], Some(vec![3, 3]));
    let bank_fire = Registry::from_ledgers(vec![l]);
    for (registry, tfi, edis6) in [(common::library().clone(), false, true), (bank_fire, true, false)] {
        let mut s = Session::with_registry((registry).clone());
        s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
        s.execute(Command::Plant(PlantKind::Engine)).unwrap();
        s.execute(secs(0.05)).unwrap();
        let ign = s.execute(engine(|_| {})).unwrap().get("ignition").unwrap().clone();
        assert_eq!((num(&ign, "cylinders"), ign.get("spark_only").and_then(Value::as_bool)), (8.0, Some(tfi)), "{ign:?}");
        s.execute(engine(|e| e.ignition = Some(IgnitionChoice::Edis6))).unwrap();
        s.execute(secs(0.05)).unwrap();
        let ign = s.execute(engine(|_| {})).unwrap().get("ignition").unwrap().clone();
        assert_eq!((num(&ign, "cylinders"), ign.get("spark_only").and_then(Value::as_bool)), (6.0, Some(edis6)), "{ign:?}");
    }
}

// ------------------------------------------------------------------- the key and the phase (S4)

/// A `key` command with no release.
fn key(position: KeyPosition) -> Command {
    Command::Key { position, hold_s: None, hold: false, release: false, until: false, max_s: None }
}

/// START with one release field set by `f`.
fn start(f: impl FnOnce(&mut Command)) -> Command {
    let mut c = key(KeyPosition::Start);
    f(&mut c);
    c
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_else(|| panic!("no string '{k}' in {v:?}"))
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or_else(|| panic!("no bool '{k}' in {v:?}"))
}

/// A9L with the engine plant, hot, the key Off for 0.5 s and then On for 2 s.
fn keyed_engine(rom: &[u8]) -> Session {
    let mut s = load(rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(engine(|e| e.temperature = Some(85.0))).unwrap();
    s.execute(key(KeyPosition::Off)).unwrap();
    s.execute(secs(0.5)).unwrap();
    s.execute(key(KeyPosition::On)).unwrap();
    s.execute(secs(2.0)).unwrap();
    s
}

/// T5: with the key at Acc the module is unpowered: RAM outside Keep-Alive Memory is lost at the
/// off edge (Clflg, the closed-loop flag, among it), there are no readings, module-only routine
/// signals are not available, and time passes with no instruction run.
#[test]
fn key_acc_does_not_power_the_module() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(secs(0.5)).unwrap();
    let clflg = match PhaseProfile::from_ledger(common::gufb()).unwrap().closed {
        ClosedTest::Set(Bit::Flag(f)) => f.addr,
        ClosedTest::Set(Bit::NonZero(v)) => v.addr,
        other => panic!("GUFB's closed test is Clflg: {other:?}"),
    };
    assert!(!common::kam().contains(clflg));
    s.execute(Command::WriteRam { addr: clflg, bytes: vec![0xFF] }).unwrap();
    assert!(RoutineHost::readings(&s).is_some());
    let r = s.execute(key(KeyPosition::Acc)).unwrap();
    assert_eq!((text(&r, "position"), flag(&r, "module_on"), flag(&r, "starter"), text(&r, "phase")), ("acc", false, false, "unpowered"));
    assert_eq!(s.cpu().unwrap().bus.peek8(clflg), 0, "Clflg is lost at the off edge");
    assert!(RoutineHost::readings(&s).is_none(), "an unpowered module has no readings");
    let out = s_routine(&mut s, "expect closed-loop\n", 1.0);
    let fails: Vec<&str> = out.get("log").and_then(Value::as_list).unwrap().iter().filter(|l| text(l, "kind") == "fail").map(|l| text(l, "text")).collect();
    assert_eq!(fails[0], "closed-loop set: not available", "{fails:?}");
    let r = s.execute(secs(1.0)).unwrap();
    assert_eq!(num(&r, "instructions"), 0.0, "nothing runs while unpowered");
    assert!(num(&r, "seconds") >= 1.0);
    assert_eq!(s.cpu().unwrap().bus.peek8(clflg), 0);
}

/// T20: the key and phase commands through the session: their request form, START's release,
/// `until: running` returning the phase changes (and answering at once when the key is already
/// back), a key sequence giving the same phase output however its runs are sliced, a snapshot
/// taken while Off, the unchanged `key_cycle` response, and `run {instructions}` refused while
/// unpowered.
#[test]
fn key_and_phase_commands() {
    let Some(rom) = common::a9l_image() else { return };
    // The request form.
    let c = start(|c| if let Command::Key { hold_s, .. } = c { *hold_s = Some(1.5) });
    assert_eq!(c.to_value(), Value::Map(vec![("cmd".into(), "key".into()), ("position".into(), "start".into()), ("hold_s".into(), Value::Num(1.5))]));
    let c = start(|c| if let Command::Key { until, max_s, .. } = c { (*until, *max_s) = (true, Some(8.0)) });
    assert_eq!(c.to_value().get("until"), Some(&Value::Str("running".into())));
    assert!(c.changes_state());
    let p = Command::Phase { history: true };
    assert_eq!(p.to_value(), Value::Map(vec![("cmd".into(), "phase".into()), ("history".into(), true.into())]));
    assert!(!p.changes_state() && !Command::Phase { history: false }.changes_state());

    // START needs a release, and an engine to crank; refusals change nothing and are not logged.
    let mut s = load(&rom);
    let logged = s.log().len();
    assert_eq!(s.execute(key(KeyPosition::Start)).unwrap_err(), eec_emu::power::START_NEEDS_RELEASE);
    assert_eq!(s.execute(start(|c| if let Command::Key { hold, .. } = c { *hold = true })).unwrap_err(), "START needs an engine to crank");
    assert!(s.execute(start(|c| if let Command::Key { hold, release, .. } = c { (*hold, *release) = (true, true) })).unwrap_err().contains("one of"));
    assert!(s.execute(Command::Key { position: KeyPosition::On, hold_s: Some(1.0), hold: false, release: false, until: false, max_s: None }).unwrap_err().contains("go with start"));
    assert_eq!((s.log().len(), s.power().unwrap().key()), (logged, KeyPosition::On));

    // until: running cranks and hands back to On once the engine runs.
    let mut s = keyed_engine(&rom);
    let r = s.execute(start(|c| if let Command::Key { until, .. } = c { *until = true })).unwrap();
    assert!(flag(&r, "started"), "{r:?}");
    assert_eq!((text(&r, "position"), flag(&r, "starter")), ("on", false));
    let crank_s = num(&r, "crank_s");
    // The plant's crank gate: 0.5 s of its 1 ms steps, counted from the first step after START.
    assert!((0.499..3.0).contains(&crank_s), "crank {crank_s} s");
    let phases: Vec<&str> = r.get("transitions").and_then(Value::as_list).unwrap().iter().map(|t| text(t, "phase")).collect();
    assert!(phases.contains(&"crank"), "{phases:?}");
    assert_eq!(s.engine().unwrap().mode(), EngineMode::Run);
    let ph = s.execute(Command::Phase { history: true }).unwrap();
    assert_eq!((text(&ph, "source"), flag(&ph, "estimated"), text(&ph, "key")), ("strategy", false, "on"));
    let history: Vec<&str> = ph.get("transitions").and_then(Value::as_list).unwrap().iter().map(|t| text(t, "phase")).collect();
    assert_eq!(&history[..3], ["power-up", "prime", "key-on"], "since the power-up: {history:?}");
    // Sent again with the engine running, the key springs back in the same gate: no time runs.
    let states = s.cpu().unwrap().states;
    let r = s.execute(start(|c| if let Command::Key { until, .. } = c { *until = true })).unwrap();
    assert!(flag(&r, "started"), "{r:?}");
    assert_eq!((text(&r, "position"), flag(&r, "starter"), num(&r, "crank_s")), ("on", false, 0.0));
    assert_eq!(r.get("transitions").and_then(Value::as_list).map(<[Value]>::len), Some(0));
    assert_eq!(s.cpu().unwrap().states, states);
    // A max_s under one machine state springs the key back at once on a stopped engine.
    let mut s = keyed_engine(&rom);
    let r = s.execute(start(|c| if let Command::Key { until, max_s, .. } = c { (*until, *max_s) = (true, Some(1e-9)) })).unwrap();
    assert!(!flag(&r, "started"), "{r:?}");
    assert_eq!((text(&r, "position"), r.get("crank_s")), ("on", Some(&Value::Null)));
    assert!(text(&r, "reason").starts_with("the engine did not run within"), "{r:?}");

    // A key sequence gives the same phase output and machine whether its runs are whole or
    // sliced (each slice counts from the last one's nominal end).
    let sequence = |slices: usize| {
        let mut s = keyed_engine(&rom);
        s.execute(start(|c| if let Command::Key { hold_s, .. } = c { *hold_s = Some(1.2) })).unwrap();
        for _ in 0..slices {
            s.execute(secs(2.4 / slices as f64)).unwrap();
        }
        s.execute(key(KeyPosition::Off)).unwrap();
        for _ in 0..slices {
            s.execute(secs(0.6 / slices as f64)).unwrap();
        }
        let phase = s.execute(Command::Phase { history: true }).unwrap();
        let c = s.cpu().unwrap();
        (phase, c.states, c.stats.instructions, ram(c), s.phase_history())
    };
    let whole = sequence(1);
    assert_eq!(whole, sequence(1), "the same commands give the same phase output");
    assert_eq!(whole, sequence(4), "sliced runs end where whole runs do");

    // A snapshot taken while Off restores Off.
    let mut s = keyed_engine(&rom);
    s.execute(key(KeyPosition::Off)).unwrap();
    s.execute(Command::Snapshot { name: "off".into() }).unwrap();
    s.execute(key(KeyPosition::On)).unwrap();
    s.execute(secs(0.2)).unwrap();
    s.execute(Command::Restore { name: "off".into() }).unwrap();
    assert_eq!((s.power().unwrap().key(), s.power().unwrap().module_on()), (KeyPosition::Off, false));
    assert_eq!(text(&s.execute(Command::Phase { history: false }).unwrap(), "phase"), "unpowered");

    // run {instructions} is refused while unpowered; key_cycle is refused while Off.
    assert_eq!(s.execute(Command::Run(RunLength::Instructions(1000))).unwrap_err(), "the ECU is unpowered; run by seconds");
    assert_eq!(s.execute(Command::KeyCycle).unwrap_err(), "Ignition off");
    // With the key On the key_cycle response is unchanged: only the time.
    s.execute(key(KeyPosition::On)).unwrap();
    let r = s.execute(Command::KeyCycle).unwrap();
    let Value::Map(m) = &r else { panic!("{r:?}") };
    assert_eq!(m.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["time_s"]);
}

/// T26: the value refusals of the key command are `power::apply_key`'s own, word for word, and
/// leave the key, the power and the engine as they were.
#[test]
fn apply_key_refuses_what_the_key_command_refuses() {
    use eec_emu::power::{apply_key, KeyCommand, Release};
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    for plant in [PlantKind::None, PlantKind::Engine] {
        s.execute(Command::Plant(plant)).unwrap();
        for (cmd, release) in [
            (key(KeyPosition::Start), Release::None),
            (start(|c| if let Command::Key { hold_s, .. } = c { *hold_s = Some(-1.0) }), Release::For(-1.0)),
            (start(|c| if let Command::Key { hold_s, .. } = c { *hold_s = Some(f64::NAN) }), Release::For(f64::NAN)),
            (start(|c| if let Command::Key { hold, .. } = c { *hold = true }), Release::Held),
        ] {
            let mut power = s.power().unwrap().clone();
            let mut cpu = s.cpu().unwrap().clone();
            let mut e = s.engine().cloned();
            let model: Option<&mut dyn harness::InputModel> = e.as_mut().map(|e| e as &mut dyn harness::InputModel);
            let direct = apply_key(&mut power, model, &mut cpu, &KeyCommand { position: KeyPosition::Start, release });
            let via_session = s.execute(cmd);
            match direct {
                Err(d) => {
                    assert_eq!(via_session.unwrap_err(), d, "{plant:?} {release:?}");
                    assert_eq!(s.power().unwrap().key(), KeyPosition::On);
                    assert_eq!(power.key(), KeyPosition::On, "a refusal leaves the key alone");
                }
                // START held on the engine is a valid command: both take it.
                Ok(_) => {
                    assert!(via_session.is_ok() && plant == PlantKind::Engine && release == Release::Held);
                    s.execute(key(KeyPosition::On)).unwrap();
                }
            }
        }
    }
}

/// T32: with the ignition off the engine command may not crank or run the engine; other
/// settings still apply.
#[test]
fn engine_crank_refused_with_ignition_off() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    for position in [KeyPosition::Off, KeyPosition::Acc] {
        s.execute(key(position)).unwrap();
        for mode in [EngineMode::Crank, EngineMode::Run] {
            // The mode is the engine's own, not a control: compare it as well.
            let before = format!("{:?} {:?}", s.engine().unwrap().ctl, s.engine().unwrap().mode());
            assert_eq!(s.execute(engine(|e| { e.mode = Some(mode); e.throttle = Some(30.0); })).unwrap_err(), "Ignition off");
            assert_eq!(format!("{:?} {:?}", s.engine().unwrap().ctl, s.engine().unwrap().mode()), before, "nothing applied");
        }
        s.execute(engine(|e| { e.mode = Some(EngineMode::Off); e.throttle = Some(30.0); })).unwrap();
        assert_eq!(s.engine().unwrap().mode(), EngineMode::Off);
    }
    s.execute(key(KeyPosition::On)).unwrap();
    s.execute(engine(|e| e.mode = Some(EngineMode::Crank))).unwrap();
}

/// T36: a brown-out during a held START stops a run bounded by instructions at the off edge
/// (unpowered slots run none, so it would never end), and says so.
#[test]
fn instruction_bounded_run_stops_at_power_off() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = keyed_engine(&rom);
    // Cranking holds the battery near 10.5 V: under this threshold the module browns out.
    s.power_mut().unwrap().set_brownout_v(11.0);
    s.execute(start(|c| if let Command::Key { hold, .. } = c { *hold = true })).unwrap();
    let r = s.execute(Command::Run(RunLength::Instructions(100_000_000))).unwrap();
    assert_eq!(text(&r, "stopped"), "unpowered", "{r:?}");
    assert!(num(&r, "instructions") < 100_000_000.0);
    let p = s.power().unwrap();
    assert!(!p.module_on());
    assert!(matches!(p.events().back(), Some(PowerEvent::Off { cause: OffCause::Brownout { .. }, .. })), "{:?}", p.events().back());
    // A run that did not lose power carries no `stopped`.
    s.execute(key(KeyPosition::On)).unwrap();
    s.execute(secs(0.5)).unwrap();
    let r = s.execute(Command::Run(RunLength::Instructions(1000))).unwrap();
    assert_eq!(r.get("stopped"), None);
}

/// T41: `reset` keeps the key where it is (Off: the new machine stays unpowered) and drops a
/// START hold and the old machine's power history; `key_cycle` is refused while the key is Off
/// or Acc.
#[test]
fn reset_and_key_cycle_with_the_key_off() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(key(KeyPosition::Off)).unwrap();
    s.execute(secs(0.2)).unwrap();
    s.execute(Command::Reset).unwrap();
    assert_eq!((s.power().unwrap().key(), s.power().unwrap().module_on()), (KeyPosition::Off, false));
    assert_eq!(s.engine().unwrap().mode(), EngineMode::Off);
    let r = s.execute(secs(0.3)).unwrap();
    assert_eq!(num(&r, "instructions"), 0.0, "the rebuilt machine stays unpowered");
    assert!(s.phase_history().iter().all(|(_, p)| *p == StartPhase::Unpowered), "{:?}", s.phase_history());
    for position in [KeyPosition::Off, KeyPosition::Acc] {
        s.execute(key(position)).unwrap();
        let log = s.log().len();
        assert_eq!(s.execute(Command::KeyCycle).unwrap_err(), "Ignition off");
        assert_eq!(s.log().len(), log);
    }
    s.execute(key(KeyPosition::On)).unwrap();
    assert!(s.power().unwrap().module_on());
    assert!(num(&s.execute(secs(0.1)).unwrap(), "instructions") > 0.0);
    // START held, then reset: the hold goes and the key is back at On.
    s.execute(start(|c| if let Command::Key { hold, .. } = c { *hold = true })).unwrap();
    s.execute(secs(0.1)).unwrap();
    s.execute(Command::Reset).unwrap();
    assert_eq!((s.power().unwrap().key(), s.power().unwrap().hold()), (KeyPosition::On, None));
    s.execute(Command::KeyCycle).unwrap();
    // The power history goes with the old machine: after a key cycle late in its run, a reset
    // and a short run give the new machine's phase history, not an empty one.
    let mut s = load(&rom);
    s.execute(secs(1.0)).unwrap();
    s.execute(Command::KeyCycle).unwrap();
    s.execute(secs(0.2)).unwrap();
    s.execute(Command::Reset).unwrap();
    s.execute(secs(0.3)).unwrap();
    let history = s.phase_history();
    assert!(!history.is_empty() && history[0].0 < 0.3, "{history:?}");
}

/// `info.ledger_source` and `info.ledger_state` (ledger-format.md §5.1): the repository image by
/// its real path finds GUFB's ledger beside it, with no library and with the library (where it is
/// the library's own ledger); a bare name finds it in the library; a copy with no ledger beside
/// it and no library finds none; a shared file of another strategy beside a copy is a mismatch.
#[test]
fn session_info_names_the_ledger_source() {
    let Some(rom) = common::a9l_image() else { return };
    let real = common::corpus().join("GUFB/roms/A9L.bin");
    let gufb_file = std::path::Path::new(&common::gufb().source).canonicalize().unwrap();
    let info = |mut s: Session, path: &std::path::Path| s.execute(Command::Load { path: path.to_str().unwrap().into(), image: rom.clone(), layout: None }).unwrap();
    let field = |v: &Value, k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    let source = |v: &Value| std::path::PathBuf::from(v.get("ledger_source").and_then(Value::as_str).unwrap()).canonicalize().unwrap();
    for s in [Session::new(), common::session()] {
        let i = info(s, &real);
        assert_eq!((field(&i, "ledger_state"), field(&i, "ledger")), (Value::Str("beside".into()), Value::Str(common::gufb_key().to_string())));
        assert_eq!(source(&i), gufb_file);
        assert_eq!(field(&i, "a9l_features"), Value::Bool(true));
    }
    let i = info(common::session(), std::path::Path::new("A9L.bin"));
    assert_eq!(field(&i, "ledger_state"), Value::Str("library".into()));
    assert_eq!(source(&i), gufb_file);
    let dir = std::env::temp_dir().join(format!("eec-session-ledger-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("A9L.bin"), &rom).unwrap();
    let i = info(Session::new(), &dir.join("A9L.bin"));
    assert_eq!((field(&i, "ledger_state"), field(&i, "ledger_source"), field(&i, "ledger")), (Value::Str("none".into()), Value::Null, Value::Null));
    std::fs::copy(common::corpus().join("d444a58c/ledger.toml"), dir.join("ledger.toml")).unwrap();
    let mut s = common::session();
    s.set_base(&dir);
    let i = s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
    assert_eq!(field(&i, "ledger_state"), Value::Str("mismatch".into()));
    assert_eq!(source(&i), dir.join("ledger.toml").canonicalize().unwrap());
    assert_eq!(field(&i, "ledger"), Value::Str(common::gufb_key().to_string()), "the library's ledger of the key is used");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bytes a power loss keeps survive a new session: `kam_read` after a warm run gives the
/// 256 bytes of A9L's 0x0700-0x07FF (an 8061 keeps its Keep-Alive Memory only), and a fresh load
/// with `kam_restore` of them powers up holding exactly those bytes, with the RAM outside them as
/// a power loss leaves it. A count that does not match is refused before anything changes.
#[test]
fn kept_memory_restores_into_a_new_session() {
    let Some(rom) = common::a9l_image() else { return };
    let mut s = load(&rom);
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 20\n".into()), max_seconds: Some(60.0) }).unwrap();
    let read = s.execute(Command::KamRead).unwrap();
    assert_eq!(read.get("count").and_then(Value::as_f64), Some(256.0));
    assert_eq!(read.get("ranges"), Some(&Value::List(vec![Value::from("0x0700..0x07FF")])));
    let hex = read.get("bytes").and_then(Value::as_str).unwrap().to_string();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    assert!(bytes.iter().any(|&b| b != 0), "a warm run writes its Keep-Alive Memory");
    let mut fresh = load(&rom);
    assert!(fresh.execute(Command::KamRestore { bytes: bytes[1..].to_vec() }).is_err(), "255 bytes for 256 addresses");
    fresh.execute(Command::KamRestore { bytes: bytes.clone() }).unwrap();
    assert_eq!(fresh.execute(Command::KamRead).unwrap().get("bytes"), read.get("bytes"));
    let cpu = fresh.cpu().unwrap();
    assert_eq!(&ram(cpu)[0x0700..0x0800], &bytes[..]);
    assert!(ram(cpu)[0x0100..0x0700].iter().all(|&b| b == 0), "outside the kept range the RAM is a power loss's");
}
