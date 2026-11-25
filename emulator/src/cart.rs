//! The CART (Custom Asynchronous Receiver/Transmitter): the serial port on the 81C62 RAM/CART and
//! 81C65 RAM/CART/DUCE companion chips that carries Ford's DCL (Data Communication Link) on late
//! EEC-IV modules.
//!
//! Sources. "HWREF" = Ford, *EEC-IV Custom ICs Architecture and Hardware Reference*, chapter 16
//! (PDF pages 341-391 of the local `research/10-sources/EEC-IV_Custom_IC_Architecture.pdf`).
//! "Research" = `research/06-diagnostics/dcl-research/cart-register-map.md` (what the X1L, CBAZA
//! ZA0 and DC strategies do with each register) and its §14 (what a model needs). Every
//! behaviour below is labelled **FACT** (stated by HWREF or read from strategy code),
//! **INFERENCE** (reasoned from facts) or **UNKNOWN** (not settled; the model's choice is stated
//! and is the conservative one).
//!
//! # Attachment
//! The CART is off the 8061 bus unless asked for: [`crate::Bus::attach_cart`] puts one on a page
//! (0x0900 for every 8061 image in the corpus, mask option "A"; 0x0F00 is option "D", used by the
//! 8065 image P3M). Detached, the 0x0900 window stays plain RAM, so every existing run is
//! unchanged. The 8065 bus path does not route to it (the 8065 core takes no interrupts yet).
//! The CART lives in [`crate::periph::Periph`], so `Clone` of the machine snapshots it.
//!
//! # Registers (HWREF Table 16-2, Table 16-7; page nn)
//! | Offset | Read | Write |
//! |---|---|---|
//! | 00-1D | IW0-IWE (low byte even, high byte odd); UART: 01 = transmit buffer, 03 = receive buffer | same |
//! | 20-21 | TCR (bit 15 reads 1) | TCR |
//! | 22-23 | TVESR | dropped |
//! | 24-25 | RESR | dropped |
//! | 26 | SCR | dropped |
//! | 27 | FLR (bits 4-7 read 0) | FLR |
//! | 28 | CSR | dropped ("not stored") |
//! | 29 | 0xFF (UNKNOWN) | CCR |
//! | 2A | 0xFF (UNKNOWN) | TMCR (only while CCR bit 5 is set) |
//! | 2B | 0xFF (UNKNOWN) | dropped |
//! | 3A-3D | 0x00 (test status, UNKNOWN) | dropped (test node) |
//!
//! Offsets 1E, 1F (Execute Enable Register, a RAM-chip register), 2C-39 (off-chip port 092F,
//! ROM port 0930) and 3E-FF (DUCE on the 81C65) are not CART registers and stay on the plain bus.
//!
//! # Time
//! FACT (HWREF §16-3.2.3, Table 16-4): the CART runs from its own 4.9152 MHz crystal; baud =
//! 2400 × 2^(CCR bits 0-1), so one bit is exactly 2048 >> n crystal cycles. The model keeps time
//! in crystal cycles derived from the CPU state count at the machine's rate
//! ([`crate::periph::Periph::states_per_second`], 5,000,000 by default): crystal = states ×
//! 4,915,200 / states per second, rounded down,
//! and an event at crystal cycle c happens at the first CPU state at or after it. Integer
//! arithmetic only, so two runs from the same state give the same result. The CPU sees the CART
//! at instruction granularity: a register access happens at the state count reached by the end
//! of the previous instruction, and an event falls due at the end of the instruction during
//! which its time passes.

use std::collections::VecDeque;

/// CART crystal. FACT (HWREF Table 16-1, §16-3.2.3): 4.9152 MHz ± 200 Hz.
pub const XTAL_HZ: u64 = 4_915_200;
/// Bit times per CART slot (idle, sync and IW slots alike). FACT (HWREF §16-3.1, Figure 16-3).
pub const SLOT_BITS: u64 = 24;
/// Bit times per UART character: start bit, 8 data bits, 2 stop bits. FACT (HWREF §16-4.1).
pub const UART_BITS: u64 = 11;
/// Number of information word registers. FACT (HWREF §16-3.2.7).
pub const IW_COUNT: usize = 15;
/// Bound on the host event queue; older events are dropped and counted.
pub const EVENT_LIMIT: usize = 65_536;

/// Crystal cycles reached by CPU state `states` at `sps` CPU states per second (rounded down).
pub fn xtal_at(states: u64, sps: u64) -> u64 {
    (states as u128 * XTAL_HZ as u128 / sps as u128) as u64
}

/// First CPU state at or after crystal cycle `xtal`, at `sps` CPU states per second.
pub fn states_at(xtal: u64, sps: u64) -> u64 {
    (xtal as u128 * sps as u128).div_ceil(XTAL_HZ as u128) as u64
}

/// Baud rate selected by CCR bits 0-1. FACT (HWREF Table 16-3, Table 16-4).
pub fn baud_of(ccr: u8) -> u32 {
    2400 << (ccr & 3)
}

/// Crystal cycles per bit at `baud` (2400, 4800, 9600 or 19200).
fn bit_xtal(baud: u32) -> u64 {
    XTAL_HZ / baud as u64
}

/// Something that happened on the wire, as the other end of the link (the host) sees it, or, for
/// the variants marked "model side", what the CART did with a slot. `at` is the CPU state count
/// at which it was complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireEvent {
    /// A UART character the CART sent (its last stop bit ended at `at`).
    EcuByte { at: u64, baud: u32, byte: u8 },
    /// The sync word (slot F) ended: the frame's IW slots start now. Seen on the wire.
    Sync { at: u64, baud: u32 },
    /// A word the CART sent in IW slot `slot`. `collided`: the host drove the same slot.
    EcuWord { at: u64, baud: u32, slot: u8, word: u16, collided: bool },
    /// Model side: the CART stored the host's word in IW `slot`.
    HostWord { at: u64, slot: u8, word: u16 },
    /// Model side: a receive slot with no start bit; the CART stored 0xFFFF in IW `slot`.
    Silent { at: u64, slot: u8 },
    /// Model side: the frame ended after `flr` IW slots; `tcr` is the transmit control word the
    /// frame used (as written; the CART now resets it to 0x8000).
    FrameEnd { at: u64, flr: u8, tcr: u16, baud: u32 },
    /// The CART sent something at a rate other than the host's: the host cannot decode it.
    Garbled { at: u64, baud: u32 },
    /// A host UART character the CART did not take.
    HostByteLost { at: u64, byte: u8, reason: LostReason },
}

impl WireEvent {
    pub fn at(&self) -> u64 {
        match *self {
            WireEvent::EcuByte { at, .. }
            | WireEvent::Sync { at, .. }
            | WireEvent::EcuWord { at, .. }
            | WireEvent::HostWord { at, .. }
            | WireEvent::Silent { at, .. }
            | WireEvent::FrameEnd { at, .. }
            | WireEvent::Garbled { at, .. }
            | WireEvent::HostByteLost { at, .. } => at,
        }
    }
}

/// Why a host UART character was not received.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostReason {
    /// The CART is in CART mode. UNKNOWN (model choice, ideal host): what a UART character sent
    /// into CART frames does on a module. HWREF Figure 16-12 receives any start bit seen in a
    /// receive slot (a late one with the RESR bit set), so such a character would land in an IW
    /// register as some word; the model does not decode it and drops it whole.
    CartMode,
    /// The host's baud differs from the CART's.
    Baud,
    /// Receive buffer and transceiver buffer were both full (CSR bit 5).
    Overrun,
    /// The CART is paused (CCR bit 6).
    Paused,
    /// A software reset aborted the character.
    Reset,
}

/// The host's end of the wire: its line rate, the UART characters it has queued, the words it has
/// armed for the current frame's receive slots, and what it has seen. Part of the CART so that a
/// machine snapshot carries the link state with it.
#[derive(Clone, Debug)]
pub struct HostPort {
    /// The host's line rate. Words and characters at another rate are lost or garbled.
    pub baud: u32,
    uart_out: VecDeque<u8>,
    /// Crystal time from which the host may start its next character.
    uart_free_at: u64,
    /// Words the host will drive in the coming receive slots of the current frame.
    slot_words: [Option<u16>; IW_COUNT],
    events: VecDeque<WireEvent>,
    /// Events dropped because the queue held [`EVENT_LIMIT`].
    pub dropped_events: u64,
}

