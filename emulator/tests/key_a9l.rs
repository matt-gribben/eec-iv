//! The ignition key and the start phase on A9L (ignition-switch build plan S2, S3): the module is
//! driven by `ModulePower` from Off, the phase is read from the strategy's RAM through the GUFB
//! ledger's `[phase]` profile, and the engine starts with the legacy crank (`set_mode(Crank)`)
//! or with the key's START, which the plant obeys. Skips only when the research corpus is absent.
mod common;

use eec_emu::cpu::Cpu;
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::{run_seconds_sampled, InputModel};
use eec_emu::ledger::StrategyLedger;
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::phase::{self, PhaseProfile, PhaseReadout, PhaseSource, PhaseTracker, Region, Sampler, StartPhase};
use eec_emu::phase::TempBand;
use eec_emu::power::{self, apply_key, KeyCommand, KeyPosition, ModulePower, PowerEdge, PowerEvent, Release};

const A9L: &str = "GUFB/roms/A9L.bin";

fn profile() -> PhaseProfile {
    PhaseProfile::from_ledger(common::gufb()).unwrap()
}

fn secs(states: u64) -> f64 {
    states as f64 / DEFAULT_STATES_PER_SECOND as f64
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
        cpu.bus.periph.set_hsi_pins(0xFF);
        let kam = common::gufb().profile.key_cycle.as_ref().unwrap().kam.clone();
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

    /// Turn the key with the engine told, as every host's apply point does.
    fn turn(&mut self, e: &mut EngineSim, position: KeyPosition, release: Release) -> Option<PowerEdge> {
        let a = apply_key(&mut self.power, Some(e), &mut self.cpu, &KeyCommand { position, release }).unwrap();
        if a.edge == Some(PowerEdge::On) {
            e.power_on(&mut self.cpu);
        }
        a.edge
    }

    /// The machine state now, in seconds since `from`.
    fn since(&self, from: u64) -> f64 {
        secs(self.cpu.states - from)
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
    g.run(&mut common::bench(), 1.0);
    assert!(!pump.read(&g.cpu), "no pump while unpowered");
    g.key(KeyPosition::On);
    let on = g.cpu.states;
    let mut was_on = false;
    let mut prev = false;
    let mut off = None;
    while secs(g.cpu.states - on) < 3.0 {
        g.run(&mut common::bench(), 0.001);
        let p = pump.read(&g.cpu);
        // The strategy writes the port a few instructions after the flag, so a run that ends
        // between the two sees them differ, only where the flag has just changed.
        let lso = g.cpu.bus.periph.lso >> 7 & 1 != 0;
        assert!(p == lso || p != prev, "the pump bit is LSO b7 ({:.4} s)", secs(g.cpu.states - on));
        prev = p;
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
    let mut e = common::engine();
    g.key(KeyPosition::Off);
    g.run(&mut e, 0.5);
    g.key(KeyPosition::On);
    g.run(&mut e, 0.1);
    assert!(mil(&g), "bulb check at key-on");
    g.run(&mut e, 1.9);
    assert!(mil(&g), "still lit with the engine stopped");
    e.set_mode(EngineMode::Crank);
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
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.set_temperature(85.0);
    g.run(&mut e, 2.0);
    e.set_mode(EngineMode::Crank);
    e.ctl.rpm = 1500.0;
    g.run(&mut e, 3.0);
    assert_eq!(e.mode(), EngineMode::Run);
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
    g.run(&mut common::bench(), 3.0);
    g.key(KeyPosition::Off);
    common::koeo_inputs(&mut g.cpu);
    g.run(&mut common::bench(), 0.5);
    g.key(KeyPosition::On);
    let on = g.cpu.states;
    g.run(&mut common::bench(), 5.0);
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
    let text = common::gufb_text();
    let from = "\"engine\", \"phase\"]";
    assert_eq!(text.matches(from).count(), 1);
    let l = StrategyLedger::parse(&text.replacen(from, "\"engine\"]", 1), "test", common::gufb_sig()).unwrap_or_else(|r| panic!("{r}"));
    let l: std::sync::Arc<StrategyLedger> = std::sync::Arc::new(l);
    assert!(PhaseProfile::from_ledger(&l).is_err());
    let mut g = Rig::new(&rom, PhaseProfile::from_ledger(&l).ok());
    let mut e = common::engine();
    e.set_temperature(85.0);
    g.run(&mut e, 1.0);
    let r = g.read(Some(&e));
    assert_eq!((r.phase, r.source, r.region), (StartPhase::KeyOn, PhaseSource::Plant, Some(Region::ClosedThrottle)));
    e.set_mode(EngineMode::Crank);
    g.run(&mut e, 0.05);
    assert_eq!(g.read(Some(&e)).phase, StartPhase::Crank);
    g.run(&mut e, 3.0);
    assert_eq!(e.mode(), EngineMode::Run);
    let r = g.read(Some(&e));
    assert_eq!((r.phase, r.source, r.open_reason, r.closed_loop), (StartPhase::Running, PhaseSource::Plant, None, None));
    let phases: Vec<StartPhase> = g.changes(0).iter().map(|c| c.1).collect();
    assert_eq!(phases, [StartPhase::KeyOn, StartPhase::Crank, StartPhase::Running]);
    // With no plant either, only the module's power is known.
    let r = g.read(None);
    assert_eq!((r.phase, r.source), (StartPhase::KeyOn, PhaseSource::PowerOnly));
}

// ------------------------------------------------------------------- the plant obeys the key (S3)

/// `want` appears in `got` in order (other entries may come between).
fn in_order(got: &[StartPhase], want: &[StartPhase]) -> bool {
    let mut it = got.iter();
    want.iter().all(|w| it.any(|g| g == w))
}

/// From Off: key On (the on edge at the returned `.0`), `wait` seconds with the engine stopped,
/// then START until running (given at the returned `.1`).
fn key_on_then_start(g: &mut Rig, e: &mut EngineSim, wait: f64) -> (u64, u64) {
    g.turn(e, KeyPosition::Off, Release::None);
    g.run(e, 0.5);
    assert_eq!(g.turn(e, KeyPosition::On, Release::None), Some(PowerEdge::On));
    let on = g.cpu.states;
    g.run(e, wait);
    g.turn(e, KeyPosition::Start, Release::Running { max_s: 10.0 });
    (on, g.cpu.states)
}

/// T6: START held for 0.15 s, too short to fire (the crank gate is 0.5 s): the starter turns the
/// engine only while START is held, the key springs back to On, the engine never runs and stops
/// within 2 s. The battery sags towards its cranking voltage while START is held (measured:
/// 12.40 V to 11.65 V in 0.15 s, the battery block's 0.3 s lag towards 10.5 V).
#[test]
fn start_cranks_only_while_held() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = common::engine();
    e.set_temperature(20.0);
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.5);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 2.0);
    let rest = e.state.vbat;
    let t0 = g.cpu.states;
    g.turn(&mut e, KeyPosition::Start, Release::For(0.15));
    assert_eq!(e.mode(), EngineMode::Crank, "the Start edge cranks");
    let mut low = f64::MAX;
    while g.power.key() == KeyPosition::Start {
        g.run(&mut e, 0.001);
        low = low.min(e.state.vbat);
        if g.power.key() == KeyPosition::Start {
            assert_eq!(e.mode(), EngineMode::Crank);
            // Named (cold-start plant, changes 3 and 4): the starter is a torque curve from the
            // engine file, so the crank speed rises from rest rather than being pinned at 200.
            assert!(e.state.rpm > 0.0, "the starter turns it at {} RPM", e.state.rpm);
        }
        assert!(g.since(t0) < 0.2, "START springs back");
    }
    let held = g.since(t0);
    assert!((0.15..0.152).contains(&held), "held {held:.4} s");
    assert_eq!(g.power.key(), KeyPosition::On);
    assert_eq!(e.mode(), EngineMode::Off, "released before it fired");
    eprintln!("vbat {rest:.2} V at rest, {low:.2} V lowest while START was held; phases {:?}", g.changes(t0));
    assert!(low < rest - 0.5, "the battery sags while cranking: {low:.2} V from {rest:.2} V");
    let mut stopped = None;
    for i in 1..=200 {
        g.run(&mut e, 0.01);
        assert_ne!(e.mode(), EngineMode::Run, "it never fires");
        if stopped.is_none() && e.state.rpm == 0.0 {
            stopped = Some(i as f64 * 0.01);
        }
    }
    let stopped = stopped.expect("the engine stops within 2 s");
    eprintln!("stopped {stopped:.2} s after the release");
}

