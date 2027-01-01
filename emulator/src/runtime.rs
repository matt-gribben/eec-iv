//! The runtime every front end shares: the machine, its plant and everything that runs with it
//! ([`Runtime`]), the one stepping loop ([`Runtime::advance`]), the output and STO harvest, the
//! power-on housekeeping and the harness inputs. The session (`session.rs`) answers commands over
//! it and the desktop UI drives it frame by frame, so the two cannot drift apart
//! (`docs/code-quality-findings.md` Part 1 issue 2; EEC-V build plan V2-0b).

use std::collections::VecDeque;

use crate::cpu::{Cpu, Event};
use crate::dcl::{Dcl, DclDone, DclError, DclRequest, DclTask};
use crate::engine::EngineSim;
use crate::harness::{BenchPlant, InputModel};
use crate::ledger::Pin;
use crate::periph::{HsoEvent, PortChange};
use crate::phase::{PhaseProfile, PhaseTracker, Sampler};
use crate::power::{self, KeyPosition, ModulePower, PowerEdge};
use crate::session::{default_pips_per_rev, PlantKind};
use crate::sto;
use crate::tables::TableCursor;

/// LSO changes and HSO commands kept for `outputs`, each (the newest are kept). A9L's software
/// PWM changes the LSO port about 1,300 times per emulated second; a held engine at 2000 RPM
/// fires about 1,300 HSO commands per second.
pub const MAX_OUTPUT_HISTORY: usize = 16_384;
/// The LSO log is moved into the STO record at least this often (instructions), so it never
/// fills (it records ~1,300 software-PWM changes per emulated second on A9L).
pub const HARVEST_EVERY: u64 = 1_000_000;

/// Half period, in machine states, of a square wave of `hz` (0 = off), at `sps` states per second.
pub fn wave_half_period(hz: f64, sps: u64) -> u64 {
    if hz.is_nan() || hz <= 0.0 {
        return 0;
    }
    (sps as f64 / hz / 2.0).round().max(1.0) as u64
}

/// The model run before every instruction. Concrete, so commands can reach the engine controls.
#[derive(Clone)]
pub enum Plant {
    None,
    Bench(BenchPlant),
    Engine(Box<EngineSim>),
}

impl Plant {
    /// The external converter is distinct from the on-chip A/D. The bench sets
    /// initial values but does not continuously drive converter channels.
    pub fn owned_ext(&self) -> u32 {
        let Plant::Engine(e) = self else { return 0 };
        // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
        let p = e.cfg.ledger.engine();
        p.inputs.held.iter().chain(&p.inputs.held_running).fold(p.driven_ext, |mask, &(pin, _)| match pin {
            Pin::Ext(n) => mask | (1 << n),
            _ => mask,
        })
    }

    pub fn kind(&self) -> PlantKind {
        match self {
            Plant::None => PlantKind::None,
            Plant::Bench(_) => PlantKind::Bench,
            Plant::Engine(_) => PlantKind::Engine,
        }
    }

    /// HSI pins the plant drives, including the bench's BP generator (which the session runs
    /// for the bench, see [`apply_inputs`]).
    pub fn driven_hsi(&self) -> u8 {
        match self {
            Plant::Bench(b) => self.owned_hsi() | b.profile().bp.map_or(0, |bp| 1 << bp.hsi),
            _ => self.owned_hsi(),
        }
    }

    /// External input ports (`Bus::input_ports`) the plant sets: the bench profile's fuel-pump
    /// monitor port (the engine simulator includes the bench model). They must go when the plant
    /// does, or the strategy keeps reading the plant's last value.
    pub fn owned_ports(&self) -> Vec<u16> {
        match self {
            Plant::None => Vec::new(),
            Plant::Bench(b) => b.profile().fpm.as_ref().and_then(|f| f.port()).copied().into_iter().collect(),
            // The engine's held port bits too (`[plant.inputs] held`, `held_running`: V4g).
            Plant::Engine(e) => {
                // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
                let inp = &e.cfg.ledger.engine().inputs;
                let held = inp.held.iter().chain(&inp.held_running).filter_map(|(p, _)| match p {
                    crate::ledger::Pin::PortIn { addr, .. } => Some(*addr),
                    _ => None,
                });
                e.cfg.ledger.bench().fpm.as_ref().and_then(|f| f.port()).copied().into_iter().chain(held).collect()
            }
        }
    }
}

