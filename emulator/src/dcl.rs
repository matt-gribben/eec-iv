//! The host end of the DCL link: what a scan tool on the other end of the CART's wire does.
//!
//! Three layers, each usable on its own:
//! - **Words and messages**: the HWREF §16-7 parity nibble, the UART messages (Echo Module ID,
//!   Go CART), command tokens.
//! - **[`DclHost`]**: a `Clone` state machine serviced after each CPU step (or each batch of
//!   steps) with [`DclHost::service`]. It records UART characters and CART frames as the host sees
//!   them, follows the frame numbers, and arms the host's words in the right slot of the right
//!   frame from a queue of block plans. A test, the session (later) or a bridge to a real adapter
//!   can drive it; nothing in it owns the CPU loop.
//! - **[`Dcl`]**: a blocking client over a `&mut Cpu` for tests and tools: `echo_module_id`,
//!   `go_cart`, `command`, `read_faults`, `read_pid_map`, `read_pid_values`, `trigger_self_test`.
//!
//! Protocol sources ("research" = `research/06-diagnostics/dcl-research/cart-register-map.md`;
//! "notes" = `research/06-diagnostics/technical-notes.md` §14, `tables.md` §13-17). Labels:
//! **FACT** = read from strategy code, a run log or Ford's HWREF; **INFERENCE** = reasoned;
//! **UNKNOWN** = not settled.
//!
//! The protocol as the strategies implement it (FACT from X1L and CBAZA ZA0 code, research §5-§8):
//! - UART phase at 2400 baud: at least five 0x00 bytes, then address (0x01), command, three
//!   parameters, and the XOR of those five. 0x82 (Echo Module ID) is answered with one byte,
//!   0x01; 0x04 (Go CART) resets the CART into CART mode at 19200 (81C62 group) or 9600 (81C65
//!   group).
//! - CART phase: frames are grouped in blocks of 16 (frame numbers 0-F, carried in IW0). The host
//!   sends four words in IW1 of frames 0-3 of a block: `01 B0` (0x001), `FF 5F` (0xFFF, without
//!   which no data slots are sent), the command token (command byte, length nibble) and a
//!   parameter. The strategy latches them at the end of the block and runs the command during
//!   the next block. IW1 of frames 4-B carries status bytes; IW2 onwards carry data.

use crate::cart::{Cart, WireEvent};
use crate::cpu::Cpu;
use crate::periph::STATES_PER_SECOND;
use std::collections::VecDeque;
use std::fmt;

// ------------------------------------------------------------------------------------------
// Words

/// A 16-bit CART word carrying the 12-bit `value` with the parity nibble in bits 12-15.
/// FACT (HWREF §16-7, Figure 16-19): N3 = 0xA ⊕ N0 ⊕ N1 ⊕ N2.
pub fn with_parity(value: u16) -> u16 {
    let v = value & 0x0FFF;
    let p = 0xA ^ (v & 0xF) ^ (v >> 4 & 0xF) ^ (v >> 8 & 0xF);
    v | p << 12
}

/// The word for low byte `lo` and high-byte nibble `nib` (the layout of command tokens and map
/// words: `vp(0x21, 6)` = `21 F6` on the wire).
pub fn vp(lo: u8, nib: u8) -> u16 {
    with_parity(lo as u16 | ((nib & 0xF) as u16) << 8)
}

/// FACT (HWREF §16-7): a word is valid when its four nibbles XOR to 0xA.
pub fn parity_ok(w: u16) -> bool {
    (w & 0xF) ^ (w >> 4 & 0xF) ^ (w >> 8 & 0xF) ^ (w >> 12 & 0xF) == 0xA
}

/// The 12 data bits of a word.
pub fn value12(w: u16) -> u16 {
    w & 0x0FFF
}

/// A word as it appears on the wire, low byte first ("21 F6").
pub fn wire_text(w: u16) -> String {
    format!("{:02X} {:02X}", w & 0xFF, w >> 8)
}

// ------------------------------------------------------------------------------------------
// UART messages

/// A UART-phase message: five 0x00 bytes, address, command, three parameters, XOR check.
/// FACT (X1L `406b-4108`, ZA0 `57e9-58a1`; research §5).
pub fn uart_message(addr: u8, cmd: u8, p: [u8; 3]) -> [u8; 11] {
    let x = addr ^ cmd ^ p[0] ^ p[1] ^ p[2];
    [0, 0, 0, 0, 0, addr, cmd, p[0], p[1], p[2], x]
}

/// Echo Module ID: `00 00 00 00 00 01 82 00 00 00 83` (notes §14.3; the strategies answer 0x01).
pub const ECHO_MODULE_ID: [u8; 11] = [0, 0, 0, 0, 0, 0x01, 0x82, 0, 0, 0, 0x83];
/// Go CART: `00 00 00 00 00 01 04 00 00 00 05`.
pub const GO_CART: [u8; 11] = [0, 0, 0, 0, 0, 0x01, 0x04, 0, 0, 0, 0x05];

/// UART phase rate. FACT (every DCL strategy starts the CART at 2400 in UART mode, CCR 0x98).
pub const UART_BAUD: u32 = 2400;
/// The CART rates. FACT (HWREF Table 16-4).
pub const CART_BAUDS: [u32; 4] = [19200, 9600, 4800, 2400];

// ------------------------------------------------------------------------------------------
// Tokens

/// A command token: command byte and length nibble (frame length − 1 in the block that runs it).
/// FACT (X1L `41cb-41e2`): FLR = nibble + 1; the data slots are IW2 … IW(nibble).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub code: u8,
    pub nibble: u8,
}

impl Token {
    pub const fn new(code: u8, nibble: u8) -> Token {
        Token { code, nibble }
    }
    /// The token as a word with parity.
    pub fn word(self) -> u16 {
        vp(self.code, self.nibble)
    }
    /// Data slots per frame while the command runs (IW2 … IW(nibble)).
    pub fn data_slots(self) -> usize {
        (self.nibble as usize).saturating_sub(1)
    }
}

