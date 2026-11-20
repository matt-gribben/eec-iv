// Dump a Ford function (X, Y pairs, X descending, ending at X = 0): fdump <path> <addr> <b|w|sb|sw> [max]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bus = edisscan::load(&a[1]);
    let mut p = u16::from_str_radix(&a[2], 16).unwrap();
    let w = a[3].ends_with('w');
    let signed = a[3].starts_with('s');
    let max: usize = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(40);
    let mut v = Vec::new();
    for _ in 0..max {
        let (x, y) = if w { (bus.peek16(p) as i64, bus.peek16(p + 2) as i64) } else { (bus.peek8(p) as i64, bus.peek8(p + 1) as i64) };
        let y = if signed { if w { y as u16 as i16 as i64 } else { y as u8 as i8 as i64 } } else { y };
        v.push(format!("[{x}, {y}]"));
        p += if w { 4 } else { 2 };
        if x == 0 { break; }
    }
    println!("{}", v.join(", "));
}
