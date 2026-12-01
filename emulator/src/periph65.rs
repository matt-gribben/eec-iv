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
/// - **Manual-load mode** (slot select 0x1F bit 6; FACT: HWREF 6-5.9.2.3, PDF 175-176; Table
///   6-12, PDF 169): the holding buffer waits instead of auto-loading. A 0x1F write with bit 7
///   writes it into the slot in b4-b0, and one with bit 5 clears that slot (after the write when
///   both are set). [`Cam65::write_select`].
/// - **Reservation** (0x1B b7, the R latch; FACT: HWREF Table 6-14, PDF 171; 6-5.9.2.3-4, PDF
///   176-177): while R is set, every slot written, by a manual write or an auto-load transfer, is
///   write-reserved until reset. Auto-load skips reserved slots, and a reserved slot counts as
///   full for 0x1B b4-b0 and IOS b0 ([`Cam65::slot_status`], [`Cam65::full`]). A command in a
///   reserved slot still executes on its match and empties the slot; the slot stays reserved.
///   Every production 8065 image in the corpus reserves slots this way at boot (P3M 8:20d2-20f1
///   reserves 15..0, leaving 14 for auto-load; research/08-emulator-notes/
///   audit-2026-11-30-traces.md §1.3).
/// - Not modelled: a manual-load slot read (it latches the slot's time into 0x1C; no corpus code
///   reads 0x1C), slots #30/#31 (hardwired reserved; writes to them do nothing here, UNKNOWN on
///   silicon), and the carousel delay of a manual write or clear (applied at the 0x1F write,
///   where silicon applies it when the carousel reaches the slot, within 32 states: INFERENCE
///   that no traced code depends on the delay, as the corpus loops wait or write one slot per
///   pass).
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
    /// Write-reserved slots (bit `i` for slot `i`); cleared only by reset.
    reserved: u32,
    /// Commands lost: written while the holding buffer still held one that had no slot to go
    /// to, so the new one replaced it.
    pub overwritten: u64,
    /// 0x1B b7, the R latch: while set, each slot written is reserved.
    pub reserve: bool,
    /// The four event counters (codes 0x12-0x15): running, and their counts.
    pub counting: [bool; 4],
    pub counts: [u16; 4],
}

/// Bitmask with the low [`CAM_SLOTS`] bits set.
const CAM_SLOT_MASK: u32 = (1u32 << CAM_SLOTS) - 1;

impl Default for Cam65 {
    fn default() -> Cam65 {
        Cam65 { slots: [None; CAM_SLOTS], active: 0, hold: None, time: 0, select: 0, last_used: 0, reserved: 0, overwritten: 0, reserve: false, counting: [false; 4], counts: [0; 4] }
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
        if self.hold.is_some() {
            self.overwritten += 1;
        }
        self.hold = Some(CamSlot { time: self.time, cmd });
    }

    /// Slots in use.
    #[inline]
    pub fn used(&self) -> usize {
        self.active.count_ones() as usize
    }

    /// Every command slot is full or reserved (IOS b0: "All time-slots that are write-reserved
    /// count as full", FACT: HWREF 6-5.9.2.3 note, PDF 176).
    #[inline]
    pub fn full(&self) -> bool {
        (self.active | self.reserved) & CAM_SLOT_MASK == CAM_SLOT_MASK
    }

    /// Write-reserved slots, bit `i` for slot `i`.
    #[inline]
    pub fn reserved(&self) -> u32 {
        self.reserved
    }

    /// Manual-load mode: slot select (0x1F) bit 6.
    #[inline]
    pub fn manual(&self) -> bool {
        self.select & 0x40 != 0
    }

