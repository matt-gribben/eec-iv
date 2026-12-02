//! ANY1 (58665f2f, the native EDIS-6 strategy) on its own engine, the 4.0 OHV Cologne V6 its
//! application links to (EDIS E4 S9; build plan `docs/plans/evidence/edis-e4/build-plan.md`,
//! research `research/05-hardware-io/edis-native/ANY1.md` §9.4, §11 and
//! `research/05-hardware-io/engine-4.0-ohv.md`).
//!
//! Every image is ANY1.bin from the library (`58665f2f/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::defs::{Doc, Value};
use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::sto::{PulseClass, StoBlock};

/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";

fn any1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}

/// ANY1.bin from the library.
fn image() -> Option<Vec<u8>> {
    let l = any1();
    common::required(&common::member_path(&l.source, &l.reference_member().image))
}

/// ANY1's engine plant, from its ledger.
fn engine() -> EngineSim {
    EngineSim::for_ledger(any1()).expect("ANY1 declares engine")
}

/// Every engine a library ledger links loads from its definition file at run time (boost plan
/// B1, AGENTS.md rule 2), and holds the numbers the compiled table held before (so every golden
/// stands): the plant's displacement within 0.5 % of the file's measured one (the 5.0 HO's 4.94 l
/// against its 4942 cm³), and the four engines' injectors, thermostat, TP counts, stoich and
/// RPM ceiling as they were. No engine value is compiled in: the old literals are gone from the
/// plant's source.
#[test]
fn engine_files_load_and_match_the_goldens() {
    let lib = common::library();
    let mut seen = std::collections::BTreeSet::new();
    for l in lib.ledgers.iter().filter(|l| l.profile.engine.is_some()) {
        let k = eec_emu::engine::plant_def_for(l).unwrap_or_else(|e| panic!("{}: {e}", l.source));
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/engines");
        let text = std::fs::read_to_string(root.join(format!("{}.toml", k.id))).unwrap();
        let d = Doc::parse(&text, &k.id).unwrap();
        assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(k.firing_order.len() as i64)), "{}: cylinders", k.id);
        let litres = d.field("geometry.displacement").unwrap().si().unwrap() * 1e3;
        assert!((k.displacement_l / litres - 1.0).abs() <= 0.005, "{}: {} l against the file's {litres} l", k.id, k.displacement_l);
        seen.insert(k.id.clone());
    }
    assert!(seen.len() >= 5, "{seen:?}");
    let k = |id: &str| eec_emu::defs::PlantDef::find(&[std::path::Path::new(env!("CARGO_MANIFEST_DIR"))], id).unwrap();
    let was = |k: &eec_emu::defs::PlantDef| (k.firing_order.clone(), k.bank_of.clone(), k.displacement_l, k.injector_low_gps, k.injector_gps, k.injector_breakpoint_g);
    assert_eq!(was(&k("ford-302-ho-1989")), (vec![1, 3, 7, 2, 6, 5, 4, 8], vec![0, 0, 0, 0, 1, 1, 1, 1], 4.94, 3.289, 2.475, 3.447e-3));
    assert_eq!(was(&k("ford-cologne-4.0-ohv-1993")), (vec![1, 4, 2, 5, 3, 6], vec![0, 0, 0, 1, 1, 1], 4.0, 2.599, 2.468, 4.877e-3));
    #[allow(clippy::approx_constant)]
    let essex = (vec![1, 4, 2, 5, 3, 6], vec![0, 0, 0, 1, 1, 1], 3.797, 6.28, 4.262, 9.22e-3);
    assert_eq!(was(&k("ford-essex-3.8-sc-1994")), essex);
    assert_eq!(was(&k("ford-cosworth-yb-2.0-turbo")), (vec![1, 3, 4, 2], vec![0, 0, 0, 0], 1.993, 3.75, 3.75, 0.0));
    for id in ["ford-302-ho-1989", "ford-cologne-4.0-ohv-1993", "ford-essex-3.8-sc-1994", "ford-cosworth-yb-2.0-turbo"] {
        let k = k(id);
        assert_eq!((k.thermostat_open_c, k.thermostat_full_c, k.tp_closed, k.tp_wot, k.stoich, k.max_rpm), (89.0, 100.0, 176, 900, 14.64, 6400.0), "{id}");
    }
    // The plant's source holds none of the old engine numbers.
    for f in ["src/engine.rs", "src/ignition.rs", "src/cycle.rs"] {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for lit in ["3.289", "2.475", "3.447e-3", "2.599", "2.468", "4.877e-3", "6.28,", "4.262", "9.22e-3", "14.64", "max_rpm: 6400", "thermostat_open_c: 89", "tp_closed: 176"] {
            assert!(!code.contains(lit), "{f} holds the engine constant {lit}");
        }
    }
    let link = |l: &StrategyLedger| l.description.applications.iter().find_map(|a| a.engine()).map(str::to_string);
    assert_eq!(link(common::gufb()).as_deref(), Some("ford-302-ho-1989"));
    assert_eq!(link(any1()).as_deref(), Some("ford-cologne-4.0-ohv-1993"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.bank_of.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], &[0u8, 0, 0, 1, 1, 1][..], 4.0));
}

