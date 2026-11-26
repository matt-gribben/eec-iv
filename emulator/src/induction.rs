//! Mean-value breathing components for charged engines (boost plan D3, D4; research
//! `docs/plans/evidence/boost/model.md` §5, §7).
//!
//! Control volumes are isothermal (E02 §8, E07 §2.1). Restrictions sit between two volumes, so no
//! flow depends on the previous step's flow. Each 1 ms step: every flow at the current pressures,
//! then one linearised-implicit Euler update of the pressure vector ([`LinearImplicit`]), with the
//! Jacobian by one forward difference per pressure and a fixed-size elimination with partial
//! pivoting. Fixed work, no tolerance loops, the same libm calls each time: the same inputs give the
//! same bits (engine-physics §4.6).
//!
//! Naturally aspirated engines do not use this module: their breathing is the legacy divider in
//! `engine.rs` until engine-physics EP3 moves them onto these components.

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
/// negative when the flow reverses (the roles swapped, by symmetry; INFERENCE).
pub fn orifice(a_eff: f64, p_us: f64, t_us: f64, p_ds: f64, pi_li: f64) -> f64 {
    if a_eff <= 0.0 {
        return 0.0;
    }
    if p_ds <= p_us {
        a_eff * p_us / (gas::R * t_us).sqrt() * psi_li(p_ds / p_us, pi_li, gas::GAMMA)
    } else {
        -a_eff * p_ds / (gas::R * t_us).sqrt() * psi_li(p_us / p_ds, pi_li, gas::GAMMA)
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
            out[i] = (p[i] + dp[i]).max(P_FLOOR);
        }
        out
    }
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

/// The intake with no compressor: air filter, the filter-box volume (where the MAF sits), the
/// throttle and idle valve, the manifold volume, the cylinders and an exhaust restriction. The
/// charged engines' breathing with the compressor or blower taken out (D8's idle rule compares it
/// with the legacy divider); B2 and B3 add the blower and the turbo between the filter and the
/// throttle.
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
    pub rc: f64,
    /// Exhaust back-pressure above ambient at `m_exh_ref` kg/s (quadratic in flow), Pa.
    pub dp_exh_ref: f64,
    pub m_exh_ref: f64,
    /// Linear region of the orifices.
    pub pi_li: f64,
}

/// What a [`Passthrough`] step works on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// Ambient pressure Pa and temperature K.
    pub p_amb: f64,
    pub t_amb: f64,
    /// Throttle 0-1 and the idle valve's opening 0-1 (its flow share).
    pub throttle: f64,
    pub idle: f64,
    pub rpm: f64,
}

/// Flows through a [`Passthrough`] at one set of pressures, kg/s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassFlows {
    pub filter: f64,
    pub throttle: f64,
    pub cylinders: f64,
    pub p_em: f64,
}

impl Passthrough {
    /// The throttle's effective area at `throttle` 0-1 (the plate opening as the legacy plant
    /// shapes it, `throttle^1.5`; INFERENCE), plus leakage and the idle valve.
    pub fn inlet_area(&self, c: &Conditions) -> f64 {
        self.a_leak + self.a_idle * c.idle.clamp(0.0, 1.0) + self.a_throttle * c.throttle.clamp(0.0, 1.0).powf(1.5)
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
        let m_est = self.ve0 * self.vd * c.rpm / 120.0 * p_im / (gas::R * c.t_amb);
        let p_em = self.p_em(c, m_est);
        let cylinders = if c.rpm > 0.0 { cylinder_flow(self.ve0, self.rc, self.vd, c.rpm, p_im, c.t_amb, p_em) } else { 0.0 };
        PassFlows { filter, throttle, cylinders, p_em }
    }

