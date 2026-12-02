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
use crate::ledger::{BenchProfile, FpmLine, Pin, SelfTestProfile};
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
/// output-circuit check toggles, the fuel-pump monitor follows the pump, the profile's rest-low
/// HSI lines are held low, and the IDM heartbeat runs on its HSI pin.
#[derive(Clone, Debug)]
pub struct BenchPlant {
    /// OCC follows the tested actuators. Without it A9L's KOEO posts 81/82/84/85/87.
    pub occ: bool,
    /// The fuel-pump monitor follows the pump. Without it A9L's KOEO posts 96 (or 95).
    pub fpm: bool,
    /// The bench drives the profile's IDM heartbeat (`koeo_idm_half_period_states`). Off inside
    /// `EngineSim`, whose ignition model owns IDM. Without it ANY1's KOEO posts 226.
    pub idm: bool,
    /// Its own copy of the strategy's bench profile, shared by its clones.
    profile: std::sync::Arc<BenchProfile>,
    /// The profile's OCC outputs as masks: LSO bits, BIDI bits, and external port bits.
    occ_lso: u8,
    occ_bidi: u8,
    /// DUCE channels (bit n = channel n), on with a non-zero high time.
    occ_dco: u8,
    /// HSO output pins (bit n = HSO n), on while the pin is high.
    occ_hso: u16,
    occ_ports: Vec<(u16, u8)>,
    /// The profile's `koeo_hsi_low` lines as a mask (bit n = HSIn).
    rest_low: u8,
    /// Lines an operator has closed a switch on (bit n = HSIn): held high ([`BenchPlant::work_line`]).
    held_high: u8,
    /// Outputs whose load is not there (a gearbox's connector unplugged): left out of OCC.
    disconnected: Vec<Pin>,
}

impl BenchPlant {
    /// Both models on, as `p` describes them.
    pub fn from_profile(p: &BenchProfile) -> BenchPlant {
        let rest_low = p.koeo_hsi_low.iter().fold(0u8, |m, &pin| m | 1 << pin);
        let mut b = BenchPlant { occ: true, fpm: true, idm: true, profile: std::sync::Arc::new(p.clone()), occ_lso: 0, occ_bidi: 0, occ_dco: 0, occ_hso: 0, occ_ports: Vec::new(), rest_low, held_high: 0, disconnected: Vec::new() };
        b.occ_masks();
        b
    }

    /// The OCC outputs whose loads are not there (`pins`, a gearbox's solenoids while its
    /// connector is unplugged): OCC no longer moves with them. An empty list puts them back.
    pub fn disconnect(&mut self, pins: impl Iterator<Item = Pin> + Clone) {
        // Called every update: compared before anything is collected.
        if !pins.clone().eq(self.disconnected.iter().copied()) {
            self.disconnected = pins.collect();
            self.occ_masks();
        }
    }

    /// The profile's OCC outputs, less the disconnected ones, as masks.
    fn occ_masks(&mut self) {
        let p = self.profile.clone();
        let (mut occ_lso, mut occ_bidi, mut occ_dco, mut occ_hso, mut occ_ports) = (0u8, 0u8, 0u8, 0u16, Vec::<(u16, u8)>::new());
        for pin in p.occ.iter().flat_map(|o| &o.outputs).filter(|pin| !self.disconnected.contains(pin)) {
            match *pin {
                Pin::Lso(b) => occ_lso |= 1 << b,
                Pin::Bidi(b) => occ_bidi |= 1 << b,
                Pin::Dco(n) => occ_dco |= 1 << n,
                Pin::Hso(n) if n <= 9 => occ_hso |= 1 << n,
                Pin::PortOut { addr, bit } | Pin::PortIn { addr, bit } => match occ_ports.iter_mut().find(|(a, _)| *a == addr) {
                    Some((_, m)) => *m |= 1 << bit,
                    None => occ_ports.push((addr, 1 << bit)),
                },
                _ => {}
            }
        }
        (self.occ_lso, self.occ_bidi, self.occ_dco, self.occ_hso, self.occ_ports) = (occ_lso, occ_bidi, occ_dco, occ_hso, occ_ports);
    }

