//! ANY1's self-test (EDIS E4 step S3): STO is HSO 9 (`[self_test] sto` on an hso pin, F10) and
//! the fast block sends each three-digit code second, third, first (`fast_digit_order`, F9; the
//! ROM's digit sender at 0x250F-0x251A). With STI grounded and nothing else driven (A/D 0x200 on
//! every channel, no PIP, no bench), ANY1.bin's KOEO reports seven codes, then the separator and
//! the continuous-memory code 512 (FACT: runs `koeo_default_hso9` and `koeo_default_long_hso9`,
//! `research/05-hardware-io/edis-native/ANY1.md` §11.8). The core, the session and a routine host
//! decode them from the same line (eec-run: `eec_run_gates.rs`).
//!
//! On the bench (EDIS E4 step S4, `[bench]`, F12): A/C (HSI 4) held low, the IDM heartbeat on
//! HSI 7, MAF 16 and NDS 256 counts, OCC and the fuel-pump monitor following the outputs; after a
//! key cycle that keeps the KAM, KOEO passes: 111, separator, 111 (FACT, run `koeo_pass`).

mod common;

use eec_emu::engine::EngineSim;
use eec_emu::harness::{self, Static, HSO_STO_LOG_LIMIT};
use eec_emu::ledger::{Pin, Registry, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::periph::{HsoEvent, DEFAULT_STATES_PER_SECOND};
use eec_emu::routine::{BenchHost, RoutineHost};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::sto::{PulseClass, StoBlock};

/// ANY1.bin, relative to `common::corpus()`.
const ROM: &str = "58665f2f/roms/ANY1.bin";
/// ANY1's strategy key.
const ANY1: &str = "v3-58665f2f230dd1ef";
/// The on-demand codes of the fast block, its digits put back in order (sent 591 211 225 395
/// 262 655 565).
const SEVEN: [u16; 7] = [159, 121, 522, 539, 226, 565, 556];
/// STI (HSI 3) grounded, every other pin high.
const STI_GROUNDED: u8 = 0xF7;

fn any1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANY1.parse().unwrap()).expect("the ANY1 ledger")
}

/// The image's real path, so a session finds the ledger beside it.
fn real() -> String {
    common::corpus().join(ROM).to_str().unwrap().into()
}

/// The first fast block that carries codes, and the first slow one.
fn blocks_of(blocks: &[StoBlock]) -> (&StoBlock, Option<&StoBlock>) {
    let fast = blocks.iter().find(|b| b.class == PulseClass::Fast && b.codes.len() > 1).unwrap_or_else(|| panic!("no fast block: {blocks:?}"));
    (fast, blocks.iter().find(|b| b.class == PulseClass::Slow))
}

/// The fast block: the seven codes, the separator, then 512.
#[track_caller]
fn assert_fast(blocks: &[StoBlock]) {
    let (fast, _) = blocks_of(blocks);
    assert_eq!(fast.split_at_separator(), (SEVEN.to_vec(), vec![512]), "{blocks:?}");
}

#[test]
fn any1_koeo_with_sti_only_reports_its_seven_codes() {
    let Some(rom) = common::required(ROM) else { return };
    let t = any1().profile.self_test.as_ref().expect("ANY1 declares self_test");
    assert_eq!((t.sto_line, t.sti_hsi(), t.mil_bit, t.fast_digit_order), (Pin::Hso(9), Some(3), None, [2, 3, 1]));
    let mut cpu = machine_with_rom(&rom).unwrap();
    cpu.bus.periph.hso_log_limit = HSO_STO_LOG_LIMIT;
    cpu.bus.periph.set_hsi_pins(STI_GROUNDED);
    harness::run_seconds(&mut cpu, &mut Static, 60.0);
    assert!(cpu.bus.periph.hso_log.len() < HSO_STO_LOG_LIMIT, "the log held the run");
    assert_eq!(harness::sto_log_full_at(&cpu, t), None);
    let blocks = harness::sto_blocks_on(&cpu, t, 0);
    assert_fast(&blocks);
    // The slow output starts 159 (the run ends inside it, FACT run koeo_default_hso9).
    let slow = blocks_of(&blocks).1.expect("a slow block");
    assert_eq!(&slow.codes[..3], &[159, 121, 522], "{blocks:?}");
    // As sent, without the profile's order.
    let raw = eec_emu::sto::decode(&eec_emu::sto::pulses_from_hso(&cpu.bus.periph.hso_log, 9, 0, cpu.bus.periph.states, cpu.states_per_second()));
    assert_eq!(blocks_of(&raw).0.codes, [591, 211, 225, 395, 262, 655, 565, 10, 125]);
}

