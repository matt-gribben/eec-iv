//! Engine simulator: the vehicle side of a running engine, as an [`InputModel`].
//!
//! It produces the crank signal (PIP with a signature pulse), ignition feedback (IDM), road
//! speed (VSS), the barometric sensor (BP) and every A/D sensor from a small engine model, and it
//! measures the module's outputs: the spark output (through the ignition model in
//! [`crate::ignition`], which fires the coils) and injector pulse widths from the HSO pins, and
//! idle-air and EGR duty from the LSO port.
//!
//! Everything runs on emulated time (machine states), never wall time. The physics steps every
//! [`STEP_STATES`] (1 ms); between steps the per-instruction work is a couple of compares.
//! The crank is a continuous angle ([`Crank`]); PIP edges are scheduled once each from it,
//! through [`Periph::schedule_hsi_edge`](crate::periph::Periph::schedule_hsi_edge), so they are
//! captured with exact timer tags. An RPM change applies from the next step.
//!
//! The engine's geometry (cylinders, firing order, banks, displacement) is in
//! [`EngineConfig::geometry`]; the PIP rate follows from it. It comes from the engine the
//! ledger's application links to ([`plant_def_for`]).
//!
//! What the strategy is wired to and how it reads its sensors comes from the engine profile of
//! its ledger ([`crate::ledger::EngineProfile`], held as [`EngineConfig::ledger`]): the PIP, IDM,
//! VSS, BP and spark pins, the injectors and their banks, the A/D channels, the resting input
//! counts, the ignition selector, and the sensor curves. The curves are the reference image's
//! bytes, used as plant constants: the sensors produce the voltages the stock calibration reads
//! back as the simulated value. A modified calibration does not move the plant. The engine model
//! itself (airflow, heat, voltages) is an INFERENCE built from generic numbers, labelled where it
//! matters.

use crate::cpu::Cpu;
use crate::defs::{EngineFileError, PlantDef};
use crate::harness::{BenchPlant, InputModel};
use crate::ledger::{AnalogIn, EngineProfile, LedgerRef, Pin, StrategyLedger};
use crate::ignition::{Crank, EdisVariant, EngineGeometry, Faults, IgnOut, Ignition, IgnitionKind, IgnitionStatus, Line, Moment, SparkOut, TfiParams, Window};
use crate::periph::{DEFAULT_STATES_PER_SECOND, HSO_EDGE_RING, HsoEdge, HsoEdgeRing, HsoPinRecord};
use crate::power::Supply;
use std::collections::VecDeque;
use std::ops::{Index, IndexMut};

/// The window an idle-air valve on an HSO channel is measured over: 50 ms at `sps` states per
/// second, whole cycles from the channel's edge ring (8 cycles at ANY1's 160 Hz).
fn isc_hso_window(sps: f64) -> u64 {
    (sps / 20.0) as u64
}

/// Physics step: 1 ms of emulated time.
pub const STEP_STATES: u64 = 5_000;

/// Exhaust delay line length, in steps (1 ms each).
const EXH_RING: usize = 1024;

/// Firings the torque model keeps (it uses a quarter of the cylinder count of them).
const RECENT_SPARKS: usize = 4;
/// The camshaft signal (`signal.cid`, when `[plant] driven_hsi` names it): high for one crank
/// revolution and low for the next, rising this many degrees after cylinder 1's compression
/// TDC. INFERENCE: where the cam sensor sits is hardware; the shape (both edges, one crank
/// revolution apart) is what VET1's handler 0x64DF checks (the rise at Synctr = PIPsC x 32, the
/// fall at PIPsC x 16), and 20 degrees keeps the edges between the PIP edges (rise 10 BTDC,
/// fall at least 35 ATDC). The engine file's `[plant] cid_rise` moves it (a module that syncs on
/// the fall: FTE1); this is the plant's own convention where the file gives none.
const CID_RISE_ATDC: f64 = 20.0;

/// Most banks an engine has.
pub const MAX_BANKS: usize = 2;

/// One value per bank of the engine (1 or 2). `Copy`, indexable and iterable by value like the
/// array it replaces; indexing past the bank count panics.
#[derive(Clone, Copy, PartialEq)]
pub struct PerBank {
    v: [f64; MAX_BANKS],
    n: u8,
}

impl PerBank {
    /// Zero for each of `banks` banks (1 or 2).
    pub fn new(banks: usize) -> PerBank {
        PerBank { v: [0.0; MAX_BANKS], n: banks.clamp(1, MAX_BANKS) as u8 }
    }

    pub fn len(&self) -> usize {
        self.n as usize
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn iter(&self) -> std::slice::Iter<'_, f64> {
        self.v[..self.n as usize].iter()
    }

    pub fn as_slice(&self) -> &[f64] {
        &self.v[..self.n as usize]
    }

    /// Mean over the banks.
    pub fn mean(&self) -> f64 {
        self.iter().sum::<f64>() / self.n as f64
    }

    /// The value of bank `b`, or of the last bank if there are fewer (a one-bank engine's
    /// second EGO input reads the first bank).
    pub fn bank_or_last(&self, b: usize) -> f64 {
        self.v[b.min(self.n as usize - 1)]
    }
}

impl Default for PerBank {
    fn default() -> Self {
        PerBank::new(1)
    }
}

impl std::fmt::Debug for PerBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl Index<usize> for PerBank {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        &self.v[..self.n as usize][i]
    }
}

impl IndexMut<usize> for PerBank {
    fn index_mut(&mut self, i: usize) -> &mut f64 {
        &mut self.v[..self.n as usize][i]
    }
}

impl IntoIterator for PerBank {
    type Item = f64;
    type IntoIter = std::iter::Take<std::array::IntoIter<f64, MAX_BANKS>>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.into_iter().take(self.n as usize)
    }
}

impl<'a> IntoIterator for &'a PerBank {
    type Item = &'a f64;
    type IntoIter = std::slice::Iter<'a, f64>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Where the ignition and the injectors are wired (HSI lines and HSO channels), from the engine
/// profile ([`IoMap::from_profile`]).
#[derive(Clone, Debug, PartialEq)]
pub struct IoMap {
    /// HSI line of PIP.
    pub pip_hsi: u8,
    /// HSI line of IDM.
    pub idm_hsi: u8,
    /// HSO channel of the module's spark output (SPOUT, or SAW for EDIS).
    pub spark_hso: u8,
    /// HSO channel of each injector, by injector number from 1. The fuel side: it stays the
    /// profile's injectors whatever ignition geometry is chosen.
    pub inj_hso: Vec<u8>,
    /// Bank (from 0) each injector feeds, in `inj_hso` order. The fuel side's banks, which feed
    /// the EGO sensors, are the strategy's and do not follow the ignition geometry: a synthetic
    /// EDIS-4 or EDIS-6 on a V8 strategy keeps its two banks of four.
    pub inj_bank: Vec<u8>,
}

impl IoMap {
    /// The profile's `pip`, `idm` and `spout` signals, its `inj1`... signals and
    /// `[plant] injector_banks`.
    pub fn from_profile(p: &EngineProfile) -> IoMap {
        IoMap { pip_hsi: p.pip_hsi, idm_hsi: p.idm_hsi, spark_hso: p.spark_hso, inj_hso: p.inj_hso.clone(), inj_bank: p.inj_bank.clone() }
    }

    /// Banks on the fuel side (1 or 2).
    pub fn fuel_banks(&self) -> usize {
        self.inj_bank.iter().copied().max().map_or(1, |b| b as usize + 1)
    }

    /// The bank injector `i` (from 0) feeds.
    pub fn injector_bank(&self, i: usize) -> usize {
        self.inj_bank.get(i).map_or(0, |&b| b as usize)
    }
}

/// A/D counts for a heated EGO sensor at `volts`, through the module's input stage.
/// FACT (research §7.1): the strategy reads < 855 counts as rich. INFERENCE: the stage inverts,
/// and 855 counts is the sensor's 0.45 V switch point; 0.85 V (rich) reads about 400 counts and
/// 0.05 V (lean) the top of the range. With `inverted = false` the sensor volts go straight in
/// (0.45 V would be 92 counts), the polarity the listing's comments suggest.
pub fn ego_counts(volts: f64, inverted: bool) -> u16 {
    let c = if inverted { 1367.0 - 1137.0 * volts } else { volts * 1023.0 / 5.0 };
    c.round().clamp(0.0, 1000.0) as u16
}

fn f_from_c(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

/// Where a spark at machine state `state` on cylinder `cyl` landed, degrees BTDC: the crank
/// angle at `state` against the nearest TDC of that cylinder. `None` if the cylinder is not in
/// the firing order.
/// The camshaft signal's edges in window `w`, each once: high from cylinder 1's TDC + `rise`
/// degrees ([`EngineConfig::cid_rise_deg`]) for 360 degrees, low for the next 360 (cylinder 1's TDC is at crank angle 0
/// mod 720, `EngineGeometry::tdc`). The first window, or one after the crank angle moved on by
/// more than half a cam turn or went back (a new geometry starts the crank over at 0), starts
/// at the next edge ahead.
fn cid_edges(next: &mut Option<(f64, bool)>, w: &Window, rise: f64, out: &mut Vec<(u64, bool)>) {
    let (mut angle, mut level) = match *next {
        Some((a, l)) if a >= w.theta_now - 360.0 && a <= w.theta_now + 720.0 => (a, l),
        _ => {
            let n = ((w.theta_now - rise) / 360.0).ceil();
            (rise + 360.0 * n, (n as i64).rem_euclid(2) == 0)
        }
    };
    while angle < w.theta_end {
        out.push((w.time_of(angle), level));
        angle += 360.0;
        level = !level;
    }
    *next = Some((angle, level));
}

fn landed_advance(crank: &Crank, g: &EngineGeometry, state: u64, cyl: u8) -> Option<f64> {
    let p = g.firing_order.iter().position(|&c| c == cyl)? as f64;
    let theta = crank.angle_at(state);
    let first = p * g.event_deg();
    let tdc = first + 720.0 * ((theta - first) / 720.0).round();
    Some(tdc - theta)
}

/// Which ignition module the engine has: as the calibration says (`Auto`), or forced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IgnitionChoice {
    /// From the calibration: EDIS-N when the profile's ignition selector byte is at least its
    /// `edis_from` (with no selector, when the profile's output is the SAW), with N from its
    /// PIPs-per-cycle scalar, else TFI.
    #[default]
    Auto,
    Tfi,
    Edis4,
    Edis6,
    Edis8,
}

impl IgnitionChoice {
    pub const ALL: [IgnitionChoice; 5] = [IgnitionChoice::Auto, IgnitionChoice::Tfi, IgnitionChoice::Edis4, IgnitionChoice::Edis6, IgnitionChoice::Edis8];

    pub fn name(self) -> &'static str {
        match self.kind() {
            None => "auto",
            Some(k) => k.name(),
        }
    }

    /// `auto`, `tfi`, `edis-4`, `edis-6` or `edis-8`.
    pub fn parse(s: &str) -> Option<IgnitionChoice> {
        if s == "auto" {
            return Some(IgnitionChoice::Auto);
        }
        IgnitionKind::parse(s).map(|k| match k {
            IgnitionKind::Tfi => IgnitionChoice::Tfi,
            IgnitionKind::Edis(EdisVariant::Edis4) => IgnitionChoice::Edis4,
            IgnitionKind::Edis(EdisVariant::Edis6) => IgnitionChoice::Edis6,
            IgnitionKind::Edis(EdisVariant::Edis8) => IgnitionChoice::Edis8,
        })
    }

    /// The forced kind, `None` for `Auto`.
    pub fn kind(self) -> Option<IgnitionKind> {
        match self {
            IgnitionChoice::Auto => None,
            IgnitionChoice::Tfi => Some(IgnitionKind::Tfi),
            IgnitionChoice::Edis4 => Some(IgnitionKind::Edis(EdisVariant::Edis4)),
            IgnitionChoice::Edis6 => Some(IgnitionKind::Edis(EdisVariant::Edis6)),
            IgnitionChoice::Edis8 => Some(IgnitionKind::Edis(EdisVariant::Edis8)),
        }
    }
}

/// How the engine's ignition was chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IgnitionSource {
    /// The kind came from the calibration (`IgnitionChoice::Auto`), not an override.
    pub from_calibration: bool,
    /// The selector byte (A9L: Hphidres) and PIPsC as read, when the calibration is read; no
    /// selector byte when the profile has no selector.
    pub selector: Option<u8>,
    pub pipsc: Option<u8>,
    /// PIPsC was not 4, 6 or 8, so 8 was used.
    pub pipsc_ignored: bool,
    /// The kind the calibration asks for, as read at the latest step (`None` before the first).
    pub calibration: Option<IgnitionKind>,
}

/// Vehicle and engine constants: a ledger's engine profile on the engine and the vehicle its
/// application links to ([`EngineConfig::for_ledger`]).
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// The strategy's ledger: its engine profile says where the module is wired and how it reads
    /// its sensors.
    pub ledger: LedgerRef,
    /// Cylinders, firing order, banks and displacement. The PIP rate is one pulse per cylinder
    /// event: [`EngineGeometry::pips_per_rev`] (4 on the A9L V8; FACT, PIPsC = 8 per 720°).
    pub geometry: EngineGeometry,
    /// Where the ignition and injectors are wired.
    pub io: IoMap,
    /// The TFI module (PIP shape, LOS threshold, IDM pulse).
    pub tfi: TfiParams,
    /// Choose the ignition from the calibration bytes the profile's `[plant.ignition]` names
    /// under [`IgnitionChoice::Auto`]. Off: TFI on the configured geometry.
    pub ignition_from_calibration: bool,
    /// Highest RPM the crank signal is allowed to reach. The ROM ignores PIP periods shorter
    /// than 2.306 ms (6503 RPM).
    pub max_rpm: f64,
    /// The engine's rated power speed (`ratings.peak_power`'s rpm), rpm; `None` where its file
    /// gives none.
    pub rated_rpm: Option<f64>,
    /// The engine file the plant runs (its id).
    pub engine_id: String,
    /// Where the engine's crank wheel has its gap (`plant.crank_gap_btdc`), degrees BTDC; `None`:
    /// where the module's ignition stage expects it.
    pub crank_gap_btdc: Option<f64>,
    /// The starter (`[plant] starter_stall_torque`, `starter_free_rpm`); `None`: the engine file
    /// gives none, so the engine cannot be cranked.
    pub starter: Option<crate::defs::Starter>,
    /// Where the camshaft signal rises, degrees after cylinder 1's compression TDC (`[plant]
    /// cid_rise`; the plant's convention, [`CID_RISE_ATDC`], where the engine file gives none).
    pub cid_rise_deg: f64,
    /// The intake of an engine with no compressor, from its engine file's `[induction]`
    /// ([`crate::defs::IntakeDef`]): filter, throttle, idle valve, manifold, pumping. `None`: the
    /// file gives none, and the plant breathes through the PLACEHOLDER divider on `ve` and
    /// `manifold_l` below.
    pub intake: Option<crate::induction::Passthrough>,
    /// The intake duct's cross-section where the ACT sensor sits, m2: the throttle bore's area
    /// (INFERENCE, a duct of the throttle's size); `None` without an `[induction]`.
    pub act_duct_m2: Option<f64>,
    /// PLACEHOLDER (the legacy divider only): volumetric efficiency at full manifold pressure.
    pub ve: f64,
    /// PLACEHOLDER (the legacy divider only): intake manifold volume, litres.
    pub manifold_l: f64,
    /// kg/h per ROM MAF unit: 0.3168 (0.011642 lb/min), Cloud's figure. FACT chain, physical unit
    /// INFERENCE (strong): research `a9l-tables-and-idle.md` §4.1, where Load 1.0 is a full
    /// cylinder of standard air and every fuel-chain constant is a power of two at this scale.
    /// With the module's two-slope injector model, open-loop λ from the delivered fuel then
    /// matches the commanded Lambse (tests/engine_a9l.rs).
    pub maf_kgh_per_unit: f64,
    /// Heat capacity of the lump the coolant sensor reads, J/K: the engine file's `[thermal]`
    /// coolant, oil and metal ([`crate::defs::ThermalDef`]), or [`HEAT_CAPACITY_STAND_IN_J_PER_K`]
    /// where the file gives none.
    pub heat_capacity: f64,
    /// Thermostat starts to open / is fully open, °C (Ford 192 °F thermostat).
    pub thermostat_open_c: f64,
    pub thermostat_full_c: f64,
    /// Barometric pressure, kPa.
    pub baro_kpa: f64,
    /// Battery voltage: key on, cranking, charging.
    pub vbat_rest: f64,
    pub vbat_crank: f64,
    pub vbat_charging: f64,
    /// TP sensor at closed and wide-open throttle, counts. Closed is inside A9L's KOEO window
    /// (100-250).
    pub tp_closed: u16,
    pub tp_wot: u16,
    /// Injector flow, the module's own two-slope model (research `a9l-tables-and-idle.md` §4.2,
    /// FACT from Low_slope [901C], Hi_slope [901E] and the 3.447 mg breakpoint): `injector_low_gps`
    /// for the first `injector_breakpoint_g` of each pulse, `injector_gps` after it. The high
    /// slope (19.64 lb/h) matches the stock 19 lb/h injectors. The simulator inverts the same
    /// model, so the delivered fuel is what the module meant.
    pub injector_low_gps: f64,
    pub injector_gps: f64,
    pub injector_breakpoint_g: f64,
    /// Stoichiometric air/fuel ratio by mass.
    pub stoich: f64,
    /// The module's EGO input inverts the sensor (see [`ego_counts`]). FACT from the closed-loop
    /// integrator's direction; kept as a setting until a test settles it.
    pub ego_inverted: bool,
    /// Extra air the thermactor pump adds upstream of the EGO sensors (AM1 and AM2 both on), as a
    /// fraction of engine airflow. INFERENCE.
    pub air_injection: f64,
    /// Seconds of running before the heated EGO sensors switch. INFERENCE.
    pub ego_warmup_s: f64,
    /// The port fuel film (`[plant] fuel_vapour_share`, `fuel_film_tau`, `fuel_film_unburned`):
    /// the share of each gram that reaches the next charge as vapour, the wall film's time
    /// constant and the share of its outflow that does not burn, against coolant. It is why a
    /// cold engine needs the rich mixture the module commands, and why its crank fuel is many
    /// times stoichiometric. `None`: no film, every gram burns in the charge it was injected for.
    pub fuel_film: Option<crate::defs::FuelFilm>,
    /// Combustion torque per gram of air per engine cycle at best spark and λ 0.9, N·m.
    /// INFERENCE: fuel energy (43 MJ/kg at 14.7:1) at 38 % indicated efficiency over 4π rad.
    pub torque_per_gram: f64,
    /// The engine's torque per gram against speed, load and spark, from the closed-cycle model
    /// ([`crate::cycle::TorqueMap`]); `None`: the stand-ins, `torque_per_gram` at the
    /// [`mbt_deg`] line.
    pub torque_map: Option<std::sync::Arc<crate::cycle::TorqueMap>>,
    /// Why there is no torque map, where there is none (the stand-ins are in use).
    pub torque_stand_in: Option<String>,
    /// The engine's rubbing friction from its file's Chen-Flynn coefficients (`[friction] a, b,
    /// c, d` with `geometry.stroke` and `geometry.compression`); `None` where the file leaves
    /// any of them UNKNOWN, and the plant then runs on `fmep_bar`. Pumping adds (1 − MAP/baro)
    /// bar either way.
    pub friction: Option<crate::defs::PlantFriction>,
    /// How the rubbing friction rises as the oil cools (the file's `[oil]`), applied to the
    /// engine's own Chen-Flynn friction only (not to the stand-in line, which holds pumping and
    /// the accessories); `None`: no temperature term.
    pub oil: Option<crate::defs::OilFriction>,
    /// The engine's cold burn ([`crate::defs::ColdBurn`]): the torque map is read at its burn
    /// multiplier. `None`: at the warm engine's.
    pub cold_burn: Option<crate::defs::ColdBurn>,
    /// The engine's exhaust afterfire ([`crate::defs::ExhaustDef`]); `None`: none.
    pub exhaust: Option<crate::defs::ExhaustDef>,
    /// The engine's switched intake runners (`[induction] runner_*`); `None`: fixed runners.
    pub runner: Option<crate::defs::RunnerDef>,
    /// PLACEHOLDER (an engine with no Chen-Flynn data only): friction mean effective pressure
    /// a + b × kRPM, bar. The pair is the first two terms of the total motored friction of
    /// spark-ignition engines, 0.97 + 0.15 N/1000 + 0.05 (N/1000)² bar (Heywood, Internal
    /// Combustion Engine Fundamentals, 1988, eq. 13.6, after Barnes-Moss; recalled, not
    /// re-read), which already holds wide-open pumping and the accessories, so it reads high
    /// at idle beside an engine's own coefficients (research `r11-plant-physics.md` section 2).
    pub fmep_bar: (f64, f64),
    /// Engine, flywheel and clutch inertia, kg·m².
    pub inertia: f64,
    /// Below this the engine stalls.
    pub stall_rpm: f64,
    /// The car the engine drives: the vehicle file the ledger's `[application.*] vehicle_def`
    /// names (gears, final drive, wheels, body, VSS). `None` where the ledger names none: the
    /// engine then runs on the dyno or in neutral only.
    pub vehicle: Option<std::sync::Arc<crate::defs::VehicleDef>>,
    /// The vehicle's automatic, where its file names one (`driveline.transmission`); `None` for
    /// a manual car or no car.
    pub transmission: Option<std::sync::Arc<crate::defs::TransmissionDef>>,
}

impl EngineConfig {
    /// Fuel delivered by an injector held open `secs` beyond its dead time, g.
    pub fn injector_grams(&self, secs: f64) -> f64 {
        let t_bp = self.injector_breakpoint_g / self.injector_low_gps;
        if secs <= t_bp { secs * self.injector_low_gps } else { self.injector_breakpoint_g + (secs - t_bp) * self.injector_gps }
    }
}

/// The vehicle the first application that links one names (`[application.*] vehicle_def`), read
/// from a definitions folder above the ledger (or the working folder); `None` with no link.
pub fn vehicle_def_for(l: &StrategyLedger) -> Result<Option<std::sync::Arc<crate::defs::VehicleDef>>, crate::defs::DefFileError> {
    let Some(id) = l.description.applications.iter().find_map(|a| a.vehicle_def()) else { return Ok(None) };
    let cwd = std::env::current_dir().unwrap_or_default();
    let near = [std::path::Path::new(&l.source), cwd.as_path()];
    crate::defs::VehicleDef::find(&near, id).map(|v| Some(std::sync::Arc::new(v)))
}

/// The automatic `vehicle` names (`driveline.transmission`), read from a definitions folder
/// above the ledger (or the working folder) as its vehicle is; `None` for a manual car.
pub fn transmission_def_for(l: &StrategyLedger, vehicle: Option<&crate::defs::VehicleDef>) -> Result<Option<std::sync::Arc<crate::defs::TransmissionDef>>, crate::defs::DefFileError> {
    let Some(id) = vehicle.and_then(|v| v.transmission.as_deref()) else { return Ok(None) };
    let cwd = std::env::current_dir().unwrap_or_default();
    let near = [std::path::Path::new(&l.source), cwd.as_path()];
    crate::defs::TransmissionDef::find(&near, id).map(|t| Some(std::sync::Arc::new(t)))
}

/// What the engine plant runs a strategy on (RUTH on BOB B3): the engine and vehicle files named
/// here (their ids under `definitions/engines/` and `definitions/vehicles/`), or, where one is
/// `None`, the file the strategy's ledger links. So any strategy runs on any engine and car the
/// user names, with no name of either in the code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlantFiles {
    pub engine: Option<String>,
    pub vehicle: Option<String>,
}

fn near_ledger(l: &StrategyLedger) -> (std::path::PathBuf, std::path::PathBuf) {
    (std::path::PathBuf::from(&l.source), std::env::current_dir().unwrap_or_default())
}

/// The engine `files` names for `l` ([`plant_def_for`] where it names none). An engine whose
/// cylinder count is not the one of the engine the ledger links is refused: the strategy's
/// injectors and ignition are laid out for its own.
pub fn plant_def_on(l: &StrategyLedger, files: &PlantFiles) -> Result<std::sync::Arc<PlantDef>, EngineFileError> {
    let Some(id) = files.engine.as_deref() else { return plant_def_for(l) };
    let (a, b) = near_ledger(l);
    if !crate::defs::is_file_id(id) {
        return Err(EngineFileError::Missing { file: format!("{id}.toml"), near: a });
    }
    let d = PlantDef::find(&[a.as_path(), b.as_path()], id)?;
    let own = plant_def_for(l)?;
    if own.firing_order.len() != d.firing_order.len() {
        return Err(EngineFileError::Cylinders { engine: id.to_string(), cylinders: d.firing_order.len(), strategy: own.firing_order.len() });
    }
    Ok(std::sync::Arc::new(d))
}

/// The vehicle `files` names for `l` ([`vehicle_def_for`] where it names none).
pub fn vehicle_def_on(l: &StrategyLedger, files: &PlantFiles) -> Result<Option<std::sync::Arc<crate::defs::VehicleDef>>, crate::defs::DefFileError> {
    let Some(id) = files.vehicle.as_deref() else { return vehicle_def_for(l) };
    let (a, b) = near_ledger(l);
    if !crate::defs::is_file_id(id) {
        return Err(crate::defs::DefFileError::Missing { file: format!("vehicles/{id}.toml"), near: a });
    }
    crate::defs::VehicleDef::find(&[a.as_path(), b.as_path()], id).map(|v| Some(std::sync::Arc::new(v)))
}

/// The engine files with a `[plant]` section and the vehicle files the plant can run, by id, from
/// the definitions folders above `l`'s file and the working folder (the first folder of each kind
/// found): what a front end offers for [`PlantFiles`].
pub fn plant_file_ids(l: &StrategyLedger) -> (Vec<String>, Vec<String>) {
    let (a, b) = near_ledger(l);
    let near = [a.as_path(), b.as_path()];
    let dir = |kind: &str| near.iter().flat_map(|n| n.ancestors()).flat_map(|p| [p.join("emulator/definitions").join(kind), p.join("definitions").join(kind)]).find(|p| p.is_dir());
    let ids = |kind: &str| -> Vec<String> {
        let Some(d) = dir(kind) else { return Vec::new() };
        let mut v: Vec<String> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
            .collect();
        v.sort();
        v
    };
    let engines = ids("engines").into_iter().filter(|id| PlantDef::find(&near, id).is_ok()).collect();
    let vehicles = ids("vehicles").into_iter().filter(|id| crate::defs::VehicleDef::find(&near, id).is_ok()).collect();
    (engines, vehicles)
}

