//! The 8065's own I/O internals (EEC-V build plan D5), owned by [`crate::bus65::Ext65`]. V2b
//! builds the interrupt controller ([`Irq65`]); the timers, the HSO CAM, the HSI FIFO and the A/D
//! follow in V2d-V2f.
//!
//! **The interrupt controller** (FACT: HWREF Table 6-19, 6-20, §6-5.15; io-timing.md §2.7): 40
//! sources at one level, priority 0 highest, vector `0x2010 + 2p` in the current program bank.
//! Each source has a pending bit and a mask bit in one of three register pairs:
//! - priorities 0-15: HSO codes 0x00-0x0F, pending word 0x10, mask word 0x12;
//! - priorities 16-23: the I/O sources, pending byte 0x09, mask byte 0x08 (bit b is priority
//!   16 + b: bit 1 the INT pin, priority 17; bit 2 HSI0, priority 18);
//! - priorities 24-39: HSO codes 0x10-0x1F, pending word 0x14, mask word 0x16.
//!
//! Reset leaves pending and mask as they were (HWREF: "indeterminate"; every image initialises
//! them, the README's "Pending clears" row). Entry clears PSW.I and the source's pending bit;
//! there is no in-service level, so software nests by masking and EI.

/// Interrupt sources on the 8065.
pub const SOURCES: usize = 40;

/// The first priority of each register pair (HSO #1, I/O, HSO #2).
pub const IO_BASE: u8 = 16;
pub const HSO2_BASE: u8 = 24;

/// The 8065 interrupt controller: one pending and one mask bit per priority (bit p of each).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Irq65 {
    pub pending: u64,
    pub mask: u64,
}

/// Which register pair an SFR address belongs to, and whether it is the mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrqReg {
    /// HSO #1 pending (word 0x10) or mask (word 0x12).
    Hso1 { mask: bool },
    /// I/O pending (byte 0x09) or mask (byte 0x08).
    Io { mask: bool },
    /// HSO #2 pending (word 0x14) or mask (word 0x16).
    Hso2 { mask: bool },
}

impl IrqReg {
    /// The register pair at word or byte address `a` (word addresses even).
    pub fn at(a: u8) -> Option<IrqReg> {
        Some(match a {
            0x10 => IrqReg::Hso1 { mask: false },
            0x12 => IrqReg::Hso1 { mask: true },
            0x09 => IrqReg::Io { mask: false },
            0x08 => IrqReg::Io { mask: true },
            0x14 => IrqReg::Hso2 { mask: false },
            0x16 => IrqReg::Hso2 { mask: true },
            _ => return None,
        })
    }

    fn shift_width(self) -> (u32, u64) {
        match self {
            IrqReg::Hso1 { .. } => (0, 0xFFFF),
            IrqReg::Io { .. } => (IO_BASE as u32, 0xFF),
            IrqReg::Hso2 { .. } => (HSO2_BASE as u32, 0xFFFF),
        }
    }

    fn is_mask(self) -> bool {
        match self {
            IrqReg::Hso1 { mask } | IrqReg::Io { mask } | IrqReg::Hso2 { mask } => mask,
        }
    }
}

impl Irq65 {
    /// The register `r` (a word for HSO #1 and #2, a byte for I/O).
    pub fn read(&self, r: IrqReg) -> u16 {
        let (shift, width) = r.shift_width();
        let bits = if r.is_mask() { self.mask } else { self.pending };
        ((bits >> shift) & width) as u16
    }

    /// Writes register `r`; a write may set or clear any bit ("without losing any incoming
    /// interrupts": a source raised in the same instruction is raised after it, V2d-V2f).
    pub fn write(&mut self, r: IrqReg, v: u16) {
        let (shift, width) = r.shift_width();
        let bits = if r.is_mask() { &mut self.mask } else { &mut self.pending };
        *bits = (*bits & !(width << shift)) | ((v as u64 & width) << shift);
    }

    /// Raises priority `p` (a peripheral's request).
    pub fn raise(&mut self, p: u8) {
        self.pending |= 1 << p;
    }

