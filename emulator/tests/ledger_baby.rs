//! 7af4e252 (BABY, the later 1991-93 Scorpio/Granada Cosworth 2.9 24V EEC-IV image, engine BOA,
//! EDIS-6): the ledger ported from GTAS4's (1GAA) by matching code
//! (`research/09-calibrations/7af4e252/ledger.toml`), its KOEO bench, its own engine (the BOA) and
//! car, its definition and its start phase, as `ledger_gtas4.rs` proves them on 1GAA. Research:
//! `research/05-hardware-io/boa-definition/BABY.md` (run logs in `runs/baby/` beside it).
//!
//! The image is BABY.bin from the library (`7af4e252/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.

mod common;

use eec_emu::addr::Addr;
use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim};
use eec_emu::identity::{self, CodeSignature};
use eec_emu::ledger::{AnalogIn, Capability, LedgerMatch, Pin, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::phase::StartPhase;
use eec_emu::routine::{self, BenchHost, RoutineHost, RoutineRun, RunStatus};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::sto::{PulseClass, StoBlock};

/// 7af4e252's strategy key.
const BABY: &str = "v3-7af4e252a55a96f0";
/// The four part-throttle spark tables, one call site, 8 x 10 each (BABY.md section 2).
const SPARK: [u16; 4] = [0xD186, 0xD1D6, 0xD226, 0xD276];
/// STI (HSI 3) grounded, every other pin high.
const STI_GROUNDED: u8 = 0xF7;

fn baby() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(BABY.parse().unwrap()).expect("the 7af4e252 ledger")
}

fn rel() -> String {
    let l = baby();
    common::member_path(&l.source, &l.reference_member().image)
}

/// BABY.bin from the library.
fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

/// The image's real path, so a session finds the ledger beside it.
fn real() -> String {
    common::corpus().join(rel()).to_str().unwrap().into()
}

fn engine() -> EngineSim {
    EngineSim::for_ledger(baby()).expect("7af4e252 declares engine")
}

/// BABY.bin on its own engine, the routines' host.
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

/// The continuous-memory bits (one per entry of the 75-code table 0x2398) at 0x0724-0x072D.
fn stored_code_bits(host: &BenchHost) -> Vec<u8> {
    (0..10u16).map(|i| host.cpu.bus.peek8(0x0724 + i)).collect()
}

/// Hot (88 °C), on the dyno at 700 rpm, the key to Start until the engine runs, 3 s, then free
/// (run eng_hot_start).
fn started_hot(host: &mut BenchHost) {
    let run = run_text(host, "ambient 20\nwarmup 1\nengine-temp 88\nhold 700\nstart\nwait 3\nhold off\n", 30.0);
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(host.engine.mode(), EngineMode::Run, "started");
}

/// The ledger loads verified with every capability ANY1's has, BABY.bin matches it through its
/// code signature (current for this build) and opens through the ledger beside it, and every
/// reference is the image's bytes.
#[test]
fn baby_ledger_loads_with_its_capabilities() {
    let reg = common::library();
    let l = baby();
    assert_eq!((l.strategy.as_str(), l.short_name.as_str()), ("7af4e252", "BABY"));
    assert_eq!(
        l.profile.capabilities,
        [Capability::Definition, Capability::Cal, Capability::Labels, Capability::Faults, Capability::KeyCycle, Capability::SelfTest, Capability::Obd, Capability::Dcl, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]
    );
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0700..=0x07FF]));
    let sig = l.signature.as_ref().expect("code.sig");
    assert_eq!((sig.name.as_str(), sig.key.to_string()), ("7af4e252", BABY.to_string()));
    let Some(rom) = image() else { return };
    let cpu = machine_with_rom(&rom).unwrap();
    let map = identity::code_map(&cpu.bus);
    let id = identity::identify_with(&cpu.bus, &map);
    assert_eq!(id.key().to_string(), BABY);
    assert_eq!(sig, &CodeSignature::of(&cpu.bus, &map, "7af4e252", id.key()), "regenerate 7af4e252/code.sig (identity_groups --signatures)");
    assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key));
    let checked = common::references_equal_image(l, &rom);
    assert!(checked >= 55, "{checked} references checked");
    let mut s = Session::with_registry((reg).clone());
    let info = s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    assert_eq!(info.get("capabilities"), Some(&Value::List(["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase", "dcl", "obd", "faults"].map(|c| Value::Str(c.into())).to_vec())));
}

