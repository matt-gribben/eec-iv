//! The strategy ledgers of the research tree (`research/09-calibrations/*/ledger.toml` and the
//! EEC-V `group.toml` files) as `Registry::load_dir` reads them: every EEC-IV key of the identity
//! golden file has its ledger, GUFB declares every capability but `dcl`, ANY1 (58665f2f, EDIS E4)
//! declares a subset of E4's capabilities, T4J1, VET1 and ANTI (EDIS E4 step S1b, then their
//! engine profiles) every capability ANY1 has, no stub declares a capability except `dcl` on the two strategies the DCL
//! research decoded (X1L and CBAZA), and loading the stubs changes no gate
//! (`docs/plans/ledger-format.md` §14.7, §4.19, tests E5 and E6).

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command as Process;

use eec_emu::ledger::{Capability, Registry, StrategyLedger};

/// The strategies with a DCL profile (dcl part 2): X1L (b35a6967) and CBAZA.
const DCL_KEYS: [&str; 2] = ["v3-b35a69675b64be0f", "v3-55916edcdf4a3345"];
/// ANY1 (58665f2f), the native EDIS ledger of EDIS E4: a verified ledger with a signature and a
/// definition, whose capabilities grow step by step (its exact list is pinned in
/// `ledger_any1.rs`).
const ANY1_KEY: &str = "v3-58665f2f230dd1ef";
/// The ledgers that declare `definition` and nothing else, with a signature: RUTH's (ATAFF, its
/// static census, since EEC-V V3; the native EDIS ones have engine profiles since ANTI's).
const DEF_KEYS: [&str; 1] = ["v4-66746242c7de2640"];
/// VET1 (50a1cbf8), T4J1 (CZAW0-e708e5b1) and ANTI (GHAJ0): their definitions from S1b and, since
/// their engine profiles, every capability ANY1 has; GTAS4 (1GAA), ported from ANY1, and 7af4e252
/// (BABY), ported from GTAS4 (their exact lists are pinned in `engine_vet1.rs`, `engine_t4j1.rs`,
/// `engine_anti.rs`, `ledger_gtas4.rs` and `ledger_baby.rs`).
const PROFILE_KEYS: [(&str, &str); 5] = [("VET1", "v3-50a1cbf89b0f2180"), ("T4J1", "v3-e708e5b1cf7b8d36"), ("ANTI", "v3-39262206ff495d80"), ("1GAA", "v3-dc30578a665ed111"), ("BABY", "v3-7af4e252a55a96f0")];
/// The capabilities EDIS E4 may give ANY1.
const E4_CAPS: [Capability; 9] = [
    Capability::Definition,
    Capability::Cal,
    Capability::Labels,
    Capability::KeyCycle,
    Capability::SelfTest,
    Capability::Bench,
    Capability::Dashboard,
    Capability::Engine,
    Capability::Phase,
];
use eec_emu::session::{Command, PlantKind, Session, Value};

fn research() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations")
}

fn catalogue() -> std::sync::Arc<Registry> {
    Registry::load_dir(&research()).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()))
}

/// (path, key, calibration, fingerprint) of every row of `tests/data/identity-golden.tsv`.
fn golden() -> Vec<(String, String, String, String)> {
    let text = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/identity-golden.tsv")).unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            // The key under the row's scheme: 3 for 8061 code, 4 for P3M's 8065 code.
            (c[0].to_string(), format!("v{}-{}", c[1], c[2]), c[3].to_string(), c[5].to_string())
        })
        .collect()
}

/// Everything of a ledger but its description and where it was read from.
fn profile_side(l: &StrategyLedger) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        l.key,
        l.strategy,
        l.name,
        l.short_name,
        l.signature,
        l.members,
        l.reference,
        l.identity,
        l.definition.as_ref().map(|d| (&d.name, &d.tables, &d.functions, &d.strategies)),
        l.axes,
        l.tables,
        l.functions,
        l.scalars,
        l.flags,
        l.ram,
        l.relations,
        l.signals,
        (&l.profile, &l.conflicts)
    )
}