    pub fn profile(&self) -> &BenchProfile {
        &self.profile
    }

    /// HSI lines the bench holds low (bit n = HSIn): 0 for GUFB.
    pub fn rest_low_hsi(&self) -> u8 {
        self.rest_low
    }

    /// Stops holding the HSI lines in `mask` low: a plant that drives them itself (the engine's
    /// road and gearbox speed sensors) takes them over.
    pub fn release_hsi(&mut self, mask: u8) {
        self.rest_low &= !mask;
    }

    /// An operator works a switch on the HSI lines in `mask` (a driver's switch the profile maps,
    /// `[plant.inputs] switches`): closed, the bench holds them high; open, they go back to the
    /// rest the profile gives them (low for a `koeo_hsi_low` line).
    pub fn work_line(&mut self, mask: u8, on: bool) {
        let profile_low = self.profile.koeo_hsi_low.iter().fold(0u8, |m, &pin| m | 1 << pin);
        if on {
            self.rest_low &= !mask;
            self.held_high |= mask;
        } else {
            self.held_high &= !mask;
            self.rest_low |= mask & profile_low;
        }
    }

    /// The IDM heartbeat as the bench drives it: (HSI pin, half period in states, low time in
    /// states or 0 for a square wave), while `idm`.
    pub fn idm_wave(&self) -> Option<(u8, u64, u64)> {
        let p = &self.profile;
        if self.idm { Some((p.idm_hsi?, p.koeo_idm_half_period_states?, p.koeo_idm_low_states.unwrap_or(0))) } else { None }
    }

    /// The bench leaves the module (another plant, or none): its IDM generator stops, since the
    /// pin's next owner may never retune it (an engine drives IDM by scheduled edges).
    pub fn leave(&self, cpu: &mut Cpu) {
        if let Some((pin, _, _)) = self.idm_wave() {
            cpu.bus.periph.set_hsi_square_wave(pin, 0);
        }
    }
}

impl InputModel for BenchPlant {
    #[inline]
    fn update(&mut self, cpu: &mut Cpu) {
        let p = &*self.profile;
        let (lso, bidi) = (cpu.bus.periph.lso, cpu.bus.periph.bidir_out);
        if let (true, Some(o)) = (self.occ, p.occ.as_ref()) {
            // INFERENCE (bench model, validated only by emulation): a base plus a step per ON
            // output among the circuits the output-circuit check toggles. A9L posts a code if
            // OCC moves by less than 30 counts (limit @0x8F86+).
            let mut n = (lso & self.occ_lso).count_ones() + (bidi & self.occ_bidi).count_ones();
            for &(addr, mask) in &self.occ_ports {
                n += (cpu.bus.peek8(addr) & mask).count_ones();
            }
            let mut dco = self.occ_dco;
            while dco != 0 {
                let ch = dco.trailing_zeros() as u8;
                dco &= dco - 1;
                if Pin::duce_duty(&cpu.bus, ch) > 0.0 {
                    n += 1;
                }
            }
            n += (cpu.bus.periph.hso_pins & self.occ_hso).count_ones();
            cpu.bus.periph.ad_inputs[o.ad] = o.base_counts.saturating_add(o.step_counts.saturating_mul(n as u16));
        }
        if let (true, Some(f)) = (self.fpm, &p.fpm) {
            // FACT (A9L @26bd): Fpm = [0x0930] bit 2. INFERENCE: it mirrors the pump relay. The
            // monitor drives its own bit only: the port's other bits keep what set them (0 unless
            // another input does). On an A/D channel (VET1's ad4): one level with the pump on,
            // another off.
            let on = f.follows.output_on(lso, bidi, &cpu.bus);
            match f.line {
                FpmLine::Port { addr, bit } => cpu.bus.set_input_bit(addr, bit, on),
                FpmLine::Ad { channel, off, on: high } => cpu.bus.periph.ad_inputs[channel as usize] = if on { high } else { off },
            }
        }
        let periph = &mut cpu.bus.periph;
        if periph.hsi_pins() & self.rest_low != 0 {
            // FACT (ANY1 run koeo_ac_on): 539 with HSI 4 high; INFERENCE: the bench's A/C is off.
            periph.set_hsi_pins(periph.hsi_pins() & !self.rest_low);
        }
        if !periph.hsi_pins() & self.held_high != 0 {
            periph.set_hsi_pins(periph.hsi_pins() | self.held_high);
        }
        if let Some((pin, half, low)) = self.idm_wave() {
            // FACT (ANY1 runs koeo_pass, koeo_idm_1k): a 2 kHz square wave is inside the
            // heartbeat window 130 ± 127 µs; the module's real heartbeat is UNKNOWN (hardware).
            // A profile with a low time drives a pulse train instead (T4J1 reads the low time).
            if periph.hsi_square_wave(pin) != half || periph.hsi_pulse_low(pin) != low {
                periph.set_hsi_pulse_wave(pin, half, low);
            }
        }
    }

