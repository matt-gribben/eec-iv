//! A9L through EDIS, end to end. A9L carries a dormant EDIS path: with Hphidres (0x9449) set it
//! sends SAW = 1540 − 25.6 × Saftot on HSO 5 instead of SPOUT, and PIPsC (0x9E61) sets the PIP
//! rate (research `05-hardware-io/edis.md` §9). The engine simulator reads both bytes and fits
//! an EDIS-8, EDIS-6 or EDIS-4 module; the fuel side stays A9L's V8, so the synthetic EDIS-6 and
//! EDIS-4 runs check spark only. Skips if the A9L image is not in the research corpus.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim, IgnitionChoice};
use eec_emu::harness;
use eec_emu::ignition::{EdisVariant, IgnitionKind};
use eec_emu::machine_with_rom;

/// A9L with the calibration bytes changed before the machine is built (the bus ignores the
/// strategy's ROM writes; the image is edited, as `poke_cal` does).
fn a9l_with(hphidres: u8, pipsc: u8) -> Option<Cpu> {
    let mut rom = common::a9l_image()?;
    let at = |addr: u16| addr as usize - 0x2000; // the 32 KB image maps at 0x2000
    // The selector (Hphidres) and PIPs per cycle (PIPsC), where GUFB's engine profile names them.
    let ign = &common::gufb().profile.engine.as_ref().expect("GUFB declares engine").ignition;
    let (hph, pipsc_at) = (ign.selector.as_ref().unwrap().addr.unwrap(), ign.pips_per_cycle.addr.unwrap());
    assert_eq!((hph, pipsc_at), (0x9449, 0x9E61), "frozen: Hphidres and PIPsC");
    assert_eq!((rom[at(hph)], rom[at(pipsc_at)]), (0, 8), "stock A9L: TFI, 8 PIPs per cycle");
    rom[at(hph)] = hphidres;
    rom[at(pipsc_at)] = pipsc;
    Some(machine_with_rom(&rom).unwrap())
}

fn run(cpu: &mut Cpu, e: &mut EngineSim, secs: f64) -> DashboardReadings {
    let s = harness::run_seconds(cpu, e, secs);
    assert_eq!(s.watchdog_resets + s.illegal, 0, "no watchdog resets or illegal opcodes");
    common::readings(cpu)
}

/// Hot engine on the dyno: key on, crank until it starts by itself. Returns whether the EDIS
/// was on LOS timing for every firing while cranking.
fn start_on_dyno(cpu: &mut Cpu, e: &mut EngineSim, rpm: f64) -> bool {
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    run(cpu, e, 1.0);
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = rpm;
    let mut cranking_on_los = true;
    let mut fired_while_cranking = 0;
    for _ in 0..60 {
        run(cpu, e, 0.05);
        if e.mode() != EngineMode::Crank {
            break;
        }
        let st = e.ignition_status();
        fired_while_cranking = st.coil_fires.iter().sum::<u64>();
        cranking_on_los &= st.los_fires == fired_while_cranking;
    }
    assert_eq!(e.mode(), EngineMode::Run, "started by itself");
    assert!(fired_while_cranking > 0, "the EDIS fired while cranking");
    cranking_on_los
}

/// Where the sparks land against Saftot over two seconds of running, sampled every 25 ms where
/// Saftot has not moved for the last 200 ms (a new Saftot reaches the coils two cylinder events
/// later, 150 ms on an EDIS-4 at 800 RPM): the worst difference, the last pair, how many
/// samples were compared, and the worst SAW width against A9L's 1540 − 25.6 × Saftot (µs).
/// The landed advance is measured on the crank at the spark's machine state (a timing light),
/// not taken from the module's decision; the decision must agree with it too.
fn worst_fired_vs_saftot(cpu: &mut Cpu, e: &mut EngineSim) -> (f64, f64, f64, usize, f64) {
    let mut worst: f64 = 0.0;
    let mut worst_saw: f64 = 0.0;
    let (mut fired, mut saftot, mut compared) = (0.0, 0.0, 0);
    let mut history: Vec<f64> = Vec::new();
    for _ in 0..80 {
        let r = run(cpu, e, 0.025);
        let st = e.ignition_status();
        assert!(st.synced && !st.los, "{st:?}");
        history.push(r.spark_adv);
        let n = history.len();
        if n >= 9 && history[n - 9..].iter().all(|&a| a == r.spark_adv) {
            fired = e.out.spark_landed.unwrap();
            let decided = st.fired_adv.unwrap();
            assert!((fired - decided).abs() < 0.01, "the spark landed at {fired}°, the module decided {decided}°");
            saftot = r.spark_adv;
            worst = worst.max((fired - saftot).abs());
            worst_saw = worst_saw.max((st.saw_us.unwrap() - (1540.0 - 25.6 * saftot)).abs());
            compared += 1;
        }
    }
    (worst, fired, saftot, compared, worst_saw)
}

