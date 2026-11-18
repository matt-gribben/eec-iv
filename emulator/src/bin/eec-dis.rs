//! Linear disassembler: `eec-dis <rom.bin> [start_hex] [count]`
use eec_emu::Bus;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: eec-dis <rom.bin> [start_hex=2000] [count=64]");
        std::process::exit(2);
    }
    let image = std::fs::read(&args[1]).unwrap_or_else(|e| {
        eprintln!("{}: {}", args[1], e);
        std::process::exit(1)
    });
    let mut bus = Bus::new();
    if let Err(e) = bus.load_rom(&image) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
    let mut pc = args.get(2).map(|s| u16::from_str_radix(s.trim_start_matches("0x"), 16).expect("start")).unwrap_or(0x2000);
    let count: usize = args.get(3).map(|s| s.parse().expect("count")).unwrap_or(64);
    for _ in 0..count {
        let ins = eec_emu::decode(pc, |a| bus.peek8(a));
        let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek8(pc.wrapping_add(i)))).collect();
        println!("{:04x}: {:<20}{}", pc, bytes.join(","), ins);
        pc = pc.wrapping_add(ins.len as u16);
    }
}
