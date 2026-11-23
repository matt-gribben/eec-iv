//! Wider raw byte search than `rawscan`, independent of the identity code walk. For every image
//! of one scan class (default `no`, read from `scan.tsv`) it looks at every byte position in
//! 0x2000-0xFFFA for:
//! - a long-indexed operand off ANY base register (opcode 0x40-0xCF with low bits 11, odd mode
//!   byte) whose 16-bit displacement is in nn00-nn3D, nn = 09, 0F or 12;
//! - a word immediate in nn00-nn3D for `ldw` (A1), `ad3w` (45), `ad2w` (65) or `cmpw` (89).
//! 092F and 0930 (off-chip port, ROM port) are left out.
//!
//! Each hit is tagged `R` (an instruction start the walk reached), `~` (inside a reached
//! instruction, so a misaligned decode) or `?` (bytes the walk never reached).
//!
//! Usage: `widescan [class]` (`yes`, `no` or `unclear`). One line per image:
//! path, key, reached=N, other=M, then the hits.

use dclscan::*;
use eec_emu::identity;

fn main() {
    let scan = std::fs::read_to_string(out_dir().join("scan.tsv")).expect("scan.tsv");
    let mut class = std::collections::HashMap::new();
    for l in scan.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        class.insert(f[1].to_string(), f[f.len() - 2].to_string());
    }
    let only = std::env::args().nth(1).unwrap_or_else(|| "no".into());
    for e in catalog("eec-iv") {
        if class.get(&e.path).or_else(|| class.get(&e.old)).map(String::as_str) != Some(only.as_str()) {
            continue;
        }
        let Ok(bus) = load(&e.bytes) else { continue };
        if bus.kind() == eec_emu::cpu::CpuKind::I8065 {
            continue;
        }
        let map = identity::code_map(&bus);
        let page = |hi: u8, lo: u8| matches!(hi, 0x09 | 0x0F | 0x12) && lo <= 0x3D && !(hi == 0x09 && (lo == 0x2F || lo == 0x30));
        let mut hits = Vec::new();
        for a in 0x2000u32..0xFFFB {
            let a = a as u16;
            let b: Vec<u8> = (0..5).map(|i| bus.peek8(a + i)).collect();
            let long_idx = b[0] & 3 == 3 && (0x40..=0xCF).contains(&b[0]) && b[1] & 1 == 1 && page(b[3], b[2]);
            let imm = matches!(b[0], 0xA1 | 0x45 | 0x65 | 0x89) && page(b[2], b[1]);
            if long_idx || imm {
                let tag = if map.is_start(a) {
                    "R"
                } else if map.is_code(a) {
                    "~"
                } else {
                    "?"
                };
                hits.push(format!("{tag}{a:04x}:{}", dis(&bus, a)));
            }
        }
        let r = hits.iter().filter(|h| h.starts_with('R')).count();
        println!("{}\t{}\treached={}\tother={}\t{}", e.path, key_of(&bus, &map), r, hits.len() - r, hits.join(" | "));
    }
}
