//! Mean-value breathing components (boost plan D3, D4; plan na-breathing.md; research
//! `docs/plans/evidence/boost/model.md` §5, §7).
//!
//! Control volumes are isothermal (E02 §8, E07 §2.1). Restrictions sit between two volumes, so no
//! flow depends on the previous step's flow. Each 1 ms step: every flow at the current pressures,
//! then one linearised-implicit Euler update of the pressure vector ([`LinearImplicit`]), with the
//! Jacobian by one forward difference per pressure and a fixed-size elimination with partial
//! pivoting. Fixed work, no tolerance loops, the same libm calls each time: the same inputs give the
//! same bits (engine-physics §4.6).
//!
//! A naturally aspirated engine breathes through [`Passthrough`] on its engine file's
//! `[induction]`; a charged one through [`Roots`] or [`Turbo`] on its `[boost]`. Only an engine file
//! with neither falls back to the PLACEHOLDER divider in `engine.rs`.

/// Air and exhaust gas properties. INFERENCE (standard values; model.md §4).
pub mod gas {
    /// Air: specific gas constant J/(kg·K), cp J/(kg·K), γ.
    pub const R: f64 = 287.0;
    pub const CP: f64 = 1005.0;
    pub const GAMMA: f64 = 1.4;
    /// Exhaust gas.
    pub const R_EXH: f64 = 289.0;
    pub const CP_EXH: f64 = 1150.0;
    pub const GAMMA_EXH: f64 = 1.33;
}

/// No pressure falls below this, Pa (D4).
pub const P_FLOOR: f64 = 5e3;

/// Ψ₀(Π) for a compressible orifice, Π clamped at choke (E02 eq. 7, E07 eq. 3).
pub fn psi0(pr: f64, g: f64) -> f64 {
    let pr = pr.max((2.0 / (g + 1.0)).powf(g / (g - 1.0)));
    (2.0 * g / (g - 1.0) * (pr.powf(2.0 / g) - pr.powf((g + 1.0) / g))).max(0.0).sqrt()
}

/// Ψ with a linear region above `pi_li` so the flow is Lipschitz at Π = 1 (S24 eq. 14).
pub fn psi_li(pr: f64, pi_li: f64, g: f64) -> f64 {
    if pr <= pi_li {
        psi0(pr, g)
    } else {
        psi0(pi_li, g) * (1.0 - pr) / (1.0 - pi_li)
    }
}

/// Mass flow from `p_us` to `p_ds` through an orifice of effective area `a_eff` (m²), kg/s;
/// negative when the flow reverses (the roles swapped, by symmetry; INFERENCE). A reversed flow
/// still takes `t_us`, not the other side's gas: where the plant's orifices reverse (the
/// throttle, the bypass, the dump valve) the two sides' temperatures are close, and the
/// wastegate never reverses (numerics review, kept as a known simplification).
pub fn orifice(a_eff: f64, p_us: f64, t_us: f64, p_ds: f64, pi_li: f64) -> f64 {
    orifice_gas(a_eff, p_us, t_us, p_ds, pi_li, gas::R, gas::GAMMA)
}

/// As [`orifice`], for a gas of constant `r` and ratio `g` (exhaust through a wastegate).
pub fn orifice_gas(a_eff: f64, p_us: f64, t_us: f64, p_ds: f64, pi_li: f64, r: f64, g: f64) -> f64 {
    if a_eff <= 0.0 {
        return 0.0;
    }
    if p_ds <= p_us {
        a_eff * p_us / (r * t_us).sqrt() * psi_li(p_ds / p_us, pi_li, g)
    } else {
        -a_eff * p_ds / (r * t_us).sqrt() * psi_li(p_us / p_ds, pi_li, g)
    }
}

/// Mass flow through an incompressible restriction with coefficient `c` (Δp = c·T·ṁ²/p, E02
/// eq. 1-3; E07 eq. 2), linear below `dp_lin` Pa so it is Lipschitz at Δp = 0; reverse by
/// symmetry.
pub fn restriction_incompressible(c: f64, p_us: f64, t_us: f64, p_ds: f64, dp_lin: f64) -> f64 {
    let (pu, pd, sign) = if p_ds > p_us { (p_ds, p_us, -1.0) } else { (p_us, p_ds, 1.0) };
    let dp = pu - pd;
    let k = (pu / (c * t_us)).sqrt();
    sign * if dp >= dp_lin { k * dp.sqrt() } else { k * dp / dp_lin.sqrt() }
}

/// Air into the cylinders, kg/s: `ve0` at the reference, times the pressure-ratio term
/// (r_c − (p_em/p_im)^(1/γ)) / (r_c − 1) (engine-physics §4.2, E07 §2.3), for `vd` m³ swept at
/// `rpm`.
pub fn cylinder_flow(ve0: f64, rc: f64, vd: f64, rpm: f64, p_im: f64, t_im: f64, p_em: f64) -> f64 {
    let ve = ve0 * (rc - (p_em / p_im).max(0.2).powf(1.0 / gas::GAMMA)) / (rc - 1.0);
    ve * vd * rpm / 120.0 * p_im / (gas::R * t_im)
}

/// One linearised-implicit (Rosenbrock-1) Euler step of `dp/dt = f(p)` for N pressures:
/// p⁺ = p + (I − dt·J)⁻¹·dt·f(p), J by forward differences (h = 1e-6·p, at least 1 Pa), dense
/// elimination with partial pivoting, each result floored at [`P_FLOOR`]. N + 1 evaluations of
/// `f`.
pub struct LinearImplicit<const N: usize>;

impl<const N: usize> LinearImplicit<N> {
    pub fn step(p: [f64; N], dt: f64, f: impl Fn(&[f64; N]) -> [f64; N]) -> [f64; N] {
        let d = f(&p);
        let mut a = [[0.0; N]; N];
        for j in 0..N {
            let h = (p[j].abs() * 1e-6).max(1.0);
            let mut q = p;
            q[j] += h;
            let dj = f(&q);
            for i in 0..N {
                a[i][j] = -dt * (dj[i] - d[i]) / h;
            }
            a[j][j] += 1.0;
        }
        let mut b = [0.0; N];
        for i in 0..N {
            b[i] = dt * d[i];
        }
        let dp = solve(a, b);
        let mut out = p;
        for i in 0..N {
            let v = p[i] + dp[i];
            // A non-finite pressure (a singular step, a NaN flow) would vanish into the floor
            // through `max`: count it so tests see a divergence, and keep the last pressure.
            out[i] = if v.is_finite() { v.max(P_FLOOR) } else { note_nonfinite(p[i]) };
        }
        out
    }
}

/// Steps whose result was not finite since the program started (every charged path's solver
/// counts here). Tests assert it stays 0: a divergence is a bug, not a pressure floor.
static NONFINITE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The count of non-finite solver results so far ([`NONFINITE`]).
pub fn nonfinite_steps() -> u64 {
    NONFINITE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Counts one non-finite result and gives back `keep`, the value to hold instead.
fn note_nonfinite(keep: f64) -> f64 {
    NONFINITE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    keep
}

/// Solves `a·x = b` by Gaussian elimination with partial pivoting (fixed work).
pub fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> [f64; N] {
    for c in 0..N {
        let mut piv = c;
        for r in c + 1..N {
            if a[r][c].abs() > a[piv][c].abs() {
                piv = r;
            }
        }
        a.swap(c, piv);
        b.swap(c, piv);
        if a[c][c] == 0.0 {
            continue;
        }
        for r in c + 1..N {
            let f = a[r][c] / a[c][c];
            let (top, rest) = a.split_at_mut(r);
            for (x, y) in rest[0][c..].iter_mut().zip(&top[c][c..]) {
                *x -= f * y;
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = [0.0; N];
    for r in (0..N).rev() {
        let mut s = b[r];
        for k in r + 1..N {
            s -= a[r][k] * x[k];
        }
        x[r] = if a[r][r] == 0.0 { 0.0 } else { s / a[r][r] };
    }
    x
}

/// Volumetric efficiency against engine speed (`[induction.volumetric_efficiency_curve]`): up
/// to [`VeCurve::MAX`] points, rpm ascending, linear between them and held past the ends. The
/// same small fixed curve carries the exhaust's back-pressure against flow ([`EgrPath`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VeCurve {
    n: usize,
    rpm: [f64; VeCurve::MAX],
    ve: [f64; VeCurve::MAX],
}

impl VeCurve {
    pub const MAX: usize = 16;

    /// The curve through `points` (rpm, VE); `None` with fewer than 2 or more than [`VeCurve::MAX`]
    /// points, or rpm not strictly ascending.
    pub fn new(points: &[(f64, f64)]) -> Option<VeCurve> {
        if points.len() < 2 || points.len() > VeCurve::MAX || !points.windows(2).all(|w| w[1].0 > w[0].0) {
            return None;
        }
        let mut c = VeCurve { n: points.len(), rpm: [0.0; VeCurve::MAX], ve: [0.0; VeCurve::MAX] };
        for (i, &(r, v)) in points.iter().enumerate() {
            c.rpm[i] = r;
            c.ve[i] = v;
        }
        Some(c)
    }

    /// The points, (rpm, efficiency).
    pub fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        (0..self.n).map(|i| (self.rpm[i], self.ve[i]))
    }

    /// The efficiency at `rpm`.
    pub fn at(&self, rpm: f64) -> f64 {
        let (x, y) = (&self.rpm[..self.n], &self.ve[..self.n]);
        if rpm <= x[0] {
            return y[0];
        }
        for i in 1..self.n {
            if rpm <= x[i] {
                let k = (rpm - x[i - 1]) / (x[i] - x[i - 1]);
                return y[i - 1] + k * (y[i] - y[i - 1]);
            }
        }
        y[self.n - 1]
    }
}

/// Why a [`ThrottleArea`] is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThrottleAreaError {
    /// Fewer than 2 or more than [`ThrottleArea::MAX`] points (the count given).
    Points(usize),
    /// A travel outside 0-1 (the travel given).
    TravelOutside(f64),
    /// The travel does not strictly ascend.
    NotAscending,
    /// The travel does not start at 0 (closed) and end at 1 (wide open).
    Ends,
    /// An area below 0, 0 past the closed point, or not finite (the area given).
    Area(f64),
}

impl std::fmt::Display for ThrottleAreaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThrottleAreaError::Points(n) => write!(f, "needs 2 to {} points, not {n}", ThrottleArea::MAX),
            ThrottleAreaError::TravelOutside(x) => write!(f, "travel {x} is outside 0 to 1"),
            ThrottleAreaError::NotAscending => write!(f, "the travel must ascend"),
            ThrottleAreaError::Ends => write!(f, "the travel runs from 0 (closed) to 1 (wide open)"),
            ThrottleAreaError::Area(a) => write!(f, "area {a} is not above 0 (the closed point's may be 0: the leak is closed_leak_area)"),
        }
    }
}