/// ANY1.bin on its own engine, the routines' host (module power, the key, STO decoding from HSO 9).
fn host() -> Option<BenchHost> {
    Some(BenchHost::new(machine_with_rom(&image()?).unwrap(), engine()))
}

/// Runs routine `text` on `host`, printing its log.
fn run_text(host: &mut BenchHost, text: &str, max_s: f64) -> RoutineRun {
    let run = host.run(routine::parse(text).unwrap(), max_s);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    run
}

/// `secs` more on `host`, with no watchdog reset or illegal opcode.
fn run(host: &mut BenchHost, secs: f64) {
    let s = host.run_seconds(secs);
    assert_eq!(s.watchdog_resets + s.illegal, 0, "no watchdog resets or illegal opcodes");
}

fn readings(host: &BenchHost) -> DashboardReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs (the ignition
/// switch's start timing, as the routine `start` step turns it), 3 s, then free running.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.mode(), EngineMode::Run, "started");
    assert!(!host.engine.ctl.hold_rpm, "free running");
}

/// Hot start on the dyno, then free running for 60 s: the module holds the engine at idle on its
/// own (idle-air valve, spark and fuel against the 4.0's torque) and reads the engine's RPM
/// within 2 %. Over the last 20 s the idle stays between the ROM's underspeed exit (650 rpm,
/// ANY1.md §11.5, FACT) and 1500 rpm, within 100 rpm. Run with the S9 review's fuel accounting:
/// the module brought the idle down from about 1350 rpm at 1 s to 890 at 25 s and 750 from 45 s,
/// the idle-air duty falling with it from 0.59 to 0.30. That is the ROM's desired idle
/// ([`any1_desired_idle_is_the_roms`], ANY1.md §11.11): 1232 rpm at the start, the after-start
/// adders falling away at 5 s and 35 s, then its base, 752 rpm.
#[test]
fn any1_starts_and_idles_on_its_own_engine() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut idle = Vec::new();
    for i in 0..60 {
        run(&mut host, 1.0);
        let (e, r) = (&host.engine, readings(&host));
        eprintln!("{:2} s: {:.0} rpm (module {:.0}), ISC {:.2}, torque {:.1} N·m, λ {:.3?}, closed loop {}", i + 1, e.state.rpm, r.rpm, e.out.isc_duty, e.state.torque_nm, e.state.lambda, r.closed_loop);
        assert!(e.mode() == EngineMode::Run && !e.state.stalled, "running at {i} s");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "the module reads {} rpm, the engine {:.0}", r.rpm, e.state.rpm);
        idle.push(e.state.rpm);
    }
    let (lo, hi) = idle[40..].iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    eprintln!("idle {lo:.0}-{hi:.0} rpm over the last 20 s, ISC {:.2}", host.engine.out.isc_duty);
    assert!(lo > 650.0 && hi < 1500.0 && hi - lo < 100.0, "a steady idle between 650 and 1500 rpm: {lo:.0}-{hi:.0}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve in its working range");
}

/// A Ford byte function at `addr` of `rom` (from 0x2000): (X, Y) pairs, X falling, signed X;
/// `x` interpolated between the pairs around it, the end values beyond them.
fn byte_fn(rom: &[u8], addr: usize, x: i32) -> f64 {
    let pair = |i: usize| (rom[addr - 0x2000 + 2 * i] as i8 as i32, rom[addr - 0x2000 + 2 * i + 1] as f64);
    let mut i = 0;
    while pair(i).0 > x && pair(i).0 != -128 {
        i += 1;
    }
    if i == 0 {
        return pair(0).1;
    }
    let ((x1, y1), (x0, y0)) = (pair(i - 1), pair(i));
    y0 + (y1 - y0) * f64::from(x - x0) / f64::from(x1 - x0)
}

