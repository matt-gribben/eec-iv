//! 8065 (EEC-V) memory system: banked external memory, the 8065 special function registers
//! chosen by access width, and on-chip RAM in four banks. Used only when the loaded image is
//! 8065 code ([`crate::cpu::CpuKind::I8065`]); the 8061 path in `bus.rs` never comes here.
//!
//! Address space as the 8065 sees it (`docs/plans/eec-v.md` §3.2-§3.3):
//! - **0x0000-0x0023: SFRs**, in RAM bank 0 only (FACT: HWREF §6-5.2). What a reference reaches
//!   depends on its width (Table 6-5): see [`Bus::sfr65_read8`] and friends.
//! - **0x0024-0x03FF: register file**, four banks of 0x100 (bank n at n·0x100). The first word
//!   of banks 1-3 (0x100, 0x200, 0x300) is a read-only zero register (FACT: HWREF §6-5.3). The
//!   CPU maps 8-bit register numbers onto this space by Table 6-6 (`cpu65.rs`); a 16-bit address
//!   below 0x400 already is a physical address (bank = A9-A8).
//! - **0x0400-0x1FFF: external RAM and I/O, common to all banks** (INFERENCE, plan M3: HWREF Fig
//!   6-25 note; all four reference images run on that model).
//! - **0x2000-0xFFFF: external memory in bank 0-15.** Instruction fetch uses the program bank
//!   latch, an external "A" operand the data bank (low nibble of byte SFR 0x11) or a ROMBANK
//!   prefix, a stack reference the stack bank (high nibble of 0x11) (FACT: HWREF §6-5.13).
//!   With memory expansion disabled (0x0A bit 4 clear, the reset state) every access goes to
//!   bank 8 (INFERENCE, plan M2). There is no roll-over at 0xFFFF.
//!
//! Interrupts and the 8065's own timers, HSO CAM, HSI FIFO and A/D pipelines are not modelled
//! here (plan phase V2). The SFRs that share function with the 8061 (LSO, BIDI, immediate A/D,
//! the 16-bit master timer, HSI sample/mask/holding, HSO command/time) are passed to the 8061
//! [`crate::periph::Periph`]. The 8065 watchdog is modelled here ([`Ext65::watchdog_tick`]),
//! because its period and its servicing rule differ from the 8061's.

use crate::bus::Bus;
use crate::image::BOOT_BANK;
use std::sync::Arc;

/// Which bank-select group an external access uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// Instruction fetch: the program bank latch.
    Fetch,
    /// External "A" operand: ROMBANK latch if the instruction is prefixed, else the data bank.
    Data,
    /// Stack body: the stack bank.
    Stack,
}

/// How a word-direct reference with an odd register number (A0 = 1) reaches the register file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordDirectA0 {
    /// HWREF Table 6-6: A0 selects the odd bank of the pair chosen by PSW bit 9, so `ldw R30,R3b`
    /// in RAM bank 0 reads word 0x13A. FACT: production code needs it (CBR2 `9:4259`
    /// `stw R2c,R23` writes 0x0122), and the VILE module logged 100 for `0x100_v001` (its last
    /// sample; the two before it read 15162). `tests/eec_v_sfr100.rs` checks both modules' logs.
    #[default]
    SelectsOddBank,
    /// A0 is ignored and the even bank of the pair is used, so `ldw R30,R3b` reads word 0x3A.
    /// FACT: the real P3M module logged 15162 (0x3B3A) for `0x100_v001`, which is this
    /// behaviour (the community calls it the "step D" silicon erratum; plan conflict K12).
    /// An odd register below 0x24 in RAM bank pair 0/1 is instead a byte reference to that SFR,
    /// read back with 0xFF above it (INFERENCE from the `0x100_v002` P3M log; `cpu65.rs`
    /// `rd_reg`).
    IgnoredEvenBank,
}

/// What the 8065 reads from its low-speed serial inputs (I/O expander bytes A-D at 0x15, 0x17,
/// 0x19, 0x1D). The external expander chip is UNKNOWN (plan §3.4); V2 makes this a profile value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LsiModel {
    /// Fixed input levels. The default is all ones, as if every input were pulled high
    /// (INFERENCE; nothing documents the idle level). With it, the banked images stall in their
    /// expander loopback test (plan §3.4).
    Fixed([u8; 4]),
    /// Byte A reads back the last byte written to LSO A with bit 7 set; B-D read 0xFF. A test
    /// responder only: it is the guess that gets the banked images past their boot checks
    /// (plan §3.4 "echo model"); it is not a model of any known chip.
    EchoA,
}

