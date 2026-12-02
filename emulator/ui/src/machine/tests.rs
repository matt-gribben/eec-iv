use super::*;
use eec_emu::periph::PortChange;
use eec_emu::routine::routine_poll_states;
use eec_emu::runtime::CHECK_EVERY;

/// Half period of the PIP wave for `rpm` at the generic count, at the default rate.
fn pip_half_period(rpm: f32) -> u64 {
    session::pip_half_period(rpm as f64, DEFAULT_STATES_PER_SECOND)
}

/// A synthetic 56K image (no Ford code): `bytes` at 0x2000, then FF (nop) to the end.
pub(crate) fn rom(bytes: &[u8]) -> Rom {
    let mut image = vec![0xFF; 0xE000];
    image[..bytes.len()].copy_from_slice(bytes);
    Rom::from_bytes(None, image)
}

/// 2000: nop; 2001: nop; 2002: sjmp 2002 (never kicks the watchdog).
pub(crate) fn spin_rom() -> Rom {
    rom(&[0xFF, 0xFF, 0x27, 0xFE])
}

fn machine(r: Rom) -> Machine {
    let mut m = Machine::default();
    m.load(r).expect("synthetic ROM loads");
    m
}

/// A ROM that can't be opened is named by its file name with the cause in plain words; the
/// path is left for the banner's tooltip. A load of no CPU leaves Reset with nothing to do.
#[test]
fn open_errors_name_the_file_not_the_path() {
    let e = Rom::from_path(PathBuf::from("/nonexistent-eec-ui/dir/rom.bin")).err().unwrap();
    assert_eq!(e, "Can't open rom.bin: file not found");
    let dir = std::env::temp_dir();
    let e = Rom::from_path(dir.clone()).err().unwrap();
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(e, format!("Can't open {name}: it is a folder"));
    assert!(Machine::default().reset().is_err());
}

#[test]
fn test_rom_encodings_are_what_the_tests_assume() {
    let m = machine(rom(&[0xFF, 0x27, 0xFE, 0xC1]));
    let cpu = m.cpu().unwrap();
    assert_eq!(cpu.decode_at(0x2000).len, 1);
    assert_eq!(cpu.decode_at(0x2001).to_string().split_whitespace().next(), Some("sjmp"));
    assert_eq!(cpu.decode_at(0x2001).len, 2);
    assert!(matches!(cpu.decode_at(0x2003).kind, eec_emu::decode::Kind::Illegal(0xC1)));
}

/// An LSO bit high only between two draws (a fast STO code pulse, or a slow one at 10x)
/// still lights its lamp for the draw after it, and not for the one after that; the core's
/// LSO log is drained after every run even with no STO bit (it would fill otherwise).
#[test]
fn lamps_light_for_a_pulse_inside_one_frame() {
    let mut m = machine(spin_rom());
    assert!(m.sto_line().is_none(), "the synthetic ROM has no self-test profile");
    m.begin_run();
    m.run(10_000, u64::MAX, || false);
    let since = m.lamp_clock();
    {
        let p = &mut m.cpu_mut().unwrap().bus.periph;
        let s = p.states;
        // MIL (bit 5) on for 1 ms and off again, inside the next run.
        p.lso_log.push(PortChange { state: s + 10, value: 0x20 });
        p.lso_log.push(PortChange { state: s + 5_010, value: 0x00 });
    }
    m.run(100_000, u64::MAX, || false);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.lso & 0x20, 0, "the latch is off again");
    assert!(p.lso_log.is_empty(), "the log is drained with no STO bit");
    assert_eq!(m.lso_lit(since) & 0x20, 0x20, "lit for the frame the pulse was in");
    assert_eq!(m.lso_lit(m.lamp_clock()) & 0x20, 0, "and out in the next");
    // A load (states start again) forgets it.
    m.load(spin_rom()).unwrap();
    assert_eq!(m.lso_lit(0), 0);
}

/// Two frames between draws: a pulse in the first still shows on the next draw. A redraw
/// with no machine time between lights the same; the draw after next moves on.
#[test]
fn lamps_count_from_the_last_draw_not_the_last_frame() {
    let mut m = machine(spin_rom());
    m.begin_run();
    m.run(10_000, u64::MAX, || false);
    let mut anchor = LampAnchor::at(m.lamp_clock());
    assert_eq!(m.lso_lit(anchor.draw(m.lamp_clock(), true)), 0, "nothing high yet");
    // Frame 1: MIL (bit 5) on for 1 ms and off again. Frame 2: nothing. No draw between.
    {
        let p = &mut m.cpu_mut().unwrap().bus.periph;
        let s = p.states;
        p.lso_log.push(PortChange { state: s + 10, value: 0x20 });
        p.lso_log.push(PortChange { state: s + 5_010, value: 0x00 });
    }
    m.run(100_000, u64::MAX, || false);
    m.run(100_000, u64::MAX, || false);
    let since = anchor.draw(m.lamp_clock(), true);
    assert_eq!(m.lso_lit(since) & 0x20, 0x20, "the pulse two frames back shows on the next draw");
    assert_eq!(anchor.draw(m.lamp_clock(), true), since, "a redraw counts from the same state");
    // Stopped there: the first draw still shows it, the redraws after it the latch.
    let mut stopped = anchor;
    assert_eq!(m.lso_lit(stopped.draw(m.lamp_clock(), false)) & 0x20, 0x20, "the draw at the stop");
    assert_eq!(m.lso_lit(stopped.draw(m.lamp_clock(), false)) & 0x20, 0, "a redraw while stopped shows the latch");
    m.run(100_000, u64::MAX, || false);
    assert_eq!(m.lso_lit(anchor.draw(m.lamp_clock(), true)) & 0x20, 0, "the draw after next moves on");
    // A window opened now shows the latch only, not what was high before it opened.
    let fresh = LampAnchor::at(m.lamp_clock()).draw(m.lamp_clock(), true);
    assert_eq!(m.lso_lit(fresh), 0);
    assert_eq!(m.lso_lit(0) & 0x20, 0x20, "counting from 0 would light it");
}

#[test]
fn breakpoint_stops_before_executing() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2001);
    m.begin_run();
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::at(0x2001))));
    assert_eq!(out.instructions, 1);
    assert_eq!(m.cpu().unwrap().pc, 0x2001);
}

#[test]
fn resuming_from_a_breakpoint_executes_it_once() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2002);
    m.begin_run();
    assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(Loc::at(0x2002))));
    // Run again: leaves the breakpoint, loops, and stops on it the next time round.
    m.begin_run();
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::at(0x2002))));
    assert_eq!(out.instructions, 1);
    // Without begin_run the check fires at once (a frame boundary is not a resume).
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.instructions, 0);
}

#[test]
fn breakpoint_at_the_reset_vector_fires_after_load_and_reset() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2000);
    m.begin_run();
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::at(0x2000))));
    assert_eq!(out.instructions, 0);
    // Run again from the reported stop: it gets past the breakpoint.
    m.begin_run();
    let out = m.run(u64::MAX, 3, || false);
    assert_eq!(out.stop, None);
    assert_eq!(out.instructions, 3);

    // Reset while running (no begin_run) and reset while paused (then begin_run).
    m.reset().unwrap();
    assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(Loc::at(0x2000))));
    m.step();
    m.reset().unwrap();
    m.begin_run();
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::at(0x2000))));
    assert_eq!(out.instructions, 0);
}

#[test]
fn run_after_a_step_resumes_where_the_step_left_off() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2001);
    assert_eq!(m.step().stop, None);
    assert_eq!(m.cpu().unwrap().pc, 0x2001);
    m.begin_run();
    let out = m.run(u64::MAX, 3, || false);
    assert_eq!(out.stop, None);
    assert_eq!(out.instructions, 3);
}

#[test]
fn breakpoint_after_an_illegal_stop_is_not_skipped() {
    let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
    m.breakpoints_mut().toggle(0x2002);
    m.begin_run();
    assert_eq!(m.run(u64::MAX, 10, || false).stop, Some(StopReason::Illegal { addr: Loc::at(0x2001), op: 0xC1 }));
    m.begin_run();
    let out = m.run(u64::MAX, 10, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::at(0x2002))));
    assert_eq!(out.instructions, 0);
}

#[test]
fn breakpoints_can_be_switched_off() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2002);
    m.break_on_mut().breakpoints = false;
    m.break_on_mut().watchdog = false;
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out.stop, None);
    assert_eq!(out.instructions, 100);
}

#[test]
fn step_runs_exactly_one_instruction_even_on_a_breakpoint() {
    let mut m = machine(spin_rom());
    m.breakpoints_mut().toggle(0x2000);
    let out = m.step();
    assert_eq!(out.instructions, 1);
    assert_eq!(out.stop, None);
    assert_eq!(m.cpu().unwrap().pc, 0x2001);
}

#[test]
fn breakpoint_toggle_and_count() {
    let mut b = Breakpoints::default();
    assert!(b.toggle(0xFFFF));
    assert!(b.toggle(0x0000));
    assert!(b.contains(0xFFFF) && b.contains(0) && !b.contains(1));
    assert_eq!(b.len(), 2);
    assert!(!b.toggle(0xFFFF));
    assert_eq!(b.len(), 1);
    b.clear();
    assert!(b.is_empty() && !b.contains(0));
}

#[test]
fn illegal_opcode_stops_when_enabled() {
    let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
    m.begin_run();
    let out = m.run(u64::MAX, 10, || false);
    assert_eq!(out.stop, Some(StopReason::Illegal { addr: Loc::at(0x2001), op: 0xC1 }));
    assert_eq!(out.instructions, 2);

    let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
    m.break_on_mut().illegal = false;
    let out = m.run(u64::MAX, 10, || false);
    assert_eq!(out.stop, None);
    assert_eq!(out.instructions, 10);
    assert_eq!(m.cpu().unwrap().stats.illegal, 1);
}

#[test]
fn watchdog_reset_stops_when_enabled() {
    let mut m = machine(spin_rom());
    let out = m.run(u64::MAX, 100_000, || false);
    match out.stop {
        Some(StopReason::WatchdogReset { at }) => assert_eq!(at, Loc::at(0x2002)),
        other => panic!("expected a watchdog stop, got {other:?}"),
    }
    assert!(out.states > eec_emu::periph::WATCHDOG_STATES);
    assert_eq!(m.cpu().unwrap().pc, 0x2000);

    let mut m = machine(spin_rom());
    m.break_on_mut().watchdog = false;
    let out = m.run(u64::MAX, 20_000, || false);
    assert_eq!(out.stop, None);
    assert!(m.cpu().unwrap().stats.watchdog_resets >= 1);
}

#[test]
fn state_budget_and_time_check_end_a_slice() {
    let mut m = machine(spin_rom());
    m.break_on_mut().watchdog = false;
    let out = m.run(1000, u64::MAX, || false);
    assert!(out.states >= 1000 && out.states < 1000 + 64, "states {}", out.states);

    let mut polls = 0;
    let out = m.run(u64::MAX, u64::MAX, || {
        polls += 1;
        polls == 3
    });
    assert_eq!(out.instructions, 3 * CHECK_EVERY as u64);
}

#[test]
fn trace_records_only_when_on_and_is_bounded() {
    let mut m = machine(spin_rom());
    m.break_on_mut().watchdog = false;
    m.run(u64::MAX, 50, || false);
    assert!(m.trace.is_empty());
    m.trace_on = true;
    m.run(u64::MAX, (TRACE_LEN + 10) as u64, || false);
    assert_eq!(m.trace.len(), TRACE_LEN);
    let last = m.trace.back().unwrap();
    assert_eq!(last.instr.addr, 0x2002);
}

#[test]
fn reset_reapplies_harness_inputs_and_bumps_generation() {
    let mut m = machine(spin_rom());
    m.set_ad(6, 777);
    m.set_ad(99, 1); // out of range: ignored
    let g = m.generation();
    m.break_on_mut().watchdog = false;
    m.run(u64::MAX, 100, || false);
    m.reset().unwrap();
    let cpu = m.cpu().unwrap();
    assert_eq!(cpu.bus.periph.ad_inputs[6], 777);
    assert_eq!(cpu.states, 0);
    assert_eq!(m.generation(), g + 1);
}

#[test]
fn bad_image_leaves_the_machine_alone() {
    let mut m = machine(spin_rom());
    let err = m.load(Rom::from_bytes(None, vec![0; 0x20000]));
    assert!(err.is_err());
    assert!(m.has_rom());
}

/// The openEEC A9L image from the research corpus (tests skip only if the corpus is absent).
/// V2-0: the UI converts at the machine's rate. At 6,000,000 states per second the PIP
/// generator set to 1500 rpm reads 1500 rpm on its pin (the generator's half period and the
/// pin's measured rate both use the rate), the run clock counts that machine's seconds, and a
/// reset keeps the rate.
#[test]
fn the_ui_converts_at_the_machines_rate() {
    let Some(mut m) = a9l() else { return };
    m.cpu_mut().unwrap().bus.periph.states_per_second = 6_000_000;
    assert_eq!(m.states_per_second(), 6_000_000);
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 1500.0;
    });
    assert!(m.pip_generated(), "the PIP generator drives HSI0");
    m.run(6_000_000, u64::MAX, || false);
    let crate::controls::Kind::Pulse(act) = crate::controls::hsi_pin(&m, 0, false).kind else { panic!("HSI0 is a pulse pin") };
    let (hz, _) = act.rate.expect("the PIP generator's rate");
    let rpm = hz * 60.0 / m.pips_per_rev();
    assert!((rpm - 1500.0).abs() < 1.0, "the generator at 1500 rpm reads {rpm} rpm");
    assert_eq!(crate::run_loop::emulated_time(6_000_000, m.states_per_second() as f64), "1.000 s");
    m.reset().unwrap();
    assert_eq!(m.states_per_second(), 6_000_000, "a reset keeps the crystal");
}

fn a9l() -> Option<Machine> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
    // Skip only without the research tree; with it, a missing image fails the test.
    if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
        return None;
    }
    let rom = Rom::from_path(path).expect("the A9L ROM is in the repository");
    let mut m = crate::test_library::machine();
    m.load(rom).expect("A9L loads");
    Some(m)
}

/// With no ROM every toolbar command (and so its shortcut) is off; with a ROM all are on but
/// Key cycle, which needs the strategy's KAM range.
#[test]
fn commands_need_a_rom_and_key_cycle_a_kam_range() {
    let none = Machine::default();
    for c in Command::ALL {
        assert!(!none.enabled(c), "{c:?} with no ROM");
    }
    let m = machine(spin_rom());
    for c in Command::ALL {
        assert_eq!(m.enabled(c), c != Command::KeyCycle, "{c:?} on a synthetic ROM");
    }
    let Some(a9l) = a9l() else { return };
    for c in Command::ALL {
        assert!(a9l.enabled(c), "{c:?} on A9L");
    }
}

/// The A9L labels (and bench) follow the code, not the file name: the A9L bytes under another
/// name get them, a GUF1 image whose file name says nothing gets generic labels, and so does
/// a ROM named A9L that is not A9L.
#[test]
fn labels_follow_the_strategy_not_the_file_name() {
    let corpus = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
    let a9l = std::fs::read(corpus.join("GUFB/roms/A9L.bin")).expect("the public corpus is in the repository");
    let mut m = crate::test_library::machine();
    m.load(Rom::from_bytes(Some(PathBuf::from("renamed.bin")), a9l)).unwrap();
    assert_eq!(&*m.labels.name, "A9L");
    assert!(m.definition.is_some());
    // Angle units as the UI writes them (§3.1): "°BTDC", never "° BTDC".
    let d = m.definition.as_ref().unwrap();
    let units: Vec<&str> = d.tables.iter().flat_map(|t| [t.unit.as_str(), &t.rows.unit, &t.cols.unit]).chain(d.functions.iter().flat_map(|f| [f.x_unit.as_str(), &f.y_unit])).collect();
    assert!(units.contains(&"°BTDC") && !units.iter().any(|u| u.contains("° ")), "{units:?}");
    let a9p = std::fs::read(corpus.join("d444a58c/roms/A9P.BIN")).unwrap();
    m.load(Rom::from_bytes(Some(PathBuf::from("A9L-copy.bin")), a9p)).unwrap();
    // A9P's own stub ledger (no labels capability): its short name, generic pin names.
    assert_eq!(&*m.labels.name, "A9P");
    assert_eq!(m.labels.hsi, crate::labels::generic().hsi);
    assert!(m.definition.is_none());
    m.load(Rom::from_bytes(Some(PathBuf::from("A9L.bin")), spin_rom().image)).unwrap();
    assert_eq!(&*m.labels.name, "generic");
}

/// The blend line names both tables by address with their shares and the weight, and the
/// shares add up to 100 %.
#[test]
fn blend_line_reads_as_addresses_and_shares() {
    let Some(m) = a9l() else { return };
    let l = m.ledger.clone().unwrap();
    let base = l.table("spark_base").unwrap().def.addr;
    let line = m.blend_line(base).unwrap();
    let w: Vec<&str> = line.split_whitespace().collect();
    assert_eq!((w[0], w[1], w[4]), ("Blend", "9574", "95C4"), "{line}");
    let (a, b): (f64, f64) = (w[2].parse().unwrap(), w[5].parse().unwrap());
    assert_eq!(a + b, 100.0, "{line}");
    assert_eq!(w[7], "Lugtmr", "{line}");
    assert!(w[8].ends_with("/32"), "{line}");
}

/// Run is refused for a routine that drives the engine until Engine is the vehicle (no plant
/// switch behind the user's back); a self-test routine without engine steps runs on any
/// vehicle; and a strategy without the engine profile names that first.
#[test]
fn routine_run_needs_the_engine_vehicle() {
    let Some(mut m) = a9l() else { return };
    let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
    let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
    for p in [Plant::None, Plant::Bench] {
        m.set_inputs(|i| i.plant = p);
        assert_eq!(m.routine_run_gate(&drive), Err(REQUIRES_ENGINE), "{p:?}");
        assert_eq!(m.routine_run_gate(&koeo), Ok(()), "{p:?}");
    }
    m.set_inputs(|i| i.plant = Plant::Engine);
    assert_eq!(m.routine_run_gate(&drive), Ok(()));
    assert_eq!(m.routine_run_gate(&koeo), Ok(()));
    m.load(spin_rom()).unwrap();
    assert_eq!(m.routine_run_gate(&drive), Err("Unknown strategy"));
}

/// Runs `secs` of emulated time in `slice`-state runs, as the UI's ticks do.
fn run_sliced(m: &mut Machine, secs: f64, slice: u64) {
    let end = m.cpu().unwrap().states + (secs * 5e6) as u64;
    loop {
        let now = m.cpu().unwrap().states;
        if now >= end {
            break;
        }
        let out = m.run(slice.min(end - now), u64::MAX, || false);
        assert_eq!(out.stop, None, "no breakpoints, illegal opcodes or watchdog resets");
    }
}

fn codes(blocks: &[StoBlock], class: eec_emu::sto::PulseClass) -> Vec<Vec<u16>> {
    blocks.iter().filter(|b| b.class == class).map(|b| b.codes.clone()).collect()
}

/// The self-test as a user drives it: run with STI open (writes KAM), key cycle, ground STI
/// through the same `Inputs` the switches set, run on. Same codes as the core's harness test
/// (tests/a9l_koeo.rs), here through `Machine::run` in 10x-speed tick slices.
#[test]
fn a9l_koeo_self_test_from_the_ui_inputs() {
    use eec_emu::sto::PulseClass;
    let Some(mut m) = a9l() else { return };
    assert!(m.bench_active(), "A9L bench is on by default");
    assert_eq!(m.owned_ad(), 1 << 3, "the bench drives OCC");
    let slice = 800_000; // one 16 ms tick at 10x
    run_sliced(&mut m, 3.0, slice);
    m.key_cycle().unwrap();
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 57.0, slice);
    let blocks = m.sto_blocks().to_vec();
    for b in &blocks {
        eprintln!("{:?} {:8.3}-{:8.3}s pulses {:3} codes {:?}", b.class, b.start, b.end, b.pulses, b.codes);
    }
    assert_eq!(m.sto_log_full_at(), None);
    assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]]);
    assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
}

