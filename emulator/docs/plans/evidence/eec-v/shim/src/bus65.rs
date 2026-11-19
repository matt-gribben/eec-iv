//! SCRATCH 8065 bus shim (not production): banked external memory, width-aware SFRs 0x00-0x23,
//! on-chip RAM 0x0024-0x03FF flat (bank selection done by the CPU), shared external RAM
//! 0x0400-0x1FFF, banked ROM 0x2000-0xFFFF.  Instrumented to report what the strategy touches.
use eec_emu::periph::Periph;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ctx {
    Fetch,
    Data,
    Stack,
}

pub struct Bus {
    pub mem: Box<[u8; 0x10000]>,
    pub banks: Vec<Option<Box<[u8; 0x10000]>>>,
    pub periph: Periph,
    /// Bank currently driving instruction fetch (the output latch, not PSW).
    pub fetch_bank: u8,
    pub bank_sel: u8, // 0x0011: lo = data, hi = stack
    pub expand: bool, // 0x000A bit 4
    pub rombank_override: Option<u8>,
    pub ctx: Ctx,
    pub sfr: [u8; 0x24],
    // instrumentation
    pub ext_io: BTreeMap<u16, (u64, u64)>,
    pub sfr_hits: BTreeMap<(u8, bool, bool), u64>,
    pub data_bank_reads: BTreeMap<u8, u64>,
    pub missing_bank: BTreeMap<u8, u64>,
    pub rom_writes: BTreeMap<(u8, u16), u64>,
    pub word: bool,
    pub lsi: u8,
    pub lsi_echo: bool,
}

impl Bus {
    pub fn new() -> Bus {
        let mut sfr = [0u8; 0x24];
        sfr[0x1B] = 0x1E; // HSO used slot count reset value 00011110 (HWREF 6-39)
        Bus {
            mem: Box::new([0; 0x10000]),
            banks: (0..16).map(|_| None).collect(),
            periph: Periph::new(),
            fetch_bank: 8,
            bank_sel: 0,
            expand: false,
            rombank_override: None,
            ctx: Ctx::Fetch,
            sfr,
            ext_io: BTreeMap::new(),
            sfr_hits: BTreeMap::new(),
            data_bank_reads: BTreeMap::new(),
            missing_bank: BTreeMap::new(),
            rom_writes: BTreeMap::new(),
            word: false,
            lsi_echo: std::env::var("LSI_ECHO").is_ok(),
            lsi: std::env::var("LSI").ok().map(|v| u8::from_str_radix(&v, 16).unwrap()).unwrap_or(0xFF),
        }
    }

    pub fn load_bank(&mut self, bank: u8, img56k: &[u8]) {
        let mut m = Box::new([0xFFu8; 0x10000]);
        m[0x2000..0x2000 + img56k.len()].copy_from_slice(img56k);
        self.banks[bank as usize] = Some(m);
    }

    fn ext_bank(&self) -> u8 {
        match self.ctx {
            Ctx::Fetch => self.fetch_bank,
            Ctx::Data => {
                if let Some(b) = self.rombank_override {
                    b
                } else if self.expand {
                    self.bank_sel & 0x0F
                } else {
                    self.fetch_bank
                }
            }
            Ctx::Stack => {
                if self.expand {
                    self.bank_sel >> 4
                } else {
                    self.fetch_bank
                }
            }
        }
    }

