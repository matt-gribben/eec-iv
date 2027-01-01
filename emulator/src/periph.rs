//! 8061 on-chip peripherals: interrupt controller, master I/O timer, watchdog, A/D, HSI, HSO,
//! LSO and BIDI ports.
//!
//! SFR map (Ford Software Manual Fig 5-6; `research/03-instruction-set/technical-notes.md` §2.1):
//!   02 LSO port          03 bidirectional I/O
//!   04 A/D lo / (w) A/D command     05 A/D hi / (w) watchdog
//!   06-07 master I/O timer           08 interrupt mask   09 interrupt pending
//!   0A I/O status        0B HSI sample   0C HSI transition mask
//!   0D HSI data / (w) HSO command    0E-0F HSI time / (w) HSO time
//!
//! Citations: "SM" = EEC-IV Software Manual (Ford page, PDF page); "HWREF" = EEC-IV Custom ICs
//! Architecture Hardware Reference.  The research behind this file is in
//! `research/05-hardware-io/hsi-sti-sto.md`.  Anything not stated by Ford is marked INFERENCE.

use std::collections::VecDeque;

/// Interrupt pending/mask bit numbers (vector = 0x2010 + 2*bit).
pub mod irq {
    pub const HSO2: u8 = 0; // 0x2010
    pub const TIMER_OVF: u8 = 1; // 0x2012
    pub const AD_DONE: u8 = 2; // 0x2014
    pub const HSI_DATA: u8 = 3; // 0x2016
    pub const EXT_INT: u8 = 4; // 0x2018
    pub const HSO1: u8 = 5; // 0x201A
    pub const HSI1: u8 = 6; // 0x201C
    pub const HSI0: u8 = 7; // 0x201E

    /// HSI0 (highest), HSI1, HSO1 are the "high" priority level (Ford pocket B / eectch98 Table 14).
    pub fn is_high(bit: u8) -> bool {
        bit >= 5
    }
}

/// Master I/O timer prescale: one count per 12 machine states (HWREF 5-21: "once every twelve
/// machine states").
pub const TIMER_PRESCALE: u32 = 12;
/// Watchdog expiry window in machine states (Ford: 46,080 min .. 49,152 max). We use the max.
pub const WATCHDOG_STATES: u64 = 49_152;
/// A/D conversion time in machine states (Ford: 176).
pub const AD_STATES: u32 = 176;
/// Machine states per second with a 15 MHz crystal (3 clocks per state): the rate a machine runs
/// at unless it is given another ([`Periph::states_per_second`]).
pub const DEFAULT_STATES_PER_SECOND: u64 = 5_000_000;

/// HSI FIFO depth.  FACT (SM 5-13, PDF 245): "11x24-bit word FIFO stack" plus a separate
/// holding buffer.  Whether the total is 11 or 12 events is UNKNOWN; we hold 11 + 1.
pub const HSI_FIFO_DEPTH: usize = 11;
/// HSO command file depth.  FACT (SM 5-17, PDF 249): "a 12x24-bit word output command file".
pub const HSO_CAM_DEPTH: usize = 12;

/// I/O status (0x0A) bits.  FACT (SM Table 5-3, 5-9, PDF 241).
pub const IOS_HSO_FULL: u8 = 0x01;
pub const IOS_HSI_OVF: u8 = 0x02;
pub const IOS_HSI_READY: u8 = 0x04;
pub const IOS_AD_READY: u8 = 0x08;
pub const IOS_IN_SERVICE: u8 = 0x10;
pub const IOS_LEVEL_HIGH: u8 = 0x20;
/// Bits 6-7 always read as one (SM 5-8, PDF 240).
pub const IOS_ALWAYS_ONE: u8 = 0xC0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HsoEntry {
    pub time: u16,
    pub cmd: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HsoEvent {
    pub time: u16,
    pub cmd: u8,
    pub state: u64,
}

impl HsoEvent {
    /// The channel (or 8065 code) the command drives and the level it sets, by the processor
    /// that wrote it (D5): the 8061 byte is channel = cmd & 0x0F, level = cmd & 0x10; the 8065
    /// byte is code = cmd & 0x1F, level (S/R) = cmd & 0x20 (HWREF Table 6-11).
    pub fn pin(&self, kind: crate::cpu::CpuKind) -> (u8, bool) {
        match kind {
            crate::cpu::CpuKind::I8061 => (self.cmd & 0x0F, self.cmd & 0x10 != 0),
            crate::cpu::CpuKind::I8065 => (self.cmd & 0x1F, self.cmd & 0x20 != 0),
        }
    }
}

/// One HSI capture: its data byte (on an 8061 the state of all 8 pins; on an 8065 per channel
/// as its mask and edge mode say, [`crate::periph65::Hsi65::edge`]) and the master-timer tag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HsiEvent {
    pub pins: u8,
    pub time: u16,
}

/// One HSO output pin (channels 0-9) as seen from outside: when it last went high and low, and
/// totals. States are the machine state at which the timer reached the command's time, so
/// differences are exact to the 2.4 us timer tick (a harness can measure pulse widths and edge
/// timing without the capped event log).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HsoPinRecord {
    pub last_set: u64,
    pub last_clear: u64,
    /// Low-to-high transitions.
    pub sets: u64,
    /// High-to-low transitions.
    pub clears: u64,
    /// Total machine states spent high, up to `last_clear`.
    pub high_states: u64,
}

/// Edges kept per HSO channel in [`HsoEdgeRing`].
pub const HSO_EDGE_RING: usize = 32;

/// One change of an HSO output pin: the machine state of the timer match and the new level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HsoEdge {
    pub state: u64,
    pub high: bool,
}

/// The latest [`HSO_EDGE_RING`] edges of one HSO output pin, oldest overwritten first. `total`
/// counts every edge ever pushed, so a reader can keep a cursor and tell when edges it has not
/// read were overwritten. A plant measures pulse widths and overlaps from it (the EDIS SAW read
/// window); [`HsoPinRecord`] only holds the latest pulse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HsoEdgeRing {
    edges: [HsoEdge; HSO_EDGE_RING],
    total: u64,
}

impl Default for HsoEdgeRing {
    fn default() -> Self {
        HsoEdgeRing { edges: [HsoEdge::default(); HSO_EDGE_RING], total: 0 }
    }
}

impl HsoEdgeRing {
    pub fn push(&mut self, e: HsoEdge) {
        self.edges[(self.total % HSO_EDGE_RING as u64) as usize] = e;
        self.total += 1;
    }

    /// Edges pushed since the ring was made (including those overwritten).
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Edges still held, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = HsoEdge> + '_ {
        self.recent(HSO_EDGE_RING)
    }

    /// Up to the last `n` applied transitions, still in chronological order.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = HsoEdge> + '_ {
        let held = self.total.min(n.min(HSO_EDGE_RING) as u64);
        (self.total - held..self.total).map(move |i| self.edges[(i % HSO_EDGE_RING as u64) as usize])
    }

    /// Frequency (in edges' rising-to-rising cycles per machine state) and duty (0-1) over the
    /// held edges, if at least one whole cycle (two rising edges) lies in `(now - window, now]`
    /// and the last edge is inside it; `None` for a pin at rest. Multiply the frequency by the
    /// machine states per second for Hz.
    pub fn rate(&self, now: u64, window: u64) -> Option<(f64, f64)> {
        let from = now.saturating_sub(window);
        let last = self.iter().last()?;
        if last.state <= from {
            return None;
        }
        let (mut first, mut end, mut count) = (0u64, 0u64, 0usize);
        for e in self.iter() {
            if e.high && e.state > from && e.state <= now {
                if count == 0 {
                    first = e.state;
                }
                end = e.state;
                count += 1;
            }
        }
        if count < 2 || end <= first {
            return None;
        }
        let span = end - first;
        let (high, _) = self.high_between(first, end);
        Some(((count - 1) as f64 / span as f64, high as f64 / span as f64))
    }

    /// Machine states between the last two rising edges held, the pin's latest period; `None`
    /// before its second rise.
    pub fn last_period(&self) -> Option<u64> {
        let mut rises = self.iter().filter(|e| e.high).map(|e| e.state);
        let (mut a, mut b) = (None, None);
        for r in rises.by_ref() {
            (a, b) = (b, Some(r));
        }
        Some(b?.saturating_sub(a?))
    }

    /// Whether every edge since the ring was made is still held.
    pub fn complete(&self) -> bool {
        self.total <= HSO_EDGE_RING as u64
    }

    /// Machine states the pin was high in `(from, to]`, and whether the ring still held every
    /// edge needed to know it (false if older edges were overwritten and the level at `from` is
    /// therefore a guess). The pin is taken as low before its first edge.
    pub fn high_between(&self, from: u64, to: u64) -> (u64, bool) {
        self.high_in(from, to, false)
    }

    /// As [`HsoEdgeRing::high_between`], but a rising edge inside the window starts the count
    /// again: the high time of the window's last pulse only.
    pub fn last_high_between(&self, from: u64, to: u64) -> (u64, bool) {
        self.high_in(from, to, true)
    }

    fn high_in(&self, from: u64, to: u64, restart: bool) -> (u64, bool) {
        if to <= from {
            return (0, true);
        }
        let mut level = false;
        let mut known = self.complete();
        let mut t = from;
        let mut high = 0;
        for e in self.iter() {
            if e.state <= from {
                level = e.high;
                known = true;
                continue;
            }
            if e.state > to {
                break;
            }
            if level {
                high += e.state - t;
            }
            if restart && e.high && !level {
                high = 0;
            }
            t = e.state;
            level = e.high;
        }
        if level {
            high += to - t;
        }
        (high, known)
    }
}

