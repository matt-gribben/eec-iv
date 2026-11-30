//! The engine sound's output: the core's voice ([`eec_emu::sound`]) on the default output
//! device, fed each run-loop tick with the firings the plant logged.
//!
//! The machine runs in bursts (a frame's budget at a time), the device asks for samples
//! steadily. So the voice plays [`LATENCY_S`] behind the newest emulated time the run loop has
//! reached, and its clock's rate follows that lag slowly: at real time the rate settles at 1,
//! and an emulator a little slower than real time plays a little slower and lower, as its
//! engine is. Paused, or at 10x and Max, it fades out; it starts again where the machine is.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eec_emu::engine::{EngineSim, Firing};
use eec_emu::sound::{Ambient, FiringTap, Voice};

/// How far the sound plays behind the newest emulated time, seconds: three run-loop frames, so
/// a frame's burst of firings is all in before it is due.
const LATENCY_S: f64 = 0.05;
/// Further off than this, the clock jumps instead of catching up.
const JUMP_S: f64 = 0.3;
/// The lag at which the rate goes 10 % off 1, seconds.
const RATE_PER_S: f64 = 0.1 / 0.05;
/// The time the playback rate takes to follow the lag, seconds.
const RATE_TAU_S: f64 = 0.5;
/// The time the volume takes to fade in or out, seconds.
const FADE_S: f64 = 0.03;

/// What the run loop and the device share.
struct Feed {
    /// The voice, for the engine of these banks; none without an engine.
    voice: Option<(Vec<u8>, Voice)>,
    /// The newest emulated time fed, seconds.
    head: f64,
    /// The machine runs at real time: the sound plays.
    live: bool,
    volume: f32,
    /// The gain now (fading towards `volume` or 0) and the clock's rate.
    gain: f64,
    rate: f64,
    scratch: Vec<[f32; 2]>,
}

impl Feed {
    /// Fills `out` (interleaved, `channels` a frame).
    fn play<T: cpal::SizedSample + cpal::FromSample<f32>>(&mut self, out: &mut [T], channels: usize, sr: f64) {
        let frames = out.len() / channels.max(1);
        self.scratch.resize(frames, [0.0; 2]);
        let target_gain = if self.live && self.voice.is_some() { self.volume as f64 } else { 0.0 };
        match self.voice.as_mut() {
            Some((_, voice)) => {
                let lag = self.head - LATENCY_S - voice.clock();
                if self.live && lag.abs() > JUMP_S {
                    voice.restart(self.head - LATENCY_S);
                    self.rate = 1.0;
                } else if self.live {
                    let want = (1.0 + lag * RATE_PER_S).clamp(0.5, 2.0);
                    self.rate += (want - self.rate) * (frames as f64 / sr / RATE_TAU_S).min(1.0);
                }
                // Not live, the clock stands (the pipes ring on and the gain fades).
                let step = if self.live { self.rate / sr } else { 0.0 };
                voice.render(&mut self.scratch, step);
            }
            None => self.scratch.fill([0.0; 2]),
        }
        let k = 1.0 - (-1.0 / (sr * FADE_S)).exp();
        for (frame, s) in out.chunks_mut(channels.max(1)).zip(&self.scratch) {
            self.gain += k * (target_gain - self.gain);
            let g = self.gain as f32;
            for (c, o) in frame.iter_mut().enumerate() {
                let v = match (channels, c) {
                    (1, _) => 0.5 * (s[0] + s[1]),
                    (_, 0) => s[0],
                    (_, 1) => s[1],
                    _ => 0.0,
                };
                *o = T::from_sample(v * g);
            }
        }
    }
}

/// The engine sound, playing while it lives (dropping it closes the device's stream).
pub struct EngineSound {
    feed: Arc<Mutex<Feed>>,
    _stream: cpal::Stream,
    sr: f64,
    tap: FiringTap,
    new: Vec<Firing>,
}

