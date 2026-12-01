//! Per-event closed-cycle combustion model: one cylinder's trapped charge integrated once from
//! intake valve closing (IVC) to exhaust valve opening (EVO).
//!
//! Plan: `docs/plans/engine-physics.md` §4.3 (combustion), §4.6 (per-step algorithm and cost),
//! §5.1 (knock). Ported from the prototype `docs/plans/evidence/engine-physics/proto.rs`,
//! function `cycle()` (the reference integrator every number in `run_calibrated.txt` comes
//! from), with the speed-ups of its `cycle_fast()` (log-domain powers, per-engine tables).
//!
//! Model, all INFERENCE unless marked (textbook forms recalled, constants fitted by the prototype):
//! - Single zone, ideal gas, `dp = [(γ−1)(dQ_comb − dQ_wall) − γ·p·dV] / V`, with
//!   γ(T) = 1.392 − 8.13e-5·T clamped to 1.22..1.40. Slider-crank volume.
//! - Wiebe heat release `x_b = 1 − exp(−a·z^(m+1))`, z = (θ − θ_spark)/Δθ capped at 1.6.
//! - Burn angle (Hires-style) `Δθ = Δθ_ref·(N/3000)^(1/3)·[(ν/S_L)/(ν/S_L)_ref]^0.6667`, evaluated
//!   at the motored-TDC state so spark only phases the burn. Laminar flame speed: Metghalchi &
//!   Keck form for gasoline.
//! - Woschni wall heat `h = C·3.26·B^−0.2·p[kPa]^0.8·T^−0.55·w^0.8` (Heywood's statement of the
//!   exponent; libICEpost writes −0.53), `w = 2.28·S_p + 3.24e-3·(V_d·T_ivc/(p_ivc·V_ivc))·(p − p_mot)`
//!   after spark. Wall area = 2.2 × bore area (head + crown) + liner.
//! - Knock (FACT form: Douaud & Eyzat induction time as quoted in Amiel & Tartakovsky, SAE
//!   2016-32-0006 eq. 3): `τ[ms] = 17.68·(ON/100)^3.402·p[atm]^−1.7·exp(3800/T_u)`, multiplied by
//!   the global calibration [`Model::knock_tau`] (1.85, INFERENCE) and the engine's own
//!   multiplier. Livengood-Wu integral `I = ∫dt/τ` on an isentropic end gas (γ_u = 1.33). Knock
//!   onset when I ≥ 1 after spark; "borderline" spark is the most advance whose onset comes at or
//!   after 95 % burned.
//! - Heat release `Q = m_air/AFR_s·LHV·0.97·f_rich(λ)`; no release outside λ 0.5..1.6 or if the
//!   0-100 % burn exceeds 150° (misfire rule).
//!
//! Determinism: no state, no randomness, no globals. The same [`EnginePre`] and [`CycleIn`] give
//! bit-identical output. `ln`/`exp` may differ in the last bit between platforms' libm.

use std::f64::consts::PI;
use std::sync::Arc;

use crate::defs::EngineDef;

/// Specific gas constant used for the whole charge, J/(kg·K) (dry air; INFERENCE, prototype value).
pub const R_GAS: f64 = 287.05;
/// Spark sweep for MBT and borderline searches: 0..=60° BTDC in 0.5° steps (prototype values).
pub const SPARK_SWEEP_MAX: f64 = 60.0;
pub const SPARK_SWEEP_STEP: f64 = 0.5;

/// Model constants shared by every engine (fitted once on the 5.0; INFERENCE).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    /// Exponent on the (ν/S_L) ratio in the burn angle. The prototype ran the literal 0.6667.
    pub burn_exp: f64,
    /// Global knock induction-time multiplier. The prototype's search (1.0 + k·0.05, smallest
    /// that leaves 2° between stock A9L WOT spark and borderline on ON 87) stopped at k = 17;
    /// this is that accumulated value.
    pub knock_tau: f64,
}

impl Default for Model {
    fn default() -> Self {
        let mut tau = 1.0;
        for _ in 0..17 {
            tau += 0.05;
        }
        Model { burn_exp: 0.6667, knock_tau: tau }
    }
}

/// Chen-Flynn friction, `FMEP = a + b·p_max + c·S_f + d·S_f²`, `S_f = ω·stroke/2`. SI: a in Pa,
/// b dimensionless, c in Pa·s/m, d in Pa·s²/m².
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChenFlynn {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
}

/// The engine parameters the cycle needs, SI except angles (crank degrees).
#[derive(Clone, Debug, PartialEq)]
pub struct CycleEngine {
    pub cylinders: u32,
    pub bore_m: f64,
    pub stroke_m: f64,
    pub rod_m: f64,
    pub compression: f64,
    /// Intake valve closing, degrees after bottom dead centre.
    pub ivc_abdc: f64,
    /// Exhaust valve opening, degrees before bottom dead centre.
    pub evo_bbdc: f64,
    /// Wiebe 0-100 % burn angle at 3000 RPM, stoichiometric, at the reference dilution, degrees.
    pub burn_ref_deg: f64,
    pub wiebe_a: f64,
    pub wiebe_m: f64,
    /// Woschni multiplier C.
    pub heat_mult: f64,
    /// Engine knock induction-time multiplier (on top of [`Model::knock_tau`]).
    pub knock_tau_mult: f64,
    pub friction: ChenFlynn,
}

impl CycleEngine {
    /// The cycle parameters of a loaded engine definition (already unit-converted and checked).
    pub fn from_def(d: &EngineDef) -> CycleEngine {
        CycleEngine {
            cylinders: d.cylinders,
            bore_m: d.bore_m,
            stroke_m: d.stroke_m,
            rod_m: d.rod_m,
            compression: d.compression,
            ivc_abdc: d.ivc_abdc_deg,
            evo_bbdc: d.evo_bbdc_deg,
            burn_ref_deg: d.burn_ref_deg,
            wiebe_a: d.wiebe_a,
            wiebe_m: d.wiebe_m,
            heat_mult: d.heat_mult,
            knock_tau_mult: d.knock_tau_mult,
            friction: d.friction,
        }
    }

    /// Swept volume of one cylinder, m³.
    pub fn vd(&self) -> f64 {
        PI / 4.0 * self.bore_m * self.bore_m * self.stroke_m
    }

    /// Clearance volume, m³.
    pub fn vc(&self) -> f64 {
        self.vd() / (self.compression - 1.0)
    }

    /// Cylinder volume at `th_deg` crank degrees from firing TDC (slider-crank), m³.
    pub fn volume(&self, th_deg: f64) -> f64 {
        let a = self.stroke_m / 2.0;
        let th = th_deg.to_radians();
        let s = a * th.cos() + (self.rod_m * self.rod_m - (a * th.sin()).powi(2)).sqrt();
        self.vc() + PI / 4.0 * self.bore_m * self.bore_m * (self.rod_m + a - s)
    }
}

