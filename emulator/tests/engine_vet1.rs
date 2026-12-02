//! VET1 (50a1cbf8, the 1994 Explorer 4.0's native EDIS-6 strategy with sequential injection) on
//! its own engine, the 4.0 OHV Cologne V6 its application links to, and its KOEO bench. Research:
//! `research/05-hardware-io/vet1-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is VET1.BIN from the library (`50a1cbf8/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;

/// VET1's strategy key.
const VET1: &str = "v3-50a1cbf89b0f2180";

fn vet1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(VET1.parse().unwrap()).expect("the VET1 ledger")
}

fn rel() -> String {
    let l = vet1();
    common::member_path(&l.source, &l.reference_member().image)
}

/// VET1.BIN from the library.
fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

/// The image's real path, so a session finds the ledger beside it.
fn real() -> String {
    common::corpus().join(rel()).to_str().unwrap().into()
}

fn engine() -> EngineSim {
    EngineSim::for_ledger(vet1()).expect("VET1 declares engine")
}

/// VET1.BIN on its own engine, the routines' host.
fn host() -> Option<BenchHost> {
    Some(BenchHost::new(machine_with_rom(&image()?).unwrap(), engine()))
}

fn run_text(host: &mut BenchHost, text: &str, max_s: f64) -> RoutineRun {
    let run = host.run(routine::parse(text).unwrap(), max_s);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    run
}

fn run(host: &mut BenchHost, secs: f64) {
    let s = host.run_seconds(secs);
    assert_eq!(s.watchdog_resets + s.illegal, 0, "no watchdog resets or illegal opcodes");
}

fn readings(host: &BenchHost) -> DashboardReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs, 3 s, then free.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.mode(), EngineMode::Run, "started");
}

/// The ledger loads verified with every capability ANY1 has, VET1.BIN matches it through its code
/// signature and opens through the ledger beside it, and its references are the image's bytes.
#[test]
fn vet1_ledger_loads_with_its_capabilities() {
    let reg = common::library();
    let l = vet1();
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("50a1cbf8", "VET1"));
    assert_eq!(l.profile.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0700..=0x07FF]));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), VET1);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 56, "{checked} references checked");
    let mut s = Session::with_registry((reg).clone());
    let info = s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    assert_eq!(info.get("capabilities"), Some(&Value::List(["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"].map(|c| Value::Str(c.into())).to_vec())));
}

/// The profile as traced: STI and STO on an A/D channel and LSO 5, the pump monitor on ad4 (EGO2's
/// channel), ISC and EVR on DUCE channels 0 and 1, no AM pair, six sequential injectors on HSO 0-5
/// in two banks, the SAW on HSO 8 from type byte 4 at 3 PIPs per revolution, and the engine link.
#[test]
fn vet1_profile_is_the_traced_one() {
    let p = &vet1().profile;
    let t = p.self_test.as_ref().unwrap();
    assert_eq!((t.sto_line, t.sti_line, t.sti_ad(), t.mil_bit, t.fast_digit_order), (Pin::Lso(5), Pin::Ad(11), Some((11, 480)), Some(5), [2, 3, 1]));
    let b = p.bench.as_ref().unwrap();
    assert_eq!(b.fpm.as_ref().map(|f| (f.line, f.follows)), Some((FpmLine::Ad { channel: 4, off: 480, on: 1000 }, Pin::Lso(7))));
    assert_eq!(b.occ.as_ref().unwrap().outputs, [Pin::Lso(7), Pin::Dco(1), Pin::Dco(2), Pin::Lso(1), Pin::Dco(4)]);
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Some(Pin::Dco(1)), None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3, 4, 5][..], &[0u8, 0, 0, 1, 1, 1][..], 8, 3));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.as_ref().and_then(|s| s.addr)), ("saw", Some(4), Some(0xC9FE)));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
    // The plant drives CID on HSI 6; the idle-air valve flows by the inverse of 0xCEC2: nothing
    // below column 1's duty (30 %), a fifth at 55 %, all at full duty.
    assert_eq!(e.cid_hsi, Some(6));
    assert_eq!(e.isc_flow.as_ref().map(Vec::len), Some(10));
    assert!(e.isc_flow_share(0.30) < 0.01 && (e.isc_flow_share(0.5508) - 0.1938).abs() < 1e-9 && e.isc_flow_share(1.0) == 1.0);
    // A rich sensor stays out of the self-test band (below 559 counts), the trip is at 855.
    assert!(e.inputs.ego_counts(1.0, true) > 559 && e.inputs.ego_counts(0.45, true) == 855);
    let link = vet1().description.applications.iter().find_map(|a| a.engine());
    assert_eq!(link, Some("ford-cologne-4.0-ohv-1993"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.bank_of.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], &[0u8, 0, 0, 1, 1, 1][..], 4.0));
}

