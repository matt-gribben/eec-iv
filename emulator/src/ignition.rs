//! Crank angle, engine geometry and the ignition module the engine simulator drives.
//!
//! The crank is one continuous angle over the engine cycle (cumulative degrees; 0 is cylinder 1
//! at TDC on compression). The PIP edges are its clock: each is scheduled once, from the RPM of
//! the moment, and when RPM changes the time left to the next one is rescaled, so the angle stays
//! continuous and HSI captures carry exact timer tags. Any other event "at crank angle θ" (a spark,
//! the EDIS SAW read point, the 36-1 gap) is timed from the same reference.
//!
//! The ignition models turn the module's spark output (SPOUT for TFI) into coil firings
//! ([`SparkEvent`]) and drive PIP and IDM back to the module. They write into an [`IgnOut`]
//! buffer instead of the peripherals, so they can be tested without a CPU.
//!
//! Research: `research/05-hardware-io/engine-sim-a9l.md` §5.5 (TFI decode),
//! `research/05-hardware-io/edis.md` (EDIS), `emulator/docs/plans/ignition-edis.md` (the plan).

use crate::periph::{HsoPinRecord, STATES_PER_SECOND};

const SPS: f64 = STATES_PER_SECOND as f64;

// ------------------------------------------------------------------------------ geometry

/// Cylinders, firing order, banks and swept volume.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineGeometry {
    /// Firing order, cylinder numbers from 1. Its length is the cylinder count.
    pub firing_order: Vec<u8>,
    /// Bank of each cylinder (index = cylinder number − 1), from 0.
    pub bank_of: Vec<u8>,
    /// Swept volume, litres.
    pub displacement_l: f64,
}

impl EngineGeometry {
    /// The A9L engine: Ford 5.0 HO V8, firing order 1-3-7-2-6-5-4-8 (FACT: the DAI EDIS-8 pairs
    /// 1&6, 3&5, 7&4, 2&8 are this order), cylinders 1-4 on bank 1 and 5-8 on bank 2, 4.94 L.
    pub fn v8_a9l() -> EngineGeometry {
        EngineGeometry { firing_order: vec![1, 3, 7, 2, 6, 5, 4, 8], bank_of: vec![0, 0, 0, 0, 1, 1, 1, 1], displacement_l: 4.94 }
    }

    /// The usual Ford geometry for `cylinders` (4, 6 or 8) at `displacement_l`:
    /// - 4: 1-3-4-2, one bank (INFERENCE: standard Ford inline-4 order);
    /// - 6: 1-4-2-5-3-6, cylinders 1-3 and 4-6 (INFERENCE: Cologne V6 order; unchecked for the
    ///   BOA 2.9 24V);
    /// - 8: [`EngineGeometry::v8_a9l`]'s order and banks.
    pub fn standard(cylinders: u8, displacement_l: f64) -> Option<EngineGeometry> {
        let (firing_order, bank_of) = match cylinders {
            4 => (vec![1, 3, 4, 2], vec![0; 4]),
            6 => (vec![1, 4, 2, 5, 3, 6], vec![0, 0, 0, 1, 1, 1]),
            8 => {
                let g = EngineGeometry::v8_a9l();
                (g.firing_order, g.bank_of)
            }
            _ => return None,
        };
        Some(EngineGeometry { firing_order, bank_of, displacement_l })
    }

    pub fn cylinders(&self) -> u8 {
        self.firing_order.len() as u8
    }

    /// 1 or 2.
    pub fn banks(&self) -> usize {
        self.bank_of.iter().copied().max().map_or(1, |b| b as usize + 1)
    }

    /// Crank degrees between cylinder events (TDCs in firing order): 720 / N.
    pub fn event_deg(&self) -> f64 {
        720.0 / self.cylinders() as f64
    }

    /// PIP pulses per crank revolution: one per cylinder event, N / 2.
    pub fn pips_per_rev(&self) -> f64 {
        self.cylinders() as f64 / 2.0
    }