/// ANY1 (EDIS E4 S3) by its real path, STI grounded and nothing else driven, 70 s at 10x
/// ticks: STO is HSO 9, read from the HSO log without draining it (the HSO log tab reads it),
/// and the fast block, sent second, third, first, decodes as the seven codes, the separator
/// and 512 (FACT, run koeo_default_hso9). Then with the log's limit at 20,000, 30 s: the log
/// is trimmed instead of filling, and the codes still decode.
#[test]
fn any1_codes_from_hso9_in_the_ui() {
    use eec_emu::sto::PulseClass;
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/58665f2f/roms/ANY1.bin"));
    if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
        return;
    }
    let fast = |m: &mut Machine| {
        let blocks = m.sto_blocks().to_vec();
        blocks.iter().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).map(|b| b.split_at_separator()).unwrap_or_else(|| panic!("no fast block: {blocks:?}"))
    };
    let seven = (vec![159, 121, 522, 539, 226, 565, 556], vec![512]);
    let slice = 800_000; // one 16 ms tick at 10x
    let mut m = crate::test_library::machine();
    // Manual before the load: ANY1 has a bench (S4) and would open on it, with its presets.
    m.set_inputs(|i| i.plant = Plant::None);
    m.load(Rom::from_path(path.clone()).expect("ANY1 is in the repository")).expect("ANY1 loads");
    assert_eq!(m.found.state, LedgerState::Beside);
    assert_eq!((m.sto_line(), m.mil_lamp()), (Some(Pin::Hso(9)), MilLamp::NoLamp));
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 70.0, slice);
    assert_eq!(fast(&mut m), seven);
    assert_eq!(m.sto_log_full_at(), None);
    let v = m.periph_view().unwrap();
    // The session drains the core's log into its bounded output history at every run's
    // end: never full, the newest kept, and the State's count is every command.
    assert!(v.hso_fired > 20_000 && !v.hso_log_full, "{}", v.hso_fired);
    assert_eq!(m.hso_len(), MAX_OUTPUT_HISTORY, "the history keeps the newest");
    // A small core log: drained every run, so it never fills, and the decode goes on.
    m.load(Rom::from_path(path).unwrap()).unwrap();
    m.cpu_mut().unwrap().bus.periph.hso_log_limit = 20_000;
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 30.0, slice);
    let v = m.periph_view().unwrap();
    assert!(!v.hso_log_full && v.hso_fired > 20_000, "the State's count is every command: {}", v.hso_fired);
    assert_eq!(m.sto_log_full_at(), None);
    assert_eq!(fast(&mut m), seven);
}

/// A long session before grounding STI: the core's LSO log alone would fill after about
/// 80 s and lose the codes; the UI keeps only STO edges, so they still decode.
#[test]
fn a9l_koeo_after_a_long_key_on() {
    use eec_emu::sto::PulseClass;
    let Some(mut m) = a9l() else { return };
    let slice = 800_000;
    run_sliced(&mut m, 3.0, slice);
    m.key_cycle().unwrap();
    run_sliced(&mut m, 120.0, slice);
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 57.0, slice);
    assert_eq!(m.sto_log_full_at(), None);
    assert!(m.cpu().unwrap().bus.periph.lso_log.is_empty(), "core log drained after each run");
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]]);
    assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
}

/// controller.md test 19: an engine command applies through the shared apply point and logs
/// one entry with its time and origin; a refused one changes and logs nothing; one that
/// names no control is not logged; and without the engine it is refused.
#[test]
fn engine_commands_apply_and_log() {
    use eec_emu::session::{EngineSettings, Value};
    let Some(mut m) = a9l() else { return };
    let throttle = |p: f64| EngineSettings { throttle: Some(p), ..EngineSettings::default() };
    assert!(m.engine_command(throttle(10.0), Origin::Ui).unwrap_err().contains("not the engine"));
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.engine_command(EngineSettings::default(), Origin::Ui).unwrap();
    assert!(m.log.is_empty(), "nothing to change, nothing logged");
    m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
    m.engine_command(throttle(25.0), Origin::Ui).unwrap();
    assert_eq!(m.engine().unwrap().ctl.throttle, 0.25);
    assert_eq!(m.log.len(), 1);
    let c = &m.log[0];
    // A run stops on an instruction boundary, a few states past the quarter second.
    assert!(c.origin == Origin::Ui && (c.t_s - 0.25).abs() < 1e-4, "{c:?}");
    assert_eq!(c.cmd.get("cmd"), Some(&Value::Str("engine".into())));
    assert_eq!(c.cmd.get("throttle"), Some(&Value::Num(25.0)));
    // Refused: out of range, the engine and the log unchanged.
    let e = m.engine_command(EngineSettings { throttle: Some(30.0), gear: Some(7), ..EngineSettings::default() }, Origin::Ui).unwrap_err();
    assert!(e.contains("gear must be"), "{e}");
    assert_eq!((m.engine().unwrap().ctl.throttle, m.log.len()), (0.25, 1));
    // A reset keeps the log's clock running; loading a ROM starts a new log.
    m.reset().unwrap();
    m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
    m.engine_command(throttle(5.0), Origin::Ui).unwrap();
    assert!((m.log[1].t_s - 0.5).abs() < 1e-4, "{:?}", m.log);
    m.load(spin_rom()).unwrap();
    assert!(m.log.is_empty() && !m.log_truncated);
}

/// The Faults tab's commands go through the session's validator and are logged; a refused one
/// changes and logs nothing; the ECU reads the fault at its next conversion (faults plan F2).
#[test]
fn fault_commands_apply_and_log() {
    use eec_emu::faults::{Clear, parse_spec};
    use eec_emu::session::{Command as C, Value};
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
    m.fault_command(C::FaultAdd { spec: parse_spec("ect open").unwrap() }, Origin::Ui).unwrap();
    assert_eq!(m.faults().0.len(), 1);
    assert_eq!(m.log.last().unwrap().cmd.get("cmd"), Some(&Value::Str("fault_add".into())));
    m.run(DEFAULT_STATES_PER_SECOND / 100, u64::MAX, || false);
    assert_eq!(m.cpu().unwrap().bus.periph.ad_sample(8), 1023, "the overlay holds against the engine's ECT");
    let n = m.log.len();
    let e = m.fault_command(C::FaultAdd { spec: parse_spec("tp open").unwrap() }, Origin::Ui).unwrap_err();
    assert!(e.contains("tp counts"), "{e}");
    assert_eq!((m.faults().0.len(), m.log.len()), (1, n), "refused: nothing changed or logged");
    m.fault_command(C::FaultClear { which: Clear::All }, Origin::Ui).unwrap();
    assert!(m.faults().0.is_empty());
    assert!(m.fault_command(C::Faults, Origin::Ui).is_err(), "only adds and clears");
    assert!(m.fault_target_map().unwrap().targets.iter().any(|t| t.name == "ect" && t.wiring.is_some()));
}

/// controller.md test 19: 50 pad throttle commands within 100 ms keep one entry, the last;
/// a different control, a UI command or a gap past the window starts a new one; the log is
/// capped.
#[test]
fn pad_commands_coalesce_and_the_log_is_capped() {
    use eec_emu::session::{EngineSettings, Value};
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.plant = Plant::Engine);
    let throttle = |p: f64| EngineSettings { throttle: Some(p), ..EngineSettings::default() };
    // One pad command per 2 ms of emulated time: 50 of them span 98 ms.
    let step = DEFAULT_STATES_PER_SECOND / 500;
    for i in 0..50 {
        m.engine_command(throttle(i as f64), Origin::Pad).unwrap();
        m.run(step, u64::MAX, || false);
    }
    assert_eq!(m.log.len(), 1, "{:?}", m.log);
    assert_eq!(m.log[0].cmd.get("throttle"), Some(&Value::Num(49.0)), "the last value is kept");
    assert_eq!(m.engine().unwrap().ctl.throttle, 0.49);
    // Past the window from the first: a new entry.
    m.run(step * 10, u64::MAX, || false);
    m.engine_command(throttle(60.0), Origin::Pad).unwrap();
    assert_eq!(m.log.len(), 2);
    // Another control, or the same one from the window, is its own entry.
    m.engine_command(EngineSettings { brake: Some(10.0), ..EngineSettings::default() }, Origin::Pad).unwrap();
    m.engine_command(throttle(61.0), Origin::Ui).unwrap();
    m.engine_command(throttle(62.0), Origin::Pad).unwrap();
    assert_eq!(m.log.len(), 5, "{:?}", m.log);
    // The cap: further commands still apply but are not recorded.
    let filler = m.log[0].clone();
    m.log.resize(MAX_LOG, filler);
    m.engine_command(throttle(70.0), Origin::Ui).unwrap();
    assert_eq!((m.log.len(), m.log_truncated), (MAX_LOG, true));
    assert_eq!(m.engine().unwrap().ctl.throttle, 0.7);
}

/// The engine through the UI path: start it, run in tick slices, and check the module sees
/// it; then switch clicks and the PIP slider must not disturb the pins the engine drives.
#[test]
fn engine_plant_runs_and_owns_its_pins() {
    use eec_emu::engine::{DashboardReadings, EngineMode};
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.plant = Plant::Engine);
    assert_eq!(m.plant(), Plant::Engine);
    let profile = crate::test_library::gufb().profile.engine.as_ref().unwrap();
    assert_eq!(m.owned_hsi(), profile.driven_hsi);
    let e = m.engine_mut().unwrap();
    e.set_temperature(85.0);
    e.ctl.hold_rpm = true;
    e.set_mode(EngineMode::Crank);
    run_sliced(&mut m, 4.0, 800_000);
    assert_eq!(m.engine().unwrap().mode(), EngineMode::Run);
    // Clicks on PIP / IDM switches and the PIP slider change nothing the engine drives.
    m.set_inputs(|i| {
        i.pins[0] = false;
        i.pins[7] = false;
        i.pip_rpm = 3000.0;
    });
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(0), 0);
    run_sliced(&mut m, 3.0, 800_000);
    let r = DashboardReadings::read_with(crate::test_library::gufb().profile.dashboard.as_ref().unwrap(), None, m.cpu().unwrap());
    assert!((r.rpm - 700.0).abs() < 5.0 && r.synced, "{r:?}");
    // A key cycle stops the engine with the power; temperatures are kept.
    m.key_cycle().unwrap();
    let e = m.engine().unwrap();
    assert_eq!((e.mode(), e.state.rpm), (EngineMode::Off, 0.0));
    assert!(e.state.ect_c > 80.0);
    // Back to the bench: the engine's PIP stops.
    m.set_inputs(|i| i.plant = Plant::Bench);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_scheduled(), 0);
    assert_eq!(p.hsi_square_wave(profile.vss_hsi.expect("A9L's VSS")), 0);
    assert!(m.engine().is_none());
}

/// One run of at most `slice` states towards the routine's next grid point, then its poll
/// if the point is reached, as the Routines tab does ([`RoutineClock`]).
fn routine_step(m: &mut Machine, run: &mut eec_emu::routine::RoutineRun, clock: &mut RoutineClock, slice: u64) {
    let now = m.cpu().unwrap().bus.periph.states;
    let out = m.run(clock.slice(now, slice), u64::MAX, || false);
    assert_eq!(out.stop, None);
    m.poll_routine(run, clock);
}

/// Runs a built-in routine with the machine as its host, polled on its 20 ms grid as the
/// Routines tab does.
fn run_routine(m: &mut Machine, file: &str) -> eec_emu::routine::RoutineRun {
    use eec_emu::routine::{self, BUILTIN, RoutineRun};
    let text = BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let mut run = RoutineRun::new(routine::parse(text).unwrap());
    let mut clock = RoutineClock::default();
    m.poll_routine(&mut run, &mut clock);
    for _ in 0..(600 * 50) {
        if !run.is_running() {
            break;
        }
        routine_step(m, &mut run, &mut clock, routine_poll_states(DEFAULT_STATES_PER_SECOND));
    }
    for l in &run.log {
        eprintln!("{file} {:7.2}s L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    run
}

/// Runs routine `text` with the machine as its host, as [`run_routine`] does a built-in one.
fn run_text(m: &mut Machine, text: &str) -> eec_emu::routine::RoutineRun {
    use eec_emu::routine::{self, RoutineRun};
    let mut run = RoutineRun::new(routine::parse(text).unwrap());
    let mut clock = RoutineClock::default();
    m.poll_routine(&mut run, &mut clock);
    for _ in 0..(600 * 50) {
        if !run.is_running() {
            break;
        }
        routine_step(m, &mut run, &mut clock, routine_poll_states(DEFAULT_STATES_PER_SECOND));
    }
    run
}

/// Routines through the UI's machine: KOEO on the bench (STI through the switch's input, a
/// key cycle, codes from the harvested STO edges), then the stall routine on the engine,
/// which the Routines tab switches to.
#[test]
fn a9l_routines_run_with_the_machine_as_host() {
    use eec_emu::routine::RunStatus;
    let Some(mut m) = a9l() else { return };
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0));
    assert!(!m.inputs().sti_grounded, "the routine opened STI again");
    // Without the engine a driving routine stops at once and says why.
    let run = run_routine(&mut m, "stall.routine");
    assert!(matches!(run.status, RunStatus::Aborted(_)), "{:?}", run.status);
    m.set_inputs(|i| i.plant = Plant::Engine);
    let run = run_routine(&mut m, "stall.routine");
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
}

/// KOEO with the engine plant at its defaults (stopped, 20 °C): it must pass as on the bench.
#[test]
fn a9l_koeo_with_the_engine_plant_stopped() {
    use eec_emu::sto::PulseClass;
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.plant = Plant::Engine);
    run_sliced(&mut m, 3.0, 800_000);
    m.key_cycle().unwrap();
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 57.0, 800_000);
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast), vec![vec![11, 10, 11]], "{blocks:?}");
    assert_eq!(codes(&blocks, PulseClass::Slow), vec![vec![11, 11, 10, 11, 11]]);
}

#[test]
fn a9l_koeo_without_the_bench_reports_output_faults() {
    // Bench off: OCC and the fuel-pump monitor no longer follow the outputs.
    let Some(mut m) = a9l() else { return };
    run_sliced(&mut m, 3.0, 800_000);
    m.key_cycle().unwrap();
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.sti_grounded = true;
    });
    assert_eq!(m.owned_ad(), 0);
    run_sliced(&mut m, 20.0, 800_000);
    let blocks = m.sto_blocks().to_vec();
    let fast = codes(&blocks, eec_emu::sto::PulseClass::Fast);
    assert_eq!(fast.len(), 1);
    assert_ne!(fast[0], vec![11, 10, 11], "missing bench loads must show up as codes");
}

#[test]
fn reapplying_inputs_leaves_generators_and_their_pins_alone() {
    let Some(mut m) = a9l() else { return };
    let bench = crate::test_library::gufb().profile.bench.as_ref().unwrap();
    let bpw = bench.bp.expect("A9L's BP");
    let bp = bpw.hsi;
    assert_eq!(m.generator_pins(), 1 << bp);
    m.run(100_000, u64::MAX, || false);
    let p = &m.cpu().unwrap().bus.periph;
    let (level, captures) = (p.hsi_pins() >> bp & 1, p.hsi_captures);
    // A switch for the BP pin, and repeated applies, must not touch the generator's pin.
    m.set_inputs(|i| i.pins[bp as usize] = level == 0);
    m.set_inputs(|_| {});
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_pins() >> bp & 1, level);
    assert_eq!(p.hsi_captures, captures, "no extra edges");
    assert_eq!(p.hsi_square_wave(bp), bpw.half_period_states);
    // Grounding STI reaches the pin.
    m.set_inputs(|i| i.sti_grounded = true);
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0);
}

/// The PIP control's generator runs in Manual only: a rate left set stops driving HSI0 on
/// the bench (where no PIP control is shown) and comes back with Manual.
#[test]
fn the_pip_generator_runs_in_manual_only() {
    let mut m = a9l().expect("the A9L ROM is in the repository");
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 1500.0;
    });
    let wave = |m: &Machine| m.cpu().unwrap().bus.periph.hsi_square_wave(0);
    assert!(wave(&m) > 0 && m.pip_generated() && m.generator_pins() & 1 == 1);
    assert_eq!(m.hsi_driver(0), None, "the user's own PIP control drives it");
    m.set_inputs(|i| i.plant = Plant::Bench);
    assert!(m.bench_active());
    assert_eq!(wave(&m), 0, "no PIP on the bench");
    assert!(!m.pip_generated() && m.generator_pins() & 1 == 0);
    assert_eq!(m.inputs().pip_rpm, 1500.0, "the control keeps the user's value");
    m.set_inputs(|i| i.plant = Plant::None);
    assert!(wave(&m) > 0, "back in Manual the generator runs again");
}

#[test]
fn inputs_survive_reset_and_pip_follows_rpm() {
    let mut m = machine(spin_rom());
    m.break_on_mut().watchdog = false;
    // No self-test profile here, so no STI pin: HSI3 is held low by hand instead.
    m.set_inputs(|i| {
        i.pins[3] = false;
        i.pip_rpm = 1500.0;
    });
    // GENERIC labels: no bench, no KAM.
    assert!(!m.bench_active());
    assert!(m.key_cycle().is_err());
    m.reset().unwrap();
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_pins() & 0x08, 0, "HSI3 still held low after reset");
    // 1500 RPM, 4 PIPs per rev: 100 PIP/s, half period 5 ms = 25,000 states.
    assert_eq!(p.hsi_square_wave(0), 25_000);
    m.set_inputs(|i| i.pip_rpm = 0.0);
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(0), 0);
    assert_eq!(pip_half_period(0.5), 0);
}

#[test]
fn ad_result_decodes_from_sfrs() {
    // Drive the A/D directly through the bus rather than with a program.
    let mut m = machine(spin_rom());
    m.set_ad(5, 0x2AB);
    let cpu = m.cpu_mut().unwrap();
    cpu.bus.write8(0x04, 0x05); // start a conversion on channel 5
    cpu.bus.periph.tick(eec_emu::periph::AD_STATES);
    let v = m.periph_view().unwrap();
    assert_eq!(v.ad_channel, 5);
    assert_eq!(v.ad_result, 0x2AB);
}

