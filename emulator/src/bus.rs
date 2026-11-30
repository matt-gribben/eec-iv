//! System bus for an 8061 EEC-IV module: flat 64 KiB address space with
//! - 0x0000-0x0001 hard-wired zero register,
//! - 0x0002-0x000F SFRs (delegated to [`Periph`]),
//! - 0x0010-0x1FFF register file + external RAM/KAM (plain RAM here),
//! - ROM from 0x2000 (write-protected; writes are counted and ignored).
//!
//! The M-Bus (slave PC / DAR) is deliberately NOT modelled: research note
//! `08-emulator-notes/technical-notes.md` §4.2 recommends a flat memory abstraction for v1.

use crate::bus65::Ext65;
use crate::cpu::CpuKind;
use crate::image::ImageInfo;
use crate::periph::Periph;

/// External (off-chip) I/O window.  HWREF Table 2-4: "0900-09FF Reserved for I/O and CART
/// Expansion"; "^0930 - Hardware Calibration Select Port"; "^092F - Bidirectional Off-Chip I/O
/// Port".  Only addresses registered in [`Bus::input_ports`] are modelled, plus the CART registers
/// when a CART is attached ([`Bus::attach_cart`]); the rest is RAM.
pub const EXT_IO: std::ops::RangeInclusive<u16> = 0x0900..=0x09FF;

/// Why [`Bus::write_rom_at`] refused a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomWriteError {
    /// The bytes would run past 0xFFFF (banks do not continue into the next).
    PastEnd { at: crate::addr::Addr, len: usize },
    /// The loaded image holds no such bank.
    NoBank { at: crate::addr::Addr },
}

impl std::fmt::Display for RomWriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RomWriteError::PastEnd { at, len } => write!(f, "{len} bytes at {at} run past 0xFFFF"),
            RomWriteError::NoBank { at } => write!(f, "the image holds no bank for {at}"),
        }
    }
}

impl std::error::Error for RomWriteError {}

#[derive(Clone)]
pub struct Bus {
    pub mem: Box<[u8; 0x10000]>,
    /// First address that is ROM (normally 0x2000).
    pub rom_start: u16,
    /// Last ROM address (inclusive).
    pub rom_end: u16,
    pub periph: Periph,
    pub stats: BusStats,
    /// Read-only external input ports in the 0x0900-0x09FF window: (address, level).  Reads
    /// return the level; writes still land in the backing RAM.  Empty by default.  Example:
    /// A9L reads its fuel-pump monitor on 0x0930 bit 2 (INFERENCE from @26bd, see
    /// `research/05-hardware-io/hsi-sti-sto.md`).
    pub input_ports: Vec<(u16, u8)>,
    /// Tool switch, not hardware: while `Some`, data reads (not instruction fetches) from the ROM
    /// return 0 except inside the listed inclusive ranges. The strategy-identity sandbox
    /// (`identity::call_arguments`) sets it so that how a callee returns depends on the program
    /// (its code and the argument bytes after the calls it runs), not on calibration data.
    pub rom_data_windows: Option<Vec<(u16, u16)>>,
    /// How the loaded image was classified and mapped (`None` before a load).
    pub image: Option<ImageInfo>,
    /// The 8065 memory system, present when the image is 8065 code (`bus65.rs`). The 8061 path
    /// never touches it.
    pub x65: Option<Box<Ext65>>,
    /// The debugger's hook on data accesses (`crate::debug`): the last writer of each byte below
    /// 0x2000 and the accesses to watched ranges. `None` costs one branch per access.
    pub tap: Option<Box<crate::debug::Tap>>,
    /// The tap wants data reads, and writes ([`Bus::sync_tap`]): what the hot paths test, so a
    /// tap that keeps only last writers never sees a read, and one that counts only reads never
    /// sees a write.
    pub tap_reads: bool,
    pub tap_writes: bool,
}

