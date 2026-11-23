//! JSON-lines front end to the `eec-emu` command layer (`eec_emu::session`).
//!
//! One JSON object per line in, one per line out. `{"cmd":"run","seconds":2}` becomes
//! [`Command::Run`]; the [`Response`] comes back as `{"ok":true,"cmd":"run",...}` or
//! `{"ok":false,"cmd":"run","error":"..."}`. The protocol and every command are documented in
//! `emulator/bench/README.md`.
//!
//! The mapping lives here (not in the core) so the core keeps no dependencies. The core writes a
//! command back as a request ([`Command::to_value`]), which is what the command log holds; this
//! crate turns that into JSON with [`to_json`], and [`replay`] runs a saved log. [`COMMANDS`] is
//! the one table of commands and their fields: the parser checks every field against it, and
//! `help` prints it, so the two cannot drift. The future MCP server can reuse [`parse_command`],
//! [`to_json`] and [`COMMANDS`].

use eec_emu::debug::WatchOn;
use eec_emu::engine::{EngineMode, IgnitionChoice};
use eec_emu::power::KeyPosition;
use eec_emu::session::{image_hash, Command, DclMessage, EngineSettings, PlantKind, Response, RoutineSource, RunLength, Session, Value, CURRENT};
use serde_json::{Map, Number, Value as Json};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------------------ the command table

/// Whether a request must give a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Required,
    Optional,
    /// Exactly one of the command's `OneOf` fields.
    OneOf,
}

impl Need {
    pub fn name(self) -> &'static str {
        match self {
            Need::Required => "required",
            Need::Optional => "optional",
            Need::OneOf => "exactly one of these",
        }
    }
}

/// One field of a request.
#[derive(Clone, Copy, Debug)]
pub struct FieldSpec {
    pub name: &'static str,
    /// The value it takes, in words (`"address"`, `"number 0-100"`, ...).
    pub kind: &'static str,
    pub need: Need,
    pub about: &'static str,
}

/// One command: its name, what it does, and its fields.
#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub about: &'static str,
    pub fields: &'static [FieldSpec],
}

impl CommandSpec {
    /// `"takes: addr (required), len (optional)"`, for error messages.
    pub fn usage(&self) -> String {
        if self.fields.is_empty() {
            return format!("{} takes no fields", self.name);
        }
        let list: Vec<String> = self.fields.iter().map(|f| format!("{} ({})", f.name, f.need.name())).collect();
        format!("{} takes: {}", self.name, list.join(", "))
    }

    fn field(&self, name: &str) -> Option<&FieldSpec> {
        self.fields.iter().find(|f| f.name == name)
    }
}

const fn f(name: &'static str, kind: &'static str, need: Need, about: &'static str) -> FieldSpec {
    FieldSpec { name, kind, need, about }
}

use Need::{OneOf, Optional, Required};

const ADDR: &str = "address: a number or a \"0x\" hex string";
const BYTES: &str = "bytes: an array of numbers or a hex string such as \"40 41\"";

