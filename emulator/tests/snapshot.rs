//! Snapshots: a cloned machine and engine run on identically, and a one-cell calibration change
//! shows up only in the copy that has it. This is what probe experiments rest on
//! (`docs/plans/definition-workbench.md`, phase 1).
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::machine_with_rom;

fn ram(cpu: &Cpu) -> Vec<u8> {
    (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect()
}

fn warm_running(rom: &[u8]) -> (Cpu, EngineSim) {
    let mut cpu = machine_with_rom(rom).unwrap();
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(88.0);
    harness::run_seconds(&mut cpu, &mut e, 1.0);
    e.ctl.mode = EngineMode::Crank;
    harness::run_seconds(&mut cpu, &mut e, 3.0);
    e.ctl.rpm = 2000.0;
    e.ctl.throttle = 0.15;
    harness::run_seconds(&mut cpu, &mut e, 6.0);
    (cpu, e)
}

#[test]
fn a_snapshot_runs_on_identically() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = warm_running(&rom);
    let (mut cpu2, mut e2) = (cpu.clone(), e.clone());
    harness::run_seconds(&mut cpu, &mut e, 3.0);
    harness::run_seconds(&mut cpu2, &mut e2, 3.0);
    assert_eq!((cpu.pc, cpu.states, cpu.stats.instructions), (cpu2.pc, cpu2.states, cpu2.stats.instructions));
    assert_eq!(ram(&cpu), ram(&cpu2), "RAM identical");
    assert_eq!(cpu.bus.periph.hso_log, cpu2.bus.periph.hso_log, "outputs identical");
    assert_eq!(e.state.rpm.to_bits(), e2.state.rpm.to_bits());
    assert_eq!(e.state.ect_c.to_bits(), e2.state.ect_c.to_bits());
}

/// The probe in miniature: add 4 (1°) to every cell of both part-throttle spark tables in one
/// copy; the module's spark advance (Saftot) then differs by 1°.
#[test]
fn a_calibration_change_shows_only_in_its_copy() {
    let Some(rom) = common::a9l_image() else { return };
    let (cpu, e) = warm_running(&rom);
    let (mut a, mut ea) = (cpu.clone(), e.clone());
    let (mut b, mut eb) = (cpu, e);
    for base in [0x9574u16, 0x95C4] {
        for i in 0..80u16 {
            let addr = (base + i) as usize;
            b.bus.mem[addr] = b.bus.mem[addr].saturating_add(4);
        }
    }
    let sum = |cpu: &Cpu| (0x2000u32..=0xFFFF).map(|x| cpu.bus.peek8(x as u16) as u32).sum::<u32>();
    assert_ne!(sum(&a), sum(&b), "the edit is in b's ROM only");
    harness::run_seconds(&mut a, &mut ea, 0.5);
    harness::run_seconds(&mut b, &mut eb, 0.5);
    let (ra, rb) = (A9lReadings::read(&a), A9lReadings::read(&b));
    eprintln!("Saftot {} vs {}", ra.spark_adv, rb.spark_adv);
    assert!((rb.spark_adv - ra.spark_adv - 1.0).abs() < 0.3, "Saftot {} vs {}", ra.spark_adv, rb.spark_adv);
}