    fn owned_ad(&self) -> u16 {
        let fpm = match self.profile.fpm.as_ref().map(|f| f.line) {
            Some(FpmLine::Ad { channel, .. }) if self.fpm => 1 << channel,
            _ => 0,
        };
        fpm | match self.profile.occ.as_ref() {
            Some(o) if self.occ => 1 << o.ad,
            _ => 0,
        }
    }

    fn owned_hsi(&self) -> u8 {
        self.rest_low | self.held_high | self.idm_wave().map_or(0, |(pin, _, _)| 1 << pin)
    }
}

/// Power the module off and on again: RAM is lost, Keep-Alive Memory survives.
/// `kam` is the KAM the key-cycle profile gives.
/// INFERENCE: RAM is modelled as cleared at power-up (really indeterminate).
pub fn key_cycle(cpu: &mut Cpu, kam: &crate::ledger::Kam) {
    lose_ram(cpu, Some(kam));
    cpu.reset();
}

/// The RAM addresses a power loss keeps, ascending: what [`lose_ram`] leaves alone with `kam`
/// kept. On an 8065 the on-chip register file 0x0024-0x03FF (KAVDD) and `kam`; on an 8061 `kam`
/// only. These are what the module finds again at its next power-up while the battery stays
/// connected (the session's `kam_read` / `kam_restore`).
pub fn kept_addrs(cpu: &Cpu, kam: &crate::ledger::Kam) -> Vec<u16> {
    let end = if cpu.bus.x65.is_some() { 0x2000 } else { cpu.bus.rom_start };
    let file = |a: u16| cpu.bus.x65.is_some() && (0x0024..0x0400).contains(&a);
    (0x0002..end).filter(|&a| file(a) || kam.contains(a)).collect()
}

/// What a power loss leaves of RAM, `kam` kept (D14, X6). An 8061 loses everything from 0x0002
/// to the ROM. An 8065 keeps its on-chip register file 0x0024-0x03FF (the four register banks,
/// held by KAVDD) and `kam`, and loses the rest of the external RAM and the data-bank-1 RAM
/// (back to the file's 0xFF).
pub fn lose_ram(cpu: &mut Cpu, kam: Option<&crate::ledger::Kam>) {
    let kept = |a: u16| kam.is_some_and(|k| k.contains(a));
    if let Some(x) = cpu.bus.x65.as_deref_mut() {
        if let Some(r) = x.bank1_ram.as_mut() {
            r.fill(0xFF);
        }
        for a in (0x0002..0x0024).chain(0x0400..0x2000) {
            if !kept(a) {
                cpu.bus.mem[a as usize] = 0;
            }
        }
        return;
    }
    let rom_start = cpu.bus.rom_start;
    for a in 0x0002..rom_start {
        if !kept(a) {
            cpu.bus.mem[a as usize] = 0;
        }
    }
}

