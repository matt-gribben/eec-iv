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

use crate::periph::{HsoEdgeRing, HsoPinRecord};
use std::collections::VecDeque;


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
    /// The usual Ford geometry for `cylinders` (4, 6 or 8) at `displacement_l`:
    /// - 4: 1-3-4-2, one bank (INFERENCE: standard Ford inline-4 order);
    /// - 6: 1-4-2-5-3-6, cylinders 1-3 and 4-6 (INFERENCE: Cologne V6 order; unchecked for the
    ///   BOA 2.9 24V);
    /// - 8: 1-3-7-2-6-5-4-8, cylinders 1-4 and 5-8 (INFERENCE: the Ford V8 order; the DAI
    ///   EDIS-8 coil pairs 1&6, 3&5, 7&4, 2&8 are this order).
    pub fn standard(cylinders: u8, displacement_l: f64) -> Option<EngineGeometry> {
        let (firing_order, bank_of) = match cylinders {
            4 => (vec![1, 3, 4, 2], vec![0; 4]),
            6 => (vec![1, 4, 2, 5, 3, 6], vec![0, 0, 0, 1, 1, 1]),
            8 => (vec![1, 3, 7, 2, 6, 5, 4, 8], vec![0, 0, 0, 0, 1, 1, 1, 1]),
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
    /// The session and routines accept only coils the ignition has; a bit set before a change to
    /// fewer coils stays set and does nothing until a module with that coil is fitted.
    pub coil_open: u8,
    /// The wastegate held shut (boost plan D10): a turbo engine boosts on its turbine alone.
    pub wastegate_shut: bool,
    /// The MAP sensor unplugged (boost plan D10): its frequency wave stops.
    pub map_open: bool,
    /// The cam (CID) sensor open (EEC-V V4c): its signal stops, the pin resting low.
    pub cam_open: bool,
    /// The gearbox's connector unplugged (automatics plan §6): every signal it carries is open
    /// ([`crate::trans_connector`]).
    pub gearbox_unplugged: bool,
    /// The switched runners' vacuum solenoid held open: the actuator is fed the supply's vacuum
    /// whatever the module commands, as an engine conversion often runs it (an engine whose
    /// runners have a vacuum actuator, [`crate::defs::VacuumRunner`]).
    pub runner_solenoid_held_open: bool,
    /// The runners' vacuum hose off at the actuator: no vacuum reaches it, so it rests where its
    /// spring holds it.
    pub runner_vacuum_hose_off: bool,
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
    /// The machine's states per second, which the window's states mean.
    pub sps: f64,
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
    pub fn begin(&mut self, now: u64, end: u64, rpm: f64, g: &EngineGeometry, shape: &PipShape, sps: f64) -> Option<Window> {
        if rpm <= 0.0 {
            if self.next.is_some() {
                self.angle = self.angle_at(now);
                self.at = now;
            }
            self.next = None;
            self.dps = 0.0;
            return None;
        }
        let spp = sps * 60.0 / (rpm * g.pips_per_rev()); // states per PIP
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
        Some(Window { now, end, theta_now, theta_end: self.angle_at(end), dps: self.dps, dps_before, started: dps_before == 0.0, sps })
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
    /// Advance of the latest firing.
    pub fired: Option<f64>,
    /// Coil firings, and those fired on LOS timing.
    pub fires: u64,
    pub los_fires: u64,
    /// Firings lost to an open coil.
    pub misses: u64,
}

impl TfiModel {
    pub fn new(p: TfiParams) -> TfiModel {
        TfiModel { p, seen_sets: 0, quiet_since: None, los: false, decoded: None, fired: None, fires: 0, los_fires: 0, misses: 0 }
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
        self.fired = Some(adv);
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

// ------------------------------------------------------------------------------ EDIS

/// EDIS module variants. FACT [P874], [DAI]: one PIP and one coil firing per cylinder event,
/// N/2 coils, each firing a cylinder pair 360° apart (wasted spark).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdisVariant {
    Edis4,
    Edis6,
    Edis8,
}

impl EdisVariant {
    pub fn from_cylinders(n: u8) -> Option<EdisVariant> {
        match n {
            4 => Some(EdisVariant::Edis4),
            6 => Some(EdisVariant::Edis6),
            8 => Some(EdisVariant::Edis8),
            _ => None,
        }
    }

    pub fn cylinders(self) -> u8 {
        match self {
            EdisVariant::Edis4 => 4,
            EdisVariant::Edis6 => 6,
            EdisVariant::Edis8 => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            EdisVariant::Edis4 => "edis-4",
            EdisVariant::Edis6 => "edis-6",
            EdisVariant::Edis8 => "edis-8",
        }
    }

    /// Where the 36-1 wheel's missing tooth is, degrees BTDC of cylinder 1. FACT [P874], [DAI],
    /// [MM]: 90°, 60°, 50°.
    pub fn gap_btdc(self) -> f64 {
        match self {
            EdisVariant::Edis4 => 90.0,
            EdisVariant::Edis6 => 60.0,
            EdisVariant::Edis8 => 50.0,
        }
    }

    /// The coil (A = 0) each cylinder pair drives, in the order the pairs fire. FACT [DAI]: A,B
    /// for EDIS-4; FACT [MM] (single source): A,C,B for EDIS-6; FACT [BG]: round robin for EDIS-8.
    pub fn drive_order(self) -> &'static [u8] {
        match self {
            EdisVariant::Edis4 => &[0, 1],
            EdisVariant::Edis6 => &[0, 2, 1],
            EdisVariant::Edis8 => &[0, 1, 2, 3],
        }
    }

    /// Module pin of each coil driver (A, B, ...). FACT [DAI] pinouts. Display only.
    pub fn coil_pins(self) -> &'static [u8] {
        match self {
            EdisVariant::Edis4 => &[10, 12],
            EdisVariant::Edis6 => &[10, 11, 12],
            EdisVariant::Edis8 => &[8, 9, 11, 12],
        }
    }
}

/// What the module's SAW counter does past 2048 µs (bit 9). The sources conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsdCounter {
    /// The count wraps at 512 (2048 µs): bit 9 asks for multi-spark and the rest is the
    /// advance. [P676]
    Wrap,
    /// The count stops at 511: a +2048 µs SAW reads as out of range. [P874]
    Saturate,
}

/// EDIS module parameters. Each one not established is a default, reported as such by
/// [`EdisModel::params`]; sources are keyed as in `research/05-hardware-io/edis.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdisParams {
    pub variant: EdisVariant,
    /// Where the engine's 36-1 wheel has its missing tooth, degrees BTDC of cylinder 1 (the
    /// engine file's `plant.crank_gap_btdc`: hardware on the crank). `None`: where the stage
    /// expects it ([`EdisVariant::gap_btdc`]), the pairing a factory fits. A wheel whose gap is
    /// not where the stage expects it shifts everything the stage times off the gap by the
    /// difference ([`EdisParams::gap_error`]): PIP, the SAW reads and the firings.
    pub wheel_gap_btdc: Option<f64>,
    /// PIP rising edge, degrees BTDC. FACT [P676], [P874], [GUFB]: 10°; conflicts with [BG]/[MM]
    /// (falling edge at the spark) and [DAI] (at TDC). UNKNOWN until scoped.
    pub pip_rise_btdc: f64,
    /// PIP duty. FACT [P676]: 50 %.
    pub pip_duty: f64,
    /// PIP line inverted. Default no (Ford's description). UNKNOWN.
    pub pip_inverted: bool,
    /// Sync is gained this many degrees after the missing tooth passes (the long tooth period is
    /// seen at the next tooth). INFERENCE.
    pub sync_after_gap_deg: f64,
    /// The SAW accumulator is read and cleared at this many degrees ATDC; the value applies to
    /// the next cylinder event. FACT [P874], [P676]: about 10° ATDC.
    pub read_atdc: f64,
    /// Counter clock period, µs. FACT [DAI]: 250 kHz.
    pub clock_us: f64,
    /// SAW transfer function: advance = (zero − width) / per_deg. FACT [P874]: 1536 µs, 25.6 µs/°.
    pub zero_us: f64,
    pub us_per_deg: f64,
    /// Valid SAW widths. FACT [P874]: 64-1792 µs (57.5° BTDC to 10° ATDC).
    pub valid_min_us: f64,
    pub valid_max_us: f64,
    /// Bad or missing reads before LOS. [DAI]: 5 cylinder events; [P874] "continued"; [GUFB]
    /// one PIP period; [MM] about 0.5 s. UNKNOWN; default 5.
    pub los_after: u32,
    /// Valid reads in a row that end LOS: 3. INFERENCE, one source: the fordscorpio EDIS page,
    /// "After three successive SAW signals are identified by the EI module, normal operation is
    /// resumed" (`eec-v.md` §3.8; EEC-V V4c, D13). The page speaks of recovery from LOS; that the
    /// same count ends the LOS every start begins on is INFERENCE.
    pub los_exit_after: u32,
    /// LOS advance, degrees BTDC. FACT (every source): 10°.
    pub los_adv: f64,
    /// Low-RPM LOS taper: below `los_taper_rpm` the LOS advance runs from `los_taper_from_adv`
    /// at 0 RPM up to `los_adv` at `los_taper_rpm`, in a straight line. FACT [MM], single source:
    /// "with no SAW below about 400 rpm, timing moves from near TDC up to 10°". The shape and the
    /// end points are UNKNOWN (scope item 9). Off (0 RPM) by default, so LOS is 10° at any RPM.
    pub los_taper_rpm: f64,
    pub los_taper_from_adv: f64,
    /// Multi-spark: the enable code and its tolerance, and the offset. FACT [P676]: 2048 ±64 µs,
    /// +2048 µs.
    pub msd_code_us: f64,
    pub msd_code_tol_us: f64,
    pub msd_offset_us: f64,
    /// Multi-spark only below this RPM. [P676] 1200; other sources 1000 or 1800. UNKNOWN.
    pub msd_max_rpm: f64,
    /// A +2048 µs SAW without the enable code first is an error. FACT [P676].
    pub msd_needs_code: bool,
    /// Most sparks per event with multi-spark. [P676] 4, [DAI] 3. UNKNOWN; default 4.
    pub msd_max_sparks: u8,
    /// Crank degrees between repeated sparks; they end by TDC. UNKNOWN (default one tooth).
    pub msd_spacing_deg: f64,
    pub msd_counter: MsdCounter,
    /// The SAW counter starts again at each SAW rising edge, so a read sees the window's last
    /// pulse rather than the sum of its pulses. FACT [P874]: the module's accumulator sums the
    /// high time between reads and is cleared only at the read (false, the default). A profile
    /// sets it (`[plant.ignition] saw_counter = "restart"`) for an ignition stage its strategy
    /// sends more than one SAW per cylinder event, which a summing counter would reject.
    pub saw_restart: bool,
    /// IDM pulse per firing, µs. FACT [DAI]: 512 µs.
    pub idm_us: f64,
    /// With multi-spark, one IDM pulse per spark (`msd_spacing_deg` apart) instead of one per
    /// event. UNKNOWN (scope item 7, "IDM per burst"). Default one per event.
    pub idm_per_spark: bool,
    /// The IDM line rests high and pulses low. UNKNOWN (scope item 8, "IDM polarity"). Default
    /// positive pulses from a low line.
    pub idm_inverted: bool,
    /// Key on, engine stopped: a short IDM pulse at this period. FACT [DAI]: 64 µs every
    /// 262.144 ms.
    pub idm_koeo_us: f64,
    pub idm_koeo_period_ms: f64,
    /// Delay from the spark to the IDM edge, machine states (10 µs). INFERENCE.
    pub idm_delay: u64,
}

