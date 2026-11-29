//! The engine sound on RUTH: the plant logs each firing the module's spark makes, and the voice
//! plays them. A start, an idle and two blips of the throttle, as a driver would.
//!
//! `EEC_SOUND_WAV=<path>` also writes what the voice played as a 16-bit stereo WAV, to listen to.
mod common;

use eec_emu::engine::Firing;
use eec_emu::session::{Command, EngineSettings, PlantKind, RoutineSource, RunLength, Session, Value};
use eec_emu::sound::{Ambient, FiringTap, Voice};

const SR: f64 = 44_100.0;
/// The slice the machine runs between two takes, as the UI's frames do (seconds).
const SLICE: f64 = 0.02;

/// A session, its tap and voice, and everything played.
struct Listener {
    s: Session,
    tap: FiringTap,
    voice: Voice,
    heard: Vec<Firing>,
    out: Vec<[f32; 2]>,
}

impl Listener {
    /// Runs `seconds` in slices, playing each slice's firings.
    fn run(&mut self, seconds: f64) {
        let mut new = Vec::new();
        for _ in 0..(seconds / SLICE).round() as usize {
            self.s.execute(Command::Run(RunLength::Seconds(SLICE))).unwrap();
            let sps = self.s.cpu().unwrap().states_per_second() as f64;
            let e = self.s.engine().expect("the engine plant");
            new.clear();
            self.tap.take(e.firings(), &mut new);
            self.voice.set_ambient(Ambient::of(e));
            for f in &new {
                self.voice.fire(f.state as f64 / sps, f);
            }
            self.heard.extend_from_slice(&new);
            let now = self.s.cpu().unwrap().states as f64 / sps;
            let n = ((now - self.voice.clock()) * SR).round().max(0.0) as usize;
            let from = self.out.len();
            self.out.resize(from + n, [0.0; 2]);
            self.voice.render(&mut self.out[from..], 1.0 / SR);
        }
    }

    fn rpm(&mut self) -> f64 {
        self.s.execute(Command::Engine(Default::default())).unwrap().get("rpm").and_then(Value::as_f64).unwrap()
    }

    fn throttle(&mut self, percent: f64) {
        self.s.execute(Command::Engine(EngineSettings { throttle: Some(percent), ..Default::default() })).unwrap();
    }
}

fn rms(x: &[[f32; 2]]) -> f64 {
    (x.iter().map(|s| (s[0] as f64).powi(2) + (s[1] as f64).powi(2)).sum::<f64>() / (2 * x.len()).max(1) as f64).sqrt()
}

fn write_wav(path: &str, x: &[[f32; 2]]) {
    let data: Vec<u8> = x.iter().flat_map(|s| s.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())).collect();
    let mut w = Vec::with_capacity(44 + data.len());
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&(SR as u32).to_le_bytes());
    w.extend_from_slice(&(SR as u32 * 4).to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(data.len() as u32).to_le_bytes());
    w.extend_from_slice(&data);
    std::fs::write(path, w).unwrap();
}

/// Idle: every cylinder is heard, in the firing order's banks, at the firing frequency, and its
/// charges burn. A blip of the throttle is louder. Key off: the firings stop.
#[test]
fn ruth_sounds_like_its_firings() {
    let Some(rom) = common::required("ATAFF/roms/RUTH.bin") else { return };
    let mut s = Session::with_registry(common::library().clone());
    s.execute(Command::Load { path: "RUTH.bin".into(), image: rom, layout: None }).unwrap();
    s.execute(Command::Plant(PlantKind::Engine)).unwrap();
    let voice = Voice::for_engine(SR, s.engine().unwrap());
    let mut l = Listener { s, tap: FiringTap::default(), voice, heard: Vec::new(), out: Vec::new() };
    let start = l.s.cpu().unwrap().states as f64 / l.s.cpu().unwrap().states_per_second() as f64;
    l.voice.restart(start);

    // The routine sets the weather; then the key is held in Start, as the Start button holds
    // it, until the engine runs, so the crank is heard slice by slice.
    let text = "ambient 20\nwarmup 1\nengine-temp 88\n";
    l.s.execute(Command::Routine { source: RoutineSource::Text(text.into()), max_seconds: Some(5.0) }).unwrap();
    l.voice.restart(l.s.cpu().unwrap().states as f64 / l.s.cpu().unwrap().states_per_second() as f64);
    let start = Command::Key { position: eec_emu::power::KeyPosition::Start, hold_s: None, hold: false, release: true, until: false, max_s: Some(5.0) };
    l.s.execute(start).unwrap();
    l.run(4.0);
    l.heard.clear();
    let from = l.out.len();
    l.run(2.0);
    let rpm = l.rpm();
    assert!((600.0..1000.0).contains(&rpm), "idling: {rpm}");
    let idle = l.out[from..].to_vec();

    // Six cylinders, each heard; bank 0 is 1-3 and bank 1 is 4-6.
    let per_s = l.heard.len() as f64 / 2.0;
    let want = rpm / 120.0 * 6.0;
    assert!((per_s / want - 1.0).abs() < 0.1, "{per_s} firings a second against {want} at {rpm} rpm");
    for c in 1..=6u8 {
        let f: Vec<&Firing> = l.heard.iter().filter(|f| f.cylinder == c).collect();
        assert!(!f.is_empty(), "cylinder {c}");
        assert!(f.iter().all(|f| f.bank == u8::from(c > 3)), "cylinder {c}'s bank");
        let burn = f.iter().map(|f| f.burn).sum::<f64>() / f.len() as f64;
        assert!(burn > 0.5, "cylinder {c} burns its charges: {burn}");
        let fill = f.iter().map(|f| f.fill).sum::<f64>() / f.len() as f64;
        assert!((0.05..0.6).contains(&fill), "cylinder {c}'s idle fill {fill}");
    }
    let quiet = rms(&idle);
    assert!(quiet > 0.005, "idle is heard: {quiet}");

    // Two blips, as a driver would: louder while the throttle is open.
    l.throttle(35.0);
    let from = l.out.len();
    l.run(0.6);
    let blip = rms(&l.out[from..]);
    l.throttle(0.0);
    l.run(2.0);
    assert!(blip > 1.5 * quiet, "a blip {blip} against idle {quiet}");
    l.throttle(60.0);
    l.run(0.5);
    l.throttle(0.0);
    l.run(2.5);

    // Key off: the firings stop and the exhaust dies away.
    let off = Command::Key { position: eec_emu::power::KeyPosition::Off, hold_s: None, hold: false, release: false, until: false, max_s: None };
    l.s.execute(off).unwrap();
    l.run(1.0);
    l.heard.clear();
    let from = l.out.len();
    l.run(1.0);
    assert!(l.heard.is_empty(), "{} firings after the key went off", l.heard.len());
    assert!(rms(&l.out[from..]) < quiet / 10.0, "silence after the key: {}", rms(&l.out[from..]));

    assert!(l.out.iter().all(|s| s[0].is_finite() && s[0].abs() <= 1.0 && s[1].abs() <= 1.0));
    if let Ok(path) = std::env::var("EEC_SOUND_WAV") {
        write_wav(&path, &l.out);
    }
}
