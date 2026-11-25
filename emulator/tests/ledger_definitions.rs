//! The definitions of the native EDIS ledgers T4J1 (`CZAW0-e708e5b1`), VET1 (`50a1cbf8`) and ANTI
//! (`GHAJ0`) apply to their images (EDIS E4 step S1b): each ledger declares `definition` alone with
//! its code signature, its reference data are its image's bytes, its `scalar.pipsc` holds the
//! image's PIPs per engine cycle, and a session that opens the image by its real path, through the
//! ledger beside it, serves the definition, whose tables the module looks up with the defined
//! column counts under the census's part-load condition.
//! Research: `research/05-hardware-io/{t4j1,vet1,anti}-definition/` (census and traces) and
//! `research/05-hardware-io/edis-native/{CZAW0,VET1,GHAJ0-ANTI}.md` (pin maps, PIPsC).

mod common;

use eec_emu::identity::{self, CodeSignature};
use eec_emu::ledger::{Capability, LedgerMatch, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, RunLength, Session, Value};
use eec_emu::tables::Group;

/// One ledger whose definition S1b switches on.
struct Def {
    /// `[identity] strategy`, which is also the ledger's folder.
    strategy: &'static str,
    /// `[identity] key`.
    key: &'static str,
    /// The reference member's catch code.
    catch: &'static str,
    /// `[features] cylinders`.
    cylinders: u8,
    /// The census inputs of the part-load condition (`<strategy>-definition/probes/gen.py`):
    /// A/D counts by channel, HSI waves by pin, the idle and part-load PIP rates, the road-speed
    /// wave, and the part-load TP and MAF counts.
    ad: &'static [(u8, u16)],
    hsi: &'static [(u8, f64)],
    idle_rpm: f64,
    part_tp_maf: (u16, u16),
}

/// A/D channels of the three pin maps (`edis-native/{CZAW0,VET1,GHAJ0-ANTI}.md` §4).
const VCAL: u8 = 1;
const VPWR: u8 = 2;
const MAF: u8 = 6;
const TP: u8 = 7;
const ECT: u8 = 8;
const ACT: u8 = 9;
const EGO: u8 = 11;

const DEFS: [Def; 3] = [
    // t4j1-definition/probes/gen.py: WARM, BP on HSI 2 at 159 Hz, idle at 800 rpm.
    Def {
        strategy: "CZAW0-e708e5b1",
        key: "v3-e708e5b1cf7b8d36",
        catch: "T4J1",
        cylinders: 6,
        ad: &[(VPWR, 700), (ECT, 130), (ACT, 560), (TP, 180), (MAF, 110), (EGO, 200)],
        hsi: &[(2, 159.0)],
        idle_rpm: 800.0,
        part_tp_maf: (380, 230),
    },
    // vet1-definition/probes/gen.py: WARM, no BP input, idle at 900 rpm.
    Def {
        strategy: "50a1cbf8",
        key: "v3-50a1cbf89b0f2180",
        catch: "VET1",
        cylinders: 6,
        ad: &[(VCAL, 512), (VPWR, 700), (ECT, 130), (ACT, 560), (TP, 180), (MAF, 110), (EGO, 200)],
        hsi: &[],
        idle_rpm: 900.0,
        part_tp_maf: (380, 230),
    },
    // anti-definition/probes/gen.py: WARM, HSI 2 (the MAP frequency) at 100 Hz, without which
    // ANTI does not fuel (GHAJ0-ANTI.md §4), idle at 900 rpm.
    Def {
        strategy: "GHAJ0",
        key: "v3-39262206ff495d80",
        catch: "ANTI",
        cylinders: 4,
        ad: &[(VCAL, 512), (VPWR, 700), (ECT, 130), (ACT, 560), (TP, 180), (MAF, 130), (EGO, 200)],
        hsi: &[(2, 100.0)],
        idle_rpm: 900.0,
        part_tp_maf: (380, 300),
    },
];

fn ledger(d: &Def) -> &'static StrategyLedger {
    common::library().ledgers.iter().find(|l| l.strategy == d.strategy).unwrap_or_else(|| panic!("the {} ledger", d.strategy))
}