/// P6 (UI half, on loaded images): an image with no verified ledger has every profile-gated
/// control disabled with its capability's tooltip (GUF1's A9P, related A9L2, and the spin
/// ROM), and an EEC-V image, whose identity verdict is not ok, with "Unknown strategy". The
/// plants, key cycle, STI, codes, readings and routine Run all follow the gate.
#[test]
fn no_ledger_disables_every_gated_control() {
    use crate::gates::{tooltip, Control, UNKNOWN_STRATEGY};
    let corpus = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
    if !corpus.is_dir() {
        return;
    }
    let read = |rel: &str| std::fs::read(corpus.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let images = [
        ("A9P", Rom::from_bytes(None, read("d444a58c/roms/A9P.BIN")), true),
        ("A9L2", Rom::from_bytes(None, read("e449c592/roms/A9L2_220405.bin")), true),
        ("spin", spin_rom(), false),
        // 8065 code has an ok identity since EEC-V V3b, so with no ledger its gates name each
        // capability, as an unknown 8061 strategy's do.
        ("XDT2", Rom::from_bytes(None, read("CQAB1/roms/XDT2.BIN")), true),
    ];
    let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
    let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
    let cycle = eec_emu::routine::parse("key cycle\n").unwrap();
    for (name, rom, verdict_ok) in images {
        let mut m = Machine::default();
        m.load(rom).unwrap_or_else(|e| panic!("{name}: {e}"));
        m.break_on_mut().watchdog = false;
        m.break_on_mut().illegal = false;
        assert!(m.ledger.is_none(), "{name}");
        assert_eq!(m.verdict_ok, verdict_ok, "{name}");
        for c in Control::ALL {
            let want = if verdict_ok { tooltip(c.capability()) } else { UNKNOWN_STRATEGY };
            assert_eq!(m.gate(c), Err(want), "{name} {c:?}");
        }
        for p in [Plant::Bench, Plant::Engine] {
            m.set_inputs(|i| i.plant = p);
            assert_eq!(m.plant(), Plant::None, "{name} {p:?}");
            assert!(m.engine().is_none() && !m.bench_active(), "{name} {p:?}");
        }
        assert!(m.key_cycle().is_err(), "{name}");
        assert!(m.key_command(KeyCommand { position: KeyPosition::Off, release: Release::None }, Origin::Ui).is_err(), "{name}");
        assert_eq!(m.sti_pin(), None, "{name}");
        m.with_host(|h| RoutineHost::set_sti(h, true));
        assert!(!m.inputs().sti_grounded, "{name}: a routine's sti step does nothing");
        m.run(u64::MAX, 20_000, || false);
        assert!(m.readings().is_none() && m.mil_bit().is_none() && m.sto_blocks().is_empty(), "{name}");
        for r in [&koeo, &drive, &cycle] {
            assert!(m.routine_gate(r).is_err(), "{name}: {r:?}");
        }
        assert_eq!(&*m.labels.name, "generic", "{name}");
    }
    // And on the verified A9L every gate is open (but EEC-V's).
    let Some(m) = a9l() else { return };
    for c in Control::ALL.into_iter().filter(|c| !c.eec_v()) {
        assert_eq!(m.gate(c), Ok(()), "A9L {c:?}");
    }
    assert_eq!(m.sti_pin(), Some(3));
    assert_eq!(m.mil_bit(), Some(5));
    assert!(m.routine_gate(&koeo).is_ok() && m.routine_gate(&drive).is_ok() && m.routine_gate(&cycle).is_ok());
}

/// P5 (UI half): the A9L image under a registry whose GUFB lacks one capability (and
/// `engine` with `bench` or `dashboard`, which it needs). Exactly the controls of the removed
/// capabilities are refused with their tooltip, and the plants, key cycle, STI, codes lamp,
/// readings, blend line and routine Run follow.
#[test]
fn each_capability_gates_exactly_its_controls() {
    use crate::gates::{tooltip, Control};
    use eec_emu::ledger::Capability;
    let (gufb_text, gufb_sig) = crate::test_library::gufb_files();
    let Some(full) = a9l() else { return };
    let image = full.rom().unwrap().image.clone();
    let spark_base = full.ledger.unwrap().table("spark_base").unwrap().def.addr;
    let list = "\"definition\", \"cal\", \"labels\", \"faults\", \"key_cycle\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"";
    let koeo = eec_emu::routine::parse("sti ground\nwait 1\nexpect codes 11\nsti open\n").unwrap();
    let drive = eec_emu::routine::parse("start\nwait 1\n").unwrap();
    let cycle = eec_emu::routine::parse("key cycle\n").unwrap();
    for cap in [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine] {
        let mut gone = vec![cap];
        if matches!(cap, Capability::Bench | Capability::Dashboard) {
            gone.push(Capability::Engine);
        }
        let mut caps = list.to_string();
        for c in &gone {
            caps = caps.replace(&format!(", \"{}\"", c.name()), "");
        }
        let text = gufb_text.replacen(list, &caps, 1);
        assert_ne!(text, gufb_text, "{cap}");
        let l = StrategyLedger::parse(&text, "research/09-calibrations/GUFB/ledger.toml", &gufb_sig).unwrap_or_else(|r| panic!("{cap}: {r}"));
        let mut m = Machine::with_registry(Registry::from_ledgers(vec![l]));
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(Rom::from_bytes(None, image.clone())).unwrap();
        assert!(m.ledger.is_some(), "{cap}");
        let on = |c: Capability| !gone.contains(&c);
        for c in Control::ALL {
            // GUFB declares no EEC-V capability (PATS, HLOS).
            let want = if on(c.capability()) && !c.eec_v() { Ok(()) } else { Err(tooltip(c.capability())) };
            assert_eq!(m.gate(c), want, "{cap} {c:?}");
        }
        let tag = |ok: bool| if ok { "on" } else { "off" };
        let got = [
            tag(m.plant() == Plant::Engine),
            tag({
                let mut b = Machine::with_registry(m.registry.clone());
                b.set_inputs(|i| i.plant = Plant::Bench);
                b.load(Rom::from_bytes(None, image.clone())).unwrap();
                b.bench_active()
            }),
            tag(m.can_key_cycle()),
            tag(m.sti_pin().is_some()),
            tag(m.mil_bit().is_some()),
            tag(m.readings().is_some()),
            tag(m.blend_line(spark_base).is_some()),
            tag(m.routine_gate(&koeo).is_ok()),
            tag(m.routine_gate(&drive).is_ok()),
            tag(m.routine_gate(&cycle).is_ok()),
        ];
        let want = [
            tag(on(Capability::Engine)),
            tag(on(Capability::Bench)),
            tag(on(Capability::KeyCycle)),
            tag(on(Capability::SelfTest)),
            tag(on(Capability::SelfTest)),
            tag(on(Capability::Dashboard)),
            tag(on(Capability::Dashboard)),
            tag(on(Capability::SelfTest)),
            tag(on(Capability::Engine)),
            tag(on(Capability::KeyCycle)),
        ];
        assert_eq!(got, want, "{cap}: engine plant, bench plant, key cycle, STI, lamp, readings, blend line, Run KOEO, Run drive, Run key cycle");
        assert_eq!(m.key_cycle().is_ok(), on(Capability::KeyCycle), "{cap}");
        // The key switch: Off powers the module off only with the key-cycle profile.
        let off = m.key_command(KeyCommand { position: KeyPosition::Off, release: Release::None }, Origin::Ui);
        assert_eq!(off.is_ok(), on(Capability::KeyCycle), "{cap}: {off:?}");
        assert_eq!(m.power().module_on(), !on(Capability::KeyCycle), "{cap}");
    }
}

/// STI grounded on A9L does not stay grounded after loading an image with no self-test
/// profile, whose STI switch is disabled and could not open it again.
#[test]
fn a_grounded_sti_does_not_carry_over_to_a_strategy_without_one() {
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.sti_grounded = true);
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0);
    m.load(spin_rom()).unwrap();
    assert!(!m.inputs().sti_grounded);
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_pins() & 0x08, 0x08, "HSI3 is high again");
}

fn key(position: KeyPosition, release: Release) -> KeyCommand {
    KeyCommand { position, release }
}

/// The A9L image with Engine as the vehicle from the start (no bench presets in the A/D
/// values), as a session that loads it and sends `plant engine` has it.
pub(crate) fn a9l_engine() -> Option<Machine> {
    let rom = a9l()?.into_rom()?;
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).expect("A9L loads");
    assert_eq!(m.plant(), Plant::Engine);
    Some(m)
}

fn states(m: &Machine) -> u64 {
    m.cpu().unwrap().states
}

/// Key cycle is enabled only while the key gives VPWR: with the key Off or Acc its button,
/// menu item and Cmd-K are disabled with the reason, as `power::key_cycle` refuses it.
#[test]
fn key_cycle_needs_the_key_on() {
    let Some(mut m) = a9l_engine() else { return };
    assert!(m.enabled(Command::KeyCycle), "the key On");
    for pos in [KeyPosition::Off, KeyPosition::Acc] {
        m.key_command(key(pos, Release::None), Origin::Ui).unwrap();
        assert!(!m.enabled(Command::KeyCycle), "{pos:?}");
        assert_eq!(m.key_cycle_gate(), Err(power::IGNITION_OFF), "{pos:?}");
        assert_eq!(m.key_cycle().unwrap_err(), power::IGNITION_OFF, "{pos:?}");
    }
    m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
    assert!(m.enabled(Command::KeyCycle) && m.key_cycle_gate().is_ok(), "the key On again");
}

/// T22: the key's power edges leave `generation` alone (build plan D23), whether the key
/// command or a routine turns it: Off, then START held (one power-on edge), then On (none).
/// The legacy key cycle still bumps it, and is refused while the key is Off.
#[test]
fn key_power_edges_keep_the_generation() {
    let Some(mut m) = a9l_engine() else { return };
    m.run(DEFAULT_STATES_PER_SECOND / 2, u64::MAX, || false);
    let (g, cycles) = (m.generation(), m.power().power_cycles());
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
    assert!(!m.power().module_on());
    assert!(m.readings().is_none(), "no readings while unpowered");
    assert_eq!(m.key_cycle().unwrap_err(), "Ignition off", "a key cycle from Off has no meaning");
    assert!(!m.power().module_on(), "the refused key cycle changed nothing");
    m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
    m.key_command(key(KeyPosition::Start, Release::Held), Origin::Ui).unwrap();
    assert!(m.power().module_on() && m.power().key() == KeyPosition::Start);
    assert_eq!(m.engine().unwrap().mode(), eec_emu::engine::EngineMode::Crank, "the starter turns");
    assert_eq!(m.power().power_cycles(), cycles + 1, "one power-on edge");
    m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
    m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
    assert_eq!(m.power().power_cycles(), cycles + 1, "On from Start is no edge");
    assert_eq!(m.generation(), g, "power edges do not bump the generation");
    // Through the routine host: the same edges, unlogged (build plan D22).
    let logged = m.log.len();
    m.with_host(|h| RoutineHost::set_key(h, KeyPosition::Acc, Release::None)).unwrap();
    m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
    m.with_host(|h| RoutineHost::set_key(h, KeyPosition::On, Release::None)).unwrap();
    assert_eq!((m.power().power_cycles(), m.generation(), m.log.len()), (cycles + 2, g, logged));
    // The legacy key cycle keeps its bump.
    m.key_cycle().unwrap();
    assert_eq!((m.power().power_cycles(), m.generation()), (cycles + 3, g + 1));
}

/// T22: while unpowered nothing executes, but time passes: a frame's state budget is spent in
/// unpowered slots (a breakpoint at PC does not fire), the clock poll still ends a frame with
/// no state budget, and a routine's clock advances. A step, and any instruction-bounded run,
/// returns at once with `StopReason::Unpowered`.
#[test]
fn unpowered_time_passes_and_steps_return_at_once() {
    use eec_emu::routine::{self, RunStatus, RoutineRun};
    let Some(mut m) = a9l_engine() else { return };
    m.run(DEFAULT_STATES_PER_SECOND / 10, u64::MAX, || false);
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
    let ran = m.cpu().unwrap().stats.instructions;
    let (s0, t0) = (states(&m), m.run_states);
    let out = m.step();
    assert_eq!(out, RunOutcome { instructions: 0, states: 0, stop: Some(StopReason::Unpowered) });
    let out = m.run(u64::MAX, 100, || false);
    assert_eq!(out, RunOutcome { instructions: 0, states: 0, stop: Some(StopReason::Unpowered) });
    let pc = m.cpu().unwrap().pc;
    m.breakpoints_mut().toggle(pc);
    m.begin_run();
    let out = m.run(1000, u64::MAX, || false);
    assert_eq!((out.instructions, out.stop), (0, None));
    assert!(out.states >= 1000 && out.states < 1000 + power::UNPOWERED_QUANTUM as u64, "{out:?}");
    let mut polls = 0;
    let out = m.run(u64::MAX, u64::MAX, || {
        polls += 1;
        polls == 3
    });
    assert_eq!((out.instructions, out.states), (0, 3 * CHECK_EVERY as u64 * power::UNPOWERED_QUANTUM as u64));
    assert_eq!(states(&m) - s0, m.run_states - t0, "the log's clock counts unpowered time");
    // A routine's wait ends on the unpowered clock.
    let mut run = RoutineRun::new(routine::parse("wait 0.5\nlog done\n").unwrap());
    m.with_host(|h| run.poll(h));
    for _ in 0..100 {
        if !run.is_running() {
            break;
        }
        m.run(100_000, u64::MAX, || false);
        m.with_host(|h| run.poll(h));
    }
    assert_eq!(run.status, RunStatus::Finished, "{:?}", run.log);
    assert_eq!(m.cpu().unwrap().stats.instructions, ran, "nothing executed");
    assert!(!m.power().module_on());
}

/// T27: key commands apply through the one apply point and log the session's non-blocking
/// `key` command with their time; they are never coalesced (a pad press and release 50 ms
/// apart, and a pad Off and On with no time between, are two entries each); a refused one
/// changes and logs nothing.
#[test]
fn key_commands_apply_and_log() {
    use eec_emu::session::Value;
    let Some(mut m) = a9l_engine() else { return };
    m.run(DEFAULT_STATES_PER_SECOND / 4, u64::MAX, || false);
    let e = m.key_command(key(KeyPosition::Start, Release::None), Origin::Ui).unwrap_err();
    assert_eq!(e, power::START_NEEDS_RELEASE);
    assert!(m.log.is_empty() && m.power().key() == KeyPosition::On);
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
    assert_eq!(m.log.len(), 1);
    let c = &m.log[0];
    assert!(c.origin == Origin::Ui && (c.t_s - 0.25).abs() < 1e-4, "{c:?}");
    assert_eq!(c.cmd, SessionCommand::Key { position: KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None }.to_value());
    assert_eq!(c.cmd.get("cmd"), Some(&Value::Str("key".into())));
    // A pad Off and On with no time between: two entries, not one.
    m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Pad).unwrap();
    m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
    assert_eq!(m.log.len(), 4, "{:?}", m.log);
    // A pad press and release 50 ms apart.
    m.key_command(key(KeyPosition::Start, Release::Held), Origin::Pad).unwrap();
    m.run(DEFAULT_STATES_PER_SECOND / 20, u64::MAX, || false);
    m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
    assert_eq!(m.log.len(), 6, "{:?}", m.log);
    assert_eq!(m.log[4].cmd.get("hold"), Some(&Value::Bool(true)));
    assert!((m.log[5].t_s - m.log[4].t_s - 0.05).abs() < 1e-4, "{:?}", m.log);
    // The other releases, as the session's fields: max_s only when it is not the default.
    m.key_command(key(KeyPosition::Start, Release::For(0.3)), Origin::Ui).unwrap();
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: 4.0 }), Origin::Ui).unwrap();
    let tail: Vec<&session::Value> = m.log[6..].iter().map(|c| &c.cmd).collect();
    let start = |hold_s, release, max_s| SessionCommand::Key { position: KeyPosition::Start, hold_s, hold: false, release, until: false, max_s }.to_value();
    assert_eq!(tail, [&start(Some(0.3), false, None), &start(None, true, None), &start(None, true, Some(4.0))]);
    // The engine command refuses to crank with the ignition off.
    m.key_command(key(KeyPosition::Acc, Release::None), Origin::Ui).unwrap();
    let crank = EngineSettings { mode: Some(eec_emu::engine::EngineMode::Crank), ..EngineSettings::default() };
    assert_eq!(m.engine_command(crank, Origin::Ui).unwrap_err(), "Ignition off");
    assert_eq!(m.log.len(), 10);
}

/// The emulated seconds of `d` states, as an exporter writes a log's time differences: plain
/// `d / 5e6`. The session rounds a run's length to the nearest state, so the run is exactly
/// `d` states however the division rounds in binary.
fn seconds_for(d: u64) -> f64 {
    d as f64 / DEFAULT_STATES_PER_SECOND as f64
}

/// The session command a logged key entry is (the inverse of the log's form, checked).
fn replayed_key(v: &session::Value) -> SessionCommand {
    use eec_emu::session::Value;
    assert_eq!(v.get("cmd"), Some(&Value::Str("key".into())), "{v:?}");
    let c = SessionCommand::Key {
        position: KeyPosition::parse(v.get("position").and_then(Value::as_str).unwrap()).unwrap(),
        hold_s: v.get("hold_s").and_then(Value::as_f64),
        hold: v.get("hold").and_then(Value::as_bool).unwrap_or(false),
        release: v.get("release").is_some(),
        until: v.get("until").is_some(),
        max_s: v.get("max_s").and_then(Value::as_f64),
    };
    assert_eq!(&c.to_value(), v);
    c
}

/// T34: a UI key log, the machine run in uneven frame slices between its entries, exported
/// with `run {seconds}` between entries and replayed through the session, gives the same
/// machine: the same states, phase history, PC and RAM. Exact: the log stamps the states the
/// UI applied each command at, and the session's runs end on their anchored nominal ends
/// (build plan D28), which are those states.
#[test]
fn ui_key_log_replays_through_the_session() {
    use eec_emu::session::{PlantKind, RunLength, Session};
    let Some(mut m) = a9l_engine() else { return };
    let image = m.rom().unwrap().image.clone();
    let mut slice = 0u64;
    let mut run_for = |m: &mut Machine, secs: f64| {
        let end = states(m) + (secs * DEFAULT_STATES_PER_SECOND as f64) as u64;
        while states(m) < end {
            // Frame-like slices of uneven lengths.
            slice = (slice * 7 + 123_457) % 900_001 + 1;
            let out = m.run(slice.min(end - states(m)), u64::MAX, || false);
            assert_eq!(out.stop, None);
        }
    };
    run_for(&mut m, 0.5);
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
    run_for(&mut m, 0.7);
    m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
    run_for(&mut m, 1.3);
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_for(&mut m, 2.5);
    m.key_command(key(KeyPosition::Start, Release::Held), Origin::Pad).unwrap();
    run_for(&mut m, 0.05);
    m.key_command(key(KeyPosition::On, Release::None), Origin::Pad).unwrap();
    run_for(&mut m, 1.0);
    m.key_command(key(KeyPosition::Acc, Release::None), Origin::Ui).unwrap();
    run_for(&mut m, 0.3);
    m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
    m.key_command(key(KeyPosition::Start, Release::For(0.4)), Origin::Ui).unwrap();
    run_for(&mut m, 2.0);
    assert_eq!(m.log.len(), 8);

    // The export: `run {seconds}` up to each entry's state, then the entry.
    let mut s = Session::with_registry(crate::test_library::library().clone());
    s.execute(SessionCommand::Load { path: "A9L.bin".into(), image, layout: None }).unwrap();
    s.execute(SessionCommand::Plant(PlantKind::Engine)).unwrap();
    let mut at = 0u64;
    let mut to = |s: &mut Session, state: u64| {
        if state > at {
            s.execute(SessionCommand::Run(RunLength::Seconds(seconds_for(state - at)))).unwrap();
            assert_eq!(s.cpu().unwrap().states, state, "the session reached the state the UI was at");
            at = state;
        }
    };
    for c in &m.log {
        to(&mut s, (c.t_s * DEFAULT_STATES_PER_SECOND as f64).round() as u64);
        s.execute(replayed_key(&c.cmd)).unwrap();
    }
    to(&mut s, states(&m));

    let (sc, mc) = (s.cpu().unwrap(), m.cpu().unwrap());
    assert_eq!((sc.states, sc.pc, sc.stats.instructions), (mc.states, mc.pc, mc.stats.instructions));
    let ram = |c: &Cpu| c.bus.mem[..c.bus.rom_start as usize].to_vec();
    assert!(ram(sc) == ram(mc), "RAM identical");
    let history = RoutineHost::phase_history(m.session());
    assert_eq!(RoutineHost::phase_history(&s), history);
    assert!(history.iter().any(|h| h.1 == StartPhase::Unpowered) && history.iter().any(|h| h.1 == StartPhase::Crank), "{history:?}");
    assert_eq!(s.power().unwrap().events(), m.power().events());
}

/// T35: a brown-out during a routine's crank (a test-only threshold of 11 V on a cold engine,
/// as power's T19) powers the module off and on again inside the machine's runs without
/// bumping `generation`, so the Routines tab, which cancels a routine on a bump it did not
/// make, lets the routine run to its end.
#[test]
fn brownout_during_a_routine_crank_does_not_cancel_it() {
    use eec_emu::power::{OffCause, PowerEvent};
    use eec_emu::routine::{self, RunStatus, RoutineRun};
    let Some(mut m) = a9l_engine() else { return };
    m.with_host(|h| h.power_mut().unwrap().set_brownout_v(11.0));
    let e = m.engine_mut().unwrap();
    e.set_temperature(-7.0);
    e.ctl.ambient_c = -7.0;
    let g = m.generation();
    let mut run = RoutineRun::new(routine::parse("key off\nwait 0.5\nkey on\nwait 2\nkey start for 1\nwait 2\n").unwrap());
    m.with_host(|h| run.poll(h));
    for _ in 0..1000 {
        if !run.is_running() {
            break;
        }
        m.run(100_000, u64::MAX, || false);
        assert_eq!(m.generation(), g, "the Routines tab would cancel the routine here");
        m.with_host(|h| run.poll(h));
    }
    assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0), "{:?}", run.log);
    let events: Vec<PowerEvent> = m.power().events().iter().copied().collect();
    let brownout = events.iter().position(|e| matches!(e, PowerEvent::Off { cause: OffCause::Brownout { .. }, .. })).expect("browned out");
    assert!(events[brownout..].iter().any(|e| matches!(e, PowerEvent::On { .. })), "powered up again: {events:?}");
    assert!(m.power().module_on() && m.log.is_empty(), "routine key changes are not logged");
}

// ------------------------------------------------------------ the ledger beside the ROM

/// The repository's ledger folder (`research/09-calibrations`).
fn corpus() -> PathBuf {
    eec_emu::library::repo_folder_from(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository's ledger folder")
}

/// An empty folder of its own under the temporary folder.
pub(crate) fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("eec-ui-{name}-{}", std::process::id()));
    if d.exists() {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755));
        std::fs::remove_dir_all(&d).unwrap();
    }
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A copy of the A9L image as `dir/A9L.bin`.
pub(crate) fn a9l_copy(dir: &Path) -> PathBuf {
    let to = dir.join("A9L.bin");
    std::fs::copy(corpus().join("GUFB/roms/A9L.bin"), &to).unwrap();
    to
}

