//! DBG1 proofs on A9L (`docs/plans/analysis-workbench.md`, phase DBG1), through the session's
//! debug commands (`src/debug.rs`, `src/session.rs`).
//!
//! - A write watchpoint on Saftot (RAM 0x29A) stops at 0x2AC8, `stw R54,[R74+1c]`, the one
//!   instruction the research names as its writer (`research/05-hardware-io/engine-sim-a9l.md`
//!   §5.5) and the only writer the program database finds; `last_writer` agrees.
//! - A conditional breakpoint stops only where its condition holds.
//! - Step over a call with inline arguments lands after the arguments; step out lands on the
//!   return address the call stack shows.
//! - The debugger does not change the machine: a run with a watchpoint that never fires leaves
//!   the same RAM as a run without one.
mod common;

use eec_emu::identity;
use eec_emu::program::{Program, XrefKind};
use eec_emu::engine::EngineMode;
use eec_emu::session::{Command, EngineSettings, PlantKind, RunLength, Session, Value};
use eec_emu::debug::WatchOn;
use eec_emu::Bus;

fn hex(v: &Value, key: &str) -> u16 {
    let s = v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("no {key} in {v:?}"));
    u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap()
}

/// A9L with the engine started and run for `seconds` (Saftot is computed once it runs).
fn running(seconds: f64) -> Option<Session> {
    let rom = common::required("public/eec-iv/openeec-A9L/A9L.bin")?;
    let mut s = Session::new();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom }).unwrap();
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

#[test]
fn a_saftot_watchpoint_stops_at_its_one_writer() {
    let Some(mut s) = running(3.0) else { return };
    // The program database finds one writer of 0x29A (through R74 = 0x027E, + 0x1C).
    let p = program();
    let writers: Vec<(u16, u8)> = p.xrefs_to(0x29A, 2).iter().filter(|x| x.kind == XrefKind::Write).map(|x| (x.from, x.size)).collect();
    assert_eq!(writers, vec![(0x2AC8, 2)]);

    s.execute(Command::Watch { addr: 0x29A, len: 2, on: WatchOn::Write, condition: None }).unwrap();
    for _ in 0..20 {
        let r = run(&mut s, 1.0);
        let stop = r.get("stop").unwrap_or_else(|| panic!("no stop in a second of running: {r:?}"));
        assert_eq!(stop.get("kind").and_then(Value::as_str), Some("watchpoint"));
        assert_eq!(hex(stop, "by"), 0x2AC8, "{stop:?}");
        assert_eq!(hex(&r, "pc"), 0x2ACC, "the run rests after the store");
    }
    let lw = s.execute(Command::LastWriter { addr: 0x29A, len: 2 }).unwrap();
    let Some(Value::List(w)) = lw.get("writes") else { panic!("{lw:?}") };
    for x in w {
        assert_eq!(hex(x, "pc"), 0x2AC8);
        assert_eq!(x.get("instruction").and_then(Value::as_str), Some("stw   R54,[R74+1c]"));
    }
    // The value the store wrote is Saftot, in the ledger's units.
    let deg = s.execute(Command::Eval { expr: "ram.saftot".into() }).unwrap().get("value").and_then(Value::as_f64).unwrap();
    let raw = s.execute(Command::Eval { expr: "sword[0x29A]".into() }).unwrap().get("value").and_then(Value::as_f64).unwrap();
    assert_eq!(deg, raw * 0.25);
}

#[test]
fn a_conditional_breakpoint_stops_only_where_it_holds() {
    let Some(mut s) = running(3.0) else { return };
    // At 0x2AC8 R54 holds the new Saftot (degrees x 4).
    let r = s.execute(Command::Eval { expr: "R54".into() }).unwrap();
    assert!(r.get("value").is_some());
    s.execute(Command::Break { addr: 0x2AC8, condition: Some("R54 >= 62".into()), log: None, temporary: false, ignore: 0 }).unwrap();
    let mut stops = 0;
    for _ in 0..5 {
        let r = run(&mut s, 2.0);
        if r.get("stop").is_none() {
            continue;
        }
        stops += 1;
        assert_eq!(hex(&r, "pc"), 0x2AC8);
        let v = s.execute(Command::Eval { expr: "R54".into() }).unwrap().get("value").and_then(Value::as_f64).unwrap();
        assert!(v >= 62.0, "R54 = {v}");
    }
    assert!(stops > 0, "the condition never held (Saftot stayed under 15.5 degrees)");
    // A condition naming something the ledger lacks is refused when set.
    let e = s.execute(Command::Break { addr: 0x2AC8, condition: Some("ram.nothing > 1".into()), log: None, temporary: false, ignore: 0 }).unwrap_err();
    assert!(e.contains("no RAM entry"), "{e}");
}

#[test]
fn step_over_a_call_with_inline_arguments_lands_after_them() {
    let Some(mut s) = running(2.0) else { return };
    let p = program();
    let mut stepped = 0;
    for c in p.calls.iter().filter(|c| c.args > 0 && !c.abandons && c.reached) {
        let r = s.execute(Command::RunTo { addr: c.site, max_seconds: Some(0.5) }).unwrap();
        if hex(&r, "pc") != c.site {
            continue; // not reached in half a second
        }
        let r = s.execute(Command::StepOver { max_seconds: Some(1.0) }).unwrap();
        let stop = r.get("stop").and_then(|v| v.get("kind")).and_then(Value::as_str);
        // A breakpoint-free step over can still stop on an interrupt-free return only.
        assert_eq!(stop, Some("returned"), "step over {:04x}: {r:?}", c.site);
        assert_eq!(hex(&r, "pc"), c.return_to(), "step over {:04x} ({} argument bytes)", c.site, c.args);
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
    s.execute(Command::Watch { addr: 0x29A, len: 2, on: WatchOn::Write, condition: None }).unwrap();
    run(&mut s, 1.0);
    let st = s.execute(Command::Stack).unwrap();
    let Some(Value::List(frames)) = st.get("frames") else { panic!("{st:?}") };
    let ret = hex(&frames[0], "ret");
    s.execute(Command::Unwatch { addr: None }).unwrap();
    let r = s.execute(Command::StepOut { max_seconds: None }).unwrap();
    assert_eq!(r.get("stop").and_then(|v| v.get("kind")).and_then(Value::as_str), Some("returned"));
    assert_eq!(hex(&r, "pc"), ret);
}

#[test]
fn the_debugger_does_not_change_the_machine() {
    let (Some(mut a), Some(mut b)) = (running(1.0), running(1.0)) else { return };
    // A watchpoint on a byte nothing writes, and a breakpoint whose condition never holds.
    b.execute(Command::Watch { addr: 0x1F80, len: 4, on: WatchOn::Change, condition: None }).unwrap();
    b.execute(Command::Break { addr: 0x2AC8, condition: Some("R54 > 100000".into()), log: None, temporary: false, ignore: 0 }).unwrap();
    let ra = run(&mut a, 2.0);
    let rb = run(&mut b, 2.0);
    assert!(rb.get("stop").is_none(), "{rb:?}");
    assert_eq!(ra.get("instructions"), rb.get("instructions"));
    let (ca, cb) = (a.cpu().unwrap(), b.cpu().unwrap());
    assert_eq!(ca.bus.mem[..0x2000], cb.bus.mem[..0x2000]);
    assert_eq!((ca.pc, ca.states), (cb.pc, cb.states));
}