/// T7: a hot engine (85 °C), START until running: it starts in under 3 s and the key hands back
/// to On as it runs. The strategy's Cranking flag clears 0.6-1.2 s after the starter engages
/// (probe `restart.txt`, with the crank gate counted from the crank: 0.9 s).
#[test]
fn start_until_running_hands_back_to_on() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let cranking = g.profile.as_ref().unwrap().cranking;
    let mut e = common::engine();
    e.set_temperature(85.0);
    let (_, t0) = key_on_then_start(&mut g, &mut e, 2.0);
    let (mut ran, mut cleared) = (None, None);
    while g.since(t0) < 3.0 && (ran.is_none() || cleared.is_none()) {
        g.run(&mut e, 0.005);
        if ran.is_none() && g.power.key() == KeyPosition::On {
            assert_eq!(e.mode(), EngineMode::Run, "handed back as it runs");
            ran = Some(g.since(t0));
        }
        if cleared.is_none() && !cranking.read(&g.cpu) {
            cleared = Some(g.since(t0));
        }
    }
    eprintln!("Run and key On at {ran:?} s, Cranking clear at {cleared:?} s after START");
    let ran = ran.expect("started in under 3 s");
    assert!(ran >= 0.5, "the crank gate: {ran:.3} s");
    let cleared = cleared.expect("Cranking cleared");
    assert!((0.6..=1.2).contains(&cleared), "Cranking cleared {cleared:.3} s after START");
    assert!(g.power.events().iter().any(|ev| matches!(ev, PowerEvent::Key { from: KeyPosition::Start, to: KeyPosition::On, .. })));
    assert_eq!(e.ctl.supply.key, KeyPosition::On, "the plant was told");
    assert!(!e.state.starter_overrun);
}

