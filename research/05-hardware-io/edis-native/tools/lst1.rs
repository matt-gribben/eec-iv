// Walked-code listing of one image: lst1 <path> > out.lst
use eec_emu::identity;
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let bus = edisscan::load(&p);
    let map = identity::code_map(&bus);
    let mut s = String::new();
    for a in map.starts() {
        let ins = eec_emu::decode(a, |x| bus.peek8(x));
        let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek8(a.wrapping_add(i)))).collect();
        s.push_str(&format!("{:04x}: {:<22}{}\n", a, bytes.join(","), ins));
    }
    print!("{s}");
}