/// Per-engine precompute for one fixed crank step: volume, ln volume, wall area and motored
/// pressure ratio at every step from IVC to EVO. Immutable; shared through an `Arc`.
#[derive(Clone, Debug)]
pub struct EnginePre {
    pub eng: CycleEngine,
    pub model: Model,
    /// Integration step, crank degrees.
    pub step_deg: f64,
    /// Crank angle of IVC and EVO, degrees from firing TDC (IVC negative).
    pub th_ivc: f64,
    pub th_evo: f64,
    th: Vec<f64>,
    v: Vec<f64>,
    lnv: Vec<f64>,
    area: Vec<f64>,
    /// (V_ivc / V)^1.33: the motored pressure as a fraction of p_ivc.
    mot: Vec<f64>,
    vd: f64,
    vc: f64,
    /// 3.26·B^−0.2·C (Woschni constant with the engine multiplier).
    k_wall: f64,
    /// Wiebe exponent m + 1.
    wiebe_m1: f64,
    /// Burned fraction once z reaches its 1.6 cap.
    xb_cap: f64,
    /// ln of (17.68 · global · engine multiplier) + 1.7·ln(101325): the octane-free part of ln τ.
    ln_tau0: f64,
    /// Laminar flame speed at the burn-angle reference state.
    sl_ref: f64,
}

impl EnginePre {
    /// Precompute for `eng` at `step_deg` crank degrees with the default [`Model`].
    pub fn new(eng: &CycleEngine, step_deg: f64) -> Arc<EnginePre> {
        EnginePre::with_model(eng, step_deg, Model::default())
    }

    pub fn with_model(eng: &CycleEngine, step_deg: f64, model: Model) -> Arc<EnginePre> {
        assert!(step_deg > 0.0, "cycle step must be positive");
        let th_ivc = -180.0 + eng.ivc_abdc;
        let th_evo = 180.0 - eng.evo_bbdc;
        assert!(th_evo > th_ivc, "EVO must come after IVC");
        // Same angles as the prototype's loop: th0, th0 + h, ..., clipped to EVO.
        let steps = ((th_evo - th_ivc) / step_deg).ceil() as usize;
        let ap = PI / 4.0 * eng.bore_m * eng.bore_m;
        let mut th = Vec::with_capacity(steps + 1);
        let mut v = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = (th_ivc + i as f64 * step_deg).min(th_evo);
            th.push(t);
            v.push(eng.volume(t));
        }
        let lnv: Vec<f64> = v.iter().map(|x| x.ln()).collect();
        let area = v.iter().map(|x| 2.2 * ap + PI * eng.bore_m * x / ap).collect();
        let mot = v.iter().map(|x| (v[0] / x).powf(1.33)).collect();
        let wiebe_m1 = eng.wiebe_m + 1.0;
        Arc::new(EnginePre {
            vd: eng.vd(),
            vc: eng.vc(),
            k_wall: eng.heat_mult * 3.26 * eng.bore_m.powf(-0.2),
            wiebe_m1,
            xb_cap: 1.0 - (-eng.wiebe_a * 1.6f64.powf(wiebe_m1)).exp(),
            ln_tau0: (model.knock_tau * eng.knock_tau_mult * 17.68).ln() + 1.7 * 101325f64.ln(),
            sl_ref: s_lam(1.0, 700.0, 20.0, 0.08),
            eng: eng.clone(),
            model,
            step_deg,
            th_ivc,
            th_evo,
            th,
            v,
            lnv,
            area,
            mot,
        })
    }

    /// Integration steps per event.
    pub fn steps(&self) -> usize {
        self.th.len() - 1
    }

    /// Swept volume of one cylinder, m³.
    pub fn vd(&self) -> f64 {
        self.vd
    }

    /// Fresh air trapped per cylinder at volumetric efficiency `ve`, manifold `p_pa` and `t_k`, kg.
    pub fn fresh_air_kg(&self, ve: f64, p_pa: f64, t_k: f64) -> f64 {
        ve * p_pa / (R_GAS * t_k) * self.vd
    }

    /// Chen-Flynn FMEP at `rpm` with peak pressure `pmax_pa`, Pa.
    pub fn fmep_pa(&self, rpm: f64, pmax_pa: f64) -> f64 {
        let f = &self.eng.friction;
        let sf = rpm * PI / 30.0 * self.eng.stroke_m / 2.0;
        f.a + f.b * pmax_pa + f.c * sf + f.d * sf * sf
    }

    /// Whole-engine brake torque, N·m, when every cylinder makes `out`: gross indicated work less
    /// pumping (`p_exh − p_man`) and Chen-Flynn friction.
    pub fn brake_torque_nm(&self, out: &CycleOut, rpm: f64, p_man_pa: f64, p_exh_pa: f64) -> f64 {
        let bmep = out.imep_g_pa - (p_exh_pa - p_man_pa) - self.fmep_pa(rpm, out.pmax_pa);
        bmep * self.vd * self.eng.cylinders as f64 / (4.0 * PI)
    }
}

/// Fuel properties the cycle needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuelProps {
    /// Stoichiometric air/fuel mass ratio.
    pub stoich: f64,
    /// Lower heating value, J/kg.
    pub lhv: f64,
}

impl FuelProps {
    /// The session's default fuel ([`crate::defs::Fuel`]'s default: US regular gasoline).
    pub fn gasoline() -> FuelProps {
        crate::defs::Fuel::default().props()
    }
}

/// One cylinder's trapped charge and the spark that fires it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleIn {
    pub rpm: f64,
    /// Fresh air trapped, kg.
    pub m_air: f64,
    /// Air/fuel ratio over stoichiometric.
    pub lambda: f64,
    /// Residual + EGR mass fraction of the trapped charge.
    pub xr: f64,
    /// Fresh-charge temperature at IVC, K.
    pub t_fresh: f64,
    /// Residual gas temperature, K.
    pub t_res: f64,
    /// Spark advance, degrees before TDC.
    pub spark_btdc: f64,
    /// Effective octane number of the fuel (ON ≈ AKI for engines of this era, INFERENCE).
    pub octane: f64,
    /// Combustion-chamber wall temperature, K.
    pub t_wall: f64,
    pub fuel: FuelProps,
}