/// The command codes in the strategies' 17-entry table (FACT, research §7), with doncreat0r's
/// letters and tokens where he lists one (notes §14.5).
pub mod cmd {
    use super::Token;
    /// H `01 A1`: clear the DCL error word.
    pub const CLEAR_ERRORS: Token = Token::new(0x01, 1);
    /// C `02 91`: clear stored codes.
    pub const CLEAR_CODES: Token = Token::new(0x02, 1);
    /// A `03 81`: status (the handler does nothing; status goes out in frames 4-B anyway).
    pub const STATUS: Token = Token::new(0x03, 1);
    /// G `21 F6`: PID values.
    pub const PID_VALUES: Token = Token::new(0x21, 6);
    /// K `22 C6`: DMR values.
    pub const DMR_VALUES: Token = Token::new(0x22, 6);
    /// PID map read-back (not in doncreat0r's list; his F `00 5E` uses code 00, not in the table).
    pub const PID_MAP_READ: Token = Token::new(0x23, 6);
    /// J `24 2E`: DMR map read-back.
    pub const DMR_MAP_READ: Token = Token::new(0x24, 0xE);
    /// D `25 3E`: run KOEO/KOER.
    pub const SELF_TEST: Token = Token::new(0x25, 0xE);
    /// B `26 0E`: read codes.
    pub const READ_CODES: Token = Token::new(0x26, 0xE);
    /// L `27 1E`: PID and DMR values.
    pub const PID_DMR_VALUES: Token = Token::new(0x27, 0xE);
    /// E `41 96`: transmit PID map (the map words follow in the data slots of the next block).
    pub const PID_MAP: Token = Token::new(0x41, 6);
    /// I `42 A6`: transmit DMR map.
    pub const DMR_MAP: Token = Token::new(0x42, 6);
    /// Pause (CCR 0x40). UNKNOWN how the link recovers.
    pub const PAUSE: Token = Token::new(0x80, 1);
    /// M `81 74`: set the baud (parameter = CCR bits 0-1).
    pub const SET_BAUD: Token = Token::new(0x81, 4);
}

// ------------------------------------------------------------------------------------------
// Records

/// One IW slot as the host saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Nothing seen yet (a slot number beyond what arrived).
    None,
    /// The ECU sent this word.
    Ecu(u16),
    /// The host sent this word and the CART took it.
    Host(u16),
    /// Receive slot nobody drove (the CART stored 0xFFFF).
    Silent,
    /// Both ends drove the slot; the ECU's word.
    Collided(u16),
}

/// One CART frame as the host saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameRec {
    /// CPU state at which the frame's first IW slot started (its sync word ended), or at which
    /// the host first saw it.
    pub at: u64,
    pub baud: u32,
    /// Frame number from IW0 bits 8-11, if IW0 came with valid parity.
    pub id: Option<u8>,
    pub slots: Vec<Slot>,
    /// Model side (from the CART, not the wire): the frame length and the TCR bits the slots used.
    pub flr: Option<u8>,
    pub tcr: Option<u16>,
}

impl FrameRec {
    fn new(at: u64, baud: u32) -> FrameRec {
        FrameRec { at, baud, id: None, slots: Vec::new(), flr: None, tcr: None }
    }

    fn set(&mut self, slot: u8, s: Slot) {
        let i = slot as usize;
        if self.slots.len() <= i {
            self.slots.resize(i + 1, Slot::None);
        }
        self.slots[i] = s;
    }

    /// The ECU's word in `slot`, if it sent one.
    pub fn ecu(&self, slot: usize) -> Option<u16> {
        match self.slots.get(slot) {
            Some(Slot::Ecu(w)) | Some(Slot::Collided(w)) => Some(*w),
            _ => None,
        }
    }

    /// The frame in the format of `carthost` (research §11): baud, FLR, TCR, frame number, then
    /// one entry per slot: `LL HH` ECU word (`!` if the parity fails), `[LL HH]` host word,
    /// `....` silent. `block` is the host's block count.
    pub fn carthost_line(&self, block: i64) -> String {
        let mut s = format!(
            "b{:<2} {:5} FLR={:<2} TCR={:04x} F{:X}:",
            block,
            self.baud,
            self.flr.unwrap_or(self.slots.len() as u8),
            self.tcr.unwrap_or(0),
            self.id.unwrap_or(0xF)
        );
        for sl in &self.slots {
            match *sl {
                Slot::Ecu(w) | Slot::Collided(w) => {
                    s += &format!(" {}", wire_text(w));
                    if !parity_ok(w) {
                        s.push('!');
                    }
                }
                Slot::Host(w) => s += &format!(" [{}]", wire_text(w)),
                Slot::Silent | Slot::None => s += " ....",
            }
        }
        s
    }
}

/// A block of frames (numbers 0-F) as the host saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockRec {
    /// Blocks counted from the first frame 0 the host saw (0, 1, …).
    pub index: u64,
    /// The plan the host sent in this block (its sequence number), if any.
    pub plan: Option<u64>,
    pub frames: Vec<FrameRec>,
}

impl BlockRec {
    /// The frame numbered `id`, if it arrived.
    pub fn frame(&self, id: u8) -> Option<&FrameRec> {
        self.frames.iter().find(|f| f.id == Some(id))
    }

    /// Status byte sent in IW1 of frame `id` (frames 4-B), if it came with valid parity.
    pub fn status_byte(&self, id: u8) -> Option<u8> {
        let w = self.frame(id)?.ecu(1)?;
        parity_ok(w).then_some(w as u8)
    }