/// The engine a ledger's `[application.*] engine` link names, as the plant runs it: its engine
/// file's `[geometry]` and `[plant]` ([`PlantDef`]), loaded when the plant is built. The file is
/// found up the folders from the ledger's own file, then from the working folder. A ledger with
/// no link, or whose linked file has no `[plant]`, gets no engine plant.
pub fn plant_def_for(l: &StrategyLedger) -> Result<std::sync::Arc<PlantDef>, EngineFileError> {
    let ids: Vec<&str> = l.description.applications.iter().filter_map(|a| a.engine()).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let near = [std::path::Path::new(&l.source), cwd.as_path()];
    let mut last = EngineFileError::NoLink;
    for id in ids {
        match PlantDef::find(&near, id) {
            Ok(d) => return Ok(std::sync::Arc::new(d)),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The rotating inertia the plant runs an engine on when its file leaves `friction.inertia`
/// UNKNOWN, kg·m². It is not an engine's figure: every engine ran on it until the plant read the
/// file's own value (emulator/docs/plans/cold-start-fixes.md, 2026-11-27), and it stays the plant's
/// stand-in for an unsourced inertia, as the file's UNKNOWN label says.
pub const INERTIA_STAND_IN_KGM2: f64 = 0.25;

impl EngineConfig {
    /// `l`'s profile on its engine and its vehicle: the I/O map, the MAF unit (the MAF curve's Y
    /// scale) and the EGO input polarity from the profile; the geometry, displacement and
    /// injectors from the engine its `[application.*] engine` link names ([`plant_def_for`]); the
    /// car from its `vehicle_def` link ([`vehicle_def_for`]; none without one); the remaining
    /// engine and hardware values are the plant's generic stand-ins.
    pub fn for_ledger(l: LedgerRef) -> Result<EngineConfig, EngineFileError> {
        let k = plant_def_for(l.ledger())?;
        let vehicle = vehicle_def_for(l.ledger()).map_err(EngineFileError::Vehicle)?;
        let transmission = transmission_def_for(l.ledger(), vehicle.as_deref()).map_err(EngineFileError::Transmission)?;
        Ok(EngineConfig { vehicle, transmission, ..EngineConfig::with_engine(l, &k) })
    }

    /// The gear ratio times the final drive in `gear` (1 is first), or `None` in neutral, past
    /// the vehicle's last gear, or with no vehicle.
    pub fn drive_ratio(&self, gear: u8) -> Option<f64> {
        let v = self.vehicle.as_ref()?;
        let g = *v.gears.get((gear as usize).checked_sub(1)?)?;
        Some(g * v.final_drive)
    }

    /// The vehicle's forward gears (0 with none).
    pub fn gear_count(&self) -> u8 {
        self.vehicle.as_ref().map_or(0, |v| v.gears.len().min(u8::MAX as usize) as u8)
    }

    /// `l`'s profile on the engine `k`.
    pub fn with_engine(l: LedgerRef, k: &PlantDef) -> EngineConfig {
        let held = l.clone();
        let p = held.engine();
        EngineConfig {
            ledger: l,
            geometry: EngineGeometry { firing_order: k.firing_order.clone(), bank_of: k.bank_of.clone(), displacement_l: k.displacement_l },
            io: IoMap::from_profile(p),
            tfi: TfiParams::default(),
            ignition_from_calibration: true,
            max_rpm: k.max_rpm,
            rated_rpm: k.rated_rpm,
            engine_id: k.id.clone(),
            crank_gap_btdc: k.crank_gap_btdc,
            starter: k.starter,
            cid_rise_deg: k.cid_rise_deg.unwrap_or(CID_RISE_ATDC),
            intake: k.intake.as_ref().map(|d| ChargedParts::intake(d, k.displacement_l)),
            act_duct_m2: k.intake.as_ref().map(|d| std::f64::consts::PI / 4.0 * d.throttle_bore_m * d.throttle_bore_m),
            ve: 0.8,
            manifold_l: 4.0,
            maf_kgh_per_unit: p.maf.y_scale,
            heat_capacity: k.thermal.map_or(HEAT_CAPACITY_STAND_IN_J_PER_K, |t| t.heat_capacity_j_per_k()),
            thermostat_open_c: k.thermostat_open_c,
            thermostat_full_c: k.thermostat_full_c,
            baro_kpa: 101.3,
            vbat_rest: 12.4,
            vbat_crank: 10.5,
            vbat_charging: 14.2,
            tp_closed: k.tp_closed,
            tp_wot: k.tp_wot,
            injector_low_gps: k.injector_low_gps,
            injector_gps: k.injector_gps,
            injector_breakpoint_g: k.injector_breakpoint_g,
            stoich: k.stoich,
            ego_inverted: p.inputs.ego_inverted,
            air_injection: 0.35,
            ego_warmup_s: 15.0,
            fuel_film: k.fuel_film.clone(),
            torque_per_gram: TORQUE_PER_GRAM_STAND_IN,
            torque_map: k.torque_model.as_ref().ok().cloned(),
            torque_stand_in: k.torque_model.as_ref().err().cloned(),
            friction: k.friction,
            oil: k.oil.clone(),
            cold_burn: k.cold_burn,
            exhaust: k.exhaust,
            runner: k.runner.clone(),
            fmep_bar: (0.97, 0.15),
            inertia: k.inertia_kgm2.unwrap_or(INERTIA_STAND_IN_KGM2),
            stall_rpm: 400.0,
            vehicle: None,
            transmission: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineMode {
    /// Key on, engine stopped: no PIP.
    Off,
    /// The starter engaged (`[plant] starter_*`): the engine turns at the speed where the starter
    /// meets its losses, with whatever combustion adds. With `auto_start`, it becomes `Run` once
    /// combustion takes it past the starter's free speed.
    Crank,
    /// Running. RPM comes from the torque balance (air, spark and fuel from the module against
    /// friction, pumping and the vehicle), or is held at the target with `hold_rpm`.
    Run,
}

/// What changed the mode. Every change goes through [`EngineSim::enter`], whose table says what
/// each change does besides setting the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// A host, a routine or a test: [`EngineSim::set_mode`], [`EngineSim::crank`],
    /// [`EngineSim::stop`].
    Host,
    /// The key: Start engages the starter (and keeps cranking a stopped engine while held),
    /// leaving Start before the engine runs stops it, and losing the ignition stops combustion.
    Key,
    /// The engine caught: Crank to Run once combustion overruns the starter (`auto_start`).
    Caught,
    /// Run to Off below the stall speed.
    Stall,
    /// The module lost its power with the engine ([`EngineSim::key_off`]), or the CPU was rebuilt.
    PowerLost,
}

/// An engine control a command or a routine step sets, with the range it accepts. The session's
/// `engine` command and the routine parser both check values here, so a routine cannot set what
/// the command refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Target RPM (with hold, and while cranking).
    Rpm,
    /// Percent, 0-100.
    Throttle,
    /// Percent, 0-100.
    Brake,
    /// Roller speed, MPH.
    Mph,
    /// °C.
    Ambient,
    /// Coolant and intake air, °C.
    Temperature,
    /// Multiplier on the thermal model's time.
    WarmupRate,
}

impl Control {
    pub fn name(self) -> &'static str {
        match self {
            Control::Rpm => "rpm",
            Control::Throttle => "throttle",
            Control::Brake => "brake",
            Control::Mph => "mph",
            Control::Ambient => "ambient",
            Control::Temperature => "temperature",
            Control::WarmupRate => "warmup_rate",
        }
    }

    /// The accepted range (inclusive) and its unit.
    pub fn range(self) -> (f64, f64, &'static str) {
        match self {
            Control::Rpm => (0.0, 10_000.0, ""),
            Control::Throttle | Control::Brake => (0.0, 100.0, " %"),
            Control::Mph => (0.0, 200.0, " mph"),
            Control::Ambient => (-40.0, 60.0, " °C"),
            Control::Temperature => (-40.0, 130.0, " °C"),
            Control::WarmupRate => (0.0, 1000.0, ""),
        }
    }

    /// `v` if it is finite and in range, otherwise an error naming the range.
    pub fn check(self, v: f64) -> Result<f64, String> {
        let (lo, hi, unit) = self.range();
        if v.is_finite() && (lo..=hi).contains(&v) {
            return Ok(v);
        }
        let span = if lo < 0.0 { format!("{lo} to {hi}") } else { format!("{lo}-{hi}") };
        Err(format!("{} must be {span}{unit}, not {v}", self.name()))
    }
}

/// The driver's launch ([`EngineControls::launch_rpm`]): the clutch pedal follows the engine's
/// speed, out (slipping) at `1 - LAUNCH_BAND` of the launch speed and fully in at `1 +
/// LAUNCH_BAND` of it, moved at most `LAUNCH_FOOT_RATE` of its travel a second. A driver model
/// (INFERENCE): the usual launch technique, the band and the foot's pace not measured.
const LAUNCH_BAND: f64 = 0.2;
const LAUNCH_FOOT_RATE: f64 = 4.0;

/// What the user sets.
#[derive(Clone, Debug)]
pub struct EngineControls {
    /// Hold RPM at `rpm` whatever the module does (a dyno). Off: the engine answers the module's
    /// idle air, spark and fuel, and drives the vehicle.
    pub hold_rpm: bool,
    /// Target RPM with `hold_rpm`.
    pub rpm: f64,
    /// Throttle opening, 0 (closed) to 1 (wide open).
    pub throttle: f64,
    pub ambient_c: f64,
    /// Road speed with `hold_rpm` (rollers), MPH. Without it, speed comes from the vehicle model.
    pub mph: f64,
    /// Gear: 0 = neutral, 1-5. The clutch is worked by the simulated driver: it slips on take-off
    /// and engages fully once the engine can pull. NDS reads "in gear" when engaged. Not used
    /// with an automatic (`lever`).
    pub gear: u8,
    /// An automatic's lever position (an index into its file's lever); `None` is the file's
    /// default (normally P).
    pub lever: Option<usize>,
    /// An automatic on rollers: road speed held at `mph` while the engine runs free against the
    /// converter (a dyno for a car whose engine speed follows its gearbox). Ignored by a manual
    /// car.
    pub hold_speed: bool,
    /// Brake pedal, 0-1.
    pub brake: f64,
    /// The driver asks for air conditioning (the dashboard switch). It works the switch input a
    /// profile names for it (`[plant.inputs] switches`); the compressor's clutch then follows the
    /// module's clutch output (`ac_clutch`), or the request itself through the module's cut-out
    /// relay (`ac_cutout`), and with the car's `[ac]` the compressor loads the engine.
    pub ac: bool,
    /// The driver steers against a load (parking, a turn held): the power-steering pump loads
    /// the engine and its pressure switch closes, where the car and the profile have them.
    pub steer: bool,
    /// A launch (a manual car): taking off, the driver slips the clutch to hold the engine at
    /// this speed (rpm) until the car has caught up with it, then lets the clutch in. `None`:
    /// the gentle take-off, the clutch let in over a second while the engine keeps above ~900 rpm.
    pub launch_rpm: Option<f64>,
    /// Multiplies the thermal model's time (warm-up, cool-down) to save waiting.
    pub warmup_rate: f64,
    /// Make cylinder 1's PIP narrow (35 %). Without it the module never synchronises fuel.
    pub signature_pip: bool,
    /// Crank becomes Run by itself once combustion takes the engine past the starter's free
    /// speed. Off: a crank does not fire (the starter turns the engine and nothing burns).
    pub auto_start: bool,
    /// Ignition fault switches (spark output disconnected, open coils).
    pub faults: Faults,
    /// The ignition module: from the calibration, or forced.
    pub ignition: IgnitionChoice,
    /// The key and module power as the plant was last told ([`InputModel::set_supply`]). The
    /// default (key On, module powered) is what every caller that never turns a key gets.
    pub supply: Supply,
}

impl Default for EngineControls {
    fn default() -> Self {
        EngineControls {
            rpm: 700.0,
            throttle: 0.0,
            ambient_c: 20.0,
            hold_rpm: false,
            mph: 0.0,
            gear: 0,
            lever: None,
            hold_speed: false,
            brake: 0.0,
            ac: false,
            steer: false,
            launch_rpm: None,
            warmup_rate: 1.0,
            signature_pip: true,
            auto_start: true,
            faults: Faults::default(),
            ignition: IgnitionChoice::Auto,
            supply: Supply::default(),
        }
    }
}

/// The simulated engine's physical state.
#[derive(Clone, Debug)]
pub struct EngineState {
    pub rpm: f64,
    pub ect_c: f64,
    /// What the ACT sensor reads, °C: the intake's air ([`EngineState::intake_c`]) through the
    /// sensor's lag.
    pub act_c: f64,
    /// The air in the intake manifold, the air the cylinders draw, °C: ambient warmed by heat
    /// soak ([`soaked_air_c`]), replaced as fast as the flow sweeps the manifold out.
    pub intake_c: f64,
    /// Manifold pressure / barometric pressure.
    pub map_ratio: f64,
    /// Air through the MAF meter, kg/h. Leads the cylinders' air while the manifold fills or
    /// empties.
    pub airflow_kgh: f64,
    /// Air into the cylinders, kg/h.
    pub cyl_air_kgh: f64,
    pub vbat: f64,
    /// Off, cranking or running: read with [`EngineSim::mode`], changed only by
    /// [`EngineSim::enter`].
    mode: EngineMode,
    /// Seconds in the current mode. Zeroed on any entry to Crank and when the engine catches
    /// (Crank to Run by `auto_start`), and by [`EngineSim::key_off`]; other changes keep it, so a
    /// direct Off to Run gets no starter help.
    pub mode_s: f64,
    /// The oil's start excess: the rubbing friction's start factor less 1, falling while the
    /// engine turns and returning while it stands ([`crate::defs::OilFriction::start_excess`]).
    pub start_excess: f64,
    /// Thermostat opening, 0-1.
    pub thermostat: f64,
    /// Air/fuel ratio relative to stoichiometric in each bank's cylinders (on the V8,
    /// cylinders 1-4 and 5-8): the air and burning (vapour) fuel of the fuelled cylinders'
    /// latest charges, after the port film (`EngineConfig::fuel_film`). Above 1 is lean. 0 when
    /// not measured.
    pub lambda: PerBank,
    /// λ seen by each bank's EGO sensor: after the exhaust delay and any injected air.
    pub lambda_exh: PerBank,
    /// EGO sensor output per bank, volts (EGO1 = bank 1, EGO2 = bank 2; a one-bank engine
    /// feeds EGO2 from bank 1).
    pub ego_v: PerBank,
    /// λ after the catalyst, per bank: the exhaust λ lagged by `ego_post_tau_s` (V4g; 0 without
    /// downstream sensors), and the downstream sensors' output, volts.
    pub lambda_post: PerBank,
    pub ego_post_v: PerBank,
    /// Fuel delivered, g/s, all cylinders.
    pub fuel_gps: f64,
    /// Seconds the EGO sensors have been hot.
    pub ego_hot_s: f64,
    /// Road speed, MPH.
    pub mph: f64,
    /// Net engine torque at the flywheel (combustion less friction and pumping), N·m.
    pub torque_nm: f64,
    /// Clutch engagement, 0-1.
    pub clutch: f64,
    /// The engine stalled (fell below the stall speed while running): the reason it is Off. An
    /// entry to Crank and losing the ignition forget it.
    pub stalled: bool,
    /// The key has been held in Start for more than 1 s after the engine ran.
    pub starter_overrun: bool,
    /// The intake runners' position, 0 at rest to 1 moved (an engine with switched runners).
    pub runner_position: f64,
    /// A vacuum runner actuator's chamber and its supply reservoir, Pa of vacuum below ambient
    /// (0 at ambient; an engine whose runners have a vacuum actuator,
    /// [`crate::defs::VacuumRunner`]).
    pub runner_chamber_vac_pa: f64,
    pub runner_reservoir_vac_pa: f64,
    /// The A/C compressor's clutch is engaged and the engine turns it.
    pub ac_clutch: bool,
    /// A cooling fan the module switches is on.
    pub fan_on: bool,
    /// The refrigerant's high-side pressure, Pa absolute (0 on a car with no A/C), and its
    /// high-pressure switch.
    pub ac_head_pa: f64,
    pub ac_high_pressure: bool,
    /// The intake's pressures (and a charged engine's boost state); `Natural` only on the
    /// PLACEHOLDER divider.
    pub induction: InductionState,
}

/// PLACEHOLDER breathing, for an engine file that gives no intake (`[induction]`'s
/// [`crate::defs::IntakeDef::KEYS`]) and no `[boost]`: the legacy divider. Its constants are
/// dimensionless and unsourced; it knows no throttle bore, and at wide-open throttle it leaves a
/// vacuum no real engine has (0.75 of ambient at 4500 rpm). Every shipped engine file gives its
/// intake and breathes through [`breathe_charged`] (docs/plans/na-breathing.md).
fn breathe_natural(cfg: &EngineConfig, throttle: f64, valve: f64, s: &mut EngineState, dt: f64, running: bool) {
    // PLACEHOLDER: the manifold is a divider between the inlet openings (throttle, idle
    // bypass, leakage) and the engine's pumping; constants give about 0.3 bar at idle.
    //
    // Manifold filling: pressure moves towards that balance with the time the engine takes to
    // pump the manifold's volume (about 0.2 s at idle, 0.03 s at 5000 RPM). The cylinders get
    // air at manifold pressure; the MAF meter also sees the air that fills the manifold.
    let area = 0.01 + 0.10 * valve + 2.0 * throttle.clamp(0.0, 1.0).powf(1.5);
    let rho = cfg.baro_kpa * 1000.0 / (287.05 * (s.intake_c + 273.15));
    let map_was = s.map_ratio;
    if running {
        let target = area / (area + 1.6e-4 * s.rpm);
        let pumped_l_s = cfg.geometry.displacement_l * cfg.ve * s.rpm / 120.0;
        let tau = (cfg.manifold_l / pumped_l_s.max(1.0)).clamp(0.01, 0.5);
        s.map_ratio += (target - s.map_ratio) * (dt / tau).min(1.0);
    } else {
        s.map_ratio = 1.0;
    }
    s.cyl_air_kgh = rho * cfg.geometry.displacement_l * 1e-3 * s.rpm / 120.0 * cfg.ve * s.map_ratio * 3600.0;
    let filling_kgh = if running { rho * cfg.manifold_l * 1e-3 * (s.map_ratio - map_was) / dt * 3600.0 } else { 0.0 };
    // The meter cannot read reverse flow; its own response is about 15 ms.
    let meter = (s.cyl_air_kgh + filling_kgh).max(0.0);
    s.airflow_kgh += (meter - s.airflow_kgh) * (dt / 0.015).min(1.0);
}

/// The air-side outputs of a breathing step.
struct AirOut<'a> {
    map_ratio: &'a mut f64,
    cyl_air_kgh: &'a mut f64,
    airflow_kgh: &'a mut f64,
    act_c: f64,
    rpm: f64,
    /// The switched runners' position, 0 rest to 1 moved (0 with fixed runners).
    runner: f64,
}

/// A Roots engine's breathing: one step of the blower's four volumes, its bypass (vented while the
/// solenoid is on: D7) and inlet mixing; the MAF reads the filter flow (meter before the throttle),
/// with the meter's 15 ms response. As the turbo's: the intake draws the soaked air as it arrives
/// (`air.0`, not the 60 s ACT state) and the intercooler rejects to ambient (`air.1`).
#[allow(clippy::too_many_arguments)]
fn breathe_roots(cfg: &EngineConfig, throttle: f64, valve: f64, parts: &crate::induction::Roots, belt: f64, st: &mut crate::induction::RootsState, vented: bool, air: (f64, f64), a: AirOut<'_>, dt: f64, running: bool) -> BoostOut {
    let p_amb = cfg.baro_kpa * 1e3;
    let (inlet_c, ambient_c) = air;
    let t_amb = inlet_c + 273.15;
    if !running {
        *st = crate::induction::RootsState { p: [p_amb; 4], x_bp: 0.0, t_bi: t_amb, t_bo: t_amb };
        *a.map_ratio = 1.0;
        *a.cyl_air_kgh = 0.0;
        *a.airflow_kgh += (0.0 - *a.airflow_kgh) * (dt / 0.015).min(1.0);
        return BoostOut::at_rest(crate::defs::BoostKind::Roots, p_amb / 1e3, a.act_c);
    }
    let cond = crate::induction::Conditions { p_amb, t_amb, t_cool: ambient_c + 273.15, throttle, idle: valve, rpm: a.rpm, runner: a.runner };
    let f = parts.step(&cond, st, vented, dt);
    *a.map_ratio = st.p[3] / p_amb;
    *a.cyl_air_kgh = f.cylinders * 3600.0;
    let meter = (f.filter * 3600.0).max(0.0);
    *a.airflow_kgh += (meter - *a.airflow_kgh) * (dt / 0.015).min(1.0);
    let w_e = a.rpm * std::f64::consts::PI / 30.0;
    BoostOut {
        kind: crate::defs::BoostKind::Roots,
        map_kpa: st.p[3] / 1e3,
        boost_kpa: (st.p[3] - p_amb) / 1e3,
        blower_rpm: f.speed * 60.0,
        bypass: st.x_bp,
        turbo_rpm: 0.0,
        wastegate: 0.0,
        charge_c: f.t_im - 273.15,
        drive_torque_nm: if w_e > 1.0 { f.power / (belt * w_e) } else { 0.0 },
    }
}

/// The ACT sensor's time constant, s, with `air_kg_s` through the intake at `air_c` and
/// `baro_kpa`: a Bosch NTC air-temperature probe's τ63 is about 20 s at 6 m/s (Race Technology's
/// sensor page, "Ca. 20s" at 20 degC, 1000 mbar, 6 m/s); a probe in cross-flow takes its heat
/// as about the square root of the air speed (forced convection over a cylinder), so τ scales
/// as √(6 m/s / v), v the air speed through a duct of `duct_m2`. Held to 5..60 s (60 s still or
/// without a duct). INFERENCE: not Ford's ACT sensor, whose own figure is UNKNOWN; the duct is
/// the throttle bore's size.
fn act_tau_s(air_kg_s: f64, air_c: f64, baro_kpa: f64, duct_m2: Option<f64>) -> f64 {
    let Some(a) = duct_m2.filter(|a| *a > 0.0) else { return 60.0 };
    let rho = baro_kpa * 1e3 / (287.05 * (air_c + 273.15));
    let v = air_kg_s / (rho * a);
    if v <= 0.0 {
        return 60.0;
    }
    (20.0 * (6.0 / v).sqrt()).clamp(5.0, 60.0)
}

/// The air the intake draws, °C: ambient plus heat soak from the coolant's heat, less with more
/// airflow (INFERENCE). The intake's ACT state approaches it over 60 s; a turbo's compressor
/// draws it as it is.
fn soaked_air_c(ambient_c: f64, ect_c: f64, cyl_air_kgh: f64, running: bool) -> f64 {
    let soak = if running { 0.08 + 0.25 / (1.0 + cyl_air_kgh / 15.0) } else { 0.35 };
    ambient_c + (ect_c - ambient_c).max(0.0) * soak
}

/// A turbocharged engine's breathing: one step of the turbo's six volumes, its shaft, actuator and
/// valves (D4); the MAF reads the filter flow (the meter before the compressor), with the meter's
/// 15 ms response. The turbine's back-pressure costs the crank (p_em − ambient) over the swept
/// volume per revolution pair, beyond the legacy line's (1 − MAP/baro) pumping, which takes the
/// exhaust at ambient (INFERENCE).
#[allow(clippy::too_many_arguments)]
fn breathe_turbo(cfg: &EngineConfig, throttle: f64, valve: f64, parts: &crate::induction::Turbo, st: &mut crate::induction::TurboState, drive: &crate::induction::TurboDrive, air: (f64, f64), a: AirOut<'_>, dt: f64, running: bool) -> BoostOut {
    let p_amb = cfg.baro_kpa * 1e3;
    // The compressor draws the inlet air as it arrives (`inlet_c`: ambient warmed by the duct's
    // soak at this flow, not the intake's slow 60 s state: at full flow the duct clears in well
    // under a second), and the intercooler rejects its heat to the ambient air through its core.
    let (inlet_c, ambient_c) = air;
    let cond = crate::induction::Conditions { p_amb, t_amb: inlet_c + 273.15, t_cool: ambient_c + 273.15, throttle, idle: valve, rpm: a.rpm, runner: a.runner };
    if !running {
        // Stopped (a stall, not a key-off, which rests everything): the pressures at ambient
        // and the valves shut, but the shaft runs down on its friction and the exhaust iron
        // keeps its heat, so a quick restart finds them as they were.
        let (w, heat) = (st.w * (-dt * parts.friction / parts.inertia).exp(), st.heat);
        *st = crate::induction::Turbo::at_rest(&cond);
        st.w = w;
        st.heat = heat;
        *a.map_ratio = 1.0;
        *a.cyl_air_kgh = 0.0;
        *a.airflow_kgh += (0.0 - *a.airflow_kgh) * (dt / 0.015).min(1.0);
        return BoostOut { turbo_rpm: w * 30.0 / std::f64::consts::PI, ..BoostOut::at_rest(crate::defs::BoostKind::Turbo, p_amb / 1e3, a.act_c) };
    }
    let f = parts.step(&cond, st, drive, dt);
    *a.map_ratio = st.p[3] / p_amb;
    *a.cyl_air_kgh = f.cylinders * 3600.0;
    let meter = (f.filter * 3600.0).max(0.0);
    *a.airflow_kgh += (meter - *a.airflow_kgh) * (dt / 0.015).min(1.0);
    BoostOut {
        kind: crate::defs::BoostKind::Turbo,
        map_kpa: st.p[3] / 1e3,
        boost_kpa: (st.p[3] - p_amb) / 1e3,
        blower_rpm: 0.0,
        bypass: 0.0,
        turbo_rpm: st.w * 30.0 / std::f64::consts::PI,
        wastegate: st.x_wg,
        charge_c: f.t_ic - 273.15,
        drive_torque_nm: (st.p[4] - p_amb).max(0.0) * parts.intake.vd / (4.0 * std::f64::consts::PI),
    }
}

/// Breathing through an intake with no compressor (a naturally aspirated engine's `[induction]`):
/// one implicit step of its control volumes (D4). `map_ratio` is
/// written from the manifold pressure each step so every reader keeps working (D9); the MAF reads
/// the flow into the filter box, with the meter's 15 ms response.
#[allow(clippy::too_many_arguments)]
fn breathe_charged(cfg: &EngineConfig, throttle: f64, valve: f64, parts: &crate::induction::Passthrough, c: &mut ChargedState, a: AirOut<'_>, dt: f64, running: bool) {
    let p_amb = cfg.baro_kpa * 1e3;
    if !running {
        *c = ChargedState::at_rest(p_amb);
        *a.map_ratio = 1.0;
        *a.cyl_air_kgh = 0.0;
        *a.airflow_kgh += (0.0 - *a.airflow_kgh) * (dt / 0.015).min(1.0);
        return;
    }
    let t_amb = a.act_c + 273.15;
    let cond = crate::induction::Conditions { p_amb, t_amb, t_cool: t_amb, throttle, idle: valve, rpm: a.rpm, runner: a.runner };
    let p = parts.step(&cond, [c.p_af, c.p_im], dt);
    c.p_af = p[0];
    c.p_im = p[1];
    let f = parts.flows(&cond, &p);
    *a.map_ratio = c.p_im / p_amb;
    *a.cyl_air_kgh = f.cylinders * 3600.0;
    let meter = (f.filter * 3600.0).max(0.0);
    *a.airflow_kgh += (meter - *a.airflow_kgh) * (dt / 0.015).min(1.0);
}

/// One step of a vacuum runner actuator's chain ([`crate::defs::VacuumRunner`]): the supply
/// (the manifold's vacuum `manifold_vac` Pa, through the reservoir and its check valve where the
/// engine has them), the solenoid (`energised` by the module's output; held open, or its hose off,
/// by the plant's conditions) and the actuator's chamber, in `s`'s two vacuums.
///
/// - The reservoir's hose is short (INFERENCE): it takes the manifold's vacuum within the step,
///   where the check valve lets it (a deeper vacuum only), or both ways without one.
/// - A solenoid that passes joins the chamber to the reservoir: the two share their air at one
///   temperature (isothermal mixing by volume), so each stroke from rest spends some vacuum.
/// - A solenoid that does not pass vents the chamber to the air (INFERENCE: a three-port vacuum
///   switch; a two-port one would trap the vacuum and the spring could never return the
///   runners).
/// - The hose off: the chamber at the air whatever the solenoid; the supply side is taken as
///   capped (the leak a loose hose would make into the manifold is not modelled).
fn runner_vacuum(v: &crate::defs::VacuumRunner, faults: &crate::ignition::Faults, energised: bool, manifold_vac: f64, s: &mut EngineState) {
    let passes = faults.runner_solenoid_held_open || v.passes(energised);
    match v.reservoir {
        Some(r) => {
            let fill = |s: &mut EngineState| {
                if !r.check_valve || manifold_vac > s.runner_reservoir_vac_pa {
                    s.runner_reservoir_vac_pa = manifold_vac;
                }
            };
            fill(s);
            if passes && !faults.runner_vacuum_hose_off {
                let shared = (s.runner_reservoir_vac_pa * r.volume_m3 + s.runner_chamber_vac_pa * r.actuator_m3) / (r.volume_m3 + r.actuator_m3);
                s.runner_reservoir_vac_pa = shared;
                fill(s);
                s.runner_chamber_vac_pa = s.runner_reservoir_vac_pa;
            } else {
                s.runner_chamber_vac_pa = 0.0;
            }
        }
        None => s.runner_chamber_vac_pa = if passes && !faults.runner_vacuum_hose_off { manifold_vac } else { 0.0 },
    }
}

/// The breathing state of a charged engine (boost plan D9): its control volumes' pressures and
/// the parts that move. A naturally aspirated engine has none: its manifold is
/// [`EngineState::map_ratio`] alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum InductionState {
    #[default]
    Natural,
    /// The intake's parts with no compressor (tests; D8's idle rule).
    Charged(ChargedState),
    /// A Roots blower's pressures, bypass and inlet temperature.
    Roots(crate::induction::RootsState),
    /// A turbocharger's pressures, shaft, actuator and valves.
    Turbo(crate::induction::TurboState),
}

/// An engine's breathing parts, from its engine file: `[induction]` for one with no compressor
/// (`Pass`), `[boost]` for a charged one.
#[derive(Clone, Debug, PartialEq)]
pub enum ChargedParts {
    /// The intake alone: a naturally aspirated engine.
    Pass(crate::induction::Passthrough),
    Roots { parts: crate::induction::Roots, belt_efficiency: f64 },
    /// A turbocharger; `act_charge` when the ACT sensor sits after the intercooler (it then reads
    /// the charge air, not the inlet).
    Turbo { parts: Box<crate::induction::Turbo>, act_charge: bool },
}

/// What a charged engine's breathing shows (none for a naturally aspirated one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoostOut {
    /// What charges it: which of the part fields below mean anything (a Roots blower's speed and
    /// bypass, a turbo's shaft speed and wastegate; the other kind's read 0).
    pub kind: crate::defs::BoostKind,
    /// Manifold pressure, kPa absolute, and above ambient (negative is vacuum), kPa.
    pub map_kpa: f64,
    pub boost_kpa: f64,
    /// Blower speed, rpm; bypass opening 0-1.
    pub blower_rpm: f64,
    pub bypass: f64,
    /// Turbo shaft speed, rpm; wastegate opening 0-1.
    pub turbo_rpm: f64,
    pub wastegate: f64,
    /// Charge-air temperature (after the intercooler), °C.
    pub charge_c: f64,
    /// Torque the charger costs the crank, N·m: a blower's drive, or a turbine's back-pressure
    /// on the exhaust strokes.
    pub drive_torque_nm: f64,
}

impl BoostOut {
    /// At rest: manifold at `p_amb_kpa`, nothing moving, the charge at `charge_c`.
    pub fn at_rest(kind: crate::defs::BoostKind, p_amb_kpa: f64, charge_c: f64) -> BoostOut {
        BoostOut { kind, map_kpa: p_amb_kpa, boost_kpa: 0.0, blower_rpm: 0.0, bypass: 0.0, turbo_rpm: 0.0, wastegate: 0.0, charge_c, drive_torque_nm: 0.0 }
    }
}

impl ChargedParts {
    /// The intake an `[induction]` describes on an engine of `displacement_l` litres: no
    /// compressor ([`ChargedParts::Pass`]).
    pub fn intake(d: &crate::defs::IntakeDef, displacement_l: f64) -> crate::induction::Passthrough {
        let parts = crate::induction::Passthrough {
            v_af: d.filter_box_volume_m3,
            v_im: d.manifold_volume_m3,
            c_af: d.filter_coefficient,
            a_throttle: std::f64::consts::PI / 4.0 * d.throttle_bore_m * d.throttle_bore_m * d.throttle_cd,
            a_leak: d.closed_leak_area_m2,
            a_idle: d.idle_valve_area_m2,
            vd: displacement_l * 1e-3,
            ve0: d.volumetric_efficiency,
            ve_curve: d.volumetric_efficiency_curve,
            ve_moved: d.volumetric_efficiency_curve_moved,
            throttle_area: d.throttle_area,
            rc: d.compression,
            dp_exh_ref: d.exhaust_backpressure_pa,
            m_exh_ref: d.exhaust_reference_flow_kg_s,
            pi_li: 0.99,
            a_unmetered: d.unmetered_air_area_m2.unwrap_or(0.0),
        };
        // Curves written as a share of standard air: converted on this intake (its own drop),
        // each on its own.
        match d.volumetric_efficiency_reference {
            crate::defs::VeReference::StandardAir => {
                let convert = |c: Option<crate::induction::VeCurve>| c.map(|c| parts.from_standard_air(&c).unwrap_or(c));
                crate::induction::Passthrough { ve_curve: convert(d.volumetric_efficiency_curve), ve_moved: convert(d.volumetric_efficiency_curve_moved), ..parts }
            }
            crate::defs::VeReference::Manifold => parts,
        }
    }

    /// The parts a Roots `[boost]` describes on an engine of `displacement_l` litres.
    pub fn roots(d: &crate::defs::RootsDef, displacement_l: f64) -> ChargedParts {
        let intake = crate::induction::Passthrough {
            v_af: d.filter_box_volume_m3,
            v_im: d.manifold_volume_m3,
            c_af: d.filter_coefficient,
            a_throttle: std::f64::consts::PI / 4.0 * d.throttle_bore_m * d.throttle_bore_m * d.throttle_cd,
            a_leak: d.closed_leak_area_m2,
            a_idle: d.idle_valve_area_m2,
            vd: displacement_l * 1e-3,
            ve0: d.volumetric_efficiency,
            ve_curve: None,
            ve_moved: None,
            throttle_area: None,
            a_unmetered: 0.0,
            rc: d.compression,
            dp_exh_ref: d.exhaust_backpressure_pa,
            m_exh_ref: d.exhaust_reference_flow_kg_s,
            pi_li: 0.99,
        };
        ChargedParts::Roots {
            parts: crate::induction::Roots {
                intake,
                v_bi: d.blower_inlet_volume_m3,
                v_b: d.blower_outlet_volume_m3,
                v_disp: d.blower_displacement_m3,
                ratio: d.drive_ratio,
                leak_area: d.leak_area_m2,
                eta_x: d.eta_x,
                belt_eff: d.belt_efficiency,
                a_bypass: d.bypass_area_m2,
                bypass_vac_shut: d.bypass_vacuum_shut_pa,
                bypass_vac_open: d.bypass_vacuum_open_pa,
                bypass_tau: d.bypass_lag_s,
                heat_loss: d.blower_heat_loss_w_per_k,
                ic_eff: d.intercooler_effectiveness,
                c_ic: d.intercooler_coefficient,
            },
            belt_efficiency: d.belt_efficiency,
        }
    }

    /// The parts a turbo `[boost]` describes on an engine of `displacement_l` litres.
    pub fn turbo(d: &crate::defs::TurboDef, displacement_l: f64) -> ChargedParts {
        let intake = crate::induction::Passthrough {
            v_af: d.filter_box_volume_m3,
            v_im: d.manifold_volume_m3,
            c_af: d.filter_coefficient,
            a_throttle: std::f64::consts::PI / 4.0 * d.throttle_bore_m * d.throttle_bore_m * d.throttle_cd,
            a_leak: d.closed_leak_area_m2,
            a_idle: d.idle_valve_area_m2,
            vd: displacement_l * 1e-3,
            ve0: d.volumetric_efficiency,
            ve_curve: None,
            ve_moved: None,
            throttle_area: None,
            a_unmetered: 0.0,
            rc: d.compression,
            // The turbine and exhaust system set the exhaust pressure; the pass-through's own
            // exhaust term is not used.
            dp_exh_ref: 0.0,
            m_exh_ref: 1.0,
            pi_li: 0.99,
        };
        ChargedParts::Turbo {
            parts: Box::new(crate::induction::Turbo {
                intake,
                v_c: d.compressor_outlet_volume_m3,
                v_ic: d.intercooler_outlet_volume_m3,
                v_em: d.exhaust_manifold_volume_m3,
                v_t: d.turbine_outlet_volume_m3,
                d_c: d.compressor_diameter_m,
                a1: d.compressor_a1,
                a2: d.compressor_a2,
                eta_c_max: d.compressor_eta_max,
                phi_max: d.compressor_phi_max,
                n_max: d.compressor_speed_max_rps,
                q_phi: d.compressor_q_phi,
                q_n: d.compressor_q_speed,
                c_slow: d.compressor_slow_coefficient,
                c0: d.turbine_c0,
                k_t: d.turbine_k,
                eta_t_max: d.turbine_eta_max,
                bsr_max: d.turbine_bsr_max,
                r_t: d.turbine_radius_m,
                inertia: d.rotor_inertia,
                friction: d.rotor_friction,
                a_wg: d.wastegate_area_m2,
                p_crack: d.wastegate_crack_pa,
                p_full: d.wastegate_full_pa,
                tau_wg: d.wastegate_lag_s,
                k_exh: d.wastegate_exhaust_ratio,
                v_act: d.actuator_volume_m3,
                a_feed: d.actuator_feed_area_m2,
                a_bleed: d.actuator_bleed_area_m2,
                a_dump: d.dump_area_m2,
                dump_shut: d.dump_shut_pa,
                dump_open: d.dump_open_pa,
                tau_dump: d.dump_lag_s,
                ic_eff: d.intercooler_effectiveness,
                c_ic: d.intercooler_coefficient,
                c_es: d.exhaust_coefficient,
                t_em_idle: d.exhaust_temp_idle_k,
                t_em_full: d.exhaust_temp_full_k,
                m_t_ref: d.exhaust_temp_flow_kg_s,
                tau_heat: d.exhaust_heat_lag_s,
                t_em_motored: d.exhaust_temp_motored_k,
            }),
            act_charge: d.act_at == crate::defs::IntakeStation::ChargeAir,
        }
    }

    fn at_rest(&self, p_amb: f64, t_amb: f64) -> InductionState {
        match self {
            ChargedParts::Pass(_) => InductionState::Charged(ChargedState::at_rest(p_amb)),
            ChargedParts::Roots { .. } => InductionState::Roots(crate::induction::RootsState { p: [p_amb; 4], x_bp: 0.0, t_bi: t_amb, t_bo: t_amb }),
            ChargedParts::Turbo { .. } => {
                let c = crate::induction::Conditions { p_amb, t_amb, t_cool: t_amb, throttle: 0.0, idle: 0.0, rpm: 0.0, runner: 0.0 };
                InductionState::Turbo(crate::induction::Turbo::at_rest(&c))
            }
        }
    }
}

/// A charged engine's breathing state, SI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargedState {
    /// Filter box (where the MAF sits) and manifold pressure, Pa.
    pub p_af: f64,
    pub p_im: f64,
}

impl ChargedState {
    /// Everything at ambient pressure: an engine that is not turning.
    pub fn at_rest(p_amb: f64) -> ChargedState {
        ChargedState { p_af: p_amb, p_im: p_amb }
    }
}

/// What the simulator measured on the module's outputs.
#[derive(Clone, Debug, Default)]
pub struct EngineOutputs {
    /// A charged engine's breathing (none for a naturally aspirated one).
    pub boost: Option<BoostOut>,
    /// The boost solenoid's duty over the last step, 0-1 (`[plant] boost_solenoid`); none
    /// where the profile names no solenoid.
    pub boost_duty: Option<f64>,
    /// Advance the latest coil firing happened at, degrees BTDC. For TFI, the SPOUT rising edge
    /// against the PIP that precedes it (research §5.5), or the PIP rise on LOS. `None` until
    /// the first firing.
    pub spark_adv: Option<f64>,
    /// Where the latest firing landed, measured like a timing light: the TDC of its cylinder
    /// minus the crank angle at the spark's machine state, degrees BTDC. It does not use the
    /// advance the module decided on, so a firing scheduled at the wrong angle or time shows
    /// here as a difference from [`EngineOutputs::spark_adv`].
    pub spark_landed: Option<f64>,
    /// Coil firings.
    pub sparks: u64,
    /// Afterfires in the exhaust, and their heat, J, since the engine was built
    /// ([`crate::defs::ExhaustDef`]).
    pub afterfires: u64,
    pub afterfire_j: f64,
    /// Latest pulse width per injector (in [`IoMap::inj_hso`] order: cylinders 1-8 on A9L), ms.
    pub inj_pw_ms: Vec<f64>,
    /// Where each cylinder's latest injection ended, in the plant's convention: crank degrees
    /// before that cylinder's intake bottom dead centre, where it draws its charge (0 to 720; a
    /// pulse that ends as the charge is drawn reads near 0 or 720). By cylinder, as the ports
    /// are; 0 before a cylinder's first pulse.
    pub inj_close_deg: Vec<f64>,
    pub inj_pulses: u64,
    /// Injector open time, all cylinders, in the latest step's window (states).
    pub inj_open_states: u64,
    /// The busiest injector's duty, 0-1: the share of the last engine cycle (720°) its pin was
    /// high, from the pin's edges, whatever the injection scheme (sequential, bank fire); over
    /// the last 0.1 s with the engine stopped, so a prime pulse or a stuck injector still shows.
    /// 1 is an injector held open (static).
    pub inj_duty: f64,
    /// Idle-air valve (the profile's `isc`: an LSO bit, or an HSO channel's duty over whole
    /// cycles) and EGR vacuum regulator (LSO 2 on A9L) duty, averaged over ~0.1 s.
    pub isc_duty: f64,
    pub evr_duty: f64,
}

