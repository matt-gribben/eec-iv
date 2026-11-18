//! The emulator session: the CPU, the ROM it was built from, breakpoints, stop conditions and
//! the trace ring. Nothing here touches GPUI, so the stepping and breakpoint logic is unit-tested
//! with plain `cargo test -p eec-ui`.
//!
//! Every read of `eec_emu` peripheral state for display goes through [`Machine::periph_view`], so
//! a rename in the core (HSI/STI/STO work is in progress) only needs fixing here.

use eec_emu::periph::{HSO_CAM_DEPTH, HsoEntry};
use eec_emu::{Cpu, Event, Instr, machine_with_rom};
use std::collections::VecDeque;
use std::fmt;
use std::path::PathBuf;

/// Instructions kept in the trace ring.
pub const TRACE_LEN: usize = 1000;
/// How many instructions run between wall-clock checks.
pub const CHECK_EVERY: u32 = 2048;

/// A ROM image held in memory (never written anywhere; Ford images are copyright).
pub struct Rom {
    pub path: Option<PathBuf>,
    pub name: String,
    pub image: Vec<u8>,
}

impl Rom {
    pub fn from_path(path: PathBuf) -> Result<Rom, String> {
        let image = std::fs::read(&path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
        Ok(Rom::from_bytes(Some(path), image))
    }

    pub fn from_bytes(path: Option<PathBuf>, image: Vec<u8>) -> Rom {
        let name = path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| "(in memory)".into());
        Rom { path, name, image }
    }
}

/// Why a run stopped by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// PC reached a breakpoint (checked before the instruction executes).
    Breakpoint(u16),
    /// An opcode the 8061 does not define. The CPU has already moved past it.
    Illegal { addr: u16, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: u16 },
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            StopReason::Breakpoint(pc) => write!(f, "Breakpoint hit at {pc:04X}"),
            StopReason::Illegal { addr, op } => write!(f, "Illegal opcode {op:02X} at {addr:04X}"),
            StopReason::WatchdogReset { at } => {
                write!(f, "Watchdog reset after the instruction at {at:04X}; the CPU restarted at 2000")
            }
        }
    }
}

/// Which events stop a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakOn {
    pub breakpoints: bool,
    pub illegal: bool,
    pub watchdog: bool,
}

impl Default for BreakOn {
    fn default() -> Self {
        BreakOn { breakpoints: true, illegal: true, watchdog: true }
    }
}

/// One executed instruction, recorded before it ran.
#[derive(Clone, Copy, Debug)]
pub struct TraceEntry {
    /// Instruction count before this one executed.
    pub n: u64,
    pub states: u64,
    pub sp: u16,
    pub psw: u16,
    pub instr: Instr,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunOutcome {
    pub instructions: u64,
    pub states: u64,
    pub stop: Option<StopReason>,
}

/// Breakpoints as a 64K bitmap: the per-instruction check is a shift and a mask.
pub struct Breakpoints {
    bits: Box<[u64; 1024]>,
    count: usize,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Breakpoints { bits: Box::new([0; 1024]), count: 0 }
    }
}

impl Breakpoints {
    #[inline]
    pub fn contains(&self, addr: u16) -> bool {
        self.bits[(addr >> 6) as usize] & (1 << (addr & 63)) != 0
    }