/// ANY1's desired idle (Dsdrpm, RAM 0x0176, rpm / 16), the routine at 0x916D-0x938C that is A9L's
/// Update_Idle desired-RPM part (aligned 0x9179 ↔ A9L 0x592D, 0x9388 ↔ 0x5B2D), traced
/// (ANY1.md §11.11). In rpm / 8: fn 0xC0CE of ECT (Rab, °F / 2) + fn 0xC0DE of ACT (Rac) +
/// Bzzrpm [0xCC60] = 25 while Atmr1 (Rc0) < [0xCC71] = 5 s + fn 0xCD38 of the start ECT (Raa,
/// 16 everywhere) while Atmr1 < [0xCC70] = 35 s; halved, rising at once and falling through the
/// filter 0x6299 (Desnlo, 0x0172); plus Nubase [0xCC5C] = 94 (752 rpm; TRLOAD [0xD71D] = 3
/// takes the neutral branch); halved again. The other adders are 0 on ANY1.bin.
/// - While cranking (Atmr1 0) the byte is that sum, from the ROM's own bytes and readings, within
///   one count: 102 (1632 rpm) at −7 °C (ECT +552, the after-start +328) and 77 (1232 rpm) hot at
///   88 °C (ECT 0, ACT about +152, after-start +328).
/// - Hot and free running, from 60 s it is Nubase alone, 47 (752 rpm), and the engine idles
///   within 3 % of it: the plant follows the ROM's target once warm.
/// - At the two routine checks that miss their band: 99 (1584 rpm) at `cold-start.routine` L11
///   (5 s after a −7 °C start), and
///   69 (1104 rpm) at `stall.routine` L22 (5 s after the restart; Named (change 4): 70 before,
///   the restart caught at the fixed 0.5 s, now 0.42 s into its crank).
///   (71, 1136 rpm, before the EDIS E4 branch review: the plant then stalled the engine on its
///   take-off in first, λ 0.31-0.5 at 3.8-3.9 s, where it now burns that charge partly and
///   stalls lugging in fifth at 7.6 s, as the routine means, so the restart comes later.)
#[test]
fn any1_desired_idle_is_the_roms() {
    let Some(rom) = image() else { return };
    let w = |a: usize| u16::from_le_bytes([rom[a - 0x2000], rom[a - 0x2000 + 1]]) as i32;
    let b = |a: usize| rom[a - 0x2000] as i32;
    assert_eq!((w(0xCC5C), w(0xCC60), b(0xCC71), b(0xCC70), b(0xD71D)), (94, 25, 5, 35, 3), "Nubase, Bzzrpm, Bzztm, Tkdtm, TRLOAD");
    for (temp, ambient, want) in [(-7.0, -7.0, 102), (88.0, 20.0, 77)] {
        let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        let r = run_text(&mut host, &format!("ambient {ambient}\nengine-temp {temp}\nwarmup 1\n"), 10.0);
        assert_eq!(r.failed, 0);
        host.engine.set_mode(EngineMode::Crank);
        run(&mut host, 0.3);
        let m = &host.cpu.bus;
        let (raa, rab, rac) = (m.peek8(0xAA) as i8 as i32, m.peek8(0xAB) as i8 as i32, m.peek8(0xAC) as i8 as i32);
        assert_eq!((host.engine.mode(), m.peek8(0xC0)), (EngineMode::Crank, 0), "cranking, Atmr1 0");
        let adders = byte_fn(&rom, 0xC0CE, rab) + byte_fn(&rom, 0xC0DE, rac) + f64::from(w(0xCC60)) + byte_fn(&rom, 0xCD38, raa);
        let sum = (f64::from(w(0xCC5C)) + 2.0 * (adders / 2.0).floor()) / 2.0;
        let got = m.peek8(0x0176);
        eprintln!("{temp} °C: Raa {raa} Rab {rab} Rac {rac}, adders {adders:.2} (rpm / 8), Dsdrpm {got} ({} rpm), sum {sum:.2}", got as u32 * 16);
        assert!((f64::from(got) - sum).abs() <= 1.0, "{temp} °C: Dsdrpm {got} against {sum:.2}");
        assert_eq!(got, want, "{temp} °C");
    }
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 60.0);
    let got = host.cpu.bus.peek8(0x0176);
    let rpm = host.engine.state.rpm;
    eprintln!("hot idle: Dsdrpm {got} ({} rpm), engine {rpm:.0} rpm", got as u32 * 16);
    assert_eq!(got as i32, w(0xCC5C) / 2, "Nubase alone");
    assert!((rpm / 752.0 - 1.0).abs() <= 0.03, "the engine at {rpm:.0} rpm, the ROM's 752");
    // The routines up to the check that misses: the text before L11, and before L22.
    // Named (N1, na-breathing.md): 71 after the restart of stall.routine (69 before, 70 before the
    // cold-start plant). The word is falling through Desnlo's filter at the read (1168, 1152,
    // 1136, 1088 rpm at 1 s steps), 5 s after the `start` step, so it moves with the instant the
    // engine catches; the stall itself now comes at 8 mph (the routine waits for walking pace).
    // Named (RUTH R11, r11-plant-physics.md section 3): 98 at cold-start L11 (99 before). The
    // coolant warms by the engine's own heat balance, faster in the first seconds of a cold fast
    // idle, so 5 s after the -7 degC start the ROM's coolant adder is one count lower.
    // Named (2026-11-29, the manifold air swept out by the flow and the ACT sensor's lag from
    // a probe's time constant): 66 after stall.routine's restart, the engine catching at another
    // instant of the filter's fall.
    // Named (2026-11-30, the sourced starter line and Burrows' start ratio: the restart cranks and
    // catches at another instant): 65 after stall.routine's restart.
    for (file, upto, want) in [("cold-start.routine", "expect running", 98), ("stall.routine", "expect running", 65)] {
        let mut h = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
        let r = run_text(&mut h, &text[..text.rfind(upto).unwrap()], 200.0);
        assert_eq!(r.status, RunStatus::Finished, "{file}");
        let got = h.cpu.bus.peek8(0x0176);
        eprintln!("{file}: Dsdrpm {got} ({} rpm), engine {:.0} rpm", got as u32 * 16, h.engine.state.rpm);
        assert_eq!(got, want, "{file}");
    }
}