/// KOEO on the bench passes: 111, separator, 111, with STI grounded on ad11 (480 counts), A/C
/// low, the 2 kHz IDM heartbeat, OCC following the five outputs and the pump monitor on ad4
/// (run koeo_bench). One step off posts the code the runs found: NDS in gear 522, TP 250 121, EVP
/// 512 335, MAF 20 counts 159.
#[test]
fn vet1_koeo_passes_on_the_bench() {
    let Some(rom) = image() else { return };
    let koeo = |ad: Option<(u8, u16)>| -> Vec<u16> {
        let mut s = Session::with_registry((common::library()).clone());
        s.execute(Command::Load { path: real(), image: rom.clone(), layout: None }).unwrap();
        s.execute(Command::Plant(PlantKind::Bench)).unwrap();
        if let Some((channel, counts)) = ad {
            s.execute(Command::SetAd { channel, counts }).unwrap();
        }
        s.execute(Command::Routine { source: RoutineSource::Builtin("koeo".into()), max_seconds: Some(120.0) }).unwrap();
        let v = s.execute(Command::Codes).unwrap();
        let fast = v.get("blocks").and_then(Value::as_list).unwrap().iter().find(|b| b.get("class").and_then(Value::as_str) == Some("fast")).expect("a fast block").clone();
        let codes: Vec<u16> = fast.get("codes").and_then(Value::as_list).unwrap().iter().map(|c| c.as_f64().unwrap() as u16).collect();
        eprintln!("{ad:?}: {codes:?}");
        codes
    };
    assert_eq!(koeo(None), [111, 10, 111]);
    for (ad, code) in [((10, 512), 522), ((7, 250), 121), ((12, 512), 335), ((6, 20), 159)] {
        assert_eq!(koeo(Some(ad)), [code, 10, 111], "{ad:?}");
    }
}

/// Hot start, then free running: the module holds the engine at its own warm idle (800 rpm in
/// neutral, [0xCA9E] = 100 x 8 rpm) and closes the loop; over 30 s of closed loop both banks' λ
/// average within 0.03 of 1 (EGO network 1071 - 480 x V: the trip at 0.45 V) and the idle-air
/// valve (DUCE 0) sits in its working range; the dashboard reads closed loop on every one of the
/// 300 samples and the engine never falls below 700 rpm. A sample that reads open is read again
/// 2 ms later, as a datalogger confirming a change would: VET1 clears chain flag R25.6 and sets it
/// again three instructions later on every pass (0xA8DC, 0xA8E8; Wrmego the same at 0x88E5 /
/// 0x88F2), and the dashboard's reading evaluates the chain at one instant, so a sample can land
/// in that window (at most 1.48 ms, about 0.08 % of the time) with the module never out of
/// closed loop (research/05-hardware-io/vet1-definition/cold-start-plant.md section 1). Whenever the RPM is steady (it moved less
/// than 1 % in the last 0.1 s) the module reads it within 2 %.
///
/// The idle-air valve flows by `[plant] isc_flow`, the inverse of the module's own transfer
/// (table 0xCEC2 against the demand 0x0316): with a valve in proportion to its duty the module
/// trimmed its idle air to the floor of the demand and dipped to about 490 rpm 36 s after the loop
/// closed (profile-trace.md section 14).
#[test]
fn vet1_starts_idles_and_closes_the_loop() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut waited = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        waited += 0.25;
        assert!(waited <= 40.0, "the loop closes within 40 s");
    }
    eprintln!("closed loop {waited} s after the dyno let go");
    let (mut lam, mut n, mut lo, mut was) = ([0.0f64; 2], 0.0, f64::MAX, host.engine.state.rpm);
    let (mut window, mut open) = (Vec::new(), 0);
    for i in 0..500 {
        run(&mut host, 0.1);
        let (e, r) = (&host.engine, readings(&host));
        assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running at {i}");
        if (e.state.rpm - was).abs() < was * 0.01 {
            assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "the module reads {} rpm, the engine {:.0}", r.rpm, e.state.rpm);
        }
        was = e.state.rpm;
        lo = lo.min(e.state.rpm);
        if i >= 200 {
            if !r.closed_loop {
                run(&mut host, 0.002);
                open += !readings(&host).closed_loop as usize;
            }
            let e = &host.engine;
            for (sum, l) in lam.iter_mut().zip(&e.state.lambda) {
                *sum += l;
            }
            n += 1.0;
            window.push(e.state.rpm);
        }
    }
    let lam = [lam[0] / n, lam[1] / n];
    window.sort_by(f64::total_cmp);
    let median = window[window.len() / 2];
    eprintln!("idle median {median:.0} rpm, lowest {lo:.0}, open loop in {open} of 300, λ {lam:.3?}, ISC {:.2}", host.engine.out.isc_duty);
    assert_eq!(open, 0, "closed loop throughout");
    assert!((780.0..840.0).contains(&median), "idle near 800 rpm: {median:.0}");
    assert!(lo > 700.0, "no idle dip: {lo:.0}");
    assert!(lam.iter().all(|l| (l - 1.0).abs() <= 0.03), "λ {lam:?}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve (DUCE 0) in its working range");
}