/// Result of one event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CycleOut {
    /// Gross closed-cycle indicated mean effective pressure (IVC..EVO work over V_d), Pa.
    pub imep_g_pa: f64,
    /// Closed-cycle work of the event, J.
    pub work_j: f64,
    /// Peak cylinder pressure, Pa, and its crank angle (degrees from TDC).
    pub pmax_pa: f64,
    pub th_pmax: f64,
    /// Crank angle at 50 % burned (0 if never reached).
    pub th50: f64,
    /// 0-100 % burn angle used, degrees.
    pub burn_deg: f64,
    /// Fuel heat that could be released, J (0 on a misfire).
    pub q_fuel_j: f64,
    /// Heat to the chamber walls (the coolant's share of this event), J.
    pub q_wall_j: f64,
    /// Burned fraction at knock onset, if the end gas auto-ignited.
    pub knock_xb: Option<f64>,
    /// Cylinder pressure at knock onset, Pa (0 without knock).
    pub knock_p_pa: f64,
    /// Livengood-Wu integral reached (frozen at onset, or when 99 % is burned).
    pub knock_integral: f64,
    /// Gas temperature and pressure at EVO, K and Pa.
    pub t_evo_k: f64,
    pub p_evo_pa: f64,
    /// The Wiebe burned fraction at EVO (0 on a misfire): what is left, `1 - xb_evo`, leaves
    /// with the exhaust unburned (a late spark's unfinished burn).
    pub xb_evo: f64,
    /// No heat released (λ outside 0.5..1.6, burn longer than 150°, or no air).
    pub misfire: bool,
}

impl CycleOut {
    /// IMEPg in bar.
    pub fn imep_g_bar(&self) -> f64 {
        self.imep_g_pa / 1e5
    }

    pub fn pmax_bar(&self) -> f64 {
        self.pmax_pa / 1e5
    }

    /// This event's share of crankshaft torque averaged over the four-stroke cycle, N·m.
    pub fn torque_nm(&self) -> f64 {
        self.work_j / (4.0 * PI)
    }

    /// Wall heat as a fraction of the fuel heat (0 on a misfire).
    pub fn q_wall_frac(&self) -> f64 {
        if self.q_fuel_j > 0.0 {
            self.q_wall_j / self.q_fuel_j
        } else {
            0.0
        }
    }

    /// Blowdown exhaust gas temperature into `p_exh_pa`, K: `T_EVO·(p_e/p_EVO)^0.25` (INFERENCE).
    pub fn egt_k(&self, p_exh_pa: f64) -> f64 {
        if self.p_evo_pa <= 0.0 {
            return self.t_evo_k;
        }
        self.t_evo_k * (p_exh_pa / self.p_evo_pa).powf(0.25)
    }

    /// Knock intensity proxy `(1 − x_b,onset)·p_onset[bar]` (plan §5.2; INFERENCE). 0 unless the
    /// event [`knocks`](Self::knocks): an onset at or after 95 % burned (the borderline
    /// definition) has no consequence, so the spark the borderline search returns costs nothing.
    /// [`CycleOut::knock_xb`] and [`CycleOut::knock_p_pa`] still record such a late onset.
    pub fn knock_intensity(&self) -> f64 {
        match self.knock_xb {
            Some(x) if self.knocks() => (1.0 - x) * self.knock_p_pa / 1e5,
            _ => 0.0,
        }
    }

    /// Whether the end gas auto-ignited before 95 % burned (the borderline definition).
    pub fn knocks(&self) -> bool {
        matches!(self.knock_xb, Some(x) if x < 0.95)
    }
}

/// Laminar flame speed of gasoline, m/s (Metghalchi & Keck form, indolene constants; INFERENCE).
fn s_lam(phi: f64, t_u: f64, p_atm: f64, xd: f64) -> f64 {
    let (bm, bphi, phim) = (0.2758, -0.7834, 1.13);
    let s0 = (bm + bphi * (phi - phim).powi(2)).max(0.02);
    let alpha = 2.18 - 0.8 * (phi - 1.0);
    let beta = -0.16 + 0.22 * (phi - 1.0);
    s0 * (t_u / 298.0).powf(alpha) * p_atm.max(0.05).powf(beta) * dilution_factor(xd)
}

/// The laminar flame speed's dilution term (Metghalchi & Keck, in [`s_lam`]): `1 − 2.06·x^0.77`
/// for a burned-gas mass fraction `x` of the charge, at least 0.05.
pub fn dilution_factor(x: f64) -> f64 {
    (1.0 - 2.06 * x.max(0.0).powf(0.77)).max(0.05)
}

/// The burn multiplier (the burn angle's ratio, [`TorqueMap::BURN`]'s axis) of a charge whose
/// burned-gas fraction rises from `xr` (the residual the burn is referenced to) to `xr + extra`
/// (recirculated exhaust): the flame speed's dilution term alone, through the burn angle's
/// `(S_L,ref / S_L)^burn_exp` ([`Model::burn_exp`]). INFERENCE: the temperature and pressure the
/// extra gas brings to the charge are not in it, only its dilution of the flame.
pub fn dilution_burn(xr: f64, extra: f64) -> f64 {
    if extra <= 0.0 {
        return 1.0;
    }
    (dilution_factor(xr) / dilution_factor(xr + extra)).powf(Model::default().burn_exp)
}

/// Heat released relative to the stoichiometric charge's fuel: lean 1/λ; rich `1 + 0.5r − 2r²`,
/// r = 1 − λ (INFERENCE fit, best power at λ 0.85-0.9).
fn rich_factor(lambda: f64) -> f64 {
    if lambda >= 1.0 {
        1.0 / lambda
    } else {
        let r = 1.0 - lambda;
        1.0 + 0.5 * r - 2.0 * r * r
    }
}

/// Burn angle for this charge at the motored-TDC state, degrees.
fn burn_angle(pre: &EnginePre, inp: &CycleIn, p_ivc: f64, t_ivc: f64) -> f64 {
    let r = pre.v[0] / pre.vc;
    let p_tdc_atm = p_ivc * r.powf(1.33) / 101325.0;
    let t_tdc = t_ivc * r.powf(0.33);
    let sl = s_lam(1.0 / inp.lambda, t_tdc, p_tdc_atm, inp.xr);
    let nu_ratio = (t_tdc / 700.0).powf(1.7) * (20.0 / p_tdc_atm);
    pre.eng.burn_ref_deg * (inp.rpm / 3000.0).powf(1.0 / 3.0) * (nu_ratio * pre.sl_ref / sl).powf(pre.model.burn_exp)
}

const LN_1000: f64 = 6.907_755_278_982_137;

