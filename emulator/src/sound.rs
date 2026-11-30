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
//! - Each firing opens its exhaust valve [`Voicing::evo_atdc`] after top dead centre, timed at
//!   the crank speed of its spark ([`Firing::rpm`]); a crank that comes to rest first never
//!   opens it ([`Voice::set_ambient`] drops the pulse). The valve blows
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
//! - Cranking: the plant's crank speed is a mean, but a real one slows into every compression
//!   stroke and runs on after it, and the starter's current rises and falls with it. The voice
//!   keeps its own crank angle and puts that ripple in: a low labouring thump each compression,
//!   the motor's growl (its own turns a second and their harmonics, with the commutator's grit),
//!   and the pinion grinding on the ring gear (noise rippled at the ring gear's teeth a second,
//!   a texture, not a tone), each as loud as the starter is working ([`Ambient::starter_load`],
//!   from the plant's starter), all heard through the engine bay (a low pass). The solenoid
//!   clacks and the pinion thunks home on engagement; on release the solenoid clacks and the
//!   motor coasts down.
//! - The overrun: a charge that does not burn (the fuel cut) leaves its cylinder at about the
//!   manifold's pressure, under the pipe's when the throttle is shut, so when its exhaust valve
//!   opens the pipe's gas rushes back in: a suction pulse, as big as [`Voicing::suction`] times
//!   the share of the cylinder left unfilled (INFERENCE: the gap between the pipe's pressure and
//!   the cylinder's at EVO, about 1 bar against a quarter on a closed-throttle overrun, of the
//!   order of an idle blowdown's). This is the overrun's beat: a smooth dip, with no click or
//!   turbulence of its own.
//! - Motoring: a cylinder turned over with no firing heard still pumps its air out through the
//!   exhaust, as a faint pulse ([`Voicing::unburned`]): the chuff of cranking before the first
//!   spark, and of an engine coasting to rest after the key goes off.
//! - Afterfire: a firing whose blowdown lit an unburned slug in its pipe
//!   ([`Firing::afterfire`], the plant's [`crate::defs::ExhaustDef`]) adds a crack at the
//!   blowdown's time in its bank: a burst of broadband noise rising in [`Voicing::crack_ms`] and
//!   gone in a few times that, over a low thump of [`Voicing::thump_ms`], as loud as
//!   [`Voicing::afterfire_level`] times the square root of its heat as a share of a full charge's
//!   (a pressure from an energy): the thump through the bank's pipe and muffler as the pulses
//!   go, the burst past the muffler (it burns down the pipe, near the tail).
//!
//! UNKNOWN: no engine file gives its exhaust (pipe lengths, muffler), so every engine gets
//! [`Voicing::default`]. A `[sound]` section in the engine file is the place for it.
//!
//! Determinism: the noise is a fixed xorshift sequence, so the same firings and the same calls
//! give the same samples.

use std::collections::VecDeque;
use std::f64::consts::PI;

use crate::engine::{EngineSim, Firing};

/// The voice's sound design: an exhaust and an intake, not any vehicle's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voicing {
    /// Crank degrees from top dead centre to the exhaust valve opening.
    pub evo_atdc: f64,
    /// Crank degrees the blowdown pulse takes to rise to its peak.
    pub blowdown_deg: f64,
    /// A charge that did not burn blows down this share of a burned one's pulse.
    pub unburned: f64,
    /// An unburned charge's suction pulse for a cylinder left empty (fill 0); it shrinks with
    /// the fill.
    pub suction: f64,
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
    /// The starter motor's turns per crank turn (the ring gear over the pinion, times a
    /// reduction starter's planetary gears), and the flywheel ring gear's teeth.
    pub starter_ratio: f64,
    pub ring_teeth: f64,
    /// How far the crank's speed swings either side of its mean over a compression while the
    /// starter drags it round (a share of the mean).
    pub compression_ripple: f64,
    /// The starter's level.
    pub starter_level: f64,
    /// The gain before the soft limiter.
    pub drive: f64,
    /// An afterfire's crack: its level for a slug holding a full charge's fuel heat, the noise
    /// burst's rise and the thump's rise, ms.
    pub afterfire_level: f64,
    pub crack_ms: f64,
    pub thump_ms: f64,
}

