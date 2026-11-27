//! Probe for research/05-hardware-io/ataff-definition/r3-obd-runs.md: RUTH on its engine plant
//! with a tester on its SCP bus, driven through the session's commands only. Not part of the
//! test suite: copy this file to `emulator/tests/probe_r3e.rs` and run
//! `cargo test --release --test probe_r3e -- --nocapture`. It changes nothing in the module: it
//! sends requests as a tester on the bus would, and reads RAM and the program counter.
//!
//! Environment:
//! - PROBE_SCRIPT: segments separated by '|'. A segment is one of
//!   - `REQ f ADDR BYTES... [/ WAIT_S]`: a functional request to function ADDR (hex bytes);
//!   - `REQ p ADDR BYTES... [/ WAIT_S]`: a physical request to node ADDR;
//!   - `TESTER ADDR [FN ...]`: the tester's address and the functions it acknowledges (default
//!     F1 and 6B, SAE J1979's);
//!   - `RUN SECONDS`: the machine runs;
//!   - `UNTIL ADDR MASK VALUE MAX_S`: runs in 10 ms steps until RAM byte ADDR & MASK == VALUE on
//!     two reads in a row, and prints how long it took;
//!   - `FRAMES [N]`: the last N frames on the bus;
//!   - `RECORDS`: the fault records 0x0900-0x0A7B that are not at rest, with their code words;
//!   - anything else: routine text, ';' for a new line.
//! - PROBE_WATCH: RAM printed after every segment, comma separated hex addresses, a 'w' suffix
//!   for a word.
//! - PROBE_SERIES: with `RUN`, seconds between printed rows of the watched RAM (0 = none).
//! - PROBE_PCS: `bank:pc` list (hex); the number of times each was executed, per segment.
mod common;

use eec_emu::runtime::{RunLimit, StepHook};
use eec_emu::scp::{Request, Target};
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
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

fn hexes(v: Option<&Value>) -> String {
    match v {
        Some(Value::List(l)) => l.iter().map(|b| format!("{:02X}", b.as_f64().unwrap_or(0.0) as u64)).collect::<Vec<_>>().join(" "),
        _ => "--".into(),
    }
}

fn byte(w: &str) -> u8 {
    u8::from_str_radix(w, 16).unwrap()
}

