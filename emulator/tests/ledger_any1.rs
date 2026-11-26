//! The ANY1 ledger (`research/09-calibrations/58665f2f/ledger.toml`, EDIS E4 step S1): the first
//! native EDIS strategy loads from the repository library with its code signature, each member
//! image opens through the ledger beside it (`58665f2f/roms/`), its reference
//! data are ANY1.bin's bytes, its spark-table lookups confirm its definition, the key cycle keeps
//! its KAM, the four members whose axes differ (F14, `definition_differs`) get no definition, and
//! the dashboard reads the module's own RAM (S5: closed loop through the inverted open-loop flag).
//! Research: `research/05-hardware-io/edis-native/ANY1.md` (§9.1, §9.6, §9.7).

mod common;

use eec_emu::addr::Addr;
use eec_emu::cpu::Cpu;
use eec_emu::identity::{self, CodeSignature};
use eec_emu::ledger::{Capability, LedgerMatch, Registry, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
use eec_emu::session::{Command, RunLength, Session, Value};
use eec_emu::tables::{self, TableCursor};

/// ANY1's strategy key (`[identity] key`).
const ANY1: &str = "v3-58665f2f230dd1ef";
/// The members, by catch code, and their member ids.
const MEMBERS: [&str; 8] = ["ANY1", "GUM0", "HAG0", "KIP0", "LAG0", "M3Y", "NAP2", "RAT1"];
/// The members whose RPM and Load normalisers differ from ANY1.bin's (ANY1.md §9.7).
const DIFFERS: [&str; 4] = ["KIP0", "LAG0", "M3Y", "RAT1"];
/// The four part-throttle spark tables, one call site, 8 × 10 each (ANY1.md §9.6).
const SPARK: [u16; 4] = [0xD09E, 0xD0EE, 0xD13E, 0xD18E];

/// The repository's ledgers, read at run time as the tools read a library folder.
fn registry() -> &'static std::sync::Arc<Registry> {
    common::library()
}

fn any1(reg: &std::sync::Arc<Registry>) -> std::sync::Arc<StrategyLedger> {
    reg.by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger").clone()
}

/// The member image of `catch`, relative to `common::corpus()`: the ledger names it relative to
/// its own folder (`roms/<catch>.bin`).
fn rel(catch: &str) -> String {
    let l = any1(registry());
    let m = l.members.iter().find(|m| m.catch.as_deref() == Some(catch)).unwrap_or_else(|| panic!("no member {catch}"));
    assert_eq!(m.image, format!("roms/{catch}.bin"));
    common::member_path(&l.source, &m.image)
}

fn image(catch: &str) -> Option<Vec<u8>> {
    common::required(&rel(catch))
}

/// The image's real path, so a session finds the ledger beside it (ledger-format.md §5.1).
fn real(catch: &str) -> String {
    common::corpus().join(rel(catch)).to_str().unwrap().into()
}

fn member_id(catch: &str) -> String {
    format!("eecanalyzer-{}", catch.to_lowercase())
}

