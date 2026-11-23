//! The command layer: one [`Session`] owns a machine and answers [`Command`]s with plain data.
//!
//! Every front end (the `eec-bench` JSON CLI now; an MCP server and the UI later) drives the
//! emulator through [`Session::execute`], so they cannot drift apart
//! (`docs/plans/definition-workbench.md`, design principle 1). The core stays dependency-free:
//! a [`Value`] is numbers, strings, lists and ordered maps, and the front end serialises it.
//!
//! What a session holds:
//! - the loaded image (kept untouched) and the machine built from it ([`Cpu`]);
//! - the plant: nothing, the strategy's bench, or the engine simulator ([`Plant`]);
//! - a [`TableCursor`] that sees every instruction before it runs, so lookups are recorded;
//! - the harness inputs (A/D counts, HSI pin levels, square waves such as PIP), which survive a
//!   reset;
//! - the calibration edits made with `poke_cal`, each with its old and new bytes;
//! - a bounded history of the module's outputs (LSO port changes, HSO commands);
//! - named snapshots of all of the above;
//! - the command log: every state-changing command since the load, as [`Command::to_value`]
//!   writes it, so a front end can save it and replay it into a fresh session.
//! - the count of executions per address since the load (for `coverage`), and the image's
//!   program database (`crate::program`), built from the image as loaded on first use.
//!
//! Invariants:
//! - **The ROM in the machine is always the loaded image plus the edit record.** A reset rebuilds
//!   the machine from the image and re-applies the edits; a snapshot carries the edit record with
//!   it, so a restore puts the ROM and the record back together.
//! - **Deterministic.** The same commands from the same image give identical responses. Maps keep
//!   their insertion order, no response carries wall-clock time, and non-finite numbers become
//!   [`Value::Null`]. The command log replayed from the same image gives the same machine.
//! - **Errors are values.** A bad argument or a command that does not apply returns `Err(text)`;
//!   nothing panics on input.
//!
//! Strategy guard: the image's identity ([`identity::identify`]) is computed once per load and
//! matched against the session's strategy ledgers ([`Registry::match_image`]; the built-in ones
//! unless the front end loaded a directory first). Only a ledger verified for the image's strategy
//! key applies; its profile's capabilities gate the strategy-specific features (the Keep-Alive
//! Memory range for `key_cycle`, the module's readings and trouble codes, the bench and engine
//! plants), so the RAM addresses and pins these features use are the ledger's for every image
//! they apply to. A feature whose capability the image's ledger lacks is refused with one text
//! (`Registry::refusal`). An image whose code is close to a ledger's strategy (a patched copy such
//! as A9L2) is reported as related by `info` and `definition`, and gets none of them.
//! A stub ledger (identity, members, vehicles and features, no capability) names the image's
//! strategy and gates nothing; the definition match is computed as if it were absent. The
//! queries [`Session::strategies_value`] and [`Session::strategy_value`] list and describe every
//! strategy of the registry, with or without an image.
//!
//! The DCL link (`docs/plans/dcl.md`): with a DCL profile (`[dcl]`, capability `dcl`),
//! `dcl_attach` fits the CART on the module and plugs a host into its wire ([`crate::dcl`]); the
//! `dcl_*` commands then talk to the strategy as a tester would (handshake, raw messages,
//! commands, PID values with their units, codes, KOEO and KOER, decoded through the profile). The link lives
//! in the session state, so snapshots and replays carry it, and the client runs the machine
//! through the same loop as `run` (plant, table cursor, output harvest).

use crate::cpu::{Cpu, CpuKind, Event};
use crate::dcl::{self, BlockRec, Dcl, DclError, Numberless, Plan, Slot, Token};
use crate::engine::{A9lReadings, Control, EngineMode, EngineSim, IgnitionChoice};
use crate::harness::{A9lBench, InputModel};
use crate::details::{self, LookupKind};
use crate::identity;
use crate::ledger::{Capability, DclProfile, DclRelease, DclReply, DclSti, LedgerMatch, Profile, Registry, StrategyLedger};
use crate::machine_with_rom;
use crate::periph::{HsoEvent, PortChange, STATES_PER_SECOND};
use crate::debug::{self, Breakpoint, Debugger, Expr, Stop, Template, WatchOn, Watchpoint};
use crate::census;
use crate::datainfo;
use crate::draft::{self, Draft};
use crate::caldiff::{self, CalSide, EntryDiff, Values};
use crate::codediff::{CodeCompare, LineKind, Side};
use crate::compare::{self as cmp, DiffKind};
use crate::notes::{self, Notes};
use crate::program::Program;
use crate::regions::{Region, RegionKind, RegionMap};
use crate::phase::{self, PhaseProfile, PhaseReadout, PhaseTracker, Sampler, StartPhase};
use crate::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, PowerEvent, Release};
use crate::routine::{self, LogKind, RoutineHost, RoutineRun, RunStatus};
use crate::sto::{self, StoBlock};
use crate::tables::{self, Definition, DefinitionMatch, TableCursor, Width};
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::path::Path;

// ------------------------------------------------------------------------------ values

/// A response value: plain data a front end can serialise (JSON, MCP, or a UI table).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    /// Always finite (`From<f64>` maps NaN and infinities to `Null`).
    Num(f64),
    Str(String),
    List(Vec<Value>),
    /// Keys in a fixed order, so responses compare and print the same way every time.
    Map(Vec<(String, Value)>),
}

impl Value {
    /// The value as JSON text (one line).
    pub fn json(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Num(f) => {
                let t = f.to_string();
                if t.contains(['.', 'e', 'E']) { t } else { t + ".0" }
            }
            Value::Str(s) => {
                let mut o = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => o.push_str("\\\""),
                        '\\' => o.push_str("\\\\"),
                        '\n' => o.push_str("\\n"),
                        '\t' => o.push_str("\\t"),
                        '\r' => o.push_str("\\r"),
                        c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                        c => o.push(c),
                    }
                }
                o.push('"');
                o
            }
            Value::List(l) => format!("[{}]", l.iter().map(Value::json).collect::<Vec<_>>().join(",")),
            Value::Map(m) => format!("{{{}}}", m.iter().map(|(k, v)| format!("{}:{}", Value::Str(k.clone()).json(), v.json())).collect::<Vec<_>>().join(",")),
        }
    }

    /// The field `key` of a map.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Int(i) => Some(i as f64),
            Value::Num(x) => Some(x),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            Value::Int(i) => Some(i),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}
impl From<f64> for Value {
    fn from(x: f64) -> Value {
        if x.is_finite() { Value::Num(x) } else { Value::Null }
    }
}
macro_rules! value_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Value {
            fn from(i: $t) -> Value {
                Value::Int(i as i64)
            }
        }
    )*};
}
value_from_int!(u8, u16, u32, u64, usize, i8, i16, i32, i64);
impl From<String> for Value {
    fn from(s: String) -> Value {
        Value::Str(s)
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::Str(s.into())
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(o: Option<T>) -> Value {
        o.map_or(Value::Null, Into::into)
    }
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(v: Vec<T>) -> Value {
        Value::List(v.into_iter().map(Into::into).collect())
    }
}

/// An ordered map from `(key, value)` pairs.
/// A map from a list of pairs of any length.
fn map_value(pairs: Vec<(&str, Value)>) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn map<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// An address as the corpus writes it: `"0x9574"`.
/// Puts `k` as an address when it is given.
fn opt_addr(put: &mut impl FnMut(&str, Value), k: &str, a: Option<u16>) {
    if let Some(a) = a {
        put(k, hex(a));
    }
}

pub fn hex(addr: u16) -> Value {
    Value::Str(format!("0x{addr:04X}"))
}

/// The result of a command: data, or an error message.
pub type Response = Result<Value, String>;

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
    /// 0 = neutral, 1-5.
    pub gear: Option<u8>,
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

/// A command. See `emulator/bench/README.md` for each one with an example.
/// A `find_value` step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScanOp {
    Start,
    Changed,
    Unchanged,
    Increased,
    Decreased,
    /// The value now is this (raw).
    Equals(f64),
    /// The value now is this many times the last (within `tolerance`, relative).
    Ratio { ratio: f64, tolerance: f64 },
    /// The value now is in this raw range (inclusive).
    Between(f64, f64),
}

impl ScanOp {
    pub fn name(self) -> &'static str {
        match self {
            ScanOp::Start => "start",
            ScanOp::Changed => "changed",
            ScanOp::Unchanged => "unchanged",
            ScanOp::Increased => "increased",
            ScanOp::Decreased => "decreased",
            ScanOp::Equals(_) => "equals",
            ScanOp::Ratio { .. } => "ratio",
            ScanOp::Between(..) => "between",
        }
    }

    /// Whether a candidate whose value was `last` and is `now` stays.
    pub fn keeps(self, last: i64, now: i64) -> bool {
        match self {
            ScanOp::Start => true,
            ScanOp::Changed => now != last,
            ScanOp::Unchanged => now == last,
            ScanOp::Increased => now > last,
            ScanOp::Decreased => now < last,
            ScanOp::Equals(v) => now as f64 == v,
            ScanOp::Ratio { ratio, tolerance } => last != 0 && ((now as f64 / last as f64) / ratio - 1.0).abs() <= tolerance,
            ScanOp::Between(a, b) => (now as f64) >= a && (now as f64) <= b,
        }
    }
}

/// The candidates of a `find_value` search.
#[derive(Clone, Debug)]
struct ValueScan {
    width: u8,
    signed: bool,
    /// (address, value at the last step).
    cands: Vec<(u16, i64)>,
    steps: u32,
}

/// How `view_as` shows bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Table,
    Curve,
    Words,
}

impl ViewKind {
    pub fn name(self) -> &'static str {
        match self {
            ViewKind::Table => "table",
            ViewKind::Curve => "curve",
            ViewKind::Words => "words",
        }
    }
    pub fn parse(s: &str) -> Option<ViewKind> {
        [ViewKind::Table, ViewKind::Curve, ViewKind::Words].into_iter().find(|k| k.name() == s)
    }
}

/// Which conditions a census runs: the bench with raw inputs (the hand censuses' seven), the
/// engine simulator (needs an engine profile), or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CensusPlant {
    #[default]
    Bench,
    Engine,
    Both,
}