impl Default for Voicing {
    fn default() -> Self {
        Voicing {
            evo_atdc: 130.0,
            blowdown_deg: 40.0,
            unburned: 0.12,
            suction: 0.15,
            pipe_m: [1.9, 2.05],
            runner_m: (0.45, 0.09),
            exhaust_sound_ms: 550.0,
            reflection: -0.55,
            loop_lowpass: 0.45,
            muffler_hz: 1100.0,
            intake_hz: 520.0,
            intake_level: 0.05,
            // INFERENCE: a gear-reduction starter, as was usual by the mid 1990s: about 11:1 at
            // the pinion and 4:1 in its planetary gears; its growl is near 150 Hz at cranking speed.
            starter_ratio: 45.0,
            ring_teeth: 135.0,
            compression_ripple: 0.3,
            starter_level: 0.08,
            drive: 1.6,
            afterfire_level: 2.5,
            crack_ms: 0.6,
            thump_ms: 3.0,
        }
    }
}

/// What the voice hears besides the firings: set before each [`Voice::render`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambient {
    pub rpm: f64,
    /// Throttle opening, 0-1.
    pub throttle: f64,
    /// The starter turns with the crank (cranking, or the key held in Start).
    pub starter: bool,
    /// The starter's torque as a share of its stall torque: how hard it is working, 0-1.
    pub starter_load: f64,
    /// The plant's clock at this reading, engine seconds (the voice clock's units).
    pub at_s: f64,
}

impl Ambient {
    /// The plant's speed, throttle and mode.
    pub fn of(e: &EngineSim) -> Ambient {
        Ambient {
            rpm: e.state.rpm,
            throttle: e.ctl.throttle.clamp(0.0, 1.0),
            starter: e.starter_engaged(),
            starter_load: e.starter_load().clamp(0.0, 1.0),
            at_s: e.clock_s(),
        }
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

    #[cfg(test)]
    fn highpass(sr: f64, hz: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * (hz / sr).min(0.45);
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        Biquad { b: [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - al) / a0], ..Biquad::default() }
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
    /// Rise time to the peak, seconds (an afterfire: its thump's).
    tau: f64,
    /// An afterfire's crack, not a blowdown.
    crack: bool,
    /// An unburned charge's suction: the body alone, no click or turbulence.
    smooth: bool,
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

/// The starter, and the crank as it drags it round.
#[derive(Clone, Debug)]
struct Cranking {
    /// The crank's place in cylinder events: the fraction is the way from one compression's top
    /// dead centre to the next.
    events: f64,
    /// The starter's level now (rising on engagement, falling on release), and whether it was
    /// engaged at the last sample.
    level: f64,
    engaged: bool,
    /// Seconds since the latest engagement and release (the clunk and the clack); large at rest.
    since_on: f64,
    since_off: f64,
    /// The motor coasting after release, 0-1, and its turns a second.
    coast: f64,
    motor_hz: f64,
    mesh_phase: f64,
    motor_phase: f64,
    labour: Biquad,
    growl: Biquad,
    grind: Biquad,
    clack: Biquad,
    /// The engine bay between the starter and the listener.
    bay: [Biquad; 2],
}

impl Cranking {
    fn new(sr: f64) -> Cranking {
        Cranking {
            events: 0.0,
            level: 0.0,
            engaged: false,
            since_on: 1e3,
            since_off: 1e3,
            coast: 0.0,
            motor_hz: 0.0,
            mesh_phase: 0.0,
            motor_phase: 0.0,
            labour: Biquad::lowpass(sr, 120.0, 0.9),
            growl: Biquad::lowpass(sr, 450.0, 0.8),
            grind: Biquad::lowpass(sr, 900.0, 0.7),
            clack: Biquad::bandpass(sr, 1300.0, 1.0),
            bay: [Biquad::lowpass(sr, 1100.0, 0.707), Biquad::lowpass(sr, 1600.0, 0.6)],
        }
    }
}

/// How far the starter's current swings about its mean over a compression (a share of it).
const CURRENT_SWING: f64 = 0.85;
/// A motoring puff is due once no firing has been heard for this many cylinder events.
const MOTORING_GAP: f64 = 1.5;
/// The air a motoring cylinder pumps out, as a share of a full charge (INFERENCE: cranking with
/// the throttle shut and the idle valve open fills a cylinder well; a coasting engine less).
const MOTORING_FILL: f64 = 0.7;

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

    crank: Cranking,
    /// Each cylinder's bank (index = cylinder − 1).
    bank_of: Vec<u8>,
    /// The voice-clock time of the newest firing heard (its spark).
    last_fire: f64,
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

            crank: Cranking::new(sr),
            bank_of: bank_of.to_vec(),
            last_fire: f64::NEG_INFINITY,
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
        self.last_fire = f64::NEG_INFINITY;
    }