/// One opening of an injector: the pin's high segments merged where the gap between them is
/// shorter than a quarter of the dead time, so its dead time is charged once. INFERENCE: the
/// needle does not close in a gap that short (the swallowed-set gaps of overlapping pulses are
/// a few timer ticks, about 0.1 ms on T4J1); in a longer one it does, and the module's own
/// injector model charges every pulse its dead time (A9L's open loop at -7 °C and 5000 rpm runs
/// gaps under its 0.91 ms dead time and delivers what it asks only so).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Opening {
    /// The rising edge that opened it.
    rise: u64,
    /// The falling edge that closed it; `None` while it is open.
    fall: Option<u64>,
    /// Grams already credited to its ports.
    credited: f64,
}

/// What one injector signal's pin delivers (fuel by opening: research
/// 05-hardware-io/boards/eec-v/fte1-cold-start-v4r.md section 5.2): a cursor on its HSO edge ring that reads
/// each edge once, and the latest [`Opening`]. An opening delivers its two-slope fuel for its
/// open time less one dead time as it flows, so whatever the rhythm (one pulse a cycle, a top-up,
/// a pulse on every PIP while cranking, bank fire, an injector held open) every gram reaches the
/// ports, once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct InjectorReader {
    /// The ring's edge count read so far.
    seen: u64,
    /// The latest opening.
    latest: Option<Opening>,
}

impl InjectorReader {
    /// A reader that takes `ring` from now on; an opening in progress keeps its rising edge, so
    /// it is credited whole.
    fn at(ring: &HsoEdgeRing) -> InjectorReader {
        let latest = ring.iter().last().filter(|e| e.high).map(|e| Opening { rise: e.state, fall: None, credited: 0.0 });
        InjectorReader { seen: ring.total(), latest }
    }

    /// Whether the ring overwrote edges this reader has not read.
    fn lost(&self, ring: &HsoEdgeRing) -> bool {
        ring.total().saturating_sub(self.seen) > HSO_EDGE_RING as u64
    }

    /// The fuel the pin delivered up to state `t` and not yet credited, g. The edges up to `t` are
    /// read in order: a rising edge less than `close` states after the latest opening closed opens
    /// it again (one opening, one dead time), any other starts a new one. Each opening delivers
    /// `grams(open time - dead)` (nothing inside its dead time), credited up to its close or `t`.
    fn deliver(&mut self, ring: &HsoEdgeRing, t: u64, close: u64, sps: f64, dead: f64, grams: &dyn Fn(f64) -> f64) -> f64 {
        let credit = |o: &mut Opening, to: u64| {
            let end = o.fall.map_or(to, |f| f.min(to));
            let open = end.saturating_sub(o.rise) as f64 / sps - dead;
            let g = if open > 0.0 { grams(open) } else { 0.0 };
            // (A dead time that grew with a falling battery takes nothing back.)
            let add = (g - o.credited).max(0.0);
            o.credited = o.credited.max(g);
            add
        };
        let total = ring.total();
        let held = total.min(HSO_EDGE_RING as u64);
        let unread = total.saturating_sub(self.seen).min(held);
        let mut sum = 0.0;
        for e in ring.iter().skip((held - unread) as usize) {
            if e.state > t {
                break;
            }
            self.seen += 1;
            if e.high {
                match &mut self.latest {
                    Some(o) if o.fall.is_some_and(|f| e.state.saturating_sub(f) < close) => o.fall = None,
                    Some(o) if o.fall.is_none() => {}
                    _ => self.latest = Some(Opening { rise: e.state, fall: None, credited: 0.0 }),
                }
            } else if let Some(o) = self.latest.as_mut().filter(|o| o.fall.is_none()) {
                o.fall = Some(e.state);
                sum += credit(o, e.state);
            }
        }
        if let Some(o) = &mut self.latest {
            sum += credit(o, t);
        }
        sum
    }
}

/// One cylinder's intake port (fte1-cold-start-v4r.md sections 5.2 and 5.3): the fuel its
/// injector delivered since the cylinder last took a charge, the wall film, and what of both
/// will burn in the next charge. Every opening of the injector adds its grams as it flows: the
/// vapour share v joins the next charge, the rest wets the wall; the film flows out at film / tau
/// while the crank turns, and of that outflow the share u reaches the cylinder unburned. Each
/// intake event takes what is waiting as the charge. With no film (`[plant]` gives none) v is 1:
/// every gram burns in the charge it was injected for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Port {
    /// The injector signal feeding it (in `IoMap::inj_hso` order).
    signal: usize,
    /// Its bank on the fuel side.
    bank: usize,
    /// Fuel the injector delivered since the latest charge, g.
    fuel: f64,
    /// What will burn in the next charge, g: the vapour share of that fuel and the film's burning
    /// outflow since the latest charge.
    vapour: f64,
    /// The wall film, g.
    film: f64,
    /// The machine state the film was last brought up to.
    at: u64,
    /// The latest charge: the fuel injected for it, the fuel in it that burns, and its air, g.
    charge: f64,
    charge_vapour: f64,
    charge_air: f64,
    /// It has drawn a charge with fuel in it since the crank last started turning.
    fuelled: bool,
    /// The fuel the pulse-mass saturation has taken out of this port's deliveries since the plant
    /// was built, g ([`crate::defs::PulseSaturation`]): it never burns, joins the film or reaches
    /// the exhaust as vapour. Kept only to be read.
    lost: f64,
}

/// One intake port read from outside the plant ([`EngineSim::port_views`]), grams: the fuel the
/// injector has delivered since the latest charge and the vapour of it (with the film's burning
/// outflow) waiting for the next charge, the wall film, the latest charge's injected fuel,
/// burning vapour and air, and the fuel the pulse-mass saturation has taken out in all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PortView {
    pub waiting_g: f64,
    pub waiting_vapour_g: f64,
    pub film_g: f64,
    pub charge_g: f64,
    pub charge_vapour_g: f64,
    pub charge_air_g: f64,
    pub saturation_lost_g: f64,
}

/// The film's (v, tau, u) for a step: the engine file's curves at the coolant, or with no film
/// v = 1 (the film never fills); the pulse-mass saturation's (gamma in grams, the share of it
/// that acts) where it acts at the coolant; and whether it acts on the charge (what reaches the
/// cylinder) rather than on the delivery ([`crate::defs::PulseSaturation::on_charge`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct FilmNow {
    v: f64,
    tau: f64,
    u: f64,
    saturation: Option<(f64, f64)>,
    on_charge: bool,
}

/// The share of `m` grams delivered to a port between two charges that the port uses, Ma 2005
/// Eq. 2.18 without its UFF20 (whose part the vapour share and the film play here):
/// U(m) = m (1 - (2/pi) atan(m / gamma)).
fn pulse_used(m: f64, gamma: f64) -> f64 {
    m * (1.0 - std::f64::consts::FRAC_2_PI * (m / gamma).atan())
}

impl Port {
    /// The film flows out up to state `t` (only while the crank turns: with no air through the
    /// port, INFERENCE, the vapour stays where it is and the wall keeps its fuel).
    fn flow(&mut self, t: u64, sps: f64, f: FilmNow, turning: bool) {
        let dt = t.saturating_sub(self.at) as f64 / sps;
        self.at = t;
        if turning && self.film > 0.0 && dt > 0.0 {
            let out = self.film * (1.0 - (-dt / f.tau).exp());
            self.film -= out;
            self.vapour += (1.0 - f.u) * out;
        }
    }

    /// `g` grams arrive from the injector. Where the pulse-mass saturation acts on the delivery,
    /// the port uses U(m + g) - U(m) of them, m being what it has received since the latest
    /// charge, so a pulse split over steps is used as the whole pulse (`m` counts from the charge,
    /// Ma's per-cycle RINJ); the share `w` of the term that acts takes that much of the excess
    /// away. Where it does not act on the delivery every gram is used, by the same arithmetic as
    /// before the term.
    fn receive(&mut self, g: f64, f: FilmNow) {
        let Some((gamma, w)) = f.saturation.filter(|_| !f.on_charge) else {
            self.fuel += g;
            self.vapour += f.v * g;
            self.film += (1.0 - f.v) * g;
            return;
        };
        let lost = w * (g - (pulse_used(self.fuel + g, gamma) - pulse_used(self.fuel, gamma))).max(0.0);
        let used = g - lost;
        self.fuel += g;
        self.lost += lost;
        self.vapour += f.v * used;
        self.film += (1.0 - f.v) * used;
    }

    /// The cylinder takes its charge, with `air` grams of air. Where the pulse-mass saturation
    /// acts on the charge, of the c grams that reach the cylinder (the deliveries' vapour share
    /// and the film's outflow since the latest charge) it burns U(c), the share `w` of the term
    /// that acts taking that much of the excess away.
    fn draw(&mut self, air: f64, f: FilmNow) {
        self.charge_air = air;
        self.charge = std::mem::take(&mut self.fuel);
        let mut vapour = std::mem::take(&mut self.vapour);
        if let (true, Some((gamma, w))) = (f.on_charge, f.saturation) {
            let lost = w * (vapour - pulse_used(vapour, gamma)).max(0.0);
            self.lost += lost;
            vapour -= lost;
        }
        self.charge_vapour = vapour;
        self.fuelled |= self.charge > 0.0 || self.charge_vapour > 0.0;
    }
}

/// The ports for `io` and the profile's `[plant] injector_cylinders` (one each without it): a
/// signal feeding n cylinders is n injectors on one driver, each port receiving its pulse.
fn ports_for(io: &IoMap, cylinders: Option<&[u8]>) -> Vec<Port> {
    let fed = |i: usize| cylinders.and_then(|c| c.get(i)).map_or(1, |&n| n as usize);
    (0..io.inj_hso.len()).flat_map(|i| std::iter::repeat_n(Port { signal: i, bank: io.injector_bank(i), ..Port::default() }, fed(i))).collect()
}

/// The crank angle in the 720° cycle (from cylinder event 0's TDC) at which port `p` takes its
/// charge. INFERENCE: the ports are the cylinders in order (port p feeds cylinder p + 1: the
/// injector signals are numbered inj1...injN, and a bank-fire signal's cylinders follow on), and
/// the charge is taken at the end of its intake stroke, bottom dead centre 180° before its
/// firing TDC; the format names neither the cylinder an injector feeds nor the valve timing,
/// and the mixture is read per bank over whole cycles, so this places a pulse in one charge or
/// the next, never changes how much fuel arrives.
fn charge_deg(g: &EngineGeometry, p: usize) -> f64 {
    let n = g.firing_order.len().max(1);
    let cyl = (p % n) as u8 + 1;
    let k = g.firing_order.iter().position(|&c| c == cyl).unwrap_or(p % n);
    (g.tdc(k as u64) - 180.0).rem_euclid(720.0)
}

/// The richest mixture that still burns, λ (INFERENCE: about the rich flammability limit of
/// gasoline in air, an equivalence ratio near 3.3).
const RICH_BURN_LIMIT: f64 = 0.3;

/// The share of the best torque a mixture of `lam` gives: best near λ 0.9, falling as the square
/// either side; a misfire beyond λ 1.6 (and nothing with no fuel). Below λ 0.5 the burn falls in a
/// straight line to nothing at [`RICH_BURN_LIMIT`] (INFERENCE: an over-rich charge burns slowly
/// and partly rather than not at all), so a rich pulse or two costs torque, not the engine (EDIS
/// E4 branch review: ANY1's KOER, where one rich pulse pair stalled the engine at idle). `lam` is
/// the burning (vapour) mixture, so this holds from the first firing (fte1-cold-start-v4r.md
/// section 5.4: the hard limit at the catch was there while the plant judged the supplied fuel).
fn mixture_efficiency(lam: f64) -> f64 {
    let peak = |l: f64| (1.0 - 1.2 * (l - 0.9).powi(2)).max(0.0);
    if (0.5..1.6).contains(&lam) {
        peak(lam)
    } else if (RICH_BURN_LIMIT..0.5).contains(&lam) {
        peak(0.5) * (lam - RICH_BURN_LIMIT) / (0.5 - RICH_BURN_LIMIT)
    } else {
        0.0
    }
}

/// The torque per gram of air per engine cycle the plant takes for an engine whose file the
/// closed-cycle model cannot read ([`crate::defs::PlantDef::torque_model`]), N·m/g: the value
/// every engine ran on before (a PLACEHOLDER; the model gives 89-91 at full load for the 5.0 and
/// 92-95 for the Duratec).
pub const TORQUE_PER_GRAM_STAND_IN: f64 = 88.0;

/// The heat capacity the plant warms for an engine whose file gives no `[thermal]`, J/K. It is
/// not an engine's figure (PLACEHOLDER): every engine ran on it until the plant read the file's
/// own coolant, oil and metal (research `r11-plant-physics.md` section 3).
pub const HEAT_CAPACITY_STAND_IN_J_PER_K: f64 = 70_000.0;

/// Lower heating value of gasoline, J/kg, and the share of it a firing cylinder releases
/// ([`crate::defs::Fuel`]'s default 43.4 MJ/kg, INFERENCE; the combustion efficiency of "a recent
/// gasoline engine varies between approximately 0.96 and 0.97", the warm-up thesis cited at
/// [`coolant_heat_w`], section 3.2, as `cycle.rs` takes it).
const FUEL_LHV_J_PER_KG: f64 = 43.4e6;
const COMBUSTION_EFFICIENCY: f64 = 0.97;

/// The exhaust gas temperature leaving the engine against the cylinders' flow, the plant's
/// mean-value law (emulator/docs/plans/evidence/boost/model.md section 5.5, from Eriksson's
/// "temperature out of the engine ... as a function of air mass flow"): [`EXHAUST_IDLE_K`] at no
/// flow rising to [`EXHAUST_FULL_K`], with the flow that sets the rise per litre swept, and
/// hotter by [`EXHAUST_RETARD_K_PER_DEG`] for each degree the spark is behind best torque. Values
/// INFERENCE (model.md: 650 K, 1150 to 1250 K, 10 to 15 K a degree; the flow constant is the
/// turbocharged 2.0's 0.03 kg/s, ford-cosworth-yb-2.0-turbo.toml, per litre).
const EXHAUST_IDLE_K: f64 = 650.0;
const EXHAUST_FULL_K: f64 = 1200.0;
const EXHAUST_FLOW_KG_S_PER_L: f64 = 0.015;
const EXHAUST_RETARD_K_PER_DEG: f64 = 12.0;

/// What [`coolant_heat_w`] balances.
struct HeatFlows {
    /// Fuel burning, g/s, and the air through the cylinders, g/s.
    burned_gps: f64,
    air_gps: f64,
    displacement_l: f64,
    /// Spark behind best torque, degrees.
    retard_deg: f64,
    /// The air drawn in and the engine's own temperature, °C.
    intake_c: f64,
    wall_c: f64,
    /// Work the gas does on the pistons and the work leaving at the flywheel, W (the second is
    /// negative while the starter, the car or the crank's own inertia turns the engine).
    indicated_w: f64,
    brake_w: f64,
}

/// Heat into the engine's metal, coolant and oil, W, by the first law over the engine: the
/// fuel's heat, less the exhaust's enthalpy above the intake air, less the work at the flywheel.
/// What is left went to the walls or was rubbed into the oil, so friction heat is in it, and at
/// idle (no flywheel work) all the indicated work ends there. This is "method 2" of the measured
/// warm-up model the plant is checked against, `Qwall = Qfuel - Qexh - Pout` (A. Haury and
/// J. Volkering, "Modelisation of the engine coolant warming-up behavior", master's thesis 2011:13,
/// Chalmers University of Technology, 2011, eq. 2.15 and sections 3.2 to 3.4:
/// https://publications.lib.chalmers.se/records/fulltext/152895.pdf; research
/// `r11-plant-physics.md` section 3 has the check against its measured curves). The exhaust
/// cannot carry more than the heat the cycle rejects (the fuel's heat less the indicated work).
/// With no fuel burning the gas leaves at the engine's own temperature (INFERENCE: motored air
/// warmed by the walls), so an overrun cools the walls by the air and warms them by the friction.
fn coolant_heat_w(h: &HeatFlows) -> f64 {
    let fuel_w = h.burned_gps * 1e-3 * FUEL_LHV_J_PER_KG * COMBUSTION_EFFICIENCY;
    let flow_kg_s = (h.air_gps + h.burned_gps) * 1e-3;
    let intake_k = h.intake_c + 273.15;
    let exhaust_w = if fuel_w > 0.0 {
        let fired_k = EXHAUST_IDLE_K + (EXHAUST_FULL_K - EXHAUST_IDLE_K) * (1.0 - (-flow_kg_s / (EXHAUST_FLOW_KG_S_PER_L * h.displacement_l)).exp()) + EXHAUST_RETARD_K_PER_DEG * h.retard_deg;
        (flow_kg_s * crate::induction::gas::CP_EXH * (fired_k - intake_k)).clamp(0.0, (fuel_w - h.indicated_w).max(0.0))
    } else {
        flow_kg_s * crate::induction::gas::CP * (h.wall_c + 273.15 - intake_k)
    };
    fuel_w - exhaust_w - h.brake_w
}

/// Heat the engine loses to the air around it, W/K of coolant above ambient, against road speed
/// (km/h): 12 W/K standing, 55 at 50 km/h and 90 at 100 km/h, fitted to a production car's
/// measured cool-down curves in a climatic wind tunnel (the thesis cited at [`coolant_heat_w`],
/// eq. 3.10 and figure 3.6, a Volvo S60 five-cylinder). INFERENCE that another car's engine bay
/// loses about as much; held past 100 km/h.
fn block_loss_w_per_k(kph: f64) -> f64 {
    let v = kph.clamp(0.0, 100.0);
    if v <= 50.0 { 12.0 + (55.0 - 12.0) * v / 50.0 } else { 55.0 + (90.0 - 55.0) * (v - 50.0) / 50.0 }
}

/// Whether a charge can burn in `mode`: combustion needs the ignition and injector supply the key
/// gives, cranking or running (a crank held by `auto_start` off does not fire).
fn fires(mode: EngineMode, ctl: &EngineControls) -> bool {
    match mode {
        EngineMode::Run => ctl.supply.key.ignition(),
        EngineMode::Crank => ctl.supply.key.ignition() && ctl.auto_start,
        EngineMode::Off => false,
    }
}

/// The starter turns with the crank: while cranking (whatever started the crank) and while the
/// key holds Start.
fn starter_engaged(mode: EngineMode, ctl: &EngineControls) -> bool {
    mode == EngineMode::Crank || ctl.supply.key.starter()
}

/// The spark advance of best torque, degrees BTDC, at `map_ratio`: about 25° at full load, 40°
/// at high vacuum. D11: above 1 bar a charged engine's MBT falls 3° per bar (INFERENCE stopgap
/// until EP4); a naturally aspirated engine keeps the legacy line.
fn mbt_deg(charged: bool, map_ratio: f64) -> f64 {
    if charged { 25.0 + 15.0 * (1.0 - map_ratio).max(0.0) - 3.0 * (map_ratio - 1.0).max(0.0) } else { 25.0 + 15.0 * (1.0 - map_ratio) }
}

/// The share of the best torque a firing at `adv` degrees BTDC gives when best torque is at
/// `mbt`: falling as the square either side, never below 0.1.
fn spark_efficiency(adv: f64, mbt: f64) -> f64 {
    (1.0 - ((adv - mbt) / 40.0).powi(2)).clamp(0.1, 1.0)
}

/// One cylinder's firing as the exhaust hears it, for the engine sound ([`crate::sound`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Firing {
    /// The machine state of the spark.
    pub state: u64,
    /// The cylinder, from 1, and its bank, from 0.
    pub cylinder: u8,
    pub bank: u8,
    /// The spark's advance, degrees BTDC.
    pub advance_deg: f64,
    /// The crank's speed at the spark, rpm: the voice times the exhaust valve's opening from it.
    pub rpm: f64,
    /// The charge's air over the air the cylinder's swept volume holds at the barometric
    /// pressure and the intake air's temperature (about 1 at wide-open throttle unboosted).
    pub fill: f64,
    /// The share of the best torque the charge gives: its mixture's and its spark's efficiency,
    /// as the torque model counts them; 0 when nothing burns (no fuel, a mixture past the
    /// limits, the ignition supply off).
    pub burn: f64,
    /// An afterfire this firing's blowdown lit in its bank's pipe: the unburned slug waiting
    /// there burned, its heat as a share of a full charge's fuel heat (a cylinder of air at the
    /// barometric pressure and intake temperature, stoichiometric); 0 for none
    /// ([`crate::defs::ExhaustDef`]).
    pub afterfire: f64,
}

/// A bank's unburned slug waiting in its pipe for a hot blowdown ([`crate::defs::ExhaustDef`]):
/// fuel vapour and air, grams, and the slug's moles (with any burned gas in it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExhaustSlug {
    pub fuel_g: f64,
    pub air_g: f64,
    pub gas_mol: f64,
}

/// Firings kept for the engine sound: well over one 50 ms audio buffer at 8000 RPM on 8
/// cylinders (about 27).
const FIRING_LOG: usize = 256;

/// The DUCE's HLOS injector output (EEC-V V4e, D15): in HLOS a retriggerable pulse of the
/// width register's length from each PIP rising edge (io-timing.md §2.10, HWREF PDF 402, 422),
/// kept as an HSO pin is (a record and an edge ring), so the injector reading takes it as it
/// takes a channel. The board drives every injector from it in HLOS (INFERENCE: the HLOS INJ PW
/// pin's wiring is not traced).
#[derive(Clone, Debug, Default)]
struct HlosInjector {
    record: HsoPinRecord,
    ring: HsoEdgeRing,
    high: bool,
    /// Pulses due, (start, end), in order; at most [`HLOS_INJ_QUEUE`].
    due: VecDeque<(u64, u64)>,
    /// Per injector signal: the record's clears and high states already counted.
    seen: Vec<(u64, u64)>,
    /// HLOS was on at the last measurement (the counters are re-attached on a change).
    on: bool,
}

/// States from a PIP rising edge to the HLOS injector pulse: the middle of the pin table's 9-27
/// (io-timing.md §2.10, C19).
const HLOS_INJ_LATENCY: u64 = 18;

/// HLOS injector pulses held ahead (PIP edges are scheduled one physics step ahead).
const HLOS_INJ_QUEUE: usize = 64;

impl HlosInjector {
    /// A PIP rising edge at `at` with the width register at `width` states: a pulse starts, or
    /// one under way (or due) is stretched to end `width` after this edge's start.
    fn trigger(&mut self, at: u64, width: u64) {
        if width == 0 {
            return;
        }
        let start = at + HLOS_INJ_LATENCY;
        // Retriggered: an edge before the pulse ends stretches it.
        if let Some(last) = self.due.back_mut().filter(|last| start <= last.1) {
            last.1 = last.1.max(start + width);
        } else if self.due.len() < HLOS_INJ_QUEUE {
            self.due.push_back((start, start + width));
        }
    }

    /// The pin's edges up to `now` into the record and the ring.
    fn advance(&mut self, now: u64) {
        while let Some(&(start, end)) = self.due.front() {
            if !self.high {
                if start > now {
                    break;
                }
                self.high = true;
                self.record.sets += 1;
                self.record.last_set = start;
                self.ring.push(HsoEdge { state: start, high: true });
            }
            if end > now {
                break;
            }
            self.due.pop_front();
            self.high = false;
            self.record.clears += 1;
            self.record.high_states += end.saturating_sub(self.record.last_set);
            self.record.last_clear = end;
            self.ring.push(HsoEdge { state: end, high: false });
        }
    }
}

/// The engine simulator. Includes the profile's bench models (OCC and the fuel-pump monitor).
#[derive(Clone)]
pub struct EngineSim {
    pub cfg: EngineConfig,
    /// The breathing parts: the intake of a naturally aspirated engine (`Pass`, from `[induction]`)
    /// or a charged engine's. `None`: the engine file gives neither, and the plant breathes through
    /// the PLACEHOLDER divider.
    charged: Option<ChargedParts>,
    /// The boost solenoid's duty held by the plant itself instead of the module's pin (a test
    /// hook: the boost against duty, without the ROM's loop). `None`: the pin.
    boost_duty_override: Option<f64>,
    pub ctl: EngineControls,
    pub state: EngineState,
    pub out: EngineOutputs,
    bench: BenchPlant,
    /// The ignition module. Chosen at every step from [`EngineControls::ignition`] and the
    /// calibration; a different kind or cylinder count starts the crank over.
    pub ignition: Ignition,
    /// How it was chosen.
    pub ign_source: IgnitionSource,
    /// The crank: its angle, and the PIP clock.
    crank: Crank,
    /// The ignition's latest output (reused buffer).
    ign_out: IgnOut,
    /// The next camshaft-signal edge (crank angle, level), once the crank has turned with a
    /// profile that drives CID.
    cid_next: Option<(f64, bool)>,
    /// Latest firing of each cylinder (machine state, advance), for the torque.
    cyl_spark: Vec<Option<(u64, f64)>>,
    /// Each coil's latest firing, the machine state (index = coil, A = 0).
    coil_spark: Vec<Option<u64>>,
    /// The latest firings (machine state, advance), oldest first.
    recent_sparks: std::collections::VecDeque<(u64, f64)>,
    /// The latest firings as the exhaust hears them, oldest first, at most [`FIRING_LOG`].
    firings: std::collections::VecDeque<Firing>,
    /// Each bank's unburned slug waiting in its pipe ([`ExhaustSlug`]).
    exhaust_slugs: [Option<ExhaustSlug>; 2],
    /// The state of the last `update`, to notice a rebuilt CPU (states going backwards).
    last_state: u64,
    next_step: u64,
    /// The state of the current physics step.
    step_state: u64,
    /// Bookkeeping for output measurement.
    seen_clears: [u64; 10],
    seen_high: [u64; 10],
    lso_last: u8,
    lso_since: u64,
    lso_high: [u64; 8],
    /// Each LSO bit's high share over the last step (0 to 1).
    lso_mean: [f64; 8],
    vss_half: u64,
    /// The MAP wave's half period as last set, machine states (0: stopped).
    map_half: u64,
    attached: bool,
    /// Fuel per engine cycle per bank (g): the fuel injected for each of the bank's cylinders'
    /// latest charges ([`Port`]).
    fuel_step: PerBank,
    /// Of it, what burns (g per engine cycle): the vapour in those charges, film included.
    vapour_step: PerBank,
    /// The mixture's share of the best torque over every cylinder: the mean of each cylinder's
    /// latest charge's [`mixture_efficiency`] (a cylinder with no fuelled charge gives nothing).
    charge_burn: f64,
    /// The air of the fuelled cylinders' latest charges, g per engine cycle per bank.
    air_step: PerBank,
    /// The latest step's combustion torque, N·m (the catch reads it).
    combustion_nm: f64,
    /// One reader per injector signal (in `IoMap::inj_hso` order).
    inj_readers: Vec<InjectorReader>,
    /// The intake ports, one per fuelled cylinder.
    ports: Vec<Port>,
    /// Reusable scratch buffer for intake events within a step (avoids per-ms allocation).
    port_events: Vec<(u64, usize)>,
    /// Reusable scratch buffer for camshaft edges within a step.
    cid_buf: Vec<(u64, bool)>,
    /// The machine state and crank angle the ports were last brought up to.
    port_mark: (u64, f64),
    /// The DUCE's HLOS injector pin, which feeds every injector in HLOS (V4e).
    hlos_inj: HlosInjector,
    /// Steps at which an injector signal's edge ring had overwritten edges not yet read, so its
    /// pulses were split evenly from the record's totals instead (D12; not expected at 1 ms).
    pulse_overruns: u64,
    /// Thermactor air on at the last step: the profile's `am1` and `am2` pins both on.
    am_on: bool,
    /// Vehicle speed, m/s.
    speed_ms: f64,
    /// The machine's states per second, from the CPU at every [`InputModel::update`]: every
    /// conversion between machine states and the plant's seconds, rpm and Hz uses it.
    sps: f64,
    /// Smoothed fuel mass flow per bank, g/s.
    fuel_bank_gps: PerBank,
    /// λ per bank per step, for the exhaust transport delay (newest at `exh_head`).
    exh_ring: Vec<PerBank>,
    exh_head: usize,
    /// The car's automatic, where it has one (automatics plan §2); `None` for a manual car.
    pub gearbox: Option<crate::gearbox::Gearbox>,
    /// Where the strategy's signals put the automatic's solenoids and sensors.
    trans_pins: TransPins,
    solenoid_override: Option<(Vec<bool>, f64)>,
    purge: Purge,
    /// The signals that run through the gearbox's connector, opened by `ctl.faults.gearbox_unplugged`.
    connector: crate::trans_connector::GearboxConnector,
}

/// The strategy's signals for an automatic's roles (automatics plan §3): each solenoid's pin, by
/// the transmission file's role names, and the sensor inputs the plant drives.
#[derive(Clone, Debug, Default)]
struct TransPins {
    /// In the file's solenoid order; `None` for a role the strategy does not drive (read off).
    solenoids: Vec<Option<Pin>>,
    /// The lock-up clutch's solenoid pin.
    lockup: Option<Pin>,
    range: Option<AnalogIn>,
    tft: Option<AnalogIn>,
    /// Output and turbine speed sensors: a device capture (`cap:`) or an HSI pin.
    oss: Option<SpeedIn>,
    tss: Option<SpeedIn>,
    /// The variable-force solenoid's monitor input (`<role>_monitor`), its command pin and its
    /// coil's resistance.
    pressure: Option<(AnalogIn, Pin, f64)>,
}

/// The canister purge as the plant runs it: the strategy's valve output (`signal.purge`) and
/// flow sensor input (`signal.purge_flow`), the valve's averaged opening and its flow.
#[derive(Clone, Debug, Default)]
struct Purge {
    valve: Option<Pin>,
    sensor: Option<AnalogIn>,
    /// The valve's opening (0..1), its pin's on-time averaged over the valve's response.
    opening: f64,
    /// The flow it passes now, kg/s.
    flow: f64,
}

/// The critical pressure ratio of air through an orifice: below it the flow is choked (it no
/// longer rises with more vacuum). Physics, not a vehicle's value.
const CHOKED_RATIO: f64 = 0.528;

/// An orifice's flow at manifold-to-ambient pressure ratio `pr`, as a share of its choked flow.
fn orifice_share(pr: f64) -> f64 {
    let pr = pr.clamp(0.0, 1.0);
    if pr <= CHOKED_RATIO { 1.0 } else { ((1.0 - pr) / (1.0 - CHOKED_RATIO)).sqrt() }
}

/// Where a gearbox speed sensor's pulses go: a device capture the plant sets a frequency on, or
/// an HSI pin it drives a square wave on (with the half period it last set, in machine states).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpeedIn {
    Cap(u16),
    Hsi { pin: u8, half: u64 },
}

impl TransPins {
    fn resolve(l: &StrategyLedger, def: &crate::defs::TransmissionDef) -> TransPins {
        let pin = |name: &str| l.signal(name).map(|s| s.pin);
        let cap = |name: &str| match pin(name) {
            Some(Pin::Cap { addr }) => Some(SpeedIn::Cap(addr)),
            Some(Pin::Hsi(n)) => Some(SpeedIn::Hsi { pin: n, half: 0 }),
            _ => None,
        };
        TransPins {
            solenoids: def.solenoids.iter().map(|s| pin(&s.role)).collect(),
            lockup: def.converter.lockup.as_ref().and_then(|lk| lk.solenoid.as_deref()).and_then(pin),
            range: pin("range").and_then(AnalogIn::of),
            tft: pin("tft").and_then(AnalogIn::of),
            oss: cap("oss"),
            tss: cap("tss"),
            pressure: def.solenoids.iter().find(|s| s.kind == crate::defs::SolenoidKind::Vfs).and_then(|s| {
                let monitor = pin(&format!("{}_monitor", s.role)).and_then(AnalogIn::of)?;
                Some((monitor, pin(&s.role)?, s.resistance_ohm?))
            }),
        }
    }
}

/// How much of the time a solenoid's pin is on (0..1): a level as 0 or 1, a duty as itself, a
/// register as its byte over 255.
/// Sets a driver's switch input (`[plant.inputs] switches`) closed (`on`) or open, or a
/// two-level digital input (`states`) to its level: a bit of an input port, of the switch inputs
/// behind an 8065's expander, or an HSI line (a timed edge now, when the line is not at the
/// level already, so the module captures the change as it would a real one). The engine plant
/// drives it from its controls; on the bench, or with no plant, an operator works the switch on
/// the harness.
pub fn switch_on(cpu: &mut Cpu, pin: Pin, on: bool) {
    match pin {
        Pin::Hsi(n) => {
            let p = &mut cpu.bus.periph;
            if (p.hsi_pins() >> n & 1 == 1) != on {
                p.schedule_hsi_edge(p.states, n, on);
            }
        }
        // A bit of the switch inputs behind an 8065's expander.
        Pin::PortIn { addr, bit } if addr == crate::bus65::LSI_B => {
            if let Some(x) = cpu.bus.x65.as_deref_mut() {
                x.expander.inputs = x.expander.inputs & !(1 << bit) | u8::from(on) << bit;
            }
        }
        Pin::PortIn { addr, bit } => cpu.bus.set_input_bit(addr, bit, on),
        // A bit of an expander input register the loopback answers.
        Pin::LsiX { reg, bit } => {
            if let Some(x) = cpu.bus.x65.as_deref_mut() {
                x.drive_lsi(usize::from(reg), bit, Some(on));
            }
        }
        _ => {}
    }
}

