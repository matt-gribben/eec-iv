//! Even-fire, four-stroke dynamometer projection. Work is
//! distributed over a sector, not delivered as an impulse at a RAM write.
use super::cell::Cell;
use super::{field, ChargeError, ChargePlant, CycleStatus, Fill};
use crate::toml::Value;
use std::collections::VecDeque;
use std::f64::consts::PI;

const MAX_RPM: f64 = 20000.0;
const MAX_NM: f64 = 1e5;

#[derive(Clone, Debug)]
pub(super) struct Drive {
    src: String,
    order: Vec<u32>,
    inertia: f64,
    dyno: Brake,
    accessory: Option<Accessory>,
    limit: f64,
}

/// INFERENCE: an independent shaft-power demand with a low-speed torque
/// limit. Both values are test-cell inputs, not controller observations.
#[derive(Clone, Debug)]
struct Accessory {
    power_w: f64,
    max_nm: f64,
}

impl Accessory {
    fn parse(value: &Value) -> Result<Self, ChargeError> {
        let Value::Table(t) = value else { return Err(field("shaft.accessory")) };
        if t.entries.len() != 2 { return Err(field("shaft.accessory fields")) }
        let positive = |key: &str, max: f64| {
            t.get(key).and_then(Value::as_f64).filter(|&v| v > 0.0 && v <= max)
                .ok_or_else(|| field(&format!("shaft.accessory.{key}")))
        };
        Ok(Self {
            // Bound the request by the parser's torque and speed envelope.
            power_w: positive("power_w", MAX_NM * MAX_RPM * PI / 30.0)?,
            max_nm: positive("max_nm", MAX_NM)?,
        })
    }

    fn at(&self, omega: f64) -> f64 {
        // Compare powers before dividing, including in the limit at rest.
        if self.power_w >= self.max_nm * omega { self.max_nm } else { self.power_w / omega }
    }
}

#[derive(Clone, Debug)]
enum Brake {
    Fixed(f64),
    Curve(Vec<(f64, f64)>),
}

impl Brake {
    // A programmable brake sampled once per sector, not continuous drag.
    fn at(&self, rpm: f64) -> f64 {
        match self {
            Self::Fixed(nm) => *nm,
            Self::Curve(points) => {
                let hi = points.partition_point(|&(r, _)| r < rpm);
                if hi == 0 { return points[0].1 }
                let (a, x) = points[hi - 1];
                let Some(&(b, y)) = points.get(hi) else { return x };
                x + (rpm - a) / (b - a) * (y - x)
            }
        }
    }
}

impl Drive {
    pub(super) fn parse(value: &Value, order: Vec<u32>) -> Result<Self, ChargeError> {
        let Value::Table(t) = value else { return Err(field("shaft")) };
        let accessory = t.get("accessory").map(Accessory::parse).transpose()?;
        if t.entries.len() != 4 + usize::from(accessory.is_some()) { return Err(field("shaft fields")) }
        let src = t.get("src").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(|| field("shaft.src"))?;
        let number = |k: &str, lo: f64, hi: f64| {
            t.get(k).and_then(Value::as_f64).filter(|v| (lo..=hi).contains(v)).ok_or_else(|| field(k))
        };
        let limit = number("max_rpm", 1.0, MAX_RPM)?;
        let dyno = match (t.get("load_nm"), t.get("load_curve")) {
            (Some(_), None) => Brake::Fixed(number("load_nm", 0.0, MAX_NM)?),
            (None, Some(Value::Array(rows))) if (2..=64).contains(&rows.len()) => {
                let bad = || field("shaft.load_curve");
                let mut points = Vec::with_capacity(rows.len());
                for row in rows {
                    let Value::Table(p) = row else { return Err(bad()) };
                    let rpm = p.get("rpm").and_then(Value::as_f64).ok_or_else(bad)?;
                    let nm = p.get("nm").and_then(Value::as_f64).ok_or_else(bad)?;
                    if p.entries.len() != 2 || !(0.0..=MAX_RPM).contains(&rpm) || !(0.0..=MAX_NM).contains(&nm)
                        || points.last().is_some_and(|&(r, _)| r >= rpm) { return Err(bad()) }
                    points.push((rpm, nm));
                }
                if points[0].0 != 0.0 || points[points.len()-1].0 < limit { return Err(bad()) }
                Brake::Curve(points)
            }
            _ => return Err(field("shaft.load_nm or shaft.load_curve")),
        };
        Ok(Self {
            src: src.into(), order,
            inertia: number("inertia_kg_m2", 0.001, 1e4)?,
            dyno, accessory, limit: limit * PI / 30.0,
        })
    }