/// The profile as traced (BABY.md section 2, as GTAS4.md sections 3-8): ANY1's pins, STO on HSO 9
/// with the fast block sent second, third, first; the bench holding A/C low, the EDIS key-on
/// IDM pulse (64 us low
/// every 262 ms: BABY times the low part), the PFE input inside its KOEO window and OCC on the
/// pump, purge, EGR, converter clutch and 3-4 shift outputs, no pump monitor; two injector banks
/// of three cylinders on HSO 6 and 7, the SAW on HSO 5 from the type byte 0xD81C, the IDM line
/// inverted; the engine and car links.
#[test]
fn baby_profile_is_the_traced_one() {
    let l = baby();
    let p = &l.profile;
    let t = p.self_test.as_ref().unwrap();
    assert_eq!((t.sto_line, t.sti_hsi(), t.mil_bit, t.fast_digit_order), (Pin::Hso(9), Some(3), None, [2, 3, 1]));
    let b = p.bench.as_ref().unwrap();
    assert_eq!((b.koeo_hsi_low.as_slice(), b.idm_hsi, b.koeo_idm_half_period_states, b.koeo_idm_low_states), (&[4u8][..], Some(7), Some(1_310_400), Some(320)));
    assert_eq!(b.koeo_ad, [(AnalogIn::Ad(6), 16), (AnalogIn::Ad(7), 176), (AnalogIn::Ad(10), 256), (AnalogIn::Ad(12), 655)]);
    assert_eq!(b.occ.as_ref().unwrap().outputs, [Pin::Lso(7), Pin::Bidi(1), Pin::Lso(2), Pin::Hso(1), Pin::Lso(4)]);
    assert_eq!(b.fpm, None, "BABY's pump monitor is calibrated off ([0xD87F] = 0)");
    let e = p.engine.as_ref().unwrap();
    assert_eq!((e.isc, e.evr, e.am1, e.am2), (Pin::Hso(8), Some(Pin::Lso(2)), Some(Pin::Lso(0)), Some(Pin::PortOut { addr: 0x092F, bit: 4 })));
    assert_eq!((e.inj_hso.as_slice(), e.inj_bank.as_slice(), e.spark_hso, e.pips_per_rev), (&[6u8, 7][..], &[0u8, 1][..], 5, 3));
    assert_eq!((e.ignition.output.as_str(), e.ignition.edis_from, e.ignition.selector.as_ref().map(|s| s.addr), e.ignition.idm_inverted), ("saw", Some(4), Some(Some(0xD81C)), true));
    assert_eq!((e.ad.ego1, e.ad.ego2), (AnalogIn::Ad(11), Some(AnalogIn::Ad(4))));
    let link = l.description.applications.iter().find_map(|a| a.engine());
    assert_eq!(link, Some("ford-cosworth-boa-2.9-24v"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], 2.935));
    // The ROM's Load divisor is the engine file's displacement: 5541 x 0.0882816 x 6 (BABY.md section 2).
    let engdisp = l.scalar("engdisp").and_then(|s| s.reference.as_ref()).unwrap()[0] as f64;
    assert!((engdisp * 0.0882816 * 6.0 / 1000.0 - 2.935).abs() < 0.001);
}

/// The session's `codes` response as blocks (class and codes).
fn session_blocks(s: &mut Session) -> Vec<StoBlock> {
    let v = s.execute(Command::Codes).unwrap();
    v.get("blocks")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .map(|b| StoBlock {
            class: match b.get("class").and_then(Value::as_str).unwrap() {
                "fast" => PulseClass::Fast,
                "slow" => PulseClass::Slow,
                _ => PulseClass::Other,
            },
            start: b.get("start_s").and_then(Value::as_f64).unwrap_or(0.0),
            end: 0.0,
            pulses: 0,
            codes: b.get("codes").and_then(Value::as_list).unwrap().iter().map(|c| c.as_f64().unwrap() as u16).collect(),
        })
        .collect()
}

/// The last fast block with codes, split at the separator.
fn last_fast(blocks: &[StoBlock]) -> (Vec<u16>, Vec<u16>) {
    blocks.iter().rev().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).unwrap_or_else(|| panic!("no fast block: {blocks:?}")).split_at_separator()
}

