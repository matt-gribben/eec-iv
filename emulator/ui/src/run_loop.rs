//! Pacing for the run loop, free of GPUI types (the timer task itself lives in `app.rs`).
//!
//! Real time: the 8061 runs at 15 MHz with 3 clocks per machine state, so one state is 0.2 us
//! and 1x is 5,000,000 states per wall second (eec-run: `cpu.states * 3 / 15e6`).
//! The pacer turns measured wall time into a state budget; it never counts frames.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const STATES_PER_SEC: f64 = 5_000_000.0;
pub const SECS_PER_STATE: f64 = 1.0 / STATES_PER_SEC;
/// Interval between run-loop ticks.
pub const TICK: Duration = Duration::from_millis(16);
/// Wall time one tick may spend emulating (keeps the UI thread under ~12 ms per frame).
pub const FRAME_BUDGET: Duration = Duration::from_millis(10);
/// Most emulated time a paced speed may owe; anything more is dropped instead of caught up.
pub const MAX_LAG: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    X1,
    X10,
    Max,
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::X1, Speed::X10, Speed::Max];

    pub fn label(self) -> &'static str {
        match self {
            Speed::X1 => "1x",
            Speed::X10 => "10x",
            Speed::Max => "Max",
        }
    }

    /// Machine states per wall second, or `None` for "as fast as the frame budget allows".
    pub fn states_per_sec(self) -> Option<f64> {
        match self {
            Speed::X1 => Some(STATES_PER_SEC),
            Speed::X10 => Some(STATES_PER_SEC * 10.0),
            Speed::Max => None,
        }
    }

    pub fn parse(s: &str) -> Option<Speed> {
        match s.to_ascii_lowercase().as_str() {
            "1" | "1x" => Some(Speed::X1),
            "10" | "10x" => Some(Speed::X10),
            "max" => Some(Speed::Max),
            _ => None,
        }
    }
}

/// Converts wall time into a machine-state budget for paced speeds.
#[derive(Debug, Default)]
pub struct Pacer {
    /// States owed to the emulation (can dip below zero by part of an instruction).
    credit: f64,
}

impl Pacer {
    pub fn reset(&mut self) {
        self.credit = 0.0;
    }

    /// The budget for a tick that follows `dt` of wall time. `u64::MAX` at Max speed.
    pub fn budget(&mut self, speed: Speed, dt: Duration) -> u64 {
        let Some(rate) = speed.states_per_sec() else { return u64::MAX };
        self.credit = (self.credit + rate * dt.as_secs_f64()).min(rate * MAX_LAG.as_secs_f64());
        if self.credit <= 0.0 { 0 } else { self.credit as u64 }
    }

    /// Records the states a tick actually ran.
    pub fn consume(&mut self, speed: Speed, states: u64) {
        if speed.states_per_sec().is_some() {
            self.credit -= states as f64;
        }
    }
}

/// Effective speed (emulated time / wall time) over a sliding window.
#[derive(Debug, Default)]
pub struct SpeedMeter {
    samples: VecDeque<(Instant, u64)>,
}

impl SpeedMeter {
    pub const WINDOW: Duration = Duration::from_secs(1);

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn record(&mut self, now: Instant, total_states: u64) {
        if self.samples.back().is_some_and(|&(_, s)| total_states < s) {
            self.samples.clear(); // the machine was swapped under us
        }
        self.samples.push_back((now, total_states));
        while self.samples.len() > 2 && self.samples.front().is_some_and(|&(t, _)| now.duration_since(t) > Self::WINDOW) {
            self.samples.pop_front();
        }
    }

    /// Emulated seconds per wall second, once the window spans at least 100 ms.
    pub fn ratio(&self) -> Option<f64> {
        let (&(t0, s0), &(t1, s1)) = (self.samples.front()?, self.samples.back()?);
        let wall = t1.duration_since(t0).as_secs_f64();
        if wall < 0.1 {
            return None;
        }
        Some((s1 - s0) as f64 * SECS_PER_STATE / wall)
    }
}

/// Emulated time for a machine-state count, e.g. "12.345678 s".
pub fn emulated_time(states: u64) -> String {
    format!("{:.3} s", states as f64 * SECS_PER_STATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn one_x_is_five_million_states_per_second() {
        let mut p = Pacer::default();
        let b = p.budget(Speed::X1, 16 * MS);
        assert_eq!(b, 80_000);
        p.consume(Speed::X1, b);
        assert_eq!(p.budget(Speed::X10, 16 * MS), 800_000);
    }

    #[test]
    fn overshoot_carries_into_the_next_tick() {
        let mut p = Pacer::default();
        let b = p.budget(Speed::X1, 10 * MS);
        p.consume(Speed::X1, b + 30); // the last instruction ran past the budget
        assert_eq!(p.budget(Speed::X1, 10 * MS), 50_000 - 30);
    }

    #[test]
    fn debt_is_capped_so_a_slow_host_does_not_spiral() {
        let mut p = Pacer::default();
        // The host only manages a fraction of 10x for a long time.
        for _ in 0..1000 {
            let _ = p.budget(Speed::X10, 16 * MS);
            p.consume(Speed::X10, 1000);
        }
        let cap = (STATES_PER_SEC * 10.0 * MAX_LAG.as_secs_f64()) as u64;
        assert!(p.budget(Speed::X10, 16 * MS) <= cap);
        // A long pause owes nothing beyond the cap either.
        let mut p = Pacer::default();
        assert_eq!(p.budget(Speed::X1, Duration::from_secs(30)), (STATES_PER_SEC * 0.1) as u64);
    }

    #[test]
    fn max_has_no_state_budget() {
        let mut p = Pacer::default();
        assert_eq!(p.budget(Speed::Max, MS), u64::MAX);
        p.consume(Speed::Max, 123);
        assert_eq!(p.budget(Speed::X1, Duration::ZERO), 0);
    }

    #[test]
    fn meter_measures_emulated_over_wall_time() {
        let mut m = SpeedMeter::default();
        let t = Instant::now();
        assert_eq!(m.ratio(), None);
        for i in 0..=50u32 {
            // 5,000 states per 20 ms = 250,000 states/s = 0.05x
            m.record(t + 20 * i * MS, 5_000 * i as u64);
        }
        let r = m.ratio().unwrap();
        assert!((r - 0.05).abs() < 1e-9, "ratio {r}");
        // The window slides: only about a second of samples are kept.
        assert!(m.samples.len() <= 52 && m.samples.len() >= 50);
        for i in 51..=200u32 {
            m.record(t + 20 * i * MS, 250_000 * i as u64);
        }
        assert!(m.samples.len() <= 52);
        assert!((m.ratio().unwrap() - 2.5).abs() < 1e-9);
    }

    #[test]
    fn meter_restarts_when_states_go_backwards() {
        let mut m = SpeedMeter::default();
        let t = Instant::now();
        m.record(t, 1_000_000);
        m.record(t + 500 * MS, 2_000_000);
        m.record(t + 600 * MS, 10);
        assert_eq!(m.ratio(), None);
    }

    #[test]
    fn speed_parse_and_time_format() {
        assert_eq!(Speed::parse("MAX"), Some(Speed::Max));
        assert_eq!(Speed::parse("10x"), Some(Speed::X10));
        assert_eq!(Speed::parse("fast"), None);
        assert_eq!(emulated_time(5_000_000), "1.000 s");
        assert_eq!(emulated_time(5_000_000 + 2_500), "1.000 s");
        assert_eq!(emulated_time(5_000_000 + 5_000), "1.001 s");
    }
}