    /// The highest-priority (lowest-numbered) source both pending and unmasked.
    #[inline]
    pub fn poll(&self) -> Option<u8> {
        let ready = self.pending & self.mask & ((1u64 << SOURCES) - 1);
        (ready != 0).then(|| ready.trailing_zeros() as u8)
    }

    /// Entry to priority `p`: its pending bit clears.
    pub fn enter(&mut self, p: u8) {
        self.pending &= !(1 << p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_map_onto_the_forty_priorities() {
        let mut i = Irq65::default();
        i.write(IrqReg::Hso1 { mask: false }, 0x8001);
        i.write(IrqReg::Io { mask: false }, 0x04);
        i.write(IrqReg::Hso2 { mask: false }, 0x8040);
        assert_eq!(i.pending, 1 | 1 << 15 | 1 << 18 | 1 << 30 | 1 << 39);
        assert_eq!(i.poll(), None, "nothing unmasked");
        i.write(IrqReg::Hso2 { mask: true }, 0x8040);
        assert_eq!(i.poll(), Some(30));
        i.write(IrqReg::Io { mask: true }, 0x04);
        assert_eq!(i.poll(), Some(18), "18 outranks 30");
        i.enter(18);
        assert_eq!((i.poll(), i.read(IrqReg::Io { mask: false })), (Some(30), 0));
        assert_eq!(i.read(IrqReg::Hso2 { mask: true }), 0x8040);
    }
}

// ------------------------------------------------------------------------------ the HSO CAM

/// Command slots in the CAM (#0-#29); #30 holds the alternate timer and #31 the master timer's
/// low word (FACT: HWREF 6-5.9.2, Table 6-12; io-timing.md §2.2).
pub const CAM_SLOTS: usize = 30;
/// Slots in the carousel, reserved ones included.
pub const CAM_DEPTH: usize = 32;

/// The interrupt priority an HSO command code raises when its T bit is set: codes 0x00-0x0F are
/// priorities 0-15, codes 0x10-0x1F priorities 24-39 (HWREF Table 6-19).
pub fn hso_priority(code: u8) -> u8 {
    let c = code & 0x1F;
    if c < 0x10 { c } else { c + 8 }
}

/// One loaded command: its 16-bit time tag and the full 8-bit command (D5: no mask).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CamSlot {
    pub time: u16,
    pub cmd: u8,
}

/// What a matched command did, for the host to apply ([`Cam65::fire`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HsoFire {
    pub time: u16,
    pub cmd: u8,
}

/// The 8065 HSO unit: the holding buffer, the 30 command slots of the CAM and the time register
/// the next command takes (HWREF 6-5.9.2; io-timing.md §2.2, §3.2-§3.3).
///
/// - **Auto-load mode** (the reset mode): a write of the time (0x0E/0x0F) then of the command
///   (0x0D) fills the holding buffer; within 32 states it moves to the next empty slot the
///   carousel reaches ([`Cam65::load`]), and before a next command takes the buffer. With every
///   slot full a command written while the buffer is full overwrites it; a command with no new
///   time reuses the last time.
/// - **Match**: each master-timer count (32 states, one carousel turn), every slot whose tag equals
///   its timer's low 16 bits (the master timer, or the alternate timer when bit 6 is set) executes
///   and is freed ([`Cam65::matches`]).
/// - **Manual-load mode** (slot select 0x1F bit 6) is recorded, but its slot writes and reads
///   and the reservation bit (0x1B b7) are not modelled. PLACEHOLDER: 78 of the corpus's 80
///   8065 images (every production image) reserve slots in manual-load mode at boot, e.g. P3M
///   8:20d2-20f1, so their auto-load commands have fewer slots than the 30 modelled here
///   (FACT: research/08-emulator-notes/audit-2026-11-30-traces.md §1.3; an earlier note here
///   said no traced family used this mode, which was wrong).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cam65 {
    pub slots: [Option<CamSlot>; CAM_SLOTS],
    /// Bitmask of occupied entries in `slots` (bit `i` set iff `slots[i].is_some()`).
    active: u32,
    pub hold: Option<CamSlot>,
    /// The time the next command takes (0x0E/0x0F).
    pub time: u16,
    /// Slot select (0x1F) and last slot used (0x1E).
    pub select: u8,
    pub last_used: u8,
    /// The four event counters (codes 0x12-0x15): running, and their counts.
    pub counting: [bool; 4],
    pub counts: [u16; 4],
}