fn pin_duty(pin: Pin, bus: &crate::bus::Bus) -> f64 {
    match pin.reading(bus) {
        crate::ledger::PinReading::Level(b) => f64::from(u8::from(b)),
        crate::ledger::PinReading::Duty(d) => d.clamp(0.0, 1.0),
        crate::ledger::PinReading::Counts(c) => f64::from(c.min(255)) / 255.0,
        crate::ledger::PinReading::Hz(_) => 0.0,
    }
}

impl EngineSim {
    pub fn new(cfg: EngineConfig) -> EngineSim {
        let ambient = EngineControls::default().ambient_c;
        let banks = cfg.io.fuel_banks();
        let cylinders = cfg.geometry.cylinders() as usize;
        let injectors = cfg.io.inj_hso.len();
        let intake = cfg.intake;
        let mut e = EngineSim {
            charged: None,
            boost_duty_override: None,
            state: EngineState {
                rpm: 0.0,
                ect_c: ambient,
                act_c: ambient,
                intake_c: ambient,
                map_ratio: 1.0,
                airflow_kgh: 0.0,
                cyl_air_kgh: 0.0,
                vbat: cfg.vbat_rest,
                mode: EngineMode::Off,
                mode_s: 0.0,
                start_excess: cfg.oil.as_ref().map_or(0.0, |o| o.start_ratio(ambient) - 1.0),
                thermostat: 0.0,
                lambda: PerBank::new(banks),
                lambda_exh: PerBank::new(banks),
                ego_v: PerBank::new(banks),
                lambda_post: PerBank::new(banks),
                ego_post_v: PerBank::new(banks),
                fuel_gps: 0.0,
                ego_hot_s: 0.0,
                mph: 0.0,
                torque_nm: 0.0,
                clutch: 0.0,
                stalled: false,
                starter_overrun: false,
                runner_position: 0.0,
                runner_chamber_vac_pa: 0.0,
                runner_reservoir_vac_pa: 0.0,
                ac_clutch: false,
                fan_on: false,
                ac_head_pa: 0.0,
                ac_high_pressure: false,
                induction: InductionState::Natural,
            },
            ignition: Ignition::new(IgnitionKind::Tfi, cfg.tfi),
            ign_source: IgnitionSource::default(),
            crank: Crank::new(),
            ign_out: IgnOut::default(),
            cid_next: None,
            cyl_spark: vec![None; cylinders],
            coil_spark: Vec::new(),
            recent_sparks: std::collections::VecDeque::with_capacity(RECENT_SPARKS + 1),
            firings: std::collections::VecDeque::with_capacity(FIRING_LOG),
            exhaust_slugs: [None; 2],
            ctl: EngineControls::default(),
            out: EngineOutputs { inj_pw_ms: vec![0.0; injectors], ..EngineOutputs::default() },
            // The ignition model owns IDM, so the bench's heartbeat is off; its rest-low lines
            // stay low under the engine too (F12), except the speed sensors the engine drives and
            // the lines a driver's switch or a state of the car sets (`[plant.inputs] switches`,
            // `states`): the A/C request rests low only while the driver leaves it off.
            bench: {
                let mut b = BenchPlant::from_profile(cfg.ledger.bench());
                b.idm = false;
                let l = cfg.ledger.ledger();
                let speed = ["vss", "tss", "oss"].iter().filter_map(|n| match l.signal(n).map(|s| s.pin) {
                    Some(Pin::Hsi(h)) => Some(1u8 << h),
                    _ => None,
                });
                // Gate: CONSUMERS[engine] "EngineSim::for_ledger": the HSI lines the plant's
                // switches and states drive.
                b.release_hsi(speed.fold(0, |m, b| m | b) | cfg.ledger.engine().inputs.hsi_lines());
                b
            },
            last_state: 0,
            next_step: 0,
            step_state: 0,
            seen_clears: [0; 10],
            seen_high: [0; 10],
            lso_last: 0,
            lso_since: 0,
            lso_high: [0; 8],
            lso_mean: [0.0; 8],
            vss_half: 0,
            map_half: 0,
            attached: false,
            fuel_step: PerBank::new(banks),
            vapour_step: PerBank::new(banks),
            charge_burn: 0.0,
            air_step: PerBank::new(banks),
            combustion_nm: 0.0,
            inj_readers: vec![InjectorReader::default(); injectors],
            // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
            ports: ports_for(&cfg.io, cfg.ledger.engine().inj_cylinders.as_deref()),
            port_events: Vec::new(),
            cid_buf: Vec::new(),
            port_mark: (0, 0.0),
            hlos_inj: HlosInjector { seen: vec![(0, 0); injectors], ..HlosInjector::default() },
            pulse_overruns: 0,
            am_on: false,
            speed_ms: 0.0,
            sps: DEFAULT_STATES_PER_SECOND as f64,
            fuel_bank_gps: PerBank::new(banks),
            exh_ring: vec![PerBank::new(banks); EXH_RING],
            exh_head: 0,
            gearbox: cfg.transmission.clone().map(|d| crate::gearbox::Gearbox::new(d, ambient)),
            trans_pins: cfg.transmission.as_deref().map(|d| TransPins::resolve(cfg.ledger.ledger(), d)).unwrap_or_default(),
            solenoid_override: None,
            connector: crate::trans_connector::GearboxConnector::of(cfg.ledger.ledger(), cfg.transmission.as_deref()),
            purge: Purge {
                valve: cfg.vehicle.as_ref().and(cfg.ledger.ledger().signal("purge").map(|s| s.pin)),
                sensor: cfg.vehicle.as_ref().and(cfg.ledger.ledger().signal("purge_flow").and_then(|s| AnalogIn::of(s.pin))),
                ..Purge::default()
            },
            cfg,
        };
        if let Some(parts) = intake {
            e.set_charged(ChargedParts::Pass(parts));
        }
        e
    }

    /// The engine for a strategy whose ledger declares `engine` and links an engine file with a
    /// `[plant]` section; `None` otherwise (no link, no plant).
    // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
    pub fn for_ledger(l: &std::sync::Arc<StrategyLedger>) -> Option<EngineSim> {
        EngineSim::on_files(l, &PlantFiles::default()).ok()
    }

    /// The engine for `l` on the engine and vehicle `files` names ([`PlantFiles`]; its ledger's
    /// links where they name none): why not, where it cannot be built. A vehicle that does not
    /// resolve leaves the strategy without its engine, as a broken engine file does.
    pub fn on_files(l: &std::sync::Arc<StrategyLedger>, files: &PlantFiles) -> Result<EngineSim, EngineFileError> {
        let r = LedgerRef::new(l.clone()).ok_or(EngineFileError::NoLink)?;
        let k = plant_def_on(l, files)?;
        let vehicle = vehicle_def_on(l, files).map_err(EngineFileError::Vehicle)?;
        let transmission = transmission_def_for(l, vehicle.as_deref()).map_err(EngineFileError::Transmission)?;
        Ok({
            // A pump monitor on an A/D channel the plant drives (VET1's and T4J1's ad4, their
            // EGO2) is the plant's to write, at its own steps (`drive_inputs`): the bench's
            // writes in between would make the line flicker.
            let fpm_driven = matches!(r.bench().fpm.as_ref().map(|f| f.line), Some(crate::ledger::FpmLine::Ad { channel, .. }) if r.engine().driven_ad >> channel & 1 == 1);
            let mut e = EngineSim::new(EngineConfig { vehicle: vehicle.clone(), transmission, ..EngineConfig::with_engine(r, &k) });
            if let Some(d) = &k.roots {
                e.set_charged(ChargedParts::roots(d, k.displacement_l));
            }
            // A turbo `[boost]` is fitted only where the module reads manifold pressure from the
            // plant (`[plant] map_input`, B4): with no MAP input its boost loop would see no boost
            // and the engine would overboost unseen (boost plan B3, "no interim boosted engine").
            if let (Some(d), true) = (&k.turbo, e.profile().map.is_some()) {
                e.set_charged(ChargedParts::turbo(d, k.displacement_l));
            }
            if fpm_driven {
                e.bench.fpm = false;
            }
            e
        })
    }

    /// The engine profile it runs on.
    fn profile(&self) -> &EngineProfile {
        self.cfg.ledger.engine()
    }

    /// Each cylinder's latest spark (index = cylinder number - 1): the machine state it fired at
    /// and its advance, degrees BTDC; `None` until the cylinder fires. Read-only, for the views
    /// that show the firing (the UI's engine bay).
    pub fn cylinder_sparks(&self) -> &[Option<(u64, f64)>] {
        &self.cyl_spark
    }

    /// The latest firings, oldest first (at most [`FIRING_LOG`]): what the engine sound plays.
    /// A reader keeps the state of the last one it took and takes those after it.
    pub fn firings(&self) -> impl DoubleEndedIterator<Item = &Firing> {
        self.firings.iter()
    }

    /// The starter's torque now as a share of its stall torque: how hard it is working (0 when
    /// it is not engaged, past its free speed, or the engine file gives none).
    pub fn starter_load(&self) -> f64 {
        match self.cfg.starter {
            Some(st) if starter_engaged(self.state.mode, &self.ctl) && st.stall_torque_nm > 0.0 => st.torque(self.state.rpm) / st.stall_torque_nm,
            _ => 0.0,
        }
    }

    /// The plant's clock: the machine state of its last step, in seconds.
    pub fn clock_s(&self) -> f64 {
        self.step_state as f64 / self.sps
    }

    /// The starter turns with the crank (cranking, or the key held in Start).
    pub fn starter_engaged(&self) -> bool {
        self.cfg.starter.is_some() && starter_engaged(self.state.mode, &self.ctl)
    }

    /// Whether the engine breathes through a compressor (a blower or a turbo).
    fn is_charged(&self) -> bool {
        matches!(self.charged, Some(ChargedParts::Roots { .. } | ChargedParts::Turbo { .. }))
    }

    /// Each coil's latest firing, the machine state (index = coil, A = 0; shorter than the coil
    /// count until each has fired). Read-only, for the UI's engine bay.
    pub fn coil_sparks(&self) -> &[Option<u64>] {
        &self.coil_spark
    }

    /// The cylinders the injector signals fuel: the sum of `[plant] injector_cylinders`, or one
    /// per injector signal without the key.
    pub fn fuelled_cylinders(&self) -> usize {
        let prof = self.profile();
        prof.inj_cylinders.as_ref().map_or(prof.inj_hso.len(), |c| c.iter().map(|&n| n as usize).sum())
    }

    /// Set the engine and its sensors to `c` everywhere (a cold start at a given temperature, or
    /// a hot restart).
    pub fn set_temperature(&mut self, c: f64) {
        self.state.ect_c = c;
        // Soaked there: the bearing films are at the block's temperature too.
        self.state.start_excess = self.cfg.oil.as_ref().map_or(0.0, |o| o.start_ratio(c) - 1.0);
        self.state.act_c = c;
        self.state.intake_c = c;
        // An automatic's fluid soaks to the same temperature (a cold start, or a hot restart).
        if let Some(gb) = self.gearbox.as_mut() {
            gb.tft_c = c;
        }
    }

    /// Key off: the engine stops at once and the module loses power at the same moment, so call
    /// this together with a key cycle or reset (temperatures are kept; the next `update` takes
    /// the pins over again). To stop or stall the engine with the module still powered, call
    /// [`EngineSim::stop`]: the engine spins down, as a real one does. Stopping PIP dead at speed
    /// with the module powered is what A9L logs as code 14 (PIP erratic).
    pub fn key_off(&mut self, cpu: &mut Cpu) {
        self.enter(EngineMode::Off, Cause::PowerLost);
        self.state.rpm = 0.0;
        self.rest_induction();
        self.clear_ports();
        self.state.mode_s = 0.0;
        cpu.bus.periph.clear_hsi_schedule(self.profile().driven_hsi);
        self.cid_next = None;
        self.attached = false;
    }

    /// The intake ports empty: no fuel waiting, no film (the key went off, or the CPU was rebuilt).
    /// INFERENCE: what a stopped engine's ports hold over a key cycle is not modelled; a key-on
    /// prime then lays the first fuel.
    fn clear_ports(&mut self) {
        for port in &mut self.ports {
            *port = Port { signal: port.signal, bank: port.bank, ..Port::default() };
        }
    }

    /// A charged engine's pressures back to ambient (the engine stopped with the key: D9). Not in
    /// `enter`, so the mode table is untouched.
    fn rest_induction(&mut self) {
        if let Some(parts) = &self.charged {
            self.state.induction = parts.at_rest(self.cfg.baro_kpa * 1e3, self.state.act_c + 273.15);
        }
    }

    /// Breathe through `parts`: the path an engine file's `[induction]` or `[boost]` selects;
    /// tests reach it directly.
    #[doc(hidden)]
    pub fn with_induction(mut self, parts: crate::induction::Passthrough) -> EngineSim {
        self.set_charged(ChargedParts::Pass(parts));
        self
    }

    /// Fit the breathing parts `parts` (an engine file's `[induction]` or `[boost]`).
    pub fn set_charged(&mut self, parts: ChargedParts) {
        self.state.induction = parts.at_rest(self.cfg.baro_kpa * 1e3, self.state.act_c + 273.15);
        self.charged = Some(parts);
    }

    /// Hold the boost solenoid's duty at `duty` 0-1 whatever the module drives (`None`: the pin
    /// again). For tests of the boost hardware alone.
    pub fn override_boost_duty(&mut self, duty: Option<f64>) {
        self.boost_duty_override = duty;
    }

    /// Moves an automatic's lever to position `i` (an index into its file's lever), at once for
    /// the readouts and from the next step for the plant. Nothing without an automatic.
    pub fn set_lever(&mut self, i: usize) {
        if let Some(gb) = self.gearbox.as_mut() {
            let i = i.min(gb.def.lever.len().saturating_sub(1));
            gb.lever = i;
            self.ctl.lever = Some(i);
        }
    }

    /// Hold an automatic's solenoids at `states` (in its file's solenoid order) and its lock-up
    /// solenoid at a duty 0-1, whatever the module drives (`None`: the pins again); a tester's
    /// output test, and for tests of the gearbox alone. Nothing without an automatic.
    pub fn override_solenoids(&mut self, states: Option<(Vec<bool>, f64)>) {
        self.solenoid_override = states;
    }

    /// The signals that run through the gearbox's connector (none: the condition does nothing).
    pub fn gearbox_connector(&self) -> &crate::trans_connector::GearboxConnector {
        &self.connector
    }

    /// Whether output `pin` has its load: false for a gearbox solenoid while the gearbox's
    /// connector is unplugged. The one place an output monitor asks (the OCC bench model here; an
    /// 8065 expander's solenoid monitor).
    pub fn load_present(&self, pin: Pin) -> bool {
        self.connector.load_present(self.ctl.faults.gearbox_unplugged, pin)
    }

    /// The breathing parts, if the engine file gives any (`Pass`: no compressor).
    pub fn charged(&self) -> Option<&ChargedParts> {
        self.charged.as_ref()
    }

    /// Whether the plant drives a frequency MAP sensor for the module (`[plant] map_input`, F2):
    /// only then does the `map_open` fault unplug anything.
    pub fn reads_map(&self) -> bool {
        self.profile().map.is_some()
    }

    /// Whether the plant drives a cam (CID) signal for the module (`[plant] driven_hsi` names
    /// `cid`): only then does the `cam_open` fault open anything.
    pub fn has_cam(&self) -> bool {
        self.profile().cid_hsi.is_some()
    }

    /// Whether the driver's steering reaches the module or the engine: the profile names a
    /// steering state input, or the car's file gives the pump's load.
    pub fn has_steering(&self) -> bool {
        self.profile().inputs.states.iter().any(|s| s.1 == crate::ledger::PlantState::Steering) || self.cfg.vehicle.as_ref().is_some_and(|v| v.steering_pump_torque_nm.is_some())
    }

    /// The engine's switched runners, where its file names them.
    pub fn runner(&self) -> Option<&crate::defs::RunnerDef> {
        self.cfg.runner.as_ref()
    }

    /// Whether the profile names a switch input for the driver's A/C request (`[plant.inputs]
    /// switches`): only then does [`EngineControls::ac`] reach the module.
    pub fn has_ac_switch(&self) -> bool {
        self.profile().inputs.switches.iter().any(|&(_, c)| c == crate::ledger::DriverControl::Ac)
    }

    /// The driver works (`on`) or lets go of `control`, as an operator answering a self-test's
    /// prompt does: the kickdown is the pedal floored (the switch at the end of its travel) and
    /// let back to rest, the brake a firm press (as the KOER routine's) and released, the A/C
    /// request on and off, the steering turned against a load and let go. The switch input
    /// follows on the next update ([`switch_on`]).
    pub fn work_control(&mut self, control: crate::ledger::DriverControl, on: bool) {
        use crate::ledger::DriverControl;
        match control {
            DriverControl::Kickdown => self.ctl.throttle = if on { 1.0 } else { 0.0 },
            DriverControl::Brake => self.ctl.brake = if on { 0.5 } else { 0.0 },
            DriverControl::Ac => self.ctl.ac = on,
            // Steering against a load, as the power-steering switch reads it.
            DriverControl::Steering => self.ctl.steer = on,
        }
    }

    /// Off, cranking or running.
    pub fn mode(&self) -> EngineMode {
        self.state.mode
    }

    /// The latest step's combustion torque, N·m (0 when nothing burns): what the catch reads.
    pub fn combustion_nm(&self) -> f64 {
        self.combustion_nm
    }