    /// The status bytes of frames 4-B.
    ///
    /// FACT (X1L table at 0x4560, research §6): frame 4 = command being executed (0x524), 5 =
    /// command word being received in this block (0x51C), 6/7 = DCL error word low/high
    /// (0x528), 8/9 = DMR base address, A/B = ROM bytes 0x200A/0x200B. INFERENCE: the same
    /// layout in the other strategies (ZA0's table at 0x5DA2 ends in 0x200A/0x200B too, and its
    /// echoes in the runs match X1L's).
    pub fn status(&self) -> Status {
        let b = |id| self.status_byte(id);
        let w = |lo, hi| Some(b(lo)? as u16 | (b(hi)? as u16) << 8);
        Status {
            executing: b(4),
            received: b(5),
            error_word: w(6, 7),
            dmr_base: w(8, 9),
            rom_200a: match (b(0xA), b(0xB)) {
                (Some(x), Some(y)) => Some([x, y]),
                _ => None,
            },
        }
    }

    /// Every ECU data word (IW2 onwards) in frame order: (frame, slot, word).
    pub fn data_words(&self) -> Vec<(u8, u8, u16)> {
        let mut v = Vec::new();
        for f in &self.frames {
            let Some(id) = f.id else { continue };
            for (s, sl) in f.slots.iter().enumerate().skip(2) {
                if let Slot::Ecu(w) = *sl {
                    v.push((id, s as u8, w));
                }
            }
        }
        v
    }
}

/// The status bytes of one block (see [`BlockRec::status`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub executing: Option<u8>,
    pub received: Option<u8>,
    pub error_word: Option<u16>,
    pub dmr_base: Option<u16>,
    pub rom_200a: Option<[u8; 2]>,
}

/// What the host sends in one block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The words for IW1 of frames 0-3 (`None` = silent).
    pub iw1: [Option<u16>; 4],
    /// Data words for IW2 onwards: frame f uses row `f % rows.len()`; entry i goes in IW(2 + i).
    pub rows: Vec<Vec<Option<u16>>>,
}

impl Plan {
    /// An empty block: the host stays silent.
    pub fn silent() -> Plan {
        Plan::default()
    }

    /// The command block of babroval's map: `01 B0`, `FF 5F`, token, parameter. The parameter is
    /// the 12-bit value of the frame-3 word (bits above 11 are dropped). FACT (X1L `4385-438c`):
    /// command 22 uses all 12 bits, DMR base = parameter << 4, so 0x1FF gives base 0x1FF0.
    pub fn command(t: Token, param: u16) -> Plan {
        Plan { iw1: [Some(vp(0x01, 0)), Some(vp(0xFF, 0xF)), Some(t.word()), Some(with_parity(param & 0x0FFF))], rows: Vec::new() }
    }

    /// Add data rows (for commands 41/42, which store the data slots of each frame).
    pub fn with_rows(mut self, rows: Vec<Vec<Option<u16>>>) -> Plan {
        self.rows = rows;
        self
    }
}

/// A trouble code as the strategies send it: 12 bits whose hex digits are the code's digits
/// (X1L sends byte 0x15 for code 15, ZA0 sends 0x512 for code 512; research §7, §11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dtc(pub u16);

impl Dtc {
    /// The code read as decimal digits (0x512 → 512), if every digit is 0-9.
    pub fn number(self) -> Option<u16> {
        let mut n = 0u16;
        let s = format!("{:X}", self.0);
        for c in s.chars() {
            n = n * 10 + c.to_digit(10)? as u16;
        }
        Some(n)
    }
}

impl fmt::Display for Dtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:X}", self.0)
    }
}

/// One PID value read over the link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PidValue {
    /// Frame number and IW slot that carried it.
    pub frame: u8,
    pub slot: u8,
    /// The PID the host's map put in that slot.
    pub pid: u8,
    /// The 12-bit value (FACT, X1L `4241-4282`: the RAM byte or word the PID table names, shifted
    /// right by the entry's shift, low 12 bits).
    pub value: u16,
    /// CPU state at which the word arrived.
    pub at: u64,
}

/// A PID map read back with command 23: per frame number, one entry per data slot.
pub type PidMap = Vec<(u8, Vec<Option<MapEntry>>)>;

/// One entry of a PID map read back with command 23.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapEntry {
    /// The PID number (low byte of the word).
    pub pid: u8,
    /// Bits 8-11 of the word: 0 on the 19200 group, 8 on the 9600 group, whose shared map marks
    /// PID entries with it (research §7).
    pub marker: u8,
}

/// The result of [`Dcl::set_baud`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaudChange {
    /// The rate the frames now come at.
    pub baud: u32,
    /// The two blocks that carried command 81 (no status bytes in the second).
    pub set: CommandReply,
    /// A status command sent at the new rate: its echoes confirm the link.
    pub confirm: CommandReply,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DclError {
    /// No CART is attached to the machine.
    NoCart,
    /// Nothing came back in time.
    Timeout(&'static str),
    /// No CART frames at any of the four rates.
    NoFrames,
    /// A PID row wider than the strategy stores (see [`Dcl::row_limit`]).
    RowTooWide { width: usize, limit: usize },
    /// After command 81 the frames did not come at the requested rate.
    BaudNotChanged { want: u32 },
}

impl fmt::Display for DclError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DclError::NoCart => write!(f, "no CART attached"),
            DclError::Timeout(what) => write!(f, "timeout waiting for {what}"),
            DclError::NoFrames => write!(f, "no CART frames at 19200, 9600, 4800 or 2400 baud"),
            DclError::RowTooWide { width, limit } => write!(f, "a row of {width} PIDs; this strategy stores {limit} per frame"),
            DclError::BaudNotChanged { want } => write!(f, "the frames did not change to {want} baud"),
        }
    }
}

impl std::error::Error for DclError {}

// ------------------------------------------------------------------------------------------
// Host state machine

/// Bound on kept blocks and UART characters.
pub const KEEP: usize = 4096;

