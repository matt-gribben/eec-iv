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

use eec_emu::bounded::{self, MAX_IMAGE_BYTES, MAX_LINE_BYTES};
use eec_emu::bus65::LsiModel;
use eec_emu::debug::WatchOn;
use eec_emu::engine::{EngineMode, IgnitionChoice};
use eec_emu::power::KeyPosition;
use eec_emu::session::{image_hash, Addr, BankLayout, Command, DclMessage, EngineSettings, FindWhat, PlantKind, Response, RoutineSource, RunLength, Session, Value, CURRENT};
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
const BANK_ADDR: &str = "address: a number or a \"0x\" hex string, optionally in an 8065 bank as \"<bank>:0x....\" (\"1:0x2132\")";
const BANKS: &str = "array of bank numbers 0-15, one per file slot in file order";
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
        about: "Loads an image (32, 56 or 64 KB; an 8065's 112, 216, 224 or 256 KB); clears the plant, inputs, edits, snapshots and the command log.",
        fields: &[
            f("path", "string", Required, "file to load; relative to the script (or replay file) directory, else the working directory"),
            f("image_hash", "string", Optional, "the file's hash as the command log writes it (\"fnv1a64:...\"); a different file is refused"),
            f("bank_map", BANKS, Optional, "a multi-bank 8065 image's bank of each slot, instead of detecting it; 216 and 224 KB dumps need one"),
            f("short_bank", "integer 0-15", Optional, "with bank_map, a 216 KB dump's bank whose slot holds 0x2000-0xDFFF only"),
            f("states_per_second", "integer 1000000-10000000", Optional, "machine rate for this load only, overriding the ledger or default"),
        ],
    },
    CommandSpec { name: "info", about: "The image (identity, definition, hooks) and the machine.", fields: &[] },
    CommandSpec { name: "reset", about: "Power-on reset: rebuilt from the image with the edits re-applied; inputs and plant stay.", fields: &[] },
    CommandSpec { name: "key_cycle", about: "Key off and on keeping Keep-Alive Memory (needs a key-cycle profile).", fields: &[] },
    CommandSpec { name: "kam_read", about: "The bytes a power loss keeps (Keep-Alive Memory, and on an 8065 its register file) in address order, as hex, with their ranges (needs a key-cycle profile).", fields: &[] },
    CommandSpec {
        name: "kam_restore",
        about: "Puts back bytes kam_read gave for the same strategy and powers the module off and on keeping them, as a car whose battery stayed connected (needs a key-cycle profile and the key giving power).",
        fields: &[f("bytes", BYTES, Required, "exactly kam_read's count")],
    },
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
    CommandSpec {
        name: "set_ext",
        about: "Sets an 8065 external converter input, not an on-chip A/D channel.",
        fields: &[f("channel", "integer 0-31", Required, "converter channel"), f("counts", "integer 0-65535", Required, "raw converter word")],
    },
    CommandSpec { name: "set_hsi", about: "Sets the HSI pin levels (bit n = HSIn, 1 = high).", fields: &[f("pins", "integer 0-255", Required, "pin levels")] },
    CommandSpec {
        name: "set_lsi",
        about: "Sets the 8065 I/O expander's input model (a host setting).",
        fields: &[f("lsi_model", "loopback, echo or fixed:AA,BB,CC,DD", Required, "loopback (the default): LSI A follows LSO A by the traced rule, LSI D echoes the low 7 bits of LSO D")],
    },
    CommandSpec {
        name: "set_transponder",
        about: "Sets the key's transponder as the immobiliser reads it; a strategy's PATS route is laid only with a valid key.",
        fields: &[f("transponder", "valid, none or wrong", Required, "valid (the default)")],
    },
    CommandSpec {
        name: "set_pats_route",
        about: "Chooses the PATS route in place of the ledger's, one its [profile.pats] holds the data for (switch is the PATS-delete tune of a module ledger); a load drops the choice.",
        fields: &[f("route", "ledger, module, switch or state", Required, "ledger: the ledger's own route again")],
    },
    CommandSpec {
        name: "scp_request",
        about: "A tester on the module's SCP bus sends a diagnostic request (a mode and its arguments), the machine runs for wait_s and the response lists the frames the strategy sent the tester (needs [machine.scp]; the tester stays on the bus until a load).",
        fields: &[
            f("functional", "integer 0-255", Optional, "the function address the request goes to (this or physical)"),
            f("physical", "integer 0-255", Optional, "the node address the request goes to"),
            f("data", "array of 1-8 bytes", Required, "the mode and its arguments"),
            f("source", "integer 0-255", Optional, "the tester's node address (default 0xF1)"),
            f("listen", "array of bytes", Optional, "function addresses whose frames the tester acknowledges, besides frames to its own address"),
            f("type", "integer 0-255", Optional, "the frame's type byte (default 0x61 functional, 0xC4 physical)"),
            f("wait_s", "number", Optional, "emulated seconds to run for the answer (default 0.5, at most 60)"),
        ],
    },
    CommandSpec { name: "scp_frames", about: "The last frames on the SCP bus, the strategy's and other nodes', as a bus monitor lists them.", fields: &[f("last", "integer", Optional, "how many of each (default all kept)")] },
    CommandSpec { name: "scan_links", about: "The scan tool's links (dcl, scp, self_test), each operation true or the reason it is refused, and the link the tool is on.", fields: &[] },
    CommandSpec { name: "scan_state", about: "Where the scan tool's job is: idle, busy, done with its result, or failed with why; a live list's latest values.", fields: &[] },
    CommandSpec {
        name: "scan_connect",
        about: "Plugs the scan tool into a link and connects: on DCL the handshake (or the rate of frames already coming), on SCP the tester on the bus. The machine runs until it ends.",
        fields: &[f("link", "dcl, scp or self_test", Required, "the link"), f("max_s", "number", Optional, "the longest the machine runs for it (default 150, at most 600)")],
    },
    CommandSpec { name: "scan_disconnect", about: "Unplugs the scan tool (DCL: the host off the CART; SCP: the tester off the bus).", fields: &[] },
    CommandSpec {
        name: "scan_live",
        about: "The module's live values through the scan tool: on SCP the supported-PID maps then each PID (decoded with the ledger's PID file), on DCL the profile's PIDs; repeat reads round and round, running max_s and going on.",
        fields: &[
            f("pids", "array of bytes", Optional, "the PIDs to read (default all the module offers)"),
            f("repeat", "boolean", Optional, "read round and round until scan_stop"),
            f("max_s", "number", Optional, "the longest the machine runs (default 150; 2 when repeating)"),
        ],
    },
    CommandSpec {
        name: "scan_codes",
        about: "The trouble codes through the scan tool, each with its description: stored (OBD-II mode 03, DCL command 26) or pending (mode 07).",
        fields: &[f("class", "stored or pending", Optional, "stored (the default)"), f("max_s", "number", Optional, "the longest the machine runs")],
    },
    CommandSpec { name: "scan_clear", about: "Clears the stored codes through the scan tool (OBD-II mode 04, the DCL profile's clear command).", fields: &[f("max_s", "number", Optional, "the longest the machine runs")] },
    CommandSpec { name: "scan_freeze", about: "The freeze frame through the scan tool (OBD-II mode 02, frame 00).", fields: &[f("max_s", "number", Optional, "the longest the machine runs")] },
    CommandSpec {
        name: "scan_self_test",
        about: "The self-test through the scan tool and the codes it finds: on SCP the ledger's [self_test.link] requests, on DCL command 25.",
        fields: &[f("test", "koeo or koer", Required, "engine off or running"), f("max_s", "number", Optional, "the longest the machine runs (default 150)")],
    },
    CommandSpec {
        name: "scan_raw",
        about: "One request through the scan tool, as written: on DCL a command (code, nibble, param), on SCP a frame from the tester (as scp_request) and its answers.",
        fields: &[
            f("code", "byte", OneOf, "DCL: the command code"),
            f("nibble", "integer 0-15", Optional, "DCL: the length nibble (with code)"),
            f("param", "integer 0-4095", Optional, "DCL: the 12-bit parameter (with code)"),
            f("functional", "byte", OneOf, "SCP: the functional target"),
            f("physical", "byte", OneOf, "SCP: the physical target (a node)"),
            f("type", "byte", Optional, "SCP: the header's type byte"),
            f("source", "byte", Optional, "SCP: the tester's address"),
            f("listen", BYTES, Optional, "SCP: the answer targets to listen on"),
            f("data", BYTES, Optional, "SCP: the data bytes (with functional or physical)"),
            f("wait_s", "number", Optional, "SCP: seconds to listen for answers"),
            f("max_s", "number", Optional, "the longest the machine runs"),
        ],
    },
    CommandSpec { name: "scan_stop", about: "Ends the scan tool's job under way, with no result.", fields: &[] },
    CommandSpec {
        name: "stored_codes",
        about: "The codes the strategy keeps in RAM, read through its ledger's code table (needs the obd capability).",
        fields: &[],
    },
    CommandSpec {
        name: "fault_add",
        about: "A wire fault on an analogue input: a ledger signal (its wiring under the faults capability gives what the fault reads) or a raw ad:<n> / ext:<n> input. Faults outlive a reset and a key cycle; a load clears them.",
        fields: &[
            f("spec", "text", OneOf, "the fault as one line: '<target> <kind> [at <s>] [for <s>] [as <label>]', e.g. 'ect open for 20'"),
            f("target", "text", OneOf, "a signal name or alias, or ad:<n> / ext:<n>"),
            f("kind", "open, short-ground, short-vref or counts", Optional, "with target: what is wrong with the wire"),
            f("counts", "integer", Optional, "with kind counts: what the input reads"),
            f("at", "seconds", Optional, "with target: starts this long from now (default now)"),
            f("for", "seconds", Optional, "with target: lasts this long (default until cleared)"),
            f("label", "text", Optional, "with target: a name to clear it by"),
        ],
    },
    CommandSpec {
        name: "fault_clear",
        about: "Clears faults: one by id, those with a label, those on a target, or all.",
        fields: &[
            f("id", "integer", OneOf, "the fault's id"),
            f("label", "text", OneOf, "the label it was added with"),
            f("target", "text", OneOf, "a signal name or alias, or ad:<n> / ext:<n>"),
            f("name", "text", OneOf, "the faults with this label, else those on this target"),
            f("all", "true", OneOf, "every fault"),
        ],
    },
    CommandSpec { name: "faults", about: "The faults, each with where it is in its window, and the codes the module has stored (obd capability).", fields: &[] },
    CommandSpec { name: "fault_targets", about: "What can be faulted: the named analogue inputs with their wiring where the ledger gives it, and the raw inputs.", fields: &[] },
    CommandSpec {
        name: "stop_hlos_writes",
        about: "The DUCE drops the strategy's HLOS count writes, so it enters limp-home (needs the hlos capability; a reset keeps it).",
        fields: &[f("on", "true or false", Required, "true stops the writes, false lets them through")],
    },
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
    CommandSpec {
        name: "set_hsi_pulse",
        about: "A pulse train on an undriven HSI pin, up to 10000 Hz. Use set_hsi_wave with hz 0 to stop.",
        fields: &[
            f("pin", "integer 0-7", Required, "HSI pin"),
            f("high_states", "integer 1-4294967295", Required, "high duration in machine states"),
            f("low_states", "integer 1-4294967295", Required, "low duration in machine states"),
        ],
    },
    CommandSpec { name: "inputs", about: "The inputs as set and as the module sees them: A/D, HSI levels, waves, input ports.", fields: &[] },
    CommandSpec {
        name: "outputs",
        about: "The module's recent outputs: LSO port changes and HSO commands, newest last.",
        fields: &[f("last", "integer 0-16384", Optional, "how many of each; default 100")],
    },
    CommandSpec { name: "plant", about: "What the module is plugged into.", fields: &[f("plant", "\"none\", \"bench\" or \"engine\"", Required, "bench needs a bench profile, engine an engine profile")] },
    CommandSpec {
        name: "charge_plant",
        about: "Attach an image-bound cylinder air model, or detach with no profile.",
        fields: &[f("profile", "string", Optional, "external TOML text (up to 16 KiB); logged for replay")],
    },
    CommandSpec {
        name: "charge_engine",
        about: "Project a conditional cycle from the attached charge model. No actuator or pin feedback.",
        fields: &[
            f("engine", "string", Required, "engine/1 TOML text, at most 16 KiB"),
            f("cell", "string", Required, "test-cell TOML text, at most 16 KiB"),
        ],
    },
    CommandSpec {
        name: "charge_feedback",
        about: "Arm a simulated crank and sync pair for handoff to shaft angle.",
        fields: &[f("crank", "integer 0-7", Required, "square-wave HSI"), f("sync", "integer 0-7", Required, "one-sector-low HSI")],
    },
    CommandSpec { name: "charge", about: "Read the last completed cylinder fill estimate, source and optional cycle.", fields: &[] },
    CommandSpec { name: "charge_sectors", about: "Read recent completed mechanical sectors with their own fill, cylinder and work.", fields: &[] },
    CommandSpec {
        name: "plant_files",
        about: "The engine and vehicle files the engine plant runs the strategy on, by id (definitions/engines/, definitions/vehicles/); a field left out is the ledger's link. A running engine plant is rebuilt on them. Replies with the files in use and those on offer.",
        fields: &[f("engine", "string", Optional, "an engine file id, e.g. ford-cosworth-bob-2.9-24v; same cylinder count as the strategy's own"), f("vehicle", "string", Optional, "a vehicle file id")],
    },
    CommandSpec {
        name: "engine",
        about: "Changes the simulated engine's controls and reports its state (engine plant only).",
        fields: &[
            f("mode", "\"off\", \"crank\" or \"run\"", Optional, "the key and starter"),
            f("hold", "true or false", Optional, "hold the RPM at rpm (a dyno)"),
            f("rpm", "number 0-10000", Optional, "target RPM with hold, and the cranking speed"),
            f("throttle", "number 0-100", Optional, "percent"),
            f("brake", "number 0-100", Optional, "percent"),
            f("ac", "true or false", Optional, "the driver's air-conditioning request (works the switch input the profile names for it)"),
            f("steer", "true or false", Optional, "the driver steers against a load (the power-steering switch and the pump's load, where the profile and the car have them)"),
            f("od_cancel", "true or false", Optional, "the driver holds an automatic's overdrive cancel button pressed (works the switch input the profile names for it)"),
            f("launch_rpm", "number, 0 or 1000 up", Optional, "a manual car's launch: the engine speed the driver holds while slipping the clutch on a take-off; 0 = off"),
            f("gear", "integer 0-5", Optional, "0 = neutral (a manual car)"),
            f("lever", "string", Optional, "an automatic's lever position, as its transmission file names it (P, R, N, OD, ...)"),
            f("hold_speed", "true or false", Optional, "an automatic on rollers: road speed held at mph, the engine free"),
            f("mph", "number 0-200", Optional, "roller speed with hold"),
            f("ambient", "number -40 to 60", Optional, "ambient air, °C"),
            f("temperature", "number -40 to 130", Optional, "coolant and intake air, °C"),
            f("warmup_rate", "number 0-1000", Optional, "multiplies the thermal model's time"),
            f("ignition", "\"auto\", \"tfi\", \"edis-4\", \"edis-6\" or \"edis-8\"", Optional, "the ignition module; auto: from the strategy's ignition selector"),
            f("spark_out_open", "true or false", Optional, "the module's spark output (SPOUT or SAW) disconnected"),
            f("coil_open", "integer 0-15", Optional, "open coils, bit n = coil n (A = bit 0); only coils the ignition has"),
            f("wastegate_shut", "true or false", Optional, "the turbo's wastegate held shut (refused on an engine without one)"),
            f("map_open", "true or false", Optional, "the MAP sensor unplugged (refused for a strategy with no MAP sensor input)"),
            f("cam_open", "true or false", Optional, "the cam (CID) sensor open (refused for a strategy whose engine drives no cam)"),
            f("gearbox_unplugged", "true or false", Optional, "the gearbox's connector unplugged: its solenoids carry no load, its analogue inputs read their open-wire level, its speed sensors give no pulses (refused for a strategy whose ledger names no gearbox signals)"),
            f("runner_solenoid_held_open", "true or false", Optional, "the switched runners' vacuum solenoid held open: the actuator fed vacuum whatever the module commands (refused on an engine whose runners have no vacuum actuator)"),
            f("runner_vacuum_hose_off", "true or false", Optional, "the runners' vacuum hose off at the actuator: it rests on its spring (refused as runner_solenoid_held_open)"),
            f("signature_pip", "true or false", Optional, "cylinder 1's PIP narrow, once per engine cycle (default true)"),
            f("coolant", "number -40 to 130", Optional, "coolant alone, °C, after temperature"),
            f("intake_air", "number -40 to 130", Optional, "intake air alone, °C, after temperature"),
        ],
    },
    CommandSpec {
        name: "read",
        about: "Reads memory without side effects.",
        fields: &[f("addr", BANK_ADDR, Required, "start"), f("len", "integer 1-4096", Optional, "bytes; default 1")],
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
        fields: &[f("addr", BANK_ADDR, Required, "start"), f("bytes", BYTES, Required, "1-4096 bytes")],
    },
    CommandSpec {
        name: "set_cal",
        about: "Calibration edits in the strategy's terms (scalar, flag, table cell, curve point) or raw, as one action: all checked, then written as one undo step. Code is refused.",
        fields: &[f("edits", "list of edits: {target, value | raw | bytes, and the target's fields}", Required, "1-4096 edits")],
    },
    CommandSpec {
        name: "revert_cal",
        about: "Writes the image's bytes as loaded back over each target, as one action.",
        fields: &[f("targets", "list of targets: {target, and the target's fields}", Required, "1-4096 targets")],
    },
    CommandSpec {
        name: "remap",
        about: "Puts a multi-bank image's banks in a new file order for the export; the machine and the edits are unchanged.",
        fields: &[f("order", BANKS, Required, "each bank of the image once, in the new file order")],
    },
    CommandSpec {
        name: "fix_checksum",
        about: "Sets the word at an address (the strategy's FIXSUM word) so its own code checksum sums to zero again; recorded as an edit.",
        fields: &[f("at", BANK_ADDR, Required, "an even word inside a range the checksum sums")],
    },
    CommandSpec {
        name: "save_image",
        about: "Writes the image as it stands (edits in, host patches out, the file's bank order) to a file; the net change is then measured from it.",
        fields: &[
            f("path", "string", Required, "the file to write (relative to the bench's folder, as load)"),
            f("fix_checksum", "true or false", Optional, "fix the checksum first at the ledger's [checksum] fix word when the edits changed the sum; default false"),
        ],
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
        fields: &[f("addr", BANK_ADDR, Required, "start; default ROM bank 8 on an 8065"), f("count", "integer 1-1000", Optional, "instructions; default 20")],
    },
    CommandSpec {
        name: "operands",
        about: "Decode one candidate ROM instruction with static operand addresses, walk membership and execution count.",
        fields: &[f("addr", BANK_ADDR, Required, "instruction start; default ROM bank 8 on an 8065")],
    },
    CommandSpec {
        name: "program",
        about: "The program database's summary: counts, base registers, lookup routines and roots (8061 and 8065 images).",
        fields: &[],
    },
    CommandSpec { name: "functions", about: "Every function the program database found, by entry.", fields: &[] },
    CommandSpec {
        name: "function",
        about: "One function by its entry: blocks, calls, callers, pushes, dispatches, and the memory it reads and writes.",
        fields: &[f("addr", BANK_ADDR, Required, "the function's entry")],
    },
    CommandSpec {
        name: "xrefs",
        about: "References to an address range, and those the instruction at addr makes.",
        fields: &[f("addr", BANK_ADDR, Required, "first address"), f("len", "integer 1-65535", Optional, "bytes; default 1")],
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
            f("addr", BANK_ADDR, Required, "instruction address (banked on an 8065)"),
            f("condition", "expression", Optional, "stop only when it holds (e.g. \"ram.saftot > 20\")"),
            f("log", "text with {expression} parts", Optional, "a log point: write this line and go on"),
            f("temporary", "true or false", Optional, "removed when it stops a run; default false"),
            f("ignore", "integer", Optional, "passes to ignore before stopping; default 0"),
        ],
    },
    CommandSpec { name: "unbreak", about: "Removes the breakpoint at addr, or every breakpoint.", fields: &[f("addr", BANK_ADDR, Optional, "default: all")] },
    CommandSpec {
        name: "watch",
        about: "Sets (or replaces) a watchpoint: stops after an instruction that accesses addr..addr+len.",
        fields: &[
            f("addr", BANK_ADDR, Required, "first byte (banked on an 8065 at 0x2000 or above)"),
            f("len", "integer 1-65535", Optional, "bytes; default 1"),
            f("on", "\"write\", \"change\", \"read\" or \"access\"", Optional, "default \"write\""),
            f("condition", "expression", Optional, "stop only when it holds (after the instruction)"),
        ],
    },
    CommandSpec { name: "unwatch", about: "Removes the watchpoints starting at addr, or every watchpoint.", fields: &[f("addr", BANK_ADDR, Optional, "default: all")] },
    CommandSpec {
        name: "break_on",
        about: "Which events stop a run besides breakpoints and watchpoints (fields left out keep their setting).",
        fields: &[
            f("illegal", "true or false", Optional, "an illegal opcode"),
            f("watchdog", "true or false", Optional, "a watchdog reset"),
            f("interrupts", "list of interrupt numbers", Optional, "interrupt entries to stop at: 0-7 on an 8061, 0-39 on an 8065 (interrupt n is cell 0x2010 + 2n); [] for none"),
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
        fields: &[f("addr", BANK_ADDR, Required, "instruction address (banked on an 8065)"), f("max_seconds", "number, more than 0, at most 3600", Optional, "default 10")],
    },
    CommandSpec { name: "stack", about: "The call stack: return addresses on the stack with their calls and functions.", fields: &[] },
    CommandSpec { name: "eval", about: "The value of an expression now.", fields: &[f("expr", "expression", Required, "e.g. \"R30\", \"word[0x29A]\", \"ram.saftot\"")] },
    CommandSpec {
        name: "last_writer",
        about: "The last instruction that wrote each byte of addr..addr+len (below 0x2000).",
        fields: &[f("addr", ADDR, Required, "first byte"), f("len", "integer 1-256", Optional, "bytes; default 1")],
    },
    CommandSpec { name: "debug_log", about: "The lines log points wrote.", fields: &[f("last", "integer", Optional, "only the last n lines")] },
    CommandSpec {
        name: "track_writes",
        about: "Keep the last writer of every byte below 0x2000 from the next run on, or stop (dropping the record). Kept anyway while a watchpoint is set; costs run speed.",
        fields: &[f("on", "true or false", Required, "")],
    },
    CommandSpec {
        name: "track_reads",
        about: "Count data reads per location (read heat) from the next run on, or stop (dropping the counts). Instruction fetches are not counted.",
        fields: &[f("on", "true or false", Required, "")],
    },
    CommandSpec {
        name: "regions",
        about: "The region map: what each run of bytes is (ledger entry, recorded lookup, code, data, fill, RAM) between two addresses in one bank.",
        fields: &[f("lo", BANK_ADDR, Required, "first address"), f("hi", BANK_ADDR, Required, "last address (same bank)")],
    },
    CommandSpec {
        name: "inspect",
        about: "The data inspector: the byte at addr as u8, s8, binary, u16 and s16, its region and value in units, the instruction there, its bookmarks, last writer and read count.",
        fields: &[f("addr", BANK_ADDR, Required, "")],
    },
    CommandSpec {
        name: "bookmark",
        about: "Adds or replaces a bookmark in the strategy's notes.",
        fields: &[
            f("name", "string", Required, ""),
            f("addr", BANK_ADDR, Required, "first byte"),
            f("len", "integer 1-65535", Optional, "bytes; default 1"),
            f("id", "letters, digits and _", Optional, "default: from the name"),
            f("comment", "string", Optional, ""),
            f("color", "string", Optional, "a colour name or #rrggbb"),
            f("this_calibration", "true or false", Optional, "only for this image's calibration; default false"),
        ],
    },
    CommandSpec { name: "unbookmark", about: "Removes a bookmark.", fields: &[f("id", "string", Required, "")] },
    CommandSpec { name: "bookmarks", about: "The strategy's bookmarks.", fields: &[] },
    CommandSpec { name: "notes", about: "The strategy's notes file as text; with text, replaces the notes.", fields: &[f("text", "string", Optional, "a notes.toml text")] },
    CommandSpec {
        name: "read_heat",
        about: "Read heat: the runs of bytes the strategy read as data since track_reads went on, each with its region and entry.",
        fields: &[
            f("lo", BANK_ADDR, Optional, "with hi: one range in one bank; default everywhere"),
            f("hi", BANK_ADDR, Optional, ""),
            f("undefined", "true or false", Optional, "only runs no ledger entry defines; default false"),
            f("limit", "integer", Optional, "runs to list; default 500, at most 20000"),
        ],
    },
    CommandSpec {
        name: "data_info",
        about: "Entropy, byte classes and read heat of a range per window, and its byte histogram.",
        fields: &[
            f("lo", BANK_ADDR, Required, "first address"),
            f("hi", BANK_ADDR, Required, "last address (same bank)"),
            f("window", "integer", Optional, "bytes per window; default from the length"),
        ],
    },
    CommandSpec {
        name: "find",
        about: "Finds bytes (?? for any byte), a number in units, text, or instructions in a range or the whole image.",
        fields: &[
            f("bytes", "hex digit pairs", Optional, "e.g. \"12 ?? 3f\""),
            f("value", "number", Optional, "in units; raw = value / scale"),
            f("scale", "number", Optional, "units per count; default 1"),
            f("width", "1 or 2", Optional, "bytes; default 1"),
            f("signed", "true or false", Optional, "default false"),
            f("text", "string", Optional, "ASCII"),
            f("code", "string", Optional, "instruction text, * for any run"),
            f("lo", BANK_ADDR, Optional, "with hi: one range in one bank; default the image"),
            f("hi", BANK_ADDR, Optional, ""),
            f("limit", "integer", Optional, "matches to list; default 500, at most 20000"),
        ],
    },
    CommandSpec {
        name: "checksum",
        about: "The image's own checksum over its ROM as it is now (edits included); with lo and hi, also their word and byte sums.",
        fields: &[f("lo", BANK_ADDR, Optional, "with hi: a range to sum"), f("hi", BANK_ADDR, Optional, "")],
    },
    CommandSpec {
        name: "slice",
        about: "The backward slice of a register or RAM variable from the code alone: the instructions that compute it, the RAM they pass through, and the calibration they read (tables and curves through lookup calls, other ROM reads), each with its depth. Calibration addresses are banked on an 8065.",
        fields: &[f("addr", BANK_ADDR, Required, "the variable (a register or RAM)"), f("len", "integer 1-4", Optional, "bytes; default 2")],
    },
    CommandSpec {
        name: "find_value",
        about: "A RAM value search over time: start takes every register and RAM location of a width as candidates; each later op keeps those whose value now passes it against their value at the last op. Change the machine (inputs, a run) between ops.",
        fields: &[
            f("op", "string", Required, "start, changed, unchanged, increased, decreased, equals, ratio, between"),
            f("width", "\"byte\" or \"word\"", Optional, "with start; default word (even addresses)"),
            f("signed", "true or false", Optional, "with start; default false"),
            f("value", "number", Optional, "equals: the raw value; ratio: now / last"),
            f("tolerance", "number", Optional, "ratio: relative; default 0.02"),
            f("range", "[low, high]", Optional, "between: raw, inclusive"),
        ],
    },
    CommandSpec {
        name: "callgraph",
        about: "The call graph around a function: its callers and callees, depth levels each way, with the call edges between them (across banks on an 8065).",
        fields: &[f("addr", BANK_ADDR, Required, "the function's entry"), f("depth", "integer 1-8", Optional, "levels each way; default 2")],
    },
    CommandSpec {
        name: "census",
        about: "The lookup census: runs the conditions, each in a session of its own on this image and its edits, and lists every lookup read with the conditions that read it, and every lookup call none reached, as census.tsv rows. Addresses are banked on an 8065.",
        fields: &[
            f("wiring", "object: vpwr, maf, tp, ect, act, ego (A/D channels), bp, vss (HSI pins), pips_per_rev", Optional, "bench inputs the strategy's ledger does not wire"),
            f("conditions", "list of condition names", Optional, "default: every condition of the plant"),
            f("plant", "\"bench\", \"engine\" or \"both\"", Optional, "bench: the seven raw-input conditions, 8061 only (default); engine: crank, idle, idle in gear, part load, purge, WOT, decel, cold start, city drive, KOEO and KOER on the engine simulator (needs an engine profile)"),
            f("heat", "bool", Optional, "count data reads in every condition and add them to the session's read heat (default false)"),
        ],
    },
    CommandSpec {
        name: "probe",
        about: "An A/B experiment from the machine as it is: runs seconds as it is and again after the change commands, and gives each watch expression in both runs. The machine is left as it was.",
        fields: &[
            f("change", "list of requests (poke_cal, set_ad, set_ext, set_hsi, set_pip_rpm, set_hsi_wave, set_hsi_pulse, write_ram, engine)", Required, "applied to the second run only"),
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
        fields: &[f("addr", BANK_ADDR, Required, "table address")],
    },
    CommandSpec {
        name: "draft_open",
        about: "Opens a draft of a strategy ledger: the file at path, or the ledger verified for the loaded image. The draft writes only that file and the evidence logs beside it. Refused while another draft has changes. Needs no image.",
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
        about: "Defines the table or curve at addr from the run's lookup record: the address (banked on an 8065) and layout (FACT, with lookup evidence naming the call sites), a table's two axes as entries to fill, the rest for the author.",
        fields: &[
            f("addr", BANK_ADDR, Required, "a lookup the run recorded and the ledger does not define"),
            f("kind", "\"table\" or \"function\"", Optional, "when both read the address"),
            f("id", "string", Optional, "entry id; default t_<addr> or f_<addr>"),
        ],
    },
    CommandSpec {
        name: "set_label",
        about: "Sets an entry's label (FACT, INFERENCE, UNKNOWN), or a field's (FACT, INFERENCE; null removes it).",
        fields: &[f("entry", "string", Required, ""), f("field", "string", Optional, "a key of the entry"), f("label", "string", Optional, "required for the entry's label; for a field's, absent or null removes it")],
    },
    CommandSpec {
        name: "attach_evidence",
        about: "Appends evidence to an entry. measured: the last probe, sweep or axis run (on the reference member) is the evidence: its command log is written with the ledger (evidence/ beside it), and its result is the expect that reverify checks. With field, FACT-kind evidence labels that field.",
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
    CommandSpec { name: "readings", about: "The strategy's own view of the engine, from its RAM (needs a dashboard profile). Also accepted as `a9l_readings`.", fields: &[] },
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
        about: "Loads strategy ledgers: every <dir>/*/ledger.toml. Before the first load only.",
        fields: &[f("dir", "string or null", Optional, "directory of strategy folders, relative like load paths; null or absent: no ledgers")],
    },
    CommandSpec { name: "ledger", about: "The strategy ledger verified for the image: key, names, source, match, member, capabilities, conflicts and the file.", fields: &[] },
    CommandSpec {
        name: "ledger_write",
        about: "Writes a ledger beside the loaded image's file (<stem>.ledger.toml, with <stem>.code.sig for a base ledger; 8065 code too since EEC-V V3c): one that extends the session's ledger for the image's strategy, else a base ledger from the image's bytes. Refused when a ledger is already beside the image. Responds with its path, form (base, group or extends) and origin (written). Not logged.",
        fields: &[f("force_base", "true or false", Optional, "write a base ledger even when the session's ledgers know the strategy; default false")],
    },
    CommandSpec {
        name: "reverify",
        about: "Re-checks a ledger against its reference member (the image its members entry names, beside the ledger file): size and hash, every function, scalar and flag reference against the bytes (in their banks on an 8065), every table inside the image, and every evidence log replayed in a fresh session (its result compared with the evidence's expect). The ledger is the file at path, else the open draft, else the loaded image's. Not logged.",
        fields: &[f("path", "string", Optional, "a ledger.toml"), f("logs", "bool", Optional, "replay the evidence logs (default true)"), f("entries", "list of kind.id", Optional, "check only these entries (default all)")],
    },
];

/// The strategy queries for the strategy browser (`docs/plans/ledger-format.md` §14.9). They are
/// answered by the session outside [`Command`], need no image and are not logged; `help` lists
/// them under `strategy_commands`.
pub const STRATEGY_COMMANDS: &[CommandSpec] = &[
    CommandSpec { name: "strategies", about: "Every strategy the session's ledgers know (the EEC-V groups are ledgers since EEC-V V3c; a group file beside a ROM is listed after them): key, names, family, capabilities, member count, vehicle, years, cylinders and ignition.", fields: &[] },
    CommandSpec {
        name: "strategy",
        about: "One strategy in full: identity, members, vehicles (applications), ECU features, catalogue entry, sources and conflicts.",
        fields: &[f("key", "string", Required, "a strategy key (v3-...), or an alias a ledger declares (an old EEC-V group id, eecv-...)")],
    },
];

/// The table entry for a command name.
pub fn command_spec(name: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.name == name)
}

