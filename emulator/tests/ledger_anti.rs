//! ANTI's ledger (GHAJ0) through a session on the repository library: its key cycle, its
//! dashboard readings against the module's own RAM, and its phase profile. Research:
//! `research/05-hardware-io/anti-definition/profile-trace.md` (run logs beside it in `runs/`).
//! Skips without the research tree.
mod common;

use eec_emu::addr::Addr;
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, RunLength, Session, Value};
use eec_emu::{ledger::StrategyLedger, Cpu};

/// ANTI's strategy key.
const ANTI: &str = "v3-39262206ff495d80";

fn anti() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(ANTI.parse().unwrap()).expect("the ANTI ledger")
}

fn rel() -> String {
    let l = anti();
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

/// `key_cycle` keeps exactly the ledger's KAM, 0x0694-0x07FF, as the module left it, and the
/// reset clears the RAM below (0x0016-0x0691, 0x2039-0x2046; the stack starts at 0x0694, so
/// 0x0692-0x0693 hold its first return address; profile-trace.md section 5): the KAM signature
/// checked at 0x54F9-0x5517 survives, so the KAM-fault bit R28.7 stays clear after the cycle, and
/// so does the key-on BP 0x0756 with its KAM flag 0x0744.7 (trace-4 section 1).
#[test]
fn anti_key_cycle_keeps_kam() {
    let Some(mut s) = session() else { return };
    s.execute(Command::SetHsiWave { pin: 2, hz: 152.0 }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(8.0))).unwrap();
    let kam = read(&mut s, 0x0694, 0x07FF);
    assert_eq!(read(&mut s, 0x0744, 0x0744)[0].as_f64().unwrap() as u8 & 0x80, 0x80, "BP sampled at key-on");
    assert!(read(&mut s, 0x0016, 0x0691).iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its RAM");
    s.execute(Command::KeyCycle).unwrap();
    assert_eq!(read(&mut s, 0x0694, 0x07FF), kam, "KAM kept");
    assert!(read(&mut s, 0x0016, 0x0691).iter().all(|b| b.as_f64() == Some(0.0)), "RAM below the KAM cleared");
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    assert_eq!(read(&mut s, 0x0028, 0x0028)[0].as_f64().unwrap() as u8 & 0x80, 0, "no KAM fault (R28.7)");
    assert_eq!(read(&mut s, 0x0744, 0x0744)[0].as_f64().unwrap() as u8 & 0x80, 0x80, "the BP flag kept");
}

/// ANTI's dashboard follows the module, with no plant: a PIP square wave of 2 per revolution at
/// 2000 RPM, warm A/D inputs, the EGO channel high (lean, out of the self-test band), A/C low,
/// MAP at 152 Hz on HSI 2.
/// - `rpm` is Ra4 / 4 within 4 rpm of 2000.
/// - `spark_adv` is the spark word 0x0238 / 4; `vbat` is 0x0337 / 16; `bp_inhg` is 0x0757 / 8.
/// - `pw_ms` is (2 x 0x032A + 0x0306) x 2.4 µs (runs pw_1500, pw_2500: each injector's high time).
/// - `fuel_in_sync` is R2E.7: clear without CID.
#[test]
fn anti_readings_follow_the_module() {
    let Some(mut s) = session() else { return };
    s.execute(Command::Plant(eec_emu::session::PlantKind::None)).unwrap();
    for (ch, v) in [(1, 0x200), (2, 0x200), (3, 0x100), (4, 1000), (6, 0xA0), (7, 0xB0), (8, 0x8C), (9, 0x230), (10, 0x100), (11, 1000), (12, 0x60)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    s.execute(Command::SetHsi { pins: 0xEF }).unwrap();
    s.execute(Command::SetHsiWave { pin: 2, hz: 152.0 }).unwrap();
    s.execute(Command::SetPipRpm { rpm: 2000.0, pips_per_rev: Some(2) }).unwrap();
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
    assert_eq!(num("spark_adv"), word(&mut s, 0x0238) as i16 as f64 / 4.0);
    assert_eq!(num("vbat"), byte(&mut s, 0x0337) / 16.0);
    assert_eq!(num("bp_inhg"), byte(&mut s, 0x0757) / 8.0);
    assert!((25.0..32.0).contains(&num("bp_inhg")), "BP: {}", num("bp_inhg"));
    let pw = (2 * word(&mut s, 0x032A) + word(&mut s, 0x0306)) as f64 * 0.0024;
    assert!((num("pw_ms") - pw).abs() < 1e-9, "pw {} against {pw}", num("pw_ms"));
    assert!(pw > 1.0, "fuelling: {pw} ms");
    // F3: the boost loop's MAP 0x02F8 (1/512 inHg; 152 Hz through 0xD2D2 is 28.75 inHg, 97.4
    // kPa) and its solenoid duty 0x02E0 (100/32768 %).
    assert_eq!(num("map_inhg"), word(&mut s, 0x02F8) as f64 / 512.0);
    assert!((num("map_inhg") - 28.75).abs() < 0.1, "MAP: {}", num("map_inhg"));
    assert_eq!(num("boost_duty"), word(&mut s, 0x02E0) as f64 * 100.0 / 32768.0);
    assert_eq!(r.get("fuel_in_sync"), Some(&Value::Bool(false)), "no CID, no sync");
    assert_eq!(r.get("synced"), Some(&Value::Bool(false)));
}

/// ANTI's dashboard `closed_loop` ("!ram.olflg") is the phase's closed loop: the open-loop flag
/// R69.5 clear with every `[phase]` chain item passing. With Wrmego (Re9.2) clear and R69.5 clear
/// the flag alone reads closed and the phase's reading open; on any RAM the reading is
/// `PhaseProfile::closed_loop`. The chain is the ROM's 14 tests at 0x92A5-0x9309 less the cold
/// closed-throttle test at 0x9309 (an equality on Iscflg the chain cannot state; when it fails the
/// phase reads open loop for `other`), then the HEGO fault Re9.1 and the EGO event count 0x024C
/// (0x9339-0x9347), which take the open-loop path without setting R69.5.
#[test]
fn anti_dashboard_closed_loop_is_the_phases() {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::phase::PhaseProfile;
    let l = anti();
    let d = l.profile.dashboard.as_ref().expect("ANTI's dashboard");
    let ph = PhaseProfile::from_ledger(l).expect("ANTI's phase profile");
    assert_eq!(ph.chain.len(), 16);
    assert_eq!((ph.olflg.addr, ph.olflg.bit, ph.wrmego.addr, ph.wrmego.bit), (0x0069, 5, 0x00E9, 2));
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
