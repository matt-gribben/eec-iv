//! Strategy ledgers: one TOML file per strategy (`research/09-calibrations/<STRATEGY>/ledger.toml`)
//! holding its identity, its definition (tables, functions, scalars, flags, RAM variables), its
//! profile (pins, KAM range, self-test lines, dashboard readings, bench and engine plant data,
//! ignition-switch phase flags, and the capabilities they enable) and a FACT / INFERENCE /
//! UNKNOWN label on every entry. Format: `docs/plans/ledger-format.md`.
//!
//! The file is read with the TOML subset of [`crate::toml`] and walked here into typed entries.
//! The walker refuses, with the line and the entry path, every unknown key or section, every
//! missing label, every reference to an entry that does not exist, and every declared capability
//! whose required entries are missing. A capability's data is an `Option` in [`Profile`] that is
//! `Some` exactly when the capability is declared, so a consumer cannot read data the ledger
//! does not declare.
//!
//! No ledger is compiled in: [`Registry::load_dir`] and [`Registry::scan_dirs`] read the ledgers of
//! library folders at run time ([`crate::library`]). Ledgers are looked up by versioned strategy
//! key ([`StrategyKey`]).

pub use crate::addr::Addr;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;

use crate::bus::Bus;
use crate::bus65::WordDirectA0;
use crate::cpu::Cpu;
use crate::defs::{unit_si, Axes, Label, Ledger, LedgerCurve, Problem, Refusal};
use crate::engine::IoMap;
use crate::identity::{self, CodeDiff, CodeMap, CodeSignature, Identity, StrategyKey, IDENTITY_SCHEME, IDENTITY_SCHEME_8065};
use crate::session;
use crate::tables::{Axis, Definition, FuncDef, Group, TableDef, Width, RELATED_SIMILARITY};
use crate::toml::{parse_toml, Table, Value};

/// The `schema` line every ledger starts with.
pub const SCHEMA: &str = "ledger/1";

// --------------------------------------------------------------------------------- capabilities

/// What a ledger's profile lets the emulator do with an image of its strategy (§6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    Definition,
    Cal,
    Labels,
    KeyCycle,
    SelfTest,
    Dashboard,
    Bench,
    Engine,
    Phase,
    /// The DCL link (dcl part 2): the session's `dcl_*` commands.
    Dcl,
    /// The immobiliser and its route (`[profile.pats]`).
    Pats,
    /// Stored codes read from RAM (`[self_test] code_table` and `stored_codes`).
    Obd,
    /// The DUCE's limp-home outputs (an 8065 machine with the DUCE and HLOS window).
    Hlos,
    /// What a scan tool may ask on the machine's bus (`[scan]`, scan-tool plan SC3).
    Scan,
    /// Wire faults on the signals that say how they are wired (faults plan §2.3: a signal's
    /// `class` and the counts each wire fault reads, `open`, `short_ground`, `short_vref`).
    Faults,
}

impl Capability {
    pub const ALL: [Capability; 15] = [
        Capability::Definition,
        Capability::Cal,
        Capability::Labels,
        Capability::KeyCycle,
        Capability::SelfTest,
        Capability::Dashboard,
        Capability::Bench,
        Capability::Engine,
        Capability::Phase,
        Capability::Dcl,
        Capability::Pats,
        Capability::Obd,
        Capability::Hlos,
        Capability::Scan,
        Capability::Faults,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Capability::Definition => "definition",
            Capability::Cal => "cal",
            Capability::Labels => "labels",
            Capability::KeyCycle => "key_cycle",
            Capability::SelfTest => "self_test",
            Capability::Dashboard => "dashboard",
            Capability::Bench => "bench",
            Capability::Engine => "engine",
            Capability::Phase => "phase",
            Capability::Dcl => "dcl",
            Capability::Pats => "pats",
            Capability::Obd => "obd",
            Capability::Hlos => "hlos",
            Capability::Scan => "scan",
            Capability::Faults => "faults",
        }
    }

    pub fn parse(s: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|c| c.name() == s)
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Each capability's gate sites (§6.1), by name, and the sites that read a profile with a generic
/// fallback ("session set_pip_rpm default": 4 PIPs per revolution without an engine profile; "ui
/// PIP pulses per revolution": half the ledger's `[features] cylinders` when it is 4, 6 or 8,
/// else 4). Each site's code carries a gate comment naming
/// the capability and the site; the test `consumers_match_the_gate_sites` holds the two together, and `each_capability_gates_exactly_its_consumers` checks the gates themselves.
pub const CONSUMERS: &[(Capability, &[&str])] = &[
    (Capability::Definition, &["tables::match_definition", "tables::definition_for", "session info.definition", "session definition", "session lookups", "session undefined", "ui instruments tables and curves"]),
    (Capability::Cal, &["defs::DefSet::build through Registry::cal_ledgers"]),
    (Capability::Labels, &["ui Labels"]),
    (Capability::KeyCycle, &["session key_cycle", "session key", "RoutineHost::key_cycle", "RoutineHost::set_key", "ui toolbar Key cycle", "ui routine key cycle", "ui key switch", "ui Clear KAM", "ui KAM between launches", "eec-run --prerun"]),
    (
        Capability::SelfTest,
        &["session codes", "session sto_blocks", "session STO harvest", "RoutineHost::set_sti", "RoutineHost::codes", "RoutineHost::self_test_prompt", "ui Codes", "ui Run KOEO", "ui Run KOER", "ui STI switch", "ui CHECK ENGINE lamp", "session scan_links", "eec-run --sto-bit", "eec-run --koeo"],
    ),
    (Capability::Dashboard, &["session readings", "RoutineHost::readings", "ui Dashboard", "ui relation lines", "session engine commanded spark"]),
    (Capability::Bench, &["session plant bench", "ui Vehicle: Bench", "ui bench plant", "eec-run --koeo"]),
    (
        Capability::Engine,
        &["session plant engine", "session plant_files", "session set_pip_rpm default", "EngineSim::for_ledger", "ui Vehicle: Engine", "ui Start", "ui routine Run", "ui PIP pulses per revolution", "ui tachometer red zone", "ui Dashboard duty bar name", "ui Vehicle readouts", "ui Engine bay", "session census wiring", "session census on the engine", "RoutineHost::work_control"],
    ),
    (Capability::Phase, &["PhaseProfile::from_ledger", "session phase", "RoutineHost::phase", "ui phase strip"]),
    (
        Capability::Dcl,
        &[
            "session dcl_attach",
            "session dcl_detach",
            "session dcl_handshake",
            "session dcl_send",
            "session dcl_command",
            "session dcl_baud",
            "session dcl_pids",
            "session dcl_faults",
            "session dcl_koeo",
            "session dcl_frames",
            "session scan_links",
            "session scan_start",
            "session scan_live",
            "session scan_state",
            "session CART on the board",
        ],
    ),
    // Pats is read since V4d (the immobiliser route; the lamp and the key read the session's
    // info), Hlos since V4e (the fault and the lamps; the plant's limp-home is the DUCE's own,
    // whatever the ledger); Obd from V4f (stored codes).
    (Capability::Pats, &["session pats route", "ui PATS lamp", "ui key transponder"]),
    (Capability::Obd, &["session stored_codes", "session faults", "ui stored codes", "ui CHECK ENGINE lamp"]),
    (Capability::Hlos, &["session stop_hlos_writes", "ui HLOS lamp", "ui HLOS writes stopped"]),
    (Capability::Scan, &["session scan_links", "session scan_start", "session scan_live"]),
    (Capability::Faults, &["session fault_add", "session fault_targets", "session fault codes", "ui Faults tab"]),
];

/// Names reserved for later plans; refused in 4a with the plan that defines them.
const RESERVED_SECTIONS: [(&str, &str); 2] = [("knock", "engine-physics knock"), ("engine", "engine-physics EP1")];
/// `[machine]` keys refused with where they belong: a dump's bank order is the file's, so it is
/// a member's (`[members.<id>] bank_map`).
const MISPLACED_MACHINE_KEYS: [(&str, &str); 1] = [("bank_map", "a dump's bank order belongs to its file: give it as [members.<id>] bank_map")];
/// The bus controllers `[machine.scp] controller` can name.
const SCP_CONTROLLERS: [&str; 1] = ["ebc"];
const RESERVED_CAPABILITIES: [(&str, &str); 2] = [("checksum", "workbench phase 5"), ("knock", "engine-physics knock")];
const RESERVED_SIGNAL_KEYS: [(&str, &str); 0] = [];
/// Keys of table, function and scalar entries reserved for conversions that are not raw × scale.
const RESERVED_ENTRY_KEYS: [(&str, &str); 2] = [("offset", "workbench phase 4b"), ("equation", "workbench phase 4b")];

// ------------------------------------------------------------------------------- value types

/// A module pin (the spaces of `faults.md` `Pin`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Ad(u8),
    Hsi(u8),
    Hso(u8),
    Lso(u8),
    Bidi(u8),
    PortIn { addr: u16, bit: u8 },
    PortOut { addr: u16, bit: u8 },
    /// A duty-cycle output of the DUCE (the 81C65's duty-cycle unit): channel `n` takes its
    /// period at 0x0940 + 4n and its high time at 0x0942 + 4n, words in DUCE cycles (§4.11).
    Dco(u8),
    /// An input of the external converter behind an 8065's I/O expander (`ext:<0-31>`): the
    /// module reads it as the word LSI C:B after a converter command (Hx-AD; EEC-V).
    Ext(u8),
    /// A channel of a device behind an 8065's device window (`dev:0xHHHH.<ch>`): the module
    /// writes the word at `addr` with the channel in its high byte and a duty (255 = full) in its
    /// low byte, as RUTH's idle-air valve at 0x0C82 channel 2 (EEC-V; ATAFF-v5r §2.4).
    Dev { addr: u16, ch: u8 },
    /// One bit of a device channel's data byte (`dev:0xHHHH.<ch>.<bit>`): an on/off output the
    /// module packs into a channel, as a shift solenoid (EEC-V; automatics plan §3).
    DevBit { addr: u16, ch: u8, bit: u8 },
    /// A frequency input a device times (`cap:0xHHHH`, the base of a `[machine] captures` entry):
    /// the plant sets its frequency (a speed sensor; automatics plan §3).
    Cap { addr: u16 },
    /// A byte register the module writes below 0x2000 (`reg:0xHHHH`), read as a level 0-255 (a
    /// pressure control's command; automatics plan §3).
    Reg { addr: u16 },
    /// One bit of an 8065's I/O expander output register (`lso_x:<A-D>.<bit>`; LSO A-D at 0x15,
    /// 0x17, 0x19, 0x1D): the level of that bit in the byte the module last wrote there (a read
    /// of those addresses gives the expander's inputs, so a `port_out` cannot name it). `reg` is
    /// 0 for A to 3 for D.
    LsoX { reg: u8, bit: u8 },
    /// One bit of an 8065's I/O expander input register (`lsi_x:<A-D>.<bit>`; LSI A-D at the same
    /// addresses): a line the plant may drive outside the expander's loopback, such as a driver's
    /// monitor (`[plant.inputs] monitors`).
    LsiX { reg: u8, bit: u8 },
}

/// An analogue input the plant drives: an A/D channel (`ad:<n>`) or a channel of the external
/// converter behind an 8065's I/O expander (`ext:<n>`, Hx-AD).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalogIn {
    Ad(usize),
    Ext(usize),
}

impl AnalogIn {
    /// The signal's pin as an analogue input: `ad:` or `ext:`.
    pub fn of(pin: Pin) -> Option<AnalogIn> {
        match pin {
            Pin::Ad(n) => Some(AnalogIn::Ad(n as usize)),
            Pin::Ext(n) => Some(AnalogIn::Ext(n as usize)),
            _ => None,
        }
    }

    /// The largest count the input carries: 10 bits on an A/D channel, the converter's word.
    pub fn max_counts(self) -> u16 {
        match self {
            AnalogIn::Ad(_) => 1023,
            AnalogIn::Ext(_) => u16::MAX,
        }
    }

    /// What the module reads on the input now: the A/D sample or the converter word, a wire
    /// fault's level while one is active (0 for a converter channel on an 8061).
    pub fn seen(self, cpu: &Cpu) -> u16 {
        match self {
            AnalogIn::Ad(n) => cpu.bus.periph.ad_sample(n as u8),
            AnalogIn::Ext(n) => cpu.bus.x65.as_deref().map_or(0, |x| x.converter_seen(n)),
        }
    }

    /// Puts `counts` on the input (an A/D channel on an 8061 or 8065, a converter channel on an
    /// 8065; a converter channel on an 8061 is ignored).
    pub fn put(self, cpu: &mut Cpu, counts: u16) {
        match self {
            AnalogIn::Ad(n) => {
                cpu.bus.periph.ad_inputs[n] = counts;
                // An 8065's channels 13-15 convert once something drives them.
                if n >= 13 && cpu.bus.x65.is_some() {
                    cpu.bus.periph.ad_wide |= 1 << n;
                }
            }
            AnalogIn::Ext(n) => {
                if let Some(x) = cpu.bus.x65.as_deref_mut() {
                    x.converter[n] = counts;
                }
            }
        }
    }
}

impl Pin {
    pub fn parse(s: &str) -> Result<Pin, String> {
        let (space, n) = s.split_once(':').ok_or_else(|| format!("pin {s:?} is not <space>:<n>"))?;
        let num = |max: u8| -> Result<u8, String> {
            match n.parse::<u8>() {
                Ok(v) if v <= max && n == v.to_string() => Ok(v),
                _ => Err(format!("pin {s:?}: {space} takes 0-{max}")),
            }
        };
        let port = || -> Result<(u16, u8), String> {
            let (a, b) = n.split_once('.').ok_or_else(|| format!("pin {s:?}: a port pin is <space>:0xHHHH.<bit>"))?;
            let a = Addr::parse(a)?;
            if a.bank.is_some() {
                return Err(format!("pin {s:?}: a port has no bank"));
            }
            match b.parse::<u8>() {
                Ok(v) if v <= 7 && b == v.to_string() => Ok((a.addr, v)),
                _ => Err(format!("pin {s:?}: the bit is 0-7")),
            }
        };
        Ok(match space {
            "ad" => Pin::Ad(num(15)?),
            "hsi" => Pin::Hsi(num(7)?),
            "hso" => Pin::Hso(num(15)?),
            "lso" => Pin::Lso(num(7)?),
            "bidi" => Pin::Bidi(num(7)?),
            "dco" => Pin::Dco(num(7)?),
            "ext" => Pin::Ext(num(31)?),
            "dev" => {
                let (a, c) = n.split_once('.').ok_or_else(|| format!("pin {s:?}: a device pin is dev:0xHHHH.<channel>[.<bit>]"))?;
                let a = Addr::parse(a)?;
                if a.bank.is_some() || !(0x0C00..=0x0C9E).contains(&a.addr) || a.addr % 2 == 1 {
                    return Err(format!("pin {s:?}: a device pin's word is even, in 0x0C00-0x0C9E"));
                }
                let (c, bit) = match c.split_once('.') {
                    Some((c, b)) => match b.parse::<u8>() {
                        Ok(v) if v <= 7 && b == v.to_string() => (c, Some(v)),
                        _ => return Err(format!("pin {s:?}: the bit is 0-7")),
                    },
                    None => (c, None),
                };
                match (c.parse::<u8>(), bit) {
                    (Ok(v), None) if c == v.to_string() => Pin::Dev { addr: a.addr, ch: v },
                    (Ok(v), Some(bit)) if c == v.to_string() => Pin::DevBit { addr: a.addr, ch: v, bit },
                    _ => return Err(format!("pin {s:?}: the channel is 0-255")),
                }
            }
            "cap" | "reg" => {
                let a = Addr::parse(n)?;
                let ok = a.bank.is_none() && if space == "cap" { (0x0C00..=0x0C9E).contains(&a.addr) && a.addr % 2 == 0 } else { (0x0024..=0x1FFF).contains(&a.addr) };
                match (ok, space) {
                    (true, "cap") => Pin::Cap { addr: a.addr },
                    (true, _) => Pin::Reg { addr: a.addr },
                    (false, "cap") => return Err(format!("pin {s:?}: a capture is an even address in 0x0C00-0x0C9E")),
                    (false, _) => return Err(format!("pin {s:?}: a register is in 0x0024-0x1FFF, with no bank")),
                }
            }
            "lso_x" | "lsi_x" => {
                let bad = || format!("pin {s:?}: an expander pin is {space}:<A-D>.<bit 0-7>");
                let (r, b) = n.split_once('.').ok_or_else(bad)?;
                let reg = match r {
                    "A" => 0,
                    "B" => 1,
                    "C" => 2,
                    "D" => 3,
                    _ => return Err(bad()),
                };
                let bit = match b.parse::<u8>() {
                    Ok(v) if v <= 7 && b == v.to_string() => v,
                    _ => return Err(bad()),
                };
                if space == "lso_x" {
                    Pin::LsoX { reg, bit }
                } else {
                    Pin::LsiX { reg, bit }
                }
            }
            "port_in" => {
                let (addr, bit) = port()?;
                Pin::PortIn { addr, bit }
            }
            "port_out" => {
                let (addr, bit) = port()?;
                Pin::PortOut { addr, bit }
            }
            "rail" => return Err(format!("pin {s:?}: rail pins are reserved for faults")),
            _ => return Err(format!("pin {s:?}: unknown space {space:?} (ad, hsi, hso, lso, bidi, dco, ext, dev, cap, reg, lso_x, lsi_x, port_in, port_out)")),
        })
    }

    pub fn space(self) -> &'static str {
        match self {
            Pin::Ad(_) => "ad",
            Pin::Hsi(_) => "hsi",
            Pin::Hso(_) => "hso",
            Pin::Lso(_) => "lso",
            Pin::Bidi(_) => "bidi",
            Pin::Dco(_) => "dco",
            Pin::Ext(_) => "ext",
            Pin::Dev { .. } | Pin::DevBit { .. } => "dev",
            Pin::Cap { .. } => "cap",
            Pin::Reg { .. } => "reg",
            Pin::LsoX { .. } => "lso_x",
            Pin::LsiX { .. } => "lsi_x",
            Pin::PortIn { .. } => "port_in",
            Pin::PortOut { .. } => "port_out",
        }
    }

    /// The channel or bit number (for a port pin, the bit).
    pub fn number(self) -> u8 {
        match self {
            Pin::Ad(n) | Pin::Hsi(n) | Pin::Hso(n) | Pin::Lso(n) | Pin::Bidi(n) | Pin::Dco(n) | Pin::Ext(n) => n,
            Pin::PortIn { bit, .. } | Pin::PortOut { bit, .. } | Pin::DevBit { bit, .. } | Pin::LsoX { bit, .. } | Pin::LsiX { bit, .. } => bit,
            Pin::Dev { ch, .. } => ch,
            // A capture or register pin has no channel or bit: its address names it.
            Pin::Cap { .. } | Pin::Reg { .. } => 0,
        }
    }

    /// Whether the module drives the pin: an LSO, bidirectional or HSO line, an output port bit,
    /// a DUCE or device channel or bit, a register it writes, or an expander output bit.
    pub fn is_output(self) -> bool {
        matches!(self, Pin::Lso(_) | Pin::Bidi(_) | Pin::Hso(_) | Pin::PortOut { .. } | Pin::Dco(_) | Pin::Dev { .. } | Pin::DevBit { .. } | Pin::Reg { .. } | Pin::LsoX { .. })
    }

    /// The level of bit `bit` of expander register `reg` (0 = A to 3 = D): in the byte the module
    /// last wrote to that output register (`out`), or in the input byte the expander's last
    /// refresh shifted in; false on an 8061.
    pub fn expander_bit(bus: &Bus, reg: u8, bit: u8, out: bool) -> bool {
        bus.x65.as_deref().and_then(|x| if out { x.lso_exp.get(reg as usize) } else { x.lsi_in.get(reg as usize) }).is_some_and(|b| b >> bit & 1 == 1)
    }

    /// Whether the pin is on when the module's outputs (and external port `ext`) are as given.
    pub fn output_on(self, lso: u8, bidi: u8, bus: &Bus) -> bool {
        match self {
            Pin::Lso(b) => lso >> b & 1 == 1,
            Pin::Bidi(b) => bidi >> b & 1 == 1,
            Pin::PortOut { addr, bit } | Pin::PortIn { addr, bit } => bus.peek8(addr) >> bit & 1 == 1,
            Pin::Dco(n) => Pin::duce_duty(bus, n) > 0.0,
            Pin::Dev { addr, ch } => Pin::device_duty(bus, addr, ch) > 0.0,
            Pin::DevBit { addr, ch, bit } => Pin::device_byte(bus, addr, ch) >> bit & 1 == 1,
            Pin::Reg { addr } => Pin::register_byte(bus, addr) != 0,
            Pin::LsoX { reg, bit } => Pin::expander_bit(bus, reg, bit, true),
            // The HSO output pins 0-9, as the commands drive them (`Periph::hso_fire`); on an
            // 8065 also 10-15, the expander's HSO pins A-F (`Ext65::hso_exp`).
            Pin::Hso(n) => Pin::hso_level(bus, n),
            _ => false,
        }
    }

    /// An HSO channel's level: 0-9 from the HSO unit's pins, 10-15 from an 8065 expander's HSO
    /// pins A-F (the commands 0x0A-0x0F set and clear them, `bus65` `hso_execute`; EXIT's HEGO
    /// heaters on 11 and 15, its A/C clutch on 13). Low on an 8061, which has no 10-15.
    fn hso_level(bus: &Bus, n: u8) -> bool {
        match n {
            0..=9 => bus.periph.hso_pins >> n & 1 == 1,
            10..=15 => bus.x65.as_deref().is_some_and(|x| x.hso_exp >> (n - 10) & 1 == 1),
            _ => false,
        }
    }

    /// The pin as the module sees it now, without side effects (EEC-V V4h, the Pinout tab): a
    /// level for a digital pin (an HSO channel's 0-15, as [`Pin::output_on`]; a port as the
    /// bus reads it), the counts an A/D channel converts (a held channel's hold, 10 bits) or a
    /// converter channel carries, a duty for a DUCE or device channel.
    pub fn reading(self, bus: &Bus) -> PinReading {
        let p = &bus.periph;
        match self {
            Pin::Hsi(n) => PinReading::Level(p.hsi_pins() >> n & 1 == 1),
            Pin::Hso(n) => PinReading::Level(Pin::hso_level(bus, n)),
            Pin::Lso(n) => PinReading::Level(p.lso >> n & 1 == 1),
            Pin::Bidi(n) => PinReading::Level(p.bidir_out >> n & 1 == 1),
            Pin::PortIn { addr, bit } | Pin::PortOut { addr, bit } => PinReading::Level(bus.peek8(addr) >> bit & 1 == 1),
            Pin::Ad(n) => {
                let raw = p.ad_hold.filter(|h| h.0 == n).map_or_else(|| p.ad_inputs.get(n as usize).copied().unwrap_or(0), |h| h.1);
                PinReading::Counts(raw & 0x3FF)
            }
            Pin::Ext(n) => PinReading::Counts(bus.x65.as_deref().and_then(|x| x.converter.get(n as usize).copied()).unwrap_or(0)),
            Pin::Dco(n) => PinReading::Duty(Pin::duce_duty(bus, n)),
            Pin::Dev { addr, ch } => PinReading::Duty(Pin::device_duty(bus, addr, ch)),
            Pin::DevBit { addr, ch, bit } => PinReading::Level(Pin::device_byte(bus, addr, ch) >> bit & 1 == 1),
            Pin::Cap { addr } => PinReading::Hz(bus.x65.as_deref().and_then(|x| x.captures.iter().find(|c| c.spec.base == addr)).map_or(0.0, |c| c.freq_hz)),
            Pin::Reg { addr } => PinReading::Counts(u16::from(Pin::register_byte(bus, addr))),
            Pin::LsoX { reg, bit } => PinReading::Level(Pin::expander_bit(bus, reg, bit, true)),
            Pin::LsiX { reg, bit } => PinReading::Level(Pin::expander_bit(bus, reg, bit, false)),
        }
    }

    /// A device channel's duty from the module's last write of it ([`Pin::Dev`]): the low byte
    /// over 255; 0 before the first write, or on an 8061.
    pub fn device_duty(bus: &Bus, addr: u16, ch: u8) -> f64 {
        f64::from(Pin::device_byte(bus, addr, ch)) / 255.0
    }

    /// The byte a register pin reads: in an 8065's device window, the byte the module last wrote
    /// there (the window keeps no memory); elsewhere the memory.
    pub fn register_byte(bus: &Bus, addr: u16) -> u8 {
        let dev = crate::bus65::DEVICE_WINDOW..crate::bus65::DEVICE_WINDOW + crate::bus65::DEVICE_WINDOW_LEN as u16;
        match bus.x65.as_deref() {
            Some(x) if dev.contains(&addr) => x.dev_shadow[(addr - crate::bus65::DEVICE_WINDOW) as usize],
            _ => bus.peek8(addr),
        }
    }

    /// A device channel's last data byte; 0 before the first write, or on an 8061.
    pub fn device_byte(bus: &Bus, addr: u16, ch: u8) -> u8 {
        bus.x65.as_deref().and_then(|x| x.dev_channels.get(&(addr, ch))).copied().unwrap_or(0)
    }

    /// DUCE channel `n`'s duty from its registers ([`crate::companion::DuceView::dco_duty`]): the
    /// high time over the period (the period word holds the period less one; FACT, VET1 run
    /// `duce_isc`: Rb2 x 0x0682 / 32768 lands in 0x0942 with 0x0681 in 0x0940), 0 with no period
    /// or no DUCE, at most 1.
    pub fn duce_duty(bus: &Bus, n: u8) -> f64 {
        // The machine's DUCE: 0x0940 on an 8061, the 8065's window at 0x0F40 (V4e), HLOS's
        // outputs while it is on.
        bus.duce().map_or(0.0, |d| d.dco_duty(n))
    }
}

impl fmt::Display for Pin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Pin::PortIn { addr, bit } | Pin::PortOut { addr, bit } => write!(f, "{}:0x{addr:04X}.{bit}", self.space()),
            Pin::Dev { addr, ch } => write!(f, "dev:0x{addr:04X}.{ch}"),
            Pin::DevBit { addr, ch, bit } => write!(f, "dev:0x{addr:04X}.{ch}.{bit}"),
            Pin::Cap { addr } => write!(f, "cap:0x{addr:04X}"),
            Pin::Reg { addr } => write!(f, "reg:0x{addr:04X}"),
            Pin::LsoX { reg, bit } | Pin::LsiX { reg, bit } => write!(f, "{}:{}.{bit}", self.space(), char::from(b'A' + reg)),
            p => write!(f, "{}:{}", p.space(), p.number()),
        }
    }
}

/// Parses a scale: a number, or `"a/b"` with decimal `a` and `b`, evaluated as `a / b`.
pub fn parse_scale(v: &Value) -> Result<f64, String> {
    match v {
        Value::Int(_) | Value::Float(_) => Ok(v.as_f64().unwrap()),
        Value::Str(s) => {
            let (a, b) = s.split_once('/').ok_or_else(|| format!("scale {s:?} is not a number or \"a/b\""))?;
            let dec = |t: &str| -> Option<f64> {
                let ok = !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.') && t.starts_with(|c: char| c.is_ascii_digit());
                if ok {
                    t.parse::<f64>().ok()
                } else {
                    None
                }
            };
            match (dec(a), dec(b)) {
                (Some(a), Some(b)) if b != 0.0 => Ok(a / b),
                _ => Err(format!("scale {s:?} is not \"a/b\" with decimal a and b")),
            }
        }
        v => Err(format!("a scale is a number or \"a/b\", not a {}", v.kind())),
    }
}

// ----------------------------------------------------------------------------------- entries

/// The labels and provenance every entry carries. Never shown in the UI.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub label: Label,
    pub src: Option<String>,
    /// Labels overriding `label` for the keys named.
    pub field_labels: Vec<(String, Label)>,
    pub conflict: Option<String>,
    pub note: Option<String>,
    /// 1-based line of the entry in the file.
    pub line: usize,
}

impl Meta {
    /// The label of `key`: its `field_labels` override, else the entry's.
    pub fn label_of(&self, key: &str) -> Label {
        self.field_labels.iter().find(|(k, _)| k == key).map_or(self.label, |(_, l)| *l)
    }
}

/// An image known to run the strategy (evidence, not a match rule).
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: String,
    /// `None` when the file name is not a catch code (§14.7).
    pub catch: Option<String>,
    pub image: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub calibration: String,
    pub fingerprint: String,
    pub definition_checked: bool,
    /// The ledger's definition is known wrong for this image (F14: its axes' normalisers differ
    /// from the reference image's), so neither the session nor the UI serves it the definition
    /// (ledger-format.md §4.2, §5.2; [`StrategyLedger::withholds_definition`]). Refused on the
    /// reference member and together with `definition_checked = true`; on an extends member
    /// (§4.21) it means the same.
    pub definition_differs: bool,
    /// The file's own bank order (`bank_map`, one CPU bank per file slot, and `short_bank`), for
    /// a dump whose order detection cannot find: the session loads the file with it when its
    /// sha256 is this member's.
    pub layout: Option<crate::image::BankLayout>,
    pub meta: Meta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AxisEntry {
    pub id: String,
    pub axis: Axis,
    pub source: Option<String>,
    pub meta: Meta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableEntry {
    pub id: String,
    pub def: TableDef,
    pub rows: String,
    pub cols: String,
    pub xdf_title: Option<String>,
    pub meta: Meta,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionEntry {
    pub id: String,
    pub def: FuncDef,
    /// In `Definition.functions` (false for profile-only curves).
    pub definition: bool,
    /// The hardware curve it stands for (`defs::CURVE_ROLES`), with how its axes relate.
    pub role: Option<String>,
    pub axes: Option<Axes>,
    pub x_si: Option<String>,
    pub y_si: Option<String>,
    /// Raw stored pairs of the reference member, X descending.
    pub reference: Option<Vec<(u16, u16)>>,
    pub xdf_title: Option<String>,
    pub meta: Meta,
}

/// Where a scalar's bytes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Calibration,
    /// An immediate inside an instruction.
    Code,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScalarEntry {
    pub id: String,
    pub name: String,
    pub addr: Option<u16>,
    /// The 8065 bank `addr` is in (`None`: the plain space; EEC-V T1).
    pub bank: Option<u8>,
    pub region: Region,
    pub width: Option<Width>,
    pub signed: bool,
    pub count: usize,
    pub scale: Option<f64>,
    pub unit: Option<String>,
    /// Raw values in the reference member (`count` of them).
    pub reference: Option<Vec<i64>>,
    /// An engineering value with no single address.
    pub value: Option<f64>,
    pub raw: Option<i64>,
    /// The XDF constant's title, for workbench phase 4b.
    pub xdf_title: Option<String>,
    pub meta: Meta,
}

impl ScalarEntry {
    /// Where the scalar is, when it has an address.
    pub fn at(&self) -> Option<Addr> {
        self.addr.map(|addr| Addr { bank: self.bank, addr })
    }

    /// Its engineering value on the image in `bus`: the fixed `value` (a code constant, as GUFB's
    /// stoichiometric ratio), else the first raw value at its address times its scale (a
    /// calibration word, as RUTH's 1:34C4); `None` without either or without a width.
    pub fn value_in(&self, bus: &crate::bus::Bus) -> Option<f64> {
        if let Some(v) = self.value {
            return Some(v);
        }
        let at = self.at()?;
        let raw = match self.width? {
            Width::Byte => i64::from(if self.signed { bus.peek_at(at) as i8 as i16 } else { i16::from(bus.peek_at(at)) }),
            Width::Word => {
                let w = u16::from_le_bytes([bus.peek_at(at), bus.peek_at(at.offset(1))]);
                if self.signed { i64::from(w as i16) } else { i64::from(w) }
            }
        };
        Some(raw as f64 * self.scale.unwrap_or(1.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlagEntry {
    pub id: String,
    pub name: String,
    pub addr: u16,
    /// The 8065 bank `addr` is in (`None`: the plain space; EEC-V T1).
    pub bank: Option<u8>,
    pub bit: u8,
    pub reference: Option<u8>,
    /// The XDF flag's title, for workbench phase 4b.
    pub xdf_title: Option<String>,
    pub meta: Meta,
}

/// One term of a summed RAM value.
#[derive(Clone, Debug, PartialEq)]
pub struct SumTerm {
    pub id: String,
    pub k: i64,
    pub addr: u16,
    pub width: Width,
    pub signed: bool,
}

/// Where a RAM variable is and how it is read.
#[derive(Clone, Debug, PartialEq)]
pub enum RamLoc {
    Bit { addr: u16, bit: u8 },
    /// `flag`: read as true when non-zero.
    Value { addr: u16, width: Width, signed: bool, flag: bool },
    Sum(Vec<SumTerm>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RamEntry {
    pub id: String,
    pub name: String,
    pub loc: RamLoc,
    pub count: usize,
    pub scale: Option<f64>,
    pub unit: Option<String>,
    pub meta: Meta,
    /// `bits`: what the strategy means by each bit of a byte or word value it packs flags
    /// into (a failure-mode byte), each traced and labelled; bits not listed are not traced.
    pub bits: Vec<RamBit>,
}

/// One named bit of a RAM value (`bits = [{ bit, name, about, label, src }]` on a `[ram.*]`
/// entry).
#[derive(Clone, Debug, PartialEq)]
pub struct RamBit {
    pub bit: u8,
    /// A short name ("ECT", "Baro not learned").
    pub name: String,
    /// What the strategy does while it is set, in a sentence.
    pub about: String,
    pub label: Label,
    pub src: String,
}

impl RamEntry {
    /// The named bit `bit`, if the ledger traces it.
    pub fn bit_name(&self, bit: u8) -> Option<&RamBit> {
        self.bits.iter().find(|b| b.bit == bit)
    }
}

fn read_word(cpu: &Cpu, addr: u16, width: Width, signed: bool) -> f64 {
    match (width, signed) {
        (Width::Byte, false) => cpu.bus.peek8(addr) as f64,
        (Width::Byte, true) => cpu.bus.peek8(addr) as i8 as f64,
        (Width::Word, false) => cpu.bus.peek16(addr) as f64,
        (Width::Word, true) => cpu.bus.peek16(addr) as i16 as f64,
    }
}

impl RamEntry {
    /// Whether the entry is a one-bit or non-zero flag.
    pub fn is_flag(&self) -> bool {
        matches!(self.loc, RamLoc::Bit { .. } | RamLoc::Value { flag: true, .. })
    }

    /// The stored value (a bit is 0 or 1; a sum is `Σ k × raw`, terms in written order).
    pub fn read_raw(&self, cpu: &Cpu) -> f64 {
        match &self.loc {
            RamLoc::Bit { addr, bit } => (cpu.bus.peek8(*addr) >> bit & 1) as f64,
            RamLoc::Value { addr, width, signed, .. } => read_word(cpu, *addr, *width, *signed),
            RamLoc::Sum(terms) => {
                let mut it = terms.iter().map(|t| t.k as f64 * read_word(cpu, t.addr, t.width, t.signed));
                let first = it.next().unwrap_or(0.0);
                it.fold(first, |a, b| a + b)
            }
        }
    }

    /// Flags as true or false.
    pub fn read_flag(&self, cpu: &Cpu) -> bool {
        self.read_raw(cpu) != 0.0
    }
}

/// The engineering value of `e`: raw × scale (1 or 0 for a flag).
pub fn read_ram(e: &RamEntry, cpu: &Cpu) -> f64 {
    if e.is_flag() {
        return if e.read_flag(cpu) { 1.0 } else { 0.0 };
    }
    e.read_raw(cpu) * e.scale.unwrap_or(1.0)
}

/// How entries combine (4a: a blend of two tables by a RAM weight).
#[derive(Clone, Debug, PartialEq)]
pub struct Relation {
    pub id: String,
    pub kind: String,
    pub tables: Vec<String>,
    pub a: String,
    pub b: String,
    pub weight: String,
    pub full: i64,
    pub meta: Meta,
}

/// A pin the strategy uses, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Signal {
    pub name: String,
    pub pin: Pin,
    /// The UI pin label.
    pub display: Option<String>,
    pub aliases: Vec<String>,
    /// The connector pin the signal is on (EEC-V V4h), with its own label and source: the pin
    /// is a board fact, usually INFERENCE from a vehicle chart, where the resource is the ROM's.
    pub connector: Option<ConnectorPin>,
    /// How an analogue input is wired, for wire faults (`class`, `open`, `short_ground`,
    /// `short_vref`; faults plan §2.3).
    pub wiring: Option<Wiring>,
    pub meta: Meta,
}

/// How an analogue input relates to the module's 5 V reference (faults plan §2.3). It names the
/// circuit; the counts each wire fault reads are the signal's own data ([`Wiring`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputClass {
    /// A thermistor to signal return, pulled up inside the module.
    Thermistor,
    /// A three-wire sensor on the reference: its wiper between the reference and return.
    Ratiometric,
    /// A sensor with its own supply that drives the pin (a MAF, an oxygen sensor, a divided
    /// battery feed).
    Absolute,
    /// A two-state switch read on an analogue pin through the module's input network (a
    /// neutral/drive switch): one state at signal return, the other at the reference.
    Switch,
}

impl InputClass {
    pub fn name(self) -> &'static str {
        match self {
            InputClass::Thermistor => "thermistor",
            InputClass::Ratiometric => "ratiometric",
            InputClass::Absolute => "absolute",
            InputClass::Switch => "switch",
        }
    }

    pub fn parse(s: &str) -> Option<InputClass> {
        [InputClass::Thermistor, InputClass::Ratiometric, InputClass::Absolute, InputClass::Switch].into_iter().find(|c| c.name() == s)
    }
}

/// What the module's converter reads on a pin with one wire fault: counts in the pin's own
/// range, with their label and source.
#[derive(Clone, Debug, PartialEq)]
pub struct WireLevel {
    pub counts: u16,
    pub label: Label,
    pub src: String,
}

/// A signal's wiring for wire faults: its class and the counts an open signal wire, a short to
/// signal return and a short to the 5 V reference each read. A level not given is not known, and
/// that fault is refused on the signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Wiring {
    pub class: InputClass,
    pub class_label: Label,
    pub class_src: String,
    pub open: Option<WireLevel>,
    pub short_ground: Option<WireLevel>,
    pub short_vref: Option<WireLevel>,
    /// The code the strategy sets for each wire fault (`expect`), where traced.
    pub expect: Option<WireCodes>,
}

/// The code a strategy sets for each wire fault on a signal, as it writes its codes (`51`,
/// `P0118`), with the label and source of the trace: `expect = { open, short_ground,
/// short_vref, label, src }`.
#[derive(Clone, Debug, PartialEq)]
pub struct WireCodes {
    pub open: Option<String>,
    pub short_ground: Option<String>,
    pub short_vref: Option<String>,
    pub label: Label,
    pub src: String,
}

/// The wire-fault level keys of a signal, in the order [`Wiring`] holds them.
pub const WIRE_LEVEL_KEYS: [&str; 3] = ["open", "short_ground", "short_vref"];

/// What [`Pin::reading`] gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PinReading {
    Level(bool),
    Counts(u16),
    Duty(f64),
    /// A frequency input's frequency.
    Hz(f64),
}

impl PinReading {
    /// High, or a non-zero reading.
    pub fn active(self) -> bool {
        match self {
            PinReading::Level(b) => b,
            PinReading::Counts(c) => c > 0,
            PinReading::Duty(d) | PinReading::Hz(d) => d > 0.0,
        }
    }
}

impl std::fmt::Display for PinReading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PinReading::Level(b) => f.write_str(if *b { "high" } else { "low" }),
            PinReading::Counts(c) => write!(f, "{c} counts"),
            PinReading::Duty(d) => write!(f, "{:.0} %", d * 100.0),
            PinReading::Hz(h) => write!(f, "{h:.1} Hz"),
        }
    }
}

/// A signal's connector pin (`[signals] <id>.connector = { pin, label, src }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorPin {
    pub pin: u16,
    pub label: Label,
    pub src: String,
}

/// The most `[connector]` pins a ledger may give.
pub const MAX_HARNESS_PINS: usize = crate::connector::MAX_PINS as usize;
/// The longest `[connector]` function text.
pub const MAX_HARNESS_FUNCTION: usize = 80;

/// A connector pin the vehicle's harness uses with no traced signal of the module behind it
/// (`[connector] <pin> = { function, label, src }`, §4.24): a sensor return, a reference
/// supply, a bus line, a coil an ignition stage inside the module drives, or a pin whose
/// resource is not traced yet.
#[derive(Clone, Debug, PartialEq)]
pub struct HarnessPin {
    pub pin: u16,
    /// What the pin carries, in the chart's words.
    pub function: String,
    pub meta: Meta,
}

// ---------------------------------------------------------------------------------- profiles

#[derive(Clone, Debug, PartialEq)]
pub struct KeyCycleProfile {
    pub kam: Kam,
}

/// The most `[profile] kam` ranges a ledger may give.
pub const MAX_KAM_RANGES: usize = 16;

/// The Keep-Alive Memory a power loss keeps (`[profile] kam`): one or more inclusive address
/// ranges, ascending, none overlapping another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kam(Vec<RangeInclusive<u16>>);

impl Kam {
    /// The ranges as given, or `None` when there are none, more than [`MAX_KAM_RANGES`], or
    /// they are not ascending and apart.
    pub fn new(ranges: Vec<RangeInclusive<u16>>) -> Option<Kam> {
        let apart = ranges.windows(2).all(|w| w[0].end() < w[1].start());
        let ascending = ranges.iter().all(|r| r.start() <= r.end());
        (!ranges.is_empty() && ranges.len() <= MAX_KAM_RANGES && apart && ascending).then_some(Kam(ranges))
    }

    pub fn contains(&self, addr: u16) -> bool {
        self.0.iter().any(|r| r.contains(&addr))
    }

    pub fn ranges(&self) -> &[RangeInclusive<u16>] {
        &self.0
    }

    /// Every kept address, ascending.
    pub fn addrs(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.iter().flat_map(|r| r.clone())
    }
}

impl From<RangeInclusive<u16>> for Kam {
    fn from(r: RangeInclusive<u16>) -> Kam {
        Kam(vec![r])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelfTestProfile {
    /// The STO line's signal name.
    pub sto: String,
    /// The STO line: an LSO bit, or an HSO channel whose commands carry the level (bit 4, as
    /// `Periph::hso_fire` drives the pin). Nothing else: a port write leaves no change record.
    pub sto_line: Pin,
    /// The STI input's signal name, and its line: an HSI pin (grounded = level 0), or an A/D
    /// channel that reads `sti_counts` while the line is grounded.
    pub sti: String,
    pub sti_line: Pin,
    pub sti_counts: Option<u16>,
    /// The LSO bit drawn as the lamp.
    pub mil_bit: Option<u8>,
    pub code_table: Option<ScalarEntry>,
    pub stored_codes: Option<RamEntry>,
    pub vip: Option<RamEntry>,
    /// The order a fast block sends a three-digit code's digits in: position i carries digit
    /// `fast_digit_order[i]` (1 = hundreds). `[1, 2, 3]` unless the ledger gives it.
    pub fast_digit_order: [u8; 3],
    /// A step that asks the operator to work a control (`prompt`), which the built-in routines
    /// answer; `None` for a self-test that runs without the operator.
    pub prompt: Option<SelfTestPrompt>,
}

impl SelfTestProfile {
    /// The STO line's LSO bit, when the line is an LSO pin.
    pub fn sto_lso(&self) -> Option<u8> {
        match self.sto_line {
            Pin::Lso(b) => Some(b),
            _ => None,
        }
    }

    /// The STO line's HSO channel, when the line is an HSO pin.
    pub fn sto_hso(&self) -> Option<u8> {
        match self.sto_line {
            Pin::Hso(c) => Some(c),
            _ => None,
        }
    }

    /// The STI line's HSI pin, when the line is an HSI pin.
    pub fn sti_hsi(&self) -> Option<u8> {
        match self.sti_line {
            Pin::Hsi(p) => Some(p),
            _ => None,
        }
    }

    /// The STI line's A/D channel and the counts it reads grounded, when the line is an A/D
    /// channel.
    pub fn sti_ad(&self) -> Option<(u8, u16)> {
        match (self.sti_line, self.sti_counts) {
            (Pin::Ad(ch), Some(c)) => Some((ch, c)),
            _ => None,
        }
    }

    /// Grounds or opens STI on `p`: an HSI pin goes low or high in `pins` (returned), an A/D
    /// line is held at its grounded counts or let go ([`Periph::ad_hold`]).
    pub fn apply_sti(&self, p: &mut crate::periph::Periph, pins: u8, grounded: bool) -> u8 {
        if let Some((ch, counts)) = self.sti_ad() {
            p.ad_hold = grounded.then_some((ch, counts));
            return pins;
        }
        match self.sti_hsi() {
            Some(pin) if grounded => pins & !(1 << pin),
            Some(pin) => pins | 1 << pin,
            None => pins,
        }
    }
}

/// The dashboard roles (§4.13), one RAM entry each. `fuel_in_sync` is optional: a strategy with
/// no sequential-fuel flag (ANY1: nothing sets R2E.7) names none.
#[derive(Clone, Debug, PartialEq)]
pub struct DashboardProfile {
    pub rpm: RamEntry,
    pub cranking: RamEntry,
    pub underspeed: RamEntry,
    pub synced: RamEntry,
    pub fuel_in_sync: Option<RamEntry>,
    pub ect_f: RamEntry,
    pub act_f: RamEntry,
    pub vbat: RamEntry,
    pub bp_inhg: RamEntry,
    pub maf: RamEntry,
    pub spark_adv: RamEntry,
    pub pw_ms: RamEntry,
    pub lambse1: RamEntry,
    pub closed_loop: RamEntry,
    pub load: RamEntry,
    /// GUFB's lug timer and its counterparts (a raw byte); optional since RUTH R4, which has
    /// no traced counterpart.
    pub lugtmr: Option<RamEntry>,
    /// F3 (boost plan B4): the module's manifold pressure (a number in inHg) and its boost
    /// solenoid duty (a number in %), for a strategy that reads MAP and drives the solenoid in a
    /// loop of its own; optional.
    pub map: Option<RamEntry>,
    pub boost_duty: Option<RamEntry>,
    /// The flag roles mapped with `!` (F11, [`split_invert`]): each reads the inverse of its
    /// entry. Empty for GUFB; ANY1's `closed_loop` is `"!ram.olflg"`, the open-loop flag.
    pub inverted: Vec<&'static str>,
}

impl DashboardProfile {
    /// The entry that plays `role`; `None` for a role the profile does not map (only an optional
    /// role can be absent) or a name that is no role.
    pub fn entry(&self, role: &str) -> Option<&RamEntry> {
        Some(match role {
            "rpm" => &self.rpm,
            "cranking" => &self.cranking,
            "underspeed" => &self.underspeed,
            "synced" => &self.synced,
            "fuel_in_sync" => return self.fuel_in_sync.as_ref(),
            "ect_f" => &self.ect_f,
            "act_f" => &self.act_f,
            "vbat" => &self.vbat,
            "bp_inhg" => &self.bp_inhg,
            "maf" => &self.maf,
            "spark_adv" => &self.spark_adv,
            "pw_ms" => &self.pw_ms,
            "lambse1" => &self.lambse1,
            "closed_loop" => &self.closed_loop,
            "load" => &self.load,
            "lugtmr" => return self.lugtmr.as_ref(),
            "map" => return self.map.as_ref(),
            "boost_duty" => return self.boost_duty.as_ref(),
            _ => return None,
        })
    }

    /// The flag `role` as the module means it: its entry's bit, inverted when the role is mapped
    /// with `!`; false for a role the profile does not map.
    pub fn flag(&self, role: &str, cpu: &Cpu) -> bool {
        self.entry(role).is_some_and(|e| e.read_flag(cpu) != self.inverted.contains(&role))
    }
}

/// F11: a `[readings]` mapping line may be written `"!ram.<id>"`, a flag read inverted. The one
/// parser of that form: whether the line has the `!`, and the reference after it.
pub fn split_invert(text: &str) -> (bool, &str) {
    match text.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, text),
    }
}

/// A dashboard role: what kind of entry it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoleKind {
    /// A scaled number with this display unit.
    Number(&'static str),
    Flag,
    /// The stored integer, of this width.
    Raw(Width),
}

const READING_ROLES: [(&str, RoleKind); 19] = [
    ("rpm", RoleKind::Number("rpm")),
    ("cranking", RoleKind::Flag),
    ("underspeed", RoleKind::Flag),
    ("synced", RoleKind::Flag),
    ("fuel_in_sync", RoleKind::Flag),
    ("ect_f", RoleKind::Number("°F")),
    ("act_f", RoleKind::Number("°F")),
    ("vbat", RoleKind::Number("V")),
    ("bp_inhg", RoleKind::Number("inHg")),
    ("maf", RoleKind::Raw(Width::Word)),
    ("spark_adv", RoleKind::Number("° BTDC")),
    ("pw_ms", RoleKind::Number("ms")),
    ("lambse1", RoleKind::Number("λ")),
    ("closed_loop", RoleKind::Flag),
    ("load", RoleKind::Number("")),
    ("lugtmr", RoleKind::Raw(Width::Byte)),
    ("map", RoleKind::Number("inHg")),
    ("boost_duty", RoleKind::Number("%")),
    ("idle_rpm", RoleKind::Number("rpm")),
];

/// The dashboard roles a profile may leave out (§4.13; F3 adds the boost loop's two, RUTH R4
/// the lug timer, R13 the desired idle).
const OPTIONAL_READINGS: [&str; 5] = ["fuel_in_sync", "map", "boost_duty", "lugtmr", "idle_rpm"];

/// What a strategy learns of its automatic's ratios, from `[readings]` (§4.13, `gear_ratios`,
/// `gear_ratio_unset`, `ratio_factor`, `ratio_factor_kept`): the learned ratio of each forward
/// gear, the raw value a gear reads before it has learned one, and the factor the strategy adopts
/// from them with its kept flag. Read with or without the dashboard capability.
#[derive(Clone, Debug, PartialEq)]
pub struct RatioLearning {
    /// One word or byte value per forward gear, 1st first.
    pub gears: Vec<RamEntry>,
    /// The stored integer of a gear with no learned ratio.
    pub unset: i64,
    /// The adopted factor (a number), and the flag set while it is kept.
    pub factor: Option<RamEntry>,
    pub kept: Option<RamEntry>,
}

/// A [`RatioLearning`] read from the module's RAM.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LearnedRatios {
    /// Each forward gear's learned ratio (its entry's scale), 1st first; `None` while the gear
    /// reads the unset value.
    pub gears: Vec<Option<f64>>,
    /// The adopted factor and its kept flag, where the ledger maps them.
    pub factor: Option<f64>,
    pub kept: Option<bool>,
}

impl RatioLearning {
    pub fn read(&self, cpu: &Cpu) -> LearnedRatios {
        LearnedRatios {
            gears: self.gears.iter().map(|e| (e.read_raw(cpu) as i64 != self.unset).then(|| read_ram(e, cpu))).collect(),
            factor: self.factor.as_ref().map(|e| read_ram(e, cpu)),
            kept: self.kept.as_ref().map(|e| e.read_raw(cpu) != 0.0),
        }
    }
}

/// The `[readings]` lines of [`RatioLearning`]: not mapping roles of the dashboard.
const RATIO_LEARNING_KEYS: [&str; 4] = ["gear_ratios", "gear_ratio_unset", "ratio_factor", "ratio_factor_kept"];

/// The KOEO bench models (§4.15).
#[derive(Clone, Debug, PartialEq)]
pub struct BenchProfile {
    /// The BP sensor's square wave; `None` for a module with no BP input (RUTH).
    pub bp: Option<BenchBp>,
    /// In-range input counts for a KOEO run: (A/D or converter channel, counts).
    pub koeo_ad: Vec<(AnalogIn, u16)>,
    /// The output current check; `None` for a module with no OCC input.
    pub occ: Option<BenchOcc>,
    /// The fuel-pump monitor: its external input port and bit, and the output it follows;
    /// `None` for a strategy whose KOEO has no pump-monitor check (`fpm` and `fpm_follows`
    /// absent).
    pub fpm: Option<FpmMirror>,
    /// HSI lines held low on the bench (`koeo_hsi_low`), under the engine plant too (F12):
    /// ANY1's KOEO posts 539 with A/C requested (HSI 4 high). Empty for GUFB.
    pub koeo_hsi_low: Vec<u8>,
    /// Half period of the KOEO IDM heartbeat in machine states (`koeo_idm_half_period_states`),
    /// and the `idm` signal's HSI pin it is driven on; both `None` without the key (GUFB).
    pub koeo_idm_half_period_states: Option<u64>,
    /// With `koeo_idm_half_period_states`: the heartbeat's low time in machine states
    /// (`koeo_idm_low_states`), a pulse train low for this long and high for the half period;
    /// `None` for a square wave.
    pub koeo_idm_low_states: Option<u64>,
    pub idm_hsi: Option<u8>,
}

/// The BP sensor's square wave on the bench and under the engine (§4.15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BenchBp {
    /// HSI pin of the BP square wave, and its half period in machine states.
    pub hsi: u8,
    pub half_period_states: u64,
}

/// The output current check (§4.15): an A/D channel whose counts rise with each output on.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchOcc {
    /// A/D channel of OCC, and the outputs it counts.
    pub ad: usize,
    pub outputs: Vec<Pin>,
    pub base_counts: u16,
    pub step_counts: u16,
}

impl BenchOcc {
    /// OCC counts for the outputs as they are now.
    pub fn counts(&self, cpu: &Cpu) -> u16 {
        let (lso, bidi) = (cpu.bus.periph.lso, cpu.bus.periph.bidir_out);
        let n = self.outputs.iter().filter(|p| p.output_on(lso, bidi, &cpu.bus)).count() as u16;
        self.base_counts + self.step_counts * n
    }
}

impl BenchProfile {

    /// The fuel-pump-monitor port value for the outputs as they are now (0 without a monitor on
    /// a port).
    pub fn fpm_port_value(&self, cpu: &Cpu) -> u8 {
        match self.fpm.as_ref() {
            Some(f @ FpmMirror { line: FpmLine::Port { bit, .. }, .. }) => (f.follows.output_on(cpu.bus.periph.lso, cpu.bus.periph.bidir_out, &cpu.bus) as u8) << bit,
            _ => 0,
        }
    }
}

/// The bench's fuel-pump monitor (§4.15): an input that mirrors an output.
#[derive(Clone, Debug, PartialEq)]
pub struct FpmMirror {
    pub line: FpmLine,
    pub follows: Pin,
}

/// Where the pump monitor comes in: an input port bit (high with the output on), or an A/D
/// channel at `on` counts with the output on and `off` counts with it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpmLine {
    Port { addr: u16, bit: u8 },
    Ad { channel: u8, off: u16, on: u16 },
}

impl FpmMirror {
    /// The input port the monitor drives, if it is a port bit.
    pub fn port(&self) -> Option<&u16> {
        match &self.line {
            FpmLine::Port { addr, .. } => Some(addr),
            FpmLine::Ad { .. } => None,
        }
    }
}

/// The sensors' A/D channels the plant drives. TAR and SCCS are optional: a strategy that
/// converts neither (ANY1) names no signal for them. So are EGO2 and NDS: a strategy with one
/// HEGO and no neutral-drive input (ANTI) names neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantAd {
    pub tar: Option<usize>,
    /// VCAL: an A/D channel on an EEC-IV; `None` for a module that has none.
    pub vcal: Option<usize>,
    /// The supply voltage: an A/D channel on an EEC-IV, a converter channel on an 8065 that
    /// reads it through the external converter; `None` for a module that reads neither.
    pub vpwr: Option<AnalogIn>,
    pub sccs: Option<usize>,
    pub ego2: Option<AnalogIn>,
    /// The downstream sensors, banks 1 and 2 (EEC-V V4g; `signal.ego3`, `signal.ego4`).
    pub ego3: Option<AnalogIn>,
    pub ego4: Option<AnalogIn>,
    pub maf: AnalogIn,
    pub tp: AnalogIn,
    pub ect: AnalogIn,
    pub act: AnalogIn,
    pub nds: Option<usize>,
    pub ego1: AnalogIn,
    /// The EGR valve position input; `None` without EGR feedback.
    pub evp: Option<usize>,
}

/// The module's input network and the resting values the plant drives (`[plant.inputs]`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlantInputs {
    /// With `signal.tar` only.
    pub tar_counts: Option<u16>,
    /// With `signal.vcal` only.
    pub vcal_counts: Option<u16>,
    /// With `signal.vpwr` only.
    pub vpwr_volts_per_count: Option<f64>,
    /// With `signal.sccs` only.
    pub sccs_counts: Option<u16>,
    /// With `signal.nds` only.
    pub nds_neutral_counts: Option<u16>,
    pub nds_in_gear_counts: Option<u16>,
    /// MAF counts over VCAL's (the module's ratiometric MAF reading); with `signal.vcal` only,
    /// so a MAF without VCAL reads its counts straight (RUTH's converter channel).
    pub maf_vcal_ratio: Option<f64>,
    pub ego_inverted: bool,
    /// The MAF sensor's output below the curve (no flow), counts; 117 when the key is absent.
    pub maf_zero_flow_counts: u16,
    /// The EGO input network, `(counts at 0 V, counts per volt)`, falling with the voltage when
    /// `ego_inverted`; `None` without `ego_zero_counts` and `ego_counts_per_volt` (the plant's
    /// 1367 - 1137 x V, or 1023 / 5 V upright).
    pub ego_network: Option<(f64, f64)>,
    /// The converter word's step for the EGO inputs on converter channels (`ego_word_step`): the
    /// word is a whole number of steps, as a 10-bit reading x 64 leaves its low six bits clear
    /// (FTE1 reads bit 5 as a sign: research/05-hardware-io/boards/eec-v/fte1-hego-network-v4r.md).
    /// 1 when the key is absent.
    pub ego_word_step: u16,
    /// The downstream sensors' lag behind the upstream exhaust mixture, seconds (the catalyst's
    /// storage, INFERENCE); with `signal.ego3` or `ego4` only.
    pub ego_post_tau_s: Option<f64>,
    /// Inputs the plant holds at a level with no traced law (EEC-V V4g; `held`): an A/D or
    /// converter channel at counts, or a `port_in` bit at 0 or 1. A stand-in, not physics.
    pub held: Vec<(Pin, u16)>,
    /// The same, held only while the engine cranks or runs, 0 otherwise (`held_running`: a pump
    /// monitor whose output pin is not traced).
    pub held_running: Vec<(Pin, u16)>,
    /// Inputs that follow one of the module's own outputs (`follows`, `follows_supply`): a
    /// monitor line the module reads to check a driver, or a feedback that rises with a duty.
    pub follows: Vec<Follow>,
    /// The EGR system's feedback input and the module's regulator output (`egr`): the plant
    /// recirculates exhaust through the engine's `[egr]` as the output's duty opens the valve, and
    /// drives the input with its pressure sensor. What the orifice, valve and sensor are is the
    /// engine's.
    pub egr: Option<(Pin, Pin)>,
    /// Switch inputs the driver works (`switches`): the input is on while the control is. The
    /// input is a port bit, an expander input bit, or an HSI line (whose level the plant sets
    /// with a timed edge, ahead of a bench rest-low hold on the same line).
    pub switches: Vec<(Pin, DriverControl)>,
    /// Inputs that read one of two levels by a state of the car (`states`): input, state, level
    /// with the state off, level with it on. An analogue input (`ad`, `ext`) reads counts; a
    /// digital one (`port_in`, `lsi_x`, `hsi`) reads 0 or 1.
    pub states: Vec<(Pin, PlantState, u16, u16)>,
    /// The module's runner output, and the input its position feedback comes back on where the
    /// module reads one (`runner`). What the runners are, how fast they move, how the output
    /// reaches them and whether they report their position is the engine's
    /// (`[induction] runner_*`).
    pub runner: Option<RunnerRow>,
    /// The module's A/C clutch output and the level at which the clutch is engaged (`ac_clutch`).
    pub ac_clutch: Option<(Pin, bool)>,
    /// The module's A/C cut-out output and the level at which it cuts the compressor
    /// (`ac_cutout`; never with `ac_clutch`): a relay in series with the driver's request, so the
    /// clutch is engaged while the driver asks for A/C and the module does not cut it.
    pub ac_cutout: Option<(Pin, bool)>,
    /// The module's cooling-fan outputs and each one's on level (`fans`): a fan running puts air
    /// through the A/C condenser.
    pub fans: Vec<(Pin, bool)>,
    /// Digital inputs that read the state of one of the module's output drivers (`monitors`): a
    /// low-side driver's line, which reads one level with the driver on and the other with it off
    /// and its load connected, or the line's open-circuit level with no load.
    pub monitors: Vec<Monitor>,
}

impl PlantInputs {
    /// The HSI lines the plant sets from its switches and states (bit n = HSIn): the plant owns
    /// them, ahead of a bench rest-low hold on the same line.
    pub fn hsi_lines(&self) -> u8 {
        let hsi = |p: Pin| match p {
            Pin::Hsi(n) => 1u8 << n,
            _ => 0,
        };
        self.switches.iter().map(|&(p, _)| hsi(p)).chain(self.states.iter().map(|&(p, ..)| hsi(p))).fold(0, |m, b| m | b)
    }
}

/// A digital input that monitors one of the module's output drivers (`[plant.inputs] monitors`).
///
/// With the driver on the line reads `on_level`, load or no load (an on driver holds its side of
/// the load). With it off the load pulls the line to the other level; with no load fitted (a
/// connector unplugged, a part the car lacks) the line rests at `open_level`, the module's own
/// bias.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// The input: a bit of an 8065's expander inputs (`lsi_x`) or an input port bit (`port_in`).
    pub input: Pin,
    /// The output it watches, and the output's signal name (whose load the plant fits or not:
    /// a transmission solenoid's role is fitted with the car's gearbox).
    pub output: Pin,
    pub output_name: String,
    pub on_level: bool,
    pub open_level: bool,
}

impl Monitor {
    /// The level the input reads with its driver `on` and its load `loaded`.
    pub fn level(&self, on: bool, loaded: bool) -> bool {
        match (on, loaded) {
            (true, _) => self.on_level,
            (false, true) => !self.on_level,
            (false, false) => self.open_level,
        }
    }
}

/// A state of the car a two-level analogue input reads (`[plant.inputs] states`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantState {
    /// The A/C's high-pressure switch is closed (the vehicle file's `[ac]`).
    AcHighPressure,
    /// The driver steers against a load (the power-steering pressure switch).
    Steering,
}

impl PlantState {
    pub const NAMES: [&'static str; 2] = ["ac_high_pressure", "steering"];

    pub fn parse(s: &str) -> Option<PlantState> {
        match s {
            "ac_high_pressure" => Some(PlantState::AcHighPressure),
            "steering" => Some(PlantState::Steering),
            _ => None,
        }
    }
}

/// An input that follows one of the module's outputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    /// The analogue input the plant drives.
    pub input: Pin,
    /// The output it follows, read as a share 0 to 1: a level, a duty, or a register byte over 255.
    pub output: Pin,
    pub law: FollowLaw,
}

/// How a [`Follow`] input reads against its output's share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FollowLaw {
    /// `follows`: `off` counts with the output at 0, `on` counts with it full, linear between (a
    /// pulsed output reads its mean).
    Counts { off: u16, on: u16 },
    /// `follows_supply`: the low side of a load fed from the battery, through a divider: `ratio`
    /// times the battery voltage with the output off, 0 V with it on, linear between.
    Supply { ratio: f64 },
}

impl Follow {
    /// The input's 10-bit counts with the output at `share` (0 to 1) and the battery at `vbat`.
    pub fn counts(&self, share: f64, vbat: f64) -> u16 {
        let s = share.clamp(0.0, 1.0);
        let c = match self.law {
            FollowLaw::Counts { off, on } => f64::from(off) + (f64::from(on) - f64::from(off)) * s,
            FollowLaw::Supply { ratio } => ratio * vbat.max(0.0) * (1.0 - s) / 5.0 * 1023.0,
        };
        c.round().clamp(0.0, 1023.0) as u16
    }
}

/// A control of the driver's that works a switch input (`[plant.inputs] switches`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverControl {
    /// The brake pedal: on while it is pressed at all.
    Brake,
    /// The air-conditioning request.
    Ac,
    /// A kickdown switch at the accelerator's end of travel: on with the pedal on the floor
    /// (the throttle wide open).
    Kickdown,
    /// A power-steering pressure switch: on while the driver steers against a load (the
    /// engine control `steer`, which loads the engine through the pump).
    Steering,
    /// An automatic's overdrive cancel button on the selector: on while it is pressed (the
    /// engine control `od_cancel`).
    OdCancel,
}

impl DriverControl {
    pub const NAMES: [&'static str; 5] = ["brake", "ac", "kickdown", "steering", "od_cancel"];

    pub fn parse(s: &str) -> Option<DriverControl> {
        match s {
            "brake" => Some(DriverControl::Brake),
            "ac" => Some(DriverControl::Ac),
            "kickdown" => Some(DriverControl::Kickdown),
            "steering" => Some(DriverControl::Steering),
            "od_cancel" => Some(DriverControl::OdCancel),
            _ => None,
        }
    }

    /// The control's name, as the ledger writes it.
    pub fn name(self) -> &'static str {
        match self {
            DriverControl::Brake => "brake",
            DriverControl::Ac => "ac",
            DriverControl::Kickdown => "kickdown",
            DriverControl::Steering => "steering",
            DriverControl::OdCancel => "od_cancel",
        }
    }
}

/// How a self-test asks the operator to act (`[self_test] prompt`, §4.14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptForm {
    /// One slow pulse on the self-test output: a slow block that is a whole code of one pulse
    /// (read as 10), after the routine starts watching and before any fast block carrying a code.
    SlowPulse,
}

impl PromptForm {
    pub const NAMES: [&'static str; 1] = ["slow_pulse"];

    pub fn parse(s: &str) -> Option<PromptForm> {
        match s {
            "slow_pulse" => Some(PromptForm::SlowPulse),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            PromptForm::SlowPulse => "slow_pulse",
        }
    }
}

/// A self-test step that waits for the operator (`[self_test] prompt`): how the prompt shows on
/// the self-test output, the driver's control that answers it, and how long the operator holds
/// it. The control is one that `[plant.inputs] switches` maps to an input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelfTestPrompt {
    pub form: PromptForm,
    pub control: DriverControl,
    pub hold_s: f64,
}

/// The longest a prompt's control may be held, seconds.
pub const MAX_PROMPT_HOLD_S: f64 = 60.0;

/// One row of a `[plant.inputs]` list as read: its names, its numbers and its line.
type InputRow = (Vec<String>, Vec<f64>, usize);

/// The module's switched-runner wiring (`[plant.inputs] runner`): its output, and the feedback
/// input with the counts that input rests at with nothing connected, where the module reads the
/// runners' position (a row `[input, output, counts]`; an output-only row `[output]` has none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunnerRow {
    pub output: Pin,
    pub feedback: Option<(Pin, u16)>,
}

/// The most entries `[plant.inputs] held` or `held_running` may hold.
pub const MAX_HELD_INPUTS: usize = 32;

impl PlantInputs {
    /// The A/D counts the EGO input network gives for a sensor at `volts`, falling with the
    /// voltage when `inverted` (the plant's polarity, normally `ego_inverted`).
    pub fn ego_counts(&self, volts: f64, inverted: bool) -> u16 {
        match self.ego_network {
            Some((zero, gain)) => {
                let c = if inverted { zero - gain * volts } else { zero + gain * volts };
                c.round().clamp(0.0, 1000.0) as u16
            }
            None => crate::engine::ego_counts(volts, inverted),
        }
    }

    /// [`PlantInputs::ego_counts`] on `input`: an A/D channel as that, a converter channel
    /// (Hx-AD, EEC-V) through the network clamped to the converter's word.
    pub fn ego_counts_for(&self, volts: f64, inverted: bool, input: AnalogIn) -> u16 {
        match (input, self.ego_network) {
            (AnalogIn::Ext(_), Some((zero, gain))) => {
                let c = if inverted { zero - gain * volts } else { zero + gain * volts };
                let step = f64::from(self.ego_word_step.max(1));
                let top = (f64::from(input.max_counts()) / step).floor() * step;
                ((c / step).round() * step).clamp(0.0, top) as u16
            }
            _ => self.ego_counts(volts, inverted),
        }
    }
}

/// `[plant.ignition]`.
#[derive(Clone, Debug, PartialEq)]
pub struct IgnitionProfile {
    /// `spout` or `saw`: what the reference member's calibration drives, and with no selector
    /// the only ignition kind (`saw` is EDIS-N, `spout` TFI).
    pub output: String,
    /// The calibration byte that switches the output between TFI and EDIS, if the strategy has
    /// one; it always carries a `reference` that agrees with `output`.
    pub selector: Option<ScalarEntry>,
    /// With a selector: EDIS when its byte, unsigned, is at least this (1-255).
    pub edis_from: Option<u8>,
    /// 4, 6 or 8 give EDIS-4/6/8; any other value gives 8.
    pub pips_per_cycle: ScalarEntry,
    /// `idm_inverted`: the EDIS module's IDM line rests high and pulses low (false without the
    /// key: it rests low and pulses high).
    pub idm_inverted: bool,
    /// `saw_counter = "restart"`: the ignition stage's SAW counter starts again at each SAW
    /// rising edge, so it reads the last pulse between reads (`"accumulate"`, the default, sums
    /// them as the EDIS module does).
    pub saw_restart: bool,
    /// `msd_max_rpm`: the ignition stage takes multi-spark SAWs below this engine speed (absent:
    /// the stage model's own default, 1200 rpm from [P676]).
    pub msd_max_rpm: Option<f64>,
    /// `stage`: where the ignition stage (the crank decode and the coil drivers) is: a separate
    /// module beside the ECU (`"module"`, the default: an EDIS or TFI module), or inside the ECU
    /// (`"ecu"`, the coils driven from the ECU's own board). Display only (the UI's engine bay).
    pub stage_in_ecu: bool,
}

impl IgnitionProfile {
    /// Whether the calibration asks for EDIS: with a selector, when `selector` (its byte as
    /// read) is at least `edis_from`, compared unsigned; with none, when `output` is `saw`.
    pub fn edis(&self, selector: Option<u8>) -> bool {
        match self.edis_from {
            Some(from) => edis_from_rule(selector, from),
            None => self.output == "saw",
        }
    }
}

/// The selector rule: EDIS when the byte, unsigned, is at least `from` (A9L's "non-zero" is
/// `from` = 1; the native EDIS type bytes are `from` = 4). No byte read, no EDIS.
pub fn edis_from_rule(byte: Option<u8>, from: u8) -> bool {
    byte.is_some_and(|b| b >= from)
}

/// A plant curve: the reference pairs and how to read them.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantCurve {
    pub addr: u16,
    pub raw: Vec<(u16, u16)>,
    pub width: Width,
    pub x_signed: bool,
    pub y_signed: bool,
    pub x_scale: f64,
    pub y_scale: f64,
    /// SI factor of the Y unit (`unit_si`), or 1 when it has none.
    pub y_si_factor: f64,
}

impl PlantCurve {
    fn y(&self, raw: u16) -> f64 {
        match (self.width, self.y_signed) {
            (Width::Byte, true) => raw as u8 as i8 as f64,
            (Width::Word, true) => raw as i16 as f64,
            _ => raw as f64,
        }
    }

    fn x(&self, raw: u16) -> f64 {
        match (self.width, self.x_signed) {
            (Width::Byte, true) => raw as u8 as i8 as f64,
            (Width::Word, true) => raw as i16 as f64,
            _ => raw as f64,
        }
    }
}

/// PATS route (c) (`[profile.pats]` route "switch", EEC-V): the calibration byte that arms the
/// immobiliser, the value that disarms it, and the word that rebalances the code checksum after
/// the change. With a valid key the session lays them as host patches, not edits
/// (`Session::lay_pats_route`): an export keeps the image's own bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatsOff {
    pub switch: crate::addr::Addr,
    pub value: u8,
    pub balance: Option<crate::addr::Addr>,
}

/// The engine plant's profile (§4.16).
#[derive(Clone, Debug, PartialEq)]
pub struct EngineProfile {
    pub pip_hsi: u8,
    pub idm_hsi: u8,
    /// Road speed and barometric pressure on HSI pins; `None` for a module that reads neither
    /// there (RUTH counts road speed in its device window and has no BP sensor).
    pub vss_hsi: Option<u8>,
    /// Road speed on a device capture (`signal.vss` on a `cap:` pin, automatics T4); `None`
    /// otherwise.
    pub vss_cap: Option<u16>,
    /// `[plant] vss_pulse_us`: the road speed sensor's signal on its HSI pin is a pulse this
    /// long (µs) once a cycle, resting low; `None` for a square wave.
    pub vss_pulse_us: Option<f64>,
    pub bp_hsi: Option<u8>,
    pub spark_hso: u8,
    /// HSO channel of each injector from 1, and the fuel-side bank it feeds.
    pub inj_hso: Vec<u8>,
    pub inj_bank: Vec<u8>,
    /// HSI pins, A/D channels and converter channels the plant drives (masks).
    pub driven_hsi: u8,
    pub driven_ad: u16,
    pub driven_ext: u32,
    pub ad: PlantAd,
    /// The EGR vacuum regulator's drive (`signal.evr`): an LSO bit or a DUCE channel; `None`
    /// without one.
    pub evr: Option<Pin>,
    /// The idle-air valve's drive: an LSO bit, an HSO channel, a DUCE channel or a device
    /// channel (`signal.isc`).
    pub isc: Pin,
    /// The idle air while the DUCE is in HLOS (limp home): the DUCE channel whose HLOS ISC output
    /// the board wires to the valve (`signal.isc_hlos`, a `dco` pin); `None` where the strategy
    /// names none, and `isc` then stands.
    pub isc_hlos: Option<Pin>,
    /// The boost solenoid's drive (`[plant] boost_solenoid`, format F1): an LSO bit, an HSO
    /// channel or a DUCE channel; `None` for an engine without one.
    pub boost_solenoid: Option<Pin>,
    /// The manifold-pressure input (`[plant] map_input`, format F2): the HSI pin of a frequency
    /// MAP sensor the plant drives from its manifold pressure, through the strategy's own
    /// transfer (role `map.curve`); `None` for a module that reads no MAP from the plant.
    pub map: Option<MapInput>,
    /// The thermactor air pair (`signal.am1`, `signal.am2`): an LSO, BIDI or port-out bit each;
    /// `None` for a strategy that names neither (no thermactor air).
    pub am1: Option<Pin>,
    pub am2: Option<Pin>,
    /// `[plant] injector_cylinders`: the cylinders each injector signal feeds, in `inj_hso`
    /// order; `None` without the key (one each).
    pub inj_cylinders: Option<Vec<u8>>,
    /// `[plant] isc_flow`: the idle-air valve's flow against its duty, as (duty, share of the
    /// full-open flow) pairs with the duty rising; `None` without the key (flow in proportion
    /// to the duty).
    pub isc_flow: Option<Vec<(f64, f64)>>,
    /// The HSI pin of `signal.cid` when `[plant] driven_hsi` names it: the plant then drives
    /// the camshaft signal there; `None` otherwise.
    pub cid_hsi: Option<u8>,
    pub pips_per_rev: u8,
    pub inputs: PlantInputs,
    /// `[plant.transmission]`: the module's side of an automatic's sensors.
    pub transmission: TransmissionInputs,
    pub ignition: IgnitionProfile,
    pub maf: PlantCurve,
    pub thermistor: PlantCurve,
    /// The injectors' dead time against battery voltage (role `injectors.dead_time`); `None`
    /// for a module whose dead-time curve is not traced (RUTH): the plant then takes none.
    pub dead_time: Option<PlantCurve>,
}

/// `[plant.transmission]` (automatics T4): the module's input networks an automatic's sensors
/// sit on. The pins are the signals named after the transmission file's roles (`range`, `tft`,
/// `oss`, `tss`, and each solenoid's role); these are the numbers between.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransmissionInputs {
    /// The pull-up (ohm) above the range sensor's resistor ladder, to `reference_volts`.
    pub range_pull_up_ohm: Option<f64>,
    /// The pull-up (ohm) above the fluid temperature thermistor, and a resistor (ohm) from its
    /// pin to signal return, in parallel with it (`tft_pull_down`; none without the key).
    pub tft_pull_up_ohm: Option<f64>,
    pub tft_pull_down_ohm: Option<f64>,
    /// The networks' reference, V; 5 without the key.
    pub reference_volts: Option<f64>,
    /// A pressure-control solenoid's sense feedback (`pressure_sense_gain`,
    /// `pressure_amps_per_count`): the module reads the solenoid's low side through a divider
    /// of this gain, the solenoid carrying this current per count of its command. With both,
    /// the plant drives the signal `<role>_monitor` of the transmission's variable-force solenoid
    /// at gain x (battery - command x amps x the solenoid's resistance).
    pub pressure_sense_gain: Option<f64>,
    pub pressure_amps_per_count: Option<f64>,
    /// The signals that run through the gearbox's own connector (`connector`), by name: what the
    /// plant opens while that connector is unplugged ([`crate::trans_connector`]). Without the
    /// key, the signals named by the gearbox roles.
    pub connector: Option<Vec<String>>,
}

impl TransmissionInputs {
    /// The reference the networks are pulled up to, V.
    pub fn vref(&self) -> f64 {
        self.reference_volts.unwrap_or(5.0)
    }

    /// The counts `input` reads for `volts` at the pin (the converter's 5 V full scale: 10 bits,
    /// a converter word 10 bits times 64).
    pub fn volts_counts(volts: f64, input: AnalogIn) -> u16 {
        let ten = (volts / 5.0 * 1023.0).round().clamp(0.0, 1023.0) as u16;
        match input {
            AnalogIn::Ad(_) => ten,
            AnalogIn::Ext(_) => ten * 64,
        }
    }

    /// A sensor of `ohms` with the optional resistor `pull_down` from its pin to return in
    /// parallel.
    pub fn with_pull_down(ohms: f64, pull_down: Option<f64>) -> f64 {
        match pull_down {
            Some(d) if d > 0.0 && ohms.is_finite() => ohms * d / (ohms + d),
            Some(d) if d > 0.0 => d,
            _ => ohms,
        }
    }

    /// [`TransmissionInputs::divider_counts`] with the networks pulled up to `reference_volts`
    /// against the converter's 5 V full scale.
    pub fn divider_counts_at(&self, ohms: f64, pull_up: f64, input: AnalogIn) -> u16 {
        let full = Self::divider_counts(ohms, pull_up, input);
        let scale = self.vref() / 5.0;
        if scale == 1.0 {
            return full;
        }
        let max = f64::from(input.max_counts());
        (f64::from(full) * scale).round().clamp(0.0, max) as u16
    }

    /// The counts `input` reads for a sensor of `ohms` under `pull_up` ohms: the divider's
    /// share of the converter's full scale (an A/D channel's 10 bits; a converter word is 10 bits
    /// times 64).
    pub fn divider_counts(ohms: f64, pull_up: f64, input: AnalogIn) -> u16 {
        let share = if ohms.is_finite() && ohms >= 0.0 && pull_up > 0.0 { ohms / (ohms + pull_up) } else { 1.0 };
        let ten = (share * 1023.0).round().clamp(0.0, 1023.0) as u16;
        match input {
            AnalogIn::Ad(_) => ten,
            AnalogIn::Ext(_) => ten * 64,
        }
    }
}

/// A frequency MAP sensor the plant drives (`[plant] map_input`): its HSI pin and the
/// strategy's frequency-to-pressure curve (role `map.curve`).
#[derive(Clone, Debug, PartialEq)]
pub struct MapInput {
    pub hsi: u8,
    pub curve: PlantCurve,
}

impl MapInput {
    /// The half period, in machine states at `sps`, of the square wave the strategy's curve reads
    /// back as `kpa` absolute: the curve inverted between its pairs (Y rises with X), held at its
    /// ends (the lowest frequency of its top, the highest of its floor); 0 (no wave) at none.
    pub fn half_period(&self, kpa: f64, sps: f64) -> u64 {
        let c = &self.curve;
        // In the curve's own units: Y (raw) for the pressure, X (raw) for the frequency.
        let x = |raw: u16| c.x(raw) * c.x_scale;
        let y = |raw: u16| c.y(raw) * c.y_scale;
        let want = kpa * 1e3 / c.y_si_factor;
        let mut hz = None;
        for w in c.raw.windows(2) {
            let ((x0, y0), (x1, y1)) = ((x(w[0].0), y(w[0].1)), (x(w[1].0), y(w[1].1)));
            if y0 > y1 && want <= y0 && want >= y1 {
                hz = Some(x1 + (want - y1) * (x0 - x1) / (y0 - y1));
                break;
            }
        }
        let hz = hz.unwrap_or_else(|| {
            // Above the top: the top's lowest frequency; below the floor: the floor's highest.
            let (top, floor) = c.raw.iter().map(|p| y(p.1)).fold((f64::MIN, f64::MAX), |(a, b), v| (a.max(v), b.min(v)));
            let xs_at = |v: f64| c.raw.iter().filter(move |p| y(p.1) == v).map(|p| x(p.0));
            if want >= top { xs_at(top).fold(f64::MAX, f64::min) } else { xs_at(floor).fold(f64::MIN, f64::max) }
        });
        if hz <= 0.0 { 0 } else { (sps / (2.0 * hz)).round() as u64 }
    }

}

impl EngineProfile {
    /// The idle-air valve's flow at `duty`, as a share of its full-open flow: `[plant] isc_flow`
    /// interpolated (held at its ends), or the duty itself without the key.
    pub fn isc_flow_share(&self, duty: f64) -> f64 {
        let Some(c) = &self.isc_flow else { return duty };
        let (first, last) = (c[0], c[c.len() - 1]);
        if duty <= first.0 {
            return first.1;
        }
        for w in c.windows(2) {
            let ((d0, f0), (d1, f1)) = (w[0], w[1]);
            if duty <= d1 {
                return f0 + (duty - d0) * (f1 - f0) / (d1 - d0);
            }
        }
        last.1
    }

    /// Where the ignition and injectors are wired.
    pub fn io_map(&self) -> IoMap {
        IoMap::from_profile(self)
    }

    /// A/D counts that the strategy's thermistor function reads back as `temp_f`, clamped to the
    /// curve's ends. The function reads floor(counts / x_scale): aim at the middle of that bin.
    pub fn thermistor_counts(&self, temp_f: f64) -> u16 {
        let c = &self.thermistor;
        let y = temp_f / c.y_scale;
        for w in c.raw.windows(2) {
            let ((x0, y0), (x1, y1)) = ((c.x(w[0].0), c.y(w[0].1)), (c.x(w[1].0), c.y(w[1].1)));
            if y1 > y0 && y >= y0 && y <= y1 {
                let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
                return (x * c.x_scale + c.x_scale / 2.0).round().clamp(0.0, 1023.0) as u16;
            }
        }
        let n = c.raw.len();
        if y < c.y(c.raw[1].1) {
            (c.x(c.raw[1].0) * c.x_scale) as u16
        } else {
            (c.x(c.raw[n - 2].0) * c.x_scale) as u16
        }
    }

    /// A/D counts that the strategy's MAF function reads back as `units` (stored airflow units),
    /// with VCAL at its resting counts. Below the curve (no flow) this is the sensor's zero-flow
    /// output, `[plant.inputs] maf_zero_flow_counts` (117 counts, 0.57 V, without the key);
    /// above it, 977. Those two are the plant sensor's, not the strategy's.
    pub fn maf_counts(&self, units: f64) -> u16 {
        let c = &self.maf;
        let per_count = match (self.inputs.maf_vcal_ratio, self.inputs.vcal_counts) {
            (Some(r), Some(v)) => r / v as f64,
            _ => 1.0,
        };
        let max = self.ad.maf.max_counts();
        for w in c.raw.windows(2) {
            let ((x0, y0), (x1, y1)) = ((c.x(w[0].0), c.y(w[0].1)), (c.x(w[1].0), c.y(w[1].1)));
            if y0 > y1 && units <= y0 && units >= y1 {
                let x = x1 + (units - y1) * (x0 - x1) / (y0 - y1);
                return (x / per_count).round().clamp(0.0, f64::from(max)) as u16;
            }
        }
        let floor = c.raw.last().map_or(0.0, |p| c.y(p.1));
        if units < floor {
            self.inputs.maf_zero_flow_counts
        } else {
            // Above the curve: its top X, as the sensor saturates (977 counts on the 8061's
            // 1023-count scale before EEC-V; the curve's own top on a converter channel).
            match self.ad.maf {
                AnalogIn::Ad(_) => 977,
                AnalogIn::Ext(_) => c.raw.first().map_or(max, |p| (c.x(p.0) / per_count).round().clamp(0.0, f64::from(max)) as u16),
            }
        }
    }

    /// Injector dead time at `vbat` volts, seconds.
    pub fn injector_dead_time(&self, vbat: f64) -> f64 {
        let Some(c) = &self.dead_time else { return 0.0 };
        let top = match c.width {
            Width::Byte => 255.0,
            Width::Word => 65535.0,
        };
        let per_count = c.y_scale * c.y_si_factor;
        let x = (vbat / c.x_scale).clamp(0.0, top);
        for w in c.raw.windows(2) {
            let ((x0, y0), (x1, y1)) = ((c.x(w[0].0), c.y(w[0].1)), (c.x(w[1].0), c.y(w[1].1)));
            if x <= x0 && x >= x1 {
                return (y1 + (x - x1) * (y0 - y1) / (x0 - x1)) * per_count;
            }
        }
        c.raw.last().map_or(0.0, |p| c.y(p.1)) * per_count
    }
}

/// The ignition-switch phase roles (`ignition-switch.md` §3.2) and the entry kind each takes,
/// every one required with the `phase` capability. The closed-loop tests are not roles: they are
/// `[phase] chain`, in the strategy's own order.
pub const PHASE_ROLES: [(&str, &str); 24] = [
    ("cranking", "ram"),
    ("underspeed", "ram"),
    ("rpmx4", "ram"),
    ("putmr", "ram"),
    ("tslpip", "ram"),
    ("pump_timeout", "scalar"),
    ("pump", "ram"),
    ("vpiptm", "scalar"),
    ("apt", "ram"),
    ("wot", "ram"),
    ("atmr1", "ram"),
    ("atmr2", "ram"),
    ("tcstrt", "ram"),
    ("olflg", "ram"),
    ("wrmego", "ram"),
    ("cthigh", "scalar"),
    ("ctlow", "scalar"),
    ("cl_timers", "scalar"),
    ("fn018", "function"),
    ("startup_table", "table"),
    ("iscflg", "ram"),
    ("fmem", "ram"),
    ("warm_up", "ram"),
    ("kam_error", "ram"),
];

/// The phase roles a strategy may lack (`ledger-format.md` §4.17, EDIS E4 S10): `clflg`, a
/// closed-loop flag (without it closed loop is the open-loop flag clear), and `egosss` with
/// `egocl1`, the EGO switch count the warm-up latch needs and its limit (the two together or
/// neither). RUTH R4 adds three a strategy may not have: `tkyon2` (a power-up delay; without it
/// there is no power-up phase), `chkair` (a thermactor air flag; without it the warm-up checklist
/// has no air item) and `ectcnt` (read by nothing but the profile).
pub const PHASE_OPTIONAL_ROLES: [(&str, &str); 6] = [("clflg", "ram"), ("egosss", "ram"), ("egocl1", "scalar"), ("tkyon2", "scalar"), ("chkair", "ram"), ("ectcnt", "ram")];

/// The tests a `[phase] predicates` item may state (EEC-V V4b: what the phase reader asks of the
/// strategy's RAM, as data): self-test (`koeo`, `koer`), no PIP yet (`no_pip`), the engine
/// stalling (`stalling`), the throttle region (`closed_throttle`, `wide_open`; part throttle
/// otherwise), and the strategy's own after-start state (`after_start`, optional: without an item
/// the reader takes after-start from the shape of `startup_table`). Several items with one name
/// hold when any does; a name with none never holds.
pub const PHASE_PREDICATES: [&str; 7] = ["koeo", "koer", "no_pip", "stalling", "closed_throttle", "wide_open", "after_start"];

/// The open-loop reasons a `[phase] chain` item may give (`ledger-format.md` §4.17).
/// `other` is for a test whose role is none of the rest.
pub const CHAIN_REASONS: [&str; 11] = ["low_load", "throttle", "warm_up", "pips", "air", "limiter", "lugging", "closed_throttle", "economy", "high_load", "other"];

/// The comparisons a `[phase] chain` item may make (`a cmp b`, the condition that keeps the loop
/// closed).
pub const CHAIN_CMPS: [&str; 6] = ["eq", "ne", "lt", "le", "gt", "ge"];

/// One side of a chain compare: an entry (`ram.*` or `scalar.*`) or an integer.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainOperand {
    Entry(String),
    Int(i64),
}

/// When a chain item is tested: while its guard bit (`ram.*`) is set, or while it is clear.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainGuard {
    When(String),
    Unless(String),
}

/// What a chain item tests: a bit set (`need`) or clear (`clear`), or `a cmp b`.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainSpecTest {
    Need(String),
    Clear(String),
    Cmp { a: ChainOperand, cmp: &'static str, b: ChainOperand },
}

/// One `[phase] chain` item, as written: the reason the loop opens when it fails, its guard and
/// its test. Entries are named (`ram.qclol`), and `PhaseProfile::from_ledger` resolves them.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainSpec {
    pub reason: &'static str,
    pub guard: Option<ChainGuard>,
    pub test: ChainSpecTest,
}

/// `[phase]`: each role and the entry (`<kind>.<id>`) that plays it, the required roles in
/// [`PHASE_ROLES`] order, then the optional ones present in [`PHASE_OPTIONAL_ROLES`] order, and
/// the closed-loop chain in the strategy's own test order.
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseMap {
    pub roles: Vec<(&'static str, String)>,
    pub chain: Vec<ChainSpec>,
    /// `[phase] predicates`, each with its test name in `reason` ([`PHASE_PREDICATES`]).
    pub predicates: Vec<ChainSpec>,
}

impl PhaseMap {
    pub fn get(&self, role: &str) -> Option<&str> {
        self.roles.iter().find(|(r, _)| *r == role).map(|(_, t)| t.as_str())
    }
}

/// UI pin names (`display` of the first signal on each pin).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PinNames {
    pub ad: [Option<String>; 16],
    pub hsi: [Option<String>; 8],
    pub hso: [Option<String>; 16],
    pub lso: [Option<String>; 8],
    pub bidi: [Option<String>; 8],
    /// DUCE duty-cycle channels 0-7 (`dco:N`).
    pub dco: [Option<String>; 8],
}

/// The CART rates (HWREF Table 16-4), the only values a `[dcl]` rate may take.
pub const DCL_RATES: [u32; 4] = [2400, 4800, 9600, 19200];

/// A PID from `[dcl.pids]` (§4.19): its name and, where the research has them, its unit and
/// scale.
#[derive(Clone, Debug, PartialEq)]
pub struct DclPid {
    pub pid: u8,
    pub name: String,
    pub label: Label,
    /// The unit of the decoded value (a [`crate::defs::unit_si`] spelling).
    pub unit: Option<String>,
    /// value = sent (sign-extended per `signed`) × scale + offset.
    pub scale: Option<f64>,
    pub offset: f64,
    /// The label of the unit and scale.
    pub scale_label: Option<Label>,
    /// The width of the two's complement the sent value holds: 8 (a signed byte sent
    /// zero-extended) or 12 (a signed word's low 12 bits); `None` = unsigned.
    pub signed: Option<u8>,
    /// Bit names of a bitmap PID: (bit, name).
    pub bits: Vec<(u8, String)>,
}

impl DclPid {
    /// The value PID `raw` (12 bits as sent) decodes to: `None` without a scale.
    pub fn value(&self, raw: u16) -> Option<f64> {
        let scale = self.scale?;
        let v = match self.signed {
            Some(w) => {
                let m = (1i32 << w) - 1;
                let x = raw as i32 & m;
                if x >> (w - 1) & 1 == 1 {
                    x - (1 << w)
                } else {
                    x
                }
            }
            None => raw as i32,
        };
        Some(v as f64 * scale + self.offset)
    }
}

/// The self-test input line (`sti`, §4.19): the pin or A/D channel the strategy reads as a
/// self-test request (the self-test connector's STI), the one command 25 stands in for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DclSti {
    /// An HSI pin; `active_low`: the pin low requests the self-test (open = high).
    Hsi { pin: u8, active_low: bool },
    /// An A/D channel: below `request_below` counts it requests the self-test; `open` is the
    /// level the session applies for an open line. `result` is the RAM word the strategy reads.
    Ad { channel: u8, result: u16, request_below: u16, open: u16 },
}

/// The self-test step machinery (§4.19): the step index byte, the KOEO and KOER step tables
/// (words, indexed by the step) and the code-output routine both run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DclSteps {
    pub index: u16,
    pub koeo: u16,
    pub koer: u16,
    pub code_output: u16,
}

/// What a command's reply carries in its data slots (`[dcl.commands]`, §4.19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DclReply {
    /// Status bytes only (frames 4-B).
    Status,
    /// Trouble codes (the code list of commands 25/26).
    Codes,
    /// PID values (command 21).
    PidValues,
    /// Bytes from the DMR base (command 22).
    DmrBytes,
    /// PID and DMR values (command 27).
    Mixed,
    /// Map entries (commands 23/24).
    Map,
    /// No reply in that block (commands 80, 81).
    None,
}

impl DclReply {
    pub const ALL: [(&'static str, DclReply); 7] = [
        ("status", DclReply::Status),
        ("codes", DclReply::Codes),
        ("pid_values", DclReply::PidValues),
        ("dmr_bytes", DclReply::DmrBytes),
        ("mixed", DclReply::Mixed),
        ("map", DclReply::Map),
        ("none", DclReply::None),
    ];

    pub fn name(self) -> &'static str {
        DclReply::ALL.iter().find(|(_, r)| *r == self).map(|(n, _)| *n).expect("listed")
    }
}

/// One command of `[dcl.commands]` (§4.19).
#[derive(Clone, Debug, PartialEq)]
pub struct DclCommandInfo {
    pub code: u8,
    pub meaning: String,
    pub args: Option<String>,
    pub reply: DclReply,
    pub label: Label,
}

/// One bit of the DCL error word (`[dcl.error_bits]`, §4.19).
#[derive(Clone, Debug, PartialEq)]
pub struct DclErrorBit {
    pub bit: u8,
    pub name: String,
    pub label: Label,
}

/// What the module does once command 25 stops after its self-test started (`koeo_release`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DclRelease {
    /// It re-initialises (the CART back in UART mode) and blocks that self-test until a power-on.
    Restart,
    /// It keeps the link.
    None,
}

/// One entry of a strategy's PID table, read from the ROM (3 bytes per PID from PID 1: RAM
/// address low, high, flags; flag bit 7 = word, bits 0-3 = right shift; research §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PidEntry {
    /// Where the entry is in the ROM.
    pub at: u16,
    /// The RAM address the value comes from; 0 = none (the strategy sends 0).
    pub addr: u16,
    pub word: bool,
    pub shift: u8,
}

/// The self-test list in RAM (`koeo_list`, `koeo_end`, `koeo_width`, §4.19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DclList {
    /// The first entry.
    pub at: u16,
    /// The end the strategy's sending loop bounds the list with (exclusive).
    pub end: u16,
    pub width: Width,
}

/// The DCL link profile (`[dcl]`, §4.19): what the session's `dcl_*` commands need to talk to the
/// strategy over its CART.
#[derive(Clone, Debug, PartialEq)]
pub struct DclProfile {
    /// The CART page (0x0900 for every 8061 image in the corpus).
    pub page: u16,
    /// The rate of the UART phase (Echo Module ID, Go CART); `None` when the ledger gives none (a
    /// strategy that starts in CART mode has no UART phase). Reference: the client sends the UART
    /// phase at 2400 baud.
    pub uart_baud: Option<u32>,
    /// The rate Go CART selects.
    pub cart_baud: u32,
    /// The CCR value Go CART writes. Reference: the strategy writes it (the session sends the
    /// fixed Go CART message), and the CART holds other values once the frames run.
    pub go_cart_ccr: u8,
    /// PIDs per frame row the strategy stores with command 41.
    pub row_limit: usize,
    pub command_table: u16,
    pub status_table: u16,
    pub pid_table: u16,
    /// Rates at which a code read (command 26) has a run behind it; empty when UNKNOWN.
    pub faults: Vec<u32>,
    /// Rates at which KOEO over DCL (command 25) has a run behind it; empty when UNKNOWN.
    pub koeo: Vec<u32>,
    /// Where the self-test list is in RAM, its end and its width.
    pub koeo_list: Option<DclList>,
    pub pids: Vec<DclPid>,
    /// Rates at which KOER over DCL (command 25 with the engine running) has a run behind it.
    /// Reference: the session runs KOER at any rate (the handlers read no rate).
    pub koer: Vec<u32>,
    /// What the module does once command 25 stops after the self-test started.
    pub koeo_release: Option<DclRelease>,
    /// The command whose traced meaning is the stored-code clear (`clear`, naming a
    /// `[dcl.commands]` entry); a scan tool's Clear is refused without it.
    pub clear: Option<u8>,
    /// The self-test input line and its label.
    pub sti: Option<(DclSti, Label)>,
    /// The self-test flags byte (bit 3 KOER blocked, 4 KOEO blocked, 5 KOER running, 6 KOEO
    /// running) and the engine flags byte (bit 7 stopped, bit 2 below the KOER speed).
    pub test_flags: Option<u16>,
    pub engine_flags: Option<u16>,
    pub steps: Option<DclSteps>,
    /// Entries in the PID table.
    pub pid_count: Option<u16>,
    /// Error-word bits whose any set bit locks RAM execution (commands 43/45), and the bit that
    /// turns the command-46 overrides off.
    pub exec_lock_mask: Option<u16>,
    pub override_gate_bit: Option<u8>,
    /// How a link paused by command 80 comes back: "power-on" and/or "sti".
    pub pause: Vec<String>,
    pub commands: Vec<DclCommandInfo>,
    pub error_bits: Vec<DclErrorBit>,
}

/// Entries in the DCL command table. FACT (research §7, `runs/cmdtable.txt`): 17 in every
/// handshake image.
pub const DCL_COMMANDS: u16 = 17;

impl DclProfile {
    /// The name `[dcl.pids]` gives PID `pid`.
    pub fn pid(&self, pid: u8) -> Option<&DclPid> {
        self.pids.iter().find(|p| p.pid == pid)
    }

    /// What `[dcl.commands]` says of command `code`.
    pub fn command(&self, code: u8) -> Option<&DclCommandInfo> {
        self.commands.iter().find(|c| c.code == code)
    }

    /// Whether error word `w` locks RAM execution: any bit of `exec_lock_mask` set (X1L
    /// `6e50-6e8a`, ZA0 `8c64-8c6d`). `None` without the mask.
    pub fn exec_locked(&self, w: u16) -> Option<bool> {
        self.exec_lock_mask.map(|m| w & m != 0)
    }

    /// Whether error word `w` turns the command-46 overrides off (`override_gate_bit` set).
    pub fn overrides_gated(&self, w: u16) -> Option<bool> {
        self.override_gate_bit.map(|b| w >> b & 1 == 1)
    }

    /// PID `pid`'s entry of the strategy's PID table, read from `bus` (bytewise: entries start at
    /// odd addresses). `None` for PID 0, which the strategies skip.
    pub fn pid_entry(&self, bus: &Bus, pid: u8) -> Option<PidEntry> {
        if pid == 0 {
            return None;
        }
        let at = self.pid_table.wrapping_add(3 * (pid as u16 - 1));
        let addr = bus.peek8(at) as u16 | (bus.peek8(at.wrapping_add(1)) as u16) << 8;
        let flags = bus.peek8(at.wrapping_add(2));
        Some(PidEntry { at, addr, word: flags & 0x80 != 0, shift: flags & 0x0F })
    }

    /// The handler of command `code` in the strategy's command table (3 bytes per entry: code,
    /// handler low, high), read from `bus`; `None` when the table has no such code.
    pub fn command_handler(&self, bus: &Bus, code: u8) -> Option<u16> {
        (0..DCL_COMMANDS).map(|i| self.command_table.wrapping_add(3 * i)).find(|&e| bus.peek8(e) == code).map(|e| bus.peek8(e.wrapping_add(1)) as u16 | (bus.peek8(e.wrapping_add(2)) as u16) << 8)
    }

    /// The RAM address the status byte of frame `frame` (0-F) is sent from, from the strategy's
    /// status table; `None` for a zero entry (frames 0-3 and C-F, which carry no status byte).
    pub fn status_source(&self, bus: &Bus, frame: u8) -> Option<u16> {
        let e = self.status_table.wrapping_add(2 * (frame as u16 & 0xF));
        Some(bus.peek8(e) as u16 | (bus.peek8(e.wrapping_add(1)) as u16) << 8).filter(|&a| a != 0)
    }
}

/// What a ledger lets the emulator do. Each `Option` is `Some` exactly when its capability is
/// declared; the default declares none.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Profile {
    /// File order.
    pub capabilities: Vec<Capability>,
    pub key_cycle: Option<KeyCycleProfile>,
    pub self_test: Option<SelfTestProfile>,
    pub dashboard: Option<DashboardProfile>,
    pub bench: Option<BenchProfile>,
    pub engine: Option<EngineProfile>,
    pub phase: Option<PhaseMap>,
    pub labels: Option<PinNames>,
    pub dcl: Option<DclProfile>,
    /// The immobiliser and its route (`Capability::Pats`).
    pub pats: Option<PatsProfile>,
    /// The stored codes in RAM (`Capability::Obd`, EEC-V V4f).
    pub obd: Option<StoredCodes>,
    /// The fault lamp's pin (`self_test.mil`), with `Capability::SelfTest` or `Capability::Obd`:
    /// any output the module drives (RUTH's is a device bit). The STO strategies' LSO lamp is
    /// also [`SelfTestProfile::mil_bit`].
    pub mil: Option<Pin>,
    /// What a scan tool may ask on the bus (`Capability::Scan`).
    pub scan: Option<ScanProfile>,
    /// The code table and its RAM wherever the ledger names both, with or without a capability:
    /// the codes the strategy can store.
    pub code_table: Option<StoredCodes>,
    /// The self-test started and read by requests on the bus (`[self_test.link]`, R10): a scan
    /// tool's KOEO and KOER on a strategy with no STI or STO pin.
    pub self_test_link: Option<SelfTestLink>,
    /// The strategy's desired idle speed (`[readings] idle_rpm`, an rpm number), with or without
    /// the dashboard capability (RUTH R13): what a routine's idle checks hold the engine to.
    pub idle_rpm: Option<RamEntry>,
    /// What the strategy learns of an automatic's ratios (`[readings] gear_ratios` and the rest),
    /// with or without the dashboard capability.
    pub ratio_learning: Option<RatioLearning>,
    /// The switches the engine-running self-test wants worked on and off while it runs
    /// (`[self_test] koer_switches`), each one `[plant.inputs] switches` maps to an input; empty
    /// for a strategy whose test asks for none.
    pub koer_switches: Vec<DriverControl>,
}


/// `[checksum]` (§4.25): the word a save sets so the image's own checksum holds, traced in the
/// ROM (the sum covers it, and no code reads it for another purpose).
#[derive(Clone, Debug, PartialEq)]
pub struct ChecksumFix {
    pub at: Addr,
    pub label: Label,
    pub src: String,
}
/// Where a strategy's code descriptions come from (`[codes]`, §4.23): its families in look-up
/// order and its own entries (an entry with no text: no description applies).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeRefs {
    pub families: Vec<String>,
    /// The `families` field's label: INFERENCE when the families are another line's words (each
    /// family description then reads as INFERENCE for this strategy, whatever its file says).
    pub families_label: Option<crate::defs::Label>,
    pub own: Vec<(String, Option<crate::codes::CodeText>)>,
}

/// A self-test on the bus (`[self_test.link]`, §4.14): the physical requests that start the
/// engine-off and engine-running tests, and the one that reads the results. The node they go to
/// is the module's own, read from its answers.
#[derive(Clone, Debug, PartialEq)]
pub struct SelfTestLink {
    pub koeo: Vec<u8>,
    pub koer: Vec<u8>,
    pub results: Vec<u8>,
    /// The last byte of the module's answer to a start when the test started; any other last
    /// byte of a negative answer (0x7F) is a refusal.
    pub started: u8,
    /// How long after the start the results may take, seconds.
    pub deadline_s: f64,
    /// The `[self_test.link]` line, for checks against `[scan]`.
    pub line: usize,
}

/// What a scan tool may ask on the machine's bus (`[scan]`, §4.20; scan-tool plan SC3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanProfile {
    pub protocol: ScanProtocol,
    /// The PID file the answers are read with: `definitions/obd/<pid_file>.toml`.
    pub pid_file: String,
    /// The functional modes the strategy answers, each with its run.
    pub modes: Vec<u8>,
    /// The physical modes (asked of the module's own node), each with its run.
    pub physical: Vec<u8>,
}

/// The request and answer framing a scan tool uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanProtocol {
    /// SAE J1979 on J1850 PWM: functional requests to 0x6A, answers on 0x6B.
    J1979Pwm,
}

/// Where a strategy keeps its stored trouble codes (`Capability::Obd`, EEC-V V4f): its code
/// table (a calibration array, one code per entry), the RAM that marks which entries are stored,
/// how that RAM is laid out and how a table entry reads as a code
/// (research/05-hardware-io/boards/eec-v/stored-codes-v4r.md).
#[derive(Clone, Debug, PartialEq)]
pub struct StoredCodes {
    pub table: ScalarEntry,
    pub ram: RamEntry,
    pub layout: StoredLayout,
    pub format: CodeFormat,
    /// The entries that can be stored, from the first (`stored_count`; the whole table unless
    /// given: NGIC9's last 37 entries are self-test results only).
    pub entries: usize,
}

/// How the stored-code RAM marks an entry of the code table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredLayout {
    /// One bit per entry, entry `n` at bit `n % 8` of byte `n / 8` (GUFB's KAM bytes).
    Bits,
    /// One record of `bytes` bytes per entry, in table order; the entry is stored when its first
    /// byte has a bit of `mask` set (FTE1 and CBR2: 2 bytes, 0x20; NGIC9A5: 2 bytes, 0x02).
    Records { bytes: u8, mask: u8 },
}

/// How a code-table entry reads as a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeFormat {
    /// A byte, the code in decimal (EEC-IV: 81 is code 81).
    Decimal,
    /// A word, an OBD-II code: bits 15-14 the letter (P, C, B, U), then four hex digits of which
    /// the first is two bits (0x0117 = P0117, 0x9602 = B1602).
    Obd2,
    /// BCD, a byte or a word as the table is, its hex digits read as the decimal code (EEC-IV
    /// codes: A9L keeps the byte 0x51 for code 51, ANY1, VET1, T4J1 and ANTI the word 0x0112 for
    /// code 112). A digit above 9 is not a code.
    Bcd,
}

impl CodeFormat {
    pub fn name(self) -> &'static str {
        match self {
            CodeFormat::Decimal => "decimal",
            CodeFormat::Obd2 => "obd2",
            CodeFormat::Bcd => "bcd",
        }
    }

    /// The code an entry holds, `None` for an empty one (0, or all ones).
    pub fn code(self, v: u16) -> Option<String> {
        match self {
            CodeFormat::Decimal if v == 0 || v == 0xFF => None,
            CodeFormat::Decimal => Some(v.to_string()),
            CodeFormat::Obd2 if v == 0 || v == 0xFFFF => None,
            CodeFormat::Bcd if v == 0 || (0..4).any(|i| v >> (4 * i) & 0xF > 9) => None,
            CodeFormat::Bcd => Some(format!("{v:X}")),
            CodeFormat::Obd2 => Some(format!("{}{}{:03X}", ['P', 'C', 'B', 'U'][(v >> 14) as usize], (v >> 12) & 3, v & 0x0FFF)),
        }
    }
}

/// One stored code: its entry in the code table and the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCode {
    pub index: usize,
    pub code: String,
}

impl StoredCodes {
    /// The entry width: the table's (a decimal table is bytes, an OBD-II one words; BCD either).
    fn entry_width(&self) -> u16 {
        if self.table.width == Some(Width::Word) { 2 } else { 1 }
    }

    /// The codes stored now: each entry of the table its RAM marks, in table order, read from
    /// the image (the table) and RAM (the marks).
    /// The parser keeps the table and the RAM inside the 64 KB space (`entries` x the entry width
    /// past the table's address, the bits or records past the RAM's), so no offset wraps.
    pub fn read(&self, cpu: &Cpu) -> Vec<StoredCode> {
        self.entries_where(cpu, true)
    }

    /// Every code the table holds (each entry that is a code, stored or not): the codes the
    /// strategy can store.
    pub fn table_codes(&self, cpu: &Cpu) -> Vec<StoredCode> {
        self.entries_where(cpu, false)
    }

    fn entries_where(&self, cpu: &Cpu, only_marked: bool) -> Vec<StoredCode> {
        let (Some(at), RamLoc::Value { addr: ram, .. }) = (self.table.at(), &self.ram.loc) else { return Vec::new() };
        let w = u32::from(self.entry_width());
        let n = self.entries.min(self.table.count);
        let near = |base: u16, off: u32| u16::try_from(u32::from(base) + off).ok();
        let entry = |i: usize| -> Option<u16> {
            let a = near(at.addr, i as u32 * w)?;
            let a = crate::addr::Addr { bank: at.bank, addr: a };
            Some(if w == 1 { u16::from(cpu.bus.rom_at(a)) } else { u16::from_le_bytes([cpu.bus.rom_at(a), cpu.bus.rom_at(a.offset(1))]) })
        };
        let marked = |i: usize| match self.layout {
            StoredLayout::Bits => near(*ram, i as u32 / 8).is_some_and(|a| cpu.bus.peek8(a) >> (i % 8) & 1 == 1),
            StoredLayout::Records { bytes, mask } => near(*ram, i as u32 * u32::from(bytes)).is_some_and(|a| cpu.bus.peek8(a) & mask != 0),
        };
        (0..n).filter(|&i| !only_marked || marked(i)).filter_map(|i| entry(i).and_then(|v| self.format.code(v)).map(|code| StoredCode { index: i, code })).collect()
    }
}

/// `[profile.pats]`: how the strategy immobilises and which route stands in for a valid key
/// (eec-v.md §3.7).
#[derive(Clone, Debug, PartialEq)]
pub struct PatsProfile {
    pub route: PatsRoute,
    /// The strategy's own immobilised flag; none for a variant with PATS switched off.
    pub immobilised: Option<RamEntry>,
    /// Route `switch`: the calibration byte and the value that turns PATS off. A `module` ledger
    /// may give it too, for a session that chooses the PATS-delete tune.
    pub off: Option<PatsOff>,
    /// Route `module`: the query the strategy sends and what the PATS module answers.
    pub module: Option<PatsModule>,
}

/// Route (d) (`[profile.pats]` route "module"): the separate PATS module on the SCP bus. The
/// strategy's own code sends the query and judges the answer; the session only puts the module on
/// the bus (`[machine.scp]`), answering for the key in the lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatsModule {
    /// The bytes the strategy's query frame starts with, as it writes them to the controller.
    pub query: Vec<u8>,
    /// The in-frame response for a valid key.
    pub ok: u8,
    /// The response for a wrong key and with no transponder; `None` is no answer.
    pub wrong: Option<u8>,
    pub none: Option<u8>,
}

impl PatsModule {
    /// The name of the module's node on the bus.
    pub const NODE: &'static str = "pats";

    /// The module as a node, answering for `key`.
    pub fn node(&self, key: crate::power::Transponder) -> crate::scp::Node {
        use crate::power::Transponder;
        let reply = match key {
            Transponder::Valid => Some(self.ok),
            Transponder::Wrong => self.wrong,
            Transponder::None => self.none,
        };
        crate::scp::Node::answering(Self::NODE, &self.query, reply)
    }
}

/// The most bytes `[profile.pats] query` may hold.
pub const MAX_PATS_QUERY: usize = 8;

/// The routes of eec-v.md §3.7 a ledger can name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatsRoute {
    /// (a) A variant with PATS switched off: nothing to do.
    Variant,
    /// (b) The "PATS OK" state held in RAM (`[machine] pats_state`).
    State,
    /// (c) A calibration or code switch.
    Switch,
    /// (d) The PATS module on the SCP bus: the unmodified strategy checks the key.
    Module,
}

impl PatsRoute {
    pub fn name(self) -> &'static str {
        match self {
            PatsRoute::Variant => "variant",
            PatsRoute::State => "state",
            PatsRoute::Switch => "switch",
            PatsRoute::Module => "module",
        }
    }

    pub fn parse(s: &str) -> Option<PatsRoute> {
        [PatsRoute::Variant, PatsRoute::State, PatsRoute::Switch, PatsRoute::Module].into_iter().find(|r| r.name() == s)
    }
}

impl Profile {
    pub fn has(&self, c: Capability) -> bool {
        self.capabilities.contains(&c)
    }
}

// ------------------------------------------------------------------- strategy description

/// The label of a catalogue fact (Form D, §14.2): the three entry labels plus CONFLICT, as the
/// research corpus and the strategy catalogue use them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactLabel {
    Fact,
    Inference,
    Unknown,
    /// The sources disagree; `v` gives each side as `A [src] | B [src]`.
    Conflict,
}

impl FactLabel {
    pub fn parse(s: &str) -> Option<FactLabel> {
        match s {
            "FACT" => Some(FactLabel::Fact),
            "INFERENCE" => Some(FactLabel::Inference),
            "UNKNOWN" => Some(FactLabel::Unknown),
            "CONFLICT" => Some(FactLabel::Conflict),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FactLabel::Fact => "FACT",
            FactLabel::Inference => "INFERENCE",
            FactLabel::Unknown => "UNKNOWN",
            FactLabel::Conflict => "CONFLICT",
        }
    }
}

/// A catalogue fact `{ v, label, src, note }` (Form D, §14.2). `v` is text as the sources give
/// it; an UNKNOWN fact has none.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub v: Option<String>,
    pub label: FactLabel,
    pub src: Option<String>,
    pub note: Option<String>,
}

/// The facts of an `[application.<id>]` (§14.3), in this order of keys.
pub const APPLICATION_FACTS: [&str; 10] = ["vehicle", "years", "market", "engine_code", "displacement", "valves", "aspiration", "transmission", "engine", "vehicle_def"];
/// The keys of `[features]` (§14.4).
pub const FEATURE_KEYS: [&str; 13] = ["processor", "banks", "checksum", "box_code", "cylinders", "ignition", "fuel_metering", "injection", "dcl", "duce", "pats", "transmission_control", "lookups"];

/// A vehicle the strategy runs in (`[application.<id>]`, §14.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Application {
    pub id: String,
    /// The members it covers, as written; `None` is every member. An extends ledger's merge
    /// gives each application of either file its own file's list (§4.21).
    pub members: Option<Vec<String>>,
    /// A short vehicle text for lists; it carries the `vehicle` fact's label.
    pub summary: String,
    pub note: Option<String>,
    /// The facts present, in file order (keys from [`APPLICATION_FACTS`]; `vehicle` always).
    pub facts: Vec<(String, Fact)>,
}

impl Application {
    pub fn fact(&self, key: &str) -> Option<&Fact> {
        self.facts.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }

    /// The engine definition id this application links to (§14.5), when it has one.
    pub fn engine(&self) -> Option<&str> {
        self.fact("engine").and_then(|f| f.v.as_deref())
    }

    /// The vehicle definition id this application links to (`vehicle_def`, §14.5): the car the
    /// engine plant drives.
    pub fn vehicle_def(&self) -> Option<&str> {
        self.fact("vehicle_def").and_then(|f| f.v.as_deref())
    }
}

/// The strategy's place on the catalogue page (`[catalogue]`, §14.6).
#[derive(Clone, Debug, PartialEq)]
pub struct Catalogue {
    /// `"EEC-IV"` or `"EEC-V"`.
    pub family: String,
    pub row: u32,
    pub section: String,
    pub strategy_name: Fact,
    pub catch_codes: Fact,
    pub emulator_support: Fact,
    pub census: Option<String>,
    pub notes: Vec<String>,
    /// Markdown lines of the per-catch-code table.
    pub per_catch: Vec<String>,
}

/// What a ledger or a group file says about the strategy and its vehicles (§14). Two readers act
/// on it: the UI's PIP pulses per revolution (`[features] cylinders`) and the engine plant, which
/// takes its engine constants from an application's `engine` link
/// ([`plant_def_for`](crate::engine::plant_def_for)).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Description {
    pub applications: Vec<Application>,
    /// `[features]` facts, file order (keys from [`FEATURE_KEYS`]).
    pub features: Vec<(String, Fact)>,
    pub catalogue: Option<Catalogue>,
}

impl Description {
    pub fn feature(&self, key: &str) -> Option<&Fact> {
        self.features.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }
}

/// An image of an EEC-V group (§14.8): no identity calibration or fingerprint until EEC-V V3.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupMember {
    pub id: String,
    pub catch: Option<String>,
    pub image: String,
    pub size: u64,
    pub sha256: String,
    pub meta: Meta,
}

/// An interim EEC-V group file (`<NAME>/group.toml`, §14.8): identity by group id, members and
/// the description. Never matched to an image and never gives a capability.
#[derive(Clone, Debug)]
pub struct StrategyGroup {
    pub source: String,
    /// How this process came to hold it.
    pub origin: Origin,
    /// `Some` for an extends file (§4.21) merged with its parent group or left an orphan.
    pub extends: Option<Extension>,
    /// `eecv-<NAME>`.
    pub group: String,
    pub strategy: String,
    pub short_name: String,
    pub identity: Meta,
    pub members: Vec<GroupMember>,
    pub sources: Vec<(String, String)>,
    pub description: Description,
    /// The parsed file (the parent's, for an extends file: see [`StrategyGroup::file`]).
    pub tree: Table,
    /// The banks whose bytes every member image found under the group's folder shares (bank,
    /// sha256 of its mapped 64 KB), for matching a new image by its code (`library::locate`,
    /// tier 2). Empty unless at least two member images were read. Not part of any response.
    pub shared_banks: Vec<(u8, [u8; 32])>,
}

impl StrategyGroup {
    /// Parses and checks a library group file ([`StrategyGroup::parse_with`] at
    /// [`Where::Library`]).
    pub fn parse(text: &str, source: &str) -> Result<StrategyGroup, Refusal> {
        StrategyGroup::parse_with(text, source, Where::Library)
    }

    /// Parses and checks a group file. `source` is the path it was read from. In a library (`at`
    /// is [`Where::Library`]) a file named `group.toml` must sit in a folder named after
    /// `[identity] strategy`; beside a ROM it need not. The origin is [`Origin::Library`] or
    /// [`Origin::Beside`] accordingly. The shared banks are left empty.
    pub fn parse_with(text: &str, source: &str, at: Where) -> Result<StrategyGroup, Refusal> {
        let what = format!("group {source}");
        let tree = parse_toml(text).map_err(|e| Refusal {
            what: what.clone(),
            problems: vec![Problem { layer: "ledger".into(), field: "file".into(), reason: format!("line {}: {}", e.line, e.msg) }],
        })?;
        if let Some((_, line)) = extends_in(&tree) {
            return Err(extends_refusal(what, line, at));
        }
        let mut w = Walker { pr: Vec::new(), tree: &tree, sources: Vec::new() };
        let out = w.group_file(source, at);
        match out {
            Some(g) if w.pr.is_empty() => Ok(g),
            _ => Err(Refusal { what, problems: w.pr }),
        }
    }
}

// ---------------------------------------------------------------------------- extends ledgers

/// The `[identity] extends` value of a parsed file, with its line, when it has one.
fn extends_in(tree: &Table) -> Option<(String, usize)> {
    let Some(Value::Table(it)) = tree.get("identity") else { return None };
    match it.get("extends") {
        Some(Value::Str(s)) => Some((s.clone(), line_of(it, "extends").unwrap_or(1))),
        _ => None,
    }
}

/// The parent an extends file names (`[identity] extends`, §4.21), or `None` when the text does
/// not parse or is not an extends file.
pub fn extends_of(text: &str) -> Option<String> {
    extends_in(&parse_toml(text).ok()?).map(|(k, _)| k)
}

/// The refusal of an extends file read as a ledger or a group file: in a library folder it
/// does not belong there; beside a ROM it is read with [`ExtendsFile::parse`].
fn extends_refusal(what: String, line: usize, at: Where) -> Refusal {
    let reason = match at {
        Where::Library => "an extends ledger lives beside its ROM",
        Where::Beside => "an extends ledger is merged with its parent, not read alone",
    };
    Refusal { what, problems: vec![Problem { layer: "ledger".into(), field: "identity.extends".into(), reason: format!("line {line}: {reason}") }] }
}

/// The parent an extends ledger was merged with (§4.21).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParentState {
    /// Merged with the parent read from this file.
    Found(String),
    /// No parent with the key was found: an orphan, with the child's members and no profile.
    Missing,
}

/// What makes a ledger or a group an extends ledger (§4.21).
#[derive(Clone, Debug)]
pub struct Extension {
    /// The parent's strategy key (`v3-…`) or EEC-V group id (`eecv-…`), as `extends` gives it.
    pub key: String,
    pub parent: ParentState,
    /// The child's own parsed file.
    pub file: Table,
}

impl Extension {
    /// `{ "key", "parent_source" }`, with `parent_source` null for an orphan (§8).
    pub fn value(&self) -> session::Value {
        use session::Value as V;
        let parent = match &self.parent {
            ParentState::Found(s) => V::Str(s.clone()),
            ParentState::Missing => V::Null,
        };
        V::Map(vec![("key".into(), V::Str(self.key.clone())), ("parent_source".into(), parent)])
    }
}

/// The members of an extends file: the §4.2 form under a strategy key, the §14.8 form under an
/// EEC-V group id.
#[derive(Clone, Debug)]
pub enum ExtendsMembers {
    Ledger(Vec<Member>),
    Group(Vec<GroupMember>),
}

impl ExtendsMembers {
    pub fn ids(&self) -> Vec<String> {
        match self {
            ExtendsMembers::Ledger(ms) => ms.iter().map(|m| m.id.clone()).collect(),
            ExtendsMembers::Group(ms) => ms.iter().map(|m| m.id.clone()).collect(),
        }
    }
}

/// An extends file (§4.21), parsed and checked on its own: one image's member entries, and what
/// else it adds, naming its parent by key. [`StrategyLedger::with_parent`] and
/// [`StrategyGroup::with_parent`] merge it with its parent; [`StrategyLedger::orphan`] and
/// [`StrategyGroup::orphan`] make a strategy of it alone when no parent is found.
#[derive(Clone, Debug)]
pub struct ExtendsFile {
    /// Where it was read from.
    pub source: String,
    /// How this process came to hold it ([`Origin::Beside`] when parsed).
    pub origin: Origin,
    /// The parent's strategy key (`v3-…`) or EEC-V group id (`eecv-…`).
    pub extends: String,
    pub identity: Meta,
    pub members: ExtendsMembers,
    pub sources: Vec<(String, String)>,
    /// As written; each names only this file's members.
    pub applications: Vec<Application>,
    pub tree: Table,
}

impl ExtendsFile {
    /// Parses and checks an extends file. `source` is the path it was read from. Every
    /// `src` token names an entry of this file's own `[sources]`.
    pub fn parse(text: &str, source: &str) -> Result<ExtendsFile, Refusal> {
        let what = format!("ledger {source}");
        let tree = parse_toml(text).map_err(|e| Refusal {
            what: what.clone(),
            problems: vec![Problem { layer: "ledger".into(), field: "file".into(), reason: format!("line {}: {}", e.line, e.msg) }],
        })?;
        let mut w = Walker { pr: Vec::new(), tree: &tree, sources: Vec::new() };
        let out = w.extends_file(source);
        match out {
            Some(x) if w.pr.is_empty() => Ok(x),
            _ => Err(Refusal { what, problems: w.pr }),
        }
    }

    /// The line of `[<section>.<id>]` (or of `<id> = …` in `[<section>]`) in this file.
    fn line_in(&self, section: &str, id: &str) -> usize {
        match self.tree.get(section) {
            Some(Value::Table(t)) => line_of(t, id).unwrap_or(1),
            _ => 1,
        }
    }

    fn problem(field: impl Into<String>, line: usize, reason: impl Into<String>) -> Problem {
        Problem { layer: "ledger".into(), field: field.into(), reason: format!("line {line}: {}", reason.into()) }
    }

    /// The checks of a merge with the parent `p` (read from `p_source`, its key or group id
    /// `p_key`, `p_extends` when the parent is itself an extends ledger): the parent is the one
    /// named and extends nothing, and the files share no member id, no application id and no
    /// source token with another text.
    fn merge_problems(&self, p_key: &str, p_source: &str, p_extends: Option<&Extension>, p_ids: &[String], p_sources: &[(String, String)], p_apps: &[Application]) -> Vec<Problem> {
        let mut pr = Vec::new();
        let xline = self.line_in("identity", "extends");
        if self.extends != p_key {
            pr.push(Self::problem("identity.extends", xline, format!("extends names {}, and {p_source} is {p_key}", self.extends)));
        }
        if let Some(e) = p_extends {
            pr.push(Self::problem("identity.extends", xline, format!("extends is one level: {p_source} extends {}", e.key)));
        }
        for id in self.members.ids() {
            if p_ids.contains(&id) {
                pr.push(Self::problem(format!("members.{id}"), self.line_in("members", &id), format!("'{id}' is also a member of {p_source}")));
            }
        }
        for (k, text) in &self.sources {
            if p_sources.iter().any(|(pk, pt)| pk == k && pt != text) {
                pr.push(Self::problem(format!("sources.{k}"), self.line_in("sources", k), format!("{k} is also a source of {p_source}, with another text")));
            }
        }
        for a in &self.applications {
            if p_apps.iter().any(|pa| pa.id == a.id) {
                pr.push(Self::problem(format!("application.{}", a.id), self.line_in("application", &a.id), format!("application '{}' is also in {p_source}", a.id)));
            }
        }
        pr
    }

    /// The parent's sources, then this file's that the parent lacks.
    fn merged_sources(&self, parent: &[(String, String)]) -> Vec<(String, String)> {
        parent.iter().cloned().chain(self.sources.iter().filter(|(k, _)| !parent.iter().any(|(pk, _)| pk == k)).cloned()).collect()
    }

    /// The parent's applications, then this file's. An application with no `members` covers
    /// every member of its own file only, so it is given that list: neither file speaks for the
    /// other's images.
    fn merged_applications(&self, parent: &[Application], parent_ids: &[String]) -> Vec<Application> {
        let own = |apps: &[Application], ids: &[String]| -> Vec<Application> { apps.iter().map(|a| Application { members: Some(a.members.clone().unwrap_or_else(|| ids.to_vec())), ..a.clone() }).collect() };
        let mut out = own(parent, parent_ids);
        out.extend(own(&self.applications, &self.members.ids()));
        out
    }

    fn extension(&self, parent: ParentState) -> Extension {
        Extension { key: self.extends.clone(), parent, file: self.tree.clone() }
    }

    fn refusal(&self, problems: Vec<Problem>) -> Refusal {
        Refusal { what: format!("ledger {}", self.source), problems }
    }

    /// The refusal for a parent of the other kind: a strategy key needs a ledger, an EEC-V group
    /// id a group file.
    fn kind_refusal(&self, parent_source: &str, parent_kind: &str) -> Refusal {
        let line = self.line_in("identity", "extends");
        self.refusal(vec![Self::problem("identity.extends", line, format!("{} needs a {}, and {parent_source} is a {parent_kind}", self.extends, if parent_kind == "ledger" { "group file" } else { "ledger" }))])
    }
}

impl StrategyLedger {
    /// `child` merged with its parent ledger (§4.21): identity, signature, definition,
    /// profile, features and catalogue from `parent`; the child's members first, then the
    /// parent's; sources and applications from both. The source, origin and file are the
    /// child's. Refused when `parent` is not the one `child` names, extends a ledger itself, or
    /// shares a member id, an application id or a source token with another text.
    pub fn with_parent(child: &ExtendsFile, parent: &StrategyLedger) -> Result<StrategyLedger, Refusal> {
        let ExtendsMembers::Ledger(members) = &child.members else { return Err(child.kind_refusal(&parent.source, "ledger")) };
        let parent_ids: Vec<String> = parent.members.iter().map(|m| m.id.clone()).collect();
        // An extends file may name the parent by an alias (an old group id or key, §4.21).
        let p_key = if parent.aliases.contains(&child.extends) { child.extends.clone() } else { parent.key.to_string() };
        let pr = child.merge_problems(&p_key, &parent.source, parent.extends.as_ref(), &parent_ids, &parent.sources, &parent.description.applications);
        if !pr.is_empty() {
            return Err(child.refusal(pr));
        }
        let conflicts = members.iter().filter_map(|m| m.meta.conflict.as_ref().map(|c| (format!("members.{}", m.id), c.clone()))).chain(parent.conflicts.iter().cloned()).collect();
        Ok(StrategyLedger {
            source: child.source.clone(),
            origin: child.origin,
            extends: Some(child.extension(ParentState::Found(parent.source.clone()))),
            members: members.iter().chain(&parent.members).cloned().collect(),
            reference: parent.reference + members.len(),
            sources: child.merged_sources(&parent.sources),
            conflicts,
            description: Description { applications: child.merged_applications(&parent.description.applications, &parent_ids), ..parent.description.clone() },
            ..parent.clone()
        })
    }

    /// An extends ledger whose parent is not found (§4.21, D12): its key from `extends`, its
    /// strategy and short name the key's first 8 hex digits, the child's members (the first is
    /// the reference) and applications, and no signature, definition or capability.
    pub fn orphan(child: &ExtendsFile) -> Result<StrategyLedger, Refusal> {
        let ExtendsMembers::Ledger(members) = &child.members else {
            let line = child.line_in("identity", "extends");
            return Err(child.refusal(vec![ExtendsFile::problem("identity.extends", line, format!("{} is an EEC-V group id; its orphan is a group", child.extends))]));
        };
        let key: StrategyKey = child.extends.parse().map_err(|e: String| child.refusal(vec![ExtendsFile::problem("identity.extends", child.line_in("identity", "extends"), e)]))?;
        let short: String = key.id.to_string().chars().take(8).collect();
        Ok(StrategyLedger {
            source: child.source.clone(),
            origin: child.origin,
            extends: Some(child.extension(ParentState::Missing)),
            key,
            aliases: Vec::new(),
            strategy: short.clone(),
            name: None,
            short_name: short,
            signature: None,
            members: members.clone(),
            reference: 0,
            identity: child.identity.clone(),
            sources: child.sources.clone(),
            definition: None,
            axes: Vec::new(),
            tables: Vec::new(),
            functions: Vec::new(),
            scalars: Vec::new(),
            flags: Vec::new(),
            ram: Vec::new(),
            relations: Vec::new(),
            signals: Vec::new(),
            harness: Vec::new(),
            profile: Profile::default(),
            machine: MachineProfile::default(),
            codes: CodeRefs::default(),
            checksum: None,
            conflicts: members.iter().filter_map(|m| m.meta.conflict.as_ref().map(|c| (format!("members.{}", m.id), c.clone()))).collect(),
            description: Description { applications: child.applications.clone(), ..Description::default() },
            tree: Table::new(),
        })
    }
}

impl StrategyGroup {
    /// The group's own parsed file: the child's, for an extends file (§4.21).
    pub fn file(&self) -> &Table {
        self.extends.as_ref().map_or(&self.tree, |e| &e.file)
    }

    /// `child` merged with its parent group (§4.21): the group id, names, identity, features and
    /// catalogue from `parent`; the child's members first; sources and applications from both;
    /// the source, origin and file the child's. Refused as [`StrategyLedger::with_parent`] is.
    pub fn with_parent(child: &ExtendsFile, parent: &StrategyGroup) -> Result<StrategyGroup, Refusal> {
        let ExtendsMembers::Group(members) = &child.members else { return Err(child.kind_refusal(&parent.source, "group file")) };
        let parent_ids: Vec<String> = parent.members.iter().map(|m| m.id.clone()).collect();
        let pr = child.merge_problems(&parent.group, &parent.source, parent.extends.as_ref(), &parent_ids, &parent.sources, &parent.description.applications);
        if !pr.is_empty() {
            return Err(child.refusal(pr));
        }
        Ok(StrategyGroup {
            source: child.source.clone(),
            origin: child.origin,
            extends: Some(child.extension(ParentState::Found(parent.source.clone()))),
            members: members.iter().chain(&parent.members).cloned().collect(),
            sources: child.merged_sources(&parent.sources),
            description: Description { applications: child.merged_applications(&parent.description.applications, &parent_ids), ..parent.description.clone() },
            ..parent.clone()
        })
    }

    /// An extends file of an EEC-V group that is not found (§4.21, D12): the group id from
    /// `extends`, the strategy and short name the id's name, the child's members and
    /// applications, no features or catalogue.
    pub fn orphan(child: &ExtendsFile) -> Result<StrategyGroup, Refusal> {
        let (ExtendsMembers::Group(members), Some(name)) = (&child.members, child.extends.strip_prefix("eecv-")) else {
            let line = child.line_in("identity", "extends");
            return Err(child.refusal(vec![ExtendsFile::problem("identity.extends", line, format!("{} is a strategy key; its orphan is a ledger", child.extends))]));
        };
        Ok(StrategyGroup {
            source: child.source.clone(),
            origin: child.origin,
            extends: Some(child.extension(ParentState::Missing)),
            group: child.extends.clone(),
            strategy: name.to_string(),
            short_name: name.to_string(),
            identity: child.identity.clone(),
            members: members.clone(),
            sources: child.sources.clone(),
            description: Description { applications: child.applications.clone(), ..Description::default() },
            tree: Table::new(),
            shared_banks: Vec::new(),
        })
    }
}

// ----------------------------------------------------------------------------------- ledger

/// One strategy's ledger, parsed and checked.
#[derive(Clone, Debug)]
pub struct StrategyLedger {
    /// Where it was read from.
    pub source: String,
    /// How this process came to hold it.
    pub origin: Origin,
    /// `Some` for an extends ledger (§4.21): merged with its parent, or an orphan.
    pub extends: Option<Extension>,
    pub key: StrategyKey,
    /// Other names an extends file may give this ledger (`[identity] aliases`, §4.21): an EEC-V
    /// group id the ledger replaced (`eecv-NGIC9`, EEC-V V3c) or an earlier key of its strategy.
    pub aliases: Vec<String>,
    pub strategy: String,
    pub name: Option<String>,
    pub short_name: String,
    /// `None` only for a ledger that declares no capability (§14.7); it is never Related.
    pub signature: Option<CodeSignature>,
    pub members: Vec<Member>,
    /// Index of the reference member in `members`.
    pub reference: usize,
    pub identity: Meta,
    pub sources: Vec<(String, String)>,
    /// `Some` exactly when `definition` is declared.
    pub definition: Option<Definition>,
    pub axes: Vec<AxisEntry>,
    pub tables: Vec<TableEntry>,
    /// All functions, profile-only ones included.
    pub functions: Vec<FunctionEntry>,
    pub scalars: Vec<ScalarEntry>,
    pub flags: Vec<FlagEntry>,
    pub ram: Vec<RamEntry>,
    pub relations: Vec<Relation>,
    pub signals: Vec<Signal>,
    /// Harness pins with no traced signal (`[connector]`, §4.24), in pin order.
    pub harness: Vec<HarnessPin>,
    pub profile: Profile,
    /// The machine the strategy runs on (`[machine]`, EEC-V build plan D6): its crystal and the
    /// 8065's odd word-direct rule. Each `None` is the default.
    pub machine: MachineProfile,
    /// Where the strategy's code descriptions come from (`[codes]`, §4.23).
    pub codes: CodeRefs,
    /// The word a save may set so the image's own checksum holds (`[checksum]`, §4.25).
    pub checksum: Option<ChecksumFix>,
    /// (entry path, text), file order.
    pub conflicts: Vec<(String, String)>,
    /// Vehicles, features and the catalogue entry (§14).
    pub description: Description,
    /// The parsed file the entries come from: the parent's, for an extends ledger. The ledger's
    /// own file is [`StrategyLedger::file`].
    pub tree: Table,
}

/// `[machine]`: what the strategy's machine is, where it is not the default (D6).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineProfile {
    /// Machine states per second (the crystal / 3); `None` is the default 5,000,000.
    pub states_per_second: Option<u64>,
    /// How an 8065 odd word-direct register reference reaches the register file.
    pub word_direct_a0: Option<WordDirectA0>,
    /// The 8065 expander's input model (D7); `None` is the default loopback.
    pub lsi_model: Option<crate::bus65::LsiModel>,
    /// The 8065's device windows below 0x2000 (D8); `None` is the default map.
    pub mmio: Option<crate::bus65::WindowMap>,
    /// PATS route (b): the RAM writes that hold the strategy's "PATS OK" state, each through its
    /// `[ram]` entry (eec-v.md §3.7). Empty without one.
    pub pats_state: Vec<PatsWrite>,
    /// Device data words whose channel a select register picks (`[machine] device_select`).
    pub device_select: Vec<crate::bus65::DeviceSelect>,
    /// Frequency inputs the device times (`[machine] captures`).
    pub captures: Vec<crate::bus65::CaptureSpec>,
    /// The devices behind the 8065's I/O expander besides the converter (`[machine] expander`):
    /// register files, the switch inputs' command, an engine-off timer. Empty without the key.
    pub expander: crate::bus65::ExpanderSpec,
    /// What RAM holds at the first power-up, where it is not zero (`[machine] power_on_ram`): a
    /// battery-backed RAM's content at battery connect is undefined, and a strategy that
    /// initialises its keep-alive tables only when their checksum fails needs content that does
    /// not happen to checksum (all zero does).
    pub power_on_ram: Vec<(std::ops::RangeInclusive<u16>, u8)>,
    /// The SCP bus controller in the 8065's companion window (`[machine.scp]`); `None` leaves the
    /// window silent.
    pub scp: Option<crate::scp::ScpProfile>,
}

/// One write of `[machine] pats_state`: a RAM entry and the value it is held at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatsWrite {
    /// The `[ram]` entry's id.
    pub ram: String,
    pub at: PatsTarget,
}

/// Where a [`PatsWrite`] lands: one bit, a byte or a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatsTarget {
    Bit { addr: u16, bit: u8, set: bool },
    Byte { addr: u16, v: u8 },
    Word { addr: u16, v: u16 },
}

impl MachineProfile {
    /// Bounds shared by ledger clocks and per-load host overrides.
    pub const MIN_RATE: u64 = 1_000_000;
    pub const MAX_RATE: u64 = 10_000_000;

    /// Sets `cpu` up as this machine: its rate and, on an 8065, its odd word-direct rule, its
    /// expander model and its window map. An 8061 has none of the three: they are not applied.
    pub fn apply(&self, cpu: &mut Cpu) {
        if let Some(sps) = self.states_per_second {
            cpu.bus.periph.states_per_second = sps;
        }
        if let Some(x) = cpu.bus.x65.as_deref_mut() {
            if let Some(a0) = self.word_direct_a0 {
                x.word_direct_a0 = a0;
            }
            if let Some(m) = self.lsi_model {
                if m != x.lsi_model() {
                    x.set_lsi_model(m);
                }
            }
            if let Some(map) = &self.mmio {
                x.set_windows(map.clone());
            }
            x.device_select = self.device_select.clone();
            x.captures = self.captures.iter().map(|&c| crate::bus65::Capture::new(c)).collect();
            x.expander = crate::bus65::ExpanderDevices::new(self.expander.clone());
            x.scp = self.scp.map(|p| Box::new(crate::scp::Controller::new(p)));
        }
        self.fill_power_on_ram(cpu);
    }

    /// Writes `power_on_ram`: what RAM holds at the first power-up, on a newly built machine
    /// (at load, and on a reset, which rebuilds the machine).
    pub fn fill_power_on_ram(&self, cpu: &mut Cpu) {
        for (r, v) in &self.power_on_ram {
            for a in r.clone() {
                cpu.bus.mem[a as usize] = *v;
            }
        }
    }

    /// Whether the machine has the DUCE and HLOS registers (the default map does).
    pub fn has_duce_hlos(&self) -> bool {
        self.mmio.as_ref().is_none_or(|m| m.has_duce_hlos())
    }
}

/// The most writes `[machine] pats_state` may hold.
pub const MAX_PATS_WRITES: usize = 16;

/// The lowest address a `[machine] pats_state` write may hold: the 8065's SFRs (0x00-0x23) are
/// peripherals whose writes have side effects, so the hold never writes them.
pub const PATS_RAM_FROM: u16 = 0x24;

/// The first address past what a `[machine] pats_state` write may hold: the code and calibration
/// start at 0x2000 in every bank. The machine's device windows below it are refused too.
pub const PATS_RAM_TO: u16 = 0x2000;

/// One `[machine] mmio` window: `"0xHHHH..0xHHHH kind"` or `"0xHHHH kind"`, the kind `device`
/// (optionally `device=0xNN`, what its reads return), `companion` or `duce_hlos`.
fn parse_window(s: &str) -> Result<crate::bus65::Window, String> {
    use crate::bus65::{Window, WindowKind};
    let bad = || format!("{s:?} is not \"0xHHHH..0xHHHH kind\" (kind device, device=0xNN, companion or duce_hlos)");
    let (range, kind) = s.trim().split_once(char::is_whitespace).ok_or_else(bad)?;
    let num = |x: &str| u16::from_str_radix(x.trim().strip_prefix("0x").or_else(|| x.trim().strip_prefix("0X"))?, 16).ok();
    let (a, b) = match range.split_once("..") {
        Some((a, b)) => (num(a).ok_or_else(bad)?, num(b).ok_or_else(bad)?),
        None => {
            let a = num(range).ok_or_else(bad)?;
            (a, a)
        }
    };
    let (kind, fill) = match kind.trim().split_once('=') {
        Some(("device", f)) => (WindowKind::Device, num(f).filter(|&v| v <= 0xFF).ok_or_else(bad)? as u8),
        Some(_) => return Err(bad()),
        None => (WindowKind::parse(kind.trim()).ok_or_else(bad)?, 0),
    };
    Ok(Window { range: a..=b, kind, fill })
}

/// One `[machine] power_on_ram` range: `"0xHHHH..0xHHHH 0xNN"`, inclusive, in RAM (0x0024 to
/// 0x1FFF: never the 8065's SFRs or the code).
fn parse_power_on_ram(s: &str) -> Result<(std::ops::RangeInclusive<u16>, u8), String> {
    let bad = || format!("{s:?} is not \"0xHHHH..0xHHHH 0xNN\"");
    let num = |x: &str| u16::from_str_radix(x.trim().strip_prefix("0x").or_else(|| x.trim().strip_prefix("0X"))?, 16).ok();
    let (range, v) = s.trim().split_once(char::is_whitespace).ok_or_else(bad)?;
    let (a, b) = range.split_once("..").ok_or_else(bad)?;
    let (a, b, v) = (num(a).ok_or_else(bad)?, num(b).ok_or_else(bad)?, num(v).filter(|&v| v <= 0xFF).ok_or_else(bad)?);
    if a > b || a < PATS_RAM_FROM || b >= PATS_RAM_TO {
        return Err(format!("{s:?}: an ascending range in RAM, 0x{PATS_RAM_FROM:04X}..0x{:04X}", PATS_RAM_TO - 1));
    }
    Ok((a..=b, v as u8))
}

/// One `[machine] pats_state` write: `"ram.<id>=<value>"`, the RAM entry a bit (value 0 or 1), a
/// byte or a word (value in its range, decimal or 0x hex).
fn parse_pats_write(s: &str, ram: &[RamEntry]) -> Result<PatsWrite, String> {
    let (lhs, v) = s.split_once('=').ok_or_else(|| format!("{s:?} is not \"ram.<id>=<value>\""))?;
    let id = lhs.trim().strip_prefix("ram.").ok_or_else(|| format!("{s:?}: the write goes through a [ram] entry (ram.<id>)"))?;
    let e = ram.iter().find(|r| r.id == id).ok_or_else(|| format!("{s:?}: no ram.{id}"))?;
    let v = v.trim();
    let v = match v.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16),
        None => v.parse(),
    }
    .map_err(|_| format!("{s:?}: the value is a number"))?;
    if let RamLoc::Bit { addr, .. } | RamLoc::Value { addr, .. } = e.loc {
        let last = match e.loc {
            RamLoc::Value { width: Width::Word, .. } => addr.checked_add(1),
            _ => Some(addr),
        };
        if addr < PATS_RAM_FROM {
            return Err(format!("{s:?}: ram.{id} at 0x{addr:02X} is an SFR (below 0x{PATS_RAM_FROM:02X}); the hold writes RAM only"));
        }
        if last.is_none_or(|l| l >= PATS_RAM_TO) {
            return Err(format!("{s:?}: ram.{id} at 0x{addr:04X} is not below 0x{PATS_RAM_TO:04X} (ROM from there); the hold writes RAM only"));
        }
    }
    let at = match e.loc {
        RamLoc::Bit { addr, bit } if v <= 1 => PatsTarget::Bit { addr, bit, set: v == 1 },
        RamLoc::Value { addr, width: Width::Byte, .. } if v <= 0xFF => PatsTarget::Byte { addr, v: v as u8 },
        RamLoc::Value { addr, width: Width::Word, .. } if v <= 0xFFFF => PatsTarget::Word { addr, v: v as u16 },
        RamLoc::Sum(_) => return Err(format!("{s:?}: ram.{id} is a sum, not one location")),
        _ => return Err(format!("{s:?}: the value does not fit ram.{id}")),
    };
    Ok(PatsWrite { ram: id.to_string(), at })
}

/// How a process came to hold a ledger (the `origin` of the session's JSON).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Loaded from a library folder ([`Registry::load_dir`], [`Registry::scan_dirs`]).
    Library,
    /// Read beside the ROM it was opened for.
    Beside,
    /// Written beside the ROM by this load.
    Written,
    /// Made for a ROM whose folder could not be written: it lasts this session only.
    Memory,
}

impl Origin {
    pub fn name(self) -> &'static str {
        match self {
            Origin::Library => "library",
            Origin::Beside => "beside",
            Origin::Written => "written",
            Origin::Memory => "memory",
        }
    }
}

/// Where a ledger file is read: from a library folder, where a `ledger.toml` must sit in a folder
/// named after its strategy, or beside a ROM, where it need not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Library,
    Beside,
}

impl StrategyLedger {
    /// Parses and checks a library ledger ([`StrategyLedger::parse_with`] at
    /// [`Where::Library`]).
    pub fn parse(text: &str, source: &str, signature: &[u8]) -> Result<StrategyLedger, Refusal> {
        StrategyLedger::parse_with(text, source, signature, Where::Library)
    }

    /// Parses and checks a ledger. `source` is the path it was read from; `signature` is the
    /// bytes of the file `[identity] signature` names. In a library (`at` is
    /// [`Where::Library`]) a file named `ledger.toml` must sit in a folder named after
    /// `[identity] strategy`; beside a ROM it need not. The origin is [`Origin::Library`] or
    /// [`Origin::Beside`] accordingly.
    pub fn parse_with(text: &str, source: &str, signature: &[u8], at: Where) -> Result<StrategyLedger, Refusal> {
        let what = format!("ledger {source}");
        let tree = parse_toml(text).map_err(|e| Refusal {
            what: what.clone(),
            problems: vec![Problem { layer: "ledger".into(), field: "file".into(), reason: format!("line {}: {}", e.line, e.msg) }],
        })?;
        if let Some((_, line)) = extends_in(&tree) {
            return Err(extends_refusal(what, line, at));
        }
        let mut w = Walker { pr: Vec::new(), tree: &tree, sources: Vec::new() };
        let out = w.ledger(source, signature, at);
        match out {
            Some(l) if w.pr.is_empty() => Ok(l),
            _ => Err(Refusal { what, problems: w.pr }),
        }
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }

    /// The member an image file is (§5.2): the member whose `sha256` is the file's; else the one
    /// member whose `calibration` is `calibration`, narrowed by `size` when several share it;
    /// else none (no member, or a tie the ledger cannot break).
    pub fn member_for(&self, file: &[u8], calibration: &str) -> Option<&Member> {
        let digest = crate::sha256::hex(file);
        if let Some(m) = self.members.iter().find(|m| m.sha256.as_deref() == Some(digest.as_str())) {
            return Some(m);
        }
        let mut cands: Vec<&Member> = self.members.iter().filter(|m| m.calibration == calibration).collect();
        if cands.len() > 1 {
            cands.retain(|m| m.size == file.len() as u64);
        }
        match cands.as_slice() {
            [m] => Some(m),
            _ => None,
        }
    }

    pub fn reference_member(&self) -> &Member {
        &self.members[self.reference]
    }

    /// Whether the ledger withholds its definition from the image `file` (F14, ledger-format.md
    /// §4.2, §5.2): it has a definition, and a member marked `definition_differs` is the image,
    /// by its `sha256` or as [`StrategyLedger::member_for`] picks it. The sha256 clause covers an
    /// extends ledger written beside a copy (§4.21), whose own member repeats the library
    /// member's sha256 without the mark and is found first. The session's `load` and the UI's
    /// open both ask here, so the image is served no definition by either.
    pub fn withholds_definition(&self, file: &[u8], calibration: &str) -> bool {
        if self.definition.is_none() || !self.members.iter().any(|m| m.definition_differs) {
            return false;
        }
        let digest = crate::sha256::hex(file);
        self.members.iter().any(|m| m.definition_differs && m.sha256.as_deref() == Some(digest.as_str())) || self.member_for(file, calibration).is_some_and(|m| m.definition_differs)
    }

    pub fn function(&self, id: &str) -> Option<&FunctionEntry> {
        self.functions.iter().find(|f| f.id == id)
    }

    pub fn function_for_role(&self, role: &str) -> Option<&FunctionEntry> {
        self.functions.iter().find(|f| f.role.as_deref() == Some(role))
    }

    pub fn table(&self, id: &str) -> Option<&TableEntry> {
        self.tables.iter().find(|t| t.id == id)
    }

    pub fn scalar(&self, id: &str) -> Option<&ScalarEntry> {
        self.scalars.iter().find(|s| s.id == id)
    }

    pub fn ram(&self, id: &str) -> Option<&RamEntry> {
        self.ram.iter().find(|r| r.id == id)
    }

    pub fn signal(&self, name: &str) -> Option<&Signal> {
        self.signals.iter().find(|s| s.name == name)
    }

    /// The `{strategy} ({short_name})` form refusal texts list ledgers by.
    pub fn title(&self) -> String {
        format!("{} ({})", self.strategy, self.short_name)
    }

    /// The ledger's own parsed file: the child's, for an extends ledger (§4.21).
    pub fn file(&self) -> &Table {
        self.extends.as_ref().map_or(&self.tree, |e| &e.file)
    }

    /// The ledger's own file as a response value (§8): tables become maps, arrays lists, in
    /// file order; addresses and `"a/b"` scales stay strings as written.
    pub fn file_value(&self) -> session::Value {
        tree_value(self.file())
    }

    /// The ledger as the session `ledger` command reports it, without the per-image `match` and
    /// `member` (§8).
    pub fn summary_value(&self) -> session::Value {
        use session::Value as V;
        let caps = Capability::ALL.iter().filter(|c| self.profile.has(**c)).map(|c| V::Str(c.name().into())).collect();
        let mut v = vec![
            ("key".to_string(), V::Str(self.key.to_string())),
            ("strategy".into(), V::Str(self.strategy.clone())),
            ("short_name".into(), V::Str(self.short_name.clone())),
            ("source".into(), V::Str(self.source.clone())),
            ("origin".into(), V::Str(self.origin.name().into())),
        ];
        // Only an extends ledger has the key (§4.21), so every other ledger's response is as it was.
        if let Some(e) = &self.extends {
            v.push(("extends".into(), e.value()));
        }
        v.extend([
            ("capabilities".to_string(), V::List(caps)),
            ("conflicts".into(), V::List(self.conflicts.iter().map(|(p, t)| V::List(vec![V::Str(p.clone()), V::Str(t.clone())])).collect())),
            ("file".into(), self.file_value()),
        ]);
        V::Map(v)
    }

    /// The `cal:` view of this ledger's curves (§9), borrowing from it.
    fn cal_curves(&self) -> Vec<LedgerCurve<'_>> {
        self.functions
            .iter()
            .filter_map(|f| {
                let (role, axes, raw) = (f.role.as_deref()?, f.axes?, f.reference.as_deref()?);
                Some(LedgerCurve {
                    addr: f.def.addr,
                    role,
                    axes,
                    name: f.def.name.as_str(),
                    width: f.def.width,
                    y_signed: f.def.y_signed,
                    raw,
                    x_scale: f.def.x_scale,
                    x_unit: f.x_si.as_deref().unwrap_or(&f.def.x_unit),
                    y_scale: f.def.y_scale,
                    y_unit: f.y_si.as_deref().unwrap_or(&f.def.y_unit),
                })
            })
            .collect()
    }
}

/// A TOML value as a response value (lossless; see [`StrategyLedger::file_value`]).
pub fn value_of(v: &Value) -> session::Value {
    match v {
        Value::Str(s) => session::Value::Str(s.clone()),
        Value::Int(i) => session::Value::Int(*i),
        Value::Float(f) => session::Value::Num(*f),
        Value::Bool(b) => session::Value::Bool(*b),
        Value::Array(a) => session::Value::List(a.iter().map(value_of).collect()),
        Value::Table(t) => tree_value(t),
    }
}

/// A TOML table as a response map, in file order.
pub fn tree_value(t: &Table) -> session::Value {
    session::Value::Map(t.entries.iter().map(|e| (e.key.clone(), value_of(&e.value))).collect())
}

// --------------------------------------------------------------------------------- registry

/// How the ledgers relate to an image (§5.1).
#[derive(Clone, Debug)]
pub enum LedgerMatch {
    /// The image runs the ledger's strategy (same key).
    Verified(Arc<StrategyLedger>),
    /// Not verified, but the image's code is close to the ledger's (a patched copy). Nothing
    /// of the ledger applies.
    Related { ledger: Arc<StrategyLedger>, nearest: String, key: StrategyKey, diff: CodeDiff },
    None,
}

impl LedgerMatch {
    pub fn verified(&self) -> Option<&Arc<StrategyLedger>> {
        match self {
            LedgerMatch::Verified(l) => Some(l),
            _ => None,
        }
    }
}

/// The ledgers a session knows, in folder order (none until a library folder is loaded). Held
/// in an `Arc` and shared: its ledgers are `Arc`s too, so a session or a UI keeps the one it
/// matched while a reload replaces the registry, and nothing is leaked (AGENTS.md).
#[derive(Debug)]
pub struct Registry {
    pub ledgers: Vec<Arc<StrategyLedger>>,
    /// EEC-V group files (§14.8): since EEC-V V3c only old ones read beside ROMs; a library
    /// folder holds none. Kept apart from `ledgers`, so nothing that matches images or gates a
    /// feature can see them.
    pub groups: Vec<Arc<StrategyGroup>>,
    /// The canonical path of every ledger's and group's source, ledgers first (`None` for a
    /// source that does not resolve), for [`Registry::by_source`].
    canon: OnceLock<Vec<Option<PathBuf>>>,
}

impl Registry {
    /// The bank order a ledger's member gives the file whose sha256 is `sha` (lowercase hex),
    /// with the ledger that gives it: the first such member in registry order.
    pub fn layout_for(&self, sha: &str) -> Option<(Arc<StrategyLedger>, crate::image::BankLayout)> {
        self.ledgers.iter().find_map(|l| {
            l.members.iter().find(|m| m.sha256.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(sha))).and_then(|m| m.layout.clone()).map(|lay| (l.clone(), lay))
        })
    }

    fn new(ledgers: Vec<StrategyLedger>) -> Registry {
        Registry { ledgers: ledgers.into_iter().map(Arc::new).collect(), groups: Vec::new(), canon: OnceLock::new() }
    }

    /// A registry of `ledgers` and `groups`. Tests build one with groups changed.
    pub fn from_parts(ledgers: Vec<StrategyLedger>, groups: Vec<StrategyGroup>) -> Arc<Registry> {
        let mut reg = Registry::new(ledgers);
        reg.groups = groups.into_iter().map(Arc::new).collect();
        Arc::new(reg)
    }

    /// The ledger or group of this registry read from the file at `canonical` (a canonical
    /// path), so a file read beside a ROM that a library folder also holds is the library's own
    /// strategy, not a second copy (`docs/plans/ledger-beside-rom.md` D20).
    pub fn by_source(&self, canonical: &Path) -> Option<Strategy> {
        let canon = self.canon.get_or_init(|| self.ledgers.iter().map(|l| l.source.as_str()).chain(self.groups.iter().map(|g| g.source.as_str())).map(|s| std::fs::canonicalize(s).ok()).collect());
        let i = canon.iter().position(|c| c.as_deref() == Some(canonical))?;
        Some(match self.ledgers.get(i) {
            Some(l) => Strategy::Ledger(l.clone()),
            None => Strategy::Group(self.groups[i - self.ledgers.len()].clone()),
        })
    }

    /// A registry of exactly `ledgers`.
    pub fn from_ledgers(ledgers: Vec<StrategyLedger>) -> Arc<Registry> {
        Arc::new(Registry::new(ledgers))
    }

    /// A registry with no ledger: a session or a UI machine before any library is loaded.
    pub fn empty() -> Arc<Registry> {
        static REG: OnceLock<Arc<Registry>> = OnceLock::new();
        REG.get_or_init(|| Arc::new(Registry::new(Vec::new()))).clone()
    }

    /// Every `root/*/ledger.toml` (folders in name order, each with its `code.sig` when it has
    /// one) and every `root/*/group.toml` as an EEC-V group (§14.8), with every file refused:
    /// one that does not read or parse, a second ledger with one key, a second group with one
    /// id, and a folder holding both files.
    fn read_folder(root: &Path) -> (Vec<StrategyLedger>, Vec<StrategyGroup>, Vec<Refusal>) {
        let what = |p: &Path| format!("ledger {}", p.display());
        let refusal = |p: &Path, field: &str, reason: String| Refusal { what: what(p), problems: vec![Problem { layer: "ledger".into(), field: field.into(), reason }] };
        let mut dirs: Vec<_> = match std::fs::read_dir(root) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("ledger.toml").is_file() || p.join("group.toml").is_file()).collect(),
            Err(e) => return (Vec::new(), Vec::new(), vec![refusal(root, "dir", e.to_string())]),
        };
        dirs.sort();
        let mut added: Vec<StrategyLedger> = Vec::new();
        let mut groups: Vec<StrategyGroup> = Vec::new();
        let mut bad = Vec::new();
        for d in dirs {
            let path = d.join("ledger.toml");
            let gpath = d.join("group.toml");
            if gpath.is_file() {
                if path.is_file() {
                    bad.push(refusal(&gpath, "file", format!("{} is a strategy ledger too; a folder holds a ledger or an EEC-V group file, not both", path.display())));
                    continue;
                }
                let text = match crate::bounded::read_text_max(&gpath) {
                    Ok(t) => t,
                    Err(e) => {
                        bad.push(refusal(&gpath, "file", e.to_string()));
                        continue;
                    }
                };
                match StrategyGroup::parse(&text, &gpath.display().to_string()) {
                    Ok(mut g) => {
                        g.shared_banks = crate::library::shared_banks(&g);
                        if let Some(other) = groups.iter().find(|o| o.group == g.group) {
                            bad.push(refusal(&gpath, "identity.group", format!("{} is also the group of {}", g.group, other.source)));
                        } else {
                            groups.push(g);
                        }
                    }
                    Err(r) => bad.push(r),
                }
                continue;
            }
            let text = match crate::bounded::read_text_max(&path) {
                Ok(t) => t,
                Err(e) => {
                    bad.push(refusal(&path, "file", e.to_string()));
                    continue;
                }
            };
            let sig = crate::bounded::read_file_max(d.join("code.sig")).unwrap_or_default();
            match StrategyLedger::parse(&text, &path.display().to_string(), &sig) {
                Ok(l) => {
                    if let Some(other) = added.iter().find(|o| o.key == l.key) {
                        bad.push(refusal(&path, "identity.key", format!("{} is also the key of {}", l.key, other.source)));
                    } else {
                        added.push(l);
                    }
                }
                Err(r) => bad.push(r),
            }
        }
        (added, groups, bad)
    }

    /// Every ledger and group file of `root` ([`Registry::read_folder`]). One bad file refuses
    /// the call, listing every problem: the explicit `--ledgers` folder, the `ledgers` command
    /// and the tests load this way.
    pub fn load_dir(root: &Path) -> Result<Arc<Registry>, Vec<Refusal>> {
        let (added, groups, bad) = Registry::read_folder(root);
        if !bad.is_empty() {
            return Err(bad);
        }
        Ok(Registry::from_parts(added, groups))
    }

    /// The ledgers and group files of every root, in the order given, skipping and reporting
    /// what does not load: a bad file, and a key (or group id) already taken from an earlier
    /// root, which keeps the first. The UI's library folders and the default folder of
    /// eec-bench and eec-run load this way.
    pub fn scan_dirs(roots: &[std::path::PathBuf]) -> (Arc<Registry>, Vec<Refusal>) {
        let mut ledgers: Vec<StrategyLedger> = Vec::new();
        let mut groups: Vec<StrategyGroup> = Vec::new();
        let mut bad = Vec::new();
        let refusal = |source: &str, field: &str, reason: String| Refusal { what: format!("ledger {source}"), problems: vec![Problem { layer: "ledger".into(), field: field.into(), reason }] };
        for root in roots {
            let (added, gs, b) = Registry::read_folder(root);
            bad.extend(b);
            for l in added {
                match ledgers.iter().find(|o| o.key == l.key) {
                    Some(other) => bad.push(refusal(&l.source, "identity.key", format!("{} is also the key of {}", l.key, other.source))),
                    None => ledgers.push(l),
                }
            }
            for g in gs {
                match groups.iter().find(|o| o.group == g.group) {
                    Some(other) => bad.push(refusal(&g.source, "identity.group", format!("{} is also the group of {}", g.group, other.source))),
                    None => groups.push(g),
                }
            }
        }
        (Registry::from_parts(ledgers, groups), bad)
    }

    pub fn by_key(&self, key: StrategyKey) -> Option<&Arc<StrategyLedger>> {
        self.ledgers.iter().find(|l| l.key == key)
    }

    /// How the ledgers relate to the image on `bus` (one walk already done: `map`, `id`).
    /// `diff` counts the image as side `a` and the ledger's reference as side `b`.
    pub fn match_image(&self, bus: &Bus, map: &CodeMap, id: &Identity) -> LedgerMatch {
        if let Some(l) = self.by_key(id.key()) {
            return LedgerMatch::Verified(l.clone());
        }
        self.related(bus, map, id)
    }

    /// The related half of [`Registry::match_image`]: the ledger of another key whose code
    /// signature is nearest the image's, at [`RELATED_SIMILARITY`] or above; `None` when the
    /// identity verdict is not ok or no ledger is that close. Ledgers with no signature (stubs,
    /// §14.7) are never related. The session uses it alone for an image whose verified ledger
    /// has no definition, so a stub leaves the definition match as it was without it.
    pub fn related(&self, bus: &Bus, map: &CodeMap, id: &Identity) -> LedgerMatch {
        if !id.verdict.is_ok() {
            return LedgerMatch::None;
        }
        let mine = CodeSignature::of(bus, map, "image", id.key());
        let mut best: Option<(f64, LedgerMatch)> = None;
        for l in self.ledgers.iter().filter(|l| l.key != id.key()) {
            let Some(sig) = l.signature.as_ref().filter(|s| s.key.scheme == id.scheme) else { continue };
            let diff = identity::compare_signatures(&mine, sig);
            let s = diff.similarity();
            if s >= RELATED_SIMILARITY && best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, LedgerMatch::Related { ledger: l.clone(), nearest: sig.name.clone(), key: sig.key, diff }));
            }
        }
        best.map_or(LedgerMatch::None, |(_, m)| m)
    }

    /// A strategy of this registry by key: a ledger's `v3-…` key or a group's `eecv-…` id.
    /// A strategy of this registry by key: a ledger's `v3-…` key, an alias a ledger declares, or
    /// an old group file's `eecv-…` id.
    pub fn strategy(&self, key: &str) -> Option<Strategy> {
        if let Some(l) = key.parse::<StrategyKey>().ok().and_then(|k| self.by_key(k)) {
            return Some(Strategy::Ledger(l.clone()));
        }
        // An alias: an old group id or an earlier key a ledger replaced (§4.21).
        if let Some(l) = self.ledgers.iter().find(|l| l.aliases.iter().any(|a| a == key)) {
            return Some(Strategy::Ledger(l.clone()));
        }
        self.groups.iter().find(|g| g.group == key).map(|g| Strategy::Group(g.clone()))
    }

    /// Every strategy: the ledgers in registry order, then the groups.
    pub fn strategies(&self) -> impl Iterator<Item = StrategyRef<'_>> {
        self.ledgers.iter().map(|l| StrategyRef::Ledger(l)).chain(self.groups.iter().map(|g| StrategyRef::Group(g)))
    }

    /// The `cal:` views (§9): one per ledger that declares `cal`, in registry order. Each
    /// borrows this registry.
    // Gate: CONSUMERS[cal] "defs::DefSet::build through Registry::cal_ledgers".
    pub fn cal_ledgers(&self) -> Vec<Ledger<'_>> {
        self.ledgers
            .iter()
            .filter(|l| l.profile.has(Capability::Cal))
            .map(|l| Ledger { catch: l.reference_member().catch.as_deref().unwrap_or(""), strategy: l.strategy.as_str(), curves: l.cal_curves() })
            .collect()
    }

    /// The ledgers declaring `c`, as refusal texts list them: `GUFB (A9L)`, joined with ", " and
    /// " or " before the last; empty when none does.
    pub fn list_with(&self, c: Capability) -> String {
        let names: Vec<String> = self.ledgers.iter().filter(|l| l.profile.has(c)).map(|l| l.title()).collect();
        match names.len() {
            0 => String::new(),
            1 => names[0].clone(),
            n => format!("{} or {}", names[..n - 1].join(", "), names[n - 1]),
        }
    }
}

/// A strategy of a registry (§14.9), borrowed: a ledger, or an EEC-V group file.
#[derive(Clone, Copy, Debug)]
pub enum StrategyRef<'a> {
    Ledger(&'a StrategyLedger),
    Group(&'a StrategyGroup),
}

/// A strategy held: what a session, a UI machine or a lookup keeps of the ledger (or group file)
/// it matched. Shared with the registry it came from, so it outlives a reload of that registry
/// and is freed with its last holder.
#[derive(Clone, Debug)]
pub enum Strategy {
    Ledger(Arc<StrategyLedger>),
    Group(Arc<StrategyGroup>),
}

impl Strategy {
    /// The borrowed form, for everything that only reads it.
    pub fn as_ref(&self) -> StrategyRef<'_> {
        match self {
            Strategy::Ledger(l) => StrategyRef::Ledger(l),
            Strategy::Group(g) => StrategyRef::Group(g),
        }
    }

    /// The ledger, when it is one.
    pub fn ledger(&self) -> Option<&Arc<StrategyLedger>> {
        match self {
            Strategy::Ledger(l) => Some(l),
            Strategy::Group(_) => None,
        }
    }

    /// The same strategy: the same ledger or group in memory.
    pub fn same(&self, other: &Strategy) -> bool {
        match (self, other) {
            (Strategy::Ledger(a), Strategy::Ledger(b)) => Arc::ptr_eq(a, b),
            (Strategy::Group(a), Strategy::Group(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// A catalogue fact as a response value: `{ v, label, src, note }`, `null` for an absent key;
/// `null` for no fact.
pub fn fact_value(f: Option<&Fact>) -> session::Value {
    use session::Value as V;
    match f {
        None => V::Null,
        Some(f) => V::Map(vec![
            ("v".into(), f.v.clone().into()),
            ("label".into(), V::Str(f.label.as_str().into())),
            ("src".into(), f.src.clone().into()),
            ("note".into(), f.note.clone().into()),
        ]),
    }
}

fn facts_value(facts: &[(String, Fact)]) -> session::Value {
    session::Value::Map(facts.iter().map(|(k, f)| (k.clone(), fact_value(Some(f)))).collect())
}

fn meta_pairs(m: &Meta) -> Vec<(String, session::Value)> {
    use session::Value as V;
    vec![
        ("label".into(), V::Str(m.label.as_str().into())),
        ("src".into(), m.src.clone().into()),
        ("field_labels".into(), V::Map(m.field_labels.iter().map(|(k, l)| (k.clone(), V::Str(l.as_str().into()))).collect())),
    ]
}

impl<'a> StrategyRef<'a> {
    /// The ledger's strategy key, or the group's id (`eecv-…`).
    pub fn key(self) -> String {
        match self {
            StrategyRef::Ledger(l) => l.key.to_string(),
            StrategyRef::Group(g) => g.group.clone(),
        }
    }

    /// `"ledger"` or `"group"`.
    pub fn form(self) -> &'static str {
        match self {
            StrategyRef::Ledger(_) => "ledger",
            StrategyRef::Group(_) => "group",
        }
    }

    pub fn strategy(self) -> &'a str {
        match self {
            StrategyRef::Ledger(l) => &l.strategy,
            StrategyRef::Group(g) => &g.strategy,
        }
    }

    pub fn short_name(self) -> &'a str {
        match self {
            StrategyRef::Ledger(l) => &l.short_name,
            StrategyRef::Group(g) => &g.short_name,
        }
    }

    pub fn source(self) -> &'a str {
        match self {
            StrategyRef::Ledger(l) => &l.source,
            StrategyRef::Group(g) => &g.source,
        }
    }

    /// How the process came to hold it.
    pub fn origin(self) -> Origin {
        match self {
            StrategyRef::Ledger(l) => l.origin,
            StrategyRef::Group(g) => g.origin,
        }
    }

    pub fn description(self) -> &'a Description {
        match self {
            StrategyRef::Ledger(l) => &l.description,
            StrategyRef::Group(g) => &g.description,
        }
    }

    /// Declared capabilities, in [`Capability::ALL`] order; none for a group.
    pub fn capabilities(self) -> Vec<Capability> {
        match self {
            StrategyRef::Ledger(l) => Capability::ALL.into_iter().filter(|c| l.profile.has(*c)).collect(),
            StrategyRef::Group(_) => Vec::new(),
        }
    }

    pub fn member_ids(self) -> Vec<&'a str> {
        match self {
            StrategyRef::Ledger(l) => l.members.iter().map(|m| m.id.as_str()).collect(),
            StrategyRef::Group(g) => g.members.iter().map(|m| m.id.as_str()).collect(),
        }
    }

    fn caps_value(self) -> session::Value {
        session::Value::List(self.capabilities().into_iter().map(|c| session::Value::Str(c.name().into())).collect())
    }

    /// One row of the session `strategies` response (§14.9).
    pub fn list_value(self) -> session::Value {
        use session::Value as V;
        let d = self.description();
        let app = d.applications.first();
        V::Map(vec![
            ("key".into(), V::Str(self.key())),
            ("form".into(), V::Str(self.form().into())),
            ("strategy".into(), V::Str(self.strategy().into())),
            ("short_name".into(), V::Str(self.short_name().into())),
            ("family".into(), d.catalogue.as_ref().map(|c| c.family.clone()).into()),
            ("source".into(), V::Str(self.source().into())),
            ("origin".into(), V::Str(self.origin().name().into())),
            ("capabilities".into(), self.caps_value()),
            ("members".into(), self.member_ids().len().into()),
            ("summary".into(), app.map(|a| a.summary.clone()).into()),
            ("vehicle".into(), fact_value(app.and_then(|a| a.fact("vehicle")))),
            ("years".into(), fact_value(app.and_then(|a| a.fact("years")))),
            ("cylinders".into(), fact_value(d.feature("cylinders"))),
            ("ignition".into(), fact_value(d.feature("ignition"))),
        ])
    }

    /// The session `strategy` response (§14.9): identity, members, applications, features,
    /// catalogue entry, sources and conflicts.
    pub fn detail_value(self) -> session::Value {
        use session::Value as V;
        let d = self.description();
        let (name, identity, reference, members, sources, conflicts) = match self {
            StrategyRef::Ledger(l) => (
                l.name.clone(),
                &l.identity,
                Some(l.reference_member().id.clone()),
                l.members
                    .iter()
                    .map(|m| {
                        let mut v = vec![
                            ("id".to_string(), V::Str(m.id.clone())),
                            ("catch".into(), m.catch.clone().into()),
                            ("image".into(), V::Str(m.image.clone())),
                            ("size".into(), m.size.into()),
                            ("sha256".into(), m.sha256.clone().into()),
                            ("calibration".into(), V::Str(m.calibration.clone())),
                            ("fingerprint".into(), V::Str(m.fingerprint.clone())),
                            ("definition_checked".into(), V::Bool(m.definition_checked)),
                        ];
                        // Only when set, so every other ledger's members keep their keys (F14).
                        if m.definition_differs {
                            v.push(("definition_differs".into(), V::Bool(true)));
                        }
                        if let Some(l) = &m.layout {
                            v.push(("bank_map".into(), V::List(l.map.iter().map(|&b| (b as u64).into()).collect())));
                            if let Some(s) = l.short {
                                v.push(("short_bank".into(), (s as u64).into()));
                            }
                        }
                        v.extend(meta_pairs(&m.meta));
                        V::Map(v)
                    })
                    .collect(),
                &l.sources,
                V::List(l.conflicts.iter().map(|(p, t)| V::List(vec![V::Str(p.clone()), V::Str(t.clone())])).collect()),
            ),
            StrategyRef::Group(g) => (
                None,
                &g.identity,
                None,
                g.members
                    .iter()
                    .map(|m| {
                        let mut v = vec![
                            ("id".to_string(), V::Str(m.id.clone())),
                            ("catch".into(), m.catch.clone().into()),
                            ("image".into(), V::Str(m.image.clone())),
                            ("size".into(), m.size.into()),
                            ("sha256".into(), V::Str(m.sha256.clone())),
                            ("calibration".into(), V::Null),
                            ("fingerprint".into(), V::Null),
                            ("definition_checked".into(), V::Null),
                        ];
                        v.extend(meta_pairs(&m.meta));
                        V::Map(v)
                    })
                    .collect(),
                &g.sources,
                V::List(Vec::new()),
            ),
        };
        let all: Vec<V> = self.member_ids().into_iter().map(|m| V::Str(m.into())).collect();
        let applications = d
            .applications
            .iter()
            .map(|a| {
                V::Map(vec![
                    ("id".into(), V::Str(a.id.clone())),
                    ("members".into(), a.members.as_ref().map_or_else(|| V::List(all.clone()), |m| m.clone().into())),
                    ("summary".into(), V::Str(a.summary.clone())),
                    ("note".into(), a.note.clone().into()),
                    ("facts".into(), facts_value(&a.facts)),
                ])
            })
            .collect();
        let catalogue = match &d.catalogue {
            None => V::Null,
            Some(c) => V::Map(vec![
                ("family".into(), V::Str(c.family.clone())),
                ("row".into(), c.row.into()),
                ("section".into(), V::Str(c.section.clone())),
                ("strategy_name".into(), fact_value(Some(&c.strategy_name))),
                ("catch_codes".into(), fact_value(Some(&c.catch_codes))),
                ("emulator_support".into(), fact_value(Some(&c.emulator_support))),
                ("census".into(), c.census.clone().into()),
                ("notes".into(), c.notes.clone().into()),
                ("per_catch".into(), c.per_catch.clone().into()),
            ]),
        };
        V::Map(vec![
            ("key".into(), V::Str(self.key())),
            ("form".into(), V::Str(self.form().into())),
            ("strategy".into(), V::Str(self.strategy().into())),
            ("short_name".into(), V::Str(self.short_name().into())),
            ("name".into(), name.into()),
            ("source".into(), V::Str(self.source().into())),
            ("origin".into(), V::Str(self.origin().name().into())),
            ("capabilities".into(), self.caps_value()),
            ("identity".into(), V::Map(vec![("label".into(), V::Str(identity.label.as_str().into())), ("src".into(), identity.src.clone().into())])),
            ("reference".into(), reference.into()),
            ("members".into(), V::List(members)),
            ("applications".into(), V::List(applications)),
            ("features".into(), facts_value(&d.features)),
            ("catalogue".into(), catalogue),
            ("sources".into(), V::List(sources.iter().map(|(k, c)| V::List(vec![V::Str(k.clone()), V::Str(c.clone())])).collect())),
            ("conflicts".into(), conflicts),
        ])
    }
}

/// A ledger that declares `engine` (and so `bench` and `dashboard`), as the engine simulator
/// holds it: shared with its registry. Its `Debug` is the key only, so `EngineConfig`'s stays
/// short.
#[derive(Clone)]
pub struct LedgerRef(Arc<StrategyLedger>);

impl LedgerRef {
    /// `None` when `l` does not declare `engine`.
    pub fn new(l: Arc<StrategyLedger>) -> Option<LedgerRef> {
        l.profile.engine.is_some().then_some(LedgerRef(l))
    }

    pub fn ledger(&self) -> &Arc<StrategyLedger> {
        &self.0
    }

    pub fn engine(&self) -> &EngineProfile {
        self.0.profile.engine.as_ref().expect("a LedgerRef's ledger declares engine")
    }

    /// `engine` requires `bench`.
    pub fn bench(&self) -> &BenchProfile {
        self.0.profile.bench.as_ref().expect("engine requires bench")
    }

    /// `engine` requires `dashboard`.
    /// The module's dashboard readings; `None` for an engine profile with none mapped (RUTH).
    pub fn dashboard(&self) -> Option<&DashboardProfile> {
        self.0.profile.dashboard.as_ref()
    }
}

impl PartialEq for LedgerRef {
    fn eq(&self, other: &LedgerRef) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for LedgerRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LedgerRef({})", self.0.key)
    }
}

/// The noun a refusal uses for each gated capability (§6.4): "needs a key-cycle profile".
pub fn profile_noun(c: Capability) -> &'static str {
    match c {
        Capability::Engine => "an engine",
        Capability::Bench => "a bench",
        Capability::Dashboard => "a dashboard",
        Capability::KeyCycle => "a key-cycle",
        Capability::SelfTest => "a self-test",
        Capability::Definition => "a definition",
        Capability::Cal => "a cal",
        Capability::Labels => "a labels",
        Capability::Phase => "a phase",
        Capability::Dcl => "a DCL",
        Capability::Pats => "an immobiliser",
        Capability::Obd => "a stored-code",
        Capability::Hlos => "a limp-home",
        Capability::Scan => "a scan",
        Capability::Faults => "a wire-fault",
    }
}

impl Registry {
    /// The refusal for a command that needs capability `c` on an image whose verified ledger
    /// (if any) lacks it (§6.4): `{what} needs {a noun} profile, and this image's strategy is not
    /// {list} ({describe}){hint}`, or `..., and no strategy has one (...)` when no ledger in the
    /// registry declares `c`.
    pub fn refusal(&self, c: Capability, what: &str, describe: &str, hint: &str) -> String {
        let noun = profile_noun(c);
        match self.list_with(c) {
            list if list.is_empty() => format!("{what} needs {noun} profile, and no strategy has one ({describe}){hint}"),
            list => format!("{what} needs {noun} profile, and this image's strategy is not {list} ({describe}){hint}"),
        }
    }
}

// ----------------------------------------------------------------------------------- walker

const META_KEYS: [&str; 6] = ["label", "src", "field_labels", "evidence", "conflict", "note"];
const FIELD_KEYS: [&str; 6] = ["v", "unit", "label", "src", "note", "conflict"];
const EVIDENCE_KINDS: [&str; 9] = ["listing", "research", "rom", "lookup", "probe", "static", "dynamic", "xdf", "test"];
/// The top-level sections a ledger may have, in the order a ledger writes them.
pub const TOP_SECTIONS: [&str; 27] = [
    "schema", "identity", "members", "sources", "application", "features", "catalogue", "axis", "table", "function", "scalar", "flag", "ram", "relation", "signals", "profile", "readings", "self_test", "bench",
    "plant", "phase", "dcl", "machine", "scan", "codes", "connector", "checksum",
];
/// The keys of `[scan]` (§4.20).
const SCAN_KEYS: [&str; 5] = ["bus", "protocol", "pid_file", "modes", "physical"];
/// The request and answer framings `[scan] protocol` can name.
const SCAN_PROTOCOLS: [&str; 1] = ["j1979-pwm"];
/// The keys of `[dcl]` (§4.19): the required ones first, then the optional ones and `pids`.
/// The CART pages the model answers on: 0x0900 on an 8061 (mask option A), 0x0F00 in an 8065's
/// companion window.
pub const CART_PAGES: [u16; 2] = [0x0900, 0x0F00];

const DCL_REQUIRED: [&str; 7] = ["page", "cart_baud", "go_cart_ccr", "row_limit", "command_table", "status_table", "pid_table"];
const DCL_KEYS: [&str; 40] = [
    "page",
    "cart_baud",
    "go_cart_ccr",
    "row_limit",
    "command_table",
    "status_table",
    "pid_table",
    "uart_baud",
    "faults",
    "koeo",
    "koeo_list",
    "koeo_end",
    "koeo_width",
    "pids",
    "koer",
    "koeo_release",
    "sti",
    "test_flags",
    "engine_flags",
    "test_index",
    "koeo_steps",
    "koer_steps",
    "code_output",
    "pid_count",
    "error_word",
    "exec_lock_mask",
    "exec_address",
    "override_table",
    "override_targets",
    "override_gate_bit",
    "override_arm",
    "override_arm_value",
    "override_silent_blocks",
    "uart_commands",
    "uart05",
    "pause",
    "frame1_enable",
    "commands",
    "error_bits",
    "clear",
];
/// The extra keys of a `[dcl.pids]` entry (§4.19).
const DCL_PID_KEYS: [&str; 5] = ["scale", "offset", "signed", "scale_label", "bits"];
/// The extra keys of `sti` (§4.19).
const DCL_STI_KEYS: [&str; 6] = ["pin", "active", "channel", "result", "request_below", "open"];
/// The sections of an EEC-V group file (§14.8).
const GROUP_SECTIONS: [&str; 7] = ["schema", "identity", "members", "sources", "application", "features", "catalogue"];
/// The sections of an extends ledger (§4.21); it takes every other one from its parent.
const EXTENDS_SECTIONS: [&str; 5] = ["schema", "identity", "members", "sources", "application"];
/// The identity keys an extends ledger takes from its parent (§4.21).
const PARENT_IDENTITY_KEYS: [&str; 7] = ["key", "group", "strategy", "name", "short_name", "signature", "reference"];

/// The kind of file the walker reads, for the sections it allows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Ledger,
    Group,
    Extends,
}
const FACT_KEYS: [&str; 4] = ["v", "label", "src", "note"];

/// A summed RAM entry waiting for its terms: (index in the RAM list, `[id, k]` terms, line).
type PendingSum = (usize, Vec<(String, i64)>, usize);

/// A Form B field `{ v, unit, label, src }`.
#[derive(Clone, Debug)]
struct FieldB {
    v: Option<Value>,
    label: Option<Label>,
}

/// The `[dcl]` section as read (§4.19), before the capability decides whether it is used: each
/// field's value when it is FACT or INFERENCE and valid, with the lines for messages.
/// `[scan]` as read: its line and, when every key holds, the profile.
struct ScanFields {
    line: usize,
    profile: Option<ScanProfile>,
}

struct DclFields {
    line: usize,
    lines: Vec<(&'static str, usize)>,
    page: Option<u16>,
    uart_baud: Option<u32>,
    cart_baud: Option<u32>,
    go_cart_ccr: Option<u8>,
    row_limit: Option<usize>,
    command_table: Option<u16>,
    status_table: Option<u16>,
    pid_table: Option<u16>,
    faults: Vec<u32>,
    koeo: Vec<u32>,
    koeo_list: Option<DclList>,
    pids: Vec<DclPid>,
    koer: Vec<u32>,
    koeo_release: Option<DclRelease>,
    sti: Option<(DclSti, Label)>,
    test_flags: Option<u16>,
    engine_flags: Option<u16>,
    steps: Option<DclSteps>,
    pid_count: Option<u16>,
    exec_lock_mask: Option<u16>,
    override_gate_bit: Option<u8>,
    pause: Vec<String>,
    commands: Vec<DclCommandInfo>,
    error_bits: Vec<DclErrorBit>,
    clear: Option<u8>,
}

impl DclFields {
    fn line_of(&self, key: &str) -> usize {
        self.lines.iter().find(|(k, _)| *k == key).map_or(self.line, |(_, l)| *l)
    }

    /// The profile, or the required keys that have no value.
    fn profile(&self, missing: &mut Vec<&'static str>) -> Option<DclProfile> {
        let present = [
            self.page.is_some(),
            self.cart_baud.is_some(),
            self.go_cart_ccr.is_some(),
            self.row_limit.is_some(),
            self.command_table.is_some(),
            self.status_table.is_some(),
            self.pid_table.is_some(),
        ];
        missing.extend(DCL_REQUIRED.iter().zip(present).filter(|(_, p)| !p).map(|(k, _)| *k));
        Some(DclProfile {
            page: self.page?,
            uart_baud: self.uart_baud,
            cart_baud: self.cart_baud?,
            go_cart_ccr: self.go_cart_ccr?,
            row_limit: self.row_limit?,
            command_table: self.command_table?,
            status_table: self.status_table?,
            pid_table: self.pid_table?,
            faults: self.faults.clone(),
            koeo: self.koeo.clone(),
            koeo_list: self.koeo_list,
            pids: self.pids.clone(),
            koer: self.koer.clone(),
            koeo_release: self.koeo_release,
            clear: self.clear,
            sti: self.sti,
            test_flags: self.test_flags,
            engine_flags: self.engine_flags,
            steps: self.steps,
            pid_count: self.pid_count,
            exec_lock_mask: self.exec_lock_mask,
            override_gate_bit: self.override_gate_bit,
            pause: self.pause.clone(),
            commands: self.commands.clone(),
            error_bits: self.error_bits.clone(),
        })
    }
}

struct Walker<'t> {
    pr: Vec<Problem>,
    tree: &'t Table,
    sources: Vec<(String, String)>,
}

/// A value written `0x` and one to four uppercase hex digits (`"0xB2"`, `"0x8C0F"`).
fn parse_hex(s: &str) -> Option<u16> {
    let h = s.strip_prefix("0x")?;
    if h.is_empty() || h.len() > 4 || !h.chars().all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)) {
        return None;
    }
    u16::from_str_radix(h, 16).ok()
}

fn line_of(t: &Table, key: &str) -> Option<usize> {
    t.entries.iter().find(|e| e.key == key).map(|e| e.line)
}

fn is_id(s: &str, dash: bool) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some('a'..='z')) && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || (dash && c == '-'))
}

impl<'t> Walker<'t> {
    fn add(&mut self, field: impl Into<String>, line: usize, reason: impl Into<String>) {
        self.pr.push(Problem { layer: "ledger".into(), field: field.into(), reason: format!("line {line}: {}", reason.into()) });
    }

    /// A sub-table of the root (`[identity]`, `[profile]`, …), with its header line.
    fn section(&self, name: &str) -> Option<(&'t Table, usize)> {
        let e = self.tree.entries.iter().find(|e| e.key == name)?;
        match &e.value {
            Value::Table(t) => Some((t, e.line)),
            _ => None,
        }
    }

    /// The entries `[<kind>.<id>]`, in file order.
    fn entries(&mut self, kind: &str, dash: bool) -> Vec<(String, &'t Table, usize)> {
        let Some((t, _)) = self.section(kind) else { return Vec::new() };
        let mut out = Vec::new();
        for e in &t.entries {
            match &e.value {
                Value::Table(sub) if !sub.is_inline() => {
                    if !is_id(&e.key, dash) {
                        let pat = if dash { "[a-z][a-z0-9_-]*" } else { "[a-z][a-z0-9_]*" };
                        self.add(format!("{kind}.{}", e.key), e.line, format!("entry ids match {pat}"));
                    }
                    out.push((e.key.clone(), sub, e.line));
                }
                _ => self.add(format!("{kind}.{}", e.key), e.line, format!("[{kind}] holds only [{kind}.<id>] entries")),
            }
        }
        out
    }

    /// Refuses every key of `t` outside `allowed` (and the entry keys, when `meta`).
    fn keys(&mut self, path: &str, t: &Table, allowed: &[&str], meta: bool) {
        for e in &t.entries {
            if allowed.contains(&e.key.as_str()) || (meta && META_KEYS.contains(&e.key.as_str())) {
                continue;
            }
            self.add(format!("{path}.{}", e.key), e.line, format!("unknown key '{}'", e.key));
        }
    }

    /// The keys of a table, function or scalar entry: [`RESERVED_ENTRY_KEYS`] are refused naming
    /// their plan, other keys not in `allowed` (or Form A) as unknown.
    fn entry_keys(&mut self, path: &str, t: &Table, allowed: &[&str]) {
        for (k, plan) in RESERVED_ENTRY_KEYS {
            if let Some(l) = line_of(t, k) {
                self.add(format!("{path}.{k}"), l, format!("'{k}' is reserved ({plan})"));
            }
        }
        let all: Vec<&str> = allowed.iter().copied().chain(RESERVED_ENTRY_KEYS.iter().map(|(k, _)| *k)).collect();
        self.keys(path, t, &all, true);
    }

    fn str_(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<String> {
        match t.get(key) {
            Some(Value::Str(s)) => Some(s.clone()),
            Some(v) => {
                let l = line_of(t, key).unwrap_or(line);
                self.add(format!("{path}.{key}"), l, format!("expected a string, found {}", v.kind()));
                None
            }
            None => {
                if req {
                    self.add(format!("{path}.{key}"), line, "missing");
                }
                None
            }
        }
    }

    fn int(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<i64> {
        match t.get(key) {
            Some(Value::Int(i)) => Some(*i),
            Some(v) => {
                let l = line_of(t, key).unwrap_or(line);
                self.add(format!("{path}.{key}"), l, format!("expected an integer, found {}", v.kind()));
                None
            }
            None => {
                if req {
                    self.add(format!("{path}.{key}"), line, "missing");
                }
                None
            }
        }
    }

    fn bool_(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<bool> {
        match t.get(key) {
            Some(Value::Bool(b)) => Some(*b),
            Some(v) => {
                let l = line_of(t, key).unwrap_or(line);
                self.add(format!("{path}.{key}"), l, format!("expected true or false, found {}", v.kind()));
                None
            }
            None => {
                if req {
                    self.add(format!("{path}.{key}"), line, "missing");
                }
                None
            }
        }
    }

    fn scale(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<f64> {
        match t.get(key) {
            Some(v) => match parse_scale(v) {
                Ok(f) => Some(f),
                Err(e) => {
                    let l = line_of(t, key).unwrap_or(line);
                    self.add(format!("{path}.{key}"), l, e);
                    None
                }
            },
            None => {
                if req {
                    self.add(format!("{path}.{key}"), line, "missing");
                }
                None
            }
        }
    }

    /// A calibration address, banked or not (`1:0x2132`, EEC-V T1).
    fn cal_addr(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<Addr> {
        let s = self.str_(path, t, line, key, req)?;
        let l = line_of(t, key).unwrap_or(line);
        match Addr::parse(&s) {
            Ok(a) => Some(a),
            Err(e) => {
                self.add(format!("{path}.{key}"), l, e);
                None
            }
        }
    }

    /// A RAM address: common RAM, which every bank sees, so it takes no bank.
    fn addr(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<u16> {
        let a = self.cal_addr(path, t, line, key, req)?;
        if a.bank.is_some() {
            self.add(format!("{path}.{key}"), line_of(t, key).unwrap_or(line), "a RAM address is in common RAM, which every bank sees: write it with no bank");
            return None;
        }
        Some(a.addr)
    }

    fn width(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<Width> {
        let s = self.str_(path, t, line, key, req)?;
        match s.as_str() {
            "byte" => Some(Width::Byte),
            "word" => Some(Width::Word),
            _ => {
                let l = line_of(t, key).unwrap_or(line);
                self.add(format!("{path}.{key}"), l, format!("width is \"byte\" or \"word\", not {s:?}"));
                None
            }
        }
    }

    /// A signal's wiring (faults plan §2.3): `class = { v, label, src }` and the levels `open`,
    /// `short_ground`, `short_vref`, each `{ v = counts, label, src }` within the pin's range.
    /// Only analogue inputs (`ad:`, `ext:`) take them, and a level needs the class.
    fn signal_wiring(&mut self, path: &str, t: &Table, line: usize, pin: Pin) -> Option<Wiring> {
        let any_level = WIRE_LEVEL_KEYS.iter().any(|k| t.get(k).is_some()) || t.get("expect").is_some();
        let class = t.get("class");
        if class.is_none() && !any_level {
            return None;
        }
        let Some(input) = AnalogIn::of(pin) else {
            self.add(format!("{path}.class"), line, format!("wiring (class and wire-fault levels) is for analogue inputs (ad: or ext:), not {pin}"));
            return None;
        };
        // { v, label, src }: the value, its label, and a source (every label needs one here: a
        // wire level is a hardware fact or an inference from one).
        let triple = |w: &mut Walker, key: &str| -> Option<(&Value, Label, String)> {
            let Some(Value::Table(x)) = t.get(key) else {
                w.add(format!("{path}.{key}"), line, format!("{key} is {{ v, label, src }}"));
                return None;
            };
            for k in x.entries.iter().map(|e| e.key.as_str()).filter(|k| !["v", "label", "src"].contains(k)) {
                w.add(format!("{path}.{key}.{k}"), line, format!("unknown key '{k}' ({key} is {{ v, label, src }})"));
            }
            let label = x.get("label").and_then(Value::as_str).and_then(|l| w.label_value(&format!("{path}.{key}.label"), line, l));
            let src = x.get("src").and_then(Value::as_str).map(str::to_string);
            if let Some(s) = &src {
                w.check_src(&format!("{path}.{key}"), line, s);
            }
            match (x.get("v"), label, src) {
                (Some(v), Some(label), Some(src)) => Some((v, label, src)),
                _ => {
                    w.add(format!("{path}.{key}"), line, format!("{key} is {{ v, label, src }}"));
                    None
                }
            }
        };
        if class.is_none() {
            self.add(format!("{path}.class"), line, "wire-fault levels need the signal's class (thermistor, ratiometric, absolute or switch)");
            return None;
        }
        let (cv, class_label, class_src) = triple(self, "class")?;
        let Some(class) = cv.as_str().and_then(InputClass::parse) else {
            self.add(format!("{path}.class"), line, "class is thermistor, ratiometric, absolute or switch");
            return None;
        };
        let max = input.max_counts();
        let level = |w: &mut Walker, key: &str| -> Option<WireLevel> {
            t.get(key)?;
            let (v, label, src) = triple(w, key)?;
            match v.as_int() {
                Some(n) if (0..=max as i64).contains(&n) => Some(WireLevel { counts: n as u16, label, src }),
                _ => {
                    w.add(format!("{path}.{key}.v"), line, format!("{key} is counts on the pin, 0-{max}"));
                    None
                }
            }
        };
        let open = level(self, "open");
        let short_ground = level(self, "short_ground");
        let short_vref = level(self, "short_vref");
        let expect = match t.get("expect") {
            None => None,
            Some(Value::Table(x)) => {
                let mut codes: [Option<String>; 3] = [None, None, None];
                for e in &x.entries {
                    match (WIRE_LEVEL_KEYS.iter().position(|k| *k == e.key), e.value.as_str()) {
                        (Some(i), Some(c)) if !c.is_empty() && c.len() <= 5 && c.bytes().all(|b| b.is_ascii_alphanumeric()) => codes[i] = Some(c.to_string()),
                        (Some(_), _) => self.add(format!("{path}.expect.{}", e.key), line, "a code as the strategy writes it (51, P0118)"),
                        (None, _) if ["label", "src"].contains(&e.key.as_str()) => {}
                        (None, _) => self.add(format!("{path}.expect.{}", e.key), line, format!("unknown key '{}' (expect is {{ open, short_ground, short_vref, label, src }})", e.key)),
                    }
                }
                let label = x.get("label").and_then(Value::as_str).and_then(|l| self.label_value(&format!("{path}.expect.label"), line, l));
                let src = x.get("src").and_then(Value::as_str).map(str::to_string);
                if let Some(s) = &src {
                    self.check_src(&format!("{path}.expect"), line, s);
                }
                match (label, src) {
                    (Some(label), Some(src)) if codes.iter().any(Option::is_some) => {
                        let [open, short_ground, short_vref] = codes;
                        Some(WireCodes { open, short_ground, short_vref, label, src })
                    }
                    _ => {
                        self.add(format!("{path}.expect"), line, "expect is { open, short_ground, short_vref, label, src }, with at least one code");
                        None
                    }
                }
            }
            Some(_) => {
                self.add(format!("{path}.expect"), line, "expect is { open, short_ground, short_vref, label, src }");
                None
            }
        };
        Some(Wiring { class, class_label, class_src, open, short_ground, short_vref, expect })
    }

    /// `bits` of a `[ram.*]` entry: each `{ bit, name, about, label, src }` on a byte or word
    /// value, a bit inside its width and named once.
    fn ram_bits(&mut self, path: &str, t: &Table, line: usize, loc: &RamLoc) -> Vec<RamBit> {
        let Some(v) = t.get("bits") else { return Vec::new() };
        let at = format!("{path}.bits");
        let l = line_of(t, "bits").unwrap_or(line);
        let size = match loc {
            RamLoc::Value { width: Width::Byte, .. } => 8,
            RamLoc::Value { width: Width::Word, .. } => 16,
            _ => {
                self.add(at, l, "bits name the bits of a byte or word value");
                return Vec::new();
            }
        };
        let Value::Array(items) = v else {
            self.add(at, l, "bits is an array of { bit, name, about, label, src }");
            return Vec::new();
        };
        let mut out: Vec<RamBit> = Vec::new();
        for item in items {
            let Value::Table(b) = item else {
                self.add(at.clone(), l, "each bit is { bit, name, about, label, src }");
                continue;
            };
            if let Some(e) = b.entries.iter().find(|e| !["bit", "name", "about", "label", "src"].contains(&e.key.as_str())) {
                self.add(at.clone(), l, format!("unknown key {:?} in a bit (bit, name, about, label, src)", e.key));
                continue;
            }
            let text = |k: &str| match b.get(k) {
                Some(Value::Str(s)) if !s.trim().is_empty() => Some(s.clone()),
                _ => None,
            };
            let (Some(Value::Int(n)), Some(name), Some(about), Some(label), Some(src)) = (b.get("bit"), text("name"), text("about"), text("label"), text("src")) else {
                self.add(at.clone(), l, "a bit needs bit (an integer) and non-empty name, about, label and src");
                continue;
            };
            if !(0..size).contains(n) {
                self.add(at.clone(), l, format!("bit {n} is outside the value's {size} bits"));
                continue;
            }
            if out.iter().any(|x| i64::from(x.bit) == *n) {
                self.add(at.clone(), l, format!("bit {n} is named twice"));
                continue;
            }
            let Some(label) = self.label_value(&at, l, &label) else { continue };
            self.check_src(&at, l, &src);
            out.push(RamBit { bit: *n as u8, name, about, label, src });
        }
        out.sort_by_key(|b| b.bit);
        out
    }

    fn label_value(&mut self, path: &str, line: usize, s: &str) -> Option<Label> {
        let l = Label::parse(s);
        if l.is_none() {
            self.add(path, line, format!("label is FACT, INFERENCE or UNKNOWN, not {s:?}"));
        }
        l
    }

    /// Checks `S-…` tokens in `src` against `[sources]`.
    fn check_src(&mut self, path: &str, line: usize, src: &str) {
        for tok in src.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
            let is_key = tok.len() > 2 && tok.starts_with("S-") && tok[2..].chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
            if is_key && !self.sources.iter().any(|(k, _)| k == tok) {
                self.add(format!("{path}.src"), line, format!("src names {tok}, which is not in [sources]"));
            }
        }
    }

    /// The Form A keys of an entry.
    fn meta(&mut self, path: &str, t: &Table, line: usize) -> Meta {
        let label = match self.str_(path, t, line, "label", true) {
            Some(s) => {
                let l = line_of(t, "label").unwrap_or(line);
                self.label_value(&format!("{path}.label"), l, &s).unwrap_or(Label::Unknown)
            }
            None => Label::Unknown,
        };
        let src = self.str_(path, t, line, "src", false);
        if src.is_none() && label != Label::Unknown && t.get("label").is_some() {
            self.add(format!("{path}.src"), line, format!("{} needs a src", label.as_str()));
        }
        if let Some(s) = &src {
            self.check_src(path, line_of(t, "src").unwrap_or(line), s);
        }
        let mut field_labels = Vec::new();
        match t.get("field_labels") {
            None => {}
            Some(Value::Table(ft)) => {
                for e in &ft.entries {
                    let p = format!("{path}.field_labels.{}", e.key);
                    if META_KEYS.contains(&e.key.as_str()) || t.get(&e.key).is_none() {
                        self.add(&p, e.line, format!("'{}' is not a key of the entry", e.key));
                    }
                    match e.value.as_str().and_then(Label::parse) {
                        Some(l @ (Label::Fact | Label::Inference)) => field_labels.push((e.key.clone(), l)),
                        _ => self.add(&p, e.line, "a field label is FACT or INFERENCE (an unknown value is left out of the file)"),
                    }
                }
            }
            Some(v) => self.add(format!("{path}.field_labels"), line_of(t, "field_labels").unwrap_or(line), format!("expected an inline table, found {}", v.kind())),
        }
        if let Some(v) = t.get("evidence") {
            let l = line_of(t, "evidence").unwrap_or(line);
            match v {
                Value::Array(items) => {
                    for (i, it) in items.iter().enumerate() {
                        let p = format!("{path}.evidence[{i}]");
                        let Value::Table(et) = it else {
                            self.add(&p, l, "evidence is an array of inline tables");
                            continue;
                        };
                        self.keys(&p, et, &["kind", "src", "label", "log", "result", "expect"], false);
                        match self.str_(&p, et, l, "kind", true) {
                            Some(k) if !EVIDENCE_KINDS.contains(&k.as_str()) => self.add(format!("{p}.kind"), l, format!("evidence kind is one of {}", EVIDENCE_KINDS.join(", "))),
                            _ => {}
                        }
                        self.str_(&p, et, l, "src", true);
                        if let Some(s) = self.str_(&p, et, l, "label", false) {
                            self.label_value(&format!("{p}.label"), l, &s);
                        }
                        self.str_(&p, et, l, "log", false);
                        self.str_(&p, et, l, "result", false);
                        if self.str_(&p, et, l, "expect", false).is_some() && et.get("log").is_none() {
                            self.add(format!("{p}.expect"), l, "expect is the result of replaying log, so it needs a log");
                        }
                    }
                }
                v => self.add(format!("{path}.evidence"), l, format!("expected an array, found {}", v.kind())),
            }
        }
        let conflict = self.str_(path, t, line, "conflict", false);
        let note = self.str_(path, t, line, "note", false);
        Meta { label, src, field_labels, conflict, note, line }
    }

    /// A Form B field `{ v, unit, label, src }` under `t.key`.
    fn field(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<FieldB> {
        self.field_x(path, t, line, key, req, &[]).map(|(f, _)| f)
    }

    /// [`Walker::field`] that also allows the keys `extra`, and returns the field's table for them.
    fn field_x<'a>(&mut self, path: &str, t: &'a Table, line: usize, key: &str, req: bool, extra: &[&str]) -> Option<(FieldB, &'a Table)> {
        let p = format!("{path}.{key}");
        let l = line_of(t, key).unwrap_or(line);
        let ft = match t.get(key) {
            Some(Value::Table(ft)) if ft.is_inline() => ft,
            Some(v) => {
                self.add(&p, l, format!("a field is an inline table {{ v, unit, label, src }}, not a bare {}", v.kind()));
                return None;
            }
            None => {
                if req {
                    self.add(&p, line, "missing");
                }
                return None;
            }
        };
        let allowed: Vec<&str> = FIELD_KEYS.iter().chain(extra).copied().collect();
        self.keys(&p, ft, &allowed, false);
        let label = match self.str_(&p, ft, l, "label", true) {
            Some(s) => self.label_value(&format!("{p}.label"), l, &s),
            None => None,
        };
        let v = ft.get("v").cloned();
        match (label, &v) {
            (Some(Label::Unknown), Some(_)) => self.add(&p, l, "an UNKNOWN field has no v"),
            (Some(Label::Fact | Label::Inference), None) => self.add(&p, l, "a FACT or INFERENCE field needs a v"),
            _ => {}
        }
        let src = self.str_(&p, ft, l, "src", false);
        if src.is_none() && matches!(label, Some(Label::Fact | Label::Inference)) {
            self.add(format!("{p}.src"), l, "a FACT or INFERENCE field needs a src");
        }
        if let Some(s) = &src {
            self.check_src(&p, l, s);
        }
        let unit = self.str_(&p, ft, l, "unit", false);
        if let Some(u) = &unit {
            if unit_si(u).is_none() {
                self.add(format!("{p}.unit"), l, format!("unit {u:?} is not one the loader knows"));
            }
        }
        self.str_(&p, ft, l, "note", false);
        self.str_(&p, ft, l, "conflict", false);
        Some((FieldB { v, label }, ft))
    }

    /// An integer field's `v`.
    fn field_int(&mut self, path: &str, t: &Table, line: usize, key: &str, lo: i64, hi: i64) -> Option<i64> {
        let f = self.field(path, t, line, key, true)?;
        let l = line_of(t, key).unwrap_or(line);
        match f.v {
            Some(Value::Int(i)) if (lo..=hi).contains(&i) => Some(i),
            Some(Value::Int(i)) => {
                self.add(format!("{path}.{key}"), l, format!("{i} is outside {lo}-{hi}"));
                None
            }
            Some(v) => {
                self.add(format!("{path}.{key}"), l, format!("v is an integer, not a {}", v.kind()));
                None
            }
            None => None,
        }
    }

    // ---------------------------------------------------------------------- the walk itself

    /// The schema line, the top-level sections (`allowed`; others are refused, a reserved one
    /// naming its plan) and `[sources]`, which every `src` is checked against.
    fn head(&mut self, allowed: &[&str], form: Form) {
        let root = self.tree;
        // Schema first.
        match root.entries.first() {
            Some(e) if e.key == "schema" => match &e.value {
                Value::Str(s) if s == SCHEMA => {}
                _ => self.add("schema", e.line, format!("schema is \"{SCHEMA}\"")),
            },
            Some(e) => self.add("schema", e.line, format!("the first key is schema = \"{SCHEMA}\"")),
            None => self.add("schema", 1, "the file is empty"),
        }
        for e in &root.entries {
            let k = e.key.as_str();
            if let Some((_, plan)) = RESERVED_SECTIONS.iter().find(|(n, _)| *n == k) {
                self.add(k, e.line, format!("'{k}' is reserved ({plan})"));
            } else if form == Form::Group && TOP_SECTIONS.contains(&k) && !allowed.contains(&k) {
                self.add(k, e.line, "an EEC-V group file holds identity, members, sources, application, features and catalogue only (EEC-V V3 gives it a key)");
            } else if form == Form::Extends && TOP_SECTIONS.contains(&k) && !allowed.contains(&k) {
                self.add(k, e.line, format!("an extends ledger takes [{k}] from its parent"));
            } else if !allowed.contains(&k) {
                self.add(k, e.line, format!("unknown section '{k}'"));
            } else if k != "schema" && !matches!(e.value, Value::Table(ref t) if !t.is_inline()) {
                self.add(k, e.line, format!("'{k}' is a [section]"));
            }
        }
        // Sources first, so every src can be checked.
        if let Some((st, _)) = self.section("sources") {
            for e in &st.entries {
                match &e.value {
                    Value::Str(s) if e.key.starts_with("S-") => self.sources.push((e.key.clone(), s.clone())),
                    _ => self.add(format!("sources.{}", e.key), e.line, "a source is S-NAME = \"citation\""),
                }
            }
        }
    }

    /// A Form D fact `{ v, label, src, note }` (§14.2) under `t.key`.
    fn fact(&mut self, path: &str, t: &Table, line: usize, key: &str, req: bool) -> Option<Fact> {
        let p = format!("{path}.{key}");
        let l = line_of(t, key).unwrap_or(line);
        let ft = match t.get(key) {
            Some(Value::Table(ft)) if ft.is_inline() => ft,
            Some(v) => {
                self.add(&p, l, format!("a fact is an inline table {{ v, label, src, note }}, not a bare {}", v.kind()));
                return None;
            }
            None => {
                if req {
                    self.add(&p, line, "missing");
                }
                return None;
            }
        };
        self.keys(&p, ft, &FACT_KEYS, false);
        let label = match self.str_(&p, ft, l, "label", true) {
            Some(s) => {
                let x = FactLabel::parse(&s);
                if x.is_none() {
                    self.add(format!("{p}.label"), l, format!("a fact's label is FACT, INFERENCE, UNKNOWN or CONFLICT, not {s:?}"));
                }
                x
            }
            None => None,
        };
        let v = self.str_(&p, ft, l, "v", false);
        match (label, &v) {
            (Some(FactLabel::Unknown), Some(_)) => self.add(&p, l, "an UNKNOWN fact has no v (its text goes in note)"),
            (Some(FactLabel::Fact | FactLabel::Inference | FactLabel::Conflict), None) => self.add(&p, l, "a FACT, INFERENCE or CONFLICT fact needs a v"),
            (Some(FactLabel::Conflict), Some(s)) if !s.contains(" | ") => self.add(format!("{p}.v"), l, "a CONFLICT fact gives each side as 'A [src] | B [src]'"),
            _ => {}
        }
        let src = self.str_(&p, ft, l, "src", false);
        if src.is_none() && matches!(label, Some(FactLabel::Fact | FactLabel::Inference | FactLabel::Conflict)) {
            self.add(format!("{p}.src"), l, "a FACT, INFERENCE or CONFLICT fact needs a src");
        }
        if let Some(s) = &src {
            self.check_src(&p, l, s);
        }
        let note = self.str_(&p, ft, l, "note", false);
        Some(Fact { v, label: label?, src, note })
    }

    /// `[machine]` (D6): `states_per_second` (the machine's rate, 1,000,000-10,000,000 states per
    /// second: a crystal of 3-30 MHz at three clocks per state) and `word_direct_a0` (`odd_bank`,
    /// HWREF Table 6-6, or `ignored`, the P3M module's logs), each a field with its label and
    /// source. The V4 keys are reserved.
    fn machine(&mut self, ram: &[RamEntry]) -> MachineProfile {
        let Some((t, line)) = self.section("machine") else { return MachineProfile::default() };
        for e in &t.entries {
            if let Some((_, why)) = MISPLACED_MACHINE_KEYS.iter().find(|(k, _)| *k == e.key) {
                self.add(format!("machine.{}", e.key), e.line, *why);
            }
        }
        let known: Vec<&str> = ["states_per_second", "word_direct_a0", "lsi_model", "mmio", "pats_state", "device_select", "captures", "expander", "power_on_ram", "scp"].into_iter().chain(MISPLACED_MACHINE_KEYS.iter().map(|(k, _)| *k)).collect();
        self.keys("machine", t, &known, false);
        let states_per_second = t.get("states_per_second").and_then(|_| self.field_int("machine", t, line, "states_per_second", MachineProfile::MIN_RATE as i64, MachineProfile::MAX_RATE as i64)).map(|v| v as u64);
        let word_direct_a0 = match t.get("word_direct_a0").and_then(|_| self.field("machine", t, line, "word_direct_a0", true)) {
            Some(FieldB { v: Some(Value::Str(s)), .. }) => match s.as_str() {
                "odd_bank" => Some(WordDirectA0::SelectsOddBank),
                "ignored" => Some(WordDirectA0::IgnoredEvenBank),
                other => {
                    self.add("machine.word_direct_a0", line_of(t, "word_direct_a0").unwrap_or(line), format!("word_direct_a0 is \"odd_bank\" or \"ignored\", not {other:?}"));
                    None
                }
            },
            Some(_) => {
                self.add("machine.word_direct_a0", line_of(t, "word_direct_a0").unwrap_or(line), "word_direct_a0 is a string");
                None
            }
            None => None,
        };
        let at = |k: &str| line_of(t, k).unwrap_or(line);
        let lsi_model = match t.get("lsi_model").and_then(|_| self.field("machine", t, line, "lsi_model", true)) {
            Some(FieldB { v: Some(Value::Str(s)), .. }) => match crate::bus65::LsiModel::parse(&s) {
                Ok(m) => Some(m),
                Err(e) => {
                    self.add("machine.lsi_model", at("lsi_model"), e.to_string());
                    None
                }
            },
            Some(_) => {
                self.add("machine.lsi_model", at("lsi_model"), "lsi_model is a string");
                None
            }
            None => None,
        };
        let mmio = match t.get("mmio").and_then(|_| self.field("machine", t, line, "mmio", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                let mut windows = Vec::new();
                let mut bad = false;
                for v in &a {
                    match v.as_str().map(parse_window) {
                        Some(Ok(w)) => windows.push(w),
                        Some(Err(e)) => {
                            self.add("machine.mmio", at("mmio"), e);
                            bad = true;
                        }
                        None => {
                            self.add("machine.mmio", at("mmio"), "each window is a string \"0xHHHH..0xHHHH kind\"");
                            bad = true;
                        }
                    }
                }
                match (bad, crate::bus65::WindowMap::new(windows)) {
                    (false, Ok(m)) => Some(m),
                    (false, Err(e)) => {
                        self.add("machine.mmio", at("mmio"), e.to_string());
                        None
                    }
                    (true, _) => None,
                }
            }
            Some(_) => {
                self.add("machine.mmio", at("mmio"), "mmio is an array of windows");
                None
            }
            None => None,
        };
        let pats_state = match t.get("pats_state").and_then(|_| self.field("machine", t, line, "pats_state", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                let mut out = Vec::new();
                for v in &a {
                    match v.as_str().ok_or_else(|| "each write is a string \"ram.<id>=<value>\"".to_string()).and_then(|s| parse_pats_write(s, ram)) {
                        Ok(w) if out.iter().any(|o: &PatsWrite| o.ram == w.ram) => self.add("machine.pats_state", at("pats_state"), format!("ram.{} is written twice", w.ram)),
                        Ok(w) => out.push(w),
                        Err(e) => self.add("machine.pats_state", at("pats_state"), e),
                    }
                }
                if a.is_empty() {
                    self.add("machine.pats_state", at("pats_state"), "pats_state needs at least one write");
                }
                if a.len() > MAX_PATS_WRITES {
                    self.add("machine.pats_state", at("pats_state"), format!("at most {MAX_PATS_WRITES} writes"));
                }
                out
            }
            Some(_) => {
                self.add("machine.pats_state", at("pats_state"), "pats_state is an array of writes");
                Vec::new()
            }
            None => Vec::new(),
        };
        // The hold writes RAM: never a device, companion or DUCE register of the machine's map.
        let map = mmio.clone().unwrap_or_default();
        for w in &pats_state {
            let (a, n) = match w.at {
                PatsTarget::Bit { addr, .. } | PatsTarget::Byte { addr, .. } => (addr, 1),
                PatsTarget::Word { addr, .. } => (addr, 2),
            };
            if (a..a + n).any(|x| map.at(x).is_some()) {
                self.add("machine.pats_state", at("pats_state"), format!("ram.{} at 0x{a:04X} is in a window of the machine's map; the hold writes RAM only", w.ram));
            }
        }
        let device_select = match t.get("device_select").and_then(|_| self.field("machine", t, line, "device_select", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                let mut out: Vec<crate::bus65::DeviceSelect> = Vec::new();
                for v in &a {
                    match v.as_str().ok_or_else(|| "each entry is a string \"0xHHHH select 0xHHHH codes 0xNN ...\"".to_string()).and_then(|s| crate::bus65::DeviceSelect::parse(s).map_err(|e| e.to_string())) {
                        Ok(d) if out.iter().any(|o| o.data == d.data) => self.add("machine.device_select", at("device_select"), format!("0x{:04X} is selected twice", d.data)),
                        // The select register and the data word are device registers of the map.
                        Ok(d) if [d.data, d.select].iter().any(|&x| map.at(x).is_none_or(|w| w.kind != crate::bus65::WindowKind::Device)) => {
                            self.add("machine.device_select", at("device_select"), format!("0x{:04X} or 0x{:04X} is not in a device window of the machine's map", d.data, d.select))
                        }
                        Ok(d) => out.push(d),
                        Err(e) => self.add("machine.device_select", at("device_select"), e),
                    }
                }
                if a.is_empty() || a.len() > 8 {
                    self.add("machine.device_select", at("device_select"), "device_select holds 1 to 8 entries");
                }
                out
            }
            Some(_) => {
                self.add("machine.device_select", at("device_select"), "device_select is an array of entries");
                Vec::new()
            }
            None => Vec::new(),
        };
        let captures = match t.get("captures").and_then(|_| self.field("machine", t, line, "captures", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                let mut out: Vec<crate::bus65::CaptureSpec> = Vec::new();
                for v in &a {
                    match v.as_str().ok_or_else(|| "each entry is a string \"0xHHHH periods N count_hz F [bits 16|24] [divider 0xHHHH]\"".to_string()).and_then(|s| crate::bus65::CaptureSpec::parse(s).map_err(|e| e.to_string())) {
                        Ok(c) if out.iter().any(|o| o.span().start < c.span().end && c.span().start < o.span().end) => {
                            self.add("machine.captures", at("captures"), format!("0x{:04X} overlaps another capture", c.base))
                        }
                        Ok(c) if device_select.iter().any(|d| [d.data, d.data + 1, d.select].iter().any(|a| c.span().contains(a))) => {
                            self.add("machine.captures", at("captures"), format!("0x{:04X} overlaps a device_select register", c.base))
                        }
                        Ok(c) if c.span().any(|x| map.at(x).is_none_or(|w| w.kind != crate::bus65::WindowKind::Device)) => {
                            self.add("machine.captures", at("captures"), format!("0x{:04X} is not in a device window of the machine's map", c.base))
                        }
                        Ok(c) if c.divider.is_some_and(|d| {
                            let taken = |a: u16| out.iter().any(|o| o.span().contains(&a) || o.divider.is_some_and(|x| x == a & !1)) || device_select.iter().any(|s| [s.data, s.data + 1, s.select].contains(&a));
                            taken(d) || taken(d + 1) || [d, d + 1].iter().any(|&x| map.at(x).is_none_or(|w| w.kind != crate::bus65::WindowKind::Device))
                        }) =>
                        {
                            self.add("machine.captures", at("captures"), format!("0x{:04X}: its divider register is not a free word of a device window", c.base))
                        }
                        Ok(c) if out.iter().filter_map(|o| o.divider).any(|d| c.span().contains(&d)) => self.add("machine.captures", at("captures"), format!("0x{:04X} overlaps another capture's divider register", c.base)),
                        Ok(c) => out.push(c),
                        Err(e) => self.add("machine.captures", at("captures"), e),
                    }
                }
                if a.is_empty() || a.len() > 8 {
                    self.add("machine.captures", at("captures"), "captures holds 1 to 8 entries");
                }
                out
            }
            Some(_) => {
                self.add("machine.captures", at("captures"), "captures is an array of entries");
                Vec::new()
            }
            None => Vec::new(),
        };
        // The expander's devices: an array of entry strings, parsed and checked as one set.
        let expander = match t.get("expander").and_then(|_| self.field("machine", t, line, "expander", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) if !a.is_empty() && a.len() <= 3 && a.iter().all(|v| v.as_str().is_some()) => {
                let entries: Vec<&str> = a.iter().filter_map(|v| v.as_str()).collect();
                match crate::bus65::ExpanderSpec::parse(&entries) {
                    Ok(e) => e,
                    Err(e) => {
                        self.add("machine.expander", at("expander"), e);
                        crate::bus65::ExpanderSpec::default()
                    }
                }
            }
            Some(_) => {
                self.add("machine.expander", at("expander"), "expander is an array of 1 to 3 entry strings");
                crate::bus65::ExpanderSpec::default()
            }
            None => crate::bus65::ExpanderSpec::default(),
        };
        let power_on_ram = match t.get("power_on_ram").and_then(|_| self.field("machine", t, line, "power_on_ram", true)) {
            Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                let mut out: Vec<(std::ops::RangeInclusive<u16>, u8)> = Vec::new();
                for v in &a {
                    match v.as_str().ok_or_else(|| "each entry is a string \"0xHHHH..0xHHHH 0xNN\"".to_string()).and_then(parse_power_on_ram) {
                        Ok((r, _)) if r.clone().any(|x| map.at(x).is_some()) => self.add("machine.power_on_ram", at("power_on_ram"), format!("0x{:04X}..0x{:04X} reaches a device window of the machine's map; RAM only", r.start(), r.end())),
                        Ok((r, _)) if out.iter().any(|(o, _)| o.start() <= r.end() && r.start() <= o.end()) => self.add("machine.power_on_ram", at("power_on_ram"), format!("0x{:04X}..0x{:04X} overlaps another range", r.start(), r.end())),
                        Ok(e) => out.push(e),
                        Err(e) => self.add("machine.power_on_ram", at("power_on_ram"), e),
                    }
                }
                if a.is_empty() || a.len() > 8 {
                    self.add("machine.power_on_ram", at("power_on_ram"), "power_on_ram holds 1 to 8 ranges");
                }
                out
            }
            Some(_) => {
                self.add("machine.power_on_ram", at("power_on_ram"), "power_on_ram is an array of ranges");
                Vec::new()
            }
            None => Vec::new(),
        };
        // [machine.scp]: the bus controller in the companion window (the chip's registers are the
        // model's, `scp.rs`; the ledger says the machine has one and where its INT line goes).
        let scp = match t.get("scp") {
            Some(Value::Table(st)) if !st.is_inline() => {
                let sl = at("scp");
                self.keys("machine.scp", st, &["controller", "interrupt", "bit_rate"], false);
                let controller = match self.field("machine.scp", st, sl, "controller", true).and_then(|f| f.v) {
                    Some(Value::Str(c)) if SCP_CONTROLLERS.contains(&c.as_str()) => true,
                    Some(_) => {
                        self.add("machine.scp.controller", line_of(st, "controller").unwrap_or(sl), format!("v is one of {}", SCP_CONTROLLERS.join(", ")));
                        false
                    }
                    None => false,
                };
                let default = crate::scp::ScpProfile::default();
                let interrupt = if st.get("interrupt").is_some() { self.field_int("machine.scp", st, sl, "interrupt", 0, crate::periph65::SOURCES as i64 - 1).map(|v| v as u8) } else { Some(default.interrupt) };
                let bit_rate = if st.get("bit_rate").is_some() { self.field_int("machine.scp", st, sl, "bit_rate", 1_000, 1_000_000).map(|v| v as u32) } else { Some(default.bit_rate) };
                if !map.at(*crate::bus65::COMPANION_WINDOW.start()).is_some_and(|w| w.kind == crate::bus65::WindowKind::Companion) {
                    self.add("machine.scp", sl, "the machine's map has no companion window for the controller");
                }
                match (controller, interrupt, bit_rate) {
                    (true, Some(interrupt), Some(bit_rate)) => Some(crate::scp::ScpProfile { interrupt, bit_rate }),
                    _ => None,
                }
            }
            Some(_) => {
                self.add("machine.scp", at("scp"), "scp is a section, [machine.scp]");
                None
            }
            None => None,
        };
        MachineProfile { states_per_second, word_direct_a0, lsi_model, mmio, pats_state, device_select, captures, expander, power_on_ram, scp }
    }

    /// An array of strings under `t.key`, or `None` when absent.
    fn strings(&mut self, path: &str, t: &Table, line: usize, key: &str) -> Option<Vec<String>> {
        let v = t.get(key)?;
        let l = line_of(t, key).unwrap_or(line);
        match v {
            Value::Array(a) if a.iter().all(|x| x.as_str().is_some()) => Some(a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
            v => {
                self.add(format!("{path}.{key}"), l, format!("expected an array of strings, found {}", v.kind()));
                None
            }
        }
    }

    /// `[application.*]`, `[features]` and `[catalogue]` (§14.3-§14.6). `member_ids` are the
    /// file's members, which an application's `members` must name.
    fn description(&mut self, member_ids: &[String]) -> Description {
        let applications = self.applications(member_ids);
        self.features_and_catalogue(applications)
    }

    /// `[application.*]` (§14.3). `member_ids` are the file's members, which an application's
    /// `members` must name.
    fn applications(&mut self, member_ids: &[String]) -> Vec<Application> {
        let mut applications = Vec::new();
        for (id, t, line) in self.entries("application", false) {
            let path = format!("application.{id}");
            let allowed: Vec<&str> = ["members", "summary", "note"].into_iter().chain(APPLICATION_FACTS).collect();
            self.keys(&path, t, &allowed, false);
            let members = match t.get("members") {
                None => None,
                Some(_) => {
                    let l = line_of(t, "members").unwrap_or(line);
                    let list = self.strings(&path, t, line, "members");
                    if let Some(ms) = &list {
                        if ms.is_empty() {
                            self.add(format!("{path}.members"), l, "an empty member list covers nothing (leave the key out to cover every member)");
                        }
                        for (i, m) in ms.iter().enumerate() {
                            if !member_ids.contains(m) {
                                self.add(format!("{path}.members"), l, format!("no member '{m}'"));
                            } else if ms[..i].contains(m) {
                                self.add(format!("{path}.members"), l, format!("'{m}' is listed twice"));
                            }
                        }
                    }
                    list
                }
            };
            let summary = self.str_(&path, t, line, "summary", true).unwrap_or_default();
            let note = self.str_(&path, t, line, "note", false);
            if t.get("vehicle").is_none() {
                self.add(format!("{path}.vehicle"), line, "missing");
            }
            let mut facts = Vec::new();
            for e in &t.entries {
                if !APPLICATION_FACTS.contains(&e.key.as_str()) {
                    continue;
                }
                if let Some(f) = self.fact(&path, t, line, &e.key, false) {
                    if e.key == "engine" || e.key == "vehicle_def" {
                        if let Some(v) = &f.v {
                            let mut c = v.chars();
                            let ok = matches!(c.next(), Some('a'..='z' | '0'..='9')) && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
                            if !ok {
                                let what = if e.key == "engine" { "an engine" } else { "a vehicle" };
                                self.add(format!("{path}.{}", e.key), e.line, format!("{v:?} is not {what} definition id ([a-z0-9][a-z0-9.-]*)"));
                            }
                        }
                    }
                    facts.push((e.key.clone(), f));
                }
            }
            applications.push(Application { id, members, summary, note, facts });
        }
        applications
    }

    /// `[features]` and `[catalogue]` (§14.4, §14.6), after [`Walker::applications`].
    fn features_and_catalogue(&mut self, applications: Vec<Application>) -> Description {
        let mut features = Vec::new();
        if let Some((ft, fline)) = self.section("features") {
            self.keys("features", ft, &FEATURE_KEYS, false);
            for e in &ft.entries {
                if FEATURE_KEYS.contains(&e.key.as_str()) {
                    if let Some(f) = self.fact("features", ft, fline, &e.key, false) {
                        features.push((e.key.clone(), f));
                    }
                }
            }
        }
        let catalogue = match self.section("catalogue") {
            None => None,
            Some((ct, cline)) => {
                let p = "catalogue";
                self.keys(p, ct, &["family", "row", "section", "strategy_name", "catch_codes", "emulator_support", "census", "notes", "per_catch"], false);
                let family = self.str_(p, ct, cline, "family", true).unwrap_or_default();
                if !family.is_empty() && family != "EEC-IV" && family != "EEC-V" {
                    self.add("catalogue.family", line_of(ct, "family").unwrap_or(cline), format!("family is \"EEC-IV\" or \"EEC-V\", not {family:?}"));
                }
                let row = match self.int(p, ct, cline, "row", true) {
                    Some(r) if (1..=i64::from(u32::MAX)).contains(&r) => r as u32,
                    Some(_) => {
                        self.add("catalogue.row", line_of(ct, "row").unwrap_or(cline), "row is at least 1");
                        0
                    }
                    None => 0,
                };
                let section = self.str_(p, ct, cline, "section", true).unwrap_or_default();
                if !section.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) || (section.is_empty() && ct.get("section").is_some()) {
                    self.add("catalogue.section", line_of(ct, "section").unwrap_or(cline), "a section id is [a-z0-9]+");
                }
                let strategy_name = self.fact(p, ct, cline, "strategy_name", true);
                let catch_codes = self.fact(p, ct, cline, "catch_codes", true);
                let emulator_support = self.fact(p, ct, cline, "emulator_support", true);
                let census = self.str_(p, ct, cline, "census", false);
                let notes = self.strings(p, ct, cline, "notes").unwrap_or_default();
                let per_catch = self.strings(p, ct, cline, "per_catch").unwrap_or_default();
                match (strategy_name, catch_codes, emulator_support) {
                    (Some(strategy_name), Some(catch_codes), Some(emulator_support)) => Some(Catalogue { family, row, section, strategy_name, catch_codes, emulator_support, census, notes, per_catch }),
                    _ => None,
                }
            }
        };
        Description { applications, features, catalogue }
    }

    /// The members of a ledger (§4.2).
    fn ledger_members(&mut self) -> Vec<Member> {
        let mut members = Vec::new();
        for (id, t, line) in self.entries("members", true) {
            let path = format!("members.{id}");
            self.keys(&path, t, &["catch", "image", "size", "sha256", "calibration", "fingerprint", "definition_checked", "definition_differs", "bank_map", "short_bank"], true);
            let catch = self.catch(&path, t, line);
            let image = self.image(&path, t, line);
            let size = self.size(&path, t, line);
            let sha256 = self.sha256(&path, t, line, false);
            let calibration = self.str_(&path, t, line, "calibration", true).unwrap_or_default();
            if calibration.parse::<identity::CalibrationId>().is_err() && !calibration.is_empty() {
                self.add(format!("{path}.calibration"), line, "calibration is 16 hex digits");
            }
            let fingerprint = self.str_(&path, t, line, "fingerprint", true).unwrap_or_default();
            let definition_checked = self.bool_(&path, t, line, "definition_checked", true).unwrap_or(false);
            let definition_differs = self.bool_(&path, t, line, "definition_differs", false).unwrap_or(false);
            if definition_differs && definition_checked {
                self.add(format!("{path}.definition_differs"), line_of(t, "definition_differs").unwrap_or(line), "definition_differs with definition_checked = true");
            }
            let layout = self.member_layout(&path, t, line, sha256.is_some());
            let meta = self.meta(&path, t, line);
            members.push(Member { id, catch, image, size, sha256, calibration, fingerprint, definition_checked, definition_differs, layout, meta });
        }
        members
    }

    /// A member's `bank_map` (1-16 distinct banks, 0-15) and `short_bank` (one of them, the bank
    /// a 216 KB dump holds short), which need the member's sha256 (the file is found by it).
    fn member_layout(&mut self, path: &str, t: &Table, line: usize, has_sha: bool) -> Option<crate::image::BankLayout> {
        let l = line_of(t, "bank_map").unwrap_or(line);
        let map: Vec<u8> = match t.get("bank_map")? {
            Value::Array(a) => {
                let banks: Vec<Option<u8>> = a.iter().map(|v| v.as_int().filter(|b| (0..16).contains(b)).map(|b| b as u8)).collect();
                let mut seen = 0u16;
                let distinct = banks.iter().flatten().all(|&b| {
                    let fresh = seen >> b & 1 == 0;
                    seen |= 1 << b;
                    fresh
                });
                if banks.is_empty() || banks.len() > 16 || banks.iter().any(Option::is_none) || !distinct {
                    self.add(format!("{path}.bank_map"), l, "bank_map is 1-16 distinct banks 0-15, one per file slot in file order");
                    return None;
                }
                banks.into_iter().flatten().collect()
            }
            v => {
                self.add(format!("{path}.bank_map"), l, format!("expected an array of banks, found {}", v.kind()));
                return None;
            }
        };
        if !has_sha {
            self.add(format!("{path}.bank_map"), l, "a member with a bank_map needs its sha256 (the file is found by it)");
        }
        let short = match t.get("short_bank") {
            None => None,
            Some(v) => match v.as_int().filter(|b| (0..16).contains(b)).map(|b| b as u8).filter(|b| map.contains(b)) {
                Some(b) => Some(b),
                None => {
                    self.add(format!("{path}.short_bank"), line_of(t, "short_bank").unwrap_or(line), "short_bank is one of the bank_map's banks");
                    return None;
                }
            },
        };
        Some(crate::image::BankLayout { map, short })
    }

    /// The members of an EEC-V group file (§14.8).
    fn group_members(&mut self) -> Vec<GroupMember> {
        let mut members = Vec::new();
        for (id, t, line) in self.entries("members", true) {
            let path = format!("members.{id}");
            for k in ["calibration", "fingerprint", "definition_checked"] {
                if let Some(l) = line_of(t, k) {
                    self.add(format!("{path}.{k}"), l, format!("'{k}' needs an identity on 8065 code (EEC-V V3)"));
                }
            }
            self.keys(&path, t, &["catch", "image", "size", "sha256", "calibration", "fingerprint", "definition_checked"], true);
            let catch = self.catch(&path, t, line);
            let image = self.image(&path, t, line);
            let size = self.size(&path, t, line);
            let sha256 = self.sha256(&path, t, line, true).unwrap_or_default();
            let meta = self.meta(&path, t, line);
            members.push(GroupMember { id, catch, image, size, sha256, meta });
        }
        members
    }

    /// A member's `image`: a path relative to the ledger's own folder (§4.2), with no `..`
    /// component and no leading `/`.
    fn image(&mut self, path: &str, t: &Table, line: usize) -> String {
        let image = self.str_(path, t, line, "image", true).unwrap_or_default();
        if matches!(t.get("image"), Some(Value::Str(_))) && (image.is_empty() || image.starts_with('/') || image.split(['/', '\\']).any(|c| c == "..")) {
            self.add(format!("{path}.image"), line_of(t, "image").unwrap_or(line), "image is a path relative to the ledger's folder, with no '..' and no leading '/'");
        }
        image
    }

    fn catch(&mut self, path: &str, t: &Table, line: usize) -> Option<String> {
        let catch = self.str_(path, t, line, "catch", false);
        if let Some(c) = &catch {
            if c.is_empty() || !c.chars().all(|c| c.is_ascii_alphanumeric()) {
                self.add(format!("{path}.catch"), line_of(t, "catch").unwrap_or(line), "a catch code is ASCII letters and digits (leave the key out when the file name is not a catch code)");
            }
        }
        catch
    }

    fn size(&mut self, path: &str, t: &Table, line: usize) -> u64 {
        match self.int(path, t, line, "size", true) {
            Some(n) if n >= 1 => n as u64,
            Some(_) => {
                self.add(format!("{path}.size"), line_of(t, "size").unwrap_or(line), "size is at least 1 (bytes)");
                0
            }
            None => 0,
        }
    }

    fn sha256(&mut self, path: &str, t: &Table, line: usize, req: bool) -> Option<String> {
        let sha256 = self.str_(path, t, line, "sha256", req);
        if let Some(h) = &sha256 {
            if h.len() != 64 || !h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
                self.add(format!("{path}.sha256"), line, "sha256 is 64 lowercase hex digits");
            }
        }
        sha256
    }

    /// An EEC-V group file (§14.8).
    fn group_file(&mut self, source: &str, at: Where) -> Option<StrategyGroup> {
        self.head(&GROUP_SECTIONS, Form::Group);
        let (it, iline) = match self.section("identity") {
            Some(x) => x,
            None => {
                self.add("identity", 1, "missing");
                (&EMPTY_TABLE, 1)
            }
        };
        self.keys("identity", it, &["group", "strategy", "short_name"], true);
        let group = self.str_("identity", it, iline, "group", true).unwrap_or_default();
        let strategy = self.str_("identity", it, iline, "strategy", true).unwrap_or_default();
        let short_name = self.str_("identity", it, iline, "short_name", true).unwrap_or_default();
        if !group.is_empty() && group != format!("eecv-{strategy}") {
            self.add("identity.group", line_of(it, "group").unwrap_or(iline), format!("the group id is \"eecv-<strategy>\" (\"eecv-{strategy}\"), not {group:?}"));
        }
        let identity = self.meta("identity", it, iline);
        if at == Where::Library {
            self.folder_check(source, "group.toml", &strategy, it, iline);
        }
        let members = self.group_members();
        if members.is_empty() {
            self.add("members", iline, "at least one [members.<id>] is required");
        }
        let ids: Vec<String> = members.iter().map(|m| m.id.clone()).collect();
        let description = self.description(&ids);
        let origin = if at == Where::Library { Origin::Library } else { Origin::Beside };
        Some(StrategyGroup { source: source.to_string(), origin, extends: None, group, strategy, short_name, identity, members, sources: self.sources.clone(), description, tree: self.tree.clone(), shared_banks: Vec::new() })
    }

    /// An extends file (§4.21): `[identity] extends` and the Form A keys, the image's members
    /// (the §4.2 form under a strategy key, the §14.8 form under an EEC-V group id), `[sources]`
    /// and `[application.*]`. Every other section and identity key is the parent's.
    fn extends_file(&mut self, source: &str) -> Option<ExtendsFile> {
        self.head(&EXTENDS_SECTIONS, Form::Extends);
        let (it, iline) = match self.section("identity") {
            Some(x) => x,
            None => {
                self.add("identity", 1, "missing");
                (&EMPTY_TABLE, 1)
            }
        };
        let extends = self.str_("identity", it, iline, "extends", true);
        let parent = extends.clone().unwrap_or_else(|| "its parent".into());
        for k in PARENT_IDENTITY_KEYS {
            if let Some(l) = line_of(it, k) {
                self.add(format!("identity.{k}"), l, format!("an extends ledger takes its identity from {parent}"));
            }
        }
        let allowed: Vec<&str> = ["extends"].into_iter().chain(PARENT_IDENTITY_KEYS).collect();
        self.keys("identity", it, &allowed, true);
        let xline = line_of(it, "extends").unwrap_or(iline);
        let group = match extends.as_deref() {
            Some(x) => match x.strip_prefix("eecv-") {
                Some(name) => {
                    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
                        self.add("identity.extends", xline, format!("{x:?} is not an EEC-V group id (eecv-<strategy>)"));
                    }
                    true
                }
                None => {
                    match x.parse::<StrategyKey>() {
                        Ok(k) if !identity::is_current_scheme(k.scheme) => self.add("identity.extends", xline, format!("key is scheme {}; this build computes schemes {IDENTITY_SCHEME} (8061) and {IDENTITY_SCHEME_8065} (8065); regenerate", k.scheme)),
                        Ok(_) => {}
                        Err(_) => self.add("identity.extends", xline, format!("extends names a strategy key (v{IDENTITY_SCHEME}-<16 hex digits>) or an EEC-V group id (eecv-<strategy>), not {x:?}")),
                    }
                    false
                }
            },
            None => false,
        };
        let identity = self.meta("identity", it, iline);
        let members = if group { ExtendsMembers::Group(self.group_members()) } else { ExtendsMembers::Ledger(self.ledger_members()) };
        let ids = members.ids();
        if ids.is_empty() {
            self.add("members", iline, "at least one [members.<id>] is required");
        }
        let applications = self.applications(&ids);
        Some(ExtendsFile { source: source.to_string(), origin: Origin::Beside, extends: extends?, identity, members, sources: self.sources.clone(), applications, tree: self.tree.clone() })
    }

    /// The folder of a `<file>` must be named after the strategy.
    fn folder_check(&mut self, source: &str, file: &str, strategy: &str, it: &Table, iline: usize) {
        let p = Path::new(source);
        if p.file_name().is_some_and(|f| f == file) {
            let folder = p.parent().and_then(|d| d.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            if folder != strategy {
                self.add("identity.strategy", line_of(it, "strategy").unwrap_or(iline), format!("the folder is {folder:?} but the strategy is {strategy:?}; they must be equal"));
            }
        }
    }

    fn ledger(&mut self, source: &str, sig_bytes: &[u8], at: Where) -> Option<StrategyLedger> {
        self.head(&TOP_SECTIONS, Form::Ledger);

        // Identity.
        let (it, iline) = match self.section("identity") {
            Some(x) => x,
            None => {
                self.add("identity", 1, "missing");
                (&EMPTY_TABLE, 1)
            }
        };
        self.keys("identity", it, &["key", "aliases", "strategy", "name", "short_name", "signature", "reference"], true);
        let key_s = self.str_("identity", it, iline, "key", true);
        let aliases = self.strings("identity", it, iline, "aliases").unwrap_or_default();
        for a in &aliases {
            let ok = a.parse::<StrategyKey>().is_ok() || a.strip_prefix("eecv-").is_some_and(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
            if !ok || key_s.as_deref() == Some(a.as_str()) {
                self.add("identity.aliases", line_of(it, "aliases").unwrap_or(iline), format!("alias {a:?} is not another key (v3-...) or an EEC-V group id (eecv-...)"));
            }
        }
        let strategy = self.str_("identity", it, iline, "strategy", true).unwrap_or_default();
        let name = self.str_("identity", it, iline, "name", false);
        let short_name = self.str_("identity", it, iline, "short_name", true).unwrap_or_default();
        let sig_name = self.str_("identity", it, iline, "signature", false);
        let reference_id = self.str_("identity", it, iline, "reference", true);
        let identity_meta = self.meta("identity", it, iline);
        let key_line = line_of(it, "key").unwrap_or(iline);
        let key = match key_s.as_deref().map(str::parse::<StrategyKey>) {
            Some(Ok(k)) => {
                if !identity::is_current_scheme(k.scheme) {
                    self.add("identity.key", key_line, format!("key is scheme {}; this build computes schemes {IDENTITY_SCHEME} (8061) and {IDENTITY_SCHEME_8065} (8065); regenerate", k.scheme));
                }
                Some(k)
            }
            Some(Err(e)) => {
                self.add("identity.key", key_line, e);
                None
            }
            None => None,
        };
        if at == Where::Library {
            self.folder_check(source, "ledger.toml", &strategy, it, iline);
        }
        // A ledger declaring no capability may have no signature (§14.7); checked below, once
        // the capabilities are known.
        let signature = if sig_name.is_none() { None } else { match CodeSignature::from_bytes(sig_bytes) {
            Some(s) => {
                if key.is_some_and(|k| k != s.key) || s.name != strategy {
                    self.add(
                        "identity.signature",
                        line_of(it, "signature").unwrap_or(iline),
                        format!("{} is the signature of {} ({}), not of this ledger's key and strategy", sig_name.as_deref().unwrap_or("the signature"), s.name, s.key),
                    );
                }
                Some(s)
            }
            None => {
                self.add("identity.signature", line_of(it, "signature").unwrap_or(iline), format!("{} is not a code signature", sig_name.as_deref().unwrap_or("the signature")));
                None
            }
        } };

        // Members.
        let members = self.ledger_members();
        if members.is_empty() {
            self.add("members", iline, "at least one [members.<id>] is required");
        }
        let reference = match &reference_id {
            Some(r) => match members.iter().position(|m| &m.id == r) {
                Some(i) => {
                    if members[i].sha256.is_none() {
                        self.add(format!("members.{r}.sha256"), members[i].meta.line, "the reference member needs a sha256");
                    }
                    if members[i].definition_differs {
                        self.add(format!("members.{r}.definition_differs"), members[i].meta.line, "definition_differs on the reference member");
                    }
                    i
                }
                None => {
                    self.add("identity.reference", line_of(it, "reference").unwrap_or(iline), format!("no member '{r}'"));
                    0
                }
            },
            None => 0,
        };

        // Vehicles, features and the catalogue entry (§14).
        let member_ids: Vec<String> = members.iter().map(|m| m.id.clone()).collect();
        let description = self.description(&member_ids);

        // Ids of every kind, for references.
        let ids = |w: &Walker, kind: &str| -> Vec<String> { w.section(kind).map(|(t, _)| t.entries.iter().map(|e| e.key.clone()).collect()).unwrap_or_default() };
        let axis_ids = ids(self, "axis");
        let table_ids = ids(self, "table");
        let function_ids = ids(self, "function");
        let scalar_ids = ids(self, "scalar");
        let flag_ids = ids(self, "flag");
        let ram_ids = ids(self, "ram");
        let relation_ids = ids(self, "relation");
        let signal_ids = ids(self, "signals");
        let exists = |r: &str| -> bool {
            let Some((kind, id)) = r.split_once('.') else { return false };
            let list = match kind {
                "axis" => &axis_ids,
                "table" => &table_ids,
                "function" => &function_ids,
                "scalar" => &scalar_ids,
                "flag" => &flag_ids,
                "ram" => &ram_ids,
                "relation" => &relation_ids,
                "signal" => &signal_ids,
                _ => return false,
            };
            list.iter().any(|x| x == id)
        };

        // Axes.
        let mut axes: Vec<AxisEntry> = Vec::new();
        for (id, t, line) in self.entries("axis", false) {
            let path = format!("axis.{id}");
            self.keys(&path, t, &["name", "unit", "values", "source"], true);
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let unit = self.str_(&path, t, line, "unit", true).unwrap_or_default();
            let values = match t.get("values").map(Value::as_f64_vec) {
                Some(Some(v)) if v.len() >= 2 && v.windows(2).all(|w| w[1] > w[0]) => v,
                Some(_) => {
                    self.add(format!("{path}.values"), line_of(t, "values").unwrap_or(line), "values are at least 2 numbers, strictly ascending");
                    Vec::new()
                }
                None => {
                    self.add(format!("{path}.values"), line, "missing");
                    Vec::new()
                }
            };
            let source = self.str_(&path, t, line, "source", false);
            if let Some(s) = &source {
                if !(s.starts_with("function.") || s.starts_with("ram.")) || !exists(s) {
                    self.add(format!("{path}.source"), line_of(t, "source").unwrap_or(line), format!("{s:?} names no function or ram entry"));
                }
            }
            let meta = self.meta(&path, t, line);
            axes.push(AxisEntry { id, axis: Axis { name, unit, labels: values }, source, meta });
        }

        // Tables.
        let mut tables: Vec<TableEntry> = Vec::new();
        for (id, t, line) in self.entries("table", false) {
            let path = format!("table.{id}");
            self.entry_keys(&path, t, &["addr", "name", "group", "signed", "scale", "unit", "decimals", "rows", "cols", "used_when", "xdf_title"]);
            let Addr { bank, addr } = self.cal_addr(&path, t, line, "addr", true).unwrap_or(Addr::plain(0));
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let group = self.group(&path, t, line);
            let signed = self.bool_(&path, t, line, "signed", true).unwrap_or(false);
            let scale = self.scale(&path, t, line, "scale", true).unwrap_or(1.0);
            let unit = self.str_(&path, t, line, "unit", true).unwrap_or_default();
            let decimals = self.decimals(&path, t, line, "decimals");
            let axis = |w: &mut Walker, key: &str| -> (String, Axis) {
                let a = w.str_(&path, t, line, key, true).unwrap_or_default();
                match axes.iter().find(|x| x.id == a) {
                    Some(x) => (a, x.axis.clone()),
                    None => {
                        if !a.is_empty() {
                            w.add(format!("{path}.{key}"), line_of(t, key).unwrap_or(line), format!("no axis '{a}'"));
                        }
                        (a, Axis { name: String::new(), unit: String::new(), labels: Vec::new() })
                    }
                }
            };
            let (rows, row_axis) = axis(self, "rows");
            let (cols, col_axis) = axis(self, "cols");
            let used_when = self.str_(&path, t, line, "used_when", true).unwrap_or_default();
            let xdf_title = self.str_(&path, t, line, "xdf_title", false);
            let meta = self.meta(&path, t, line);
            if let Some(o) = tables.iter().find(|o| o.def.addr == addr && o.def.bank == bank) {
                let other = o.id.clone();
                self.add(format!("{path}.addr"), line_of(t, "addr").unwrap_or(line), format!("table.{other} is also at {}", Addr { bank, addr }));
            }
            let notes = meta.note.clone().unwrap_or_default();
            let def = TableDef { name, addr, bank, group, signed, scale, unit, decimals, rows: row_axis, cols: col_axis, used_when, notes };
            tables.push(TableEntry { id, def, rows, cols, xdf_title, meta });
        }

        // Functions.
        let mut functions: Vec<FunctionEntry> = Vec::new();
        for (id, t, line) in self.entries("function", false) {
            let path = format!("function.{id}");
            self.entry_keys(
                &path,
                t,
                &[
                    "addr", "name", "group", "width", "x_signed", "y_signed", "x_name", "x_scale", "x_unit", "y_scale", "y_unit", "y_decimals", "definition", "role", "axes", "x_si", "y_si",
                    "reference", "xdf_title",
                ],
            );
            let Addr { bank, addr } = self.cal_addr(&path, t, line, "addr", true).unwrap_or(Addr::plain(0));
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let group = self.group(&path, t, line);
            let width = self.width(&path, t, line, "width", true).unwrap_or(Width::Byte);
            let x_signed = self.bool_(&path, t, line, "x_signed", true).unwrap_or(false);
            let y_signed = self.bool_(&path, t, line, "y_signed", true).unwrap_or(false);
            let x_name = self.str_(&path, t, line, "x_name", true).unwrap_or_default();
            let x_scale = self.scale(&path, t, line, "x_scale", true).unwrap_or(1.0);
            let x_unit = self.str_(&path, t, line, "x_unit", true).unwrap_or_default();
            let y_scale = self.scale(&path, t, line, "y_scale", true).unwrap_or(1.0);
            let y_unit = self.str_(&path, t, line, "y_unit", true).unwrap_or_default();
            let y_decimals = self.decimals(&path, t, line, "y_decimals");
            let definition = self.bool_(&path, t, line, "definition", false).unwrap_or(true);
            let role = self.str_(&path, t, line, "role", false);
            if let Some(r) = &role {
                if crate::defs::curve_role(r).is_none() {
                    self.add(format!("{path}.role"), line_of(t, "role").unwrap_or(line), format!("{r:?} is not a hardware curve role"));
                }
            }
            let axes_v = match self.str_(&path, t, line, "axes", role.is_some()).as_deref() {
                None => None,
                Some("as_role") => Some(Axes::AsRole),
                Some("inverse") => Some(Axes::Inverse),
                Some("through_input_network") => Some(Axes::ThroughInputNetwork),
                Some(o) => {
                    self.add(format!("{path}.axes"), line_of(t, "axes").unwrap_or(line), format!("axes is as_role, inverse or through_input_network, not {o:?}"));
                    None
                }
            };
            let si = |w: &mut Walker, key: &str, display: &str| -> Option<String> {
                let s = w.str_(&path, t, line, key, false);
                let l = line_of(t, key).unwrap_or(line);
                match &s {
                    Some(u) if unit_si(u).is_none() => w.add(format!("{path}.{key}"), l, format!("unit {u:?} is not one the loader knows")),
                    None if role.is_some() && unit_si(display).is_none() => {
                        w.add(format!("{path}.{key}"), line, format!("the display unit {display:?} is not one the loader knows, so a curve with a role needs {key}"))
                    }
                    _ => {}
                }
                s
            };
            let x_si = si(self, "x_si", &x_unit);
            let y_si = si(self, "y_si", &y_unit);
            let reference = match t.get("reference") {
                None => None,
                Some(v) => {
                    let l = line_of(t, "reference").unwrap_or(line);
                    let max = if width == Width::Byte { 255 } else { 65535 };
                    let pairs: Option<Vec<(u16, u16)>> = match v {
                        Value::Array(a) => a
                            .iter()
                            .map(|p| match p {
                                Value::Array(xy) if xy.len() == 2 => match (&xy[0], &xy[1]) {
                                    (Value::Int(x), Value::Int(y)) if (0..=max).contains(x) && (0..=max).contains(y) => Some((*x as u16, *y as u16)),
                                    _ => None,
                                },
                                _ => None,
                            })
                            .collect(),
                        _ => None,
                    };
                    match pairs {
                        Some(p) if p.len() >= 2 => Some(p),
                        _ => {
                            self.add(format!("{path}.reference"), l, format!("reference is at least 2 [x, y] pairs of unsigned integers 0-{max}"));
                            None
                        }
                    }
                }
            };
            if role.is_some() && reference.is_none() && t.get("reference").is_none() {
                self.add(format!("{path}.reference"), line, "a curve with a role needs its reference pairs");
            }
            let xdf_title = self.str_(&path, t, line, "xdf_title", false);
            let meta = self.meta(&path, t, line);
            if let Some(o) = functions.iter().find(|o| o.def.addr == addr && o.def.bank == bank) {
                let other = o.id.clone();
                self.add(format!("{path}.addr"), line_of(t, "addr").unwrap_or(line), format!("function.{other} is also at {}", Addr { bank, addr }));
            }
            let def = FuncDef { name, addr, bank, group, width, x_signed, y_signed, x_scale, x_name, x_unit, y_scale, y_unit, y_decimals };
            functions.push(FunctionEntry { id, def, definition, role, axes: axes_v, x_si, y_si, reference, xdf_title, meta });
        }

        // Scalars.
        let mut scalars = Vec::new();
        for (id, t, line) in self.entries("scalar", false) {
            let path = format!("scalar.{id}");
            self.entry_keys(&path, t, &["name", "addr", "region", "width", "signed", "count", "scale", "unit", "reference", "value", "raw", "xdf_title"]);
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let value = match t.get("value") {
                None => None,
                Some(v) => match v.as_f64() {
                    Some(f) => Some(f),
                    None => {
                        self.add(format!("{path}.value"), line_of(t, "value").unwrap_or(line), "value is a number");
                        None
                    }
                },
            };
            let has_addr = t.get("addr").is_some() || value.is_none();
            let at = self.cal_addr(&path, t, line, "addr", value.is_none());
            let (bank, addr) = (at.and_then(|a| a.bank), at.map(|a| a.addr));
            let region = match self.str_(&path, t, line, "region", false).as_deref() {
                None | Some("calibration") => Region::Calibration,
                Some("code") => Region::Code,
                Some(o) => {
                    self.add(format!("{path}.region"), line_of(t, "region").unwrap_or(line), format!("region is \"calibration\" or \"code\", not {o:?}"));
                    Region::Calibration
                }
            };
            let width = self.width(&path, t, line, "width", has_addr);
            let signed = self.bool_(&path, t, line, "signed", has_addr).unwrap_or(false);
            let count = match self.int(&path, t, line, "count", false) {
                None => 1,
                Some(n) if n >= 1 => n as usize,
                Some(_) => {
                    self.add(format!("{path}.count"), line_of(t, "count").unwrap_or(line), "count is at least 1");
                    1
                }
            };
            let scale = self.scale(&path, t, line, "scale", has_addr);
            let unit = self.str_(&path, t, line, "unit", has_addr);
            let reference = match t.get("reference") {
                None => None,
                Some(Value::Int(i)) if count == 1 => Some(vec![*i]),
                Some(Value::Array(a)) if a.len() == count && a.iter().all(|v| matches!(v, Value::Int(_))) => Some(a.iter().map(|v| if let Value::Int(i) = v { *i } else { 0 }).collect()),
                Some(_) => {
                    self.add(format!("{path}.reference"), line_of(t, "reference").unwrap_or(line), format!("reference is an integer, or an array of count ({count}) integers"));
                    None
                }
            };
            let raw = self.int(&path, t, line, "raw", false);
            let xdf_title = self.str_(&path, t, line, "xdf_title", false);
            let meta = self.meta(&path, t, line);
            scalars.push(ScalarEntry { id, name, addr, bank, region, width, signed, count, scale, unit, reference, value, raw, xdf_title, meta });
        }

        // Flags.
        let mut flags = Vec::new();
        for (id, t, line) in self.entries("flag", false) {
            let path = format!("flag.{id}");
            self.keys(&path, t, &["name", "addr", "bit", "reference", "xdf_title"], true);
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let Addr { bank, addr } = self.cal_addr(&path, t, line, "addr", true).unwrap_or(Addr::plain(0));
            let bit = self.bit(&path, t, line, true).unwrap_or(0);
            let reference = match self.int(&path, t, line, "reference", false) {
                None => None,
                Some(v @ (0 | 1)) => Some(v as u8),
                Some(_) => {
                    self.add(format!("{path}.reference"), line, "reference is 0 or 1");
                    None
                }
            };
            let xdf_title = self.str_(&path, t, line, "xdf_title", false);
            let meta = self.meta(&path, t, line);
            flags.push(FlagEntry { id, name, addr, bank, bit, reference, xdf_title, meta });
        }

        // RAM (two passes: sums refer to other entries).
        let mut ram: Vec<RamEntry> = Vec::new();
        let ram_tables = self.entries("ram", false);
        // (index in `ram`, the [id, k] terms, line)
        let mut sums: Vec<PendingSum> = Vec::new();
        for (id, t, line) in ram_tables {
            let path = format!("ram.{id}");
            self.keys(&path, t, &["name", "addr", "bit", "width", "signed", "count", "flag", "scale", "unit", "sum", "bits"], true);
            let name = self.str_(&path, t, line, "name", true).unwrap_or_default();
            let is_sum = t.get("sum").is_some();
            let is_bit = t.get("bit").is_some();
            let flag = self.bool_(&path, t, line, "flag", false).unwrap_or(false);
            let count = match self.int(&path, t, line, "count", false) {
                None => 1,
                Some(n) if n >= 1 => n as usize,
                Some(_) => {
                    self.add(format!("{path}.count"), line_of(t, "count").unwrap_or(line), "count is at least 1");
                    1
                }
            };
            let loc = if is_sum {
                if t.get("addr").is_some() || is_bit || t.get("width").is_some() {
                    self.add(format!("{path}.sum"), line, "a sum has no addr, bit or width");
                }
                let l = line_of(t, "sum").unwrap_or(line);
                let terms: Option<Vec<(String, i64)>> = match t.get("sum") {
                    Some(Value::Array(a)) if !a.is_empty() => a
                        .iter()
                        .map(|p| match p {
                            Value::Array(x) if x.len() == 2 => match (&x[0], &x[1]) {
                                (Value::Str(s), Value::Int(k)) => Some((s.clone(), *k)),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect(),
                    _ => None,
                };
                match terms {
                    Some(terms) => sums.push((ram.len(), terms, l)),
                    None => self.add(format!("{path}.sum"), l, "sum is an array of [\"<ram id>\", k]"),
                }
                RamLoc::Sum(Vec::new())
            } else {
                let addr = self.addr(&path, t, line, "addr", true).unwrap_or(0);
                if is_bit {
                    let bit = self.bit(&path, t, line, true).unwrap_or(0);
                    RamLoc::Bit { addr, bit }
                } else {
                    let width = self.width(&path, t, line, "width", true).unwrap_or(Width::Byte);
                    let signed = self.bool_(&path, t, line, "signed", true).unwrap_or(false);
                    RamLoc::Value { addr, width, signed, flag }
                }
            };
            let needs_scale = !(is_bit || flag);
            let scale = self.scale(&path, t, line, "scale", needs_scale);
            let unit = self.str_(&path, t, line, "unit", needs_scale);
            let meta = self.meta(&path, t, line);
            let bits = self.ram_bits(&path, t, line, &loc);
            ram.push(RamEntry { id, name, loc, count, scale, unit, meta, bits });
        }
        for (i, terms, l) in sums {
            let path = format!("ram.{}", ram[i].id);
            let mut out = Vec::new();
            for (id, k) in terms {
                match ram.iter().find(|r| r.id == id).map(|r| r.loc.clone()) {
                    Some(RamLoc::Value { addr, width, signed, flag: false }) => out.push(SumTerm { id, k, addr, width, signed }),
                    Some(_) => self.add(format!("{path}.sum"), l, format!("ram.{id} is not a plain value")),
                    None => self.add(format!("{path}.sum"), l, format!("no ram entry '{id}'")),
                }
            }
            ram[i].loc = RamLoc::Sum(out);
        }

        // Relations.
        let mut relations = Vec::new();
        for (id, t, line) in self.entries("relation", false) {
            let path = format!("relation.{id}");
            self.keys(&path, t, &["kind", "tables", "a", "b", "weight", "full"], true);
            let kind = self.str_(&path, t, line, "kind", true).unwrap_or_default();
            if kind != "blend" {
                self.add(format!("{path}.kind"), line, "kind is \"blend\"");
            }
            let tl: Vec<String> = match t.get("tables") {
                Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
                _ => {
                    self.add(format!("{path}.tables"), line, "tables is an array of table ids");
                    Vec::new()
                }
            };
            let a = self.str_(&path, t, line, "a", true).unwrap_or_default();
            let b = self.str_(&path, t, line, "b", true).unwrap_or_default();
            for (k, x) in tl.iter().map(|x| ("tables", x)).chain([("a", &a), ("b", &b)]) {
                if !table_ids.contains(x) {
                    self.add(format!("{path}.{k}"), line_of(t, k).unwrap_or(line), format!("no table '{x}'"));
                }
            }
            let weight = self.str_(&path, t, line, "weight", true).unwrap_or_default();
            if !(weight.starts_with("ram.") && exists(&weight)) {
                self.add(format!("{path}.weight"), line_of(t, "weight").unwrap_or(line), format!("{weight:?} names no ram entry"));
            }
            for (k, x) in [("a", &a), ("b", &b)] {
                if table_ids.contains(x) && !tl.contains(x) {
                    self.add(format!("{path}.{k}"), line_of(t, k).unwrap_or(line), format!("{k} = '{x}' is not in tables"));
                }
            }
            let full = match self.int(&path, t, line, "full", true) {
                Some(n) if n >= 1 => n,
                Some(_) => {
                    self.add(format!("{path}.full"), line_of(t, "full").unwrap_or(line), "full is at least 1");
                    1
                }
                None => 1,
            };
            let meta = self.meta(&path, t, line);
            relations.push(Relation { id, kind, tables: tl, a, b, weight, full, meta });
        }

        // Signals.
        let mut signals: Vec<Signal> = Vec::new();
        if let Some((st, _)) = self.section("signals") {
            for e in &st.entries {
                let path = format!("signal.{}", e.key);
                if !is_id(&e.key, false) {
                    self.add(&path, e.line, "signal names match [a-z][a-z0-9_]*");
                }
                let Value::Table(t) = &e.value else {
                    self.add(&path, e.line, "a signal is an inline table { pin, display, aliases, label, src }");
                    continue;
                };
                for (k, plan) in RESERVED_SIGNAL_KEYS {
                    if t.get(k).is_some() {
                        self.add(format!("{path}.{k}"), e.line, format!("'{k}' is reserved ({plan})"));
                    }
                }
                let allowed: Vec<&str> = ["pin", "display", "aliases", "connector", "label", "src", "conflict", "note", "class", "open", "short_ground", "short_vref", "expect"].into_iter().collect();
                for x in &t.entries {
                    if !allowed.contains(&x.key.as_str()) && !RESERVED_SIGNAL_KEYS.iter().any(|(k, _)| *k == x.key) {
                        self.add(format!("{path}.{}", x.key), e.line, format!("unknown key '{}'", x.key));
                    }
                }
                let pin_s = self.str_(&path, t, e.line, "pin", true);
                let pin = match pin_s.as_deref().map(Pin::parse) {
                    // An input may also be a bit of an 8065 device or companion window (V4g: FTE1's
                    // fuel pump monitor at 0x0F30), which the bus answers from its input ports.
                    // Or a bit of the switch inputs an 8065's expander returns in LSI B (0x0017).
                    Some(Ok(Pin::PortIn { addr, .. })) if !crate::bus::EXT_IO.contains(&addr) && !crate::bus65::WINDOW_SPACE.contains(&addr) && addr != crate::bus65::LSI_B => {
                        self.add(format!("{path}.pin"), e.line, "port_in pins are in the external I/O range 0x0900-0x09FF, an 8065 window 0x0400-0x1FFF, or the expander's switch inputs 0x0017");
                        None
                    }
                    Some(Ok(Pin::PortOut { addr, .. })) if !crate::bus::EXT_IO.contains(&addr) => {
                        self.add(format!("{path}.pin"), e.line, "port pins are in the external I/O range 0x0900-0x09FF");
                        None
                    }
                    Some(Ok(p)) => Some(p),
                    Some(Err(err)) => {
                        self.add(format!("{path}.pin"), e.line, err);
                        None
                    }
                    None => None,
                };
                let display = self.str_(&path, t, e.line, "display", false);
                let aliases = match t.get("aliases") {
                    None => Vec::new(),
                    Some(Value::Array(a)) if a.iter().all(|v| v.as_str().is_some()) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
                    Some(_) => {
                        self.add(format!("{path}.aliases"), e.line, "aliases is an array of names");
                        Vec::new()
                    }
                };
                let label = match self.str_(&path, t, e.line, "label", true) {
                    Some(s) => self.label_value(&format!("{path}.label"), e.line, &s).unwrap_or(Label::Unknown),
                    None => Label::Unknown,
                };
                let src = self.str_(&path, t, e.line, "src", false);
                if src.is_none() && label != Label::Unknown && t.get("label").is_some() {
                    self.add(format!("{path}.src"), e.line, format!("{} needs a src", label.as_str()));
                }
                if let Some(s) = &src {
                    self.check_src(&path, e.line, s);
                }
                let conflict = self.str_(&path, t, e.line, "conflict", false);
                let note = self.str_(&path, t, e.line, "note", false);
                // The connector pin (V4h): a number with its own label and source.
                let connector = match t.get("connector") {
                    None => None,
                    Some(Value::Table(c)) => {
                        for k in c.entries.iter().map(|x| x.key.as_str()).filter(|k| !["pin", "label", "src"].contains(k)) {
                            self.add(format!("{path}.connector.{k}"), e.line, format!("unknown key '{k}' (connector is {{ pin, label, src }})"));
                        }
                        let pin = c.get("pin").and_then(Value::as_int).filter(|n| (1..=crate::connector::MAX_PINS as i64).contains(n));
                        let label = c.get("label").and_then(Value::as_str).and_then(|l| self.label_value(&format!("{path}.connector.label"), e.line, l));
                        let csrc = c.get("src").and_then(Value::as_str).map(str::to_string);
                        if let Some(s) = &csrc {
                            self.check_src(&format!("{path}.connector"), e.line, s);
                        }
                        match (pin, label, csrc) {
                            (Some(pin), Some(label), Some(src)) => Some(ConnectorPin { pin: pin as u16, label, src }),
                            _ => {
                                self.add(format!("{path}.connector"), e.line, format!("connector is {{ pin = 1-{}, label, src }}", crate::connector::MAX_PINS));
                                None
                            }
                        }
                    }
                    Some(_) => {
                        self.add(format!("{path}.connector"), e.line, "connector is { pin, label, src }");
                        None
                    }
                };
                if let Some(c) = &connector {
                    if let Some(other) = signals.iter().find(|s: &&Signal| s.connector.as_ref().is_some_and(|o| o.pin == c.pin)) {
                        self.add(format!("{path}.connector"), e.line, format!("pin {} is signal.{}'s too", c.pin, other.name));
                    }
                }
                let wiring = pin.and_then(|pin| self.signal_wiring(&path, t, e.line, pin));
                if let Some(pin) = pin {
                    signals.push(Signal { name: e.key.clone(), pin, display, aliases, connector, wiring, meta: Meta { label, src, field_labels: Vec::new(), conflict, note, line: e.line } });
                }
            }
        }
        // Injectors: inj1…injN with no gaps.
        let mut injs: Vec<u32> = signals.iter().filter_map(|s| s.name.strip_prefix("inj").and_then(|n| n.parse().ok())).collect();
        injs.sort_unstable();
        if injs.iter().enumerate().any(|(i, n)| *n != i as u32 + 1) {
            let line = self.section("signals").map_or(1, |(_, l)| l);
            self.add("signals", line, format!("injector signals are numbered inj1…injN with no gaps, found {}", injs.iter().map(|n| format!("inj{n}")).collect::<Vec<_>>().join(", ")));
        }

        // Profile: the capability list and KAM.
        let (pt, pline) = match self.section("profile") {
            Some(x) => x,
            None => {
                self.add("profile", 1, "missing");
                (&EMPTY_TABLE, 1)
            }
        };
        self.keys("profile", pt, &["capabilities", "kam", "pats"], false);
        let mut capabilities: Vec<Capability> = Vec::new();
        let cl = line_of(pt, "capabilities").unwrap_or(pline);
        match pt.get("capabilities") {
            Some(Value::Array(a)) => {
                for v in a {
                    let Some(s) = v.as_str() else {
                        self.add("profile.capabilities", cl, "capabilities is an array of names");
                        continue;
                    };
                    if let Some((_, plan)) = RESERVED_CAPABILITIES.iter().find(|(n, _)| *n == s) {
                        self.add(format!("capability.{s}"), cl, format!("'{s}' is reserved ({plan})"));
                    } else {
                        match Capability::parse(s) {
                            Some(c) if capabilities.contains(&c) => self.add(format!("capability.{s}"), cl, "listed twice"),
                            Some(c) => capabilities.push(c),
                            None => self.add(format!("capability.{s}"), cl, format!("unknown capability '{s}'")),
                        }
                    }
                }
            }
            Some(v) => self.add("profile.capabilities", cl, format!("expected an array, found {}", v.kind())),
            None => self.add("profile.capabilities", pline, "missing"),
        }
        // A ledger whose only capability is dcl needs no signature either (§4.19): the DCL gate
        // reads only the verified ledger, and a signature would make it a related candidate.
        if sig_name.is_none() && capabilities.iter().any(|c| *c != Capability::Dcl) {
            self.add("identity.signature", iline, "missing: a ledger that declares a capability other than dcl needs its code signature");
        }
        let kam = match self.field("profile", pt, pline, "kam", false) {
            None => None,
            Some(f) => {
                let l = line_of(pt, "kam").unwrap_or(pline);
                let ranges: Vec<String> = match &f.v {
                    Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
                    _ => Vec::new(),
                };
                if ranges.is_empty() {
                    if f.v.is_some() {
                        self.add("profile.kam", l, "v is an array of address ranges \"0xHHHH..0xHHHH\"");
                    }
                    None
                } else {
                    let mut parsed = Vec::new();
                    for r in &ranges {
                        match r.split_once("..").map(|(a, b)| (Addr::parse(a), Addr::parse(b))) {
                            Some((Ok(a), Ok(b))) if a.bank.is_none() && b.bank.is_none() && a.addr <= b.addr => parsed.push(a.addr..=b.addr),
                            _ => self.add("profile.kam", l, format!("{r:?} is not \"0xHHHH..0xHHHH\" (inclusive, ascending)")),
                        }
                    }
                    if parsed.len() != ranges.len() {
                        None
                    } else {
                        let kam = Kam::new(parsed);
                        if kam.is_none() {
                            self.add("profile.kam", l, format!("the ranges are ascending, apart from each other, and at most {MAX_KAM_RANGES}"));
                        }
                        kam
                    }
                }
            }
        };

        // [profile.pats]: the immobiliser and the route that satisfies it (eec-v.md §3.7).
        let pats_section = match pt.get("pats") {
            Some(Value::Table(t)) if !t.is_inline() => Some((t, line_of(pt, "pats").unwrap_or(pline))),
            Some(_) => {
                self.add("profile.pats", line_of(pt, "pats").unwrap_or(pline), "pats is a section, [profile.pats]");
                None
            }
            None => None,
        };
        let pats_fields = pats_section.map(|(t, l)| {
            self.keys("profile.pats", t, &["route", "immobilised", "switch", "off", "balance", "query", "ok", "wrong", "none"], false);
            let route = match self.field("profile.pats", t, l, "route", true).and_then(|f| f.v) {
                Some(Value::Str(s)) => match PatsRoute::parse(&s) {
                    Some(r) => Some(r),
                    None => {
                        self.add("profile.pats.route", line_of(t, "route").unwrap_or(l), format!("route is \"variant\", \"state\", \"switch\" or \"module\", not {s:?}"));
                        None
                    }
                },
                Some(_) => {
                    self.add("profile.pats.route", line_of(t, "route").unwrap_or(l), "route is a string");
                    None
                }
                None => None,
            };
            let immobilised = self.str_("profile.pats", t, l, "immobilised", false).and_then(|r| {
                let id = r.strip_prefix("ram.").filter(|_| exists(&r)).map(str::to_string);
                if id.is_none() {
                    self.add("profile.pats.immobilised", line_of(t, "immobilised").unwrap_or(l), format!("{r:?} names no ram entry"));
                }
                id
            });
            let switch = self.str_("profile.pats", t, l, "switch", false).and_then(|r| {
                let id = r.strip_prefix("scalar.").filter(|_| exists(&r)).map(str::to_string);
                if id.is_none() {
                    self.add("profile.pats.switch", line_of(t, "switch").unwrap_or(l), format!("{r:?} names no scalar"));
                }
                id
            });
            let off = if t.get("off").is_some() { self.field_int("profile.pats", t, l, "off", 0, 255).map(|v| v as u8) } else { None };
            let balance = match t.get("balance") {
                None => None,
                Some(_) => match self.field("profile.pats", t, l, "balance", false).and_then(|f| f.v.as_ref().and_then(Value::as_str).map(str::to_string)) {
                    Some(s) => match crate::addr::Addr::parse(&s) {
                        Ok(a) => Some(a),
                        Err(e) => {
                            self.add("profile.pats.balance", line_of(t, "balance").unwrap_or(l), format!("v: {e}"));
                            None
                        }
                    },
                    None => {
                        self.add("profile.pats.balance", line_of(t, "balance").unwrap_or(l), "v is an address, [bank:]0xHHHH");
                        None
                    }
                },
            };
            // Route "module": the query's first bytes and the module's answers.
            let query = match t.get("query").and_then(|_| self.field("profile.pats", t, l, "query", true)) {
                Some(FieldB { v: Some(Value::Array(a)), .. }) => {
                    let bytes: Vec<u8> = a.iter().filter_map(|v| if let Value::Int(i) = v { u8::try_from(*i).ok() } else { None }).collect();
                    if bytes.len() != a.len() || bytes.is_empty() || bytes.len() > MAX_PATS_QUERY {
                        self.add("profile.pats.query", line_of(t, "query").unwrap_or(l), format!("v is an array of 1 to {MAX_PATS_QUERY} bytes"));
                        None
                    } else {
                        Some(bytes)
                    }
                }
                Some(_) => {
                    self.add("profile.pats.query", line_of(t, "query").unwrap_or(l), format!("v is an array of 1 to {MAX_PATS_QUERY} bytes"));
                    None
                }
                None => None,
            };
            let byte = |w: &mut Walker, k: &str| if t.get(k).is_some() { w.field_int("profile.pats", t, l, k, 0, 255).map(|v| v as u8) } else { None };
            let answers = (byte(self, "ok"), byte(self, "wrong"), byte(self, "none"));
            (l, route, immobilised, switch, off, balance, query, answers)
        });

        // Mapping sections: check every line names an entry of the right kind.
        let reading_flags: Vec<&str> = READING_ROLES.iter().filter(|r| r.1 == RoleKind::Flag).map(|r| r.0).collect();
        let readings = self.mapping("readings", &READING_ROLES.map(|r| (r.0, "ram")), &RATIO_LEARNING_KEYS, &reading_flags, &exists);
        let phase_roles: Vec<(&'static str, &str)> = PHASE_ROLES.iter().chain(PHASE_OPTIONAL_ROLES.iter()).copied().collect();
        let phase_map = self.mapping("phase", &phase_roles, &["chain", "predicates"], &[], &exists);
        let phase_chain = self.phase_items("chain", "reason", &CHAIN_REASONS, &exists);
        let phase_predicates = self.phase_items("predicates", "test", &PHASE_PREDICATES, &exists);
        // [self_test]
        let (stt, stline) = self.section("self_test").unwrap_or((&EMPTY_TABLE, 1));
        self.keys("self_test", stt, &["sto", "sti", "sti_grounded_counts", "mil", "code_table", "stored_codes", "stored_layout", "stored_record_bytes", "stored_mask", "stored_count", "code_format", "vip", "fast_digit_order", "prompt", "link", "koer_switches"], false);
        let st_link = match stt.get("link") {
            Some(Value::Table(lt)) => self.self_test_link(lt, line_of(stt, "link").unwrap_or(stline)),
            Some(_) => {
                self.add("self_test.link", line_of(stt, "link").unwrap_or(stline), "link is a table: [self_test.link]");
                None
            }
            None => None,
        };
        let st_ref = |w: &mut Walker, key: &str, kind: &str| -> Option<String> {
            let r = w.str_("self_test", stt, stline, key, false)?;
            if !(r.starts_with(&format!("{kind}.")) && exists(&r)) {
                w.add(format!("self_test.{key}"), line_of(stt, key).unwrap_or(stline), format!("{r:?} names no {kind} entry"));
                return None;
            }
            Some(r[kind.len() + 1..].to_string())
        };
        let st_sto = st_ref(self, "sto", "signal");
        let st_sti = st_ref(self, "sti", "signal");
        let st_mil = st_ref(self, "mil", "signal");
        let st_code_table = st_ref(self, "code_table", "scalar");
        let st_stored = st_ref(self, "stored_codes", "ram");
        let st_vip = st_ref(self, "vip", "ram");
        // The stored codes' layout and format (EEC-V V4f): bits and decimal unless given.
        let st_str = |w: &mut Walker, key: &str, allowed: &[&str]| -> Option<String> {
            let v = w.field("self_test", stt, stline, key, false)?.v.as_ref().and_then(Value::as_str).map(str::to_string);
            match v {
                Some(v) if allowed.contains(&v.as_str()) => Some(v),
                _ => {
                    w.add(format!("self_test.{key}"), line_of(stt, key).unwrap_or(stline), format!("v is one of {}", allowed.join(", ")));
                    None
                }
            }
        };
        let st_layout = st_str(self, "stored_layout", &["bits", "records"]);
        let st_format = st_str(self, "code_format", &["decimal", "obd2", "bcd"]);
        let st_record_bytes = if stt.get("stored_record_bytes").is_some() { self.field_int("self_test", stt, stline, "stored_record_bytes", 1, 8) } else { None };
        let st_mask = if stt.get("stored_mask").is_some() { self.field_int("self_test", stt, stline, "stored_mask", 1, 255) } else { None };
        let st_count = if stt.get("stored_count").is_some() { self.field_int("self_test", stt, stline, "stored_count", 1, 0xFFFF) } else { None };
        let records = st_layout.as_deref() == Some("records");
        if records != (st_record_bytes.is_some() && st_mask.is_some()) || st_record_bytes.is_some() != st_mask.is_some() {
            self.add("self_test.stored_layout", line_of(stt, "stored_layout").unwrap_or(stline), "stored_record_bytes and stored_mask go with stored_layout \"records\", both of them");
        }
        let st_sti_counts = if stt.get("sti_grounded_counts").is_some() { self.field_int("self_test", stt, stline, "sti_grounded_counts", 0, 1023) } else { None };
        // The fast block's digit order: a permutation of 1, 2, 3.
        let st_order: Option<[u8; 3]> = match self.field("self_test", stt, stline, "fast_digit_order", false) {
            None => None,
            Some(f) => match &f.v {
                Some(Value::Array(a)) if a.len() == 3 && (1..=3).all(|d| a.iter().filter(|v| matches!(v, Value::Int(i) if *i == d)).count() == 1) => {
                    let d = |i: usize| if let Value::Int(v) = a[i] { v as u8 } else { 0 };
                    Some([d(0), d(1), d(2)])
                }
                _ => {
                    self.add("self_test.fast_digit_order", line_of(stt, "fast_digit_order").unwrap_or(stline), "v is a permutation of [1, 2, 3]");
                    None
                }
            },
        };
        let st_prompt = self.self_test_prompt(stt, stline);
        let koer_raw = self.koer_switches(stt, stline);

        // [bench]
        let (bt, bline) = self.section("bench").unwrap_or((&EMPTY_TABLE, 1));
        self.keys(
            "bench",
            bt,
            &["bp", "bp_half_period_states", "koeo_ad_counts", "occ", "occ_outputs", "occ_base_counts", "occ_step_counts", "fpm", "fpm_follows", "fpm_ad_counts", "koeo_hsi_low", "koeo_idm_half_period_states", "koeo_idm_low_states"],
            false,
        );
        let sig_ref = |w: &mut Walker, sec: &str, t: &Table, line: usize, key: &str| -> Option<String> {
            let r = w.str_(sec, t, line, key, false)?;
            if !(r.starts_with("signal.") && exists(&r)) {
                w.add(format!("{sec}.{key}"), line_of(t, key).unwrap_or(line), format!("{r:?} names no signal"));
                return None;
            }
            Some(r["signal.".len()..].to_string())
        };
        let has_bench = self.section("bench").is_some();
        let b_bp = sig_ref(self, "bench", bt, bline, "bp");
        let b_occ = sig_ref(self, "bench", bt, bline, "occ");
        let b_fpm = sig_ref(self, "bench", bt, bline, "fpm");
        // [off, on] counts of an A/D pump monitor.
        let b_fpm_ad: Option<(u16, u16)> = match self.field("bench", bt, bline, "fpm_ad_counts", false) {
            None => None,
            Some(f) => match &f.v {
                Some(Value::Array(a)) if a.len() == 2 && a.iter().all(|v| matches!(v, Value::Int(i) if (0..=1023).contains(i))) => {
                    let n = |i: usize| if let Value::Int(v) = a[i] { v as u16 } else { 0 };
                    Some((n(0), n(1)))
                }
                _ => {
                    self.add("bench.fpm_ad_counts", line_of(bt, "fpm_ad_counts").unwrap_or(bline), "v is [off, on], two counts 0-1023");
                    None
                }
            },
        };
        let b_half = if bt.get("bp_half_period_states").is_some() { self.field_int("bench", bt, bline, "bp_half_period_states", 1, i64::MAX) } else { None };
        let b_koeo: Option<Vec<(String, i64)>> = match self.field("bench", bt, bline, "koeo_ad_counts", false) {
            None => None,
            Some(f) => {
                let l = line_of(bt, "koeo_ad_counts").unwrap_or(bline);
                let pairs: Option<Vec<(String, i64)>> = match &f.v {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|p| match p {
                            Value::Array(x) if x.len() == 2 => match (&x[0], &x[1]) {
                                // 0-1023 on an A/D channel, 0-65535 on a converter channel
                                // (the word it reads; checked against the pin below).
                                (Value::Str(s), Value::Int(c)) if (0..=0xFFFF).contains(c) => Some((s.clone(), *c)),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect(),
                    _ => None,
                };
                if pairs.is_none() {
                    self.add("bench.koeo_ad_counts", l, "v is an array of [\"<signal>\", counts 0-1023, or 0-65535 on a converter channel]");
                }
                pairs
            }
        };
        let names_field = |w: &mut Walker, sec: &str, t: &Table, line: usize, key: &str| -> Option<Vec<String>> {
            let f = w.field(sec, t, line, key, false)?;
            let l = line_of(t, key).unwrap_or(line);
            match &f.v {
                Some(Value::Array(a)) if a.iter().all(|v| v.as_str().is_some()) => Some(a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()),
                Some(Value::Str(s)) => Some(vec![s.clone()]),
                _ => {
                    w.add(format!("{sec}.{key}"), l, "v names signals");
                    None
                }
            }
        };
        let b_occ_outputs = names_field(self, "bench", bt, bline, "occ_outputs");
        let b_base = if bt.get("occ_base_counts").is_some() { self.field_int("bench", bt, bline, "occ_base_counts", 0, 1023) } else { None };
        let b_step = if bt.get("occ_step_counts").is_some() { self.field_int("bench", bt, bline, "occ_step_counts", 0, 1023) } else { None };
        let b_fpm_follows = names_field(self, "bench", bt, bline, "fpm_follows");
        let b_hsi_low = names_field(self, "bench", bt, bline, "koeo_hsi_low");
        let b_idm_half = if bt.get("koeo_idm_half_period_states").is_some() { self.field_int("bench", bt, bline, "koeo_idm_half_period_states", 1, i64::MAX) } else { None };
        let b_idm_low = if bt.get("koeo_idm_low_states").is_some() { self.field_int("bench", bt, bline, "koeo_idm_low_states", 1, i64::MAX) } else { None };
        if bt.get("koeo_idm_low_states").is_some() && bt.get("koeo_idm_half_period_states").is_none() {
            self.add("bench.koeo_idm_low_states", line_of(bt, "koeo_idm_low_states").unwrap_or(bline), "needs bench.koeo_idm_half_period_states");
        }

        // [plant], [plant.inputs], [plant.ignition]
        let (plt, plline) = self.section("plant").unwrap_or((&EMPTY_TABLE, 1));
        self.keys("plant", plt, &["injector_banks", "injector_cylinders", "isc_flow", "driven_hsi", "driven_ad", "pips_per_rev", "inputs", "ignition", "boost_solenoid", "map_input", "pats_switch", "pats_off", "pats_balance", "transmission", "vss_pulse_us"], false);
        // The immobiliser moved to [profile.pats] (EEC-V V4d): the old keys are refused with where they went.
        for k in ["pats_switch", "pats_off", "pats_balance"] {
            if plt.get(k).is_some() {
                self.add(format!("plant.{k}"), line_of(plt, k).unwrap_or(plline), "the immobiliser is in [profile.pats] (route = \"switch\" with switch, off and balance) and capability \"pats\"");
            }
        }
        // Format F2 (boost plan B4): the signal of a frequency MAP sensor the plant drives.
        let pl_map_input = match self.field("plant", plt, plline, "map_input", false) {
            None => None,
            Some(f) => match f.v.as_ref().and_then(Value::as_str) {
                Some(s) => Some(s.to_string()),
                None => {
                    self.add("plant.map_input", line_of(plt, "map_input").unwrap_or(plline), "v is a signal name");
                    None
                }
            },
        };
        // The road speed sensor's pulse on an HSI pin (optional): its width, µs; absent, a square
        // wave.
        let pl_vss_pulse = if plt.get("vss_pulse_us").is_some() {
            match self.field("plant", plt, plline, "vss_pulse_us", true).and_then(|f| f.v).as_ref().and_then(Value::as_f64) {
                Some(v) if (1.0..=10_000.0).contains(&v) => Some(v),
                _ => {
                    self.add("plant.vss_pulse_us", line_of(plt, "vss_pulse_us").unwrap_or(plline), "v is a pulse width, 1-10000 us");
                    None
                }
            }
        } else {
            None
        };
        // Format F1 (boost plan B2): the signal that drives the boost solenoid, optional.
        let pl_boost_solenoid = match self.field("plant", plt, plline, "boost_solenoid", false) {
            None => None,
            Some(f) => match f.v.as_ref().and_then(Value::as_str) {
                Some(s) => Some(s.to_string()),
                None => {
                    self.add("plant.boost_solenoid", line_of(plt, "boost_solenoid").unwrap_or(plline), "v is a signal name");
                    None
                }
            },
        };
        let pl_banks: Option<Vec<u8>> = match self.field("plant", plt, plline, "injector_banks", false) {
            None => None,
            Some(f) => match &f.v {
                Some(Value::Array(a)) if a.iter().all(|v| matches!(v, Value::Int(0..=1))) => Some(a.iter().map(|v| if let Value::Int(i) = v { *i as u8 } else { 0 }).collect()),
                _ => {
                    self.add("plant.injector_banks", line_of(plt, "injector_banks").unwrap_or(plline), "v is an array of banks 0 or 1");
                    None
                }
            },
        };
        // Optional: the cylinders each injector feeds (bank fire), one entry per injector.
        let pl_cyls: Option<Vec<u8>> = match self.field("plant", plt, plline, "injector_cylinders", false) {
            None => None,
            Some(f) => match &f.v {
                Some(Value::Array(a)) if !a.is_empty() && a.iter().all(|v| matches!(v, Value::Int(1..=8))) => Some(a.iter().map(|v| if let Value::Int(i) = v { *i as u8 } else { 0 }).collect()),
                _ => {
                    self.add("plant.injector_cylinders", line_of(plt, "injector_cylinders").unwrap_or(plline), "v is an array of cylinder counts 1-8, one per injector");
                    None
                }
            },
        };
        // Optional: the idle-air valve's flow curve, (duty, share of full flow) pairs, duty rising
        // strictly and flow not falling, both within 0..=1.
        let pl_isc_flow: Option<Vec<(f64, f64)>> = match self.field("plant", plt, plline, "isc_flow", false) {
            None => None,
            Some(f) => {
                let pairs: Option<Vec<(f64, f64)>> = match &f.v {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|p| match p {
                            Value::Array(xy) if xy.len() == 2 => Some((xy[0].as_f64()?, xy[1].as_f64()?)),
                            _ => None,
                        })
                        .collect(),
                    _ => None,
                };
                let ok = pairs.as_ref().is_some_and(|v| {
                    v.len() >= 2
                        && v.iter().all(|&(d, q)| (0.0..=1.0).contains(&d) && (0.0..=1.0).contains(&q))
                        && v.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 >= w[0].1)
                });
                if !ok {
                    self.add("plant.isc_flow", line_of(plt, "isc_flow").unwrap_or(plline), "v is an array of at least two [duty, flow] pairs within 0-1, duty rising and flow not falling");
                }
                pairs.filter(|_| ok)
            }
        };
        let pl_dhsi = names_field(self, "plant", plt, plline, "driven_hsi");
        let pl_dad = names_field(self, "plant", plt, plline, "driven_ad");
        let pl_ppr = if plt.get("pips_per_rev").is_some() { self.field_int("plant", plt, plline, "pips_per_rev", 1, 12) } else { None };
        let (pit, piline) = match plt.get("inputs") {
            Some(Value::Table(t)) if !t.is_inline() => (t, line_of(plt, "inputs").unwrap_or(plline)),
            _ => (&EMPTY_TABLE, plline),
        };
        self.keys("plant.inputs", pit, &["tar_counts", "vcal_counts", "vpwr_volts_per_count", "sccs_counts", "nds_neutral_counts", "nds_in_gear_counts", "maf_vcal_ratio", "ego_inverted", "maf_zero_flow_counts", "ego_zero_counts", "ego_counts_per_volt", "ego_word_step", "held", "held_running", "ego_post_tau_s", "follows", "follows_supply", "switches", "states", "runner", "ac_clutch", "ac_cutout", "fans", "monitors", "egr"], false);
        // Rows of `follows` ([input, output, off, on]), `follows_supply` ([input, output, ratio])
        // and `switches` ([input, control]): names first, numbers after, checked when resolved.
        // A row may take one of several shapes (`[names, numbers]` pairs); most take one.
        let rows_of = |w: &mut Walker, key: &str, shapes: &[(usize, usize)], shape: &str| -> Option<Vec<InputRow>> {
            let f = w.field("plant.inputs", pit, piline, key, false)?;
            let at = line_of(pit, key).unwrap_or(piline);
            let rows: Option<Vec<InputRow>> = match &f.v {
                Some(Value::Array(a)) if !a.is_empty() && a.len() <= MAX_HELD_INPUTS => a
                    .iter()
                    .map(|r| match r {
                        Value::Array(x) => {
                            let &(names, _) = shapes.iter().find(|(n, m)| x.len() == n + m && x[..*n].iter().all(|v| v.as_str().is_some()))?;
                            let n: Option<Vec<String>> = x[..names].iter().map(|v| v.as_str().map(str::to_string)).collect();
                            let v: Option<Vec<f64>> = x[names..].iter().map(Value::as_f64).collect();
                            Some((n?, v?, at))
                        }
                        _ => None,
                    })
                    .collect(),
                _ => None,
            };
            if rows.is_none() {
                w.add(format!("plant.inputs.{key}"), at, format!("v is an array of at most {MAX_HELD_INPUTS} {shape} rows"));
            }
            rows
        };
        let rows = |w: &mut Walker, key: &str, names: usize, numbers: usize, shape: &str| rows_of(w, key, &[(names, numbers)], shape);
        let i_follows = rows(self, "follows", 2, 2, "[input signal, output signal, counts off, counts on]");
        let i_follows_supply = rows(self, "follows_supply", 2, 1, "[input signal, output signal, ratio]");
        let i_switches = rows(self, "switches", 2, 0, "[input signal, control]");
        let i_states = rows(self, "states", 2, 2, "[input signal, state, level off, level on]");
        let i_runner = rows_of(self, "runner", &[(2, 1), (1, 0)], "[feedback input signal, output signal, open-line counts] or [output signal]");
        let i_egr = rows(self, "egr", 2, 0, "[feedback input signal, regulator output signal]");
        let i_ac_clutch = rows(self, "ac_clutch", 1, 1, "[output signal, engaged level 0 or 1]");
        let i_ac_cutout = rows(self, "ac_cutout", 1, 1, "[output signal, level 0 or 1 at which it cuts the compressor]");
        let i_fans = rows(self, "fans", 1, 1, "[output signal, on level 0 or 1]");
        let i_monitors = rows(self, "monitors", 2, 2, "[input signal, output signal, level with the driver on 0 or 1, open-circuit level 0 or 1]");
        // Held inputs (V4g): `v` an array of [signal, value] pairs, resolved with the engine.
        let held_pairs = |w: &mut Walker, key: &str| -> Option<Vec<(String, i64, usize)>> {
            let f = w.field("plant.inputs", pit, piline, key, false)?;
            let at = line_of(pit, key).unwrap_or(piline);
            let pairs: Option<Vec<(String, i64, usize)>> = match &f.v {
                Some(Value::Array(a)) if a.len() <= MAX_HELD_INPUTS => a
                    .iter()
                    .map(|p| match p {
                        Value::Array(x) if x.len() == 2 => match (&x[0], &x[1]) {
                            (Value::Str(n), Value::Int(v)) => Some((n.clone(), *v, at)),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect(),
                _ => None,
            };
            if pairs.is_none() {
                w.add(format!("plant.inputs.{key}"), at, format!("v is an array of at most {MAX_HELD_INPUTS} [signal, value] pairs"));
            }
            pairs
        };
        let i_held = held_pairs(self, "held");
        let i_held_running = held_pairs(self, "held_running");
        let counts = |w: &mut Walker, key: &str| if pit.get(key).is_some() { w.field_int("plant.inputs", pit, piline, key, 0, 1023) } else { None };
        let i_tar = counts(self, "tar_counts");
        // maf_counts divides by VCAL's counts.
        let i_vcal = if pit.get("vcal_counts").is_some() { self.field_int("plant.inputs", pit, piline, "vcal_counts", 1, 1023) } else { None };
        let i_sccs = counts(self, "sccs_counts");
        let i_ndsn = counts(self, "nds_neutral_counts");
        let i_ndsg = counts(self, "nds_in_gear_counts");
        // The MAF's resting output: A/D counts, or a converter word (an ext MAF, EEC-V).
        let i_maf0 = if pit.get("maf_zero_flow_counts").is_some() { self.field_int("plant.inputs", pit, piline, "maf_zero_flow_counts", 0, 65535) } else { None };
        let num_field = |w: &mut Walker, key: &str| -> Option<f64> {
            pit.get(key)?;
            let f = w.field("plant.inputs", pit, piline, key, true)?;
            match f.v.as_ref().and_then(Value::as_f64) {
                Some(v) if v > 0.0 => Some(v),
                _ => {
                    w.add(format!("plant.inputs.{key}"), line_of(pit, key).unwrap_or(piline), "v is a positive number");
                    None
                }
            }
        };
        let i_vpwr = num_field(self, "vpwr_volts_per_count");
        let i_ratio = num_field(self, "maf_vcal_ratio");
        // The network's zero may be 0 (an upright network with no offset: FTE1's).
        let i_ego_zero = match pit.get("ego_zero_counts").and_then(|_| self.field("plant.inputs", pit, piline, "ego_zero_counts", true)) {
            None => None,
            Some(f) => match f.v.as_ref().and_then(Value::as_f64) {
                Some(v) if v >= 0.0 => Some(v),
                _ => {
                    self.add("plant.inputs.ego_zero_counts", line_of(pit, "ego_zero_counts").unwrap_or(piline), "v is a number, 0 or more");
                    None
                }
            },
        };
        let i_ego_step = if pit.get("ego_word_step").is_some() { self.field_int("plant.inputs", pit, piline, "ego_word_step", 1, 1024) } else { None };
        let i_ego_gain = num_field(self, "ego_counts_per_volt");
        let i_post_tau = num_field(self, "ego_post_tau_s");
        let i_ego = if pit.get("ego_inverted").is_some() {
            let f = self.field("plant.inputs", pit, piline, "ego_inverted", true);
            match f.and_then(|f| f.v) {
                Some(Value::Bool(b)) => Some(b),
                _ => {
                    self.add("plant.inputs.ego_inverted", line_of(pit, "ego_inverted").unwrap_or(piline), "v is true or false");
                    None
                }
            }
        } else {
            None
        };
        // [plant.transmission] (automatics T4).
        let (ptt, ptline) = match plt.get("transmission") {
            Some(Value::Table(t)) if !t.is_inline() => (t, line_of(plt, "transmission").unwrap_or(plline)),
            _ => (&EMPTY_TABLE, plline),
        };
        self.keys("plant.transmission", ptt, &["range_pull_up", "tft_pull_up", "tft_pull_down", "reference_volts", "pressure_sense_gain", "pressure_amps_per_count", "connector"], false);
        let number = |w: &mut Walker, key: &str, lo: f64, hi: f64| -> Option<f64> {
            ptt.get(key)?;
            let f = w.field("plant.transmission", ptt, ptline, key, true)?;
            match f.v.as_ref().and_then(Value::as_f64) {
                Some(v) if (lo..=hi).contains(&v) => Some(v),
                _ => {
                    w.add(format!("plant.transmission.{key}"), line_of(ptt, key).unwrap_or(ptline), format!("v is a number {lo}-{hi}"));
                    None
                }
            }
        };
        let transmission = TransmissionInputs {
            range_pull_up_ohm: number(self, "range_pull_up", 1.0, 1e6),
            tft_pull_up_ohm: number(self, "tft_pull_up", 1.0, 1e6),
            tft_pull_down_ohm: number(self, "tft_pull_down", 1.0, 1e7),
            reference_volts: number(self, "reference_volts", 1.0, 15.0),
            pressure_sense_gain: number(self, "pressure_sense_gain", 0.001, 1.0),
            pressure_amps_per_count: number(self, "pressure_amps_per_count", 1e-6, 1.0),
            connector: match ptt.get("connector") {
                None => None,
                Some(_) => {
                    let f = self.field("plant.transmission", ptt, ptline, "connector", true);
                    let names: Option<Vec<String>> = match f.and_then(|f| f.v) {
                        Some(Value::Array(a)) if a.len() <= 32 => a.iter().map(|v| v.as_str().map(str::to_string)).collect(),
                        _ => None,
                    };
                    if names.is_none() {
                        self.add("plant.transmission.connector", line_of(ptt, "connector").unwrap_or(ptline), "v is an array of at most 32 signal names");
                    }
                    names
                }
            },
        };
        let (pgt, pgline) = match plt.get("ignition") {
            Some(Value::Table(t)) if !t.is_inline() => (t, line_of(plt, "ignition").unwrap_or(plline)),
            _ => (&EMPTY_TABLE, plline),
        };
        self.keys("plant.ignition", pgt, &["output", "selector", "edis_from", "pips_per_cycle", "idm_inverted", "saw_counter", "msd_max_rpm", "stage"], false);
        let g_stage_in_ecu = match pgt.get("stage") {
            None => false,
            Some(_) => match self.field("plant.ignition", pgt, pgline, "stage", false).and_then(|f| f.v.clone()) {
                Some(Value::Str(s)) if s == "module" => false,
                Some(Value::Str(s)) if s == "ecu" => true,
                _ => {
                    self.add("plant.ignition.stage", line_of(pgt, "stage").unwrap_or(pgline), "v is \"module\" or \"ecu\"");
                    false
                }
            },
        };
        let g_msd_max_rpm = match pgt.get("msd_max_rpm") {
            None => None,
            Some(_) => match self.field("plant.ignition", pgt, pgline, "msd_max_rpm", false).and_then(|f| f.v.clone()) {
                Some(Value::Int(n)) if (300..=10_000).contains(&n) => Some(n as f64),
                Some(Value::Float(x)) if (300.0..=10_000.0).contains(&x) => Some(x),
                _ => {
                    self.add("plant.ignition.msd_max_rpm", line_of(pgt, "msd_max_rpm").unwrap_or(pgline), "v is an engine speed, 300-10000 rpm");
                    None
                }
            },
        };
        let g_saw_restart = match pgt.get("saw_counter") {
            None => false,
            Some(_) => match self.field("plant.ignition", pgt, pgline, "saw_counter", false).and_then(|f| f.v.clone()) {
                Some(Value::Str(s)) if s == "accumulate" => false,
                Some(Value::Str(s)) if s == "restart" => true,
                _ => {
                    self.add("plant.ignition.saw_counter", line_of(pgt, "saw_counter").unwrap_or(pgline), "v is \"accumulate\" or \"restart\"");
                    false
                }
            },
        };
        let g_idm_inverted = if pgt.get("idm_inverted").is_some() {
            match self.field("plant.ignition", pgt, pgline, "idm_inverted", false).and_then(|f| f.v.clone()) {
                Some(Value::Bool(b)) => b,
                _ => {
                    self.add("plant.ignition.idm_inverted", line_of(pgt, "idm_inverted").unwrap_or(pgline), "v is true or false");
                    false
                }
            }
        } else {
            false
        };
        for r in ["expected_cylinders", "saw_formula"] {
            if let Some(l) = line_of(pgt, r) {
                self.add(format!("plant.ignition.{r}"), l, format!("'{r}' is reserved (EDIS E4)"));
            }
        }
        // The quantity behind an HSO tick is the crystal, which is machine-wide (io-timing).
        if let Some(l) = line_of(pgt, "hso_tick_us") {
            self.add("plant.ignition.hso_tick_us", l, "'hso_tick_us' is reserved: the crystal is [machine] states_per_second");
        }
        // No surveyed strategy fires coils from the EEC, so "coil" has no kind to select.
        let g_output = match self.field("plant.ignition", pgt, pgline, "output", false) {
            None => None,
            Some(f) => match f.v.as_ref().and_then(Value::as_str) {
                Some(s @ ("spout" | "saw")) => Some(s.to_string()),
                _ => {
                    self.add("plant.ignition.output", line_of(pgt, "output").unwrap_or(pgline), "v is \"spout\" or \"saw\"");
                    None
                }
            },
        };
        let g_edis_from = if pgt.get("edis_from").is_some() { self.field_int("plant.ignition", pgt, pgline, "edis_from", 1, 255).map(|v| v as u8) } else { None };
        let scalar_ref = |w: &mut Walker, key: &str| -> Option<String> {
            let r = w.str_("plant.ignition", pgt, pgline, key, false)?;
            if !(r.starts_with("scalar.") && exists(&r)) {
                w.add(format!("plant.ignition.{key}"), line_of(pgt, key).unwrap_or(pgline), format!("{r:?} names no scalar"));
                return None;
            }
            Some(r["scalar.".len()..].to_string())
        };
        let g_selector = scalar_ref(self, "selector");
        let g_ppc = scalar_ref(self, "pips_per_cycle");
        // A selector and edis_from come together. The selector carries its reference member's
        // byte, which must give the kind `output` names: at least edis_from exactly when "saw".
        match (pgt.get("selector").is_some(), pgt.get("edis_from").is_some()) {
            (false, true) => self.add("plant.ignition.edis_from", line_of(pgt, "edis_from").unwrap_or(pgline), "edis_from needs a selector"),
            (true, false) => self.add("plant.ignition.selector", line_of(pgt, "selector").unwrap_or(pgline), "a selector needs edis_from"),
            _ => {}
        }
        if let Some(sel) = g_selector.as_deref().and_then(|id| scalars.iter().find(|s| s.id == id)) {
            let l = line_of(pgt, "selector").unwrap_or(pgline);
            match sel.reference.as_deref().and_then(<[i64]>::first) {
                None => self.add("plant.ignition.selector", l, format!("scalar.{} has no reference", sel.id)),
                Some(&r) => {
                    if let (Some(from), Some(out)) = (g_edis_from, g_output.as_deref()) {
                        // The byte as the simulator reads it: unsigned.
                        let edis = edis_from_rule(Some(r as u8), from);
                        if edis != (out == "saw") {
                            let side = if edis { "at least" } else { "below" };
                            self.add("plant.ignition.selector", l, format!("scalar.{}'s reference {} is {side} edis_from {from}, but output is {out:?}", sel.id, r as u8));
                        }
                    }
                }
            }
        }

        // Every signal named by a bench or plant field exists.
        let check_names = |w: &mut Walker, path: &str, line: usize, names: &[String]| {
            for n in names {
                if !signal_ids.contains(n) {
                    w.add(path, line, format!("no signal '{n}'"));
                }
            }
        };
        if let Some(v) = &b_occ_outputs {
            check_names(self, "bench.occ_outputs", line_of(bt, "occ_outputs").unwrap_or(bline), v);
        }
        if let Some(v) = &b_fpm_follows {
            check_names(self, "bench.fpm_follows", line_of(bt, "fpm_follows").unwrap_or(bline), v);
        }
        if let Some(v) = &b_koeo {
            let names: Vec<String> = v.iter().map(|p| p.0.clone()).collect();
            check_names(self, "bench.koeo_ad_counts", line_of(bt, "koeo_ad_counts").unwrap_or(bline), &names);
        }
        if let Some(v) = &b_hsi_low {
            check_names(self, "bench.koeo_hsi_low", line_of(bt, "koeo_hsi_low").unwrap_or(bline), v);
        }
        if let Some(v) = &pl_dhsi {
            check_names(self, "plant.driven_hsi", line_of(plt, "driven_hsi").unwrap_or(plline), v);
        }
        if let Some(v) = &pl_dad {
            check_names(self, "plant.driven_ad", line_of(plt, "driven_ad").unwrap_or(plline), v);
        }

        // [dcl], checked whether or not the capability is declared.
        let dcl_fields = self.dcl_section();
        // [scan], the same.
        let scan_fields = self.scan_section();

        // ------------------------------------------------------------- capabilities and profile
        let caps = capabilities.clone();
        let has = |c: Capability| caps.contains(&c);
        let need = |w: &mut Walker, c: Capability, ok: bool, what: String| {
            if !ok {
                w.add(format!("capability.{}", c.name()), cl, format!("{} needs {what}", c.name()));
            }
        };
        let sig = |n: &str| signals.iter().find(|s| s.name == n);
        // The gearbox connector's signals must be the ledger's.
        for n in transmission.connector.iter().flatten() {
            if sig(n).is_none() {
                self.add("plant.transmission.connector", line_of(ptt, "connector").unwrap_or(ptline), format!("{n}: no signal of that name"));
            }
        }
        let sig_pin = |n: &str, space: &str| sig(n).filter(|s| s.pin.space() == space).map(|s| s.pin.number());

        // The KOEO IDM heartbeat is driven on the idm signal's HSI pin (§4.15).
        if b_idm_half.is_some() && sig_pin("idm", "hsi").is_none() {
            self.add("bench.koeo_idm_half_period_states", line_of(bt, "koeo_idm_half_period_states").unwrap_or(bline), "needs signal.idm on an hsi pin");
        }
        // Every line held low is an HSI line; a name that is no signal is check_names' refusal.
        if let Some(v) = &b_hsi_low {
            for n in v.iter().filter(|n| sig(n).is_some_and(|s| s.pin.space() != "hsi")) {
                self.add("bench.koeo_hsi_low", line_of(bt, "koeo_hsi_low").unwrap_or(bline), format!("signal.{n} is not on an hsi pin"));
            }
        }

        // definition
        let definition = if has(Capability::Definition) {
            need(self, Capability::Definition, name.is_some(), "identity.name".into());
            need(self, Capability::Definition, !tables.is_empty() || functions.iter().any(|f| f.definition), "at least one [table.*] or [function.*] in the definition".into());
            name.clone().map(|n| Definition {
                name: n,
                source: source.to_string(),
                tables: tables.iter().map(|t| t.def.clone()).collect(),
                functions: functions.iter().filter(|f| f.definition).map(|f| f.def.clone()).collect(),
                strategies: key.into_iter().collect(),
                references: signature.clone().into_iter().collect(),
            })
        } else {
            None
        };
        // cal
        if has(Capability::Cal) {
            let catch = members.get(reference).and_then(|m| m.catch.as_deref()).unwrap_or("");
            need(self, Capability::Cal, !catch.is_empty(), "a catch code on the reference member".into());
            need(self, Capability::Cal, functions.iter().any(|f| f.role.is_some() && f.axes.is_some() && f.reference.is_some()), "at least one function with role, axes and reference".into());
        }
        // faults: a signal that says what a wire fault reads on it
        if has(Capability::Faults) {
            need(self, Capability::Faults, signals.iter().any(|s| s.wiring.as_ref().is_some_and(|w| w.open.is_some() || w.short_ground.is_some() || w.short_vref.is_some())), "at least one signal with a class and a wire-fault level (open, short_ground or short_vref)".into());
        }
        // labels
        let labels = if has(Capability::Labels) {
            need(self, Capability::Labels, signals.iter().any(|s| s.display.is_some()), "at least one signal with a display name".into());
            let mut n = PinNames::default();
            for s in &signals {
                let Some(d) = &s.display else { continue };
                let slot = match s.pin {
                    Pin::Ad(i) => &mut n.ad[i as usize],
                    Pin::Hsi(i) => &mut n.hsi[i as usize],
                    Pin::Hso(i) => &mut n.hso[i as usize],
                    Pin::Lso(i) => &mut n.lso[i as usize],
                    Pin::Bidi(i) => &mut n.bidi[i as usize],
                    Pin::Dco(i) => &mut n.dco[i as usize],
                    _ => continue,
                };
                if slot.is_none() {
                    *slot = Some(d.clone());
                }
            }
            Some(n)
        } else {
            None
        };
        // key_cycle
        let key_cycle = if has(Capability::KeyCycle) {
            need(self, Capability::KeyCycle, kam.is_some(), "profile.kam".into());
            kam.clone().map(|kam| KeyCycleProfile { kam })
        } else {
            None
        };
        // self_test
        let mut self_test = if has(Capability::SelfTest) {
            let sto_pin = st_sto.as_deref().and_then(sig).map(|s| s.pin);
            if matches!(sto_pin, Some(Pin::PortOut { .. })) {
                self.add("self_test.sto", line_of(stt, "sto").unwrap_or(stline), "self_test.sto on a port_out pin: no change record to decode from");
            }
            let sto_line = sto_pin.filter(|p| matches!(p, Pin::Lso(_) | Pin::Hso(_)));
            // STI: an HSI pin, or an A/D channel with the counts it reads grounded.
            let sti_line = st_sti.as_deref().and_then(sig).map(|s| s.pin).filter(|p| match p {
                Pin::Hsi(_) => st_sti_counts.is_none(),
                Pin::Ad(_) => st_sti_counts.is_some(),
                _ => false,
            });
            need(self, Capability::SelfTest, sto_line.is_some(), "self_test.sto naming a signal on an lso or hso pin".into());
            need(self, Capability::SelfTest, sti_line.is_some(), "self_test.sti naming a signal on an hsi pin, or on an ad pin with self_test.sti_grounded_counts".into());
            // The lamp as an LSO bit (the STO strategies' lamps); any other output is
            // `Profile::mil` below.
            let mil_bit = st_mil.as_deref().and_then(|n| sig_pin(n, "lso"));
            match (sto_line, sti_line) {
                (Some(sto_line), Some(sti_line)) => Some(SelfTestProfile {
                    sto: st_sto.clone().unwrap(),
                    sto_line,
                    sti: st_sti.clone().unwrap(),
                    sti_line,
                    sti_counts: st_sti_counts.map(|c| c as u16),
                    mil_bit,
                    code_table: st_code_table.as_deref().and_then(|i| scalars.iter().find(|s| s.id == i)).cloned(),
                    stored_codes: st_stored.as_deref().and_then(|i| ram.iter().find(|r| r.id == i)).cloned(),
                    vip: st_vip.as_deref().and_then(|i| ram.iter().find(|r| r.id == i)).cloned(),
                    fast_digit_order: st_order.unwrap_or([1, 2, 3]),
                    // Checked against [plant.inputs] switches once the engine profile is read.
                    prompt: None,
                }),
                _ => None,
            }
        } else {
            None
        };
        // The desired idle, read wherever [readings] maps it (no capability: a routine's idle
        // checks need it on any engine-plant strategy, dashboard or not).
        let idle_rpm = readings.as_ref().and_then(|m| m.iter().find(|(r, _)| *r == "idle_rpm")).and_then(|(_, t)| {
            let e = ram.iter().find(|r| format!("ram.{}", r.id) == *t)?;
            if e.is_flag() || e.unit.as_deref() != Some("rpm") {
                let line = self.section("readings").and_then(|(t, _)| line_of(t, "idle_rpm")).unwrap_or(1);
                self.add("readings.idle_rpm", line, "names a number with unit \"rpm\"");
                return None;
            }
            Some(e.clone())
        });
        let ratio_learning = self.ratio_learning(&ram);
        // dashboard
        let dashboard = if has(Capability::Dashboard) {
            let mut got: Vec<(&'static str, RamEntry)> = Vec::new();
            let mut inverted = Vec::new();
            let mut complete = true;
            for (role, kind) in READING_ROLES {
                // The `!` was checked by `mapping`: only on a flag role.
                let line = readings.as_ref().and_then(|m| m.iter().find(|(r, _)| *r == role)).map(|(_, t)| split_invert(t));
                let entry = line.and_then(|(_, t)| ram.iter().find(|r| format!("ram.{}", r.id) == t));
                let ok = match (entry, kind) {
                    (None, _) if OPTIONAL_READINGS.contains(&role) => continue,
                    (None, _) => {
                        need(self, Capability::Dashboard, false, format!("readings.{role}"));
                        false
                    }
                    (Some(e), RoleKind::Flag) => e.is_flag(),
                    (Some(e), RoleKind::Number(u)) => !e.is_flag() && e.unit.as_deref() == Some(u),
                    (Some(e), RoleKind::Raw(w)) => matches!(e.loc, RamLoc::Value { width, flag: false, .. } if width == w),
                };
                if entry.is_some() && !ok {
                    let want = match kind {
                        RoleKind::Flag => "a bit or flag entry".to_string(),
                        RoleKind::Number(u) => format!("a number with unit {u:?}"),
                        RoleKind::Raw(Width::Byte) => "a byte value".to_string(),
                        RoleKind::Raw(Width::Word) => "a word value".to_string(),
                    };
                    need(self, Capability::Dashboard, false, format!("readings.{role} to name {want}"));
                }
                complete &= ok;
                if let (true, Some(e)) = (ok, entry) {
                    got.push((role, e.clone()));
                    if line.is_some_and(|(inv, _)| inv) {
                        inverted.push(role);
                    }
                }
            }
            if complete {
                let take = |role: &str| got.iter().find(|(r, _)| *r == role).map(|(_, e)| e.clone());
                let n = |role: &str| take(role).expect("a required role");
                Some(DashboardProfile {
                    rpm: n("rpm"),
                    cranking: n("cranking"),
                    underspeed: n("underspeed"),
                    synced: n("synced"),
                    fuel_in_sync: take("fuel_in_sync"),
                    ect_f: n("ect_f"),
                    act_f: n("act_f"),
                    vbat: n("vbat"),
                    bp_inhg: n("bp_inhg"),
                    maf: n("maf"),
                    spark_adv: n("spark_adv"),
                    pw_ms: n("pw_ms"),
                    lambse1: n("lambse1"),
                    closed_loop: n("closed_loop"),
                    load: n("load"),
                    lugtmr: take("lugtmr"),
                    map: take("map"),
                    boost_duty: take("boost_duty"),
                    inverted,
                })
            } else {
                None
            }
        } else {
            None
        };
        // bench
        let bench = if has(Capability::Bench) {
            let c = Capability::Bench;
            need(self, c, has_bench, "[bench]".into());
            // BP is optional, bp and its half period together (a module with no BP input).
            let bp: Option<Option<BenchBp>> = match (b_bp.is_some(), b_half) {
                (false, None) => Some(None),
                (true, Some(half)) => {
                    let hsi = b_bp.as_deref().and_then(|n| sig_pin(n, "hsi"));
                    need(self, c, hsi.is_some(), "bench.bp naming a signal on an hsi pin".into());
                    hsi.map(|hsi| Some(BenchBp { hsi, half_period_states: half as u64 }))
                }
                _ => {
                    need(self, c, false, "bench.bp and bench.bp_half_period_states together, or neither".into());
                    None
                }
            };
            let koeo: Option<Vec<(AnalogIn, u16)>> = b_koeo.as_ref().and_then(|v| v.iter().map(|(n, k)| sig(n).and_then(|s| AnalogIn::of(s.pin)).filter(|a| *k <= i64::from(a.max_counts())).map(|a| (a, *k as u16))).collect());
            need(self, c, koeo.is_some(), "bench.koeo_ad_counts naming signals on ad or ext pins, each count within its input (0-1023 on an A/D channel)".into());
            // The bench reads these through Pin::output_on, which sees lso, bidi, DUCE, HSO and
            // port bits (a DUCE channel is on with a non-zero high time, an HSO pin while high).
            // An output a monitor can follow: any pin `Pin::output_on` reads (a device channel or a
            // register, EEC-V, as well as the 8061 kinds).
            let output = |n: &String| sig(n).map(|s| s.pin).filter(|p| matches!(p, Pin::Lso(_) | Pin::Bidi(_) | Pin::Dco(_) | Pin::PortOut { .. } | Pin::PortIn { .. } | Pin::Dev { .. } | Pin::DevBit { .. } | Pin::Reg { .. } | Pin::LsoX { .. }));
            let occ_output = |n: &String| sig(n).map(|s| s.pin).filter(|p| matches!(p, Pin::Lso(_) | Pin::Bidi(_) | Pin::Dco(_) | Pin::Hso(_) | Pin::PortOut { .. } | Pin::PortIn { .. }));
            // OCC is optional, its four keys together (a module with no output current check).
            let occ: Option<Option<BenchOcc>> = match (b_occ.is_some(), b_occ_outputs.is_some(), b_base, b_step) {
                (false, false, None, None) => Some(None),
                (true, true, Some(base), Some(step)) => {
                    let ad = b_occ.as_deref().and_then(|n| sig_pin(n, "ad"));
                    need(self, c, ad.is_some(), "bench.occ naming a signal on an ad pin".into());
                    let outs: Option<Vec<Pin>> = b_occ_outputs.as_ref().and_then(|v| v.iter().map(occ_output).collect());
                    need(self, c, outs.is_some(), "bench.occ_outputs naming signals on lso, bidi, dco, hso or port pins".into());
                    match (ad, outs) {
                        (Some(ad), Some(outputs)) => Some(Some(BenchOcc { ad: ad as usize, outputs, base_counts: base as u16, step_counts: step as u16 })),
                        _ => None,
                    }
                }
                _ => {
                    need(self, c, false, "bench.occ, bench.occ_outputs, bench.occ_base_counts and bench.occ_step_counts together, or none".into());
                    None
                }
            };
            // The pump monitor is optional, fpm and fpm_follows together.
            let fpm_mirror: Option<Option<FpmMirror>> = match (b_fpm.is_some(), b_fpm_follows.is_some()) {
                (false, false) => Some(None),
                (true, true) => {
                    // A port bit, or an A/D channel with its two levels (fpm_ad_counts).
                    let fpm = b_fpm.as_deref().and_then(sig).and_then(|s| match (s.pin, b_fpm_ad) {
                        (Pin::PortIn { addr, bit }, None) => Some(FpmLine::Port { addr, bit }),
                        (Pin::Ad(channel), Some((off, on))) => Some(FpmLine::Ad { channel, off, on }),
                        _ => None,
                    });
                    need(self, c, fpm.is_some(), "bench.fpm naming a signal on a port_in pin, or on an ad pin with bench.fpm_ad_counts".into());
                    let follows = b_fpm_follows.as_ref().and_then(|v| v.first()).and_then(output);
                    need(self, c, follows.is_some(), "bench.fpm_follows naming a signal on an lso, bidi, dco, port, dev or reg pin".into());
                    match (fpm, follows) {
                        (Some(line), Some(follows)) => Some(Some(FpmMirror { line, follows })),
                        _ => None,
                    }
                }
                _ => {
                    need(self, c, false, "bench.fpm and bench.fpm_follows together, or neither".into());
                    None
                }
            };
            let hsi_low: Option<Vec<u8>> = b_hsi_low.as_ref().map_or(Some(Vec::new()), |v| v.iter().map(|n| sig_pin(n, "hsi")).collect());
            let idm_hsi = b_idm_half.and_then(|_| sig_pin("idm", "hsi"));
            let idm_ok = b_idm_half.is_none() || idm_hsi.is_some();
            match (bp, koeo, occ, fpm_mirror, hsi_low, idm_ok) {
                (Some(bp), Some(koeo_ad), Some(occ), Some(fpm), Some(koeo_hsi_low), true) => Some(BenchProfile {
                    bp,
                    koeo_ad,
                    occ,
                    fpm,
                    koeo_hsi_low,
                    koeo_idm_half_period_states: b_idm_half.map(|h| h as u64),
                    koeo_idm_low_states: b_idm_half.and(b_idm_low).map(|l| l as u64),
                    idm_hsi,
                }),
                _ => None,
            }
        } else {
            None
        };
        // engine
        let engine = if has(Capability::Engine) {
            let c = Capability::Engine;
            // The dashboard is its own capability: an engine runs without the module's readings
            // mapped (RUTH, EEC-V), and the Dashboard gate says so.
            need(self, c, has(Capability::Bench), "the bench capability".into());
            let pin_of = |w: &mut Walker, n: &str, space: &str| -> Option<u8> {
                let p = sig_pin(n, space);
                need(w, c, p.is_some(), format!("signal.{n} on an {space} pin"));
                p
            };
            // A pin in one of several spaces, named in the refusal as "an lso or hso pin".
            let pin_in = |w: &mut Walker, n: &str, spaces: &[&str], what: &str| -> Option<Pin> {
                // A device channel's bit is an on/off output, not a duty.
                let p = sig(n).map(|s| s.pin).filter(|p| spaces.contains(&p.space()) && !matches!(p, Pin::DevBit { .. }));
                need(w, c, p.is_some(), format!("signal.{n} on {what}"));
                p
            };
            let pip = pin_of(self, "pip", "hsi");
            let idm = pin_of(self, "idm", "hsi");
            // VSS and BP are optional (a module that reads neither on an HSI pin); named, each is
            // on one.
            // Road speed on an HSI pin, or on a device capture (EEC-V, automatics T4).
            let vss_cap = sig("vss").and_then(|s| match s.pin {
                Pin::Cap { addr } => Some(addr),
                _ => None,
            });
            let vss = if sig("vss").is_some() && vss_cap.is_none() { pin_in(self, "vss", &["hsi"], "an hsi or cap pin").map(|p| Some(p.number())) } else { Some(None) };
            let bp = if sig("bp").is_some() { pin_of(self, "bp", "hsi").map(Some) } else { Some(None) };
            // The spark signal is the one `output` names ("spout" or "saw"), by its name or an
            // alias (A9L's SAW is its SPOUT pin, §4.11); without `output` its own refusal stands.
            let spark = g_output.as_deref().and_then(|o| {
                let p = signals.iter().find(|s| s.name == o || s.aliases.iter().any(|a| a == o)).filter(|s| s.pin.space() == "hso").map(|s| s.pin.number());
                need(self, c, p.is_some(), format!("signal.{o} on an hso pin"));
                p
            });
            let isc = pin_in(self, "isc", &["lso", "hso", "dco", "dev"], "an lso, hso, dco or dev pin");
            let isc_hlos = if sig("isc_hlos").is_some() { pin_in(self, "isc_hlos", &["dco"], "a dco pin").map(Some) } else { Some(None) };
            let boost_solenoid = match &pl_boost_solenoid {
                None => Some(None),
                Some(n) => {
                    let p = sig(n).map(|s| s.pin).filter(|p| ["lso", "hso", "dco"].contains(&p.space()));
                    need(self, c, p.is_some(), "plant.boost_solenoid naming a signal on an lso, hso or dco pin".into());
                    p.map(Some)
                }
            };
            let evr = if sig("evr").is_some() { pin_in(self, "evr", &["lso", "dco"], "an lso or dco pin").map(Some) } else { Some(None) };
            // The thermactor pair is optional, both or neither.
            let (am1, am2) = match (sig("am1").is_some(), sig("am2").is_some()) {
                (false, false) => (Some(None), Some(None)),
                (true, true) => {
                    let spaces = ["lso", "bidi", "port_out"];
                    let a = pin_in(self, "am1", &spaces, "an lso, bidi or port_out pin");
                    let b = pin_in(self, "am2", &spaces, "an lso, bidi or port_out pin");
                    (a.map(Some), b.map(Some))
                }
                _ => {
                    need(self, c, false, "signal.am1 and signal.am2 together, or neither".into());
                    (None, None)
                }
            };
            // A/D-only inputs: VCAL, NDS and EVP, each optional (an EEC-V module may have none
            // of them); named, each is on an ad pin. A missing one reads as None.
            let ad_only = |w: &mut Walker, n: &str| -> Option<Option<usize>> {
                if sig(n).is_none() {
                    Some(None)
                } else {
                    pin_of(w, n, "ad").map(|p| Some(p as usize))
                }
            };
            let (vcal, nds, evp) = (ad_only(self, "vcal"), ad_only(self, "nds"), ad_only(self, "evp"));
            // The sensors on an ad pin or an ext pin (an 8065's external converter, Hx-AD);
            // EGO2 is optional.
            let analog = |w: &mut Walker, n: &str| -> Option<AnalogIn> {
                let a = sig(n).and_then(|s| AnalogIn::of(s.pin));
                need(w, c, a.is_some(), format!("signal.{n} on an ad or ext pin"));
                a
            };
            let (maf_in, tp_in, ect_in, act_in, ego1_in) = (analog(self, "maf"), analog(self, "tp"), analog(self, "ect"), analog(self, "act"), analog(self, "ego1"));
            let ego2_in = if sig("ego2").is_some() { analog(self, "ego2").map(Some) } else { Some(None) };
            // The downstream sensors (V4g), each optional, with the catalyst's lag.
            let ego3_in = if sig("ego3").is_some() { analog(self, "ego3").map(Some) } else { Some(None) };
            let ego4_in = if sig("ego4").is_some() { analog(self, "ego4").map(Some) } else { Some(None) };
            let post_named = sig("ego3").is_some() || sig("ego4").is_some();
            need(self, c, !post_named || i_post_tau.is_some_and(|t| t > 0.0 && t <= 600.0), "plant.inputs.ego_post_tau_s (above 0, at most 600 s) with signal.ego3 or ego4".into());
            for n in ["ego3", "ego4"] {
                if sig(n).is_some() && !pl_dad.as_ref().is_some_and(|d| d.iter().any(|x| x == n)) {
                    need(self, c, false, format!("signal.{n} named in plant.driven_ad"));
                }
            }
            if !post_named && pit.get("ego_post_tau_s").is_some() {
                self.add("plant.inputs.ego_post_tau_s", line_of(pit, "ego_post_tau_s").unwrap_or(piline), "goes with signal.ego3 or ego4");
            }
            // VPWR is optional, on an ad or ext pin.
            let vpwr = if sig("vpwr").is_some() { analog(self, "vpwr").map(Some) } else { Some(None) };
            let vcal_named = sig("vcal").is_some();
            let vpwr_named = sig("vpwr").is_some();
            let nds_named = sig("nds").is_some();
            // TAR and SCCS are optional, each together with its resting count.
            let optional_ad = |w: &mut Walker, n: &str, count: Option<i64>| -> Option<Option<(usize, u16)>> {
                match (sig(n).is_some(), count) {
                    (false, None) => Some(None),
                    (true, Some(v)) => pin_of(w, n, "ad").map(|p| Some((p as usize, v as u16))),
                    (true, None) => {
                        need(w, c, false, format!("plant.inputs.{n}_counts with signal.{n}"));
                        None
                    }
                    (false, Some(_)) => {
                        need(w, c, false, format!("signal.{n} with plant.inputs.{n}_counts"));
                        None
                    }
                }
            };
            let tar = optional_ad(self, "tar", i_tar);
            let sccs = optional_ad(self, "sccs", i_sccs);
            let inj: Vec<Option<u8>> = (1..=injs.len()).map(|i| pin_of(self, &format!("inj{i}"), "hso")).collect();
            need(self, c, !inj.is_empty(), "signals inj1…injN".into());
            need(self, c, pl_banks.as_ref().is_some_and(|b| b.len() == inj.len()), "plant.injector_banks with one bank per injector".into());
            need(self, c, pl_cyls.as_ref().is_none_or(|v| v.len() == inj.len()), "plant.injector_cylinders with one entry per injector".into());
            let dhsi: Option<u8> = pl_dhsi.as_ref().and_then(|v| v.iter().map(|n| sig_pin(n, "hsi")).try_fold(0u8, |m, p| p.map(|p| m | 1 << p)));
            need(self, c, dhsi.is_some(), "plant.driven_hsi naming signals on hsi pins".into());
            // The analogue inputs the plant drives: A/D channels and converter channels.
            let driven: Option<(u16, u32)> = pl_dad.as_ref().and_then(|v| {
                v.iter().map(|n| sig(n).and_then(|s| AnalogIn::of(s.pin))).try_fold((0u16, 0u32), |(a, e), p| match p? {
                    AnalogIn::Ad(n) => Some((a | 1 << n, e)),
                    AnalogIn::Ext(n) => Some((a, e | 1 << n)),
                })
            });
            need(self, c, driven.is_some(), "plant.driven_ad naming signals on ad or ext pins".into());
            need(self, c, pl_ppr.is_some(), "plant.pips_per_rev".into());
            // VCAL's counts and the MAF ratio go with signal.vcal; the VPWR scale with signal.vpwr.
            for (k, named, v) in [("vcal_counts", vcal_named, i_vcal.is_some()), ("maf_vcal_ratio", vcal_named, i_ratio.is_some()), ("vpwr_volts_per_count", vpwr_named, i_vpwr.is_some())] {
                if named {
                    need(self, c, v, format!("plant.inputs.{k}"));
                } else {
                    need(self, c, !v, format!("signal.{} with plant.inputs.{k}", if k == "vpwr_volts_per_count" { "vpwr" } else { "vcal" }));
                }
            }
            // The NDS levels go exactly with signal.nds.
            for (k, v) in [("nds_neutral_counts", i_ndsn), ("nds_in_gear_counts", i_ndsg)] {
                if nds_named {
                    need(self, c, v.is_some(), format!("plant.inputs.{k}"));
                } else {
                    need(self, c, v.is_none(), format!("signal.nds with plant.inputs.{k}"));
                }
            }
            need(self, c, i_ego.is_some(), "plant.inputs.ego_inverted".into());
            let ego_network = match (i_ego_zero, i_ego_gain, pit.get("ego_zero_counts").is_some() || pit.get("ego_counts_per_volt").is_some()) {
                (Some(z), Some(g), _) => Some(Some((z, g))),
                (_, _, false) => Some(None),
                _ => {
                    need(self, c, false, "plant.inputs.ego_zero_counts and plant.inputs.ego_counts_per_volt together, or neither".into());
                    None
                }
            };
            // Held inputs: an A/D or converter channel the plant drives (in driven_ad), at counts
            // in its range, or a port_in bit at 0 or 1.
            // A held input is not one the plant models (it would overwrite it each step), nor the
            // bench's pump monitor, and each signal is held once across both lists.
            const MODELLED: [&str; 16] = ["tar", "vcal", "vpwr", "sccs", "maf", "tp", "ect", "act", "nds", "ego1", "ego2", "ego3", "ego4", "evp", "bp", "map"];
            let fpm_sig = b_fpm.clone();
            let mut seen_held: Vec<String> = Vec::new();
            let mut resolve_held = |w: &mut Walker, key: &str, pairs: &Option<Vec<(String, i64, usize)>>| -> Vec<(Pin, u16)> {
                let mut out = Vec::new();
                for (n, v, at) in pairs.iter().flatten() {
                    if MODELLED.contains(&n.as_str()) || fpm_sig.as_deref() == Some(n.as_str()) || seen_held.contains(n) {
                        w.add(format!("plant.inputs.{key}"), *at, format!("{n}: the plant drives it already (a modelled role, the bench's pump monitor, or held twice)"));
                        continue;
                    }
                    seen_held.push(n.clone());
                    let pin = sig(n).map(|s| s.pin);
                    let driven = pl_dad.as_ref().is_some_and(|d| d.contains(n));
                    let ok = match pin {
                        Some(p @ (Pin::Ad(_) | Pin::Ext(_))) if driven => {
                            let max = match p {
                                Pin::Ad(_) => 1023,
                                _ => 65535,
                            };
                            (0..=max).contains(v).then_some(p)
                        }
                        // Not in the DUCE/HLOS window, which answers from its registers.
                        Some(p @ Pin::PortIn { addr, .. }) if !crate::bus65::DUCE_HLOS_WINDOW.contains(&addr) => (0..=1).contains(v).then_some(p),
                        // A switch line behind an 8065's expander, at its rest level.
                        Some(p @ Pin::LsiX { .. }) => (0..=1).contains(v).then_some(p),
                        _ => None,
                    };
                    match ok {
                        Some(p) => out.push((p, *v as u16)),
                        None => w.add(format!("plant.inputs.{key}"), *at, format!("{n}: a signal on an ad or ext pin named in plant.driven_ad (counts in its range), or on a port_in or lsi_x pin (0 or 1)")),
                    }
                }
                out
            };
            let held = resolve_held(self, "held", &i_held);
            let held_running = resolve_held(self, "held_running", &i_held_running);
            // Followed inputs: an A/D or converter channel the plant drives, not modelled or held
            // already, against an output signal of the module's.
            let mut follows: Vec<Follow> = Vec::new();
            for (key, list) in [("follows", &i_follows), ("follows_supply", &i_follows_supply)] {
                for (names, nums, at) in list.iter().flatten() {
                    let (n, o) = (&names[0], &names[1]);
                    let input = sig(n).map(|s| s.pin).filter(|p| matches!(p, Pin::Ad(_) | Pin::Ext(_)) && pl_dad.as_ref().is_some_and(|d| d.contains(n)));
                    let taken = MODELLED.contains(&n.as_str()) || fpm_sig.as_deref() == Some(n.as_str()) || seen_held.contains(n);
                    let output = sig(o).map(|s| s.pin).filter(|p| matches!(p, Pin::Lso(_) | Pin::Bidi(_) | Pin::Hso(_) | Pin::Dco(_) | Pin::PortOut { .. } | Pin::Dev { .. } | Pin::DevBit { .. } | Pin::Reg { .. } | Pin::LsoX { .. }));
                    let law = match (key, nums.as_slice()) {
                        ("follows", [off, on]) if [off, on].iter().all(|v| v.fract() == 0.0 && (0.0..=1023.0).contains(*v)) => Some(FollowLaw::Counts { off: *off as u16, on: *on as u16 }),
                        ("follows_supply", [ratio]) if *ratio > 0.0 && *ratio <= 1.0 => Some(FollowLaw::Supply { ratio: *ratio }),
                        _ => None,
                    };
                    match (input, output, law) {
                        (Some(input), Some(output), Some(law)) if !taken => {
                            seen_held.push(n.clone());
                            follows.push(Follow { input, output, law });
                        }
                        _ => self.add(
                            format!("plant.inputs.{key}"),
                            *at,
                            format!("{n}: an ad or ext signal named in plant.driven_ad that the plant does not drive already, following {o}, an output signal, with {}", if key == "follows" { "whole counts 0-1023 off and on" } else { "a ratio above 0 and at most 1" }),
                        ),
                    }
                }
            }
            // An analogue input the plant may drive: on an ad or ext pin, in driven_ad, not taken.
            let free_input = |n: &String, seen: &[String]| sig(n).map(|s| s.pin).filter(|p| matches!(p, Pin::Ad(_) | Pin::Ext(_)) && pl_dad.as_ref().is_some_and(|d| d.contains(n)) && !MODELLED.contains(&n.as_str()) && fpm_sig.as_deref() != Some(n.as_str()) && !seen.contains(n));
            let out_pin = |n: &String| sig(n).map(|s| s.pin).filter(|p| matches!(p, Pin::Lso(_) | Pin::Bidi(_) | Pin::Hso(_) | Pin::Dco(_) | Pin::PortOut { .. } | Pin::Dev { .. } | Pin::DevBit { .. } | Pin::Reg { .. } | Pin::LsoX { .. }));
            let counts = |v: f64| (v.fract() == 0.0 && (0.0..=1023.0).contains(&v)).then_some(v as u16);
            let level = |v: f64| if v == 0.0 { Some(false) } else if v == 1.0 { Some(true) } else { None };
            // A digital input the plant may set: a port_in bit outside the DUCE/HLOS window, an
            // expander input bit (lsi_x), or an HSI line plant.driven_hsi does not name; not the
            // self-test input (the session grounds it), and not taken already.
            let free_digital = |n: &String, seen: &[String]| {
                let taken = fpm_sig.as_deref() == Some(n.as_str()) || st_sti.as_deref() == Some(n.as_str()) || seen.contains(n);
                sig(n)
                    .map(|s| s.pin)
                    .filter(|p| match *p {
                        Pin::PortIn { addr, .. } => !crate::bus65::DUCE_HLOS_WINDOW.contains(&addr),
                        Pin::LsiX { .. } => true,
                        Pin::Hsi(h) => dhsi.is_some_and(|m| m >> h & 1 == 0),
                        _ => false,
                    })
                    .filter(|_| !taken)
            };
            let mut states: Vec<(Pin, PlantState, u16, u16)> = Vec::new();
            for (names, nums, at) in i_states.iter().flatten() {
                // An analogue input reads counts, a digital one a level.
                let input = match free_input(&names[0], &seen_held) {
                    Some(pin) => Some((pin, counts(nums[0]), counts(nums[1]))),
                    None => free_digital(&names[0], &seen_held).map(|pin| (pin, level(nums[0]).map(u16::from), level(nums[1]).map(u16::from))),
                };
                match (input, PlantState::parse(&names[1])) {
                    (Some((pin, Some(off), Some(on))), Some(state)) => {
                        seen_held.push(names[0].clone());
                        states.push((pin, state, off, on));
                    }
                    _ => self.add("plant.inputs.states", *at, format!("{}: an ad or ext signal named in plant.driven_ad with whole counts 0-1023 off and on, or a port_in, lsi_x or hsi signal (an hsi pin not in plant.driven_hsi) with levels 0 or 1, that the plant does not drive already, and a state ({})", names[0], PlantState::NAMES.join(", "))),
                }
            }
            let mut runner = None;
            for (names, nums, at) in i_runner.iter().flatten() {
                if let [output] = names.as_slice() {
                    match out_pin(output) {
                        Some(output) if runner.is_none() => runner = Some(RunnerRow { output, feedback: None }),
                        _ => self.add("plant.inputs.runner", *at, format!("one row: {output}, an output signal (a row with no feedback input)")),
                    }
                    continue;
                }
                match (free_input(&names[0], &seen_held), out_pin(&names[1]), counts(nums[0])) {
                    (Some(input), Some(output), Some(open)) if runner.is_none() => {
                        seen_held.push(names[0].clone());
                        runner = Some(RunnerRow { output, feedback: Some((input, open)) });
                    }
                    _ => self.add("plant.inputs.runner", *at, format!("one row: {}, an ad or ext signal named in plant.driven_ad that the plant does not drive already, {}, an output signal, and the open line's whole counts 0-1023", names[0], names[1])),
                }
            }
            // The EGR feedback and regulator: one row, the input an analogue one the plant may drive.
            let mut egr = None;
            for (names, _, at) in i_egr.iter().flatten() {
                match (free_input(&names[0], &seen_held), out_pin(&names[1])) {
                    (Some(input), Some(output)) if egr.is_none() => {
                        seen_held.push(names[0].clone());
                        egr = Some((input, output));
                    }
                    _ => self.add("plant.inputs.egr", *at, format!("one row: {}, an ad or ext signal named in plant.driven_ad that the plant does not drive already, and {}, an output signal", names[0], names[1])),
                }
            }
            let out_levels = |w: &mut Walker, key: &str, list: &Option<Vec<InputRow>>| -> Vec<(Pin, bool)> {
                let mut out = Vec::new();
                for (names, nums, at) in list.iter().flatten() {
                    match (out_pin(&names[0]), level(nums[0])) {
                        (Some(pin), Some(on)) => out.push((pin, on)),
                        _ => w.add(format!("plant.inputs.{key}"), *at, format!("{}: an output signal and its level 0 or 1", names[0])),
                    }
                }
                out
            };
            let clutch = out_levels(self, "ac_clutch", &i_ac_clutch);
            if clutch.len() > 1 {
                self.add("plant.inputs.ac_clutch", piline, "one clutch output");
            }
            let ac_clutch = clutch.first().copied();
            // A cut-out relay in series with the driver's request: the clutch's command is the
            // driver's, and the module only takes it away. A module has one or the other.
            let cutout = out_levels(self, "ac_cutout", &i_ac_cutout);
            let cut_line = line_of(pit, "ac_cutout").unwrap_or(piline);
            if cutout.len() > 1 {
                self.add("plant.inputs.ac_cutout", cut_line, "one cut-out output");
            }
            if ac_clutch.is_some() && !cutout.is_empty() {
                self.add("plant.inputs.ac_cutout", cut_line, "not with ac_clutch: the module either commands the clutch or cuts the driver's request");
            }
            let ac_cutout = cutout.first().copied();
            let ac_switched = i_switches.iter().flatten().any(|(names, _, _)| names[1] == "ac");
            if ac_cutout.is_some() && !ac_switched {
                self.add("plant.inputs.ac_cutout", cut_line, "needs the driver's request in plant.inputs.switches (control ac): the cut-out follows the request it cuts");
            }
            let fans = out_levels(self, "fans", &i_fans);
            // Switches: a port_in bit, a bit of the expander's switch inputs (port_in at LSI B,
            // 0x0017, on a machine whose `expander` names the inputs command), or a bit of an
            // expander input register the loopback answers (lsi_x), or an HSI line the plant does
            // not drive otherwise (a bench rest-low line among them: the switch takes it over),
            // by a control.
            let mut switches: Vec<(Pin, DriverControl)> = Vec::new();
            for (names, _, at) in i_switches.iter().flatten() {
                let (n, c) = (&names[0], &names[1]);
                match (free_digital(n, &seen_held), DriverControl::parse(c)) {
                    (Some(pin), Some(control)) => {
                        seen_held.push(n.clone());
                        switches.push((pin, control));
                    }
                    _ => self.add("plant.inputs.switches", *at, format!("{n}: a port_in, lsi_x or hsi signal the plant does not drive already (port_in at 0x0017 with a [machine] expander inputs entry; an hsi pin not in plant.driven_hsi and not the self-test input), worked by one of {}", DriverControl::NAMES.join(", "))),
                }
            }
            // Monitors: an expander input bit (lsi_x) or an input port bit, watching an output signal.
            let mut monitors: Vec<Monitor> = Vec::new();
            for (names, nums, at) in i_monitors.iter().flatten() {
                let (n, o) = (&names[0], &names[1]);
                let input = sig(n).map(|s| s.pin).filter(|p| match *p {
                    Pin::LsiX { .. } => true,
                    Pin::PortIn { addr, .. } => !crate::bus65::DUCE_HLOS_WINDOW.contains(&addr) && addr != crate::bus65::LSI_B,
                    _ => false,
                });
                let taken = fpm_sig.as_deref() == Some(n.as_str()) || seen_held.contains(n);
                match (input, out_pin(o), level(nums[0]), level(nums[1])) {
                    (Some(input), Some(output), Some(on_level), Some(open_level)) if !taken => {
                        seen_held.push(n.clone());
                        monitors.push(Monitor { input, output, output_name: o.clone(), on_level, open_level });
                    }
                    _ => self.add("plant.inputs.monitors", *at, format!("{n}: an lsi_x or port_in signal the plant does not drive already, watching {o}, an output signal, with its levels 0 or 1 (driver on, line open)")),
                }
            }
            need(self, c, g_output.is_some(), "plant.ignition.output".into());
            // The simulator reads both with peek8 (engine.rs read_calibration).
            let byte_scalar = |id: &Option<String>| id.as_deref().and_then(|i| scalars.iter().find(|s| s.id == i && s.addr.is_some() && s.width == Some(Width::Byte))).cloned();
            let selector = byte_scalar(&g_selector);
            let ppc = byte_scalar(&g_ppc);
            // Optional: with none, output alone gives the kind.
            if pgt.get("selector").is_some() || pgt.get("edis_from").is_some() {
                need(self, c, selector.is_some(), "plant.ignition.selector naming a byte scalar with an address".into());
                need(self, c, g_edis_from.is_some(), "plant.ignition.edis_from".into());
            }
            need(self, c, ppc.is_some(), "plant.ignition.pips_per_cycle naming a byte scalar with an address".into());
            let curve = |w: &mut Walker, role: &str| -> Option<PlantCurve> {
                let f = functions.iter().find(|f| f.role.as_deref() == Some(role) && f.reference.is_some());
                need(w, c, f.is_some(), format!("a function with role {role} and its reference"));
                let f = f?;
                let unit = f.y_si.as_deref().unwrap_or(&f.def.y_unit);
                let curve = PlantCurve {
                    addr: f.def.addr,
                    raw: f.reference.clone().unwrap(),
                    width: f.def.width,
                    x_signed: f.def.x_signed,
                    y_signed: f.def.y_signed,
                    x_scale: f.def.x_scale,
                    y_scale: f.def.y_scale,
                    y_si_factor: unit_si(unit).map_or(1.0, |u| u.1),
                };
                // The plant inverts each curve by scanning its pairs with X falling.
                let falls = curve.raw.len() >= 2 && curve.raw.windows(2).all(|p| curve.x(p[0].0) > curve.x(p[1].0));
                need(w, c, falls, format!("function.{} (role {role}) with at least two reference pairs and X falling strictly", f.id));
                falls.then_some(curve)
            };
            let maf = curve(self, "maf.curve");
            let thermistor = curve(self, "thermistor.curve");
            // Optional: a module whose dead-time curve is not traced takes none.
            let dead_time = if functions.iter().any(|f| f.role.as_deref() == Some("injectors.dead_time")) { curve(self, "injectors.dead_time").map(Some) } else { Some(None) };
            // F2: a MAP input names a signal on an HSI pin the plant drives, and needs the
            // strategy's own transfer (role map.curve).
            let map: Option<Option<MapInput>> = match &pl_map_input {
                None => Some(None),
                Some(n) => {
                    let hsi = sig_pin(n, "hsi");
                    need(self, c, hsi.is_some(), "plant.map_input naming a signal on an hsi pin".into());
                    let driven = match (hsi, pl_dhsi.as_ref()) {
                        (Some(h), Some(names)) => names.iter().any(|d| sig_pin(d, "hsi") == Some(h)),
                        _ => false,
                    };
                    need(self, c, hsi.is_none() || driven, "plant.map_input's signal in plant.driven_hsi".into());
                    let curve = curve(self, "map.curve");
                    match (hsi, curve) {
                        (Some(hsi), Some(curve)) if driven => Some(Some(MapInput { hsi, curve })),
                        _ => None,
                    }
                }
            };
            let inj_hso: Option<Vec<u8>> = inj.into_iter().collect();
            (|| {
                let (tar, sccs) = (tar?, sccs?);
                let (driven_ad, driven_ext) = driven?;
                Some(EngineProfile {
                    pip_hsi: pip?,
                    idm_hsi: idm?,
                    vss_hsi: vss?,
                    vss_cap,
                    vss_pulse_us: pl_vss_pulse,
                    bp_hsi: bp?,
                    spark_hso: spark?,
                    inj_hso: inj_hso?,
                    inj_bank: pl_banks.clone()?,
                    driven_hsi: dhsi?,
                    driven_ad,
                    driven_ext,
                    ad: PlantAd {
                        tar: tar.map(|t| t.0),
                        vcal: vcal?,
                        vpwr: vpwr?,
                        sccs: sccs.map(|t| t.0),
                        ego2: ego2_in?,
                        ego3: ego3_in?,
                        ego4: ego4_in?,
                        maf: maf_in?,
                        tp: tp_in?,
                        ect: ect_in?,
                        act: act_in?,
                        nds: nds?,
                        ego1: ego1_in?,
                        evp: evp?,
                    },
                    evr: evr?,
                    isc: isc?,
                    isc_hlos: isc_hlos?,
                    boost_solenoid: boost_solenoid?,
                    map: map?,
                    am1: am1?,
                    am2: am2?,
                    inj_cylinders: pl_cyls.clone(),
                    isc_flow: pl_isc_flow.clone(),
                    cid_hsi: pl_dhsi.as_ref().filter(|v| v.iter().any(|n| n == "cid")).and_then(|_| sig_pin("cid", "hsi")),
                    pips_per_rev: pl_ppr? as u8,
                    transmission,
                    inputs: PlantInputs {
                        tar_counts: tar.map(|t| t.1),
                        vcal_counts: i_vcal.map(|v| v as u16),
                        vpwr_volts_per_count: i_vpwr,
                        sccs_counts: sccs.map(|t| t.1),
                        nds_neutral_counts: if nds_named { Some(i_ndsn? as u16) } else { None },
                        nds_in_gear_counts: if nds_named { Some(i_ndsg? as u16) } else { None },
                        maf_vcal_ratio: i_ratio,
                        ego_inverted: i_ego?,
                        ego_network: ego_network?,
                        ego_post_tau_s: i_post_tau.filter(|_| post_named),
                        ego_word_step: i_ego_step.map_or(1, |v| v as u16),
                        maf_zero_flow_counts: i_maf0.map_or(117, |v| v as u16),
                        held: held.clone(),
                        held_running: held_running.clone(),
                        follows: follows.clone(),
                        egr,
                        switches: switches.clone(),
                        states: states.clone(),
                        runner,
                        ac_clutch,
                        ac_cutout,
                        fans: fans.clone(),
                        monitors: monitors.clone(),
                    },
                    ignition: IgnitionProfile { output: g_output.clone()?, selector, edis_from: g_edis_from, pips_per_cycle: ppc?, idm_inverted: g_idm_inverted, saw_restart: g_saw_restart, msd_max_rpm: g_msd_max_rpm, stage_in_ecu: g_stage_in_ecu },
                    maf: maf?,
                    thermistor: thermistor?,
                    dead_time: dead_time?,
                })
            })()
        } else {
            None
        };
        // phase
        let phase = if has(Capability::Phase) {
            let mut roles = Vec::new();
            let mut whole = true;
            for (role, kind) in PHASE_ROLES {
                match phase_map.as_ref().and_then(|m| m.iter().find(|(r, _)| *r == role)) {
                    Some((_, t)) if t.starts_with(&format!("{kind}.")) => roles.push((role, t.clone())),
                    _ => {
                        whole = false;
                        need(self, Capability::Phase, false, format!("phase.{role} naming a {kind} entry"));
                    }
                }
            }
            // The optional roles: each one present names its kind (mapping refused it otherwise);
            // egosss and egocl1 come together.
            for (role, _) in PHASE_OPTIONAL_ROLES {
                if let Some((_, t)) = phase_map.as_ref().and_then(|m| m.iter().find(|(r, _)| *r == role)) {
                    roles.push((role, t.clone()));
                }
            }
            let has_role = |r: &str| roles.iter().any(|(q, _)| *q == r);
            if has_role("egosss") != has_role("egocl1") {
                whole = false;
                need(self, Capability::Phase, false, "phase.egosss and phase.egocl1 together (the EGO switch count and its limit), or neither".into());
            }
            let chain = phase_chain.filter(|c| !c.is_empty());
            need(self, Capability::Phase, chain.is_some(), "a phase.chain of the closed-loop tests in ROM order".into());
            // The reader's no-PIP and stalling tests are the strategy's own; without them it would
            // never show the key-on, prime or stalling phase. The self-test and region tests may be
            // left out (no self-test phase; part throttle).
            let preds = phase_predicates.as_deref().unwrap_or_default();
            for name in ["no_pip", "stalling"] {
                need(self, Capability::Phase, preds.iter().any(|p| p.reason == name), format!("a phase.predicates item with test = \"{name}\""));
            }
            match chain {
                Some(chain) if whole => Some(PhaseMap { roles, chain, predicates: phase_predicates.unwrap_or_default() }),
                _ => None,
            }
        } else {
            None
        };

        // Conflicts, file order by entry line.
        let mut conflicts: Vec<(usize, String, String)> = Vec::new();
        let mut push = |kind: &str, id: &str, m: &Meta| {
            if let Some(c) = &m.conflict {
                conflicts.push((m.line, format!("{kind}.{id}"), c.clone()));
            }
        };
        members.iter().for_each(|e| push("members", &e.id, &e.meta));
        axes.iter().for_each(|e| push("axis", &e.id, &e.meta));
        tables.iter().for_each(|e| push("table", &e.id, &e.meta));
        functions.iter().for_each(|e| push("function", &e.id, &e.meta));
        scalars.iter().for_each(|e| push("scalar", &e.id, &e.meta));
        flags.iter().for_each(|e| push("flag", &e.id, &e.meta));
        ram.iter().for_each(|e| push("ram", &e.id, &e.meta));
        relations.iter().for_each(|e| push("relation", &e.id, &e.meta));
        signals.iter().for_each(|e| push("signal", &e.name, &e.meta));
        conflicts.sort_by_key(|c| c.0);

        // dcl
        let dcl = if has(Capability::Dcl) {
            let mut missing = Vec::new();
            let p = match &dcl_fields {
                Some(f) => f.profile(&mut missing),
                None => {
                    need(self, Capability::Dcl, false, "[dcl] (§4.19)".into());
                    None
                }
            };
            for k in missing {
                need(self, Capability::Dcl, false, format!("dcl.{k} (FACT or INFERENCE)"));
            }
            if let (Some(p), Some(f)) = (&p, &dcl_fields) {
                // Go CART changes the mode from UART to CART, which HWREF allows only with the
                // reset bit (bit 7; §16-4.2.2), and the strategies serve the frames from the CART
                // interrupt (bit 4): X1L 0x93, ZA0 0x92 (cart-register-map.md §4).
                let c = p.go_cart_ccr;
                if c & 0x08 != 0 || c & 0x90 != 0x90 || crate::cart::baud_of(c) != p.cart_baud {
                    self.add("dcl.go_cart_ccr", f.line_of("go_cart_ccr"), format!("CCR {c} (0x{c:02X}) does not select CART mode at {} baud with the reset and interrupt bits (7 and 4)", p.cart_baud));
                }
            }
            p
        } else {
            None
        };

        // pats, obd and hlos (EEC-V V4a).
        let machine = self.machine(&ram);
        // A capture pin names a capture of the machine (automatics T3).
        for sg in &signals {
            // A channel of a selected data word is one of its select's codes.
            if let Pin::Dev { addr, ch } | Pin::DevBit { addr, ch, .. } = sg.pin {
                if let Some(d) = machine.device_select.iter().find(|d| d.data == addr) {
                    if usize::from(ch) >= d.codes.len() && d.odd_codes.is_empty() {
                        let l = self.section("signals").map_or(1, |(_, l)| l);
                        self.add(format!("signal.{}.pin", sg.name), l, format!("{}: device_select gives 0x{addr:04X} {} channels", sg.pin, d.codes.len()));
                    }
                }
            }
            // A bit of the expander's switch inputs needs the machine's inputs command.
            if matches!(sg.pin, Pin::PortIn { addr, .. } if addr == crate::bus65::LSI_B) && machine.expander.inputs.is_none() {
                let l = self.section("signals").map_or(1, |(_, l)| l);
                self.add(format!("signal.{}.pin", sg.name), l, format!("{} is a bit of the expander's switch inputs: [machine] expander names no inputs command", sg.pin));
            }
            if let Pin::Cap { addr } = sg.pin {
                if !machine.captures.iter().any(|c| c.base == addr) {
                    let l = self.section("signals").map_or(1, |(_, l)| l);
                    self.add(format!("signal.{}.pin", sg.name), l, format!("{} names no [machine] captures entry", sg.pin));
                }
            }
        }
        let pats = if has(Capability::Pats) {
            let c = Capability::Pats;
            match &pats_fields {
                None => {
                    need(self, c, false, "[profile.pats]".into());
                    None
                }
                Some((l, route, immobilised, switch, off, balance, query, (ok, wrong, none))) => {
                    need(self, c, route.is_some(), "profile.pats.route".into());
                    let flagged = matches!(route, Some(PatsRoute::State | PatsRoute::Switch | PatsRoute::Module));
                    need(self, c, !flagged || immobilised.is_some(), "profile.pats.immobilised (the strategy's own flag) for route state, switch or module".into());
                    let is_module = *route == Some(PatsRoute::Module);
                    let is_switch = *route == Some(PatsRoute::Switch);
                    // The module's keys: required for route "module"; with route "switch" they
                    // make route "module" a choice a session may take in the tune's place.
                    let module_keys = query.is_some() || ok.is_some() || wrong.is_some() || none.is_some();
                    if is_module || (is_switch && module_keys) {
                        need(self, c, query.is_some(), "profile.pats.query".into());
                        need(self, c, ok.is_some(), "profile.pats.ok".into());
                        need(self, c, machine.scp.is_some(), "[machine.scp], the bus controller the module answers through".into());
                    } else if module_keys {
                        self.add("profile.pats", *l, "query, ok, wrong and none go with route \"module\" (or \"switch\", as the module a session may choose)");
                    }
                    let module = match (is_module || is_switch, query, ok) {
                        (true, Some(query), Some(ok)) => Some(PatsModule { query: query.clone(), ok: *ok, wrong: *wrong, none: *none }),
                        _ => None,
                    };
                    let s = switch.as_deref().and_then(|id| scalars.iter().find(|s| s.id == id && s.addr.is_some() && s.width == Some(Width::Byte)));
                    if is_switch {
                        need(self, c, s.is_some(), "profile.pats.switch naming a byte scalar with an address".into());
                        need(self, c, off.is_some(), "profile.pats.off".into());
                    } else if is_module {
                        // The tune with the immobiliser switched off, a session may choose in the module's place.
                        if switch.is_some() != off.is_some() || (balance.is_some() && off.is_none()) || (switch.is_some() && s.is_none()) {
                            self.add("profile.pats", *l, "with route \"module\", switch (a byte scalar with an address) and off come together, balance only with them");
                        }
                    } else if switch.is_some() || off.is_some() || balance.is_some() {
                        self.add("profile.pats", *l, "switch, off and balance go with route \"switch\" (or \"module\", as the tune a session may choose)");
                    }
                    let state = *route == Some(PatsRoute::State);
                    need(self, c, state == !machine.pats_state.is_empty(), "machine.pats_state exactly when the route is \"state\"".into());
                    let immobilised = immobilised.as_deref().and_then(|id| ram.iter().find(|r| r.id == id)).cloned();
                    if let Some(r) = immobilised.as_ref().filter(|r| !matches!(r.loc, RamLoc::Bit { .. } | RamLoc::Value { flag: true, .. })) {
                        self.add("profile.pats.immobilised", *l, format!("ram.{} is not a flag (a bit, or a value read as a flag)", r.id));
                    }
                    let off = match (s, off) {
                        (Some(s), Some(value)) => Some(PatsOff { switch: crate::addr::Addr { bank: s.bank, addr: s.addr.expect("checked") }, value: *value, balance: *balance }),
                        _ => None,
                    };
                    route.map(|route| PatsProfile { route, immobilised, off, module })
                }
            }
        } else {
            None
        };
        // The stored codes (EEC-V V4f): the table's entries are bytes for decimal codes, words for
        // OBD-II ones; the RAM covers every entry (a bit, or a record, each); both lie inside the
        // 64 KB space. Checked wherever the two are named, and built with the capability.
        let stored = {
            let table = st_code_table.as_deref().and_then(|i| scalars.iter().find(|s| s.id == i)).cloned();
            let ram_e = st_stored.as_deref().and_then(|i| ram.iter().find(|r| r.id == i)).cloned();
            let format = match st_format.as_deref() {
                Some("obd2") => CodeFormat::Obd2,
                Some("bcd") => CodeFormat::Bcd,
                _ => CodeFormat::Decimal,
            };
            let layout = match (st_record_bytes, st_mask) {
                (Some(b), Some(m)) if records => StoredLayout::Records { bytes: b as u8, mask: m as u8 },
                _ => StoredLayout::Bits,
            };
            match (table, ram_e) {
                (Some(table), Some(ram_e)) => {
                    let at = |k: &str| line_of(stt, k).unwrap_or(stline);
                    let w: usize = if table.width == Some(Width::Word) { 2 } else { 1 };
                    let fits = match format {
                        CodeFormat::Decimal => table.width == Some(Width::Byte),
                        CodeFormat::Obd2 => table.width == Some(Width::Word),
                        CodeFormat::Bcd => matches!(table.width, Some(Width::Byte | Width::Word)),
                    };
                    if table.addr.is_none() || !fits {
                        let what = match format {
                            CodeFormat::Decimal => "byte",
                            CodeFormat::Obd2 => "word",
                            CodeFormat::Bcd => "byte or word",
                        };
                        self.add("self_test.code_table", at("code_table"), format!("names a {what} array with an address (code_format {})", format.name()));
                    }
                    let entries = st_count.map_or(table.count, |c| c as usize);
                    if entries > table.count {
                        self.add("self_test.stored_count", at("stored_count"), format!("at most the table's {} entries", table.count));
                    }
                    if table.addr.is_some_and(|a| a as usize + table.count * w > 0x10000) {
                        self.add("self_test.code_table", at("code_table"), "the table runs past 0xFFFF");
                    }
                    let (bytes, start) = match &ram_e.loc {
                        RamLoc::Value { addr, width: Width::Byte, .. } => (Some(ram_e.count), *addr as usize),
                        RamLoc::Value { addr, width: Width::Word, .. } => (Some(2 * ram_e.count), *addr as usize),
                        _ => (None, 0),
                    };
                    let needs = match layout {
                        StoredLayout::Bits => entries.div_ceil(8),
                        StoredLayout::Records { bytes, .. } => entries * bytes as usize,
                    };
                    if !bytes.is_some_and(|b| b >= needs && start + b <= 0x10000) {
                        self.add("self_test.stored_codes", at("stored_codes"), format!("names a byte or word array of at least {needs} bytes below 0x10000 (one {} for each of {entries} entries)", if layout == StoredLayout::Bits { "bit" } else { "record" }));
                    }
                    Some(StoredCodes { table, ram: ram_e, layout, format, entries })
                }
                _ => None,
            }
        };
        // The table, whatever the capabilities: the codes the strategy can store, for their
        // descriptions (scan-tool plan §3.5).
        let code_table = stored.clone();
        let obd = if has(Capability::Obd) {
            need(self, Capability::Obd, stored.is_some(), "self_test.code_table and self_test.stored_codes".into());
            stored
        } else {
            None
        };
        // The fault lamp (`self_test.mil`): a signal on any output the module drives (an LSO
        // bit, a port bit, a device channel or bit, a DUCE channel), read with the self-test
        // or the stored codes, whichever the strategy has.
        let mil_pin = st_mil.as_deref().and_then(sig).map(|s| s.pin);
        let mil = mil_pin.filter(|p| p.is_output());
        if st_mil.is_some() && mil.is_none() {
            self.add("self_test.mil", line_of(stt, "mil").unwrap_or(stline), "mil names a signal on an output pin");
        }
        let mil = mil.filter(|_| has(Capability::SelfTest) || has(Capability::Obd));
        if has(Capability::Hlos) {
            need(self, Capability::Hlos, machine.has_duce_hlos(), "the DUCE and HLOS window in machine.mmio".into());
        }
        // The 8065's own keys and capability on a strategy its catalogue entry calls EEC-IV.
        if description.catalogue.as_ref().is_some_and(|c| c.family == "EEC-IV") {
            let mline = self.section("machine").map_or(1, |(_, l)| l);
            for (k, set) in [("lsi_model", machine.lsi_model.is_some()), ("mmio", machine.mmio.is_some()), ("device_select", !machine.device_select.is_empty()), ("captures", !machine.captures.is_empty()), ("expander", !machine.expander.is_empty()), ("scp", machine.scp.is_some())] {
                if set {
                    self.add(format!("machine.{k}"), mline, format!("{k} is an 8065's, and the catalogue gives this strategy as EEC-IV"));
                }
            }
            if has(Capability::Hlos) {
                need(self, Capability::Hlos, false, "an EEC-V strategy (the DUCE is an 8065 machine's)".into());
            }
        }
        // The scan tool's requests (§4.20): on the machine's bus controller.
        if let Some(f) = &scan_fields {
            if machine.scp.is_none() {
                self.add("scan.bus", f.line, "bus \"scp\" needs [machine.scp], the bus controller the module answers through");
            }
        }
        let scan = if has(Capability::Scan) {
            need(self, Capability::Scan, scan_fields.as_ref().is_some_and(|f| f.profile.is_some()), "[scan] with bus, protocol, pid_file and modes (§4.20)".into());
            scan_fields.filter(|_| machine.scp.is_some()).and_then(|f| f.profile)
        } else {
            None
        };
        // The self-test's requests are physical modes the strategy answers.
        if let (Some(l), Some(sc)) = (&st_link, &scan) {
            for (key, req) in [("koeo", &l.koeo), ("koer", &l.koer), ("results", &l.results)] {
                if !sc.physical.contains(&req[0]) {
                    self.add(format!("self_test.link.{key}"), l.line, format!("mode {:#04x} is not in [scan] physical", req[0]));
                }
            }
        }
        // The self-test's prompt: its control must work an input through [plant.inputs]
        // switches, or no routine (on the bench or the engine) could answer it.
        if let Some((prompt, l)) = st_prompt {
            let mapped = engine.as_ref().is_some_and(|e| e.inputs.switches.iter().any(|&(_, c)| c == prompt.control));
            if !mapped {
                self.add("self_test.prompt.control", l, format!("{}: [plant.inputs] switches maps no input to it, so nothing can answer the prompt", prompt.control.name()));
            } else if let Some(t) = self_test.as_mut() {
                t.prompt = Some(prompt);
            }
        }
        // The engine-running test's switches: each must work an input through [plant.inputs]
        // switches, as the prompt's control must.
        let mut koer_switches = Vec::new();
        if let Some((list, l)) = koer_raw {
            for c in list {
                if engine.as_ref().is_some_and(|e| e.inputs.switches.iter().any(|&(_, s)| s == c)) {
                    koer_switches.push(c);
                } else {
                    self.add("self_test.koer_switches", l, format!("{}: [plant.inputs] switches maps no input to it, so nothing can work it", c.name()));
                }
            }
        }
        let profile = Profile { capabilities, key_cycle, self_test, dashboard, bench, engine, phase, labels, dcl, pats, obd, mil, scan, code_table, self_test_link: st_link, idle_rpm, ratio_learning, koer_switches };
        let codes = self.codes_section();
        let harness = self.connector_section(&signals);
        let checksum = self.checksum_section();
        Some(StrategyLedger {
            source: source.to_string(),
            origin: match at {
                Where::Library => Origin::Library,
                Where::Beside => Origin::Beside,
            },
            extends: None,
            key: key?,
            aliases,
            strategy,
            name,
            short_name,
            signature,
            members,
            reference,
            identity: identity_meta,
            sources: self.sources.clone(),
            definition,
            axes,
            tables,
            functions,
            scalars,
            flags,
            ram,
            relations,
            signals,
            harness,
            profile,
            machine,
            codes,
            checksum,
            conflicts: conflicts.into_iter().map(|(_, p, t)| (p, t)).collect(),
            description,
            tree: self.tree.clone(),
        })
    }

    /// A Form B field's `v` (absent, or an UNKNOWN field: `None`).
    fn field_v(&mut self, path: &str, t: &Table, line: usize, key: &str) -> Option<Value> {
        self.field(path, t, line, key, false).and_then(|f| f.v)
    }

    /// `[self_test.link]` (§4.14): `koeo`, `koer` and `results`, each the request's data bytes
    /// (1 to 7, a mode below 0x40 first) with its run; `started`, the start answer's last byte
    /// when the test started; `deadline_s`, how long the results may take.
    fn self_test_link(&mut self, t: &Table, line: usize) -> Option<SelfTestLink> {
        self.keys("self_test.link", t, &["koeo", "koer", "results", "started", "deadline_s"], false);
        let bytes = |w: &mut Walker, key: &str| -> Option<Vec<u8>> {
            match w.field_v("self_test.link", t, line, key) {
                Some(Value::Array(a)) if (1..=7).contains(&a.len()) => {
                    let v: Option<Vec<u8>> = a.iter().map(|x| x.as_int().filter(|b| (0..=255).contains(b)).map(|b| b as u8)).collect();
                    match v {
                        None => w.add(format!("self_test.link.{key}"), line_of(t, key).unwrap_or(line), "each byte is 0 to 255"),
                        // A request mode is below 0x40: its answer is the mode + 0x40 (J1979 §6.1).
                        Some(ref b) if !(1..0x40).contains(&b[0]) => w.add(format!("self_test.link.{key}"), line_of(t, key).unwrap_or(line), "the first byte is a request mode, 1 to 63"),
                        Some(_) => {}
                    }
                    v.filter(|b| (1..0x40).contains(&b[0]))
                }
                Some(_) => {
                    w.add(format!("self_test.link.{key}"), line_of(t, key).unwrap_or(line), "a request of 1 to 7 bytes");
                    None
                }
                None => {
                    w.add(format!("self_test.link.{key}"), line, "missing (FACT or INFERENCE)");
                    None
                }
            }
        };
        let (koeo, koer, results) = (bytes(self, "koeo"), bytes(self, "koer"), bytes(self, "results"));
        let started = match self.field_v("self_test.link", t, line, "started") {
            Some(Value::Int(b)) if (0..=255).contains(&b) => Some(b as u8),
            Some(_) => {
                self.add("self_test.link.started", line_of(t, "started").unwrap_or(line), "a byte, 0 to 255");
                None
            }
            None => {
                self.add("self_test.link.started", line, "missing (FACT or INFERENCE)");
                None
            }
        };
        let deadline_s = match self.field_v("self_test.link", t, line, "deadline_s").and_then(|v| v.as_f64()) {
            Some(x) if x > 0.0 && x <= 600.0 => Some(x),
            Some(_) => {
                self.add("self_test.link.deadline_s", line_of(t, "deadline_s").unwrap_or(line), "seconds, above 0 and at most 600");
                None
            }
            None => {
                self.add("self_test.link.deadline_s", line, "missing (FACT or INFERENCE): seconds");
                None
            }
        };
        Some(SelfTestLink { koeo: koeo?, koer: koer?, results: results?, started: started?, deadline_s: deadline_s?, line })
    }

    /// `[codes]` (§4.23): the code families the strategy's descriptions come from, in look-up
    /// order, and `[codes.text]`, its own entries (`label = "UNKNOWN"` with no `v`: no
    /// description applies to this strategy, whatever a family says).
    fn codes_section(&mut self) -> CodeRefs {
        let Some((t, line)) = self.section("codes") else { return CodeRefs::default() };
        self.keys("codes", t, &["families", "text"], false);
        let mut refs = CodeRefs::default();
        let lk = |k: &str| line_of(t, k).unwrap_or(line);
        let fam = self.field("codes", t, line, "families", false);
        refs.families_label = fam.as_ref().and_then(|f| f.label);
        match fam.and_then(|f| f.v) {
            Some(Value::Array(a)) if !a.is_empty() && a.len() <= 8 => {
                for v in a {
                    match v.as_str() {
                        Some(f) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') => refs.families.push(f.to_string()),
                        _ => self.add("codes.families", lk("families"), "a family is a file stem of definitions/codes/ (lower-case letters, digits and hyphens)"),
                    }
                }
            }
            Some(_) => self.add("codes.families", lk("families"), "a list of 1 to 8 families"),
            None => {}
        }
        if let Some(Value::Table(own)) = t.get("text") {
            for e in &own.entries {
                let path = format!("codes.text.{}", e.key);
                let ok_key = (!e.key.is_empty() && e.key.len() <= 4 && e.key.bytes().all(|b| b.is_ascii_digit())) || crate::codes::code_fits(crate::codes::CodeStyle::Obd2, &e.key);
                if !ok_key {
                    self.add(path.clone(), e.line, "a code is digits (EEC-IV) or a letter and four hex digits (OBD-II)");
                    continue;
                }
                let Value::Table(x) = &e.value else {
                    self.add(path, e.line, "an entry is { v, label, src }, or { label = \"UNKNOWN\", src } for no description");
                    continue;
                };
                let label = x.get("label").and_then(Value::as_str);
                let src = x.get("src").and_then(Value::as_str).filter(|s| !s.is_empty());
                let Some(src) = src else {
                    self.add(path, e.line, "no src");
                    continue;
                };
                match (label, x.get("v").and_then(Value::as_str)) {
                    (Some("UNKNOWN"), None) => refs.own.push((e.key.clone(), None)),
                    (Some(l @ ("FACT" | "INFERENCE")), Some(v)) if crate::codes::text_fits(v) => refs.own.push((
                        e.key.clone(),
                        Some(crate::codes::CodeText { text: v.into(), label: if l == "FACT" { crate::defs::Label::Fact } else { crate::defs::Label::Inference }, src: src.into(), family: None }),
                    )),
                    (Some("FACT" | "INFERENCE"), Some(_)) => self.add(path, e.line, format!("v is one line of 1 to {} characters with no trailing period", crate::codes::MAX_TEXT)),
                    _ => self.add(path, e.line, "v with label FACT or INFERENCE, or label UNKNOWN with no v"),
                }
            }
        }
        refs
    }

    /// `[checksum]` (§4.25): the word a save may set so the image's own checksum holds, as
    /// traced in the ROM: `fix` (an even address, banked on an 8065), with `label` FACT or
    /// INFERENCE and `src`. An UNKNOWN word is no word: the section is left out until traced.
    fn checksum_section(&mut self) -> Option<ChecksumFix> {
        let (t, line) = self.section("checksum")?;
        self.keys("checksum", t, &["fix"], true);
        let at = self.cal_addr("checksum", t, line, "fix", true);
        let label = match t.get("label").and_then(Value::as_str) {
            Some("FACT") => Some(Label::Fact),
            Some("INFERENCE") => Some(Label::Inference),
            _ => {
                self.add("checksum.label", line_of(t, "label").unwrap_or(line), "label is FACT or INFERENCE: a word not traced is left out");
                None
            }
        };
        let src = t.get("src").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
        if src.is_none() {
            self.add("checksum.src", line, "no src: the trace that found the word");
        }
        if let Some(a) = at.filter(|a| a.addr % 2 != 0 || a.addr < 0x2000) {
            self.add("checksum.fix", line_of(t, "fix").unwrap_or(line), format!("{a} is not an even ROM address (0x2000 and up)"));
            return None;
        }
        Some(ChecksumFix { at: at?, label: label?, src: src? })
    }

    /// `[connector]` (§4.24): harness pins with no traced signal, keyed by pin number, each
    /// `{ function, label, src }` (and `note`, `conflict`). A pin no signal's `connector` holds.
    fn connector_section(&mut self, signals: &[Signal]) -> Vec<HarnessPin> {
        let Some((t, line)) = self.section("connector") else { return Vec::new() };
        if t.entries.len() > MAX_HARNESS_PINS {
            self.add("connector", line, format!("at most {MAX_HARNESS_PINS} pins"));
            return Vec::new();
        }
        let mut out: Vec<HarnessPin> = Vec::new();
        for e in &t.entries {
            let path = format!("connector.{}", e.key);
            let pin = e.key.parse::<u16>().ok().filter(|n| (1..=crate::connector::MAX_PINS).contains(n));
            let Some(pin) = pin else {
                self.add(path, e.line, format!("a key is a pin number 1-{}", crate::connector::MAX_PINS));
                continue;
            };
            let Value::Table(x) = &e.value else {
                self.add(path, e.line, "a pin is { function, label, src }");
                continue;
            };
            self.keys(&path, x, &["function", "label", "src", "note", "conflict"], false);
            let function = self.str_(&path, x, e.line, "function", true);
            let function = match function {
                Some(f) if !f.trim().is_empty() && f.chars().count() <= MAX_HARNESS_FUNCTION && !f.contains('\n') => Some(f),
                Some(_) => {
                    self.add(format!("{path}.function"), e.line, format!("function is one line of 1 to {MAX_HARNESS_FUNCTION} characters"));
                    None
                }
                None => None,
            };
            let meta = self.meta(&path, x, e.line);
            // FACT and INFERENCE without a src are refused by `meta`; UNKNOWN needs one here.
            if meta.src.is_none() && (x.get("label").is_none() || meta.label == Label::Unknown) {
                self.add(format!("{path}.src"), e.line, "a harness pin needs a label and a src (the chart it is read from)");
            }
            if let Some(s) = signals.iter().find(|s| s.connector.as_ref().is_some_and(|c| c.pin == pin)) {
                self.add(path.clone(), e.line, format!("pin {pin} is signal.{}'s connector pin", s.name));
                continue;
            }
            if let Some(function) = function {
                out.push(HarnessPin { pin, function, meta });
            }
        }
        out.sort_by_key(|h| h.pin);
        out
    }

    /// `[scan]` (§4.20): the bus, the framing, the PID file and the modes, each with its run.
    fn scan_section(&mut self) -> Option<ScanFields> {
        let (t, line) = self.section("scan")?;
        let p = "scan";
        self.keys(p, t, &SCAN_KEYS, false);
        let lk = |k: &str| line_of(t, k).unwrap_or(line);
        let bus = match t.get("bus") {
            Some(Value::Str(b)) if b == "scp" => true,
            Some(v) => {
                self.add("scan.bus", lk("bus"), format!("bus is \"scp\" (the machine's bus controller), not {}", match v {
                    Value::Str(s) => format!("\"{s}\""),
                    v => format!("a {}", v.kind()),
                }));
                false
            }
            None => {
                self.add("scan.bus", line, "no bus (\"scp\")");
                false
            }
        };
        let protocol = match self.field_v(p, t, line, "protocol") {
            Some(Value::Str(s)) if SCAN_PROTOCOLS.contains(&s.as_str()) => Some(s),
            Some(v) => {
                self.add("scan.protocol", lk("protocol"), format!("protocol is one of {SCAN_PROTOCOLS:?}, not {v:?}"));
                None
            }
            None => None,
        };
        let pid_file = match self.field_v(p, t, line, "pid_file") {
            Some(Value::Str(s)) if !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') => Some(s),
            Some(_) => {
                self.add("scan.pid_file", lk("pid_file"), "pid_file names a file of definitions/obd/ by its stem (lower-case letters, digits and hyphens)");
                None
            }
            None => None,
        };
        let modes = |w: &mut Walker, key: &str, lo: i64, hi: i64| -> Option<Vec<u8>> {
            match w.field_v(p, t, line, key)? {
                Value::Array(a) if !a.is_empty() && a.len() <= 64 => {
                    let v: Option<Vec<u8>> = a.iter().map(|x| x.as_int().filter(|m| (lo..=hi).contains(m)).map(|m| m as u8)).collect();
                    if v.is_none() {
                        w.add(format!("scan.{key}"), lk(key), format!("each mode is {lo} to {hi}"));
                    }
                    v
                }
                _ => {
                    w.add(format!("scan.{key}"), lk(key), "a list of 1 to 64 modes");
                    None
                }
            }
        };
        let functional = modes(self, "modes", 1, 15);
        let physical = if t.get("physical").is_some() { modes(self, "physical", 1, 255) } else { Some(Vec::new()) };
        let profile = match (bus, protocol, pid_file, functional, physical) {
            (true, Some(_), Some(pid_file), Some(modes), Some(physical)) => Some(ScanProfile { protocol: ScanProtocol::J1979Pwm, pid_file, modes, physical }),
            _ => None,
        };
        Some(ScanFields { line, profile })
    }

    /// `[dcl]` and `[dcl.pids]` (§4.19).
    fn dcl_section(&mut self) -> Option<DclFields> {
        let (t, line) = self.section("dcl")?;
        let p = "dcl";
        self.keys(p, t, &DCL_KEYS, false);
        let lines = DCL_KEYS.iter().filter_map(|k| line_of(t, k).map(|l| (*k, l))).collect();
        let mut f = DclFields {
            line,
            lines,
            page: None,
            uart_baud: None,
            cart_baud: None,
            go_cart_ccr: None,
            row_limit: None,
            command_table: None,
            status_table: None,
            pid_table: None,
            faults: Vec::new(),
            koeo: Vec::new(),
            koeo_list: None,
            pids: Vec::new(),
            koer: Vec::new(),
            koeo_release: None,
            clear: None,
            sti: None,
            test_flags: None,
            engine_flags: None,
            steps: None,
            pid_count: None,
            exec_lock_mask: None,
            override_gate_bit: None,
            pause: Vec::new(),
            commands: Vec::new(),
            error_bits: Vec::new(),
        };
        let lk = |k: &str| line_of(t, k).unwrap_or(line);
        // An address field.
        let addr = |w: &mut Walker, key: &str| -> Option<u16> {
            match w.field_v(p, t, line, key)? {
                Value::Str(s) => match Addr::parse(&s) {
                    Ok(Addr { bank: None, addr }) => Some(addr),
                    Ok(_) => {
                        w.add(format!("{p}.{key}"), lk(key), "the DCL and self-test models read the plain space; a banked address here waits for EEC-V V4a");
                        None
                    }
                    Err(e) => {
                        w.add(format!("{p}.{key}"), lk(key), e);
                        None
                    }
                },
                v => {
                    w.add(format!("{p}.{key}"), lk(key), format!("v is an address string, not a {}", v.kind()));
                    None
                }
            }
        };
        // An integer field in lo..=hi.
        let int = |w: &mut Walker, key: &str, lo: i64, hi: i64| -> Option<i64> {
            match w.field_v(p, t, line, key)? {
                Value::Int(i) if (lo..=hi).contains(&i) => Some(i),
                Value::Int(i) => {
                    w.add(format!("{p}.{key}"), lk(key), format!("{i} is outside {lo}-{hi}"));
                    None
                }
                v => {
                    w.add(format!("{p}.{key}"), lk(key), format!("v is an integer, not a {}", v.kind()));
                    None
                }
            }
        };
        let rate = |w: &mut Walker, key: &str| -> Option<u32> {
            let r = int(w, key, 0, 1 << 20)? as u32;
            if DCL_RATES.contains(&r) {
                Some(r)
            } else {
                w.add(format!("{p}.{key}"), lk(key), format!("{r} is not a CART rate (2400, 4800, 9600 or 19200)"));
                None
            }
        };
        // A rate list (UNKNOWN: empty).
        let rates = |w: &mut Walker, key: &str| -> Vec<u32> {
            let mut out = Vec::new();
            match w.field_v(p, t, line, key) {
                None => {}
                Some(Value::Array(a)) => {
                    for v in a {
                        match v {
                            Value::Int(i) if DCL_RATES.iter().any(|&r| r as i64 == i) && !out.iter().any(|&r| r as i64 == i) => out.push(i as u32),
                            Value::Int(i) if out.iter().any(|&r| r as i64 == i) => w.add(format!("{p}.{key}"), lk(key), format!("{i} is listed twice")),
                            v => w.add(format!("{p}.{key}"), lk(key), format!("{v:?} is not a CART rate (2400, 4800, 9600 or 19200)")),
                        }
                    }
                    if out.is_empty() {
                        w.add(format!("{p}.{key}"), lk(key), "an empty rate list: write the field UNKNOWN (no v) instead");
                    }
                }
                Some(v) => w.add(format!("{p}.{key}"), lk(key), format!("v is an array of rates, not a {}", v.kind())),
            }
            out
        };
        f.page = addr(self, "page");
        if let Some(a) = f.page {
            if !CART_PAGES.contains(&a) {
                self.add("dcl.page", lk("page"), format!("0x{a:04X} is not a CART page the model runs on: 0x0900 (an 8061, mask option A) or 0x0F00 (an 8065's companion window)"));
                f.page = None;
            }
        }
        // Optional: a strategy that starts in CART mode has no UART phase (window-scan.md, DZA1).
        f.uart_baud = int(self, "uart_baud", 2400, 2400).map(|v| v as u32);
        f.cart_baud = rate(self, "cart_baud");
        f.go_cart_ccr = int(self, "go_cart_ccr", 0, 255).map(|v| v as u8);
        f.row_limit = int(self, "row_limit", 1, 14).map(|v| v as usize);
        f.command_table = addr(self, "command_table");
        f.status_table = addr(self, "status_table");
        f.pid_table = addr(self, "pid_table");
        f.faults = rates(self, "faults");
        f.koeo = rates(self, "koeo");
        let list = addr(self, "koeo_list");
        let end = addr(self, "koeo_end");
        let width = match self.field_v(p, t, line, "koeo_width") {
            None => None,
            Some(Value::Str(s)) if s == "byte" => Some(Width::Byte),
            Some(Value::Str(s)) if s == "word" => Some(Width::Word),
            Some(v) => {
                self.add("dcl.koeo_width", lk("koeo_width"), format!("width is \"byte\" or \"word\", not {v:?}"));
                None
            }
        };
        match (list, end, width) {
            (Some(at), Some(end), Some(width)) => {
                let step = if width == Width::Word { 2 } else { 1 };
                if end > at && (end - at) % step == 0 {
                    f.koeo_list = Some(DclList { at, end, width });
                } else {
                    let w = if width == Width::Word { "word" } else { "byte" };
                    self.add("dcl.koeo_end", lk("koeo_end"), format!("0x{end:04X} does not end a list of {w} entries from 0x{at:04X}"));
                }
            }
            _ => {
                let given = [("koeo_list", t.get("koeo_list").is_some()), ("koeo_end", t.get("koeo_end").is_some()), ("koeo_width", t.get("koeo_width").is_some())];
                if given.iter().any(|g| g.1) {
                    for (k, _) in given.iter().filter(|g| !g.1) {
                        self.add(format!("dcl.{k}"), line, "missing: koeo_list, koeo_end and koeo_width go together");
                    }
                }
            }
        }
        f.koer = rates(self, "koer");
        f.koeo_release = match self.field_v(p, t, line, "koeo_release") {
            None => None,
            Some(Value::Str(s)) if s == "restart" => Some(DclRelease::Restart),
            Some(Value::Str(s)) if s == "none" => Some(DclRelease::None),
            Some(v) => {
                self.add("dcl.koeo_release", lk("koeo_release"), format!("koeo_release is \"restart\" or \"none\", not {v:?}"));
                None
            }
        };
        f.sti = self.dcl_sti(t, line);
        // Address groups that go together.
        let together = |w: &mut Walker, keys: &[&str]| -> Option<Vec<u16>> {
            let vals: Vec<Option<u16>> = keys.iter().map(|k| addr(w, k)).collect();
            if vals.iter().all(Option::is_some) {
                return Some(vals.into_iter().flatten().collect());
            }
            if keys.iter().any(|k| t.get(k).is_some()) {
                let names = match keys.len() {
                    2 => format!("{} and {}", keys[0], keys[1]),
                    _ => format!("{} and {}", keys[..keys.len() - 1].join(", "), keys[keys.len() - 1]),
                };
                for k in keys.iter().filter(|k| t.get(k).is_none()) {
                    w.add(format!("dcl.{k}"), line, format!("missing: {names} go together"));
                }
            }
            None
        };
        if let Some(v) = together(self, &["test_flags", "engine_flags"]) {
            f.test_flags = Some(v[0]);
            f.engine_flags = Some(v[1]);
        }
        if let Some(v) = together(self, &["test_index", "koeo_steps", "koer_steps", "code_output"]) {
            f.steps = Some(DclSteps { index: v[0], koeo: v[1], koer: v[2], code_output: v[3] });
        }
        f.pid_count = int(self, "pid_count", 1, 255).map(|v| v as u16);
        addr(self, "error_word");
        // A 16-bit value written as a hex string ("0x8C0F"), at most `max`.
        let hexval = |w: &mut Walker, key: &str, max: u16| -> Option<u16> {
            match w.field_v(p, t, line, key)? {
                Value::Str(s) => match parse_hex(&s) {
                    Some(x) if x <= max => Some(x),
                    Some(x) => {
                        w.add(format!("{p}.{key}"), lk(key), format!("0x{x:X} is above 0x{max:X}"));
                        None
                    }
                    None => {
                        w.add(format!("{p}.{key}"), lk(key), format!("{s:?} is not a hex value written \"0x\" and uppercase digits (\"0x8C0F\")"));
                        None
                    }
                },
                v => {
                    w.add(format!("{p}.{key}"), lk(key), format!("v is a hex string, not a {}", v.kind()));
                    None
                }
            }
        };
        f.exec_lock_mask = hexval(self, "exec_lock_mask", 0xFFFF);
        f.override_gate_bit = int(self, "override_gate_bit", 0, 15).map(|v| v as u8);
        addr(self, "exec_address");
        addr(self, "override_table");
        addr(self, "override_targets");
        let arm = addr(self, "override_arm");
        let arm_value = hexval(self, "override_arm_value", 0xFF);
        if arm.is_some() != arm_value.is_some() && t.get("override_arm").is_some() != t.get("override_arm_value").is_some() {
            let k = if t.get("override_arm").is_none() { "override_arm" } else { "override_arm_value" };
            self.add(format!("dcl.{k}"), line, "missing: override_arm and override_arm_value go together");
        }
        int(self, "override_silent_blocks", 1, 255);
        hexval(self, "frame1_enable", 0xFFF);
        // Arrays of strings: each element checked by `elem` (None = fine, Some(reason) = refused).
        let strings = |w: &mut Walker, key: &str, elem: &dyn Fn(&str) -> Option<String>| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            match w.field_v(p, t, line, key) {
                None => {}
                Some(Value::Array(a)) if !a.is_empty() => {
                    for v in a {
                        match v {
                            Value::Str(s) if out.contains(&s) => w.add(format!("{p}.{key}"), lk(key), format!("{s:?} is listed twice")),
                            Value::Str(s) => match elem(&s) {
                                None => out.push(s),
                                Some(r) => w.add(format!("{p}.{key}"), lk(key), r),
                            },
                            v => w.add(format!("{p}.{key}"), lk(key), format!("{v:?} is not a string")),
                        }
                    }
                }
                Some(v) => w.add(format!("{p}.{key}"), lk(key), format!("v is a non-empty array of strings, not {}", if matches!(v, Value::Array(_)) { "an empty one".to_string() } else { format!("a {}", v.kind()) })),
            }
            out
        };
        let hex_byte = |s: &str| -> Option<String> {
            match parse_hex(s) {
                Some(x) if x <= 0xFF => None,
                _ => Some(format!("{s:?} is not a byte written \"0x82\"")),
            }
        };
        strings(self, "uart_commands", &hex_byte);
        let pair = strings(self, "uart05", &|s: &str| match Addr::parse(s) {
            Ok(Addr { bank: None, .. }) => None,
            _ => Some(format!("{s:?} is not an address")),
        });
        if t.get("uart05").is_some() && !pair.is_empty() && pair.len() != 2 {
            self.add("dcl.uart05", lk("uart05"), format!("uart05 is the pair of KAM bytes (A, B), not {} addresses", pair.len()));
        }
        f.pause = strings(self, "pause", &|s: &str| if s == "power-on" || s == "sti" { None } else { Some(format!("{s:?} is not a way back: \"power-on\" or \"sti\"")) });
        if f.pause.iter().any(|s| s == "sti") && f.sti.is_none() && t.get("sti").is_none() {
            self.add("dcl.pause", lk("pause"), "pause names \"sti\", and [dcl] has no sti line");
        }
        f.commands = self.dcl_commands(t, lk("commands"));
        f.clear = match self.field_v(p, t, line, "clear") {
            None => None,
            Some(Value::Str(s)) => match s.strip_prefix('c').filter(|h| h.len() == 2).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(code) if f.commands.iter().any(|c| c.code == code) => Some(code),
                Some(_) => {
                    self.add("dcl.clear", lk("clear"), format!("{s} is not a [dcl.commands] entry"));
                    None
                }
                None => {
                    self.add("dcl.clear", lk("clear"), "clear names a [dcl.commands] entry (\"c02\")");
                    None
                }
            },
            Some(v) => {
                self.add("dcl.clear", lk("clear"), format!("clear names a [dcl.commands] entry, not a {}", v.kind()));
                None
            }
        };
        f.error_bits = self.dcl_error_bits(t, lk("error_bits"));
        f.pids = self.dcl_pids(t, lk("pids"), f.pid_count);
        Some(f)
    }

    /// A `[dcl.<name>]` sub-section's entries whose keys are `<prefix><digits>` (hex or decimal
    /// per `radix`), each a Form B field with the keys `extra`: (number, key, field, its table,
    /// line). Other keys are refused with `rule`.
    #[allow(clippy::type_complexity)]
    fn dcl_entries<'a>(&mut self, t: &'a Table, name: &str, line: usize, ok: &dyn Fn(&str) -> Option<u8>, rule: &str, extra: &[&str]) -> Vec<(u8, String, FieldB, &'a Table, usize)> {
        let mut out = Vec::new();
        match t.get(name) {
            None => {}
            Some(Value::Table(pt)) if !pt.is_inline() => {
                for e in &pt.entries {
                    let path = format!("dcl.{name}.{}", e.key);
                    let Some(n) = ok(&e.key) else {
                        self.add(&path, e.line, rule);
                        continue;
                    };
                    let Some((fb, ft)) = self.field_x(&format!("dcl.{name}"), pt, e.line, &e.key, true, extra) else { continue };
                    out.push((n, e.key.clone(), fb, ft, e.line));
                }
            }
            Some(_) => self.add(format!("dcl.{name}"), line, format!("{name} is a [dcl.{name}] section")),
        }
        out
    }

    /// `[self_test] prompt` (§4.14): `{ v = "slow_pulse", control, hold_s, label, src }`, with its
    /// line. The control is checked against `[plant.inputs] switches` where the profile is
    /// assembled. An UNKNOWN prompt (no `v`) declares none.
    /// `[self_test] koer_switches`: a field whose `v` lists driver's controls, each once.
    fn koer_switches(&mut self, t: &Table, line: usize) -> Option<(Vec<DriverControl>, usize)> {
        let f = self.field("self_test", t, line, "koer_switches", false)?;
        let l = line_of(t, "koer_switches").unwrap_or(line);
        let why = format!("v lists the driver's controls the engine-running test wants worked, each once, from {}", DriverControl::NAMES.join(", "));
        let list: Option<Vec<DriverControl>> = match f.v? {
            Value::Array(v) if !v.is_empty() => v.iter().map(|x| x.as_str().and_then(DriverControl::parse)).collect(),
            _ => None,
        };
        match list {
            Some(v) if v.iter().enumerate().all(|(i, c)| !v[..i].contains(c)) => Some((v, l)),
            _ => {
                self.add("self_test.koer_switches", l, why);
                None
            }
        }
    }

    fn self_test_prompt(&mut self, t: &Table, line: usize) -> Option<(SelfTestPrompt, usize)> {
        let (fb, ft) = self.field_x("self_test", t, line, "prompt", false, &["control", "hold_s"])?;
        let l = line_of(t, "prompt").unwrap_or(line);
        let form = match fb.v? {
            Value::Str(s) if PromptForm::parse(&s).is_some() => PromptForm::parse(&s),
            v => {
                let shown = match v {
                    Value::Str(s) => format!("{s:?}"),
                    v => format!("a {}", v.kind()),
                };
                self.add("self_test.prompt", l, format!("v is how the prompt shows, one of {}, not {shown}", PromptForm::NAMES.join(", ")));
                None
            }
        };
        let control = match ft.get("control") {
            Some(Value::Str(s)) => match DriverControl::parse(s) {
                Some(c) => Some(c),
                None => {
                    self.add("self_test.prompt.control", l, format!("control is the driver's control that answers the prompt, one of {}, not {s:?}", DriverControl::NAMES.join(", ")));
                    None
                }
            },
            Some(v) => {
                self.add("self_test.prompt.control", l, format!("control is a string, one of {}, not a {}", DriverControl::NAMES.join(", "), v.kind()));
                None
            }
            None => {
                self.add("self_test.prompt.control", l, format!("missing: the driver's control that answers the prompt, one of {}", DriverControl::NAMES.join(", ")));
                None
            }
        };
        let hold_s = match ft.get("hold_s") {
            Some(v) => match v.as_f64() {
                Some(s) if s > 0.0 && s <= MAX_PROMPT_HOLD_S => Some(s),
                _ => {
                    self.add("self_test.prompt.hold_s", l, format!("hold_s is the seconds the operator holds the control, above 0 and at most {MAX_PROMPT_HOLD_S}"));
                    None
                }
            },
            None => {
                self.add("self_test.prompt.hold_s", l, "missing: the seconds the operator holds the control");
                None
            }
        };
        Some((SelfTestPrompt { form: form?, control: control?, hold_s: hold_s? }, l))
    }

    /// `sti` (§4.19): `{ v = "hsi", pin, active }` or `{ v = "ad", channel, result,
    /// request_below, open }`.
    fn dcl_sti(&mut self, t: &Table, line: usize) -> Option<(DclSti, Label)> {
        let (fb, ft) = self.field_x("dcl", t, line, "sti", false, &DCL_STI_KEYS)?;
        let l = line_of(t, "sti").unwrap_or(line);
        let label = fb.label?;
        let kind = match fb.v? {
            Value::Str(s) => s,
            v => {
                self.add("dcl.sti", l, format!("v is the line's kind, \"hsi\" or \"ad\", not a {}", v.kind()));
                return None;
            }
        };
        let (own, other): (&[&str], &[&str]) = match kind.as_str() {
            "hsi" => (&["pin", "active"], &["channel", "result", "request_below", "open"]),
            "ad" => (&["channel", "result", "request_below", "open"], &["pin", "active"]),
            _ => {
                self.add("dcl.sti", l, format!("v is the line's kind, \"hsi\" or \"ad\", not {kind:?}"));
                return None;
            }
        };
        for k in other.iter().filter(|k| ft.get(k).is_some()) {
            self.add(format!("dcl.sti.{k}"), l, format!("{k} belongs to another kind of line than {kind:?}"));
        }
        for k in own.iter().filter(|k| ft.get(k).is_none()) {
            self.add(format!("dcl.sti.{k}"), l, format!("missing: a {kind:?} line needs {}", own.join(", ")));
        }
        let int = |w: &mut Walker, k: &str, lo: i64, hi: i64| -> Option<i64> {
            match ft.get(k)? {
                Value::Int(i) if (lo..=hi).contains(i) => Some(*i),
                Value::Int(i) => {
                    w.add(format!("dcl.sti.{k}"), l, format!("{i} is outside {lo}-{hi}"));
                    None
                }
                v => {
                    w.add(format!("dcl.sti.{k}"), l, format!("{k} is an integer, not a {}", v.kind()));
                    None
                }
            }
        };
        if kind == "hsi" {
            let pin = int(self, "pin", 0, 7)? as u8;
            let active_low = match ft.get("active")? {
                Value::Str(s) if s == "low" => true,
                Value::Str(s) if s == "high" => false,
                v => {
                    self.add("dcl.sti.active", l, format!("active is \"low\" or \"high\", not {v:?}"));
                    return None;
                }
            };
            return Some((DclSti::Hsi { pin, active_low }, label));
        }
        // Channels 13-15 are not converted (they read analog ground).
        let channel = int(self, "channel", 0, 12);
        let result = match ft.get("result") {
            Some(Value::Str(s)) => match Addr::parse(s) {
                Ok(Addr { bank: None, addr }) => Some(addr),
                _ => {
                    self.add("dcl.sti.result", l, format!("{s:?} is not an address"));
                    None
                }
            },
            Some(v) => {
                self.add("dcl.sti.result", l, format!("result is an address string, not a {}", v.kind()));
                None
            }
            None => None,
        };
        let below = int(self, "request_below", 1, 1023);
        let open = int(self, "open", 0, 1023);
        let (channel, result, below, open) = (channel?, result?, below?, open?);
        if open < below {
            self.add("dcl.sti.open", l, format!("open {open} is below request_below {below}: it would request the self-test"));
            return None;
        }
        Some((DclSti::Ad { channel: channel as u8, result, request_below: below as u16, open: open as u16 }, label))
    }

    /// `[dcl.commands]` (§4.19): `c<two lowercase hex digits> = { v = "<meaning>", args, reply,
    /// label, src }`.
    fn dcl_commands(&mut self, t: &Table, line: usize) -> Vec<DclCommandInfo> {
        let hex2 = |k: &str| k.strip_prefix('c').filter(|h| h.len() == 2 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))).and_then(|h| u8::from_str_radix(h, 16).ok());
        let mut out = Vec::new();
        for (code, key, fb, ft, l) in self.dcl_entries(t, "commands", line, &hex2, "a command key is c and two lowercase hex digits, c01 to cff", &["args", "reply"]) {
            let path = format!("dcl.commands.{key}");
            let args = self.str_(&path, ft, l, "args", false);
            let reply = match ft.get("reply") {
                Some(Value::Str(r)) => match DclReply::ALL.iter().find(|(n, _)| n == r) {
                    Some((_, x)) => Some(*x),
                    None => {
                        self.add(format!("{path}.reply"), l, format!("reply is one of {}, not {r:?}", DclReply::ALL.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")));
                        None
                    }
                },
                Some(v) => {
                    self.add(format!("{path}.reply"), l, format!("reply is a string, not a {}", v.kind()));
                    None
                }
                None => {
                    if fb.v.is_some() {
                        self.add(format!("{path}.reply"), l, "missing");
                    }
                    None
                }
            };
            match (fb.v, fb.label, reply) {
                (Some(Value::Str(meaning)), Some(label), Some(reply)) => out.push(DclCommandInfo { code, meaning, args, reply, label }),
                (Some(Value::Str(_)), _, _) | (None, _, _) => {}
                (Some(v), _, _) => self.add(&path, l, format!("v is the command's meaning, not a {}", v.kind())),
            }
        }
        out
    }

    /// `[dcl.error_bits]` (§4.19): `b<0-15> = { v = "<name>", label, src }`.
    fn dcl_error_bits(&mut self, t: &Table, line: usize) -> Vec<DclErrorBit> {
        let bit = |k: &str| k.strip_prefix('b').filter(|d| !d.is_empty() && d.len() <= 2 && d.chars().all(|c| c.is_ascii_digit()) && !(d.len() == 2 && d.starts_with('0'))).and_then(|d| d.parse::<u8>().ok()).filter(|&b| b < 16);
        let mut out = Vec::new();
        for (bit, key, fb, _, l) in self.dcl_entries(t, "error_bits", line, &bit, "an error-word bit key is b0 to b15", &[]) {
            match (fb.v, fb.label) {
                (Some(Value::Str(name)), Some(label)) => out.push(DclErrorBit { bit, name, label }),
                (Some(v), _) => self.add(format!("dcl.error_bits.{key}"), l, format!("v is the bit's name, not a {}", v.kind())),
                _ => {}
            }
        }
        out
    }

    /// `[dcl.pids]` (§4.19): `p<two lowercase hex digits> = { v = "<name>", label, src, unit,
    /// scale, offset, signed, scale_label, bits, note }`.
    fn dcl_pids(&mut self, t: &Table, line: usize, count: Option<u16>) -> Vec<DclPid> {
        let hex2 = |k: &str| k.strip_prefix('p').filter(|h| h.len() == 2 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))).and_then(|h| u8::from_str_radix(h, 16).ok()).filter(|&n| n != 0);
        let mut out = Vec::new();
        for (pid, key, fb, ft, l) in self.dcl_entries(t, "pids", line, &hex2, "a PID key is p and two lowercase hex digits, p01 to pff", &DCL_PID_KEYS) {
            let path = format!("dcl.pids.{key}");
            if let Some(n) = count {
                if pid as u16 > n {
                    self.add(&path, l, format!("PID 0x{pid:02X} is past pid_count {n}"));
                    continue;
                }
            }
            let unit = match ft.get("unit") {
                Some(Value::Str(u)) => Some(u.clone()),
                _ => None,
            };
            let scale = match ft.get("scale") {
                None => None,
                Some(v) => match v.as_f64() {
                    Some(x) if x.is_finite() && x != 0.0 => Some(x),
                    _ => {
                        self.add(format!("{path}.scale"), l, format!("scale is a non-zero number, not {v:?}"));
                        None
                    }
                },
            };
            let offset = match ft.get("offset") {
                None => 0.0,
                Some(v) => match v.as_f64() {
                    Some(x) if x.is_finite() => x,
                    _ => {
                        self.add(format!("{path}.offset"), l, format!("offset is a number, not {v:?}"));
                        0.0
                    }
                },
            };
            let scale_label = match ft.get("scale_label") {
                None => None,
                Some(Value::Str(s)) => self.label_value(&format!("{path}.scale_label"), l, s),
                Some(v) => {
                    self.add(format!("{path}.scale_label"), l, format!("scale_label is a string, not a {}", v.kind()));
                    None
                }
            };
            let signed = match ft.get("signed") {
                None => None,
                Some(Value::Int(8)) => Some(8),
                Some(Value::Int(12)) => Some(12),
                Some(v) => {
                    self.add(format!("{path}.signed"), l, format!("signed is 8 (a signed byte) or 12 (a 12-bit two's complement), not {v:?}"));
                    None
                }
            };
            let mut bits = Vec::new();
            match ft.get("bits") {
                None => {}
                Some(Value::Table(bt)) if bt.is_inline() => {
                    for e in &bt.entries {
                        let b = e.key.strip_prefix('b').and_then(|d| d.parse::<u8>().ok()).filter(|&b| b < 12 && e.key == format!("b{b}"));
                        match (b, &e.value) {
                            (Some(b), Value::Str(name)) => bits.push((b, name.clone())),
                            (Some(_), v) => self.add(format!("{path}.bits.{}", e.key), l, format!("a bit's name is a string, not a {}", v.kind())),
                            (None, _) => self.add(format!("{path}.bits.{}", e.key), l, "a bit key is b0 to b11 (the value is 12 bits)"),
                        }
                    }
                }
                Some(v) => self.add(format!("{path}.bits"), l, format!("bits is an inline table {{ b5 = \"name\" }}, not a {}", v.kind())),
            }
            // The rules between the keys.
            let has = |k: &str| ft.get(k).is_some();
            if has("unit") != has("scale") {
                self.add(&path, l, "unit and scale go together");
            }
            if has("scale") && !has("scale_label") {
                self.add(format!("{path}.scale_label"), l, "missing: a scale needs its label");
            }
            if !has("scale") {
                for k in ["scale_label", "offset", "signed"].iter().filter(|k| has(k)) {
                    self.add(format!("{path}.{k}"), l, format!("{k} needs a scale"));
                }
            }
            if has("bits") && has("scale") {
                self.add(format!("{path}.bits"), l, "a bitmap PID has bits, not a scale");
            }
            match (fb.v, fb.label) {
                (Some(Value::Str(name)), Some(label)) => out.push(DclPid { pid, name, label, unit, scale, offset, scale_label, signed, bits }),
                (Some(v), _) => self.add(&path, l, format!("v is the PID's name, not a {}", v.kind())),
                _ => {}
            }
        }
        out
    }

    fn group(&mut self, path: &str, t: &Table, line: usize) -> Group {
        match self.str_(path, t, line, "group", true).as_deref() {
            Some("spark") => Group::Spark,
            Some("fuel") => Group::Fuel,
            Some("air") => Group::Air,
            Some("sensor") => Group::Sensor,
            Some("transmission") => Group::Transmission,
            Some("diagnostics") => Group::Diagnostics,
            Some(o) => {
                self.add(format!("{path}.group"), line_of(t, "group").unwrap_or(line), format!("group is spark, fuel, air, sensor, transmission or diagnostics, not {o:?}"));
                Group::Sensor
            }
            None => Group::Sensor,
        }
    }

    fn decimals(&mut self, path: &str, t: &Table, line: usize, key: &str) -> usize {
        match self.int(path, t, line, key, true) {
            Some(d @ 0..=6) => d as usize,
            Some(_) => {
                self.add(format!("{path}.{key}"), line_of(t, key).unwrap_or(line), "decimals is 0-6");
                0
            }
            None => 0,
        }
    }

    fn bit(&mut self, path: &str, t: &Table, line: usize, req: bool) -> Option<u8> {
        match self.int(path, t, line, "bit", req) {
            Some(b @ 0..=7) => Some(b as u8),
            Some(_) => {
                self.add(format!("{path}.bit"), line_of(t, "bit").unwrap_or(line), "bit is 0-7");
                None
            }
            None => None,
        }
    }

    /// `[phase] chain` (`ledger-format.md` §4.17): an array of inline tables, one per closed-loop
    /// test in the ROM's order. Each item gives a known `reason`, at most one guard (`when` or
    /// `unless`, a `ram.*` bit), and one test: `need` or `clear` (a `ram.*` bit), or `a`, `cmp`,
    /// `b` (each side a `ram.*` or `scalar.*` entry or an integer). `None` when there is no chain;
    /// a malformed item is refused here and left out.
    /// `[phase] <key>`: an array of test items (the closed-loop `chain`, each named by its
    /// `reason`; the `predicates`, each named by its `test`), each with one test (`need`, `clear`,
    /// or `a`, `cmp`, `b`) and an optional guard (`when` or `unless`).
    fn phase_items(&mut self, key: &str, name_key: &str, names: &[&'static str], exists: &dyn Fn(&str) -> bool) -> Option<Vec<ChainSpec>> {
        let (t, _) = self.section("phase")?;
        let e = t.entries.iter().find(|e| e.key == key)?;
        let line = e.line;
        let Value::Array(items) = &e.value else {
            self.add(format!("phase.{key}"), line, format!("{key} is an array of inline tables {{ {name_key} = …, … }}"));
            return None;
        };
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let path = format!("phase.{key}[{i}]");
            let Value::Table(it) = item else {
                self.add(&path, line, format!("an item is an inline table {{ {name_key} = …, … }}"));
                continue;
            };
            let before = self.pr.len();
            for k in &it.entries {
                if !(k.key == name_key || ["need", "clear", "a", "cmp", "b", "when", "unless"].contains(&k.key.as_str())) {
                    self.add(format!("{path}.{}", k.key), line, format!("unknown key '{}'", k.key));
                }
            }
            let reason = match it.get(name_key).and_then(Value::as_str) {
                Some(r) => match names.iter().find(|n| **n == r) {
                    Some(n) => Some(*n),
                    None => {
                        self.add(format!("{path}.{name_key}"), line, format!("unknown {name_key} {r:?} (one of {})", names.join(", ")));
                        None
                    }
                },
                None => {
                    self.add(format!("{path}.{name_key}"), line, format!("an item needs {name_key} = \"<name>\""));
                    None
                }
            };
            // A bit target (`need`, `clear`, `when`, `unless`): a RAM entry.
            let ram_ref = |w: &mut Walker, key: &str| -> Option<String> {
                let v = it.get(key)?;
                match v.as_str() {
                    Some(r) if r.starts_with("ram.") && exists(r) => Some(r.to_string()),
                    Some(r) if exists(r) => {
                        w.add(format!("{path}.{key}"), line, format!("{r:?} is not a ram entry"));
                        None
                    }
                    Some(r) => {
                        w.add(format!("{path}.{key}"), line, format!("{r:?} names no entry"));
                        None
                    }
                    None => {
                        w.add(format!("{path}.{key}"), line, format!("{key} is \"ram.<id>\""));
                        None
                    }
                }
            };
            let guard = match (it.get("when").is_some(), it.get("unless").is_some()) {
                (true, true) => {
                    self.add(&path, line, "an item has when or unless, not both");
                    None
                }
                (true, false) => ram_ref(self, "when").map(ChainGuard::When),
                (false, true) => ram_ref(self, "unless").map(ChainGuard::Unless),
                (false, false) => None,
            };
            let operand = |w: &mut Walker, key: &str| -> Option<ChainOperand> {
                match it.get(key) {
                    Some(Value::Int(n)) => Some(ChainOperand::Int(*n)),
                    Some(Value::Str(r)) if (r.starts_with("ram.") || r.starts_with("scalar.")) && exists(r) => Some(ChainOperand::Entry(r.clone())),
                    Some(Value::Str(r)) if exists(r) => {
                        w.add(format!("{path}.{key}"), line, format!("{r:?} is not a ram or scalar entry"));
                        None
                    }
                    Some(Value::Str(r)) => {
                        w.add(format!("{path}.{key}"), line, format!("{r:?} names no entry"));
                        None
                    }
                    _ => {
                        w.add(format!("{path}.{key}"), line, format!("{key} is \"ram.<id>\", \"scalar.<id>\" or an integer"));
                        None
                    }
                }
            };
            let forms = [it.get("need").is_some(), it.get("clear").is_some(), it.get("a").is_some() || it.get("cmp").is_some() || it.get("b").is_some()];
            let test = if forms.iter().filter(|f| **f).count() != 1 {
                self.add(&path, line, "an item has one test: need, clear, or a, cmp and b");
                None
            } else if forms[0] {
                ram_ref(self, "need").map(ChainSpecTest::Need)
            } else if forms[1] {
                ram_ref(self, "clear").map(ChainSpecTest::Clear)
            } else {
                let cmp = match it.get("cmp").and_then(Value::as_str) {
                    Some(c) => match CHAIN_CMPS.iter().find(|n| **n == c) {
                        Some(n) => Some(*n),
                        None => {
                            self.add(format!("{path}.cmp"), line, format!("unknown cmp {c:?} (one of {})", CHAIN_CMPS.join(", ")));
                            None
                        }
                    },
                    None => {
                        self.add(format!("{path}.cmp"), line, format!("cmp is one of {}", CHAIN_CMPS.join(", ")));
                        None
                    }
                };
                let (a, b) = (operand(self, "a"), operand(self, "b"));
                match (a, cmp, b) {
                    (Some(a), Some(cmp), Some(b)) => Some(ChainSpecTest::Cmp { a, cmp, b }),
                    _ => None,
                }
            };
            if let (Some(reason), Some(test), true) = (reason, test, self.pr.len() == before) {
                out.push(ChainSpec { reason, guard, test });
            }
        }
        Some(out)
    }

    /// A mapping section (`role = "<kind>.<id>"`): unknown roles and dangling or wrong-kind
    /// references are refused. `None` when the section is absent. Keys in `skip` are not roles
    /// (the section's other lines, read elsewhere). The roles in `bang` may be written
    /// `"!<kind>.<id>"` (F11, [`split_invert`]): the checks run on the text after the `!`, and the
    /// line's text is kept; a `!` on any other role is refused.
    /// `[readings]`'s ratio-learning lines ([`RatioLearning`]): `gear_ratios` a list of word or
    /// byte values, 1st first, with `gear_ratio_unset` an integer; `ratio_factor` a number and
    /// `ratio_factor_kept` a flag, each optional. `None` without `gear_ratios`.
    fn ratio_learning(&mut self, ram: &[RamEntry]) -> Option<RatioLearning> {
        let (t, line) = self.section("readings")?;
        let at = |k: &str| line_of(t, k).unwrap_or(line);
        let find = |r: &str| r.strip_prefix("ram.").and_then(|id| ram.iter().find(|e| e.id == id));
        let Some(list) = t.get("gear_ratios") else {
            for k in &RATIO_LEARNING_KEYS[1..] {
                if t.get(k).is_some() {
                    self.add(format!("readings.{k}"), at(k), "only with readings.gear_ratios");
                }
            }
            return None;
        };
        let refs: Vec<Option<&str>> = match list {
            Value::Array(v) if !v.is_empty() => v.iter().map(|x| x.as_str()).collect(),
            _ => vec![None],
        };
        let mut gears = Vec::new();
        for r in &refs {
            match r.and_then(|r| find(r).map(|e| (r, e))) {
                Some((_, e)) if matches!(e.loc, RamLoc::Value { flag: false, .. }) => gears.push(e.clone()),
                Some((r, _)) => self.add("readings.gear_ratios", at("gear_ratios"), format!("{r:?} is not a word or byte value")),
                None => self.add("readings.gear_ratios", at("gear_ratios"), "a list of \"ram.<id>\", one per forward gear, 1st first"),
            }
        }
        let unset = if t.get("gear_ratio_unset").is_some() {
            self.field_int("readings", t, line, "gear_ratio_unset", 0, 0xFFFF)
        } else {
            self.add("readings.gear_ratio_unset", at("gear_ratios"), "the stored value of a gear with no learned ratio, with gear_ratios");
            None
        };
        let one = |w: &mut Walker, k: &str, flag: bool| -> Option<RamEntry> {
            let r = t.get(k)?.as_str();
            match r.and_then(find) {
                Some(e) if e.is_flag() == flag => Some(e.clone()),
                _ => {
                    w.add(format!("readings.{k}"), at(k), if flag { "names a bit or flag entry" } else { "names a number entry" });
                    None
                }
            }
        };
        let factor = one(self, "ratio_factor", false);
        let kept = one(self, "ratio_factor_kept", true);
        let ok = gears.len() == refs.len();
        Some(RatioLearning { gears, unset: unset?, factor, kept }).filter(|_| ok)
    }

    fn mapping(&mut self, sec: &str, roles: &[(&'static str, &str)], skip: &[&str], bang: &[&str], exists: &dyn Fn(&str) -> bool) -> Option<Vec<(&'static str, String)>> {
        let (t, _) = self.section(sec)?;
        let mut out = Vec::new();
        for e in &t.entries {
            if skip.contains(&e.key.as_str()) {
                continue;
            }
            let path = format!("{sec}.{}", e.key);
            let Some((role, kind)) = roles.iter().find(|(r, _)| *r == e.key) else {
                self.add(&path, e.line, format!("unknown role '{}'", e.key));
                continue;
            };
            let (inv, text) = e.value.as_str().map_or((false, None), |t| {
                let (inv, r) = split_invert(t);
                (inv, Some(r))
            });
            if inv && !bang.contains(role) {
                self.add(&path, e.line, if bang.is_empty() { format!("no ! form in [{sec}]") } else { "! only on a flag".to_string() });
                continue;
            }
            match text {
                Some(r) if r.starts_with(&format!("{kind}.")) && exists(r) => out.push((*role, e.value.as_str().unwrap_or(r).to_string())),
                Some(r) if exists(r) => self.add(&path, e.line, format!("{r:?} is not a {kind} entry")),
                Some(r) => self.add(&path, e.line, format!("{r:?} names no entry")),
                None => self.add(&path, e.line, format!("a mapping line is {role} = \"{kind}.<id>\"")),
            }
        }
        Some(out)
    }
}

static EMPTY_TABLE: Table = Table::new();

#[cfg(test)]
mod map_input_tests {
    use super::{MapInput, Monitor, Pin, PlantCurve};
    use crate::defs::Width;

    /// A made-up frequency MAP curve: X raw x 0.1 = Hz, Y in kPa (SI factor 1000), falling pairs
    /// as a strategy stores them, flat at both ends.
    fn input() -> MapInput {
        let raw = vec![(1000, 500), (900, 500), (500, 100), (0, 100)];
        MapInput { hsi: 2, curve: PlantCurve { addr: 0, raw, width: Width::Word, x_signed: false, y_signed: false, x_scale: 0.1, y_scale: 1.0, y_si_factor: 1000.0 } }
    }

    /// Inside the curve the wave's frequency is the curve inverted; above its top the top's lowest
    /// frequency, below its floor the floor's highest; the half period is in machine states.
    #[test]
    fn the_wave_reads_back_as_the_pressure() {
        let m = input();
        let sps = 1e6;
        // 300 kPa lies between (90 Hz, 500) and (50 Hz, 100): 70 Hz.
        assert_eq!(m.half_period(300.0, sps), (sps / 140.0).round() as u64);
        assert_eq!(m.half_period(500.0, sps), (sps / 180.0).round() as u64);
        assert_eq!(m.half_period(600.0, sps), (sps / 180.0).round() as u64, "above the top: 90 Hz");
        assert_eq!(m.half_period(100.0, sps), (sps / 100.0).round() as u64);
        assert_eq!(m.half_period(20.0, sps), (sps / 100.0).round() as u64, "below the floor: 50 Hz");
        // Higher pressure, higher frequency, shorter half period, all the way up.
        let halves: Vec<u64> = (100..=500).step_by(10).map(|k| m.half_period(k as f64, sps)).collect();
        assert!(halves.windows(2).all(|w| w[1] <= w[0]), "{halves:?}");
    }

    /// A low-side driver's monitor: low with the driver on, load or none; high with it off and
    /// its coil fitted; the line's own bias with no coil.
    #[test]
    fn a_monitor_reads_the_driver_through_its_load() {
        let m = Monitor { input: Pin::LsiX { reg: 0, bit: 4 }, output: Pin::LsoX { reg: 0, bit: 5 }, output_name: "ss1".into(), on_level: false, open_level: false };
        assert_eq!([m.level(true, true), m.level(false, true), m.level(true, false), m.level(false, false)], [false, true, false, false]);
        let biased_high = Monitor { open_level: true, ..m.clone() };
        assert!(biased_high.level(false, false) && !biased_high.level(true, false));
        let high_side = Monitor { on_level: true, ..m };
        assert_eq!([high_side.level(true, true), high_side.level(false, true), high_side.level(false, false)], [true, false, false]);
    }
}
