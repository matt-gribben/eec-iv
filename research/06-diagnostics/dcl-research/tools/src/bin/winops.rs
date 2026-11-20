//! Window operands in the code the identity walk reached, with any base register. For each 8061
//! image whose path contains one of the arguments it lists:
//! 1. every reached instruction whose A operand is a word immediate (> 0xFF) or a long
//!    displacement in pages 09, 0C, 0F or 12, whatever the base register;
//! 2. every byte-immediate load of 0x09, 0x0F or 0x12 into an odd (high-byte) register, which
//!    could build a window pointer one byte at a time;
//! 3. a count of raw little-endian words nn00-nn3D (nn = 09/0F/12) inside and outside the code
//!    bytes, with the first 40 outside the code.
//!
//! Usage: `winops <path-substring> [...]`.

use dclscan::*;
use eec_emu::decode::{decode, AOp, Kind};
use eec_emu::identity;

fn win(v: u16) -> bool {
    matches!(v >> 8, 0x09 | 0x0F | 0x12 | 0x0C)
}

fn main() {
    let filt: Vec<String> = std::env::args().skip(1).collect();
    for e in catalog("eec-iv") {
        if !filt.iter().any(|f| e.path.contains(f.as_str())) {
            continue;
        }
        let Ok(bus) = load(&e.bytes) else { continue };
        if bus.kind() == eec_emu::cpu::CpuKind::I8065 {
            continue;
        }
        let map = identity::code_map(&bus);
        println!("=== {} {} code_bytes={}", e.path, key_of(&bus, &map), map.code_bytes());
        let mut n = 0;
        for pc in map.starts() {
            let ins = decode(pc, |a| bus.peek8(a));
            let a = match ins.kind {
                Kind::Ld { a, .. } | Kind::Alu2 { a, .. } | Kind::Alu3 { a, .. } | Kind::St { a, .. } | Kind::Push { a } | Kind::Pop { a } => a,
                _ => continue,
            };
            let hit = match a {
                AOp::Imm(v) => win(v) && v > 0xFF,
                AOp::LongIdx(_, d) => win(d),
                _ => false,
            };
            let byte_high = matches!((ins.kind, a), (Kind::Ld { b, .. }, AOp::Imm(v)) if b & 1 == 1 && matches!(v, 0x09 | 0x0F | 0x12));
            if hit || byte_high {
                n += 1;
                println!("  {pc:04x} {}{}", dis(&bus, pc), if byte_high { "   <- byte 09/0F/12 into a high byte" } else { "" });
            }
        }
        println!("  reached-code window operands: {n}");
        let (mut in_code, mut outside) = (Vec::new(), Vec::new());
        for a in 0x2000u32..0xFFFF {
            let a = a as u16;
            let (lo, hi) = (bus.peek8(a), bus.peek8(a + 1));
            if matches!(hi, 0x09 | 0x0F | 0x12) && lo <= 0x3D {
                let s = format!("{a:04x}={hi:02x}{lo:02x}");
                if map.is_code(a) || map.is_code(a + 1) {
                    in_code.push(s)
                } else {
                    outside.push(s)
                }
            }
        }
        println!(
            "  raw LE words nn00-nn3D: in code bytes {} ; outside code {}: {}",
            in_code.len(),
            outside.len(),
            outside.iter().take(40).cloned().collect::<Vec<_>>().join(" ")
        );
    }
}
