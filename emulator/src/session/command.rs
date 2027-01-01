//! The commands a session answers, their wire form and the command log.

use super::*;

// ------------------------------------------------------------------------------ commands

/// How long `run` runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunLength {
    /// Emulated seconds.
    Seconds(f64),
    Instructions(u64),
}

/// What the module is plugged into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantKind {
    /// Nothing reacts: every input is what `set_ad`, `set_hsi` and `set_pip_rpm` say.
    None,
    /// The strategy's bench: in-range sensors, BP pulses, the OCC and fuel-pump-monitor models.
    Bench,
    /// The engine simulator: crank signal, ignition feedback, every sensor.
    Engine,
}

impl PlantKind {
    pub fn name(self) -> &'static str {
        match self {
            PlantKind::None => "none",
            PlantKind::Bench => "bench",
            PlantKind::Engine => "engine",
        }
    }
}

/// Engine controls to change; `None` leaves a control as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineSettings {
    pub mode: Option<EngineMode>,
    /// Target RPM while `hold` is on (a dyno), or the cranking target.
    pub rpm: Option<f64>,
    /// Hold RPM at `rpm` whatever the module does.
    pub hold: Option<bool>,
    /// Throttle opening, percent (0-100), as in routines.
    pub throttle: Option<f64>,
    /// Brake pedal, percent (0-100).
    pub brake: Option<f64>,
    /// 0 = neutral, 1-5 (a manual car).
    pub gear: Option<u8>,
    /// An automatic's lever position, by its transmission file's name (P, R, N, OD, ...).
    pub lever: Option<String>,
    /// The driver's air-conditioning request (the dashboard switch): it works the switch input
    /// the strategy's profile names for it, where it names one.
    pub ac: Option<bool>,
    /// The driver steers against a load: the power-steering pump loads the engine and its
    /// pressure switch closes, where the car and the profile have them.
    pub steer: Option<bool>,
    /// The driver holds an automatic's overdrive cancel button pressed, where the profile maps
    /// a switch input to it.
    pub od_cancel: Option<bool>,
    /// A launch (a manual car): the engine speed the driver holds while slipping the clutch on
    /// a take-off, rpm; 0 turns it off (the gentle take-off).
    pub launch_rpm: Option<f64>,
    /// An automatic on rollers: road speed held at `mph`, the engine free.
    pub hold_speed: Option<bool>,
    /// Roller speed with `hold` on, MPH.
    pub mph: Option<f64>,
    /// Ambient air, °C.
    pub ambient: Option<f64>,
    /// Coolant and intake air, °C (a cold start at this temperature, or a hot restart).
    pub temperature: Option<f64>,
    /// Multiplies the thermal model's time (warm-up, cool-down).
    pub warmup_rate: Option<f64>,
    /// The ignition module: `Auto` (from the profile's ignition selector) or a forced kind.
    pub ignition: Option<IgnitionChoice>,
    /// The module's spark output (SPOUT or SAW) disconnected.
    pub spark_out_open: Option<bool>,
    /// Open coil primaries, bit n = coil n (A = bit 0), 0-15.
    pub coil_open: Option<u8>,
    /// The wastegate held shut (boost plan D10; refused on an engine without one).
    pub wastegate_shut: Option<bool>,
    /// The MAP sensor unplugged (boost plan D10; refused for a strategy with no MAP sensor
    /// input).
    pub map_open: Option<bool>,
    /// The cam (CID) sensor open (EEC-V V4c; refused for a strategy whose plant drives no cam).
    pub cam_open: Option<bool>,
    /// The gearbox's connector unplugged: every signal it carries open (automatics plan §6;
    /// refused for a strategy whose ledger names no gearbox signals). Any car, on the dyno too.
    pub gearbox_unplugged: Option<bool>,
    /// The switched runners' vacuum solenoid held open, and their vacuum hose off at the
    /// actuator (refused on an engine whose runners have no vacuum actuator). Any car, on the
    /// dyno too.
    pub runner_solenoid_held_open: Option<bool>,
    pub runner_vacuum_hose_off: Option<bool>,
    /// The signature PIP: cylinder 1's PIP narrow (35 %), once per engine cycle. Without it
    /// the module never synchronises fuel.
    pub signature_pip: Option<bool>,
    /// Coolant alone, °C (after `temperature`): with `intake_air`, a hot restart.
    pub coolant: Option<f64>,
    /// Intake air alone, °C (after `temperature`).
    pub intake_air: Option<f64>,
}

/// Where a routine comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum RoutineSource {
    /// Routine text (see `routine.rs` for the language).
    Text(String),
    /// A built-in routine by file name, with or without `.routine` (`koeo`, `city-drive`, ...).
    Builtin(String),
}

/// What `find` looks for.
#[derive(Clone, Debug, PartialEq)]
pub enum FindWhat {
    /// Bytes as hex digit pairs, `??` (or `?`, `*`) for any byte: `"12 ?? 3f"`.
    Bytes(String),
    /// A number in units (`value` = raw x `scale`), stored little-endian in `width` bytes.
    Value { value: f64, scale: f64, width: u8, signed: bool },
    /// ASCII text.
    Text(String),
    /// Instructions whose text matches (case-insensitive, `*` for any run of characters).
    Code(String),
}

/// A `find_value` step (analysis-workbench AN1): which candidates stay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueOp {
    /// Every register and RAM location of the width becomes a candidate.
    Start,
    Changed,
    Unchanged,
    Increased,
    Decreased,
    /// The value now is this (raw).
    Equals(f64),
    /// The value now is this many times its value at the last step (within `tolerance`,
    /// relative).
    Ratio { ratio: f64, tolerance: f64 },
    /// The value now is in this raw range (inclusive).
    Between(f64, f64),
}

impl ValueOp {
    pub fn name(self) -> &'static str {
        match self {
            ValueOp::Start => "start",
            ValueOp::Changed => "changed",
            ValueOp::Unchanged => "unchanged",
            ValueOp::Increased => "increased",
            ValueOp::Decreased => "decreased",
            ValueOp::Equals(_) => "equals",
            ValueOp::Ratio { .. } => "ratio",
            ValueOp::Between(..) => "between",
        }
    }

    /// Whether a candidate whose value was `last` and is `now` stays.
    pub fn keeps(self, last: i64, now: i64) -> bool {
        match self {
            ValueOp::Start => true,
            ValueOp::Changed => now != last,
            ValueOp::Unchanged => now == last,
            ValueOp::Increased => now > last,
            ValueOp::Decreased => now < last,
            ValueOp::Equals(v) => now as f64 == v,
            ValueOp::Ratio { ratio, tolerance } => last != 0 && ((now as f64 / last as f64) / ratio - 1.0).abs() <= tolerance,
            ValueOp::Between(a, b) => (now as f64) >= a && (now as f64) <= b,
        }
    }
}

