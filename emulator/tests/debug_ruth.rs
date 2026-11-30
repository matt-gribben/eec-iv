//! DBG1 on an 8065 image (`docs/plans/analysis-workbench.md`, phase DBG1): the debugger's
//! locations are banked, through the session's commands (`src/debug.rs`,
//! `src/session/debugging.rs`). RUTH runs on its engine plant at a warm idle, and on the dyno
//! (rollers turning, the engine held at 3500 rpm, wide-open throttle) where a check needs it.
//!
//! - A breakpoint at 8:E98F (task 54 of the background table at 1:84B2, `program_ruth.rs`) stops
//!   there with fetch bank 8; the same address in bank 0 is another location.
//! - A write watchpoint on the runner state 0x15C0 stops after 8:ECDF, its one writer in the
//!   program database and in the B5 trace (`program_ruth.rs`,
//!   `research/05-hardware-io/ataff-definition/b5-why-ruth-runs-as-it-does-on-bob.md` §1). That
//!   store runs at speed and load on the dyno, not at idle.
//! - Step over a `rombank 0; call` with inline arguments lands after them, where the program
//!   database says the call returns: 8:EC32 `rombank 0; call 43cb` (5 bytes) with 7 argument
//!   bytes returns to 8:EC3E, and the other prefixed calls reached at idle do the same. The
//!   `rombank 0; call 8525` sites (8:EFC9, 8:EFDE) take 3 argument bytes (0x0942 or 0x0944 and a
//!   byte, read from the image: the `sjmp` after them is the block's next instruction). They
//!   cannot run on RUTH as calibrated (the second runner monitor is not fitted; the first needs
//!   A/D bits the emulator reads as 0), so only the database's count is checked there; the step
//!   over a `rombank 0; call 8525` is proved at run time at the cam-sensor fault site 8:7156 in
//!   `tests/debug_ruth_8525.rs` (research/05-hardware-io/ataff-definition/dbg-8525-trace.md).
//! - The call stack names banked frames.
mod common;

use eec_emu::addr::Addr;
use eec_emu::debug::WatchOn;
use eec_emu::identity;
use eec_emu::program::{addr_of, bank_of, loc_of, Loc, Program};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};

fn at(v: &Value, key: &str) -> Addr {
    let s = v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("no {key} in {v:?}"));
    Addr::parse_loose(s).unwrap()
}

fn addr(l: Loc) -> Addr {
    Addr::banked(bank_of(l), addr_of(l))
}

fn stop_kind(r: &Value) -> Option<&str> {
    r.get("stop").and_then(|v| v.get("kind")).and_then(Value::as_str)
}

/// RUTH on its engine plant after `routine` (the run's conditions).
fn ruth(routine: &str) -> Option<Session> {
    let rom = common::required("ATAFF/roms/RUTH.bin")?;
    let mut s = common::session();
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let r = s.execute(Command::Routine { source: RoutineSource::Text(routine.into()), max_seconds: Some(60.0) }).unwrap();
    assert_eq!(r.get("status").and_then(Value::as_str), Some("finished"), "{r:?}");
    Some(s)
}

/// A warm engine idling for ten seconds after its start.
const IDLE: &str = "ambient 20\nwarmup 1\nengine-temp 88\nstart\nwait 10\n";
/// The dyno: rollers turning, the engine held at 3500 rpm, the throttle wide open.
const DYNO_WOT: &str = "ambient 20\nwarmup 1\nengine-temp 88\nhold 3500\nrollers 60\nstart\nwait 3\nthrottle 100\nwait 5\n";

fn program() -> Program {
    let rom = common::required("ATAFF/roms/RUTH.bin").unwrap();
    let cpu = eec_emu::machine_with_rom(&rom).unwrap();
    let map = identity::code_map(&cpu.bus);
    Program::build(&cpu.bus, &map)
}

fn brk(a: Addr) -> Command {
    Command::Break { addr: a, condition: None, log: None, temporary: false, ignore: 0 }
}

#[test]
fn a_banked_breakpoint_stops_in_its_bank() {
    let Some(mut s) = ruth(IDLE) else { return };
    s.execute(brk(Addr::banked(8, 0xE98F))).unwrap();
    let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    assert_eq!(stop_kind(&r), Some("breakpoint"), "{r:?}");
    assert_eq!(at(r.get("stop").unwrap(), "addr"), Addr::banked(8, 0xE98F));
    assert_eq!(at(&r, "pc"), Addr::banked(8, 0xE98F));
    let cpu = s.cpu().unwrap();
    assert_eq!((cpu.fetch_bank(), cpu.pc), (8, 0xE98F));
    // The resume rule: a step from the breakpoint executes the instruction.
    let r = s.execute(Command::Step { count: 1 }).unwrap();
    assert!(r.get("stop").is_none(), "{r:?}");
    assert_ne!(at(&r, "pc"), Addr::banked(8, 0xE98F), "{r:?}");
    // The same address in bank 0 is another location: no stop there in a second of idle.
    s.execute(Command::Unbreak { addr: None }).unwrap();
    s.execute(brk(Addr::banked(0, 0xE98F))).unwrap();
    let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    assert!(r.get("stop").is_none(), "{r:?}");
}

