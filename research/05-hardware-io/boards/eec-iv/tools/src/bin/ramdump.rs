//! Run one image with a PIP square wave and print the RAM words (0x0010-0x04FF, 0x0800-0x0BFF)
//! at the end, one "addr value" line each. Comparing dumps at two RPMs finds RPM-like words,
//! whose scale gives the tick the image was built for.
//! Usage: ramdump <path-filter> <pips_per_rev> <rpm> <seconds>
use eec_emu::Cpu;
use eec_emu::periph::STATES_PER_SECOND;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (_path, bus) = boardscan::images(Some(&a[1])).into_iter().next().expect("no image");
    let pips: f64 = a[2].parse().unwrap();
    let rpm: f64 = a[3].parse().unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    let mut t = STATES_PER_SECOND / 5;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
    while cpu.states < end { cpu.step(); }
    for addr in (0x10u16..0x500).chain(0x800..0xC00).step_by(2) { println!("{addr:04x} {}", cpu.bus.peek16(addr)); }
}
