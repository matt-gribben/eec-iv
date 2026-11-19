use eec_emu::Cpu;
use eec_emu::periph::STATES_PER_SECOND;
fn main() {
    for p in std::env::args().skip(1) {
        let mut cpu = Cpu::new(edisscan::load(&p));
        while cpu.states < STATES_PER_SECOND { cpu.step(); }
        println!("{p}: hsi_mask {:02x} int_mask {:02x} pc {:04x}", cpu.bus.periph.hsi_mask, cpu.bus.periph.int_mask, cpu.pc);
    }
}
