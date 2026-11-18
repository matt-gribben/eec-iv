#![allow(dead_code)]
//! Shared test helpers.  ROM images live in the research corpus (Ford copyright; not
//! copied into this crate).  Tests that need one skip cleanly if it is missing.

use std::path::PathBuf;

pub fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/roms")
}

fn read(rel: &str) -> Option<Vec<u8>> {
    std::fs::read(corpus().join(rel)).ok()
}

/// 32 KiB A9L (GUFB, Mustang 5.0) from OpenEEC — the image the SAD listing was made from.
/// sha256 b65e5384964ca324555f58370af73debf23a559b7aa497fc13ebee00c9d7b42e
pub fn a9l_image() -> Option<Vec<u8>> {
    read("public/eec-iv/openeec-A9L/A9L.bin")
}

pub fn rom(rel: &str) -> Option<Vec<u8>> {
    read(rel)
}
