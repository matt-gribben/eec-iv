//! The DCL client as a resumable task: every exchange of [`Dcl`] (the UART messages, the
//! handshake, blocks, commands, the rate change, PID values, codes and the self-test) is a
//! [`DclTask`] that something else steps. The blocking methods of [`Dcl`] run a task to its end
//! ([`Dcl::block_on`]); the session's scan job ([`crate::runtime::Runtime`]) polls one after
//! every slot of its own run, so a front end can read a code list while the engine runs, in
//! slices of any size, and get the same answer as the blocking call.
//!
//! The order is the blocking client's: a stage's entry (queue the plans, set the host's rate,
//! send the bytes), the host serviced, then the stage's test; then one slot and the host serviced
//! again before the next test. A stage that completes enters the next at the same machine state.

use super::*;

/// What a stage waits for on the wire, with its limit (a machine state).
#[derive(Clone, Debug)]
enum Wait {
    /// The UART message has left the host ([`Dcl::send_uart`]).
    UartOut { end: u64 },
    /// A UART byte past `seen` (one try of Echo Module ID).
    UartReply { seen: usize, end: u64 },
    /// The machine state `end` ([`Dcl::run_for`]).
    Until { end: u64 },
    /// A frame number at the host's rate after a sync word, or a garbled event
    /// ([`Dcl::detect_baud`] at one rate).
    Rate { end: u64, synced: bool, found: bool, syncs: u64, numbers: u64, garbled: u64 },
    /// The block carrying plan `n` complete, the link restarted or the CART paused.
    Block { n: u64, end: u64, mark: Restart, restarted: bool, paused: bool },
}

impl Wait {
    fn end(&self) -> u64 {
        match *self {
            Wait::UartOut { end } | Wait::UartReply { end, .. } | Wait::Until { end } | Wait::Rate { end, .. } | Wait::Block { end, .. } => end,
        }
    }

    /// The stage's test, the host just serviced: `Some(true)` it holds, `Some(false)` the limit
    /// passed first (or the CART is gone), `None` not yet.
    fn poll(&mut self, h: &DclHost, c: Option<&Cart>, now: u64) -> Option<bool> {
        let Some(c) = c else { return Some(false) };
        let done = match self {
            Wait::UartOut { .. } => !c.host_uart_busy(),
            Wait::UartReply { seen, .. } => h.uart_rx.len() > *seen,
            Wait::Until { end } => now >= *end,
            Wait::Rate { synced, found, syncs, numbers, garbled, .. } => {
                if h.syncs > *syncs && !*synced {
                    *synced = true;
                    *numbers = h.frame_numbers;
                }
                if *synced && h.frame_numbers > *numbers {
                    *found = true;
                }
                *found || h.garbled > *garbled
            }
            Wait::Block { n, mark, restarted, paused, .. } => {
                *restarted = mark.seen(c);
                *paused = is_paused(c);
                h.block_of_plan(*n).is_some() || *restarted || *paused
            }
        };
        if done {
            Some(true)
        } else if now >= self.end() {
            Some(false)
        } else {
            None
        }
    }
}

/// When the self-test's list counts as whole, besides coming twice in a row
/// ([`Dcl::trigger_self_test_until`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    /// Two consecutive blocks with the same non-empty list.
    Always,
    /// Also: the self-test's step index (`index`, a byte) selects the entry of the step table
    /// `table` that is the code-output step `output`, and the list in RAM equals the wire's
    /// (for KOER: a list left by an earlier code read goes out while the KOER list fills;
    /// `resolved/koer.md` §5.3).
    AtStep { index: u16, table: u16, output: u16, list: Option<RamList> },
    /// The caller's test ([`Dcl::trigger_self_test_until`]'s closure).
    Caller,
}

/// A code list in RAM: from `at` up to `end` (exclusive, the bound of the strategy's sending
/// loop) or the first zero; bytes or words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RamList {
    pub at: u16,
    pub end: u16,
    pub word: bool,
}

impl RamList {
    pub fn read(&self, cpu: &Cpu) -> Vec<Dtc> {
        let step = if self.word { 2 } else { 1 };
        (self.at..self.end).step_by(step).map(|at| if self.word { cpu.bus.peek16(at) } else { cpu.bus.peek8(at) as u16 }).take_while(|&c| c != 0).map(Dtc).collect()
    }
}

