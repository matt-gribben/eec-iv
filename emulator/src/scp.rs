//! The SCP bus controller in the 8065's companion window (`[machine.scp]`), and the nodes on its
//! bus that answer the module's frames in-frame.
//!
//! The chip is the EBC of the 81C66 (chipset.md: "SCP (J1850 PWM) network controller"). Its
//! manual chapter is not in the corpus (HWREF ch. 18 "To Be Supplied"), so every register below
//! is modelled from what a strategy's code does with it, traced in
//! `research/05-hardware-io/ataff-definition/r3-ebc-pats.md` (RUTH) and matching
//! `research/06-diagnostics/pats.md` §3.4 (CDAN4, the same helper and registers). FACT there is
//! what the code does; the chip-side meaning given here is INFERENCE from it, and what the code
//! does not decide is UNKNOWN and left out of the model.
//!
//! **The window.** Four bytes of the companion window are the chip's:
//! - `+0`, the address port: a byte with bit 7 clear selects a register for reading, with bit 7
//!   set for writing (register = the low seven bits). The bytes 0xFA and 0xFC acknowledge the
//!   status register 0x44 and the error register 0x45 (the handler writes them right after it
//!   reads each).
//! - `+1`, the data port: a read gives the selected register; a write stores to it and moves the
//!   selection to the next register (a frame is written as one address byte and then its bytes).
//! - `+2`/`+3`, the receive FIFO read as a word: the status byte (bit 5 an entry, bit 7 the first
//!   byte of a frame, bit 6 the last) and the data byte. Reading the status byte takes the entry.
//!
//! **The registers.**
//! - 0x00-0x0F written: the transmit buffer, right-justified: a frame of n bytes is written from
//!   register 0x10 - n, so it ends at 0x0F. 0x00 read: the first byte of the in-frame response to
//!   the frame last sent.
//! - 0x40 written (any value): send the buffer.
//! - 0x42: control. Bit 7 written resets the chip. The other values a strategy writes (0x72,
//!   0x52, 0x32 on successive sends of a retried message) are kept and have no effect here
//!   (UNKNOWN).
//! - 0x44: status, kept until acknowledged. Bit 7: the frame was sent and answered in-frame.
//!   Bits 5 and 6: the frame ended some other way (the strategy closes the message and does not
//!   run its answer callback; it does not tell the two apart). Bits 3 and 4: a fault (the
//!   strategy resets the chip); never raised here.
//! - 0x45: errors (bits 7 and 1 make the strategy reset the chip); never raised here.
//! - 0x54: reads 0x02 (the strategy takes the chip as present only then).
//! - 0x53: reads 0x70, bits 4-6 set. CCAQA (1:7361, v2-groundwork/CCAQA.md) and ABAR0
//!   (1:7AE5-1:7B1B, research/05-hardware-io/abar0-definition/README.md section 8) take the chip
//!   as present only when all three are set after configuring it, and ABAR0 counts each missing
//!   bit in its own counter (1:7AF3-1:7B16): three conditions of a healthy chip and bus
//!   (INFERENCE; what each bit means is UNKNOWN). RUTH and CDAN4 never read it.
//! - Every other register keeps what was written and reads it back (0x50 is read back by the
//!   strategy; 0x10 up, 0x41, 0x47, 0x51 and 0x52 are configuration it writes once).
//!
//! **The bus.** A frame is the bytes the strategy wrote. On the wire the chip adds its node
//! address after the second byte and a CRC (INFERENCE: SAE J1850's three-byte header; no frame a
//! strategy writes holds its own address), which only the frame's time accounts for here. A
//! [`Node`] whose [`Answer`] header starts the frame answers it in-frame; a frame nobody answers
//! ends unanswered.
//!
//! **Other transmitters.** A node may also send frames of its own (a scan tool on the diagnostic
//! connector): [`Controller::node_sends`] queues one, it takes the bus when no frame is on it,
//! lasts its bit times and then meets the chip's filters ([`Controller::receive_wire`]). What
//! the strategy sends afterwards is in [`Controller::log`]; [`Controller::heard`] keeps the
//! node's frames with the number of the strategy's frames before each, so the two can be
//! paired. A node with a [`Listener`] acknowledges in-frame, with its own address, every frame
//! sent to that address or to a function it listens to (INFERENCE: SAE J1850 PWM's in-frame
//! acknowledgement; the traced strategies close an acknowledged frame and one nobody
//! acknowledged the same way unless the message has an answer callback,
//! `research/05-hardware-io/ataff-definition/r3-obd-runs.md` section 3).

use std::collections::VecDeque;

/// Offsets of the chip's ports in the companion window.
pub const ADDRESS_PORT: u16 = 0;
pub const DATA_PORT: u16 = 1;
pub const RX_STATUS_PORT: u16 = 2;
pub const RX_DATA_PORT: u16 = 3;

/// Address-port bytes that acknowledge the status and the error register.
pub const ACK_STATUS: u8 = 0xFA;
pub const ACK_ERROR: u8 = 0xFC;

/// Register numbers.
pub mod reg {
    /// Read: the first in-frame response byte. Written, 0x00-0x0F are the transmit buffer.
    pub const RESPONSE: u8 = 0x00;
    /// One past the transmit buffer's last register.
    pub const TX_END: u8 = 0x10;
    pub const SEND: u8 = 0x40;
    pub const CONTROL: u8 = 0x42;
    pub const STATUS: u8 = 0x44;
    pub const ERROR: u8 = 0x45;
    pub const PRESENT: u8 = 0x54;
    /// Read-only: three conditions of a healthy chip, bits 4-6 (see the module text).
    pub const LINES: u8 = 0x53;
    /// The chip's own node address (INFERENCE: the strategy writes 0x10 and reads it back, and
    /// answers frames sent to that address).
    pub const NODE: u8 = 0x50;
    /// The functional addresses the chip accepts, one register each (INFERENCE: the strategy
    /// writes two and its receive dispatch has three entries).
    pub const FUNCTIONS: std::ops::Range<u8> = 0x10..0x3F;
}

