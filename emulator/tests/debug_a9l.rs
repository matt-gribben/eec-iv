//! DBG1 proofs on A9L (`docs/plans/analysis-workbench.md`, phase DBG1), through the session's
//! debug commands (`src/debug.rs`, `src/session/debugging.rs`).
//!
//! - A write watchpoint on Saftot (RAM 0x29A) stops at 0x2AC8, `stw R54,[R74+1c]`, the one
//!   instruction the research names as its writer (`research/05-hardware-io/engine-sim-a9l.md`
//!   §5.5) and the only writer the program database finds; `last_writer` agrees.
//! - A conditional breakpoint stops only where its condition holds.
//! - Step over a call with inline arguments lands after the arguments; step out lands on the
//!   return address the call stack shows.
//! - The debugger does not change the machine: a run with a watchpoint that never fires and a
//!   breakpoint whose condition never holds leaves the same RAM as a run without them.
mod common;

use eec_emu::addr::Addr;
use eec_emu::debug::WatchOn;
use eec_emu::engine::EngineMode;
use eec_emu::identity;
use eec_emu::program::{addr_of, loc_of, Program, XrefKind};
use eec_emu::session::{Command, EngineSettings, PlantKind, RunLength, Session, Value};
use eec_emu::Bus;

/// An address field of a response (`0x2AC8`, or `8:0xE98F` on a banked image).
fn at(v: &Value, key: &str) -> Addr {
    let s = v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("no {key} in {v:?}"));
    Addr::parse_loose(s).unwrap()
}

fn hex(v: &Value, key: &str) -> u16 {
    at(v, key).addr
}

/// A9L with the engine cranked and run for `seconds` (Saftot is computed once it runs).
fn running(seconds: f64) -> Option<Session> {
    let rom = common::a9l_image()?;
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let e = EngineSettings { mode: Some(EngineMode::Crank), temperature: Some(85.0), ..EngineSettings::default() };
    s.execute(Command::Engine(e)).unwrap();
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap();
    Some(s)
}

fn program() -> Program {
    let rom = common::a9l_image().unwrap();
    let mut bus = Bus::new();
    bus.load_rom(&rom).unwrap();
    let map = identity::code_map(&bus);
    Program::build(&bus, &map)
}

fn run(s: &mut Session, seconds: f64) -> Value {
    s.execute(Command::Run(RunLength::Seconds(seconds))).unwrap()
}

fn watch(addr: u16, len: u16, on: WatchOn) -> Command {
    Command::Watch { addr: Addr::plain(addr), len, on, condition: None }
}

fn brk(addr: u16, condition: &str) -> Command {
    Command::Break { addr: Addr::plain(addr), condition: Some(condition.into()), log: None, temporary: false, ignore: 0 }
}

fn eval(s: &mut Session, expr: &str) -> f64 {
    s.execute(Command::Eval { expr: expr.into() }).unwrap().get("value").and_then(Value::as_f64).unwrap_or_else(|| panic!("{expr}"))
}

fn stop_kind(r: &Value) -> Option<&str> {
    r.get("stop").and_then(|v| v.get("kind")).and_then(Value::as_str)
}

#[test]
fn a_saftot_watchpoint_stops_at_its_one_writer() {
    let Some(mut s) = running(3.0) else { return };
    // The program database finds one writer of 0x29A (through R74 = 0x027E, + 0x1C).
    let p = program();
    let writers: Vec<(u16, u8)> = p.xrefs_to(loc_of(None, 0x29A), 2).iter().filter(|x| x.kind == XrefKind::Write).map(|x| (addr_of(x.from), x.size)).collect();
    assert_eq!(writers, vec![(0x2AC8, 2)]);

    s.execute(watch(0x29A, 2, WatchOn::Write)).unwrap();
    for _ in 0..20 {
        let r = run(&mut s, 1.0);
        let stop = r.get("stop").unwrap_or_else(|| panic!("no stop in a second of running: {r:?}"));
        assert_eq!(stop.get("kind").and_then(Value::as_str), Some("watchpoint"));
        assert_eq!(hex(stop, "by"), 0x2AC8, "{stop:?}");
        assert_eq!(hex(&r, "pc"), 0x2ACC, "the run rests after the store");
    }
    let lw = s.execute(Command::LastWriter { addr: 0x29A, len: 2 }).unwrap();
    let Some(Value::List(w)) = lw.get("writes") else { panic!("{lw:?}") };
    assert_eq!(w.len(), 2);
    for x in w {
        assert_eq!(hex(x, "pc"), 0x2AC8);
        let ins = x.get("instruction").and_then(Value::as_str).unwrap();
        assert!(ins.starts_with("stw") && ins.ends_with("R54,[R74+1c]"), "{ins}");
    }
    // The value the store wrote is Saftot, in the ledger's units.
    let deg = eval(&mut s, "ram.saftot");
    let raw = eval(&mut s, "sword[0x29A]");
    assert_eq!(deg, raw * 0.25);
}

