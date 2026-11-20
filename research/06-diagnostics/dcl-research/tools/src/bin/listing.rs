//! Disassemble reached code of one image between two addresses (evidence for the reports).
//!
//! Usage: `listing <path-substring> <start-hex> <end-hex> [raw]`
//! Instructions the identity walk reached are printed; bytes it did not reach are skipped.
//! With `raw`, everything is decoded linearly from `start` and unreached lines are marked `?`.
//! Instructions that touch a scan window are marked with the register name.

use dclscan::*;
use eec_emu::decode::{decode, AOp};
use eec_emu::identity;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pat = &a[1];
    let lo = u16::from_str_radix(&a[2], 16).unwrap();
    let hi = u16::from_str_radix(&a[3], 16).unwrap();
    let e = catalog("eec-iv").into_iter().find(|e| e.path.contains(pat.as_str())).expect("no such image");
    let bus = load(&e.bytes).unwrap();
    let map = identity::code_map(&bus);
    println!("; {}  {}", e.path, key_of(&bus, &map));
    for v in 0..8u16 {
        println!("; vector {} ({}) -> {:04x}", v, VECTOR_NAMES[v as usize], bus.peek16(0x2010 + 2 * v));
    }
    let raw = a.get(4).is_some_and(|x| x == "raw");
    let mut pc = lo as u32;
    while pc <= hi as u32 {
        let p = pc as u16;
        if !raw && !map.is_start(p) {
            pc += 1;
            continue;
        }
        let ins = decode(p, |x| bus.peek8(x));
        let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek8(p + i))).collect();
        let mark = match a_operand(&ins) {
            Some((AOp::LongIdx(_, d), _, rw)) if in_window(d) => format!("  ; {rw} {d:04x} {}", reg_name(d)),
            Some((AOp::Imm(v), _, _)) if in_window(v) => format!("  ; #{v:04x}"),
            _ => String::new(),
        };
        let tag = if map.is_start(p) { ' ' } else if map.is_code(p) { '~' } else { '?' };
        println!("{p:04x}:{tag}{:<18} {}{mark}", bytes.join(" "), dis(&bus, p));
        pc += ins.len as u32;
    }
}
