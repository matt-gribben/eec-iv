//! peek: run an 8061 image with a PIP square wave and print words at given times.
//! usage: peek <image> <pips/rev> <rpm> <secs> [ad=CH:HEX ...] [at=SECS ...] EXPR ...
//! EXPR: `Rxx` (word at register xx), `[Rxx+d]` (word at register xx's value + d, hex),
//! `bXXXX` (byte at address XXXX), `wXXXX` (word at address XXXX). Printed at each `at=` time
//! (default: the end). PIP starts at 0.5 s. `chg=XXXX` prints the PC, time and new value each
//! time the byte at XXXX changes (first 40 changes). `sq=L:HZ` adds a square wave on HSI line L;
//! `low=L` holds line L low.
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu};
fn eval(cpu: &Cpu, e: &str) -> u16 {
    let b = &cpu.bus;
    if let Some(x) = e.strip_prefix('R') {
        return b.peek16(u16::from_str_radix(x, 16).unwrap());
    }
    if let Some(x) = e.strip_prefix('b') {
        return b.peek8(u16::from_str_radix(x, 16).unwrap()) as u16;
    }
    if let Some(x) = e.strip_prefix('w') {
        return b.peek16(u16::from_str_radix(x, 16).unwrap());
    }
    let x = e.trim_start_matches("[R").trim_end_matches(']');
    let (r, d) = x.split_once('+').unwrap();
    let base = b.peek16(u16::from_str_radix(r, 16).unwrap());
    b.peek16(base.wrapping_add(u16::from_str_radix(d, 16).unwrap()))
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&a[1]).unwrap();
    let pips: f64 = a[2].parse().unwrap();
    let rpm: f64 = a[3].parse().unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let mut ats = Vec::new();
    let mut exprs = Vec::new();
    let mut chg: Vec<u16> = Vec::new();
    for x in &a[5..] {
        if let Some(v) = x.strip_prefix("ad=") {
            let (c, val) = v.split_once(':').unwrap();
            cpu.bus.periph.ad_inputs[c.parse::<usize>().unwrap()] = u16::from_str_radix(val, 16).unwrap();
        } else if let Some(v) = x.strip_prefix("sq=") {
            let (l, hz) = v.split_once(':').unwrap();
            let half = (STATES_PER_SECOND as f64 / hz.parse::<f64>().unwrap() / 2.0) as u64;
            cpu.bus.periph.set_hsi_square_wave(l.parse().unwrap(), half);
        } else if let Some(v) = x.strip_prefix("low=") {
            let p = cpu.bus.periph.hsi_pins() & !(1u8 << v.parse::<u8>().unwrap());
            cpu.bus.periph.set_hsi_pins(p);
        } else if let Some(v) = x.strip_prefix("chg=") {
            chg.push(u16::from_str_radix(v, 16).unwrap());
        } else if let Some(v) = x.strip_prefix("at=") {
            ats.push((v.parse::<f64>().unwrap() * STATES_PER_SECOND as f64) as u64);
        } else {
            exprs.push(x.clone());
        }
    }
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    ats.push(end);
    let sps = STATES_PER_SECOND as f64;
    let half = (sps * 60.0 / (rpm * pips) / 2.0) as u64;
    let mut t = STATES_PER_SECOND / 2;
    while t < end {
        cpu.bus.periph.schedule_hsi_edge(t, 0, true);
        cpu.bus.periph.schedule_hsi_edge(t + half, 0, false);
        t += 2 * half;
    }
    let mut i = 0;
    let mut last: Vec<u8> = chg.iter().map(|&a| cpu.bus.peek8(a)).collect();
    let mut nchg = 0;
    while cpu.states < end {
        let pc = cpu.pc;
        cpu.step();
        for (k, &a) in chg.iter().enumerate() {
            let v = cpu.bus.peek8(a);
            if v != last[k] && nchg < 40 {
                println!("chg {a:04x} = {v:02x} at pc {pc:04x} t={:.4}s", cpu.states as f64 / sps);
                nchg += 1;
            }
            last[k] = v;
        }
        if i < ats.len() && cpu.states >= ats[i] {
            let v: Vec<String> = exprs.iter().map(|e| format!("{e}={:04x}", eval(&cpu, e))).collect();
            println!("t={:.2}s {}", cpu.states as f64 / sps, v.join(" "));
            i += 1;
        }
    }
}
