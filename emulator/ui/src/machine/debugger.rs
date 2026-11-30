//! What the window adds to the session's debugger in the one stepping loop: the trace and the
//! frame's wall-clock deadline. Breakpoints, the stops, the resume rule and the unpowered step are
//! the core's ([`eec_emu::debug::DebugHook`], driven by [`Session::advance_debug`]).

use super::*;

/// The window's part of a run ([`StepHook`]), inside the core debugger's hook.
pub(super) struct TraceHook<'a, F> {
    pub(super) trace: Option<&'a mut VecDeque<TraceEntry>>,
    /// The image has more than one bank: trace entries name the bank.
    pub(super) banked: bool,
    pub(super) out_of_time: F,
}

impl<F: FnMut() -> bool> StepHook for TraceHook<'_, F> {
    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        if let Some(trace) = self.trace.as_mut() {
            if trace.len() >= TRACE_LEN {
                trace.pop_front();
            }
            let at = Loc { bank: self.banked.then(|| cpu.fetch_bank()), addr: cpu.pc };
            trace.push_back(TraceEntry { n: cpu.stats.instructions, states: cpu.states, sp: cpu.sp(), psw: cpu.psw(), at, instr: cpu.decode_at(cpu.pc) });
        }
    }

    /// The trace starts again with the module.
    fn powered_up(&mut self, _cpu: &Cpu) {
        if let Some(trace) = self.trace.as_mut() {
            trace.clear();
        }
    }

    fn out_of_time(&mut self) -> bool {
        (self.out_of_time)()
    }
}

/// A core stop as the window shows it.
pub(super) fn stop_reason(s: eec_emu::debug::Stop) -> StopReason {
    use eec_emu::debug::Stop;
    let loc = |a: eec_emu::addr::Addr| Loc { bank: a.bank, addr: a.addr };
    match s {
        Stop::Breakpoint { at } => StopReason::Breakpoint(loc(at)),
        Stop::Illegal { at, op } => StopReason::Illegal { addr: loc(at), op },
        Stop::WatchdogReset { at } => StopReason::WatchdogReset { at: loc(at) },
        Stop::Unpowered => StopReason::Unpowered,
        other => StopReason::Debugger(other),
    }
}