    /// Toggles the breakpoint at `addr`; returns whether it is now set.
    pub fn toggle(&mut self, addr: u16) -> bool {
        let w = &mut self.bits[(addr >> 6) as usize];
        *w ^= 1 << (addr & 63);
        let on = *w & (1 << (addr & 63)) != 0;
        if on {
            self.count += 1;
        } else {
            self.count -= 1;
        }
        on
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
        self.count = 0;
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Peripheral state copied out for one render (peek-only; no side effects).
#[derive(Clone, Debug, Default)]
pub struct PeriphView {
    pub lso: u8,
    /// SFR 03 as the CPU reads it (driven levels AND output latch).
    pub bidi: u8,
    pub bidi_out: u8,
    pub timer: u16,
    pub int_mask: u8,
    pub int_pending: u8,
    pub in_service: usize,
    pub io_status: u8,
    pub hsi_mask: u8,
    /// HSI pin levels (SFR 0B sample register).
    pub hsi_pins: u8,
    pub hso_cam: Vec<HsoEntry>,
    pub hso_cam_depth: usize,
    pub hso_fired: usize,
    pub hso_log_limit: usize,
    pub hso_overflows: u64,
    /// Channel of the last A/D conversion (decoded from SFR 04).
    pub ad_channel: u8,
    /// 10-bit result of the last conversion (decoded from SFR 04/05).
    pub ad_result: u16,
    pub watchdog_enabled: bool,
    pub watchdog_kicks: u64,
    pub interrupts: [u64; 8],
}

pub struct Machine {
    pub cpu: Option<Cpu>,
    pub rom: Option<Rom>,
    pub breakpoints: Breakpoints,
    pub break_on: BreakOn,
    pub trace_on: bool,
    pub trace: VecDeque<TraceEntry>,
    /// Harness A/D inputs (0..1023). They outlive the CPU and are re-applied after Reset / Open.
    pub ad_values: [u16; 16],
    /// Register file 00-FF when the last run or step started; the CPU panel highlights changes.
    pub baseline: [u8; 256],
    /// Bumped on every load / reset, so time and speed anchors can be re-based.
    pub generation: u64,
    /// PC the machine came to rest at after a breakpoint stop or a step. A run started there
    /// executes that instruction instead of reporting its breakpoint again. `None` after load and
    /// reset: a fresh CPU never stopped at its reset vector, so a breakpoint there must fire.
    resume_pc: Option<u16>,
    /// Armed by [`Machine::begin_run`] / [`Machine::step`]: the first instruction of the next
    /// [`Machine::run`] skips the breakpoint check when PC equals this address.
    skip_bp_at: Option<u16>,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            cpu: None,
            rom: None,
            breakpoints: Breakpoints::default(),
            break_on: BreakOn::default(),
            trace_on: false,
            trace: VecDeque::with_capacity(TRACE_LEN),
            ad_values: [0x200; 16],
            baseline: [0; 256],
            generation: 0,
            resume_pc: None,
            skip_bp_at: None,
        }
    }
}

impl Machine {
    /// Builds a fresh CPU from `rom` and keeps the ROM for Reset. On error nothing changes.
    pub fn load(&mut self, rom: Rom) -> Result<(), String> {
        let cpu = machine_with_rom(&rom.image).map_err(|e| format!("can't load {}: {e}", rom.name))?;
        self.cpu = Some(cpu);
        self.rom = Some(rom);
        self.after_swap();
        Ok(())
    }

    /// Reloads the current ROM image (a power-on reset).
    pub fn reset(&mut self) -> Result<(), String> {
        let Some(rom) = &self.rom else { return Err("no ROM loaded".into()) };
        self.cpu = Some(machine_with_rom(&rom.image)?);
        self.after_swap();
        Ok(())
    }

    fn after_swap(&mut self) {
        if let Some(cpu) = self.cpu.as_mut() {
            for (input, &v) in cpu.bus.periph.ad_inputs.iter_mut().zip(&self.ad_values) {
                *input = v;
            }
        }
        self.trace.clear();
        self.resume_pc = None;
        self.skip_bp_at = None;
        self.generation += 1;
        self.mark_baseline();
    }

    pub fn set_ad(&mut self, ch: usize, value: u16) {
        let v = value.min(1023);
        if let Some(slot) = self.ad_values.get_mut(ch) {
            *slot = v;
        }
        if let Some(input) = self.cpu.as_mut().and_then(|c| c.bus.periph.ad_inputs.get_mut(ch)) {
            *input = v;
        }
    }

    pub fn regs(&self) -> [u8; 256] {
        let mut r = [0u8; 256];
        if let Some(cpu) = &self.cpu {
            for (i, b) in r.iter_mut().enumerate() {
                *b = cpu.bus.peek8(i as u16);
            }
        }
        r
    }

    pub fn mark_baseline(&mut self) {
        self.baseline = self.regs();
    }

    /// Call when the user starts a run. If the machine is resting where it last stopped on a
    /// breakpoint (or where a step left it), that instruction runs without stopping again; a
    /// breakpoint anywhere else, including at the reset vector of a fresh CPU, still fires.
    pub fn begin_run(&mut self) {
        self.skip_bp_at = self.resume_pc;
        self.mark_baseline();
    }

