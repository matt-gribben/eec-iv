//! Module power: the ignition key (Off / Acc / On / Start), the module's supply (VPWR), time
//! that passes while the module is unpowered, and the one run slot every host's run loop shares.
//!
//! The real car (design `docs/plans/ignition-switch.md` §1.1):
//! - KAPWR stays live from the battery in every key position, so Keep-Alive Memory survives
//!   (FACT, `research/06-diagnostics/technical-notes.md:37,138`);
//! - VPWR comes from the EEC power relay, which the key powers in On and Start only
//!   (INFERENCE, usual Ford EEC-IV wiring);
//! - the module has no power-hold output, so VPWR falls as soon as the key leaves On/Start
//!   (INFERENCE from the LSO and BIDI maps, `testdata/A9L_lst.txt:25-26`);
//! - Start springs back to On.
//!
//! What a power cycle does to the chip is INFERENCE (power loss), see [`ModulePower::gate`].
//! Spring return (and every other power decision) depends only on machine states, never on wall
//! time, so runs replay exactly.

use std::collections::VecDeque;
#[cfg(test)]
use std::ops::RangeInclusive;

use crate::cpu::{Cpu, Event};
use crate::engine::EngineMode;
use crate::harness::InputModel;
use crate::ledger::Kam;
use crate::phase::Sampler;

/// Machine states that pass per run slot while the module is unpowered (24 µs, 10 I/O timer
/// ticks). The last slot of a run is not clamped to the run's end, so the slot boundaries form
/// one grid from the off edge however a run is sliced.
pub const UNPOWERED_QUANTUM: u32 = 120;

/// The module resets below this VPWR, volts. INFERENCE: `signal-characteristics.md:50` gives
/// "brownout ~8 V" with no source; whether the 8061 resets cleanly there is a hardware fact
/// (UNKNOWN).
pub const BROWNOUT_V: f64 = 8.0;

/// How many [`PowerEvent`]s [`ModulePower`] keeps; the oldest is dropped first.
pub const EVENT_LIMIT: usize = 256;

/// What [`apply_key`] says when START is given no way back to On.
pub const START_NEEDS_RELEASE: &str = "START springs back; give hold_s, hold:true, release:\"running\" or until:\"running\"";

/// The key's transponder, as the immobiliser would read it (EEC-V V4d). A PATS route stands in for
/// a valid answer, so it is applied only with a valid key; with none or a wrong one the
/// strategy's own logic decides (and immobilises).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Transponder {
    #[default]
    Valid,
    None,
    Wrong,
}

impl Transponder {
    pub const ALL: [Transponder; 3] = [Transponder::Valid, Transponder::None, Transponder::Wrong];

    pub fn name(self) -> &'static str {
        match self {
            Transponder::Valid => "valid",
            Transponder::None => "none",
            Transponder::Wrong => "wrong",
        }
    }

    pub fn parse(s: &str) -> Option<Transponder> {
        Transponder::ALL.into_iter().find(|t| t.name() == s)
    }
}

/// The ignition switch position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyPosition {
    Off,
    Acc,
    #[default]
    On,
    Start,
}

impl KeyPosition {
    pub const ALL: [KeyPosition; 4] = [KeyPosition::Off, KeyPosition::Acc, KeyPosition::On, KeyPosition::Start];

    /// The EEC power relay is energised, so the module has VPWR.
    pub fn vpwr(self) -> bool {
        matches!(self, KeyPosition::On | KeyPosition::Start)
    }

    /// The ignition (TFI/EDIS) and injector supply is live.
    pub fn ignition(self) -> bool {
        self.vpwr()
    }

    /// The starter solenoid is energised.
    pub fn starter(self) -> bool {
        self == KeyPosition::Start
    }

    /// The accessory circuit is live. INFERENCE (usual column switch): it drops in Start.
    pub fn accessory(self) -> bool {
        matches!(self, KeyPosition::Acc | KeyPosition::On)
    }

    pub fn name(self) -> &'static str {
        match self {
            KeyPosition::Off => "off",
            KeyPosition::Acc => "acc",
            KeyPosition::On => "on",
            KeyPosition::Start => "start",
        }
    }

    /// `off`; `acc` or `i`; `on`, `run` or `ii`; `start` or `iii` (any case).
    pub fn parse(s: &str) -> Option<KeyPosition> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Some(KeyPosition::Off),
            "acc" | "i" => Some(KeyPosition::Acc),
            "on" | "run" | "ii" => Some(KeyPosition::On),
            "start" | "iii" => Some(KeyPosition::Start),
            _ => None,
        }
    }
}

/// How START comes back to On, as a front end gives it. Ignored for the other positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// No release given: refused for START.
    None,
    /// Spring back after this many seconds of machine time.
    For(f64),
    /// Held until the next key command.
    Held,
    /// Spring back when the plant runs, or after `max_s` seconds.
    Running { max_s: f64 },
}

/// One key command: the position and, for START, its release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyCommand {
    pub position: KeyPosition,
    pub release: Release,
}

/// A START hold in machine states, as [`ModulePower`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Held,
    Until(u64),
    UntilRunning { deadline: u64 },
}

