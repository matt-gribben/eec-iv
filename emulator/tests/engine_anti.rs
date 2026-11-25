//! ANTI (GHAJ0, the 1994-96 Escort RS Cosworth's native EDIS-4 strategy with sequential
//! injection and a frequency MAP sensor) on its own engine, the Cosworth YB 2.0 turbo its
//! application links to, and its KOEO bench. Research:
//! `research/05-hardware-io/anti-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is ANTI.bin from the library (`GHAJ0/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, FpmMirror, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;

/// ANTI's strategy key.
const ANTI: &str = "v3-39262206ff495d80";

fn anti() -> &'static StrategyLedger {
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

fn readings(host: &BenchHost) -> A9lReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs, 3 s, then free.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.ctl.mode, EngineMode::Run, "started");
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
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()), Some(0x0694..=0x07FF));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), ANTI);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 60, "{checked} references checked");
    let mut s = Session::with_registry(reg);
    let info = s.execute(Command::Load { path: real(), image: rom }).unwrap();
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
    assert_eq!(b.occ_outputs, [Pin::Lso(7), Pin::Hso(6), Pin::Dco(2)]);
    assert_eq!((b.koeo_idm_half_period_states, b.koeo_idm_low_states, b.idm_hsi), (Some(1_310_400), Some(320), Some(7)));
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Pin::Dco(1), None, None));
    assert_eq!((e.ad.ego1, e.ad.ego2, e.ad.nds, e.inputs.nds_neutral_counts), (11, None, None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3][..], &[0u8, 0, 0, 0][..], 8, 2));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.as_ref().map(|s| s.addr), e.ignition.idm_inverted), ("saw", Some(4), Some(Some(0xCF36)), true));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
    assert_eq!((e.cid_hsi, e.bp_hsi, e.driven_hsi), (Some(6), 2, 0b1110_0101));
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
    let mut s = Session::with_registry(common::library());
    s.execute(Command::Load { path: real(), image: rom.to_vec() }).unwrap();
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
/// intake air), with the plant's cold-fuel loss off, λ from the four sequential pulses through
/// the engine's injector model against what the module commanded (Lambse). ANTI's two slope words
/// are equal ([0xC802] = [0xC804] = 18707) and its breakpoint [0xC7B6] is 0, so the plant has one
/// slope. The module's fuel is its fuel factor 0x04EA (= constant / Lambse) times its air-charge
/// word 0x03DC, and that word per gram of the MAF's air per intake moves by about 12 % between
/// these points (the module's own charge model: profile-trace.md section 11): corrected by it, λ /
/// Lambse is the same at four of the points within 0.5 % and at 1500 rpm within 3.5 % (the
/// plant's injectors are linear, as the module's slope), and the plant's slope (3.75 g/s,
/// INFERENCE) puts the mean of λ / Lambse at 1, every point within 6.5 %.
#[test]
fn anti_fuel_asked_is_fuel_delivered() {
    let Some(rom) = image() else { return };
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
    host.engine.cfg.cold_fuel_loss = 0.0;
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 20\nhold 1000\nstart\nwait 4\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let (mut ratios, mut corrected) = (Vec::new(), Vec::new());
    for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
        host.engine.ctl.rpm = rpm;
        host.engine.ctl.throttle = throttle;
        run(&mut host, 4.0);
        let r = readings(&host);
        assert!(!r.closed_loop, "{rpm} rpm: open loop");
        let lambda = host.engine.state.lambda[0];
        let air_g = host.engine.state.airflow_kgh / 3.6 / (rpm / 60.0 * 2.0);
        let charge = host.cpu.bus.peek16(0x03DC) as f64 / air_g;
        assert!((host.engine.out.inj_pw_ms[0] - r.pw_ms).abs() < 0.01, "the dashboard's pulse is the injector's");
        eprintln!("{rpm} rpm throttle {throttle}: λ {lambda:.3}, Lambse {:.3}, pulse {:.2} ms, 0x03DC per g {charge:.0}", r.lambse1, r.pw_ms);
        ratios.push(lambda / r.lambse1);
        corrected.push(lambda / r.lambse1 * charge);
    }
    let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
    let (lo, hi) = corrected.iter().fold((f64::MAX, 0.0f64), |(l, h), &c| (l.min(c), h.max(c)));
    eprintln!("λ / Lambse {ratios:.3?}, mean {mean:.3}; corrected spread {:.4}", hi / lo - 1.0);
    assert!(hi / lo - 1.0 <= 0.035, "one linear slope: {corrected:?}");
    assert!((mean - 1.0).abs() <= 0.01 && ratios.iter().all(|r| (r - 1.0).abs() <= 0.065), "{ratios:?}");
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
        assert!(e.ctl.mode == EngineMode::Run && !e.state.stalled, "running at {i}");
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

