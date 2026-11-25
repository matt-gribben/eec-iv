//! VET1's ledger (50a1cbf8) through a session on the repository library: its key cycle, its
//! dashboard readings against the module's own RAM, and its phase profile. Research:
//! `research/05-hardware-io/vet1-definition/profile-trace.md` (run logs beside it in `runs/`).
//! Skips without the research tree.
mod common;

use eec_emu::addr::Addr;
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, RunLength, Session, Value};
use eec_emu::{Cpu, ledger::StrategyLedger};

/// VET1's strategy key.
const VET1: &str = "v3-50a1cbf89b0f2180";

fn vet1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(VET1.parse().unwrap()).expect("the VET1 ledger")
}

fn rel() -> String {
    let l = vet1();
    common::member_path(&l.source, &l.reference_member().image)
}

fn image() -> Option<Vec<u8>> {
    common::required(&rel())
}

fn real() -> String {
    common::corpus().join(rel()).to_str().unwrap().into()
}

fn session() -> Option<Session> {
    let rom = image()?;
    let mut s = Session::with_registry((common::library()).clone());
    s.execute(Command::Load { path: real(), image: rom, layout: None }).unwrap();
    Some(s)
}

fn read(s: &mut Session, from: u16, to: u16) -> Vec<Value> {
    let r = s.execute(Command::Read { addr: Addr::from(from), len: to - from + 1 }).unwrap();
    r.get("bytes").and_then(Value::as_list).unwrap().to_vec()
}

/// `key_cycle` keeps exactly the ledger's KAM, 0x0700-0x07FF, as the module left it, and the
/// reset clears the RAM below (0x0016-0x0693, profile-trace.md section 1). Runs `koeo_kam_*`
/// showed that keeping 0x0700-0x0701 alone loses VET1's keep-alive memory (code 512).
#[test]
fn vet1_key_cycle_keeps_kam() {
    let Some(mut s) = session() else { return };
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let kam = read(&mut s, 0x0700, 0x07FF);
    assert!(kam.iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its KAM");
    assert!(read(&mut s, 0x0742, 0x07C0).iter().any(|b| b.as_f64() != Some(0.0)), "in the range it uses");
    assert!(read(&mut s, 0x0016, 0x0693).iter().any(|b| b.as_f64() != Some(0.0)), "and its RAM");
    s.execute(Command::KeyCycle).unwrap();
    assert_eq!(read(&mut s, 0x0700, 0x07FF), kam, "KAM kept");
    assert!(read(&mut s, 0x0016, 0x0693).iter().all(|b| b.as_f64() == Some(0.0)), "RAM below the KAM cleared");
}

/// VET1's dashboard follows the module, with no plant: a PIP square wave of 3 per revolution at
/// 2000 RPM, the census's warm A/D inputs, the EGO channels high (lean, out of the self-test
/// band), A/C low and IDM at 300 Hz.
/// - `rpm` is Ra4 / 4 within 4 rpm of 2000.
/// - `spark_adv` is the spark word 0x023C / 4; `vbat` is 0x0329 / 16; `bp_inhg` is 0x0757 / 8.
/// - `pw_ms` is (2 x 0x0320 + 0x0302) x 2.4 µs (runs pw_1500, pw_2500: HSO 0's high time).
/// - `fuel_in_sync` is R2E.7: clear without CID (run cid_none).
#[test]
fn vet1_readings_follow_the_module() {
    let Some(mut s) = session() else { return };
    s.execute(Command::Plant(eec_emu::session::PlantKind::None)).unwrap();
    for (ch, v) in [(1, 0x200), (2, 0x200), (3, 0x100), (4, 1000), (6, 0xA0), (7, 0xB0), (8, 0x8C), (9, 0x268), (10, 0x100), (11, 1000), (12, 0x60)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    s.execute(Command::SetHsi { pins: 0xEF }).unwrap();
    s.execute(Command::SetHsiWave { pin: 7, hz: 300.0 }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 2000.0, pips_per_rev: Some(3) }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    let r = s.execute(Command::Readings).unwrap();
    let num = |k: &str| match r.get(k) {
        Some(Value::Num(x)) => *x,
        Some(Value::Int(x)) => *x as f64,
        o => panic!("{k}: {o:?}"),
    };
    let word = |s: &mut Session, addr: u16| match s.execute(Command::ReadWord { addr }).unwrap().get("value") {
        Some(Value::Int(w)) => *w,
        o => panic!("{addr:#06x}: {o:?}"),
    };
    let byte = |s: &mut Session, addr: u16| read(s, addr, addr)[0].as_f64().unwrap();
    assert!((num("rpm") - 2000.0).abs() <= 4.0, "rpm {}", num("rpm"));
    assert_eq!(num("spark_adv"), word(&mut s, 0x023C) as i16 as f64 / 4.0);
    assert_eq!(num("vbat"), byte(&mut s, 0x0329) / 16.0);
    assert_eq!(num("bp_inhg"), byte(&mut s, 0x0757) / 8.0);
    let pw = (2 * word(&mut s, 0x0320) + word(&mut s, 0x0302)) as f64 * 0.0024;
    assert!((num("pw_ms") - pw).abs() < 1e-9, "pw {} against {pw}", num("pw_ms"));
    assert!(pw > 1.0, "fuelling: {pw} ms");
    assert_eq!(r.get("fuel_in_sync"), Some(&Value::Bool(false)), "no CID, no sync");
    assert_eq!(r.get("synced"), Some(&Value::Bool(false)));
}

/// VET1's dashboard `closed_loop` ("!ram.olflg") is the phase's closed loop: the open-loop flag
/// R69.5 clear with every `[phase]` chain item passing. With Wrmego (Reb.2) clear and R69.5 clear
/// the flag alone reads closed and the phase's reading open; on any RAM the reading is
/// `PhaseProfile::closed_loop`. The chain is the ROM's 14 tests at 0x8986-0x89DA and the HEGO
/// fault Reb.1 after them.
#[test]
fn vet1_dashboard_closed_loop_is_the_phases() {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::phase::PhaseProfile;
    let l = vet1();
    let d = l.profile.dashboard.as_ref().expect("VET1's dashboard");
    let ph = PhaseProfile::from_ledger(l).expect("VET1's phase profile");
    assert_eq!(ph.chain.len(), 15);
    assert_eq!((ph.olflg.addr, ph.olflg.bit, ph.wrmego.addr, ph.wrmego.bit), (0x0069, 5, 0x00EB, 2));
    let Some(rom) = image() else { return };
    let mut cpu = machine_with_rom(&rom).unwrap();
    let set = |cpu: &mut Cpu, addr: u16, bit: u8, on: bool| {
        let v = cpu.bus.peek8(addr);
        cpu.bus.mem[addr as usize] = if on { v | 1 << bit } else { v & !(1 << bit) };
    };
    set(&mut cpu, ph.olflg.addr, ph.olflg.bit, false);
    set(&mut cpu, ph.wrmego.addr, ph.wrmego.bit, false);
    assert!(DashboardReadings::read_with(d, None, &cpu).closed_loop, "the flag alone reads closed");
    assert!(!DashboardReadings::read_with(d, Some(&ph), &cpu).closed_loop, "the warm-up item fails: open");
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