#[derive(Default, Debug, Clone)]
pub struct BusStats {
    pub rom_writes: u64,
    pub last_rom_write: Option<(u16, u8)>,
    /// Odd-address word accesses to external memory (modelled as A0 toggle).
    pub odd_word_accesses: u64,
    /// Odd-address word accesses inside the register file (behaviour UNKNOWN).
    pub odd_word_internal: u64,
}

impl Bus {
    pub fn new() -> Bus {
        Bus {
            mem: Box::new([0xFF; 0x10000]),
            rom_start: 0x2000,
            rom_end: 0x1FFF,
            periph: Periph::new(),
            stats: BusStats::default(),
            input_ports: Vec::new(),
            rom_data_windows: None,
            image: None,
            x65: None,
            tap: None,
            tap_reads: false,
            tap_writes: false,
        }
    }

    /// The processor the loaded image is for.
    pub fn kind(&self) -> CpuKind {
        if self.x65.is_some() {
            CpuKind::I8065
        } else {
            CpuKind::I8061
        }
    }

    /// Load an 8065 multi-bank image with an explicit bank map (one CPU bank per file slot, in
    /// file order), overriding detection. See [`crate::image::classify_with_map`].
    pub fn load_rom_with_bank_map(&mut self, image: &[u8], bank_map: &[u8]) -> Result<(), String> {
        let (info, banks) = crate::image::classify_with_map(image, Some(bank_map))?;
        self.load_8065(info, banks);
        Ok(())
    }

    /// Load an image with an explicit [`BankLayout`](crate::image::BankLayout) (a bank map,
    /// and a 216 KB dump's short bank), or by detection when `layout` is `None`.
    pub fn load_rom_with_layout(&mut self, image: &[u8], layout: Option<&crate::image::BankLayout>) -> Result<(), String> {
        match layout {
            None => self.load_rom(image),
            Some(l) => {
                let (info, banks) = crate::image::classify_with_layout(image, Some(l))?;
                if info.kind != CpuKind::I8065 {
                    return Err(crate::image::LoadError::MapOn8061.into());
                }
                self.load_8065(info, banks);
                Ok(())
            }
        }
    }

    /// The image byte at `at` (0x2000 upwards) with no side effects: an 8065 bank's ROM where
    /// `at` names a bank (data-bank-1 RAM is not ROM: the image's own byte is read), else the
    /// plain space (an 8061 image, or an 8065's boot bank). 0xFF where the image has no such bank.
    pub fn rom_at(&self, at: crate::addr::Addr) -> u8 {
        match (at.bank, self.x65.is_some()) {
            (Some(b), true) => self.rom65(b, at.addr),
            _ => self.mem[at.addr as usize],
        }
    }

    /// A data read at `at` with no side effects, as the strategy would see it: an 8065 bank's
    /// byte (through its windows and data-bank-1 RAM) where `at` names a bank, else
    /// [`Bus::peek8`]. Ledger reads go through here, so a banked entry reads its own bank.
    pub fn peek_at(&self, at: crate::addr::Addr) -> u8 {
        match (at.bank, self.x65.is_some()) {
            (Some(b), true) => self.peek65(b, at.addr),
            _ => self.peek8(at.addr),
        }
    }

    /// Whether the loaded image holds bank `bank` (an 8061 image holds bank 8 only, the plain
    /// space).
    pub fn has_image_bank(&self, bank: u8) -> bool {
        match self.x65.as_deref() {
            Some(x) => x.has_bank(bank),
            None => bank == crate::image::BOOT_BANK,
        }
    }

    /// Writes image bytes from `at` (a tool's edit; the strategy's own ROM writes are ignored):
    /// the plain space and an 8065's boot bank in `mem`, another 8065 bank in its store.
    /// Nothing is written when the bytes would run past 0xFFFF or the bank is not in the image.
    pub fn write_rom_at(&mut self, at: crate::addr::Addr, bytes: &[u8]) -> Result<(), RomWriteError> {
        let range = at.addr as usize..at.addr as usize + bytes.len();
        if range.end > 0x10000 {
            return Err(RomWriteError::PastEnd { at, len: bytes.len() });
        }
        if at.bank.is_some_and(|b| !self.has_image_bank(b)) {
            return Err(RomWriteError::NoBank { at });
        }
        match (at.bank, self.x65.as_deref_mut()) {
            (Some(b), Some(x)) if b != crate::image::BOOT_BANK || !x.boot_in_mem => {
                let m = x.banks[b as usize & 0xF].as_mut().ok_or(RomWriteError::NoBank { at })?;
                std::sync::Arc::make_mut(m)[range].copy_from_slice(bytes);
            }
            _ => self.mem[range].copy_from_slice(bytes),
        }
        Ok(())
    }