/// The session's `codes` response as blocks (class and codes).
fn session_blocks(s: &mut Session) -> Vec<StoBlock> {
    let v = s.execute(Command::Codes).unwrap();
    v.get("blocks")
        .and_then(Value::as_list)
        .unwrap()
        .iter()
        .map(|b| StoBlock {
            class: match b.get("class").and_then(Value::as_str).unwrap() {
                "fast" => PulseClass::Fast,
                "slow" => PulseClass::Slow,
                _ => PulseClass::Other,
            },
            start: 0.0,
            end: 0.0,
            pulses: 0,
            codes: b.get("codes").and_then(Value::as_list).unwrap().iter().map(|c| c.as_f64().unwrap() as u16).collect(),
        })
        .collect()
}

/// A session opened by ANY1's real path finds the ledger beside it and returns the same codes
/// from `codes`; the HSO log never filled between harvests.
#[test]
fn any1_codes_through_the_session() {
    let Some(rom) = common::required(ROM) else { return };
    let mut s = Session::with_registry((common::library()).clone());
    let info = s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    s.execute(Command::SetHsi { pins: STI_GROUNDED }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(60.0))).unwrap();
    let blocks = session_blocks(&mut s);
    assert_fast(&blocks);
    assert_eq!(&blocks_of(&blocks).1.expect("a slow block").codes[..3], &[159, 121, 522]);
    let out = s.execute(Command::Outputs { last: Some(0) }).unwrap();
    assert_eq!(out.get("hso_lost").and_then(Value::as_f64), Some(0.0));
}

/// Routines read the codes through `RoutineHost::codes`. ANY1 declares no engine profile in this
/// step, so its host is the session (a `BenchHost` needs one); the fast block is the same.
#[test]
fn any1_codes_through_a_routine() {
    let Some(rom) = common::required(ROM) else { return };
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    s.set_sti(true);
    s.execute(Command::Run(RunLength::Seconds(8.0))).unwrap();
    assert_fast(&RoutineHost::codes(&mut s));
}

/// `BenchHost` with a ledger whose STO is an HSO channel (GUFB's text, STO moved to HSO 9): the
/// HSO log is raised to hold a whole routine, and `codes` decodes the channel's commands from the
/// last key-on only (a reset does not empty the HSO log).
#[test]
fn bench_host_decodes_an_hso_line_from_key_on() {
    let Some(rom) = common::a9l_image() else { return };
    let text = common::gufb_text().replacen("sto      = { pin = \"lso:5\"", "sto      = { pin = \"hso:9\"", 1).replacen("mil          = \"signal.sto\"\n", "", 1);
    let l = StrategyLedger::parse(&text, &common::gufb().source, common::gufb_sig()).unwrap_or_else(|r| panic!("{r}"));
    let reg: std::sync::Arc<Registry> = Registry::from_ledgers(vec![l]);
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(&reg.ledgers[0]).unwrap());
    assert_eq!(host.cpu.bus.periph.hso_log_limit, HSO_STO_LOG_LIMIT);
    host.run_seconds(0.1);
    // A slow code 12 on HSO 9 (A9L drives no HSO 9): 0.5 s cells, commands every 1 ms.
    let ms = DEFAULT_STATES_PER_SECOND / 1000;
    let mut t = host.cpu.states;
    for (on, off) in [(500, 2000), (500, 500), (500, 4000)] {
        for (n, cmd) in [(on, 0x19u8), (off, 0x09)] {
            for _ in 0..n {
                host.cpu.bus.periph.hso_log.push(HsoEvent { time: 0, cmd, state: t });
                t += ms;
            }
        }
    }
    host.cpu.bus.periph.states = t;
    host.cpu.states = t;
    let codes = host.codes();
    assert_eq!(codes.iter().find(|b| b.class == PulseClass::Slow).map(|b| b.codes.clone()), Some(vec![12]), "{codes:?}");
    host.key_cycle().unwrap();
    assert!(host.codes().iter().all(|b| b.codes.is_empty()), "nothing from before the key-on");
}

