//! T4J1 (CZAW0-e708e5b1, the 1994-95 Thunderbird 3.8's native EDIS-6 strategy with sequential
//! injection) on its own engine, the supercharged 3.8 Essex V6 its application links to
//! (INFERENCE, the ledger's aspiration note), and its KOEO bench. Research:
//! `research/05-hardware-io/t4j1-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is T4J1.BIN from the library (`CZAW0-e708e5b1/roms/`), opened by its real path
//! where a session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;

/// T4J1's strategy key.
const T4J1: &str = "v3-e708e5b1cf7b8d36";

fn t4j1() -> &'static StrategyLedger {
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

fn readings(host: &BenchHost) -> A9lReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs, 3 s, then free.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.ctl.mode, EngineMode::Run, "started");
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
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()), Some(0x0728..=0x08FF));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), T4J1);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 60, "{checked} references checked");
    let mut s = Session::with_registry(reg);
    let info = s.execute(Command::Load { path: real(), image: rom }).unwrap();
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
    assert_eq!(b.occ_outputs, [Pin::Lso(7), Pin::Hso(6), Pin::Hso(7), Pin::Dco(3), Pin::Dco(1), Pin::Dco(2)]);
    assert_eq!((b.koeo_idm_half_period_states, b.koeo_idm_low_states, b.idm_hsi), (Some(1_310_400), Some(320), Some(7)));
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Pin::Dco(1), None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3, 4, 5][..], &[0u8, 0, 0, 1, 1, 1][..], 8, 3));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.is_none(), e.ignition.idm_inverted), ("saw", None, true, true));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
    assert_eq!((e.cid_hsi, e.bp_hsi, e.driven_hsi), (Some(6), 2, 0b1110_0101));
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
        let mut s = Session::with_registry(common::library());
        s.execute(Command::Load { path: real(), image: rom.clone() }).unwrap();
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
/// intake air), with the plant's cold-fuel loss off, each bank's λ from the six sequential pulses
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
    host.engine.cfg.cold_fuel_loss = 0.0;
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 20\nhold 1000\nstart\nwait 4\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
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
        assert!(e.ctl.mode == EngineMode::Run && !e.state.stalled, "running at {i}");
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
    let mut t = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        t += 0.25;
        assert!(t <= 25.0, "the loop closes within 25 s");
    }
    let (mut lo, mut open, mut late) = (f64::MAX, 0, Vec::new());
    for i in 0..240 {
        run(&mut host, 0.25);
        let e = &host.engine;
        assert!(e.ctl.mode == EngineMode::Run && !e.state.stalled, "running {:.2} s after the loop closed", i as f64 * 0.25);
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
    host.engine.ctl.mode = EngineMode::Off;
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

/// L11 `expect rpm 700..1600` reads 1635 rpm, a little above the routine's band (the fast-idle
/// target at -7 °C is not traced). L12 `wait until ect >= 80 timeout 120` times out at 79.5 °C: the plant warms its
/// coolant by the air the engine takes. The closed-loop checks after them pass.
#[test]
fn routines_t4j1_cold_start() {
    routine_on_t4j1("cold-start.routine", 4, &[11, 12]);
}

/// Every check passes, L13 `expect synced` included: the plant drives CID (R2E.6 at 0x66A1).
#[test]
fn routines_t4j1_dyno_sweep() {
    routine_on_t4j1("dyno-sweep.routine", 4, &[]);
}

/// The stall (L13, L14) passes; 5 s after the restart (L22) the idle reads 1255 rpm, still above
/// the routine's band (600-950); which of T4J1's idle terms holds it there is not traced.
#[test]
fn routines_t4j1_stall() {
    routine_on_t4j1("stall.routine", 2, &[22]);
}

/// Every check passes: KOEO under the engine plant sends 111, as
/// [`t4j1_koeo_with_the_engine_plant`] pins.
#[test]
fn routines_t4j1_koeo() {
    routine_on_t4j1("koeo.routine", 1, &[]);
}

/// The engine runs to the end (L18). L17 `expect codes pass` reads 172, 411 and 538. 172 (bank 1
/// EGO not switching): STI is read on ad11, EGO1's channel, so EGO1 cannot switch while STI holds
/// it below 559 counts (as VET1). 411 (RPM 0x0032 against [0xFDA2]/[0xFDA6]) and 538 (dynamic
/// response) are not traced against the routine's timing, which was written for ANY1's prompts.
#[test]
fn routines_t4j1_koer() {
    routine_on_t4j1("koer.routine", 1, &[17]);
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

/// The pull in second gear stops short: L16 `wait until rpm >= 5500` times out at 5445 rpm,
/// L17 `expect airflow > 400` reads 373 kg/h and L19 `expect lambda 0.75..0.98` reads 0.70. The
/// plant runs this supercharged engine with no boost (ford-essex-3.8-sc-1994.toml note); the
/// limiter is not cutting below 6000 rpm in gear (the pair 24000 / 28000); why the full-load
/// mixture reads 0.70 is not traced.
#[test]
fn routines_t4j1_wot_pull() {
    routine_on_t4j1("wot-pull.routine", 2, &[16, 17, 19]);
}

/// Every check passes, the after-start phase included (T4J1 has one, unlike ANY1 and VET1).
#[test]
fn routines_t4j1_key_start() {
    routine_on_t4j1("key-start.routine", 5, &[]);
}

/// Every check passes: crank, after-start, warm-up, closed loop.
#[test]
fn routines_t4j1_cold_start_key() {
    routine_on_t4j1("cold-start-key.routine", 4, &[]);
}

/// Every check passes: cranked at wide-open throttle, T4J1 shows Clear flood and does not start.
#[test]
fn routines_t4j1_flood_clear() {
    routine_on_t4j1("flood-clear.routine", 2, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_t4j1_cover_every_builtin() {
    let src = include_str!("engine_t4j1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_t4j1(\"{file}\"")), "{file} has no test");
    }
}