/// KOEO with STI grounded and nothing else driven (A/D 0x200, no PIP, no bench): the module's
/// own list, in the fast block (run koeo_sti_only): every bench input the KOEO bench gives, the
/// PFE window (335), the converter clutch and 3-4 shift outputs (629, 566), the driver switch
/// (576), then the separator and the continuous-memory code 512 (no key cycle).
#[test]
fn baby_koeo_with_sti_only_reports_its_codes() {
    let Some(rom) = image() else { return };
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    s.execute(Command::SetHsi { pins: STI_GROUNDED }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(60.0))).unwrap();
    let blocks = session_blocks(&mut s);
    assert_eq!(last_fast(&blocks), (vec![159, 121, 335, 522, 539, 226, 565, 556, 558, 629, 566, 576], vec![512]), "{blocks:?}");
    // The slow output starts with the same codes (the fast block's digit order undone).
    let slow = blocks.iter().find(|b| b.class == PulseClass::Slow && b.codes.len() > 1).expect("a slow block");
    assert_eq!(&slow.codes[..3], &[159, 121, 335], "{blocks:?}");
}

/// KOEO on the bench (run koeo_bench): the image opened by its path, the bench plant, 5 s, a key
/// cycle that keeps the KAM, STI grounded. The bench gives every input but one: the step at
/// 0x3BE1 asks for the driver switch on port 0x0930 bit 3 after a one-pulse prompt on STO. Left
/// alone, KOEO sends 576 (run koeo_bench); worked once the prompt has come, as the technician
/// does, KOEO passes, 111 then 111 (run koeo_bench_kd); closed from the start, it sends 577 at
/// once (run koeo_bench_sw_closed). The port is an input the switch drives, not module RAM.
#[test]
fn baby_koeo_on_the_bench() {
    let Some(rom) = image() else { return };
    let koeo = |switch: Option<bool>| -> (Vec<u16>, Vec<u16>) {
        let mut s = Session::with_registry((common::library()).clone());
        let info = s.execute(Command::Load { path: real(), image: rom.clone(), layout: None }).unwrap();
        assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{info:?}");
        let r = s.execute(Command::Plant(PlantKind::Bench)).unwrap();
        assert_eq!(r.get("owned_hsi").and_then(Value::as_f64), Some(f64::from(1u8 << 4 | 1 << 7)), "{r:?}");
        s.execute(Command::Run(RunLength::Seconds(5.0))).unwrap();
        s.execute(Command::KeyCycle).unwrap();
        let port = |s: &mut Session, closed: bool| {
            s.execute(Command::WriteRam { addr: 0x0930, bytes: vec![if closed { 0x08 } else { 0 }] }).unwrap();
        };
        if switch == Some(true) {
            port(&mut s, true);
        }
        RoutineHost::set_sti(&mut s, true);
        if switch == Some(false) {
            // Watch the STO line for the prompt: a slow block after the key cycle's blip.
            let mut waited = 0.0;
            while !session_blocks(&mut s).iter().any(|b| b.class == PulseClass::Slow && b.start > 6.0) {
                s.execute(Command::Run(RunLength::Seconds(0.1))).unwrap();
                waited += 0.1;
                assert!(waited < 15.0, "the prompt comes");
            }
            port(&mut s, true);
            s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
            port(&mut s, false);
        }
        s.execute(Command::Run(RunLength::Seconds(25.0))).unwrap();
        last_fast(&session_blocks(&mut s))
    };
    assert_eq!(koeo(None), (vec![576], vec![111]), "the switch left alone");
    assert_eq!(koeo(Some(false)), (vec![111], vec![111]), "the switch worked at the prompt");
    assert_eq!(koeo(Some(true)), (vec![577], vec![111]), "the switch closed from the start");
}