/// The reference member's image path relative to `common::corpus()`.
fn rel(d: &Def) -> String {
    let l = ledger(d);
    common::member_path(&l.source, &l.reference_member().image)
}

fn image(d: &Def) -> Option<Vec<u8>> {
    common::required(&rel(d))
}

/// The image's real path, so a session finds the ledger beside it (ledger-format.md §5.1).
fn real(d: &Def) -> String {
    common::corpus().join(rel(d)).to_str().unwrap().into()
}

/// The image's PIPs per revolution: its `scalar.pipsc` byte (PIPs per engine cycle) / 2.
fn pips_per_rev(l: &StrategyLedger, rom: &[u8]) -> u8 {
    let s = l.scalars.iter().find(|s| s.id == "pipsc").unwrap_or_else(|| panic!("{}: scalar.pipsc", l.strategy));
    let cpu = machine_with_rom(rom).unwrap();
    cpu.bus.peek8(s.addr.unwrap()) / 2
}

/// Each ledger declares `definition` (ANTI that alone; VET1 and T4J1 since their engine profiles
/// every capability ANY1 has, pinned in `engine_vet1.rs` and `engine_t4j1.rs`), with a code signature named after it and current
/// against its reference image (the image's reached code under this build's scheme), which is
/// verified to it; its `scalar.pipsc` byte in the image equals its cylinders, so the UI's PIP
/// control converts at the ROM's own rate.
#[test]
fn each_new_definition_loads_with_its_signature() {
    let reg = common::library();
    for d in &DEFS {
        let l = ledger(d);
        assert_eq!(l.key.to_string(), d.key, "{}", d.strategy);
        // Named change per step: the list grows as a step declares a capability (VET1's profile).
        assert_eq!(l.profile.capabilities[0], Capability::Definition, "{}", d.strategy);
        if d.catch == "ANTI" {
            assert_eq!(l.profile.capabilities, [Capability::Definition], "{}", d.strategy);
        }
        assert!(l.definition.is_some(), "{}", d.strategy);
        assert_eq!(l.reference_member().catch.as_deref(), Some(d.catch));
        assert_eq!(l.description.feature("cylinders").and_then(|f| f.v.as_deref()), Some(d.cylinders.to_string().as_str()), "{}", d.strategy);
        let sig = l.signature.as_ref().unwrap_or_else(|| panic!("{}: code.sig", d.strategy));
        assert_eq!((sig.name.as_str(), sig.key.to_string()), (d.strategy, d.key.to_string()));
        let Some(rom) = image(d) else { return };
        let cpu = machine_with_rom(&rom).unwrap();
        let map = identity::code_map(&cpu.bus);
        let id = identity::identify_with(&cpu.bus, &map);
        assert_eq!(id.key().to_string(), d.key, "{}", d.catch);
        assert_eq!(sig, &CodeSignature::of(&cpu.bus, &map, d.strategy, id.key()), "regenerate {}/code.sig (identity_groups --signatures)", d.strategy);
        assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key), "{}", d.catch);
        let pipsc = l.scalars.iter().find(|s| s.id == "pipsc").unwrap();
        assert_eq!(pipsc.reference.as_deref(), Some([d.cylinders as i64].as_slice()), "{}", d.strategy);
        assert_eq!(cpu.bus.peek8(pipsc.addr.unwrap()), d.cylinders, "{}: PIPs per engine cycle", d.catch);
    }
}

/// Every function and scalar `reference` of the three is its reference image's bytes, and every
/// table lies inside the image (`common::references_equal_image`, as ANY1's).
#[test]
fn each_new_definition_references_equal_its_image() {
    for d in &DEFS {
        let Some(rom) = image(d) else { return };
        let checked = common::references_equal_image(ledger(d), &rom);
        assert!(checked > 20, "{}: {checked} references checked", d.strategy);
    }
}