impl HostPort {
    fn new() -> HostPort {
        HostPort {
            baud: 2400,
            uart_out: VecDeque::new(),
            uart_free_at: 0,
            slot_words: [None; IW_COUNT],
            events: VecDeque::new(),
            dropped_events: 0,
        }
    }
}

/// Counters for tests and tools.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CartStats {
    /// INT pulses output (each sets the 8061 external-interrupt pending bit).
    pub interrupts: u64,
    /// Frames completed in CART mode.
    pub frames: u64,
    /// CPU writes to the CCR.
    pub ccr_writes: u64,
    /// Last value the CPU wrote to the CCR.
    pub last_ccr: Option<u8>,
    /// CCR writes that changed the value written, as (CPU state, value); the first 256.
    pub ccr_changes: Vec<(u64, u8)>,
    /// Software resets (CCR bit 7).
    pub soft_resets: u64,
    /// Hardware resets (attach and every CPU reset).
    pub hard_resets: u64,
    /// Words sent in transmit slots.
    pub words_sent: u64,
    /// UART characters sent.
    pub bytes_sent: u64,
    /// CPU accesses to CART registers (reads and writes).
    pub cpu_accesses: u64,
}

/// The port's mode and, in CART mode, where the frame engine is. The mode is latched at a reset
/// (HWREF §16-4.2.2), so only [`Cart::reset_to`] moves between `Uart` and the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// UART mode: the frame engine does not run.
    Uart,
    /// Slot F, first half: 24 idle bits.
    Idle,
    /// Slot F, second half: the sync word 0x0000.
    Sync,
    /// Information word slot `n`, sent or received.
    Slot { n: u8, io: SlotIo },
    /// Paused (CCR bit 6); resumes at the given place when the bit is cleared.
    Paused(FramePos),
}

/// A place in the frame: where a phase starts, and where a paused frame engine resumes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FramePos {
    Idle,
    Sync,
    Slot(u8),
}

/// What an IW slot does, as the TCR bit of the slot chose at its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotIo {
    /// A transmit slot: the word taken from the IW register at the start of the slot.
    Tx { word: u16 },
    /// A receive slot.
    Rx(Rx),
}

/// A receive slot's word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rx {
    /// The start-bit window has not been sampled yet.
    Waiting,
    /// A start bit came in time: the host's word.
    Received(u16),
    /// No start bit (or one at another rate): the slot reads 0xFFFF.
    Silent,
}

#[derive(Clone, Debug)]
struct Frame {
    phase: Phase,
    /// Crystal time the current phase started.
    start: u64,
    /// Crystal cycles per bit, latched at the start of the phase.
    bit: u64,
}

#[derive(Clone, Debug, Default)]
struct Uart {
    /// CSR bit 1: transmit buffer empty.
    tbe: bool,
    /// CSR bit 0: receive buffer full.
    rbf: bool,
    /// CSR bit 5: receive overrun.
    overrun: bool,
    /// Received character waiting in the transceiver buffer while the receive buffer is full.
    hold: Option<u8>,
    /// Host character on the wire: (end, byte, why it will be lost; `None` = it is received).
    rx: Option<(u64, u8, Option<LostReason>)>,
    /// CART character on the wire: (end, byte).
    tx: Option<(u64, u8)>,
    /// The transmit buffer was loaded: earliest crystal time its character may start.
    tx_start_at: Option<u64>,
    /// Pause entered (CCR bit 6 seen at the end of a character).
    paused: bool,
}

/// The CART. See the module documentation.
#[derive(Clone, Debug)]
pub struct Cart {
    page: u16,
    /// Model the first production level of the 81C62 (design level EA): FLR bit 3 reads and acts
    /// as 1 (at least 8 IW slots per frame) unless the test mode is entered with TMCR bit 1 set.
    /// FACT (HWREF Table 16-10; Figure 16-6 note 3 for part N7500020FSC111, '88 model year).
    /// UNKNOWN which modules carry that level, so the default is `false` (later levels, where the
    /// FLR is fully programmable), which accepts every frame length the strategies write.
    pub flr_bit3_fixed: bool,
    iw: [u8; 2 * IW_COUNT],
    ccr: u8,
    flr: u8,
    tcr: u16,
    tvesr: u16,
    resr: u16,
    /// CSR bits 3-5 in CART mode (sync transmit error, IW transmit error, IW receive error).
    csr_err: u8,
    tmcr: u8,
    test_mode: bool,
    sc: u8,
    /// CPU state count at the last [`Cart::advance`].
    last_states: u64,
    /// The CPU's states per second, which converts between its states and this crystal's
    /// cycles: the machine's rate when attached, refreshed at every [`Cart::advance`].
    sps: u64,
    /// CPU state at which the next event falls due (0 = recompute).
    next_due: u64,
    int_request: bool,
    frame: Frame,
    uart: Uart,
    pub host: HostPort,
    pub stats: CartStats,
}

impl Cart {
    /// A CART on `page` (0x0900 for mask option "A", 0x0F00 for "D", 0x1200 for "C"), in its
    /// hardware-reset state at CPU state `states`.
    pub fn new(page: u16, states: u64, sps: u64) -> Cart {
        let mut c = Cart {
            page: page & 0xFF00,
            flr_bit3_fixed: false,
            iw: [0; 2 * IW_COUNT],
            ccr: 0,
            flr: 0x0F,
            tcr: 0x8000,
            tvesr: 0,
            resr: 0,
            csr_err: 0,
            tmcr: 0,
            test_mode: false,
            sc: 0,
            last_states: states,
            sps,
            next_due: 0,
            int_request: false,
            frame: Frame { phase: Phase::Uart, start: 0, bit: bit_xtal(2400) },
            uart: Uart::default(),
            host: HostPort::new(),
            stats: CartStats::default(),
        };
        c.host.uart_free_at = xtal_at(states, sps);
        c.hardware_reset();
        c
    }

    /// The page the CART answers on.
    pub fn page(&self) -> u16 {
        self.page
    }

    fn now(&self) -> u64 {
        xtal_at(self.last_states, self.sps)
    }

    /// Current baud rate (CCR bits 0-1).
    pub fn baud(&self) -> u32 {
        baud_of(self.ccr)
    }

    /// True in UART mode, false in CART mode (the mode latched at the last reset).
    pub fn uart_mode(&self) -> bool {
        self.frame.phase == Phase::Uart
    }

    /// The CCR as last written (bit 7 self-clears).
    pub fn ccr(&self) -> u8 {
        self.ccr
    }

    /// The information word register `n` (0-14).
    pub fn iw(&self, n: usize) -> u16 {
        self.iw[2 * n] as u16 | (self.iw[2 * n + 1] as u16) << 8
    }

    /// Frame length as the CART uses it.
    fn eff_flr(&self) -> u8 {
        let mut f = self.flr & 0x0F;
        if self.flr_bit3_fixed && !(self.test_mode && self.tmcr & 0x02 != 0) {
            f |= 0x08;
        }
        f
    }

    // ------------------------------------------------------------------------------- resets