/// Bitmask with the low [`CAM_SLOTS`] bits set.
const CAM_SLOT_MASK: u32 = (1u32 << CAM_SLOTS) - 1;

impl Default for Cam65 {
    fn default() -> Cam65 {
        Cam65 { slots: [None; CAM_SLOTS], active: 0, hold: None, time: 0, select: 0, last_used: 0, counting: [false; 4], counts: [0; 4] }
    }
}

impl Cam65 {
    /// A byte write of the time register: low (0x0E) or high (0x0F) byte.
    pub fn write_time_byte(&mut self, high: bool, v: u8) {
        self.time = if high { (self.time & 0x00FF) | (v as u16) << 8 } else { (self.time & 0xFF00) | v as u16 };
    }

    /// A command write (0x0D): the holding buffer takes it with the current time. A command still
    /// waiting there goes to the CAM first: the carousel reaches an empty slot within states
    /// (one slot per state), so back-to-back writes with no IOS b7 wait both land (CQAB1, GW:187;
    /// RZASA arms its tick that way). Only with the CAM full is the waiting command overwritten.
    pub fn write_command(&mut self, cmd: u8) {
        self.load();
        self.hold = Some(CamSlot { time: self.time, cmd });
    }

    /// Slots in use.
    #[inline]
    pub fn used(&self) -> usize {
        self.active.count_ones() as usize
    }

    /// Every command slot is full (IOS b0; reserved slots count as full).
    #[inline]
    pub fn full(&self) -> bool {
        self.active == CAM_SLOT_MASK
    }

    /// Whether any command slot is occupied.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.active == 0
    }

    /// The holding buffer moves to the first empty slot, if there is one.
    #[inline]
    pub fn load(&mut self) {
        if let Some(h) = self.hold {
            let free = (!self.active) & CAM_SLOT_MASK;
            if free != 0 {
                let i = free.trailing_zeros() as usize;
                self.slots[i] = Some(h);
                self.active |= 1u32 << i;
                self.last_used = i as u8;
                self.hold = None;
            }
        }
    }

    /// Writes the commands matching `master` or `alt` into `out` in slot order, freeing their
    /// slots, and returns how many matched (zero heap allocations).
    #[inline]
    pub fn match_into(&mut self, master: u16, alt: u16, out: &mut [HsoFire; CAM_SLOTS]) -> usize {
        let mut m = self.active;
        let mut n = 0;
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            if let Some(c) = self.slots[i] {
                let timer = if c.cmd & 0x40 != 0 { alt } else { master };
                if c.time == timer {
                    out[n] = HsoFire { time: c.time, cmd: c.cmd };
                    n += 1;
                    self.slots[i] = None;
                    self.active &= !(1u32 << i);
                }
            }
        }
        n
    }

    /// The commands matching the master timer's low word `master` or the alternate timer `alt`,
    /// freed from their slots, in slot order.
    pub fn matches(&mut self, master: u16, alt: u16) -> Vec<HsoFire> {
        if self.active == 0 {
            return Vec::new();
        }
        let mut buf = [HsoFire::default(); CAM_SLOTS];
        let n = self.match_into(master, alt, &mut buf);
        buf[..n].to_vec()
    }

    /// One master-timer count passed: the running event counters do not count timer ticks (they
    /// count their input's events, which no host drives yet), so nothing changes here.
    pub fn counter_control(&mut self, n: usize, start: bool) {
        if let Some(c) = self.counting.get_mut(n) {
            *c = start;
        }
    }
}

// ------------------------------------------------------------------------------ HSI and A/D

use crate::periph::HsiEvent;
use std::collections::VecDeque;