    /// With the crank at rest, the exhaust strokes still waiting past this reading's time are
    /// dropped: the crank never reached their valves' opening.
    pub fn set_ambient(&mut self, a: Ambient) {
        if a.rpm <= 0.0 {
            self.pending.retain(|p| p.at <= a.at_s);
        }
        self.ambient = a;
    }

    /// Hears a firing whose spark came at `t` engine seconds.
    pub fn fire(&mut self, t: f64, f: &Firing) {
        self.last_fire = self.last_fire.max(t);
        let (fill, burn) = (f.fill.clamp(0.0, 3.0), f.burn.clamp(0.0, 1.0));
        let suction = self.v.suction * (1.0 - fill).max(0.0) * (1.0 - burn);
        let amp = fill * (self.v.unburned + (1.0 - self.v.unburned) * burn);
        let at = (f.cylinder, f.advance_deg, f.rpm);
        self.pulse(t, at, amp, false);
        if suction > 0.0 {
            self.queue(t, at, -suction, false, true);
        }
        if f.afterfire > 0.0 {
            self.pulse(t, at, self.v.afterfire_level * f.afterfire.min(4.0).sqrt(), true);
        }
    }

    /// Queues a cylinder's blowdown pulse (or, `crack`, the afterfire it lights): `at` is the
    /// cylinder, the degrees from `t` to its top dead centre, and the crank speed (rpm) the angle
    /// to its exhaust valve is turned at.
    fn pulse(&mut self, t: f64, at: (u8, f64, f64), amp: f64, crack: bool) {
        self.queue(t, at, amp, crack, false);
    }

