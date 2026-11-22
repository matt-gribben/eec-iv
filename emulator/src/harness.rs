//! Test-bench harness: the "vehicle side" of the wiring loom.
//!
//! The 8061 model in `periph`/`bus` only knows its own pins.  A real module also sees sensors
//! that react to its outputs (OCC voltage follows the actuators, the fuel-pump monitor follows
//! the pump relay).  Those reactions are strategy- and vehicle-specific, so they live here.
//!
//! What a strategy's bench needs (which outputs OCC follows, where the fuel-pump monitor is, the
//! BP wave, the KOEO sensor values, the Keep-Alive Memory range) comes from its ledger's bench,
//! self-test and key-cycle profiles (`crate::ledger`). The GUFB (A9L) values are derived in
//! `research/05-hardware-io/hsi-sti-sto.md` §4.5.

use crate::cpu::{Cpu, Event};
use crate::engine::EngineSim;
use crate::ledger::{BenchProfile, LedgerRef, Pin, SelfTestProfile};
use crate::periph::STATES_PER_SECOND;
use crate::phase::Sampler;
use crate::power::{self, ModulePower, PowerEdge, Supply};
use crate::sto::{self, StoBlock};

/// Something that updates module inputs from module outputs.  Called before every instruction.
pub trait InputModel {
    fn update(&mut self, cpu: &mut Cpu);

    /// A/D channels this model writes on every update (bit n = channel n).  A front-end must not
    /// offer manual control of them while the model runs, because the model overwrites it.
    fn owned_ad(&self) -> u16 {
        0
    }

    /// HSI pins this model drives (bit n = HSIn), by scheduled edges or generators.  A
    /// front-end must leave them alone while the model runs.
    fn owned_hsi(&self) -> u8 {
        0
    }

    /// The module's supply changed (key position, or the module powered on or off).
    fn set_supply(&mut self, _supply: Supply) {}

    /// Volts at the module's VPWR pins, when the model has a battery.
    fn vpwr(&self) -> Option<f64> {
        None
    }

    /// The engine runs (a START held until running springs back to On).
    fn running(&self) -> bool {
        false
    }

    /// The model has a starter, so the key may go to START.
    fn can_crank(&self) -> bool {
        false
    }

    /// The module just powered up (its CPU was reset with the plant attached): re-sync whatever
    /// the model tracks of the module's outputs, without stopping the plant.
    fn power_on(&mut self, _cpu: &mut Cpu) {}

    /// The engine plant, when the model is one: the phase reads its mode where the strategy has
    /// no phase profile.
    fn engine(&self) -> Option<&EngineSim> {
        None
    }
}

/// No reactive inputs.
pub struct Static;

impl InputModel for Static {
    fn update(&mut self, _cpu: &mut Cpu) {}
}

/// A strategy's KOEO bench models, from its ledger's bench profile: OCC follows the outputs the
/// output-circuit check toggles, and the fuel-pump monitor follows the pump.
#[derive(Clone, Debug)]
pub struct A9lBench {
    /// OCC follows the tested actuators. Without it A9L's KOEO posts 81/82/84/85/87.
    pub occ: bool,
    /// The fuel-pump monitor follows the pump. Without it A9L's KOEO posts 96 (or 95).
    pub fpm: bool,
    profile: &'static BenchProfile,
    /// The profile's OCC outputs as masks: LSO bits, BIDI bits, and external port bits.
    occ_lso: u8,
    occ_bidi: u8,
    occ_ports: Vec<(u16, u8)>,
}

impl A9lBench {
    /// The built-in GUFB ledger's port addresses under their old paths (generated; tests only).
    pub const PORT_0930: u16 = crate::builtin::gufb::PORT_0930;
    pub const PORT_092F: u16 = crate::builtin::gufb::PORT_092F;

    /// Both models on, as `p` describes them.
    pub fn from_profile(p: &'static BenchProfile) -> A9lBench {
        let (mut occ_lso, mut occ_bidi, mut occ_ports) = (0u8, 0u8, Vec::<(u16, u8)>::new());
        for pin in &p.occ_outputs {
            match *pin {
                Pin::Lso(b) => occ_lso |= 1 << b,
                Pin::Bidi(b) => occ_bidi |= 1 << b,
                Pin::PortOut { addr, bit } | Pin::PortIn { addr, bit } => match occ_ports.iter_mut().find(|(a, _)| *a == addr) {
                    Some((_, m)) => *m |= 1 << bit,
                    None => occ_ports.push((addr, 1 << bit)),
                },
                _ => {}
            }
        }
        A9lBench { occ: true, fpm: true, profile: p, occ_lso, occ_bidi, occ_ports }
    }

    /// The built-in GUFB (A9L) ledger's bench.
    pub fn new() -> A9lBench {
        A9lBench::from_profile(LedgerRef::gufb().bench())
    }

    pub fn profile(&self) -> &'static BenchProfile {
        self.profile
    }
}

impl Default for A9lBench {
    fn default() -> Self {
        A9lBench::new()
    }
}

impl InputModel for A9lBench {
    fn update(&mut self, cpu: &mut Cpu) {
        let p = self.profile;
        let (lso, bidi) = (cpu.bus.periph.lso, cpu.bus.periph.bidir_out);
        if self.occ {
            // INFERENCE (bench model, validated only by emulation): a base plus a step per ON
            // output among the circuits the output-circuit check toggles. A9L posts a code if
            // OCC moves by less than 30 counts (limit @0x8F86+).
            let mut n = (lso & self.occ_lso).count_ones() + (bidi & self.occ_bidi).count_ones();
            for &(addr, mask) in &self.occ_ports {
                n += (cpu.bus.peek8(addr) & mask).count_ones();
            }
            cpu.bus.periph.ad_inputs[p.occ_ad] = p.occ_base_counts + p.occ_step_counts * n as u16;
        }
        if self.fpm {
            // FACT (A9L @26bd): Fpm = [0x0930] bit 2. INFERENCE: it mirrors the pump relay. Other
            // bits are held at 0, which is what the validated runs used; their real idle levels
            // are UNKNOWN.
            let on = p.fpm_follows.output_on(lso, bidi, &cpu.bus);
            cpu.bus.set_input_port(p.fpm_port, (on as u8) << p.fpm_bit);
        }
    }

