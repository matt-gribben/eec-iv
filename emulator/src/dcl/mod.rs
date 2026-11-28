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
    /// Pause (CCR 0x40). FACT (`resolved/commands.md` §5): only the strategy's init brings the
    /// link back (a power-on, or the self-test line held until a self-test runs and released); see
    /// [`DclError::Paused`].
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
    /// (0x528), 8/9 = DMR base address, A/B = ROM bytes 0x200A/0x200B. ZA0's table at 0x5DA2 has
    /// the same layout, FACT (`resolved/commands.md` §2: the latch copy `591d-592e` and the
    /// dispatch read at `5990`); for the other strategies it is INFERENCE.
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
    /// The frames stopped because the module restarted its link: the CART went back to UART mode
    /// (the strategy re-initialised and wrote the CCR with the reset and UART bits) or was reset
    /// with the CPU. A new handshake is needed.
    ModuleRestarted,
    /// [`Dcl::go_cart`] with the CART already in CART mode: the model drops UART characters then
    /// ([`crate::cart::LostReason::CartMode`]), so Go CART would select nothing.
    NotUartMode,
    /// [`Dcl::read_pid_values`] with no PID in any row.
    EmptyMap,
    /// The frames stopped because the strategy paused its CART: CCR bit 6 set ([`is_paused`]),
    /// written by command 80 (CCR 0x40, X1L `4232`, ZA0 `5a0c`) or by command 81 with parameter
    /// 0x40 (CCR 0x70 on X1L, 0x50 on ZA0). FACT (`resolved/commands.md` §5): a paused CART runs
    /// no frame, so nothing on the wire reaches a handler, and only the strategy's init (`2032`)
    /// brings the link back: a power-on, or the self-test line held until a self-test runs and
    /// then released.
    Paused,
}

impl fmt::Display for DclError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DclError::NoCart => write!(f, "no CART attached"),
            DclError::Timeout(what) => write!(f, "timeout waiting for {what}"),
            DclError::NoFrames => write!(f, "no CART frames at 19200, 9600, 4800 or 2400 baud"),
            DclError::RowTooWide { width, limit } => write!(f, "a row of {width} PIDs; this strategy stores {limit} per frame"),
            DclError::BaudNotChanged { want } => write!(f, "the frames did not change to {want} baud"),
            DclError::ModuleRestarted => write!(f, "the module restarted its link (the CART left CART mode)"),
            DclError::NotUartMode => write!(f, "the CART is already in CART mode; Go CART needs UART mode"),
            DclError::EmptyMap => write!(f, "no PID in the map"),
            DclError::Paused => write!(f, "the module paused its CART (CCR bit 6) and serves no link until it re-initialises"),
        }
    }
}

impl std::error::Error for DclError {}

// ------------------------------------------------------------------------------------------
// Host state machine

/// Bound on kept blocks and UART characters.
pub const KEEP: usize = 4096;

/// What the host sends in a frame that arrives with no frame number (IW0 is a receive slot, so
/// the host sees no IW0 word in it) while a block with a plan is under way. This is a host-side
/// choice: what a real Ford tester sends there is not in any source (INFERENCE at best; `dcl.md`
/// §3). The strategy's side is FACT (research `resolved/koeo19200.md` §3-§4, `resolved/verify.md`
/// §1.3): the CART handler never reads IW0, reads IW1 once per run and files it under the frame
/// number it was building, so a late handler files the numberless frame's IW1 word as frame N
/// and/or N + 1, where N (the last frame number the host saw) was 0 or 1 in every run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Numberless {
    /// Arm the words of frame N + 1 (N = the last frame number seen) and do not count the frame:
    /// the next numbered frame puts the host back in step. With N = 0 the word is `FF 5F`
    /// (bit 0 set, so right for frame 0, and exactly frame 1's); with N = 1 it is the command
    /// token (frame 2's; frame 1 then only loses that block's data slots). FACT (runs): the
    /// self-test list completes in every boot phase run, X1L at 19200 nibble 4 and E and at
    /// 9600 nibble 4 (303 of 303), ZA0 with its self-test line open at every rate and nibble
    /// (verify §1.2, 101 phases each at 19200 and 9600). Counting the frame instead fails on
    /// ZA0 (verify §1.3), and so does sending nothing.
    #[default]
    Hold,
    /// Send nothing (the host of part 1): the block's command words fail, the strategy installs
    /// its default block (command 00), and a self-test that loses its command 25 re-initialises
    /// the module (X1L `22e3-22f7`, `390c`; ZA0 `2ba7 → 2b9e → 50ca`). Kept so that this ROM path
    /// stays reachable and tested.
    Silent,
}

