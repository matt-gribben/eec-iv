//! regpeek <image> <steps> <reg-hex>...: run an 8065 image headless with the expander echo
//! responder (as `eec-run --lsi-echo`), then print the named register words.
use eec_emu::bus65::LsiModel;
use eec_emu::machine_with_rom;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = std::fs::read(&a[1]).unwrap();
    let steps: u64 = a[2].parse().unwrap();
    let mut cpu = machine_with_rom(&img).unwrap();
    if let Some(x) = cpu.bus.x65.as_deref_mut() { x.lsi = LsiModel::EchoA; }
    for _ in 0..steps { cpu.step(); }
    let name = a[1].rsplit('/').next().unwrap();
    for r in &a[3..] {
        let r = usize::from_str_radix(r, 16).unwrap();
        let v = cpu.bus.mem[r] as u16 | (cpu.bus.mem[r + 1] as u16) << 8;
        println!("{name} R{r:02x} = {v:#06x}  (watchdog resets {})", cpu.stats.watchdog_resets);
    }
}