/// A change of the LSO latch (SFR 0x02), stamped with the machine-state count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortChange {
    pub state: u64,
    pub value: u8,
}

#[derive(Clone)]
pub struct Periph {
    /// LSO latch (SFR 0x02).  FACT (SM 5-22, PDF 254): "When a bit is set to "1", the
    /// corresponding output is set high"; reset clears it.
    pub lso: u8,
    /// Every change of the LSO latch (STO is bit 5 on A9L), up to `lso_log_limit` entries.
    pub lso_log: Vec<PortChange>,
    pub lso_log_limit: usize,
    /// Machine state of the first LSO change dropped because `lso_log` was full.  Decoding past
    /// this point would be wrong, so decoders stop here.
    pub lso_log_truncated_at: Option<u64>,
    /// BIDI latch as written (SFR 0x03).  Only bits 0-1 drive pins (SM 5-21, PDF 252-253); the
    /// whole byte is kept because strategies write their full output image here.
    pub bidir_out: u8,
    /// Externally driven levels for the two BIDI pins (harness input; open = 1).
    pub bidir_in: u8,

    pub timer: u16,
    prescale: u32,

    pub int_mask: u8,
    pub int_pending: u8,
    /// Stack of priority levels currently in service (true = high).  8061 tracks this in
    /// I/O status b4/b5; RETI pops it.  INFERENCE: modelled as a stack to allow high-in-low nesting.
    in_service: Vec<bool>,
    /// Stored I/O status bits that are not computed live (b3 A/D ready).
    pub io_status: u8,
    /// Software writes to 0x0A (they cannot change status conditions; SM 5-8).
    pub io_status_writes: u64,

    // A/D
    /// Harness input per channel, 10-bit.  Channels 13-15 are not converted: they read analog
    /// ground (SM A/D channel table), so entries 13-15 are ignored.
    pub ad_inputs: [u16; 16],
    /// Channels 13-15 that convert their input, bit n = channel n. None on an 8061, whose
    /// converter reads analog ground there (FACT). An 8065 strategy can read them as inputs
    /// (RUTH's intake-runner and purge monitors on 13 and 15: research `r9-inputs.md` sections 1
    /// and 2), so on an 8065 a channel converts once the plant or the host drives it
    /// ([`crate::ledger::AnalogIn::put`], the session's `set_ad`) and reads 0 until then.
    pub ad_wide: u16,
    /// A channel held at fixed counts whatever `ad_inputs` says (channel, counts): a switch on an
    /// analog line, such as a self-test input grounded on an A/D channel the plant also drives.
    pub ad_hold: Option<(u8, u16)>,
    /// Wire faults on the A/D inputs ([`crate::faults`]): forced counts by channel and window,
    /// applied last at every conversion, so they hold whatever drives the input. Wiring is
    /// outside the chip: a reset leaves them.
    pub ad_faults: crate::faults::Forces,
    ad_channel: u8,
    ad_busy: u32,
    ad_result: u16,

    // Watchdog
    pub watchdog_enabled: bool,
    wd_age: u64,
    pub watchdog_expired: bool,
    pub watchdog_kicks: u64,

    // HSI
    /// Pin levels driven by the harness (bit n = HSIn, 1 = high).  Change with [`Periph::set_hsi_pins`].
    hsi_pins: u8,
    pub hsi_mask: u8,
    hsi_fifo: VecDeque<HsiEvent>,
    /// The data holding register (SFRs 0x0D-0x0F). Not an `Option`: like the hardware register it
    /// keeps its last contents when empty, and reads of 0x0D-0x0F still return them.
    hsi_hold: HsiEvent,
    /// The holding register holds an unread capture: I/O status bit 2 (HSI ready). A read of 0x0D
    /// clears it and moves the next capture in from the FIFO.
    hsi_hold_valid: bool,
    /// Captures dropped because the FIFO was full.
    pub hsi_lost: u64,
    /// Total captures accepted into the FIFO.
    pub hsi_captures: u64,
    /// Square-wave generators per HSI pin: half period in machine states (0 = off).
    /// Private so that `hsi_square_next` and `hsi_square_active` can never be left stale; use
    /// `set_hsi_square_wave`.
    hsi_square_half: [u64; 8],
    hsi_square_next: [u64; 8],
    /// Bitmask of active square-wave / pulse generators (bit `i` iff `hsi_square_half[i] != 0`).
    hsi_square_active: u8,
    /// A generator's low time in machine states when it differs from its high time (0 = the
    /// same as `hsi_square_half`, a square wave): a pulse train low for this long, high for the
    /// half period (`set_hsi_pulse_wave`).
    hsi_square_low: [u64; 8],
    /// HSI0/HSI1 interrupt edges.  FACT (SM Table 5-5, 5-27): "transition in either direction";
    /// HWREF 5-3.11.1 says "rising-edge".  UNKNOWN which is right; default both edges.
    pub hsi_irq_rising_only: bool,
    /// Harness-scheduled HSI edges (machine state, pin, level), in state order.  Each fires with
    /// the timer value at its scheduled state, like the square-wave generators.
    hsi_schedule: VecDeque<(u64, u8, bool)>,

    // HSO
    hso_time_latch: u16,
    /// A command written while the file was full waits in the holding register.  FACT (SM
    /// Table 5-3 b0 "HSO stack or holding buffer full"); a further write overwrites it.
    hso_hold_cmd: Option<u8>,
    pub hso_cam: Vec<HsoEntry>,
    /// HSO commands executed (`hso_log` is capped; this is not).
    pub hso_fired: u64,
    pub hso_log: Vec<HsoEvent>,
    pub hso_log_limit: usize,
    /// Scheduled HSI edges as they were applied to the pins (machine state, pin, level), when
    /// `Some`. Off by default; tests turn it on to pin the plant's input trace.
    pub hsi_edge_log: Option<Vec<(u64, u8, bool)>>,
    pub hso_overflows: u64,
    /// HSO output pins for channels 0-9 (bit n = channel n).
    pub hso_pins: u16,
    /// Per-channel record of the HSO output pins 0-9.
    pub hso_records: [HsoPinRecord; 10],
    /// Per-channel history of the latest HSO pin edges (bounded).
    pub hso_edges: [HsoEdgeRing; 10],
    /// Per-pin history of the latest HSI input edges (bounded), whatever drove them: the
    /// harness, a generator or the schedule. A display reads rates from it ([`HsoEdgeRing::rate`]).
    pub hsi_edges: [HsoEdgeRing; 8],
    /// The machine is an 8065: HSI edges go to [`Periph::hsi_capture_queue`] for its own HSI
    /// unit (D3), not to the 8061 FIFO.
    pub capture_8065: bool,
    /// HSI edges waiting for the 8065's HSI unit: (new levels, changed pins, machine state).
    pub hsi_capture_queue: Vec<(u8, u8, u64)>,

