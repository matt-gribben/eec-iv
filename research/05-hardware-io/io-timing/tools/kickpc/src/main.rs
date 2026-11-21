//! kickpc <image> <steps>: run an image headless (as eec-run does) and count, per PC, the
//! instructions during which the watchdog-reference counter rose, and by how much.
use eec_emu::machine_with_rom;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = std::fs::read(&a[1]).unwrap();
    let steps: u64 = a[2].parse().unwrap();
    let mut cpu = machine_with_rom(&img).unwrap();
    let mut per: BTreeMap<(u8, u16), (u64, u64)> = BTreeMap::new();
    let mut total = 0u64;
    for _ in 0..steps {
        let bank = cpu.bus.x65.as_deref().map(|_| cpu.fetch_bank()).unwrap_or(0);
        let pc = cpu.pc;
        let k0 = cpu.bus.periph.watchdog_kicks;
        cpu.step();
        let d = cpu.bus.periph.watchdog_kicks.wrapping_sub(k0);
        if d > 0 {
            let e = per.entry((bank, pc)).or_default();
            e.0 += 1;
            e.1 += d as u64;
            total += d as u64;
        }
    }
    println!("image {}  steps {}  watchdog references counted {}", a[1].rsplit('/').next().unwrap(), steps, total);
    println!("bank:pc   instructions  references");
    for ((b, p), (n, d)) in per {
        println!("{:x}:{:04x}  {:>10}  {:>10}", b, p, n, d);
    }
}
