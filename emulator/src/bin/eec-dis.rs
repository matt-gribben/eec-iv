//! Linear disassembler: `eec-dis <rom.bin> [start_hex] [count]`
//!
//! 8065 (EEC-V) images are decoded with the 8065 opcodes (ROMBANK and ALT prefixes, BANKn,
//! RETEI). The start may name a bank, `bank:addr` (e.g. `8:2155`); without one it is the boot
//! bank 8. Each line then shows the bank: `8:2155: 10,01,ef,..  rombank 1; call b393`.
//!
//! `--asm` prints assembler source instead (`docs/plans/assembler.md`): `.cpu`, `.org`, then
//! one instruction per line in the syntax `eec-asm` reads, so the output reassembles to the
//! same bytes. A large count runs to the end of the bank.
use eec_emu::{decode_8065, Bus, CpuKind};

fn main() {
    let mut args: Vec<String> = std::env::args().collect();
    let asm = args.iter().any(|a| a == "--asm");
    args.retain(|a| a != "--asm");
    if args.len() < 2 {
        eprintln!("usage: eec-dis <rom.bin> [[bank:]start_hex=2000] [count=64] [--asm]");
        std::process::exit(2);
    }
    let image = eec_emu::bounded::read_file(&args[1], eec_emu::bounded::MAX_IMAGE_BYTES).unwrap_or_else(|e| {
        eprintln!("{}: {}", args[1], e);
        std::process::exit(1)
    });
    let mut bus = Bus::new();
    if let Err(e) = bus.load_rom(&image) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
    let hex = |s: &str| u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or_else(|_| {
        eprintln!("bad address {s}");
        std::process::exit(2)
    });
    let (bank, mut pc) = match args.get(2) {
        Some(s) => match s.split_once(':') {
            Some((b, a)) => (Some(u8::from_str_radix(b, 16).expect("bank")), hex(a)),
            None => (None, hex(s)),
        },
        None => (None, 0x2000),
    };
    let count: usize = args.get(3).map(|s| s.parse().expect("count")).unwrap_or(64);
    if asm {
        let (cpu, bank) = (bus.kind(), bank.unwrap_or(8));
        let bytes: Vec<u8> = (pc..=0xFFFF).map(|a| if cpu == CpuKind::I8065 { bus.peek65(bank, a) } else { bus.peek8(a) }).collect();
        let src = eec_emu::asm::disassemble(cpu, pc, &bytes);
        if cpu == CpuKind::I8065 {
            println!("; bank {bank:x}");
        }
        for line in src.lines().take(count.saturating_add(2)) {
            println!("{line}");
        }
        return;
    }
    if bus.kind() == CpuKind::I8065 {
        let bank = bank.unwrap_or(8);
        if let Some(info) = &bus.image {
            println!("# {}", info.summary());
        }
        for _ in 0..count {
            let ins = decode_8065(pc, |a| bus.peek65(bank, a));
            let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek65(bank, pc.wrapping_add(i)))).collect();
            // A banked instruction can carry 7 bytes (20 characters): one space always follows.
            println!("{:x}:{:04x}: {:<19} {}", bank, pc, bytes.join(","), ins);
            pc = pc.wrapping_add(ins.len as u16);
        }
        return;
    }
    for _ in 0..count {
        let ins = eec_emu::decode(pc, |a| bus.peek8(a));
        let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek8(pc.wrapping_add(i)))).collect();
        println!("{:04x}: {:<20}{}", pc, bytes.join(","), ins);
        pc = pc.wrapping_add(ins.len as u16);
    }
}