/// The images of every repository ledger and group file, by their real paths: (strategy key
/// or group id, path).
pub(crate) fn repo_images() -> Vec<(String, PathBuf)> {
    let lib = crate::test_library::library();
    let mut out = Vec::new();
    for s in lib.strategies() {
        let dir = Path::new(s.source()).parent().unwrap().to_path_buf();
        let images: Vec<&str> = match s {
            eec_emu::ledger::StrategyRef::Ledger(l) => l.members.iter().map(|m| m.image.as_str()).collect(),
            eec_emu::ledger::StrategyRef::Group(g) => g.members.iter().map(|m| m.image.as_str()).collect(),
        };
        out.extend(images.into_iter().map(|i| (s.key(), dir.join(i))));
    }
    out
}

/// The 8065 verdicts `tests/eec_v_verdict.rs` checks in (image path below
/// `research/09-calibrations`, verdict), read at run time so no family is named here.
fn checked_8065_verdicts() -> Vec<(String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/plans/evidence/eec-v/v2-verdict.tsv");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines().skip(1).filter_map(|l| l.split('\t').collect::<Vec<_>>().get(..2).map(|f| (f[0].to_string(), f[1].to_string()))).collect()
}

/// Every member image of every repository ledger and group file, opened by its real path
/// with no library: its own ledger is found beside it, it runs 20k states, every gate follows
/// the profile, and the identity card builds. Nothing is written (no index). In a release
/// build each banked (8065) member also runs to 2M instructions through the UI's machine and
/// its health verdict must be the one `v2-verdict.tsv` records for it (EEC-V V2h).
#[test]
fn every_repo_strategy_loads() {
    let images = repo_images();
    assert!(images.len() >= 160, "{} images", images.len());
    let checked = checked_8065_verdicts();
    let mut health_runs = 0;
    for (key, path) in images {
        let name = path.display().to_string();
        let mut m = Machine::default();
        m.load(Rom::from_path(path.clone()).unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(matches!(m.found.located, Located::Beside { .. } | Located::BesideGroup { .. }), "{name}: {:?}", m.found.state);
        assert_eq!(m.found.state, LedgerState::Beside, "{name}");
        assert_eq!(m.strategy.as_ref().map(|s| s.as_ref().key()), Some(key.clone()), "{name}");
        m.break_on_mut().watchdog = false;
        m.break_on_mut().illegal = false;
        let done = m.run(u64::MAX, 20_000, || false).instructions;
        if !cfg!(debug_assertions) && m.cpu().is_some_and(|c| c.kind() == eec_emu::CpuKind::I8065) {
            m.run(u64::MAX, 2_000_000 - done, || false);
            let got = eec_emu::health::verdict(m.cpu().unwrap());
            let got = if got.is_empty() { "OK".to_string() } else { got.join(",") };
            let want = checked.iter().find(|(rel, _)| path.ends_with(rel)).map(|(_, v)| v.as_str());
            assert_eq!(Some(got.as_str()), want, "{name}: the 8065 verdict");
            health_runs += 1;
        }
        for c in Control::ALL {
            let on = m.profile().is_some_and(|p| p.has(c.capability()));
            assert_eq!(m.gate(c).is_ok(), on, "{name} {c:?}");
        }
        let rows = crate::gates::identity_rows(&m);
        assert_eq!(rows.len(), 14, "{name}");
        assert_ne!(rows[0].value, crate::theme::NO_VALUE, "{name}: the strategy");
        assert!(m.found.path.as_ref().is_some_and(|p| p.is_file()), "{name}");
        // An image its ledger withholds the definition from (F14) has none, and its card says so.
        let rom = m.rom().unwrap();
        let id = m.session().identity().unwrap();
        let withheld = m.ledger.as_ref().is_some_and(|l| l.withholds_definition(&rom.image, &id.calibration.to_string()));
        assert_eq!(m.definition_withheld, withheld, "{name}");
        if withheld {
            assert!(m.definition.is_none(), "{name}");
            assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::theme::NO_VALUE, crate::gates::NO_DEFINITION_FOR_ROM), "{name}");
        } else {
            assert_eq!(m.definition.is_some(), m.ledger.as_ref().is_some_and(|l| l.definition.is_some()), "{name}");
        }
    }
    if !cfg!(debug_assertions) {
        assert_eq!(health_runs, checked.len(), "every checked 8065 verdict is a repository member");
    }
}

/// A member image of the library ledger in folder `folder` whose catch code is `catch`, by
/// its real path (so the ledger beside it is found); `None` without the research tree.
fn member_rom(folder: &str, catch: &str) -> Option<Rom> {
    let l = crate::test_library::library().ledgers.iter().find(|l| Path::new(&l.source).parent().is_some_and(|d| d.ends_with(folder))).unwrap_or_else(|| panic!("no ledger in {folder}"));
    let m = l.members.iter().find(|m| m.catch.as_deref() == Some(catch)).unwrap_or_else(|| panic!("no member {catch} in {folder}"));
    let path = Path::new(&l.source).parent().unwrap().join(&m.image);
    path.parent()?.is_dir().then(|| Rom::from_path(path).expect("the member image is in the repository"))
}

/// V2-0b acceptance: the UI's machine and eec-bench's session are one runtime, so the same
/// routine gives the same log in both, on GUFB and on ANY1: the bench's `routine` command,
/// and the UI polling it at its grid points between frames of an odd size, as the Routines
/// tab does. Entry for entry: the time, the line, the kind and the text.
#[test]
fn bench_and_ui_give_the_same_routine_log() {
    use eec_emu::routine::{self, LogKind, RoutineRun, BUILTIN};
    use eec_emu::session::{RoutineSource, Value};
    let kind = |k: LogKind| match k {
        LogKind::Step => "step",
        LogKind::Info => "info",
        LogKind::Pass => "pass",
        LogKind::Fail => "fail",
    };
    let any1 = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/58665f2f/roms/ANY1.bin"));
    let Some(a9l) = a9l().and_then(|m| m.rom()?.path.clone()) else { return };
    for (rom, file) in [(&a9l, "koeo"), (&a9l, "key-start"), (&any1, "koeo"), (&any1, "key-start")] {
        // eec-bench: load, the engine plant, the routine command.
        let mut s = Session::with_registry(crate::test_library::library().clone());
        let bytes = std::fs::read(rom).unwrap();
        s.execute(SessionCommand::Load { path: rom.display().to_string(), image: bytes.clone(), layout: None }).unwrap();
        s.execute(SessionCommand::Plant(PlantKind::Engine)).unwrap();
        let out = s.execute(SessionCommand::Routine { source: RoutineSource::Builtin(file.into()), max_seconds: None }).unwrap();
        let bench: Vec<(f64, usize, String, String)> = out
            .get("log")
            .and_then(Value::as_list)
            .unwrap()
            .iter()
            .map(|e| (e.get("t").and_then(Value::as_f64).unwrap(), e.get("line").and_then(Value::as_i64).unwrap() as usize, e.get("kind").and_then(Value::as_str).unwrap().to_string(), e.get("text").and_then(Value::as_str).unwrap().to_string()))
            .collect();
        // The UI: the Engine vehicle, then frames of 123,457 states with a poll after each.
        let mut m = crate::test_library::machine();
        m.set_inputs(|i| i.plant = Plant::Engine);
        m.load(Rom::from_bytes(Some(rom.clone()), bytes)).unwrap();
        m.break_on_mut().watchdog = false;
        let text = BUILTIN.iter().find(|(f, _)| *f == format!("{file}.routine")).unwrap().1;
        let mut run = RoutineRun::new(routine::parse(text).unwrap());
        let mut clock = RoutineClock::new(m.states_per_second());
        m.poll_routine(&mut run, &mut clock);
        while run.is_running() {
            routine_step(&mut m, &mut run, &mut clock, 123_457);
        }
        let ui: Vec<(f64, usize, String, String)> = run.log.iter().map(|l| (l.t, l.line, kind(l.kind).to_string(), l.text.clone())).collect();
        assert!(!ui.is_empty() && out.get("status").and_then(Value::as_str) == Some("finished"), "{file}: {out:?}");
        assert_eq!(bench, ui, "{} {file}", rom.display());
    }
}

/// U1: ANY1 opens through the ledger beside it with its definition, its pin names (A/D, HSI,
/// LSO, BIDI and HSO) and its key cycle: the key Off then On keeps the KAM 0x0700-0x07FF and
/// clears the RAM below it. Key cycle, Codes and the STI switch are enabled (S3: ANY1
/// declares self_test), so is the Vehicle selector's Bench (S4: ANY1 declares bench), so is
/// the Dashboard (S5: ANY1 declares dashboard), and so is its Engine (S8: ANY1 declares
/// engine).
#[test]
fn any1_opens_with_its_definition_labels_and_key_cycle() {
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    assert_eq!(m.strategy.as_ref().map(|s| s.as_ref().short_name().to_string()).as_deref(), Some("ANY1"));
    assert!(m.definition.is_some() && !m.definition_withheld);
    let l = m.labels.clone();
    assert_eq!(&*l.name, "ANY1");
    assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
    assert_eq!(l.hsi, ["PIP", "KI", "BP", "STI", "A/C", "VSS", "CID", "IDM"]);
    assert_eq!(l.lso, ["AM1", "LSO1", "EVR", "LSO3", "SS 3-4", "LSO5", "WAC", "FP"]);
    assert_eq!(l.bidi, ["BIDI0", "CANP", "BIDI2", "BIDI3", "BIDI4", "BIDI5", "BIDI6", "BIDI7"]);
    assert_eq!(l.hso.iter().take(10).collect::<Vec<_>>(), ["HSO0", "TCC", "DOL", "HSO3", "KTS", "SAW", "INJ1", "INJ2", "ISC", "STO"]);
    // Key cycle and the key's Off and Acc are on; the rest name their missing profile.
    assert!(m.enabled(Command::KeyCycle));
    assert_eq!((m.gate(Control::KeyCycle), m.gate(Control::KeySwitch)), (Ok(()), Ok(())));
    assert_eq!((m.gate(Control::Codes), m.gate(Control::StiSwitch), m.gate(Control::VehicleBench), m.gate(Control::Dashboard)), (Ok(()), Ok(()), Ok(()), Ok(())));
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
    m.break_on_mut().watchdog = false;
    m.run(u64::MAX, 2 * DEFAULT_STATES_PER_SECOND, || false);
    let ram = |m: &Machine, r: std::ops::RangeInclusive<u16>| r.map(|a| m.cpu().unwrap().bus.peek8(a)).collect::<Vec<u8>>();
    let kam = ram(&m, 0x0700..=0x07FF);
    assert!(kam.iter().any(|&b| b != 0), "the module has written its KAM");
    assert!(ram(&m, 0x0100..=0x01FF).iter().any(|&b| b != 0), "and its RAM");
    m.key_command(key(KeyPosition::Off, Release::None), Origin::Ui).unwrap();
    assert!(!m.power().module_on());
    m.key_command(key(KeyPosition::On, Release::None), Origin::Ui).unwrap();
    assert!(m.power().module_on());
    assert_eq!(ram(&m, 0x0700..=0x07FF), kam, "KAM kept");
    assert!(ram(&m, 0x0100..=0x01FF).iter().all(|&b| b == 0), "RAM below the KAM cleared");
}

/// ANY1 by its real path, so the ledger beside it (with `engine`, EDIS E4 S8) is found, with
/// Engine as the vehicle. `None` without the image.
pub(crate) fn any1_edis6_machine() -> Option<Machine> {
    let rom = member_rom("58665f2f", "ANY1")?;
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    Some(m)
}

/// U7 (EDIS E4 S6): the format reaches the UI with an EDIS-6 profile, ANY1's own since S8
/// ([`any1_edis6_machine`]): the profile has ISC on HSO 8, AM2 on a port-out bit, [3, 3]
/// cylinders per injector, no TAR or SCCS and the MAF's zero-flow output at 16 counts; the
/// Engine segment is enabled; the PIP control runs at 3 PIPs per revolution; and under the
/// engine the switches are the SAW and three coils, with no Signature PIP.
#[test]
fn an_edis6_profile_loads_in_the_ui() {
    use eec_emu::ledger::Pin;
    let Some(mut m) = any1_edis6_machine() else { return };
    let e = m.profile().and_then(|p| p.engine.as_ref()).expect("ANY1's engine profile");
    assert_eq!((e.spark_hso, e.isc, e.am1, e.am2), (5, Pin::Hso(8), Some(Pin::Lso(0)), Some(Pin::PortOut { addr: 0x092F, bit: 4 })));
    assert_eq!((e.inj_hso.as_slice(), e.inj_cylinders.as_deref()), (&[6, 7][..], Some(&[3, 3][..])));
    assert_eq!((e.ad.tar, e.ad.sccs, e.inputs.maf_zero_flow_counts), (None, None, 16));
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
    assert_eq!(m.plant(), Plant::Engine);
    assert_eq!(m.pips_per_rev(), 3.0);
    m.break_on_mut().watchdog = false;
    m.run(DEFAULT_STATES_PER_SECOND / 5, u64::MAX, || false);
    let e = m.engine().expect("the engine");
    let got: Vec<String> = crate::controls::engine_switches(e).into_iter().map(|(_, label, _)| label).collect();
    // ANY1 names the converter clutch (tcc, its automatic members'), so the gearbox switch is there.
    assert_eq!(got, ["Dyno", "Gearbox unplugged", "SAW disconnected", "Coil A open", "Coil B open", "Coil C open"]);
    let (_, own) = crate::panels::engine::readouts(Some(e), None);
    assert_eq!(own.iter().find(|r| r.label == "Ignition").map(|r| r.engine.as_str()), Some("EDIS-6"));
}

/// U7 (EDIS E4 S7): the plant follows ANY1's EDIS-6 profile in the Vehicle tab
/// ([`any1_edis6_machine`]). Hot, Start (the key to Start until the engine runs), 10 s: the
/// engine runs; the ISC duty readout follows HSO 8's duty, strictly between 0 and 100 %;
/// Fuel is above 0 with both banks fuelling three cylinders each (each bank's λ is near 1,
/// where one cylinder per pulse would read about three times leaner); Coil firings show A, B
/// and C; EGO shows two values.
#[test]
fn an_edis6_profile_runs_in_the_vehicle_tab() {
    use eec_emu::engine::EngineMode;
    let Some(mut m) = any1_edis6_machine() else { return };
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 10.0, 100_000);
    let e = m.engine().expect("the engine");
    assert_eq!(m.power().key(), KeyPosition::On, "the key came back from Start");
    assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 500.0, "running: {:?} at {:.0} rpm", e.mode(), e.state.rpm);
    let (_, own) = crate::panels::engine::readouts(Some(e), m.readings().as_ref());
    let shown = |label: &str| own.iter().find(|r| r.label == label).map(|r| r.engine.clone()).unwrap_or_else(|| panic!("no {label} readout"));
    // ISC: the readout is the plant's duty, and that follows HSO 8 over its whole cycles.
    let p = &m.cpu().unwrap().bus.periph;
    let (hz, hso8) = p.hso_edges[8].rate(p.states, DEFAULT_STATES_PER_SECOND / 20).expect("HSO 8 is pulsing");
    assert!((hz * DEFAULT_STATES_PER_SECOND as f64 - 160.0).abs() < 1.0, "ISC at 160 Hz: {}", hz * DEFAULT_STATES_PER_SECOND as f64);
    let isc: f64 = shown("ISC duty").trim_end_matches(" %").parse().unwrap();
    assert!(isc > 0.0 && isc < 100.0 && (e.out.isc_duty - hso8).abs() < 0.03, "ISC {isc} %, plant {}, HSO 8 {hso8}", e.out.isc_duty);
    // Fuel: both banks, three cylinders per pulse.
    assert_eq!(e.fuelled_cylinders(), 6);
    assert!(e.state.fuel_gps > 0.0 && !shown("Fuel").starts_with("0.00"), "{}", shown("Fuel"));
    assert_eq!(e.state.lambda.len(), 2);
    assert!(e.state.lambda.iter().all(|&l| (0.7..1.1).contains(&l)), "λ {:?}", e.state.lambda);
    let coils = shown("Coil firings");
    let names: Vec<&str> = coils.split(' ').map(|c| &c[..2]).collect();
    assert_eq!(names, ["A:", "B:", "C:"], "{coils}");
    assert!(e.ignition_status().coil_fires.iter().all(|&n| n > 0), "{coils}");
    assert_eq!(shown("EGO").split(" / ").count(), 2, "{}", shown("EGO"));
}

/// U8 (EDIS E4 S8): ANY1 declares `engine`, so its own engine runs in the Vehicle tab. ANY1 by
/// its real path, Engine, Start (the key to Start until the engine runs), 10 s: the engine
/// runs on an EDIS-6 (from the type byte, 3 PIPs per revolution), its fault switches are the
/// SAW and three coils, the module's RPM (Ra6 / 4) follows the engine's within 2 %, and the
/// SAW channel (HSO 5) is lit.
#[test]
fn any1_runs_on_its_engine_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
    m.set_inputs(|i| i.plant = Plant::Engine);
    assert_eq!(m.plant(), Plant::Engine);
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 10.0, 100_000);
    let e = m.engine().expect("the engine");
    assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 500.0, "running: {:?} at {:.0} rpm", e.mode(), e.state.rpm);
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
    assert_eq!(m.pips_per_rev(), 3.0);
    let got: Vec<String> = crate::controls::engine_switches(e).into_iter().map(|(_, label, _)| label).collect();
    assert_eq!(&got[1..], ["Gearbox unplugged", "SAW disconnected", "Coil A open", "Coil B open", "Coil C open"]);
    let r = m.readings().expect("the dashboard");
    assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
    let saw = crate::controls::hso_channel(&m, 5).expect("a ROM");
    assert!(matches!(saw.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO 5: {:?}", saw.kind);
}

/// U9 (EDIS E4 S9): ANY1 on its own engine, the 4.0 OHV, starts from the key in the UI.
/// Engine, hot (the Hot button's settings), the key to Start for 2 s and back to On: the engine
/// cranks, starts and runs by itself on the 4.0's geometry for 70 s, never below the ROM's
/// underspeed entry (300 rpm, ANY1.md §11.5, FACT); over the last 20 s it idles between the
/// underspeed exit (650 rpm) and 1500 rpm; the module's closed loop (`readings().closed_loop`)
/// comes on and holds on consecutive samples, and on every sample past the crank the
/// dashboard's closed loop is the phase's (the open-loop flag clear with every chain item
/// passing, so the strategy's mid-pass clear of R98.2 reads open in both). (On the first run the module brought its after-start idle down at 33-35 s with
/// the idle-air duty falling from 0.33 to 0.14, and the speed dipped to 619 rpm before it
/// settled at about 753.)
#[test]
fn any1_starts_from_the_key_in_the_ui() {
    use eec_emu::engine::EngineMode;
    let Some(mut m) = any1_edis6_machine() else { return };
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::For(2.0)), Origin::Ui).unwrap();
    run_sliced(&mut m, 2.5, 100_000);
    assert_eq!(m.power().key(), KeyPosition::On, "the key came back from Start");
    let e = m.engine().expect("the engine");
    assert_eq!(e.mode(), EngineMode::Run, "started in 2 s of cranking");
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], 4.0), "the 4.0 OHV");
    let (mut closed_at, mut run) = (None, 0);
    for t in 0..70 {
        run_sliced(&mut m, 1.0, 100_000);
        let e = m.engine().expect("the engine");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running at {t} s");
        let rpm = e.state.rpm;
        assert!(rpm > 300.0, "above the underspeed entry: {rpm:.0} at {t} s");
        if t >= 50 {
            assert!(rpm > 650.0 && rpm < 1500.0, "idling between 650 and 1500 rpm: {rpm:.0} at {t} s");
        }
        let closed = m.readings().expect("the dashboard").closed_loop;
        let phase = m.phase().expect("a ROM").phase;
        if matches!(phase, StartPhase::ClosedLoop | StartPhase::OpenLoop | StartPhase::WarmUp | StartPhase::AfterStart) {
            assert_eq!(closed, phase == StartPhase::ClosedLoop, "the dashboard's closed loop is the phase's at {t} s ({phase:?})");
        }
        run = if closed { run + 1 } else { 0 };
        if closed_at.is_none() && run >= 2 {
            closed_at = Some(t - 1);
        }
    }
    assert!(closed_at.is_some(), "the loop closed and stayed closed");
}

/// U9 (EDIS E4 S9): the built-in KOER routine on ANY1's own engine in the UI, the machine as its
/// host. Its result is the one `routines_any1_koer` pins on the core: both checks pass (the
/// codes a pass after the routine's goose, and the engine running).
#[test]
fn the_koer_routine_runs_on_any1_in_the_ui() {
    use eec_emu::routine::{LogKind, RunStatus};
    let Some(mut m) = any1_edis6_machine() else { return };
    m.break_on_mut().watchdog = false;
    let run = run_routine(&mut m, "koer.routine");
    let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status.clone(), run.passed, fails), (RunStatus::Finished, 2, vec![]));
    assert!(run.log.iter().any(|l| l.line == 22 && l.text == "codes pass"), "{:#?}", run.log);
    assert!(!m.inputs().sti_grounded, "the routine opened STI again");
}

