//! Engine simulator against the A9L strategy: the module's own readings (RPM, sync, sensors,
//! spark advance, pulse width) must agree with the simulated engine and with what the simulator
//! measures on the module's outputs. Research: `research/05-hardware-io/engine-sim-a9l.md`.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::machine_with_rom;
use eec_emu::sto::PulseClass;

fn f(c: f64) -> f64 {
    c * 1.8 + 32.0
}

fn run(cpu: &mut Cpu, e: &mut EngineSim, secs: f64) -> DashboardReadings {
    let s = harness::run_seconds(cpu, e, secs);
    assert_eq!(s.watchdog_resets + s.illegal, 0, "no watchdog resets or illegal opcodes");
    common::readings(cpu)
}

fn show(e: &EngineSim, r: &DashboardReadings) {
    eprintln!(
        "sim rpm {:5.0} ect {:5.1}F act {:5.1}F air {:5.1} vb {:4.1} adv {:?} pw {:.3} | rom rpm {:5.0} crank {} sync {}/{} ect {:5.1} act {:5.1} vb {:4.2} bp {:4.1} maf {} adv {:4.1} pw {:.3} lam {:.3}",
        e.state.rpm, f(e.state.ect_c), f(e.state.act_c), e.state.airflow_kgh, e.state.vbat, e.out.spark_adv, e.out.inj_pw_ms[0],
        r.rpm, r.cranking as u8, r.synced as u8, r.fuel_in_sync as u8, r.ect_f, r.act_f, r.vbat, r.bp_inhg, r.maf, r.spark_adv, r.pw_ms, r.lambse1
    );
}

/// Hot engine on the dyno (RPM held): key on 2 s, crank until it starts by itself, then run
/// 5 s at `rpm`.
fn started(rom: &[u8], rpm: f64) -> (Cpu, EngineSim) {
    let mut cpu = machine_with_rom(rom).unwrap();
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    run(&mut cpu, &mut e, 2.0);
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = rpm;
    run(&mut cpu, &mut e, 3.0);
    assert_eq!(e.mode(), EngineMode::Run, "started by itself once fuel and spark arrived");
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
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    e.ctl.signature_pip = false;
    run(&mut cpu, &mut e, 1.0);
    e.set_mode(EngineMode::Crank);
    run(&mut cpu, &mut e, 3.0);
    let r = run(&mut cpu, &mut e, 5.0);
    show(&e, &r);
    assert_eq!(e.mode(), EngineMode::Run, "it still starts and runs (unsynced sequential)");
    assert!(!r.cranking && (r.rpm - 700.0).abs() < 10.0);
    assert!(!r.synced && !r.fuel_in_sync);
}

#[test]
fn cold_engine_reads_cold() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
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
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(20.0);
    e.ctl.warmup_rate = 20.0;
    run(&mut cpu, &mut e, 1.0);
    e.set_mode(EngineMode::Crank);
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
    let r = common::readings(&cpu);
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
    e.set_mode(EngineMode::Off);
    run(&mut cpu, &mut e, 2.0);
    e.key_off(&mut cpu);
    harness::key_cycle(&mut cpu, &common::kam());
    cpu.bus.periph.clear_lso_log();
    cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() & common::sti_grounded());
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
    // `started` cranks in a 3 s window, where Run comes 0.5 s or more after the crank starts (the
    // crank gate) and Cranking clears soon after, then runs 5 s more. So `t` starts at 5 while
    // Atmr1 (seconds since Cranking cleared) is already a couple of seconds ahead of it; the
    // window below allows for that (measured: closed loop at t = 58).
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
        let r = common::readings(&cpu);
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
    e.set_mode(EngineMode::Off);
    run(&mut cpu, &mut e, 2.0);
    e.key_off(&mut cpu);
    harness::key_cycle(&mut cpu, &common::kam());
    cpu.bus.periph.clear_lso_log();
    cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() & common::sti_grounded());
    run(&mut cpu, &mut e, 57.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    let fast: Vec<_> = blocks.iter().filter(|b| b.class == PulseClass::Fast).map(|b| b.codes.clone()).collect();
    assert_eq!(fast, vec![vec![11, 10, 11]], "{blocks:?}");
}