    /// The intake ports as the plant holds them, one per fuelled cylinder in port order (port p
    /// feeds cylinder p + 1, [`charge_deg`]). Read-only: a datalogger's view of the plant for
    /// research experiments (emulator/docs/plans/evidence/cold-start/exit-cold-stall.md); reading
    /// it changes nothing.
    pub fn port_views(&self) -> impl Iterator<Item = PortView> + '_ {
        self.ports.iter().map(|p| PortView {
            waiting_g: p.fuel,
            waiting_vapour_g: p.vapour,
            film_g: p.film,
            charge_g: p.charge,
            charge_vapour_g: p.charge_vapour,
            charge_air_g: p.charge_air,
            saturation_lost_g: p.lost,
        })
    }

    /// The mixture's share of the best torque over every cylinder as the latest step took it
    /// (the mean of each cylinder's latest charge's mixture efficiency). Read-only, as
    /// [`EngineSim::port_views`].
    pub fn charge_burn(&self) -> f64 {
        self.charge_burn
    }

    /// A host sets the mode (the session's `engine` command, a test). It changes as any other
    /// change does ([`EngineSim::enter`]); with the ignition off the next update stops the
    /// engine again.
    pub fn set_mode(&mut self, to: EngineMode) {
        self.enter(to, Cause::Host);
    }

    /// Engage the starter: Crank, unless the engine already runs.
    pub fn crank(&mut self) {
        self.crank_by(Cause::Host);
    }

    /// Stop the engine with the module still powered: it spins down, as a real one does.
    pub fn stop(&mut self) {
        self.enter(EngineMode::Off, Cause::Host);
    }

    /// Crank, unless the engine runs or has no starter (its engine file gives none).
    fn crank_by(&mut self, cause: Cause) {
        if self.state.mode != EngineMode::Run && self.cfg.starter.is_some() {
            self.enter(EngineMode::Crank, cause);
        }
    }

    /// The one place the mode changes. Besides the mode:
    ///
    /// | Change | Cause | Also |
    /// |---|---|---|
    /// | any → Crank | any | `mode_s` = 0 (the crank time counts from the crank); `stalled` cleared (the starter turns) |
    /// | Crank → Run | `Caught` | `mode_s` = 0 (the run time, and the stall rule's first second, count from here) |
    /// | Crank → Run | `Host` | nothing: the crank time carries on |
    /// | Off → Run | any | nothing: `mode_s` carries on; a `stalled` engine stalls again at the next step |
    /// | → Off | any | nothing (`key_off`, a rebuilt CPU and losing the ignition do their own work at the call) |
    fn enter(&mut self, to: EngineMode, cause: Cause) {
        let s = &mut self.state;
        if s.mode == to {
            return;
        }
        match (s.mode, to, cause) {
            (_, EngineMode::Crank, _) => {
                s.mode_s = 0.0;
                s.stalled = false;
            }
            (EngineMode::Crank, EngineMode::Run, Cause::Caught) => s.mode_s = 0.0,
            _ => {}
        }
        s.mode = to;
    }

    /// Take over the pins: stop any generator on PIP and IDM, start BP, and line the
    /// bookkeeping up with the CPU's current counters.
    fn attach(&mut self, cpu: &mut Cpu) {
        // The gearbox's speed sensors on HSI pins stop until the plant drives them again.
        for sensor in [&mut self.trans_pins.oss, &mut self.trans_pins.tss].into_iter().flatten() {
            if let SpeedIn::Hsi { pin, half } = sensor {
                cpu.bus.periph.set_hsi_square_wave(*pin, 0);
                *half = 0;
            }
        }
        let (prof, bench) = (self.profile(), self.cfg.ledger.bench());
        let p = &mut cpu.bus.periph;
        let now = p.states;
        for pin in [Some(self.cfg.io.pip_hsi), Some(self.cfg.io.idm_hsi), prof.vss_hsi].into_iter().flatten() {
            p.set_hsi_square_wave(pin, 0);
        }
        p.clear_hsi_schedule(prof.driven_hsi);
        // A pulsed road speed sensor rests low while the car stands.
        if let (Some(pin), Some(_)) = (prof.vss_hsi, prof.vss_pulse_us) {
            if p.hsi_pins() >> pin & 1 == 1 {
                p.schedule_hsi_edge(now, pin, false);
            }
        }
        // A frequency MAP sensor (F2) starts at the manifold's pressure through the strategy's own
        // curve (baro with the engine stopped: the key-on BP sample reads it); its pin is
        // otherwise the bench's BP wave.
        let map = prof.map.as_ref().map(|m| (m.hsi, m.half_period(self.state.map_ratio * self.cfg.baro_kpa, p.states_per_second as f64)));
        if let Some((pin, half)) = map {
            let half = if self.ctl.faults.map_open { 0 } else { half };
            if p.hsi_square_wave(pin) != half {
                p.set_hsi_square_wave(pin, half);
            }
            self.map_half = half;
        } else if let Some(bp) = bench.bp {
            if p.hsi_square_wave(bp.hsi) != bp.half_period_states {
                p.set_hsi_square_wave(bp.hsi, bp.half_period_states);
            }
        }
        self.vss_half = 0;
        self.last_state = now;
        self.next_step = now;
        self.crank.drop_pending();
        self.step_state = now;
        // The DUCE's HLOS pin starts again: its pulses and record were on the clock of the machine
        // it was attached to (a reset rebuilds the CPU, its states from 0).
        self.hlos_inj = HlosInjector { seen: vec![(0, 0); self.cfg.io.inj_hso.len()], ..HlosInjector::default() };
        self.sync_counters(cpu);
        self.attached = true;
    }

    /// Line the output bookkeeping (the ignition's SPOUT decode, the HSO pulse counters, the LSO
    /// duty window) up with the CPU's counters now. It leaves the driven HSI pins, the crank and
    /// its pending edges alone.
    fn sync_counters(&mut self, cpu: &Cpu) {
        let p = &cpu.bus.periph;
        self.ignition.attach(&p.hso_records[self.cfg.io.spark_hso as usize]);
        for ch in 0..10 {
            self.seen_clears[ch] = p.hso_records[ch].clears;
            self.seen_high[ch] = p.hso_records[ch].high_states;
        }
        for (reader, &ch) in self.inj_readers.iter_mut().zip(&self.cfg.io.inj_hso) {
            *reader = InjectorReader::at(&p.hso_edges[ch as usize]);
        }
        // The ports keep their fuel and film (the engine is what it was); they are brought up
        // from now.
        self.port_mark = (p.states, self.crank.angle_at(p.states));
        for port in &mut self.ports {
            port.at = p.states;
        }
        // The readers now follow the HSO channels: the next measurement attaches them to the
        // HLOS pin again if it is the source.
        self.hlos_inj.on = false;
        self.lso_last = p.lso;
        self.lso_since = p.states;
        self.lso_high = [0; 8];
        self.lso_mean = std::array::from_fn(|bit| f64::from(p.lso >> bit & 1));
    }

    /// The ignition the controls and the calibration ask for; a change replaces the module and,
    /// with a different cylinder count, the geometry (the fuel side stays the profile's
    /// injectors: a synthetic EDIS-4 or EDIS-6 on a V8 strategy checks spark only).
    fn select_ignition(&mut self, cpu: &mut Cpu) {
        let current = self.cfg.geometry.cylinders();
        let (selector, pipsc, cal_cyl, cal_kind) = self.read_calibration(cpu);
        let kind = self.ctl.ignition.kind().unwrap_or(cal_kind);
        let cylinders = match kind {
            IgnitionKind::Edis(v) => v.cylinders(),
            IgnitionKind::Tfi => cal_cyl,
        };
        self.ign_source = IgnitionSource {
            from_calibration: self.ctl.ignition == IgnitionChoice::Auto,
            selector,
            pipsc,
            pipsc_ignored: pipsc.is_some_and(|n| !matches!(n, 4 | 6 | 8)),
            calibration: Some(cal_kind),
        };
        if kind == self.ignition.kind() && cylinders == current {
            return;
        }
        let p = &mut cpu.bus.periph;
        if cylinders != current {
            if let Some(g) = EngineGeometry::standard(cylinders, self.cfg.geometry.displacement_l) {
                self.cfg.geometry = g;
            }
            self.crank.restart();
            self.cid_next = None;
            p.clear_hsi_schedule(1 << self.cfg.io.pip_hsi | 1 << self.cfg.io.idm_hsi);
        }
        self.ignition = Ignition::new(kind, self.cfg.tfi);
        let (idm_inverted, saw_restart, msd_max_rpm) = (self.profile().ignition.idm_inverted, self.profile().ignition.saw_restart, self.profile().ignition.msd_max_rpm);
        if let Ignition::Edis(e) = &mut self.ignition {
            // The engine's crank wheel (`plant.crank_gap_btdc`), against the stage's expectation.
            e.p.wheel_gap_btdc = self.cfg.crank_gap_btdc;
            // `[plant.ignition] saw_counter`.
            e.p.saw_restart = saw_restart;
            // `[plant.ignition] msd_max_rpm`: the stage's multi-spark limit.
            if let Some(rpm) = msd_max_rpm {
                e.p.msd_max_rpm = rpm;
            }
            // The profile's IDM polarity (`[plant.ignition] idm_inverted`): T4J1 times the low
            // part of each pulse, so its EDIS line rests high and pulses low.
            e.p.idm_inverted = idm_inverted;
        }
        self.ignition.attach(&p.hso_records[self.cfg.io.spark_hso as usize]);
        self.cyl_spark = vec![None; self.cfg.geometry.cylinders() as usize];
        self.coil_spark.clear();
        self.recent_sparks.clear();
        self.firings.clear();
    }

    /// The ignition selector and PIPs per cycle (when the calibration is read; on A9L Hphidres
    /// and PIPsC; no selector byte when the profile has none), the cylinder count the second
    /// gives, and the ignition kind they ask for: EDIS when the selector byte, unsigned, is at
    /// least `edis_from`, or with no selector when the profile's output is the SAW.
    fn read_calibration(&self, cpu: &Cpu) -> (Option<u8>, Option<u8>, u8, IgnitionKind) {
        let ign = &self.profile().ignition;
        let read = self.cfg.ignition_from_calibration;
        // Each scalar in its own bank (EEC-V T1; the plain space on an 8061).
        let at = |s: &crate::ledger::ScalarEntry| cpu.bus.peek_at(s.at().expect("the engine profile's ignition scalars have addresses"));
        let (selector, pipsc) = if read { (ign.selector.as_ref().map(at), Some(at(&ign.pips_per_cycle))) } else { (None, None) };
        let cal_cyl = match pipsc {
            Some(n @ (4 | 6 | 8)) => n,
            Some(_) => 8,
            None => self.cfg.geometry.cylinders(),
        };
        let cal_kind = match EdisVariant::from_cylinders(cal_cyl) {
            Some(v) if read && ign.edis(selector) => IgnitionKind::Edis(v),
            _ => IgnitionKind::Tfi,
        };
        (selector, pipsc, cal_cyl, cal_kind)
    }

    /// The ignition `choice` gives on `cpu`'s calibration now: the forced kind, or under `Auto`
    /// the kind the calibration asks for. The module itself is swapped at the next step.
    pub fn ignition_kind_on(&self, choice: IgnitionChoice, cpu: &Cpu) -> IgnitionKind {
        choice.kind().unwrap_or_else(|| self.read_calibration(cpu).3)
    }

    /// How the ignition was chosen.
    pub fn ignition_source(&self) -> IgnitionSource {
        self.ign_source
    }

    /// The id of the profile's ignition selector scalar (A9L: `hphidres`), if it has one.
    pub fn ignition_selector_id(&self) -> Option<&str> {
        self.profile().ignition.selector.as_ref().map(|s| s.id.as_str())
    }

    /// The ignition `choice` gives: the forced kind, or under `Auto` the calibration's as read at
    /// the latest step (the module fitted now, before the first step). The module itself is
    /// swapped at the next step, so this is what a fault switch set now will act on.
    pub fn ignition_kind_for(&self, choice: IgnitionChoice) -> IgnitionKind {
        choice.kind().or(self.ign_source.calibration).unwrap_or(self.ignition.kind())
    }

    fn step(&mut self, cpu: &mut Cpu, now: u64) {
        let sps = self.sps;
        self.select_ignition(cpu);
        let dt = STEP_STATES as f64 / sps;
        self.next_step = now + STEP_STATES;
        self.measure(cpu, now, dt);
        self.read_gearbox(cpu);
        self.run_purge(cpu, dt);
        self.run_mode(dt);
        self.step_state = now;
        self.schedule_crank(cpu, now, now + STEP_STATES);
        self.auxiliaries(cpu, dt);
        self.physics(dt);
        self.drive_inputs(cpu);
    }

    /// The mode's part of a step: the key cranks a stopped engine, the mode time advances, a
    /// crank that combustion has taken past the starter catches, and a running engine on the dyno
    /// follows its target.
    fn run_mode(&mut self, dt: f64) {
        // The key held in Start cranks a stopped engine, whatever stopped it (a stall, or a host
        // setting Off): the starter is turning, so the plant is cranking (build plan D19).
        if self.ctl.supply.key.starter() && self.state.mode == EngineMode::Off {
            self.enter(EngineMode::Crank, Cause::Key);
        }
        // An entry to Crank zeroed the mode time, so a crank set before this step counts `dt`.
        self.state.mode_s += dt;
        if self.state.mode == EngineMode::Crank {
            // The catch (fte1-cold-start-v4r.md section 5.4): combustion has taken the engine past
            // the starter's free speed, so the engine overruns it. (Without combustion the
            // starter alone cannot get there.)
            let overrun = self.cfg.starter.is_some_and(|st| self.state.rpm > st.free_rpm);
            if self.ctl.auto_start && self.combustion_nm > 0.0 && overrun {
                self.enter(EngineMode::Run, Cause::Caught);
            }
        }
        let s = &mut self.state;
        if s.mode != EngineMode::Crank && self.ctl.hold_rpm {
            // Dyno: RPM follows the target at about 3,000 RPM/s; Off spins down the same way.
            let target = if s.mode == EngineMode::Run { self.ctl.rpm.clamp(0.0, self.cfg.max_rpm) } else { 0.0 };
            let rate = 3_000.0 * dt;
            s.rpm += (target - s.rpm).clamp(-rate, rate);
            if s.rpm < 1.0 {
                s.rpm = 0.0;
            }
        }
        // Otherwise (cranking too) `physics` integrates the torque balance.
    }

    /// The ignition's PIP edges and firings for the window to `end`. Each edge is scheduled
    /// exactly once; if RPM changes before one is due, the time left to it is rescaled, so the
    /// crank angle stays continuous.
    fn schedule_crank(&mut self, cpu: &mut Cpu, now: u64, end: u64) {
        let shape = self.ignition.shape(self.ctl.signature_pip);
        let g = &self.cfg.geometry;
        let cid_hsi = self.profile().cid_hsi;
        self.ign_out.edges.clear();
        self.ign_out.sparks.clear();
        self.cid_buf.clear();
        match self.crank.begin(now, end, self.state.rpm, g, &shape, self.sps) {
            Some(w) => {
                self.ignition.schedule(&mut self.crank, &w, g, &shape, self.ctl.faults, &mut self.ign_out);
                if cid_hsi.is_some() && !self.ctl.faults.cam_open {
                    cid_edges(&mut self.cid_next, &w, self.cfg.cid_rise_deg, &mut self.cid_buf);
                } else {
                    // An open cam forgets its phase: the signal starts again at the next edge.
                    self.cid_next = None;
                }
            }
            None => self.ignition.idle(now, end, &mut self.ign_out, self.sps),
        }
        self.apply_ignition(cpu);
        if let Some(pin) = cid_hsi {
            // An open cam sensor rests low.
            if self.ctl.faults.cam_open && cpu.bus.periph.hsi_pins() >> pin & 1 == 1 {
                cpu.bus.periph.schedule_hsi_edge(now, pin, false);
            }
            for &(at, level) in &self.cid_buf {
                cpu.bus.periph.schedule_hsi_edge(at, pin, level);
            }
        }
    }

    /// Puts the ignition's output into the machine (PIP and IDM edges) and the engine (firings).
    /// The camshaft signal is scheduled beside it ([`cid_edges`]).
    fn apply_ignition(&mut self, cpu: &mut Cpu) {
        // In HLOS the DUCE's injector pulse follows the PIP's rising edges (the same wire).
        if let Some(width) = cpu.bus.duce().filter(|d| d.hlos_active()).map(|d| d.hlos_inj_states()) {
            for &(at, line, level) in &self.ign_out.edges {
                if line == Line::Pip && level {
                    self.hlos_inj.trigger(at, width);
                }
            }
        }
        let p = &mut cpu.bus.periph;
        for &(at, line, level) in &self.ign_out.edges {
            let pin = match line {
                Line::Pip => self.cfg.io.pip_hsi,
                Line::Idm => self.cfg.io.idm_hsi,
            };
            p.schedule_hsi_edge(at, pin, level);
        }
        // What each firing burns, for the sound: the charge waiting in its cylinder (port p feeds
        // cylinder p + 1, as [`charge_deg`] takes them), scored as the torque model scores it.
        let (rpm_now, map_now) = (self.state.rpm, self.state.map_ratio);
        let load_now = if rpm_now > 0.0 { self.state.cyl_air_kgh / 3.6 / (rpm_now / 120.0) / (crate::cycle::TorqueMap::RHO_STD * self.cfg.geometry.displacement_l) } else { 0.0 };
        let tmap = self.cfg.torque_map.clone();
        let burn_k = self.cfg.cold_burn.map_or(1.0, |c| c.k(self.state.ect_c, self.state.intake_c));
        let mbt = tmap.as_deref().map_or_else(|| mbt_deg(self.is_charged(), map_now), |m| m.mbt(rpm_now, load_now, burn_k));
        let spark_eff = |a: f64| match tmap.as_deref() {
            Some(m) => {
                let best = m.torque_per_gram(rpm_now, load_now, mbt, burn_k);
                if best > 0.0 { (m.torque_per_gram(rpm_now, load_now, a, burn_k) / best).clamp(0.0, 1.0) } else { 0.0 }
            }
            None => spark_efficiency(a, mbt),
        };
        let lit = fires(self.state.mode, &self.ctl);
        let rho = self.cfg.baro_kpa * 1000.0 / (crate::cycle::R_GAS * (self.state.intake_c + 273.15));
        let swept_g = rho * self.cfg.geometry.displacement_l / self.cfg.geometry.cylinders().max(1) as f64;
        let lhv = crate::cycle::FuelProps::gasoline().lhv;
        let full_charge_j = swept_g / self.cfg.stoich * 1e-3 * lhv;
        for s in &self.ign_out.sparks {
            let port = self.ports.get(s.cyl as usize - 1);
            let (air, vapour) = port.map_or((0.0, 0.0), |p| (p.charge_air, p.charge_vapour));
            let fill = if swept_g > 0.0 { air / swept_g } else { 0.0 };
            let burn = if lit && vapour > 0.0 && air > 0.0 { mixture_efficiency(air / (vapour * self.cfg.stoich)) * spark_eff(s.adv_deg) } else { 0.0 };
            let bank = self.cfg.geometry.bank(s.cyl) as u8;
            let afterfire_j = self.cfg.exhaust.map_or(0.0, |x| {
                // What the charge leaves in the pipe: the cycle's flame inside the closed-cycle
                // limits (λ 0.5-1.6, `cycle`'s misfire test) burns the share the torque map's
                // sweep has burned at EVO; anything else leaves whole.
                let lambda = if vapour > 0.0 { air / (vapour * self.cfg.stoich) } else { f64::INFINITY };
                let flame = lit && air > 0.0 && (0.5..=1.6).contains(&lambda);
                let xb = if flame { tmap.as_deref().map_or(1.0, |m| m.burned_at_evo(rpm_now, load_now, s.adv_deg, burn_k)).clamp(0.0, 1.0) } else { 0.0 };
                let burned = xb * vapour.min(air / self.cfg.stoich);
                let slug = ExhaustSlug { fuel_g: vapour - burned, air_g: (air - burned * self.cfg.stoich).max(0.0), gas_mol: (air + burned) * 1e-3 / crate::defs::ExhaustDef::AIR_MOLAR_KG + (vapour - burned) * 1e-3 / x.fuel_molar_kg };
                let pulse_k = if flame { tmap.as_deref().map_or(0.0, |m| m.exhaust_k(rpm_now, load_now, s.adv_deg, burn_k)) } else { 0.0 };
                let slot = &mut self.exhaust_slugs[(bank as usize).min(1)];
                let waiting = slot.take();
                // A hot blowdown lights the slug waiting ahead of it if that is flammable; else
                // the slug is pushed on down the pipe, merged with this charge if it too left
                // unburned.
                let lit_j = match waiting {
                    Some(w) if pulse_k >= x.ignition_k && x.flammable(w.fuel_g, w.air_g, w.gas_mol) => w.fuel_g.min(w.air_g / self.cfg.stoich) * 1e-3 * lhv,
                    Some(w) if !flame => {
                        *slot = Some(ExhaustSlug { fuel_g: w.fuel_g + slug.fuel_g, air_g: w.air_g + slug.air_g, gas_mol: w.gas_mol + slug.gas_mol });
                        0.0
                    }
                    _ => 0.0,
                };
                if slot.is_none() && x.flammable(slug.fuel_g, slug.air_g, slug.gas_mol) {
                    *slot = Some(slug);
                }
                lit_j
            });
            if afterfire_j > 0.0 {
                self.out.afterfires += 1;
                self.out.afterfire_j += afterfire_j;
            }
            let afterfire = if full_charge_j > 0.0 { afterfire_j / full_charge_j } else { 0.0 };
            if self.firings.len() == FIRING_LOG {
                self.firings.pop_front();
            }
            self.firings.push_back(Firing { state: s.state, cylinder: s.cyl, bank, advance_deg: s.adv_deg, rpm: self.state.rpm, fill, burn, afterfire });
            self.out.sparks += 1;
            self.out.spark_adv = Some(s.adv_deg);
            self.out.spark_landed = landed_advance(&self.crank, &self.cfg.geometry, s.state, s.cyl);
            if let Some(slot) = self.cyl_spark.get_mut(s.cyl as usize - 1) {
                *slot = Some((s.state, s.adv_deg));
            }
            let coil = s.coil as usize;
            if self.coil_spark.len() <= coil {
                self.coil_spark.resize(coil + 1, None);
            }
            self.coil_spark[coil] = Some(s.state);
            if self.recent_sparks.len() == RECENT_SPARKS {
                self.recent_sparks.pop_front();
            }
            self.recent_sparks.push_back((s.state, s.adv_deg));
        }
    }

    /// The EGR valve position input's counts: closed, rising with the EGR vacuum duty once the
    /// valve cracks open (INFERENCE: research engine-sim-a9l.md §8.3; KOER wants a rise of more
    /// than 80 counts as the duty ramps).
    pub fn evp_counts(&self) -> u16 {
        (96.0 + 400.0 * (self.out.evr_duty - 0.12).max(0.0)).round().min(900.0) as u16
    }

    /// What the ignition is doing.
    pub fn ignition_status(&self) -> IgnitionStatus {
        self.ignition.status(self.sps)
    }

    /// Spark advance, injector pulses, IDM and output duty cycles since the last step.
    fn measure(&mut self, cpu: &mut Cpu, now: u64, dt: f64) {
        let sps = self.sps;
        // Spark: the module's spark output, through the ignition module.
        self.ign_out.edges.clear();
        self.ign_out.sparks.clear();
        let ch = self.cfg.io.spark_hso as usize;
        let p = &cpu.bus.periph;
        let so = SparkOut { record: &p.hso_records[ch], edges: &p.hso_edges[ch] };
        let m = Moment { now, rpm: self.state.rpm, faults: self.ctl.faults, sps };
        self.ignition.measure(so, &self.crank, &self.cfg.geometry, m, &mut self.ign_out);
        self.apply_ignition(cpu);
        // Injectors: fuel by opening, into the cylinders' ports (fte1-cold-start-v4r.md section
        // 5.2). Each injector's pin is read edge by edge ([`InjectorReader`]): its openings (high
        // segments merged across gaps shorter than a quarter of the dead time, where the needle
        // does not close) deliver their two-slope fuel less one dead time as they flow, into the
        // port of every cylinder the signal feeds (`[plant] injector_cylinders`, one without it).
        // Each cylinder takes all its port holds as its charge at its intake event
        // ([`charge_deg`]), by crank angle. Fuel per engine cycle on a bank is its cylinders'
        // latest charges. So a pulse on every PIP while cranking, a top-up, bank fire, overlapping
        // pulses and an injector held open are one rule, and every gram injected reaches one
        // charge. Fuel counts while the crank turns: what the injectors deliver with the engine
        // stopped, and what is left in the ports when it stops, is not tracked (as before the
        // ports). Each injector feeds its bank on the fuel side (`IoMap::inj_bank`), whatever
        // ignition geometry is fitted.
        // HLOS (V4e): every injector follows the DUCE's HLOS pin instead of its own channel. On a
        // change of source the counters are attached to the new one, so pulses of the other are
        // not charged as fuel.
        let hlos = cpu.bus.duce().is_some_and(|d| d.hlos_active());
        let (dead, isc_pin, evr_pin, boost_pin, am_pair) = {
            let prof = self.profile();
            let isc_pin = match prof.isc_hlos {
                Some(p) if hlos => p,
                _ => prof.isc,
            };
            (prof.injector_dead_time(self.state.vbat), isc_pin, prof.evr, prof.boost_solenoid, (prof.am1, prof.am2))
        };
        let p = &mut cpu.bus.periph;
        self.hlos_inj.advance(now);
        if hlos != self.hlos_inj.on {
            self.hlos_inj.on = hlos;
            for (cyl, &ch) in self.cfg.io.inj_hso.iter().enumerate() {
                let (r, ring) = if hlos { (&self.hlos_inj.record, &self.hlos_inj.ring) } else { (&p.hso_records[ch as usize], &p.hso_edges[ch as usize]) };
                if hlos {
                    self.hlos_inj.seen[cyl] = (r.clears, r.high_states);
                } else {
                    self.seen_clears[ch as usize] = r.clears;
                    self.seen_high[ch as usize] = r.high_states;
                }
                self.inj_readers[cyl] = InjectorReader::at(ring);
            }
        }
        // A copy of the HLOS pin while it is the source (none otherwise: the ring is 512 bytes).
        let hlos_pin = if hlos { Some((self.hlos_inj.record, self.hlos_inj.ring, self.hlos_inj.high)) } else { None };
        let close = (dead / 4.0 * sps).max(0.0) as u64;
        let cycle = if self.state.rpm > 0.0 { 120.0 / self.state.rpm * sps } else { f64::MAX };
        let mut open = 0;
        // Injector duty: one engine cycle at speed (at most 1 s, a slow crank), 0.1 s stopped.
        let duty_window = if self.state.rpm > 0.0 { cycle.min(sps) } else { 0.1 * sps }.max(1.0) as u64;
        let mut inj_duty: f64 = 0.0;
        let cfg = &self.cfg;
        let grams = |t: f64| cfg.injector_grams(t);
        let turning = self.crank.turning();
        for (cyl, &ch) in cfg.io.inj_hso.iter().enumerate() {
            let ch = ch as usize;
            // The injector's source: its HSO channel, or the HLOS pin in HLOS.
            let (r, ring) = match &hlos_pin {
                Some((r, ring, _)) => (*r, ring),
                None => (p.hso_records[ch], &p.hso_edges[ch]),
            };
            let (seen_clears, seen_high) = if hlos { self.hlos_inj.seen[cyl] } else { (self.seen_clears[ch], self.seen_high[ch]) };
            let pulses = r.clears - seen_clears;
            let high = r.high_states - seen_high;
            if pulses != 0 {
                self.out.inj_pulses += pulses;
                self.out.inj_pw_ms[cyl] = r.last_clear.saturating_sub(r.last_set) as f64 / sps * 1e3;
                // Where the pulse ended against the intake of each cylinder this injector feeds.
                if turning {
                    let closed_at = self.crank.angle_at(r.last_clear);
                    self.out.inj_close_deg.resize(self.ports.len(), 0.0);
                    for (k, _) in self.ports.iter().enumerate().filter(|(_, port)| port.signal == cyl) {
                        self.out.inj_close_deg[k] = (charge_deg(&cfg.geometry, k) - closed_at).rem_euclid(720.0);
                    }
                }
            }
            if hlos {
                self.hlos_inj.seen[cyl] = (r.clears, r.high_states);
            } else {
                self.seen_clears[ch] = r.clears;
                self.seen_high[ch] = r.high_states;
            }
            open += high;
            let (pin_high, _) = ring.high_between(now.saturating_sub(duty_window), now);
            inj_duty = inj_duty.max((pin_high as f64 / duty_window as f64).min(1.0));
            // Edges overwritten before they were read (not expected at 1 ms steps): the step's
            // pulses from the record's totals, its high states shared evenly, and the reader
            // starts again from the ring.
            if self.inj_readers[cyl].lost(ring) {
                self.pulse_overruns += 1;
                let g = if pulses > 0 { pulses as f64 * grams((high as f64 / pulses as f64 / sps - dead).max(0.0)) } else { 0.0 };
                for port in self.ports.iter_mut().filter(|port| port.signal == cyl) {
                    port.fuel += g;
                }
                self.inj_readers[cyl] = InjectorReader::at(ring);
            }
        }
        // The intake events since the ports were last brought up, in time order, each at the
        // state its crank angle was reached (the angle runs linearly over the step).
        let (from, theta_from) = self.port_mark;
        let theta = self.crank.angle_at(now);
        self.port_mark = (now, theta);
        self.port_events.clear();
        if turning && theta > theta_from && now > from {
            let span = (now - from) as f64 / (theta - theta_from);
            for k in 0..self.ports.len() {
                let phase = charge_deg(&cfg.geometry, k);
                let mut x = phase + 720.0 * (((theta_from - phase) / 720.0).floor() + 1.0);
                while x <= theta {
                    self.port_events.push(((from as f64 + (x - theta_from) * span).round().min(now as f64) as u64, k));
                    x += 720.0;
                }
            }
            self.port_events.sort_by_key(|&(t, _)| t);
        }
        // The film's values for this step, at the coolant (the pulse-mass saturation's too: Ma's
        // gamma runs against the coolant, his ECT).
        let film = match &cfg.fuel_film {
            Some(f) => {
                let (v, tau, u) = f.at(self.state.ect_c, self.state.rpm);
                FilmNow { v, tau, u, saturation: f.saturation_at(self.state.ect_c), on_charge: f.saturation_on_charge() }
            }
            // No film: every gram is the next charge's, and a film left from before (the curves
            // removed while running) goes at once.
            None => FilmNow { v: 1.0, tau: 1e-3, u: 0.0, saturation: None, on_charge: false },
        };
        // The air each cylinder draws at its intake: the engine's air per cycle shared over the
        // fuelled cylinders, as the latest physics step left it.
        let air_per_draw = if self.state.rpm > 0.0 && !self.ports.is_empty() { self.state.cyl_air_kgh / 3.6 * 120.0 / self.state.rpm / self.ports.len() as f64 } else { 0.0 };
        let readers = &mut self.inj_readers;
        let ports = &mut self.ports;
        let mut bring = |s: usize, t: u64, ports: &mut Vec<Port>| {
            let ring = match &hlos_pin {
                Some((_, ring, _)) => ring,
                None => &p.hso_edges[cfg.io.inj_hso[s] as usize],
            };
            let g = readers[s].deliver(ring, t, close, sps, dead, &grams);
            for port in ports.iter_mut().filter(|port| port.signal == s) {
                port.flow(t, sps, film, turning);
                port.receive(g, film);
            }
        };
        for &(t, k) in &self.port_events {
            bring(ports[k].signal, t, ports);
            ports[k].draw(air_per_draw, film);
        }
        for s in 0..cfg.io.inj_hso.len() {
            bring(s, now, ports);
        }
        // A stopped crank draws nothing: the fuel and film stay in the ports (a key-on prime
        // waits for the first intake), the charges and the fuelled cylinders start again.
        if !turning {
            ports.iter_mut().for_each(|port| (port.charge, port.charge_vapour, port.charge_air, port.fuelled) = (0.0, 0.0, 0.0, false));
        }
        let banks = cfg.io.fuel_banks();
        self.fuel_step = PerBank::new(banks);
        self.vapour_step = PerBank::new(banks);
        self.air_step = PerBank::new(banks);
        let mut burn = 0.0;
        for port in ports.iter() {
            self.fuel_step[port.bank] += port.charge; // per engine cycle
            self.vapour_step[port.bank] += port.charge_vapour;
            if port.fuelled {
                self.air_step[port.bank] += port.charge_air;
                if port.charge_vapour > 0.0 && port.charge_air > 0.0 {
                    burn += mixture_efficiency(port.charge_air / (port.charge_vapour * cfg.stoich));
                }
            }
        }
        self.charge_burn = if ports.is_empty() { 0.0 } else { burn / ports.len() as f64 };
        self.out.inj_open_states = open;
        self.out.inj_duty = inj_duty;
        let (lso, bidi) = (p.lso, p.bidir_out);
        // LSO duty cycles over the step, then smoothed (tau 0.1 s).
        self.lso_account(now, lso);
        // Each LSO bit's share of the step, for the loads that follow its mean (a relay).
        for (mean, &high) in self.lso_mean.iter_mut().zip(&self.lso_high) {
            *mean = (high as f64 / STEP_STATES as f64).min(1.0);
        }
        let k = (dt / 0.1).min(1.0);
        let duty = |bit: u8, high: &mut [u64; 8]| {
            let d = high[bit as usize] as f64 / STEP_STATES as f64;
            high[bit as usize] = 0;
            d.min(1.0)
        };
        // ISC on an LSO bit: its high time in the step. On an HSO channel (D11): the duty over
        // the whole cycles of the last 50 ms from the channel's edges (the record only grows at a
        // pulse's end, a whole 6.25 ms pulse at 160 Hz), or the pin's level when no cycle lies in
        // the window (0 % or 100 %). On a DUCE channel: its registers' duty (the DUCE runs the
        // waveform itself, so the commanded duty is the output's).
        // In HLOS the DUCE drives the valve itself where the strategy names that output.
        let isc = match isc_pin {
            Pin::Lso(b) => duty(b, &mut self.lso_high),
            Pin::Hso(ch) => p.hso_edges.get(ch as usize).map_or(0.0, |ring| {
                ring.rate(now, isc_hso_window(sps)).map_or(f64::from(p.hso_pins >> ch & 1), |(_, d)| d.min(1.0))
            }),
            Pin::Dco(n) => Pin::duce_duty(&cpu.bus, n),
            // A device channel (RUTH's idle-air valve): the duty the module last wrote it.
            Pin::Dev { addr, ch } => Pin::device_duty(&cpu.bus, addr, ch),
            _ => 0.0,
        };
        let evr = match evr_pin {
            Some(Pin::Lso(b)) => duty(b, &mut self.lso_high),
            Some(Pin::Dco(n)) => Pin::duce_duty(&cpu.bus, n),
            _ => 0.0,
        };
        // D5: the boost solenoid's share of the step, exactly: an LSO bit's high time (read here,
        // beside ISC and EVR, before the totals clear), an HSO channel's high time in the step
        // from its edges, a DUCE channel's duty.
        // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
        self.out.boost_duty = boost_pin.map(|pin| match pin {
            Pin::Lso(b) => (self.lso_high[b as usize] as f64 / STEP_STATES as f64).min(1.0),
            Pin::Hso(ch) => cpu.bus.periph.hso_edges.get(ch as usize).map_or(0.0, |ring| ring.high_between(now.saturating_sub(STEP_STATES), now).0 as f64 / STEP_STATES as f64),
            Pin::Dco(n) => Pin::duce_duty(&cpu.bus, n),
            _ => 0.0,
        });
        self.lso_high = [0; 8];
        self.out.isc_duty += (isc - self.out.isc_duty) * k;
        self.out.evr_duty += (evr - self.out.evr_duty) * k;
        // Thermactor air: both AM pins on, wherever the profile puts them; none without the pair.
        self.am_on = match am_pair {
            (Some(a), Some(b)) => a.output_on(lso, bidi, &cpu.bus) && b.output_on(lso, bidi, &cpu.bus),
            _ => false,
        };
    }

    /// Adds the time since the last LSO change to the high-time totals of the bits that were set.
    fn lso_account(&mut self, now: u64, lso: u8) {
        let span = now.saturating_sub(self.lso_since);
        for bit in 0..8 {
            if self.lso_last >> bit & 1 == 1 {
                self.lso_high[bit] += span;
            }
        }
        self.lso_last = lso;
        self.lso_since = now;
    }

    /// The engine's and the car's auxiliaries the module switches: the intake's runners, moving
    /// over their travel time after the module's runner output; the A/C compressor's clutch and
    /// the refrigerant's high side, which a pressure switch reads; the driver's steering.
    fn auxiliaries(&mut self, cpu: &Cpu, dt: f64) {
        // A relay or valve on an LSO bit follows the bit's mean over the step: its armature
        // cannot follow a pulse of a few microseconds (INFERENCE: a relay's pull-in and drop-out
        // take milliseconds). A strategy may strobe its watchdog on a load's own bit (evidence:
        // 1GAA's LSO 6, its A/C cut-out, low for 2.6 us every 2 ms by `xorb R2,0x40` pairs at
        // 0x4385/0x438D and 0x4C1A/0x4C22, run boa-definition/runs/ac/wac_watchdog): the load
        // reads the commanded level and not the strobe.
        let lso_mean = self.lso_mean;
        let on = |pin: Pin| match pin {
            Pin::Lso(b) => lso_mean[b as usize] >= 0.5,
            _ => match pin.reading(&cpu.bus) {
                crate::ledger::PinReading::Level(l) => l,
                crate::ledger::PinReading::Duty(d) => d >= 0.5,
                crate::ledger::PinReading::Counts(c) => c >= 128,
                crate::ledger::PinReading::Hz(_) => false,
            },
        };
        // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
        let inp = &self.cfg.ledger.engine().inputs;
        let powered = self.ctl.supply.key.ignition();
        let s = &mut self.state;
        // Runners: toward the output's state at 1 / travel a second; at rest with the key off.
        // A vacuum actuator goes where the vacuum its solenoid passes puts it (`runner_vacuum`),
        // whether or not the module drives the solenoid.
        if let Some(r) = &self.cfg.runner {
            let energised = powered && inp.runner.is_some_and(|row| on(row.output));
            let want = match &r.vacuum {
                Some(v) => {
                    let manifold_vac = ((1.0 - s.map_ratio) * self.cfg.baro_kpa * 1e3).max(0.0);
                    runner_vacuum(v, &self.ctl.faults, energised, manifold_vac, s);
                    Some(v.position_at(s.runner_chamber_vac_pa))
                }
                None => inp.runner.is_some().then_some(if energised { 1.0 } else { 0.0 }),
            };
            if let Some(want) = want {
                let step = dt / r.travel_s;
                s.runner_position = if want > s.runner_position { (s.runner_position + step).min(want) } else { (s.runner_position - step).max(want) };
            }
        }
        // The compressor turns with the engine while its clutch is engaged: by the module's
        // clutch output, or by the driver's request through the module's cut-out relay.
        let running = s.mode == EngineMode::Run && s.rpm > 0.0;
        let engaged = match (inp.ac_clutch, inp.ac_cutout) {
            (Some((pin, level)), _) => on(pin) == level,
            (None, Some((pin, cut))) => self.ctl.ac && on(pin) != cut,
            (None, None) => false,
        };
        s.ac_clutch = powered && running && engaged;
        s.fan_on = powered && inp.fans.iter().any(|&(pin, level)| on(pin) == level);
        if let Some(ac) = self.cfg.vehicle.as_ref().and_then(|v| v.ac) {
            let air = s.fan_on || s.mph / 2.23694 >= ac.air_speed_ms;
            let settled = ac.settled_pa(self.ctl.ambient_c, s.ac_clutch, air);
            if s.ac_head_pa <= 0.0 {
                s.ac_head_pa = ac.settled_pa(self.ctl.ambient_c, false, false);
            }
            s.ac_head_pa += (settled - s.ac_head_pa) * (dt / ac.response_s).min(1.0);
            if s.ac_head_pa >= ac.switch_close_pa {
                s.ac_high_pressure = true;
            } else if s.ac_head_pa <= ac.switch_open_pa {
                s.ac_high_pressure = false;
            }
        }
    }

    fn physics(&mut self, dt: f64) {
        let sps = self.sps;
        // The idle-air valve's opening: its flow at the duty, as a share of full open (the
        // profile's `[plant] isc_flow`; in proportion to the duty without it).
        let valve = self.profile().isc_flow_share(self.out.isc_duty);
        let charged = self.is_charged();
        // The intake manifold's volume, which the flow sweeps out ([`EngineState::intake_c`]):
        // the `[induction]`'s, else the swept volume (INFERENCE, a manifold of about the engine's
        // size).
        let manifold_m3 = match &self.charged {
            Some(ChargedParts::Pass(p)) => p.v_im,
            _ => self.cfg.geometry.displacement_l * 1e-3,
        };
        let cfg = &self.cfg;
        let ctl = &self.ctl;
        let s = &mut self.state;
        let running = s.rpm > 0.0;

        // Air: the control volumes of the engine file's `[induction]` or `[boost]`; the
        // PLACEHOLDER divider for a file with neither.
        let vented = self.out.boost_duty.is_some_and(|d| d > 0.5);
        match (&self.charged, &mut s.induction) {
            (Some(ChargedParts::Pass(parts)), InductionState::Charged(c)) => {
                // The cylinders draw the manifold's air, not the ACT sensor's lagging reading.
                let a = AirOut { map_ratio: &mut s.map_ratio, cyl_air_kgh: &mut s.cyl_air_kgh, airflow_kgh: &mut s.airflow_kgh, act_c: s.intake_c, rpm: s.rpm, runner: s.runner_position };
                breathe_charged(cfg, ctl.throttle, valve, parts, c, a, dt, running)
            }
            (Some(ChargedParts::Roots { parts, belt_efficiency }), InductionState::Roots(st)) => {
                let air = (soaked_air_c(ctl.ambient_c, s.ect_c, s.cyl_air_kgh, running), ctl.ambient_c);
                let a = AirOut { map_ratio: &mut s.map_ratio, cyl_air_kgh: &mut s.cyl_air_kgh, airflow_kgh: &mut s.airflow_kgh, act_c: s.act_c, rpm: s.rpm, runner: s.runner_position };
                self.out.boost = Some(breathe_roots(cfg, ctl.throttle, valve, parts, *belt_efficiency, st, vented, air, a, dt, running));
            }
            (Some(ChargedParts::Turbo { parts, .. }), InductionState::Turbo(st)) => {
                // D5: the solenoid's share of this step (or the plant's own override, a test
                // hook). The exhaust takes the fuel the injectors delivered over the last step's
                // air (stoichiometric before any air has flowed), and burns it up to
                // stoichiometry: a fuel cut cools the turbine's gas.
                let duty = self.boost_duty_override.or(self.out.boost_duty).unwrap_or(0.0);
                let air_gps = s.cyl_air_kgh / 3.6;
                // Bounded at λ 0.5 (the plant's rich limit): prime pulses over a cranking trickle
                // of air would otherwise swell the exhaust's mass.
                let fuel_air = if air_gps > 1e-6 { (s.fuel_gps / air_gps).clamp(0.0, 2.0 / cfg.stoich) } else { 1.0 / cfg.stoich };
                // Only a firing engine burns its fuel (the key off, or a crank that does not fire:
                // none).
                let firing = fires(s.mode, ctl);
                let burn = if firing { (fuel_air * cfg.stoich).min(1.0) } else { 0.0 };
                let drive = crate::induction::TurboDrive { duty, fuel_air, burn, wastegate_shut: ctl.faults.wastegate_shut };
                let air = (soaked_air_c(ctl.ambient_c, s.ect_c, s.cyl_air_kgh, running), ctl.ambient_c);
                let a = AirOut { map_ratio: &mut s.map_ratio, cyl_air_kgh: &mut s.cyl_air_kgh, airflow_kgh: &mut s.airflow_kgh, act_c: s.act_c, rpm: s.rpm, runner: s.runner_position };
                self.out.boost = Some(breathe_turbo(cfg, ctl.throttle, valve, parts, st, &drive, air, a, dt, running));
            }
            _ => breathe_natural(cfg, ctl.throttle, valve, s, dt, running),
        }

        // Fuel and mixture per bank: grams per engine cycle (720°) times cycles per second.
        let cycle_s = if running { 120.0 / s.rpm } else { 0.2 };
        let banks = cfg.io.fuel_banks();
        if self.fuel_bank_gps.len() != banks {
            self.fuel_bank_gps = PerBank::new(banks);
            s.lambda = PerBank::new(banks);
            s.lambda_exh = PerBank::new(banks);
            s.ego_v = PerBank::new(banks);
            s.lambda_post = PerBank::new(banks);
            s.ego_post_v = PerBank::new(banks);
        }
        // `fuel_bank_gps` is what burns (the vapour in the charges, [`Port`]); `fuel_gps` what was
        // injected for them. The mixture is the charges' own: the air and the burning fuel of the
        // latest charges of the cylinders that have drawn fuel, each taken at its intake (so a
        // bank's first charges are read against their own air, and a step in the air is seen as
        // the cylinders draw it, with the fuel injected for them).
        let mut injected = 0.0;
        for b in 0..banks {
            self.fuel_bank_gps[b] = if running { self.vapour_step.bank_or_last(b) / cycle_s } else { 0.0 };
            injected += if running { self.fuel_step.bank_or_last(b) / cycle_s } else { 0.0 };
        }
        s.fuel_gps = injected;
        for b in 0..banks {
            let (air, vapour) = (self.air_step.bank_or_last(b), self.vapour_step.bank_or_last(b));
            s.lambda[b] = if running && air > 0.0 && self.fuel_bank_gps[b] > 1e-4 { (air / (vapour * cfg.stoich)).min(4.0) } else { 0.0 };
        }
        // Exhaust: the mixture reaches the sensors after the exhaust stroke and the pipe
        // (INFERENCE: 40 ms plus one engine cycle). Thermactor air added upstream (AM1 and AM2
        // both on, research §8.2) leans what the sensors see.
        self.exh_head = (self.exh_head + 1) % EXH_RING;
        self.exh_ring[self.exh_head] = s.lambda;
        let delay = ((0.04 + cycle_s) / dt).round().min((EXH_RING - 1) as f64) as usize;
        let seen = self.exh_ring[(self.exh_head + EXH_RING - delay) % EXH_RING];
        // AM1 and AM2 as sampled in `measure`.
        let upstream_air = self.am_on;
        for b in 0..banks {
            let l = seen.bank_or_last(b);
            s.lambda_exh[b] = if l > 0.0 && upstream_air { l * (1.0 + cfg.air_injection) } else { l };
        }
        // Heated EGO sensors: switch once hot; about 0.85 V rich, 0.05 V lean, 0.45 V at λ = 1.
        // Cold, or with no exhaust flow, they sit near 0.3 V.
        s.ego_hot_s = if running { s.ego_hot_s + dt } else { (s.ego_hot_s - dt).max(0.0) };
        let hot = s.ego_hot_s >= cfg.ego_warmup_s;
        for b in 0..banks {
            let l = s.lambda_exh[b];
            let target = if hot && running && l > 0.0 { 0.45 + 0.4 * ((1.0 - l) * 40.0).tanh() } else { 0.3 };
            s.ego_v[b] += (target - s.ego_v[b]) * (dt / 0.06).min(1.0);
        }
        // Downstream sensors (V4g): the catalyst stores oxygen, so what leaves it follows the
        // upstream mixture slowly (a first-order lag, `ego_post_tau_s`, INFERENCE); the same
        // sensor law on that. The limit cycle upstream shrinks to a small swing about λ = 1.
        // Gate: CONSUMERS[engine] "EngineSim::for_ledger".
        if let Some(tau) = cfg.ledger.engine().inputs.ego_post_tau_s {
            for b in 0..banks {
                // With no exhaust (stopped) there is no reading, as upstream.
                let l = s.lambda_exh[b];
                if l > 0.0 {
                    let post = if s.lambda_post[b] > 0.0 { s.lambda_post[b] } else { l };
                    s.lambda_post[b] = post + (l - post) * (dt / tau).min(1.0);
                } else {
                    s.lambda_post[b] = 0.0;
                }
                let lp = s.lambda_post[b];
                let target = if hot && running && lp > 0.0 { 0.45 + 0.4 * ((1.0 - lp) * 40.0).tanh() } else { 0.3 };
                s.ego_post_v[b] += (target - s.ego_post_v[b]) * (dt / 0.06).min(1.0);
            }
        }

        // Torque and motion (not on the dyno). Each cylinder burns its own latest charge; the
        // cylinders that have not yet drawn fuel, or whose fuel is cut, give nothing.
        let now = self.step_state;
        let air_g_cycle = s.cyl_air_kgh / 3.6 * 120.0 / s.rpm.max(50.0);
        // Spark: the engine's torque map where its file gives one (the closed-cycle model's best
        // spark and torque per gram at this speed and manifold pressure, and the share of that a
        // firing at any advance gives: [`crate::cycle::TorqueMap`]); else the stand-ins, MBT
        // about 25° at full load and 40° at high vacuum with the efficiency falling off either
        // side. Each firing counts at its own advance: the efficiency is the mean over the latest
        // firings (a quarter of the cylinders, at least one), times the share of cylinders that
        // fired in the last one and a half engine cycles (an open coil or a missed spark loses its
        // cylinders). Nothing burns once no cylinder has fired for 0.1 s or one and a half
        // cylinder events, whichever is longer. With every cylinder firing at one advance this is
        // the mean-value figure for that advance.
        // D11: above 1 bar the charged engines' MBT falls 3° per bar (INFERENCE stopgap until
        // EP4); a naturally aspirated engine keeps the legacy line.
        // The map keys on load: the air the cylinders trap as a share of a cylinder of standard
        // air ([`crate::cycle::TorqueMap`]).
        let (rpm_now, map_now) = (s.rpm, s.map_ratio);
        let load_now = if s.rpm > 0.0 { s.cyl_air_kgh / 3.6 / (s.rpm / 120.0) / (crate::cycle::TorqueMap::RHO_STD * cfg.geometry.displacement_l) } else { 0.0 };
        let tmap = cfg.torque_map.as_deref();
        // A cold engine and cold air burn slower: the map at the file's burn multiplier.
        let burn = cfg.cold_burn.map_or(1.0, |c| c.k(s.ect_c, s.intake_c));
        let mbt = tmap.map_or_else(|| mbt_deg(charged, map_now), |m| m.mbt(rpm_now, load_now, burn));
        let tpg_best = tmap.map_or(cfg.torque_per_gram, |m| m.torque_per_gram(rpm_now, load_now, mbt, burn));
        let spark_eff = |a: f64| match tmap {
            Some(m) if tpg_best > 0.0 => (m.torque_per_gram(rpm_now, load_now, a, burn) / tpg_best).clamp(0.0, 1.0),
            _ => spark_efficiency(a, mbt),
        };
        let n_cyl = self.cyl_spark.len().max(1);
        let cycle_states = if running { 120.0 / s.rpm * sps } else { 0.0 };
        let fresh = (1.5 * cycle_states).max(0.1 * sps) as u64;
        let any_recent = (0.1 * sps).max(1.5 * cycle_states / n_cyl as f64) as u64;
        let fired = self.cyl_spark.iter().flatten().filter(|&&(t, _)| now.saturating_sub(t) < fresh).count();
        let m = (n_cyl / 4).clamp(1, RECENT_SPARKS);
        // `spark_share`: the cylinders that fired; `retard`: how far the latest firings were
        // behind best spark, degrees (the exhaust is hotter by it, below).
        let (f_spark, spark_share, retard) = match self.recent_sparks.back() {
            Some(&(t, _)) if now.saturating_sub(t) < any_recent => {
                let mut sum = 0.0;
                let mut late = 0.0;
                let mut count = 0usize;
                for &(_, a) in self.recent_sparks.iter().rev().take(m) {
                    sum += spark_eff(a);
                    late += (mbt - a).max(0.0);
                    count += 1;
                }
                let share = fired as f64 / n_cyl as f64;
                ((sum / count as f64) * share, share, late / count as f64)
            }
            _ => (0.0, 0.0, 0.0),
        };
        // The burning (vapour) mixture, from the first firing, charge by charge.
        let f_lambda = self.charge_burn;
        let firing = fires(s.mode, ctl);
        let combustion = if firing { tpg_best * air_g_cycle * f_spark * f_lambda } else { 0.0 };
        // The running loss: the engine's rubbing friction, from its file's Chen-Flynn
        // coefficients where it gives them ([`crate::defs::PlantFriction`]) and the stand-in line
        // otherwise, plus the pumping loss across the throttle, (1 - MAP/baro) bar.
        // A cold engine rubs harder, its oil thicker ([`crate::defs::OilFriction`]), the more so
        // in the first minute after it begins to turn.
        if let Some(o) = &cfg.oil {
            s.start_excess = o.start_excess(s.start_excess, s.ect_c, s.rpm > 0.0, dt);
        }
        // The oil scales rubbing friction only (friction-sources.md section 5): the engine's own
        // coefficients. The stand-in line is a total motored friction that already holds pumping
        // and the accessories in shares no source splits, so it keeps no temperature term.
        let rub_bar = match &cfg.friction {
            Some(f) => {
                let warm = f.fmep_pa(s.rpm * std::f64::consts::PI / 30.0, f.peak_pressure_pa(s.map_ratio * cfg.baro_kpa * 1e3, if firing { f_spark * f_lambda } else { 0.0 })) / 1e5;
                warm * cfg.oil.as_ref().map_or(1.0, |o| o.ratio(s.ect_c) * (1.0 + s.start_excess))
            }
            None => cfg.fmep_bar.0 + cfg.fmep_bar.1 * s.rpm / 1000.0,
        };
        let loss_bar = rub_bar + (1.0 - s.map_ratio);
        let mut loss =if s.rpm > 0.0 { loss_bar * 1e5 * cfg.geometry.displacement_l * 1e-3 / (4.0 * std::f64::consts::PI) } else { 0.0 };
        // D11: a blower's drive torque is a further loss (its pumping is in p_em − p_im already
        // through map_ratio's line, kept for the charged path as for the natural one).
        if let Some(b) = &self.out.boost {
            loss += b.drive_torque_nm;
        }
        // The belt's loads the car's file gives: the A/C compressor while its clutch is engaged,
        // the power-steering pump while the driver steers.
        if let Some(v) = cfg.vehicle.as_deref().filter(|_| s.rpm > 0.0) {
            if s.ac_clutch {
                loss += v.ac.map_or(0.0, |ac| ac.compressor_torque_nm);
            }
            if ctl.steer {
                loss += v.steering_pump_torque_nm.unwrap_or(0.0);
            }
        }
        s.torque_nm = combustion - loss;
        self.combustion_nm = combustion;
        // The starter: engaged while cranking (whatever started the crank) and while the key holds
        // Start; it gives nothing past its free speed (its drive overruns).
        let engaged = starter_engaged(s.mode, ctl);
        let starter = match cfg.starter {
            Some(st) if engaged => st.torque(s.rpm),
            _ => 0.0,
        };
        // The dyno holds a running engine; a crank always follows its torque balance.
        let free = s.mode == EngineMode::Crank || !ctl.hold_rpm;
        let w_e = s.rpm * std::f64::consts::PI / 30.0;
        if let Some(gb) = self.gearbox.as_mut() {
            // An automatic (automatics plan §2): the lever and the module's solenoids pick the
            // range, the converter and its lock-up clutch couple the engine to the gearbox, and
            // the car is driven through the ratio the gearbox runs at.
            let car = cfg.vehicle.as_deref();
            let rad = std::f64::consts::PI / 30.0;
            let (fd, radius, eff) = car.map_or((1.0, 1.0, 1.0), |v| (v.final_drive, v.wheel_radius_m, v.driveline_efficiency));
            gb.lever = ctl.lever.unwrap_or(gb.def.default_lever).min(gb.def.lever.len().saturating_sub(1));
            gb.output_rpm = self.speed_ms / radius * fd / rad;
            gb.select(ctl.throttle, dt);
            // P locks the output shaft whatever the wheels were doing.
            if gb.range == crate::gearbox::Range::Park {
                gb.output_rpm = 0.0;
            }
            gb.warm(s.ect_c, dt * ctl.warmup_rate.max(0.0));
            let total = gb.ratio * fd;
            let drives = gb.range.drives() && total > 0.0 && car.is_some();
            let v = self.speed_ms;
            let moving = v > 0.05;
            // Which way the car moves: set by the range while it stands; the speed is its size.
            if !moving {
                gb.backward = gb.range == crate::gearbox::Range::Reverse;
            }
            // Drive pushes the car the way it moves, or against it (R at forward speed, or a
            // forward range while rolling back).
            let along = (gb.range == crate::gearbox::Range::Reverse) == gb.backward;
            // Rolling resistance and the brake hold a standing car as well as slowing a moving
            // one (static friction): a car stopped in gear stays stopped against the converter's
            // creep while the brake holds it.
            let resist = car.map_or(0.0, |car| 0.5 * 1.2 * car.cda_m2 * v * v + car.crr * car.mass_kg * 9.81 + ctl.brake.clamp(0.0, 1.0) * car.mass_kg * 9.81 * 0.9);
            // The car as the turbine sees it: its mass through the ratio and the driveline's
            // efficiency, and the road's load; an output that cannot turn (on rollers, or a car
            // held standing) is seen as infinitely heavy.
            let (out_inertia, out_load) = match car {
                _ if ctl.hold_speed => (f64::INFINITY, 0.0),
                Some(car) if drives => (car.mass_kg * radius * radius / (total * total * eff), resist * radius / (total * eff)),
                _ => (f64::INFINITY, 0.0),
            };
            if free {
                let net = combustion + starter - loss;
                let (load, into) = gb.couple(s.rpm, net, cfg.inertia, out_inertia, out_load, dt);
                let w = (w_e + (net - load) / cfg.inertia * dt).max(0.0);
                s.rpm = (w * 30.0 / std::f64::consts::PI).min(cfg.max_rpm);
                if s.rpm < 1.0 && combustion == 0.0 {
                    s.rpm = 0.0;
                }
                if firing && s.mode == EngineMode::Run && s.mode_s > 1.0 && s.rpm < cfg.stall_rpm {
                    s.stalled = true;
                }
                if ctl.hold_speed {
                    // Rollers: the road speed is the dyno's.
                    self.speed_ms = ctl.mph.max(0.0) / 2.23694;
                } else if let Some(car) = car {
                    if gb.range == crate::gearbox::Range::Park {
                        // The pawl locks the output shaft, and through it the driven wheels: a
                        // moving car skids to a stand on them (sliding friction times the weight
                        // on the driven axle), the brake slowing it on the other axle; a standing
                        // one is held. Without the vehicle file's two values, locked wheels slow
                        // it as the plant's full brake does.
                        let g = car.mass_kg * 9.81;
                        let skid = match (car.slide_friction, car.driven_axle_share) {
                            (Some(mu), Some(share)) => mu * g * share + ctl.brake.clamp(0.0, 1.0) * g * 0.9 * (1.0 - share),
                            _ => g * 0.9,
                        };
                        let aero = 0.5 * 1.2 * car.cda_m2 * v * v;
                        self.speed_ms = if moving { (v - (skid + aero) / car.mass_kg * dt).max(0.0) } else { 0.0 };
                    } else {
                        // Power to the wheels loses the driveline's share; power back from them
                        // (engine braking) loses it the other way.
                        let wheel = if !drives { 0.0 } else if into >= 0.0 { into * total * eff / radius } else { into * total / (eff * radius) };
                        let push = if along { wheel } else { -wheel };
                        self.speed_ms = if !moving && push <= resist { 0.0 } else { (v + (push - resist) / car.mass_kg * dt).max(0.0) };
                    }
                } else {
                    self.speed_ms = 0.0;
                }
                s.mph = self.speed_ms * 2.23694;
            } else {
                s.mph = ctl.mph.max(0.0);
                self.speed_ms = s.mph / 2.23694;
                // The engine is held (cranking or a dyno): the converter's state for the readouts.
                gb.couple(s.rpm, 0.0, cfg.inertia, out_inertia, out_load, dt);
            }
        } else {
            // The vehicle's gear (neutral past its last gear, or with no vehicle).
            let ratio = cfg.drive_ratio(ctl.gear).unwrap_or(0.0);
            let car = cfg.vehicle.as_deref();
            let wheel_radius = car.map_or(1.0, |v| v.wheel_radius_m);
            // The driver's clutch: slips on take-off to keep the engine above ~900 RPM, then engages.
            // Cranking, the clutch is held down (INFERENCE: as the clutch interlock asks).
            if ratio == 0.0 || !free || s.mode == EngineMode::Crank {
                s.clutch = 0.0;
            } else {
                let w_road = self.speed_ms / wheel_radius * ratio;
                let slip = w_e - w_road;
                let rate = match ctl.launch_rpm {
                    // A launch: while the road side of the clutch is below the launch speed and
                    // the clutch slips, the driver's pedal follows the engine's speed across a
                    // band round the launch speed, at a foot's pace, so the engine settles near
                    // it and the car takes the clutch's torque ([`LAUNCH_BAND`]).
                    Some(target) if target > 0.0 && w_road * 30.0 / std::f64::consts::PI < target && slip > 0.0 => {
                        let want = ((s.rpm - target * (1.0 - LAUNCH_BAND)) / (2.0 * LAUNCH_BAND * target)).clamp(0.0, 1.0);
                        ((want - s.clutch) / dt.max(1e-9)).clamp(-LAUNCH_FOOT_RATE, LAUNCH_FOOT_RATE)
                    }
                    _ if s.rpm < 900.0 && slip > 20.0 => -2.0,
                    _ => 1.0,
                };
                s.clutch = (s.clutch + rate * dt).clamp(0.0, 1.0);
            }
            let w_wheel_e = self.speed_ms / wheel_radius * ratio;
            let t_clutch = if ratio > 0.0 { (30.0 * (w_e - w_wheel_e)).clamp(-600.0 * s.clutch, 600.0 * s.clutch) } else { 0.0 };
            if free {
                let w = (w_e + (combustion + starter - loss - t_clutch) / cfg.inertia * dt).max(0.0);
                s.rpm = (w * 30.0 / std::f64::consts::PI).min(cfg.max_rpm);
                if s.rpm < 1.0 && combustion == 0.0 {
                    s.rpm = 0.0;
                }
                if firing && s.mode == EngineMode::Run && s.mode_s > 1.0 && s.rpm < cfg.stall_rpm {
                    s.stalled = true;
                }
                // Vehicle: clutch torque through the gearbox against drag, rolling and the brake. With
                // no vehicle the car stands still.
                if let Some(car) = car {
                    let v = self.speed_ms;
                    let drive = t_clutch * ratio * car.driveline_efficiency / car.wheel_radius_m;
                    let moving = v > 0.05;
                    let resist = 0.5 * 1.2 * car.cda_m2 * v * v
                        + if moving { car.crr * car.mass_kg * 9.81 + ctl.brake.clamp(0.0, 1.0) * car.mass_kg * 9.81 * 0.9 } else { 0.0 };
                    let mut v_new = v + (drive - resist) / car.mass_kg * dt;
                    if !moving && drive <= 0.0 {
                        v_new = 0.0;
                    }
                    self.speed_ms = v_new.max(0.0);
                } else {
                    self.speed_ms = 0.0;
                }
                s.mph = self.speed_ms * 2.23694;
            } else {
                s.mph = ctl.mph.max(0.0);
                self.speed_ms = s.mph / 2.23694;
            }
        }

        // Coolant: one lump of metal, coolant and oil ([`EngineConfig::heat_capacity`]) warmed
        // by [`coolant_heat_w`] and cooled by the air round the engine ([`block_loss_w_per_k`])
        // and, once the thermostat opens, the radiator, helped by the engine-driven fan and road
        // speed (INFERENCE, unsourced: about 250 W/K fully open at idle, so the thermostat
        // regulates; 3 % of it past a shut thermostat).
        let tdt = dt * ctl.warmup_rate.max(0.0);
        let amb = ctl.ambient_c;
        // Heat into the lump of metal, coolant and oil the sensor reads: what the fuel releases,
        // less what leaves in the exhaust and at the flywheel (so the friction's heat, and on the
        // overrun the car's energy the engine brakes away, stay in it).
        let heat_in = if running {
            let air_gps = s.cyl_air_kgh / 3.6;
            // The fuel that burns: each bank's vapour up to what its air can burn, in the
            // cylinders that had a spark; none past the misfire limits.
            let burned_gps: f64 = (0..banks).map(|b| if mixture_efficiency(s.lambda[b]) > 0.0 { self.fuel_bank_gps[b].min(air_gps / banks as f64 / cfg.stoich) } else { 0.0 }).sum::<f64>() * if firing { spark_share } else { 0.0 };
            coolant_heat_w(&HeatFlows {
                burned_gps,
                air_gps,
                displacement_l: cfg.geometry.displacement_l,
                retard_deg: retard,
                intake_c: s.intake_c,
                wall_c: s.ect_c,
                indicated_w: combustion * w_e,
                brake_w: s.torque_nm * w_e,
            })
        } else {
            0.0
        };
        s.thermostat = ((s.ect_c - cfg.thermostat_open_c) / (cfg.thermostat_full_c - cfg.thermostat_open_c)).clamp(0.0, 1.0);
        let kph = s.mph * 1.609;
        let radiator = (150.0 + 0.15 * s.rpm + 15.0 * kph) * (0.03 + 0.97 * s.thermostat);
        let heat_out = (radiator + block_loss_w_per_k(kph)) * (s.ect_c - amb);

        s.ect_c += (heat_in - heat_out) / cfg.heat_capacity * tdt;

        // Intake air: the manifold's air moves to the air the intake draws (ambient plus heat
        // soak, less with more airflow) as fast as the flow replaces the manifold's gas: its mass
        // over the mass flow, about 1 s at idle and 50 ms at full load on a 5.0 (INFERENCE: a
        // well-mixed volume; the wall's own heating is in the soak). Stopped, or with no flow, it
        // soaks over 60 s, as the plant's intake did before (INFERENCE, unsourced). The flow is
        // real time, not the warm-up's scaled time; the soak is the warm-up's.
        let soak_target = soaked_air_c(amb, s.ect_c, s.cyl_air_kgh, running);
        let air_kg_s = s.cyl_air_kgh / 3600.0;
        let gas_kg = s.map_ratio * cfg.baro_kpa * 1e3 * manifold_m3 / (287.05 * (s.intake_c + 273.15));
        let k = if running && air_kg_s > 1e-6 { (dt / (gas_kg / air_kg_s).max(1e-3)).max(tdt / 60.0) } else { tdt / 60.0 };
        s.intake_c += (soak_target - s.intake_c) * k.min(1.0);
        // The ACT sensor follows that air over its own lag, [`act_tau_s`].
        let tau = act_tau_s(air_kg_s, s.intake_c, cfg.baro_kpa, cfg.act_duct_m2);
        s.act_c += (s.intake_c - s.act_c) * (dt / tau).min(1.0);

        s.starter_overrun = ctl.supply.key.starter() && s.mode == EngineMode::Run && s.mode_s > 1.0;

        // Battery. The alternator's field is fed through the ignition switch, so it charges only
        // with the key On or in Start.
        let v = match s.mode {
            EngineMode::Crank => cfg.vbat_crank,
            _ if s.rpm > 500.0 && ctl.supply.key.ignition() => cfg.vbat_charging,
            _ => cfg.vbat_rest,
        };
        s.vbat += (v - s.vbat) * (dt / 0.3).min(1.0);
        if s.stalled && s.mode == EngineMode::Run {
            self.enter(EngineMode::Off, Cause::Stall);
        }
    }

    /// The canister purge one step on: the valve's pin (a level the module pulses, or a duty)
    /// averaged over the valve's response, its flow by the opening and the manifold vacuum
    /// through an orifice (the vehicle's `[evap]`). Nothing without the valve's signal or the
    /// vehicle's purge.
    fn run_purge(&mut self, cpu: &Cpu, dt: f64) {
        let (Some(pin), Some(evap)) = (self.purge.valve, self.cfg.vehicle.as_ref().and_then(|v| v.evap.as_ref())) else { return };
        let powered = self.ctl.supply.module_on && self.ctl.supply.key.ignition();
        let now = if powered { pin_duty(pin, &cpu.bus) } else { 0.0 };
        self.purge.opening += (now - self.purge.opening) * (dt / evap.response_s).min(1.0);
        let running = self.state.rpm > 0.0;
        self.purge.flow = if running { self.purge.opening * evap.max_flow * orifice_share(self.state.map_ratio) } else { 0.0 };
    }

    /// The canister purge flow, kg/s (0 without one).
    pub fn purge_flow(&self) -> f64 {
        self.purge.flow
    }

    /// Whether the car has a load for the module's output `role` (its signal name): a solenoid
    /// role of the automatics' vocabulary ([`crate::gearbox::SOLENOID_ROLES`]) or of the car's
    /// transmission file only while that gearbox, with that solenoid, is fitted; any other
    /// output's load always. Whether that load is connected is [`EngineSim::load_present`].
    fn role_fitted(&self, role: &str) -> bool {
        match &self.gearbox {
            Some(gb) if gb.def.solenoid(role).is_some() => true,
            _ => !crate::gearbox::SOLENOID_ROLES.contains(&role),
        }
    }

    /// The automatic's solenoids as the module drives them now: all off without module power or
    /// with the key off (the valve body's failsafe).
    fn read_gearbox(&mut self, cpu: &Cpu) {
        let Some(gb) = self.gearbox.as_mut() else { return };
        if let Some((states, duty)) = &self.solenoid_override {
            for (on, s) in gb.solenoids.iter_mut().zip(states.iter().chain(std::iter::repeat(&false))) {
                *on = *s;
            }
            gb.lockup_duty = duty.clamp(0.0, 1.0);
            return;
        }
        let powered = self.ctl.supply.module_on && self.ctl.supply.key.ignition();
        let pins = &self.trans_pins;
        // A solenoid with no load (its connector unplugged) carries no current.
        let load = |p: Pin| self.connector.load_present(self.ctl.faults.gearbox_unplugged, p);
        for (on, pin) in gb.solenoids.iter_mut().zip(&pins.solenoids) {
            *on = powered && pin.is_some_and(|p| load(p) && pin_duty(p, &cpu.bus) >= 0.5);
        }
        gb.lockup_duty = match pins.lockup {
            Some(p) if powered && load(p) => pin_duty(p, &cpu.bus),
            _ => 0.0,
        };
    }

    fn drive_inputs(&mut self, cpu: &mut Cpu) {
        let sps = self.sps;
        let prof = self.cfg.ledger.engine();
        let (ch, inp) = (&prof.ad, &prof.inputs);
        let s = &self.state;
        let c = &self.cfg;
        // A pump monitor on a channel the plant drives: with the output it follows off, the
        // line's off level (`fpm_ad_counts`) in place of what the plant puts there; with it on,
        // the on level, unless the channel is EGO2's (VET1's and T4J1's ad4), which then carries
        // the sensor (ANTI's ad4 is the monitor alone).
        let fpm_level = match self.cfg.ledger.bench().fpm.as_ref() {
            Some(f) => match f.line {
                crate::ledger::FpmLine::Ad { channel, off, on } if prof.driven_ad >> channel & 1 == 1 => {
                    if !f.follows.output_on(cpu.bus.periph.lso, cpu.bus.periph.bidir_out, &cpu.bus) {
                        Some((channel as usize, off))
                    } else if ch.ego2 != Some(AnalogIn::Ad(channel as usize)) {
                        Some((channel as usize, on))
                    } else {
                        None
                    }
                }
                _ => None,
            },
            None => None,
        };
        // Each input's counts, then put on its A/D or converter channel (stack buffer: zero heap
        // allocation per 1 ms step).
        let mut put = [(AnalogIn::Ad(0), 0u16); 24];
        let mut put_len = 0usize;
        let mut push = |input: AnalogIn, counts: u16| {
            put[put_len] = (input, counts);
            put_len += 1;
        };
        if let (Some(c), Some(v)) = (ch.tar, inp.tar_counts) {
            push(AnalogIn::Ad(c), v);
        }
        if let (Some(c), Some(v)) = (ch.vcal, inp.vcal_counts) {
            push(AnalogIn::Ad(c), v);
        }
        if let (Some(c), Some(per)) = (ch.vpwr, inp.vpwr_volts_per_count) {
            push(c, (s.vbat / per).round().clamp(0.0, c.max_counts() as f64) as u16);
        }
        if let (Some(c), Some(v)) = (ch.sccs, inp.sccs_counts) {
            push(AnalogIn::Ad(c), v);
        }
        push(ch.maf, prof.maf_counts(s.airflow_kgh / c.maf_kgh_per_unit));
        let tp = c.tp_closed as f64 + self.ctl.throttle.clamp(0.0, 1.0) * (c.tp_wot as f64 - c.tp_closed as f64);
        push(ch.tp, tp.round().max(0.0) as u16);
        push(ch.ect, prof.thermistor_counts(f_from_c(s.ect_c)));
        // ACT: the inlet air, or the charge air on a turbo whose sensor sits after the
        // intercooler (`[boost] act_at = "charge_air"`).
        let act_c = match (&self.charged, &self.out.boost) {
            (Some(ChargedParts::Turbo { act_charge: true, .. }), Some(b)) => b.charge_c,
            _ => s.act_c,
        };
        push(ch.act, prof.thermistor_counts(f_from_c(act_c)));
        // NDS: neutral or clutch pressed, or in gear.
        let in_gear = match &self.gearbox {
            Some(gb) => gb.range.drives(),
            None => self.ctl.gear > 0 && (self.ctl.hold_rpm || s.clutch > 0.5),
        };
        if let (Some(n), Some(neutral), Some(gear)) = (ch.nds, inp.nds_neutral_counts, inp.nds_in_gear_counts) {
            push(AnalogIn::Ad(n), if in_gear { gear } else { neutral });
        }
        push(ch.ego1, inp.ego_counts_for(s.ego_v.bank_or_last(0), c.ego_inverted, ch.ego1));
        if let Some(e2) = ch.ego2 {
            push(e2, inp.ego_counts_for(s.ego_v.bank_or_last(1), c.ego_inverted, e2));
        }
        // The downstream sensors (V4g), through the same input network.
        for (input, bank) in [(ch.ego3, 0), (ch.ego4, 1)] {
            if let Some(e) = input {
                push(e, inp.ego_counts_for(s.ego_post_v.bank_or_last(bank), c.ego_inverted, e));
            }
        }
        // VET1's and T4J1's ad4 carries EGO2 and the fuel-pump monitor: the band test (T4J1
        // 0x7C55, VET1 0x8135) reads the monitor as 559 counts and above, and T4J1's running check
        // 0x2F79-0x2FC2 logs a fault after 1 s of disagreement with the pump relay (FACT). With
        // the pump on the line carries the sensor (a rich one still above 559 counts, the
        // ledger's EGO network); with it off it sits at the bench's off level (INFERENCE: the
        // board's network is hardware, UNKNOWN; the engine is stopped then, so the HEGO bit the
        // line also carries is not read).
        if let Some((channel, level)) = fpm_level {
            push(AnalogIn::Ad(channel), level);
        }
        // EVP: closed-valve position, rising with EGR vacuum duty once the valve cracks open.
        // INFERENCE (research engine-sim-a9l.md §8.3; KOER wants a rise of more than 80 counts as
        // the duty ramps).
        if let Some(e) = ch.evp {
            push(AnalogIn::Ad(e), self.evp_counts());
        }
        // An automatic's range sensor and fluid temperature, through the module's networks
        // (`[plant.transmission]`).
        if let Some(gb) = &self.gearbox {
            let tr = &prof.transmission;
            let pins = &self.trans_pins;
            // Only an input the strategy says the plant drives (`[plant] driven_ad`).
            let driven = |i: AnalogIn| match i {
                AnalogIn::Ad(n) => prof.driven_ad >> n & 1 == 1,
                AnalogIn::Ext(n) => prof.driven_ext >> n & 1 == 1,
            };
            if let (Some(input), Some(pull), Some(ladder)) = (pins.range.filter(|&i| driven(i)), tr.range_pull_up_ohm, gb.def.range_resistance_ohm.as_ref()) {
                if let Some(&ohms) = ladder.get(gb.lever) {
                    push(input, tr.divider_counts_at(ohms, pull, input));
                }
            }
            if let (Some(input), Some(pull), Some(t)) = (pins.tft.filter(|&i| driven(i)), tr.tft_pull_up_ohm, gb.def.tft.as_ref()) {
                let ohms = crate::ledger::TransmissionInputs::with_pull_down(t.curve.eval_log(gb.tft_c + 273.15), tr.tft_pull_down_ohm);
                push(input, tr.divider_counts_at(ohms, pull, input));
            }
            // A variable-force solenoid's sense feedback: battery less the drop its current makes
            // across its coil, through the module's divider.
            if let (Some((input, cmd_pin, ohms)), Some(gain), Some(amps)) = (pins.pressure, tr.pressure_sense_gain, tr.pressure_amps_per_count) {
                if driven(input) {
                    let command = match cmd_pin.reading(&cpu.bus) {
                        crate::ledger::PinReading::Counts(c) => f64::from(c),
                        crate::ledger::PinReading::Duty(d) => d * 255.0,
                        crate::ledger::PinReading::Level(b) => f64::from(u8::from(b)) * 255.0,
                        crate::ledger::PinReading::Hz(_) => 0.0,
                    };
                    let volts = gain * (s.vbat - command * amps * ohms).max(0.0);
                    push(input, crate::ledger::TransmissionInputs::volts_counts(volts, input));
                }
            }
        }
        // The purge flow sensor, from the purge the plant passes (the vehicle's `[evap]`).
        if let (Some(input), Some(curve)) = (self.purge.sensor, c.vehicle.as_ref().and_then(|v| v.evap.as_ref()).and_then(|e| e.flow_sensor.as_ref())) {
            let driven = match input {
                AnalogIn::Ad(n) => prof.driven_ad >> n & 1 == 1,
                AnalogIn::Ext(n) => prof.driven_ext >> n & 1 == 1,
            };
            if driven {
                push(input, crate::ledger::TransmissionInputs::volts_counts(curve.eval(self.purge.flow), input));
            }
        }
        let vss = prof.vss_hsi;
        for &(input, counts) in &put[..put_len] {
            input.put(cpu, counts);
        }
        // Held inputs (V4g, `[plant.inputs] held` and `held_running`): a level with no traced law,
        // the running ones at 0 unless the engine cranks or runs.
        let running = matches!(self.mode(), EngineMode::Crank | EngineMode::Run);
        let held = inp.held.iter().copied().chain(inp.held_running.iter().map(|&(p, v)| (p, if running { v } else { 0 })));
        for (pin, v) in held {
            match pin {
                Pin::Ad(n) => AnalogIn::Ad(n as usize).put(cpu, v),
                Pin::Ext(n) => AnalogIn::Ext(n as usize).put(cpu, v),
                // A switch line behind an 8065's expander: LSI B as `port_in` (as the driver's
                // switches are) or any LSI register bit as `lsi_x`.
                Pin::PortIn { addr, bit } if addr == crate::bus65::LSI_B => {
                    if let Some(x) = cpu.bus.x65.as_deref_mut() {
                        x.expander.inputs = x.expander.inputs & !(1 << bit) | u8::from(v != 0) << bit;
                    }
                }
                Pin::PortIn { addr, bit } => cpu.bus.set_input_bit(addr, bit, v != 0),
                Pin::LsiX { reg, bit } => {
                    if let Some(x) = cpu.bus.x65.as_deref_mut() {
                        x.drive_lsi(usize::from(reg), bit, Some(v != 0));
                    }
                }
                _ => {}
            }
        }

        // Inputs that follow an output of the module's own (`[plant.inputs] follows`,
        // `follows_supply`): the output read as a share, a pulsed one as its duty.
        for f in &inp.follows {
            let share = match f.output.reading(&cpu.bus) {
                crate::ledger::PinReading::Level(on) => f64::from(u8::from(on)),
                crate::ledger::PinReading::Duty(d) => d,
                crate::ledger::PinReading::Counts(c) => f64::from(c) / 255.0,
                crate::ledger::PinReading::Hz(_) => 0.0,
            };
            if let Some(input) = AnalogIn::of(f.input) {
                // A converter channel's word is the 10-bit reading in its top bits.
                let counts = u32::from(f.counts(share, s.vbat)) * (u32::from(input.max_counts()) + 1) / 1024;
                input.put(cpu, counts as u16);
            }
        }
        // The gearbox's connector unplugged: its analogue inputs at their open-wire levels.
        for (input, counts) in self.connector.open_inputs(self.ctl.faults.gearbox_unplugged) {
            input.put(cpu, counts);
        }
        // Two-level inputs by a state of the car (`[plant.inputs] states`).
        for &(pin, state, off, on) in &inp.states {
            let is = match state {
                crate::ledger::PlantState::AcHighPressure => s.ac_high_pressure,
                crate::ledger::PlantState::Steering => self.ctl.steer,
            };
            match AnalogIn::of(pin) {
                Some(input) => {
                    let counts = u32::from(if is { on } else { off }) * (u32::from(input.max_counts()) + 1) / 1024;
                    input.put(cpu, counts as u16);
                }
                // A digital input (a port bit, an expander input bit or an HSI line): its level.
                None => switch_on(cpu, pin, (if is { on } else { off }) != 0),
            }
        }
        // The runners' position feedback: the engine's switch where it has one (its level past
        // half travel), the open line's level where it has none.
        if let Some((pin, open)) = inp.runner.and_then(|row| row.feedback) {
            let counts = match self.cfg.runner.as_ref().and_then(|r| r.feedback_v) {
                Some((rest, moved)) => ((if s.runner_position > 0.5 { moved } else { rest }) / 5.0 * 1023.0).round().clamp(0.0, 1023.0) as u16,
                None => open,
            };
            if let Some(input) = AnalogIn::of(pin) {
                input.put(cpu, (u32::from(counts) * (u32::from(input.max_counts()) + 1) / 1024) as u16);
            }
        }
        // Switches the driver works (`[plant.inputs] switches`).
        for &(pin, control) in &inp.switches {
            let on = match control {
                crate::ledger::DriverControl::Brake => self.ctl.brake > 0.0,
                crate::ledger::DriverControl::Ac => self.ctl.ac,
                crate::ledger::DriverControl::Kickdown => self.ctl.throttle >= 1.0,
                crate::ledger::DriverControl::Steering => self.ctl.steer,
            };
            switch_on(cpu, pin, on);
        }
        // Output drivers' monitor lines (`[plant.inputs] monitors`): the driver's state, through
        // its load where the load is fitted.
        for m in &inp.monitors {
            let on = pin_duty(m.output, &cpu.bus) >= 0.5;
            // The load is there when the car has it and its connector is plugged in.
            let level = m.level(on, self.role_fitted(&m.output_name) && self.load_present(m.output));
            match m.input {
                Pin::LsiX { reg, bit } => {
                    if let Some(x) = cpu.bus.x65.as_deref_mut() {
                        x.drive_lsi(usize::from(reg), bit, Some(level));
                    }
                }
                Pin::PortIn { addr, bit } => cpu.bus.set_input_bit(addr, bit, level),
                _ => {}
            }
        }

        // Manifold pressure, on a frequency MAP sensor's pin where the profile has one (F2),
        // retuned without a restart so no short period; stopped while the sensor is unplugged.
        if let Some(m) = &prof.map {
            let half = if self.ctl.faults.map_open { 0 } else { m.half_period(s.map_ratio * c.baro_kpa, sps) };
            if half != self.map_half {
                cpu.bus.periph.retune_hsi_square_wave(m.hsi, half);
                self.map_half = half;
            }
        }

        // Speed sensors on device captures or HSI pins: the output shaft's and turbine's from the
        // gearbox, road speed from the vehicle's pulses per mile.
        if let Some(gb) = &self.gearbox {
            let pins = &mut self.trans_pins;
            for (sensor, rpm, ppr) in [(&mut pins.oss, gb.output_rpm, gb.def.oss_pulses_per_rev), (&mut pins.tss, gb.turbine_rpm, gb.def.tss_pulses_per_rev)] {
                let (Some(sensor), Some(ppr)) = (sensor.as_mut(), ppr) else { continue };
                // No pulses with the gearbox connector unplugged.
                let pin = match sensor {
                    SpeedIn::Cap(base) => Pin::Cap { addr: *base },
                    SpeedIn::Hsi { pin, .. } => Pin::Hsi(*pin),
                };
                let rpm = if self.connector.stops_pulses(self.ctl.faults.gearbox_unplugged, pin) { 0.0 } else { rpm };
                let hz = rpm.max(0.0) * f64::from(ppr) / 60.0;
                match sensor {
                    SpeedIn::Cap(base) => {
                        cpu.bus.set_capture_freq(*base, hz);
                    }
                    SpeedIn::Hsi { pin, half } => {
                        let h = if hz > 0.5 { (sps / (2.0 * hz)).round() as u64 } else { 0 };
                        if h != *half {
                            cpu.bus.periph.retune_hsi_square_wave(*pin, h);
                            *half = h;
                        }
                    }
                }
            }
        }
        if let (Some(base), Some(ppm)) = (prof.vss_cap, c.vehicle.as_ref().and_then(|v| v.vss_pulses_per_mile)) {
            let ppm = if self.connector.stops_pulses(self.ctl.faults.gearbox_unplugged, Pin::Cap { addr: base }) { 0.0 } else { ppm };
            cpu.bus.set_capture_freq(base, s.mph.max(0.0) * ppm / 3600.0);
        }
        // Road speed, on its HSI pin where the profile has one and the vehicle gives the sensor's
        // pulses per mile (none driven otherwise): a square wave, or (`[plant] vss_pulse_us`) a
        // short pulse once a cycle that rests low.
        let c = &self.cfg;
        let hz = c.vehicle.as_ref().and_then(|v| v.vss_mph_per_hz()).map_or(0.0, |k| self.state.mph.max(0.0) / k);
        let hz = if vss.is_some_and(|p| self.connector.stops_pulses(self.ctl.faults.gearbox_unplugged, Pin::Hsi(p))) { 0.0 } else { hz };
        let half = if hz > 0.5 { (sps / (2.0 * hz)).round() as u64 } else { 0 };
        if let Some(pin) = vss {
            if half != self.vss_half {
                match prof.vss_pulse_us {
                    Some(us) => {
                        let high = ((us * 1e-6 * sps).round() as u64).clamp(1, half.max(1));
                        let p = &mut cpu.bus.periph;
                        if half == 0 {
                            p.set_hsi_square_wave(pin, 0);
                            if p.hsi_pins() >> pin & 1 == 1 {
                                p.schedule_hsi_edge(p.states, pin, false);
                            }
                        } else {
                            p.retune_hsi_pulse_wave(pin, high, (2 * half).saturating_sub(high).max(1));
                        }
                    }
                    None => cpu.bus.periph.retune_hsi_square_wave(pin, half),
                }
                self.vss_half = half;
            }
        }
    }
}