/// E5: the research directory loads; it holds a ledger for each of the 57 EEC-IV keys of the
/// golden file, with exactly its images as members, and the 24 EEC-V ledgers the 15 groups
/// became (EEC-V V3c: one per key, each a stub with a signature and its group's id as alias); GUFB's capabilities
/// and every part of its ledger that a consumer reads equal the built-in ledger's; ANY1 declares
/// a subset of E4's capabilities, with a signature, a definition and its profile parts following
/// its list; T4J1, VET1 and ANTI likewise, with every capability ANY1 has; no other ledger declares a capability, has a profile, a definition or a
/// signature, except the DCL profile of X1L and CBAZA (their only capability). Each capability's
/// strategy list names exactly the ledgers that declare it, in registry order.
#[test]
fn catalogue_ledgers_load() {
    let reg = catalogue();
    let gold = golden();
    let keys: BTreeSet<String> = gold.iter().map(|g| g.1.clone()).collect();
    assert_eq!(keys.len(), 57);
    let is_eecv = |l: &StrategyLedger| !keys.contains(&l.key.to_string());
    assert_eq!(reg.ledgers.iter().filter(|l| !is_eecv(l)).map(|l| l.key.to_string()).collect::<BTreeSet<_>>(), keys);
    // 24 EEC-V ledgers from V3c, and 8 from the eecanalyzer import (EEC-V V3e).
    assert_eq!(reg.ledgers.len(), 57 + 35, "one ledger per key");
    assert!(reg.groups.is_empty(), "every group file became a ledger (EEC-V V3c)");
    let all_eecv: Vec<&StrategyLedger> = reg.ledgers.iter().filter(|l| is_eecv(l)).map(|l| &**l).collect();
    for l in &all_eecv {
        assert!(l.signature.as_ref().is_some_and(|s| s.key == l.key), "{}", l.source);
        // RUTH's (ATAFF) carries its definitions since EEC-V V3 and its engine profile since it
        // runs on the engine plant; FTE1's (CDAN4-1ade4466) its engine profile since EEC-V V4b;
        // RUTH, NGIC9 and RZAU1 their PATS routes since V4d (c, with d selectable since R3, c and b); the others are stubs.
        let caps: Vec<&str> = l.profile.capabilities.iter().map(|c| c.name()).collect();
        let want: &[&str] = match l.strategy.as_str() {
            // Its stored codes, dashboard and phase profile since R4 (r4-profile.md); its scan
            // requests since scan-tool SC3.
            "ATAFF" => &["definition", "dashboard", "bench", "engine", "phase", "pats", "key_cycle", "obd", "scan", "faults"],
            // EXIT's profile (research/05-hardware-io/abar0-definition/): its phase, cal, labels
            // and limp-home since the complete definition of 2026-12-01 (README section 14).
            "ABAR0" => &["definition", "cal", "labels", "dashboard", "bench", "engine", "phase", "pats", "key_cycle", "obd", "scan", "faults", "hlos"],
            // FTE1's limp-home since V4e.
            "CDAN4-1ade4466" => &["bench", "engine", "hlos", "obd"],
            // and their stored codes since V4f.
            "NGIC9" | "RZAU1" => &["pats", "obd"],
            _ => &[],
        };
        assert_eq!(caps, want, "{}", l.source);
    }
    // The 8 ledgers of the eecanalyzer import (EEC-V V3e), ABAR0 (EXIT, owner-supplied
    // 2026-11-30), NGVB5 and NGVC0 (22CA and 22NA, owner-supplied 2026-12-01) were never groups:
    // no alias, and a catalogue row each.
    let (imported, eecv): (Vec<&StrategyLedger>, Vec<&StrategyLedger>) = all_eecv.into_iter().partition(|l| l.aliases.is_empty());
    assert_eq!(imported.len(), 11);
    assert!(imported.iter().all(|l| l.description.catalogue.is_some()));
    for l in &eecv {
        assert!(l.aliases.len() == 1 && l.aliases[0].starts_with("eecv-"), "{}: {:?}", l.source, l.aliases);
    }
    // One catalogue row per group: the ledger in the group's own folder.
    assert_eq!(eecv.iter().filter(|l| l.description.catalogue.is_some()).count(), 15);
    assert_eq!(
        eecv.iter().map(|l| l.aliases[0].as_str()).collect::<BTreeSet<_>>(),
        [
            "eecv-ATAFF", "eecv-CCAQA", "eecv-CDAN4", "eecv-CDAN6", "eecv-CQAB1", "eecv-CVAF1", "eecv-JCOL", "eecv-MPAL6", "eecv-N9XJ6", "eecv-N9XL1", "eecv-NGIC9",
            "eecv-NGICA", "eecv-PYAF2", "eecv-RZASA", "eecv-RZAU1"
        ]
        .into_iter()
        .collect()
    );

    // GUFB: read from its folder like every other ledger.
    let gufb = reg.by_key(common::gufb_key()).unwrap();
    assert_eq!(gufb.origin, eec_emu::ledger::Origin::Library);
    assert_eq!(
        Capability::ALL.into_iter().filter(|c| gufb.profile.has(*c)).collect::<Vec<_>>(),
        Capability::ALL.into_iter().filter(|c| !matches!(c, Capability::Dcl | Capability::Pats | Capability::Obd | Capability::Hlos | Capability::Scan)).collect::<Vec<_>>(),
        "GUFB declares every capability but dcl and the EEC-V four (pats, obd, hlos, scan)"
    );
    assert_eq!(profile_side(gufb), profile_side(common::gufb()));
    assert!(gufb.description.catalogue.is_some());
    assert_eq!(gufb.description.applications[0].engine(), Some("ford-302-ho-1989"));

    // ANY1: a verified ledger whose profile parts follow its list.
    let any1 = reg.by_key(ANY1_KEY.parse().unwrap()).expect("the ANY1 ledger");
    let p = &any1.profile;
    assert!(!p.capabilities.is_empty() && p.capabilities.iter().all(|c| E4_CAPS.contains(c)), "ANY1 declares {:?}", p.capabilities);
    assert!(any1.signature.is_some() && any1.definition.is_some());
    assert_eq!(any1.definition.is_some(), p.has(Capability::Definition));
    for (has, c) in [
        (p.labels.is_some(), Capability::Labels),
        (p.key_cycle.is_some(), Capability::KeyCycle),
        (p.self_test.is_some(), Capability::SelfTest),
        (p.bench.is_some(), Capability::Bench),
        (p.dashboard.is_some(), Capability::Dashboard),
        (p.engine.is_some(), Capability::Engine),
        (p.phase.is_some(), Capability::Phase),
        (p.dcl.is_some(), Capability::Dcl),
    ] {
        assert_eq!(has, p.has(c), "ANY1 {c}");
    }

    // VET1, T4J1, ANTI, GTAS4 and 7af4e252: likewise verified ledgers whose profile parts follow their lists.
    let profiled: Vec<&StrategyLedger> = PROFILE_KEYS.iter().map(|(n, k)| &**reg.by_key(k.parse().unwrap()).unwrap_or_else(|| panic!("the {n} ledger"))).collect();
    for (l, (name, _)) in profiled.iter().zip(PROFILE_KEYS) {
        let p = &l.profile;
        // The BOA ledgers, complete to agent-tools.md section 6, add wire faults, stored codes and
        // their DCL link (research/05-hardware-io/boa-definition/COMPLETE.md).
        let extra: &[Capability] = if matches!(name, "1GAA" | "BABY") { &[Capability::Faults, Capability::Obd, Capability::Dcl] } else { &[] };
        assert!(!p.capabilities.is_empty() && p.capabilities.iter().all(|c| E4_CAPS.contains(c) || extra.contains(c)), "{name} declares {:?}", p.capabilities);
        assert!(l.signature.is_some() && l.definition.is_some());
        for (has, c) in [
            (p.labels.is_some(), Capability::Labels),
            (p.key_cycle.is_some(), Capability::KeyCycle),
            (p.self_test.is_some(), Capability::SelfTest),
            (p.bench.is_some(), Capability::Bench),
            (p.dashboard.is_some(), Capability::Dashboard),
            (p.engine.is_some(), Capability::Engine),
            (p.phase.is_some(), Capability::Phase),
            (p.dcl.is_some(), Capability::Dcl),
        ] {
            assert_eq!(has, p.has(c), "{name} {c}");
        }
    }
    let is_profiled = |l: &StrategyLedger| profiled.iter().any(|p| p.key == l.key);

    // Every other ledger is a stub, but X1L and CBAZA declare dcl and nothing else.
    for l in reg.ledgers.iter().filter(|l| l.key != common::gufb_key() && l.key != any1.key && !is_profiled(l) && !is_eecv(l)) {
        let p = &l.profile;
        let dcl = DCL_KEYS.contains(&l.key.to_string().as_str());
        let def = DEF_KEYS.contains(&l.key.to_string().as_str());
        let want: &[Capability] = if dcl {
            &[Capability::Dcl]
        } else if def {
            &[Capability::Definition]
        } else {
            &[]
        };
        assert_eq!(p.capabilities, want, "{} declares {:?}", l.source, p.capabilities);
        assert_eq!(p.dcl.is_some(), dcl, "{}", l.source);
        assert!(
            p.key_cycle.is_none() && p.self_test.is_none() && p.dashboard.is_none() && p.bench.is_none() && p.engine.is_none() && p.phase.is_none() && p.labels.is_none(),
            "{}",
            l.source
        );
        assert_eq!((l.definition.is_some(), l.signature.is_some()), (def, def), "{}", l.source);
        assert!(l.description.catalogue.is_some() && !l.description.applications.is_empty(), "{}", l.source);
    }
    // Each capability's list: the ledgers that declare it, in registry order (folder byte order,
    // so 50a1cbf8, 58665f2f and 7af4e252 before CZAW0-e708e5b1, GHAJ0, GTAS4 and GUFB): VET1, ANY1,
    // BABY, T4J1, ANTI and GTAS4
    // where they declare the capability, and GUFB; the PATS profiles of NGIC9 and RZAU1 (V4d).
    // The stubs add none.
    for c in Capability::ALL.into_iter().filter(|c| *c != Capability::Dcl) {
        let titles: Vec<String> = reg
            .ledgers
            .iter()
            .filter(|l| l.profile.has(c) && (l.key == common::gufb_key() || l.key == any1.key || is_profiled(l) || DEF_KEYS.contains(&l.key.to_string().as_str()) || l.strategy == "CDAN4-1ade4466" || l.strategy == "ABAR0" || l.profile.pats.is_some()))
            .map(|l| l.title())
            .collect();
        let want = match titles.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        };
        assert_eq!(reg.list_with(c), want, "{c}");
        // Definition, Pats (V4d), Hlos (V4e), Obd (V4f), Scan (scan-tool SC3) and Faults (faults
        // F1, RUTH) are declared by EEC-V ledgers ANY1 does not cover.
        if !any1.profile.has(c) && !matches!(c, Capability::Definition | Capability::Pats | Capability::Hlos | Capability::Obd | Capability::Scan | Capability::Faults) {
            assert_eq!(reg.list_with(c), common::gufb_only().list_with(c), "{c}");
        }
    }
    assert_eq!(reg.list_with(Capability::Definition), "50a1cbf8 (VET1), 58665f2f (ANY1), 7af4e252 (BABY), ABAR0 (EXIT), ATAFF (ATAFF), CZAW0-e708e5b1 (T4J1), GHAJ0 (ANTI), GTAS4 (1GAA) or GUFB (A9L)");
    // Registry order: the folders in name order (upper case first).
    // The two BOA ledgers declare their DCL link with their full profile (2026-12-01).
    assert_eq!(reg.list_with(Capability::Dcl), "7af4e252 (BABY), CBAZA (CBAZA), GTAS4 (1GAA) or b35a6967 (X1L)");
    assert_eq!(common::gufb_only().list_with(Capability::Dcl), "");
    assert_eq!(reg.cal_ledgers().len(), 8, "GUFB, ANY1, VET1, T4J1, ANTI, GTAS4, 7af4e252 and ABAR0");

    // Members: exactly the golden rows of the key, with their calibration and fingerprint; size
    // and sha256 checked against the image when the corpus is present. An EEC-V ledger's members
    // (no golden rows) are checked against the 8065 walk of each image (EEC-V V3b).
    if common::corpus().is_dir() {
        for l in &eecv {
            for m in &l.members {
                let rom = common::required(&common::member_path(&l.source, &m.image)).unwrap();
                let id = eec_emu::identity::identify(&eec_emu::machine_with_rom(&rom).unwrap().bus);
                assert_eq!((id.key(), id.calibration.to_string(), id.fingerprint.to_string()), (l.key, m.calibration.clone(), m.fingerprint.clone()), "{} {}", l.source, m.id);
            }
        }
    }
    for l in reg.ledgers.iter().filter(|l| !is_eecv(l)) {
        let mut want: Vec<_> = gold.iter().filter(|g| g.1 == l.key.to_string()).map(|g| (g.0.clone(), g.2.clone(), g.3.clone())).collect();
        let mut have: Vec<_> = l.members.iter().map(|m| (common::member_path(&l.source, &m.image), m.calibration.clone(), m.fingerprint.clone())).collect();
        want.sort();
        have.sort();
        assert_eq!(have, want, "{}", l.source);
    }
    if common::corpus().is_dir() {
        for l in &reg.ledgers {
            for m in &l.members {
                let rom = common::required(&common::member_path(&l.source, &m.image)).unwrap();
                assert_eq!(rom.len() as u64, m.size, "{} {}", l.source, m.id);
                if let Some(h) = &m.sha256 {
                    assert_eq!(&eec_emu::sha256::hex(&rom), h, "{} {}", l.source, m.id);
                }
            }
        }
        for g in &reg.groups {
            for m in &g.members {
                let rom = common::required(&common::member_path(&g.source, &m.image)).unwrap();
                assert_eq!((rom.len() as u64, eec_emu::sha256::hex(&rom)), (m.size, m.sha256.clone()), "{} {}", g.source, m.id);
            }
        }
    }
}