/// The plant as the run slot and the key's apply point see it: each call goes to the bench or
/// the engine; with no plant the defaults apply (no battery, nothing to crank).
impl InputModel for Plant {
    #[inline]
    fn update(&mut self, cpu: &mut Cpu) {
        match self {
            Plant::None => {}
            Plant::Bench(b) => b.update(cpu),
            Plant::Engine(e) => e.update(cpu),
        }
    }

    fn owned_ad(&self) -> u16 {
        match self {
            Plant::None => 0,
            Plant::Bench(b) => b.owned_ad(),
            Plant::Engine(e) => e.owned_ad(),
        }
    }

    fn owned_hsi(&self) -> u8 {
        match self {
            Plant::None => 0,
            Plant::Bench(b) => b.owned_hsi(),
            Plant::Engine(e) => e.owned_hsi(),
        }
    }

    fn set_supply(&mut self, supply: power::Supply) {
        match self {
            Plant::None => {}
            Plant::Bench(b) => b.set_supply(supply),
            Plant::Engine(e) => e.set_supply(supply),
        }
    }

    #[inline]
    fn vpwr(&self) -> Option<f64> {
        match self {
            Plant::None => None,
            Plant::Bench(b) => b.vpwr(),
            Plant::Engine(e) => e.vpwr(),
        }
    }

    #[inline]
    fn running(&self) -> bool {
        match self {
            Plant::None => false,
            Plant::Bench(b) => b.running(),
            Plant::Engine(e) => e.running(),
        }
    }

    fn can_crank(&self) -> bool {
        match self {
            Plant::None => false,
            Plant::Bench(b) => b.can_crank(),
            Plant::Engine(e) => e.can_crank(),
        }
    }

    fn power_on(&mut self, cpu: &mut Cpu) {
        match self {
            Plant::None => {}
            Plant::Bench(b) => b.power_on(cpu),
            Plant::Engine(e) => e.power_on(cpu),
        }
    }

    #[inline]
    fn engine(&self) -> Option<&EngineSim> {
        match self {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }
}

/// Harness inputs. They outlive the machine: a reset or key cycle re-applies them.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// A/D counts per channel (0-1023). Channels the plant drives ignore their entry.
    pub ad: [u16; 16],
    /// External converter words. None leaves the channel at the board or bench default.
    pub ext: [Option<u16>; crate::bus65::CONVERTER_CHANNELS],
    /// HSI pin levels (bit n = HSIn, 1 = high). Pins a generator or the plant drives ignore it.
    pub hsi: u8,
    /// Frequency per HSI pin, Hz; 0 = off. Pin 0 is PIP (`set_pip_rpm`).
    pub wave_hz: [f64; 8],
    /// Explicit (high, low) machine-state widths, instead of a square wave from Hz.
    pub pulse_states: [Option<(u32, u32)>; 8],
    /// PIP pulses per revolution the last `set_pip_rpm` used (to show the PIP wave as RPM).
    pub pips_per_rev: u8,
    /// A/D channels the user set (`set_ad`), and whether the user set the HSI pins (`set_hsi`):
    /// `dcl_attach` leaves those inputs as they are.
    pub ad_set: u16,
    pub hsi_set: bool,
    /// An A/D channel held at fixed counts (an STI grounded on an A/D line), over the plant.
    pub ad_hold: Option<(u8, u16)>,
    /// STI is grounded (on its HSI pin, `hsi`, or its A/D line, `ad_hold`): what a front end's
    /// STI switch shows, whoever grounded it.
    pub sti_grounded: bool,
}

impl Default for Inputs {
    fn default() -> Inputs {
        // The power-on values of `Periph` (A/D mid-scale, every pin high).
        Inputs { ad: [0x200; 16], ext: [None; crate::bus65::CONVERTER_CHANNELS], hsi: 0xFF, wave_hz: [0.0; 8], pulse_states: [None; 8], pips_per_rev: default_pips_per_rev(), ad_set: 0, hsi_set: false, ad_hold: None, sti_grounded: false }
    }
}