/// The key as [`ModulePower`] keeps it: START carries its hold, so there is a hold exactly while
/// the key is in START.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Off,
    Acc,
    On,
    Start(Hold),
}

impl Key {
    fn position(self) -> KeyPosition {
        match self {
            Key::Off => KeyPosition::Off,
            Key::Acc => KeyPosition::Acc,
            Key::On => KeyPosition::On,
            Key::Start(_) => KeyPosition::Start,
        }
    }

    fn hold(self) -> Option<Hold> {
        match self {
            Key::Start(h) => Some(h),
            _ => None,
        }
    }
}

/// Why the module lost power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffCause {
    Key,
    Brownout { volts: f64 },
}

/// One entry of the power history (machine state of each).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerEvent {
    Key { state: u64, from: KeyPosition, to: KeyPosition },
    On { state: u64 },
    Off { state: u64, cause: OffCause },
}

/// A power edge a gate produced, for the host's housekeeping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerEdge {
    On,
    Off(OffCause),
}

/// The supply as the plant sees it ([`InputModel::set_supply`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    pub key: KeyPosition,
    pub module_on: bool,
}

impl Default for Supply {
    fn default() -> Self {
        Supply { key: KeyPosition::On, module_on: true }
    }
}

/// What the gate needs from the plant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlantView {
    /// Volts at the module's VPWR pins, when the plant models the battery.
    pub vpwr: Option<f64>,
    /// The engine runs (START held until running springs back).
    pub running: bool,
}

impl PlantView {
    pub fn of<M: InputModel + ?Sized>(model: &M) -> PlantView {
        PlantView { vpwr: model.vpwr(), running: model.running() }
    }
}

/// Whether a run slot executes an instruction or lets unpowered time pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Execute,
    Unpowered,
}

/// The module's power: key position, START hold, and whether VPWR is up. `Clone`, so a machine
/// snapshot carries it.
#[derive(Clone, Debug)]
pub struct ModulePower {
    /// The key position, with START's hold.
    key: Key,
    kam: Option<Kam>,
    brownout_v: f64,
    on: bool,
    edge: Option<PowerEdge>,
    events: VecDeque<PowerEvent>,
    power_cycles: u64,
    /// The machine state at which the module last lost power, until its next power-up.
    off_at: Option<u64>,
    /// Where the last timed run left the machine and where it was asked to end, in machine
    /// states (see [`ModulePower::run_end`]).
    last_run: Option<(u64, u64)>,
}

impl ModulePower {
    /// Powered with the key On, as a freshly loaded machine is. `kam` is the Keep-Alive Memory
    /// range the strategy's key-cycle profile gives. With `None` the module never powers off:
    /// nothing says which RAM would survive, so no path may clear it all.
    pub fn new(kam: Option<Kam>) -> ModulePower {
        ModulePower { key: Key::On, kam, brownout_v: BROWNOUT_V, on: true, edge: None, events: VecDeque::new(), power_cycles: 0, off_at: None, last_run: None }
    }

    /// The VPWR below which the module resets ([`BROWNOUT_V`] unless set).
    pub fn brownout_v(&self) -> f64 {
        self.brownout_v
    }

    pub fn set_brownout_v(&mut self, volts: f64) {
        self.brownout_v = volts;
    }

    pub fn key(&self) -> KeyPosition {
        self.key.position()
    }

    pub fn hold(&self) -> Option<Hold> {
        self.key.hold()
    }

    pub fn kam(&self) -> Option<&Kam> {
        self.kam.as_ref()
    }

    pub fn module_on(&self) -> bool {
        self.on
    }

    pub fn supply(&self) -> Supply {
        Supply { key: self.key(), module_on: self.on }
    }

    /// The latest power history, oldest first, at most [`EVENT_LIMIT`] entries.
    pub fn events(&self) -> &VecDeque<PowerEvent> {
        &self.events
    }

    /// Power-on edges so far, including those of [`key_cycle`].
    pub fn power_cycles(&self) -> u64 {
        self.power_cycles
    }

    /// The machine state a run of `seconds` starting at `now` stops at or after. While the
    /// machine is still where the last timed run left it, the run counts from that run's nominal
    /// end rather than from where it overshot it, so slicing a run cannot change where it ends:
    /// one run and the same time in slices stop on the same first slot boundary at or after the
    /// last nominal end, powered or unpowered (owner's decision, run slicing option B). Each run's
    /// length is `seconds` rounded to the nearest state, so this holds exactly for slices that are
    /// whole numbers of states (any whole number of microseconds, for one), whatever their binary rounding; slices
    /// shorter than a state each add their own rounding. The host records the run with
    /// [`ModulePower::ran`]. `sps` is the machine's states per second.
    pub fn run_end(&self, now: u64, seconds: f64, sps: u64) -> u64 {
        let from = match self.last_run {
            Some((left, nominal)) if left == now => nominal,
            _ => now,
        };
        from + states(seconds, sps)
    }

    /// A timed run asked to end at `nominal` left the machine at `left`.
    pub fn ran(&mut self, left: u64, nominal: u64) {
        self.last_run = Some((left, nominal));
    }

