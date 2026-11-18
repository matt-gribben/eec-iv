//! Engine simulator against the A9L strategy: the module's own readings (RPM, sync, sensors,
//! spark advance, pulse width) must agree with the simulated engine and with what the simulator
//! measures on the module's outputs. Research: `research/05-hardware-io/engine-sim-a9l.md`.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::harness::{self, a9l_pins, A9L_KAM};
use eec_emu::machine_with_rom;
use eec_emu::sto::PulseClass;

fn f(c: f64) -> f64 {
    c * 1.8 + 32.0
}

fn run(cpu: &mut Cpu, e: &mut EngineSim, secs: f64) -> A9lReadings {
    let s = harness::run_seconds(cpu, e, secs);
    assert_eq!(s.watchdog_resets + s.illegal, 0, "no watchdog resets or illegal opcodes");
    A9lReadings::read(cpu)
}

fn show(e: &EngineSim, r: &A9lReadings) {
    eprintln!(
        "sim rpm {:5.0} ect {:5.1}F act {:5.1}F air {:5.1} vb {:4.1} adv {:?} pw {:.3} | rom rpm {:5.0} crank {} sync {}/{} ect {:5.1} act {:5.1} vb {:4.2} bp {:4.1} maf {} adv {:4.1} pw {:.3} lam {:.3}",
        e.state.rpm, f(e.state.ect_c), f(e.state.act_c), e.state.airflow_kgh, e.state.vbat, e.out.spark_adv, e.out.inj_pw_ms[0],
        r.rpm, r.cranking as u8, r.synced as u8, r.fuel_in_sync as u8, r.ect_f, r.act_f, r.vbat, r.bp_inhg, r.maf, r.spark_adv, r.pw_ms, r.lambse1
    );
}

/// Hot engine: key on 2 s, crank until it starts by itself, then run 5 s at `rpm`.
fn started(rom: &[u8], rpm: f64) -> (Cpu, EngineSim) {
    let mut cpu = machine_with_rom(rom).unwrap();
    let mut e = EngineSim::a9l();
    e.set_temperature(85.0);
    run(&mut cpu, &mut e, 2.0);
    e.ctl.mode = EngineMode::Crank;
    e.ctl.rpm = rpm;
    run(&mut cpu, &mut e, 3.0);
    assert_eq!(e.ctl.mode, EngineMode::Run, "started by itself once fuel and spark arrived");
    run(&mut cpu, &mut e, 5.0);
    (cpu, e)
}

/// Everything the module computes from the engine agrees with the engine, across the RPM range.
#[test]
fn module_readings_agree_with_the_simulated_engine() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started(&rom, 700.0);
    for rpm in [700.0, 2000.0, 4000.0, 6000.0] {
        e.ctl.rpm = rpm;
        let r = run(&mut cpu, &mut e, 4.0);
        show(&e, &r);
        assert!((r.rpm - rpm).abs() <= rpm * 0.005 + 4.0, "ROM RPM {} at {rpm}", r.rpm);
        assert!(!r.cranking && !r.underspeed);
        assert!(r.synced && r.fuel_in_sync, "cylinder 1 found from the signature PIP");
        assert!((r.ect_f - f(e.state.ect_c)).abs() <= 4.0, "ECT {} vs {}", r.ect_f, f(e.state.ect_c));
        assert!((r.act_f - f(e.state.act_c)).abs() <= 4.0, "ACT {} vs {}", r.act_f, f(e.state.act_c));
        assert!((r.vbat - e.state.vbat).abs() <= 0.15, "Vbat {} vs {}", r.vbat, e.state.vbat);
        assert!((r.bp_inhg - 29.9).abs() <= 0.3, "BP {}", r.bp_inhg);
        let maf_units = e.state.airflow_kgh / e.cfg.maf_kgh_per_unit;
        assert!((r.maf as f64 - maf_units).abs() <= maf_units * 0.05 + 2.0, "Maf {} vs {maf_units:.1}", r.maf);
        // Outputs measured on the HSO pins match what the ROM computed.
        let adv = e.out.spark_adv.expect("spark timed");
        assert!((adv - r.spark_adv).abs() <= 1.0, "measured advance {adv:.2} vs Saftot {}", r.spark_adv);
        let pw = e.out.inj_pw_ms[0];
        assert!((pw - r.pw_ms).abs() <= r.pw_ms * 0.03, "measured PW {pw:.3} vs ROM {:.3}", r.pw_ms);
        // Every injector fires, with the same width (sequential, one bank value).
        assert!(e.out.inj_pw_ms.iter().all(|&w| (w - pw).abs() <= pw * 0.05), "{:?}", e.out.inj_pw_ms);
    }
}