    /// dp/dt of (p_af, p_im), Pa/s.
    pub fn derivative(&self, c: &Conditions, p: &[f64; 2]) -> [f64; 2] {
        let f = self.flows(c, p);
        [gas::R * c.t_amb / self.v_af * (f.filter - f.throttle), gas::R * c.t_amb / self.v_im * (f.throttle - f.cylinders)]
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
    /// Blower inlet temperature, K: the throttle's air mixed with the hot bypass return.
    pub t_bi: f64,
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
    /// Blower outlet and charge (after the intercooler) temperatures, K.
    pub t_b: f64,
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
            self.leak_area * (2.0 * p_b / (gas::R * t_b) * (p_b - p_bi)).sqrt()
        } else {
            -self.leak_area * (2.0 * rho_bi * (p_bi - p_b)).sqrt()
        };
        let blower = geometric - leak;
        let bypass = orifice(self.a_bypass * st.x_bp, p_b, t_b, p_bi, i.pi_li);
        let core = restriction_incompressible(self.c_ic, p_b, t_b, p_im, 1000.0);
        let t_im = t_b - self.ic_eff * (t_b - c.t_amb);
        let m_est = i.ve0 * i.vd * c.rpm / 120.0 * p_im / (gas::R * t_im);
        let p_em = i.p_em(c, m_est);
        let cylinders = if c.rpm > 0.0 { cylinder_flow(i.ve0, i.rc, i.vd, c.rpm, p_im, t_im, p_em) } else { 0.0 };
        // The blower heats everything its rotors carry: the net flow and the leakage it
        // re-compresses, i.e. the geometric flow (model.md 5.10: m_b + m_leak).
        let power = geometric.max(0.0) * gas::CP * (t_b - st.t_bi);
        RootsFlows { filter, throttle, blower, leak, bypass, core, cylinders, t_b, t_im, power, speed, p_em }
    }

    /// dp/dt of the four pressures, Pa/s.
    pub fn derivative(&self, c: &Conditions, st: &RootsState, p: &[f64; 4]) -> [f64; 4] {
        let f = self.flows(c, st, p);
        let i = &self.intake;
        [
            gas::R * c.t_amb / i.v_af * (f.filter - f.throttle),
            gas::R * st.t_bi / self.v_bi * (f.throttle + f.bypass - f.blower),
            gas::R * f.t_b / self.v_b * (f.blower - f.bypass - f.core),
            gas::R * f.t_im / i.v_im * (f.core - f.cylinders),
        ]
    }

    /// One step of `dt` s: the pressures implicitly, then the bypass lag (its actuator vacuum is
    /// ambient − manifold, `vented` while the solenoid vents it: D7) and the inlet mixing
    /// temperature from this step's flows.
    pub fn step(&self, c: &Conditions, st: &mut RootsState, vented: bool, dt: f64) -> RootsFlows {
        let s0 = *st;
        st.p = LinearImplicit::<4>::step(st.p, dt, |q| self.derivative(c, &s0, q));
        let f = self.flows(c, st, &st.p);
        let target = self.bypass_target(c.p_amb - st.p[3], vented);
        st.x_bp += (target - st.x_bp) * (1.0 - (-dt / self.bypass_tau).exp());
        let (m_air, m_hot) = (f.throttle.max(0.0), f.bypass.max(0.0));
        st.t_bi = if m_air + m_hot > 1e-9 { (m_air * c.t_amb + m_hot * f.t_b) / (m_air + m_hot) } else { c.t_amb };
        f
    }

    /// At rest: everything at ambient, the bypass shut (no vacuum), inlet at ambient.
    pub fn at_rest(c: &Conditions) -> RootsState {
        RootsState { p: [c.p_amb; 4], x_bp: 0.0, t_bi: c.t_amb }
    }
}

#[cfg(test)]
mod tests {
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
            rc: 9.0,
            dp_exh_ref: 15e3,
            m_exh_ref: 0.25,
            pi_li: 0.99,
        }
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
            let cond = |t: f64| Conditions { p_amb: 101.3e3, t_amb: 300.0, throttle: if (1.0..3.0).contains(&t) { 1.0 } else { 0.05 }, idle: 0.3, rpm: 3000.0 };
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
            let cond = |rpm: f64| Conditions { p_amb: 101.3e3, t_amb: 300.0, throttle: 0.0, idle: valve, rpm };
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
        };
        let pr = (101.3 + 70.0) / 101.3;
        let t_out = r.outlet_temp(308.15, pr) - 273.15;
        assert!((t_out - 125.0).abs() < 5.0, "{t_out:.1} °C");
        // Below 3 inHg of vacuum the bypass is shut, above 8 it is open, and a vented actuator
        // shuts it.
        assert_eq!((r.bypass_target(5e3, false), r.bypass_target(30e3, false), r.bypass_target(30e3, true)), (0.0, 1.0, 0.0));
    }
}