impl CensusPlant {
    pub fn name(self) -> &'static str {
        match self {
            CensusPlant::Bench => "bench",
            CensusPlant::Engine => "engine",
            CensusPlant::Both => "both",
        }
    }
    pub fn parse(s: &str) -> Option<CensusPlant> {
        [CensusPlant::Bench, CensusPlant::Engine, CensusPlant::Both].into_iter().find(|p| p.name() == s)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Load an image (32K, 56K or 64K). Clears the plant, inputs, edits, snapshots and the
    /// command log. `path` is the file as the front end was given it (the log records it, with a
    /// hash of `image`); `info` shows its last component as the name.
    Load { path: String, image: Vec<u8> },
    Info,
    /// Power-on reset: the machine is rebuilt from the image with the edits re-applied. Inputs
    /// and the plant stay; a running engine stops.
    Reset,
    /// Power off and on keeping Keep-Alive Memory (the key-cycle profile's range).
    KeyCycle,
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
    SetHsi { pins: u8 },
    /// A PIP square wave on HSI0 for `rpm`, with `pips_per_rev` pulses per crankshaft
    /// revolution (default: the engine profile's `pips_per_rev`, else [`default_pips_per_rev`]).
    SetPipRpm { rpm: f64, pips_per_rev: Option<u8> },
    /// A square wave of `hz` on HSI pin `pin` (0 turns it off).
    SetHsiWave { pin: u8, hz: f64 },
    /// The inputs as set and as the module sees them.
    Inputs,
    /// The module's recent outputs: the last `last` LSO changes and HSO commands.
    Outputs { last: Option<usize> },
    Plant(PlantKind),
    /// Change engine controls (and report the engine's state). Needs the engine plant.
    Engine(EngineSettings),
    Read { addr: u16, len: u16 },
    ReadWord { addr: u16 },
    /// Write RAM (0x0010 up to the ROM). Not recorded as an edit.
    WriteRam { addr: u16, bytes: Vec<u8> },
    /// Change ROM bytes (a calibration edit), recorded with the old bytes.
    PokeCal { addr: u16, bytes: Vec<u8> },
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
    Disassemble { addr: u16, count: u16 },
    /// The program database's summary (`crate::program`, analysis-workbench.md AN0): counts,
    /// base registers, lookup routines and roots. 8061 images only.
    Program,
    /// Every function the program database found.
    Functions,
    /// One function by its entry: blocks, calls, callers, and the memory it reads and writes.
    Function { addr: u16 },
    /// The references to `addr..addr + len`, and those the instruction at `addr` makes.
    Xrefs { addr: u16, len: u16 },
    /// Every RAM, register and SFR address the code accesses.
    RamVars,
    /// The calibration (ROM data) addresses the code reads through a resolved address: scalars
    /// and flags.
    CalReads,
    /// How much of the program the runs since the load executed; lists with `details`.
    Coverage { details: bool },
    /// Sets (or replaces) a breakpoint (`crate::debug`): stops `run` and the steps before the
    /// instruction at `addr`; with `log`, writes a line to the debug log instead of stopping.
    Break { addr: u16, condition: Option<String>, log: Option<String>, temporary: bool, ignore: u64 },
    /// Removes the breakpoint at `addr`, or every breakpoint.
    Unbreak { addr: Option<u16> },
    /// Sets (or replaces) a watchpoint on `addr..addr + len`: stops after an instruction that
    /// accesses it the way `on` says.
    Watch { addr: u16, len: u16, on: WatchOn, condition: Option<String> },
    /// Removes the watchpoints starting at `addr`, or every watchpoint.
    Unwatch { addr: Option<u16> },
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
    RunTo { addr: u16, max_seconds: Option<f64> },
    /// The call stack: return addresses on the stack, with their calls and functions.
    Stack,
    /// The value of an expression now (`crate::debug::Expr`).
    Eval { expr: String },
    /// The last instruction that wrote each byte of `addr..addr + len` (below 0x2000).
    LastWriter { addr: u16, len: u16 },
    /// The lines log points wrote (the last `last`, default all kept).
    DebugLog { last: Option<usize> },
    /// Keep the last writer of every byte below 0x2000 from the next run on (`on`), or stop
    /// keeping it (the record is dropped). It is kept anyway while a breakpoint, watchpoint or
    /// interrupt stop is set.
    TrackWrites { on: bool },
    /// Counts data reads per address from the next run on (the read heat), or stops counting
    /// (the counts so far are kept until the next load).
    TrackReads { on: bool },
    /// The ROM bytes the strategy has read as data since the load, in runs with the region that
    /// owns each: how many are in ledger entries, and the runs no entry covers.
    ReadHeat { lo: Option<u16>, hi: Option<u16>, limit: Option<u32> },
    /// Entropy, byte classes and read heat per `window` bytes of `lo..=hi` (default the image),
    /// and the byte histogram of the range.
    DataInfo { lo: Option<u16>, hi: Option<u16>, window: Option<u32> },
    /// Finds a pattern in `lo..=hi` (default the image), or in a ledger entry's bytes.
    Find { pattern: datainfo::Pattern, lo: Option<u16>, hi: Option<u16>, entry: Option<String>, limit: Option<u32> },
    /// The image's own checksum (the word sum over its range, now, edits included), the hashes and
    /// ids, and with `lo`/`hi` the sums of that range.
    Checksum { lo: Option<u16>, hi: Option<u16> },
    /// `lo..=hi` seen as a table (with the column count guessed from the run, the code or the
    /// bytes when `cols` is not given), a curve of byte or word pairs, or words (HX3).
    ViewAs { lo: u16, hi: u16, view: ViewKind, cols: Option<u16>, signed: bool, word: bool, y_signed: bool },
    /// The backward slice of the `len` bytes at `addr` (a RAM variable): the instructions that
    /// compute it and the calibration they read, from the code alone (AN1).
    Slice { addr: u16, len: u8 },
    /// A RAM value search over time (AN1): `start` takes every register and RAM location of a
    /// width as candidates; each later op keeps those whose value now passes it against their
    /// value at the last op.
    FindValue { op: ScanOp, width: u8, signed: bool },
    /// The region map (`crate::regions`) over `lo..=hi`: what every byte is.
    Regions { lo: u16, hi: u16 },
    /// The data inspector at `addr`: the byte read every way, the region and entry it belongs
    /// to with the value in units, the instruction there, its last writer and execution count.
    Inspect { addr: u16 },
    /// Adds (or replaces, by id) a bookmark in the strategy's notes (`crate::notes`).
    Bookmark { id: Option<String>, name: String, addr: u16, len: u16, comment: String, color: Option<String>, this_calibration: bool },
    Unbookmark { id: String },
    Bookmarks,
    /// The notes as `notes.toml` text; with `text`, replaces them from that text first.
    Notes { text: Option<String> },
    /// Loads a second image to compare the loaded one with (`crate::compare`), into a session of
    /// its own with the same ledgers.
    CompareLoad { path: String, image: Vec<u8> },
    /// The bytes that differ between the loaded image (as edited) and the compared one, aligned.
    /// `mask_header`: leave out the image header (the checksum fix); `mask_fill`: leave out bytes
    /// only one side has that are fill there, and changed bytes that are fill on both sides;
    /// `masks`: more ranges to leave out (inclusive; loaded-image addresses, compared-image
    /// addresses for bytes only it has); at most `limit` ranges listed.
    CompareBytes { mask_header: bool, mask_fill: bool, masks: Vec<(u16, u16)>, limit: usize },
    /// The regions of the loaded image with differences in them, and the compared image's
    /// regions with bytes only it has.
    CompareRegions { mask_header: bool, mask_fill: bool, masks: Vec<(u16, u16)> },
    /// The two images' functions matched (`crate::codediff`): how many matched in each round,
    /// and each pair with its similarity, at most `limit` rows. `filter`: "all", "changed"
    /// (pairs whose code differs), "same", or "only" (functions on one side only).
    CompareFunctions { filter: String, limit: usize },
    /// The aligned disassembly of the loaded image's function at `a` (its entry, or an address
    /// inside it) and its match.
    CompareFunction { a: u16 },
    /// Every table, curve, scalar and flag either image's ledger names, where it is in the other
    /// (`crate::caldiff`: same entry, byte alignment, or matched code) and how many of its
    /// elements differ. `filter`: "changed", "all", or "missing" (found on one side only).
    CompareCal { filter: String, limit: usize },
    /// One entry's values on both sides in units (`table.spark_base`).
    CompareEntry { entry: String },
    /// Copies B's bytes of `entries` (or of every entry that differs, with `changed`) into the
    /// loaded image at its own addresses, as `poke_cal` edits (logged as those edits).
    CompareCopy { entries: Vec<String>, changed: bool },
    /// The lookup census (`crate::census`): runs the standard conditions (or those named), each in
    /// a session of its own on this image and its edits, and lists every lookup read with the
    /// conditions that read it, and the lookup calls none reached. `wiring` fills in the inputs
    /// the strategy's ledger does not wire.
    Census { wiring: census::Wiring, conditions: Vec<String>, plant: CensusPlant, heat: bool },
    /// An A/B experiment from the machine as it is (analysis-workbench §4.2): runs `seconds`
    /// as it is, and again after the `change` commands (`poke_cal`, `set_ad`, `write_ram`, ...),
    /// and gives each `watch` expression in both runs. The machine is left as it was.
    Probe { change: Vec<Command>, watch: Vec<String>, seconds: f64 },
    /// Steps `input` (an A/D channel's counts) from `from` to `to` in `steps` steps, each from the
    /// machine as it is, runs `seconds`, and gives each `watch` expression with a straight-line
    /// fit. The machine is left as it was.
    Sweep { channel: u8, from: u16, to: u16, steps: u16, watch: Vec<String>, seconds: f64 },
    /// A table's axes from the normalisers that feed its row and column (§4.2): the curve each
    /// position comes from, and the input values where the position is a whole row or column.
    /// The table must have been read since the load.
    Axis { addr: u16 },
    /// Opens a draft of a strategy ledger (analysis-workbench LW2, §4.3): the file at `path`, or
    /// the ledger verified for the loaded image. Refused while another draft has changes.
    DraftOpen { path: Option<String> },
    /// The draft's status: entries changed, problems, logs waiting to be written; with `entry`,
    /// that entry's keys as the draft has them.
    Draft { entry: Option<String> },
    /// Defines or changes the entry `kind.id`: each field set, a null removing the key; with
    /// `replace`, the entry is written afresh from `fields`.
    Define { entry: String, fields: Vec<(String, Value)>, replace: bool },
    /// Defines the table or curve at `addr` from the run's lookup record: its address and layout,
    /// labelled FACT by the record's `lookup` evidence, the rest for the author.
    DefineLookup { addr: u16, kind: Option<LookupKind>, id: Option<String> },
    /// Sets an entry's label, or a field's (`label` null removes the field's).
    SetLabel { entry: String, field: Option<String>, label: Option<String> },
    /// Appends evidence to an entry. With `measured`, the last probe, sweep or axis run is the
    /// evidence: its command log is written beside the census and its result is the `expect`
    /// that `reverify` checks.
    AttachEvidence { entry: String, kind: String, src: Option<String>, label: Option<String>, result: Option<String>, field: Option<String>, measured: bool },
    /// Removes an entry from the draft.
    DropEntry { entry: String },
    /// The draft's changes as unified-diff hunks against the file.
    DraftDiff,
    /// Writes the draft (and its evidence logs); refused while the draft has problems.
    DraftWrite { path: Option<String> },
    /// Closes the draft without writing it.
    DraftDiscard,
    /// Makes the draft this whole text (the live editor): sections whose keys differ are changed,
    /// missing ones dropped, new ones added. A syntax error leaves the draft as it was.
    DraftText { text: String },
    /// While on, the draft (when it loads) names the image's tables, curves and regions in place
    /// of the verified ledger: `regions`, `lookups`, `undefined`, `definition`, `lookup_details`
    /// and everything built on the region map. Only for an image of the draft's strategy.
    DraftPreview { on: bool },
    A9lReadings,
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
fn identity_value(id: &identity::Identity) -> Value {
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
fn match_value(m: &DefinitionMatch) -> Value {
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
fn byte_list(bytes: &[u8]) -> Value {
    Value::List(bytes.iter().map(|&b| Value::Int(b as i64)).collect())
}

impl Command {
    /// The command as a request: `{"cmd": name, field: value, ...}` with the field names and value
    /// forms the JSON front end parses (`emulator/bench`), so `parse(to_value(c)) == c`. `load`
    /// gives the path as given and the image's [`image_hash`] instead of the bytes. Optional
    /// fields appear only when set; addresses are `"0x...."` strings.
    pub fn to_value(&self) -> Value {
        let mut m: Vec<(String, Value)> = vec![("cmd".into(), self.name().into())];
        let mut put = |k: &str, v: Value| m.push((k.to_string(), v));
        match self {
            Command::Load { path, image } => {
                put("path", path.clone().into());
                put("image_hash", image_hash(image).into());
            }
            Command::Info
            | Command::Reset
            | Command::KeyCycle
            | Command::Inputs
            | Command::Edits
            | Command::Snapshots
            | Command::Lookups
            | Command::Definition
            | Command::Program
            | Command::Functions
            | Command::RamVars
            | Command::CalReads
            | Command::Breakpoints
            | Command::Stack
            | Command::Bookmarks
            | Command::A9lReadings
            | Command::Codes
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
            Command::SetAd { channel, counts } => {
                put("channel", (*channel).into());
                put("counts", (*counts).into());
            }
            Command::SetHsi { pins } => put("pins", (*pins).into()),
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
            Command::Outputs { last } => {
                if let Some(n) = last {
                    put("last", (*n).into());
                }
            }
            Command::Plant(kind) => put("plant", kind.name().into()),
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
                put("addr", hex(*addr));
                put("len", (*len).into());
            }
            Command::ReadWord { addr } => put("addr", hex(*addr)),
            Command::WriteRam { addr, bytes } | Command::PokeCal { addr, bytes } => {
                put("addr", hex(*addr));
                put("bytes", byte_list(bytes));
            }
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
                put("addr", hex(*addr));
                put("count", (*count).into());
            }
            Command::Function { addr } => put("addr", hex(*addr)),
            Command::Xrefs { addr, len } => {
                put("addr", hex(*addr));
                put("len", (*len).into());
            }
            Command::Coverage { details } => put("details", (*details).into()),
            Command::Break { addr, condition, log, temporary, ignore } => {
                put("addr", hex(*addr));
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
                    put("addr", hex(*a));
                }
            }
            Command::Watch { addr, len, on, condition } => {
                put("addr", hex(*addr));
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
                put("addr", hex(*addr));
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
            Command::ReadHeat { lo, hi, limit } => {
                opt_addr(&mut put, "lo", *lo);
                opt_addr(&mut put, "hi", *hi);
                if let Some(l) = limit {
                    put("limit", (*l).into());
                }
            }
            Command::DataInfo { lo, hi, window } => {
                opt_addr(&mut put, "lo", *lo);
                opt_addr(&mut put, "hi", *hi);
                if let Some(w) = window {
                    put("window", (*w).into());
                }
            }
            Command::Find { pattern, lo, hi, entry, limit } => {
                match pattern {
                    datainfo::Pattern::Bytes(b) => put("bytes", b.iter().map(|x| x.map_or("??".to_string(), |v| format!("{v:02X}"))).collect::<Vec<_>>().join(" ").into()),
                    datainfo::Pattern::Text(t) => put("text", t.clone().into()),
                    datainfo::Pattern::Code(c) => put("code", c.clone().into()),
                    datainfo::Pattern::Value { raw, width, signed } => {
                        put("raw", (*raw).into());
                        put("width", if *width == 1 { "byte" } else { "word" }.into());
                        put("signed", (*signed).into());
                    }
                }
                opt_addr(&mut put, "lo", *lo);
                opt_addr(&mut put, "hi", *hi);
                if let Some(e) = entry {
                    put("entry", e.clone().into());
                }
                if let Some(l) = limit {
                    put("limit", (*l).into());
                }
            }
            Command::Checksum { lo, hi } => {
                opt_addr(&mut put, "lo", *lo);
                opt_addr(&mut put, "hi", *hi);
            }
            Command::Slice { addr, len } => {
                put("addr", hex(*addr));
                put("len", (*len).into());
            }
            Command::FindValue { op, width, signed } => {
                put("op", op.name().into());
                match op {
                    ScanOp::Equals(v) => put("value", (*v).into()),
                    ScanOp::Ratio { ratio, tolerance } => {
                        put("value", (*ratio).into());
                        put("tolerance", (*tolerance).into());
                    }
                    ScanOp::Between(a, b) => put("range", Value::List(vec![(*a).into(), (*b).into()])),
                    ScanOp::Start => {
                        put("width", if *width == 1 { "byte" } else { "word" }.into());
                        put("signed", (*signed).into());
                    }
                    _ => {}
                }
            }
            Command::ViewAs { lo, hi, view, cols, signed, word, y_signed } => {
                put("lo", hex(*lo));
                put("hi", hex(*hi));
                put("as", view.name().into());
                if let Some(c) = cols {
                    put("cols", (*c).into());
                }
                put("signed", (*signed).into());
                if *view == ViewKind::Curve {
                    put("width", if *word { "word" } else { "byte" }.into());
                    put("y_signed", (*y_signed).into());
                }
            }
            Command::Regions { lo, hi } => {
                put("lo", hex(*lo));
                put("hi", hex(*hi));
            }
            Command::Inspect { addr } => put("addr", hex(*addr)),
            Command::Bookmark { id, name, addr, len, comment, color, this_calibration } => {
                if let Some(i) = id {
                    put("id", i.clone().into());
                }
                put("name", name.clone().into());
                put("addr", hex(*addr));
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
            Command::CompareLoad { path, image } => {
                put("path", path.clone().into());
                put("image_hash", image_hash(image).into());
            }
            Command::CompareBytes { mask_header, mask_fill, masks, limit } => {
                put("mask_header", (*mask_header).into());
                put("mask_fill", (*mask_fill).into());
                put("masks", mask_list(masks));
                put("limit", (*limit).into());
            }
            Command::CompareFunctions { filter, limit } => {
                put("filter", filter.clone().into());
                put("limit", (*limit).into());
            }
            Command::CompareFunction { a } => put("a", hex(*a)),
            Command::CompareCal { filter, limit } => {
                put("filter", filter.clone().into());
                put("limit", (*limit).into());
            }
            Command::CompareEntry { entry } => put("entry", entry.clone().into()),
            Command::CompareCopy { entries, changed } => {
                put("entries", Value::List(entries.iter().map(|e| e.clone().into()).collect()));
                put("changed", (*changed).into());
            }
            Command::CompareRegions { mask_header, mask_fill, masks } => {
                put("mask_header", (*mask_header).into());
                put("mask_fill", (*mask_fill).into());
                put("masks", mask_list(masks));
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
            Command::Axis { addr } => put("addr", hex(*addr)),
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
            Command::DraftText { text } => put("text", text.clone().into()),
            Command::DraftPreview { on } => put("on", (*on).into()),
            Command::Define { entry, fields, replace } => {
                put("entry", entry.clone().into());
                put("fields", Value::Map(fields.clone()));
                if *replace {
                    put("replace", true.into());
                }
            }
            Command::DefineLookup { addr, kind, id } => {
                put("addr", hex(*addr));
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
            Command::Census { wiring, conditions, plant, heat } => {
                if *plant != CensusPlant::Bench {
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
            Command::Info
            | Command::Inputs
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
            | Command::Regions { .. }
            | Command::Inspect { .. }
            | Command::Bookmarks
            | Command::CompareBytes { .. }
            | Command::CompareRegions { .. }
            | Command::CompareFunctions { .. }
            | Command::CompareFunction { .. }
            | Command::CompareCal { .. }
            | Command::CompareEntry { .. }
            // Logged as the poke_cal edits it makes, so a replay needs no second image.
            | Command::CompareCopy { .. }
            | Command::Census { .. }
            | Command::ReadHeat { .. }
            | Command::DataInfo { .. }
            | Command::Find { .. }
            | Command::Checksum { .. }
            | Command::ViewAs { .. }
            | Command::Slice { .. }
            | Command::FindValue { .. }
            | Command::Probe { .. }
            | Command::Sweep { .. }
            | Command::Axis { .. }
            | Command::Draft { .. }
            | Command::DraftDiff
            | Command::DraftWrite { .. }
            // The probe it takes is not logged either (it changes nothing), so a replay could not
            // repeat it; the evidence keeps its own log.
            | Command::AttachEvidence { measured: true, .. }
            | Command::A9lReadings
            | Command::Codes
            | Command::Log
            | Command::Phase { .. }
            | Command::DclFrames { .. } => false,
            Command::Load { .. }
            | Command::Reset
            | Command::KeyCycle
            | Command::Key { .. }
            | Command::Run(_)
            | Command::SetAd { .. }
            | Command::SetHsi { .. }
            | Command::SetPipRpm { .. }
            | Command::SetHsiWave { .. }
            | Command::Plant(_)
            | Command::WriteRam { .. }
            | Command::PokeCal { .. }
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
            | Command::Bookmark { .. }
            | Command::Unbookmark { .. }
            | Command::CompareLoad { .. }
            // The draft's edits: a replay rebuilds the same draft (writing it is not replayed).
            | Command::DraftOpen { .. }
            | Command::Define { .. }
            | Command::DefineLookup { .. }
            | Command::SetLabel { .. }
            | Command::AttachEvidence { measured: false, .. }
            | Command::DropEntry { .. }
            | Command::DraftDiscard
            | Command::DraftText { .. }
            | Command::DraftPreview { .. }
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
            Command::Load { .. } => "load",
            Command::Info => "info",
            Command::Reset => "reset",
            Command::KeyCycle => "key_cycle",
            Command::Key { .. } => "key",
            Command::Phase { .. } => "phase",
            Command::Run(_) => "run",
            Command::SetAd { .. } => "set_ad",
            Command::SetHsi { .. } => "set_hsi",
            Command::SetPipRpm { .. } => "set_pip_rpm",
            Command::SetHsiWave { .. } => "set_hsi_wave",
            Command::Inputs => "inputs",
            Command::Outputs { .. } => "outputs",
            Command::Plant(_) => "plant",
            Command::Engine(_) => "engine",
            Command::Read { .. } => "read",
            Command::ReadWord { .. } => "read_word",
            Command::WriteRam { .. } => "write_ram",
            Command::PokeCal { .. } => "poke_cal",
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
            Command::ReadHeat { .. } => "read_heat",
            Command::DataInfo { .. } => "data_info",
            Command::Find { .. } => "find",
            Command::Checksum { .. } => "checksum",
            Command::ViewAs { .. } => "view_as",
            Command::Slice { .. } => "slice",
            Command::FindValue { .. } => "find_value",
            Command::Regions { .. } => "regions",
            Command::Inspect { .. } => "inspect",
            Command::Bookmark { .. } => "bookmark",
            Command::Unbookmark { .. } => "unbookmark",
            Command::Bookmarks => "bookmarks",
            Command::Notes { .. } => "notes",
            Command::CompareLoad { .. } => "compare_load",
            Command::CompareBytes { .. } => "compare_bytes",
            Command::CompareRegions { .. } => "compare_regions",
            Command::CompareFunctions { .. } => "compare_functions",
            Command::CompareFunction { .. } => "compare_function",
            Command::CompareCal { .. } => "compare_cal",
            Command::CompareEntry { .. } => "compare_entry",
            Command::CompareCopy { .. } => "compare_copy",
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
            Command::DraftText { .. } => "draft_text",
            Command::DraftPreview { .. } => "draft_preview",
            Command::A9lReadings => "a9l_readings",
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

// ------------------------------------------------------------------------------ limits

/// Longest single `run`, emulated seconds (about 3 minutes of wall time in a release build).
pub const MAX_RUN_SECONDS: f64 = 3600.0;
pub const MAX_RUN_INSTRUCTIONS: u64 = 2_000_000_000;
/// Longest `read`, `write_ram` or `poke_cal`, bytes.
pub const MAX_BYTES: usize = 4096;
pub const MAX_DISASSEMBLE: u16 = 1000;
pub const MAX_TABLE_DIM: u16 = 64;
pub const MAX_SNAPSHOTS: usize = 64;
/// A routine stops after this much emulated time unless the command gives `max_seconds`.
pub const DEFAULT_ROUTINE_SECONDS: f64 = 1200.0;
/// PIP pulses per crankshaft revolution for `set_pip_rpm` on an image with no engine profile: a
/// V8's 4 (a 4-cylinder engine has 2, a V6 3). With a profile, its `[plant] pips_per_rev`.
pub fn default_pips_per_rev() -> u8 {
    4
}
/// Highest square-wave frequency on an HSI pin, Hz (a PIP at 20,000 RPM with 16 pulses per
/// revolution is 5,333 Hz).
pub const MAX_WAVE_HZ: f64 = 10_000.0;
/// LSO changes and HSO commands kept for `outputs`, each (the newest are kept). A9L's software
/// PWM changes the LSO port about 1,300 times per emulated second; a held engine at 2000 RPM
/// fires about 1,300 HSO commands per second.
pub const MAX_OUTPUT_HISTORY: usize = 16_384;
/// `outputs` returns this many of each unless asked for more.
pub const DEFAULT_OUTPUTS: usize = 100;
/// Commands kept in the command log; past this the log is marked truncated.
pub const MAX_LOG: usize = 100_000;
/// The LSO log is moved into the STO record at least this often (instructions), so it never
/// fills (it records ~1,300 software-PWM changes per emulated second on A9L).
const HARVEST_EVERY: u64 = 1_000_000;
/// Routines are polled every 20 ms of emulated time, as `BenchHost` does.
const ROUTINE_POLL_S: f64 = 0.02;
/// The value of a `key` command's `release` and `until`: back to On once the engine runs.
pub const RUNNING: &str = "running";
/// How long START with `release` or `until` waits for the engine to run unless `max_s` says,
/// emulated seconds (as a routine's `start`).
pub const DEFAULT_START_MAX_S: f64 = 10.0;

/// Half period, in machine states, of a PIP square wave for `rpm` with
/// [`default_pips_per_rev`] pulses per revolution (0 = off).
pub fn pip_half_period(rpm: f64) -> u64 {
    if rpm < 1.0 {
        return 0;
    }
    wave_half_period(rpm / 60.0 * default_pips_per_rev() as f64)
}

/// Half period, in machine states, of a square wave of `hz` (0 = off).
pub fn wave_half_period(hz: f64) -> u64 {
    if hz.is_nan() || hz <= 0.0 {
        return 0;
    }
    (STATES_PER_SECOND as f64 / hz / 2.0).round().max(1.0) as u64
}

// ------------------------------------------------------------------------------ state

/// The model run before every instruction. Concrete, so commands can reach the engine controls.
#[derive(Clone)]
pub enum Plant {
    None,
    Bench(A9lBench),
    Engine(Box<EngineSim>),
}

impl Plant {
    pub fn kind(&self) -> PlantKind {
        match self {
            Plant::None => PlantKind::None,
            Plant::Bench(_) => PlantKind::Bench,
            Plant::Engine(_) => PlantKind::Engine,
        }
    }

    /// HSI pins the plant drives, including the bench's BP generator (which the session runs
    /// for the bench, see [`apply_inputs`]).
    fn driven_hsi(&self) -> u8 {
        match self {
            Plant::Bench(b) => self.owned_hsi() | 1 << b.profile().bp_hsi,
            _ => self.owned_hsi(),
        }
    }

    /// External input ports (`Bus::input_ports`) the plant sets: the bench profile's fuel-pump
    /// monitor port (the engine simulator includes the bench model). They must go when the plant
    /// does, or the strategy keeps reading the plant's last value.
    fn owned_ports(&self) -> &'static [u16] {
        match self {
            Plant::None => &[],
            Plant::Bench(b) => std::slice::from_ref(&b.profile().fpm_port),
            Plant::Engine(e) => std::slice::from_ref(&e.cfg.ledger.bench().fpm_port),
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
struct Inputs {
    /// A/D counts per channel (0-1023). Channels the plant drives ignore their entry.
    ad: [u16; 16],
    /// HSI pin levels (bit n = HSIn, 1 = high). Pins a generator or the plant drives ignore it.
    hsi: u8,
    /// Square wave per HSI pin, Hz; 0 = off. Pin 0 is PIP (`set_pip_rpm`).
    wave_hz: [f64; 8],
    /// PIP pulses per revolution the last `set_pip_rpm` used (to show the PIP wave as RPM).
    pips_per_rev: u8,
    /// A/D channels the user set (`set_ad`), and whether the user set the HSI pins (`set_hsi`):
    /// `dcl_attach` leaves those inputs as they are.
    ad_set: u16,
    hsi_set: bool,
}

impl Default for Inputs {
    fn default() -> Inputs {
        // The power-on values of `Periph` (A/D mid-scale, every pin high).
        Inputs { ad: [0x200; 16], hsi: 0xFF, wave_hz: [0.0; 8], pips_per_rev: default_pips_per_rev(), ad_set: 0, hsi_set: false }
    }
}

/// The module's recent outputs, moved out of the core's logs at every harvest.
#[derive(Clone, Debug, Default)]
struct OutputHistory {
    /// LSO port changes (every bit), newest last.
    lso: VecDeque<PortChange>,
    /// HSO commands as they fired, newest last.
    hso: VecDeque<HsoEvent>,
    /// Totals since the last load, reset or key cycle (including those no longer kept).
    lso_total: u64,
    hso_total: u64,
    /// Core HSO counter at the last harvest, to count commands the core log could not hold.
    hso_fired_seen: u64,
    hso_lost: u64,
}

impl OutputHistory {
    fn after_power(hso_fired: u64) -> OutputHistory {
        OutputHistory { hso_fired_seen: hso_fired, ..OutputHistory::default() }
    }
}

fn push_bounded<T>(q: &mut VecDeque<T>, v: T) {
    if q.len() >= MAX_OUTPUT_HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

/// One calibration edit: the bytes at `addr` were `old` and became `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalEdit {
    pub addr: u16,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}

/// The STO line's edges, moved out of the core's LSO log after every run.
#[derive(Clone, Debug, Default)]
struct StoTrack {
    edges: Vec<PortChange>,
    level: bool,
    /// Where the core log overflowed inside one harvest interval (should not happen).
    gap: Option<u64>,
}

/// Everything a snapshot holds.
#[derive(Clone)]
struct State {
    cpu: Cpu,
    plant: Plant,
    cursor: TableCursor,
    inputs: Inputs,
    sto: StoTrack,
    outputs: OutputHistory,
    edits: Vec<CalEdit>,
    /// The DCL link, while attached (`dcl_attach`).
    link: Option<DclLink>,
    /// The ignition key and the module's power (with the run anchor, `ModulePower::run_end`).
    power: ModulePower,
    /// The start-phase history, sampled as the machine runs.
    phase: PhaseTracker,
}

/// The DCL link: the CART's page and the host at the other end of its wire (the host keeps its
/// record of the frames, so snapshots and replays carry it).
#[derive(Clone)]
struct DclLink {
    page: u16,
    row_limit: usize,
    client: Dcl,
}

impl DclLink {
    /// A host that has seen nothing yet, storing the profile's PID row size.
    fn fresh_client(&self) -> Dcl {
        Dcl { row_limit: self.row_limit, ..Dcl::new() }
    }
}

/// The session's machine for the DCL client: each instruction runs as in `Session::advance`
/// (the plant, then the table cursor, then the instruction, with the output harvest).
struct Stepper<'a> {
    st: &'a mut State,
    executed: &'a mut Vec<u32>,
    profile: Option<&'a PhaseProfile>,
    sto_bit: Option<u8>,
    since_harvest: u64,
}

/// One more execution of the instruction at `pc` ([`Session`]'s `executed`).
#[inline]
fn count(executed: &mut [u32], pc: u16) {
    if let Some(c) = executed.get_mut(pc as usize) {
        *c = c.saturating_add(1);
    }
}

impl dcl::Machine for Stepper<'_> {
    fn cpu(&mut self) -> &mut Cpu {
        &mut self.st.cpu
    }
    /// One run slot ([`power::slot`]), so the key springs back, the module browns out and the
    /// phase is sampled inside DCL commands as in `run`.
    fn step_one(&mut self) {
        let st = &mut *self.st;
        let slot = {
            let mut sampler = Sampler { tracker: &mut st.phase, profile: self.profile };
            let executed = &mut *self.executed;
            power::slot(&mut st.cpu, &mut st.plant, &mut st.power, Some(&mut sampler), |cpu| {
                st.cursor.observe(cpu);
                count(executed, cpu.pc);
                cpu.step()
            })
        };
        if slot.edge == Some(PowerEdge::On) {
            after_power(st);
            st.plant.power_on(&mut st.cpu);
        }
        if slot.event.is_some() {
            self.since_harvest += 1;
            if self.since_harvest >= HARVEST_EVERY {
                self.since_harvest = 0;
                harvest(st, self.sto_bit);
            }
        }
    }
}

/// The loaded image, as given.
struct Image {
    /// The file name (the last component of the path).
    name: String,
    bytes: Vec<u8>,
    /// Addresses the image's bytes are mapped to (inclusive).
    first: u16,
    last: u16,
    /// File offset of `first`.
    offset: usize,
    /// The image's identity, computed once at load (`identity::identify`).
    identity: identity::Identity,
    /// The code the identity walk reached (instruction starts), for lookup details.
    code: identity::CodeMap,
    /// How the session's ledgers relate to it on the definition side: `Registry::match_image`,
    /// or `Registry::related` when the verified ledger has no definition (a stub).
    ledger_match: LedgerMatch,
    /// The definition side of that match.
    matched: DefinitionMatch,
    /// The definition verified for the image's strategy, if any.
    definition: Option<Definition>,
    /// The ledger verified for the image's strategy: its profile gates the strategy-specific
    /// features (see the module docs).
    ledger: Option<&'static StrategyLedger>,
    /// The program database of the image as loaded (no edits), built on first use.
    program: std::sync::OnceLock<Result<Program, String>>,
    /// The start-phase profile from that ledger, or why there is none (no ledger, no `phase`
    /// capability, or an entry that does not resolve). Built at load; a failure does not fail
    /// the load.
    phase_profile: Result<PhaseProfile, String>,
}

impl Image {
    fn profile(&self) -> Option<&'static Profile> {
        self.ledger.map(|l| &l.profile)
    }

    /// Whether the verified ledger declares `c`.
    fn has(&self, c: Capability) -> bool {
        self.profile().is_some_and(|p| p.has(c))
    }

    fn contains(&self, addr: u16, len: usize) -> bool {
        len > 0 && addr >= self.first && addr as usize + len - 1 <= self.last as usize
    }
}

/// What a stretch of running did.
#[derive(Clone, Copy, Debug, Default)]
struct RunTotals {
    instructions: u64,
    states: u64,
    illegal: u64,
    watchdog_resets: u64,
    first_illegal: Option<(u16, u8)>,
    /// An instruction-bounded run stopped because the module lost power.
    stopped_unpowered: bool,
}

/// When [`Session::advance`] stops.
#[derive(Clone, Copy, Debug, Default)]
struct RunLimit {
    /// At this machine state.
    end: Option<u64>,
    /// After this many executed instructions; also at a power-off edge (unpowered slots run no
    /// instructions, so the run would never end).
    max: Option<u64>,
    /// Once the key is no longer in START (it sprang back).
    key_back: bool,
}

/// A machine, its plant and its history, driven by [`Command`]s.
#[derive(Default)]
pub struct Session {
    image: Option<Image>,
    state: Option<State>,
    snapshots: Vec<(String, State)>,
    /// State-changing commands since the load, as [`Command::to_value`] gives them. Not part of
    /// a snapshot: a restore is itself a logged command.
    log: Vec<Value>,
    log_truncated: bool,
    /// The strategy ledgers images are matched against; `None` is the built-in ones.
    registry: Option<&'static Registry>,
    /// The `ledgers` request that loaded `registry` from a directory, logged ahead of every
    /// `load` so a replay loads the same ledgers.
    ledgers_request: Option<Value>,
    /// Executions per address since the load (the instruction at PC before each step), for
    /// `coverage` and the program database's counts. Not part of a snapshot: a restore does not
    /// take back what ran.
    executed: Vec<u32>,
    /// Breakpoints, watchpoints and the debug log (`crate::debug`). Tool state, not machine
    /// state: not part of a snapshot. The machine's tap (last writers) is in its bus.
    debug: Debugger,
    /// The strategy's notes (bookmarks), cleared by a load.
    notes: Notes,
    /// The image the loaded one is compared with (`compare_load`), in its own session.
    compare: Option<Box<Session>>,
    /// The two images' functions matched, keyed by both images' hashes (`compare_functions`).
    code_compare: Option<(String, CodeCompare)>,
    /// Data reads per address since the load (`track_reads`, census `heat`), collected from the
    /// machine's tap after each run; empty until counted. Not part of a snapshot, like
    /// `executed`.
    heat: Vec<u32>,
    /// `draft_preview`: the draft names the image's tables, curves and regions while it loads.
    preview_on: bool,
    /// The draft as last loaded, and its preview definition (kept while a later edit does not
    /// load).
    preview: Option<Box<(StrategyLedger, Definition)>>,
    /// The `find_value` search, cleared by a load.
    scan: Option<ValueScan>,
    /// The ledger being written (`draft_open`); kept across loads.
    draft: Option<Box<Draft>>,
    /// The last probe, sweep or axis run since the load: its request and response, for
    /// `attach_evidence` with `measured`.
    last_measure: Option<(Value, Value)>,
}

const NO_IMAGE: &str = "no image loaded (send a load command first)";
const NO_DRAFT: &str = "no draft open (send draft_open first)";

fn check(ok: bool, msg: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg()) }
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// A session that matches images against `registry` instead of the built-in ledgers.
    pub fn with_registry(registry: &'static Registry) -> Session {
        Session { registry: Some(registry), ..Session::default() }
    }

    /// The strategy ledgers images are matched against.
    pub fn registry(&self) -> &'static Registry {
        self.registry.unwrap_or_else(Registry::builtin)
    }

    /// The `ledgers` request: the built-in ledgers plus every `<dir>/*/ledger.toml` (`dir`
    /// relative to `base`), or the built-in ones alone with `None`. Only before the first `load`;
    /// every later `load` logs it first, so a replay loads the same set. Responds with the
    /// ledgers and the EEC-V group files (ledger-format.md §14.8), or every refusal.
    pub fn load_ledgers(&mut self, dir: Option<&str>, base: &Path) -> Response {
        check(self.image.is_none(), || "load ledgers before the image".into())?;
        let registry = match dir {
            None => Registry::builtin(),
            Some(d) => Registry::load_dir(&base.join(d)).map_err(|rs| rs.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n"))?,
        };
        self.registry = dir.map(|_| registry);
        self.ledgers_request = dir.map(|d| map([("cmd", "ledgers".into()), ("dir", d.into())]));
        let list = registry
            .ledgers
            .iter()
            .map(|l| map([("key", l.key.to_string().into()), ("strategy", l.strategy.clone().into()), ("source", l.source.clone().into()), ("builtin", l.builtin.into())]))
            .collect();
        let groups = registry.groups.iter().map(|g| map([("group", g.group.clone().into()), ("strategy", g.strategy.clone().into()), ("source", g.source.clone().into())])).collect();
        Ok(map([("ledgers", Value::List(list)), ("groups", Value::List(groups))]))
    }

    /// The `ledger` response (`docs/plans/ledger-format.md` §8): the verified ledger's key,
    /// strategy, names, source, how the image matched, the member image it is, its capabilities,
    /// conflicts and the whole file as a tree. With no verified ledger every field is null except
    /// `match` (and `related`, the key of a related ledger), and `capabilities` is empty.
    pub fn ledger_value(&self) -> Response {
        let img = self.image.as_ref().ok_or(NO_IMAGE)?;
        let related = match &img.ledger_match {
            LedgerMatch::Related { ledger, .. } => Value::Str(ledger.key.to_string()),
            _ => Value::Null,
        };
        let Some(l) = img.ledger else {
            return Ok(map([
                ("key", Value::Null),
                ("strategy", Value::Null),
                ("short_name", Value::Null),
                ("source", Value::Null),
                ("builtin", Value::Null),
                ("match", match_value(&img.matched)),
                ("related", related),
                ("member", Value::Null),
                ("capabilities", Value::List(Vec::new())),
                ("conflicts", Value::Null),
                ("file", Value::Null),
            ]));
        };
        let member = l.member_for(&img.bytes, &img.identity.calibration.to_string()).map(|m| m.id.clone());
        let summary = l.summary_value();
        let get = |k: &str| summary.get(k).cloned().unwrap_or(Value::Null);
        Ok(map([
            ("key", get("key")),
            ("strategy", get("strategy")),
            ("short_name", get("short_name")),
            ("source", get("source")),
            ("builtin", get("builtin")),
            ("match", match_value(&img.matched)),
            ("related", related),
            ("member", member.into()),
            ("capabilities", get("capabilities")),
            ("conflicts", get("conflicts")),
            ("file", get("file")),
        ]))
    }

    /// The `strategies` response (ledger-format.md §14.9): every strategy of the session's
    /// registry, ledgers then EEC-V groups, with the fields a strategy list shows. Needs no image.
    pub fn strategies_value(&self) -> Response {
        Ok(map([("strategies", Value::List(self.registry().strategies().map(|s| s.list_value()).collect()))]))
    }

    /// The `strategy` response (§14.9): one strategy of the session's registry, by strategy key
    /// or EEC-V group id, with its members, vehicles, features and catalogue entry. Needs no image.
    pub fn strategy_value(&self, key: &str) -> Response {
        match self.registry().strategy(key) {
            Some(s) => Ok(s.detail_value()),
            None => Err(format!("no strategy {key} in the session's ledgers")),
        }
    }

    /// The verified ledger's profile when it declares `c`; otherwise the refusal (§6.4) for
    /// `what`, ending with `hint`.
    fn need(&self, c: Capability, what: &str, hint: &str) -> Result<&'static Profile, String> {
        let img = self.img();
        match img.profile() {
            Some(p) if p.has(c) => Ok(p),
            _ => Err(self.registry().refusal(c, what, &img.matched.describe(), hint)),
        }
    }

    /// Runs one command. A state-changing command that succeeds is added to the command log
    /// (a `load` starts a new log).
    pub fn execute(&mut self, cmd: Command) -> Response {
        let logged = cmd.changes_state().then(|| cmd.to_value());
        let measure = matches!(cmd, Command::Probe { .. } | Command::Sweep { .. } | Command::Axis { .. }).then(|| cmd.to_value());
        let is_load = matches!(cmd, Command::Load { .. });
        let rebuilds = matches!(cmd, Command::Load { .. } | Command::Reset | Command::KeyCycle | Command::Restore { .. });
        let r = self.dispatch(cmd);
        if rebuilds && r.is_ok() {
            self.debug.machine_changed();
        }
        if is_load {
            self.last_measure = None;
        }
        if let (Ok(v), Some(req)) = (&r, measure) {
            self.last_measure = Some((req, v.clone()));
        }
        if let (Ok(_), Some(v)) = (&r, logged) {
            if is_load {
                self.log.clear();
                self.log_truncated = false;
                self.log.extend(self.ledgers_request.clone());
            }
            if self.log.len() < MAX_LOG {
                self.log.push(v);
            } else {
                self.log_truncated = true;
            }
        }
        r
    }

    fn dispatch(&mut self, cmd: Command) -> Response {
        if let Command::Load { path, image } = cmd {
            return self.load(path, image);
        }
        // The draft works on a ledger file, with or without an image.
        match cmd {
            Command::DraftOpen { path } => return self.draft_open(path),
            Command::Draft { entry } => {
                let d = self.draft_ref()?;
                let mut v = d.status();
                if let (Some(e), Value::Map(m)) = (entry, &mut v) {
                    let keys = d.entry(&e).ok_or_else(|| format!("the draft has no {e}"))?;
                    m.push(("entry".into(), Value::Map(keys.iter().map(|(k, t)| (k.clone(), draft::value_of(t))).collect())));
                }
                return Ok(v);
            }
            Command::Define { entry, fields, replace } => {
                let fields = fields.iter().map(|(k, v)| (k.clone(), crate::draft::toml_of(v))).collect();
                return self.draft_edit(|d| d.define(&entry, fields, replace));
            }
            Command::SetLabel { entry, field, label } => return self.draft_edit(|d| d.set_label(&entry, field.as_deref(), label.as_deref())),
            Command::DropEntry { entry } => return self.draft_edit(|d| d.drop_entry(&entry)),
            Command::DraftDiff => {
                let d = self.draft_ref()?;
                let changes = d.changes().into_iter().map(|(e, how)| map([("entry", e.into()), ("change", how.into())])).collect();
                return Ok(map([("changes", Value::List(changes)), ("diff", d.diff().into())]));
            }
            Command::DraftWrite { path } => {
                let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
                let written = d.write(path.as_deref().map(Path::new))?;
                return Ok(map([("written", Value::List(written.into_iter().map(Value::from).collect())), ("draft", d.status())]));
            }
            Command::DraftText { text } => {
                let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
                let changed = d.set_text(&text)?;
                self.refresh_preview();
                let mut v = self.draft_ref()?.status();
                if let Value::Map(m) = &mut v {
                    m.insert(0, ("sections_changed".into(), changed.into()));
                    m.push(("preview".into(), self.preview_value()));
                }
                return Ok(v);
            }
            Command::DraftPreview { on } => {
                self.preview_on = on;
                if on {
                    check(self.draft.is_some(), || NO_DRAFT.into())?;
                }
                self.refresh_preview();
                return Ok(self.preview_value());
            }
            Command::DraftDiscard => {
                self.preview = None;
                let d = self.draft.take().ok_or(NO_DRAFT)?;
                let n = d.changes().len();
                return Ok(map([("discarded", d.source.into()), ("changes", n.into())]));
            }
            cmd => {
                if self.state.is_none() {
                    return Err(NO_IMAGE.into());
                }
                return self.dispatch_loaded(cmd);
            }
        }
    }

    fn dispatch_loaded(&mut self, cmd: Command) -> Response {
        match cmd {
            Command::Load { .. } => unreachable!("handled above"),
            Command::Info => Ok(self.info()),
            Command::Reset => self.reset(),
            Command::KeyCycle => self.key_cycle().map(|()| map([("time_s", self.now_s().into())])),
            Command::Key { position, hold_s, hold, release, until, max_s } => self.key_cmd(position, hold_s, hold, release, until, max_s),
            Command::Phase { history } => self.phase_cmd(history),
            Command::Run(len) => self.run(len),
            Command::SetAd { channel, counts } => self.set_ad(channel, counts),
            Command::SetHsi { pins } => self.set_hsi(pins),
            Command::SetPipRpm { rpm, pips_per_rev } => self.set_pip_rpm(rpm, pips_per_rev),
            Command::SetHsiWave { pin, hz } => self.set_hsi_wave(pin, hz),
            Command::Inputs => Ok(self.inputs()),
            Command::Outputs { last } => self.outputs(last),
            Command::Plant(kind) => self.set_plant(kind),
            Command::Engine(s) => self.engine_cmd(s),
            Command::Read { addr, len } => self.read(addr, len),
            Command::ReadWord { addr } => {
                let w = self.st().cpu.bus.peek16(addr);
                Ok(map([("addr", hex(addr)), ("value", w.into()), ("signed", (w as i16).into())]))
            }
            Command::WriteRam { addr, bytes } => self.write_ram(addr, bytes),
            Command::PokeCal { addr, bytes } => self.poke_cal(addr, bytes),
            Command::Edits => Ok(self.edits()),
            Command::UndoEdits { last } => self.undo_edits(last),
            Command::Snapshot { name } => self.snapshot(name),
            Command::Restore { name } => self.restore(&name),
            Command::DropSnapshot { name } => self.drop_snapshot(&name),
            Command::Snapshots => Ok(self.snapshot_list()),
            Command::Diff { a, b } => self.diff(&a, b.as_deref()),
            Command::Lookups => Ok(self.lookups()),
            Command::LookupDetails { addr, kind } => self.lookup_details(addr, kind).map(|d| d.value()),
            Command::Undefined { details } => Ok(self.undefined(details)),
            Command::Definition => Ok(self.definition()),
            Command::TableCells { addr, rows, cols, signed } => self.table_cells(addr, rows, cols, signed),
            Command::FunctionPoints { addr, word, x_signed, y_signed } => Ok(self.function_points(addr, word, x_signed, y_signed)),
            Command::Disassemble { addr, count } => self.disassemble(addr, count),
            Command::Program => self.program().map(|p| p.summary_value()),
            Command::Functions => self.program().map(|p| p.functions_value(&self.executed)),
            Command::Function { addr } => self.program().and_then(|p| p.function_value(addr, &self.executed)),
            Command::Xrefs { addr, len } => self.program().map(|p| p.xrefs_value(addr, len)),
            Command::RamVars => self.program().map(|p| p.ram_value()),
            Command::CalReads => self.program().map(|p| p.cal_value()),
            Command::Coverage { details } => self.program().map(|p| p.coverage_value(&self.executed, details)),
            Command::Break { addr, condition, log, temporary, ignore } => self.set_break(addr, condition, log, temporary, ignore),
            Command::Unbreak { addr } => {
                let removed = match addr {
                    Some(a) => self.debug.remove_breakpoint(a) as usize,
                    None => {
                        let n = self.debug.breakpoints().count();
                        self.debug.clear_breakpoints();
                        n
                    }
                };
                Ok(map([("removed", removed.into())]))
            }
            Command::Watch { addr, len, on, condition } => self.set_watch(addr, len, on, condition),
            Command::Unwatch { addr } => {
                let removed = match addr {
                    Some(a) => self.debug.remove_watchpoint(a),
                    None => {
                        let n = self.debug.watchpoints().len();
                        self.debug.clear_watchpoints();
                        n
                    }
                };
                Ok(map([("removed", removed.into())]))
            }
            Command::BreakOn { illegal, watchdog, interrupts } => {
                let b = &mut self.debug.break_on;
                if let Some(v) = illegal {
                    b.illegal = v;
                }
                if let Some(v) = watchdog {
                    b.watchdog = v;
                }
                if let Some(v) = interrupts {
                    check(v.iter().all(|&n| n < 8), || "interrupts are vector numbers 0-7 (cell 0x2010 + 2n)".into())?;
                    b.interrupts = v.iter().fold(0, |m, &n| m | 1 << n);
                }
                Ok(self.breakpoints_value())
            }
            Command::Breakpoints => Ok(self.breakpoints_value()),
            Command::Step { count } => self.step(count),
            Command::StepOver { max_seconds } => self.step_over(max_seconds),
            Command::StepOut { max_seconds } => self.step_out(max_seconds),
            Command::RunTo { addr, max_seconds } => self.run_debug(debug::Goal::To(addr), max_seconds, false),
            Command::Stack => self.stack(),
            Command::Eval { expr } => {
                let e = Expr::parse(&expr)?;
                let v = e.eval(&self.st().cpu, self.img().ledger)?;
                Ok(map([("expr", e.text.into()), ("value", v.into())]))
            }
            Command::LastWriter { addr, len } => self.last_writer(addr, len),
            Command::DebugLog { last } => Ok(self.debug_log(last)),
            Command::Regions { lo, hi } => {
                check(lo <= hi, || "lo must not be above hi".into())?;
                let m = self.region_map();
                Ok(map([("regions", Value::List(m.overlapping(lo, hi).iter().map(region_value).collect()))]))
            }
            Command::Inspect { addr } => Ok(self.inspect(addr)),
            Command::Bookmark { id, name, addr, len, comment, color, this_calibration } => {
                check(len >= 1 && addr as u32 + len as u32 <= 0x10000, || "len must be 1 or more, within the address space".into())?;
                check(!name.trim().is_empty(), || "a bookmark needs a name".into())?;
                let id = id.unwrap_or_else(|| notes::slug(&name));
                check(!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), || "id: letters, digits and _ only".into())?;
                let calibration = this_calibration.then(|| self.img().identity.calibration.short());
                let b = notes::Bookmark { id, name, lo: addr, hi: addr + (len - 1), comment, color, calibration };
                let v = bookmark_value(&b);
                self.notes.set_bookmark(b);
                Ok(v)
            }
            Command::Unbookmark { id } => Ok(map([("removed", self.notes.remove_bookmark(&id).into())])),
            Command::Bookmarks => Ok(map([("bookmarks", Value::List(self.notes.bookmarks.iter().map(bookmark_value).collect()))])),
            Command::Notes { text } => {
                if let Some(t) = text {
                    let mut n = Notes::from_toml(&t)?;
                    let key = self.img().identity.key().to_string();
                    if let Some(k) = &n.strategy {
                        check(*k == key, || format!("the notes are for strategy {k}, the loaded image is {key}"))?;
                    }
                    n.strategy = Some(key);
                    self.notes = n;
                }
                Ok(map([("text", self.notes.to_toml().into()), ("bookmarks", self.notes.bookmarks.len().into())]))
            }
            Command::CompareLoad { path, image } => {
                let mut b = Box::new(match self.registry {
                    Some(r) => Session::with_registry(r),
                    None => Session::new(),
                });
                let info = b.execute(Command::Load { path, image })?;
                self.compare = Some(b);
                Ok(info)
            }
            Command::CompareFunctions { filter, limit } => self.compare_functions(&filter, limit),
            Command::CompareFunction { a } => self.compare_function(a),
            Command::CompareCal { filter, limit } => self.compare_cal(&filter, limit),
            Command::CompareEntry { entry } => self.compare_entry(&entry),
            Command::CompareCopy { entries, changed } => self.compare_copy(&entries, changed),
            Command::CompareBytes { mask_header, mask_fill, masks, limit } => self.compare_bytes(Masks { header: mask_header, fill: mask_fill, ranges: masks }, limit),
            Command::Census { wiring, conditions, plant, heat } => {
                let (v, h) = self.census(wiring, &conditions, plant, heat)?;
                if let Some(h) = h {
                    if self.heat.len() != h.len() {
                        self.heat = vec![0; h.len()];
                    }
                    for (a, b) in self.heat.iter_mut().zip(&h) {
                        *a = a.saturating_add(*b);
                    }
                }
                Ok(v)
            }
            Command::Probe { change, watch, seconds } => self.probe(change, &watch, seconds),
            Command::Sweep { channel, from, to, steps, watch, seconds } => self.sweep(channel, from, to, steps, &watch, seconds),
            Command::Axis { addr } => self.axis(addr),
            Command::DefineLookup { addr, kind, id } => self.define_lookup(addr, kind, id),
            Command::AttachEvidence { entry, kind, src, label, result, field, measured } => self.attach_evidence(&entry, kind, src, label, result, field, measured),
            Command::DraftOpen { .. }
            | Command::Draft { .. }
            | Command::Define { .. }
            | Command::SetLabel { .. }
            | Command::DropEntry { .. }
            | Command::DraftDiff
            | Command::DraftWrite { .. }
            | Command::DraftDiscard
            | Command::DraftText { .. }
            | Command::DraftPreview { .. } => unreachable!("handled before the image check"),
            Command::CompareRegions { mask_header, mask_fill, masks } => self.compare_regions(Masks { header: mask_header, fill: mask_fill, ranges: masks }),
            Command::TrackWrites { on } => {
                check(self.st().cpu.kind() == CpuKind::I8061, || "track_writes needs an 8061 image".into())?;
                self.debug.track_writes = on;
                if !on {
                    self.st_mut().cpu.bus.tap = None;
                }
                Ok(map([("on", on.into())]))
            }
            Command::TrackReads { on } => {
                check(self.st().cpu.kind() == CpuKind::I8061, || "track_reads needs an 8061 image".into())?;
                self.debug.track_reads = on;
                if let Some(t) = self.st_mut().cpu.bus.tap.as_deref_mut() {
                    if !on {
                        t.heat = None;
                    }
                }
                Ok(map([("on", on.into()), ("bytes_read", self.heat.iter().filter(|&&h| h > 0).count().into())]))
            }
            Command::ReadHeat { lo, hi, limit } => self.read_heat(lo, hi, limit),
            Command::DataInfo { lo, hi, window } => self.data_info(lo, hi, window),
            Command::Find { pattern, lo, hi, entry, limit } => self.find(pattern, lo, hi, entry, limit),
            Command::Checksum { lo, hi } => self.checksum(lo, hi),
            Command::ViewAs { lo, hi, view, cols, signed, word, y_signed } => self.view_as(lo, hi, view, cols, signed, word, y_signed),
            Command::Slice { addr, len } => self.slice(addr, len),
            Command::FindValue { op, width, signed } => self.find_value(op, width, signed),
            Command::A9lReadings => self.a9l_readings(),
            Command::Codes => self.codes_cmd(),
            Command::Routine { source, max_seconds } => self.routine(source, max_seconds),
            Command::Log => Ok(self.log_value()),
            Command::DclAttach => self.dcl_attach(),
            Command::DclDetach => self.dcl_detach(),
            Command::DclHandshake => self.dcl_handshake(),
            Command::DclSend(m) => self.dcl_send(m),
            Command::DclCommand { code, nibble, param } => self.dcl_command(code, nibble, param),
            Command::DclBaud { baud } => self.dcl_baud(baud),
            Command::DclPids { rows } => self.dcl_pids(rows),
            Command::DclFaults => self.dcl_faults(),
            Command::DclKoeo { max_blocks, numberless } => self.dcl_koeo(max_blocks, numberless),
            Command::DclFrames { last } => self.dcl_frames(last),
        }
    }

    /// The command log (see [`Command::Log`]).
    pub fn log(&self) -> &[Value] {
        &self.log
    }

    fn log_value(&self) -> Value {
        map([("count", self.log.len().into()), ("truncated", self.log_truncated.into()), ("commands", Value::List(self.log.clone()))])
    }

    fn st(&self) -> &State {
        self.state.as_ref().expect("checked by execute")
    }

    fn st_mut(&mut self) -> &mut State {
        self.state.as_mut().expect("checked by execute")
    }

    fn img(&self) -> &Image {
        self.image.as_ref().expect("an image is loaded whenever there is a state")
    }

    /// The machine, for front ends and tests that need more than the commands give.
    pub fn cpu(&self) -> Option<&Cpu> {
        self.state.as_ref().map(|s| &s.cpu)
    }

    /// The engine simulator, while it is the plant.
    pub fn engine(&self) -> Option<&EngineSim> {
        match &self.state.as_ref()?.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }

    /// The image as loaded with the current edits applied, in the loaded file's layout. With no
    /// edits it is byte-identical to the file.
    pub fn current_image(&self) -> Option<Vec<u8>> {
        let (img, st) = (self.image.as_ref()?, self.state.as_ref()?);
        let mut out = img.bytes.clone();
        for a in img.first..=img.last {
            out[img.offset + (a - img.first) as usize] = st.cpu.bus.mem[a as usize];
        }
        Some(out)
    }

    /// Emulated seconds since the machine was built (load or reset).
    pub fn now_s(&self) -> f64 {
        self.state.as_ref().map_or(0.0, |s| s.cpu.bus.periph.states as f64 / STATES_PER_SECOND as f64)
    }

    // -------------------------------------------------------------------------- load, reset

    fn load(&mut self, path: String, bytes: Vec<u8>) -> Response {
        let name = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).unwrap_or(&path).to_string();
        check(!bytes.is_empty(), || "the image is empty".into())?;
        let cpu = machine_with_rom(&bytes).map_err(|e| format!("cannot load {name}: {e}"))?;
        // Bus::load_rom's mapping: a 64K file maps whole (its first 8K is under RAM and is not
        // used); anything up to 56K maps at 0x2000; a 56K file with a short trailer maps its
        // first 56K.
        // A multi-bank 8065 file (112K or 256K) holds the boot bank, which is what the session
        // reads, edits and exports, in one of its slots; the other banks are left as in the file.
        let boot_slot = cpu.bus.image.as_ref().filter(|i| i.bank_map.len() > 1).and_then(|i| {
            let slot = i.bank_map.iter().position(|&b| b == crate::image::BOOT_BANK)?;
            Some((slot * i.slot_size, i.slot_size))
        });
        let (offset, len) = match (boot_slot, bytes.len()) {
            (Some((start, 0x10000)), _) => (start + 0x2000, 0xE000),
            (Some((start, _)), _) => (start, 0xE000),
            (None, 0x10000) => (0x2000, 0xE000),
            (None, n) if n <= 0xE000 => (0, n),
            (None, _) => (0, 0xE000),
        };
        // Identity once per load: one walk of the code (about 0.2 s), shared by the identity and
        // the definition match.
        let map = identity::code_map(&cpu.bus);
        let id = identity::identify_with(&cpu.bus, &map);
        let registry = self.registry();
        let verified = registry.match_image(&cpu.bus, &map, &id);
        let ledger = verified.verified();
        // A verified ledger with no definition (a stub: identity and vehicle data only) leaves the
        // definition side as it is without it: related to the nearest other ledger, or none
        // (ledger-format.md §14.7).
        let ledger_match = match ledger {
            Some(l) if l.definition.is_none() => registry.related(&cpu.bus, &map, &id),
            _ => verified,
        };
        let matched = DefinitionMatch::from_ledger_match(&ledger_match);
        let definition = matched.clone().verified();
        let cursor = TableCursor::for_image(&cpu.bus);
        self.image = Some(Image {
            name,
            bytes,
            first: 0x2000,
            last: (0x2000 + len - 1) as u16,
            offset,
            identity: id,
            code: map,
            ledger_match,
            matched,
            definition,
            ledger,
            program: std::sync::OnceLock::new(),
            phase_profile: ledger.ok_or_else(|| "no strategy ledger".to_string()).and_then(PhaseProfile::from_ledger),
        });
        self.executed = vec![0; 0x10000];
        self.heat = Vec::new();
        self.scan = None;
        self.notes = Notes { strategy: Some(self.img().identity.key().to_string()), bookmarks: Vec::new() };
        let outputs = OutputHistory::after_power(cpu.bus.periph.hso_fired);
        let inputs = Inputs { pips_per_rev: self.pips_per_rev_default(), ..Inputs::default() };
        // The key On, powered. With a Keep-Alive Memory range the key can power the module off;
        // without one it never powers off (nothing says which RAM would survive).
        let power = ModulePower::new(self.kam().ok());
        let mut st = State { cpu, plant: Plant::None, cursor, inputs, sto: StoTrack::default(), outputs, edits: Vec::new(), link: None, power, phase: PhaseTracker::default() };
        after_power(&mut st);
        self.state = Some(st);
        self.snapshots.clear();
        Ok(self.info())
    }

    fn reset(&mut self) -> Response {
        let mut cpu = machine_with_rom(&self.img().bytes)?;
        let st = self.state.as_mut().ok_or(NO_IMAGE)?;
        for e in &st.edits {
            write_rom(&mut cpu, e.addr, &e.new);
        }
        if let Plant::Engine(e) = &mut st.plant {
            e.key_off(&mut cpu);
        }
        // The CART is on the module: a new machine gets it back while the link is attached.
        if let Some(l) = &st.link {
            cpu.bus.attach_cart(l.page);
        }
        st.cpu = cpu;
        // The key stays where it is (a RESET-pin reset does not turn it): with it Off or Acc the
        // new machine stays unpowered. The machine's states restart, so a START hold and the run
        // anchor go, and the power and phase histories start again (build plan D21).
        st.power.rebuilt();
        st.phase = PhaseTracker::default();
        st.plant.set_supply(st.power.supply());
        after_power(st);
        Ok(map([("time_s", self.now_s().into()), ("edits_applied", self.st().edits.len().into())]))
    }

    /// The Keep-Alive Memory range, where the key-cycle profile gives it.
    fn kam(&self) -> Result<RangeInclusive<u16>, String> {
        // Gate: CONSUMERS[key_cycle] "session key_cycle".
        let p = self.need(Capability::KeyCycle, "key_cycle", "; use reset")?;
        Ok(p.key_cycle.as_ref().expect("declared").kam.clone())
    }

    /// PIP pulses per revolution for `set_pip_rpm`: the engine profile's, else 4.
    // Gate: CONSUMERS[engine] "session set_pip_rpm default" (4 without an engine profile).
    fn pips_per_rev_default(&self) -> u8 {
        self.image.as_ref().and_then(Image::profile).and_then(|p| p.engine.as_ref()).map_or_else(default_pips_per_rev, |e| e.pips_per_rev)
    }

    /// The STO line's LSO bit, when the self-test profile gives it.
    fn sto_bit(&self) -> Option<u8> {
        self.image.as_ref().and_then(Image::profile).and_then(|p| p.self_test.as_ref()).map(|t| t.sto_bit)
    }

    /// The legacy zero-time key cycle; refused while the key is Off or Acc (build plan D21),
    /// before anything changes.
    fn key_cycle(&mut self) -> Result<(), String> {
        let kam = self.kam()?;
        let st = self.st_mut();
        check(st.power.key().vpwr(), || "Ignition off".into())?;
        if let Plant::Engine(e) = &mut st.plant {
            e.key_off(&mut st.cpu);
        }
        power::key_cycle(&mut st.cpu, &mut st.power, kam)?;
        after_power(st);
        Ok(())
    }

    fn info(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let hooks = st.cursor.hooks();
        let func_hook = |h: Option<tables::FuncHook>| h.map_or(Value::Null, |h| hex(h.entry));
        map([
            ("name", img.name.clone().into()),
            ("size", img.bytes.len().into()),
            ("rom_start", hex(st.cpu.bus.rom_start)),
            ("rom_end", hex(st.cpu.bus.rom_end)),
            ("image_first", hex(img.first)),
            ("image_last", hex(img.last)),
            (
                "hooks",
                map([
                    ("table", hooks.table.map_or(Value::Null, |h| hex(h.pc))),
                    ("byte_function", func_hook(hooks.byte_fn)),
                    ("word_function", func_hook(hooks.word_fn)),
                ]),
            ),
            // Gate: CONSUMERS[definition] "session info.definition".
            ("definition", img.definition.as_ref().map(|d| d.name.clone()).into()),
            ("definition_match", match_value(&img.matched)),
            ("a9l_features", [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine].iter().all(|c| img.has(*c)).into()),
            ("ledger", img.ledger.map(|l| l.key.to_string()).into()),
            ("capabilities", Capability::ALL.iter().filter(|c| img.has(**c)).map(|c| c.name()).collect::<Vec<_>>().into()),
            ("identity", identity_value(&img.identity)),
            ("dcl", link_value(st)),
            ("plant", st.plant.kind().name().into()),
            ("time_s", self.now_s().into()),
            ("states", st.cpu.states.into()),
            ("instructions", st.cpu.stats.instructions.into()),
            ("pc", hex(st.cpu.pc)),
            ("edits", st.edits.len().into()),
            ("snapshots", self.snapshots.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().into()),
        ])
    }

    // -------------------------------------------------------------------------- the key and the phase

    /// The ignition key and the module's power.
    pub fn power(&self) -> Option<&ModulePower> {
        self.state.as_ref().map(|s| &s.power)
    }

    /// The same, to change what no command sets (a test's brown-out threshold).
    pub fn power_mut(&mut self) -> Option<&mut ModulePower> {
        self.state.as_mut().map(|s| &mut s.power)
    }

    /// The `key` command: its fields as a release, the key turned, and for `until` the machine
    /// run until the key springs back (the engine runs, or `max_s` passes). A START that did not
    /// start the engine is reported (`started: false`), not refused, because the machine ran.
    // Gate: CONSUMERS[key_cycle] "session key" (through RoutineHost::set_key: Off and Acc only).
    fn key_cmd(&mut self, position: KeyPosition, hold_s: Option<f64>, hold: bool, release: bool, until: bool, max_s: Option<f64>) -> Response {
        let rel = key_release(position, hold_s, hold, release, until, max_s)?;
        let t0 = self.st().cpu.states;
        RoutineHost::set_key(self, position, rel)?;
        let mut out = self.key_status();
        if until {
            // The key may already be back: apply_key's gate hands it back at once when the engine
            // runs, or when max_s is under one machine state. Then no time runs.
            if let Some(power::Hold::UntilRunning { deadline }) = self.st().power.hold() {
                // The key springs back at the gate once the deadline passes; the end is a backstop.
                self.advance(RunLimit { end: Some(deadline + STATES_PER_SECOND), key_back: true, ..RunLimit::default() });
            }
            let st = self.st();
            let started = st.plant.running();
            let back = st.power.events().iter().rev().find_map(|e| match *e {
                PowerEvent::Key { state, from: KeyPosition::Start, to: KeyPosition::On } if state >= t0 => Some(state),
                _ => None,
            });
            let crank_s = back.map(|b| (b - t0) as f64 / STATES_PER_SECOND as f64);
            let transitions: Vec<Value> = st.phase.since_state(t0).map(|&(s, p)| transition(s, p)).collect();
            out = self.key_status();
            if let Value::Map(m) = &mut out {
                m.push(("started".into(), started.into()));
                m.push(("crank_s".into(), if started { crank_s.into() } else { Value::Null }));
                m.push(("transitions".into(), Value::List(transitions)));
                if !started {
                    m.push(("reason".into(), format!("the engine did not run within {} s", max_s.unwrap_or(DEFAULT_START_MAX_S)).into()));
                }
            }
        }
        Ok(out)
    }

    /// The `key` response: where the key is, the module's power, the starter and the phase now.
    fn key_status(&self) -> Value {
        let st = self.st();
        let r = self.phase().expect("a state");
        map([
            ("position", st.power.key().name().into()),
            ("module_on", st.power.module_on().into()),
            ("starter", st.power.key().starter().into()),
            ("phase", r.phase.name().into()),
            ("time_s", self.now_s().into()),
        ])
    }

    /// The `phase` command. Without the ledger's phase profile the phase comes from the engine
    /// plant or the module's power, marked `estimated`.
    // Gate: CONSUMERS[phase] "session phase" (Estimated without it).
    fn phase_cmd(&self, history: bool) -> Response {
        let img = self.img();
        if let (true, Err(e)) = (img.has(Capability::Phase), &img.phase_profile) {
            return Err(format!("phase: the phase profile does not resolve: {e}"));
        }
        let r = self.phase().expect("a state");
        let mut v = phase_value(&r);
        if history {
            if let Value::Map(m) = &mut v {
                let st = self.state.as_ref().expect("a state");
                let list = st.phase.since_power_on(&st.power).into_iter().map(|(t, p)| map([("t", t.into()), ("phase", p.name().into())])).collect();
                m.push(("transitions".into(), Value::List(list)));
            }
        }
        Ok(v)
    }

    // -------------------------------------------------------------------------- running

    /// Runs slot by slot ([`power::slot`]: the plant, the key and the module's power, then the
    /// table cursor and the instruction, or unpowered time) until `limit` says stop.
    fn advance(&mut self, limit: RunLimit) -> RunTotals {
        self.advance_with(limit, false).0
    }

    /// Runs as [`Session::advance`]; with `debug`, the debugger checks before and after every
    /// instruction and may stop the run (the stop is returned). Routines and DCL exchanges run
    /// without it.
    fn advance_with(&mut self, limit: RunLimit, debug: bool) -> (RunTotals, Option<Stop>) {
        let sto_bit = self.sto_bit();
        let profile = self.image.as_ref().and_then(|i| i.phase_profile.as_ref().ok());
        let ledger = self.image.as_ref().and_then(|i| i.ledger);
        let st = self.state.as_mut().expect("checked by execute");
        let executed = &mut self.executed;
        let dbg = &mut self.debug;
        // The tap (last writers, watch hits, read heat) costs run speed, so it is on the machine
        // only while something is armed or writes or reads are tracked; once on, it stays until
        // `track_writes` turns it off, so the record is not lost when a breakpoint is removed.
        if st.cpu.kind() == CpuKind::I8061 && (dbg.wants_tap() || st.cpu.bus.tap.is_some()) {
            dbg.install(&mut st.cpu);
        }
        let start = st.cpu.states;
        let mut t = RunTotals::default();
        let mut since_harvest = 0u64;
        let mut stop = None;
        loop {
            if limit.end.is_some_and(|e| st.cpu.states >= e) || limit.max.is_some_and(|m| t.instructions >= m) || limit.key_back && st.power.key() != KeyPosition::Start {
                break;
            }
            if debug && st.power.module_on() {
                if let Some(s) = dbg.before(&st.cpu, t.instructions == 0, ledger) {
                    stop = Some(s);
                    break;
                }
            }
            // The same order as harness::run_seconds (and the UI): the plant, then the cursor
            // (read-only), then the instruction.
            // Unpowered time runs no instruction, so there is nothing to check before it.
            let mut stepped: Option<(u16, bool)> = None;
            let slot = {
                let mut sampler = Sampler { tracker: &mut st.phase, profile };
                let cursor = &mut st.cursor;
                let executed = &mut *executed;
                let stepped = &mut stepped;
                power::slot(&mut st.cpu, &mut st.plant, &mut st.power, Some(&mut sampler), |cpu| {
                    cursor.observe(cpu);
                    count(executed, cpu.pc);
                    *stepped = Some((cpu.pc, debug && debug::is_return(cpu, cpu.pc)));
                    cpu.step()
                })
            };
            if let Some(event) = slot.event {
                match event {
                    Event::Illegal { addr, op } => {
                        t.illegal += 1;
                        t.first_illegal.get_or_insert((addr, op));
                    }
                    Event::WatchdogReset => t.watchdog_resets += 1,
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
                    harvest(st, sto_bit);
                }
                if let (true, Some((pc, returned))) = (debug, stepped) {
                    if let Some(s) = dbg.after(&mut st.cpu, pc, returned, event, ledger) {
                        stop = Some(s);
                        break;
                    }
                }
            }
            match slot.edge {
                Some(PowerEdge::On) => {
                    after_power(st);
                    st.plant.power_on(&mut st.cpu);
                }
                Some(PowerEdge::Off(_)) if limit.max.is_some() => {
                    t.stopped_unpowered = true;
                    break;
                }
                _ => {}
            }
        }
        harvest(st, sto_bit);
        if let Some(h) = st.cpu.bus.tap.as_deref_mut().and_then(|t| t.heat.as_deref_mut()) {
            if self.heat.len() != h.len() {
                self.heat = vec![0; h.len()];
            }
            for (a, b) in self.heat.iter_mut().zip(h.iter_mut()) {
                *a = a.saturating_add(std::mem::take(b));
            }
        }
        t.states = st.cpu.states - start;
        (t, stop)
    }

    /// Runs `seconds` of emulated time, ending where [`ModulePower::run_end`] says (so runs
    /// sliced finer end where one run would, as `harness::run_seconds_powered` does).
    fn advance_seconds(&mut self, seconds: f64) -> RunTotals {
        self.advance_seconds_with(seconds, false).0
    }

    /// [`Session::advance_seconds`] with the debugger's checks when `debug` (a stop ends it early).
    fn advance_seconds_with(&mut self, seconds: f64, debug: bool) -> (RunTotals, Option<Stop>) {
        let st = self.st();
        let end = st.power.run_end(st.cpu.states, seconds);
        let (t, stop) = self.advance_with(RunLimit { end: Some(end), ..RunLimit::default() }, debug);
        let st = self.st_mut();
        let left = st.cpu.states;
        st.power.ran(left, end);
        (t, stop)
    }

    fn run(&mut self, len: RunLength) -> Response {
        // With a breakpoint, watchpoint or interrupt stop set, a run checks them (and the CPU
        // events break_on lists); without, it runs as it always has.
        let debug = self.debug.armed();
        if debug {
            self.debug.begin_run();
        }
        let log_before = self.debug.log.len() as u64 + self.debug.log_dropped;
        let (t, stop) = match len {
            RunLength::Seconds(s) => {
                check(s.is_finite() && s > 0.0 && s <= MAX_RUN_SECONDS, || format!("seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
                self.advance_seconds_with(s, debug)
            }
            RunLength::Instructions(n) => {
                check(n > 0 && n <= MAX_RUN_INSTRUCTIONS, || format!("instructions must be 1 to {MAX_RUN_INSTRUCTIONS}"))?;
                // Unpowered time runs no instructions (build plan D20).
                check(self.st().power.module_on(), || "the ECU is unpowered; run by seconds".into())?;
                self.advance_with(RunLimit { max: Some(n), ..RunLimit::default() }, debug)
            }
        };
        // Always: a run that ran forgets where the last stop rested.
        let pc = self.st().cpu.pc;
        self.debug.end(t.instructions, stop.as_ref(), pc, false);
        Ok(self.run_value(&t, stop.as_ref(), log_before))
    }

    /// The response of `run` and of the steps.
    fn run_value(&self, t: &RunTotals, stop: Option<&Stop>, log_before: u64) -> Value {
        let st = self.st();
        let mut v = vec![
            ("instructions", t.instructions.into()),
            ("seconds", (t.states as f64 / STATES_PER_SECOND as f64).into()),
            ("watchdog_resets", t.watchdog_resets.into()),
            ("illegal", t.illegal.into()),
            ("first_illegal", t.first_illegal.map_or(Value::Null, |(a, op)| map([("addr", hex(a)), ("opcode", op.into())]))),
            ("time_s", self.now_s().into()),
            ("pc", hex(st.cpu.pc)),
        ];
        if t.stopped_unpowered {
            v.push(("stopped", "unpowered".into()));
        }
        if let Some(s) = stop {
            let mut sv = stop_value(s);
            if let (Stop::ConditionError { .. }, Value::Map(m), Some(e)) = (s, &mut sv, &self.debug.last_error) {
                m.push(("error".into(), e.clone().into()));
            }
            v.push(("stop", sv));
        }
        let logged = (self.debug.log.len() as u64 + self.debug.log_dropped).saturating_sub(log_before);
        if logged > 0 {
            v.push(("logged", logged.into()));
        }
        map_vec(v)
    }

    // -------------------------------------------------------------------------- inputs

    fn set_ad(&mut self, channel: u8, counts: u16) -> Response {
        check(channel < 16, || "channel must be 0-15".into())?;
        check(counts <= 1023, || "counts must be 0-1023 (10-bit A/D)".into())?;
        let st = self.st_mut();
        st.inputs.ad[channel as usize] = counts;
        st.inputs.ad_set |= 1 << channel;
        let owned = st.plant.owned_ad() >> channel & 1 == 1;
        apply_inputs(st);
        let note = if owned {
            Value::from("the plant drives this channel; the value is kept and used once the plant stops")
        } else if channel >= 13 {
            // FACT (Periph::ad_inputs): channels 13-15 read analog ground.
            Value::from("channels 13-15 are not converted (they read analog ground)")
        } else {
            Value::Null
        };
        Ok(map([("channel", channel.into()), ("counts", counts.into()), ("applied", (!owned).into()), ("note", note)]))
    }

    fn set_hsi(&mut self, pins: u8) -> Response {
        let st = self.st_mut();
        st.inputs.hsi = pins;
        st.inputs.hsi_set = true;
        apply_inputs(st);
        let driven = generator_pins(st);
        Ok(map([
            ("requested", pins.into()),
            ("pins", st.cpu.bus.periph.hsi_pins().into()),
            ("driven_elsewhere", driven.into()),
        ]))
    }

    fn set_pip_rpm(&mut self, rpm: f64, pips_per_rev: Option<u8>) -> Response {
        check(rpm.is_finite() && (0.0..=20_000.0).contains(&rpm), || "rpm must be 0-20000 (0 = off)".into())?;
        let ppr = pips_per_rev.unwrap_or_else(|| self.pips_per_rev_default());
        check((1..=16).contains(&ppr), || "pips_per_rev must be 1-16 (a V8 has 4, a V6 3, a four-cylinder 2)".into())?;
        let st = self.st_mut();
        check(st.plant.driven_hsi() & 1 == 0, || "the plant drives PIP (HSI0); use the engine command instead".into())?;
        // Below 1 RPM the wave is off, as before pips_per_rev existed.
        let hz = if rpm < 1.0 { 0.0 } else { rpm / 60.0 * ppr as f64 };
        st.inputs.wave_hz[0] = hz;
        st.inputs.pips_per_rev = ppr;
        apply_inputs(st);
        Ok(map([("rpm", rpm.into()), ("pips_per_rev", ppr.into()), ("hz", hz.into()), ("half_period_states", wave_half_period(hz).into())]))
    }

    fn set_hsi_wave(&mut self, pin: u8, hz: f64) -> Response {
        check(pin < 8, || "pin must be 0-7 (HSI0-HSI7)".into())?;
        check(hz.is_finite() && (0.0..=MAX_WAVE_HZ).contains(&hz), || format!("hz must be 0-{MAX_WAVE_HZ} (0 = off)"))?;
        let st = self.st_mut();
        check(st.plant.driven_hsi() >> pin & 1 == 0, || format!("the plant drives HSI{pin}; choose the plant none first"))?;
        st.inputs.wave_hz[pin as usize] = hz;
        apply_inputs(st);
        let half = st.cpu.bus.periph.hsi_square_wave(pin);
        Ok(map([("pin", pin.into()), ("hz", hz.into()), ("half_period_states", half.into())]))
    }

    fn inputs(&self) -> Value {
        let st = self.st();
        let p = &st.cpu.bus.periph;
        let plant_pins = st.plant.driven_hsi();
        let waves: Vec<Value> = (0..8u8)
            .filter(|&pin| p.hsi_square_wave(pin) != 0)
            .map(|pin| {
                let half = p.hsi_square_wave(pin);
                map([
                    ("pin", pin.into()),
                    ("hz", (STATES_PER_SECOND as f64 / (2.0 * half as f64)).into()),
                    ("half_period_states", half.into()),
                    ("source", if plant_pins >> pin & 1 == 1 { "plant" } else { "input" }.into()),
                ])
            })
            .collect();
        let ports: Vec<Value> = st.cpu.bus.input_ports.iter().map(|&(a, v)| map([("addr", hex(a)), ("value", v.into())])).collect();
        let i = &st.inputs;
        map([
            ("plant", st.plant.kind().name().into()),
            ("ad", p.ad_inputs.to_vec().into()),
            ("ad_set", i.ad.to_vec().into()),
            ("owned_ad", st.plant.owned_ad().into()),
            ("hsi_pins", p.hsi_pins().into()),
            ("hsi_set", i.hsi.into()),
            ("owned_hsi", plant_pins.into()),
            ("pip_rpm", (i.wave_hz[0] * 60.0 / i.pips_per_rev as f64).into()),
            ("pips_per_rev", i.pips_per_rev.into()),
            ("waves", Value::List(waves)),
            ("wave_hz_set", i.wave_hz.to_vec().into()),
            ("input_ports", Value::List(ports)),
        ])
    }

    fn outputs(&mut self, last: Option<usize>) -> Response {
        let n = last.unwrap_or(DEFAULT_OUTPUTS);
        check(n <= MAX_OUTPUT_HISTORY, || format!("last must be 0-{MAX_OUTPUT_HISTORY}"))?;
        let sto_bit = self.sto_bit();
        let st = self.st_mut();
        harvest(st, sto_bit);
        let secs = |s: u64| Value::from(s as f64 / STATES_PER_SECOND as f64);
        let o = &st.outputs;
        let lso: Vec<Value> = o.lso.iter().skip(o.lso.len().saturating_sub(n)).map(|c| map([("t", secs(c.state)), ("value", c.value.into())])).collect();
        let hso: Vec<Value> = o
            .hso
            .iter()
            .skip(o.hso.len().saturating_sub(n))
            .map(|e| map([("t", secs(e.state)), ("cmd", e.cmd.into()), ("time", e.time.into())]))
            .collect();
        let p = &st.cpu.bus.periph;
        Ok(map([
            ("lso", p.lso.into()),
            ("bidi", p.bidir_out.into()),
            ("hso_pins", p.hso_pins.into()),
            ("lso_total", o.lso_total.into()),
            ("hso_total", o.hso_total.into()),
            ("hso_lost", o.hso_lost.into()),
            ("lso_changes", Value::List(lso)),
            ("hso_commands", Value::List(hso)),
        ]))
    }

    fn set_plant(&mut self, kind: PlantKind) -> Response {
        const HINT: &str = "; use set_ad, set_hsi, set_pip_rpm and set_hsi_wave instead";
        // Gate: CONSUMERS[bench] "session plant bench", CONSUMERS[engine] "session plant engine".
        let profile = match kind {
            PlantKind::None => None,
            PlantKind::Bench => Some(self.need(Capability::Bench, "plant bench", HINT)?),
            PlantKind::Engine => Some(self.need(Capability::Engine, "plant engine", HINT)?),
        };
        let ledger = self.img().ledger;
        let st = self.st_mut();
        if st.plant.kind() != kind {
            if let Plant::Engine(e) = &mut st.plant {
                // The engine leaves: stop its crank signal and road-speed pulses.
                e.key_off(&mut st.cpu);
                st.cpu.bus.periph.set_hsi_square_wave(e.cfg.ledger.engine().vss_hsi, 0);
            }
            // The plant's input ports go with it (the next plant sets its own on its first update).
            let ports = st.plant.owned_ports();
            st.cpu.bus.input_ports.retain(|(a, _)| !ports.contains(a));
            st.plant = match kind {
                PlantKind::None => Plant::None,
                PlantKind::Bench => {
                    let bench = profile.and_then(|p| p.bench.as_ref()).expect("declared");
                    // The bench's in-range sensors (as the UI does); they can be moved afterwards.
                    for &(ch, v) in &bench.koeo_ad {
                        st.inputs.ad[ch] = v;
                    }
                    Plant::Bench(A9lBench::from_profile(bench))
                }
                PlantKind::Engine => Plant::Engine(Box::new(EngineSim::for_ledger(ledger.expect("declared")).expect("declared"))),
            };
            // The new plant learns where the key is (build plan D19).
            st.plant.set_supply(st.power.supply());
            apply_inputs(st);
        }
        Ok(map([
            ("plant", kind.name().into()),
            ("owned_ad", st.plant.owned_ad().into()),
            ("owned_hsi", st.plant.owned_hsi().into()),
        ]))
    }

    fn engine_cmd(&mut self, s: EngineSettings) -> Response {
        let st = self.st_mut();
        let Plant::Engine(e) = &mut st.plant else {
            return Err("the plant is not the engine (send {\"cmd\":\"plant\",\"plant\":\"engine\"} first)".into());
        };
        // Nothing cranks or runs the engine with the ignition off (build plan D19).
        if let Some(m) = s.mode {
            power::engine_mode_allowed(st.power.key(), m)?;
        }
        apply_engine_settings(e, &st.cpu, &s)?;
        let st = self.st();
        let Plant::Engine(e) = &st.plant else { unreachable!("checked above") };
        // The engine's ledger declares a dashboard (engine requires it): its spark_adv reading is
        // the module's commanded advance (on A9L, Saftot).
        // Gate: CONSUMERS[dashboard] "session engine commanded spark".
        Ok(engine_status(e, Some(A9lReadings::read_with(e.cfg.ledger.dashboard(), &st.cpu).spark_adv)))
    }

    // -------------------------------------------------------------------------- memory

    fn read(&self, addr: u16, len: u16) -> Response {
        let n = len as usize;
        check(n > 0 && n <= MAX_BYTES, || format!("len must be 1-{MAX_BYTES}"))?;
        check(addr as usize + n - 1 <= 0xFFFF, || "the read runs past 0xFFFF".into())?;
        let bus = &self.st().cpu.bus;
        let bytes: Vec<u8> = (0..n).map(|i| bus.peek8(addr + i as u16)).collect();
        Ok(map([("addr", hex(addr)), ("bytes", bytes.into())]))
    }

    fn write_ram(&mut self, addr: u16, bytes: Vec<u8>) -> Response {
        let n = bytes.len();
        check(n > 0 && n <= MAX_BYTES, || format!("bytes must hold 1-{MAX_BYTES} values"))?;
        let rom_start = self.st().cpu.bus.rom_start;
        check(addr >= 0x0010 && (addr as usize + n) <= rom_start as usize, || {
            format!("write_ram writes RAM only: 0x0010 to 0x{:04X} (0x0000-0x000F are the zero register and SFRs; ROM edits use poke_cal)", rom_start - 1)
        })?;
        let mem = &mut self.st_mut().cpu.bus.mem;
        mem[addr as usize..addr as usize + n].copy_from_slice(&bytes);
        Ok(map([("addr", hex(addr)), ("written", n.into())]))
    }

    fn poke_cal(&mut self, addr: u16, bytes: Vec<u8>) -> Response {
        let n = bytes.len();
        check(n > 0 && n <= MAX_BYTES, || format!("bytes must hold 1-{MAX_BYTES} values"))?;
        let img = self.img();
        check(img.contains(addr, n), || {
            format!("poke_cal edits the loaded image only: 0x{:04X} to 0x{:04X} (RAM is changed with write_ram)", img.first, img.last)
        })?;
        let st = self.st_mut();
        let old = st.cpu.bus.mem[addr as usize..addr as usize + n].to_vec();
        write_rom(&mut st.cpu, addr, &bytes);
        let v = map([("addr", hex(addr)), ("old", old.clone().into()), ("new", bytes.clone().into()), ("edits", (st.edits.len() + 1).into())]);
        st.edits.push(CalEdit { addr, old, new: bytes });
        Ok(v)
    }

    fn edits(&self) -> Value {
        let list: Vec<Value> = self
            .st()
            .edits
            .iter()
            .map(|e| map([("addr", hex(e.addr)), ("old", e.old.clone().into()), ("new", e.new.clone().into())]))
            .collect();
        map([("count", list.len().into()), ("edits", Value::List(list))])
    }

    fn undo_edits(&mut self, last: Option<usize>) -> Response {
        let st = self.st_mut();
        let n = last.unwrap_or(st.edits.len());
        check(n <= st.edits.len(), || format!("there are only {} edits", st.edits.len()))?;
        for _ in 0..n {
            let e = st.edits.pop().expect("counted");
            write_rom(&mut st.cpu, e.addr, &e.old);
        }
        Ok(map([("undone", n.into()), ("remaining", st.edits.len().into())]))
    }

    // -------------------------------------------------------------------------- snapshots

    fn snapshot(&mut self, name: String) -> Response {
        check(!name.is_empty() && name.len() <= 64, || "a snapshot name is 1-64 characters".into())?;
        check(name != CURRENT, || format!("'{CURRENT}' is reserved: diff uses it for the machine as it is now"))?;
        let state = self.st().clone();
        match self.snapshots.iter_mut().find(|(n, _)| *n == name) {
            Some((_, s)) => *s = state,
            None => {
                check(self.snapshots.len() < MAX_SNAPSHOTS, || {
                    format!("at most {MAX_SNAPSHOTS} snapshots; drop one with drop_snapshot, or reuse a name to replace that snapshot")
                })?;
                self.snapshots.push((name.clone(), state));
            }
        }
        Ok(map([("name", name.into()), ("time_s", self.now_s().into()), ("snapshots", self.snapshots.len().into())]))
    }

    fn drop_snapshot(&mut self, name: &str) -> Response {
        self.find_snapshot(name)?;
        self.snapshots.retain(|(n, _)| n != name);
        Ok(map([("name", name.into()), ("snapshots", self.snapshots.len().into())]))
    }

    fn find_snapshot(&self, name: &str) -> Result<&State, String> {
        self.snapshots.iter().find(|(n, _)| n == name).map(|(_, s)| s).ok_or_else(|| {
            let known: Vec<&str> = self.snapshots.iter().map(|(n, _)| n.as_str()).collect();
            format!("no snapshot named '{name}' (have: {})", if known.is_empty() { "none".into() } else { known.join(", ") })
        })
    }

    fn restore(&mut self, name: &str) -> Response {
        let s = self.find_snapshot(name)?.clone();
        self.state = Some(s);
        Ok(map([("name", name.into()), ("time_s", self.now_s().into()), ("edits", self.st().edits.len().into())]))
    }

    fn snapshot_list(&self) -> Value {
        let list = self
            .snapshots
            .iter()
            .map(|(n, s)| {
                map([
                    ("name", n.clone().into()),
                    ("time_s", (s.cpu.bus.periph.states as f64 / STATES_PER_SECOND as f64).into()),
                    ("plant", s.plant.kind().name().into()),
                    ("edits", s.edits.len().into()),
                ])
            })
            .collect();
        map([("snapshots", Value::List(list))])
    }

    fn diff(&self, a: &str, b: Option<&str>) -> Response {
        let sa = self.find_snapshot(a)?;
        let b = b.filter(|&b| b != CURRENT);
        let sb = match b {
            Some(b) => self.find_snapshot(b)?,
            None => self.st(),
        };
        let (ba, bb) = (&sa.cpu.bus, &sb.cpu.bus);
        let changes: Vec<Value> = (0..0x2000u16)
            .filter_map(|addr| {
                let (x, y) = (ba.peek8(addr), bb.peek8(addr));
                (x != y).then(|| map([("addr", hex(addr)), ("a", x.into()), ("b", y.into())]))
            })
            .collect();
        let rom_differ = (0x2000usize..=0xFFFF).filter(|&i| ba.mem[i] != bb.mem[i]).count();
        let t = |s: &State| s.cpu.bus.periph.states as f64 / STATES_PER_SECOND as f64;
        Ok(map([
            ("a", a.into()),
            ("b", b.unwrap_or("current").into()),
            ("time_a", t(sa).into()),
            ("time_b", t(sb).into()),
            ("count", changes.len().into()),
            ("changes", Value::List(changes)),
            ("rom_bytes_differ", rom_differ.into()),
        ]))
    }

    // -------------------------------------------------------------------------- tables

    // Gate: CONSUMERS[definition] "session lookups" (names from the verified definition, or the draft's while its preview applies).
    fn lookups(&self) -> Value {
        let st = self.st();
        let def = self.naming_definition();
        let secs = |state: u64| Value::from(state as f64 / STATES_PER_SECOND as f64);
        let tables: Vec<Value> = st
            .cursor
            .tables()
            .into_iter()
            .map(|(addr, h)| {
                let t = def.and_then(|d| d.table_at(addr));
                map([
                    ("addr", hex(addr)),
                    ("name", t.map(|t| t.name.clone()).into()),
                    ("definition", t.and(def).map(|d| d.name.clone()).into()),
                    ("confirmed", t.and_then(|t| tables::confirmed(t, &st.cursor)).into()),
                    ("cols", h.ncols.into()),
                    ("rows_seen", (h.max_row as u16 + 1).into()),
                    ("row", h.row.into()),
                    ("col", h.col.into()),
                    ("count", h.count.into()),
                    ("last_s", secs(h.state)),
                ])
            })
            .collect();
        let functions: Vec<Value> = st
            .cursor
            .functions()
            .into_iter()
            .map(|(addr, h)| {
                let f = def.and_then(|d| d.function_at(addr));
                map([
                    ("addr", hex(addr)),
                    ("name", f.map(|f| f.name.clone()).into()),
                    ("definition", f.and(def).map(|d| d.name.clone()).into()),
                    ("confirmed", f.map(|f| function_confirmed(f, &h)).into()),
                    ("word", h.word.into()),
                    ("input", h.input.into()),
                    ("x_signed", h.x_signed.into()),
                    ("y_signed", h.y_signed.into()),
                    ("count", h.count.into()),
                    ("last_s", secs(h.state)),
                ])
            })
            .collect();
        map([("tables", Value::List(tables)), ("functions", Value::List(functions))])
    }

    /// What [`crate::details`] builds bundles from: this session's machine, lookup record, code
    /// map, identity and verified ledger.
    fn details_scope(&self) -> details::Scope<'_> {
        let (img, st) = (self.img(), self.st());
        details::Scope { cpu: &st.cpu, cursor: &st.cursor, code: &img.code, identity: &img.identity, ledger: self.naming_ledger(), image: &img.name }
    }

    fn lookup_details(&self, addr: u16, kind: Option<LookupKind>) -> Result<details::Details, String> {
        details::details(&self.details_scope(), addr, kind)
    }

    // Gate: CONSUMERS[definition] "session undefined" (undefined against the verified definition).
    fn undefined(&self, with_details: bool) -> Value {
        let (img, st) = (self.img(), self.st());
        let scope = self.details_scope();
        let list: Vec<Value> = details::undefined(&st.cursor, self.naming_definition())
            .into_iter()
            .map(|(kind, addr)| {
                let mut v = vec![("kind".to_string(), Value::from(kind.name())), ("addr".to_string(), hex(addr))];
                match kind {
                    LookupKind::Table => {
                        let h = st.cursor.get(addr).expect("listed from the record");
                        v.extend([("cols".to_string(), h.ncols.into()), ("rows_seen".to_string(), (h.max_row as u16 + 1).into()), ("count".to_string(), h.count.into())]);
                    }
                    LookupKind::Function => {
                        let h = st.cursor.get_fn(addr).expect("listed from the record");
                        v.extend([("word".to_string(), h.word.into()), ("x_signed".to_string(), h.x_signed.into()), ("y_signed".to_string(), h.y_signed.into()), ("count".to_string(), h.count.into())]);
                    }
                }
                let calls: Vec<Value> = st.cursor.callers(addr).into_iter().map(hex).collect();
                v.push(("returns".to_string(), Value::List(calls)));
                if with_details {
                    v.push(("details".to_string(), details::details(&scope, addr, Some(kind)).map_or_else(Value::Str, |d| d.value())));
                }
                Value::Map(v)
            })
            .collect();
        map([("strategy", img.identity.key().to_string().into()), ("definition", img.definition.as_ref().map(|d| d.name.clone()).into()), ("count", list.len().into()), ("lookups", Value::List(list))])
    }

    // Gate: CONSUMERS[definition] "session definition" (the verified ledger's definition only).
    fn definition(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let Some(d) = self.naming_definition() else {
            return map([("name", Value::Null), ("source", Value::Null), ("match", match_value(&img.matched)), ("tables", Value::List(vec![])), ("functions", Value::List(vec![]))]);
        };
        let axis = |a: &tables::Axis| map([("name", a.name.clone().into()), ("unit", a.unit.clone().into()), ("labels", a.labels.clone().into())]);
        let tables: Vec<Value> = d
            .tables
            .iter()
            .map(|t| {
                map([
                    ("name", t.name.clone().into()),
                    ("addr", hex(t.addr)),
                    ("group", t.group.name().into()),
                    ("rows", t.nrows().into()),
                    ("cols", t.ncols().into()),
                    ("signed", t.signed.into()),
                    ("scale", t.scale.into()),
                    ("unit", t.unit.clone().into()),
                    ("decimals", t.decimals.into()),
                    ("row_axis", axis(&t.rows)),
                    ("col_axis", axis(&t.cols)),
                    ("used_when", t.used_when.clone().into()),
                    ("notes", t.notes.clone().into()),
                    ("confirmed", tables::confirmed(t, &st.cursor).into()),
                ])
            })
            .collect();
        let functions: Vec<Value> = d
            .functions
            .iter()
            .map(|f| {
                map([
                    ("name", f.name.clone().into()),
                    ("addr", hex(f.addr)),
                    ("group", f.group.name().into()),
                    ("width", if f.width == Width::Word { "word" } else { "byte" }.into()),
                    ("x_signed", f.x_signed.into()),
                    ("y_signed", f.y_signed.into()),
                    ("x_name", f.x_name.clone().into()),
                    ("x_unit", f.x_unit.clone().into()),
                    ("x_scale", f.x_scale.into()),
                    ("y_unit", f.y_unit.clone().into()),
                    ("y_scale", f.y_scale.into()),
                    ("y_decimals", f.y_decimals.into()),
                    ("confirmed", st.cursor.get_fn(f.addr).map(|h| function_confirmed(f, &h)).into()),
                ])
            })
            .collect();
        map([("name", d.name.clone().into()), ("source", d.source.clone().into()), ("match", match_value(&img.matched)), ("tables", Value::List(tables)), ("functions", Value::List(functions))])
    }

    fn table_cells(&self, addr: u16, rows: u16, cols: u16, signed: bool) -> Response {
        check((1..=MAX_TABLE_DIM).contains(&rows) && (1..=MAX_TABLE_DIM).contains(&cols), || format!("rows and cols must be 1-{MAX_TABLE_DIM}"))?;
        let n = rows as usize * cols as usize;
        check(addr as usize + n - 1 <= 0xFFFF, || "the table runs past 0xFFFF".into())?;
        let cells = tables::read_cells(&self.st().cpu.bus, addr, n, signed);
        let grid: Vec<Value> = cells.chunks(cols as usize).map(|r| Value::List(r.iter().map(|&c| Value::Int(c as i64)).collect())).collect();
        Ok(map([("addr", hex(addr)), ("rows", rows.into()), ("cols", cols.into()), ("signed", signed.into()), ("cells", Value::List(grid))]))
    }

    fn function_points(&self, addr: u16, word: bool, x_signed: bool, y_signed: bool) -> Value {
        let width = if word { Width::Word } else { Width::Byte };
        let pts = tables::read_function(&self.st().cpu.bus, addr, width, x_signed, y_signed);
        let list: Vec<Value> = pts.iter().map(|&(x, y)| Value::List(vec![Value::Int(x as i64), Value::Int(y as i64)])).collect();
        map([("addr", hex(addr)), ("word", word.into()), ("x_signed", x_signed.into()), ("y_signed", y_signed.into()), ("points", Value::List(list))])
    }

    // -------------------------------------------------------------------------- debugger

    fn set_break(&mut self, addr: u16, condition: Option<String>, log: Option<String>, temporary: bool, ignore: u64) -> Response {
        let condition = condition.map(|c| Expr::parse(&c)).transpose().map_err(|e| format!("condition: {e}"))?;
        let log = log.map(|l| Template::parse(&l)).transpose().map_err(|e| format!("log: {e}"))?;
        Debugger::check_expressions(&self.st().cpu, self.img().ledger, condition.as_ref(), log.as_ref())?;
        let bp = Breakpoint { addr, condition, log, temporary, ignore, hits: 0 };
        let v = breakpoint_value(&bp);
        self.debug.set_breakpoint(bp);
        Ok(v)
    }

    fn set_watch(&mut self, addr: u16, len: u16, on: WatchOn, condition: Option<String>) -> Response {
        check(self.st().cpu.kind() == CpuKind::I8061, || "watchpoints need an 8061 image".into())?;
        check(len >= 1 && addr as u32 + len as u32 <= 0x10000, || "len must be 1 or more, within the address space".into())?;
        let condition = condition.map(|c| Expr::parse(&c)).transpose().map_err(|e| format!("condition: {e}"))?;
        Debugger::check_expressions(&self.st().cpu, self.img().ledger, condition.as_ref(), None)?;
        let w = Watchpoint { lo: addr, hi: addr + (len - 1), on, condition, hits: 0 };
        let v = watchpoint_value(&w);
        self.debug.set_watchpoint(w);
        Ok(v)
    }

    fn breakpoints_value(&self) -> Value {
        let b = self.debug.break_on;
        map([
            ("breakpoints", Value::List(self.debug.breakpoints().map(breakpoint_value).collect())),
            ("watchpoints", Value::List(self.debug.watchpoints().iter().map(watchpoint_value).collect())),
            (
                "break_on",
                map([
                    ("illegal", b.illegal.into()),
                    ("watchdog", b.watchdog.into()),
                    ("interrupts", Value::List((0..8u8).filter(|n| b.interrupts >> n & 1 == 1).map(Value::from).collect())),
                ]),
            ),
        ])
    }

    /// The end state for a run of at most `max_seconds` (default `DEBUG_SECONDS`).
    fn debug_end(&self, max_seconds: Option<f64>) -> Result<u64, String> {
        let s = max_seconds.unwrap_or(DEBUG_SECONDS);
        check(s.is_finite() && s > 0.0 && s <= MAX_RUN_SECONDS, || format!("max_seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        Ok(self.st().cpu.states + (s * STATES_PER_SECOND as f64) as u64)
    }

    fn step(&mut self, count: u32) -> Response {
        check((1..=MAX_STEP).contains(&count), || format!("count must be 1-{MAX_STEP}"))?;
        let pc = self.st().cpu.pc;
        self.debug.begin_step(pc);
        let log_before = self.debug.log.len() as u64 + self.debug.log_dropped;
        check(self.st().power.module_on(), || "the ECU is unpowered; run by seconds".into())?;
        let (t, stop) = self.advance_with(RunLimit { max: Some(count as u64), ..RunLimit::default() }, true);
        let pc = self.st().cpu.pc;
        self.debug.end(t.instructions, stop.as_ref(), pc, true);
        let mut v = self.run_value(&t, stop.as_ref(), log_before);
        if let Value::Map(m) = &mut v {
            m.push(("next".into(), self.st().cpu.decode_at(pc).to_string().into()));
        }
        Ok(v)
    }

    fn step_over(&mut self, max_seconds: Option<f64>) -> Response {
        let cpu = &self.st().cpu;
        match cpu.decode_at(cpu.pc).kind {
            crate::decode::Kind::Call { .. } | crate::decode::Kind::Scall { .. } => {
                let sp = cpu.sp();
                self.run_debug(debug::Goal::Over { sp }, max_seconds, true)
            }
            _ => self.step(1),
        }
    }

    fn step_out(&mut self, max_seconds: Option<f64>) -> Response {
        let sp = self.st().cpu.sp();
        self.run_debug(debug::Goal::Out { sp }, max_seconds, true)
    }

    /// Runs toward `goal` for at most `max_seconds`. `from_here`: the instruction at PC runs even
    /// on a breakpoint (a step); otherwise a run resumes as `run` does.
    fn run_debug(&mut self, goal: debug::Goal, max_seconds: Option<f64>, from_here: bool) -> Response {
        let end = self.debug_end(max_seconds)?;
        if from_here {
            let pc = self.st().cpu.pc;
            self.debug.begin_step(pc);
        } else {
            self.debug.begin_run();
        }
        self.debug.set_goal(goal);
        let log_before = self.debug.log.len() as u64 + self.debug.log_dropped;
        let (t, stop) = self.advance_with(RunLimit { end: Some(end), ..RunLimit::default() }, true);
        let pc = self.st().cpu.pc;
        self.debug.end(t.instructions, stop.as_ref(), pc, false);
        Ok(self.run_value(&t, stop.as_ref(), log_before))
    }

    fn stack(&self) -> Response {
        let p = self.program()?;
        let cpu = &self.st().cpu;
        let frames: Vec<Value> = debug::call_stack(cpu, p, STACK_WORDS)
            .iter()
            .map(|f| {
                map([
                    ("slot", hex(f.slot)),
                    ("ret", hex(f.ret)),
                    ("call", f.call.map(hex).into()),
                    ("target", f.target.map(hex).into()),
                    ("caller", Value::List(f.caller.iter().map(|&e| hex(e)).collect())),
                ])
            })
            .collect();
        Ok(map([
            ("pc", hex(cpu.pc)),
            ("sp", hex(cpu.sp())),
            ("functions", Value::List(p.functions_at(cpu.pc).iter().map(|f| hex(f.entry)).collect())),
            ("frames", Value::List(frames)),
        ]))
    }

    fn last_writer(&self, addr: u16, len: u16) -> Response {
        check((1..=256).contains(&len), || "len must be 1-256".into())?;
        check((addr as usize + len as usize) <= debug::TAP_RANGE, || format!("the last writer is kept below 0x{:04X}", debug::TAP_RANGE))?;
        let cpu = &self.st().cpu;
        let tap = cpu.bus.tap.as_deref().ok_or("no last-writer record: send {\"cmd\":\"track_writes\",\"on\":true} (or set a breakpoint or watchpoint) and run")?;
        let prog = self.program().ok();
        let list: Vec<Value> = (addr..addr + len)
            .map(|a| match tap.last_writer(a) {
                None => map([("addr", hex(a)), ("pc", Value::Null)]),
                Some((pc, states)) => {
                    let vector = (0x2010..=0x201E).contains(&pc) && pc % 2 == 0;
                    map([
                        ("addr", hex(a)),
                        ("pc", hex(pc)),
                        ("time_s", (states as f64 / STATES_PER_SECOND as f64).into()),
                        ("instruction", if vector { Value::from(format!("interrupt entry (vector 0x{pc:04X})")) } else { cpu.decode_at(pc).to_string().into() }),
                        ("functions", Value::List(prog.map(|p| p.functions_at(pc).iter().map(|f| hex(f.entry)).collect()).unwrap_or_default())),
                    ])
                }
            })
            .collect();
        Ok(map([("addr", hex(addr)), ("len", len.into()), ("writes", Value::List(list))]))
    }

    fn debug_log(&self, last: Option<usize>) -> Value {
        let lines = &self.debug.log;
        let from = last.map_or(0, |n| lines.len().saturating_sub(n));
        let list: Vec<Value> = lines[from..]
            .iter()
            .map(|l| map([("addr", hex(l.addr)), ("time_s", (l.states as f64 / STATES_PER_SECOND as f64).into()), ("text", l.text.clone().into())]))
            .collect();
        map([("count", lines.len().into()), ("dropped", self.debug.log_dropped.into()), ("lines", Value::List(list))])
    }

    // -------------------------------------------------------------------------- hex and compare

    /// The region map of the machine's ROM as it is now (edits included), with the verified
    /// ledger and the lookups recorded so far.
    pub fn region_map(&self) -> RegionMap {
        let (img, st) = (self.img(), self.st());
        RegionMap::build(&st.cpu.bus, &img.code, self.naming_ledger(), Some(&st.cursor))
    }

    /// The strategy's notes (bookmarks).
    pub fn notes(&self) -> &Notes {
        &self.notes
    }

    fn inspect(&self, addr: u16) -> Value {
        let (img, st) = (self.img(), self.st());
        let bus = &st.cpu.bus;
        let m = self.region_map();
        let r = m.at(addr);
        let b = bus.peek8(addr);
        let w = bus.peek16(addr);
        let mut v = vec![
            ("addr", hex(addr)),
            ("u8", b.into()),
            ("s8", (b as i8).into()),
            ("binary", format!("{b:08b}").into()),
            ("u16", w.into()),
            ("s16", (w as i16).into()),
            ("region", region_value(r)),
            ("at", m.describe(addr).into()),
        ];
        // The value in units of the entry's element at `addr`.
        let value = match (r.kind, r.scale) {
            (RegionKind::Table, Some(k)) => Some(if r.signed { b as i8 as f64 } else { b as f64 } * k),
            (RegionKind::Scalar, Some(k)) => {
                let size = match r.layout {
                    crate::regions::Layout::Array { size } => size,
                    _ => (r.len() as u16).min(2),
                };
                let first = r.lo + (addr - r.lo) / size.max(1) * size.max(1);
                let raw = if size == 2 { if r.signed { bus.peek16(first) as i16 as f64 } else { bus.peek16(first) as f64 } } else if r.signed { bus.peek8(first) as i8 as f64 } else { bus.peek8(first) as f64 };
                Some(raw * k)
            }
            (RegionKind::Ram, _) => r.entry.as_ref().and_then(|e| e.strip_prefix("ram.")).and_then(|id| img.ledger?.ram(id)).map(|e| crate::ledger::read_ram(e, &st.cpu)),
            _ => None,
        };
        v.push(("value", value.into()));
        // Flags at this byte: every bit an entry names.
        if let Some(l) = img.ledger {
            let flags: Vec<Value> = l.flags.iter().filter(|f| f.addr == addr).map(|f| map([("bit", f.bit.into()), ("flag", format!("flag.{}", f.id).into()), ("name", f.name.clone().into()), ("set", (b >> f.bit & 1 == 1).into())])).collect();
            if !flags.is_empty() {
                v.push(("flags", Value::List(flags)));
            }
        }
        v.push(("instruction", img.code.is_start(addr).then(|| st.cpu.decode_at(addr).to_string()).into()));
        v.push(("executed", self.executed.get(addr as usize).copied().unwrap_or(0).into()));
        let writer = bus.tap.as_deref().and_then(|t| t.last_writer(addr));
        v.push(("last_writer", writer.map_or(Value::Null, |(pc, _)| hex(pc))));
        v.push(("bookmarks", Value::List(self.notes.bookmarks_at(addr).map(|b| b.id.clone().into()).collect())));
        map_vec(v)
    }

    /// The compared session, or the refusal.
    fn other(&self) -> Result<&Session, String> {
        self.compare.as_deref().filter(|s| s.state.is_some()).ok_or_else(|| "no image to compare with (send compare_load first)".into())
    }

    /// The two images aligned over the bytes each maps (`image_first..=image_last`), with both
    /// region maps.
    fn alignment(&self) -> Result<(cmp::Alignment, RegionMap, RegionMap), String> {
        let other = self.other()?;
        let rom = |s: &Session| -> (Vec<u8>, u32) {
            let (img, bus) = (s.img(), &s.st().cpu.bus);
            ((img.first as u32..=img.last as u32).map(|a| bus.peek8(a as u16)).collect(), img.first as u32)
        };
        let ((a, a0), (b, b0)) = (rom(self), rom(other));
        Ok((cmp::align(&a, a0, &b, b0), self.region_map(), other.region_map()))
    }

    /// The differences left after `masks` (see [`Command::CompareBytes`]).
    fn masked_differences(al: &cmp::Alignment, ma: &RegionMap, mb: &RegionMap, masks: &Masks) -> Vec<cmp::DiffRange> {
        cmp::masked_differences(al, ma, mb, masks.header, masks.fill, &masks.ranges)
    }

    fn compare_bytes(&self, masks: Masks, limit: usize) -> Response {
        let (al, ma, mb) = self.alignment()?;
        let diffs = Self::masked_differences(&al, &ma, &mb, &masks);
        let sum = |k: DiffKind| -> u32 { diffs.iter().filter(|d| d.kind == k).map(|d| if k == DiffKind::OnlyB { d.b_len } else { d.a_len }).sum() };
        let same: u32 = al.ranges.iter().filter(|r| r.kind == DiffKind::Same).map(|r| r.a_len).sum();
        let list: Vec<Value> = diffs
            .iter()
            .take(limit)
            .map(|d| {
                let only_b = d.kind == DiffKind::OnlyB;
                map([
                    ("kind", d.kind.name().into()),
                    ("a", if only_b { Value::Null } else { hex(d.a as u16) }),
                    ("a_len", d.a_len.into()),
                    ("b", if d.kind == DiffKind::OnlyA { Value::Null } else { hex(d.b as u16) }),
                    ("b_len", d.b_len.into()),
                    ("at", if only_b { mb.describe(d.b as u16) } else { ma.describe(d.a as u16) }.into()),
                ])
            })
            .collect();
        let other = self.other()?;
        let side = |s: &Session| {
            let img = s.img();
            map([("name", img.name.clone().into()), ("strategy", img.identity.key().to_string().into()), ("calibration", img.identity.calibration.short().into()), ("first", hex(img.first)), ("last", hex(img.last))])
        };
        Ok(map([
            ("a", side(self)),
            ("b", side(other)),
            ("same_bytes", same.into()),
            ("changed_bytes", sum(DiffKind::Changed).into()),
            ("only_a_bytes", sum(DiffKind::OnlyA).into()),
            ("only_b_bytes", sum(DiffKind::OnlyB).into()),
            ("mask_header", masks.header.into()),
            ("mask_fill", masks.fill.into()),
            ("masks", mask_list(&masks.ranges)),
            ("count", diffs.len().into()),
            ("truncated", (diffs.len() > limit).into()),
            ("ranges", Value::List(list)),
        ]))
    }

    fn compare_regions(&self, masks: Masks) -> Response {
        let (al, ma, mb) = self.alignment()?;
        let diffs = Self::masked_differences(&al, &ma, &mb, &masks);
        let (ba, bb) = (&self.st().cpu.bus, &self.other()?.st().cpu.bus);
        let (in_a, only_b) = cmp::region_diffs(&diffs, &ma, &mb, &al, |x| ba.peek8(x), |x| bb.peek8(x));
        let list: Vec<Value> = in_a
            .iter()
            .map(|d| {
                let Value::Map(mut m) = region_value(&d.region) else { unreachable!() };
                m.push(("changed".into(), d.changed.into()));
                m.push(("b_lo".into(), d.b_lo.map(hex).into()));
                m.push(("cells".into(), d.cells.into()));
                m.push(("max_delta".into(), d.max_delta.into()));
                Value::Map(m)
            })
            .collect();
        let only: Vec<Value> = only_b
            .iter()
            .map(|(r, n)| {
                let Value::Map(mut m) = region_value(r) else { unreachable!() };
                m.push(("bytes".into(), (*n).into()));
                Value::Map(m)
            })
            .collect();
        Ok(map([("count", list.len().into()), ("regions", Value::List(list)), ("only_b", Value::List(only))]))
    }

    /// The two images' functions matched, built on first use for this pair of images.
    fn code_compare(&mut self) -> Result<&CodeCompare, String> {
        let key = {
            let other = self.other()?;
            format!("{} {}", image_hash(&self.img().bytes), image_hash(&other.img().bytes))
        };
        if self.code_compare.as_ref().map(|(k, _)| k) != Some(&key) {
            let (al, _, _) = self.alignment()?;
            let other = self.other()?;
            let (pa, pb) = (self.program()?, other.program()?);
            let (ba, bb) = (&self.st().cpu.bus, &other.st().cpu.bus);
            let (fa, fb) = (|x: u16| ba.peek8(x), |x: u16| bb.peek8(x));
            let cc = CodeCompare::build(&Side { prog: pa, byte: &fa }, &Side { prog: pb, byte: &fb }, al);
            self.code_compare = Some((key, cc));
        }
        Ok(&self.code_compare.as_ref().expect("built above").1)
    }

    fn compare_functions(&mut self, filter: &str, limit: usize) -> Response {
        check(["all", "changed", "same", "only"].contains(&filter), || format!("filter '{filter}': give all, changed, same or only"))?;
        self.code_compare()?;
        let cc = &self.code_compare.as_ref().expect("built").1;
        let mut rounds: Vec<(&'static str, usize)> = Vec::new();
        for p in &cc.pairs {
            match rounds.iter_mut().find(|r| r.0 == p.round.name()) {
                Some(r) => r.1 += 1,
                None => rounds.push((p.round.name(), 1)),
            }
        }
        let order = ["root", "bytes", "shape", "call graph", "calls", "score"];
        rounds.sort_by_key(|r| order.iter().position(|o| *o == r.0));
        let row_pair = |p: &crate::codediff::Pair| {
            let c = p.counts;
            map([
                ("a", hex(p.a)),
                ("b", hex(p.b)),
                ("state", if c.identical() { "same" } else { "changed" }.into()),
                ("round", p.round.name().into()),
                ("fact", p.round.fact().into()),
                ("similarity", ((c.similarity() * 1000.0).round() / 1000.0).into()),
                ("same", c.same.into()),
                ("changed", c.changed.into()),
                ("only_a", c.only_a.into()),
                ("only_b", c.only_b.into()),
                ("a_len", cc.len(true, p.a).into()),
                ("b_len", cc.len(false, p.b).into()),
            ])
        };
        let row_only = |e: u16, a_side: bool| map([("a", if a_side { hex(e) } else { Value::Null }), ("b", if a_side { Value::Null } else { hex(e) }), ("state", if a_side { "only a" } else { "only b" }.into()), ("a_len", if a_side { cc.len(true, e) } else { 0 }.into()), ("b_len", if a_side { 0 } else { cc.len(false, e) }.into())]);
        let mut rows: Vec<Value> = Vec::new();
        if filter != "only" {
            rows.extend(cc.pairs.iter().filter(|p| match filter {
                "changed" => !p.counts.identical(),
                "same" => p.counts.identical(),
                _ => true,
            }).map(row_pair));
        }
        if filter == "all" || filter == "only" {
            rows.extend(cc.only_a.iter().map(|&e| row_only(e, true)));
            rows.extend(cc.only_b.iter().map(|&e| row_only(e, false)));
        }
        let t = cc.totals();
        let identical = cc.pairs.iter().filter(|p| p.counts.identical()).count();
        let n = rows.len();
        rows.truncate(limit);
        Ok(map([
            ("functions_a", (cc.pairs.len() + cc.only_a.len()).into()),
            ("functions_b", (cc.pairs.len() + cc.only_b.len()).into()),
            ("matched", cc.pairs.len().into()),
            ("identical", identical.into()),
            ("changed", (cc.pairs.len() - identical).into()),
            ("only_a", cc.only_a.len().into()),
            ("only_b", cc.only_b.len().into()),
            ("rounds", map_vec(rounds.iter().map(|&(k, v)| (k, v.into())).collect())),
            ("instructions", map([("same", t.same.into()), ("changed", t.changed.into()), ("only_a", t.only_a.into()), ("only_b", t.only_b.into())])),
            ("similarity", ((t.similarity() * 1000.0).round() / 1000.0).into()),
            ("filter", filter.into()),
            ("count", n.into()),
            ("truncated", (n > limit).into()),
            ("functions", Value::List(rows)),
        ]))
    }

    fn compare_function(&mut self, at: u16) -> Response {
        self.code_compare()?;
        // An address inside a function stands for that function (the first matched one there).
        let inside: Vec<u16> = self.program()?.functions_at(at).iter().map(|f| f.entry).collect();
        let cc = &self.code_compare.as_ref().expect("built").1;
        let a = if cc.pair_of_a(at).is_some() { at } else { inside.iter().copied().find(|&e| cc.pair_of_a(e).is_some()).or(inside.first().copied()).unwrap_or(at) };
        let Some(p) = cc.pair_of_a(a).copied() else {
            return Err(if cc.only_a.contains(&a) { format!("{a:#06X} has no match in the compared image") } else { format!("no function starts at {a:#06X} (compare_functions lists them)") });
        };
        let (_, lines) = cc.lines(a).expect("a pair has lines");
        let (ca, cb) = (&self.st().cpu, &self.other()?.st().cpu);
        let text = |c: &crate::cpu::Cpu, x: Option<u16>| x.map_or(Value::Null, |x| c.decode_at(x).to_string().into());
        let list: Vec<Value> = lines
            .iter()
            .map(|l| map([("kind", l.kind.name().into()), ("a", l.a.map_or(Value::Null, hex)), ("b", l.b.map_or(Value::Null, hex)), ("a_text", text(ca, l.a)), ("b_text", text(cb, l.b)), ("why", l.why.into())]))
            .collect();
        let c = p.counts;
        let moved = lines.iter().filter(|l| l.kind == LineKind::Same && l.a != l.b).count();
        Ok(map([
            ("a", hex(p.a)),
            ("b", hex(p.b)),
            ("round", p.round.name().into()),
            ("fact", p.round.fact().into()),
            ("similarity", ((c.similarity() * 1000.0).round() / 1000.0).into()),
            ("same", c.same.into()),
            ("changed", c.changed.into()),
            ("only_a", c.only_a.into()),
            ("only_b", c.only_b.into()),
            ("moved", moved.into()),
            ("lines", Value::List(list)),
        ]))
    }

    /// Runs `f` over the two images' calibration entries (`crate::caldiff`), with both sides.
    fn with_cal<R>(&mut self, f: impl FnOnce(&CalSide, &CalSide, Vec<EntryDiff>) -> R) -> Result<R, String> {
        // The function match carries entries the ledger and the alignment cannot (8061 only).
        let has_code = self.code_compare().is_ok();
        let (al, ma, mb) = self.alignment()?;
        let other = self.other()?;
        let code = if has_code { self.code_compare.as_ref().map(|c| &c.1) } else { None };
        let (ba, bb) = (&self.st().cpu.bus, &other.st().cpu.bus);
        let (fa, fb) = (|x: u16| ba.peek8(x), |x: u16| bb.peek8(x));
        let a = CalSide { map: &ma, prog: self.program().ok(), ledger: self.naming_ledger(), byte: &fa };
        let b = CalSide { map: &mb, prog: other.program().ok(), ledger: other.naming_ledger(), byte: &fb };
        let es = caldiff::entries(&a, &b, &al, code);
        Ok(f(&a, &b, es))
    }

    fn compare_cal(&mut self, filter: &str, limit: usize) -> Response {
        check(["changed", "all", "missing"].contains(&filter), || format!("filter '{filter}': give changed, all or missing"))?;
        let filter = filter.to_string();
        self.with_cal(move |_, _, es| {
            let found = es.iter().filter(|e| e.a.is_some() && e.b.is_some()).count();
            let differ = es.iter().filter(|e| e.differs()).count();
            let mut hows: Vec<(&'static str, usize)> = Vec::new();
            for e in &es {
                if let Some(h) = e.how {
                    match hows.iter_mut().find(|x| x.0 == h.name()) {
                        Some(x) => x.1 += 1,
                        None => hows.push((h.name(), 1)),
                    }
                }
            }
            let rows: Vec<Value> = es
                .iter()
                .filter(|e| match filter.as_str() {
                    "changed" => e.differs(),
                    "missing" => e.a.is_none() || e.b.is_none(),
                    _ => true,
                })
                .map(entry_row)
                .collect();
            let n = rows.len();
            map([
                ("entries", es.len().into()),
                ("found", found.into()),
                ("changed", differ.into()),
                ("missing", (es.len() - found).into()),
                ("how", map_vec(hows.iter().map(|&(k, v)| (k, v.into())).collect())),
                ("filter", filter.clone().into()),
                ("count", n.into()),
                ("truncated", (n > limit).into()),
                ("rows", Value::List(rows.into_iter().take(limit).collect())),
            ])
        })
    }

    fn compare_entry(&mut self, entry: &str) -> Response {
        let entry = entry.to_string();
        self.with_cal(move |a, b, es| {
            let e = es.iter().find(|e| e.entry == entry).ok_or_else(|| format!("no entry {entry} on either side (compare_cal lists them)"))?;
            let Value::Map(mut m) = entry_row(e) else { unreachable!() };
            let list = |v: &[f64]| Value::List(v.iter().map(|&x| x.into()).collect());
            let pts = |v: &[(f64, f64)]| Value::List(v.iter().map(|&(x, y)| Value::List(vec![x.into(), y.into()])).collect());
            match caldiff::values(a, b, e) {
                Some(Values::Table { rows, cols, row_name, col_name, unit, a, b }) => {
                    let delta: Vec<f64> = a.iter().zip(&b).map(|(x, y)| y - x).collect();
                    m.extend([("rows".into(), list(&rows)), ("cols".into(), list(&cols)), ("row_name".into(), row_name.into()), ("col_name".into(), col_name.into()), ("unit".into(), unit.into()), ("a_values".into(), list(&a)), ("b_values".into(), list(&b)), ("delta".into(), list(&delta))]);
                }
                Some(Values::Curve { x_unit, y_unit, a, b }) => {
                    m.extend([("x_unit".into(), x_unit.into()), ("y_unit".into(), y_unit.into()), ("a_points".into(), pts(&a)), ("b_points".into(), pts(&b))]);
                }
                Some(Values::Scalar { unit, a, b }) => {
                    m.extend([("unit".into(), unit.into()), ("a_values".into(), list(&a)), ("b_values".into(), list(&b))]);
                }
                Some(Values::Flag { bit, a, b }) => {
                    m.extend([("bit".into(), bit.into()), ("a_value".into(), a.into()), ("b_value".into(), b.into())]);
                }
                None => {}
            }
            Ok(Value::Map(m))
        })?
    }

    fn compare_copy(&mut self, entries: &[String], changed: bool) -> Response {
        check(changed || !entries.is_empty(), || "name entries to copy, or send changed: true".into())?;
        let want: Vec<String> = entries.to_vec();
        let plan: Result<Vec<(String, u16, Vec<u8>)>, String> = self.with_cal(move |a, b, es| {
            let mut out = Vec::new();
            for w in &want {
                check(es.iter().any(|e| &e.entry == w), || format!("no entry {w} on either side"))?;
            }
            for e in es.iter().filter(|e| want.contains(&e.entry) || (changed && e.differs())) {
                let (addr, bytes) = caldiff::copy_bytes(a, b, e)?;
                out.push((e.entry.clone(), addr, bytes));
            }
            Ok(out)
        })?;
        let plan = plan?;
        let mut copied = Vec::new();
        for (entry, addr, bytes) in plan {
            let n = bytes.len();
            // Through `execute`, so each edit is logged as a poke_cal of its own.
            for (k, chunk) in bytes.chunks(MAX_BYTES).enumerate() {
                self.execute(Command::PokeCal { addr: addr + (k * MAX_BYTES) as u16, bytes: chunk.to_vec() })?;
            }
            copied.push(map([("entry", entry.into()), ("addr", hex(addr)), ("bytes", n.into())]));
        }
        Ok(map([("count", copied.len().into()), ("copied", Value::List(copied)), ("edits", self.st().edits.len().into())]))
    }

    // -------------------------------------------------------------------------- probes

    /// Parses the watch expressions (refusing a bad one before anything runs).
    fn watches(&self, watch: &[String]) -> Result<Vec<Expr>, String> {
        check(!watch.is_empty(), || "give at least one watch expression".into())?;
        let es: Vec<Expr> = watch.iter().map(|w| Expr::parse(w).map_err(|e| format!("watch '{w}': {e}"))).collect::<Result<_, _>>()?;
        let ledger = self.img().ledger;
        for e in &es {
            e.eval(&self.st().cpu, ledger).map_err(|err| format!("watch '{}': {err}", e.text))?;
        }
        Ok(es)
    }

    fn eval_all(&self, es: &[Expr]) -> Vec<f64> {
        let ledger = self.img().ledger;
        es.iter().map(|e| e.eval(&self.st().cpu, ledger).unwrap_or(f64::NAN)).collect()
    }

    fn probe(&mut self, change: Vec<Command>, watch: &[String], seconds: f64) -> Response {
        check(seconds.is_finite() && seconds > 0.0 && seconds <= MAX_RUN_SECONDS, || format!("seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        check(!change.is_empty(), || "give at least one change command".into())?;
        for c in &change {
            check(
                matches!(c, Command::PokeCal { .. } | Command::SetAd { .. } | Command::SetHsi { .. } | Command::SetPipRpm { .. } | Command::SetHsiWave { .. } | Command::WriteRam { .. } | Command::Engine(_)),
                || format!("a probe changes inputs, RAM or calibration, not '{}'", c.name()),
            )?;
        }
        let es = self.watches(watch)?;
        let base = self.st().clone();
        let executed = self.executed.clone();
        let result = (|| {
            self.advance_seconds(seconds);
            let a = self.eval_all(&es);
            *self.st_mut() = base.clone();
            for c in change {
                self.dispatch(c)?;
            }
            self.advance_seconds(seconds);
            let b = self.eval_all(&es);
            Ok::<_, String>((a, b))
        })();
        // Left as it was, whatever happened.
        *self.st_mut() = base;
        self.executed = executed;
        let (a, b) = result?;
        let rows: Vec<Value> = es
            .iter()
            .zip(a.iter().zip(&b))
            .map(|(e, (&x, &y))| map([("expr", e.text.clone().into()), ("base", x.into()), ("changed", y.into()), ("delta", (y - x).into())]))
            .collect();
        Ok(map([("seconds", seconds.into()), ("watch", Value::List(rows))]))
    }

    fn sweep(&mut self, channel: u8, from: u16, to: u16, steps: u16, watch: &[String], seconds: f64) -> Response {
        check(channel < 16 && from <= 1023 && to <= 1023, || "channel 0-15, counts 0-1023".into())?;
        check((2..=64).contains(&steps), || "steps must be 2-64".into())?;
        check(seconds.is_finite() && seconds > 0.0 && seconds <= 60.0, || "seconds must be more than 0 and at most 60 per step".into())?;
        let es = self.watches(watch)?;
        let base = self.st().clone();
        let executed = self.executed.clone();
        let mut xs = Vec::new();
        let mut ys: Vec<Vec<f64>> = vec![Vec::new(); es.len()];
        let mut err = None;
        for i in 0..steps {
            let x = (from as f64 + (to as f64 - from as f64) * i as f64 / (steps - 1) as f64).round() as u16;
            *self.st_mut() = base.clone();
            if let Err(e) = self.set_ad(channel, x) {
                err = Some(e);
                break;
            }
            self.advance_seconds(seconds);
            xs.push(x as f64);
            for (k, v) in self.eval_all(&es).into_iter().enumerate() {
                ys[k].push(v);
            }
        }
        *self.st_mut() = base;
        self.executed = executed;
        if let Some(e) = err {
            return Err(e);
        }
        let fits: Vec<Value> = es
            .iter()
            .zip(&ys)
            .map(|(e, y)| {
                let (slope, intercept, worst) = linear_fit(&xs, y);
                map([
                    ("expr", e.text.clone().into()),
                    ("values", Value::List(y.iter().map(|&v| v.into()).collect())),
                    ("slope", slope.into()),
                    ("intercept", intercept.into()),
                    ("max_residual", worst.into()),
                ])
            })
            .collect();
        Ok(map([("channel", channel.into()), ("counts", Value::List(xs.iter().map(|&x| (x as i64).into()).collect())), ("fits", Value::List(fits))]))
    }

    /// The curve whose lookup result the code stores at RAM `mem`: a writer of `mem` (program
    /// database) after a lookup call in its block or the block before, and the curve the run
    /// recorded for that call (INFERENCE from the code, FACT for the run's call).
    fn normaliser_of(&self, mem: u16) -> Vec<u16> {
        let Ok(prog) = self.program() else { return Vec::new() };
        let cursor = &self.st().cursor;
        let mut out = Vec::new();
        for x in prog.xrefs_to(mem, 1).iter().filter(|x| x.kind == crate::program::XrefKind::Write) {
            let Some(b) = prog.block_at(x.from) else { continue };
            let lo = prog.blocks.iter().find(|p| p.end == b.start as u32).map_or(b.start, |p| p.start);
            let call = prog.calls.iter().filter(|c| c.lookup.is_some() && c.site >= lo && c.site < x.from).last();
            if let Some(c) = call {
                let rets = [c.return_to(), c.site.wrapping_add(c.len as u16)];
                for (f, _) in cursor.functions().into_iter().filter(|(f, _)| cursor.callers(*f).iter().any(|r| rets.contains(r))) {
                    if !out.contains(&f) {
                        out.push(f);
                    }
                }
            }
        }
        out
    }

    fn axis(&self, addr: u16) -> Response {
        let st = self.st();
        let hit = st.cursor.get(addr).ok_or_else(|| format!("table 0x{addr:04X} has not been read since the load (run the strategy first)"))?;
        let d = self.lookup_details(addr, Some(LookupKind::Table))?;
        let ledger = self.img().ledger;
        let def = ledger.and_then(|l| l.tables.iter().find(|t| t.def.addr == addr));
        let nrows = def.map_or(hit.max_row as usize + 1, |t| t.def.nrows());
        let ncols = hit.ncols as usize;
        let mut axes = Vec::new();
        for (what, n, pos) in [("row", nrows, hit.row), ("column", ncols, hit.col)] {
            // The curves the position may come from: the argument's source, what it copies, or the
            // curves whose result the code stores in the RAM word it is read from.
            let mut candidates: Vec<u16> = Vec::new();
            for a in d.calls.iter().flat_map(|c| c.args.iter()).filter(|a| a.what == what) {
                for src in [a.via.as_ref(), Some(&a.source)].into_iter().flatten() {
                    match src {
                        details::Source::Call { lookup: Some((LookupKind::Function, f)), .. } => candidates.push(*f),
                        details::Source::Memory { addr, .. } => candidates.extend(self.normaliser_of(*addr)),
                        _ => {}
                    }
                }
            }
            candidates.dedup();
            // The one whose output now is the table's position (both read in the same run).
            let now = |f: u16| -> Option<f64> {
                let h = st.cursor.get_fn(f)?;
                let w = if h.word { Width::Word } else { Width::Byte };
                let pts = tables::read_function(&st.cpu.bus, f, w, h.x_signed, h.y_signed.unwrap_or(false));
                let x = if h.x_signed { if h.word { h.input as i16 as f64 } else { h.input as i8 as f64 } } else { h.input as f64 };
                Some(interp(&pts, x))
            };
            let best = candidates.iter().copied().min_by(|&a, &b| {
                let d = |f: u16| now(f).map_or(f64::MAX, |y| (y / 256.0 - pos).abs().min((y - pos).abs()));
                d(a).total_cmp(&d(b))
            });
            // Ambiguous when another candidate gives the same position now (within 1/256): the run
            // cannot tell them apart, and a probe of either curve would.
            let dist = |f: u16| now(f).map_or(f64::MAX, |y| (y / 256.0 - pos).abs().min((y - pos).abs()));
            let ambiguous = best.is_some_and(|b| candidates.iter().any(|&c| c != b && (dist(c) - dist(b)).abs() < 1.0 / 256.0));
            let Some(f) = best else {
                axes.push(map([("axis", what.into()), ("normaliser", Value::Null), ("position", pos.into())]));
                continue;
            };
            let fdef = ledger.and_then(|l| l.functions.iter().find(|x| x.def.addr == f));
            let fh = st.cursor.get_fn(f);
            let (word, xs, ys) = match (fh, fdef) {
                (Some(h), _) => (h.word, h.x_signed, h.y_signed.unwrap_or(false)),
                (None, Some(e)) => (e.def.width == Width::Word, e.def.x_signed, e.def.y_signed),
                (None, None) => (false, false, false),
            };
            let pts = tables::read_function(&st.cpu.bus, f, if word { Width::Word } else { Width::Byte }, xs, ys);
            // Whole rows are at Y = k × scale: 256 when the curve's outputs are 8.8 positions
            // (they run past the table's size), else 1. The run's position checks it.
            let ymax = pts.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
            let scale = if ymax > (n as f64 + 1.0) * 4.0 { 256.0 } else { 1.0 };
            let y_now = fh.map(|h| interp(&pts, if xs { if word { h.input as i16 as f64 } else { h.input as i8 as f64 } } else { h.input as f64 }));
            let breaks: Vec<Option<f64>> = (0..n).map(|k| invert(&pts, k as f64 * scale)).collect();
            let x_scale = fdef.map(|e| e.def.x_scale);
            axes.push(map([
                ("axis", what.into()),
                ("normaliser", hex(f)),
                ("candidates", Value::List(candidates.iter().map(|&c| hex(c)).collect())),
                ("ambiguous", ambiguous.into()),
                ("entry", fdef.map(|e| format!("function.{}", e.id)).into()),
                ("y_per_index", scale.into()),
                ("position", pos.into()),
                ("normaliser_now", y_now.map(|y| y / scale).into()),
                ("breakpoints_raw", Value::List(breaks.iter().map(|b| (*b).into()).collect())),
                ("breakpoints", x_scale.map_or(Value::Null, |k| Value::List(breaks.iter().map(|b| b.map(|x| x * k).into()).collect()))),
            ]));
        }
        Ok(map([("addr", hex(addr)), ("rows", nrows.into()), ("cols", ncols.into()), ("axes", Value::List(axes))]))
    }

    // -------------------------------------------------------------------------- data information (HX2)

    /// `lo..=hi`, defaulting to the image's mapped bytes, checked.
    fn span(&self, lo: Option<u16>, hi: Option<u16>) -> Result<(u16, u16), String> {
        let img = self.img();
        let (lo, hi) = (lo.unwrap_or(img.first), hi.unwrap_or(img.last));
        check(lo <= hi, || format!("lo 0x{lo:04X} is above hi 0x{hi:04X}"))?;
        Ok((lo, hi))
    }

    fn read_heat(&self, lo: Option<u16>, hi: Option<u16>, limit: Option<u32>) -> Response {
        let (lo, hi) = self.span(lo, hi)?;
        check(!self.heat.is_empty(), || "no read heat: send {\"cmd\":\"track_reads\",\"on\":true} and run, or a census with heat".into())?;
        let rmap = self.region_map();
        let ranges: Vec<datainfo::HeatRange> = datainfo::heat_ranges(&rmap, &self.heat, lo).into_iter().filter(|r| r.lo <= hi).collect();
        let bytes = |f: &dyn Fn(&datainfo::HeatRange) -> bool| ranges.iter().filter(|r| f(r)).map(|r| (r.hi - r.lo) as u64 + 1).sum::<u64>();
        let total = bytes(&|_| true);
        let defined = bytes(&|r| r.entry.is_some());
        let mut kinds: Vec<(String, Value)> = Vec::new();
        for k in datainfo::CLASSES {
            let n = bytes(&|r| r.entry.is_none() && r.kind == k);
            if n > 0 && !kinds.iter().any(|(name, _)| name == k.name()) {
                kinds.push((k.name().to_string(), n.into()));
            }
        }
        let undefined: Vec<&datainfo::HeatRange> = ranges.iter().filter(|r| r.entry.is_none()).collect();
        let limit = limit.unwrap_or(500) as usize;
        let range_value = |r: &datainfo::HeatRange| {
            map_value(vec![("lo", hex(r.lo)), ("hi", hex(r.hi)), ("bytes", ((r.hi - r.lo) as u32 + 1).into()), ("reads", r.reads.into()), ("kind", r.kind.name().into()), ("entry", r.entry.clone().into()), ("at", rmap.describe(r.lo).into())])
        };
        Ok(map([
            ("lo", hex(lo)),
            ("hi", hex(hi)),
            ("bytes_read", total.into()),
            ("in_entries", defined.into()),
            ("not_defined", (total - defined).into()),
            ("not_defined_by_kind", Value::Map(kinds)),
            ("undefined", Value::List(undefined.iter().take(limit).map(|r| range_value(r)).collect())),
            ("truncated", (undefined.len() > limit).into()),
        ]))
    }

    fn data_info(&self, lo: Option<u16>, hi: Option<u16>, window: Option<u32>) -> Response {
        let (lo, hi) = self.span(lo, hi)?;
        let w = window.unwrap_or(256);
        check((16..=0x10000).contains(&w), || "window must be 16-65536 bytes".into())?;
        let rmap = self.region_map();
        let bus = &self.st().cpu.bus;
        let wins = datainfo::windows(bus, &rmap, &self.heat, lo, hi, w);
        let list = wins
            .iter()
            .map(|x| {
                let classes: Vec<(String, Value)> = datainfo::CLASSES.iter().zip(&x.classes).filter(|(_, n)| **n > 0).map(|(k, n)| (k.name().to_string(), (*n).into())).collect();
                map_value(vec![("lo", hex(x.lo)), ("hi", hex(x.hi)), ("entropy", ((x.entropy * 1000.0).round() / 1000.0).into()), ("classes", Value::Map(classes)), ("reads", x.reads.into()), ("read_bytes", x.read_bytes.into())])
            })
            .collect();
        let hist = datainfo::histogram(bus, lo, hi);
        Ok(map([
            ("lo", hex(lo)),
            ("hi", hex(hi)),
            ("window", w.into()),
            ("entropy", ((datainfo::entropy(&datainfo::bytes(bus, lo, hi)) * 1000.0).round() / 1000.0).into()),
            ("heat", (!self.heat.is_empty()).into()),
            ("windows", Value::List(list)),
            ("histogram", Value::List(hist.iter().map(|&c| c.into()).collect())),
        ]))
    }

    fn find(&self, pattern: datainfo::Pattern, lo: Option<u16>, hi: Option<u16>, entry: Option<String>, limit: Option<u32>) -> Response {
        let rmap = self.region_map();
        let (lo, hi) = match &entry {
            Some(e) => {
                let r = rmap.regions().iter().find(|r| r.entry.as_deref() == Some(e.as_str())).ok_or_else(|| format!("no entry {e} in the image's map"))?;
                (r.lo, r.hi)
            }
            None => self.span(lo, hi)?,
        };
        let limit = limit.unwrap_or(200) as usize;
        let (found, more) = datainfo::find(&self.st().cpu, &self.img().code, &pattern, lo, hi, limit);
        let list = found.iter().map(|f| map_value(vec![("addr", hex(f.addr)), ("len", f.len.into()), ("text", f.text.clone().into()), ("at", rmap.describe(f.addr).into())])).collect();
        Ok(map([("lo", hex(lo)), ("hi", hex(hi)), ("count", found.len().into()), ("more", more.into()), ("results", Value::List(list))]))
    }

    /// The column count of a table at `lo` of `bytes`: from the run's record, the code, or the
    /// bytes, with what each source says.
    pub fn column_guess(&self, lo: u16, bytes: &[u8], signed: bool) -> Result<Value, String> {
        let st = self.st();
        let run = st.cursor.get(lo).map(|h| h.ncols as u16);
        let code: Vec<(u16, u16, u16)> = self.program().map(|p| crate::visual::code_columns(&self.details_scope(), p).into_iter().filter(|c| c.0 == lo).collect()).unwrap_or_default();
        let bytes_guess = crate::visual::guess_from_bytes(bytes, signed);
        let (cols, from) = match (run, code.first(), bytes_guess.cols) {
            (Some(c), _, _) => (Some(c), crate::visual::From::Run),
            (None, Some(c), _) => (Some(c.1), crate::visual::From::Code),
            (None, None, Some(c)) => (Some(c), crate::visual::From::Bytes),
            (None, None, None) => (None, crate::visual::From::Flat),
        };
        Ok(map([
            ("cols", cols.map_or(Value::Null, Value::from)),
            ("from", from.name().into()),
            ("run", run.map_or(Value::Null, Value::from)),
            ("code", Value::List(code.iter().map(|c| map([("cols", c.1.into()), ("site", hex(c.2))])).collect())),
            ("bytes", bytes_guess.cols.map_or(Value::Null, Value::from)),
            ("scores", Value::List(bytes_guess.scores.iter().map(|(c, s)| map([("cols", (*c).into()), ("score", ((s * 1000.0).round() / 1000.0).into())])).collect())),
        ]))
    }

    fn slice(&self, addr: u16, len: u8) -> Response {
        check((1..=4).contains(&len), || "len must be 1-4 bytes".into())?;
        let prog = self.program()?;
        let rom_start = self.st().cpu.bus.rom_start;
        let sl = crate::slice::slice(prog, &self.details_scope(), rom_start, addr, len, 200_000);
        let rmap = self.region_map();
        let cal: Vec<Value> = sl
            .cal
            .values()
            .map(|c| {
                let r = rmap.at(c.addr);
                map_value(vec![("addr", hex(c.addr)), ("via", c.via.name().into()), ("at", hex(c.at)), ("depth", c.depth.into()), ("entry", r.entry.clone().into()), ("region", rmap.describe(c.addr).into())])
            })
            .collect();
        let ram_names: Vec<Value> = self
            .naming_ledger()
            .map(|l| l.ram.iter().filter(|e| matches!(e.loc, crate::ledger::RamLoc::Value { addr, .. } | crate::ledger::RamLoc::Bit { addr, .. } if sl.ram.contains(&addr))).map(|e| Value::from(format!("ram.{}", e.id))).collect())
            .unwrap_or_default();
        let entries: Vec<Value> = {
            let mut v: Vec<String> = sl.cal.values().filter_map(|c| rmap.at(c.addr).entry.clone()).collect();
            v.sort();
            v.dedup();
            v.into_iter().map(Value::from).collect()
        };
        Ok(map([
            ("addr", hex(addr)),
            ("len", len.into()),
            ("instructions", sl.instructions.len().into()),
            ("code", Value::List(sl.instructions.iter().take(2000).map(|&a| hex(a)).collect())),
            ("ram_bytes", sl.ram.len().into()),
            ("ram", Value::List(ram_names)),
            ("entries", Value::List(entries)),
            ("calibration", Value::List(cal)),
            ("unresolved_lookups", Value::List(sl.unresolved_lookups.iter().map(|&a| hex(a)).collect())),
            ("truncated", sl.truncated.into()),
        ]))
    }

    fn find_value(&mut self, op: ScanOp, width: u8, signed: bool) -> Response {
        let last = self.scan.take();
        let bus = &self.st().cpu.bus;
        let read = |a: u16, w: u8, sg: bool| -> i64 {
            match (w, sg) {
                (1, false) => bus.peek8(a) as i64,
                (1, true) => bus.peek8(a) as i8 as i64,
                (_, false) => bus.peek16(a) as i64,
                (_, true) => bus.peek16(a) as i16 as i64,
            }
        };
        let scan = match (op, last) {
            (ScanOp::Start, _) => {
                check(width == 1 || width == 2, || "width must be byte or word".into())?;
                let top = bus.rom_start;
                let step = if width == 2 { 2 } else { 1 };
                let cands = (0x18u16..top).step_by(step).map(|a| (a, read(a, width, signed))).collect();
                ValueScan { width, signed, cands, steps: 1 }
            }
            (_, None) => return Err("find_value: start first ({\"cmd\":\"find_value\",\"op\":\"start\"})".into()),
            (op, Some(mut sc)) => {
                let (w, sg) = (sc.width, sc.signed);
                sc.cands = sc.cands.into_iter().filter_map(|(a, last)| {
                    let now = read(a, w, sg);
                    op.keeps(last, now).then_some((a, now))
                }).collect();
                sc.steps += 1;
                sc
            }
        };
        let rmap = self.region_map();
        let names = self.naming_ledger();
        let list: Vec<Value> = scan
            .cands
            .iter()
            .take(50)
            .map(|&(a, v)| {
                let name = names.and_then(|l| l.ram.iter().find(|e| matches!(e.loc, crate::ledger::RamLoc::Value { addr, .. } if addr == a)).map(|e| format!("ram.{}", e.id)));
                map_value(vec![("addr", hex(a)), ("value", v.into()), ("name", name.into()), ("at", rmap.describe(a).into())])
            })
            .collect();
        let v = map([
            ("op", op.name().into()),
            ("step", scan.steps.into()),
            ("width", if scan.width == 1 { "byte" } else { "word" }.into()),
            ("count", scan.cands.len().into()),
            ("candidates", Value::List(list)),
        ]);
        self.scan = Some(scan);
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn view_as(&self, lo: u16, hi: u16, view: ViewKind, cols: Option<u16>, signed: bool, word: bool, y_signed: bool) -> Response {
        check(lo <= hi, || format!("lo 0x{lo:04X} is above hi 0x{hi:04X}"))?;
        check(hi as u32 - lo as u32 + 1 <= 4096, || "view at most 4096 bytes".into())?;
        let bytes = datainfo::bytes(&self.st().cpu.bus, lo, hi);
        let mut out = vec![("lo", hex(lo)), ("hi", hex(hi)), ("as", view.name().into())];
        match view {
            ViewKind::Table => {
                let guess = self.column_guess(lo, &bytes, signed)?;
                let c = cols.or_else(|| guess.get("cols").and_then(Value::as_i64).map(|c| c as u16)).unwrap_or(16);
                check((1..=255).contains(&c), || "cols must be 1-255".into())?;
                let rows = crate::visual::as_table(&bytes, c, signed);
                out.push(("cols", c.into()));
                out.push(("rows", rows.len().into()));
                out.push(("guess", guess));
                out.push(("cells", Value::List(rows.into_iter().map(|r| Value::List(r.into_iter().map(Value::from).collect())).collect())));
            }
            ViewKind::Curve => {
                let pairs = crate::visual::as_pairs(&bytes, word, signed, y_signed);
                out.push(("points", Value::List(pairs.into_iter().map(|(x, y)| Value::List(vec![x.into(), y.into()])).collect())));
            }
            ViewKind::Words => {
                out.push(("words", Value::List(crate::visual::as_words(&bytes, signed).into_iter().map(Value::from).collect())));
            }
        }
        Ok(map_value(out))
    }

    fn checksum(&self, lo: Option<u16>, hi: Option<u16>) -> Response {
        let (img, st) = (self.img(), self.st());
        let bus = &st.cpu.bus;
        let id = &img.identity;
        let mapped: Vec<u8> = datainfo::bytes(bus, img.first, img.last);
        let mut m = vec![
            ("strategy", Value::from(id.key().to_string())),
            ("calibration", id.calibration.to_string().into()),
            ("sha256", crate::sha256::hex(&img.bytes).into()),
            ("sha256_now", crate::sha256::hex(&mapped).into()),
            ("edits", st.edits.len().into()),
        ];
        match (id.fingerprint.checksum_table, id.checksum_end) {
            (Some(table), Some(end)) => {
                let sum = datainfo::word_sum(bus, 0x2000, end);
                m.extend([
                    ("table", hex(table)),
                    ("range", Value::List(vec![hex(0x2000), hex(end)])),
                    ("sum", hex(sum)),
                    ("holds", (sum == 0).into()),
                    // What a correction word would have to change by to bring the sum back to 0.
                    ("fix", hex(0u16.wrapping_sub(sum))),
                ]);
            }
            _ => m.push(("table", Value::Null)),
        }
        if lo.is_some() || hi.is_some() {
            let (a, b) = self.span(lo, hi)?;
            m.push(("selection", map_value(vec![("lo", hex(a)), ("hi", hex(b)), ("word_sum", hex(datainfo::word_sum(bus, a & !1, b))), ("byte_sum", (datainfo::byte_sum(bus, a, b) as i64).into())])));
        }
        Ok(map_value(m))
    }

    // -------------------------------------------------------------------------- draft

    fn draft_ref(&self) -> Result<&Draft, String> {
        self.draft.as_deref().ok_or_else(|| NO_DRAFT.into())
    }

    /// Applies one edit to the draft and gives its status.
    fn draft_edit(&mut self, f: impl FnOnce(&mut Draft) -> Result<(), String>) -> Response {
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        f(d)?;
        self.refresh_preview();
        Ok(self.draft_ref()?.status())
    }

    /// Loads the draft for the preview when it is on (a draft that does not load keeps the last
    /// preview that did).
    fn refresh_preview(&mut self) {
        if !self.preview_on {
            self.preview = None;
            return;
        }
        if let Some(Ok(l)) = self.draft.as_ref().map(|d| d.ledger()) {
            let def = l.preview_definition();
            self.preview = Some(Box::new((l, def)));
        }
    }

    /// Whether the preview names the loaded image (the draft's strategy is the image's).
    fn preview_applies(&self) -> Option<&(StrategyLedger, Definition)> {
        let p = self.preview.as_deref()?;
        (self.image.as_ref()?.identity.key() == p.0.key).then_some(p)
    }

    /// The ledger that names things: the draft's while its preview applies, else the verified one.
    fn naming_ledger(&self) -> Option<&StrategyLedger> {
        self.preview_applies().map(|p| &p.0).or(self.image.as_ref().and_then(|i| i.ledger))
    }

    /// The definition that names lookups (as [`Session::naming_ledger`]).
    fn naming_definition(&self) -> Option<&Definition> {
        self.preview_applies().map(|p| &p.1).or(self.image.as_ref().and_then(|i| i.definition.as_ref()))
    }

    fn preview_value(&self) -> Value {
        let loads = self.draft.as_ref().map(|d| d.problems().is_empty());
        map([
            ("on", self.preview_on.into()),
            ("applies", self.preview_applies().is_some().into()),
            ("loads", loads.map_or(Value::Null, Value::from)),
            ("tables", self.preview.as_ref().map_or(Value::Null, |p| p.1.tables.len().into())),
            ("functions", self.preview.as_ref().map_or(Value::Null, |p| p.1.functions.len().into())),
        ])
    }

    fn draft_open(&mut self, path: Option<String>) -> Response {
        if let Some(d) = &self.draft {
            let n = d.changes().len();
            check(n == 0, || format!("the draft of {} has {n} changed entr{} (draft_write or draft_discard it first)", d.source, if n == 1 { "y" } else { "ies" }))?;
        }
        let d = match path {
            Some(p) => Draft::open_file(Path::new(&p)).map_err(|e| format!("draft_open: {e}"))?,
            None => {
                let l = self.image.as_ref().and_then(|i| i.ledger).ok_or("no ledger is verified for the loaded image (or no image is loaded): give draft_open the ledger's path")?;
                Draft::open_ledger(l).map_err(|e| format!("draft_open: {e}"))?
            }
        };
        let v = d.status();
        self.draft = Some(Box::new(d));
        Ok(v)
    }

    /// `[identity]` keys of the draft: (short_name, reference member id) and that member's keys.
    fn draft_reference(d: &Draft) -> Result<(String, String, Vec<(String, crate::toml::Value)>), String> {
        let id = d.entry("identity").ok_or("the draft has no [identity]")?;
        let get = |k: &str| id.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_str()).map(str::to_string);
        let short = get("short_name").or_else(|| get("strategy")).ok_or("the draft's [identity] has no short_name")?;
        let reference = get("reference").ok_or("the draft's [identity] has no reference member")?;
        let member = d.entry(&format!("members.{reference}")).ok_or_else(|| format!("the draft has no [members.{reference}]"))?;
        Ok((short, reference, member))
    }

    fn define_lookup(&mut self, addr: u16, kind: Option<LookupKind>, id: Option<String>) -> Response {
        let det = self.lookup_details(addr, kind)?;
        if let Some((e, _)) = &det.entry {
            return Err(format!("0x{addr:04X} is already defined in the ledger as {e}"));
        }
        let id = id.unwrap_or_else(|| draft::default_id(det.kind, addr));
        let entries = draft::lookup_entries(&det, &id);
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        for (e, _) in &entries {
            check(d.entry(e).is_none(), || format!("the draft already has {e}"))?;
        }
        if let Some(e) = d.entry_at(det.kind, addr) {
            return Err(format!("0x{addr:04X} is already defined in the draft as {e}"));
        }
        let saved = d.clone();
        for (e, fields) in entries {
            if let Err(err) = d.define(&e, fields, true) {
                **d = *saved;
                return Err(err);
            }
        }
        let mut v = d.status();
        if let Value::Map(m) = &mut v {
            m.insert(0, ("entry".into(), format!("{}.{id}", if det.kind == LookupKind::Table { "table" } else { "function" }).into()));
        }
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_evidence(&mut self, entry: &str, kind: String, src: Option<String>, label: Option<String>, result: Option<String>, field: Option<String>, measured: bool) -> Response {
        use crate::toml::Value as T;
        let mut ev: Vec<(String, T)> = vec![("kind".into(), T::Str(kind.clone()))];
        let mut log = None;
        if measured {
            let (req, resp) = self.last_measure.clone().ok_or("no probe, sweep or axis has run since the load")?;
            let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("probe").to_string();
            let d = self.draft_ref()?;
            let (short, reference, member) = Self::draft_reference(d)?;
            // The run must be on the reference member: evidence is FACT for that image only.
            let img = self.img();
            let want_sha = member.iter().find(|(k, _)| k == "sha256").and_then(|(_, v)| v.as_str());
            let want_size = member.iter().find(|(k, _)| k == "size").and_then(|(_, v)| v.as_f64());
            let ok = match want_sha {
                Some(h) => crate::sha256::hex(&img.bytes) == h,
                None => want_size == Some(img.bytes.len() as f64),
            };
            check(ok, || format!("the loaded image ({}) is not the reference member {reference}: measured evidence runs on the reference member", img.name))?;
            let skip = ["load", "ledgers", "draft_open", "define", "define_lookup", "set_label", "attach_evidence", "drop_entry", "draft_discard"];
            let mut lines: Vec<String> = self.log.iter().filter(|c| !c.get("cmd").and_then(Value::as_str).is_some_and(|n| skip.contains(&n))).map(Value::json).collect();
            check(!self.log_truncated, || "the session's command log is truncated, so the run cannot be replayed".into())?;
            lines.push(req.json());
            let path = d.new_log_path(&short, entry);
            let summary = draft::measure_summary(&cmd, &resp);
            let text = format!("{}\n", lines.join("\n"));
            ev.push(("src".into(), T::Str(src.unwrap_or_else(|| format!("{cmd} on {reference} ({})", img.name)))));
            ev.push(("label".into(), T::Str(label.unwrap_or_else(|| "FACT".into()))));
            ev.push(("log".into(), T::Str(path.clone())));
            ev.push(("result".into(), T::Str(result.unwrap_or_else(|| summary.clone()))));
            ev.push(("expect".into(), T::Str(summary)));
            log = Some((path, text));
        } else {
            ev.push(("src".into(), T::Str(src.ok_or("evidence needs a src (or measured: the last probe, sweep or axis)")?)));
            if let Some(l) = label {
                ev.push(("label".into(), T::Str(l)));
            }
            if let Some(r) = result {
                ev.push(("result".into(), T::Str(r)));
            }
        }
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        d.attach(entry, ev, field.as_deref(), log)?;
        Ok(d.status())
    }

    /// Re-checks a ledger against what it claims (analysis-workbench §4.3): the reference
    /// member's size and hash; every function, scalar and flag `reference` against its bytes;
    /// every table inside the image; and, with `logs`, every evidence log replayed on the
    /// reference member in a fresh session (`replay` runs a log's request lines and gives the
    /// last response's command name and value, or the first error), its result compared with
    /// the evidence's `expect` where it has one. The ledger is the file at `path`, else the open
    /// draft (whose logs not yet written are replayed from it), else the loaded image's. `only`
    /// limits the checks to those entries (`kind.id`); empty checks all.
    pub fn reverify(&self, path: Option<&str>, logs: bool, only: &[String], replay: &(dyn Fn(&mut Session, &str, &Path) -> Result<(String, Value), String> + Sync)) -> Response {
        let owned: StrategyLedger;
        let l: &StrategyLedger = match (path, &self.draft) {
            (Some(p), _) => {
                let file = Path::new(p);
                let text = std::fs::read_to_string(file).map_err(|e| format!("reverify: cannot read {p}: {e}"))?;
                let sig = draft::signature_beside(&text, file);
                owned = StrategyLedger::parse(&text, p, &sig, false).map_err(|r| r.to_string())?;
                &owned
            }
            (None, Some(d)) => {
                owned = d.ledger().map_err(|r| format!("the draft does not load, so it cannot be re-checked: {r}"))?;
                &owned
            }
            (None, None) => self.image.as_ref().and_then(|i| i.ledger).ok_or("reverify: give a ledger path, open a draft, or load an image with a verified ledger")?,
        };
        let m = &l.members[l.reference];
        let rom_rel = format!("research/09-calibrations/roms/{}", m.image);
        let bytes = std::fs::read(draft::resolve(&rom_rel)).map_err(|e| format!("reverify: the reference member's image {rom_rel} cannot be read: {e}"))?;
        let fresh = || -> Result<Session, String> {
            let mut s = Session::with_registry(self.registry());
            s.execute(Command::Load { path: draft::resolve(&rom_rel).display().to_string(), image: bytes.clone() })?;
            Ok(s)
        };
        let base = fresh()?;
        let wanted = |e: &str| only.is_empty() || only.iter().any(|o| o == e);
        let mut checks = draft::image_checks(l, &bytes, &base.st().cpu.bus, base.img().first);
        checks.retain(|c| wanted(&c.entry) || (c.entry.starts_with("members.") && only.is_empty()));
        // Each log once (several entries can cite one), replayed in parallel in fresh sessions.
        let mut jobs: Vec<(String, String, std::path::PathBuf)> = Vec::new();
        let mut uses: Vec<(String, usize, Option<String>)> = Vec::new();
        for kind in draft::ENTRY_KINDS {
            let Some(crate::toml::Value::Table(sec)) = l.tree.get(kind) else { continue };
            for e in &sec.entries {
                let crate::toml::Value::Table(t) = &e.value else { continue };
                let Some(crate::toml::Value::Array(items)) = t.get("evidence") else { continue };
                for it in items {
                    let crate::toml::Value::Table(ev) = it else { continue };
                    let Some(log) = ev.get("log").and_then(|v| v.as_str()) else { continue };
                    let entry = format!("{kind}.{}", e.key);
                    if !wanted(&entry) {
                        continue;
                    }
                    let file = draft::resolve(log);
                    // A draft's logs not written yet are replayed from the draft.
                    let pending = self.draft.as_ref().filter(|_| path.is_none()).and_then(|d| d.logs.iter().find(|(p, _)| p == log)).map(|(_, t)| t.clone());
                    match pending.map_or_else(|| std::fs::read_to_string(&file), Ok) {
                        Err(_) => checks.push(draft::Check { entry, check: "log", ok: false, detail: format!("{log} cannot be read") }),
                        Ok(_) if !logs => checks.push(draft::Check { entry, check: "log", ok: true, detail: format!("{log} present (not replayed)") }),
                        Ok(text) => {
                            let j = jobs.iter().position(|(p, _, _)| p == log).unwrap_or_else(|| {
                                jobs.push((log.to_string(), text, file.parent().unwrap_or(Path::new(".")).to_path_buf()));
                                jobs.len() - 1
                            });
                            uses.push((entry, j, ev.get("expect").and_then(|v| v.as_str()).map(str::to_string)));
                        }
                    }
                }
            }
        }
        let logs_run = jobs.len();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: std::sync::Mutex<Vec<Option<Result<(String, Value), String>>>> = std::sync::Mutex::new(vec![None; jobs.len()]);
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len().max(1));
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((_, text, dir)) = jobs.get(i) else { break };
                    let r = fresh().and_then(|mut s| replay(&mut s, text, dir));
                    results.lock().expect("no worker panics holding it")[i] = Some(r);
                });
            }
        });
        let results = results.into_inner().expect("workers finished");
        for (entry, j, expect) in uses {
            let log = &jobs[j].0;
            let c = match (results[j].as_ref().expect("every job ran"), expect) {
                (Err(err), _) => draft::Check { entry, check: "log", ok: false, detail: format!("{log}: {err}") },
                (Ok(_), None) => draft::Check { entry, check: "log", ok: true, detail: format!("{log} replays") },
                (Ok((cmd, v)), Some(want)) => {
                    let got = draft::measure_summary(cmd, v);
                    let ok = got == want;
                    draft::Check { entry, check: "expect", ok, detail: if ok { format!("{log}: {got}") } else { format!("{log}: now {got}; the ledger expects {want}") } }
                }
            };
            checks.push(c);
        }
        let failed: Vec<&draft::Check> = checks.iter().filter(|c| !c.ok).collect();
        let check_value = |c: &draft::Check| map([("entry", c.entry.clone().into()), ("check", c.check.into()), ("ok", c.ok.into()), ("detail", c.detail.clone().into())]);
        Ok(map([
            ("ledger", l.source.clone().into()),
            ("member", m.id.clone().into()),
            ("checks", checks.len().into()),
            ("logs_replayed", logs_run.into()),
            ("passed", failed.is_empty().into()),
            ("failed", Value::List(failed.iter().map(|c| check_value(c)).collect())),
            ("all", Value::List(checks.iter().map(check_value).collect())),
        ]))
    }

    // -------------------------------------------------------------------------- census

    /// The inputs the verified ledger wires (`[signals]` by name; PIP pulses per revolution from
    /// the engine profile).
    // Gate: CONSUMERS[engine] "session census wiring" (PIP pulses per revolution; without an
    // engine profile the request's wiring or 4).
    fn ledger_wiring(&self) -> census::Wiring {
        let Some(l) = self.img().ledger else { return census::Wiring::default() };
        let pin = |names: &[&str], hsi: bool| {
            l.signals.iter().find(|s| names.iter().any(|n| s.name == *n || s.aliases.iter().any(|a| a == n))).and_then(|s| match s.pin {
                crate::ledger::Pin::Ad(c) if !hsi => Some(c),
                crate::ledger::Pin::Hsi(p) if hsi => Some(p),
                _ => None,
            })
        };
        census::Wiring {
            vpwr: pin(&["vpwr"], false),
            maf: pin(&["maf"], false),
            tp: pin(&["tp", "tps"], false),
            ect: pin(&["ect"], false),
            act: pin(&["act"], false),
            ego: pin(&["ego1", "ego", "hego1"], false),
            pips_per_rev: l.profile.engine.as_ref().map(|e| e.pips_per_rev),
            bp: pin(&["bp"], true),
            vss: pin(&["vss"], true),
        }
    }

    /// The lookups the cursor has recorded, with their counts and return addresses.
    fn seen(&self) -> Vec<census::Seen> {
        let c = &self.st().cursor;
        let mut v: Vec<census::Seen> = c
            .tables()
            .into_iter()
            .map(|(addr, h)| census::Seen { kind: LookupKind::Table, addr, cols: h.ncols, rows_seen: h.max_row as u16 + 1, word: false, x_signed: false, y_signed: None, count: h.count, returns: c.callers(addr) })
            .collect();
        v.extend(c.functions().into_iter().map(|(addr, h)| census::Seen {
            kind: LookupKind::Function,
            addr,
            cols: 0,
            rows_seen: 0,
            word: h.word,
            x_signed: h.x_signed,
            y_signed: h.y_signed,
            count: h.count,
            returns: c.callers(addr),
        }));
        v
    }

    fn census_step(&mut self, step: &census::Step) -> Result<(), String> {
        let cmd = match step.clone() {
            census::Step::Ad { channel, counts } => Command::SetAd { channel, counts },
            census::Step::Pip { rpm, pips_per_rev } => Command::SetPipRpm { rpm, pips_per_rev: Some(pips_per_rev) },
            census::Step::Wave { pin, hz } => Command::SetHsiWave { pin, hz },
            census::Step::Run { seconds } => Command::Run(RunLength::Seconds(seconds)),
            census::Step::Plant(p) => Command::Plant(p),
            census::Step::Engine(e) => Command::Engine(e),
            census::Step::Routine(name) => Command::Routine { source: RoutineSource::Builtin(name.into()), max_seconds: Some(1200.0) },
        };
        self.execute(cmd).map(|_| ())
    }

    /// The census response, and with `heat` the read heat summed over its conditions.
    fn census(&self, wiring: census::Wiring, names: &[String], plant: CensusPlant, heat: bool) -> Result<(Value, Option<Vec<u32>>), String> {
        check(self.st().cpu.kind() == CpuKind::I8061, || "the census needs an 8061 image".into())?;
        let mut conds = Vec::new();
        if plant != CensusPlant::Engine {
            let w = wiring.or(self.ledger_wiring());
            let missing = w.missing();
            check(missing.is_empty(), || format!("the census needs to know where these inputs are wired: {} (give them in wiring: A/D channels for vpwr, maf, tp, ect, act, ego; HSI pins for bp, vss)", missing.join(", ")))?;
            conds.extend(census::standard_conditions(&w));
        }
        if plant != CensusPlant::Bench {
            // Gate: CONSUMERS[engine] "session census engine conditions".
            self.need(Capability::Engine, "census on the engine", "; use plant bench")?;
            conds.extend(census::engine_conditions());
        }
        if !names.is_empty() {
            for n in names {
                check(conds.iter().any(|c| c.name == n), || format!("no condition '{n}' for this plant (one of: {})", conds.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")))?;
            }
            conds.retain(|c| names.iter().any(|n| n == c.name));
        }
        let (img, edits) = (self.img(), self.st().edits.clone());
        let mut per: Vec<(&'static str, Vec<census::Seen>)> = Vec::new();
        let mut summed: Vec<u32> = Vec::new();
        let mut facts: std::collections::BTreeMap<(u8, u16), census::CallFacts> = std::collections::BTreeMap::new();
        for c in &conds {
            let mut s = match self.registry {
                Some(r) => Session::with_registry(r),
                None => Session::new(),
            };
            s.execute(Command::Load { path: img.name.clone(), image: img.bytes.clone() })?;
            for e in &edits {
                s.execute(Command::PokeCal { addr: e.addr, bytes: e.new.clone() })?;
            }
            if heat {
                s.execute(Command::TrackReads { on: true })?;
            }
            for step in &c.setup {
                s.census_step(step)?;
            }
            let before: std::collections::BTreeMap<(u8, u16), u64> = s.seen().into_iter().map(|x| ((x.kind as u8, x.addr), x.count)).collect();
            for step in &c.counted {
                s.census_step(step)?;
            }
            let read: Vec<census::Seen> = s
                .seen()
                .into_iter()
                .filter_map(|x| {
                    let delta = x.count.saturating_sub(before.get(&(x.kind as u8, x.addr)).copied().unwrap_or(0));
                    (delta > 0).then_some(census::Seen { count: delta, ..x })
                })
                .collect();
            for x in &read {
                let key = (if x.kind == LookupKind::Table { 0 } else { 1 }, x.addr);
                if facts.contains_key(&key) {
                    continue;
                }
                if let Ok(d) = s.lookup_details(x.addr, Some(x.kind)) {
                    let mut f = census::CallFacts::default();
                    for call in &d.calls {
                        f.stubs.extend(call.target);
                        f.stores.extend(call.stores.iter().map(|st| st.addr));
                    }
                    for v in [&mut f.stubs, &mut f.stores] {
                        v.sort_unstable();
                        v.dedup();
                    }
                    facts.insert(key, f);
                }
            }
            per.push((c.name, read));
            if heat && !s.heat.is_empty() {
                if summed.is_empty() {
                    summed = vec![0; s.heat.len()];
                }
                for (a, b) in summed.iter_mut().zip(&s.heat) {
                    *a = a.saturating_add(*b);
                }
            }
        }
        let prog = self.program()?;
        let ledger = img.ledger;
        let entry = |k: LookupKind, a: u16| -> Option<String> {
            let l = ledger?;
            match k {
                LookupKind::Table => l.tables.iter().find(|t| t.def.addr == a).map(|t| format!("table.{}", t.id)),
                LookupKind::Function => l.functions.iter().find(|f| f.def.addr == a).map(|f| format!("function.{}", f.id)),
            }
        };
        let (rows, rules) = census::rows(prog, &self.st().cpu.bus, &per, &facts, entry);
        let hexl = |v: &[u16]| Value::List(v.iter().map(|&a| hex(a)).collect());
        let list: Vec<Value> = rows
            .iter()
            .map(|r| {
                map([
                    ("addr", r.addr.map(hex).into()),
                    ("kind", r.kind.name().into()),
                    ("dims", r.dims.clone().into()),
                    ("entry", r.entry.clone().into()),
                    ("read", r.read.into()),
                    ("conditions", Value::List(r.conditions.iter().map(|&c| c.into()).collect())),
                    ("returns", hexl(&r.returns)),
                    ("stubs", hexl(&r.stubs)),
                    ("region", r.region.clone().into()),
                    ("count", r.count.into()),
                    ("stores", hexl(&r.stores)),
                    ("call_sites", hexl(&r.call_sites)),
                    ("reason", r.reason.clone().into()),
                ])
            })
            .collect();
        let read_n = rows.iter().filter(|r| r.read).count();
        let gated_n = rows.iter().filter(|r| !r.read && r.addr.is_some()).count();
        let unknown_n = rows.iter().filter(|r| r.addr.is_none()).count();
        let heat_bytes = summed.iter().filter(|&&h| h > 0).count();
        let v = map([
            ("strategy", img.identity.key().to_string().into()),
            ("plant", plant.name().into()),
            ("heat_bytes", if heat { heat_bytes.into() } else { Value::Null }),
            ("conditions", Value::List(conds.iter().map(|c| c.name.into()).collect())),
            ("read", read_n.into()),
            ("gated", gated_n.into()),
            ("gated_unknown_address", unknown_n.into()),
            (
                "rules",
                Value::List(rules.iter().map(|r| map([("rule", r.rule.name().into()), ("stub", hex(r.stub)), ("matches", r.matches.into()), ("mismatches", r.mismatches.into()), ("used", r.verified().into())])).collect()),
            ),
            ("rows", Value::List(list)),
            ("tsv", census::tsv(&rows).into()),
        ]);
        Ok((v, heat.then_some(summed)))
    }

    /// The program database of the loaded image (built on first use, from the image as loaded:
    /// calibration edits do not change it).
    fn program(&self) -> Result<&Program, String> {
        let img = self.img();
        img.program
            .get_or_init(|| {
                if self.st().cpu.kind() != CpuKind::I8061 {
                    return Err("the program database covers 8061 images (8065: eec-v.md V3)".into());
                }
                let cpu = machine_with_rom(&img.bytes)?;
                Ok(Program::build(&cpu.bus, &img.code))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn disassemble(&self, addr: u16, count: u16) -> Response {
        check((1..=MAX_DISASSEMBLE).contains(&count), || format!("count must be 1-{MAX_DISASSEMBLE}"))?;
        let cpu = &self.st().cpu;
        let mut out = Vec::new();
        let mut a = addr as u32;
        for _ in 0..count {
            if a > 0xFFFF {
                break;
            }
            let ins = cpu.decode_at(a as u16);
            let len = (ins.len as u32).max(1);
            let bytes: Vec<String> = (0..len).filter(|i| a + i <= 0xFFFF).map(|i| format!("{:02x}", cpu.bus.peek8((a + i) as u16))).collect();
            out.push(map([("addr", hex(a as u16)), ("bytes", bytes.join(" ").into()), ("text", ins.to_string().into())]));
            a += len;
        }
        Ok(map([("instructions", Value::List(out))]))
    }

    // -------------------------------------------------------------------------- module readings and codes

    fn a9l_readings(&self) -> Response {
        // Gate: CONSUMERS[dashboard] "session a9l_readings".
        let p = self.need(Capability::Dashboard, "a9l_readings", "")?;
        let r = A9lReadings::read_with(p.dashboard.as_ref().expect("declared"), &self.st().cpu);
        Ok(map([
            ("rpm", r.rpm.into()),
            ("cranking", r.cranking.into()),
            ("underspeed", r.underspeed.into()),
            ("synced", r.synced.into()),
            ("fuel_in_sync", r.fuel_in_sync.into()),
            ("ect_f", r.ect_f.into()),
            ("act_f", r.act_f.into()),
            ("vbat", r.vbat.into()),
            ("bp_inhg", r.bp_inhg.into()),
            ("maf", r.maf.into()),
            ("spark_adv", r.spark_adv.into()),
            ("pw_ms", r.pw_ms.into()),
            ("lambse1", r.lambse1.into()),
            ("closed_loop", r.closed_loop.into()),
            ("load", r.load.into()),
            ("lugtmr", r.lugtmr.into()),
        ]))
    }

    /// Decoded STO blocks; none without a self-test profile.
    // Gate: CONSUMERS[self_test] "session sto_blocks".
    fn sto_blocks(&mut self) -> Vec<StoBlock> {
        let Some(bit) = self.sto_bit() else { return Vec::new() };
        let st = self.st_mut();
        harvest(st, Some(bit));
        let now = st.cpu.bus.periph.states;
        let mut blocks = sto::decode(&sto::pulses(&st.sto.edges, bit, 0, st.sto.gap.unwrap_or(now)));
        if st.sto.gap.is_some() {
            blocks.pop();
        }
        blocks
    }

    fn codes_cmd(&mut self) -> Response {
        // Gate: CONSUMERS[self_test] "session codes".
        self.need(Capability::SelfTest, "codes", "")?;
        let blocks: Vec<Value> = self
            .sto_blocks()
            .into_iter()
            .map(|b| {
                map([
                    ("class", format!("{:?}", b.class).to_lowercase().into()),
                    ("start_s", b.start.into()),
                    ("end_s", b.end.into()),
                    ("pulses", b.pulses.into()),
                    ("codes", b.codes.into()),
                ])
            })
            .collect();
        Ok(map([("blocks", Value::List(blocks))]))
    }

    // -------------------------------------------------------------------------- routines

    fn routine(&mut self, source: RoutineSource, max_seconds: Option<f64>) -> Response {
        let text = match source {
            RoutineSource::Text(t) => t,
            RoutineSource::Builtin(name) => {
                let file = if name.ends_with(".routine") { name.clone() } else { format!("{name}.routine") };
                let found = routine::BUILTIN.iter().find(|(f, _)| *f == file).map(|(_, t)| t.to_string());
                found.ok_or_else(|| {
                    let names: Vec<&str> = routine::BUILTIN.iter().map(|(f, _)| f.trim_end_matches(".routine")).collect();
                    format!("no built-in routine '{name}' (have: {})", names.join(", "))
                })?
            }
        };
        let r = routine::parse(&text).map_err(|e| format!("routine {e}"))?;
        let max_s = max_seconds.unwrap_or(DEFAULT_ROUTINE_SECONDS);
        check(max_s.is_finite() && max_s > 0.0 && max_s <= MAX_RUN_SECONDS, || format!("max_seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        let t0 = self.now_s();
        let end = t0 + max_s;
        let mut run = RoutineRun::new(r);
        // As BenchHost::run: poll, then run 20 ms at a time.
        run.poll(self);
        while run.is_running() && self.now_s() < end {
            self.advance_seconds(ROUTINE_POLL_S);
            run.poll(self);
        }
        if run.is_running() {
            run.end(self, RunStatus::Aborted(format!("did not finish within {max_s} s")));
        }
        let (status, reason) = match &run.status {
            RunStatus::Finished => ("finished", Value::Null),
            RunStatus::Aborted(why) => ("aborted", why.clone().into()),
            RunStatus::Running => ("running", Value::Null),
        };
        let log: Vec<Value> = run
            .log
            .iter()
            .map(|l| {
                let kind = match l.kind {
                    LogKind::Step => "step",
                    LogKind::Info => "info",
                    LogKind::Pass => "pass",
                    LogKind::Fail => "fail",
                };
                map([("t", l.t.into()), ("line", l.line.into()), ("kind", kind.into()), ("text", l.text.clone().into())])
            })
            .collect();
        Ok(map([
            ("name", run.routine.name.clone().into()),
            ("status", status.into()),
            ("reason", reason),
            ("passed", run.passed.into()),
            ("failed", run.failed.into()),
            ("seconds", (self.now_s() - t0).into()),
            ("log", Value::List(log)),
        ]))
    }
}

// ------------------------------------------------------------------------------ the DCL link

/// Longest raw UART message `dcl_send` sends, bytes.
pub const MAX_DCL_BYTES: usize = 64;
/// Longest `dcl_send` listening time, emulated seconds.
pub const MAX_DCL_LISTEN_S: f64 = 5.0;
/// Most blocks one `dcl_send` sends.
pub const MAX_DCL_BLOCKS: u8 = 8;
/// Most blocks `dcl_koeo` sends; its defaults for KOEO and for KOER. FACT (`resolved/koer.md`
/// §3): X1L's KOER list comes 88.6 s after entry, about 640 blocks at 19200 with nibble 4.
pub const MAX_DCL_KOEO_BLOCKS: usize = 2000;
pub const DEFAULT_DCL_KOEO_BLOCKS: usize = 60;
pub const DEFAULT_DCL_KOER_BLOCKS: usize = 1000;
/// Most blocks `dcl_frames` returns.
pub const MAX_DCL_FRAMES: usize = 16;
/// Data rows of a `dcl_send` block: IW2 to IWE.
pub const MAX_DCL_ROW: usize = 13;

/// What a DCL command reports when the protocol did not go as asked after the machine ran:
/// `(outcome, message)`. Never an error, so the command stays in the log and a replay matches.
fn dcl_outcome(e: &DclError) -> (&'static str, String) {
    let code = match e {
        DclError::Timeout(_) => "timeout",
        DclError::NoFrames => "no_frames",
        DclError::BaudNotChanged { .. } => "baud_not_changed",
        DclError::ModuleRestarted => "module_restarted",
        DclError::NotUartMode => "not_uart_mode",
        DclError::NoCart => "no_cart",
        DclError::RowTooWide { .. } => "row_too_wide",
        DclError::EmptyMap => "empty_map",
        DclError::Paused => "paused",
    };
    (code, e.to_string())
}

/// `outcome` and `message` fields: `"ok"` and null, or the outcome of `e` (for a paused link,
/// with the ways back the profile names and the module's state allows).
fn outcome_fields(e: Option<&DclError>, p: &DclProfile, cpu: &Cpu) -> [(&'static str, Value); 2] {
    match e {
        None => [("outcome", "ok".into()), ("message", Value::Null)],
        Some(DclError::Paused) => [("outcome", "paused".into()), ("message", pause_text(p, cpu).into())],
        Some(e) => {
            let (o, m) = dcl_outcome(e);
            [("outcome", o.into()), ("message", m.into())]
        }
    }
}

/// What a self-test request (command 25, or the self-test line) starts now, from the strategy's
/// flags (`test_flags`, `engine_flags`): `Ok(true)` KOER, `Ok(false)` KOEO, or `Err` with why it
/// starts nothing (`by` names the request) and whether that is a test blocked until a power-on. `None` without the flags in the profile. FACT (X1L
/// `2329-2368`, ZA0 `2bd3-2c28`; `resolved/koer.md` §2): engine-flags bit 7 (stopped) set runs
/// KOEO; bits 7 and 2 (below the KOER speed) clear runs KOER; bit 2 alone runs nothing;
/// test-flags bit 4 (KOEO) or 3 (KOER) set blocks that test until a power-on. The strategy sets
/// them when a self-test ends or is aborted (X1L `3918-3927`, ZA0 `50db-50e7`), and ZA0 sets bit
/// 3 also when a check before KOER starts fails (`2bf6-2c10` → `2c2f`: vehicle speed above its
/// limit, or Re7 bit 7). The command and the line share one request bit (X1L Re7 bit 1, ZA0 Ree
/// bit 7), so the same rule holds for both.
fn self_test_start(p: &DclProfile, cpu: &Cpu, by: &str) -> Option<Result<bool, (String, bool)>> {
    let (Some(tf), Some(ef)) = (p.test_flags, p.engine_flags) else { return None };
    let (t, e) = (cpu.bus.peek8(tf), cpu.bus.peek8(ef));
    let koer = if e & 0x80 != 0 {
        false
    } else if e & 0x04 != 0 {
        return Some(Err((format!("the engine is turning below the speed this strategy runs KOER at (engine flags 0x{ef:04X} = 0x{e:02X}: bit 7 clear, bit 2 set), so {by} starts no self-test"), false)));
    } else {
        true
    };
    let (bit, name) = if koer { (3, "KOER") } else { (4, "KOEO") };
    if t >> bit & 1 == 1 {
        let also = if koer { "; some strategies also set it when a check before KOER starts fails, ZA0 at 2c2f" } else { "" };
        let why = format!("{by} starts no self-test: test flags 0x{tf:04X} = 0x{t:02X}, bit {bit} set ({name} blocked until a power-on; the strategy sets it when a self-test ends or is aborted{also})");
        return Some(Err((why, true)));
    }
    Some(Ok(koer))
}

/// What a paused link needs (`pause` and `sti` of the profile; `resolved/commands.md` §5). The
/// self-test line brings the link back only through the self-test it starts: released while KOEO
/// or KOER runs, the strategy re-initialises (X1L `22e3-22f7`, `22fa-2300`, `390c`; ZA0
/// `2b87-2b9e`, `2ba1-2ba7`, `50ca`). So it is named only while a request would start one
/// ([`self_test_start`]); KOER starts only once its entry conditions hold (X1L `233d-2347`, ZA0
/// `2bde-2bf1`: R2a bit 2 and timers; in the model's runs, PIP at 1500 rpm from power-on, KOER
/// started 5.75-6 s after power-on),
/// so the line must be held until KOER runs. Otherwise, and after a KOEO or KOER has ended, only a
/// power-on.
fn pause_text(p: &DclProfile, cpu: &Cpu) -> String {
    let ccr = cpu.bus.cart().map_or(0, |c| c.ccr());
    let head = format!("the module paused its CART (CCR 0x{ccr:02X}, bit 6) and serves no link until it re-initialises");
    let mut ways = Vec::new();
    let mut not_sti = None;
    for w in &p.pause {
        match w.as_str() {
            "power-on" => ways.push("a power-on (reset, or dcl_detach and dcl_attach)".to_string()),
            "sti" => {
                let Some((s, _)) = p.sti else { continue };
                match self_test_start(p, cpu, "the self-test line") {
                    None | Some(Ok(false)) => ways.push(format!("the self-test line requested and released ({})", sti_cycle(s))),
                    Some(Ok(true)) => ways.push(format!("the self-test line requested until KOER runs (test flags bit 5) and then released ({})", sti_cycle(s))),
                    Some(Err((why, _))) => not_sti = Some(why),
                }
            }
            _ => {}
        }
    }
    let mut text = if ways.is_empty() { head } else { format!("{head}: {}", ways.join(", or ")) };
    if let Some(why) = not_sti {
        text.push_str(&format!(" ({why})"));
    }
    text
}

/// Whether the session's inputs set the self-test line to a request (`sti` of the profile).
fn sti_request(st: &State, p: &DclProfile) -> Option<bool> {
    let (s, _) = p.sti?;
    Some(match s {
        DclSti::Hsi { pin, active_low } => (st.inputs.hsi >> pin & 1 == 1) != active_low,
        DclSti::Ad { channel, request_below, .. } => st.inputs.ad[channel as usize] < request_below,
    })
}

/// How to request and release the self-test line with the session's inputs.
fn sti_cycle(s: DclSti) -> String {
    match s {
        DclSti::Hsi { pin, active_low } => {
            let (on, off) = if active_low { ("low", "high") } else { ("high", "low") };
            format!("HSI{pin} {on}, then {off}: set_hsi")
        }
        DclSti::Ad { channel, request_below, .. } => format!("A/D channel {channel} below {request_below} counts, then above: set_ad"),
    }
}

fn numberless_name(h: Numberless) -> &'static str {
    match h {
        Numberless::Hold => "hold",
        Numberless::Silent => "silent",
    }
}

/// The self-test line as the session's inputs set it: which input, its level, and whether the
/// strategy reads it as a request (`sti` of the profile).
fn sti_value(st: &State, p: &DclProfile) -> Value {
    let Some((s, label)) = p.sti else { return Value::Null };
    match s {
        DclSti::Hsi { pin, active_low } => {
            let high = st.inputs.hsi >> pin & 1 == 1;
            map([
                ("input", format!("HSI{pin}").into()),
                ("level", if high { "high" } else { "low" }.into()),
                ("request", (high != active_low).into()),
                ("label", label.as_str().into()),
            ])
        }
        DclSti::Ad { channel, request_below, .. } => {
            let counts = st.inputs.ad[channel as usize];
            map([
                ("input", format!("A/D {channel}").into()),
                ("level", counts.into()),
                ("request", (counts < request_below).into()),
                ("label", label.as_str().into()),
            ])
        }
    }
}

/// The self-test flags (`test_flags`, `test_index` of the profile) as the module has them now.
fn test_value(cpu: &Cpu, p: &DclProfile) -> Value {
    let Some(tf) = p.test_flags else { return Value::Null };
    let f = cpu.bus.peek8(tf);
    map([
        ("test_flags", f.into()),
        ("koeo_running", (f & 0x40 != 0).into()),
        ("koer_running", (f & 0x20 != 0).into()),
        ("koeo_blocked", (f & 0x10 != 0).into()),
        ("koer_blocked", (f & 0x08 != 0).into()),
        ("test_index", p.steps.map(|s| cpu.bus.peek8(s.index)).into()),
    ])
}

fn map_vec(pairs: Vec<(&str, Value)>) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// A least-squares line through the points: slope, intercept, and the largest distance of a
/// point from it.
fn linear_fit(xs: &[f64], ys: &[f64]) -> (f64, f64, f64) {
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let slope = if sxx == 0.0 { 0.0 } else { sxy / sxx };
    let intercept = my - slope * mx;
    let worst = xs.iter().zip(ys).map(|(x, y)| (y - (slope * x + intercept)).abs()).fold(0.0, f64::max);
    (slope, intercept, worst)
}

/// A curve's Y at `x` (points X ascending), held at the ends.
fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    match pts.iter().position(|p| p.0 >= x) {
        Some(0) => pts[0].1,
        Some(i) => {
            let (a, b) = (pts[i - 1], pts[i]);
            if b.0 == a.0 { b.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) }
        }
        None => pts.last().map_or(0.0, |p| p.1),
    }
}

/// The X where a curve (points X ascending) passes through `y` on a sloping segment: where it
/// leaves a flat run at `y`, not where the run starts (a normaliser held at 0 up to 500 RPM
/// gives 500 for row 0).
fn invert(pts: &[(f64, f64)], y: f64) -> Option<f64> {
    pts.windows(2).find_map(|w| {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let between = (y0 <= y && y <= y1) || (y1 <= y && y <= y0);
        (between && y1 != y0).then(|| x0 + (x1 - x0) * (y - y0) / (y1 - y0))
    })
}

/// What a compare leaves out (see [`Command::CompareBytes`]).
struct Masks {
    header: bool,
    fill: bool,
    ranges: Vec<(u16, u16)>,
}

fn mask_list(masks: &[(u16, u16)]) -> Value {
    Value::List(masks.iter().map(|&(lo, hi)| Value::List(vec![hex(lo), hex(hi)])).collect())
}

/// A region as the protocol gives it.
/// One row of `compare_cal`.
fn entry_row(e: &EntryDiff) -> Value {
    let side = |r: &Option<Region>| r.as_ref().map_or(Value::Null, |r| map([("lo", hex(r.lo)), ("hi", hex(r.hi))]));
    map([
        ("entry", e.entry.clone().into()),
        ("name", e.name.clone().into()),
        ("kind", e.kind.name().into()),
        ("a", side(&e.a)),
        ("b", side(&e.b)),
        ("how", e.how.map(|h| h.name()).into()),
        ("changed", e.changed.into()),
        ("elements", e.elements.into()),
        ("max_delta", e.max_delta.into()),
        ("differs", e.differs().into()),
    ])
}

fn region_value(r: &Region) -> Value {
    let layout = match r.layout {
        crate::regions::Layout::Plain => Value::Null,
        crate::regions::Layout::Grid { cols } => map([("cols", cols.into())]),
        crate::regions::Layout::Pairs { width } => map([("pair_bytes", (if width == Width::Word { 4u8 } else { 2 }).into())]),
        crate::regions::Layout::Array { size } => map([("element_bytes", size.into())]),
    };
    map([
        ("lo", hex(r.lo)),
        ("hi", hex(r.hi)),
        ("kind", r.kind.name().into()),
        ("entry", r.entry.clone().into()),
        ("name", r.name.clone().into()),
        ("ledger", r.from_ledger.into()),
        ("layout", layout),
    ])
}

fn bookmark_value(b: &notes::Bookmark) -> Value {
    map([
        ("id", b.id.clone().into()),
        ("name", b.name.clone().into()),
        ("addr", hex(b.lo)),
        ("len", (b.hi as u32 - b.lo as u32 + 1).into()),
        ("comment", b.comment.clone().into()),
        ("color", b.color.clone().into()),
        ("calibration", b.calibration.clone().into()),
    ])
}

/// How long `step_over`, `step_out` and `run_to` run at most when not told (emulated seconds).
const DEBUG_SECONDS: f64 = 10.0;
/// Most instructions one `step` runs.
const MAX_STEP: u32 = 100_000;
/// Stack words `stack` reads.
const STACK_WORDS: usize = 64;

/// A stop as the protocol gives it.
fn stop_value(s: &Stop) -> Value {
    let mut v = vec![("kind", s.kind().into()), ("text", s.to_string().into())];
    match s {
        Stop::Breakpoint { addr } | Stop::Reached { addr } => v.push(("addr", hex(*addr))),
        Stop::Watch { access } => {
            v.push(("addr", hex(access.addr)));
            v.push(("write", access.write.into()));
            v.push(("old", access.old.into()));
            v.push(("new", access.new.into()));
            v.push(("by", hex(access.pc)));
        }
        Stop::Illegal { addr, op } => {
            v.push(("addr", hex(*addr)));
            v.push(("opcode", (*op).into()));
        }
        Stop::WatchdogReset { at } => v.push(("addr", hex(*at))),
        Stop::Interrupt { vector, from } => {
            v.push(("vector", hex(0x2010 + 2 * *vector as u16)));
            v.push(("from", hex(*from)));
        }
        Stop::Returned | Stop::Unpowered => {}
        Stop::ConditionError { addr } => v.push(("addr", hex(*addr))),
    }
    map_vec(v)
}

fn breakpoint_value(b: &Breakpoint) -> Value {
    map([
        ("addr", hex(b.addr)),
        ("condition", b.condition.as_ref().map(|c| c.text.clone()).into()),
        ("log", b.log.as_ref().map(|l| l.text.clone()).into()),
        ("temporary", b.temporary.into()),
        ("ignore", b.ignore.into()),
        ("hits", b.hits.into()),
    ])
}

fn watchpoint_value(w: &Watchpoint) -> Value {
    map([
        ("addr", hex(w.lo)),
        ("len", (w.hi as u32 - w.lo as u32 + 1).into()),
        ("on", w.on.name().into()),
        ("condition", w.condition.as_ref().map(|c| c.text.clone()).into()),
        ("hits", w.hits.into()),
    ])
}

/// `info.dcl`: the link as the model has it, or null when detached.
fn link_value(st: &State) -> Value {
    let Some(l) = &st.link else { return Value::Null };
    let Some(c) = st.cpu.bus.cart() else { return Value::Null };
    let h = &l.client.host;
    map([
        ("page", hex(l.page)),
        ("mode", if c.uart_mode() { "uart" } else { "cart" }.into()),
        ("ccr", c.ccr().into()),
        ("baud", c.baud().into()),
        ("host_baud", c.host.baud.into()),
        ("blocks", h.blocks.back().map_or(0, |b| b.index + 1).into()),
        ("frames", h.frames_closed.into()),
        ("uart_bytes", h.uart_rx.len().into()),
    ])
}

fn slot_value(s: &Slot) -> Value {
    let (from, w) = match *s {
        Slot::None => ("none", None),
        Slot::Ecu(w) => ("ecu", Some(w)),
        Slot::Host(w) => ("host", Some(w)),
        Slot::Silent => ("silent", None),
        Slot::Collided(w) => ("both", Some(w)),
    };
    map([("from", from.into()), ("word", w.into()), ("wire", w.map(dcl::wire_text).into()), ("parity", w.map(dcl::parity_ok).into())])
}

/// One block as JSON (`docs/plans/dcl.md` §5): its frames, slot by slot, and the status bytes of
/// frames 4-B with the RAM address each comes from (the profile's status table).
fn block_value(b: &BlockRec, p: &DclProfile, cpu: &Cpu) -> Value {
    let frames = b
        .frames
        .iter()
        .map(|f| {
            map([
                ("frame", f.id.into()),
                ("baud", f.baud.into()),
                ("flr", f.flr.into()),
                ("tcr", f.tcr.into()),
                ("slots", Value::List(f.slots.iter().map(slot_value).collect())),
            ])
        })
        .collect();
    let st = b.status();
    let sources = (4..=0xBu8).map(|f| map([("frame", f.into()), ("addr", p.status_source(&cpu.bus, f).map_or(Value::Null, hex))])).collect();
    // The error word bit by bit, named by the profile (`[dcl.error_bits]`).
    let bits = st.error_word.map(|w| {
        Value::List(
            (0..16u8)
                .filter(|b| w >> b & 1 == 1)
                .map(|b| {
                    let e = p.error_bits.iter().find(|e| e.bit == b);
                    map([("bit", b.into()), ("name", e.map(|e| e.name.clone()).into()), ("label", e.map(|e| e.label.as_str()).into())])
                })
                .collect(),
        )
    });
    let locked = st.error_word.and_then(|w| p.exec_locked(w));
    let gated = st.error_word.and_then(|w| p.overrides_gated(w));
    map([
        ("index", b.index.into()),
        ("frames", Value::List(frames)),
        (
            "status",
            map([
                ("executing", st.executing.into()),
                ("received", st.received.into()),
                ("error_word", st.error_word.into()),
                ("error_bits", bits.into()),
                ("exec_locked", locked.into()),
                ("overrides_gated", gated.into()),
                ("dmr_base", st.dmr_base.into()),
                ("rom_200a", st.rom_200a.map_or(Value::Null, |r| Value::List(vec![r[0].into(), r[1].into()]))),
                ("sources", Value::List(sources)),
            ]),
        ),
    ])
}

fn dtc_value(d: &dcl::Dtc) -> Value {
    map([("hex", d.to_string().into()), ("number", d.number().into())])
}

/// The self-test list in RAM, read through the profile: from `koeo_list` up to `koeo_end` (the
/// bound of the strategy's sending loop) or the first zero.
fn ram_codes(cpu: &Cpu, l: crate::ledger::DclList) -> Vec<dcl::Dtc> {
    let step = if l.width == Width::Word { 2 } else { 1 };
    (l.at..l.end)
        .step_by(step)
        .map(|at| if l.width == Width::Word { cpu.bus.peek16(at) } else { cpu.bus.peek8(at) as u16 })
        .take_while(|&c| c != 0)
        .map(dcl::Dtc)
        .collect()
}

/// The data slots of the block that ran a command, decoded by what the profile says its reply
/// carries (`[dcl.commands]` `reply`): the code list, the map entries, or the data words.
fn reply_value(b: &BlockRec, kind: Option<DclReply>) -> Value {
    let Some(kind) = kind else { return Value::Null };
    let words = || {
        b.data_words()
            .into_iter()
            .filter(|&(_, _, w)| dcl::parity_ok(w))
            .map(|(f, s, w)| map([("frame", f.into()), ("slot", s.into()), ("value", dcl::value12(w).into())]))
            .collect::<Vec<Value>>()
    };
    let body = match kind {
        DclReply::Codes => ("codes", Value::List(dcl::codes_in_list_order(b).iter().map(dtc_value).collect())),
        DclReply::Map => (
            "entries",
            Value::List(
                b.data_words()
                    .into_iter()
                    .filter(|&(_, _, w)| dcl::parity_ok(w))
                    .map(|(f, s, w)| map([("frame", f.into()), ("slot", s.into()), ("entry", (w as u8).into()), ("marker", ((dcl::value12(w) >> 8) as u8).into())]))
                    .collect(),
            ),
        ),
        DclReply::PidValues | DclReply::DmrBytes | DclReply::Mixed => ("values", Value::List(words())),
        DclReply::Status | DclReply::None => ("values", Value::List(Vec::new())),
    };
    map([("kind", kind.name().into()), body])
}

impl Session {
    /// The DCL profile for its callers, the `dcl_*` commands (each names its gate site), or the
    /// §6.4 refusal for `what`.
    fn dcl_profile(&self, what: &str) -> Result<&'static DclProfile, String> {
        let p = self.need(Capability::Dcl, what, "")?;
        Ok(p.dcl.as_ref().expect("declared with the capability"))
    }

    /// The attached link's CART, or the refusal for `what`.
    fn dcl_cart(&self, what: &str) -> Result<&crate::cart::Cart, String> {
        let st = self.st();
        match (&st.link, st.cpu.bus.cart()) {
            (Some(_), Some(c)) => Ok(c),
            _ => Err(format!("{what}: the DCL link is not attached (send dcl_attach first)")),
        }
    }

    /// The link must be in CART mode (after the handshake), and not paused.
    fn dcl_cart_mode(&self, what: &str) -> Result<u32, String> {
        let p = self.dcl_profile(what)?;
        let c = self.dcl_cart(what)?;
        check(!c.uart_mode(), || format!("{what}: the link is in UART mode (send dcl_handshake first)"))?;
        check(!dcl::is_paused(c), || format!("{what}: {}", pause_text(p, &self.st().cpu)))?;
        Ok(c.baud())
    }

    /// Runs `f` with the link's client over the session's machine ([`Stepper`]), then harvests
    /// the outputs. The caller has checked that the link is attached.
    fn with_dcl<T>(&mut self, f: impl FnOnce(&mut Dcl, &mut Stepper) -> T) -> T {
        let sto_bit = self.sto_bit();
        let profile = self.image.as_ref().and_then(|i| i.phase_profile.as_ref().ok());
        let st = self.state.as_mut().expect("checked by execute");
        let executed = &mut self.executed;
        let mut link = st.link.take().expect("checked by the caller");
        let r = {
            let mut m = Stepper { st: &mut *st, executed, profile, sto_bit, since_harvest: 0 };
            f(&mut link.client, &mut m)
        };
        harvest(st, sto_bit);
        st.link = Some(link);
        r
    }

    /// DCL commands run the machine (or power it on again), so they are refused while the module
    /// is unpowered (build plan D10). `dcl_detach` and `dcl_frames` run nothing.
    fn dcl_powered(&self, what: &str) -> Result<(), String> {
        check(self.st().power.module_on(), || format!("{what}: the ECU is unpowered"))
    }

    /// The machine's state count, to tell whether a failed DCL step ran it.
    fn states_now(&self) -> u64 {
        self.st().cpu.states
    }

    // Gate: CONSUMERS[dcl] "session dcl_attach".
    fn dcl_attach(&mut self) -> Response {
        let p = self.dcl_profile("dcl_attach")?;
        self.dcl_powered("dcl_attach")?;
        check(self.st().link.is_none(), || "dcl_attach: the DCL link is already attached".into())?;
        self.st_mut().link = Some(DclLink { page: p.page, row_limit: p.row_limit, client: Dcl::new() });
        // The self-test line open from power-on (the profile's `sti`), unless the user set that
        // input: command 25 stands in for the line, and a line the strategy reads as a request
        // starts the self-test by itself. FACT (`resolved/verify.md` §1.1, §2): CBAZA reads A/D
        // channel 11 below 559 counts as a request, and the model's power-on value is 512.
        let st = self.st_mut();
        let opened = match p.sti {
            Some((DclSti::Ad { channel, open, .. }, _)) if st.inputs.ad_set >> channel & 1 == 0 => {
                st.inputs.ad[channel as usize] = open;
                true
            }
            Some((DclSti::Hsi { pin, active_low }, _)) if !st.inputs.hsi_set => {
                st.inputs.hsi = if active_low { st.inputs.hsi | 1 << pin } else { st.inputs.hsi & !(1 << pin) };
                true
            }
            _ => false,
        };
        // The strategy sets the CART up only at start-up (X1L 2152, ZA0 216a: CCR 0x98), so the
        // module is powered on again with the CART fitted.
        self.reset()?;
        let sti = match sti_value(self.st(), p) {
            Value::Map(mut m) => {
                m.push(("opened".into(), opened.into()));
                Value::Map(m)
            }
            v => v,
        };
        Ok(map([("link", link_value(self.st())), ("sti", sti), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_detach".
    fn dcl_detach(&mut self) -> Response {
        self.dcl_profile("dcl_detach")?;
        self.dcl_cart("dcl_detach")?;
        let st = self.st_mut();
        st.link = None;
        st.cpu.bus.detach_cart();
        Ok(map([("link", Value::Null), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_handshake".
    fn dcl_handshake(&mut self) -> Response {
        let p = self.dcl_profile("dcl_handshake")?;
        self.dcl_powered("dcl_handshake")?;
        let c = self.dcl_cart("dcl_handshake")?;
        // CART mode with a CCR the strategy wrote (not the hardware-reset 0x00, which start-up
        // replaces with UART mode within milliseconds): the module takes no UART message now
        // (the model drops UART characters in CART mode; Go CART is a UART-phase message).
        check(!dcl::is_paused(c), || format!("dcl_handshake: {}", pause_text(p, &self.st().cpu)))?;
        check(c.uart_mode() || c.ccr() == 0, || format!("dcl_handshake: the link is in CART mode at {} baud; the handshake is a UART-phase exchange", c.baud()))?;
        let (echo, baud, err) = self.with_dcl(|d, m| {
            let echo = match d.echo_module_id(m) {
                Ok(b) => b,
                Err(e) => return (None, None, Some(e)),
            };
            match d.go_cart(m) {
                Ok(b) => {
                    // The design's row size, from the profile (go_cart guesses it from the rate).
                    d.row_limit = p.row_limit;
                    (Some(echo), Some(b), None)
                }
                Err(e) => (Some(echo), None, Some(e)),
            }
        });
        let [o, msg] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        let (o, msg) = match (baud, err.as_ref()) {
            (Some(b), None) if b != p.cart_baud => (("outcome", "unexpected_rate".into()), ("message", format!("the frames came at {b} baud, not the profile's {}", p.cart_baud).into())),
            _ => (o, msg),
        };
        Ok(map_vec(vec![
            o,
            msg,
            ("echo", echo.into()),
            ("baud", baud.into()),
            ("design_baud", p.cart_baud.into()),
            ("link", link_value(self.st())),
            ("time_s", self.now_s().into()),
        ]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_send".
    fn dcl_send(&mut self, msg: DclMessage) -> Response {
        let p = self.dcl_profile("dcl_send")?;
        self.dcl_powered("dcl_send")?;
        let c = self.dcl_cart("dcl_send")?;
        match msg {
            DclMessage::Uart { bytes, listen_s } => {
                check(!dcl::is_paused(c), || format!("dcl_send: {}", pause_text(p, &self.st().cpu)))?;
                check(c.uart_mode(), || "dcl_send: bytes go out in UART mode, and the link is in CART mode (send words)".into())?;
                check(!bytes.is_empty() && bytes.len() <= MAX_DCL_BYTES, || format!("dcl_send: 1 to {MAX_DCL_BYTES} bytes"))?;
                check(listen_s.is_finite() && (0.0..=MAX_DCL_LISTEN_S).contains(&listen_s), || format!("dcl_send: listen_s must be 0 to {MAX_DCL_LISTEN_S}"))?;
                let (reply, err) = self.with_dcl(|d, m| {
                    let seen = d.host.uart_rx.len();
                    if let Err(e) = d.send_uart(m, &bytes) {
                        return (Vec::new(), Some(e));
                    }
                    d.run_for(m, (listen_s * STATES_PER_SECOND as f64) as u64);
                    (d.host.uart_rx[seen..].to_vec(), None)
                });
                let reply = reply.iter().map(|&(at, b)| map([("time_s", (at as f64 / STATES_PER_SECOND as f64).into()), ("byte", b.into())])).collect();
                let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
                Ok(map_vec(vec![o, m, ("mode", "uart".into()), ("sent", bytes.len().into()), ("reply", Value::List(reply)), ("time_s", self.now_s().into())]))
            }
            DclMessage::Block { words, rows, blocks } => {
                check(!c.uart_mode(), || "dcl_send: words go out in CART mode, and the link is in UART mode (send bytes, or dcl_handshake first)".into())?;
                check(!dcl::is_paused(c), || format!("dcl_send: {}", pause_text(p, &self.st().cpu)))?;
                check((1..=MAX_DCL_BLOCKS).contains(&blocks), || format!("dcl_send: blocks must be 1 to {MAX_DCL_BLOCKS}"))?;
                check(rows.iter().all(|r| r.len() <= MAX_DCL_ROW), || format!("dcl_send: a row holds at most {MAX_DCL_ROW} words (IW2 to IWE)"))?;
                let all = words.iter().flatten().chain(rows.iter().flatten().flatten());
                check(all.clone().all(|&w| w <= 0x0FFF), || "dcl_send: words are 12-bit values, 0 to 4095 (the host adds the parity nibble)".into())?;
                let plan = Plan { iw1: words.map(|w| w.map(dcl::with_parity)), rows: rows.iter().map(|r| r.iter().map(|w| w.map(dcl::with_parity)).collect()).collect() };
                let before = self.states_now();
                let r = self.with_dcl(|d, m| d.run_blocks(m, vec![plan; blocks as usize]));
                let (list, err) = match r {
                    Ok(b) => (b, None),
                    Err(e) if self.states_now() == before => return Err(format!("dcl_send: {e}")),
                    Err(e) => (Vec::new(), Some(e)),
                };
                let cpu = &self.st().cpu;
                let [o, m] = outcome_fields(err.as_ref(), p, cpu);
                Ok(map_vec(vec![o, m, ("mode", "cart".into()), ("blocks", Value::List(list.iter().map(|b| block_value(b, p, cpu)).collect())), ("time_s", self.now_s().into())]))
            }
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_command".
    fn dcl_command(&mut self, code: u8, nibble: u8, param: u16) -> Response {
        let p = self.dcl_profile("dcl_command")?;
        self.dcl_powered("dcl_command")?;
        self.dcl_cart_mode("dcl_command")?;
        check(nibble <= 0xF && param <= 0x0FFF, || "dcl_command: nibble is 0-15 and param 0-4095".into())?;
        check(code != dcl::cmd::SET_BAUD.code, || "dcl_command: command 0x81 changes the rate; use dcl_baud".into())?;
        let handler = p
            .command_handler(&self.st().cpu.bus, code)
            .ok_or_else(|| format!("dcl_command: command 0x{code:02X} is not in this strategy's command table (0x{:04X})", p.command_table))?;
        let info = p.command(code).map_or(Value::Null, |c| {
            map([("meaning", c.meaning.clone().into()), ("args", c.args.clone().into()), ("reply", c.reply.name().into()), ("label", c.label.as_str().into())])
        });
        let before = self.states_now();
        let r = self.with_dcl(|d, m| d.command(m, Token::new(code, nibble), param));
        let st = self.st();
        let cpu = &st.cpu;
        // Command 25: the self-test flags after it, and what the module does once 25 stops.
        let self_test = if code == dcl::cmd::SELF_TEST.code {
            let running = p.test_flags.map(|tf| cpu.bus.peek8(tf) & 0x60 != 0);
            let release = match (running, sti_request(st, p), p.koeo_release) {
                (Some(false), _, _) => "not_started",
                (Some(true), Some(true), Some(_)) => "held",
                (Some(true), _, Some(DclRelease::Restart)) => "restart",
                (Some(true), _, Some(DclRelease::None)) => "none",
                _ => "unknown",
            };
            match test_value(cpu, p) {
                Value::Map(mut m) => {
                    m.push(("release".into(), release.into()));
                    Value::Map(m)
                }
                v => v,
            }
        } else {
            Value::Null
        };
        match r {
            Ok(reply) => Ok(map_vec(vec![
                ("outcome", "ok".into()),
                ("message", Value::Null),
                ("handler", hex(handler)),
                ("command", info),
                ("received_echo", reply.received_echo().into()),
                ("executing_echo", reply.executing_echo().into()),
                ("reply", reply_value(&reply.run, p.command(code).map(|c| c.reply))),
                ("self_test", self_test),
                ("blocks", Value::List(vec![block_value(&reply.sent, p, cpu), block_value(&reply.run, p, cpu)])),
                ("time_s", self.now_s().into()),
            ])),
            Err(e) if self.states_now() == before => Err(format!("dcl_command: {e}")),
            Err(e) => {
                let [o, m] = outcome_fields(Some(&e), p, &self.st().cpu);
                Ok(map_vec(vec![
                    o,
                    m,
                    ("handler", hex(handler)),
                    ("command", info),
                    ("received_echo", Value::Null),
                    ("executing_echo", Value::Null),
                    ("reply", Value::Null),
                    ("self_test", self_test),
                    ("blocks", Value::List(Vec::new())),
                    ("time_s", self.now_s().into()),
                ]))
            }
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_baud".
    fn dcl_baud(&mut self, baud: u32) -> Response {
        let p = self.dcl_profile("dcl_baud")?;
        self.dcl_powered("dcl_baud")?;
        self.dcl_cart_mode("dcl_baud")?;
        let bits = crate::ledger::DCL_RATES.iter().position(|&b| b == baud).ok_or_else(|| format!("dcl_baud: baud is 2400, 4800, 9600 or 19200, not {baud}"))? as u8;
        let r = self.with_dcl(|d, m| d.set_baud(m, bits));
        let (echo, err) = match &r {
            Ok(c) => ((c.confirm.received_echo(), c.confirm.executing_echo()), None),
            Err(e) => ((None, None), Some(e)),
        };
        let [o, m] = outcome_fields(err, p, &self.st().cpu);
        let c = self.st().cpu.bus.cart().expect("attached");
        Ok(map_vec(vec![o, m, ("baud", c.baud().into()), ("requested", baud.into()), ("received_echo", echo.0.into()), ("executing_echo", echo.1.into()), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_pids".
    fn dcl_pids(&mut self, rows: Vec<Vec<u8>>) -> Response {
        let p = self.dcl_profile("dcl_pids")?;
        self.dcl_powered("dcl_pids")?;
        self.dcl_cart_mode("dcl_pids")?;
        check(rows.iter().any(|r| !r.is_empty()), || "dcl_pids: no PID in the map".into())?;
        check(rows.len() <= 16 && rows.iter().flatten().all(|&p| p != 0), || "dcl_pids: up to 16 rows of PIDs 1-255".into())?;
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        check(width <= p.row_limit, || format!("dcl_pids: a row of {width} PIDs; this strategy stores {} per frame", p.row_limit))?;
        // Past the table the strategy reads bytes that are not PID entries (FACT: no bound on the
        // PID number, X1L 4241-4282, ZA0 5a1b-5a5f); what those addresses hold on a module
        // depends on the memory fitted (X1L PID 0x25 reads 0x1900), which is hardware.
        if let Some(n) = p.pid_count {
            if let Some(&x) = rows.iter().flatten().find(|&&x| x as u16 > n) {
                return Err(format!("dcl_pids: PID 0x{x:02X} is past this strategy's PID table ({n} entries); the strategy reads bytes there that are not a PID entry"));
            }
        }
        let before = self.states_now();
        let r = self.with_dcl(|d, m| d.read_pid_values(m, &rows));
        let (values, err) = match r {
            Ok(v) => (v, None),
            Err(e) if self.states_now() == before => return Err(format!("dcl_pids: {e}")),
            Err(e) => (Vec::new(), Some(e)),
        };
        let bus = &self.st().cpu.bus;
        let values = values
            .iter()
            .map(|v| {
                let name = p.pid(v.pid);
                let entry = p.pid_entry(bus, v.pid).map_or(Value::Null, |e| {
                    map([("at", hex(e.at)), ("addr", if e.addr == 0 { Value::Null } else { hex(e.addr) }), ("width", if e.word { "word" } else { "byte" }.into()), ("shift", e.shift.into())])
                });
                let bits = name.filter(|n| !n.bits.is_empty()).map(|n| {
                    Value::List(n.bits.iter().filter(|(b, _)| v.value >> b & 1 == 1).map(|(b, x)| map([("bit", (*b).into()), ("name", x.clone().into())])).collect())
                });
                map([
                    ("frame", v.frame.into()),
                    ("slot", v.slot.into()),
                    ("pid", v.pid.into()),
                    ("name", name.map(|n| n.name.clone()).into()),
                    ("name_label", name.map(|n| n.label.as_str()).into()),
                    ("raw", v.value.into()),
                    ("value", name.and_then(|n| n.value(v.value)).into()),
                    ("unit", name.and_then(|n| n.unit.clone()).into()),
                    ("scale_label", name.and_then(|n| n.scale_label).map(|l| l.as_str()).into()),
                    ("bits", bits.into()),
                    ("entry", entry),
                ])
            })
            .collect();
        let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        Ok(map_vec(vec![o, m, ("values", Value::List(values)), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_faults".
    fn dcl_faults(&mut self) -> Response {
        let p = self.dcl_profile("dcl_faults")?;
        self.dcl_powered("dcl_faults")?;
        let baud = self.dcl_cart_mode("dcl_faults")?;
        let r = self.with_dcl(|d, m| d.read_faults(m));
        let (codes, err) = match r {
            Ok(c) => (c, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        Ok(map_vec(vec![o, m, ("baud", baud.into()), ("codes", Value::List(codes.iter().map(dtc_value).collect())), ("time_s", self.now_s().into())]))
    }

    /// The self-test command 25 starts, from the strategy's flags before anything is sent
    /// ([`self_test_start`]); refused when it starts none. `None` without the flags in the
    /// profile.
    fn dcl_predict(&self, p: &DclProfile, what: &str) -> Result<Option<bool>, String> {
        match self_test_start(p, &self.st().cpu, "command 25") {
            None => Ok(None),
            Some(Ok(koer)) => Ok(Some(koer)),
            Some(Err((why, true))) => Err(format!("{what}: {why}; send reset")),
            Some(Err((why, false))) => Err(format!("{what}: {why}")),
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_koeo".
    fn dcl_koeo(&mut self, max_blocks: Option<usize>, numberless: Option<Numberless>) -> Response {
        let p = self.dcl_profile("dcl_koeo")?;
        self.dcl_powered("dcl_koeo")?;
        let baud = self.dcl_cart_mode("dcl_koeo")?;
        let koer = self.dcl_predict(p, "dcl_koeo")?;
        let n = max_blocks.unwrap_or(if koer == Some(true) { DEFAULT_DCL_KOER_BLOCKS } else { DEFAULT_DCL_KOEO_BLOCKS });
        check((1..=MAX_DCL_KOEO_BLOCKS).contains(&n), || format!("dcl_koeo: max_blocks must be 1 to {MAX_DCL_KOEO_BLOCKS}"))?;
        let host = numberless.unwrap_or_default();
        // KOER: the list is whole only once the self-test is at its code-output step; a list left
        // in RAM by an earlier code read goes out while the KOER list fills (`resolved/koer.md`
        // §5.3, `resolved/verify.md` §3.2).
        let ready_at = match (koer, p.steps) {
            (Some(true), Some(s)) => Some((s.index, s.koer, s.code_output)),
            _ => None,
        };
        let list = p.koeo_list;
        let (r, lost) = self.with_dcl(|d, m| {
            d.host.numberless = host;
            let before = d.host.numberless_frames;
            let t = Token::new(dcl::cmd::SELF_TEST.code, 4);
            let r = match ready_at {
                Some((index, table, output)) => d.trigger_self_test_until(m, t, n, |cpu, codes| {
                    let at_output = cpu.bus.peek16(table.wrapping_add(2 * cpu.bus.peek8(index) as u16)) == output;
                    at_output && list.is_none_or(|l| ram_codes(cpu, l) == codes)
                }),
                None => d.trigger_self_test_with(m, t, n),
            };
            d.host.numberless = Numberless::Hold;
            (r, d.host.numberless_frames - before)
        });
        let (codes, blocks, accepted, finished, err) = match r {
            Ok(t) => (t.codes, t.blocks, t.accepted, t.finished, None),
            Err(e) => (Vec::new(), 0, false, false, Some(e)),
        };
        // The self-test list in RAM, read through the profile: from koeo_list up to koeo_end (the
        // bound of the strategy's sending loop) or the first zero.
        let st = self.st();
        let bus = &st.cpu.bus;
        let ram: Value = match p.koeo_list {
            Some(l) => Value::List(ram_codes(&st.cpu, l).iter().map(dtc_value).collect()),
            None => Value::Null,
        };
        // The test the strategy ran: test-flags bit 6 (KOEO running) or 5 (KOER running).
        let ran = p.test_flags.map(|tf| bus.peek8(tf)).and_then(|f| match (f & 0x40 != 0, f & 0x20 != 0) {
            (true, false) => Some(false),
            (false, true) => Some(true),
            _ => None,
        });
        let name = |k: bool| if k { "koer" } else { "koeo" };
        // The predicted test's block bit, clear before the call (dcl_predict), now set with no
        // test running: the strategy refused the request (ZA0's checks before KOER, `2c2f`).
        let blocked_now = match (koer, p.test_flags) {
            (Some(k), Some(tf)) => ran.is_none() && bus.peek8(tf) >> (if k { 3 } else { 4 }) & 1 == 1,
            _ => false,
        };
        let [o, m] = match (&err, finished) {
            (None, _) if koer.is_some() && ran.is_some() && ran != koer => [
                ("outcome", "unexpected_test".into()),
                ("message", format!("the flags predicted {} and the strategy ran {}", name(koer.unwrap()).to_uppercase(), name(ran.unwrap()).to_uppercase()).into()),
            ],
            (None, false) if codes.is_empty() && blocked_now => [
                ("outcome", "not_finished".into()),
                ("message", format!("no self-test list came within {n} blocks: the strategy set test-flags bit {} ({} blocked until a power-on) without starting it", if koer == Some(true) { 3 } else { 4 }, name(koer == Some(true)).to_uppercase()).into()),
            ],
            (None, false) if codes.is_empty() => [("outcome", "not_finished".into()), ("message", format!("no self-test list came within {n} blocks").into())],
            (None, false) => [("outcome", "not_finished".into()), ("message", format!("the self-test list did not come whole within {n} blocks").into())],
            _ => outcome_fields(err.as_ref(), p, &st.cpu),
        };
        // What the module does once 25 stops: re-initialise (`koeo_release`), unless the
        // self-test line still requests the test, which holds it (the line and the command share
        // the request bit: X1L `22e6`, ZA0 `2b8a`, `2ba7`; runs: no restart in 3 s on either).
        let release = match (&err, sti_request(st, p), p.koeo_release) {
            (None, Some(true), Some(_)) => Value::from("held"),
            (None, _, Some(DclRelease::Restart)) => Value::from("restart"),
            (None, _, Some(DclRelease::None)) => Value::from("none"),
            _ => Value::Null,
        };
        Ok(map_vec(vec![
            o,
            m,
            ("baud", baud.into()),
            ("test", koer.map(name).into()),
            ("codes", Value::List(codes.iter().map(dtc_value).collect())),
            ("blocks", blocks.into()),
            ("accepted", accepted.into()),
            ("ram_list", ram),
            ("numberless", numberless_name(host).into()),
            ("numberless_frames", lost.into()),
            ("release", release),
            ("self_test", test_value(&st.cpu, p)),
            ("sti", sti_value(st, p)),
            ("time_s", self.now_s().into()),
        ]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_frames".
    fn dcl_frames(&self, last: Option<usize>) -> Response {
        let p = self.dcl_profile("dcl_frames")?;
        self.dcl_cart("dcl_frames")?;
        let n = last.unwrap_or(1);
        check((1..=MAX_DCL_FRAMES).contains(&n), || format!("dcl_frames: last must be 1 to {MAX_DCL_FRAMES}"))?;
        let st = self.st();
        let h = &st.link.as_ref().expect("attached").client.host;
        let skip = h.blocks.len().saturating_sub(n);
        Ok(map([("blocks", Value::List(h.blocks.iter().skip(skip).map(|b| block_value(b, p, &st.cpu)).collect()))]))
    }
}

/// Routines drive the session through the same paths as the commands.
impl RoutineHost for Session {
    fn now_s(&self) -> f64 {
        Session::now_s(self)
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        match &mut self.state.as_mut()?.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<A9lReadings> {
        let d = self.image.as_ref()?.profile()?.dashboard.as_ref()?;
        // An unpowered module has no readings (its RAM is lost), not zeros.
        self.state.as_ref().filter(|s| s.power.module_on()).map(|s| A9lReadings::read_with(d, &s.cpu))
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti": a no-op without a self-test profile.
    fn set_sti(&mut self, grounded: bool) {
        let Some(t) = self.image.as_ref().and_then(Image::profile).and_then(|p| p.self_test.as_ref()) else { return };
        if let Some(st) = self.state.as_mut() {
            let m = 1u8 << t.sti_hsi;
            st.inputs.hsi = if grounded { st.inputs.hsi & !m } else { st.inputs.hsi | m };
            apply_inputs(st);
        }
    }
    // Gate: CONSUMERS[key_cycle] "RoutineHost::key_cycle" (through the session key_cycle gate).
    fn key_cycle(&mut self) -> Result<(), String> {
        if self.state.is_none() {
            return Err(NO_IMAGE.into());
        }
        Session::key_cycle(self)
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::codes" (through sto_blocks).
    fn codes(&mut self) -> Vec<StoBlock> {
        if self.state.is_none() {
            return Vec::new();
        }
        self.sto_blocks()
    }
    /// Turn the key through the one apply point ([`power::apply_key`]), then do the host's
    /// housekeeping for the power edge it made (on the On edge: the output history, lookups and
    /// inputs restart, and the plant lines up its output bookkeeping again). Off and Acc power the
    /// module off, so they need the key-cycle profile's Keep-Alive Memory range. The `key`
    /// command and routines both come here.
    // Gate: CONSUMERS[key_cycle] "RoutineHost::set_key" (Off and Acc only; On and Start need no KAM).
    fn set_key(&mut self, position: KeyPosition, release: Release) -> Result<(), String> {
        if self.state.is_none() {
            return Err(NO_IMAGE.into());
        }
        if !position.vpwr() {
            self.need(Capability::KeyCycle, "key", "; use reset")?;
        }
        let st = self.st_mut();
        let applied = power::apply_key(&mut st.power, Some(&mut st.plant), &mut st.cpu, &KeyCommand { position, release })?;
        if applied.edge == Some(PowerEdge::On) {
            after_power(st);
            st.plant.power_on(&mut st.cpu);
        }
        Ok(())
    }
    /// The start phase now: from the strategy's RAM through the ledger's phase profile, else the
    /// engine plant's mode, else the module's power alone.
    // Gate: CONSUMERS[phase] "RoutineHost::phase" (Estimated without it).
    fn phase(&self) -> Option<PhaseReadout> {
        let (img, st) = (self.image.as_ref()?, self.state.as_ref()?);
        Some(phase::read(img.phase_profile.as_ref().ok(), &st.cpu, &st.power, st.plant.engine()))
    }
    /// The phase changes the session keeps, across power cycles, as (emulated seconds, phase).
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.state.as_ref().map_or_else(Vec::new, |st| st.phase.all())
    }
}

// ------------------------------------------------------------------------------ helpers

/// Whether the strategy searched the defined function `f` as the definition describes it: the
/// same width and input sign, and the same output sign where the search's sign bit is known.
/// The function counterpart of [`tables::confirmed`].
fn function_confirmed(f: &tables::FuncDef, h: &tables::FuncHit) -> bool {
    h.word == (f.width == Width::Word) && h.x_signed == f.x_signed && h.y_signed.is_none_or(|y| y == f.y_signed)
}

/// Writes ROM bytes directly (the bus ignores the strategy's ROM writes; the tool may edit).
fn write_rom(cpu: &mut Cpu, addr: u16, bytes: &[u8]) {
    cpu.bus.mem[addr as usize..addr as usize + bytes.len()].copy_from_slice(bytes);
}

/// After a load, reset or key cycle: the STO record, the output history and the lookups
/// restart, inputs re-apply.
fn after_power(st: &mut State) {
    let p = &mut st.cpu.bus.periph;
    p.clear_lso_log();
    p.hso_log.clear();
    st.outputs = OutputHistory::after_power(p.hso_fired);
    st.sto = StoTrack::default();
    st.cursor.clear();
    // The DCL host starts again with the module: it drops what the CART queued before.
    if let Some(l) = &mut st.link {
        if let Some(c) = st.cpu.bus.cart_mut() {
            c.host_take_events();
        }
        l.client = l.fresh_client();
    }
    apply_inputs(st);
}

/// A `key` command's release fields as a [`Release`]. START needs exactly one (none is left to
/// [`power::apply_key`], whose refusal every host shares); the other positions take none.
fn key_release(position: KeyPosition, hold_s: Option<f64>, hold: bool, release: bool, until: bool, max_s: Option<f64>) -> Result<Release, String> {
    let given = hold_s.is_some() as u8 + hold as u8 + release as u8 + until as u8;
    if position != KeyPosition::Start {
        check(given == 0 && max_s.is_none(), || format!("key: hold_s, hold, release, until and max_s go with start, not {}", position.name()))?;
        return Ok(Release::None);
    }
    check(given <= 1, || "key: give one of hold_s, hold, release or until".into())?;
    check(max_s.is_none() || release || until, || "key: max_s goes with release or until".into())?;
    let max_s = max_s.unwrap_or(DEFAULT_START_MAX_S);
    check(max_s.is_finite() && max_s > 0.0 && max_s <= MAX_RUN_SECONDS, || format!("key: max_s must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
    Ok(match (hold_s, hold, release || until) {
        (Some(s), _, _) => Release::For(s),
        (_, true, _) => Release::Held,
        (_, _, true) => Release::Running { max_s },
        _ => Release::None,
    })
}

/// One phase change as responses show it: `{t, phase}`, `t` in emulated seconds.
fn transition(state: u64, p: StartPhase) -> Value {
    map([("t", (state as f64 / STATES_PER_SECOND as f64).into()), ("phase", p.name().into())])
}

/// A phase reading as the `phase` command shows it.
fn phase_value(r: &PhaseReadout) -> Value {
    let opt_i = |v: Option<i8>| v.map_or(Value::Null, Value::from);
    let closed = r.closed_loop.as_ref().map_or(Value::Null, |g| {
        let band = match g.band {
            phase::TempBand::Hot => "hot",
            phase::TempBand::Mid => "mid",
            phase::TempBand::Cold => "cold",
        };
        let chain = g.chain.iter().map(|(reason, ok)| map([("reason", reason.name().into()), ("ok", (*ok).into())])).collect();
        map([
            ("band", band.into()),
            ("atmr1", g.atmr1.into()),
            ("atmr1_need", g.atmr1_need.into()),
            ("atmr2", g.atmr2.into()),
            ("atmr2_need", g.atmr2_need.into()),
            ("timers_met", g.timers_met.into()),
            ("ego_switches", g.ego_switches.into()),
            ("ego_need", g.ego_need.into()),
            ("chain", Value::List(chain)),
        ])
    });
    map([
        ("phase", r.phase.name().into()),
        ("source", r.source.name().into()),
        ("estimated", (r.source != phase::PhaseSource::Strategy).into()),
        ("key", r.key.name().into()),
        ("module_on", r.module_on.into()),
        ("starter", r.key.starter().into()),
        ("region", r.region.map(|g| g.name()).into()),
        ("open_reason", r.open_reason.map(|o| o.name()).into()),
        ("open_operands", r.open_operands.map_or(Value::Null, |(a, b)| map([("a", a.into()), ("b", b.into())]))),
        ("pump_on", r.pump_on.into()),
        ("prime_left_s", r.prime_left_s.into()),
        ("after_start_left_s", r.after_start_left_s.into()),
        ("closed_loop", closed),
        ("iscflg", opt_i(r.isc_mode)),
        ("start_ect_f", r.start_ect_f.into()),
        ("putmr_s", r.putmr_s.into()),
        ("tslpip_s", r.tslpip_s.into()),
        ("atmr1", r.atmr1.into()),
        ("atmr2", r.atmr2.into()),
        ("apt", opt_i(r.apt)),
        ("egosss", r.egosss.into()),
        ("wrmego", r.wrmego.into()),
        ("chkair", r.chkair.into()),
        ("fmem", r.fmem.into()),
        ("warm_up_cycle_counted", r.warm_up_cycle_counted.into()),
        ("kam_error", r.kam_error.into()),
    ])
}

/// Pins driven by a square-wave generator or by the plant (their level entries do nothing).
fn generator_pins(st: &State) -> u8 {
    let p = &st.cpu.bus.periph;
    (0..8u8).filter(|&pin| p.hsi_square_wave(pin) != 0).fold(st.plant.owned_hsi(), |m, pin| m | 1 << pin)
}

/// Pushes the inputs into the machine, as the UI does: A/D values on channels the plant does not
/// drive, the square waves (PIP and any other pin, and the bench's BP; retuned only when their
/// rate changes), and the pin levels on pins no generator drives. With unchanged inputs it
/// changes nothing.
fn apply_inputs(st: &mut State) {
    let owned_ad = st.plant.owned_ad();
    let owned_hsi = st.plant.owned_hsi();
    let mut want_half = [0u64; 8];
    for (half, &hz) in want_half.iter_mut().zip(&st.inputs.wave_hz) {
        *half = wave_half_period(hz);
    }
    if let Plant::Bench(b) = &st.plant {
        want_half[b.profile().bp_hsi as usize] = b.profile().bp_half_period_states;
    }
    let p = &mut st.cpu.bus.periph;
    for (ch, (input, &v)) in p.ad_inputs.iter_mut().zip(&st.inputs.ad).enumerate() {
        if owned_ad >> ch & 1 == 0 {
            *input = v;
        }
    }
    for pin in 0..8u8 {
        if owned_hsi >> pin & 1 == 1 {
            continue; // the plant runs this pin
        }
        let half = want_half[pin as usize];
        if p.hsi_square_wave(pin) != half {
            p.retune_hsi_square_wave(pin, half);
        }
    }
    let gen = generator_pins(st);
    let p = &mut st.cpu.bus.periph;
    let cur = p.hsi_pins();
    p.set_hsi_pins((cur & gen) | (st.inputs.hsi & !gen));
}

/// Moves the core's LSO and HSO logs into the output history and the STO line's edges (LSO bit
/// `sto_bit`, from the self-test profile) into the STO record, then empties both core logs. Runs at least every [`HARVEST_EVERY`]
/// instructions, so neither core log fills (the LSO log holds 100,000 changes, the HSO log
/// 10,000 commands).
// Gate: CONSUMERS[self_test] "session STO harvest" (no STO record without a self-test profile).
fn harvest(st: &mut State, sto_bit: Option<u8>) {
    let p = &mut st.cpu.bus.periph;
    let out = &mut st.outputs;
    for ch in &p.lso_log {
        push_bounded(&mut out.lso, *ch);
    }
    out.lso_total += p.lso_log.len() as u64;
    out.hso_total += p.hso_log.len() as u64;
    let fired = p.hso_fired.saturating_sub(out.hso_fired_seen);
    out.hso_lost = out.hso_lost.saturating_add(fired.saturating_sub(p.hso_log.len() as u64));
    out.hso_fired_seen = p.hso_fired;
    for e in p.hso_log.drain(..) {
        push_bounded(&mut out.hso, e);
    }
    if let Some(bit) = sto_bit {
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

/// The ignition as the session reports it: what it is and why, what the module asked for
/// (`commanded_adv`, the dashboard's spark_adv; A9L's Saftot) against what it decoded and fired, and every model parameter
/// with its label. Parameters labelled UNKNOWN are defaults, not measurements; `defaults` lists
/// them. `unscoped` lists those a source states but no scope has checked yet.
fn ignition_status(e: &EngineSim, commanded: Option<f64>) -> Value {
    let st = e.ignition_status();
    let src = e.ignition_source();
    let g = &e.cfg.geometry;
    let params: Vec<Value> = st
        .params
        .iter()
        .map(|p| map([("name", p.name.into()), ("value", p.value.into()), ("label", p.label.into()), ("source", p.source.into())]))
        .collect();
    let defaults: Vec<Value> = st.params.iter().filter(|p| p.label.starts_with("UNKNOWN")).map(|p| p.name.into()).collect();
    let unscoped: Vec<Value> = st.params.iter().filter(|p| p.label == crate::ignition::UNSCOPED).map(|p| p.name.into()).collect();
    map([
        ("kind", st.kind.name().into()),
        ("choice", e.ctl.ignition.name().into()),
        ("from_calibration", src.from_calibration.into()),
        ("hphidres", src.hphidres.into()),
        ("pipsc", src.pipsc.into()),
        ("pipsc_ignored", src.pipsc_ignored.into()),
        ("cylinders", g.cylinders().into()),
        ("pips_per_rev", g.pips_per_rev().into()),
        ("firing_order", g.firing_order.clone().into()),
        ("spark_only", (g.cylinders() as usize != e.cfg.io.inj_hso.len()).into()),
        ("synced", st.synced.into()),
        ("los", st.los.into()),
        ("saw_us", st.saw_us.into()),
        ("commanded_adv", commanded.into()),
        ("decoded_adv", st.decoded_adv.into()),
        ("fired_adv", st.fired_adv.into()),
        ("landed_adv", e.out.spark_landed.into()),
        ("msd", st.msd.into()),
        ("msd_enabled", st.msd_enabled.into()),
        ("bad_reads", st.bad_reads.into()),
        ("rejects", st.rejects.into()),
        ("missing", st.missing.into()),
        ("coil_fires", st.coil_fires.into()),
        ("coil_pins", st.coil_pins.into()),
        ("los_fires", st.los_fires.into()),
        ("misses", st.misses.into()),
        ("idm_pulses", st.idm_pulses.into()),
        ("cto_pulses", st.cto_pulses.into()),
        ("spark_out_open", e.ctl.faults.spark_out_open.into()),
        ("coil_open", e.ctl.faults.coil_open.into()),
        ("defaults", Value::List(defaults)),
        ("unscoped", Value::List(unscoped)),
        ("params", Value::List(params)),
    ])
}

/// Checks `s` and applies it to the engine: the one place an engine command takes effect, for
/// the session's `engine` command and the UI alike. Every value is checked before any is
/// written, so a refused command changes nothing. `cpu` is the calibration that `coil_open` is
/// checked against (the coils of the ignition this command leaves the engine with).
pub fn apply_engine_settings(e: &mut EngineSim, cpu: &Cpu, s: &EngineSettings) -> Result<(), String> {
    // The ranges routine steps are held to as well (`engine::Control`).
    for (v, c) in [
        (s.rpm, Control::Rpm),
        (s.throttle, Control::Throttle),
        (s.brake, Control::Brake),
        (s.mph, Control::Mph),
        (s.ambient, Control::Ambient),
        (s.temperature, Control::Temperature),
        (s.warmup_rate, Control::WarmupRate),
    ] {
        if let Some(x) = v {
            c.check(x)?;
        }
    }
    for (name, v) in [("coolant", s.coolant), ("intake_air", s.intake_air)] {
        if let Some(x) = v {
            // The temperature range, under its own name.
            Control::Temperature.check(x).map_err(|err| err.replacen("temperature", name, 1))?;
        }
    }
    if let Some(g) = s.gear {
        check(g <= 5, || "gear must be 0 (neutral) to 5".into())?;
    }
    if let Some(c) = s.coil_open {
        check(c <= 0x0F, || format!("coil_open must be 0-15 (bit n = coil n, A = bit 0), not {c}"))?;
        // Against the ignition this command leaves the engine with, on the calibration now.
        let kind = e.ignition_kind_on(s.ignition.unwrap_or(e.ctl.ignition), cpu);
        let n = kind.coils();
        let has = if n == 1 { "one coil (bit 0)".to_string() } else { format!("{n} coils (bits 0-{})", n - 1) };
        check(c >> n == 0, || format!("coil_open {c}: the {} has {has}", kind.name()))?;
    }
    if let Some(m) = s.mode {
        e.ctl.mode = m;
    }
    if let Some(r) = s.rpm {
        e.ctl.rpm = r;
    }
    if let Some(h) = s.hold {
        e.ctl.hold_rpm = h;
    }
    if let Some(p) = s.throttle {
        e.ctl.throttle = p / 100.0;
    }
    if let Some(p) = s.brake {
        e.ctl.brake = p / 100.0;
    }
    if let Some(g) = s.gear {
        e.ctl.gear = g;
    }
    if let Some(m) = s.mph {
        e.ctl.mph = m;
    }
    if let Some(c) = s.ambient {
        e.ctl.ambient_c = c;
    }
    if let Some(c) = s.temperature {
        e.set_temperature(c);
    }
    if let Some(c) = s.coolant {
        e.state.ect_c = c;
    }
    if let Some(c) = s.intake_air {
        e.state.act_c = c;
    }
    if let Some(r) = s.warmup_rate {
        e.ctl.warmup_rate = r;
    }
    if let Some(i) = s.ignition {
        e.ctl.ignition = i;
    }
    if let Some(o) = s.spark_out_open {
        e.ctl.faults.spark_out_open = o;
    }
    if let Some(c) = s.coil_open {
        e.ctl.faults.coil_open = c;
    }
    if let Some(p) = s.signature_pip {
        e.ctl.signature_pip = p;
    }
    Ok(())
}

fn engine_status(e: &EngineSim, commanded: Option<f64>) -> Value {
    let s = &e.state;
    map([
        ("mode", mode_name(e.ctl.mode).into()),
        ("hold", e.ctl.hold_rpm.into()),
        ("target_rpm", e.ctl.rpm.into()),
        ("throttle", (e.ctl.throttle * 100.0).into()),
        ("brake", (e.ctl.brake * 100.0).into()),
        ("gear", e.ctl.gear.into()),
        ("ambient", e.ctl.ambient_c.into()),
        ("warmup_rate", e.ctl.warmup_rate.into()),
        ("rpm", s.rpm.into()),
        ("mph", s.mph.into()),
        ("ect_c", s.ect_c.into()),
        ("act_c", s.act_c.into()),
        ("airflow_kgh", s.airflow_kgh.into()),
        ("lambda", s.lambda.as_slice().to_vec().into()),
        ("torque_nm", s.torque_nm.into()),
        ("vbat", s.vbat.into()),
        ("stalled", s.stalled.into()),
        ("spark_adv", e.out.spark_adv.into()),
        ("isc_duty", (e.out.isc_duty * 100.0).into()),
        ("ignition", ignition_status(e, commanded)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic 32K image with no Ford code (FF bytes throughout), enough to exercise the
    /// command layer without a ROM from the corpus.
    fn synthetic() -> Vec<u8> {
        vec![0xFF; 0x8000]
    }

    fn loaded() -> Session {
        let mut s = Session::new();
        s.execute(Command::Load { path: "synthetic".into(), image: synthetic() }).unwrap();
        s
    }

    #[test]
    fn every_command_but_load_needs_an_image() {
        let mut s = Session::new();
        for c in [Command::Info, Command::Run(RunLength::Instructions(10)), Command::Lookups, Command::Edits] {
            assert_eq!(s.execute(c), Err(NO_IMAGE.into()));
        }
        assert!(s.execute(Command::Load { path: "empty".into(), image: vec![] }).is_err());
        assert!(s.execute(Command::Load { path: "huge".into(), image: vec![0; 0x20000] }).is_err());
    }

    #[test]
    fn info_reports_the_mapping_and_no_a9l_features() {
        let mut s = loaded();
        let i = s.execute(Command::Info).unwrap();
        assert_eq!(i.get("size").and_then(Value::as_i64), Some(0x8000));
        assert_eq!(i.get("image_first").and_then(Value::as_str), Some("0x2000"));
        assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0x9FFF"));
        assert_eq!(i.get("a9l_features").and_then(Value::as_bool), Some(false));
        // The identity is the one identity::identify gives for the image (computed at load).
        let id = identity::identify(&machine_with_rom(&synthetic()).unwrap().bus);
        assert_eq!(i.get("identity"), Some(&identity_value(&id)));
        let shown = i.get("identity").unwrap();
        assert_eq!(shown.get("strategy").and_then(Value::as_str), Some(id.key().to_string().as_str()));
        assert!(shown.get("verdict").and_then(Value::as_str).unwrap().starts_with("unknown: "), "{shown:?}");
        assert_eq!(i.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str), Some("none"));
        assert_eq!(i.get("name").and_then(Value::as_str), Some("synthetic"));
    }

    #[test]
    fn info_names_the_file_not_the_path() {
        let mut s = Session::new();
        let i = s.execute(Command::Load { path: "../roms/x/A9L.bin".into(), image: synthetic() }).unwrap();
        assert_eq!(i.get("name").and_then(Value::as_str), Some("A9L.bin"));
        let i = s.execute(Command::Load { path: "C:\\roms\\T4M0.BIN".into(), image: synthetic() }).unwrap();
        assert_eq!(i.get("name").and_then(Value::as_str), Some("T4M0.BIN"));
    }

    /// "current" means the machine in diff, so no snapshot may take it; drop_snapshot frees a
    /// slot; the limit message says how to get under it.
    #[test]
    fn snapshot_names_and_the_limit() {
        let mut s = loaded();
        assert!(s.execute(Command::Snapshot { name: CURRENT.into() }).unwrap_err().contains("reserved"));
        for i in 0..MAX_SNAPSHOTS {
            s.execute(Command::Snapshot { name: format!("s{i}") }).unwrap();
        }
        let e = s.execute(Command::Snapshot { name: "one-more".into() }).unwrap_err();
        assert!(e.contains("drop_snapshot") && e.contains("reuse a name"), "{e}");
        s.execute(Command::Snapshot { name: "s3".into() }).unwrap(); // replacing needs no slot
        let d = s.execute(Command::DropSnapshot { name: "s3".into() }).unwrap();
        assert_eq!(d.get("snapshots"), Some(&Value::from(MAX_SNAPSHOTS - 1)));
        assert!(s.execute(Command::Restore { name: "s3".into() }).unwrap_err().contains("no snapshot named 's3'"));
        assert!(s.execute(Command::DropSnapshot { name: "s3".into() }).is_err());
        s.execute(Command::Snapshot { name: "one-more".into() }).unwrap();
        // diff's b "current" is the machine (as is no b at all).
        let a = s.execute(Command::Diff { a: "s0".into(), b: Some(CURRENT.into()) }).unwrap();
        assert_eq!(a, s.execute(Command::Diff { a: "s0".into(), b: None }).unwrap());
    }

    /// set_pip_rpm takes the pulses per revolution; set_hsi_wave puts a square wave on any pin;
    /// inputs reads both back with the A/D and pin levels.
    #[test]
    fn square_waves_and_the_inputs_readback() {
        let mut s = loaded();
        let r = s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) }).unwrap();
        assert_eq!(r.get("hz"), Some(&Value::Num(75.0)));
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), wave_half_period(75.0));
        assert!(s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(0) }).is_err());
        s.execute(Command::SetHsiWave { pin: 6, hz: 100.0 }).unwrap();
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(6), 25_000);
        for (pin, hz) in [(8, 10.0), (1, -1.0), (1, f64::NAN), (1, MAX_WAVE_HZ + 1.0)] {
            assert!(s.execute(Command::SetHsiWave { pin, hz }).is_err(), "{pin} {hz}");
        }
        s.execute(Command::SetAd { channel: 4, counts: 321 }).unwrap();
        s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
        let i = s.execute(Command::Inputs).unwrap();
        assert_eq!(i.get("ad").and_then(Value::as_list).map(|l| l[4].clone()), Some(Value::Int(321)));
        assert_eq!(i.get("hsi_set"), Some(&Value::Int(0xF7)));
        assert_eq!(i.get("pips_per_rev"), Some(&Value::Int(3)));
        assert!((i.get("pip_rpm").and_then(Value::as_f64).unwrap() - 1500.0).abs() < 1e-9);
        let waves = i.get("waves").and_then(Value::as_list).unwrap();
        assert_eq!(waves.iter().map(|w| w.get("pin").cloned().unwrap()).collect::<Vec<_>>(), vec![Value::Int(0), Value::Int(6)]);
        assert_eq!(waves[1].get("hz"), Some(&Value::Num(100.0)));
        // The pins a wave drives do not follow set_hsi; the rest do.
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins() & !0x41, 0xF7 & !0x41);
        // Off again.
        s.execute(Command::SetHsiWave { pin: 6, hz: 0.0 }).unwrap();
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(6), 0);
    }

    /// The command log: state-changing commands that succeeded, in order, as requests; a load
    /// starts it again.
    #[test]
    fn the_log_keeps_state_changing_commands() {
        let mut s = loaded();
        s.execute(Command::SetAd { channel: 2, counts: 700 }).unwrap();
        s.execute(Command::Info).unwrap(); // a query: not logged
        assert!(s.execute(Command::SetAd { channel: 2, counts: 7000 }).is_err()); // failed: not logged
        s.execute(Command::Run(RunLength::Instructions(100))).unwrap();
        s.execute(Command::PokeCal { addr: 0x3000, bytes: vec![1, 2] }).unwrap();
        let log = s.execute(Command::Log).unwrap();
        let cmds = log.get("commands").and_then(Value::as_list).unwrap();
        let names: Vec<&str> = cmds.iter().map(|c| c.get("cmd").and_then(Value::as_str).unwrap()).collect();
        assert_eq!(names, ["load", "set_ad", "run", "poke_cal"]);
        assert_eq!(cmds[0].get("path").and_then(Value::as_str), Some("synthetic"));
        assert_eq!(cmds[0].get("image_hash").and_then(Value::as_str), Some(image_hash(&synthetic()).as_str()));
        assert_eq!(cmds[3], map([("cmd", "poke_cal".into()), ("addr", "0x3000".into()), ("bytes", vec![1u8, 2].into())]));
        assert_eq!(log.get("truncated"), Some(&Value::Bool(false)));
        s.execute(Command::Load { path: "again".into(), image: synthetic() }).unwrap();
        assert_eq!(s.log().len(), 1);
        // The hash tells images apart.
        assert_ne!(image_hash(&synthetic()), image_hash(&[0xFF; 0x8001]));
        assert_eq!(image_hash(b""), "fnv1a64:cbf29ce484222325");
    }

    /// A routine cannot hold the session: an over-long `repeat` is refused before anything runs,
    /// and `max_seconds` stops a routine that would wait longer.
    #[test]
    fn routines_are_bounded() {
        let mut s = loaded();
        let t = std::time::Instant::now();
        let text = "repeat 1000000000\nlog spin\nend\n";
        let e = s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(1.0) }).unwrap_err();
        assert!(e.contains(&format!("{}", routine::MAX_STEPS)), "{e}");
        assert!(t.elapsed().as_secs_f64() < 2.0, "refused at once");
        assert_eq!(s.now_s(), 0.0);
        let r = s.execute(Command::Routine { source: RoutineSource::Text("wait 100\nlog never\n".into()), max_seconds: Some(0.5) }).unwrap();
        assert_eq!(r.get("status").and_then(Value::as_str), Some("aborted"), "{r:?}");
        assert!(r.get("reason").and_then(Value::as_str).unwrap().contains("0.5 s"), "{r:?}");
        let secs = r.get("seconds").and_then(Value::as_f64).unwrap();
        assert!((0.5..0.55).contains(&secs), "stopped at max_seconds: {secs}");
        // Non-finite values never reach the engine.
        assert!(s.execute(Command::Routine { source: RoutineSource::Text("hold nan\n".into()), max_seconds: None }).unwrap_err().contains("finite"));
    }

    #[test]
    fn a9l_only_commands_refuse_other_images() {
        let mut s = loaded();
        for c in [Command::KeyCycle, Command::A9lReadings, Command::Codes, Command::Plant(PlantKind::Engine), Command::Plant(PlantKind::Bench)] {
            let e = s.execute(c.clone()).unwrap_err();
            assert!(e.contains("A9L"), "{c:?}: {e}");
        }
        assert!(s.execute(Command::Engine(EngineSettings::default())).unwrap_err().contains("not the engine"));
        assert!(s.execute(Command::Plant(PlantKind::None)).is_ok());
    }

    #[test]
    fn pokes_outside_the_image_are_refused_and_undo_restores_it() {
        let mut s = loaded();
        let original = s.current_image().unwrap();
        assert_eq!(original, synthetic(), "unedited export is byte-identical");
        for (addr, len) in [(0x1FFF, 1), (0x0100, 2), (0xA000, 1), (0x9FFF, 2), (0xFFFF, 1)] {
            let e = s.execute(Command::PokeCal { addr, bytes: vec![0; len] }).unwrap_err();
            assert!(e.contains("loaded image"), "{addr:04x}: {e}");
        }
        assert!(s.execute(Command::PokeCal { addr: 0x3000, bytes: vec![] }).is_err());
        // Overlapping edits, then a reset (edits survive it), then undo.
        s.execute(Command::PokeCal { addr: 0x3000, bytes: vec![1, 2, 3, 4] }).unwrap();
        s.execute(Command::PokeCal { addr: 0x3002, bytes: vec![9, 9, 9] }).unwrap();
        s.execute(Command::PokeCal { addr: 0x9FFF, bytes: vec![7] }).unwrap();
        s.execute(Command::Reset).unwrap();
        let read = s.execute(Command::Read { addr: 0x3000, len: 5 }).unwrap();
        assert_eq!(read.get("bytes"), Some(&Value::from(vec![1u8, 2, 9, 9, 9])));
        assert_eq!(s.execute(Command::Edits).unwrap().get("count"), Some(&Value::Int(3)));
        assert_eq!(s.execute(Command::UndoEdits { last: Some(1) }).unwrap().get("remaining"), Some(&Value::Int(2)));
        assert!(s.execute(Command::UndoEdits { last: Some(5) }).is_err());
        s.execute(Command::UndoEdits { last: None }).unwrap();
        assert_eq!(s.current_image().unwrap(), original);
    }

    #[test]
    fn restore_brings_the_edit_record_back_with_the_rom() {
        let mut s = loaded();
        s.execute(Command::PokeCal { addr: 0x4000, bytes: vec![0xAA] }).unwrap();
        s.execute(Command::Snapshot { name: "one".into() }).unwrap();
        s.execute(Command::PokeCal { addr: 0x4001, bytes: vec![0xBB] }).unwrap();
        s.execute(Command::UndoEdits { last: None }).unwrap();
        s.execute(Command::Restore { name: "one".into() }).unwrap();
        let img = s.current_image().unwrap();
        assert_eq!((img[0x2000], img[0x2001]), (0xAA, 0xFF));
        assert_eq!(s.execute(Command::Edits).unwrap().get("count"), Some(&Value::Int(1)));
        s.execute(Command::UndoEdits { last: None }).unwrap();
        assert_eq!(s.current_image().unwrap(), synthetic());
        assert!(s.execute(Command::Restore { name: "two".into() }).unwrap_err().contains("have: one"));
    }

    #[test]
    fn write_ram_is_ram_only_and_diff_sees_it() {
        let mut s = loaded();
        for addr in [0x0000, 0x000F, 0x1FFF, 0x2000] {
            assert!(s.execute(Command::WriteRam { addr, bytes: vec![1, 2] }).is_err(), "{addr:04x}");
        }
        s.execute(Command::Snapshot { name: "a".into() }).unwrap();
        s.execute(Command::WriteRam { addr: 0x0100, bytes: vec![0x55, 0x66] }).unwrap();
        let d = s.execute(Command::Diff { a: "a".into(), b: None }).unwrap();
        assert_eq!(d.get("count"), Some(&Value::Int(2)));
        let first = &d.get("changes").unwrap().as_list().unwrap()[0];
        assert_eq!(first.get("addr").and_then(Value::as_str), Some("0x0100"));
        assert_eq!(first.get("b"), Some(&Value::Int(0x55)));
        let w = s.execute(Command::ReadWord { addr: 0x0100 }).unwrap();
        assert_eq!(w.get("value"), Some(&Value::Int(0x6655)));
    }

    #[test]
    fn inputs_are_validated() {
        let mut s = loaded();
        assert!(s.execute(Command::SetAd { channel: 16, counts: 0 }).is_err());
        assert!(s.execute(Command::SetAd { channel: 2, counts: 1024 }).is_err());
        s.execute(Command::SetAd { channel: 2, counts: 700 }).unwrap();
        assert_eq!(s.cpu().unwrap().bus.periph.ad_inputs[2], 700);
        assert!(s.execute(Command::SetPipRpm { rpm: f64::NAN, pips_per_rev: None }).is_err());
        s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: None }).unwrap();
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), pip_half_period(1500.0));
        s.execute(Command::SetHsi { pins: 0xF7 }).unwrap();
        // HSI0 runs the PIP generator, so only the other pins follow the request.
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_pins() & 0xFE, 0xF6);
        assert!(s.execute(Command::Run(RunLength::Seconds(0.0))).is_err());
        assert!(s.execute(Command::Run(RunLength::Seconds(f64::INFINITY))).is_err());
        assert!(s.execute(Command::Disassemble { addr: 0x2000, count: 0 }).is_err());
        assert!(s.execute(Command::TableCells { addr: 0xFFF0, rows: 4, cols: 8, signed: false }).is_err());
        assert!(s.execute(Command::Read { addr: 0xFFFF, len: 2 }).is_err());
        assert!(s.execute(Command::Routine { source: RoutineSource::Builtin("nope".into()), max_seconds: None }).unwrap_err().contains("koeo"));
        assert!(s.execute(Command::Routine { source: RoutineSource::Text("fly\n".into()), max_seconds: None }).unwrap_err().contains("line 1"));
    }

    /// The 64K and trailer layouts map and export like the file, and the top of the address
    /// space is handled without overflow.
    #[test]
    fn other_layouts_and_the_top_of_memory() {
        let mut big: Vec<u8> = (0..0x10000u32).map(|i| (i * 7) as u8).collect();
        big[0xFFFF] = 0xA0; // a 3-byte opcode (ldw) in the last byte
        let mut s = Session::new();
        let i = s.execute(Command::Load { path: "64k".into(), image: big.clone() }).unwrap();
        assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0xFFFF"));
        assert_eq!(s.current_image().unwrap(), big, "the first 8K (under RAM) comes back as in the file");
        s.execute(Command::PokeCal { addr: 0xFFFF, bytes: vec![0x12] }).unwrap();
        assert!(s.execute(Command::PokeCal { addr: 0xFFFF, bytes: vec![1, 2] }).is_err());
        assert!(s.execute(Command::PokeCal { addr: 0x1FFF, bytes: vec![1] }).is_err(), "below the ROM, even in a 64K file");
        s.execute(Command::UndoEdits { last: None }).unwrap();
        assert_eq!(s.current_image().unwrap(), big);
        let d = s.execute(Command::Disassemble { addr: 0xFFFF, count: 2 }).unwrap();
        assert_eq!(d.get("instructions").and_then(Value::as_list).map(<[Value]>::len), Some(1));
        s.execute(Command::Read { addr: 0xFFFF, len: 1 }).unwrap();
        s.execute(Command::TableCells { addr: 0xFFFF, rows: 1, cols: 1, signed: true }).unwrap();
        s.execute(Command::FunctionPoints { addr: 0xFFFE, word: true, x_signed: false, y_signed: false }).unwrap();

        let trailer: Vec<u8> = (0..0xE010u32).map(|i| (i * 3) as u8).collect();
        let i = s.execute(Command::Load { path: "56k+16".into(), image: trailer.clone() }).unwrap();
        assert_eq!(i.get("image_last").and_then(Value::as_str), Some("0xFFFF"));
        assert_eq!(s.current_image().unwrap(), trailer, "the trailer is kept");
    }

    #[test]
    fn values_map_non_finite_numbers_to_null() {
        assert_eq!(Value::from(f64::NAN), Value::Null);
        assert_eq!(Value::from(Some(1.5)), Value::Num(1.5));
        assert_eq!(Value::from(None::<u8>), Value::Null);
    }
}
