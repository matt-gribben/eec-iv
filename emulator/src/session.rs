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
//! matched against the session's strategy ledgers ([`Registry::match_image`]; none until the
//! front end loads a library folder: no ledger is compiled in). Only a ledger verified for the image's strategy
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

use crate::cpu::{Cpu, Event};
use crate::dcl::{self, BlockRec, Dcl, DclError, Numberless, Plan, Slot, Token};
use crate::engine::{DashboardReadings, Control, EngineMode, EngineSim, IgnitionChoice};
use crate::harness::{BenchPlant, InputModel};
use crate::details::{self, LookupKind};
use crate::identity;
use crate::ledger::{Capability, DclProfile, DclRelease, DclReply, DclSti, LedgerMatch, Origin, Pin, Profile, Registry, StrategyLedger};
use crate::library;
use crate::machine_with_rom;
use crate::periph::{HsoEvent, PortChange};
use crate::phase::{self, PhaseProfile, PhaseReadout, PhaseTracker, Sampler, StartPhase};
use crate::power::{self, KeyCommand, KeyPosition, ModulePower, PowerEdge, PowerEvent, Release};
use crate::routine::{self, LogKind, RoutineHost, RoutineRun, RunStatus};
use crate::sto::{self, StoBlock};
use crate::tables::{self, Definition, DefinitionMatch, TableCursor, Width};
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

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
fn map<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// An address as the corpus writes it: `"0x9574"`.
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
            | Command::Readings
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
            | Command::Readings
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
/// The generic PIP pulses per crankshaft revolution, for an image whose ledger says nothing about
/// its engine ([`pips_per_rev_for`]): a V8's 4 (a 4-cylinder engine has 2, a V6 3). `set_pip_rpm`'s
/// `pips_per_rev` overrides it.
pub fn default_pips_per_rev() -> u8 {
    4
}

/// PIP pulses per crankshaft revolution for a PIP generator on an image with `ledger`, for every
/// front end: the engine profile's `pips_per_rev`; else half the ledger's `[features] cylinders`
/// when it is a single count of 4, 6 or 8 (one PIP per cylinder per engine cycle, what the ROM's
/// PIP count per cycle holds); else [`default_pips_per_rev`].
// Gate: CONSUMERS[engine] "session set_pip_rpm default" (cylinders / 2, else 4, without an engine profile).
pub fn pips_per_rev_for(ledger: Option<&StrategyLedger>) -> u8 {
    if let Some(e) = ledger.and_then(|l| l.profile.engine.as_ref()) {
        return e.pips_per_rev;
    }
    let cylinders = ledger.and_then(|l| l.description.feature("cylinders")).and_then(|f| f.v.as_deref()).and_then(|v| v.trim().parse::<u8>().ok());
    match cylinders {
        Some(c @ (4 | 6 | 8)) => c / 2,
        _ => default_pips_per_rev(),
    }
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
/// [`default_pips_per_rev`] pulses per revolution (0 = off), at `sps` states per second.
pub fn pip_half_period(rpm: f64, sps: u64) -> u64 {
    if rpm < 1.0 {
        return 0;
    }
    wave_half_period(rpm / 60.0 * default_pips_per_rev() as f64, sps)
}

/// Half period, in machine states, of a square wave of `hz` (0 = off), at `sps` states per second.
pub fn wave_half_period(hz: f64, sps: u64) -> u64 {
    if hz.is_nan() || hz <= 0.0 {
        return 0;
    }
    (sps as f64 / hz / 2.0).round().max(1.0) as u64
}

// ------------------------------------------------------------------------------ state

/// The model run before every instruction. Concrete, so commands can reach the engine controls.
#[derive(Clone)]
pub enum Plant {
    None,
    Bench(BenchPlant),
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
            Plant::Bench(b) => b.profile().fpm.as_ref().and_then(|f| f.port()).map_or(&[], std::slice::from_ref),
            Plant::Engine(e) => e.cfg.ledger.bench().fpm.as_ref().and_then(|f| f.port()).map_or(&[], std::slice::from_ref),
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
    /// An A/D channel held at fixed counts (an STI grounded on an A/D line), over the plant.
    ad_hold: Option<(u8, u16)>,
}

impl Default for Inputs {
    fn default() -> Inputs {
        // The power-on values of `Periph` (A/D mid-scale, every pin high).
        Inputs { ad: [0x200; 16], hsi: 0xFF, wave_hz: [0.0; 8], pips_per_rev: default_pips_per_rev(), ad_set: 0, hsi_set: false, ad_hold: None }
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

/// The STO line's edges, moved out of the core's LSO or HSO log after every run.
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
    profile: Option<&'a PhaseProfile>,
    sto_line: Option<Pin>,
    since_harvest: u64,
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
            power::slot(&mut st.cpu, &mut st.plant, &mut st.power, Some(&mut sampler), |cpu| {
                st.cursor.observe(cpu);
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
                harvest(st, self.sto_line);
            }
        }
    }
}

/// The loaded image, as given.
struct Image {
    /// The file name (the last component of the path).
    name: String,
    /// The path as the `load` gave it (relative paths are relative to the front end's base).
    path: String,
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
    /// or `Registry::related` when the verified ledger has no definition (a stub) or marks its
    /// definition as known wrong for the image's member (`definition_differs`).
    ledger_match: LedgerMatch,
    /// The definition side of that match.
    matched: DefinitionMatch,
    /// The definition verified for the image's strategy, if any.
    definition: Option<Definition>,
    /// The ledger verified for the image's strategy: its profile gates the strategy-specific
    /// features (see the module docs).
    ledger: Option<&'static StrategyLedger>,
    /// That ledger withholds its definition from this image (F14,
    /// [`StrategyLedger::withholds_definition`]): `has(Definition)` is false although the ledger
    /// declares it.
    definition_withheld: bool,
    /// Where that ledger (or EEC-V group) was found: beside the image's file, in the session's
    /// ledgers, or nowhere ([`library::locate`]).
    located: library::Located,
    /// The start-phase profile from that ledger, or why there is none (no ledger, no `phase`
    /// capability, or an entry that does not resolve). Built at load; a failure does not fail
    /// the load.
    phase_profile: Result<PhaseProfile, String>,
}

impl Image {
    fn profile(&self) -> Option<&'static Profile> {
        self.ledger.map(|l| &l.profile)
    }

    /// Whether the verified ledger declares `c` for this image: `definition` not where the
    /// ledger withholds it (F14).
    fn has(&self, c: Capability) -> bool {
        self.profile().is_some_and(|p| p.has(c)) && !(c == Capability::Definition && self.definition_withheld)
    }

    /// PIP pulses per revolution for `set_pip_rpm` ([`pips_per_rev_for`]).
    fn pips_per_rev(&self) -> u8 {
        pips_per_rev_for(self.ledger)
    }

    /// The STO line (an LSO bit or an HSO channel), when the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        self.profile().and_then(|p| p.self_test.as_ref()).map(|t| t.sto_line)
    }

    fn contains(&self, addr: u16, len: usize) -> bool {
        len > 0 && addr >= self.first && addr as usize + len - 1 <= self.last as usize
    }
}