/// The fuel VET1 asks for is the fuel the 4.0 gets: open loop on the dyno, cold (20 °C) and hot
/// (88 °C), with the port film off, each bank's λ from the six sequential pulses
/// through the engine's injector model is what the module commanded within 3 %. VET1 turns its
/// fuel into a pulse by its own rule (fuel / 0x0176 above the breakpoint [0xC382], fuel / 0x0174
/// less 0x017A below it; profile-trace.md section 3), not ANY1's two-slope split: at 20 °C every
/// point is within 1.1 %, while the small hot pulses (2.3-3.6 ms at 88 °C, 1000-2000 rpm) come
/// out 2.2-2.7 % rich. Which term makes that is not settled (INFERENCE: the gap between the two
/// rules below the breakpoint, or a hot fuel term outside Lambse; a 3.7 ms pulse at 20 °C is 1 %
/// lean, so pulse size alone does not explain it). What
/// it commands is Lambse with its own trim of the slope word: 0x0176 is 15120 with the air at
/// 20 °C and lower hot (13464 at 1000 rpm), and the fuel is that much more than Lambse asks.
#[test]
fn vet1_fuel_asked_is_fuel_delivered() {
    let Some(rom) = image() else { return };
    let mut cold_slope = None;
    for temp in [20.0, 88.0] {
        let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        let r = run_text(&mut host, &format!("ambient 20\nwarmup 1\nengine-temp {temp}\nhold 1000\nstart\nwait 4\n"), 30.0);
        assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
        // The fuel delivered, not what burns: no port film. Named (cold-start plant, change 3): the
        // film is turned off once the engine runs, not before the start: with no film a cold
        // crank's fuel (many times stoichiometric) cannot burn, so the engine would never catch.
        host.engine.cfg.fuel_film = None;
        for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
            host.engine.ctl.rpm = rpm;
            host.engine.ctl.throttle = throttle;
            // Named (cold-start plant): hot, the slope word steps about 2 % every 2.5 s as the
            // intake air cools, and the pulse follows it about 0.25 s later, so a read just after
            // a step asks 2 % more than the pulse delivers (88 °C 1500 rpm: 0x0176 14290 against
            // the 3.12 ms pulse of 14019, stepping at 3.0 s now, 3.25 s before). A word that
            // stepped in the last 0.25 s is not yet in the pulse: the one before it is used (was:
            // the word at 3 s).
            run(&mut host, 2.75);
            let before = host.cpu.bus.peek16(0x0176);
            run(&mut host, 0.25);
            let r = readings(&host);
            assert!(!r.closed_loop, "{temp} °C {rpm} rpm: open loop");
            let slope = before as f64;
            let cold = *cold_slope.get_or_insert(slope);
            if temp < 50.0 {
                assert_eq!(slope, cold, "the slope word is not trimmed with the air at 20 °C");
            }
            for (bank, lambse) in [(0, r.lambse1), (1, host.cpu.bus.peek16(0x0326) as f64 / 32768.0)] {
                let asked = lambse * slope / cold;
                let lambda = host.engine.state.lambda[bank];
                eprintln!("{temp} °C {rpm} rpm throttle {throttle} bank {}: λ {lambda:.3}, Lambse {lambse:.3}, 0x0176 {slope}, asked {asked:.3}, pulse {:.2} ms", bank + 1, host.engine.out.inj_pw_ms[3 * bank]);
                assert!((lambda / asked - 1.0).abs() <= 0.03, "{temp} °C {rpm} rpm bank {}: λ {lambda:.3} against {asked:.3}", bank + 1);
            }
        }
    }
    assert_eq!(cold_slope, Some(15120.0));
}