/// Where the host is in the module's blocks.
#[derive(Clone, Debug)]
enum Receiver {
    /// Before the first frame 0 the host saw: frames go to [`DclHost::preamble`].
    Preamble,
    /// Inside a block, from its frame 0: its record so far, and the plan the host sends in it (its
    /// sequence number and words), if one was queued.
    Block { rec: BlockRec, plan: Option<(u64, Plan)> },
}

/// The host's state. Serviced with [`DclHost::service`] after CPU steps.
#[derive(Clone, Debug)]
pub struct DclHost {
    /// UART characters received from the ECU: (CPU state, byte).
    pub uart_rx: Vec<(u64, u8)>,
    /// Completed blocks (bounded to [`KEEP`]; the oldest are dropped).
    pub blocks: VecDeque<BlockRec>,
    /// Frames seen before the first frame 0.
    pub preamble: Vec<FrameRec>,
    /// Before the first block, or inside one ([`DclHost::current`]).
    receiver: Receiver,
    frame: Option<FrameRec>,
    plans: VecDeque<(u64, Plan)>,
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
    /// Frames completed inside a block with no frame number (IW0 went out as a receive slot).
    pub numberless_frames: u64,
    /// What the host sends in such a frame.
    pub numberless: Numberless,
    /// The frame number the host last saw.
    last_id: Option<u8>,
    /// Every event, if `Some` (bounded to [`KEEP`] × 16).
    pub log: Option<Vec<WireEvent>>,
    /// The rate to change to at the first garbled event (set by a baud-change command).
    pub expect_baud: Option<u32>,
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
            receiver: Receiver::Preamble,
            frame: None,
            plans: VecDeque::new(),
            next_plan: 0,
            next_block: 0,
            garbled: 0,
            syncs: 0,
            frame_numbers: 0,
            frames_closed: 0,
            numberless_frames: 0,
            numberless: Numberless::Hold,
            last_id: None,
            log: None,
            expect_baud: None,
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

