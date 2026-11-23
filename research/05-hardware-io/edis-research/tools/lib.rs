use eec_emu::Bus;
/// research/09-calibrations: catalog column 2 is relative to it (each member image sits beside its
/// ledger, as <strategy folder>/roms/<file>).
pub const ROOT: &str = "/Users/matthew/Development/Personal/EEC-IV-Stuff/research/09-calibrations";
/// roms/MOVED.tsv: (path now, catalogue path before the move under roms/public/).
fn moved() -> Vec<(String, String)> {
    let t = std::fs::read_to_string(format!("{ROOT}/roms/MOVED.tsv")).unwrap();
    t.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).map(|f| (f[1].to_string(), f[0].trim_start_matches("public/").to_string())).collect()
}
/// The file of `path`: absolute, relative to ROOT, or a catalogue path of before the move
/// (`eec-iv/...`, or `...` under `eec-iv/`), as the scans' outputs name images.
pub fn resolve(path: &str) -> String {
    if path.starts_with('/') || std::path::Path::new(&format!("{ROOT}/{path}")).exists() {
        return if path.starts_with('/') { path.to_string() } else { format!("{ROOT}/{path}") };
    }
    let m = moved();
    let hit = m.iter().find(|(_, old)| old == path || old.strip_prefix("eec-iv/") == Some(path));
    format!("{ROOT}/{}", hit.map_or(path, |(new, _)| new.as_str()))
}
/// Every EEC-IV catalogue image that loads, named by its catalogue path before the move (the
/// scans' outputs key on it).
pub fn images() -> Vec<(String, Bus)> {
    let cat = std::fs::read_to_string(format!("{ROOT}/roms/public/catalog.tsv")).unwrap();
    let m = moved();
    let mut v = Vec::new();
    for line in cat.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != "eec-iv" { continue; }
        let rom = std::fs::read(format!("{ROOT}/{}", f[1])).unwrap();
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() { continue; }
        let name = m.iter().find(|(new, _)| new == f[1]).map_or(f[1], |(_, old)| old.as_str());
        v.push((name.to_string(), bus));
    }
    v
}
pub fn load(path: &str) -> Bus {
    let rom = std::fs::read(resolve(path)).unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    bus
}