/// The module's recent outputs, moved out of the core's logs at every harvest.
#[derive(Clone, Debug, Default)]
pub struct OutputHistory {
    /// LSO port changes (every bit), newest last.
    pub lso: VecDeque<PortChange>,
    /// HSO commands as they fired, newest last.
    pub hso: VecDeque<HsoEvent>,
    /// Totals since the last load, reset or key cycle (including those no longer kept).
    pub lso_total: u64,
    pub hso_total: u64,
    /// Core HSO counter at the last harvest, to count commands the core log could not hold.
    pub hso_fired_seen: u64,
    pub hso_lost: u64,
}

impl OutputHistory {
    pub fn after_power(hso_fired: u64) -> OutputHistory {
        OutputHistory { hso_fired_seen: hso_fired, ..OutputHistory::default() }
    }
}

pub fn push_bounded<T>(q: &mut VecDeque<T>, v: T) {
    if q.len() >= MAX_OUTPUT_HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

/// One calibration edit: the bytes at `addr` (in its bank, EEC-V T1) were `old` and became `new`.
/// Edits with the same `group` were one action (a `set_cal` of many cells) and undo together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalEdit {
    pub addr: crate::addr::Addr,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
    pub group: u32,
}

/// The STO line's edges, moved out of the core's LSO or HSO log after every run.
#[derive(Clone, Debug, Default)]
pub struct StoTrack {
    pub edges: Vec<PortChange>,
    pub level: bool,
    /// Where the core log overflowed inside one harvest interval (should not happen).
    pub gap: Option<u64>,
}

/// The machine and everything that runs with it, for every front end: the CPU, the plant, the
/// table cursor, the harness inputs, the STO record, the output history, the calibration edits,
/// the DCL link, the key and the module's power, and the start-phase history. Everything a
/// session's snapshot holds.
#[derive(Clone)]
pub struct Runtime {
    pub cpu: Cpu,
    pub plant: Plant,
    /// Optional cylinder-air model. Does not claim or drive any input pins.
    pub charge: Option<Box<crate::charge::ChargePlant>>,
    pub cursor: TableCursor,
    pub inputs: Inputs,
    pub sto: StoTrack,
    pub outputs: OutputHistory,
    pub edits: Vec<CalEdit>,
    /// The DCL link, while attached (`dcl_attach`).
    pub link: Option<DclLink>,
    /// The ignition key and the module's power (with the run anchor, `ModulePower::run_end`).
    pub power: ModulePower,
    /// The start-phase history, sampled as the machine runs.
    pub phase: PhaseTracker,
    /// Times the module's records restarted ([`after_power`]: a load, reset, key cycle or
    /// power-on edge), so a front end can restart its own (its trace, its lamps).
    pub power_ons: u64,
    /// Bytes the host patched into the ROM for a PATS route (c): not edits, so an export, a hash
    /// or an identity never sees them ([`HostPatch`]).
    pub host_patches: Vec<HostPatch>,
    /// PATS route (b): the RAM the host holds at the strategy's "PATS OK" state, rewritten after
    /// every instruction while the module is powered (the strategy's own writes are undone at
    /// once).
    pub pats_hold: Vec<crate::ledger::PatsTarget>,
    /// A scan tool's reader on the SCP bus, polled after every slot ([`crate::scan_scp`]).
    pub scp_reader: Option<crate::scan_scp::ScpReader>,
    /// Wire faults on the module's inputs (faults plan F1), in session states; installed into
    /// the machine by [`install_faults`].
    pub faults: crate::faults::FaultSet,
    /// The states every machine before this one ran (a reset builds a new machine whose states
    /// start again): session states = `clock_base` + the machine's.
    pub clock_base: u64,
}

impl Runtime {
    /// Session states now: the states since the image loaded, through resets.
    pub fn session_states(&self) -> u64 {
        self.clock_base + self.cpu.bus.periph.states
    }
}

/// Compiles the session's faults onto the machine's read points: the A/D's and, on an 8065 with
/// the expander, the external converter's.
pub fn install_faults(st: &mut Runtime) {
    let (ad, ext) = st.faults.compile(st.clock_base);
    st.cpu.bus.periph.ad_faults = ad;
    if let Some(x) = st.cpu.bus.x65.as_deref_mut() {
        x.ext_faults = ext;
    }
}