    pub states: u64,
    /// Machine states per emulated second: the crystal's rate (a third of its frequency). It
    /// converts states to world time (seconds, rpm, Hz) and back; the ROM's behaviour in states
    /// does not depend on it. [`DEFAULT_STATES_PER_SECOND`] unless set; a reset keeps it.
    pub states_per_second: u64,

    /// Tool switch, not hardware: while set, no interrupt is ever taken (pending bits still
    /// collect). The strategy-identity sandbox (`identity::call_arguments`) sets it so that a
    /// callee's `ret` is never followed by an interrupt entry in the same step. Reset leaves it.
    pub irq_blocked: bool,

    /// The CART serial port on the companion chip, when attached ([`crate::Bus::attach_cart`]).
    /// `None` by default: the 0x0900 window is then plain RAM. It is ticked with the peripherals
    /// and drives the external interrupt (`cart.rs`).
    pub cart: Option<Box<crate::cart::Cart>>,
}

impl Periph {
    pub fn new() -> Periph {
        let mut p = Periph {
            lso: 0,
            lso_log: Vec::new(),
            lso_log_limit: 100_000,
            lso_log_truncated_at: None,
            bidir_out: 0,
            bidir_in: 0xFF,
            timer: 0,
            prescale: 0,
            int_mask: 0,
            int_pending: 0,
            in_service: Vec::new(),
            io_status: IOS_AD_READY,
            io_status_writes: 0,
            ad_inputs: [0x200; 16],
            ad_wide: 0,
            ad_hold: None,
            ad_faults: crate::faults::Forces::default(),
            ad_channel: 0,
            ad_busy: 0,
            ad_result: 0,
            watchdog_enabled: true,
            wd_age: 0,
            watchdog_expired: false,
            watchdog_kicks: 0,
            hsi_pins: 0xFF,
            hsi_mask: 0,
            hsi_fifo: VecDeque::with_capacity(HSI_FIFO_DEPTH),
            hsi_hold: HsiEvent::default(),
            hsi_hold_valid: false,
            hsi_lost: 0,
            hsi_captures: 0,
            hsi_square_half: [0; 8],
            hsi_square_next: [0; 8],
            hsi_square_active: 0,
            hsi_square_low: [0; 8],
            hsi_irq_rising_only: false,
            hsi_schedule: VecDeque::new(),
            hso_time_latch: 0,
            hso_hold_cmd: None,
            hso_cam: Vec::new(),
            hso_fired: 0,
            hso_log: Vec::new(),
            hso_log_limit: 10_000,
            hsi_edge_log: None,
            hso_overflows: 0,
            hso_pins: 0,
            hso_records: [HsoPinRecord::default(); 10],
            hso_edges: [HsoEdgeRing::default(); 10],
            hsi_edges: [HsoEdgeRing::default(); 8],
            capture_8065: false,
            hsi_capture_queue: Vec::new(),
            states: 0,
            states_per_second: DEFAULT_STATES_PER_SECOND,
            irq_blocked: false,
            cart: None,
        };
        p.reset();
        p
    }

    /// Reset as on the RESET pin (keeps harness inputs, generators and logs).
    /// FACT (SM Table 5-7, 5-35, PDF 267): LSO cleared; BIDI outputs low; I/O status 11001000;
    /// HSI FIFO emptied, transition mask and holding registers cleared; HSO output pins low.
    /// The interrupt mask and pending registers are "Not Cleared" by Ford, so a reset keeps them; `new()` (power-on)
    /// starts them at 0.  A9L clears them itself (@20f0, @20fe).
    pub fn reset(&mut self) {
        self.set_lso(0);
        self.bidir_out = 0;
        self.timer = 0;
        self.prescale = 0;
        self.in_service.clear();
        self.io_status = IOS_AD_READY;
        self.ad_busy = 0;
        self.wd_age = 0;
        self.watchdog_expired = false;
        self.hsi_mask = 0;
        self.hsi_fifo.clear();
        self.hsi_hold = HsiEvent::default();
        self.hsi_hold_valid = false;
        self.hso_cam.clear();
        self.hso_hold_cmd = None;
        self.hso_time_latch = 0;
        // Reset drives the HSO pins low: close any pulse in progress.
        for ch in 0..10u8 {
            self.set_hso_pin(ch, false, self.states);
        }
        // HSI pin levels, square-wave generators and scheduled edges are outside the chip: a
        // reset leaves them alone.
        // The CART is on the companion chip; its reset choice is documented at
        // `Cart::hardware_reset`.
        if let Some(c) = self.cart.as_deref_mut() {
            c.hardware_reset();
        }
    }

    /// Live value of the I/O status register (0x0A).  FACT (SM Table 5-3): b0 HSO file full,
    /// b1 HSI FIFO holds 8 or more items, b2 HSI data available, b3 A/D done/idle, b4 in
    /// interrupt service, b5 level of the interrupt in service, b6-7 read as one.
    pub fn io_status_value(&self) -> u8 {
        let mut v = IOS_ALWAYS_ONE | (self.io_status & IOS_AD_READY);
        if self.hso_cam.len() >= HSO_CAM_DEPTH || self.hso_hold_cmd.is_some() {
            v |= IOS_HSO_FULL;
        }
        // INFERENCE: the count is of FIFO slots only, not the holding buffer (HWREF 5-25).
        if self.hsi_fifo.len() >= 8 {
            v |= IOS_HSI_OVF;
        }
        if self.hsi_hold_valid {
            v |= IOS_HSI_READY;
        }
        if let Some(&high) = self.in_service.last() {
            v |= IOS_IN_SERVICE;
            if high {
                v |= IOS_LEVEL_HIGH;
            }
        }
        v
    }

    pub fn peek_sfr(&self, addr: u8) -> u8 {
        match addr {
            0x02 => self.lso,
            // Only BIDI bits 0-1 exist; bits 2-7 read as one (SM Table 5-7 "111111XX").
            // A pin reads low if either the latch drives it low or something external does.
            0x03 => 0xFC | (self.bidir_out & self.bidir_in & 0x03),
            // FACT (A9L Read_AD @222e): low nibble = channel converted; value = (hi << 8 | lo & F0),
            // i.e. a left-justified result.  10-bit resolution assumed (Ford: 10-bit A/D) -> b7-6 used.
            0x04 => (((self.ad_result & 3) as u8) << 6) | (self.ad_channel & 0x0F),
            0x05 => (self.ad_result >> 2) as u8,
            0x06 => self.timer as u8,
            0x07 => (self.timer >> 8) as u8,
            0x08 => self.int_mask,
            0x09 => self.int_pending,
            0x0A => self.io_status_value(),
            // FACT (HWREF 5-3.7.1, PDF 79): the sample register follows all eight pins,
            // whatever the transition mask says.  The 2-16 state latency is not modelled.
            0x0B => self.hsi_pins,
            0x0C => self.hsi_mask,
            0x0D => self.hsi_hold.pins,
            0x0E => self.hsi_hold.time as u8,
            0x0F => (self.hsi_hold.time >> 8) as u8,
            _ => 0,
        }
    }

    pub fn read_sfr(&mut self, addr: u8) -> u8 {
        let v = self.peek_sfr(addr);
        if addr == 0x0D && self.hsi_hold_valid {
            // FACT (HWREF 5-3.7.4, PDF 81): "Upon reading the data holding register, bit 2 in
            // the I/O status register is cleared and the next oldest data item in the stack, if
            // any, is transferred".  SM 5-14 also says both registers must be read first;
            // INFERENCE (strong): the 0x0D read alone triggers it, because A9L's warm-reboot
            // flush loop @20f2-20f9 reads only 0x0D.
            self.hsi_hold_valid = false;
            self.hsi_transfer();
        }
        v
    }

