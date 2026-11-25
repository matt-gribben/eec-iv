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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
/// - **Manual-load mode** (slot select 0x1F bit 6) is recorded; the slot reads and writes it
///   offers are not used by any traced family (INFERENCE from the census) and are left for a
///   later step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cam65 {
    pub slots: [Option<CamSlot>; CAM_SLOTS],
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

impl Default for Cam65 {
    fn default() -> Cam65 {
        Cam65 { slots: [None; CAM_SLOTS], hold: None, time: 0, select: 0, last_used: 0, counting: [false; 4], counts: [0; 4] }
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
    pub fn used(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Every command slot is full (IOS b0; reserved slots count as full).
    pub fn full(&self) -> bool {
        self.used() == CAM_SLOTS
    }

    /// The holding buffer moves to the first empty slot, if there is one.
    pub fn load(&mut self) {
        if let Some(h) = self.hold {
            if let Some(i) = self.slots.iter().position(Option::is_none) {
                self.slots[i] = Some(h);
                self.last_used = i as u8;
                self.hold = None;
            }
        }
    }

    /// The commands matching the master timer's low word `master` or the alternate timer `alt`,
    /// freed from their slots, in slot order.
    pub fn matches(&mut self, master: u16, alt: u16) -> Vec<HsoFire> {
        let mut out = Vec::new();
        for s in self.slots.iter_mut() {
            if let Some(c) = *s {
                let timer = if c.cmd & 0x40 != 0 { alt } else { master };
                if c.time == timer {
                    out.push(HsoFire { time: c.time, cmd: c.cmd });
                    *s = None;
                }
            }
        }
        out
    }

    /// One master-timer count passed: the running event counters do not count timer ticks (they
    /// count their input's events, which no host drives yet), so nothing changes here.
    pub fn counter_control(&mut self, n: usize, start: bool) {
        if let Some(c) = self.counting.get_mut(n) {
            *c = start;
        }
    }
}