    pub(super) fn sector(&self) -> f64 { 4.0 * PI / self.order.len() as f64 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftStatus {
    Running,
    Stalled,
    Limit,
    Stale,
    LostSignal,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaftReading {
    pub status: ShaftStatus,
    /// Inclusive last model state integrated before a freshness timeout.
    /// A later fill can support a point without repairing that gap.
    pub stale_after_states: Option<u64>,
    pub origin_states: u64,
    pub rpm: f64,
    pub angle_deg: f64,
    pub kinetic_j: f64,
    /// Accumulated shaft work, including the fractional sector.
    pub brake_j: f64,
    pub dyno_j: f64,
    pub accessory_j: f64,
    /// Total resisting work: dynamometer plus accessory.
    pub load_j: f64,
    /// Only completed sectors are counted here. A misfire still turns the crank.
    pub completed: u64,
    pub burned: u64,
    pub air_kg: f64,
    pub last_cylinder: Option<u32>,
    pub latched_states: u64,
    pub latched_raw: u16,
}

/// The charge actually in use. This is not the latest ECU publication
/// or the last completed cylinder. Terminal projections retain this record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargeSector<'a> {
    /// First whole model state at or after the angular boundary.
    pub start_states: u64,
    pub cylinder: u32,
    pub fill: Fill,
    pub source: &'a str,
    pub start_rpm: f64,
    pub brake_nm: f64,
    pub dyno_nm: f64,
    pub accessory_nm: f64,
    /// Total resistance held over this sector.
    pub load_nm: f64,
    pub misfire: bool,
}

/// Bounded independently of run duration and debugger query frequency.
pub const SECTOR_HISTORY: usize = 32;

/// Completed model travel only. Fractional sectors, terminal or not,
/// belong to the current projection and are not included here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompletedSector {
    pub number: u64,
    pub cylinder: u32,
    pub start_states: u64,
    pub end_states: u64,
    pub fill: Fill,
    pub start_rpm: f64,
    pub end_rpm: f64,
    pub dyno_nm: f64,
    pub accessory_nm: f64,
    pub load_nm: f64,
    pub brake_j: f64,
    pub dyno_j: f64,
    pub accessory_j: f64,
    pub load_j: f64,
    pub misfire: bool,
}

/// Use the timing generator's rounding for angular events. Never round
/// a sector duration separately or feed the rounded time into the motion.
pub(super) fn state_at(origin: u64, clock: u64, elapsed_s: f64) -> u64 {
    origin.saturating_add((elapsed_s * clock as f64).ceil() as u64)
}

#[derive(Clone, Debug)]
pub(super) struct Rotor {
    reading: ShaftReading,
    latched: Option<Fill>,
    history: VecDeque<CompletedSector>,
    // All partial-sector results are recomputed from this anchor. A stop,
    // query or split run does not round time or re-sample the cylinder.
    start_s: f64,
    omega: f64,
    prior_j: f64,
    prior_dyno_j: f64,
    prior_accessory_j: f64,
    dyno_nm: f64,
    accessory_nm: f64,
    torque: f64,
    misfire: bool,
    mass_kg: f64,
}

impl Rotor {
    fn load_nm(&self) -> f64 { self.dyno_nm + self.accessory_nm }

    /// The elapsed time from the experiment origin to a given offset in
    /// this sector. None if motion terminates before the requested angle.
    pub(super) fn crossing(&self, d: &Drive, fraction: f64) -> Option<f64> {
        let delta = fraction * d.sector();
        let alpha = (self.torque - self.load_nm()) / d.inertia;
        let w2 = self.omega * self.omega + 2.0 * alpha * delta;
        if !(0.0..d.limit * d.limit).contains(&w2) { return None }
        Some(self.start_s + 2.0 * delta / (self.omega + w2.sqrt()))
    }