    fn set_lso(&mut self, v: u8) {
        if v != self.lso {
            if self.lso_log.len() < self.lso_log_limit {
                self.lso_log.push(PortChange { state: self.states, value: v });
            } else if self.lso_log_truncated_at.is_none() {
                self.lso_log_truncated_at = Some(self.states);
            }
        }
        self.lso = v;
    }

    /// Empty the LSO change log (e.g. after a key cycle).
    pub fn clear_lso_log(&mut self) {
        self.lso_log.clear();
        self.lso_log_truncated_at = None;
    }

    pub fn write_sfr(&mut self, addr: u8, v: u8) {
        match addr {
            0x02 => self.set_lso(v),
            0x03 => self.bidir_out = v,
            0x04 => {
                self.ad_channel = v & 0x0F;
                self.ad_busy = AD_STATES;
                self.io_status &= !IOS_AD_READY;
            }
            0x05 => {
                // Any write to 05 services the watchdog (Ford A3; A9L does `incb R5`).
                self.wd_age = 0;
                self.watchdog_kicks += 1;
            }
            0x06 | 0x07 => {} // timer is read-only
            0x08 => self.int_mask = v,
            0x09 => self.int_pending = v,
            // FACT (SM 5-8): writes to b0-3 and b6-7 do not affect status; writing b4/b5 is
            // "not recommended".  We ignore all writes and count them.
            0x0A => self.io_status_writes += 1,
            0x0B => {} // sample register is read-only
            0x0C => self.hsi_mask = v,
            0x0D => {
                // HSO command: time must already be in 0E/0F ("write time before command").
                // FACT (SM Fig 5-9): bits 6-7 are not stored.
                if self.hso_cam.len() >= HSO_CAM_DEPTH {
                    // The holding register keeps it until a file slot frees.  The time is taken
                    // from 0E/0F when it moves into the file (they are the holding register).
                    if self.hso_hold_cmd.replace(v & 0x3F).is_some() {
                        self.hso_overflows += 1; // an earlier held command was overwritten
                    }
                } else {
                    self.hso_cam.push(HsoEntry { time: self.hso_time_latch, cmd: v & 0x3F });
                }
            }
            0x0E => self.hso_time_latch = (self.hso_time_latch & 0xFF00) | v as u16,
            0x0F => self.hso_time_latch = (self.hso_time_latch & 0x00FF) | ((v as u16) << 8),
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------- HSI

    /// Current HSI pin levels.
    pub fn hsi_pins(&self) -> u8 {
        self.hsi_pins
    }

    /// Drive the HSI pins (harness input).  Each changed pin is a transition, timed now.
    pub fn set_hsi_pins(&mut self, new: u8) {
        let (t, at) = (self.timer, self.states);
        self.set_hsi_pins_at(new, t, at);
    }

    /// As `set_hsi_pins`, for a transition that happened at machine state `at`, when the master
    /// timer read `tnow`.
    fn set_hsi_pins_at(&mut self, new: u8, tnow: u16, at: u64) {
        let changed = self.hsi_pins ^ new;
        if changed == 0 {
            return;
        }
        self.hsi_pins = new;
        for (pin, ring) in self.hsi_edges.iter_mut().enumerate() {
            if changed >> pin & 1 != 0 {
                ring.push(HsoEdge { state: at, high: new >> pin & 1 != 0 });
            }
        }
        // An 8065 takes its captures from the queue (D3): no 8061 FIFO, pending bits or transfer.
        if self.capture_8065 {
            self.hsi_capture_queue.push((new, changed, at));
            return;
        }
        // FACT (SM 5-15, PDF 247): "Any transition on HSI0 or HSI1 will set a corresponding
        // interrupt pending bit ... even if the input is disable (masked)".
        for (pin, bit) in [(0u8, irq::HSI0), (1u8, irq::HSI1)] {
            let m = 1 << pin;
            if changed & m != 0 && (!self.hsi_irq_rising_only || new & m != 0) {
                self.int_pending |= 1 << bit;
            }
        }
        // FACT (SM 5-12, PDF 244): "A transition in either direction on any one of the port's
        // eight software-enabled inputs ... allows the port to capture the state of all inputs".
        if changed & self.hsi_mask != 0 {
            // FACT (SM 5-13 / Fig 5-7): the time tag is 1-2 counts after the edge; we use +2.
            let ev = HsiEvent { pins: new, time: tnow.wrapping_add(2) };
            if self.hsi_fifo.len() >= HSI_FIFO_DEPTH {
                // FACT (HWREF PDF 80): "subsequent FIFO load requests are ignored".
                self.hsi_lost += 1;
            } else {
                self.hsi_fifo.push_back(ev);
                self.hsi_captures += 1;
            }
            self.hsi_transfer();
        }
    }

    /// Move the oldest FIFO entry into the holding registers if they are free.
    /// FACT (SM PDF 246/259): HSI data-available interrupt (bit 3) on each transfer.
    fn hsi_transfer(&mut self) {
        if !self.hsi_hold_valid {
            if let Some(ev) = self.hsi_fifo.pop_front() {
                self.hsi_hold = ev;
                self.hsi_hold_valid = true;
                self.int_pending |= 1 << irq::HSI_DATA;
            }
        }
    }

    /// Number of captures waiting (FIFO plus holding register).
    pub fn hsi_queued(&self) -> usize {
        self.hsi_fifo.len() + self.hsi_hold_valid as usize
    }

    /// Start (or stop with 0) a square wave on HSI pin `pin` with the given half period in
    /// machine states.  The first edge comes one half period from now.
    pub fn set_hsi_square_wave(&mut self, pin: u8, half_period_states: u64) {
        let i = (pin & 7) as usize;
        self.hsi_square_half[i] = half_period_states;
        self.hsi_square_low[i] = 0;
        self.hsi_square_next[i] = self.states.saturating_add(half_period_states);
        if half_period_states != 0 {
            self.hsi_square_active |= 1u8 << i;
        } else {
            self.hsi_square_active &= !(1u8 << i);
        }
    }

    /// Start (or stop with `high_states` 0) a pulse train on HSI pin `pin`: low for
    /// `low_states`, high for `high_states`, the first edge one high time from now. A low time
    /// of 0 or equal to the high time is a square wave ([`Self::set_hsi_square_wave`]).
    pub fn set_hsi_pulse_wave(&mut self, pin: u8, high_states: u64, low_states: u64) {
        self.set_hsi_square_wave(pin, high_states);
        if low_states != high_states {
            self.hsi_square_low[(pin & 7) as usize] = low_states;
        }
    }

    /// The low time (machine states) of a pulse train on HSI pin `pin`, 0 for a square wave or
    /// none.
    pub fn hsi_pulse_low(&self, pin: u8) -> u64 {
        self.hsi_square_low[(pin & 7) as usize]
    }

    /// Change the half period of a running square wave without restarting it: the next edge
    /// comes `half_period_states` after the previous one (or now, if that is already past).
    /// Starts the wave if it is off, stops it with 0.
    pub fn retune_hsi_square_wave(&mut self, pin: u8, half_period_states: u64) {
        let i = (pin & 7) as usize;
        let old = self.hsi_square_half[i];
        if old == 0 || half_period_states == 0 || self.hsi_square_low[i] != 0 {
            self.set_hsi_square_wave(pin, half_period_states);
            return;
        }
        let last_edge = self.hsi_square_next[i].saturating_sub(old);
        self.hsi_square_half[i] = half_period_states;
        self.hsi_square_next[i] = (last_edge + half_period_states).max(self.states);
    }

    /// Change a running pulse train's high and low times without restarting it (a speed sensor's
    /// pulse as the speed changes): the edge already due stays, unless the new time from now
    /// brings it nearer. Starts the train if it is off, stops it with a high time of 0.
    pub fn retune_hsi_pulse_wave(&mut self, pin: u8, high_states: u64, low_states: u64) {
        let i = (pin & 7) as usize;
        if self.hsi_square_half[i] == 0 || high_states == 0 {
            self.set_hsi_pulse_wave(pin, high_states, low_states);
            return;
        }
        self.hsi_square_half[i] = high_states;
        self.hsi_square_low[i] = if low_states != high_states { low_states } else { 0 };
        let wait = if self.hsi_pins >> i & 1 == 1 || self.hsi_square_low[i] == 0 { high_states } else { self.hsi_square_low[i] };
        self.hsi_square_next[i] = self.hsi_square_next[i].min(self.states.saturating_add(wait));
    }

    /// Half period (machine states) of the square wave on HSI pin `pin`, 0 = off.
    pub fn hsi_square_wave(&self, pin: u8) -> u64 {
        self.hsi_square_half[(pin & 7) as usize]
    }

    /// Remaining states until a running generator toggles. Used to hand
    /// off its phase without creating an edge at the switching instant.
    pub(crate) fn hsi_remaining(&self, pin: u8) -> u64 {
        self.hsi_square_next[(pin & 7) as usize].saturating_sub(self.states)
    }

    pub(crate) fn has_scheduled_hsi(&self, mask: u8) -> bool {
        self.hsi_schedule.iter().any(|&(_, pin, _)| mask & (1 << pin) != 0)
    }

    /// Drive HSI pin `pin` to `level` at machine state `at` (harness input).  The edge is
    /// captured with the timer value at `at`, even though it is applied at the end of the
    /// instruction that crosses it.  An edge at or before the current state fires on the next tick.
    pub fn schedule_hsi_edge(&mut self, at: u64, pin: u8, level: bool) {
        let e = (at, pin & 7, level);
        // Edges almost always arrive in order; insert from the back.
        let i = self.hsi_schedule.iter().rposition(|&(t, _, _)| t <= at).map_or(0, |i| i + 1);
        self.hsi_schedule.insert(i, e);
    }

    /// Drop scheduled edges for the pins in `mask`.
    pub fn clear_hsi_schedule(&mut self, mask: u8) {
        self.hsi_schedule.retain(|&(_, pin, _)| mask & (1 << pin) == 0);
    }

    /// Number of scheduled HSI edges not yet applied.
    pub fn hsi_scheduled(&self) -> usize {
        self.hsi_schedule.len()
    }

    /// Timer value when the machine state was `at` (at most one instruction ago).
    fn timer_at(&self, at: u64) -> u16 {
        let behind = (self.states.saturating_sub(at)).saturating_sub(self.prescale as u64);
        self.timer.wrapping_sub(behind.div_ceil(TIMER_PRESCALE as u64) as u16)
    }

    /// Applies every HSI edge due by now, generator and scheduled alike, earliest first, so the
    /// captures enter the FIFO (or the 8065's queue) in time order and each one's pin snapshot
    /// holds only the edges before it. Edges at the same state go generators first, lowest pin
    /// first, then the schedule.
    #[inline]
    fn run_hsi_inputs(&mut self) {
        loop {
            // The earliest due generator edge.
            let mut gen: Option<(u64, usize)> = None;
            let mut active = self.hsi_square_active;
            while active != 0 {
                let i = active.trailing_zeros() as usize;
                active &= active - 1;
                let t = self.hsi_square_next[i];
                if t <= self.states && gen.is_none_or(|(b, _)| t < b) {
                    gen = Some((t, i));
                }
            }
            let sched = self.hsi_schedule.front().copied().filter(|&(at, _, _)| at <= self.states);
            match (gen, sched) {
                (Some((t, i)), s) if s.is_none_or(|(at, _, _)| t <= at) => self.apply_hsi_generator_edge(i),
                (_, Some(_)) => self.apply_hsi_scheduled_edge(),
                _ => break,
            }
        }
    }

    /// The front of the HSI schedule, applied at its own state.
    fn apply_hsi_scheduled_edge(&mut self) {
        let Some((at, pin, level)) = self.hsi_schedule.pop_front() else { return };
        if let Some(log) = &mut self.hsi_edge_log {
            log.push((at, pin, level));
        }
        let p = if level { self.hsi_pins | 1 << pin } else { self.hsi_pins & !(1 << pin) };
        let t = self.timer_at(at);
        self.set_hsi_pins_at(p, t, at);
    }

    /// Generator `i`'s next edge, applied at its own state.
    fn apply_hsi_generator_edge(&mut self, i: usize) {
        // tick() has already advanced the timer past the edge; tag the capture with the timer
        // value at the scheduled edge, not at the end of the instruction.
        let at = self.hsi_square_next[i];
        let p = self.hsi_pins ^ (1 << i);
        let (half, low) = (self.hsi_square_half[i], self.hsi_square_low[i]);
        // A pulse train stays low for its low time; a square wave's halves are equal.
        self.hsi_square_next[i] = at.saturating_add(if p >> i & 1 == 0 && low != 0 { low } else { half });
        let t_at = self.timer_at(at);
        self.set_hsi_pins_at(p, t_at, at);
    }

    // ------------------------------------------------------------------------------- timing

    /// Advance time by `states` machine states while the module is unpowered
    /// ([`crate::Cpu::idle`]). Only what lies outside the chip moves: the HSI generators and the
    /// scheduled edges still change the pin levels. The chip itself does nothing: no master
    /// timer, HSO, A/D, watchdog or CART work. On an 8061 the pin edges still set the HSI0/HSI1
    /// pending bits and could reach the FIFO if the transition mask were set, so the power layer
    /// clears the mask at the off edge and the pending bits at the on edge (`crate::power`). An
    /// unpowered 8065 captures nothing: its queued edges are dropped here, so a key-off soak
    /// neither grows the queue nor replays old edges into the FIFO at power-up.
    pub fn tick_unpowered(&mut self, states: u32) {
        self.states += states as u64;
        self.run_hsi_inputs();
        self.hsi_capture_queue.clear();
    }

    /// What lies outside the 8065 for `states` machine states: the clock count and the HSI
    /// pins (generators, scheduled edges), whose edges go to the capture queue
    /// ([`Periph::hsi_capture_queue`]). The 8061's own timer, FIFO, A/D and HSO file stay idle
    /// on an 8065 (D5's handover ends in V2f).
    pub fn tick_io(&mut self, states: u32) {
        self.states += states as u64;
        self.run_hsi_inputs();
    }

    /// The A/D input of channel `ch` now: the one read point of every conversion on either chip
    /// (D3): a wire fault's counts while it is active ([`Periph::ad_faults`]), else channels
    /// 13-15 read 0 unless they are connected ([`Periph::ad_wide`]), a held channel its held
    /// counts, else the harness input.
    pub fn ad_sample(&self, ch: u8) -> u16 {
        if let Some(v) = self.ad_faults.get(ch, self.states) {
            return v & 0x3FF;
        }
        match self.ad_hold {
            _ if ch >= 13 && self.ad_wide >> (ch & 15) & 1 == 0 => 0,
            Some((h, v)) if h == ch => v & 0x3FF,
            _ => self.ad_inputs[ch as usize & 15] & 0x3FF,
        }
    }

    /// Advance peripherals by `states` machine states.
    pub fn tick(&mut self, states: u32) {
        self.states += states as u64;
        // Master I/O timer
        self.prescale += states;
        while self.prescale >= TIMER_PRESCALE {
            self.prescale -= TIMER_PRESCALE;
            let (t, ovf) = self.timer.overflowing_add(1);
            self.timer = t;
            if ovf {
                self.int_pending |= 1 << irq::TIMER_OVF;
            }
            // The increment happened `prescale` states before the end of this instruction.
            let at = self.states - self.prescale as u64;
            self.hso_match(t, at);
        }
        self.run_hsi_inputs();
        // A/D
        if self.ad_busy > 0 {
            if self.ad_busy <= states {
                self.ad_busy = 0;
                self.ad_result = self.ad_sample(self.ad_channel);
                self.int_pending |= 1 << irq::AD_DONE;
                self.io_status |= IOS_AD_READY;
            } else {
                self.ad_busy -= states;
            }
        }
        // Watchdog
        if self.watchdog_enabled {
            self.wd_age += states as u64;
            if self.wd_age > WATCHDOG_STATES {
                self.watchdog_expired = true;
            }
        }
        if let Some(c) = self.cart.as_deref_mut() {
            c.advance(self.states, self.states_per_second, &mut self.int_pending);
        }
    }

    fn hso_match(&mut self, now: u16, at: u64) {
        if self.hso_cam.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.hso_cam.len() {
            if self.hso_cam[i].time == now {
                let e = self.hso_cam.remove(i);
                if self.hso_log.len() < self.hso_log_limit {
                    self.hso_log.push(HsoEvent { time: e.time, cmd: e.cmd, state: at });
                }
                self.hso_fired += 1;
                self.hso_fire(e.cmd, at);
            } else {
                i += 1;
            }
        }
        // A freed slot takes the held command (after matching, so it cannot fire this tick).
        if self.hso_cam.len() < HSO_CAM_DEPTH {
            if let Some(cmd) = self.hso_hold_cmd.take() {
                self.hso_cam.push(HsoEntry { time: self.hso_time_latch, cmd });
            }
        }
    }

    /// Execute an HSO command.  FACT (SM Fig 5-9 / 5-18 / Table 5-5, PDF 249-259):
    /// - channels 0-9: output pin = bit 4; bit 5 set -> "Output Interrupt #1" (bit 5, 0x201A);
    /// - channels A-E: no pin; bit 5 set -> Output Interrupt #1 (without bit 5: UNKNOWN, nothing);
    /// - channel F: Output Interrupt #2 (bit 0, 0x2010), plus #1 if bit 5 is set.
    fn hso_fire(&mut self, cmd: u8, at: u64) {
        let ch = cmd & 0x0F;
        if ch <= 9 {
            self.set_hso_pin(ch, cmd & 0x10 != 0, at);
        }
        if ch == 0x0F {
            self.int_pending |= 1 << irq::HSO2;
        }
        if cmd & 0x20 != 0 {
            self.int_pending |= 1 << irq::HSO1;
        }
    }

    pub(crate) fn set_hso_pin(&mut self, ch: u8, high: bool, at: u64) {
        let m = 1u16 << ch;
        let was = self.hso_pins & m != 0;
        let r = &mut self.hso_records[ch as usize];
        if high && !was {
            self.hso_pins |= m;
            r.last_set = at;
            r.sets += 1;
            self.hso_edges[ch as usize].push(HsoEdge { state: at, high: true });
        } else if !high && was {
            self.hso_pins &= !m;
            r.last_clear = at;
            r.clears += 1;
            r.high_states += at.saturating_sub(r.last_set);
            self.hso_edges[ch as usize].push(HsoEdge { state: at, high: false });
        }
    }

    // ------------------------------------------------------------------------------- interrupts

    /// Highest-priority interrupt that may be taken now (ignores PSW.I, which the CPU checks).
    pub fn irq_poll(&self) -> Option<u8> {
        if self.irq_blocked {
            return None;
        }
        let mut cand = self.int_pending & self.int_mask;
        match self.in_service.last() {
            Some(true) => return None,          // high in service: nothing nests
            Some(false) => cand &= 0b1110_0000, // low in service: only high level
            None => {}
        }
        if cand == 0 {
            None
        } else {
            Some(7 - cand.leading_zeros() as u8)
        }
    }

    pub fn irq_enter(&mut self, bit: u8) {
        self.int_pending &= !(1 << bit);
        self.in_service.push(irq::is_high(bit));
    }

    pub fn irq_return(&mut self) {
        self.in_service.pop();
    }

    pub fn in_service_depth(&self) -> usize {
        self.in_service.len()
    }
}

impl Default for Periph {
    fn default() -> Self {
        Periph::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deep-dive audit 2026-11-30 §1.8: HSI edges from the schedule and from a generator in one
    /// span are applied in time order, each capture's pin snapshot holding only earlier edges.
    #[test]
    fn hsi_edges_in_one_span_apply_in_time_order() {
        let mut p = Periph::new();
        p.capture_8065 = true;
        p.set_hsi_pins(0);
        p.hsi_capture_queue.clear();
        p.set_hsi_square_wave(0, 10); // HSI0 rises at 10, falls at 20
        p.schedule_hsi_edge(3, 1, true); // HSI1 rises at 3
        p.schedule_hsi_edge(15, 2, true); // HSI2 rises at 15
        p.tick_io(20);
        let q: Vec<(u8, u8, u64)> = p.hsi_capture_queue.clone();
        assert_eq!(q, vec![(0b010, 0b010, 3), (0b011, 0b001, 10), (0b111, 0b100, 15), (0b110, 0b001, 20)]);
    }

    /// V2-0: a machine runs at 5,000,000 states per second (a 15 MHz crystal, 3 clocks per
    /// state) unless it is given another rate, and a power-up reset keeps the rate it was given.
    #[test]
    fn timebase_defaults_to_five_million() {
        assert_eq!(Periph::new().states_per_second, 5_000_000);
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        assert_eq!(cpu.states_per_second(), DEFAULT_STATES_PER_SECOND);
        cpu.bus.periph.states_per_second = 6_000_000;
        cpu.reset();
        assert_eq!(cpu.states_per_second(), 6_000_000, "a reset keeps the crystal");
    }

    #[test]
    fn hsi_fifo_order_pop_on_data_read_and_overflow() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04; // only HSI2 captures
        p.timer = 100;
        p.set_hsi_pins(0xFB); // HSI2 falls
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSI_READY, IOS_HSI_READY);
        assert_ne!(p.int_pending & (1 << irq::HSI_DATA), 0);
        p.timer = 200;
        p.set_hsi_pins(0xFF); // HSI2 rises
        // time first (no side effect), then data (pops)
        assert_eq!(p.read_sfr(0x0E) as u16 | (p.read_sfr(0x0F) as u16) << 8, 102);
        assert_eq!(p.read_sfr(0x0D), 0xFB);
        assert_eq!(p.read_sfr(0x0E) as u16 | (p.read_sfr(0x0F) as u16) << 8, 202);
        assert_eq!(p.read_sfr(0x0D), 0xFF);
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSI_READY, 0);
        // empty: stale data, no pop
        assert_eq!(p.read_sfr(0x0D), 0xFF);
        // overflow: 1 in the holding register + 11 in the FIFO, the rest lost
        for i in 0..20u8 {
            p.set_hsi_pins(if i % 2 == 0 { 0xFB } else { 0xFF });
        }
        assert_eq!(p.hsi_queued(), 12);
        assert_eq!(p.hsi_lost, 8);
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSI_OVF, IOS_HSI_OVF);
    }

    #[test]
    fn hsi0_hsi1_interrupt_regardless_of_mask_and_masked_pins_do_not_capture() {
        let mut p = Periph::new();
        p.hsi_mask = 0;
        p.set_hsi_pins(0xFE);
        p.set_hsi_pins(0xFC);
        assert_eq!(p.int_pending & 0xC0, 0xC0);
        assert_eq!(p.hsi_queued(), 0);
        assert_eq!(p.peek_sfr(0x0B), 0xFC, "sample register follows all pins");
    }

    #[test]
    fn io_status_reset_value_and_bidi_read() {
        let p = Periph::new();
        assert_eq!(p.peek_sfr(0x0A), 0xC8, "SM Table 5-7: 11001000");
        assert_eq!(p.peek_sfr(0x03), 0xFC, "BIDI outputs low after reset");
    }

    #[test]
    fn hso_channel_rules() {
        let mut p = Periph::new();
        for (cmd, expect) in [(0x2Au8, 1u8 << irq::HSO1), (0x0F, 1 << irq::HSO2), (0x13, 0)] {
            p.int_pending = 0;
            p.write_sfr(0x0E, 5);
            p.write_sfr(0x0F, 0);
            p.write_sfr(0x0D, cmd | 0xC0); // bits 6-7 are not stored
            p.tick(5 * TIMER_PRESCALE);
            assert_eq!(p.int_pending & !(1 << irq::TIMER_OVF), expect, "cmd {:02x}", cmd);
            p.timer = 0;
        }
        assert_eq!(p.hso_pins, 1 << 3);
        assert!(p.hso_log.iter().all(|e| e.cmd & 0xC0 == 0));
    }

    #[test]
    fn square_wave_generator_makes_captures() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04;
        p.set_hsi_square_wave(2, 15_700);
        for _ in 0..=(15_700 * 4 / 12) {
            p.tick(12);
        }
        assert_eq!(p.hsi_captures, 4);
    }

    /// A pulse train retuned while it runs keeps the edge already due, or brings it nearer.
    #[test]
    fn a_pulse_train_retunes_without_restarting() {
        let mut p = Periph::new();
        p.set_hsi_pins(0x00);
        // 100 states high, 900 low: rises after 100, falls at 200, rises at 1100.
        p.set_hsi_pulse_wave(5, 100, 900);
        let mut rises = Vec::new();
        let mut last = false;
        for t in 0..6_000u64 {
            if t == 1_150 {
                // Faster: 100 high, 400 low; the fall due at 1200 stands, the next rise comes
                // 400 after it.
                p.retune_hsi_pulse_wave(5, 100, 400);
            }
            p.tick(1);
            let high = p.hsi_pins() >> 5 & 1 == 1;
            if high && !last {
                rises.push(t);
            }
            last = high;
        }
        assert_eq!(rises[..4], [99, 1_099, 1_599, 2_099], "{rises:?}");
        // A high time of 0 stops the train.
        p.retune_hsi_pulse_wave(5, 0, 0);
        assert_eq!(p.hsi_square_wave(5), 0);
    }

    /// A pulse train stays low for its low time and high for its half period; the pin's level
    /// is sampled each 12 states.
    #[test]
    fn pulse_wave_is_low_for_its_low_time() {
        let mut p = Periph::new();
        p.set_hsi_pins(0xFF);
        p.set_hsi_pulse_wave(7, 6_000, 300);
        assert_eq!((p.hsi_square_wave(7), p.hsi_pulse_low(7)), (6_000, 300));
        let (mut low, mut high) = (0u64, 0u64);
        for _ in 0..(6_300 * 10 / 12) {
            p.tick(12);
            if p.hsi_pins() >> 7 & 1 == 0 { low += 12 } else { high += 12 }
        }
        assert!((low as f64 / (low + high) as f64 - 300.0 / 6_300.0).abs() < 0.01, "low {low} high {high}");
        // A square wave clears the low time.
        p.set_hsi_square_wave(7, 1_250);
        assert_eq!(p.hsi_pulse_low(7), 0);
        p.set_hsi_pulse_wave(7, 1_250, 1_250);
        assert_eq!(p.hsi_pulse_low(7), 0, "equal halves are a square wave");
    }

    #[test]
    fn scheduled_edges_are_tagged_with_the_timer_at_their_state() {
        let mut p = Periph::new();
        p.hsi_mask = 0x01;
        // Out of order on purpose; 12 states per timer tick.
        p.schedule_hsi_edge(1_200, 0, true);
        p.schedule_hsi_edge(600, 0, false);
        assert_eq!(p.hsi_scheduled(), 2);
        // One long "instruction" crosses both edges.
        p.tick(1_500);
        assert_eq!(p.hsi_scheduled(), 0);
        assert_eq!(p.hsi_pins() & 1, 1);
        // Captured in order, each with the timer at its own state (+2 tag delay).
        let first = p.hsi_hold;
        assert_eq!((first.pins & 1, first.time), (0, 600 / 12 + 2));
        let second = p.hsi_fifo.front().copied().unwrap();
        assert_eq!((second.pins & 1, second.time), (1, 1_200 / 12 + 2));
        p.schedule_hsi_edge(2_000, 0, false);
        p.schedule_hsi_edge(2_100, 7, true);
        p.clear_hsi_schedule(0x01);
        assert_eq!(p.hsi_scheduled(), 1);
    }

    #[test]
    fn hso_pin_records_time_each_pulse_at_its_timer_match() {
        let mut p = Periph::new();
        // ch 6 on at timer 100, off at timer 350: 250 ticks = 3,000 states.
        p.write_sfr(0x0E, 100);
        p.write_sfr(0x0F, 0);
        p.write_sfr(0x0D, 0x16);
        p.write_sfr(0x0E, 0x5E);
        p.write_sfr(0x0F, 0x01);
        p.write_sfr(0x0D, 0x06);
        for _ in 0..100 {
            p.tick(50); // instructions of 50 states: matches land mid-instruction
        }
        let r = p.hso_records[6];
        assert_eq!((r.sets, r.clears), (1, 1));
        assert_eq!(r.last_set, 100 * 12);
        assert_eq!(r.last_clear - r.last_set, 3_000);
        assert_eq!(r.high_states, 3_000);
        assert_eq!(p.hso_log[0].state, 1_200, "log stamped at the match too");
        let edges: Vec<HsoEdge> = p.hso_edges[6].iter().collect();
        assert_eq!(edges, [HsoEdge { state: 1_200, high: true }, HsoEdge { state: 4_200, high: false }], "the edge ring holds both");
        assert!(p.hso_edges[5].iter().next().is_none());
    }

    /// A square wave on HSI0 from its generator, and edges set by hand, both land in the pin's
    /// edge ring; the ring gives the generator's frequency and a 50 % duty, and nothing once the
    /// pin has been at rest for longer than the window.
    #[test]
    fn hsi_edges_give_rate_and_duty() {
        let mut p = Periph::new();
        p.set_hsi_square_wave(0, 1000);
        for _ in 0..40 {
            p.tick(250);
        }
        let ring = &p.hsi_edges[0];
        assert_eq!(ring.total(), 10, "an edge every 1000 states for 10,000 states");
        let (f, d) = ring.rate(p.states, 10_000).unwrap();
        assert!((f * 2000.0 - 1.0).abs() < 1e-9, "one cycle per 2000 states: {f}");
        assert!((d - 0.5).abs() < 0.01, "{d}");
        assert_eq!(ring.rate(p.states + 20_000, 10_000), None, "at rest");
        p.set_hsi_pins(p.hsi_pins() ^ 0x02);
        assert_eq!(p.hsi_edges[1].total(), 1);
        assert_eq!(p.hsi_edges[1].rate(p.states, 10_000), None, "one edge is no cycle");
        // Duty is the high time: 250 high in every 1000.
        let mut r = HsoEdgeRing::default();
        for k in 0..8u64 {
            r.push(HsoEdge { state: 1_000 * k, high: true });
            r.push(HsoEdge { state: 1_000 * k + 250, high: false });
        }
        let (f, d) = r.rate(7_500, 10_000).unwrap();
        assert!((f * 1000.0 - 1.0).abs() < 1e-9, "{f}");
        assert!((d - 0.25).abs() < 1e-9, "a 25 % duty, not its complement: {d}");
    }

    /// The latest period is the gap between the last two rises; one rise is no period.
    #[test]
    fn last_period_is_the_gap_between_the_last_two_rises() {
        let mut r = HsoEdgeRing::default();
        assert_eq!(r.last_period(), None);
        r.push(HsoEdge { state: 100, high: true });
        r.push(HsoEdge { state: 300, high: false });
        assert_eq!(r.last_period(), None, "one rise");
        r.push(HsoEdge { state: 1_100, high: true });
        assert_eq!(r.last_period(), Some(1_000));
        r.push(HsoEdge { state: 1_200, high: false });
        r.push(HsoEdge { state: 1_600, high: true });
        assert_eq!(r.last_period(), Some(500), "the latest gap, not the first");
    }

    #[test]
    fn hso_edge_ring_measures_high_time_in_a_window_and_knows_when_it_lost_edges() {
        let mut r = HsoEdgeRing::default();
        // Pulses 100-300 and 500-600.
        for (s, h) in [(100, true), (300, false), (500, true), (600, false)] {
            r.push(HsoEdge { state: s, high: h });
        }
        assert_eq!(r.high_between(0, 1_000), (300, true));
        assert_eq!(r.high_between(200, 550), (150, true), "a pulse spanning either end is split");
        assert_eq!(r.high_between(300, 500), (0, true));
        assert_eq!(r.high_between(550, 550), (0, true));
        // Overwrite: after many more edges the oldest are gone, and a window before them is a guess.
        for i in 0..HSO_EDGE_RING as u64 {
            r.push(HsoEdge { state: 1_000 + 10 * i, high: i % 2 == 0 });
        }
        assert_eq!(r.total(), 4 + HSO_EDGE_RING as u64);
        assert!(!r.high_between(0, 50).1, "edges before the window were overwritten");
        let (h, known) = r.high_between(1_005, 1_030);
        assert!(known);
        assert_eq!(h, 5 + 10, "high 1000-1010 (5 of it in the window) and 1020-1030");
    }

    #[test]
    fn hso_edge_ring_can_measure_only_the_last_pulse_in_a_window() {
        let mut r = HsoEdgeRing::default();
        // Pulses 100-300 and 500-600: the sum is 300, the last pulse 100.
        for (s, h) in [(100, true), (300, false), (500, true), (600, false)] {
            r.push(HsoEdge { state: s, high: h });
        }
        assert_eq!(r.last_high_between(0, 1_000), (100, true));
        assert_eq!(r.last_high_between(0, 400), (200, true), "one pulse: as the sum");
        assert_eq!(r.last_high_between(200, 550), (50, true), "a pulse spanning the end is cut there");
        assert_eq!(r.last_high_between(200, 450), (100, true), "a pulse spanning the start is kept with no rise after it");
    }

    #[test]
    fn retune_keeps_the_phase_of_a_running_square_wave() {
        let mut p = Periph::new();
        p.set_hsi_square_wave(0, 1_200);
        while p.hsi_pins() & 1 == 1 {
            p.tick(12); // first edge at 1,200
        }
        let edge = p.states;
        p.tick(600); // half-way to the next edge
        p.retune_hsi_square_wave(0, 2_400);
        assert_eq!(p.hsi_square_wave(0), 2_400);
        // The next edge is 2,400 after the previous one, not 2,400 from now.
        while p.hsi_pins() & 1 == 0 {
            p.tick(12);
        }
        assert!((edge + 2_400..edge + 2_400 + 12).contains(&p.states), "edge at {}", p.states - edge);
        // Retuning shorter than the time already elapsed gives an edge at once, not in the past.
        p.tick(1_800);
        p.retune_hsi_square_wave(0, 600);
        let before = p.hsi_pins() & 1;
        p.tick(12);
        assert_ne!(p.hsi_pins() & 1, before, "overdue edge fires on the next tick");
        // Off and on again.
        p.retune_hsi_square_wave(0, 0);
        assert_eq!(p.hsi_square_wave(0), 0);
    }

    #[test]
    fn io_status_live_bits_and_writes_ignored() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04;
        // b1: 8 or more items in the FIFO (holding register not counted)
        for k in 0..9u8 {
            p.set_hsi_pins(if k % 2 == 0 { 0xFB } else { 0xFF });
        }
        assert_eq!(p.hsi_queued(), 9); // 1 held + 8 in the FIFO
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSI_OVF, IOS_HSI_OVF);
        p.read_sfr(0x0D);
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSI_OVF, 0, "7 in the FIFO");
        // writes cannot change status
        let before = p.peek_sfr(0x0A);
        p.write_sfr(0x0A, 0x00);
        p.write_sfr(0x0A, 0xFF);
        assert_eq!(p.peek_sfr(0x0A), before);
        assert_eq!(p.io_status_writes, 2);
        // b4/b5: high-level interrupt in service
        p.irq_enter(irq::HSO1);
        assert_eq!(p.peek_sfr(0x0A) & 0x30, 0x30);
        p.irq_return();
        p.irq_enter(irq::TIMER_OVF);
        assert_eq!(p.peek_sfr(0x0A) & 0x30, 0x10);
        // b0: HSO file full
        let mut p = Periph::new();
        for t in 0..HSO_CAM_DEPTH as u8 {
            p.write_sfr(0x0E, 100 + t);
            p.write_sfr(0x0D, 0x0A);
        }
        assert_eq!(p.peek_sfr(0x0A) & IOS_HSO_FULL, IOS_HSO_FULL);
    }

    #[test]
    fn hsi_data_interrupt_on_each_transfer() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04;
        p.set_hsi_pins(0xFB);
        p.set_hsi_pins(0xFF);
        p.int_pending = 0;
        p.read_sfr(0x0D); // second entry moves into the holding register
        assert_ne!(p.int_pending & (1 << irq::HSI_DATA), 0);
        p.int_pending = 0;
        p.read_sfr(0x0D); // nothing left
        assert_eq!(p.int_pending & (1 << irq::HSI_DATA), 0);
    }

    #[test]
    fn reset_clears_hsi_hso_but_not_pins_or_generators() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04;
        p.set_hsi_square_wave(2, 1000);
        p.set_hsi_pins(0xFB);
        p.set_hsi_pins(0xFF);
        p.write_sfr(0x0E, 1);
        p.write_sfr(0x0D, 0x13);
        p.tick(2 * TIMER_PRESCALE);
        assert_eq!(p.hso_pins, 1 << 3);
        let next = p.hsi_square_next[2];
        p.reset();
        assert_eq!((p.hsi_queued(), p.hsi_mask, p.peek_sfr(0x0D), p.hso_pins), (0, 0, 0, 0));
        assert!(p.hso_cam.is_empty());
        assert_eq!(p.hsi_pins(), 0xFF, "pins are outside the chip");
        assert_eq!(p.hsi_square_next[2], next, "generators keep their phase");
    }

    #[test]
    fn hso_pin_clear_bidi_input_and_ad_ground_channels() {
        let mut p = Periph::new();
        p.write_sfr(0x0E, 1);
        p.write_sfr(0x0D, 0x13); // set HSO3
        p.write_sfr(0x0E, 2);
        p.write_sfr(0x0D, 0x03); // clear HSO3
        p.tick(3 * TIMER_PRESCALE);
        assert_eq!(p.hso_pins, 0);
        assert_eq!(p.hso_fired, 2);
        // BIDI: a pin reads low if the outside pulls it low even with the latch high
        p.write_sfr(0x03, 0x03);
        p.bidir_in = 0xFE;
        assert_eq!(p.peek_sfr(0x03), 0xFE);
        // A/D channels 13-15 read analog ground
        p.ad_inputs[13] = 0x3FF;
        p.write_sfr(0x04, 13);
        p.tick(AD_STATES);
        assert_eq!((p.peek_sfr(0x05), p.peek_sfr(0x04)), (0, 13));
    }

    #[test]
    fn hso_holding_buffer_takes_the_13th_command() {
        let mut p = Periph::new();
        for t in 0..HSO_CAM_DEPTH as u8 {
            p.write_sfr(0x0E, 10 + t);
            p.write_sfr(0x0D, 0x0A);
        }
        p.write_sfr(0x0E, 50);
        p.write_sfr(0x0D, 0x2A); // held
        p.write_sfr(0x0D, 0x2B); // overwrites the held command
        assert_eq!(p.hso_overflows, 1);
        assert_eq!(p.hso_cam.len(), HSO_CAM_DEPTH);
        p.tick(10 * TIMER_PRESCALE); // first entry (time 10) fires, frees a slot
        assert_eq!(p.hso_cam.len(), HSO_CAM_DEPTH);
        assert!(p.hso_cam.contains(&HsoEntry { time: 50, cmd: 0x2B }));
    }

    #[test]
    fn generator_time_tag_is_two_counts_after_the_edge() {
        let mut p = Periph::new();
        p.hsi_mask = 0x04;
        p.set_hsi_square_wave(2, 1_000);
        // uneven instruction-sized steps
        for k in 0..400 {
            p.tick(if k % 2 == 0 { 33 } else { 47 });
        }
        let mut n = 0;
        while p.hsi_queued() > 0 {
            n += 1;
            let tag = p.read_sfr(0x0E) as u16 | (p.read_sfr(0x0F) as u16) << 8;
            p.read_sfr(0x0D);
            let edge_count = (n * 1_000 / TIMER_PRESCALE as u64) as u16;
            assert_eq!(tag, edge_count + 2, "edge {}", n);
        }
        assert!(n >= 10);
    }
}