impl EdisParams {
    pub fn new(variant: EdisVariant) -> EdisParams {
        EdisParams {
            variant,
            wheel_gap_btdc: None,
            pip_rise_btdc: 10.0,
            pip_duty: 0.5,
            pip_inverted: false,
            sync_after_gap_deg: 10.0,
            read_atdc: 10.0,
            clock_us: 4.0,
            zero_us: 1536.0,
            us_per_deg: 25.6,
            valid_min_us: 64.0,
            valid_max_us: 1792.0,
            los_after: 5,
            los_exit_after: 3,
            los_adv: 10.0,
            los_taper_rpm: 0.0,
            los_taper_from_adv: 0.0,
            msd_code_us: 2048.0,
            msd_code_tol_us: 64.0,
            msd_offset_us: 2048.0,
            msd_max_rpm: 1200.0,
            msd_needs_code: true,
            msd_max_sparks: 4,
            msd_spacing_deg: 10.0,
            msd_counter: MsdCounter::Wrap,
            idm_us: 512.0,
            idm_per_spark: false,
            saw_restart: false,
            idm_inverted: false,
            idm_koeo_us: 64.0,
            idm_koeo_period_ms: 262.144,
            idm_delay: 50,
        }
    }

    fn clock_states(&self, sps: f64) -> u64 {
        (self.clock_us * sps / 1e6).round().max(1.0) as u64
    }

    /// Decode a SAW `width_states` long (machine states) as the module does: count the 4 µs
    /// clock while it is high, then advance = (1536 − 4·count) / 25.6, i.e. marker 6 − (count >> 6)
    /// plus (count & 63)/64 of a tooth (research edis.md §3.2).
    /// `sps` is the machine's states per second.
    pub fn decode(&self, width_states: u64, msd_enabled: bool, rpm: f64, sps: f64) -> SawRead {
        let count = width_states / self.clock_states(sps);
        if count == 0 {
            return SawRead::Missing;
        }
        let width_us = width_states as f64 * 1e6 / sps;
        if (width_us - self.msd_code_us).abs() <= self.msd_code_tol_us {
            return SawRead::EnableCode;
        }
        let offset = (self.msd_offset_us / self.clock_us).round() as u64; // 512 counts
        let (c, msd) = if count >= offset {
            match self.msd_counter {
                MsdCounter::Wrap => (count % offset, true),
                MsdCounter::Saturate => (offset - 1, false),
            }
        } else {
            (count, false)
        };
        let us = c as f64 * self.clock_us;
        if us < self.valid_min_us || us > self.valid_max_us {
            return SawRead::Invalid;
        }
        if msd && ((self.msd_needs_code && !msd_enabled) || rpm >= self.msd_max_rpm) {
            return SawRead::Invalid;
        }
        SawRead::Valid { adv: (self.zero_us - us) / self.us_per_deg, msd }
    }
}

/// One read of the SAW accumulator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SawRead {
    Valid { adv: f64, msd: bool },
    /// The multi-spark enable code (2048 ±64 µs).
    EnableCode,
    /// Nothing counted.
    Missing,
    /// Out of range, or a +2048 µs SAW the module does not accept.
    Invalid,
}

/// How the module fires one cylinder event.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Decision {
    adv: f64,
    sparks: u8,
    los: bool,
}

/// Where an EDIS module is with the crank. Nothing of a sync outlives it: losing it (the crank
/// stops, or the module loses power) goes back to `Stopped`, and the next sync starts in LOS.
#[derive(Clone, Debug)]
enum SyncState {
    /// The crank is stopped (key on): nothing comes out but the IDM heartbeat, whose next pulse
    /// is due at `koeo_next` once [`EdisModel::idle`] has run.
    Stopped { koeo_next: Option<u64> },
    /// The crank turns and the gap has not passed yet: sync comes at the first tooth after it,
    /// at crank angle and machine state `at`.
    Hunting { at: (f64, u64) },
    /// Synced at `at` (nothing comes out before it).
    Synced { at: (f64, u64), run: SyncRun },
}

/// What exists only while synced: the read and fire cursors, and the SAW decode.
#[derive(Clone, Debug)]
struct SyncRun {
    /// The next cylinder event whose read point is not yet scheduled.
    next_read_k: u64,
    /// Read points scheduled and not yet passed: (state, event).
    pending_reads: VecDeque<(u64, u64)>,
    /// When the accumulator was last cleared.
    last_read_state: u64,
    /// Events from here are fired as the read before them decided.
    first_decided_k: u64,
    decisions: VecDeque<(u64, Decision)>,
    /// The next cylinder event to fire.
    next_fire_k: u64,
    saw: SawDecode,
}

/// The SAW reads in a row: valid ones, or bad and missing ones. A read of the other kind starts
/// a new run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Streak {
    None,
    Good(u32),
    Bad(u32),
}

/// The SAW decode since sync.
#[derive(Clone, Debug)]
struct SawDecode {
    /// On limp-home timing. Every sync starts here (EDIS cars crank on LOS); `los_exit_after`
    /// good reads in a row leave it, and `los_after` bad ones go back. The run and the latest
    /// values below go on updating in LOS.
    los: bool,
    streak: Streak,
    /// The latest valid SAW's advance.
    latched: Option<f64>,
    /// The latest valid SAW asked for multi-spark (dropped on entering LOS).
    msd: bool,
    /// The multi-spark enable code has been seen.
    msd_enabled: bool,
    /// The latest read: SAW high time in the window (µs), and the result.
    last_width_us: Option<f64>,
    last_read: Option<SawRead>,
}

/// The decode a sync starts with, and what a module with no sync reports.
static SAW_START: SawDecode = SawDecode { los: true, streak: Streak::None, latched: None, msd: false, msd_enabled: false, last_width_us: None, last_read: None };

impl SawDecode {
    /// Bad or missing reads in a row.
    fn bad_reads(&self) -> u32 {
        if let Streak::Bad(n) = self.streak { n } else { 0 }
    }

    /// Decode one read: the latest values, the run of reads, and LOS.
    fn read(&mut self, p: &EdisParams, read: SawRead) {
        self.last_read = Some(read);
        match read {
            SawRead::Valid { adv, msd } => {
                self.latched = Some(adv);
                self.msd = msd;
                let n = if let Streak::Good(n) = self.streak { n + 1 } else { 1 };
                self.streak = Streak::Good(n);
                if n >= p.los_exit_after {
                    self.los = false;
                }
            }
            SawRead::EnableCode => self.msd_enabled = true,
            SawRead::Missing | SawRead::Invalid => {
                let n = if let Streak::Bad(n) = self.streak { n + 1 } else { 1 };
                self.streak = Streak::Bad(n);
                if n >= p.los_after {
                    self.los = true;
                    self.msd = false;
                }
            }
        }
    }

    /// How an event fires now, at `rpm`.
    fn decision(&self, p: &EdisParams, rpm: f64) -> Decision {
        match self.latched {
            Some(adv) if !self.los => Decision { adv, sparks: self.sparks_for(p, adv), los: false },
            _ => Decision { adv: p.los_adv_at(rpm), sparks: 1, los: true },
        }
    }

    fn sparks_for(&self, p: &EdisParams, adv: f64) -> u8 {
        if !self.msd {
            return 1;
        }
        // Repeated sparks every `msd_spacing_deg`, ending by TDC.
        let fit = 1 + (adv.max(0.0) / p.msd_spacing_deg).floor() as u32;
        fit.min(p.msd_max_sparks as u32).max(1) as u8
    }
}

impl EdisParams {
    /// Where the gap passes the sensor, degrees BTDC: the wheel's, or the stage's expectation.
    pub fn wheel_gap(&self) -> f64 {
        self.wheel_gap_btdc.unwrap_or(self.variant.gap_btdc())
    }

    /// The wheel's gap less the stage's expectation, degrees: the stage takes the gap for
    /// `variant.gap_btdc()` BTDC, so its angles run this far ahead of the crank's and every event it
    /// times from the gap comes this much earlier on the crank (more advance for a positive error).
    pub fn gap_error(&self) -> f64 {
        self.wheel_gap() - self.variant.gap_btdc()
    }

