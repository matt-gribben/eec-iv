//! Shared loading for the board scans. Images come from the corpus catalogue
//! (research/09-calibrations/roms/public/catalog.tsv), located relative to this crate.
use eec_emu::Bus;

pub fn root() -> String {
    format!("{}/../../../../09-calibrations/roms/public", env!("CARGO_MANIFEST_DIR"))
}

/// Every EEC-IV catalogue image that loads, as (path, bus).
pub fn images(filter: Option<&str>) -> Vec<(String, Bus)> {
    let r = root();
    let cat = std::fs::read_to_string(format!("{r}/catalog.tsv")).expect("catalog.tsv");
    let mut v = Vec::new();
    for line in cat.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0] != "eec-iv" { continue; }
        if let Some(s) = filter { if !f[1].contains(s) { continue; } }
        let rom = std::fs::read(format!("{r}/{}", f[1])).expect("image");
        let mut bus = Bus::new();
        if bus.load_rom(&rom).is_err() { continue; }
        v.push((f[1].to_string(), bus));
    }
    v
}