#[test]
fn a_conditional_breakpoint_stops_only_where_it_holds() {
    let Some(mut s) = running(3.0) else { return };
    // At 0x2AC8 R54 holds the new Saftot (degrees x 4).
    s.execute(brk(0x2AC8, "R54 >= 62")).unwrap();
    let mut stops = 0;
    for _ in 0..5 {
        let r = run(&mut s, 2.0);
        if r.get("stop").is_none() {
            continue;
        }
        stops += 1;
        assert_eq!(stop_kind(&r), Some("breakpoint"), "{r:?}");
        assert_eq!(hex(&r, "pc"), 0x2AC8);
        let v = eval(&mut s, "R54");
        assert!(v >= 62.0, "R54 = {v}");
    }
    assert!(stops > 0, "the condition never held (Saftot stayed under 15.5 degrees)");
    // A condition naming something the ledger lacks is refused when set.
    let e = s.execute(brk(0x2AC8, "ram.nothing > 1")).unwrap_err();
    assert!(e.contains("no RAM entry"), "{e}");
}

#[test]
fn step_over_a_call_with_inline_arguments_lands_after_them() {
    let Some(mut s) = running(2.0) else { return };
    let p = program();
    let mut stepped = 0;
    for c in p.calls.iter().filter(|c| c.args > 0 && !c.abandons && c.reached) {
        let site = addr_of(c.site);
        let r = s.execute(Command::RunTo { addr: Addr::plain(site), max_seconds: Some(0.5) }).unwrap();
        if hex(&r, "pc") != site {
            continue; // not reached in half a second
        }
        assert_eq!(stop_kind(&r), Some("reached"), "{r:?}");
        let r = s.execute(Command::StepOver { max_seconds: Some(1.0) }).unwrap();
        assert_eq!(stop_kind(&r), Some("returned"), "step over {site:04x}: {r:?}");
        assert_eq!(hex(&r, "pc"), addr_of(c.return_to()), "step over {site:04x} ({} argument bytes)", c.args);
        stepped += 1;
        if stepped == 5 {
            break;
        }
    }
    assert!(stepped >= 3, "only {stepped} inline-argument calls were reached");
}

#[test]
fn step_out_returns_to_the_frame_the_stack_shows() {
    let Some(mut s) = running(3.0) else { return };
    s.execute(watch(0x29A, 2, WatchOn::Write)).unwrap();
    let r = run(&mut s, 1.0);
    assert_eq!(stop_kind(&r), Some("watchpoint"), "{r:?}");
    let st = s.execute(Command::Stack).unwrap();
    let Some(Value::List(frames)) = st.get("frames") else { panic!("{st:?}") };
    let ret = hex(&frames[0], "ret");
    s.execute(Command::Unwatch { addr: None }).unwrap();
    let r = s.execute(Command::StepOut { max_seconds: None }).unwrap();
    assert_eq!(stop_kind(&r), Some("returned"), "{r:?}");
    assert_eq!(hex(&r, "pc"), ret);
}

#[test]
fn the_debugger_does_not_change_the_machine() {
    let (Some(mut a), Some(mut b)) = (running(1.0), running(1.0)) else { return };
    // A watchpoint on bytes nothing writes, and a breakpoint whose condition never holds.
    b.execute(watch(0x1F80, 4, WatchOn::Change)).unwrap();
    b.execute(brk(0x2AC8, "R54 > 100000")).unwrap();
    let ra = run(&mut a, 2.0);
    let rb = run(&mut b, 2.0);
    assert!(rb.get("stop").is_none(), "{rb:?}");
    assert_eq!(ra.get("instructions"), rb.get("instructions"));
    let (ca, cb) = (a.cpu().unwrap(), b.cpu().unwrap());
    assert_eq!(ca.bus.mem[..0x2000], cb.bus.mem[..0x2000]);
    assert_eq!((ca.pc, ca.states), (cb.pc, cb.states));
}