    /// The LOS advance at `rpm`: `los_adv`, or on the low-RPM taper if one is set.
    pub fn los_adv_at(&self, rpm: f64) -> f64 {
        if self.los_taper_rpm > 0.0 && rpm < self.los_taper_rpm {
            self.los_taper_from_adv + (self.los_adv - self.los_taper_from_adv) * (rpm / self.los_taper_rpm).max(0.0)
        } else {
            self.los_adv
        }
    }
}

/// An EDIS module: 36-1 wheel, PIP synthesis, SAW decode, wasted-spark coils and IDM.
#[derive(Clone, Debug)]
pub struct EdisModel {
    pub p: EdisParams,
    /// Stopped, looking for the missing tooth, or synced on it (with the SAW decode since).
    sync: SyncState,
    pub rejects: u64,
    pub missing: u64,
    /// Reads whose window the HSO edge ring no longer covered.
    pub incomplete: u64,
    pub coil_fires: [u64; 4],
    pub los_fires: u64,
    pub misses: u64,
    pub idm_pulses: u64,
    /// Clean tach out pulses (EDIS-4 only; display only).
    pub cto_pulses: u64,
    /// The advance of the latest firing.
    pub fired: Option<f64>,
    /// With an inverted IDM, the line has been put at its high rest level.
    idm_rest_sent: bool,
}

impl EdisModel {
    pub fn new(p: EdisParams) -> EdisModel {
        EdisModel {
            p,
            sync: SyncState::Stopped { koeo_next: None },
            rejects: 0,
            missing: 0,
            incomplete: 0,
            coil_fires: [0; 4],
            los_fires: 0,
            misses: 0,
            idm_pulses: 0,
            cto_pulses: 0,
            fired: None,
            idm_rest_sent: false,
        }
    }

    pub fn shape(&self) -> PipShape {
        // The stage's PIP, on the crank: its rise is where the stage thinks 10 degrees BTDC is.
        PipShape { rise_btdc: self.p.pip_rise_btdc + self.p.gap_error(), duty: self.p.pip_duty, signature_duty: None, inverted: self.p.pip_inverted }
    }

    /// The crank stopped (or the module lost power): sync and the SAW decode go, and the next
    /// sync starts in LOS. The counts, the latest firing's advance and the IDM rest level stay.
    pub fn lose_sync(&mut self) {
        self.sync = SyncState::Stopped { koeo_next: None };
    }

    /// Synced on the missing tooth (nothing comes out before).
    pub fn synced(&self) -> bool {
        matches!(self.sync, SyncState::Synced { .. })
    }

    /// Crank angle and machine state at which sync comes (while looking for it) or came.
    pub fn sync_at(&self) -> Option<(f64, u64)> {
        match self.sync {
            SyncState::Hunting { at } | SyncState::Synced { at, .. } => Some(at),
            SyncState::Stopped { .. } => None,
        }
    }

    /// The SAW decode since sync; with no sync, the one a sync starts with.
    fn saw(&self) -> &SawDecode {
        match &self.sync {
            SyncState::Synced { run, .. } => &run.saw,
            _ => &SAW_START,
        }
    }

    /// On limp-home timing (always, with no sync).
    pub fn los(&self) -> bool {
        self.saw().los
    }

    /// The latest SAW read since sync, and how it decoded.
    pub fn last_read(&self) -> Option<SawRead> {
        self.saw().last_read
    }

    /// The LOS advance at `rpm`: `los_adv`, or on the low-RPM taper if one is set.
    pub fn los_adv_at(&self, rpm: f64) -> f64 {
        self.p.los_adv_at(rpm)
    }

    /// With an inverted IDM, raise the line to its rest level once.
    fn idm_rest(&mut self, now: u64, out: &mut IgnOut) {
        if self.p.idm_inverted && !self.idm_rest_sent {
            out.edges.push((now, Line::Idm, true));
            self.idm_rest_sent = true;
        }
    }

    /// One IDM pulse starting at `at`, `width` states long, in the configured polarity.
    fn idm_pulse(&self, at: u64, width: u64, out: &mut IgnOut) {
        out.edges.push((at, Line::Idm, !self.p.idm_inverted));
        out.edges.push((at + width, Line::Idm, self.p.idm_inverted));
    }

    /// Read points that have passed: read the accumulator (SAW high time since the last read),
    /// decode it and decide how the next cylinder event fires. Nothing is read before sync.
    /// `sps` is the machine's states per second.
    pub fn measure(&mut self, saw: &HsoEdgeRing, now: u64, rpm: f64, faults: Faults, sps: f64) {
        let SyncState::Synced { run, .. } = &mut self.sync else { return };
        while let Some(&(t, k)) = run.pending_reads.front() {
            if t > now {
                break;
            }
            run.pending_reads.pop_front();
            let (high, known) = match (faults.spark_out_open, self.p.saw_restart) {
                (true, _) => (0, true),
                (false, false) => saw.high_between(run.last_read_state, t),
                (false, true) => saw.last_high_between(run.last_read_state, t),
            };
            if !known {
                self.incomplete += 1;
            }
            run.last_read_state = t;
            run.saw.last_width_us = Some(high as f64 * 1e6 / sps);
            let read = self.p.decode(high, run.saw.msd_enabled, rpm, sps);
            match read {
                SawRead::Missing => self.missing += 1,
                SawRead::Invalid => self.rejects += 1,
                SawRead::Valid { .. } | SawRead::EnableCode => {}
            }
            run.saw.read(&self.p, read);
            let d = run.saw.decision(&self.p, rpm);
            run.decisions.push_back((k + 1, d));
        }
    }

