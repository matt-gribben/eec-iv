//! Engine sound: the exhaust and the intake as heard from beside the car, played from the engine
//! plant's firings ([`EngineSim::firings`]).
//!
//! The idea is AngeTheGreat's engine-sim (each cylinder's exhaust pulse travelling down real
//! pipes), much simplified: no gas dynamics, a few filters. Every firing the module's spark
//! makes is heard at its own time, with the strength the plant's charge gives it, so the
//! sound follows the ECU: a missed spark or a fuel cut is a missing beat, a lean or rich charge
//! a weaker one, the firing order and the banks set the rhythm.
//!
//! Model (sound design, INFERENCE throughout; nothing here is measured or vehicle data):
//! - Each firing opens its exhaust valve [`Voicing::evo_atdc`] after top dead centre and blows
//!   the gas down into its bank's pipe: a pressure pulse that rises and falls over
//!   [`Voicing::blowdown_deg`] of crank (a gamma shape, `x·e^(1−x)`), with a short click as the
//!   valve cracks open and a burst of turbulent noise. Its size is the charge's fill times
//!   `quiet + (1 − quiet)·burn`: a charge that did not burn still blows down its compressed air,
//!   faintly ([`Voicing::unburned`]).
//! - Each cylinder reaches its bank's collector through a runner of its own length (the first
//!   cylinder of a bank shortest), so the pulses do not line up exactly.
//! - Each bank's pipe rings: a delay line of the pipe's round trip, reflected inverted at the
//!   open end with losses (a one-pole low pass in the loop).
//! - A muffler (two low passes), a DC blocker (the pulses are all pressure, no suction), and a
//!   soft limiter. Two banks pan left and right.
//! - The intake: noise through a band pass, rising with the throttle and the speed.
//! - The starter: a whine at the pinion's speed ([`Voicing::starter_ratio`] times the crank's)
//!   while cranking.
//!
//! UNKNOWN: no engine file gives its exhaust (pipe lengths, muffler), so every engine gets
//! [`Voicing::default`]. A `[sound]` section in the engine file is the place for it.
//!
//! Determinism: the noise is a fixed xorshift sequence, so the same firings and the same calls
//! give the same samples.

use std::collections::VecDeque;
use std::f64::consts::PI;

use crate::engine::{EngineMode, EngineSim, Firing};

/// The voice's sound design: an exhaust and an intake, not any vehicle's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voicing {
    /// Crank degrees from top dead centre to the exhaust valve opening.
    pub evo_atdc: f64,
    /// Crank degrees the blowdown pulse takes to rise to its peak.
    pub blowdown_deg: f64,
    /// A charge that did not burn blows down this share of a burned one's pulse.
    pub unburned: f64,
    /// Each bank's pipe, metres, bank 1 first (a second bank's pipe is a little longer).
    pub pipe_m: [f64; 2],
    /// The first runner's length and each further runner's extra, metres.
    pub runner_m: (f64, f64),
    /// Speed of sound in the hot exhaust, m/s.
    pub exhaust_sound_ms: f64,
    /// The open end's reflection (negative: inverted) and the share of the high end kept per
    /// round trip (the loop's one-pole low pass).
    pub reflection: f64,
    pub loop_lowpass: f64,
    /// The muffler's corner, Hz.
    pub muffler_hz: f64,
    /// The intake's band, Hz, and its level at full throttle and 3000 RPM.
    pub intake_hz: f64,
    pub intake_level: f64,
    /// The starter pinion's turns per crank turn, and the whine's level.
    pub starter_ratio: f64,
    pub starter_level: f64,
    /// The gain before the soft limiter.
    pub drive: f64,
}

impl Default for Voicing {
    fn default() -> Self {
        Voicing {
            evo_atdc: 130.0,
            blowdown_deg: 40.0,
            unburned: 0.12,
            pipe_m: [1.9, 2.05],
            runner_m: (0.45, 0.09),
            exhaust_sound_ms: 550.0,
            reflection: -0.55,
            loop_lowpass: 0.45,
            muffler_hz: 1100.0,
            intake_hz: 520.0,
            intake_level: 0.05,
            starter_ratio: 11.0,
            starter_level: 0.06,
            drive: 1.6,
        }
    }
}

