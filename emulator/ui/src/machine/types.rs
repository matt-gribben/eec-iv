//! What the window and the machine exchange: stops, the user's inputs, the trace, the
//! peripheral view, the lamps' source and the command log.

use super::*;

/// Why a run stopped by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// PC reached a breakpoint (checked before the instruction executes).
    Breakpoint(u16),
    /// An opcode the 8061 does not define. The CPU has already moved past it.
    Illegal { addr: u16, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: u16 },
    /// The module has no power (the key is Off or Acc, or VPWR browned out), so a step or an
    /// instruction-bounded run has nothing to execute.
    Unpowered,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            StopReason::Breakpoint(pc) => write!(f, "Breakpoint at {pc:04X}"),
            StopReason::Illegal { addr, op } => write!(f, "Illegal opcode {op:02X} at {addr:04X}"),
            StopReason::WatchdogReset { at } => write!(f, "Watchdog reset at {at:04X}"),
            StopReason::Unpowered => f.write_str("No power"),
        }
    }
}

/// Which events stop a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakOn {
    pub breakpoints: bool,
    pub illegal: bool,
    pub watchdog: bool,
}

impl Default for BreakOn {
    fn default() -> Self {
        BreakOn { breakpoints: true, illegal: true, watchdog: true }
    }
}


/// How often the decoded STO codes are refreshed while the LSO log is not changing (machine
/// states, 0.1 s). A code is only complete once enough quiet has followed it, so the decode
/// depends on the current time as well as on the log.
pub(super) const STO_REFRESH_STATES: u64 = 500_000;


/// Harness inputs set from the UI. They outlive the CPU and are re-applied after Reset, Open and
/// key cycles.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// HSI pin levels, true = high. A pin a generator is driving ignores its entry.
    pub pins: [bool; 8],
    /// Holds HSI3 low: STI grounded, which requests the self-test.
    pub sti_grounded: bool,
    /// PIP (HSI0) square wave, as engine RPM ([`Machine::pips_per_rev`]); 0 = off.
    pub pip_rpm: f32,
    /// What the module is plugged into, where the strategy's profile allows it.
    pub plant: Plant,
}

/// A toolbar command that also has a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    RunPause,
    Step,
    Reset,
    KeyCycle,
    Instruments,
}

#[cfg(test)]
impl Command {
    pub const ALL: [Command; 5] = [Command::RunPause, Command::Step, Command::Reset, Command::KeyCycle, Command::Instruments];
}

/// What the module is plugged into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    /// Nothing reacts: every input is what the controls say.
    None,
    /// The strategy's bench: in-range sensors, BP pulses, OCC and the fuel-pump monitor following
    /// the outputs. Enough for KOEO.
    Bench,
    /// The engine simulator: crank signal, ignition feedback and every sensor from a running
    /// (or stopped) engine, plus the bench's OCC/FPM models.
    Engine,
}

impl Default for Inputs {
    fn default() -> Self {
        // All pins high: the core's idle state (SFR 0B reads FF), so applying the defaults does
        // not ground STI or make HSI edges.
        Inputs { pins: [true; 8], sti_grounded: false, pip_rpm: 0.0, plant: Plant::Bench }
    }
}

impl Inputs {
    /// Pin levels as a byte (bit n = HSIn), with the STI pin `sti` forced low when grounded
    /// (none when STI is an A/D line).
    pub fn levels(&self, sti: Option<u8>) -> u8 {
        let mut b = self.pins.iter().enumerate().fold(0u8, |acc, (i, &on)| acc | (on as u8) << i);
        if let (true, Some(sti)) = (self.sti_grounded, sti) {
            b &= !(1 << sti);
        }
        b
    }
}

pub(super) struct StoCache {
    pub(super) key: (usize, Option<u64>, u64),
    pub(super) blocks: Vec<StoBlock>,
}

/// One executed instruction, recorded before it ran.
#[derive(Clone, Copy, Debug)]
pub struct TraceEntry {
    /// Instruction count before this one executed.
    pub n: u64,
    pub states: u64,
    pub sp: u16,
    pub psw: u16,
    pub instr: Instr,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunOutcome {
    pub instructions: u64,
    pub states: u64,
    pub stop: Option<StopReason>,
}

/// Breakpoints as a 64K bitmap: the per-instruction check is a shift and a mask.
pub struct Breakpoints {
    pub(super) bits: Box<[u64; 1024]>,
    pub(super) count: usize,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Breakpoints { bits: Box::new([0; 1024]), count: 0 }
    }
}