impl std::error::Error for ThrottleAreaError {}

/// The throttle plate's effective area against its travel (`[induction.throttle_area]`): up to
/// [`ThrottleArea::MAX`] points, travel ascending from 0 (closed) to 1 (wide open), the area in m²
/// without the closed-plate leak, linear between the points. Its last point is the wide-open area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrottleArea {
    n: usize,
    travel: [f64; ThrottleArea::MAX],
    area: [f64; ThrottleArea::MAX],
}

impl ThrottleArea {
    pub const MAX: usize = 16;

    /// The curve through `points` (travel, m²): 2 to [`ThrottleArea::MAX`] points, travel inside
    /// 0-1, strictly ascending, from exactly 0 to exactly 1; the area at travel 0 not negative
    /// (the closed plate, whose leak is apart) and every other area above 0. The first rule
    /// broken is the error.
    pub fn new(points: &[(f64, f64)]) -> Result<ThrottleArea, ThrottleAreaError> {
        if !(2..=ThrottleArea::MAX).contains(&points.len()) {
            return Err(ThrottleAreaError::Points(points.len()));
        }
        if let Some(&(x, _)) = points.iter().find(|p| !(0.0..=1.0).contains(&p.0)) {
            return Err(ThrottleAreaError::TravelOutside(x));
        }
        if !points.windows(2).all(|w| w[1].0 > w[0].0) {
            return Err(ThrottleAreaError::NotAscending);
        }
        if points[0].0 != 0.0 || points[points.len() - 1].0 != 1.0 {
            return Err(ThrottleAreaError::Ends);
        }
        let bad = |(i, p): (usize, &(f64, f64))| !p.1.is_finite() || p.1 < 0.0 || (i > 0 && p.1 == 0.0);
        if let Some((_, &(_, a))) = points.iter().enumerate().find(|&e| bad(e)) {
            return Err(ThrottleAreaError::Area(a));
        }
        let mut c = ThrottleArea { n: points.len(), travel: [0.0; ThrottleArea::MAX], area: [0.0; ThrottleArea::MAX] };
        for (i, &(x, a)) in points.iter().enumerate() {
            c.travel[i] = x;
            c.area[i] = a;
        }
        Ok(c)
    }

    /// The points, (travel, m²).
    pub fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        (0..self.n).map(|i| (self.travel[i], self.area[i]))
    }

    /// The area at wide open, m²: the last point's.
    pub fn wide_open(&self) -> f64 {
        self.area[self.n - 1]
    }

    /// The area at `travel` (clamped to 0-1), m².
    pub fn at(&self, travel: f64) -> f64 {
        let (x, y) = (&self.travel[..self.n], &self.area[..self.n]);
        let t = travel.clamp(0.0, 1.0);
        for i in 1..self.n {
            if t <= x[i] {
                let k = (t - x[i - 1]) / (x[i] - x[i - 1]);
                return y[i - 1] + k * (y[i] - y[i - 1]);
            }
        }
        y[self.n - 1]
    }
}

/// The intake with no compressor: air filter, the filter-box volume (where the MAF sits), the
/// throttle and idle valve, the manifold volume, the cylinders and an exhaust restriction. A
/// naturally aspirated engine's breathing (`[induction]`), and the charged engines' with the
/// compressor or blower taken out; B2 and B3 add the blower and the turbo between the filter and
/// the throttle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passthrough {
    /// Volumes, m³: filter box and duct (`af`), manifold (`im`).
    pub v_af: f64,
    pub v_im: f64,
    /// Air-filter coefficient (Δp = c·T·ṁ²/p).
    pub c_af: f64,
    /// Throttle effective area at wide open, m² (bore area × C_d), and the area with it shut
    /// (leakage), m².
    pub a_throttle: f64,
    pub a_leak: f64,
    /// Idle valve effective area fully open, m².
    pub a_idle: f64,
    /// Swept volume m³, reference volumetric efficiency, compression ratio.
    pub vd: f64,
    pub ve0: f64,
    /// The efficiency against engine speed, where the engine file gives it; `ve0` at every
    /// speed without. With switched runners and [`Passthrough::ve_moved`] it is the runners'
    /// rest position's.
    pub ve_curve: Option<VeCurve>,
    /// The efficiency with the runners moved (`[induction.volumetric_efficiency_curve_moved]`),
    /// where the engine file gives one: blended with `ve_curve` by the runners' position.
    pub ve_moved: Option<VeCurve>,
    pub rc: f64,
    /// Exhaust back-pressure above ambient at `m_exh_ref` kg/s (quadratic in flow), Pa.
    pub dp_exh_ref: f64,
    pub m_exh_ref: f64,
    /// Linear region of the orifices.
    pub pi_li: f64,
    /// The plate's area against its travel, where the engine file gives it
    /// (`[induction.throttle_area]`): it replaces `a_throttle × throttle^1.5`; the leak and the
    /// idle valve add to it as without.
    pub throttle_area: Option<ThrottleArea>,
    /// An effective area, m², from ambient into the manifold that bypasses the air meter
    /// (`[induction] unmetered_air_area`); 0: none.
    pub a_unmetered: f64,
}

/// What a [`Passthrough`] step works on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// Ambient pressure Pa, and the temperature K of the air the intake draws (ambient, or ambient
    /// warmed by heat soak).
    pub p_amb: f64,
    pub t_amb: f64,
    /// The temperature K an intercooler rejects its heat to: the air through its core.
    pub t_cool: f64,
    /// Throttle 0-1 and the idle valve's opening 0-1 (its flow share).
    pub throttle: f64,
    pub idle: f64,
    pub rpm: f64,
    /// The switched runners' position, 0 at rest to 1 moved (0 for an engine with fixed
    /// runners): it blends the efficiency curves where the engine file gives one for each.
    pub runner: f64,
}

/// Flows through a [`Passthrough`] at one set of pressures, kg/s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassFlows {
    pub filter: f64,
    pub throttle: f64,
    /// Into the manifold past the air meter ([`Passthrough::a_unmetered`]).
    pub unmetered: f64,
    pub cylinders: f64,
    pub p_em: f64,
}

impl Passthrough {
    /// The volumetric efficiency at `rpm` with the runners at `runner` (0 rest to 1 moved): the
    /// curve's, else `ve0`; with a curve for the runners moved, the two blended linearly by the
    /// position (INFERENCE: the runners' share of the breathing taken as their share of travel).
    pub fn ve(&self, rpm: f64, runner: f64) -> f64 {
        let rest = self.ve_curve.map_or(self.ve0, |c| c.at(rpm));
        match self.ve_moved {
            Some(m) if runner > 0.0 => rest + runner.min(1.0) * (m.at(rpm) - rest),
            _ => rest,
        }
    }

    /// The steady pressures (filter box, manifold) at `c`, Pa: 2 s of 1 ms steps from ambient.
    pub fn steady(&self, c: &Conditions) -> [f64; 2] {
        let mut p = [c.p_amb, c.p_amb];
        for _ in 0..2000 {
            p = self.step(c, p, 1e-3);
        }
        p
    }

    /// The curve on this intake's own reference (manifold air, the pressure-ratio term) whose
    /// wide-open air, breathing standard air (101.325 kPa, 288.15 K), is at each point `share`
    /// of a cylinder of that air (1.225 kg/m3): the form a module's wide-open load takes (A9L's
    /// Peak_load, RUTH's reference air). Solved point by point on this intake (its filter,
    /// throttle and exhaust), so the intake's drop is counted once.
    pub fn from_standard_air(&self, share: &VeCurve) -> Option<VeCurve> {
        const P_STD: f64 = 101_325.0;
        const T_STD: f64 = 288.15;
        let points: Vec<(f64, f64)> = share
            .points()
            .map(|(rpm, y)| {
                let target = y * P_STD / (gas::R * T_STD) * self.vd * rpm / 120.0;
                let c = Conditions { p_amb: P_STD, t_amb: T_STD, t_cool: T_STD, throttle: 1.0, idle: 0.0, rpm, runner: 0.0 };
                let mut ve = y;
                for _ in 0..6 {
                    let parts = Passthrough { ve0: ve, ve_curve: None, ve_moved: None, ..*self };
                    let flow = parts.flows(&c, &parts.steady(&c)).cylinders;
                    if flow > 0.0 {
                        ve *= target / flow;
                    }
                }
                (rpm, ve)
            })
            .collect();
        VeCurve::new(&points)
    }

    /// The throttle's effective area at `throttle` 0-1, plus leakage and the idle valve. The plate
    /// is the engine file's [`ThrottleArea`] where it gives one, else the opening as the legacy
    /// plant shapes it, `a_throttle × throttle^1.5` (INFERENCE).
    pub fn inlet_area(&self, c: &Conditions) -> f64 {
        let plate = match &self.throttle_area {
            Some(curve) => curve.at(c.throttle),
            None => self.a_throttle * c.throttle.clamp(0.0, 1.0).powf(1.5),
        };
        self.a_leak + self.a_idle * c.idle.clamp(0.0, 1.0) + plate
    }

    /// Exhaust manifold pressure for a cylinder flow, Pa (algebraic; INFERENCE quadratic).
    pub fn p_em(&self, c: &Conditions, m_cyl: f64) -> f64 {
        c.p_amb + self.dp_exh_ref * (m_cyl.max(0.0) / self.m_exh_ref).powi(2)
    }

