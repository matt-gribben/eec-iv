//! T4J1 (CZAW0-e708e5b1, the 1994-95 Thunderbird 3.8's native EDIS-6 strategy with sequential
//! injection) on its own engine, the supercharged 3.8 Essex V6 its application links to
//! (INFERENCE, the ledger's aspiration note), and its KOEO bench. Research:
//! `research/05-hardware-io/t4j1-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is T4J1.BIN from the library (`CZAW0-e708e5b1/roms/`), opened by its real path
//! where a session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;
use eec_emu::tables::{read_function, FuncDef, Width};

/// T4J1's strategy key.
const T4J1: &str = "v3-e708e5b1cf7b8d36";

fn t4j1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(T4J1.parse().unwrap()).expect("the T4J1 ledger")
}

fn rel() -> String {
    let l = t4j1();
    common::member_path(&l.source, &l.reference_member().image)
}

/// T4J1.BIN from the library.
fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

/// The image's real path, so a session finds the ledger beside it.
fn real() -> String {
    common::corpus().join(rel()).to_str().unwrap().into()
}

fn engine() -> EngineSim {
    EngineSim::for_ledger(t4j1()).expect("T4J1 declares engine")
}

/// T4J1.BIN on its own engine, the routines' host.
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

/// The stored-code bits (one per entry of the 87-code table 0x2B1A) at 0x07E7-0x07F1.
fn stored_code_bits(host: &BenchHost) -> Vec<u8> {
    (0..11u16).map(|i| host.cpu.bus.peek8(0x07E7 + i)).collect()
}

/// The ledger loads verified with every capability ANY1 and VET1 have, T4J1.BIN matches it
/// through its code signature and opens through the ledger beside it, and its references are the
/// image's bytes.
#[test]
fn t4j1_ledger_loads_with_its_capabilities() {
    let reg = common::library();
    let l = t4j1();
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("CZAW0-e708e5b1", "T4J1"));
    assert_eq!(
        l.profile.capabilities,
        [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]
    );
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0728..=0x08FF]));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), T4J1);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 60, "{checked} references checked");
    let mut s = Session::with_registry((reg).clone());
    let info = s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    assert_eq!(info.get("capabilities"), Some(&Value::List(["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"].map(|c| Value::Str(c.into())).to_vec())));
}

/// The profile as traced: STI on ad11 (EGO1's channel) and STO on LSO 5, the pump monitor on ad4
/// (EGO2's channel), OCC following the pump, two fans on HSO 6 and 7, a third on DUCE 3, EVR and
/// CANP on DUCE 1 and 2; ISC on DUCE 0, no AM pair; six sequential injectors on HSO 0-5 in two
/// banks; the SAW on HSO 8 with no selector at 3 PIPs per revolution, the EDIS IDM resting high;
/// BP and CID driven; and the engine link.
#[test]
fn t4j1_profile_is_the_traced_one() {
    let p = &t4j1().profile;
    let t = p.self_test.as_ref().unwrap();
    assert_eq!((t.sto_line, t.sti_line, t.sti_ad(), t.mil_bit, t.fast_digit_order), (Pin::Lso(5), Pin::Ad(11), Some((11, 480)), Some(5), [2, 3, 1]));
    let b = p.bench.as_ref().unwrap();
    assert_eq!(b.fpm.as_ref().map(|f| (f.line, f.follows)), Some((FpmLine::Ad { channel: 4, off: 480, on: 1000 }, Pin::Lso(7))));
    assert_eq!(b.occ.as_ref().unwrap().outputs, [Pin::Lso(7), Pin::Hso(6), Pin::Hso(7), Pin::Dco(3), Pin::Dco(1), Pin::Dco(2)]);
    assert_eq!((b.koeo_idm_half_period_states, b.koeo_idm_low_states, b.idm_hsi), (Some(1_310_400), Some(320), Some(7)));
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Some(Pin::Dco(1)), None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3, 4, 5][..], &[0u8, 0, 0, 1, 1, 1][..], 8, 3));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.is_none(), e.ignition.idm_inverted), ("saw", None, true, true));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
    assert_eq!((e.cid_hsi, e.bp_hsi, e.driven_hsi), (Some(6), Some(2), 0b1110_0101));
    // A rich sensor stays out of the self-test band (below 559 counts), the trip is at 855.
    assert!(e.inputs.ego_counts(1.0, true) > 559 && e.inputs.ego_counts(0.45, true) == 855);
    let link = t4j1().description.applications.iter().find_map(|a| a.engine());
    assert_eq!(link, Some("ford-essex-3.8-sc-1994"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.bank_of.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], &[0u8, 0, 0, 1, 1, 1][..], 3.797));
}

/// KOEO on the bench passes: 111, separator, 111, with STI grounded on ad11 (480 counts), A/C
/// low, the EDIS key-on IDM pulse on HSI 7 (64 µs low every 262 ms), BP at 159 Hz, OCC following
/// the six outputs (two on HSO pins, three on DUCE channels) and the pump monitor on ad4 (run
/// koeo_bench). One step off posts the code the runs found: NDS in gear 522, TP 280 121, EVP 512
/// 335, MAF 60 counts 159.
#[test]
fn t4j1_koeo_passes_on_the_bench() {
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
    for (ad, code) in [((10, 512), 522), ((7, 280), 121), ((12, 512), 335), ((6, 60), 159)] {
        assert_eq!(koeo(Some(ad)), [code, 10, 111], "{ad:?}");
    }
}

/// The fuel T4J1 asks for is the fuel the 3.8 gets: open loop on the dyno at 20 °C (coolant and
/// intake air), with the port film off, each bank's λ from the six sequential pulses
/// through the engine's injector model is what the module commanded (Lambse) within 1.5 %, from
/// 2 to 5.6 ms. The plant's two slopes are the module's own: 6.28 g/s below 9.22 mg and 4.262
/// above, in the ratio of T4J1's slope words [0xDE26] / [0xDE28] = 19923 / 29360 (0.6786, FACT),
/// fitted to these points (INFERENCE; profile-trace.md section 14). With hotter intake air T4J1
/// divides by a smaller slope word 0x0384 (36943 at 20 °C, 32306 at 35 °C: the ACT-driven
/// divisor 0x05A8), so it asks for more fuel than Lambse alone; that term is not modelled.
#[test]
fn t4j1_fuel_asked_is_fuel_delivered() {
    let Some(rom) = image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 20\nhold 1000\nstart\nwait 4\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    // The fuel delivered, not what burns: no port film. Named (cold-start plant, change 3): the
    // film is turned off once the engine runs, not before the start: with no film a cold crank's
    // fuel (many times stoichiometric) cannot burn, so the engine would never catch.
    host.engine.cfg.fuel_film = None;
    let mut worst = 0.0f64;
    for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
        host.engine.ctl.rpm = rpm;
        host.engine.ctl.throttle = throttle;
        run(&mut host, 3.0);
        let r = readings(&host);
        assert!(!r.closed_loop, "{rpm} rpm: open loop");
        assert_eq!(host.cpu.bus.peek16(0x0384), 36943, "the slope word at 20 °C");
        for (bank, lambse) in [(0, r.lambse1), (1, host.cpu.bus.peek16(0x02DA) as f64 / 32768.0)] {
            let lambda = host.engine.state.lambda[bank];
            // Boost B2: at 2000 rpm with the throttle shut the supercharged engine's cylinders
            // breathe less at deep vacuum (the pressure-ratio VE term, D8; about 25 kg/h against
            // the divider's 35), the fuel asked is below T4J1's shortest pulse, and the module
            // holds the pulse there (1.75 ms as run) while the air falls: richer than Lambse.
            if rpm == 2000.0 && throttle == 0.0 {
                let pw = host.engine.out.inj_pw_ms[3 * bank];
                assert!((pw - 1.75).abs() < 0.02 && lambda < lambse, "bank {}: the shortest pulse ({pw:.2} ms), λ {lambda:.3} richer than Lambse {lambse:.3}", bank + 1);
                continue;
            }
            worst = worst.max((lambda / lambse - 1.0).abs());
            eprintln!("{rpm} rpm throttle {throttle} bank {}: λ {lambda:.3}, Lambse {lambse:.3}, pulse {:.2} ms", bank + 1, host.engine.out.inj_pw_ms[3 * bank]);
        }
    }
    assert!(worst <= 0.015, "worst {worst:.4}");
}

