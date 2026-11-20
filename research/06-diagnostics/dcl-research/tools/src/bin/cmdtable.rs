//! Byte search of every `eec-iv` catalog image for the DCL command dispatch table: 17 entries
//! of 3 bytes (command code, handler address low, high) with the codes
//! 01 02 03 21 22 23 24 25 26 27 41 42 43 45 46 80 81, as at X1L 0x452d (`listing X1L 4209 4231`
//! is the code that walks it). Prints one row per image that has it, with the handler addresses.
//!
//! Usage: `cmdtable`

use dclscan::*;
use eec_emu::identity;

const CODES: [u8; 17] = [0x01, 0x02, 0x03, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x41, 0x42, 0x43, 0x45, 0x46, 0x80, 0x81];

fn main() {
    let mut found = 0;
    let mut total = 0;
    println!("key\tpath\ttable\thandlers");
    for e in catalog("eec-iv") {
        total += 1;
        let Ok(bus) = load(&e.bytes) else { continue };
        let mut hits = Vec::new();
        for p in 0x2000u32..0xFFC0 {
            if CODES.iter().enumerate().all(|(i, &c)| bus.peek8((p + 3 * i as u32) as u16) == c) {
                hits.push(p as u16);
            }
        }
        if hits.is_empty() {
            continue;
        }
        found += 1;
        let key = key_of(&bus, &identity::code_map(&bus));
        for t in hits {
            let h: Vec<String> = (0..17u16)
                .map(|i| {
                    let x = t + 3 * i;
                    format!("{:02x}:{:04x}", bus.peek8(x), bus.peek8(x + 1) as u16 | (bus.peek8(x + 2) as u16) << 8)
                })
                .collect();
            println!("{key}\t{}\t{t:04x}\t{}", e.path, h.join(" "));
        }
    }
    println!("; {found} of {total} images carry the table");
}