    /// PIP pulses per engine cycle (720°): N.
    pub fn pips_per_cycle(&self) -> u32 {
        self.cylinders() as u32
    }

    /// The cylinder of cylinder event `k` (cumulative; event 0 is cylinder 1).
    pub fn cyl_of_event(&self, k: u64) -> u8 {
        self.firing_order[(k % self.firing_order.len() as u64) as usize]
    }

    /// Crank angle (cumulative degrees) of the TDC of event `k`.
    pub fn tdc(&self, k: u64) -> f64 {
        k as f64 * self.event_deg()
    }

    /// The bank of cylinder `cyl` (from 1).
    pub fn bank(&self, cyl: u8) -> usize {
        self.bank_of.get(cyl as usize - 1).map_or(0, |&b| b as usize)
    }
}

// ------------------------------------------------------------------------------ outputs

/// An ignition module output line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// Profile Ignition Pickup, to the module.
    Pip,
    /// Ignition Diagnostic Monitor, to the module.
    Idm,
}

/// One coil firing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparkEvent {
    /// Machine state of the spark.
    pub state: u64,
    /// The cylinder on compression (from 1).
    pub cyl: u8,
    /// The cylinder the same coil fires on its exhaust stroke (wasted spark), if any.
    pub partner: Option<u8>,
    /// Coil index from 0 (A = 0).
    pub coil: u8,
    /// Advance it fired at, degrees BTDC.
    pub adv_deg: f64,
    /// Sparks in the event (more than 1 with multi-spark).
    pub sparks: u8,
    /// Fired on the module's limp-home timing (LOS).
    pub los: bool,
}

/// What a model step produced: HSI edges for the module (state, line, level) and coil firings.
#[derive(Clone, Debug, Default)]
pub struct IgnOut {
    pub edges: Vec<(u64, Line, bool)>,
    pub sparks: Vec<SparkEvent>,
}

/// Fault switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// The module's spark output (SPOUT or SAW) is disconnected.
    pub spark_out_open: bool,
    /// Coil primaries open (bit n = coil n, A = bit 0): that coil neither sparks nor pulses IDM.
    pub coil_open: u8,
}

// ------------------------------------------------------------------------------ crank

/// The shape of the PIP the ignition sends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipShape {
    /// The rising edge, degrees BTDC of each cylinder.
    pub rise_btdc: f64,
    /// High time as a fraction of the period.
    pub duty: f64,
    /// High time of cylinder 1's PIP, if it is a signature pulse.
    pub signature_duty: Option<f64>,
    /// The line is inverted (rises where the PIP falls).
    pub inverted: bool,
}

impl PipShape {
    fn duty(&self, k: u64, n: u64) -> f64 {
        match self.signature_duty {
            Some(d) if k.is_multiple_of(n) => d,
            _ => self.duty,
        }
    }
}

/// The span of one engine step, with the crank angle at each end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub now: u64,
    pub end: u64,
    /// Crank angle (cumulative degrees) at `now` and at `end`.
    pub theta_now: f64,
    pub theta_end: f64,
    /// Degrees per machine state in this window, and in the one before (for events already past).
    pub dps: f64,
    dps_before: f64,
    /// The crank started turning at `now` (it was stopped).
    pub started: bool,
}

impl Window {
    /// Machine state at which the crank is at `angle`. An angle before `now` is timed at the
    /// previous window's speed.
    pub fn time_of(&self, angle: f64) -> u64 {
        if angle >= self.theta_now || self.dps_before <= 0.0 {
            self.now + ((angle - self.theta_now).max(0.0) / self.dps).round() as u64
        } else {
            self.now.saturating_sub(((self.theta_now - angle) / self.dps_before).round() as u64)
        }
    }
}

/// The crank and its PIP clock.
#[derive(Clone, Debug)]
pub struct Crank {
    /// The next PIP edge (machine state, rising), not yet scheduled; `None` while stopped.
    next: Option<(u64, bool)>,
    /// Cumulative cylinder event of the PIP that rises next (or is high now).
    k: u64,
    /// States per cylinder event `next` was computed with.
    spp: f64,
    /// Angle reference: the crank is at `angle` at state `at`, turning `dps` degrees per state.
    at: u64,
    angle: f64,
    dps: f64,
    /// Latest PIP rising edges (machine state, cylinder event), newest last; state 0 = none.
    pub rises: [(u64, u64); 3],
}

