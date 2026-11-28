//! What the window and the machine exchange: stops, the user's inputs, the trace, the
//! peripheral view, the lamps' source and the command log.

use super::*;

/// A code address, with its bank on a multi-bank image (`b:XXXX`); `XXXX` otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Loc {
    /// The program bank, on an image with more than one; `None` on one bank (every 8061).
    pub bank: Option<u8>,
    pub addr: u16,
}

impl Loc {
    /// An address on a one-bank image.
    #[cfg(any(test, feature = "shots"))]
    pub const fn at(addr: u16) -> Loc {
        Loc { bank: None, addr }
    }

    /// `addr` in `bank`.
    #[cfg(test)]
    pub const fn in_bank(bank: u8, addr: u16) -> Loc {
        Loc { bank: Some(bank), addr }
    }
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.bank {
            Some(b) => write!(f, "{b:X}:{:04X}", self.addr),
            None => write!(f, "{:04X}", self.addr),
        }
    }
}

/// Why a run stopped by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// PC reached a breakpoint (checked before the instruction executes).
    Breakpoint(Loc),
    /// An opcode the processor does not define. The CPU has already moved past it.
    Illegal { addr: Loc, op: u8 },
    /// The watchdog expired after the instruction at `at`; the CPU is already reset.
    WatchdogReset { at: Loc },
    /// The module has no power (the key is Off or Acc, or VPWR browned out), so a step or an
    /// instruction-bounded run has nothing to execute.
    Unpowered,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            StopReason::Breakpoint(pc) => write!(f, "Breakpoint at {pc}"),
            StopReason::Illegal { addr, op } => write!(f, "Illegal opcode {op:02X} at {addr}"),
            StopReason::WatchdogReset { at } => write!(f, "Watchdog reset at {at}"),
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
    /// The PSW in the processor's own layout (an 8065's with MB and RB).
    pub psw: u16,
    /// Where it was fetched from (its bank on a multi-bank image).
    pub at: Loc,
    pub instr: Instr,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunOutcome {
    pub instructions: u64,
    pub states: u64,
    pub stop: Option<StopReason>,
}

/// Breakpoints as a 64K bitmap per bank: the per-instruction check is a shift and a mask.
#[derive(Default)]
pub struct Breakpoints {
    /// A 64K bitmap per program bank that holds a breakpoint (an 8061 and a one-bank image use
    /// bank 8, the boot bank, which is the fetch bank there).
    pub(super) banks: [Option<Box<[u64; 1024]>>; 16],
    pub(super) count: usize,
}

/// The bank a one-bank image (every 8061) fetches from.
pub const BOOT_BANK: u8 = eec_emu::image::BOOT_BANK;

impl Breakpoints {
    /// A breakpoint at `addr` in `bank`.
    #[inline]
    pub fn contains_at(&self, bank: u8, addr: u16) -> bool {
        self.banks[bank as usize & 15].as_ref().is_some_and(|b| b[(addr >> 6) as usize] & (1 << (addr & 63)) != 0)
    }

    /// Toggles the breakpoint at `addr` in `bank`; returns whether it is now set.
    pub fn toggle_at(&mut self, bank: u8, addr: u16) -> bool {
        let map = self.banks[bank as usize & 15].get_or_insert_with(|| Box::new([0; 1024]));
        let w = &mut map[(addr >> 6) as usize];
        *w ^= 1 << (addr & 63);
        let on = *w & (1 << (addr & 63)) != 0;
        if on {
            self.count += 1;
        } else {
            self.count -= 1;
        }
        on
    }

    /// A breakpoint at `addr` on a one-bank image.
    #[cfg(any(test, feature = "shots"))]
    pub fn contains(&self, addr: u16) -> bool {
        self.contains_at(BOOT_BANK, addr)
    }

    /// Toggles the breakpoint at `addr` on a one-bank image.
    #[cfg(any(test, feature = "shots"))]
    pub fn toggle(&mut self, addr: u16) -> bool {
        self.toggle_at(BOOT_BANK, addr)
    }

    pub fn clear(&mut self) {
        self.banks = Default::default();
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
    /// The 24-bit master I/O timer and the alternate timer.
    pub timer: u32,
    pub alt_timer: u16,
    /// The watchdog has been started (the first write to 0x05) and counts master-timer bit-7
    /// overflows towards 16; the last reset was the watchdog's (0x1B bit 6).
    pub watchdog_running: bool,
    pub watchdog_count: u64,
    pub watchdog_reset: bool,
    /// The timed A/D's channel and last result (bytes 0x07/0x0F).
    pub timed_ad: (u8, u16),
    /// The DUCE's HLOS countdown: its count, whether the ROM has armed it, whether it ran out.
    pub hlos: (u16, bool, bool),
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
    /// The lamp on another output the module drives (`Profile::mil`: a device bit, a port bit),
    /// with the self-test or the stored codes.
    Pin(eec_emu::ledger::Pin),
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