/// A ROM byte the host patched for a PATS route: its place, the byte under it and the byte laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostPatch {
    pub at: crate::addr::Addr,
    pub old: u8,
    pub new: u8,
}

/// Writes route (b)'s held RAM ([`Runtime::pats_hold`]).
pub fn hold_pats(cpu: &mut Cpu, hold: &[crate::ledger::PatsTarget]) {
    use crate::ledger::PatsTarget;
    let mem = &mut cpu.bus.mem;
    for t in hold {
        match *t {
            PatsTarget::Bit { addr, bit, set } => {
                let b = &mut mem[addr as usize];
                *b = if set { *b | 1 << bit } else { *b & !(1 << bit) };
            }
            PatsTarget::Byte { addr, v } => mem[addr as usize] = v,
            PatsTarget::Word { addr, v } => mem[addr as usize..addr as usize + 2].copy_from_slice(&v.to_le_bytes()),
        }
    }
}

/// The DCL link: the CART's page and the host at the other end of its wire (the host keeps its
/// record of the frames, so snapshots and replays carry it).
#[derive(Clone)]
pub struct DclLink {
    pub page: u16,
    pub row_limit: usize,
    pub client: Dcl,
    /// The exchange under way: polled after every slot of [`Runtime::advance_with`], so it runs
    /// in slices of any size as the module runs ([`crate::dcl::DclTask`]).
    pub task: Option<DclTask>,
    /// The result of the last exchange, until it is taken.
    pub done: Option<Result<DclDone, DclError>>,
    /// The exchange starts again each time it ends well (a scan tool's repeating live list),
    /// keeping its last result in `latest`.
    pub repeat: bool,
    pub latest: Option<DclDone>,
}

impl DclLink {
    /// A host that has seen nothing yet, storing the profile's PID row size.
    pub fn fresh_client(&self) -> Dcl {
        Dcl { row_limit: self.row_limit, ..Dcl::new() }
    }

    /// Starts `req` in place of anything under way, `repeat`ing it or not: the one way an exchange
    /// starts, so no earlier request's repeat or result carries over. Returns the result when the
    /// request ends at once (it is also kept in `done`); otherwise the task runs with the machine.
    pub fn begin(&mut self, cpu: &mut Cpu, req: DclRequest, repeat: bool) -> Option<Result<DclDone, DclError>> {
        self.stop_task();
        self.repeat = repeat;
        let r = self.start(cpu, req);
        if let Some(r) = &r {
            self.done = Some(r.clone());
        }
        r
    }

    /// Ends the exchange under way, if any: its plans dropped, no repeat, no result.
    pub fn stop_task(&mut self) {
        if self.task.take().is_some() {
            self.client.host.drop_plans();
        }
        self.repeat = false;
        self.done = None;
        self.latest = None;
    }

    /// Starts `req` (its entry, the host serviced, its first test), as [`Dcl::block_on`] does
    /// before its first step. Returns the result when the request ends at once; otherwise the
    /// task runs with the machine.
    fn start(&mut self, cpu: &mut Cpu, req: DclRequest) -> Option<Result<DclDone, DclError>> {
        self.done = None;
        let mut t = DclTask::new(req);
        if let Some(r) = t.start(&mut self.client, cpu) {
            return Some(r);
        }
        if let Some(r) = self.poll_task(cpu, &mut t) {
            return Some(r);
        }
        self.task = Some(t);
        None
    }

    /// The host serviced, then the task's test.
    fn poll_task(&mut self, cpu: &mut Cpu, t: &mut DclTask) -> Option<Result<DclDone, DclError>> {
        if let Some(c) = cpu.bus.cart_mut() {
            self.client.host.service(c);
        }
        t.poll(&mut self.client, cpu, &mut |_| false)
    }

    /// After a slot: polls the task under way, keeping its result once it ends (and, repeating,
    /// starting it again at once, as a tool asking round and round).
    pub fn after_slot(&mut self, cpu: &mut Cpu) {
        let Some(mut t) = self.task.take() else { return };
        match self.poll_task(cpu, &mut t) {
            Some(Ok(d)) if self.repeat => {
                self.latest = Some(d);
                if let Some(r) = self.start(cpu, t.request().clone()) {
                    self.done = Some(r);
                }
            }
            Some(r) => self.done = Some(r),
            None => self.task = Some(t),
        }
    }
}

