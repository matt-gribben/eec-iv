//! The debugger in the session's one stepping loop: breakpoints, the trace and the stops.

use super::*;

/// The debugger in the session's stepping loop ([`StepHook`]): breakpoints (not reported again
/// at the address a run resumes from), the trace, the stops on an illegal opcode and on a
/// watchdog reset, an instruction-bounded run's stop when the module is unpowered, and the
/// frame's wall-clock deadline.
pub(super) struct Debugger<'a, F> {
    pub(super) breakpoints: &'a Breakpoints,
    pub(super) break_on: BreakOn,
    pub(super) trace: Option<&'a mut VecDeque<TraceEntry>>,
    pub(super) skip_bp_at: Option<u16>,
    pub(super) by_instructions: bool,
    pub(super) stop: Option<StopReason>,
    pub(super) out_of_time: F,
}

impl<F: FnMut() -> bool> StepHook for Debugger<'_, F> {
    #[inline]
    fn before(&mut self, cpu: &Cpu, on: bool, n: u64) -> bool {
        if !on {
            if self.by_instructions {
                self.stop = Some(StopReason::Unpowered);
            }
            return self.by_instructions;
        }
        let pc = cpu.pc;
        if n == 0 && self.skip_bp_at == Some(pc) {
            return false; // resuming from this address: run it rather than report it again
        }
        if self.break_on.breakpoints && self.breakpoints.contains(pc) {
            self.stop = Some(StopReason::Breakpoint(pc));
            return true;
        }
        false
    }

    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        if let Some(trace) = self.trace.as_mut() {
            if trace.len() >= TRACE_LEN {
                trace.pop_front();
            }
            trace.push_back(TraceEntry { n: cpu.stats.instructions, states: cpu.states, sp: cpu.sp(), psw: cpu.f.psw(), instr: cpu.decode_at(cpu.pc) });
        }
    }

    fn event(&mut self, event: &Event, pc: u16) -> bool {
        match *event {
            Event::Illegal { addr, op } if self.break_on.illegal => self.stop = Some(StopReason::Illegal { addr, op }),
            Event::WatchdogReset if self.break_on.watchdog => self.stop = Some(StopReason::WatchdogReset { at: pc }),
            _ => return false,
        }
        true
    }

    /// The reset CPU starts at its reset vector, where a breakpoint must fire; the trace starts
    /// again with the module.
    fn powered_up(&mut self, _cpu: &Cpu) {
        self.skip_bp_at = None;
        if let Some(trace) = self.trace.as_mut() {
            trace.clear();
        }
    }

    fn out_of_time(&mut self) -> bool {
        (self.out_of_time)()
    }
}
