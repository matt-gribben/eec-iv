//! Probe for RUTH on its own engine plant (research/05-hardware-io/ataff-definition/r2-spark.md).
//! Not part of the test suite: copy this file to `emulator/tests/probe_ruth.rs` and run
//! `cargo test --test probe_ruth -- --nocapture` with the options below as environment variables.
//!
//! PROBE_STEPS  `routine@samples@dt|routine@samples@dt|...`: each routine (';' for a new line)
//!              runs, then `samples` rows are printed, `dt` seconds apart.
//! PROBE_WATCH  RAM read per row: `w0176,b079a,...` (word or byte, hex address).
//! PROBE_PCS    code addresses counted while the rows run: `0:3af1,9:2b56` (bank:address).
//! PROBE_IGN    keys of the plant's ignition status printed per row: `saw_us,decoded_adv,msd,rejects`.
//! PROBE_LOOK   lookups printed at the end with their count and last input: `4050,3fd0`
//!              (empty: every lookup the run reached, as one list of addresses).
//! PROBE_POKE   EXPERIMENT ONLY, never a fix or a test's method (AGENTS.md simulation rule 5):
//!              calibration bytes written before the run, `3f04=01,2062=02` (bank 1, hex).
//! PROBE_AD     EXPERIMENT ONLY: an internal A/D channel held, `6=512` (channel=counts).
//! PROBE_MAX_RPM  EXPERIMENT ONLY: the plant's crank-signal ceiling (`plant.max_rpm`) raised in
//!              memory for this run, so the module's own speed limit is the one that acts.
mod common;

use eec_emu::addr::Addr;
use eec_emu::cpu::Cpu;
use eec_emu::runtime::{RunLimit, StepHook};
use eec_emu::session::{Command, PlantKind, RoutineSource, Session, Value};

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.into())
}

struct Pcs {
    want: Vec<(u8, u16)>,
    hits: Vec<u64>,
}

impl StepHook for Pcs {
    fn exec(&mut self, cpu: &Cpu) {
        for (i, w) in self.want.iter().enumerate() {
            if cpu.pc == w.1 && cpu.r65.mb == w.0 {
                self.hits[i] += 1;
            }
        }
    }
}

#[test]
fn probe() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    for p in env("PROBE_POKE", "").split(',').filter(|p| !p.is_empty()) {
        let (a, v) = p.split_once('=').unwrap();
        let bytes: Vec<u8> = (0..v.len() / 2).map(|i| u8::from_str_radix(&v[2 * i..2 * i + 2], 16).unwrap()).collect();
        let at = Addr::banked(1, u16::from_str_radix(a, 16).unwrap());
        eprintln!("EXPERIMENT poke 1:{a} = {v}: {:?}", s.execute(Command::PokeCal { addr: at, bytes }).map(|_| ()));
    }
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    if let Ok(m) = std::env::var("PROBE_MAX_RPM") {
        if let Some(eec_emu::runtime::Plant::Engine(e)) = s.runtime_mut().map(|r| &mut r.plant) {
            eprintln!("EXPERIMENT plant.max_rpm {} -> {m}", e.cfg.max_rpm);
            e.cfg.max_rpm = m.parse().unwrap();
        }
    }
    let watch: Vec<(bool, u16)> = env("PROBE_WATCH", "w0176").split(',').filter(|w| !w.is_empty()).map(|w| (w.starts_with('w'), u16::from_str_radix(&w[1..], 16).unwrap())).collect();
    let want: Vec<(u8, u16)> = env("PROBE_PCS", "").split(',').filter(|w| !w.is_empty()).map(|w| w.split_once(':').unwrap()).map(|(b, a)| (u8::from_str_radix(b, 16).unwrap(), u16::from_str_radix(a, 16).unwrap())).collect();
    let mut hook = Pcs { hits: vec![0; want.len()], want };
    let head: Vec<String> = watch.iter().map(|w| format!("{}{:04x}", if w.0 { 'w' } else { 'b' }, w.1)).collect();
    eprintln!("       t    rpm  lambda  {}", head.join(" "));
    for step in env("PROBE_STEPS", "ambient 20;warmup 1;engine-temp 88;start;wait 3@10@1").split('|') {
        let f: Vec<&str> = step.split('@').collect();
        let text = f[0].replace(';', "\n") + "\n";
        if !f[0].trim().is_empty() {
            let r = s.execute(Command::Routine { source: RoutineSource::Text(text), max_seconds: Some(900.0) }).unwrap();
            eprintln!("# routine {:?}: {:?}", f[0], r.get("status").and_then(Value::as_str));
        }
        let (n, dt): (usize, f64) = (f.get(1).map_or(0, |n| n.parse().unwrap()), f.get(2).map_or(1.0, |d| d.parse().unwrap()));
        for ad in env("PROBE_AD", "").split(',').filter(|p| !p.is_empty()) {
            let (c, v) = ad.split_once('=').unwrap();
            s.execute(Command::SetAd { channel: c.parse().unwrap(), counts: v.parse().unwrap() }).unwrap();
        }
        for _ in 0..n {
            let (now, sps) = {
                let c = s.cpu().unwrap();
                (c.states, c.states_per_second())
            };
            s.advance_with(RunLimit { end: Some(now + (dt * sps as f64) as u64), max: None, key_back: false }, &mut hook);
            let st = s.execute(Command::Engine(Default::default())).unwrap();
            let rpm = st.get("rpm").and_then(Value::as_f64).unwrap_or(-1.0);
            let lam = st.get("lambda").and_then(Value::as_list).map(|l| l.iter().filter_map(Value::as_f64).sum::<f64>() / l.len().max(1) as f64).unwrap_or(-1.0);
            let b = &s.cpu().unwrap().bus;
            let vals: Vec<String> = watch.iter().map(|w| if w.0 { format!("{:5}", b.peek16(w.1)) } else { format!("{:5}", b.peek8(w.1)) }).collect();
            let ign: Vec<String> = env("PROBE_IGN", "").split(',').filter(|k| !k.is_empty()).map(|k| format!("{k}={:?}", st.get("ignition").and_then(|i| i.get(k)))).collect();
            eprintln!("{:8.3} {:6.0} {:6.3}  {} {}", s.now_s(), rpm, lam, vals.join(" "), ign.join(" "));
        }
    }
    for (w, h) in hook.want.iter().zip(&hook.hits) {
        eprintln!("pc {:x}:{:04x} hit {h} times", w.0, w.1);
    }
    let cur = s.cursor().unwrap();
    let look: Vec<u16> = env("PROBE_LOOK", "").split(',').filter(|w| !w.is_empty()).map(|w| u16::from_str_radix(w, 16).unwrap()).collect();
    if look.is_empty() {
        let t: Vec<String> = cur.tables().iter().map(|t| format!("{:04x}", t.0)).collect();
        let f: Vec<String> = cur.functions().iter().map(|t| format!("{:04x}", t.0)).collect();
        eprintln!("tables reached: {}\nfunctions reached: {}", t.join(" "), f.join(" "));
    }
    for a in look {
        if let Some((_, h)) = cur.tables().into_iter().find(|t| t.0 == a) {
            eprintln!("table 1:{a:04x}: {} lookups, last row {:.3} col {:.3}, max row {}", h.count, h.row, h.col, h.max_row);
        } else if let Some((_, h)) = cur.functions().into_iter().find(|t| t.0 == a) {
            eprintln!("function 1:{a:04x}: {} lookups, last input {} (0x{:04x})", h.count, h.input, h.input);
        } else {
            eprintln!("1:{a:04x}: never looked up");
        }
    }
}
