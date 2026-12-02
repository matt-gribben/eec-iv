//! ANTI (GHAJ0, the 1994-96 Escort RS Cosworth's native EDIS-4 strategy with sequential
//! injection and a frequency MAP sensor) on its own engine, the Cosworth YB 2.0 turbo its
//! application links to, and its KOEO bench. Research:
//! `research/05-hardware-io/anti-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is ANTI.bin from the library (`GHAJ0/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, FpmMirror, LedgerMatch, Pin, StrategyLedger};
use eec_emu::cpu::{Cpu, Event};
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::power;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;

/// ANTI's strategy key.
const ANTI: &str = "v3-39262206ff495d80";

fn anti() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANTI.parse().unwrap()).expect("the ANTI ledger")
}

fn rel() -> String {
    let l = anti();
    common::member_path(&l.source, &l.reference_member().image)
}

/// ANTI.bin from the library.
fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

/// The image's real path, so a session finds the ledger beside it.
fn real() -> String {
    common::corpus().join(rel()).to_str().unwrap().into()
}

fn engine() -> EngineSim {
    EngineSim::for_ledger(anti()).expect("ANTI declares engine")
}

/// ANTI.bin on its own engine, the routines' host.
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

/// The stored-code bits (one per entry of the 81-code table 0x2A4C) at 0x0758-0x0762.
fn stored_code_bits(host: &BenchHost) -> Vec<u8> {
    (0..11u16).map(|i| host.cpu.bus.peek8(0x0758 + i)).collect()
}

/// The ledger loads verified with every capability ANY1, VET1 and T4J1 have, ANTI.bin matches it
/// through its code signature and opens through the ledger beside it, and its references are the
/// image's bytes.
#[test]
fn anti_ledger_loads_with_its_capabilities() {
    let reg = common::library();
    let l = anti();
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("GHAJ0", "ANTI"));
    assert_eq!(
        l.profile.capabilities,
        [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]
    );
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0694..=0x07FF]));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), ANTI);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 60, "{checked} references checked");
    let mut s = Session::with_registry((reg).clone());
    let info = s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    assert_eq!(info.get("capabilities"), Some(&Value::List(["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"].map(|c| Value::Str(c.into())).to_vec())));
}

/// The profile as traced: STI on ad11 (EGO1's channel) and STO on LSO 5; the pump monitor on ad4
/// following the pump at 480/1000 counts (read only in KOER, 0x4F1C) and no EGO2 (one HEGO); OCC
/// following the pump, the wastegate duty on HSO 6 and the canister
/// purge on DUCE 2; ISC on DUCE 0 and EVR on DUCE 1, no AM pair and no NDS; four sequential
/// injectors on HSO 0-3 in one bank; the SAW on HSO 8 from the type byte 0xCF36 at 2 PIPs per
/// revolution, the EDIS IDM resting high; MAP (HSI 2) and CID driven; and the engine link.
#[test]
fn anti_profile_is_the_traced_one() {
    let p = &anti().profile;
    let t = p.self_test.as_ref().unwrap();
    assert_eq!((t.sto_line, t.sti_line, t.sti_ad(), t.mil_bit, t.fast_digit_order), (Pin::Lso(5), Pin::Ad(11), Some((11, 480)), Some(5), [2, 3, 1]));
    let b = p.bench.as_ref().unwrap();
    assert_eq!(b.fpm, Some(FpmMirror { line: FpmLine::Ad { channel: 4, off: 480, on: 1000 }, follows: Pin::Lso(7) }), "the pump monitor on ad4");
    assert_eq!(b.occ.as_ref().unwrap().outputs, [Pin::Lso(7), Pin::Hso(6), Pin::Dco(2)]);
    assert_eq!((b.koeo_idm_half_period_states, b.koeo_idm_low_states, b.idm_hsi), (Some(1_310_400), Some(320), Some(7)));
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Some(Pin::Dco(1)), None, None));
    assert_eq!((e.ad.ego1, e.ad.ego2, e.ad.nds, e.inputs.nds_neutral_counts), (eec_emu::ledger::AnalogIn::Ad(11), None, None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3][..], &[0u8, 0, 0, 0][..], 8, 2));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.as_ref().map(|s| s.addr), e.ignition.idm_inverted), ("saw", Some(4), Some(Some(0xCF36)), true));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
    assert_eq!((e.cid_hsi, e.bp_hsi, e.driven_hsi), (Some(6), Some(2), 0b1110_0101));
    // A rich sensor stays out of the self-test band (below 559 counts), the trip is at 855.
    assert!(e.inputs.ego_counts(1.0, true) > 559 && e.inputs.ego_counts(0.45, true) == 855);
    let link = anti().description.applications.iter().find_map(|a| a.engine());
    assert_eq!(link, Some("ford-cosworth-yb-2.0-turbo"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 3, 4, 2][..], 1.993));
}

/// The KOEO codes of one bench session: the fast block's codes.
fn koeo_bench(rom: &[u8], ad: Option<(u8, u16)>) -> Vec<u16> {
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom.to_vec(), layout: None }).unwrap();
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
}

/// KOEO on the bench passes: 111, separator, 111, with STI grounded on ad11 (480 counts), A/C
/// low, the EDIS key-on IDM pulse on HSI 7, MAP at about 152 Hz on HSI 2, and OCC following the
/// pump, the wastegate duty (HSO 6) and the canister purge (DUCE 2) (run koeo_bench); KOEO does not
/// test ad4, the pump monitor's channel ([0xDB8B] = 0: runs koeo_no_fpm, koeo_fpm_high). One input off posts the code the ROM's windows give: MAF at 10 counts 159,
/// ECT at 40 counts 116 (outside 63-717) and at 20 counts 117, ACT at 20 counts 112.
#[test]
fn anti_koeo_passes_on_the_bench() {
    let Some(rom) = image() else { return };
    assert_eq!(koeo_bench(&rom, None), [111, 10, 111]);
    for (ad, code) in [((6, 10), 159), ((8, 40), 116), ((8, 20), 117), ((9, 20), 112)] {
        assert_eq!(koeo_bench(&rom, Some(ad)), [code, 10, 111], "{ad:?}");
    }
}

/// The fuel ANTI asks for is the fuel the YB gets: open loop on the dyno at 20 °C (coolant and
/// intake air), with the port film off, λ from the four sequential pulses through
/// the engine's injector model against what the module commanded (Lambse). ANTI's two slope words
/// are equal ([0xC802] = [0xC804] = 18707) and its breakpoint [0xC7B6] is 0, so the plant has one
/// slope. The module's fuel is its fuel factor 0x04EA (= constant / Lambse) times its air-charge
/// word 0x03DC, and that word per gram of the MAF's air per intake moves by about 12 % between
/// these points (the module's own charge model: profile-trace.md section 11): corrected by it, λ /
/// Lambse is the same at every point within 3.5 % (the plant's injectors are linear, as the
/// module's slope), and the plant's slope (3.75 g/s, INFERENCE) puts the mean of λ / Lambse at 1,
/// every point within 8.5 %. Each point waits for the module's transient term 0x04D0 to settle.
///
/// Re-pinned (boost B4, "ANTI reads its MAP from the plant", with the turbo linked): the band was
/// 6.5 %. On the fixed 152 Hz MAP and no turbo the charge word per gram spanned about 12 %; now
/// 2500 rpm at 20 % makes 113 kPa and 3500 rpm at 40 % 168 kPa, the word spans 9330-11030 (18 %),
/// and λ / Lambse runs 0.92-1.07 while the corrected spread is 1.5 %. The wait is new too: after
/// the 168 kPa point the 2000 rpm closed-throttle pulse starts 0x04D0 = -100 short (18 % lean at
/// 4 s) and takes 16 s to settle.
#[test]
fn anti_fuel_asked_is_fuel_delivered() {
    let Some(rom) = image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 20\nhold 1000\nstart\nwait 4\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    // The fuel delivered, not what burns: no port film. Named (cold-start plant, change 3): the
    // film is turned off once the engine runs, not before the start: with no film a cold crank's
    // fuel (many times stoichiometric) cannot burn, so the engine would never catch.
    host.engine.cfg.fuel_film = None;
    let (mut ratios, mut corrected) = (Vec::new(), Vec::new());
    for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
        host.engine.ctl.rpm = rpm;
        host.engine.ctl.throttle = throttle;
        run(&mut host, 4.0);
        // The module's transient term 0x04D0 (x 4096, added to the pulse) decays after a step,
        // halving in about 2 s: wait for it so the point is the steady fuel.
        let mut waited = 0;
        while (host.cpu.bus.peek16(0x04D0) as i16).abs() > 4 {
            run(&mut host, 1.0);
            waited += 1;
            assert!(waited < 20, "{rpm} rpm: 0x04D0 settles: {}", host.cpu.bus.peek16(0x04D0) as i16);
        }
        let r = readings(&host);
        assert!(!r.closed_loop, "{rpm} rpm: open loop");
        let lambda = host.engine.state.lambda[0];
        let air_g = host.engine.state.airflow_kgh / 3.6 / (rpm / 60.0 * 2.0);
        let charge = host.cpu.bus.peek16(0x03DC) as f64 / air_g;
        // Named (cold-start plant): at 3500 rpm and 168 kPa the module's pulse moves between
        // injections (152 of 200 one-millisecond samples differ from the latest pulse, by up to
        // 0.41 ms of 19.5), so an exact match passed or failed by the moment read, which the
        // start's catch (0.64 s or 0.66 s) moves. Within 3 % (was 0.01 ms).
        assert!((host.engine.out.inj_pw_ms[0] - r.pw_ms).abs() <= 0.03 * r.pw_ms, "the dashboard's pulse is the injector's");
        eprintln!("{rpm} rpm throttle {throttle}: λ {lambda:.3}, Lambse {:.3}, pulse {:.2} ms, 0x03DC per g {charge:.0}, MAP {:.1} kPa, 0x04D0 settled after {waited} s more", r.lambse1, r.pw_ms, host.engine.out.boost.map_or(0.0, |b| b.map_kpa));
        ratios.push(lambda / r.lambse1);
        corrected.push(lambda / r.lambse1 * charge);
    }
    let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
    let (lo, hi) = corrected.iter().fold((f64::MAX, 0.0f64), |(l, h), &c| (l.min(c), h.max(c)));
    eprintln!("λ / Lambse {ratios:.3?}, mean {mean:.3}; corrected spread {:.4}", hi / lo - 1.0);
    assert!(hi / lo - 1.0 <= 0.035, "one linear slope: {corrected:?}");
    assert!((mean - 1.0).abs() <= 0.01 && ratios.iter().all(|r| (r - 1.0).abs() <= 0.085), "{ratios:?}");
}

/// Hot start, then free running: the module holds the engine at its own warm idle (Nubase
/// [0xCFCC] = 109, 872 rpm on A9L's rpm / 8, in neutral; run eng_hot_start) and closes the loop
/// once Wrmego is set (Atmr1 20 s, [0xC7C4]) and the EGO event count 0x024C has reached [0xC7C9] =
/// 1 (0x933F-0x9347); over 30 s of closed loop λ averages within 0.03 of 1 (EGO network 1071 -
/// 480 x V: the trip at 0.45 V) and the idle-air valve (DUCE 0) sits in its working range; the
/// dashboard reads closed loop on all but at most one of the 300 samples. Whenever the RPM is
/// steady (it moved less than 1 % in the last 0.1 s) the module reads it within 2 %.
#[test]
fn anti_starts_idles_and_closes_the_loop() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut waited = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        waited += 0.25;
        assert!(waited <= 40.0, "the loop closes within 40 s");
    }
    eprintln!("closed loop {waited} s after the dyno let go");
    let (mut lam, mut n, mut lo, mut was) = (0.0f64, 0.0, f64::MAX, host.engine.state.rpm);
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
            open += !r.closed_loop as usize;
            lam += e.state.lambda[0];
            n += 1.0;
            window.push(e.state.rpm);
        }
    }
    let lam = lam / n;
    window.sort_by(f64::total_cmp);
    let median = window[window.len() / 2];
    eprintln!("idle median {median:.0} rpm, lowest {lo:.0}, open loop in {open} of 300, λ {lam:.3}, ISC {:.2}, Dsdrpm 0x015A {}", host.engine.out.isc_duty, host.cpu.bus.peek8(0x015A));
    assert!(open <= 1, "closed loop throughout: open in {open} samples");
    assert!((840.0..910.0).contains(&median), "idle near 872 rpm: {median:.0}");
    assert!(lo > 780.0, "no idle dip: {lo:.0}");
    assert!((lam - 1.0).abs() <= 0.03, "λ {lam}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve (DUCE 0) in its working range");
}