/// T9: key Off with the engine running: the plant goes to Off at the edge and coasts to a stop;
/// RAM outside KAM (Clflg 0x0210, the crank flags 0xA1) is 0 straight after the edge; KAM (the
/// GUFB key-cycle range) survives 10 s off; and Putmr restarts at the next key On. The legacy
/// key cycle in the same state still stops the engine at once.
#[test]
fn key_off_stops_the_plant_and_keeps_kam() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let kam = common::gufb().profile.key_cycle.as_ref().unwrap().kam.clone();
    let putmr = g.profile.as_ref().unwrap().putmr;
    let mut e = common::engine();
    e.set_temperature(85.0);
    key_on_then_start(&mut g, &mut e, 2.0);
    g.run(&mut e, 8.0);
    assert_eq!(e.mode(), EngineMode::Run);
    assert!(e.state.rpm > 500.0);
    assert_ne!(g.cpu.bus.mem[0x00A1], 0, "something to lose in RAM");

    // The legacy zero-time key cycle, on a copy: the engine stops at once.
    let (mut cpu2, mut e2, mut p2) = (g.cpu.clone(), e.clone(), g.power.clone());
    e2.key_off(&mut cpu2);
    power::key_cycle(&mut cpu2, &mut p2, &kam).unwrap();
    assert_eq!((e2.mode(), e2.state.rpm), (EngineMode::Off, 0.0));

    let saved: Vec<u8> = kam.addrs().map(|a| g.cpu.bus.mem[a as usize]).collect();
    assert_eq!(g.turn(&mut e, KeyPosition::Off, Release::None), Some(PowerEdge::Off(power::OffCause::Key)));
    let off = g.cpu.states;
    assert_eq!(e.mode(), EngineMode::Off, "the plant follows the key at the edge");
    assert!(e.state.rpm > 500.0, "no instant stop");
    assert_eq!((g.cpu.bus.mem[0x0210], g.cpu.bus.mem[0x00A1]), (0, 0), "RAM outside KAM is lost at the edge");
    g.run(&mut e, 0.1);
    assert!(e.state.rpm > 0.0, "still coasting at +0.1 s");
    g.run(&mut e, 2.9);
    assert_eq!(e.state.rpm, 0.0, "stopped by +3 s");
    g.run(&mut e, 7.0);
    assert!(g.since(off) >= 10.0);
    assert_eq!(g.turn(&mut e, KeyPosition::On, Release::None), Some(PowerEdge::On));
    let back: Vec<u8> = kam.addrs().map(|a| g.cpu.bus.mem[a as usize]).collect();
    assert!(saved == back, "KAM changed across 10 s off");
    g.run(&mut e, 0.05);
    let p = putmr.value(&g.cpu);
    assert!(p < 0.06, "Putmr restarted: {p} s");
    assert_eq!(e.mode(), EngineMode::Off);
}

