//! Probe for the RUTH R2 notes (research/05-hardware-io/ataff-definition/r2-*.md): RUTH on its
//! engine plant, driven by routine text, with every instruction watched. Not part of the test
//! suite: copy this file to `emulator/tests/probe_ruth_r2.rs` and run
//! `cargo test --release --test probe_ruth_r2 -- --nocapture`. It changes nothing in the module:
//! it reads the program counter, the lookup routines' registers and RAM.
//!
//! Environment:
//! - PROBE_ROUTINES: routine segments, ';' for a new line and '|' between segments (default: the
//!   five segments of `ruth_lookups_over_its_range_match_their_declarations`).
//! - PROBE_WATCH: RAM to sample at every routine poll (20 ms), comma separated hex addresses, a
//!   'w' suffix for a word; the minimum, maximum and last value are printed per segment.
//! - PROBE_SERIES: seconds between printed rows of the watched RAM (0 = none).
//! - PROBE_OUT: a directory for `coverage.txt` (every executed bank:pc), `functions.tsv` and
//!   `tables.tsv` (per lookup: count, input range, callers' return addresses).
mod common;

use eec_emu::routine::{self, RoutineClock, RoutineRun};
use eec_emu::runtime::{RunLimit, StepHook};
use eec_emu::session::{Command, PlantKind, Session};
use eec_emu::tables::Hooks;
use eec_emu::Cpu;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

#[derive(Default)]
struct Stat {
    count: u64,
    lo: i64,
    hi: i64,
    lo2: i64,
    hi2: i64,
    callers: BTreeSet<u16>,
}

impl Stat {
    fn add(&mut self, a: i64, b: i64, ret: u16) {
        if self.count == 0 {
            (self.lo, self.hi, self.lo2, self.hi2) = (a, a, b, b);
        }
        self.count += 1;
        self.lo = self.lo.min(a);
        self.hi = self.hi.max(a);
        self.lo2 = self.lo2.min(b);
        self.hi2 = self.hi2.max(b);
        if self.callers.len() < 16 {
            self.callers.insert(ret);
        }
    }
}

struct Watch {
    hooks: Hooks,
    /// One bit per (bank slot, pc).
    seen: Vec<u8>,
    funcs: BTreeMap<u16, Stat>,
    tables: BTreeMap<u16, Stat>,
    known: BTreeSet<u16>,
    last_pc: u16,
}

fn slot(bank: u8) -> usize {
    match bank {
        0 => 0,
        1 => 1,
        8 => 2,
        _ => 3,
    }
}

impl StepHook for Watch {
    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        let (pc, bank) = (cpu.pc, cpu.fetch_bank());
        let i = slot(bank) * 0x10000 + pc as usize;
        self.seen[i >> 3] |= 1 << (i & 7);
        let b = &cpu.bus;
        if let Some(h) = self.hooks.table {
            if pc == h.pc && bank == h.bank {
                let pos = |int: u8| b.peek8(int as u16) as i64 * 256 + b.peek8(int.wrapping_sub(1) as u16) as i64;
                self.tables.entry(b.peek16(h.base as u16)).or_default().add(pos(h.row), pos(h.col), b.peek16(cpu.sp()));
            }
        }
        for h in [self.hooks.byte_fn, self.hooks.word_fn].into_iter().flatten() {
            if pc == h.entry && self.last_pc != h.loop_back && bank == h.bank {
                let ptr = b.peek16(h.ptr as u16);
                // An interrupt returning into a search re-enters with an advanced pointer: only
                // declared function starts count.
                if self.known.contains(&ptr) {
                    let x = if h.word { b.peek16(h.input as u16) as i64 } else { b.peek8(h.input as u16) as i64 };
                    self.funcs.entry(ptr).or_default().add(x, x, b.peek16(cpu.sp()));
                }
            }
        }
        self.last_pc = pc;
    }
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.into())
}

const R1: &str = "ambient -7;engine-temp -7;warmup 10;start;wait 120;warmup 1|wait 20|hold 1500;throttle 10;wait 5;hold 2500;throttle 30;wait 5;hold 3500;throttle 60;wait 5;hold 4500;throttle 100;wait 5;hold 5500;wait 5;hold 6500;wait 3;throttle 0;wait 3;hold 2000;wait 3;hold off;wait 10|throttle 100;wait 6;throttle 0;wait 10|gear 1;throttle 30 over 1;wait 4;gear 2;wait 4;gear 3;wait 4;gear 4;throttle 60;wait 6;throttle 0;wait 6;gear N;brake 60;wait until mph < 1 timeout 30;brake 0;wait 10";

