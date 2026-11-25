//! Row addresses for the disassembly view: a linear decode from `base` to FFFF that
//! re-synchronises at known instruction starts (PC when paused, go-to targets). Only the start
//! addresses are stored; visible rows are decoded and formatted while rendering.

use std::collections::BTreeSet;

/// Sync points kept at most (they are only added on pause, step and go-to).
const MAX_SYNC: usize = 4096;

#[derive(Default)]
pub struct Listing {
    pub rows: Vec<u16>,
    pub base: u16,
    /// The program bank the rows are decoded in (an 8061's or a one-bank image's is the boot
    /// bank); the listing shows one bank at a time.
    pub bank: u8,
    sync: BTreeSet<u16>,
}

impl Listing {
    /// Shows `bank`: another bank than the one shown starts the listing again (empty, for a
    /// rebuild). Returns whether it changed.
    pub fn set_bank(&mut self, bank: u8) -> bool {
        if self.bank == bank && !self.rows.is_empty() {
            return false;
        }
        self.clear();
        self.bank = bank;
        true
    }

    /// Rebuilds from `base`. `len_at(addr)` is the instruction length at `addr`.
    pub fn build(&mut self, base: u16, len_at: impl Fn(u16) -> u8) {
        self.base = base;
        self.rows.clear();
        let mut syncs = self.sync.range(base..).copied().peekable();
        let mut a = base as u32;
        while a <= 0xFFFF {
            self.rows.push(a as u16);
            let next = a + len_at(a as u16).max(1) as u32;
            while syncs.next_if(|&s| (s as u32) <= a).is_some() {}
            a = match syncs.next_if(|&s| (s as u32) < next) {
                Some(s) => s as u32, // a known start lies inside this instruction: resume there
                None => next,
            };
        }
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.sync.clear();
        self.base = 0;
    }

    /// Row whose start is exactly `addr`.
    pub fn row_of(&self, addr: u16) -> Option<usize> {
        self.rows.binary_search(&addr).ok()
    }

    /// Row containing `addr` (the last row starting at or before it).
    pub fn nearest_row(&self, addr: u16) -> Option<usize> {
        self.rows.partition_point(|&r| r <= addr).checked_sub(1)
    }

    /// Makes `addr` a row start, rebuilding if needed. Returns its row.
    pub fn ensure(&mut self, addr: u16, len_at: impl Fn(u16) -> u8) -> usize {
        if let Some(r) = self.row_of(addr) {
            return r;
        }
        if self.sync.len() >= MAX_SYNC {
            self.sync.clear();
        }
        self.sync.insert(addr);
        let base = self.base.min(addr);
        self.build(base, len_at);
        self.row_of(addr).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every instruction is 3 bytes long.
    fn three(_: u16) -> u8 {
        3
    }

    #[test]
    fn linear_decode_covers_to_ffff_without_overflow() {
        let mut l = Listing::default();
        l.build(0xFFF0, three);
        assert_eq!(l.rows, vec![0xFFF0, 0xFFF3, 0xFFF6, 0xFFF9, 0xFFFC, 0xFFFF]);
        assert_eq!(l.nearest_row(0xFFFE), Some(4));
        assert_eq!(l.nearest_row(0xFFEF), None);
    }

    #[test]
    fn ensure_resyncs_inside_an_instruction() {
        let mut l = Listing::default();
        l.build(0x2000, three);
        assert_eq!(l.row_of(0x2004), None);
        let r = l.ensure(0x2004, three);
        assert_eq!(l.rows[r], 0x2004);
        assert_eq!(&l.rows[..4], &[0x2000, 0x2003, 0x2004, 0x2007]);
        // Rebuilding keeps the sync point.
        l.build(0x2000, three);
        assert!(l.row_of(0x2004).is_some());
    }

    #[test]
    fn ensure_below_base_extends_the_listing() {
        let mut l = Listing::default();
        l.build(0x2000, three);
        let r = l.ensure(0x1000, three);
        assert_eq!(r, 0);
        assert_eq!(l.base, 0x1000);
    }
}