/// T31: on the dyno (RPM held), key Off still stops the engine: the plant's mode goes to Off, so
/// the dyno's target is 0, and a legacy `set_mode(Run)` set while the ignition is off is put
/// back to Off.
#[test]
fn key_off_on_the_dyno_holds_no_rpm() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = common::engine();
    e.ctl.hold_rpm = true;
    e.ctl.rpm = 1500.0;
    e.set_temperature(85.0);
    key_on_then_start(&mut g, &mut e, 1.0);
    g.run(&mut e, 3.0);
    assert_eq!(e.mode(), EngineMode::Run);
    assert!((e.state.rpm - 1500.0).abs() < 1.0);
    g.turn(&mut e, KeyPosition::Off, Release::None);
    assert_eq!(e.mode(), EngineMode::Off);
    g.run(&mut e, 1.0);
    assert_eq!(e.state.rpm, 0.0, "the dyno holds no RPM with the key off");
    e.set_mode(EngineMode::Run);
    g.run(&mut e, 0.5);
    assert_eq!((e.mode(), e.state.rpm), (EngineMode::Off, 0.0), "no running with the ignition off");
}

/// One start, polled every 0.25 s from key On: (the phase history from the on edge, Atmr1 when
/// after-start first gave way, Atmr1 at closed loop, the closed-loop gate at the first warm-up
/// reading). Stops 2 s after closed loop, or at `limit` seconds after START.
struct Start {
    phases: Vec<(f64, StartPhase)>,
    after_start_end: Option<f64>,
    closed_at: Option<f64>,
    warm_up_gate: Option<eec_emu::phase::ClosedLoopGate>,
}

fn start_and_watch(rom: &[u8], temp: f64, warmup_rate: f64, limit: f64) -> Start {
    let mut g = Rig::new(rom, Some(profile()));
    let mut e = common::engine();
    e.set_temperature(temp);
    e.ctl.ambient_c = temp;
    e.ctl.warmup_rate = warmup_rate;
    let (on, t0) = key_on_then_start(&mut g, &mut e, 2.0);
    let mut out = Start { phases: Vec::new(), after_start_end: None, closed_at: None, warm_up_gate: None };
    let mut was = None;
    let mut closed_state = None;
    while g.since(t0) < limit {
        g.run(&mut e, 0.25);
        let r = g.read(Some(&e));
        if was == Some(StartPhase::AfterStart) && r.phase != StartPhase::AfterStart && out.after_start_end.is_none() {
            out.after_start_end = r.atmr1;
        }
        if r.phase == StartPhase::WarmUp && out.warm_up_gate.is_none() {
            out.warm_up_gate = r.closed_loop.clone();
        }
        if r.phase == StartPhase::ClosedLoop && out.closed_at.is_none() {
            out.closed_at = r.atmr1;
            closed_state = Some(g.cpu.states);
        }
        if closed_state.is_some_and(|s| secs(g.cpu.states - s) >= 2.0) {
            break;
        }
        was = Some(r.phase);
    }
    out.phases = g.changes(on);
    out
}

/// T10: a hot start (85 °C) with the key. The phases come in the strategy's order; power-up lasts
/// TKYON2 (about 0.11 s); the pump primes for 1 s from the on edge, so power-up and Prime together
/// last 1 s (Prime itself about 0.89 s); after-start ends at Atmr1 = 45 (fn018 and the table at
/// 0x9C40) and closed loop comes at Atmr1 60-66 (hot band, 60 s; probe `hot85.txt`).
#[test]
fn phase_follows_a9l_flags_through_a_hot_start() {
    let Some(rom) = common::required(A9L) else { return };
    let s = start_and_watch(&rom, 85.0, 1.0, 80.0);
    eprintln!("{:?}; after-start ended at Atmr1 {:?}, closed loop at Atmr1 {:?}", s.phases, s.after_start_end, s.closed_at);
    use StartPhase::*;
    let phases: Vec<StartPhase> = s.phases.iter().map(|c| c.1).collect();
    assert!(in_order(&phases, &[PowerUp, Prime, KeyOn, Crank, AfterStart, WarmUp, ClosedLoop]), "{:?}", s.phases);
    let at = |p: StartPhase| s.phases.iter().find(|c| c.1 == p).unwrap().0;
    let power_up = at(Prime) - at(PowerUp);
    let pumped = at(KeyOn) - at(PowerUp);
    assert!((0.09..=0.13).contains(&power_up), "power-up {power_up:.3} s");
    assert!((0.99..=1.02).contains(&pumped), "power-up and prime {pumped:.3} s, the 1 s prime");
    assert_eq!(s.after_start_end, Some(45.0));
    let closed = s.closed_at.expect("closed loop");
    assert!((60.0..=66.0).contains(&closed), "closed loop at Atmr1 {closed}");
    assert_eq!(s.warm_up_gate.unwrap().band, TempBand::Hot);
}