/// A command. See `emulator/bench/README.md` for each one with an example.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Load an image (32K, 56K or 64K; an 8065's 112, 216, 224 or 256 KB). Clears the plant,
    /// inputs, edits, snapshots and the command log. `path` is the file as the front end was
    /// given it (the log records it, with a hash of `image`); `info` shows its last component as
    /// the name. `layout` gives a multi-bank image's bank map (and a 216 KB dump's short bank)
    /// instead of detecting it; 216 and 224 KB dumps need one.
    Load { path: String, image: Vec<u8>, layout: Option<BankLayout> },
    /// The same load with an explicit machine rate. A separate variant keeps existing
    /// Rust loads unchanged; both serialize as `load`, not as a mid-run clock change.
    LoadAtRate { path: String, image: Vec<u8>, layout: Option<BankLayout>, states_per_second: u64 },
    Info,
    /// Power-on reset: the machine is rebuilt from the image with the edits re-applied. Inputs
    /// and the plant stay; a running engine stops.
    Reset,
    /// Power off and on keeping Keep-Alive Memory (the key-cycle profile's range).
    KeyCycle,
    /// The bytes a power loss keeps (the Keep-Alive Memory range, and on an 8065 its register
    /// file), in address order: what the module would find at its next power-up with the battery
    /// connected. Needs a key-cycle profile.
    KamRead,
    /// Puts back bytes `kam_read` gave (the same strategy's kept addresses, in their order) and
    /// powers the module off and on keeping them, as a car whose battery stayed connected since
    /// they were read. Needs a key-cycle profile and the key giving power.
    KamRestore { bytes: Vec<u8> },
    /// Turn the ignition key (`off`, `acc`, `on`, `start`). START springs back to On, so it needs
    /// exactly one release: `hold_s` (back after that many emulated seconds), `hold` (held until
    /// the next key command), `release` ("running": back when the engine runs, or after `max_s`)
    /// or `until` ("running": as `release`, and the command runs the machine until the key is
    /// back). Off and Acc power the module off (they need a key-cycle profile).
    Key { position: KeyPosition, hold_s: Option<f64>, hold: bool, release: bool, until: bool, max_s: Option<f64> },
    /// The start phase now; with `history`, its changes since the module last powered up.
    Phase { history: bool },
    Run(RunLength),
    SetAd { channel: u8, counts: u16 },
    /// The external converter behind the 8065 I/O expander, not the on-chip A/D.
    SetExt { channel: u8, counts: u16 },
    SetHsi { pins: u8 },
    /// The I/O expander's input model on an 8065 image (`loopback`, the default; `echo`;
    /// `fixed:AA,BB,CC,DD`). A host setting, not a ROM fact (EEC-V build plan D7).
    SetLsi { model: LsiModel },
    /// The key's transponder as the immobiliser reads it (`valid`, the default; `none`;
    /// `wrong`): a PATS route is laid only with a valid key (EEC-V V4d).
    SetTransponder { transponder: crate::power::Transponder },
    /// The PATS route in place of the ledger's (`[profile.pats] route`), one the profile holds
    /// the data for: `switch` is the PATS-delete tune of a `module` ledger. `None` is the
    /// ledger's own again. A load drops the choice.
    SetPatsRoute { route: Option<crate::ledger::PatsRoute> },
    /// A tester on the machine's SCP bus sends a diagnostic request (a mode and its arguments to
    /// a function or a node address), the machine runs for `wait_s` (default
    /// [`SCP_DEFAULT_WAIT_S`]) and the response lists the frames the strategy sent the tester.
    /// Needs a bus controller (`[machine.scp]`). The tester stays on the bus until a load.
    ScpRequest { request: crate::scp::Request, wait_s: Option<f64> },
    /// The last `last` frames on the SCP bus, the strategy's and other nodes' (a query).
    ScpFrames { last: Option<usize> },
    /// The scan tool's links, each with what it offers (scan-tool plan SC7).
    ScanLinks,
    /// A scan-tool job: started, the machine run until it ends (at most `max_s` emulated
    /// seconds; a repeating live list runs that long), and where it ended.
    Scan { request: crate::session::ScanRequest, max_s: Option<f64> },
    /// Where the scan tool's job is.
    ScanState,
    /// The "HLOS writes stopped" fault: the DUCE drops the strategy's HLOS count writes, so it
    /// enters HLOS (EEC-V V4e, D15). Needs the `hlos` capability; a reset keeps it.
    StopHlosWrites { on: bool },
    /// The codes the strategy has stored, read from its RAM through the ledger's code table
    /// (`Capability::Obd`, EEC-V V4f).
    StoredCodes,
    /// A wire fault on an analogue input (faults plan F1): a ledger signal or a raw `ad:`/`ext:`
    /// input, from `at` seconds from now for `for` seconds (until cleared without one).
    FaultAdd { spec: crate::faults::FaultSpec },
    /// Clears faults by id, label, target or all.
    FaultClear { which: crate::faults::Clear },
    /// The faults, each with where it is in its window, and the codes the module has stored.
    Faults,
    /// What can be faulted: the named analogue inputs with their wiring, and the raw inputs.
    FaultTargets,
    /// A PIP square wave on HSI0 for `rpm`, with `pips_per_rev` pulses per crankshaft
    /// revolution (default: the engine profile's `pips_per_rev`, else [`default_pips_per_rev`]).
    SetPipRpm { rpm: f64, pips_per_rev: Option<u8> },
    /// A square wave of `hz` on HSI pin `pin` (0 turns it off).
    SetHsiWave { pin: u8, hz: f64 },
    /// A pulse train with explicit durations in machine states, on a free input.
    SetHsiPulse { pin: u8, high_states: u32, low_states: u32 },
    /// The inputs as set and as the module sees them.
    Inputs,
    /// The module's recent outputs: the last `last` LSO changes and HSO commands.
    Outputs { last: Option<usize> },
    Plant(PlantKind),
    /// The engine and vehicle files the engine plant runs the strategy on (their ids; `None`: the
    /// ledger's link). RUTH on BOB B3.
    PlantFiles { engine: Option<String>, vehicle: Option<String> },
    /// A bounded external TOML profile, kept in the log for reproducible replay.
    ChargePlant { profile: Option<String> },
    /// Optional engine/1 geometry and independent test-cell boundary conditions.
    ChargeEngine { engine: String, cell: String },
    /// Transfer a matching pair of simulated timing inputs to shaft angle.
    ChargeFeedback { crank: u8, sync: u8 },
    Charge,
    ChargeSectors,
    /// Change engine controls (and report the engine's state). Needs the engine plant.
    Engine(EngineSettings),
    /// Read bytes; `addr` may name an 8065 bank (`1:0x2132`).
    Read { addr: Addr, len: u16 },
    ReadWord { addr: u16 },
    /// Write RAM (0x0010 up to the ROM). Not recorded as an edit.
    WriteRam { addr: u16, bytes: Vec<u8> },
    /// Change ROM bytes (a calibration edit), recorded with the old bytes; `addr` may name an
    /// 8065 bank.
    PokeCal { addr: Addr, bytes: Vec<u8> },
    /// Calibration edits in the strategy's terms (a ledger scalar, flag, table cell or curve point)
    /// or raw, as one action: all are checked, then written together as one undo step
    /// (`crate::caledit`; constants-editor.md CE0). Code is refused.
    SetCal { edits: Vec<(crate::caledit::CalTarget, crate::caledit::CalValue)> },
    /// Writes the image's bytes as loaded back over each target, as one action.
    RevertCal { targets: Vec<crate::caledit::CalTarget> },
    /// Put a multi-bank image's banks in a new file order (`order`, each bank once): the
    /// export (`Session::current_image`) writes them so. The machine is unchanged.
    Remap { order: Vec<u8> },
    /// Set the word at `at` so the strategy's own code checksum sums to zero again after edits
    /// (the FIXSUM word of a ledger or a listing; the session does not choose it). Recorded as an
    /// edit.
    FixChecksum { at: Addr },
    /// Write the image as it stands to `path` (relative to the front end's base, as `load`), its
    /// checksum fixed first at the ledger's `[checksum] fix` word when `fix_checksum` and the
    /// edits changed the sum; then the file is the image's, and the net change is measured from
    /// the bytes written (constants-editor.md CE2).
    SaveImage { path: String, fix_checksum: bool },
    Edits,
    /// Undo the last `last` edits, or all of them.
    UndoEdits { last: Option<usize> },
    /// Save the session state under `name` (not [`CURRENT`], which `diff` uses for the machine).
    Snapshot { name: String },
    Restore { name: String },
    DropSnapshot { name: String },
    Snapshots,
    /// RAM bytes (0x0000-0x1FFF) that differ between snapshot `a` and snapshot `b` (or the
    /// current machine when `b` is `None`).
    Diff { a: String, b: Option<String> },
    Lookups,
    /// Everything known about one table or curve the strategy reads (or the ledger defines), to
    /// define it from: layout, raw cells, call sites with their code and argument sources, the
    /// stores after each call, and a ledger entry template ([`crate::details`]). `kind` is needed
    /// only where a table and a curve share the address.
    LookupDetails { addr: u16, kind: Option<LookupKind> },
    /// The lookups read since the last load, reset or key cycle that the verified definition does
    /// not have (all of them with no definition), with each one's details when `details`.
    Undefined { details: bool },
    /// The built-in definition verified for the image's strategy: its tables and functions, and
    /// how the image matched (verified, related to a verified strategy, or neither).
    Definition,
    TableCells { addr: u16, rows: u16, cols: u16, signed: bool },
    FunctionPoints { addr: u16, word: bool, x_signed: bool, y_signed: bool },
    /// Linear decoding in one bank. Plain ROM addresses select the boot bank on an 8065.
    Disassemble { addr: Addr, count: u16 },
    /// Decode one candidate ROM instruction, even outside the program walk.
    /// Operand estimates are static, execution counts are measured separately.
    Operands { addr: Addr },
    /// The program database's summary (`crate::program`, analysis-workbench.md AN0): counts,
    /// base registers, lookup routines and roots, on an 8061 or an 8065 image.
    Program,
    /// Every function the program database found.
    Functions,
    /// One function by its entry (banked on an 8065, `8:0x2000`): blocks, calls, callers, and the
    /// memory it reads and writes.
    Function { addr: Addr },
    /// The references to `addr..addr + len`, and those the instruction at `addr` makes.
    Xrefs { addr: Addr, len: u16 },
    /// Every RAM, register and SFR address the code accesses.
    RamVars,
    /// The calibration (ROM data) addresses the code reads through a resolved address: scalars
    /// and flags.
    CalReads,
    /// How much of the program the runs since the load executed; lists with `details`.
    Coverage { details: bool },
    /// Sets (or replaces) a breakpoint (`crate::debug`): stops `run` and the steps before the
    /// instruction at `addr` (banked on an 8065, `8:0xE98F`); with `log`, writes a line to the
    /// debug log instead of stopping.
    Break { addr: Addr, condition: Option<String>, log: Option<String>, temporary: bool, ignore: u64 },
    /// Removes the breakpoint at `addr`, or every breakpoint.
    Unbreak { addr: Option<Addr> },
    /// Sets (or replaces) a watchpoint on `addr..addr + len`: stops after an instruction that
    /// accesses it the way `on` says.
    Watch { addr: Addr, len: u16, on: crate::debug::WatchOn, condition: Option<String> },
    /// Removes the watchpoints starting at `addr`, or every watchpoint.
    Unwatch { addr: Option<Addr> },
    /// Which events stop a run besides breakpoints and watchpoints (unset fields keep theirs).
    BreakOn { illegal: Option<bool>, watchdog: Option<bool>, interrupts: Option<Vec<u8>> },
    /// The breakpoints, watchpoints and stop events.
    Breakpoints,
    /// Runs `count` instructions (the first even on a breakpoint), stopping early as `run` does.
    Step { count: u32 },
    /// Runs until the instruction at PC is done: a call returns, or any other instruction ran.
    StepOver { max_seconds: Option<f64> },
    /// Runs until the routine now running returns to its caller.
    StepOut { max_seconds: Option<f64> },
    /// Runs until PC reaches `addr` (or another stop).
    RunTo { addr: Addr, max_seconds: Option<f64> },
    /// The call stack: return addresses on the stack, with their calls and functions.
    Stack,
    /// The value of an expression now (`crate::debug::Expr`).
    Eval { expr: String },
    /// The last instruction that wrote each byte of `addr..addr + len` (below 0x2000).
    LastWriter { addr: u16, len: u16 },
    /// The lines log points wrote (the last `last`, default all kept).
    DebugLog { last: Option<usize> },
    /// Keep the last writer of every byte below 0x2000 from the next run on (`on`), or stop
    /// keeping it (the record is dropped). It is kept anyway while a watchpoint is set.
    TrackWrites { on: bool },
    /// Count data reads per location from the next run on (`on`: read heat, HX2), or stop (the
    /// counts are dropped). Instruction fetches are not counted.
    TrackReads { on: bool },
    /// The region map (HX1): the regions overlapping `lo..=hi` (one bank on an 8065).
    Regions { lo: Addr, hi: Addr },
    /// The data inspector: the byte at `addr` in every reading, its region, the instruction
    /// starting there, the bookmarks holding it, its last writer and its read count.
    Inspect { addr: Addr },
    /// Adds (or replaces) a bookmark in the strategy's notes; `this_calibration` ties it to the
    /// loaded image's calibration.
    Bookmark { id: Option<String>, name: String, addr: Addr, len: u16, comment: String, color: Option<String>, this_calibration: bool },
    Unbookmark { id: String },
    Bookmarks,
    /// The strategy's notes file as text; with `text`, replaces the notes with it.
    Notes { text: Option<String> },
    /// Read heat (HX2): the runs of bytes read as data since `track_reads` went on, in `lo..=hi`
    /// (one bank on an 8065) or everywhere; `undefined`: only the runs no ledger entry defines.
    ReadHeat { lo: Option<Addr>, hi: Option<Addr>, undefined: bool, limit: Option<usize> },
    /// The lookup census (`crate::census`, analysis-workbench LW1): runs the standard conditions
    /// (or those named), each in a session of its own on this image and its edits, and lists
    /// every lookup read with the conditions that read it, and the lookup calls none reached.
    /// `wiring` fills in the bench inputs the strategy's ledger does not wire; with `heat`, the
    /// conditions' read heat is added to the session's.
    Census { wiring: crate::census::Wiring, conditions: Vec<String>, plant: crate::census::CensusPlant, heat: bool },
    /// An A/B experiment from the machine as it is (analysis-workbench §4.2): runs `seconds`
    /// as it is, and again after the `change` commands (`poke_cal`, `set_ad`, `write_ram`, ...),
    /// and gives each `watch` expression in both runs. The machine is left as it was.
    Probe { change: Vec<Command>, watch: Vec<String>, seconds: f64 },
    /// Steps an A/D channel's counts from `from` to `to` in `steps` steps, each from the machine
    /// as it is, runs `seconds`, and gives each `watch` expression with a straight-line fit. The
    /// machine is left as it was.
    Sweep { channel: u8, from: u16, to: u16, steps: u16, watch: Vec<String>, seconds: f64 },
    /// A table's axes from the normalisers that feed its row and column (§4.2): the curve each
    /// position comes from, and the input values where the position is a whole row or column.
    /// The table must have been read since the load.
    Axis { addr: Addr },
    /// Opens a draft of a strategy ledger (analysis-workbench LW2, §4.3): the file at `path`, or
    /// the ledger verified for the loaded image. Refused while another draft has changes.
    DraftOpen { path: Option<String> },
    /// The draft's status: entries changed, problems, logs waiting to be written; with `entry`,
    /// that entry's keys as the draft has them.
    Draft { entry: Option<String> },
    /// Defines or changes the entry `kind.id`: each field set, a null removing the key; with
    /// `replace`, the entry is written afresh from `fields`.
    Define { entry: String, fields: Vec<(String, Value)>, replace: bool },
    /// Defines the table or curve at `addr` (banked on an 8065) from the run's lookup record:
    /// its address and layout, labelled FACT by the record's `lookup` evidence, the rest for the
    /// author.
    DefineLookup { addr: Addr, kind: Option<LookupKind>, id: Option<String> },
    /// Sets an entry's label, or a field's (`label` null removes the field's).
    SetLabel { entry: String, field: Option<String>, label: Option<String> },
    /// Appends evidence to an entry. With `measured`, the last probe, sweep or axis run is the
    /// evidence: its command log is written with the ledger (`evidence/` beside it) and its
    /// result is the `expect` that `reverify` checks.
    AttachEvidence { entry: String, kind: String, src: Option<String>, label: Option<String>, result: Option<String>, field: Option<String>, measured: bool },
    /// Removes an entry from the draft.
    DropEntry { entry: String },
    /// The draft's changes as unified-diff hunks against the file.
    DraftDiff,
    /// Writes the draft (and its evidence logs); refused while the draft has problems.
    DraftWrite { path: Option<String> },
    /// Closes the draft without writing it.
    DraftDiscard,
    /// Entropy, byte classes and read heat of `lo..=hi` per `window` bytes, and its histogram.
    DataInfo { lo: Addr, hi: Addr, window: Option<u32> },
    /// Every match in `lo..=hi`, or in the whole image.
    Find { what: FindWhat, lo: Option<Addr>, hi: Option<Addr>, limit: Option<usize> },
    /// The image's own checksum over its ROM as it is now; with `lo` and `hi`, also their sums.
    Checksum { lo: Option<Addr>, hi: Option<Addr> },
    /// The backward slice of the `len` bytes at `addr` (a register or RAM variable): the
    /// instructions that compute it and the calibration they read, from the code alone (AN1).
    Slice { addr: Addr, len: u8 },
    /// A RAM value search over time (AN1): `start` takes every register and RAM location of a
    /// width as candidates; each later op keeps those whose value now passes it against their
    /// value at the last step.
    FindValue { op: ValueOp, width: u8, signed: bool },
    /// The call graph around the function whose entry is `addr`: its callers and callees, `depth`
    /// levels each way (AN1).
    CallGraph { addr: Addr, depth: u8 },
    Readings,
    /// Trouble codes decoded from the STO line since the last load, reset or key cycle.
    Codes,
    /// Run a routine to the end (or `max_seconds` of emulated time).
    Routine { source: RoutineSource, max_seconds: Option<f64> },
    /// The command log: every state-changing command since the load.
    Log,
    /// Fit the CART at the DCL profile's page and plug in the host, then power the module on
    /// again (the strategy sets the CART up only at start-up). `docs/plans/dcl.md` §5.
    DclAttach,
    /// Remove the CART and the host; the machine runs on.
    DclDetach,
    /// Echo Module ID, then Go CART; the host follows the frames to their rate.
    DclHandshake,
    /// A raw message: UART bytes (UART mode) or a block plan (CART mode).
    DclSend(DclMessage),
    /// One command (code, length nibble, 12-bit parameter) in two blocks.
    DclCommand { code: u8, nibble: u8, param: u16 },
    /// Command 81: change the CART rate.
    DclBaud { baud: u32 },
    /// PID values (command 41, then 21), one row of PIDs per frame (frame f uses row f % rows).
    DclPids { rows: Vec<Vec<u8>> },
    /// Trouble codes over DCL (command 26).
    DclFaults,
    /// The self-test over DCL (command 25 in every block: KOEO with the engine stopped, KOER with
    /// it running), at most `max_blocks` blocks. `numberless`: what the host sends in a frame that
    /// comes with no frame number (default hold; see [`Numberless`]).
    DclKoeo { max_blocks: Option<usize>, numberless: Option<Numberless> },
    /// The last `last` blocks the host recorded (a query).
    DclFrames { last: Option<usize> },
}