/// Every command, in the order the README documents them. `help` prints this table.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "help",
        about: "Lists every command with its fields (works before an image is loaded).",
        fields: &[f("command", "string", Optional, "one command to describe")],
    },
    CommandSpec {
        name: "load",
        about: "Loads an image (32, 56 or 64 KB); clears the plant, inputs, edits, snapshots and the command log.",
        fields: &[
            f("path", "string", Required, "file to load; relative to the script (or replay file) directory, else the working directory"),
            f("image_hash", "string", Optional, "the file's hash as the command log writes it (\"fnv1a64:...\"); a different file is refused"),
        ],
    },
    CommandSpec { name: "info", about: "The image (identity, definition, hooks) and the machine.", fields: &[] },
    CommandSpec { name: "reset", about: "Power-on reset: rebuilt from the image with the edits re-applied; inputs and plant stay.", fields: &[] },
    CommandSpec { name: "key_cycle", about: "Key off and on keeping Keep-Alive Memory (needs a key-cycle profile).", fields: &[] },
    CommandSpec {
        name: "key",
        about: "Turns the ignition key. Start springs back to on, so it takes one of hold_s, hold, release or until, and needs the engine plant; off and acc power the module off (they need a key-cycle profile).",
        fields: &[
            f("position", "\"off\", \"acc\", \"on\" (or \"run\") or \"start\"; also \"i\", \"ii\", \"iii\"", Required, "the key position"),
            f("hold_s", "number, 0 or more", Optional, "start: back to on after this many emulated seconds"),
            f("hold", "true or false", Optional, "start: held until the next key command"),
            f("release", "\"running\"", Optional, "start: back to on when the engine runs, or after max_s"),
            f("until", "\"running\"", Optional, "start: as release, and runs the machine until the key is back; responds with the phase changes"),
            f("max_s", "number, more than 0, at most 3600", Optional, "with release or until; default 10"),
        ],
    },
    CommandSpec {
        name: "phase",
        about: "The start phase, from the strategy's RAM through its phase profile (estimated from the plant or the module's power without one), with the closed-loop checklist.",
        fields: &[f("history", "true or false", Optional, "also the phase changes since the module last powered up")],
    },
    CommandSpec {
        name: "run",
        about: "Runs for emulated seconds or a number of instructions.",
        fields: &[f("seconds", "number, more than 0, at most 3600", OneOf, "emulated seconds"), f("instructions", "integer 1-2000000000", OneOf, "instructions")],
    },
    CommandSpec {
        name: "set_ad",
        about: "Sets an A/D input (10-bit counts).",
        fields: &[f("channel", "integer 0-15", Required, "A/D channel"), f("counts", "integer 0-1023", Required, "the reading")],
    },
    CommandSpec { name: "set_hsi", about: "Sets the HSI pin levels (bit n = HSIn, 1 = high).", fields: &[f("pins", "integer 0-255", Required, "pin levels")] },
    CommandSpec {
        name: "set_pip_rpm",
        about: "A PIP square wave on HSI0 for an engine speed.",
        fields: &[f("rpm", "number 0-20000", Required, "engine RPM; 0 = off"), f("pips_per_rev", "integer 1-16", Optional, "PIP pulses per revolution; default: the engine profile's, else 4 (a V8)")],
    },
    CommandSpec {
        name: "set_hsi_wave",
        about: "A square wave on any HSI pin the plant does not drive.",
        fields: &[f("pin", "integer 0-7", Required, "HSI pin"), f("hz", "number 0-10000", Required, "frequency; 0 = off")],
    },
    CommandSpec { name: "inputs", about: "The inputs as set and as the module sees them: A/D, HSI levels, square waves, input ports.", fields: &[] },
    CommandSpec {
        name: "outputs",
        about: "The module's recent outputs: LSO port changes and HSO commands, newest last.",
        fields: &[f("last", "integer 0-16384", Optional, "how many of each; default 100")],
    },
    CommandSpec { name: "plant", about: "What the module is plugged into.", fields: &[f("plant", "\"none\", \"bench\" or \"engine\"", Required, "bench needs a bench profile, engine an engine profile")] },
    CommandSpec {
        name: "engine",
        about: "Changes the simulated engine's controls and reports its state (engine plant only).",
        fields: &[
            f("mode", "\"off\", \"crank\" or \"run\"", Optional, "the key and starter"),
            f("hold", "true or false", Optional, "hold the RPM at rpm (a dyno)"),
            f("rpm", "number 0-10000", Optional, "target RPM with hold, and the cranking speed"),
            f("throttle", "number 0-100", Optional, "percent"),
            f("brake", "number 0-100", Optional, "percent"),
            f("gear", "integer 0-5", Optional, "0 = neutral"),
            f("mph", "number 0-200", Optional, "roller speed with hold"),
            f("ambient", "number -40 to 60", Optional, "ambient air, °C"),
            f("temperature", "number -40 to 130", Optional, "coolant and intake air, °C"),
            f("warmup_rate", "number 0-1000", Optional, "multiplies the thermal model's time"),
            f("ignition", "\"auto\", \"tfi\", \"edis-4\", \"edis-6\" or \"edis-8\"", Optional, "the ignition module; auto: from the strategy's ignition selector"),
            f("spark_out_open", "true or false", Optional, "the module's spark output (SPOUT or SAW) disconnected"),
            f("coil_open", "integer 0-15", Optional, "open coils, bit n = coil n (A = bit 0); only coils the ignition has"),
            f("signature_pip", "true or false", Optional, "cylinder 1's PIP narrow, once per engine cycle (default true)"),
            f("coolant", "number -40 to 130", Optional, "coolant alone, °C, after temperature"),
            f("intake_air", "number -40 to 130", Optional, "intake air alone, °C, after temperature"),
        ],
    },
    CommandSpec {
        name: "read",
        about: "Reads memory without side effects.",
        fields: &[f("addr", ADDR, Required, "start"), f("len", "integer 1-4096", Optional, "bytes; default 1")],
    },
    CommandSpec { name: "read_word", about: "Reads a 16-bit little-endian word.", fields: &[f("addr", ADDR, Required, "address")] },
    CommandSpec {
        name: "write_ram",
        about: "Writes RAM (0x0010 up to the ROM); not recorded as an edit.",
        fields: &[f("addr", ADDR, Required, "start"), f("bytes", BYTES, Required, "1-4096 bytes")],
    },
    CommandSpec {
        name: "poke_cal",
        about: "A calibration edit: changes ROM bytes in the loaded image, recorded with the old bytes.",
        fields: &[f("addr", ADDR, Required, "start"), f("bytes", BYTES, Required, "1-4096 bytes")],
    },
    CommandSpec { name: "edits", about: "Lists the calibration edits.", fields: &[] },
    CommandSpec { name: "undo_edits", about: "Undoes edits, newest first.", fields: &[f("last", "integer", Optional, "how many; default all")] },
    CommandSpec {
        name: "snapshot",
        about: "Saves the whole session state under a name (a name in use is replaced).",
        fields: &[f("name", "string, 1-64 characters, not \"current\"", Required, "snapshot name")],
    },
    CommandSpec { name: "restore", about: "Returns to a snapshot.", fields: &[f("name", "string", Required, "snapshot name")] },
    CommandSpec { name: "drop_snapshot", about: "Deletes a snapshot.", fields: &[f("name", "string", Required, "snapshot name")] },
    CommandSpec { name: "snapshots", about: "Lists the snapshots.", fields: &[] },
    CommandSpec {
        name: "diff",
        about: "RAM bytes that differ between two snapshots, or a snapshot and the machine now.",
        fields: &[f("a", "string", Required, "snapshot name"), f("b", "string", Optional, "snapshot name, or \"current\" (the default)")],
    },
    CommandSpec { name: "lookups", about: "Every table and function lookup since the last load, reset or key cycle.", fields: &[] },
    CommandSpec {
        name: "lookup_details",
        about: "Everything known about one table or curve the strategy reads (or the ledger defines), to define it from: layout, raw cells, call sites with their code and argument sources, stores after each call, and a ledger entry template; `text` is the same as Markdown.",
        fields: &[f("addr", ADDR, Required, "table or curve address"), f("kind", "\"table\" or \"function\"", Optional, "needed only where a table and a curve share the address")],
    },
    CommandSpec {
        name: "undefined",
        about: "The lookups read since the last load, reset or key cycle that the verified definition does not have (every one, with no definition), with the return addresses of their calls.",
        fields: &[f("details", "true or false", Optional, "include each one's lookup_details; default false")],
    },
    CommandSpec { name: "definition", about: "The definition of the ledger verified for the image's strategy (its tables and functions, with what the run confirmed) and how the image matched.", fields: &[] },
    CommandSpec {
        name: "table_cells",
        about: "A 2-D table as raw byte cells, row-major.",
        fields: &[
            f("addr", ADDR, Required, "table address"),
            f("rows", "integer 1-64", Required, "rows"),
            f("cols", "integer 1-64", Required, "columns"),
            f("signed", "true or false", Optional, "default false"),
        ],
    },
    CommandSpec {
        name: "function_points",
        about: "A 1-D function as raw (X, Y) pairs, X ascending.",
        fields: &[
            f("addr", ADDR, Required, "function address"),
            f("word", "true or false", Optional, "16-bit pairs; default false (bytes)"),
            f("x_signed", "true or false", Optional, "default false"),
            f("y_signed", "true or false", Optional, "default false"),
        ],
    },
    CommandSpec {
        name: "disassemble",
        about: "Disassembles instructions (SAD listing syntax).",
        fields: &[f("addr", ADDR, Required, "start"), f("count", "integer 1-1000", Optional, "instructions; default 20")],
    },
    CommandSpec {
        name: "program",
        about: "The program database's summary: counts, base registers, lookup routines and roots (8061 images).",
        fields: &[],
    },
    CommandSpec { name: "functions", about: "Every function the program database found, by entry.", fields: &[] },
    CommandSpec {
        name: "function",
        about: "One function by its entry: blocks, calls, callers, pushes, dispatches, and the memory it reads and writes.",
        fields: &[f("addr", ADDR, Required, "the function's entry")],
    },
    CommandSpec {
        name: "xrefs",
        about: "References to an address range, and those the instruction at addr makes.",
        fields: &[f("addr", ADDR, Required, "first address"), f("len", "integer 1-65535", Optional, "bytes; default 1")],
    },
    CommandSpec { name: "ram_vars", about: "Every RAM, register and SFR address the code accesses, with widths, readers and writers.", fields: &[] },
    CommandSpec { name: "cal_reads", about: "Calibration addresses the code reads through a resolved address: scalars and flags.", fields: &[] },
    CommandSpec {
        name: "coverage",
        about: "How much of the program the runs since the load executed.",
        fields: &[f("details", "true or false", Optional, "include the unreached functions and lookup calls; default false")],
    },
    CommandSpec {
        name: "break",
        about: "Sets (or replaces) a breakpoint: run and the steps stop before the instruction at addr; with log, a line goes to the debug log instead.",
        fields: &[
            f("addr", ADDR, Required, "instruction address"),
            f("condition", "expression", Optional, "stop only when it holds (e.g. \"ram.saftot > 20\")"),
            f("log", "text with {expression} parts", Optional, "a log point: write this line and go on"),
            f("temporary", "true or false", Optional, "removed when it stops a run; default false"),
            f("ignore", "integer", Optional, "passes to ignore before stopping; default 0"),
        ],
    },
    CommandSpec { name: "unbreak", about: "Removes the breakpoint at addr, or every breakpoint.", fields: &[f("addr", ADDR, Optional, "default: all")] },
    CommandSpec {
        name: "watch",
        about: "Sets (or replaces) a watchpoint: stops after an instruction that accesses addr..addr+len.",
        fields: &[
            f("addr", ADDR, Required, "first byte"),
            f("len", "integer 1-65535", Optional, "bytes; default 1"),
            f("on", "\"write\", \"change\", \"read\" or \"access\"", Optional, "default \"write\""),
            f("condition", "expression", Optional, "stop only when it holds (after the instruction)"),
        ],
    },
    CommandSpec { name: "unwatch", about: "Removes the watchpoints starting at addr, or every watchpoint.", fields: &[f("addr", ADDR, Optional, "default: all")] },
    CommandSpec {
        name: "break_on",
        about: "Which events stop a run besides breakpoints and watchpoints (fields left out keep their setting).",
        fields: &[
            f("illegal", "true or false", Optional, "an illegal opcode"),
            f("watchdog", "true or false", Optional, "a watchdog reset"),
            f("interrupts", "list of vector numbers 0-7", Optional, "interrupt entries to stop at (vector n is cell 0x2010 + 2n); [] for none"),
        ],
    },
    CommandSpec { name: "breakpoints", about: "The breakpoints, watchpoints and stop events.", fields: &[] },
    CommandSpec {
        name: "step",
        about: "Runs count instructions (the first even on a breakpoint), stopping early as run does.",
        fields: &[f("count", "integer 1-100000", Optional, "default 1")],
    },
    CommandSpec {
        name: "step_over",
        about: "Runs the instruction at PC; a call runs until it returns.",
        fields: &[f("max_seconds", "number, more than 0, at most 3600", Optional, "default 10")],
    },
    CommandSpec {
        name: "step_out",
        about: "Runs until the routine now running returns to its caller.",
        fields: &[f("max_seconds", "number, more than 0, at most 3600", Optional, "default 10")],
    },
    CommandSpec {
        name: "run_to",
        about: "Runs until PC reaches addr (or another stop).",
        fields: &[f("addr", ADDR, Required, "instruction address"), f("max_seconds", "number, more than 0, at most 3600", Optional, "default 10")],
    },
    CommandSpec { name: "stack", about: "The call stack: return addresses on the stack with their calls and functions (8061 images).", fields: &[] },
    CommandSpec { name: "eval", about: "The value of an expression now.", fields: &[f("expr", "expression", Required, "e.g. \"R30\", \"word[0x29A]\", \"ram.saftot\"")] },
    CommandSpec {
        name: "last_writer",
        about: "The last instruction that wrote each byte of addr..addr+len (below 0x2000).",
        fields: &[f("addr", ADDR, Required, "first byte"), f("len", "integer 1-256", Optional, "bytes; default 1")],
    },
    CommandSpec { name: "debug_log", about: "The lines log points wrote.", fields: &[f("last", "integer", Optional, "only the last n lines")] },
    CommandSpec {
        name: "regions",
        about: "The region map over lo..hi: what every byte is (ledger entry, recorded lookup, code, arguments, jump cell, vector, header, fill, data, RAM).",
        fields: &[f("lo", ADDR, Optional, "default 0x0000"), f("hi", ADDR, Optional, "default 0xFFFF")],
    },
    CommandSpec {
        name: "inspect",
        about: "The data inspector at addr: the byte read every way, its region and entry with the value in units, the instruction there, its last writer.",
        fields: &[f("addr", ADDR, Required, "")],
    },
    CommandSpec {
        name: "bookmark",
        about: "Adds (or replaces, by id) a bookmark in the strategy's notes.",
        fields: &[
            f("name", "string", Required, ""),
            f("addr", ADDR, Required, "first byte"),
            f("len", "integer 1-65535", Optional, "bytes; default 1"),
            f("id", "letters, digits and _", Optional, "default: from the name"),
            f("comment", "string", Optional, ""),
            f("color", "string", Optional, "a colour name or #rrggbb"),
            f("this_calibration", "true or false", Optional, "only for the loaded image's calibration; default false"),
        ],
    },
    CommandSpec { name: "unbookmark", about: "Removes a bookmark.", fields: &[f("id", "string", Required, "")] },
    CommandSpec { name: "bookmarks", about: "The strategy's bookmarks.", fields: &[] },
    CommandSpec {
        name: "notes",
        about: "The strategy's notes as notes.toml text; with text, replaces them from it first.",
        fields: &[f("text", "notes.toml text", Optional, "")],
    },
    CommandSpec {
        name: "compare_load",
        about: "Loads a second image to compare the loaded one with (same ledgers, a session of its own).",
        fields: &[f("path", "file path", Required, "relative to the script or working directory"), f("image_hash", "string", Optional, "the expected image hash (replay)")],
    },
    CommandSpec {
        name: "compare_bytes",
        about: "The bytes that differ between the loaded image (as edited) and the compared one, aligned on the CPU map.",
        fields: &[
            f("mask_header", "true or false", Optional, "leave out the image header (the checksum fix); default true"),
            f("mask_fill", "true or false", Optional, "leave out fill only one side has, or fill on both sides; default true"),
            f("masks", "list of [lo, hi] address pairs", Optional, "more ranges to leave out"),
            f("limit", "integer", Optional, "ranges listed; default 200"),
        ],
    },
    CommandSpec {
        name: "compare_regions",
        about: "The regions of the loaded image with differences in them (tables with cells and the largest difference in units), and the compared image's regions with bytes only it has.",
        fields: &[
            f("mask_header", "true or false", Optional, "default true"),
            f("mask_fill", "true or false", Optional, "default true"),
            f("masks", "list of [lo, hi] address pairs", Optional, ""),
        ],
    },
    CommandSpec {
        name: "compare_functions",
        about: "The two images' functions matched (roots, equal bytes, equal shape, call graph, calls, score): how many matched in each round, and each pair with its similarity.",
        fields: &[
            f("filter", "all, changed, same or only", Optional, "changed: pairs whose code differs; only: functions on one side only; default all"),
            f("limit", "integer", Optional, "rows listed; default 500"),
        ],
    },
    CommandSpec {
        name: "compare_function",
        about: "The aligned disassembly of the loaded image's function at an entry and its match: each line same, changed (with what changed), or on one side only.",
        fields: &[f("a", "address", Required, "the function's entry in the loaded image, or an address inside it")],
    },
    CommandSpec {
        name: "compare_cal",
        about: "Every table, curve, scalar and flag either image's ledger names, where it is in the other (same entry, byte alignment, or matched code), and how many of its elements differ.",
        fields: &[
            f("filter", "changed, all or missing", Optional, "missing: found on one side only; default changed"),
            f("limit", "integer", Optional, "rows listed; default 500"),
        ],
    },
    CommandSpec {
        name: "compare_entry",
        about: "One calibration entry's values on both sides in units: a table's cells and delta, a curve's points, a scalar's or flag's values.",
        fields: &[f("entry", "entry path", Required, "table.spark_base")],
    },
    CommandSpec {
        name: "compare_copy",
        about: "Copies the compared image's bytes of the entries named (or of every entry that differs) into the loaded image at its own addresses, as poke_cal edits.",
        fields: &[f("entries", "list of entry paths", Optional, ""), f("changed", "true or false", Optional, "every entry that differs; default false")],
    },
    CommandSpec {
        name: "census",
        about: "The lookup census: runs the standard conditions (koeo, crank, idle, part, wot, decel, cold), each in a session of its own, and lists every lookup read and every lookup call none reached, as census.tsv rows.",
        fields: &[
            f("wiring", "object: vpwr, maf, tp, ect, act, ego (A/D channels), bp, vss (HSI pins), pips_per_rev", Optional, "inputs the strategy's ledger does not wire"),
            f("conditions", "list of condition names", Optional, "default: every condition of the plant"),
            f("plant", "\"bench\", \"engine\" or \"both\"", Optional, "bench: the seven raw-input conditions (default); engine: crank, idle, part, WOT, decel, cold start, city drive, KOEO and KOER on the engine simulator (needs an engine profile)"),
            f("heat", "bool", Optional, "count data reads in every condition and add them to the session's read heat (default false; costs run speed)"),
        ],
    },
    CommandSpec {
        name: "probe",
        about: "An A/B experiment from the machine as it is: runs seconds as it is and again after the change commands, and gives each watch expression in both runs. The machine is left as it was.",
        fields: &[
            f("change", "list of requests (poke_cal, set_ad, set_hsi, set_pip_rpm, set_hsi_wave, write_ram, engine)", Required, "applied to the second run only"),
            f("watch", "list of expressions", Required, "e.g. \"ram.saftot\""),
            f("seconds", "number, more than 0, at most 3600", Optional, "default 2"),
        ],
    },
    CommandSpec {
        name: "sweep",
        about: "Steps an A/D channel's counts, each step from the machine as it is, and fits each watch expression to a straight line. The machine is left as it was.",
        fields: &[
            f("channel", "integer 0-15", Required, ""),
            f("from", "integer 0-1023", Required, ""),
            f("to", "integer 0-1023", Required, ""),
            f("steps", "integer 2-64", Optional, "default 8"),
            f("watch", "list of expressions", Required, ""),
            f("seconds", "number, more than 0, at most 60", Optional, "per step; default 1"),
        ],
    },
    CommandSpec {
        name: "axis",
        about: "A table's axes from the normaliser curves that feed its row and column: the input values at each whole row and column. The table must have been read since the load.",
        fields: &[f("addr", ADDR, Required, "table address")],
    },
    CommandSpec {
        name: "draft_open",
        about: "Opens a draft of a strategy ledger: the file at path, or the ledger verified for the loaded image. Refused while another draft has changes. Needs no image.",
        fields: &[f("path", "string", Optional, "a ledger.toml; relative to the script directory if it is there, else the working directory")],
    },
    CommandSpec {
        name: "draft",
        about: "The draft's status: source, file, changed entries, problems (missing keys counted apart), evidence logs waiting; with entry, that entry's keys as the draft has them.",
        fields: &[f("entry", "string", Optional, "kind.id")],
    },
    CommandSpec {
        name: "define",
        about: "Defines or changes the entry kind.id (axis, table, function, scalar, flag, ram, relation, members). The draft is loaded after the change: one that adds a problem other than a missing key is refused, and raising a label to FACT needs FACT-kind evidence.",
        fields: &[
            f("entry", "string", Required, "e.g. \"table.t_9574\""),
            f("fields", "object", Required, "key: value as the ledger writes it (strings, numbers, booleans, arrays, objects for inline tables); null removes the key"),
            f("replace", "bool", Optional, "write the entry afresh from fields (default false: change only these keys)"),
        ],
    },
    CommandSpec {
        name: "define_lookup",
        about: "Defines the table or curve at addr from the run's lookup record: the address and layout (FACT, with lookup evidence), a table's two axes as entries to fill, the rest for the author.",
        fields: &[f("addr", ADDR, Required, "a lookup the run recorded and the ledger does not define"), f("kind", "\"table\" or \"function\"", Optional, "when both read the address"), f("id", "string", Optional, "entry id; default t_<addr> or f_<addr>")],
    },
    CommandSpec {
        name: "set_label",
        about: "Sets an entry's label (FACT, INFERENCE, UNKNOWN), or a field's (FACT, INFERENCE; null removes it).",
        fields: &[f("entry", "string", Required, ""), f("field", "string", Optional, "a key of the entry"), f("label", "string", Optional, "required for the entry's label; for a field's, absent or null removes it")],
    },
    CommandSpec {
        name: "attach_evidence",
        about: "Appends evidence to an entry. measured: the last probe, sweep or axis run (on the reference member) is the evidence: its command log is written beside the census with the ledger, and its result is the expect that reverify checks. With field, FACT-kind evidence labels that field.",
        fields: &[
            f("entry", "string", Required, ""),
            f("kind", "string", Required, "listing, research, rom, lookup, probe, static, dynamic, xdf or test"),
            f("src", "string", Optional, "required unless measured"),
            f("label", "string", Optional, "default FACT when measured"),
            f("result", "string", Optional, "default: the measured result"),
            f("field", "string", Optional, "the key the evidence shows"),
            f("measured", "bool", Optional, "default false"),
        ],
    },
    CommandSpec { name: "drop_entry", about: "Removes an entry from the draft (refused when the ledger would not load without it).", fields: &[f("entry", "string", Required, "")] },
    CommandSpec { name: "draft_diff", about: "The draft's changes: changed entries and unified-diff hunks against the file.", fields: &[] },
    CommandSpec {
        name: "draft_write",
        about: "Writes the draft and its evidence logs; refused while the draft has problems. Not logged.",
        fields: &[f("path", "string", Optional, "default: the file the draft was opened from")],
    },
    CommandSpec { name: "draft_discard", about: "Closes the draft without writing it.", fields: &[] },
    CommandSpec {
        name: "draft_text",
        about: "Makes the draft this whole ledger text (the live editor): sections whose keys differ are changed, missing ones dropped, new ones added; unchanged sections keep their bytes. A syntax error leaves the draft as it was.",
        fields: &[f("text", "string", Required, "the whole ledger.toml")],
    },
    CommandSpec {
        name: "draft_preview",
        about: "While on, the draft (when it loads) names the image's tables, curves and regions in place of the verified ledger: regions, lookups, undefined, definition, lookup_details and what the region map feeds. Only for an image of the draft's strategy.",
        fields: &[f("on", "true or false", Required, "")],
    },
    CommandSpec {
        name: "slice",
        about: "The backward slice of a variable from the code alone: the instructions that compute it, the RAM they pass through, and the calibration they read (tables and curves through lookup calls, other ROM reads), each with its depth.",
        fields: &[f("addr", ADDR, Required, "the variable (RAM or a register)"), f("len", "integer 1-4", Optional, "bytes (default 2)")],
    },
    CommandSpec {
        name: "find_value",
        about: "A RAM value search over time: start takes every register and RAM location of a width as candidates; each later op keeps those whose value now passes it against their value at the last op. Change the machine (inputs, a run) between ops.",
        fields: &[
            f("op", "string", Required, "start, changed, unchanged, increased, decreased, equals, ratio, between"),
            f("width", "\"byte\" or \"word\"", Optional, "with start (default word: even addresses)"),
            f("signed", "bool", Optional, "with start (default false)"),
            f("value", "number", Optional, "equals: the raw value; ratio: now / last"),
            f("tolerance", "number", Optional, "ratio: relative (default 0.02)"),
            f("range", "[low, high]", Optional, "between: raw, inclusive"),
        ],
    },
    CommandSpec {
        name: "view_as",
        about: "Bytes seen as a table (the column count guessed from the run's lookup record, the code's lookup call, or the bytes, unless cols is given), a curve of byte or word pairs, or words.",
        fields: &[
            f("lo", ADDR, Required, "first byte"),
            f("hi", ADDR, Required, "last byte (at most 4096 bytes)"),
            f("as", "\"table\", \"curve\" or \"words\"", Required, ""),
            f("cols", "integer 1-255", Optional, "a table's column count (default: the guess)"),
            f("signed", "bool", Optional, "cells, X or words signed (default false)"),
            f("width", "\"byte\" or \"word\"", Optional, "a curve's pairs (default byte)"),
            f("y_signed", "bool", Optional, "a curve's Y signed (default false)"),
        ],
    },
    CommandSpec {
        name: "track_writes",
        about: "Keep the last writer of every byte below 0x2000 from the next run on, or stop (dropping the record). Kept anyway while a breakpoint or watchpoint is set; costs run speed.",
        fields: &[f("on", "true or false", Required, "")],
    },
    CommandSpec {
        name: "track_reads",
        about: "Count data reads of every address from the next run on (the read heat), or stop counting; the counts are kept until the next load. Costs run speed.",
        fields: &[f("on", "true or false", Required, "")],
    },
    CommandSpec {
        name: "read_heat",
        about: "The ROM bytes the strategy read as data since the load, in runs with the region that owns each: bytes read, bytes in ledger entries, and the runs no entry covers (what to define next).",
        fields: &[f("lo", ADDR, Optional, "default the image's first byte"), f("hi", ADDR, Optional, "default its last"), f("limit", "integer", Optional, "runs listed (default 500)")],
    },
    CommandSpec {
        name: "data_info",
        about: "Entropy (bits per byte), byte classes (region kinds) and read heat per window, and the byte histogram of the range.",
        fields: &[f("lo", ADDR, Optional, "default the image's first byte"), f("hi", ADDR, Optional, "default its last"), f("window", "integer 16-65536", Optional, "bytes per window (default 256)")],
    },
    CommandSpec {
        name: "find",
        about: "Finds bytes (with ?? wildcards), a number by width, sign and scale, ASCII text, or instructions (over the code the identity walk reached; * matches any run of characters) in a range or a ledger entry.",
        fields: &[
            f("bytes", "string", OneOf, "hex pairs, ?? or * for any byte: \"45 ?? 00 f6\""),
            f("text", "string", OneOf, "ASCII text"),
            f("code", "string", OneOf, "instruction text: \"ad3w *,Rf6,4e\""),
            f("value", "number", OneOf, "an engineering value: raw = value / scale"),
            f("raw", "integer", OneOf, "a raw value"),
            f("width", "\"byte\" or \"word\"", Optional, "with value or raw (default word)"),
            f("signed", "bool", Optional, "with value or raw (default false)"),
            f("scale", "number", Optional, "with value (default 1)"),
            f("lo", ADDR, Optional, "default the image's first byte"),
            f("hi", ADDR, Optional, "default its last"),
            f("entry", "string", Optional, "search a ledger entry's bytes (table.spark_base) instead of lo..hi"),
            f("limit", "integer", Optional, "results (default 200)"),
        ],
    },
    CommandSpec {
        name: "checksum",
        about: "The image's own checksum (the 16-bit word sum over its range, now, edits included, which is 0 when it holds), the fix a correction word would need, the SHA-256 as loaded and now, the strategy and calibration ids; with lo or hi, the word and byte sums of that range.",
        fields: &[f("lo", ADDR, Optional, "a range to sum"), f("hi", ADDR, Optional, "")],
    },
    CommandSpec { name: "a9l_readings", about: "The strategy's own view of the engine, from its RAM (needs a dashboard profile).", fields: &[] },
    CommandSpec { name: "codes", about: "Trouble codes decoded from the STO line (needs a self-test profile).", fields: &[] },
    CommandSpec {
        name: "routine",
        about: "Runs a routine (a scripted drive with checks) to the end or for max_seconds.",
        fields: &[
            f("text", "string", OneOf, "the routine, lines separated by \\n"),
            f("builtin", "string", OneOf, "a built-in routine by name (koeo, city-drive, ...)"),
            f("max_seconds", "number, more than 0, at most 3600", Optional, "default 1200"),
        ],
    },
    CommandSpec { name: "log", about: "The command log: every state-changing command since the load, as requests (replay it with --replay).", fields: &[] },
    CommandSpec {
        name: "dcl_attach",
        about: "Fits the CART at the DCL profile's page and plugs in the host, then powers the module on again (needs a DCL profile).",
        fields: &[],
    },
    CommandSpec { name: "dcl_detach", about: "Removes the CART and the host; the machine runs on.", fields: &[] },
    CommandSpec { name: "dcl_handshake", about: "Echo Module ID, then Go CART at 2400 baud; the host follows the frames to their rate.", fields: &[] },
    CommandSpec {
        name: "dcl_send",
        about: "A raw message: UART bytes (UART mode), or a block plan of 12-bit words (CART mode; the host adds the parity nibble).",
        fields: &[
            f("bytes", BYTES, OneOf, "UART mode: the bytes, 1-64"),
            f("words", "array of 4: integer 0-4095 or null", OneOf, "CART mode: IW1 of frames 0-3 (null = silent)"),
            f("listen_s", "number 0-5", Optional, "UART mode: seconds to listen after sending; default 1"),
            f("rows", "array of arrays of integer 0-4095 or null", Optional, "CART mode: data words from IW2, frame f uses row f % rows"),
            f("blocks", "integer 1-8", Optional, "CART mode: consecutive blocks carrying the plan; default 1"),
        ],
    },
    CommandSpec {
        name: "dcl_command",
        about: "One DCL command in two blocks (CART mode); refused if the code is not in the strategy's command table.",
        fields: &[
            f("code", "integer 0-255", Required, "command code (0x26 read codes, 0x03 status, ...)"),
            f("nibble", "integer 0-15", Required, "length nibble: frame length - 1 while it runs"),
            f("param", "integer 0-4095", Optional, "the frame-3 parameter; default 0"),
        ],
    },
    CommandSpec { name: "dcl_baud", about: "Command 81: changes the CART rate and confirms it.", fields: &[f("baud", "2400, 4800, 9600 or 19200", Required, "the new rate")] },
    CommandSpec {
        name: "dcl_pids",
        about: "PID values (commands 41 then 21), decoded through the DCL profile: name, raw 12-bit value, value with its unit, bitmap bits, PID table entry; a PID past the table is refused.",
        fields: &[f("pids", "array of integer 1-255, or array of such arrays", Required, "one row of PIDs, or one row per frame (frame f uses row f % rows)")],
    },
    CommandSpec { name: "dcl_faults", about: "Trouble codes over DCL (command 26).", fields: &[] },
    CommandSpec {
        name: "dcl_koeo",
        about: "The self-test over DCL (command 25 in every block): KOEO with the engine stopped, KOER with it running, as the strategy's flags decide; until the code list is whole. Refused when the strategy blocks that test until a power-on, or would start none.",
        fields: &[
            f("max_blocks", "integer 1-2000", Optional, "default 60 for KOEO, 1000 for KOER"),
            f("numberless", "\"hold\" or \"silent\"", Optional, "what the host sends in a frame with no frame number: hold (default; the next frame's words) or silent (nothing)"),
        ],
    },
    CommandSpec { name: "dcl_frames", about: "The last blocks the DCL host recorded, decoded (not logged).", fields: &[f("last", "integer 1-16", Optional, "default 1")] },
];

