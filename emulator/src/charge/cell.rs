//! A conditional cycle at a published operating point. Reading an estimate
//! never advances the crank or counts a publication as a physical event.
use super::{field, ChargeError, ChargePlant, ChargeProfile, Fill, MAX_PROFILE_BYTES};
use crate::cycle::{cycle, CycleEngine, CycleIn, CycleOut, EnginePre, FuelProps};
use crate::defs::{Doc, EngineDef};
use crate::toml::{parse_toml, Value};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) struct Cell {
    id: String,
    src: String,
    pre: Arc<EnginePre>,
    conditions: CycleIn,
    manifold_pa: f64,
    exhaust_pa: f64,
    pub(super) max_age: u64,
    pub(super) max_speed_age: Option<u64>,
    pub(super) drive: Option<super::shaft::Drive>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargeCycle {
    pub input: CycleIn,
    pub output: CycleOut,
    /// All cylinders at this point, after pumping and friction.
    pub brake_nm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CycleStatus {
    Detached,
    Waiting,
    Stale,
    SpeedUnobserved,
    SpeedStale,
    Stopped,
    Invalid,
    Point(ChargeCycle),
}

impl Cell {
    fn parse(profile: &ChargeProfile, engine: &str, cell: &str) -> Result<Self, ChargeError> {
        if engine.len() > MAX_PROFILE_BYTES || cell.len() > MAX_PROFILE_BYTES {
            return Err(field("size"));
        }
        let doc = Doc::parse(engine, "charge_engine").map_err(|e| ChargeError::Syntax(e.to_string()))?;
        let def = EngineDef::from_doc(&doc).map_err(|e| ChargeError::Syntax(e.to_string()))?;
        let valves = doc.field("geometry.valves_per_cyl").filter(|v| v.dimension() == Some("1")).and_then(|v| v.si());
        // Nominal litres are specified to one decimal place. Check compatibility
        // with swept geometry, but never use it to compute trapped air.
        let litres = def.displacement_m3() * 1000.0;
        if def.cylinders != u32::from(profile.cylinders) || valves != Some(f64::from(profile.valves_per_cylinder))
            || !litres.is_finite() || (litres - profile.litres).abs() > 0.05 {
            return Err(ChargeError::Mismatch("engine geometry"));
        }
        let t = parse_toml(cell).map_err(|e| ChargeError::Syntax(e.to_string()))?;
        let src = t.get("src").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(|| field("src"))?;
        let number = |k: &str, min: f64, max: f64| {
            t.get(k).and_then(Value::as_f64).filter(|v| (min..=max).contains(v)).ok_or_else(|| field(k))
        };
        let conditions = CycleIn {
            // Supplied only by the accepted fill, not configurable by cell.
            rpm: 0.0, m_air: 0.0,
            lambda: number("lambda", 0.1, 10.0)?,
            xr: number("residual_fraction", 0.0, 0.95)?,
            t_fresh: number("fresh_k", 100.0, 1000.0)?,
            t_res: number("residual_k", 100.0, 3000.0)?,
            t_wall: number("wall_k", 100.0, 1500.0)?,
            spark_btdc: number("spark_btdc_deg", -90.0, 90.0)?,
            octane: number("octane", 1.0, 200.0)?,
            fuel: FuelProps {
                stoich: number("stoich", 1.0, 100.0)?,
                lhv: number("lhv_j_kg", 1.0, 2e8)?,
            },
        };
        let manifold_pa = number("manifold_pa", 1.0, 2e6)?;
        let exhaust_pa = number("exhaust_pa", 1.0, 2e6)?;
        let age_limit = |key| {
            let states = (number(key, 0.001, 10000.0)? * profile.clock as f64 / 1000.0).floor() as u64;
            if states == 0 { Err(field(key)) } else { Ok(states) }
        };
        let max_age = age_limit("max_age_ms")?;
        let max_speed_age = if t.get("max_speed_age_ms").is_some() {
            if profile.speed_sites.is_empty() { return Err(field("max_speed_age_ms requires a speed writer")) }
            Some(age_limit("max_speed_age_ms")?)
        } else { None };
        let drive = t.get("shaft").map(|v| super::shaft::Drive::parse(v, def.firing_order.clone())).transpose()?;
        if t.entries.len() != 13 + usize::from(drive.is_some()) + usize::from(max_speed_age.is_some()) {
            return Err(field("cell fields or age"));
        }
        Ok(Self {
            id: def.id.clone(), src: src.into(), pre: EnginePre::new(&CycleEngine::from_def(&def), 0.5),
            conditions, manifold_pa, exhaust_pa, max_age, max_speed_age, drive,
        })
    }

    /// Only a conditional point and the initial rotor speed depend on
    /// the controller estimate. Once moving, the shaft integrates work.
    pub(super) fn speed_issue(&self, f: Fill, now: u64) -> Option<CycleStatus> {
        let limit = self.max_speed_age?;
        match f.speed_age_at(now) {
            None => Some(CycleStatus::SpeedUnobserved),
            Some(age) if age > limit => Some(CycleStatus::SpeedStale),
            Some(_) => None,
        }
    }

    pub(super) fn evaluate(&self, f: Fill, rpm: f64) -> CycleStatus {
        if rpm <= 0.0 { return CycleStatus::Stopped }
        let input = CycleIn { rpm, m_air: f.grams * 0.001, ..self.conditions };
        let output = cycle(&self.pre, &input);
        let brake_nm = self.pre.brake_torque_nm(&output, rpm, self.manifold_pa, self.exhaust_pa);
        if ![brake_nm, output.work_j, output.pmax_pa, output.q_wall_j, output.q_fuel_j].iter().all(|x| x.is_finite()) {
            return CycleStatus::Invalid;
        }
        CycleStatus::Point(ChargeCycle { input, output, brake_nm })
    }
}

impl ChargePlant {
    /// Validate both documents before replacing an existing model.
    pub fn set_engine(&mut self, engine: &str, cell: &str) -> Result<(), ChargeError> {
        if self.feedback.is_some() { return Err(ChargeError::Mismatch("detach feedback before changing engine")) }
        self.engine = Some(Arc::new(Cell::parse(&self.profile, engine, cell)?));
        self.rotor = None;
        Ok(())
    }

    pub fn engine_info(&self) -> Option<(&str, &str)> {
        self.engine.as_ref().map(|c| (c.id.as_str(), c.src.as_str()))
    }

    pub fn cycle_at(&self, states: u64) -> CycleStatus {
        let Some(cell) = &self.engine else { return CycleStatus::Detached };
        let Some(f) = self.last else { return CycleStatus::Waiting };
        if !states.checked_sub(f.states).is_some_and(|age| age <= cell.max_age) {
            return CycleStatus::Stale;
        }
        if f.rpm > 0.0 {
            if let Some(issue) = cell.speed_issue(f, states) { return issue }
        }
        cell.evaluate(f, f.rpm)
    }
}