/// The responses that a stub could change: the definition match, the capability report and every
/// gated command's refusal. Each refusal's list of strategies (`reg.list_with(c)`, which names ANY1
/// where it declares `c`) is written as GUFB's alone (`gufb_only().list_with(c)`), so the view
/// compares what the stubs change, not what ANY1 declares.
fn gate_view(s: &mut Session, reg: &Registry) -> Vec<String> {
    let info = s.execute(Command::Info).unwrap();
    let mut out = vec![
        format!("{:?}", info.get("definition_match")),
        format!("{:?}", info.get("definition")),
        format!("{:?}", info.get("capabilities")),
        format!("{:?}", info.get("a9l_features")),
        format!("{:?}", s.execute(Command::Definition).map(|d| d.get("match").cloned())),
    ];
    for c in [Command::KeyCycle, Command::Readings, Command::Codes, Command::Plant(PlantKind::Engine), Command::Plant(PlantKind::Bench)] {
        out.push(format!("{:?}", s.execute(c)));
    }
    for line in &mut out {
        for c in Capability::ALL {
            let (lib, gufb) = (reg.list_with(c), common::gufb_only().list_with(c));
            if !lib.is_empty() && lib != gufb {
                *line = line.replace(&format!("not {lib} ("), &format!("not {gufb} ("));
            }
        }
    }
    out
}