    /// Hardware reset (the ENA pin pulsed low).
    ///
    /// FACT (HWREF Table 16-6, Table 16-9): CCR 0x00, FLR 0x0F, SC 0, TCR 0x8000, TVESR and
    /// RESR 0, CSR cleared, transmit and receive buffers empty; IW registers indeterminate.
    /// FACT (HWREF §16-3.3, Figure 16-10): after a hardware reset the port is in CART mode and
    /// frame operation is cyclic, starting with IW slot 0 (SC 0): a first frame of 15 receive
    /// slots, then idle + sync + 15 IW slots (17 slots) per frame, at 2400 baud with every IW slot
    /// a receive slot and the interrupt off (CCR bit 4 = 0).
    /// UNKNOWN: what the IW registers hold. Choice: they keep their contents (zero at attach),
    /// as the emulator's RAM there would. (A reset into UART mode clears nn01 and nn03; see
    /// [`Cart::soft_reset`].)
    /// UNKNOWN: how the module drives ENA, and so whether a CPU or watchdog reset resets the
    /// CART. Choice: [`crate::periph::Periph::reset`] (every CPU reset) resets it. Every handshake
    /// strategy writes the CCR with the reset bit at start-up, so for them it makes no difference;
    /// DC/LUX0 write CCR 0x10 without the reset bit and so rely on the hardware-reset state (CART
    /// mode, 2400 baud), which this choice gives them after a watchdog reset too.
    /// UNKNOWN: the ~100 ms oscillator start-up after power-up (HWREF §16-3.2.3) is not modelled.
    pub fn hardware_reset(&mut self) {
        self.stats.hard_resets += 1;
        self.reset_to(0x00);
        self.csr_err = 0;
    }

    /// Move the CART's clock to machine state `states` without running anything in between: the
    /// on edge after unpowered time ([`crate::power`]). Call it before the reset that follows.
    ///
    /// INFERENCE (the CART is on the companion chip, which shares the module's supply): while
    /// the module is unpowered the port runs no frames, sends nothing and hears nothing, so no
    /// event of the off time may fire, and a host character queued meanwhile can start no
    /// earlier than the on edge.
    pub fn rebase(&mut self, states: u64) {
        self.last_states = states;
        self.host.uart_free_at = self.host.uart_free_at.max(xtal_at(states, self.sps));
        self.next_due = 0;
    }

    /// Software reset, started by writing the CCR with bit 7 set.
    ///
    /// FACT (HWREF §16-3.2.13, Table 16-6): the written CCR value is kept; FLR 0x0F, SC 0, TCR
    /// 0x8000, TVESR and RESR 0; the UART/CART bit selects the mode (§16-4.2.2: UART mode only
    /// on a software reset with bit 3 set). FACT (Figure 16-10: the "CART MODE" path joins the
    /// frame loop after "SC <- 00", below the idle/sync box; §16-3.3: "Following a reset, CART
    /// operations become cyclic with the reception of data for time slots 0 thru E and the
    /// transmission of the frame's synchronization information"): in CART mode the port goes
    /// straight to IW slot 0 with no idle or sync slot, so the first frame is FLR (0x0F) slots;
    /// the end-of-frame interrupt comes at its end, and only then are the idle and sync words
    /// sent. FACT (§16-3.3.5, §16-4.3.3): with the pause bit in the reset command the port pauses
    /// straight after the reset. INFERENCE (the reset's entry point in Figure 16-10): it resumes
    /// with IW slot 0.
    /// UNKNOWN: the CSR after a software reset ("indeterminate"). Choice: error bits cleared.
    /// FACT (HWREF Figure 16-17, the box after "CCR <- 1XXX1XXX (UART MODE)": "UTB <- ^00, URB
    /// <- ^00, CSR b0 <- 0, CSR b1 <- 1, CSR b2 <- 1, CSR b4 <- 0, CSR b5 <- 0", with no GEN INT
    /// box after it; §16-4.2.4/§16-4.2.5: both buffers are "empty following a UART reset"): a
    /// reset into UART mode clears the transmit buffer (nn01) and the receive buffer (nn03) to
    /// 0x00 and sets transmit-empty without an INT pulse. INT comes only when CSR bit 0 or 1 is
    /// set later.
    fn soft_reset(&mut self, v: u8) {
        self.stats.soft_resets += 1;
        self.reset_to(v);
        self.csr_err = 0;
    }

    fn reset_to(&mut self, v: u8) {
        let now = self.now();
        self.ccr = v & 0x7F;
        self.flr = 0x0F;
        self.sc = 0;
        self.tcr = 0x8000;
        self.tvesr = 0;
        self.resr = 0;
        self.tmcr = 0;
        self.test_mode = false;
        if let Some((_, b, None)) = self.uart.rx {
            self.lose(now, b, LostReason::Reset);
        }
        self.uart = Uart { tbe: true, ..Uart::default() };
        self.host.slot_words = [None; IW_COUNT];
        // The mode bit, read only here (UART mode only on a reset with it set).
        if v & 0x08 != 0 {
            // FACT (HWREF Figure 16-17): UTB <- 00, URB <- 00.
            self.iw[1] = 0;
            self.iw[3] = 0;
            self.frame.phase = Phase::Uart;
            self.uart.paused = v & 0x40 != 0;
        } else if v & 0x40 != 0 {
            self.frame.phase = Phase::Paused(FramePos::Slot(0));
        } else {
            self.start_phase(FramePos::Slot(0), now);
        }
        self.next_due = 0;
    }

    // ------------------------------------------------------------------------------- CPU side

    /// The CART register at `addr`, if `addr` is one (offset within the page).
    #[inline]
    fn reg(&self, addr: u16) -> Option<u8> {
        if addr & 0xFF00 != self.page {
            return None;
        }
        let o = addr as u8;
        match o {
            0x00..=0x1D | 0x20..=0x2B | 0x3A..=0x3D => Some(o),
            _ => None,
        }
    }

    /// Read without side effects (debugger, disassembler). `None` if `addr` is not a CART
    /// register.
    pub fn peek(&self, addr: u16) -> Option<u8> {
        let o = self.reg(addr)?;
        Some(match o {
            0x00..=0x1D => self.iw[o as usize],
            0x20 => self.tcr as u8,
            // FACT (HWREF §16-3.2.6): TCR bit 15 "is not used and is permanently fixed at 1".
            0x21 => (self.tcr >> 8) as u8 | 0x80,
            0x22 => self.tvesr as u8,
            // FACT (HWREF §16-3.2.8, §16-3.2.9): bit 15 of TVESR and RESR is fixed at 0.
            0x23 => (self.tvesr >> 8) as u8 & 0x7F,
            0x24 => self.resr as u8,
            0x25 => (self.resr >> 8) as u8 & 0x7F,
            // FACT (HWREF §16-3.2.5): bits 0-3 = slot in progress, bits 4-7 read 0.
            0x26 => self.sc & 0x0F,
            // FACT (HWREF §16-3.2.4): bits 4-7 read 0.
            0x27 => self.eff_flr(),
            0x28 => self.csr(),
            // UNKNOWN (HWREF Table 16-2 note 1: "An unpredictable value will be read"). No strategy
            // examined reads these. Choice: 0xFF.
            0x29..=0x2B => 0xFF,
            // UNKNOWN: test status registers TSR0-2 and nn3D (supplier testing only). Choice: 0.
            _ => 0x00,
        })
    }

    /// The CART status register (nn28).
    ///
    /// CART mode, FACT (HWREF Table 16-5, Figure 16-9): bits 0-1 read 0; bit 2 is the mode (it
    /// "echos the state of the UART/CART Mode Select bit" and "is set when the port is in the UART
    /// mode, and it is cleared when the port is in the CART mode"; the model reads it from the
    /// mode latched at the last reset, see [`Cart::write_ccr`]);
    /// bit 3 sync transmit error, bit 4 IW transmit error (OR of TVESR), bit 5 IW receive error
    /// (OR of RESR); bit 6 echoes CCR bit 6; bit 7 test mode.
    /// UART mode, FACT (HWREF Table 16-8): bit 0 receive buffer full, bit 1 transmit buffer
    /// empty, bit 2 the mode (as in CART mode), bit 4 transmit verify error, bit 5 receive overrun, bit 6
    /// pause, bit 7 test mode. Bit 3 is "indeterminate"; the model reads it as 0 (UNKNOWN).
    /// The transmit verify error is never set: the host never drives the line while the CART
    /// transmits a character (see [`Cart::host_send_uart`]).
    pub fn csr(&self) -> u8 {
        let mut v = (self.uart_mode() as u8) << 2 | (self.ccr & 0x40);
        if self.test_mode {
            v |= 0x80;
        }
        if self.uart_mode() {
            v |= self.uart.rbf as u8 | (self.uart.tbe as u8) << 1 | (self.uart.overrun as u8) << 5;
        } else {
            v |= self.csr_err & 0x38;
        }
        v
    }