    pub fn flows(&self, c: &Conditions, p: &[f64; 2]) -> PassFlows {
        let (p_af, p_im) = (p[0], p[1]);
        let filter = restriction_incompressible(self.c_af, c.p_amb, c.t_amb, p_af, 1000.0);
        let throttle = orifice(self.inlet_area(c), p_af, c.t_amb, p_im, self.pi_li);
        // p_em from an estimate of the cylinder flow at the reference VE, then the flow with the
        // pressure-ratio term (as the prototype; no previous-step value).
        // Air past the meter: ambient straight into the manifold (none without the key).
        let unmetered = orifice(self.a_unmetered, c.p_amb, c.t_amb, p_im, self.pi_li);
        let ve = self.ve(c.rpm, c.runner);
        let m_est = ve * self.vd * c.rpm / 120.0 * p_im / (gas::R * c.t_amb);
        let p_em = self.p_em(c, m_est);
        let cylinders = if c.rpm > 0.0 { cylinder_flow(ve, self.rc, self.vd, c.rpm, p_im, c.t_amb, p_em) } else { 0.0 };
        PassFlows { filter, throttle, unmetered, cylinders, p_em }
    }

    /// dp/dt of (p_af, p_im), Pa/s.
    pub fn derivative(&self, c: &Conditions, p: &[f64; 2]) -> [f64; 2] {
        let f = self.flows(c, p);
        let inflow = if self.a_unmetered > 0.0 { f.throttle + f.unmetered } else { f.throttle };
        [gas::R * c.t_amb / self.v_af * (f.filter - f.throttle), gas::R * c.t_amb / self.v_im * (inflow - f.cylinders)]
    }

    /// One linearised-implicit step of `dt` s.
    pub fn step(&self, c: &Conditions, p: [f64; 2], dt: f64) -> [f64; 2] {
        LinearImplicit::<2>::step(p, dt, |q| self.derivative(c, q))
    }

    /// One explicit Euler step (the reference and cross-check in tests).
    pub fn step_explicit(&self, c: &Conditions, p: [f64; 2], dt: f64) -> [f64; 2] {
        let d = self.derivative(c, &p);
        [(p[0] + dt * d[0]).max(P_FLOOR), (p[1] + dt * d[1]).max(P_FLOOR)]
    }

    /// The flows at `p` with exhaust recirculated into the manifold through `egr`: the intake's
    /// own ([`Passthrough::flows`]) and the recirculation's, whose exhaust pressure is the
    /// path's back-pressure at the cylinders' fresh air (their flow less the manifold's burned
    /// share).
    pub fn flows_egr(&self, c: &Conditions, p: &[f64; 2], egr: &EgrDrive) -> (PassFlows, EgrFlow) {
        let f = self.flows(c, p);
        let e = egr.path.solve(egr.valve_area, egr.path.p_exhaust(c.p_amb, f.cylinders * (1.0 - egr.share)), p[1]);
        (f, e)
    }

    /// dp/dt of (p_af, p_im), Pa/s, with the recirculated exhaust entering the manifold. It
    /// enters at the manifold's temperature (INFERENCE: the charge heated by the hot gas is not
    /// modelled).
    pub fn derivative_egr(&self, c: &Conditions, p: &[f64; 2], egr: &EgrDrive) -> [f64; 2] {
        let (f, e) = self.flows_egr(c, p, egr);
        // The air past the meter as [`Passthrough::derivative`] takes it, then the exhaust.
        let inflow = if self.a_unmetered > 0.0 { f.throttle + f.unmetered } else { f.throttle };
        [gas::R * c.t_amb / self.v_af * (f.filter - f.throttle), gas::R * c.t_amb / self.v_im * (inflow + e.flow - f.cylinders)]
    }

    /// One linearised-implicit step of `dt` s with exhaust recirculated through `egr`. With the
    /// valve shut (no flow) it is [`Passthrough::step`] bit for bit.
    pub fn step_egr(&self, c: &Conditions, p: [f64; 2], dt: f64, egr: &EgrDrive) -> [f64; 2] {
        LinearImplicit::<2>::step(p, dt, |q| self.derivative_egr(c, q, egr))
    }
}

/// Exhaust gas recirculation into a [`Passthrough`]'s manifold (plan bob-plant-models.md piece 2):
/// from the exhaust at its back-pressure, through a metering orifice into the tube, then through
/// the vacuum-worked valve into the manifold. Two restrictions in series, solved for the tube's
/// pressure ([`EgrPath::solve`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EgrPath {
    /// The metering orifice's effective area (C_d·A), m².
    pub orifice_area: f64,
    /// The recirculated gas's temperature at the orifice and the valve, K.
    pub t_gas: f64,
    /// The exhaust's pressure above ambient where the tube leaves it, Pa, against the cylinders'
    /// fresh air, kg/s (a curve of up to [`VeCurve::MAX`] points, held past its ends).
    pub back_pressure: VeCurve,
}

/// What drives the recirculation in one step besides the pressures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EgrDrive {
    pub path: EgrPath,
    /// The valve's effective area now, m² (0: shut).
    pub valve_area: f64,
    /// The burned-gas share of the manifold's gas, 0-1.
    pub share: f64,
}

/// The recirculation's flow and pressures at one set of pressures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EgrFlow {
    /// Exhaust into the manifold, kg/s (0 with the valve shut or the manifold at or above the
    /// exhaust's pressure).
    pub flow: f64,
    /// The exhaust's pressure at the tube and the tube's pressure between the orifice and the
    /// valve, Pa absolute.
    pub p_exhaust: f64,
    pub p_tube: f64,
}

/// The recirculation's moving state besides the manifold's pressure.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EgrState {
    /// The regulator's duty as the valve's vacuum follows it, 0-1 (behind the path's response).
    pub duty: f64,
    /// The burned-gas share of the manifold's gas, 0-1.
    pub share: f64,
    /// The latest step's flow and pressures.
    pub last: EgrFlow,
}

impl EgrState {
    /// The engine stopped: the valve shut, the manifold's gas all air, everything at `p_amb`.
    pub fn at_rest(p_amb: f64) -> EgrState {
        EgrState { duty: 0.0, share: 0.0, last: EgrFlow { flow: 0.0, p_exhaust: p_amb, p_tube: p_amb } }
    }
}

impl EgrPath {
    /// Below this pressure drop, Pa, the orifice's flow is linear in it (Lipschitz at no drop).
    pub const DP_LIN: f64 = 100.0;
    /// Bisection steps of [`EgrPath::solve`]: fixed work, the bracket narrowed to 2^-48 of the
    /// drop.
    pub const SOLVE_STEPS: usize = 48;

    /// The exhaust's absolute pressure at the tube with `fresh_air` kg/s through the cylinders.
    pub fn p_exhaust(&self, p_amb: f64, fresh_air: f64) -> f64 {
        p_amb + self.back_pressure.at(fresh_air.max(0.0)).max(0.0)
    }

    /// Flow through the metering orifice from the exhaust at `p_exh` to the tube at `p_t`, kg/s:
    /// C_d·A·√(2ρΔp) with the exhaust's density at the gas temperature, linear below
    /// [`EgrPath::DP_LIN`]; none backwards (the tube is never above the exhaust in
    /// [`EgrPath::solve`]).
    pub fn orifice_flow(&self, p_exh: f64, p_t: f64) -> f64 {
        let dp = p_exh - p_t;
        if dp <= 0.0 || self.orifice_area <= 0.0 {
            return 0.0;
        }
        let k = self.orifice_area * (2.0 * p_exh / (gas::R_EXH * self.t_gas)).sqrt();
        if dp >= Self::DP_LIN { k * dp.sqrt() } else { k * dp / Self::DP_LIN.sqrt() }
    }

    /// Flow through the valve of effective area `a` from the tube at `p_t` into the manifold at
    /// `p_im`, kg/s: a compressible orifice for exhaust gas, choked at a high vacuum.
    pub fn valve_flow(&self, a: f64, p_t: f64, p_im: f64) -> f64 {
        orifice_gas(a, p_t, self.t_gas, p_im, 0.99, gas::R_EXH, gas::GAMMA_EXH).max(0.0)
    }

    /// The flow with the valve's area `a`, the exhaust at `p_exh` and the manifold at `p_im`: the
    /// tube pressure where the orifice passes what the valve does, by bisection over
    /// [`EgrPath::SOLVE_STEPS`] (the orifice's flow falls and the valve's rises with the tube's
    /// pressure). None with the valve shut, or with the manifold at or above the exhaust (a
    /// backward flow is not modelled).
    pub fn solve(&self, a: f64, p_exh: f64, p_im: f64) -> EgrFlow {
        if a <= 0.0 || p_im >= p_exh || self.orifice_area <= 0.0 {
            return EgrFlow { flow: 0.0, p_exhaust: p_exh, p_tube: p_exh };
        }
        let (mut lo, mut hi) = (p_im, p_exh);
        for _ in 0..Self::SOLVE_STEPS {
            let mid = 0.5 * (lo + hi);
            if self.orifice_flow(p_exh, mid) > self.valve_flow(a, mid, p_im) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let p_tube = 0.5 * (lo + hi);
        EgrFlow { flow: self.orifice_flow(p_exh, p_tube), p_exhaust: p_exh, p_tube }
    }

    /// The manifold's burned-gas share after `dt` s: first-order mixing of `egr` kg/s of exhaust
    /// and `air` kg/s through the throttle into `mass` kg of manifold gas, the cylinders drawing
    /// the mixture (ds/dt = (egr·(1 − s) − air·s) / mass, one backward-Euler step, so it stays
    /// within 0-1).
    pub fn mix(share: f64, egr: f64, air: f64, mass: f64, dt: f64) -> f64 {
        let (egr, air) = (egr.max(0.0), air.max(0.0));
        if mass <= 0.0 {
            return share;
        }
        let k = dt / mass;
        ((share + k * egr) / (1.0 + k * (egr + air))).clamp(0.0, 1.0)
    }
}

/// A belt-driven Roots blower after the throttle, with an intercooler and a bypass from the
/// blower outlet back to its inlet (boost plan B2; model.md §3.2, §5.10). Pressures: filter box
/// `p_af` (where the MAF sits), blower inlet `p_bi`, blower outlet `p_b` (before the intercooler
/// core), manifold `p_im`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roots {
    /// The intake around it: filter, throttle and idle valve, cylinders, exhaust. `intake.v_im`
    /// is the manifold after the intercooler.
    pub intake: Passthrough,
    /// Blower inlet and outlet volumes, m³.
    pub v_bi: f64,
    pub v_b: f64,
    /// Displacement per blower revolution, m³, and blower revolutions per crank revolution.
    pub v_disp: f64,
    pub ratio: f64,
    /// Leakage back through the clearances as an equivalent nozzle area, m² (Cole & D'ath idea).
    pub leak_area: f64,
    /// Adiabatic efficiency over the ideal isochoric one (leakage re-heating, friction).
    pub eta_x: f64,
    /// Belt and drive efficiency.
    pub belt_eff: f64,
    /// Bypass valve: effective area fully open, m²; actuator vacuum (ambient − its source) at
    /// which it starts to open and is fully open, Pa; its lag, s.
    pub a_bypass: f64,
    pub bypass_vac_shut: f64,
    pub bypass_vac_open: f64,
    pub bypass_tau: f64,
    /// Heat the casing and ducts pass outside, W/K of each volume's gas above ambient (`None`:
    /// none).
    pub heat_loss: Option<f64>,
    /// Intercooler effectiveness and core restriction coefficient (Δp = c·T·ṁ²/p).
    pub ic_eff: f64,
    pub c_ic: f64,
}

