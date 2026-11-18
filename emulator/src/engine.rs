//! Engine simulator: the vehicle side of a running engine, as an [`InputModel`].
//!
//! It produces the crank signal (PIP with a signature pulse), ignition feedback (IDM), road
//! speed (VSS), the barometric sensor (BP) and every A/D sensor from a small engine model, and it
//! measures the module's outputs: spark advance and injector pulse widths from the HSO pins, and
//! idle-air and EGR duty from the LSO port.
//!
//! Everything runs on emulated time (machine states), never wall time. The physics steps every
//! [`STEP_STATES`] (1 ms); between steps the per-instruction work is a couple of compares.
//! PIP edges are scheduled once each, from a continuous crank phase, through
//! [`Periph::schedule_hsi_edge`](crate::periph::Periph::schedule_hsi_edge), so they are captured
//! with exact timer tags. An RPM change applies from the next step.
//!
//! Strategy facts come from `research/05-hardware-io/engine-sim-a9l.md` (A9L, 1989-93 Mustang
//! 5.0 SFI-MA). Sensor curves are the stock A9L tables, used as plant constants: the sensors
//! produce the voltages the stock calibration reads back as the simulated value. A modified
//! calibration does not move the plant. The engine model itself (airflow, heat, voltages) is an
//! INFERENCE built from generic numbers, labelled where it matters.

use crate::cpu::Cpu;
use crate::harness::{A9lBench, InputModel, A9L_BP_HALF_PERIOD};
use crate::periph::STATES_PER_SECOND;

const SPS: f64 = STATES_PER_SECOND as f64;

/// Physics step: 1 ms of emulated time.
pub const STEP_STATES: u64 = 5_000;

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

fn f_from_c(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

/// Vehicle and engine constants. Defaults: A9L in a 1989-93 Mustang 5.0.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// PIP rising edges per crank revolution. FACT (PIPsC = 8 per 720°).
    pub pips_per_rev: f64,
    /// PIPs per engine cycle (720°); the first one of each cycle is the signature PIP.
    pub pips_per_cycle: u32,
    /// High time of a normal PIP as a fraction of its period. FACT: 45-55 % accepted.
    pub normal_duty: f64,
    /// High time of the signature (cylinder 1) PIP. INFERENCE from Sigkal: 35 % (30-40 %).
    pub signature_duty: f64,
    /// Highest RPM the crank signal is allowed to reach. The ROM ignores PIP periods shorter
    /// than 2.306 ms (6503 RPM).
    pub max_rpm: f64,
    /// Starter speed.
    pub crank_rpm: f64,
    /// Swept volume, litres (5.0 = 302 ci).
    pub displacement_l: f64,
    /// Volumetric efficiency at full manifold pressure. INFERENCE (generic).
    pub ve: f64,
    /// kg/h per ROM MAF unit. UNKNOWN: 0.3168 (Cloud's published table) or 0.25 (the listing's
    /// "÷4" scale). Only matters when comparing the ROM's value with a physical airflow.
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
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            pips_per_rev: 4.0,
            pips_per_cycle: 8,
            normal_duty: 0.5,
            signature_duty: 0.35,
            max_rpm: 6400.0,
            crank_rpm: 200.0,
            displacement_l: 4.94,
            ve: 0.8,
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
    /// Running at the target RPM (held, as on a dyno; the engine does not yet answer the
    /// module's idle-air or spark commands).
    Run,
}

/// What the user sets.
#[derive(Clone, Debug)]
pub struct EngineControls {
    pub mode: EngineMode,
    /// Target RPM while running.
    pub rpm: f64,
    /// Throttle opening, 0 (closed) to 1 (wide open).
    pub throttle: f64,
    pub ambient_c: f64,
    /// Road speed, MPH.
    pub mph: f64,
    /// Transmission in gear (NDS reads "in gear") instead of neutral / clutch in.
    pub in_gear: bool,
    /// Multiplies the thermal model's time (warm-up, cool-down) to save waiting.
    pub warmup_rate: f64,
    /// Make cylinder 1's PIP narrow (35 %). Without it the module never synchronises fuel.
    pub signature_pip: bool,
    /// Crank becomes Run by itself once fuel and spark arrive.
    pub auto_start: bool,
}