impl Ready {
    fn holds(&self, cpu: &Cpu, codes: &[Dtc], caller: &mut dyn FnMut(Ask<'_>) -> bool) -> bool {
        match self {
            Ready::Always => true,
            Ready::AtStep { index, table, output, list } => {
                let at_output = cpu.bus.peek16(table.wrapping_add(2 * cpu.bus.peek8(*index) as u16)) == *output;
                at_output && list.is_none_or(|l| l.read(cpu) == codes)
            }
            Ready::Caller => caller(Ask::Ready(cpu, codes)),
        }
    }
}

/// What a task asks its caller, for the closures of the blocking API ([`Ready::Caller`],
/// [`Dcl::run_continuous_with`]). A task the session runs never asks.
pub enum Ask<'a> {
    /// Stop sending the plan after this block?
    Stop(&'a BlockRec, &'a Cpu),
    /// Is this self-test list whole?
    Ready(&'a Cpu, &'a [Dtc]),
}

/// An exchange to run ([`DclTask::new`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DclRequest {
    /// Bytes in UART mode, then listen for `listen` machine states.
    Uart { bytes: Vec<u8>, listen: u64 },
    /// Echo Module ID ([`Dcl::echo_module_id`]).
    Echo,
    /// Go CART and the rate the frames come at ([`Dcl::go_cart`]).
    GoCart,
    /// The rate the frames come at ([`Dcl::detect_baud`]).
    DetectBaud,
    /// Echo Module ID then Go CART; the row size `row_limit` (the design's, from a profile)
    /// replaces the one Go CART guesses from the rate.
    Handshake { row_limit: Option<usize> },
    /// Plans in consecutive blocks ([`Dcl::run_blocks`]).
    Blocks(Vec<Plan>),
    /// A command in two blocks ([`Dcl::command`]).
    Command(Token, u16),
    /// Command 81 and its confirmation ([`Dcl::set_baud`]).
    SetBaud(u8),
    /// A PID map and its values ([`Dcl::read_pid_values`]).
    PidValues(Vec<Vec<u8>>),
    /// The PID map read back ([`Dcl::read_pid_map`]).
    PidMap(usize),
    /// Command 26 ([`Dcl::read_faults`]).
    Faults,
    /// The same plan in every block until the caller stops it ([`Dcl::run_continuous_with`]).
    Continuous { plan: Plan, max_blocks: usize },
    /// Command 25 until its list is whole ([`Dcl::trigger_self_test_until`]); with `numberless`
    /// the host sends that in frames with no number while it runs, and holds again after.
    SelfTest { token: Token, max_blocks: usize, ready: Ready, numberless: Option<Numberless> },
}

/// What a task gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DclDone {
    /// The UART characters that came while listening (the machine state each arrived at).
    Uart(Vec<(u64, u8)>),
    Echo(u8),
    Baud(u32),
    /// Echo Module ID's answer and Go CART's rate, as far as the handshake got, and what stopped
    /// it.
    Handshake { echo: Option<u8>, baud: Option<u32>, error: Option<DclError> },
    Blocks(Vec<BlockRec>),
    Command(CommandReply),
    BaudChange(BaudChange),
    Pids(Vec<PidValue>),
    PidMap(PidMap),
    Codes(Vec<Dtc>),
    SelfTest(SelfTest),
}

/// Where a multi-stage request is.
#[derive(Clone, Debug)]
enum Stage {
    /// Not entered.
    Start,
    /// UART bytes going out, then listening.
    UartOut { seen: usize },
    UartListen { seen: usize },
    /// Echo Module ID try `n` (0-2): the message going out, then the reply.
    EchoOut { n: u8, seen: usize },
    EchoReply { n: u8, seen: usize },
    /// Go CART going out.
    CartOut,
    /// Listening at `rates[i]`.
    Rate { rates: Vec<u32>, i: usize },
    /// The blocks carrying `ids`.
    Blocks { ids: Vec<u64> },
    /// Command 81's confirmation (command 03) after `set`.
    Confirm { want: u32, set: CommandReply, ids: Vec<u64> },
    /// The continuous plan: queued plans not yet carried, plans queued, blocks carried.
    Continuous { ids: VecDeque<u64>, queued: usize, out: Vec<BlockRec>, mark: Restart },
    Finished,
}

