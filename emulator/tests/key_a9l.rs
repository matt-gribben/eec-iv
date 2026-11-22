//! The ignition key and the start phase on A9L (ignition-switch build plan S2): the module is
//! driven by `ModulePower` from Off, the phase is read from the strategy's RAM through the GUFB
//! ledger's `[phase]` profile, and the engine starts with the legacy crank (`ctl.mode = Crank`).
//! Skips only when the research corpus is absent.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::{self, a9l_pins, run_seconds_sampled, A9lBench, InputModel};
use eec_emu::ledger::{builtin_gufb, Registry, StrategyLedger, BUILTIN};
use eec_emu::machine_with_rom;
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::phase::{self, PhaseProfile, PhaseReadout, PhaseSource, PhaseTracker, Region, Sampler, StartPhase};
use eec_emu::power::{apply_key, KeyCommand, KeyPosition, ModulePower, Release};

const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";

fn profile() -> PhaseProfile {
    PhaseProfile::from_ledger(builtin_gufb()).unwrap()
}

fn secs(states: u64) -> f64 {
    states as f64 / STATES_PER_SECOND as f64
}

/// A machine, its power and its phase history, run together.
struct Rig {
    cpu: Cpu,
    power: ModulePower,
    tracker: PhaseTracker,
    profile: Option<PhaseProfile>,
}

impl Rig {
    fn new(rom: &[u8], profile: Option<PhaseProfile>) -> Rig {
        let mut cpu = machine_with_rom(rom).unwrap();
        cpu.bus.periph.set_hsi_pins(a9l_pins::IDLE);
        let kam = builtin_gufb().profile.key_cycle.as_ref().unwrap().kam.clone();
        Rig { cpu, power: ModulePower::new(Some(kam)), tracker: PhaseTracker::default(), profile }
    }

    fn run<M: InputModel + ?Sized>(&mut self, model: &mut M, s: f64) {
        let mut sampler = Sampler { tracker: &mut self.tracker, profile: self.profile.as_ref() };
        let r = run_seconds_sampled(&mut self.cpu, model, &mut self.power, Some(&mut sampler), s);
        assert_eq!(r.watchdog_resets + r.illegal, 0, "no watchdog resets or illegal opcodes");
    }

    fn read(&self, plant: Option<&EngineSim>) -> PhaseReadout {
        phase::read(self.profile.as_ref(), &self.cpu, &self.power, plant)
    }

    fn key(&mut self, position: KeyPosition) {
        apply_key(&mut self.power, None, &mut self.cpu, &KeyCommand { position, release: Release::None }).unwrap();
    }

    /// The phase changes at or after state `from`, in seconds from `from`.
    fn changes(&self, from: u64) -> Vec<(f64, StartPhase)> {
        self.tracker.since_state(from).map(|&(s, p)| (secs(s - from), p)).collect()
    }

    /// The first change to `phase` at or after `from`, in seconds from `from`.
    fn first(&self, from: u64, phase: StartPhase) -> Option<f64> {
        self.changes(from).into_iter().find(|c| c.1 == phase).map(|c| c.0)
    }
}

/// The power-up prime from Off, in 1 ms steps: (seconds from the on edge to the pump going off,
/// the phase changes, the strategy's timeout in seconds).
fn prime(rom: &[u8]) -> (f64, Vec<(f64, StartPhase)>, f64) {
    let mut g = Rig::new(rom, Some(profile()));
    let pump = g.profile.as_ref().unwrap().pump;
    g.key(KeyPosition::Off);
    g.run(&mut A9lBench::new(), 1.0);
    assert!(!pump.read(&g.cpu), "no pump while unpowered");
    g.key(KeyPosition::On);
    let on = g.cpu.states;
    let mut was_on = false;
    let mut off = None;
    while secs(g.cpu.states - on) < 3.0 {
        g.run(&mut A9lBench::new(), 0.001);
        let p = pump.read(&g.cpu);
        assert_eq!(p, g.cpu.bus.periph.lso >> 7 & 1 != 0, "the pump bit is LSO b7");
        if was_on && !p && off.is_none() {
            off = Some(secs(g.cpu.states - on));
        }
        was_on |= p;
    }
    let timeout = g.profile.as_ref().unwrap().pump_timeout.value(&g.cpu);
    (off.expect("the pump ran and stopped"), g.changes(on), timeout)
}