/// The strategy-ledger requests. They are answered by the session outside [`Command`] (like
/// `help`), and `help` lists them under `ledger_commands`. `ledgers` is logged ahead of each
/// `load`, so a replayed log loads the same ledgers.
pub const LEDGER_COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "ledgers",
        about: "Loads strategy ledgers: the built-in ones plus every <dir>/*/ledger.toml. Before the first load only.",
        fields: &[f("dir", "string or null", Optional, "directory of strategy folders, relative like load paths; null or absent: the built-in ledgers only")],
    },
    CommandSpec { name: "ledger", about: "The strategy ledger verified for the image: key, names, source, match, member, capabilities, conflicts and the file.", fields: &[] },
    CommandSpec {
        name: "reverify",
        about: "Re-checks a ledger against its reference member: size and hash, every function, scalar and flag reference against the bytes, every table inside the image, and every evidence log replayed in a fresh session (its result compared with the evidence's expect). The ledger is the file at path, else the open draft, else the loaded image's.",
        fields: &[f("path", "string", Optional, "a ledger.toml"), f("logs", "bool", Optional, "replay the evidence logs (default true)"), f("entries", "list of kind.id", Optional, "check only these entries (default all)")],
    },
];

/// The strategy queries for the strategy browser (`docs/plans/ledger-format.md` §14.9). They are
/// answered by the session outside [`Command`], need no image and are not logged; `help` lists
/// them under `strategy_commands`.
pub const STRATEGY_COMMANDS: &[CommandSpec] = &[
    CommandSpec { name: "strategies", about: "Every strategy the session's ledgers know (ledgers, then EEC-V groups): key, names, family, capabilities, member count, vehicle, years, cylinders and ignition.", fields: &[] },
    CommandSpec {
        name: "strategy",
        about: "One strategy in full: identity, members, vehicles (applications), ECU features, catalogue entry, sources and conflicts.",
        fields: &[f("key", "string", Required, "a strategy key (v3-...) or an EEC-V group id (eecv-...)")],
    },
];