/// Bit 2 of a frame's first byte: the target is a node address, not a function (INFERENCE: SAE
/// J1850's header byte; the strategies' physical answers start 0xC4, their functional ones 0x41).
pub const HEADER_PHYSICAL: u8 = 0x04;

/// What [`reg::PRESENT`] reads.
pub const PRESENT: u8 = 0x02;
/// What [`reg::LINES`] reads: bits 4-6 set (INFERENCE, the module text).
pub const LINES_OK: u8 = 0x70;
/// [`reg::CONTROL`]: reset the chip.
pub const CONTROL_RESET: u8 = 0x80;
/// [`reg::STATUS`]: the frame was sent and answered in-frame.
pub const STATUS_ANSWERED: u8 = 0x80;
/// [`reg::STATUS`]: the frame ended with no in-frame response. PLACEHOLDER for which of bits 5
/// and 6 the chip sets: the traced strategies branch on "bit 7 clear, bits 3 and 4 clear, bits
/// 5-7 not all clear" and so cannot tell them apart; bit 6 is used.
pub const STATUS_UNANSWERED: u8 = 0x40;

/// Receive FIFO status bits.
pub const RX_ENTRY: u8 = 0x20;
pub const RX_FIRST: u8 = 0x80;
pub const RX_LAST: u8 = 0x40;

/// The most bytes a frame's in-frame response keeps, frames the log keeps, receive entries
/// queued, nodes on the bus and answers a node gives.
pub const MAX_RESPONSE: usize = 16;
pub const LOG_LIMIT: usize = 64;
pub const RX_LIMIT: usize = 256;
pub const MAX_NODES: usize = 8;
/// Frames of other nodes waiting for the bus, and of those the chip has met that are kept.
pub const MAX_WAITING: usize = 8;
pub const HEARD_LIMIT: usize = 16;
/// The bytes of a frame on the wire less its checksum: the type byte, the target, the sender
/// and at least one data byte, at most eleven in all (SAE J1850: a frame is at most twelve bytes
/// with its checksum; the standard's figure, no ROM decides it).
pub const MIN_WIRE: usize = 4;
pub const MAX_WIRE: usize = 11;

/// SCP's bit rate, bits per second (SAE J1850 PWM, 41.6 kbit/s: the standard's figure, not in the
/// corpus and not decided by any ROM; `[machine.scp] bit_rate` replaces it).
pub const DEFAULT_BIT_RATE: u32 = 41_600;

/// The interrupt source the chip's INT line raises where the ledger gives none: the 8065's
/// external INT pin (FACT: HWREF Table 6-19, priority 17).
pub const DEFAULT_INTERRUPT: u8 = 17;

/// `[machine.scp]`: the controller the machine has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScpProfile {
    /// The 8065 interrupt source its INT line raises.
    pub interrupt: u8,
    /// Bits per second on the bus.
    pub bit_rate: u32,
}

impl Default for ScpProfile {
    fn default() -> ScpProfile {
        ScpProfile { interrupt: DEFAULT_INTERRUPT, bit_rate: DEFAULT_BIT_RATE }
    }
}

/// One frame a node answers: the bytes the frame starts with and the in-frame response. An empty
/// reply is a node that hears the frame and stays silent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub header: Vec<u8>,
    pub reply: Vec<u8>,
}

/// What a node acknowledges in-frame with its own address: frames sent to that address (a
/// physical frame, [`HEADER_PHYSICAL`]) and frames sent to one of `functions` (a functional one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listener {
    pub address: u8,
    pub functions: Vec<u8>,
}

impl Listener {
    fn hears(&self, frame: &[u8]) -> bool {
        match frame {
            [kind, target, ..] if kind & HEADER_PHYSICAL != 0 => *target == self.address,
            [_, target, ..] => self.functions.contains(target),
            _ => false,
        }
    }
}

/// A module on the bus besides the engine computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub answers: Vec<Answer>,
    /// The frames it acknowledges (none: only its `answers`).
    pub listener: Option<Listener>,
}

impl Node {
    /// A node that answers frames starting with `header` with `reply` (none: it stays silent).
    pub fn answering(name: &str, header: &[u8], reply: Option<u8>) -> Node {
        Node { name: name.to_string(), answers: vec![Answer { header: header.to_vec(), reply: reply.into_iter().collect() }], listener: None }
    }

    /// A node at `address` that acknowledges the frames sent to it and to `functions`.
    pub fn listening(name: &str, address: u8, functions: &[u8]) -> Node {
        Node { name: name.to_string(), answers: Vec::new(), listener: Some(Listener { address, functions: functions.to_vec() }) }
    }

    fn reply_to(&self, frame: &[u8]) -> Option<&[u8]> {
        let answer = self.answers.iter().find(|a| !a.header.is_empty() && frame.starts_with(&a.header)).map(|a| a.reply.as_slice()).filter(|r| !r.is_empty());
        answer.or_else(|| self.listener.as_ref().filter(|l| l.hears(frame)).map(|l| std::slice::from_ref(&l.address)))
    }
}

/// A frame's checksum on the wire (SAE J1850's CRC: polynomial 0x1D, start 0xFF, inverted; the
/// standard's, not in the corpus). The chip makes and checks it: no traced strategy writes or
/// reads one, so the model keeps frames without it and this is for showing a frame as a bus
/// monitor would.
pub fn crc(bytes: &[u8]) -> u8 {
    let mut c = 0xFFu8;
    for &b in bytes {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x1D } else { c << 1 };
        }
    }
    !c
}