/// Hot from the key alone (coolant 90 °C, intake air 35 °C, the UI's Hot), ANTI starts, closes
/// the loop within 40 s and idles: for the 60 s after the loop closes the engine runs above
/// 780 rpm in closed loop (at most one sample open), and the last 30 s sit near the module's
/// warm idle (872 rpm in neutral).
#[test]
fn anti_hot_key_start_idles() {
    let Some(mut host) = host() else { return };
    host.engine.state.ect_c = 90.0;
    host.engine.state.act_c = host.engine.ctl.ambient_c + 15.0;
    let r = run_text(&mut host, "start\n", 10.0);
    assert_eq!(r.status, RunStatus::Finished);
    let mut t: f64 = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        t += 0.25;
        assert!(t <= 40.0, "the loop closes within 40 s");
    }
    let (mut lo, mut open, mut late) = (f64::MAX, 0, Vec::new());
    for i in 0..240 {
        run(&mut host, 0.25);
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
    eprintln!("closed loop {t} s after the start; then lowest {lo:.0} rpm, open loop in {open} of 240, median of the last 30 s {median:.0} rpm");
    assert!(lo > 780.0 && open <= 1, "idles: lowest {lo:.0} rpm, open loop in {open} samples");
    assert!((840.0..910.0).contains(&median), "near the warm idle: {median:.0}");
}

/// Running on the plant, ANTI syncs on the camshaft signal and stores no code: the plant drives
/// CID on HSI 6, the handler 0x64EB sets Synflg R2E.6 and Sync_up_fuel R2E.4 (0x6548), and
/// Fuel_in_sync R2E.7 follows; the stored-code bits 0x0758-0x0762 hold nothing and the MIL
/// (LSO 5) is off.
#[test]
fn anti_syncs_on_cid_with_no_codes() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 20.0);
    let r = readings(&host);
    let b = &host.cpu.bus;
    assert_eq!(b.peek8(0x002E) & 0xD0, 0xD0, "Synflg, Sync_up_fuel and Fuel_in_sync (R2E bits 6, 4, 7)");
    assert!(r.synced && r.fuel_in_sync, "the dashboard reads synced");
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
    assert_eq!(host.cpu.bus.periph.lso >> 5 & 1, 0, "the MIL (LSO 5) off");
}

/// The start phase from ANTI's own flags: PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop in
/// order after a hot start with the key (88 °C: Atmr1 must reach [0xC7C4] = 20 s before the loop
/// closes), closed loop once. ANTI has no after-start phase: no row of its open-loop enrichment
/// table 0xCAC2 is all zero (profile-trace.md section 7).
#[test]
fn anti_phase_follows_a_hot_start() {
    use StartPhase::*;
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nkey off\nwait 2\nkey on\nwait 2\nkey start\nwait 50\n", 80.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let phases: Vec<StartPhase> = host.phase_history().into_iter().map(|(_, p)| p).collect();
    eprintln!("{phases:?}");
    let mut it = phases.iter();
    assert!([PowerUp, Prime, KeyOn, Crank, WarmUp, ClosedLoop].iter().all(|w| it.any(|g| g == w)), "{phases:?}");
    assert_eq!(phases.iter().filter(|p| **p == ClosedLoop).count(), 1, "{phases:?}");
    assert!(!phases.contains(&AfterStart), "{phases:?}");
}

/// What the injector scheduler did over a run: each of HSO 0-3's pulses and mean width, and how
/// often the scheduler took its three paths.
#[derive(Debug)]
struct Injections {
    pulses: [u64; 4],
    width_ms: [f64; 4],
    /// 0x724F: Re5.2 clear, the main injection scheduled (0x74E9 / 0x750E).
    main: u64,
    /// 0x7266: Re5.2 set (or no pulse asked), the start time kept in the cylinder's slot instead.
    kept: u64,
    /// 0x734E: the top-up path 0x72EF schedules a pulse (0x7444).
    topup: u64,
}

/// Run `secs` as [`BenchHost::run_seconds`] does (without the phase sampler), counting the
/// scheduler's paths and the pulses on HSO 0-3.
fn injections(host: &mut BenchHost, secs: f64) -> Injections {
    let rec = |h: &BenchHost| -> Vec<(u64, u64)> { (0..4).map(|c| (h.cpu.bus.periph.hso_records[c].clears, h.cpu.bus.periph.hso_records[c].high_states)).collect() };
    let before = rec(host);
    let (mut main, mut kept, mut topup) = (0, 0, 0);
    let end = host.power.run_end(host.cpu.states, secs, host.cpu.states_per_second());
    while host.cpu.states < end {
        let slot = power::slot(&mut host.cpu, &mut host.engine, &mut host.power, None, |cpu: &mut Cpu| {
            match cpu.pc {
                0x724F => main += 1,
                0x7266 => kept += 1,
                0x734E => topup += 1,
                _ => {}
            }
            cpu.step()
        });
        assert!(!matches!(slot.event, Some(Event::Illegal { .. }) | Some(Event::WatchdogReset)), "no watchdog resets or illegal opcodes");
    }
    host.power.ran(host.cpu.states, end);
    let after = rec(host);
    let pulses: [u64; 4] = std::array::from_fn(|c| after[c].0 - before[c].0);
    let width_ms = std::array::from_fn(|c| (after[c].1 - before[c].1) as f64 / DEFAULT_STATES_PER_SECOND as f64 * 1e3 / pulses[c].max(1) as f64);
    Injections { pulses, width_ms, main, kept, topup }
}