/// Hot from the key alone (coolant 90 °C, intake air 35 °C, the UI's Hot), VET1 starts, closes
/// the loop within 25 s and idles: for the 60 s after the loop closes the engine runs above
/// 650 rpm in closed loop (at most one sample open), and the last 30 s sit near the module's
/// warm idle (800 rpm in neutral).
///
/// The idle-air valve flows by `[plant] isc_flow` (the inverse of the module's transfer 0xCEC2).
/// With a valve in proportion to its duty the plant passed more air at every duty than the
/// transfer expects: the module wound its idle-air integrator 0x0438 down (about -1170) until
/// the demand 0x0316 sat near its floor of [0xCA80] = 20 and the transfer's first columns gave
/// Rb2 0x0B80-0x2280; before the plant drove CID the engine stopped there about 3.75 s after the
/// loop closed (profile-trace.md section 14, run hot_start_linear). With the curve the integrator
/// trims up instead (about +1240, within its clip of [0xCA7A] = 2048) and the module learns it
/// into KAM 0x07BA (run hot_start_valve).
#[test]
fn vet1_hot_key_start_idles() {
    let Some(mut host) = host() else { return };
    host.engine.state.ect_c = 90.0;
    host.engine.state.act_c = host.engine.ctl.ambient_c + 15.0;
    let r = run_text(&mut host, "start\n", 10.0);
    assert_eq!(r.status, RunStatus::Finished);
    let mut t = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        t += 0.25;
        assert!(t <= 25.0, "the loop closes within 25 s");
    }
    let (mut lo, mut open, mut late) = (f64::MAX, 0, Vec::new());
    for i in 0..240 {
        run(&mut host, 0.25);
        // Named (N1): an open-loop reading is confirmed 0.2 ms later. Check_Timers clears Wrmego
        // (Reb.2) and sets it again a few instructions on, every pass (0x88E5, 0x88F2), and a
        // sample inside that window reads open loop with R69.5 clear (seen: Reb 0xA1, R69 0x11).
        // One such sample in 240 was allowed before; this run met two, 61 s apart, at a steady
        // 792-805 rpm. The second read tells the window from a loop that opened.
        if !readings(&host).closed_loop {
            run(&mut host, 0.0002);
        }
        let e = &host.engine;
        assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running {:.2} s after the loop closed", i as f64 * 0.25);
        lo = lo.min(e.state.rpm);
        open += !readings(&host).closed_loop as usize;
        if i >= 120 {
            late.push(e.state.rpm);
        }
    }
    late.sort_by(f64::total_cmp);
    let median = late[late.len() / 2];
    eprintln!("closed loop {t} s after the start; then lowest {lo:.0} rpm, open loop in {open} of 240, median of the last 30 s {median:.0} rpm, integrator 0x0438 {}", host.cpu.bus.peek16(0x0438) as i16);
    assert!(lo > 650.0 && open == 0, "idles: lowest {lo:.0} rpm, open loop in {open} samples");
    assert!((760.0..840.0).contains(&median), "near the warm idle: {median:.0}");
}

/// Running on the plant, VET1 syncs on the camshaft signal and stores no code: the plant drives
/// CID on HSI 6 (`[plant] driven_hsi` names it), the handler 0x64DF finds Synctr at PIPsC x 32 on
/// each rise and sets Synflg R2E.6 and Sync_up_fuel R2E.4 (0x653C), Fuel_in_sync R2E.7 follows
/// (0x7022); KAM 0x0758 (the bits of the code table 0x2A56) holds nothing and the MIL (LSO 5)
/// is off. With CID undriven the module stored 214 (CID circuit) and lit the MIL. Through the
/// 20 s TAD (LSO 0) and TAB (LSO 4) stay off: their routines are calibrated off ([0xD7D4],
/// [0xCA15], [0xC0FA], [0xCAEA] = 0; profile-trace.md section 6).
#[test]
fn vet1_syncs_on_cid_with_no_codes() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    for _ in 0..80 {
        run(&mut host, 0.25);
        assert_eq!(host.cpu.bus.periph.lso & 0x11, 0, "TAD and TAB off");
    }
    let r = readings(&host);
    let b = &host.cpu.bus;
    assert_eq!(b.peek8(0x002E) & 0xD0, 0xD0, "Synflg, Sync_up_fuel and Fuel_in_sync (R2E bits 6, 4, 7)");
    assert!(r.synced, "the dashboard reads synced");
    assert!((0..10u16).all(|i| b.peek8(0x0758 + i) == 0), "no stored code");
    assert_eq!(b.periph.lso >> 5 & 1, 0, "the MIL (LSO 5) off");
}