/// Hot start, then free running: the module holds the engine at its own warm idle (its desired
/// RPM 0x015C settles at 45, 720 rpm, in neutral; run idle_neutral) and closes the loop; over 30 s
/// of closed loop both banks' λ average within 0.03 of 1 (EGO network 1071 - 480 x V: the trip at
/// 0.45 V) and the idle-air valve (DUCE 0) sits in its working range; the dashboard reads closed
/// loop on all but at most one of the 300 samples: T4J1 clears Wrmego (Ref.2) at 0x8805 and sets
/// it again at 0x8812 on every pass, so a sample between the two reads warm-up (one in 300 in
/// this run, with Re2.4 and Red.0 clear). Whenever the RPM is steady (it moved less than 1 % in
/// the last 0.1 s) the module reads it within 2 %.
#[test]
fn t4j1_starts_idles_and_closes_the_loop() {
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
            open += !r.closed_loop as usize;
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
    eprintln!("idle median {median:.0} rpm, lowest {lo:.0}, open loop in {open} of 300, λ {lam:.3?}, ISC {:.2}, 0x015C {}", host.engine.out.isc_duty, host.cpu.bus.peek8(0x015C));
    assert!(open <= 1, "closed loop throughout: open in {open} samples");
    assert!((700.0..780.0).contains(&median), "idle near 720 rpm: {median:.0}");
    assert!(lo > 650.0, "no idle dip: {lo:.0}");
    assert!(lam.iter().all(|l| (l - 1.0).abs() <= 0.03), "λ {lam:?}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve (DUCE 0) in its working range");
}

/// Hot from the key alone (coolant 90 °C, intake air 35 °C, the UI's Hot), T4J1 starts, closes
/// the loop within 25 s and idles: for the 60 s after the loop closes the engine runs above
/// 650 rpm in closed loop (at most one sample open), and the last 30 s sit near the module's
/// warm idle (720 rpm in neutral).
#[test]
fn t4j1_hot_key_start_idles() {
    let Some(mut host) = host() else { return };
    host.engine.state.ect_c = 90.0;
    host.engine.state.act_c = host.engine.ctl.ambient_c + 15.0;
    let r = run_text(&mut host, "start\n", 10.0);
    assert_eq!(r.status, RunStatus::Finished);
    let mut t: f64 = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        t += 0.25;
        assert!(t <= 25.0, "the loop closes within 25 s");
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
    assert!(lo > 650.0 && open <= 1, "idles: lowest {lo:.0} rpm, open loop in {open} samples");
    assert!((690.0..780.0).contains(&median), "near the warm idle: {median:.0}");
}

/// Running on the plant, T4J1 syncs on the camshaft signal and stores no code: the plant drives
/// CID on HSI 6, the handler 0x665F sets Synflg R2E.6 and Sync_up_fuel R2E.4 (0x66A1), and
/// Fuel_in_sync R2E.7 follows (0x6D68); the stored-code bits 0x07E7-0x07F1 hold nothing and the
/// MIL (LSO 5) is off. With the plant's IDM resting low (no `idm_inverted`) T4J1 stored code 241
/// (run idle_neutral_rest_low): it times the low part of each IDM pulse.
#[test]
fn t4j1_syncs_on_cid_with_no_codes() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 20.0);
    let r = readings(&host);
    let b = &host.cpu.bus;
    assert_eq!(b.peek8(0x002E) & 0xD0, 0xD0, "Synflg, Sync_up_fuel and Fuel_in_sync (R2E bits 6, 4, 7)");
    assert!(r.synced, "the dashboard reads synced");
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
    assert_eq!(host.cpu.bus.periph.lso >> 5 & 1, 0, "the MIL (LSO 5) off");
}

/// The start phase from T4J1's own flags: PowerUp, Prime, KeyOn, Crank, AfterStart, ClosedLoop
/// in order after a hot start with the key (85.6 °C: the loop closes 10 s after the start,
/// [0xDDCD], with no warm-up between), closed loop once.
#[test]
fn t4j1_phase_follows_a_hot_start() {
    use StartPhase::*;
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 85.6\nkey off\nwait 2\nkey on\nwait 2\nkey start\nwait 40\n", 80.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let phases: Vec<StartPhase> = host.phase_history().into_iter().map(|(_, p)| p).collect();
    eprintln!("{phases:?}");
    let mut it = phases.iter();
    assert!([PowerUp, Prime, KeyOn, Crank, AfterStart, ClosedLoop].iter().all(|w| it.any(|g| g == w)), "{phases:?}");
    assert_eq!(phases.iter().filter(|p| **p == ClosedLoop).count(), 1, "{phases:?}");
}

/// The rev limiter in neutral: the pair at 0xEF66 (28000 / 28000, 7000 rpm) as PIP periods
/// 0x04E6 = 0x04E8 = 1190 ticks of 2.4 µs at 3 PIPs per revolution. Warm and free in neutral at
/// full throttle the engine reaches the plant's own speed limit (6400 rpm) with no cut (R4D.3,
/// R9D.4 and Re7.0 clear), below both the limit and the PIP-period floor ([0xD9A2] = 1282 ticks,
/// 6500 rpm; run revlimit_neutral).
#[test]
fn t4j1_rev_limit_in_neutral() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 1.0;
    run(&mut host, 2.0);
    let b = &host.cpu.bus;
    assert_eq!((b.peek16(0x04E6), b.peek16(0x04E8)), (1190, 1190), "the neutral pair as PIP periods");
    for _ in 0..40 {
        run(&mut host, 0.2);
        let b = &host.cpu.bus;
        assert_eq!((b.peek8(0x004D) & 0x08, b.peek8(0x009D) & 0x10, b.peek8(0x00E7) & 0x01), (0, 0, 0), "no cut");
    }
    assert!(host.engine.state.rpm > 6300.0, "{:.0} rpm", host.engine.state.rpm);
}

/// KOEO under the engine plant (key on, engine stopped) passes: 111, separator, 111. The plant's
/// EDIS key-on IDM (a 64 µs low pulse every 262 ms, the line resting high) passes the IDM step,
/// and the plant mirrors the pump on ad4, EGO2's channel, so the pump-monitor steps 0x45A1 and
/// 0x45AF pass (run koeo_engine). Before the T4J1 profile review the plant held a cold EGO2 on
/// ad4 with the pump off and KOEO sent 542.
#[test]
fn t4j1_koeo_with_the_engine_plant() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "stop\nwait 2\nkey cycle\nsti ground\nwait 57\n", 70.0);
    assert_eq!(r.status, RunStatus::Finished);
    let fast = host.codes().into_iter().find(|b| b.class == PulseClass::Fast).expect("a fast block");
    assert_eq!(fast.codes, [111, 10, 111]);
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// The pump monitor shares ad4 with EGO2, and the running check 0x2F79-0x2FC2 logs code 542
/// (table index 65, 0x07EF.1) after 1 s ([0xFD83] = 8 eighths) of disagreement between the pump
/// relay (LSO 7, R46.7) and Ref.5 (ad4 at 559 counts and above). The plant mirrors the pump on
/// that line ([bench] fpm_ad_counts' off level with the pump off, the EGO2 sensor with it on), so
/// the key at On with the engine stopped, a start and a warm idle, and a stall with the key left
/// on store no code in KAM. Before the T4J1 profile review the plant held a cold EGO2 there
/// whatever the pump did, and 542 was stored about 5 s after key-on.
#[test]
fn t4j1_key_on_and_stall_store_no_code() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\nwait 15\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let check = |host: &BenchHost, when: &str| {
        eprintln!("{when}: ad4 {} R46 {:02x}", host.cpu.bus.periph.ad_inputs[4], host.cpu.bus.peek8(0x0046));
        assert_eq!(stored_code_bits(host), [0; 11], "{when}: no stored code");
    };
    check(&host, "key on 15 s");
    started_hot(&mut host);
    run(&mut host, 30.0);
    check(&host, "warm idle");
    host.engine.set_mode(EngineMode::Off);
    run(&mut host, 15.0);
    assert_eq!(host.engine.state.rpm, 0.0, "stopped");
    check(&host, "stopped, key on 15 s");
}