/// The host's state. Serviced with [`DclHost::service`] after CPU steps.
#[derive(Clone, Debug)]
pub struct DclHost {
    /// UART characters received from the ECU: (CPU state, byte).
    pub uart_rx: Vec<(u64, u8)>,
    /// Completed blocks (bounded to [`KEEP`]; the oldest are dropped).
    pub blocks: VecDeque<BlockRec>,
    /// Frames seen before the first frame 0.
    pub preamble: Vec<FrameRec>,
    /// The block being received.
    pub current: Option<BlockRec>,
    frame: Option<FrameRec>,
    plans: VecDeque<(u64, Plan)>,
    active: Option<(u64, Plan)>,
    next_plan: u64,
    next_block: u64,
    /// Events at a rate other than the host's.
    pub garbled: u64,
    /// Sync words seen at the host's rate.
    pub syncs: u64,
    /// Frame numbers read (IW0 words with valid parity).
    pub frame_numbers: u64,
    /// Frames completed.
    pub frames_closed: u64,
    /// Every event, if `Some` (bounded to [`KEEP`] × 16).
    pub log: Option<Vec<WireEvent>>,
    /// The rate to change to at the first garbled event (set by a baud-change command).
    pub expect_baud: Option<u32>,
    /// On garbled traffic with no expected rate, try the next of [`CART_BAUDS`].
    pub hunt_baud: bool,
}

impl Default for DclHost {
    fn default() -> Self {
        DclHost::new()
    }
}

impl DclHost {
    pub fn new() -> DclHost {
        DclHost {
            uart_rx: Vec::new(),
            blocks: VecDeque::new(),
            preamble: Vec::new(),
            current: None,
            frame: None,
            plans: VecDeque::new(),
            active: None,
            next_plan: 0,
            next_block: 0,
            garbled: 0,
            syncs: 0,
            frame_numbers: 0,
            frames_closed: 0,
            log: None,
            expect_baud: None,
            hunt_baud: false,
        }
    }

    /// Queue a block plan; it is sent in the next block that starts after the ones already
    /// queued. Returns its sequence number.
    pub fn queue(&mut self, p: Plan) -> u64 {
        let n = self.next_plan;
        self.next_plan += 1;
        self.plans.push_back((n, p));
        n
    }

    /// Plans not yet started.
    pub fn queued(&self) -> usize {
        self.plans.len()
    }

    /// The completed block that carried plan `n`.
    pub fn block_of_plan(&self, n: u64) -> Option<&BlockRec> {
        self.blocks.iter().find(|b| b.plan == Some(n))
    }

    /// The completed block numbered `index`.
    pub fn block(&self, index: u64) -> Option<&BlockRec> {
        self.blocks.iter().find(|b| b.index == index)
    }

    /// Handle every event the CART has for the host and arm the host's words.
    pub fn service(&mut self, cart: &mut Cart) {
        if !cart.host_has_events() {
            return;
        }
        for e in cart.host_take_events() {
            if let Some(log) = &mut self.log {
                if log.len() < KEEP * 16 {
                    log.push(e);
                }
            }
            self.on_event(cart, e);
        }
    }

    fn on_event(&mut self, cart: &mut Cart, e: WireEvent) {
        match e {
            WireEvent::EcuByte { at, byte, .. } => {
                if self.uart_rx.len() < KEEP {
                    self.uart_rx.push((at, byte));
                }
            }
            WireEvent::Sync { at, baud } => {
                self.syncs += 1;
                self.close_frame();
                self.frame = Some(FrameRec::new(at, baud));
            }
            WireEvent::EcuWord { at, baud, slot, word, collided } => {
                self.new_frame_if_repeated(slot);
                let f = self.frame.get_or_insert_with(|| FrameRec::new(at, baud));
                f.set(slot, if collided { Slot::Collided(word) } else { Slot::Ecu(word) });
                if slot == 0 && parity_ok(word) {
                    let id = (word >> 8 & 0xF) as u8;
                    f.id = Some(id);
                    self.frame_numbers += 1;
                    self.frame_number(cart, id);
                }
            }
            WireEvent::HostWord { at, slot, word } => {
                self.new_frame_if_repeated(slot);
                let baud = cart.host.baud;
                self.frame.get_or_insert_with(|| FrameRec::new(at, baud)).set(slot, Slot::Host(word));
            }
            WireEvent::Silent { at, slot } => {
                self.new_frame_if_repeated(slot);
                let baud = cart.host.baud;
                self.frame.get_or_insert_with(|| FrameRec::new(at, baud)).set(slot, Slot::Silent);
            }
            WireEvent::FrameEnd { flr, tcr, .. } => {
                if let Some(f) = &mut self.frame {
                    f.flr = Some(flr);
                    f.tcr = Some(tcr);
                }
                self.close_frame();
            }
            WireEvent::Garbled { .. } => {
                self.garbled += 1;
                if let Some(b) = self.expect_baud.take() {
                    cart.host_set_baud(b);
                } else if self.hunt_baud {
                    let i = CART_BAUDS.iter().position(|&b| b == cart.host.baud).map_or(0, |i| (i + 1) % 4);
                    cart.host_set_baud(CART_BAUDS[i]);
                }
            }
            WireEvent::HostByteLost { .. } => {}
        }
    }

    /// Frame `id` has started (its IW0 just arrived): start a block at frame 0 and arm the
    /// host's words for this frame.
    fn frame_number(&mut self, cart: &mut Cart, id: u8) {
        if id == 0 {
            if let Some(b) = self.current.take() {
                self.push_block(b);
            }
            self.active = self.plans.pop_front();
            self.current = Some(BlockRec { index: self.next_block, plan: self.active.as_ref().map(|p| p.0), frames: Vec::new() });
            self.next_block += 1;
        }
        let Some((_, plan)) = &self.active else { return };
        if self.current.is_none() {
            return;
        }
        if (id as usize) < 4 {
            if let Some(w) = plan.iw1[id as usize] {
                cart.host_arm(1, w);
            }
        }
        if !plan.rows.is_empty() {
            let row = &plan.rows[id as usize % plan.rows.len()];
            for (i, w) in row.iter().enumerate() {
                if let Some(w) = *w {
                    cart.host_arm(2 + i as u8, w);
                }
            }
        }
    }