    /// Fire cylinder event `k` at state `t`. A spark decided after its angle had passed (the read
    /// came late in a 1 ms step) keeps its angle, so `t` can be before the window; its IDM edge
    /// still follows it by `idm_delay`, stamped in the past like the spark.
    /// With `idm_per_spark`, a multi-spark event pulses IDM once per spark, `msd_spacing_deg`
    /// apart at `dps` degrees per state (at least one pulse width apart).
    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, t: u64, dps: f64, sps: f64, k: u64, d: Decision, g: &EngineGeometry, faults: Faults, out: &mut IgnOut) {
        let half = (g.cylinders() / 2).max(1) as u64;
        let order = self.p.variant.drive_order();
        let coil = order[(k % half) as usize % order.len()];
        if self.p.variant == EdisVariant::Edis4 {
            self.cto_pulses += 1; // clean tach out: one pulse per cylinder event
        }
        if faults.coil_open >> coil & 1 != 0 {
            self.misses += 1; // open primary: no spark, no flyback, no IDM
            return;
        }
        self.coil_fires[coil as usize] += 1;
        if d.los {
            self.los_fires += 1;
        }
        // The advance the crank sees: the stage's, plus its gap error.
        let adv = d.adv + self.p.gap_error();
        self.fired = Some(adv);
        out.sparks.push(SparkEvent { state: t, cyl: g.cyl_of_event(k), partner: Some(g.cyl_of_event(k + half)), coil, adv_deg: adv, sparks: d.sparks, los: d.los });
        let width = (self.p.idm_us * sps / 1e6).round() as u64;
        let pulses = if self.p.idm_per_spark { d.sparks.max(1) as u64 } else { 1 };
        let spacing = if dps > 0.0 { (self.p.msd_spacing_deg / dps).round() as u64 } else { 0 }.max(width + 1);
        for i in 0..pulses {
            self.idm_pulse(t + self.p.idm_delay + i * spacing, width, out);
            self.idm_pulses += 1;
        }
    }

    /// PIP edges (from sync on), read points and firings for the window.
    pub fn schedule(&mut self, crank: &mut Crank, w: &Window, g: &EngineGeometry, shape: &PipShape, faults: Faults, out: &mut IgnOut) {
        if w.started {
            self.lose_sync();
        }
        self.idm_rest(w.now, out);
        let rpm = w.dps * w.sps / 6.0;
        // The crank turns: the heartbeat stops, and sync will come at the first tooth after the
        // gap, from where the crank is now. The gap passes the sensor once per revolution at
        // the wheel's gap before cylinder 1's TDC.
        if let SyncState::Stopped { .. } = self.sync {
            let a0 = -self.p.wheel_gap() + self.p.sync_after_gap_deg;
            let a = a0 + 360.0 * ((w.theta_now - a0) / 360.0).ceil();
            self.sync = SyncState::Hunting { at: (a, w.time_of(a)) };
        }
        // The gap passes in this window: synced, in LOS, reading from the sync point.
        if let SyncState::Hunting { at } = self.sync {
            if at.0 < w.theta_end {
                let ev = g.event_deg();
                let next_read_k = ((at.0 - self.p.read_atdc) / ev).ceil().max(0.0) as u64;
                let run = SyncRun {
                    next_read_k,
                    pending_reads: VecDeque::new(),
                    last_read_state: at.1,
                    first_decided_k: next_read_k + 1,
                    decisions: VecDeque::new(),
                    next_fire_k: ((at.0 + self.p.los_adv) / ev).ceil().max(0.0) as u64,
                    saw: SAW_START.clone(),
                };
                self.sync = SyncState::Synced { at, run };
            }
        }
        let (sync_angle, synced) = match &self.sync {
            SyncState::Hunting { at } => (at.0, false),
            SyncState::Synced { at, .. } => (at.0, true),
            SyncState::Stopped { .. } => unreachable!("left above"),
        };
        crank.pip_edges(w.end, g, shape, |at, rising, _, angle| {
            if synced && angle >= sync_angle {
                out.edges.push((at, Line::Pip, rising != shape.inverted));
            }
        });
        let SyncState::Synced { run, .. } = &mut self.sync else { return };
        loop {
            let r = g.tdc(run.next_read_k) + self.p.read_atdc - self.p.gap_error();
            if r >= w.theta_end {
                break;
            }
            run.pending_reads.push_back((w.time_of(r), run.next_read_k));
            run.next_read_k += 1;
        }
        // Firing changes only the counts and the outputs, so the events are found first and fired
        // after, in order.
        let mut fires = Vec::new();
        loop {
            let k = run.next_fire_k;
            while run.decisions.front().is_some_and(|&(dk, _)| dk < k) {
                run.decisions.pop_front();
            }
            let d = if k >= run.first_decided_k {
                match run.decisions.front() {
                    Some(&(dk, d)) if dk == k => d,
                    Some(_) => run.saw.decision(&self.p, rpm),
                    None => break, // its read point has not passed yet
                }
            } else {
                run.saw.decision(&self.p, rpm)
            };
            let angle = g.tdc(k) - d.adv - self.p.gap_error();
            if angle >= w.theta_end {
                break;
            }
            fires.push((w.time_of(angle), k, d));
            run.next_fire_k += 1;
        }
        for (t, k, d) in fires {
            self.fire(t, w.dps, w.sps, k, d, g, faults, out);
        }
    }

    /// Key on, engine stopped: the IDM heartbeat.
    pub fn idle(&mut self, now: u64, end: u64, out: &mut IgnOut, sps: f64) {
        if !matches!(self.sync, SyncState::Stopped { .. }) {
            self.lose_sync();
        }
        self.idm_rest(now, out);
        let period = (self.p.idm_koeo_period_ms * 1e-3 * sps).round() as u64;
        let width = (self.p.idm_koeo_us * 1e-6 * sps).round() as u64;
        let mut t = match self.sync {
            SyncState::Stopped { koeo_next: Some(t) } => t,
            _ => now + period,
        };
        while t < end {
            self.idm_pulse(t, width, out);
            t += period;
        }
        self.sync = SyncState::Stopped { koeo_next: Some(t) };
    }

    /// Every parameter, with times in µs at `sps` states per second.
    pub fn params(&self, sps: f64) -> Vec<Param> {
        let p = &self.p;
        let d = "UNKNOWN (default)";
        let u = UNSCOPED;
        vec![
            Param { name: "gap_btdc", value: p.variant.gap_btdc(), label: "FACT", source: "P874, DAI, MM" },
            match p.wheel_gap_btdc {
                Some(v) => Param { name: "wheel_gap_btdc", value: v, label: "INFERENCE", source: "the engine file's plant.crank_gap_btdc (its own label there)" },
                None => Param { name: "wheel_gap_btdc", value: p.wheel_gap(), label: d, source: "no engine file value: the wheel the stage expects" },
            },
            Param { name: "pip_rise_btdc", value: p.pip_rise_btdc, label: d, source: "Ford P676/P874/GUFB say 10°; BG/MM and DAI disagree" },
            Param { name: "pip_duty", value: p.pip_duty, label: d, source: "P676 50 %; BG/MM: dwell-dependent" },
            Param { name: "pip_inverted", value: p.pip_inverted as u8 as f64, label: d, source: "Ford's description; not scoped" },
            Param { name: "sync_after_gap_deg", value: p.sync_after_gap_deg, label: d, source: "INFERENCE: the tooth after the gap" },
            Param { name: "read_atdc", value: p.read_atdc, label: u, source: "P874, P676: about 10° ATDC; scope item 3" },
            Param { name: "clock_us", value: p.clock_us, label: "FACT", source: "DAI: 250 kHz" },
            Param { name: "zero_us", value: p.zero_us, label: "FACT", source: "P874: 1536 − 25.6 × advance" },
            Param { name: "valid_min_us", value: p.valid_min_us, label: u, source: "P874; BG measured 59° to 0°; scope item 6" },
            Param { name: "valid_max_us", value: p.valid_max_us, label: u, source: "P874; BG measured 59° to 0°; scope item 6" },
            Param { name: "los_after", value: p.los_after as f64, label: d, source: "DAI 5 events; fordscorpio 5 missed SAWs; P874 'continued'; GUFB 1 PIP; MM 0.5 s" },
            Param { name: "los_exit_after", value: p.los_exit_after as f64, label: "INFERENCE", source: "fordscorpio: 'after three successive SAW signals' (one source; eec-v.md §3.8)" },
            Param { name: "los_adv", value: p.los_adv, label: "FACT", source: "every source" },
            Param { name: "los_taper_rpm", value: p.los_taper_rpm, label: d, source: "MM (single source): near TDC up to 10° below about 400 rpm; 0 = off; scope item 9" },
            Param { name: "los_taper_from_adv", value: p.los_taper_from_adv, label: d, source: "MM: 'near TDC'; scope item 9" },
            Param { name: "msd_code_us", value: p.msd_code_us, label: u, source: "P676: 2048 ±64 µs; scope item 6" },
            Param { name: "msd_max_rpm", value: p.msd_max_rpm, label: if p.msd_max_rpm != 1200.0 { "INFERENCE" } else { d }, source: "P676 1200; others 1000 or 1800; a profile sets its stage's limit ([plant.ignition] msd_max_rpm)" },
            Param { name: "msd_max_sparks", value: p.msd_max_sparks as f64, label: d, source: "P676 4; DAI 3" },
            Param { name: "msd_spacing_deg", value: p.msd_spacing_deg, label: d, source: "not in any source" },
            Param { name: "msd_counter_wraps", value: (p.msd_counter == MsdCounter::Wrap) as u8 as f64, label: d, source: "P676 wraps bit 9; P874 saturates" },
            Param { name: "saw_restart", value: p.saw_restart as u8 as f64, label: if p.saw_restart { "INFERENCE" } else { d }, source: "P874: the accumulator sums between reads; a profile can restart it per pulse" },
            Param { name: "idm_us", value: p.idm_us, label: u, source: "DAI: 512 µs per firing; scope item 8" },
            Param { name: "idm_per_spark", value: p.idm_per_spark as u8 as f64, label: d, source: "no source; scope item 7 (IDM per burst)" },
            Param { name: "idm_inverted", value: p.idm_inverted as u8 as f64, label: d, source: "no source; scope item 8 (IDM polarity)" },
            Param { name: "idm_koeo_period_ms", value: p.idm_koeo_period_ms, label: u, source: "DAI: 64 µs every 262.144 ms; scope item 8" },
            Param { name: "idm_delay_us", value: p.idm_delay as f64 * 1e6 / sps, label: d, source: "INFERENCE" },
        ]
    }
}

// ------------------------------------------------------------------------------ ignition

/// The ignition module kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnitionKind {
    Tfi,
    Edis(EdisVariant),
}

impl IgnitionKind {
    pub fn name(self) -> &'static str {
        match self {
            IgnitionKind::Tfi => "tfi",
            IgnitionKind::Edis(v) => v.name(),
        }
    }

    /// Coils the module drives: one for TFI, N/2 for EDIS-N.
    pub fn coils(self) -> u8 {
        match self {
            IgnitionKind::Tfi => 1,
            IgnitionKind::Edis(v) => v.cylinders() / 2,
        }
    }

    /// The cylinders each coil fires (index = coil, A = 0), in firing order: TFI's one coil
    /// through the distributor fires every cylinder; an EDIS coil the pair of its turn in the
    /// variant's drive order, as [`EdisModel`] fires them (cylinder event `k` on coil
    /// `drive_order[k % (cylinders / 2)]`).
    pub fn coil_cylinders(self, g: &EngineGeometry) -> Vec<Vec<u8>> {
        match self {
            IgnitionKind::Tfi => vec![g.firing_order.clone()],
            IgnitionKind::Edis(v) => {
                let order = v.drive_order();
                let half = (g.cylinders() / 2).max(1) as u64;
                let mut coils = vec![Vec::new(); self.coils() as usize];
                for k in 0..g.cylinders() as u64 {
                    let coil = order[(k % half) as usize % order.len()] as usize;
                    if let Some(c) = coils.get_mut(coil) {
                        c.push(g.cyl_of_event(k));
                    }
                }
                coils
            }
        }
    }

    /// Parses [`IgnitionKind::name`] (also `edis4`, `edis6`, `edis8`).
    pub fn parse(s: &str) -> Option<IgnitionKind> {
        match s {
            "tfi" => Some(IgnitionKind::Tfi),
            "edis-4" | "edis4" => Some(IgnitionKind::Edis(EdisVariant::Edis4)),
            "edis-6" | "edis6" => Some(IgnitionKind::Edis(EdisVariant::Edis6)),
            "edis-8" | "edis8" => Some(IgnitionKind::Edis(EdisVariant::Edis8)),
            _ => None,
        }
    }
}

/// The ignition module the engine has. Concrete, so snapshots can clone it.
#[derive(Clone, Debug)]
pub enum Ignition {
    Tfi(TfiModel),
    Edis(Box<EdisModel>),
}

/// The label of a parameter a source states but that has not been checked on a module yet (an
/// item of the scope list in research edis.md §10).
pub const UNSCOPED: &str = "FACT, unscoped";

/// One model parameter as reported: its value and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: &'static str,
    pub value: f64,
    /// "FACT", [`UNSCOPED`] (a source states it; not yet checked on a module), "INFERENCE" or
    /// "UNKNOWN (default)": a default is not a measurement.
    pub label: &'static str,
    pub source: &'static str,
}