/// Hphidres = 1, PIPsC = 8: an EDIS-8. The engine cranks on LOS timing (A9L sends no SAW while
/// under speed) and starts by itself; from 800 to 6000 RPM the sparks land (measured on the crank) at
/// Saftot within 0.4° (0.156° for 1540 against 1536 µs, up to 0.156° for the 4 µs count and
/// 0.094° for the 2.4 µs HSO tick), and the module reads the right RPM from 4 PIPs per rev.
#[test]
fn a9l_on_edis8_fires_at_saftot_from_800_to_6000_rpm() {
    let Some(mut cpu) = a9l_with(1, 8) else { return };
    let mut e = common::engine();
    assert!(start_on_dyno(&mut cpu, &mut e, 800.0), "cranked on LOS timing");
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis8));
    assert!(e.ignition_source().from_calibration);
    assert_eq!(e.cfg.geometry.pips_per_rev(), 4.0);
    // Part throttle as well as closed, so Saftot takes more than the closed-throttle values.
    for (rpm, throttle) in [(800.0, 0.0), (1500.0, 0.0), (1500.0, 0.2), (2500.0, 0.0), (2500.0, 0.3), (4000.0, 0.0), (4000.0, 0.5), (6000.0, 0.0), (6000.0, 1.0)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        let r = run(&mut cpu, &mut e, 3.0);
        assert!((r.rpm - rpm).abs() <= rpm * 0.005 + 4.0, "ROM RPM {} at {rpm}", r.rpm);
        let (worst, fired, saftot, compared, saw_err) = worst_fired_vs_saftot(&mut cpu, &mut e);
        eprintln!("{rpm} RPM, throttle {throttle}: landed {fired:.3}°, Saftot {saftot}°, worst {worst:.3}° over {compared} samples, SAW within {saw_err:.1} µs");
        assert!(compared >= 10, "{rpm} RPM: Saftot never steady");
        assert!(worst <= 0.4, "{rpm} RPM: fired {fired} vs Saftot {saftot} (worst {worst})");
        assert!(saw_err <= 2.5, "{rpm} RPM: SAW off 1540 − 25.6 × Saftot by {saw_err} µs");
    }
}

/// Hphidres = 1 with PIPsC = 6 and 4: the same strategy drives a synthetic EDIS-6 (3 PIPs per
/// rev) and EDIS-4 (2 per rev), and the sparks still land at Saftot. Spark only: A9L's fuel
/// calibration stays V8.
#[test]
fn a9l_drives_synthetic_edis6_and_edis4() {
    for (pipsc, v, ppr) in [(6u8, EdisVariant::Edis6, 3.0), (4, EdisVariant::Edis4, 2.0)] {
        let Some(mut cpu) = a9l_with(1, pipsc) else { return };
        let mut e = common::engine();
        start_on_dyno(&mut cpu, &mut e, 800.0);
        assert_eq!(e.ignition.kind(), IgnitionKind::Edis(v));
        assert_eq!((e.cfg.geometry.cylinders(), e.cfg.geometry.pips_per_rev()), (pipsc, ppr));
        for rpm in [800.0, 2500.0, 4000.0, 6000.0] {
            e.ctl.rpm = rpm;
            let r = run(&mut cpu, &mut e, 3.0);
            assert!((r.rpm - rpm).abs() <= rpm * 0.005 + 4.0, "PIPsC {pipsc}: ROM RPM {} at {rpm} from {ppr} PIPs per rev", r.rpm);
            let (worst, fired, saftot, compared, _) = worst_fired_vs_saftot(&mut cpu, &mut e);
            eprintln!("{v:?} {rpm} RPM: landed {fired:.3}°, Saftot {saftot}°, worst {worst:.3}° over {compared} samples");
            assert!(compared >= 10, "{v:?} {rpm} RPM: Saftot never steady");
            assert!(worst <= 0.4, "{v:?} {rpm} RPM: fired {fired} vs Saftot {saftot}");
        }
        let fires = e.ignition_status().coil_fires;
        assert_eq!(fires.len(), pipsc as usize / 2);
        let (lo, hi) = (fires.iter().min().unwrap(), fires.iter().max().unwrap());
        assert!(hi - lo <= 1, "every coil fires in turn: {fires:?}");
    }
}