/// A raw DCL message ([`Command::DclSend`]).
#[derive(Clone, Debug, PartialEq)]
pub enum DclMessage {
    /// UART bytes sent at 2400 baud, then `listen_s` emulated seconds of listening.
    Uart { bytes: Vec<u8>, listen_s: f64 },
    /// IW1 of frames 0-3 (12-bit values, `None` = silent) and data rows (IW2 on, frame f uses row
    /// f % rows), sent in `blocks` consecutive blocks; the host adds the parity nibble.
    Block { words: [Option<u16>; 4], rows: Vec<Vec<Option<u16>>>, blocks: u8 },
}

/// The name `diff` uses for the machine as it is now; no snapshot may have it.
pub const CURRENT: &str = "current";

/// An identity for `info`: the versioned strategy key, the calibration id, the walk-free
/// fingerprint and the verdict.
pub(super) fn identity_value(id: &identity::Identity) -> Value {
    map([
        ("strategy", id.key().to_string().into()),
        ("calibration", id.calibration.to_string().into()),
        ("fingerprint", id.fingerprint.to_string().into()),
        ("verdict", id.verdict.to_string().into()),
    ])
}

/// How the built-in definitions matched (`tables::match_definition`): `verified` (the
/// definition's name), `related` (the nearest verified strategy and how the code differs from
/// it; the definition is not applied) or `none`, with the one-line description.
pub(super) fn match_value(m: &DefinitionMatch) -> Value {
    match m {
        DefinitionMatch::Verified(d) => map([("kind", "verified".into()), ("definition", d.name.clone().into()), ("text", m.describe().into())]),
        DefinitionMatch::Related { def, nearest, key, diff } => map([
            ("kind", "related".into()),
            ("definition", def.name.clone().into()),
            ("nearest", nearest.clone().into()),
            ("nearest_strategy", key.to_string().into()),
            ("changed", diff.changed.into()),
            ("changed_constant", diff.changed_constant.into()),
            ("added", diff.only_a.into()),
            ("missing", diff.only_b.into()),
            ("similarity", diff.similarity().into()),
            ("text", m.describe().into()),
        ]),
        DefinitionMatch::None => map([("kind", "none".into()), ("text", m.describe().into())]),
    }
}