#[test]
fn probe() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let table: Vec<u16> = (0..190).map(|i| rom[0x10000 + 0x79DA + 2 * i] as u16 | (rom[0x10000 + 0x79DB + 2 * i] as u16) << 8).collect();
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let pcs: Vec<(u8, u16, u64)> = env("PROBE_PCS", "")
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
    let row = |s: &Session| {
        let mut row = format!("{:8.2}s", s.now_s());
        for x in &watch {
            write!(row, " {:04X}={:04X}", x.0, read(s, x)).unwrap();
        }
        row
    };
    let (mut source, mut listen) = (0xF1u8, vec![0x6Bu8]);
    for (n, seg) in env("PROBE_SCRIPT", "RUN 1").split('|').enumerate() {
        let seg = seg.trim();
        let words: Vec<&str> = seg.split_whitespace().collect();
        match words.first().copied() {
            Some("TESTER") => {
                source = byte(words[1]);
                listen = words[2..].iter().map(|w| byte(w)).collect();
            }
            Some("REQ") => {
                let (body, wait) = match seg.split_once('/') {
                    Some((b, w)) => (b, Some(w.trim().parse::<f64>().unwrap())),
                    None => (seg, None),
                };
                let words: Vec<&str> = body.split_whitespace().collect();
                let target = if words[1] == "f" { Target::Functional(byte(words[2])) } else { Target::Physical(byte(words[2])) };
                let data: Vec<u8> = words[3..].iter().map(|w| byte(w)).collect();
                let request = Request { source, listen: listen.clone(), ..Request::new(target, &data) };
                match s.execute(Command::ScpRequest { request, wait_s: wait }) {
                    Ok(r) => {
                        let q = r.get("request").unwrap();
                        eprintln!(
                            "segment {n}: request {} delivered {:?} match {:?} at {:.4} s",
                            hexes(q.get("wire")),
                            q.get("delivered").and_then(Value::as_bool),
                            q.get("match").and_then(Value::as_f64),
                            q.get("time_s").and_then(Value::as_f64).unwrap_or(f64::NAN)
                        );
                        if let Some(Value::List(l)) = r.get("responses") {
                            for f in l {
                                eprintln!(
                                    "   +{:7.2} ms  {}   (in-frame {})",
                                    f.get("after_ms").and_then(Value::as_f64).unwrap_or(f64::NAN),
                                    hexes(f.get("wire")),
                                    hexes(f.get("in_frame"))
                                );
                            }
                            if l.is_empty() {
                                eprintln!("   no answer");
                            }
                        }
                        eprintln!("   other frames {:?}", r.get("other_frames").and_then(Value::as_f64));
                    }
                    Err(e) => eprintln!("segment {n}: request refused: {e}"),
                }
            }
            Some("RUN") => {
                let secs: f64 = words[1].parse().unwrap();
                let sps = s.cpu().unwrap().states_per_second();
                let step = if series > 0.0 { series } else { secs };
                let mut left = secs;
                while left > 1e-9 {
                    let d = step.min(left);
                    let at = s.cpu().unwrap().states + (d * sps as f64) as u64;
                    s.advance_with(RunLimit { end: Some(at), ..RunLimit::default() }, &mut w);
                    left -= d;
                    if series > 0.0 {
                        eprintln!("{}", row(&s));
                    }
                }
                eprintln!("segment {n}: ran {secs} s to {:.2} s", s.now_s());
            }
            Some("UNTIL") => {
                let (a, mask, value, max) = (u16::from_str_radix(words[1], 16).unwrap(), byte(words[2]), byte(words[3]), words[4].parse::<f64>().unwrap());
                let (t0, mut seen, mut took) = (s.now_s(), false, None);
                while s.now_s() - t0 < max {
                    let hit = s.cpu().unwrap().bus.peek8(a) & mask == value;
                    if hit && seen {
                        took = Some(s.now_s() - t0);
                        break;
                    }
                    seen = hit;
                    s.execute(Command::Run(RunLength::Seconds(0.01))).unwrap();
                }
                eprintln!("segment {n}: {seg}: {}", took.map_or("NOT REACHED".into(), |t| format!("after {t:.2} s")));
            }
            Some("FRAMES") => {
                let r = s.execute(Command::ScpFrames { last: words.get(1).map(|w| w.parse().unwrap()) }).unwrap();
                eprintln!("segment {n}: frames {:?} acknowledged {:?} resets {:?} refused {:?}", r.get("frames").and_then(Value::as_f64), r.get("acknowledged").and_then(Value::as_f64), r.get("resets").and_then(Value::as_f64), r.get("refused").and_then(Value::as_f64));
                for (k, l) in [("sent", r.get("sent")), ("heard", r.get("heard"))] {
                    if let Some(Value::List(l)) = l {
                        for f in l {
                            eprintln!("   {k} {:9.4} s  {}  ack {}", f.get("time_s").and_then(Value::as_f64).unwrap_or(f64::NAN), hexes(f.get("wire")), hexes(f.get("in_frame")));
                        }
                    }
                }
            }
            Some("RECORDS") => {
                let b = &s.cpu().unwrap().bus;
                eprintln!("segment {n}: records at {:.2} s", s.now_s());
                for (i, code) in table.iter().enumerate() {
                    let a = 0x0900 + 2 * i as u16;
                    let v = b.peek16(a);
                    if v != 0x2800 && v != 0 {
                        eprintln!("   record {a:04X} = {v:04X} code {code:04X}");
                    }
                }
            }
            _ => {
                let text = seg.replace(';', "\n") + "\n";
                let r = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(900.0) });
                match r {
                    Ok(r) => {
                        eprintln!("segment {n} ({}) ended at {:.2} s: {:?}", seg.chars().take(70).collect::<String>(), s.now_s(), r.get("status").and_then(Value::as_str));
                        if let Some(Value::List(l)) = r.get("log") {
                            for e in l.iter().filter(|e| e.get("kind").and_then(Value::as_str) != Some("step")) {
                                eprintln!("   {:?} {:?}", e.get("kind").and_then(Value::as_str), e.get("text").and_then(Value::as_str));
                            }
                        }
                    }
                    Err(e) => eprintln!("segment {n}: routine refused: {e}"),
                }
            }
        }
        if !watch.is_empty() {
            eprintln!("  {}", row(&s));
        }
        for p in w.pcs.iter_mut() {
            eprintln!("   pc {:X}:{:04X} executed {}", p.0, p.1, p.2);
            p.2 = 0;
        }
    }
}
