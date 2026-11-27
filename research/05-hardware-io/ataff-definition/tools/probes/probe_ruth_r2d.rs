//! Probe for r2-transmission.md (research/05-hardware-io/ataff-definition/tools/probes): RUTH on
//! the engine plant through the R1 segments of `tests/ruth.rs`, with every executed instruction's
//! bank:pc recorded. Not part of the test suite: copy this file to
//! `emulator/tests/probe_ruth_r2d.rs` and run
//! `PROBE_OUT=<dir> cargo test --test probe_ruth_r2d -- --nocapture`.
//! Writes `<dir>/cover.txt` (one `bank:pc count` per line), `<dir>/lookups.txt` (the cursor's
//! tables and functions) and prints the RAM bytes and words named in PROBE_PEEK
//! (`b:102d,w:1290,...`, RAM addresses) after each segment. PROBE_WATCH (`12cb,1487,...`): RAM
//! bytes whose writers (the instruction after which the byte had changed) are printed.
//! PROBE_RANGE (): RAM bytes whose least and greatest value per segment are printed,
//! sampled at the end of each task-81 pass (8:919F). PROBE_EXTRA: one more routine text
//! (';' for a new line) run after the R1 segments. Read-only: nothing is poked or held.
mod common;

use eec_emu::routine::{self, routine_poll_states, RoutineClock, RoutineRun};
use eec_emu::runtime::{RunLimit, StepHook};
use eec_emu::session::{Command, PlantKind, Session};
use std::collections::BTreeMap;
use std::io::Write;

/// The executed addresses, and for each watched RAM byte the instructions after which it had
/// changed (its writers), with the values written.
#[derive(Default)]
struct Cover {
    seen: BTreeMap<(u8, u16), u64>,
    watch: Vec<(u16, u8)>,
    last: (u8, u16),
    writers: BTreeMap<(u16, u8, u16), (u64, std::collections::BTreeSet<u8>)>,
    /// (address, least, greatest) of each byte in PROBE_RANGE, sampled once per task-81 pass.
    range: Vec<(u16, u8, u8)>,
}

impl StepHook for Cover {
    #[inline]
    fn exec(&mut self, cpu: &eec_emu::cpu::Cpu) {
        for (a, old) in self.watch.iter_mut() {
            let v = cpu.bus.peek8(*a);
            if v != *old {
                let w = self.writers.entry((*a, self.last.0, self.last.1)).or_default();
                w.0 += 1;
                w.1.insert(v);
                *old = v;
            }
        }
        self.last = (cpu.fetch_bank(), cpu.pc);
        if self.last == (8, 0x919F) {
            for (a, lo, hi) in self.range.iter_mut() {
                let v = cpu.bus.peek8(*a);
                *lo = (*lo).min(v);
                *hi = (*hi).max(v);
            }
        }
        *self.seen.entry(self.last).or_insert(0) += 1;
    }
}

fn run(s: &mut Session, text: &str, max_s: f64, hook: &mut Cover) -> bool {
    let mut run = RoutineRun::new(routine::parse(text).unwrap());
    let sps = s.cpu().unwrap().states_per_second();
    let mut clock = RoutineClock::new(sps);
    let end = s.now_s() + max_s;
    s.poll_routine(&mut run, &mut clock);
    while run.is_running() && s.now_s() < end {
        let now = s.cpu().unwrap().bus.periph.states;
        let at = s.cpu().unwrap().states + clock.slice(now, routine_poll_states(sps));
        s.advance_with(RunLimit { end: Some(at), ..RunLimit::default() }, hook);
        s.poll_routine(&mut run, &mut clock);
    }
    !run.is_running()
}

fn peek(s: &Session, what: &str) -> String {
    let bus = &s.cpu().unwrap().bus;
    what.split(',')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let (k, a) = w.split_once(':').unwrap();
            let a = u16::from_str_radix(a, 16).unwrap();
            if k == "w" {
                format!("{a:04X}={:04X}", bus.peek16(a))
            } else {
                format!("{a:04X}={:02X}", bus.peek8(a))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn cover() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let out = std::env::var("PROBE_OUT").expect("PROBE_OUT");
    let peeks = std::env::var("PROBE_PEEK").unwrap_or_default();
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let mut segments: Vec<(String, f64)> = [
        ("ambient -7\nengine-temp -7\nwarmup 10\nstart\nwait 120\nwarmup 1\n", 200.0),
        ("wait 20\n", 40.0),
        ("hold 1500\nthrottle 10\nwait 5\nhold 2500\nthrottle 30\nwait 5\nhold 3500\nthrottle 60\nwait 5\nhold 4500\nthrottle 100\nwait 5\nhold 5500\nwait 5\nhold 6500\nwait 3\nthrottle 0\nwait 3\nhold 2000\nwait 3\nhold off\nwait 10\n", 120.0),
        ("throttle 100\nwait 6\nthrottle 0\nwait 10\n", 40.0),
        ("gear 1\nthrottle 30 over 1\nwait 4\ngear 2\nwait 4\ngear 3\nwait 4\ngear 4\nthrottle 60\nwait 6\nthrottle 0\nwait 6\ngear N\nbrake 60\nwait until mph < 1 timeout 30\nbrake 0\nwait 10\n", 120.0),
    ]
    .into_iter()
    .map(|(t, m)| (t.to_string(), m))
    .collect();
    if let Ok(extra) = std::env::var("PROBE_EXTRA") {
        segments.push((extra.replace(';', "\n") + "\n", 300.0));
    }
    let mut hook = Cover::default();
    if let Ok(w) = std::env::var("PROBE_WATCH") {
        hook.watch = w.split(',').map(|a| (u16::from_str_radix(a, 16).unwrap(), 0)).collect();
    }
    if let Ok(w) = std::env::var("PROBE_RANGE") {
        hook.range = w.split(',').map(|a| (u16::from_str_radix(a, 16).unwrap(), 255, 0)).collect();
    }
    for (i, (text, max)) in segments.iter().enumerate() {
        let done = run(&mut s, text, *max, &mut hook);
        eprintln!("segment {i}: finished {done}, t {:.1} s, {} addresses; {}", s.now_s(), hook.seen.len(), peek(&s, &peeks));
        for (a, lo, hi) in hook.range.iter_mut() {
            eprintln!("  range {a:04X}: {lo:02X}..{hi:02X}");
            (*lo, *hi) = (255, 0);
        }
    }
    let mut f = std::fs::File::create(format!("{out}/cover.txt")).unwrap();
    for ((b, pc), n) in &hook.seen {
        writeln!(f, "{b:x}:{pc:04x} {n}").unwrap();
    }
    for ((a, b, pc), (n, vals)) in &hook.writers {
        eprintln!("write {a:04X} after {b:x}:{pc:04x}: {n} times, values {vals:02X?}");
    }
    let cur = s.cursor().unwrap();
    let mut f = std::fs::File::create(format!("{out}/lookups.txt")).unwrap();
    for (a, h) in cur.tables() {
        writeln!(f, "table {a:04x} cols {} max_row {} callers {:04x?}", h.ncols, h.max_row, cur.callers(a)).unwrap();
    }
    for (a, h) in cur.functions() {
        writeln!(f, "function {a:04x} word {} callers {:04x?}", h.word, cur.callers(a)).unwrap();
    }
}