/// What a stretch of running did.
#[derive(Clone, Copy, Debug, Default)]
pub struct RunTotals {
    pub instructions: u64,
    pub states: u64,
    pub illegal: u64,
    pub watchdog_resets: u64,
    pub first_illegal: Option<(u16, u8)>,
    /// An instruction-bounded run stopped because the module lost power.
    pub stopped_unpowered: bool,
    /// The hook stopped the run ([`StepHook::before`] or [`StepHook::event`]).
    pub hook_stopped: bool,
    /// The hook's deadline passed ([`StepHook::out_of_time`]).
    pub out_of_time: bool,
}

/// When [`Runtime::advance`] stops.
#[derive(Clone, Copy, Debug, Default)]
pub struct RunLimit {
    /// At this machine state.
    pub end: Option<u64>,
    /// After this many executed instructions; also at a power-off edge (unpowered slots run no
    /// instructions, so the run would never end).
    pub max: Option<u64>,
    /// Once the key is no longer in START (it sprang back).
    pub key_back: bool,
    /// Once no DCL exchange is under way ([`DclLink::task`]).
    pub task_done: bool,
}

/// Slots between two polls of [`StepHook::out_of_time`].
pub const CHECK_EVERY: u32 = 2048;

/// What a front end adds to the one stepping loop ([`Runtime::advance_with`]): the debugger's
/// breakpoints, its trace and its stops, and a wall-clock deadline. Every method has a default
/// that does nothing, so a host with no debugger ([`NoHook`]) runs the loop exactly as before.
pub trait StepHook {
    /// Before a slot: `on` is the module's power, `cpu.pc` the next instruction, `n` the
    /// instructions this run has executed. True stops the run before the slot.
    #[inline]
    fn before(&mut self, _cpu: &Cpu, _on: bool, _n: u64) -> bool {
        false
    }
    /// Just before an instruction executes (after the table cursor has seen it).
    #[inline]
    fn exec(&mut self, _cpu: &Cpu) {}
    /// After an instruction, with what it did (`pc`: where it started) and the machine after it
    /// (the debugger collects its watch hits there). True stops the run once the slot's power
    /// edge is handled.
    #[inline]
    fn event(&mut self, _cpu: &mut Cpu, _event: &Event, _pc: u16) -> bool {
        false
    }
    /// The module powered up inside the run (its housekeeping is done: [`after_power`], then
    /// the plant's [`InputModel::power_on`]).
    #[inline]
    fn powered_up(&mut self, _cpu: &Cpu) {}
    /// Polled every [`CHECK_EVERY`] slots: true stops the run (a frame's wall-clock deadline).
    #[inline]
    fn out_of_time(&mut self) -> bool {
        false
    }
}

/// The hook of a host with no debugger.
pub struct NoHook;

impl StepHook for NoHook {}

impl Runtime {
    /// [`Runtime::advance_with`] with no hook: the session's run.
    pub fn advance(&mut self, sto_line: Option<Pin>, profile: Option<&PhaseProfile>, limit: RunLimit) -> RunTotals {
        self.advance_with(sto_line, profile, limit, &mut NoHook)
    }