impl InputModel for EngineSim {
    fn update(&mut self, cpu: &mut Cpu) {
        self.sps = cpu.states_per_second() as f64;
        let now = cpu.bus.periph.states;
        if !self.attached || now < self.last_state {
            if now < self.last_state {
                // The CPU was rebuilt (power-on reset or a new ROM): the engine stopped.
                self.enter(EngineMode::Off, Cause::PowerLost);
                self.state.rpm = 0.0;
                self.rest_induction();
                self.clear_ports();
            }
            self.attach(cpu);
        }
        // With the ignition off nothing may crank or run the engine, whoever set the mode.
        if !self.ctl.supply.key.ignition() {
            self.enter(EngineMode::Off, Cause::Key);
        }
        self.last_state = now;
        // The output monitor sees no load on the gearbox's solenoids while it is unplugged.
        let unplugged = self.ctl.faults.gearbox_unplugged;
        self.bench.disconnect(self.connector.outputs().filter(|_| unplugged));
        self.bench.update(cpu);
        let lso = cpu.bus.periph.lso;
        if lso != self.lso_last {
            self.lso_account(now, lso);
        }
        if now >= self.next_step {
            self.step(cpu, now);
        }
    }

    fn owned_ad(&self) -> u16 {
        self.profile().driven_ad | self.bench.owned_ad()
    }