impl Default for LsiModel {
    fn default() -> Self {
        LsiModel::Fixed([0xFF; 4])
    }
}

/// Machine states between overflows of master I/O timer bit 7 into bit 8: the timer counts once
/// every 32 states (FACT: HWREF Fig 6-34, "CAM circuits increment master I/O timer once every 32
/// machine states"), so bit 7 overflows every 256 counts.
pub const WATCHDOG_TICK_STATES: u64 = 32 * 256;

/// The watchdog is a divide-by-16 counter of those overflows; it resets the 8065 when it wraps
/// from F to 0 (FACT: HWREF §6-5.17). From a reference that clears it, that is 122,880 to 131,072
/// states depending on the timer phase (FACT: HWREF Table 6-8 "122,880 (min)", and
/// 368,640/Fxtal to 393,216/Fxtal seconds at 3 clocks per state).
pub const WATCHDOG_COUNT: u64 = 16;

/// Counters an 8065 run keeps (for `eec-run` and tests).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats65 {
    /// ROMBANK-prefixed instructions executed, by bank nibble.
    pub rombank: [u64; 16],
    /// Program bank switches made by a ROMBANK-prefixed taken branch.
    pub bank_switches: u64,
    /// BANKn executed, by n.
    pub bankn: [u64; 4],
    /// ALT-modified instructions executed.
    pub alt: u64,
    /// RETEI executed.
    pub retei: u64,
    /// Word-direct references with an odd register number.
    pub odd_word_direct: u64,
    /// Instruction fetches from below 0x2000 (RAM or SFRs): the PC left the code.
    pub fetch_outside_rom: u64,
    /// First (bank, address) of an instruction fetched outside ROM or from an absent bank.
    pub first_bad_fetch: Option<(u8, u16)>,
    /// Reads from a bank the image does not hold (they return 0xFF).
    pub absent_bank_reads: u64,
    /// Writes into the ROM window, and the last (bank, address, value).
    pub rom_writes: u64,
    pub last_rom_write: Option<(u8, u16, u8)>,
    /// Byte reads of the LSI registers (expander inputs).
    pub lsi_reads: u64,
}

/// The 8065 part of the machine: banks, bank-select state and the SFRs that the 8061
/// [`crate::periph::Periph`] does not have.
#[derive(Clone, Debug)]
pub struct Ext65 {
    /// Contents of each external bank that the image holds, except the boot bank (64 KB each;
    /// only 0x2000-0xFFFF is used). Shared, because the CPU never writes ROM.
    pub banks: [Option<Arc<Vec<u8>>>; 16],
    /// The image holds the boot bank (8). Its only copy is `Bus::mem[0x2000..]`, so edits made
    /// there (session calibration and code edits) are what the 8065 fetches and reads.
    pub boot_in_mem: bool,
    /// The bank driving instruction fetch (the output latch; PSW.MB follows it as `cpu65.rs`
    /// describes).
    pub fetch_bank: u8,
    /// SFR 0x11 (byte): data bank in the low nibble, stack bank in the high nibble.
    pub bank_select: u8,
    /// 0x0A bit 4: memory expansion enabled.
    pub expand: bool,
    /// ROMBANK latch for the data operand of the instruction being executed.
    pub rombank: Option<u8>,
    pub word_direct_a0: WordDirectA0,
    pub lsi: LsiModel,
    /// Last bytes written to LSO expander registers A-D (0x15, 0x17, 0x19, 0x1D).
    pub lso_exp: [u8; 4],
    /// Timed A/D command (byte write 0x07). No timed conversion is modelled (V2).
    pub timed_ad_cmd: u8,
    /// 0x1B bit 6: the last reset was a watchdog reset (FACT: HWREF Table 6-14). A read of 0x1B
    /// clears it (FACT: HWREF §6-5.17.3).
    pub watchdog_reset_flag: bool,
    /// The watchdog runs only after the first write to 0x05 since reset (FACT: HWREF §6-5.17.1,
    /// "Following an 8065 power-up, the timer's operation is disabled", and Fig 6-34 "1st write to
    /// 0005 after any 8065 reset enables watchdog timer operation").
    pub watchdog_running: bool,
    /// Bit-7 overflows counted since the last reference to 0x05.
    pub watchdog_count: u64,
    /// Machine states since reset: the phase of the master I/O timer for the watchdog clock.
    pub timer_states: u64,
    pub stats: Stats65,
}

