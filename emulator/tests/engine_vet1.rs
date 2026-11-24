//! VET1 (50a1cbf8, the 1994 Explorer 4.0's native EDIS-6 strategy with sequential injection) on
//! its own engine, the 4.0 OHV Cologne V6 its application links to, and its KOEO bench. Research:
//! `research/05-hardware-io/vet1-definition/profile-trace.md` (run logs beside it in `runs/`).
//!
//! Every image is VET1.BIN from the library (`50a1cbf8/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::engine::{A9lReadings, EngineMode, EngineSim};
use eec_emu::ledger::{Capability, FpmLine, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};
use eec_emu::sto::PulseClass;

/// VET1's strategy key.
const VET1: &str = "v3-50a1cbf89b0f2180";

fn vet1() -> &'static StrategyLedger {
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

fn readings(host: &BenchHost) -> A9lReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs, 3 s, then free.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.ctl.mode, EngineMode::Run, "started");
}

/// The ledger loads verified with every capability ANY1 has, VET1.BIN matches it through its code
/// signature and opens through the ledger beside it, and its references are the image's bytes.
#[test]
fn vet1_ledger_loads_with_its_capabilities() {
    let reg = common::library();
    let l = vet1();
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("50a1cbf8", "VET1"));
    assert_eq!(l.profile.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()), Some(0x0700..=0x07FF));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = eec_emu::identity::code_map(&cpu.bus);
    let id = eec_emu::identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), VET1);
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 56, "{checked} references checked");
    let mut s = Session::with_registry(reg);
    let info = s.execute(Command::Load { path: real(), image: rom }).unwrap();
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
    assert_eq!(b.occ_outputs, [Pin::Lso(7), Pin::Dco(1), Pin::Dco(2), Pin::Lso(1), Pin::Dco(4)]);
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Dco(0), Pin::Dco(1), None, None));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[0u8, 1, 2, 3, 4, 5][..], &[0u8, 0, 0, 1, 1, 1][..], 8, 3));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.as_ref().and_then(|s| s.addr)), ("saw", Some(4), Some(0xC9FE)));
    assert_eq!(e.inputs.ego_network, Some((1071.0, 480.0)));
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
    for (ad, code) in [((10, 512), 522), ((7, 250), 121), ((12, 512), 335), ((6, 20), 159)] {
        assert_eq!(koeo(Some(ad)), [code, 10, 111], "{ad:?}");
    }
}

/// Hot start, then free running: the module holds the engine at its own warm idle (800 rpm in
/// neutral, [0xCA9E] = 100 x 8 rpm) and closes the loop; over 30 s of closed loop both banks' λ
/// average within 0.03 of 1 (EGO network 1071 - 480 x V: the trip at 0.45 V) and the idle-air
/// valve (DUCE 0) sits in its working range; the dashboard reads open loop on at most 20 of the
/// 300 samples (one on the first run, in the dip). Whenever the RPM is steady (it moved less than 1 %
/// in the last 0.1 s) the module reads it within 2 %.
///
/// About 36 s after the loop closes the module drops its idle-air duty for about 0.15 s (Rb2
/// 0x2680 to 0x0C00, stored at 0xA805: the duty table 0xCEC2 read at column 0.31 in place of 1,
/// so the routine's air demand fell; airflow and load were steady before it), and the engine
/// dips to about 490 rpm and recovers within 1.5 s (profile-trace.md section 14). ANY1's hot idle
/// also dips (to 685-706 rpm at 42-80 s); whether through the same routine is not traced.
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
    eprintln!("idle median {median:.0} rpm, lowest {lo:.0}, open loop in {open} of 300, λ {lam:.3?}, ISC {:.2}", host.engine.out.isc_duty);
    assert!(open <= 20, "closed loop but for the dip: open in {open} of 300 samples");
    assert!((780.0..840.0).contains(&median), "idle near 800 rpm: {median:.0}");
    assert!(lo > 450.0, "the idle-air dip recovers: {lo:.0}");
    assert!(lam.iter().all(|l| (l - 1.0).abs() <= 0.03), "λ {lam:?}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve (DUCE 0) in its working range");
}