    /// The machine was rebuilt (its states restart): a START hold, whose deadline is a machine
    /// state, is dropped, so the key springs back to On; the run anchor is forgotten; and the
    /// power history goes, because its state stamps belong to the old machine and would read as
    /// the future on the new one. The key position, the module's power and the power-cycle count
    /// stay (build plan D21).
    pub fn rebuilt(&mut self) {
        if let Key::Start(_) = self.key {
            self.key = Key::On;
        }
        self.edge = None;
        self.last_run = None;
        self.events.clear();
    }

    /// Move the key at machine state `now`. START needs a release, which becomes a hold in
    /// machine states (`sps` per second, the machine's rate); leaving START drops the hold. The
    /// supply changes at the next [`ModulePower::gate`].
    pub fn set_key(&mut self, to: KeyPosition, release: Release, now: u64, sps: u64) -> Result<(), String> {
        let key = match to {
            KeyPosition::Off => Key::Off,
            KeyPosition::Acc => Key::Acc,
            KeyPosition::On => Key::On,
            KeyPosition::Start => Key::Start(match release {
                Release::None => return Err(START_NEEDS_RELEASE.into()),
                Release::Held => Hold::Held,
                Release::For(s) if s.is_finite() && s >= 0.0 => Hold::Until(now + states(s, sps)),
                Release::Running { max_s } if max_s.is_finite() && max_s > 0.0 => Hold::UntilRunning { deadline: now + states(max_s, sps) },
                Release::For(s) | Release::Running { max_s: s } => return Err(format!("START hold {s} s is not a time")),
            }),
        };
        let from = self.key();
        if to != from {
            self.push(PowerEvent::Key { state: now, from, to });
        }
        // Also START again: the new release replaces the hold.
        self.key = key;
        Ok(())
    }

    /// Run once per slot, after the plant's update and before the slot executes:
    /// 1. START springs back to On when its hold ends (the deadline passed, or the plant runs).
    /// 2. The module is powered while the key gives VPWR and the plant's VPWR (when it models a
    ///    battery) is at least [`ModulePower::brownout_v`]: below it the module browns out. Without
    ///    a KAM range it is always powered, and brown-out is not evaluated (build plan D9).
    /// 3. **Off edge** (INFERENCE, power loss): RAM 0x0002..ROM outside KAM is lost (cleared,
    ///    really indeterminate), the chip's outputs drop as at RESET (`Periph::reset`: LSO,
    ///    BIDI and HSO pins low, HSI transition mask 0), and the interrupt mask and pending
    ///    registers clear. RESET keeps those two ("Not Cleared", `periph.rs`), but power loss
    ///    does not: `Periph::new` starts both at 0. Readers of RAM then see no stale values while
    ///    unpowered.
    /// 4. **On edge**: a power-up reset (`Cpu::reset`), then the interrupt mask and pending
    ///    registers clear again, which drops the HSI0/HSI1 edges the pins set while off.
    ///
    /// The edge, if any, waits in [`ModulePower::take_edge`] for the host's housekeeping.
    #[inline]
    pub fn gate(&mut self, cpu: &mut Cpu, view: PlantView) -> Gate {
        if let Key::Start(hold) = self.key {
            self.spring_return(hold, cpu.states, view);
        }
        let low = view.vpwr.filter(|&v| v < self.brownout_v);
        let want = self.kam.is_none() || self.key().vpwr() && low.is_none();
        if want != self.on {
            if want {
                self.power_up(cpu);
            } else {
                // The key decides first: with the key off the plant reports 0 V, but the cause is
                // the key.
                let cause = match low {
                    Some(volts) if self.key().vpwr() => OffCause::Brownout { volts },
                    _ => OffCause::Key,
                };
                self.power_down(cpu, cause);
            }
        }
        if self.on {
            Gate::Execute
        } else {
            Gate::Unpowered
        }
    }

    /// The edge the last [`ModulePower::gate`] produced, once.
    pub fn take_edge(&mut self) -> Option<PowerEdge> {
        self.edge.take()
    }

    fn spring_return(&mut self, hold: Hold, now: u64, view: PlantView) {
        let back = match hold {
            Hold::Held => false,
            Hold::Until(t) => now >= t,
            Hold::UntilRunning { deadline } => view.running || now >= deadline,
        };
        if back {
            self.push(PowerEvent::Key { state: now, from: KeyPosition::Start, to: KeyPosition::On });
            self.key = Key::On;
        }
    }

    fn power_down(&mut self, cpu: &mut Cpu, cause: OffCause) {
        self.off_at = Some(cpu.bus.periph.states);
        crate::harness::lose_ram(cpu, self.kam.as_ref());
        cpu.bus.periph.reset();
        clear_interrupts(cpu);
        // Edges the 8065 had queued but not yet taken die with the chip.
        cpu.bus.periph.hsi_capture_queue.clear();
        self.on = false;
        self.push(PowerEvent::Off { state: cpu.states, cause });
        self.edge = Some(PowerEdge::Off(cause));
    }