/// The definition is confirmed by the module's own lookups on its engine: hot on the dyno at
/// 2500 rpm and 20 % throttle (run axes), the four spark tables are each looked up with 10
/// columns inside 8 x 10, every defined table looked up was looked up with its column count, and
/// the spark tables' rows and columns are the ledger's axes (`axis`).
#[test]
fn baby_definition_is_confirmed_by_its_lookups() {
    let Some(rom) = image() else { return };
    let l = baby();
    assert!(l.reference_member().definition_checked);
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nhold 2500\nthrottle 20\nstart\nwait 8\n".into()), max_seconds: Some(30.0) }).unwrap();
    let v = s.execute(Command::Lookups).unwrap();
    let tables = v.get("tables").and_then(Value::as_list).unwrap();
    let hex = |a: u16| format!("0x{a:04X}");
    for a in SPARK {
        let t = tables.iter().find(|t| t.get("addr").and_then(Value::as_str) == Some(&hex(a))).unwrap_or_else(|| panic!("{a:#X} looked up"));
        assert_eq!(t.get("cols").and_then(Value::as_f64), Some(10.0), "{t:?}");
        assert_eq!(t.get("confirmed"), Some(&Value::Bool(true)), "{t:?}");
    }
    let defined: Vec<String> = l.definition.as_ref().unwrap().tables.iter().map(|t| hex(t.addr)).collect();
    let looked: Vec<&Value> = tables.iter().filter(|t| t.get("addr").and_then(Value::as_str).is_some_and(|a| defined.iter().any(|d| d == a))).collect();
    assert!(looked.len() >= 8, "most defined tables looked up: {looked:?}");
    assert!(looked.iter().all(|t| t.get("confirmed") == Some(&Value::Bool(true))), "{looked:?}");
    let ax = s.execute(Command::Axis { addr: Addr::from(0xD1D6) }).unwrap();
    let bps = |axis: &str| -> Vec<f64> {
        let a = ax.get("axes").and_then(Value::as_list).unwrap().iter().find(|a| a.get("axis").and_then(Value::as_str) == Some(axis)).unwrap().clone();
        a.get("breakpoints").and_then(Value::as_list).unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
    };
    let axis = |id: &str| l.axes.iter().find(|a| a.id == id).unwrap().axis.labels.clone();
    // The ledger's axes are the breakpoints rounded to the normaliser's own steps.
    for (got, want) in [(bps("column"), axis("rpm")), (bps("row"), axis("load"))] {
        assert_eq!(got.len(), want.len());
        assert!(got.iter().zip(&want).all(|(g, w)| (g - w).abs() <= w.abs() * 1e-3), "{got:?} against {want:?}");
    }
}