/// T11: a cold start (−7 °C, the thermal model at real time): after-start, then warm-up in the
/// cold band (Atmr2 ≥ 3 once ECT passes 136 °F), then closed loop. The crank (about 127 rpm, a
/// cold crank under Ford's warm 140-220 rpm) shows Crank throughout, with no KeyOn between PIPs.
/// Named (phase-no-pip.md §3): at warm-up 10× the plant's ECT passed 136 °F at Atmr1 ≈ 35, inside
/// A9L's 45 s after-start, so the module closed the loop straight from after-start and no warm-up
/// phase showed; the after-start timer is not scaled with the thermal model, so a scaled warm-up
/// cannot show the real order. At 1× ECT passes 136 °F about 470 s after the start.
#[test]
fn phase_follows_a9l_flags_through_a_cold_start() {
    let Some(rom) = common::required(A9L) else { return };
    let s = start_and_watch(&rom, -7.0, 1.0, 900.0);
    eprintln!("{:?}; after-start ended at Atmr1 {:?}, closed loop at Atmr1 {:?}, warm-up gate {:?}", s.phases, s.after_start_end, s.closed_at, s.warm_up_gate);
    use StartPhase::*;
    let phases: Vec<StartPhase> = s.phases.iter().map(|c| c.1).collect();
    assert!(in_order(&phases, &[Crank, AfterStart, WarmUp, ClosedLoop]), "{:?}", s.phases);
    let crank = phases.iter().position(|&p| p == Crank).expect("Crank");
    assert!(!phases[crank..].contains(&KeyOn), "no KeyOn once cranking: {:?}", s.phases);
    let gate = s.warm_up_gate.expect("a warm-up reading");
    assert_eq!((gate.band, gate.atmr2_need), (TempBand::Cold, Some(3.0)));
    assert!(s.closed_at.is_some(), "closed loop");
}

/// T12: a mid-band start (20 °C, warm-up 10× faster): closed loop not before Atmr1 = 100 (probe
/// `cold20w.txt`: exactly 100).
#[test]
fn mid_band_waits_for_atmr1_100() {
    let Some(rom) = common::required(A9L) else { return };
    let s = start_and_watch(&rom, 20.0, 10.0, 130.0);
    eprintln!("{:?}; closed loop at Atmr1 {:?}, warm-up gate {:?}", s.phases, s.closed_at, s.warm_up_gate);
    let gate = s.warm_up_gate.expect("a warm-up reading");
    assert_eq!((gate.band, gate.atmr1_need), (TempBand::Mid, 100.0));
    let closed = s.closed_at.expect("closed loop");
    assert!((100.0..=106.0).contains(&closed), "closed loop at Atmr1 {closed}");
}

/// T13: cranking at wide-open throttle is the strategy's clear-flood mode: START held 1.5 s at
/// 100 % throttle gives ClearFlood, Fuelpw1 0 and no injector pulse; with the throttle closed
/// (START still held) the phase is Crank and Fuelpw1 is non-zero (probe `flood.txt`).
#[test]
fn clear_flood_at_wot_cranking() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let fpw1 = match common::gufb().ram("fuelpw1").unwrap().loc {
        eec_emu::ledger::RamLoc::Value { addr, .. } => addr,
        ref l => panic!("{l:?}"),
    };
    let mut e = common::engine();
    e.set_temperature(20.0);
    e.ctl.ambient_c = 20.0;
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.5);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 1.0);
    e.ctl.throttle = 1.0;
    let t0 = g.cpu.states;
    let pulses = e.out.inj_pulses;
    g.turn(&mut e, KeyPosition::Start, Release::Held);
    g.run(&mut e, 1.5);
    let at_wot = g.changes(t0);
    eprintln!("at WOT: {at_wot:?}");
    assert_eq!(g.read(Some(&e)).phase, StartPhase::ClearFlood);
    // Held through the whole WOT crank: once the module has seen the engine turn (First_pip and
    // a speed), ClearFlood is the last change, with no return to KeyOn between PIPs.
    let entered = at_wot.iter().position(|c| c.1 == StartPhase::ClearFlood).expect("ClearFlood at WOT");
    assert_eq!(entered, at_wot.len() - 1, "ClearFlood held through the crank: {at_wot:?}");
    assert_eq!(g.cpu.bus.peek16(fpw1), 0, "no fuel at WOT while cranking");
    assert_eq!(e.out.inj_pulses, pulses, "no injector pulse");
    assert_eq!(e.mode(), EngineMode::Crank, "cranking, not fired");
    e.ctl.throttle = 0.0;
    let t1 = g.cpu.states;
    g.run(&mut e, 0.1);
    eprintln!("throttle closed: {:?}", g.changes(t1));
    assert_eq!(g.read(Some(&e)).phase, StartPhase::Crank);
    assert!(g.cpu.bus.peek16(fpw1) > 0, "crank fuel once the throttle closes");
    g.turn(&mut e, KeyPosition::On, Release::None);
}