    /// The one stepping loop every front end runs: slot by slot ([`power::slot`]: the plant, the
    /// key and the module's power, then the table cursor and the instruction, or unpowered time,
    /// then the phase sample), harvesting the outputs at least every [`HARVEST_EVERY`]
    /// instructions and at the end, until `limit` says stop or `hook` does. `sto_line` is the
    /// self-test profile's STO line and `profile` the phase profile.
    pub fn advance_with<H: StepHook>(&mut self, sto_line: Option<Pin>, profile: Option<&PhaseProfile>, limit: RunLimit, hook: &mut H) -> RunTotals {
        let st = self;
        let start = st.cpu.states;
        let mut t = RunTotals::default();
        let mut since_harvest = 0u64;
        let mut since_check = 0u32;
        loop {
            if limit.end.is_some_and(|e| st.cpu.states >= e)
                || limit.max.is_some_and(|m| t.instructions >= m)
                || limit.key_back && st.power.key() != KeyPosition::Start
                || limit.task_done && st.link.as_ref().is_none_or(|l| l.task.is_none())
            {
                break;
            }
            if hook.before(&st.cpu, st.power.module_on(), t.instructions) {
                t.hook_stopped = true;
                break;
            }
            let pc = st.cpu.pc;
            // The same order as harness::run_seconds (and the UI): the plant, then the cursor
            // (read-only), then the instruction.
            let slot = {
                let mut sampler = Sampler { tracker: &mut st.phase, profile };
                let (cursor, hook) = (&mut st.cursor, &mut *hook);
                power::slot(&mut st.cpu, &mut st.plant, &mut st.power, Some(&mut sampler), |cpu| {
                    cursor.observe(cpu);
                    hook.exec(cpu);
                    let Some(p) = st.charge.as_mut() else { return cpu.step() };
                    use crate::charge::Publication;
                    let mut published = false;
                    let event = match p.observation_at(cpu) {
                        Some(site) if cpu.bus.x65.is_some() => cpu.step_8065(Some(&mut |at| {
                            match site {
                                Publication::Fill => {
                                    p.published(at);
                                    published = true;
                                }
                                Publication::Speed { writer, next_pc } => p.speed_written(at, writer, next_pc),
                                Publication::Source(index) => p.source_written(at, index),
                                Publication::ReadCopy => p.copy_read(at),
                                Publication::StoreCopy => p.copy_written(at),
                            }
                        })),
                        _ => cpu.step(),
                    };
                    // Pin changes still occur at the normal slot boundary,
                    // never midway through an instruction or vector entry.
                    if event == Event::WatchdogReset { p.restart(); }
                    else if published || p.feedback_due(cpu.states) { p.drive_feedback(cpu); }
                    event
                })
            };
            if !st.pats_hold.is_empty() && st.power.module_on() {
                hold_pats(&mut st.cpu, &st.pats_hold);
            }
            let mut stop = false;
            if let Some(event) = slot.event {
                match event {
                    Event::Illegal { addr, op } => {
                        t.illegal += 1;
                        t.first_illegal.get_or_insert((addr, op));
                    }
                    Event::WatchdogReset => {
                        t.watchdog_resets += 1;
                        if st.feedback_pins() != 0 {
                            st.release_feedback();
                            apply_inputs(st);
                        }
                    }
                    _ => {}
                }
                // An attached DCL host follows the wire while the module runs (and drains the CART).
                if let (Some(l), Some(c)) = (st.link.as_mut(), st.cpu.bus.cart_mut()) {
                    l.client.host.service(c);
                }
                t.instructions += 1;
                since_harvest += 1;
                if since_harvest >= HARVEST_EVERY {
                    since_harvest = 0;
                    harvest(st, sto_line);
                }
                stop = hook.event(&mut st.cpu, &event, pc);
            }
            match slot.edge {
                Some(PowerEdge::On) => {
                    after_power(st);
                    st.plant.power_on(&mut st.cpu);
                    hook.powered_up(&st.cpu);
                }
                Some(PowerEdge::Off(_)) => {
                    st.stop_feedback();
                    if limit.max.is_some() {
                        t.stopped_unpowered = true;
                        break;
                    }
                }
                _ => {}
            }
            // The DCL exchange under way, after the slot as the blocking client tests it.
            if let Some(l) = st.link.as_mut() {
                l.after_slot(&mut st.cpu);
            }
            // The SCP reader under way, the same.
            if let Some(r) = st.scp_reader.as_mut() {
                if let Some(c) = st.cpu.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut()) {
                    r.poll(c);
                }
            }
            if stop {
                t.hook_stopped = true;
                break;
            }
            since_check += 1;
            if since_check >= CHECK_EVERY {
                since_check = 0;
                if hook.out_of_time() {
                    t.out_of_time = true;
                    break;
                }
            }
        }
        harvest(st, sto_line);
        // Between charge writes the input is constant. Resolve overdue
        // crank edges also on debugger stops and runs with no new store.
        if let Some(p) = st.charge.as_mut() {
            p.advance_shaft(st.cpu.states);
        }
        t.states = st.cpu.states - start;
        t
    }
}