    fn power_up(&mut self, cpu: &mut Cpu) {
        // The CART did nothing while unpowered: its clock jumps to the on edge, so the reset
        // below starts its first frame now and nothing of the off time is replayed.
        let now = cpu.bus.periph.states;
        if let Some(c) = cpu.bus.cart_mut() {
            c.rebase(now);
        }
        // An engine-off timer behind an 8065's expander counted the unpowered time
        // (`[machine] expander`): it answers with it after this reset.
        let sps = cpu.states_per_second() as f64;
        if let (Some(off), Some(x)) = (self.off_at.take(), cpu.bus.x65.as_deref_mut()) {
            x.expander.off_seconds = Some(now.saturating_sub(off) as f64 / sps);
        }
        cpu.reset();
        clear_interrupts(cpu);
        self.on = true;
        self.power_cycles += 1;
        self.push(PowerEvent::On { state: cpu.states });
        self.edge = Some(PowerEdge::On);
    }

    fn push(&mut self, e: PowerEvent) {
        if self.events.len() >= EVENT_LIMIT {
            self.events.pop_front();
        }
        self.events.push_back(e);
    }
}

/// Interrupt mask and pending bits after a real power loss, on either chip: all clear.
///
/// 8065: INFERENCE. HWREF says the pending and mask registers are "not cleared and are in an
/// indeterminate state" at reset (6-5.15.1, p.6-78, PDF 210; Table 6-23, PDF 220: "Not Cleared
/// ... Must be software cleared"), and it draws no line between a power-on and a warm reset for
/// them (audit-2026-11-30-traces.md §4). A warm reset (watchdog, `Cpu::reset`) keeps them
/// (`periph65.rs`); across a power loss the emulator gives them a fixed value, 0, as it does the
/// 8061's: every image initialises them, and a bit carried through key-off would raise an
/// interrupt no real module could have pending. Would be confirmed by a module's interrupt
/// registers read first thing after power-on.
fn clear_interrupts(cpu: &mut Cpu) {
    cpu.bus.periph.int_mask = 0;
    cpu.bus.periph.int_pending = 0;
    if let Some(x) = cpu.bus.x65.as_deref_mut() {
        x.irq = Default::default();
    }
}

/// What [`apply_key`] did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyApplied {
    pub from: KeyPosition,
    pub to: KeyPosition,
    /// The power edge the key produced at once (the host does its housekeeping for it).
    pub edge: Option<PowerEdge>,
}

/// The one apply point for key commands on every host. It checks the values (START needs a
/// release and a plant that can crank), moves the key, pushes the supply into the plant and runs
/// one gate with no time passing, so a key edge takes effect even while the host is paused. Each
/// host checks the strategy's capability before calling it, with its own refusal text.
pub fn apply_key(power: &mut ModulePower, mut model: Option<&mut dyn InputModel>, cpu: &mut Cpu, cmd: &KeyCommand) -> Result<KeyApplied, String> {
    if cmd.position == KeyPosition::Start {
        if cmd.release == Release::None {
            return Err(START_NEEDS_RELEASE.into());
        }
        if !model.as_deref().is_some_and(|m| m.can_crank()) {
            return Err("START needs an engine to crank".into());
        }
    }
    let from = power.key();
    power.set_key(cmd.position, cmd.release, cpu.states, cpu.states_per_second())?;
    if let Some(m) = model.as_deref_mut() {
        m.set_supply(power.supply());
    }
    let before = power.supply();
    let view = model.as_deref().map_or_else(PlantView::default, PlantView::of);
    power.gate(cpu, view);
    if let Some(m) = model {
        if power.supply() != before {
            m.set_supply(power.supply());
        }
    }
    Ok(KeyApplied { from, to: power.key(), edge: power.take_edge() })
}

/// Engine commands may crank or run the engine only while the key gives ignition.
pub fn engine_mode_allowed(key: KeyPosition, mode: EngineMode) -> Result<(), String> {
    match mode {
        EngineMode::Crank | EngineMode::Run if !key.ignition() => Err("Ignition off".into()),
        _ => Ok(()),
    }
}

/// `seconds` of machine time in states at `sps` states per second, rounded to the nearest state
/// (a decimal such as 0.043 s is 214999.99... states in binary at 5 MHz).
fn states(seconds: f64, sps: u64) -> u64 {
    (seconds * sps as f64).round() as u64
}

/// Why [`key_cycle`] is refused: the key is Off or Acc.
pub const IGNITION_OFF: &str = "Ignition off";

/// The legacy zero-time key cycle: exactly [`crate::harness::key_cycle`], recorded as an Off and
/// an On event with a power cycle. No edge is left for `take_edge`, because the caller does the
/// legacy housekeeping (and calls `EngineSim::key_off` before or after). Refused while the key
/// is Off or Acc: a key cycle from there has no meaning.
pub fn key_cycle(cpu: &mut Cpu, power: &mut ModulePower, kam: &Kam) -> Result<(), String> {
    if !power.key().vpwr() {
        return Err(IGNITION_OFF.into());
    }
    crate::harness::key_cycle(cpu, kam);
    let state = cpu.states;
    power.push(PowerEvent::Off { state, cause: OffCause::Key });
    power.push(PowerEvent::On { state });
    power.power_cycles += 1;
    Ok(())
}