/// A frame the controller sent: when (chip states since it was built), its bytes as written, and
/// the in-frame response with the node that gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub at: u64,
    /// The chip's node address then ([`reg::NODE`]): on the wire it follows the second byte.
    pub source: u8,
    pub bytes: Vec<u8>,
    pub reply: Vec<u8>,
    pub by: Option<String>,
}

impl Sent {
    /// The frame as it is on the wire: the two bytes written, the chip's node address, the rest
    /// and the checksum (INFERENCE: see the module text).
    pub fn wire(&self) -> Vec<u8> {
        let split = self.bytes.len().min(2);
        let mut w = self.bytes[..split].to_vec();
        w.push(self.source);
        w.extend_from_slice(&self.bytes[split..]);
        w.push(crc(&w));
        w
    }
}

/// A frame another node sent, as the chip met it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// Chip states since it was built when the frame ended.
    pub at: u64,
    /// The frame less its checksum: type, target, sender, data.
    pub wire: Vec<u8>,
    /// The match index the chip queued it under; `None` when its filters did not pass it (or the
    /// receive FIFO was full).
    pub index: Option<u8>,
    /// [`Controller::frames`] then: the strategy's frames numbered above it came after.
    pub frames: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct InFlight {
    states_left: u64,
    reply: Vec<u8>,
}

/// The controller.
#[derive(Clone, Debug)]
pub struct Controller {
    profile: ScpProfile,
    nodes: Vec<Node>,
    /// The register the address port selected, and whether for writing.
    selected: u8,
    writing: bool,
    /// Registers as written.
    regs: [u8; 0x80],
    /// Where the frame being written starts in the transmit buffer.
    tx_start: Option<u8>,
    response: [u8; MAX_RESPONSE],
    status: u8,
    /// The status bits the strategy has read since the last acknowledge.
    status_seen: u8,
    error: u8,
    in_flight: Option<InFlight>,
    rx: VecDeque<(u8, u8)>,
    rx_data: u8,
    /// The INT line has an event the machine has not taken.
    int: bool,
    /// Other nodes' frames waiting for the bus, and the states the first has left on it (0: it
    /// has not started).
    waiting: VecDeque<Vec<u8>>,
    waiting_left: u64,
    /// The last frames of other nodes, oldest first, and how many there have been.
    pub heard: VecDeque<Heard>,
    pub heard_count: u64,
    /// Chip states since it was built (not reset: the log's time base).
    now: u64,
    /// The last frames sent, oldest first.
    pub log: VecDeque<Sent>,
    /// Frames sent, frames answered in-frame, chip resets and sends refused (no frame written, or
    /// one still on the bus) since it was built.
    pub frames: u64,
    pub answered: u64,
    pub resets: u64,
    pub refused: u64,
}

impl Controller {
    pub fn new(profile: ScpProfile) -> Controller {
        Controller {
            profile,
            nodes: Vec::new(),
            selected: 0,
            writing: false,
            regs: [0; 0x80],
            tx_start: None,
            response: [0; MAX_RESPONSE],
            status: 0,
            status_seen: 0,
            error: 0,
            in_flight: None,
            rx: VecDeque::new(),
            rx_data: 0,
            int: false,
            waiting: VecDeque::new(),
            waiting_left: 0,
            heard: VecDeque::new(),
            heard_count: 0,
            now: 0,
            log: VecDeque::new(),
            frames: 0,
            answered: 0,
            resets: 0,
            refused: 0,
        }
    }

    pub fn profile(&self) -> ScpProfile {
        self.profile
    }

    /// Chip states since it was built: the time base of [`Sent::at`] and [`Heard::at`].
    pub fn now(&self) -> u64 {
        self.now
    }

