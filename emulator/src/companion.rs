//! The 8065's companion chips in the D8 windows (EEC-V build plan V2g): the DUCE's HLOS
//! countdown (D15) and the EBC stub. The DUCE's duty-cycle outputs are read from the window's
//! RAM as on the 8061 (`Pin::duce_duty`); their plant effect is V4e.

/// DUCE states per DUCE cycle: the HLOS count drops by one each cycle (FACT: HWREF Table 17-3,
/// 17-3.7.1-2; a DUCE state is a machine state, the DUCE runs on the CPU's crystal, io-timing
/// §2.10).
pub const DUCE_CYCLE_STATES: u64 = 18;

/// The DUCE's HLOS (limp-home) countdown (D15): the count register (a word written to 0x0F61, so
/// its low byte at 0x0F61 and its high byte at 0x0F60 on the external bus) takes a write only
/// right after the keys 0xED at 0x0F62 and 0xCB at 0x0F6E (either order); any other access in
/// the DUCE window locks it again. It drops by one per DUCE cycle; at zero the DUCE enters HLOS
/// mode, and a write while zero is ignored (HWREF 17-3.7.1-2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hlos {
    /// 0xED (bit 0) and 0xCB (bit 1) written since the last other access.
    keys: u8,
    pub count: u16,
    /// The count has been written since reset: the countdown runs (INFERENCE: the reset value is
    /// not given, and every traced ROM writes the count before it could matter).
    pub armed: bool,
    /// HLOS was entered (the count reached zero).
    pub entered: bool,
    /// Times it was entered since load.
    pub entries: u64,
    /// States into the current DUCE cycle.
    phase: u64,
    /// The last count the ROM wrote.
    pub last_written: u16,
    /// Count writes accepted, and refused (locked or while zero).
    pub writes: u64,
    pub refused: u64,
}

impl Hlos {
    /// A byte write in the DUCE window (0x0F40-0x0F7F).
    pub fn write(&mut self, addr: u16, v: u8) {
        match (addr, v) {
            (0x0F62, 0xED) => self.keys |= 1,
            (0x0F6E, 0xCB) => self.keys |= 2,
            (0x0F60 | 0x0F61, _) if self.keys == 3 => {
                if self.entered {
                    self.refused += 1;
                    return;
                }
                self.count = if addr == 0x0F61 { (self.count & 0xFF00) | v as u16 } else { (self.count & 0x00FF) | (v as u16) << 8 };
                self.armed = true;
                self.writes += 1;
                // The high byte (second half of the word write) ends the unlocked access.
                if addr == 0x0F60 {
                    self.keys = 0;
                    self.last_written = self.count;
                }
            }
            (0x0F60 | 0x0F61, _) => self.refused += 1,
            _ => self.keys = 0,
        }
    }

    /// `states` machine states: one count per DUCE cycle; returns true when HLOS is entered now.
    pub fn tick(&mut self, states: u64) -> bool {
        if !self.armed || self.entered {
            return false;
        }
        self.phase += states;
        let cycles = self.phase / DUCE_CYCLE_STATES;
        self.phase %= DUCE_CYCLE_STATES;
        if cycles >= self.count as u64 {
            self.count = 0;
            self.entered = true;
            self.entries += 1;
            return true;
        }
        self.count -= cycles as u16;
        false
    }

    /// Reset: locked, the countdown stopped until the ROM writes the count again.
    pub fn reset(&mut self) {
        let (entries, last_written) = (self.entries, self.last_written);
        *self = Hlos { entries, last_written, ..Hlos::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm(h: &mut Hlos, count: u16) {
        h.write(0x0F62, 0xED);
        h.write(0x0F6E, 0xCB);
        h.write(0x0F61, count as u8);
        h.write(0x0F60, (count >> 8) as u8);
    }

    #[test]
    fn the_keys_unlock_one_count_write() {
        let mut h = Hlos::default();
        h.write(0x0F61, 0x10);
        assert_eq!((h.armed, h.refused), (false, 1), "locked");
        arm(&mut h, 0x29AB);
        assert_eq!((h.count, h.armed), (0x29AB, true));
        h.write(0x0F61, 0x01);
        assert_eq!(h.count, 0x29AB, "locked again after the word");
        h.write(0x0F62, 0xED);
        h.write(0x0F44, 0x00);
        h.write(0x0F6E, 0xCB);
        h.write(0x0F61, 0x01);
        assert_eq!(h.count, 0x29AB, "another access in the window re-locks");
    }

    #[test]
    fn the_count_drops_once_per_18_states() {
        let mut h = Hlos::default();
        arm(&mut h, 100);
        assert!(!h.tick(99 * 18 + 17));
        assert_eq!(h.count, 1);
        assert!(h.tick(1));
        assert!(h.entered);
        arm(&mut h, 50);
        assert_eq!((h.count, h.refused), (0, 2), "a write while zero is ignored");
    }
}