/// `key_cycle` keeps exactly the ledger's KAM: 0x0700-0x07FF as the module left it, 0x0024-0x06FF
/// cleared (BABY.md section 2, as GTAS4.md section 9).
#[test]
fn baby_key_cycle_keeps_kam() {
    let Some(rom) = image() else { return };
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let read = |s: &mut Session, from: u16, to: u16| -> Vec<Value> {
        let r = s.execute(Command::Read { addr: Addr::from(from), len: to - from + 1 }).unwrap();
        r.get("bytes").and_then(Value::as_list).unwrap().to_vec()
    };
    let kam = read(&mut s, 0x0700, 0x07FF);
    assert!(kam.iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its KAM");
    s.execute(Command::KeyCycle).unwrap();
    assert_eq!(read(&mut s, 0x0700, 0x07FF), kam, "KAM kept");
    assert!(read(&mut s, 0x0024, 0x06FF).iter().all(|b| b.as_f64() == Some(0.0)), "RAM below the KAM cleared");
}

/// Hot start on its own engine, then free running in neutral: the module holds the engine near
/// its warm idle (Dsdrpm 0x0176 = 45, 720 rpm: Nubase [0xCD0A] = 91 in rpm / 8) and closes the loop
/// once its timers have run (hot Atmr1 20 s) and Ppctr has passed Pipnum 60; over 30 s of closed
/// loop λ averages within 0.03 of 1 and the idle-air valve (HSO 8) sits in its working range.
/// The dashboard is sane: the module's RPM within 2 % of the engine's whenever it is steady, its
/// coolant within 3 °C of the plant's, the battery within 0.3 V, the spark reading the spark word
/// / 4 and the advance the EDIS fired, the pulse width the injector's, and no stored code.
#[test]
fn baby_starts_idles_and_closes_the_loop() {
    let Some(mut host) = host() else { return };
    started_hot(&mut host);
    let mut waited = 0.0;
    while !readings(&host).closed_loop {
        run(&mut host, 0.25);
        waited += 0.25;
        assert!(waited <= 60.0, "the loop closes within 60 s");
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
    let dsdrpm = host.cpu.bus.peek8(0x0176);
    eprintln!("idle median {median:.0} rpm, lowest {lo:.0}, open loop in {open} of 300, λ {lam:.3}, ISC {:.2}, Dsdrpm {dsdrpm}", host.engine.out.isc_duty);
    assert_eq!(dsdrpm, 45, "the warm idle target: 720 rpm");
    assert!(open <= 1, "closed loop throughout: open in {open} samples");
    assert!((690.0..760.0).contains(&median), "idle near 720 rpm: {median:.0}");
    assert!(lo > 650.0, "no idle dip: {lo:.0}");
    assert!((lam - 1.0).abs() <= 0.03, "λ {lam}");
    assert!((0.05..0.95).contains(&host.engine.out.isc_duty), "the idle-air valve (HSO 8) in its working range");
    let (e, r) = (&host.engine, readings(&host));
    let ect_c = (r.ect_f - 32.0) / 1.8;
    assert!((ect_c - e.state.ect_c).abs() <= 3.0, "coolant {ect_c:.1} against {:.1}", e.state.ect_c);
    assert!((r.vbat - e.state.vbat).abs() <= 0.3, "battery {} against {}", r.vbat, e.state.vbat);
    let word = host.cpu.bus.peek16(0x0258) as i16;
    assert_eq!(r.spark_adv, word as f64 / 4.0, "the spark reading is the spark word");
    let fired = e.ignition_status().fired_adv.expect("a firing");
    assert!((fired - r.spark_adv).abs() <= 1.0, "the EDIS fires the module's advance: {fired} against {}", r.spark_adv);
    assert!((e.out.inj_pw_ms[0] - r.pw_ms).abs() <= 0.03 * r.pw_ms, "the dashboard's pulse is the injector's: {} against {}", e.out.inj_pw_ms[0], r.pw_ms);
    assert!(!r.synced, "R2E.6 is never set on the EDIS PIP");
    assert_eq!(stored_code_bits(&host), [0; 10], "no stored code");
}

/// The start phase from BABY's own flags after a hot start with the key (88 °C): PowerUp, Prime,
/// KeyOn, Crank, AfterStart, then ClosedLoop once. BABY has an after-start phase (unlike ANY1.bin):
/// row 7 of its startup table 0xC9A2 is all zero, reached at Atmr1 110 s (BABY.md section 2).
#[test]
fn baby_phase_follows_a_hot_start() {
    use StartPhase::*;
    let Some(mut host) = host() else { return };
    let r = run_text(&mut host, "ambient 20\nwarmup 1\nengine-temp 88\nkey off\nwait 2\nkey on\nwait 2\nkey start\nwait 60\n", 90.0);
    assert_eq!((r.status, r.failed), (RunStatus::Finished, 0));
    let phases: Vec<StartPhase> = host.phase_history().into_iter().map(|(_, p)| p).collect();
    eprintln!("{phases:?}");
    let mut it = phases.iter();
    assert!([PowerUp, Prime, KeyOn, Crank, AfterStart, ClosedLoop].iter().all(|w| it.any(|g| g == w)), "{phases:?}");
    assert_eq!(phases.iter().filter(|p| **p == ClosedLoop).count(), 1, "{phases:?}");
}

/// KOER on its own engine passes with the built-in routine (the brake pressed and released, the
/// goose): the engine ID, then 111 (run koer_engine). The EGR test wants the PFE word to fall more
/// than 100 counts as the valve opens ([0xD9AA], 0x4039-0x4046); the plant's PFE input falls with
/// the regulator's duty ([plant.inputs] follows, PLACEHOLDER levels).
#[test]
fn baby_koer_passes_on_its_engine() {
    let Some(mut host) = host() else { return };
    let text = routine::BUILTIN.iter().find(|(f, _)| *f == "koer.routine").unwrap().1;
    let run = host.run(routine::parse(text).unwrap(), 300.0);
    for l in &run.log {
        eprintln!("{:7.2}s  L{:<3} {:?} {}", l.t, l.line, l.kind, l.text);
    }
    assert_eq!((run.status, run.failed), (RunStatus::Finished, 0));
    assert_eq!(stored_code_bits(&host), [0; 10], "no stored code");
}
