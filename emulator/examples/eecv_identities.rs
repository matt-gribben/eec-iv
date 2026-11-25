//! The identity of every banked (EEC-V) image of the catalogue, for converting the EEC-V group
//! files to ledgers (EEC-V build plan V3c, D11).
//!
//! cargo run --release --example eecv_identities                 # TSV on stdout
//! cargo run --release --example eecv_identities -- --sigs DIR   # also DIR/<key>.code.sig, one per key
//!
//! Columns: image (below research/09-calibrations), key, calibration, fingerprint, instructions.
//! The signature of a key is written from the first image (in catalogue order) that has it.
use eec_emu::identity::{self, CodeSignature};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn main() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = here.join("../research/09-calibrations");
    let args: Vec<String> = std::env::args().collect();
    let sigs = args.iter().position(|a| a == "--sigs").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let text = std::fs::read_to_string(root.join("roms/public/catalog.tsv")).expect("the catalogue");
    let mut done = BTreeSet::new();
    println!("image\tkey\tcalibration\tfingerprint\tinstructions");
    for rel in text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && f[0] == "eec-v").map(|f| f[1].to_string()) {
        let rom = std::fs::read(root.join(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let cpu = eec_emu::machine_with_rom(&rom).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let map = identity::code_map(&cpu.bus);
        let id = identity::identify_with(&cpu.bus, &map);
        println!("{rel}\t{}\t{}\t{}\t{}", id.key(), id.calibration, id.fingerprint, id.instructions);
        if let Some(dir) = &sigs {
            if done.insert(id.key()) {
                let name = rel.split('/').next().unwrap_or("eecv");
                let sig = CodeSignature::of(&cpu.bus, &map, name, id.key());
                std::fs::create_dir_all(dir).unwrap();
                std::fs::write(dir.join(format!("{}.code.sig", id.key())), sig.to_bytes()).unwrap();
            }
        }
    }
}