/// The table entry for a command name.
pub fn command_spec(name: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.name == name)
}

fn any_spec(name: &str) -> Option<&'static CommandSpec> {
    command_spec(name).or_else(|| LEDGER_COMMANDS.iter().chain(STRATEGY_COMMANDS).find(|c| c.name == name))
}

fn command_names() -> String {
    COMMANDS.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
}

/// The `help` response: every command (or one) with its fields.
pub fn help_value(command: Option<&str>) -> Result<Json, String> {
    let describe = |c: &CommandSpec| {
        let fields: Vec<Json> = c
            .fields
            .iter()
            .map(|f| serde_json::json!({"name": f.name, "type": f.kind, "need": f.need.name(), "about": f.about}))
            .collect();
        serde_json::json!({"name": c.name, "about": c.about, "fields": fields})
    };
    let list: Vec<Json> = match command {
        Some(name) => vec![describe(any_spec(name).ok_or_else(|| format!("help: unknown command '{name}' (one of: {})", command_names()))?)],
        None => COMMANDS.iter().map(describe).collect(),
    };
    let mut out = Map::new();
    out.insert("ok".into(), Json::Bool(true));
    out.insert("cmd".into(), Json::String("help".into()));
    out.insert("protocol".into(), Json::String("One JSON object per line: {\"cmd\":\"<name>\", <fields>, \"id\":<optional, echoed>}. Responses carry \"ok\". See emulator/bench/README.md.".into()));
    out.insert("commands".into(), Json::Array(list));
    if command.is_none() {
        out.insert("ledger_commands".into(), Json::Array(LEDGER_COMMANDS.iter().map(describe).collect()));
        out.insert("strategy_commands".into(), Json::Array(STRATEGY_COMMANDS.iter().map(describe).collect()));
    }
    Ok(Json::Object(out))
}

// ------------------------------------------------------------------------------ Value -> JSON

/// A core value as JSON. Map order is kept.
/// A JSON value as a session value (integers stay integers).
pub fn from_json(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n.as_i64().map_or_else(|| Value::Num(n.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(a) => Value::List(a.iter().map(from_json).collect()),
        Json::Object(o) => Value::Map(o.iter().map(|(k, v)| (k.clone(), from_json(v))).collect()),
    }
}

/// A relative path as the script directory has it when the file is there, else as given.
fn near(base: &Path, p: &str) -> String {
    let path = Path::new(p);
    if !path.is_absolute() && base != Path::new(".") && base.join(path).exists() { base.join(path).display().to_string() } else { p.to_string() }
}

/// Runs a log's request lines in `session`: the last response's command and value, or the first
/// error with its line.
pub fn replay_lines(session: &mut Session, text: &str, base: &Path) -> Result<(String, Value), String> {
    let mut last = (String::new(), Value::Null);
    for (i, line) in text.lines().enumerate() {
        let Some(r) = handle_line(session, line, base) else { continue };
        if r.get("ok") != Some(&Json::Bool(true)) {
            return Err(format!("line {}: {}", i + 1, r.get("error").and_then(Json::as_str).unwrap_or("failed")));
        }
        last = (r.get("cmd").and_then(Json::as_str).unwrap_or("").to_string(), from_json(&r));
    }
    Ok(last)
}

pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Number((*i).into()),
        Value::Num(x) => Number::from_f64(*x).map_or(Json::Null, Json::Number),
        Value::Str(s) => Json::String(s.clone()),
        Value::List(l) => Json::Array(l.iter().map(to_json).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// The response line for a command: `ok` first, then `cmd`, the request's `id` if it had one,
/// then the response's fields (or `error`).
pub fn response_json(cmd: Option<&str>, id: Option<&Json>, r: &Response) -> Json {
    let mut out = Map::new();
    out.insert("ok".into(), Json::Bool(r.is_ok()));
    out.insert("cmd".into(), cmd.map_or(Json::Null, |c| Json::String(c.into())));
    if let Some(id) = id {
        out.insert("id".into(), id.clone());
    }
    match r {
        Ok(Value::Map(m)) => {
            for (k, v) in m {
                out.insert(k.clone(), to_json(v));
            }
        }
        Ok(other) => {
            out.insert("value".into(), to_json(other));
        }
        Err(e) => {
            out.insert("error".into(), Json::String(e.clone()));
        }
    }
    Json::Object(out)
}

// ------------------------------------------------------------------------------ JSON -> Command

/// The fields of one request, checked against the command's table entry as they are taken;
/// anything left over is an error.
struct Args<'a> {
    spec: &'static CommandSpec,
    map: &'a Map<String, Json>,
    taken: Vec<&'static str>,
}

impl<'a> Args<'a> {
    fn new(spec: &'static CommandSpec, map: &'a Map<String, Json>) -> Args<'a> {
        Args { spec, map, taken: Vec::new() }
    }

    fn get(&mut self, key: &'static str) -> Option<&'a Json> {
        self.taken.push(key);
        self.map.get(key).filter(|v| !v.is_null())
    }

    fn opt<T>(&mut self, key: &'static str, parse: impl Fn(&Json) -> Result<T, String>) -> Result<Option<T>, String> {
        let cmd = self.spec.name;
        self.get(key).map(|v| parse(v).map_err(|e| format!("{cmd}: '{key}' {e}"))).transpose()
    }

    fn req<T>(&mut self, key: &'static str, parse: impl Fn(&Json) -> Result<T, String>) -> Result<T, String> {
        self.opt(key, parse)?.ok_or_else(|| format!("{}: missing '{key}' ({})", self.spec.name, self.spec.usage()))
    }

    /// Exactly one of two `OneOf` fields.
    fn one_of(&mut self, a: &'static str, b: &'static str) -> Result<(), String> {
        if self.get(a).is_some() == self.get(b).is_some() {
            return Err(format!("{}: give exactly one of '{a}' or '{b}' ({})", self.spec.name, self.spec.usage()));
        }
        Ok(())
    }

    /// A field the parser took that the table lacks, or a table field the parser never took, is
    /// a bug in this file and is reported as one (the tests send every field of every command).
    fn finish(self) -> Result<(), String> {
        let name = self.spec.name;
        if let Some(k) = self.taken.iter().find(|k| self.spec.field(k).is_none()) {
            return Err(format!("{name}: internal error: field '{k}' is parsed but missing from COMMANDS"));
        }
        if let Some(k) = self.map.keys().find(|k| self.spec.field(k).is_some() && !self.taken.contains(&k.as_str())) {
            return Err(format!("{name}: internal error: field '{k}' is in COMMANDS but not parsed"));
        }
        Ok(())
    }

    /// Fails on keys the command does not take, naming the ones it does (checked before any
    /// field is parsed, so a misspelt field is reported as such, not as a missing one).
    fn no_unknown_fields(&self) -> Result<(), String> {
        let name = self.spec.name;
        let unknown: Vec<&str> = self.map.keys().map(String::as_str).filter(|k| *k != "cmd" && *k != "id" && self.spec.field(k).is_none()).collect();
        if unknown.is_empty() {
            return Ok(());
        }
        let near = |u: &str, f: &str| edit_distance(u, f) <= 2 || (f.len() >= 3 && u.starts_with(f)) || (u.len() >= 3 && f.starts_with(u));
        let hints: Vec<String> = unknown
            .iter()
            .filter_map(|u| self.spec.fields.iter().filter(|f| near(u, f.name)).min_by_key(|f| edit_distance(u, f.name)).map(|f| format!("'{u}': did you mean '{}'?", f.name)))
            .collect();
        let hint = if hints.is_empty() { String::new() } else { format!(" ({})", hints.join("; ")) };
        let missing: Vec<String> = self.spec.fields.iter().filter(|f| f.need == Need::Required && !self.map.contains_key(f.name)).map(|f| format!("missing '{}'", f.name)).collect();
        let missing = if missing.is_empty() { String::new() } else { format!("; {}", missing.join(", ")) };
        Err(format!("{name}: unknown field(s) {}{hint}{missing}; {}", unknown.join(", "), self.spec.usage()))
    }
}

/// Levenshtein distance, for "did you mean" hints.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != cb) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// An integer from a JSON number, or a string in decimal or `0x` hex.
fn int(v: &Json) -> Result<i64, String> {
    match v {
        Json::Number(n) => n.as_i64().ok_or_else(|| format!("must be a whole number, not {n}")),
        Json::String(s) => {
            let t = s.trim();
            let r = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                Some(h) => i64::from_str_radix(&h.replace('_', ""), 16),
                None => t.parse::<i64>(),
            };
            r.map_err(|_| format!("must be a number or a \"0x\" hex string, not \"{s}\""))
        }
        other => Err(format!("must be a number, not {other}")),
    }
}

fn ranged<T: TryFrom<i64>>(v: &Json, lo: i64, hi: i64) -> Result<T, String> {
    let i = int(v)?;
    if i < lo || i > hi {
        return Err(format!("must be {lo} to {hi} (0x{lo:X} to 0x{hi:X}), not {i}"));
    }
    T::try_from(i).map_err(|_| "out of range".to_string())
}

fn addr(v: &Json) -> Result<u16, String> {
    ranged(v, 0, 0xFFFF)
}

fn byte(v: &Json) -> Result<u8, String> {
    ranged(v, 0, 0xFF)
}

