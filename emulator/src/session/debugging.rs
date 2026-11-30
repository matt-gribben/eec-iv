//! The debugger's commands (`crate::debug`, analysis-workbench.md DBG1): breakpoints,
//! watchpoints, the stop events, the steps, the call stack, expressions, the last writer and the
//! debug log; and the debugging run every front end shares ([`Session::advance_debug`]).

use super::*;
use crate::debug::{self, Breakpoint, CodeAt, DebugHook, Debugger, Expr, Goal, Stop, Template, WatchOn, Watchpoint};

/// How long `step_over`, `step_out` and `run_to` run at most when not told (emulated seconds).
const DEBUG_SECONDS: f64 = 10.0;
/// Most instructions one `step` runs.
const MAX_STEP: u32 = 100_000;
/// Stack words `stack` reads.
const STACK_WORDS: usize = 64;
/// Bytes `last_writer` lists at once.
const MAX_LAST_WRITER: u16 = 256;

impl Session {
    /// The debugger every front end runs with: its breakpoints, watchpoints and stop events.
    pub fn debugger(&self) -> &Debugger {
        &self.debug
    }

    pub fn debugger_mut(&mut self) -> &mut Debugger {
        &mut self.debug
    }

    /// The loaded image is an 8065's: code locations name their bank, as the program
    /// database's do (`program::Program::banked`).
    pub fn banked(&self) -> bool {
        self.cpu().is_some_and(|c| c.bus.x65.is_some())
    }

    /// Runs until `limit`, the debugger or `hook` says stop, with the session's [`Debugger`] around
    /// `hook` in the one stepping loop (the coverage count included). The tap goes on the machine
    /// while the debugger wants one ([`Debugger::wants_tap`]) and stays until `track_writes` turns
    /// it off, so the last-writer record is not lost when a watchpoint is removed.
    /// `by_instructions`: the run is a step, which stops at once with [`Stop::Unpowered`] while the
    /// module has no power. Nothing without an image.
    pub fn advance_debug<H: StepHook>(&mut self, limit: RunLimit, hook: H, by_instructions: bool) -> (RunTotals, Option<Stop>) {
        let banked = self.banked();
        let Some(Loaded { image, state: st }) = self.loaded.as_mut() else { return (RunTotals::default(), None) };
        tap_in(&mut self.debug, &mut st.cpu, &mut self.read_heat);
        let sto_line = image.sto_line();
        let mut dh = DebugHook::new(&mut self.debug, image.ledger.as_deref(), hook, banked, by_instructions);
        let mut counting = Counting { inner: &mut dh, executed: &mut self.executed };
        let t = st.advance_with(sto_line, image.phase_profile.as_ref().ok(), limit, &mut counting);
        let stop = dh.stop.take();
        tap_out(&mut self.debug, &mut st.cpu, &mut self.read_heat);
        (t, stop)
    }

    /// Runs `seconds` with the debugger, ending where [`ModulePower::run_end`] says (as
    /// `advance_seconds`).
    fn advance_seconds_debug(&mut self, seconds: f64) -> (RunTotals, Option<Stop>) {
        let st = self.st();
        let end = st.power.run_end(st.cpu.states, seconds, st.cpu.states_per_second());
        let (t, stop) = self.advance_debug(RunLimit { end: Some(end), ..RunLimit::default() }, crate::runtime::NoHook, false);
        let st = self.st_mut();
        let left = st.cpu.states;
        if stop.is_none() {
            st.power.ran(left, end);
        }
        (t, stop)
    }

    /// `run` with a breakpoint, watchpoint, interrupt stop or goal set: the debugger checks before
    /// and after every instruction and may stop it. Returns the totals and the stop.
    pub(super) fn run_armed(&mut self, len: RunLength) -> (RunTotals, Option<Stop>) {
        self.debug.begin_run();
        let r = match len {
            RunLength::Seconds(s) => self.advance_seconds_debug(s),
            RunLength::Instructions(n) => self.advance_debug(RunLimit { max: Some(n), ..RunLimit::default() }, crate::runtime::NoHook, false),
        };
        let rest = self.rest();
        self.debug.end(r.0.instructions, r.1.as_ref(), rest, false);
        r
    }