/// E6: for a patched GUFB (A9L2), a strategy with tables elsewhere (A9P, GUF1), an unrelated one
/// (LA3) and an image whose verdict is not ok (P3M), the definition match, the capability report
/// and every gated refusal are the same with the research ledgers loaded as with GUFB's alone;
/// only `info.ledger` changes, naming the stub. A9L2 is still reported related to GUFB.
#[test]
fn stubs_change_no_gate() {
    let images = [
        ("e449c592/roms/A9L2_220405.bin", "v3-e449c592a23508e6"),
        ("d444a58c/roms/A9P.BIN", "v3-d444a58c98536afc"),
        ("T23B/roms/openeec-la3-la3.bin", "v3-a6b72125109aee48"),
        ("P3MA/roms/P3M.bin", "v4-ec264d6d87750ae6"),
    ];
    let reg = catalogue();
    for (path, key) in images {
        let Some(rom) = common::required(path) else { return };
        let mut gufb_only = Session::with_registry((common::gufb_only()).clone());
        let mut dir = Session::with_registry((reg).clone());
        let a = gufb_only.execute(Command::Load { path: path.into(), image: rom.clone(), layout: None }).unwrap();
        let b = dir.execute(Command::Load { path: path.into(), image: rom, layout: None }).unwrap();
        assert_eq!(a.get("ledger"), Some(&Value::Null), "{path}");
        assert_eq!(b.get("ledger"), Some(&Value::Str(key.into())), "{path}");
        assert_eq!(gate_view(&mut gufb_only, common::gufb_only()), gate_view(&mut dir, &reg), "{path}");
        let l = dir.ledger_value().unwrap();
        assert_eq!(l.get("key"), Some(&Value::Str(key.into())), "{path}");
        assert_eq!(l.get("capabilities"), Some(&Value::List(Vec::new())), "{path}");
        assert!(l.get("member").is_some_and(|m| m.as_str().is_some()), "{path}: the image is a member of its stub");
    }
    // A9L2 keeps its related report.
    let Some(rom) = common::required(images[0].0) else { return };
    let mut dir = Session::with_registry((reg).clone());
    let info = dir.execute(Command::Load { path: "A9L2.bin".into(), image: rom, layout: None }).unwrap();
    let m = info.get("definition_match").unwrap();
    assert_eq!(m.get("kind").and_then(Value::as_str), Some("related"));
    assert_eq!(m.get("nearest").and_then(Value::as_str), Some("GUFB"));
    assert!(dir.execute(Command::KeyCycle).unwrap_err().contains(&format!("not {} (nearest verified: GUFB", reg.list_with(Capability::KeyCycle))));
    // The library's own refusals name VET1, ANY1, BABY, T4J1, ANTI and GTAS4 for exactly the capabilities they
    // declare (the same list).
    let any1 = reg.by_key(ANY1_KEY.parse().unwrap()).unwrap();
    for (c, cmd) in [
        (Capability::KeyCycle, Command::KeyCycle),
        (Capability::Dashboard, Command::Readings),
        (Capability::SelfTest, Command::Codes),
        (Capability::Engine, Command::Plant(PlantKind::Engine)),
        (Capability::Bench, Command::Plant(PlantKind::Bench)),
    ] {
        let why = dir.execute(cmd).unwrap_err();
        // RUTH (ATAFF) and FTE1 (CDAN4-1ade4466) declare bench and engine too, so those lists
        // name them.
        let list = if matches!(c, Capability::Engine | Capability::Bench) {
            "not 50a1cbf8 (VET1), 58665f2f (ANY1), 7af4e252 (BABY), ABAR0 (EXIT), ATAFF (ATAFF), CDAN4-1ade4466 (CDAN4-1ade4466), CZAW0-e708e5b1 (T4J1), GHAJ0 (ANTI), GTAS4 (1GAA) or GUFB (A9L) ("
        } else if matches!(c, Capability::KeyCycle | Capability::Dashboard) {
            // RUTH keeps its PATS start counter in keep-alive memory (R3), so it declares key_cycle,
            // and its dashboard since R4; EXIT (ABAR0) both since 2026-11-30.
            "not 50a1cbf8 (VET1), 58665f2f (ANY1), 7af4e252 (BABY), ABAR0 (EXIT), ATAFF (ATAFF), CZAW0-e708e5b1 (T4J1), GHAJ0 (ANTI), GTAS4 (1GAA) or GUFB (A9L) ("
        } else {
            "not 50a1cbf8 (VET1), 58665f2f (ANY1), 7af4e252 (BABY), CZAW0-e708e5b1 (T4J1), GHAJ0 (ANTI), GTAS4 (1GAA) or GUFB (A9L) ("
        };
        assert_eq!(why.contains(list), any1.profile.has(c), "{c}: {why}");
    }
    // `ledger` names the stub and, from the related search, GUFB.
    let l = dir.ledger_value().unwrap();
    assert_eq!((l.get("key"), l.get("related")), (Some(&Value::Str(images[0].1.into())), Some(&Value::Str(common::gufb_key().to_string()))));
}