/// Integrate one event from IVC to EVO.
pub fn cycle(pre: &EnginePre, inp: &CycleIn) -> CycleOut {
    let m_fuel = inp.m_air / (inp.fuel.stoich * inp.lambda);
    let m_tot = (inp.m_air + m_fuel) / (1.0 - inp.xr);
    let usable = |x: f64| x.is_finite() && x > 0.0;
    if !usable(m_tot) || !usable(inp.rpm) {
        return CycleOut { misfire: true, ..Default::default() };
    }
    let mr = m_tot * R_GAS;
    let ln_mr = mr.ln();
    let t_ivc = (1.0 - inp.xr) * inp.t_fresh + inp.xr * inp.t_res;
    let v_ivc = pre.v[0];
    let p_ivc = mr * t_ivc / v_ivc;
    let ln_pivc = p_ivc.ln();
    let burn = burn_angle(pre, inp, p_ivc, t_ivc);
    let lean_misfire = inp.lambda < 0.5 || inp.lambda > 1.6 || burn > 150.0;
    let q_fuel = if lean_misfire { 0.0 } else { inp.m_air / inp.fuel.stoich * inp.fuel.lhv * 0.97 * rich_factor(inp.lambda) };
    let inv_burn = 1.0 / burn;
    let th_sp = -inp.spark_btdc;
    let sp = 2.0 * pre.eng.stroke_m * inp.rpm / 60.0;
    let w_base = 2.28 * sp;
    let dt_per_deg = 1.0 / (6.0 * inp.rpm);
    let c_w = 3.24e-3 * pre.vd * t_ivc / (p_ivc * v_ivc);
    let wiebe_a = pre.eng.wiebe_a;
    let m1 = pre.wiebe_m1;
    let cube = m1 == 3.0;
    // ln(1/τ[ms]) = −ln_tau0 − 3.402·ln(ON/100) + 1.7·ln p − 3800/T_u
    let ln_inv_tau_k = -(pre.ln_tau0 + 3.402 * (inp.octane / 100.0).ln());
    let ku = 0.33 / 1.33;
    let t_wall = inp.t_wall;

    let mut p = p_ivc;
    let mut lnp = ln_pivc;
    let mut xb = 0.0;
    let (mut work, mut qw, mut lw) = (0.0, 0.0, 0.0);
    let mut knock: Option<f64> = None;
    let mut knock_p = 0.0;
    let mut track_knock = true;
    let (mut pmax, mut th_pmax, mut th50) = (0.0, 0.0, 0.0);
    let mut got50 = false;
    let n = pre.th.len();
    for i in 1..n {
        let th = pre.th[i - 1];
        let th2 = pre.th[i];
        let (v, v2) = (pre.v[i - 1], pre.v[i]);
        let xb2 = if th2 <= th_sp {
            0.0
        } else {
            let z = (th2 - th_sp) * inv_burn;
            if z >= 1.6 {
                pre.xb_cap
            } else {
                let zp = if cube { z * z * z } else { z.powf(m1) };
                1.0 - (-wiebe_a * zp).exp()
            }
        };
        let dq = q_fuel * (xb2 - xb);
        let lnt = lnp + pre.lnv[i - 1] - ln_mr;
        let t = p * v / mr;
        let gamma = (1.392 - 8.13e-5 * t).clamp(1.22, 1.40);
        let w = if th > th_sp { w_base + c_w * (p - p_ivc * pre.mot[i - 1]).max(0.0) } else { w_base };
        let hc = pre.k_wall * (0.8 * (lnp - LN_1000) - 0.55 * lnt + 0.8 * w.ln()).exp();
        let dth = th2 - th;
        let dqw = hc * pre.area[i - 1] * (t - t_wall) * dth * dt_per_deg;
        let dv = v2 - v;
        let p2 = p + ((gamma - 1.0) * (dq - dqw) - gamma * p * dv) / (0.5 * (v + v2));
        work += 0.5 * (p + p2) * dv;
        qw += dqw;
        let lnp2 = p2.ln();
        if track_knock {
            if xb2 < 0.99 {
                let tu = t_ivc * (ku * (lnp2 - ln_pivc)).exp();
                lw += dth * dt_per_deg * 1e3 * (ln_inv_tau_k + 1.7 * lnp2 - 3800.0 / tu).exp();
                if lw >= 1.0 && xb2 > 0.0 {
                    knock = Some(xb2);
                    knock_p = p2;
                    track_knock = false;
                }
            } else {
                track_knock = false;
            }
        }
        if p2 > pmax {
            pmax = p2;
            th_pmax = th2;
        }
        if !got50 && xb2 >= 0.5 {
            th50 = th2;
            got50 = true;
        }
        p = p2;
        lnp = lnp2;
        xb = xb2;
    }
    let v_evo = pre.v[n - 1];
    CycleOut {
        imep_g_pa: work / pre.vd,
        work_j: work,
        pmax_pa: pmax,
        th_pmax,
        th50,
        burn_deg: burn,
        q_fuel_j: q_fuel,
        q_wall_j: qw,
        knock_xb: knock,
        knock_p_pa: knock_p,
        knock_integral: lw,
        t_evo_k: p * v_evo / mr,
        p_evo_pa: p,
        xb_evo: if q_fuel == 0.0 { 0.0 } else { xb },
        misfire: q_fuel == 0.0,
    }
}

/// The engine plant's torque map from this model: one event's gross indicated torque per gram
/// of the air it traps, N·m/g, against engine speed, load (the air trapped as a share of a
/// cylinder of standard air, 1.225 kg/m3, as the modules write load) and the spark advance, at
/// λ 0.9 (where the plant's mixture efficiency is 1). The plant reads its best spark (MBT) and its
/// torque at any advance from it, in place of a fixed MBT and one figure per gram. Each grid
/// point: that charge; the residual from `residual` (idle, wide open) linear in load between
/// 0.15 and 0.85, at 900 K to 1000 K; the charge at 330 K, the walls at 450 K and an octane high
/// enough not to knock (tests/cycle_calibrated.rs's conditions). INFERENCE: this repository's
/// closed-cycle model, not measured.
///
/// With a burn axis ([`TorqueMap::BURN`]) each sweep is also run with the engine's burn angle
/// scaled by k, a slower (cold) or faster burn: the plant reads MBT and torque at the k its
/// [`ColdBurn`](crate::defs::ColdBurn) gives (emulator/docs/plans/evidence/cold-start/
/// cold-combustion-sources.md, Recommended 4). Without it the map is the warm engine's (k = 1).
#[derive(Clone, PartialEq)]
pub struct TorqueMap {
    /// The burn multipliers the map holds, ascending: [`TorqueMap::BURN`], or `[1.0]`.
    burn: Vec<f64>,
    /// Torque per gram, [burn][rpm][load][spark].
    tpg: Vec<f64>,
    /// The burned fraction at EVO and the blowdown gas temperature into 1 atm, K, as `tpg`
    /// ([`CycleOut::xb_evo`], [`CycleOut::egt_k`]): what the exhaust receives.
    xb: Vec<f64>,
    egt: Vec<f64>,
    /// MBT at each [burn][rpm][load], degrees.
    mbt: Vec<f64>,
    /// The residual fractions the map burns with, (idle, wide open), linear in load between 0.15
    /// and 0.85 ([`TorqueMap::residual_at`]).
    residual: (f64, f64),
}

impl std::fmt::Debug for TorqueMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TorqueMap {{ {} burn x {} rpm x {} load x {} spark points }}", self.burn.len(), TorqueMap::RPM.len(), TorqueMap::LOAD.len(), TorqueMap::SPARK_N)
    }
}

