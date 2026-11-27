//! Probe for the RUTH R3 closed-loop note (research/05-hardware-io/ataff-definition/r3-closed-loop.md;
//! grown from probe_r3a.rs): RUTH on its
//! engine plant, driven by routine text, with every instruction watched. Not part of the test
//! suite: copy this file to `emulator/tests/probe_r3a.rs` and run
//! `cargo test --release --test probe_r3a -- --nocapture`. It changes nothing in the module:
//! it reads the program counter, the lookup routines' registers and RAM.
//!
//! Environment:
//! - PROBE_ROUTINES: routine segments, ';' for a new line and '|' between segments (default: the
//!   five segments of `ruth_lookups_over_its_range_match_their_declarations`).
//! - PROBE_WATCH: RAM to sample at every routine poll (20 ms), comma separated hex addresses, a
//!   'w' suffix for a word; the minimum, maximum and last value are printed per segment.
//! - PROBE_SERIES: seconds between printed rows of the watched RAM (0 = none).
//! - PROBE_TRACE: RAM bytes whose changes are logged with the time and the bank:pc of the
//!   instruction that made them: hex addresses, each with an optional `:mask` (hex). A given
//!   (address, pc, old, new) is printed its first 3 times and then counted.
//! - PROBE_WRITERS: RAM bytes whose changes are only counted per bank:pc, with the first and last
//!   time (for values that move all the time).
//! - PROBE_CORPUS: a directory to read the ledgers and RUTH's image from in place of
//!   research/09-calibrations (a scratch copy holding ATAFF/ with proposed `[plant.inputs]`
//!   values: an experiment on the plant's input network, never on the module).
//! - PROBE_PLANT=1: each series row also shows the plant's rpm, coolant, throttle and lambda.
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
    last_bank: u8,
    /// Traced bytes: address, mask, last masked value.
    trace: Vec<(u16, u8, u8)>,
    /// (address, bank, pc, old, new) -> count.
    changes: BTreeMap<(u16, u8, u16, u8, u8), u64>,
    sps: f64,
    /// Counted bytes: address, last value; (address, bank, pc) -> count, first, last time.
    wr: Vec<(u16, u8)>,
    writers: BTreeMap<(u16, u8, u16), (u64, f64, f64)>,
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
        for i in 0..self.trace.len() {
            let (a, m, old) = self.trace[i];
            let v = b.peek8(a) & m;
            if v != old {
                self.trace[i].2 = v;
                let n = self.changes.entry((a, self.last_bank, self.last_pc, old, v)).or_default();
                *n += 1;
                if *n <= 3 {
                    eprintln!("  T {:9.3}s {:04X}&{:02X}: {:02X}->{:02X} at {:X}:{:04X}", b.periph.states as f64 / self.sps, a, m, old, v, self.last_bank, self.last_pc);
                }
            }
        }
        for i in 0..self.wr.len() {
            let (a, old) = self.wr[i];
            let v = b.peek8(a);
            if v != old {
                self.wr[i].1 = v;
                let t = b.periph.states as f64 / self.sps;
                let e = self.writers.entry((a, self.last_bank, self.last_pc)).or_insert((0, t, t));
                e.0 += 1;
                e.2 = t;
            }
        }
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
        self.last_bank = bank;
    }
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.into())
}

const R1: &str = "ambient -7;engine-temp -7;warmup 10;start;wait 120;warmup 1|wait 20|hold 1500;throttle 10;wait 5;hold 2500;throttle 30;wait 5;hold 3500;throttle 60;wait 5;hold 4500;throttle 100;wait 5;hold 5500;wait 5;hold 6500;wait 3;throttle 0;wait 3;hold 2000;wait 3;hold off;wait 10|throttle 100;wait 6;throttle 0;wait 10|gear 1;throttle 30 over 1;wait 4;gear 2;wait 4;gear 3;wait 4;gear 4;throttle 60;wait 6;throttle 0;wait 6;gear N;brake 60;wait until mph < 1 timeout 30;brake 0;wait 10";

#[test]
fn probe() {
    let corpus = env("PROBE_CORPUS", "");
    let (reg, rom) = if corpus.is_empty() {
        let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
        (common::library().clone(), rom)
    } else {
        let dir = std::path::PathBuf::from(&corpus);
        let reg = eec_emu::ledger::Registry::load_dir(&dir).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()));
        (reg, std::fs::read(dir.join("ATAFF/roms/RUTH.bin")).unwrap())
    };
    let mut s = Session::with_registry(reg.clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let def = eec_emu::tables::definition_for(&reg, &s.cpu().unwrap().bus).expect("RUTH's definition");
    let mut w = Watch { hooks: s.cursor().unwrap().hooks(), seen: vec![0; 4 * 0x10000 / 8], funcs: BTreeMap::new(), tables: BTreeMap::new(), known: def.functions.iter().map(|f| f.addr).collect(), last_pc: 0, last_bank: 0, trace: Vec::new(), changes: BTreeMap::new(), sps: s.cpu().unwrap().states_per_second() as f64, wr: Vec::new(), writers: BTreeMap::new() };
    for x in env("PROBE_WRITERS", "").split(',').filter(|x| !x.is_empty()) {
        w.wr.push((u16::from_str_radix(x, 16).unwrap(), 0));
    }
    for x in env("PROBE_TRACE", "").split(',').filter(|x| !x.is_empty()) {
        let (a, m) = x.split_once(':').unwrap_or((x, "ff"));
        w.trace.push((u16::from_str_radix(a, 16).unwrap(), u8::from_str_radix(m, 16).unwrap(), 0));
    }
    let plant = env("PROBE_PLANT", "") == "1";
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
                if plant {
                    if let Some(e) = s.engine() {
                        let st = &e.state;
                        write!(row, " | rpm {:.0} ect {:.1}C thr {:.0}% lam {:.3?} mph {:.0}", st.rpm, st.ect_c, e.ctl.throttle * 100.0, st.lambda.as_slice(), st.mph).unwrap();
                    }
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
    for ((a, bank, pc, old, new), n) in &w.changes {
        eprintln!("  C {a:04X}: {old:02X}->{new:02X} at {bank:X}:{pc:04X} x{n}");
    }
    for ((a, bank, pc), (n, t0, t1)) in &w.writers {
        eprintln!("  W {a:04X}: at {bank:X}:{pc:04X} x{n} from {t0:.2} s to {t1:.2} s");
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
