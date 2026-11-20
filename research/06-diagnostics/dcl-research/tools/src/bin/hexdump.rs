//! Hex dump of one image's address range (evidence for `cart-register-map.md`: command tables,
//! IW1 status tables, PID tables, ROM bytes 200A/200B).
//!
//! Usage: `hexdump <path-substring> <start-hex> <length-hex>`

use dclscan::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let e = catalog("eec-iv").into_iter().find(|e| e.path.contains(a[1].as_str())).expect("no such image");
    let lo = u16::from_str_radix(&a[2], 16).unwrap() as u32;
    let n = u32::from_str_radix(&a[3], 16).unwrap();
    let bus = load(&e.bytes).unwrap();
    println!("; {}", e.path);
    let mut r = lo;
    while r < lo + n {
        let hi = (r + 16).min(lo + n);
        let b: Vec<String> = (r..hi).map(|x| format!("{:02x}", bus.peek8(x as u16))).collect();
        println!("{r:04x}: {}", b.join(" "));
        r = hi;
    }
}