/// The rev limit, on the dyno (the plant's own speed limit, 6400 rpm, raised to 7500 for this
/// test only): in state 2 the pair at 0xDAF2 (27200 / 28000) puts the fuel-cut PIP period 0x03A2
/// at 1838 ticks (6800 rpm at 2 PIPs per revolution) and R60.0's period 0x03A0 at 1785 (7000
/// rpm). Held at 6700 rpm ANTI fuels in full (Rae.0 clear); at 6900 rpm Rae.0 and Re5.2 are set
/// and the fuel the plant gets falls by more than half (this test's output: 1.86 to 0.73 g/s; the
/// injectors still pulse once per cylinder per cycle, shorter); at 7100 rpm R60.0 (both periods
/// below 0x03A0) is set too. Back at 6700 rpm the cut clears and the fuel returns. The throttle is
/// held at 30 %, below the underboost test's TP threshold ([0xC4EA]), so no code is stored.
#[test]
fn anti_rev_limit_on_the_dyno() {
    let Some(mut host) = host() else { return };
    host.engine.cfg.max_rpm = 7500.0;
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 0.3;
    host.engine.ctl.hold_rpm = true;
    let mut full = 0.0;
    for (rpm, cut, r60) in [(6700.0, false, false), (6900.0, true, false), (7100.0, true, true), (6700.0, false, false)] {
        host.engine.ctl.rpm = rpm;
        run(&mut host, 3.0);
        let b = &host.cpu.bus;
        let (rae, re5, fuel) = (b.peek8(0x00AE), b.peek8(0x00E5), host.engine.state.fuel_gps);
        eprintln!("{rpm} rpm: Rae {rae:02x}, Re5 {re5:02x}, R60 {:02x}, Ra4 {}, plant fuel {fuel:.3} g/s, pulse {:.2} ms", b.peek8(0x60), b.peek16(0xA4), host.engine.out.inj_pw_ms[0]);
        assert_eq!((b.peek16(0x03A0), b.peek16(0x03A2)), (1785, 1838), "the state-2 PIP periods");
        assert_eq!((rae & 1 != 0, re5 & 4 != 0, b.peek8(0x60) & 1 != 0), (cut, cut, r60), "{rpm} rpm");
        if !cut {
            full = fuel;
        } else {
            assert!(fuel < full * 0.5, "{rpm} rpm: the cut takes more than half the fuel: {fuel:.3} against {full:.3} g/s");
        }
    }
    assert!(full > 1.5, "fuel back after the cut: {full:.3} g/s");
    assert_eq!(stored_code_bits(&host), [0; 11], "no stored code");
}