impl Default for Crank {
    fn default() -> Self {
        Crank::new()
    }
}

impl Crank {
    pub fn new() -> Crank {
        Crank { next: None, k: 0, spp: 0.0, at: 0, angle: 0.0, dps: 0.0, rises: [(0, 0); 3] }
    }

    /// Crank angle (cumulative degrees) at machine state `t`, from the latest reference.
    pub fn angle_at(&self, t: u64) -> f64 {
        self.angle + (t as f64 - self.at as f64) * self.dps
    }

    /// Degrees per machine state now (0 when stopped).
    pub fn dps(&self) -> f64 {
        self.dps
    }

    pub fn turning(&self) -> bool {
        self.next.is_some()
    }

    /// Cumulative event of the next (or current) PIP.
    pub fn event(&self) -> u64 {
        self.k
    }

    /// Forget the pending edge and the PIP history (the module lost power or the ignition
    /// changed); the angle and event count are kept. The next start begins with a PIP rise.
    pub fn drop_pending(&mut self) {
        self.next = None;
        self.dps = 0.0;
        self.rises = [(0, 0); 3];
    }

    /// Start over at event 0 (a different geometry).
    pub fn restart(&mut self) {
        *self = Crank::new();
    }

    fn edge_angle(&self, rising: bool, g: &EngineGeometry, shape: &PipShape) -> f64 {
        let ev = g.event_deg();
        let rise = g.tdc(self.k) - shape.rise_btdc;
        if rising { rise } else { rise + shape.duty(self.k, g.pips_per_cycle() as u64) * ev }
    }

    /// Start a step from `now` to `end` at `rpm`: rescale the pending PIP edge (so the angle is
    /// continuous) or, if the crank was stopped, start with a PIP rising now. `None` while the
    /// crank does not turn.
    pub fn begin(&mut self, now: u64, end: u64, rpm: f64, g: &EngineGeometry, shape: &PipShape) -> Option<Window> {
        if rpm <= 0.0 {
            if self.next.is_some() {
                self.angle = self.angle_at(now);
                self.at = now;
            }
            self.next = None;
            self.dps = 0.0;
            return None;
        }
        let spp = SPS * 60.0 / (rpm * g.pips_per_rev()); // states per PIP
        let next = match self.next {
            Some((at, level)) if at > now && self.spp > 0.0 => (now + ((at - now) as f64 * spp / self.spp).round() as u64, level),
            Some(e) => e,
            None => (now, true), // starting to turn: a PIP rises now
        };
        let dps_before = if self.next.is_some() { self.dps } else { 0.0 };
        self.next = Some(next);
        self.spp = spp;
        self.dps = g.event_deg() / spp;
        self.angle = self.edge_angle(next.1, g, shape);
        self.at = next.0;
        let theta_now = self.angle_at(now);
        Some(Window { now, end, theta_now, theta_end: self.angle_at(end), dps: self.dps, dps_before, started: dps_before == 0.0 })
    }

    /// Every PIP edge before `end`, in order: `f(state, rising, event, angle)`. Each edge is
    /// produced exactly once.
    pub fn pip_edges(&mut self, end: u64, g: &EngineGeometry, shape: &PipShape, mut f: impl FnMut(u64, bool, u64, f64)) {
        let n = g.pips_per_cycle() as u64;
        while let Some((at, rising)) = self.next {
            if at >= end {
                break;
            }
            let angle = self.edge_angle(rising, g, shape);
            f(at, rising, self.k, angle);
            let duty = shape.duty(self.k, n);
            self.next = Some(if rising {
                self.rises = [self.rises[1], self.rises[2], (at, self.k)];
                (at + (duty * self.spp).round().max(1.0) as u64, false)
            } else {
                self.k += 1;
                (at + ((1.0 - duty) * self.spp).round().max(1.0) as u64, true)
            });
        }
    }