/// The fuel VET1 asks for is the fuel the 4.0 gets: open loop on the dyno, cold (20 °C) and hot
/// (88 °C), with the plant's cold-fuel loss off, each bank's λ from the six sequential pulses
/// through the engine's injector model is what the module commanded within 2 %, small pulses
/// (3.4 ms at 2000 rpm closed throttle) included. VET1 turns its fuel into a pulse by its own
/// rule (fuel / 0x0176 above the breakpoint [0xC382], fuel / 0x0174 less 0x017A below it;
/// profile-trace.md section 3), not ANY1's two-slope split, and still lands within the band. What
/// it commands is Lambse with its own trim of the slope word: 0x0176 is 15120 with the air at
/// 20 °C and lower hot (13464 at 1000 rpm), and the fuel is that much more than Lambse asks.
#[test]
fn vet1_fuel_asked_is_fuel_delivered() {
    let Some(rom) = image() else { return };
    let mut cold_slope = None;
    for temp in [20.0, 88.0] {
        let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        host.engine.cfg.cold_fuel_loss = 0.0;
        let r = run_text(&mut host, &format!("ambient 20\nwarmup 1\nengine-temp {temp}\nhold 1000\nstart\nwait 4\n"), 30.0);
        assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
        for (rpm, throttle) in [(1000.0, 0.0), (1500.0, 0.03), (2500.0, 0.2), (3500.0, 0.4), (2000.0, 0.0)] {
            host.engine.ctl.rpm = rpm;
            host.engine.ctl.throttle = throttle;
            run(&mut host, 3.0);
            let r = readings(&host);
            assert!(!r.closed_loop, "{temp} °C {rpm} rpm: open loop");
            let slope = host.cpu.bus.peek16(0x0176) as f64;
            let cold = *cold_slope.get_or_insert(slope);
            if temp < 50.0 {
                assert_eq!(slope, cold, "the slope word is not trimmed with the air at 20 °C");
            }
            for (bank, lambse) in [(0, r.lambse1), (1, host.cpu.bus.peek16(0x0326) as f64 / 32768.0)] {
                let asked = lambse * slope / cold;
                let lambda = host.engine.state.lambda[bank];
                eprintln!("{temp} °C {rpm} rpm throttle {throttle} bank {}: λ {lambda:.3}, Lambse {lambse:.3}, 0x0176 {slope}, asked {asked:.3}, pulse {:.2} ms", bank + 1, host.engine.out.inj_pw_ms[3 * bank]);
                assert!((lambda / asked - 1.0).abs() <= 0.02, "{temp} °C {rpm} rpm bank {}: λ {lambda:.3} against {asked:.3}", bank + 1);
            }
        }
    }
    assert_eq!(cold_slope, Some(15120.0));
}

/// Hot from the key alone (coolant 90 °C, intake air 35 °C, the UI's Hot), VET1 starts, closes
/// the loop at about 20 s, and about 2 s later the module drops its idle-air duty (Rb2 0x2680 to
/// 0x0B80) and the engine stops (profile-trace.md section 14, idle dip). The drop is
/// the ISC routine's: the duty table 0xCEC2 is read at column fn 0xCD44 of the idle-air demand
/// 0x0316, and that demand is Rdes 0x014E less fn 0xCE66 of BP times 16 and less [0xCA7E]
/// (0xA780-0xA7A9), a small difference of two large numbers: Rdes fell from 0x0848 to 0x0800 and
/// the column fell from 1.0 to 0.31. Why Rdes steps is not traced. This pins it so a fix shows.
#[test]
fn vet1_hot_key_start_stalls_on_the_isc_drop() {
    let Some(mut host) = host() else { return };
    host.engine.state.ect_c = 90.0;
    host.engine.state.act_c = host.engine.ctl.ambient_c + 15.0;
    let r = run_text(&mut host, "start\n", 10.0);
    assert_eq!(r.status, RunStatus::Finished);
    let (mut closed_at, mut stopped_at, mut t) = (None, None, 0.0);
    while t < 40.0 && stopped_at.is_none() {
        run(&mut host, 0.25);
        t += 0.25;
        if closed_at.is_none() && readings(&host).closed_loop {
            closed_at = Some(t);
        }
        if host.engine.ctl.mode != EngineMode::Run {
            stopped_at = Some(t);
        }
    }
    eprintln!("closed loop at {closed_at:?} s, stopped at {stopped_at:?} s");
    let (closed, stopped) = (closed_at.expect("the loop closes"), stopped_at.expect("the engine stops"));
    assert!((15.0..25.0).contains(&closed) && stopped > closed && stopped - closed < 6.0);
}

/// Running on the plant, VET1 stores one continuous-memory code, 214 (CID circuit), and lights the
/// MIL (LSO 5): CID is in its HSI mask ([0xCA02] = 1) and the plant drives no CID. The code is
/// the bit in KAM 0x0758 whose entry in the table 0x2A56 is 0x0214.
#[test]
fn vet1_stores_214_with_no_cid() {
    let Some(rom) = image() else { return };
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 20.0);
    let b = &host.cpu.bus;
    let codes: Vec<u16> = (0..79u16)
        .filter(|i| b.peek8(0x0758 + i / 8) >> (i % 8) & 1 == 1)
        .map(|i| {
            let a = (0x2A56 + 2 * i - 0x2000) as usize;
            u16::from(rom[a]) | u16::from(rom[a + 1]) << 8
        })
        .collect();
    assert_eq!(codes, [0x0214]);
    assert_eq!(b.periph.lso >> 5 & 1, 1, "the MIL (LSO 5) on");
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
/// top, and for 8 s the engine stays between 5100 and 5350 rpm (run revlimit_neutral).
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
        let re1 = host.cpu.bus.peek8(0x00E1);
        cuts += (re1 & 1) as usize;
        half += (re1 >> 1 & 1) as usize;
    }
    eprintln!("{lo:.0}-{hi:.0} rpm, all-fuel cut in {cuts} and half fuel in {half} of 80 samples");
    assert!(lo > 5100.0 && hi < 5350.0, "held at the cut: {lo:.0}-{hi:.0} rpm");
    assert!(cuts > 0 && half > 0 && cuts + half == 80, "the module cuts all fuel at the top and half below it");
}