/// A Roots blower's moving state besides its pressures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootsState {
    /// Pressures, Pa: filter box, blower inlet, blower outlet, manifold.
    pub p: [f64; 4],
    /// Bypass opening 0-1.
    pub x_bp: f64,
    /// Blower inlet temperature, K: the inlet volume's gas, the throttle's air mixed with the
    /// hot bypass return.
    pub t_bi: f64,
    /// Blower outlet temperature, K: the outlet volume's gas, which the blower's delivery mixes
    /// into (on a tip-out the delivery is a little very hot gas, which hardly moves it).
    pub t_bo: f64,
}

/// What a Roots step reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RootsFlows {
    /// kg/s: through the filter (the MAF), the throttle, the blower (net of leakage), its leakage,
    /// the bypass (outlet to inlet), the intercooler core, the cylinders.
    pub filter: f64,
    pub throttle: f64,
    pub blower: f64,
    pub leak: f64,
    pub bypass: f64,
    pub core: f64,
    pub cylinders: f64,
    /// The blower's delivery temperature (its isochoric compression of the inlet gas), the outlet
    /// volume's (what the bypass and the intercooler take) and the charge after the
    /// intercooler, K.
    pub t_b: f64,
    pub t_bo: f64,
    pub t_im: f64,
    /// Power the blower takes from the crank, W, and its speed, rev/s.
    pub power: f64,
    pub speed: f64,
    pub p_em: f64,
}

impl Roots {
    /// The ideal isochoric efficiency at pressure ratio `pr` (model.md §5.10, INFERENCE):
    /// (γ/(γ−1))·(Π^((γ−1)/γ) − 1)/(Π − 1); 1 at Π ≤ 1.
    pub fn eta_iso_ideal(pr: f64) -> f64 {
        if pr <= 1.0 {
            return 1.0;
        }
        let x = (gas::GAMMA - 1.0) / gas::GAMMA;
        (pr.powf(x) - 1.0) / (x * (pr - 1.0))
    }

    /// Outlet temperature for inlet `t_in` K at pressure ratio `pr`.
    pub fn outlet_temp(&self, t_in: f64, pr: f64) -> f64 {
        if pr <= 1.0 {
            return t_in;
        }
        let x = (gas::GAMMA - 1.0) / gas::GAMMA;
        t_in * (1.0 + (pr.powf(x) - 1.0) / (Roots::eta_iso_ideal(pr) * self.eta_x))
    }

    /// Bypass opening the actuator asks for at `vacuum` Pa (ambient − its source); a vented
    /// actuator (`vented`) has none and the valve shuts.
    pub fn bypass_target(&self, vacuum: f64, vented: bool) -> f64 {
        if vented {
            return 0.0;
        }
        ((vacuum - self.bypass_vac_shut) / (self.bypass_vac_open - self.bypass_vac_shut)).clamp(0.0, 1.0)
    }

    pub fn flows(&self, c: &Conditions, st: &RootsState, p: &[f64; 4]) -> RootsFlows {
        let i = &self.intake;
        let (p_af, p_bi, p_b, p_im) = (p[0], p[1], p[2], p[3]);
        let filter = restriction_incompressible(i.c_af, c.p_amb, c.t_amb, p_af, 1000.0);
        let throttle = orifice(i.inlet_area(c), p_af, c.t_amb, p_bi, i.pi_li);
        let speed = self.ratio * c.rpm / 60.0;
        let rho_bi = p_bi / (gas::R * st.t_bi);
        let geometric = rho_bi * self.v_disp * speed;
        let pr = p_b / p_bi;
        let t_b = self.outlet_temp(st.t_bi, pr);
        let leak = if p_b > p_bi {
            self.leak_area * (2.0 * p_b / (gas::R * st.t_bo) * (p_b - p_bi)).sqrt()
        } else {
            -self.leak_area * (2.0 * rho_bi * (p_bi - p_b)).sqrt()
        };
        let blower = geometric - leak;
        let t_bo = st.t_bo;
        let bypass = orifice(self.a_bypass * st.x_bp, p_b, t_bo, p_bi, i.pi_li);
        let core = restriction_incompressible(self.c_ic, p_b, t_bo, p_im, 1000.0);
        let t_im = t_bo - self.ic_eff * (t_bo - c.t_cool);
        let m_est = i.ve(c.rpm, c.runner) * i.vd * c.rpm / 120.0 * p_im / (gas::R * t_im);
        let p_em = i.p_em(c, m_est);
        let cylinders = if c.rpm > 0.0 { cylinder_flow(i.ve(c.rpm, c.runner), i.rc, i.vd, c.rpm, p_im, t_im, p_em) } else { 0.0 };
        // The blower heats everything its rotors carry: the net flow and the leakage it
        // re-compresses, i.e. the geometric flow (model.md 5.10: m_b + m_leak).
        let power = geometric.max(0.0) * gas::CP * (t_b - st.t_bi);
        RootsFlows { filter, throttle, blower, leak, bypass, core, cylinders, t_b, t_bo, t_im, power, speed, p_em }
    }

    /// dp/dt of the four pressures, Pa/s.
    pub fn derivative(&self, c: &Conditions, st: &RootsState, p: &[f64; 4]) -> [f64; 4] {
        let f = self.flows(c, st, p);
        let i = &self.intake;
        [
            gas::R * c.t_amb / i.v_af * (f.filter - f.throttle),
            gas::R * st.t_bi / self.v_bi * (f.throttle + f.bypass - f.blower),
            gas::R * f.t_bo / self.v_b * (f.blower - f.bypass - f.core),
            gas::R * f.t_im / i.v_im * (f.core - f.cylinders),
        ]
    }

    /// One step of `dt` s: the pressures implicitly, then the bypass lag (its actuator vacuum is
    /// ambient − manifold, `vented` while the solenoid vents it: D7) and the two volumes'
    /// temperatures, each its gas mixed with this step's inflows by mass (implicit, so a large
    /// inflow cannot overshoot).
    pub fn step(&self, c: &Conditions, st: &mut RootsState, vented: bool, dt: f64) -> RootsFlows {
        let s0 = *st;
        st.p = LinearImplicit::<4>::step(st.p, dt, |q| self.derivative(c, &s0, q));
        self.after_pressures(c, st, vented, dt)
    }

    /// The same step with explicit Euler pressures (the cross-check in tests, at small `dt`).
    pub fn step_explicit(&self, c: &Conditions, st: &mut RootsState, vented: bool, dt: f64) -> RootsFlows {
        let dp = self.derivative(c, st, &st.p);
        for (p, v) in st.p.iter_mut().zip(dp) {
            *p = (*p + dt * v).max(P_FLOOR);
        }
        self.after_pressures(c, st, vented, dt)
    }

    fn after_pressures(&self, c: &Conditions, st: &mut RootsState, vented: bool, dt: f64) -> RootsFlows {
        let f = self.flows(c, st, &st.p);
        let target = self.bypass_target(c.p_amb - st.p[3], vented);
        st.x_bp += (target - st.x_bp) * (1.0 - (-dt / self.bypass_tau).exp());
        // Mass-weighted, with the casing's loss to ambient as one more "inflow" at ambient.
        let loss = self.heat_loss.unwrap_or(0.0) / gas::CP;
        let mix = |t: f64, m_vol: f64, ins: &[(f64, f64)]| {
            let (m, h) = ins.iter().fold((m_vol + loss * dt, m_vol * t + loss * dt * c.t_amb), |(m, h), &(q, ti)| (m + q * dt, h + q * dt * ti));
            h / m
        };
        let m_bi = st.p[1] * self.v_bi / (gas::R * st.t_bi);
        let m_bo = st.p[2] * self.v_b / (gas::R * st.t_bo);
        st.t_bi = mix(st.t_bi, m_bi, &[(f.throttle.max(0.0), c.t_amb), (f.bypass.max(0.0), st.t_bo)]);
        st.t_bo = mix(st.t_bo, m_bo, &[(f.blower.max(0.0), f.t_b)]);
        f
    }

    /// At rest: everything at ambient, the bypass shut (no vacuum), inlet at ambient.
    pub fn at_rest(c: &Conditions) -> RootsState {
        RootsState { p: [c.p_amb; 4], x_bp: 0.0, t_bi: c.t_amb, t_bo: c.t_amb }
    }
}