/// EDIS E4 branch review: ANY1's ledger gives its own stoichiometric ratio (14.64, the
/// immediate 0x117C at 0x7ABF), so the Dashboard's Target AFR has a value in open loop (the
/// module's Lambse1 times 14.64) and a λ table offers the AFR view. Without the ratio both are
/// drawn disabled with the reason.
#[test]
fn any1_dashboard_shows_target_afr() {
    use crate::instruments::{afr_toggle, target_afr};
    let Some(mut m) = any1_edis6_machine() else { return };
    let stoich = m.ledger.as_ref().and_then(|l| l.scalar("stoich")).and_then(|s| s.value);
    assert_eq!(stoich, Some(14.64));
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: eec_emu::session::DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 4.0, 100_000);
    let r = m.readings().expect("the dashboard");
    assert!(!r.closed_loop, "open loop 4 s after the start");
    let afr = target_afr(Some(r.lambse1), stoich).expect("a ratio").expect("a reading");
    assert!((afr - r.lambse1 * 14.64).abs() < 1e-9 && (9.0..16.0).contains(&afr), "Target AFR {afr:.2} (λ {:.3})", r.lambse1);
    assert_eq!(afr_toggle(true, stoich), Some(Ok(14.64)));
    assert_eq!(afr_toggle(false, stoich), None);
    assert_eq!(target_afr(Some(r.lambse1), None), Err(crate::gates::NO_STOICH));
    assert_eq!(afr_toggle(true, None), Some(Err(crate::gates::NO_STOICH)));
}

/// The user's path to KOER on ANY1: Engine, Start (the key held until the engine runs), 6 s of
/// running, then the built-in KOER routine, polled on its grid. It ends as from a stopped
/// engine: the codes a pass (L17) and the engine still running (L18). Then the strategy
/// starts over by itself about 4.1 s after STI opens (ANY1.md section 11.14).
#[test]
fn the_koer_routine_runs_on_a_running_any1_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::routine::{self, BUILTIN, LogKind, RoutineRun, RunStatus};
    let Some(mut m) = any1_edis6_machine() else { return };
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: eec_emu::session::DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 6.0, 100_000);
    assert_eq!(m.engine().map(|e| e.mode()), Some(EngineMode::Run), "running before Run KOER");
    let text = BUILTIN.iter().find(|(f, _)| *f == "koer.routine").unwrap().1;
    let mut run = RoutineRun::new(routine::parse(text).unwrap());
    let mut clock = RoutineClock::default();
    m.poll_routine(&mut run, &mut clock);
    // The richest fuelled mixture before the goose, for the log (ANY1.md section 11.14: a
    // rich pass there is a timing coincidence, not pinned).
    let mut richest = f64::MAX;
    while run.is_running() {
        routine_step(&mut m, &mut run, &mut clock, routine_poll_states(DEFAULT_STATES_PER_SECOND));
        let e = m.engine().expect("the engine");
        if run.log.iter().all(|l| l.line < 12) && e.mode() == EngineMode::Run && e.state.mode_s > 1.0 && e.state.lambda.mean() > 0.0 {
            richest = richest.min(e.state.lambda.mean());
        }
    }
    for l in &run.log {
        eprintln!("koer.routine {:7.2}s L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    eprintln!("richest λ before the goose {richest:.3}");
    let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status.clone(), run.passed, fails), (RunStatus::Finished, 2, vec![]));
    assert!(m.engine().is_some_and(|e| e.mode() == EngineMode::Run && !e.state.stalled), "still running");
    // The strategy starts over by itself once STI is open after the test (self-test state
    // 27, 0x422B: its 8 Hz count at 0x01E2 past 0x20, then 0x44A3 resets the stack, clears
    // RAM 0x24-0x6FF at 0x2032 and enters the key-on path at 0x21E2): Putmr goes back to 0
    // about 4.1 s after STI opens, with no watchdog reset and no power cycle.
    let putmr = |m: &Machine| m.cpu().unwrap().bus.peek16(0x0140);
    let (opened, cycles) = (m.cpu().unwrap().states, m.power().power_cycles());
    let mut last = putmr(&m);
    let mut restart = None;
    while restart.is_none() && m.cpu().unwrap().states < opened + 6 * DEFAULT_STATES_PER_SECOND {
        assert_eq!(m.run(10_000, u64::MAX, || false).stop, None);
        let now = putmr(&m);
        if now < last {
            restart = Some((m.cpu().unwrap().states - opened) as f64 / DEFAULT_STATES_PER_SECOND as f64);
        }
        last = now;
    }
    let after = restart.expect("the strategy starts over after STI opens");
    assert!((4.0..4.3).contains(&after), "{after:.3} s after STI opened");
    assert_eq!((m.cpu().unwrap().stats.watchdog_resets, m.power().power_cycles()), (0, cycles));
    assert!(m.power().module_on());
    // The restarted strategy fuels as at a start while the engine still turns at idle: its
    // phase goes through Crank with the engine above 600 rpm. Whether the engine then dies
    // or catches is the plant's rich limit (INFERENCE): on this timing it dies.
    let mut crank_rpm = 0.0f64;
    for _ in 0..20 {
        assert_eq!(m.run(100_000, u64::MAX, || false).stop, None);
        let e = m.engine().unwrap();
        if m.phase().unwrap().phase == StartPhase::Crank {
            crank_rpm = crank_rpm.max(e.state.rpm);
        }
    }
    assert!(crank_rpm > 600.0, "Crank at {crank_rpm:.0} rpm");
    eprintln!("restart {after:.3} s after STI opened; Crank at up to {crank_rpm:.0} rpm");
}

/// A routine polled on its grid ([`RoutineClock`]) runs the same whatever the runs between
/// polls: ANY1 started from the key, then STI grounded, a wait on the module's idle-up, a
/// throttle blip and STI open, in runs of 20,000, 33,333 and 100,000 states. Polled where a
/// run happened to stop, a step moved by up to a run and the engine and module went on
/// differently (the KOER routine's engine stopped in the UI's frames and ran on in 20 ms
/// runs).
#[test]
fn a_routine_runs_the_same_in_any_slice() {
    use eec_emu::routine::{self, RoutineRun};
    let text = "start\nwait 2\nsti ground\nwait until rpm >= 1350 timeout 30\nwait 0.37\nthrottle 20\nwait 0.31\nthrottle 0\nwait 1\nsti open\nwait 0.5\n";
    let end = |slice: u64| {
        let mut m = any1_edis6_machine()?;
        m.break_on_mut().watchdog = false;
        let mut run = RoutineRun::new(routine::parse(text).unwrap());
        let mut clock = RoutineClock::default();
        m.poll_routine(&mut run, &mut clock);
        while run.is_running() {
            routine_step(&mut m, &mut run, &mut clock, slice);
        }
        assert_eq!((run.status.clone(), run.failed), (eec_emu::routine::RunStatus::Finished, 0), "{:#?}", run.log);
        let c = m.cpu().unwrap();
        let e = m.engine().unwrap();
        Some((c.states, c.pc, c.bus.mem[..0x1000].to_vec(), e.state.rpm.to_bits(), run.log.iter().map(|l| l.t.to_bits()).collect::<Vec<_>>()))
    };
    let Some(a) = end(100_000) else { return };
    assert_eq!(end(20_000).unwrap(), a, "20,000-state runs");
    assert_eq!(end(33_333).unwrap(), a, "33,333-state runs");
}

/// The tachometer's red zone is the strategy's rev limit where its ledger gives one: ANY1's
/// half-fuel PIP period (0xC316 = 1602 counts of 2.4 µs, 3.845 ms) at its 3 PIPs per
/// revolution, 5202 rpm (FACT, ANY1.md section 11.3). A9L's ledger gives none: 6000.
#[test]
fn the_tachometer_red_zone_is_the_strategys_rev_limit() {
    use crate::instruments::{DashValues, TACH_RED, dash_gauges};
    let Some(m) = any1_edis6_machine() else { return };
    let r = m.rev_limit_rpm().expect("ANY1's rev limit");
    assert!((r - 5202.0).abs() < 1.0, "{r:.1}");
    let v = |red_rpm| DashValues { rpm: None, mph: None, ect: None, vbat: None, afr: None, spark: None, spark_readout: String::new(), load: None, isc: None, red_rpm, map_kpa: None, charged: false, stoich: None };
    assert_eq!(dash_gauges(&v(Some(r)), 300.0, 150.0).0.red_from, Some(r));
    assert_eq!(dash_gauges(&v(None), 300.0, 150.0).0.red_from, Some(TACH_RED));
    let Some(a) = a9l() else { return };
    assert_eq!(a.rev_limit_rpm(), None);
}

/// The grid: the first poll is due at once, then one every 20 ms of states; a run is cut at
/// the next point; a late poll moves to the next point after it; a clock that went back
/// starts again.
#[test]
fn the_routine_clock_keeps_its_grid() {
    let mut c = RoutineClock::default();
    assert_eq!(c.slice(1000, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
    assert_eq!(c.due(1000), Some(1000));
    assert_eq!(c.slice(1000, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
    assert_eq!(c.slice(61_000, 1_000_000), 40_000);
    assert_eq!(c.slice(61_000, 7), 7);
    assert_eq!(c.due(100_999), None);
    assert_eq!(c.due(101_003), Some(101_000), "the grid point, not the instant");
    assert_eq!(c.slice(101_003, 1_000_000), 99_997, "the grid, not the late poll");
    assert_eq!(c.due(450_000), Some(401_000), "late: the last point reached, and the next is after it");
    assert_eq!(c.slice(450_000, 1_000_000), 51_000);
    assert_eq!(c.due(5), Some(5), "a reset");
    assert_eq!(c.slice(5, 1_000_000), routine_poll_states(DEFAULT_STATES_PER_SECOND));
}

/// F14 in the UI: KIP0, LAG0, M3Y and RAT1, whose axes differ from ANY1.bin's, open with no
/// definition (their tables read raw), and the card's Definition row is off with "No
/// definition for this ROM"; GUM0, whose axes are ANY1.bin's, has the definition and a tick.
/// The Copy bundle follows: GUM0's names the ledger's entry at 0xD0EE, the four's do not.
#[test]
fn a_differing_member_shows_no_definition() {
    for catch in ["KIP0", "LAG0", "M3Y", "RAT1", "GUM0"] {
        let Some(rom) = member_rom("58665f2f", catch) else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside, "{catch}");
        let rows = crate::gates::identity_rows(&m);
        assert_eq!(rows[4].label, "Definition");
        // The Copy bundle at a spark table the ledger defines (0xD0EE), before any run.
        let copy = m.lookup_details(LookupKind::Table, 0xD0EE);
        if catch == "GUM0" {
            assert!(m.definition.is_some() && !m.definition_withheld);
            assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::gates::HAS, ""));
            assert!(copy.unwrap().contains("- Ledger entry: table.spark_lom_sea,"));
        } else {
            assert!(m.definition.is_none() && m.definition_withheld, "{catch}");
            assert_eq!((rows[4].value.as_str(), rows[4].note.as_str()), (crate::theme::NO_VALUE, crate::gates::NO_DEFINITION_FOR_ROM), "{catch}");
            let e = copy.expect_err(catch);
            assert!(e.ends_with("the ledger's definition is withheld from this image"), "{catch}: {e}");
        }
        // The other capabilities are the ledger's: Key cycle ticked.
        assert_eq!((rows[7].label, rows[7].value.as_str()), ("Key cycle", crate::gates::HAS), "{catch}");
    }
}

/// The scene of shots 64-67: ANY1 in Manual with the PIP control at 1500 rpm and the A/D
/// inputs of run `lookups_1500` (MAF 0x180, ECT 0x100, ACT 0x180), 10 s. The PIP generator
/// runs at 3 PIPs per revolution (75 Hz); the load-management spark table at sea level is
/// looked up with its 10 columns and confirmed; a defined curve has a live input; SAW, INJ1
/// and INJ2 switch on their HSO channels.
#[test]
fn any1_manual_pip_drives_its_tables_and_hso_channels() {
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    // Manual before the load, so the bench's KOEO presets (S4) never apply.
    m.set_inputs(|i| i.plant = Plant::None);
    m.load(rom).unwrap();
    m.break_on_mut().watchdog = false;
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 1500.0;
    });
    for (ch, v) in [(6, 0x180), (8, 0x100), (9, 0x180)] {
        m.set_ad(ch, v);
    }
    run_sliced(&mut m, 10.0, 100_000);
    let p = &m.cpu().unwrap().bus.periph;
    let pip = crate::controls::Activity::of(&p.hsi_edges[0], p.states, p.states_per_second).rate.expect("the PIP generator").0;
    assert!((pip - 75.0).abs() < 1.0, "{pip} Hz");
    let d = m.definition.as_ref().unwrap();
    let t = d.table_at(0xD0EE).expect("table 0xD0EE");
    assert_eq!(t.name, "Load-management spark, sea level");
    let hit = m.cursor().get(0xD0EE).expect("0xD0EE looked up");
    assert_eq!(hit.ncols, 10);
    assert_eq!(eec_emu::tables::confirmed(t, m.cursor()), Some(true), "{hit:?}");
    assert!(d.functions.iter().any(|f| m.cursor().get_fn(f.addr).is_some()), "a defined curve is read");
    for ch in [5, 6, 7] {
        let a = crate::controls::Activity::of(&p.hso_edges[ch], p.states, p.states_per_second);
        assert!(a.rate.is_some(), "{} switches: {a:?}", &m.labels.hso[ch]);
    }
}

/// The scene of shots 81-82: ANY1 in Manual with the PIP control at 2000 rpm (it converts at
/// `pips_per_rev()`, 3) and the A/D inputs of run `closed_loop` (ECT 0x8C counts, a hot start;
/// A/C low as in the run). Manual drives no IDM wave; ANY1 closes the loop without one (FACT,
/// a session run with and without IDM at 300 Hz: open at 20 s, closed at 20.5 s in both).
/// Every A/D channel is set, since the bench's KOEO presets stay on the sliders.
fn any1_closed_loop_scene(m: &mut Machine) {
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 2000.0;
        i.pins[4] = false;
    });
    for ch in 0..16 {
        m.set_ad(ch, 0x200);
    }
    for (ch, v) in [(3, 0x100), (4, 0x20), (6, 0xA0), (7, 0xC0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 0x20), (12, 0x60)] {
        m.set_ad(ch, v);
    }
}

/// U6 (EDIS E4 S5): ANY1's dashboard in the UI. After 20 s in the closed-loop scene the
/// module is still in open loop (its open-loop flag R98.2 set), and by 25 s it is closed: the
/// readings follow the inverted flag. RPM is the module's Ra6 / 4 (1998 ± 4). The profile maps
/// no `fuel_in_sync`, so `reading_role` is false for it (the Sequential lamps draw disabled)
/// and true for every other lamp's role.
#[test]
fn any1_readings_in_the_ui() {
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::None);
    m.load(rom).unwrap();
    m.break_on_mut().watchdog = false;
    any1_closed_loop_scene(&mut m);
    assert_eq!(m.pips_per_rev(), 3.0);
    run_sliced(&mut m, 20.0, 100_000);
    let r98 = |m: &Machine| m.cpu().unwrap().bus.peek8(0x0098);
    let open = m.readings().expect("the dashboard");
    assert_eq!((r98(&m) & 4, open.closed_loop), (4, false), "20 s");
    run_sliced(&mut m, 5.0, 100_000);
    let r = m.readings().expect("the dashboard");
    assert_eq!((r98(&m) & 4, r.closed_loop), (0, true), "25 s");
    assert!((r.rpm - 1998.0).abs() <= 4.0, "{} rpm", r.rpm);
    assert!(!r.fuel_in_sync);
    assert!(!m.reading_role("fuel_in_sync"));
    for (label, role, ..) in crate::panels::engine::ECU_LAMPS {
        assert_eq!(m.reading_role(role), role != "fuel_in_sync", "{label}");
    }
}

/// U5 (EDIS E4 S4): ANY1 declares `bench`, so it opens on the Bench like A9L. The bench holds
/// A/C (HSI 4) low and drives the IDM heartbeat on HSI 7 at 2 kHz; both are the bench's lines,
/// shown as driven by it (indicators, not switches), and a switch the user sets on either
/// changes nothing. Manual gives both back, the heartbeat stopped.
#[test]
fn any1_bench_drives_idm_and_holds_ac_low() {
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!((m.gate(Control::VehicleBench), m.plant()), (Ok(()), Plant::Bench));
    assert_eq!((m.ad_values[6], m.ad_values[7], m.ad_values[10]), (16, 176, 256), "the bench's KOEO presets");
    m.break_on_mut().watchdog = false;
    m.set_inputs(|i| {
        i.pins[4] = true;
        i.pins[7] = true;
    });
    run_sliced(&mut m, 1.0, 100_000);
    assert_eq!((m.hsi_driver(4), m.hsi_driver(7)), (Some(Driver::Bench), Some(Driver::Bench)));
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_pins() >> 4 & 1, 0, "A/C held low");
    let (hz, _) = crate::controls::Activity::of(&p.hsi_edges[7], p.states, p.states_per_second).rate.expect("IDM toggles");
    assert!((hz - 2000.0).abs() < 20.0, "IDM at {hz} Hz");
    for i in [4, 7] {
        let c = crate::controls::hsi_pin(&m, i, false);
        assert!(matches!(c.kind, crate::controls::Kind::Pulse(_)), "HSI {i}: an indicator, {:?}", c.kind);
    }
    // Manual: the user's switches again, and no heartbeat.
    m.set_inputs(|i| i.plant = Plant::None);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!((m.hsi_driver(4), m.hsi_driver(7), p.hsi_square_wave(7)), (None, None, 0));
    assert_eq!(p.hsi_pins() >> 4 & 1, 1, "the user's A/C switch");
}

/// VET1 opens through the ledger beside it with every capability ANY1 has: every gate is
/// open, the identity card ticks each one, and its pins carry its names: six injectors on
/// HSO 0-5, the SAW on HSO 8, the STO on LSO 5, and the DUCE channels ISC, EVR, CANP and TCC.
/// Its STI is an A/D line (ad11, EGO1's channel): the switch holds the channel at its grounded
/// counts, and no HSI pin is pulled.
#[test]
fn vet1_opens_with_every_capability() {
    use eec_emu::ledger::Capability;
    let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    let p = m.profile().unwrap();
    assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    // Every control but EEC-V's (PATS, HLOS).
    for c in Control::ALL.into_iter().filter(|c| !c.eec_v()) {
        assert_eq!(m.gate(c), Ok(()), "{c:?}");
    }
    let rows = crate::gates::identity_rows(&m);
    for r in &rows[4..] {
        let want = if matches!(r.label, "DCL" | "PATS" | "OBD" | "HLOS" | "Scan") { crate::theme::NO_VALUE } else { crate::gates::HAS };
        assert_eq!(r.value, want, "{}", r.label);
    }
    let l = m.labels.clone();
    assert_eq!(&*l.name, "VET1");
    assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
    assert_eq!(l.hsi, ["PIP", "HSI1", "BP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
    assert_eq!(l.lso, ["TAD", "SS 3-4", "LSO2", "LSO3", "TAB", "STO", "WAC", "FP"]);
    assert_eq!(l.hso.iter().take(9).collect::<Vec<_>>(), ["INJ1", "INJ2", "INJ3", "INJ4", "INJ5", "INJ6", "HSO6", "HSO7", "SAW"]);
    assert_eq!(l.dco, ["ISC", "EVR", "CANP", "DCO3", "TCC", "DCO5", "DCO6", "DCO7"]);
    assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
    m.break_on_mut().watchdog = false;
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 0.5, 100_000);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
    assert_eq!(p.hsi_pins() & 0x08, 0x08, "HSI 3 is not pulled");
    m.set_inputs(|i| i.sti_grounded = false);
    run_sliced(&mut m, 0.1, 100_000);
    assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
}

/// VET1 on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
/// then on until the module closes the loop (about 20 s) and 40 s past it, never below
/// 650 rpm: it runs on an EDIS-6 at 3 PIPs per revolution with all six injectors pulsing on
/// HSO 0-5 and the SAW on HSO 8, synced on the camshaft signal, the module's RPM within 2 % of
/// the engine's, the ISC readout the DUCE channel 0 duty and the State pane's DUCE row
/// showing it (`engine_vet1::vet1_hot_key_start_idles` runs the same start for 60 s).
#[test]
fn vet1_runs_on_its_engine_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    use eec_emu::ledger::Pin;
    let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Engine);
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let mut t = 0.0;
    while !m.readings().is_some_and(|r| r.closed_loop) {
        run_sliced(&mut m, 0.25, 100_000);
        t += 0.25;
        assert!(t <= 30.0, "the loop closes within 30 s");
    }
    for i in 0..160 {
        run_sliced(&mut m, 0.25, 100_000);
        let e = m.engine().expect("the engine");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 650.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
    }
    let e = m.engine().expect("the engine");
    assert!(m.readings().is_some_and(|r| r.closed_loop && r.synced), "closed loop, synced");
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
    assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (3.0, 6));
    for ch in [0, 1, 2, 3, 4, 5, 8] {
        let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
        assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
    }
    let r = m.readings().expect("the dashboard");
    assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
    let v = m.periph_view().expect("a ROM");
    let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
    assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
    let (_, own) = crate::panels::engine::readouts(Some(e), Some(&r));
    let isc: f64 = own.iter().find(|r| r.label == "ISC duty").map(|r| r.engine.trim_end_matches(" %").parse().unwrap()).expect("ISC duty");
    assert!((isc / 100.0 - e.out.isc_duty).abs() < 0.01, "ISC readout {isc} %");
}