/// T14: a stall with the key On (a warm engine stopped from outside, as routine `stop` does):
/// the phase shows Stalling, then KeyOn once the strategy's stall rule runs (Tslpip 0.8 s); the
/// pump stops 1 s after the last PIP (Tslpip 0x400) and the phase never shows Prime then (Putmr is
/// long past the prime). A restart in the same power cycle shows after-start again with Wrmego still
/// latched and Chkair clear, and after Atmr1 = 45 the reason is Air (OpenLoop) until Chkair
/// comes back, not warm-up and not closed loop.
#[test]
fn stall_with_key_on_returns_to_key_on_and_stops_pump() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let pump = g.profile.as_ref().unwrap().pump;
    let mut e = common::engine();
    e.set_temperature(88.0);
    key_on_then_start(&mut g, &mut e, 1.0);
    // Run until closed loop latches Wrmego.
    let t0 = g.cpu.states;
    while g.read(Some(&e)).phase != StartPhase::ClosedLoop {
        g.run(&mut e, 0.5);
        assert!(g.since(t0) < 80.0, "closed loop");
    }
    g.run(&mut e, 2.0);
    // The stall.
    e.set_mode(EngineMode::Off);
    let stop = g.cpu.states;
    let tslpip = g.profile.as_ref().unwrap().tslpip;
    let (mut pump_off, mut since_pip) = (None, 0.0);
    while g.since(stop) < 3.0 {
        g.run(&mut e, 0.005);
        if pump_off.is_none() && !pump.read(&g.cpu) {
            pump_off = Some(g.since(stop));
            since_pip = tslpip.value(&g.cpu);
        }
    }
    let changes = g.changes(stop);
    eprintln!("stall: {changes:?}, pump off at {pump_off:?} s, {since_pip:.3} s after the last PIP");
    let stalling = changes.iter().find(|c| c.1 == StartPhase::Stalling).unwrap_or_else(|| panic!("{changes:?}")).0;
    assert!((0.1..=0.8).contains(&stalling), "Stalling at {stalling:.3} s: {changes:?}");
    assert_eq!(changes.last().map(|c| c.1), Some(StartPhase::KeyOn), "{changes:?}");
    assert!(!changes.iter().any(|c| c.1 == StartPhase::Prime), "{changes:?}");
    assert!(pump_off.is_some(), "the pump stopped");
    assert!((1.0..=1.1).contains(&since_pip), "pump off {since_pip:.3} s after the last PIP");
    // The restart.
    let t1 = g.cpu.states;
    g.turn(&mut e, KeyPosition::Start, Release::Running { max_s: 10.0 });
    let mut air = None;
    while g.since(t1) < 75.0 {
        g.run(&mut e, 0.5);
        let r = g.read(Some(&e));
        if r.phase == StartPhase::AfterStart {
            assert_eq!((r.wrmego, r.chkair), (Some(true), Some(false)), "{r:?}");
        }
        if r.atmr1.is_some_and(|a| a > 45.0) && r.chkair == Some(false) {
            assert_eq!((r.phase, r.open_reason), (StartPhase::OpenLoop, Some(eec_emu::phase::OpenLoopReason::Air)), "{r:?}");
            air.get_or_insert(r.atmr1.unwrap());
        }
        if r.chkair == Some(true) {
            eprintln!("Chkair back at Atmr1 {:?}", r.atmr1);
            break;
        }
    }
    let phases: Vec<StartPhase> = g.changes(t1).iter().map(|c| c.1).collect();
    eprintln!("restart: {:?}", g.changes(t1));
    assert!(in_order(&phases, &[StartPhase::AfterStart, StartPhase::OpenLoop]), "{phases:?}");
    assert!(!phases.contains(&StartPhase::WarmUp), "Wrmego stays latched: {phases:?}");
    assert!(air.is_some(), "open loop for Air after Atmr1 45");
}

