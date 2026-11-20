//! A synthetic DCL host that carries on past the baud switch into CART mode, with a minimal
//! model of the CART frame cycle. Evidence for `cart-register-map.md`.
//!
//! Usage: `carthost <path-substring> [seconds] [TAB:CMD:MAP:STRIDE:ESIZE] [ADDR=VAL ...] [map4]`
//!
//! UART phase (HWREF §16-4): from 2000 ms the host sends Echo Module ID, 100 ms of nothing, then
//! Go CART, one byte every 5 ms, by putting the byte in the receive buffer nn03, setting the CSR
//! (nn28) to 0x05 (receive full, UART mode) and pending the external interrupt (vector 0x2018).
//!
//! CART phase (HWREF §16-3), entered when the CCR (nn29) has bit 3 (UART) clear and bit 4
//! (interrupt enable) set. At the end of each frame the model:
//! - reads the frame length (nn27, low nibble) and the transmit control register (nn20/21);
//! - for each slot s < FLR: TCR bit s = 1 -> the ECU's word in IWs is logged; TCR bit s = 0 ->
//!   the host's word is put in IWs, or 0xFFFF if the host is silent (HWREF §16-3.3.2: "If a start
//!   bit is not detected by the end of the slot ... data FFFF is loaded");
//! - sets TCR back to 0x8000 (HWREF §16-3.2.6: reset at the end of every frame);
//! - pends the external interrupt for the next frame (HWREF §16-3.2.12) while CCR bit 4 is set.
//! Frame time = (2 + FLR) slots x 24 bits at the CCR baud rate (HWREF Table 16-4).
//! Nothing else is modelled: the CSR is left at 0, error registers are not kept.
//!
//! Host script (one block = frames 0-F; the host's command words go in IW1 of frames 0-3 as
//! frame0 = 01 B0, frame1 = FF 5F, frame2 = command token, frame3 = parameter, the layout of
//! babroval's DCL_communication_map.pdf):
//!   blocks 0-1 silent; 2: 81/4 param 0 (baud 2400); 3 silent; 4: 01/4 (clear DCL errors);
//!   5: 41/6 (transmit PID map; the map words follow in the data slots of block 6);
//!   6-8: 21/6 (read PID values); 9-10: 26/4 (read codes); 11: 03/1 (status); then silent.
//! With the last argument (all hex: the strategy's 3-byte PID table [address lo, hi, flags],
//! the RAM byte holding the latched command, the RAM PID map, its bytes per frame row and
//! bytes per entry) each PID value word is checked against the RAM the table names, read at
//! the end of the frame that carried it. `ADDR=VAL` (hex) patches one image byte before reset,
//! e.g. a calibration byte that switches DCL off. `map4` sends only four PID map words per
//! frame and leaves the fifth data slot silent, as babroval's capture shows.

use dclscan::*;
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Cpu, Event};

const PAGE: u16 = 0x0900;
const MS: u64 = STATES_PER_SECOND / 1000;

/// Word with the HWREF §16-7 parity nibble: N3 = A ^ N0 ^ N1 ^ N2 in bits 12-15.
fn vp_word(lo: u8, nib: u8) -> u16 {
    let vp = 0xA ^ (lo & 0xF) ^ (lo >> 4) ^ (nib & 0xF);
    lo as u16 | ((vp as u16) << 12) | (((nib & 0xF) as u16) << 8)
}
fn vp_ok(w: u16) -> bool {
    ((w & 0xF) ^ (w >> 4 & 0xF) ^ (w >> 8 & 0xF) ^ (w >> 12 & 0xF)) == 0xA
}
fn bytes(w: u16) -> String {
    format!("{:02X} {:02X}", w & 0xFF, w >> 8)
}

/// PID map sent in block 6: PIDs per frame (5 data slots at FLR 7; ECU frame row f).
const PID_ROWS: [[u8; 5]; 4] = [
    [0x01, 0x11, 0x09, 0x0D, 0x0E],
    [0x06, 0x10, 0x05, 0x0F, 0x15],
    [0x0C, 0x04, 0x08, 0x0B, 0x17],
    [0x1A, 0x1B, 0x02, 0x03, 0x12],
];

struct Host {
    block: i32,
    started: bool,
    map4: bool,
}