    /// Slots come in increasing order within a frame, so a slot the open frame record already
    /// has means a new frame began without a sync word the host saw (a CART reset goes straight
    /// to IW slot 0, HWREF Figure 16-10; or the sync came at another baud). Close the record.
    fn new_frame_if_repeated(&mut self, slot: u8) {
        if self.frame.as_ref().is_some_and(|f| f.slots.len() > slot as usize) {
            self.close_frame();
        }
    }

    /// The frame completed last.
    pub fn last_frame(&self) -> Option<&FrameRec> {
        match &self.current {
            Some(b) if !b.frames.is_empty() => b.frames.last(),
            Some(_) => self.blocks.back().and_then(|b| b.frames.last()),
            None => self.preamble.last(),
        }
    }

    fn close_frame(&mut self) {
        let Some(f) = self.frame.take() else { return };
        self.frames_closed += 1;
        match &mut self.current {
            Some(b) => b.frames.push(f),
            None => {
                if self.preamble.len() < KEEP {
                    self.preamble.push(f)
                }
            }
        }
    }

    fn push_block(&mut self, b: BlockRec) {
        if self.blocks.len() >= KEEP {
            self.blocks.pop_front();
        }
        self.blocks.push_back(b);
    }
}

// ------------------------------------------------------------------------------------------
// Blocking client

/// Emulated time limit for one block (17 slots × 16 frames at 2400 baud is 2.72 s).
const BLOCK_LIMIT: u64 = 4 * STATES_PER_SECOND;

/// A blocking DCL client over a machine with a CART attached. It steps the CPU itself; a
/// caller that also drives a plant should instead step the machine and call
/// [`DclHost::service`].
#[derive(Clone, Debug)]
pub struct Dcl {
    pub host: DclHost,
    /// Map words per frame row the strategy stores with commands 41/42, and so the widest PID row
    /// [`Dcl::read_pid_values`] and [`Dcl::read_pid_map`] accept. FACT (research §7; X1L
    /// `42a8-42c6`, ZA0 `5a81`): the 19200 group (81C62) stores 13 per row, the 9600 group
    /// (81C65) 6. Wider rows wrap into the next row and the values come back under the wrong
    /// PID. [`Dcl::go_cart`] sets it from the rate Go CART selects; it starts at 6 (DZA1, which
    /// starts at 2400 without Go CART, stores 6).
    pub row_limit: usize,
}

impl Default for Dcl {
    fn default() -> Self {
        Dcl { host: DclHost::new(), row_limit: 6 }
    }
}

/// The reply to [`Dcl::command`]: the two blocks that carried the command. For command 81 (set
/// the baud) the second block carries no status bytes, so both echoes are `None`; see
/// [`Dcl::set_baud`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandReply {
    /// The first block. It carries status bytes only if the block before it carried a valid
    /// command block. FACT (X1L `4209-420d`): the command dispatch, and with it the status routine
    /// `444d` it pushes, runs only when bit 0 of the latched frame-0 word is set; after a silent
    /// block the default block has that word at 0. (`41b1-41bb` separately suppresses the data
    /// slots unless the frame-1 word was 0xFFF.)
    pub sent: BlockRec,
    /// The second block, in which the strategy runs the command it received in the first.
    pub run: BlockRec,
}

impl CommandReply {
    /// The command being received, echoed in frame 5 of the second block (FACT, X1L 0x51C).
    pub fn received_echo(&self) -> Option<u8> {
        self.run.status_byte(5)
    }
    /// The command being executed, echoed in frame 4 of the second block (FACT, X1L 0x524).
    pub fn executing_echo(&self) -> Option<u8> {
        self.run.status_byte(4)
    }
}

impl Dcl {
    pub fn new() -> Dcl {
        Dcl::default()
    }

    fn cart(cpu: &mut Cpu) -> Result<&mut Cart, DclError> {
        cpu.bus.cart_mut().ok_or(DclError::NoCart)
    }

    /// Service the host once (after the caller has stepped the machine).
    pub fn service(&mut self, cpu: &mut Cpu) {
        if let Some(c) = cpu.bus.cart_mut() {
            self.host.service(c);
        }
    }

    /// Step the machine for `states` CPU states, servicing the host.
    pub fn run_for(&mut self, cpu: &mut Cpu, states: u64) {
        let end = cpu.states + states;
        while cpu.states < end {
            cpu.step();
            self.service(cpu);
        }
    }

    /// Step until `done` or `limit` states pass. Returns whether `done` became true.
    pub fn run_until(&mut self, cpu: &mut Cpu, limit: u64, mut done: impl FnMut(&DclHost, &Cart) -> bool) -> bool {
        let end = cpu.states + limit;
        loop {
            if let Some(c) = cpu.bus.cart_mut() {
                self.host.service(c);
                if done(&self.host, c) {
                    return true;
                }
            } else {
                return false;
            }
            if cpu.states >= end {
                return false;
            }
            cpu.step();
        }
    }

    /// Send a UART message at 2400 baud and wait until its last character has left the host.
    pub fn send_uart(&mut self, cpu: &mut Cpu, bytes: &[u8]) -> Result<(), DclError> {
        let c = Self::cart(cpu)?;
        c.host_set_baud(UART_BAUD);
        c.host_send_uart(bytes);
        if self.run_until(cpu, STATES_PER_SECOND, |_, c| !c.host_uart_busy()) {
            Ok(())
        } else {
            Err(DclError::Timeout("the UART message to go out"))
        }
    }