/// After a load, reset or key cycle: the STO record, the output history and the lookups
/// restart, inputs re-apply.
pub fn after_power(st: &mut Runtime) {
    st.power_ons += 1;
    st.release_feedback();
    if let Some(p) = st.charge.as_mut() {
        p.restart();
    }
    let p = &mut st.cpu.bus.periph;
    p.clear_lso_log();
    p.hso_log.clear();
    st.outputs = OutputHistory::after_power(p.hso_fired);
    st.sto = StoTrack::default();
    st.cursor.clear();
    // The DCL host starts again with the module: it drops what the CART queued before, and a
    // tool's exchange under way ends (the module it was talking to restarted).
    if let Some(l) = &mut st.link {
        if let Some(c) = st.cpu.bus.cart_mut() {
            c.host_take_events();
        }
        l.stop_task();
        l.client = l.fresh_client();
    }
    st.scp_reader = None;
    apply_inputs(st);
}


impl Runtime {
    pub(crate) fn feedback_pins(&self) -> u8 {
        self.charge.as_ref().map_or(0, |p| p.feedback_pins())
    }

    pub(crate) fn release_feedback(&mut self) {
        if let Some(p) = &mut self.charge { p.release(&mut self.cpu); }
    }

    pub(crate) fn stop_feedback(&mut self) {
        let mask = self.feedback_pins();
        if mask == 0 { return }
        self.release_feedback();
        for pin in 0..8 {
            if mask & (1 << pin) != 0 { self.cpu.bus.periph.set_hsi_square_wave(pin, 0); }
        }
        if let Some(p) = &mut self.charge { p.restart(); }
    }
}

/// Pins driven by a wave generator or by the plant (their level entries do nothing).
pub fn generator_pins(st: &Runtime) -> u8 {
    let p = &st.cpu.bus.periph;
    (0..8u8).filter(|&pin| p.hsi_square_wave(pin) != 0).fold(st.plant.owned_hsi() | st.feedback_pins(), |m, pin| m | 1 << pin)
}

/// Pushes the inputs into the machine, as the UI does: A/D values on channels the plant does not
/// drive, the waves (PIP and any other pin, and the bench's BP; retuned only when their
/// timing changes), and the pin levels on pins no generator drives. The bench's IDM heartbeat and
/// rest-low lines are its own (`BenchPlant::owned_hsi`), so they are left to it. With unchanged
/// inputs it changes nothing.
pub fn apply_inputs(st: &mut Runtime) {
    if st.cpu.bus.x65.is_some() {
        let owned = st.plant.owned_ext();
        for (ch, &setting) in st.inputs.ext.iter().enumerate() {
            if let Some(word) = setting.filter(|_| owned >> ch & 1 == 0) {
                crate::ledger::AnalogIn::Ext(ch).put(&mut st.cpu, word);
            }
        }
    }
    let owned_ad = st.plant.owned_ad();
    let owned_hsi = st.plant.owned_hsi() | st.feedback_pins();
    let mut want_half = [0u64; 8];
    let mut pulses = st.inputs.pulse_states;
    for (half, &hz) in want_half.iter_mut().zip(&st.inputs.wave_hz) {
        *half = wave_half_period(hz, st.cpu.states_per_second());
    }
    if let Some(bp) = match &st.plant {
        Plant::Bench(b) => b.profile().bp,
        _ => None,
    } {
        want_half[bp.hsi as usize] = bp.half_period_states;
        pulses[bp.hsi as usize] = None;
    }
    let p = &mut st.cpu.bus.periph;
    p.ad_hold = st.inputs.ad_hold;
    for (ch, (input, &v)) in p.ad_inputs.iter_mut().zip(&st.inputs.ad).enumerate() {
        if owned_ad >> ch & 1 == 0 {
            *input = v;
        }
    }
    for pin in 0..8u8 {
        if owned_hsi >> pin & 1 == 1 {
            continue; // the plant runs this pin
        }
        let i = pin as usize;
        if let Some((high, low)) = pulses[i] {
            let stored_low = if high == low { 0 } else { u64::from(low) };
            if p.hsi_square_wave(pin) != u64::from(high) || p.hsi_pulse_low(pin) != stored_low {
                p.set_hsi_pulse_wave(pin, high.into(), low.into());
            }
            continue;
        }
        let half = want_half[i];
        if p.hsi_square_wave(pin) != half || p.hsi_pulse_low(pin) != 0 {
            p.retune_hsi_square_wave(pin, half);
        }
    }
    let gen = generator_pins(st);
    let p = &mut st.cpu.bus.periph;
    let cur = p.hsi_pins();
    p.set_hsi_pins((cur & gen) | (st.inputs.hsi & !gen));
}