    fn load_8065(&mut self, info: ImageInfo, banks: crate::image::Banks) {
        for b in self.mem[..0x2000].iter_mut() {
            *b = 0;
        }
        // `mem` above 0x2000 is the boot bank's only copy: the 8065 core fetches and reads bank 8
        // from here (`Bus::rom65`), so an edit written to `mem` (a session calibration or code
        // edit) is what runs, as on an 8061 image. `Ext65` holds the other banks.
        match banks.iter().find(|(n, _)| *n == crate::image::BOOT_BANK) {
            Some((_, m)) => self.mem[0x2000..].copy_from_slice(&m[0x2000..]),
            None => self.mem[0x2000..].fill(0xFF),
        }
        self.rom_start = 0x2000;
        self.rom_end = 0xFFFF;
        self.x65 = Some(Box::new(Ext65::new(&banks)));
        self.periph.capture_8065 = true;
        self.image = Some(info);
    }

    /// Load a ROM image.  Images of 64 KiB map file offset 0 to address 0x0000;
    /// anything up to 56 KiB maps file offset 0 to 0x2000 (`09-calibrations/rom-format.md`).
    ///
    /// 8065 images (112 KB, 256 KB, or a 56/64 KB single-bank 8065 image) are classified and
    /// mapped by [`crate::image::classify`]; the machine then runs the 8065 core.
    pub fn load_rom(&mut self, image: &[u8]) -> Result<(), String> {
        let (info, banks) = crate::image::classify(image)?;
        if info.kind == CpuKind::I8065 {
            self.load_8065(info, banks);
            return Ok(());
        }
        self.x65 = None;
        // A bus that held an 8065 image routes its HSI edges back to the 8061's FIFO.
        self.periph.capture_8065 = false;
        self.periph.hsi_capture_queue.clear();
        self.image = Some(info);
        let (base, data): (usize, &[u8]) = match image.len() {
            0x10000 => (0x2000, &image[0x2000..]),
            n if n <= 0xE000 => (0x2000, image),
            // A few tool exports append a short trailer after a 56K image (eecanalyzer's GSALI
            // X2P.bin has 16 extra bytes; its first 56K differ from mercury64's GSALI_X2P.bin
            // in only 2 bytes, and both pass the checksum).
            // Only the 0x2000-0xFFFF window can be ROM, so keep the first 56K.
            n if n < 0xE000 + 0x100 => (0x2000, &image[..0xE000]),
            n => return Err(format!("Unsupported ROM size: {n} bytes")),
        };
        // RAM below the ROM starts cleared (the strategy initialises it); ROM area unprogrammed = FF.
        for b in self.mem[..base].iter_mut() {
            *b = 0;
        }
        self.mem[base..base + data.len()].copy_from_slice(data);
        for b in self.mem[base + data.len()..].iter_mut() {
            *b = 0xFF;
        }
        self.rom_start = base as u16;
        // Treat the whole 0x2000-0xFFFF window as ROM: a 32K image still has nothing writable above it.
        self.rom_end = 0xFFFF;
        Ok(())
    }

    /// Brings [`Bus::tap_reads`] and [`Bus::tap_writes`] up to date with the tap. Call after
    /// installing, removing or changing it.
    pub fn sync_tap(&mut self) {
        (self.tap_reads, self.tap_writes) = self.tap.as_deref().map_or((false, false), |t| (t.wants_reads(), t.wants_writes()));
    }