/// The start phase from VET1's own flags: PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop in
/// order after a hot start with the key, closed loop once.
#[test]
fn vet1_phase_follows_a_hot_start() {
    use StartPhase::*;
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 85.6\nkey off\nwait 2\nkey on\nwait 2\nkey start\nwait 40\n", 80.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let phases: Vec<StartPhase> = host.phase_history().into_iter().map(|(_, p)| p).collect();
    eprintln!("{phases:?}");
    let mut it = phases.iter();
    assert!([PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop].iter().all(|w| it.any(|g| g == w)), "{phases:?}");
    assert_eq!(phases.iter().filter(|p| **p == ClosedLoop).count(), 1, "{phases:?}");
}

/// The rev limiter in neutral (index 2 of 0xD776: cut 5200 rpm, half fuel from 4000 rpm): warm
/// and free in neutral, at full throttle the engine is held at 5200 rpm. The module's limits are
/// those speeds as PIP periods (0x0392 = 1602 and 0x0390 = 2083 ticks of 2.4 µs at 3 PIPs per
/// revolution), it cuts every other injection (Re1.1) from 4000 rpm and all fuel (Re1.0) at the
/// top, and for 8 s the engine stays between 5050 and 5300 rpm.
///
/// The all-fuel cut has no hysteresis (cold-start-plant.md section 3.2): it is set on a PIP whose
/// period and the one before are under 1602 ticks and lifts on the first one of 1602 or more,
/// 5201.8 rpm. How far the engine falls below that is the plant's: the coast with no fuel (about
/// 2454 rpm/s in neutral) over the 8 to 12 PIPs until the first cylinders burn again (the pulse,
/// then each cylinder's own intake), 76-114 rpm, so troughs of 5088-5126 rpm; the peaks are
/// to 5345 as the fuel comes back (5250-5264 on the legacy divider's wide-open vacuum, before N1). (Before the cold-start plant a closing injector's fuel burned
/// at once for its whole bank: troughs 5133-5204 and peaks to 5434.)
///
/// The PIP handler clears both bits and sets one again on every PIP (0x607C / 0x607F, then 0x60BF
/// cut or 0x60CA half fuel), so a sample with neither is read again 0.2 ms later (the window is at
/// most 61 µs): then every sample has one.
#[test]
fn vet1_rev_limit_in_neutral() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 1.0;
    run(&mut host, 2.0);
    let b = &host.cpu.bus;
    assert_eq!((b.peek16(0x0392), b.peek16(0x0390)), (1602, 2083), "the cut and half-fuel PIP periods");
    let (mut lo, mut hi, mut cuts, mut half) = (f64::MAX, 0.0f64, 0, 0);
    for _ in 0..80 {
        run(&mut host, 0.1);
        let rpm = host.engine.state.rpm;
        (lo, hi) = (lo.min(rpm), hi.max(rpm));
        let mut re1 = host.cpu.bus.peek8(0x00E1);
        if re1 & 3 == 0 {
            run(&mut host, 0.0002);
            re1 = host.cpu.bus.peek8(0x00E1);
        }
        cuts += (re1 & 1) as usize;
        half += (re1 >> 1 & 1) as usize;
    }
    eprintln!("{lo:.0}-{hi:.0} rpm, all-fuel cut in {cuts} and half fuel in {half} of 80 samples");
    // Named (N1, na-breathing.md): peaks to 5345 rpm (5250-5264 before). At wide open in neutral
    // the engine now breathes 96 kPa where the legacy divider gave 72, so with the fuel back it
    // gains speed a third faster over the same PIPs before the cut is set again; the troughs
    // (5108) are the coast's, as before.
    assert!(lo > 5050.0 && hi < 5400.0, "held at the cut: {lo:.0}-{hi:.0} rpm");
    assert!(cuts > 0 && half > 0 && cuts + half == 80, "the module cuts all fuel at the top and half below it: {cuts} + {half}");
}

/// KOEO under the engine plant (key on, engine stopped) sends 226: the EDIS key-on heartbeat is
/// not taken as IDM (as on ANY1). The plant mirrors the pump on ad4, EGO2's channel, so the
/// pump-monitor step passes. Before the T4J1 profile review the plant held a cold EGO2 on ad4
/// with the pump off and KOEO sent 542 too.
#[test]
fn vet1_koeo_with_the_engine_plant() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "stop\nwait 2\nkey cycle\nsti ground\nwait 57\n", 70.0);
    assert_eq!(r.status, RunStatus::Finished);
    let fast = host.codes().into_iter().find(|b| b.class == PulseClass::Fast).expect("a fast block");
    assert_eq!(fast.codes, [226, 10, 111]);
}