/// The plant's sensor curves are the stock A9L tables (ECT/ACT at 0x8DB0, MAF at 0x8DE2).
#[test]
fn sensor_curves_match_the_stock_rom_tables() {
    let Some(rom) = common::a9l_image() else { return };
    let e = common::gufb().profile.engine.as_ref().expect("GUFB declares engine");
    let at = |cpu_addr: usize| cpu_addr - 0x2000;
    for (i, &(x, y)) in e.thermistor.raw.iter().enumerate() {
        let o = at(0x8DB0) + 2 * i;
        assert_eq!((rom[o], rom[o + 1] as i8), (x as u8, y as u8 as i8), "thermistor pair {i}");
    }
    for (i, &(x, y)) in e.maf.raw.iter().enumerate() {
        let o = at(0x8DE2) + 4 * i;
        let w = |o: usize| u16::from_le_bytes([rom[o], rom[o + 1]]);
        assert_eq!((w(o), w(o + 2)), (x, y), "MAF pair {i}");
    }
}


/// Closed loop with fuel-driven EGO sensors: the module trims to λ = 1 in both banks, and its
/// own Lambse stays near 1 (the MAF unit and injector size agree with the calibration).
/// With the EGO input stage not inverted, the loop runs away instead: the polarity is settled.
#[test]
fn closed_loop_holds_stoichiometric_and_ego_polarity_is_inverted() {
    let Some(rom) = common::a9l_image() else { return };
    for inverted in [true, false] {
        let (mut cpu, mut e) = started(&rom, 800.0);
        e.cfg.ego_inverted = inverted;
        run(&mut cpu, &mut e, 65.0);
        let (mut lam, mut lambse, mut n) = ([0.0f64; 2], (f64::MAX, f64::MIN), 0.0);
        for _ in 0..40 {
            let r = run(&mut cpu, &mut e, 0.25);
            assert!(r.closed_loop, "closed loop");
            for (sum, l) in lam.iter_mut().zip(e.state.lambda) {
                *sum += l;
            }
            lambse = (lambse.0.min(r.lambse1), lambse.1.max(r.lambse1));
            n += 1.0;
        }
        let lam = [lam[0] / n, lam[1] / n];
        eprintln!("inverted {inverted}: sim λ {lam:.3?}  Lambse {:.3}..{:.3}", lambse.0, lambse.1);
        if inverted {
            assert!(lam.iter().all(|l| (l - 1.0).abs() < 0.02), "sim λ {lam:?}");
            assert!(lambse.0 > 0.95 && lambse.1 < 1.08, "Lambse {lambse:?}");
            assert!(lambse.1 - lambse.0 > 0.005, "Lambse oscillates");
        } else {
            assert!(lam.iter().all(|l| (l - 1.0).abs() > 0.1), "runs away: sim λ {lam:?}");
        }
    }
}


/// A hot engine running free (RPM from the torque balance), after it has started by itself.
fn started_free(rom: &[u8]) -> (Cpu, EngineSim) {
    let mut cpu = machine_with_rom(rom).unwrap();
    let mut e = common::engine();
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, 1.0);
    e.set_mode(EngineMode::Crank);
    run(&mut cpu, &mut e, 3.0);
    assert_eq!(e.mode(), EngineMode::Run, "started");
    (cpu, e)
}