/// One exchange of the DCL client, stepped from outside ([`DclTask::start`], then
/// [`DclTask::poll`] after each slot, the host serviced first).
#[derive(Clone, Debug)]
pub struct DclTask {
    req: DclRequest,
    stage: Stage,
    wait: Option<Wait>,
    /// The handshake's Echo Module ID answer.
    echo: Option<u8>,
    /// The self-test's last list, and whether the last block made it whole.
    last: Vec<Dtc>,
    finished: bool,
    numberless_before: u64,
}

/// Emulated time for one UART message to leave, or its answer to come: one second.
fn second(cpu: &Cpu) -> u64 {
    cpu.states_per_second()
}

/// The host's next step.
enum Next {
    Wait(Stage, Wait),
    Done(Result<DclDone, DclError>),
}

impl DclTask {
    pub fn new(req: DclRequest) -> DclTask {
        DclTask { req, stage: Stage::Start, wait: None, echo: None, last: Vec::new(), finished: false, numberless_before: 0 }
    }

    pub fn request(&self) -> &DclRequest {
        &self.req
    }

    /// Whether the task has given its result.
    pub fn is_finished(&self) -> bool {
        matches!(self.stage, Stage::Finished)
    }

    /// The request's first stage (its entry: the plans queued, the rate set, the bytes sent),
    /// before the host is serviced. `Some` when it ends at once (a refusal before anything is
    /// sent, or no CART).
    pub fn start(&mut self, d: &mut Dcl, cpu: &mut Cpu) -> Option<Result<DclDone, DclError>> {
        let next = self.enter(d, cpu);
        self.take(next)
    }