/// T42: the plant obeys the supply it is given: a fresh plant swapped in while the key is Off
/// (every host pushes the current supply into a new plant) cannot be cranked or run from
/// outside, and one swapped in while START is held cranks, starts, and shows the starter overrun
/// once START is held more than 1 s after it runs.
#[test]
fn a_plant_swap_keeps_the_key() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = common::engine();
    e.set_temperature(85.0);
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.2);
    let mut fresh = common::engine();
    fresh.set_supply(g.power.supply());
    assert_eq!(fresh.ctl.supply, g.power.supply());
    fresh.set_mode(EngineMode::Crank);
    g.run(&mut fresh, 0.5);
    assert_eq!((fresh.mode(), fresh.state.rpm), (EngineMode::Off, 0.0), "no crank with the ignition off");
    assert!(fresh.vpwr() == Some(0.0) && !fresh.running());

    g.turn(&mut fresh, KeyPosition::On, Release::None);
    g.run(&mut fresh, 1.0);
    g.turn(&mut fresh, KeyPosition::Start, Release::Held);
    let mut swapped = common::engine();
    swapped.set_temperature(85.0);
    swapped.set_supply(g.power.supply());
    assert_eq!(swapped.mode(), EngineMode::Crank, "START held cranks the new plant");
    g.run(&mut swapped, 0.2);
    // Named (cold-start plant, change 4): the starter's curve, not a pinned 200 RPM; Ford's
    // cranking band is 140-220 RPM.
    assert!(swapped.state.rpm > 140.0, "{} RPM", swapped.state.rpm);
    g.run(&mut swapped, 0.6);
    assert_eq!(swapped.mode(), EngineMode::Run);
    assert!(!swapped.state.starter_overrun, "not yet 1 s after Run");
    g.run(&mut swapped, 1.5);
    assert!(swapped.state.starter_overrun, "START held more than 1 s after Run");
    g.turn(&mut swapped, KeyPosition::On, Release::None);
    g.run(&mut swapped, 0.01);
    assert_eq!(swapped.mode(), EngineMode::Run, "released after it ran: it keeps running");
    assert!(!swapped.state.starter_overrun);
}

/// START held while the engine is stopped from outside (a routine's `stop`): the starter is still
/// turning, so the plant cranks again at once, and an engine still turning above the starter's
/// free speed with fuel in its ports fires and is caught in the same step, with START still held.
/// Named (cold-start plant, change 4): it cranked for the plant's 0.5 s gate before.
#[test]
fn start_held_cranks_an_engine_stopped_from_outside() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = common::engine();
    e.set_temperature(85.0);
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.5);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 2.0);
    g.turn(&mut e, KeyPosition::Start, Release::Held);
    let t0 = g.cpu.states;
    while e.mode() != EngineMode::Run {
        g.run(&mut e, 0.005);
        assert!(g.since(t0) < 3.0, "started with START held");
    }
    g.run(&mut e, 0.2);
    e.set_mode(EngineMode::Off);
    g.run(&mut e, 0.01);
    assert_eq!(g.power.key(), KeyPosition::Start);
    let free = e.cfg.starter.expect("the 5.0 has a starter").free_rpm;
    assert_eq!(e.mode(), EngineMode::Run, "START held: cranked and caught again at {} RPM", e.state.rpm);
    assert!(e.state.rpm > free && e.combustion_nm() > 0.0, "caught on combustion above {free} RPM: {} RPM", e.state.rpm);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 0.5);
    assert_eq!(e.mode(), EngineMode::Run, "released after it ran: it keeps running");
}