fn any_spec(name: &str) -> Option<&'static CommandSpec> {
    command_spec(name).or_else(|| LEDGER_COMMANDS.iter().chain(STRATEGY_COMMANDS).find(|c| c.name == name))
}

/// A command's name as [`COMMANDS`] lists it: older names still accepted on the wire map to their
/// current one (`a9l_readings` is `readings`).
fn canonical_name(name: &str) -> &str {
    match name {
        "a9l_readings" => "readings",
        n => n,
    }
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
/// A JSON value as a response value (a `define`'s fields).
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

/// Runs a log's request lines in `session` (an evidence log, `reverify`): the last response's
/// command and value, or the first error with its line.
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

fn watch_on(v: &Json) -> Result<WatchOn, String> {
    let s = string(v)?;
    WatchOn::parse(&s).ok_or_else(|| format!("must be \"write\", \"change\", \"read\" or \"access\", not \"{s}\""))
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

/// An address, optionally banked: `"1:0x2132"`, or a plain address as [`addr`] takes it.
fn bank_addr(v: &Json) -> Result<Addr, String> {
    match v.as_str().and_then(|s| s.split_once(':')) {
        Some((b, a)) => {
            let bank = b.trim().parse::<u8>().ok().filter(|&b| b <= eec_emu::addr::MAX_BANK).ok_or_else(|| format!("bank {b:?} must be 0-{}", eec_emu::addr::MAX_BANK))?;
            Ok(Addr::banked(bank, addr(&Json::String(a.trim().to_string()))?))
        }
        None => addr(v).map(Addr::plain),
    }
}

/// A list of bank numbers.
fn banks(v: &Json) -> Result<Vec<u8>, String> {
    let a = v.as_array().ok_or("must be an array of bank numbers")?;
    a.iter().map(|b| ranged(b, 0, eec_emu::addr::MAX_BANK as i64)).collect()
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

/// A list of strings (at most 256).
fn string_list(v: &Json) -> Result<Vec<String>, String> {
    match v {
        Json::Array(items) if items.len() <= 256 => items.iter().map(string).collect(),
        Json::Array(_) => Err("at most 256 items".into()),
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

fn boolean(v: &Json) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| format!("must be true or false, not {v}"))
}

fn charge_text(v: &Json) -> Result<String, String> {
    let s = string(v)?;
    if s.len() > eec_emu::charge::MAX_PROFILE_BYTES { return Err("at most 16 KiB".into()) }
    Ok(s)
}

fn string(v: &Json) -> Result<String, String> {
    v.as_str().map(str::to_string).ok_or_else(|| format!("must be a string, not {v}"))
}

/// Bytes from an array of numbers (`[64, "0x41"]`) or a hex string (`"40 41 42"`, `"404142"`).
/// A list of calibration edits or targets, each read by the core's own form
/// (`eec_emu::caledit`), so the command log and this parser agree.
fn cal_list<T>(v: &Json, each: impl Fn(&Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    let Json::Array(items) = v else { return Err("must be a list of objects".into()) };
    if items.is_empty() || items.len() > eec_emu::caledit::MAX_BYTES {
        return Err(format!("must hold 1-{} items", eec_emu::caledit::MAX_BYTES));
    }
    items.iter().enumerate().map(|(i, it)| each(&from_json(it)).map_err(|e| format!("item {i}: {e}"))).collect()
}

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
    let cmd = canonical_name(cmd);
    let spec = command_spec(cmd).filter(|s| s.name != "help").ok_or_else(|| format!("unknown command '{cmd}' (one of: {}; send {{\"cmd\":\"help\"}} for their fields)", command_names()))?;
    let mut a = Args::new(spec, map);
    a.no_unknown_fields()?;
    let c = match cmd {
        "load" => {
            use eec_emu::ledger::MachineProfile;
            let rate = a.opt("states_per_second", |v| ranged(v, MachineProfile::MIN_RATE as i64, MachineProfile::MAX_RATE as i64))?;
            let path = a.req("path", string)?;
            let full = base.join(&path);
            let image = bounded::read_file(&full, MAX_IMAGE_BYTES).map_err(|e| format!("load: cannot read {}: {e}", full.display()))?;
            if let Some(want) = a.opt("image_hash", string)? {
                let got = image_hash(&image);
                if got != want {
                    return Err(format!("load: {} has image_hash {got}, but the request expects {want} (not the image the log was recorded with)", full.display()));
                }
            }
            let layout = match (a.opt("bank_map", banks)?, a.opt("short_bank", |v| ranged(v, 0, eec_emu::addr::MAX_BANK as i64))?) {
                (Some(map), short) => Some(BankLayout { map, short }),
                (None, None) => None,
                (None, Some(_)) => return Err("short_bank goes with bank_map".into()),
            };
            Command::load_with_rate(path, image, layout, rate)
        }
        "info" => Command::Info,
        "reset" => Command::Reset,
        "key_cycle" => Command::KeyCycle,
        "kam_read" => Command::KamRead,
        "kam_restore" => Command::KamRestore { bytes: a.req("bytes", bytes)? },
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
        "set_ext" => Command::SetExt { channel: a.req("channel", |v| ranged(v, 0, 31))?, counts: a.req("counts", |v| ranged(v, 0, 65535))? },
        "set_hsi" => Command::SetHsi { pins: a.req("pins", byte)? },
        "stop_hlos_writes" => Command::StopHlosWrites { on: a.req("on", boolean)? },
        "stored_codes" => Command::StoredCodes,
        "fault_add" => {
            a.one_of("spec", "target")?;
            let spec = match a.opt("spec", string)? {
                Some(text) => {
                    for k in ["kind", "counts", "at", "for", "label"] {
                        if a.get(k).is_some() {
                            return Err(format!("fault_add: '{k}' goes with target, not spec"));
                        }
                    }
                    eec_emu::faults::parse_spec(&text).map_err(|e| format!("fault_add: {e}"))?
                }
                None => {
                    let target = a.req("target", string)?;
                    let kind = a.req("kind", string)?;
                    let counts = a.opt("counts", int)?;
                    eec_emu::faults::FaultSpec {
                        target: eec_emu::faults::target_of(&target),
                        kind: eec_emu::faults::FaultKind::parse(&kind, counts).map_err(|e| format!("fault_add: {e}"))?,
                        at_s: a.opt("at", num)?,
                        for_s: a.opt("for", num)?,
                        label: a.opt("label", string)?,
                    }
                }
            };
            Command::FaultAdd { spec }
        }
        "fault_clear" => {
            use eec_emu::faults::Clear;
            let id = a.opt("id", |v| ranged::<u32>(v, 1, u32::MAX as i64))?;
            let label = a.opt("label", string)?;
            let target = a.opt("target", string)?;
            let name = a.opt("name", string)?;
            let all = a.opt("all", boolean)?;
            let which = match (id, label, target, name, all) {
                (Some(id), None, None, None, None) => Clear::Id(id),
                (None, Some(l), None, None, None) => Clear::Label(l),
                (None, None, Some(t), None, None) => Clear::Target(t),
                (None, None, None, Some(n), None) => Clear::Name(n),
                (None, None, None, None, Some(true)) => Clear::All,
                _ => return Err("fault_clear: give exactly one of 'id', 'label', 'target', 'name' or 'all': true".into()),
            };
            Command::FaultClear { which }
        }
        "faults" => Command::Faults,
        "fault_targets" => Command::FaultTargets,
        "scp_request" => {
            a.one_of("functional", "physical")?;
            let target = match a.opt("functional", byte)? {
                Some(t) => eec_emu::scp::Target::Functional(t),
                None => eec_emu::scp::Target::Physical(a.req("physical", byte)?),
            };
            Command::ScpRequest {
                request: eec_emu::scp::Request {
                    target,
                    kind: a.opt("type", byte)?,
                    source: a.opt("source", byte)?.unwrap_or(eec_emu::scp::TESTER_ADDRESS),
                    listen: a.opt("listen", bytes)?.unwrap_or_default(),
                    data: a.req("data", bytes)?,
                },
                wait_s: a.opt("wait_s", num)?,
            }
        }
        "scp_frames" => Command::ScpFrames { last: a.opt("last", usizev)? },
        "scan_links" => Command::ScanLinks,
        "scan_state" => Command::ScanState,
        "scan_connect" => {
            use eec_emu::session::LinkKind;
            let link = a.req("link", |v| match v.as_str() {
                Some("dcl") => Ok(LinkKind::Dcl),
                Some("scp") => Ok(LinkKind::Scp),
                Some("self_test") => Ok(LinkKind::SelfTest),
                _ => Err("dcl, scp or self_test".to_string()),
            })?;
            Command::Scan { request: eec_emu::session::ScanRequest::Connect(link), max_s: a.opt("max_s", num)? }
        }
        "scan_disconnect" => Command::Scan { request: eec_emu::session::ScanRequest::Disconnect, max_s: None },
        "scan_live" => Command::Scan {
            request: eec_emu::session::ScanRequest::Live { pids: a.opt("pids", bytes)?.unwrap_or_default(), repeat: a.opt("repeat", boolean)?.unwrap_or(false) },
            max_s: a.opt("max_s", num)?,
        },
        "scan_codes" => {
            use eec_emu::session::CodeClass;
            let class = a.opt("class", |v| match v.as_str() {
                Some("stored") => Ok(CodeClass::Stored),
                Some("pending") => Ok(CodeClass::Pending),
                Some("on_demand") => Ok(CodeClass::OnDemand),
                _ => Err("stored, pending or on_demand".to_string()),
            })?;
            Command::Scan { request: eec_emu::session::ScanRequest::Codes(class.unwrap_or(CodeClass::Stored)), max_s: a.opt("max_s", num)? }
        }
        "scan_clear" => Command::Scan { request: eec_emu::session::ScanRequest::Clear, max_s: a.opt("max_s", num)? },
        "scan_freeze" => Command::Scan { request: eec_emu::session::ScanRequest::FreezeFrame, max_s: a.opt("max_s", num)? },
        "scan_self_test" => {
            use eec_emu::session::SelfTestKind;
            let test = a.req("test", |v| match v.as_str() {
                Some("koeo") => Ok(SelfTestKind::Koeo),
                Some("koer") => Ok(SelfTestKind::Koer),
                _ => Err("koeo or koer".to_string()),
            })?;
            Command::Scan { request: eec_emu::session::ScanRequest::SelfTest(test), max_s: a.opt("max_s", num)? }
        }
        "scan_raw" => {
            use eec_emu::session::RawRequest;
            let raw = if let Some(code) = a.opt("code", byte)? {
                for k in ["functional", "physical", "type", "source", "listen", "data", "wait_s"] {
                    if a.get(k).is_some() {
                        return Err(format!("scan_raw: '{k}' is an SCP field; a DCL request takes code, nibble and param"));
                    }
                }
                RawRequest::Dcl { code, nibble: a.req("nibble", |v| ranged(v, 0, 15))?, param: a.req("param", |v| ranged(v, 0, 0xFFF))? }
            } else {
                for k in ["nibble", "param"] {
                    if a.get(k).is_some() {
                        return Err(format!("scan_raw: '{k}' is a DCL field (with code)"));
                    }
                }
                a.one_of("functional", "physical")?;
                let target = match a.opt("functional", byte)? {
                    Some(t) => eec_emu::scp::Target::Functional(t),
                    None => eec_emu::scp::Target::Physical(a.req("physical", byte)?),
                };
                RawRequest::Scp {
                    request: eec_emu::scp::Request {
                        target,
                        kind: a.opt("type", byte)?,
                        source: a.opt("source", byte)?.unwrap_or(eec_emu::scp::TESTER_ADDRESS),
                        listen: a.opt("listen", bytes)?.unwrap_or_default(),
                        data: a.req("data", bytes)?,
                    },
                    wait_s: a.req("wait_s", num)?,
                }
            };
            Command::Scan { request: eec_emu::session::ScanRequest::Raw(raw), max_s: a.opt("max_s", num)? }
        }
        "scan_stop" => Command::Scan { request: eec_emu::session::ScanRequest::Stop, max_s: None },
        "set_transponder" => Command::SetTransponder {
            transponder: a.req("transponder", |v| v.as_str().and_then(eec_emu::power::Transponder::parse).ok_or_else(|| "valid, none or wrong".to_string()))?,
        },
        "set_pats_route" => Command::SetPatsRoute {
            route: a.req("route", |v| match v.as_str() {
                Some("ledger") => Ok(None),
                Some(s) => eec_emu::ledger::PatsRoute::parse(s).map(Some).ok_or_else(|| "ledger, module, switch or state".to_string()),
                None => Err("a string".to_string()),
            })?,
        },
        "set_lsi" => Command::SetLsi { model: a.req("lsi_model", |v| v.as_str().ok_or_else(|| "a string".to_string()).and_then(|s| LsiModel::parse(s).map_err(|e| e.to_string())))? },
        "set_pip_rpm" => Command::SetPipRpm { rpm: a.req("rpm", num)?, pips_per_rev: a.opt("pips_per_rev", |v| ranged(v, 1, 16))? },
        "set_hsi_wave" => Command::SetHsiWave { pin: a.req("pin", |v| ranged(v, 0, 7))?, hz: a.req("hz", num)? },
        "set_hsi_pulse" => Command::SetHsiPulse {
            pin: a.req("pin", |v| ranged(v, 0, 7))?,
            high_states: a.req("high_states", |v| ranged(v, 1, u32::MAX.into()))?,
            low_states: a.req("low_states", |v| ranged(v, 1, u32::MAX.into()))?,
        },
        "inputs" => Command::Inputs,
        "outputs" => Command::Outputs { last: a.opt("last", usizev)? },
        "plant" => Command::Plant(a.req("plant", plant)?),
        "charge_plant" => Command::ChargePlant { profile: a.opt("profile", charge_text)? },
        "charge_engine" => Command::ChargeEngine { engine: a.req("engine", charge_text)?, cell: a.req("cell", charge_text)? },
        "charge_feedback" => Command::ChargeFeedback { crank: a.req("crank", |v| ranged(v, 0, 7))?, sync: a.req("sync", |v| ranged(v, 0, 7))? },
        "charge" => Command::Charge,
        "charge_sectors" => Command::ChargeSectors,
        "plant_files" => {
            let id = |v: &Json| v.as_str().filter(|s| !s.is_empty() && s.len() <= 64).map(str::to_string).ok_or_else(|| "a file id (1 to 64 characters)".to_string());
            Command::PlantFiles { engine: a.opt("engine", id)?, vehicle: a.opt("vehicle", id)? }
        }
        "engine" => Command::Engine(EngineSettings {
            mode: a.opt("mode", mode)?,
            rpm: a.opt("rpm", num)?,
            hold: a.opt("hold", boolean)?,
            throttle: a.opt("throttle", num)?,
            brake: a.opt("brake", num)?,
            ac: a.opt("ac", boolean)?,
            steer: a.opt("steer", boolean)?,
            od_cancel: a.opt("od_cancel", boolean)?,
            launch_rpm: a.opt("launch_rpm", num)?,
            gear: a.opt("gear", |v| ranged(v, 0, 5))?,
            lever: a.opt("lever", |v| v.as_str().filter(|s| !s.is_empty() && s.len() <= 16).map(str::to_string).ok_or_else(|| "a lever position name (P, R, N, OD, ...)".to_string()))?,
            hold_speed: a.opt("hold_speed", boolean)?,
            mph: a.opt("mph", num)?,
            ambient: a.opt("ambient", num)?,
            temperature: a.opt("temperature", num)?,
            warmup_rate: a.opt("warmup_rate", num)?,
            ignition: a.opt("ignition", ignition)?,
            spark_out_open: a.opt("spark_out_open", boolean)?,
            coil_open: a.opt("coil_open", |v| ranged(v, 0, 0xFF))?,
            wastegate_shut: a.opt("wastegate_shut", boolean)?,
            map_open: a.opt("map_open", boolean)?,
            cam_open: a.opt("cam_open", boolean)?,
            gearbox_unplugged: a.opt("gearbox_unplugged", boolean)?,
            runner_solenoid_held_open: a.opt("runner_solenoid_held_open", boolean)?,
            runner_vacuum_hose_off: a.opt("runner_vacuum_hose_off", boolean)?,
            signature_pip: a.opt("signature_pip", boolean)?,
            coolant: a.opt("coolant", num)?,
            intake_air: a.opt("intake_air", num)?,
        }),
        "read" => Command::Read { addr: a.req("addr", bank_addr)?, len: a.opt("len", u16v)?.unwrap_or(1) },
        "read_word" => Command::ReadWord { addr: a.req("addr", addr)? },
        "write_ram" => Command::WriteRam { addr: a.req("addr", addr)?, bytes: a.req("bytes", bytes)? },
        "poke_cal" => Command::PokeCal { addr: a.req("addr", bank_addr)?, bytes: a.req("bytes", bytes)? },
        "set_cal" => Command::SetCal { edits: a.req("edits", |v| cal_list(v, eec_emu::caledit::edit_from_value))? },
        "revert_cal" => Command::RevertCal { targets: a.req("targets", |v| cal_list(v, eec_emu::caledit::target_from_value))? },
        "remap" => Command::Remap { order: a.req("order", banks)? },
        "fix_checksum" => Command::FixChecksum { at: a.req("at", bank_addr)? },
        "save_image" => Command::SaveImage { path: a.req("path", string)?, fix_checksum: a.opt("fix_checksum", boolean)?.unwrap_or(false) },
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
        "disassemble" => Command::Disassemble { addr: a.req("addr", bank_addr)?, count: a.opt("count", u16v)?.unwrap_or(20) },
        "operands" => Command::Operands { addr: a.req("addr", bank_addr)? },
        "program" => Command::Program,
        "functions" => Command::Functions,
        "function" => Command::Function { addr: a.req("addr", bank_addr)? },
        "xrefs" => Command::Xrefs { addr: a.req("addr", bank_addr)?, len: a.opt("len", u16v)?.unwrap_or(1).max(1) },
        "ram_vars" => Command::RamVars,
        "cal_reads" => Command::CalReads,
        "coverage" => Command::Coverage { details: a.opt("details", boolean)?.unwrap_or(false) },
        "break" => Command::Break {
            addr: a.req("addr", bank_addr)?,
            condition: a.opt("condition", string)?,
            log: a.opt("log", string)?,
            temporary: a.opt("temporary", boolean)?.unwrap_or(false),
            ignore: a.opt("ignore", u64v)?.unwrap_or(0),
        },
        "unbreak" => Command::Unbreak { addr: a.opt("addr", bank_addr)? },
        "watch" => Command::Watch {
            addr: a.req("addr", bank_addr)?,
            len: a.opt("len", u16v)?.unwrap_or(1).max(1),
            on: a.opt("on", watch_on)?.unwrap_or(WatchOn::Write),
            condition: a.opt("condition", string)?,
        },
        "unwatch" => Command::Unwatch { addr: a.opt("addr", bank_addr)? },
        "break_on" => Command::BreakOn {
            illegal: a.opt("illegal", boolean)?,
            watchdog: a.opt("watchdog", boolean)?,
            interrupts: a.opt("interrupts", |v| match v {
                Json::Array(items) if items.len() <= 64 => items.iter().map(|x| ranged(x, 0, 63)).collect(),
                other => Err(format!("must be a list of interrupt numbers, not {other}")),
            })?,
        },
        "breakpoints" => Command::Breakpoints,
        "step" => Command::Step { count: a.opt("count", |v| ranged(v, 1, 100_000))?.unwrap_or(1) },
        "step_over" => Command::StepOver { max_seconds: a.opt("max_seconds", num)? },
        "step_out" => Command::StepOut { max_seconds: a.opt("max_seconds", num)? },
        "run_to" => Command::RunTo { addr: a.req("addr", bank_addr)?, max_seconds: a.opt("max_seconds", num)? },
        "stack" => Command::Stack,
        "eval" => Command::Eval { expr: a.req("expr", string)? },
        "last_writer" => Command::LastWriter { addr: a.req("addr", addr)?, len: a.opt("len", u16v)?.unwrap_or(1).max(1) },
        "debug_log" => Command::DebugLog { last: a.opt("last", usizev)? },
        "track_writes" => Command::TrackWrites { on: a.req("on", boolean)? },
        "track_reads" => Command::TrackReads { on: a.req("on", boolean)? },
        "regions" => Command::Regions { lo: a.req("lo", bank_addr)?, hi: a.req("hi", bank_addr)? },
        "inspect" => Command::Inspect { addr: a.req("addr", bank_addr)? },
        "bookmark" => Command::Bookmark {
            id: a.opt("id", string)?,
            name: a.req("name", string)?,
            addr: a.req("addr", bank_addr)?,
            len: a.opt("len", u16v)?.unwrap_or(1),
            comment: a.opt("comment", string)?.unwrap_or_default(),
            color: a.opt("color", string)?,
            this_calibration: a.opt("this_calibration", boolean)?.unwrap_or(false),
        },
        "unbookmark" => Command::Unbookmark { id: a.req("id", string)? },
        "bookmarks" => Command::Bookmarks,
        "notes" => Command::Notes { text: a.opt("text", string)? },
        "read_heat" => Command::ReadHeat {
            lo: a.opt("lo", bank_addr)?,
            hi: a.opt("hi", bank_addr)?,
            undefined: a.opt("undefined", boolean)?.unwrap_or(false),
            limit: a.opt("limit", usizev)?,
        },
        "data_info" => Command::DataInfo { lo: a.req("lo", bank_addr)?, hi: a.req("hi", bank_addr)?, window: a.opt("window", usizev)?.map(|w| w as u32) },
        "find" => {
            let what = match (a.opt("bytes", string)?, a.opt("value", num)?, a.opt("text", string)?, a.opt("code", string)?) {
                (Some(b), None, None, None) => FindWhat::Bytes(b),
                (None, Some(value), None, None) => FindWhat::Value {
                    value,
                    scale: a.opt("scale", num)?.unwrap_or(1.0),
                    width: a.opt("width", byte)?.unwrap_or(1),
                    signed: a.opt("signed", boolean)?.unwrap_or(false),
                },
                (None, None, Some(t), None) => FindWhat::Text(t),
                (None, None, None, Some(c)) => FindWhat::Code(c),
                _ => return Err("find takes exactly one of bytes, value, text or code".into()),
            };
            Command::Find { what, lo: a.opt("lo", bank_addr)?, hi: a.opt("hi", bank_addr)?, limit: a.opt("limit", usizev)? }
        }
        "checksum" => Command::Checksum { lo: a.opt("lo", bank_addr)?, hi: a.opt("hi", bank_addr)? },
        "slice" => Command::Slice { addr: a.req("addr", bank_addr)?, len: a.opt("len", byte)?.unwrap_or(2) },
        "callgraph" => Command::CallGraph { addr: a.req("addr", bank_addr)?, depth: a.opt("depth", byte)?.unwrap_or(2) },
        "find_value" => {
            use eec_emu::session::ValueOp;
            let op = a.req("op", string)?;
            let width = match a.opt("width", string)?.as_deref() {
                None | Some("word") => 2,
                Some("byte") => 1,
                Some(w) => return Err(format!("must be \"byte\" or \"word\", not \"{w}\"")),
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
                "start" => ValueOp::Start,
                "changed" => ValueOp::Changed,
                "unchanged" => ValueOp::Unchanged,
                "increased" => ValueOp::Increased,
                "decreased" => ValueOp::Decreased,
                "equals" => ValueOp::Equals(need(value)?),
                "ratio" => ValueOp::Ratio { ratio: need(value)?, tolerance },
                "between" => {
                    let (lo, hi) = range.ok_or("find_value: between needs a range")?;
                    ValueOp::Between(lo, hi)
                }
                o => return Err(format!("find_value: unknown op \"{o}\" (start, changed, unchanged, increased, decreased, equals, ratio, between)")),
            };
            Command::FindValue { op, width, signed }
        }
        "census" => Command::Census {
            wiring: a.opt("wiring", wiring)?.unwrap_or_default(),
            conditions: a.opt("conditions", string_list)?.unwrap_or_default(),
            plant: a
                .opt("plant", |v| {
                    let s = string(v)?;
                    eec_emu::census::CensusPlant::parse(&s).ok_or_else(|| format!("must be \"bench\", \"engine\" or \"both\", not \"{s}\""))
                })?
                .unwrap_or_default(),
            heat: a.opt("heat", boolean)?.unwrap_or(false),
        },
        "probe" => Command::Probe {
            change: a.req("change", |v| match v {
                Json::Array(items) if items.len() <= 64 => items.iter().map(|x| parse_command(x, base)).collect(),
                Json::Array(_) => Err("at most 64 change requests".into()),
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
        "axis" => Command::Axis { addr: a.req("addr", bank_addr)? },
        "draft_open" => Command::DraftOpen { path: a.opt("path", string)?.map(|p| near(base, &p)) },
        "draft" => Command::Draft { entry: a.opt("entry", string)? },
        "define" => Command::Define {
            entry: a.req("entry", string)?,
            fields: a.req("fields", |v| match v {
                Json::Object(o) if o.len() <= 256 => Ok(o.iter().map(|(k, v)| (k.clone(), from_json(v))).collect()),
                Json::Object(_) => Err("at most 256 fields".into()),
                other => Err(format!("must be an object of key: value, not {other}")),
            })?,
            replace: a.opt("replace", boolean)?.unwrap_or(false),
        },
        "define_lookup" => Command::DefineLookup { addr: a.req("addr", bank_addr)?, kind: a.opt("kind", lookup_kind)?, id: a.opt("id", string)? },
        "set_label" => Command::SetLabel { entry: a.req("entry", string)?, field: a.opt("field", string)?, label: a.opt("label", string)? },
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
        "readings" => Command::Readings,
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
    // A load looks for the ledger beside the image, with its path resolved as the bench reads it.
    session.set_base(base);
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
                "ledger_write" => {
                    let force_base = a.opt("force_base", boolean)?.unwrap_or(false);
                    a.finish()?;
                    session.write_ledger(force_base, base)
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
/// line that is not UTF-8 or is longer than [`MAX_LINE_BYTES`] (it is consumed, so reading
/// carries on with the next one).
fn next_line(input: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<Option<Result<String, String>>> {
    Ok(match bounded::read_line(input, buf, MAX_LINE_BYTES)? {
        bounded::Line::End => None,
        bounded::Line::TooLong => Some(Err(format!("the line is longer than {MAX_LINE_BYTES} bytes; a request is one JSON object per line"))),
        bounded::Line::Read => Some(String::from_utf8(buf.clone()).map_err(|e| format!("the line is not UTF-8 text ({e}); requests must be UTF-8 JSON"))),
    })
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
    fn disassemble_preserves_the_requested_bank_in_the_command_log() {
        let req = json!({"cmd":"disassemble","addr":"9:0x2345","count":3});
        let c = parse(req.clone()).unwrap();
        assert_eq!(c, Command::Disassemble { addr: Addr::banked(9, 0x2345), count: 3 });
        assert_eq!(command_json(&c), req);
        assert_eq!(parse(json!({"cmd":"disassemble","addr":8192})), Ok(Command::Disassemble { addr: Addr::plain(0x2000), count: 20 }));
        assert!(parse(json!({"cmd":"disassemble","addr":"16:0x2345"})).is_err());
    }

    #[test]
    fn operand_queries_round_trip_banked_and_plain_addresses() {
        for addr in [Addr::banked(0, 0x2345), Addr::banked(9, 0x2345), Addr::plain(0x2345)] {
            let req = json!({"cmd":"operands", "addr":addr.to_string()});
            let c = parse(req.clone()).unwrap();
            assert_eq!(c, Command::Operands { addr });
            assert_eq!(command_json(&c), req);
        }
        assert!(parse(json!({"cmd":"operands"})).is_err());
        assert!(parse(json!({"cmd":"operands","addr":"16:0x2345"})).is_err());
    }

    #[test]
    fn requests_map_to_commands() {
        assert_eq!(parse(json!({"cmd":"run","seconds":2})), Ok(Command::Run(RunLength::Seconds(2.0))));
        assert_eq!(parse(json!({"cmd":"run","instructions":1000})), Ok(Command::Run(RunLength::Instructions(1000))));
        assert_eq!(parse(json!({"cmd":"read","addr":"0x9574","len":4})), Ok(Command::Read { addr: Addr::from(0x9574), len: 4 }));
        assert_eq!(parse(json!({"cmd":"poke_cal","addr":38260,"bytes":"40 41"})), Ok(Command::PokeCal { addr: Addr::from(0x9574), bytes: vec![0x40, 0x41] }));
    }

    /// EEC-V V3a: banked addresses, the load's bank map and the remap and checksum commands.
    #[test]
    fn bench_takes_bank_options() {
        assert_eq!(parse(json!({"cmd":"read","addr":"1:0x2132","len":2})), Ok(Command::Read { addr: Addr::banked(1, 0x2132), len: 2 }));
        assert_eq!(parse(json!({"cmd":"poke_cal","addr":"9:0xFF06","bytes":[1]})), Ok(Command::PokeCal { addr: Addr::banked(9, 0xFF06), bytes: vec![1] }));
        assert_eq!(parse(json!({"cmd":"remap","order":[8,1]})), Ok(Command::Remap { order: vec![8, 1] }));
        assert_eq!(parse(json!({"cmd":"fix_checksum","at":"1:0x2004"})), Ok(Command::FixChecksum { at: Addr::banked(1, 0x2004) }));
        assert!(parse(json!({"cmd":"read","addr":"16:0x2000"})).unwrap_err().contains("bank \"16\" must be 0-15"));
        assert!(parse(json!({"cmd":"remap","order":[8,16]})).is_err());
        assert_eq!(parse(json!({"cmd":"write_ram","addr":"0x300","bytes":[1,"0x02"]})), Ok(Command::WriteRam { addr: 0x300, bytes: vec![1, 2] }));
        assert_eq!(parse(json!({"cmd":"kam_read"})), Ok(Command::KamRead));
        assert_eq!(parse(json!({"cmd":"kam_restore","bytes":"00 FF"})), Ok(Command::KamRestore { bytes: vec![0, 0xFF] }));
        assert!(parse(json!({"cmd":"kam_restore"})).is_err(), "bytes are required");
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
            ac: Some(true),
            steer: Some(true),
            od_cancel: Some(true),
            launch_rpm: Some(3500.0),
            gear: Some(4),
            lever: Some("OD".into()),
            hold_speed: Some(true),
            mph: Some(55.0),
            ambient: Some(-5.0),
            temperature: Some(20.0),
            warmup_rate: Some(60.0),
            ignition: Some(IgnitionChoice::Edis6),
            spark_out_open: Some(true),
            coil_open: Some(5),
            wastegate_shut: Some(true),
            map_open: Some(true),
            cam_open: Some(true),
            gearbox_unplugged: Some(true),
            runner_solenoid_held_open: Some(true),
            runner_vacuum_hose_off: Some(false),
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
            (json!({"cmd":"set_ext","channel":32,"counts":1}), "0 to 31"),
            (json!({"cmd":"set_ext","channel":0,"counts":65536}), "0 to 65535"),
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