    #[inline]
    pub fn read8(&mut self, addr: u16) -> u8 {
        let v = self.read8_untapped(addr);
        if self.tap_reads {
            self.tap_read(None, addr, v);
        }
        v
    }

    /// Tells the debugger's tap which instruction is executing, and in which fetch bank
    /// (`Cpu::step`; an interrupt entry gives the vector's cell).
    #[inline(always)]
    pub fn set_tap_pc(&mut self, bank: u8, pc: u16) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.pc = pc;
            t.bank = bank;
        }
    }

    /// The debugger's tap sees a data read at `addr` (in `bank` on an 8065 above 0x2000). Out of
    /// line: a run without a tap pays one branch.
    #[cold]
    #[inline(never)]
    pub(crate) fn tap_read(&mut self, bank: Option<u8>, addr: u16, v: u8) {
        if let Some(t) = self.tap.as_deref_mut() {
            t.on_read(bank, addr, v);
        }
    }

    /// The debugger's tap sees a write, before it lands; the byte it replaces is read only when a
    /// watch range needs it.
    #[cold]
    #[inline(never)]
    pub(crate) fn tap_write(&mut self, bank: Option<u8>, addr: u16, v: u8) {
        let Some(t) = self.tap.as_deref() else { return };
        // The byte a write replaces is read only for a watched location (a change watch needs it,
        // and a hit records it).
        let old = if t.write_watched(bank, addr) {
            match bank {
                Some(b) => self.peek65(b, addr),
                None if self.x65.is_some() => self.peek65(crate::image::BOOT_BANK, addr),
                None => self.peek8(addr),
            }
        } else {
            v
        };
        let states = self.periph.states;
        if let Some(t) = self.tap.as_deref_mut() {
            t.on_write(bank, addr, old, v, states);
        }
    }

    #[inline(always)]
    fn read8_untapped(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000 | 0x0001 => 0,
            0x0002..=0x000F => self.periph.read_sfr(addr as u8),
            a if self.rom_data_windows.is_some() && a >= self.rom_start => {
                let open = self.rom_data_windows.as_ref().is_some_and(|w| w.iter().any(|&(lo, hi)| a >= lo && a <= hi));
                if open { self.peek_mem(a) } else { 0 }
            }
            _ => {
                if let Some(c) = self.periph.cart.as_deref_mut() {
                    if let Some(v) = c.cpu_read(addr) {
                        return v;
                    }
                }
                self.peek_mem(addr)
            }
        }
    }

    /// Put a CART (`cart.rs`) on `page` (0x0900 for mask option "A", the page every 8061 image in
    /// the corpus uses), in its hardware-reset state at the current machine state. Its registers
    /// then answer instead of the RAM under them, and it raises the external interrupt.
    pub fn attach_cart(&mut self, page: u16) {
        self.periph.cart = Some(Box::new(crate::cart::Cart::new(page, self.periph.states, self.periph.states_per_second)));
    }

    /// Take the CART off the bus.
    pub fn detach_cart(&mut self) -> Option<Box<crate::cart::Cart>> {
        self.periph.cart.take()
    }

    /// The attached CART, if any.
    pub fn cart(&self) -> Option<&crate::cart::Cart> {
        self.periph.cart.as_deref()
    }

    /// The attached CART, if any, for the host side of the link.
    pub fn cart_mut(&mut self) -> Option<&mut crate::cart::Cart> {
        self.periph.cart.as_deref_mut()
    }

    #[inline]
    fn peek_mem(&self, addr: u16) -> u8 {
        if !self.input_ports.is_empty() && EXT_IO.contains(&addr) {
            if let Some(&(_, v)) = self.input_ports.iter().find(|p| p.0 == addr) {
                return v;
            }
        }
        self.mem[addr as usize]
    }

    /// Set (or add) an external input port level.
    /// The level an external input port reads (0 where none was set).
    pub fn input_port(&self, addr: u16) -> u8 {
        self.input_ports.iter().find(|p| p.0 == addr).map_or(0, |p| p.1)
    }

    /// Sets one bit of an external input port, keeping the others.
    #[inline]
    pub fn set_input_bit(&mut self, addr: u16, bit: u8, on: bool) {
        let mask = 1u8 << bit;
        if let Some(p) = self.input_ports.iter_mut().find(|p| p.0 == addr) {
            if on {
                p.1 |= mask;
            } else {
                p.1 &= !mask;
            }
            return;
        }
        // A port not set yet starts from what its address reads: on an 8065 a device or companion
        // window's fill (V4g), so the other bits keep reading as before.
        let base = self.x65.as_deref().and_then(|x| x.windows().at(addr)).map_or(0, |w| w.fill);
        let v = if on { base | mask } else { base & !mask };
        self.input_ports.push((addr, v));
    }

    pub fn set_input_port(&mut self, addr: u16, value: u8) {
        match self.input_ports.iter_mut().find(|p| p.0 == addr) {
            Some(p) => p.1 = value,
            None => self.input_ports.push((addr, value)),
        }
    }

    /// Read without side effects (for disassembly/debugging).
    #[inline]
    pub fn peek8(&self, addr: u16) -> u8 {
        match addr {
            0x0000 | 0x0001 => 0,
            0x0002..=0x000F => self.periph.peek_sfr(addr as u8),
            _ => {
                if let Some(v) = self.periph.cart.as_deref().and_then(|c| c.peek(addr)) {
                    return v;
                }
                self.peek_mem(addr)
            }
        }
    }

    #[inline]
    pub fn write8(&mut self, addr: u16, v: u8) {
        if self.tap_writes {
            self.tap_write(None, addr, v);
        }
        match addr {
            0x0000 | 0x0001 => {}
            0x0002..=0x000F => self.periph.write_sfr(addr as u8, v),
            a if a >= self.rom_start && a <= self.rom_end => {
                self.stats.rom_writes += 1;
                self.stats.last_rom_write = Some((a, v));
            }
            _ => {
                if let Some(c) = self.periph.cart.as_deref_mut() {
                    if c.cpu_write(addr, v) {
                        return;
                    }
                }
                self.mem[addr as usize] = v
            }
        }
    }

    /// Address of the second byte of a word access.
    ///
    /// INFERENCE (from HWREF App. A-2, which describes the memory side): external MBus memories
    /// select the byte within a word with DAR bit A0, and the strobe for the second byte
    /// *toggles* A0 without carrying into the other address bits.  So a word access at an odd
    /// external address X uses X then X-1.  Strategies do make such accesses (e.g. CBAZA
    /// `stw R56,[R54+21]` with R54 = 0x0940), but they target the I/O-like 0x0940+ region, so
    /// what real hardware does there is unverified.
    /// UNKNOWN: odd word access inside the on-chip register file (< 0x100); linear here.
    #[inline]
    fn second_byte(&mut self, addr: u16) -> u16 {
        if addr & 1 == 0 {
            addr.wrapping_add(1)
        } else if addr >= 0x100 {
            self.stats.odd_word_accesses += 1;
            addr ^ 1
        } else {
            self.stats.odd_word_internal += 1;
            addr.wrapping_add(1)
        }
    }

    pub fn read16(&mut self, addr: u16) -> u16 {
        let lo = self.read8(addr) as u16;
        let a2 = self.second_byte(addr);
        let hi = self.read8(a2) as u16;
        lo | (hi << 8)
    }

    pub fn write16(&mut self, addr: u16, v: u16) {
        self.write8(addr, v as u8);
        let a2 = self.second_byte(addr);
        self.write8(a2, (v >> 8) as u8);
    }

    pub fn peek16(&self, addr: u16) -> u16 {
        let a2 = if addr & 1 != 0 && addr >= 0x100 { addr ^ 1 } else { addr.wrapping_add(1) };
        self.peek8(addr) as u16 | ((self.peek8(a2) as u16) << 8)
    }
}

impl Default for Bus {
    fn default() -> Self {
        Bus::new()
    }
}
