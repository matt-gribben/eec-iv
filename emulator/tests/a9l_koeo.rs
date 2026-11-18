//! M7: A9L Key-On-Engine-Off self-test, end to end.
//!
//! STI (HSI3) is grounded, the bench supplies in-range sensors, BP pulses, and OCC/FPM that
//! follow the outputs.  The STO line (LSO bit 5) is decoded into trouble codes.
//! Expected results come from `research/05-hardware-io/hsi-sti-sto.md` §4.7.  They are
//! emulator results, cross-checked against the A9L code, not real-module captures.
mod common;

use eec_emu::harness::{self, a9l_pins, A9lBench, Static};
use eec_emu::machine_with_rom;
use eec_emu::sto::{PulseClass, StoBlock};

const KAM: std::ops::RangeInclusive<u16> = 0x0700..=0x07FF;

fn blocks_of(blocks: &[StoBlock], class: PulseClass) -> Vec<&StoBlock> {
    blocks.iter().filter(|b| b.class == class).collect()
}

fn show(blocks: &[StoBlock]) {
    for b in blocks {
        eprintln!("{:?} {:8.3}-{:8.3}s pulses {:3} codes {:?}", b.class, b.start, b.end, b.pulses, b.codes);
    }
}

#[test]
fn a9l_koeo_clean_pass_with_valid_kam() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    // First key cycle with STI open writes a valid KAM signature.
    cpu.bus.periph.set_hsi_pins(a9l_pins::IDLE);
    let s = harness::run_seconds(&mut cpu, &mut Static, 3.0);
    assert_eq!(s.watchdog_resets + s.illegal, 0);
    assert_eq!((cpu.bus.peek8(0x700), cpu.bus.peek8(0x7B0), cpu.bus.peek8(0x7E2)), (0xAA, 0xC6, 0x75), "KAM signature");

    harness::key_cycle(&mut cpu, KAM);
    let t0 = cpu.bus.periph.states;
    cpu.bus.periph.clear_lso_log();
    harness::a9l_koeo_inputs(&mut cpu);
    let s = harness::run_seconds(&mut cpu, &mut A9lBench::new(), 57.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    show(&blocks);
    assert_eq!(s.watchdog_resets + s.illegal, 0);
    assert!(cpu.bus.periph.lso_log_truncated_at.is_none(), "LSO log saturated");
    assert_eq!(cpu.bus.periph.hsi_lost, 0, "no BP captures lost");
    assert_eq!(blocks.len(), 3, "hyper, fast and slow blocks only");

    let hyper = blocks_of(&blocks, PulseClass::Hyper);
    assert_eq!(hyper.len(), 1, "ROM-OK hyper burst");
    assert_eq!(hyper[0].pulses, 2);
    let fast = blocks_of(&blocks, PulseClass::Fast);
    assert_eq!(fast.len(), 1);
    assert_eq!(fast[0].codes, vec![11, 10, 11], "fast codes: pass / separator / pass");
    let slow = blocks_of(&blocks, PulseClass::Slow);
    assert_eq!(slow.len(), 1);
    assert_eq!(slow[0].codes, vec![11, 11, 10, 11, 11], "slow codes, each sent twice");
    let end_s = cpu.bus.periph.states as f64 / 5e6;
    assert!(end_s - slow[0].end >= PulseClass::Slow.code_gap().unwrap(), "run must outlast the last code");
    // Timing: first slow pulse about 13.9 s after key-on (research §4.7).
    let first_slow = slow[0].start - t0 as f64 / 5e6;
    assert!((13.0..15.0).contains(&first_slow), "first slow pulse at {:.3} s", first_slow);
}

#[test]
fn a9l_koeo_default_inputs_report_sensor_faults() {
    // The research's "default inputs" run: all HSI pins driven low (so STI is grounded), every
    // A/D at its reset value 0x200, no BP, no OCC/FPM models, fresh KAM.
    // Expected (research §4.7): 22 23 34 67 79 81 82 85 87 84 / 10 / 15.
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.periph.set_hsi_pins(0x00);
    let s = harness::run_seconds(&mut cpu, &mut Static, 9.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    show(&blocks);
    assert_eq!(s.watchdog_resets + s.illegal, 0);
    let fast = blocks_of(&blocks, PulseClass::Fast);
    assert_eq!(fast.len(), 1);
    assert_eq!(fast[0].codes, vec![22, 23, 34, 67, 79, 81, 82, 85, 87, 84, 10, 15]);
}

#[test]
fn a9l_sti_open_sends_no_codes_and_holds_mil_on() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.periph.set_hsi_pins(a9l_pins::IDLE);
    let s = harness::run_seconds(&mut cpu, &mut Static, 12.0);
    assert_eq!(s.watchdog_resets + s.illegal, 0);
    let blocks = harness::sto_blocks(&cpu, 5);
    show(&blocks);
    assert!(blocks_of(&blocks, PulseClass::Fast).is_empty() && blocks_of(&blocks, PulseClass::Slow).is_empty());
    // STO/MIL stays on from ~13 ms with the engine not turning.  INFERENCE: this is the normal
    // key-on, engine-off lamp; it is what the emulated A9L does, not a real-module capture.
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].class, PulseClass::Level);
    assert!(blocks[0].start < 0.05);
}
