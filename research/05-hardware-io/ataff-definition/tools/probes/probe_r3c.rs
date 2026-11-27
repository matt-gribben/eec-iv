//! Probe for research/05-hardware-io/ataff-definition/r3-obd-selftest.md: RUTH on its engine
//! plant, driven by routine text. Not part of the test suite: copy this file to
//! `emulator/tests/probe_r3c.rs` and run
//! `cargo test --release --test probe_r3c -- --nocapture`. It changes nothing in the module: it
//! reads the program counter and RAM.
//!
//! Environment:
//! - PROBE_ROUTINES: routine segments, ';' for a new line and '|' between segments.
//! - PROBE_WATCH: RAM sampled at every routine poll (20 ms), comma separated hex addresses, a 'w'
//!   suffix for a word; minimum, maximum and last value per segment.
//! - PROBE_SERIES: seconds between printed rows of the watched RAM (0 = none).
//! - PROBE_PCS: `bank:pc` list (hex); the number of times each was executed, per segment.
//! A segment that is the one word KEYCYCLE turns the key off and on with the battery connected:
//! the emulator's `harness::key_cycle` with the keep-alive range 0x0800-0x0AFF (ATAFF-v5r
//! section 2.1), which RUTH's ledger does not declare yet. Stop the engine in the segment before.
//! After each segment the fault records 0x0900-0x0A7B that are not at rest (0x2800 or 0x0000)
//! are printed with their code word from 1:79DA.
mod common;

use eec_emu::routine::{self, RoutineClock, RoutineRun};
use eec_emu::runtime::{RunLimit, StepHook};
use eec_emu::session::{Command, PlantKind, Session};
use eec_emu::Cpu;
use std::fmt::Write as _;

struct Watch {
    pcs: Vec<(u8, u16, u64)>,
}

impl StepHook for Watch {
    #[inline]
    fn exec(&mut self, cpu: &Cpu) {
        let (pc, bank) = (cpu.pc, cpu.fetch_bank());
        for p in self.pcs.iter_mut() {
            if p.1 == pc && p.0 == bank {
                p.2 += 1;
            }
        }
    }
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.into())
}

#[test]
fn probe() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let table: Vec<u16> = (0..190).map(|i| rom[0x10000 + 0x79DA + 2 * i] as u16 | (rom[0x10000 + 0x79DB + 2 * i] as u16) << 8).collect();
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let pcs = env("PROBE_PCS", "")
        .split(',')
        .filter(|x| !x.is_empty())
        .map(|x| {
            let (b, p) = x.split_once(':').unwrap();
            (u8::from_str_radix(b, 16).unwrap(), u16::from_str_radix(p, 16).unwrap(), 0u64)
        })
        .collect();
    let mut w = Watch { pcs };
    let watch: Vec<(u16, bool)> = env("PROBE_WATCH", "").split(',').filter(|x| !x.is_empty()).map(|x| (u16::from_str_radix(x.trim_end_matches('w'), 16).unwrap(), x.ends_with('w'))).collect();
    let series: f64 = env("PROBE_SERIES", "0").parse().unwrap();
    let read = |s: &Session, &(a, word): &(u16, bool)| -> u16 {
        let b = &s.cpu().unwrap().bus;
        if word { b.peek16(a) } else { b.peek8(a) as u16 }
    };
    for (n, seg) in env("PROBE_ROUTINES", "engine-temp 88;start;wait 30").split('|').enumerate() {
        if seg.trim() == "KEYCYCLE" {
            let kam = eec_emu::ledger::Kam::new(vec![0x0800..=0x0AFF]).unwrap();
            eec_emu::harness::key_cycle(s.cpu_mut().unwrap(), &kam);
            eprintln!("segment {n}: key cycle, 0x0800-0x0AFF kept");
            continue;
        }
        let text = seg.replace(';', "\n") + "\n";
        let mut run = RoutineRun::new(routine::parse(&text).unwrap());
        let sps = s.cpu().unwrap().states_per_second();
        let mut clock = RoutineClock::new(sps);
        s.poll_routine(&mut run, &mut clock);
        let end = s.now_s() + 900.0;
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
        eprintln!("segment {n} ({}) ended at {:.2} s, running {}", seg.chars().take(70).collect::<String>(), s.now_s(), run.is_running());
        for l in run.log.iter().filter(|l| !matches!(l.kind, routine::LogKind::Step)) {
            eprintln!("   {:8.3}s L{} {:?} {}", l.t, l.line, l.kind, l.text);
        }
        for (m, x) in mm.iter().zip(&watch) {
            eprintln!("   {:04X}{}: min {:04X} max {:04X} last {:04X}", x.0, if x.1 { "w" } else { "" }, m.0, m.1, m.2);
        }
        for p in w.pcs.iter_mut() {
            eprintln!("   pc {:X}:{:04X} executed {}", p.0, p.1, p.2);
            p.2 = 0;
        }
        let b = &s.cpu().unwrap().bus;
        for (i, code) in table.iter().enumerate() {
            let a = 0x0900 + 2 * i as u16;
            let v = b.peek16(a);
            if v != 0x2800 && v != 0 {
                eprintln!("   record {a:04X} = {v:04X} code {code:04X}");
            }
        }
    }
}
