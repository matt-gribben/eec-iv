//! Which instructions issue HSO commands for a channel: run one image with a PIP square wave and
//! count, per instruction address, the commands pushed into the HSO file for that channel.
//! Usage: hsowriters <path-filter> <pips_per_rev> <rpm> <seconds> <channel 0-15>
use eec_emu::Cpu;
use eec_emu::periph::STATES_PER_SECOND;
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (path, bus) = boardscan::images(Some(&a[1])).into_iter().next().expect("no image");
    let pips: f64 = a[2].parse().unwrap();
    let rpm: f64 = a[3].parse().unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let want: u8 = a[5].parse().unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let end = (secs * STATES_PER_SECOND as f64) as u64;
    let period = STATES_PER_SECOND as f64 * 60.0 / (rpm * pips);
    let half = (period / 2.0).round() as u64;
    let mut t = STATES_PER_SECOND / 5;
    while t < end { cpu.bus.periph.schedule_hsi_edge(t, 0, true); cpu.bus.periph.schedule_hsi_edge(t + half, 0, false); t += 2 * half; }
    let mut by: BTreeMap<u16, (u64, u8)> = BTreeMap::new();
    while cpu.states < end {
        let pc = cpu.pc;
        let n = cpu.bus.periph.hso_cam.len();
        cpu.step();
        let cam = &cpu.bus.periph.hso_cam;
        if cam.len() == n + 1 {
            let e = cam[cam.len() - 1];
            if e.cmd & 0xF == want { let r = by.entry(pc).or_default(); r.0 += 1; r.1 = e.cmd; }
        }
    }
    println!("# {path}: instructions that pushed HSO channel {want} commands (count, last command)");
    for (pc, (n, c)) in by { println!("{pc:04x}\t{n}\t{c:#04x}"); }
}