/// What the ignition is doing, for the UI, routines and the session.
#[derive(Clone, Debug, PartialEq)]
pub struct IgnitionStatus {
    pub kind: IgnitionKind,
    /// The module has crank sync (always for TFI; EDIS after the missing tooth).
    pub synced: bool,
    /// On limp-home timing.
    pub los: bool,
    /// Advance decoded from the module's spark output (SPOUT phase, or the latest valid SAW).
    pub decoded_adv: Option<f64>,
    /// Advance of the latest firing.
    pub fired_adv: Option<f64>,
    /// EDIS: SAW high time in the latest read window, µs.
    pub saw_us: Option<f64>,
    /// EDIS: multi-spark on, and enabled by the 2048 µs code.
    pub msd: bool,
    pub msd_enabled: bool,
    /// EDIS: bad or missing reads in a row, and totals.
    pub bad_reads: u32,
    pub rejects: u64,
    pub missing: u64,
    /// Firings per coil (A first).
    pub coil_fires: Vec<u64>,
    /// Module pin of each coil (EDIS; display only).
    pub coil_pins: Vec<u8>,
    pub los_fires: u64,
    /// Firings lost to open coils.
    pub misses: u64,
    /// IDM pulses sent for firings (EDIS also pulses with the engine stopped; not counted).
    pub idm_pulses: u64,
    /// EDIS-4 clean tach out pulses.
    pub cto_pulses: Option<u64>,
    /// Model parameters and how well each is known.
    pub params: Vec<Param>,
}

/// The module's spark output channel as the ignition reads it.
#[derive(Clone, Copy)]
pub struct SparkOut<'a> {
    pub record: &'a HsoPinRecord,
    pub edges: &'a HsoEdgeRing,
}

/// The engine at the moment of a call.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub now: u64,
    pub rpm: f64,
    pub faults: Faults,
    /// The machine's states per second.
    pub sps: f64,
}

impl Ignition {
    /// A module of `kind`; TFI with `tfi`'s parameters, EDIS with the defaults.
    pub fn new(kind: IgnitionKind, tfi: TfiParams) -> Ignition {
        match kind {
            IgnitionKind::Tfi => Ignition::Tfi(TfiModel::new(tfi)),
            IgnitionKind::Edis(v) => Ignition::Edis(Box::new(EdisModel::new(EdisParams::new(v)))),
        }
    }

    pub fn kind(&self) -> IgnitionKind {
        match self {
            Ignition::Tfi(_) => IgnitionKind::Tfi,
            Ignition::Edis(e) => IgnitionKind::Edis(e.p.variant),
        }
    }

    pub fn shape(&self, signature: bool) -> PipShape {
        match self {
            Ignition::Tfi(t) => t.shape(signature),
            Ignition::Edis(e) => e.shape(),
        }
    }

    /// The module (re)gains power with the engine: line up with the output's counters.
    pub fn attach(&mut self, spark_out: &HsoPinRecord) {
        match self {
            Ignition::Tfi(t) => t.attach(spark_out),
            Ignition::Edis(e) => e.lose_sync(),
        }
    }

    /// The module's spark output since the last call.
    pub fn measure(&mut self, so: SparkOut, crank: &Crank, g: &EngineGeometry, m: Moment, out: &mut IgnOut) {
        match self {
            Ignition::Tfi(t) => t.measure(so.record, crank, g, m.now, m.faults, out),
            Ignition::Edis(e) => e.measure(so.edges, m.now, m.rpm, m.faults, m.sps),
        }
    }

    /// PIP edges and firings for a window of a turning crank.
    pub fn schedule(&mut self, crank: &mut Crank, w: &Window, g: &EngineGeometry, shape: &PipShape, faults: Faults, out: &mut IgnOut) {
        match self {
            Ignition::Tfi(t) => t.schedule(crank, w, g, shape, faults, out),
            Ignition::Edis(e) => e.schedule(crank, w, g, shape, faults, out),
        }
    }

    /// A window with the crank stopped (key on), at `sps` states per second.
    pub fn idle(&mut self, now: u64, end: u64, out: &mut IgnOut, sps: f64) {
        if let Ignition::Edis(e) = self {
            e.idle(now, end, out, sps);
        }
    }