/// KOER: with STI grounded on ad11 while the engine idles warm, the module enters the running
/// self-test (VIP R2A bit 5), raises the idle and sends the six-cylinder engine ID (30).
#[test]
fn t4j1_koer_enters_and_sends_the_engine_id() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\nwait 20\n", 80.0);
    assert_eq!(r.status, RunStatus::Finished);
    eprintln!("R2A {:02x} rpm {:.0}", host.cpu.bus.peek8(0x002A), host.engine.state.rpm);
    assert_eq!(host.cpu.bus.peek8(0x002A) & 0x20, 0x20, "KOER (R2A.5)");
    let blocks = host.codes();
    eprintln!("{blocks:?}");
    assert!(blocks.iter().any(|b| b.codes.contains(&30)), "engine ID 30: {blocks:?}");
}

/// The desired idle (0x015C, RPM / 16) is the ROM's, after-start adder included. Update_Idle adds
/// fn 0xE8F0 of the start ECT (Rac: 38 at 186 °F and above, 50 at 140 °F and below, in R40 units
/// of 8 rpm) while Rc7, the seconds since the start, is below [0xE766] = 25 (0xA082-0xA090), and
/// 0x015C follows R40 / 2 through the filter 0x0158 (0xA0C9-0xA0E0). So 5 s after any start the
/// ROM's own target is up to 400 rpm above its warm idle:
/// - the stall routine's restart (88 °C): 63 (1008 rpm), held until Rc7 = 25, then down to the
///   warm base [0xE74E] / 2 = 44 (704 rpm), where the engine settles too. L22 `expect rpm 600..950` at Rc7 = 5 reads
///   1255 rpm against the ROM's 1008, above the band itself; the engine is still coming down from
///   the restart and reaches about 1020 rpm by Rc7 = 7.
/// - the cold-start routine (−7 °C): 85 (1360 rpm), inside L11's band 700-1600. What the ROM
///   does with it is checked, not where the engine lands (research t4j1-definition/
///   cold-start-plant.md sections 2 and 5; cold-start-fixes.md F9). The idle air is its
///   after-start schedule, open loop and off its limits: mode 0x015D = 1 (RPM control), the
///   demand 0x014E = 2 x (fn 0xEA08(0x015C) x table 0xE9CC[fn 0xE872(0x0139), fn 0xE886(Rad)] / 4,
///   plus the kick 0x05B2, plus the integrator 0x021E / 2) (0xA1E4-0xA239, 0xA277-0xA2A9, 0xA657), the P
///   and D terms 0x02C8 / 0x02CA 0 (flat functions 0xE5A6 / 0xE58E), the integrator inside its
///   ±1638 and Rbe under the hold point 0x7D70, the valve at Rbe / 32768. The spark is the
///   torque-ratio loop on the RPM error (0x23DA with 0x058C set): 0x057C = 32768 x (target -
///   RPM) / target ([0xEA80] = 16384, 0x28E8-0x293F), 0x0562 = 0x0568 + fn 0xEF20(0x8000 +
///   0x057C - 0x057E) (0x27EC-0x283C), inside the curve's 40 degrees below 0x0568: the loop is
///   neither saturated nor at rest. Where the engine settles inside that band is the plant's
///   (the film's cold v and tau are PLACEHOLDER, its friction has no coolant term; 1487 rpm
///   before the cold-start plant, 1421-1449 with it), so the RPM is printed, not margined.
#[test]
fn t4j1_desired_idle_is_the_roms() {
    let Some(rom) = image() else { return };
    let b = |a: usize| rom[a - 0x2000];
    assert_eq!(b(0xE766), 25, "the after-start adder's time, seconds");
    assert_eq!((0xE8F0..0xE8F8).map(b).collect::<Vec<_>>(), [127, 38, 93, 38, 70, 50, 128, 50], "fn 0xE8F0");
    let at = |file: &str, upto: &str| {
        let mut h = host().unwrap();
        let (file, gentle) = file.split_once('@').map_or((file, None), |(f, t)| (f, Some(t)));
        let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
        let text = match gentle {
            Some(thr) => text.replacen("throttle 20", &format!("throttle {thr}"), 1),
            None => text.to_string(),
        };
        let r = run_text(&mut h, &text[..text.rfind(upto).unwrap()], 200.0);
        assert_eq!(r.status, RunStatus::Finished, "{file}");
        h
    };
    let dsd = |h: &BenchHost| h.cpu.bus.peek8(0x015C);
    let rc7 = |h: &BenchHost| h.cpu.bus.peek8(0x00C7);
    // The stall routine, before L22, pulling away at 5 % throttle (boost B2: at its own 20 % the
    // supercharged car reaches 21 mph and no longer stalls in fifth; boost B6, the blower drawing
    // the soaked air as it arrives: at 10 % it no longer stalls either).
    let mut h = at("stall.routine@5", "expect idle-error");
    let (held, rpm) = (dsd(&h), h.engine.state.rpm);
    eprintln!("stall restart: Rc7 {} Dsd {held} ({} rpm), engine {rpm:.0} rpm", rc7(&h), held as u32 * 16);
    // Rc7 counts the seconds since the start: 4 or 5 here, as the restart's crank lands.
    let since = rc7(&h);
    assert!((4..=5).contains(&since) && held == 63, "Rc7 {since} and the desired idle {held} 5 s after the restart");
    // Boost B2: above 1150 rpm on the naturally aspirated plant; with the blower's drag about
    // 1030 rpm, above the ROM's target of held × 16; boost B6 (the soaked inlet): 977 rpm, the
    // module's idle air still closing on its 1008, so within 5 % of it.
    assert!((rpm / (held as f64 * 16.0) - 1.0).abs() < 0.05, "the engine at the ROM's target: {rpm:.0} rpm");
    run(&mut h, 19.0);
    assert_eq!((rc7(&h), dsd(&h)), (since + 19, 63), "held while Rc7 < 25");
    run(&mut h, 30.0);
    let (warm, rpm) = (dsd(&h), h.engine.state.rpm);
    eprintln!("Rc7 {}: Dsd {warm} ({} rpm), engine {rpm:.0} rpm", rc7(&h), warm as u32 * 16);
    assert_eq!(warm as usize, b(0xE74E) as usize / 2, "the warm idle, [0xE74E] / 2");
    assert!((rpm / 704.0 - 1.0).abs() < 0.06, "the engine at {rpm:.0} rpm, the ROM's 704");
    assert_eq!(held - warm, 38 / 2, "the adder is fn 0xE8F0 at a hot start, 38 / 2");
    // The cold-start routine, before L11.
    let h = at("cold-start.routine", "expect idle-error -200");
    let (cold, rpm) = (dsd(&h), h.engine.state.rpm);
    eprintln!("cold start: Rc7 {} Dsd {cold} ({} rpm), engine {rpm:.0} rpm, idle air {:.2}", rc7(&h), cold as u32 * 16, h.engine.out.isc_duty);
    assert_eq!((rc7(&h), cold), (5, 85), "Rc7 and the desired idle 5 s after a -7 °C start");
    let m = &h.cpu.bus;
    let (w, sw) = (|a: u16| m.peek16(a), |a: u16| m.peek16(a) as i16 as f64);
    // The ROM's own functions and table, read from the image on the module's bus.
    let f = |a: u16, width, xs, ys, x: f64| FuncDef::eval(&read_function(m, a, width, xs, ys), x);
    // Idle air: the after-start schedule, open loop and off its limits.
    let integ = sw(0x021E);
    assert_eq!(m.peek8(0x015D), 1, "idle air in RPM control");
    assert_eq!((w(0x02C8), w(0x02CA)), (0, 0), "no proportional or derivative air");
    assert!(integ.abs() < 1638.0 && w(0x00BE) < 0x7D70, "the integrator ({integ}) and Rbe ({}) inside their limits", w(0x00BE));
    let row = f(0xE872, Width::Word, false, false, m.peek8(0x0139) as f64) / 256.0;
    let col = f(0xE886, Width::Byte, true, false, m.peek8(0x00AD) as i8 as f64) / 16.0;
    let cell = |r: usize, c: usize| rom[0xE9CC - 0x2000 + r.min(5) * 7 + c.min(6)] as f64;
    let (r0, c0) = (row.floor() as usize, col.floor() as usize);
    let (fr, fc) = (row - r0 as f64, col - c0 as f64);
    let base = (cell(r0, c0) * (1.0 - fc) + cell(r0, c0 + 1) * fc) * (1.0 - fr) + (cell(r0 + 1, c0) * (1.0 - fc) + cell(r0 + 1, c0 + 1) * fc) * fr;
    let demand = f(0xEA08, Width::Byte, false, false, cold as f64) * base / 4.0 + w(0x05B2) as f64 + integ / 2.0;
    let air = w(0x014E) as f64 / 2.0;
    eprintln!("idle air: row {row:.2} col {col:.2} cell {base:.1}, schedule {demand:.0} against 0x014E / 2 {air:.0}");
    assert!((air / demand - 1.0).abs() < 0.02, "the idle-air demand is the ROM's after-start schedule: {air:.0} against {demand:.0}");
    assert!((h.engine.out.isc_duty - w(0x00BE) as f64 / 32768.0).abs() < 0.01, "the valve at Rbe");
    // Spark: the torque-ratio loop on the RPM error, inside its band.
    let (target, raa) = (cold as f64 * 64.0, w(0x00AA) as f64);
    let (p, q, mbt, spark) = (sw(0x057C), w(0x057E) as f64, w(0x0568) as f64, w(0x0562) as f64);
    assert_ne!(m.peek8(0x058C), 0, "the loop's spark in use");
    // 0x057C is computed on the module's last pass from that pass's Raa; the engine moves between
    // passes (it is still climbing at 5 s), so the Raa it implies is compared with the one read
    // now within 32 counts (8 rpm).
    let implied = target - p * target / 32768.0;
    let ratio = (32768.0 + p - q).clamp(0.0, 32768.0);
    let want_spark = mbt + f(0xEF20, Width::Word, false, true, ratio);
    eprintln!("spark loop: 0x057C {p} (target {target}: Raa {implied:.0} implied, {raa} now), 0x0562 {spark} = 0x0568 {mbt} + fn 0xEF20({ratio}) = {want_spark:.0}");
    assert!((implied - raa).abs() <= 32.0, "0x057C {p} is the RPM error's: Raa {implied:.0} implied, {raa} now");
    assert!((spark - want_spark).abs() <= 1.0, "0x0562 {spark} is 0x0568 plus the loop's retard, {want_spark:.0}");
    assert!(spark > mbt - 5120.0 && spark < mbt, "the loop inside its band: 0x0562 {spark}, 0x0568 {mbt}");
}

