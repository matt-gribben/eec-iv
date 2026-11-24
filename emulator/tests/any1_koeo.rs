//! ANY1's self-test (EDIS E4 step S3): STO is HSO 9 (`[self_test] sto` on an hso pin, F10) and
//! the fast block sends each three-digit code second, third, first (`fast_digit_order`, F9; the
//! ROM's digit sender at 0x250F-0x251A). With STI grounded and nothing else driven (A/D 0x200 on
//! every channel, no PIP, no bench), ANY1.bin's KOEO reports seven codes, then the separator and
//! the continuous-memory code 512 (FACT: runs `koeo_default_hso9` and `koeo_default_long_hso9`,
//! `research/05-hardware-io/edis-native/ANY1.md` §11.8). The core, the session and a routine host
//! decode them from the same line (eec-run: `eec_run_gates.rs`).

mod common;

use eec_emu::engine::EngineSim;
use eec_emu::harness::{self, Static, HSO_STO_LOG_LIMIT};
use eec_emu::ledger::{Pin, Registry, StrategyLedger};
use eec_emu::machine_with_rom;
use eec_emu::periph::{HsoEvent, STATES_PER_SECOND};
use eec_emu::routine::{BenchHost, RoutineHost};
use eec_emu::session::{Command, RunLength, Session, Value};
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

fn any1() -> &'static StrategyLedger {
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
    assert_eq!((t.sto_line, t.sti_hsi, t.mil_bit, t.fast_digit_order), (Pin::Hso(9), 3, None, [2, 3, 1]));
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
    let raw = eec_emu::sto::decode(&eec_emu::sto::pulses_from_hso(&cpu.bus.periph.hso_log, 9, 0, cpu.bus.periph.states));
    assert_eq!(blocks_of(&raw).0.codes, [591, 211, 225, 395, 262, 655, 565, 10, 125]);
}

/// A session opened by ANY1's real path finds the ledger beside it and returns the same codes
/// from `codes`; the HSO log never filled between harvests.
#[test]
fn any1_codes_through_the_session() {
    let Some(rom) = common::required(ROM) else { return };
    let mut s = Session::with_registry(common::library());
    let info = s.execute(Command::Load { path: real(), image: rom }).unwrap();
    assert_eq!(info.get("ledger_state"), Some(&Value::Str("beside".into())));
    s.execute(Command::SetHsi { pins: STI_GROUNDED }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(60.0))).unwrap();
    let v = s.execute(Command::Codes).unwrap();
    let blocks: Vec<StoBlock> = v
        .get("blocks")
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
        .collect();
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
    let mut s = Session::with_registry(common::library());
    s.execute(Command::Load { path: real(), image: rom }).unwrap();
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
    let reg: &'static Registry = Registry::from_ledgers(vec![l]);
    let mut host = BenchHost::new(machine_with_rom(&rom).unwrap(), EngineSim::for_ledger(&reg.ledgers[0]).unwrap());
    assert_eq!(host.cpu.bus.periph.hso_log_limit, HSO_STO_LOG_LIMIT);
    host.run_seconds(0.1);
    // A slow code 12 on HSO 9 (A9L drives no HSO 9): 0.5 s cells, commands every 1 ms.
    let ms = STATES_PER_SECOND / 1000;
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