/// START held through a natural stall: the engine runs past its first second, its speed falls
/// under the stall speed (only the speed is changed; the plant's own stall rule drops it to Off),
/// and the starter, still turning, cranks it again and it restarts on combustion.
#[test]
fn start_held_cranks_an_engine_that_stalls() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    let mut e = common::engine();
    e.set_temperature(85.0);
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.5);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 2.0);
    g.turn(&mut e, KeyPosition::Start, Release::Held);
    let t0 = g.cpu.states;
    while e.mode() != EngineMode::Run {
        g.run(&mut e, 0.005);
        assert!(g.since(t0) < 3.0, "started with START held");
    }
    g.run(&mut e, 1.2);
    assert_eq!(e.mode(), EngineMode::Run, "running with START held");
    e.state.rpm = 0.0;
    let stall = g.cpu.states;
    let mut stalled = false;
    while e.mode() == EngineMode::Run {
        g.run(&mut e, 0.001);
        stalled |= e.state.stalled;
        assert!(g.since(stall) < 0.05, "the stall rule stops it: {} RPM", e.state.rpm);
    }
    g.run(&mut e, 0.01);
    assert_eq!(g.power.key(), KeyPosition::Start);
    assert_eq!(e.mode(), EngineMode::Crank, "START held cranks the stalled engine (stall flag seen: {stalled})");
    // Named (cold-start plant, change 4): the starter's curve from rest, not a pinned 200 RPM.
    assert!(e.state.rpm > 0.0, "the starter turns it at {} RPM", e.state.rpm);
    while e.mode() != EngineMode::Run {
        g.run(&mut e, 0.005);
        assert_eq!(g.power.key(), KeyPosition::Start);
        assert!(g.since(stall) < 3.0, "restarted with START held: {:?} at {} RPM", e.mode(), e.state.rpm);
    }
    let again = g.since(stall);
    eprintln!("Run again {again:.3} s after the stall");
    // Named (cold-start plant, change 4): caught on combustion above the starter's free speed
    // (0.436 s from rest), not at the plant's fixed 0.5 s crank gate.
    let free = e.cfg.starter.expect("the 5.0 has a starter").free_rpm;
    assert!(e.state.rpm > free && e.combustion_nm() > 0.0, "caught on combustion above {free} RPM: {} RPM", e.state.rpm);
}

/// T19: with a test-only brown-out threshold of 11.0 V, a cold crank pulls VPWR under it 0.4 s
/// in: the module powers off (cause Brownout) with START still held and the starter turning. As
/// run, the plant then reaches Run at its 0.5 s crank gate (fuel and spark came before the
/// brown-out), so the battery leaves its cranking voltage, VPWR recovers, the module powers up
/// again and the phase starts over at PowerUp, all before START springs back at 1 s.
#[test]
fn brownout_resets_the_module() {
    let Some(rom) = common::required(A9L) else { return };
    let mut g = Rig::new(&rom, Some(profile()));
    g.power.set_brownout_v(11.0);
    let mut e = common::engine();
    e.set_temperature(-7.0);
    e.ctl.ambient_c = -7.0;
    g.turn(&mut e, KeyPosition::Off, Release::None);
    g.run(&mut e, 0.5);
    g.turn(&mut e, KeyPosition::On, Release::None);
    g.run(&mut e, 2.0);
    let t0 = g.cpu.states;
    let cycles = g.power.power_cycles();
    g.turn(&mut e, KeyPosition::Start, Release::For(1.0));
    let mut off_at = None;
    while g.since(t0) < 3.0 {
        g.run(&mut e, 0.005);
        if off_at.is_none() && !g.power.module_on() {
            off_at = Some(g.since(t0));
            assert_eq!(g.power.key(), KeyPosition::Start);
            assert_eq!(e.mode(), EngineMode::Crank, "the starter keeps turning");
        }
    }
    let events: Vec<PowerEvent> = g.power.events().iter().copied().filter(|ev| ev_state(ev) >= t0).collect();
    eprintln!("brown-out at {off_at:?} s; {events:?}; phases {:?}", g.changes(t0));
    let off_at = off_at.expect("browned out");
    assert!(off_at < 1.0, "while START was held");
    let i_off = events.iter().position(|ev| matches!(ev, PowerEvent::Off { cause: power::OffCause::Brownout { volts }, .. } if *volts < 11.0)).expect("an Off{Brownout} event");
    let i_on = events.iter().position(|ev| matches!(ev, PowerEvent::On { .. })).expect("powered up again");
    assert!(i_off < i_on, "{events:?}");
    assert!(events.iter().any(|ev| matches!(ev, PowerEvent::Key { from: KeyPosition::Start, to: KeyPosition::On, .. })), "START sprang back");
    assert!(g.power.module_on());
    assert_eq!(g.power.power_cycles(), cycles + 1);
    let phases: Vec<StartPhase> = g.changes(t0).iter().map(|c| c.1).collect();
    assert!(in_order(&phases, &[StartPhase::Unpowered, StartPhase::PowerUp]), "{phases:?}");
}

fn ev_state(ev: &PowerEvent) -> u64 {
    match *ev {
        PowerEvent::Key { state, .. } | PowerEvent::On { state } | PowerEvent::Off { state, .. } => state,
    }
}