/// The full-load mixture is the ROM's own: Lambse at WOT is the cell of table 0xE0D4 (0x8A4F-0x8ABD,
/// stored to Lambse1 0x02D8 and Lambse2 0x02DA; fn 0xE08A of ECT, fn 0xE00E of ACT and the ramp
/// 0x015A all 1.0 here). At wot-pull's L19 point (5445 rpm in second) the supercharged engine is
/// past the table's 1.05 load axis, so the module asks its last row, 83/128 = 0.648 (boost B2;
/// 0.742 on the naturally aspirated plant); the same run with every cell of 0xE0D4 at 128 (×1.0)
/// asks 1.000 and the plant delivers it within 1.5 %. At 0.648 and 5445 rpm T4J1's own
/// injector slopes need more than a cycle per pulse: each pulse starts while the last is still
/// open, so the pin stays high (99 % of the time as run) and the injectors flow flat out, a little
/// lean of the ask (λ 0.67 on the dyno at 5445 rpm, 0.70 in the pull at 5507; profile-trace.md
/// section 16, boost B2). Their slope matches the real part (Bosch 0280150967, 35 lb/hr), so this
/// is the module's own arithmetic on this air, not a plant injector too small. So the stock
/// table's "delivered as asked" is checked on the dyno at 4000 rpm and full throttle, where its
/// pulse fits the cycle.
#[test]
fn t4j1_full_load_mixture_is_its_wot_table() {
    let Some(rom) = image() else { return };
    assert_eq!(&rom[0xE0D4 + 70 - 0x2000..0xE0D4 + 80 - 0x2000], [102, 102, 102, 102, 102, 102, 102, 96, 83, 83], "0xE0D4's last row");
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "wot-pull.routine").unwrap().1;
    let text = &text[..text.rfind("expect lambda").unwrap()];
    let (mut asked, mut delivered) = (Vec::new(), Vec::new());
    for flat in [false, true] {
        let mut r = rom.clone();
        if flat {
            r[0xE0D4 - 0x2000..0xE0D4 + 80 - 0x2000].fill(128);
        }
        let mut h = BenchHost::new(machine_with_rom(&r).unwrap(), engine());
        // With the port film: at the pull's 5500 rpm it holds little (its time constant in engine
        // cycles) and the flat table reads λ 1.011 (t4j1-definition/cold-start-plant.md section 6;
        // 1.037 with the film in seconds at every speed, when the film was turned off here).
        let run = h.run(routine::parse(text).unwrap(), 200.0);
        assert_eq!(run.status, RunStatus::Finished);
        let m = &h.cpu.bus;
        let (l1, l2) = (m.peek16(0x02D8) as f64 / 32768.0, m.peek16(0x02DA) as f64 / 32768.0);
        let lam = h.engine.state.lambda.bank_or_last(0);
        eprintln!("0xE0D4 flat {flat}: {:.0} rpm, Lambse {l1:.3} {l2:.3}, plant λ {lam:.3}, 0x015A {}", h.engine.state.rpm, m.peek16(0x015A));
        assert_eq!((l1, m.peek16(0x015A)), (l2, 256), "both banks alike, the ramp at 1.0");
        if flat {
            assert!((lam / l1 - 1.0).abs() < 0.015, "delivered as asked: λ {lam:.3}, Lambse {l1:.3}");
        }
        asked.push(l1);
        delivered.push(lam);
    }
    // The stock half: the injectors flat out deliver leaner than asked, never cut. Re-pinned
    // (boost B6, the blower drawing the soaked air as it arrives): the denser charge needs more
    // fuel than the flat-out injectors give, λ 0.78 against 0.648 (it was within 10 %, the charge
    // then at about 100 °C).
    assert!(delivered[0] >= asked[0] && delivered[0] < asked[0] * 1.25, "flat out: λ {:.3} against {:.3}", delivered[0], asked[0]);
    assert!((asked[0] - 0.648).abs() < 0.005 && (asked[1] - 1.0).abs() < 0.005, "{asked:?}");
    // The stock table delivered as asked where the pulse fits the cycle: 4000 rpm on the dyno.
    let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
    let r = run_text(&mut h, "ambient 20\nwarmup 1\nengine-temp 93\nhold 4000\nstart\nwait 3\nthrottle 100\nwait 8\n", 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    let l1 = h.cpu.bus.peek16(0x02D8) as f64 / 32768.0;
    let lam = h.engine.state.lambda.bank_or_last(0);
    eprintln!("4000 rpm WOT: Lambse {l1:.3}, plant λ {lam:.3}, pulse {:.2} ms", h.engine.out.inj_pw_ms[0]);
    assert!((lam / l1 - 1.0).abs() < 0.015, "delivered as asked at 4000 rpm: λ {lam:.3}, Lambse {l1:.3}");
    // The cell itself (boost B2): the load is past the table's last row (1.05) and the rpm past
    // its last column (5000 rpm), so the cell is the last row's last column, 83/128.
    let want = f64::from(rom[0xE0D4 + 79 - 0x2000]) / 128.0;
    assert!((want - asked[0]).abs() < 0.005, "the cell {want:.3} against Lambse {:.3}", asked[0]);
}