    /// Executes exactly one instruction (ignoring a breakpoint at PC).
    pub fn step(&mut self) -> RunOutcome {
        self.mark_baseline();
        self.skip_bp_at = self.cpu.as_ref().map(|c| c.pc);
        let out = self.run(u64::MAX, 1, || false);
        if out.stop.is_none() {
            self.resume_pc = self.cpu.as_ref().map(|c| c.pc);
        }
        out
    }

    /// Runs until `max_states` machine states or `max_instructions` have executed, a stop
    /// condition fires, or `out_of_time()` returns true (polled every [`CHECK_EVERY`] instructions).
    pub fn run(&mut self, max_states: u64, max_instructions: u64, mut out_of_time: impl FnMut() -> bool) -> RunOutcome {
        let Some(cpu) = self.cpu.as_mut() else { return RunOutcome::default() };
        let start_states = cpu.states;
        let mut n = 0u64;
        let mut stop = None;
        let mut since_check = 0u32;
        let skip_bp_at = self.skip_bp_at.take();
        while n < max_instructions && cpu.states.saturating_sub(start_states) < max_states {
            let pc = cpu.pc;
            if n == 0 && skip_bp_at == Some(pc) {
                // Resuming from this address: run it rather than report it again.
            } else if self.break_on.breakpoints && self.breakpoints.contains(pc) {
                stop = Some(StopReason::Breakpoint(pc));
                break;
            }
            if self.trace_on {
                if self.trace.len() >= TRACE_LEN {
                    self.trace.pop_front();
                }
                self.trace.push_back(TraceEntry {
                    n: cpu.stats.instructions,
                    states: cpu.states,
                    sp: cpu.sp(),
                    psw: cpu.f.psw(),
                    instr: cpu.decode_at(pc),
                });
            }
            let ev = cpu.step();
            n += 1;
            match ev {
                Event::Illegal { addr, op } if self.break_on.illegal => {
                    stop = Some(StopReason::Illegal { addr, op });
                    break;
                }
                Event::WatchdogReset if self.break_on.watchdog => {
                    stop = Some(StopReason::WatchdogReset { at: pc });
                    break;
                }
                _ => {}
            }
            since_check += 1;
            if since_check >= CHECK_EVERY {
                since_check = 0;
                if out_of_time() {
                    break;
                }
            }
        }
        if n > 0 {
            self.resume_pc = None;
        }
        if let Some(StopReason::Breakpoint(pc)) = stop {
            self.resume_pc = Some(pc);
        }
        RunOutcome { instructions: n, states: cpu.states.saturating_sub(start_states), stop }
    }

    pub fn periph_view(&self) -> Option<PeriphView> {
        let cpu = self.cpu.as_ref()?;
        let bus = &cpu.bus;
        let p = &bus.periph;
        let (ad_lo, ad_hi) = (bus.peek8(0x04), bus.peek8(0x05));
        Some(PeriphView {
            lso: p.lso,
            bidi: bus.peek8(0x03),
            bidi_out: p.bidir_out,
            timer: p.timer,
            int_mask: p.int_mask,
            int_pending: p.int_pending,
            in_service: p.in_service_depth(),
            io_status: bus.peek8(0x0A),
            hsi_mask: p.hsi_mask,
            hsi_pins: bus.peek8(0x0B),
            hso_cam: p.hso_cam.clone(),
            hso_cam_depth: HSO_CAM_DEPTH,
            hso_fired: p.hso_log.len(),
            hso_log_limit: p.hso_log_limit,
            hso_overflows: p.hso_overflows,
            ad_channel: ad_lo & 0x0F,
            ad_result: ((ad_hi as u16) << 2) | (ad_lo >> 6) as u16,
            watchdog_enabled: p.watchdog_enabled,
            watchdog_kicks: p.watchdog_kicks,
            interrupts: cpu.stats.interrupts,
        })
    }

    /// One HSO log entry: (HSO time, command, machine state when it fired).
    pub fn hso_event(&self, i: usize) -> Option<(u16, u8, u64)> {
        let e = self.cpu.as_ref()?.bus.periph.hso_log.get(i)?;
        Some((e.time, e.cmd, e.state))
    }