/// The built-in KOEO routine passes on VET1 with the Bench: STI through the switch (ad11 held
/// at 480 counts), A/C low, the IDM heartbeat, the pump monitor on ad4 following the pump:
/// 111, separator, 111 from LSO 5.
#[test]
fn the_koeo_routine_passes_on_vet1_in_the_ui() {
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = member_rom("50a1cbf8", "VET1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    run_sliced(&mut m, 3.0, 800_000);
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
}

/// U5: the built-in KOEO routine (`expect codes pass`) on ANY1 with the Bench, the machine as
/// its host at test speed: it passes, 111 then 111 after the separator, from HSO 9.
#[test]
fn the_koeo_routine_passes_on_any1_in_the_ui() {
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    run_sliced(&mut m, 3.0, 800_000);
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
    assert!(run.log.iter().any(|l| l.text == "codes pass"));
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
}

/// Opening ANY1 over A9L with the Bench still selected (File > Open reuses one machine): the
/// bench is ANY1's, not A9L's. It holds A/C low and drives the IDM heartbeat at 2 kHz, its
/// KOEO presets are set, and the KOEO routine passes.
#[test]
fn any1_opened_over_a9l_on_the_bench_gets_its_own_bench() {
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(mut m) = a9l() else { return };
    assert_eq!(m.plant(), Plant::Bench);
    let Some(rom) = member_rom("58665f2f", "ANY1") else { return };
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    assert_eq!(m.owned_hsi(), 0x90, "ANY1's rest-low A/C and IDM heartbeat");
    assert_eq!((m.ad_values[6], m.ad_values[7], m.ad_values[10]), (16, 176, 256), "ANY1's KOEO presets");
    m.break_on_mut().watchdog = false;
    run_sliced(&mut m, 1.0, 100_000);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.hsi_pins() >> 4 & 1, 0, "A/C held low");
    let (hz, _) = crate::controls::Activity::of(&p.hsi_edges[7], p.states, p.states_per_second).rate.expect("IDM toggles");
    assert!((hz - 2000.0).abs() < 20.0, "IDM at {hz} Hz");
    run_sliced(&mut m, 2.0, 800_000);
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
}

/// The reverse: A9L opened over ANY1 on the Bench gets A9L's bench. HSI 4 and 7 are the
/// user's again, no IDM heartbeat runs, A9L's KOEO presets are set and its KOEO passes.
#[test]
fn a9l_opened_over_any1_on_the_bench_gets_its_own_bench() {
    use eec_emu::routine::RunStatus;
    let Some(any1) = member_rom("58665f2f", "ANY1") else { return };
    let Some(a9l_rom) = a9l().and_then(Machine::into_rom) else { return };
    let mut m = crate::test_library::machine();
    m.load(any1).unwrap();
    assert_eq!((m.plant(), m.owned_hsi()), (Plant::Bench, 0x90));
    m.load(a9l_rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    assert_eq!(m.owned_hsi(), 0, "A9L's bench owns no HSI line");
    assert_eq!((m.hsi_driver(4), m.hsi_driver(7)), (None, None));
    let want: Vec<_> = m.profile().unwrap().bench.as_ref().unwrap().koeo_ad.clone();
    for (input, v) in want {
        let eec_emu::ledger::AnalogIn::Ad(ch) = input else { panic!("A9L's KOEO presets are A/D channels") };
        assert_eq!(m.ad_values[ch], v, "A9L's KOEO preset on A/D {ch}");
    }
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(7), 0, "no IDM heartbeat");
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.failed), (RunStatus::Finished, 0));
    assert_eq!(m.cpu().unwrap().bus.periph.hsi_square_wave(7), 0, "no IDM heartbeat");
}

/// T4J1 opens through the ledger beside it with every capability ANY1 has: every gate is
/// open, the identity card ticks each one but DCL, and its pins carry its names: six
/// injectors on HSO 0-5, fans on HSO 6 and 7, the SAW on HSO 8, KI on HSI 1, the STO on LSO 5
/// and the DUCE channels ISC, EVR, CANP and HEDF. Its STI is an A/D line (ad11, EGO1's
/// channel): the switch holds the channel at its grounded counts, and no HSI pin is pulled.
#[test]
fn t4j1_opens_with_every_capability() {
    use eec_emu::ledger::Capability;
    let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    let p = m.profile().unwrap();
    assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    // Every control but EEC-V's (PATS, HLOS).
    for c in Control::ALL.into_iter().filter(|c| !c.eec_v()) {
        assert_eq!(m.gate(c), Ok(()), "{c:?}");
    }
    let rows = crate::gates::identity_rows(&m);
    for r in &rows[4..] {
        let want = if matches!(r.label, "DCL" | "PATS" | "OBD" | "HLOS" | "Scan") { crate::theme::NO_VALUE } else { crate::gates::HAS };
        assert_eq!(r.value, want, "{}", r.label);
    }
    let l = m.labels.clone();
    assert_eq!(&*l.name, "T4J1");
    assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "EGO2", "AD5", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
    assert_eq!(l.hsi, ["PIP", "KI", "BP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
    assert_eq!(l.lso, ["LSO0", "LSO1", "LSO2", "LSO3", "SBS", "STO", "LSO6", "FP"]);
    assert_eq!(l.hso.iter().take(9).collect::<Vec<_>>(), ["INJ1", "INJ2", "INJ3", "INJ4", "INJ5", "INJ6", "EDF", "FAN2", "SAW"]);
    assert_eq!(l.dco, ["ISC", "EVR", "CANP", "HEDF", "DCO4", "DCO5", "DCO6", "DCO7"]);
    assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
    m.break_on_mut().watchdog = false;
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 0.5, 100_000);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
    m.set_inputs(|i| i.sti_grounded = false);
    run_sliced(&mut m, 0.1, 100_000);
    assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
}

/// T4J1 on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
/// then on until the module closes the loop and 40 s past it, never below 650 rpm: it runs on
/// an EDIS-6 at 3 PIPs per revolution (no selector: the SAW output alone gives EDIS) with all
/// six injectors pulsing on HSO 0-5 and the SAW on HSO 8, synced on the camshaft signal, with
/// no stored code, the module's RPM within 2 % of the engine's and the ISC readout the DUCE
/// channel 0 duty (`engine_t4j1::t4j1_hot_key_start_idles` runs the same start for 60 s).
#[test]
fn t4j1_runs_on_its_engine_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    use eec_emu::ledger::Pin;
    let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Engine);
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let mut t = 0.0;
    while !m.readings().is_some_and(|r| r.closed_loop) {
        run_sliced(&mut m, 0.25, 100_000);
        t += 0.25;
        assert!(t <= 30.0, "the loop closes within 30 s");
    }
    for i in 0..160 {
        run_sliced(&mut m, 0.25, 100_000);
        let e = m.engine().expect("the engine");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 650.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
    }
    let e = m.engine().expect("the engine");
    assert!(m.readings().is_some_and(|r| r.synced), "synced");
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
    assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (3.0, 6));
    for ch in [0, 1, 2, 3, 4, 5, 8] {
        let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
        assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
    }
    let b = &m.cpu().unwrap().bus;
    assert!((0..11u16).all(|i| b.peek8(0x07E7 + i) == 0), "no stored code");
    let r = m.readings().expect("the dashboard");
    assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
    let v = m.periph_view().expect("a ROM");
    let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
    assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
}

/// The built-in KOEO routine passes on T4J1 with the Bench: STI through the switch (ad11 held
/// at 480 counts), A/C low, the EDIS key-on IDM pulse, BP, OCC following the six outputs (two
/// on HSO pins) and the pump monitor on ad4: 111, separator, 111 from LSO 5.
#[test]
fn the_koeo_routine_passes_on_t4j1_in_the_ui() {
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    run_sliced(&mut m, 3.0, 800_000);
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
}

/// ANTI opens through the ledger beside it with every capability ANY1 has: every gate is
/// open, the identity card ticks each one but DCL, and its pins carry its names: four
/// injectors on HSO 0-3, the wastegate valve on HSO 6, the SAW on HSO 8, MAP on HSI 2, the STO
/// on LSO 5 and the DUCE channels ISC, EVR and CANP. Its STI is an A/D line (ad11, the EGO
/// channel): the switch holds the channel at its grounded counts, and no HSI pin is pulled.
#[test]
fn anti_opens_with_every_capability() {
    use eec_emu::ledger::Capability;
    let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    let p = m.profile().unwrap();
    assert_eq!(p.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    // Every control but EEC-V's (PATS, HLOS).
    for c in Control::ALL.into_iter().filter(|c| !c.eec_v()) {
        assert_eq!(m.gate(c), Ok(()), "{c:?}");
    }
    let rows = crate::gates::identity_rows(&m);
    for r in &rows[4..] {
        let want = if matches!(r.label, "DCL" | "PATS" | "OBD" | "HLOS" | "Scan") { crate::theme::NO_VALUE } else { crate::gates::HAS };
        assert_eq!(r.value, want, "{}", r.label);
    }
    assert_eq!(m.pips_per_rev(), 2.0);
    let l = m.labels.clone();
    assert_eq!(&*l.name, "ANTI");
    assert_eq!(l.ad, ["AD0", "VCAL", "VPWR", "OCC", "FPM", "AD5", "MAF", "TP", "ECT", "ACT", "ADA", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
    assert_eq!(l.hsi, ["PIP", "KI", "MAP", "HSI3", "A/C", "VSS", "CID", "IDM"]);
    assert_eq!(l.lso, ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "STO", "LSO6", "FP"]);
    assert_eq!(l.hso.iter().take(9).collect::<Vec<_>>(), ["INJ1", "INJ2", "INJ3", "INJ4", "HSO4", "HSO5", "WGCV", "HSO7", "SAW"]);
    assert_eq!(l.dco, ["ISC", "EVR", "CANP", "DCO3", "DCO4", "DCO5", "DCO6", "DCO7"]);
    assert_eq!((m.sti_pin(), m.sti_ad(), m.sti_level_pin()), (None, Some((11, 480)), None));
    m.break_on_mut().watchdog = false;
    m.set_inputs(|i| i.sti_grounded = true);
    run_sliced(&mut m, 0.5, 100_000);
    let p = &m.cpu().unwrap().bus.periph;
    assert_eq!(p.ad_hold, Some((11, 480)), "the switch holds ad11 at its grounded counts");
    m.set_inputs(|i| i.sti_grounded = false);
    run_sliced(&mut m, 0.1, 100_000);
    assert_eq!(m.cpu().unwrap().bus.periph.ad_hold, None);
}

/// ANTI on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs,
/// then on until the module closes the loop and 40 s past it, never below 780 rpm: it runs on
/// an EDIS-4 at 2 PIPs per revolution (the type byte 0xCF36 from 4) with all four injectors
/// pulsing on HSO 0-3 and the SAW on HSO 8, synced on the camshaft signal, with no stored
/// code, the module's RPM within 2 % of the engine's and the ISC readout the DUCE channel 0
/// duty (`engine_anti::anti_hot_key_start_idles` runs the same start for 60 s).
#[test]
fn anti_runs_on_its_engine_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    use eec_emu::ledger::Pin;
    let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Engine);
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let mut t = 0.0;
    while !m.readings().is_some_and(|r| r.closed_loop) {
        run_sliced(&mut m, 0.25, 100_000);
        t += 0.25;
        assert!(t <= 40.0, "the loop closes within 40 s");
    }
    for i in 0..160 {
        run_sliced(&mut m, 0.25, 100_000);
        let e = m.engine().expect("the engine");
        assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 780.0, "running {:.2} s past the loop closing: {:?} at {:.0} rpm", i as f64 * 0.25, e.mode(), e.state.rpm);
    }
    let e = m.engine().expect("the engine");
    assert!(m.readings().is_some_and(|r| r.synced), "synced");
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis4));
    assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (2.0, 4));
    for ch in [0, 1, 2, 3, 8] {
        let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
        assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
    }
    let b = &m.cpu().unwrap().bus;
    assert!((0..11u16).all(|i| b.peek8(0x0758 + i) == 0), "no stored code");
    let r = m.readings().expect("the dashboard");
    assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "module {} rpm, engine {:.0}", r.rpm, e.state.rpm);
    let v = m.periph_view().expect("a ROM");
    let duce = Pin::duce_duty(&m.cpu().unwrap().bus, 0);
    assert!(duce > 0.05 && duce < 0.95 && v.duce[0] == duce && (e.out.isc_duty - duce).abs() < 0.03, "ISC {duce}, plant {}", e.out.isc_duty);
}

/// The built-in KOEO routine passes on ANTI with the Bench: STI through the switch (ad11 held
/// at 480 counts), A/C low, the EDIS key-on IDM pulse, MAP and OCC following the three
/// outputs (one an HSO pin, one a DUCE channel): 111, separator, 111 from LSO 5.
#[test]
fn the_koeo_routine_passes_on_anti_in_the_ui() {
    use eec_emu::routine::RunStatus;
    use eec_emu::sto::PulseClass;
    let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
    let mut m = crate::test_library::machine();
    m.load(rom).unwrap();
    assert_eq!(m.plant(), Plant::Bench);
    run_sliced(&mut m, 3.0, 800_000);
    let run = run_routine(&mut m, "koeo.routine");
    assert_eq!((run.status.clone(), run.passed, run.failed), (RunStatus::Finished, 1, 0));
    let blocks = m.sto_blocks().to_vec();
    assert_eq!(codes(&blocks, PulseClass::Fast).last(), Some(&vec![111, 10, 111]), "{blocks:?}");
}

/// The PIP control's rate: the engine profile's (A9L 4); else half the ledger's cylinders
/// (ANY1, T4J1 and VET1 3, ANTI 2); else 4 (no ledger). For ANY1 the image's own PIP count
/// per engine cycle equals its cylinders.
#[test]
fn pips_per_rev_follows_the_ledger() {
    for (folder, catch, want) in [("58665f2f", "ANY1", 3.0), ("CZAW0-e708e5b1", "T4J1", 3.0), ("50a1cbf8", "VET1", 3.0), ("GHAJ0", "ANTI", 2.0), ("GUFB", "A9L", 4.0)] {
        let Some(rom) = member_rom(folder, catch) else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        assert_eq!(m.pips_per_rev(), want, "{catch}");
        if catch == "ANY1" {
            let l = m.ledger.clone().unwrap();
            let pipsc = l.scalar("pipsc").and_then(|s| s.addr).expect("scalar.pipsc");
            let cylinders: u8 = l.description.feature("cylinders").and_then(|f| f.v.as_deref()).unwrap().parse().unwrap();
            assert_eq!(m.cpu().unwrap().bus.peek8(pipsc), cylinders);
            assert_eq!(cylinders as f64 / 2.0, want);
        }
    }
    assert_eq!(machine(spin_rom()).pips_per_rev(), eec_emu::session::default_pips_per_rev() as f64);
}

/// With the library and an index, a copy of A9L in a folder of its own gets an extends
/// ledger written beside it: the library's profile, the state Written, an index line; the next
/// open reads it beside the ROM.
#[test]
fn open_writes_extends_beside_a_temp_copy() {
    let dir = temp_dir("extends");
    let rom = a9l_copy(&dir);
    let index = dir.join("index");
    let mut m = crate::test_library::machine();
    m.set_index(Some(&index));
    m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Written);
    let file = dir.join("A9L.ledger.toml");
    assert_eq!(m.found.path.as_deref(), Some(file.as_path()));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("extends = \"v3-2c550ab8f545f046\""), "{text}");
    assert!(!dir.join("A9L.code.sig").exists(), "an extends ledger has no signature of its own");
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()), "the library's profile");
    assert_eq!(&*m.labels.name, "A9L");
    let lines = std::fs::read_to_string(&index).unwrap();
    assert!(lines.lines().any(|l| l.starts_with("beside\textends\tv3-2c550ab8f545f046\t") && l.ends_with("A9L.ledger.toml")), "{lines}");
    m.load(Rom::from_path(rom).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside, "read beside it the next time");
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
    let _ = std::fs::remove_dir_all(dir);
}

/// With no library and an empty index, a copy of A9L gets a base ledger and its code
/// signature beside it: its strategy is named by its key, it declares no capability, and the
/// index records it as a ledger (a parent for later copies).
#[test]
fn open_writes_base_with_no_library() {
    let dir = temp_dir("base");
    let rom = a9l_copy(&dir);
    let index = dir.join("index");
    let mut m = Machine::default();
    m.set_index(Some(&index));
    m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Written);
    assert!(dir.join("A9L.ledger.toml").is_file() && dir.join("A9L.code.sig").is_file());
    assert_eq!(m.strategy.as_ref().map(|s| s.as_ref().short_name().to_string()).as_deref(), Some("2c550ab8"));
    for c in Control::ALL {
        assert_eq!(m.gate(c), Err(crate::gates::tooltip(c.capability())), "{c:?}");
    }
    let lines = std::fs::read_to_string(&index).unwrap();
    assert!(lines.lines().any(|l| l.starts_with("beside\tledger\tv3-2c550ab8f545f046\t")), "{lines}");
    // A second copy elsewhere extends it through the index.
    let other = temp_dir("base-2");
    let rom2 = a9l_copy(&other);
    m.set_index(Some(&index));
    m.load(Rom::from_path(rom2).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Written);
    assert!(std::fs::read_to_string(other.join("A9L.ledger.toml")).unwrap().contains("extends = \"v3-2c550ab8f545f046\""));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(other);
}

/// An EEC-V image copied to a folder of its own (EEC-V V3c): with the library, an extends file of
/// the ledger of its key is written; with none, a base ledger and its code signature. Either is
/// read back beside the ROM, and the index records it.
#[test]
fn open_writes_ledger_files_for_an_eecv_copy() {
    let from = corpus().join("NGIC9/roms/12AF_NGIC9A5.256k.bin");
    for (tag, with_library) in [("eecv-lib", true), ("eecv-base", false)] {
        let dir = temp_dir(tag);
        let rom = dir.join("NGIC9A5.bin");
        std::fs::copy(&from, &rom).unwrap();
        let index = dir.join("index");
        let mut m = if with_library { crate::test_library::machine() } else { Machine::default() };
        m.set_index(Some(&index));
        m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Written, "{tag}");
        assert!(matches!(m.found.located, Located::Beside { .. }), "{tag}");
        let text = std::fs::read_to_string(dir.join("NGIC9A5.ledger.toml")).unwrap();
        let ngic9 = crate::test_library::library().ledgers.iter().find(|l| l.strategy == "NGIC9").unwrap().key.to_string();
        assert_eq!(text.contains(&format!("extends = \"{ngic9}\"")), with_library, "{tag}: {text}");
        assert_eq!(dir.join("NGIC9A5.code.sig").is_file(), !with_library, "{tag}");
        let want = if with_library { format!("beside\textends\t{ngic9}\t") } else { format!("beside\tledger\t{ngic9}\t") };
        assert!(std::fs::read_to_string(&index).unwrap().lines().any(|l| l.starts_with(&want)), "{tag}");
        assert!(crate::gates::identity_rows(&m)[0].value != crate::theme::NO_VALUE, "{tag}");
        m.load(Rom::from_path(rom).unwrap()).unwrap();
        assert_eq!(m.found.state, LedgerState::Beside, "{tag}: read back");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A folder that cannot be written: the ledger is made in memory for the session (the
/// library's profile through an extends ledger), nothing is written, and the state names the
/// folder (the app toasts it once).
#[test]
fn read_only_folder_keeps_the_ledger_in_memory() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = temp_dir("read-only");
    let rom = a9l_copy(&dir);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let index = temp_dir("read-only-index").join("index");
    let mut m = crate::test_library::machine();
    m.set_index(Some(&index));
    let loaded = m.load(Rom::from_path(rom).unwrap());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    loaded.unwrap();
    assert_eq!(m.found.state, LedgerState::Memory);
    assert_eq!(m.found.path.as_deref(), Some(dir.as_path()));
    assert_eq!(m.strategy.as_ref().map(|s| s.as_ref().origin()), Some(eec_emu::ledger::Origin::Memory));
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()), "the library's profile");
    assert!(std::fs::read_dir(&dir).unwrap().count() == 1, "nothing written");
    let _ = std::fs::remove_dir_all(dir);
}