impl TorqueMap {
    pub const RPM: [f64; 8] = [600.0, 1000.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0, 6500.0];
    pub const LOAD: [f64; 7] = [0.1, 0.17, 0.25, 0.4, 0.6, 0.8, 1.0];
    /// Standard air, kg/m3: a load of 1 is a cylinder of it.
    pub const RHO_STD: f64 = 1.225;
    /// Spark sweep: from `SPARK_0` degrees BTDC (after TDC when negative) in 1 degree steps, to
    /// 75 BTDC: a slow cold burn's part-load MBT reaches about 60 (cold-combustion-sources.md,
    /// Recommended 6).
    pub const SPARK_0: f64 = -20.0;
    pub const SPARK_N: usize = 96;
    /// The burn multipliers a map with a burn axis holds: from a hot charge's faster burn to
    /// about a -40 degC soak's (cold-combustion-sources.md, Recommended 4).
    pub const BURN: [f64; 6] = [0.85, 1.0, 1.25, 1.5, 1.75, 2.0];

    /// The map of `eng` with residual fractions `residual` = (idle, wide open), with the burn
    /// axis when `burn_axis`, built once per set of parameters and shared.
    pub fn of(eng: &CycleEngine, residual: (f64, f64), burn_axis: bool) -> Arc<TorqueMap> {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static CACHE: OnceLock<Mutex<HashMap<String, Arc<TorqueMap>>>> = OnceLock::new();
        let key = format!("{eng:?} {residual:?} {burn_axis}");
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(m) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return m;
        }
        let burn: &[f64] = if burn_axis { &TorqueMap::BURN } else { &[1.0] };
        let m = Arc::new(TorqueMap::new(eng, residual, burn));
        if let Ok(mut c) = cache.lock() {
            c.insert(key, m.clone());
        }
        m
    }

    /// The map of `eng` with residual fractions `residual` = (idle, wide open), at each burn
    /// multiplier of `burn` (ascending).
    pub fn new(eng: &CycleEngine, residual: (f64, f64), burn: &[f64]) -> TorqueMap {
        let (nr, nm, ns) = (TorqueMap::RPM.len(), TorqueMap::LOAD.len(), TorqueMap::SPARK_N);
        let sweep = burn.len() * nr * nm * ns;
        let (mut tpg, mut xb, mut egt, mut mbt) = (Vec::with_capacity(sweep), Vec::with_capacity(sweep), Vec::with_capacity(sweep), Vec::with_capacity(burn.len() * nr * nm));
        for &k in burn {
            let (t, x, g, m) = TorqueMap::slice(&CycleEngine { burn_ref_deg: eng.burn_ref_deg * k, ..eng.clone() }, residual);
            tpg.extend(t);
            xb.extend(x);
            egt.extend(g);
            mbt.extend(m);
        }
        TorqueMap { burn: burn.to_vec(), tpg, xb, egt, mbt, residual }
    }

    /// The residual fraction the map's charge at `load` burns with: the idle figure up to load
    /// 0.15, the wide-open one from 0.85, linear between ([`TorqueMap::slice`]).
    pub fn residual_at(&self, load: f64) -> f64 {
        let k = ((load - 0.15) / 0.7).clamp(0.0, 1.0);
        self.residual.0 + (self.residual.1 - self.residual.0) * k
    }

    /// Whether the map holds burn multipliers other than the warm engine's (`[1.0]`).
    pub fn has_burn_axis(&self) -> bool {
        self.burn.len() > 1
    }

    /// The burn multiplier of recirculated exhaust making up `share` of the gas the cylinders draw
    /// at `load` ([`dilution_burn`] on the map's own residual): the fresh charge's share of the
    /// cylinder, 1 − residual, carries it.
    pub fn egr_burn(&self, load: f64, share: f64) -> f64 {
        let xr = self.residual_at(load);
        dilution_burn(xr, (1.0 - xr) * share.clamp(0.0, 1.0))
    }

    /// One burn multiplier's sweeps: torque per gram, burned fraction at EVO and blowdown
    /// temperature [rpm][load][spark], and MBT [rpm][load].
    fn slice(eng: &CycleEngine, residual: (f64, f64)) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
        let pre = EnginePre::new(eng, 0.5);
        let (nr, nm, ns) = (TorqueMap::RPM.len(), TorqueMap::LOAD.len(), TorqueMap::SPARK_N);
        let mut tpg = vec![0.0; nr * nm * ns];
        let mut xb = vec![0.0; nr * nm * ns];
        let mut egt = vec![0.0; nr * nm * ns];
        let mut mbt = vec![25.0; nr * nm];
        for (i, &rpm) in TorqueMap::RPM.iter().enumerate() {
            for (j, &load) in TorqueMap::LOAD.iter().enumerate() {
                let k = ((load - 0.15) / 0.7).clamp(0.0, 1.0);
                let m_air = load * TorqueMap::RHO_STD * pre.vd();
                let inp = CycleIn {
                    rpm,
                    m_air,
                    lambda: 0.9,
                    xr: residual.0 + (residual.1 - residual.0) * k,
                    t_fresh: 330.0,
                    t_res: 900.0 + 100.0 * k,
                    spark_btdc: 0.0,
                    octane: 120.0,
                    t_wall: 450.0,
                    fuel: FuelProps::gasoline(),
                };
                let mut best = (f64::MIN, 25.0);
                for n in 0..ns {
                    let spark = TorqueMap::SPARK_0 + n as f64;
                    let o = cycle(&pre, &CycleIn { spark_btdc: spark, ..inp });
                    let t = (o.torque_nm() / (m_air * 1e3)).max(0.0);
                    tpg[(i * nm + j) * ns + n] = t;
                    xb[(i * nm + j) * ns + n] = o.xb_evo;
                    // The blowdown expands the gas into the pipe; a light load's gas, below the
                    // pipe's pressure at EVO, leaves at its own temperature (the expansion law
                    // would heat it).
                    egt[(i * nm + j) * ns + n] = if o.p_evo_pa > 101_325.0 { o.egt_k(101_325.0) } else { o.t_evo_k };
                    if t > best.0 {
                        best = (t, spark);
                    }
                }
                mbt[i * nm + j] = best.1;
            }
            // Where the model's burn fails (slower than 150 degrees: high speed, a thin charge and
            // much residual), its best torque falls well under the speed's full-load best; a real
            // engine burns there. Such a point takes the sweep of the nearest denser charge at the
            // same speed (a model limit, PLACEHOLDER: no burn data for it). The idle-speed light
            // loads keep their own (they burn, slowly).
            let best_at = |tpg: &[f64], j: usize| (0..ns).map(|n| tpg[(i * nm + j) * ns + n]).fold(0.0, f64::max);
            let wide_open = best_at(&tpg, nm - 1);
            for j in (0..nm - 1).rev() {
                if best_at(&tpg, j) < 0.85 * wide_open {
                    for n in 0..ns {
                        for v in [&mut tpg, &mut xb, &mut egt] {
                            v[(i * nm + j) * ns + n] = v[(i * nm + j + 1) * ns + n];
                        }
                    }
                    mbt[i * nm + j] = mbt[i * nm + j + 1];
                }
            }
        }
        (tpg, xb, egt, mbt)
    }

    /// Bilinear weights of `rpm` and `load` on the grid: (i0, i1, wi, j0, j1, wj).
    fn at(rpm: f64, map: f64) -> (usize, usize, f64, usize, usize, f64) {
        fn axis(x: f64, a: &[f64]) -> (usize, usize, f64) {
            if x <= a[0] {
                return (0, 0, 0.0);
            }
            for k in 1..a.len() {
                if x <= a[k] {
                    return (k - 1, k, (x - a[k - 1]) / (a[k] - a[k - 1]));
                }
            }
            (a.len() - 1, a.len() - 1, 0.0)
        }
        let (i0, i1, wi) = axis(rpm, &TorqueMap::RPM);
        let (j0, j1, wj) = axis(map, &TorqueMap::LOAD);
        (i0, i1, wi, j0, j1, wj)
    }

    /// Linear weights of the burn multiplier `k` on the map's burn axis, held at its ends:
    /// (b0, b1, wb).
    fn burn_at(&self, k: f64) -> (usize, usize, f64) {
        let a = &self.burn;
        if k <= a[0] {
            return (0, 0, 0.0);
        }
        for n in 1..a.len() {
            if k <= a[n] {
                return (n - 1, n, (k - a[n - 1]) / (a[n] - a[n - 1]));
            }
        }
        (a.len() - 1, a.len() - 1, 0.0)
    }

    fn blend(&self, rpm: f64, map: f64, k: f64, f: impl Fn(usize, usize, usize) -> f64) -> f64 {
        let (i0, i1, wi, j0, j1, wj) = TorqueMap::at(rpm, map);
        let (b0, b1, wb) = self.burn_at(k);
        let one = |b: usize| {
            let a = f(b, i0, j0) * (1.0 - wj) + f(b, i0, j1) * wj;
            let c = f(b, i1, j0) * (1.0 - wj) + f(b, i1, j1) * wj;
            a * (1.0 - wi) + c * wi
        };
        one(b0) * (1.0 - wb) + one(b1) * wb
    }

    /// Best-torque spark at `rpm`, `load` (a share of a cylinder of standard air) and burn
    /// multiplier `k` (1: the warm engine), degrees BTDC.
    pub fn mbt(&self, rpm: f64, map: f64, k: f64) -> f64 {
        let (nr, nm) = (TorqueMap::RPM.len(), TorqueMap::LOAD.len());
        self.blend(rpm, map, k, |b, i, j| self.mbt[(b * nr + i) * nm + j])
    }

    /// Gross torque per gram of air at `rpm`, `load`, a firing at `adv` degrees BTDC and burn
    /// multiplier `k`, N·m/g: the sweep's own value, linear between its degrees and held at its
    /// ends.
    pub fn torque_per_gram(&self, rpm: f64, map: f64, adv: f64, k: f64) -> f64 {
        self.swept(&self.tpg, rpm, map, adv, k)
    }

    /// The burned fraction at EVO of a firing at `adv` degrees BTDC, as [`Self::torque_per_gram`].
    pub fn burned_at_evo(&self, rpm: f64, map: f64, adv: f64, k: f64) -> f64 {
        self.swept(&self.xb, rpm, map, adv, k)
    }

    /// The blowdown gas temperature of a firing at `adv` degrees BTDC, K, as
    /// [`Self::torque_per_gram`].
    pub fn exhaust_k(&self, rpm: f64, map: f64, adv: f64, k: f64) -> f64 {
        self.swept(&self.egt, rpm, map, adv, k)
    }

    /// `v` (one of the sweeps) at a firing at `adv`: linear between its degrees, held at its ends.
    fn swept(&self, v: &[f64], rpm: f64, map: f64, adv: f64, k: f64) -> f64 {
        let (nr, nm, ns) = (TorqueMap::RPM.len(), TorqueMap::LOAD.len(), TorqueMap::SPARK_N);
        let x = ((adv - TorqueMap::SPARK_0).max(0.0)).min((ns - 1) as f64);
        let (s0, w) = (x.floor() as usize, x - x.floor());
        let s1 = (s0 + 1).min(ns - 1);
        self.blend(rpm, map, k, |b, i, j| {
            let base = ((b * nr + i) * nm + j) * ns;
            v[base + s0] * (1.0 - w) + v[base + s1] * w
        })
    }
}

