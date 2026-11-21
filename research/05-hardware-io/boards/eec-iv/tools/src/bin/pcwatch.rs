//! Run one image with a PIP square wave and, each time the CPU reaches PC, print the time
//! (master-timer value and machine state) and a register byte, interleaved with HSO pin events.
//! Usage: pcwatch <path-filter> <pips_per_rev> <rpm> <seconds> <pc hex> <reg hex> [max lines]
use eec_emu::Cpu;
use eec_emu::periph::STATES_PER_SECOND;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (path, bus) = boardscan::images(Some(&a[1])).into_iter().next().expect("no image");
    let pips: f64 = a[2].parse().unwrap();
    let rpm: f64 = a[3].parse().unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let pc = u16::from_str_radix(&a[5], 16).unwrap();
    let reg = u16::from_str_radix(&a[6], 16).unwrap();
    let max: usize = a.get(7).map(|s| s.parse().unwrap()).unwrap_or(200);
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.hso_log_limit = 10_000_000;
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    let mut t = STATES_PER_SECOND / 5;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
    let from = end.saturating_sub(STATES_PER_SECOND / 10);
    let mut hits = Vec::new();
    while cpu.states < end {
        if cpu.pc == pc && cpu.states >= from { hits.push((cpu.states, cpu.bus.peek8(reg))); }
        cpu.step();
    }
    println!("# {path}: PC {pc:04x} reg {reg:02x}, last 0.1 s; HSO pin events (ch<10) interleaved");
    let mut ev: Vec<(u64, String)> = hits.iter().map(|(s, v)| (*s, format!("PC {pc:04x} R{reg:02x}={v:02x}"))).collect();
    for e in &cpu.bus.periph.hso_log { if e.state >= from && e.cmd & 0xF < 10 {
        ev.push((e.state, format!("HSO ch{} {}", e.cmd & 0xF, if e.cmd & 0x10 != 0 { "set" } else { "clr" }))); } }
    ev.sort();
    for (s, t) in ev.iter().take(max) { println!("{:.6}\t{t}", *s as f64 / STATES_PER_SECOND as f64); }
}