/// KOER's 411 and 538 on the koer routine are its timing, written for ANY1's prompt. T4J1 raises
/// its idle to 1600 rpm (0x015C = 100), lowers it to 992 rpm from about 63 s after STI is
/// grounded, checks |0x015C × 64 − 0x0104| (RPM × 4) against [0xFDA6] = 1000 (250 rpm, 0x4B51-
/// 0x4B6D: 411) at about 73 s, prompts for the goose with a 0.4 s STO pulse at about 75.4 s and
/// logs 538 when no rpm rise follows in its window (about 91 s). The routine's goose at about
/// 66 s (64 s after the idle rises, ANY1's prompt) leaves the engine coming down from about
/// 5700 rpm at the 411 check, and falls before the prompt, so 538. With no goose the codes are
/// 172 and 538; with the goose (60 % for 1 s) from 1 s after T4J1's prompt begins they are 172
/// and 225 (knock not sensed on the goose: the plant drives no knock sensor). 172 is the
/// EGO1-on-STI line ([`routines_t4j1_koer`]).
#[test]
fn t4j1_koer_goose_at_its_own_prompt() {
    let koer = |goose: bool| {
        let mut h = host().unwrap();
        let r = run_text(&mut h, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\n", 60.0);
        assert_eq!(r.status, RunStatus::Finished);
        h.set_sti(true);
        let (mut t, mut sto, mut rise, mut prompt) = (0.0f64, 0, 0.0, None);
        while t < 100.0 {
            h.run_seconds(0.01);
            t += 0.01;
            let s = h.cpu.bus.periph.lso >> 5 & 1;
            if s != sto {
                if s == 1 {
                    rise = t;
                } else if t > 60.0 && t - rise > 0.3 && prompt.is_none() {
                    prompt = Some(rise);
                }
                sto = s;
            }
            h.engine.ctl.throttle = match prompt {
                Some(p) if goose && (p + 1.0..p + 2.0).contains(&t) => 0.6,
                _ => 0.0,
            };
        }
        let m = &h.cpu.bus;
        let codes: Vec<u16> = (0..10).map(|i| m.peek16(0x06B2 + 2 * i)).take_while(|&w| w != 0).collect();
        eprintln!("goose {goose}: prompt at {prompt:?} s, codes {codes:x?}");
        let p = prompt.expect("a goose prompt");
        assert!((74.0..77.0).contains(&p), "T4J1's prompt at {p:.2} s after STI");
        codes
    };
    assert_eq!(koer(false), [0x172, 0x538]);
    assert_eq!(koer(true), [0x172, 0x225]);
}

/// The closed-loop chain's guards, traced (profile-trace.md section 8) and run:
/// - Rec.6 (0xD298-0xD2B4): 0x0320 at or above fn 0xDF8A of ECT, flat 33751 (Load 1.03); 0x0320
///   follows Load 0x031E ([0xE6EE] = 1, 0x855B-0x8583). On the naturally aspirated plant it
///   peaked near 19300 at full throttle and never set; with the supercharger (boost B2) it
///   passes 33751 at about 2000 rpm in the pull, 1.5 s in, and peaks near 39700 (Load 1.21);
///   with the blower drawing the soaked air as it arrives (boost B6) from the first 0.5 s, peaking
///   near 46000 (Load 1.40).
/// - Rec.4 (0xD2B7-0xD2DF): Reb.2 (0x0320 at or above fn 0xDFA6 of RPM) and R26.2 (ECT above
///   [0xDDD3] for [0xDDD4], 0x8818-0x8844): set at full throttle; the 1/8 s timer 0x0138 then
///   opens the loop at [0xDDDF] = 32 (4 s).
/// - Rec.0 (0xD2E2-0xD333): R29.0 (Load at or below fn 0xDFC2 = 1409, cleared 492 above) and R29.1
///   (road speed at or above [0xDE3F] = 0: always) and [0x012E] at or above [0xDE3E] = 0
///   (always): light load, as on a closed-throttle overrun; clear at idle (Load about 5400).
/// - R48.4 (0xD21E-0xD236): ECT above [0xE6E9] = 85 (170 °F), closed throttle (Rd6.7), not in
///   drive (Re7.7) and R24.1 (RPM below 800 rpm and up, 0xD1FA-0xD21B): the warm idle. Its 1 s timer 0x0130
///   stops at [0xE74B] + [0xE74C] = 120 (0xD23F-0xD256) and the guard opens the loop only above
///   [0xE74B] = 120, so on this calibration it never does.
/// - Re4.2 (0x9EC1-0x9F21): a coil's fault counter (bytes 0x0187-0x0189, and 0x0194 with 8 PIPs a
///   cycle: the counters of codes 215, 216, 217 and 238) at its limit [0xFF11..] = 100; the
///   coil's cylinders (words 0xE710-0xE714: 1 and 5, 4 and 3, 2 and 6) go to 0x052A and their
///   injectors are skipped (0x6EF6-0x6F03) ([`t4j1_an_open_coil_cuts_its_pair`]). Clear on the
///   plant with every coil sound, every counter 0.
#[test]
fn t4j1_chain_guards_are_the_roms() {
    let Some(rom) = image() else { return };
    let b = |a: usize| rom[a - 0x2000];
    assert_eq!((b(0xE74B), b(0xE74C), b(0xDDDF), b(0xDE3E), b(0xDE3F), b(0xE70C)), (120, 0, 32, 0, 0, 1));
    let Some(mut h) = host() else { return };
    started_hot(&mut h);
    run(&mut h, 160.0);
    let m = &h.cpu.bus;
    let counts = [m.peek8(0x0187), m.peek8(0x0188), m.peek8(0x0189), m.peek8(0x0194)];
    eprintln!("idle: Rec {:02x} R48 {:02x} 0130 {} Re4 {:02x} counts {counts:?} 031E {} 0320 {}", m.peek8(0xEC), m.peek8(0x48), m.peek8(0x0130), m.peek8(0xE4), m.peek16(0x031E), m.peek16(0x0320));
    assert_eq!(m.peek8(0xEC) & 0x51, 0, "Rec.6, Rec.4 and Rec.0 clear at idle");
    assert_eq!((m.peek8(0x48) & 0x10, m.peek8(0x0130)), (0x10, 120), "R48.4 at the warm idle, its timer stopped at 120");
    assert_eq!((m.peek8(0xE4) & 0x04, counts), (0, [0; 4]), "Re4.2 clear, no coil-pair count");
    assert_eq!(h.phase().unwrap().phase, StartPhase::ClosedLoop, "the loop closed after 160 s of idle");
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "wot-pull.routine").unwrap().1;
    let mut h = host().unwrap();
    let r = run_text(&mut h, &text[..text.find("log full throttle").unwrap()], 200.0);
    assert_eq!(r.status, RunStatus::Finished);
    let (mut rec4, mut rec6, mut peak) = (None, None, 0u16);
    for i in 1..=30 {
        h.engine.ctl.throttle = 1.0;
        run(&mut h, 0.5);
        let m = &h.cpu.bus;
        let (load, l2) = (m.peek16(0x031E), m.peek16(0x0320));
        // The two words are written at different points of the pass: in a pull climbing as fast
        // as this one they differ by how far load moves within a pass (boost B6 with a soaked
        // inlet: 1.5 % at one sample; with the manifold air swept out by the flow, so the pull
        // climbs faster: 2.2 %, run 2026-11-29; with the cold burn, the supercharged charge's hot
        // air burning faster than the warm map's reference: 4.1 %, run 2026-11-30). Up to 5 %.
        assert!((l2 as f64 / load as f64 - 1.0).abs() < 0.05, "0x0320 {l2} follows Load {load}");
        assert_eq!(m.peek8(0xEC) & 0x01, 0, "Rec.0 clear at full throttle");
        if rec6.is_none() && m.peek8(0xEC) & 0x40 != 0 {
            rec6 = Some((i, l2));
        }
        assert!(m.periph.ad_inputs[4] >= 559 && m.peek8(0x46) & 0x80 != 0, "ad4 {} (EGO2, rich) still reads the pump on", m.periph.ad_inputs[4]);
        peak = peak.max(l2);
        if rec4.is_none() && m.peek8(0xEC) & 0x10 != 0 {
            rec4 = Some(i as f64 * 0.5);
            assert_eq!((m.peek8(0xEB) & 0x04, m.peek8(0x26) & 0x04), (0x04, 0x04), "Rec.4 is Reb.2 and R26.2");
        }
    }
    eprintln!("full throttle: Rec.4 from {rec4:?} s, Rec.6 from {rec6:?}, 0x0320 peak {peak}, 0x0138 {}", h.cpu.bus.peek8(0x0138));
    // Boost B2: Rec.4 at the first 0.5 s step as before; Rec.6 once 0x0320 passes 33751 (the third
    // step at 34961 in B2; boost B6, the soaked inlet's denser charge: the first, at 36721), and
    // the peak above it.
    assert_eq!(rec4, Some(0.5), "Rec.4 from the first step");
    assert!(matches!(rec6, Some((i, l)) if i <= 3 && l >= 33751), "Rec.6 once 0x0320 passes 33751: {rec6:?}");
    // The peak: 39738 in B2 (Load 1.21); 45963 (Load 1.40) with the soaked inlet (boost B6).
    assert!((44000..48000).contains(&peak), "0x0320 peak {peak}");
    assert!(h.cpu.bus.peek8(0x0138) >= 32, "the high-load timer past [0xDDDF]");
    assert_eq!(stored_code_bits(&h), [0; 11], "no stored code through the pull");
}