    /// The same controller on a new machine: its profile and its bus, nothing else.
    pub fn rebuilt(&self) -> Controller {
        let mut c = Controller::new(self.profile);
        c.nodes = self.nodes.clone();
        c
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Puts `node` on the bus in place of any node of its name; false when the bus is full.
    pub fn set_node(&mut self, node: Node) -> bool {
        self.nodes.retain(|n| n.name != node.name);
        if self.nodes.len() >= MAX_NODES {
            return false;
        }
        self.nodes.push(node);
        true
    }

    pub fn remove_node(&mut self, name: &str) {
        self.nodes.retain(|n| n.name != name);
    }

    /// The module's reset or power-up, and the chip's own reset command: registers, buffers and
    /// the frame on the bus are gone (the strategy writes its whole configuration again after the
    /// command). The bus, the log and the counts stay.
    pub fn reset(&mut self) {
        self.selected = 0;
        self.writing = false;
        self.regs = [0; 0x80];
        self.tx_start = None;
        self.response = [0; MAX_RESPONSE];
        self.status = 0;
        self.status_seen = 0;
        self.error = 0;
        self.in_flight = None;
        self.rx.clear();
        self.rx_data = 0;
        self.int = false;
        self.resets += 1;
    }

    /// A frame another node sent, as it is on the wire less its checksum: the type byte, the
    /// target, the sender, then the data. The chip passes it when the target is its node address
    /// ([`reg::NODE`], a physical frame) or one of its functional addresses ([`reg::FUNCTIONS`]),
    /// and queues the match index (0 the node address, n + 1 the n-th functional register), the
    /// sender and the data (INFERENCE from the strategies' receive dispatch: the first byte
    /// indexes a handler table, the second is used as the target of the answer, and no handler
    /// sees a type byte or a target). False when it is not for this node or the FIFO is full.
    pub fn receive_wire(&mut self, wire: &[u8]) -> bool {
        self.pass_wire(wire).is_some()
    }

    /// [`Controller::receive_wire`], giving the match index the frame was queued under.
    fn pass_wire(&mut self, wire: &[u8]) -> Option<u8> {
        let index = self.match_index(wire)?;
        let mut entry = vec![index];
        entry.extend_from_slice(&wire[2..]);
        self.receive(&entry).then_some(index)
    }

    /// The match index of a wire frame under the filters as the strategy has set them; `None`
    /// for a frame that is not for this node. A chip with no node address written (after a
    /// reset) passes no physical frame, and address 0 names no function.
    fn match_index(&self, wire: &[u8]) -> Option<u8> {
        let [kind, target, rest @ ..] = wire else { return None };
        if rest.is_empty() || *target == 0 {
            return None;
        }
        if kind & HEADER_PHYSICAL != 0 {
            (self.regs[reg::NODE as usize] == *target).then_some(0)
        } else {
            (reg::FUNCTIONS.start..reg::FUNCTIONS.end).position(|r| self.regs[r as usize] == *target).map(|n| n as u8 + 1)
        }
    }

    /// A frame a node on the bus sends (type, target, sender, data; no checksum): it waits for
    /// the bus, lasts its bit times and then meets the chip's filters, with the outcome in
    /// [`Controller::heard`]. False for a frame that is not [`MIN_WIRE`] to [`MAX_WIRE`] bytes or
    /// when [`MAX_WAITING`] frames already wait.
    pub fn node_sends(&mut self, wire: &[u8]) -> bool {
        if !(MIN_WIRE..=MAX_WIRE).contains(&wire.len()) || self.waiting.len() >= MAX_WAITING {
            return false;
        }
        self.waiting.push_back(wire.to_vec());
        true
    }

    /// Frames of other nodes that have not ended yet.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// A frame another node sent that the chip's filters passed, as the receive FIFO gives it:
    /// `bytes` in order, the first and the last marked. False when the FIFO has no room.
    pub fn receive(&mut self, bytes: &[u8]) -> bool {
        if bytes.is_empty() || self.rx.len() + bytes.len() > RX_LIMIT {
            return false;
        }
        for (i, &b) in bytes.iter().enumerate() {
            let first = if i == 0 { RX_FIRST } else { 0 };
            let last = if i + 1 == bytes.len() && i > 0 { RX_LAST } else { 0 };
            self.rx.push_back((RX_ENTRY | first | last, b));
        }
        true
    }

    fn register(&self, r: u8) -> u8 {
        match r {
            r if r < reg::TX_END => self.response[r as usize],
            reg::STATUS => self.status,
            reg::ERROR => self.error,
            reg::PRESENT => PRESENT,
            reg::LINES => LINES_OK,
            r => self.regs[r as usize & 0x7F],
        }
    }

    /// A CPU read at `offset` in the window; `None` for a byte that is not the chip's.
    pub fn cpu_read(&mut self, offset: u16) -> Option<u8> {
        match offset {
            // What the address port reads is UNKNOWN (no traced strategy reads it): the silent
            // window's 0x00.
            ADDRESS_PORT => Some(0),
            DATA_PORT => {
                if self.selected == reg::STATUS {
                    self.status_seen |= self.status;
                }
                Some(self.register(self.selected))
            }
            RX_STATUS_PORT => {
                let (status, data) = self.rx.pop_front().unwrap_or((0, 0));
                self.rx_data = data;
                Some(status)
            }
            RX_DATA_PORT => Some(self.rx_data),
            _ => None,
        }
    }

    /// The same byte with no side effect.
    pub fn peek(&self, offset: u16) -> Option<u8> {
        match offset {
            ADDRESS_PORT => Some(0),
            DATA_PORT => Some(self.register(self.selected)),
            RX_STATUS_PORT => Some(self.rx.front().map_or(0, |e| e.0)),
            RX_DATA_PORT => Some(self.rx_data),
            _ => None,
        }
    }

    /// A CPU write at `offset`; false for a byte that is not the chip's.
    pub fn cpu_write(&mut self, offset: u16, v: u8, states_per_second: u64) -> bool {
        match offset {
            ADDRESS_PORT => {
                match v {
                    ACK_STATUS => {
                        self.status &= !self.status_seen;
                        self.status_seen = 0;
                        // An event that came after the read still needs its interrupt.
                        self.int |= self.status != 0;
                    }
                    ACK_ERROR => self.error = 0,
                    _ => {}
                }
                self.selected = v & 0x7F;
                self.writing = v & 0x80 != 0;
                if self.writing && self.selected < reg::TX_END {
                    self.tx_start = Some(self.selected);
                }
                true
            }
            DATA_PORT => {
                if self.writing {
                    let r = self.selected;
                    self.regs[r as usize] = v;
                    match r {
                        reg::SEND => self.send(states_per_second),
                        reg::CONTROL if v & CONTROL_RESET != 0 => self.reset(),
                        _ => {}
                    }
                    if self.writing {
                        self.selected = (r + 1) & 0x7F;
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Machine states a frame of `written` bytes and its `reply` take on the bus: start of frame
    /// (two bit times), the bytes with the node address and the CRC the chip adds, end of data
    /// (two), the in-frame response with its CRC, end of frame (three). INFERENCE: SAE J1850
    /// PWM's frame; the strategy decides none of it.
    fn frame_states(&self, written: usize, reply: usize, states_per_second: u64) -> u64 {
        let bits = 2 + 8 * (written as u64 + 2) + 2 + if reply > 0 { 8 * (reply as u64 + 1) } else { 0 } + 3;
        (bits * states_per_second / u64::from(self.profile.bit_rate.max(1))).max(1)
    }

    fn send(&mut self, states_per_second: u64) {
        let Some(start) = self.tx_start.take().filter(|_| self.in_flight.is_none()) else {
            self.refused += 1;
            return;
        };
        let bytes = self.regs[start as usize..reg::TX_END as usize].to_vec();
        let (reply, by) = self.nodes.iter().find_map(|n| n.reply_to(&bytes).map(|r| (r[..r.len().min(MAX_RESPONSE)].to_vec(), Some(n.name.clone())))).unwrap_or_default();
        self.frames += 1;
        if !reply.is_empty() {
            self.answered += 1;
        }
        if self.log.len() >= LOG_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(Sent { at: self.now, source: self.regs[reg::NODE as usize], bytes: bytes.clone(), reply: reply.clone(), by });
        self.in_flight = Some(InFlight { states_left: self.frame_states(bytes.len(), reply.len(), states_per_second), reply });
    }

    /// `states` machine states pass with the module unpowered: the chip's count keeps the machine's
    /// time (so its frames' times stay true across a key-off); no frame moves.
    pub fn idle(&mut self, states: u64) {
        self.now += states;
    }

    /// `states` machine states pass at `states_per_second`; true when the INT line has an event
    /// to raise. One frame is on the bus at a time: another node's frame that has started ends
    /// before the chip's own goes out, and one that waits starts when the bus is free.
    pub fn advance(&mut self, states: u64, states_per_second: u64) -> bool {
        self.now += states;
        if self.waiting_left > 0 {
            if self.waiting_left > states {
                self.waiting_left -= states;
            } else {
                self.waiting_left = 0;
                let wire = self.waiting.pop_front().expect("a frame on the bus");
                let index = self.pass_wire(&wire);
                if self.heard.len() >= HEARD_LIMIT {
                    self.heard.pop_front();
                }
                self.heard.push_back(Heard { at: self.now, wire, index, frames: self.frames });
                self.heard_count += 1;
            }
        } else if let Some(f) = self.in_flight.as_mut() {
            if f.states_left > states {
                f.states_left -= states;
            } else {
                let f = self.in_flight.take().expect("checked");
                if f.reply.is_empty() {
                    self.status |= STATUS_UNANSWERED;
                } else {
                    self.response = [0; MAX_RESPONSE];
                    self.response[..f.reply.len()].copy_from_slice(&f.reply);
                    self.status |= STATUS_ANSWERED;
                }
                self.int = true;
            }
        } else if let Some(w) = self.waiting.front() {
            // The sender is in the frame already, so one byte less than a frame the chip writes;
            // the chip acknowledges in-frame a frame its filters pass.
            let ack = usize::from(self.match_index(w).is_some());
            self.waiting_left = self.frame_states(w.len() - 1, ack, states_per_second);
        }
        std::mem::take(&mut self.int)
    }
}

/// The name of a tester's node on the bus ([`Controller::request`]).
pub const TESTER: &str = "tester";
/// A tester's node address where the request names none: SAE J1979's external test equipment
/// address on J1850 PWM (the standard's; the traced strategies answer whoever asked).
pub const TESTER_ADDRESS: u8 = 0xF1;
/// The type bytes of a request where it names none: a functional request as SAE J1979 sends it
/// on J1850 PWM (priority 3, in-frame response, functional), and a node-to-node frame of the type
/// the traced strategies' physical answers use (priority 6, in-frame response, physical).
pub const FUNCTIONAL_TYPE: u8 = 0x61;
pub const PHYSICAL_TYPE: u8 = 0xC4;
/// The data bytes of a request: at least the mode, at most what [`MAX_WIRE`] leaves.
pub const MAX_REQUEST_DATA: usize = MAX_WIRE - 3;

/// Who a tester's request is sent to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A function address, heard by every node that listens to it.
    Functional(u8),
    /// One node's address.
    Physical(u8),
}

/// A request a tester sends: a diagnostic mode and its arguments to a function or a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub target: Target,
    /// The frame's type byte; `None`: [`FUNCTIONAL_TYPE`] or [`PHYSICAL_TYPE`] by the target.
    pub kind: Option<u8>,
    /// The tester's node address.
    pub source: u8,
    /// The function addresses whose frames the tester acknowledges besides those sent to its
    /// own address (the function a functional request is answered on).
    pub listen: Vec<u8>,
    /// The mode byte and its arguments.
    pub data: Vec<u8>,
}

/// Why a request is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestError {
    /// The data is empty or longer than [`MAX_REQUEST_DATA`].
    Data(usize),
    /// The type byte's physical bit does not fit the target.
    Kind(u8),
    /// More than [`MAX_RESPONSE`] functions to listen to.
    Listen(usize),
    /// [`MAX_NODES`] other nodes are on the bus.
    BusFull,
    /// [`MAX_WAITING`] frames already wait for the bus.
    Busy,
}

impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestError::Data(n) => write!(f, "data must hold 1-{MAX_REQUEST_DATA} bytes (the mode and its arguments), not {n}"),
            RequestError::Kind(k) => write!(f, "type byte 0x{k:02X}: bit 2 must be set for a physical target and clear for a functional one"),
            RequestError::Listen(n) => write!(f, "listen must hold at most {MAX_RESPONSE} functions, not {n}"),
            RequestError::BusFull => write!(f, "the bus has {MAX_NODES} nodes already"),
            RequestError::Busy => write!(f, "{MAX_WAITING} frames already wait for the bus"),
        }
    }
}