/// What the voice hears besides the firings: set before each [`Voice::render`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambient {
    pub rpm: f64,
    /// Throttle opening, 0-1.
    pub throttle: f64,
    /// The starter is turning the engine.
    pub cranking: bool,
}

impl Ambient {
    /// The plant's speed, throttle and mode.
    pub fn of(e: &EngineSim) -> Ambient {
        Ambient { rpm: e.state.rpm, throttle: e.ctl.throttle.clamp(0.0, 1.0), cranking: e.mode() == EngineMode::Crank }
    }
}

/// Takes the firings a reader has not yet heard from [`EngineSim::firings`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FiringTap {
    last: Option<u64>,
}

impl FiringTap {
    /// Appends to `out` the firings after the last one taken, oldest first. Returns true when
    /// the log went backwards (a reset or a rebuilt machine): the tap starts over and `out` has
    /// every firing in the log, so the listener should start its clock again.
    pub fn take<'a>(&mut self, firings: impl DoubleEndedIterator<Item = &'a Firing>, out: &mut Vec<Firing>) -> bool {
        let from = out.len();
        let mut it = firings.rev().peekable();
        let newest = it.peek().map(|f| f.state);
        let restarted = matches!((self.last, newest), (Some(l), Some(n)) if n < l);
        let last = if restarted { None } else { self.last };
        for f in it {
            if last.is_some_and(|l| f.state <= l) {
                break;
            }
            out.push(*f);
        }
        out[from..].reverse();
        if newest.is_some() {
            self.last = newest;
        }
        restarted
    }

    /// Forgets what was taken: the next [`take`](Self::take) takes the whole log.
    pub fn clear(&mut self) {
        self.last = None;
    }
}

/// A second-order filter (RBJ cookbook forms), direct form I.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn lowpass(sr: f64, hz: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * (hz / sr).min(0.45);
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        Biquad { b: [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - al) / a0], ..Biquad::default() }
    }

    /// Band pass, 0 dB at the peak.
    fn bandpass(sr: f64, hz: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * (hz / sr).min(0.45);
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        Biquad { b: [al / a0, 0.0, -al / a0], a: [-2.0 * c / a0, (1.0 - al) / a0], ..Biquad::default() }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

/// One bank's pipe: the round trip as a delay line, the open end's reflection in the loop.
#[derive(Clone, Debug)]
struct Pipe {
    line: Vec<f64>,
    at: usize,
    lp: f64,
}

impl Pipe {
    fn new(sr: f64, metres: f64, c: f64) -> Pipe {
        let n = ((2.0 * metres / c) * sr).round().max(1.0) as usize;
        Pipe { line: vec![0.0; n], at: 0, lp: 0.0 }
    }

    fn run(&mut self, x: f64, v: &Voicing) -> f64 {
        let back = self.line[self.at];
        self.lp += v.loop_lowpass * (back - self.lp);
        let y = x + v.reflection * self.lp;
        self.line[self.at] = y;
        self.at = (self.at + 1) % self.line.len();
        y
    }
}

/// A pulse waiting for its time, or playing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pulse {
    /// Voice-clock seconds it starts at.
    at: f64,
    bank: usize,
    amp: f64,
    /// Rise time to the peak, seconds.
    tau: f64,
}

/// Shortest and longest blowdown rise, seconds (the crank-angle rise at 8000 and at 100 RPM
/// would go past these).
const TAU_RANGE: (f64, f64) = (0.4e-3, 12e-3);
/// The valve-crack click's rise, seconds.
const CLICK_TAU: f64 = 0.15e-3;
/// A pulse is dropped once this many rises old.
const PULSE_LIFE: f64 = 10.0;
/// Pulses playing at once at most (a bound, far above 8 cylinders at 8000 RPM).
const MAX_ACTIVE: usize = 64;
/// Pulses waiting at most.
const MAX_PENDING: usize = 512;

/// The engine's voice: firings in, stereo samples out.
#[derive(Clone, Debug)]
pub struct Voice {
    sr: f64,
    v: Voicing,
    /// The voice's clock, in the engine's seconds (machine states over states per second).
    clock: f64,
    pending: VecDeque<Pulse>,
    active: Vec<Pulse>,
    /// Each cylinder's runner, seconds (index = cylinder − 1).
    runner_s: Vec<f64>,
    banks: usize,
    pipes: Vec<Pipe>,
    muffler: [[Biquad; 2]; 2],
    dc: [(f64, f64); 2],
    intake: Biquad,
    intake_now: f64,
    starter_phase: f64,
    starter_now: f64,
    ambient: Ambient,
    rng: u32,
}