/// T4: from Off, key On primes the pump for the strategy's own time, `pump_timeout` ÷ 1024 s
/// (the code immediate at 0x50F6), and the phase shows it: PowerUp, Prime, then KeyOn. With the
/// image's immediate patched to 0x0800 the prime is 2.0 s.
#[test]
fn key_on_primes_pump_for_the_strategys_time() {
    let Some(rom) = common::required(A9L) else { return };
    let check = |rom: &[u8], want_s: f64| {
        let (off, changes, timeout) = prime(rom);
        assert_eq!(timeout, want_s, "pump_timeout read from the image");
        assert!((off - timeout).abs() <= 0.02, "pump off {off:.3} s after the on edge, timeout {timeout} s");
        let phases: Vec<StartPhase> = changes.iter().map(|c| c.1).collect();
        assert_eq!(phases, [StartPhase::PowerUp, StartPhase::Prime, StartPhase::KeyOn], "{changes:?}");
        let (prime_at, key_on_at) = (changes[1].0, changes[2].0);
        assert!((0.09..=0.13).contains(&prime_at), "power-up lasts TKYON2 (110 ms): {changes:?}");
        assert!((key_on_at - off).abs() <= 0.005, "Prime ends with the pump (off at {off:.4} s): {changes:?}");
    };
    check(&rom, 1.0);
    // The patched immediate: the scalar's address, as a file offset (little-endian word).
    let at = profile().pump_timeout.addr;
    let rom_start = machine_with_rom(&rom).unwrap().bus.rom_start;
    let o = (at - rom_start) as usize;
    assert_eq!(u16::from_le_bytes([rom[o], rom[o + 1]]), 0x0400, "stock immediate at 0x{at:04X}");
    let mut patched = rom.clone();
    patched[o..o + 2].copy_from_slice(&0x0800u16.to_le_bytes());
    check(&patched, 2.0);
}

/// T15: the MIL (LSO b5) lights at key-on as a bulb check and goes out once the first PIPs come
/// (design §1.1, Ford service note). Run on A9L, it agrees: on 20 ms after power-up, out within
/// about 0.16 s of the crank starting, and dark from then on.
#[test]
fn mil_bulb_check_at_key_on() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mil = |g: &Rig| g.cpu.bus.periph.lso >> 5 & 1 != 0;
    let mut e = EngineSim::a9l();
    g.key(KeyPosition::Off);
    g.run(&mut e, 0.5);
    g.key(KeyPosition::On);
    g.run(&mut e, 0.1);
    assert!(mil(&g), "bulb check at key-on");
    g.run(&mut e, 1.9);
    assert!(mil(&g), "still lit with the engine stopped");
    e.ctl.mode = EngineMode::Crank;
    g.run(&mut e, 0.5);
    assert!(!mil(&g), "out once the PIPs come");
    for _ in 0..100 {
        g.run(&mut e, 0.01);
        assert!(!mil(&g), "stays out while the engine runs");
    }
}