/// The rev limit, on the dyno (the plant's own speed limit, 6400 rpm, raised to 7500 for this
/// test only), and what its fuel cut does. In state 2 the pair at 0xDAF2 (27200 / 28000) puts
/// the fuel-cut PIP period 0x03A2 at 1838 ticks (6800 rpm at 2 PIPs per revolution) and R60.0's
/// period 0x03A0 at 1785 (7000 rpm).
///
/// Rae.0 is read only at 0x721E: it sets Re5.2, and 0x724C then skips the main injection
/// (0x74E9 / 0x750E) and keeps the start time in the cylinder's slot (0x7266). The pulse last
/// delivered at each firing position, 0x04D2-0x04D9 (written at 0x7665 on the main path only),
/// stays as it was at the cut. The top-up path 0x72EF (queued at each PIP by 0x64B8 while R2e.6
/// and Re6.0 are set; Re6.0 is set when [0xC7A8] (1) is not 0, 0x99B7-0x99C2) still runs: when the
/// asked pulse 0x032A is more than [0xC7B4] / 32768 (36012: 1.099) times the delivered one
/// (0x7353-0x73BC) it schedules a pulse at the kept start time (0x7324-0x7350), its width the
/// excess but at least 0x04CA = [0xC7B2] (262) x 0xCB73 >> 16 = 208 (0x99C5-0x99CD; 0x73C6),
/// fitted to the time left by 0x73D9. Rae.0 does not open the loop (0x92B1 tests Rae.1), so
/// Lambse falls while the EGO reads lean and 0x032A climbs. So the cut is total until 0x032A
/// passes the threshold, then every injector gets one shorter pulse each cycle. Its width is not
/// the load's: at 7100 rpm the excess pulse would overrun the time left, so 0x7417-0x7426 stores
/// half the time left in 0x04E8 (177 here, 165-186 in run rev_limit; below the least width 208,
/// which the excess path never goes under) and the HSO pulse is twice that plus the dead time,
/// about 1.43 ms (0x7430-0x7437).
///
/// The test: at 6700 rpm the main path fuels in full; at 7100 rpm (Rae.0, Re5.2 and R60.0) no
/// pulse while 0x032A is below the threshold, then one top-up a cycle on each injector; at 6900
/// rpm Rae.0 without R60.0, still the top-up; back at 6700 rpm the main path and the fuel return.
/// The throttle is held at 20 %, below the underboost test's TP threshold ([0xC4EA]), so no code
/// is stored. The engine runs with its turbo taken out ([`without_turbo`]): held at 7100 rpm with
/// no fuel, the turbocharged engine's exhaust cools, the turbo slows, the air at this part throttle
/// falls about 13 % and 0x032A never passes the threshold, so the cut stays total (a dyno hold
/// only: on the road the speed falls). Named (boost B4, "ANTI reads its MAP from the plant"): the
/// throttle was 30 %, which on the turbocharged engine at 6700 rpm makes 113 kPa and opens the
/// loop for power; 20 % keeps the loop closed, as the test needs. Re-pinned with it: the top-up was
/// "about half the full width" (1.43 against 2.82 ms on the fixed 152 Hz MAP); with the plant's
/// MAP the full pulse is 4.86 ms and the top-up still 1.43 ms, since the time left fixes it.
#[test]
fn anti_rev_limit_on_the_dyno() {
    let Some(mut host) = host() else { return };
    without_turbo(&mut host);
    host.engine.cfg.max_rpm = 7500.0;
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 0.2;
    host.engine.ctl.hold_rpm = true;
    let flags = |h: &BenchHost| {
        let b = &h.cpu.bus;
        (b.peek8(0x00AE) & 1 != 0, b.peek8(0x00E5) & 4 != 0, b.peek8(0x60) & 1 != 0)
    };
    let delivered = |h: &BenchHost| -> [u16; 4] { std::array::from_fn(|i| h.cpu.bus.peek16(0x04D2 + 2 * i as u16)) };
    let ratio = host.cpu.bus.peek16(0xC7B4) as u32;
    assert_eq!((host.cpu.bus.peek8(0xC7A8), ratio, host.cpu.bus.peek16(0x04CA)), (1, 36012, 208), "the top-up's enable, threshold and least width");
    let below = |h: &BenchHost| (h.cpu.bus.peek16(0x032A) as u32) * 32768 <= delivered(h).iter().map(|&d| d as u32 * ratio).min().unwrap();
    let per_cycle = |rpm: f64, n: u64| (n as f64 - rpm / 120.0).abs() <= 2.0;

    // 6700 rpm: no cut, the main path, one full pulse a cycle.
    host.engine.ctl.rpm = 6700.0;
    run(&mut host, 3.0);
    assert_eq!((host.cpu.bus.peek16(0x03A0), host.cpu.bus.peek16(0x03A2)), (1785, 1838), "the state-2 PIP periods");
    assert_eq!(flags(&host), (false, false, false), "6700 rpm");
    let i = injections(&mut host, 1.0);
    let full = host.engine.state.fuel_gps;
    eprintln!("6700 rpm: {i:?}, plant fuel {full:.3} g/s");
    assert!(i.main > 0 && i.kept == 0 && i.topup == 0, "{i:?}");
    assert!(i.pulses.iter().all(|&n| per_cycle(6700.0, n)), "{i:?}");
    let full_ms = i.width_ms[0];
    assert!(full > 1.5, "{full:.3} g/s");

    // 7100 rpm: the cut. No pulse while 0x032A is below the threshold, the delivered pulses frozen.
    host.engine.ctl.rpm = 7100.0;
    run(&mut host, 0.1);
    assert_eq!((flags(&host).0, flags(&host).1), (true, true), "7100 rpm: Rae.0 and Re5.2");
    let frozen = delivered(&host);
    let lambse = |h: &BenchHost| h.readings().map(|r| format!("Lambse {:.3}, closed loop {}", r.lambse1, r.closed_loop)).unwrap_or_default();
    let at_cut = lambse(&host);
    let mut total = 0;
    while below(&host) {
        let i = injections(&mut host, 0.1);
        if below(&host) {
            assert!(i.main == 0 && i.kept > 0 && i.topup == 0 && i.pulses == [0; 4], "7100 rpm, 0x032A {:#06x} below the threshold: {i:?}", host.cpu.bus.peek16(0x032A));
            total += 1;
        }
        assert!(host.now_s() < 200.0 && total < 50, "0x032A reaches the threshold");
    }
    eprintln!("7100 rpm: no pulse for {total} x 0.1 s, then 0x032A {:#06x} against 0x04D2 {frozen:04x?}; {at_cut} at the cut, {} now", host.cpu.bus.peek16(0x032A), lambse(&host));
    assert!(total >= 2, "the cut is total for a while: {total} x 0.1 s");

    // Then one top-up a cycle on every injector, at the kept start times, shorter.
    for (rpm, r60) in [(7100.0, true), (6900.0, false)] {
        host.engine.ctl.rpm = rpm;
        run(&mut host, 1.0);
        let i = injections(&mut host, 1.0);
        let fuel = host.engine.state.fuel_gps;
        eprintln!("{rpm} rpm: {i:?}, plant fuel {fuel:.3} g/s");
        let fitted = host.cpu.bus.peek16(0x04E8);
        eprintln!("{rpm} rpm: 0x04E8 {fitted} against the least width 0x04CA {}", host.cpu.bus.peek16(0x04CA));
        assert_eq!(flags(&host), (true, true, r60), "{rpm} rpm");
        assert_eq!(delivered(&host), frozen, "{rpm} rpm: 0x04D2-0x04D9 stay as at the cut");
        assert!(i.main == 0 && i.kept > 0 && i.topup.abs_diff(i.kept) <= 1, "{rpm} rpm: every kept injection topped up (one may straddle the window's ends): {i:?}");
        assert!(i.pulses.iter().all(|&n| per_cycle(rpm, n)), "{rpm} rpm: {i:?}");
        assert!((104..208).contains(&fitted), "{rpm} rpm: the top-up fitted to the time left (0x7417-0x7426 stores half of it, and none under 208 before halving; the excess path gives at least 208): {fitted}");
        assert!(i.width_ms.iter().all(|&w| w > 1.2 && w < 1.7 && w < 0.5 * full_ms), "{rpm} rpm: the fitted top-up, about 1.43 ms whatever the full width: {i:?} against {full_ms:.2} ms");
        assert!(fuel < full * 0.5, "{rpm} rpm: the cut takes more than half the fuel: {fuel:.3} against {full:.3} g/s");
    }

    // Back at 6700 rpm the cut clears and the main path fuels again.
    host.engine.ctl.rpm = 6700.0;
    run(&mut host, 3.0);
    assert_eq!(flags(&host), (false, false, false), "6700 rpm again");
    let i = injections(&mut host, 1.0);
    let fuel = host.engine.state.fuel_gps;
    eprintln!("6700 rpm: {i:?}, plant fuel {fuel:.3} g/s");
    assert!(i.main > 0 && i.topup == 0 && i.pulses.iter().all(|&n| per_cycle(6700.0, n)), "{i:?}");
    assert!(fuel > 1.5, "fuel back after the cut: {fuel:.3} g/s");
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// The injector pulses each of HSO 0-3 ended over `secs`.
fn pulses_over(host: &mut BenchHost, secs: f64) -> Vec<u64> {
    let before: Vec<u64> = (0..4).map(|c| host.cpu.bus.periph.hso_records[c].clears).collect();
    run(host, secs);
    (0..4).map(|c| host.cpu.bus.periph.hso_records[c].clears - before[c]).collect()
}

/// The engine with its turbocharger taken out: the intake, throttle and manifold kept, the
/// compressor, turbine and wastegate gone (no boost, no exhaust heat to lose).
fn without_turbo(host: &mut BenchHost) {
    use eec_emu::engine::ChargedParts;
    let Some(ChargedParts::Turbo { parts, .. }) = host.engine.charged() else { panic!("ANTI's engine is turbocharged") };
    let intake = parts.intake;
    host.engine.set_charged(ChargedParts::Pass(intake));
}

/// ANTI.bin with `pokes` (address, byte) written into its calibration, on its own engine.
fn host_poked(pokes: &[(u16, u8)]) -> Option<BenchHost> {
    let mut rom = image()?;
    for &(addr, v) in pokes {
        rom[(addr - 0x2000) as usize] = v;
    }
    Some(BenchHost::new(machine_with_rom(&rom).unwrap(), engine()))
}

/// Rae.1, the limiter's second flag (0x60BC-0x60C2), is set only on a pass where the 6800 rpm test
/// does not set Rae.0 (0x60B7 jumps past it) and R60.0 (both PIP periods below 0x03A0) is still
/// set, or with R87.6 (road speed past 0xD882-0xD885, all 255: never). R60.0 clears when both
/// periods are above 0x03A4 = 0x03A0 + [0xDB02], and [0xDB02] = 0, so in state 2 (0xDAF2: 6800 /
/// 7000 rpm) Rae.1 needs one period at or above 1838 ticks right after one at or below 1785, a 3 %
/// jump in one PIP: at a steady 7100 rpm it stays clear (anti_rev_limit_on_the_dyno). Its effect,
/// run here with [0xDB02] poked to 100 (calibration changed for this test only, so 0x03A4 is 1885
/// ticks, about 6630 rpm): back at 6700 rpm after 7100 rpm Rae.1 is set and Rae.0 clear, Re1.1
/// toggles on every injection (0x71F4-0x71FD: flipped while Rae.1 is set, flipped back once it
/// clears; nothing ties it to cylinder 1) and skips the main injection it is set for (0x721B), so
/// in the firing order HSO 0, 2, 3, 1 every other injection loses its main pulse: one of the pairs
/// HSO 0 and 3 (cylinders 1 and 4) or HSO 2 and 1 (cylinders 2 and 3), whichever injection first
/// saw Rae.1. The loop opens (R69.5 at 0x92B1, Rdb.4). The cut pair still gets the top-up (the
/// fuel-cut path of anti_rev_limit_on_the_dyno) once the open-loop asked pulse 0x032A passes 1.099
/// times its pulse frozen at 7100 rpm. At 6500 rpm R60.0 clears and all four fuel again.
///
/// The engine runs with its turbo taken out, as anti_rev_limit_on_the_dyno and for its reason.
///
/// Re-pinned (boost B4, "ANTI reads its MAP from the plant"; was
/// anti_rae1_cuts_cylinders_1_and_4_with_its_hysteresis_poked): on the fixed 152 Hz MAP HSO 0 and 3
/// stopped outright. With the plant's MAP the open-loop pulse at 6700 rpm (0x032A 1058) is 1.2-1.3
/// times the cut pair's frozen one (830-883), so the cut pair gets a 1.5 ms top-up against 5.6 ms;
/// runs put the cut on HSO 2 and 1 or on HSO 0 and 3: the pair is a timing outcome, not the ROM's.
#[test]
fn anti_rae1_cuts_one_cylinder_pair_with_its_hysteresis_poked() {
    let Some(rom) = image() else { return };
    assert_eq!((rom[0xDB02 - 0x2000], rom[0xDB03 - 0x2000]), (0, 0), "[0xDB02] = 0 as shipped");
    let Some(mut host) = host_poked(&[(0xDB02, 100)]) else { return };
    without_turbo(&mut host);
    host.engine.cfg.max_rpm = 7500.0;
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 0.2;
    host.engine.ctl.hold_rpm = true;
    // Which HSO pins take the main pulse: all four, none (Rae.0: the top-up only), or one pair.
    const PAIRS: [[bool; 4]; 2] = [[false, true, true, false], [true, false, false, true]];
    for (rpm, rae, open_loop) in [(6700.0, 0u8, false), (7100.0, 1, false), (6700.0, 2, true), (6500.0, 0, false)] {
        host.engine.ctl.rpm = rpm;
        run(&mut host, 2.0);
        let mut re1 = [0u32; 2];
        for _ in 0..200 {
            host.run_seconds(0.0005);
            re1[(host.cpu.bus.peek8(0xE1) >> 1 & 1) as usize] += 1;
        }
        let i = injections(&mut host, 1.0);
        let b = &host.cpu.bus;
        let frozen: Vec<u16> = (0..4).map(|k| b.peek16(0x04D2 + 2 * k)).collect();
        eprintln!("{rpm} rpm: Rae {:02x} R60 {:02x} R69 {:02x} Rdb {:02x} 0x03A4 {} Re1.1 {re1:?} {i:?} 0x032A {} 0x04D2 {frozen:?} plant fuel {:.3} g/s", b.peek8(0xAE), b.peek8(0x60), b.peek8(0x69), b.peek8(0xDB), b.peek16(0x03A4), b.peek16(0x032A), host.engine.state.fuel_gps);
        assert_eq!((b.peek16(0x03A0), b.peek16(0x03A2), b.peek16(0x03A4)), (1785, 1838, 1885), "the state-2 periods and the poked hysteresis");
        assert_eq!(b.peek8(0xAE) & 3, rae, "{rpm} rpm: Rae.0 / Rae.1");
        assert_eq!((b.peek8(0x69) & 0x20 != 0, b.peek8(0xDB) & 0x10 != 0), (open_loop, open_loop), "{rpm} rpm: R69.5 and Rdb.4");
        assert!(i.pulses.iter().all(|&n| (n as f64 - rpm / 120.0).abs() <= 2.0), "{rpm} rpm: every injector pulses once a cycle: {i:?}");
        let main = i.width_ms.map(|w| w > 3.0);
        match rae {
            0 => assert_eq!(main, [true; 4], "{rpm} rpm: all four on the main path: {i:?}"),
            1 => assert_eq!((main, i.main), ([false; 4], 0), "{rpm} rpm: Rae.0, the top-up only: {i:?}"),
            _ => {
                assert!(PAIRS.contains(&main), "{rpm} rpm: one pair opposite in the firing order on the main path: {i:?}");
                let wide = i.width_ms.iter().cloned().fold(0.0, f64::max);
                assert!(i.width_ms.iter().zip(main).all(|(&w, m)| m || w < 0.3 * wide), "{rpm} rpm: the cut pair the top-up only: {i:?}");
                assert!(i.main > 0 && i.kept > 0 && i.main.abs_diff(i.kept) <= 2, "{rpm} rpm: half the injections kept: {i:?}");
                assert!(re1[0] > 50 && re1[1] > 50, "Re1.1 toggles: {re1:?}");
            }
        }
    }
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// Rd8.7 (0x8BB3-0x8C13), the coil-fault fuel cut. With [0xCF70] = 1 and PIPsC 4 it compares the
/// fault counters of codes 215 and 216 (0x017C + code index: 0x01A2, 0x01A3) with their store
/// limits [0xDD24] = [0xDD25] = 100; past one it puts the coil's cylinder pair ([0xCF68] = 0x0401
/// for coil A, [0xCF6A] = 0x0302 for coil B) in the word at 0x0474 ([R70 + 0xF4], the short offset
/// signed: 0x0480 - 12) and sets Rd8.7, and the scheduler (0x7203-0x7210) cuts those injectors;
/// Rd8.7 also opens the loop (0x92B7). The counters climb through 0x40F8 (codes 0x26, 0x27 from
/// 0x3D57, 0x3D5E, run only for type byte 3 or 4, with CID in the HSI mask) when the coil's miss
/// count 0x02C8 + coil (bumped at 0x6308 for a spark with no IDM edge since the last, Rd8.4) passes
/// [0xDD36]; the step is [0xDD75] / [0xDD76]. As shipped [0xDD36] = 255 (a byte count never passes
/// it) and both steps are 0 (0x4128 skips the count): an open coil sets nothing (first half). With
/// [0xDD36] = 0 and both steps 10 (calibration changed for this test only) an open coil on the
/// dyno at 1500 rpm stores its code (215 for coil A, 216 for coil B) and, once its counter passes
/// 100, cuts its pair: HSO 0 and 3 (cylinders 1 and 4) for coil A, HSO 1 and 2 (3 and 2) for B.
#[test]
fn anti_an_open_coil_cuts_its_pair_only_with_the_gates_poked() {
    let gates = [(0xDD36u16, 0u8), (0xDD75, 10), (0xDD76, 10)];
    for (poked, coil, counter, index, pair, live) in [(false, 0u8, 0x01A2u16, 38usize, 0u16, [true; 4]), (true, 0, 0x01A2, 38, 0x0401, [false, true, true, false]), (true, 1, 0x01A3, 39, 0x0302, [true, false, false, true])] {
        let Some(mut h) = host_poked(if poked { &gates } else { &[] }) else { return };
        if !poked {
            let b = &h.cpu.bus;
            assert_eq!((b.peek8(0xCF70), b.peek8(0xDD36), b.peek8(0xDD75), b.peek8(0xDD76), b.peek16(0xCF68), b.peek16(0xCF6A)), (1, 255, 0, 0, 0x0401, 0x0302), "the gates as shipped");
        }
        started_hot(&mut h);
        run(&mut h, 20.0);
        h.engine.ctl.hold_rpm = true;
        h.engine.ctl.rpm = 1500.0;
        run(&mut h, 2.0);
        h.engine.ctl.faults.coil_open = 1 << coil;
        run(&mut h, 16.0);
        let p = pulses_over(&mut h, 1.0);
        let m = &h.cpu.bus;
        let bits = stored_code_bits(&h);
        eprintln!("poked {poked} coil {coil}: counter {} Rd8 {:02x} 0x0474 {:04x} R69 {:02x} pulses {p:?} stored {bits:?}", m.peek8(counter), m.peek8(0xD8), m.peek16(0x0474), m.peek8(0x69));
        let mut want = vec![0u8; 11];
        if poked {
            want[index / 8] = 1 << (index % 8);
            assert!(m.peek8(counter) > 100, "the code counter past its limit");
        } else {
            assert_eq!(m.peek8(counter), 0, "no count as shipped");
        }
        assert_eq!((m.peek8(0xD8) & 0x80 != 0, m.peek16(0x0474)), (poked, pair), "Rd8.7 and the pair");
        assert_eq!(p.iter().map(|&n| n > 0).collect::<Vec<_>>(), live, "the injectors that pulse: {p:?}");
        assert_eq!(bits, want, "code index {index} stored only when poked");
    }
}

/// KOEO under the engine plant (key on, engine stopped) passes: 111, separator, 111. The plant's
/// EDIS key-on IDM (a 64 µs low pulse every 262 ms, the line resting high) passes the IDM step
/// and the plant's MAP wave the MAP step (run koeo_engine).
#[test]
fn anti_koeo_with_the_engine_plant() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "stop\nwait 2\nkey cycle\nsti ground\nwait 57\n", 70.0);
    assert_eq!(r.status, RunStatus::Finished);
    let fast = host.codes().into_iter().find(|b| b.class == PulseClass::Fast).expect("a fast block");
    assert_eq!(fast.codes, [111, 10, 111]);
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// The key at On with the engine stopped, then a start and a warm idle, then a stop with the
/// key left on: no code is stored, the pump (R46.7) is off and on with the engine and the pump
/// monitor (ad4, word 0x0116) follows it at 480 and 1000 counts, and BP 0x0757
/// is the MAP frequency sampled at key-on and latched (trace-4 section 1), with the KAM flag
/// 0x0744.7 set; the start leaves it (run key_on_engine). The plant drives the MAP wave from its
/// manifold through the ledger's map.curve, so at key-on, engine stopped, BP is the baro: 239
/// (29.9 inHg, 101.2 kPa, on A9L's 1/8 inHg). Re-pinned (boost B4, "ANTI reads its MAP from the
/// plant"): it was 229 (28.6 inHg), the bench's fixed 152 Hz.
#[test]
fn anti_key_on_latches_bp_and_stores_no_code() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\nwait 8\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let check = |host: &BenchHost, when: &str, pump: bool| {
        let b = &host.cpu.bus;
        eprintln!("{when}: R46 {:02x} BP {} 0x0744 {:02x}", b.peek8(0x0046), b.peek8(0x0757), b.peek8(0x0744));
        assert_eq!(stored_code_bits(host), [0; 11], "{when}: no stored code");
        assert_eq!((b.peek8(0x0757), b.peek8(0x0744) & 0x80), (239, 0x80), "{when}: BP latched at key-on");
        assert_eq!(b.peek8(0x0046) >> 7 == 1, pump, "{when}: the pump");
        assert_eq!(b.peek16(0x0116) >> 6, if pump { 1000 } else { 480 }, "{when}: the pump monitor");
    };
    check(&host, "key on 8 s", false);
    let r = run_text(&mut host, "start\nwait 30\n", 40.0);
    assert_eq!(r.status, RunStatus::Finished);
    check(&host, "warm idle", true);
    host.engine.set_mode(EngineMode::Off);
    run(&mut host, 15.0);
    assert_eq!(host.engine.state.rpm, 0.0, "stopped");
    check(&host, "stopped, key on 15 s", false);
}