/// A9L sends the same SAW whether or not the PIP carries a signature pulse. An EDIS PIP never
/// has one, so the TFI is forced here (its PIP can carry one; it misreads the SAW as SPOUT, which
/// does not matter on the dyno) and the run is split at each speed into one with and one without
/// the signature. In both, every sample has Sapw (0x29C) = 1540 − 25.6 × Saftot and a SAW on
/// HSO 5 of that width; Saftot and the SAW agree between the two within one 0.25° step of
/// Saftot (the two runs drift apart by a few instructions, so a sample can catch one of them a
/// step behind).
#[test]
fn a9l_sends_the_same_saw_with_and_without_a_signature_pip() {
    let Some(mut cpu) = a9l_with(1, 8) else { return };
    let mut e = common::engine();
    e.ctl.ignition = IgnitionChoice::Tfi;
    assert!(e.ctl.signature_pip);
    start_on_dyno(&mut cpu, &mut e, 800.0);
    // (Sapw µs, Saftot °, the latest whole HSO 5 pulse µs), sampled with the pin low.
    let saw = |cpu: &mut Cpu, e: &mut EngineSim| loop {
        let r = cpu.bus.periph.hso_records[5];
        if r.last_clear > r.last_set {
            return (cpu.bus.peek16(0x29C) as f64, common::readings(cpu).spark_adv, (r.last_clear - r.last_set) as f64 / 5.0);
        }
        run(cpu, e, 0.0002);
    };
    for (rpm, throttle) in [(800.0, 0.0), (2500.0, 0.3), (4000.0, 0.0), (6000.0, 1.0)] {
        e.ctl.rpm = rpm;
        e.ctl.throttle = throttle;
        run(&mut cpu, &mut e, 2.0);
        cpu.bus.periph.hsi_edge_log = Some(Vec::new());
        let (mut cpu2, mut e2) = (cpu.clone(), e.clone());
        e2.ctl.signature_pip = false;
        let (mut with, mut without) = (Vec::new(), Vec::new());
        for _ in 0..20 {
            run(&mut cpu, &mut e, 0.05);
            run(&mut cpu2, &mut e2, 0.05);
            with.push(saw(&mut cpu, &mut e));
            without.push(saw(&mut cpu2, &mut e2));
        }
        for (name, samples) in [("with", &with), ("without", &without)] {
            for &(sapw, saftot, hso) in samples {
                assert!((sapw - (1540.0 - 25.6 * saftot)).abs() <= 1.0, "{rpm} RPM {name}: Sapw {sapw}, Saftot {saftot}");
                assert!((hso - sapw).abs() <= 2.0 * 25.6 * 0.25 + 2.4, "{rpm} RPM {name}: SAW {hso} µs, Sapw {sapw}");
            }
        }
        // The split took: the PIP high times have the short signature pulse in one run only.
        let duty_spread = |cpu: &mut Cpu| {
            let pip: Vec<(u64, bool)> = cpu.bus.periph.hsi_edge_log.take().unwrap().into_iter().filter(|e| e.1 == 0).map(|e| (e.0, e.2)).collect();
            let highs: Vec<u64> = pip.windows(2).filter(|w| w[0].1 && !w[1].1).map(|w| w[1].0 - w[0].0).collect();
            *highs.iter().min().unwrap() as f64 / *highs.iter().max().unwrap() as f64
        };
        let (a, b) = (duty_spread(&mut cpu), duty_spread(&mut cpu2));
        assert!(a < 0.8 && b > 0.98, "{rpm} RPM: shortest/longest PIP high {a} with the signature, {b} without");
        let mean = |v: &[(f64, f64, f64)], f: fn(&(f64, f64, f64)) -> f64| v.iter().map(f).sum::<f64>() / v.len() as f64;
        let (a, b) = (mean(&with, |x| x.1), mean(&without, |x| x.1));
        eprintln!("{rpm} RPM: Saftot {a:.3}° with the signature, {b:.3}° without");
        assert!((a - b).abs() <= 0.25, "{rpm} RPM: Saftot {a} with, {b} without");
        let (a, b) = (mean(&with, |x| x.2), mean(&without, |x| x.2));
        assert!((a - b).abs() <= 25.6 * 0.25, "{rpm} RPM: SAW {a} µs with, {b} µs without");
    }
}