/// Opens `d`'s reference image by its real path in a session on the library and runs the census's
/// part-load condition: the warm inputs, 10 s at idle, then 15 s at 2500 rpm with road speed at
/// 110 Hz and the part-load TP and MAF, the PIP at the image's own PIPs per revolution. The image
/// is verified, served the definition and nothing else, and every defined table it looks up is
/// looked up with the defined column count, spark tables among them. The reference member's
/// `definition_checked` equals that result, so the ledger and this test cannot drift. Every
/// defined curve it reads is read with the defined width and signedness.
fn definition_is_read_in_a_session(d: &Def) {
    let l = ledger(d);
    let Some(rom) = image(d) else { return };
    let ppr = pips_per_rev(l, &rom);
    assert_eq!(ppr, d.cylinders / 2, "{}", d.catch);
    let mut s = Session::with_registry(common::library());
    let info = s.execute(Command::Load { path: real(d), image: rom }).unwrap();
    assert_eq!(info.get("ledger"), Some(&Value::Str(d.key.into())), "{}", d.catch);
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{}", d.catch);
    let kind = info.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str);
    assert_eq!(kind, Some("verified"), "{}", d.catch);
    assert_eq!(info.get("definition").and_then(Value::as_str), l.definition.as_ref().map(|x| x.name.as_str()), "{}", d.catch);
    let caps = info.get("capabilities").and_then(Value::as_list).unwrap();
    assert_eq!(caps[0], Value::Str("definition".into()), "{}", d.catch);
    assert_eq!(caps.len() == 1, d.catch == "ANTI", "{}: {caps:?}", d.catch);
    for &(channel, counts) in d.ad {
        s.execute(Command::SetAd { channel, counts }).unwrap();
    }
    for &(pin, hz) in d.hsi {
        s.execute(Command::SetHsiWave { pin, hz }).unwrap();
    }
    s.execute(Command::SetPipRpm { rpm: d.idle_rpm, pips_per_rev: Some(ppr) }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    s.execute(Command::SetPipRpm { rpm: 2500.0, pips_per_rev: Some(ppr) }).unwrap();
    s.execute(Command::SetHsiWave { pin: 5, hz: 110.0 }).unwrap();
    s.execute(Command::SetAd { channel: TP, counts: d.part_tp_maf.0 }).unwrap();
    s.execute(Command::SetAd { channel: MAF, counts: d.part_tp_maf.1 }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(15.0))).unwrap();
    let lookups = s.execute(Command::Lookups).unwrap();
    let def = l.definition.as_ref().unwrap();
    let named: Vec<(String, String, Option<bool>)> = lookups
        .get("tables")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .filter_map(|t| {
            let name = t.get("name").and_then(Value::as_str)?;
            let confirmed = match t.get("confirmed") {
                Some(Value::Bool(b)) => Some(*b),
                _ => None,
            };
            Some((t.get("addr").and_then(Value::as_str).unwrap().to_string(), name.to_string(), confirmed))
        })
        .collect();
    eprintln!("{}: {} defined tables looked up: {named:?}", d.catch, named.len());
    let spark: Vec<&str> = def.tables.iter().filter(|t| t.group == Group::Spark).map(|t| t.name.as_str()).collect();
    assert!(named.iter().any(|(_, n, c)| spark.contains(&n.as_str()) && *c == Some(true)), "{}: a spark table is looked up and confirmed", d.catch);
    let confirmed = named.iter().all(|(_, _, c)| *c == Some(true));
    assert!(confirmed, "{}: every defined table looked up is confirmed: {named:?}", d.catch);
    assert_eq!(l.reference_member().definition_checked, confirmed, "{}: definition_checked against its run", d.catch);
    // The defined curves it reads are read with their width and signedness.
    let curves: Vec<(String, bool)> = lookups
        .get("functions")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .filter(|f| f.get("name").and_then(Value::as_str).is_some())
        .map(|f| (f.get("addr").and_then(Value::as_str).unwrap().to_string(), f.get("confirmed") == Some(&Value::Bool(true))))
        .collect();
    assert!(curves.len() > 10, "{}: {} defined curves read", d.catch, curves.len());
    assert!(curves.iter().all(|c| c.1), "{}: every defined curve read is confirmed: {curves:?}", d.catch);
}

#[test]
fn t4j1_definition_is_read_in_a_session() {
    definition_is_read_in_a_session(&DEFS[0]);
}

#[test]
fn vet1_definition_is_read_in_a_session() {
    definition_is_read_in_a_session(&DEFS[1]);
}

#[test]
fn anti_definition_is_read_in_a_session() {
    definition_is_read_in_a_session(&DEFS[2]);
}