/// Re4.2, run: an open coil primary. The PIP handler counts a spark with no IDM pulse since the
/// last one into byte 0x0200 + the coil (0x65A6-0x65E5); the 1 s check 0x3C6E-0x3C8D compares
/// each count with its limit and calls the fault counter 0x404B with code index 33, 34 or 35
/// (codes 215, 216, 217 of table 0x2B1A), whose counters are bytes 0x0166 + index, 0x0187-0x0189.
/// At [0xFF11..0xFF13] = 100 the code is stored, and Re4.2 (0x9EC1-0x9F21) puts the pair's
/// cylinders in 0x052A and skips their injectors. With one of the plant's coils open at a warm
/// idle all of this happens within 1 s (the engine then stalls on four cylinders).
#[test]
fn t4j1_an_open_coil_cuts_its_pair() {
    // (the plant's coil, 0x0200 count, fault counter, code index, the pair's cylinders)
    for (coil, count, counter, index, pair) in [(0u8, 0x0200u16, 0x0187u16, 33usize, 0x0501u16), (1, 0x0202, 0x0189, 35, 0x0602), (2, 0x0201, 0x0188, 34, 0x0304)] {
        let Some(mut h) = host() else { return };
        started_hot(&mut h);
        run(&mut h, 20.0);
        assert_eq!((h.cpu.bus.peek8(0xE4) & 0x04, stored_code_bits(&h)), (0, vec![0; 11]), "no fault before");
        h.engine.ctl.faults.coil_open = 1 << coil;
        run(&mut h, 1.0);
        let m = &h.cpu.bus;
        let bits = stored_code_bits(&h);
        eprintln!("coil {coil}: count {} counter {} Re4 {:02x} 052A {:04x} stored {bits:?}", m.peek8(count), m.peek8(counter), m.peek8(0xE4), m.peek16(0x052A));
        assert!(m.peek8(count) > 0 && m.peek8(counter) >= 100, "the IDM miss count and the fault counter");
        assert_eq!((m.peek8(0xE4) & 0x04, m.peek16(0x052A)), (0x04, pair), "Re4.2 and the pair cut");
        let mut want = vec![0u8; 11];
        want[index / 8] = 1 << (index % 8);
        assert_eq!(bits, want, "code index {index} stored");
    }
}

/// Cranking (Re1.7) opens all six injectors together, about 32 ms at −7 °C and 37 ms at 20 °C at
/// 200 rpm; once the cranking flag clears, one injector per PIP in the firing order 1-4-2-5-3-6,
/// before the CID sync (R2E) comes.
#[test]
fn t4j1_cranks_on_all_six_then_runs_sequential() {
    for temp in [-7.0, 20.0] {
        let Some(mut h) = host() else { return };
        let r = run_text(&mut h, &format!("ambient {temp}\nengine-temp {temp}\nwarmup 1\n"), 10.0);
        assert_eq!(r.status, RunStatus::Finished);
        h.engine.set_mode(EngineMode::Crank);
        let mut seen: Vec<u64> = (0..6).map(|c| h.cpu.bus.periph.hso_records[c].clears).collect();
        let (mut crank, mut after) = (Vec::new(), Vec::new());
        for ms in 0..1500u32 {
            h.run_seconds(0.001);
            let cranking = h.cpu.bus.peek8(0xE1) & 0x80 != 0;
            for (c, last) in seen.iter_mut().enumerate() {
                let rec = h.cpu.bus.periph.hso_records[c];
                if rec.clears != *last {
                    *last = rec.clears;
                    let width = (rec.last_clear - rec.last_set) as f64 / 5000.0;
                    if cranking { crank.push((ms, c + 1, width)) } else { after.push(c + 1) }
                }
            }
        }
        eprintln!("{temp} °C: crank {crank:?}, after {after:?}");
        assert!(crank.len() >= 12 && crank.len() % 6 == 0, "whole sets of six: {crank:?}");
        for set in crank.chunks(6) {
            let mut inj: Vec<usize> = set.iter().map(|e| e.1).collect();
            inj.sort();
            assert_eq!(inj, [1, 2, 3, 4, 5, 6], "all six together");
            assert!(set.iter().all(|e| e.0 - set[0].0 <= 2), "within 2 ms: {set:?}");
        }
        let w = crank[0].2;
        assert!(if temp < 0.0 { (30.0..34.0).contains(&w) } else { (35.0..40.0).contains(&w) }, "{temp} °C: {w:.1} ms");
        let order = [1, 4, 2, 5, 3, 6];
        let tail = &after[after.len() - 12..];
        let k = order.iter().position(|&o| o == tail[0]).unwrap();
        assert!(tail.iter().enumerate().all(|(i, &c)| c == order[(k + i) % 6]), "sequential 1-4-2-5-3-6: {after:?}");
    }
}

// ------------------------------------------------------------------------------ routines_t4j1

