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

// ------------------------------------------------------------------------------------- ledgers

use eec_emu::engine::{EngineConfig, EngineSim};
use eec_emu::harness::A9lBench;
use eec_emu::identity::StrategyKey;
use eec_emu::ledger::{LedgerRef, Registry, StrategyLedger};
use eec_emu::session::Session;
use std::sync::OnceLock;

/// The repository's ledgers ([`corpus`]), read once at run time with the strict loader. No
/// ledger is compiled into the emulator; tests read the files as the tools do.
pub fn library() -> &'static Registry {
    static REG: OnceLock<&'static Registry> = OnceLock::new();
    REG.get_or_init(|| Registry::load_dir(&corpus()).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>())))
}

/// The GUFB (A9L) ledger of [`library`].
pub fn gufb() -> &'static StrategyLedger {
    library().ledgers.iter().find(|l| l.strategy == "GUFB").expect("the GUFB ledger")
}

/// GUFB's strategy key.
pub fn gufb_key() -> StrategyKey {
    gufb().key
}

/// GUFB as the engine simulator holds it.
pub fn gufb_ref() -> LedgerRef {
    LedgerRef::new(gufb()).expect("GUFB declares engine")
}

/// The GUFB ledger file's text, read once.
pub fn gufb_text() -> &'static str {
    static T: OnceLock<String> = OnceLock::new();
    T.get_or_init(|| std::fs::read_to_string(&gufb().source).expect("the GUFB ledger file"))
}

/// The bytes of GUFB's `code.sig`, read once.
pub fn gufb_sig() -> &'static [u8] {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    S.get_or_init(|| std::fs::read(std::path::Path::new(&gufb().source).with_file_name("code.sig")).expect("GUFB's code.sig"))
}

/// A session that matches images against [`library`].
pub fn session() -> Session {
    Session::with_registry(library())
}

/// GUFB's engine configuration on the default vehicle.
pub fn engine_config() -> EngineConfig {
    EngineConfig::for_ledger(gufb_ref())
}

/// The engine for GUFB.
pub fn engine() -> EngineSim {
    EngineSim::new(engine_config())
}

/// GUFB's bench models (OCC and FPM).
pub fn bench() -> A9lBench {
    A9lBench::from_profile(gufb_ref().bench())
}

/// GUFB's Keep-Alive Memory range (its key-cycle profile).
pub fn kam() -> std::ops::RangeInclusive<u16> {
    gufb().profile.key_cycle.as_ref().expect("GUFB declares key_cycle").kam.clone()
}

/// The HSI pin byte with GUFB's STI pin grounded and every other input high.
pub fn sti_grounded() -> u8 {
    !(1u8 << gufb().profile.self_test.as_ref().expect("GUFB declares self_test").sti_hsi)
}

/// GUFB's KOEO inputs ([`eec_emu::harness::koeo_inputs`]).
pub fn koeo_inputs(cpu: &mut eec_emu::Cpu) {
    let p = &gufb().profile;
    eec_emu::harness::koeo_inputs(p.bench.as_ref().expect("GUFB declares bench"), p.self_test.as_ref().expect("GUFB declares self_test"), cpu);
}

/// GUFB's `cal:` view ([`Registry::cal_ledgers`] of [`library`]).
pub fn gufb_cal() -> eec_emu::defs::Ledger {
    library().cal_ledgers().into_iter().find(|l| l.strategy == "GUFB").expect("GUFB declares cal")
}

/// GUFB's code signature (its `code.sig`).
pub fn gufb_signature() -> eec_emu::identity::CodeSignature {
    eec_emu::identity::CodeSignature::from_bytes(gufb_sig()).expect("GUFB's code.sig is a code signature")
}

/// The A9L definition: GUFB's.
pub fn a9l_definition() -> eec_emu::tables::Definition {
    gufb().definition.clone().expect("GUFB declares definition")
}

/// The readings GUFB's dashboard profile names.
pub fn readings(cpu: &eec_emu::Cpu) -> eec_emu::engine::A9lReadings {
    eec_emu::engine::A9lReadings::read_with(gufb_ref().dashboard(), cpu)
}

/// A registry of GUFB alone (the set the emulator once had compiled in), for tests that compare
/// a strategy's own ledger with GUFB's.
pub fn gufb_only() -> &'static Registry {
    static REG: OnceLock<&'static Registry> = OnceLock::new();
    REG.get_or_init(|| Registry::from_ledgers(vec![gufb().clone()]))
}
