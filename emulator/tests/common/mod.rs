#![allow(dead_code)]
//! Shared test helpers.  ROM images live in the research corpus (Ford copyright; not
//! copied into this crate): each member image sits beside its ledger, as
//! `research/09-calibrations/<strategy folder>/roms/<file>`, and the catalogue's column 2 names
//! every image relative to `research/09-calibrations/`. A test skips only when that folder is
//! absent (a checkout without the research tree); when it is present, a missing image fails.

use std::path::PathBuf;

/// `research/09-calibrations/`: the base of `catalog.tsv` column 2, of the golden files' path
/// column and of every `rom`, `required` and `a9l_image` argument.
pub fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations")
}

fn read(rel: &str) -> Option<Vec<u8>> {
    std::fs::read(corpus().join(rel)).ok()
}

/// 32 KiB A9L (GUFB, Mustang 5.0) from OpenEEC — the image the SAD listing was made from.
/// sha256 b65e5384964ca324555f58370af73debf23a559b7aa497fc13ebee00c9d7b42e
pub fn a9l_image() -> Option<Vec<u8>> {
    required("GUFB/roms/A9L.bin")
}

/// Image `rel` (relative to [`corpus`]): `None` only when the corpus folder is absent; a
/// missing image fails the test, so a path that names no file cannot pass by skipping.
pub fn rom(rel: &str) -> Option<Vec<u8>> {
    required(rel)
}

/// An image a proof test needs. `None` only when the corpus directory itself is absent (a
/// checkout without the research tree); when the corpus is present, a missing image fails the
/// test instead of skipping it, as `eec_iv_regression.rs` does.
pub fn required(rel: &str) -> Option<Vec<u8>> {
    if !corpus().is_dir() {
        return None;
    }
    Some(read(rel).unwrap_or_else(|| panic!("{rel} is missing from the corpus at {}", corpus().display())))
}

/// `roms/MOVED.tsv`: each member image's path before it moved beside its ledger (relative to
/// `research/09-calibrations/roms/`) to its path now (relative to [`corpus`]). Dated research data
/// keeps the old paths; tests map them through this.
pub fn moved() -> std::collections::BTreeMap<String, String> {
    let text = std::fs::read_to_string(corpus().join("roms/MOVED.tsv")).expect("roms/MOVED.tsv is in the repository");
    text.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()).map(|f| (f[0].to_string(), f[1].to_string())).collect()
}

/// A ledger member's image path relative to [`corpus`]: the member names it relative to the
/// ledger's own folder (ledger-format.md §4.2), and `source` is the ledger file it was read from.
pub fn member_path(source: &str, image: &str) -> String {
    let folder = std::path::Path::new(source).parent().and_then(|d| d.file_name()).and_then(|n| n.to_str());
    format!("{}/{image}", folder.unwrap_or_else(|| panic!("{source}: no folder")))
}