/// Runs built-in `file` on T4J1's own engine headlessly, as `routines_vet1` does on VET1, and
/// checks its outcome as it came on the first run with this profile: it finishes, with `passed`
/// checks passing and the checks on `failed_lines` failing, in order.
fn routine_on_t4j1(file: &str, passed: usize, failed_lines: &[usize]) {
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
fn routines_t4j1_hot_restart() {
    routine_on_t4j1("hot-restart.routine", 3, &[]);
}

/// Every check passes: SAW wire pulled at idle, 10° from the EDIS, the engine runs on, back.
#[test]
fn routines_t4j1_edis_los() {
    routine_on_t4j1("edis-los.routine", 10, &[]);
}

/// L11 `expect rpm 700..1600` reads 1635 rpm. The ROM's desired idle then is 1360 rpm (0x015C =
/// 85: the cold base plus the after-start adder fn 0xE8F0 = 50, held while Rc7 < 25 s,
/// [`t4j1_desired_idle_is_the_roms`]), inside the band: the engine runs about 275 rpm above it at
/// the idle-air duty the ROM commands (0.69), so the miss is the plant's cold idle air and
/// friction, as on ANY1. L12 waits for 80 °C: about 139 s at 10x (the plant warms its coolant by the
/// air the engine takes); the routine's guard is 300 s since RUTH R7 (it was 120 s, A9L's own time,
/// and timed out at 79.5 °C; research/05-hardware-io/ataff-definition/r7-cold-start.md). The
/// closed-loop checks after them pass.
#[test]
fn routines_t4j1_cold_start() {
    // Boost B2: 4 passing and [11, 12] before the supercharger; the fast-idle check (L11) now
    // passes on the charged engine.
    routine_on_t4j1("cold-start.routine", 5, &[]);
}

/// Every check passes, L13 `expect synced` included: the plant drives CID (R2E.6 at 0x66A1).
#[test]
fn routines_t4j1_dyno_sweep() {
    routine_on_t4j1("dyno-sweep.routine", 4, &[]);
}

/// Every check passes (RUTH R13). L22 `expect idle-error -150..200` 5 s after the restart reads
/// the engine about 80 rpm over the ROM's own desired idle, then 1008 rpm (0x015C = 63): the warm
/// base 704 rpm plus the after-start adder fn 0xE8F0 = 38 at a hot start (304 rpm), held while
/// Rc7 < [0xE766] = 25 s ([`t4j1_desired_idle_is_the_roms`]). The old fixed band (600-950 rpm) sat
/// under that target and failed; the engine reaches 704 rpm once the adder is gone.
#[test]
fn routines_t4j1_stall() {
    // Boost B2: [22] before the supercharger. At 20 % throttle in first the supercharged car now
    // reaches 21 mph, so dropped into fifth it lugs at 500 rpm instead of stalling (L13, L14);
    // the restart check L22 then passes on a running engine.
    // Named (N1, na-breathing.md): [22] again, as before the supercharger. The routine now waits
    // for walking pace (`wait until mph >= 8`) where it waited 4 s at 20 % throttle (21 mph on
    // this car): dropped into fifth at 8 mph it stalls (L13, L14 pass), and L22 reads 1088 rpm
    // on the ROM's desired idle of 1008, as the comment above says. Was 2 passed, [13, 14].
    // RUTH R13: [22] on the old fixed band, which the ROM's own target was above.
    routine_on_t4j1("stall.routine", 3, &[]);
}

/// Every check passes: KOEO under the engine plant sends 111, as
/// [`t4j1_koeo_with_the_engine_plant`] pins.
#[test]
fn routines_t4j1_koeo() {
    routine_on_t4j1("koeo.routine", 1, &[]);
}

/// The engine runs to the end (L23). L22 `expect codes pass` reads 172, 411 and 538. 172 (bank 1
/// EGO not switching): STI is read on ad11, EGO1's channel, and the plant holds the line at the
/// STI level while STI is grounded, so EGO1 cannot switch (as VET1). 411 and 538 are the
/// routine's timing, written for ANY1's prompt ([`t4j1_koer_goose_at_its_own_prompt`]): the goose
/// at about 66 s after STI lands after T4J1 has begun lowering its idle, so at the 411 check
/// (about 73 s, |desired − RPM| against 250 rpm) the engine is still coming down from it, and
/// T4J1 prompts for its goose only at about 75.4 s, so no rise follows in its window: 538.
#[test]
fn routines_t4j1_koer() {
    routine_on_t4j1("koer.routine", 1, &[22]);
}

/// Every check passes: three take-offs, 25 mph, back to idle.
#[test]
fn routines_t4j1_city_drive() {
    routine_on_t4j1("city-drive.routine", 9, &[]);
}

/// Every check passes.
#[test]
fn routines_t4j1_highway() {
    routine_on_t4j1("highway.routine", 4, &[]);
}

/// The pull in second gear stops short: L16 `wait until rpm >= 5500` times out at 5445 rpm and
/// L17 (then `expect airflow > 400`, `expect ve > 0.4` since RUTH R7) read 373 kg/h: the plant
/// runs this supercharged engine with no
/// boost (ford-essex-3.8-sc-1994.toml note), and the limiter is not cutting below 6000 rpm in
/// gear (the pair 24000 / 28000). L19 `expect lambda 0.75..0.98` reads 0.749 (shown as 0.7): the
/// module asks λ 0.742, the cell of its WOT table 0xE0D4 there, and the plant delivers it within
/// 1 % ([`t4j1_full_load_mixture_is_its_wot_table`]): the ROM's own full-load mixture, just
/// below the routine's band.
#[test]
fn routines_t4j1_wot_pull() {
    // Boost B2 (planned): [16, 17, 19] and 2 passing on the naturally aspirated plant; with the
    // supercharger 5500 rpm (L16) and airflow above 400 (L17) pass. L19 (λ 0.75-0.98) fails for
    // the ROM's own reason: past Load 1.05 it asks 0xE0D4's last row, 83/128 = 0.648.
    // Re-pinned (boost B6, the blower drawing the soaked air as it arrives): every check passes.
    // The denser charge needs more fuel than the injectors flat out can give, so the plant runs
    // λ 0.78 against the ask of 0.648, inside L19's band.
    routine_on_t4j1("wot-pull.routine", 4, &[]);
}

/// Every check passes, the after-start phase included (T4J1 has one, unlike ANY1 and VET1).
#[test]
fn routines_t4j1_key_start() {
    routine_on_t4j1("key-start.routine", 5, &[]);
}

/// Every check passes: crank, after-start, warm-up, closed loop (the routine's strategy-neutral form since RUTH R7 (`r7-phases.md` section 4: no warm-up wait, L14 `expect phases crank after-start closed-loop`); the warm-up
/// is no longer a check).
#[test]
fn routines_t4j1_cold_start_key() {
    routine_on_t4j1("cold-start-key.routine", 3, &[]);
}

/// Every check passes: cranked at wide-open throttle, T4J1 shows Clear flood and does not start.
#[test]
fn routines_t4j1_flood_clear() {
    routine_on_t4j1("flood-clear.routine", 2, &[]);
}

/// The scan tool (scan-tool SC7): no DCL or SCP link, so no link offers codes; L3 `scan connect`
/// fails with that, and L4 `scan read codes` and L5 `scan disconnect` with no tool connected.
#[test]
fn routines_t4j1_scan_codes() {
    routine_on_t4j1("scan-codes.routine", 0, &[3, 4, 5]);
}

/// The link KOER: no DCL or SCP link offers codes, so L8 `scan connect` fails with that, L9
/// `scan start self-test koer` and L14 `scan disconnect` with no tool connected; L11 `work
/// switches` notes the strategy asks for none, and the engine idles on (L13 passes).
#[test]
fn routines_t4j1_scan_koer() {
    routine_on_t4j1("scan-koer.routine", 1, &[8, 9, 14]);
}

/// The operator's KOER switches: the strategy declares no `[self_test] koer_switches`, so the
/// step notes it asks for none and the routine finishes with no checks.
#[test]
fn routines_t4j1_koer_switches() {
    routine_on_t4j1("koer-switches.routine", 0, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_t4j1_cover_every_builtin() {
    let src = include_str!("engine_t4j1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_t4j1(\"{file}\"")), "{file} has no test");
    }
}




/// Boost B2 (D8): on its own supercharged engine, hot (the intake's air state at 30 °C, so the
/// module's ACT reads what the blower draws: boost B6), on the dyno at full throttle for 8 s at
/// 2000, 3000, 4000 and 5000 rpm, T4J1's air 0x037E is within 10 % of its own WOT reference
/// 0x05C8 / 0.90 (the row-9 air of 0xDC5C at the run's ACT, BP and ECT: profile-trace.md section
/// 15); SBS (LSO 4) is on and the loop open (Rec.6). The blower's boost and the engine's torque
/// are printed against the published 12 psi (83 kPa) and 447 N·m (checks, not targets).
#[test]
fn t4j1_wot_load_follows_its_reference() {
    let Some(rom) = image() else { return };
    for rpm in [2000.0, 3000.0, 4000.0, 5000.0] {
        let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        let r = run_text(&mut h, &format!("ambient 20\nwarmup 1\nengine-temp 93\nhold {rpm}\nstart\nwait 3\n"), 60.0);
        assert_eq!(r.status, RunStatus::Finished);
        h.engine.state.act_c = 30.0;
        h.engine.ctl.throttle = 1.0;
        run(&mut h, 8.0);
        let m = &h.cpu.bus;
        let (air, reference) = (m.peek16(0x037E) as f64, m.peek16(0x05C8) as f64 / 0.90);
        let b = h.engine.out.boost.expect("the supercharged engine");
        eprintln!("{rpm} rpm: 0x037E {air:.0} against {reference:.0} ({:.3}); boost {:.1} kPa, blower {:.0} rpm, charge {:.0} °C, drive {:.0} N·m, engine {:.0} N·m", air / reference, b.boost_kpa, b.blower_rpm, b.charge_c, b.drive_torque_nm, h.engine.state.torque_nm);
        assert!((air / reference - 1.0).abs() <= 0.10, "{rpm} rpm: {:.3}", air / reference);
        assert!(m.periph.lso & 0x10 != 0 && m.peek8(0xEC) & 0x40 != 0, "{rpm} rpm: SBS on and the loop open");
        assert!(b.bypass < 0.01, "{rpm} rpm: the bypass shut ({:.3})", b.bypass);
    }
}

