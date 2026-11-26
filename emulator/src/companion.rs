//! The 8065's companion chips in the D8 windows (EEC-V build plan V2g): the DUCE's HLOS
//! countdown (D15) and the EBC stub. The DUCE's duty-cycle outputs and its HLOS outputs are read
//! from the window's registers through [`DuceView`] (EEC-V V4e), on either processor.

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
    /// Count writes accepted, and refused (locked, while zero, or dropped by the fault).
    pub writes: u64,
    pub refused: u64,
    /// The "HLOS writes stopped" fault (D15, V4e): every count write is dropped, as when the CPU
    /// stops servicing the DUCE. Kept by [`Hlos::reset`] (a host setting, not the chip's).
    pub writes_stopped: bool,
}

impl Hlos {
    /// A byte write in the DUCE window (0x0F40-0x0F7F).
    pub fn write(&mut self, addr: u16, v: u8) {
        match (addr, v) {
            (0x0F62, 0xED) => self.keys |= 1,
            (0x0F6E, 0xCB) => self.keys |= 2,
            (0x0F60 | 0x0F61, _) if self.keys == 3 && self.writes_stopped => {
                // Dropped. A countdown that was never armed starts from the largest count, so the
                // fault still ends in HLOS after a reset (INFERENCE: the reset value of the count
                // is not given; HWREF gives 0xFFFF as the longest timeout).
                self.refused += 1;
                if !self.armed {
                    self.count = 0xFFFF;
                    self.armed = true;
                }
                if addr == 0x0F60 {
                    self.keys = 0;
                }
            }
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

    /// Reset: locked, the countdown stopped until the ROM writes the count again, and HLOS left
    /// (INFERENCE for the 8065: custom-ics.md ties the DUCE's enable to the reset circuit "for
    /// EEC-IV applications"). The fault stays as the host set it.
    pub fn reset(&mut self) {
        let (entries, last_written, writes_stopped) = (self.entries, self.last_written, self.writes_stopped);
        *self = Hlos { entries, last_written, writes_stopped, ..Hlos::default() };
    }
}

/// The DUCE's registers where the machine has them: 0x0940 on an 8061 board (mask "A"), the
/// DUCE/HLOS window (0x0F40, mask "D") on an 8065 whose map has it (io-timing.md §2.10;
/// hw-requirements/strategies.md:40). Channel `n`'s period word is at base + 4n, its width at
/// base + 4n + 2; base + 0x24 the HLOS ISC period, + 0x26 its width, + 0x28 the HLOS injector
/// width, + 0x2C the default output byte.
pub struct DuceView<'a> {
    bus: &'a crate::bus::Bus,
    base: u16,
}

/// The 8061 board's DUCE base (mask "A").
pub const DUCE_BASE_8061: u16 = 0x0940;

/// States in one DUCE cycle, the unit of its counts (a DUCE state is a machine state).
pub const fn duce_cycles_to_states(cycles: u16) -> u64 {
    cycles as u64 * DUCE_CYCLE_STATES
}

impl crate::bus::Bus {
    /// The DUCE's registers, `None` on an 8065 whose map has no DUCE/HLOS window.
    pub fn duce(&self) -> Option<DuceView<'_>> {
        let base = match self.x65.as_deref() {
            None => DUCE_BASE_8061,
            Some(x) if x.windows().has_duce_hlos() => *crate::bus65::DUCE_HLOS_WINDOW.start(),
            Some(_) => return None,
        };
        Some(DuceView { bus: self, base })
    }
}

impl DuceView<'_> {
    /// The HLOS (limp-home) mode is on: the 8065's countdown reached zero. The 8061 board's DUCE
    /// countdown is not modelled, so never there.
    pub fn hlos_active(&self) -> bool {
        self.bus.x65.as_deref().is_some_and(|x| x.hlos.entered)
    }

    /// Width over period (the period word holds the period less one; FACT, VET1 run `duce_isc`),
    /// 0 with no period, at most 1.
    fn ratio(&self, period_at: u16) -> f64 {
        let period = f64::from(self.bus.peek16(self.base + period_at)) + 1.0;
        (f64::from(self.bus.peek16(self.base + period_at + 2)) / period).min(1.0)
    }

    /// Channel `n`'s duty. In HLOS, DCO0 becomes HLOS ISC (its period and width registers, by the
    /// same rule: INFERENCE) and DCO1-7 take their bits of the default output byte
    /// (custom-ics.md:139-141).
    pub fn dco_duty(&self, n: u8) -> f64 {
        match (self.hlos_active(), n) {
            (true, 0) => self.ratio(0x24),
            (true, n) => f64::from(self.bus.peek8(self.base + 0x2C) >> n & 1),
            (false, n) => self.ratio(4 * u16::from(n)),
        }
    }

    /// The HLOS injector pulse, machine states (the width register counts DUCE cycles).
    pub fn hlos_inj_states(&self) -> u64 {
        duce_cycles_to_states(self.bus.peek16(self.base + 0x28))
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

    /// V4e: with the writes stopped every count write is dropped (and counted); an unarmed
    /// countdown starts at 0xFFFF so the fault still ends in HLOS after a reset, which keeps it.
    #[test]
    fn stopped_writes_run_the_countdown_out() {
        let mut h = Hlos::default();
        arm(&mut h, 100);
        h.writes_stopped = true;
        arm(&mut h, 0x29AB);
        assert_eq!((h.count, h.refused, h.writes), (100, 2, 2), "dropped: the count runs on");
        assert!(h.tick(100 * 18));
        h.reset();
        assert!(h.writes_stopped && !h.armed && !h.entered, "a reset leaves HLOS and keeps the fault");
        arm(&mut h, 0x29AB);
        assert_eq!((h.armed, h.count), (true, 0xFFFF), "the dropped write starts the longest countdown");
        assert!(h.tick(0xFFFF * 18));
        arm(&mut h, 5);
        assert_eq!(h.keys, 0, "the lock closes after the word as for an accepted write");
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