    /// Echo Module ID: send the message and return the first byte the ECU answers within one
    /// second (doncreat0r's tool waits about 1 s). Three tries.
    /// FACT (X1L `40c9-40ce`): the strategy answers with its address byte, 0x01.
    pub fn echo_module_id(&mut self, cpu: &mut Cpu) -> Result<u8, DclError> {
        for _ in 0..3 {
            let seen = self.host.uart_rx.len();
            self.send_uart(cpu, &ECHO_MODULE_ID)?;
            if self.run_until(cpu, STATES_PER_SECOND, |h, _| h.uart_rx.len() > seen) {
                return Ok(self.host.uart_rx[seen].1);
            }
        }
        Err(DclError::Timeout("the Echo Module ID reply"))
    }

    /// Go CART: send the message, then find the rate at which CART frames come back.
    /// Returns the baud.
    /// Sets [`Dcl::row_limit`]: 13 for the 19200 group, 6 for the 9600 group (FACT, research §7).
    pub fn go_cart(&mut self, cpu: &mut Cpu) -> Result<u32, DclError> {
        self.send_uart(cpu, &GO_CART)?;
        let b = self.detect_baud(cpu)?;
        self.row_limit = if b == 19200 { 13 } else { 6 };
        Ok(b)
    }

    /// Listen at the host's current rate, then at 19200, 9600, 4800 and 2400 baud, until a frame
    /// number (IW0 with valid parity, after a sync word) arrives. A rate is left at the first
    /// garbled event or after two 17-slot frames at that rate. Returns the baud; the host stays
    /// at it.
    pub fn detect_baud(&mut self, cpu: &mut Cpu) -> Result<u32, DclError> {
        let current = Self::cart(cpu)?.host.baud;
        let order: Vec<u32> = std::iter::once(current).chain(CART_BAUDS.iter().copied().filter(|&b| b != current)).collect();
        for b in order {
            Self::cart(cpu)?.host_set_baud(b);
            let garbled = self.host.garbled;
            let limit = 2 * 17 * 24 * STATES_PER_SECOND / b as u64 + STATES_PER_SECOND / 100;
            let mut synced = false;
            let mut found = false;
            let syncs = self.host.syncs;
            let mut numbers = self.host.frame_numbers;
            self.run_until(cpu, limit, |h, _| {
                if h.syncs > syncs && !synced {
                    synced = true;
                    numbers = h.frame_numbers;
                }
                if synced && h.frame_numbers > numbers {
                    found = true;
                }
                found || h.garbled > garbled
            });
            if found {
                return Ok(b);
            }
        }
        Err(DclError::NoFrames)
    }

    /// Send `plans` in consecutive blocks and return the blocks that carried them (one per plan,
    /// in order). Each block is complete when the next block's frame 0 arrives.
    pub fn run_blocks(&mut self, cpu: &mut Cpu, plans: Vec<Plan>) -> Result<Vec<BlockRec>, DclError> {
        Self::cart(cpu)?;
        let ids: Vec<u64> = plans.into_iter().map(|p| self.host.queue(p)).collect();
        let last = *ids.last().expect("at least one plan");
        let limit = BLOCK_LIMIT * (ids.len() as u64 + 2);
        if !self.run_until(cpu, limit, |h, _| h.block_of_plan(last).is_some()) {
            self.host.plans.clear();
            return Err(DclError::Timeout("CART blocks"));
        }
        Ok(ids.iter().map(|&n| self.host.block_of_plan(n).cloned().expect("completed")).collect())
    }

    /// Send command `t` with parameter `param` (12 bits) in two consecutive blocks. FACT
    /// (research §6-§7): a command sent in a block runs in the next, and status bytes (frames
    /// 4-B) go out only in a block that follows a valid command block (X1L `4209-420d`), so the
    /// second block shows both echoes. Exception, FACT (emulated runs, every handshake strategy
    /// tried): the block that runs command 81 carries no status bytes (frame 0 comes at the old
    /// rate, frames 1-F at the new one).
    pub fn command(&mut self, cpu: &mut Cpu, t: Token, param: u16) -> Result<CommandReply, DclError> {
        let mut b = self.run_blocks(cpu, vec![Plan::command(t, param), Plan::command(t, param)])?;
        let run = b.pop().expect("two");
        let sent = b.pop().expect("two");
        Ok(CommandReply { sent, run })
    }

    /// Set the CART rate with command 81 (parameter = CCR bits 0-1), follow it, and confirm it.
    /// FACT (X1L `451b-451f`; run: 81 with parameter 00 moved X1L from 19200 to 2400).
    /// The block that runs 81 carries no status bytes, so the change is confirmed from the wire:
    /// frames 1-F of that block must come at the new rate (else [`DclError::BaudNotChanged`]),
    /// and a status command (03) is then sent at the new rate; its echoes are in the result.
    pub fn set_baud(&mut self, cpu: &mut Cpu, bits: u8) -> Result<BaudChange, DclError> {
        let want = 2400 << (bits & 3);
        self.host.expect_baud = Some(want);
        let r = self.command(cpu, cmd::SET_BAUD, (bits & 3) as u16);
        self.host.expect_baud = None;
        let set = r?;
        let numbered: Vec<&FrameRec> = set.run.frames.iter().filter(|f| f.id.is_some_and(|id| id >= 1)).collect();
        if numbered.len() < 15 || !numbered.iter().all(|f| f.baud == want) {
            return Err(DclError::BaudNotChanged { want });
        }
        let confirm = self.command(cpu, cmd::STATUS, 0)?;
        Ok(BaudChange { baud: want, set, confirm })
    }