impl std::error::Error for RequestError {}

impl Request {
    /// A request with the default type byte and tester address, listening to nothing more.
    pub fn new(target: Target, data: &[u8]) -> Request {
        Request { target, kind: None, source: TESTER_ADDRESS, listen: Vec::new(), data: data.to_vec() }
    }

    /// The frame less its checksum: type, target, sender, data.
    pub fn wire(&self) -> Result<Vec<u8>, RequestError> {
        if self.data.is_empty() || self.data.len() > MAX_REQUEST_DATA {
            return Err(RequestError::Data(self.data.len()));
        }
        if self.listen.len() > MAX_RESPONSE {
            return Err(RequestError::Listen(self.listen.len()));
        }
        let (physical, target) = match self.target {
            Target::Functional(t) => (false, t),
            Target::Physical(t) => (true, t),
        };
        let kind = self.kind.unwrap_or(if physical { PHYSICAL_TYPE } else { FUNCTIONAL_TYPE });
        if (kind & HEADER_PHYSICAL != 0) != physical {
            return Err(RequestError::Kind(kind));
        }
        let mut w = vec![kind, target, self.source];
        w.extend_from_slice(&self.data);
        Ok(w)
    }
}

/// The last request a tester sent and what came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchange {
    /// The request as the chip met it; `None` while it waits for the bus or is on it.
    pub request: Option<Heard>,
    /// The strategy's frames since then that the tester acknowledged, oldest first.
    pub responses: Vec<Sent>,
    /// Its other frames since then.
    pub others: usize,
}