/// An exhaust turbocharger (boost plan B3; model.md §3.1, §5.5-§5.9): the compressor after the
/// filter box (where the MAF sits), an intercooler, the throttle and idle valve; the turbine and its
/// wastegate in the exhaust; a recirculating dump valve from the compressor outlet back to its
/// inlet; the wastegate actuator fed from the compressor outlet and bled to its inlet by a PWM
/// solenoid. Pressures: filter box `p_af`, compressor outlet `p_c`, intercooler outlet `p_ic`,
/// manifold `p_im`, turbine inlet `p_em`, turbine outlet `p_t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turbo {
    /// The intake around it: filter, throttle and idle valve, cylinders. `intake.v_im` is the
    /// manifold; its exhaust restriction is not used (the turbine and exhaust system replace it).
    pub intake: Passthrough,
    /// Volumes, m³: compressor outlet (hose and intercooler inlet tank), intercooler outlet,
    /// exhaust manifold (turbine inlet), turbine outlet (downpipe).
    pub v_c: f64,
    pub v_ic: f64,
    pub v_em: f64,
    pub v_t: f64,
    /// Compressor (E07 eq. 15): wheel diameter m, the flow ellipse's a1 (Φ at Ψ = 0) and a2 (Ψ at
    /// Φ = 0); efficiency η_max at Φ_max and corrected speed `n_max` rev/s, falling with
    /// `q_phi`·(Φ − Φ_max)² and `q_n`·((N − N_max)/N_max)²; the restriction coefficient of the path
    /// through a slow compressor below a pressure ratio of 1.
    pub d_c: f64,
    pub a1: f64,
    pub a2: f64,
    pub eta_c_max: f64,
    pub phi_max: f64,
    pub n_max: f64,
    pub q_phi: f64,
    pub q_n: f64,
    pub c_slow: f64,
    /// Turbine (E07 eq. 23, 26): flow parameter c0 (kg·K^½/(s·Pa)), exponent k, peak efficiency
    /// (mechanical included), blade-speed ratio at the peak, wheel radius m.
    pub c0: f64,
    pub k_t: f64,
    pub eta_t_max: f64,
    pub bsr_max: f64,
    pub r_t: f64,
    /// Rotor polar inertia kg·m² and bearing friction N·m/(rad/s).
    pub inertia: f64,
    pub friction: f64,
    /// Wastegate: effective area fully open m²; actuator gauge pressure where it starts to open and
    /// where it is fully open, Pa; its lag s.
    pub a_wg: f64,
    pub p_crack: f64,
    pub p_full: f64,
    pub tau_wg: f64,
    /// The share of the exhaust's pressure difference across the poppet (turbine inlet − outlet)
    /// that pushes it open against the spring: the poppet's area over the diaphragm's (model.md
    /// §5.8.4's k_e).
    pub k_exh: f64,
    /// Actuator chamber m³, its feed restrictor from the compressor outlet and the solenoid's bleed
    /// to the compressor inlet, effective areas m².
    pub v_act: f64,
    pub a_feed: f64,
    pub a_bleed: f64,
    /// Dump valve: effective area fully open m², the pressure difference across the throttle
    /// (compressor outlet − manifold) where it starts to open and is fully open, Pa; its lag s.
    pub a_dump: f64,
    pub dump_shut: f64,
    pub dump_open: f64,
    pub tau_dump: f64,
    /// Intercooler effectiveness and core restriction coefficient (Δp = c·T·ṁ²/p).
    pub ic_eff: f64,
    pub c_ic: f64,
    /// Exhaust system after the turbine, restriction coefficient.
    pub c_es: f64,
    /// Exhaust manifold temperature (model.md §5.5 stopgap): K at no flow, K at full flow, and the
    /// cylinder flow kg/s that sets the rise.
    pub t_em_idle: f64,
    pub t_em_full: f64,
    pub m_t_ref: f64,
    /// The time constant, s, of the exhaust's heat behind a change in the fuel burned (the
    /// manifold and turbine housing hold it): see [`TurboDrive::burn`]. `None`: the exhaust is
    /// as hot as its flow makes it whatever the fuel (heat 1).
    pub tau_heat: Option<f64>,
    /// The exhaust gas temperature with no fuel burned, K (`None`: the charge air's).
    pub t_em_motored: Option<f64>,
}

/// A turbocharger's moving state besides its pressures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurboState {
    /// Pressures, Pa: filter box, compressor outlet, intercooler outlet, manifold, turbine inlet,
    /// turbine outlet.
    pub p: [f64; 6],
    /// Shaft speed, rad/s.
    pub w: f64,
    /// Wastegate actuator pressure, Pa absolute.
    pub p_act: f64,
    /// Wastegate and dump valve openings 0-1.
    pub x_wg: f64,
    pub x_dump: f64,
    /// The burned share the turbine's gas carries ([`TurboDrive::burn`] behind `tau_heat`).
    pub heat: f64,
}

/// What drives a turbocharger step besides the [`Conditions`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurboDrive {
    /// The solenoid's share of the step 0-1 (D5: the pin's high time, not a filtered duty).
    pub duty: f64,
    /// Fuel per unit air into the exhaust.
    pub fuel_air: f64,
    /// The share of the cylinders' air that burns, 0-1: the fuel delivered against what
    /// stoichiometry needs, held at 1 when richer. The exhaust's heat above the charge air follows
    /// it behind [`Turbo::tau_heat`], so a fuel cut leaves the turbine, after a few time constants,
    /// the motored exhaust's heat ([`Turbo::t_em_motored`]) (INFERENCE: motored cylinders pass the
    /// air on, warmed by compression and the hot iron, and the manifold holds its heat a while).
    pub burn: f64,
    /// The wastegate held shut (a user fault, D10).
    pub wastegate_shut: bool,
}

/// What a turbocharger step reports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurboFlows {
    /// kg/s: through the filter (the MAF), the compressor, the dump valve (outlet to inlet), the
    /// intercooler core, the throttle, the cylinders, the turbine, the wastegate, the exhaust system.
    pub filter: f64,
    pub compressor: f64,
    pub dump: f64,
    pub core: f64,
    pub throttle: f64,
    pub cylinders: f64,
    pub turbine: f64,
    pub wastegate: f64,
    pub exhaust: f64,
    /// Compressor outlet, charge (intercooler outlet) and exhaust manifold temperatures, K.
    pub t_c: f64,
    pub t_ic: f64,
    pub t_em: f64,
    /// Turbine and compressor torques on the shaft, N·m; compressor flow coefficient Φ and
    /// efficiency.
    pub tau_t: f64,
    pub tau_c: f64,
    pub phi: f64,
    pub eta_c: f64,
}

impl Turbo {
    /// Compressor flow kg/s and its flow coefficient Φ at inlet `p01`, `t01`, outlet `p02` and
    /// shaft speed `w` rad/s: the ellipse Φ = a1·√(1 − (Ψ/a2)²), its tangent past 0.95·a2 (no
    /// reverse flow), and below a pressure ratio of 1 a restriction path so a slow or stopped
    /// compressor still passes air (model.md §5.8, extensions 1 and 2; INFERENCE).
    pub fn compressor_flow(&self, p01: f64, t01: f64, p02: f64, w: f64) -> (f64, f64) {
        let slow = if p02 < p01 { restriction_incompressible(self.c_slow, p01, t01, p02, 1000.0) } else { 0.0 };
        let u = w * self.d_c / 2.0;
        if u < 1.0 {
            return (slow, 0.0);
        }
        let psi = gas::CP * t01 * ((p02 / p01).powf((gas::GAMMA - 1.0) / gas::GAMMA) - 1.0) / (0.5 * u * u);
        let edge = 0.95 * self.a2;
        let phi = if psi <= 0.0 {
            self.a1
        } else if psi < edge {
            self.a1 * (1.0 - (psi / self.a2).powi(2)).sqrt()
        } else {
            let root = (1.0 - 0.95f64 * 0.95).sqrt();
            (self.a1 * root - self.a1 * (edge / (self.a2 * self.a2)) / root * (psi - edge)).max(0.0)
        };
        let rho = p01 / (gas::R * t01);
        let n = w / (2.0 * std::f64::consts::PI);
        ((phi * rho * n * self.d_c.powi(3)).max(slow), phi)
    }

    /// Compressor efficiency at Φ and shaft speed `w` (inlet `t01`), clamped to [0.3, η_max]
    /// (E07 §3.2.2's product form; the clamp keeps T_c bounded at low speed: INFERENCE).
    pub fn eta_c(&self, phi: f64, w: f64, t01: f64) -> f64 {
        let n_corr = w / (2.0 * std::f64::consts::PI) / (t01 / 298.0).sqrt();
        let e = self.eta_c_max * (1.0 - self.q_phi * (phi - self.phi_max).powi(2)) * (1.0 - self.q_n * ((n_corr - self.n_max) / self.n_max).powi(2));
        e.clamp(0.3, self.eta_c_max)
    }

    /// Wastegate opening the actuator pressure asks for (gauge against ambient `p_amb`), helped
    /// by the exhaust across the poppet (`p_em` − `p_t`), or shut.
    pub fn wastegate_target(&self, p_act: f64, p_amb: f64, p_em: f64, p_t: f64, shut: bool) -> f64 {
        if shut {
            return 0.0;
        }
        let push = p_act - p_amb + self.k_exh * (p_em - p_t).max(0.0);
        ((push - self.p_crack) / (self.p_full - self.p_crack)).clamp(0.0, 1.0)
    }