impl Ext65 {
    /// The 8065 state for an image holding `banks`. The boot bank's contents are not kept here:
    /// the caller places them in `Bus::mem` (`Bus::load_rom`).
    pub fn new(banks: &[(u8, Vec<u8>)]) -> Ext65 {
        let mut b: [Option<Arc<Vec<u8>>>; 16] = Default::default();
        let mut boot_in_mem = false;
        for (n, m) in banks {
            if *n == BOOT_BANK {
                boot_in_mem = true;
            } else {
                b[*n as usize & 0xF] = Some(Arc::new(m.clone()));
            }
        }
        Ext65 {
            banks: b,
            boot_in_mem,
            fetch_bank: 8,
            bank_select: 0,
            expand: false,
            rombank: None,
            word_direct_a0: WordDirectA0::default(),
            lsi: LsiModel::default(),
            lso_exp: [0; 4],
            timed_ad_cmd: 0,
            watchdog_reset_flag: false,
            watchdog_running: false,
            watchdog_count: 0,
            timer_states: 0,
            stats: Stats65::default(),
        }
    }

    /// Reset state (FACT: HWREF §6-5.13.6): expansion off, bank select 0, fetch from bank 8.
    pub fn reset(&mut self) {
        self.fetch_bank = 8;
        self.bank_select = 0;
        self.expand = false;
        self.rombank = None;
        self.watchdog_running = false;
        self.watchdog_count = 0;
        self.timer_states = 0;
    }

    /// A byte reference to 0x05 (read or write) clears the watchdog; the first write since reset
    /// also starts it (FACT: HWREF §6-5.17: "software must reference the timer at least once every
    /// watchdog period ... Any address mode can be used in the reference; however, a byte
    /// reference must be used").
    pub fn watchdog_reference(&mut self, write: bool) {
        self.watchdog_count = 0;
        if write {
            self.watchdog_running = true;
        }
    }

    /// Advance the watchdog clock by `states`. Returns true when the watchdog times out.
    pub fn watchdog_tick(&mut self, states: u64) -> bool {
        let before = self.timer_states / WATCHDOG_TICK_STATES;
        self.timer_states += states;
        if !self.watchdog_running {
            return false;
        }
        self.watchdog_count += self.timer_states / WATCHDOG_TICK_STATES - before;
        self.watchdog_count >= WATCHDOG_COUNT
    }

    /// The bank an external access in `space` goes to.
    #[inline]
    pub fn bank_for(&self, space: Space) -> u8 {
        if !self.expand {
            return 8;
        }
        match space {
            Space::Fetch => self.fetch_bank,
            Space::Data => self.rombank.unwrap_or(self.bank_select & 0x0F),
            Space::Stack => self.bank_select >> 4,
        }
    }

    /// The image holds `bank`.
    #[inline]
    pub fn has_bank(&self, bank: u8) -> bool {
        (bank == BOOT_BANK && self.boot_in_mem) || self.banks[bank as usize & 0xF].is_some()
    }

    fn lsi_value(&self, i: usize) -> u8 {
        match self.lsi {
            LsiModel::Fixed(v) => v[i],
            LsiModel::EchoA if i == 0 => (self.lso_exp[0] & 0x7F) | 0x80,
            LsiModel::EchoA => 0xFF,
        }
    }
}

/// Register pairs that are byte-only: a word read returns the even byte with 0xFF above it.
/// FACT: the P3M and VILE logs of `0x100_v002` read words 0x08, 0x0A, 0x0C, 0x1A and 0x1E as
/// 0xFF00, 0xFF68, 0xFF00, 0xFF00 and 0xFF00/0xFF1F: all five byte-only pairs the program reads
/// show 0xFF in the high byte. INFERENCE: the rule holds for these pairs; the other pairs return
/// both bytes.
const BYTE_ONLY_PAIRS: [u8; 5] = [0x08, 0x0A, 0x0C, 0x1A, 0x1E];

/// Word SFRs whose low byte, written alone, is sign-extended into the high byte (FACT: HWREF
/// 6-14 "A load byte to a word-length SFR results in a sign-extended word value"; INFERENCE: any
/// byte write, not only LDB).
const WORD_SFRS: [u8; 6] = [0x10, 0x12, 0x14, 0x16, 0x18, 0x1C];

impl Bus {
    fn x65(&self) -> &Ext65 {
        self.x65.as_deref().expect("8065 access on an 8061 machine")
    }
    fn x65m(&mut self) -> &mut Ext65 {
        self.x65.as_deref_mut().expect("8065 access on an 8061 machine")
    }

    /// Byte `addr` (>= 0x2000) of external `bank`, without side effects; 0xFF where the image has
    /// no such bank. The boot bank is read from `mem`.
    #[inline]
    pub fn rom65(&self, bank: u8, addr: u16) -> u8 {
        let x = self.x65();
        if bank == BOOT_BANK && x.boot_in_mem {
            return self.mem[addr as usize];
        }
        match &x.banks[bank as usize & 0xF] {
            Some(m) => m[addr as usize],
            None => 0xFF,
        }
    }

