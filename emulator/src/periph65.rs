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
