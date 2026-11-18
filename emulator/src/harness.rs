//! Test-bench harness: the "vehicle side" of the wiring loom.
//!
//! The 8061 model in `periph`/`bus` only knows its own pins.  A real module also sees sensors
//! that react to its outputs (OCC voltage follows the actuators, the fuel-pump monitor follows
//! the pump relay).  Those reactions are strategy- and vehicle-specific, so they live here.
//!
//! Everything A9L-specific is labelled with its source; see
//! `research/05-hardware-io/hsi-sti-sto.md` §4.5 for the derivation.

use crate::cpu::{Cpu, Event};
use crate::periph::STATES_PER_SECOND;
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
}

/// No reactive inputs.
pub struct Static;

impl InputModel for Static {
    fn update(&mut self, _cpu: &mut Cpu) {}
}

/// A9L (1989-93 Mustang 5.0) bench models.
#[derive(Clone, Debug)]
pub struct A9lBench {
    /// OCC (A/D channel 3) follows the tested actuators.  Without it KOEO posts 81/82/84/85/87.
    pub occ: bool,
    /// Fuel-pump monitor on external port 0x0930 bit 2 follows the pump (LSO bit 7).
    /// Without it KOEO posts 96 (or 95).
    pub fpm: bool,
}

impl A9lBench {
    pub const PORT_0930: u16 = 0x0930;
    pub const PORT_092F: u16 = 0x092F;

    pub fn new() -> A9lBench {
        A9lBench { occ: true, fpm: true }
    }
}

impl Default for A9lBench {
    fn default() -> Self {
        A9lBench::new()
    }
}

impl InputModel for A9lBench {
    fn update(&mut self, cpu: &mut Cpu) {
        let lso = cpu.bus.periph.lso;
        if self.occ {
            // INFERENCE (bench model, validated only by emulation): 0x100 + 0x30 per ON output
            // among the circuits A9L's output-circuit check toggles: LSO b7 (FP), LSO b2 (EVR,
            // software PWM), BIDI b1 (CANP, software PWM), off-chip 0x092F b1 (AM1) and b2 (AM2).
            // A9L posts a code if OCC moves by less than 30 counts (limit @0x8F86+).
            let bidi = cpu.bus.periph.bidir_out;
            let ext = cpu.bus.peek8(Self::PORT_092F);
            let n = ((lso >> 7) & 1) + ((lso >> 2) & 1) + ((bidi >> 1) & 1) + ((ext >> 1) & 1) + ((ext >> 2) & 1);
            cpu.bus.periph.ad_inputs[3] = 0x100 + 0x30 * n as u16;
        }
        if self.fpm {
            // FACT (A9L @26bd): Fpm = [0x0930] bit 2.  INFERENCE: it mirrors the pump relay
            // (LSO b7).  Other bits are held at 0, which is what the validated runs used; their
            // real idle levels are UNKNOWN.
            let fp = (lso >> 7) & 1;
            cpu.bus.set_input_port(Self::PORT_0930, fp << 2);
        }
    }

    fn owned_ad(&self) -> u16 {
        if self.occ { 1 << 3 } else { 0 }
    }
}

/// A9L Keep-Alive Memory, from its listing header.
pub const A9L_KAM: std::ops::RangeInclusive<u16> = 0x0700..=0x07FF;

/// BP sensor square wave for A9L, as a half period in machine states.  An edge every
/// 2.88-4.28 ms is in range (A9L checks 1200-1783 timer ticks between edges); 15,700 states is
/// 3.14 ms per edge, i.e. a 159 Hz square wave.
pub const A9L_BP_HALF_PERIOD: u64 = 15_700;

/// In-range A/D values for an A9L KOEO run: (channel, counts).
/// FACT-derived windows from the ROM (research §4.5): TP 100-250, NDS 556-951, EVP 60-138.
pub const A9L_KOEO_AD: [(usize, u16); 3] = [(0x7, 0x0B0), (0xA, 0x2C0), (0xC, 0x060)];

/// Power the module off and on again: RAM is lost, Keep-Alive Memory survives.
/// `kam` is the KAM address range (A9L: 0x0700-0x07FF, from its listing header).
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

/// HSI pin levels for A9L (bit n = HSIn: 0 PIP, 1 KI, 2 BP, 3 STI, 5 CID, 6 VSS, 7 IDM).
pub mod a9l_pins {
    /// All inputs high: key on, STI open.
    pub const IDLE: u8 = 0xFF;
    /// STI grounded (self-test requested).  FACT (@3bf8-3bfe; GUFB STIFLG): Stiflg = NOT HSI3.
    pub const STI_GROUNDED: u8 = 0xF7;
    pub const BP: u8 = 2;
}

/// Configure A9L inputs for a KOEO run with every sensor in range.
/// Values are FACT-derived windows from the ROM (see research §4.5); the chosen points are the
/// ones the emulator runs used.
pub fn a9l_koeo_inputs(cpu: &mut Cpu) {
    let p = &mut cpu.bus.periph;
    p.set_hsi_pins(a9l_pins::STI_GROUNDED);
    p.set_hsi_square_wave(a9l_pins::BP, A9L_BP_HALF_PERIOD);
    for (ch, v) in A9L_KOEO_AD {
        p.ad_inputs[ch] = v;
    }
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