/// The committed catalogue (`research/09-calibrations/strategy-catalog.md` and `.tsv`) is what
/// `gen.py` makes from the ledgers (§14.10, E8), so a ledger edit without regeneration fails here.
/// `gen.py --check` also refuses a member `catch` its `catch_codes` cell does not list (§14.7).
/// It needs python3 3.11 or later (for tomllib); without it the test fails, it is not skipped.
#[test]
fn catalogue_is_generated_from_the_ledgers() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let gen = repo.join("research/09-calibrations/tools/strategy-catalog/gen.py");
    let out = Process::new("python3")
        .arg(&gen)
        .arg(&repo)
        .arg("--check")
        .output()
        .unwrap_or_else(|e| panic!("python3 (3.11 or later) runs gen.py --check: {e}"));
    assert!(out.status.success(), "gen.py --check:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

/// `true` when `rel` (relative to `research()`) names a file with exactly this spelling: the
/// folder listing is compared, since APFS would open `a9l.BIN` for `A9L.bin`.
fn exists_exactly(rel: &str) -> bool {
    let p = research().join(rel);
    let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else { return false };
    std::fs::read_dir(dir).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name() == name)))
}

/// Each member image sits beside the ledger or group file that lists it, as
/// `<folder>/roms/<file>`, spelled as the member names it, with the member's size and sha256;
/// every `roms/MOVED.tsv` row's new path holds that sha256; and no image is left under the old
/// `roms/public/eec-iv` or `roms/public/eec-v` folders (196 members: 117 EEC-IV, 79 EEC-V; the
/// EEC-V ledgers are the ones whose key is not in the golden file).
#[test]
fn images_live_beside_their_ledgers() {
    if !common::corpus().is_dir() {
        return;
    }
    let reg = catalogue();
    let golden_keys: BTreeSet<String> = golden().iter().map(|g| g.1.clone()).collect();
    let mut members = Vec::new();
    let mut ledgers: Vec<&StrategyLedger> = reg.ledgers.iter().map(|l| &**l).collect();
    ledgers.sort_by_key(|l| !golden_keys.contains(&l.key.to_string()));
    for l in &ledgers {
        for m in &l.members {
            members.push((common::member_path(&l.source, &m.image), m.size, m.sha256.clone().unwrap_or_else(|| panic!("{} {}: no sha256", l.source, m.id))));
        }
    }
    let eec_iv = ledgers.iter().filter(|l| golden_keys.contains(&l.key.to_string())).map(|l| l.members.len()).sum::<usize>();
    assert_eq!((eec_iv, members.len() - eec_iv), (117, 79));
    for (rel, size, sha) in &members {
        assert!(rel.split('/').nth(1) == Some("roms") && rel.split('/').count() == 3, "{rel} is not <folder>/roms/<file>");
        assert!(exists_exactly(rel), "{rel} is missing (or spelled otherwise on disk)");
        let rom = std::fs::read(research().join(rel)).unwrap();
        assert_eq!((rom.len() as u64, &eec_emu::sha256::hex(&rom)), (*size, sha), "{rel}");
    }
    let moved = std::fs::read_to_string(research().join("roms/MOVED.tsv")).unwrap();
    let mut lines = moved.lines();
    assert_eq!(lines.next(), Some("old_path\tnew_path\tsha256"));
    let mut rows = 0;
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 3, "{line}");
        assert!(exists_exactly(f[1]), "MOVED.tsv: {} is missing", f[1]);
        assert_eq!(eec_emu::sha256::hex(&std::fs::read(research().join(f[1])).unwrap()), f[2], "MOVED.tsv: {}", f[1]);
        assert!(!research().join("roms").join(f[0]).exists(), "MOVED.tsv: {} is still there", f[0]);
        assert!(members.iter().any(|m| m.0 == f[1]), "MOVED.tsv: {} is no member", f[1]);
        rows += 1;
    }
    // Images added to the library after the move have no MOVED.tsv row; every other member has one.
    const ADDED: &[&str] = &["PYAF2/roms/2L2AAC_PYAF246.256k.bin", "da984b60/roms/8BAB.bin", "fa2e505b/roms/8BAC.bin", "GTAS4/roms/1GAA.bin", "7af4e252/roms/BABY.bin", "ABAR0/roms/EXIT.bin", "NGVB5/roms/22CA.bin", "NGVC0/roms/22NA.256k.bin"];
    let added_after_move: Vec<&str> = ADDED.iter().chain(EECANALYZER_2026_11_25).copied().collect();
    for added in &added_after_move {
        assert!(members.iter().any(|m| m.0 == **added), "{added} is no member");
        assert!(!moved.lines().any(|l| l.split('\t').nth(1) == Some(*added)), "MOVED.tsv: {added} was never moved");
    }
    assert_eq!(rows, members.len() - added_after_move.len());
    // No image under the old folders (an untracked dot file such as .DS_Store may remain).
    fn files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if !e.file_name().to_string_lossy().starts_with('.') {
                out.push(p);
            }
        }
    }
    for old in ["roms/public/eec-iv", "roms/public/eec-v"] {
        let mut left = Vec::new();
        files(&research().join(old), &mut left);
        assert!(left.is_empty(), "{old} still holds {left:?}");
    }
}