    /// Where the machine rests: the instruction about to execute.
    fn rest(&self) -> CodeAt {
        debug::code_at(&self.st().cpu)
    }

    /// `addr` as a code location: on an 8065 an unbanked address is in the boot bank (as the
    /// ledger writes it); on an 8061 only bank 8, the plain space, exists.
    fn code_loc(&self, addr: Addr) -> Result<CodeAt, String> {
        match (self.st().cpu.bus.x65.is_some(), addr.bank) {
            (false, None) | (false, Some(debug::PLAIN_BANK)) => Ok(CodeAt::new(debug::PLAIN_BANK, addr.addr)),
            (false, Some(b)) => Err(format!("{addr}: an 8061 image has no bank {b}")),
            (true, None) => Ok(CodeAt::new(crate::image::BOOT_BANK, addr.addr)),
            (true, Some(b)) => Ok(CodeAt::new(b, addr.addr)),
        }
    }

    /// `addr` as a data location: unbanked below 0x2000 and on an 8061; on an 8065 at 0x2000 or
    /// above, in its bank (the boot bank when it names none).
    fn data_loc(&self, addr: Addr) -> Result<Option<u8>, String> {
        let x65 = self.st().cpu.bus.x65.is_some();
        match (x65, addr.bank) {
            (false, None) | (false, Some(debug::PLAIN_BANK)) => Ok(None),
            (false, Some(b)) => Err(format!("{addr}: an 8061 image has no bank {b}")),
            (true, _) if addr.addr < 0x2000 => Ok(None),
            (true, b) => Ok(Some(b.unwrap_or(crate::image::BOOT_BANK))),
        }
    }

