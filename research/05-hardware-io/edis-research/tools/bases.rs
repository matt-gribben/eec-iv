use eec_emu::{Cpu, identity};
use eec_emu::periph::STATES_PER_SECOND;
fn main() {
    let imgs = edisscan::images();
    let res: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = imgs.into_iter().map(|(path, bus)| s.spawn(move || {
            let sid = identity::identify(&bus).key().to_string();
            let mut cpu = Cpu::new(bus);
            while cpu.states < STATES_PER_SECOND / 2 { cpu.step(); }
            let r: Vec<String> = (0xf0..0x100).step_by(2).map(|x| format!("{:04x}", cpu.bus.peek16(x))).collect();
            format!("{sid}\t{}\t{}", path.trim_start_matches("eec-iv/"), r.join(" "))
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in res { println!("{r}"); }
}