/// What one [`slot`] did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The executed instruction's event, or `None` for an unpowered slot.
    pub event: Option<Event>,
    pub edge: Option<PowerEdge>,
}

/// One run slot, shared by every run loop: update the plant, gate the power (pushing a changed
/// supply into the plant), then either `exec` one instruction (the host's own closure, for its
/// cursor and step) or let [`UNPOWERED_QUANTUM`] states pass, then sample the start phase into
/// `phase` when its grid says so (build plan D26). The host does its housekeeping for the
/// returned edge (on an On edge, [`InputModel::power_on`] among it).
#[inline]
pub fn slot<M: InputModel + ?Sized, X: FnOnce(&mut Cpu) -> Event>(cpu: &mut Cpu, model: &mut M, power: &mut ModulePower, phase: Option<&mut Sampler<'_>>, exec: X) -> Slot {
    model.update(cpu);
    let before = power.supply();
    let gate = power.gate(cpu, PlantView::of(model));
    if power.supply() != before {
        model.set_supply(power.supply());
    }
    let event = match gate {
        Gate::Execute => Some(exec(cpu)),
        Gate::Unpowered => {
            cpu.idle(UNPOWERED_QUANTUM);
            None
        }
    };
    if let Some(s) = phase {
        s.sample(cpu, power, model.engine());
    }
    Slot { event, edge: power.take_edge() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{run_seconds_powered, Static};
    use crate::machine_with_rom;
    use crate::cart::WireEvent;
    use crate::periph::irq;

    const KAM: RangeInclusive<u16> = 0x0700..=0x07FF;

    /// A synthetic 8061 image: `sjmp` to itself at 0x2000, the rest unprogrammed (FF). The
    /// watchdog stays enabled.
    fn machine() -> Cpu {
        let mut image = vec![0xFFu8; 0x8000];
        image[..2].copy_from_slice(&[0x27, 0xFE]);
        machine_with_rom(&image).unwrap()
    }

    /// A model that says it can crank, and records the supplies it was given.
    #[derive(Default)]
    struct Crankable {
        supplies: Vec<Supply>,
        running: bool,
    }

    impl InputModel for Crankable {
        fn update(&mut self, _cpu: &mut Cpu) {}
        fn set_supply(&mut self, s: Supply) {
            self.supplies.push(s);
        }
        fn running(&self) -> bool {
            self.running
        }
        fn can_crank(&self) -> bool {
            true
        }
    }

    fn key(power: &mut ModulePower, model: Option<&mut dyn InputModel>, cpu: &mut Cpu, position: KeyPosition, release: Release) -> Result<KeyApplied, String> {
        apply_key(power, model, cpu, &KeyCommand { position, release })
    }

    #[test]
    fn key_positions() {
        use KeyPosition::*;
        let table = [(Off, false, false, false), (Acc, false, false, true), (On, true, false, true), (Start, true, true, false)];
        for (k, vpwr, starter, acc) in table {
            assert_eq!((k.vpwr(), k.ignition(), k.starter(), k.accessory()), (vpwr, vpwr, starter, acc), "{k:?}");
            assert_eq!(KeyPosition::parse(k.name()), Some(k));
        }
        for (s, k) in [("i", Acc), ("RUN", On), ("ii", On), ("iii", Start), (" Off ", Off)] {
            assert_eq!(KeyPosition::parse(s), Some(k), "{s}");
        }
        assert_eq!(KeyPosition::parse("crank"), None);
        assert_eq!(KeyPosition::default(), On);
        assert_eq!(Supply::default(), Supply { key: On, module_on: true });
    }

    #[test]
    fn unpowered_time_advances_without_executing() {
        let mut cpu = machine();
        let mut power = ModulePower::new(Some(KAM.into()));
        let mut model = Static;
        // The 1 s run below follows this one with nothing run between, so it ends one second
        // after this run's nominal end (ModulePower::run_end), which is where it is measured from.
        let (c0, q0) = (cpu.states, cpu.bus.periph.states);
        run_seconds_powered(&mut cpu, &mut model, &mut power, 0.001);
        let a = key(&mut power, None, &mut cpu, KeyPosition::Off, Release::None).unwrap();
        assert_eq!(a.edge, Some(PowerEdge::Off(OffCause::Key)));
        assert!(!power.module_on());
        let (s0, i0) = (cpu.states, cpu.stats.instructions);
        let (n0, p0) = (c0 + 5_000, q0 + 5_000);
        // An HSI0 edge while off: it moves the pin and sets the HSI0 pending bit.
        cpu.bus.periph.schedule_hsi_edge(s0 + 1_000, 0, false);
        run_seconds_powered(&mut cpu, &mut model, &mut power, 1.0);
        for (what, d) in [("cpu", cpu.states - n0), ("periph", cpu.bus.periph.states - p0)] {
            assert!((5_000_000..5_000_000 + UNPOWERED_QUANTUM as u64).contains(&d), "{what} advanced {d}");
        }
        assert_eq!(cpu.stats.instructions, i0, "nothing executes while unpowered");
        assert_eq!(cpu.bus.periph.hsi_pins() & 1, 0, "the scheduled edge reached the pin");
        assert_ne!(cpu.bus.periph.int_pending & (1 << irq::HSI0), 0, "the edge set HSI0 pending while off");
        assert!(!cpu.bus.periph.watchdog_expired, "the watchdog does not run while unpowered");
        let a = key(&mut power, None, &mut cpu, KeyPosition::On, Release::None).unwrap();
        assert_eq!(a.edge, Some(PowerEdge::On));
        assert_eq!(cpu.bus.periph.hsi_queued(), 0, "the FIFO is empty after the on edge");
        assert_eq!(cpu.bus.periph.int_pending, 0, "pending edges from the off time are dropped");
        assert_eq!(cpu.pc, crate::cpu::RESET_PC);
        assert_eq!(power.power_cycles(), 1);
    }

    #[test]
    fn unpowered_slots_do_not_depend_on_slicing() {
        // One 1 s run and four 0.25 s runs end on the same state: each slice counts from the
        // last one's nominal end (ModulePower::run_end), and the unpowered slots form one grid
        // from the off edge.
        let off = |cpu: &mut Cpu, power: &mut ModulePower| {
            key(power, None, cpu, KeyPosition::Off, Release::None).unwrap();
            cpu.bus.periph.set_hsi_square_wave(2, 3_333);
            cpu.bus.periph.schedule_hsi_edge(cpu.states + 777_777, 0, false);
            cpu.states
        };
        let (mut one, mut sliced) = (machine(), machine());
        let (mut p1, mut p4) = (ModulePower::new(Some(KAM.into())), ModulePower::new(Some(KAM.into())));
        let e1 = off(&mut one, &mut p1);
        let e4 = off(&mut sliced, &mut p4);
        assert_eq!(e1, e4);
        run_seconds_powered(&mut one, &mut Static, &mut p1, 1.0);
        for _ in 0..4 {
            run_seconds_powered(&mut sliced, &mut Static, &mut p4, 0.25);
        }
        let view = |c: &Cpu| (c.states, c.bus.periph.states, c.bus.periph.hsi_pins(), c.bus.periph.hsi_scheduled(), c.bus.periph.int_pending, c.bus.periph.hsi_edges.iter().map(|r| r.iter().collect::<Vec<_>>()).collect::<Vec<_>>());
        assert_eq!(view(&one), view(&sliced));
        assert_eq!((one.states - e1) % UNPOWERED_QUANTUM as u64, 0, "on the grid from the off edge");
        assert!((e1 + 5_000_000..e1 + 5_000_000 + UNPOWERED_QUANTUM as u64).contains(&one.states));

        // Powered too: a run sliced unevenly ends on the instruction one run ends on.
        let (mut a, mut b) = (machine(), machine());
        let (mut pa, mut pb) = (ModulePower::new(Some(KAM.into())), ModulePower::new(Some(KAM.into())));
        run_seconds_powered(&mut a, &mut Static, &mut pa, 0.01);
        for s in [0.0013, 0.0041, 0.0046] {
            run_seconds_powered(&mut b, &mut Static, &mut pb, s);
        }
        assert_eq!((a.states, a.stats.instructions), (b.states, b.stats.instructions));
        // Anything else that moves the machine starts the next run afresh.
        b.step();
        let before = b.states;
        run_seconds_powered(&mut b, &mut Static, &mut pb, 0.001);
        assert!(b.states >= before + 5_000);
    }

    #[test]
    fn decimal_slices_end_where_one_run_ends() {
        // 0.043 s is not a whole number of states in binary (0.043 × 5e6 = 214999.99...), so each
        // slice's length is rounded to the nearest state: 20 slices of 0.043 s and one 0.86 s run
        // have the same nominal end, and so end on the same state.
        let nominal = |slices: &[f64]| {
            let mut p = ModulePower::new(Some(KAM.into()));
            let mut now = 0;
            for &s in slices {
                now = p.run_end(now, s, crate::periph::DEFAULT_STATES_PER_SECOND);
                p.ran(now, now);
            }
            now
        };
        assert_eq!(nominal(&[0.043; 20]), 4_300_000);
        assert_eq!(nominal(&[0.0043; 100]), nominal(&[0.43]));
        assert_eq!(nominal(&[0.86]), 4_300_000);

        // Powered: on the instruction one run ends on.
        let (mut a, mut b) = (machine(), machine());
        let (mut pa, mut pb) = (ModulePower::new(Some(KAM.into())), ModulePower::new(Some(KAM.into())));
        run_seconds_powered(&mut a, &mut Static, &mut pa, 0.86);
        for _ in 0..20 {
            run_seconds_powered(&mut b, &mut Static, &mut pb, 0.043);
        }
        assert_eq!((a.states, a.stats.instructions), (b.states, b.stats.instructions));

        // Unpowered: on the same slot of the grid from the off edge.
        for (c, p) in [(&mut a, &mut pa), (&mut b, &mut pb)] {
            key(p, None, c, KeyPosition::Off, Release::None).unwrap();
        }
        let e = a.states;
        run_seconds_powered(&mut a, &mut Static, &mut pa, 0.86);
        for _ in 0..20 {
            run_seconds_powered(&mut b, &mut Static, &mut pb, 0.043);
        }
        assert_eq!((a.states, a.bus.periph.states), (b.states, b.bus.periph.states));
        assert_eq!((a.states - e) % UNPOWERED_QUANTUM as u64, 0, "on the grid from the off edge");
    }

    #[test]
    fn cart_does_nothing_across_unpowered_time() {
        let mut cpu = machine();
        cpu.bus.attach_cart(0x0900);
        // The synthetic image never clears the watchdog, whose resets would restart the frames.
        cpu.bus.periph.watchdog_enabled = false;
        let mut power = ModulePower::new(Some(KAM.into()));
        run_seconds_powered(&mut cpu, &mut Static, &mut power, 0.4);
        key(&mut power, None, &mut cpu, KeyPosition::Off, Release::None).unwrap();
        let off_state = cpu.states;
        let c = cpu.bus.cart_mut().unwrap();
        c.host_take_events();
        let (frames, dropped) = (c.stats.frames, c.host.dropped_events);
        assert!(frames > 0, "frames ran while powered");
        run_seconds_powered(&mut cpu, &mut Static, &mut power, 1.0);
        // A host byte sent into the gap: the dead port cannot take it before the on edge.
        cpu.bus.cart_mut().unwrap().host_send_uart(&[0x55]);
        key(&mut power, None, &mut cpu, KeyPosition::On, Release::None).unwrap();
        let on_state = cpu.states;
        assert!(on_state >= off_state + 5_000_000);
        run_seconds_powered(&mut cpu, &mut Static, &mut power, 0.01);
        let c = cpu.bus.cart_mut().unwrap();
        assert_eq!(c.host.dropped_events, dropped);
        assert_eq!(c.stats.frames, frames, "the off time was replayed");
        let events = c.host_take_events();
        assert!(events.iter().any(|e| matches!(e, WireEvent::HostByteLost { .. })), "{events:?}");
        for e in &events {
            assert!(e.at() >= on_state, "{e:?} lies in the off time ({off_state}..{on_state})");
        }
    }

    #[test]
    fn power_off_drops_outputs() {
        let mut cpu = machine();
        let mut power = ModulePower::new(Some(KAM.into()));
        let p = &mut cpu.bus.periph;
        p.write_sfr(0x02, 0xA5);
        p.write_sfr(0x03, 0x03);
        p.hso_pins = 0x0155;
        p.int_mask = 0xFF;
        p.int_pending = 0xC4;
        p.hsi_mask = 0xFF;
        cpu.bus.mem[0x0210] = 7;
        cpu.bus.mem[0x0710] = 9;
        key(&mut power, None, &mut cpu, KeyPosition::Acc, Release::None).unwrap();
        let p = &cpu.bus.periph;
        assert_eq!((p.lso, p.bidir_out, p.hso_pins, p.int_pending, p.int_mask, p.hsi_mask), (0, 0, 0, 0, 0, 0));
        assert_eq!((cpu.bus.mem[0x0210], cpu.bus.mem[0x0710]), (0, 9), "RAM is lost, KAM is kept");
        assert!(matches!(power.events().back(), Some(PowerEvent::Off { cause: OffCause::Key, .. })));
    }

    #[test]
    fn apply_key_checks_values() {
        let mut cpu = machine();
        let mut power = ModulePower::new(Some(KAM.into()));
        let mut crank = Crankable::default();
        assert_eq!(key(&mut power, Some(&mut crank), &mut cpu, KeyPosition::Start, Release::None), Err(START_NEEDS_RELEASE.into()));
        assert!(key(&mut power, Some(&mut Static), &mut cpu, KeyPosition::Start, Release::Held).is_err(), "a model that cannot crank");
        assert!(key(&mut power, None, &mut cpu, KeyPosition::Start, Release::Held).is_err(), "no model");
        assert!(key(&mut power, Some(&mut crank), &mut cpu, KeyPosition::Start, Release::For(-1.0)).is_err());
        assert!(key(&mut power, Some(&mut crank), &mut cpu, KeyPosition::Start, Release::Running { max_s: f64::NAN }).is_err());
        assert_eq!(power.key(), KeyPosition::On, "a refused command leaves the key alone");
        assert!(crank.supplies.is_empty());

        // START for 0.1 s springs back at its deadline; the plant sees each supply.
        let a = key(&mut power, Some(&mut crank), &mut cpu, KeyPosition::Start, Release::For(0.1)).unwrap();
        assert_eq!((a.from, a.to, a.edge), (KeyPosition::On, KeyPosition::Start, None));
        run_seconds_powered(&mut cpu, &mut crank, &mut power, 0.099);
        assert_eq!(power.key(), KeyPosition::Start);
        run_seconds_powered(&mut cpu, &mut crank, &mut power, 0.002);
        assert_eq!(power.key(), KeyPosition::On);
        assert_eq!(crank.supplies.iter().map(|s| s.key).collect::<Vec<_>>(), [KeyPosition::Start, KeyPosition::On]);

        // START until running hands back when the plant runs.
        key(&mut power, Some(&mut crank), &mut cpu, KeyPosition::Start, Release::Running { max_s: 10.0 }).unwrap();
        run_seconds_powered(&mut cpu, &mut crank, &mut power, 0.01);
        assert_eq!(power.key(), KeyPosition::Start);
        crank.running = true;
        run_seconds_powered(&mut cpu, &mut crank, &mut power, 0.0001);
        assert_eq!(power.key(), KeyPosition::On);

        // Without a KAM range the module never powers down at the gate.
        let mut power = ModulePower::new(None);
        let a = key(&mut power, None, &mut cpu, KeyPosition::Off, Release::None).unwrap();
        assert_eq!((a.to, a.edge), (KeyPosition::Off, None));
        assert!(power.module_on());
        let i0 = cpu.stats.instructions;
        run_seconds_powered(&mut cpu, &mut Static, &mut power, 0.001);
        assert!(power.module_on() && cpu.stats.instructions > i0);

        assert!(engine_mode_allowed(KeyPosition::Acc, EngineMode::Crank).is_err());
        assert!(engine_mode_allowed(KeyPosition::Off, EngineMode::Run).is_err());
        assert!(engine_mode_allowed(KeyPosition::Off, EngineMode::Off).is_ok());
        assert!(engine_mode_allowed(KeyPosition::On, EngineMode::Crank).is_ok());
    }

    /// A model with a battery at a set voltage.
    struct Battery(Option<f64>);

    impl InputModel for Battery {
        fn update(&mut self, _cpu: &mut Cpu) {}
        fn vpwr(&self) -> Option<f64> {
            self.0
        }
    }

    #[test]
    fn brownout_powers_the_module_down_below_its_threshold() {
        let mut cpu = machine();
        let mut power = ModulePower::new(Some(KAM.into()));
        assert_eq!(power.brownout_v(), BROWNOUT_V);
        run_seconds_powered(&mut cpu, &mut Battery(Some(8.0)), &mut power, 0.001);
        assert!(power.module_on(), "at the threshold it stays up");
        run_seconds_powered(&mut cpu, &mut Battery(Some(7.4)), &mut power, 0.001);
        assert!(!power.module_on());
        assert!(matches!(power.events().back(), Some(PowerEvent::Off { cause: OffCause::Brownout { volts }, .. }) if *volts == 7.4));
        run_seconds_powered(&mut cpu, &mut Battery(Some(12.0)), &mut power, 0.001);
        assert!(power.module_on() && power.power_cycles() == 1, "back up when VPWR returns");
        // The key off with the plant at 0 V is a key-off, not a brown-out.
        key(&mut power, Some(&mut Battery(Some(0.0))), &mut cpu, KeyPosition::Off, Release::None).unwrap();
        assert!(matches!(power.events().back(), Some(PowerEvent::Off { cause: OffCause::Key, .. })));
        // No battery model, or no KAM range: no brown-out.
        let mut power = ModulePower::new(Some(KAM.into()));
        power.set_brownout_v(11.0);
        run_seconds_powered(&mut cpu, &mut Static, &mut power, 0.001);
        assert!(power.module_on());
        let mut power = ModulePower::new(None);
        run_seconds_powered(&mut cpu, &mut Battery(Some(1.0)), &mut power, 0.001);
        assert!(power.module_on());
    }

    #[test]
    fn legacy_key_cycle_matches_harness() {
        let mut a = machine();
        run_seconds_powered(&mut a, &mut Static, &mut ModulePower::new(Some(KAM.into())), 0.001);
        for (i, v) in [(0x0030usize, 0x12u8), (0x0210, 0x34), (0x0710, 0x56)] {
            a.bus.mem[i] = v;
        }
        // RESET keeps the interrupt registers; the legacy cycle must too.
        a.bus.periph.int_mask = 0x5A;
        a.bus.periph.int_pending = 0x81;
        let mut b = a.clone();
        let mut power = ModulePower::new(Some(KAM.into()));
        crate::harness::key_cycle(&mut a, &KAM.into());
        key_cycle(&mut b, &mut power, &KAM.into()).unwrap();
        assert!(a.bus.mem[..] == b.bus.mem[..], "RAM after the two cycles differs");
        let regs = |c: &Cpu| (c.pc, c.psw(), c.states, c.bus.periph.states, c.bus.periph.int_mask, c.bus.periph.int_pending, c.bus.periph.lso);
        assert_eq!(regs(&a), regs(&b));
        assert_eq!((a.bus.periph.int_mask, a.bus.periph.int_pending), (0x5A, 0x81));
        assert_eq!(power.power_cycles(), 1);
        assert_eq!(power.events().len(), 2);
        assert_eq!(power.take_edge(), None);
        assert!(power.module_on());
        // From Off the cycle is refused.
        key(&mut power, None, &mut b, KeyPosition::Off, Release::None).unwrap();
        assert_eq!(key_cycle(&mut b, &mut power, &KAM.into()), Err("Ignition off".into()));
    }
}