/// The ANY1 ledger loads as a verified ledger with its code signature and exactly the
/// capabilities the format can take today; all eight members share the key, and ANY1.bin is
/// verified to it.
#[test]
fn any1_ledger_loads_with_its_capabilities() {
    let reg = registry();
    let l = any1(reg);
    assert_eq!(l.strategy, "58665f2f");
    assert_eq!(l.short_name, "ANY1");
    // Named change per step: the list grows as each step declares a capability.
    assert_eq!(l.profile.capabilities, [Capability::Definition, Capability::Cal, Capability::Labels, Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine, Capability::Phase]);
    assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0700..=0x07FF]));
    assert!(l.definition.is_some());
    let sig = l.signature.as_ref().expect("code.sig");
    assert_eq!((sig.name.as_str(), sig.key.to_string()), ("58665f2f", ANY1.to_string()));
    assert_eq!(l.members.iter().map(|m| m.catch.as_deref().unwrap()).collect::<Vec<_>>(), MEMBERS);
    assert_eq!(l.reference_member().id, "eecanalyzer-any1");
    assert_eq!(l.members.iter().filter(|m| m.definition_differs).map(|m| m.catch.as_deref().unwrap()).collect::<Vec<_>>(), DIFFERS);
    for catch in MEMBERS {
        let Some(rom) = image(catch) else { return };
        let cpu = machine_with_rom(&rom).unwrap();
        let map = identity::code_map(&cpu.bus);
        let id = identity::identify_with(&cpu.bus, &map);
        assert_eq!(id.key().to_string(), ANY1, "{catch}");
        assert!(matches!(reg.match_image(&cpu.bus, &map, &id), LedgerMatch::Verified(v) if v.key == l.key), "{catch}");
        let m = l.member_for(&rom, &id.calibration.to_string()).unwrap();
        assert_eq!(m.id, member_id(catch));
        if catch == "ANY1" {
            // The signature is current: ANY1.bin's reached code under this build's scheme.
            assert_eq!(sig, &CodeSignature::of(&cpu.bus, &map, "58665f2f", id.key()), "regenerate 58665f2f/code.sig (identity_groups --signatures)");
        }
    }
    let Some(rom) = image("ANY1") else { return };
    let mut s = Session::with_registry((reg).clone());
    let info = s.execute(Command::Load { path: real("ANY1"), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger"), Some(&Value::Str(ANY1.into())));
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    assert_eq!(info.get("capabilities"), Some(&Value::List(["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"].map(|c| Value::Str(c.into())).to_vec())));
}

/// Every function and scalar `reference` is ANY1.bin's bytes and every table lies inside the
/// image (`common::references_equal_image`, shared with `ledger_definitions.rs`).
#[test]
fn any1_references_equal_its_image() {
    let l = any1(registry());
    let Some(rom) = image("ANY1") else { return };
    let checked = common::references_equal_image(&l, &rom);
    assert!(checked > 40, "{checked} references checked");
}

/// Runs `cpu` for `secs` with the table cursor observing.
fn run(cpu: &mut Cpu, cursor: &mut TableCursor, secs: f64) {
    let end = cpu.states + (secs * DEFAULT_STATES_PER_SECOND as f64) as u64;
    while cpu.states < end {
        cursor.observe(cpu);
        cpu.step();
    }
}

/// Run `lookups_1500` of ANY1.md §9.6: a held PIP square wave of 3 per revolution at 1500 RPM
/// from 0.3 s, ECT 0x100, ACT 0x180 and MAF 0x180 counts, every other A/D 0x200 and every HSI
/// line high (STI open), for 6 s. Returns the cursor.
fn lookups_1500(rom: &[u8]) -> TableCursor {
    let mut cpu = machine_with_rom(rom).unwrap();
    let sps = DEFAULT_STATES_PER_SECOND as f64;
    let p = &mut cpu.bus.periph;
    p.ad_inputs[8] = 0x100;
    p.ad_inputs[9] = 0x180;
    p.ad_inputs[6] = 0x180;
    let half = (sps * 60.0 / (1500.0 * 3.0) / 2.0).round() as u64;
    let (mut at, end) = (cpu.states + (0.3 * sps) as u64 + 1000, cpu.states + (6.0 * sps) as u64);
    while at < end {
        cpu.bus.periph.schedule_hsi_edge(at, 0, true);
        cpu.bus.periph.schedule_hsi_edge(at + half, 0, false);
        at += 2 * half;
    }
    let mut cursor = TableCursor::for_image(&cpu.bus);
    run(&mut cpu, &mut cursor, 6.0);
    cursor
}

/// The definition is confirmed by the module's own lookups: at 1500 RPM the four part-throttle
/// spark tables are each looked up with 10 columns inside 8 × 10, and every defined table that was
/// looked up was looked up with its column count. The same run on GUM0, HAG0 and NAP2 (whose
/// normalisers equal ANY1.bin's, ANY1.md §9.7) decides their `definition_checked`, so the ledger
/// and this test cannot drift.
#[test]
fn any1_definition_is_confirmed_by_its_lookups() {
    let reg = registry();
    let l = any1(reg);
    let def = l.definition.as_ref().unwrap();
    for catch in ["ANY1", "GUM0", "HAG0", "NAP2"] {
        let Some(rom) = image(catch) else { return };
        let cursor = lookups_1500(&rom);
        let spark_ok = SPARK.iter().all(|&a| cursor.get(a).is_some_and(|h| h.ncols == 10 && (0.0..=7.0).contains(&h.row) && (0.0..=9.0).contains(&h.col) && h.max_row <= 7));
        let looked: Vec<_> = def.tables.iter().filter_map(|t| tables::confirmed(t, &cursor).map(|c| (t.addr, c))).collect();
        let confirmed = spark_ok && looked.iter().all(|&(_, c)| c);
        eprintln!("{catch}: spark {:?}; defined tables looked up {looked:X?}", SPARK.map(|a| cursor.get(a).map(|h| (h.ncols, h.row, h.col, h.count))));
        if catch == "ANY1" {
            assert!(spark_ok, "ANY1.bin looks up its four spark tables with 10 columns inside 8 x 10");
            assert!(looked.iter().all(|&(_, c)| c), "every defined table looked up is confirmed: {looked:X?}");
        }
        let m = l.member(&member_id(catch)).unwrap();
        assert_eq!(m.definition_checked, confirmed, "{catch}: definition_checked against its run");
    }
}

/// `key_cycle` is accepted for ANY1.bin through a session on the repository library, and keeps
/// exactly the ledger's KAM: 0x0700-0x07FF as the module left it, 0x0024-0x06FF cleared
/// (ANY1.md §9.1: the reset clears 0x0024-0x06FF).
#[test]
fn any1_key_cycle_keeps_kam() {
    let Some(rom) = image("ANY1") else { return };
    let mut s = Session::with_registry((registry()).clone());
    s.execute(Command::Load { path: real("ANY1"), image: rom, layout: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let read = |s: &mut Session, from: u16, to: u16| -> Vec<Value> {
        let r = s.execute(Command::Read { addr: Addr::from(from), len: to - from + 1 }).unwrap();
        r.get("bytes").and_then(Value::as_list).unwrap().to_vec()
    };
    let kam = read(&mut s, 0x0700, 0x07FF);
    assert!(kam.iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its KAM");
    let ram = read(&mut s, 0x0024, 0x06FF);
    assert!(ram.iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its RAM");
    s.execute(Command::KeyCycle).unwrap();
    assert_eq!(read(&mut s, 0x0700, 0x07FF), kam, "KAM kept");
    assert!(read(&mut s, 0x0024, 0x06FF).iter().all(|b| b.as_f64() == Some(0.0)), "RAM below the KAM cleared");
}

/// F14: KIP0, LAG0, M3Y and RAT1 are verified to the ANY1 ledger (their member is named), but the
/// definition side is the related search, which skips their own key, so they get no definition:
/// `definition` gives its no-definition answer, `lookups` names no table, `undefined` answers
/// without one, and `lookup_details` at a spark table names no ledger table or curve (its entry,
/// its argument sources, its template, which is pre-filled from the lookup record); `info.capabilities` leaves
/// `definition` out while the `ledger` response keeps the ledger's own list. ANY1.bin and the other three get the verified
/// definition. The `strategy` response marks exactly the four members.
#[test]
fn a_member_whose_definition_differs_gets_no_definition() {
    let reg = registry();
    let detail = Session::with_registry((reg).clone()).strategy_value(ANY1).unwrap();
    let marked: Vec<String> = detail
        .get("members")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .filter(|m| {
            let d = m.get("definition_differs");
            assert!(matches!(d, None | Some(Value::Bool(true))), "written only when set: {d:?}");
            d.is_some()
        })
        .map(|m| m.get("catch").and_then(Value::as_str).unwrap().to_string())
        .collect();
    assert_eq!(marked, DIFFERS);
    let all = ["definition", "cal", "labels", "key_cycle", "self_test", "dashboard", "bench", "engine", "phase"].map(|c| Value::Str(c.into())).to_vec();
    for catch in MEMBERS {
        let Some(rom) = image(catch) else { return };
        let mut s = Session::with_registry((reg).clone());
        let info = s.execute(Command::Load { path: real(catch), image: rom, layout: None }).unwrap();
        assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{catch}");
        let differs = DIFFERS.contains(&catch);
        let kind = info.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str).unwrap().to_string();
        let l = s.ledger_value().unwrap();
        assert_eq!((l.get("key"), l.get("member")), (Some(&Value::Str(ANY1.into())), Some(&Value::Str(member_id(catch)))), "{catch}");
        // A PIP at 1500 RPM, 3 per revolution, so the part-throttle spark tables are read.
        s.execute(Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) }).unwrap();
        s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
        let lookups = s.execute(Command::Lookups).unwrap();
        let tables = lookups.get("tables").and_then(Value::as_list).unwrap().to_vec();
        assert!(!tables.is_empty(), "{catch}: tables were looked up");
        let named = tables.iter().filter(|t| t.get("name") != Some(&Value::Null)).count();
        let d = s.execute(Command::Definition).unwrap();
        assert_eq!(l.get("capabilities"), Some(&Value::List(all.clone())), "{catch}: the ledger's own list");
        let served: Vec<Value> = all.iter().filter(|c| !differs || c.as_str() != Some("definition")).cloned().collect();
        assert_eq!(info.get("capabilities"), Some(&Value::List(served)), "{catch}: what the image is served");
        if differs {
            assert_ne!(kind, "verified", "{catch}");
            assert_eq!(info.get("definition"), Some(&Value::Null), "{catch}");
            assert_eq!((d.get("name"), d.get("tables").and_then(Value::as_list).map(<[Value]>::len)), (Some(&Value::Null), Some(0)), "{catch}");
            assert_eq!(named, 0, "{catch}: lookups name no table");
        } else {
            assert_eq!(kind, "verified", "{catch}");
            assert!(info.get("definition").and_then(Value::as_str).is_some(), "{catch}");
            assert!(named > 0, "{catch}: lookups name the defined tables");
        }
        // The other definition consumers take the missing definition without a panic.
        s.execute(Command::Undefined { details: true }).unwrap();
        let ld = s.execute(Command::LookupDetails { addr: SPARK[1], kind: None }).unwrap_or_else(|e| panic!("{catch}: lookup_details: {e}"));
        let (entry, text, template) = (ld.get("entry"), ld.get("text").and_then(Value::as_str).unwrap(), ld.get("template").and_then(Value::as_str).unwrap());
        // The ANY1 ledger's tables and curves the bundle names, as `table.<id>` or `function.<id>`.
        let words = text.replace(['\n', '[', ']', ',', '"', '(', ')'], " ");
        let l = any1(reg);
        let ids = l.tables.iter().map(|t| format!("table.{}", t.id)).chain(l.functions.iter().map(|f| format!("function.{}", f.id)));
        let named: Vec<String> = ids.filter(|r| words.split_whitespace().any(|w| w == r)).collect();
        if differs {
            assert_eq!((entry, ld.get("name")), (Some(&Value::Null), Some(&Value::Null)), "{catch}: lookup_details names no entry");
            assert!(template.starts_with("# Pre-filled from the lookup record"), "{catch}: the generic template\n{template}");
            assert!(named.is_empty(), "{catch}: no ledger table or curve named: {named:?}\n{text}");
        } else {
            assert_eq!(entry, Some(&Value::Str("table.spark_lom_sea".into())), "{catch}");
            assert!(template.starts_with("# The ledger's entry, as loaded.\n[table.spark_lom_sea]"), "{catch}\n{template}");
            assert!(named.iter().any(|r| r == "table.spark_lom_sea"), "{catch}: {named:?}");
        }
        // Capabilities other than the definition still apply.
        assert!(s.execute(Command::KeyCycle).is_ok(), "{catch}: key_cycle");
    }
}

/// F14 follows the image, not its path: KIP0 copied to a folder of its own, (1) alone, is found
/// through the library by its key, and (2) with an extends ledger written beside it
/// (`library::write_ledger_for`; its own member repeats KIP0's sha256 without the mark) is read
/// beside it. Neither is served a definition, and neither match is verified. ANY1.bin copied the
/// same way keeps its definition.
#[test]
fn a_copy_of_a_differing_member_gets_no_definition() {
    use eec_emu::library::{self, RegistryLibrary};
    let reg = registry();
    for catch in ["KIP0", "ANY1"] {
        let Some(rom) = image(catch) else { return };
        let dir = std::env::temp_dir().join(format!("eec-any1-copy-{catch}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("{catch}.bin"));
        std::fs::write(&file, &rom).unwrap();
        let open = |state: &str| {
            let mut s = Session::with_registry((reg).clone());
            let info = s.execute(Command::Load { path: file.to_str().unwrap().into(), image: rom.clone(), layout: None }).unwrap();
            assert_eq!(info.get("ledger_state"), Some(&Value::Str(state.into())), "{catch}");
            assert_eq!(info.get("ledger"), Some(&Value::Str(ANY1.into())), "{catch}");
            let kind = info.get("definition_match").and_then(|m| m.get("kind")).and_then(Value::as_str).unwrap().to_string();
            let has = info.get("capabilities").and_then(Value::as_list).unwrap().iter().any(|c| c.as_str() == Some("definition"));
            if catch == "KIP0" {
                assert_ne!(kind, "verified", "{catch} ({state})");
                assert_eq!(info.get("definition"), Some(&Value::Null), "{catch} ({state})");
                assert!(!has, "{catch} ({state})");
            } else {
                assert_eq!(kind, "verified", "{catch} ({state})");
                assert!(info.get("definition").and_then(Value::as_str).is_some(), "{catch} ({state})");
                assert!(has, "{catch} ({state})");
            }
        };
        open("library");
        let w = library::write_ledger_for(&file, &rom, &RegistryLibrary((reg).clone()), false).unwrap();
        assert_eq!(w.form.name(), "extends", "{catch}");
        let text = std::fs::read_to_string(&w.path).unwrap();
        assert!(!text.contains("definition_differs"), "the child member repeats the sha256 without the mark: {text}");
        open("beside");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Reads `readings` and returns its map.
fn readings(s: &mut Session) -> Value {
    s.execute(Command::Readings).unwrap()
}

/// S5 (F3, F11; emulator change 7): ANY1's dashboard follows the module. No plant, a PIP square
/// wave of 3 per revolution at 2000 RPM, and the A/D inputs of run `closed_loop` (ANY1.md §9.2;
/// `any1_runs.sh`: ECT 0x8C counts, a hot start), HSI 4 (A/C) low and IDM at 300 Hz as in the run.
/// - `rpm` is Ra6 / 4: 1998 ± 4 (FACT: Ra6 = 7992 at 2000 RPM, ANY1.md §2).
/// - `closed_loop` is the inverse of R98.2: open at 20 s, closed from 22.5 s (FACT, run
///   `closed_loop`: R98 = 0x05 to 20 s, 0x01 from 22.5 s).
/// - `spark_adv` is the spark word 0x0258 / 4.
/// - `fuel_in_sync` is `null`: the profile maps no sequential-fuel flag.
#[test]
fn any1_readings_follow_the_module() {
    let Some(rom) = image("ANY1") else { return };
    let mut s = Session::with_registry((registry()).clone());
    s.execute(Command::Load { path: real("ANY1"), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(eec_emu::session::PlantKind::None)).unwrap();
    // Run closed_loop's A/D (KAD, then ad6 0xA0 and ad7 0xC0); every other channel stays 0x200.
    for (ch, v) in [(1, 0x200), (2, 0x200), (3, 0x100), (4, 0x20), (6, 0xA0), (7, 0xC0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 0x20), (12, 0x60)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    s.execute(Command::SetHsi { pins: 0xEF }).unwrap();
    s.execute(Command::SetHsiWave { pin: 7, hz: 300.0 }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 2000.0, pips_per_rev: Some(3) }).unwrap();
    // R98, the low byte of the word at 0x0098.
    let r98 = |s: &mut Session| match s.execute(Command::ReadWord { addr: 0x0098 }).unwrap().get("value") {
        Some(Value::Int(w)) => *w & 0xFF,
        o => panic!("0x0098: {o:?}"),
    };
    s.execute(Command::Run(RunLength::Seconds(20.0))).unwrap();
    let open = readings(&mut s);
    let r98_open = r98(&mut s);
    s.execute(Command::Run(RunLength::Seconds(2.5))).unwrap();
    let closed = readings(&mut s);
    let r98_closed = r98(&mut s);
    let num = |v: &Value, k: &str| match v.get(k) {
        Some(Value::Num(x)) => *x,
        Some(Value::Int(x)) => *x as f64,
        o => panic!("{k}: {o:?}"),
    };
    for (r, at) in [(&open, 20.0), (&closed, 22.5)] {
        let rpm = num(r, "rpm");
        assert!((rpm - 1998.0).abs() <= 4.0, "{at} s: rpm {rpm}");
        assert_eq!(r.get("fuel_in_sync"), Some(&Value::Null), "{at} s");
    }
    // The open-loop flag R98.2 set, then clear; the reading is its inverse.
    assert_eq!((r98_open & 4, r98_closed & 4), (4, 0), "R98 {r98_open:#04x} then {r98_closed:#04x}");
    assert_eq!(open.get("closed_loop"), Some(&Value::Bool(false)), "20 s");
    assert_eq!(closed.get("closed_loop"), Some(&Value::Bool(true)), "22.5 s");
    let word = match s.execute(Command::ReadWord { addr: 0x0258 }).unwrap().get("signed") {
        Some(Value::Int(w)) => *w,
        o => panic!("0x0258: {o:?}"),
    };
    assert_eq!(num(&readings(&mut s), "spark_adv"), word as f64 / 4.0);
}

/// EDIS E4 branch review: ANY1's dashboard `closed_loop` ("!ram.olflg") is the phase's closed
/// loop, the open-loop flag R98.2 clear with every `[phase]` chain item passing. The strategy
/// clears R98.2 at 0x7323 before its tests and sets it again at 0x7386 when one fails, so between
/// the two the flag alone reads closed: with Wrmego clear (the warm-up item fails) and R98.2
/// clear, the reading with the phase profile is open and the flag alone closed. On any RAM the
/// reading is `PhaseProfile::closed_loop`, and with R98.2 set it is open either way.
#[test]
fn any1_dashboard_closed_loop_is_the_phases() {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::phase::PhaseProfile;
    let l = any1(registry());
    let d = l.profile.dashboard.as_ref().expect("ANY1's dashboard");
    let ph = PhaseProfile::from_ledger(&l).expect("ANY1's phase profile");
    let Some(rom) = image("ANY1") else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let (olflg, wrmego) = (ph.olflg, ph.wrmego);
    let set = |cpu: &mut Cpu, addr: u16, bit: u8, on: bool| {
        let v = cpu.bus.peek8(addr);
        cpu.bus.mem[addr as usize] = if on { v | 1 << bit } else { v & !(1 << bit) };
    };
    set(&mut cpu, olflg.addr, olflg.bit, false);
    set(&mut cpu, wrmego.addr, wrmego.bit, false);
    assert!(DashboardReadings::read_with(d, None, &cpu).closed_loop, "the flag alone reads closed");
    assert!(!DashboardReadings::read_with(d, Some(&ph), &cpu).closed_loop, "the warm-up item fails: open");
    assert_eq!(ph.dashboard_closed_loop(d, &cpu), Some(false));
    set(&mut cpu, olflg.addr, olflg.bit, true);
    assert!(!DashboardReadings::read_with(d, Some(&ph), &cpu).closed_loop && !DashboardReadings::read_with(d, None, &cpu).closed_loop, "R98.2 set: open");
    // Any RAM: the reading is the phase's.
    let mut x: u32 = 0x1234_5678;
    for _ in 0..200 {
        for a in 0x0010..0x0800u16 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            cpu.bus.mem[a as usize] = x as u8;
        }
        assert_eq!(DashboardReadings::read_with(d, Some(&ph), &cpu).closed_loop, ph.closed_loop(&cpu));
    }
}
