//! ANY1 (58665f2f, the native EDIS-6 strategy) on its own engine, the 4.0 OHV Cologne V6 its
//! application links to (EDIS E4 S9; build plan `docs/plans/evidence/edis-e4/build-plan.md`,
//! research `research/05-hardware-io/edis-native/ANY1.md` §9.4, §11 and
//! `research/05-hardware-io/engine-4.0-ohv.md`).
//!
//! Every image is ANY1.bin from the library (`58665f2f/roms/`), opened by its real path where a
//! session is used, so the ledger beside it is found. Skips without the research tree.
mod common;

use eec_emu::defs::{Doc, Value};
use eec_emu::engine::{ENGINES, EngineSim};
use eec_emu::ledger::StrategyLedger;

/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";

fn any1() -> &'static StrategyLedger {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}

/// ANY1.bin from the library.
fn image() -> Option<Vec<u8>> {
    let l = any1();
    common::required(&common::member_path(&l.source, &l.reference_member().image))
}

/// ANY1's engine plant, from its ledger.
fn engine() -> EngineSim {
    EngineSim::for_ledger(any1()).expect("ANY1 declares engine")
}

/// Each compiled-in engine's cylinders, firing order, banks and displacement are its definition
/// file's (`definitions/engines/<id>.toml`; banks there count from 1, here from 0), the
/// displacement within 0.5 % (the 5.0 HO's 4.94 l against the file's 4942 cm³). GUFB and ANY1
/// link the two engines the table holds.
#[test]
fn engine_constants_match_their_definition_files() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions/engines");
    for (id, k) in ENGINES {
        let text = std::fs::read_to_string(root.join(format!("{id}.toml"))).unwrap_or_else(|e| panic!("{id}: {e}"));
        let d = Doc::parse(&text, id).unwrap_or_else(|r| panic!("{id}: {r}"));
        let ints = |p: &str| -> Vec<i64> {
            match d.field(p).and_then(|f| f.v.clone()) {
                Some(Value::Array(a)) => a.iter().map(|v| if let Value::Int(i) = v { *i } else { panic!("{id} {p}: {v:?}") }).collect(),
                other => panic!("{id} {p}: {other:?}"),
            }
        };
        assert_eq!(d.field("geometry.cylinders").unwrap().v, Some(Value::Int(k.firing_order.len() as i64)), "{id}: cylinders");
        assert_eq!(ints("geometry.firing_order"), k.firing_order.iter().map(|&c| c as i64).collect::<Vec<_>>(), "{id}: firing order");
        assert_eq!(ints("geometry.bank_of_cylinder"), k.bank_of.iter().map(|&b| b as i64 + 1).collect::<Vec<_>>(), "{id}: banks");
        let litres = d.field("geometry.displacement").unwrap().si().unwrap() * 1e3;
        assert!((k.displacement_l / litres - 1.0).abs() <= 0.005, "{id}: {} l against the file's {litres} l", k.displacement_l);
    }
    let link = |l: &StrategyLedger| l.description.applications.iter().find_map(|a| a.engine()).map(str::to_string);
    assert_eq!(link(common::gufb()).as_deref(), Some("ford-302-ho-1989"));
    assert_eq!(link(any1()).as_deref(), Some("ford-cologne-4.0-ohv-1993"));
    let Some(_) = image() else { return };
    let e = engine();
    assert_eq!((e.cfg.geometry.firing_order.as_slice(), e.cfg.geometry.bank_of.as_slice(), e.cfg.geometry.displacement_l), (&[1u8, 4, 2, 5, 3, 6][..], &[0u8, 0, 0, 1, 1, 1][..], 4.0));
}