    pub fn flows(&self, c: &Conditions, st: &TurboState, p: &[f64; 6]) -> TurboFlows {
        let i = &self.intake;
        let (p_af, p_c, p_ic, p_im, p_em, p_t) = (p[0], p[1], p[2], p[3], p[4], p[5]);
        let filter = restriction_incompressible(i.c_af, c.p_amb, c.t_amb, p_af, 1000.0);
        let (compressor, phi) = self.compressor_flow(p_af, c.t_amb, p_c, st.w);
        let pr = p_c / p_af;
        let x = (gas::GAMMA - 1.0) / gas::GAMMA;
        let spinning = st.w * self.d_c / 2.0 >= 1.0;
        let eta_c = if pr > 1.0 { self.eta_c(phi, st.w, c.t_amb) } else { 1.0 };
        let t_c = c.t_amb * (1.0 + (pr.powf(x) - 1.0).max(0.0) / eta_c);
        let tau_c = if pr > 1.0 && spinning { compressor * gas::CP * (t_c - c.t_amb) / st.w } else { 0.0 };
        let dump = orifice(self.a_dump * st.x_dump, p_c, t_c, p_af, i.pi_li);
        let core = restriction_incompressible(self.c_ic, p_c, t_c, p_ic, 1000.0);
        let t_ic = t_c - self.ic_eff * (t_c - c.t_cool);
        let throttle = orifice(i.inlet_area(c), p_ic, t_ic, p_im, i.pi_li);
        let cylinders = if c.rpm > 0.0 { cylinder_flow(i.ve(c.rpm, c.runner), i.rc, i.vd, c.rpm, p_im, t_ic, p_em) } else { 0.0 };
        let t_fired = self.t_em_idle + (self.t_em_full - self.t_em_idle) * (1.0 - (-cylinders.max(0.0) / self.m_t_ref).exp());
        let heat = if self.tau_heat.is_some() { st.heat.clamp(0.0, 1.0) } else { 1.0 };
        let t_motored = self.t_em_motored.unwrap_or(t_ic).min(t_fired);
        let t_em = t_motored + (t_fired - t_motored) * heat;
        // Turbine: corrected flow c0·√(1 − Π_t^k), linear above Π_t = 0.98, none reversed.
        let pit = (p_t / p_em).min(1.0);
        let lin = 0.98f64;
        let fpi = if pit <= lin { (1.0 - pit.powf(self.k_t)).max(0.0).sqrt() } else { (1.0 - lin.powf(self.k_t)).sqrt() * (1.0 - pit) / (1.0 - lin) };
        let turbine = self.c0 * fpi * p_em / t_em.sqrt();
        let wastegate = orifice_gas(self.a_wg * st.x_wg, p_em, t_em, p_t, i.pi_li, gas::R_EXH, gas::GAMMA_EXH);
        // Turbine torque: E07 eq. 23 with c_t = 1/BSR_max², a parabola through the origin, so it is
        // finite at w = 0 (model.md §5.7; the shaft starts from rest).
        let xe = (gas::GAMMA_EXH - 1.0) / gas::GAMMA_EXH;
        let dhs = gas::CP_EXH * t_em * (1.0 - pit.powf(xe));
        let cs = (2.0 * dhs).max(1e-9).sqrt();
        let bsr = st.w * self.r_t / cs;
        let tau_t = (turbine * dhs * self.eta_t_max * (self.r_t / cs) * (2.0 * self.bsr_max - bsr) / (self.bsr_max * self.bsr_max)).max(0.0);
        let eta_t = if turbine * dhs > 1e-12 { (tau_t * st.w / (turbine * dhs)).min(1.0) } else { 0.0 };
        let t_t = t_em * (1.0 - eta_t * (1.0 - pit.powf(xe)));
        let exhaust = restriction_incompressible(self.c_es, p_t, t_t, c.p_amb, 1000.0);
        TurboFlows { filter, compressor, dump, core, throttle, cylinders, turbine, wastegate, exhaust, t_c, t_ic, t_em, tau_t, tau_c, phi, eta_c }
    }

    /// dp/dt of the six pressures, Pa/s.
    pub fn derivative(&self, c: &Conditions, st: &TurboState, d: &TurboDrive, p: &[f64; 6]) -> [f64; 6] {
        let f = self.flows(c, st, p);
        let i = &self.intake;
        // The downpipe volume at the manifold's temperature (INFERENCE: within a few hundred K).
        let t_t = f.t_em;
        [
            gas::R * c.t_amb / i.v_af * (f.filter + f.dump - f.compressor),
            gas::R * f.t_c / self.v_c * (f.compressor - f.dump - f.core),
            gas::R * f.t_ic / self.v_ic * (f.core - f.throttle),
            gas::R * f.t_ic / i.v_im * (f.throttle - f.cylinders),
            gas::R_EXH * f.t_em / self.v_em * (f.cylinders * (1.0 + d.fuel_air) - f.turbine - f.wastegate),
            gas::R_EXH * t_t / self.v_t * (f.turbine + f.wastegate - f.exhaust),
        ]
    }

    /// The actuator chamber's inflow, kg/s: from the compressor outlet `p_c` through the feed,
    /// out through the bleed to the compressor inlet `p_af` for the solenoid's share `duty` of the
    /// step (incompressible orifices, linear below 500 Pa). Averaged over a PWM period the bleed is
    /// duty × area, so the steady actuator pressure is (p_c − p_af)/(1 + (duty·a_bleed/a_feed)²)
    /// above p_af (model.md §5.8.4 (b)).
    pub fn actuator_inflow(&self, p_act: f64, p_c: f64, p_af: f64, t: f64, duty: f64) -> f64 {
        let rho = p_act / (gas::R * t);
        let q = |area: f64, dp: f64| {
            let lin = 500.0;
            let k = area * (2.0 * rho).sqrt();
            if dp.abs() >= lin { k * dp.signum() * dp.abs().sqrt() } else { k * dp / lin.sqrt() }
        };
        q(self.a_feed, p_c - p_act) - duty * q(self.a_bleed, p_act - p_af)
    }

    /// The steady actuator pressure at `duty` (the period average of [`Turbo::actuator_inflow`]).
    pub fn actuator_steady(&self, p_c: f64, p_af: f64, duty: f64) -> f64 {
        p_af + (p_c - p_af).max(0.0) / (1.0 + (duty * self.a_bleed / self.a_feed).powi(2))
    }

    /// One step of `dt` s: the pressures implicitly, then the shaft (torque form, explicit), the
    /// actuator chamber (one linearised-implicit step), the wastegate and dump valve lags.
    pub fn step(&self, c: &Conditions, st: &mut TurboState, d: &TurboDrive, dt: f64) -> TurboFlows {
        let s0 = *st;
        st.p = LinearImplicit::<6>::step(st.p, dt, |q| self.derivative(c, &s0, d, q));
        self.after_pressures(c, st, d, dt)
    }

    /// The same step with explicit Euler pressures (the cross-check in tests, at small `dt`).
    pub fn step_explicit(&self, c: &Conditions, st: &mut TurboState, d: &TurboDrive, dt: f64) -> TurboFlows {
        let dp = self.derivative(c, st, d, &st.p);
        for (p, v) in st.p.iter_mut().zip(dp) {
            *p = (*p + dt * v).max(P_FLOOR);
        }
        self.after_pressures(c, st, d, dt)
    }

    fn after_pressures(&self, c: &Conditions, st: &mut TurboState, d: &TurboDrive, dt: f64) -> TurboFlows {
        let f = self.flows(c, st, &st.p);
        let w = st.w + dt * (f.tau_t - f.tau_c - self.friction * st.w) / self.inertia;
        st.w = if w.is_finite() { w.max(0.0) } else { note_nonfinite(st.w) };
        let (p_af, p_c, p_im) = (st.p[0], st.p[1], st.p[3]);
        let k = gas::R * c.t_amb / self.v_act;
        let g0 = self.actuator_inflow(st.p_act, p_c, p_af, c.t_amb, d.duty);
        let h = (st.p_act.abs() * 1e-6).max(1.0);
        let slope = k * (self.actuator_inflow(st.p_act + h, p_c, p_af, c.t_amb, d.duty) - g0) / h;
        let p_act = st.p_act + dt * k * g0 / (1.0 - dt * slope);
        st.p_act = if p_act.is_finite() { p_act.max(P_FLOOR) } else { note_nonfinite(st.p_act) };
        let target = self.wastegate_target(st.p_act, c.p_amb, st.p[4], st.p[5], d.wastegate_shut);
        st.x_wg += (target - st.x_wg) * (1.0 - (-dt / self.tau_wg).exp());
        // The valve reads the drop across the throttle (intercooler outlet to manifold), not the
        // core's, which is no tip-out.
        let dump = ((st.p[2] - p_im - self.dump_shut) / (self.dump_open - self.dump_shut)).clamp(0.0, 1.0);
        st.x_dump += (dump - st.x_dump) * (1.0 - (-dt / self.tau_dump).exp());
        if let Some(tau) = self.tau_heat {
            st.heat += (d.burn.clamp(0.0, 1.0) - st.heat) * (1.0 - (-dt / tau).exp());
        }
        f
    }