    pub fn hso_len(&self) -> usize {
        self.cpu.as_ref().map_or(0, |c| c.bus.periph.hso_log.len())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A synthetic 56K image (no Ford code): `bytes` at 0x2000, then FF (nop) to the end.
    pub(crate) fn rom(bytes: &[u8]) -> Rom {
        let mut image = vec![0xFF; 0xE000];
        image[..bytes.len()].copy_from_slice(bytes);
        Rom::from_bytes(None, image)
    }

    /// 2000: nop; 2001: nop; 2002: sjmp 2002 (never kicks the watchdog).
    pub(crate) fn spin_rom() -> Rom {
        rom(&[0xFF, 0xFF, 0x27, 0xFE])
    }

    fn machine(r: Rom) -> Machine {
        let mut m = Machine::default();
        m.load(r).expect("synthetic ROM loads");
        m
    }

    #[test]
    fn test_rom_encodings_are_what_the_tests_assume() {
        let m = machine(rom(&[0xFF, 0x27, 0xFE, 0xC1]));
        let cpu = m.cpu.as_ref().unwrap();
        assert_eq!(cpu.decode_at(0x2000).len, 1);
        assert_eq!(cpu.decode_at(0x2001).to_string().split_whitespace().next(), Some("sjmp"));
        assert_eq!(cpu.decode_at(0x2001).len, 2);
        assert!(matches!(cpu.decode_at(0x2003).kind, eec_emu::decode::Kind::Illegal(0xC1)));
    }

    #[test]
    fn breakpoint_stops_before_executing() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2001);
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2001)));
        assert_eq!(out.instructions, 1);
        assert_eq!(m.cpu.as_ref().unwrap().pc, 0x2001);
    }

    #[test]
    fn resuming_from_a_breakpoint_executes_it_once() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2002);
        m.begin_run();
        assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(0x2002)));
        // Run again: leaves the breakpoint, loops, and stops on it the next time round.
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2002)));
        assert_eq!(out.instructions, 1);
        // Without begin_run the check fires at once (a frame boundary is not a resume).
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn breakpoint_at_the_reset_vector_fires_after_load_and_reset() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2000);
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2000)));
        assert_eq!(out.instructions, 0);
        // Run again from the reported stop: it gets past the breakpoint.
        m.begin_run();
        let out = m.run(u64::MAX, 3, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 3);

        // Reset while running (no begin_run) and reset while paused (then begin_run).
        m.reset().unwrap();
        assert_eq!(m.run(u64::MAX, 100, || false).stop, Some(StopReason::Breakpoint(0x2000)));
        m.step();
        m.reset().unwrap();
        m.begin_run();
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2000)));
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn run_after_a_step_resumes_where_the_step_left_off() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2001);
        assert_eq!(m.step().stop, None);
        assert_eq!(m.cpu.as_ref().unwrap().pc, 0x2001);
        m.begin_run();
        let out = m.run(u64::MAX, 3, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 3);
    }

    #[test]
    fn breakpoint_after_an_illegal_stop_is_not_skipped() {
        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.breakpoints.toggle(0x2002);
        m.begin_run();
        assert_eq!(m.run(u64::MAX, 10, || false).stop, Some(StopReason::Illegal { addr: 0x2001, op: 0xC1 }));
        m.begin_run();
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, Some(StopReason::Breakpoint(0x2002)));
        assert_eq!(out.instructions, 0);
    }

    #[test]
    fn breakpoints_can_be_switched_off() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2002);
        m.break_on.breakpoints = false;
        m.break_on.watchdog = false;
        let out = m.run(u64::MAX, 100, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 100);
    }

    #[test]
    fn step_runs_exactly_one_instruction_even_on_a_breakpoint() {
        let mut m = machine(spin_rom());
        m.breakpoints.toggle(0x2000);
        let out = m.step();
        assert_eq!(out.instructions, 1);
        assert_eq!(out.stop, None);
        assert_eq!(m.cpu.as_ref().unwrap().pc, 0x2001);
    }

    #[test]
    fn breakpoint_toggle_and_count() {
        let mut b = Breakpoints::default();
        assert!(b.toggle(0xFFFF));
        assert!(b.toggle(0x0000));
        assert!(b.contains(0xFFFF) && b.contains(0) && !b.contains(1));
        assert_eq!(b.len(), 2);
        assert!(!b.toggle(0xFFFF));
        assert_eq!(b.len(), 1);
        b.clear();
        assert!(b.is_empty() && !b.contains(0));
    }

    #[test]
    fn illegal_opcode_stops_when_enabled() {
        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.begin_run();
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, Some(StopReason::Illegal { addr: 0x2001, op: 0xC1 }));
        assert_eq!(out.instructions, 2);

        let mut m = machine(rom(&[0xFF, 0xC1, 0xFF]));
        m.break_on.illegal = false;
        let out = m.run(u64::MAX, 10, || false);
        assert_eq!(out.stop, None);
        assert_eq!(out.instructions, 10);
        assert_eq!(m.cpu.as_ref().unwrap().stats.illegal, 1);
    }

    #[test]
    fn watchdog_reset_stops_when_enabled() {
        let mut m = machine(spin_rom());
        let out = m.run(u64::MAX, 100_000, || false);
        match out.stop {
            Some(StopReason::WatchdogReset { at }) => assert_eq!(at, 0x2002),
            other => panic!("expected a watchdog stop, got {other:?}"),
        }
        assert!(out.states > eec_emu::periph::WATCHDOG_STATES);
        assert_eq!(m.cpu.as_ref().unwrap().pc, 0x2000);

        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        let out = m.run(u64::MAX, 20_000, || false);
        assert_eq!(out.stop, None);
        assert!(m.cpu.as_ref().unwrap().stats.watchdog_resets >= 1);
    }

    #[test]
    fn state_budget_and_time_check_end_a_slice() {
        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        let out = m.run(1000, u64::MAX, || false);
        assert!(out.states >= 1000 && out.states < 1000 + 64, "states {}", out.states);

        let mut polls = 0;
        let out = m.run(u64::MAX, u64::MAX, || {
            polls += 1;
            polls == 3
        });
        assert_eq!(out.instructions, 3 * CHECK_EVERY as u64);
    }

    #[test]
    fn trace_records_only_when_on_and_is_bounded() {
        let mut m = machine(spin_rom());
        m.break_on.watchdog = false;
        m.run(u64::MAX, 50, || false);
        assert!(m.trace.is_empty());
        m.trace_on = true;
        m.run(u64::MAX, (TRACE_LEN + 10) as u64, || false);
        assert_eq!(m.trace.len(), TRACE_LEN);
        let last = m.trace.back().unwrap();
        assert_eq!(last.instr.addr, 0x2002);
    }

    #[test]
    fn reset_reapplies_harness_inputs_and_bumps_generation() {
        let mut m = machine(spin_rom());
        m.set_ad(6, 777);
        m.set_ad(99, 1); // out of range: ignored
        let g = m.generation;
        m.break_on.watchdog = false;
        m.run(u64::MAX, 100, || false);
        m.reset().unwrap();
        let cpu = m.cpu.as_ref().unwrap();
        assert_eq!(cpu.bus.periph.ad_inputs[6], 777);
        assert_eq!(cpu.states, 0);
        assert_eq!(m.generation, g + 1);
    }

    #[test]
    fn bad_image_leaves_the_machine_alone() {
        let mut m = machine(spin_rom());
        let err = m.load(Rom::from_bytes(None, vec![0; 0x20000]));
        assert!(err.is_err());
        assert!(m.cpu.is_some());
    }

    #[test]
    fn ad_result_decodes_from_sfrs() {
        // Drive the A/D directly through the bus rather than with a program.
        let mut m = machine(spin_rom());
        m.set_ad(5, 0x2AB);
        let cpu = m.cpu.as_mut().unwrap();
        cpu.bus.write8(0x04, 0x05); // start a conversion on channel 5
        cpu.bus.periph.tick(eec_emu::periph::AD_STATES);
        let v = m.periph_view().unwrap();
        assert_eq!(v.ad_channel, 5);
        assert_eq!(v.ad_result, 0x2AB);
    }
}