    /// The response of `run` (with the debugger) and of the steps.
    pub(super) fn stop_fields(&self, stop: Option<&Stop>, log_before: u64, out: &mut Vec<(&'static str, Value)>) {
        if let Some(s) = stop {
            let mut sv = stop_value(s);
            if let (Stop::ConditionError { .. }, Value::Map(m), Some(e)) = (s, &mut sv, &self.debug.last_error) {
                m.push(("error".into(), e.clone().into()));
            }
            out.push(("stop", sv));
        }
        let logged = (self.debug.log.len() as u64 + self.debug.log_dropped).saturating_sub(log_before);
        if logged > 0 {
            out.push(("logged", logged.into()));
        }
    }

    pub(super) fn log_mark(&self) -> u64 {
        self.debug.log.len() as u64 + self.debug.log_dropped
    }

    fn run_value(&self, t: &RunTotals, stop: Option<&Stop>, log_before: u64) -> Value {
        let st = self.st();
        let mut v = vec![
            ("instructions", t.instructions.into()),
            ("seconds", (t.states as f64 / st.cpu.states_per_second() as f64).into()),
            ("watchdog_resets", t.watchdog_resets.into()),
            ("illegal", t.illegal.into()),
            ("time_s", self.now_s().into()),
            ("pc", self.rest().addr(self.banked()).to_string().into()),
        ];
        self.stop_fields(stop, log_before, &mut v);
        map_vec(v)
    }

    // ---- breakpoints and watchpoints

    pub(super) fn set_break(&mut self, addr: Addr, condition: Option<String>, log: Option<String>, temporary: bool, ignore: u64) -> Response {
        let at = self.code_loc(addr)?;
        let condition = condition.map(|c| Expr::parse(&c)).transpose().map_err(|e| format!("condition: {e}"))?;
        let log = log.map(|l| Template::parse(&l)).transpose().map_err(|e| format!("log: {e}"))?;
        Debugger::check_expressions(&self.st().cpu, self.img().ledger.as_deref(), condition.as_ref(), log.as_ref())?;
        let bp = Breakpoint { at, condition, log, temporary, ignore, hits: 0 };
        let v = self.breakpoint_value(&bp);
        self.debug.breakpoints.set(bp);
        Ok(v)
    }

    pub(super) fn unbreak(&mut self, addr: Option<Addr>) -> Response {
        let removed = match addr {
            Some(a) => {
                let at = self.code_loc(a)?;
                self.debug.breakpoints.remove(at) as usize
            }
            None => {
                let n = self.debug.breakpoints.len();
                self.debug.breakpoints.clear();
                n
            }
        };
        Ok(map([("removed", removed.into())]))
    }

    pub(super) fn set_watch(&mut self, addr: Addr, len: u16, on: WatchOn, condition: Option<String>) -> Response {
        let bank = self.data_loc(addr)?;
        let end = addr.addr as u32 + len as u32;
        check(len >= 1 && end <= 0x10000, || "len must be 1 or more, within the address space".into())?;
        check(bank.is_none() || addr.addr >= 0x2000, || "a banked range starts at 0x2000 or above".into())?;
        check(!(self.st().cpu.bus.x65.is_some() && addr.addr < 0x2000 && end > 0x2000), || "a range on an 8065 does not cross 0x2000 (below it nothing is banked)".into())?;
        let condition = condition.map(|c| Expr::parse(&c)).transpose().map_err(|e| format!("condition: {e}"))?;
        Debugger::check_expressions(&self.st().cpu, self.img().ledger.as_deref(), condition.as_ref(), None)?;
        let w = Watchpoint { bank, lo: addr.addr, hi: addr.addr + (len - 1), on, condition, hits: 0 };
        let v = watchpoint_value(&w);
        self.debug.set_watchpoint(w);
        Ok(v)
    }

    pub(super) fn unwatch(&mut self, addr: Option<Addr>) -> Response {
        let removed = match addr {
            Some(a) => {
                let bank = self.data_loc(a)?;
                self.debug.remove_watchpoint(bank, a.addr)
            }
            None => {
                let n = self.debug.watchpoints().len();
                self.debug.clear_watchpoints();
                n
            }
        };
        Ok(map([("removed", removed.into())]))
    }

    pub(super) fn break_on(&mut self, illegal: Option<bool>, watchdog: Option<bool>, interrupts: Option<Vec<u8>>) -> Response {
        let sources = if self.st().cpu.bus.x65.is_some() { 40 } else { 8 };
        if let Some(v) = &interrupts {
            check(v.iter().all(|&n| n < sources), || {
                if sources == 8 { "interrupts are vector numbers 0-7 (cell 0x2010 + 2n)".into() } else { "interrupts are 8065 priorities 0-39 (cell 0x2010 + 2n)".into() }
            })?;
        }
        let b = &mut self.debug.break_on;
        if let Some(v) = illegal {
            b.illegal = v;
        }
        if let Some(v) = watchdog {
            b.watchdog = v;
        }
        if let Some(v) = interrupts {
            b.interrupts = v.iter().fold(0u64, |m, &n| m | 1 << n);
        }
        Ok(self.breakpoints_value())
    }

    fn breakpoint_value(&self, b: &Breakpoint) -> Value {
        map([
            ("addr", b.at.addr(self.banked()).to_string().into()),
            ("condition", b.condition.as_ref().map(|c| c.text.clone()).into()),
            ("log", b.log.as_ref().map(|l| l.text.clone()).into()),
            ("temporary", b.temporary.into()),
            ("ignore", b.ignore.into()),
            ("hits", b.hits.into()),
        ])
    }

    pub(super) fn breakpoints_value(&self) -> Value {
        let b = self.debug.break_on;
        map([
            ("breakpoints", Value::List(self.debug.breakpoints.iter().map(|bp| self.breakpoint_value(bp)).collect())),
            ("watchpoints", Value::List(self.debug.watchpoints().iter().map(watchpoint_value).collect())),
            (
                "break_on",
                map([
                    ("illegal", b.illegal.into()),
                    ("watchdog", b.watchdog.into()),
                    ("interrupts", Value::List((0..64u8).filter(|n| b.interrupts >> n & 1 == 1).map(Value::from).collect())),
                ]),
            ),
        ])
    }

    // ---- steps

    /// The end state for a run of at most `max_seconds` (default `DEBUG_SECONDS`).
    fn debug_end(&self, max_seconds: Option<f64>) -> Result<u64, String> {
        let s = max_seconds.unwrap_or(DEBUG_SECONDS);
        check(s.is_finite() && s > 0.0 && s <= MAX_RUN_SECONDS, || format!("max_seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        let st = self.st();
        Ok(st.cpu.states + (s * st.cpu.states_per_second() as f64) as u64)
    }

    pub(super) fn step(&mut self, count: u32) -> Response {
        check((1..=MAX_STEP).contains(&count), || format!("count must be 1-{MAX_STEP}"))?;
        let at = self.rest();
        self.debug.begin_step(at);
        let log_before = self.log_mark();
        let (t, stop) = self.advance_debug(RunLimit { max: Some(count as u64), ..RunLimit::default() }, crate::runtime::NoHook, true);
        let rest = self.rest();
        self.debug.end(t.instructions, stop.as_ref(), rest, true);
        let mut v = self.run_value(&t, stop.as_ref(), log_before);
        if let Value::Map(m) = &mut v {
            m.push(("next".into(), self.st().cpu.decode_at(rest.addr).to_string().into()));
        }
        Ok(v)
    }

    /// The goal of a step over from the PC: the return of the call there (SP back where it is
    /// now), or `None` when the instruction at PC is not a call and a step over is one step. Every
    /// front end asks this, so they agree on what a step over runs.
    pub fn step_over_goal(&self) -> Option<Goal> {
        let cpu = self.cpu()?;
        match cpu.decode_at(cpu.pc).kind {
            crate::decode::Kind::Call { .. } | crate::decode::Kind::Scall { .. } => Some(Goal::Over { sp: cpu.sp() }),
            _ => None,
        }
    }

    /// The goal of a step out from the PC: the return that leaves SP above where it is now.
    pub fn step_out_goal(&self) -> Option<Goal> {
        self.cpu().map(|c| Goal::Out { sp: c.sp() })
    }

    pub(super) fn step_over(&mut self, max_seconds: Option<f64>) -> Response {
        match self.step_over_goal() {
            Some(goal) => self.run_debug(goal, max_seconds, true),
            None => self.step(1),
        }
    }

    pub(super) fn step_out(&mut self, max_seconds: Option<f64>) -> Response {
        let goal = self.step_out_goal().ok_or(SessionError::NoImage)?;
        self.run_debug(goal, max_seconds, true)
    }

    pub(super) fn run_to(&mut self, addr: Addr, max_seconds: Option<f64>) -> Response {
        let at = self.code_loc(addr)?;
        self.run_debug(Goal::To(at), max_seconds, false)
    }

    /// Runs toward `goal` for at most `max_seconds`. `from_here`: the instruction at PC runs even
    /// on a breakpoint (a step); otherwise a run resumes as `run` does.
    fn run_debug(&mut self, goal: Goal, max_seconds: Option<f64>, from_here: bool) -> Response {
        let end = self.debug_end(max_seconds)?;
        if from_here {
            let at = self.rest();
            self.debug.begin_step(at);
        } else {
            self.debug.begin_run();
        }
        self.debug.set_goal(goal);
        let log_before = self.log_mark();
        let (t, stop) = self.advance_debug(RunLimit { end: Some(end), ..RunLimit::default() }, crate::runtime::NoHook, false);
        let rest = self.rest();
        self.debug.end(t.instructions, stop.as_ref(), rest, false);
        Ok(self.run_value(&t, stop.as_ref(), log_before))
    }

    // ---- reading

    pub(super) fn stack(&self) -> Response {
        let p = self.program()?;
        let cpu = &self.st().cpu;
        let at = |l: crate::program::Loc| Value::from(p.addr(l).to_string());
        let frames: Vec<Value> = debug::call_stack(cpu, p, STACK_WORDS)
            .iter()
            .map(|f| {
                map([
                    ("slot", hex(f.slot)),
                    ("ret", at(f.ret)),
                    ("call", f.call.map(at).into()),
                    ("target", f.target.map(at).into()),
                    ("caller", Value::List(f.caller.iter().map(|&e| at(e)).collect())),
                ])
            })
            .collect();
        let rest = self.rest();
        let here = rest.loc(p.banked);
        Ok(map([
            ("pc", rest.addr(self.banked()).to_string().into()),
            ("sp", hex(cpu.sp())),
            ("functions", Value::List(p.functions_at(here).iter().map(|f| at(f.entry)).collect())),
            ("frames", Value::List(frames)),
        ]))
    }

    pub(super) fn eval(&self, expr: &str) -> Response {
        let e = Expr::parse(expr)?;
        let v = e.eval(&self.st().cpu, self.img().ledger.as_deref())?;
        Ok(map([("expr", e.text.into()), ("value", v.into())]))
    }

    pub(super) fn last_writer(&self, addr: u16, len: u16) -> Response {
        check((1..=MAX_LAST_WRITER).contains(&len), || format!("len must be 1-{MAX_LAST_WRITER}"))?;
        check((addr as usize + len as usize) <= debug::TAP_RANGE, || format!("the last writer is kept below 0x{:04X}", debug::TAP_RANGE))?;
        let cpu = &self.st().cpu;
        let tap = cpu.bus.tap.as_deref().ok_or("no last-writer record: send {\"cmd\":\"track_writes\",\"on\":true} (or set a watchpoint) and run")?;
        let prog = self.program().ok();
        let banked = self.banked();
        let x65 = cpu.bus.x65.is_some();
        let vectors = if x65 { 0x2010..=0x205E } else { 0x2010..=0x201E };
        let list: Vec<Value> = (addr..addr + len)
            .map(|a| match tap.last_writer(a) {
                None => map([("addr", hex(a)), ("pc", Value::Null)]),
                Some(w) => {
                    let by = w.by;
                    let vector = vectors.contains(&by.addr) && by.addr % 2 == 0;
                    let instruction = if vector {
                        Value::from(format!("interrupt entry (vector 0x{:04X})", by.addr))
                    } else if x65 {
                        cpu.decode_in_bank(by.bank, by.addr).to_string().into()
                    } else {
                        cpu.decode_at(by.addr).to_string().into()
                    };
                    let functions = prog.map(|p| p.functions_at(by.loc(p.banked)).iter().map(|f| Value::from(p.addr(f.entry).to_string())).collect()).unwrap_or_default();
                    map([
                        ("addr", hex(a)),
                        ("pc", by.addr(banked).to_string().into()),
                        ("time_s", (w.states as f64 / cpu.states_per_second() as f64).into()),
                        ("instruction", instruction),
                        ("functions", Value::List(functions)),
                    ])
                }
            })
            .collect();
        Ok(map([("addr", hex(addr)), ("len", len.into()), ("writes", Value::List(list))]))
    }

    pub(super) fn debug_log(&self, last: Option<usize>) -> Value {
        let lines = &self.debug.log;
        let from = last.map_or(0, |n| lines.len().saturating_sub(n));
        let sps = self.st().cpu.states_per_second() as f64;
        let banked = self.banked();
        let list: Vec<Value> = lines[from..].iter().map(|l| map([("addr", l.at.addr(banked).to_string().into()), ("time_s", (l.states as f64 / sps).into()), ("text", l.text.clone().into())])).collect();
        map([("count", lines.len().into()), ("dropped", self.debug.log_dropped.into()), ("lines", Value::List(list))])
    }

    pub(super) fn track_writes(&mut self, on: bool) -> Response {
        self.debug.track_writes = on;
        if !on {
            let cpu = &mut self.st_mut().cpu;
            cpu.bus.tap = None;
            cpu.bus.sync_tap();
            // The watch ranges go to the next run's tap.
            self.debug.tap_dropped();
        }
        Ok(map([("on", on.into())]))
    }

    pub(super) fn track_reads(&mut self, on: bool) -> Response {
        self.read_heat = match (on, self.read_heat.take()) {
            (true, Some(h)) => Some(h),
            (true, None) => Some(heat_counts(self.banked())),
            (false, _) => None,
        };
        Ok(map([("on", on.into())]))
    }

    /// The read-heat counts (`None` while `track_reads` is off), by tap location.
    pub fn read_heat(&self) -> Option<&[u32]> {
        self.read_heat.as_deref()
    }
}

/// Zeroed read-heat counts for an image: one per location of the tap's space on an 8065 (16 banks
/// of 64 KB), one per address on an 8061.
pub(super) fn heat_counts(banked: bool) -> Box<[u32]> {
    vec![0u32; if banked { crate::debug::TAP_SPACE } else { 0x10000 }].into_boxed_slice()
}

/// Before a run: the debugger's tap when it wants one (or the machine has one), and the read-heat
/// counts lent to the tap. The bus's tap flags follow.
pub(super) fn tap_in(debug: &mut Debugger, cpu: &mut Cpu, heat: &mut Option<Box<[u32]>>) {
    if debug.wants_tap() || cpu.bus.tap.is_some() {
        debug.install(cpu);
    }
    if let Some(h) = heat.take() {
        cpu.bus.tap.get_or_insert_with(|| Box::new(debug::Tap::bare())).heat = Some(h);
    }
    cpu.bus.sync_tap();
}

/// After a run: the read-heat counts come back from the tap, and a tap left with nothing to do
/// comes off the machine (so the next run pays nothing for it).
pub(super) fn tap_out(debug: &mut Debugger, cpu: &mut Cpu, heat: &mut Option<Box<[u32]>>) {
    if let Some(t) = cpu.bus.tap.as_deref_mut() {
        if let Some(h) = t.heat.take() {
            *heat = Some(h);
        }
        if !t.wants_reads() && !t.wants_writes() {
            cpu.bus.tap = None;
            debug.tap_dropped();
        }
    }
    cpu.bus.sync_tap();
}

/// A stop as the protocol gives it.
fn stop_value(s: &Stop) -> Value {
    let mut v: Vec<(&str, Value)> = vec![("kind", s.kind().into()), ("text", s.to_string().into())];
    let a = |x: &Addr| Value::from(x.to_string());
    match s {
        Stop::Breakpoint { at } | Stop::Reached { at } | Stop::WatchdogReset { at } | Stop::ConditionError { at } => v.push(("addr", a(at))),
        Stop::Watch { access, banked } => {
            v.push(("addr", a(&access.at())));
            v.push(("write", access.write.into()));
            v.push(("old", access.old.into()));
            v.push(("new", access.new.into()));
            v.push(("by", a(&access.by.addr(*banked))));
        }
        Stop::Illegal { at, op } => {
            v.push(("addr", a(at)));
            v.push(("opcode", (*op).into()));
        }
        Stop::Interrupt { source, from } => {
            v.push(("source", (*source).into()));
            v.push(("vector", hex(0x2010 + 2 * *source as u16)));
            v.push(("from", a(from)));
        }
        Stop::Returned | Stop::Unpowered => {}
    }
    map_vec(v)
}

fn watchpoint_value(w: &Watchpoint) -> Value {
    map([
        ("addr", Addr { bank: w.bank, addr: w.lo }.to_string().into()),
        ("len", (w.hi as u32 - w.lo as u32 + 1).into()),
        ("on", w.on.name().into()),
        ("condition", w.condition.as_ref().map(|c| c.text.clone()).into()),
        ("hits", w.hits.into()),
    ])
}