/// Spark of best gross IMEP over the sweep 0..=60° in 0.5° steps (first maximum wins), and that
/// event. Returns spark 0 with a default output when nothing burns (as the prototype printed).
pub fn mbt(pre: &EnginePre, inp: &CycleIn) -> (f64, CycleOut) {
    let mut best = (0.0, CycleOut::default());
    let mut s = 0.0;
    while s <= SPARK_SWEEP_MAX {
        let o = cycle(pre, &CycleIn { spark_btdc: s, ..*inp });
        if o.imep_g_pa > best.1.imep_g_pa {
            best = (s, o);
        }
        s += SPARK_SWEEP_STEP;
    }
    best
}

/// Most-advanced spark without knock before 95 % burned, over the same sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Borderline {
    /// Knocks even at 0° BTDC.
    AtZero,
    /// Borderline spark, degrees BTDC.
    At(f64),
    /// No knock anywhere in the sweep (borderline is above [`SPARK_SWEEP_MAX`]).
    Above,
}

impl Borderline {
    /// The prototype's printed form: `None` for knock at zero, 60.0 for "none below 60".
    pub fn as_proto(self) -> Option<f64> {
        match self {
            Borderline::AtZero => None,
            Borderline::At(s) => Some(s),
            Borderline::Above => Some(SPARK_SWEEP_MAX),
        }
    }
}

pub fn borderline(pre: &EnginePre, inp: &CycleIn) -> Borderline {
    let mut s = 0.0;
    let mut last_ok = None;
    while s <= SPARK_SWEEP_MAX {
        let o = cycle(pre, &CycleIn { spark_btdc: s, ..*inp });
        if o.knocks() {
            return match last_ok {
                None => Borderline::AtZero,
                Some(x) => Borderline::At(x),
            };
        }
        last_ok = Some(s);
        s += SPARK_SWEEP_STEP;
    }
    Borderline::Above
}