impl Sent {
    /// The frame's data: what follows the two bytes of its header.
    pub fn data(&self) -> &[u8] {
        &self.bytes[self.bytes.len().min(2)..]
    }
}

impl Controller {
    /// A tester on the bus sends `request`: its node ([`TESTER`]) is put on the bus, listening as
    /// the request says, and the frame queued ([`Controller::node_sends`]). The node stays on
    /// the bus (a tool left plugged in) until [`Controller::remove_node`].
    pub fn request(&mut self, request: &Request) -> Result<(), RequestError> {
        let wire = request.wire()?;
        if self.waiting.len() >= MAX_WAITING {
            return Err(RequestError::Busy);
        }
        if !self.set_node(Node::listening(TESTER, request.source, &request.listen)) {
            return Err(RequestError::BusFull);
        }
        self.node_sends(&wire);
        Ok(())
    }

    /// The tester's last request and the frames it has acknowledged since; `None` when no node
    /// has sent a frame.
    pub fn exchange(&self) -> Option<Exchange> {
        if self.waiting.is_empty() {
            let request = self.heard.back()?;
            let first = self.frames - self.log.len() as u64;
            let since = self.log.iter().enumerate().filter(|(i, _)| first + *i as u64 >= request.frames).map(|(_, s)| s);
            let (responses, others): (Vec<&Sent>, Vec<&Sent>) = since.partition(|s| s.by.as_deref() == Some(TESTER));
            Some(Exchange { request: Some(request.clone()), responses: responses.into_iter().cloned().collect(), others: others.len() })
        } else {
            Some(Exchange { request: None, responses: Vec::new(), others: 0 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPS: u64 = 6_000_000;

    fn write(c: &mut Controller, r: u8, v: u8) {
        c.cpu_write(ADDRESS_PORT, r | 0x80, SPS);
        c.cpu_write(DATA_PORT, v, SPS);
    }

    fn read(c: &mut Controller, r: u8) -> u8 {
        c.cpu_write(ADDRESS_PORT, r, SPS);
        c.cpu_read(DATA_PORT).unwrap()
    }

    fn send(c: &mut Controller, frame: &[u8]) {
        c.cpu_write(ADDRESS_PORT, 0x80 | (reg::TX_END - frame.len() as u8), SPS);
        for &b in frame {
            c.cpu_write(DATA_PORT, b, SPS);
        }
        write(c, reg::SEND, 0);
    }

    /// States until the INT line has an event, at most a second.
    fn until_int(c: &mut Controller) -> Option<u64> {
        (1..=SPS / 100).find(|_| c.advance(100, SPS)).map(|n| n * 100)
    }

    #[test]
    fn registers_read_back_and_the_chip_reads_present() {
        let mut c = Controller::new(ScpProfile::default());
        assert_eq!(read(&mut c, reg::PRESENT), PRESENT);
        write(&mut c, 0x50, 0x10);
        assert_eq!(read(&mut c, 0x50), 0x10);
        write(&mut c, reg::CONTROL, CONTROL_RESET);
        assert_eq!((read(&mut c, 0x50), read(&mut c, reg::PRESENT), c.resets), (0, PRESENT, 1), "the reset command clears the configuration");
        assert_eq!(c.cpu_read(0x1F), None, "not the chip's byte");
    }

    /// The CCAQA and ABAR0 probe: after the configuration, register 0x53 has bits 4-6 set, and a
    /// write does not change what it reads.
    #[test]
    fn the_line_register_reads_its_three_bits() {
        let mut c = Controller::new(ScpProfile::default());
        assert_eq!(read(&mut c, reg::LINES) & 0x70, 0x70);
        write(&mut c, reg::LINES, 0x00);
        write(&mut c, reg::CONTROL, CONTROL_RESET);
        assert_eq!(read(&mut c, reg::LINES), LINES_OK);
    }

    #[test]
    fn an_answered_frame_sets_bit_7_and_gives_the_response() {
        let mut c = Controller::new(ScpProfile::default());
        c.set_node(Node::answering("key", &[0x43, 0x97], Some(0x7F)));
        send(&mut c, &[0x43, 0x97]);
        assert_eq!(read(&mut c, reg::STATUS), 0, "on the bus");
        // 2 + 8 * 4 + 2 + 8 * 2 + 3 = 55 bit times of 6,000,000 / 41,600 states.
        let t = until_int(&mut c).expect("an interrupt");
        assert!((7900..=8000).contains(&t), "{t} states");
        assert_eq!(read(&mut c, reg::STATUS), STATUS_ANSWERED);
        c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        assert_eq!((read(&mut c, reg::STATUS), read(&mut c, reg::RESPONSE)), (0, 0x7F));
        assert_eq!((c.frames, c.answered), (1, 1));
        assert_eq!(c.log.back().map(|s| (s.bytes.clone(), s.reply.clone(), s.by.clone())), Some((vec![0x43, 0x97], vec![0x7F], Some("key".into()))));
    }

    #[test]
    fn an_unanswered_frame_ends_without_bit_7() {
        let mut c = Controller::new(ScpProfile::default());
        c.set_node(Node::answering("key", &[0x43, 0x97], None));
        send(&mut c, &[0x43, 0x97]);
        send(&mut c, &[0x41, 0x93, 1, 2]);
        assert_eq!(c.refused, 1, "one frame at a time");
        assert!(until_int(&mut c).is_some());
        assert_eq!(read(&mut c, reg::STATUS), STATUS_UNANSWERED);
        // A frame of four bytes takes its length from where it was written.
        c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        send(&mut c, &[0x41, 0x93, 1, 2]);
        assert_eq!(c.log.back().map(|s| s.bytes.clone()), Some(vec![0x41, 0x93, 1, 2]));
        write(&mut c, reg::SEND, 0);
        assert_eq!(c.refused, 2, "nothing written since the last send");
    }

    #[test]
    fn an_event_after_the_status_read_survives_the_acknowledge() {
        let mut c = Controller::new(ScpProfile::default());
        send(&mut c, &[0x41, 0x6B, 0x44]);
        assert_eq!(read(&mut c, reg::STATUS), 0);
        assert!(until_int(&mut c).is_some());
        c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        assert!(c.advance(1, SPS), "the interrupt again");
        assert_eq!(read(&mut c, reg::STATUS), STATUS_UNANSWERED);
        c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        assert!(!c.advance(1, SPS));
    }

    #[test]
    fn a_wire_frame_is_filtered_by_its_target() {
        let mut c = Controller::new(ScpProfile::default());
        write(&mut c, reg::NODE, 0x10);
        write(&mut c, 0x10, 0x6A);
        write(&mut c, 0x11, 0x93);
        assert!(!c.receive_wire(&[0xC4, 0x28, 0xF5, 0x13]), "another node's");
        assert!(!c.receive_wire(&[0x61, 0x10, 0xF5, 0x13]), "a function numbered as the node");
        assert!(c.receive_wire(&[0xC4, 0x10, 0xF5, 0x13]) && c.receive_wire(&[0x61, 0x93, 0xC0, 0xC1]));
        let mut got = Vec::new();
        while let Some(s) = c.cpu_read(RX_STATUS_PORT).filter(|s| s & RX_ENTRY != 0) {
            got.push((s & (RX_FIRST | RX_LAST), c.cpu_read(RX_DATA_PORT).unwrap()));
        }
        assert_eq!(got, [(RX_FIRST, 0), (0, 0xF5), (RX_LAST, 0x13), (RX_FIRST, 2), (0, 0xC0), (RX_LAST, 0xC1)]);
    }

    #[test]
    fn the_receive_fifo_marks_a_frame() {
        let mut c = Controller::new(ScpProfile::default());
        assert_eq!((c.cpu_read(RX_STATUS_PORT), c.cpu_read(RX_DATA_PORT)), (Some(0), Some(0)), "empty");
        assert!(c.receive(&[1, 0xF5, 0x13]));
        let mut got = Vec::new();
        while let Some(s) = c.cpu_read(RX_STATUS_PORT).filter(|s| s & RX_ENTRY != 0) {
            got.push((s & (RX_FIRST | RX_LAST), c.cpu_read(RX_DATA_PORT).unwrap()));
        }
        assert_eq!(got, [(RX_FIRST, 1), (0, 0xF5), (RX_LAST, 0x13)]);
    }

    /// The chip set up as a strategy does: its node address and two functions.
    fn configured() -> Controller {
        let mut c = Controller::new(ScpProfile::default());
        write(&mut c, reg::NODE, 0x10);
        write(&mut c, 0x10, 0x6A);
        write(&mut c, 0x11, 0x93);
        c
    }

    fn fifo(c: &mut Controller) -> Vec<u8> {
        let mut got = Vec::new();
        while c.cpu_read(RX_STATUS_PORT).is_some_and(|s| s & RX_ENTRY != 0) {
            got.push(c.cpu_read(RX_DATA_PORT).unwrap());
        }
        got
    }

    #[test]
    fn the_checksum_is_the_standards() {
        // SAE J1850's CRC over its published check patterns.
        assert_eq!(crc(&[0x00, 0x00, 0x00, 0x00]), 0x59);
        assert_eq!(crc(&[0xF2, 0x01, 0x83]), 0x37);
        assert_eq!(crc(&[0x0F, 0xAA, 0x00, 0x55]), 0x79);
        assert_eq!(crc(&[0x33, 0x22, 0x55, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]), 0xCB);
        assert_eq!(crc(&[0xFF, 0xFF, 0xFF, 0xFF]), 0x74);
    }

    #[test]
    fn a_request_is_checked_and_laid_out() {
        let r = Request::new(Target::Functional(0x6A), &[0x01, 0x0C]);
        assert_eq!(r.wire(), Ok(vec![FUNCTIONAL_TYPE, 0x6A, TESTER_ADDRESS, 0x01, 0x0C]));
        let p = Request { source: 0xF5, ..Request::new(Target::Physical(0x10), &[0x13]) };
        assert_eq!(p.wire(), Ok(vec![PHYSICAL_TYPE, 0x10, 0xF5, 0x13]));
        assert_eq!(Request::new(Target::Physical(0x10), &[]).wire(), Err(RequestError::Data(0)));
        assert_eq!(Request::new(Target::Physical(0x10), &[0; 9]).wire(), Err(RequestError::Data(9)));
        assert_eq!(Request { kind: Some(0x61), ..p.clone() }.wire(), Err(RequestError::Kind(0x61)));
        assert_eq!(Request { kind: Some(0xC4), ..r.clone() }.wire(), Err(RequestError::Kind(0xC4)));
        assert_eq!(Request { kind: Some(0x68), ..r }.wire().map(|w| w[0]), Ok(0x68));
    }

    #[test]
    fn a_testers_request_takes_its_time_on_the_bus_and_reaches_the_fifo() {
        let mut c = configured();
        c.request(&Request::new(Target::Functional(0x6A), &[0x01, 0x00])).unwrap();
        assert_eq!(c.exchange().map(|e| e.request), Some(None), "waiting for the bus");
        // 2 + 8 * 6 + 2 + 8 * 2 + 3 = 71 bit times of 6,000,000 / 41,600 states, counted from
        // the first advance.
        let mut t = 0;
        while c.waiting() > 0 && t < SPS {
            c.advance(100, SPS);
            t += 100;
        }
        assert!((10_200..=10_500).contains(&t), "{t} states");
        assert_eq!(fifo(&mut c), [1, TESTER_ADDRESS, 0x01, 0x00], "the match index, the sender and the data");
        let heard = c.exchange().unwrap().request.expect("heard");
        assert_eq!((heard.index, heard.wire.as_slice(), heard.frames), (Some(1), &[0x61, 0x6A, 0xF1, 0x01, 0x00][..], 0));
    }

    #[test]
    fn a_request_to_another_node_is_heard_and_not_passed() {
        let mut c = configured();
        c.request(&Request::new(Target::Physical(0x28), &[0x13])).unwrap();
        c.request(&Request::new(Target::Physical(0x10), &[0x13])).unwrap();
        for _ in 0..400 {
            c.advance(100, SPS);
        }
        assert_eq!(c.heard.iter().map(|h| h.index).collect::<Vec<_>>(), [None, Some(0)]);
        assert_eq!(fifo(&mut c), [0, TESTER_ADDRESS, 0x13]);
        // A chip that was reset has no address: it passes nothing.
        write(&mut c, reg::CONTROL, CONTROL_RESET);
        c.request(&Request::new(Target::Physical(0x10), &[0x13])).unwrap();
        for _ in 0..200 {
            c.advance(100, SPS);
        }
        assert_eq!((c.heard.back().map(|h| h.index), c.heard_count), (Some(None), 3));
    }

    #[test]
    fn the_tester_acknowledges_its_answers_and_the_exchange_pairs_them() {
        let mut c = configured();
        send(&mut c, &[0x41, 0x93, 0x81, 0x7F]);
        assert!(until_int(&mut c).is_some());
        assert_eq!(read(&mut c, reg::STATUS), STATUS_UNANSWERED, "no tester yet");
        c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        c.request(&Request { listen: vec![0x6B], ..Request::new(Target::Functional(0x6A), &[0x01, 0x00]) }).unwrap();
        while c.waiting() > 0 {
            c.advance(100, SPS);
        }
        // The functional answer, a physical one to the tester, and a frame that is neither.
        for frame in [&[0x41, 0x6B, 0x41, 0x00, 0xBF][..], &[0xC4, TESTER_ADDRESS, 0x7F, 0x13], &[0x41, 0x93, 0x81, 0x7F]] {
            send(&mut c, frame);
            assert!(until_int(&mut c).is_some());
            let want = if frame[1] == 0x93 { STATUS_UNANSWERED } else { STATUS_ANSWERED };
            assert_eq!(read(&mut c, reg::STATUS), want, "{frame:02X?}");
            c.cpu_write(ADDRESS_PORT, ACK_STATUS, SPS);
        }
        assert_eq!(read(&mut c, reg::RESPONSE), TESTER_ADDRESS, "the acknowledgement is the tester's address");
        let e = c.exchange().unwrap();
        assert_eq!(e.responses.iter().map(|s| s.data().to_vec()).collect::<Vec<_>>(), [vec![0x41, 0x00, 0xBF], vec![0x7F, 0x13]]);
        assert_eq!(e.others, 1, "the frame before the request is not counted");
        let w = e.responses[0].wire();
        assert_eq!(&w[..6], [0x41, 0x6B, 0x10, 0x41, 0x00, 0xBF], "the chip's address third");
        assert_eq!(w[6], crc(&w[..6]));
    }

    #[test]
    fn the_chips_frame_waits_for_a_frame_on_the_bus() {
        let mut c = configured();
        c.request(&Request::new(Target::Physical(0x10), &[0x3F])).unwrap();
        c.advance(100, SPS);
        send(&mut c, &[0x41, 0x6B, 0x44]);
        let t = until_int(&mut c).expect("an interrupt");
        // The request's 63 bit times less the 100 states gone, then the frame's own 47.
        assert!((15_700..=16_000).contains(&t), "{t} states");
        assert_eq!(c.heard.back().map(|h| h.frames), Some(1), "sent before the request ended");
    }

    #[test]
    fn requests_are_bounded() {
        let mut c = configured();
        let r = Request::new(Target::Physical(0x10), &[0x3F]);
        for _ in 0..MAX_WAITING {
            c.request(&r).unwrap();
        }
        assert_eq!(c.request(&r), Err(RequestError::Busy));
        assert!(!c.node_sends(&[0xC4, 0x10, 0xF1]) && !c.node_sends(&[0; MAX_WIRE + 1]));
        let mut full = configured();
        for n in 0..MAX_NODES {
            assert!(full.set_node(Node::answering(&format!("n{n}"), &[0x43, n as u8], Some(1))));
        }
        assert_eq!(full.request(&r), Err(RequestError::BusFull));
    }
}
