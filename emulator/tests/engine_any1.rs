//! ANY1 (58665f2f, the native EDIS-6 strategy) on its own engine, the 4.0 OHV Cologne V6 its
//! application links to (EDIS E4 S9; build plan `docs/plans/evidence/edis-e4/build-plan.md`,
//! research `research/05-hardware-io/edis-native/ANY1.md` §9.4, §11 and
//! `research/05-hardware-io/engine-4.0-ohv.md`).
//!
//! Every image is ANY1.bin from the library (`58665f2f/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::defs::{Doc, Value};
use eec_emu::engine::{A9lReadings, ENGINES, EngineMode, EngineSim};
use eec_emu::harness;
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::routine::{self, BenchHost, LogKind, RoutineHost, RoutineRun, RunStatus};
use eec_emu::sto::{PulseClass, StoBlock};

/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";

fn any1() -> &'static StrategyLedger {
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

/// Each compiled-in engine's cylinders, firing order, banks and displacement are its definition
/// file's (`definitions/engines/<id>.toml`; banks there count from 1, here from 0), the
/// displacement within 0.5 % (the 5.0 HO's 4.94 l against the file's 4942 cm³). GUFB and ANY1
/// link the two engines the table holds.
#[test]
fn engine_constants_match_their_definition_files() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/engines");
    for (id, k) in ENGINES {
        let text = std::fs::read_to_string(root.join(format!("{id}.toml"))).unwrap_or_else(|e| panic!("{id}: {e}"));
        let d = Doc::parse(&text, id).unwrap_or_else(|r| panic!("{id}: {r}"));
        let ints = |p: &str| -> Vec<i64> {
            match d.field(p).and_then(|f| f.v.clone()) {
                Some(Value::Array(a)) => a.iter().map(|v| if let Value::Int(i) = v { *i } else { panic!("{id} {p}: {v:?}") }).collect(),
                other => panic!("{id} {p}: {other:?}"),
            }
        };
        assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(k.firing_order.len() as i64)), "{id}: cylinders");
        assert_eq!(ints("geometry.firing_order"), k.firing_order.iter().map(|&c| c as i64).collect::<Vec<_>>(), "{id}: firing order");
        assert_eq!(ints("geometry.bank_of_cylinder"), k.bank_of.iter().map(|&b| b as i64 + 1).collect::<Vec<_>>(), "{id}: banks");
        let litres = d.field("geometry.displacement").unwrap().si().unwrap() * 1e3;
        assert!((k.displacement_l / litres - 1.0).abs() <= 0.005, "{id}: {} l against the file's {litres} l", k.displacement_l);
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

fn readings(host: &BenchHost) -> A9lReadings {
    host.readings().expect("the module is powered")
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs (the ignition
/// switch's start timing, as the routine `start` step turns it), 3 s, then free running.
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.ctl.mode, EngineMode::Run, "started");
    assert!(!host.engine.ctl.hold_rpm, "free running");
}

/// Hot start on the dyno, then free running for 60 s: the module holds the engine at idle on its
/// own (idle-air valve, spark and fuel against the 4.0's torque) and reads the engine's RPM
/// within 2 %. Over the last 20 s the idle stays between the ROM's underspeed exit (650 rpm,
/// ANY1.md §11.5, FACT) and 1500 rpm, within 100 rpm. On the first run (e5f7d48) the module
/// brought the idle down from about 1320 rpm at 1 s to 890 at 25 s and 750 from 45 s, the
/// idle-air duty falling with it from 0.59 to 0.29: the ROM's own idle-up after a start, decaying.
#[test]
fn any1_starts_and_idles_on_its_own_engine() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut idle = Vec::new();
    for i in 0..60 {
        run(&mut host, 1.0);
        let (e, r) = (&host.engine, readings(&host));
        eprintln!("{:2} s: {:.0} rpm (module {:.0}), ISC {:.2}, torque {:.1} N·m, λ {:.3?}, closed loop {}", i + 1, e.state.rpm, r.rpm, e.out.isc_duty, e.state.torque_nm, e.state.lambda, r.closed_loop);
        assert!(e.ctl.mode == EngineMode::Run && !e.state.stalled, "running at {i} s");
        assert!((r.rpm - e.state.rpm).abs() <= e.state.rpm * 0.02, "the module reads {} rpm, the engine {:.0}", r.rpm, e.state.rpm);
        idle.push(e.state.rpm);
    }
    let (lo, hi) = idle[40..].iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    eprintln!("idle {lo:.0}-{hi:.0} rpm over the last 20 s, ISC {:.2}", host.engine.out.isc_duty);
    assert!(lo > 650.0 && hi < 1500.0 && hi - lo < 100.0, "a steady idle between 650 and 1500 rpm: {lo:.0}-{hi:.0}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve in its working range");
}