/// The module holds idle on its own through the idle-air valve, and brings the engine back to
/// idle after a blip of the throttle.
#[test]
fn module_controls_a_free_running_idle() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started_free(&rom);
    let mut idle = Vec::new();
    for _ in 0..20 {
        let r = run(&mut cpu, &mut e, 1.0);
        idle.push(e.state.rpm);
        assert!((r.rpm - e.state.rpm).abs() < 15.0);
    }
    let (lo, hi) = idle[5..].iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    eprintln!("idle {lo:.0}-{hi:.0} RPM, idle valve {:.0} %", e.out.isc_duty * 100.0);
    assert!(lo > 600.0 && hi < 900.0 && hi - lo < 80.0, "steady idle: {lo:.0}-{hi:.0}");
    assert!((0.1..0.8).contains(&e.out.isc_duty), "idle valve in its working range");
    e.ctl.throttle = 0.3;
    for _ in 0..6 {
        let r = run(&mut cpu, &mut e, 0.25);
        eprintln!("blip: {:.0} RPM, adv {:?} (ROM {:.1}), λ {:.2}, air {:.0} kg/h, map {:.2}, torque {:.0}", r.rpm, e.out.spark_adv, r.spark_adv, e.state.lambda[0], e.state.airflow_kgh, e.state.map_ratio, e.state.torque_nm);
    }
    let r = common::readings(&cpu);
    assert!(r.rpm > 2500.0, "revs up: {}", r.rpm);
    e.ctl.throttle = 0.0;
    let r = run(&mut cpu, &mut e, 20.0);
    assert!((600.0..900.0).contains(&r.rpm), "back to idle (the dashpot decays slowly): {}", r.rpm);
    assert!(!e.state.stalled);
}

/// A drive: take off in first, change up to fourth, cruise, brake to a stop. Speed and RPM come
/// from the vehicle model and the module reads both correctly.
#[test]
fn drive_through_the_gears() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started_free(&rom);
    run(&mut cpu, &mut e, 5.0);
    for (gear, throttle, secs) in [(1, 0.25, 6.0), (2, 0.3, 5.0), (3, 0.3, 5.0), (4, 0.12, 10.0)] {
        e.ctl.gear = gear;
        e.ctl.throttle = throttle;
        let r = run(&mut cpu, &mut e, secs);
        eprintln!("gear {gear}: {:.0} RPM {:.1} mph (ROM {} mph), clutch {:.2}", r.rpm, e.state.mph, cpu.bus.peek8(0x2BD), e.state.clutch);
        assert!(!e.state.stalled, "no stall in gear {gear}");
        assert!(e.state.clutch > 0.99, "clutch engaged");
        let car = e.cfg.vehicle.as_ref().expect("GUFB links its Mustang");
        let expected = e.state.mph / 2.23694 / car.wheel_radius_m * e.cfg.drive_ratio(gear).unwrap() * 30.0 / std::f64::consts::PI;
        assert!((r.rpm - expected).abs() < 60.0, "RPM {} follows road speed ({expected:.0})", r.rpm);
        assert!((cpu.bus.peek8(0x2BD) as f64 - e.state.mph).abs() <= 2.0);
    }
    assert!(e.state.mph > 30.0, "cruising: {:.1} mph", e.state.mph);
    e.ctl.throttle = 0.0;
    e.ctl.gear = 0;
    e.ctl.brake = 0.5;
    let r = run(&mut cpu, &mut e, 10.0);
    assert!(e.state.mph < 0.1, "stopped");
    assert!((600.0..950.0).contains(&r.rpm) && !e.state.stalled, "idling: {}", r.rpm);
}

/// Lugging the engine in fifth from walking pace stalls it.
#[test]
fn lugging_in_top_gear_stalls() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started_free(&rom);
    run(&mut cpu, &mut e, 3.0);
    e.ctl.gear = 1;
    e.ctl.throttle = 0.2;
    // Named (N1, na-breathing.md): to walking pace, then fifth. It was 4 s at this throttle, which
    // the legacy divider's throttle made about 10 mph; the 60 mm throttle's 20 % pulls the car to
    // 25 mph in that time, where fifth is 600 rpm and the engine keeps running.
    for _ in 0..60 {
        if e.state.mph >= 8.0 {
            break;
        }
        run(&mut cpu, &mut e, 0.1);
    }
    assert!((8.0..12.0).contains(&e.state.mph), "walking pace: {:.1} mph", e.state.mph);
    e.ctl.throttle = 0.0;
    e.ctl.gear = 5; // straight into fifth at walking pace
    run(&mut cpu, &mut e, 6.0);
    assert!(e.state.stalled && e.mode() == EngineMode::Off, "stalled at {:.0} RPM, {:.1} mph", e.state.rpm, e.state.mph);
}