fn u16v(v: &Json) -> Result<u16, String> {
    ranged(v, 0, 0xFFFF)
}

fn u64v(v: &Json) -> Result<u64, String> {
    ranged(v, 0, i64::MAX)
}

fn usizev(v: &Json) -> Result<usize, String> {
    ranged(v, 0, u32::MAX as i64)
}

fn num(v: &Json) -> Result<f64, String> {
    match v {
        Json::Number(n) => n.as_f64().ok_or_else(|| "must be a number".to_string()),
        other => Err(format!("must be a number, not {other}")),
    }
}

fn boolean(v: &Json) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| format!("must be true or false, not {v}"))
}

fn string(v: &Json) -> Result<String, String> {
    v.as_str().map(str::to_string).ok_or_else(|| format!("must be a string, not {v}"))
}

/// Bytes from an array of numbers (`[64, "0x41"]`) or a hex string (`"40 41 42"`, `"404142"`).
fn bytes(v: &Json) -> Result<Vec<u8>, String> {
    match v {
        Json::Array(a) => a.iter().map(byte).collect(),
        Json::String(s) => {
            let h: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            if !h.len().is_multiple_of(2) || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("must be hex digit pairs like \"40 41 42\", not \"{s}\""));
            }
            Ok((0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("checked")).collect())
        }
        other => Err(format!("must be an array of bytes or a hex string, not {other}")),
    }
}

/// 12-bit words or nulls (silent slots).
fn dcl_words(v: &Json) -> Result<Vec<Option<u16>>, String> {
    let a = v.as_array().ok_or_else(|| format!("must be an array of integer 0-4095 or null, not {v}"))?;
    a.iter().map(|w| if w.is_null() { Ok(None) } else { ranged(w, 0, 0x0FFF).map(Some) }).collect()
}

/// PIDs: one row (`[1, 17]`) or rows (`[[1, 17], [6, 16]]`).
fn pid_rows(v: &Json) -> Result<Vec<Vec<u8>>, String> {
    let a = v.as_array().ok_or_else(|| format!("must be an array of PIDs or of arrays of PIDs, not {v}"))?;
    if a.iter().all(Json::is_array) && !a.is_empty() {
        a.iter().map(|r| r.as_array().expect("checked").iter().map(|p| ranged(p, 1, 255)).collect()).collect()
    } else {
        Ok(vec![a.iter().map(|p| ranged(p, 1, 255)).collect::<Result<Vec<u8>, String>>()?])
    }
}

fn string_list(v: &Json) -> Result<Vec<String>, String> {
    match v {
        Json::Array(items) => items.iter().map(string).collect(),
        other => Err(format!("must be a list of strings, not {other}")),
    }
}

/// The census wiring: `{"vpwr": 2, "maf": 6, ..., "pips_per_rev": 3}`.
fn wiring(v: &Json) -> Result<eec_emu::census::Wiring, String> {
    let Json::Object(o) = v else { return Err(format!("must be an object, not {v}")) };
    let mut w = eec_emu::census::Wiring::default();
    for (k, x) in o {
        let n: u8 = ranged(x, 0, 15).map_err(|e| format!("wiring.{k}: {e}"))?;
        match k.as_str() {
            "vpwr" => w.vpwr = Some(n),
            "maf" => w.maf = Some(n),
            "tp" => w.tp = Some(n),
            "ect" => w.ect = Some(n),
            "act" => w.act = Some(n),
            "ego" => w.ego = Some(n),
            "pips_per_rev" => w.pips_per_rev = Some(n),
            "bp" => w.bp = Some(n),
            "vss" => w.vss = Some(n),
            other => return Err(format!("wiring has no field '{other}' (vpwr, maf, tp, ect, act, ego, pips_per_rev, bp, vss)")),
        }
    }
    Ok(w)
}

/// `[[lo, hi], ...]` inclusive address pairs.
fn masks(v: &Json) -> Result<Vec<(u16, u16)>, String> {
    let Json::Array(items) = v else { return Err(format!("must be a list of [lo, hi] pairs, not {v}")) };
    items
        .iter()
        .map(|p| match p {
            Json::Array(x) if x.len() == 2 => {
                let (lo, hi) = (addr(&x[0])?, addr(&x[1])?);
                if lo > hi {
                    return Err(format!("mask [{lo:#06X}, {hi:#06X}]: lo is above hi"));
                }
                Ok((lo, hi))
            }
            other => Err(format!("each mask must be [lo, hi], not {other}")),
        })
        .collect()
}

fn watch_on(v: &Json) -> Result<WatchOn, String> {
    let s = string(v)?;
    WatchOn::parse(&s).ok_or_else(|| format!("must be \"write\", \"change\", \"read\" or \"access\", not \"{s}\""))
}

fn lookup_kind(v: &Json) -> Result<eec_emu::details::LookupKind, String> {
    let s = string(v)?;
    eec_emu::details::LookupKind::parse(&s).ok_or_else(|| format!("must be \"table\" or \"function\", not \"{s}\""))
}

fn mode(v: &Json) -> Result<EngineMode, String> {
    match v.as_str() {
        Some("off") => Ok(EngineMode::Off),
        Some("crank" | "start") => Ok(EngineMode::Crank),
        Some("run") => Ok(EngineMode::Run),
        _ => Err(format!("must be \"off\", \"crank\" or \"run\", not {v}")),
    }
}

fn key_position(v: &Json) -> Result<KeyPosition, String> {
    v.as_str().and_then(KeyPosition::parse).ok_or_else(|| format!("must be \"off\", \"acc\", \"on\" (or \"run\") or \"start\", not {v}"))
}

fn running(v: &Json) -> Result<(), String> {
    match v.as_str() {
        Some("running") => Ok(()),
        _ => Err(format!("must be \"running\", not {v}")),
    }
}

fn numberless(v: &Json) -> Result<eec_emu::dcl::Numberless, String> {
    match v.as_str() {
        Some("hold") => Ok(eec_emu::dcl::Numberless::Hold),
        Some("silent") => Ok(eec_emu::dcl::Numberless::Silent),
        _ => Err(format!("must be \"hold\" or \"silent\", not {v}")),
    }
}

fn ignition(v: &Json) -> Result<IgnitionChoice, String> {
    v.as_str().and_then(IgnitionChoice::parse).ok_or_else(|| format!("must be \"auto\", \"tfi\", \"edis-4\", \"edis-6\" or \"edis-8\", not {v}"))
}

fn plant(v: &Json) -> Result<PlantKind, String> {
    match v.as_str() {
        Some("none") => Ok(PlantKind::None),
        Some("bench") => Ok(PlantKind::Bench),
        Some("engine") => Ok(PlantKind::Engine),
        _ => Err(format!("must be \"none\", \"bench\" or \"engine\", not {v}")),
    }
}

