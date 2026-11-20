fn main() {
    for p in std::env::args().skip(1) {
        let s = std::fs::read_to_string(&p).unwrap();
        match eec_emu::toml::parse_toml(&s) {
            Ok(t) => println!("{p}: ok ({} top-level keys)", t.entries.len()),
            Err(e) => println!("{p}: line {}: {}", e.line, e.msg),
        }
    }
}