#[test]
fn without_a_signature_pip_fuel_never_syncs() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    e.set_temperature(85.0);
    e.ctl.signature_pip = false;
    run(&mut cpu, &mut e, 1.0);
    e.ctl.mode = EngineMode::Crank;
    run(&mut cpu, &mut e, 3.0);
    let r = run(&mut cpu, &mut e, 5.0);
    show(&e, &r);
    assert_eq!(e.ctl.mode, EngineMode::Run, "it still starts and runs (unsynced sequential)");
    assert!(!r.cranking && (r.rpm - 700.0).abs() < 10.0);
    assert!(!r.synced && !r.fuel_in_sync);
}

#[test]
fn cold_engine_reads_cold() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    e.set_temperature(-10.0);
    e.ctl.ambient_c = -10.0;
    let r = run(&mut cpu, &mut e, 3.0);
    show(&e, &r);
    assert!((r.ect_f - 14.0).abs() <= 4.0 && (r.act_f - 14.0).abs() <= 4.0, "ECT {} ACT {}", r.ect_f, r.act_f);
}

/// Warm-up at idle from 20 °C, with the thermal model sped up 20x: the coolant reaches the
/// thermostat in about 10-15 simulated minutes and then holds there, and the module follows.
#[test]
fn warm_up_reaches_and_holds_the_thermostat() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = EngineSim::a9l();
    e.set_temperature(20.0);
    e.ctl.warmup_rate = 20.0;
    run(&mut cpu, &mut e, 1.0);
    e.ctl.mode = EngineMode::Crank;
    let mut minutes_to_80c = None;
    for second in 0..75 {
        let r = run(&mut cpu, &mut e, 1.0);
        if minutes_to_80c.is_none() && e.state.ect_c >= 80.0 {
            minutes_to_80c = Some(second as f64 * 20.0 / 60.0);
        }
        if second % 15 == 0 {
            show(&e, &r);
        }
    }
    let r = A9lReadings::read(&cpu);
    show(&e, &r);
    let m = minutes_to_80c.expect("reached 80 °C");
    assert!((5.0..20.0).contains(&m), "80 °C after {m:.1} simulated minutes");
    assert!((88.0..102.0).contains(&e.state.ect_c), "held near the thermostat: {:.1} °C", e.state.ect_c);
    assert!((r.ect_f - f(e.state.ect_c)).abs() <= 6.0, "ROM ECT {} vs {}", r.ect_f, f(e.state.ect_c));
}

/// A drive with the simulated engine must leave no continuous trouble codes (PIP 14, IDM 18,
/// BP 22, MAF 66, sensors): KOEO afterwards, with the engine off, reports 11 / 10 / 11.
/// The stop is a spin-down with the module powered (an instant stop at speed is code 14).
#[test]
fn koeo_after_a_drive_reports_no_codes() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started(&rom, 700.0);
    e.ctl.rpm = 2500.0;
    e.ctl.throttle = 0.2;
    e.ctl.mph = 40.0;
    run(&mut cpu, &mut e, 20.0);
    e.ctl.rpm = 700.0;
    e.ctl.throttle = 0.0;
    e.ctl.mph = 0.0;
    run(&mut cpu, &mut e, 10.0);
    // Switch the engine off; it spins down with the module still powered, then key off and on.
    e.ctl.mode = EngineMode::Off;
    run(&mut cpu, &mut e, 2.0);
    e.key_off(&mut cpu);
    harness::key_cycle(&mut cpu, A9L_KAM);
    cpu.bus.periph.clear_lso_log();
    cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() & a9l_pins::STI_GROUNDED);
    run(&mut cpu, &mut e, 57.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    for b in &blocks {
        eprintln!("{:?} {:8.3}-{:8.3}s codes {:?}", b.class, b.start, b.end, b.codes);
    }
    let fast: Vec<_> = blocks.iter().filter(|b| b.class == PulseClass::Fast).map(|b| b.codes.clone()).collect();
    assert_eq!(fast, vec![vec![11, 10, 11]]);
}