    /// CPU read. `None` if `addr` is not a CART register.
    ///
    /// FACT (HWREF §16-4.2.5, Table 16-8): in UART mode a read of the receive buffer (nn03)
    /// clears receive-full and overrun, and a character waiting in the transceiver buffer then
    /// moves in (setting receive-full again, with an interrupt).
    pub fn cpu_read(&mut self, addr: u16) -> Option<u8> {
        let v = self.peek(addr)?;
        self.stats.cpu_accesses += 1;
        if self.uart_mode() && addr as u8 == 0x03 {
            self.uart.rbf = false;
            self.uart.overrun = false;
            if let Some(b) = self.uart.hold.take() {
                self.iw[3] = b;
                self.uart.rbf = true;
                self.pulse_int();
            }
            self.next_due = 0;
        }
        Some(v)
    }

    /// CPU write. Returns false if `addr` is not a CART register (the bus then stores it).
    pub fn cpu_write(&mut self, addr: u16, v: u8) -> bool {
        let Some(o) = self.reg(addr) else { return false };
        self.stats.cpu_accesses += 1;
        match o {
            0x00..=0x1D => {
                self.iw[o as usize] = v;
                // FACT (HWREF §16-4.2.4, §16-4.3): nn01 is the UART transmit buffer. A load
                // clears transmit-empty; the port watches the line for two more bit times and,
                // if no start bit arrives, sends the character.
                if self.uart_mode() && o == 0x01 {
                    self.uart.tbe = false;
                    if self.uart.tx.is_none() && self.uart.tx_start_at.is_none() {
                        self.uart.tx_start_at = Some(self.now() + 2 * bit_xtal(self.baud()));
                    }
                    self.next_due = 0;
                }
            }
            // FACT (HWREF Figure 16-7 note 2): even address = bits 0-7, odd = bits 8-15.
            0x20 => self.tcr = self.tcr & 0xFF00 | v as u16,
            0x21 => self.tcr = self.tcr & 0x00FF | (v as u16) << 8,
            0x27 => self.flr = v & 0x0F,
            // FACT (HWREF Table 16-2 note 2): a write to the CSR address is not stored. A word
            // store to nn28 therefore sets only the CCR at nn29, from its high byte (research
            // §4: INFERENCE resting on HWREF Figure 16-7 note 2 and the 8-bit MBus, §16-5).
            0x28 => {}
            0x29 => self.write_ccr(v),
            // FACT (HWREF §16-8.1, §16-8.2): TMCR writes take effect only while CCR bit 5 is
            // set; entry code 0xA in bits 4-7 enters the test mode, any other code leaves it.
            // Of the low bits only bit 1 is modelled (first-level FLR override, Table 16-10).
            // UNKNOWN: bits 0 (76,800 baud), 2 (12-bit words) and 3 (test node write) are
            // stored but have no effect; no strategy examined sets them (X1L writes 0xA2).
            0x2A if self.ccr & 0x20 != 0 => {
                self.tmcr = v;
                self.test_mode = v >> 4 == 0x0A;
            }
            _ => {}
        }
        true
    }

    /// CCR write.
    ///
    /// FACT (HWREF Table 16-3): bits 0-1 baud, bit 2 unused, bit 3 UART (1) / CART (0), bit 4
    /// interrupt enable, bit 5 test-mode request, bit 6 pause, bit 7 software reset (self-clearing).
    /// FACT (Table 16-3 bit 3, §16-4.2.2, §16-4.3): UART mode is entered only by a software
    /// reset with bit 3 set ("The UART mode can be selected only on a software reset").
    /// UNKNOWN: what a bit-3 change without the reset bit does. HWREF says both "Any state change
    /// of this bit should be accompanied with a reset" (Table 16-3) and that the port performs as
    /// a UART "until the occurrence of either a hardware reset or a state change of the CCR bit 3"
    /// (§16-4.3), and does not say what the port does then. Choice: the mode stays as it is, and
    /// the CSR reports that mode (bit 2, and in UART mode bits 0-1). The only such write in the
    /// corpus, 0x40 from command 0x80 in X1L's UART branch (`40da`, `4108`), also turns the
    /// interrupt off and pauses the port, so the link stops either way.
    /// INFERENCE: a new baud takes effect at the next slot or character boundary.
    fn write_ccr(&mut self, v: u8) {
        self.stats.ccr_writes += 1;
        if self.stats.last_ccr != Some(v) && self.stats.ccr_changes.len() < 256 {
            self.stats.ccr_changes.push((self.last_states, v));
        }
        self.stats.last_ccr = Some(v);
        if v & 0x80 != 0 {
            self.soft_reset(v);
            return;
        }
        let was = self.ccr;
        self.ccr = v & 0x7F;
        if v & 0x20 == 0 {
            // FACT (HWREF Table 16-3 bit 5): clearing it disables the test mode and clears TMCR.
            self.test_mode = false;
            self.tmcr = 0;
        }
        if was & 0x40 != 0 && v & 0x40 == 0 {
            self.resume();
        }
        // FACT (HWREF §16-4.3.3: "The port does not enter the pause mode until it detects the end
        // of the data byte being transmitted or received"; Figure 16-17: the only PAUSE CHECK
        // follows END OF MODE, and the idle loop checks only for a start bit and a loaded
        // transmit buffer): in UART mode the pause bit takes effect at the end of the next
        // character, received or sent ([`Cart::uart_pause_check`]), not at once when the line is
        // idle. Only a reset with the pause bit pauses at once ([`Cart::soft_reset`]).
        self.next_due = 0;
    }

    fn resume(&mut self) {
        let now = self.now();
        if let Phase::Paused(at) = self.frame.phase {
            self.start_phase(at, now);
        }
        self.uart.paused = false;
    }

    // ------------------------------------------------------------------------------- host side

    /// The host queues UART characters. They go out back to back at the host's baud as soon as
    /// the line is free: never while the CART is sending a character (a half-duplex host waits
    /// for the end of the CART's stop bits) and never overlapping each other.
    pub fn host_send_uart(&mut self, bytes: &[u8]) {
        self.host.uart_out.extend(bytes.iter().copied());
        self.host.uart_free_at = self.host.uart_free_at.max(self.now());
        self.next_due = 0;
    }

    /// Host characters still queued (not yet started on the wire).
    pub fn host_uart_queued(&self) -> usize {
        self.host.uart_out.len()
    }

    /// True while a host character is on the wire or queued.
    pub fn host_uart_busy(&self) -> bool {
        !self.host.uart_out.is_empty() || self.uart.rx.is_some()
    }

    /// Set the host's line rate.
    pub fn host_set_baud(&mut self, baud: u32) {
        self.host.baud = baud;
        self.next_due = 0;
    }

    /// The host will drive `word` in IW slot `slot` of the current frame. Model choice (an ideal
    /// host, not hardware): the host either starts its word in slot bits 2-5, the window HWREF
    /// §16-3.3.2 calls proper, or does not drive the slot at all. A word armed by the end of bit
    /// 6 of the slot is sent on time; one armed later is not sent in that slot (the host missed
    /// it), so the slot is silent. Armed words are dropped at the end of the frame.
    pub fn host_arm(&mut self, slot: u8, word: u16) {
        if (slot as usize) < IW_COUNT {
            self.host.slot_words[slot as usize] = Some(word);
        }
    }

    /// Take every event the host has not yet seen.
    pub fn host_take_events(&mut self) -> Vec<WireEvent> {
        self.host.events.drain(..).collect()
    }

    /// True if events are waiting.
    pub fn host_has_events(&self) -> bool {
        !self.host.events.is_empty()
    }

    fn emit(&mut self, e: WireEvent) {
        if self.host.events.len() >= EVENT_LIMIT {
            self.host.events.pop_front();
            self.host.dropped_events += 1;
        }
        self.host.events.push_back(e);
    }

    fn lose(&mut self, xtal: u64, byte: u8, reason: LostReason) {
        self.emit(WireEvent::HostByteLost { at: states_at(xtal, self.sps), byte, reason });
    }

    // ------------------------------------------------------------------------------- time