    fn new(cell: &Cell, d: &Drive, f: Fill) -> Self {
        let omega = f.rpm * PI / 30.0;
        let mut r = Self {
            reading: ShaftReading {
                status: ShaftStatus::Running, stale_after_states: None,
                origin_states: f.states, rpm: f.rpm, angle_deg: 0.0,
                kinetic_j: 0.5 * d.inertia * omega * omega, brake_j: 0.0,
                dyno_j: 0.0, accessory_j: 0.0, load_j: 0.0,
                completed: 0, burned: 0, air_kg: 0.0, last_cylinder: None,
                latched_states: f.states, latched_raw: f.raw,
            },
            latched: None,
            history: VecDeque::new(),
            start_s: 0.0, omega, prior_j: 0.0, prior_dyno_j: 0.0, prior_accessory_j: 0.0,
            dyno_nm: 0.0, accessory_nm: 0.0,
            torque: 0.0, misfire: true, mass_kg: 0.0,
        };
        if omega >= d.limit {
            r.reading.status = ShaftStatus::Limit;
        } else {
            r.latch(cell, d, f);
        }
        r
    }

    fn latch(&mut self, cell: &Cell, d: &Drive, f: Fill) {
        let CycleStatus::Point(c) = cell.evaluate(f, self.omega * 30.0 / PI) else {
            self.latched = None;
            self.reading.status = ShaftStatus::Invalid;
            return;
        };
        self.latched = Some(f);
        self.reading.latched_states = f.states;
        self.reading.latched_raw = f.raw;
        self.torque = c.brake_nm;
        self.dyno_nm = d.dyno.at(c.input.rpm);
        self.accessory_nm = d.accessory.as_ref().map_or(0.0, |a| a.at(self.omega));
        self.misfire = c.output.misfire;
        self.mass_kg = c.input.m_air;
    }

    fn advance(&mut self, cell: &Cell, d: &Drive, f: Fill, clock: u64, now: u64) {
        use ShaftStatus::*;
        let expiry = f.states.saturating_add(cell.max_age);
        let target = now.min(expiry).saturating_sub(self.reading.origin_states) as f64 / clock as f64;
        let step = d.sector();
        while self.reading.status == Running && target > self.start_s {
            let load_nm = self.load_nm();
            let alpha = (self.torque - load_nm) / d.inertia;
            // w1² = w0² + 2 a theta. Solve by mean speed, avoiding
            // cancellation for nearly balanced loads and division by zero.
            let w2 = self.omega * self.omega + 2.0 * alpha * step;
            let (duration, end, state) = if w2 <= 0.0 {
                (-self.omega / alpha, 0.0, Stalled)
            } else if w2 >= d.limit * d.limit {
                ((d.limit - self.omega) / alpha, d.limit, Limit)
            } else {
                let w = w2.sqrt();
                (2.0 * step / (self.omega + w), w, Running)
            };
            let edge = self.start_s + duration;
            if !edge.is_finite() || edge <= self.start_s {
                self.reading.status = Invalid;
                return;
            }
            let crossed = target >= edge;
            let dt = if crossed { duration } else { target - self.start_s };
            let w = if crossed { end } else { self.omega + alpha * dt };
            let delta = if crossed && state == Running { step } else { (self.omega + w) * dt * 0.5 };
            let r = &mut self.reading;
            let angle = step * r.completed as f64 + delta;
            r.angle_deg = angle.to_degrees();
            r.rpm = w * 30.0 / PI;
            r.kinetic_j = 0.5 * d.inertia * w * w;
            r.brake_j = self.prior_j + self.torque * delta;
            r.dyno_j = match d.dyno {
                Brake::Fixed(nm) => nm * angle,
                Brake::Curve(_) => self.prior_dyno_j + self.dyno_nm * delta,
            };
            r.accessory_j = self.prior_accessory_j + self.accessory_nm * delta;
            r.load_j = r.dyno_j + r.accessory_j;
            if !crossed { break }
            if state != Running {
                r.status = state;
                return;
            }
            // Record the completed cylinder before latching a possible
            // replacement. A single advance can span multiple boundaries.
            let Some(used) = self.latched else { r.status = Invalid; return };
            let cylinder = d.order[(r.completed % d.order.len() as u64) as usize];
            let dyno_j = self.dyno_nm * step;
            let accessory_j = self.accessory_nm * step;
            if self.history.len() == SECTOR_HISTORY { self.history.pop_front(); }
            self.history.push_back(CompletedSector {
                number: r.completed + 1, cylinder,
                start_states: state_at(r.origin_states, clock, self.start_s),
                end_states: state_at(r.origin_states, clock, edge),
                fill: used, start_rpm: self.omega * 30.0 / PI, end_rpm: r.rpm,
                dyno_nm: self.dyno_nm, accessory_nm: self.accessory_nm, load_nm,
                brake_j: self.torque * step, dyno_j, accessory_j, load_j: dyno_j + accessory_j,
                misfire: self.misfire,
            });
            r.last_cylinder = Some(cylinder);
            r.completed += 1;
            r.burned += u64::from(!self.misfire);
            r.air_kg += self.mass_kg;
            self.start_s = edge;
            self.omega = end;
            self.prior_j = r.brake_j;
            self.prior_dyno_j = r.dyno_j;
            self.prior_accessory_j = r.accessory_j;
            self.latch(cell, d, f);
        }
        if now > expiry && self.reading.status == Running {
            self.reading.status = Stale;
            self.reading.stale_after_states = Some(expiry);
        }
    }
}

impl ChargePlant {
    pub fn shaft_scenario(&self) -> Option<&str> {
        self.engine.as_ref()?.drive.as_ref().map(|d| d.src.as_str())
    }