/// Five minutes of driving from a hot start: the strategy must go closed loop (60 s after a hot
/// start, research §7.2), read road speed, never reset, and leave no trouble codes.
#[test]
fn five_minute_drive_goes_closed_loop_and_leaves_no_codes() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started(&rom, 700.0);
    let mut closed_at = None;
    let plan: [(f64, f64, f64, f64); 6] =
        // (seconds, rpm, throttle, mph)
        [(60.0, 700.0, 0.0, 0.0), (40.0, 1800.0, 0.15, 30.0), (60.0, 2500.0, 0.25, 40.0), (40.0, 1200.0, 0.05, 20.0), (60.0, 700.0, 0.0, 0.0), (40.0, 3000.0, 0.3, 55.0)];
    // `started` has already run 5 s since the engine started (Cranking cleared within the first
    // half second of that).
    let mut t = 5.0;
    for (secs, rpm, throttle, mph) in plan {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        e.ctl.mph = mph;
        for _ in 0..secs as usize {
            let r = run(&mut cpu, &mut e, 1.0);
            t += 1.0;
            if r.closed_loop && closed_at.is_none() {
                closed_at = Some(t);
            }
        }
        let r = A9lReadings::read(&cpu);
        show(&e, &r);
        assert!((r.rpm - rpm).abs() <= rpm * 0.01 + 4.0);
        // Road speed: Mph_FiltH (0x2BD) in MPH. INFERENCE under test: 0.9 MPH per Hz.
        let mph_rom = cpu.bus.peek8(0x2BD) as f64;
        assert!((mph_rom - mph).abs() <= 2.0, "ROM speed {mph_rom} MPH at {mph}");
    }
    let closed = closed_at.expect("closed loop reached");
    eprintln!("closed loop at {closed} s");
    // Hot start (ECT >= 170 °F at crank): Atmr1 >= 60 s, counted in whole seconds and 1/8 s ticks.
    assert!((55.0..=70.0).contains(&closed), "closed loop at {closed} s after the start");

    // Throttle closed and stopped (an open throttle would correctly give KOEO code 23).
    e.ctl.throttle = 0.0;
    e.ctl.mph = 0.0;
    e.ctl.mode = EngineMode::Off;
    run(&mut cpu, &mut e, 2.0);
    e.key_off(&mut cpu);
    harness::key_cycle(&mut cpu, A9L_KAM);
    cpu.bus.periph.clear_lso_log();
    cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() & a9l_pins::STI_GROUNDED);
    run(&mut cpu, &mut e, 57.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    let fast: Vec<_> = blocks.iter().filter(|b| b.class == PulseClass::Fast).map(|b| b.codes.clone()).collect();
    assert_eq!(fast, vec![vec![11, 10, 11]], "{blocks:?}");
}

/// The plant's sensor curves are the stock A9L tables (ECT/ACT at 0x8DB0, MAF at 0x8DE2).
#[test]
fn sensor_curves_match_the_stock_rom_tables() {
    use eec_emu::engine::{MAF_CURVE, THERMISTOR};
    let Some(rom) = common::a9l_image() else { return };
    let at = |cpu_addr: usize| cpu_addr - 0x2000;
    for (i, &(x, y)) in THERMISTOR.iter().enumerate() {
        let o = at(0x8DB0) + 2 * i;
        assert_eq!((rom[o], rom[o + 1] as i8), (x, y), "thermistor pair {i}");
    }
    for (i, &(x, y)) in MAF_CURVE.iter().enumerate() {
        let o = at(0x8DE2) + 4 * i;
        let w = |o: usize| u16::from_le_bytes([rom[o], rom[o + 1]]);
        assert_eq!((w(o), w(o + 2)), (x, y), "MAF pair {i}");
    }
}