/// KOER: with STI grounded on ad11 while the engine idles warm, the module enters the running
/// self-test (VIP R2A bit 5) and sends the four-cylinder engine ID (20), then 172 and 538 but not
/// 543: the KOER pump-monitor step 0x4F1C sees ad4 at 1000 counts with the pump on (run
/// koer_engine; with ad4 at 480, run koer_engine_fpm_low, it sends 543).
#[test]
fn anti_koer_enters_and_sends_the_engine_id() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\nwait 60\n", 120.0);
    assert_eq!(r.status, RunStatus::Finished);
    eprintln!("R2A {:02x} rpm {:.0}", host.cpu.bus.peek8(0x002A), host.engine.state.rpm);
    assert_eq!(host.cpu.bus.peek8(0x002A) & 0x20, 0x20, "KOER (R2A.5)");
    let blocks = host.codes();
    eprintln!("{blocks:?}");
    assert!(blocks.iter().any(|b| b.codes.contains(&20)), "engine ID 20: {blocks:?}");
    let fast: Vec<u16> = blocks.iter().filter(|b| b.class == PulseClass::Fast).flat_map(|b| b.codes.iter().copied()).collect();
    assert_eq!(fast, [172, 538], "no pump-monitor code (543): {blocks:?}");
}

/// The engine with its turbocharger taken out (the intake, throttle and manifold kept; the
/// compressor, turbine and wastegate gone) makes no boost, so above the underboost test's gates (Rpmx4 above [0xC4E8] =
/// 11000, 2750 rpm, and the TP word R90 above [0xC4EA] = 19200, 300 counts over closed) the boost
/// error stays past [0xC4E6] and ANTI logs fault 0x42 (Reb.2, 0x7D0E; 0x3F2F) and stores code
/// 352 (table index 66, 0x0760.2) within 10 s at 3800 rpm and half throttle (run hold_4000 was
/// at 4000 rpm; 3800 keeps the hold off the road-speed check's top below).
/// The same hold stores 452 (index 72, fault 0x48): the road-speed check 0x2F7A-0x2FF0 (R92.2
/// clear, [0xDC53 + 0x9F] = 1, VSS enabled Rc.5) counts 0x0310 while road speed 0x04EF is below
/// [0xDCF1] = 10, Rdc.3 is clear, the load word 0x031C is at least [0xDCF6] = 19661 (30 %) and
/// Rpmx4 is 6000-16000 (1500-4000 rpm; above 16000 0x2FA9 resets the count, so a hold at exactly
/// 4000 rpm would sit on the edge), and logs the fault once the count passes [0xDCF3] = 32; the
/// dyno has no road speed.
///
/// Named (boost B4, "ANTI reads its MAP from the plant"): before B4 the plant had no turbo on ANTI
/// and the bench's MAP sat at 152 Hz; now the engine file's turbo is fitted, so the test takes it
/// out. Re-pinned with it: 452 is new. The engine-file intake (B1's breathing, used once the
/// `[boost]` parts are fitted) gives 0x031C about 34000 (52 %) at this hold where the legacy
/// divider gave 12725 (19 %), below the check's 30 %. With the turbo in, the hold stores 353 and
/// 452, not 352.
#[test]
fn anti_without_boost_logs_underboost_352() {
    let Some(mut host) = host() else { return };
    without_turbo(&mut host);
    started_hot(&mut host);
    run(&mut host, 25.0);
    assert_eq!(stored_code_bits(&host), [0; 11], "none at idle");
    host.engine.ctl.hold_rpm = true;
    host.engine.ctl.rpm = 3800.0;
    host.engine.ctl.throttle = 0.5;
    run(&mut host, 10.0);
    let mut want = vec![0u8; 11];
    for index in [66, 72] {
        want[index / 8] |= 1 << (index % 8);
    }
    assert_eq!(stored_code_bits(&host), want, "codes 352 and 452");
    assert_eq!(anti().scalar("code_table").and_then(|s| s.reference.as_ref()).map(|r| r[72]), Some(0x0452));
    assert_eq!(anti().scalar("code_table").and_then(|s| s.reference.as_ref()).map(|r| r[66]), Some(0x0352));
}

// ------------------------------------------------------------------------------ routines_anti

