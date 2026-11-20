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
//! [`EngineConfig::geometry`]; the PIP rate follows from it. The A9L defaults are a V8.
//!
//! Strategy facts come from `research/05-hardware-io/engine-sim-a9l.md` (A9L, 1989-93 Mustang
//! 5.0 SFI-MA). Sensor curves are the stock A9L tables, used as plant constants: the sensors
//! produce the voltages the stock calibration reads back as the simulated value. A modified
//! calibration does not move the plant. The engine model itself (airflow, heat, voltages) is an
//! INFERENCE built from generic numbers, labelled where it matters.

use crate::cpu::Cpu;
use crate::harness::{A9lBench, InputModel, A9L_BP_HALF_PERIOD};
use crate::ignition::{Crank, EdisVariant, EngineGeometry, Faults, IgnOut, Ignition, IgnitionKind, IgnitionStatus, Line, Moment, SparkOut, TfiParams};
use crate::periph::STATES_PER_SECOND;
use std::ops::{Index, IndexMut};

const SPS: f64 = STATES_PER_SECOND as f64;

/// Physics step: 1 ms of emulated time.
pub const STEP_STATES: u64 = 5_000;

/// Exhaust delay line length, in steps (1 ms each).
const EXH_RING: usize = 1024;

/// Firings the torque model keeps (it uses a quarter of the cylinder count of them).
const RECENT_SPARKS: usize = 4;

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

/// Where the ignition and the injectors are wired (HSI lines and HSO channels). The A9L map is
/// [`IoMap::a9l`]; the sensors' A/D channels are still the [`pins`] constants.
#[derive(Clone, Debug, PartialEq)]
pub struct IoMap {
    /// HSI line of PIP.
    pub pip_hsi: u8,
    /// HSI line of IDM.
    pub idm_hsi: u8,
    /// HSO channel of the module's spark output (SPOUT, or SAW for EDIS).
    pub spark_hso: u8,
    /// HSO channel of each injector, by injector number from 1. The fuel side: on A9L it stays
    /// eight injectors whatever ignition geometry is chosen.
    pub inj_hso: Vec<u8>,
    /// Bank (from 0) each injector feeds, in `inj_hso` order. The fuel side's banks, which feed
    /// the EGO sensors, are the strategy's and do not follow the ignition geometry: a synthetic
    /// EDIS-4 or EDIS-6 on A9L keeps the V8's two banks of four.
    pub inj_bank: Vec<u8>,
}