impl Default for EngineControls {
    fn default() -> Self {
        EngineControls {
            mode: EngineMode::Off,
            rpm: 700.0,
            throttle: 0.0,
            ambient_c: 20.0,
            mph: 0.0,
            in_gear: false,
            warmup_rate: 1.0,
            signature_pip: true,
            auto_start: true,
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
    pub airflow_kgh: f64,
    pub vbat: f64,
    /// Seconds in the current Crank or Run mode.
    pub mode_s: f64,
    /// Thermostat opening, 0-1.
    pub thermostat: f64,
}

/// What the simulator measured on the module's outputs.
#[derive(Clone, Debug, Default)]
pub struct EngineOutputs {
    /// Spark advance of the latest spark, degrees BTDC (SPOUT rising edge against the PIP that
    /// precedes it; research §5.5). `None` until a spark is timed against two PIPs.
    pub spark_adv: Option<f64>,
    pub sparks: u64,
    /// Latest injector pulse width per cylinder 1-8, ms.
    pub inj_pw_ms: [f64; 8],
    pub inj_pulses: u64,
    /// Injector open time, all cylinders, in the latest step's window (states).
    pub inj_open_states: u64,
    /// Idle-air (LSO 3) and EGR vacuum regulator (LSO 2) duty, averaged over ~0.1 s.
    pub isc_duty: f64,
    pub evr_duty: f64,
}

/// The engine simulator. Includes the A9L bench's OCC and fuel-pump-monitor models.
pub struct EngineSim {
    pub cfg: EngineConfig,
    pub ctl: EngineControls,
    pub state: EngineState,
    pub out: EngineOutputs,
    bench: A9lBench,
    /// The state of the last `update`, to notice a rebuilt CPU (states going backwards).
    last_state: u64,
    next_step: u64,
    /// Crank position in PIP units (0 .. pips_per_cycle), valid at `phase_state`.
    phase: f64,
    phase_state: u64,
    /// Latest scheduled PIP rising edges (machine states), newest last.
    pip_rises: [u64; 3],
    /// Bookkeeping for output measurement.
    seen_spout: u64,
    seen_clears: [u64; 10],
    seen_high: [u64; 10],
    fuel_since_crank: u64,
    sparks_since_crank: u64,
    lso_last: u8,
    lso_since: u64,
    lso_high: [u64; 8],
    vss_half: u64,
    attached: bool,
}

impl EngineSim {
    pub fn new(cfg: EngineConfig) -> EngineSim {
        let ambient = EngineControls::default().ambient_c;
        EngineSim {
            state: EngineState {
                rpm: 0.0,
                ect_c: ambient,
                act_c: ambient,
                map_ratio: 1.0,
                airflow_kgh: 0.0,
                vbat: cfg.vbat_rest,
                mode_s: 0.0,
                thermostat: 0.0,
            },
            cfg,
            ctl: EngineControls::default(),
            out: EngineOutputs::default(),
            bench: A9lBench::new(),
            last_state: 0,
            next_step: 0,
            phase: 0.0,
            phase_state: 0,
            pip_rises: [0; 3],
            seen_spout: 0,
            seen_clears: [0; 10],
            seen_high: [0; 10],
            fuel_since_crank: 0,
            sparks_since_crank: 0,
            lso_last: 0,
            lso_since: 0,
            lso_high: [0; 8],
            vss_half: 0,
            attached: false,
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
        for pin in [pins::PIP, pins::IDM, pins::VSS] {
            p.set_hsi_square_wave(pin, 0);
        }
        p.clear_hsi_schedule(pins::OWNED);
        if p.hsi_square_wave(pins::BP) != A9L_BP_HALF_PERIOD {
            p.set_hsi_square_wave(pins::BP, A9L_BP_HALF_PERIOD);
        }
        self.vss_half = 0;
        self.last_state = now;
        self.next_step = now;
        self.phase_state = now;
        self.pip_rises = [0; 3];
        self.seen_spout = p.hso_records[pins::SPOUT as usize].sets;
        for ch in 0..10 {
            self.seen_clears[ch] = p.hso_records[ch].clears;
            self.seen_high[ch] = p.hso_records[ch].high_states;
        }
        self.lso_last = p.lso;
        self.lso_since = now;
        self.lso_high = [0; 8];
        self.attached = true;
    }

    fn step(&mut self, cpu: &mut Cpu, now: u64) {
        let dt = STEP_STATES as f64 / SPS;
        self.next_step = now + STEP_STATES;
        self.measure(cpu, now, dt);
        self.run_mode(dt);
        self.schedule_crank(cpu, now + STEP_STATES);
        self.physics(dt);
        self.drive_inputs(cpu);
    }

    fn run_mode(&mut self, dt: f64) {
        let s = &mut self.state;
        s.mode_s += dt;
        let target = match self.ctl.mode {
            EngineMode::Off => 0.0,
            EngineMode::Crank => {
                let fired = self.fuel_since_crank > 0 && self.sparks_since_crank > 0;
                if self.ctl.auto_start && fired && s.mode_s >= 0.5 {
                    self.ctl.mode = EngineMode::Run;
                    s.mode_s = 0.0;
                }
                self.cfg.crank_rpm
            }
            EngineMode::Run => self.ctl.rpm.clamp(0.0, self.cfg.max_rpm),
        };
        if self.ctl.mode != EngineMode::Crank {
            self.fuel_since_crank = 0;
            self.sparks_since_crank = 0;
        }
        // Starter engages at once; the engine spins up and down at about 3,000 RPM/s.
        let rate = 3_000.0 * dt;
        s.rpm = match self.ctl.mode {
            EngineMode::Crank if s.rpm < target => target,
            _ => s.rpm + (target - s.rpm).clamp(-rate, rate),
        };
        if s.rpm < 1.0 {
            s.rpm = 0.0;
        }
    }

    /// Schedule every PIP edge before `end`, from the continuous crank phase.
    fn schedule_crank(&mut self, cpu: &mut Cpu, end: u64) {
        let rpm = self.state.rpm;
        if rpm <= 0.0 {
            self.phase_state = end;
            return;
        }
        let spp = SPS * 60.0 / (rpm * self.cfg.pips_per_rev); // states per PIP
        let cycle = self.cfg.pips_per_cycle as f64;
        loop {
            let k = self.phase.floor();
            let frac = self.phase - k;
            let signature = self.ctl.signature_pip && (k as u32).is_multiple_of(self.cfg.pips_per_cycle);
            let duty = if signature { self.cfg.signature_duty } else { self.cfg.normal_duty };
            let (edge, level) = if frac < duty - 1e-9 { (k + duty, false) } else { (k + 1.0, true) };
            let at = self.phase_state + ((edge - self.phase) * spp).round() as u64;
            if at >= end {
                break;
            }
            cpu.bus.periph.schedule_hsi_edge(at, pins::PIP, level);
            if level {
                self.pip_rises = [self.pip_rises[1], self.pip_rises[2], at];
            }
            self.phase = if edge >= cycle { edge - cycle } else { edge };
            self.phase_state = at;
        }
        self.phase += (end - self.phase_state) as f64 / spp;
        if self.phase >= cycle {
            self.phase -= cycle;
        }
        self.phase_state = end;
    }

    /// Spark advance, injector pulses, IDM and output duty cycles since the last step.
    fn measure(&mut self, cpu: &mut Cpu, now: u64, dt: f64) {
        let p = &mut cpu.bus.periph;
        // Spark: SPOUT rising edge, timed against the PIP rise before it (research §5.5).
        let spout = p.hso_records[pins::SPOUT as usize];
        if spout.sets != self.seen_spout {
            self.seen_spout = spout.sets;
            self.out.sparks += 1;
            self.sparks_since_crank += 1;
            let t = spout.last_set;
            let [a, b, c] = self.pip_rises;
            let (prev, last) = if c != 0 && c <= t { (b, c) } else { (a, b) };
            if prev != 0 && last > prev && last <= t {
                // The spark lands 0.61-1.11 PIP periods after its reference PIP (45° to 0°),
                // so a SPOUT edge within half a period of a PIP rise belongs to the PIP before.
                let period = (last - prev) as f64;
                let reference = if ((t - last) as f64) < period / 2.0 { prev } else { last };
                self.out.spark_adv = Some(100.0 - 90.0 * (t - reference) as f64 / period);
            }
            // IDM: one rising edge per spark (coil primary), research §3.
            let at = t.max(now) + 50;
            p.schedule_hsi_edge(at, pins::IDM, true);
            p.schedule_hsi_edge(at + 2_500, pins::IDM, false);
        }
        // Injectors.
        let mut open = 0;
        for (cyl, &ch) in pins::INJ.iter().enumerate() {
            let r = p.hso_records[ch as usize];
            let ch = ch as usize;
            if r.clears != self.seen_clears[ch] {
                self.out.inj_pulses += r.clears - self.seen_clears[ch];
                self.seen_clears[ch] = r.clears;
                self.out.inj_pw_ms[cyl] = r.last_clear.saturating_sub(r.last_set) as f64 / SPS * 1e3;
            }
            open += r.high_states - self.seen_high[ch];
            self.seen_high[ch] = r.high_states;
        }
        self.out.inj_open_states = open;
        self.fuel_since_crank += open;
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
        let area = 0.01 + 0.05 * self.out.isc_duty + 2.0 * ctl.throttle.clamp(0.0, 1.0).powf(1.5);
        s.map_ratio = if running { area / (area + 1.6e-4 * s.rpm) } else { 1.0 };
        let rho = cfg.baro_kpa * 1000.0 / (287.05 * (s.act_c + 273.15));
        let target_flow = rho * cfg.displacement_l * 1e-3 * s.rpm / 120.0 * cfg.ve * s.map_ratio * 3600.0;
        s.airflow_kgh += (target_flow - s.airflow_kgh) * (dt / 0.03).min(1.0);

        // Coolant. INFERENCE: ~30 % of the fuel's heat reaches the coolant (about 240 W per
        // kg/h of air); the radiator passes heat once the thermostat opens, helped by the
        // engine-driven fan and road speed (about 250 W/K fully open at idle, so the thermostat
        // regulates).
        let tdt = dt * ctl.warmup_rate.max(0.0);
        let amb = ctl.ambient_c;
        let heat_in = if running { 244.0 * s.airflow_kgh } else { 0.0 };
        s.thermostat = ((s.ect_c - cfg.thermostat_open_c) / (cfg.thermostat_full_c - cfg.thermostat_open_c)).clamp(0.0, 1.0);
        let kph = ctl.mph * 1.609;
        let radiator = (150.0 + 0.15 * s.rpm + 15.0 * kph) * (0.03 + 0.97 * s.thermostat);
        let heat_out = (radiator + 12.0) * (s.ect_c - amb);
        s.ect_c += (heat_in - heat_out) / cfg.heat_capacity * tdt;

        // Intake air: ambient plus heat soak, less with more airflow.
        let soak = if running { 0.08 + 0.25 / (1.0 + s.airflow_kgh / 15.0) } else { 0.35 };
        let act_target = amb + (s.ect_c - amb).max(0.0) * soak;
        s.act_c += (act_target - s.act_c) * (tdt / 60.0).min(1.0);

        // Battery.
        let v = match ctl.mode {
            EngineMode::Crank => cfg.vbat_crank,
            _ if s.rpm > 500.0 => cfg.vbat_charging,
            _ => cfg.vbat_rest,
        };
        s.vbat += (v - s.vbat) * (dt / 0.3).min(1.0);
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
        ad[pins::NDS] = if self.ctl.in_gear { 980 } else { 704 };
        // EGO: until the exhaust model exists, alternate rich/lean at 1 Hz while running.
        // FACT (research §7.1): below 855 counts reads rich, at or above reads lean.
        let ego = if s.rpm > 0.0 && (p.states / (SPS as u64 / 2)).is_multiple_of(2) { 400 } else { 980 };
        ad[pins::EGO1] = ego;
        ad[pins::EGO2] = ego;
        // EVP: closed-valve position, rising with EGR vacuum duty. INFERENCE (research §8.3).
        ad[pins::EVP] = (96.0 + 300.0 * (self.out.evr_duty - 0.15).max(0.0)).round() as u16;

        // Road speed.
        let hz = self.ctl.mph.max(0.0) / c.vss_mph_per_hz;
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
        pins::OWNED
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