/// Configure the inputs for a KOEO run with every sensor in range: STI grounded (the self-test
/// profile's pin), the bench profile's rest-low lines low, its BP wave and IDM heartbeat, and its
/// KOEO A/D counts. Every other HSI input is high.
pub fn koeo_inputs(bench: &BenchProfile, self_test: &SelfTestProfile, cpu: &mut Cpu) {
    let p = &mut cpu.bus.periph;
    let low = bench.koeo_hsi_low.iter().fold(0u8, |m, &pin| m | 1 << pin);
    let pins = self_test.apply_sti(p, !low, true);
    p.set_hsi_pins(pins);
    if let Some(bp) = bench.bp {
        p.set_hsi_square_wave(bp.hsi, bp.half_period_states);
    }
    if let (Some(pin), Some(half)) = (bench.idm_hsi, bench.koeo_idm_half_period_states) {
        p.set_hsi_pulse_wave(pin, half, bench.koeo_idm_low_states.unwrap_or(0));
    }
    for &(input, v) in &bench.koeo_ad {
        input.put(cpu, v);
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
    let end = cpu.states + (seconds * cpu.states_per_second() as f64) as u64;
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
    let end = power.run_end(cpu.states, seconds, cpu.states_per_second());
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
    sto_blocks_ordered(cpu, bit, [1, 2, 3])
}

fn sto_blocks_ordered(cpu: &Cpu, bit: u8, order: [u8; 3]) -> Vec<StoBlock> {
    let p = &cpu.bus.periph;
    let end = p.lso_log_truncated_at.unwrap_or(p.states);
    // A line still being sent decodes as it stands now (`sto::decode_at`).
    let live = p.lso_log_truncated_at.is_none().then(|| p.states as f64 / p.states_per_second as f64);
    let mut blocks = sto::decode_at(&sto::pulses(&p.lso_log, bit, 0, end, p.states_per_second), order, live);
    if p.lso_log_truncated_at.is_some() {
        blocks.pop();
    }
    blocks
}

/// The HSO log's limit on a host whose STO line is an HSO channel, where the log is decoded
/// rather than drained: about 325,000 commands in a 130 s KOER at about 2,500 a second fit.
pub const HSO_STO_LOG_LIMIT: usize = 1_000_000;

/// Decode the self-test profile's STO line, with its fast-block digit order. An LSO line
/// decodes as [`sto_blocks`] does. An HSO line decodes from its channel's commands in the core's
/// HSO log at machine states from `from` (the last key-on: the log is not emptied by a reset,
/// and the pin is low after one). A full HSO log (`hso_log_limit` entries) has dropped the
/// commands after its last one, so decoding stops there and the block it cut short is dropped,
/// as for the LSO log.
pub fn sto_blocks_on(cpu: &Cpu, t: &SelfTestProfile, from: u64) -> Vec<StoBlock> {
    let p = &cpu.bus.periph;
    match t.sto_line {
        Pin::Hso(ch) => {
            let full = p.hso_log.len() >= p.hso_log_limit;
            let end = if full { p.hso_log.last().map_or(p.states, |e| e.state) } else { p.states };
            let live = (!full).then(|| p.states as f64 / p.states_per_second as f64);
            let mut blocks = sto::decode_at(&sto::pulses_from_hso(&p.hso_log, ch, from, end, p.states_per_second), t.fast_digit_order, live);
            if full {
                blocks.pop();
            }
            blocks
        }
        line => sto_blocks_ordered(cpu, line.number(), t.fast_digit_order),
    }
}

/// Whether the core's log of the STO line filled: the LSO change log, or for an HSO line the
/// HSO command log. The machine state where it did, for the LSO log; the last logged command's,
/// for the HSO log.
pub fn sto_log_full_at(cpu: &Cpu, t: &SelfTestProfile) -> Option<u64> {
    let p = &cpu.bus.periph;
    match t.sto_line {
        Pin::Hso(_) => (p.hso_log.len() >= p.hso_log_limit).then(|| p.hso_log.last().map_or(p.states, |e| e.state)),
        _ => p.lso_log_truncated_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::Bus;
    use crate::periph::HsoEvent;

    /// A slow code train on HSO channel 9, written straight into the core's HSO log: the
    /// commands every 1 ms that a strategy like ANY1 sends (0x19 on, 0x09 off).
    fn hso_train(cpu: &mut Cpu, codes: &[(u32, u32)]) {
        let ms = cpu.states_per_second() / 1000;
        let mut t = 0u64;
        for &(on_ms, off_ms) in codes {
            for _ in 0..on_ms {
                cpu.bus.periph.hso_log.push(HsoEvent { time: 0, cmd: 0x19, state: t });
                t += ms;
            }
            for _ in 0..off_ms {
                cpu.bus.periph.hso_log.push(HsoEvent { time: 0, cmd: 0x09, state: t });
                t += ms;
            }
        }
        cpu.bus.periph.states = t;
    }

    fn profile(line: Pin) -> SelfTestProfile {
        SelfTestProfile {
            sto: "sto".into(),
            sto_line: line,
            sti: "sti".into(),
            sti_line: Pin::Hsi(3),
            sti_counts: None,
            mil_bit: None,
            code_table: None,
            stored_codes: None,
            vip: None,
            fast_digit_order: [1, 2, 3],
            prompt: None,
        }
    }

    /// Slow code 12 (one pulse, a digit gap, two pulses), then code 23 twice; 0.5 s cells.
    fn slow_cells() -> Vec<(u32, u32)> {
        let code = |a: u32, b: u32, last_gap: u32| {
            let mut v: Vec<(u32, u32)> = (0..a).map(|i| (500, if i + 1 == a { 2000 } else { 500 })).collect();
            v.extend((0..b).map(|i| (500, if i + 1 == b { last_gap } else { 500 })));
            v
        };
        let mut v = code(1, 2, 4000);
        v.extend(code(2, 3, 4000));
        v.extend(code(2, 3, 4000));
        v
    }

    /// A bench profile with ANY1's rest-low line (A/C on HSI 4) and IDM heartbeat (HSI 7, 2 kHz),
    /// or with neither, as GUFB's.
    fn bench(any1: bool) -> &'static BenchProfile {
        Box::leak(Box::new(BenchProfile {
            bp: Some(crate::ledger::BenchBp { hsi: 2, half_period_states: 15_700 }),
            koeo_ad: vec![(crate::ledger::AnalogIn::Ad(6), 16), (crate::ledger::AnalogIn::Ad(10), 256)],
            occ: Some(crate::ledger::BenchOcc { ad: 3, outputs: vec![Pin::Lso(7)], base_counts: 256, step_counts: 48 }),
            fpm: Some(crate::ledger::FpmMirror { line: FpmLine::Port { addr: 0x0930, bit: 3 }, follows: Pin::Lso(7) }),
            koeo_hsi_low: if any1 { vec![4] } else { Vec::new() },
            koeo_idm_half_period_states: any1.then_some(1250),
            koeo_idm_low_states: None,
            idm_hsi: any1.then_some(7),
        }))
    }

    /// The fuel-pump monitor drives its own bit of its input port and leaves the others as
    /// another input set them (it once wrote the whole port).
    #[test]
    fn fpm_drives_its_own_bit_only() {
        let mut cpu = Cpu::new(Bus::new());
        cpu.bus.set_input_port(0x0930, 0b0000_0101);
        let mut b = BenchPlant::from_profile(bench(false));
        cpu.bus.periph.lso = 1 << 7;
        b.update(&mut cpu);
        assert_eq!(cpu.bus.input_port(0x0930), 0b0000_1101, "pump on: bit 3 set, bits 0 and 2 kept");
        cpu.bus.periph.lso = 0;
        b.update(&mut cpu);
        assert_eq!(cpu.bus.input_port(0x0930), 0b0000_0101, "pump off: bit 3 clear, the rest kept");
    }

    /// F12 and the IDM heartbeat: the bench holds its rest-low lines low whatever drives them
    /// high, runs the IDM square wave on its pin (owning both), stops it when it leaves, and
    /// leaves the IDM pin alone with `idm` off (inside `EngineSim`). `koeo_inputs` sets the same
    /// lines. A profile with neither key (GUFB) owns no HSI line.
    #[test]
    fn bench_holds_its_rest_lines_low_and_drives_idm() {
        let p = bench(true);
        let mut cpu = Cpu::new(Bus::new());
        cpu.bus.periph.set_hsi_pins(0xFF);
        let mut b = BenchPlant::from_profile(p);
        assert_eq!((b.rest_low_hsi(), b.owned_hsi(), b.idm_wave()), (1 << 4, 1 << 4 | 1 << 7, Some((7, 1250, 0))));
        let edges = cpu.bus.periph.hsi_edges[7].total();
        for _ in 0..100 {
            b.update(&mut cpu);
            assert_eq!(cpu.bus.periph.hsi_pins() >> 4 & 1, 0, "HSI 4 held low");
            cpu.bus.periph.tick(125);
            // Something drives the line high again: the next update pulls it down.
            cpu.bus.periph.set_hsi_pins(cpu.bus.periph.hsi_pins() | 1 << 4);
        }
        assert_eq!(cpu.bus.periph.hsi_square_wave(7), 1250);
        // 12,500 states at a 1250-state half period: about ten edges.
        let n = cpu.bus.periph.hsi_edges[7].total() - edges;
        assert!((9..=10).contains(&n), "{n} IDM edges");
        b.leave(&mut cpu);
        assert_eq!(cpu.bus.periph.hsi_square_wave(7), 0, "the heartbeat stops with the bench");
        // Inside the engine: the rest-low line still, but not IDM.
        b.idm = false;
        b.update(&mut cpu);
        assert_eq!((b.owned_hsi(), b.idm_wave(), cpu.bus.periph.hsi_square_wave(7)), (1 << 4, None, 0));
        // koeo_inputs: STI and the rest-low line low, the BP wave and the heartbeat on.
        let mut cpu = Cpu::new(Bus::new());
        koeo_inputs(p, &profile(Pin::Hso(9)), &mut cpu);
        let q = &cpu.bus.periph;
        assert_eq!((q.hsi_pins(), q.hsi_square_wave(2), q.hsi_square_wave(7)), (!(1 << 3 | 1 << 4), 15_700, 1250));
        // GUFB's: nothing owned, nothing held, no heartbeat.
        let g = BenchPlant::from_profile(bench(false));
        assert_eq!((g.rest_low_hsi(), g.owned_hsi(), g.idm_wave()), (0, 0, None));
        let mut cpu = Cpu::new(Bus::new());
        koeo_inputs(bench(false), &profile(Pin::Lso(5)), &mut cpu);
        assert_eq!((cpu.bus.periph.hsi_pins(), cpu.bus.periph.hsi_square_wave(7)), (!(1 << 3), 0));
    }

    #[test]
    fn a_full_hso_log_stops_the_decode() {
        let mut cpu = Cpu::new(Bus::new());
        let t = profile(Pin::Hso(9));
        cpu.bus.periph.hso_log_limit = usize::MAX;
        hso_train(&mut cpu, &slow_cells());
        let all = sto_blocks_on(&cpu, &t, 0);
        assert_eq!((all.len(), all[0].codes.as_slice()), (1, &[12, 23, 23][..]));
        assert_eq!(sto_log_full_at(&cpu, &t), None);
        // From a later state only what follows it is decoded.
        let from = cpu.bus.periph.hso_log.iter().find(|e| e.state >= 7 * cpu.states_per_second()).unwrap().state;
        assert_eq!(sto_blocks_on(&cpu, &t, from)[0].codes, [23, 23]);
        // A log that filled after the first code (before the block ended): the block it cut
        // short is dropped.
        let keep = cpu.bus.periph.hso_log.iter().position(|e| e.state >= 6 * cpu.states_per_second()).unwrap();
        cpu.bus.periph.hso_log.truncate(keep);
        cpu.bus.periph.hso_log_limit = keep;
        assert!(sto_blocks_on(&cpu, &t, 0).is_empty());
        assert_eq!(sto_log_full_at(&cpu, &t), cpu.bus.periph.hso_log.last().map(|e| e.state));
        // An LSO line reads the LSO log, not the HSO log.
        assert!(sto_blocks_on(&cpu, &profile(Pin::Lso(5)), 0).is_empty());
    }
}
