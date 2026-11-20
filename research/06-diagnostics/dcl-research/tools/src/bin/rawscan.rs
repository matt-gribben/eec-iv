//! Raw byte search for long-indexed absolute operands on the CART control registers, independent
//! of the identity code walk: the bytes `op 01 lo hi` with `op & 3 == 3` (indexed A operand),
//! mode byte 01 (long index off R0), lo in 0x20..=0x2B and hi in {09, 0F, 12}.
//!
//! Usage: `rawscan [path-filter]`. Prints every hit with whether the walk reached it as code.

use dclscan::*;
use eec_emu::identity;

fn main() {
    let filter = std::env::args().nth(1);
    let golden = golden();
    for e in catalog("eec-iv") {
        if let Some(f) = &filter {
            if !e.path.contains(f.as_str()) {
                continue;
            }
        }
        let bus = match load(&e.bytes) {
            Ok(b) => b,
            Err(_) => continue,
        };
        if bus.kind() == eec_emu::cpu::CpuKind::I8065 {
            continue;
        }
        let map = identity::code_map(&bus);
        let key = golden.get(&e.path).cloned().unwrap_or_default();
        let (mut reached, mut unreached) = (Vec::new(), Vec::new());
        for a in 0x2000u32..0xFFFC {
            let a = a as u16;
            let (op, m, lo, hi) = (bus.peek8(a), bus.peek8(a + 1), bus.peek8(a + 2), bus.peek8(a + 3));
            if op & 3 == 3 && (0x40..=0xCF).contains(&op) && m == 0x01 && (0x20..=0x2B).contains(&lo) && matches!(hi, 0x09 | 0x0F | 0x12) {
                let s = format!("{a:04x}:{}", dis(&bus, a));
                if map.is_start(a) { reached.push(s) } else { unreached.push(s) }
            }
        }
        println!("{key}\t{}\treached={}\tunreached={}\t{}", e.path, reached.len(), unreached.len(), unreached.join(" | "));
    }
}
