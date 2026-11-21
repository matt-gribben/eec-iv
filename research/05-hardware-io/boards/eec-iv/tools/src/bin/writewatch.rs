//! Which instructions change a RAM word: run one image with a PIP square wave and count, per
//! instruction address, the steps after which the word at ADDR changed (last value kept).
//! Usage: writewatch <path-filter> <pips_per_rev> <rpm> <seconds> <addr hex>
use eec_emu::Cpu;
use eec_emu::periph::STATES_PER_SECOND;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (path, bus) = boardscan::images(Some(&a[1])).into_iter().next().expect("no image");
    let pips: f64 = a[2].parse().unwrap();
    let rpm: f64 = a[3].parse().unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let addr = u16::from_str_radix(&a[5], 16).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    let mut t = STATES_PER_SECOND / 5;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
    let mut by: BTreeMap<u16, (u64, u16)> = BTreeMap::new();
    while cpu.states < end {
        let pc = cpu.pc;
        let before = cpu.bus.peek16(addr);
        cpu.step();
        let after = cpu.bus.peek16(addr);
        if after != before { let r = by.entry(pc).or_default(); r.0 += 1; r.1 = after; }
    }
    println!("# {path}: instructions that changed word {addr:04x} (count, last value)");
    for (pc, (n, v)) in by { println!("{pc:04x}\t{n}\t{v}"); }
}