/// Free-running EDIS-8 at idle with the SAW wire pulled: after five bad reads the EDIS fires on
/// LOS (10° BTDC), the engine keeps running on that timing, and IDM keeps pulsing (no code 18
/// cause). With the wire back the SAW advance returns.
#[test]
fn pulling_the_saw_gives_los_at_ten_degrees_and_the_engine_keeps_running() {
    let Some(mut cpu) = a9l_with(1, 8) else { return };
    let mut e = common::engine();
    e.set_temperature(88.0);
    run(&mut cpu, &mut e, 1.0);
    e.set_mode(EngineMode::Crank);
    run(&mut cpu, &mut e, 4.0);
    assert_eq!(e.mode(), EngineMode::Run, "started free-running");
    run(&mut cpu, &mut e, 6.0);
    let st = e.ignition_status();
    assert!(st.synced && !st.los, "{st:?}");
    let idle = e.state.rpm;
    let idm_before = st.idm_pulses;
    e.ctl.faults.spark_out_open = true;
    // LOS comes at the fifth missing read (the default, [DAI]'s five cylinder events), not
    // before: step 1 ms at a time and look at the read count when it does.
    let missing_before = st.missing;
    let mut steps = 0;
    while !e.ignition_status().los {
        let before = e.ignition_status();
        assert!(before.bad_reads < 5, "five bad reads and no LOS: {before:?}");
        run(&mut cpu, &mut e, 0.001);
        steps += 1;
        assert!(steps < 500, "no LOS after 0.5 s");
    }
    let st = e.ignition_status();
    assert_eq!((st.bad_reads, st.missing - missing_before), (5, 5), "{st:?}");
    // A9L's own view of IDM: Tslidm (0x1C4, 1/1024 s) is the time since the last IDM rising edge
    // on HSI7; past Vidmtm (130) it logs code 18 (engine-sim-a9l.md §3).
    let mut tslidm_max = 0;
    for _ in 0..8 {
        for _ in 0..20 {
            run(&mut cpu, &mut e, 0.05);
            tslidm_max = tslidm_max.max(cpu.bus.peek16(0x1C4));
        }
        eprintln!("SAW open: {:.0} RPM, fired at {:?}, torque {:.0}, Tslidm max {tslidm_max}", e.state.rpm, e.out.spark_adv, e.state.torque_nm);
    }
    assert!(tslidm_max < 0x82 / 2, "the module keeps seeing IDM edges: Tslidm reached {tslidm_max}");
    let st = e.ignition_status();
    assert!(st.los && st.missing >= 5, "{st:?}");
    assert_eq!(st.fired_adv, Some(10.0));
    let landed = e.out.spark_landed.unwrap();
    assert!((landed - 10.0).abs() < 0.05, "LOS sparks land at 10° BTDC, not {landed}°");
    assert_eq!(e.mode(), EngineMode::Run);
    assert!(!e.state.stalled && e.state.rpm > 500.0, "still running at {:.0} RPM (was {idle:.0})", e.state.rpm);
    // About 4 firings per rev at idle for 8 s: each one an IDM pulse.
    let pulses = st.idm_pulses - idm_before;
    assert!(pulses as f64 > 8.0 * 4.0 * 500.0 / 60.0, "IDM still pulsing: {pulses}");
    e.ctl.faults.spark_out_open = false;
    let r = run(&mut cpu, &mut e, 2.0);
    let st = e.ignition_status();
    assert!(!st.los && (st.fired_adv.unwrap() - r.spark_adv).abs() <= 1.0, "SAW back: {st:?} vs Saftot {}", r.spark_adv);
}

/// An open coil on EDIS-8 kills its pair of cylinders: fewer firings, no IDM for them, less
/// torque on the dyno.
#[test]
fn an_open_coil_loses_its_cylinders() {
    let Some(mut cpu) = a9l_with(1, 8) else { return };
    let mut e = common::engine();
    start_on_dyno(&mut cpu, &mut e, 1500.0);
    e.ctl.throttle = 0.3;
    run(&mut cpu, &mut e, 3.0);
    let torque = e.state.torque_nm;
    let before = e.ignition_status();
    e.ctl.faults.coil_open = 0b0001; // coil A: cylinders 1 and 6
    run(&mut cpu, &mut e, 2.0);
    let after = e.ignition_status();
    assert_eq!(after.coil_fires[0], before.coil_fires[0], "coil A no longer fires");
    assert!(after.coil_fires[1] > before.coil_fires[1] + 40);
    assert!(after.misses > before.misses + 40);
    // Friction and pumping are the same at the same RPM and throttle: the drop is combustion.
    eprintln!("torque {torque:.1} -> {:.1} N·m", e.state.torque_nm);
    assert!(e.state.torque_nm < torque - 10.0, "lost torque: {torque:.1} -> {:.1}", e.state.torque_nm);
}