    /// As [`Self::pulse`], `smooth` for a suction's body alone.
    fn queue(&mut self, t: f64, (cylinder, advance_deg, rpm): (u8, f64, f64), amp: f64, crack: bool, smooth: bool) {
        let rpm = rpm.max(50.0);
        let deg_s = 1.0 / (6.0 * rpm);
        let ix = cylinder.saturating_sub(1) as usize;
        let runner = self.runner_s.get(ix).copied().unwrap_or(0.0);
        let at = t + (advance_deg + self.v.evo_atdc) * deg_s + runner;
        let tau = if crack { self.v.thump_ms * 1e-3 } else { (self.v.blowdown_deg * deg_s).clamp(TAU_RANGE.0, TAU_RANGE.1) };
        let bank = self.bank_of.get(ix).map_or(0, |&b| b as usize).min(self.banks - 1);
        let p = Pulse { at, bank, amp, tau, crack, smooth };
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
        let smooth = 1.0 - (-dt / 0.02).exp();
        for s in out.iter_mut() {
            let starter = self.crank_sample(dt);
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
            // An afterfire's burst is heard past the muffler: it burns down the pipe.
            let mut crack = [0.0f64; 2];
            let mut i = 0;
            while i < self.active.len() {
                let p = self.active[i];
                let age = self.clock - p.at;
                if age > PULSE_LIFE * p.tau {
                    self.active.swap_remove(i);
                    continue;
                }
                let x = age / p.tau;
                if p.crack {
                    let c = age / (self.v.crack_ms * 1e-3);
                    let burst = if c < 20.0 { c * (1.0 - c).exp() * self.noise() } else { 0.0 };
                    crack[p.bank] += p.amp * 0.35 * burst;
                    bank_in[p.bank] += p.amp * 0.6 * x * (1.0 - x).exp();
                    i += 1;
                    continue;
                }
                let body = x * (1.0 - x).exp();
                if p.smooth {
                    bank_in[p.bank] += p.amp * body;
                    i += 1;
                    continue;
                }
                let c = age / CLICK_TAU;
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
            let (cl, cr) = if self.banks == 2 { (0.7 * crack[0] + 0.3 * crack[1], 0.3 * crack[0] + 0.7 * crack[1]) } else { (crack[0], crack[0]) };
            self.intake_now += smooth * (intake_target - self.intake_now);
            let n = self.noise();
            let intake = self.intake.run(n) * self.intake_now;

            for (ch, x) in [l, r].into_iter().enumerate() {
                let first = self.muffler[ch][0].run(x);
                let m = self.muffler[ch][1].run(first);
                // DC blocker: y = x − x₁ + R·y₁, corner about 20 Hz.
                let (x1, y1) = self.dc[ch];
                let y = m - x1 + (1.0 - 2.0 * PI * 20.0 / self.sr) * y1;
                self.dc[ch] = (m, y);
                let pop = if ch == 0 { cl } else { cr };
                s[ch] = ((y + pop + intake + starter) * self.v.drive).tanh() as f32;
            }
            self.clock += step;
        }
    }

    /// One sample of the starter and the crank it drags round: the crank angle moves on (a
    /// motoring puff at each top dead centre with no firing heard), and the starter's sound.
    fn crank_sample(&mut self, dt: f64) -> f64 {
        let a = self.ambient;
        let v = self.v;
        let n_cyl = self.bank_of.len().max(1) as f64;
        // Over each compression the crank slows towards top dead centre and runs on after it;
        // the starter's current peaks with the compression.
        let shape = 0.5 + 0.5 * (2.0 * PI * self.crank.events.fract()).cos();
        let ripple = if a.starter { v.compression_ripple } else { 0.05 };
        let crank_hz = (a.rpm / 60.0 * (1.0 + ripple * (1.0 - 2.0 * shape))).max(0.0);
        let was = self.crank.events.floor();
        self.crank.events += crank_hz * n_cyl / 2.0 * dt;
        if self.crank.events.floor() > was && a.rpm > 30.0 {
            let event_s = 120.0 / (a.rpm * n_cyl);
            if self.clock - self.last_fire > MOTORING_GAP * event_s {
                let cyl = (self.crank.events.floor() as usize % self.bank_of.len().max(1)) as u8 + 1;
                self.pulse(self.clock, (cyl, 0.0, a.rpm), MOTORING_FILL * v.unburned, false);
            }
        }
        // Engagement and release.
        let c = &mut self.crank;
        if a.starter && !c.engaged {
            c.since_on = 0.0;
        } else if !a.starter && c.engaged {
            c.since_off = 0.0;
            c.coast = c.level;
        }
        c.engaged = a.starter;
        let tau = if a.starter { 0.015 } else { 0.03 };
        c.level += (if a.starter { 1.0 } else { 0.0 } - c.level) * (1.0 - (-dt / tau).exp());
        c.coast *= (-dt / 0.25).exp();
        c.motor_hz = if a.starter { crank_hz * v.starter_ratio } else { c.motor_hz * (-dt / 0.5).exp() };
        c.since_on += dt;
        c.since_off += dt;
        if c.level < 1e-4 && c.coast < 1e-4 && c.since_on > 0.2 && c.since_off > 0.2 {
            return 0.0;
        }
        // The motor's current: about its mean (how hard the starter works on the whole), swinging
        // with each compression, most of it at top dead centre and little just after.
        let current = (0.4 + 0.6 * a.starter_load) * (1.0 + CURRENT_SWING * (2.0 * shape * shape - 1.0)).max(0.0);
        c.mesh_phase = (c.mesh_phase + crank_hz * v.ring_teeth * dt).fract();
        c.motor_phase = (c.motor_phase + c.motor_hz * dt).fract();
        let (n1, n2, n3, n4) = (self.noise(), self.noise(), self.noise(), self.noise());
        let c = &mut self.crank;
        // The motor: a sawtooth at its turns a second (its harmonics are the armature's poles
        // and bars) with the brushes' grit, low passed.
        let saw = 2.0 * c.motor_phase - 1.0;
        let growl = c.growl.run(saw + 0.6 * n1) * (0.2 * c.coast + current * c.level);
        // The pinion on the ring gear: noise rippled at the mesh rate.
        let grind = c.grind.run(n2 * (0.6 + 0.4 * (2.0 * PI * c.mesh_phase).sin())) * (0.1 + current) * c.level;
        let labour = c.labour.run(n3) * current * c.level * 1.4;
        let thunk = if c.since_on < 0.3 { 0.6 * (2.0 * PI * 80.0 * c.since_on).sin() * (-c.since_on / 0.05).exp() } else { 0.0 };
        let clack_env = 0.6 * (-c.since_on / 0.006).exp() + 0.4 * (-c.since_off / 0.006).exp();
        let clack = c.clack.run(n4) * clack_env * 3.0;
        let first = c.bay[0].run(1.8 * growl + 1.4 * grind + labour + clack);
        let bay = c.bay[1].run(first);
        v.starter_level * (bay + thunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    fn firing(state: u64, cylinder: u8, bank: u8, burn: f64) -> Firing {
        Firing { state, cylinder, bank, advance_deg: 15.0, rpm: 1200.0, fill: 0.3, burn, afterfire: 0.0 }
    }

    /// `seconds` of a 6-cylinder engine (banks 1-3, 4-6) at `rpm`, every cylinder firing with
    /// `burn` in the firing order 1-4-2-5-3-6, rendered in 10 ms blocks.
    fn play(rpm: f64, burn: f64, seconds: f64, skip: Option<u8>) -> Vec<[f32; 2]> {
        let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
        v.set_ambient(Ambient { rpm, throttle: 0.1, ..Ambient::default() });
        let event = 120.0 / rpm / 6.0;
        let order = [1u8, 4, 2, 5, 3, 6];
        let mut out = vec![[0.0f32; 2]; (seconds * SR) as usize];
        let mut k = 0usize;
        for block in out.chunks_mut(480) {
            let end = v.clock() + block.len() as f64 / SR;
            while (k as f64) * event < end {
                let cyl = order[k % 6];
                if skip != Some(cyl) {
                    let f = Firing { rpm, ..firing(k as u64, cyl, if cyl <= 3 { 0 } else { 1 }, burn) };
                    v.fire(k as f64 * event, &f);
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
        v.set_ambient(Ambient { rpm: 200.0, throttle: 0.0, starter: true, starter_load: 0.6, ..Ambient::default() });
        let mut out = vec![[0.0f32; 2]; 9600];
        v.render(&mut out, 1.0 / SR);
        // 200 RPM × 11 = 36.7 Hz at the pinion.
        assert!(rms(&out[4800..]) > 0.01, "{}", rms(&out[4800..]));
    }

    /// The loudness of `x` in 5 ms windows (a datalogger's view of the sound's beat), and its
    /// magnitude at `hz` against the frequencies either side.
    fn beat(x: &[[f32; 2]], hz: f64) -> (f64, f64) {
        let w = (SR * 0.005) as usize;
        let env: Vec<f64> = x.chunks(w).map(rms).collect();
        let mean = env.iter().sum::<f64>() / env.len() as f64;
        let at = |f: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, e) in env.iter().enumerate() {
                let ph = 2.0 * PI * f * n as f64 * 0.005;
                re += (e - mean) * ph.cos();
                im += (e - mean) * ph.sin();
            }
            (re * re + im * im).sqrt()
        };
        (at(hz), at(hz * 0.62).max(at(hz * 1.43)))
    }

    /// Cranking at 200 RPM on six cylinders: the starter labours through 10 compressions a
    /// second, and the sound beats at 10 Hz (with no firing yet, the chuffs beat with it).
    #[test]
    fn cranking_beats_with_each_compression() {
        let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
        v.set_ambient(Ambient { rpm: 200.0, throttle: 0.0, starter: true, starter_load: 0.6, ..Ambient::default() });
        let mut out = vec![[0.0f32; 2]; (2.0 * SR) as usize];
        v.render(&mut out, 1.0 / SR);
        let (on, off) = beat(&out[(0.5 * SR) as usize..], 10.0);
        assert!(on > 4.0 * off, "10 Hz {on} against {off}");
    }

    /// The starter engages with a clunk and, let go, falls silent within a second as its motor
    /// coasts down (the crank stopped).
    #[test]
    fn the_starter_engages_and_coasts_down() {
        let mut v = Voice::new(SR, &[0, 0, 0, 0], Voicing::default());
        v.set_ambient(Ambient { rpm: 0.0, throttle: 0.0, starter: true, starter_load: 1.0, ..Ambient::default() });
        let mut clunk = vec![[0.0f32; 2]; (0.05 * SR) as usize];
        v.render(&mut clunk, 1.0 / SR);
        assert!(rms(&clunk) > 0.005, "the clunk at rest: {}", rms(&clunk));
        v.set_ambient(Ambient { rpm: 0.0, ..Ambient::default() });
        let mut after = vec![[0.0f32; 2]; (1.5 * SR) as usize];
        v.render(&mut after, 1.0 / SR);
        let tail = rms(&after[(1.2 * SR) as usize..]);
        assert!(tail < 1e-3, "quiet after: {tail}");
    }

    /// An engine turning with nothing firing (coasting to rest after the key went off) still
    /// pumps its air out: a beat at its cylinder events (300 RPM on four cylinders, 10 Hz).
    #[test]
    fn a_coasting_engine_chuffs() {
        let mut v = Voice::new(SR, &[0, 0, 0, 0], Voicing::default());
        v.set_ambient(Ambient { rpm: 300.0, ..Ambient::default() });
        let mut out = vec![[0.0f32; 2]; (2.0 * SR) as usize];
        v.render(&mut out, 1.0 / SR);
        let (on, off) = beat(&out[(0.5 * SR) as usize..], 10.0);
        assert!(rms(&out) > 1e-3 && on > 4.0 * off, "{} at 10 Hz {on} against {off}", rms(&out));
    }

    /// Cranking is a low growl and thump, not a whine: little above 300 Hz and almost nothing
    /// above 1.2 kHz, but enough between 150 and 600 Hz to be heard on small speakers.
    #[test]
    fn cranking_sits_low() {
        let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
        v.set_ambient(Ambient { rpm: 200.0, throttle: 0.0, starter: true, starter_load: 0.6, ..Ambient::default() });
        let mut out = vec![[0.0f32; 2]; (1.5 * SR) as usize];
        v.render(&mut out, 1.0 / SR);
        let x: Vec<f64> = out[(0.5 * SR) as usize..].iter().map(|s| s[0] as f64).collect();
        let power = |y: &[f64]| y.iter().map(|v| v * v).sum::<f64>();
        let mut hp = Biquad::highpass(SR, 1200.0, 0.707);
        let high: Vec<f64> = x.iter().map(|&v| hp.run(v)).collect();
        let mut bp = Biquad::bandpass(SR, 300.0, 0.6);
        let mid: Vec<f64> = x.iter().map(|&v| bp.run(v)).collect();
        let mut hp300 = Biquad::highpass(SR, 300.0, 0.707);
        let upper: Vec<f64> = x.iter().map(|&v| hp300.run(v)).collect();
        let all = power(&x);
        assert!(power(&high) < 0.05 * all, "above 1.2 kHz: {:.3}", power(&high) / all);
        // The squeal this replaced (a pure gear tone near 450 Hz) put about 80 % up here.
        assert!(power(&upper) < 0.25 * all, "above 300 Hz: {:.3}", power(&upper) / all);
        assert!(power(&mid) > 0.1 * all, "150-600 Hz: {:.3}", power(&mid) / all);
    }

    /// `seconds` of a 6-cylinder engine at `rpm` with ambient `a`, every cylinder's charge at
    /// `fill` burning `burn`, with voicing `v`.
    fn scene(rpm: f64, a: Ambient, fill: f64, burn: f64, v: Voicing) -> Vec<[f32; 2]> {
        let mut voice = Voice::new(SR, &[0, 0, 0, 1, 1, 1], v);
        voice.set_ambient(Ambient { rpm, ..a });
        let period = 120.0 / rpm / 6.0;
        let n = (0.6 / period) as u64;
        for k in 0..n {
            let mut f = firing(k, [1u8, 4, 2, 5, 3, 6][k as usize % 6], 0, burn);
            f.bank = if f.cylinder > 3 { 1 } else { 0 };
            f.fill = fill;
            f.rpm = rpm;
            voice.fire(k as f64 * period, &f);
        }
        let mut out = vec![[0.0f32; 2]; (SR * 0.6) as usize];
        voice.render(&mut out, 1.0 / SR);
        out[(SR * 0.2) as usize..].to_vec()
    }

    /// The overrun is heard (in gear at 3000 rpm, the throttle shut and the fuel cut): the
    /// suction pulses carry it at more than a third of a warm idle's level and under it, as a beat
    /// with no noise of its own; the old voicing (no suction) left only the faint motoring pulses.
    #[test]
    fn the_overrun_is_heard() {
        let closed = Ambient { throttle: 0.0, ..Ambient::default() };
        let now = rms(&scene(3000.0, closed, 0.25, 0.0, Voicing::default()));
        let before = rms(&scene(3000.0, closed, 0.25, 0.0, Voicing { suction: 0.0, ..Voicing::default() }));
        let at_idle = rms(&scene(750.0, closed, 0.3, 1.0, Voicing::default()));
        eprintln!("overrun {now:.4} (the old voicing {before:.4}), idle {at_idle:.4}");
        assert!(now > 0.35 * at_idle && now < at_idle && now > 2.0 * before, "overrun {now} against idle {at_idle}, the old voicing {before}");
    }

    /// A coasting spark at 100 rpm opens its exhaust valve about 0.24 s later (the 145 degrees to
    /// EVO at that speed). The pulse is heard if the crank turns on, and dropped if the crank comes
    /// to rest first: a stopped crank never opens the valve.
    #[test]
    fn a_crank_that_stops_first_never_opens_the_valve() {
        let run = |stops: bool| {
            let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
            v.set_ambient(Ambient { rpm: 100.0, ..Ambient::default() });
            v.fire(0.0, &Firing { rpm: 100.0, fill: 0.5, burn: 1.0, ..firing(1, 1, 0, 1.0) });
            if stops {
                v.set_ambient(Ambient { rpm: 0.0, at_s: 0.05, ..Ambient::default() });
            }
            let mut out = vec![[0.0f32; 2]; (SR * 0.6) as usize];
            v.render(&mut out, 1.0 / SR);
            rms(&out[(SR * 0.2) as usize..])
        };
        let (turning, stopped) = (run(false), run(true));
        assert!(turning > 1e-3, "heard while the crank turns: {turning}");
        assert!(stopped < turning / 100.0, "dropped when it stops first: {stopped} against {turning}");
    }

    #[test]
    fn an_afterfire_cracks() {
        // Two 6-cylinder runs at 3000 rpm, the second with one afterfire lit at 0.2 s: the crack
        // is heard as broadband energy (above 3 kHz) that the plain run does not have, and as a
        // louder peak.
        let run = |pop: bool| {
            let mut v = Voice::new(SR, &[0, 0, 0, 1, 1, 1], Voicing::default());
            v.set_ambient(Ambient { rpm: 3000.0, throttle: 0.1, ..Ambient::default() });
            let mut out = vec![[0.0f32; 2]; (SR * 0.4) as usize];
            for k in 0..60u64 {
                let t = k as f64 * 0.02 / 3.0;
                let mut f = firing(k, [1u8, 4, 2, 5, 3, 6][k as usize % 6], 0, 1.0);
                f.bank = if f.cylinder > 3 { 1 } else { 0 };
                f.rpm = 3000.0;
                if pop && k == 30 {
                    f.afterfire = 1.0;
                }
                v.fire(t, &f);
            }
            v.render(&mut out, 1.0 / SR);
            out
        };
        let (plain, popped) = (run(false), run(true));
        let peak = |x: &[[f32; 2]]| x.iter().map(|s| s[0].abs().max(s[1].abs())).fold(0.0f32, f32::max);
        // Broadband energy in the 30 ms after the crack's blowdown (the firing at 0.2 s, its
        // exhaust valve 145 degrees later at 3000 rpm), over the mechanical noise's floor.
        let at = |t: f64| (t * SR) as usize;
        let hf = |x: &[[f32; 2]]| x[at(0.2)..at(0.23)].windows(2).map(|w| ((w[1][0] - w[0][0]) as f64).powi(2)).sum::<f64>();
        assert!(peak(&popped) > 1.2 * peak(&plain), "louder: {} against {}", peak(&popped), peak(&plain));
        assert!(hf(&popped) > 3.0 * hf(&plain), "broadband: {} against {}", hf(&popped), hf(&plain));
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