/// KOER: warm engine idling in neutral, STI grounded. The module runs its engine-running tests
/// (1600 RPM hold, EGO lean/rich, air injection, EGR, spark, 1000 RPM hold) against the engine
/// model and reports engine ID 4 (8 cylinders), then 11 (pass).
#[test]
fn koer_passes() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started_free(&rom);
    run(&mut cpu, &mut e, 30.0);
    cpu.bus.periph.clear_lso_log();
    cpu.bus.periph.lso_log_limit = 5_000_000;
    cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() & common::sti_grounded());
    let mut peak = 0.0f64;
    for _ in 0..30 {
        run(&mut cpu, &mut e, 1.0);
        peak = peak.max(e.state.rpm);
    }
    assert!((1350.0..1850.0).contains(&peak), "idle-up to about 1600 RPM: {peak:.0}");
    run(&mut cpu, &mut e, 90.0);
    let blocks = harness::sto_blocks(&cpu, 5);
    for b in &blocks {
        eprintln!("{:?} {:8.3}-{:8.3}s codes {:?}", b.class, b.start, b.end, b.codes);
    }
    let codes: Vec<_> = blocks.iter().filter(|b| b.class != PulseClass::Hyper).map(|b| b.codes.clone()).collect();
    assert_eq!(codes, vec![vec![40], vec![11], vec![11, 11]], "engine ID, then fast and slow 11");
    assert!(!e.state.stalled);
}


/// Every PIP edge arrives: through five minutes of RPM changes the module never loses cylinder
/// sync (a skipped PIP shows as a doubled period and drops sync for about 0.1 s, so this samples
/// every 50 ms). Regression: an edge whose time rounded to the end of a 1 ms window was skipped.
#[test]
fn no_pip_is_ever_dropped() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started(&rom, 700.0);
    let plan: [(f64, f64, f64); 6] = [(30.0, 700.0, 0.0), (40.0, 1800.0, 0.15), (60.0, 2500.0, 0.25), (40.0, 1200.0, 0.05), (30.0, 700.0, 0.0), (40.0, 3000.0, 0.3)];
    for (secs, rpm, throttle) in plan {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        for _ in 0..(secs as usize * 20) {
            let r = run(&mut cpu, &mut e, 0.05);
            assert!(r.synced, "sync lost at {:.0} RPM (ROM reads {:.0})", e.state.rpm, r.rpm);
        }
    }
}