#[test]
fn a_watchpoint_on_the_runner_state_stops_after_its_writer() {
    let p = program();
    let writers: Vec<Addr> = p.xrefs_to(loc_of(None, 0x15C0), 1).iter().filter(|x| x.kind == eec_emu::program::XrefKind::Write).map(|x| addr(x.from)).collect();
    assert_eq!(writers, vec![Addr::banked(8, 0xECDF)]);
    let Some(mut s) = ruth(DYNO_WOT) else { return };
    s.execute(Command::Watch { addr: Addr::plain(0x15C0), len: 1, on: WatchOn::Write, condition: None }).unwrap();
    for _ in 0..3 {
        let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
        let stop = r.get("stop").unwrap_or_else(|| panic!("no stop in a second on the dyno: {r:?}"));
        assert_eq!(stop.get("kind").and_then(Value::as_str), Some("watchpoint"), "{r:?}");
        assert_eq!(at(stop, "by"), Addr::banked(8, 0xECDF), "{stop:?}");
        assert_eq!(at(stop, "addr"), Addr::plain(0x15C0));
        assert_eq!(at(&r, "pc"), Addr::banked(8, 0xECE3), "the run rests after the store");
    }
    let lw = s.execute(Command::LastWriter { addr: 0x15C0, len: 1 }).unwrap();
    let Some(Value::List(w)) = lw.get("writes") else { panic!("{lw:?}") };
    assert_eq!(at(&w[0], "pc"), Addr::banked(8, 0xECDF), "{lw:?}");
}

#[test]
fn step_over_a_banked_call_lands_after_its_arguments() {
    let p = program();
    // The `rombank 0; call 8525` sites: five bytes of instruction, three of arguments.
    for site in [0xEFC9u16, 0xEFDE] {
        let c = p.calls.iter().find(|c| c.site == loc_of(Some(8), site)).expect("the call");
        assert_eq!((c.target, c.len, c.args, c.return_to()), (loc_of(Some(0), 0x8525), 5, 3, loc_of(Some(8), site + 8)), "8:{site:04X}");
    }
    let c = p.calls.iter().find(|c| c.site == loc_of(Some(8), 0xEC32)).expect("the call at 8:EC32");
    assert_eq!((c.target, c.len, c.args, c.return_to()), (loc_of(Some(0), 0x43CB), 5, 7, loc_of(Some(8), 0xEC3E)));

    let Some(mut s) = ruth(IDLE) else { return };
    let mut stepped = vec![];
    // 8:EC32 first, then other prefixed calls with arguments, into another bank.
    let first = std::iter::once(c);
    let others = p.calls.iter().filter(|c| c.len == 5 && c.args > 0 && !c.abandons && c.reached && bank_of(c.site) != bank_of(c.target));
    for c in first.chain(others) {
        let r = s.execute(Command::RunTo { addr: addr(c.site), max_seconds: Some(0.5) }).unwrap();
        if at(&r, "pc") != addr(c.site) {
            continue; // not reached in half a second
        }
        assert_eq!(stop_kind(&r), Some("reached"), "{r:?}");
        let r = s.execute(Command::StepOver { max_seconds: Some(1.0) }).unwrap();
        assert_eq!(stop_kind(&r), Some("returned"), "step over {}: {r:?}", addr(c.site));
        assert_eq!(at(&r, "pc"), addr(c.return_to()), "step over {} ({} argument bytes)", addr(c.site), c.args);
        stepped.push(addr(c.site));
        if stepped.len() == 5 {
            break;
        }
    }
    assert_eq!(stepped.first(), Some(&Addr::banked(8, 0xEC32)), "{stepped:?}");
    assert!(stepped.len() >= 3, "only {stepped:?} were reached");
}

#[test]
fn the_call_stack_shows_banked_frames() {
    let Some(mut s) = ruth(IDLE) else { return };
    // Inside task 54, one call down.
    s.execute(brk(Addr::banked(8, 0xE98F))).unwrap();
    let r = s.execute(Command::Run(RunLength::Seconds(1.0))).unwrap();
    assert_eq!(stop_kind(&r), Some("breakpoint"), "{r:?}");
    let st = s.execute(Command::Stack).unwrap();
    assert_eq!(at(&st, "pc"), Addr::banked(8, 0xE98F), "{st:?}");
    let Some(Value::List(fs)) = st.get("functions") else { panic!("{st:?}") };
    assert!(fs.iter().any(|f| f.as_str() == Some("8:0xE98F")), "{st:?}");
    let Some(Value::List(frames)) = st.get("frames") else { panic!("{st:?}") };
    assert!(!frames.is_empty(), "{st:?}");
    for f in frames {
        assert!(at(f, "ret").bank.is_some(), "{f:?}");
    }
    // The task returns to the background dispatcher (8:24F8 `push [R34]`, then `ret`): the
    // innermost frame's return address is the one step out reaches.
    let ret = at(&frames[0], "ret");
    s.execute(Command::Unbreak { addr: None }).unwrap();
    let r = s.execute(Command::StepOut { max_seconds: Some(1.0) }).unwrap();
    assert_eq!(stop_kind(&r), Some("returned"), "{r:?}");
    assert_eq!(at(&r, "pc"), ret, "{st:?}");
}