/// KOEO under the engine plant (key on, engine stopped) sends 226 and 542: the EDIS key-on
/// heartbeat is not taken as IDM (as on ANY1), and the pump monitor on ad4 stands down for the
/// plant's EGO2, which reads high with the pump off.
#[test]
fn vet1_koeo_with_the_engine_plant() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "stop\nwait 2\nkey cycle\nsti ground\nwait 57\n", 70.0);
    assert_eq!(r.status, RunStatus::Finished);
    let fast = host.codes().into_iter().find(|b| b.class == PulseClass::Fast).expect("a fast block");
    assert_eq!(fast.codes, [226, 542, 10, 111]);
}

/// KOER: with STI grounded on ad11 while the engine idles warm, the module enters the running
/// self-test (VIP_flags R2A bit 5), raises the idle and sends the six-cylinder engine ID (30).
#[test]
fn vet1_koer_enters_and_sends_the_engine_id() {
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\nsti ground\nwait 20\n", 80.0);
    assert_eq!(r.status, RunStatus::Finished);
    assert_eq!(host.cpu.bus.peek8(0x002A) & 0x20, 0x20, "KOER (R2A.5)");
    assert!(host.engine.state.rpm > 1300.0, "idle raised: {:.0}", host.engine.state.rpm);
    let blocks = host.codes();
    eprintln!("{blocks:?}");
    assert!(blocks.iter().any(|b| b.codes.first() == Some(&30)), "engine ID 30: {blocks:?}");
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

/// Every check passes, the −7 °C start included.
#[test]
fn routines_vet1_cold_start() {
    routine_on_vet1("cold-start.routine", 5, &[]);
}

/// L13 `expect synced` fails: Synflg R2E.6 is set only by a CID edge (0x653C), and the plant
/// drives no CID (runs cid_none, cid_wave).
#[test]
fn routines_vet1_dyno_sweep() {
    routine_on_vet1("dyno-sweep.routine", 3, &[13]);
}

/// L22 `expect rpm 600..950` 5 s after the restart reads 1093 rpm, above the band (not traced;
/// ANY1's L22 reads 1241 rpm, its after-start idle). The stall itself (L13, L14) passes.
#[test]
fn routines_vet1_stall() {
    routine_on_vet1("stall.routine", 2, &[22]);
}

/// L8 `expect codes pass`: 226, 542, separator, 111 under the engine plant, as
/// [`vet1_koeo_with_the_engine_plant`] pins (the bench passes).
#[test]
fn routines_vet1_koeo() {
    routine_on_vet1("koeo.routine", 0, &[8]);
}

/// L17 `expect codes pass` reads 172, 411, 538, 536 and L18 `expect not stalled` fails: VET1 enters
/// KOER and sends its engine ID ([`vet1_koer_enters_and_sends_the_engine_id`]), and the engine
/// stops before the end of the test (run koer_engine).
#[test]
fn routines_vet1_koer() {
    routine_on_vet1("koer.routine", 0, &[17, 18]);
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

/// The pull in second gear stops near 5250 rpm: in drive (Ndsflg Re3.7) the half-fuel limit is
/// 0x0390 = 1587 ticks (5250 rpm) and the cut 0x0392 = 1543 (5400 rpm), from index 3 of 0xD776.
/// Half fuel stops bank 1's pulses (every other injection in the firing order), the engine
/// loses power under load and falls back towards the clear point, so L16 `wait until rpm >= 5500`
/// times out (5048 rpm), L17 `expect airflow > 400` reads 371.6 kg/h and L19 `expect lambda
/// 0.75..0.98` reads 0.4, the mean of a cut bank and one at 0.73.
#[test]
fn routines_vet1_wot_pull() {
    routine_on_vet1("wot-pull.routine", 2, &[16, 17, 19]);
}

/// L15 `wait until phase after-start` times out and L16 `expect phases crank after-start` fails:
/// as on ANY1, no row of VET1's startup table (0xC684) is all zero, so it has no after-start
/// phase; the crank goes to Underspeed, then Warm-up.
#[test]
fn routines_vet1_key_start() {
    routine_on_vet1("key-start.routine", 4, &[15, 16]);
}

/// Only L16 `expect phases crank after-start warm-up closed-loop` fails, for the missing
/// after-start phase (as [`routines_vet1_key_start`]); the phases seen end warm-up, closed loop.
#[test]
fn routines_vet1_cold_start_key() {
    routine_on_vet1("cold-start-key.routine", 3, &[16]);
}

/// Every check passes: cranked at wide-open throttle, VET1 shows Clear flood and does not start.
#[test]
fn routines_vet1_flood_clear() {
    routine_on_vet1("flood-clear.routine", 2, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_vet1_cover_every_builtin() {
    let src = include_str!("engine_vet1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_vet1(\"{file}\"")), "{file} has no test");
    }
}