/// T16: the region comes from APT. Held at 1500 RPM, throttle 0/5/30/100 % gives
/// ClosedThrottle/Part/Part/Wot (probe `apt.txt`).
#[test]
fn region_from_apt() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = EngineSim::a9l();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    g.run(&mut e, 2.0);
    e.ctl.mode = EngineMode::Crank;
    e.ctl.rpm = 1500.0;
    g.run(&mut e, 3.0);
    assert_eq!(e.ctl.mode, EngineMode::Run);
    for (throttle, region, apt) in [(0.0, Region::ClosedThrottle, -1), (0.05, Region::Part, 0), (0.30, Region::Part, 0), (1.0, Region::Wot, 1)] {
        e.ctl.throttle = throttle;
        g.run(&mut e, 2.0);
        let r = g.read(Some(&e));
        assert_eq!((r.region, r.apt), (Some(region), Some(apt)), "throttle {throttle}: {r:?}");
        assert_eq!(r.source, PhaseSource::Strategy);
    }
    // The after-start enrichment ends at Atmr1 = 45 on this calibration (fn018 + table 0x9C40).
    assert_eq!(g.profile.as_ref().unwrap().after_start_end(&g.cpu), Some(45.0));
    let changes = g.changes(0);
    let phases: Vec<StartPhase> = changes.iter().map(|c| c.1).collect();
    assert!(phases.ends_with(&[StartPhase::Crank, StartPhase::Underspeed, StartPhase::AfterStart]), "{changes:?}");
}

/// T17: with STI grounded at key-on the strategy runs KOEO, and the phase shows SelfTestKoeo
/// (VIP_flags b6) once the self-test starts.
#[test]
fn koeo_at_key_on_shows_self_test() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    // A first power cycle with STI open writes a valid KAM signature (as tests/a9l_koeo.rs).
    g.run(&mut A9lBench::new(), 3.0);
    g.key(KeyPosition::Off);
    harness::a9l_koeo_inputs(&mut g.cpu);
    g.run(&mut A9lBench::new(), 0.5);
    g.key(KeyPosition::On);
    let on = g.cpu.states;
    g.run(&mut A9lBench::new(), 5.0);
    let at = g.first(on, StartPhase::SelfTestKoeo).unwrap_or_else(|| panic!("{:?}", g.changes(on)));
    assert!(at < 0.5, "self-test from key-on: {:?}", g.changes(on));
    let r = g.read(None);
    assert_eq!((r.phase, r.key, r.module_on), (StartPhase::SelfTestKoeo, KeyPosition::On, true));
    assert!(!g.changes(on).iter().any(|c| c.1 == StartPhase::Crank), "{:?}", g.changes(on));
}

/// T18b: GUFB with `phase` taken out of its capabilities (through a test registry) has no phase
/// profile, so the phase comes from the plant: KeyOn, Crank, then Running.
#[test]
fn without_the_phase_capability_the_plant_decides() {
    let Some(rom) = common::required(A9L) else { return };
    let text = BUILTIN[0].text;
    let from = "\"engine\", \"phase\"]";
    assert_eq!(text.matches(from).count(), 1);
    let l = StrategyLedger::parse(&text.replacen(from, "\"engine\"]", 1), "test", BUILTIN[0].signature, false).unwrap_or_else(|r| panic!("{r}"));
    let l: &'static StrategyLedger = &Registry::from_ledgers(vec![l]).ledgers[0];
    assert!(PhaseProfile::from_ledger(l).is_err());
    let mut g = Rig::new(&rom, PhaseProfile::from_ledger(l).ok());
    let mut e = EngineSim::a9l();
    e.set_temperature(85.0);
    g.run(&mut e, 1.0);
    let r = g.read(Some(&e));
    assert_eq!((r.phase, r.source, r.region), (StartPhase::KeyOn, PhaseSource::Plant, Some(Region::ClosedThrottle)));
    e.ctl.mode = EngineMode::Crank;
    g.run(&mut e, 0.05);
    assert_eq!(g.read(Some(&e)).phase, StartPhase::Crank);
    g.run(&mut e, 3.0);
    assert_eq!(e.ctl.mode, EngineMode::Run);
    let r = g.read(Some(&e));
    assert_eq!((r.phase, r.source, r.open_reason, r.closed_loop), (StartPhase::Running, PhaseSource::Plant, None, None));
    let phases: Vec<StartPhase> = g.changes(0).iter().map(|c| c.1).collect();
    assert_eq!(phases, [StartPhase::KeyOn, StartPhase::Crank, StartPhase::Running]);
    // With no plant either, only the module's power is known.
    let r = g.read(None);
    assert_eq!((r.phase, r.source), (StartPhase::KeyOn, PhaseSource::PowerOnly));
}
