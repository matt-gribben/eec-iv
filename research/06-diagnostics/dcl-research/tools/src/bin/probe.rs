//! Run one 8061 image from reset (idle inputs) until a PC is first reached, then print the
//! register file and any requested memory words.
//!
//! Usage: `probe <path-substring> <pc-hex> <seconds> [addr-hex ...]`
//! An address written as `Rxx+d` prints the word at (word register xx) + d.

use dclscan::*;
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::Cpu;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let e = catalog("eec-iv").into_iter().find(|e| e.path.contains(a[1].as_str())).expect("no such image");
    let pc = u16::from_str_radix(&a[2], 16).unwrap();
    let secs: f64 = a[3].parse().unwrap();
    let mut cpu = Cpu::new(load(&e.bytes).unwrap());
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    while cpu.pc != pc && cpu.states < end {
        cpu.step();
    }
    if cpu.pc != pc {
        println!("{}: {pc:04x} not reached in {secs} s ({} instructions)", e.path, cpu.stats.instructions);
        return;
    }
    println!("{}: reached {pc:04x} at state {} ({:.3} s)", e.path, cpu.states, cpu.states as f64 / STATES_PER_SECOND as f64);
    for row in (0x00..0x100u16).step_by(16) {
        let w: Vec<String> = (0..16).step_by(2).map(|i| format!("{:04x}", cpu.bus.peek16(row + i))).collect();
        println!("R{row:02x}: {}", w.join(" "));
    }
    for s in &a[4..] {
        let addr = if let Some(r) = s.strip_prefix('R') {
            let (reg, d) = r.split_once('+').unwrap_or((r, "0"));
            let base = cpu.bus.peek16(u16::from_str_radix(reg, 16).unwrap());
            base.wrapping_add(u16::from_str_radix(d, 16).unwrap())
        } else {
            u16::from_str_radix(s, 16).unwrap()
        };
        println!("{s} = [{addr:04x}] = {:04x} (byte {:02x})", cpu.bus.peek16(addr), cpu.bus.peek8(addr));
    }
}