#[test]
fn probe() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let def = eec_emu::tables::definition_for(common::library(), &s.cpu().unwrap().bus).expect("RUTH's definition");
    let mut w = Watch { hooks: s.cursor().unwrap().hooks(), seen: vec![0; 4 * 0x10000 / 8], funcs: BTreeMap::new(), tables: BTreeMap::new(), known: def.functions.iter().map(|f| f.addr).collect(), last_pc: 0 };
    let watch: Vec<(u16, bool)> = env("PROBE_WATCH", "").split(',').filter(|x| !x.is_empty()).map(|x| (u16::from_str_radix(x.trim_end_matches('w'), 16).unwrap(), x.ends_with('w'))).collect();
    let series: f64 = env("PROBE_SERIES", "0").parse().unwrap();
    let read = |s: &Session, &(a, word): &(u16, bool)| -> u16 {
        let b = &s.cpu().unwrap().bus;
        if word { b.peek16(a) } else { b.peek8(a) as u16 }
    };
    for (n, seg) in env("PROBE_ROUTINES", R1).split('|').enumerate() {
        let text = seg.replace(';', "\n") + "\n";
        let mut run = RoutineRun::new(routine::parse(&text).unwrap());
        let sps = s.cpu().unwrap().states_per_second();
        let mut clock = RoutineClock::new(sps);
        s.poll_routine(&mut run, &mut clock);
        let end = s.now_s() + 400.0;
        let mut mm: Vec<(u16, u16, u16)> = watch
            .iter()
            .map(|x| {
                let v = read(&s, x);
                (v, v, v)
            })
            .collect();
        let mut next_row = s.now_s();
        while run.is_running() && s.now_s() < end {
            let now = s.cpu().unwrap().bus.periph.states;
            let at = s.cpu().unwrap().states + clock.slice(now, routine::routine_poll_states(sps));
            s.advance_with(RunLimit { end: Some(at), ..RunLimit::default() }, &mut w);
            s.poll_routine(&mut run, &mut clock);
            for (m, x) in mm.iter_mut().zip(&watch) {
                let v = read(&s, x);
                *m = (m.0.min(v), m.1.max(v), v);
            }
            if series > 0.0 && s.now_s() >= next_row {
                next_row += series;
                let mut row = format!("{:8.2}s", s.now_s());
                for x in &watch {
                    write!(row, " {:04X}={:04X}", x.0, read(&s, x)).unwrap();
                }
                eprintln!("{row}");
            }
        }
        eprintln!("segment {n} ({}) ended at {:.2} s, running {}", seg.chars().take(60).collect::<String>(), s.now_s(), run.is_running());
        for l in run.log.iter().filter(|l| !matches!(l.kind, routine::LogKind::Step)) {
            eprintln!("   {:8.3}s L{} {:?} {}", l.t, l.line, l.kind, l.text);
        }
        for (m, x) in mm.iter().zip(&watch) {
            eprintln!("   {:04X}{}: min {:04X} max {:04X} last {:04X}", x.0, if x.1 { "w" } else { "" }, m.0, m.1, m.2);
        }
    }
    let dir = env("PROBE_OUT", "");
    if dir.is_empty() {
        return;
    }
    let mut cov = String::new();
    for (k, bank) in [0u8, 1, 8, 9].into_iter().enumerate() {
        for pc in 0..0x10000usize {
            let i = k * 0x10000 + pc;
            if w.seen[i >> 3] >> (i & 7) & 1 == 1 {
                writeln!(cov, "{bank:X}:{pc:04X}").unwrap();
            }
        }
    }
    std::fs::write(format!("{dir}/coverage.txt"), cov).unwrap();
    let dump = |m: &BTreeMap<u16, Stat>| {
        let mut t = String::new();
        for (a, st) in m {
            let c: Vec<String> = st.callers.iter().map(|r| format!("{r:04X}")).collect();
            writeln!(t, "{a:04X}\t{}\t{}\t{}\t{}\t{}\t{}", st.count, st.lo, st.hi, st.lo2, st.hi2, c.join(",")).unwrap();
        }
        t
    };
    std::fs::write(format!("{dir}/functions.tsv"), dump(&w.funcs)).unwrap();
    std::fs::write(format!("{dir}/tables.tsv"), dump(&w.tables)).unwrap();
}
