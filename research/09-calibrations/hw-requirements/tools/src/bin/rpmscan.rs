//! rpmscan: find the RAM words that hold engine speed, and their scale, from two runs.
//! usage: rpmscan <image> <pips/rev> [tick=1.0]
//! Runs the image twice for 4 s with a PIP square wave from 0.5 s (800 and 2400 rpm as the
//! strategy would see them at the given PIPs per rev), then lists every word in 0x0020-0x07FE
//! whose value is 2.9-3.1 times larger in the second run, with value / rpm in the first. A
//! strategy that counts engine speed from PIP period has such a word; its scale (1, 2, 4, 8, ...
//! counts per rpm) at the PIPs per rev it was given shows whether that matches its own PIPs per
//! revolution: the same word at half the scale means the strategy assumes half as many.
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::{Bus, Cpu};
fn run(rom: &[u8], pips: f64, rpm: f64, tick: f64) -> Vec<u16> {
    let mut bus = Bus::new();
    bus.load_rom(rom).unwrap();
    let mut cpu = Cpu::new(bus);
    cpu.bus.periph.ad_inputs = [0x200; 16];
    let sps = STATES_PER_SECOND as f64;
    let end = (4.0 * sps) as u64;
    let half = (sps * 60.0 / (rpm / tick * pips) / 2.0) as u64;
    let mut t = STATES_PER_SECOND / 2;
    while t < end {
        cpu.bus.periph.schedule_hsi_edge(t, 0, true);
        cpu.bus.periph.schedule_hsi_edge(t + half, 0, false);
        t += 2 * half;
    }
    let bp = (sps / 159.0 / 2.0) as u64;
    cpu.bus.periph.set_hsi_square_wave(2, bp);
    while cpu.states < end {
        cpu.step();
    }
    (0x20..0x800u16).step_by(2).map(|a| cpu.bus.peek16(a)).collect()
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&a[1]).unwrap();
    let pips: f64 = a[2].parse().unwrap();
    let tick: f64 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(1.0);
    let x = run(&rom, pips, 800.0, tick);
    let y = run(&rom, pips, 2400.0, tick);
    for (i, (&p, &q)) in x.iter().zip(y.iter()).enumerate() {
        if p >= 50 && p < 0xF000 {
            let r = q as f64 / p as f64;
            if (2.9..=3.1).contains(&r) {
                println!("{:04x}\t{p}\t{q}\tper_rpm={:.3}", 0x20 + 2 * i, p as f64 / 800.0);
            }
        }
    }
}