/// The 24 images of the eecanalyzer EEC-V import (EEC-V V3e, 2026-11-25; roms/public/README.md):
/// added after the U1 move, so with no MOVED.tsv row.
const EECANALYZER_2026_11_25: &[&str] = &[
    "CRAJ0/roms/AOL3.BIN",
    "CRAJ0/roms/LAQ2.BIN",
    "CVAE7/roms/CVAE7F8.BIN",
    "CVAE7/roms/CVAE7R5.BIN",
    "CVAE7/roms/KGU2.BIN",
    "CVAF1/roms/BNQ0.BIN",
    "CVAF1/roms/BTB2.BIN",
    "CVAF1/roms/CHH2.BIN",
    "CVAF1/roms/CHH3.bin",
    "CVAF1/roms/DER2.BIN",
    "CVAF1/roms/DVA0.BIN",
    "CVAF1/roms/EPM2.BIN",
    "CVAF1/roms/JRX0.BIN",
    "CVAF1/roms/MEZ0.BIN",
    "CVAF1/roms/QOO0.BIN",
    "CVAF1/roms/RBX0.BIN",
    "CVAF1/roms/XUG0.BIN",
    "CVAF1/roms/YCW0.BIN",
    "KMAK6/roms/KKMAK6.bin",
    "RVAF3/roms/TDC0.BIN",
    "RVAFB/roms/KSG2.BIN",
    "RYAF0/roms/MHS2.BIN",
    "RYAK1/roms/LUF2.BIN",
    "RYAL0/roms/LUF4.BIN",
];