/// A shared `ledger.toml` of another strategy beside the ROM is marked and not used: the
/// library's strategy is, and with an index an extends ledger is written beside the ROM (the
/// mark stays for that open). The image's own file of another strategy stops the lookup:
/// nothing is used or written. An extends file whose parent the app does not hold is an
/// orphan (identity, no profile).
#[test]
fn mismatch_and_orphan_states() {
    let stub = corpus().join("d444a58c/ledger.toml");
    // Shared file, no index: the library's strategy, nothing written.
    let dir = temp_dir("mismatch");
    let rom = a9l_copy(&dir);
    std::fs::copy(&stub, dir.join("ledger.toml")).unwrap();
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Mismatch);
    assert_eq!(m.found.path.as_deref(), Some(dir.join("ledger.toml").as_path()));
    assert_eq!(crate::gates::chip_mark(m.found.state), Some("Ledger does not match this ROM"));
    assert_eq!(&*m.labels.name, "A9L", "the library's GUFB");
    assert!(!dir.join("A9L.ledger.toml").exists());
    // With an index: an extends ledger written, the mark kept for this open, gone the next.
    m.set_index(Some(&dir.join("index")));
    m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Mismatch);
    assert!(dir.join("A9L.ledger.toml").is_file());
    assert_eq!(m.gate(Control::VehicleEngine), Ok(()));
    m.load(Rom::from_path(rom.clone()).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Beside);
    assert_eq!(crate::gates::chip_mark(m.found.state), None);
    // The image's own file, of another strategy: no strategy, nothing written.
    let own = temp_dir("mismatch-own");
    let rom = a9l_copy(&own);
    std::fs::copy(&stub, own.join("A9L.ledger.toml")).unwrap();
    let mut m = crate::test_library::machine();
    m.set_index(Some(&own.join("index")));
    m.load(Rom::from_path(rom).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Mismatch);
    assert!(m.strategy.is_none() && m.ledger.is_none());
    assert!(!own.join("A9L.code.sig").exists() && !own.join("index").exists(), "nothing written or recorded");
    // An extends file with no parent in the library: an orphan.
    let orphan = temp_dir("orphan");
    let rom = a9l_copy(&orphan);
    let image = std::fs::read(&rom).unwrap();
    let lt = eec_emu::library::extends_ledger(&image, "A9L.bin", eec_emu::ledger::StrategyRef::Ledger(crate::test_library::gufb())).unwrap();
    std::fs::write(orphan.join(lt.file_name()), &lt.text).unwrap();
    let mut m = Machine::default();
    m.load(Rom::from_path(rom).unwrap()).unwrap();
    assert_eq!(m.found.state, LedgerState::Orphan);
    assert_eq!(crate::gates::chip_mark(m.found.state), Some("Parent ledger not found"));
    assert!(m.strategy.is_some() && m.profile().is_some_and(|p| p.capabilities.is_empty()));
    for d in [dir, own, orphan] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// V2b: an 8065's State pane lists the 40 interrupt sources; P3M's boot writes its masks (HSO #1
/// 0x00FF, I/O 0x06, HSO #2 0x00C0: README "0x08 I/O mask" row, P3M-21 to -29).
#[test]
fn interrupt_list_on_an_8065() {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/P3MA/roms/P3M.bin"));
    if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).expect("P3M is in the corpus")).unwrap();
    m.begin_run();
    m.run(u64::MAX, 300_000, || false);
    let v = m.periph_view().unwrap();
    let q = v.irq65.expect("an 8065 has the 40-source list");
    assert_eq!(q.taken.len(), crate::labels::INT65_SOURCES.len());
    assert_eq!(q.mask, 0x00FF | 0x06 << 16 | 0xC0 << 24, "{:#x}", q.mask);
    assert!(v.expander.is_some());
}

/// The BBS4 reference image (CDAN4) with the watchdog stop off, or `None` without the corpus.
fn bbs4() -> Option<Machine> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/CDAN4/roms/BBS4.BIN"));
    if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
        return None;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).expect("BBS4 is in the corpus")).unwrap();
    m.break_on_mut().watchdog = false;
    assert!(m.banked());
    Some(m)
}

/// Runs to `bank:pc` by single steps.
fn step_to(m: &mut Machine, bank: u8, pc: u16) {
    for _ in 0..2_000_000 {
        if m.fetch_bank() == bank && m.cpu().unwrap().pc == pc {
            return;
        }
        m.step();
    }
    panic!("{bank:x}:{pc:04x} not reached");
}

/// V2c: BBS4's boot calls into bank 1 at 8:2155 (`rombank 1; call b393`): the fetch bank is 1
/// there, and a listing in that bank decodes bank 1's code (the bytes differ from bank 8's).
#[test]
fn listing_bank_follows_rombank() {
    let Some(mut m) = bbs4() else { return };
    step_to(&mut m, 8, 0x2155);
    m.step();
    assert_eq!((m.fetch_bank(), m.cpu().unwrap().pc), (1, 0xB393));
    let mut l = crate::listing::Listing::default();
    assert!(l.set_bank(m.fetch_bank()));
    l.build(0xB393, |a| m.decode(1, a).map_or(1, |i| i.len));
    assert_eq!((l.bank, l.rows[0]), (1, 0xB393));
    assert_eq!(m.decode(1, 0xB393).unwrap().to_string(), m.cpu().unwrap().decode_at(0xB393).to_string(), "the fetch bank's decode");
    assert_ne!((0..8).map(|k| m.peek(1, 0xB393 + k)).collect::<Vec<_>>(), (0..8).map(|k| m.peek(8, 0xB393 + k)).collect::<Vec<_>>());
    assert_eq!(m.loc(1, 0xB393).to_string(), "1:B393");
}

/// V2c: a breakpoint keyed by bank: 1:B393 (the bank-1 routine BBS4's boot calls at 8:2155)
/// stops a run there and is reported as "Breakpoint at 1:B393"; 8:B393 never stops it.
#[test]
fn breakpoint_in_bank_1_stops_only_in_bank_1() {
    let Some(mut m) = bbs4() else { return };
    m.breakpoints_mut().toggle_at(8, 0xB393);
    m.begin_run();
    let out = m.run(u64::MAX, 2_000_000, || false);
    assert_eq!(out.stop, None, "8:B393 is not on the boot path");
    let Some(mut m) = bbs4() else { return };
    m.breakpoints_mut().toggle_at(1, 0xB393);
    m.begin_run();
    let out = m.run(u64::MAX, 2_000_000, || false);
    assert_eq!(out.stop, Some(StopReason::Breakpoint(Loc::in_bank(1, 0xB393))));
    assert_eq!(out.stop.unwrap().to_string(), "Breakpoint at 1:B393");
    // Resuming runs it rather than stopping again.
    m.begin_run();
    assert_ne!(m.run(u64::MAX, 1, || false).stop, Some(StopReason::Breakpoint(Loc::in_bank(1, 0xB393))));
}

/// V2c: the trace names each instruction's bank and keeps the 8065 PSW with its program bank
/// (CBR2's boot runs in banks 8, 0 and 9).
#[test]
fn trace_shows_mb() {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/RZAU1/roms/CBR2.bin"));
    if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).expect("CBR2 is in the corpus")).unwrap();
    m.break_on_mut().watchdog = false;
    m.trace_on = true;
    m.begin_run();
    // Step until the boot first runs outside bank 8 (its ROMBANK calls), then 100 more.
    let mut left = None;
    for n in 0..2_000_000 {
        if left.is_none() && m.fetch_bank() != 8 {
            left = Some(n);
        }
        if left.is_some_and(|l| n > l + 100) {
            break;
        }
        m.step();
    }
    let banks: std::collections::BTreeSet<u8> = m.trace.iter().filter_map(|t| t.at.bank).collect();
    assert!(m.trace.iter().all(|t| t.at.bank.is_some()), "every entry names its bank");
    assert!(banks.len() > 1, "more than one bank in the last 1,000 instructions: {banks:?}");
    // PSW.MB follows the fetch bank (it lags a ROMBANK branch by one instruction, M1).
    let agree = m.trace.iter().filter(|t| ((t.psw >> 10) & 0xF) as u8 == t.at.bank.unwrap()).count();
    assert!(agree * 10 >= m.trace.len() * 9, "PSW.MB names the bank in {agree} of {}", m.trace.len());
    let shown: Vec<String> = m.trace.iter().take(3).map(|t| t.at.to_string()).collect();
    assert!(shown.iter().all(|s| s.len() == 6 && s.as_bytes()[1] == b':'), "{shown:?}");
}


/// EEC-V V3d: Instruments on a banked image. NGIC9A5 with PATS off (cal byte 1:0x20C3 = 0, as
/// `research/06-diagnostics/pats.md` §1 does; with it on every PIP edge is dropped) runs 10 s at
/// 1500 rpm and looks up 1:0x2132 in data bank 1. Instruments names it `1:2132`, and Copy details
/// starts "# Table 1:0x2132". A one-bank image keeps the plain `XXXX`.
#[test]
fn instruments_on_a_banked_image() {
    let path = corpus().join("NGIC9/roms/12AF_NGIC9A5.256k.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).unwrap()).unwrap();
    assert!(m.banked());
    m.cpu_mut().unwrap().bus.write_rom_at(eec_emu::addr::Addr::banked(1, 0x20C3), &[0]).unwrap();
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 1500.0;
    });
    let sps = m.states_per_second();
    m.begin_run();
    m.run(sps * 10, u64::MAX, || false);
    let hit = m.cursor().get(0x2132).expect("the lookup of 1:0x2132");
    assert_eq!(hit.bank, Some(1));
    assert_eq!(crate::instruments::at(m.banked(), hit.bank, 0x2132), "1:2132");
    let text = m.lookup_details(eec_emu::details::LookupKind::Table, 0x2132).unwrap();
    assert!(text.starts_with("# Table 1:0x2132"), "{}", text.lines().next().unwrap_or(""));
    // Every table the cursor saw is named with its bank.
    assert!(m.cursor().tables().iter().all(|(a, h)| crate::instruments::at(m.banked(), h.bank, *a).starts_with(&format!("{:X}:", h.bank.unwrap()))));
    // One bank: no prefix, whatever the hit says.
    assert_eq!(crate::instruments::at(false, Some(8), 0x2132), "2132");
}

/// RUTH (ATAFF, the EEC-V lead target) opens in the UI with its ledger and its census
/// definitions (EEC-V V3): Instruments lists its 115 tables and 466 curves, every one in bank 1,
/// and after a run at 1500 rpm the lookups it saw land on its defined tables (`1:XXXX`).
#[test]
fn ruth_opens_in_the_ui_with_its_definitions() {
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).unwrap()).unwrap();
    assert!(matches!(&m.strategy, Some(eec_emu::ledger::Strategy::Ledger(l)) if l.strategy == "ATAFF"));
    assert!(m.verdict_ok && m.banked());
    let def = m.definition.clone().expect("RUTH's definition");
    assert_eq!((def.tables.len(), def.functions.len()), (115, 466));
    assert!(def.tables.iter().all(|t| t.bank == Some(1)));
    m.set_inputs(|i| {
        i.plant = Plant::None;
        i.pip_rpm = 1500.0;
    });
    let sps = m.states_per_second();
    m.begin_run();
    m.run(sps * 10, u64::MAX, || false);
    let seen = m.cursor().tables();
    let defined = seen.iter().filter(|(a, _)| def.tables.iter().any(|t| t.addr == *a)).count();
    assert!(defined >= 40, "{defined} of {} lookups land on defined tables", seen.len());
    assert!(seen.iter().all(|(a, h)| crate::instruments::at(m.banked(), h.bank, *a).starts_with("1:")));
}

/// RUTH on its own engine in the Vehicle tab: Engine, hot, the key to Start until it runs, then
/// 30 s at idle on its own fuel and spark, never stalled: an EDIS-6 at 3 PIPs per revolution
/// with the multi-spark SAW accepted (no LOS), six injectors pulsing on HSO 0-5 and the SAW on
/// HSO 8 (`ruth::ruth_starts_idles_and_closes_the_loop` runs it on into closed loop).
#[test]
fn ruth_runs_on_its_engine_in_the_ui() {
    use eec_emu::engine::EngineMode;
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(Rom::from_path(path).unwrap()).unwrap();
    assert_eq!(m.plant(), Plant::Engine);
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let slice = m.states_per_second() / 50;
    for i in 0..(35 * 50) {
        let out = m.run(slice, u64::MAX, || false);
        assert_eq!(out.stop, None, "no breakpoints, illegal opcodes or watchdog resets");
        if i >= 5 * 50 {
            let e = m.engine().expect("the engine");
            assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 600.0, "{:.2} s: {:?} at {:.0} rpm", i as f64 / 50.0, e.mode(), e.state.rpm);
        }
    }
    let e = m.engine().expect("the engine");
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
    assert_eq!((m.pips_per_rev(), e.fuelled_cylinders()), (3.0, 6));
    let st = e.ignition.status(m.states_per_second() as f64);
    assert!(!st.los && st.msd_enabled, "{st:?}");
    for ch in [0, 1, 2, 3, 4, 5, 8] {
        let c = crate::controls::hso_channel(&m, ch).expect("a ROM");
        assert!(matches!(c.kind, crate::controls::Kind::Pulse(a) if a.lit && a.rate.is_some()), "HSO {ch}: {:?}", c.kind);
    }
}

/// RUTH on BOB B3 through the window's machine: the menu offers the six-cylinder engines and the
/// cars, the choice rebuilds the running plant on the BOB in the Scorpio, and RUTH starts on it.
#[test]
fn the_machine_runs_a_strategy_on_a_chosen_engine() {
    use eec_emu::engine::EngineMode;
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(Rom::from_path(path).unwrap()).unwrap();
    let (engines, vehicles) = m.plant_offer().expect("an engine profile").clone();
    assert!(engines.contains(&"ford-cosworth-bob-2.9-24v".to_string()) && !engines.contains(&"ford-302-ho-1989".to_string()), "six-cylinder engines only: {engines:?}");
    assert!(vehicles.contains(&"ford-scorpio-24v-mt75-1995".to_string()), "{vehicles:?}");
    m.set_plant_files(Some("ford-cosworth-bob-2.9-24v".into()), Some("ford-scorpio-24v-mt75-1995".into())).unwrap();
    assert_eq!(m.plant(), Plant::Engine);
    let e = m.engine().expect("the engine");
    assert_eq!((e.cfg.engine_id.as_str(), e.cfg.vehicle.as_ref().map(|v| v.id.as_str())), ("ford-cosworth-bob-2.9-24v", Some("ford-scorpio-24v-mt75-1995")));
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let slice = m.states_per_second() / 50;
    for _ in 0..(15 * 50) {
        assert_eq!(m.run(slice, u64::MAX, || false).stop, None);
    }
    let e = m.engine().expect("the engine");
    assert!(e.mode() == EngineMode::Run && !e.state.stalled && e.state.rpm > 600.0, "{:?} at {:.0} rpm", e.mode(), e.state.rpm);
    assert_eq!(m.plant_files_chosen().0.as_deref(), Some("ford-cosworth-bob-2.9-24v"));
}

/// The Engine bay from a running engine (RUTH on its Duratec): six cylinders in two banks,
/// each with its place in the engine file's firing order (1-4-2-5-3-6), lit after its spark while
/// the engine runs, knock unmodelled; one exhaust oxygen sensor a bank, the cam sensor (the
/// profile drives one), no MAP sensor (a MAF engine).
#[test]
fn the_engine_bay_shows_a_running_engine() {
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(Rom::from_path(path).unwrap()).unwrap();
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    let slice = m.states_per_second() / 50;
    for _ in 0..(8 * 50) {
        m.run(slice, u64::MAX, || false);
    }
    let bay = crate::engine_bay::model(&m, m.readings().as_ref()).expect("an engine profile");
    assert_eq!((bay.cyls.len(), bay.banks, bay.plant), (6, 2, true));
    let order: Vec<u8> = { let mut c = bay.cyls.clone(); c.sort_by_key(|c| c.order); c.iter().map(|c| c.num).collect() };
    assert_eq!(order, [1, 4, 2, 5, 3, 6]);
    assert!(bay.cyls.iter().all(|c| c.knock.is_none() && c.adv.is_some()), "{:?}", bay.cyls);
    assert!(bay.cyls.iter().any(|c| c.glow > 0.5), "the latest to fire is lit: {:?}", bay.cyls.iter().map(|c| c.glow).collect::<Vec<_>>());
    let labels: Vec<&str> = bay.parts.iter().map(|p| p.label).collect();
    assert_eq!(labels.iter().filter(|l| **l == "Exhaust oxygen").count(), 2);
    assert!(labels.contains(&"Cam sensor") && !labels.contains(&"MAP sensor"), "{labels:?}");
    assert!(bay.parts.iter().any(|p| p.label == "Crank sensor" && p.lit && p.state.ends_with("rpm")));
    // Three coils, each firing its wasted-spark pair (A,C,B drive order), and no EDIS module box:
    // RUTH's ledger puts the stage in the ECU (`[plant.ignition] stage = "ecu"`).
    let pairs: Vec<Vec<u8>> = bay.coils.iter().map(|c| c.cyls.clone()).collect();
    assert_eq!(pairs, vec![vec![1, 5], vec![2, 6], vec![4, 3]]);
    assert!(bay.coils.iter().all(|c| c.fires > 0 && c.adv.is_some()), "{:?}", bay.coils);
    assert!(!labels.contains(&"EDIS") && !labels.contains(&"Distributor"), "{labels:?}");
}

/// ANY1's EDIS-6 is a module beside the ECU (no `stage` key): the bay draws its box, synced and on
/// multi-spark or single spark once the engine runs, and its three coils.
#[test]
fn the_engine_bay_draws_an_edis_module() {
    let Some(mut m) = any1_edis6_machine() else { return };
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: eec_emu::session::DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 4.0, 100_000);
    let bay = crate::engine_bay::model(&m, m.readings().as_ref()).expect("an engine profile");
    let edis = bay.parts.iter().find(|p| p.label == "EDIS").expect("the module's box");
    assert!(edis.lit && ["Multi-spark", "Single spark"].contains(&edis.state.as_str()), "{edis:?}");
    assert_eq!(bay.coils.len(), 3);
    assert!(bay.coils.iter().all(|c| c.fires > 0), "{:?}", bay.coils);
}

/// RUTH R8: the stoichiometric ratio from a calibration word. RUTH's `scalar.stoich` is 1:34C4
/// (14991 x 1/1024, r3-fuel-scaling.md), not a fixed value like GUFB's, so the Dashboard's Target
/// AFR and the λ tables' AFR view read it from the image (`ScalarEntry::value_in`).
#[test]
fn ruths_stoichiometric_ratio_is_read_from_its_calibration() {
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).unwrap()).unwrap();
    let s = m.ledger.as_ref().and_then(|l| l.scalar("stoich")).cloned().expect("scalar.stoich");
    assert_eq!(s.value, None, "a calibration word, not a fixed value");
    let k = s.value_in(&m.cpu().unwrap().bus).expect("read from the image");
    assert!((k - 14991.0 / 1024.0).abs() < 1e-9, "{k}");
}

/// RUTH R8: the tachometer's red line from a cut speed kept in rpm (`scalar.rev_cut_rpm`, 1:6450 =
/// 7000, r2-spark.md section 1.2), RUTH having no PIP-period cut; the dial reaches 8000 rpm so
/// the line and the governed band (6950-7100 rpm, `ruth::ruth_governs_its_speed...`) show.
#[test]
fn ruths_red_line_is_its_fuel_cut() {
    use crate::instruments::tach_max;
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).unwrap()).unwrap();
    assert_eq!(m.rev_limit_rpm(), Some(7000.0));
    assert_eq!((tach_max(Some(7000.0)), tach_max(Some(5400.0)), tach_max(None), tach_max(Some(6600.0))), (8000.0, 7000.0, 7000.0, 8000.0));
}

