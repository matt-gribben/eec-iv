// For every EEC-IV image: strategy id, and a listing of the walked code (one file per strategy group, first member).
use eec_emu::identity;
use std::collections::BTreeMap;
fn main() {
    let out = std::env::args().nth(1).unwrap();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, bus) in edisscan::images() {
        let map = identity::code_map(&bus);
        let id = identity::identify_with(&bus, &map);
        let sid = id.key().to_string();
        let first = !groups.contains_key(&sid);
        groups.entry(sid.clone()).or_default().push(path.clone());
        if first {
            let mut s = String::new();
            for a in map.starts() {
                let ins = eec_emu::decode(a, |x| bus.peek8(x));
                let bytes: Vec<String> = (0..ins.len as u16).map(|i| format!("{:02x}", bus.peek8(a.wrapping_add(i)))).collect();
                s.push_str(&format!("{:04x}: {:<22}{}\n", a, bytes.join(","), ins));
            }
            std::fs::write(format!("{out}/{sid}.lst"), s).unwrap();
        }
    }
    for (sid, m) in &groups { println!("{sid}\t{}", m.join(" ")); }
}