/// Entries in the 8065's HSI FIFO (FACT: HWREF 6-5.8; io-timing.md §2.3).
pub const HSI_FIFO_DEPTH: usize = 15;
/// Machine states an 8065 A/D conversion takes (FACT: io-timing.md §2.6).
pub const AD_STATES: u32 = 174;

/// The 8065 HSI unit: a 15-deep FIFO of captures, each the eight pin levels and a time tag of
/// the master timer's low word (32-state counts), and the holding registers 0x0D (pins) and
/// 0x0E/0x0F (time). Edges come from `Periph`'s pins and generators through its capture queue
/// (D3), drained each clock by [`crate::bus65::Ext65::tick`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hsi65 {
    pub fifo: VecDeque<HsiEvent>,
    pub hold: Option<HsiEvent>,
    /// 0x1A: bit n set captures HSIn's rising edges only, clear both edges (CONFLICT C23; the
    /// pocket guide's reading, logged as the default).
    pub edge_mode: u8,
    /// Captures lost to a full FIFO.
    pub lost: u64,
}

impl Hsi65 {
    /// An edge on the pins in `changed` (new levels `pins`) at timer count `time`, with the
    /// transition mask `mask` (0x0C). Returns whether a capture was made.
    pub fn edge(&mut self, pins: u8, changed: u8, mask: u8, time: u16) -> bool {
        let rising_only = self.edge_mode;
        let counts = (0..8).any(|p| changed >> p & 1 == 1 && mask >> p & 1 == 1 && (rising_only >> p & 1 == 0 || pins >> p & 1 == 1));
        if !counts {
            return false;
        }
        if self.fifo.len() >= HSI_FIFO_DEPTH {
            self.lost += 1;
            return false;
        }
        self.fifo.push_back(HsiEvent { pins, time });
        true
    }

    /// Moves the oldest capture into the holding registers if they are free; returns whether
    /// one moved (HSI data available).
    pub fn transfer(&mut self) -> bool {
        if self.hold.is_none() {
            if let Some(e) = self.fifo.pop_front() {
                self.hold = Some(e);
                return true;
            }
        }
        false
    }

    /// H8: a read of 0x0D, alone, empties the holding registers and moves the next capture up.
    pub fn pop(&mut self) -> bool {
        self.hold = None;
        self.transfer()
    }

    /// 3 or fewer of the 15 entries free (IOS b1).
    pub fn near_full(&self) -> bool {
        self.fifo.len() >= HSI_FIFO_DEPTH - 3
    }
}

/// One 8065 A/D converter path: immediate (command 0x04, result 0x04/0x05, IOS b3) or timed
/// (command 0x07, started by HSO code 0x10, result 0x07/0x0F, IOS b6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdPath {
    pub channel: u8,
    /// States left of the conversion in progress (0: none).
    pub busy: u32,
    /// The last result, 10 bits.
    pub result: u16,
    pub done: bool,
}

impl AdPath {
    pub fn start(&mut self, channel: u8) {
        self.channel = channel & 0x0F;
        self.busy = AD_STATES;
        self.done = false;
    }

    /// Advances `states`; returns whether the conversion finished now.
    pub fn run(&mut self, states: u32) -> bool {
        if self.busy == 0 {
            return false;
        }
        if self.busy <= states {
            self.busy = 0;
            self.done = true;
            true
        } else {
            self.busy -= states;
            false
        }
    }

    /// The low result byte: bits 1-0 of the result in bits 7-6, the converted channel in the low
    /// nibble (Hx-ADE: the immediate A/D echoes its channel there).
    pub fn low(&self) -> u8 {
        (((self.result & 3) as u8) << 6) | (self.channel & 0x0F)
    }

    pub fn high(&self) -> u8 {
        (self.result >> 2) as u8
    }
}

/// The 8065 A/D: the immediate and the timed path. Every conversion reads its input through
/// `Periph::ad_sample` (D3). Arbitration between the two (HWREF Table 6-17, not transcribed) is
/// not modelled: each runs on its own (INFERENCE, logged in the plan).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ad65 {
    pub immediate: AdPath,
    pub timed: AdPath,
    /// The timed conversion's command (0x07 write): its channel in the low nibble.
    pub timed_cmd: u8,
}
