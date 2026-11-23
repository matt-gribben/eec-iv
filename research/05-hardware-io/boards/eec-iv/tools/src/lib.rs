//! Shared loading for the board scans. Images come from the corpus catalogue
//! (research/09-calibrations/roms/public/catalog.tsv), located relative to this crate. Its column 2
//! is relative to research/09-calibrations/ (each member image sits beside its ledger); the scans
//! name an image by its catalogue path before that move, which roms/MOVED.tsv gives.
use eec_emu::Bus;

pub fn root() -> String {
    format!("{}/../../../../09-calibrations", env!("CARGO_MANIFEST_DIR"))
}

/// Every EEC-IV catalogue image that loads, as (path, bus).
pub fn images(filter: Option<&str>) -> Vec<(String, Bus)> {
    let r = root();
    let cat = std::fs::read_to_string(format!("{r}/roms/public/catalog.tsv")).expect("catalog.tsv");
    let moved = std::fs::read_to_string(format!("{r}/roms/MOVED.tsv")).expect("roms/MOVED.tsv");
    let old: std::collections::HashMap<&str, &str> =
        moved.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 2).map(|f| (f[1], f[0].trim_start_matches("public/"))).collect();
    let mut v = Vec::new();
    for line in cat.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != "eec-iv" { continue; }
        let name = old.get(f[1]).copied().unwrap_or(f[1]);
        if let Some(s) = filter { if !name.contains(s) { continue; } }
        let rom = std::fs::read(format!("{r}/{}", f[1])).expect("image");
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() { continue; }
        v.push((name.to_string(), bus));
    }
    v
}