/// The fuel ANY1 asks for is the fuel the 4.0 gets, and its closed loop holds λ at 1.
/// - Open loop on the dyno (1000 rpm closed throttle, 2500 rpm part throttle), cold (20 °C) and
///   hot (88 °C), with the plant's cold-fuel loss off so the fuel delivered is compared: the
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
        host.engine.cfg.cold_fuel_loss = 0.0;
        let text = format!("ambient 20\nwarmup 1\nengine-temp {temp}\nhold 1000\nstart\nwait 4\n");
        let r = run_text(&mut host, &text, 30.0);
        assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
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
    assert_eq!(host.engine.ctl.mode, EngineMode::Off);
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
/// its outcome as it came on the first run (EDIS E4 S9, on e5f7d48 with these tests): it
/// finishes, with `passed` checks passing and the checks on `failed_lines` failing, in order.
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

/// L11 `expect rpm 700..1600` 5 s after a −7 °C start reads about 2150 rpm: ANY1's cold fast
/// idle, which the module brings down with its idle-air duty (0.66 at 5 s, 0.52 at 60 s) to about
/// 1550 rpm by 60 s (run on e5f7d48). L15 `expect lambda 0.95..1.05` reads 0.90 at the moment
/// the loop closes, before the closed loop has moved the mixture.
#[test]
fn routines_any1_cold_start() {
    routine_on_any1("cold-start.routine", 3, &[11, 15]);
}

/// L13 `expect synced` fails: R2E.6 is never set on an EDIS PIP (D9, FACT); the module reads
/// 5992 rpm at 6000 and 699 at 700.
#[test]
fn routines_any1_dyno_sweep() {
    routine_on_any1("dyno-sweep.routine", 3, &[13]);
}

/// L22 `expect rpm 600..950` 5 s after the restart reads about 1270 rpm: ANY1's idle-up after a
/// start, which falls to 890 rpm by 27 s and 750 by 45 s ([`any1_starts_and_idles_on_its_own_engine`]).
#[test]
fn routines_any1_stall() {
    routine_on_any1("stall.routine", 2, &[22]);
}

/// L8 `expect codes pass`: 226, separator, 111 under the engine plant, as
/// [`any1_koeo_with_the_engine_plant`] pins (the bench passes, EDIS E4 S4).
#[test]
fn routines_any1_koeo() {
    routine_on_any1("koeo.routine", 0, &[8]);
}

/// L12 `expect codes pass`: 538. The routine gives no dynamic-response goose after the prompt;
/// with one, KOER passes ([`any1_koer_runs_and_reports`]). The idle is raised for the test
/// (L9 waits for 1350 rpm).
#[test]
fn routines_any1_koer() {
    routine_on_any1("koer.routine", 1, &[12]);
}

/// Every driving routine stalls the engine as the clutch takes up in first: on the throttle
/// tip-in the plant's λ falls to 0.43-0.57 and its torque goes negative (on e5f7d48: fuel 1.88 g/s
/// at 739 rpm against 1.45 g/s at 892 rpm the step before, with the pulse width up only 5 %), so
/// no road speed is reached. The vehicle (gearbox, mass) is the 5.0 Mustang's stand-in.
#[test]
fn routines_any1_city_drive() {
    routine_on_any1("city-drive.routine", 0, &[11, 14, 18, 25, 26, 11, 14, 18, 25, 26, 11, 14, 18, 25, 26]);
}

/// As [`routines_any1_city_drive`].
#[test]
fn routines_any1_highway() {
    routine_on_any1("highway.routine", 0, &[10, 12, 14, 16, 18, 21, 22, 23, 32]);
}

/// As [`routines_any1_city_drive`].
#[test]
fn routines_any1_wot_pull() {
    routine_on_any1("wot-pull.routine", 0, &[10, 13, 16, 17, 18, 19, 26]);
}

/// The phase checks fail: ANY1 declares no phase profile, so the phases are the ones estimated
/// from the engine (unpowered, key-on, crank, running), and it has no fuel-pump reading (L11).
/// The engine starts by the key (L13, L14 pass).
#[test]
fn routines_any1_key_start() {
    routine_on_any1("key-start.routine", 2, &[10, 11, 15, 16]);
}

/// As [`routines_any1_key_start`]: the phase waits time out; the engine starts at −7 °C by the
/// key and the loop closes (L11, L15 pass).
#[test]
fn routines_any1_cold_start_key() {
    routine_on_any1("cold-start-key.routine", 2, &[12, 13, 14, 16]);
}

/// L12 `expect phases clear-flood` fails, as for [`routines_any1_key_start`]; at wide-open
/// throttle the engine does not start (L13 passes).
#[test]
fn routines_any1_flood_clear() {
    routine_on_any1("flood-clear.routine", 1, &[12]);
}

/// Every built-in routine has a test above.
#[test]
fn routines_any1_cover_every_builtin() {
    let src = include_str!("engine_any1.rs");
    for (file, _) in routine::BUILTIN {
        assert!(src.contains(&format!("routine_on_any1(\"{file}\"")), "{file} has no test");
    }
}