    /// Bring the CART up to CPU state `states`, raising the external interrupt (8061 vector 4,
    /// pending bit 4) for every INT pulse.
    ///
    /// INFERENCE (research §2, §14.4): the CART INT pin drives the 8061 external interrupt;
    /// every strategy examined services the CART from vector 4 (0x2018) and from nothing else.
    /// UNKNOWN: whether the 8061 input is edge or level sensitive for a pulse of about 1 µs
    /// (HWREF §16-3.2.12: 4 to 5 crystal cycles). Choice: each pulse sets the pending bit once.
    #[inline]
    pub fn advance(&mut self, states: u64, sps: u64, int_pending: &mut u8) {
        self.last_states = states;
        self.sps = sps;
        if self.next_due != 0 && states < self.next_due && !self.int_request {
            return;
        }
        self.run_events(xtal_at(states, sps));
        if self.int_request {
            self.int_request = false;
            *int_pending |= 1 << crate::periph::irq::EXT_INT;
        }
        self.next_due = match self.next_event() {
            Some(t) => states_at(t, self.sps).max(1),
            None => u64::MAX,
        };
    }

    fn run_events(&mut self, until: u64) {
        // A bound on events per call keeps a bad state from hanging the machine.
        for _ in 0..100_000 {
            match self.next_event() {
                Some(t) if t <= until => self.fire(t),
                _ => return,
            }
        }
    }

    fn next_event(&self) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut take = |t: u64| best = Some(best.map_or(t, |b: u64| b.min(t)));
        let f = &self.frame;
        match f.phase {
            Phase::Uart | Phase::Paused(_) => {}
            Phase::Idle | Phase::Sync => take(f.start + SLOT_BITS * f.bit),
            // A receive slot samples its start-bit window first.
            Phase::Slot { io: SlotIo::Rx(Rx::Waiting), .. } => take(f.start + 6 * f.bit),
            Phase::Slot { .. } => take(f.start + SLOT_BITS * f.bit),
        }
        if let Some((end, _, _)) = self.uart.rx {
            take(end);
        }
        if let Some((end, _)) = self.uart.tx {
            take(end);
        }
        if let Some(t) = self.uart.tx_start_at {
            if !self.uart.paused {
                take(t);
            }
        }
        if !self.host.uart_out.is_empty() && self.uart.rx.is_none() && self.uart.tx.is_none() {
            take(self.host.uart_free_at);
        }
        best
    }

    fn pulse_int(&mut self) {
        if self.ccr & 0x10 != 0 {
            self.int_request = true;
            self.stats.interrupts += 1;
        }
    }

    /// Process every event due at crystal time `t`.
    fn fire(&mut self, t: u64) {
        // UART characters.
        if let Some((end, b, lost)) = self.uart.rx {
            if end <= t {
                self.uart.rx = None;
                match lost {
                    None => self.uart_received(b),
                    Some(r) => self.lose(end, b, r),
                }
                self.uart_pause_check();
            }
        }
        if let Some((end, b)) = self.uart.tx {
            if end <= t {
                self.uart.tx = None;
                self.stats.bytes_sent += 1;
                self.host.uart_free_at = self.host.uart_free_at.max(end);
                let at = states_at(end, self.sps);
                let baud = self.baud();
                if self.host.baud == baud {
                    self.emit(WireEvent::EcuByte { at, baud, byte: b });
                } else {
                    self.emit(WireEvent::Garbled { at, baud });
                }
                // FACT (HWREF §16-4.3.1): consecutive characters are two bit times apart.
                if !self.uart.tbe {
                    self.uart.tx_start_at = Some(end + 2 * bit_xtal(baud));
                }
                self.uart_pause_check();
            }
        }
        if let Some(at) = self.uart.tx_start_at {
            if at <= t && !self.uart.paused {
                if let Some((rx_end, _, _)) = self.uart.rx {
                    // FACT (HWREF §16-4.3.1): a start bit seen in the two-bit window holds the
                    // transmission until the incoming character is received.
                    self.uart.tx_start_at = Some(rx_end + 2 * bit_xtal(self.baud()));
                } else {
                    self.uart.tx_start_at = None;
                    // FACT (HWREF §16-4.2.4, §16-4.3.1): the buffer moves to the transceiver
                    // during the start bit and transmit-empty is set (with an interrupt).
                    let b = self.iw[1];
                    self.uart.tbe = true;
                    self.pulse_int();
                    self.uart.tx = Some((at + UART_BITS * bit_xtal(self.baud()), b));
                }
            }
        }
        if !self.host.uart_out.is_empty() && self.uart.rx.is_none() && self.uart.tx.is_none() && self.host.uart_free_at <= t {
            self.host_char_starts(self.host.uart_free_at);
        }
        // Frame engine.
        match self.frame.phase {
            Phase::Uart | Phase::Paused(_) => {}
            Phase::Idle => {
                let end = self.frame.start + SLOT_BITS * self.frame.bit;
                if end <= t {
                    if self.ccr & 0x40 != 0 {
                        self.frame.phase = Phase::Paused(FramePos::Sync);
                    } else {
                        self.start_phase(FramePos::Sync, end);
                    }
                }
            }
            Phase::Sync => {
                let end = self.frame.start + SLOT_BITS * self.frame.bit;
                if end <= t {
                    // FACT (HWREF §16-3.2.8-9, §16-3.3.4): status for a frame stays valid until
                    // the end of slot F of the next frame, when it is cleared.
                    self.tvesr = 0;
                    self.resr = 0;
                    self.csr_err = 0;
                    let baud = baud_of_bit(self.frame.bit);
                    let at = states_at(end, self.sps);
                    if self.host.baud == baud {
                        self.emit(WireEvent::Sync { at, baud });
                    } else {
                        self.emit(WireEvent::Garbled { at, baud });
                    }
                    self.sc = 0;
                    if self.ccr & 0x40 != 0 {
                        self.frame.phase = Phase::Paused(FramePos::Slot(0));
                    } else {
                        self.next_slot(end);
                    }
                }
            }
            Phase::Slot { n, .. } => self.slot_event(n, t),
        }
    }

    fn host_char_starts(&mut self, start: u64) {
        let b = self.host.uart_out.pop_front().expect("queued");
        let end = start + UART_BITS * bit_xtal(self.host.baud);
        self.host.uart_free_at = end;
        let reason = if !self.uart_mode() {
            Some(LostReason::CartMode)
        } else if self.uart.paused {
            Some(LostReason::Paused)
        } else if self.host.baud != self.baud() {
            Some(LostReason::Baud)
        } else if self.uart.rbf && self.uart.hold.is_some() {
            // FACT (HWREF §16-4.3.2, Table 16-8): both buffers full when a start bit arrives:
            // the character is lost and the overrun bit is set.
            self.uart.overrun = true;
            Some(LostReason::Overrun)
        } else {
            None
        };
        self.uart.rx = Some((end, b, reason));
    }

    /// FACT (HWREF §16-4.3.2): after the last stop bit the character goes to the receive buffer
    /// (receive-full, interrupt) or, if that is full, waits in the transceiver buffer.
    fn uart_received(&mut self, b: u8) {
        if self.uart.rbf {
            self.uart.hold = Some(b);
        } else {
            self.iw[3] = b;
            self.uart.rbf = true;
            self.pulse_int();
        }
    }

    /// FACT (HWREF §16-4.3, §16-4.3.3): the pause bit is checked at the end of each character.
    fn uart_pause_check(&mut self) {
        if self.ccr & 0x40 != 0 {
            self.uart.paused = true;
        }
    }

    /// Start the frame engine at `pos` at crystal time `at`.
    fn start_phase(&mut self, pos: FramePos, at: u64) {
        let phase = match pos {
            FramePos::Idle => Phase::Idle,
            FramePos::Sync => Phase::Sync,
            FramePos::Slot(n) => {
                self.sc = n;
                // FACT (HWREF §16-3.3, §16-3.3.1): the TCR bit pointed to by the slot counter makes
                // the slot a transmit slot; the IW register is copied to the transceiver in the
                // second bit-cycle clock of the dead bit (here: at the start of the slot).
                let io = if self.tcr >> n & 1 != 0 { SlotIo::Tx { word: self.iw(n as usize) } } else { SlotIo::Rx(Rx::Waiting) };
                Phase::Slot { n, io }
            }
        };
        // INFERENCE: the baud is latched for the whole slot.
        self.frame = Frame { phase, start: at, bit: bit_xtal(baud_of(self.ccr)) };
    }

    /// Start slot `sc` at crystal time `at`, or end the frame.
    ///
    /// FACT (HWREF §16-3.2.5, §16-3.3): the slot counter is compared with the FLR; equal means
    /// the end of the frame (FLR 0: idle and sync only).
    /// UNKNOWN: an FLR written below the slot already reached never matches. Choice: the frame
    /// ends after slot E (the counter cannot address more than 15 IW registers).
    fn next_slot(&mut self, at: u64) {
        if self.frame_complete() {
            self.end_frame(at);
        } else {
            self.start_phase(FramePos::Slot(self.sc), at);
        }
    }

    /// The slot counter has reached the end of the frame.
    fn frame_complete(&self) -> bool {
        self.sc == self.eff_flr() || self.sc as usize >= IW_COUNT
    }

    fn slot_event(&mut self, s: u8, t: u64) {
        let bit = self.frame.bit;
        let start = self.frame.start;
        if let Phase::Slot { io: SlotIo::Rx(Rx::Waiting), .. } = self.frame.phase {
            let sample = start + 6 * bit;
            if sample > t {
                return;
            }
            // FACT (HWREF §16-3.3.2, Figure 16-12): a start bit in slot bits 2-5 is a proper
            // reception; a start bit later in the slot is still received but sets the RESR bit and
            // CSR bit 5; only a slot with no start bit by its end sets them and loads 0xFFFF.
            // Model choice (see [`Cart::host_arm`]): the host starts its word in the proper window
            // or not at all, so a slot with no word armed by the end of bit 6 gets no start bit and
            // is silent; late start bits are not modelled. A host at another baud is taken as
            // sending no valid start bit (UNKNOWN: what the CART would make of it; choice: the
            // same as silence).
            let w = self.host.slot_words[s as usize].take();
            let rx = match w {
                Some(w) if self.host.baud == baud_of_bit(bit) => Rx::Received(w),
                _ => {
                    self.resr |= 1 << s;
                    self.csr_err |= 0x20;
                    Rx::Silent
                }
            };
            self.frame.phase = Phase::Slot { n: s, io: SlotIo::Rx(rx) };
        }
        let end = start + SLOT_BITS * bit;
        if end > t {
            return;
        }
        let at = states_at(end, self.sps);
        let Phase::Slot { io, .. } = self.frame.phase else { unreachable!("slot_event runs in a slot") };
        if let SlotIo::Tx { word } = io {
            // INFERENCE: a host word armed for a transmit slot collides with the CART's word. The
            // CART's transmit verify then fails (HWREF §16-3.3.1: TVESR bit, CSR bit 4).
            // UNKNOWN: what the wire carries then. Choice: the host sees the CART's word, flagged.
            let collided = self.host.slot_words[s as usize].take().is_some();
            if collided {
                self.tvesr |= 1 << s;
                self.csr_err |= 0x10;
            }
            let baud = baud_of_bit(bit);
            self.stats.words_sent += 1;
            if self.host.baud == baud {
                self.emit(WireEvent::EcuWord { at, baud, slot: s, word, collided });
            } else {
                self.emit(WireEvent::Garbled { at, baud });
            }
        } else {
            // FACT (HWREF §16-3.3.2): the received word goes to the IW register at the end of the
            // slot.
            let w = if let SlotIo::Rx(Rx::Received(w)) = io { Some(w) } else { None };
            let v = w.unwrap_or(0xFFFF);
            self.iw[2 * s as usize] = v as u8;
            self.iw[2 * s as usize + 1] = (v >> 8) as u8;
            self.emit(match w {
                Some(word) => WireEvent::HostWord { at, slot: s, word },
                None => WireEvent::Silent { at, slot: s },
            });
        }
        self.sc = s + 1;
        // FACT (HWREF §16-3.3): the pause bit is checked after each IW slot. FACT (§16-3.3.5):
        // when the slot was the last of the frame the port pauses only "after an end-of-frame
        // interrupt has been generated", so the end-of-frame steps run first ([`Cart::end_frame`]
        // then pauses before the idle slot).
        if self.ccr & 0x40 != 0 && !self.frame_complete() {
            self.frame.phase = Phase::Paused(FramePos::Slot(self.sc));
        } else {
            self.next_slot(end);
        }
    }

    /// FACT (HWREF §16-3.2.5, §16-3.2.6, §16-3.3, Figure 16-10): at the end of a frame the slot
    /// counter goes to 0x0F, the TCR resets to 0x8000 and, with CCR bit 4 set, INT is pulsed;
    /// the next frame starts with its idle slot. (HWREF §16-3.2.12 places the pulse "at the
    /// beginning of a CART frame during the processing of slot F": the same instant.)
    fn end_frame(&mut self, at: u64) {
        let flr = self.sc;
        let tcr = self.tcr;
        let baud = baud_of_bit(self.frame.bit);
        self.emit(WireEvent::FrameEnd { at: states_at(at, self.sps), flr, tcr, baud });
        self.stats.frames += 1;
        self.sc = 0x0F;
        self.tcr = 0x8000;
        self.host.slot_words = [None; IW_COUNT];
        self.pulse_int();
        if self.ccr & 0x40 != 0 {
            self.frame.phase = Phase::Paused(FramePos::Idle);
        } else {
            self.start_phase(FramePos::Idle, at);
        }
    }

    /// The TCR word as the CPU last wrote it (bit 15 as written; it reads as 1).
    pub fn tcr_written(&self) -> u16 {
        self.tcr
    }

    /// The FLR as the CART uses it.
    pub fn flr(&self) -> u8 {
        self.eff_flr()
    }
}