/// Runs built-in `file` on ANTI's own engine headlessly, as `routines_t4j1` does on T4J1, and
/// checks its outcome as it came on the first run with this profile: it finishes, with `passed`
/// checks passing and the checks on `failed_lines` failing, in order.
fn routine_on_anti(file: &str, passed: usize, failed_lines: &[usize]) {
    let Some(mut host) = host() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let run = host.run(routine::parse(text).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{file} {:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    eprintln!("{file}: stored {:?}", stored_code_bits(&host));
    let fails: Vec<usize> = run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line > 0).map(|l| l.line).collect();
    assert_eq!((run.status, run.passed, fails.as_slice()), (RunStatus::Finished, passed, failed_lines), "{file}");
    assert_eq!(run.failed, failed_lines.len(), "{file}");
}

/// Every check passes: the warm idle and the restart after a heat soak.
#[test]
fn routines_anti_hot_restart() {
    routine_on_anti("hot-restart.routine", 3, &[]);
}

/// Every check passes: SAW wire pulled at idle, 10° from the EDIS, the engine runs on, back.
#[test]
fn routines_anti_edis_los() {
    routine_on_anti("edis-los.routine", 10, &[]);
}

/// The engine starts at −7 °C and idles. Just after the crank exit ANTI's transient fuel 0x04D0
/// adds about twice its base fuel (0x04EA x 0x03DC, at 0x6F16-0x6F2B, run cold_start_m7), and the
/// port film takes it up. L11 passes (RUTH R13): `expect idle-error -200..400` reads the engine
/// about 54 rpm above ANTI's own cold desired idle (Dsdrpm 0x015A), where the old fixed band
/// (700-1600 rpm) failed at 1603 rpm on that raised target. L12
/// waits for 80 °C: about 259 s at 10x, inside the routine's 300 s guard since RUTH R7 (at 120 s,
/// A9L's own time, it failed at 50 °C; research/05-hardware-io/ataff-definition/r7-cold-start.md).
/// The loop closes as the coolant reaches 80 °C and L16 reads λ 1.0 3 s later (L15 waits 3 s since
/// cold-start-fixes.md F6; read at the instant the loop closed, the check failed at λ 0.90:
/// on ANY1 that instant is the open-loop command plus the ROM's own idle-air step, ANY1-cold-
/// start-plant.md section 1; on ANTI it is not traced). Named (cold-start plant,
/// change 3 and torque by charge): it was 0 passed with L8, L9, L11, L12, L14, L15 and L16
/// failing, the engine flooding with no wall film (only the cold-fuel loss). From the starter
/// ANTI now starts at every temperature run, −30 °C to 90 °C (the step's start sweep).
#[test]
///
/// Named (RUTH R11, r11-plant-physics.md section 3): L16 fails, lambda 0.90. The coolant now
/// reaches 80 degC at about 115 s (the engine's own heat balance and thermal lump; 259 s before),
/// ahead of ANTI's loop, which closes at about 210 s after the start whatever the coolant
/// (as [`routines_anti_cold_start_key`] found). So L14 now waits for the loop, and L15 (since
/// RUTH R11's merge `wait until lambse >= 0.99`, the module asking for stoichiometric, in place of
/// a fixed `wait 3`) passes at once: ANTI asks for 1.0 as its loop closes, while the engine still
/// runs at 0.90 from the cold enrichment and comes in to 0.94 at 3 s and 0.99 at 6 s (runs). The
/// miss is how long ANTI's loop takes to pull the delivered mixture in, which the check shows.
fn routines_anti_cold_start() {
    routine_on_anti("cold-start.routine", 4, &[16]);
}

/// Every check passes, L13 `expect synced` included: the plant drives CID (R2E.6 at 0x6548).
#[test]
fn routines_anti_dyno_sweep() {
    routine_on_anti("dyno-sweep.routine", 4, &[]);
}

/// L13 `wait until stalled` times out and L14 fails: after 4 s at 20 % in first the car is at
/// 17.5 mph (1947 rpm), and dropped into fifth with the throttle shut the YB holds about 436 rpm
/// at 18 mph on its idle air (about 50 N·m at 49 kPa): the plant's torque at that speed keeps it
/// running (a finding on the plant's low-speed torque, not on boost).
///
/// Re-pinned (boost B4): before B4 it was the same two failures; with the turbo fitted and the
/// compressor drawing the intake's slow 60 s air state it stalled (12.3 mph at the shift, all
/// checks passing); with the compressor drawing the soaked air as it arrives (Fable's review) the
/// first-gear pull is stronger and it runs on again.
#[test]
fn routines_anti_stall() {
    // Named (N1, na-breathing.md): every check passes. The routine now waits for walking pace
    // (`wait until mph >= 8`) where it waited 4 s at 20 % throttle, which took this car to 18 mph:
    // dropped into fifth at 8 mph it stalls (L13, L14), and 5 s after the restart it idles at
    // 932 rpm (L22). Was 2 passed, [13, 14].
    routine_on_anti("stall.routine", 3, &[]);
}

/// Every check passes: KOEO under the engine plant sends 111, as
/// [`anti_koeo_with_the_engine_plant`] pins.
#[test]
fn routines_anti_koeo() {
    routine_on_anti("koeo.routine", 1, &[]);
}

/// The engine runs to the end (L23). L22 `expect codes pass` reads 172 and 538, as on T4J1: STI
/// is read on ad11, EGO1's channel, and the plant holds the line at the STI level while STI is
/// grounded, so EGO1 cannot switch (172), and the routine's goose is timed for ANY1's prompt (538).
#[test]
fn routines_anti_koer() {
    routine_on_anti("koer.routine", 1, &[22]);
}

/// Every check passes: three take-offs, 25 mph, back to idle.
#[test]
fn routines_anti_city_drive() {
    routine_on_anti("city-drive.routine", 9, &[]);
}

/// Every check passes: at the routine's 35 % throttle the turbocharged YB pulls the plant's
/// default vehicle to 65 mph, λ 1.0 in closed loop. 35 % is below the underboost test's TP
/// threshold, so no code is stored.
///
/// Re-pinned (boost B4, "ANTI reads its MAP from the plant", with the turbo fitted): it was 3
/// passed with L14, L16, L18 and L21 failing (42 mph): the plant had no turbo.
#[test]
fn routines_anti_highway() {
    routine_on_anti("highway.routine", 4, &[]);
}

/// The pull boosts: L16 reaches 5500 rpm, L17 (`expect airflow > 400` until RUTH R7, now `expect ve > 0.4`) reads 603 kg/h, VE 1.5, and L19 λ 0.8
/// (ANTI's rich boost cells); no code is stored. L18 `expect spark 10..40` reads 5.9°: the
/// module's own spark at 5500 rpm and full boost, under the routine's band, which is written for
/// any engine. The spark limit table 0xD5CC wins the min against base spark at boost loads
/// (0x053A = 2; at 4250 rpm, load 47955: limit 9.73°, base 19.75°; trace-8 section 9).
///
/// Re-pinned (boost B4, "ANTI reads its MAP from the plant", with the turbo fitted): it was 2
/// passed with L13, L16, L17 and L19 failing (147 kg/h, λ 1.0, code 352): the plant had no turbo.
/// With the compressor drawing the intake's slow 60 s air state (88 °C after `engine-temp 88`) it
/// passed every check but stored 353, the hot charge trimming ANTI's target under the spring, and
/// made 5500 rpm only at 19.9 s of 20; with the soaked air as it arrives (Fable's review) the
/// overboost is gone and the pull takes 11 s.
#[test]
fn routines_anti_wot_pull() {
    routine_on_anti("wot-pull.routine", 3, &[18]);
}

/// L15 and L16 fail: they wait for an after-start phase, which ANTI has none of (no row of its
/// enrichment table 0xCAC2 is all zero, as ANY1 and VET1; [`anti_phase_follows_a_hot_start`]).
#[test]
fn routines_anti_key_start() {
    routine_on_anti("key-start.routine", 4, &[15, 16]);
}

/// The engine starts at −7 °C from the key and idles, as in [`routines_anti_cold_start`]; L12-L14
/// fail (the routine's strategy-neutral form since RUTH R7 (`r7-phases.md` section 4: no warm-up wait, L14 `expect phases crank after-start closed-loop`); L14-L16 before): the loop closes at about 210 s, after the
/// routine's 180 s, and ANTI has no after-start phase. Named (cold-start plant, change 3): the same checks failed before, the engine flooding
/// within seconds.
#[test]
fn routines_anti_cold_start_key() {
    routine_on_anti("cold-start-key.routine", 1, &[12, 13, 14]);
}

/// Every check passes: cranked at wide-open throttle, ANTI shows Clear flood and does not start.
#[test]
fn routines_anti_flood_clear() {
    routine_on_anti("flood-clear.routine", 2, &[]);
}

/// The scan tool (scan-tool SC7): no DCL or SCP link, so no link offers codes; L3 `scan connect`
/// fails with that, and L4 `scan read codes` and L5 `scan disconnect` with no tool connected.
#[test]
fn routines_anti_scan_codes() {
    routine_on_anti("scan-codes.routine", 0, &[3, 4, 5]);
}

/// The link KOER: no DCL or SCP link offers codes, so L8 `scan connect` fails with that, L9
/// `scan start self-test koer` and L14 `scan disconnect` with no tool connected; L11 `work
/// switches` notes the strategy asks for none, and the engine idles on (L13 passes).
#[test]
fn routines_anti_scan_koer() {
    routine_on_anti("scan-koer.routine", 1, &[8, 9, 14]);
}

/// The operator's KOER switches: the strategy declares no `[self_test] koer_switches`, so the
/// step notes it asks for none and the routine finishes with no checks.
#[test]
fn routines_anti_koer_switches() {
    routine_on_anti("koer-switches.routine", 0, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_anti_cover_every_builtin() {
    let src = include_str!("engine_anti.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_anti(\"{file}\"")), "{file} has no test");
    }
}

// ------------------------------------------------------------------------------- boost B3

/// ANTI's engine with its turbo: since B4 the ledger fits it (ANTI reads manifold pressure from
/// the plant through `[plant] map_input`).
fn turbo_engine() -> EngineSim {
    let e = engine();
    assert!(matches!(e.charged(), Some(eec_emu::engine::ChargedParts::Turbo { .. })), "ANTI's engine is turbocharged");
    e
}

/// The sustained WOT boost target of column `col` (0xC5E0 row 9, cell × 256 counts at the time
/// multiplier 1.0), in kPa: the loop's counts are 897.55·inHg − 1211 (0xC5C4), and the module's
/// ECT, ACT and BP terms take 2.26 % off the cell at a hot, warm-air run (47744 run against 48850
/// from the cell at 4500 rpm: model.md §2.1).
fn wot_target_kpa(rom: &[u8], col: usize) -> f64 {
    let cell = rom[0xC5E0 + 99 + col - 0x2000] as f64;
    let counts = cell * 256.0 * 47744.0 / 48850.0;
    (counts + 1211.0) / 897.55 * 3.386389
}