    /// The module's state; its parameters' times in µs at `sps` states per second.
    pub fn status(&self, sps: f64) -> IgnitionStatus {
        match self {
            Ignition::Tfi(t) => IgnitionStatus {
                kind: IgnitionKind::Tfi,
                synced: true,
                los: t.los,
                decoded_adv: t.decoded,
                fired_adv: t.fired,
                saw_us: None,
                msd: false,
                msd_enabled: false,
                bad_reads: 0,
                rejects: 0,
                missing: 0,
                coil_fires: vec![t.fires],
                coil_pins: Vec::new(),
                los_fires: t.los_fires,
                misses: t.misses,
                idm_pulses: t.fires,
                cto_pulses: None,
                params: vec![
                    Param { name: "pip_rise_btdc", value: t.p.rise_btdc, label: "FACT", source: "A9L SPOUT arithmetic (engine-sim-a9l.md §5.5)" },
                    Param { name: "pip_duty", value: t.p.duty, label: "FACT", source: "45-55 % accepted (engine-sim-a9l.md §1)" },
                    Param { name: "signature_duty", value: t.p.signature_duty, label: "INFERENCE", source: "Sigkal 30-40 %" },
                    Param { name: "los_after_pip_periods", value: t.p.los_periods, label: "UNKNOWN (default)", source: "TFI fires on PIP with SPOUT open; the threshold is chosen" },
                ],
            },
            Ignition::Edis(e) => {
                let coils = e.p.variant.cylinders() as usize / 2;
                IgnitionStatus {
                    kind: IgnitionKind::Edis(e.p.variant),
                    synced: e.synced(),
                    los: e.saw().los,
                    decoded_adv: e.saw().latched,
                    fired_adv: e.fired,
                    saw_us: e.saw().last_width_us,
                    msd: e.saw().msd,
                    msd_enabled: e.saw().msd_enabled,
                    bad_reads: e.saw().bad_reads(),
                    rejects: e.rejects,
                    missing: e.missing,
                    coil_fires: e.coil_fires[..coils].to_vec(),
                    coil_pins: e.p.variant.coil_pins().to_vec(),
                    los_fires: e.los_fires,
                    misses: e.misses,
                    idm_pulses: e.idm_pulses,
                    cto_pulses: (e.p.variant == EdisVariant::Edis4).then_some(e.cto_pulses),
                    params: e.params(sps),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The default machine rate these tests run at.
    const SPS: f64 = crate::periph::DEFAULT_STATES_PER_SECOND as f64;
    use crate::periph::HsoEdge;

    /// Runs the crank and ignition in 1 ms windows over `span` (machine states).
    fn run_windows(crank: &mut Crank, ign: &mut Ignition, g: &EngineGeometry, rpm: f64, span: std::ops::Range<u64>, out: &mut IgnOut) {
        let shape = ign.shape(true);
        let mut now = span.start;
        while now < span.end {
            if let Some(w) = crank.begin(now, now + 5_000, rpm, g, &shape, SPS) {
                ign.schedule(crank, &w, g, &shape, Faults::default(), out);
            }
            now += 5_000;
        }
    }

    #[test]
    fn coils_fire_their_wasted_spark_pairs() {
        // The pairs 360 degrees apart in each firing order, on the coil the drive order gives:
        // EDIS-6 A,C,B (A = 1&5, B = 2&6, C = 4&3), EDIS-8 the DAI pairs 1&6, 3&5, 7&4, 2&8,
        // EDIS-4 1&4, 3&2; TFI's one coil fires every cylinder in order.
        let g = |n| EngineGeometry::standard(n, 1.0).unwrap();
        assert_eq!(IgnitionKind::Edis(EdisVariant::Edis6).coil_cylinders(&g(6)), vec![vec![1, 5], vec![2, 6], vec![4, 3]]);
        assert_eq!(IgnitionKind::Edis(EdisVariant::Edis8).coil_cylinders(&g(8)), vec![vec![1, 6], vec![3, 5], vec![7, 4], vec![2, 8]]);
        assert_eq!(IgnitionKind::Edis(EdisVariant::Edis4).coil_cylinders(&g(4)), vec![vec![1, 4], vec![3, 2]]);
        assert_eq!(IgnitionKind::Tfi.coil_cylinders(&g(8)), vec![vec![1, 3, 7, 2, 6, 5, 4, 8]]);
    }

    #[test]
    fn geometry_derives_the_pip_rate_and_the_banks() {
        for (n, ppr, banks) in [(4u8, 2.0, 1), (6, 3.0, 2), (8, 4.0, 2)] {
            let g = EngineGeometry::standard(n, 3.0).unwrap();
            assert_eq!((g.pips_per_rev(), g.pips_per_cycle(), g.banks()), (ppr, n as u32, banks));
            assert_eq!(g.event_deg() * n as f64, 720.0);
        }
        assert!(EngineGeometry::standard(5, 2.5).is_none());
        let v8 = EngineGeometry::standard(8, 4.94).unwrap();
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
                let so = SparkOut { record: &rec, edges: &HsoEdgeRing::default() };
                ign.measure(so, &crank, &g, Moment { now: t, rpm, faults: Faults::default(), sps: SPS }, &mut o);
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
        let g = EngineGeometry::standard(8, 4.94).unwrap();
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
            let w = crank.begin(now, now + 5_000, *rpm, &g, &shape, SPS).unwrap();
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

    // ---------------------------------------------------------------------------- EDIS

    fn us(x: f64) -> u64 {
        (x * SPS / 1e6).round() as u64
    }

    /// What an EDIS run produced.
    struct EdisRun {
        m: EdisModel,
        out: IgnOut,
        g: EngineGeometry,
        /// SAW pulses the "module" sent: (event, start state, width µs).
        saws: Vec<(u64, u64, f64)>,
    }

    /// Drives an EDIS model on its own: the crank at `rpm` in 1 ms windows for `secs`, and a
    /// strategy that answers each PIP rise it sees (cylinder event k) with a SAW `saw(k)` µs wide
    /// starting `start_deg` of crank after the rise (A9L sends it 30° after).
    fn run_edis(v: EdisVariant, rpm: f64, secs: f64, start_deg: f64, saw: &dyn Fn(u64) -> Option<f64>, faults: Faults) -> EdisRun {
        run_edis_with(EdisParams::new(v), rpm, secs, start_deg, saw, faults)
    }

    /// [`run_edis`] with parameters other than the defaults.
    fn run_edis_with(p: EdisParams, rpm: f64, secs: f64, start_deg: f64, saw: &dyn Fn(u64) -> Option<f64>, faults: Faults) -> EdisRun {
        let g = EngineGeometry::standard(p.variant.cylinders(), 2.0).unwrap();
        let mut m = EdisModel::new(p);
        let shape = m.shape();
        let mut crank = Crank::new();
        let mut ring = HsoEdgeRing::default();
        let mut out = IgnOut::default();
        let mut saws = Vec::new();
        let mut now = 0;
        while (now as f64) < secs * SPS {
            m.measure(&ring, now, rpm, faults, SPS);
            let w = crank.begin(now, now + 5_000, rpm, &g, &shape, SPS).unwrap();
            let mut o = IgnOut::default();
            m.schedule(&mut crank, &w, &g, &shape, faults, &mut o);
            for &(at, line, level) in &o.edges {
                if line == Line::Pip && level {
                    let k = ((crank.angle_at(at) + shape.rise_btdc) / g.event_deg()).round() as u64;
                    if let Some(width) = saw(k) {
                        let start = at + (start_deg / w.dps).round() as u64;
                        ring.push(HsoEdge { state: start, high: true });
                        ring.push(HsoEdge { state: start + us(width), high: false });
                        saws.push((k, start, width));
                    }
                }
            }
            out.edges.extend(o.edges);
            out.sparks.extend(o.sparks);
            now += 5_000;
        }
        EdisRun { m, out, g, saws }
    }

    fn pip_rises(out: &IgnOut) -> Vec<u64> {
        out.edges.iter().filter(|e| e.1 == Line::Pip && e.2).map(|e| e.0).collect()
    }

    /// RUTH on BOB B1: a crank wheel whose gap is not where the stage expects it moves the stage's
    /// timing by the difference. The same SAW (29 degrees) fires at 29 degrees on the matched
    /// EDIS-6 wheel and 30 degrees earlier on a wheel with its gap at 90 degrees BTDC, PIP with it.
    #[test]
    fn a_wheel_off_the_stages_gap_shifts_its_timing() {
        let saw = |_k: u64| Some(793.6);
        let fired = |wheel: Option<f64>| {
            let mut p = EdisParams::new(EdisVariant::Edis6);
            p.wheel_gap_btdc = wheel;
            let r = run_edis_with(p, 1500.0, 1.0, 30.0, &saw, Faults::default());
            let late: Vec<f64> = r.out.sparks.iter().filter(|s| !s.los).map(|s| s.adv_deg).collect();
            let rise = r.m.shape().rise_btdc;
            (late.last().copied().expect("synced sparks"), rise)
        };
        let (matched, rise) = fired(None);
        assert!((matched - 29.0).abs() < 0.2 && rise == 10.0, "{matched} {rise}");
        assert_eq!(fired(Some(60.0)).0, matched, "the EDIS-6 wheel given as data changes nothing");
        let (off, rise) = fired(Some(90.0));
        assert!((off - matched - 30.0).abs() < 0.2 && rise == 40.0, "{off} {rise}");
    }

    /// FACT points of the SAW transfer function (research edis.md §3.1).
    #[test]
    fn saw_decodes_at_the_patent_points() {
        let p = EdisParams::new(EdisVariant::Edis6);
        let adv = |w: f64| match p.decode(us(w), false, 800.0, SPS) {
            SawRead::Valid { adv, msd: false } => adv,
            r => panic!("{w} µs: {r:?}"),
        };
        assert_eq!(adv(64.0), 57.5);
        assert!((adv(793.6) - 29.0).abs() < 0.1, "793.6 µs: {}", adv(793.6));
        assert_eq!(adv(1536.0), 0.0);
        assert_eq!(adv(1792.0), -10.0);
        assert_eq!(p.decode(us(1900.0), false, 800.0, SPS), SawRead::Invalid, "between the windows");
        assert_eq!(p.decode(us(40.0), false, 800.0, SPS), SawRead::Invalid);
        assert_eq!(p.decode(0, false, 800.0, SPS), SawRead::Missing);
    }

    /// The edges of the valid window and of the enable code: 64 and 1792 µs are in, a count
    /// either side is out; 2048 ± 64 µs is the code and 68 µs either side of 2048 is not.
    #[test]
    fn valid_window_and_enable_code_edges() {
        let p = EdisParams::new(EdisVariant::Edis8);
        let valid = |w: f64| matches!(p.decode(us(w), false, 800.0, SPS), SawRead::Valid { .. });
        assert!(valid(64.0) && valid(1792.0));
        assert_eq!(p.decode(us(60.0), false, 800.0, SPS), SawRead::Invalid, "one count short of 64 µs");
        assert_eq!(p.decode(us(1796.0), false, 800.0, SPS), SawRead::Invalid, "one count past 1792 µs (A9L's own upper clip)");
        for code in [1984.0, 2112.0] {
            assert_eq!(p.decode(us(code), false, 800.0, SPS), SawRead::EnableCode, "{code}");
        }
        for not_code in [1980.0, 2116.0] {
            assert_ne!(p.decode(us(not_code), false, 800.0, SPS), SawRead::EnableCode, "{not_code}");
        }
    }

    /// The module counts a 4 µs clock: widths within one count decode alike, each count is
    /// 0.15625°, and A9L's 1540 µs zero reads one count retarded.
    #[test]
    fn saw_is_quantised_to_the_4_us_clock() {
        let p = EdisParams::new(EdisVariant::Edis8);
        let adv = |w: f64| match p.decode(us(w), false, 800.0, SPS) {
            SawRead::Valid { adv, .. } => adv,
            r => panic!("{w} µs: {r:?}"),
        };
        for w in [1536.0, 1537.0, 1538.4, 1539.8] {
            assert_eq!(adv(w), 0.0, "{w} µs");
        }
        assert_eq!(adv(1540.0), -0.15625);
        assert_eq!(adv(1532.0), 0.15625);
        for w in (64..1792).step_by(7) {
            let a = adv(w as f64);
            assert!((a / 0.15625 - (a / 0.15625).round()).abs() < 1e-9, "{w} µs gives {a}, not a whole count");
        }
    }

    /// 2048 ±64 µs is the multi-spark enable code; after it, +2048 µs on a SAW asks for
    /// multi-spark at the same advance, below the RPM limit only.
    #[test]
    fn plus_2048_decodes_as_multi_spark_after_the_enable_code() {
        let mut p = EdisParams::new(EdisVariant::Edis8);
        for code in [1990.0, 2048.0, 2110.0] {
            assert_eq!(p.decode(us(code), false, 200.0, SPS), SawRead::EnableCode, "{code}");
        }
        match p.decode(us(2048.0 + 793.6), true, 900.0, SPS) {
            SawRead::Valid { adv, msd: true } => assert!((adv - 29.0).abs() < 0.1),
            r => panic!("{r:?}"),
        }
        assert_eq!(p.decode(us(2048.0 + 793.6), false, 900.0, SPS), SawRead::Invalid, "no enable code first");
        assert_eq!(p.decode(us(2048.0 + 793.6), true, 1500.0, SPS), SawRead::Invalid, "above the RPM limit");
        p.msd_counter = MsdCounter::Saturate;
        assert_eq!(p.decode(us(2048.0 + 793.6), true, 900.0, SPS), SawRead::Invalid, "a saturating counter cannot read it");
        // End to end at 900 RPM: the code first, then +2048 µs SAWs.
        let r = run_edis(EdisVariant::Edis8, 900.0, 1.0, 30.0, &|k| Some(if k < 8 { 2048.0 } else { 2048.0 + 793.6 }), Faults::default());
        let st = Ignition::Edis(Box::new(r.m.clone())).status(SPS);
        assert!(st.msd && st.msd_enabled && !st.los, "{st:?}");
        let last = r.out.sparks.last().unwrap();
        assert!((last.adv_deg - 29.0625).abs() < 1e-9 && last.sparks == 3, "{last:?}");
    }

    /// One PIP per cylinder event: 2, 3 and 4 per revolution, evenly spaced, from the moment of
    /// sync on.
    #[test]
    fn edis_pip_rate_is_half_the_cylinder_count_per_rev() {
        for (v, ppr) in [(EdisVariant::Edis4, 2), (EdisVariant::Edis6, 3), (EdisVariant::Edis8, 4)] {
            let r = run_edis(v, 1000.0, 1.0, 30.0, &|_| None, Faults::default());
            let rises = pip_rises(&r.out);
            let period = SPS * 60.0 / (1000.0 * ppr as f64); // 30, 20, 15 ms
            assert!(rises.windows(2).all(|w| ((w[1] - w[0]) as f64 - period).abs() <= 1.0), "{v:?}");
            assert!((rises.len() as i64 - (1000 / 60 * ppr) as i64).abs() <= ppr as i64, "{v:?}: {} rises in 1 s", rises.len());
            assert!(r.out.edges.iter().filter(|e| e.1 == Line::Pip).all(|e| e.0 >= r.m.sync_at().unwrap().1));
            // 50 % duty: each rise is followed by a fall half a period later.
            let pip: Vec<(u64, bool)> = r.out.edges.iter().filter(|e| e.1 == Line::Pip).map(|e| (e.0, e.2)).collect();
            assert!(pip[0].1, "{v:?}: starts with a rise");
            for p in pip.as_chunks::<2>().0 {
                assert!(p[0].1 && !p[1].1);
                assert!(((p[1].0 - p[0].0) as f64 - 0.5 * period).abs() <= 1.0, "{v:?}: high {} of {period}", p[1].0 - p[0].0);
            }
        }
    }

    /// Nothing comes out until the missing tooth has passed: no PIP and no spark before sync,
    /// which on EDIS-4 from this crank position takes 290° of crank.
    #[test]
    fn no_pip_or_spark_before_the_gap() {
        let r = run_edis(EdisVariant::Edis4, 600.0, 0.3, 30.0, &|_| None, Faults::default());
        let (angle, state) = r.m.sync_at().unwrap();
        // The crank starts at −10° (a PIP rise); the gap is at 90° BTDC of cylinder 1, so the first
        // tooth after it passes at 360 − 90 + 10 = 280°.
        assert_eq!(angle, 280.0);
        assert!(state > 0 && r.m.synced());
        let first_pip = pip_rises(&r.out)[0];
        let first_spark = r.out.sparks[0].state;
        assert!(first_pip > state && first_spark > state, "sync {state}, PIP {first_pip}, spark {first_spark}");
        assert!(r.out.sparks[0].los, "it starts on LOS timing");
    }

    /// The gap is at 90°, 60° and 50° BTDC of cylinder 1 on EDIS-4, -6 and -8: from a crank start
    /// at −10°, sync comes one tooth after it, at 360 − gap + 10°.
    #[test]
    fn sync_follows_each_variants_gap() {
        for (v, sync) in [(EdisVariant::Edis4, 280.0), (EdisVariant::Edis6, 310.0), (EdisVariant::Edis8, 320.0)] {
            let r = run_edis(v, 600.0, 0.3, 30.0, &|_| None, Faults::default());
            let (angle, state) = r.m.sync_at().unwrap();
            assert_eq!(angle, sync, "{v:?}");
            // At 600 RPM (3.6° per ms) the crank reaches that angle (from −10°) at this state.
            assert_eq!(state, us((sync + 10.0) / 3.6 * 1000.0), "{v:?}");
            assert!(pip_rises(&r.out)[0] > state && r.out.sparks[0].state > state, "{v:?}");
        }
    }

    /// Bad or missing SAWs: the module keeps the last valid advance for `los_after − 1` events,
    /// then fires on LOS (10° BTDC). It starts on LOS, and a valid SAW brings the advance back.
    #[test]
    fn los_after_n_bad_reads_and_back() {
        let r = run_edis(EdisVariant::Edis8, 1500.0, 1.0, 30.0, &|k| (!(20..60).contains(&k)).then_some(793.6), Faults::default());
        let los: Vec<bool> = r.out.sparks.iter().map(|s| s.los).collect();
        let runs: Vec<(bool, usize)> = los.chunk_by(|a, b| a == b).map(|c| (c[0], c.len())).collect();
        assert_eq!(runs.iter().map(|r| r.0).collect::<Vec<_>>(), [true, false, true, false], "LOS, SAW, LOS, SAW: {runs:?}");
        let sent_before_gap = r.saws.iter().filter(|s| s.0 < 20).count();
        // Each SAW decides the event two after its PIP; after the last, four more reuse it: the
        // fifth bad read ([DAI]'s five cylinder events, the default) gives LOS. The first two
        // valid reads leave the module on LOS (the recovery count 3 since EEC-V V4c, so the run
        // off LOS is two events shorter than at the old count of 1).
        assert_eq!(EdisParams::new(EdisVariant::Edis8).los_after, 5);
        assert_eq!(runs[1].1, sent_before_gap + 4 - 2);
        for s in &r.out.sparks {
            let want = if s.los { 10.0 } else { 29.0625 };
            assert_eq!(s.adv_deg, want);
        }
        assert!(!r.m.los() && r.m.missing >= 5);
    }

    /// Wasted spark on EDIS-6: coil A fires 1 and 5, C fires 4 and 3, B fires 2 and 6 (drive
    /// order A, C, B), each coil once per revolution, each at TDC − advance.
    #[test]
    fn wasted_spark_pairs_and_coil_order() {
        let r = run_edis(EdisVariant::Edis6, 1200.0, 1.0, 30.0, &|_| Some(793.6), Faults::default());
        let pair_coil = |c: u8| match c {
            1 | 5 => 0,
            4 | 3 => 2,
            2 | 6 => 1,
            _ => unreachable!(),
        };
        for s in &r.out.sparks {
            let partner = s.partner.unwrap();
            assert_eq!(pair_coil(s.cyl), pair_coil(partner), "{s:?}");
            assert_ne!(s.cyl, partner);
            assert_eq!(s.coil, pair_coil(s.cyl), "{s:?}");
        }
        let firing: Vec<u8> = r.out.sparks.iter().take(6).map(|s| s.coil).collect();
        let a = firing.iter().position(|&c| c == 0).unwrap();
        assert_eq!(firing[a..a + 3], [0, 2, 1], "drive order A, C, B");
        let fires = Ignition::Edis(Box::new(r.m.clone())).status(SPS).coil_fires;
        assert_eq!(fires.len(), 3);
        assert!(fires.iter().all(|&n| (n as i64 - 20).abs() <= 1), "each coil once per rev (20 revs): {fires:?}");
        // Timed at TDC − advance: the crank angle at each firing, from the PIP that follows it.
        let g = &r.g;
        let rises = pip_rises(&r.out);
        let spp = SPS * 60.0 / (1200.0 * 3.0);
        for s in r.out.sparks.iter().filter(|s| !s.los) {
            let next_rise = *rises.iter().find(|&&t| t > s.state).unwrap_or(&u64::MAX);
            if next_rise == u64::MAX {
                continue;
            }
            // The rise after the spark is at TDC − 10° (spark at TDC − 29.06°): 19.06° later.
            let deg = (next_rise - s.state) as f64 / spp * g.event_deg();
            assert!((deg - (29.0625 - 10.0)).abs() < 0.01, "{deg}");
        }
    }

    /// Wasted spark on all three variants, by the pairs of research edis.md §8: EDIS-4 A = 1/4,
    /// B = 3/2; EDIS-6 A = 1/5, C = 4/3, B = 2/6; EDIS-8 (round robin) A = 1/6, B = 3/5,
    /// C = 7/4, D = 2/8. Each coil fires its pair in turn.
    #[test]
    fn coil_pairs_for_every_variant() {
        // (variant, (cylinder, partner, coil) for each pair, drive order)
        type Case = (EdisVariant, &'static [(u8, u8, u8)], &'static [u8]);
        let cases: [Case; 3] = [
            (EdisVariant::Edis4, &[(1, 4, 0), (3, 2, 1)], &[0, 1]),
            (EdisVariant::Edis6, &[(1, 5, 0), (4, 3, 2), (2, 6, 1)], &[0, 2, 1]),
            (EdisVariant::Edis8, &[(1, 6, 0), (3, 5, 1), (7, 4, 2), (2, 8, 3)], &[0, 1, 2, 3]),
        ];
        for (v, pairs, drive) in cases {
            let r = run_edis(v, 1200.0, 0.5, 30.0, &|_| Some(793.6), Faults::default());
            for s in &r.out.sparks {
                let &(a, b, coil) = pairs.iter().find(|p| p.0 == s.cyl || p.1 == s.cyl).unwrap();
                assert_eq!((s.coil, s.partner), (coil, Some(if s.cyl == a { b } else { a })), "{v:?}: {s:?}");
            }
            let coils: Vec<u8> = r.out.sparks.iter().map(|s| s.coil).collect();
            let a = coils.iter().position(|&c| c == 0).unwrap();
            assert_eq!(coils[a..a + drive.len()], *drive, "{v:?} drive order");
        }
    }

    /// The read at 10° ATDC of event j decides event j + 1 (research edis.md §3.3: the value
    /// read is used for the next firing). A9L answers the PIP of event k with a SAW 30° after it,
    /// which the read of event k + 1 takes, so the SAW for PIP 20 fires event 22, 130.94° of
    /// crank after the SAW started on EDIS-8, and no other event.
    #[test]
    fn the_read_after_a_saw_decides_the_next_event() {
        let r = run_edis(EdisVariant::Edis8, 1500.0, 1.0, 30.0, &|k| Some(if k == 20 { 793.6 } else { 1536.0 }), Faults::default());
        let saw = r.saws.iter().find(|s| s.0 == 20).unwrap();
        let odd: Vec<&SparkEvent> = r.out.sparks.iter().filter(|s| !s.los && s.adv_deg != 0.0).collect();
        assert_eq!(odd.len(), 1, "{odd:?}");
        assert!((odd[0].adv_deg - 29.0625).abs() < 1e-9);
        assert_eq!(odd[0].cyl, r.g.cyl_of_event(22));
        let deg = (odd[0].state - saw.1) as f64 * 6.0 * 1500.0 / SPS;
        assert!((deg - (2.0 * 90.0 - 20.0 - 29.0625)).abs() < 0.05, "{deg}° after the SAW started");
    }

    /// One 512 µs IDM pulse per firing; an open coil neither fires nor pulses IDM.
    #[test]
    fn idm_per_firing_and_none_for_an_open_coil() {
        let faults = Faults { coil_open: 0b010, ..Faults::default() };
        let r = run_edis(EdisVariant::Edis6, 1200.0, 1.0, 30.0, &|_| Some(793.6), faults);
        let idm: Vec<(u64, bool)> = r.out.edges.iter().filter(|e| e.1 == Line::Idm).map(|e| (e.0, e.2)).collect();
        let rises = idm.iter().filter(|e| e.1).count();
        assert_eq!(rises, r.out.sparks.len(), "an IDM pulse per firing");
        assert!(idm.chunks(2).all(|p| p[1].0 - p[0].0 == us(512.0)), "512 µs wide");
        assert!(r.out.sparks.iter().all(|s| s.coil != 1 && ![2, 6].contains(&s.cyl)), "coil B (2 and 6) is dead");
        assert!(r.m.misses >= 19 && r.m.coil_fires[1] == 0);
        assert!(r.m.coil_fires[0] >= 19 && r.m.coil_fires[2] >= 19);
    }

    /// The accumulator is read and cleared at 10° ATDC: a SAW that spans the read point is split
    /// between two reads, and each part decodes as a SAW of its own. (With the same SAW every
    /// event the parts add back up, tail of one and head of the next; a lone SAW shows it.)
    #[test]
    fn a_saw_across_the_read_point_is_split() {
        // EDIS-8 at 1000 RPM (6°/ms): the read point is 110° after a PIP rise. One 793.6 µs SAW
        // (4.76°) for event 20. Starting 30° after the rise it is read whole (29.06°); starting
        // 108° after, 2° (333 µs: 47.03°) falls before the read and 460 µs (42.03°) after it.
        let fired = |start: f64| {
            // One valid read must end LOS here: the recovery count is 1 for this test of the
            // accumulator (EEC-V V4c made the default 3).
            let mut p = EdisParams::new(EdisVariant::Edis8);
            p.los_exit_after = 1;
            let r = run_edis_with(p, 1000.0, 1.0, start, &|k| (k == 20).then_some(793.6), Faults::default());
            assert_eq!(r.saws.len(), 1);
            let mut a: Vec<f64> = r.out.sparks.iter().filter(|s| !s.los).map(|s| (s.adv_deg * 100.0).round() / 100.0).collect();
            a.dedup();
            a
        };
        assert_eq!(fired(30.0), [29.06], "read whole");
        assert_eq!(fired(108.0), [47.03, 42.03], "split across the read point");
    }

    /// The IDM pulse follows its own spark by `idm_delay`, also when the spark was decided after
    /// its firing angle had passed (EDIS-8 at 6000 RPM and 57° advance: the read point is only
    /// 23° before the next firing, less than one 1 ms step). Such a spark keeps its angle and its
    /// IDM edge is stamped in the past.
    #[test]
    fn idm_follows_each_spark_even_when_decided_late() {
        let r = run_edis(EdisVariant::Edis8, 6000.0, 1.0, 30.0, &|_| Some(68.0), Faults::default());
        let rises: Vec<u64> = r.out.edges.iter().filter(|e| e.1 == Line::Idm && e.2).map(|e| e.0).collect();
        assert_eq!(rises.len(), r.out.sparks.len());
        let delay = EdisParams::new(EdisVariant::Edis8).idm_delay;
        let fast: Vec<&SparkEvent> = r.out.sparks.iter().filter(|s| !s.los).collect();
        assert!(fast.len() > 350 && fast.iter().all(|s| (s.adv_deg - 57.34375).abs() < 1e-9));
        for (s, &idm) in r.out.sparks.iter().zip(&rises) {
            assert_eq!(idm, s.state + delay, "{s:?}");
        }
    }

    /// The optional low-RPM LOS taper ([MM], single source): set to 400 RPM from TDC, LOS fires
    /// at 5° at 200 RPM and 7.5° at 300 RPM, and the sparks land there against the PIP rise at
    /// 10° BTDC. Off (the default), LOS is 10° at the PIP rise at any RPM.
    #[test]
    fn los_taper_below_400_rpm_when_set() {
        let mut p = EdisParams::new(EdisVariant::Edis6);
        p.los_taper_rpm = 400.0;
        p.los_taper_from_adv = 0.0;
        for (params, rpm, want) in [(p, 200.0, 5.0), (p, 300.0, 7.5), (p, 600.0, 10.0), (EdisParams::new(EdisVariant::Edis6), 200.0, 10.0)] {
            let r = run_edis_with(params, rpm, 2.0, 30.0, &|_| None, Faults::default());
            assert!(r.out.sparks.len() > 5 && r.out.sparks.iter().all(|s| s.los && (s.adv_deg - want).abs() < 1e-9), "{rpm} RPM: {:?}", r.out.sparks[0]);
            let rises = pip_rises(&r.out);
            let dps = 6.0 * rpm / SPS;
            for s in &r.out.sparks {
                let rise = *rises.iter().rev().find(|&&t| t <= s.state).unwrap();
                let after = (s.state - rise) as f64 * dps;
                assert!((after - (10.0 - want)).abs() < 0.01, "{rpm} RPM: {after}° after the PIP rise");
            }
        }
    }

    /// `los_exit_after` valid reads in a row end LOS: at the default 3 (EEC-V V4c, its source the
    /// fordscorpio page), the module stays on LOS for two more events after the SAW comes back
    /// (and at the start) than at 1.
    #[test]
    fn edis_recovers_after_three() {
        let saw = |k: u64| (!(20..60).contains(&k)).then_some(793.6);
        let runs = |p: EdisParams| {
            let r = run_edis_with(p, 1500.0, 1.0, 30.0, &saw, Faults::default());
            let los: Vec<bool> = r.out.sparks.iter().map(|s| s.los).collect();
            los.chunk_by(|a, b| a == b).map(|c| (c[0], c.len())).collect::<Vec<_>>()
        };
        assert_eq!(EdisParams::new(EdisVariant::Edis8).los_exit_after, 3);
        let mut p = EdisParams::new(EdisVariant::Edis8);
        p.los_exit_after = 1;
        let one = runs(p);
        let three = runs(EdisParams::new(EdisVariant::Edis8));
        assert_eq!(one.iter().map(|r| r.0).collect::<Vec<_>>(), [true, false, true, false]);
        assert_eq!(three.iter().map(|r| r.0).collect::<Vec<_>>(), [true, false, true, false]);
        assert_eq!((three[0].1, three[2].1), (one[0].1 + 2, one[2].1 + 2), "{one:?} {three:?}");
    }

    /// `idm_per_spark`: a multi-spark event pulses IDM once per spark, 10° apart; by default once
    /// per event.
    #[test]
    fn idm_per_spark_with_multi_spark_when_set() {
        let saw = |k: u64| Some(if k < 8 { 2048.0 } else { 2048.0 + 793.6 });
        let mut p = EdisParams::new(EdisVariant::Edis8);
        for (per_spark, want) in [(false, 1u8), (true, 3)] {
            p.idm_per_spark = per_spark;
            let r = run_edis_with(p, 900.0, 1.0, 30.0, &saw, Faults::default());
            let last = r.out.sparks.last().unwrap();
            assert_eq!(last.sparks, 3, "multi-spark: {last:?}");
            let rises: Vec<u64> = r.out.edges.iter().filter(|e| e.1 == Line::Idm && e.2 && e.0 >= last.state).map(|e| e.0).collect();
            assert_eq!(rises.len() as u8, want, "per spark {per_spark}");
            assert_eq!(rises[0], last.state + p.idm_delay);
            if per_spark {
                let spacing = (10.0 / (6.0 * 900.0 / SPS)).round() as u64;
                assert!(rises.windows(2).all(|w| w[1] - w[0] == spacing), "{rises:?}");
            }
        }
    }

    /// `idm_inverted`: the line is raised to rest once, then every pulse (firing or key-on
    /// heartbeat) is low for its width.
    #[test]
    fn inverted_idm_rests_high_and_pulses_low() {
        let mut p = EdisParams::new(EdisVariant::Edis6);
        p.idm_inverted = true;
        let mut m = EdisModel::new(p);
        let mut out = IgnOut::default();
        let mut now = 0;
        while now < 2_000_000 {
            m.idle(now, now + 5_000, &mut out, SPS);
            now += 5_000;
        }
        let edges: Vec<(u64, bool)> = out.edges.iter().map(|e| (e.0, e.2)).collect();
        assert_eq!(edges[..3], [(0, true), (us(262_144.0), false), (us(262_144.0 + 64.0), true)]);
        let r = run_edis_with(p, 1200.0, 0.5, 30.0, &|_| Some(793.6), Faults::default());
        let idm: Vec<(u64, bool)> = r.out.edges.iter().filter(|e| e.1 == Line::Idm).map(|e| (e.0, e.2)).collect();
        assert_eq!(idm[0], (0, true), "rest level first");
        assert_eq!(idm.len(), 1 + 2 * r.out.sparks.len());
        for (s, pulse) in r.out.sparks.iter().zip(idm[1..].chunks(2)) {
            assert_eq!(pulse, [(s.state + p.idm_delay, false), (s.state + p.idm_delay + us(512.0), true)]);
        }
    }

    /// Parameters a source states but no scope has checked are labelled as such, and every new
    /// UNKNOWN behaviour is reported as a default.
    #[test]
    fn unscoped_and_default_parameters_are_labelled() {
        let params = EdisModel::new(EdisParams::new(EdisVariant::Edis6)).params(SPS);
        let with = |label: &str| params.iter().filter(|p| p.label == label).map(|p| p.name).collect::<Vec<_>>();
        assert_eq!(with(UNSCOPED), ["read_atdc", "valid_min_us", "valid_max_us", "msd_code_us", "idm_us", "idm_koeo_period_ms"]);
        let defaults = with("UNKNOWN (default)");
        for name in ["los_after", "los_taper_rpm", "los_taper_from_adv", "idm_per_spark", "idm_inverted", "pip_rise_btdc"] {
            assert!(defaults.contains(&name), "{name}: {defaults:?}");
        }
        // EEC-V V4c: the recovery count has a source now.
        assert_eq!(with("INFERENCE"), ["los_exit_after"]);
        assert_eq!(with("FACT"), ["gap_btdc", "clock_us", "zero_us", "los_adv"]);
    }

    /// Key on, engine stopped: a 64 µs IDM pulse every 262.144 ms.
    #[test]
    fn idm_heartbeat_with_the_engine_stopped() {
        let mut m = EdisModel::new(EdisParams::new(EdisVariant::Edis6));
        let mut out = IgnOut::default();
        let mut now = 0;
        while now < 5_000_000 {
            m.idle(now, now + 5_000, &mut out, SPS);
            now += 5_000;
        }
        let rises: Vec<u64> = out.edges.iter().filter(|e| e.2).map(|e| e.0).collect();
        assert_eq!(rises.len(), 3, "{rises:?}");
        assert!(rises.windows(2).all(|w| w[1] - w[0] == us(262_144.0)));
        assert!(out.edges.chunks(2).all(|p| p[1].0 - p[0].0 == us(64.0)));
    }
}