    /// 8065 I/O status / memory expansion register (0x0A). FACT: HWREF Fig 6-33 / Table 6-21:
    /// b0 HSO CAM or holding buffer full, b1 HSI FIFO potential overflow (3 or fewer of 15 free),
    /// b2 HSI data available, b3 immediate A/D done, b4 memory expansion enable, b5 HSO time/count
    /// read register full, b6 timed A/D done, b7 HSO output holding buffer full.
    /// - b0, b2, b3 come from the 8061 peripheral model (same meaning);
    /// - b1 uses the 8065 threshold on the 8061 FIFO (12 of 15 used; the 8061 FIFO holds 11, so
    ///   it never sets until V2 models the 15-deep FIFO);
    /// - b5 and b6 read 1: there is no HSO read register or timed A/D in V1, and 1 is the idle
    ///   value every logged P3M/VILE sample shows (FACT: `0x100_v002` logs, 0x0A = 0x68);
    /// - b7 reads 0 (no separate holding-buffer model in V1).
    pub fn ios65(&self) -> u8 {
        let p = self.periph.io_status_value();
        let b1 = if self.periph.hsi_queued() >= 12 { 0x02 } else { 0 };
        (p & 0x0D) | b1 | if self.x65().expand { 0x10 } else { 0 } | 0x20 | 0x40
    }

    /// Byte read of an 8065 SFR (0x00-0x23) with its side effects.
    pub fn sfr65_read8(&mut self, a: u8) -> u8 {
        match a {
            0x00 | 0x01 => 0,
            0x05 => {
                self.x65m().watchdog_reference(false);
                self.periph.watchdog_kicks += 1;
                self.periph.read_sfr(a)
            }
            0x02..=0x04 | 0x06 | 0x0B..=0x0E => self.periph.read_sfr(a),
            // Byte 0x07: timed A/D result low; byte 0x0F: timed A/D result high (Table 6-5).
            0x07 | 0x0F => 0,
            0x0A => self.ios65(),
            0x11 => self.x65().bank_select,
            // Master I/O timer high byte: the 16-bit 8061 timer has none (24-bit timer is V2).
            0x13 => 0,
            // HSO used slot count: all 30 slots free (the reset value 0001_1110, FACT: HWREF
            // 6-39; the 8065 CAM is V2) and the watchdog-reset flag in bit 6.
            0x1B => {
                let x = self.x65m();
                let v = 0x1E | if x.watchdog_reset_flag { 0x40 } else { 0 };
                x.watchdog_reset_flag = false;
                v
            }
            0x15 | 0x17 | 0x19 | 0x1D => {
                let x = self.x65m();
                x.stats.lsi_reads += 1;
                x.lsi_value(lsi_index(a))
            }
            _ => self.mem[a as usize],
        }
    }

    /// Word read of an 8065 SFR; A0 is ignored (FACT: HWREF 6-14).
    pub fn sfr65_read16(&mut self, a: u8) -> u16 {
        let a = a & !1;
        match a {
            0x00 => 0,
            a if BYTE_ONLY_PAIRS.contains(&a) => self.sfr65_read8(a) as u16 | 0xFF00,
            // Master I/O timer low and middle bytes.
            0x06 => self.periph.read_sfr(0x06) as u16 | (self.periph.read_sfr(0x07) as u16) << 8,
            0x02 | 0x04 | 0x0E => self.periph.read_sfr(a) as u16 | (self.periph.read_sfr(a + 1) as u16) << 8,
            _ => self.mem[a as usize] as u16 | (self.mem[a as usize + 1] as u16) << 8,
        }
    }

    /// Byte write of an 8065 SFR.
    pub fn sfr65_write8(&mut self, a: u8, v: u8) {
        match a {
            // Read-only, or (0x1B) only bit 7 is writable and the CAM it reserves is V2.
            0x00 | 0x01 | 0x06 | 0x0B | 0x13 | 0x1B => {}
            0x05 => {
                self.x65m().watchdog_reference(true);
                self.periph.write_sfr(a, v);
            }
            0x02..=0x04 | 0x0C..=0x0F => self.periph.write_sfr(a, v),
            0x07 => self.x65m().timed_ad_cmd = v,
            // Only bit 4 (memory expansion enable) is writable (FACT: HWREF 6-5.13.1.1).
            0x0A => self.x65m().expand = v & 0x10 != 0,
            0x11 => self.x65m().bank_select = v,
            0x15 | 0x17 | 0x19 | 0x1D => self.x65m().lso_exp[lsi_index(a)] = v,
            a if WORD_SFRS.contains(&a) => {
                self.mem[a as usize] = v;
                self.mem[a as usize + 1] = if v & 0x80 != 0 { 0xFF } else { 0 };
            }
            _ => self.mem[a as usize] = v,
        }
    }