/// The fuel ANY1 asks for is the fuel the 4.0 gets, and its closed loop holds λ at 1.
/// - Open loop on the dyno (1000 rpm closed throttle, 2500 rpm part throttle), cold (20 °C) and
///   hot (88 °C), with the port film off so the fuel delivered is compared: the
///   mixture from the injector pulses, through the module's own two-slope model, is what the
///   module commanded within 2 % (the "matched" band, engine-physics.md §3). What it commanded
///   is Lambse with the ROM's hot-air trim: both slopes in use are divided by
///   (4096 + [0x0310]) / 4096 (0x712C-0x714E, ANY1.md §11.1, FACT), so the fuel is that much
///   more than Lambse asks; 0x0310 is 0 with the intake air at 20 °C (run
///   `inj_slope_trim_act_268`) and not 0 at 88 °C.
/// - Hot and free running, the loop closes within 40 s (16.75 s after the dyno let go on the
///   first run), and 15 s later both banks' λ averages within 0.02 of 1 over 30 s (1.007 and
///   1.008 on the first run).
#[test]
fn any1_reaches_closed_loop_with_lambda_near_one() {
    let Some(rom) = image() else { return };
    for temp in [20.0, 88.0] {
        let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), engine());
        let text = format!("ambient 20\nwarmup 1\nengine-temp {temp}\nhold 1000\nstart\nwait 4\n");
        let r = run_text(&mut host, &text, 30.0);
        assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
        // The fuel delivered, not what burns: no port film. Named (cold-start plant, change 3): the
        // film is turned off once the engine runs, not before the start: with no film a cold
        // crank's fuel (many times stoichiometric) cannot burn, so the engine would never catch.
        host.engine.cfg.fuel_film = None;
        for (rpm, throttle) in [(1000.0, 0.0), (2500.0, 0.2)] {
            host.engine.ctl.rpm = rpm;
            host.engine.ctl.throttle = throttle;
            run(&mut host, 3.0);
            let r = readings(&host);
            assert!(!r.closed_loop, "{temp} °C {rpm} rpm: open loop");
            let trim = host.cpu.bus.peek16(0x0310) as f64;
            let asked = r.lambse1 * 4096.0 / (4096.0 + trim);
            let lambda = host.engine.state.lambda[0];
            eprintln!("{temp} °C {rpm} rpm throttle {throttle}: λ {lambda:.3}, Lambse {:.3}, 0x0310 {trim}, asked {asked:.3}, ratio {:.4}", r.lambse1, lambda / asked);
            if temp < 50.0 {
                assert_eq!(trim, 0.0, "no hot-air trim at 20 °C");
            }
            assert!((lambda / asked - 1.0).abs() <= 0.02, "{temp} °C {rpm} rpm: λ {lambda:.3} against {asked:.3}");
        }
    }
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut waited = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        waited += 0.25;
        assert!(waited <= 40.0, "the loop closes within 40 s");
    }
    eprintln!("closed loop {waited} s after the dyno let go");
    run(&mut host, 15.0);
    let (mut lam, mut n, mut lambse) = ([0.0f64; 2], 0.0, (f64::MAX, f64::MIN));
    for _ in 0..300 {
        run(&mut host, 0.1);
        let r = readings(&host);
        assert!(r.closed_loop);
        for (sum, l) in lam.iter_mut().zip(&host.engine.state.lambda) {
            *sum += l;
        }
        lambse = (lambse.0.min(r.lambse1), lambse.1.max(r.lambse1));
        n += 1.0;
    }
    let lam = [lam[0] / n, lam[1] / n];
    eprintln!("closed loop: λ {lam:.3?}, Lambse {:.3}..{:.3}", lambse.0, lambse.1);
    assert!(lam.iter().all(|l| (l - 1.0).abs() <= 0.02), "λ {lam:?}");
    assert!(lambse.1 - lambse.0 > 0.005, "Lambse moves: the loop is working");
}

/// The codes of the blocks of `class`.
fn codes(blocks: &[StoBlock], class: PulseClass) -> Vec<Vec<u16>> {
    blocks.iter().filter(|b| b.class == class).map(|b| b.codes.clone()).collect()
}

/// KOER: hot, free running at idle 30 s, STI grounded. ANY1 sends its engine ID (3, the six
/// cylinders) as slow pulses, raises the idle for its tests, then a single pulse that asks for
/// the dynamic-response goose; on it the throttle steps to 60 % for 1 s and back. Then the fast
/// and slow code blocks. The codes are pinned as they came on the first run (EDIS E4 S9, on
/// e5f7d48 with this test): the slow block 10 (the key-on pulse), 30 (ID 3), 10 (the goose
/// prompt, 63.75 s after STI), then fast 111 and slow 111 111, a pass. Neither 412 nor 538 came
/// (R1's scripted 800 rpm plant, with no goose, had both); that is reported, not tuned: how the
/// plant answers the module's tests is a host fact (ANY1.md §9.4).
#[test]
fn any1_koer_runs_and_reports() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    run(&mut host, 30.0);
    host.set_sti(true);
    let t0 = host.now_s();
    let mut goosed = None;
    let mut peak: f64 = 0.0;
    while host.now_s() - t0 < 150.0 {
        run(&mut host, 0.25);
        peak = peak.max(host.engine.state.rpm);
        let flat: Vec<u16> = host.codes().iter().flat_map(|b| b.codes.clone()).collect();
        if goosed.is_none() && flat.windows(2).any(|w| w == [30, 10]) {
            goosed = Some(host.now_s() - t0);
            host.engine.ctl.throttle = 0.6;
            run(&mut host, 1.0);
            host.engine.ctl.throttle = 0.0;
        }
    }
    let blocks = host.codes();
    for b in &blocks {
        eprintln!("{:?} {:8.3}-{:8.3} s {:?}", b.class, b.start, b.end, b.codes);
    }
    let t = host.engine.cfg.ledger.ledger().profile.self_test.as_ref().unwrap();
    assert_eq!(harness::sto_log_full_at(&host.cpu, t), None, "the HSO log never filled");
    eprintln!("goose at {goosed:?} s after STI, idle raised to {peak:.0} rpm");
    assert!(goosed.is_some(), "the goose prompt came");
    assert!(!host.engine.state.stalled);
    assert_eq!(codes(&blocks, PulseClass::Fast), [vec![111]]);
    assert_eq!(codes(&blocks, PulseClass::Slow), [vec![10, 30, 10], vec![111, 111]]);
    assert!(blocks.iter().any(|b| b.class == PulseClass::Fast && routine::codes_pass(b)), "KOER passes");
}