/// Turns one request object into a command. `base` resolves relative `load` paths. `help` is not
/// a command (it is answered by [`handle_line`] without a session).
pub fn parse_command(request: &Json, base: &Path) -> Result<Command, String> {
    let map = request.as_object().ok_or("a request must be a JSON object like {\"cmd\":\"info\"}")?;
    let cmd = map.get("cmd").and_then(Json::as_str).ok_or_else(|| format!("missing \"cmd\" (one of: {})", command_names()))?;
    let spec = command_spec(cmd).filter(|s| s.name != "help").ok_or_else(|| format!("unknown command '{cmd}' (one of: {}; send {{\"cmd\":\"help\"}} for their fields)", command_names()))?;
    let mut a = Args::new(spec, map);
    a.no_unknown_fields()?;
    let c = match cmd {
        "load" => {
            let path = a.req("path", string)?;
            let full = base.join(&path);
            let image = std::fs::read(&full).map_err(|e| format!("load: cannot read {}: {e}", full.display()))?;
            if let Some(want) = a.opt("image_hash", string)? {
                let got = image_hash(&image);
                if got != want {
                    return Err(format!("load: {} has image_hash {got}, but the request expects {want} (not the image the log was recorded with)", full.display()));
                }
            }
            Command::Load { path, image }
        }
        "info" => Command::Info,
        "reset" => Command::Reset,
        "key_cycle" => Command::KeyCycle,
        "key" => Command::Key {
            position: a.req("position", key_position)?,
            hold_s: a.opt("hold_s", num)?,
            hold: a.opt("hold", boolean)?.unwrap_or(false),
            release: a.opt("release", running)?.is_some(),
            until: a.opt("until", running)?.is_some(),
            max_s: a.opt("max_s", num)?,
        },
        "phase" => Command::Phase { history: a.opt("history", boolean)?.unwrap_or(false) },
        "run" => {
            a.one_of("seconds", "instructions")?;
            match a.opt("seconds", num)? {
                Some(s) => Command::Run(RunLength::Seconds(s)),
                None => Command::Run(RunLength::Instructions(a.req("instructions", u64v)?)),
            }
        }
        "set_ad" => Command::SetAd { channel: a.req("channel", |v| ranged(v, 0, 15))?, counts: a.req("counts", |v| ranged(v, 0, 1023))? },
        "set_hsi" => Command::SetHsi { pins: a.req("pins", byte)? },
        "set_pip_rpm" => Command::SetPipRpm { rpm: a.req("rpm", num)?, pips_per_rev: a.opt("pips_per_rev", |v| ranged(v, 1, 16))? },
        "set_hsi_wave" => Command::SetHsiWave { pin: a.req("pin", |v| ranged(v, 0, 7))?, hz: a.req("hz", num)? },
        "inputs" => Command::Inputs,
        "outputs" => Command::Outputs { last: a.opt("last", usizev)? },
        "plant" => Command::Plant(a.req("plant", plant)?),
        "engine" => Command::Engine(EngineSettings {
            mode: a.opt("mode", mode)?,
            rpm: a.opt("rpm", num)?,
            hold: a.opt("hold", boolean)?,
            throttle: a.opt("throttle", num)?,
            brake: a.opt("brake", num)?,
            gear: a.opt("gear", |v| ranged(v, 0, 5))?,
            mph: a.opt("mph", num)?,
            ambient: a.opt("ambient", num)?,
            temperature: a.opt("temperature", num)?,
            warmup_rate: a.opt("warmup_rate", num)?,
            ignition: a.opt("ignition", ignition)?,
            spark_out_open: a.opt("spark_out_open", boolean)?,
            coil_open: a.opt("coil_open", |v| ranged(v, 0, 0xFF))?,
            signature_pip: a.opt("signature_pip", boolean)?,
            coolant: a.opt("coolant", num)?,
            intake_air: a.opt("intake_air", num)?,
        }),
        "read" => Command::Read { addr: a.req("addr", addr)?, len: a.opt("len", u16v)?.unwrap_or(1) },
        "read_word" => Command::ReadWord { addr: a.req("addr", addr)? },
        "write_ram" => Command::WriteRam { addr: a.req("addr", addr)?, bytes: a.req("bytes", bytes)? },
        "poke_cal" => Command::PokeCal { addr: a.req("addr", addr)?, bytes: a.req("bytes", bytes)? },
        "edits" => Command::Edits,
        "undo_edits" => Command::UndoEdits { last: a.opt("last", usizev)? },
        "snapshot" => Command::Snapshot { name: a.req("name", string)? },
        "restore" => Command::Restore { name: a.req("name", string)? },
        "drop_snapshot" => Command::DropSnapshot { name: a.req("name", string)? },
        "snapshots" => Command::Snapshots,
        "diff" => {
            let a_name = a.req("a", string)?;
            let b = a.opt("b", string)?.filter(|b| b != CURRENT);
            Command::Diff { a: a_name, b }
        }
        "lookups" => Command::Lookups,
        "lookup_details" => Command::LookupDetails { addr: a.req("addr", addr)?, kind: a.opt("kind", lookup_kind)? },
        "undefined" => Command::Undefined { details: a.opt("details", boolean)?.unwrap_or(false) },
        "definition" => Command::Definition,
        "table_cells" => Command::TableCells {
            addr: a.req("addr", addr)?,
            rows: a.req("rows", u16v)?,
            cols: a.req("cols", u16v)?,
            signed: a.opt("signed", boolean)?.unwrap_or(false),
        },
        "function_points" => Command::FunctionPoints {
            addr: a.req("addr", addr)?,
            word: a.opt("word", boolean)?.unwrap_or(false),
            x_signed: a.opt("x_signed", boolean)?.unwrap_or(false),
            y_signed: a.opt("y_signed", boolean)?.unwrap_or(false),
        },
        "disassemble" => Command::Disassemble { addr: a.req("addr", addr)?, count: a.opt("count", u16v)?.unwrap_or(20) },
        "program" => Command::Program,
        "functions" => Command::Functions,
        "function" => Command::Function { addr: a.req("addr", addr)? },
        "xrefs" => Command::Xrefs { addr: a.req("addr", addr)?, len: a.opt("len", u16v)?.unwrap_or(1).max(1) },
        "ram_vars" => Command::RamVars,
        "cal_reads" => Command::CalReads,
        "coverage" => Command::Coverage { details: a.opt("details", boolean)?.unwrap_or(false) },
        "break" => Command::Break {
            addr: a.req("addr", addr)?,
            condition: a.opt("condition", string)?,
            log: a.opt("log", string)?,
            temporary: a.opt("temporary", boolean)?.unwrap_or(false),
            ignore: a.opt("ignore", u64v)?.unwrap_or(0),
        },
        "unbreak" => Command::Unbreak { addr: a.opt("addr", addr)? },
        "watch" => Command::Watch {
            addr: a.req("addr", addr)?,
            len: a.opt("len", u16v)?.unwrap_or(1).max(1),
            on: a.opt("on", watch_on)?.unwrap_or(WatchOn::Write),
            condition: a.opt("condition", string)?,
        },
        "unwatch" => Command::Unwatch { addr: a.opt("addr", addr)? },
        "break_on" => Command::BreakOn {
            illegal: a.opt("illegal", boolean)?,
            watchdog: a.opt("watchdog", boolean)?,
            interrupts: a.opt("interrupts", |v| match v {
                Json::Array(items) => items.iter().map(|x| ranged(x, 0, 7)).collect(),
                other => Err(format!("must be a list of vector numbers 0-7, not {other}")),
            })?,
        },
        "breakpoints" => Command::Breakpoints,
        "step" => Command::Step { count: a.opt("count", |v| ranged(v, 1, 100_000))?.unwrap_or(1) },
        "step_over" => Command::StepOver { max_seconds: a.opt("max_seconds", num)? },
        "step_out" => Command::StepOut { max_seconds: a.opt("max_seconds", num)? },
        "run_to" => Command::RunTo { addr: a.req("addr", addr)?, max_seconds: a.opt("max_seconds", num)? },
        "stack" => Command::Stack,
        "eval" => Command::Eval { expr: a.req("expr", string)? },
        "last_writer" => Command::LastWriter { addr: a.req("addr", addr)?, len: a.opt("len", u16v)?.unwrap_or(1).max(1) },
        "debug_log" => Command::DebugLog { last: a.opt("last", usizev)? },
        "track_writes" => Command::TrackWrites { on: a.req("on", boolean)? },
        "track_reads" => Command::TrackReads { on: a.req("on", boolean)? },
        "read_heat" => Command::ReadHeat { lo: a.opt("lo", addr)?, hi: a.opt("hi", addr)?, limit: a.opt("limit", |v| num(v).map(|x| x as u32))? },
        "data_info" => Command::DataInfo { lo: a.opt("lo", addr)?, hi: a.opt("hi", addr)?, window: a.opt("window", |v| num(v).map(|x| x as u32))? },
        "find" => {
            let given: Vec<&str> = ["bytes", "text", "code", "value", "raw"].into_iter().filter(|k| map.get(*k).is_some_and(|v| !v.is_null())).collect();
            if given.len() != 1 {
                return Err(format!("find: give exactly one of bytes, text, code, value or raw ({})", spec.usage()));
            }
            let width = match a.opt("width", string)?.as_deref() {
                None | Some("word") => 2,
                Some("byte") => 1,
                Some(w) => return Err(format!("find: 'width' must be \"byte\" or \"word\", not \"{w}\"")),
            };
            let signed = a.opt("signed", boolean)?.unwrap_or(false);
            let pattern = match given[0] {
                "bytes" => eec_emu::datainfo::Pattern::Bytes(a.req("bytes", |v| string(v).and_then(|s| eec_emu::datainfo::parse_bytes(&s)))?),
                "text" => eec_emu::datainfo::Pattern::Text(a.req("text", string)?),
                "code" => eec_emu::datainfo::Pattern::Code(a.req("code", string)?),
                "value" => {
                    let value = a.req("value", num)?;
                    let scale = a.opt("scale", num)?.unwrap_or(1.0);
                    eec_emu::datainfo::Pattern::Value { raw: eec_emu::datainfo::raw_of(value, scale, width, signed).map_err(|e| format!("find: {e}"))?, width, signed }
                }
                _ => {
                    let raw = a.req("raw", num)?;
                    eec_emu::datainfo::Pattern::Value { raw: eec_emu::datainfo::raw_of(raw, 1.0, width, signed).map_err(|e| format!("find: {e}"))?, width, signed }
                }
            };
            Command::Find { pattern, lo: a.opt("lo", addr)?, hi: a.opt("hi", addr)?, entry: a.opt("entry", string)?, limit: a.opt("limit", |v| num(v).map(|x| x as u32))? }
        }
        "checksum" => Command::Checksum { lo: a.opt("lo", addr)?, hi: a.opt("hi", addr)? },
        "probe" => Command::Probe {
            change: a.req("change", |v| match v {
                Json::Array(items) => items.iter().map(|x| parse_command(x, base)).collect(),
                other => Err(format!("must be a list of requests, not {other}")),
            })?,
            watch: a.req("watch", string_list)?,
            seconds: a.opt("seconds", num)?.unwrap_or(2.0),
        },
        "sweep" => Command::Sweep {
            channel: a.req("channel", |v| ranged(v, 0, 15))?,
            from: a.req("from", |v| ranged(v, 0, 1023))?,
            to: a.req("to", |v| ranged(v, 0, 1023))?,
            steps: a.opt("steps", |v| ranged(v, 2, 64))?.unwrap_or(8),
            watch: a.req("watch", string_list)?,
            seconds: a.opt("seconds", num)?.unwrap_or(1.0),
        },
        "axis" => Command::Axis { addr: a.req("addr", addr)? },
        "draft_open" => Command::DraftOpen { path: a.opt("path", string)?.map(|p| near(base, &p)) },
        "draft" => Command::Draft { entry: a.opt("entry", string)? },
        "define" => Command::Define {
            entry: a.req("entry", string)?,
            fields: a.req("fields", |v| match v {
                Json::Object(o) => Ok(o.iter().map(|(k, v)| (k.clone(), from_json(v))).collect()),
                other => Err(format!("must be an object of key: value, not {other}")),
            })?,
            replace: a.opt("replace", boolean)?.unwrap_or(false),
        },
        "define_lookup" => Command::DefineLookup { addr: a.req("addr", addr)?, kind: a.opt("kind", lookup_kind)?, id: a.opt("id", string)? },
        "set_label" => Command::SetLabel {
            entry: a.req("entry", string)?,
            field: a.opt("field", string)?,
            label: a.opt("label", string)?,
        },
        "attach_evidence" => Command::AttachEvidence {
            entry: a.req("entry", string)?,
            kind: a.req("kind", string)?,
            src: a.opt("src", string)?,
            label: a.opt("label", string)?,
            result: a.opt("result", string)?,
            field: a.opt("field", string)?,
            measured: a.opt("measured", boolean)?.unwrap_or(false),
        },
        "drop_entry" => Command::DropEntry { entry: a.req("entry", string)? },
        "draft_diff" => Command::DraftDiff,
        "draft_write" => Command::DraftWrite { path: a.opt("path", string)?.map(|p| near(base, &p)) },
        "draft_discard" => Command::DraftDiscard,
        "draft_text" => Command::DraftText { text: a.req("text", string)? },
        "slice" => Command::Slice { addr: a.req("addr", addr)?, len: a.opt("len", |v| num(v).map(|x| x as u8))?.unwrap_or(2) },
        "find_value" => {
            use eec_emu::session::ScanOp;
            let op = a.req("op", string)?;
            let width = match a.opt("width", string)?.as_deref() {
                None | Some("word") => 2,
                Some("byte") => 1,
                Some(w) => return Err(format!("find_value: 'width' must be \"byte\" or \"word\", not \"{w}\"")),
            };
            let signed = a.opt("signed", boolean)?.unwrap_or(false);
            let value = a.opt("value", num)?;
            let tolerance = a.opt("tolerance", num)?.unwrap_or(0.02);
            let range = a.opt("range", |v| match v {
                Json::Array(x) if x.len() == 2 => Ok((num(&x[0])?, num(&x[1])?)),
                other => Err(format!("must be [low, high], not {other}")),
            })?;
            let need = |v: Option<f64>| v.ok_or_else(|| format!("find_value: {op} needs a value"));
            let op = match op.as_str() {
                "start" => ScanOp::Start,
                "changed" => ScanOp::Changed,
                "unchanged" => ScanOp::Unchanged,
                "increased" => ScanOp::Increased,
                "decreased" => ScanOp::Decreased,
                "equals" => ScanOp::Equals(need(value)?),
                "ratio" => ScanOp::Ratio { ratio: need(value)?, tolerance },
                "between" => {
                    let (lo, hi) = range.ok_or("find_value: between needs a range")?;
                    ScanOp::Between(lo, hi)
                }
                o => return Err(format!("find_value: unknown op '{o}' (start, changed, unchanged, increased, decreased, equals, ratio, between)")),
            };
            Command::FindValue { op, width, signed }
        }
        "draft_preview" => Command::DraftPreview { on: a.req("on", boolean)? },
        "view_as" => {
            let view = a.req("as", |v| string(v).and_then(|s| eec_emu::session::ViewKind::parse(&s).ok_or_else(|| format!("must be \"table\", \"curve\" or \"words\", not \"{s}\""))))?;
            let word = match a.opt("width", string)?.as_deref() {
                None | Some("byte") => false,
                Some("word") => true,
                Some(w) => return Err(format!("view_as: 'width' must be \"byte\" or \"word\", not \"{w}\"")),
            };
            Command::ViewAs {
                lo: a.req("lo", addr)?,
                hi: a.req("hi", addr)?,
                view,
                cols: a.opt("cols", |v| num(v).map(|x| x as u16))?,
                signed: a.opt("signed", boolean)?.unwrap_or(false),
                word,
                y_signed: a.opt("y_signed", boolean)?.unwrap_or(false),
            }
        }
        "census" => Command::Census {
            wiring: a.opt("wiring", wiring)?.unwrap_or_default(),
            conditions: a.opt("conditions", |v| match v {
                Json::Array(items) => items.iter().map(string).collect(),
                other => Err(format!("must be a list of condition names, not {other}")),
            })?.unwrap_or_default(),
            plant: a.opt("plant", |v| {
                let s = string(v)?;
                eec_emu::session::CensusPlant::parse(&s).ok_or_else(|| format!("must be \"bench\", \"engine\" or \"both\", not \"{s}\""))
            })?.unwrap_or_default(),
            heat: a.opt("heat", boolean)?.unwrap_or(false),
        },
        "regions" => Command::Regions { lo: a.opt("lo", addr)?.unwrap_or(0), hi: a.opt("hi", addr)?.unwrap_or(0xFFFF) },
        "inspect" => Command::Inspect { addr: a.req("addr", addr)? },
        "bookmark" => Command::Bookmark {
            id: a.opt("id", string)?,
            name: a.req("name", string)?,
            addr: a.req("addr", addr)?,
            len: a.opt("len", u16v)?.unwrap_or(1).max(1),
            comment: a.opt("comment", string)?.unwrap_or_default(),
            color: a.opt("color", string)?,
            this_calibration: a.opt("this_calibration", boolean)?.unwrap_or(false),
        },
        "unbookmark" => Command::Unbookmark { id: a.req("id", string)? },
        "bookmarks" => Command::Bookmarks,
        "notes" => Command::Notes { text: a.opt("text", string)? },
        "compare_load" => {
            let path = a.req("path", string)?;
            let full = base.join(&path);
            let image = std::fs::read(&full).map_err(|e| format!("compare_load: cannot read {}: {e}", full.display()))?;
            if let Some(want) = a.opt("image_hash", string)? {
                let got = image_hash(&image);
                if got != want {
                    return Err(format!("compare_load: {} has image_hash {got}, but the request expects {want}", full.display()));
                }
            }
            Command::CompareLoad { path, image }
        }
        "compare_bytes" => Command::CompareBytes {
            mask_header: a.opt("mask_header", boolean)?.unwrap_or(true),
            mask_fill: a.opt("mask_fill", boolean)?.unwrap_or(true),
            masks: a.opt("masks", masks)?.unwrap_or_default(),
            limit: a.opt("limit", usizev)?.unwrap_or(200),
        },
        "compare_regions" => Command::CompareRegions {
            mask_header: a.opt("mask_header", boolean)?.unwrap_or(true),
            mask_fill: a.opt("mask_fill", boolean)?.unwrap_or(true),
            masks: a.opt("masks", masks)?.unwrap_or_default(),
        },
        "compare_functions" => Command::CompareFunctions { filter: a.opt("filter", string)?.unwrap_or_else(|| "all".into()), limit: a.opt("limit", usizev)?.unwrap_or(500) },
        "compare_function" => Command::CompareFunction { a: a.req("a", addr)? },
        "compare_cal" => Command::CompareCal { filter: a.opt("filter", string)?.unwrap_or_else(|| "changed".into()), limit: a.opt("limit", usizev)?.unwrap_or(500) },
        "compare_entry" => Command::CompareEntry { entry: a.req("entry", string)? },
        "compare_copy" => Command::CompareCopy { entries: a.opt("entries", string_list)?.unwrap_or_default(), changed: a.opt("changed", boolean)?.unwrap_or(false) },
        "a9l_readings" => Command::A9lReadings,
        "codes" => Command::Codes,
        "routine" => {
            a.one_of("text", "builtin")?;
            let source = match a.opt("text", string)? {
                Some(t) => RoutineSource::Text(t),
                None => RoutineSource::Builtin(a.req("builtin", string)?),
            };
            Command::Routine { source, max_seconds: a.opt("max_seconds", num)? }
        }
        "log" => Command::Log,
        "dcl_attach" => Command::DclAttach,
        "dcl_detach" => Command::DclDetach,
        "dcl_handshake" => Command::DclHandshake,
        "dcl_send" => {
            a.one_of("bytes", "words")?;
            match a.opt("bytes", bytes)? {
                Some(b) => {
                    let listen_s = a.opt("listen_s", num)?.unwrap_or(1.0);
                    if a.opt("rows", |_| Ok(()))?.is_some() || a.opt("blocks", |_| Ok(()))?.is_some() {
                        return Err("dcl_send: 'rows' and 'blocks' go with 'words' (CART mode), not 'bytes'".into());
                    }
                    Command::DclSend(DclMessage::Uart { bytes: b, listen_s })
                }
                None => {
                    if a.opt("listen_s", |_| Ok(()))?.is_some() {
                        return Err("dcl_send: 'listen_s' goes with 'bytes' (UART mode), not 'words'".into());
                    }
                    let words = a.req("words", dcl_words)?;
                    let words: [Option<u16>; 4] = words.try_into().map_err(|w: Vec<Option<u16>>| format!("dcl_send: 'words' has {} entries, not 4 (IW1 of frames 0-3)", w.len()))?;
                    let rows = a.opt("rows", |v| v.as_array().ok_or_else(|| format!("must be an array of arrays, not {v}"))?.iter().map(dcl_words).collect::<Result<Vec<_>, _>>())?.unwrap_or_default();
                    Command::DclSend(DclMessage::Block { words, rows, blocks: a.opt("blocks", |v| ranged(v, 1, 8))?.unwrap_or(1) })
                }
            }
        }
        "dcl_command" => Command::DclCommand { code: a.req("code", byte)?, nibble: a.req("nibble", |v| ranged(v, 0, 15))?, param: a.opt("param", |v| ranged(v, 0, 0x0FFF))?.unwrap_or(0) },
        "dcl_baud" => Command::DclBaud { baud: a.req("baud", |v| ranged(v, 0, u32::MAX as i64))? },
        "dcl_pids" => Command::DclPids { rows: a.req("pids", pid_rows)? },
        "dcl_faults" => Command::DclFaults,
        "dcl_koeo" => Command::DclKoeo { max_blocks: a.opt("max_blocks", usizev)?, numberless: a.opt("numberless", numberless)? },
        "dcl_frames" => Command::DclFrames { last: a.opt("last", usizev)? },
        other => unreachable!("'{other}' is in COMMANDS but has no parser"),
    };
    a.finish()?;
    Ok(c)
}

