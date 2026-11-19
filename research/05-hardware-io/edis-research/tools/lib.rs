use eec_emu::Bus;
pub const ROOT: &str = "/Users/matthew/Development/Personal/EEC-IV-Stuff/research/09-calibrations/roms/public";
pub fn images() -> Vec<(String, Bus)> {
    let cat = std::fs::read_to_string(format!("{ROOT}/catalog.tsv")).unwrap();
    let mut v = Vec::new();
    for line in cat.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != "eec-iv" { continue; }
        let rom = std::fs::read(format!("{ROOT}/{}", f[1])).unwrap();
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() { continue; }
        v.push((f[1].to_string(), bus));
    }
    v
}
pub fn load(path: &str) -> Bus {
    let p = if path.starts_with('/') { path.to_string() } else { format!("{ROOT}/{path}") };
    let rom = std::fs::read(&p).unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    bus
}