/// D7: KOEO with the engine plant (key on, engine stopped): the EDIS model's key-on heartbeat on
/// IDM (64 µs every 262.144 ms) against the window ANY1 counts IDM in (3-257 µs high, the handler
/// at 0x44CA), with the MAF at its zero-flow 16 counts (below the ROM's 20-count limit, F13). A
/// key cycle, STI grounded, 57 s. The codes are pinned as they came on the first run (EDIS E4
/// S9, on e5f7d48 with this test): on demand 226, separator, memory 111. ANY1 does not take the
/// EDIS's key-on heartbeat as IDM: the bench's 2 kHz wave passes (111, EDIS E4 S4), and without
/// IDM the bench also sends 226 (run `koeo_no_idm`). The slow block repeats 226 and starts on 111
/// before the 57 s end.
#[test]
fn any1_koeo_with_the_engine_plant() {
    let Some(mut host) = host() else { return };
    run(&mut host, 2.0);
    assert_eq!(host.engine.mode(), EngineMode::Off);
    host.key_cycle().unwrap();
    host.set_sti(true);
    run(&mut host, 57.0);
    let blocks = host.codes();
    for b in &blocks {
        eprintln!("{:?} {:8.3}-{:8.3} s {:?}", b.class, b.start, b.end, b.codes);
    }
    let t = host.engine.cfg.ledger.ledger().profile.self_test.as_ref().unwrap();
    assert_eq!(harness::sto_log_full_at(&host.cpu, t), None, "the HSO log never filled");
    assert_eq!(codes(&blocks, PulseClass::Fast), [vec![10], vec![226, 10, 111]], "the key-on pulse, then the fast block");
    let slow = codes(&blocks, PulseClass::Slow);
    assert_eq!(slow.len(), 1);
    assert_eq!(slow[0][..4], [226, 226, 10, 111]);
}


// ------------------------------------------------------------------------------- routines_any1