impl EngineSound {
    /// Opens the default output device at `volume` (0-1).
    pub fn open(volume: f32) -> Result<EngineSound, String> {
        let device = cpal::default_host().default_output_device().ok_or("No sound output device")?;
        let supported = device.default_output_config().map_err(|e| format!("Can't use the sound output: {e}"))?;
        let config: cpal::StreamConfig = supported.config();
        let (sr, channels) = (config.sample_rate.0 as f64, config.channels as usize);
        let feed = Arc::new(Mutex::new(Feed { voice: None, head: 0.0, live: false, volume, gain: 0.0, rate: 1.0, scratch: Vec::new() }));
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config, feed.clone(), channels, sr),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config, feed.clone(), channels, sr),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config, feed.clone(), channels, sr),
            f => return Err(format!("Can't play {f} samples on the sound output")),
        }
        .map_err(|e| format!("Can't open the sound output: {e}"))?;
        stream.play().map_err(|e| format!("Can't start the sound output: {e}"))?;
        Ok(EngineSound { feed, _stream: stream, sr, tap: FiringTap::default(), new: Vec::new() })
    }

    /// A run-loop tick: the firings since the last tick, the engine's speed and throttle, and
    /// the machine's clock (`states`, `states_per_s`). `live`: the machine runs at real time,
    /// so the sound plays. No engine (another plant, no image): silence.
    pub fn feed(&mut self, engine: Option<&EngineSim>, states: u64, states_per_s: f64, live: bool) {
        let Ok(mut f) = self.feed.lock() else { return };
        let now_s = states as f64 / states_per_s.max(1.0);
        let Some(e) = engine else {
            f.voice = None;
            f.live = false;
            self.tap.clear();
            return;
        };
        // A new engine (another image or vehicle): a new voice for its banks.
        if f.voice.as_ref().is_none_or(|(b, _)| *b != e.cfg.geometry.bank_of) {
            let voice = Voice::for_engine(self.sr, e);
            f.voice = Some((e.cfg.geometry.bank_of.clone(), voice));
            f.head = now_s;
            self.tap.clear();
        }
        self.new.clear();
        let restarted = self.tap.take(e.firings(), &mut self.new);
        let head = f.head;
        let Some((_, voice)) = f.voice.as_mut() else { return };
        voice.set_ambient(Ambient::of(e));
        // Start again where the machine is: after a reset, a jump (10x, Max) or a long pause.
        if restarted || now_s < head || (live && (now_s - LATENCY_S - voice.clock()).abs() > JUMP_S) {
            voice.restart(now_s - LATENCY_S);
        }
        for firing in &self.new {
            voice.fire(firing.state as f64 / states_per_s.max(1.0), firing);
        }
        f.head = now_s;
        f.live = live;
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(device: &cpal::Device, config: &cpal::StreamConfig, feed: Arc<Mutex<Feed>>, channels: usize, sr: f64) -> Result<cpal::Stream, cpal::BuildStreamError> {
    device.build_output_stream(
        config,
        move |out: &mut [T], _| match feed.lock() {
            Ok(mut f) => f.play(out, channels, sr),
            Err(_) => out.fill(T::EQUILIBRIUM),
        },
        |e| eprintln!("sound output: {e}"),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eec_emu::sound::Voicing;

    const SR: f64 = 48_000.0;

    fn feed(live: bool) -> Feed {
        let mut voice = Voice::new(SR, &[0, 0, 0, 0], Voicing::default());
        voice.set_ambient(Ambient { rpm: 1200.0, throttle: 0.2, ..Ambient::default() });
        voice.restart(0.0);
        Feed { voice: Some((vec![0; 4], voice)), head: LATENCY_S, live, volume: 1.0, gain: 0.0, rate: 1.0, scratch: Vec::new() }
    }

    fn fire_until(f: &mut Feed, t: f64) {
        let (_, v) = f.voice.as_mut().unwrap();
        let mut k = 0;
        while k as f64 * 0.025 < t {
            v.fire(k as f64 * 0.025, &Firing { state: k, cylinder: (k % 4) as u8 + 1, bank: 0, advance_deg: 15.0, rpm: 1200.0, fill: 0.4, burn: 1.0, afterfire: 0.0 });
            k += 1;
        }
    }

    /// Live at real time: the clock keeps [`LATENCY_S`] behind the head the run loop moves in
    /// 16 ms frames, and the sound fades in.
    #[test]
    fn live_sound_follows_the_run_loop() {
        let mut f = feed(true);
        fire_until(&mut f, 3.0);
        let mut out = vec![0.0f32; 2 * 512];
        let (mut wall, mut frames_end) = (0.0, 0.0);
        let mut loud = 0.0f32;
        for _ in 0..240 {
            // A frame of the run loop, then the device's buffers until the next one.
            f.head += 0.016;
            frames_end += 0.016;
            while wall < frames_end {
                f.play(&mut out, 2, SR);
                wall += 512.0 / SR;
                loud = loud.max(out.iter().fold(0.0f32, |m, v| m.max(v.abs())));
            }

        }
        let clock = f.voice.as_ref().unwrap().1.clock();
        assert!((f.head - LATENCY_S - clock).abs() < 0.03, "head {} clock {clock}", f.head);
        assert!((f.rate - 1.0).abs() < 0.1, "rate {}", f.rate);
        assert!(loud > 0.01, "heard: {loud}");
    }

    /// Paused (or not at 1x): the clock stands and the sound fades to nothing.
    #[test]
    fn not_live_is_silent_and_still() {
        let mut f = feed(false);
        fire_until(&mut f, 1.0);
        let mut out = vec![1.0f32; 2 * 512];
        for _ in 0..20 {
            f.play(&mut out, 2, SR);
        }
        assert_eq!(f.voice.as_ref().unwrap().1.clock(), 0.0);
        assert!(out.iter().all(|v| v.abs() < 1e-6), "silent");
    }

    /// A mono device gets both channels; a third channel gets nothing.
    #[test]
    fn channels_are_laid_out() {
        let mut f = feed(true);
        fire_until(&mut f, 1.0);
        f.gain = 1.0;
        let mut out = vec![0.0f32; 3 * 4800];
        f.play(&mut out, 3, SR);
        assert!(out.chunks(3).all(|c| c[2] == 0.0));
        assert!(out.chunks(3).any(|c| c[0] != 0.0));
    }
}