    pub fn shaft(&self) -> Option<ShaftReading> {
        self.rotor.as_ref().map(|r| r.reading)
    }

    /// Oldest to newest. Resolve the selector against this same profile,
    /// never by comparing air values or consulting the current RAM flags.
    pub fn completed_sectors(&self) -> impl Iterator<Item = (&CompletedSector, &str)> {
        self.rotor.iter().flat_map(|r| r.history.iter())
            .map(|e| (e, self.profile.sources[e.fill.source].name.as_str()))
    }

    /// Preserve the source and timing as they were when the sector began.
    /// New estimates, including equal words, must not redate this cylinder.
    pub fn sector(&self) -> Option<ChargeSector<'_>> {
        let rotor = self.rotor.as_ref()?;
        let fill = rotor.latched?;
        let drive = self.engine.as_ref()?.drive.as_ref()?;
        let r = &rotor.reading;
        Some(ChargeSector {
            start_states: state_at(r.origin_states, self.profile.clock, rotor.start_s),
            cylinder: drive.order[(r.completed % drive.order.len() as u64) as usize],
            fill, source: &self.profile.sources[fill.source].name,
            start_rpm: rotor.omega * 30.0 / PI,
            brake_nm: rotor.torque, dyno_nm: rotor.dyno_nm, accessory_nm: rotor.accessory_nm,
            load_nm: rotor.load_nm(), misfire: rotor.misfire,
        })
    }

    pub(super) fn shaft_signal(&mut self) {
        let Some(cell) = &self.engine else { return };
        let Some(d) = &cell.drive else { return };
        match (self.rotor.as_mut(), self.last.filter(|f| f.rpm > 0.0)) {
            (None, Some(f)) if cell.speed_issue(f, f.states).is_none() => {
                self.rotor = Some(Rotor::new(cell, d, f));
            }
            (Some(r), None) if r.reading.status == ShaftStatus::Running => r.reading.status = ShaftStatus::LostSignal,
            _ => {}
        }
    }

    pub(crate) fn advance_shaft(&mut self, now: u64) {
        if let (Some(r), Some(cell), Some(f)) = (&mut self.rotor, &self.engine, self.last) {
            if let Some(d) = &cell.drive {
                r.advance(cell, d, f, self.profile.clock, now);
            }
        }
    }
}