/// The injector pulses each of HSO 0-3 ended over `secs`.
fn pulses_over(host: &mut BenchHost, secs: f64) -> Vec<u64> {
    let before: Vec<u64> = (0..4).map(|c| host.cpu.bus.periph.hso_records[c].clears).collect();
    run(host, secs);
    (0..4).map(|c| host.cpu.bus.periph.hso_records[c].clears - before[c]).collect()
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
/// toggles on every injection (0x71FA-0x71FD) and cuts the injection it is set for (0x721B), which
/// in the firing order HSO 0, 2, 3, 1 always lands on HSO 0 and HSO 3 (cylinders 1 and 4), and the
/// loop opens (R69.5 at 0x92B1, Rdb.4). At 6500 rpm R60.0 clears and all four fuel again.
#[test]
fn anti_rae1_cuts_cylinders_1_and_4_with_its_hysteresis_poked() {
    let Some(rom) = image() else { return };
    assert_eq!((rom[0xDB02 - 0x2000], rom[0xDB03 - 0x2000]), (0, 0), "[0xDB02] = 0 as shipped");
    let Some(mut host) = host_poked(&[(0xDB02, 100)]) else { return };
    host.engine.cfg.max_rpm = 7500.0;
    started_hot(&mut host);
    run(&mut host, 25.0);
    host.engine.ctl.throttle = 0.3;
    host.engine.ctl.hold_rpm = true;
    for (rpm, rae, open_loop, live) in [(6700.0, 0u8, false, [true; 4]), (7100.0, 1, false, [true; 4]), (6700.0, 2, true, [false, true, true, false]), (6500.0, 0, false, [true; 4])] {
        host.engine.ctl.rpm = rpm;
        run(&mut host, 2.0);
        let mut re1 = [0u32; 2];
        for _ in 0..200 {
            host.run_seconds(0.0005);
            re1[(host.cpu.bus.peek8(0xE1) >> 1 & 1) as usize] += 1;
        }
        let p = pulses_over(&mut host, 1.0);
        let b = &host.cpu.bus;
        eprintln!("{rpm} rpm: Rae {:02x} R60 {:02x} R69 {:02x} Rdb {:02x} 0x03A4 {} Re1.1 {re1:?} pulses {p:?} plant fuel {:.3} g/s", b.peek8(0xAE), b.peek8(0x60), b.peek8(0x69), b.peek8(0xDB), b.peek16(0x03A4), host.engine.state.fuel_gps);
        assert_eq!((b.peek16(0x03A0), b.peek16(0x03A2), b.peek16(0x03A4)), (1785, 1838, 1885), "the state-2 periods and the poked hysteresis");
        assert_eq!(b.peek8(0xAE) & 3, rae, "{rpm} rpm: Rae.0 / Rae.1");
        assert_eq!((b.peek8(0x69) & 0x20 != 0, b.peek8(0xDB) & 0x10 != 0), (open_loop, open_loop), "{rpm} rpm: R69.5 and Rdb.4");
        assert_eq!(p.iter().map(|&n| n > 0).collect::<Vec<_>>(), live, "{rpm} rpm: the injectors that pulse: {p:?}");
        if rae == 2 {
            assert!(re1[0] > 50 && re1[1] > 50, "Re1.1 toggles: {re1:?}");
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
/// is the MAP frequency sampled at key-on and latched (trace-4 section 1): the plant holds MAP at
/// the bench's 152 Hz, which the sample takes as 229 (28.6 inHg on A9L's 1/8 inHg), with the KAM
/// flag 0x0744.7 set; the start leaves it (run key_on_engine).
#[test]
fn anti_key_on_latches_bp_and_stores_no_code() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nengine-temp 88\nstop\nwait 2\nkey cycle\nwait 8\n", 30.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let check = |host: &BenchHost, when: &str, pump: bool| {
        let b = &host.cpu.bus;
        eprintln!("{when}: R46 {:02x} BP {} 0x0744 {:02x}", b.peek8(0x0046), b.peek8(0x0757), b.peek8(0x0744));
        assert_eq!(stored_code_bits(host), [0; 11], "{when}: no stored code");
        assert_eq!((b.peek8(0x0757), b.peek8(0x0744) & 0x80), (229, 0x80), "{when}: BP latched at key-on");
        assert_eq!(b.peek8(0x0046) >> 7 == 1, pump, "{when}: the pump");
        assert_eq!(b.peek16(0x0116) >> 6, if pump { 1000 } else { 480 }, "{when}: the pump monitor");
    };
    check(&host, "key on 8 s", false);
    let r = run_text(&mut host, "start\nwait 30\n", 40.0);
    assert_eq!(r.status, RunStatus::Finished);
    check(&host, "warm idle", true);
    host.engine.ctl.mode = EngineMode::Off;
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

/// The plant has no turbocharger, so above the underboost test's gates (Rpmx4 above [0xC4E8] =
/// 11000, 2750 rpm, and the TP word R90 above [0xC4EA] = 19200, 300 counts over closed) the boost
/// error stays past [0xC4E6] and ANTI logs fault 0x42 (Reb.2, 0x7D0E; 0x3F2F) and stores code
/// 352 (table index 66, 0x0760.2) within 10 s at 4000 rpm and half throttle (run hold_4000).
#[test]
fn anti_without_boost_logs_underboost_352() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 25.0);
    assert_eq!(stored_code_bits(&host), [0; 11], "none at idle");
    host.engine.ctl.hold_rpm = true;
    host.engine.ctl.rpm = 4000.0;
    host.engine.ctl.throttle = 0.5;
    run(&mut host, 10.0);
    let mut want = vec![0u8; 11];
    want[66 / 8] = 1 << (66 % 8);
    assert_eq!(stored_code_bits(&host), want, "code 352 only");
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

/// The engine does not start at −7 °C: it fires and floods. Just after the crank exit ANTI's
/// transient fuel 0x04D0 adds about twice its base fuel (0x04EA x 0x03DC, at 0x6F16-0x6F2B, run
/// cold_start_m7: λ 0.12-0.26 at about 500 rpm), fuel a real port's wall film would take up; the
/// plant has no wall film (only its cold-fuel loss), so every check after the start fails. From
/// the starter ANTI starts at 40 °C and above on the plant, not at 20 °C or below (runs
/// cold_start_*); on the dyno it starts at 20 °C ([`anti_fuel_asked_is_fuel_delivered`]).
#[test]
fn routines_anti_cold_start() {
    routine_on_anti("cold-start.routine", 0, &[8, 9, 11, 12, 14, 15, 16]);
}

/// Every check passes, L13 `expect synced` included: the plant drives CID (R2E.6 at 0x6548).
#[test]
fn routines_anti_dyno_sweep() {
    routine_on_anti("dyno-sweep.routine", 4, &[]);
}

/// L13 `wait until stalled` times out and L14 fails: dropped into fifth gear with the throttle
/// shut, the YB on ANTI's idle air keeps running in the plant's default vehicle.
#[test]
fn routines_anti_stall() {
    routine_on_anti("stall.routine", 2, &[13, 14]);
}

/// Every check passes: KOEO under the engine plant sends 111, as
/// [`anti_koeo_with_the_engine_plant`] pins.
#[test]
fn routines_anti_koeo() {
    routine_on_anti("koeo.routine", 1, &[]);
}

/// The engine runs to the end (L18). L17 `expect codes pass` reads 172 and 538, as on T4J1: STI
/// is read on ad11, EGO1's channel, and the plant holds the line at the STI level while STI is
/// grounded, so EGO1 cannot switch (172), and the routine's goose is timed for ANY1's prompt (538).
#[test]
fn routines_anti_koer() {
    routine_on_anti("koer.routine", 1, &[17]);
}

/// Every check passes: three take-offs, 25 mph, back to idle.
#[test]
fn routines_anti_city_drive() {
    routine_on_anti("city-drive.routine", 9, &[]);
}

/// L14, L16 and L18 time out and L21 reads 42 mph: at the routine's 35 % throttle the YB without
/// its turbo (the plant has no boost model) does not pull the plant's default vehicle past about
/// 47 mph. 35 % is below the underboost test's TP threshold, so no code is stored.
#[test]
fn routines_anti_highway() {
    routine_on_anti("highway.routine", 3, &[14, 16, 18, 21]);
}

/// The pull stops short: L13 `wait until mph >= 20` and L16 `wait until rpm >= 5500` time out and
/// L17 `expect airflow > 400` reads 147 kg/h: the plant has no turbocharger. L19 `expect lambda
/// 0.75..0.98` reads 1.0: at WOT (R24.0) ANTI is open loop and asks λ 0.94 at this load, far below
/// the boost loads its rich cells are for, and the plant's slope delivers it about 6 % lean at
/// high airflow ([`anti_fuel_asked_is_fuel_delivered`]; run wot_dyno). With the throttle wide open
/// above 2750 rpm ANTI stores code 352 ([`anti_without_boost_logs_underboost_352`]).
#[test]
fn routines_anti_wot_pull() {
    routine_on_anti("wot-pull.routine", 2, &[13, 16, 17, 19]);
}

/// L15 and L16 fail: they wait for an after-start phase, which ANTI has none of (no row of its
/// enrichment table 0xCAC2 is all zero, as ANY1 and VET1; [`anti_phase_follows_a_hot_start`]).
#[test]
fn routines_anti_key_start() {
    routine_on_anti("key-start.routine", 4, &[15, 16]);
}

/// The engine starts at −7 °C from the key but floods within seconds, as in
/// [`routines_anti_cold_start`]; L14-L16 fail (no closed loop, no after-start phase).
#[test]
fn routines_anti_cold_start_key() {
    routine_on_anti("cold-start-key.routine", 2, &[14, 15, 16]);
}

/// Every check passes: cranked at wide-open throttle, ANTI shows Clear flood and does not start.
#[test]
fn routines_anti_flood_clear() {
    routine_on_anti("flood-clear.routine", 2, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_anti_cover_every_builtin() {
    let src = include_str!("engine_anti.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_anti(\"{file}\"")), "{file} has no test");
    }
}