    fn owned_hsi(&self) -> u8 {
        self.profile().driven_hsi | 1 << self.cfg.io.pip_hsi | 1 << self.cfg.io.idm_hsi | self.bench.rest_low_hsi() | self.profile().inputs.hsi_lines()
    }

    /// The key's edges drive the plant (build plan D19): the Start edge engages the starter
    /// (`Crank`, unless the engine already runs); leaving Start before it fired drops it to Off
    /// and the engine spins down; losing the ignition stops combustion (`Off`, and a stall is
    /// forgotten), so a running engine coasts to a stop. While START stays held, an engine that
    /// stops for any other reason cranks again (`run_mode`). A change of module power alone (a
    /// brown-out with the key still in Start) changes nothing here.
    fn set_supply(&mut self, supply: Supply) {
        let was = self.ctl.supply.key;
        self.ctl.supply = supply;
        let key = supply.key;
        if !key.ignition() {
            self.enter(EngineMode::Off, Cause::Key);
            // A stall is forgotten even when the engine was already Off.
            self.state.stalled = false;
        } else if key.starter() && !was.starter() {
            self.crank_by(Cause::Key);
        } else if was.starter() && !key.starter() && self.state.mode == EngineMode::Crank {
            self.enter(EngineMode::Off, Cause::Key);
        }
    }

    /// The battery at the module's VPWR pins: the battery voltage while the key powers the EEC
    /// relay, otherwise 0.
    fn vpwr(&self) -> Option<f64> {
        Some(if self.ctl.supply.key.vpwr() { self.state.vbat } else { 0.0 })
    }

    fn running(&self) -> bool {
        self.state.mode == EngineMode::Run
    }

    /// Only an engine whose file gives a starter can be cranked.
    fn can_crank(&self) -> bool {
        self.cfg.starter.is_some()
    }

    /// The module's power-on reset with the engine attached: the output bookkeeping is lined up
    /// again; the engine keeps turning and its PIP and IDM edges stay scheduled.
    fn power_on(&mut self, cpu: &mut Cpu) {
        self.sync_counters(cpu);
    }

    fn engine(&self) -> Option<&EngineSim> {
        Some(self)
    }
}

/// The strategy's own view of the engine, read from its RAM through a dashboard profile
/// ([`DashboardReadings::read_with`]). Used to check the simulator against what the module computes,
/// and for display. The field notes give the GUFB (A9L) entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DashboardReadings {
    /// Rpmx4 (0xAE) / 4.
    pub rpm: f64,
    /// Ra1.7.
    pub cranking: bool,
    /// Ra1.2: below 200 RPM (until above 300).
    pub underspeed: bool,
    /// R2E.6: signature PIP seen 8 PIPs apart.
    pub synced: bool,
    /// R2E.7: sequential injection in sync. False where the profile maps no such flag.
    pub fuel_in_sync: bool,
    /// ECT (0xB0) and ACT (0xB1), °F.
    pub ect_f: f64,
    pub act_f: f64,
    /// Vbat (0x211) / 16, volts.
    pub vbat: f64,
    /// Bp (0x1FE) / 8, inHg (INFERENCE on the unit).
    pub bp_inhg: f64,
    /// Maf (0x250), ROM airflow units.
    pub maf: u16,
    /// Saftot (0x29A) / 4, degrees BTDC.
    pub spark_adv: f64,
    /// Fuel pulse width for bank 1 including the dead-time offset: (2 × Fuelpw1 + Pwoff) × 2.4 µs.
    pub pw_ms: f64,
    /// Lambse1 (0x20A) / 32768: desired air-fuel ratio relative to stoichiometric.
    pub lambse1: f64,
    /// Clflg (0x210): closed loop. A profile may map the inverse (ANY1's open-loop flag, `!`).
    pub closed_loop: bool,
    /// Load (0x25C) / 32768: cylinder air charge as a fraction of a full cylinder of standard air
    /// (research `a9l-tables-and-idle.md` §4.1).
    pub load: f64,
    /// Lugtmr (0x145): the load-management spark blend, 0-32 (32 = the LOM table in full);
    /// `None` where the profile maps no such role (RUTH R4).
    pub lugtmr: Option<u8>,
    /// The module's manifold pressure, inHg, and its boost solenoid duty, %: `None` where the
    /// profile maps no such role (F3).
    pub map_inhg: Option<f64>,
    pub boost_duty: Option<f64>,
}

impl DashboardReadings {
    /// The readings a dashboard profile names, read from the module's RAM. Every flag goes
    /// through [`DashboardProfile::flag`](crate::ledger::DashboardProfile::flag), so a role mapped
    /// with `!` reads inverted and a role the profile leaves out reads false. `closed_loop` mapped
    /// as the inverse of the open-loop flag that `phase` (the strategy's phase profile, when it
    /// resolves) reads with no closed-loop flag also needs every closed-loop chain item to pass
    /// ([`PhaseProfile::dashboard_closed_loop`](crate::phase::PhaseProfile::dashboard_closed_loop)),
    /// as the phase does.
    pub fn read_with(p: &crate::ledger::DashboardProfile, phase: Option<&crate::phase::PhaseProfile>, cpu: &Cpu) -> DashboardReadings {
        use crate::ledger::read_ram;
        DashboardReadings {
            rpm: read_ram(&p.rpm, cpu),
            cranking: p.flag("cranking", cpu),
            underspeed: p.flag("underspeed", cpu),
            synced: p.flag("synced", cpu),
            fuel_in_sync: p.flag("fuel_in_sync", cpu),
            ect_f: read_ram(&p.ect_f, cpu),
            act_f: read_ram(&p.act_f, cpu),
            vbat: read_ram(&p.vbat, cpu),
            bp_inhg: read_ram(&p.bp_inhg, cpu),
            maf: p.maf.read_raw(cpu) as u16,
            spark_adv: read_ram(&p.spark_adv, cpu),
            pw_ms: read_ram(&p.pw_ms, cpu),
            lambse1: read_ram(&p.lambse1, cpu),
            closed_loop: phase.and_then(|ph| ph.dashboard_closed_loop(p, cpu)).unwrap_or_else(|| p.flag("closed_loop", cpu)),
            load: read_ram(&p.load, cpu),
            lugtmr: p.lugtmr.as_ref().map(|e| e.read_raw(cpu) as u8),
            map_inhg: p.map.as_ref().map(|e| read_ram(e, cpu)),
            boost_duty: p.boost_duty.as_ref().map(|e| read_ram(e, cpu)),
        }
    }
}

#[cfg(test)]
mod tests {

    // ---- Injector openings (two reviews of the per-pulse rules, boost B3 follow-up) ----

    /// V4e: the DUCE's HLOS injector pulse starts 18 states after a PIP rising edge, an edge
    /// before it ends stretches it (retriggered), and an edge after it starts a new one.
    #[test]
    fn hlos_injector_pulses_retrigger() {
        let mut h = super::HlosInjector::default();
        h.trigger(0, 100);
        h.trigger(60, 100);
        h.trigger(400, 100);
        h.advance(50);
        assert!(h.high && h.record.sets == 1 && h.record.last_set == 18);
        h.advance(300);
        assert_eq!((h.high, h.record.clears, h.record.last_clear, h.record.high_states), (false, 1, 178, 160), "one pulse, stretched");
        h.advance(1000);
        assert_eq!((h.record.sets, h.record.clears, h.record.last_set, h.record.last_clear), (2, 2, 418, 518), "a new pulse");
        h.trigger(2000, 0);
        h.advance(3000);
        assert_eq!(h.record.sets, 2, "no width, no pulse");
    }

    /// A ring of HSO edges from (state, high) pairs.
    fn ring(edges: &[(u64, bool)]) -> crate::periph::HsoEdgeRing {
        let mut r = crate::periph::HsoEdgeRing::default();
        for &(state, high) in edges {
            r.push(crate::periph::HsoEdge { state, high });
        }
        r
    }

    /// A two-slope injector as the plant's: 6 g/s for the first 9 mg (1.5 ms), then 4 g/s.
    fn two_slope(t: f64) -> f64 {
        let bp = 0.009 / 6.0;
        if t <= bp { 6.0 * t } else { 0.009 + (t - bp) * 4.0 }
    }

    const WSPS: f64 = 1e6;
    const DEAD: f64 = 0.001;
    /// The merge gap: a quarter of the dead time, in states.
    const CLOSE: u64 = 250;
    const CYCLE: u64 = 20_000;

    /// What a fresh reader credits from `r` up to `now`, read in one go.
    fn delivered(r: &crate::periph::HsoEdgeRing, now: u64) -> f64 {
        super::InjectorReader::default().deliver(r, now, CLOSE, WSPS, DEAD, &two_slope)
    }

    /// Pulses of `width` every `period` states over `[start, end)`.
    fn pulses(edges: &mut Vec<(u64, bool)>, start: u64, end: u64, period: u64, width: u64) {
        let mut k = start;
        while k < end {
            edges.push((k, true));
            edges.push((k + width, false));
            k += period;
        }
    }

    /// Held open, an injector delivers its two-slope fuel for the whole time less one dead time;
    /// a break shorter than a quarter of the dead time (the module's next set swallowed, its clear
    /// landing just before the next set) is the same opening, its dead time charged once.
    #[test]
    fn a_held_or_barely_broken_injector_flows_its_static_rate() {
        let held = ring(&[(0, true)]);
        assert!((delivered(&held, 200_000) - two_slope(0.2 - DEAD)).abs() < 1e-12, "{}", delivered(&held, 200_000));
        let broken = ring(&[(0, true), (180_000, false), (180_200, true)]);
        assert!((delivered(&broken, 200_000) - two_slope(0.2 - DEAD)).abs() < 1e-12);
        // A longer break closes the needle: two openings, two dead times.
        let two = ring(&[(0, true), (180_000, false), (180_300, true)]);
        assert!((delivered(&two, 200_000) - two_slope(0.18 - DEAD) - two_slope(0.0197 - DEAD)).abs() < 1e-12, "{}", delivered(&two, 200_000));
    }

    /// Every opening counts, whatever the rhythm (fte1-cold-start-v4r.md section 5.2): one a cycle,
    /// eight a cycle as A9L cranks, or a top-up; up to full duty, where the openings merge.
    #[test]
    fn every_opening_delivers_its_fuel() {
        for (period, width) in [(CYCLE, 10_000u64), (CYCLE / 8, 1_500), (CYCLE, 19_800), (CYCLE, 19_900)] {
            let mut e = Vec::new();
            pulses(&mut e, 0, 10 * CYCLE, period, width);
            let n = (10 * CYCLE / period) as f64;
            let want = if period - width >= CLOSE { n * two_slope(width as f64 / WSPS - DEAD) } else { two_slope((10 * CYCLE - period + width) as f64 / WSPS - DEAD) };
            let mut r = crate::periph::HsoEdgeRing::default();
            let mut reader = super::InjectorReader::default();
            let mut got = 0.0;
            // Read in 1 ms steps, the edges arriving as they happen (the ring holds 40).
            let mut i = 0;
            for now in (1_000..=11 * CYCLE).step_by(1_000) {
                while i < e.len() && e[i].0 <= now {
                    r.push(crate::periph::HsoEdge { state: e[i].0, high: e[i].1 });
                    i += 1;
                }
                let before = got;
                got += reader.deliver(&r, now, CLOSE, WSPS, DEAD, &two_slope);
                assert!(got >= before, "credited as it flows, never taken back");
            }
            assert!((got - want).abs() < 1e-9, "{period}/{width}: {got} against {want}");
        }
        // A top-up a little after the main pulse is its own opening, with its own dead time.
        let topped = ring(&[(0, true), (10_000, false), (11_200, true), (13_200, false)]);
        assert!((delivered(&topped, CYCLE) - two_slope(0.01 - DEAD) - two_slope(0.002 - DEAD)).abs() < 1e-12);
        // Within the merge gap it stretches the main one.
        let merged = ring(&[(0, true), (10_000, false), (10_200, true), (12_200, false)]);
        assert!((delivered(&merged, CYCLE) - two_slope(0.0122 - DEAD)).abs() < 1e-12);
    }

    /// An opening in progress is credited up to the time asked, and the rest when it closes; an
    /// opening no longer than its dead time delivers nothing.
    #[test]
    fn an_opening_is_credited_as_it_flows() {
        let r = ring(&[(0, true), (10_000, false)]);
        let mut reader = super::InjectorReader::default();
        let part = reader.deliver(&r, 5_000, CLOSE, WSPS, DEAD, &two_slope);
        assert!((part - two_slope(0.005 - DEAD)).abs() < 1e-12, "{part}");
        let rest = reader.deliver(&r, 20_000, CLOSE, WSPS, DEAD, &two_slope);
        assert!((part + rest - two_slope(0.01 - DEAD)).abs() < 1e-12);
        assert_eq!(reader.deliver(&r, 30_000, CLOSE, WSPS, DEAD, &two_slope), 0.0, "each edge read once");
        assert_eq!(delivered(&ring(&[(0, true), (900, false)]), 2_000), 0.0, "inside the dead time");
    }

    /// The port film (section 5.3): with no film every gram is the next charge's; with one, v of
    /// it is, the rest wets the wall and comes back at film / tau, (1 - u) of that burning. Over
    /// a steady run the burned share settles at 1 - (1 - v) u.
    #[test]
    fn the_port_film_holds_fuel_back_and_returns_it() {
        let none = super::FilmNow { v: 1.0, tau: 1.0, u: 0.0, saturation: None, on_charge: false };
        let mut p = super::Port::default();
        p.receive(0.1, none);
        p.flow(1_000_000, WSPS, none, true);
        p.draw(1.0, none);
        assert_eq!((p.charge, p.charge_vapour, p.film), (0.1, 0.1, 0.0));
        let f = super::FilmNow { v: 0.25, tau: 1.0, u: 0.2, saturation: None, on_charge: false };
        let mut p = super::Port::default();
        p.receive(0.1, f);
        p.draw(1.0, f);
        assert!((p.charge_vapour - 0.025).abs() < 1e-15 && (p.film - 0.075).abs() < 1e-15, "{p:?}");
        // Stopped, the film stays.
        p.flow(500_000, WSPS, f, false);
        assert!((p.film - 0.075).abs() < 1e-15);
        // A steady 0.1 g every 0.1 s: the charges burn 1 - (1 - v) u of it.
        for k in 1..=200u64 {
            p.flow(500_000 + k * 100_000, WSPS, f, true);
            p.receive(0.1, f);
            p.draw(1.0, f);
        }
        assert!((p.charge_vapour / 0.1 - (1.0 - 0.75 * 0.2)).abs() < 1e-3, "{}", p.charge_vapour / 0.1);
    }

    /// Pulse-mass saturation (Ma 2005 Eq. 2.18, exit-cold-stall.md section 5): a cold port uses
    /// m (1 - (2/pi) atan(m / gamma)) of the m grams it receives between charges, the film law
    /// sharing what it uses as before, and the rest goes to a sink that is never burned or
    /// returned. A pulse delivered in 1 ms parts is used as the whole pulse. Where the term does
    /// not act (warm), a port receives every gram, bit for bit as without the term.
    #[test]
    fn a_cold_ports_use_of_a_pulse_saturates() {
        let cold = |w: f64| super::FilmNow { v: 0.13, tau: 4.3, u: 0.29, saturation: Some((0.32, w)), on_charge: false };
        // Shares of the mass used at gamma 320 mg (exit-cold-stall.md section 4.1, arithmetic):
        // EXIT's 530 mg crank pulse 0.35, FTE1's 351 mg 0.47, an 18.5 mg run pulse 0.96.
        for (m, share) in [(0.530, 0.34581), (0.351, 0.47061), (0.0185, 0.96324)] {
            let mut p = super::Port::default();
            p.receive(m, cold(1.0));
            let used = m * (1.0 - 2.0 / std::f64::consts::PI * (m / 0.32f64).atan());
            assert!((used / m - share).abs() < 1e-5, "{m}: {}", used / m);
            assert!((p.vapour - 0.13 * used).abs() < 1e-15 && (p.film - 0.87 * used).abs() < 1e-15, "{p:?}");
            assert!((p.lost - (m - used)).abs() < 1e-15 && p.fuel == m, "{p:?}");
        }
        // The same 530 mg in 1 ms parts (a 202 ms pulse): the same use.
        let mut whole = super::Port::default();
        whole.receive(0.530, cold(1.0));
        let mut parts = super::Port::default();
        for _ in 0..202 {
            parts.receive(0.530 / 202.0, cold(1.0));
        }
        assert!((parts.vapour - whole.vapour).abs() < 1e-12 && (parts.film - whole.film).abs() < 1e-12 && (parts.lost - whole.lost).abs() < 1e-12, "{parts:?} {whole:?}");
        // The use counts from the charge: after a draw the next pulse is used afresh.
        let lost = whole.lost;
        whole.draw(0.47, cold(1.0));
        whole.receive(0.530, cold(1.0));
        assert!((whole.lost - 2.0 * lost).abs() < 1e-15);
        // The sink is never burned or returned: the film's outflow and the charges leave it.
        for k in 1..=100u64 {
            whole.flow(k * 100_000, WSPS, cold(1.0), true);
            whole.draw(0.47, cold(1.0));
        }
        assert!((whole.lost - 2.0 * lost).abs() < 1e-15);
        // Half the term (inside the warm fade): half the excess is taken.
        let mut half = super::Port::default();
        half.receive(0.530, cold(0.5));
        assert!((half.lost - lost / 2.0).abs() < 1e-15, "{half:?}");
        // Warm (the term does not act): every gram, with the arithmetic of no term.
        let warm = super::FilmNow { v: 0.47, tau: 0.57, u: 0.0, saturation: None, on_charge: false };
        let mut p = super::Port::default();
        p.receive(0.040, warm);
        assert_eq!((p.fuel, p.vapour, p.film, p.lost), (0.040, 0.47 * 0.040, (1.0 - 0.47) * 0.040, 0.0));
    }

    /// Build B5 (module-film-models.md section 6): on the charge, the same law acts on what
    /// reaches the cylinder. Every gram delivered splits into v and the film; at the draw the
    /// charge's c grams (the deliveries' vapour share and the film's outflow) burn U(c), the rest
    /// going to the sink, so the film fills from every gram injected. Split deliveries give the
    /// same charge; where the term does not act the draw is bit for bit as without it.
    #[test]
    fn on_the_charge_the_cylinder_burns_a_saturated_share() {
        let cold = |w: f64| super::FilmNow { v: 0.8, tau: 3.0, u: 0.0, saturation: Some((0.056, w)), on_charge: true };
        let u = |c: f64, g: f64| c * (1.0 - 2.0 / std::f64::consts::PI * (c / g).atan());
        let mut p = super::Port::default();
        p.receive(0.505, cold(1.0));
        assert!((p.vapour - 0.8 * 0.505).abs() < 1e-15 && (p.film - 0.2 * 0.505).abs() < 1e-15 && p.lost == 0.0, "{p:?}");
        p.draw(0.56, cold(1.0));
        let c = 0.8 * 0.505;
        assert!((p.charge_vapour - u(c, 0.056)).abs() < 1e-15 && (p.lost - (c - u(c, 0.056))).abs() < 1e-15, "{p:?}");
        assert!(p.charge_vapour < 2.0 / std::f64::consts::PI * 0.056, "the burned mass stays under (2/pi) gamma");
        // The film's outflow is part of the charge it reaches.
        let mut q = super::Port::default();
        q.film = 0.2;
        q.flow(WSPS as u64 / 10, WSPS, cold(1.0), true);
        let out = 0.2 * (1.0 - (-0.1f64 / 3.0).exp());
        q.draw(0.3, cold(1.0));
        assert!((q.charge_vapour - u(out, 0.056)).abs() < 1e-15, "{q:?}");
        // In 1 ms parts: the same charge.
        let mut parts = super::Port::default();
        for _ in 0..200 {
            parts.receive(0.505 / 200.0, cold(1.0));
        }
        parts.draw(0.56, cold(1.0));
        assert!((parts.charge_vapour - p.charge_vapour).abs() < 1e-12 && (parts.film - 0.2 * 0.505).abs() < 1e-12);
        // Half the term: half the excess.
        let mut half = super::Port::default();
        half.receive(0.505, cold(0.5));
        half.draw(0.56, cold(0.5));
        assert!((half.lost - p.lost / 2.0).abs() < 1e-15);
        // Not acting (warm): the draw takes every gram that reached the cylinder.
        let warm = super::FilmNow { v: 0.47, tau: 0.57, u: 0.0, saturation: None, on_charge: true };
        let mut w = super::Port::default();
        w.receive(0.040, warm);
        w.draw(0.3, warm);
        assert_eq!((w.charge_vapour, w.lost), (0.47 * 0.040, 0.0));
    }

    use super::*;

    /// D9: a charged engine's pressures go back to ambient with the key (`key_off`) and when
    /// the CPU is rebuilt, beside `rpm = 0`.
    #[test]
    fn charged_state_resets_with_the_key() {
        let parts = crate::induction::Passthrough {
            v_af: 3e-3, v_im: 4e-3, c_af: 3e7, a_throttle: 2.6e-3, a_leak: 2e-5, a_idle: 2e-4,
            vd: 4.94e-3, ve0: 0.85, ve_curve: None, ve_moved: None, rc: 9.0, dp_exh_ref: 15e3, m_exh_ref: 0.25, pi_li: 0.99, throttle_area: None, a_unmetered: 0.0,
        };
        let gufb = LedgerRef::new(crate::library::tests::gufb().clone()).unwrap();
        let mut e = EngineSim::new(EngineConfig::for_ledger(gufb).unwrap()).with_induction(parts);
        let baro = e.cfg.baro_kpa * 1e3;
        e.state.induction = InductionState::Charged(ChargedState { p_af: 90e3, p_im: 40e3 });
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        e.key_off(&mut cpu);
        assert_eq!(e.state.induction, InductionState::Charged(ChargedState::at_rest(baro)));
        e.state.induction = InductionState::Charged(ChargedState { p_af: 90e3, p_im: 40e3 });
        e.attached = true;
        e.last_state = u64::MAX;
        e.update(&mut cpu);
        assert_eq!(e.state.induction, InductionState::Charged(ChargedState::at_rest(baro)));
    }
    /// The default machine rate these tests run at.
    const SPS: f64 = DEFAULT_STATES_PER_SECOND as f64;

    /// The mixture curve: unchanged on λ 0.5 to 1.6; the rich side is continuous at λ 0.5 and
    /// falls to nothing at the rich burn limit, from the first firing (it reads the vapour
    /// mixture; named, cold-start plant change 4: the hard limit at the catch is gone).
    #[test]
    fn mixture_efficiency_burns_rich_charges_partly() {
        for lam in [0.5, 0.7, 0.9, 1.2, 1.59] {
            let want = (1.0 - 1.2 * (lam - 0.9f64).powi(2)).max(0.0);
            assert_eq!(mixture_efficiency(lam), want, "λ {lam}");
        }
        let at_half = mixture_efficiency(0.5);
        assert!((mixture_efficiency(0.5 - 1e-9) - at_half).abs() < 1e-6, "continuous at λ 0.5");
        assert_eq!(mixture_efficiency(RICH_BURN_LIMIT), 0.0);
        assert!((mixture_efficiency(0.4) - at_half / 2.0).abs() < 1e-12, "a straight line");
        for lam in [0.0, 0.29, 1.6, 2.0, 4.0] {
            assert_eq!(mixture_efficiency(lam), 0.0, "λ {lam}");
        }
    }