    /// Word write of an 8065 SFR; A0 is ignored.
    pub fn sfr65_write16(&mut self, a: u8, v: u16) {
        let a = a & !1;
        match a {
            0x00 | 0x06 => {}
            // A word write to 0x04 is the A/D command alone: the watchdog at 0x05 takes byte
            // references only (FACT: HWREF §6-5.17). INFERENCE: the high byte goes nowhere.
            0x04 => self.periph.write_sfr(0x04, v as u8),
            // A word write to 0x0C writes the HSI transition mask alone. INFERENCE from the
            // `0x100_v002` logs: VILE's word write to 0x0C (indirect test) leaves I/O status at
            // 0x68, while P3M's byte write to 0x0D in the same test raises bits 0 and 7 (0xE9),
            // so the word write did not reach 0x0D.
            0x0C => self.sfr65_write8(0x0C, v as u8),
            0x02 | 0x0E | 0x08 | 0x0A | 0x1A | 0x1E => {
                self.sfr65_write8(a, v as u8);
                self.sfr65_write8(a + 1, (v >> 8) as u8);
            }
            _ => {
                self.mem[a as usize] = v as u8;
                self.mem[a as usize + 1] = (v >> 8) as u8;
            }
        }
    }

    /// Byte read at a 16-bit address on an 8065 machine.
    pub fn read65(&mut self, addr: u16, space: Space) -> u8 {
        match addr {
            0x0000..=0x0023 => self.sfr65_read8(addr as u8),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => 0,
            0x0024..=0x1FFF => self.mem[addr as usize],
            _ => {
                let x = self.x65m();
                let b = x.bank_for(space);
                if !x.has_bank(b) {
                    x.stats.absent_bank_reads += 1;
                }
                self.rom65(b, addr)
            }
        }
    }

    /// Word read at a 16-bit address on an 8065 machine. On chip, A0 is ignored (word locations,
    /// HWREF 6-5.3.5); off chip, the second byte toggles A0 as on the 8061 (`Bus::read16`).
    pub fn read65w(&mut self, addr: u16, space: Space) -> u16 {
        if addr < 0x24 {
            return self.sfr65_read16(addr as u8);
        }
        let (a0, a1) = if addr < 0x400 { (addr & !1, addr | 1) } else { (addr, addr ^ 1) };
        self.read65(a0, space) as u16 | (self.read65(a1, space) as u16) << 8
    }

    /// Byte write at a 16-bit address on an 8065 machine. ROM is write-protected (writes are
    /// counted by bank).
    pub fn write65(&mut self, addr: u16, v: u8, space: Space) {
        match addr {
            0x0000..=0x0023 => self.sfr65_write8(addr as u8, v),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => {}
            0x0024..=0x1FFF => self.mem[addr as usize] = v,
            _ => {
                let x = self.x65m();
                let b = x.bank_for(space);
                x.stats.rom_writes += 1;
                x.stats.last_rom_write = Some((b, addr, v));
            }
        }
    }

    pub fn write65w(&mut self, addr: u16, v: u16, space: Space) {
        if addr < 0x24 {
            return self.sfr65_write16(addr as u8, v);
        }
        let (a0, a1) = if addr < 0x400 { (addr & !1, addr | 1) } else { (addr, addr ^ 1) };
        self.write65(a0, v as u8, space);
        self.write65(a1, (v >> 8) as u8, space);
    }

    /// Byte at `addr` without side effects, as an 8065 instruction fetch would see it from
    /// `bank` (below 0x2000 the common space).
    pub fn peek65(&self, bank: u8, addr: u16) -> u8 {
        match addr {
            0x0000..=0x0023 => match addr as u8 {
                0x00 | 0x01 => 0,
                0x0A => self.ios65(),
                0x11 => self.x65().bank_select,
                0x1B => 0x1E | if self.x65().watchdog_reset_flag { 0x40 } else { 0 },
                a @ (0x02..=0x0F) => self.periph.peek_sfr(a),
                a => self.mem[a as usize],
            },
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => 0,
            0x0024..=0x1FFF => self.mem[addr as usize],
            _ => self.rom65(bank, addr),
        }
    }
}

fn lsi_index(a: u8) -> usize {
    match a {
        0x15 => 0,
        0x17 => 1,
        0x19 => 2,
        _ => 3,
    }
}