/// RUTH R8: a stored-code-only strategy's CHECK ENGINE lamp on a device bit (`self_test.mil` =
/// `signal.mil`, `dev:0x0C82.0.3`, R9B bit 3 under select FE). RUTH has no self-test profile (no
/// STO or STI), so the lamp is shown under `obd`. The bulb check lights it at key-on with the
/// engine stopped (8:7742-8:77CF) and it goes out once the engine runs with no fault.
#[test]
fn ruths_check_engine_lamp_follows_its_device_bit() {
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(Rom::from_path(path).unwrap()).unwrap();
    assert!(m.gate(Control::Codes).is_err() && m.gate(Control::Obd).is_ok());
    assert_eq!(m.mil_lamp(), MilLamp::Pin(Pin::DevBit { addr: 0x0C82, ch: 0, bit: 3 }));
    assert_eq!(m.mil_about().as_deref(), Some("MIL (dev:0x0C82.0.3)"));
    m.break_on_mut().watchdog = false;
    let slice = m.states_per_second() / 50;
    for _ in 0..(2 * 50) {
        m.run(slice, u64::MAX, || false);
    }
    assert_eq!(m.mil_lit(m.lamp_clock()), Some(true), "the bulb check, key on and the engine stopped");
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    for _ in 0..(15 * 50) {
        m.run(slice, u64::MAX, || false);
    }
    assert!(m.engine().is_some_and(|e| !e.state.stalled && e.state.rpm > 600.0));
    assert_eq!(m.mil_lit(m.lamp_clock()), Some(false), "out at a warm idle with no fault");
}

/// Boost B2: T4J1's Engine panel on its supercharged engine, hot, held at 3000 rpm at full
/// throttle: MAP above ambient in kPa, the Boost rows with values (boost above 40 kPa, the blower
/// at 2.5 × the crank, the bypass shut, the charge-air temperature), and the boost solenoid
/// (SBS, LSO 4) at 100 %.
#[test]
fn t4j1_engine_panel_shows_the_supercharger() {
    use eec_emu::session::EngineSettings;
    let Some(rom) = member_rom("CZAW0-e708e5b1", "T4J1") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.engine_command(EngineSettings { rpm: Some(3000.0), hold: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 2.0, 100_000);
    m.engine_command(EngineSettings { throttle: Some(100.0), ..EngineSettings::default() }, Origin::Ui).unwrap();
    run_sliced(&mut m, 4.0, 100_000);
    let (first, second) = crate::panels::engine::readouts(m.engine(), m.readings().as_ref());
    let value = |rows: &[crate::panels::engine::Readout], l: &str| rows.iter().find(|r| r.label == l).unwrap_or_else(|| panic!("{l}")).engine.clone();
    // In SI whatever View > Units shows: inHg to kPa, °F to °C.
    let num = |s: String| {
        let mut w = s.split_whitespace();
        let v = w.next().unwrap().parse::<f64>().unwrap_or_else(|_| panic!("{s}"));
        match w.next() {
            Some("inHg") => v * 3.38639,
            Some("°F") => (v - 32.0) / 1.8,
            _ => v,
        }
    };
    eprintln!("MAP {} Boost {} Blower {} Bypass {} Charge {} SBS {}", value(&first, "MAP"), value(&second, "Boost"), value(&second, "Blower speed"), value(&second, "Bypass"), value(&second, "Charge temp"), value(&second, "Boost solenoid"));
    assert!(num(value(&first, "MAP")) > 140.0);
    assert!(num(value(&second, "Boost")) > 40.0);
    assert!((num(value(&second, "Blower speed")) - 7500.0).abs() < 100.0);
    assert_eq!(value(&second, "Bypass"), "0 % open");
    // Warmed by the blower above the 20 °C ambient (boost B6: the intercooler now rejects to
    // ambient, so about 36 °C, was above 40 °C).
    assert!(num(value(&second, "Charge temp")) > 30.0);
    assert_eq!(value(&second, "Boost solenoid"), "100 %");
    // A Roots engine disables only the turbo's rows (and, since V4g, the downstream sensors' it has
    // none of, and since automatics T9 the automatic's on its manual car).
    let off: Vec<_> = first.iter().chain(&second).filter(|r| r.off.is_some()).map(|r| (r.label, r.off.unwrap())).collect();
    use crate::panels::engine::{NO_AUTOMATIC, NO_DOWNSTREAM, NO_TURBO};
    assert_eq!(off, [("λ 3/4", NO_DOWNSTREAM), ("EGO 3/4", NO_DOWNSTREAM), ("Turbine speed", NO_AUTOMATIC), ("Lock-up", NO_AUTOMATIC), ("Turbo speed", NO_TURBO), ("Wastegate", NO_TURBO)]);
    assert!(!crate::controls::engine_switches(m.engine().unwrap()).iter().any(|(id, _, _)| id == "wastegate-shut"), "no wastegate switch on a blower");
    assert!(!crate::controls::engine_switches(m.engine().unwrap()).iter().any(|(id, _, _)| id == "map-open"), "T4J1 reads no MAP sensor from the plant");
}

/// Boost B2: a naturally aspirated engine's Boost rows are dashes, drawn disabled with the
/// reason, and its MAP a pressure.
#[test]
fn a9l_boost_group_is_disabled() {
    let Some(mut m) = a9l() else { return };
    m.set_inputs(|i| i.plant = Plant::Engine);
    let (first, second) = crate::panels::engine::readouts(m.engine(), m.readings().as_ref());
    for l in ["Boost", "Blower speed", "Bypass", "Turbo speed", "Wastegate", "Charge temp", "Boost solenoid"] {
        let r = second.iter().find(|r| r.label == l).unwrap();
        assert_eq!((r.engine.as_str(), r.off), (crate::theme::NO_VALUE, Some(crate::panels::engine::NATURALLY_ASPIRATED)), "{l}");
    }
    // Rows that are not the charging parts are never disabled, but for the downstream sensors' (V4g:
    // A9L has none) and an automatic's (T9: A9L's car is a manual).
    assert_eq!(second.iter().chain(&first).filter(|r| r.off.is_some()).count(), 7 + 2 + 2);
    let map = &first.iter().find(|r| r.label == "MAP").unwrap().engine;
    assert!(map.ends_with("kPa") || map.ends_with("inHg"), "{map}");
}

/// Boost B3/B4: ANTI's engine with its turbo (fitted by the ledger since B4): the Engine panel
/// shows the turbo's rows, a Roots blower's are disabled, and the Vehicle controls carry the
/// "Wastegate stuck shut" switch.
#[test]
fn a_turbo_engine_panel_shows_the_turbo() {
    use eec_emu::engine::ChargedParts;
    use eec_emu::session::EngineSettings;
    let Some(rom) = member_rom("GHAJ0", "ANTI") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    assert!(matches!(m.engine().unwrap().charged(), Some(ChargedParts::Turbo { .. })), "B4: ANTI's ledger fits its turbo");
    let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
    m.engine_command(hot, Origin::Ui).unwrap();
    m.engine_command(EngineSettings { rpm: Some(4000.0), hold: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    m.break_on_mut().watchdog = false;
    m.key_command(key(KeyPosition::Start, Release::Running { max_s: DEFAULT_START_MAX_S }), Origin::Ui).unwrap();
    run_sliced(&mut m, 2.0, 100_000);
    m.engine_command(EngineSettings { throttle: Some(100.0), ..EngineSettings::default() }, Origin::Ui).unwrap();
    run_sliced(&mut m, 4.0, 100_000);
    let (first, second) = crate::panels::engine::readouts(m.engine(), m.readings().as_ref());
    let row = |l: &str| first.iter().chain(&second).find(|r| r.label == l).unwrap_or_else(|| panic!("{l}")).clone();
    eprintln!("Turbo {} Wastegate {} Boost {} solenoid {}", row("Turbo speed").engine, row("Wastegate").engine, row("Boost").engine, row("Boost solenoid").engine);
    assert!(row("Turbo speed").engine.ends_with("krpm") && row("Turbo speed").off.is_none());
    assert!(row("Wastegate").engine.ends_with("% open") && row("Wastegate").off.is_none());
    for l in ["Blower speed", "Bypass"] {
        assert_eq!((row(l).engine.as_str(), row(l).off), (crate::theme::NO_VALUE, Some(crate::panels::engine::NO_BLOWER)), "{l}");
    }
    assert!(row("Boost solenoid").off.is_none(), "ANTI's profile names its wastegate solenoid");
    assert!(crate::controls::engine_switches(m.engine().unwrap()).iter().any(|(id, label, on)| id == "wastegate-shut" && label == "Wastegate stuck shut" && !on));
    // F3 (B5): the module's own MAP and solenoid duty reach the Dashboard's dial and bar.
    assert!(m.readings().is_some_and(|r| r.map_inhg.is_some_and(|v| v > 20.0) && r.boost_duty.is_some()), "ANTI's readings carry map and boost_duty");
    // ANTI's module reads its MAP from the plant ([plant] map_input, F2): the unplug switch.
    assert!(crate::controls::engine_switches(m.engine().unwrap()).iter().any(|(id, label, on)| id == "map-open" && label == "MAP sensor unplugged" && !on));
}

/// Automatics T9: FTE1's car is an automatic: the Gear choice offers its lever positions (and
/// stays usable on the dyno), the gear shown is the range engaged, choosing one sends the lever,
/// Lock-up and Turbine speed are live readouts, and a routine stopped mid-run gives the lever back.
#[test]
fn an_automatic_gear_choice_is_its_lever() {
    use eec_emu::session::EngineSettings;
    let Some(rom) = member_rom("CDAN4-1ade4466", "FTE1") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    let e = m.engine().unwrap();
    assert_eq!(crate::controls::gear_labels(e), ["P", "R", "N", "OD", "2", "1"]);
    assert_eq!(crate::controls::gear_choice_settings(e, 3).lever.as_deref(), Some("OD"));
    // The gear shown (the dashboard's GEAR, the Gear readout) is the range the box has engaged.
    assert_eq!((crate::controls::gear_now(e), crate::controls::gear_slip(e)), ("P".to_string(), None));
    m.engine_command(EngineSettings { hold: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    let gear = crate::controls::engine(m.engine().unwrap(), false).into_iter().find(|c| c.id == "gear").unwrap();
    assert!(matches!(gear.kind, crate::controls::Kind::Choice { index: Some(0), enabled: true }), "{:?}", gear.kind);
    m.engine_command(crate::controls::gear_choice_settings(m.engine().unwrap(), 3), Origin::Ui).unwrap();
    assert_eq!(m.engine().unwrap().gearbox.as_ref().unwrap().lever_name(), "OD");
    let user = crate::controls::UserEngine::read([700.0, 0.0, 0.0, 0.0, 20.0], m.engine());
    assert_eq!((user.lever, user.hold_speed), (Some(3), Some(false)));
    m.engine_command(EngineSettings { lever: Some("2".into()), hold_speed: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    let back = user.settings(m.engine().unwrap());
    assert_eq!((back.lever.as_deref(), back.hold_speed), (Some("OD"), Some(false)), "lever and rollers handed back");
    assert!(crate::controls::engine_switches(m.engine().unwrap()).iter().any(|(id, _, on)| id == "hold-speed" && *on), "the rollers switch shows the hold");
    let (_, second) = crate::panels::engine::readouts(m.engine(), m.readings().as_ref());
    for l in ["Turbine speed", "Lock-up", "Gear"] {
        assert_eq!(second.iter().find(|r| r.label == l).unwrap().off, None, "{l}");
    }
    assert_eq!(m.engine_command(EngineSettings { lever: Some("D".into()), ..EngineSettings::default() }, Origin::Ui).unwrap_err(), "lever \"D\": the 4r70w has P R N OD 2 1");
    // FTE1's ledger declares no ratio learning: the rows are disabled and say why.
    let learned = crate::panels::engine::learning_rows(m.engine(), m.declares_ratio_learning(), m.ratio_learning().as_ref());
    assert!(learned.iter().all(|r| r.off == Some(crate::panels::engine::NO_RATIO_LEARNING) && r.ecu == crate::theme::NO_VALUE));
}

/// EXIT's car on the road: the gear shown is the range the box has engaged (4th at 65 mph, the
/// converter clutch holding, so no lock-up line), and the Vehicle tab's ratio-learning rows read
/// what EXIT has learned through `[readings] gear_ratios`: nothing and an unkept 1.000 after
/// power-up, 3rd and 4th after a gentle drive (trace/i1-probes/ratio-learning-ram.jsonl).
#[test]
fn exit_shows_its_gear_and_what_it_has_learned() {
    use crate::panels::engine::learning_rows;
    let Some(rom) = member_rom("ABAR0", "EXIT") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    let rows = |m: &Machine| learning_rows(m.engine(), m.declares_ratio_learning(), m.ratio_learning().as_ref());
    run_text(&mut m, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n");
    let r = rows(&m);
    assert_eq!((r[0].ecu.as_str(), r[1].ecu.as_str(), r[0].off, r[1].off), ("None", "1.000", None, None));
    run_text(&mut m, "brake 100\nlever D\nwait 3\nbrake 0\nthrottle 30\nwait 40\nthrottle 18\nwait 4\n");
    let e = m.engine().unwrap();
    assert_eq!((crate::controls::gear_now(e), crate::controls::gear_slip(e)), ("4".to_string(), None), "{} mph", e.state.mph);
    assert_eq!(rows(&m)[0].ecu, "3, 4");
}

/// Automatics §6: 1GAA's car is the Scorpio automatic: the Gearbox unplugged switch stands with
/// Dyno and Rollers hold, and turning it on unplugs the gearbox's connector (the converter
/// clutch and 3-4 solenoid lose their load) through the session's engine command.
#[test]
fn the_gearbox_unplugged_switch_sits_with_the_lever() {
    use eec_emu::session::EngineSettings;
    let Some(rom) = member_rom("GTAS4", "1GAA") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    let got: Vec<(String, bool)> = crate::controls::engine_switches(m.engine().unwrap()).into_iter().map(|(id, _, on)| (id, on)).take(3).collect();
    assert_eq!(got, [("hold-rpm".into(), false), ("hold-speed".into(), false), ("gearbox-unplugged".into(), false)]);
    m.engine_command(EngineSettings { gearbox_unplugged: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    let e = m.engine().unwrap();
    assert!(e.ctl.faults.gearbox_unplugged && !e.load_present(eec_emu::ledger::Pin::Hso(1)) && !e.load_present(eec_emu::ledger::Pin::Lso(4)));
    assert!(crate::controls::engine_switches(e).iter().any(|(id, label, on)| id == "gearbox-unplugged" && label == "Gearbox unplugged" && *on));
}

/// Scan-tool SC5: a connect and one live read through `Machine` give what the session gives, on
/// a DCL strategy (CBAZA) and an SCP one (RUTH at key-on): the panel drives the session's own
/// scan layer, with no state of its own.
#[test]
fn the_scan_tool_reads_through_the_machine() {
    use eec_emu::session::{LinkKind, ScanRequest, ScanResult, ScanState};
    for (rel, kind) in [("CBAZA/roms/ZA0.BIN", LinkKind::Dcl), ("ATAFF/roms/RUTH.bin", LinkKind::Scp)] {
        let path = corpus().join(rel);
        if !path.is_file() {
            continue;
        }
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(path).unwrap()).unwrap();
        m.break_on_mut().watchdog = false;
        let slice = m.states_per_second() / 100;
        for _ in 0..200 {
            m.run(slice, u64::MAX, || false);
        }
        let finish = |m: &mut Machine| {
            for _ in 0..2000 {
                match m.scan_state() {
                    ScanState::Busy { .. } => {
                        m.run(slice, u64::MAX, || false);
                    }
                    st => return st,
                }
            }
            panic!("{rel}: the job did not end");
        };
        assert!(m.scan_links().iter().any(|o| o.kind == kind), "{rel}");
        m.scan_start(ScanRequest::Connect(kind)).unwrap();
        assert!(matches!(finish(&mut m), ScanState::Done(ScanResult::Connected(_))), "{rel}");
        assert_eq!(m.scan_link(), Some((kind, true)), "{rel}");
        m.scan_start(ScanRequest::Live { pids: Vec::new(), repeat: false }).unwrap();
        let ScanState::Done(ScanResult::Live { values, .. }) = finish(&mut m) else { panic!("{rel}: {:?}", m.scan_state()) };
        assert!(!values.is_empty(), "{rel}");
        assert_eq!(m.scan_live(), values, "{rel}: the panel's values are the session's");
        assert!(!m.scan_frames(kind, 8).is_empty(), "{rel}: frames on the link");
    }
}

/// The Authoring window's path on RUTH (8065): a census of the image in a session of its own
/// (the engine conditions; the UI's session found the ledger itself), its read heat added to the
/// machine's, and the draft of the ledger file opened through the session. Nothing is written.
#[test]
fn ruth_authoring_runs_a_census_copy_and_opens_its_draft() {
    use eec_emu::session::Value;
    let path = corpus().join("ATAFF/roms/RUTH.bin");
    if !path.is_file() {
        return;
    }
    let mut m = crate::test_library::machine();
    m.load(Rom::from_path(path).unwrap()).unwrap();
    // Only draft commands go through this door.
    assert!(m.authoring_command(SessionCommand::Run(eec_emu::session::RunLength::Seconds(1.0))).is_err());
    let mut copy = m.census_copy().unwrap();
    let e = copy.execute(SessionCommand::Census { wiring: Default::default(), conditions: Vec::new(), plant: eec_emu::census::CensusPlant::Bench, heat: false }).unwrap_err();
    assert!(e.contains("plant engine"), "{e}");
    let v = copy.execute(SessionCommand::Census { wiring: Default::default(), conditions: vec!["engine-idle".into()], plant: eec_emu::census::CensusPlant::Engine, heat: true }).unwrap();
    let rows = crate::authoring::from_census(&v);
    assert!(rows.iter().filter(|r| r.state == crate::authoring::RowState::Defined).count() > 100, "{}", rows.len());
    assert!(rows.iter().filter_map(|r| r.addr).all(|a| a.bank == Some(1)), "banked rows");
    let heat = copy.read_heat().unwrap().to_vec();
    assert!(m.session().read_heat().is_none());
    m.add_read_heat(&heat);
    assert_eq!(m.session().read_heat().map(|h| h.iter().filter(|&&n| n > 0).count()), Some(heat.iter().filter(|&&n| n > 0).count()));
    // The draft of the ledger the UI found for the image.
    let st = m.authoring_command(SessionCommand::DraftOpen { path: None }).unwrap();
    assert_eq!(st.get("valid"), Some(&Value::Bool(true)), "{st:?}");
    assert_eq!(m.session().draft().map(|d| d.source.clone()), m.ledger.as_ref().map(|l| l.source.clone()));
    m.authoring_command(SessionCommand::DraftDiscard).unwrap();
}

/// B3b: EXIT's engine, the BOB, runs its intake runners through a vacuum chain, so its switches
/// carry the two conditions on it after Gearbox unplugged: the solenoid held open and the hose
/// off. Each goes to the plant through the session's engine command; an engine whose runners
/// have no vacuum actuator (1GAA's BOA) shows neither.
#[test]
fn the_runner_vacuum_conditions_sit_with_the_engine_switches() {
    use eec_emu::session::EngineSettings;
    let Some(rom) = member_rom("ABAR0", "EXIT") else { return };
    let mut m = crate::test_library::machine();
    m.set_inputs(|i| i.plant = Plant::Engine);
    m.load(rom).unwrap();
    let ids = |m: &Machine| -> Vec<(String, String, bool)> { crate::controls::engine_switches(m.engine().unwrap()) };
    let got = ids(&m);
    let at = got.iter().position(|(id, _, _)| id == "gearbox-unplugged").expect("EXIT names its gearbox");
    assert_eq!(&got[at + 1..at + 3], [("runner-solenoid-open".into(), "Runner solenoid held open".into(), false), ("runner-hose-off".into(), "Runner vacuum hose off".into(), false)]);
    for (label, _) in [("Runner solenoid held open", 0), ("Runner vacuum hose off", 1)] {
        assert!(crate::glossary::def(&crate::panels::engine::switch_key(label)).is_some(), "{label} has its glossary entry");
    }
    m.engine_command(EngineSettings { runner_solenoid_held_open: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    m.engine_command(EngineSettings { runner_vacuum_hose_off: Some(true), ..EngineSettings::default() }, Origin::Ui).unwrap();
    let f = m.engine().unwrap().ctl.faults;
    assert!(f.runner_solenoid_held_open && f.runner_vacuum_hose_off);
    assert!(ids(&m).iter().filter(|(id, _, _)| id.starts_with("runner-")).all(|(_, _, on)| *on));
    let Some(boa) = member_rom("GTAS4", "1GAA") else { return };
    m.load(boa).unwrap();
    assert!(!ids(&m).iter().any(|(id, _, _)| id.starts_with("runner-")));
}