/// KOER: with STI grounded on ad11 while the engine idles warm, the module enters the running
/// self-test (VIP_flags R2A bit 5), raises the idle and sends the six-cylinder engine ID (30).
/// The slow block that carries it opens with the lamp's key-on pulse (0.02-0.4 s), read as 10.
#[test]
fn vet1_koer_enters_and_sends_the_engine_id() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\nwait 20\n", 80.0);
    assert_eq!(r.status, RunStatus::Finished);
    assert_eq!(host.cpu.bus.peek8(0x002A) & 0x20, 0x20, "KOER (R2A.5)");
    assert!(host.engine.state.rpm > 1300.0, "idle raised: {:.0}", host.engine.state.rpm);
    let blocks = host.codes();
    eprintln!("{blocks:?}");
    assert!(blocks.iter().any(|b| b.codes.contains(&30)), "engine ID 30: {blocks:?}");
}

// ------------------------------------------------------------------------------- routines_vet1

/// Runs built-in `file` on VET1's own engine headlessly, as `routines_any1` does on ANY1, and
/// checks its outcome as it came on the first run with this profile: it finishes, with `passed`
/// checks passing and the checks on `failed_lines` failing, in order.
fn routine_on_vet1(file: &str, passed: usize, failed_lines: &[usize]) {
    let Some(mut host) = host() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let run = host.run(routine::parse(text).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{file} {:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status, run.passed, fails.as_slice()), (RunStatus::Finished, passed, failed_lines), "{file}");
    assert_eq!(run.failed, failed_lines.len(), "{file}");
}

/// Every check passes: the warm idle and the restart after a heat soak.
#[test]
fn routines_vet1_hot_restart() {
    routine_on_vet1("hot-restart.routine", 3, &[]);
}

/// Every check passes: SAW wire pulled at idle, 10° from the EDIS, the engine runs on, back.
#[test]
fn routines_vet1_edis_los() {
    routine_on_vet1("edis-los.routine", 10, &[]);
}

/// The −7 °C start, the fast idle and the closed loop pass. L12 waits for 80 °C (a 300 s guard
/// since RUTH R7; at 120 s, A9L's own time, it timed out at 77.2 °C; research/05-hardware-io/
/// ataff-definition/r7-cold-start.md): the plant warms its coolant by the air the engine takes (about
/// 240 W per kg/h, engine.rs), and on the valve of `[plant] isc_flow` VET1 holds its own idle
/// target through the warm-up (800-850 rpm from about 25 s, the RPM error 0x014C under 60, the
/// integrator 0x0438 at +900, inside its clip; 19-21 kg/h), reaching 80 °C at about 131 s (run
/// cold_warmup). L16 and L17 (λ 3 s after the loop closes, and the warm idle) pass after it.
#[test]
fn routines_vet1_cold_start() {
    // RUTH R13: L11 `expect idle-error -200..400` 5 s after the -7 degC start passes, about 130 rpm
    // over the ROM's desired idle there (1536 rpm, 0x015C = 96), as the engine comes down from its
    // flare to 2343 rpm a second after the catch on the open-loop start air (valve at 88 %,
    // 74 kg/h). On the old fixed band (700-1600 rpm) it failed at 1636 rpm (N1, na-breathing.md).
    routine_on_vet1("cold-start.routine", 5, &[]);
}

/// Every check passes, L13 `expect synced` included: the plant drives CID, and the rise sets
/// Synflg R2E.6 (0x653C).
#[test]
fn routines_vet1_dyno_sweep() {
    routine_on_vet1("dyno-sweep.routine", 4, &[]);
}

/// Every check passes (RUTH R13). L22 `expect idle-error -150..200` 5 s after the restart reads
/// the engine 10 to 40 rpm over the ROM's own desired idle, then 992 rpm (byte 0x015C = 62, 16 rpm
/// a count: its after-start adders, still there 11 s after a hot start). On the old fixed band
/// (600-950 rpm), which that target was above, it failed at about 1025 rpm. Named (N1,
/// na-breathing.md): on the legacy divider the check passed at 760 rpm, 230 under the module's
/// own target: its valve passed less air than the module's transfer takes it to. With the valve
/// and the closed plate sized from the ROM's own flows the engine follows the target.
#[test]
fn routines_vet1_stall() {
    routine_on_vet1("stall.routine", 3, &[]);
}

/// L9 `expect codes pass`: 226, separator, 111 under the engine plant, as
/// [`vet1_koeo_with_the_engine_plant`] pins (the bench passes).
#[test]
fn routines_vet1_koeo() {
    routine_on_vet1("koeo.routine", 0, &[9]);
}