    /// States per PIP period now.
    pub fn period_states(&self) -> f64 {
        self.spp
    }
}

// ------------------------------------------------------------------------------ TFI

/// TFI module parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TfiParams {
    /// PIP rising edge, degrees BTDC. FACT (A9L arithmetic, research engine-sim-a9l.md §5.5).
    pub rise_btdc: f64,
    /// Normal PIP duty. FACT: 45-55 % accepted.
    pub duty: f64,
    /// Signature (cylinder 1) PIP duty. INFERENCE from Sigkal: 35 % (30-40 %).
    pub signature_duty: f64,
    /// No SPOUT edge for this many PIP periods puts the module on its own timing (fire at the PIP
    /// rise). The behaviour is FACT (TFI fires on PIP with SPOUT open); the threshold is INFERENCE.
    pub los_periods: f64,
    /// IDM: a pulse this long, this long after each firing (states). INFERENCE (research §3).
    pub idm_delay: u64,
    pub idm_width: u64,
}

impl Default for TfiParams {
    fn default() -> Self {
        TfiParams { rise_btdc: 10.0, duty: 0.5, signature_duty: 0.35, los_periods: 1.5, idm_delay: 50, idm_width: 2_500 }
    }
}

/// Advance from a SPOUT edge `dt` states after its reference PIP rise, with PIP period `period`:
/// A = (720/N + rise) − (720/N)·dt/T. At N = 8 this is research §5.5's `100 − 90·dt/T`.
pub fn tfi_advance(event_deg: f64, rise_btdc: f64, dt: f64, period: f64) -> f64 {
    (event_deg + rise_btdc) - event_deg * dt / period
}

/// A TFI module: the coil fires on the SPOUT rising edge; with no SPOUT it fires at the PIP rise.
#[derive(Clone, Debug)]
pub struct TfiModel {
    pub p: TfiParams,
    seen_sets: u64,
    /// The latest SPOUT edge, or the moment the crank started turning if later: LOS counts the
    /// quiet time from here.
    quiet_since: Option<u64>,
    /// Firing on the PIP (no SPOUT).
    pub los: bool,
    /// Advance decoded from the latest SPOUT edge.
    pub decoded: Option<f64>,
    /// Coil firings, and those fired on LOS timing.
    pub fires: u64,
    pub los_fires: u64,
    /// Firings lost to an open coil.
    pub misses: u64,
}

impl TfiModel {
    pub fn new(p: TfiParams) -> TfiModel {
        TfiModel { p, seen_sets: 0, quiet_since: None, los: false, decoded: None, fires: 0, los_fires: 0, misses: 0 }
    }

    pub fn shape(&self, signature: bool) -> PipShape {
        PipShape { rise_btdc: self.p.rise_btdc, duty: self.p.duty, signature_duty: signature.then_some(self.p.signature_duty), inverted: false }
    }