    /// The stage's test after the host was serviced; on a stage's end, the next stage entered
    /// and tested at the same machine state. `Some` with the result once the request is done.
    /// `caller` answers [`Ask`]s (the blocking API's closures); a session's task never asks.
    pub fn poll(&mut self, d: &mut Dcl, cpu: &mut Cpu, caller: &mut dyn FnMut(Ask<'_>) -> bool) -> Option<Result<DclDone, DclError>> {
        loop {
            let w = self.wait.as_mut()?;
            let ok = w.poll(&d.host, cpu.bus.cart(), cpu.states)?;
            let next = self.complete(ok, d, cpu, caller);
            if let Some(r) = self.take(next) {
                return Some(r);
            }
            d.service_cpu(cpu);
        }
    }

    fn take(&mut self, next: Next) -> Option<Result<DclDone, DclError>> {
        match next {
            Next::Wait(s, w) => {
                self.stage = s;
                self.wait = Some(w);
                None
            }
            Next::Done(r) => {
                self.stage = Stage::Finished;
                self.wait = None;
                Some(r)
            }
        }
    }

    /// Sends `bytes` at the UART rate ([`Dcl::send_uart`]'s entry).
    fn uart_out(cpu: &mut Cpu, bytes: &[u8]) -> Result<Wait, DclError> {
        let end = cpu.states + second(cpu);
        let c = Dcl::cart(cpu)?;
        c.host_set_baud(UART_BAUD);
        c.host_send_uart(bytes);
        Ok(Wait::UartOut { end })
    }

    fn echo_try(d: &Dcl, cpu: &mut Cpu, n: u8) -> Next {
        let seen = d.host.uart_rx.len();
        match Self::uart_out(cpu, &ECHO_MODULE_ID) {
            Ok(w) => Next::Wait(Stage::EchoOut { n, seen }, w),
            Err(e) => Next::Done(Err(e)),
        }
    }

    fn go_cart(cpu: &mut Cpu) -> Next {
        match Dcl::cart(cpu) {
            Err(e) => return Next::Done(Err(e)),
            Ok(c) if !c.uart_mode() => return Next::Done(Err(DclError::NotUartMode)),
            Ok(_) => {}
        }
        match Self::uart_out(cpu, &GO_CART) {
            Ok(w) => Next::Wait(Stage::CartOut, w),
            Err(e) => Next::Done(Err(e)),
        }
    }

    /// [`Dcl::detect_baud`]: the order of rates (the host's own first).
    fn detect(d: &Dcl, cpu: &mut Cpu) -> Next {
        let current = match Dcl::cart(cpu) {
            Ok(c) => c.host.baud,
            Err(e) => return Next::Done(Err(e)),
        };
        let rates: Vec<u32> = std::iter::once(current).chain(CART_BAUDS.iter().copied().filter(|&b| b != current)).collect();
        Self::rate(d, cpu, rates, 0)
    }

    fn rate(d: &Dcl, cpu: &mut Cpu, rates: Vec<u32>, i: usize) -> Next {
        let Some(&b) = rates.get(i) else { return Next::Done(Err(DclError::NoFrames)) };
        match Dcl::cart(cpu) {
            Ok(c) => c.host_set_baud(b),
            Err(e) => return Next::Done(Err(e)),
        }
        let s = second(cpu);
        let end = cpu.states + 2 * 17 * 24 * s / b as u64 + s / 100;
        let h = &d.host;
        Next::Wait(Stage::Rate { rates, i }, Wait::Rate { end, synced: false, found: false, syncs: h.syncs, numbers: h.frame_numbers, garbled: h.garbled })
    }

    /// [`Dcl::run_blocks`]'s entry: the plans queued, waiting for the last.
    fn blocks(d: &mut Dcl, cpu: &mut Cpu, plans: Vec<Plan>) -> Result<(Vec<u64>, Wait), DclError> {
        let mark = Restart::mark(Dcl::cart(cpu)?);
        let ids: Vec<u64> = plans.into_iter().map(|p| d.host.queue(p)).collect();
        let last = *ids.last().expect("at least one plan");
        let end = cpu.states + block_limit(second(cpu)) * (ids.len() as u64 + 2);
        Ok((ids, Wait::Block { n: last, end, mark, restarted: false, paused: false }))
    }

    fn plans(&self, d: &Dcl) -> Result<Vec<Plan>, DclError> {
        Ok(match &self.req {
            DclRequest::Blocks(p) => p.clone(),
            DclRequest::Command(t, p) => vec![Plan::command(*t, *p); 2],
            DclRequest::SetBaud(bits) => vec![Plan::command(cmd::SET_BAUD, (bits & 3) as u16); 2],
            DclRequest::PidValues(rows) => {
                if rows.iter().all(|r| r.is_empty()) {
                    return Err(DclError::EmptyMap);
                }
                let width = d.check_width(rows.iter().map(|r| r.len()).max().unwrap_or(0))?;
                let t = Token::new(cmd::PID_VALUES.code, width as u8 + 1);
                let map = Token::new(cmd::PID_MAP.code, width as u8 + 1);
                let words: Vec<Vec<Option<u16>>> = rows.iter().map(|r| r.iter().map(|&p| Some(vp(p, 8))).collect()).collect();
                vec![Plan::command(map, 0), Plan::command(t, 0).with_rows(words), Plan::command(t, 0)]
            }
            DclRequest::PidMap(width) => {
                let width = d.check_width(*width)?;
                vec![Plan::command(Token::new(cmd::PID_MAP_READ.code, width as u8 + 1), 0); 2]
            }
            DclRequest::Faults => vec![Plan::command(Token::new(cmd::READ_CODES.code, 4), 0); 4],
            _ => unreachable!("not a block request"),
        })
    }

    fn enter(&mut self, d: &mut Dcl, cpu: &mut Cpu) -> Next {
        match &self.req {
            DclRequest::Uart { bytes, .. } => {
                let seen = d.host.uart_rx.len();
                match Self::uart_out(cpu, bytes) {
                    Ok(w) => Next::Wait(Stage::UartOut { seen }, w),
                    Err(e) => Next::Done(Err(e)),
                }
            }
            DclRequest::Echo | DclRequest::Handshake { .. } => Self::echo_try(d, cpu, 0),
            DclRequest::GoCart => Self::go_cart(cpu),
            DclRequest::DetectBaud => Self::detect(d, cpu),
            DclRequest::Blocks(_) | DclRequest::Command(..) | DclRequest::SetBaud(_) | DclRequest::PidValues(_) | DclRequest::PidMap(_) | DclRequest::Faults => {
                if let DclRequest::SetBaud(bits) = self.req {
                    d.host.expect_baud = Some(2400 << (bits & 3));
                }
                let r = self.plans(d).and_then(|p| Self::blocks(d, cpu, p));
                match r {
                    Ok((ids, w)) => Next::Wait(Stage::Blocks { ids }, w),
                    Err(e) => {
                        d.host.expect_baud = None;
                        Next::Done(Err(e))
                    }
                }
            }
            DclRequest::Continuous { .. } | DclRequest::SelfTest { .. } => {
                if let DclRequest::SelfTest { numberless, .. } = self.req {
                    if let Some(n) = numberless {
                        d.host.numberless = n;
                    }
                    self.numberless_before = d.host.numberless_frames;
                }
                let mark = match Dcl::cart(cpu) {
                    Ok(c) => Restart::mark(c),
                    Err(e) => return self.end_continuous(d, Err(e)),
                };
                self.continue_blocks(d, cpu, VecDeque::new(), 0, Vec::new(), mark)
            }
        }
    }

    fn continuous_plan(&self) -> (Plan, usize) {
        match &self.req {
            DclRequest::Continuous { plan, max_blocks } => (plan.clone(), *max_blocks),
            DclRequest::SelfTest { token, max_blocks, .. } => (Plan::command(*token, 0), *max_blocks),
            _ => unreachable!("not a continuous request"),
        }
    }

    /// [`Dcl::run_continuous_with`]'s loop: keep two plans queued, wait for the next block.
    fn continue_blocks(&mut self, d: &mut Dcl, cpu: &mut Cpu, mut ids: VecDeque<u64>, mut queued: usize, out: Vec<BlockRec>, mark: Restart) -> Next {
        let (plan, max) = self.continuous_plan();
        if out.len() >= max {
            d.host.plans.clear();
            return self.end_continuous(d, Ok(out));
        }
        while queued < max && ids.len() < 2 {
            ids.push_back(d.host.queue(plan.clone()));
            queued += 1;
        }
        let Some(&next) = ids.front() else {
            d.host.plans.clear();
            return self.end_continuous(d, Ok(out));
        };
        let end = cpu.states + block_limit(second(cpu)) * 2;
        Next::Wait(Stage::Continuous { ids, queued, out, mark }, Wait::Block { n: next, end, mark, restarted: false, paused: false })
    }

    /// The continuous request's result: the blocks, or for the self-test its codes.
    fn end_continuous(&mut self, d: &mut Dcl, r: Result<Vec<BlockRec>, DclError>) -> Next {
        let DclRequest::SelfTest { token, numberless, .. } = self.req else { return Next::Done(r.map(DclDone::Blocks)) };
        if numberless.is_some() {
            d.host.numberless = Numberless::Hold;
        }
        Next::Done(r.map(|blocks| {
            let codes = blocks.last().map(codes_in_list_order).unwrap_or_default();
            let accepted = blocks.iter().any(|b| b.status_byte(4) == Some(token.code));
            DclDone::SelfTest(SelfTest { codes, blocks: blocks.len(), accepted, finished: self.finished, numberless_frames: d.host.numberless_frames - self.numberless_before })
        }))
    }

    /// The error a block wait ended with ([`Dcl::wait_block`]); the queued plans are dropped.
    fn block_failed(d: &mut Dcl, w: &Wait) -> DclError {
        d.host.plans.clear();
        match *w {
            Wait::Block { restarted: true, .. } => DclError::ModuleRestarted,
            Wait::Block { paused: true, .. } => DclError::Paused,
            _ => DclError::Timeout("CART blocks"),
        }
    }

    fn complete(&mut self, ok: bool, d: &mut Dcl, cpu: &mut Cpu, caller: &mut dyn FnMut(Ask<'_>) -> bool) -> Next {
        let wait = self.wait.take().expect("waiting");
        let stage = std::mem::replace(&mut self.stage, Stage::Finished);
        match stage {
            Stage::UartOut { seen } => {
                if !ok {
                    return Next::Done(Err(DclError::Timeout("the UART message to go out")));
                }
                let DclRequest::Uart { listen, .. } = self.req else { unreachable!() };
                Next::Wait(Stage::UartListen { seen }, Wait::Until { end: cpu.states + listen })
            }
            Stage::UartListen { seen } => Next::Done(Ok(DclDone::Uart(d.host.uart_rx[seen..].to_vec()))),
            Stage::EchoOut { n, seen } => {
                if !ok {
                    return self.handshake_end(Err(DclError::Timeout("the UART message to go out")));
                }
                let end = cpu.states + second(cpu);
                Next::Wait(Stage::EchoReply { n, seen }, Wait::UartReply { seen, end })
            }
            Stage::EchoReply { n, seen } => {
                if ok {
                    let b = d.host.uart_rx[seen].1;
                    if let DclRequest::Handshake { .. } = self.req {
                        self.echo = Some(b);
                        return match Self::go_cart(cpu) {
                            Next::Done(Err(e)) => self.handshake_end(Err(e)),
                            n => n,
                        };
                    }
                    return Next::Done(Ok(DclDone::Echo(b)));
                }
                if n < 2 {
                    return Self::echo_try(d, cpu, n + 1);
                }
                self.handshake_end(Err(DclError::Timeout("the Echo Module ID reply")))
            }
            Stage::CartOut => {
                if !ok {
                    return self.handshake_end(Err(DclError::Timeout("the UART message to go out")));
                }
                match Self::detect(d, cpu) {
                    Next::Done(Err(e)) => self.handshake_end(Err(e)),
                    n => n,
                }
            }
            Stage::Rate { rates, i } => {
                let Wait::Rate { found, .. } = wait else { unreachable!() };
                if !found {
                    return match Self::rate(d, cpu, rates, i + 1) {
                        Next::Done(Err(e)) => self.handshake_end(Err(e)),
                        n => n,
                    };
                }
                let b = rates[i];
                match self.req {
                    DclRequest::DetectBaud => Next::Done(Ok(DclDone::Baud(b))),
                    DclRequest::GoCart => {
                        d.row_limit = if b == 19200 { 13 } else { 6 };
                        Next::Done(Ok(DclDone::Baud(b)))
                    }
                    DclRequest::Handshake { row_limit } => {
                        d.row_limit = row_limit.unwrap_or(if b == 19200 { 13 } else { 6 });
                        Next::Done(Ok(DclDone::Handshake { echo: self.echo, baud: Some(b), error: None }))
                    }
                    _ => unreachable!(),
                }
            }
            Stage::Blocks { ids } => {
                if let DclRequest::SetBaud(_) = self.req {
                    d.host.expect_baud = None;
                }
                let last = *ids.last().expect("at least one");
                if d.host.block_of_plan(last).is_none() {
                    return Next::Done(Err(Self::block_failed(d, &wait)));
                }
                let blocks: Vec<BlockRec> = ids.iter().map(|&n| d.host.block_of_plan(n).cloned().expect("completed")).collect();
                self.blocks_done(d, cpu, blocks)
            }
            Stage::Confirm { want, set, ids } => {
                let last = *ids.last().expect("two");
                if d.host.block_of_plan(last).is_none() {
                    return Next::Done(Err(Self::block_failed(d, &wait)));
                }
                let mut b: Vec<BlockRec> = ids.iter().map(|&n| d.host.block_of_plan(n).cloned().expect("completed")).collect();
                let run = b.pop().expect("two");
                let sent = b.pop().expect("two");
                Next::Done(Ok(DclDone::BaudChange(BaudChange { baud: want, set, confirm: CommandReply { sent, run } })))
            }
            Stage::Continuous { mut ids, queued, mut out, mark } => {
                let next = *ids.front().expect("waiting on it");
                if d.host.block_of_plan(next).is_none() {
                    let e = Self::block_failed(d, &wait);
                    return self.end_continuous(d, Err(e));
                }
                ids.pop_front();
                let b = d.host.block_of_plan(next).cloned().expect("completed");
                let stop = match &self.req {
                    DclRequest::SelfTest { ready, .. } => {
                        let c = codes_in_list_order(&b);
                        self.finished = !c.is_empty() && c == self.last && ready.holds(cpu, &c, caller);
                        self.last = c;
                        self.finished
                    }
                    _ => caller(Ask::Stop(&b, cpu)),
                };
                out.push(b);
                if stop {
                    d.host.plans.clear();
                    return self.end_continuous(d, Ok(out));
                }
                self.continue_blocks(d, cpu, ids, queued, out, mark)
            }
            Stage::Start | Stage::Finished => unreachable!("no wait in this stage"),
        }
    }

    /// A handshake stage failed: the handshake reports how far it got; the single requests
    /// fail.
    fn handshake_end(&self, r: Result<DclDone, DclError>) -> Next {
        match (&self.req, r) {
            (DclRequest::Handshake { .. }, Err(e)) => Next::Done(Ok(DclDone::Handshake { echo: self.echo, baud: None, error: Some(e) })),
            (_, r) => Next::Done(r),
        }
    }

    fn blocks_done(&mut self, d: &mut Dcl, cpu: &mut Cpu, mut blocks: Vec<BlockRec>) -> Next {
        let r = match &self.req {
            DclRequest::Blocks(_) => DclDone::Blocks(blocks),
            DclRequest::Command(..) => {
                let run = blocks.pop().expect("two");
                let sent = blocks.pop().expect("two");
                DclDone::Command(CommandReply { sent, run })
            }
            DclRequest::SetBaud(bits) => {
                let want = 2400 << (bits & 3);
                let run = blocks.pop().expect("two");
                let sent = blocks.pop().expect("two");
                let numbered: Vec<&FrameRec> = run.frames.iter().filter(|f| f.id.is_some_and(|id| id >= 1)).collect();
                if numbered.len() < 15 || !numbered.iter().all(|f| f.baud == want) {
                    return Next::Done(Err(DclError::BaudNotChanged { want }));
                }
                let set = CommandReply { sent, run };
                return match Self::blocks(d, cpu, vec![Plan::command(cmd::STATUS, 0); 2]) {
                    Ok((ids, w)) => Next::Wait(Stage::Confirm { want, set, ids }, w),
                    Err(e) => Next::Done(Err(e)),
                };
            }
            DclRequest::PidValues(rows) => DclDone::Pids(pid_values(rows, &blocks[2])),
            DclRequest::PidMap(width) => DclDone::PidMap(pid_map(d.check_width(*width).unwrap_or(1), &blocks[1])),
            DclRequest::Faults => DclDone::Codes(codes_in(&blocks[3])),
            _ => unreachable!("not a block request"),
        };
        Next::Done(Ok(r))
    }
}

/// The values in the block that ran command 21 under the map `rows` ([`Dcl::read_pid_values`]).
pub fn pid_values(rows: &[Vec<u8>], b: &BlockRec) -> Vec<PidValue> {
    let mut out = Vec::new();
    for f in &b.frames {
        let Some(id) = f.id else { continue };
        let row = &rows[id as usize % rows.len()];
        for (s, sl) in f.slots.iter().enumerate().skip(2) {
            let Slot::Ecu(w) = *sl else { continue };
            let Some(&pid) = row.get(s - 2) else { continue };
            if parity_ok(w) {
                out.push(PidValue { frame: id, slot: s as u8, pid, value: value12(w), at: f.at });
            }
        }
    }
    out
}

/// The map entries in the block that ran command 23 ([`Dcl::read_pid_map`]).
pub fn pid_map(width: usize, b: &BlockRec) -> PidMap {
    b.frames
        .iter()
        .filter_map(|f| {
            let entries = (2..2 + width).map(|s| f.ecu(s).filter(|&w| parity_ok(w)).map(|w| MapEntry { pid: w as u8, marker: (value12(w) >> 8) as u8 })).collect();
            Some((f.id?, entries))
        })
        .collect()
}

impl Dcl {
    /// Service the host from a bare CPU.
    pub(crate) fn service_cpu(&mut self, cpu: &mut Cpu) {
        if let Some(c) = cpu.bus.cart_mut() {
            self.host.service(c);
        }
    }

    /// Runs `req` to its end over `m`: the request's entry, then the host serviced and the
    /// task polled before every step, as every blocking method does.
    pub fn block_on<M: Machine + ?Sized>(&mut self, m: &mut M, req: DclRequest, caller: &mut dyn FnMut(Ask<'_>) -> bool) -> Result<DclDone, DclError> {
        let mut t = DclTask::new(req);
        if let Some(r) = t.start(self, m.cpu()) {
            return r;
        }
        loop {
            self.service(m);
            if let Some(r) = t.poll(self, m.cpu(), caller) {
                return r;
            }
            m.step_one();
        }
    }

    /// [`Dcl::block_on`] for a request that asks nothing.
    pub fn run_request<M: Machine + ?Sized>(&mut self, m: &mut M, req: DclRequest) -> Result<DclDone, DclError> {
        self.block_on(m, req, &mut |_| false)
    }
}