/// What a `load` makes: the image as given and the machine built from it. They exist together
/// or not at all.
struct Loaded {
    image: Image,
    state: State,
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
    /// The image and its machine, from the first `load` that succeeds. `execute` refuses every
    /// other command before then ([`NO_IMAGE`]), so the commands reach it through
    /// [`Session::loaded`], [`Session::img`] and [`Session::st`].
    loaded: Option<Loaded>,
    snapshots: Vec<(String, State)>,
    /// State-changing commands since the load, as [`Command::to_value`] gives them. Not part of
    /// a snapshot: a restore is itself a logged command.
    log: Vec<Value>,
    log_truncated: bool,
    /// The strategy ledgers images are matched against; `None` is the built-in ones.
    registry: Option<&'static Registry>,
    /// The `ledgers` request that chose `registry` (a directory, or `dir: null` for none), logged
    /// ahead of every `load` so a replay loads the same ledgers. `None` only for a session that
    /// never chose: a plain [`Session::new`] or [`Session::with_registry`].
    ledgers_request: Option<Value>,
    /// The folder relative `load` paths resolve against when the session looks beside the image
    /// for its ledger; `None` is the current directory.
    base: Option<PathBuf>,
}

const NO_IMAGE: &str = "no image loaded (send a load command first)";

fn check(ok: bool, msg: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg()) }
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// A session that matches images against `registry` (a plain session has no ledgers).
    pub fn with_registry(registry: &'static Registry) -> Session {
        Session { registry: Some(registry), ..Session::default() }
    }

    /// The folder a relative `load` path is relative to, for finding the ledger beside the
    /// image (eec-bench's script folder). Not logged: a replay gives its own.
    pub fn set_base(&mut self, base: &Path) {
        self.base = Some(base.to_path_buf());
    }

    /// The strategy ledgers images are matched against.
    pub fn registry(&self) -> &'static Registry {
        self.registry.unwrap_or_else(Registry::empty)
    }

    /// The `ledgers` request: every `<dir>/*/ledger.toml` (`dir` relative to `base`), or no
    /// ledgers with `None`. Only before the first `load`;
    /// every later `load` logs it first (`dir: null` for none, so a replay that started with
    /// another folder drops it), so a replay loads the same set. Responds with the
    /// ledgers and the EEC-V group files (ledger-format.md §14.8), or every refusal.
    pub fn load_ledgers(&mut self, dir: Option<&str>, base: &Path) -> Response {
        check(self.loaded.is_none(), || "load ledgers before the image".into())?;
        let registry = match dir {
            None => Registry::empty(),
            Some(d) => Registry::load_dir(&base.join(d)).map_err(|rs| rs.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n"))?,
        };
        self.registry = dir.map(|_| registry);
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", dir.map_or(Value::Null, Value::from))]));
        let list = registry
            .ledgers
            .iter()
            .map(|l| map([("key", l.key.to_string().into()), ("strategy", l.strategy.clone().into()), ("source", l.source.clone().into()), ("origin", l.origin.name().into())]))
            .collect();
        let groups = registry.groups.iter().map(|g| map([("group", g.group.clone().into()), ("strategy", g.strategy.clone().into()), ("source", g.source.clone().into())])).collect();
        Ok(map([("ledgers", Value::List(list)), ("groups", Value::List(groups))]))
    }

    /// Matches images against `registry`, read from the library folder `dir`, and logs a
    /// `ledgers` request for `dir` ahead of every later `load` as [`Session::load_ledgers`] does,
    /// so a replay loads the same folder. eec-bench's default folder, which it reads tolerantly
    /// ([`Registry::scan_dirs`]) and answers no request for.
    pub fn use_library(&mut self, dir: &str, registry: &'static Registry) {
        self.registry = Some(registry);
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", dir.into())]));
    }

    /// Matches images against no ledgers, and logs a `ledgers` request with `dir: null` ahead of
    /// every later `load`, so a replay of the log also has none whatever folder the replaying
    /// session started with. eec-bench's `--no-ledgers`, an empty `EEC_LEDGERS_DIR`, or no
    /// default folder found.
    pub fn use_no_ledgers(&mut self) {
        self.registry = None;
        self.ledgers_request = Some(map([("cmd", "ledgers".into()), ("dir", Value::Null)]));
    }

    /// The `ledger` response (`docs/plans/ledger-format.md` §8): the verified ledger's key,
    /// strategy, names, source, how the image matched, the member image it is, its capabilities,
    /// conflicts and the whole file as a tree. With no verified ledger every field is null except
    /// `match` (and `related`, the key of a related ledger), and `capabilities` is empty.
    pub fn ledger_value(&self) -> Response {
        let img = self.image().ok_or(NO_IMAGE)?;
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
                ("origin", Value::Null),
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
        let mut out = vec![
            ("key".to_string(), get("key")),
            ("strategy".into(), get("strategy")),
            ("short_name".into(), get("short_name")),
            ("source".into(), get("source")),
            ("origin".into(), get("origin")),
        ];
        // An extends ledger only (§4.21): every other response keeps its keys.
        if let Some(x) = summary.get("extends") {
            out.push(("extends".into(), x.clone()));
        }
        out.extend([
            ("match".to_string(), match_value(&img.matched)),
            ("related".into(), related),
            ("member".into(), member.into()),
            ("capabilities".into(), get("capabilities")),
            ("conflicts".into(), get("conflicts")),
            ("file".into(), get("file")),
        ]);
        Ok(Value::Map(out))
    }

    /// The `ledger_write` response (ledger-format.md §14.12): writes a ledger beside the loaded
    /// image's file, the load path resolved against `base`, with [`library::write_ledger_for`]
    /// over the session's ledgers: an extends ledger when they know the image's strategy (or
    /// EEC-V group), else a base ledger (always, with `force_base`). Refused when the file is
    /// not there or no longer holds the loaded bytes, and when a ledger is already beside it.
    /// Not logged: it changes no session state.
    pub fn write_ledger(&self, force_base: bool, base: &Path) -> Response {
        let img = self.image().ok_or(NO_IMAGE)?;
        let rom = base.join(&img.path);
        let on_disk = std::fs::read(&rom).map_err(|e| format!("ledger_write needs the loaded image's file: {}: {e}", rom.display()))?;
        check(on_disk == img.bytes, || format!("ledger_write: {} no longer holds the loaded image", rom.display()))?;
        let w = library::write_ledger_for(&rom, &img.bytes, &library::RegistryLibrary(self.registry()), force_base)?;
        Ok(map([("path", w.path.display().to_string().into()), ("form", w.form.name().into()), ("origin", Origin::Written.name().into())]))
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
        self.need_of(self.img(), c, what, hint)
    }

    /// [`Session::need`] for `img`, which `load` asks of before the session holds it.
    fn need_of(&self, img: &Image, c: Capability, what: &str, hint: &str) -> Result<&'static Profile, String> {
        match img.profile() {
            Some(p) if p.has(c) => Ok(p),
            _ => Err(self.registry().refusal(c, what, &img.matched.describe(), hint)),
        }
    }

    /// Runs one command. A state-changing command that succeeds is added to the command log
    /// (a `load` starts a new log).
    pub fn execute(&mut self, cmd: Command) -> Response {
        let logged = cmd.changes_state().then(|| cmd.to_value());
        let is_load = matches!(cmd, Command::Load { .. });
        let r = self.dispatch(cmd);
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
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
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
            Command::Readings => self.readings_value(),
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

    /// The image and its machine, for a command: `execute` has refused it without them.
    fn loaded(&self) -> &Loaded {
        self.loaded.as_ref().expect("checked by execute")
    }

    fn loaded_mut(&mut self) -> &mut Loaded {
        self.loaded.as_mut().expect("checked by execute")
    }

    fn st(&self) -> &State {
        &self.loaded().state
    }

    fn st_mut(&mut self) -> &mut State {
        &mut self.loaded_mut().state
    }

    fn img(&self) -> &Image {
        &self.loaded().image
    }

    /// The loaded image, if there is one (for what may be asked before a `load`).
    fn image(&self) -> Option<&Image> {
        self.loaded.as_ref().map(|l| &l.image)
    }

    /// The machine and its history, if an image is loaded.
    fn state(&self) -> Option<&State> {
        self.loaded.as_ref().map(|l| &l.state)
    }

    /// The machine, for front ends and tests that need more than the commands give.
    pub fn cpu(&self) -> Option<&Cpu> {
        self.state().map(|s| &s.cpu)
    }

    /// The engine simulator, while it is the plant.
    pub fn engine(&self) -> Option<&EngineSim> {
        match &self.state()?.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }

    /// The image as loaded with the current edits applied, in the loaded file's layout. With no
    /// edits it is byte-identical to the file.
    pub fn current_image(&self) -> Option<Vec<u8>> {
        let Loaded { image: img, state: st } = self.loaded.as_ref()?;
        let mut out = img.bytes.clone();
        for a in img.first..=img.last {
            out[img.offset + (a - img.first) as usize] = st.cpu.bus.mem[a as usize];
        }
        Some(out)
    }

    /// Emulated seconds since the machine was built (load or reset).
    pub fn now_s(&self) -> f64 {
        self.state().map_or(0.0, |s| s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64)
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
        // The ledger beside the image's file, else the session's ledger of its key (or EEC-V
        // group): ledger-format.md §5.1.
        let registry = self.registry();
        let file = self.base.as_deref().map_or_else(|| PathBuf::from(&path), |b| b.join(&path));
        let located = library::locate_probe(Some(&file), &library::Probe::with_identity(&bytes, &id), &library::RegistryLibrary(registry));
        let ledger = located.ledger();
        // A verified ledger with no definition (a stub: identity and vehicle data only) leaves the
        // definition side as it is without it: related to the nearest other ledger, or none
        // (ledger-format.md §14.7). So does an image whose ledger withholds the definition from
        // it (`definition_differs`, §4.2, §5.2, F14): it is served no definition, and `info`'s
        // capabilities leave `definition` out (`Image::has`).
        let withheld = ledger.is_some_and(|l| l.withholds_definition(&bytes, &id.calibration.to_string()));
        let ledger_match = match ledger {
            Some(l) if l.definition.is_some() && !withheld => LedgerMatch::Verified(l),
            _ => registry.related(&cpu.bus, &map, &id),
        };
        let matched = DefinitionMatch::from_ledger_match(&ledger_match);
        let definition = matched.clone().verified();
        let cursor = TableCursor::for_image(&cpu.bus);
        let image = Image {
            name,
            path,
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
            definition_withheld: withheld,
            located,
            phase_profile: ledger.ok_or_else(|| "no strategy ledger".to_string()).and_then(PhaseProfile::from_ledger),
        };
        let outputs = OutputHistory::after_power(cpu.bus.periph.hso_fired);
        let inputs = Inputs { pips_per_rev: image.pips_per_rev(), ..Inputs::default() };
        // The key On, powered. With a Keep-Alive Memory range the key can power the module off;
        // without one it never powers off (nothing says which RAM would survive).
        let power = ModulePower::new(self.kam_of(&image).ok());
        let mut st = State { cpu, plant: Plant::None, cursor, inputs, sto: StoTrack::default(), outputs, edits: Vec::new(), link: None, power, phase: PhaseTracker::default() };
        after_power(&mut st);
        // The image and its machine replace the old ones together.
        self.loaded = Some(Loaded { image, state: st });
        self.snapshots.clear();
        Ok(self.info())
    }

    fn reset(&mut self) -> Response {
        let mut cpu = machine_with_rom(&self.img().bytes)?;
        let st = &mut self.loaded.as_mut().ok_or(NO_IMAGE)?.state;
        // A reset rebuilds the machine, not its crystal.
        cpu.bus.periph.states_per_second = st.cpu.states_per_second();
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
        self.kam_of(self.img())
    }

    /// [`Session::kam`] for `img`, which `load` asks of before the session holds it.
    fn kam_of(&self, img: &Image) -> Result<RangeInclusive<u16>, String> {
        // Gate: CONSUMERS[key_cycle] "session key_cycle".
        let p = self.need_of(img, Capability::KeyCycle, "key_cycle", "; use reset")?;
        Ok(p.key_cycle.as_ref().expect("declared").kam.clone())
    }

    /// PIP pulses per revolution for `set_pip_rpm`: the loaded image's ([`Image::pips_per_rev`]).
    fn pips_per_rev_default(&self) -> u8 {
        self.image().map_or_else(default_pips_per_rev, Image::pips_per_rev)
    }

    /// The STO line (an LSO bit or an HSO channel), when the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        self.image().and_then(Image::sto_line)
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
            ("ledger_source", img.located.source().into()),
            ("ledger_state", img.located.state().into()),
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
        self.state().map(|s| &s.power)
    }

    /// The same, to change what no command sets (a test's brown-out threshold).
    pub fn power_mut(&mut self) -> Option<&mut ModulePower> {
        self.loaded.as_mut().map(|l| &mut l.state.power)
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
                let second = self.st().cpu.states_per_second();
                self.advance(RunLimit { end: Some(deadline + second), key_back: true, ..RunLimit::default() });
            }
            let st = self.st();
            let started = st.plant.running();
            let back = st.power.events().iter().rev().find_map(|e| match *e {
                PowerEvent::Key { state, from: KeyPosition::Start, to: KeyPosition::On } if state >= t0 => Some(state),
                _ => None,
            });
            let sps = st.cpu.states_per_second();
            let crank_s = back.map(|b| (b - t0) as f64 / sps as f64);
            let transitions: Vec<Value> = st.phase.since_state(t0).map(|&(s, p)| transition(s, p, sps)).collect();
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
                let st = self.st();
                let list = st.phase.since_power_on(&st.power, st.cpu.states_per_second()).into_iter().map(|(t, p)| map([("t", t.into()), ("phase", p.name().into())])).collect();
                m.push(("transitions".into(), Value::List(list)));
            }
        }
        Ok(v)
    }

    // -------------------------------------------------------------------------- running

    /// Runs slot by slot ([`power::slot`]: the plant, the key and the module's power, then the
    /// table cursor and the instruction, or unpowered time) until `limit` says stop.
    fn advance(&mut self, limit: RunLimit) -> RunTotals {
        let Loaded { image, state: st } = self.loaded_mut();
        let sto_line = image.sto_line();
        let profile = image.phase_profile.as_ref().ok();
        let start = st.cpu.states;
        let mut t = RunTotals::default();
        let mut since_harvest = 0u64;
        loop {
            if limit.end.is_some_and(|e| st.cpu.states >= e) || limit.max.is_some_and(|m| t.instructions >= m) || limit.key_back && st.power.key() != KeyPosition::Start {
                break;
            }
            // The same order as harness::run_seconds (and the UI): the plant, then the cursor
            // (read-only), then the instruction.
            let slot = {
                let mut sampler = Sampler { tracker: &mut st.phase, profile };
                power::slot(&mut st.cpu, &mut st.plant, &mut st.power, Some(&mut sampler), |cpu| {
                    st.cursor.observe(cpu);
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
                    harvest(st, sto_line);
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
        harvest(st, sto_line);
        t.states = st.cpu.states - start;
        t
    }

    /// Runs `seconds` of emulated time, ending where [`ModulePower::run_end`] says (so runs
    /// sliced finer end where one run would, as `harness::run_seconds_powered` does).
    fn advance_seconds(&mut self, seconds: f64) -> RunTotals {
        let st = self.st();
        let end = st.power.run_end(st.cpu.states, seconds, st.cpu.states_per_second());
        let t = self.advance(RunLimit { end: Some(end), ..RunLimit::default() });
        let st = self.st_mut();
        let left = st.cpu.states;
        st.power.ran(left, end);
        t
    }

    fn run(&mut self, len: RunLength) -> Response {
        let t = match len {
            RunLength::Seconds(s) => {
                check(s.is_finite() && s > 0.0 && s <= MAX_RUN_SECONDS, || format!("seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
                self.advance_seconds(s)
            }
            RunLength::Instructions(n) => {
                check(n > 0 && n <= MAX_RUN_INSTRUCTIONS, || format!("instructions must be 1 to {MAX_RUN_INSTRUCTIONS}"))?;
                // Unpowered time runs no instructions (build plan D20).
                check(self.st().power.module_on(), || "the ECU is unpowered; run by seconds".into())?;
                self.advance(RunLimit { max: Some(n), ..RunLimit::default() })
            }
        };
        let st = self.st();
        let mut out = vec![
            ("instructions", t.instructions.into()),
            ("seconds", (t.states as f64 / st.cpu.states_per_second() as f64).into()),
            ("watchdog_resets", t.watchdog_resets.into()),
            ("illegal", t.illegal.into()),
            ("first_illegal", t.first_illegal.map_or(Value::Null, |(a, op)| map([("addr", hex(a)), ("opcode", op.into())]))),
            ("time_s", self.now_s().into()),
            ("pc", hex(st.cpu.pc)),
        ];
        if t.stopped_unpowered {
            out.push(("stopped", "unpowered".into()));
        }
        Ok(map_vec(out))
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
        let sps = self.st().cpu.states_per_second();
        check((1..=16).contains(&ppr), || "pips_per_rev must be 1-16 (a V8 has 4, a V6 3, a four-cylinder 2)".into())?;
        let st = self.st_mut();
        check(st.plant.driven_hsi() & 1 == 0, || "the plant drives PIP (HSI0); use the engine command instead".into())?;
        // Below 1 RPM the wave is off, as before pips_per_rev existed.
        let hz = if rpm < 1.0 { 0.0 } else { rpm / 60.0 * ppr as f64 };
        st.inputs.wave_hz[0] = hz;
        st.inputs.pips_per_rev = ppr;
        apply_inputs(st);
        Ok(map([("rpm", rpm.into()), ("pips_per_rev", ppr.into()), ("hz", hz.into()), ("half_period_states", wave_half_period(hz, sps).into())]))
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
                    ("hz", (p.states_per_second as f64 / (2.0 * half as f64)).into()),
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
        let sto_line = self.sto_line();
        let st = self.st_mut();
        harvest(st, sto_line);
        let sps = st.cpu.states_per_second() as f64;
        let secs = |s: u64| Value::from(s as f64 / sps);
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
            match &mut st.plant {
                Plant::Engine(e) => {
                    // The engine leaves: stop its crank signal and road-speed pulses.
                    e.key_off(&mut st.cpu);
                    st.cpu.bus.periph.set_hsi_square_wave(e.cfg.ledger.engine().vss_hsi, 0);
                }
                // The bench leaves: its IDM heartbeat stops.
                Plant::Bench(b) => b.leave(&mut st.cpu),
                Plant::None => {}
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
                    Plant::Bench(BenchPlant::from_profile(bench))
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
        Ok(engine_status(e, Some(DashboardReadings::read_with(e.cfg.ledger.dashboard(), None, &st.cpu).spark_adv)))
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
        self.loaded_mut().state = s;
        Ok(map([("name", name.into()), ("time_s", self.now_s().into()), ("edits", self.st().edits.len().into())]))
    }

    fn snapshot_list(&self) -> Value {
        let list = self
            .snapshots
            .iter()
            .map(|(n, s)| {
                map([
                    ("name", n.clone().into()),
                    ("time_s", (s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64).into()),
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
        let t = |s: &State| s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64;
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

    // Gate: CONSUMERS[definition] "session lookups" (names from the verified definition only).
    fn lookups(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let def = img.definition.as_ref();
        let sps = st.cpu.states_per_second() as f64;
        let secs = |state: u64| Value::from(state as f64 / sps);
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
    /// map, identity and verified ledger, whose table and curve entries are left out when the
    /// ledger withholds its definition from the image (F14).
    fn details_scope(&self) -> details::Scope<'_> {
        let (img, st) = (self.img(), self.st());
        details::Scope { cpu: &st.cpu, cursor: &st.cursor, code: &img.code, identity: &img.identity, ledger: img.ledger, definition_withheld: img.definition_withheld, image: &img.name }
    }

    fn lookup_details(&self, addr: u16, kind: Option<LookupKind>) -> Result<details::Details, String> {
        details::details(&self.details_scope(), addr, kind)
    }

    // Gate: CONSUMERS[definition] "session undefined" (undefined against the verified definition).
    fn undefined(&self, with_details: bool) -> Value {
        let (img, st) = (self.img(), self.st());
        let scope = self.details_scope();
        let list: Vec<Value> = details::undefined(&st.cursor, img.definition.as_ref())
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
        let Some(d) = img.definition.as_ref() else {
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

    fn readings_value(&self) -> Response {
        // Gate: CONSUMERS[dashboard] "session readings".
        let p = self.need(Capability::Dashboard, "readings", "")?;
        let d = p.dashboard.as_ref().expect("declared");
        let phase = self.image().and_then(|i| i.phase_profile.as_ref().ok());
        let r = DashboardReadings::read_with(d, phase, &self.st().cpu);
        Ok(map([
            ("rpm", r.rpm.into()),
            ("cranking", r.cranking.into()),
            ("underspeed", r.underspeed.into()),
            ("synced", r.synced.into()),
            // null where the profile maps no sequential-fuel flag (§4.13).
            ("fuel_in_sync", if d.fuel_in_sync.is_some() { r.fuel_in_sync.into() } else { Value::Null }),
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
        let Some(line) = self.sto_line() else { return Vec::new() };
        let order = self.image().and_then(Image::profile).and_then(|p| p.self_test.as_ref()).map_or([1, 2, 3], |t| t.fast_digit_order);
        let st = self.st_mut();
        harvest(st, Some(line));
        let now = st.cpu.bus.periph.states;
        let mut blocks = sto::decode_ordered(&sto::pulses(&st.sto.edges, sto_edge_bit(line), 0, st.sto.gap.unwrap_or(now), st.cpu.states_per_second()), order);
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
        let Loaded { image, state: st } = self.loaded_mut();
        let sto_line = image.sto_line();
        let profile = image.phase_profile.as_ref().ok();
        let mut link = st.link.take().expect("checked by the caller");
        let r = {
            let mut m = Stepper { st: &mut *st, profile, sto_line, since_harvest: 0 };
            f(&mut link.client, &mut m)
        };
        harvest(st, sto_line);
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
                let sps = self.st().cpu.states_per_second();
                let (reply, err) = self.with_dcl(|d, m| {
                    let seen = d.host.uart_rx.len();
                    if let Err(e) = d.send_uart(m, &bytes) {
                        return (Vec::new(), Some(e));
                    }
                    d.run_for(m, (listen_s * sps as f64) as u64);
                    (d.host.uart_rx[seen..].to_vec(), None)
                });
                let reply = reply.iter().map(|&(at, b)| map([("time_s", (at as f64 / sps as f64).into()), ("byte", b.into())])).collect();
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
        match &mut self.loaded.as_mut()?.state.plant {
            Plant::Engine(e) => Some(e),
            _ => None,
        }
    }
    // Gate: CONSUMERS[dashboard] "RoutineHost::readings".
    fn readings(&self) -> Option<DashboardReadings> {
        let Loaded { image, state } = self.loaded.as_ref()?;
        let d = image.profile()?.dashboard.as_ref()?;
        // An unpowered module has no readings (its RAM is lost), not zeros.
        Some(state).filter(|s| s.power.module_on()).map(|s| DashboardReadings::read_with(d, image.phase_profile.as_ref().ok(), &s.cpu))
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::set_sti": a no-op without a self-test profile.
    fn set_sti(&mut self, grounded: bool) {
        let Some(Loaded { image, state: st }) = self.loaded.as_mut() else { return };
        let Some(t) = image.profile().and_then(|p| p.self_test.as_ref()) else { return };
        st.inputs.hsi = t.apply_sti(&mut st.cpu.bus.periph, st.inputs.hsi, grounded);
        st.inputs.ad_hold = st.cpu.bus.periph.ad_hold;
        apply_inputs(st);
    }
    // Gate: CONSUMERS[key_cycle] "RoutineHost::key_cycle" (through the session key_cycle gate).
    fn key_cycle(&mut self) -> Result<(), String> {
        if self.loaded.is_none() {
            return Err(NO_IMAGE.into());
        }
        Session::key_cycle(self)
    }
    // Gate: CONSUMERS[self_test] "RoutineHost::codes" (through sto_blocks).
    fn codes(&mut self) -> Vec<StoBlock> {
        if self.loaded.is_none() {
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
        if self.loaded.is_none() {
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
        let Loaded { image: img, state: st } = self.loaded.as_ref()?;
        Some(phase::read(img.phase_profile.as_ref().ok(), &st.cpu, &st.power, st.plant.engine()))
    }
    /// The phase changes the session keeps, across power cycles, as (emulated seconds, phase).
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.state().map_or_else(Vec::new, |st| st.phase.all(st.cpu.states_per_second()))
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

/// One phase change as responses show it: `{t, phase}`, `t` in emulated seconds at `sps` states
/// per second.
fn transition(state: u64, p: StartPhase, sps: u64) -> Value {
    map([("t", (state as f64 / sps as f64).into()), ("phase", p.name().into())])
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
/// rate changes), and the pin levels on pins no generator drives. The bench's IDM heartbeat and
/// rest-low lines are its own (`BenchPlant::owned_hsi`), so they are left to it. With unchanged
/// inputs it changes nothing.
fn apply_inputs(st: &mut State) {
    let owned_ad = st.plant.owned_ad();
    let owned_hsi = st.plant.owned_hsi();
    let mut want_half = [0u64; 8];
    for (half, &hz) in want_half.iter_mut().zip(&st.inputs.wave_hz) {
        *half = wave_half_period(hz, st.cpu.states_per_second());
    }
    if let Plant::Bench(b) = &st.plant {
        want_half[b.profile().bp_hsi as usize] = b.profile().bp_half_period_states;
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

/// Moves the core's LSO and HSO logs into the output history and the STO line's edges (from the
/// self-test profile: an LSO bit, or an HSO channel's commands) into the STO record, then
/// empties both core logs. Runs at least every [`HARVEST_EVERY`] instructions, so neither core
/// log fills (the LSO log holds 100,000 changes, the HSO log 10,000 commands). If the HSO log did
/// fill (`hso_lost` grew), an HSO line's record stops at its last logged command.
// Gate: CONSUMERS[self_test] "session STO harvest" (no STO record without a self-test profile).
fn harvest(st: &mut State, sto: Option<Pin>) {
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

/// The bit of an STO record's edges that carries the line: the LSO bit as logged, bit 0 for an
/// HSO line ([`sto::hso_changes`]).
fn sto_edge_bit(line: Pin) -> u8 {
    match line {
        Pin::Lso(b) => b,
        _ => 0,
    }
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
    // `selector` is the selector byte as read, absent when the profile has no selector;
    // `hphidres` is GUFB's name for it, kept for readers of that key.
    let selector_id = e.ignition_selector_id();
    let mut v: Vec<(&str, Value)> = vec![("kind", st.kind.name().into()), ("choice", e.ctl.ignition.name().into()), ("from_calibration", src.from_calibration.into())];
    if selector_id.is_some() {
        v.push(("selector", src.selector.into()));
    }
    if selector_id == Some("hphidres") {
        v.push(("hphidres", src.selector.into()));
    }
    v.extend([
        ("pipsc", src.pipsc.into()),
        ("pipsc_ignored", src.pipsc_ignored.into()),
        ("cylinders", g.cylinders().into()),
        ("pips_per_rev", g.pips_per_rev().into()),
        ("firing_order", g.firing_order.clone().into()),
        ("spark_only", (g.cylinders() as usize != e.fuelled_cylinders()).into()),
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
    ]);
    map_vec(v)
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
        e.set_mode(m);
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
        ("mode", mode_name(e.mode()).into()),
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
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), wave_half_period(75.0, s.cpu().unwrap().states_per_second()));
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

    /// With the repository's ledgers, a synthetic image's refusals name the strategy that has
    /// each profile (GUFB (A9L)).
    #[test]
    fn a9l_only_commands_refuse_other_images() {
        let mut s = Session::with_registry(crate::library::tests::library());
        s.execute(Command::Load { path: "synthetic".into(), image: synthetic() }).unwrap();
        for c in [Command::KeyCycle, Command::Readings, Command::Codes, Command::Plant(PlantKind::Engine), Command::Plant(PlantKind::Bench)] {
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
        assert_eq!(s.cpu().unwrap().bus.periph.hsi_square_wave(0), pip_half_period(1500.0, s.cpu().unwrap().states_per_second()));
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