/// A 64-bit FNV-1a hash of `bytes`, as `"fnv1a64:<16 hex digits>"`. The command log records it
/// with each `load` so a replay can check it has the same image. It detects a different or
/// changed file; it is not a security check.
pub fn image_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("fnv1a64:{h:016x}")
}

/// Bytes as a list of numbers, as responses show them.
pub(super) fn byte_list(bytes: &[u8]) -> Value {
    Value::List(bytes.iter().map(|&b| Value::Int(b as i64)).collect())
}

impl Command {
    /// Build a load, preserving the distinction between a configured rate and an
    /// omitted one (ledger or default). The session checks the rate before loading.
    pub fn load_with_rate(path: String, image: Vec<u8>, layout: Option<BankLayout>, rate: Option<u64>) -> Self {
        match rate {
            Some(states_per_second) => Self::LoadAtRate { path, image, layout, states_per_second },
            None => Self::Load { path, image, layout },
        }
    }

    /// The command as a request: `{"cmd": name, field: value, ...}` with the field names and value
    /// forms the JSON front end parses (`emulator/bench`), so `parse(to_value(c)) == c`. `load`
    /// gives the path as given and the image's [`image_hash`] instead of the bytes. Optional
    /// fields appear only when set; addresses are `"0x...."` strings.
    pub fn to_value(&self) -> Value {
        let mut m: Vec<(String, Value)> = vec![("cmd".into(), self.name().into())];
        let mut put = |k: &str, v: Value| m.push((k.to_string(), v));
        fn put_range(put: &mut impl FnMut(&str, Value), lo: &Option<Addr>, hi: &Option<Addr>) {
            if let Some(a) = lo {
                put("lo", a.to_string().into());
            }
            if let Some(a) = hi {
                put("hi", a.to_string().into());
            }
        }
        match self {
            Command::Load { path, image, layout } | Command::LoadAtRate { path, image, layout, .. } => {
                put("path", path.clone().into());
                put("image_hash", image_hash(image).into());
                if let Command::LoadAtRate { states_per_second, .. } = self {
                    put("states_per_second", (*states_per_second).into());
                }
                if let Some(l) = layout {
                    put("bank_map", Value::List(l.map.iter().map(|&b| Value::from(b)).collect()));
                    if let Some(s) = l.short {
                        put("short_bank", s.into());
                    }
                }
            }
            Command::Remap { order } => put("order", Value::List(order.iter().map(|&b| Value::from(b)).collect())),
            Command::FixChecksum { at } => put("at", at.to_string().into()),
            Command::SaveImage { path, fix_checksum } => {
                put("path", path.clone().into());
                put("fix_checksum", (*fix_checksum).into());
            }
            Command::Info
            | Command::Reset
            | Command::KeyCycle
            | Command::KamRead
            | Command::Inputs
            | Command::Edits
            | Command::Snapshots
            | Command::Lookups
            | Command::Definition
            | Command::Program
            | Command::Bookmarks
            | Command::Functions
            | Command::RamVars
            | Command::CalReads
            | Command::Breakpoints
            | Command::Stack
            | Command::Readings
            | Command::Codes
            | Command::StoredCodes
            | Command::Faults
            | Command::FaultTargets
            | Command::ScanLinks
            | Command::ScanState
            | Command::Log
            | Command::DclAttach
            | Command::DclDetach
            | Command::DclHandshake
            | Command::DclFaults => {}
            Command::DclSend(DclMessage::Uart { bytes, listen_s }) => {
                put("bytes", byte_list(bytes));
                put("listen_s", Value::Num(*listen_s));
            }
            Command::DclSend(DclMessage::Block { words, rows, blocks }) => {
                put("words", Value::List(words.iter().map(|w| (*w).into()).collect()));
                put("rows", Value::List(rows.iter().map(|r| Value::List(r.iter().map(|w| (*w).into()).collect())).collect()));
                put("blocks", (*blocks).into());
            }
            Command::DclCommand { code, nibble, param } => {
                put("code", (*code).into());
                put("nibble", (*nibble).into());
                put("param", (*param).into());
            }
            Command::LookupDetails { addr, kind } => {
                put("addr", hex(*addr));
                if let Some(k) = kind {
                    put("kind", k.name().into());
                }
            }
            Command::Undefined { details } => put("details", (*details).into()),
            Command::DclBaud { baud } => put("baud", (*baud).into()),
            Command::DclPids { rows } => put("pids", Value::List(rows.iter().map(|r| Value::List(r.iter().map(|p| (*p).into()).collect())).collect())),
            Command::DclKoeo { max_blocks, numberless } => {
                if let Some(n) = max_blocks {
                    put("max_blocks", (*n).into());
                }
                if let Some(h) = numberless {
                    put("numberless", numberless_name(*h).into());
                }
            }
            Command::DclFrames { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::Key { position, hold_s, hold, release, until, max_s } => {
                put("position", position.name().into());
                if let Some(s) = hold_s {
                    put("hold_s", Value::Num(*s));
                }
                if *hold {
                    put("hold", true.into());
                }
                if *release {
                    put("release", RUNNING.into());
                }
                if *until {
                    put("until", RUNNING.into());
                }
                if let Some(s) = max_s {
                    put("max_s", Value::Num(*s));
                }
            }
            Command::Phase { history } => {
                if *history {
                    put("history", true.into());
                }
            }
            Command::Run(RunLength::Seconds(s)) => put("seconds", Value::Num(*s)),
            Command::Run(RunLength::Instructions(n)) => put("instructions", (*n).into()),
            Command::SetAd { channel, counts } | Command::SetExt { channel, counts } => {
                put("channel", (*channel).into());
                put("counts", (*counts).into());
            }
            Command::FaultAdd { spec } => {
                put("target", spec.target.to_string().into());
                put("kind", spec.kind.name().into());
                if let crate::faults::FaultKind::Counts(n) = spec.kind {
                    put("counts", n.into());
                }
                if let Some(s) = spec.at_s {
                    put("at", Value::Num(s));
                }
                if let Some(s) = spec.for_s {
                    put("for", Value::Num(s));
                }
                if let Some(l) = &spec.label {
                    put("label", l.clone().into());
                }
            }
            Command::FaultClear { which } => match which {
                crate::faults::Clear::Id(id) => put("id", (*id).into()),
                crate::faults::Clear::Label(l) => put("label", l.clone().into()),
                crate::faults::Clear::Target(t) => put("target", t.clone().into()),
                crate::faults::Clear::Name(n) => put("name", n.clone().into()),
                crate::faults::Clear::All => put("all", true.into()),
            },
            Command::SetHsi { pins } => put("pins", (*pins).into()),
            Command::SetLsi { model } => put("lsi_model", model.name().into()),
            Command::SetTransponder { transponder } => put("transponder", transponder.name().into()),
            Command::SetPatsRoute { route } => put("route", route.map_or("ledger", |r| r.name()).into()),
            Command::StopHlosWrites { on } => put("on", (*on).into()),
            Command::ScpRequest { request, wait_s } => request_fields(request, *wait_s, &mut put),
            Command::Scan { request, max_s } => {
                scan_fields(request, &mut put);
                if let Some(s) = max_s {
                    put("max_s", Value::Num(*s));
                }
            }
            Command::ScpFrames { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::SetPipRpm { rpm, pips_per_rev } => {
                put("rpm", Value::Num(*rpm));
                if let Some(p) = pips_per_rev {
                    put("pips_per_rev", (*p).into());
                }
            }
            Command::SetHsiWave { pin, hz } => {
                put("pin", (*pin).into());
                put("hz", Value::Num(*hz));
            }
            Command::SetHsiPulse { pin, high_states, low_states } => {
                put("pin", (*pin).into());
                put("high_states", (*high_states).into());
                put("low_states", (*low_states).into());
            }
            Command::Outputs { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::Plant(kind) => put("plant", kind.name().into()),
            Command::ChargePlant { profile } => {
                if let Some(text) = profile {
                    put("profile", text.clone().into());
                }
            }
            Command::ChargeEngine { engine, cell } => {
                put("engine", engine.clone().into());
                put("cell", cell.clone().into());
            }
            Command::ChargeFeedback { crank, sync } => {
                put("crank", (*crank).into());
                put("sync", (*sync).into());
            }
            Command::Charge | Command::ChargeSectors => {}
            Command::PlantFiles { engine, vehicle } => {
                if let Some(e) = engine {
                    put("engine", e.clone().into());
                }
                if let Some(v) = vehicle {
                    put("vehicle", v.clone().into());
                }
            }
            Command::Engine(s) => {
                if let Some(mode) = s.mode {
                    put("mode", mode_name(mode).into());
                }
                let nums = [
                    ("rpm", s.rpm),
                    ("throttle", s.throttle),
                    ("brake", s.brake),
                    ("mph", s.mph),
                    ("ambient", s.ambient),
                    ("temperature", s.temperature),
                    ("warmup_rate", s.warmup_rate),
                ];
                if let Some(h) = s.hold {
                    put("hold", h.into());
                }
                if let Some(g) = s.gear {
                    put("gear", g.into());
                }
                if let Some(l) = &s.lever {
                    put("lever", l.as_str().into());
                }
                if let Some(h) = s.hold_speed {
                    put("hold_speed", h.into());
                }
                if let Some(a) = s.ac {
                    put("ac", a.into());
                }
                if let Some(a) = s.steer {
                    put("steer", a.into());
                }
                if let Some(a) = s.od_cancel {
                    put("od_cancel", a.into());
                }
                if let Some(r) = s.launch_rpm {
                    put("launch_rpm", r.into());
                }
                for (k, v) in nums {
                    if let Some(x) = v {
                        put(k, Value::Num(x));
                    }
                }
                if let Some(i) = s.ignition {
                    put("ignition", i.name().into());
                }
                if let Some(o) = s.spark_out_open {
                    put("spark_out_open", o.into());
                }
                if let Some(c) = s.coil_open {
                    put("coil_open", c.into());
                }
                if let Some(w) = s.wastegate_shut {
                    put("wastegate_shut", w.into());
                }
                if let Some(m) = s.map_open {
                    put("map_open", m.into());
                }
                if let Some(m) = s.cam_open {
                    put("cam_open", m.into());
                }
                if let Some(u) = s.gearbox_unplugged {
                    put("gearbox_unplugged", u.into());
                }
                if let Some(u) = s.runner_solenoid_held_open {
                    put("runner_solenoid_held_open", u.into());
                }
                if let Some(u) = s.runner_vacuum_hose_off {
                    put("runner_vacuum_hose_off", u.into());
                }
                if let Some(p) = s.signature_pip {
                    put("signature_pip", p.into());
                }
                for (k, v) in [("coolant", s.coolant), ("intake_air", s.intake_air)] {
                    if let Some(x) = v {
                        put(k, Value::Num(x));
                    }
                }
            }
            Command::Read { addr, len } => {
                put("addr", addr.to_string().into());
                put("len", (*len).into());
            }
            Command::ReadWord { addr } => put("addr", hex(*addr)),
            Command::WriteRam { addr, bytes } => {
                put("addr", hex(*addr));
                put("bytes", byte_list(bytes));
            }
            Command::KamRestore { bytes } => put("bytes", byte_list(bytes)),
            Command::PokeCal { addr, bytes } => {
                put("addr", addr.to_string().into());
                put("bytes", byte_list(bytes));
            }
            Command::SetCal { edits } => put("edits", Value::List(edits.iter().map(|(t, v)| crate::caledit::edit_value(t, v)).collect())),
            Command::RevertCal { targets } => put("targets", Value::List(targets.iter().map(|t| Value::Map(crate::caledit::target_fields(t))).collect())),
            Command::UndoEdits { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::Snapshot { name } | Command::Restore { name } | Command::DropSnapshot { name } => put("name", name.clone().into()),
            Command::Diff { a, b } => {
                put("a", a.clone().into());
                if let Some(b) = b {
                    put("b", b.clone().into());
                }
            }
            Command::TableCells { addr, rows, cols, signed } => {
                put("addr", hex(*addr));
                put("rows", (*rows).into());
                put("cols", (*cols).into());
                put("signed", (*signed).into());
            }
            Command::FunctionPoints { addr, word, x_signed, y_signed } => {
                put("addr", hex(*addr));
                put("word", (*word).into());
                put("x_signed", (*x_signed).into());
                put("y_signed", (*y_signed).into());
            }
            Command::Disassemble { addr, count } => {
                put("addr", addr.to_string().into());
                put("count", (*count).into());
            }
            Command::Function { addr } | Command::Operands { addr } => put("addr", addr.to_string().into()),
            Command::Xrefs { addr, len } => {
                put("addr", addr.to_string().into());
                put("len", (*len).into());
            }
            Command::Coverage { details } => put("details", (*details).into()),
            Command::Break { addr, condition, log, temporary, ignore } => {
                put("addr", addr.to_string().into());
                if let Some(c) = condition {
                    put("condition", c.clone().into());
                }
                if let Some(l) = log {
                    put("log", l.clone().into());
                }
                if *temporary {
                    put("temporary", true.into());
                }
                if *ignore > 0 {
                    put("ignore", (*ignore).into());
                }
            }
            Command::Unbreak { addr } | Command::Unwatch { addr } => {
                if let Some(a) = addr {
                    put("addr", a.to_string().into());
                }
            }
            Command::Watch { addr, len, on, condition } => {
                put("addr", addr.to_string().into());
                put("len", (*len).into());
                put("on", on.name().into());
                if let Some(c) = condition {
                    put("condition", c.clone().into());
                }
            }
            Command::BreakOn { illegal, watchdog, interrupts } => {
                if let Some(b) = illegal {
                    put("illegal", (*b).into());
                }
                if let Some(b) = watchdog {
                    put("watchdog", (*b).into());
                }
                if let Some(v) = interrupts {
                    put("interrupts", Value::List(v.iter().map(|&n| n.into()).collect()));
                }
            }
            Command::Step { count } => put("count", (*count).into()),
            Command::StepOver { max_seconds } | Command::StepOut { max_seconds } => {
                if let Some(s) = max_seconds {
                    put("max_seconds", Value::Num(*s));
                }
            }
            Command::RunTo { addr, max_seconds } => {
                put("addr", addr.to_string().into());
                if let Some(s) = max_seconds {
                    put("max_seconds", Value::Num(*s));
                }
            }
            Command::Eval { expr } => put("expr", expr.clone().into()),
            Command::LastWriter { addr, len } => {
                put("addr", hex(*addr));
                put("len", (*len).into());
            }
            Command::DebugLog { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::TrackWrites { on } | Command::TrackReads { on } => put("on", (*on).into()),
            Command::Regions { lo, hi } => {
                put("lo", lo.to_string().into());
                put("hi", hi.to_string().into());
            }
            Command::Inspect { addr } => put("addr", addr.to_string().into()),
            Command::Bookmark { id, name, addr, len, comment, color, this_calibration } => {
                if let Some(i) = id {
                    put("id", i.clone().into());
                }
                put("name", name.clone().into());
                put("addr", addr.to_string().into());
                put("len", (*len).into());
                if !comment.is_empty() {
                    put("comment", comment.clone().into());
                }
                if let Some(c) = color {
                    put("color", c.clone().into());
                }
                if *this_calibration {
                    put("this_calibration", true.into());
                }
            }
            Command::Unbookmark { id } => put("id", id.clone().into()),
            Command::Notes { text } => {
                if let Some(t) = text {
                    put("text", t.clone().into());
                }
            }
            Command::Census { wiring, conditions, plant, heat } => {
                if *plant != crate::census::CensusPlant::Bench {
                    put("plant", plant.name().into());
                }
                if *heat {
                    put("heat", true.into());
                }
                let w = wiring;
                let fields = [("vpwr", w.vpwr), ("maf", w.maf), ("tp", w.tp), ("ect", w.ect), ("act", w.act), ("ego", w.ego), ("pips_per_rev", w.pips_per_rev), ("bp", w.bp), ("vss", w.vss)];
                let set: Vec<(String, Value)> = fields.iter().filter_map(|(k, v)| v.map(|v| (k.to_string(), Value::from(v)))).collect();
                if !set.is_empty() {
                    put("wiring", Value::Map(set));
                }
                if !conditions.is_empty() {
                    put("conditions", Value::List(conditions.iter().map(|c| c.clone().into()).collect()));
                }
            }
            Command::Probe { change, watch, seconds } => {
                put("change", Value::List(change.iter().map(Command::to_value).collect()));
                put("watch", Value::List(watch.iter().map(|w| w.clone().into()).collect()));
                put("seconds", Value::Num(*seconds));
            }
            Command::Sweep { channel, from, to, steps, watch, seconds } => {
                put("channel", (*channel).into());
                put("from", (*from).into());
                put("to", (*to).into());
                put("steps", (*steps).into());
                put("watch", Value::List(watch.iter().map(|w| w.clone().into()).collect()));
                put("seconds", Value::Num(*seconds));
            }
            Command::Axis { addr } => put("addr", addr.to_string().into()),
            Command::DraftOpen { path } | Command::DraftWrite { path } => {
                if let Some(p) = path {
                    put("path", p.clone().into());
                }
            }
            Command::Draft { entry } => {
                if let Some(e) = entry {
                    put("entry", e.clone().into());
                }
            }
            Command::DraftDiff | Command::DraftDiscard => {}
            Command::Define { entry, fields, replace } => {
                put("entry", entry.clone().into());
                put("fields", Value::Map(fields.clone()));
                if *replace {
                    put("replace", true.into());
                }
            }
            Command::DefineLookup { addr, kind, id } => {
                put("addr", addr.to_string().into());
                if let Some(k) = kind {
                    put("kind", k.name().into());
                }
                if let Some(i) = id {
                    put("id", i.clone().into());
                }
            }
            Command::SetLabel { entry, field, label } => {
                put("entry", entry.clone().into());
                if let Some(f) = field {
                    put("field", f.clone().into());
                }
                if let Some(l) = label {
                    put("label", l.clone().into());
                }
            }
            Command::AttachEvidence { entry, kind, src, label, result, field, measured } => {
                put("entry", entry.clone().into());
                put("kind", kind.clone().into());
                for (k, v) in [("src", src), ("label", label), ("result", result), ("field", field)] {
                    if let Some(v) = v {
                        put(k, v.clone().into());
                    }
                }
                if *measured {
                    put("measured", true.into());
                }
            }
            Command::DropEntry { entry } => put("entry", entry.clone().into()),
            Command::ReadHeat { lo, hi, undefined, limit } => {
                put_range(&mut put, lo, hi);
                if *undefined {
                    put("undefined", true.into());
                }
                if let Some(n) = limit {
                    put("limit", (*n).into());
                }
            }
            Command::DataInfo { lo, hi, window } => {
                put("lo", lo.to_string().into());
                put("hi", hi.to_string().into());
                if let Some(w) = window {
                    put("window", (*w).into());
                }
            }
            Command::Slice { addr, len } => {
                put("addr", addr.to_string().into());
                put("len", (*len).into());
            }
            Command::FindValue { op, width, signed } => {
                put("op", op.name().into());
                match op {
                    ValueOp::Equals(v) => put("value", (*v).into()),
                    ValueOp::Ratio { ratio, tolerance } => {
                        put("value", (*ratio).into());
                        put("tolerance", (*tolerance).into());
                    }
                    ValueOp::Between(a, b) => put("range", Value::List(vec![(*a).into(), (*b).into()])),
                    ValueOp::Start => {
                        put("width", if *width == 1 { "byte" } else { "word" }.into());
                        put("signed", (*signed).into());
                    }
                    _ => {}
                }
            }
            Command::CallGraph { addr, depth } => {
                put("addr", addr.to_string().into());
                put("depth", (*depth).into());
            }
            Command::Find { what, lo, hi, limit } => {
                match what {
                    FindWhat::Bytes(b) => put("bytes", b.clone().into()),
                    FindWhat::Value { value, scale, width, signed } => {
                        put("value", (*value).into());
                        if *scale != 1.0 {
                            put("scale", (*scale).into());
                        }
                        if *width != 1 {
                            put("width", (*width).into());
                        }
                        if *signed {
                            put("signed", true.into());
                        }
                    }
                    FindWhat::Text(t) => put("text", t.clone().into()),
                    FindWhat::Code(c) => put("code", c.clone().into()),
                }
                put_range(&mut put, lo, hi);
                if let Some(n) = limit {
                    put("limit", (*n).into());
                }
            }
            Command::Checksum { lo, hi } => put_range(&mut put, lo, hi),
            Command::Routine { source, max_seconds } => {
                match source {
                    RoutineSource::Text(t) => put("text", t.clone().into()),
                    RoutineSource::Builtin(b) => put("builtin", b.clone().into()),
                }
                if let Some(s) = max_seconds {
                    put("max_seconds", Value::Num(*s));
                }
            }
        }
        Value::Map(m)
    }

    /// Whether the command can change the session (the machine, the plant, inputs, edits or
    /// snapshots). Only these go into the command log; the rest only read. `engine` with no
    /// fields only reports.
    pub fn changes_state(&self) -> bool {
        match self {
            Command::Engine(s) => *s != EngineSettings::default(),
            Command::Notes { text } => text.is_some(),
            Command::ReadHeat { .. } | Command::DataInfo { .. } | Command::Find { .. } | Command::Checksum { .. } => false,
            // A slice and a call graph read the program database; a value search keeps its
            // candidates beside the machine and changes nothing in it.
            Command::Slice { .. } | Command::FindValue { .. } | Command::CallGraph { .. } => false,
            // They leave the machine as it was (a census runs sessions of its own).
            Command::Census { .. } | Command::Probe { .. } | Command::Sweep { .. } | Command::Axis { .. } => false,
            // The draft's reads, and writing it, are not logged; a measured attach is not either:
            // the probe it takes is not logged (it changes nothing), so a replay could not repeat
            // it, and the evidence keeps its own log.
            Command::Draft { .. } | Command::DraftDiff | Command::DraftWrite { .. } | Command::AttachEvidence { measured: true, .. } => false,
            // The draft's edits: a replay rebuilds the same draft (writing it is not replayed).
            Command::DraftOpen { .. }
            | Command::Define { .. }
            | Command::DefineLookup { .. }
            | Command::SetLabel { .. }
            | Command::AttachEvidence { measured: false, .. }
            | Command::DropEntry { .. }
            | Command::DraftDiscard => true,
            Command::Regions { .. } | Command::Inspect { .. } | Command::Bookmarks => false,
            Command::Bookmark { .. } | Command::Unbookmark { .. } => true,
            Command::Info
            | Command::Inputs
            | Command::Charge
            | Command::ChargeSectors
            | Command::Outputs { .. }
            | Command::Read { .. }
            | Command::ReadWord { .. }
            | Command::Edits
            | Command::Snapshots
            | Command::Diff { .. }
            | Command::Lookups
            | Command::LookupDetails { .. }
            | Command::Undefined { .. }
            | Command::Definition
            | Command::TableCells { .. }
            | Command::FunctionPoints { .. }
            | Command::Disassemble { .. }
            | Command::Operands { .. }
            | Command::Program
            | Command::Functions
            | Command::Function { .. }
            | Command::Xrefs { .. }
            | Command::RamVars
            | Command::CalReads
            | Command::Coverage { .. }
            | Command::Breakpoints
            | Command::Stack
            | Command::Eval { .. }
            | Command::LastWriter { .. }
            | Command::DebugLog { .. }
            | Command::Readings
            | Command::Codes
            | Command::StoredCodes
            | Command::Faults
            | Command::FaultTargets
            | Command::Log
            | Command::Phase { .. }
            | Command::ScpFrames { .. }
            | Command::ScanLinks
            | Command::ScanState
            | Command::DclFrames { .. }
            | Command::KamRead => false,
            Command::Load { .. }
            | Command::LoadAtRate { .. }
            | Command::Reset
            | Command::KeyCycle
            | Command::KamRestore { .. }
            | Command::Key { .. }
            | Command::Run(_)
            | Command::SetAd { .. }
            | Command::SetExt { .. }
            | Command::FaultAdd { .. }
            | Command::FaultClear { .. }
            | Command::SetHsi { .. }
            | Command::SetLsi { .. }
            | Command::SetTransponder { .. }
            | Command::SetPatsRoute { .. }
            | Command::StopHlosWrites { .. }
            | Command::ScpRequest { .. }
            | Command::Scan { .. }
            | Command::SetPipRpm { .. }
            | Command::SetHsiWave { .. }
            | Command::SetHsiPulse { .. }
            | Command::Plant(_)
            | Command::PlantFiles { .. }
            | Command::ChargePlant { .. }
            | Command::ChargeEngine { .. }
            | Command::ChargeFeedback { .. }
            | Command::WriteRam { .. }
            | Command::PokeCal { .. }
            | Command::SetCal { .. }
            | Command::RevertCal { .. }
            | Command::Remap { .. }
            | Command::FixChecksum { .. }
            | Command::SaveImage { .. }
            | Command::UndoEdits { .. }
            | Command::Snapshot { .. }
            | Command::Restore { .. }
            | Command::DropSnapshot { .. }
            | Command::Routine { .. }
            // Breakpoints and the like change what later runs do, so a replay needs them.
            | Command::Break { .. }
            | Command::Unbreak { .. }
            | Command::Watch { .. }
            | Command::Unwatch { .. }
            | Command::BreakOn { .. }
            | Command::Step { .. }
            | Command::StepOver { .. }
            | Command::StepOut { .. }
            | Command::RunTo { .. }
            | Command::TrackWrites { .. }
            | Command::TrackReads { .. }
            // Every DCL command but `dcl_frames` runs the machine (or changes the link).
            | Command::DclAttach
            | Command::DclDetach
            | Command::DclHandshake
            | Command::DclSend(_)
            | Command::DclCommand { .. }
            | Command::DclBaud { .. }
            | Command::DclPids { .. }
            | Command::DclFaults
            | Command::DclKoeo { .. } => true,
        }
    }

    /// The command's name in the protocol.
    pub fn name(&self) -> &'static str {
        match self {
            Command::Load { .. } | Command::LoadAtRate { .. } => "load",
            Command::Info => "info",
            Command::Reset => "reset",
            Command::KeyCycle => "key_cycle",
            Command::KamRead => "kam_read",
            Command::KamRestore { .. } => "kam_restore",
            Command::Key { .. } => "key",
            Command::Phase { .. } => "phase",
            Command::Run(_) => "run",
            Command::SetAd { .. } => "set_ad",
            Command::SetExt { .. } => "set_ext",
            Command::SetHsi { .. } => "set_hsi",
            Command::SetLsi { .. } => "set_lsi",
            Command::SetTransponder { .. } => "set_transponder",
            Command::SetPatsRoute { .. } => "set_pats_route",
            Command::StopHlosWrites { .. } => "stop_hlos_writes",
            Command::ScpRequest { .. } => "scp_request",
            Command::ScpFrames { .. } => "scp_frames",
            Command::ScanLinks => "scan_links",
            Command::ScanState => "scan_state",
            Command::Scan { request, .. } => {
                use crate::session::ScanRequest as R;
                match request {
                    R::Connect(_) => "scan_connect",
                    R::Disconnect => "scan_disconnect",
                    R::Live { .. } => "scan_live",
                    R::Codes(_) => "scan_codes",
                    R::Clear => "scan_clear",
                    R::FreezeFrame => "scan_freeze",
                    R::SelfTest(_) => "scan_self_test",
                    R::Raw(_) => "scan_raw",
                    R::Stop => "scan_stop",
                }
            }
            Command::StoredCodes => "stored_codes",
            Command::FaultAdd { .. } => "fault_add",
            Command::FaultClear { .. } => "fault_clear",
            Command::Faults => "faults",
            Command::FaultTargets => "fault_targets",
            Command::SetPipRpm { .. } => "set_pip_rpm",
            Command::SetHsiWave { .. } => "set_hsi_wave",
            Command::SetHsiPulse { .. } => "set_hsi_pulse",
            Command::Inputs => "inputs",
            Command::Outputs { .. } => "outputs",
            Command::Plant(_) => "plant",
            Command::PlantFiles { .. } => "plant_files",
            Command::ChargePlant { .. } => "charge_plant",
            Command::ChargeEngine { .. } => "charge_engine",
            Command::ChargeFeedback { .. } => "charge_feedback",
            Command::Charge => "charge",
            Command::ChargeSectors => "charge_sectors",
            Command::Engine(_) => "engine",
            Command::Read { .. } => "read",
            Command::ReadWord { .. } => "read_word",
            Command::WriteRam { .. } => "write_ram",
            Command::PokeCal { .. } => "poke_cal",
            Command::SetCal { .. } => "set_cal",
            Command::RevertCal { .. } => "revert_cal",
            Command::Remap { .. } => "remap",
            Command::FixChecksum { .. } => "fix_checksum",
            Command::SaveImage { .. } => "save_image",
            Command::Edits => "edits",
            Command::UndoEdits { .. } => "undo_edits",
            Command::Snapshot { .. } => "snapshot",
            Command::Restore { .. } => "restore",
            Command::DropSnapshot { .. } => "drop_snapshot",
            Command::Snapshots => "snapshots",
            Command::Diff { .. } => "diff",
            Command::Lookups => "lookups",
            Command::LookupDetails { .. } => "lookup_details",
            Command::Undefined { .. } => "undefined",
            Command::Definition => "definition",
            Command::TableCells { .. } => "table_cells",
            Command::FunctionPoints { .. } => "function_points",
            Command::Disassemble { .. } => "disassemble",
            Command::Operands { .. } => "operands",
            Command::Program => "program",
            Command::Functions => "functions",
            Command::Function { .. } => "function",
            Command::Xrefs { .. } => "xrefs",
            Command::RamVars => "ram_vars",
            Command::CalReads => "cal_reads",
            Command::Coverage { .. } => "coverage",
            Command::Break { .. } => "break",
            Command::Unbreak { .. } => "unbreak",
            Command::Watch { .. } => "watch",
            Command::Unwatch { .. } => "unwatch",
            Command::BreakOn { .. } => "break_on",
            Command::Breakpoints => "breakpoints",
            Command::Step { .. } => "step",
            Command::StepOver { .. } => "step_over",
            Command::StepOut { .. } => "step_out",
            Command::RunTo { .. } => "run_to",
            Command::Stack => "stack",
            Command::Eval { .. } => "eval",
            Command::LastWriter { .. } => "last_writer",
            Command::DebugLog { .. } => "debug_log",
            Command::TrackWrites { .. } => "track_writes",
            Command::TrackReads { .. } => "track_reads",
            Command::Regions { .. } => "regions",
            Command::Inspect { .. } => "inspect",
            Command::Bookmark { .. } => "bookmark",
            Command::Unbookmark { .. } => "unbookmark",
            Command::Bookmarks => "bookmarks",
            Command::Notes { .. } => "notes",
            Command::ReadHeat { .. } => "read_heat",
            Command::Census { .. } => "census",
            Command::Probe { .. } => "probe",
            Command::Sweep { .. } => "sweep",
            Command::Axis { .. } => "axis",
            Command::DraftOpen { .. } => "draft_open",
            Command::Draft { .. } => "draft",
            Command::Define { .. } => "define",
            Command::DefineLookup { .. } => "define_lookup",
            Command::SetLabel { .. } => "set_label",
            Command::AttachEvidence { .. } => "attach_evidence",
            Command::DropEntry { .. } => "drop_entry",
            Command::DraftDiff => "draft_diff",
            Command::DraftWrite { .. } => "draft_write",
            Command::DraftDiscard => "draft_discard",
            Command::DataInfo { .. } => "data_info",
            Command::Find { .. } => "find",
            Command::Slice { .. } => "slice",
            Command::FindValue { .. } => "find_value",
            Command::CallGraph { .. } => "callgraph",
            Command::Checksum { .. } => "checksum",
            Command::Readings => "readings",
            Command::Codes => "codes",
            Command::Routine { .. } => "routine",
            Command::Log => "log",
            Command::DclAttach => "dcl_attach",
            Command::DclDetach => "dcl_detach",
            Command::DclHandshake => "dcl_handshake",
            Command::DclSend(_) => "dcl_send",
            Command::DclCommand { .. } => "dcl_command",
            Command::DclBaud { .. } => "dcl_baud",
            Command::DclPids { .. } => "dcl_pids",
            Command::DclFaults => "dcl_faults",
            Command::DclKoeo { .. } => "dcl_koeo",
            Command::DclFrames { .. } => "dcl_frames",
        }
    }
}

/// The protocol name of an engine mode.
pub fn mode_name(m: EngineMode) -> &'static str {
    match m {
        EngineMode::Off => "off",
        EngineMode::Crank => "crank",
        EngineMode::Run => "run",
    }
}

/// A scan request's fields as the bench writes them.
fn scan_fields(r: &crate::session::ScanRequest, put: &mut dyn FnMut(&str, Value)) {
    use crate::session::{CodeClass, RawRequest, ScanRequest as R, SelfTestKind};
    match r {
        R::Connect(k) => put("link", k.name().into()),
        R::Live { pids, repeat } => {
            if !pids.is_empty() {
                put("pids", Value::List(pids.iter().map(|p| (*p).into()).collect()));
            }
            if *repeat {
                put("repeat", true.into());
            }
        }
        R::Codes(c) => put(
            "class",
            match c {
                CodeClass::Stored => "stored",
                CodeClass::Pending => "pending",
                CodeClass::OnDemand => "on_demand",
            }
            .into(),
        ),
        R::SelfTest(k) => put("test", if *k == SelfTestKind::Koeo { "koeo" } else { "koer" }.into()),
        R::Raw(RawRequest::Dcl { code, nibble, param }) => {
            put("code", (*code).into());
            put("nibble", (*nibble).into());
            put("param", (*param).into());
        }
        R::Raw(RawRequest::Scp { request, wait_s }) => super::scp_link::request_fields(request, Some(*wait_s), put),
        R::Disconnect | R::Clear | R::FreezeFrame | R::Stop => {}
    }
}