/// Hot, on the dyno at `rpm`, the boost solenoid held at `duty` by the plant (`None`: the
/// module's pin): started, then the intake's air state at 30 °C (`engine-temp` set it to the
/// coolant's 93; since boost B4 the turbo's compressor draws the soaked air as it arrives, not
/// this state, so it now matters only to the engine without its turbo) and full throttle.
fn wot_host(rom: &[u8], rpm: f64, duty: Option<f64>, shut: bool) -> BenchHost {
    let mut h = BenchHost::new(machine_with_rom(rom).unwrap(), turbo_engine());
    h.engine.override_boost_duty(duty);
    h.engine.ctl.faults.wastegate_shut = shut;
    let r = run_text(&mut h, &format!("ambient 20\nwarmup 1\nengine-temp 93\nhold {rpm}\nstart\nwait 3\n"), 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    h.engine.state.act_c = 30.0;
    h.engine.ctl.throttle = 1.0;
    h
}

/// [`wot_host`], then `secs` at full throttle.
fn wot(rom: &[u8], rpm: f64, duty: Option<f64>, shut: bool, secs: f64) -> BenchHost {
    let mut h = wot_host(rom, rpm, duty, shut);
    run(&mut h, secs);
    h
}

/// Boost B3 (D8's fit anchor): on the dyno at full throttle, with the solenoid held at each base
/// duty of 0xC64E row 9 (cell / 128) from 3050 to 5000 rpm (columns 5-8 of the axis 0xD6CC:
/// 3050, 3700, 4350, 5000 rpm), the manifold settles within 10 kPa of the target the module would
/// ask there; the load 0x031C stays under 0xD302's 57344 (R92.7 would cut the duty). At 2400 rpm
/// (column 4) Garrett's turbine (GT25 0.64 A/R) has not spooled: the wastegate stays shut and the
/// manifold reaches about 141 kPa against the target's 190 (pinned: above 135 kPa, gate shut). At 51 %
/// (the spool duty) the wastegate stays shut until the manifold is within 43.3 kPa of target; duty
/// 0 gives the spring's boost; with the wastegate stuck shut at 4350 rpm the manifold peaks 40 kPa
/// or more past the target, past the overboost trip (+32.1 kPa), and the module's overboost cut
/// follows (with it the exhaust cools and the boost falls: boost B4).
#[test]
fn anti_boost_follows_the_base_duty() {
    let Some(rom) = image() else { return };
    for col in 4..=8usize {
        let rpm = 2400.0 + 650.0 * (col - 4) as f64;
        let duty = rom[0xC64E + 99 + col - 0x2000] as f64 / 128.0;
        let target = wot_target_kpa(&rom, col);
        let h = wot(&rom, rpm, Some(duty), false, 10.0);
        let b = h.engine.out.boost.expect("a charged engine");
        let load = h.cpu.bus.peek16(0x031C);
        eprintln!("{rpm} rpm, duty {duty:.3}: MAP {:.1} kPa against {target:.1}, turbo {:.0} rpm, wastegate {:.2}, charge {:.0} °C, load {load}", b.map_kpa, b.turbo_rpm, b.wastegate, b.charge_c);
        if col == 4 {
            assert!(b.map_kpa > 135.0 && b.map_kpa < target - 10.0 && b.wastegate < 0.01, "2400 rpm: turbine-limited, {:.1} kPa", b.map_kpa);
        } else {
            assert!((b.map_kpa - target).abs() <= 10.0, "{rpm} rpm: {:.1} kPa against {target:.1}", b.map_kpa);
        }
        assert!(load < 57344, "{rpm} rpm: load {load}");
    }
    // The spool duty: the wastegate shut while the manifold is more than 43.3 kPa under target.
    let target = wot_target_kpa(&rom, 7);
    let mut h = wot_host(&rom, 4350.0, Some(16712.0 / 32768.0), false);
    let mut seen = 0;
    for _ in 0..3000 {
        run(&mut h, 0.002);
        let b = h.engine.out.boost.unwrap();
        if b.map_kpa < target - 43.3 {
            seen += 1;
            assert!(b.wastegate < 0.02, "spooling at {:.1} kPa: wastegate {:.2}", b.map_kpa, b.wastegate);
        }
    }
    assert!(seen > 0, "the spool was seen");
    let spring = wot(&rom, 4350.0, Some(0.0), false, 10.0).engine.out.boost.unwrap();
    eprintln!("duty 0 at 4350 rpm: {:.1} kPa", spring.map_kpa);
    assert!(spring.boost_kpa > 30.0 && spring.map_kpa < target - 10.0, "the spring's boost: {:.1} kPa", spring.map_kpa);
    // Stuck shut, the turbine alone: the manifold peaks past the overboost trip, and the module's
    // overboost cut (Reb.6 -> Rae.0) then takes the fuel, the exhaust cools and the boost falls.
    let mut h = wot_host(&rom, 4350.0, Some(0.55), true);
    let tr = trace(&mut h, 10.0);
    let peak = tr.iter().map(|l| l.plant_kpa).fold(0.0, f64::max);
    eprintln!("wastegate shut at 4350 rpm: peak {peak:.1} kPa against {target:.1}");
    assert!(peak >= target + 40.0 && h.engine.out.boost.unwrap().wastegate == 0.0, "{peak:.1} kPa");
    assert!(tr.iter().any(|l| l.reb & 0x40 != 0 && l.rae & 1 != 0), "the overboost cut");
}

/// D8's idle rule on the YB's turbo parts: with the compressor taken out (the pass-through of its
/// `[boost]`), 800 rpm warm idle at the legacy plant's 30 % idle valve reads the legacy divider's
/// MAP within 2 kPa; the 3000 rpm closed-throttle overrun is printed beside the divider's.
#[test]
fn anti_charged_path_idles_where_the_na_plant_did() {
    use eec_emu::engine::ChargedParts;
    use eec_emu::induction::Conditions;
    let e = turbo_engine();
    let Some(ChargedParts::Turbo { parts, .. }) = e.charged() else { panic!("a turbo") };
    let pass = parts.intake;
    let divider = |valve: f64, throttle: f64, rpm: f64| {
        let a = 0.01 + 0.10 * valve + 2.0 * f64::powf(throttle, 1.5);
        a / (a + 1.6e-4 * rpm) * 101.3
    };
    let steady = |throttle: f64, rpm: f64| {
        let c = Conditions { p_amb: 101.3e3, t_amb: 300.0, t_cool: 300.0, throttle, idle: 0.3, rpm, runner: 0.0 };
        let mut p = [c.p_amb; 2];
        for _ in 0..5000 {
            p = pass.step(&c, p, 1e-3);
        }
        p[1] / 1e3
    };
    let idle = steady(0.0, 800.0);
    eprintln!("800 rpm idle {idle:.1} kPa (divider {:.1}); 3000 rpm overrun {:.1} ({:.1})", divider(0.3, 0.0, 800.0), steady(0.0, 3000.0), divider(0.3, 0.0, 3000.0));
    assert!((idle - divider(0.3, 0.0, 800.0)).abs() <= 2.0, "{idle:.1} kPa");
}

/// D5 on ANTI's wastegate solenoid (HSO 6 at 40 Hz): with the calibration's fixed duty [0xD448]
/// poked (B0 item 3: 0x4000 and 0x6000), the plant's per-step share averaged over 2 s at 4500 rpm
/// full throttle equals the pin's own high time within 1 %, and the pin's share over whole pulses
/// is 0x02E0 / 32768 (B0's 0.487 at 0x4000 was over 0.4 s of edges, part of a pulse short).
#[test]
fn anti_duty_reaches_the_actuator() {
    for word in [0x4000u16, 0x6000] {
        let [lo, hi] = word.to_le_bytes();
        let Some(mut h) = host_poked(&[(0xD448, lo), (0xD449, hi)]) else { return };
        let r = run_text(&mut h, "ambient 20\nwarmup 1\nengine-temp 93\nhold 4500\nstart\nwait 3\nthrottle 100\nwait 3\n", 60.0);
        assert_eq!(r.status, RunStatus::Finished);
        let sps = h.cpu.bus.periph.states_per_second as f64;
        // The pin's high time from its record (credited at each pulse's end, so whole pulses).
        let (from, high0) = (h.cpu.states, h.cpu.bus.periph.hso_records[6].high_states);
        let (mut sum, mut n) = (0.0, 0);
        for _ in 0..2000 {
            run(&mut h, 0.001);
            sum += h.engine.out.boost_duty.expect("ANTI names its boost solenoid");
            n += 1;
        }
        let pin = (h.cpu.bus.periph.hso_records[6].high_states - high0) as f64 / (h.cpu.states - from) as f64;
        let asked = h.cpu.bus.peek16(0x02E0) as f64 / 32768.0;
        let plant = sum / n as f64;
        eprintln!("[0xD448] {word:#06x}: asked {asked:.4}, pin {pin:.4}, plant {plant:.4} ({:.1} s)", (h.cpu.states - from) as f64 / sps);
        assert!((plant - pin).abs() <= 0.01, "plant {plant:.4} against the pin's {pin:.4}");
        assert!((pin - asked).abs() < 0.01, "the pin {pin:.4} against the ask {asked:.4}");
    }
}

/// ANTI's MAP input (`[plant] map_input`: HSI2 through 0xD2D2, role `map.curve`): the plant's
/// wave at 101.3 kPa is 154.0 Hz, and at each pressure of the curve's pairs (17, 58, 88, 105,
/// 125, 150, 175, 200, 225 kPa) the pair's own frequency within 0.1 Hz; past the top (284 kPa,
/// 255-256 Hz) it holds the top's lowest frequency, under the floor (17 kPa) the floor's highest.
#[test]
fn anti_map_input_reads_back_through_its_curve() {
    let l = anti();
    let m = l.profile.engine.as_ref().unwrap().map.as_ref().expect("ANTI's map input");
    assert_eq!(m.hsi, 2, "HSI2");
    let sps = DEFAULT_STATES_PER_SECOND as f64;
    let hz = |kpa: f64| sps / (2.0 * m.half_period(kpa, sps) as f64);
    assert!((hz(101.3) - 154.0).abs() <= 0.5, "{}", hz(101.3));
    let c = &m.curve;
    let mut seen = Vec::new();
    for &(x, y) in &c.raw[2..c.raw.len() - 1] {
        let (want_hz, kpa) = (x as f64 * c.x_scale, y as f64 * c.y_scale * c.y_si_factor / 1e3);
        assert!((hz(kpa) - want_hz).abs() <= 0.1, "{kpa:.2} kPa: {} against {want_hz:.2} Hz", hz(kpa));
        seen.push(kpa.round() as u32);
    }
    seen.reverse();
    assert_eq!(seen, [17, 58, 88, 105, 125, 150, 175, 200, 225], "the curve's pressures");
    assert!((hz(300.0) - 255.0).abs() <= 0.1 && (hz(10.0) - 114.89).abs() <= 0.1, "the ends: {} {}", hz(300.0), hz(10.0));
}

/// Key on with the engine stopped: BP 0x0757 is the MAP wave's pressure sampled at key-on, in
/// A9L's 1/8 inHg: 239 (29.9 inHg) at a baro of 101.3 kPa, 200 (25.0 inHg) at 85 kPa, the KAM flag
/// 0x0744.7 set; the MAP fault Rdc.2 stays clear and the fault counter 0x0185 at 0.
#[test]
fn anti_bp_latches_at_key_on() {
    for (baro, bp) in [(101.3, 239u8), (85.0, 200)] {
        let Some(mut host) = host() else { return };
        host.engine.cfg.baro_kpa = baro;
        let r = run_text(&mut host, "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\n", 30.0);
        assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
        // Throughout the key-on, not only at its end.
        for k in 0..16 {
            run(&mut host, 0.5);
            let b = &host.cpu.bus;
            assert_eq!((b.peek8(0xDC) & 4, b.peek8(0x0185)), (0, 0), "baro {baro} kPa, {:.1} s: no MAP fault", 0.5 * (k + 1) as f64);
        }
        let b = &host.cpu.bus;
        assert_eq!((b.peek8(0x0757), b.peek8(0x0744) & 0x80), (bp, 0x80), "baro {baro} kPa");
        assert_eq!((b.peek8(0xDC) & 4, b.peek8(0x0185)), (0, 0), "baro {baro} kPa: no MAP fault");
    }
}

/// ANTI's boost loop words, read between instructions.
#[derive(Clone, Copy, Debug)]
struct Loop {
    t: f64,
    /// 0x02F0 (measured) and 0x02E4 (target), loop counts; 0x02E6 the error; 0x02E2 the I term.
    meas: u16,
    target: u16,
    err: i16,
    i: i16,
    /// 0x02E0, the solenoid duty, 1/32768.
    duty: u16,
    /// 0x02DC, the time since the tip-in (0xFFFF once past it); 0x02EA, the early-target weight.
    since: u16,
    early: u16,
    reb: u8,
    r92: u8,
    rdc: u8,
    rae: u8,
    /// 0x02F8 in kPa (1/512 inHg) and the plant's manifold, kPa.
    ecu_kpa: f64,
    plant_kpa: f64,
    /// Injector pulses ended so far on HSO 0-3; the plant's fuel, g/s; the module's spark,
    /// degrees; its load word 0x031C.
    pulses: u64,
    fuel_gps: f64,
    spark: f64,
    load: u16,
}

/// One pass of the overboost logger (the fault-0x43 call at 0x3F25): Reb, the fault counter
/// 0x01BF, R2c and R2a as the pass reaches it.
#[derive(Clone, Copy, Debug)]
struct Pass {
    t: f64,
    reb: u8,
    count: u8,
    r2c: u8,
    r2a: u8,
}

/// Loop counts to kPa absolute (trace-8 section 7: counts = inHg x 897.55 - 1211).
fn loop_kpa(counts: u16) -> f64 {
    (counts as f64 + 1211.0) / 897.55 * 3.386389
}

fn sample(host: &BenchHost) -> Loop {
    let b = &host.cpu.bus;
    Loop {
        t: host.now_s(),
        meas: b.peek16(0x02F0),
        target: b.peek16(0x02E4),
        err: b.peek16(0x02E6) as i16,
        i: b.peek16(0x02E2) as i16,
        duty: b.peek16(0x02E0),
        since: b.peek16(0x02DC),
        early: b.peek16(0x02EA),
        reb: b.peek8(0xEB),
        r92: b.peek8(0x92),
        rdc: b.peek8(0xDC),
        rae: b.peek8(0xAE),
        ecu_kpa: b.peek16(0x02F8) as f64 / 512.0 * 3.386389,
        plant_kpa: host.engine.out.boost.map_or(0.0, |o| o.map_kpa),
        pulses: (0..4).map(|c| b.periph.hso_records[c].clears).sum(),
        fuel_gps: host.engine.state.fuel_gps,
        spark: host.readings().map_or(0.0, |r| r.spark_adv),
        load: b.peek16(0x031C),
    }
}

/// `secs` of running, sampled every 25 ms (the loop's rate).
fn trace(host: &mut BenchHost, secs: f64) -> Vec<Loop> {
    trace_passes(host, secs).0
}

/// [`trace`], and every pass of the overboost logger on the way.
fn trace_passes(host: &mut BenchHost, secs: f64) -> (Vec<Loop>, Vec<Pass>) {
    let n = (secs / 0.025).round() as usize;
    let mut passes = Vec::new();
    let mut tr = Vec::with_capacity(n);
    for _ in 0..n {
        let end = host.power.run_end(host.cpu.states, 0.025, host.cpu.states_per_second());
        while host.cpu.states < end {
            let sps = host.cpu.states_per_second() as f64;
            power::slot(&mut host.cpu, &mut host.engine, &mut host.power, None, |cpu: &mut Cpu| {
                if cpu.pc == 0x3F25 {
                    let b = &cpu.bus;
                    passes.push(Pass { t: cpu.states as f64 / sps, reb: b.peek8(0xEB), count: b.peek8(0x01BF), r2c: b.peek8(0x2C), r2a: b.peek8(0x2A) });
                }
                cpu.step()
            });
        }
        host.power.ran(host.cpu.states, end);
        tr.push(sample(host));
    }
    (tr, passes)
}

/// Hot, on the dyno at 4500 rpm with the rollers at 60 mph, the intake air at 30 °C (B3's fit;
/// ACT and ECT inside the band where 0xC512 and 0xC504 leave the target alone, checked), full
/// throttle for 15 s, the module driving the solenoid: Reb.7 (the spool band) is set from the
/// tip-in until the error 0x02E6 falls under 5324 (about 0.55 s), then stays clear; once 0x02DC
/// reaches 0xFFFF (the tip-in ramp over, 9 s) the manifold holds the module's own target within
/// 3 kPa over the last 2 s (within 0.1 kPa in the run); the I term 0x02E2 stays
/// inside its limits (-6552, +9832) and never sits at one for a second; the module's MAP 0x02F8
/// and the plant's manifold agree within 1 kPa over the last 2 s; R92.7 (load limit) and Reb.3
/// (overboost) never set, and no code is stored. Through the first 5 s above 152.9 kPa the
/// early-target weight 0x02EA stays above 16384 (0xC6BC rows 0-5) and from 3 s after the spool
/// band the manifold is within 8 kPa of that target (5 kPa in the run).
#[test]
fn anti_holds_its_target_on_a_wot_pull() {
    let Some(rom) = image() else { return };
    let mut host = wot_host(&rom, 4500.0, None, false);
    host.engine.ctl.mph = 60.0;
    let tr = trace(&mut host, 15.0);
    let r = readings(&host);
    assert!(r.ect_f <= 240.0 && r.act_f <= 145.0, "ECT {:.0} F, ACT {:.0} F inside the unity band", r.ect_f, r.act_f);
    let tip_in = tr.iter().position(|l| l.reb & 0x80 != 0).expect("Reb.7 sets");
    assert!(tip_in <= 4, "Reb.7 within 0.1 s of the tip-in: {:?}", &tr[..=tip_in]);
    let spool_end = tip_in + tr[tip_in..].iter().position(|l| l.reb & 0x80 == 0).expect("the spool band ends");
    assert!(tr[spool_end - 1].err >= 5324 && tr[spool_end].err < 5324, "Reb.7 clears with the error under 5324: {:?}", &tr[spool_end - 1..=spool_end]);
    assert!(tr[spool_end..].iter().all(|l| l.reb & 0x80 == 0), "Reb.7 stays clear");
    // The early target (anti_early_target_is_followed in the plan): through the first 5 s above
    // 152.9 kPa the weight 0x02EA is above 16384 (0xC6BC's rows 0-5), and from 3 s after the spool
    // band the manifold is within 15 kPa of that target.
    let boosted = tr.iter().position(|l| l.plant_kpa > 152.9).expect("boost");
    let five_s = boosted + 200;
    assert!(tr[boosted..five_s].iter().all(|l| l.early > 16384), "the early target's rows through the first 5 s");
    assert!(spool_end + 120 < five_s, "the spool band over in time: {:.2} s", tr[spool_end].t - tr[0].t);
    assert!(tr[spool_end + 120..five_s].iter().all(|l| (loop_kpa(l.meas) - loop_kpa(l.target)).abs() <= 8.0), "the early target followed");
    let ramp_over = tr.iter().position(|l| l.since == 0xFFFF).expect("0x02DC reaches 0xFFFF");
    eprintln!("spool band to {:.2} s, ramp over at {:.2} s", tr[spool_end].t - tr[0].t, tr[ramp_over].t - tr[0].t);
    let last = &tr[tr.len() - 80..];
    assert!(ramp_over < tr.len() - 80, "the ramp over before the last 2 s");
    for l in last {
        assert!((loop_kpa(l.meas) - loop_kpa(l.target)).abs() <= 3.0, "on target: {l:?}");
        assert!((l.ecu_kpa - l.plant_kpa).abs() <= 1.0, "0x02F8 is the plant's manifold: {l:?}");
    }
    assert!(tr.iter().all(|l| (-6552..=9832).contains(&l.i)), "the I term inside its limits");
    let pinned = tr.windows(40).any(|w| w.iter().all(|l| l.i == w[0].i && (l.i == -6552 || l.i == 9832)));
    assert!(!pinned, "the I term never held at a limit for a second");
    assert!(tr.iter().all(|l| l.r92 & 0x80 == 0 && l.reb & 0x08 == 0), "no load limit, no overboost");
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// Whether ANTI has stored `code` (as the table at 0x2A4C holds it, BCD).
fn stored(host: &BenchHost, code: u16) -> bool {
    let bcd = u16::from_str_radix(&code.to_string(), 16).unwrap();
    let table = anti().scalar("code_table").and_then(|s| s.reference.clone()).expect("the code table");
    let index = table.iter().position(|&c| c as u16 == bcd).expect("a code in the table");
    stored_code_bits(host)[index / 8] >> (index % 8) & 1 == 1
}

/// Part throttle on the dyno at 2500 rpm, up to 50 counts above closed (R90 / 64): the base duty's
/// rows 0-1 (0xC64E) give no duty and the manifold stays under baro (a little past 50 counts the
/// duty interpolates into row 2: 188 / 32768 at 51 in the run).
#[test]
fn anti_part_throttle_makes_no_boost() {
    let Some(rom) = image() else { return };
    let mut h = wot_host(&rom, 2500.0, None, false);
    h.engine.ctl.throttle = 0.067;
    let tr = trace(&mut h, 5.0);
    let counts = h.cpu.bus.peek16(0x90) as f64 / 64.0;
    eprintln!("TP {counts:.1} counts above closed");
    assert!((45.0..=50.0).contains(&counts), "TP {counts:.1} counts above closed");
    assert!(tr[tr.len() - 80..].iter().all(|l| l.duty == 0 && l.plant_kpa < 101.3), "no duty, no boost: {:?}", tr.last());
}

/// The overboost cut at `rpm`, hot on the dyno with the rollers at 60 mph and the intake air at
/// 30 °C: 10 s at full throttle on target, then the wastegate stuck shut. Reb.3 sets with the
/// manifold past the target by more than 8520 counts (32 kPa); Reb.6 and the fuel cut (Rae.0)
/// follow, the injectors stop while it holds (no pulse, no fuel), the module's spark and solenoid
/// duty go on as before the cut, and code 353 is stored. Reb.6 needs the fault-0x43 counter
/// 0x01BF past [0xDD41] = 250: it fills 15 a failing pass (0x40F8), so Reb.6 comes on the 17th
/// failing pass after Reb.3 (about 0.55 s). R2c.3, which would make one failing pass enough
/// (trace-8 section 2: 13.7 ms in B0's run), stays clear: 0x2BA1 sets it only with R2a.3, which a
/// plain start leaves clear (R2a 0x04 here; the KOER-exit reboot 0x5149 sets R2a.3, INFERENCE for
/// B0's run). The cut takes the exhaust's heat, the boost falls, and Reb.6 clears once the
/// manifold is under target + 25.9 kPa (+6882 counts, the release -3441 on the halved error);
/// with the wastegate still shut the boost builds again and the cut repeats.
fn overboost_cuts_fuel(rpm: f64) {
    let Some(rom) = image() else { return };
    let mut h = wot_host(&rom, rpm, None, false);
    h.engine.ctl.mph = 60.0;
    run(&mut h, 10.0);
    assert!(!stored(&h, 353), "{rpm} rpm: no overboost on target");
    h.engine.ctl.faults.wastegate_shut = true;
    let (tr, passes) = trace_passes(&mut h, 4.0);
    // Pass by pass: the counter fills 15 a failing pass and Reb.6 sets on the 17th.
    let first = passes.iter().position(|p| p.reb & 0x08 != 0).expect("Reb.3 on a pass");
    let on = passes.iter().position(|p| p.reb & 0x40 != 0).expect("Reb.6 on a pass");
    assert!(passes.iter().all(|p| p.r2c & 0x08 == 0 && p.r2a & 0x08 == 0), "{rpm} rpm: R2c.3 and R2a.3 clear");
    assert!(passes[first..on].windows(2).all(|w| w[1].count == w[0].count.saturating_add(15)), "{rpm} rpm: +15 a failing pass: {:?}", &passes[first..=on]);
    // Read at the logger's entry: the 17th failing pass takes the count to 255 and the next entry
    // sees Reb.6.
    assert_eq!((on - first, passes[on].count), (17, 255), "{rpm} rpm: Reb.6 after the 17th failing pass: {:?}", &passes[first..=on]);
    eprintln!("{rpm} rpm: Reb.3 to Reb.6 {:.3} s", passes[on].t - passes[first].t);
    let trip = tr.iter().position(|l| l.reb & 0x08 != 0).expect("Reb.3");
    assert!(tr[trip.saturating_sub(1)..=trip].iter().any(|l| l.meas as i32 > l.target as i32 + 8520), "{rpm} rpm: Reb.3 past target + 8520: {:?}", &tr[trip.saturating_sub(1)..=trip]);
    let cut = tr.iter().position(|l| l.reb & 0x40 != 0).expect("Reb.6");
    eprintln!("{rpm} rpm: Reb.3 at {:.2} s, Reb.6 {:.2} s later", tr[trip].t - tr[0].t, tr[cut].t - tr[trip].t);
    assert!(cut > trip, "{rpm} rpm: Reb.6 after Reb.3");
    // Under the cut: no pulse in a sample window once the one before is under it too (the last
    // pulse before the cut has ended), and the plant's fuel (measured over the last engine
    // cycle) gone 100 ms in.
    assert!(tr.windows(5).any(|w| w.iter().all(|l| l.rae & 1 != 0 && l.reb & 0x40 != 0)), "{rpm} rpm: the cut holds 125 ms");
    for w in tr.windows(5) {
        if w.iter().all(|l| l.rae & 1 != 0 && l.reb & 0x40 != 0) {
            assert!(w[4].pulses == w[1].pulses && w[4].fuel_gps < 0.05, "{rpm} rpm: the injectors stop under the cut: {w:?}");
        }
    }
    for w in tr.windows(2) {
        if w[0].reb & 0x40 != 0 && w[1].reb & 0x40 == 0 {
            assert!((w[1].meas as i32) < w[1].target as i32 + 6882, "{rpm} rpm: Reb.6 releases under target + 25.9 kPa: {w:?}");
        }
    }
    assert!(tr[cut..].iter().filter(|l| l.reb & 0x40 != 0).all(|l| l.duty > 0), "{rpm} rpm: the solenoid still driven");
    // The cut is fuel only: the spark and the duty move no more across its onset than in the
    // sample before (the PI's own step).
    let step = |a: &Loop, b: &Loop| ((a.duty as i32 - b.duty as i32).abs(), (a.spark - b.spark).abs());
    let (d0, s0) = step(&tr[cut - 1], &tr[cut - 2]);
    let (d1, s1) = step(&tr[cut], &tr[cut - 1]);
    assert!(d1 <= d0 + 600 && s1 <= s0 + 1.0, "{rpm} rpm: duty and spark unchanged by the cut: {:?}", &tr[cut - 2..=cut]);
    let peak = tr[..cut + 1].iter().map(|l| l.plant_kpa).fold(0.0, f64::max);
    let low = tr[cut..].iter().map(|l| l.plant_kpa).fold(f64::MAX, f64::min);
    assert!(peak - low > 20.0, "{rpm} rpm: the cut takes the boost down: {peak:.1} -> {low:.1} kPa");
    let releases = tr.windows(2).filter(|w| w[0].reb & 0x40 != 0 && w[1].reb & 0x40 == 0).count();
    assert!(releases >= 1, "{rpm} rpm: the cut releases");
    assert!(tr.iter().all(|l| l.r92 & 0x80 == 0), "{rpm} rpm: no load limit (load under 0xD302)");
    assert!(stored(&h, 353), "{rpm} rpm: code 353");
}

#[test]
fn anti_overboost_cuts_fuel() {
    overboost_cuts_fuel(4500.0);
}

/// The same at 3500 rpm, below 4200 rpm, where 0xD302's 57344 is within the MAF's reach: the load
/// stays under it (48456 in the run) and the order is the same, Reb.3 then Reb.6.
#[test]
fn anti_overboost_below_4200_rpm() {
    overboost_cuts_fuel(3500.0);
}

/// The load limit, with 0xD302 poked flat at 32768 (1.0; calibration changed for this test only):
/// at full throttle the load passes it, R92.7 sets about 0.5 s after the tip-in, the loop goes
/// off (duty 0, I 0) and the boost falls to the spring's (about 148 kPa); it stays off through part
/// throttle and back at full throttle (latched until a restart). Code 128 is stored, and 352 with
/// it: the loop-off exit returns before the over/underboost test, so Reb.2, set at the moment the
/// loop went off (the spool's error), stays set and its counter fills (boost-model.md §2.1).
#[test]
fn anti_load_limit_latches_the_loop_off() {
    let Some(mut rom) = image() else { return };
    for k in 0..7 {
        let a = 0xD302 + 4 * k + 2 - 0x2000;
        rom[a] = 0x00;
        rom[a + 1] = 0x80;
    }
    let mut h = wot_host(&rom, 4500.0, None, false);
    h.engine.ctl.mph = 60.0;
    let tr = trace(&mut h, 6.0);
    let off = tr.iter().position(|l| l.r92 & 0x80 != 0).expect("R92.7");
    let over = tr.iter().position(|l| l.load >= 32768).expect("the load past the curve");
    eprintln!("R92.7 at {:.2} s, {:.3} s after the load passed the curve", tr[off].t - tr[0].t, tr[off].t - tr[over].t);
    // 100 ms past the deadline ([0xDE12]) and two failing passes, and a sample's 25 ms.
    assert!(off > over && tr[off].t - tr[over].t <= 0.2, "R92.7 about 100 ms and two passes after the load passed the curve");
    assert!(tr[off + 4..].iter().all(|l| l.r92 & 0x80 != 0 && l.duty == 0 && l.i == 0), "the loop off and latched");
    let spring = tr.last().unwrap().plant_kpa;
    assert!((140.0..160.0).contains(&spring), "the spring's boost: {spring:.1} kPa");
    h.engine.ctl.throttle = 0.2;
    let part = trace(&mut h, 3.0);
    h.engine.ctl.throttle = 1.0;
    let again = trace(&mut h, 3.0);
    assert!(part.iter().chain(&again).all(|l| l.r92 & 0x80 != 0 && l.duty == 0), "latched through part throttle and back");
    assert!((again.last().unwrap().plant_kpa - spring).abs() < 3.0, "the spring's boost again");
    assert!(stored(&h, 128) && stored(&h, 352), "codes 128 and 352: {:?}", stored_code_bits(&h));
}

/// The MAP sensor unplugged at full throttle on target: no edges on HSI2, so Rdc.2 (the MAP fault)
/// sets about 0.2 s later (154 ms and a pass), the loop goes off (duty 0, I 0), the boost falls to
/// the spring's, code 126 is stored, and 0x02F8 and 0x02F0 hold their last values (no edges: Rab
/// stays 0 and 0x7927 skips the update; the period in flight when the wave stops may still land
/// in the first pass, within 1 kPa of before). Plugged back in: while Rdc.2 is
/// still set 0x02F8 reads the substitute 15296 (101.2 kPa; the Rdc.2 branch 0x7E2F-0x7E47), then
/// Rdc.2 clears (11 passing passes of 0x21E6, about 0.3 s) and 0x02F8 follows the plant again.
/// Second case: HSI2 driven directly at 90 Hz (below 96.5 Hz, under 0xD2D2's floor of 114.9 Hz,
/// which the plant's wave never goes below): Rdc.2 stays set and 0x02F8 = 15296 throughout.
#[test]
fn anti_map_fault_turns_the_loop_off() {
    let Some(rom) = image() else { return };
    let mut h = wot_host(&rom, 4500.0, None, false);
    h.engine.ctl.mph = 60.0;
    run(&mut h, 10.0);
    let before = sample(&h);
    h.engine.ctl.faults.map_open = true;
    let tr = trace(&mut h, 3.0);
    let fault = tr.iter().position(|l| l.rdc & 4 != 0).expect("Rdc.2");
    eprintln!("Rdc.2 at {:.3} s", tr[fault].t - before.t);
    assert!((0.15..=0.25).contains(&(tr[fault].t - before.t)), "Rdc.2 after 154 ms and a pass");
    assert!(tr[fault + 1..].iter().all(|l| l.rdc & 4 != 0 && l.duty == 0 && l.i == 0), "the loop off: {:?}", &tr[fault..fault + 2]);
    // The last period in flight when the wave stops can still land in the first pass after.
    assert!((tr[0].ecu_kpa - before.ecu_kpa).abs() < 1.0, "the last update from the edges in flight");
    assert!(tr.iter().all(|l| l.meas == tr[0].meas && (l.ecu_kpa - tr[0].ecu_kpa).abs() < 1e-9), "0x02F0 and 0x02F8 hold");
    let spring = tr.last().unwrap().plant_kpa;
    assert!((140.0..160.0).contains(&spring), "the spring's boost: {spring:.1} kPa");
    assert!(stored(&h, 126), "code 126");
    h.engine.ctl.faults.map_open = false;
    let back = trace(&mut h, 5.0);
    let clear = back.iter().position(|l| l.rdc & 4 == 0).expect("Rdc.2 clears");
    eprintln!("Rdc.2 clears {:.3} s after the edges return", back[clear].t - back[0].t + 0.025);
    assert!((4..=24).contains(&clear), "about 11 passes");
    assert!(back[1..clear].iter().all(|l| (l.ecu_kpa - 15296.0 / 512.0 * 3.386389).abs() < 1e-9), "the substitute while Rdc.2 holds: {:?}", &back[..clear]);
    assert!(back[back.len() - 20..].iter().all(|l| (l.ecu_kpa - l.plant_kpa).abs() <= 1.0), "0x02F8 follows the plant");

    // HSI2 at 90 Hz, the plant's wave stopped.
    let mut h = wot_host(&rom, 4500.0, None, false);
    h.engine.ctl.mph = 60.0;
    run(&mut h, 10.0);
    h.engine.ctl.faults.map_open = true;
    run(&mut h, 1.0);
    h.cpu.bus.periph.set_hsi_square_wave(2, (DEFAULT_STATES_PER_SECOND as f64 / 180.0).round() as u64);
    let tr = trace(&mut h, 2.0);
    let substitute = 15296.0 / 512.0 * 3.386389;
    assert!(tr[8..].iter().all(|l| l.rdc & 4 != 0 && l.duty == 0 && (l.ecu_kpa - substitute).abs() < 1e-9), "90 Hz: the substitute held");
}

/// The ACT sensor open (its A/D line, ad9, at the rail) at full throttle on target: the ACT fault
/// (Rdc.5) sets, Reb.1 with it, and the target 0x02E4 falls to the fallback 24576 (97.3 kPa);
/// code 113 is stored. The fallback is under the spring's boost, so the overboost cut follows
/// (353), as it would on the car with this spring (the spring is a fit: trace-8 section 8).
#[test]
fn anti_sensor_fault_drops_the_target() {
    let Some(rom) = image() else { return };
    let mut h = wot_host(&rom, 4500.0, None, false);
    h.engine.ctl.mph = 60.0;
    run(&mut h, 10.0);
    h.cpu.bus.periph.ad_hold = Some((9, 1023));
    let tr = trace(&mut h, 3.0);
    let fault = tr.iter().position(|l| l.reb & 0x02 != 0).expect("Reb.1");
    assert!(fault <= 20, "Reb.1 within 0.5 s");
    assert!(tr[fault..].iter().all(|l| l.reb & 0x02 != 0 && l.rdc & 0x20 != 0 && l.target == 24576), "the fallback target: {:?}", tr[fault]);
    assert!(stored(&h, 113), "code 113");
    assert!(stored(&h, 353), "the overboost cut follows: code 353");
}

/// `fault map-open on` in a routine unplugs the MAP sensor: at idle the module sees no edges on
/// HSI2, sets Rdc.2 and stores code 126; the switch is put back when the routine ends.
#[test]
fn anti_routine_unplugs_the_map_sensor() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let r = run_text(&mut host, "wait 5\nfault map-open on\nwait 3\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    assert!(stored(&host, 126), "code 126");
    assert!(!host.engine.ctl.faults.map_open, "put back at the end");
}

/// The rev limiter on the engine as shipped, turbo fitted ([`anti_rev_limit_on_the_dyno`] takes it
/// out). Held at 7100 rpm at 20 % throttle: a few main pulses before Rae.0 sets (and, with some
/// fits, top-ups for about a second on the injectors whose frozen pulses are the shorter), then the
/// cut takes the exhaust's heat, the turbo
/// slows (by a third or more), the manifold and the air fall, and with Lambse at its rich clip
/// (0.75) the asked pulse 0x032A stays under 1.099 times the frozen pulses: the cut is total, a
/// dyno hold only (on the road the speed falls). Back at 6700 rpm the main path fuels again.
#[test]
fn anti_rev_limit_with_the_turbo() {
    let Some(mut host) = host() else { return };
    host.engine.cfg.max_rpm = 7500.0;
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 0.2;
    host.engine.ctl.hold_rpm = true;
    host.engine.ctl.rpm = 6700.0;
    run(&mut host, 3.0);
    let turbo = |h: &BenchHost| h.engine.out.boost.expect("the turbo").turbo_rpm;
    host.engine.ctl.rpm = 7100.0;
    let at_cut = turbo(&host);
    let early = injections(&mut host, 1.0);
    eprintln!("7100 rpm, first second: {early:?}");
    // A few main pulses before Rae.0 sets; whether the top-up fires in this first second depends
    // on how far 0x032A has to climb (on the fitted air), so it is printed, not pinned.
    assert!(early.main <= 16, "the main path stops once Rae.0 sets: {early:?}");
    run(&mut host, 1.0);
    let late = injections(&mut host, 2.0);
    let b = &host.cpu.bus;
    let frozen = (0..4u16).map(|i| b.peek16(0x04D2 + 2 * i) as u32).min().unwrap();
    let asked = b.peek16(0x032A) as u32;
    let lambse = host.readings().expect("readings").lambse1;
    eprintln!("7100 rpm, from 2 s: {late:?}; turbo {at_cut:.0} -> {:.0} rpm, 0x032A {asked} against the frozen {frozen}, Lambse {lambse:.3}", turbo(&host));
    assert!(late.pulses == [0; 4] && late.main == 0 && late.topup == 0, "the cut total: {late:?}");
    assert!(turbo(&host) < 0.67 * at_cut, "the turbo slows: {at_cut:.0} -> {:.0} rpm", turbo(&host));
    assert!((lambse - 0.75).abs() < 1e-3 && asked * 32768 < frozen * 36012, "Lambse at its clip and 0x032A under the threshold");
    host.engine.ctl.rpm = 6700.0;
    run(&mut host, 1.0);
    let back = injections(&mut host, 2.0);
    assert!(back.main > 0 && back.topup == 0 && host.engine.state.fuel_gps > 1.5, "the main path again: {back:?}");
}

/// The built-in wire-fault routines (faults F2) on `BenchHost`, which has no session and so no
/// faults: L3 `fault ect open` is refused and L9 `expect fault-codes` finds no active fault. The
/// session runs them (tests/faults.rs: A9L 51, RUTH P0118 pending).
#[test]
fn routines_anti_wire_fault_koeo() {
    routine_on_anti("wire-fault-koeo.routine", 0, &[3, 9]);
}

/// The scan built-in on `BenchHost`: L8 `fault ect open` is refused, and L10-L13 fail with no scan
/// tool on this host.
#[test]
fn routines_anti_wire_fault_scan() {
    routine_on_anti("wire-fault-scan.routine", 0, &[8, 10, 11, 12, 13]);
}

/// 0-60 mph: the stopwatch stops at 60 mph and logs its time (`timer start until`).
#[test]
fn routines_anti_zero_to_sixty() {
    routine_on_anti("zero-to-sixty.routine", 2, &[]);
}