    /// Send a PID map (one row of PIDs per frame; frame f uses row `f % rows.len()`) and read
    /// the values back. Three blocks: 41 (transmit PID map), then 21 with the map words in the
    /// data slots (41 runs and stores them), then 21 (it runs: the values come back).
    /// FACT (X1L `42a8-42c6`, `4241-4282`; research §6-§7). The map words carry nibble 8, which
    /// ZA0's shared map needs to tell PID entries from DMR entries (research §7).
    /// A row wider than [`Dcl::row_limit`] is refused ([`DclError::RowTooWide`]).
    pub fn read_pid_values(&mut self, cpu: &mut Cpu, rows: &[Vec<u8>]) -> Result<Vec<PidValue>, DclError> {
        let width = self.check_width(rows.iter().map(|r| r.len()).max().unwrap_or(0))?;
        let t = Token::new(cmd::PID_VALUES.code, width as u8 + 1);
        let map = Token::new(cmd::PID_MAP.code, width as u8 + 1);
        let words: Vec<Vec<Option<u16>>> = rows.iter().map(|r| r.iter().map(|&p| Some(vp(p, 8))).collect()).collect();
        let blocks = self.run_blocks(cpu, vec![Plan::command(map, 0), Plan::command(t, 0).with_rows(words), Plan::command(t, 0)])?;
        let b = &blocks[2];
        let mut out = Vec::new();
        for f in &b.frames {
            let Some(id) = f.id else { continue };
            let row = &rows[id as usize % rows.len()];
            for (s, sl) in f.slots.iter().enumerate().skip(2) {
                let Slot::Ecu(w) = *sl else { continue };
                let Some(&pid) = row.get(s - 2) else { continue };
                if parity_ok(w) {
                    out.push(PidValue { frame: id, slot: s as u8, pid, value: value12(w), at: f.at });
                }
            }
        }
        Ok(out)
    }

    /// Read the PID map back with command 23: per frame (by frame number), one entry per data
    /// slot IW2 … IW(width + 1), decoded. `None` = the slot carried no ECU word or its parity
    /// failed. A width above [`Dcl::row_limit`] is refused.
    /// FACT (X1L `436a-437f`: the map row of the frame, one byte per slot, sent with parity, so
    /// the marker nibble is 0; ZA0 `5b49`: the entries of its shared map that are PID entries,
    /// marker 8). FACT (DZA1 `552a-5545`): when Rbd bit 2 is clear command 23 skips IW3 and IW4
    /// (0x906/0x908) but still sets their TCR bits (`555b`), so those slots carry whatever the
    /// registers held (seen in frame 0: `a000`, which decodes as PID 00, and `ffff`, which fails
    /// parity); DZA1's command 41 skips the same two slots (`5458-5465`).
    pub fn read_pid_map(&mut self, cpu: &mut Cpu, width: usize) -> Result<PidMap, DclError> {
        let width = self.check_width(width)?;
        let t = Token::new(cmd::PID_MAP_READ.code, width as u8 + 1);
        let blocks = self.run_blocks(cpu, vec![Plan::command(t, 0), Plan::command(t, 0)])?;
        Ok(blocks[1]
            .frames
            .iter()
            .filter_map(|f| {
                let entries = (2..2 + width)
                    .map(|s| f.ecu(s).filter(|&w| parity_ok(w)).map(|w| MapEntry { pid: w as u8, marker: (value12(w) >> 8) as u8 }))
                    .collect();
                Some((f.id?, entries))
            })
            .collect())
    }

    fn check_width(&self, width: usize) -> Result<usize, DclError> {
        if width > self.row_limit {
            return Err(DclError::RowTooWide { width, limit: self.row_limit });
        }
        Ok(width.max(1))
    }

    /// Read trouble codes with command 26: the codes in the data slots of the fourth of four
    /// blocks that send it (the strategy lists its codes from frame 0 of every block once its
    /// background code has flagged them; X1L needs one block more than ZA0 for that).
    /// FACT (X1L `446b-451a`: one code byte per frame in IW(nibble) from the list at 0x396 and
    /// the byte 16 further on in IW(nibble−1); ZA0 `5ce7-5d5b`: two codes per frame, each from
    /// `call 2e06`). The order is the strategy's slot order, not the list order.
    pub fn read_faults(&mut self, cpu: &mut Cpu) -> Result<Vec<Dtc>, DclError> {
        let t = Token::new(cmd::READ_CODES.code, 4);
        let blocks = self.run_blocks(cpu, vec![Plan::command(t, 0); 4])?;
        Ok(codes_in(&blocks[3]))
    }

    /// Send the same plan in every block until `stop` accepts a completed block or `max_blocks`
    /// blocks have carried it. The queue is kept two plans ahead, so no silent block falls between
    /// them (a block after a silent one carries no status bytes and no data slots: X1L `4209-420d`
    /// and `41b1-41bb`).
    /// Returns the blocks that carried the plan.
    pub fn run_continuous(
        &mut self,
        cpu: &mut Cpu,
        plan: Plan,
        max_blocks: usize,
        mut stop: impl FnMut(&BlockRec) -> bool,
    ) -> Result<Vec<BlockRec>, DclError> {
        Self::cart(cpu)?;
        let mut ids: VecDeque<u64> = VecDeque::new();
        let mut queued = 0usize;
        let mut out = Vec::new();
        while out.len() < max_blocks {
            while queued < max_blocks && ids.len() < 2 {
                ids.push_back(self.host.queue(plan.clone()));
                queued += 1;
            }
            let Some(&next) = ids.front() else { break };
            if !self.run_until(cpu, BLOCK_LIMIT * 2, |h, _| h.block_of_plan(next).is_some()) {
                self.host.plans.clear();
                return Err(DclError::Timeout("CART blocks"));
            }
            ids.pop_front();
            let b = self.host.block_of_plan(next).cloned().expect("completed");
            let done = stop(&b);
            out.push(b);
            if done {
                break;
            }
        }
        self.host.plans.clear();
        Ok(out)
    }

