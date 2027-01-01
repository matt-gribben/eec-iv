//! Linear disassembler: `eec-dis <rom.bin> [start_hex] [count] [--bank-map B,...] [--short-bank B]`
//!
//! 8065 (EEC-V) images are decoded with the 8065 opcodes (ROMBANK and ALT prefixes, BANKn,
//! RETEI). The start may name a bank, `bank:addr` (e.g. `8:2155`); without one it is the boot
//! bank 8. Each line then shows the bank: `8:2155: 10,01,ef,..  rombank 1; call b393`.
//!
//! `--asm` prints assembler source instead (`docs/plans/assembler.md`): `.cpu`, `.org`, then
//! one instruction per line in the syntax `eec-asm` reads, so the output reassembles to the
//! same bytes. A large count runs to the end of the bank.
use eec_emu::{addr::MAX_BANK, decode_8065, image::BankLayout, Bus, CpuKind};

const USAGE: &str = "usage: eec-dis <rom.bin> [[bank:]start_hex=2000] [count=64] [--asm]
               [--bank-map B,... [--short-bank B]]
  Banks are hexadecimal, in file order. For 216 KiB give the CPU bank of the 48 KiB slot.";

fn usage_error(msg: &str) -> ! {
    eprintln!("{msg}\n{USAGE}");
    std::process::exit(2)
}

fn bank_number(s: &str) -> u8 {
    u8::from_str_radix(s.trim(), 16).ok().filter(|&b| b <= MAX_BANK).unwrap_or_else(|| usage_error("expected a hexadecimal bank (0-F)"))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut positional = Vec::new();
    let (mut asm, mut map, mut short) = (false, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--asm" => asm = true,
            "--bank-map" if map.is_none() => {
                let list = args.next().unwrap_or_else(|| usage_error("--bank-map needs a list"));
                let banks: Vec<_> = list.split(',').take(5).map(bank_number).collect();
                if banks.len() > 4 {
                    usage_error("expected at most four file slots");
                }
                map = Some(banks);
            }
            "--short-bank" if short.is_none() => {
                short = Some(bank_number(&args.next().unwrap_or_else(|| usage_error("--short-bank needs a bank"))));
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ if arg.starts_with('-') => usage_error(&format!("unknown or repeated option {arg}")),
            _ if positional.len() < 3 => positional.push(arg),
            _ => usage_error("unexpected extra argument"),
        }
    }
    if short.is_some() && map.is_none() {
        usage_error("--short-bank goes with --bank-map");
    }
    let layout = map.map(|map| BankLayout { map, short });
    let Some(path) = positional.first() else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let image = eec_emu::bounded::read_file(path, eec_emu::bounded::MAX_IMAGE_BYTES).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        std::process::exit(1)
    });
    let mut bus = Bus::new();
    if let Err(e) = bus.load_rom_with_layout(&image, layout.as_ref()) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
    let hex = |s: &str| u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or_else(|_| {
        eprintln!("bad address {s}");
        std::process::exit(2)
    });
    let (bank, mut pc) = match positional.get(1) {
        Some(s) => match s.split_once(':') {
            Some((b, a)) => (Some(bank_number(b)), hex(a)),
            None => (None, hex(s)),
        },
        None => (None, 0x2000),
    };
    let count: usize = positional.get(2).map(|s| s.parse().unwrap_or_else(|_| usage_error("expected a decimal count"))).unwrap_or(64);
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