impl Host {
    /// (command, nibble, param) the host sends in this block, if any.
    fn cmd(&self) -> Option<(u8, u8, u8)> {
        match self.block {
            2 => Some((0x81, 4, 0x00)),
            4 => Some((0x01, 4, 0)),
            5 => Some((0x41, 6, 0)),
            6..=8 => Some((0x21, 6, 0)),
            9 | 10 => Some((0x26, 4, 0)),
            11 => Some((0x03, 1, 0)),
            _ => None,
        }
    }
    /// The host's word for receive slot `slot` of ECU frame `f`.
    fn word(&self, f: u8, slot: usize) -> Option<u16> {
        if slot == 1 && f <= 3 {
            let (c, n, p) = self.cmd()?;
            return Some(match f {
                0 => vp_word(0x01, 0),
                1 => vp_word(0xFF, 0xF),
                2 => vp_word(c, n),
                _ => vp_word(p, 0),
            });
        }
        if slot >= 2 && self.block == 6 {
            let row = PID_ROWS[(f as usize) % 4];
            if self.map4 && slot - 2 >= 4 {
                return None;
            }
            return row.get(slot - 2).map(|&p| vp_word(p, 8));
        }
        None
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let e = catalog("eec-iv").into_iter().find(|e| e.path.contains(a[1].as_str())).expect("no such image");
    let secs: f64 = a.get(2).map_or(8.0, |s| s.parse().unwrap());
    let pidtab: Option<Vec<u16>> = a
        .get(3)
        .filter(|s| s.contains(':'))
        .map(|s| s.split(':').map(|x| u16::from_str_radix(x, 16).unwrap()).collect());
    let mut bus = load(&e.bytes).unwrap();
    for arg in a.iter().skip(3).filter(|s| s.contains('=')) {
        let (ad, v) = arg.split_once('=').unwrap();
        let ad = u16::from_str_radix(ad, 16).unwrap();
        let v = u8::from_str_radix(v, 16).unwrap();
        println!("; patch {ad:04x}: {:02x} -> {v:02x}", bus.peek8(ad));
        bus.mem[ad as usize] = v;
        assert_eq!(bus.peek8(ad), v, "patch did not take");
    }
    let mut cpu = Cpu::new(bus);
    println!("; {}  {}", e.path, key_of(&cpu.bus, &eec_emu::identity::code_map(&cpu.bus)));
    let end = (secs * STATES_PER_SECOND as f64) as u64;

    let echo = [0u8, 0, 0, 0, 0, 1, 0x82, 0, 0, 0, 0x83];
    let go = [0u8, 0, 0, 0, 0, 1, 0x04, 0, 0, 0, 0x05];
    let mut uart: Vec<(u64, u8)> = Vec::new();
    for (i, &b) in echo.iter().enumerate() {
        uart.push((2000 * MS + i as u64 * 5 * MS, b));
    }
    for (i, &b) in go.iter().enumerate() {
        uart.push((2155 * MS + i as u64 * 5 * MS, b));
    }
    let mut ui = 0usize;
    let mut last_utb = cpu.bus.mem[(PAGE | 1) as usize];
    let mut last_ccr = cpu.bus.mem[(PAGE | 0x29) as usize];
    let mut cart = false;
    let mut next_frame: Option<u64> = None;
    let mut setup_at: Option<u64> = None;
    let mut host = Host { block: -1, started: false, map4: a.iter().any(|x| x == "map4") };
    let mut frames = 0u32;
    let mut ints = 0u64;
    let m = |cpu: &Cpu, a: u16| cpu.bus.mem[a as usize];

    while cpu.states < end {
        let t = cpu.states;
        if !cart {
            if let Some(&(at, b)) = uart.get(ui) {
                if t >= at {
                    cpu.bus.mem[(PAGE | 0x28) as usize] = 0x05;
                    cpu.bus.mem[(PAGE | 0x03) as usize] = b;
                    cpu.bus.periph.int_pending |= 0x10;
                    ui += 1;
                }
            }
        }
        if let Some(at) = setup_at {
            // Half a millisecond after the frame interrupt the handler has set up the frame:
            // time the frame from its FLR and baud.
            if t >= at {
                setup_at = None;
                let ccr = m(&cpu, PAGE | 0x29);
                let flr = (m(&cpu, PAGE | 0x27) & 0xF) as u64;
                let baud = 2400u64 << (ccr & 3);
                let dur = (2 + flr) * 24 * STATES_PER_SECOND / baud;
                next_frame = Some(at - MS / 2 + dur);
            }
        }
        if let Some(at) = next_frame {
            if t >= at {
                next_frame = None;
                let ccr = m(&cpu, PAGE | 0x29);
                let flr = (m(&cpu, PAGE | 0x27) & 0xF) as usize;
                let tcr = m(&cpu, PAGE | 0x20) as u16 | (m(&cpu, PAGE | 0x21) as u16) << 8;
                let iw = |cpu: &Cpu, s: usize| {
                    let b = PAGE + 2 * s as u16;
                    m(cpu, b) as u16 | (m(cpu, b + 1) as u16) << 8
                };
                let fid = if tcr & 1 == 1 { (iw(&cpu, 0) >> 8 & 0xF) as u8 } else { 0xFF };
                if fid == 0 {
                    host.block += 1;
                    host.started = true;
                }
                let mut line = format!(
                    "{:7.2}ms b{:<2} {:5} FLR={:<2} TCR={:04x} F{:X}:",
                    t as f64 / MS as f64,
                    host.block,
                    2400u32 << (ccr & 3),
                    flr,
                    tcr,
                    fid & 0xF
                );
                let mut notes = Vec::new();
                for s in 0..flr {
                    if tcr >> s & 1 == 1 {
                        let w = iw(&cpu, s);
                        line += &format!(" {}", bytes(w));
                        if !vp_ok(w) {
                            line += "!";
                        }
                        if let Some(p) = &pidtab {
                            if s >= 2 && m(&cpu, p[1]) == 0x21 {
                                notes.push((s, w));
                            }
                        }
                    } else {
                        let hw = if host.started { host.word(fid, s) } else { None };
                        let w = hw.unwrap_or(0xFFFF);
                        cpu.bus.mem[(PAGE + 2 * s as u16) as usize] = w as u8;
                        cpu.bus.mem[(PAGE + 2 * s as u16 + 1) as usize] = (w >> 8) as u8;
                        line += &if hw.is_some() { format!(" [{}]", bytes(w)) } else { " ....".into() };
                    }
                }
                println!("{line}");
                if let Some(p) = &pidtab {
                    let (tab, map, stride, esz) = (p[0], p[2], p[3], p[4]);
                    // PID read: the map row for this frame is what the ECU used; report each word.
                    for (s, w) in notes {
                        let row = map + fid as u16 * stride + (s as u16 - 2) * esz;
                        let pid = m(&cpu, row);
                        if pid == 0 {
                            continue;
                        }
                        let ent = tab + 3 * (pid as u16 - 1);
                        let addr = cpu.bus.peek8(ent) as u16 | (cpu.bus.peek8(ent + 1) as u16) << 8;
                        let fl = cpu.bus.peek8(ent + 2);
                        let raw = if fl & 0x80 != 0 { cpu.bus.peek16(addr) } else { cpu.bus.peek8(addr) as u16 };
                        let exp = (raw >> (fl & 0xF)) & 0xFFF;
                        println!(
                            "            slot {s} PID {pid:02X}: table {ent:04x} -> [{addr:04x}] {} >>{} = {exp:03x}; word value {:03x}{}",
                            if fl & 0x80 != 0 { "word" } else { "byte" },
                            fl & 0xF,
                            w & 0xFFF,
                            if exp == w & 0xFFF { "" } else { " (RAM changed since)" }
                        );
                    }
                }
                cpu.bus.mem[(PAGE | 0x20) as usize] = 0x00;
                cpu.bus.mem[(PAGE | 0x21) as usize] = 0x80;
                cpu.bus.mem[(PAGE | 0x28) as usize] = 0x00;
                frames += 1;
                if ccr & 0x10 != 0 && ccr & 0x48 == 0 {
                    cpu.bus.periph.int_pending |= 0x10;
                    setup_at = Some(t + MS / 2);
                } else {
                    println!("; CCR {:02x}: {}; frames stop", ccr, ccr_text(ccr));
                    cart = false;
                }
            }
        }
        let pc = cpu.pc;
        let ev = cpu.step();
        if let Event::Interrupt { bit: 4, .. } = ev {
            ints += 1;
        }
        let utb = m(&cpu, PAGE | 1);
        if utb != last_utb && !cart {
            println!("{:7.2}ms UTB(0901) <- {:02x} at {:04x}", cpu.states as f64 / MS as f64, utb, pc);
            last_utb = utb;
        }
        let ccr = m(&cpu, PAGE | 0x29);
        if ccr != last_ccr {
            println!("{:7.2}ms CCR(0929) <- {:02x} at {:04x}  {}", cpu.states as f64 / MS as f64, ccr, pc, ccr_text(ccr));
            last_ccr = ccr;
            if !cart && ccr & 0x18 == 0x10 && ccr & 0x40 == 0 {
                cart = true;
                // CART reset values (HWREF Table 16-6): FLR 0F, TCR 8000.
                cpu.bus.mem[(PAGE | 0x27) as usize] = 0x0F;
                cpu.bus.mem[(PAGE | 0x20) as usize] = 0x00;
                cpu.bus.mem[(PAGE | 0x21) as usize] = 0x80;
                cpu.bus.mem[(PAGE | 0x28) as usize] = 0x00;
                next_frame = Some(cpu.states + MS);
                println!("; CART mode: frame cycle starts");
            }
        }
    }
    println!("; {frames} frames, {ints} external interrupts taken");
}