impl IoMap {
    /// A9L (research engine-sim-a9l.md §5.2): PIP HSI0, IDM HSI7, SPOUT (and the EDIS SAW) HSO5,
    /// injectors for cylinders 1-8 on HSO 6, 7, 0, 1, 4, 2, 3, 8.
    pub fn a9l() -> IoMap {
        let inj_bank = EngineGeometry::v8_a9l().bank_of;
        IoMap { pip_hsi: pins::PIP, idm_hsi: pins::IDM, spark_hso: pins::SPOUT, inj_hso: pins::INJ.to_vec(), inj_bank }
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

/// A9L pin and channel assignments (listing header; research §0, §5.2, §6.0).
pub mod pins {
    pub const PIP: u8 = 0;
    pub const BP: u8 = 2;
    pub const VSS: u8 = 6;
    pub const IDM: u8 = 7;
    /// HSI pins the engine drives.
    pub const OWNED: u8 = 1 << PIP | 1 << BP | 1 << VSS | 1 << IDM;

    /// HSO channel of SPOUT.
    pub const SPOUT: u8 = 5;
    /// HSO channel of the injector for cylinders 1-8.
    pub const INJ: [u8; 8] = [6, 7, 0, 1, 4, 2, 3, 8];

    /// A/D channels.
    pub const TAR: usize = 0x0;
    pub const VCAL: usize = 0x1;
    pub const VPWR: usize = 0x2;
    pub const SCCS: usize = 0x4;
    pub const EGO2: usize = 0x5;
    pub const MAF: usize = 0x6;
    pub const TP: usize = 0x7;
    pub const ECT: usize = 0x8;
    pub const ACT: usize = 0x9;
    pub const NDS: usize = 0xA;
    pub const EGO1: usize = 0xB;
    pub const EVP: usize = 0xC;
    /// A/D channels the engine drives (0-C; OCC on 3 comes from the A9L bench model).
    pub const OWNED_AD: u16 = 0x1FFF;

    /// LSO bits.
    pub const LSO_EVR: u8 = 2;
    pub const LSO_ISC: u8 = 3;
}

/// ECT/ACT thermistor curve: (A/D counts / 4, temperature in 2 °F units). The A9L function at
/// 0x8DB0, which reads the high byte of the raw word (counts / 4). FACT (ROM bytes).
pub const THERMISTOR: [(u8, i8); 10] =
    [(255, -20), (232, -20), (224, -5), (209, 10), (184, 23), (73, 67), (37, 90), (20, 111), (13, 127), (0, 127)];

/// MAF transfer: (Vmaf, airflow in ROM units), X descending. The A9L function at 0x8DE2.
/// Vmaf = MAF_raw × 0x2800 / VCAL_raw, i.e. A/D counts × 20 when VCAL reads 512. FACT (ROM bytes).
pub const MAF_CURVE: [(u16, u16); 27] = [
    (65535, 2637),
    (19530, 2637),
    (18199, 2195),
    (17109, 1881),
    (15917, 1577),
    (14516, 1260),
    (13742, 1097),
    (12898, 933),
    (11919, 768),
    (11035, 637),
    (10576, 576),
    (10035, 509),
    (9486, 449),
    (8823, 379),
    (8147, 316),
    (7741, 285),
    (7385, 260),
    (6926, 230),
    (6447, 197),
    (6013, 171),
    (5411, 141),
    (4841, 116),
    (4469, 103),
    (3621, 75),
    (3072, 59),
    (2339, 43),
    (0, 43),
];

/// A/D counts that the A9L thermistor function reads back as `temp_f`.
/// Clamped to the table's ends (-40 °F and 254 °F).
pub fn thermistor_counts(temp_f: f64) -> u16 {
    let y = temp_f / 2.0;
    for w in THERMISTOR.windows(2) {
        let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
        if y1 > y0 && y >= y0 && y <= y1 {
            let x = x0 + (y - y0) * (x1 - x0) / (y1 - y0);
            // The ROM looks up floor(counts / 4); aim at the middle of that bin.
            return (x * 4.0 + 2.0).round().clamp(0.0, 1023.0) as u16;
        }
    }
    if y < THERMISTOR[1].1 as f64 { THERMISTOR[1].0 as u16 * 4 } else { THERMISTOR[8].0 as u16 * 4 }
}

/// A/D counts that the A9L MAF function reads back as `units` (ROM airflow units), with VCAL at
/// 512 counts. Below the table (no flow) this is the sensor's zero-flow output, 0.57 V.
pub fn maf_counts(units: f64) -> u16 {
    for w in MAF_CURVE.windows(2) {
        let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
        if y0 > y1 && units <= y0 && units >= y1 {
            let x = x1 + (units - y1) * (x0 - x1) / (y0 - y1);
            return (x / 20.0).round().clamp(0.0, 1023.0) as u16;
        }
    }
    if units < 43.0 { 117 } else { 977 }
}

/// Injector offset (dead time) against battery voltage: (volts × 16, offset in 31.25 µs units),
/// X descending. The A9L function at 0x9B30 (Pwofs; research engine-sim-a9l.md §5.3). FACT
/// (ROM bytes). Used as the plant injector's real dead time: INFERENCE that the calibration
/// matches the stock injector.
pub const INJ_OFFSET: [(u8, u8); 12] =
    [(255, 29), (224, 29), (208, 32), (192, 37), (176, 45), (160, 54), (144, 65), (128, 83), (112, 113), (96, 177), (88, 240), (0, 240)];

/// Injector dead time at `vbat` volts, seconds.
pub fn injector_dead_time(vbat: f64) -> f64 {
    let x = (vbat * 16.0).clamp(0.0, 255.0);
    for w in INJ_OFFSET.windows(2) {
        let ((x0, y0), (x1, y1)) = ((w[0].0 as f64, w[0].1 as f64), (w[1].0 as f64, w[1].1 as f64));
        if x <= x0 && x >= x1 {
            return (y1 + (x - x1) * (y0 - y1) / (x0 - x1)) * 31.25e-6;
        }
    }
    240.0 * 31.25e-6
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
fn landed_advance(crank: &Crank, g: &EngineGeometry, state: u64, cyl: u8) -> Option<f64> {
    let p = g.firing_order.iter().position(|&c| c == cyl)? as f64;
    let theta = crank.angle_at(state);
    let first = p * g.event_deg();
    let tdc = first + 720.0 * ((theta - first) / 720.0).round();
    Some(tdc - theta)
}

/// The A9L calibration bytes that choose its ignition. FACT (A9L listing; research
/// `09-calibrations/ignition-by-strategy.md`): Hphidres 0x9449 non-zero selects the EDIS
/// ("high data rate electronic spark") path, which sends SAW = 1540 − 25.6 × Saftot on HSO 5;
/// PIPsC 0x9E61 is PIPs per engine cycle (8 on the stock V8; 4 or 6 make the same SAW come out
/// at 2 or 3 PIPs per revolution).
pub mod a9l_cal {
    pub const HPHIDRES: u16 = 0x9449;
    pub const PIPSC: u16 = 0x9E61;
}

/// Which ignition module the engine has: as the calibration says (`Auto`), or forced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IgnitionChoice {
    /// A9L: EDIS-N when Hphidres (0x9449) is set, with N = PIPsC (0x9E61), else TFI.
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
    /// Hphidres and PIPsC as read, when the calibration is read.
    pub hphidres: Option<u8>,
    pub pipsc: Option<u8>,
    /// PIPsC was not 4, 6 or 8, so 8 was used.
    pub pipsc_ignored: bool,
    /// The kind the calibration asks for, as read at the latest step (`None` before the first).
    pub calibration: Option<IgnitionKind>,
}

/// Vehicle and engine constants. Defaults: A9L in a 1989-93 Mustang 5.0.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// Cylinders, firing order, banks and displacement. The PIP rate is one pulse per cylinder
    /// event: [`EngineGeometry::pips_per_rev`] (4 on the A9L V8; FACT, PIPsC = 8 per 720°).
    pub geometry: EngineGeometry,
    /// Where the ignition and injectors are wired.
    pub io: IoMap,
    /// The TFI module (PIP shape, LOS threshold, IDM pulse).
    pub tfi: TfiParams,
    /// Choose the ignition from the A9L calibration bytes ([`a9l_cal`]) under
    /// [`IgnitionChoice::Auto`]. Off: TFI on the configured geometry.
    pub ignition_from_a9l_calibration: bool,
    /// Highest RPM the crank signal is allowed to reach. The ROM ignores PIP periods shorter
    /// than 2.306 ms (6503 RPM).
    pub max_rpm: f64,
    /// Starter speed.
    pub crank_rpm: f64,
    /// Volumetric efficiency at full manifold pressure. INFERENCE (generic).
    pub ve: f64,
    /// Intake manifold volume (plenum and runners), litres. INFERENCE.
    pub manifold_l: f64,
    /// kg/h per ROM MAF unit: 0.3168 (0.011642 lb/min), Cloud's figure. FACT chain, physical unit
    /// INFERENCE (strong): research `a9l-tables-and-idle.md` §4.1, where Load 1.0 is a full
    /// cylinder of standard air and every fuel-chain constant is a power of two at this scale.
    /// With the module's two-slope injector model, open-loop λ from the delivered fuel then
    /// matches the commanded Lambse (tests/engine_a9l.rs).
    pub maf_kgh_per_unit: f64,
    /// Heat capacity of the engine and the coolant around it, J/K. INFERENCE (~70 kJ/K gives a
    /// 10-15 minute warm-up at idle).
    pub heat_capacity: f64,
    /// Thermostat starts to open / is fully open, °C (Ford 192 °F thermostat).
    pub thermostat_open_c: f64,
    pub thermostat_full_c: f64,
    /// Road speed per VSS pulse frequency, MPH/Hz. INFERENCE (8.8 MPH format): 0.9.
    pub vss_mph_per_hz: f64,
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
    /// Cold fuel that does not burn (wets the port and cylinder walls, or leaves as unburned
    /// hydrocarbons): this fraction at `cold_fuel_ref_c`, falling linearly to none at
    /// `warm_fuel_c` (°C, coolant). It is why a cold engine needs the rich mixture the module
    /// commands. INFERENCE: sized so the module's cold enrichment (Lambse about 0.65 at -7 °C and
    /// 0.76 at 20 °C, at 1000 RPM) burns at about λ 0.93-0.96.
    pub cold_fuel_loss: f64,
    pub cold_fuel_ref_c: f64,
    pub warm_fuel_c: f64,
    /// Combustion torque per gram of air per engine cycle at best spark and λ 0.9, N·m.
    /// INFERENCE: fuel energy (43 MJ/kg at 14.7:1) at 38 % indicated efficiency over 4π rad.
    pub torque_per_gram: f64,
    /// Friction mean effective pressure: a + b × kRPM, bar; pumping adds (1 − MAP/baro) bar.
    pub fmep_bar: (f64, f64),
    /// Engine, flywheel and clutch inertia, kg·m².
    pub inertia: f64,
    /// Below this the engine stalls.
    pub stall_rpm: f64,
    /// Gear ratios (Borg-Warner T5) and final drive.
    pub gears: [f64; 5],
    pub final_drive: f64,
    pub wheel_radius_m: f64,
    pub mass_kg: f64,
    /// Drag area Cd × A, m², and rolling resistance coefficient.
    pub cda: f64,
    pub crr: f64,
}

impl EngineConfig {
    /// Fuel delivered by an injector held open `secs` beyond its dead time, g.
    pub fn injector_grams(&self, secs: f64) -> f64 {
        let t_bp = self.injector_breakpoint_g / self.injector_low_gps;
        if secs <= t_bp { secs * self.injector_low_gps } else { self.injector_breakpoint_g + (secs - t_bp) * self.injector_gps }
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            geometry: EngineGeometry::v8_a9l(),
            io: IoMap::a9l(),
            tfi: TfiParams::default(),
            ignition_from_a9l_calibration: true,
            max_rpm: 6400.0,
            crank_rpm: 200.0,
            ve: 0.8,
            manifold_l: 4.0,
            maf_kgh_per_unit: 0.3168,
            heat_capacity: 70_000.0,
            thermostat_open_c: 89.0,
            thermostat_full_c: 100.0,
            vss_mph_per_hz: 0.9,
            baro_kpa: 101.3,
            vbat_rest: 12.4,
            vbat_crank: 10.5,
            vbat_charging: 14.2,
            tp_closed: 176,
            tp_wot: 900,
            injector_low_gps: 3.289,
            injector_gps: 2.475,
            injector_breakpoint_g: 3.447e-3,
            stoich: 14.64,
            ego_inverted: true,
            air_injection: 0.35,
            ego_warmup_s: 15.0,
            cold_fuel_loss: 0.3,
            cold_fuel_ref_c: -7.0,
            warm_fuel_c: 80.0,
            torque_per_gram: 88.0,
            fmep_bar: (0.97, 0.15),
            inertia: 0.25,
            stall_rpm: 400.0,
            gears: [2.95, 1.94, 1.34, 1.00, 0.63],
            final_drive: 2.73,
            wheel_radius_m: 0.316,
            mass_kg: 1550.0,
            cda: 0.72,
            crr: 0.012,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineMode {
    /// Key on, engine stopped: no PIP.
    Off,
    /// Starter turning the engine at `crank_rpm`. With `auto_start`, it becomes `Run` once the
    /// module has fired injectors and spark for at least half a second.
    Crank,
    /// Running. RPM comes from the torque balance (air, spark and fuel from the module against
    /// friction, pumping and the vehicle), or is held at the target with `hold_rpm`.
    Run,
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

/// What the user sets.
#[derive(Clone, Debug)]
pub struct EngineControls {
    pub mode: EngineMode,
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
    /// and engages fully once the engine can pull. NDS reads "in gear" when engaged.
    pub gear: u8,
    /// Brake pedal, 0-1.
    pub brake: f64,
    /// Multiplies the thermal model's time (warm-up, cool-down) to save waiting.
    pub warmup_rate: f64,
    /// Make cylinder 1's PIP narrow (35 %). Without it the module never synchronises fuel.
    pub signature_pip: bool,
    /// Crank becomes Run by itself once fuel and spark arrive (injector pulses and coil
    /// firings).
    pub auto_start: bool,
    /// Ignition fault switches (spark output disconnected, open coils).
    pub faults: Faults,
    /// The ignition module: from the calibration, or forced.
    pub ignition: IgnitionChoice,
}

impl Default for EngineControls {
    fn default() -> Self {
        EngineControls {
            mode: EngineMode::Off,
            rpm: 700.0,
            throttle: 0.0,
            ambient_c: 20.0,
            hold_rpm: false,
            mph: 0.0,
            gear: 0,
            brake: 0.0,
            warmup_rate: 1.0,
            signature_pip: true,
            auto_start: true,
            faults: Faults::default(),
            ignition: IgnitionChoice::Auto,
        }
    }
}

/// The simulated engine's physical state.
#[derive(Clone, Debug)]
pub struct EngineState {
    pub rpm: f64,
    pub ect_c: f64,
    pub act_c: f64,
    /// Manifold pressure / barometric pressure.
    pub map_ratio: f64,
    /// Air through the MAF meter, kg/h. Leads the cylinders' air while the manifold fills or
    /// empties.
    pub airflow_kgh: f64,
    /// Air into the cylinders, kg/h.
    pub cyl_air_kgh: f64,
    pub vbat: f64,
    /// Seconds in the current Crank or Run mode.
    pub mode_s: f64,
    /// Thermostat opening, 0-1.
    pub thermostat: f64,
    /// Air/fuel ratio relative to stoichiometric in each bank's cylinders (on the V8,
    /// cylinders 1-4 and 5-8), from the fuel the injectors delivered less what a cold engine
    /// fails to burn (`EngineConfig::cold_fuel_loss`). Above 1 is lean. 0 when not measured.
    pub lambda: PerBank,
    /// λ seen by each bank's EGO sensor: after the exhaust delay and any injected air.
    pub lambda_exh: PerBank,
    /// EGO sensor output per bank, volts (EGO1 = bank 1, EGO2 = bank 2; a one-bank engine
    /// feeds EGO2 from bank 1).
    pub ego_v: PerBank,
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
    /// The engine stalled (fell below the stall speed while running).
    pub stalled: bool,
}

/// What the simulator measured on the module's outputs.
#[derive(Clone, Debug, Default)]
pub struct EngineOutputs {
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
    /// Latest pulse width per injector (in [`IoMap::inj_hso`] order: cylinders 1-8 on A9L), ms.
    pub inj_pw_ms: Vec<f64>,
    pub inj_pulses: u64,
    /// Injector open time, all cylinders, in the latest step's window (states).
    pub inj_open_states: u64,
    /// Idle-air (LSO 3) and EGR vacuum regulator (LSO 2) duty, averaged over ~0.1 s.
    pub isc_duty: f64,
    pub evr_duty: f64,
}

/// The engine simulator. Includes the A9L bench's OCC and fuel-pump-monitor models.
#[derive(Clone)]
pub struct EngineSim {
    pub cfg: EngineConfig,
    pub ctl: EngineControls,
    pub state: EngineState,
    pub out: EngineOutputs,
    bench: A9lBench,
    /// The ignition module. Chosen at every step from [`EngineControls::ignition`] and the
    /// calibration; a different kind or cylinder count starts the crank over.
    pub ignition: Ignition,
    /// How it was chosen.
    pub ign_source: IgnitionSource,
    /// The crank: its angle, and the PIP clock.
    crank: Crank,
    /// The ignition's latest output (reused buffer).
    ign_out: IgnOut,
    /// Latest firing of each cylinder (machine state, advance), for the torque.
    cyl_spark: Vec<Option<(u64, f64)>>,
    /// The latest firings (machine state, advance), oldest first.
    recent_sparks: std::collections::VecDeque<(u64, f64)>,
    /// The state of the last `update`, to notice a rebuilt CPU (states going backwards).
    last_state: u64,
    next_step: u64,
    /// The state of the current physics step.
    step_state: u64,
    /// Bookkeeping for output measurement.
    seen_clears: [u64; 10],
    seen_high: [u64; 10],
    fuel_since_crank: u64,
    sparks_since_crank: u64,
    lso_last: u8,
    lso_since: u64,
    lso_high: [u64; 8],
    vss_half: u64,
    attached: bool,
    /// Fuel per engine cycle per bank (g), from each injector's latest pulse.
    fuel_step: PerBank,
    /// BIDI output latch at the last step (AM1 = bit 3, AM2 = bit 4).
    bidi: u8,
    /// Vehicle speed, m/s.
    speed_ms: f64,
    /// Smoothed fuel mass flow per bank, g/s.
    fuel_bank_gps: PerBank,
    /// λ per bank per step, for the exhaust transport delay (newest at `exh_head`).
    exh_ring: Vec<PerBank>,
    exh_head: usize,
}

impl EngineSim {
    pub fn new(cfg: EngineConfig) -> EngineSim {
        let ambient = EngineControls::default().ambient_c;
        let banks = cfg.io.fuel_banks();
        let cylinders = cfg.geometry.cylinders() as usize;
        let injectors = cfg.io.inj_hso.len();
        EngineSim {
            state: EngineState {
                rpm: 0.0,
                ect_c: ambient,
                act_c: ambient,
                map_ratio: 1.0,
                airflow_kgh: 0.0,
                cyl_air_kgh: 0.0,
                vbat: cfg.vbat_rest,
                mode_s: 0.0,
                thermostat: 0.0,
                lambda: PerBank::new(banks),
                lambda_exh: PerBank::new(banks),
                ego_v: PerBank::new(banks),
                fuel_gps: 0.0,
                ego_hot_s: 0.0,
                mph: 0.0,
                torque_nm: 0.0,
                clutch: 0.0,
                stalled: false,
            },
            ignition: Ignition::new(IgnitionKind::Tfi, cfg.tfi),
            ign_source: IgnitionSource::default(),
            crank: Crank::new(),
            ign_out: IgnOut::default(),
            cyl_spark: vec![None; cylinders],
            recent_sparks: std::collections::VecDeque::with_capacity(RECENT_SPARKS + 1),
            cfg,
            ctl: EngineControls::default(),
            out: EngineOutputs { inj_pw_ms: vec![0.0; injectors], ..EngineOutputs::default() },
            bench: A9lBench::new(),
            last_state: 0,
            next_step: 0,
            step_state: 0,
            seen_clears: [0; 10],
            seen_high: [0; 10],
            fuel_since_crank: 0,
            sparks_since_crank: 0,
            lso_last: 0,
            lso_since: 0,
            lso_high: [0; 8],
            vss_half: 0,
            attached: false,
            fuel_step: PerBank::new(banks),
            bidi: 0,
            speed_ms: 0.0,
            fuel_bank_gps: PerBank::new(banks),
            exh_ring: vec![PerBank::new(banks); EXH_RING],
            exh_head: 0,
        }
    }

    /// The A9L engine (1989-93 Mustang 5.0).
    pub fn a9l() -> EngineSim {
        EngineSim::new(EngineConfig::default())
    }

    /// Set the engine and its sensors to `c` everywhere (a cold start at a given temperature, or
    /// a hot restart).
    pub fn set_temperature(&mut self, c: f64) {
        self.state.ect_c = c;
        self.state.act_c = c;
    }

    /// Key off: the engine stops at once and the module loses power at the same moment, so call
    /// this together with a key cycle or reset (temperatures are kept; the next `update` takes
    /// the pins over again). To stop or stall the engine with the module still powered, set
    /// `ctl.mode = EngineMode::Off`: the engine spins down, as a real one does. Stopping PIP
    /// dead at speed with the module powered is what A9L logs as code 14 (PIP erratic).
    pub fn key_off(&mut self, cpu: &mut Cpu) {
        self.ctl.mode = EngineMode::Off;
        self.state.rpm = 0.0;
        self.state.mode_s = 0.0;
        cpu.bus.periph.clear_hsi_schedule(pins::OWNED);
        self.attached = false;
    }

    /// Take over the pins: stop any generator on PIP and IDM, start BP, and line the
    /// bookkeeping up with the CPU's current counters.
    fn attach(&mut self, cpu: &mut Cpu) {
        let p = &mut cpu.bus.periph;
        let now = p.states;
        for pin in [self.cfg.io.pip_hsi, self.cfg.io.idm_hsi, pins::VSS] {
            p.set_hsi_square_wave(pin, 0);
        }
        p.clear_hsi_schedule(pins::OWNED);
        if p.hsi_square_wave(pins::BP) != A9L_BP_HALF_PERIOD {
            p.set_hsi_square_wave(pins::BP, A9L_BP_HALF_PERIOD);
        }
        self.vss_half = 0;
        self.last_state = now;
        self.next_step = now;
        self.crank.drop_pending();
        self.step_state = now;
        self.ignition.attach(&p.hso_records[self.cfg.io.spark_hso as usize]);
        for ch in 0..10 {
            self.seen_clears[ch] = p.hso_records[ch].clears;
            self.seen_high[ch] = p.hso_records[ch].high_states;
        }
        self.lso_last = p.lso;
        self.lso_since = now;
        self.lso_high = [0; 8];
        self.attached = true;
    }

    /// The ignition the controls and the calibration ask for; a change replaces the module and,
    /// with a different cylinder count, the geometry (the fuel side stays the A9L's eight
    /// injectors: a synthetic EDIS-4 or EDIS-6 on A9L checks spark only).
    fn select_ignition(&mut self, cpu: &mut Cpu) {
        let current = self.cfg.geometry.cylinders();
        let (hph, pipsc, cal_cyl, cal_kind) = self.read_calibration(cpu);
        let kind = self.ctl.ignition.kind().unwrap_or(cal_kind);
        let cylinders = match kind {
            IgnitionKind::Edis(v) => v.cylinders(),
            IgnitionKind::Tfi => cal_cyl,
        };
        self.ign_source = IgnitionSource {
            from_calibration: self.ctl.ignition == IgnitionChoice::Auto,
            hphidres: hph,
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
            p.clear_hsi_schedule(1 << self.cfg.io.pip_hsi | 1 << self.cfg.io.idm_hsi);
        }
        self.ignition = Ignition::new(kind, self.cfg.tfi);
        self.ignition.attach(&p.hso_records[self.cfg.io.spark_hso as usize]);
        self.cyl_spark = vec![None; self.cfg.geometry.cylinders() as usize];
        self.recent_sparks.clear();
    }

    /// Hphidres and PIPsC (when the calibration is read), the cylinder count PIPsC gives, and
    /// the ignition kind they ask for.
    fn read_calibration(&self, cpu: &Cpu) -> (Option<u8>, Option<u8>, u8, IgnitionKind) {
        let (hph, pipsc) = if self.cfg.ignition_from_a9l_calibration {
            (Some(cpu.bus.peek8(a9l_cal::HPHIDRES)), Some(cpu.bus.peek8(a9l_cal::PIPSC)))
        } else {
            (None, None)
        };
        let cal_cyl = match pipsc {
            Some(n @ (4 | 6 | 8)) => n,
            Some(_) => 8,
            None => self.cfg.geometry.cylinders(),
        };
        let cal_kind = match (hph, EdisVariant::from_cylinders(cal_cyl)) {
            (Some(h), Some(v)) if h != 0 => IgnitionKind::Edis(v),
            _ => IgnitionKind::Tfi,
        };
        (hph, pipsc, cal_cyl, cal_kind)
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

    /// The ignition `choice` gives: the forced kind, or under `Auto` the calibration's as read at
    /// the latest step (the module fitted now, before the first step). The module itself is
    /// swapped at the next step, so this is what a fault switch set now will act on.
    pub fn ignition_kind_for(&self, choice: IgnitionChoice) -> IgnitionKind {
        choice.kind().or(self.ign_source.calibration).unwrap_or(self.ignition.kind())
    }

    fn step(&mut self, cpu: &mut Cpu, now: u64) {
        self.select_ignition(cpu);
        let dt = STEP_STATES as f64 / SPS;
        self.next_step = now + STEP_STATES;
        self.measure(cpu, now, dt);
        self.run_mode(dt);
        self.step_state = now;
        self.schedule_crank(cpu, now, now + STEP_STATES);
        self.physics(dt);
        self.drive_inputs(cpu);
    }

    fn run_mode(&mut self, dt: f64) {
        let s = &mut self.state;
        s.mode_s += dt;
        if self.ctl.mode == EngineMode::Crank {
            let fired = self.fuel_since_crank > 0 && self.sparks_since_crank > 0;
            s.stalled = false;
            if self.ctl.auto_start && fired && s.mode_s >= 0.5 {
                self.ctl.mode = EngineMode::Run;
                s.mode_s = 0.0;
                s.stalled = false;
            }
        } else {
            self.fuel_since_crank = 0;
            self.sparks_since_crank = 0;
        }
        if self.ctl.mode == EngineMode::Crank {
            // The starter turns the engine at its own speed.
            s.rpm = s.rpm.max(self.cfg.crank_rpm);
        } else if self.ctl.hold_rpm {
            // Dyno: RPM follows the target at about 3,000 RPM/s; Off spins down the same way.
            let target = if self.ctl.mode == EngineMode::Run { self.ctl.rpm.clamp(0.0, self.cfg.max_rpm) } else { 0.0 };
            let rate = 3_000.0 * dt;
            s.rpm += (target - s.rpm).clamp(-rate, rate);
            if s.rpm < 1.0 {
                s.rpm = 0.0;
            }
        }
        // Otherwise `physics` integrates the torque balance.
    }

    /// The ignition's PIP edges and firings for the window to `end`. Each edge is scheduled
    /// exactly once; if RPM changes before one is due, the time left to it is rescaled, so the
    /// crank angle stays continuous.
    fn schedule_crank(&mut self, cpu: &mut Cpu, now: u64, end: u64) {
        let shape = self.ignition.shape(self.ctl.signature_pip);
        let g = &self.cfg.geometry;
        self.ign_out.edges.clear();
        self.ign_out.sparks.clear();
        match self.crank.begin(now, end, self.state.rpm, g, &shape) {
            Some(w) => self.ignition.schedule(&mut self.crank, &w, g, &shape, self.ctl.faults, &mut self.ign_out),
            None => self.ignition.idle(now, end, &mut self.ign_out),
        }
        self.apply_ignition(cpu);
    }

    /// Puts the ignition's output into the machine (PIP and IDM edges) and the engine (firings).
    fn apply_ignition(&mut self, cpu: &mut Cpu) {
        let p = &mut cpu.bus.periph;
        for &(at, line, level) in &self.ign_out.edges {
            let pin = match line {
                Line::Pip => self.cfg.io.pip_hsi,
                Line::Idm => self.cfg.io.idm_hsi,
            };
            p.schedule_hsi_edge(at, pin, level);
        }
        for s in &self.ign_out.sparks {
            self.out.sparks += 1;
            self.sparks_since_crank += 1;
            self.out.spark_adv = Some(s.adv_deg);
            self.out.spark_landed = landed_advance(&self.crank, &self.cfg.geometry, s.state, s.cyl);
            if let Some(slot) = self.cyl_spark.get_mut(s.cyl as usize - 1) {
                *slot = Some((s.state, s.adv_deg));
            }
            if self.recent_sparks.len() == RECENT_SPARKS {
                self.recent_sparks.pop_front();
            }
            self.recent_sparks.push_back((s.state, s.adv_deg));
        }
    }

    /// What the ignition is doing.
    pub fn ignition_status(&self) -> IgnitionStatus {
        self.ignition.status()
    }

    /// Spark advance, injector pulses, IDM and output duty cycles since the last step.
    fn measure(&mut self, cpu: &mut Cpu, now: u64, dt: f64) {
        // Spark: the module's spark output, through the ignition module.
        self.ign_out.edges.clear();
        self.ign_out.sparks.clear();
        let ch = self.cfg.io.spark_hso as usize;
        let p = &cpu.bus.periph;
        let so = SparkOut { record: &p.hso_records[ch], edges: &p.hso_edges[ch] };
        let m = Moment { now, rpm: self.state.rpm, faults: self.ctl.faults };
        self.ignition.measure(so, &self.crank, &self.cfg.geometry, m, &mut self.ign_out);
        self.apply_ignition(cpu);
        let p = &mut cpu.bus.periph;
        // Injectors: the latest pulse of each injector. Fuel per engine cycle is taken from
        // each injector's latest pulse (open time less the dead time, at the injector's static
        // flow), or nothing if it has had no pulse for one and a half cycles (fuel cut).
        // Each injector feeds its bank on the fuel side (`IoMap::inj_bank`), whatever ignition
        // geometry is fitted.
        let dead = injector_dead_time(self.state.vbat);
        let cycle = if self.state.rpm > 0.0 { 120.0 / self.state.rpm * SPS } else { f64::MAX };
        let mut open = 0;
        self.fuel_step = PerBank::new(self.cfg.io.fuel_banks());
        for (cyl, &ch) in self.cfg.io.inj_hso.iter().enumerate() {
            let bank = self.cfg.io.injector_bank(cyl);
            let r = p.hso_records[ch as usize];
            let ch = ch as usize;
            let pulses = r.clears - self.seen_clears[ch];
            if pulses != 0 {
                self.out.inj_pulses += pulses;
                self.seen_clears[ch] = r.clears;
                self.out.inj_pw_ms[cyl] = r.last_clear.saturating_sub(r.last_set) as f64 / SPS * 1e3;
            }
            open += r.high_states - self.seen_high[ch];
            self.seen_high[ch] = r.high_states;
            let recent = r.clears > 0 && (now.saturating_sub(r.last_clear) as f64) < 1.5 * cycle;
            if recent {
                let grams = self.cfg.injector_grams((self.out.inj_pw_ms[cyl] * 1e-3 - dead).max(0.0));
                self.fuel_step[bank] += grams; // per engine cycle
            }
        }
        self.out.inj_open_states = open;
        self.fuel_since_crank += open;
        self.bidi = p.bidir_out;
        // LSO duty cycles over the step, then smoothed (tau 0.1 s).
        self.lso_account(now, p.lso);
        let k = (dt / 0.1).min(1.0);
        let duty = |bit: u8, high: &mut [u64; 8]| {
            let d = high[bit as usize] as f64 / STEP_STATES as f64;
            high[bit as usize] = 0;
            d.min(1.0)
        };
        let isc = duty(pins::LSO_ISC, &mut self.lso_high);
        let evr = duty(pins::LSO_EVR, &mut self.lso_high);
        self.lso_high = [0; 8];
        self.out.isc_duty += (isc - self.out.isc_duty) * k;
        self.out.evr_duty += (evr - self.out.evr_duty) * k;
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

    fn physics(&mut self, dt: f64) {
        let cfg = &self.cfg;
        let ctl = &self.ctl;
        let s = &mut self.state;
        let running = s.rpm > 0.0;

        // Air. INFERENCE: the manifold is a divider between the inlet openings (throttle, idle
        // bypass, leakage) and the engine's pumping; constants give about 0.3 bar at idle.
        // The idle bypass valve can take a warm engine in neutral from about 600 to over 2,000
        // RPM (A9L's KOER asks for 1600), with idle near 30 % duty.
        //
        // Manifold filling: pressure moves towards that balance with the time the engine takes to
        // pump the manifold's volume (about 0.2 s at idle, 0.03 s at 5000 RPM). The cylinders get
        // air at manifold pressure; the MAF meter also sees the air that fills the manifold, so
        // it overshoots on a tip-in, which the module's own filter (Archfg) allows for.
        let area = 0.01 + 0.10 * self.out.isc_duty + 2.0 * ctl.throttle.clamp(0.0, 1.0).powf(1.5);
        let rho = cfg.baro_kpa * 1000.0 / (287.05 * (s.act_c + 273.15));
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

        // Fuel and mixture per bank: grams per engine cycle (720°) times cycles per second.
        let cycle_s = if running { 120.0 / s.rpm } else { 0.2 };
        let banks = cfg.io.fuel_banks();
        if self.fuel_bank_gps.len() != banks {
            self.fuel_bank_gps = PerBank::new(banks);
            s.lambda = PerBank::new(banks);
            s.lambda_exh = PerBank::new(banks);
            s.ego_v = PerBank::new(banks);
        }
        for b in 0..banks {
            self.fuel_bank_gps[b] = if running { self.fuel_step.bank_or_last(b) / cycle_s } else { 0.0 };
        }
        s.fuel_gps = self.fuel_bank_gps.iter().sum();
        let air_bank_gps = s.cyl_air_kgh / 3.6 / banks as f64;
        let cold = ((cfg.warm_fuel_c - s.ect_c) / (cfg.warm_fuel_c - cfg.cold_fuel_ref_c)).clamp(0.0, 1.0);
        let burned = 1.0 - cfg.cold_fuel_loss * cold;
        for b in 0..banks {
            s.lambda[b] = if running && self.fuel_bank_gps[b] > 1e-4 {
                (air_bank_gps / (self.fuel_bank_gps[b] * burned * cfg.stoich)).min(4.0)
            } else {
                0.0
            };
        }
        // Exhaust: the mixture reaches the sensors after the exhaust stroke and the pipe
        // (INFERENCE: 40 ms plus one engine cycle). Thermactor air added upstream (AM1 and AM2
        // both on, research §8.2) leans what the sensors see.
        self.exh_head = (self.exh_head + 1) % EXH_RING;
        self.exh_ring[self.exh_head] = s.lambda;
        let delay = ((0.04 + cycle_s) / dt).round().min((EXH_RING - 1) as f64) as usize;
        let seen = self.exh_ring[(self.exh_head + EXH_RING - delay) % EXH_RING];
        let upstream_air = self.bidi >> 3 & 1 == 1 && self.bidi >> 4 & 1 == 1;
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

        // Torque and motion (not while cranking or on the dyno).
        let now = self.step_state;
        let lam = s.lambda.mean();
        let air_g_cycle = s.cyl_air_kgh / 3.6 * 120.0 / s.rpm.max(50.0);
        // Spark: MBT about 25° at full load, 40° at high vacuum; efficiency falls off either side.
        // Each firing counts at its own advance: the efficiency is the mean over the latest
        // firings (a quarter of the cylinders, at least one), times the share of cylinders that
        // fired in the last one and a half engine cycles (an open coil or a missed spark loses its
        // cylinders). Nothing burns once no cylinder has fired for 0.1 s or one and a half
        // cylinder events, whichever is longer. With every cylinder firing at one advance this is
        // the mean-value figure for that advance.
        let mbt = 25.0 + 15.0 * (1.0 - s.map_ratio);
        let n_cyl = self.cyl_spark.len().max(1);
        let cycle_states = if running { 120.0 / s.rpm * SPS } else { 0.0 };
        let fresh = (1.5 * cycle_states).max(0.1 * SPS) as u64;
        let any_recent = (0.1 * SPS).max(1.5 * cycle_states / n_cyl as f64) as u64;
        let fired = self.cyl_spark.iter().flatten().filter(|&&(t, _)| now.saturating_sub(t) < fresh).count();
        let m = (n_cyl / 4).clamp(1, RECENT_SPARKS);
        let recent: Vec<(u64, f64)> = self.recent_sparks.iter().rev().take(m).copied().collect();
        let f_spark = match recent.first() {
            Some(&(t, _)) if now.saturating_sub(t) < any_recent => {
                let f: f64 = recent.iter().map(|&(_, a)| (1.0 - ((a - mbt) / 40.0).powi(2)).clamp(0.1, 1.0)).sum::<f64>() / recent.len() as f64;
                f * fired as f64 / n_cyl as f64
            }
            _ => 0.0,
        };
        // Mixture: best near λ 0.9, misfire beyond 1.6 or below 0.5 (and nothing with no fuel).
        let f_lambda = if (0.5..1.6).contains(&lam) { (1.0 - 1.2 * (lam - 0.9).powi(2)).max(0.0) } else { 0.0 };
        let firing = ctl.mode == EngineMode::Run;
        let combustion = if firing { cfg.torque_per_gram * air_g_cycle * f_spark * f_lambda } else { 0.0 };
        let loss_bar = cfg.fmep_bar.0 + cfg.fmep_bar.1 * s.rpm / 1000.0 + (1.0 - s.map_ratio);
        let loss = if s.rpm > 0.0 { loss_bar * 1e5 * cfg.geometry.displacement_l * 1e-3 / (4.0 * std::f64::consts::PI) } else { 0.0 };
        s.torque_nm = combustion - loss;
        let free = ctl.mode != EngineMode::Crank && !ctl.hold_rpm;
        let w_e = s.rpm * std::f64::consts::PI / 30.0;
        let gear = ctl.gear.min(5) as usize;
        let ratio = if gear > 0 { cfg.gears[gear - 1] * cfg.final_drive } else { 0.0 };
        // The driver's clutch: slips on take-off to keep the engine above ~900 RPM, then engages.
        if gear == 0 || !free {
            s.clutch = 0.0;
        } else {
            let slip = w_e - self.speed_ms / cfg.wheel_radius_m * ratio;
            let rate = if s.rpm < 900.0 && slip > 20.0 { -2.0 } else { 1.0 };
            s.clutch = (s.clutch + rate * dt).clamp(0.0, 1.0);
        }
        let w_wheel_e = self.speed_ms / cfg.wheel_radius_m * ratio;
        let t_clutch = if ratio > 0.0 { (30.0 * (w_e - w_wheel_e)).clamp(-600.0 * s.clutch, 600.0 * s.clutch) } else { 0.0 };
        if free {
            // The starter helps for the first moments after the engine catches.
            let starter = if firing && s.mode_s < 0.8 && s.rpm < 500.0 { 80.0 } else { 0.0 };
            let w = (w_e + (combustion + starter - loss - t_clutch) / cfg.inertia * dt).max(0.0);
            s.rpm = (w * 30.0 / std::f64::consts::PI).min(cfg.max_rpm);
            if s.rpm < 1.0 && combustion == 0.0 {
                s.rpm = 0.0;
            }
            if firing && s.mode_s > 1.0 && s.rpm < cfg.stall_rpm {
                s.stalled = true;
            }
            // Vehicle: clutch torque through the gearbox against drag, rolling and the brake.
            let v = self.speed_ms;
            let drive = t_clutch * ratio * 0.92 / cfg.wheel_radius_m;
            let moving = v > 0.05;
            let resist = 0.5 * 1.2 * cfg.cda * v * v
                + if moving { cfg.crr * cfg.mass_kg * 9.81 + ctl.brake.clamp(0.0, 1.0) * cfg.mass_kg * 9.81 * 0.9 } else { 0.0 };
            let mut v_new = v + (drive - resist) / cfg.mass_kg * dt;
            if !moving && drive <= 0.0 {
                v_new = 0.0;
            }
            self.speed_ms = v_new.max(0.0);
            s.mph = self.speed_ms * 2.23694;
        } else {
            s.mph = ctl.mph.max(0.0);
            self.speed_ms = s.mph / 2.23694;
        }

        // Coolant. INFERENCE: ~30 % of the fuel's heat reaches the coolant (about 240 W per
        // kg/h of air); the radiator passes heat once the thermostat opens, helped by the
        // engine-driven fan and road speed (about 250 W/K fully open at idle, so the thermostat
        // regulates).
        let tdt = dt * ctl.warmup_rate.max(0.0);
        let amb = ctl.ambient_c;
        let heat_in = if running { 244.0 * s.cyl_air_kgh } else { 0.0 };
        s.thermostat = ((s.ect_c - cfg.thermostat_open_c) / (cfg.thermostat_full_c - cfg.thermostat_open_c)).clamp(0.0, 1.0);
        let kph = s.mph * 1.609;
        let radiator = (150.0 + 0.15 * s.rpm + 15.0 * kph) * (0.03 + 0.97 * s.thermostat);
        let heat_out = (radiator + 12.0) * (s.ect_c - amb);
        s.ect_c += (heat_in - heat_out) / cfg.heat_capacity * tdt;

        // Intake air: ambient plus heat soak, less with more airflow.
        let soak = if running { 0.08 + 0.25 / (1.0 + s.cyl_air_kgh / 15.0) } else { 0.35 };
        let act_target = amb + (s.ect_c - amb).max(0.0) * soak;
        s.act_c += (act_target - s.act_c) * (tdt / 60.0).min(1.0);

        // Battery.
        let v = match ctl.mode {
            EngineMode::Crank => cfg.vbat_crank,
            _ if s.rpm > 500.0 => cfg.vbat_charging,
            _ => cfg.vbat_rest,
        };
        s.vbat += (v - s.vbat) * (dt / 0.3).min(1.0);
        if s.stalled && self.ctl.mode == EngineMode::Run {
            self.ctl.mode = EngineMode::Off;
        }
    }

    fn drive_inputs(&mut self, cpu: &mut Cpu) {
        let s = &self.state;
        let c = &self.cfg;
        let p = &mut cpu.bus.periph;
        let ad = &mut p.ad_inputs;
        ad[pins::TAR] = 700; // FACT: below 654 counts arms acceleration enrichment
        ad[pins::VCAL] = 512; // FACT: the ratiometric reference for MAF and VPWR
        ad[pins::VPWR] = (s.vbat / 0.02737).round().clamp(0.0, 1023.0) as u16;
        ad[pins::SCCS] = 690; // ignored by A9L; "no button"
        ad[pins::MAF] = maf_counts(s.airflow_kgh / c.maf_kgh_per_unit);
        let tp = c.tp_closed as f64 + self.ctl.throttle.clamp(0.0, 1.0) * (c.tp_wot - c.tp_closed) as f64;
        ad[pins::TP] = tp.round() as u16;
        ad[pins::ECT] = thermistor_counts(f_from_c(s.ect_c));
        ad[pins::ACT] = thermistor_counts(f_from_c(s.act_c));
        // NDS: neutral or clutch pressed reads 704 counts, in gear 980 (research §6.7).
        let in_gear = self.ctl.gear > 0 && (self.ctl.hold_rpm || s.clutch > 0.5);
        ad[pins::NDS] = if in_gear { 980 } else { 704 };
        ad[pins::EGO1] = ego_counts(s.ego_v.bank_or_last(0), c.ego_inverted);
        ad[pins::EGO2] = ego_counts(s.ego_v.bank_or_last(1), c.ego_inverted);
        // EVP: closed-valve position, rising with EGR vacuum duty once the valve cracks open.
        // INFERENCE (research §8.3; KOER wants a rise of more than 80 counts as the duty ramps).
        ad[pins::EVP] = (96.0 + 400.0 * (self.out.evr_duty - 0.12).max(0.0)).round().min(900.0) as u16;

        // Road speed.
        let hz = s.mph.max(0.0) / c.vss_mph_per_hz;
        let half = if hz > 0.5 { (SPS / (2.0 * hz)).round() as u64 } else { 0 };
        if half != self.vss_half {
            p.retune_hsi_square_wave(pins::VSS, half);
            self.vss_half = half;
        }
    }
}

impl InputModel for EngineSim {
    fn update(&mut self, cpu: &mut Cpu) {
        let now = cpu.bus.periph.states;
        if !self.attached || now < self.last_state {
            if now < self.last_state {
                // The CPU was rebuilt (power-on reset or a new ROM): the engine stopped.
                self.ctl.mode = EngineMode::Off;
                self.state.rpm = 0.0;
            }
            self.attach(cpu);
        }
        self.last_state = now;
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
        pins::OWNED_AD | self.bench.owned_ad()
    }

    fn owned_hsi(&self) -> u8 {
        pins::OWNED | 1 << self.cfg.io.pip_hsi | 1 << self.cfg.io.idm_hsi
    }
}

/// The A9L strategy's own view of the engine, read from its RAM (research §1-§7). Used to check
/// the simulator against what the module computes, and for display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A9lReadings {
    /// Rpmx4 (0xAE) / 4.
    pub rpm: f64,
    /// Ra1.7.
    pub cranking: bool,
    /// Ra1.2: below 200 RPM (until above 300).
    pub underspeed: bool,
    /// R2E.6: signature PIP seen 8 PIPs apart.
    pub synced: bool,
    /// R2E.7: sequential injection in sync.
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
    /// Clflg (0x210): closed loop.
    pub closed_loop: bool,
    /// Load (0x25C) / 32768: cylinder air charge as a fraction of a full cylinder of standard air
    /// (research `a9l-tables-and-idle.md` §4.1).
    pub load: f64,
    /// Lugtmr (0x145): the load-management spark blend, 0-32 (32 = the LOM table in full).
    pub lugtmr: u8,
}

impl A9lReadings {
    pub fn read(cpu: &Cpu) -> A9lReadings {
        let b = &cpu.bus;
        let ra1 = b.peek8(0xA1);
        let r2e = b.peek8(0x2E);
        A9lReadings {
            rpm: b.peek16(0xAE) as f64 / 4.0,
            cranking: ra1 & 0x80 != 0,
            underspeed: ra1 & 0x04 != 0,
            synced: r2e & 0x40 != 0,
            fuel_in_sync: r2e & 0x80 != 0,
            ect_f: b.peek8(0xB0) as i8 as f64 * 2.0,
            act_f: b.peek8(0xB1) as i8 as f64 * 2.0,
            vbat: b.peek8(0x211) as f64 / 16.0,
            bp_inhg: b.peek8(0x1FE) as f64 / 8.0,
            maf: b.peek16(0x250),
            spark_adv: b.peek16(0x29A) as i16 as f64 / 4.0,
            pw_ms: (2.0 * b.peek16(0x206) as f64 + b.peek16(0x18E) as f64) * 2.4e-3,
            lambse1: b.peek16(0x20A) as f64 / 32768.0,
            closed_loop: b.peek8(0x210) != 0,
            load: b.peek16(0x25C) as f64 / 32768.0,
            lugtmr: b.peek8(0x145),
        }
    }
}

impl A9lReadings {
    /// The readings a dashboard profile names, read from the module's RAM.
    pub fn read_with(p: &crate::ledger::DashboardProfile, cpu: &Cpu) -> A9lReadings {
        use crate::ledger::read_ram;
        A9lReadings {
            rpm: read_ram(&p.rpm, cpu),
            cranking: p.cranking.read_flag(cpu),
            underspeed: p.underspeed.read_flag(cpu),
            synced: p.synced.read_flag(cpu),
            fuel_in_sync: p.fuel_in_sync.read_flag(cpu),
            ect_f: read_ram(&p.ect_f, cpu),
            act_f: read_ram(&p.act_f, cpu),
            vbat: read_ram(&p.vbat, cpu),
            bp_inhg: read_ram(&p.bp_inhg, cpu),
            maf: p.maf.read_raw(cpu) as u16,
            spark_adv: read_ram(&p.spark_adv, cpu),
            pw_ms: read_ram(&p.pw_ms, cpu),
            lambse1: read_ram(&p.lambse1, cpu),
            closed_loop: p.closed_loop.read_flag(cpu),
            load: read_ram(&p.load, cpu),
            lugtmr: p.lugtmr.read_raw(cpu) as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the engine alone (no strategy: a blank ROM that never runs) with only injector
    /// `inj` (from 0) pulsing 3 ms every step, on the dyno at 1500 RPM, under `ignition`.
    /// Returns the fuel per bank per cycle and the plant's bank count.
    fn one_injector(ignition: IgnitionChoice, inj: usize) -> (Vec<f64>, usize) {
        let mut cpu = crate::machine_with_rom(&[0xFF; 0x8000]).unwrap();
        let mut e = EngineSim::new(EngineConfig { ignition_from_a9l_calibration: false, ..EngineConfig::default() });
        e.ctl.ignition = ignition;
        e.ctl.hold_rpm = true;
        e.ctl.rpm = 1500.0;
        e.ctl.mode = EngineMode::Run;
        e.state.rpm = 1500.0;
        let ch = e.cfg.io.inj_hso[inj] as usize;
        for _ in 0..200 {
            let p = &mut cpu.bus.periph;
            p.states += STEP_STATES;
            let r = &mut p.hso_records[ch];
            (r.last_set, r.last_clear) = (p.states - 16_000, p.states - 1_000);
            r.sets += 1;
            r.clears += 1;
            r.high_states += 15_000;
            e.update(&mut cpu);
        }
        (e.fuel_step.as_slice().to_vec(), e.state.lambda.len())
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

    #[test]
    fn thermistor_inverse_reads_back_through_the_rom_table() {
        // Forward lookup as the ROM does it: floor(counts / 4), linear between points.
        let forward = |counts: u16| {
            let x = (counts / 4) as f64;
            for w in THERMISTOR.windows(2) {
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
        for units in [50.0, 100.0, 300.0, 800.0, 2000.0] {
            let counts = maf_counts(units) as f64;
            let x = counts * 20.0;
            let y = MAF_CURVE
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