/// The engine runs to the end (L23). L22 `expect codes pass` reads 172, 411, 538. Since the routine
/// presses and releases the brake 10 s into KOER (as the test asks) and the plant works VET1's
/// brake switch from the pedal ([`vet1_reads_its_brake_switch`]), 536 is gone. 411 (idle speed
/// control) and 538 (insufficient rpm change in the dynamic response) came with RUTH R11's
/// friction and heat balance in place of 129 (run with the old routine on the merged build: 172,
/// 411, 538, 536); they are not traced yet. T4J1 posts the same pair for the goose timing,
/// written for ANY1's prompt ([`t4j1_koer_goose_at_its_own_prompt`]), which is the lead. Before
/// R11 the codes were 172, 129, 536, each for a reason the ROM decides (profile-trace.md section
/// 9, runs koer_*):
/// - 129 (MAF change too small in the dynamic response): the routine gooses 70.3 s after STI,
///   for ANY1's prompt; VET1 arms the test (Rd7 bits 4 and 6) and sends its one-pulse prompt at
///   70.75 s, taking its baselines (RPM to 0x03A0, MAF 0x011A to 0x03A2, 0x4BD9) while the goose
///   is on, so the MAF rise after them misses [0xD84E] = 100 counts (0x4C17). Gooses 0.75 s
///   after the prompt post neither 129 nor 538 (run koer_goose_prompt).
/// - 536 (brake not cycled): [0xC9FF] = 1 enables the brake input (port 0x0930 bit 4) and its
///   KOER check (R2B bits 4 and 5, 0x4C65-0x4C75); the routine never presses the brake. Bit 4
///   high for 2 s, 10 s into KOER, clears it (run koer_brake).
/// - 172 (bank 1 EGO not switching): STI is read on ad11, EGO1's channel (section 9); KOER lasts
///   only while STI holds ad11 below 559 counts (releasing it ends the test, R2A.5 clears: run
///   koer_sti_release), so EGO1 cannot switch during the test. How the real harness shares the
///   line is hardware (UNKNOWN).
#[test]
fn routines_vet1_koer() {
    routine_on_vet1("koer.routine", 1, &[22]);
}

/// The brake pedal works VET1's brake on/off switch (port 0x0930 bit 4, `[plant.inputs]
/// switches`): pressed, the strategy's own flag Re6.1 follows (0x807B-0x8087 with [0xC9FF] = 1,
/// profile-trace.md section 9); released, it clears.
#[test]
fn vet1_reads_its_brake_switch() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 5\nbrake 50\nwait 1\n", 30.0);
    assert_eq!(r.status, RunStatus::Finished);
    assert_eq!(host.cpu.bus.peek8(0xE6) & 0x02, 0x02, "the pedal down: Re6.1 set");
    run_text(&mut host, "brake 0\nwait 1\n", 5.0);
    assert_eq!(host.cpu.bus.peek8(0xE6) & 0x02, 0, "released: Re6.1 clear");
}

/// Every check passes: three take-offs, 25 mph, back to idle.
#[test]
fn routines_vet1_city_drive() {
    routine_on_vet1("city-drive.routine", 9, &[]);
}

/// Every check passes.
#[test]
fn routines_vet1_highway() {
    routine_on_vet1("highway.routine", 4, &[]);
}

/// Every check passes (RUTH R13): the pull runs to the engine file's rated power speed, 4200 rpm
/// on the 4.0 OHV, below the module's limiter ([`vet1_wot_pull_to_its_limiter`]).
#[test]
fn routines_vet1_wot_pull() {
    routine_on_vet1("wot-pull.routine", 4, &[]);
}

/// The module's limiter, reached by the pull with the old fixed target (`wait until rpm >= 5500`,
/// kept here as test data): in drive (Ndsflg Re3.7) the half-fuel
/// limit is 0x0390 = 1587 ticks (5250 rpm) and the cut 0x0392 = 1543 (5400 rpm), from index 3 of
/// 0xD776. Half fuel stops bank 1's pulses (every other injection in the firing order). The wait
/// times out.
///
/// Named (N1, na-breathing.md): with the engine breathing 95 kPa at wide open (72 on the legacy
/// divider) half the engine still out-pulls the road in second, so the engine climbs through the
/// half-fuel band to the all-fuel cut and the timeout finds it there at 5404 rpm (it fell back
/// to 5048 before). L17 (`expect airflow > 400` until RUTH R7, now `expect ve > 0.4`) passes at 505 kg/h, VE 0.68 (371.6
/// before), L18 passes at
/// 20.6°, and L19 `expect lambda` reads 2.5, the charges of the cut (0.4 before, the mean of a
/// cut bank and one at 0.73).
#[test]
fn vet1_wot_pull_to_its_limiter() {
    let Some(mut host) = host() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "wot-pull.routine").unwrap().1.replacen("wait until rated-pct >= 100", "wait until rpm >= 5500", 1);
    let run = run_text(&mut host, &text, 900.0);
    let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status, run.passed, fails.as_slice()), (RunStatus::Finished, 3, &[16, 19][..]));
}

