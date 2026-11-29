//! Self-Test Output (STO) decoder: turns the logged edges of the STO line into trouble codes.
//!
//! The self-test profile of the strategy's ledger names the STO line (an LSO bit). On A9L it is
//! LSO (SFR 0x02) bit 5, 1 = STO active / MIL on (FACT: @3521 `orb R46,20` "MIL ON", written to
//! the port only at @25fe).
//!
//! Timing (FACT from the A9L encoder constants @34e8-34ff and Sub45/Sub46; see
//! `research/05-hardware-io/hsi-sti-sto.md` §4.6).  One pulse is one ON cell:
//!
//! | mode  | cell   | gap: same digit | next digit | next code | before / after separator |
//! |-------|--------|-----------------|------------|-----------|--------------------------|
//! | slow  | 0.5 s  | 1 cell          | 4 cells    | 8 cells   | 18 / 11 cells            |
//! | fast  | 5 ms   | 1 cell          | 4 cells    | 8 cells   | 12 / 11 cells            |
//! | hyper | 2 ms   | (ROM-OK burst: ON-OFF-ON)                                            |
//!
//! Edges can land up to ~1 ms late (they are serviced by the 1 ms HSO tick), so gaps only
//! stretch.  The classifier thresholds below sit between the nominal values.
//!
//! A code is its digits, each digit being a run of pulses.  A one-digit code reads as digit×10,
//! so the separator (a single pulse) reads as 10.