impl Voice {
    /// A voice at `sample_rate` for an engine with these banks (index = cylinder − 1, from 0).
    pub fn new(sample_rate: f64, bank_of: &[u8], v: Voicing) -> Voice {
        let sr = sample_rate.max(8000.0);
        let banks = bank_of.iter().copied().max().map_or(1, |b| b as usize + 1).clamp(1, 2);
        let mut seen = [0usize; 2];
        let runner_s = bank_of
            .iter()
            .map(|&b| {
                let b = (b as usize).min(1);
                let k = seen[b];
                seen[b] += 1;
                (v.runner_m.0 + v.runner_m.1 * k as f64) / v.exhaust_sound_ms
            })
            .collect();
        let pipes = (0..banks).map(|b| Pipe::new(sr, v.pipe_m[b], v.exhaust_sound_ms)).collect();
        let muf = || [Biquad::lowpass(sr, v.muffler_hz, 0.707), Biquad::lowpass(sr, v.muffler_hz * 1.6, 0.6)];
        Voice {
            sr,
            v,
            clock: 0.0,
            pending: VecDeque::new(),
            active: Vec::new(),
            runner_s,
            banks,
            pipes,
            muffler: [muf(), muf()],
            dc: [(0.0, 0.0); 2],
            intake: Biquad::bandpass(sr, v.intake_hz, 0.8),
            intake_now: 0.0,
            starter_phase: 0.0,
            starter_now: 0.0,
            ambient: Ambient::default(),
            rng: 0x9E37_79B9,
        }
    }

    /// For the plant's engine (its banks).
    pub fn for_engine(sample_rate: f64, e: &EngineSim) -> Voice {
        Voice::new(sample_rate, &e.cfg.geometry.bank_of, Voicing::default())
    }

    pub fn sample_rate(&self) -> f64 {
        self.sr
    }

    /// The voice's clock, engine seconds.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Starts the clock at `t` with nothing waiting or playing (the pipes ring on).
    pub fn restart(&mut self, t: f64) {
        self.clock = t;
        self.pending.clear();
        self.active.clear();
    }

    pub fn set_ambient(&mut self, a: Ambient) {
        self.ambient = a;
    }

    /// Hears a firing whose spark came at `t` engine seconds.
    pub fn fire(&mut self, t: f64, f: &Firing) {
        let rpm = self.ambient.rpm.max(50.0);
        let deg_s = 1.0 / (6.0 * rpm);
        let runner = self.runner_s.get(f.cylinder.saturating_sub(1) as usize).copied().unwrap_or(0.0);
        let at = t + (f.advance_deg + self.v.evo_atdc) * deg_s + runner;
        let amp = f.fill.clamp(0.0, 3.0) * (self.v.unburned + (1.0 - self.v.unburned) * f.burn.clamp(0.0, 1.0));
        let tau = (self.v.blowdown_deg * deg_s).clamp(TAU_RANGE.0, TAU_RANGE.1);
        let p = Pulse { at, bank: (f.bank as usize).min(self.banks - 1), amp, tau };
        if self.pending.len() == MAX_PENDING {
            self.pending.pop_front();
        }
        // Firings come nearly in order; keep the queue sorted by start.
        let i = self.pending.iter().rposition(|q| q.at <= at).map_or(0, |i| i + 1);
        self.pending.insert(i, p);
    }

    fn noise(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f64 / u32::MAX as f64 * 2.0 - 1.0
    }