/// Runs built-in `file` on ANY1's own engine headlessly, as `routines_a9l` does on A9L, and checks
/// its outcome as it came on the first run (EDIS E4 S9, on e5f7d48 with these tests; re-run with
/// the S9 review's bank-fire fuel accounting): it finishes, with `passed` checks passing and the
/// checks on `failed_lines` failing, in order.
fn routine_on_any1(file: &str, passed: usize, failed_lines: &[usize]) {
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

/// Built-in routine `file` on ANY1 up to (not including) the first line that starts with
/// `upto`, so a test can read the module and the plant at that instant; the host and the run.
fn routine_upto_on_any1(file: &str, upto: &str) -> Option<(BenchHost, RoutineRun)> {
    let mut host = host()?;
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == file).unwrap().1;
    let at = text.find(&format!("\n{upto}")).expect("the step") + 1;
    let run = host.run(routine::parse(&text[..at]).unwrap(), 900.0);
    for l in &run.log {
        eprintln!("{file} {:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    Some((host, run))
}

/// The warm idle the routine expects holds, and the restart after a heat soak idles in band.
#[test]
fn routines_any1_hot_restart() {
    routine_on_any1("hot-restart.routine", 3, &[]);
}

/// The EDIS limp-home: SAW wire pulled at idle, 10° from the EDIS, the engine runs on, back.
#[test]
fn routines_any1_edis_los() {
    routine_on_any1("edis-los.routine", 10, &[]);
}

/// L11 `expect idle-error -200..400` 5 s after a −7 °C start reads +424 rpm (RUTH R13: against the
/// ROM's own desired idle; before, `expect rpm 700..1600` read 2059 rpm). The ROM's desired idle
/// then is 1584 rpm (Dsdrpm 99, falling from 1632 as the 5 s after-start adder ends; ECT +552 at
/// −7 °C, [`any1_desired_idle_is_the_roms`], ANY1.md §11.11): the engine runs over 400 rpm above
/// the ROM's target at the idle-air duty the ROM commands, so the miss is the plant's (its idle air
/// and friction when cold, RUTH R11), not the ROM's. L16 and L17 pass: λ 1.0 3 s
/// after the loop closes, and the warm idle. Named (2026-11-29, the manifold air swept out by
/// the flow and the ACT sensor's lag from a probe's time constant): L11 now reads +399.5 and
/// passes, at the edge; the cold idle stays the plant's open item (no friction against oil
/// temperature), so this moves again when that is modelled.
///
/// L15 waits 3 s after the loop closes (cold-start-fixes.md F6). Read at the instant it closed
/// (ANY1-cold-start-plant.md section 1) the check tested the open-loop mixture: ANY1 commands
/// Lambse 0.961 there (0xC958 less 0xC908, not re-initialised at the switch, 0x73A3-0x73B6), and
/// the 10x warm-up closes the loop (Atmr2 at 80 s from 60 °F) as the ECT byte steps to 80 °C,
/// where the ROM drops its desired air and takes the closed-throttle air [0xCC40] off the valve
/// (0x968C-0x96C4): a sag from 754 to 689 rpm that runs about 3.5 % rich on the old plant and the
/// new alike. The old plant passed because its dip was over 0.2 s before the read; with the film
/// it lasted longer and the read fell in it (λ 0.942). ANY1's own film compensation
/// (0x7FD5-0x8133) has no gain at closed throttle (Rec.3, 0x80A3).
///
/// Named (2026-11-30, the cold burn: at -7 degC the map's slower burn puts ANY1's cold spark
/// nearer its best torque, so the cold fast idle carries more torque): L11, the fast-idle check
/// 5 s after the start, reads 401 rpm over ANY1's target against the routine's 400. ANY1's cold
/// idle above its target is the open item of ANY1.md section 11.11 (README).
#[test]
fn routines_any1_cold_start() {
    routine_on_any1("cold-start.routine", 4, &[11]);
}

/// L13 `expect synced` fails: R2E.6 is never set on an EDIS PIP (D9, FACT); the module reads
/// 5992 rpm at 6000 and 699 at 700.
#[test]
fn routines_any1_dyno_sweep() {
    routine_on_any1("dyno-sweep.routine", 3, &[13]);
}

/// Every check passes (RUTH R13). L22 `expect idle-error -150..200` 5 s after the restart reads
/// the engine against the ROM's own desired idle, then about 1100 rpm (Nubase 752 plus the
/// after-start adders, still falling through Desnlo's filter: [`any1_desired_idle_is_the_roms`],
/// ANY1.md §11.11); the engine sits about 50 rpm above it. The old fixed band (600-950 rpm) failed
/// there at 1241 rpm on the ROM's own raised target. The stall is the lug in top gear (L13). The
/// idle falls to 752 rpm by 55 s ([`any1_starts_and_idles_on_its_own_engine`]).
#[test]
fn routines_any1_stall() {
    routine_on_any1("stall.routine", 3, &[]);
}

/// L9 `expect codes pass`: 226, separator, 111 under the engine plant, as
/// [`any1_koeo_with_the_engine_plant`] pins (the bench passes, EDIS E4 S4).
#[test]
fn routines_any1_koeo() {
    routine_on_any1("koeo.routine", 0, &[9]);
}

/// Every check passes: the codes are a pass (L22) and the engine runs (L23). The idle is raised
/// for the test (L9 waits for the KOER phase), and the routine gives the dynamic-response goose (L18-L20,
/// 60 % throttle for 1 s about 66 s after STI is grounded, after ANY1's prompt at about 63.75 s,
/// [`any1_koer_runs_and_reports`]). Before the EDIS E4 branch review the routine had no goose
/// and L12 failed on 538 (insufficient RPM change).
#[test]
fn routines_any1_koer() {
    routine_on_any1("koer.routine", 2, &[]);
}

/// Every check passes: three take-offs, 25 mph, back to idle at about 790 rpm. (Before the S9
/// review the plant counted the bank-fire pulses that ended in the last cycle, which held one or
/// three in place of two whenever the RPM changed; λ jumped about 2× or 0.67× for a step, and every
/// driving routine stalled at take-off. `engine::tests::bank_fire_fuel_is_smooth_through_rpm_changes`.)
#[test]
fn routines_any1_city_drive() {
    routine_on_any1("city-drive.routine", 9, &[]);
}

/// Every check passes: 57 mph in fifth, λ 1.0, idle at 752 rpm after.
#[test]
fn routines_any1_highway() {
    routine_on_any1("highway.routine", 4, &[]);
}

/// Every check passes (RUTH R13): the pull runs to the engine file's rated power speed, 4200 rpm
/// on the 4.0 OHV (`wait until rated-pct >= 100`), below ANY1's limiter, where the old fixed
/// `rpm >= 5500` ran into the limiter and timed out ([`any1_wot_pull_to_its_limiter`]). L17 `ve >
/// 0.4` passes; L18 `spark 10..40` passes on the module's own command, fired as commanded
/// (asserted); L19 reads the mixture the module asks, which each bank delivers.
#[test]
fn routines_any1_wot_pull() {
    let Some((host, run)) = routine_upto_on_any1("wot-pull.routine", "throttle 0") else { return };
    let verdict = |line: usize| run.log.iter().find(|l| l.line == line && matches!(l.kind, LogKind::Pass | LogKind::Fail)).map(|l| l.kind);
    assert_eq!(run.status, RunStatus::Finished);
    assert_eq!((verdict(17), verdict(18), verdict(19)), (Some(LogKind::Pass), Some(LogKind::Pass), Some(LogKind::Pass)), "L17, L18 and L19 pass");
    assert!(run.log.iter().all(|l| l.kind != LogKind::Fail), "L16 reaches the rated speed: {:?}", run.log);
    let (fired, rom) = (host.engine.out.spark_adv.expect("a spark fired"), readings(&host).spark_adv);
    assert!((fired - rom).abs() <= 0.5, "L18's spark is the module's own: fired {fired}, commanded {rom}");
}

/// ANY1's own limiter, reached by the pull with the old fixed target (`wait until rpm >= 5500`,
/// kept here as test data): it stops bank 2's pulses on a PIP pair under 1602 ticks,
/// 5202 rpm, and holds that until both are over 1720 ticks, 4845 rpm (R2f.0, R2f.2: no HSO 7
/// pulse), and cuts all fuel above 5400 rpm (R2f.3; ANY1.md §11.3, FACT). The wait times out.
///
/// Named (N1, na-breathing.md): the outcome moved with the engine's wide-open breathing (95.6 kPa
/// at 5200 rpm where the legacy divider gave 72).
/// - On bank 1 alone the engine still out-pulls the road in second and creeps up from 5190 to
///   5300 rpm over the 6 s to the timeout, with bank 2 cut throughout (R2f = 0x15); before, it
///   hunted just under 5202 rpm.
/// - `expect spark 10..40` passes at 13°: the module's own command, fired as commanded
///   (asserted). It was 8.8° while the plant's ACT sensor read the heat-soaked 60 s state; with
///   the sensor following the swept-out manifold air (5-8 s at full throttle) ANY1 reads 29 degC
///   at the limiter and takes less of its hot-air retard (run 2026-11-29).
/// - The mixture: through the pull the module asks 0.76 to 0.78 (Lambse 0.867 to 0.875 with its
///   hot-air slope trim, Lambse × 4096 / (4096 + [0x0310]), ANY1.md §11.1), and each fuelled bank
///   gets it. Two seconds after the limiter takes hold it raises Lambse towards 1 (0.883 to 1.008
///   over 3.5 s, bank 2 still cut), so at the lambda check's instant it asks 0.878 and bank 1 reads
///   0.879. OPEN: why Lambse rises on the limiter is not traced (the legacy plant never held the
///   limiter this long, and asked 0.703 to 0.709 at its lower load).
///
/// The lambda check reads the banks' mean at the timeout, bank 2 carrying no fuel: its verdict
/// is the limiter's, not the mixture's, so it is printed and not judged. On the limiter the
/// request moves faster than the mixture follows it (with the manifold air swept out by the flow
/// the pull reaches the limiter sooner, and at the timeout ANY1 asks 0.89 while bank 1 still
/// reads 0.99, run 2026-11-29), so delivery is judged on a second run during the climb, at 4800
/// rpm, where the request is steady (0.814 through 3300-4900 rpm).
#[test]
fn any1_wot_pull_to_its_limiter() {
    let Some(mut host) = host() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "wot-pull.routine").unwrap().1.replacen("wait until rated-pct >= 100", "wait until rpm >= 5500", 1);
    let run = host.run(routine::parse(&text[..text.find("\nthrottle 0").unwrap() + 1]).unwrap(), 900.0);
    let verdict = |line: usize| run.log.iter().find(|l| l.line == line && matches!(l.kind, LogKind::Pass | LogKind::Fail)).map(|l| l.kind);
    assert_eq!(run.status, RunStatus::Finished);
    let (fired, rom) = (host.engine.out.spark_adv.expect("a spark fired"), readings(&host).spark_adv);
    assert_eq!((verdict(16), verdict(17), verdict(18)), (Some(LogKind::Fail), Some(LogKind::Pass), Some(LogKind::Pass)), "the wait times out, VE and the spark pass");
    assert!((fired - rom).abs() <= 0.5 && (10.0..16.0).contains(&rom), "the spark is the module's own: fired {fired}, commanded {rom}");
    let m = &host.cpu.bus;
    let trim = 4096.0 / (4096.0 + m.peek16(0x0310) as f64);
    let ask = [m.peek16(0x0360), m.peek16(0x0362)].map(|w| w as f64 / 32768.0 * trim);
    let lam = [host.engine.state.lambda.bank_or_last(0), host.engine.state.lambda.bank_or_last(1)];
    let bank2_cut = m.peek8(0x2F) & 4 != 0;
    eprintln!("at the timeout: {:.0} rpm, asked {ask:.3?}, λ {lam:.3?}, bank 2 cut {bank2_cut}, lambda {:?}", host.engine.state.rpm, verdict(19));
    assert!((0.75..0.95).contains(&ask[0]), "the ROM's mixture on the limiter: {ask:?}");
    // Delivery during the climb: both banks fuelled, the request steady.
    {
        let Some(mut h) = crate::host() else { return };
        let climb = text[..text.find("wait until rpm >= 5500").unwrap()].to_string() + "wait until rpm >= 4800 timeout 20\n";
        let r = h.run(routine::parse(&climb).unwrap(), 200.0);
        assert_eq!(r.status, RunStatus::Finished);
        let m = &h.cpu.bus;
        let trim = 4096.0 / (4096.0 + m.peek16(0x0310) as f64);
        let ask = [m.peek16(0x0360), m.peek16(0x0362)].map(|w| w as f64 / 32768.0 * trim);
        let lam = [h.engine.state.lambda.bank_or_last(0), h.engine.state.lambda.bank_or_last(1)];
        for b in 0..2 {
            assert!((lam[b] / ask[b] - 1.0).abs() < 0.015, "bank {} delivers the λ it asks at {:.0} rpm: {lam:?} against {ask:?}", b + 1, h.engine.state.rpm);
        }
    }
    // Back to neutral and idle: the rest of the routine passes.
    let rest = host.run(routine::parse(&text[text.find("\nthrottle 0").unwrap() + 1..]).unwrap(), 200.0);
    assert_eq!((rest.status, rest.failed), (RunStatus::Finished, 0), "{:?}", rest.log);
}

/// The prime, crank and warm-up phases are ANY1's own (EDIS E4 S10): L10 `expect phases power-up
/// prime key-on` and L11 `expect not fuel-pump` pass, and the engine starts by the key (L13, L14).
/// L15 `wait until phase after-start` times out and L16 `expect phases crank after-start` fails:
/// ANY1 has no after-start phase, since no row of its startup table is all zero (ANY1.md §11.6,
/// FACT); the crank goes to Underspeed, then Warm-up (`key_any1`'s hot start).
#[test]
fn routines_any1_key_start() {
    routine_on_any1("key-start.routine", 4, &[15, 16]);
}

/// The engine starts at −7 °C by the key, the wait for the closed loop passes, and only L14
/// `expect phases crank after-start closed-loop` fails (the routine's strategy-neutral form since RUTH R7 (`r7-phases.md` section 4: no warm-up wait, L14 `expect phases crank after-start closed-loop`); it was L16 with
/// warm-up), for the missing after-start phase (as [`routines_any1_key_start`]). The phases seen: crank, underspeed, warm-up,
/// open loop, closed loop. The open loop is a moment between the two: Wrmego is set (0x7215)
/// before the chain's next pass clears R98.2 (0x7323), and a sample there reads open loop
/// with every chain item passing (reason other).
#[test]
fn routines_any1_cold_start_key() {
    routine_on_any1("cold-start-key.routine", 2, &[14]);
}

/// Every check passes: cranked at wide-open throttle, ANY1 shows Clear flood (its WOT flag set
/// while cranking, EDIS E4 S10) and the engine does not start.
#[test]
fn routines_any1_flood_clear() {
    routine_on_any1("flood-clear.routine", 2, &[]);
}

/// The scan tool (scan-tool SC7): no DCL or SCP link, so no link offers codes; L3 `scan connect`
/// fails with that, and L4 `scan read codes` and L5 `scan disconnect` with no tool connected.
#[test]
fn routines_any1_scan_codes() {
    routine_on_any1("scan-codes.routine", 0, &[3, 4, 5]);
}

/// The link KOER: no DCL or SCP link offers codes, so L8 `scan connect` fails with that, L9
/// `scan start self-test koer` and L14 `scan disconnect` with no tool connected; L11 `work
/// switches` notes the strategy asks for none, and the engine idles on (L13 passes).
#[test]
fn routines_any1_scan_koer() {
    routine_on_any1("scan-koer.routine", 1, &[8, 9, 14]);
}

/// The operator's KOER switches: the strategy declares no `[self_test] koer_switches`, so the
/// step notes it asks for none and the routine finishes with no checks.
#[test]
fn routines_any1_koer_switches() {
    routine_on_any1("koer-switches.routine", 0, &[]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_any1_cover_every_builtin() {
    let src = include_str!("engine_any1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_any1(\"{file}\"")) || src.contains(&format!("routine_upto_on_any1(\"{file}\"")), "{file} has no test");
    }
}

/// The built-in wire-fault routines (faults F2) on `BenchHost`, which has no session and so no
/// faults: L3 `fault ect open` is refused and L9 `expect fault-codes` finds no active fault. The
/// session runs them (tests/faults.rs: A9L 51, RUTH P0118 pending).
#[test]
fn routines_any1_wire_fault_koeo() {
    routine_on_any1("wire-fault-koeo.routine", 0, &[3, 9]);
}

/// The scan built-in on `BenchHost`: L8 `fault ect open` is refused, and L10-L13 fail with no scan
/// tool on this host.
#[test]
fn routines_any1_wire_fault_scan() {
    routine_on_any1("wire-fault-scan.routine", 0, &[8, 10, 11, 12, 13]);
}

/// 0-60 mph: the stopwatch stops at 60 mph and logs its time (`timer start until`).
#[test]
fn routines_any1_zero_to_sixty() {
    routine_on_any1("zero-to-sixty.routine", 2, &[]);
}