    fn sfr_read(&mut self, a: u8) -> u8 {
        *self.sfr_hits.entry((a, self.word, false)).or_default() += 1;
        match a {
            0x00 | 0x01 => 0,
            0x02..=0x05 | 0x08 | 0x09 | 0x0B..=0x0E => self.periph.read_sfr(a),
            0x06 => self.periph.read_sfr(0x06),
            0x07 => {
                if self.word {
                    self.periph.read_sfr(0x07)
                } else {
                    0 // A/D timed result low
                }
            }
            0x0F => {
                if self.word {
                    self.periph.read_sfr(0x0F)
                } else {
                    0 // A/D timed result high
                }
            }
            0x0A => {
                // 8065 layout (HWREF Fig 6-33): b0 HSO full, b1 HSI potential ovf, b2 HSI avail,
                // b3 ISM A/D done, b4 mem expand enable, b5 HSO read full, b6 TSM A/D done, b7 HSO hold full
                let p = self.periph.io_status_value();
                (p & 0x0F) | if self.expand { 0x10 } else { 0 } | 0x40
            }
            0x11 if !self.word => self.bank_sel,
            0x15 if !self.word && self.lsi_echo => (self.sfr[0x15] & 0x7F) | 0x80,
            0x15 | 0x17 | 0x19 | 0x1D if !self.word => self.lsi,
            _ => self.sfr[a as usize],
        }
    }

    fn sfr_write(&mut self, a: u8, v: u8) {
        *self.sfr_hits.entry((a, self.word, true)).or_default() += 1;
        match a {
            0x00 | 0x01 => {}
            0x02..=0x09 | 0x0B..=0x0F => self.periph.write_sfr(a, v),
            0x0A => self.expand = v & 0x10 != 0,
            0x11 if !self.word => self.bank_sel = v,
            _ => self.sfr[a as usize] = v,
        }
    }

    pub fn read8(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x0023 => self.sfr_read(addr as u8),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => 0,
            0x0024..=0x03FF => self.mem[addr as usize],
            0x0400..=0x1FFF => {
                self.ext_io.entry(addr & 0xFFF0).or_default().0 += 1;
                self.mem[addr as usize]
            }
            _ => {
                let b = self.ext_bank();
                if self.ctx == Ctx::Data {
                    *self.data_bank_reads.entry(b).or_default() += 1;
                }
                match &self.banks[b as usize] {
                    Some(m) => m[addr as usize],
                    None => {
                        *self.missing_bank.entry(b).or_default() += 1;
                        0xFF
                    }
                }
            }
        }
    }

    pub fn peek8(&self, addr: u16) -> u8 {
        if addr >= 0x2000 {
            match &self.banks[self.fetch_bank as usize] {
                Some(m) => m[addr as usize],
                None => 0xFF,
            }
        } else if addr < 0x24 {
            self.sfr[addr as usize]
        } else {
            self.mem[addr as usize]
        }
    }

    pub fn fetch8(&self, addr: u16) -> u8 {
        self.peek8(addr)
    }

    pub fn write8(&mut self, addr: u16, v: u8) {
        match addr {
            0x0000..=0x0023 => self.sfr_write(addr as u8, v),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => {}
            0x0024..=0x03FF => self.mem[addr as usize] = v,
            0x0400..=0x1FFF => {
                self.ext_io.entry(addr & 0xFFF0).or_default().1 += 1;
                self.mem[addr as usize] = v
            }
            _ => {
                let b = self.ext_bank();
                *self.rom_writes.entry((b, addr)).or_default() += 1;
            }
        }
    }

    pub fn read16(&mut self, addr: u16) -> u16 {
        self.word = true;
        // 8065: SFR word references ignore A0 (HWREF 6-14)
        let a = if addr < 0x24 { addr & !1 } else { addr };
        let lo = self.read8(a) as u16;
        let hi = self.read8(a.wrapping_add(1)) as u16;
        self.word = false;
        lo | hi << 8
    }

    pub fn write16(&mut self, addr: u16, v: u16) {
        self.word = true;
        let a = if addr < 0x24 { addr & !1 } else { addr };
        self.write8(a, v as u8);
        self.write8(a.wrapping_add(1), (v >> 8) as u8);
        self.word = false;
    }

    pub fn peek16(&self, addr: u16) -> u16 {
        self.peek8(addr) as u16 | (self.peek8(addr.wrapping_add(1)) as u16) << 8
    }
}
