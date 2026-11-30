//! A step over RUTH's `rombank 0; call 8525` proved at run time (`docs/plans/analysis-workbench.md`
//! DBG1; the trace is `research/05-hardware-io/ataff-definition/dbg-8525-trace.md`).
//!
//! 0:8525 is RUTH's two-trip fault-record helper: inline record word and class byte, three
//! argument bytes after the five-byte `rombank 0; call` (`r3-obd-selftest.md` §6.1). The two sites
//! in the runner monitor (8:EFC9 P1516, 8:EFDE P1517) cannot run as RUTH is calibrated (the note,
//! §2), so the proof uses the cam sensor monitor's site, 8:7156 (record 0x0918, P0340), which a
//! real fault reaches: the cam sensor unplugged at a warm idle. Its error count at 0x1603 rises
//! each pass while the cam signal is missing and the call runs once it passes 1:6747 = 50.
//!
//! - With the sensor connected the breakpoint at 8:7156 does not fire.
//! - With it unplugged the run stops there (fetch bank 8), the count past 50, the record clear.
//! - Step over lands at 8:715E, after the three argument bytes, where the program database says
//!   the call returns; and 0:8525 ran: record 0x0918 is pending (state 1), failed in this key
//!   cycle (bit 6) and reported this pass (bit 7).
mod common;

use eec_emu::addr::Addr;
use eec_emu::identity;
use eec_emu::program::{loc_of, Program};
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};

const SITE: u16 = 0x7156;
const RECORD: u16 = 0x0918;
const COUNT: u16 = 0x1603;

fn ruth() -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n".into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    Some(s)
}

fn byte(s: &Session, a: u16) -> u8 {
    s.cpu().unwrap().bus.peek8(a)
}

fn pc(r: &Value) -> Addr {
    Addr::parse_loose(r.get("pc").and_then(Value::as_str).unwrap_or_else(|| panic!("no pc: {r:?}"))).unwrap()
}

fn stop_kind(r: &Value) -> Option<&str> {
    r.get("stop").and_then(|v| v.get("kind")).and_then(Value::as_str)
}

#[test]
fn the_database_says_where_the_call_returns() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let cpu = eec_emu::machine_with_rom(&rom).unwrap();
    let p = Program::build(&cpu.bus, &identity::code_map(&cpu.bus));
    let c = p.call_at(loc_of(Some(8), SITE)).expect("8:7156 is a call site");
    assert_eq!((c.target, c.len, c.args, c.return_to()), (loc_of(Some(0), 0x8525), 5, 3, loc_of(Some(8), 0x715E)));
}

#[test]
fn step_over_the_cam_fault_call_lands_after_its_arguments() {
    let Some(mut s) = ruth() else { return };
    let site = Addr::banked(8, SITE);
    s.execute(Command::Break { addr: site, condition: None, log: None, temporary: false, ignore: 0 }).unwrap();
    // The sensor connected: the monitor passes and the call does not run.
    let r = s.execute(Command::Run(RunLength::Seconds(3.0))).unwrap();
    assert_eq!(stop_kind(&r), None, "{r:?}");
    assert_eq!(byte(&s, RECORD) & 0xCF, 0, "record 0x0918 clear while the cam signal is there");
    // The sensor unplugged (a wiring fault): the count rises past 50 and the call runs.
    s.execute(Command::Engine(EngineSettings { cam_open: Some(true), ..EngineSettings::default() })).unwrap();
    let r = s.execute(Command::Run(RunLength::Seconds(10.0))).unwrap();
    assert_eq!(stop_kind(&r), Some("breakpoint"), "{r:?}");
    assert_eq!(pc(&r), site, "stops at the call, in bank 8");
    assert!(byte(&s, COUNT) > 50, "the error count at the call: {}", byte(&s, COUNT));
    assert_eq!(byte(&s, RECORD) & 0xCF, 0, "the record is still clear before the call");
    let r = s.execute(Command::StepOver { max_seconds: None }).unwrap();
    assert_eq!(pc(&r), Addr::banked(8, 0x715E), "after the five instruction and three argument bytes: {r:?}");
    let rec = byte(&s, RECORD);
    assert_eq!((rec & 0x0F, rec & 0x40 != 0, rec & 0x80 != 0), (1, true, true), "0:8525 set record 0x0918: {rec:#04x}");
    // The engine keeps running without its cam signal.
    s.execute(Command::Unbreak { addr: None }).unwrap();
    s.execute(Command::Run(RunLength::Seconds(2.0))).unwrap();
    let e = s.execute(Command::Engine(EngineSettings::default())).unwrap();
    assert!(e.get("rpm").and_then(Value::as_f64).unwrap_or(0.0) > 500.0, "{e:?}");
}