/// A command as a request object (the inverse of [`parse_command`]; the core writes it).
pub fn command_json(c: &Command) -> Json {
    to_json(&c.to_value())
}

// ------------------------------------------------------------------------------ the loop

/// Handles one request object: `help` here, everything else through the session.
fn handle_request(session: &mut Session, request: &Json, base: &Path) -> Json {
    let name = request.get("cmd").and_then(Json::as_str);
    let id = request.get("id");
    if name == Some("help") {
        let r = request.as_object().ok_or_else(String::new).and_then(|map| {
            let mut a = Args::new(command_spec("help").expect("in the table"), map);
            a.no_unknown_fields()?;
            let command = a.opt("command", string)?;
            a.finish()?;
            help_value(command.as_deref())
        });
        return match r {
            Ok(mut v) => {
                if let (Some(id), Some(o)) = (id, v.as_object_mut()) {
                    // Keep the usual order: ok, cmd, id, then the fields.
                    let rest: Vec<(String, Json)> = o.iter().skip(2).map(|(k, v)| (k.clone(), v.clone())).collect();
                    o.retain(|k, _| k == "ok" || k == "cmd");
                    o.insert("id".into(), id.clone());
                    o.extend(rest);
                }
                v
            }
            Err(e) => response_json(name, id, &Err(e)),
        };
    }
    if let Some(spec) = name.and_then(|n| LEDGER_COMMANDS.iter().find(|c| c.name == n)) {
        let r = request.as_object().ok_or_else(|| "a request must be a JSON object".to_string()).and_then(|map| {
            let mut a = Args::new(spec, map);
            a.no_unknown_fields()?;
            match spec.name {
                "ledgers" => {
                    let dir = a.opt("dir", string)?;
                    a.finish()?;
                    session.load_ledgers(dir.as_deref(), base)
                }
                "reverify" => {
                    let path = a.opt("path", string)?.map(|p| near(base, &p));
                    let logs = a.opt("logs", boolean)?.unwrap_or(true);
                    let entries = a.opt("entries", string_list)?.unwrap_or_default();
                    a.finish()?;
                    session.reverify(path.as_deref(), logs, &entries, &|s, text, dir| replay_lines(s, text, dir))
                }
                _ => {
                    a.finish()?;
                    session.ledger_value()
                }
            }
        });
        return response_json(name, id, &r);
    }
    if let Some(spec) = name.and_then(|n| STRATEGY_COMMANDS.iter().find(|c| c.name == n)) {
        let r = request.as_object().ok_or_else(|| "a request must be a JSON object".to_string()).and_then(|map| {
            let mut a = Args::new(spec, map);
            a.no_unknown_fields()?;
            match spec.name {
                "strategy" => {
                    let key = a.req("key", string)?;
                    a.finish()?;
                    session.strategy_value(&key)
                }
                _ => {
                    a.finish()?;
                    session.strategies_value()
                }
            }
        });
        return response_json(name, id, &r);
    }
    let r = parse_command(request, base).and_then(|c| session.execute(c));
    response_json(name, id, &r)
}

/// Handles one input line. Blank lines and lines starting with `#` or `//` give no response.
pub fn handle_line(session: &mut Session, line: &str, base: &Path) -> Option<Json> {
    let t = line.trim();
    if t.is_empty() || t.starts_with('#') || t.starts_with("//") {
        return None;
    }
    let request: Json = match serde_json::from_str(t) {
        Ok(v) => v,
        Err(e) => return Some(response_json(None, None, &Err(format!("not valid JSON: {e}")))),
    };
    Some(handle_request(session, &request, base))
}

/// What [`serve`] or [`replay`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Served {
    pub responses: usize,
    pub errors: usize,
}