impl Breakpoints {
    #[inline]
    pub fn contains(&self, addr: u16) -> bool {
        self.bits[(addr >> 6) as usize] & (1 << (addr & 63)) != 0
    }

    /// Toggles the breakpoint at `addr`; returns whether it is now set.
    pub fn toggle(&mut self, addr: u16) -> bool {
        let w = &mut self.bits[(addr >> 6) as usize];
        *w ^= 1 << (addr & 63);
        let on = *w & (1 << (addr & 63)) != 0;
        if on {
            self.count += 1;
        } else {
            self.count -= 1;
        }
        on
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
        self.count = 0;
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// Peripheral state copied out for one render (peek-only; no side effects).
#[derive(Clone, Debug, Default)]
pub struct PeriphView {
    pub lso: u8,
    /// SFR 03 as the CPU reads it (driven levels AND output latch).
    pub bidi: u8,
    pub bidi_out: u8,
    pub timer: u16,
    pub int_mask: u8,
    pub int_pending: u8,
    pub in_service: usize,
    pub io_status: u8,
    pub hsi_mask: u8,
    /// HSI pin levels (SFR 0B sample register).
    pub hsi_pins: u8,
    pub hso_cam: Vec<HsoEntry>,
    pub hso_cam_depth: usize,
    /// HSO commands fired: the log's length, or for an HSO STO line (whose log the machine
    /// trims, so it never fills) every command since power-on.
    pub hso_fired: usize,
    pub hso_log_limit: usize,
    /// The core's HSO log is full: commands after it are not logged.
    pub hso_log_full: bool,
    pub hso_overflows: u64,
    /// Channel of the last A/D conversion (decoded from SFR 04).
    pub ad_channel: u8,
    /// 10-bit result of the last conversion (decoded from SFR 04/05).
    pub ad_result: u16,
    pub watchdog_enabled: bool,
    pub interrupts: [u64; 8],
    /// Each DUCE channel's duty, 0-1 (high-time word over period word + 1).
    pub duce: [f64; 8],
    /// An 8065's I/O expander; `None` on an 8061.
    pub expander: Option<ExpanderView>,
    /// An 8065's 40-source interrupt controller and its counts; `None` on an 8061.
    pub irq65: Option<Irq65View>,
}

/// An 8065's interrupt controller as the State pane draws it (bit p of each word is priority p).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Irq65View {
    pub pending: u64,
    pub mask: u64,
    pub taken: [u64; 40],
}

/// An 8065's I/O expander as the State pane draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpanderView {
    /// Memory expansion is on (I/O status bit 4): the expander shifts.
    pub enabled: bool,
    /// LSO A-D as written, LSI A-D as last shifted in.
    pub lso: [u8; 4],
    pub lsi: [u8; 4],
    /// The input model's name (`loopback`, `echo`, `fixed:..`).
    pub model: String,
}

/// The CHECK ENGINE lamp's source ([`Machine::mil_lamp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilLamp {
    /// The LSO bit the self-test profile names.
    Bit(u8),
    /// No self-test profile: the lamp is off, with this reason.
    Gated(&'static str),
    /// A self-test profile that names no lamp ([`gates::NO_LAMP`]): off and disabled.
    NoLamp,
}

/// Who sent a command to the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A control in the window (the Vehicle tab, the menus).
    Ui,
    /// The game controller.
    #[allow(dead_code)] // sent by the controller backend (controller.md C3)
    Pad,
}

/// One command in the machine's log: when it took effect, who sent it, and the command as the
/// bench protocol writes it (`Command::to_value`), so the log can be replayed through eec-bench.
#[derive(Clone, Debug, PartialEq)]
pub struct LoggedCommand {
    /// Emulated seconds since the ROM was loaded (resets and key cycles do not restart it), so
    /// an exporter can write `run {seconds}` between commands.
    pub t_s: f64,
    pub origin: Origin,
    pub cmd: session::Value,
}

/// Consecutive pad commands for the same controls within this many emulated seconds of the
/// first are kept as one entry, the last.
pub const PAD_COALESCE_S: f64 = 0.1;
