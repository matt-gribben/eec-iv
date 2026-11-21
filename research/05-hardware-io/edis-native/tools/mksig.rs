// Writes a code signature for one image (validation of a draft ledger only): mksig <image> <name> <out>
use eec_emu::identity::{self, CodeSignature};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bus = edisscan::load(&a[1]);
    let map = identity::code_map(&bus);
    let id = identity::identify_with(&bus, &map);
    let sig = CodeSignature::of(&bus, &map, &a[2], id.key());
    std::fs::write(&a[3], sig.to_bytes()).unwrap();
    println!("{} {} entries", id.key(), sig.entries.len());
}