    /// Run the self-test with command 25 (doncreat0r's D, "run KOEO/KOER"), sent in every block,
    /// and return the codes once two consecutive blocks carry the same non-empty list (at most
    /// `max_blocks` blocks).
    ///
    /// FACT (code; research §7): X1L `4470` sets R49 bit 3 and sends codes from its list at 0x382
    /// by the code path of command 26; ZA0 `5c5f` sets R4e bit 1 and sends 16-bit words from
    /// 0x72A, two per frame. INFERENCE: the flag starts the self-test.
    /// FACT (emulated runs, engine stopped, default inputs): ZA0 sends its list (159 121 334 539
    /// 552 553 556 564 563) after about 5 s of blocks. X1L fills its list at 0x382 (22 26 23 79
    /// 85 87) and, in some sessions, sends it in every block (seen at 2400 and 4800 after
    /// [`Dcl::set_baud`]; at 19200 when command 25 starts 4.6 s after power-up, or at 3.65 s
    /// with length nibble E); in others it re-initialises itself instead (`390c-3915`: `di`,
    /// SP = 0x08C6, `call 2032`), which clears RAM and puts the CART back in UART mode, so the
    /// frames stop and this returns a timeout (seen at 19200 when command 25 starts between 2.1
    /// and 3.65 s with length nibble 4, including straight after Go CART, and at 9600). The
    /// tests (`tests/dcl_link.rs`) cover 2400 after `set_baud` and 19200 straight after Go
    /// CART; the other cases are from exploratory runs not kept as tests.
    /// FACT (X1L code and a traced run): the re-initialisation is the background branch
    /// `22e3-22f7`, taken when R2a bit 6 is set (`2db3`, the end of the self-test routine
    /// `2d88`) and Re7 bit 1 is clear (or Re2 bit 7 is clear). Re7 bit 1 is copied at
    /// `5a18-5a21` from R49 bit 3 (or Rc8 bit 3); command 25 sets R49 bit 3 (`4470`) and the
    /// CART frame code clears it (`41a0`). In the traced restart, R49 bit 3 had just been cleared
    /// at `41a0` when the copy ran. INFERENCE: which branch X1L takes depends on where those two
    /// writes fall relative to the background copy, so on the baud and on when command 25
    /// starts. UNKNOWN: whether a module behaves the same with real inputs.
    pub fn trigger_self_test(&mut self, cpu: &mut Cpu, max_blocks: usize) -> Result<SelfTest, DclError> {
        let t = Token::new(cmd::SELF_TEST.code, 4);
        let mut last: Vec<Dtc> = Vec::new();
        let blocks = self.run_continuous(cpu, Plan::command(t, 0), max_blocks, |b| {
            let c = codes_in(b);
            let stable = !c.is_empty() && c == last;
            last = c;
            stable
        })?;
        let codes = blocks.last().map(codes_in).unwrap_or_default();
        let accepted = blocks.iter().any(|b| b.status_byte(4) == Some(t.code));
        Ok(SelfTest { codes, blocks: blocks.len(), accepted })
    }
}

/// The result of [`Dcl::trigger_self_test`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfTest {
    /// The codes of the last block (empty if none came within the block limit).
    pub codes: Vec<Dtc>,
    /// Blocks that carried command 25.
    pub blocks: usize,
    /// A block echoed 25 as the command being executed (frame 4).
    pub accepted: bool,
}

/// Trouble codes in a block's data slots (ECU words with valid parity and a non-zero value).
pub fn codes_in(b: &BlockRec) -> Vec<Dtc> {
    let mut v = Vec::new();
    for f in &b.frames {
        if f.id.is_none() {
            continue;
        }
        for s in (2..f.slots.len()).rev() {
            if let Some(w) = f.ecu(s) {
                if parity_ok(w) && value12(w) != 0 {
                    v.push(Dtc(value12(w)));
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parity_matches_hwref_and_the_wire_tokens() {
        // HWREF Figure 16-19 example: data nibbles 5, 2, F give parity 2.
        assert_eq!(with_parity(0xF25) >> 12, 0x2);
        assert!(parity_ok(0x2F25));
        assert!(!parity_ok(0x3F25));
        // doncreat0r / babroval tokens on the wire.
        for (t, wire) in [
            (cmd::PID_VALUES, "21 F6"),
            (cmd::PID_MAP, "41 96"),
            (cmd::SET_BAUD, "81 74"),
            (cmd::STATUS, "03 81"),
            (cmd::READ_CODES, "26 0E"),
            (cmd::SELF_TEST, "25 3E"),
            (cmd::CLEAR_ERRORS, "01 A1"),
            (cmd::CLEAR_CODES, "02 91"),
            (cmd::DMR_VALUES, "22 C6"),
            (cmd::DMR_MAP_READ, "24 2E"),
            (cmd::PID_DMR_VALUES, "27 1E"),
            (cmd::DMR_MAP, "42 A6"),
        ] {
            assert_eq!(wire_text(t.word()), wire, "{t:?}");
        }
        assert_eq!(wire_text(vp(0x01, 0)), "01 B0");
        assert_eq!(wire_text(vp(0xFF, 0xF)), "FF 5F");
        // Frame-ID words with a zero data byte: A0 B1 82 93 E4 F5 C6 D7 28 39 0A 1B 6C 7D 4E 5F.
        let hi: Vec<u8> = (0..16).map(|f| (with_parity(f << 8) >> 8) as u8).collect();
        assert_eq!(hi, [0xA0, 0xB1, 0x82, 0x93, 0xE4, 0xF5, 0xC6, 0xD7, 0x28, 0x39, 0x0A, 0x1B, 0x6C, 0x7D, 0x4E, 0x5F]);
    }

    #[test]
    fn uart_messages() {
        assert_eq!(uart_message(1, 0x82, [0; 3]), ECHO_MODULE_ID);
        assert_eq!(uart_message(1, 0x04, [0; 3]), GO_CART);
    }

    #[test]
    fn dtc_digits() {
        assert_eq!(Dtc(0x512).number(), Some(512));
        assert_eq!(Dtc(0x015).number(), Some(15));
        assert_eq!(Dtc(0x01A).number(), None);
        assert_eq!(Dtc(0x111).to_string(), "111");
    }
}