    /// Renders `out.len()` stereo samples, advancing the clock `step` engine seconds per sample
    /// (`1 / sample_rate` in real time). Samples are within −1..1.
    pub fn render(&mut self, out: &mut [[f32; 2]], step: f64) {
        let dt = 1.0 / self.sr;
        let a = self.ambient;
        let intake_target = self.v.intake_level * a.throttle.powf(0.8) * (a.rpm / 3000.0).min(2.5) + if a.rpm > 0.0 { 0.004 } else { 0.0 };
        let starter_target = if a.cranking { self.v.starter_level } else { 0.0 };
        let smooth = 1.0 - (-dt / 0.02).exp();
        for s in out.iter_mut() {
            while let Some(p) = self.pending.front().copied() {
                if p.at > self.clock {
                    break;
                }
                self.pending.pop_front();
                if self.active.len() < MAX_ACTIVE && self.clock - p.at < PULSE_LIFE * p.tau {
                    self.active.push(p);
                }
            }
            let mut bank_in = [0.0f64; 2];
            let mut i = 0;
            while i < self.active.len() {
                let p = self.active[i];
                let age = self.clock - p.at;
                if age > PULSE_LIFE * p.tau {
                    self.active.swap_remove(i);
                    continue;
                }
                let x = age / p.tau;
                let c = age / CLICK_TAU;
                let body = x * (1.0 - x).exp();
                let click = if c < 12.0 { 0.35 * c * (1.0 - c).exp() } else { 0.0 };
                let hiss = 0.18 * (-x).exp() * self.noise();
                bank_in[p.bank] += p.amp * (body + click + hiss);
                i += 1;
            }
            let mut bank_out = [0.0f64; 2];
            for b in 0..self.banks {
                bank_out[b] = self.pipes[b].run(bank_in[b], &self.v);
            }
            let (l, r) = if self.banks == 2 { (0.7 * bank_out[0] + 0.3 * bank_out[1], 0.3 * bank_out[0] + 0.7 * bank_out[1]) } else { (bank_out[0], bank_out[0]) };
            self.intake_now += smooth * (intake_target - self.intake_now);
            self.starter_now += smooth * (starter_target - self.starter_now);
            let n = self.noise();
            let intake = self.intake.run(n) * self.intake_now;
            self.starter_phase = (self.starter_phase + a.rpm * self.v.starter_ratio / 60.0 * dt).fract();
            let starter = (2.0 * self.starter_phase - 1.0) * self.starter_now;
            for (ch, x) in [l, r].into_iter().enumerate() {
                let first = self.muffler[ch][0].run(x);
                let m = self.muffler[ch][1].run(first);
                // DC blocker: y = x − x₁ + R·y₁, corner about 20 Hz.
                let (x1, y1) = self.dc[ch];
                let y = m - x1 + (1.0 - 2.0 * PI * 20.0 / self.sr) * y1;
                self.dc[ch] = (m, y);
                s[ch] = ((y + intake + starter) * self.v.drive).tanh() as f32;
            }
            self.clock += step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    fn firing(state: u64, cylinder: u8, bank: u8, burn: f64) -> Firing {
        Firing { state, cylinder, bank, advance_deg: 15.0, fill: 0.3, burn }
    }

    /// `seconds` of a 6-cylinder engine (banks 1-3, 4-6) at `rpm`, every cylinder firing with
    /// `burn` in the firing order 1-4-2-5-3-6, rendered in 10 ms blocks.
    fn play(rpm: f64, burn: f64, seconds: f64, skip: Option<u8>) -> Vec<[f32; 2]> {
        let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
        v.set_ambient(Ambient { rpm, throttle: 0.1, cranking: false });
        let event = 120.0 / rpm / 6.0;
        let order = [1u8, 4, 2, 5, 3, 6];
        let mut out = vec![[0.0f32; 2]; (seconds * SR) as usize];
        let mut k = 0usize;
        for block in out.chunks_mut(480) {
            let end = v.clock() + block.len() as f64 / SR;
            while (k as f64) * event < end {
                let cyl = order[k % 6];
                if skip != Some(cyl) {
                    v.fire(k as f64 * event, &firing(k as u64, cyl, if cyl <= 3 { 0 } else { 1 }, burn));
                }
                k += 1;
            }
            v.render(block, 1.0 / SR);
        }
        out
    }

    fn rms(x: &[[f32; 2]]) -> f64 {
        (x.iter().map(|s| (s[0] as f64).powi(2) + (s[1] as f64).powi(2)).sum::<f64>() / (2 * x.len()) as f64).sqrt()
    }

    /// The magnitude of `x`'s left channel at `hz` (one DFT bin).
    fn at_hz(x: &[[f32; 2]], hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, s) in x.iter().enumerate() {
            let w = 2.0 * PI * hz * n as f64 / SR;
            re += s[0] as f64 * w.cos();
            im += s[0] as f64 * w.sin();
        }
        (re * re + im * im).sqrt() / x.len() as f64
    }

    #[test]
    fn quiet_with_nothing_firing() {
        let mut v = Voice::new(SR, &[0, 0, 0, 0], Voicing::default());
        let mut out = vec![[0.0f32; 2]; 4800];
        v.render(&mut out, 1.0 / SR);
        assert!(out.iter().all(|s| s[0] == 0.0 && s[1] == 0.0), "no rpm, no firings: silence");
    }

    /// The firing frequency (rpm / 120 × cylinders) carries the sound: at 1200 RPM on six
    /// cylinders, 60 Hz stands well above the frequencies either side of it.
    #[test]
    fn the_firing_frequency_carries_the_sound() {
        let out = play(1200.0, 1.0, 1.0, None);
        let x = &out[24_000..];
        let f = at_hz(x, 60.0);
        for off in [37.0, 47.0, 73.0, 83.0] {
            assert!(f > 3.0 * at_hz(x, off), "60 Hz {f} against {off} Hz {}", at_hz(x, off));
        }
        assert!(out.iter().all(|s| s[0].abs() <= 1.0 && s[1].abs() <= 1.0 && s[0].is_finite()));
    }

    /// A cylinder that misses (no spark) puts half the firing frequency in: the beat a misfire
    /// gives an engine. 1 in 6 missing at 1200 RPM: the cycle's own 10 Hz rises.
    #[test]
    fn a_dead_cylinder_is_heard() {
        let even = play(1200.0, 1.0, 1.0, None);
        let miss = play(1200.0, 1.0, 1.0, Some(2));
        let (e, m) = (at_hz(&even[24_000..], 10.0), at_hz(&miss[24_000..], 10.0));
        assert!(m > 5.0 * e, "the cycle frequency with a dead cylinder {m} against all firing {e}");
    }

    /// A charge that burns is far louder than one that only blows down its air.
    #[test]
    fn burning_is_louder_than_motoring() {
        let (lit, cold) = (rms(&play(1500.0, 1.0, 0.5, None)[6000..]), rms(&play(1500.0, 0.0, 0.5, None)[6000..]));
        assert!(lit > 3.0 * cold, "burning {lit} against motoring {cold}");
        assert!(cold > 0.0);
    }

    #[test]
    fn the_same_firings_give_the_same_samples() {
        assert_eq!(play(900.0, 0.8, 0.2, None), play(900.0, 0.8, 0.2, None));
    }

    #[test]
    fn the_starter_whines_while_cranking() {
        let mut v = Voice::new(SR, &[0, 0, 0, 0], Voicing::default());
        v.set_ambient(Ambient { rpm: 200.0, throttle: 0.0, cranking: true });
        let mut out = vec![[0.0f32; 2]; 9600];
        v.render(&mut out, 1.0 / SR);
        // 200 RPM × 11 = 36.7 Hz at the pinion.
        assert!(rms(&out[4800..]) > 0.01, "{}", rms(&out[4800..]));
    }

    #[test]
    fn the_tap_takes_each_firing_once_and_starts_over_on_a_reset() {
        let log: Vec<Firing> = (1..=5).map(|i| firing(i * 100, 1, 0, 1.0)).collect();
        let mut tap = FiringTap::default();
        let mut out = Vec::new();
        assert!(!tap.take(log[..3].iter(), &mut out));
        assert_eq!(out.iter().map(|f| f.state).collect::<Vec<_>>(), [100, 200, 300]);
        out.clear();
        assert!(!tap.take(log.iter(), &mut out));
        assert_eq!(out.iter().map(|f| f.state).collect::<Vec<_>>(), [400, 500]);
        out.clear();
        assert!(!tap.take(log.iter(), &mut out));
        assert!(out.is_empty());
        // A rebuilt machine: the log starts again below the last state taken.
        let fresh = [firing(50, 1, 0, 1.0), firing(150, 2, 0, 1.0)];
        assert!(tap.take(fresh.iter(), &mut out));
        assert_eq!(out.iter().map(|f| f.state).collect::<Vec<_>>(), [50, 150]);
    }
}