/// F1 through a library folder: a copy of GUFB whose `edis_from` is 4, loaded with
/// `Registry::load_dir`, keeps A9L on TFI with Hphidres 1-3 and fits an EDIS-8 at 4 (the
/// repository's GUFB, `edis_from` 1, takes EDIS at 1).
#[test]
fn a9l_selector_from_a_ledger_with_edis_from_four() {
    use eec_emu::ledger::Registry;
    if common::a9l_image().is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("eec-edis-from-four-{}", std::process::id()));
    let dir = root.join("GUFB");
    std::fs::create_dir_all(&dir).unwrap();
    let from = "edis_from      = { v = 1,";
    assert_eq!(common::gufb_text().matches(from).count(), 1);
    std::fs::write(dir.join("ledger.toml"), common::gufb_text().replacen(from, "edis_from      = { v = 4,", 1)).unwrap();
    std::fs::write(dir.join("code.sig"), common::gufb_sig()).unwrap();
    let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    std::fs::remove_dir_all(&root).unwrap();
    let l = reg.by_key(common::gufb_key()).expect("the copy");
    assert_eq!(l.profile.engine.as_ref().unwrap().ignition.edis_from, Some(4));
    for (hph, want) in [(1u8, IgnitionKind::Tfi), (2, IgnitionKind::Tfi), (3, IgnitionKind::Tfi), (4, IgnitionKind::Edis(EdisVariant::Edis8))] {
        let mut cpu = a9l_with(hph, 8).unwrap();
        let mut e = EngineSim::for_ledger(l).expect("the copy declares engine");
        run(&mut cpu, &mut e, 0.1);
        assert_eq!(e.ignition.kind(), want, "Hphidres {hph}");
        let src = e.ignition_source();
        assert_eq!((src.selector, src.calibration, e.cfg.geometry.cylinders()), (Some(hph), Some(want), 8), "Hphidres {hph}");
        // The repository's GUFB takes EDIS from 1.
        let mut stock = common::engine();
        run(&mut cpu, &mut stock, 0.1);
        assert_eq!(stock.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis8), "GUFB, Hphidres {hph}");
    }
}

/// Stock A9L stays TFI on a V8; an explicit choice overrides the calibration, and back to Auto
/// returns to it.
#[test]
fn stock_a9l_is_tfi_and_the_choice_overrides_it() {
    let Some(mut cpu) = a9l_with(0, 8) else { return };
    let mut e = common::engine();
    run(&mut cpu, &mut e, 0.2);
    assert_eq!(e.ignition.kind(), IgnitionKind::Tfi);
    assert_eq!(e.cfg.geometry.cylinders(), 8);
    let src = e.ignition_source();
    assert!(src.from_calibration && src.selector == Some(0) && src.pipsc == Some(8));
    e.ctl.ignition = IgnitionChoice::Edis6;
    run(&mut cpu, &mut e, 0.2);
    assert_eq!(e.ignition.kind(), IgnitionKind::Edis(EdisVariant::Edis6));
    assert_eq!(e.cfg.geometry.cylinders(), 6);
    assert!(!e.ignition_source().from_calibration);
    e.ctl.ignition = IgnitionChoice::Auto;
    run(&mut cpu, &mut e, 0.2);
    assert_eq!((e.ignition.kind(), e.cfg.geometry.cylinders()), (IgnitionKind::Tfi, 8));
}

/// A snapshot of a running EDIS engine runs on identically (determinism with the EDIS plant).
#[test]
fn an_edis_snapshot_runs_on_identically() {
    let Some(mut cpu) = a9l_with(1, 8) else { return };
    let mut e = common::engine();
    start_on_dyno(&mut cpu, &mut e, 2000.0);
    run(&mut cpu, &mut e, 1.0);
    let (mut cpu2, mut e2) = (cpu.clone(), e.clone());
    e.ctl.faults.spark_out_open = true;
    e2.ctl.faults.spark_out_open = true;
    run(&mut cpu, &mut e, 1.5);
    run(&mut cpu2, &mut e2, 1.5);
    assert_eq!((cpu.pc, cpu.states, cpu.stats.instructions), (cpu2.pc, cpu2.states, cpu2.stats.instructions));
    assert_eq!(cpu.bus.periph.hso_log, cpu2.bus.periph.hso_log);
    assert_eq!(e.ignition_status(), e2.ignition_status());
    assert_eq!(e.state.torque_nm.to_bits(), e2.state.torque_nm.to_bits());
}