/// Open loop, the mixture the engine gets (from the injector pulses the module sends, through
/// its own two-slope injector model) is the mixture the module asked for (Lambse), from idle to
/// full load, warm and cold. This pins the MAF unit (0.3168 kg/h) and the injector model
/// (research `a9l-tables-and-idle.md` §4).
#[test]
fn open_loop_lambda_matches_lambse() {
    let Some(rom) = common::a9l_image() else { return };
    for temp in [88.0, 20.0, -7.0] {
        let mut cpu = machine_with_rom(&rom).unwrap();
        let mut e = common::engine();
        e.ctl.hold_rpm = true;
        e.ctl.rpm = 1000.0;
        e.ctl.ambient_c = temp;
        e.set_temperature(temp);
        run(&mut cpu, &mut e, 1.0);
        e.set_mode(EngineMode::Crank);
        run(&mut cpu, &mut e, 10.0);
        // Compare the fuel delivered, not what burns: no port film. Named (cold-start plant, change
        // 3): the film is turned off once the engine runs, not before the start: with no film a
        // cold crank's fuel (many times stoichiometric) cannot burn, so the engine would never
        // catch.
        e.cfg.fuel_film = None;
        for (rpm, throttle) in [(1000.0, 0.0), (2500.0, 0.3), (3000.0, 1.0), (5000.0, 1.0)] {
            e.ctl.rpm = rpm;
            e.ctl.throttle = throttle;
            // Named (cold-start plant): λ / Lambse is the mean of ten reads over the third second
            // (was: one read at 3 s). The pulse jitters by about 1 % from one injection to the next
            // (2.839-2.873 ms at 88 °C 1000 RPM, the same before), so one read moved by the moment
            // the start left the module at: 0.847 against 0.828, past 2 %, where the mean is 1.8 %.
            run(&mut cpu, &mut e, 2.0);
            let mut ratio = 0.0;
            for _ in 0..10 {
                let r = run(&mut cpu, &mut e, 0.1);
                assert!(!r.closed_loop);
                ratio += e.state.lambda[0] / r.lambse1 / 10.0;
            }
            let r = common::readings(&cpu);
            eprintln!("{temp} °C {rpm} RPM throttle {throttle}: λ {:.3} Lambse {:.3}, mean ratio {ratio:.4}", e.state.lambda[0], r.lambse1);
            // Named (N1, na-breathing.md): with the engine breathing at wide open as a real one
            // (95 kPa at 5000 rpm, where the legacy divider gave 73), the fuel the module asks at
            // -7 °C and 5000 rpm (Lambse 0.57 on 770 kg/h of air: 25.7 g/s) is past what eight
            // injectors pass held open (8 x 2.475 = 19.8 g/s). The engine then gets the injectors'
            // whole flow, leaner than asked: checked as that, not as the module's mixture.
            let all_open = e.fuelled_cylinders() as f64 * e.cfg.injector_gps;
            let asked = e.state.cyl_air_kgh / 3.6 / (e.cfg.stoich * r.lambse1);
            if asked > all_open {
                assert!(temp < 0.0 && rpm == 5000.0, "{temp} °C {rpm} RPM: asked {asked:.1} g/s of {all_open:.1}");
                assert!(ratio > 1.0 && (e.state.fuel_gps / all_open - 1.0).abs() < 0.03, "{temp} °C {rpm} RPM: {:.2} g/s delivered, the injectors pass {all_open:.2} held open", e.state.fuel_gps);
                continue;
            }
            assert!((ratio - 1.0).abs() < 0.02, "{temp} °C {rpm} RPM: mean λ / Lambse {ratio:.4}");
        }
    }
}

/// TFI with SPOUT pulled: the module fires the coil at the PIP rise (10° BTDC, LOS) and the
/// engine keeps running on that timing; with SPOUT back the module's advance returns.
#[test]
fn pulling_spout_gives_ten_degrees_and_the_engine_keeps_running() {
    let Some(rom) = common::a9l_image() else { return };
    let (mut cpu, mut e) = started_free(&rom);
    run(&mut cpu, &mut e, 5.0);
    assert!(!e.ignition_status().los);
    let before = e.ignition_status().los_fires;
    e.ctl.faults.spark_out_open = true;
    for _ in 0..8 {
        run(&mut cpu, &mut e, 1.0);
        eprintln!("SPOUT open: {:.0} RPM, fired at {:?}, torque {:.0}", e.state.rpm, e.out.spark_adv, e.state.torque_nm);
    }
    let st = e.ignition_status();
    assert!(st.los && st.los_fires > before + 200, "on LOS timing: {st:?}");
    assert_eq!(e.out.spark_adv, Some(10.0));
    assert_eq!(e.mode(), EngineMode::Run);
    assert!(!e.state.stalled && e.state.rpm > 500.0, "still running at {:.0} RPM", e.state.rpm);
    e.ctl.faults.spark_out_open = false;
    let r = run(&mut cpu, &mut e, 3.0);
    let adv = e.out.spark_adv.unwrap();
    assert!(!e.ignition_status().los && (adv - r.spark_adv).abs() <= 1.0, "SPOUT back: fired {adv:.1} vs Saftot {}", r.spark_adv);
}