/// The next line of `input` without its line ending: `None` at the end, `Some(Err(..))` for a
/// line that is not UTF-8 (it is consumed, so reading carries on with the next one).
fn next_line(input: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<Option<Result<String, String>>> {
    buf.clear();
    if input.read_until(b'\n', buf)? == 0 {
        return Ok(None);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Some(String::from_utf8(buf.clone()).map_err(|e| format!("the line is not UTF-8 text ({e}); requests must be UTF-8 JSON"))))
}

fn emit(output: &mut impl Write, s: &mut Served, r: &Json) -> io::Result<bool> {
    s.responses += 1;
    let ok = r.get("ok") == Some(&Json::Bool(true));
    if !ok {
        s.errors += 1;
    }
    writeln!(output, "{r}")?;
    output.flush()?;
    Ok(ok)
}

/// Reads requests from `input` until it ends, writing one response line each (flushed, so a
/// driver reading the pipe sees every answer at once). A line that is not UTF-8 gets an error
/// response like any other bad line.
pub fn serve(session: &mut Session, mut input: impl BufRead, mut output: impl Write, base: &Path) -> io::Result<Served> {
    let mut s = Served::default();
    let mut buf = Vec::new();
    while let Some(line) = next_line(&mut input, &mut buf)? {
        let r = match line {
            Ok(text) => handle_line(session, &text, base),
            Err(e) => Some(response_json(None, None, &Err(e))),
        };
        if let Some(r) = r {
            emit(&mut output, &mut s, &r)?;
        }
    }
    Ok(s)
}

/// Replays a command log into `session` (normally a fresh one). Each line is a request, or a
/// whole `log` response (`{"ok":true,"cmd":"log",...,"commands":[...]}`), whose commands are
/// replayed in order. `load` checks `image_hash` when the log has it. Replaying stops at the
/// first command that fails, because every logged command succeeded when it was recorded: a
/// failure means the replay has gone a different way.
pub fn replay(session: &mut Session, mut input: impl BufRead, mut output: impl Write, base: &Path) -> io::Result<Served> {
    let mut s = Served::default();
    let mut buf = Vec::new();
    while let Some(line) = next_line(&mut input, &mut buf)? {
        let text = match line {
            Ok(t) => t,
            Err(e) => {
                emit(&mut output, &mut s, &response_json(None, None, &Err(e)))?;
                return Ok(s);
            }
        };
        let t = text.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("//") {
            continue;
        }
        let requests: Vec<Json> = match serde_json::from_str::<Json>(t) {
            Ok(Json::Object(o)) if o.get("cmd") == Some(&Json::String("log".into())) && o.contains_key("ok") => {
                // A truncated log is missing commands, so replaying it would build a different
                // machine without saying so.
                if o.get("truncated") == Some(&Json::Bool(true)) {
                    let e = "this log is truncated (the session ran more commands than the log keeps); it cannot reproduce the session".to_string();
                    emit(&mut output, &mut s, &response_json(None, None, &Err(e)))?;
                    return Ok(s);
                }
                match o.get("commands") {
                    Some(Json::Array(a)) => a.clone(),
                    _ => vec![Json::Object(o)],
                }
            }
            Ok(v) => vec![v],
            Err(e) => {
                emit(&mut output, &mut s, &response_json(None, None, &Err(format!("not valid JSON: {e}"))))?;
                return Ok(s);
            }
        };
        for req in &requests {
            if !emit(&mut output, &mut s, &handle_request(session, req, base))? {
                return Ok(s);
            }
        }
    }
    Ok(s)
}

/// The directory relative `load` paths resolve against: the script's (or replay file's)
/// directory, otherwise the working directory.
pub fn base_dir(script: Option<&Path>) -> PathBuf {
    script.and_then(Path::parent).filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(v: Json) -> Result<Command, String> {
        parse_command(&v, Path::new("."))
    }

    #[test]
    fn a_truncated_log_is_refused() {
        let mut s = Session::new();
        let mut out = Vec::new();
        let log = r#"{"ok":true,"cmd":"log","count":0,"truncated":true,"commands":[]}"#;
        let r = replay(&mut s, log.as_bytes(), &mut out, Path::new(".")).unwrap();
        assert_eq!((r.responses, r.errors), (1, 1));
        assert!(String::from_utf8(out).unwrap().contains("truncated"));
        // The same log, complete, replays (nothing to do).
        let ok = log.replace(r#""truncated":true"#, r#""truncated":false"#);
        let r = replay(&mut s, ok.as_bytes(), &mut Vec::new(), Path::new(".")).unwrap();
        assert_eq!((r.responses, r.errors), (0, 0));
    }

    #[test]
    fn requests_map_to_commands() {
        assert_eq!(parse(json!({"cmd":"run","seconds":2})), Ok(Command::Run(RunLength::Seconds(2.0))));
        assert_eq!(parse(json!({"cmd":"run","instructions":1000})), Ok(Command::Run(RunLength::Instructions(1000))));
        assert_eq!(parse(json!({"cmd":"read","addr":"0x9574","len":4})), Ok(Command::Read { addr: 0x9574, len: 4 }));
        assert_eq!(parse(json!({"cmd":"poke_cal","addr":38260,"bytes":"40 41"})), Ok(Command::PokeCal { addr: 0x9574, bytes: vec![0x40, 0x41] }));
        assert_eq!(parse(json!({"cmd":"write_ram","addr":"0x300","bytes":[1,"0x02"]})), Ok(Command::WriteRam { addr: 0x300, bytes: vec![1, 2] }));
        assert_eq!(parse(json!({"cmd":"diff","a":"x","b":"current"})), Ok(Command::Diff { a: "x".into(), b: None }));
        assert_eq!(parse(json!({"cmd":"set_hsi","pins":"0xF7"})), Ok(Command::SetHsi { pins: 0xF7 }));
        assert_eq!(parse(json!({"cmd":"set_pip_rpm","rpm":800})), Ok(Command::SetPipRpm { rpm: 800.0, pips_per_rev: None }));
        assert_eq!(parse(json!({"cmd":"set_pip_rpm","rpm":800,"pips_per_rev":3})), Ok(Command::SetPipRpm { rpm: 800.0, pips_per_rev: Some(3) }));
        assert_eq!(parse(json!({"cmd":"set_hsi_wave","pin":6,"hz":12.5})), Ok(Command::SetHsiWave { pin: 6, hz: 12.5 }));
        assert_eq!(parse(json!({"cmd":"drop_snapshot","name":"a"})), Ok(Command::DropSnapshot { name: "a".into() }));
        assert_eq!(parse(json!({"cmd":"outputs","last":5})), Ok(Command::Outputs { last: Some(5) }));
        let e = parse(json!({"cmd":"engine","mode":"crank","throttle":10,"gear":2})).unwrap();
        let Command::Engine(s) = e else { panic!() };
        assert_eq!((s.mode, s.throttle, s.gear, s.rpm), (Some(EngineMode::Crank), Some(10.0), Some(2), None));
    }

    /// Every engine field survives the trip through a request and back, so a logged engine
    /// command (the UI's log holds `to_value`) replays as sent.
    #[test]
    fn every_engine_field_round_trips() {
        use eec_emu::engine::IgnitionChoice;
        use eec_emu::session::EngineSettings;
        let c = Command::Engine(EngineSettings {
            mode: Some(EngineMode::Run),
            rpm: Some(1500.0),
            hold: Some(true),
            throttle: Some(12.5),
            brake: Some(3.0),
            gear: Some(4),
            mph: Some(55.0),
            ambient: Some(-5.0),
            temperature: Some(20.0),
            warmup_rate: Some(60.0),
            ignition: Some(IgnitionChoice::Edis6),
            spark_out_open: Some(true),
            coil_open: Some(5),
            signature_pip: Some(false),
            coolant: Some(90.0),
            intake_air: Some(35.0),
        });
        assert_eq!(parse(command_json(&c)), Ok(c));
    }

    #[test]
    fn bad_requests_say_what_is_wrong() {
        for (req, part) in [
            (json!({"cmd":"run"}), "exactly one"),
            (json!({"cmd":"run","seconds":1,"instructions":5}), "exactly one"),
            (json!({"cmd":"read","addr":"0x10000"}), "0 to 65535"),
            (json!({"cmd":"read","addr":"zz"}), "hex string"),
            (json!({"cmd":"read","adr":1}), "missing 'addr'"),
            (json!({"cmd":"info","bogus":1}), "unknown field(s) bogus"),
            (json!({"cmd":"set_ad","channel":3,"counts":2000}), "0 to 1023"),
            (json!({"cmd":"poke_cal","addr":1,"bytes":"123"}), "hex digit pairs"),
            (json!({"cmd":"fly"}), "unknown command 'fly'"),
            (json!({"seconds":1}), "missing \"cmd\""),
            (json!([1]), "JSON object"),
            (json!({"cmd":"plant","plant":"car"}), "\"none\", \"bench\""),
            (json!({"cmd":"set_pip_rpm","rpm":800,"pips_per_rev":0}), "1 to 16"),
            (json!({"cmd":"engine","ignition":"dis"}), "\"edis-4\""),
        ] {
            let e = parse(req.clone()).unwrap_err();
            assert!(e.contains(part), "{req}: {e}");
        }
    }

    /// A misspelt or missing field names every field the command takes, and suggests the
    /// nearest one.
    #[test]
    fn field_errors_name_the_expected_fields() {
        let e = parse(json!({"cmd":"read","adr":"0x10"})).unwrap_err();
        assert!(e.contains("read takes: addr (required), len (optional)"), "{e}");
        assert!(e.contains("'adr': did you mean 'addr'?") && e.contains("missing 'addr'"), "{e}");
        let e = parse(json!({"cmd":"read","addr":"0x10","lenght":2})).unwrap_err();
        assert!(e.contains("'lenght': did you mean 'len'?") && e.contains("read takes: addr (required), len (optional)"), "{e}");
        let e = parse(json!({"cmd":"table_cells","addr":1,"rows":2})).unwrap_err();
        assert!(e.contains("missing 'cols'") && e.contains("signed (optional)"), "{e}");
        let e = parse(json!({"cmd":"info","x":1})).unwrap_err();
        assert!(e.contains("info takes no fields"), "{e}");
        let e = parse(json!({"cmd":"routine"})).unwrap_err();
        assert!(e.contains("text (exactly one of these), builtin (exactly one of these)"), "{e}");
    }

    #[test]
    fn responses_put_ok_first_and_flatten_the_fields() {
        let r: Response = Ok(Value::Map(vec![("x".into(), Value::Int(1)), ("y".into(), Value::Num(0.5))]));
        let id = json!(7);
        assert_eq!(response_json(Some("run"), Some(&id), &r).to_string(), r#"{"ok":true,"cmd":"run","id":7,"x":1,"y":0.5}"#);
        let e: Response = Err("nope".into());
        assert_eq!(response_json(Some("run"), None, &e).to_string(), r#"{"ok":false,"cmd":"run","error":"nope"}"#);
    }

    #[test]
    fn the_loop_answers_every_line_and_keeps_going_after_errors() {
        let mut s = Session::new();
        let input = "# comment\n\n{\"cmd\":\"info\"}\nnot json\n{\"cmd\":\"run\",\"seconds\":1}\n";
        let mut out = Vec::new();
        let served = serve(&mut s, input.as_bytes(), &mut out, Path::new(".")).unwrap();
        assert_eq!(served, Served { responses: 3, errors: 3 });
        let lines: Vec<Json> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(lines[0]["error"].as_str().unwrap().contains("no image loaded"));
        assert!(lines[1]["error"].as_str().unwrap().contains("not valid JSON"));
    }

    /// A line that is not UTF-8 is answered with an error and the loop carries on (it used to
    /// end the session).
    #[test]
    fn a_non_utf8_line_gets_an_error_and_the_loop_goes_on() {
        let mut s = Session::new();
        let mut input: Vec<u8> = b"{\"cmd\":\"help\",\"command\":\"info\"}\n".to_vec();
        input.extend_from_slice(b"{\"cmd\":\"info\xff\xfe\"}\r\n");
        input.extend_from_slice(b"{\"cmd\":\"help\",\"command\":\"run\",\"id\":3}");
        let mut out = Vec::new();
        let served = serve(&mut s, input.as_slice(), &mut out, Path::new(".")).unwrap();
        assert_eq!(served, Served { responses: 3, errors: 1 });
        let lines: Vec<Json> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines[1]["ok"], false);
        assert!(lines[1]["error"].as_str().unwrap().contains("not UTF-8"), "{}", lines[1]);
        assert_eq!(lines[2]["ok"], true, "the line after it (with no final newline) is still answered");
        assert_eq!(lines[2]["id"], 3);
        assert_eq!(lines[2]["commands"][0]["name"], "run");
    }

    /// help is generated from COMMANDS; it works with no image loaded and lists every command
    /// the parser knows, each with the fields the parser takes.
    #[test]
    fn help_lists_every_command_and_field() {
        let mut s = Session::new();
        let h = handle_line(&mut s, "{\"cmd\":\"help\",\"id\":\"h\"}", Path::new(".")).unwrap();
        assert_eq!(h["ok"], true);
        let keys: Vec<&String> = h.as_object().unwrap().keys().collect();
        assert_eq!(&keys[..3], ["ok", "cmd", "id"]);
        let names: Vec<&str> = h["commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
        assert_eq!(names, COMMANDS.iter().map(|c| c.name).collect::<Vec<_>>());
        let one = handle_line(&mut s, "{\"cmd\":\"help\",\"command\":\"set_pip_rpm\"}", Path::new(".")).unwrap();
        let fields: Vec<&str> = one["commands"][0]["fields"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(fields, ["rpm", "pips_per_rev"]);
        assert!(handle_line(&mut s, "{\"cmd\":\"help\",\"command\":\"fly\"}", Path::new(".")).unwrap()["error"].as_str().unwrap().contains("unknown command"));
        assert!(handle_line(&mut s, "{\"cmd\":\"help\",\"comand\":\"run\"}", Path::new(".")).unwrap()["error"].as_str().unwrap().contains("did you mean 'command'"));
    }

    /// Every command in the table parses (no "unknown command"), and every field in the table is
    /// one its parser accepts: a request with any one table field is never refused as unknown.
    #[test]
    fn every_command_and_field_in_the_table_is_parsed() {
        for c in COMMANDS.iter().filter(|c| c.name != "help") {
            let e = parse(json!({"cmd": c.name})).err().unwrap_or_default();
            assert!(!e.contains("unknown command"), "{}", c.name);
            for f in c.fields {
                let e = parse(json!({"cmd": c.name, f.name: "x"})).err().unwrap_or_default();
                assert!(!e.contains("unknown field"), "{}.{}: {e}", c.name, f.name);
            }
        }
    }

    #[test]
    fn edit_distance_counts_single_changes() {
        assert_eq!(edit_distance("addr", "addr"), 0);
        assert_eq!(edit_distance("adr", "addr"), 1);
        assert_eq!(edit_distance("lenght", "len"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
    }
}