    /// Line the bookkeeping up with the SPOUT pin's counters.
    pub fn attach(&mut self, spout: &HsoPinRecord) {
        self.seen_sets = spout.sets;
    }

    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, t: u64, now: u64, k: u64, adv: f64, los: bool, g: &EngineGeometry, faults: Faults, out: &mut IgnOut) {
        if faults.coil_open & 1 != 0 {
            self.misses += 1;
            return;
        }
        self.fires += 1;
        if los {
            self.los_fires += 1;
        }
        out.sparks.push(SparkEvent { state: t, cyl: g.cyl_of_event(k), partner: None, coil: 0, adv_deg: adv, sparks: 1, los });
        // IDM: one pulse per firing (coil primary), research §3.
        let at = t.max(now) + self.p.idm_delay;
        out.edges.push((at, Line::Idm, true));
        out.edges.push((at + self.p.idm_width, Line::Idm, false));
    }

    /// SPOUT edges since the last call (the HSO record of the SPOUT channel): each fires the coil.
    pub fn measure(&mut self, spout: &HsoPinRecord, crank: &Crank, g: &EngineGeometry, now: u64, faults: Faults, out: &mut IgnOut) {
        if spout.sets == self.seen_sets {
            return;
        }
        self.seen_sets = spout.sets;
        if faults.spark_out_open {
            return; // the module's output goes nowhere
        }
        let t = spout.last_set;
        self.quiet_since = Some(t);
        self.los = false;
        let [a, b, c] = crank.rises;
        let (prev, last) = if c.0 != 0 && c.0 <= t { (b, c) } else { (a, b) };
        let ev = g.event_deg();
        if prev.0 != 0 && last.0 > prev.0 && last.0 <= t {
            // The spark lands 0.61-1.11 PIP periods after its reference PIP (45° to 0° on a V8),
            // so a SPOUT edge within half a period of a PIP rise belongs to the PIP before.
            let period = (last.0 - prev.0) as f64;
            let reference = if ((t - last.0) as f64) < period / 2.0 { prev } else { last };
            let adv = tfi_advance(ev, self.p.rise_btdc, (t - reference.0) as f64, period);
            self.decoded = Some(adv);
            self.fire(t, now, reference.1 + 1, adv, false, g, faults, out);
        } else {
            // Too early to time against two PIPs (the first sparks of a start): the angle the
            // crank was at, against the TDC ahead of it.
            let theta = crank.angle_at(t);
            let k = ((theta - 15.0) / ev).ceil().max(0.0) as u64;
            self.fire(t, now, k, g.tdc(k) - theta, false, g, faults, out);
        }
    }

    /// PIP edges for the window, and the firings at the PIP rise while there is no SPOUT.
    pub fn schedule(&mut self, crank: &mut Crank, w: &Window, g: &EngineGeometry, shape: &PipShape, faults: Faults, out: &mut IgnOut) {
        let period = crank.period_states();
        if w.started {
            self.quiet_since = Some(w.now);
        }
        let mut rises = Vec::new();
        crank.pip_edges(w.end, g, shape, |at, rising, k, _| {
            out.edges.push((at, Line::Pip, rising != shape.inverted));
            if rising {
                rises.push((at, k));
            }
        });
        for (at, k) in rises {
            let quiet = self.quiet_since.is_none_or(|s| at.saturating_sub(s) as f64 > self.p.los_periods * period);
            if quiet || faults.spark_out_open {
                self.los = true;
                self.fire(at, w.now, k, self.p.rise_btdc, true, g, faults, out);
            }
        }
    }
}

// ------------------------------------------------------------------------------ ignition

/// The ignition module kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnitionKind {
    Tfi,
}

impl IgnitionKind {
    pub fn name(self) -> &'static str {
        match self {
            IgnitionKind::Tfi => "tfi",
        }
    }
}

/// The ignition module the engine has. Concrete, so snapshots can clone it.
#[derive(Clone, Debug)]
pub enum Ignition {
    Tfi(TfiModel),
}

/// One model parameter as reported: its value and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: &'static str,
    pub value: f64,
    /// "FACT", "INFERENCE" or "UNKNOWN (default)": a default is not a measurement.
    pub label: &'static str,
    pub source: &'static str,
}

/// What the ignition is doing, for the UI, routines and the session.
#[derive(Clone, Debug, PartialEq)]
pub struct IgnitionStatus {
    pub kind: IgnitionKind,
    /// The module has crank sync (always for TFI).
    pub synced: bool,
    /// On limp-home timing.
    pub los: bool,
    /// Advance decoded from the module's spark output (SPOUT phase or SAW width).
    pub decoded_adv: Option<f64>,
    /// Firings per coil.
    pub coil_fires: Vec<u64>,
    pub los_fires: u64,
    /// Firings lost to open coils.
    pub misses: u64,
    /// Model parameters and how well each is known.
    pub params: Vec<Param>,
}

impl Ignition {
    pub fn kind(&self) -> IgnitionKind {
        match self {
            Ignition::Tfi(_) => IgnitionKind::Tfi,
        }
    }

