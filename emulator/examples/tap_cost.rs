//! Run speed with the debugger's tap in each mode: an image running on the engine plant at a warm
//! idle, 5M instructions per run, best of N runs, the modes interleaved so the machine's load
//! affects them alike.
//!
//! ```text
//! cargo run --release --example tap_cost -- <image> <modes> [runs]
//! ```
//!
//! Modes (comma-separated): `none` (nothing armed), `writes` (`track_writes`), `heat`
//! (`track_reads`), `watch` (a write watchpoint on a RAM byte nothing writes), `cond` (a
//! breakpoint on the instruction the idle loop rests at, with a condition that never holds),
//! `heatwatch` (read heat and the watchpoint).

use eec_emu::addr::Addr;
use eec_emu::debug::WatchOn;
use eec_emu::session::{Command, PlantKind, RoutineSource, RunLength, Session, Value};
use std::time::Instant;

fn session(rom: &[u8], path: &str) -> Session {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations");
    let reg = eec_emu::ledger::Registry::load_dir(&dir).expect("ledgers");
    let mut s = Session::with_registry(reg);
    s.execute(Command::Load { path: path.into(), image: rom.to_vec(), layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    s.execute(Command::Routine { source: RoutineSource::Text("ambient 20\nwarmup 1\nengine-temp 85\nstart\nwait 5\n".into()), max_seconds: Some(60.0) }).unwrap();
    s
}

/// Where the run rests (a hot instruction), and a RAM byte nothing writes.
fn probes(s: &mut Session) -> (Addr, Addr) {
    s.execute(Command::Run(RunLength::Instructions(200_000))).unwrap();
    let cpu = s.cpu().unwrap();
    let at = if cpu.bus.x65.is_some() { Addr::banked(cpu.fetch_bank(), cpu.pc) } else { Addr::plain(cpu.pc) };
    (at, Addr::plain(0x1FF0))
}

fn setup(s: &mut Session, mode: &str, hot: Addr, cold: Addr) {
    let watch = |s: &mut Session| s.execute(Command::Watch { addr: cold, len: 1, on: WatchOn::Write, condition: None }).unwrap();
    match mode {
        "none" => {}
        "writes" => {
            s.execute(Command::TrackWrites { on: true }).unwrap();
        }
        "heat" => {
            s.execute(Command::TrackReads { on: true }).unwrap();
        }
        "watch" => {
            watch(s);
        }
        "cond" => {
            s.execute(Command::Break { addr: hot, condition: Some("pc == 1".into()), log: None, temporary: false, ignore: 0 }).unwrap();
        }
        "heatwatch" => {
            s.execute(Command::TrackReads { on: true }).unwrap();
            watch(s);
        }
        m => panic!("unknown mode {m}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&args[1]).expect("image");
    let modes: Vec<&str> = args[2].split(',').collect();
    let n: usize = args.get(3).map_or(8, |s| s.parse().unwrap());
    let mut sessions: Vec<(&str, Session)> = modes
        .iter()
        .map(|&m| {
            let mut s = session(&rom, &args[1]);
            let (hot, cold) = probes(&mut s);
            setup(&mut s, m, hot, cold);
            (m, s)
        })
        .collect();
    let mut best = vec![f64::MAX; sessions.len()];
    for _ in 0..n {
        for (i, (m, s)) in sessions.iter_mut().enumerate() {
            let t = Instant::now();
            let r = s.execute(Command::Run(RunLength::Instructions(5_000_000))).unwrap();
            best[i] = best[i].min(t.elapsed().as_secs_f64());
            if let Some(Value::Map(_)) = r.get("stop") {
                panic!("{m}: the run stopped: {r:?}");
            }
        }
    }
    let base = best[0];
    for ((m, _), b) in sessions.iter().zip(&best) {
        println!("{m}: best {b:.4} s ({:+.1} % against {})", (b / base - 1.0) * 100.0, sessions[0].0);
    }
}
