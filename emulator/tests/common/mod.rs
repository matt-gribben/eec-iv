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
use eec_emu::harness::BenchPlant;
use eec_emu::identity::StrategyKey;
use eec_emu::ledger::{LedgerRef, Registry, StrategyLedger};
use eec_emu::session::Session;
use std::sync::{Arc, OnceLock};

/// The repository's ledgers ([`corpus`]), read once at run time with the strict loader. No
/// ledger is compiled into the emulator; tests read the files as the tools do.
pub fn library() -> &'static Arc<Registry> {
    static REG: OnceLock<Arc<Registry>> = OnceLock::new();
    REG.get_or_init(|| Registry::load_dir(&corpus()).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>())))
}

/// The GUFB (A9L) ledger of [`library`].
pub fn gufb() -> &'static std::sync::Arc<StrategyLedger> {
    gufb_arc()
}

/// The GUFB ledger of [`library`], shared.
pub fn gufb_arc() -> &'static Arc<StrategyLedger> {
    library().ledgers.iter().find(|l| l.strategy == "GUFB").expect("the GUFB ledger")
}

/// GUFB's strategy key.
pub fn gufb_key() -> StrategyKey {
    gufb().key
}

/// GUFB as the engine simulator holds it.
pub fn gufb_ref() -> LedgerRef {
    LedgerRef::new(gufb_arc().clone()).expect("GUFB declares engine")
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
    Session::with_registry(library().clone())
}

/// GUFB's engine configuration on the default vehicle.
pub fn engine_config() -> EngineConfig {
    EngineConfig::for_ledger(gufb_ref()).expect("GUFB links the 5.0 engine file")
}

/// The engine for GUFB.
pub fn engine() -> EngineSim {
    EngineSim::new(engine_config())
}

/// GUFB's bench models (OCC and FPM).
pub fn bench() -> BenchPlant {
    BenchPlant::from_profile(gufb_ref().bench())
}

/// GUFB's Keep-Alive Memory range (its key-cycle profile).
pub fn kam() -> std::ops::RangeInclusive<u16> {
    gufb().profile.key_cycle.as_ref().expect("GUFB declares key_cycle").kam.clone()
}

/// The HSI pin byte with GUFB's STI pin grounded and every other input high.
pub fn sti_grounded() -> u8 {
    !(1u8 << gufb().profile.self_test.as_ref().expect("GUFB declares self_test").sti_hsi().expect("an HSI STI"))
}

/// GUFB's KOEO inputs ([`eec_emu::harness::koeo_inputs`]).
pub fn koeo_inputs(cpu: &mut eec_emu::Cpu) {
    let p = &gufb().profile;
    eec_emu::harness::koeo_inputs(p.bench.as_ref().expect("GUFB declares bench"), p.self_test.as_ref().expect("GUFB declares self_test"), cpu);
}

/// GUFB's `cal:` view ([`Registry::cal_ledgers`] of [`library`]).
pub fn gufb_cal() -> eec_emu::defs::Ledger<'static> {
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
pub fn readings(cpu: &eec_emu::Cpu) -> eec_emu::engine::DashboardReadings {
    eec_emu::engine::DashboardReadings::read_with(gufb_ref().dashboard().expect("GUFB declares dashboard"), None, cpu)
}

/// A registry of GUFB alone (the set the emulator once had compiled in), for tests that compare
/// a strategy's own ledger with GUFB's.
pub fn gufb_only() -> &'static Arc<Registry> {
    static REG: OnceLock<Arc<Registry>> = OnceLock::new();
    REG.get_or_init(|| Registry::from_ledgers(vec![StrategyLedger::clone(gufb())]))
}

/// Every function and scalar `reference` of `l` is `rom`'s bytes (the check of
/// `edis-native/tools/check_drafts.py`): a function's pairs up to and including the ROM's X
/// terminator, as `tables::read_function` reads them; a scalar's `count` values, signed when the
/// entry is; every table lies inside the image. Returns how many references were checked.
pub fn references_equal_image(l: &StrategyLedger, rom: &[u8]) -> usize {
    use eec_emu::tables::{self, Width};
    let cpu = eec_emu::machine_with_rom(rom).unwrap();
    let raw = |a: u16, w: Width| match w {
        Width::Byte => cpu.bus.peek8(a) as u16,
        Width::Word => cpu.bus.peek16(a),
    };
    let mut checked = 0;
    for f in &l.functions {
        let Some(r) = &f.reference else { continue };
        let w = f.def.width;
        let (step, half) = if w == Width::Byte { (2, 1) } else { (4, 2) };
        let got: Vec<(u16, u16)> = (0..r.len() as u16).map(|i| (raw(f.def.addr + i * step, w), raw(f.def.addr + i * step + half, w))).collect();
        assert_eq!(&got, r, "{}: function.{}", l.strategy, f.id);
        let end = match (f.def.x_signed, w) {
            (false, _) => 0,
            (true, Width::Byte) => 0x80,
            (true, Width::Word) => 0x8000,
        };
        assert_eq!(r.last().map(|p| p.0), Some(end), "{}: function.{}: the reference ends at the X terminator", l.strategy, f.id);
        let rf = tables::read_function(&cpu.bus, f.def.addr, w, f.def.x_signed, f.def.y_signed);
        assert_eq!(rf.len(), r.len(), "{}: function.{}: read_function reads {} pairs", l.strategy, f.id, rf.len());
        checked += 1;
    }
    for s in &l.scalars {
        let (Some(r), Some(a), Some(w)) = (&s.reference, s.addr, s.width) else { continue };
        let size = if w == Width::Byte { 1 } else { 2 };
        let got: Vec<i64> = (0..s.count as u16)
            .map(|i| {
                let v = raw(a + i * size, w) as i64;
                match (s.signed, w) {
                    (true, Width::Byte) => v as u8 as i8 as i64,
                    (true, Width::Word) => v as u16 as i16 as i64,
                    _ => v,
                }
            })
            .collect();
        assert_eq!(&got, r, "{}: scalar.{}", l.strategy, s.id);
        checked += 1;
    }
    for t in &l.tables {
        let n = t.def.nrows() * t.def.ncols();
        assert!(t.def.addr >= 0x2000 && t.def.addr as usize + n <= 0x2000 + rom.len(), "{}: table.{} lies inside the image", l.strategy, t.id);
    }
    checked
}
