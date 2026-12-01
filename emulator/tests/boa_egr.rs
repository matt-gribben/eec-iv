//! The BOA modules (GTAS4 1GAA and 7af4e252 BABY, the 1991-94 Granada Scorpio's 2.9 24V) on the
//! plant's EGR model (plan `docs/plans/bob-plant-models.md` piece 2): the engine file's `[egr]`
//! recirculates exhaust through GTAS4's own orifice and upstream-pressure figures at the duty LSO 2
//! drives, and Ford's PFE puts the tube's gauge pressure on A/D 12 (`[plant.inputs] egr`, which
//! replaced the PLACEHOLDER `follows` row). The trace is
//! `research/05-hardware-io/boa-definition/GTAS4.md` section 7.
//!
//! Nothing here writes the module's RAM, calibration or code: the checks read RAM as a datalogger
//! would, once the state they test has settled.
//!
//! RAM read (the ledgers' entries, the same in both): 0x0229 the desired and 0x0228 the actual EGR
//! (0.25 % a count), 0x00D2 the regulator's duty (0x8000 = 100 %), 0x0114 the PFE A/D word (64 a
//! count), 0x0224 the module's drop across its orifice (1/256 inH2O). The PFE word its tests read is
//! 0x01E2 on GTAS4, 0x01E6 on BABY.

mod common;

use eec_emu::ledger::StrategyLedger;
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

const AUTO: &str = "ford-scorpio-24v-auto-1991";
const ENGINE: &str = "ford-cosworth-boa-2.9-24v";
/// Name, strategy key, the KOER test's PFE word.
const MODULES: [(&str, &str, u16); 2] = [("1GAA", "v3-dc30578a665ed111", 0x01E2), ("BABY", "v3-7af4e252a55a96f0", 0x01E6)];
const DESIRED: u16 = 0x0229;
const ACTUAL: u16 = 0x0228;
const DUTY: u16 = 0x00D2;
const PFE_AD: u16 = 0x0114;
/// The module's pressure drop across its orifice (ram.egr_dp, 1/256 inH2O).
const DROP: u16 = 0x0224;
/// The regulator's cap, scalar.egr_duty_max (0xD462, 90 %).
const DUTY_CAP: u16 = 29491;

fn ledger(key: &str) -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(key.parse().unwrap()).expect("the BOA ledger")
}

/// The module on the engine plant with the BOA engine and the automatic Granada Scorpio; `None`
/// without the research tree.
fn session(key: &str) -> Option<Session> {
    let l = ledger(key);
    let rel = common::member_path(&l.source, &l.reference_member().image);
    let rom = common::required(&rel)?;
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: common::corpus().join(&rel).to_str().unwrap().into(), image: rom, layout: None }).unwrap();
    s.execute(Command::PlantFiles { engine: Some(ENGINE.into()), vehicle: Some(AUTO.into()) }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    Some(s)
}

fn routine(s: &mut Session, text: &str) {
    let r = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(300.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{text}: {r:?}");
}

fn run(s: &mut Session, seconds: f64) {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn word(s: &Session, a: u16) -> u16 {
    let bus = &s.cpu().unwrap().bus;
    u16::from_le_bytes([bus.peek8(a), bus.peek8(a + 1)])
}

/// The PFE sensor's rest (Ford's EEC-IV PFE, 3.25 V at no pressure: the engine file's
/// `[egr.sensor]`, S-TOMCO34), A/D counts.
const PFE_REST_COUNTS: f64 = 3.25 / 5.0 * 1023.0;

/// The PFE with the valve shut and open, as the module reads it. At warm idle (the valve shut,
/// the exhaust at ambient) the line sits at the sensor's rest, inside the KOEO window 590-720, and
/// the module's pressure drop across its orifice (0x0224: its upstream pressure curve less the
/// PFE's reading above its zero) is about nothing. On a dyno hold where it opens the valve, the
/// tube's pressure falls toward the manifold's and the drop the module reads is more than the
/// 100 PFE counts (16.7 inH2O at XFREPT's 0.167 inH2O a count) its KOER step asks the reading to
/// fall when the valve opens (GTAS4 0x3F63-0x3F70, BABY 0x4039-0x4046). The built-in KOER (tests
/// boa_selftest.rs) never drives the EVR on this plant, before or after the EGR model (duty 0
/// throughout), so its EGR step is not exercised there: an open item, the step's duty is not
/// traced (GTAS4.md section 15).
#[test]
fn the_pfe_falls_below_its_shut_valve_level_as_the_valve_opens() {
    for (name, key, pfe_word) in MODULES {
        let Some(mut s) = session(key) else { return };
        routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n");
        let rest = f64::from(word(&s, PFE_AD)) / 64.0;
        assert!((rest - PFE_REST_COUNTS).abs() <= 15.0 && (590.0..=720.0).contains(&rest), "{name}: PFE at warm idle {rest:.0} counts");
        // The drop in PFE counts (XFREPT, 0.167 inH2O a count).
        let drop_counts = |s: &Session| f64::from(word(s, DROP)) / 256.0 / 0.167;
        assert!(drop_counts(&s) < 10.0, "{name}: the drop with the valve shut, {:.1} counts", drop_counts(&s));
        s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(2500.0), throttle: Some(18.0), ..Default::default() })).unwrap();
        run(&mut s, 20.0);
        for _ in 0..2 {
            assert!(word(&s, DUTY) > 0, "{name}: the EVR not driven at the hold");
            assert!(drop_counts(&s) > 100.0, "{name}: the drop with the valve open, {:.1} counts (PFE word {:.0})", drop_counts(&s), f64::from(word(&s, pfe_word)) / 64.0);
            run(&mut s, 1.0);
        }
    }
}

/// On a dyno hold where the BOA asks for EGR (2500 rpm, 18 % throttle, warm), the module's
/// measured share (its flow from the PFE's drop through its own orifice curve, over air plus
/// EGR) settles on the share its table asks for: within 2 counts (0.5 %) on two reads 1 s apart,
/// with the regulator under its cap.
#[test]
fn boa_egr_share_follows_its_table() {
    for (name, key, _) in MODULES {
        let Some(mut s) = session(key) else { return };
        routine(&mut s, "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 30\n");
        s.execute(Command::Engine(EngineSettings { hold: Some(true), rpm: Some(2500.0), throttle: Some(18.0), ..Default::default() })).unwrap();
        run(&mut s, 20.0);
        for _ in 0..2 {
            let (d, a) = (byte(&s, DESIRED), byte(&s, ACTUAL));
            assert!(d >= 8, "{name}: EGR asked for at 2500 rpm 18 %: desired {d}");
            assert!((i16::from(a) - i16::from(d)).abs() <= 2, "{name}: actual {a} against desired {d} (0.25 % a count)");
            assert!(word(&s, DUTY) < DUTY_CAP, "{name}: the duty at its cap: {}", word(&s, DUTY));
            run(&mut s, 1.0);
        }
        // The plant's own share of the manifold's gas agrees with the module's within 1.5 %.
        let share = s.engine().unwrap().state.egr_share() * 100.0;
        let module = f64::from(byte(&s, ACTUAL)) / 4.0;
        assert!((share - module).abs() <= 1.5, "{name}: the plant's share {share:.2} % against the module's {module:.2} %");
    }
}