fn baud_of_bit(bit: u64) -> u32 {
    (XTAL_HZ / bit) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::periph::DEFAULT_STATES_PER_SECOND;

    const PAGE: u16 = 0x0900;

    /// Advance a bare CART to `states`, returning the pending bits it raised.
    fn run(c: &mut Cart, states: u64) -> u8 {
        let mut p = 0;
        let mut s = c.last_states;
        while s < states {
            s = (s + 7).min(states);
            c.advance(s, DEFAULT_STATES_PER_SECOND, &mut p);
        }
        p
    }

    fn ms(x: f64) -> u64 {
        (x * DEFAULT_STATES_PER_SECOND as f64 / 1000.0) as u64
    }

    #[test]
    fn time_base_is_exact_crystal_cycles() {
        // One second of CPU states is exactly one second of crystal.
        assert_eq!(xtal_at(DEFAULT_STATES_PER_SECOND, DEFAULT_STATES_PER_SECOND), XTAL_HZ);
        assert_eq!(states_at(XTAL_HZ, DEFAULT_STATES_PER_SECOND), DEFAULT_STATES_PER_SECOND);
        // A 2400-baud bit is 2048 crystal cycles; 24 of them is a 10 ms slot (HWREF Table 16-4).
        assert_eq!(bit_xtal(2400), 2048);
        assert_eq!(states_at(SLOT_BITS * bit_xtal(2400), DEFAULT_STATES_PER_SECOND), 50_000);
        assert_eq!(states_at(SLOT_BITS * bit_xtal(19200), DEFAULT_STATES_PER_SECOND), 6_250);
    }

    #[test]
    fn hardware_reset_frame_is_15_slots_then_17_slot_frames_without_interrupts() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        assert!(!c.uart_mode());
        assert_eq!(c.peek(0x0927), Some(0x0F));
        assert_eq!(c.peek(0x0921), Some(0x80));
        // HWREF Figure 16-10: the reset goes straight to IW slot 0 (SC 0), no idle or sync slot.
        assert_eq!(c.peek(0x0926), Some(0x00));
        let p = run(&mut c, ms(149.9));
        assert_eq!(c.stats.frames, 0);
        let p = p | run(&mut c, ms(150.1));
        assert_eq!(c.stats.frames, 1, "first frame: 15 receive slots x 10 ms at 2400 baud");
        assert_eq!(c.peek(0x0926), Some(0x0F), "SC 0x0F between frames");
        // Every IW slot was a silent receive slot: 0xFFFF and its RESR bit.
        assert_eq!(c.iw(0), 0xFFFF);
        assert_eq!(c.iw(14), 0xFFFF);
        assert_eq!(c.peek(0x0924), Some(0xFF));
        assert_eq!(c.peek(0x0925), Some(0x7F));
        assert_eq!(c.csr() & 0x20, 0x20);
        // Then idle + sync + 15 IW slots = 170 ms per frame.
        let p = p | run(&mut c, ms(319.9));
        assert_eq!(c.stats.frames, 1);
        let p = p | run(&mut c, ms(320.1));
        assert_eq!(c.stats.frames, 2);
        assert_eq!(p, 0, "CCR bit 4 clear: no INT");
        assert_eq!(c.stats.interrupts, 0);
    }

    #[test]
    fn word_store_to_csr_sets_the_ccr_from_the_high_byte() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        // stw 0x9898,[0928]: low byte to 0928 (dropped), high byte to 0929.
        assert!(c.cpu_write(0x0928, 0x11));
        assert_eq!(c.stats.ccr_writes, 0);
        assert!(c.cpu_write(0x0929, 0x98));
        assert!(c.uart_mode());
        assert_eq!(c.baud(), 2400);
        assert_eq!(c.csr(), 0x06, "UART, transmit empty");
        // Not CART registers: EER, off-chip port, ROM port, DUCE.
        for a in [0x091E, 0x091F, 0x092C, 0x092F, 0x0930, 0x0939, 0x0940, 0x0A28] {
            assert!(!c.cpu_write(a, 1), "{a:04x}");
            assert_eq!(c.peek(a), None, "{a:04x}");
        }
    }

    #[test]
    fn ccr_without_reset_does_not_change_mode_or_restart() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x93); // reset, CART, interrupt, 19200
        run(&mut c, ms(5.0));
        let frames = c.stats.frames;
        let start = c.frame.start;
        c.cpu_write(0x0929, 0x1B); // UART bit without reset, same baud
        assert!(!c.uart_mode());
        assert_eq!(c.frame.start, start, "no restart");
        run(&mut c, ms(40.0));
        assert!(c.stats.frames > frames);
    }

    #[test]
    fn csr_reports_the_latched_mode_after_a_bit_3_change_without_reset() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x98); // reset into UART mode, INT on, 2400
        assert_eq!(c.csr(), 0x06, "UART, transmit empty");
        // X1L command 80 in the UART branch: CCR 0x40 (pause, interrupt off, bit 3 clear).
        c.cpu_write(0x0929, 0x40);
        assert!(c.uart_mode());
        assert_eq!(c.csr(), 0x46, "still UART: bit 2 set with transmit-empty, pause echoed");
        // CART mode with bit 3 written without the reset: bit 2 stays 0 and bits 0-1 read 0.
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x93);
        c.cpu_write(0x0929, 0x1B);
        assert!(!c.uart_mode());
        assert_eq!(c.csr() & 0x07, 0);
    }

    #[test]
    fn pause_set_in_the_last_slot_pauses_after_the_end_of_frame_interrupt() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x93); // reset, CART, INT on, 19200
        assert_eq!(run(&mut c, ms(18.8)), 1 << 4);
        // Frame 2: idle 18.75-20, sync 20-21.25, IW0 21.25-22.5, IW1 22.5-23.75 (the last).
        c.cpu_write(0x0927, 2);
        c.cpu_write(0x0920, 0x01);
        c.cpu_write(0x0921, 0x00);
        run(&mut c, ms(23.0));
        assert_eq!(c.peek(0x0926), Some(0x01), "in IW1");
        c.cpu_write(0x0929, 0x53); // pause + INT + 19200, no reset
        let p = run(&mut c, ms(23.9));
        // HWREF §16-3.3.5: the port pauses "after an end-of-frame interrupt has been generated".
        assert_eq!(p, 1 << 4, "end-of-frame INT before the pause");
        assert_eq!(c.stats.frames, 2);
        assert_eq!(c.tcr_written(), 0x8000);
        assert_eq!(c.peek(0x0926), Some(0x0F));
        assert_eq!(run(&mut c, ms(60.0)), 0, "paused");
        assert_eq!(c.stats.frames, 2);
        // Clearing the bit resumes with the idle slot; the FLR stays 2: idle + sync + 2 IW slots
        // = 4 x 1.25 ms.
        c.cpu_write(0x0929, 0x13);
        assert_eq!(run(&mut c, ms(64.9)), 0);
        assert_eq!(run(&mut c, ms(65.1)), 1 << 4);
        assert_eq!(c.stats.frames, 3);
    }

    #[test]
    fn cart_frame_timing_interrupt_and_tcr_reset() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x93); // software reset: CART mode, INT on, 19200
        // First frame after the reset: 15 IW slots (no idle or sync) = 15 x 1.25 ms, then INT.
        assert_eq!(c.peek(0x0926), Some(0x00), "SC 0 straight after the reset");
        let p = run(&mut c, ms(18.7));
        assert_eq!((p, c.stats.frames), (0, 0));
        let p = run(&mut c, ms(18.8));
        assert_eq!(p, 1 << 4, "INT at the end of the first frame");
        assert_eq!(c.stats.frames, 1);
        // The handler sets up a 2-slot frame: IW0 transmit, IW1 receive.
        c.cpu_write(0x0927, 2);
        c.cpu_write(0x0920, 0x01);
        c.cpu_write(0x0921, 0x00);
        c.cpu_write(0x0900, 0x00);
        c.cpu_write(0x0901, 0xA0);
        c.host_take_events();
        let p = run(&mut c, ms(18.75 + 5.0) + 1);
        assert_eq!(p, 1 << 4);
        assert_eq!(c.stats.frames, 2, "(2 + 2) x 1.25 ms");
        let ev = c.host_take_events();
        // The host listens at 2400: everything at 19200 is garbled.
        assert!(ev.iter().any(|e| matches!(e, WireEvent::Garbled { baud: 19200, .. })));
        // TCR reset at the end of the frame; IW1 was silent.
        assert_eq!(c.tcr_written(), 0x8000);
        assert_eq!(c.iw(1), 0xFFFF);
        assert_eq!(c.peek(0x0924), Some(0x02));
        assert_eq!(c.peek(0x0922), Some(0x00));
    }

    #[test]
    fn host_words_land_in_receive_slots_and_ecu_words_reach_the_host() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.host_set_baud(19200);
        c.cpu_write(0x0929, 0x93);
        run(&mut c, ms(18.8));
        c.host_take_events();
        c.cpu_write(0x0927, 2);
        c.cpu_write(0x0920, 0x01);
        c.cpu_write(0x0900, 0x00);
        c.cpu_write(0x0901, 0xA0);
        // Wait for IW0, then answer in slot 1 of the same frame.
        let mut answered = false;
        let end = ms(18.75 + 5.0) + 1;
        let mut s = c.last_states;
        let mut p = 0;
        let mut seen = Vec::new();
        while s < end {
            s += 50;
            c.advance(s, DEFAULT_STATES_PER_SECOND, &mut p);
            for e in c.host_take_events() {
                if let WireEvent::EcuWord { slot: 0, word, .. } = e {
                    assert_eq!(word, 0xA000);
                    c.host_arm(1, 0xB001);
                    answered = true;
                }
                seen.push(e);
            }
        }
        assert!(answered);
        assert_eq!(c.iw(1), 0xB001);
        assert!(seen.iter().any(|e| matches!(e, WireEvent::Sync { baud: 19200, .. })));
        assert!(seen.iter().any(|e| matches!(e, WireEvent::HostWord { slot: 1, word: 0xB001, .. })));
        assert_eq!(c.peek(0x0924), Some(0), "no receive error");
    }

    #[test]
    fn uart_receive_full_hold_and_overrun() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x98); // UART, INT on, 2400
        c.host_send_uart(&[0x11, 0x22, 0x33, 0x44]);
        // One character: 11 bits at 2400 = 4.583 ms.
        let p = run(&mut c, ms(4.6));
        assert_eq!(p, 1 << 4);
        assert_eq!(c.csr() & 0x01, 0x01);
        assert_eq!(c.peek(0x0903), Some(0x11));
        // Nobody reads: the second waits in the transceiver buffer, the third overruns.
        run(&mut c, ms(14.0));
        assert_eq!(c.csr() & 0x21, 0x21, "receive full + overrun");
        let lost: Vec<_> = c
            .host_take_events()
            .into_iter()
            .filter_map(|e| match e {
                WireEvent::HostByteLost { byte, reason, .. } => Some((byte, reason)),
                _ => None,
            })
            .collect();
        assert_eq!(lost, vec![(0x33, LostReason::Overrun)]);
        // Reading the buffer clears full and overrun, then the held character moves in.
        assert_eq!(c.cpu_read(0x0903), Some(0x11));
        assert_eq!(c.peek(0x0903), Some(0x22));
        assert_eq!(c.csr() & 0x21, 0x01);
        let p = run(&mut c, ms(14.1));
        assert_eq!(p & 0x10, 0x10, "INT for the held character");
    }

    #[test]
    fn uart_transmit_two_bit_wait_and_empty_interrupt() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x98);
        c.cpu_write(0x0901, 0x01);
        assert_eq!(c.csr() & 0x02, 0, "transmit buffer full");
        // Two bit times later (0.833 ms) the character starts: buffer empty, INT.
        let p = run(&mut c, ms(0.8));
        assert_eq!(p, 0);
        let p = run(&mut c, ms(0.9));
        assert_eq!(p, 1 << 4);
        assert_eq!(c.csr() & 0x02, 0x02);
        // 2 + 11 bits = 5.42 ms after the write the host has it.
        run(&mut c, ms(5.5));
        let ev = c.host_take_events();
        assert!(matches!(ev[..], [WireEvent::EcuByte { byte: 0x01, baud: 2400, .. }]), "{ev:?}");
    }

    #[test]
    fn pause_stops_frames_and_clearing_it_resumes() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x93);
        run(&mut c, ms(18.8));
        c.cpu_write(0x0929, 0x40); // command 0x80: pause, interrupt off
        let frames = c.stats.frames;
        run(&mut c, ms(100.0));
        assert!(c.stats.frames <= frames + 1);
        let f = c.stats.frames;
        run(&mut c, ms(200.0));
        assert_eq!(c.stats.frames, f, "paused");
        c.cpu_write(0x0929, 0x13);
        run(&mut c, ms(300.0));
        assert!(c.stats.frames > f);
    }

    #[test]
    fn first_level_81c62_minimum_of_eight_slots_and_tmcr_override() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.flr_bit3_fixed = true;
        c.cpu_write(0x0927, 2);
        assert_eq!(c.peek(0x0927), Some(0x0A));
        // TMCR ignored without CCR bit 5.
        c.cpu_write(0x092A, 0xA2);
        assert_eq!(c.peek(0x0927), Some(0x0A));
        // X1L: CCR 0x33 then TMCR 0xA2.
        c.cpu_write(0x0929, 0x33);
        c.cpu_write(0x092A, 0xA2);
        assert_eq!(c.peek(0x0927), Some(0x02));
        assert_eq!(c.csr() & 0x80, 0x80);
        c.cpu_write(0x0929, 0x13);
        assert_eq!(c.peek(0x0927), Some(0x0A), "clearing CCR bit 5 leaves the test mode");
    }

    /// HWREF Figure 16-17: the pause check comes only after a character (END OF MODE), so a pause
    /// requested while the UART is idle lets the next character in and pauses after it.
    #[test]
    fn uart_pause_requested_while_idle_takes_effect_after_the_next_character() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0929, 0x98); // reset into UART mode, INT on, 2400
        // X1L command 80 in its UART branch: CCR 0x40 (pause, INT off), no reset, line idle.
        c.cpu_write(0x0929, 0x40);
        let ints = c.stats.interrupts;
        c.host_send_uart(&[0x55, 0x66]);
        run(&mut c, ms(12.0));
        assert_eq!(c.peek(0x0903), Some(0x55), "the first character is received");
        assert_eq!(c.csr() & 0x01, 0x01, "receive-full set");
        assert_eq!(c.stats.interrupts, ints, "INT off: no pulse");
        let lost: Vec<_> = c
            .host_take_events()
            .into_iter()
            .filter_map(|e| match e {
                WireEvent::HostByteLost { byte, reason, .. } => Some((byte, reason)),
                _ => None,
            })
            .collect();
        assert_eq!(lost, vec![(0x66, LostReason::Paused)], "paused after the first character");
    }

    /// HWREF Figure 16-17: the reset into UART mode sets UTB and URB to 0x00 and transmit-empty,
    /// with no INT pulse.
    #[test]
    fn reset_into_uart_mode_clears_both_buffers_without_an_interrupt() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0901, 0x12);
        c.cpu_write(0x0903, 0x34);
        c.cpu_write(0x0929, 0x98); // reset into UART mode, INT on, 2400
        assert_eq!((c.peek(0x0901), c.peek(0x0903)), (Some(0x00), Some(0x00)));
        assert_eq!(c.csr(), 0x06, "UART, transmit empty");
        assert_eq!(run(&mut c, ms(10.0)), 0, "no INT");
        assert_eq!(c.stats.interrupts, 0);
        // A reset into CART mode leaves the IW registers alone (UNKNOWN; the model's choice).
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.cpu_write(0x0903, 0x34);
        c.cpu_write(0x0929, 0x93);
        assert_eq!(c.peek(0x0903), Some(0x34));
    }

    /// A host word sent at another rate than the CART's slots counts as no start bit: the slot
    /// is silent (0xFFFF, the RESR bit and CSR bit 5). At the same rate the word lands.
    #[test]
    fn a_host_word_at_another_baud_is_a_silent_slot() {
        for (host, want) in [(2400, None), (9600, None), (19200, Some(0xB001u16))] {
            let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
            c.host_set_baud(host);
            c.cpu_write(0x0929, 0x93); // reset, CART, INT on, 19200
            run(&mut c, ms(18.8));
            // Frame 2: idle 18.75-20, sync 20-21.25, IW0 (transmit) 21.25-22.5, IW1 (receive)
            // 22.5-23.75, the last; the next sync slot ends at 26.25 and clears the errors.
            c.cpu_write(0x0927, 2);
            c.cpu_write(0x0920, 0x01);
            c.cpu_write(0x0921, 0x00);
            c.host_arm(1, 0xB001);
            run(&mut c, ms(24.0));
            assert_eq!(c.stats.frames, 2);
            match want {
                Some(w) => {
                    assert_eq!(c.iw(1), w, "host at {host}");
                    assert_eq!(c.peek(0x0924), Some(0x00), "host at {host}");
                    assert_eq!(c.csr() & 0x20, 0, "host at {host}");
                }
                None => {
                    assert_eq!(c.iw(1), 0xFFFF, "host at {host}");
                    assert_eq!(c.peek(0x0924), Some(0x02), "host at {host}: RESR bit 1");
                    assert_eq!(c.csr() & 0x20, 0x20, "host at {host}: CSR bit 5");
                }
            }
        }
    }

    #[test]
    fn a_clone_mid_frame_runs_on_identically() {
        let mut c = Cart::new(PAGE, 0, DEFAULT_STATES_PER_SECOND);
        c.host_set_baud(19200);
        c.cpu_write(0x0929, 0x93);
        run(&mut c, ms(18.8));
        c.cpu_write(0x0927, 5);
        c.cpu_write(0x0920, 0x05);
        c.cpu_write(0x0904, 0x34);
        run(&mut c, ms(22.0));
        c.host_arm(1, 0x1234);
        let mut d = c.clone();
        let pc = run(&mut c, ms(60.0));
        let pd = run(&mut d, ms(60.0));
        assert_eq!(pc, pd);
        assert_eq!(c.host_take_events(), d.host_take_events());
        assert_eq!(c.iw, d.iw);
        assert_eq!(c.stats, d.stats);
    }
}