    pub fn shape(&self, signature: bool) -> PipShape {
        match self {
            Ignition::Tfi(t) => t.shape(signature),
        }
    }

    pub fn attach(&mut self, spark_out: &HsoPinRecord) {
        match self {
            Ignition::Tfi(t) => t.attach(spark_out),
        }
    }

    pub fn measure(&mut self, spark_out: &HsoPinRecord, crank: &Crank, g: &EngineGeometry, now: u64, faults: Faults, out: &mut IgnOut) {
        match self {
            Ignition::Tfi(t) => t.measure(spark_out, crank, g, now, faults, out),
        }
    }

    pub fn schedule(&mut self, crank: &mut Crank, w: &Window, g: &EngineGeometry, shape: &PipShape, faults: Faults, out: &mut IgnOut) {
        match self {
            Ignition::Tfi(t) => t.schedule(crank, w, g, shape, faults, out),
        }
    }

    pub fn status(&self) -> IgnitionStatus {
        match self {
            Ignition::Tfi(t) => IgnitionStatus {
                kind: IgnitionKind::Tfi,
                synced: true,
                los: t.los,
                decoded_adv: t.decoded,
                coil_fires: vec![t.fires],
                los_fires: t.los_fires,
                misses: t.misses,
                params: vec![
                    Param { name: "pip_rise_btdc", value: t.p.rise_btdc, label: "FACT", source: "A9L SPOUT arithmetic (engine-sim-a9l.md §5.5)" },
                    Param { name: "pip_duty", value: t.p.duty, label: "FACT", source: "45-55 % accepted (engine-sim-a9l.md §1)" },
                    Param { name: "signature_duty", value: t.p.signature_duty, label: "INFERENCE", source: "Sigkal 30-40 %" },
                    Param { name: "los_after_pip_periods", value: t.p.los_periods, label: "UNKNOWN (default)", source: "TFI fires on PIP with SPOUT open; the threshold is chosen" },
                ],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the crank and ignition in 1 ms windows over `span` (machine states).
    fn run_windows(crank: &mut Crank, ign: &mut Ignition, g: &EngineGeometry, rpm: f64, span: std::ops::Range<u64>, out: &mut IgnOut) {
        let shape = ign.shape(true);
        let mut now = span.start;
        while now < span.end {
            if let Some(w) = crank.begin(now, now + 5_000, rpm, g, &shape) {
                ign.schedule(crank, &w, g, &shape, Faults::default(), out);
            }
            now += 5_000;
        }
    }

    #[test]
    fn geometry_derives_the_pip_rate_and_the_banks() {
        for (n, ppr, banks) in [(4u8, 2.0, 1), (6, 3.0, 2), (8, 4.0, 2)] {
            let g = EngineGeometry::standard(n, 3.0).unwrap();
            assert_eq!((g.pips_per_rev(), g.pips_per_cycle(), g.banks()), (ppr, n as u32, banks));
            assert_eq!(g.event_deg() * n as f64, 720.0);
        }
        assert!(EngineGeometry::standard(5, 2.5).is_none());
        let v8 = EngineGeometry::v8_a9l();
        assert_eq!((v8.bank(1), v8.bank(4), v8.bank(5), v8.bank(8)), (0, 0, 1, 1));
        assert_eq!(v8.cyl_of_event(9), 3);
    }

    /// The general decode is today's V8 formula at N = 8 and puts a synthetic SPOUT at the
    /// advance it was placed at for 4, 6 and 8 cylinders.
    #[test]
    fn tfi_decode_is_exact_for_4_6_and_8_cylinders() {
        assert_eq!(tfi_advance(90.0, 10.0, 1234.0, 5678.0), 100.0 - 90.0 * 1234.0 / 5678.0);
        for n in [4u8, 6, 8] {
            let g = EngineGeometry::standard(n, 3.0).unwrap();
            let mut crank = Crank::new();
            let mut ign = Ignition::Tfi(TfiModel::new(TfiParams::default()));
            let mut out = IgnOut::default();
            let rpm = 1500.0;
            run_windows(&mut crank, &mut ign, &g, rpm, 0..400_000, &mut out);
            let spp = SPS * 60.0 / (rpm * g.pips_per_rev());
            for adv in [0.0, 10.0, 27.5, 45.0] {
                // SPOUT for the event after the latest rise: its TDC is rise + (event + 10°).
                let (rise, k) = crank.rises[2];
                let t = rise + ((g.event_deg() + 10.0 - adv) / g.event_deg() * spp).round() as u64;
                let rec = HsoPinRecord { last_set: t, sets: out.sparks.len() as u64 + 1000 + adv as u64, ..HsoPinRecord::default() };
                let mut o = IgnOut::default();
                ign.measure(&rec, &crank, &g, t, Faults::default(), &mut o);
                let s = o.sparks.last().expect("a firing");
                assert!((s.adv_deg - adv).abs() < 0.01, "N={n}: placed {adv}, decoded {}", s.adv_deg);
                assert_eq!(s.cyl, g.cyl_of_event(k + 1), "N={n}: the cylinder after the reference PIP");
                assert!(!s.los);
            }
        }
    }

    /// With no SPOUT the TFI fires at every PIP rise, at the rise's 10° BTDC.
    #[test]
    fn tfi_without_spout_fires_at_the_pip_rise() {
        let g = EngineGeometry::v8_a9l();
        let mut crank = Crank::new();
        let mut ign = Ignition::Tfi(TfiModel::new(TfiParams::default()));
        let mut out = IgnOut::default();
        run_windows(&mut crank, &mut ign, &g, 1200.0, 0..5_000_000, &mut out);
        // One second at 1200 RPM: 80 PIPs. The quiet time counts from the start, so the first
        // two PIPs (1.0 period apart) pass without a firing; then every PIP rise fires at 10°,
        // cylinders in firing order.
        assert_eq!(out.sparks.len(), 78);
        assert!(out.sparks.iter().all(|s| s.los && s.adv_deg == 10.0));
        let cyls: Vec<u8> = out.sparks.iter().take(9).map(|s| s.cyl).collect();
        assert_eq!(cyls, [7, 2, 6, 5, 4, 8, 1, 3, 7]);
        let rises: Vec<u64> = out.edges.iter().filter(|e| e.1 == Line::Pip && e.2).map(|e| e.0).collect();
        assert_eq!(rises.len(), 80);
        assert_eq!(rises[2..], out.sparks.iter().map(|s| s.state).collect::<Vec<_>>()[..], "fired at the rises");
        let idm = out.edges.iter().filter(|e| e.1 == Line::Idm && e.2).count();
        assert_eq!(idm, 78, "one IDM pulse per firing");
        assert!(matches!(&ign, Ignition::Tfi(t) if t.los && t.los_fires == 78));
    }

    /// The crank angle is continuous through RPM changes, and PIP rises sit at TDC − 10°.
    #[test]
    fn pip_rises_follow_the_crank_angle_through_speed_changes() {
        let g = EngineGeometry::standard(6, 3.0).unwrap();
        let mut crank = Crank::new();
        let shape = PipShape { rise_btdc: 10.0, duty: 0.5, signature_duty: None, inverted: false };
        let mut now = 0;
        let mut rises = Vec::new();
        for (i, rpm) in [800.0, 800.0, 3000.0, 1000.0, 6000.0].iter().cycle().take(400).enumerate() {
            let w = crank.begin(now, now + 5_000, *rpm, &g, &shape).unwrap();
            if i > 0 {
                assert!((w.theta_now - crank.angle_at(now)).abs() < 1e-9);
            }
            crank.pip_edges(w.end, &g, &shape, |at, rising, k, angle| {
                if rising {
                    rises.push((at, k, angle));
                }
            });
            now += 5_000;
        }
        for (_, k, angle) in &rises {
            assert!((angle - (g.tdc(*k) - 10.0)).abs() < 1e-9);
        }
        let ks: Vec<u64> = rises.iter().map(|r| r.1).collect();
        assert!(ks.windows(2).all(|w| w[1] == w[0] + 1), "every event once, in order");
    }
}