    /// The block being received, from its frame 0; `None` before the first.
    pub fn current(&self) -> Option<&BlockRec> {
        match &self.receiver {
            Receiver::Block { rec, .. } => Some(rec),
            Receiver::Preamble => None,
        }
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
                // A frame with no frame number inside a block: see [`Numberless`].
                if slot == 0 && self.current().is_some() && self.numberless == Numberless::Hold {
                    if let Some(n) = self.last_id {
                        let p = (n + 1) & 0xF;
                        if p != 0 {
                            self.arm(cart, p);
                        }
                    }
                }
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
                }
            }
            WireEvent::HostByteLost { .. } => {}
        }
    }

    /// Frame `id` has started (its IW0 just arrived): start a block at frame 0 and arm the
    /// host's words for this frame.
    fn frame_number(&mut self, cart: &mut Cart, id: u8) {
        if id == 0 {
            if let Receiver::Block { rec, .. } = std::mem::replace(&mut self.receiver, Receiver::Preamble) {
                self.push_block(rec);
            }
            let plan = self.plans.pop_front();
            let rec = BlockRec { index: self.next_block, plan: plan.as_ref().map(|p| p.0), frames: Vec::new() };
            self.receiver = Receiver::Block { rec, plan };
            self.next_block += 1;
        }
        self.last_id = Some(id);
        self.arm(cart, id);
    }

    /// Arm the host's words of frame `id` of the active plan (IW1 of frames 0-3, the data rows).
    fn arm(&mut self, cart: &mut Cart, id: u8) {
        // Only inside a block that carries a plan.
        let Receiver::Block { plan: Some((_, plan)), .. } = &self.receiver else { return };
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
        match &self.receiver {
            Receiver::Block { rec, .. } if !rec.frames.is_empty() => rec.frames.last(),
            Receiver::Block { .. } => self.blocks.back().and_then(|b| b.frames.last()),
            Receiver::Preamble => self.preamble.last(),
        }
    }

    fn close_frame(&mut self) {
        let Some(f) = self.frame.take() else { return };
        self.frames_closed += 1;
        match &mut self.receiver {
            Receiver::Block { rec, .. } => {
                if f.id.is_none() {
                    self.numberless_frames += 1;
                }
                rec.frames.push(f)
            }
            Receiver::Preamble => {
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

/// What the client steps: a machine with (normally) a CART attached. A bare [`Cpu`] steps one
/// instruction; the session steps its plant, its table cursor and its output harvest with each
/// instruction (`session.rs`), so a DCL command runs the module exactly as `run` does.
pub trait Machine {
    fn cpu(&mut self) -> &mut Cpu;
    /// Run one instruction, with whatever the caller runs beside it.
    fn step_one(&mut self);
}

impl Machine for Cpu {
    fn cpu(&mut self) -> &mut Cpu {
        self
    }
    fn step_one(&mut self) {
        self.step();
    }
}

/// Emulated time limit for one block (17 slots × 16 frames at 2400 baud is 2.72 s): 4 s in states
/// at `sps` states per second.
fn block_limit(sps: u64) -> u64 {
    4 * sps
}

/// What the client watches to tell that the module restarted its link while blocks were
/// expected: the CART was in CART mode and is now in UART mode (the strategy re-initialised; every
/// handshake strategy's start-up writes CCR 0x98), or it had a hardware reset (a CPU reset).
#[derive(Clone, Copy, Debug)]
struct Restart {
    cart_mode: bool,
    hard_resets: u64,
}

impl Restart {
    fn mark(c: &Cart) -> Restart {
        Restart { cart_mode: !c.uart_mode(), hard_resets: c.stats.hard_resets }
    }
    fn seen(&self, c: &Cart) -> bool {
        (self.cart_mode && c.uart_mode()) || c.stats.hard_resets != self.hard_resets
    }
}

/// Whether the CART is paused: CCR bit 6 set. Command 80 writes 0x40 (X1L `4236`, ZA0 `5a10`);
/// command 81 with parameter 0x40 makes the next frame's CCR rewrite 0x10 | 0x40 (ZA0 `59ab-59bc`:
/// 0x50; X1L `41be-41dd` also sets 0x20 at `41d6`: 0x70 in the run). Either way the frames stop and only the strategy's init brings
/// the link back (emulated runs: CCR 0x70 and 0x50 stay until the self-test line is cycled). FACT
/// (`resolved/commands.md` §5): no other CCR value the strategies write sets bit 6 (0x98, 0x90,
/// 0x93, 0x92, 0x18, 0x10 | baud).
pub fn is_paused(c: &Cart) -> bool {
    c.ccr() & 0x40 != 0
}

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
    /// PID. [`Dcl::go_cart`] sets it from the rate Go CART selects, which is the design's rate
    /// only because Go CART is accepted in UART mode alone (a 9600-group module that command 81
    /// moved to 19200 still stores 6, so `go_cart` refuses a CART already in CART mode). It
    /// starts at 6 (DZA1, which starts at 2400 without Go CART, stores 6). A caller that joins a
    /// link already in CART mode ([`Dcl::detect_baud`]) sets it for the design it knows.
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
    pub fn service<M: Machine + ?Sized>(&mut self, m: &mut M) {
        if let Some(c) = m.cpu().bus.cart_mut() {
            self.host.service(c);
        }
    }

    /// Step the machine for `states` CPU states, servicing the host.
    pub fn run_for<M: Machine + ?Sized>(&mut self, m: &mut M, states: u64) {
        let end = m.cpu().states + states;
        while m.cpu().states < end {
            m.step_one();
            self.service(m);
        }
    }

    /// Step until `done` or `limit` states pass. Returns whether `done` became true.
    pub fn run_until<M: Machine + ?Sized>(&mut self, m: &mut M, limit: u64, mut done: impl FnMut(&DclHost, &Cart) -> bool) -> bool {
        let end = m.cpu().states + limit;
        loop {
            if let Some(c) = m.cpu().bus.cart_mut() {
                self.host.service(c);
                if done(&self.host, c) {
                    return true;
                }
            } else {
                return false;
            }
            if m.cpu().states >= end {
                return false;
            }
            m.step_one();
        }
    }

    /// Send a UART message at 2400 baud and wait until its last character has left the host.
    pub fn send_uart<M: Machine + ?Sized>(&mut self, m: &mut M, bytes: &[u8]) -> Result<(), DclError> {
        let c = Self::cart(m.cpu())?;
        c.host_set_baud(UART_BAUD);
        c.host_send_uart(bytes);
        let second = m.cpu().states_per_second();
        if self.run_until(m, second, |_, c| !c.host_uart_busy()) {
            Ok(())
        } else {
            Err(DclError::Timeout("the UART message to go out"))
        }
    }

    /// Echo Module ID: send the message and return the first byte the ECU answers within one
    /// second (doncreat0r's tool waits about 1 s). Three tries.
    /// FACT (X1L `40c9-40ce`): the strategy answers with its address byte, 0x01.
    pub fn echo_module_id<M: Machine + ?Sized>(&mut self, m: &mut M) -> Result<u8, DclError> {
        for _ in 0..3 {
            let seen = self.host.uart_rx.len();
            self.send_uart(m, &ECHO_MODULE_ID)?;
            let second = m.cpu().states_per_second();
            if self.run_until(m, second, |h, _| h.uart_rx.len() > seen) {
                return Ok(self.host.uart_rx[seen].1);
            }
        }
        Err(DclError::Timeout("the Echo Module ID reply"))
    }

    /// Go CART: send the message, then find the rate at which CART frames come back.
    /// Returns the baud.
    /// Sets [`Dcl::row_limit`]: 13 for the 19200 group, 6 for the 9600 group (FACT, research §7).
    /// Refused with [`DclError::NotUartMode`] when the CART is already in CART mode (read from
    /// the model, not the wire): the message would be dropped, and the rate the frames come at
    /// would then be whatever command 81 last set, not the design's (`row_limit` is left as it
    /// is).
    pub fn go_cart<M: Machine + ?Sized>(&mut self, m: &mut M) -> Result<u32, DclError> {
        if !Self::cart(m.cpu())?.uart_mode() {
            return Err(DclError::NotUartMode);
        }
        self.send_uart(m, &GO_CART)?;
        let b = self.detect_baud(m)?;
        self.row_limit = if b == 19200 { 13 } else { 6 };
        Ok(b)
    }

    /// Listen at the host's current rate, then at 19200, 9600, 4800 and 2400 baud, until a frame
    /// number (IW0 with valid parity, after a sync word) arrives. A rate is left at the first
    /// garbled event or after two 17-slot frames at that rate. Returns the baud; the host stays
    /// at it.
    pub fn detect_baud<M: Machine + ?Sized>(&mut self, m: &mut M) -> Result<u32, DclError> {
        let current = Self::cart(m.cpu())?.host.baud;
        let order: Vec<u32> = std::iter::once(current).chain(CART_BAUDS.iter().copied().filter(|&b| b != current)).collect();
        for b in order {
            Self::cart(m.cpu())?.host_set_baud(b);
            let garbled = self.host.garbled;
            let second = m.cpu().states_per_second();
            let limit = 2 * 17 * 24 * second / b as u64 + second / 100;
            let mut synced = false;
            let mut found = false;
            let syncs = self.host.syncs;
            let mut numbers = self.host.frame_numbers;
            self.run_until(m, limit, |h, _| {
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
    /// Returns [`DclError::ModuleRestarted`] as soon as the module restarts its link (the CART
    /// leaves CART mode or is reset with the CPU), and a timeout if the blocks stop for another
    /// reason.
    pub fn run_blocks<M: Machine + ?Sized>(&mut self, m: &mut M, plans: Vec<Plan>) -> Result<Vec<BlockRec>, DclError> {
        let mark = Restart::mark(Self::cart(m.cpu())?);
        let ids: Vec<u64> = plans.into_iter().map(|p| self.host.queue(p)).collect();
        let last = *ids.last().expect("at least one plan");
        let limit = block_limit(m.cpu().states_per_second()) * (ids.len() as u64 + 2);
        self.wait_block(m, last, limit, mark)?;
        Ok(ids.iter().map(|&n| self.host.block_of_plan(n).cloned().expect("completed")).collect())
    }

    /// Run until the block that carries plan `n` is complete, the module restarts its link or
    /// `limit` states pass. On failure the queued plans are dropped.
    fn wait_block<M: Machine + ?Sized>(&mut self, m: &mut M, n: u64, limit: u64, mark: Restart) -> Result<(), DclError> {
        let mut restarted = false;
        let mut paused = false;
        self.run_until(m, limit, |h, c| {
            restarted = mark.seen(c);
            paused = is_paused(c);
            h.block_of_plan(n).is_some() || restarted || paused
        });
        if self.host.block_of_plan(n).is_some() {
            return Ok(());
        }
        self.host.plans.clear();
        Err(if restarted {
            DclError::ModuleRestarted
        } else if paused {
            DclError::Paused
        } else {
            DclError::Timeout("CART blocks")
        })
    }

    /// Send command `t` with parameter `param` (12 bits) in two consecutive blocks. FACT
    /// (research §6-§7): a command sent in a block runs in the next, and status bytes (frames
    /// 4-B) go out only in a block that follows a valid command block (X1L `4209-420d`), so the
    /// second block shows both echoes. Exception, FACT (emulated runs, every handshake strategy
    /// tried): the block that runs command 81 carries no status bytes (frame 0 comes at the old
    /// rate, frames 1-F at the new one).
    pub fn command<M: Machine + ?Sized>(&mut self, m: &mut M, t: Token, param: u16) -> Result<CommandReply, DclError> {
        let mut b = self.run_blocks(m, vec![Plan::command(t, param), Plan::command(t, param)])?;
        let run = b.pop().expect("two");
        let sent = b.pop().expect("two");
        Ok(CommandReply { sent, run })
    }

    /// Set the CART rate with command 81 (parameter = CCR bits 0-1), follow it, and confirm it.
    /// FACT (X1L `451b-451f`; run: 81 with parameter 00 moved X1L from 19200 to 2400).
    /// The block that runs 81 carries no status bytes, so the change is confirmed from the wire:
    /// frames 1-F of that block must come at the new rate (else [`DclError::BaudNotChanged`]),
    /// and a status command (03) is then sent at the new rate; its echoes are in the result.
    pub fn set_baud<M: Machine + ?Sized>(&mut self, m: &mut M, bits: u8) -> Result<BaudChange, DclError> {
        let want = 2400 << (bits & 3);
        self.host.expect_baud = Some(want);
        let r = self.command(m, cmd::SET_BAUD, (bits & 3) as u16);
        self.host.expect_baud = None;
        let set = r?;
        let numbered: Vec<&FrameRec> = set.run.frames.iter().filter(|f| f.id.is_some_and(|id| id >= 1)).collect();
        if numbered.len() < 15 || !numbered.iter().all(|f| f.baud == want) {
            return Err(DclError::BaudNotChanged { want });
        }
        let confirm = self.command(m, cmd::STATUS, 0)?;
        Ok(BaudChange { baud: want, set, confirm })
    }

    /// Send a PID map (one row of PIDs per frame; frame f uses row `f % rows.len()`) and read
    /// the values back. Three blocks: 41 (transmit PID map), then 21 with the map words in the
    /// data slots (41 runs and stores them), then 21 (it runs: the values come back).
    /// FACT (X1L `42a8-42c6`, `4241-4282`; research §6-§7). The map words carry nibble 8, which
    /// ZA0's shared map needs to tell PID entries from DMR entries (research §7).
    /// A row wider than [`Dcl::row_limit`] is refused ([`DclError::RowTooWide`]).
    /// A map with no PID at all is refused ([`DclError::EmptyMap`]) before anything is sent.
    pub fn read_pid_values<M: Machine + ?Sized>(&mut self, m: &mut M, rows: &[Vec<u8>]) -> Result<Vec<PidValue>, DclError> {
        if rows.iter().all(|r| r.is_empty()) {
            return Err(DclError::EmptyMap);
        }
        let width = self.check_width(rows.iter().map(|r| r.len()).max().unwrap_or(0))?;
        let t = Token::new(cmd::PID_VALUES.code, width as u8 + 1);
        let map = Token::new(cmd::PID_MAP.code, width as u8 + 1);
        let words: Vec<Vec<Option<u16>>> = rows.iter().map(|r| r.iter().map(|&p| Some(vp(p, 8))).collect()).collect();
        let blocks = self.run_blocks(m, vec![Plan::command(map, 0), Plan::command(t, 0).with_rows(words), Plan::command(t, 0)])?;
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
    pub fn read_pid_map<M: Machine + ?Sized>(&mut self, m: &mut M, width: usize) -> Result<PidMap, DclError> {
        let width = self.check_width(width)?;
        let t = Token::new(cmd::PID_MAP_READ.code, width as u8 + 1);
        let blocks = self.run_blocks(m, vec![Plan::command(t, 0), Plan::command(t, 0)])?;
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
    /// The codes come in wire order ([`codes_in`]: frame by frame, IW(nibble) then IW(nibble−1)),
    /// and what that order means differs by strategy. FACT (ZA0 `5ce7-5d5b`): two consecutive
    /// codes per frame, IW(nibble) then IW(nibble−1), each from `call 2e06`, so wire order is the
    /// order 2e06 produces them. FACT (X1L `446b-451a`): list byte f (list at 0x396) in
    /// IW(nibble) of frame f and byte f+16 in IW(nibble−1), so a list of more than 16 codes comes
    /// back interleaved (byte 16 second); [`codes_in_list_order`] undoes that layout.
    pub fn read_faults<M: Machine + ?Sized>(&mut self, m: &mut M) -> Result<Vec<Dtc>, DclError> {
        let t = Token::new(cmd::READ_CODES.code, 4);
        let blocks = self.run_blocks(m, vec![Plan::command(t, 0); 4])?;
        Ok(codes_in(&blocks[3]))
    }

    /// Send the same plan in every block until `stop` accepts a completed block or `max_blocks`
    /// blocks have carried it. The queue is kept two plans ahead, so no silent block falls between
    /// them (a block after a silent one carries no status bytes and no data slots: X1L `4209-420d`
    /// and `41b1-41bb`).
    /// Returns the blocks that carried the plan.
    pub fn run_continuous<M: Machine + ?Sized>(&mut self, m: &mut M, plan: Plan, max_blocks: usize, mut stop: impl FnMut(&BlockRec) -> bool) -> Result<Vec<BlockRec>, DclError> {
        self.run_continuous_with(m, plan, max_blocks, |b, _| stop(b))
    }

    /// [`Dcl::run_continuous`] with a stop test that also reads the machine.
    pub fn run_continuous_with<M: Machine + ?Sized>(
        &mut self,
        m: &mut M,
        plan: Plan,
        max_blocks: usize,
        mut stop: impl FnMut(&BlockRec, &Cpu) -> bool,
    ) -> Result<Vec<BlockRec>, DclError> {
        let mark = Restart::mark(Self::cart(m.cpu())?);
        let mut ids: VecDeque<u64> = VecDeque::new();
        let mut queued = 0usize;
        let mut out = Vec::new();
        while out.len() < max_blocks {
            while queued < max_blocks && ids.len() < 2 {
                ids.push_back(self.host.queue(plan.clone()));
                queued += 1;
            }
            let Some(&next) = ids.front() else { break };
            let limit = block_limit(m.cpu().states_per_second()) * 2;
            self.wait_block(m, next, limit, mark)?;
            ids.pop_front();
            let b = self.host.block_of_plan(next).cloned().expect("completed");
            let done = stop(&b, m.cpu());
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
    /// `max_blocks` blocks). The token is `25` with length nibble 4: the strategies examined put
    /// the codes only in IW(nibble) and IW(nibble−1) (below), so nibble 4 carries the same codes
    /// as doncreat0r's `25 3E` (nibble E) in frames of 5 IW slots instead of 15.
    /// [`Dcl::trigger_self_test_with`] takes another token. The codes are decoded in list order
    /// ([`codes_in_list_order`]).
    ///
    /// FACT (code; research §7, `resolved/koer.md` §2): X1L `4470` sets R49 bit 3 and sends its
    /// list at 0x382 by the code path of command 26 (byte f in IW(nibble), byte f+16 in
    /// IW(nibble−1)); ZA0 `5c5f` sets R4e bit 1 and `5c84-5cd6` sends 16-bit words from 0x72A,
    /// word f in IW(nibble) and word f+16 in IW(nibble−1) (AHACA `5083-50d5`: the same from
    /// 0x380). The flag is the DCL form of the self-test line (X1L `5a18-5a21`: Re7 bit 1 = R49
    /// bit 3 or STI; ZA0 `7795-7798`: Ree bit 7), and the strategy's dispatcher runs KOEO with the
    /// engine stopped and KOER with it running (X1L `2329-2368`, ZA0 `2bd3-2c28`).
    ///
    /// Frames with no frame number, FACT (X1L and ZA0 code, traced runs; `resolved/koeo19200.md`
    /// §2-§5, `resolved/verify.md` §1): KOEO runs an ALU and RAM test with interrupts off (X1L
    /// `375f-38aa`, ZA0 `4ecb-503b`), and when it falls where the next CART interrupt is due the
    /// frame-end handler runs late and one or two frames go out with IW0 a receive slot. Whether
    /// the block still latches 25 then depends on what the host sends in those frames
    /// ([`Numberless`]; the client's host holds by default). At 9600 with nibble E, at 4800 and at
    /// 2400 no frame loses its number in any phase run.
    ///
    /// When command 25 stops after the test has started, X1L and ZA0 re-initialise (CART back to
    /// UART mode) and block that test until a power-on (X1L `22e3-22f7`, `390c`, `3918-3927`; ZA0
    /// `2ba7 → 2b9e → 50ca`, `50db-50e7`); this method leaves the module in the test.
    pub fn trigger_self_test<M: Machine + ?Sized>(&mut self, m: &mut M, max_blocks: usize) -> Result<SelfTest, DclError> {
        self.trigger_self_test_with(m, Token::new(cmd::SELF_TEST.code, 4), max_blocks)
    }

    /// [`Dcl::trigger_self_test`] with token `t` (command 25 with another length nibble, such as
    /// [`cmd::SELF_TEST`]).
    pub fn trigger_self_test_with<M: Machine + ?Sized>(&mut self, m: &mut M, t: Token, max_blocks: usize) -> Result<SelfTest, DclError> {
        self.trigger_self_test_until(m, t, max_blocks, |_, _| true)
    }

    /// [`Dcl::trigger_self_test_with`], stopping only once `ready` also holds for the machine and
    /// the block's codes (for KOER: the self-test is at its code-output step and the wire list is
    /// the list in RAM, so a list sent while it fills, after an earlier code read, is not taken for
    /// the whole list; `resolved/koer.md` §5.3, `resolved/verify.md` §3.2).
    pub fn trigger_self_test_until<M: Machine + ?Sized>(&mut self, m: &mut M, t: Token, max_blocks: usize, mut ready: impl FnMut(&Cpu, &[Dtc]) -> bool) -> Result<SelfTest, DclError> {
        let mut last: Vec<Dtc> = Vec::new();
        let mut finished = false;
        let numberless = self.host.numberless_frames;
        let blocks = self.run_continuous_with(m, Plan::command(t, 0), max_blocks, |b, cpu| {
            let c = codes_in_list_order(b);
            finished = !c.is_empty() && c == last && ready(cpu, &c);
            last = c;
            finished
        })?;
        let codes = blocks.last().map(codes_in_list_order).unwrap_or_default();
        let accepted = blocks.iter().any(|b| b.status_byte(4) == Some(t.code));
        let numberless_frames = self.host.numberless_frames - numberless;
        Ok(SelfTest { codes, blocks: blocks.len(), accepted, finished, numberless_frames })
    }
}

/// The result of [`Dcl::trigger_self_test`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfTest {
    /// The codes of the last block (empty if none came within the block limit).
    pub codes: Vec<Dtc>,
    /// Two consecutive blocks carried the same non-empty list (and the `ready` test held). When
    /// false the block limit came first, and `codes` (empty, or a list seen once) may not be the
    /// whole list.
    pub finished: bool,
    /// Blocks that carried command 25.
    pub blocks: usize,
    /// A block echoed 25 as the command being executed (frame 4).
    pub accepted: bool,
    /// Frames of those blocks that came with no frame number ([`Numberless`]).
    pub numberless_frames: u64,
}

/// Trouble codes in a block's data slots (ECU words with valid parity and a non-zero value), in
/// wire order: frame by frame, and within a frame from the highest IW slot down.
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

/// Trouble codes in a block's data slots in the order of a list sent column by column: the
/// highest IW slot of every frame in frame order, then the slot below it, and so on. FACT (X1L
/// `446b-451a`, ZA0 `5c84-5cd6`, AHACA `5083-50d5`): list entry f goes in IW(nibble) of frame f
/// and entry f+16 in IW(nibble−1), so this gives the list in its RAM order.
pub fn codes_in_list_order(b: &BlockRec) -> Vec<Dtc> {
    let frames: Vec<&FrameRec> = b.frames.iter().filter(|f| f.id.is_some()).collect();
    let top = frames.iter().map(|f| f.slots.len()).max().unwrap_or(0);
    let mut v = Vec::new();
    for s in (2..top).rev() {
        for f in &frames {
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
    fn an_empty_pid_map_is_refused_before_anything_is_sent() {
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        cpu.bus.attach_cart(0x0900);
        let mut d = Dcl::new();
        for rows in [vec![], vec![Vec::new()], vec![Vec::new(), Vec::new()]] {
            let states = cpu.states;
            assert_eq!(d.read_pid_values(&mut cpu, &rows), Err(DclError::EmptyMap), "{rows:?}");
            assert_eq!(cpu.states, states, "no CPU step");
            assert_eq!(d.host.queued(), 0, "no block queued");
        }
    }

    #[test]
    fn dtc_digits() {
        assert_eq!(Dtc(0x512).number(), Some(512));
        assert_eq!(Dtc(0x015).number(), Some(15));
        assert_eq!(Dtc(0x01A).number(), None);
        assert_eq!(Dtc(0x111).to_string(), "111");
    }
}