    /// 0x1B without the watchdog flag (b6, kept by `Ext65`): b4-b0 the slots #0-#29 empty and
    /// not reserved, b5 the full flag of the slot 0x1F selects, b7 the R latch (FACT: HWREF Table
    /// 6-14 / Fig 6-14, PDF 171). b5 is defined in manual-load mode only; outside it, and for
    /// slots #30/#31, it reads the same expression (UNKNOWN on silicon).
    pub fn slot_status(&self) -> u8 {
        let free = (!(self.active | self.reserved) & CAM_SLOT_MASK).count_ones() as u8;
        let sel = (self.select & 0x1F) as usize;
        let selected_full = sel < CAM_SLOTS && self.active >> sel & 1 != 0;
        free | if selected_full { 0x20 } else { 0 } | if self.reserve { 0x80 } else { 0 }
    }

    /// A write of slot select (0x1F). In manual-load mode (bit 6) bit 7 writes the holding
    /// buffer into the slot in b4-b0, overwriting it, and bit 5 then clears that slot; both keep
    /// a reservation and, with R set, reserve the slot (the write: FACT, HWREF 6-44; the clear:
    /// INFERENCE, the literal Table 6-14 "any CAM write or clear time slot operation"). A clear
    /// works on a slot in any reservation state (FACT: Table 6-12) and, like the write, in
    /// manual-load mode ("cleared by software in the manual-load mode", HWREF 6-42). Slots
    /// #30/#31 are left alone.
    pub fn write_select(&mut self, v: u8) {
        self.select = v;
        let i = (v & 0x1F) as usize;
        if i >= CAM_SLOTS {
            return;
        }
        if v & 0xC0 == 0xC0 {
            // An empty buffer writes nothing here: what the registers would hold is UNKNOWN.
            if let Some(h) = self.hold.take() {
                self.slots[i] = Some(h);
                self.active |= 1u32 << i;
                self.mark_written(i);
            }
        }
        if v & 0x60 == 0x60 {
            self.slots[i] = None;
            self.active &= !(1u32 << i);
            self.mark_written(i);
        }
    }

    /// Slot `i` was written (or cleared): with R set it becomes reserved.
    #[inline]
    fn mark_written(&mut self, i: usize) {
        if self.reserve {
            self.reserved |= 1u32 << i;
        }
    }

    /// Whether any command slot is occupied.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.active == 0
    }

    /// Auto-load: the holding buffer moves to the first slot that is empty and not reserved,
    /// if there is one. In manual-load mode the buffer waits for a slot-select write.
    #[inline]
    pub fn load(&mut self) {
        if self.manual() {
            return;
        }
        if let Some(h) = self.hold {
            let free = !(self.active | self.reserved) & CAM_SLOT_MASK;
            if free != 0 {
                let i = free.trailing_zeros() as usize;
                self.slots[i] = Some(h);
                self.active |= 1u32 << i;
                self.last_used = i as u8;
                self.hold = None;
                self.mark_written(i);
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

/// The 8065 HSI unit: a 15-deep FIFO of captures, each a data byte (per channel its mask and
/// edge mode decide: [`Hsi65::edge`]) and a time tag of the master timer's low word (32-state
/// counts), and the holding registers 0x0D (data) and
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
    ///
    /// The capture's data byte is not the pin levels (FACT: HWREF 6-5.8.2, PDF 161, Table 6-9):
    /// a masked channel stores 0, an either-edge channel its level, and a rising-edge channel 1
    /// only when it rose in this capture's window, so a rising-edge pin held high reads 0 in the
    /// captures other pins make. An edge is one capture here (the 8065 samples once per 32-state
    /// window and merges the edges of one window: a rising-edge channel's 1 then still goes to
    /// one capture, the window's).
    pub fn edge(&mut self, pins: u8, changed: u8, mask: u8, time: u16) -> bool {
        let rising_only = self.edge_mode;
        let rose = changed & pins;
        let counts = changed & mask & (!rising_only | rose) != 0;
        if !counts {
            return false;
        }
        if self.fifo.len() >= HSI_FIFO_DEPTH {
            self.lost += 1;
            return false;
        }
        let data = mask & ((pins & !rising_only) | (rose & rising_only));
        self.fifo.push_back(HsiEvent { pins: data, time });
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