/// KOEO on the bench, as run `koeo_pass` drives it: the image opened by `path` (the ledger beside
/// it), the bench plant, 5 s to write the KAM, a key cycle (without it the memory code is 512),
/// STI grounded, 15 s. Returns the last fast block's codes split at the separator.
fn bench_koeo(path: &str, rom: Vec<u8>) -> (Vec<u16>, Vec<u16>) {
    let mut s = Session::with_registry((common::library()).clone());
    let info = s.execute(Command::Load { path: path.into(), image: rom, layout: None }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())), "{info:?}");
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(Command::Run(RunLength::Seconds(5.0))).unwrap();
    s.execute(Command::KeyCycle).unwrap();
    RoutineHost::set_sti(&mut s, true);
    s.execute(Command::Run(RunLength::Seconds(15.0))).unwrap();
    let blocks = session_blocks(&mut s);
    blocks.iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).unwrap_or_else(|| panic!("no fast block: {blocks:?}")).split_at_separator()
}

/// ANY1 declares `bench`: the bench holds A/C (HSI 4) low and drives the IDM heartbeat on HSI 7
/// (both its own lines), and KOEO passes, 111 then 111 after the separator (FACT, run
/// `koeo_pass`).
#[test]
fn any1_koeo_on_the_bench_passes() {
    let Some(rom) = common::required(ROM) else { return };
    let b = any1().profile.bench.as_ref().expect("ANY1 declares bench");
    assert_eq!((b.koeo_hsi_low.as_slice(), b.idm_hsi, b.koeo_idm_half_period_states), (&[4u8][..], Some(7), Some(1250)));
    use eec_emu::ledger::AnalogIn::Ad;
    assert_eq!(b.koeo_ad, [(Ad(6), 16), (Ad(7), 176), (Ad(10), 256)]);
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom.clone(), layout: None }).unwrap();
    let r = s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    assert_eq!(r.get("owned_hsi").and_then(Value::as_f64), Some(f64::from(1u8 << 4 | 1 << 7)), "{r:?}");
    assert_eq!(bench_koeo(&real(), rom), (vec![111], vec![111]));
}

/// The same bench with `koeo_idm_half_period_states` removed, in a temporary copy of ANY1's folder
/// (ledger, `code.sig` and the image, opened by the copy's path so the edited ledger beside it is
/// read): no heartbeat, so KOEO reports 226 (FACT, run `koeo_no_idm`).
#[test]
fn any1_koeo_without_the_idm_heartbeat_reports_226() {
    let Some(rom) = common::required(ROM) else { return };
    let folder = common::corpus().join("58665f2f");
    // A strategy folder is named after its strategy (ledger-beside-rom.md D10).
    let top = std::env::temp_dir().join(format!("eec-any1-no-idm-{}", std::process::id()));
    let dir = top.join("58665f2f");
    let _ = std::fs::remove_dir_all(&top);
    std::fs::create_dir_all(dir.join("roms")).unwrap();
    let text = std::fs::read_to_string(folder.join("ledger.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("koeo_idm_half_period_states")).expect("the key").to_string();
    std::fs::write(dir.join("ledger.toml"), text.replacen(&format!("{line}\n"), "", 1)).unwrap();
    std::fs::copy(folder.join("code.sig"), dir.join("code.sig")).unwrap();
    let file = dir.join("roms/ANY1.bin");
    std::fs::write(&file, &rom).unwrap();
    let codes = bench_koeo(file.to_str().unwrap(), rom);
    std::fs::remove_dir_all(&top).unwrap();
    assert_eq!(codes, (vec![226], vec![111]));
}

/// The built-in KOEO routine (`expect codes pass`) through the session's routine command on the
/// bench, as A9L's runs (`session_a9l::koeo_routine_on_the_bench`). ANY1 declares no engine
/// profile in this step, so a `BenchHost` (which needs one) cannot hold it.
#[test]
fn the_koeo_routine_passes_on_any1() {
    let Some(rom) = common::required(ROM) else { return };
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Bench)).unwrap();
    s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Builtin("koeo".into()), max_seconds: None }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    assert_eq!((r.get("passed").and_then(Value::as_f64), r.get("failed").and_then(Value::as_f64)), (Some(1.0), Some(0.0)), "{r:?}");
    let texts: Vec<&str> = r.get("log").and_then(Value::as_list).unwrap().iter().filter(|l| l.get("kind").and_then(Value::as_str) == Some("pass")).filter_map(|l| l.get("text").and_then(Value::as_str)).collect();
    assert_eq!(texts, ["codes pass", "Finished: 1 passed"]);
    let blocks = session_blocks(&mut s);
    let fast = blocks.iter().rev().find(|b| b.class == PulseClass::Fast && !b.codes.is_empty()).unwrap();
    assert_eq!(fast.codes, [111, 10, 111]);
}