/// Moves the core's LSO and HSO logs into the output history and the STO line's edges (from the
/// self-test profile: an LSO bit, or an HSO channel's commands) into the STO record, then
/// empties both core logs. Runs at least every [`HARVEST_EVERY`] instructions, so neither core
/// log fills (the LSO log holds 100,000 changes, the HSO log 10,000 commands). If the HSO log did
/// fill (`hso_lost` grew), an HSO line's record stops at its last logged command.
// Gate: CONSUMERS[self_test] "session STO harvest" (no STO record without a self-test profile).
pub fn harvest(st: &mut Runtime, sto: Option<Pin>) {
    let p = &mut st.cpu.bus.periph;
    let out = &mut st.outputs;
    for ch in &p.lso_log {
        push_bounded(&mut out.lso, *ch);
    }
    out.lso_total += p.lso_log.len() as u64;
    out.hso_total += p.hso_log.len() as u64;
    let fired = p.hso_fired.saturating_sub(out.hso_fired_seen);
    let lost = fired.saturating_sub(p.hso_log.len() as u64);
    out.hso_lost = out.hso_lost.saturating_add(lost);
    out.hso_fired_seen = p.hso_fired;
    if let Some(Pin::Hso(ch)) = sto {
        if st.sto.gap.is_none() {
            sto::hso_changes(&p.hso_log, ch, &mut st.sto.level, &mut st.sto.edges);
            if lost > 0 {
                st.sto.gap = Some(p.hso_log.last().map_or(p.states, |e| e.state));
            }
        }
    }
    for e in p.hso_log.drain(..) {
        push_bounded(&mut out.hso, e);
    }
    if let Some(Pin::Lso(bit)) = sto {
        let m = 1u8 << bit;
        for ch in &p.lso_log {
            let on = ch.value & m != 0;
            if on != st.sto.level {
                st.sto.edges.push(PortChange { state: ch.state, value: ch.value & m });
                st.sto.level = on;
            }
        }
        if st.sto.gap.is_none() {
            st.sto.gap = p.lso_log_truncated_at;
        }
    }
    p.clear_lso_log();
}

/// The trouble-code blocks in the STO record so far, on `line` with the self-test profile's
/// fast-digit `order`: every front end decodes here. A record cut short by a full core log
/// stops there, without the block it cut.
pub fn sto_blocks(st: &Runtime, line: Pin, order: [u8; 3]) -> Vec<sto::StoBlock> {
    let now = st.cpu.bus.periph.states;
    let sps = st.cpu.states_per_second();
    // A line still being sent: its last code counts once a code gap has followed it.
    let live = st.sto.gap.is_none().then(|| now as f64 / sps.max(1) as f64);
    let mut blocks = sto::decode_at(&sto::pulses(&st.sto.edges, sto_edge_bit(line), 0, st.sto.gap.unwrap_or(now), sps), order, live);
    if st.sto.gap.is_some() {
        blocks.pop();
    }
    blocks
}

/// The STO line's pulses so far, as the decoder reads them (an open pulse ends now).
pub fn sto_pulses(st: &Runtime, line: Pin) -> Vec<sto::Pulse> {
    let now = st.cpu.bus.periph.states;
    sto::pulses(&st.sto.edges, sto_edge_bit(line), 0, st.sto.gap.unwrap_or(now), st.cpu.states_per_second())
}

/// The bit of an STO record's edges that carries the line: the LSO bit as logged, bit 0 for an
/// HSO line ([`sto::hso_changes`]).
pub fn sto_edge_bit(line: Pin) -> u8 {
    match line {
        Pin::Lso(b) => b,
        _ => 0,
    }
}