use crate::periph::{HsoEvent, PortChange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PulseClass {
    /// 1.0-3.5 ms: "hyper" pulses (A9L's ROM-OK burst after reset).
    Hyper,
    /// 3.5-40 ms: fast codes (for STAR-type testers).
    Fast,
    /// 0.25-1.2 s: slow codes (readable on a lamp or voltmeter).
    Slow,
    /// STO held on for 1.2 s or more (e.g. output-state test, or a HW_Check failure hang).
    Level,
    /// Anything else.
    Other,
}

impl PulseClass {
    pub fn of_width(w: f64) -> PulseClass {
        match w {
            w if (0.0010..0.0035).contains(&w) => PulseClass::Hyper,
            w if (0.0035..0.040).contains(&w) => PulseClass::Fast,
            w if (0.25..1.2).contains(&w) => PulseClass::Slow,
            w if w >= 1.2 => PulseClass::Level,
            _ => PulseClass::Other,
        }
    }

    /// Gap (seconds) at or above which the next pulse starts a new code; a code is complete
    /// once this much quiet has followed it.  None for classes that do not carry codes.
    pub fn code_gap(self) -> Option<f64> {
        self.gap_limits().map(|g| g.1)
    }

    /// (same digit below, next digit below; next code at or above), in seconds.
    fn gap_limits(self) -> Option<(f64, f64)> {
        match self {
            PulseClass::Fast => Some((0.012, 0.030)),
            PulseClass::Slow => Some((1.25, 3.0)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    /// Start time in seconds (from machine state 0).
    pub start: f64,
    pub width: f64,
    pub class: PulseClass,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoBlock {
    pub class: PulseClass,
    pub start: f64,
    pub end: f64,
    pub pulses: usize,
    /// Decoded codes (only for Fast and Slow blocks).
    pub codes: Vec<u16>,
}

impl StoBlock {
    /// Split the codes at the first separator (10): (on-demand codes, continuous-memory codes).
    /// For a slow block every code appears twice; this returns them as sent.
    pub fn split_at_separator(&self) -> (Vec<u16>, Vec<u16>) {
        match self.codes.iter().position(|&c| c == 10) {
            Some(i) => (self.codes[..i].to_vec(), self.codes[i + 1..].to_vec()),
            None => (self.codes.clone(), Vec::new()),
        }
    }
}

/// The pulses of the slow-code digit being flashed at `now` (seconds): counted back from the
/// latest slow pulse while each gap is a digit's (below the next-digit gap, and `now` within one
/// of the last pulse's end). `None` when no digit is being flashed.
pub fn digit_count(pulses: &[Pulse], now: f64) -> Option<usize> {
    let (digit_gap, _) = PulseClass::Slow.gap_limits()?;
    let mut n = 0;
    let mut after = now;
    for p in pulses.iter().rev().filter(|p| p.class == PulseClass::Slow) {
        if after - (p.start + p.width) > digit_gap {
            break;
        }
        n += 1;
        after = p.start;
    }
    (n > 0).then_some(n)
}

fn secs(state: u64, sps: u64) -> f64 {
    state as f64 / sps as f64
}

/// Extract ON pulses of `bit` from a port change log.  `initial` is the port value before the
/// first logged change; `end_state` closes a pulse that is still ON. `sps` is the machine's states
/// per second.
pub fn pulses(log: &[PortChange], bit: u8, initial: u8, end_state: u64, sps: u64) -> Vec<Pulse> {
    assert!(bit < 8, "port bit must be 0-7");
    let m = 1u8 << bit;
    let mut on = initial & m != 0;
    let mut start = 0u64;
    let mut out = Vec::new();
    let push = |s: u64, e: u64, out: &mut Vec<Pulse>| {
        let width = secs(e.saturating_sub(s), sps);
        out.push(Pulse { start: secs(s, sps), width, class: PulseClass::of_width(width) });
    };
    for ch in log.iter().take_while(|c| c.state <= end_state) {
        let now = ch.value & m != 0;
        if now == on {
            continue;
        }
        if now {
            start = ch.state;
        } else {
            push(start, ch.state, &mut out);
        }
        on = now;
    }
    if on {
        push(start, end_state, &mut out);
    }
    out
}

/// Appends to `out` the level changes of HSO channel `ch` in `log`, as `Periph::hso_fire` drives
/// the pin (channel = cmd & 0x0F, level = cmd & 0x10), each a [`PortChange`] whose bit 0 is the
/// new level. `level` is the line's level before the first event, and is left at the last one;
/// commands that repeat the level are not changes. A strategy that reloads the same level on
/// every pass (ANY1 loads 0x19 or 0x09 every 1 ms) gives one change per real edge.
pub fn hso_changes(log: &[HsoEvent], ch: u8, level: &mut bool, out: &mut Vec<PortChange>) {
    hso_changes_of(log, crate::cpu::CpuKind::I8061, ch, level, out);
}

/// [`hso_changes`] for a log a processor of `kind` wrote ([`HsoEvent::pin`]): an 8065's
/// commands decode by code and S/R bit.
pub fn hso_changes_of(log: &[HsoEvent], kind: crate::cpu::CpuKind, ch: u8, level: &mut bool, out: &mut Vec<PortChange>) {
    for e in log {
        let (c, high) = e.pin(kind);
        if c != ch {
            continue;
        }
        if high != *level {
            out.push(PortChange { state: e.state, value: high as u8 });
            *level = high;
        }
    }
}

/// ON pulses of HSO channel `ch` from its commands in `log` at machine states `from..=to`, the
/// line low at `from` (an HSO pin is low after reset); `to` closes a pulse still on. `sps` is the
/// machine's states per second.
pub fn pulses_from_hso(log: &[HsoEvent], ch: u8, from: u64, to: u64, sps: u64) -> Vec<Pulse> {
    let mut changes = Vec::new();
    let in_range: Vec<HsoEvent> = log.iter().filter(|e| e.state >= from && e.state <= to).cloned().collect();
    hso_changes(&in_range, ch, &mut false, &mut changes);
    pulses(&changes, 0, 0, to, sps)
}

fn finish_code(digits: &mut Vec<u16>, codes: &mut Vec<u16>, order: [u8; 3]) {
    if digits.is_empty() {
        return;
    }
    // A three-digit code sent in another order: position i carried digit order[i].
    if digits.len() == 3 && order != [1, 2, 3] {
        let sent = [digits[0], digits[1], digits[2]];
        for (i, &d) in order.iter().enumerate() {
            digits[d as usize - 1] = sent[i];
        }
    }
    // Saturating: a malformed train must not panic (real codes have 2 or 3 digits).
    let code = if digits.len() == 1 {
        digits[0].saturating_mul(10)
    } else {
        digits.iter().fold(0u16, |acc, &d| acc.saturating_mul(10).saturating_add(d))
    };
    codes.push(code);
    digits.clear();
}

/// Group pulses into blocks of one class and decode Fast/Slow blocks into codes.
pub fn decode(pulses: &[Pulse]) -> Vec<StoBlock> {
    decode_ordered(pulses, [1, 2, 3])
}

/// [`decode`] for a strategy whose fast blocks send a three-digit code's digits in `order`
/// (position i carries digit `order[i]`, 1 = hundreds; the self-test profile's
/// `fast_digit_order`): those codes are put back in order. Slow blocks, and codes of other
/// lengths (the separator is one pulse), are as sent. `decode_ordered(p, [1, 2, 3]) == decode(p)`.
pub fn decode_ordered(pulses: &[Pulse], order: [u8; 3]) -> Vec<StoBlock> {
    decode_at(pulses, order, None)
}

/// [`decode_ordered`] of a line still being sent at `now` (seconds): a pulse still lit at `now`
/// has no class yet (its width so far is not its width) and is left out, unless it is already a
/// level (lit 1.2 s or more, which only grows), and the last code counts
/// only once a code gap of quiet has followed it (before that it may be a code part-way through
/// its digits). `None`: the record is complete, and its last code counts.
pub fn decode_at(pulses: &[Pulse], order: [u8; 3], now: Option<f64>) -> Vec<StoBlock> {
    let pulses = match (now, pulses.last()) {
        (Some(now), Some(p)) if p.start + p.width >= now - 1e-9 && p.class != PulseClass::Level => &pulses[..pulses.len() - 1],
        _ => pulses,
    };
    let fast = |b: &StoBlock| if b.class == PulseClass::Fast { order } else { [1, 2, 3] };
    let mut blocks: Vec<StoBlock> = Vec::new();
    let mut digits: Vec<u16> = Vec::new();
    let mut count: u16 = 0;
    let mut prev_end = 0.0;
    for p in pulses {
        let same_block = blocks.last().is_some_and(|b| b.class == p.class);
        if !same_block {
            if let Some(b) = blocks.last_mut() {
                if count > 0 {
                    digits.push(count);
                }
                let o = fast(b);
                finish_code(&mut digits, &mut b.codes, o);
            }
            count = 0;
            blocks.push(StoBlock { class: p.class, start: p.start, end: p.start + p.width, pulses: 0, codes: Vec::new() });
        } else if let Some((digit_gap, code_gap)) = p.class.gap_limits() {
            let gap = p.start - prev_end;
            if gap >= digit_gap {
                digits.push(count);
                count = 0;
                if gap >= code_gap {
                    let b = blocks.last_mut().expect("block exists");
                    let o = fast(b);
                    finish_code(&mut digits, &mut b.codes, o);
                }
            }
        }
        if p.class.gap_limits().is_some() {
            count = count.saturating_add(1);
        }
        prev_end = p.start + p.width;
        let b = blocks.last_mut().expect("block exists");
        b.pulses += 1;
        b.end = prev_end;
    }
    if let Some(b) = blocks.last_mut() {
        let whole = match (now, b.class.code_gap()) {
            (Some(now), Some(gap)) => now - prev_end >= gap,
            _ => true,
        };
        if whole {
            if count > 0 {
                digits.push(count);
            }
            let o = fast(b);
            finish_code(&mut digits, &mut b.codes, o);
        }
    }
    for b in &mut blocks {
        if b.class.gap_limits().is_none() {
            b.codes.clear();
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::periph::DEFAULT_STATES_PER_SECOND;

    /// Build a log from (on_seconds, off_seconds) pairs starting at `t0`.
    fn train(t0: f64, cells: &[(f64, f64)]) -> Vec<PortChange> {
        let mut t = t0;
        let mut log = Vec::new();
        for &(on, off) in cells {
            log.push(PortChange { state: (t * 5e6) as u64, value: 0x20 });
            t += on;
            log.push(PortChange { state: (t * 5e6) as u64, value: 0 });
            t += off;
        }
        log
    }

    /// Encode codes as the A9L encoder does: cell `c`, gaps 1/4/8 cells, separator gaps 18/11.
    fn encode(codes: &[u16], c: f64, sep_before: f64) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (i, &code) in codes.iter().enumerate() {
            let digits: Vec<u16> = if code % 10 == 0 && code < 100 { vec![code / 10] } else { code.to_string().bytes().map(|b| (b - b'0') as u16).collect() };
            for (j, &d) in digits.iter().enumerate() {
                for k in 0..d {
                    let last_pulse = k + 1 == d;
                    let gap = if !last_pulse {
                        1.0
                    } else if j + 1 < digits.len() {
                        4.0
                    } else if codes.get(i + 1) == Some(&10) {
                        sep_before
                    } else if code == 10 {
                        11.0
                    } else {
                        8.0
                    };
                    out.push((c, gap * c));
                }
            }
        }
        out
    }

    #[test]
    fn decodes_fast_and_slow_blocks() {
        let mut log = train(1.0, &encode(&[11, 10, 11], 0.005, 12.0));
        log.extend(train(5.0, &encode(&[11, 11, 10, 11, 11], 0.5, 18.0)));
        let p = pulses(&log, 5, 0, 1_000_000_000, DEFAULT_STATES_PER_SECOND);
        let b = decode(&p);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].class, PulseClass::Fast);
        assert_eq!(b[0].codes, vec![11, 10, 11]);
        assert_eq!(b[1].class, PulseClass::Slow);
        assert_eq!(b[1].codes, vec![11, 11, 10, 11, 11]);
        assert_eq!(b[1].split_at_separator(), (vec![11, 11], vec![11, 11]));
    }

    #[test]
    fn decodes_multi_code_list_and_three_digit_codes() {
        let codes = [22, 23, 34, 67, 79, 81, 10, 15];
        let log = train(0.5, &encode(&codes, 0.005, 12.0));
        let b = decode(&pulses(&log, 5, 0, 1_000_000_000, DEFAULT_STATES_PER_SECOND));
        assert_eq!(b[0].codes, codes.to_vec());
        let log = train(0.5, &encode(&[111, 10, 111], 0.5, 18.0));
        assert_eq!(decode(&pulses(&log, 5, 0, 1_000_000_000, DEFAULT_STATES_PER_SECOND))[0].codes, vec![111, 10, 111]);
    }

    #[test]
    fn late_edges_and_level() {
        // every edge up to 1 ms late still decodes
        let cells: Vec<(f64, f64)> = encode(&[23, 10, 15], 0.005, 12.0).into_iter().map(|(on, off)| (on + 0.001, off + 0.001)).collect();
        let b = decode(&pulses(&train(0.0, &cells), 5, 0, 1_000_000_000, DEFAULT_STATES_PER_SECOND));
        assert_eq!(b[0].codes, vec![23, 10, 15]);
        // a pulse still on at the end becomes a Level
        let log = vec![PortChange { state: 0, value: 0x20 }];
        let b = decode(&pulses(&log, 5, 0, 10_000_000, DEFAULT_STATES_PER_SECOND));
        assert_eq!(b[0].class, PulseClass::Level);
    }

    /// ANY1's fast block sends each three-digit code second, third, first (the ROM's digit
    /// sender, 0x250F-0x251A): run `koeo_default_hso9` decodes 591 211 225 395 262 655 565, the
    /// separator, 125, which are 159 121 522 539 226 565 556 and 512. The order is undone in
    /// fast blocks only; a slow block and the one-pulse separator are as sent.
    #[test]
    fn fast_block_digit_order_is_undone() {
        let sent = [591, 211, 225, 395, 262, 655, 565, 10, 125];
        let mut log = train(4.26, &encode(&sent, 0.005, 12.0));
        log.extend(train(9.0, &encode(&[159, 121], 0.5, 18.0)));
        let p = pulses(&log, 5, 0, u64::MAX, DEFAULT_STATES_PER_SECOND);
        let b = decode_ordered(&p, [2, 3, 1]);
        assert_eq!(b[0].class, PulseClass::Fast);
        assert_eq!(b[0].codes, [159, 121, 522, 539, 226, 565, 556, 10, 512]);
        assert_eq!(b[0].split_at_separator(), (vec![159, 121, 522, 539, 226, 565, 556], vec![512]));
        assert_eq!((b[1].class, b[1].codes.as_slice()), (PulseClass::Slow, &[159, 121][..]));
        assert_eq!(decode_ordered(&p, [1, 2, 3]), decode(&p));
        assert_eq!(decode(&p)[0].codes, sent);
        // Two-digit codes are as sent.
        let p = pulses(&train(0.0, &encode(&[23, 10, 15], 0.005, 12.0)), 5, 0, u64::MAX, DEFAULT_STATES_PER_SECOND);
        assert_eq!(decode_ordered(&p, [2, 3, 1])[0].codes, [23, 10, 15]);
    }

    /// Channel-9 commands become STO edges as `Periph` drives the pin: level = cmd & 0x10,
    /// commands that repeat the level are not edges, other channels are ignored. The same
    /// commands through a `Periph` give the same edges in its HSO 9 edge ring.
    #[test]
    fn hso_commands_become_sto_edges() {
        use crate::periph::{HsoEdge, Periph};
        let cmds: [u8; 10] = [0x09, 0x19, 0x16, 0x19, 0x19, 0x09, 0x06, 0x09, 0x19, 0x09];
        let mut p = Periph::new();
        p.hso_log_limit = 1_000;
        for (i, &cmd) in cmds.iter().enumerate() {
            let t = 100 + 50 * i as u16;
            p.write_sfr(0x0E, t as u8);
            p.write_sfr(0x0F, (t >> 8) as u8);
            p.write_sfr(0x0D, cmd);
            while p.hso_log.len() <= i {
                p.tick(12);
            }
        }
        let mut level = false;
        let mut edges = Vec::new();
        hso_changes(&p.hso_log, 9, &mut level, &mut edges);
        assert_eq!(edges.iter().map(|e| e.value).collect::<Vec<_>>(), [1, 0, 1, 0]);
        assert!(!level);
        let ring: Vec<HsoEdge> = p.hso_edges[9].iter().collect();
        assert_eq!(ring.len(), edges.len());
        for (r, e) in ring.iter().zip(&edges) {
            assert_eq!((r.state, r.high), (e.state, e.value == 1));
        }
        // The pulses: two, each from a rising to a falling change.
        let ps = pulses_from_hso(&p.hso_log, 9, 0, p.states, DEFAULT_STATES_PER_SECOND);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0].start, edges[0].state as f64 / 5e6);
        // From a state after the first rise, the line is taken low there: one pulse.
        assert_eq!(pulses_from_hso(&p.hso_log, 9, edges[1].state, p.states, DEFAULT_STATES_PER_SECOND).len(), 1);
    }

    #[test]
    fn malformed_trains_do_not_panic() {
        // 7,000 hyper pulses then one fast pulse: no digit accounting for hyper pulses
        let mut log = train(0.0, &vec![(0.002, 0.002); 7_000]);
        log.extend(train(100.0, &[(0.005, 0.005)]));
        let b = decode(&pulses(&log, 5, 0, u64::MAX, DEFAULT_STATES_PER_SECOND));
        assert_eq!(b.last().unwrap().codes, vec![10]);
        // a 6-digit fast "code" (six digits of 8) saturates instead of overflowing
        let digits: Vec<(f64, f64)> = (0..6).flat_map(|_| vec![(0.005, 0.005); 8].into_iter().chain([(0.005, 0.020)])).collect();
        let b = decode(&pulses(&train(0.0, &digits), 5, 0, u64::MAX, DEFAULT_STATES_PER_SECOND));
        assert_eq!(b[0].codes, vec![u16::MAX]);
    }

    /// A code part-way through its digits is not one until a code gap of quiet follows it: an
    /// 11 whose first digit alone has been sent does not read as 10.
    #[test]
    fn a_code_still_being_sent_is_not_read() {
        let slow = |start: f64| Pulse { start, width: 0.5, class: PulseClass::Slow };
        // 11 (1, gap 2 s, 1), a code gap, then the first pulse of the next 11.
        let p = [slow(0.0), slow(2.5), slow(7.0)];
        assert_eq!(decode_at(&p, [1, 2, 3], Some(8.0))[0].codes, vec![11]);
        assert_eq!(decode_at(&p, [1, 2, 3], Some(11.0))[0].codes, vec![11, 10], "quiet a code gap after: the one pulse is 10");
        assert_eq!(decode_at(&p, [1, 2, 3], None)[0].codes, vec![11, 10]);
        // A pulse lit at `now` is not read: 2 ms into a slow pulse is no fast pulse.
        let fast = |start: f64| Pulse { start, width: 0.01, class: PulseClass::Fast };
        let open = [fast(0.0), fast(0.03), fast(0.2), Pulse { start: 4.0, width: 0.02, class: PulseClass::Fast }];
        let b = decode_at(&open, [1, 2, 3], Some(4.02));
        assert_eq!((b.len(), b[0].pulses, b[0].codes.clone()), (1, 3, vec![11, 10]));
    }

    /// The digit being flashed: the slow pulses since the last next-digit gap, while the line is
    /// within a digit's gap of the last one.
    #[test]
    fn digit_count_counts_the_digit_being_flashed() {
        let slow = |start: f64| Pulse { start, width: 0.5, class: PulseClass::Slow };
        // A 2 (two pulses), the next-digit gap (2 s), then three pulses of the next digit.
        let p = [slow(0.0), slow(1.0), slow(3.5), slow(4.5), slow(5.5)];
        assert_eq!(digit_count(&p, 6.2), Some(3));
        assert_eq!(digit_count(&p[..2], 1.6), Some(2));
        assert_eq!(digit_count(&p, 9.0), None, "quiet past a digit's gap");
        assert_eq!(digit_count(&[], 1.0), None);
    }
}