/// T8 (regression for the crank gate, build plan D3): after 2.5 s powered with the engine
/// stopped, a legacy crank (`set_mode(Crank)`) takes at least half a second to become Run. The
/// gate counts from the crank, not from when the machine was built.
#[test]
fn crank_needs_half_a_second_of_firing() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    e.set_temperature(85.0);
    run(&mut cpu, &mut e, 2.5);
    e.set_mode(EngineMode::Crank);
    let mut t = 0.0;
    while e.mode() == EngineMode::Crank && t < 3.0 {
        run(&mut cpu, &mut e, 0.01);
        t += 0.01;
    }
    eprintln!("Crank to Run in {t:.2} s");
    assert_eq!(e.mode(), EngineMode::Run, "started within 3 s");
    assert!(t >= 0.5, "Crank to Run in {t:.2} s, before the 0.5 s gate");
}

/// T30: a stopped engine set straight to Run (no crank) gets no starter help and stalls, as it
/// always has: the crank gate fix zeroes the mode time only on entry to Crank.
#[test]
fn off_to_run_direct_does_not_self_start() {
    let Some(rom) = common::a9l_image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let mut e = common::engine();
    e.set_temperature(85.0);
    run(&mut cpu, &mut e, 2.0);
    e.set_mode(EngineMode::Run);
    let mut top = 0.0f64;
    for _ in 0..100 {
        run(&mut cpu, &mut e, 0.01);
        top = top.max(e.state.rpm);
    }
    assert_eq!(top, 0.0, "no starter help on Off to Run");
    assert_eq!(e.mode(), EngineMode::Off, "it stalls back to Off");
    assert!(e.state.stalled);
}

/// Cold-start plant (fte1-cold-start-v4r.md sections 5.2-5.4): from the key at -20 °C A9L starts
/// on combustion. Its eight crank pulses per cycle are counted, the port film takes most of them,
/// the plant's combustion torque is positive before the module's cranking flag clears, and the
/// engine runs on from 6 s after the key without stalling, idling by 20 s.
///
/// Read as a datalogger would (2026-11-30, the sourced starter, Burrows' start ratio and the cold
/// burn): the crank turns at about 90-100 rpm, it fires by 2 s and peaks near 680 rpm, then sags
/// to about 570 rpm at 7-8 s while the mixture runs very rich (lambda about 0.54) before climbing
/// to about 790 rpm by 17 s; the old single read at 6 s fell in that sag (597 rpm), an instant
/// the module does not decide.
#[test]
fn a9l_starts_on_combustion_from_the_key_at_minus_20() {
    use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session};
    let Some(rom) = common::a9l_image() else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let text = "ambient -20\nwarmup 1\nengine-temp -20\nwait 0.3\n".to_string();
    s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(30.0) }).unwrap();
    s.execute(Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(10.0) }).unwrap();
    let (mut fired, mut left, mut seen) = (None, None, false);
    let mut low = f64::MAX;
    for k in 1..=2000 {
        s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
        let now = k as f64 * 0.01;
        if now >= 6.0 {
            let e = s.engine().unwrap();
            assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running without a stall at {now:.2} s");
            low = low.min(e.state.rpm);
        }
        if fired.is_none() && s.engine().unwrap().combustion_nm() > 0.0 {
            fired = Some(now);
        }
        let cranking = common::readings(s.cpu().unwrap()).cranking;
        seen |= cranking;
        if left.is_none() && seen && !cranking {
            left = Some(now);
        }
    }
    let e = s.engine().unwrap();
    eprintln!("-20 °C: combustion from {fired:?} s, cranking flag clear at {left:?} s, lowest {low:.0} rpm from 6 s, {:.0} rpm at 20 s", e.state.rpm);
    let (fired, left) = (fired.expect("combustion"), left.expect("the module leaves crank"));
    assert!(fired < left, "it fired ({fired} s) before the module left crank ({left} s)");
    assert!(e.mode() == EngineMode::Run && (600.0..2600.0).contains(&e.state.rpm), "idling at 20 s: {:.0} rpm", e.state.rpm);
}