    /// Runs the engine alone (no strategy: a blank ROM that never runs) with only injector
    /// `inj` (from 0) pulsing 3 ms every step, on the dyno at 1500 RPM, under `ignition`.
    /// Returns the fuel per bank per cycle and the plant's bank count.
    fn one_injector(ignition: IgnitionChoice, inj: usize) -> (Vec<f64>, usize) {
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let gufb = LedgerRef::new(crate::library::tests::gufb().clone()).unwrap();
        let mut e = EngineSim::new(EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(gufb).unwrap() });
        e.ctl.ignition = ignition;
        e.ctl.hold_rpm = true;
        e.ctl.rpm = 1500.0;
        e.set_mode(EngineMode::Run);
        e.state.rpm = 1500.0;
        let ch = e.cfg.io.inj_hso[inj] as usize;
        // Each pulse below set 16,000 states back: start past that, so the first does not
        // fall before state 0.
        cpu.bus.periph.states = 16_000;
        for _ in 0..200 {
            let p = &mut cpu.bus.periph;
            p.states += STEP_STATES;
            let r = &mut p.hso_records[ch];
            (r.last_set, r.last_clear) = (p.states - 16_000, p.states - 1_000);
            r.sets += 1;
            r.clears += 1;
            r.high_states += 15_000;
            // Named (cold-start plant, change 2): the plant reads an injector pin's edges, as the
            // HSO writes them, not the pulse record alone.
            let states = p.states;
            p.hso_edges[ch].push(crate::periph::HsoEdge { state: states - 16_000, high: true });
            p.hso_edges[ch].push(crate::periph::HsoEdge { state: states - 1_000, high: false });
            e.update(&mut cpu);
        }
        (e.fuel_step.as_slice().to_vec(), e.state.lambda.len())
    }

    /// F1: the selector byte is read unsigned and takes EDIS from `edis_from` up, on A9L's
    /// "non-zero" (1) and the native type bytes' 4 alike; with no selector, `output` decides.
    #[test]
    fn selector_predicate_is_unsigned_at_least_edis_from() {
        use crate::ledger::edis_from_rule;
        for (from, byte, edis) in [(1, 0, false), (1, 1, true), (1, 0x80, true), (1, 0xFF, true), (4, 3, false), (4, 4, true), (4, 5, true), (4, 0xFF, true), (255, 254, false), (255, 255, true)] {
            assert_eq!(edis_from_rule(Some(byte), from), edis, "{byte:#04x} from {from}");
        }
        assert!(!edis_from_rule(None, 1), "no byte read, no EDIS");
        // Through the engine: GUFB with edis_from 4, on a blank calibration with PIPsC 6.
        let mut l = StrategyLedger::clone(crate::library::tests::gufb());
        let ign = &mut l.profile.engine.as_mut().unwrap().ignition;
        ign.edis_from = Some(4);
        let (hph, pipsc) = (ign.selector.as_ref().unwrap().addr.unwrap() as usize, ign.pips_per_cycle.addr.unwrap() as usize);
        let l = std::sync::Arc::new(l);
        let e = EngineSim::new(EngineConfig::for_ledger(LedgerRef::new(l.clone()).unwrap()).unwrap());
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        cpu.bus.mem[pipsc] = 6;
        for (byte, want) in [(0u8, IgnitionKind::Tfi), (3, IgnitionKind::Tfi), (4, IgnitionKind::Edis(EdisVariant::Edis6)), (0xFF, IgnitionKind::Edis(EdisVariant::Edis6))] {
            cpu.bus.mem[hph] = byte;
            assert_eq!(e.ignition_kind_on(IgnitionChoice::Auto, &cpu), want, "selector {byte:#04x}");
        }
        // The calibration not read: TFI whatever the bytes.
        let off = EngineSim::new(EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(LedgerRef::new(l.clone()).unwrap()).unwrap() });
        assert_eq!(off.ignition_kind_on(IgnitionChoice::Auto, &cpu), IgnitionKind::Tfi);
    }

    /// The mode's changes do what [`EngineSim::enter`]'s table says, whoever makes them. Pins the
    /// two that look like oversights but are today's behaviour (`docs/plans/explicit-state.md`
    /// D-X2d, D-X2e): a host's Crank to Run keeps the crank time, and Off to Run keeps a stall.
    #[test]
    fn mode_changes_follow_the_transition_table() {
        use EngineMode::{Crank, Off, Run};
        let gufb = LedgerRef::new(crate::library::tests::gufb().clone()).unwrap();
        let mut e = EngineSim::new(EngineConfig::for_ledger(gufb).unwrap());
        let at = |e: &EngineSim| (e.mode(), e.state.mode_s, e.state.stalled);
        assert_eq!(at(&e), (Off, 0.0, false), "a new engine is off");

        // Any entry to Crank starts the mode time and ends a stall.
        (e.state.mode_s, e.state.stalled) = (7.0, true);
        e.crank();
        assert_eq!(at(&e), (Crank, 0.0, false));
        // The same mode again changes nothing.
        e.state.mode_s = 0.3;
        e.set_mode(Crank);
        assert_eq!(at(&e), (Crank, 0.3, false));
        // A host's Crank to Run keeps the crank time (D-X2d); the catch starts the run time.
        e.set_mode(Run);
        assert_eq!(at(&e), (Run, 0.3, false));
        e.set_mode(Crank);
        e.state.mode_s = 0.6;
        e.enter(Run, Cause::Caught);
        assert_eq!(at(&e), (Run, 0.0, false));
        // Crank leaves a running engine alone.
        e.crank();
        assert_eq!(e.mode(), Run);

        // A stall stops the engine and stays its reason; Off to Run keeps both the time and the
        // stall (D-X2e), so the next step's stall rule stops it again.
        (e.state.mode_s, e.state.stalled) = (2.0, true);
        e.enter(Off, Cause::Stall);
        assert_eq!(at(&e), (Off, 2.0, true));
        e.set_mode(Run);
        assert_eq!(at(&e), (Run, 2.0, true));
        // Losing the ignition stops the engine and forgets a stall, even one already Off.
        e.enter(Off, Cause::Stall);
        e.set_supply(Supply { key: crate::power::KeyPosition::Off, module_on: false });
        assert_eq!(at(&e), (Off, 2.0, false));
        // The Start edge cranks, and leaving Start before the engine runs stops it.
        e.set_supply(Supply { key: crate::power::KeyPosition::Start, module_on: true });
        assert_eq!(at(&e), (Crank, 0.0, false));
        e.set_supply(Supply { key: crate::power::KeyPosition::On, module_on: true });
        assert_eq!(e.mode(), Off);
    }

    /// The fuel side keeps A9L's V8 banks (injectors 1-4 on bank 1, 5-8 on bank 2) under any
    /// ignition: a synthetic EDIS-6 or EDIS-4 changes the spark geometry, not which EGO sensor
    /// an injector's fuel reaches.
    #[test]
    fn injectors_feed_the_v8_banks_under_any_ignition() {
        for ignition in [IgnitionChoice::Tfi, IgnitionChoice::Edis8, IgnitionChoice::Edis6, IgnitionChoice::Edis4] {
            for (inj, bank) in [(3, 0), (4, 1), (6, 1), (7, 1), (0, 0)] {
                let (fuel, banks) = one_injector(ignition, inj);
                assert_eq!(banks, 2, "{ignition:?}");
                assert!(fuel[bank] > 0.0 && fuel[1 - bank] == 0.0, "{ignition:?}: injector {} fuels {fuel:?}", inj + 1);
            }
        }
    }

    // ------------------------------------------------- the plant follows the profile (EDIS E4 S7)

    /// A copy of GUFB's ledger with `edit` applied to its engine profile: a synthetic profile for
    /// the plant's profile-driven paths.
    /// Automatics T6: on rollers at a steady road speed with the converter locked, an upshift
    /// takes the engine from the lower gear's speed down to the higher gear's: output speed times
    /// each ratio, through the shift time. The manual cars' path is untouched
    /// (`tests/engine_natural.rs` pins it).
    #[test]
    fn an_upshift_drops_engine_rpm() {
        let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let def = std::sync::Arc::new(crate::defs::TransmissionDef::find(&[here.as_path()], "4r70w").unwrap());
        let l = std::sync::Arc::new(StrategyLedger::clone(crate::library::tests::gufb()));
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let cfg = EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(LedgerRef::new(l).unwrap()).unwrap() };
        let mut e = EngineSim::new(EngineConfig { transmission: Some(def.clone()), ..cfg });
        let car = e.cfg.vehicle.clone().unwrap();
        (e.ctl.hold_speed, e.ctl.mph, e.state.rpm) = (true, 40.0, 1500.0);
        e.ctl.lever = def.lever_index("OD");
        e.set_mode(EngineMode::Run);
        // 2nd (both off) with the clutch applied, then 3rd (SS2 on).
        e.override_solenoids(Some((vec![false, false, false, false], 1.0)));
        let order: Vec<&str> = def.solenoids.iter().map(|s| s.role.as_str()).collect();
        let third: Vec<bool> = order.iter().map(|r| *r == "ss2").collect();
        let output_rpm = 40.0 / 2.23694 / car.wheel_radius_m * car.final_drive * 30.0 / std::f64::consts::PI;
        let run = |cpu: &mut Cpu, e: &mut EngineSim, secs: f64| {
            for _ in 0..(secs * 1000.0) as usize {
                cpu.bus.periph.states += STEP_STATES;
                e.update(cpu);
            }
        };
        run(&mut cpu, &mut e, 3.0);
        let gb = e.gearbox.as_ref().unwrap();
        assert_eq!((gb.range, gb.lock), (crate::gearbox::Range::Forward(2), 1.0));
        assert!((e.state.rpm - output_rpm * 1.55).abs() < 15.0, "2nd: {} rpm, want {}", e.state.rpm, output_rpm * 1.55);
        e.override_solenoids(Some((third, 1.0)));
        run(&mut cpu, &mut e, 0.1);
        let mid = e.state.rpm;
        run(&mut cpu, &mut e, 2.0);
        assert_eq!(e.gearbox.as_ref().unwrap().range, crate::gearbox::Range::Forward(3));
        assert!(mid < output_rpm * 1.55 - 20.0 && mid > output_rpm + 20.0, "mid-shift {mid}");
        assert!((e.state.rpm - output_rpm).abs() < 15.0, "3rd: {} rpm, want {output_rpm}", e.state.rpm);
        // P at 40 mph: the pawl locks the output (its speed reads nothing at once) and the car
        // skids to a stand on the locked wheels, then stays there. This vehicle file gives no
        // sliding friction or axle share, so locked wheels slow it as the full brake (0.9 g:
        // 17.9 m/s in about 2 s).
        e.ctl.lever = def.lever_index("P");
        e.ctl.hold_speed = false;
        run(&mut cpu, &mut e, 0.5);
        let gb = e.gearbox.as_ref().unwrap();
        assert_eq!((gb.range, gb.output_rpm), (crate::gearbox::Range::Park, 0.0));
        assert!(e.state.mph < 32.0 && e.state.mph > 25.0, "skidding: {}", e.state.mph);
        run(&mut cpu, &mut e, 3.0);
        assert_eq!(e.state.mph, 0.0, "stopped and held by the pawl");
    }

    /// Review fixes: a solenoid reads its pin while the module has power and the key is on, and
    /// drops with the key off (the valve body's failsafe), whatever the pin holds.
    #[test]
    fn solenoids_drop_with_the_key() {
        let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let def = std::sync::Arc::new(crate::defs::TransmissionDef::find(&[here.as_path()], "4r70w").unwrap());
        let mut l = StrategyLedger::clone(crate::library::tests::gufb());
        let mut sg = l.signals[0].clone();
        (sg.name, sg.pin) = ("ss1".into(), Pin::Lso(4));
        l.signals.push(sg);
        let l = std::sync::Arc::new(l);
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let cfg = EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(LedgerRef::new(l).unwrap()).unwrap() };
        let mut e = EngineSim::new(EngineConfig { transmission: Some(def.clone()), ..cfg });
        let ss1 = def.solenoids.iter().position(|s| s.role == "ss1").unwrap();
        cpu.bus.periph.lso = 1 << 4;
        let step = |cpu: &mut Cpu, e: &mut EngineSim| {
            for _ in 0..20 {
                cpu.bus.periph.states += STEP_STATES;
                e.update(cpu);
            }
        };
        step(&mut cpu, &mut e);
        assert!(e.gearbox.as_ref().unwrap().solenoids[ss1], "the pin is high: on");
        e.set_supply(Supply { key: crate::power::KeyPosition::Off, module_on: true });
        step(&mut cpu, &mut e);
        assert!(e.gearbox.as_ref().unwrap().solenoids.iter().all(|on| !on), "key off: all off");
    }

    /// Review fixes: an AOD (hydraulic shifts, no solenoids, its direct drive a lock-up with no
    /// solenoid) driven on rollers shifts up through its gears on road speed alone and closes
    /// its direct drive in 3rd and 4th; the lever in D holds out 4th.
    #[test]
    fn a_hydraulic_box_shifts_on_road_speed() {
        let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let def = std::sync::Arc::new(crate::defs::TransmissionDef::find(&[here.as_path()], "aod").unwrap());
        let l = std::sync::Arc::new(StrategyLedger::clone(crate::library::tests::gufb()));
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let cfg = EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(LedgerRef::new(l).unwrap()).unwrap() };
        let mut e = EngineSim::new(EngineConfig { transmission: Some(def.clone()), ..cfg });
        (e.ctl.hold_speed, e.ctl.throttle, e.state.rpm) = (true, 0.0, 1500.0);
        e.set_lever(def.lever_index("OD").unwrap());
        e.set_mode(EngineMode::Run);
        let mut seen = Vec::new();
        for mph in [5, 15, 25, 35, 45, 60, 70] {
            e.ctl.mph = f64::from(mph);
            for _ in 0..1000 {
                cpu.bus.periph.states += STEP_STATES;
                e.update(&mut cpu);
            }
            let gb = e.gearbox.as_ref().unwrap();
            seen.push((gb.range, gb.lock));
        }
        use crate::gearbox::Range::Forward;
        let ranges: Vec<_> = seen.iter().map(|s| s.0).collect();
        assert_eq!(ranges.first(), Some(&Forward(1)));
        assert_eq!(ranges.last(), Some(&Forward(4)), "{seen:?}");
        assert!(ranges.windows(2).all(|w| matches!((w[0], w[1]), (Forward(a), Forward(b)) if b >= a)), "{seen:?}");
        for (r, lock) in &seen {
            assert_eq!(*lock > 0.99, matches!(r, Forward(3 | 4)), "{seen:?}");
        }
        e.set_lever(def.lever_index("D").unwrap());
        for _ in 0..1000 {
            cpu.bus.periph.states += STEP_STATES;
            e.update(&mut cpu);
        }
        assert_eq!(e.gearbox.as_ref().unwrap().range, Forward(3), "D holds out overdrive");
    }

    fn gufb_with(edit: impl FnOnce(&mut EngineProfile)) -> std::sync::Arc<StrategyLedger> {
        let mut l = StrategyLedger::clone(crate::library::tests::gufb());
        edit(l.profile.engine.as_mut().unwrap());
        std::sync::Arc::new(l)
    }

    /// GUFB's profile with two injector signals, HSO 6 and 7, one per bank, each fuelling three
    /// cylinders (ANY1's bank fire).
    fn bank_fire(e: &mut EngineProfile) {
        (e.inj_hso, e.inj_bank, e.inj_cylinders) = (vec![6, 7], vec![0, 1], Some(vec![3, 3]));
    }

    /// The engine on `l` alone (a blank ROM that never runs), on the dyno at 1500 RPM with the
    /// calibration not read, the battery held at its charging volts (so the dead time is one
    /// value), attached at state 0.
    fn dyno(l: &std::sync::Arc<StrategyLedger>) -> (Cpu, EngineSim) {
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let cfg = EngineConfig { ignition_from_calibration: false, ..EngineConfig::for_ledger(LedgerRef::new(l.clone()).unwrap()).unwrap() };
        // Named (cold-start plant, change 3): no port film, so the mixture is the fuel delivered
        // (the film is tested on its own).
        let cfg = EngineConfig { vbat_rest: cfg.vbat_charging, vbat_crank: cfg.vbat_charging, fuel_film: None, ..cfg };
        let mut e = EngineSim::new(cfg);
        (e.ctl.hold_rpm, e.ctl.rpm, e.state.rpm) = (true, 1500.0, 1500.0);
        e.set_mode(EngineMode::Run);
        e.update(&mut cpu);
        (cpu, e)
    }

    /// Sets HSO channel `ch` high or low at `state`, as the peripheral's own pin does: its bit,
    /// its record and its edge ring.
    fn hso_edge(p: &mut crate::periph::Periph, ch: usize, state: u64, high: bool) {
        let m = 1u16 << ch;
        if (p.hso_pins & m != 0) == high {
            return;
        }
        let r = &mut p.hso_records[ch];
        if high {
            p.hso_pins |= m;
            (r.last_set, r.sets) = (state, r.sets + 1);
        } else {
            p.hso_pins &= !m;
            (r.last_clear, r.clears, r.high_states) = (state, r.clears + 1, r.high_states + (state - r.last_set));
        }
        p.hso_edges[ch].push(crate::periph::HsoEdge { state, high });
    }

    /// Runs `secs` of 1 ms steps, giving each step the HSO edges `pulses(from, to)` returns as
    /// (channel, state, high) in (from, to], in time order, before the engine's update.
    fn run_with(cpu: &mut Cpu, e: &mut EngineSim, secs: f64, pulses: &dyn Fn(u64, u64) -> Vec<(usize, u64, bool)>) {
        for _ in 0..(secs * 1000.0).round() as usize {
            let from = cpu.bus.periph.states;
            let to = from + STEP_STATES;
            for (ch, at, high) in pulses(from, to) {
                hso_edge(&mut cpu.bus.periph, ch, at, high);
            }
            cpu.bus.periph.states = to;
            e.update(cpu);
        }
    }

    /// A square wave on `ch`: a rise every `period` states from state `period`, high for `width`.
    fn wave(ch: usize, period: u64, width: u64) -> impl Fn(u64, u64) -> Vec<(usize, u64, bool)> {
        move |from, to| {
            let mut out = Vec::new();
            for k in (from / period).max(1)..=to / period + 1 {
                let rise = k * period;
                for (at, high) in [(rise, true), (rise + width, false)] {
                    if at > from && at <= to {
                        out.push((ch, at, high));
                    }
                }
            }
            out.sort_by_key(|&(_, at, _)| at);
            out
        }
    }

    /// D11: an idle-air valve on an HSO channel reads its duty over whole cycles from the edge
    /// ring, at 160 Hz (ANY1's ISC, period 6.25 ms) where one 1 ms step can hold a whole pulse's
    /// end and the next ones none; with no cycle in the window, the pin's level. 99 % is ANY1's
    /// cranking duty (FACT, ANY1.md section 8.7).
    #[test]
    fn isc_duty_from_an_hso_channel() {
        let (mut cpu, mut e) = dyno(&gufb_with(|e| e.isc = Pin::Hso(9)));
        let period = DEFAULT_STATES_PER_SECOND / 160;
        run_with(&mut cpu, &mut e, 0.6, &|_, _| Vec::new());
        assert_eq!(e.out.isc_duty, 0.0, "0 %: the pin low, no edges");
        for duty in [0.40, 0.99] {
            let w = wave(9, period, (duty * period as f64).round() as u64);
            run_with(&mut cpu, &mut e, 0.8, &w);
            assert!((e.out.isc_duty - duty).abs() < 0.005, "{duty}: {}", e.out.isc_duty);
        }
        // 100 %: the pin stays high with no edge; once the window holds no cycle, its level.
        let now = cpu.bus.periph.states;
        hso_edge(&mut cpu.bus.periph, 9, now + 1, true);
        run_with(&mut cpu, &mut e, 0.8, &|_, _| Vec::new());
        assert!((e.out.isc_duty - 1.0).abs() < 0.005, "100 %: {}", e.out.isc_duty);
        // GUFB's own ISC (LSO 3) still reads its LSO bit: HSO 9 driven there reads nothing.
        let (mut cpu, mut g) = dyno(crate::library::tests::gufb());
        run_with(&mut cpu, &mut g, 0.6, &wave(9, period, period / 2));
        assert_eq!(g.out.isc_duty, 0.0);
    }

    /// The injector duty gauge: the busiest injector's high share of the last engine cycle, from
    /// its pin's edges. Bank fire at 1500 RPM (an 80 ms cycle), two pulses a cycle: 10 ms on HSO 6
    /// (25 %) and 20 ms on HSO 7 (50 %) read 50 %; an injector held open reads 100 %; with the
    /// engine stopped and no pulses, 0.
    #[test]
    fn inj_duty_is_the_busiest_injectors_share_of_the_cycle() {
        let (mut cpu, mut e) = dyno(&gufb_with(bank_fire));
        assert_eq!(e.out.inj_duty, 0.0, "no pulses yet");
        let half = DEFAULT_STATES_PER_SECOND * 40 / 1000;
        let (w6, w7) = (wave(6, half, half / 4), wave(7, half, half / 2));
        run_with(&mut cpu, &mut e, 0.5, &|from, to| [w6(from, to), w7(from, to)].concat());
        assert!((e.out.inj_duty - 0.5).abs() < 0.01, "50 %: {}", e.out.inj_duty);
        let now = cpu.bus.periph.states;
        hso_edge(&mut cpu.bus.periph, 7, now + 1, true);
        run_with(&mut cpu, &mut e, 0.2, &|from, to| w6(from, to));
        assert!((e.out.inj_duty - 1.0).abs() < 0.01, "static: {}", e.out.inj_duty);
        let (mut cpu, mut e) = dyno(&gufb_with(bank_fire));
        (e.ctl.rpm, e.state.rpm) = (0.0, 0.0);
        run_with(&mut cpu, &mut e, 0.2, &|_, _| Vec::new());
        assert_eq!(e.out.inj_duty, 0.0, "stopped, no pulses");
    }

    /// The grams one pulse of `states` delivers on `e`, less one dead time at its battery.
    fn pulse_grams(e: &EngineSim, states: u64) -> f64 {
        e.cfg.injector_grams((states as f64 / SPS - e.profile().injector_dead_time(e.state.vbat)).max(0.0))
    }

    /// D12: with `[plant] injector_cylinders`, every pulse counts: a signal pulsing twice per
    /// engine cycle (once per revolution) and feeding three cylinders gives its bank six times
    /// one pulse's grams per cycle; the other bank, with no pulse, none.
    #[test]
    fn bank_fire_pulses_each_fuel_their_cylinders() {
        let (mut cpu, mut e) = dyno(&gufb_with(bank_fire));
        assert_eq!(e.fuelled_cylinders(), 6);
        // 1500 RPM: one revolution is 40 ms, 200,000 states; a 3 ms pulse.
        let (rev, width) = (DEFAULT_STATES_PER_SECOND * 60 / 1500, 15_000);
        run_with(&mut cpu, &mut e, 0.5, &wave(6, rev, width));
        let want = 6.0 * pulse_grams(&e, width);
        assert!(want > 0.0);
        assert!((e.fuel_step[0] - want).abs() < 1e-12 * want, "{} against {want}", e.fuel_step[0]);
        assert_eq!(e.fuel_step[1], 0.0);
        assert_eq!(e.pulse_overruns, 0);
        // Without the key the same pulses feed one cylinder. Named (cold-start plant, change 2:
        // fuel by opening): both of its pulses each cycle reach its charge (was: the latest pulse
        // once per cycle, want / 6).
        let (mut cpu, mut a) = dyno(&gufb_with(|p| (p.inj_hso, p.inj_bank) = (vec![6, 7], vec![0, 1])));
        assert_eq!(a.fuelled_cylinders(), 2);
        run_with(&mut cpu, &mut a, 0.5, &wave(6, rev, width));
        assert!((a.fuel_step[0] - want / 3.0).abs() < 1e-12 * want, "{} against {}", a.fuel_step[0], want / 3.0);
    }

    /// D12: an asynchronous short pulse that ends in the same step as a scheduled one adds its
    /// own grams times the signal's cylinders over time, and every edge is read from the ring (no
    /// overrun). The extra pulse starts 40 µs after the scheduled one closes, less than the dead
    /// time, so the two are one opening with one dead time: fuel per cycle times the cycles each
    /// step spans, added over the steps until it has aged out, is the steady fuel plus three times
    /// what the stretch adds to the scheduled pulse; then the fuel is back at its steady value.
    /// Two pulses of one pin can end in one 1 ms step only if the second is shorter than the
    /// step, and GUFB's dead time at 14.2 V is 0.91 ms, so the synthetic profile's dead-time
    /// curve is scaled to a quarter (0.23 ms).
    #[test]
    fn an_extra_pulse_inside_the_dead_time_stretches_its_opening() {
        let (mut cpu, mut e) = dyno(&gufb_with(|e| {
            bank_fire(e);
            e.dead_time.as_mut().expect("GUFB's dead time").y_scale /= 4.0;
        }));
        // A 2.2 ms scheduled pulse, which ends 1,000 states into a step, and a 0.6 ms one that
        // starts 200 states after it and ends in the same step.
        let (rev, width, extra) = (DEFAULT_STATES_PER_SECOND * 60 / 1500, 11_000, 3_000);
        run_with(&mut cpu, &mut e, 0.5, &wave(6, rev, width));
        let steady = e.fuel_step[0];
        let (one, short) = (pulse_grams(&e, width), pulse_grams(&e, extra));
        assert!((steady - 6.0 * one).abs() < 1e-12 * steady, "{steady} against {}", 6.0 * one);
        let next = (cpu.bus.periph.states / rev + 1) * rev;
        let (fall, x_rise) = (next + width, next + width + 200);
        assert_eq!((fall - 1) / STEP_STATES, (x_rise + extra - 1) / STEP_STATES, "both end in one step");
        let pulses = move |from: u64, to: u64| {
            let mut out = wave(6, rev, width)(from, to);
            out.extend([(6, x_rise, true), (6, x_rise + extra, false)].into_iter().filter(|&(_, at, _)| at > from && at <= to));
            out.sort_by_key(|&(_, at, _)| at);
            out
        };
        let cycle = 2 * rev;
        let mut added = 0.0;
        // Named (cold-start plant, change 2): the extra fuel waits in each cylinder's port until
        // its intake (up to a cycle) and then stands for that charge's cycle, so the sum runs two
        // cycles past the pulse (was one).
        for _ in 0..(x_rise + extra + 2 * cycle).div_ceil(STEP_STATES) + 2 - cpu.bus.periph.states / STEP_STATES {
            run_with(&mut cpu, &mut e, 0.001, &pulses);
            added += (e.fuel_step[0] - steady) * STEP_STATES as f64 / cycle as f64;
        }
        assert!(short > 0.0, "the short pulse is longer than its dead time");
        // Named (boost B3 follow-up, injector openings): the short pulse starts 200 states (40 µs)
        // after the scheduled one closes, less than the dead time, so the needle does not close:
        // one opening, charged one dead time. It adds the scheduled pulse stretched by the gap and
        // the short one's width, less the scheduled pulse (was: the short pulse's own fuel, less
        // a second dead time, 3 × short).
        let want = 3.0 * (pulse_grams(&e, width + 200 + extra) - one);
        assert!((added - want).abs() < 1e-9 * want, "{added} against {want}");
        assert!(want > 3.0 * short, "more than the short pulse alone: no second dead time");
        assert_eq!(e.pulse_overruns, 0);
        assert!((e.fuel_step[0] - steady).abs() < 1e-12 * steady, "back to steady: {}", e.fuel_step[0]);
    }

    /// D12: bank-fire fuel per cycle does not depend on where the cycle's edge falls among the
    /// pulses. On the dyno the RPM rises from 1000 to 3000 and falls back at 1000 RPM/s, with one
    /// 3 ms pulse per revolution, rising at each revolution of the crank. At every 1 ms step the
    /// fuel per cycle is the signal's cylinders times two pulses' grams (each cylinder's charge
    /// holds what reached its port since its last intake, crank-locked as the pulses are), and λ
    /// moves less than 3 % from one step to the next. Counting the pulses that ended in the last
    /// cycle gave one or three in place of two whenever the RPM changed.
    /// An engine file with no starter and no film keys: the engine cannot be cranked from the key
    /// or the host (no starter to turn it), and run on the dyno every gram injected burns in the
    /// charge it was injected for (the bank's λ is the fuel delivered).
    #[test]
    fn an_engine_file_without_starter_or_film_keys_runs_without_them() {
        use crate::harness::InputModel;
        let (mut cpu, mut e) = dyno(&gufb_with(|_| {}));
        let cfg = EngineConfig { starter: None, fuel_film: None, ..e.cfg.clone() };
        let mut off = EngineSim::new(cfg);
        assert!(!off.can_crank(), "no starter: nothing cranks it");
        off.crank();
        assert_eq!(off.mode(), EngineMode::Off, "crank() does nothing without a starter");
        e.cfg.starter = None;
        for _ in 0..500 {
            cpu.bus.periph.states += STEP_STATES;
            e.update(&mut cpu);
        }
        assert_eq!(e.mode(), EngineMode::Run, "the dyno runs it with no starter");
    }

    #[test]
    fn bank_fire_fuel_is_smooth_through_rpm_changes() {
        let (mut cpu, mut e) = dyno(&gufb_with(bank_fire));
        let width = 15_000;
        let g = 3.0 * pulse_grams(&e, width);
        // Edges not yet applied.
        let mut pending: Vec<(u64, bool)> = Vec::new();
        let (mut revs, mut lambda_was, mut checked) = (0.0f64, 0.0f64, 0);
        let ramp = |t: f64| 1000.0 + 1000.0 * (t - 0.5).clamp(0.0, 2.0) - 1000.0 * (t - 3.0).clamp(0.0, 2.0);
        e.ctl.rpm = 1000.0;
        for k in 0..5500u64 {
            let t = k as f64 / 1000.0;
            e.ctl.rpm = ramp(t);
            let from = cpu.bus.periph.states;
            let to = from + STEP_STATES;
            let per_state = e.state.rpm / 60.0 / SPS;
            let next = revs + per_state * STEP_STATES as f64;
            for n in (revs.floor() as u64 + 1)..=(next.floor() as u64) {
                let rise = from + ((n as f64 - revs) / per_state).ceil() as u64;
                pending.extend([(rise.max(from + 1), true), (rise.max(from + 1) + width, false)]);
            }
            revs = next;
            pending.sort_by_key(|&(at, _)| at);
            for &(at, high) in pending.iter().filter(|&&(at, _)| at <= to) {
                hso_edge(&mut cpu.bus.periph, 6, at, high);
            }
            pending.retain(|&(at, _)| at > to);
            cpu.bus.periph.states = to;
            e.update(&mut cpu);
            if t < 0.3 {
                continue;
            }
            // Named (cold-start plant, change 2): each cylinder's charge holds what reached its
            // port since its last intake, crank-locked as the pulses are: two pulses (was: the
            // revolutions turned in the last cycle at the engine's RPM, within 5 %).
            let want = 2.0 * g;
            let ratio = e.fuel_step[0] / want;
            assert!((ratio - 1.0).abs() < 1e-6, "{t:.3} s, {:.0} rpm: {:.4} g against {want:.4} ({ratio:.3})", e.state.rpm, e.fuel_step[0]);
            let lambda = e.state.lambda[0];
            // Named (cold-start plant, per-charge air): λ is the latest charges' own air and
            // fuel, so while the dyno's manifold pumps down (to about 0.8 s, MAP 0.111 to 0.05)
            // it steps 4-6 % with the air each charge drew (was: within 3 % from 0.3 s).
            // Named (N1, na-breathing.md): within 4 % (was 3 %). On the engine file's intake this
            // dyno (throttle shut, idle valve shut) sits deep in vacuum on the closed plate's leak
            // alone, choked, so a charge's air goes as 1 / rpm and again by the pressure-ratio term
            // of the cylinders' filling, which is steep that deep: as the ramp comes down through
            // 1000 rpm (1.5 % a cylinder event) the charges step 3.3 %.
            if lambda_was > 0.0 && t >= 0.8 {
                assert!((lambda / lambda_was - 1.0).abs() < 0.04, "{t:.3} s, {:.0} rpm: λ {lambda:.3} after {lambda_was:.3}", e.state.rpm);
            }
            lambda_was = lambda;
            checked += 1;
        }
        assert!(checked > 5000 && e.pulse_overruns == 0);
    }

    /// E4: thermactor air from the profile's AM pins wherever they are: ANY1's AM1 on LSO 0 and
    /// AM2 on port 0x092F bit 4. Both on lean what the EGO sensors see; with the port bit off
    /// the BIDI latch (GUFB's AM pins) changes nothing.
    #[test]
    fn air_management_on_a_port_out_pin() {
        let l = gufb_with(|e| {
            bank_fire(e);
            (e.am1, e.am2) = (Some(Pin::Lso(0)), Some(Pin::PortOut { addr: 0x092F, bit: 4 }));
        });
        let (mut cpu, mut e) = dyno(&l);
        let fuel = wave(6, DEFAULT_STATES_PER_SECOND * 60 / 1500, 15_000);
        let fuel = move |from, to| {
            let mut out = fuel(from, to);
            out.extend(out.clone().into_iter().map(|(_, at, high)| (7, at, high)));
            out.sort_by_key(|&(_, at, _)| at);
            out
        };
        let ratio = |e: &EngineSim| e.state.lambda_exh[0] / e.state.lambda[0];
        cpu.bus.periph.lso = 0x01;
        cpu.bus.mem[0x092F] = 0x10;
        run_with(&mut cpu, &mut e, 3.0, &fuel);
        assert!(e.am_on && e.state.lambda[0] > 0.0);
        assert!((ratio(&e) - (1.0 + e.cfg.air_injection)).abs() < 1e-3, "{}", ratio(&e));
        cpu.bus.mem[0x092F] = 0x00;
        cpu.bus.periph.bidir_out = 0xFF;
        run_with(&mut cpu, &mut e, 0.5, &fuel);
        assert!(!e.am_on && (ratio(&e) - 1.0).abs() < 1e-3, "{}", ratio(&e));
    }

    /// E9: a profile with no TAR or SCCS signal leaves those A/D channels to the inputs: the
    /// plant neither writes nor owns them. GUFB's plant writes its 700 and 690 counts there.
    #[test]
    fn no_tar_or_sccs_channel_is_left_to_the_inputs() {
        let g = gufb_engine();
        let (tar, sccs) = (g.ad.tar.unwrap(), g.ad.sccs.unwrap());
        let l = gufb_with(|e| {
            (e.ad.tar, e.ad.sccs, e.inputs.tar_counts, e.inputs.sccs_counts) = (None, None, None, None);
            e.driven_ad &= !(1 << tar | 1 << sccs);
        });
        for (l, want) in [(l, (333, 444)), (crate::library::tests::gufb().clone(), (700, 690))] {
            let (mut cpu, mut e) = dyno(&l);
            (cpu.bus.periph.ad_inputs[tar], cpu.bus.periph.ad_inputs[sccs]) = (333, 444);
            run_with(&mut cpu, &mut e, 0.05, &|_, _| Vec::new());
            assert_eq!((cpu.bus.periph.ad_inputs[tar], cpu.bus.periph.ad_inputs[sccs]), want);
            assert_eq!(e.owned_ad() >> tar & 1 == 1 && e.owned_ad() >> sccs & 1 == 1, want != (333, 444));
        }
    }

    /// F13: below the MAF curve (no flow) the plant writes the profile's zero-flow counts; GUFB,
    /// which does not write the key, still gets 117.
    #[test]
    fn maf_zero_flow_from_the_profile() {
        let AnalogIn::Ad(maf) = gufb_engine().ad.maf else { panic!("GUFB's MAF is an A/D channel") };
        for (l, want) in [(gufb_with(|e| e.inputs.maf_zero_flow_counts = 16), 16), (crate::library::tests::gufb().clone(), 117)] {
            let (mut cpu, mut e) = dyno(&l);
            (e.ctl.hold_rpm, e.state.rpm, e.state.airflow_kgh) = (false, 0.0, 0.0);
            e.set_mode(EngineMode::Off);
            run_with(&mut cpu, &mut e, 0.05, &|_, _| Vec::new());
            assert_eq!(e.state.airflow_kgh, 0.0);
            assert_eq!(cpu.bus.periph.ad_inputs[maf], want);
        }
    }

    /// The GUFB (A9L) ledger's engine profile, read at run time.
    fn gufb_engine() -> &'static EngineProfile {
        crate::library::tests::gufb().profile.engine.as_ref().expect("GUFB declares engine")
    }

    #[test]
    fn thermistor_inverse_reads_back_through_the_rom_table() {
        let e = gufb_engine();
        // The curve's raw pairs: X a byte, Y a signed byte.
        let therm: Vec<(u8, i8)> = e.thermistor.raw.iter().map(|&(x, y)| (x as u8, y as u8 as i8)).collect();
        let thermistor_counts = |f: f64| e.thermistor_counts(f);
        // Forward lookup as the ROM does it: floor(counts / 4), linear between points.
        let forward = |counts: u16| {
            let x = (counts / 4) as f64;
            for w in therm.windows(2) {
                let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
                if x <= x0 && x >= x1 {
                    return 2.0 * (y0 + (x - x0) * (y1 - y0) / (x1 - x0));
                }
            }
            unreachable!()
        };
        for f in [-30.0, 0.0, 40.0, 70.0, 100.0, 150.0, 195.0, 230.0] {
            let back = forward(thermistor_counts(f));
            assert!((back - f).abs() <= 3.5, "{f} °F reads back as {back}");
        }
        assert_eq!(thermistor_counts(-100.0), 928);
        assert_eq!(thermistor_counts(400.0), 52);
    }

    #[test]
    fn maf_inverse_reads_back_through_the_rom_table() {
        let e = gufb_engine();
        let maf_counts = |u: f64| e.maf_counts(u);
        let maf_curve = &e.maf.raw;
        for units in [50.0, 100.0, 300.0, 800.0, 2000.0] {
            let counts = maf_counts(units) as f64;
            let x = counts * 20.0;
            let y = maf_curve
                .windows(2)
                .find(|w| x <= w[0].0 as f64 && x >= w[1].0 as f64)
                .map(|w| {
                    let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
                    y1 + (x - x1) * (y0 - y1) / (x0 - x1)
                })
                .unwrap();
            assert!((y - units).abs() / units < 0.03, "{units} reads back as {y}");
        }
        assert_eq!(maf_counts(0.0), 117);
    }
}

#[cfg(test)]
mod heat_tests {
    use super::*;

    /// A 2.5 l engine idling on 0.2 g/s of fuel at stoichiometry, 2 kW of indicated work, none
    /// leaving at the flywheel.
    fn idle() -> HeatFlows {
        HeatFlows { burned_gps: 0.2, air_gps: 0.2 * 14.5, displacement_l: 2.5, retard_deg: 0.0, intake_c: 30.0, wall_c: 90.0, indicated_w: 2000.0, brake_w: 0.0 }
    }

    /// R11 (r11-plant-physics.md section 3): the heat into the lump is the fuel's heat less the
    /// exhaust's enthalpy and the flywheel's work. At idle about a fifth leaves in the exhaust
    /// (the measured warm-up model's split) and the rest stays; each watt taken at the flywheel
    /// is a watt less; a retarded spark sends more out of the exhaust, never more than the cycle
    /// rejects; on the overrun the braking work warms the lump and the air through it cools it.
    #[test]
    fn coolant_heat_is_the_first_law_over_the_engine() {
        let fuel_w = 0.2e-3 * FUEL_LHV_J_PER_KG * COMBUSTION_EFFICIENCY;
        let q = coolant_heat_w(&idle());
        let exhaust_share = (fuel_w - q) / fuel_w;
        assert!((0.15..0.25).contains(&exhaust_share), "exhaust share at idle {exhaust_share:.3}");
        assert!((coolant_heat_w(&HeatFlows { brake_w: 1000.0, ..idle() }) - (q - 1000.0)).abs() < 1e-9);
        let retarded = coolant_heat_w(&HeatFlows { retard_deg: 20.0, ..idle() });
        let flow = (0.2 + 0.2 * 14.5) * 1e-3;
        assert!((q - retarded - flow * crate::induction::gas::CP_EXH * 20.0 * EXHAUST_RETARD_K_PER_DEG).abs() < 1e-6, "{q} {retarded}");
        // The exhaust cannot carry more than the fuel's heat less the indicated work.
        assert!((coolant_heat_w(&HeatFlows { retard_deg: 5000.0, ..idle() }) - 2000.0).abs() < 1e-6);
        // At rated flow the exhaust takes about two fifths (0.19 kg/s on 2.5 l).
        let rated = HeatFlows { burned_gps: 12.2, air_gps: 12.2 * 14.5, indicated_w: 190e3, brake_w: 125e3, ..idle() };
        let fuel_w = 12.2e-3 * FUEL_LHV_J_PER_KG * COMBUSTION_EFFICIENCY;
        let share = (fuel_w - coolant_heat_w(&rated) - 125e3) / fuel_w;
        assert!((0.33..0.45).contains(&share), "exhaust share at rated power {share:.3}");
        // Overrun: no fuel, 3 kW of braking, the air warmed from 30 to 90 degC on its way through.
        let overrun = coolant_heat_w(&HeatFlows { burned_gps: 0.0, indicated_w: 0.0, brake_w: -3000.0, ..idle() });
        assert!((overrun - (3000.0 - 0.2 * 14.5e-3 * crate::induction::gas::CP * 60.0)).abs() < 1e-6, "{overrun}");
    }

    /// The loss to the air round the engine is the measured map: 12 W/K standing, 55 at 50 km/h,
    /// 90 at 100 km/h and held past it.
    #[test]
    fn block_loss_follows_the_measured_map() {
        for (kph, want) in [(0.0, 12.0), (25.0, 33.5), (50.0, 55.0), (75.0, 72.5), (100.0, 90.0), (160.0, 90.0), (-5.0, 12.0)] {
            assert!((block_loss_w_per_k(kph) - want).abs() < 1e-9, "{kph} km/h: {}", block_loss_w_per_k(kph));
        }
    }
}