    /// At rest: every pressure at ambient, the shaft stopped, the valves shut.
    pub fn at_rest(c: &Conditions) -> TurboState {
        TurboState { p: [c.p_amb; 6], w: 0.0, p_act: c.p_amb, x_wg: 0.0, x_dump: 0.0, heat: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    /// The efficiency curve: linear between its points, held past its ends; refused unless it
    /// has 2 to 16 points with rpm ascending.
    #[test]
    fn ve_curve_interpolates_and_holds_its_ends() {
        let c = VeCurve::new(&[(1000.0, 0.7), (3000.0, 0.9), (5000.0, 0.8)]).unwrap();
        for (rpm, want) in [(500.0, 0.7), (1000.0, 0.7), (2000.0, 0.8), (4000.0, 0.85), (9000.0, 0.8)] {
            assert!((c.at(rpm) - want).abs() < 1e-12, "{rpm}: {}", c.at(rpm));
        }
        assert!(VeCurve::new(&[(1000.0, 0.7)]).is_none());
        assert!(VeCurve::new(&[(2000.0, 0.7), (1000.0, 0.8)]).is_none());
        let p = Passthrough { ve_curve: Some(c), ..sample() };
        assert_eq!((p.ve(3000.0, 0.0), Passthrough { ve_curve: None, ..sample() }.ve(3000.0, 0.0)), (0.9, 0.85));
    }

    use super::*;

    fn sample() -> Passthrough {
        Passthrough {
            v_af: 3.0e-3,
            v_im: 4.0e-3,
            c_af: 3.0e7,
            a_throttle: 0.8 * 3.3e-3,
            a_leak: 2.0e-5,
            a_idle: 2.0e-4,
            vd: 4.94e-3,
            ve0: 0.85,
            ve_curve: None,
            ve_moved: None,
            rc: 9.0,
            dp_exh_ref: 15e3,
            m_exh_ref: 0.25,
            pi_li: 0.99,
            throttle_area: None,
            a_unmetered: 0.0,
        }
    }

    /// The unmetered path: an orifice from ambient into the manifold whose flow reaches the
    /// cylinders and not the meter. At a closed-throttle idle (manifold choked) it passes what its
    /// area passes choked from ambient, the steady cylinder flow is the meter's plus it, and with
    /// no area every pressure and flow is the same bits as before.
    #[test]
    fn unmetered_air_reaches_the_cylinders_and_not_the_meter() {
        let c = Conditions { p_amb: 101.3e3, t_amb: 293.15, t_cool: 293.15, throttle: 0.0, idle: 0.1, rpm: 800.0, runner: 0.0 };
        let base = sample();
        let with = Passthrough { a_unmetered: 4.43e-6, ..base };
        let (p0, p1) = (base.steady(&c), with.steady(&c));
        let (f0, f1) = (base.flows(&c, &p0), with.flows(&c, &p1));
        assert_eq!(f0.unmetered, 0.0);
        let choked = 4.43e-6 * c.p_amb / (gas::R * c.t_amb).sqrt() * psi0(0.0, gas::GAMMA);
        assert!((f1.unmetered - choked).abs() < 1e-9 * choked.max(1.0), "{} against {choked}", f1.unmetered);
        assert!((f1.cylinders - (f1.filter + f1.unmetered)).abs() < 1e-4 * f1.cylinders, "steady: cylinders = meter + unmetered");
        // The throttle stays choked: the meter reads what it did, and the cylinders take the
        // unmetered air on top.
        assert!((f1.filter / f0.filter - 1.0).abs() < 1e-3, "the meter: {} against {}", f1.filter, f0.filter);
        assert!((f1.cylinders - f0.cylinders - f1.unmetered).abs() < 1e-3 * f1.cylinders, "the cylinders: {} against {} + {}", f1.cylinders, f0.cylinders, f1.unmetered);
        // Bit-identical without the path.
        let mut a = [c.p_amb, c.p_amb];
        let mut b = a;
        let none = Passthrough { a_unmetered: 0.0, ..base };
        for _ in 0..500 {
            a = base.step(&c, a, 1e-3);
            b = none.step(&c, b, 1e-3);
        }
        assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
    }

    /// The runners' second efficiency curve: blended by the position, the rest curve at 0 (bit
    /// for bit as a file with one curve), the moved curve at 1.
    #[test]
    fn the_moved_curve_blends_by_runner_position() {
        let rest = VeCurve::new(&[(1000.0, 0.8), (5000.0, 0.9)]).unwrap();
        let moved = VeCurve::new(&[(1000.0, 0.7), (5000.0, 1.0)]).unwrap();
        let one = Passthrough { ve_curve: Some(rest), ..sample() };
        let two = Passthrough { ve_moved: Some(moved), ..one };
        assert_eq!(two.ve(3000.0, 0.0).to_bits(), one.ve(3000.0, 0.7).to_bits());
        assert!((two.ve(3000.0, 1.0) - 0.85).abs() < 1e-12 && (two.ve(1000.0, 1.0) - 0.7).abs() < 1e-12);
        assert!((two.ve(1000.0, 0.5) - 0.75).abs() < 1e-12);
    }

    /// The throttle-area curve: linear between its points from travel 0 to 1, held at its ends;
    /// refused unless travel runs from exactly 0 to exactly 1, ascending, with areas above 0 after
    /// the closed point. In place of the legacy law it sets the plate's area; the leak and valve
    /// add as before.
    #[test]
    fn throttle_area_interpolates_and_replaces_the_legacy_law() {
        let c = ThrottleArea::new(&[(0.0, 0.0), (0.25, 1e-4), (1.0, 2e-3)]).unwrap();
        for (x, want) in [(-1.0, 0.0), (0.0, 0.0), (0.125, 0.5e-4), (0.625, 1.05e-3), (1.0, 2e-3), (2.0, 2e-3)] {
            assert!((c.at(x) - want).abs() < 1e-15, "{x}: {}", c.at(x));
        }
        assert_eq!(c.wide_open(), 2e-3);
        use ThrottleAreaError as E;
        assert_eq!(ThrottleArea::new(&[(0.0, 0.0)]), Err(E::Points(1)));
        assert_eq!(ThrottleArea::new(&[(0.0, 0.0), (1.2, 2e-3)]), Err(E::TravelOutside(1.2)));
        assert_eq!(ThrottleArea::new(&[(-0.1, 0.0), (1.0, 2e-3)]), Err(E::TravelOutside(-0.1)));
        assert_eq!(ThrottleArea::new(&[(0.0, 0.0), (0.5, 1e-4), (0.5, 2e-4), (1.0, 2e-3)]), Err(E::NotAscending));
        assert_eq!(ThrottleArea::new(&[(0.1, 1e-5), (1.0, 2e-3)]), Err(E::Ends));
        assert_eq!(ThrottleArea::new(&[(0.0, 0.0), (0.9, 2e-3)]), Err(E::Ends));
        assert_eq!(ThrottleArea::new(&[(0.0, 0.0), (0.5, 0.0), (1.0, 2e-3)]), Err(E::Area(0.0)));
        assert_eq!(ThrottleArea::new(&[(0.0, -1e-6), (1.0, 2e-3)]), Err(E::Area(-1e-6)));
        let c_ = Conditions { p_amb: 101.3e3, t_amb: 293.15, t_cool: 293.15, throttle: 0.625, idle: 0.5, rpm: 2000.0, runner: 0.0 };
        let p = Passthrough { throttle_area: Some(c), ..sample() };
        assert!((p.inlet_area(&c_) - (2.0e-5 + 1.0e-4 + 1.05e-3)).abs() < 1e-15);
        let legacy = sample();
        assert_eq!(legacy.inlet_area(&c_), 2.0e-5 + 2.0e-4 * 0.5 + 0.8 * 3.3e-3 * 0.625f64.powf(1.5));
    }

    /// Ψ is continuous where the linear region starts and where the flow chokes.
    #[test]
    fn psi_is_continuous_at_the_linear_region_and_at_choke() {
        let g = gas::GAMMA;
        for pi_li in [0.95, 0.99] {
            assert!((psi_li(pi_li - 1e-9, pi_li, g) - psi_li(pi_li + 1e-9, pi_li, g)).abs() < 1e-6);
        }
        let choke = (2.0 / (g + 1.0)).powf(g / (g - 1.0));
        assert!((psi0(choke - 1e-9, g) - psi0(choke + 1e-9, g)).abs() < 1e-6);
        assert_eq!(psi_li(1.0, 0.99, g), 0.0);
    }

    /// The incompressible restriction is Lipschitz at Δp = 0 and both flows reverse by symmetry.
    #[test]
    fn restrictions_are_lipschitz_and_reverse_antisymmetrically() {
        let (p, t) = (100e3, 300.0);
        let slope = |dp: f64| restriction_incompressible(3e7, p + dp, t, p, 1000.0) / dp;
        assert!((slope(1e-3) - slope(10.0)).abs() / slope(10.0) < 1e-3);
        for (a, b) in [(100e3, 90e3), (100e3, 99.95e3), (150e3, 60e3)] {
            assert_eq!(restriction_incompressible(3e7, a, t, b, 1000.0), -restriction_incompressible(3e7, b, t, a, 1000.0));
            assert_eq!(orifice(1e-3, a, t, b, 0.99), -orifice(1e-3, b, t, a, 0.99));
        }
    }

    /// On a linear 2-volume system one step is exactly backward Euler, (I − dt·A)⁻¹ applied to
    /// the offset from equilibrium (within 1e-9 of the offset), which follows the exact
    /// exponential to first order in dt; a long run settles on equilibrium, and the same inputs
    /// give the same bits.
    #[test]
    fn linear_implicit_is_backward_euler_on_a_linear_system_and_is_deterministic() {
        // dp/dt = A (p − p*), A = [[-3, 1], [1, -2]] (per second), p* = (1e5, 2e5).
        let target = [1e5, 2e5];
        let f = |q: &[f64; 2]| [-3.0 * (q[0] - target[0]) + (q[1] - target[1]), (q[0] - target[0]) - 2.0 * (q[1] - target[1])];
        let p0 = [1.5e5, 1.0e5];
        for dt in [1e-3, 1e-1] {
            let one = LinearImplicit::<2>::step(p0, dt, f);
            let (e0, e1) = (p0[0] - target[0], p0[1] - target[1]);
            // (I − dt·A) = [[1 + 3dt, −dt], [−dt, 1 + 2dt]].
            let (a, b, c, d) = (1.0 + 3.0 * dt, -dt, -dt, 1.0 + 2.0 * dt);
            let det = a * d - b * c;
            let be = [(d * e0 - b * e1) / det, (-c * e0 + a * e1) / det];
            for i in 0..2 {
                assert!((one[i] - target[i] - be[i]).abs() <= 1e-9 * be[i].abs().max(1.0) + 1e-6, "dt {dt} [{i}]: {} vs {}", one[i] - target[i], be[i]);
            }
        }
        // Against the exact exponential over 1 ms in 1000 steps of 1 µs: within 1e-3 of the
        // change.
        let (mut p, h) = (p0, 1e-6);
        for _ in 0..1000 {
            p = LinearImplicit::<2>::step(p, h, f);
        }
        let mut e = p0;
        for _ in 0..100_000 {
            let d = f(&e);
            e = [e[0] + 1e-8 * d[0], e[1] + 1e-8 * d[1]];
        }
        for i in 0..2 {
            assert!((p[i] - e[i]).abs() <= 1e-3 * (e[i] - p0[i]).abs(), "[{i}] {} vs {}", p[i], e[i]);
        }
        let mut p = p0;
        for _ in 0..20_000 {
            p = LinearImplicit::<2>::step(p, 1e-3, f);
        }
        assert!((p[0] - target[0]).abs() < 1e-6 && (p[1] - target[1]).abs() < 1e-6, "{p:?}");
        assert_eq!(LinearImplicit::<2>::step(p0, 1e-3, f), LinearImplicit::<2>::step(p0, 1e-3, f));
    }

    /// The pass-through at 1 ms against explicit Euler at 20 µs over a tip-in and a tip-out at
    /// 3000 rpm: manifold pressure within 1.5 kPa, within 0.3 kPa once steady; explicit 0.1 ms
    /// sub-steps agree within 1.5 kPa too (D4's cross-check). For a 4.94 l and a 4.0 l engine.
    #[test]
    fn passthrough_matches_a_20us_reference() {
        for vd in [4.94e-3, 4.0e-3] {
            let m = Passthrough { vd, ..sample() };
            let cond = |t: f64| Conditions { p_amb: 101.3e3, t_amb: 300.0, t_cool: 300.0, throttle: if (1.0..3.0).contains(&t) { 1.0 } else { 0.05 }, idle: 0.3, rpm: 3000.0, runner: 0.0 };
            let (mut imp, mut fine, mut sub) = ([101.3e3; 2], [101.3e3; 2], [101.3e3; 2]);
            let (mut worst, mut worst_sub, mut steady) = (0.0f64, 0.0f64, 0.0f64);
            for k in 0..4000 {
                let t = k as f64 * 1e-3;
                let c = cond(t);
                imp = m.step(&c, imp, 1e-3);
                for _ in 0..50 {
                    fine = m.step_explicit(&c, fine, 2e-5);
                }
                for _ in 0..10 {
                    sub = m.step_explicit(&c, sub, 1e-4);
                }
                let e = (imp[1] - fine[1]).abs();
                worst = worst.max(e);
                worst_sub = worst_sub.max((sub[1] - fine[1]).abs());
                if (2.5..3.0).contains(&t) || t > 3.5 {
                    steady = steady.max(e);
                }
            }
            assert!(worst <= 1.5e3 && steady <= 0.3e3 && worst_sub <= 1.5e3, "{vd}: worst {worst:.0} Pa, steady {steady:.0} Pa, 0.1 ms {worst_sub:.0} Pa");
        }
    }

    /// The legacy plant's manifold divider at closed throttle and idle-valve opening `valve`:
    /// MAP / baro = area / (area + 1.6e-4·rpm), area = 0.01 + 0.10·valve (engine.rs
    /// `breathe_natural`).
    fn divider(valve: f64, rpm: f64) -> f64 {
        let area = 0.01 + 0.10 * valve;
        area / (area + 1.6e-4 * rpm)
    }

    fn steady(m: &Passthrough, c: &Conditions) -> f64 {
        let mut p = [c.p_amb; 2];
        for _ in 0..5000 {
            p = m.step(c, p, 1e-3);
        }
        p[1]
    }

    /// D8's idle rule on a test-local pass-through: with the leakage and idle-valve areas found by
    /// bisection (constants of this test, no engine file read), steady MAP at 800 rpm warm idle
    /// on a 3.8 l and a 2.0 l engine is within 2 kPa of the legacy divider at the same valve
    /// opening; the 3000 rpm closed-throttle overrun is reported beside the divider's.
    #[test]
    fn passthrough_meets_the_legacy_divider() {
        let valve = 0.3;
        for vd in [3.797e-3, 1.993e-3] {
            let base = Passthrough { vd, ..sample() };
            let cond = |rpm: f64| Conditions { p_amb: 101.3e3, t_amb: 300.0, t_cool: 300.0, throttle: 0.0, idle: valve, rpm, runner: 0.0 };
            let want = divider(valve, 800.0) * 101.3e3;
            // Leakage a tenth of the idle valve's area; bisect the idle valve.
            let (mut lo, mut hi) = (1e-6, 2e-3);
            for _ in 0..60 {
                let a = (lo + hi) / 2.0;
                let m = Passthrough { a_idle: a, a_leak: a / 10.0, ..base };
                if steady(&m, &cond(800.0)) < want { lo = a } else { hi = a }
            }
            let m = Passthrough { a_idle: lo, a_leak: lo / 10.0, ..base };
            let idle = steady(&m, &cond(800.0));
            assert!((idle - want).abs() <= 2e3, "{vd}: {idle:.0} Pa against the divider's {want:.0}");
            let overrun = steady(&m, &cond(3000.0));
            eprintln!("vd {vd}: idle valve {lo:.3e} m2, 800 rpm {:.1} kPa (divider {:.1}); 3000 rpm overrun {:.1} kPa (divider {:.1})", idle / 1e3, want / 1e3, overrun / 1e3, divider(valve, 3000.0) * 101.3);
        }
    }

    fn egr_path() -> EgrPath {
        // An orifice and back-pressure of the size a module's calibration describes (test-local
        // figures: 4.8e-5 m2, 30 kPa at 0.15 kg/s).
        EgrPath { orifice_area: 4.8e-5, t_gas: 773.15, back_pressure: VeCurve::new(&[(0.0075, 0.0), (0.15, 30e3)]).unwrap() }
    }

    /// The orifice and the valve in series pass one flow: at the solved tube pressure each carries
    /// what the other does (within 1e-9 of it), the tube lies between the manifold and the
    /// exhaust, and the flow rises with the valve's area and falls to none as it shuts.
    #[test]
    fn egr_orifice_and_valve_in_series_conserve_flow() {
        let path = egr_path();
        let p_exh = path.p_exhaust(101.3e3, 0.06);
        assert!(p_exh > 101.3e3);
        let mut last = 0.0;
        for a in [5e-6, 2e-5, 5e-5, 1.5e-4, 1e-3] {
            for p_im in [35e3, 60e3, 95e3] {
                let e = path.solve(a, p_exh, p_im);
                let (o, v) = (path.orifice_flow(p_exh, e.p_tube), path.valve_flow(a, e.p_tube, p_im));
                assert!((o - v).abs() <= 1e-9 * o.max(1e-12), "a {a} p_im {p_im}: orifice {o} valve {v}");
                assert!(e.p_tube > p_im && e.p_tube < p_exh && e.flow > 0.0, "{e:?}");
            }
            let e = path.solve(a, p_exh, 60e3);
            assert!(e.flow > last, "a {a}: {} after {last}", e.flow);
            last = e.flow;
        }
        // A wide-open valve leaves the orifice the whole drop: its own law, C_d A sqrt(2 rho dp).
        let e = path.solve(1.0, p_exh, 60e3);
        let rho = p_exh / (gas::R_EXH * path.t_gas);
        assert!((e.flow / (path.orifice_area * (2.0 * rho * (p_exh - 60e3)).sqrt()) - 1.0).abs() < 1e-3, "{e:?}");
        assert_eq!(path.solve(0.0, p_exh, 60e3), EgrFlow { flow: 0.0, p_exhaust: p_exh, p_tube: p_exh });
        assert_eq!(path.solve(1e-4, 100e3, 100e3).flow, 0.0);
    }

    /// With the valve shut the intake with recirculation steps exactly as the intake alone, bit
    /// for bit; open, the manifold holds more pressure at the same throttle, and the manifold's
    /// mass balance holds: in the steady state throttle air plus recirculated gas is what the
    /// cylinders draw (within 0.1 %).
    #[test]
    fn egr_shut_is_bit_identical_and_open_balances_the_manifold() {
        let m = sample();
        let c = Conditions { p_amb: 101.3e3, t_amb: 300.0, t_cool: 300.0, throttle: 0.12, idle: 0.2, rpm: 2500.0, runner: 0.0 };
        let shut = EgrDrive { path: egr_path(), valve_area: 0.0, share: 0.0 };
        let (mut a, mut b) = ([101.3e3; 2], [101.3e3; 2]);
        for _ in 0..3000 {
            a = m.step(&c, a, 1e-3);
            b = m.step_egr(&c, b, 1e-3, &shut);
        }
        assert_eq!(a, b);
        let open = EgrDrive { valve_area: 6e-5, share: 0.1, ..shut };
        let mut p = a;
        for _ in 0..5000 {
            p = m.step_egr(&c, p, 1e-3, &open);
        }
        let (f, e) = m.flows_egr(&c, &p, &open);
        assert!(p[1] > a[1] && e.flow > 0.0, "{p:?} against {a:?}: {e:?}");
        assert!(((f.throttle + e.flow) / f.cylinders - 1.0).abs() < 1e-3, "{f:?} {e:?}");
        // The share settles where the recirculated gas is that share of what the cylinders draw.
        let mass = p[1] * m.v_im / (gas::R * c.t_amb);
        let mut s = 0.0;
        for _ in 0..20_000 {
            s = EgrPath::mix(s, e.flow, f.throttle, mass, 1e-3);
        }
        assert!((s - e.flow / (e.flow + f.throttle)).abs() < 1e-9, "{s}");
    }

    /// The Roots blower's ideal isochoric efficiency (model.md 5.10): 0.94, 0.86 and 0.77 at
    /// pressure ratios 1.2, 1.5 and 2.0; and ACO's industrial example (35 °C in, 0.7 bar gauge,
    /// measured 125 °C out) within 5 K at η_x 0.68.
    #[test]
    fn roots_flow_and_heat_follow_the_isochoric_model() {
        for (pr, want) in [(1.2, 0.94), (1.5, 0.86), (2.0, 0.77)] {
            assert!((Roots::eta_iso_ideal(pr) - want).abs() < 0.01, "{pr}: {}", Roots::eta_iso_ideal(pr));
        }
        let r = Roots {
            intake: sample(), v_bi: 1.5e-3, v_b: 2e-3, v_disp: 1.475e-3, ratio: 2.5, leak_area: 9e-5, eta_x: 0.68,
            belt_eff: 0.95, a_bypass: 5.6e-4, bypass_vac_shut: 10.16e3, bypass_vac_open: 27.09e3, bypass_tau: 0.05, ic_eff: 0.85, c_ic: 4e7,
            heat_loss: None,
        };
        let pr = (101.3 + 70.0) / 101.3;
        let t_out = r.outlet_temp(308.15, pr) - 273.15;
        assert!((t_out - 125.0).abs() < 5.0, "{t_out:.1} °C");
        // Below 3 inHg of vacuum the bypass is shut, above 8 it is open, and a vented actuator
        // shuts it.
        assert_eq!((r.bypass_target(5e3, false), r.bypass_target(30e3, false), r.bypass_target(30e3, true)), (0.0, 1.0, 0.0));
    }
}