    fn owned_ad(&self) -> u16 {
        if self.occ { 1 << self.profile.occ_ad } else { 0 }
    }
}

// The built-in GUFB ledger's KAM range, BP wave, KOEO A/D values and HSI levels under their old
// paths, generated from the ledger file by build.rs. Only tests read them.
pub use crate::builtin::gufb::{a9l_pins, A9L_BP_HALF_PERIOD, A9L_KAM, A9L_KOEO_AD};

/// Power the module off and on again: RAM is lost, Keep-Alive Memory survives.
/// `kam` is the KAM address range (the key-cycle profile's).
/// INFERENCE: RAM is modelled as cleared at power-up (really indeterminate).
pub fn key_cycle(cpu: &mut Cpu, kam: std::ops::RangeInclusive<u16>) {
    let rom_start = cpu.bus.rom_start;
    for a in 0x0002..rom_start {
        if !kam.contains(&a) {
            cpu.bus.mem[a as usize] = 0;
        }
    }
    cpu.reset();
}

/// Configure the inputs for a KOEO run with every sensor in range: STI grounded (the self-test
/// profile's pin), the bench profile's BP wave, and its KOEO A/D counts. Every other HSI input is
/// high.
pub fn koeo_inputs(bench: &BenchProfile, self_test: &SelfTestProfile, cpu: &mut Cpu) {
    let p = &mut cpu.bus.periph;
    p.set_hsi_pins(!(1 << self_test.sti_hsi));
    p.set_hsi_square_wave(bench.bp_hsi, bench.bp_half_period_states);
    for &(ch, v) in &bench.koeo_ad {
        p.ad_inputs[ch] = v;
    }
}

/// [`koeo_inputs`] for the built-in GUFB (A9L) ledger.
pub fn a9l_koeo_inputs(cpu: &mut Cpu) {
    let l = crate::ledger::builtin_gufb();
    koeo_inputs(l.profile.bench.as_ref().expect("GUFB declares bench"), l.profile.self_test.as_ref().expect("GUFB declares self_test"), cpu);
}

/// Result of [`run_seconds`].
#[derive(Debug, Default)]
pub struct RunSummary {
    pub instructions: u64,
    pub illegal: u64,
    pub watchdog_resets: u64,
}

/// Run for `seconds` of emulated time, updating inputs through `model` before each instruction.
pub fn run_seconds(cpu: &mut Cpu, model: &mut dyn InputModel, seconds: f64) -> RunSummary {
    let end = cpu.states + (seconds * STATES_PER_SECOND as f64) as u64;
    let mut s = RunSummary::default();
    while cpu.states < end {
        model.update(cpu);
        match cpu.step() {
            Event::Illegal { .. } => s.illegal += 1,
            Event::WatchdogReset => s.watchdog_resets += 1,
            _ => {}
        }
        s.instructions += 1;
    }
    s
}

/// [`run_seconds`] with module power: each slot goes through [`power::slot`], so the key's
/// spring return and unpowered time apply. `instructions` counts only executed slots. On a power-on
/// edge the model is told ([`InputModel::power_on`]).
pub fn run_seconds_powered<M: InputModel + ?Sized>(cpu: &mut Cpu, model: &mut M, power: &mut ModulePower, seconds: f64) -> RunSummary {
    run_seconds_sampled(cpu, model, power, None, seconds)
}

/// [`run_seconds_powered`] that also samples the start phase into `phase` on its grid. The run
/// ends where [`ModulePower::run_end`] says, so back-to-back runs end where one run of their total
/// length would.
pub fn run_seconds_sampled<M: InputModel + ?Sized>(cpu: &mut Cpu, model: &mut M, power: &mut ModulePower, mut phase: Option<&mut Sampler<'_>>, seconds: f64) -> RunSummary {
    let end = power.run_end(cpu.states, seconds);
    let mut s = RunSummary::default();
    while cpu.states < end {
        let slot = power::slot(cpu, model, power, phase.as_deref_mut(), Cpu::step);
        match slot.event {
            Some(Event::Illegal { .. }) => s.illegal += 1,
            Some(Event::WatchdogReset) => s.watchdog_resets += 1,
            _ => {}
        }
        s.instructions += slot.event.is_some() as u64;
        if slot.edge == Some(PowerEdge::On) {
            model.power_on(cpu);
        }
    }
    power.ran(cpu.states, end);
    s
}

/// Decode the STO line (LSO bit `bit`) from everything logged so far.
///
/// The log is assumed to start with the port at 0 (true after reset, or after
/// `Periph::clear_lso_log` straight after a reset).  If the log filled up
/// (`lso_log_truncated_at`), decoding stops there and the block containing that point is
/// dropped, because its last code may be incomplete.
pub fn sto_blocks(cpu: &Cpu, bit: u8) -> Vec<StoBlock> {
    let p = &cpu.bus.periph;
    let end = p.lso_log_truncated_at.unwrap_or(p.states);
    let mut blocks = sto::decode(&sto::pulses(&p.lso_log, bit, 0, end));
    if p.lso_log_truncated_at.is_some() {
        blocks.pop();
    }
    blocks
}