/// Degrees between `inp`'s spark and borderline (positive = safe). `None` when even 0° knocks;
/// `Some(f64::INFINITY)` when nothing in the sweep knocks.
pub fn knock_margin(pre: &EnginePre, inp: &CycleIn) -> Option<f64> {
    match borderline(pre, inp) {
        Borderline::AtZero => None,
        Borderline::At(s) => Some(s - inp.spark_btdc),
        Borderline::Above => Some(f64::INFINITY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The prototype's 5.0 (`proto.rs` `calib()`), friction A from the idle balance.
    fn f50() -> CycleEngine {
        CycleEngine {
            cylinders: 8,
            bore_m: 0.1016,
            stroke_m: 0.0762,
            rod_m: 0.1293,
            compression: 9.0,
            ivc_abdc: 60.0,
            evo_bbdc: 55.0,
            burn_ref_deg: 62.0,
            wiebe_a: 5.0,
            wiebe_m: 2.0,
            heat_mult: 0.6,
            knock_tau_mult: 1.0,
            friction: ChenFlynn { a: 0.81e5, b: 0.006, c: 0.05e5, d: 0.001e5 },
        }
    }

    fn wot(pre: &EnginePre, rpm: f64, ve: f64, lambda: f64, spark: f64, octane: f64) -> CycleIn {
        CycleIn {
            rpm,
            m_air: pre.fresh_air_kg(ve, 100e3, 303.0),
            lambda,
            xr: 0.05,
            t_fresh: 330.0,
            t_res: 1000.0,
            spark_btdc: spark,
            octane,
            t_wall: 450.0,
            fuel: FuelProps::gasoline(),
        }
    }

    #[test]
    fn same_input_is_bit_identical() {
        let pre = EnginePre::new(&f50(), 2.0);
        let inp = wot(&pre, 3200.0, 0.85, 0.85, 22.0, 87.0);
        let a = cycle(&pre, &inp);
        let b = cycle(&pre.clone(), &inp);
        let pre2 = EnginePre::new(&f50(), 2.0);
        let c = cycle(&pre2, &inp);
        for o in [b, c] {
            assert_eq!(a.imep_g_pa.to_bits(), o.imep_g_pa.to_bits());
            assert_eq!(a.pmax_pa.to_bits(), o.pmax_pa.to_bits());
            assert_eq!(a.q_wall_j.to_bits(), o.q_wall_j.to_bits());
            assert_eq!(a.knock_integral.to_bits(), o.knock_integral.to_bits());
            assert_eq!(a.t_evo_k.to_bits(), o.t_evo_k.to_bits());
            assert_eq!(a.knock_xb.map(f64::to_bits), o.knock_xb.map(f64::to_bits));
        }
    }

    #[test]
    fn misfire_rules() {
        let pre = EnginePre::new(&f50(), 1.0);
        for lam in [0.45, 1.7] {
            let o = cycle(&pre, &wot(&pre, 3000.0, 0.855, lam, 25.0, 95.0));
            assert!(o.misfire && o.q_fuel_j == 0.0, "lambda {lam}");
            // Motored cycle: compression and expansion nearly cancel, with wall loss negative.
            assert!(o.imep_g_pa < 0.0, "lambda {lam}: motored IMEPg {}", o.imep_g_pa);
        }
        let o = cycle(&pre, &wot(&pre, 3000.0, 0.855, 1.0, 25.0, 95.0));
        assert!(!o.misfire && o.imep_g_bar() > 10.0);
        let none = cycle(&pre, &CycleIn { m_air: 0.0, ..wot(&pre, 3000.0, 0.85, 1.0, 25.0, 95.0) });
        assert!(none.misfire && none.imep_g_pa == 0.0);
    }

    #[test]
    fn step_tables_end_at_evo() {
        let pre = EnginePre::new(&f50(), 2.0);
        // 245° from IVC (−120) to EVO (125): 122 full steps and one clipped 1° step.
        assert_eq!(pre.steps(), 123);
        assert_eq!(*pre.th.last().unwrap(), 125.0);
        assert_eq!(pre.th[pre.steps() - 1], 124.0);
        let pre1 = EnginePre::new(&f50(), 1.0);
        assert_eq!(pre1.steps(), 245);
    }

    #[test]
    fn knock_margin_and_intensity() {
        let pre = EnginePre::new(&f50(), 1.0);
        let inp = wot(&pre, 3000.0, 0.85, 0.85, 22.0, 85.0);
        // ON 85 borderline 26.0 (run_calibrated.txt [4]): 4° of margin at 22°.
        assert_eq!(knock_margin(&pre, &inp), Some(4.0));
        let o = cycle(&pre, &CycleIn { spark_btdc: 40.0, ..inp });
        assert!(o.knocks());
        assert!(o.knock_intensity() > 0.0 && o.knock_p_pa > 0.0);
        assert!(o.knock_integral >= 1.0);
        let clean = cycle(&pre, &CycleIn { spark_btdc: 10.0, ..inp });
        assert!(!clean.knocks());
    }

    /// Knock intensity follows the borderline definition: an onset at or after 95 % burned is
    /// recorded but costs nothing; before 95 % it is `(1 − x_b)·p` at onset.
    #[test]
    fn knock_intensity_counts_only_knock_before_95_percent() {
        let pre = EnginePre::new(&f50(), 2.0);
        let at = |spark: f64| cycle(&pre, &wot(&pre, 3000.0, 0.85, 0.85, spark, 85.0));
        // Late onsets (regression values at 2°: 98.4 % and 96.3 % burned).
        for (spark, xb) in [(24.0, 0.9838), (26.0, 0.9632)] {
            let o = at(spark);
            let got = o.knock_xb.expect("a late onset");
            assert!((got - xb).abs() < 1e-4, "spark {spark}: onset at {got}");
            assert!(!o.knocks() && o.knock_p_pa > 0.0);
            assert_eq!(o.knock_intensity(), 0.0, "spark {spark}");
        }
        let o = at(27.0);
        let xb = o.knock_xb.expect("knock");
        assert!(o.knocks() && xb < 0.95);
        assert_eq!(o.knock_intensity().to_bits(), ((1.0 - xb) * o.knock_p_pa / 1e5).to_bits());
        assert!((o.knock_intensity() - 3.079).abs() < 1e-3, "KI {}", o.knock_intensity());
    }

    /// `eng` with EVO moved to `th_end` (degrees from TDC, on the step grid): the same steps as
    /// `eng` up to that angle, so the event's `p_evo_pa` is the pressure there.
    fn ending_at(eng: &CycleEngine, step: f64, th_end: f64) -> Arc<EnginePre> {
        let pre = EnginePre::new(&CycleEngine { evo_bbdc: 180.0 - th_end, ..eng.clone() }, step);
        assert_eq!(pre.th_evo, th_end);
        pre
    }

    /// First grid angle whose Wiebe burned fraction reaches `frac`, worked out from the Wiebe
    /// function directly (not through `cycle`).
    fn wiebe_grid_angle(pre: &EnginePre, spark: f64, burn: f64, frac: f64) -> f64 {
        let xb = |th: f64| {
            let z = ((th + spark) / burn).clamp(0.0, 1.6);
            1.0 - (-pre.eng.wiebe_a * z.powf(pre.eng.wiebe_m + 1.0)).exp()
        };
        let th = *pre.th.iter().find(|&&t| xb(t) >= frac).expect("reached");
        assert!((xb(th) - frac).abs() > 1e-9, "too close to call");
        th
    }

    #[test]
    fn peak_pressure_and_50_percent_angles_are_the_steps_they_name() {
        let eng = f50();
        let step = 2.0;
        let pre = EnginePre::new(&eng, step);
        let inp = wot(&pre, 3200.0, 0.85, 0.85, 22.0, 87.0);
        let o = cycle(&pre, &inp);
        let p_at = |th: f64| cycle(&ending_at(&eng, step, th), &inp).p_evo_pa;
        // The pressure at th_pmax is pmax itself; the steps either side are lower.
        assert_eq!(p_at(o.th_pmax).to_bits(), o.pmax_pa.to_bits(), "pmax at {}", o.th_pmax);
        assert!(p_at(o.th_pmax - step) < o.pmax_pa && p_at(o.th_pmax + step) < o.pmax_pa);
        // 50 % burned: the first step at or after the Wiebe 50 % angle, on the cube branch (m = 2)
        // and the general power branch (m = 1.5).
        assert_eq!(o.th50, wiebe_grid_angle(&pre, 22.0, o.burn_deg, 0.5));
        let eng15 = CycleEngine { wiebe_m: 1.5, ..f50() };
        let pre15 = EnginePre::new(&eng15, step);
        let o15 = cycle(&pre15, &inp);
        assert_eq!(o15.th50, wiebe_grid_angle(&pre15, 22.0, o15.burn_deg, 0.5));
        assert!(o15.th50 < o.th50, "m 1.5 reaches 50 % sooner ({} vs {})", o15.th50, o.th50);
        // The power branch agrees with the cube branch as m approaches 2.
        let near = cycle(&EnginePre::new(&CycleEngine { wiebe_m: 2.0 + 1e-9, ..f50() }, step), &inp);
        assert!((near.imep_g_pa / o.imep_g_pa - 1.0).abs() < 1e-6);
    }

    #[test]
    fn knock_pressure_is_the_pressure_at_onset() {
        // TAU 1.4 (the prototype's default) so this point auto-ignites.
        let eng = f50();
        let step = 2.0;
        let model = Model { knock_tau: 1.4, ..Model::default() };
        let pre = EnginePre::with_model(&eng, step, model);
        let inp = wot(&pre, 3200.0, 0.85, 0.85, 22.0, 87.0);
        let o = cycle(&pre, &inp);
        let at = |th: f64| cycle(&EnginePre::with_model(&CycleEngine { evo_bbdc: 180.0 - th, ..eng.clone() }, step, model), &inp);
        // The onset step: the first end angle at which the shortened event already knocks.
        let th_k = *pre.th[1..].iter().find(|&&th| at(th).knock_xb.is_some()).expect("onset");
        let k = at(th_k);
        assert_eq!(k.knock_xb.map(f64::to_bits), o.knock_xb.map(f64::to_bits));
        assert_eq!(k.p_evo_pa.to_bits(), o.knock_p_pa.to_bits(), "onset at {th_k}");
        // The integral freezes at onset.
        assert_eq!(k.knock_integral.to_bits(), o.knock_integral.to_bits());
    }

    #[test]
    fn knock_integral_stops_at_99_percent_burned() {
        // No knock here (ON 95), so the integral runs until 99 % is burned. At 2° and 19° spark
        // the first step at or past 99 % has x_b 0.9920 and the step before 0.9871, so a cutoff
        // above 0.9920 or at or below 0.9871 fails one of the two checks below.
        let eng = f50();
        let step = 2.0;
        let pre = EnginePre::new(&eng, step);
        let inp = wot(&pre, 3000.0, 0.85, 0.85, 19.0, 95.0);
        let o = cycle(&pre, &inp);
        assert_eq!(o.knock_xb, None);
        let th_c = wiebe_grid_angle(&pre, 19.0, o.burn_deg, 0.99);
        assert_eq!(th_c, 40.0);
        let li = |th: f64| cycle(&ending_at(&eng, step, th), &inp).knock_integral;
        // The step ending at 99 % is not counted; the one before it is.
        assert_eq!(o.knock_integral.to_bits(), li(th_c - step).to_bits());
        assert!(li(th_c - step) > li(th_c - 2.0 * step));
    }

    #[test]
    fn every_input_term_counts() {
        let step = 2.0;
        let pre = EnginePre::new(&f50(), step);
        let inp = wot(&pre, 3000.0, 0.85, 0.85, 20.0, 87.0);
        let o = cycle(&pre, &inp);

        // The engine's knock multiplier compounds with the global one.
        let tau = Model::default().knock_tau;
        let mult2 = EnginePre::new(&CycleEngine { knock_tau_mult: 2.0, ..f50() }, step);
        let global2 = EnginePre::with_model(&f50(), step, Model { knock_tau: tau * 2.0, ..Model::default() });
        let (a, b) = (cycle(&mult2, &inp), cycle(&global2, &inp));
        assert_eq!(a.knock_integral.to_bits(), b.knock_integral.to_bits());
        assert!(a.knock_integral < 0.6 * o.knock_integral, "{} vs {}", a.knock_integral, o.knock_integral);
        assert!(knock_margin(&mult2, &inp).unwrap() > knock_margin(&pre, &inp).unwrap());

        // Hotter walls take less heat.
        let qw = |t_wall: f64| cycle(&pre, &CycleIn { t_wall, ..inp }).q_wall_j;
        assert!(qw(500.0) < qw(450.0) && qw(450.0) < qw(400.0));

        // The trapped mass carries the fuel at the fuel's own stoichiometric ratio: a motored
        // event (λ 1.7, nothing burns) with stoich 9 traps 2.4 % more mass and peaks that much
        // higher.
        let motored = CycleIn { lambda: 1.7, ..inp };
        let p14 = cycle(&pre, &motored).pmax_pa;
        let p9 = cycle(&pre, &CycleIn { fuel: FuelProps { stoich: 9.0, ..FuelProps::gasoline() }, ..motored }).pmax_pa;
        let mass_ratio = (1.0 + 1.0 / (9.0 * 1.7)) / (1.0 + 1.0 / (FuelProps::gasoline().stoich * 1.7));
        assert!((p9 / p14 - mass_ratio).abs() < 1e-3, "{} vs {mass_ratio}", p9 / p14);

        // The event's torque share is its work over 4π.
        assert!((o.torque_nm() - o.imep_g_pa * pre.vd() / (4.0 * PI)).abs() < 1e-9 * o.torque_nm().abs());
    }
}