/// Boost B2 (D7): the bypass follows manifold vacuum, and SBS (LSO 4) vents its actuator. At 10 %
/// throttle and 2500 rpm (vacuum, SBS off) it is open (the plan's 20 % reads 93 kPa hot, under the
/// actuator's 3 inHg, so the bypass is already shut there); at full throttle (SBS on) shut; a tip-out
/// from full to closed at 3000 rpm opens it again within 0.3 s and the manifold falls below
/// ambient. With SBS held off (an image patched so its thresholds [0xE71A], [0xE71C] are 0xFFFF,
/// its enable [0xE718] left at 1: 0xD065-0xD086 then always clears R46.4) at 60 % throttle and
/// 3000 rpm, LSO 4 is off on every sample and the bypass follows the vacuum alone.
#[test]
fn t4j1_bypass_follows_vacuum_and_sbs() {
    let Some(rom) = image() else { return };
    let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
    let r = run_text(&mut h, "ambient 20\nwarmup 1\nengine-temp 93\nhold 2500\nstart\nwait 3\nthrottle 10\nwait 5\n", 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    let b = h.engine.out.boost.unwrap();
    eprintln!("10 % at 2500 rpm: bypass {:.2}, MAP {:.1} kPa, SBS {}", b.bypass, b.map_kpa, h.cpu.bus.periph.lso >> 4 & 1);
    assert!(b.bypass > 0.5 && h.cpu.bus.periph.lso & 0x10 == 0, "open with SBS off");
    h.engine.ctl.rpm = 3000.0;
    h.engine.ctl.throttle = 1.0;
    run(&mut h, 4.0);
    let b = h.engine.out.boost.unwrap();
    assert!(b.bypass < 0.01 && h.cpu.bus.periph.lso & 0x10 != 0 && b.boost_kpa > 40.0, "shut with SBS on: {b:?}");
    h.engine.ctl.throttle = 0.0;
    run(&mut h, 0.3);
    let b = h.engine.out.boost.unwrap();
    eprintln!("0.3 s after the tip-out: bypass {:.2}, MAP {:.1} kPa", b.bypass, b.map_kpa);
    assert!(b.bypass > 0.5 && b.boost_kpa < 0.0, "open again, no boost trapped: {b:?}");
    // SBS held off by the patched thresholds.
    let mut patched = rom.clone();
    for a in [0xE71A, 0xE71B, 0xE71C, 0xE71D] {
        patched[a - 0x2000] = 0xFF;
    }
    let mut h = BenchHost::new(machine_with_rom(&patched).unwrap(), engine());
    let r = run_text(&mut h, "ambient 20\nwarmup 1\nengine-temp 93\nhold 3000\nstart\nwait 3\nthrottle 60\nwait 2\n", 60.0);
    assert_eq!(r.status, RunStatus::Finished);
    for _ in 0..20 {
        run(&mut h, 0.2);
        let b = h.engine.out.boost.unwrap();
        let p = match &h.engine.state.induction { eec_emu::engine::InductionState::Roots(s) => s.p[3], _ => panic!("roots") };
        let vacuum = h.engine.cfg.baro_kpa * 1e3 - p;
        let want = ((vacuum - 10.16e3) / (27.09e3 - 10.16e3)).clamp(0.0, 1.0);
        assert!(h.cpu.bus.periph.lso & 0x10 == 0, "SBS off");
        assert!((b.bypass - want).abs() < 0.15, "bypass {:.2} against the vacuum's {want:.2}", b.bypass);
    }
}

/// D8's idle rule on the 3.8 SC's own parts: with the blower taken out (the pass-through of its
/// `[boost]`), 800 rpm warm idle at the legacy plant's 30 % idle valve reads the legacy divider's
/// MAP within 2 kPa; the 3000 rpm closed-throttle overrun and 3000 rpm full throttle are printed
/// beside the divider's (no assert: D8).
#[test]
fn t4j1_charged_path_idles_where_the_na_plant_did() {
    use eec_emu::engine::ChargedParts;
    use eec_emu::induction::Conditions;
    let e = engine();
    let Some(ChargedParts::Roots { parts, .. }) = e.charged() else { panic!("the 3.8 SC is a Roots engine") };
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
    eprintln!("800 rpm idle {idle:.1} kPa (divider {:.1}); 3000 rpm overrun {:.1} ({:.1}); 3000 rpm WOT {:.1} ({:.1})", divider(0.3, 0.0, 800.0), steady(0.0, 3000.0), divider(0.3, 0.0, 3000.0), steady(1.0, 3000.0), divider(0.3, 1.0, 3000.0));
    assert!((idle - divider(0.3, 0.0, 800.0)).abs() <= 2.0, "{idle:.1} kPa");
}

/// T4J1 reads no MAP sensor from the plant (no `[plant] map_input`), so `fault map-open` fails
/// its step rather than doing nothing.
#[test]
fn t4j1_has_no_map_sensor_to_unplug() {
    let Some(mut host) = host() else { return };
    let run = host.run(routine::parse("fault map-open on\n").unwrap(), 5.0);
    assert_eq!(run.failed, 1, "{:?}", run.log);
    assert!(run.log.iter().any(|l| l.text.contains("has no MAP sensor input")), "{:?}", run.log);
}

/// Boost B6 (the numerics review): a tip-out from full throttle at 3000 and 5000 rpm. The blower
/// keeps pumping a collapsing inlet, so its delivery is a little very hot gas; mixed by mass into
/// the outlet volume (and both volumes losing heat through the casing, the engine file's
/// `blower_heat_loss`) the charge air stays bounded, and on the closed-throttle overrun that
/// follows the bypass loop settles near ambient instead of heating without limit. Before the fix
/// the delivery temperature itself fed the intercooler: 4828 K at 5000 rpm, the charge 979 K, and
/// the overrun inlet 465 K.
#[test]
fn t4j1_blower_temperatures_stay_bounded_on_a_tip_out() {
    use eec_emu::engine::ChargedParts;
    use eec_emu::induction::{Conditions, Roots};
    let e = engine();
    let Some(ChargedParts::Roots { parts, .. }) = e.charged() else { panic!("the 3.8 SC is a Roots engine") };
    assert!(parts.heat_loss.is_some(), "the Essex file's blower_heat_loss");
    for rpm in [3000.0, 5000.0] {
        let wot = Conditions { p_amb: 101.3e3, t_amb: 300.0, t_cool: 300.0, throttle: 1.0, idle: 0.3, rpm, runner: 0.0 };
        let mut st = Roots::at_rest(&wot);
        for _ in 0..5000 {
            parts.step(&wot, &mut st, true, 1e-3);
        }
        let shut = Conditions { throttle: 0.0, ..wot };
        let (mut outlet, mut charge) = (0.0f64, 0.0f64);
        for _ in 0..5000 {
            let f = parts.step(&shut, &mut st, false, 1e-3);
            outlet = outlet.max(f.t_bo);
            charge = charge.max(f.t_im);
        }
        eprintln!("{rpm} rpm tip-out: outlet peak {outlet:.0} K, charge peak {charge:.0} K; overrun inlet {:.0} K, outlet {:.0} K", st.t_bi, st.t_bo);
        assert!(charge < 400.0 && outlet < 800.0, "{rpm} rpm: the charge {charge:.0} K, the outlet {outlet:.0} K");
        assert!(st.t_bi < 345.0 && st.t_bo < 390.0, "{rpm} rpm: the overrun loop near ambient: {:.0} / {:.0} K", st.t_bi, st.t_bo);
    }
}

/// The built-in wire-fault routines (faults F2) on `BenchHost`, which has no session and so no
/// faults: L3 `fault ect open` is refused and L9 `expect fault-codes` finds no active fault. The
/// session runs them (tests/faults.rs: A9L 51, RUTH P0118 pending).
#[test]
fn routines_t4j1_wire_fault_koeo() {
    routine_on_t4j1("wire-fault-koeo.routine", 0, &[3, 9]);
}

/// The scan built-in on `BenchHost`: L8 `fault ect open` is refused, and L10-L13 fail with no scan
/// tool on this host.
#[test]
fn routines_t4j1_wire_fault_scan() {
    routine_on_t4j1("wire-fault-scan.routine", 0, &[8, 10, 11, 12, 13]);
}

/// 0-60 mph: the stopwatch stops at 60 mph and logs its time (`timer start until`).
#[test]
fn routines_t4j1_zero_to_sixty() {
    routine_on_t4j1("zero-to-sixty.routine", 2, &[]);
}
