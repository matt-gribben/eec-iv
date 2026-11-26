//! T4J1's ledger (CZAW0-e708e5b1) through a session on the repository library: its key cycle, its
//! dashboard readings against the module's own RAM, and its phase profile. Research:
//! `research/05-hardware-io/t4j1-definition/profile-trace.md` (run logs beside it in `runs/`).
//! Skips without the research tree.
mod common;

use eec_emu::addr::Addr;
use eec_emu::machine_with_rom;
use eec_emu::session::{Command, RunLength, Session, Value};
use eec_emu::{ledger::StrategyLedger, Cpu};

/// T4J1's strategy key.
const T4J1: &str = "v3-e708e5b1cf7b8d36";

fn t4j1() -> &'static std::sync::Arc<StrategyLedger> {
    common::library().by_key(T4J1.parse().unwrap()).expect("the T4J1 ledger")
}

fn rel() -> String {
    let l = t4j1();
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

/// `key_cycle` keeps exactly the ledger's KAM, 0x0728-0x08FF, as the module left it, and the
/// reset clears the RAM below (0x0016-0x0727, 0x203E-0x204B; profile-trace.md section 9): the KAM
/// signature 0x07DC = 0xAA, 0x07DD = 0xC6 and 0x0858 = 0x75 (checked at 0x552D-0x553D) survives,
/// so the KAM-fault bit R28.7 stays clear after the cycle.
#[test]
fn t4j1_key_cycle_keeps_kam() {
    let Some(mut s) = session() else { return };
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let kam = read(&mut s, 0x0728, 0x08FF);
    assert_eq!([0x07DC, 0x07DD, 0x0858].map(|a| read(&mut s, a, a)[0].as_f64().unwrap() as u8), [0xAA, 0xC6, 0x75], "the KAM signature");
    assert!(read(&mut s, 0x0016, 0x0727).iter().any(|b| b.as_f64() != Some(0.0)), "the module has written its RAM");
    s.execute(Command::KeyCycle).unwrap();
    assert_eq!(read(&mut s, 0x0728, 0x08FF), kam, "KAM kept");
    assert!(read(&mut s, 0x0016, 0x0727).iter().all(|b| b.as_f64() == Some(0.0)), "RAM below the KAM cleared");
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    assert_eq!(read(&mut s, 0x0028, 0x0028)[0].as_f64().unwrap() as u8 & 0x80, 0, "no KAM fault (R28.7)");
}

/// T4J1's dashboard follows the module, with no plant: a PIP square wave of 3 per revolution at
/// 2000 RPM, warm A/D inputs, the EGO channels high (lean, out of the self-test band), A/C low.
/// - `rpm` is Raa / 4 within 4 rpm of 2000.
/// - `spark_adv` is the spark word 0x0554 / 4; `vbat` is 0x032E / 16; `bp_inhg` is 0x07E3 / 8.
/// - `pw_ms` is (2 x 0x02D4 + 0x0304) x 2.4 µs (runs pw_1500, pw_2500: HSO 0's high time).
/// - `fuel_in_sync` is R2E.7: clear without CID.
#[test]
fn t4j1_readings_follow_the_module() {
    let Some(mut s) = session() else { return };
    s.execute(Command::Plant(eec_emu::session::PlantKind::None)).unwrap();
    for (ch, v) in [(1, 0x200), (2, 0x200), (3, 0x100), (4, 1000), (6, 0xA0), (7, 0xB0), (8, 0x8C), (9, 0x230), (10, 0x100), (11, 1000), (12, 0x60)] {
        s.execute(Command::SetAd { channel: ch, counts: v }).unwrap();
    }
    s.execute(Command::SetHsi { pins: 0xEF }).unwrap();
    s.execute(Command::SetHsiWave { pin: 2, hz: 159.0 }).unwrap();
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
    assert_eq!(num("spark_adv"), word(&mut s, 0x0554) as i16 as f64 / 4.0);
    assert_eq!(num("vbat"), byte(&mut s, 0x032E) / 16.0);
    assert_eq!(num("bp_inhg"), byte(&mut s, 0x07E3) / 8.0);
    assert!((25.0..32.0).contains(&num("bp_inhg")), "BP from the 159 Hz wave: {}", num("bp_inhg"));
    let pw = (2 * word(&mut s, 0x02D4) + word(&mut s, 0x0304)) as f64 * 0.0024;
    assert!((num("pw_ms") - pw).abs() < 1e-9, "pw {} against {pw}", num("pw_ms"));
    assert!(pw > 1.0, "fuelling: {pw} ms");
    assert_eq!(r.get("fuel_in_sync"), Some(&Value::Bool(false)), "no CID, no sync");
    assert_eq!(r.get("synced"), Some(&Value::Bool(false)));
}

/// T4J1's dashboard `closed_loop` ("!ram.olflg") is the phase's closed loop: the open-loop flag
/// Re2.4 clear with every `[phase]` chain item passing. With Wrmego (Ref.2) clear and Re2.4 clear
/// the flag alone reads closed and the phase's reading open; on any RAM the reading is
/// `PhaseProfile::closed_loop`. The chain is the ROM's 15 tests at 0x88F0-0x8946 and the HEGO
/// fault Ref.1 after them.
#[test]
fn t4j1_dashboard_closed_loop_is_the_phases() {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::phase::PhaseProfile;
    let l = t4j1();
    let d = l.profile.dashboard.as_ref().expect("T4J1's dashboard");
    let ph = PhaseProfile::from_ledger(l).expect("T4J1's phase profile");
    assert_eq!(ph.chain.len(), 16);
    assert_eq!((ph.olflg.addr, ph.olflg.bit, ph.wrmego.addr, ph.wrmego.bit), (0x00E2, 4, 0x00EF, 2));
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

/// The session refuses the boost faults where the part is missing, as the routine's steps do and
/// the UI hides the switches (boost B6, the UI review): T4J1 has a Roots blower (no wastegate)
/// and reads no MAP sensor from the plant. Turning either off is always accepted.
#[test]
fn boost_faults_are_refused_without_the_part() {
    use eec_emu::session::{EngineSettings, PlantKind};
    let Some(mut s) = session() else { return };
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    for (settings, why) in [
        (EngineSettings { wastegate_shut: Some(true), ..Default::default() }, "no wastegate"),
        (EngineSettings { map_open: Some(true), ..Default::default() }, "no MAP sensor input"),
    ] {
        let e = s.execute(Command::Engine(settings)).expect_err("refused");
        assert!(e.to_string().contains(why), "{e}");
    }
    s.execute(Command::Engine(EngineSettings { wastegate_shut: Some(false), map_open: Some(false), ..Default::default() })).unwrap();
}