/// L15 `wait until phase after-start` times out and L16 `expect phases crank after-start` fails:
/// as on ANY1, no row of VET1's startup table (0xC684) is all zero, so it has no after-start
/// phase; the crank goes to Underspeed, then Warm-up.
#[test]
fn routines_vet1_key_start() {
    routine_on_vet1("key-start.routine", 4, &[15, 16]);
}

/// Only L14 `expect phases crank after-start closed-loop` fails (the routine's strategy-neutral form since RUTH R7 (`r7-phases.md` section 4: no warm-up wait, L14 `expect phases crank after-start closed-loop`); it was L16
/// with warm-up), for the missing after-start phase (as [`routines_vet1_key_start`]); the phases seen end warm-up, closed loop.
#[test]
fn routines_vet1_cold_start_key() {
    routine_on_vet1("cold-start-key.routine", 2, &[14]);
}

/// Every check passes: cranked at wide-open throttle, VET1 shows Clear flood and does not start.
#[test]
fn routines_vet1_flood_clear() {
    routine_on_vet1("flood-clear.routine", 2, &[]);
}

/// The scan tool (scan-tool SC7): no DCL or SCP link, so no link offers codes; L3 `scan connect`
/// fails with that, and L4 `scan read codes` and L5 `scan disconnect` with no tool connected.
#[test]
fn routines_vet1_scan_codes() {
    routine_on_vet1("scan-codes.routine", 0, &[3, 4, 5]);
}

/// The link KOER: no DCL or SCP link offers codes, so L8 `scan connect` fails with that, L9
/// `scan start self-test koer` and L14 `scan disconnect` with no tool connected; L11 `work
/// switches` notes the strategy asks for none, and the engine idles on (L13 passes).
#[test]
fn routines_vet1_scan_koer() {
    routine_on_vet1("scan-koer.routine", 1, &[8, 9, 14]);
}

/// The operator's KOER switches: the strategy declares no `[self_test] koer_switches`, so the
/// step notes it asks for none and the routine finishes with no checks.
#[test]
fn routines_vet1_koer_switches() {
    routine_on_vet1("koer-switches.routine", 0, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_vet1_cover_every_builtin() {
    let src = include_str!("engine_vet1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_vet1(\"{file}\"")), "{file} has no test");
    }
}

/// CID follows the crank through a change of ignition: idling synced, an EDIS-4 (four
/// cylinders: the crank starts over at angle 0, and the six-cylinder calibration stops on it),
/// back to the calibration's EDIS-6 and the key to Start: the module syncs on CID again.
#[test]
fn vet1_resyncs_after_an_ignition_change() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 10.0);
    assert_eq!(host.cpu.bus.peek8(0x002E) & 0x40, 0x40, "synced");
    let r = run_text(&mut host, "ignition edis-4\nwait 3\nignition auto\nwait 2\nstart\n", 30.0);
    assert_eq!(r.status, RunStatus::Finished);
    let mut t = 0.0;
    while host.cpu.bus.peek8(0x002E) & 0x40 == 0 {
        run(&mut host, 0.25);
        t += 0.25;
        assert!(t <= 10.0, "synced again within 10 s (mode {:?}, {:.0} rpm)", host.engine.mode(), host.engine.state.rpm);
    }
    assert_eq!(host.engine.mode(), EngineMode::Run);
    eprintln!("synced again {t} s after the restart");
}

/// The built-in wire-fault routines (faults F2) on `BenchHost`, which has no session and so no
/// faults: L3 `fault ect open` is refused and L9 `expect fault-codes` finds no active fault. The
/// session runs them (tests/faults.rs: A9L 51, RUTH P0118 pending).
#[test]
fn routines_vet1_wire_fault_koeo() {
    routine_on_vet1("wire-fault-koeo.routine", 0, &[3, 9]);
}

/// The scan built-in on `BenchHost`: L8 `fault ect open` is refused, and L10-L13 fail with no scan
/// tool on this host.
#[test]
fn routines_vet1_wire_fault_scan() {
    routine_on_vet1("wire-fault-scan.routine", 0, &[8, 10, 11, 12, 13]);
}

/// 0-60 mph: the stopwatch stops at 60 mph and logs its time (`timer start until`).
#[test]
fn routines_vet1_zero_to_sixty() {
    routine_on_vet1("zero-to-sixty.routine", 2, &[]);
}
