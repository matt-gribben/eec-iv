// Prototype: per-event closed-cycle (IVC..EVO) single-zone model with Wiebe heat release,
// Woschni heat loss and a Douaud-Eyzat / Livengood-Wu knock integral on an isentropic end gas.
// Scratch only; not part of the repo. Build: rustc -O proto.rs && ./proto
use std::f64::consts::PI;
use std::time::Instant;

const R_AIR: f64 = 287.05;
static mut BURN_E: f64 = 0.35;
static mut TAU_M: f64 = 1.0;
static mut HT_MULT: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
struct Geo {
    name: &'static str,
    bore: f64,
    stroke: f64,
    rod: f64,
    cr: f64,
    cyl: u32,
    /// Wiebe 0-100 % burn angle at 3000 RPM, stoichiometric, no dilution, deg.
    burn_ref_deg: f64,
    ivc_abdc: f64,
    evo_bbdc: f64,
    /// Chen-Flynn: FMEP = a + b*pmax + c*sf + d*sf^2 (bar, bar, m/s, m/s), sf = omega*stroke/2.
    cf: (f64, f64, f64, f64),
    /// Knock induction-time multiplier (calibration of the end-gas estimate).
    tau_mult: f64,
}

impl Geo {
    fn vd(&self) -> f64 { PI / 4.0 * self.bore * self.bore * self.stroke }
    fn vc(&self) -> f64 { self.vd() / (self.cr - 1.0) }
    fn vol(&self, th_deg: f64) -> f64 {
        let a = self.stroke / 2.0;
        let th = th_deg.to_radians();
        let s = a * th.cos() + (self.rod * self.rod - (a * th.sin()).powi(2)).sqrt();
        self.vc() + PI / 4.0 * self.bore * self.bore * (self.rod + a - s)
    }
    fn disp_l(&self) -> f64 { self.vd() * self.cyl as f64 * 1e3 }
}

#[derive(Clone, Copy, Debug)]
struct Op {
    rpm: f64,
    /// Fresh air trapped per cylinder, kg.
    m_air: f64,
    lambda: f64,
    /// Residual + EGR mass fraction of the trapped charge.
    xr: f64,
    /// Fresh-charge temperature at IVC (manifold + heating), K.
    t_fresh: f64,
    t_res: f64,
    spark_btdc: f64,
    octane: f64,
    t_wall: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Out {
    imep_g: f64, // bar, IVC..EVO work over Vd (gross, closed part)
    pmax: f64,   // bar
    th_pmax: f64,
    th50: f64,
    knock_xb: Option<f64>, // burned fraction at auto-ignition onset
    q_wall_frac: f64,
    q_fuel: f64,
    t_evo: f64,
    p_evo: f64,
    burn_deg: f64,
}

/// Laminar flame speed of gasoline (Metghalchi & Keck form, indolene constants), m/s.
fn s_lam(phi: f64, t_u: f64, p_atm: f64, xd: f64) -> f64 {
    let (bm, bphi, phim) = (0.2758, -0.7834, 1.13);
    let s0 = (bm + bphi * (phi - phim).powi(2)).max(0.02);
    let alpha = 2.18 - 0.8 * (phi - 1.0);
    let beta = -0.16 + 0.22 * (phi - 1.0);
    s0 * (t_u / 298.0).powf(alpha) * p_atm.max(0.05).powf(beta) * (1.0 - 2.06 * xd.max(0.0).powf(0.77)).max(0.05)
}

/// Heat released per unit of the fuel that a stoichiometric charge would burn, relative (rich: CO/H2 left).
fn rich_factor(lambda: f64) -> f64 {
    if lambda >= 1.0 { 1.0 / lambda } else { let r = 1.0 - lambda; 1.0 + 0.5 * r - 2.0 * r * r }
}

fn cycle(g: &Geo, op: &Op, h: f64) -> Out {
    const LHV: f64 = 43.4e6;
    const AFS: f64 = 14.64;
    let m_fuel = op.m_air / (AFS * op.lambda);
    let m_tot = (op.m_air + m_fuel) / (1.0 - op.xr);
    let t_ivc = (1.0 - op.xr) * op.t_fresh + op.xr * op.t_res;
    let th_ivc = -180.0 + g.ivc_abdc;
    let th_evo = 180.0 - g.evo_bbdc;
    let v_ivc = g.vol(th_ivc);
    let mut p = m_tot * R_AIR * t_ivc / v_ivc;
    let p_ivc = p;
    // Energy that can be released (combustion efficiency 0.97 at lambda >= 1).
    let q_fuel = op.m_air / AFS * LHV * 0.97 * rich_factor(op.lambda);
    // Burn duration (Hires-style): burn_ref x (N/3000)^(1/3) x (nu/S_L ratio)^BURN_E at motored TDC.
    let phi = 1.0 / op.lambda;
    let sl_ref = s_lam(1.0, 700.0, 20.0, 0.08);
    let th_sp = -op.spark_btdc;
    let v_sp = g.vol(0.0); // burn-rate conditions at motored TDC, so spark only phases the burn
    let p_sp_atm = p_ivc * (v_ivc / v_sp).powf(1.33) / 101325.0;
    let t_sp = t_ivc * (v_ivc / v_sp).powf(0.33);
    let sl = s_lam(phi, t_sp, p_sp_atm, op.xr);
    let nu_ratio = (t_sp / 700.0).powf(1.7) * (20.0 / p_sp_atm);
    let burn = g.burn_ref_deg * (op.rpm / 3000.0).powf(1.0 / 3.0) * (nu_ratio * sl_ref / sl).powf(unsafe { BURN_E });
    // Misfire rule (INFERENCE): outside lambda 0.5..1.6, or a 0-100 % burn longer than 150 deg.
    let q_fuel = if op.lambda < 0.5 || op.lambda > 1.6 || burn > 150.0 { 0.0 } else { q_fuel };
    let (a_w, m_w) = (5.0, 2.0);
    let sp = 2.0 * g.stroke * op.rpm / 60.0;
    let area_head = 2.2 * PI / 4.0 * g.bore * g.bore; // head + piston crown
    let dt_per_deg = 1.0 / (6.0 * op.rpm);
    let mut th = th_ivc;
    let mut v = v_ivc;
    let mut xb = 0.0;
    let mut work = 0.0;
    let mut qw = 0.0;
    let mut lw = 0.0;
    let mut knock = None;
    let mut out = Out { burn_deg: burn, q_fuel, ..Default::default() };
    let gu = 1.33;
    let mut got50 = false;
    while th < th_evo {
        let th2 = (th + h).min(th_evo);
        let v2 = g.vol(th2);
        let xb2 = if th2 <= th_sp { 0.0 } else { 1.0 - (-a_w * ((th2 - th_sp) / burn).min(1.6).powf(m_w + 1.0)).exp() };
        let dq = q_fuel * (xb2 - xb);
        let t = p * v / (m_tot * R_AIR);
        let gamma = (1.392 - 8.13e-5 * t).clamp(1.22, 1.40);
        // Woschni (Heywood form): h = 3.26 B^-0.2 p[kPa]^0.8 T^-0.55 w^0.8
        let p_mot = p_ivc * (v_ivc / v).powf(1.33);
        let c2 = if th > th_sp { 3.24e-3 } else { 0.0 };
        let w = 2.28 * sp + c2 * g.vd() * t_ivc / (p_ivc * v_ivc) * (p - p_mot).max(0.0);
        let hc = unsafe { HT_MULT } * 3.26 * g.bore.powf(-0.2) * (p / 1000.0).powf(0.8) * t.powf(-0.55) * w.powf(0.8);
        let x_pos = g.vc() / (PI / 4.0 * g.bore * g.bore) + (v - g.vc()) / (PI / 4.0 * g.bore * g.bore);
        let area = area_head + PI * g.bore * x_pos;
        let dqw = hc * area * (t - op.t_wall) * (th2 - th) * dt_per_deg;
        let dv = v2 - v;
        let vm = 0.5 * (v + v2);
        let p2 = p + ((gamma - 1.0) * (dq - dqw) - gamma * p * dv) / vm;
        work += 0.5 * (p + p2) * dv;
        qw += dqw;
        // End gas (unburned), isentropic from IVC.
        if knock.is_none() && xb2 < 0.99 {
            let tu = t_ivc * (p2 / p_ivc).powf((gu - 1.0) / gu);
            let tau_ms = unsafe { TAU_M } * g.tau_mult * 17.68 * (op.octane / 100.0).powf(3.402) * (p2 / 101325.0).powf(-1.7) * (3800.0 / tu).exp();
            lw += (th2 - th) * dt_per_deg * 1e3 / tau_ms;
            if lw >= 1.0 && xb2 > 0.0 {
                knock = Some(xb2);
            }
        }
        if p2 > out.pmax { out.pmax = p2; out.th_pmax = th2; }
        if !got50 && xb2 >= 0.5 { out.th50 = th2; got50 = true; }
        p = p2;
        v = v2;
        xb = xb2;
        th = th2;
    }
    out.imep_g = work / g.vd() / 1e5;
    out.pmax /= 1e5;
    out.knock_xb = knock;
    out.q_wall_frac = if q_fuel > 0.0 { qw / q_fuel } else { 0.0 };
    out.t_evo = p * v / (m_tot * R_AIR);
    out.p_evo = p / 1e5;
    out
}


/// Per-definition precompute: volume and wall area at each step from IVC to EVO.
struct Pre { th0: f64, h: f64, v: Vec<f64>, lnv: Vec<f64>, area: Vec<f64>, k_b: f64 }
fn pre(g: &Geo, h: f64) -> Pre {
    let th0 = -180.0 + g.ivc_abdc;
    let th1 = 180.0 - g.evo_bbdc;
    let n = ((th1 - th0) / h).ceil() as usize + 1;
    let ap = PI / 4.0 * g.bore * g.bore;
    let mut v = Vec::with_capacity(n);
    let mut area = Vec::with_capacity(n);
    for i in 0..n {
        let vv = g.vol((th0 + i as f64 * h).min(th1));
        v.push(vv);
        area.push(2.2 * ap + PI * g.bore * vv / ap);
    }
    let lnv = v.iter().map(|x: &f64| x.ln()).collect();
    Pre { th0, h, v, lnv, area, k_b: 3.26 * g.bore.powf(-0.2) }
}

/// Same physics as `cycle`, log-domain powers, tables for V and area.
fn cycle_fast(g: &Geo, pr: &Pre, op: &Op) -> Out {
    const LHV: f64 = 43.4e6;
    const AFS: f64 = 14.64;
    let ht = unsafe { HT_MULT };
    let taum = unsafe { TAU_M };
    let m_fuel = op.m_air / (AFS * op.lambda);
    let m_tot = (op.m_air + m_fuel) / (1.0 - op.xr);
    let mr = m_tot * R_AIR;
    let t_ivc = (1.0 - op.xr) * op.t_fresh + op.xr * op.t_res;
    let v_ivc = pr.v[0];
    let mut p = mr * t_ivc / v_ivc;
    let p_ivc = p;
    let ln_pivc = p_ivc.ln();
    let q_fuel = op.m_air / AFS * LHV * 0.97 * rich_factor(op.lambda);
    let phi = 1.0 / op.lambda;
    let sl_ref = s_lam(1.0, 700.0, 20.0, 0.08);
    let th_sp = -op.spark_btdc;
    let v_tdc = g.vc();
    let p_sp_atm = p_ivc * (v_ivc / v_tdc).powf(1.33) / 101325.0;
    let t_sp = t_ivc * (v_ivc / v_tdc).powf(0.33);
    let sl = s_lam(phi, t_sp, p_sp_atm, op.xr);
    let nu_ratio = (t_sp / 700.0).powf(1.7) * (20.0 / p_sp_atm);
    let burn = g.burn_ref_deg * (op.rpm / 3000.0).powf(1.0 / 3.0) * (nu_ratio * sl_ref / sl).powf(unsafe { BURN_E });
    let inv_burn = 1.0 / burn;
    let sp = 2.0 * g.stroke * op.rpm / 60.0;
    let dt = pr.h / (6.0 * op.rpm);
    let c_w = 3.24e-3 * g.vd() * t_ivc / (p_ivc * v_ivc);
    // ln tau = ln(17.68 taum (ON/100)^3.402) - 1.7 ln(p/101325) + 3800/Tu, ln Tu = ln Tivc + k (ln p - ln pivc)
    let ln_a = (taum * g.tau_mult * 17.68).ln() + 3.402 * (op.octane / 100.0).ln() + 1.7 * 101325f64.ln();
    let ku = 0.33 / 1.33;
    let mut xb = 0.0;
    let (mut work, mut qw, mut lw) = (0.0, 0.0, 0.0);
    let mut knock = None;
    let mut out = Out { burn_deg: burn, q_fuel, ..Default::default() };
    let mut got50 = false;
    let n = pr.v.len();
    for i in 1..n {
        let th2 = pr.th0 + i as f64 * pr.h;
        let (v, v2) = (pr.v[i - 1], pr.v[i]);
        let z = (th2 - th_sp) * inv_burn;
        let xb2 = if z <= 0.0 { 0.0 } else { let z = z.min(1.6); 1.0 - (-5.0 * z * z * z).exp() };
        let dq = q_fuel * (xb2 - xb);
        let t = p * v / mr;
        let gamma = (1.392 - 8.13e-5 * t).clamp(1.22, 1.40);
        let lnp = p.ln();
        let p_mot = (ln_pivc + 1.33 * (pr.lnv[0] - pr.lnv[i - 1])).exp();
        let w = 2.28 * sp + if th2 - pr.h > th_sp { c_w * (p - p_mot).max(0.0) } else { 0.0 };
        let hc = ht * pr.k_b * (0.8 * (lnp - 6.907755) - 0.55 * t.ln() + 0.8 * w.ln()).exp();
        let dqw = hc * pr.area[i - 1] * (t - op.t_wall) * dt;
        let dv = v2 - v;
        let p2 = p + ((gamma - 1.0) * (dq - dqw) - gamma * p * dv) / (0.5 * (v + v2));
        work += 0.5 * (p + p2) * dv;
        qw += dqw;
        if knock.is_none() && xb2 < 0.99 {
            let lnp2 = p2.ln();
            let tu = t_ivc * (ku * (lnp2 - ln_pivc)).exp();
            let tau_ms = (ln_a - 1.7 * lnp2 + 3800.0 / tu).exp();
            lw += dt * 1e3 / tau_ms;
            if lw >= 1.0 && xb2 > 0.0 { knock = Some(xb2); }
        }
        if p2 > out.pmax { out.pmax = p2; out.th_pmax = th2; }
        if !got50 && xb2 >= 0.5 { out.th50 = th2; got50 = true; }
        p = p2;
        xb = xb2;
    }
    out.imep_g = work / g.vd() / 1e5;
    out.pmax /= 1e5;
    out.knock_xb = knock;
    out.q_wall_frac = qw / q_fuel;
    out.t_evo = p * pr.v[n - 1] / mr;
    out.p_evo = p / 1e5;
    out
}

fn bench_fast(g: &Geo) {
    let op = op_wot(g, 3200.0, 0.85, 0.85, 22.0, 87.0);
    for h in [1.0, 2.0, 3.0, 4.0] {
        let pr = pre(g, h);
        let o = cycle_fast(g, &pr, &op);
        let r = cycle(g, &op, 0.25);
        let n = 400_000;
        let t0 = Instant::now();
        let mut acc = 0.0;
        for i in 0..n {
            let op = Op { rpm: 800.0 + (i % 5000) as f64, spark_btdc: 10.0 + (i % 30) as f64, ..op };
            acc += cycle_fast(g, &pr, &op).imep_g;
        }
        let ns = t0.elapsed().as_nanos() as f64 / n as f64;
        println!("fast h {h}: {ns:.0} ns/event, {} steps; IMEPg {:.3} vs {:.3} at 0.25 deg ({:+.2} %), pmax {:.2} vs {:.2}, knock {:?} vs {:?} (chk {acc:.1})", pr.v.len(), o.imep_g, r.imep_g, (o.imep_g / r.imep_g - 1.0) * 100.0, o.pmax, r.pmax, o.knock_xb, r.knock_xb);
    }
}

fn wot_op(g: &Geo, rpm: f64, ve: f64, octane: f64) -> Op { op_wot(g, rpm, ve, 0.85, 0.0, octane) }

fn solve_ve(g: &Geo, rpm: f64, target: f64, octane: f64) -> (f64, f64, f64, f64, Out) {
    let mut ve = 0.8;
    let mut r = (0.0, 0.0, 0.0, Out::default());
    for _ in 0..40 {
        let op = wot_op(g, rpm, ve, octane);
        let (s_mbt, _) = mbt(g, op);
        let s_bl = borderline(g, op).unwrap_or(0.0);
        let s = s_mbt.min(s_bl);
        let o = cycle(g, &Op { spark_btdc: s, ..op }, 1.0);
        let t = torque(g, &o, rpm, 100.0, 108.0);
        r = (s_mbt, s_bl, t, o);
        ve *= (target / t).powf(0.9);
    }
    (ve, r.0, r.1, r.2, r.3)
}

fn calib() {
    let mut f50 = Geo { name: "5.0 HO (A9L)", bore: 0.1016, stroke: 0.0762, rod: 0.1293, cr: 9.0, cyl: 8, burn_ref_deg: 62.0, ivc_abdc: 60.0, evo_bbdc: 55.0, cf: (0.55, 0.006, 0.05, 0.0010), tau_mult: 1.0 };
    println!("settings: BURN_E {} HT {} (TAU found below)", unsafe { BURN_E }, unsafe { HT_MULT });
    // Step 1: friction intercept A from the warm idle balance: ROM feed-forward 0.75 lb/min (20.4 kg/h)
    // at 672 RPM and ~20 deg must give zero net torque (neutral). Idle MAP from an assumed idle VE.
    let m_air_cyl = 20.4 / 3600.0 / (672.0 / 120.0) / 8.0;
    let op = Op { rpm: 672.0, m_air: m_air_cyl, lambda: 1.0, xr: 0.15, t_fresh: 330.0, t_res: 900.0, spark_btdc: 20.0, octane: 87.0, t_wall: 450.0 };
    let o = cycle(&f50, &op, 1.0);
    let (smbt, om) = mbt(&f50, op);
    println!("\n[1] idle 672 rpm, 126 mg/cyl, xr 0.15, 20 deg: IMEPg {:.3} bar; MBT {smbt:.1} (IMEPg {:.3}); burn {:.0} deg; qwall {:.2}", o.imep_g, om.imep_g, o.burn_deg, o.q_wall_frac);
    for s in [20.0, 25.0, 30.0] { let o = cycle(&f50, &Op { spark_btdc: s, ..op }, 1.0); print!("  {s} deg -> {:.3} bar;", o.imep_g); }
    println!();
    for idle_ve in [0.8, 0.6, 0.5] {
        let p_man = m_air_cyl * R_AIR * 303.0 / (idle_ve * f50.vd()) / 1000.0;
        let pmep = (102.0 - p_man) / 100.0;
        let sf = 672.0 * PI / 30.0 * f50.stroke / 2.0;
        let a = o.imep_g - pmep - (f50.cf.1 * o.pmax + f50.cf.2 * sf + f50.cf.3 * sf * sf);
        println!("  idle VE {idle_ve}: MAP {p_man:.0} kPa, PMEP {pmep:.2} bar -> friction+accessory intercept A = {a:.2} bar");
    }
    let p_man = m_air_cyl * R_AIR * 303.0 / (0.8 * f50.vd()) / 1000.0;
    let sf = 672.0 * PI / 30.0 * f50.stroke / 2.0;
    f50.cf.0 = o.imep_g - (102.0 - p_man) / 100.0 - (f50.cf.1 * o.pmax + f50.cf.2 * sf + f50.cf.3 * sf * sf);
    println!("  using A = {:.3} bar (idle VE 0.8 assumption)", f50.cf.0);

    // Step 2: TAU so that the stock A9L WOT spark (fn9504: 2600 22.5, 3500 22, 5000 26 deg) sits at least
    // 2 deg below borderline on ON 87, at VE from the ROM's Peak_load fn9C90 / 0.938.
    let stock = [(2600.0, 22.5, 0.777 / 0.938), (3500.0, 22.0, 0.855 / 0.938), (5000.0, 26.0, 0.79 / 0.938)];
    let mut tau = 1.0;
    loop {
        unsafe { TAU_M = tau; }
        let ok = stock.iter().all(|&(rpm, sp, ve)| borderline(&f50, wot_op(&f50, rpm, ve, 87.0)).unwrap_or(60.0) >= sp + 2.0);
        if ok || tau > 5.0 { break; }
        tau += 0.05;
    }
    println!("\n[2] TAU = {tau:.2} (smallest that leaves >= 2 deg margin on ON 87 at stock WOT spark)");
    for &(rpm, sp, ve) in &stock {
        let op = wot_op(&f50, rpm, ve, 87.0);
        let (m, _) = mbt(&f50, op);
        println!("  {rpm} rpm VE {ve:.3}: stock {sp}, MBT {m:.1}, borderline ON87 {:?}, ON91 {:?}, ON95 {:?}", borderline(&f50, op), borderline(&f50, wot_op(&f50, rpm, ve, 91.0)), borderline(&f50, wot_op(&f50, rpm, ve, 95.0)));
    }

    // Step 3: VE to meet published ratings (same TAU, same Chen-Flynn b,c,d; A scaled for 6-cyl as same MEP).
    let boa = Geo { name: "2.9 24v BOA", bore: 0.093, stroke: 0.072, rod: 0.1392, cr: 9.7, cyl: 6, burn_ref_deg: 50.0, ivc_abdc: 50.0, evo_bbdc: 50.0, cf: f50.cf, tau_mult: 1.0 };
    let dur = Geo { name: "2.5 Duratec", bore: 0.0824, stroke: 0.0795, rod: 0.1381, cr: 9.7, cyl: 6, burn_ref_deg: 50.0, ivc_abdc: 50.0, evo_bbdc: 50.0, cf: f50.cf, tau_mult: 1.0 };
    println!("\n[3] VE needed at min(MBT, borderline) spark, lambda 0.85, 100 kPa / 303 K manifold, 108 kPa exhaust");
    let pts: [(&Geo, f64, f64, f64, &str); 8] = [
        (&f50, 3000.0, 372.9, 87.0, "5.0 1993 rating 275 lb-ft @ 3000"),
        (&f50, 4200.0, 347.6, 87.0, "5.0 1993 rating 205 hp @ 4200"),
        (&f50, 3200.0, 407.0, 87.0, "5.0 1987-92 rating 300 lb-ft @ 3200"),
        (&f50, 4200.0, 381.5, 87.0, "5.0 1987-92 rating 225 hp @ 4200"),
        (&boa, 4500.0, 275.0, 91.0, "BOA 275 Nm @ 4500 (ON 91)"),
        (&boa, 5750.0, 238.2, 91.0, "BOA 195 PS @ 5750 (ON 91)"),
        (&dur, 4250.0, 220.0, 91.0, "Duratec 220 Nm @ 4250 (ON 91)"),
        (&dur, 6250.0, 191.0, 91.0, "Duratec 170 PS @ 6250 (ON 91)"),
    ];
    for (g, rpm, target, oct, label) in pts {
        let (ve, smbt, sbl, t, o) = solve_ve(g, rpm, target, oct);
        let t_exh = o.t_evo * (1.08 / o.p_evo).powf(0.25);
        println!("  {label}: VE {ve:.3} (Load {:.3}); MBT {smbt:.1}, borderline {sbl:.1}; {t:.1} Nm; IMEPg {:.2}, FMEP {:.2} bar; pmax {:.0} bar; wall {:.2}; burn {:.0}; blowdown T {:.0} C", ve * 0.938, o.imep_g, fmep(g, rpm, o.pmax), o.pmax, o.q_wall_frac, o.burn_deg, t_exh - 273.15);
    }

    // Step 4: borderline vs octane.
    println!("\n[4] borderline spark (onset before 95 % burned) vs octane, WOT lambda 0.85, VE 0.85");
    for (g, rpm) in [(&f50, 3000.0), (&boa, 4500.0), (&dur, 4250.0)] {
        let mut line = format!("  {} @ {rpm}:", g.name);
        for oct in [85.0, 87.0, 89.0, 91.0, 93.0, 95.0] { line += &format!(" ON{oct:.0} {:?};", borderline(g, wot_op(g, rpm, 0.85, oct))); }
        let (m, _) = mbt(g, wot_op(g, rpm, 0.85, 91.0));
        println!("{line} MBT {m:.1}");
    }

    // Step 5: lambda sweep incl. misfire rule; dilution sweep at part load.
    println!("\n[5] lambda sweep, 5.0 3000 rpm VE 0.855 at MBT");
    for lam in [0.45, 0.6, 0.75, 0.85, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5, 1.6, 1.7] {
        let op = op_wot(&f50, 3000.0, 0.855, lam, 0.0, 95.0);
        let (s, o) = mbt(&f50, op);
        println!("  lambda {lam:.2}: MBT {s:.1}, IMEPg {:.2}, burn {:.0}", o.imep_g, o.burn_deg);
    }
    println!("  part load 2000 rpm, 60 kPa-equivalent charge, residual/EGR sweep at MBT:");
    for xr in [0.05, 0.10, 0.15, 0.20, 0.25, 0.30] {
        let op = Op { rpm: 2000.0, m_air: air(&f50, 0.8, 60.0, 303.0), lambda: 1.0, xr, t_fresh: 330.0, t_res: 900.0, spark_btdc: 0.0, octane: 91.0, t_wall: 450.0 };
        let (s, o) = mbt(&f50, op);
        println!("    xr {xr:.2}: MBT {s:.1}, IMEPg {:.2}, burn {:.0}", o.imep_g, o.burn_deg);
    }
}

fn fmep(g: &Geo, rpm: f64, pmax: f64) -> f64 {
    let sf = rpm * PI / 30.0 * g.stroke / 2.0;
    g.cf.0 + g.cf.1 * pmax + g.cf.2 * sf + g.cf.3 * sf * sf
}

/// Fresh air per cylinder at VE, manifold kPa and K.
fn air(g: &Geo, ve: f64, p_kpa: f64, t: f64) -> f64 { ve * p_kpa * 1e3 / (R_AIR * t) * g.vd() }

fn op_wot(g: &Geo, rpm: f64, ve: f64, lambda: f64, spark: f64, octane: f64) -> Op {
    Op { rpm, m_air: air(g, ve, 100.0, 303.0), lambda, xr: 0.05, t_fresh: 330.0, t_res: 1000.0, spark_btdc: spark, octane, t_wall: 450.0 }
}

/// Net torque, N*m, with pumping (p_exh - p_man) and Chen-Flynn friction.
fn torque(g: &Geo, o: &Out, rpm: f64, p_man_kpa: f64, p_exh_kpa: f64) -> f64 {
    let bmep = o.imep_g - (p_exh_kpa - p_man_kpa) / 100.0 - fmep(g, rpm, o.pmax);
    bmep * 1e5 * g.vd() * g.cyl as f64 / (4.0 * PI)
}

fn mbt(g: &Geo, op: Op) -> (f64, Out) {
    let mut best = (0.0, Out::default());
    let mut s = 0.0;
    while s <= 60.0 {
        let o = cycle(g, &Op { spark_btdc: s, ..op }, 1.0);
        if o.imep_g > best.1.imep_g { best = (s, o); }
        s += 0.5;
    }
    best
}

fn borderline(g: &Geo, op: Op) -> Option<f64> {
    // Most advance with onset at xb >= 0.95 (or none).
    let mut s = 0.0;
    let mut last_ok = None;
    while s <= 60.0 {
        let o = cycle(g, &Op { spark_btdc: s, ..op }, 1.0);
        match o.knock_xb { Some(x) if x < 0.95 => return last_ok, _ => last_ok = Some(s) }
        s += 0.5;
    }
    last_ok
}

fn idle_debug(g: &Geo) {
    let m_air_cyl = 20.4 / 3600.0 / (672.0 / 120.0) / 8.0;
    for ht in [unsafe { HT_MULT }] {
        let op0 = Op { rpm: 672.0, m_air: m_air_cyl, lambda: 1.0, xr: 0.15, t_fresh: 330.0, t_res: 900.0, spark_btdc: 0.0, octane: 87.0, t_wall: 450.0 };
        let (sm, om) = mbt(g, op0);
        let o3 = cycle(g, &Op { rpm: 3200.0, m_air: air(g, 0.85, 100.0, 303.0), lambda: 0.85, xr: 0.05, t_fresh: 330.0, t_res: 1000.0, spark_btdc: 0.0, octane: 87.0, t_wall: 450.0 }, 1.0);
        let (s3, o3m) = mbt(g, Op { rpm: 3200.0, m_air: air(g, 0.85, 100.0, 303.0), lambda: 0.85, xr: 0.05, t_fresh: 330.0, t_res: 1000.0, spark_btdc: 0.0, octane: 87.0, t_wall: 450.0 });
        let _ = o3;
        println!("MBT idle {sm:.1} (50% @ {:.0}, burn {:.0}, qwall {:.2}, IMEPg {:.2}); MBT WOT3200 {s3:.1} (50% @ {:.0}, burn {:.0}, qwall {:.2})", om.th50, om.burn_deg, om.q_wall_frac, om.imep_g, o3m.th50, o3m.burn_deg, o3m.q_wall_frac);
        for s in [10.0, 20.0, 30.0, 40.0, 50.0] {
            let op = Op { rpm: 672.0, m_air: m_air_cyl, lambda: 1.0, xr: 0.15, t_fresh: 330.0, t_res: 900.0, spark_btdc: s, octane: 87.0, t_wall: 450.0 };
            let o = cycle(g, &op, 1.0);
            println!("idle ht {ht} spark {s}: IMEPg {:.3} burn {:.0} 50% @ {:.0} pmax {:.1} @ {:.0} qwall {:.2}", o.imep_g, o.burn_deg, o.th50, o.pmax, o.th_pmax, o.q_wall_frac);
        }
    }
}

fn main() {
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    unsafe { BURN_E = env("BURN_E", 0.6667); HT_MULT = env("HT", 0.6); TAU_M = env("TAU", 1.4); }
    if std::env::args().any(|a| a == "calib") { calib(); return; }
    if std::env::args().any(|a| a == "fast") { bench_fast(&Geo { name: "5.0", bore: 0.1016, stroke: 0.0762, rod: 0.1293, cr: 9.0, cyl: 8, burn_ref_deg: 62.0, ivc_abdc: 60.0, evo_bbdc: 55.0, cf: (0.55, 0.006, 0.05, 0.0010), tau_mult: 1.0 }); return; }
    if std::env::args().any(|a| a == "idle") { idle_debug(&Geo { name: "5.0", bore: 0.1016, stroke: 0.0762, rod: 0.1293, cr: 9.0, cyl: 8, burn_ref_deg: 62.0, ivc_abdc: 60.0, evo_bbdc: 55.0, cf: (0.55, 0.006, 0.05, 0.0010), tau_mult: 1.0 }); return; }
    // Geometry: FACT (sources in the report) except rod lengths and valve events (INFERENCE).
    let ford50 = Geo { name: "5.0 HO (A9L)", bore: 0.1016, stroke: 0.0762, rod: 0.1293, cr: 9.0, cyl: 8, burn_ref_deg: 62.0, ivc_abdc: 60.0, evo_bbdc: 55.0, cf: (0.55, 0.006, 0.05, 0.0010), tau_mult: 1.0 };
    let boa = Geo { name: "2.9 24v BOA", bore: 0.093, stroke: 0.072, rod: 0.1392, cr: 9.7, cyl: 6, burn_ref_deg: 50.0, ivc_abdc: 50.0, evo_bbdc: 50.0, cf: (0.50, 0.006, 0.05, 0.0010), tau_mult: 1.0 };
    let dur = Geo { name: "2.5 Duratec", bore: 0.0824, stroke: 0.0795, rod: 0.1381, cr: 9.7, cyl: 6, burn_ref_deg: 50.0, ivc_abdc: 50.0, evo_bbdc: 50.0, cf: (0.45, 0.006, 0.05, 0.0010), tau_mult: 1.0 };

    for g in [&ford50, &boa, &dur] {
        println!("{}: {:.3} L, Vc {:.1} cc, CR {}", g.name, g.disp_l(), g.vc() * 1e6, g.cr);
    }

    // 1. Spark sweep at 5.0 WOT 3200 rpm: MBT and torque.
    println!("\n== spark sweep, 5.0 WOT 3200 rpm, VE 0.85, lambda 0.85 ==");
    for s in [10.0, 15.0, 20.0, 22.0, 25.0, 28.0, 30.0, 35.0, 40.0] {
        let op = op_wot(&ford50, 3200.0, 0.85, 0.85, s, 87.0);
        let o = cycle(&ford50, &op, 1.0);
        println!("spark {s:4.1}: IMEPg {:.2} bar  pmax {:.1} bar @ {:.1}  50% @ {:.1}  T {:.0} Nm  knock xb {:?}  Tevo {:.0} K  qwall {:.2}", o.imep_g, o.pmax, o.th_pmax, o.th50, torque(&ford50, &o, 3200.0, 100.0, 108.0), o.knock_xb, o.t_evo, o.q_wall_frac);
    }

    // 2. Solve VE to hit the published torque at MBT (or borderline), each engine.
    // (engine, rpm, target Nm, lambda, octane)
    let pts: [(&Geo, f64, f64, f64, f64, &str); 8] = [
        (&ford50, 3000.0, 372.9, 0.85, 87.0, "5.0 1993 rating 275 lb-ft @ 3000"),
        (&ford50, 4200.0, 347.6, 0.85, 87.0, "5.0 1993 rating 205 hp @ 4200"),
        (&ford50, 3200.0, 407.0, 0.85, 87.0, "5.0 peak torque 300 lb-ft @ 3200"),
        (&ford50, 4200.0, 381.5, 0.85, 87.0, "5.0 peak power 225 hp @ 4200"),
        (&boa, 4500.0, 275.0, 0.85, 91.0, "BOA 275 Nm @ 4500"),
        (&boa, 5750.0, 238.2, 0.85, 91.0, "BOA 195 PS @ 5750"),
        (&dur, 4250.0, 220.0, 0.85, 91.0, "Duratec 220 Nm @ 4250"),
        (&dur, 6250.0, 191.0, 0.85, 91.0, "Duratec 170 PS @ 6250"),
    ];
    println!("\n== VE needed at MBT-or-borderline spark to match published figures ==");
    for (g, rpm, target, lam, octane, label) in pts {
        let mut ve = 0.5;
        let mut res = (0.0, 0.0, 0.0, 0.0, None);
        for _ in 0..40 {
            let op = op_wot(g, rpm, ve, lam, 0.0, octane);
            let (s_mbt, _) = mbt(g, op);
            let s_bl = borderline(g, op).unwrap_or(0.0);
            let s = s_mbt.min(s_bl);
            let o = cycle(g, &Op { spark_btdc: s, ..op }, 1.0);
            let t = torque(g, &o, rpm, 100.0, 108.0);
            res = (s_mbt, s_bl, t, o.imep_g, Some(o));
            ve *= (target / t).powf(0.9);
        }
        let o = res.4.unwrap();
        let fm = fmep(g, rpm, o.pmax);
        let t_exh = o.t_evo * (1.08 / o.p_evo).powf(0.25);
        println!("{label}: blowdown T_exh {:.0} K ({:.0} C), p_evo {:.1} bar", t_exh, t_exh - 273.15, o.p_evo);
        println!("{label}: VE {:.3}  MBT {:.1}  borderline {:.1}  torque {:.1}  IMEPg {:.2} FMEP {:.2} bar  pmax {:.1}  Tevo {:.0} K  qwall {:.2}  burn {:.0} deg", ve, res.0, res.1, res.2, res.3, fm, o.pmax, o.t_evo, o.q_wall_frac, o.burn_deg);
    }

    // 3. Borderline spark vs octane, 5.0 at 3200 WOT, VE 0.85.
    println!("\n== borderline spark vs octane (onset before xb 0.95), WOT VE 0.85 lambda 0.85 ==");
    for (g, rpm) in [(&ford50, 3200.0), (&boa, 4500.0), (&dur, 4250.0)] {
        let mut line = format!("{} @ {rpm}:", g.name);
        for oct in [80.0, 85.0, 87.0, 91.0, 95.0, 98.0] {
            let op = op_wot(g, rpm, 0.85, 0.85, 0.0, oct);
            line += &format!("  ON{oct:.0} {:?}", borderline(g, op));
        }
        let (m, _) = mbt(g, op_wot(g, rpm, 0.85, 0.85, 0.0, 91.0));
        println!("{line}  (MBT {m:.1})");
    }

    // 4. Idle: what IMEPg does the 5.0 make at the ROM's 0.75 lb/min (20.4 kg/h) at 672 rpm, 20 deg?
    println!("\n== 5.0 warm idle, 20.4 kg/h at 672 rpm ==");
    let m_air_cyl = 20.4 / 3600.0 / (672.0 / 120.0) / 8.0;
    for (xr, s) in [(0.12, 20.0), (0.15, 20.0), (0.15, 30.0), (0.15, 40.0), (0.20, 20.0)] {
        let op = Op { rpm: 672.0, m_air: m_air_cyl, lambda: 1.0, xr, t_fresh: 330.0, t_res: 900.0, spark_btdc: s, octane: 87.0, t_wall: 450.0 };
        let o = cycle(&ford50, &op, 1.0);
        let (smbt, _) = mbt(&ford50, op);
        // manifold pressure that traps this air at VE 0.8: p = m R T / (VE Vd)
        let p_man = m_air_cyl * R_AIR * 303.0 / (0.80 * ford50.vd()) / 1000.0;
        let fm = fmep(&ford50, 672.0, o.pmax);
        println!("xr {xr} spark {s}: IMEPg {:.2} bar, MBT {smbt:.1}, p_man ~{p_man:.0} kPa, pumping {:.2} bar, CF fmep {:.2} bar -> net {:.2} bar; burn {:.0} deg", o.imep_g, (102.0 - p_man) / 100.0, fm, o.imep_g - (102.0 - p_man) / 100.0 - fm, o.burn_deg);
    }

    // 5. Lambda sweep at WOT 3200 (5.0, 22 deg): where is best power, how lean misfires.
    println!("\n== lambda sweep 5.0 WOT 3200 rpm at MBT ==");
    for lam in [0.65, 0.75, 0.85, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5, 1.7] {
        let op = op_wot(&ford50, 3200.0, 0.85, lam, 0.0, 87.0);
        let (s, o) = mbt(&ford50, op);
        println!("lambda {lam:.2}: MBT {s:.1}  IMEPg {:.2}  burn {:.0} deg  50% @ {:.1}", o.imep_g, o.burn_deg, o.th50);
    }

    // 6. Step size accuracy and cost.
    println!("\n== step size: 1 vs 2 vs 4 deg ==");
    let op = op_wot(&ford50, 3200.0, 0.85, 0.85, 22.0, 87.0);
    for h in [0.5, 1.0, 2.0, 4.0] {
        let o = cycle(&ford50, &op, h);
        println!("h {h}: IMEPg {:.3} pmax {:.2} knock {:?}", o.imep_g, o.pmax, o.knock_xb);
    }
    for h in [1.0, 2.0, 4.0] {
        let n = 200_000;
        let t0 = Instant::now();
        let mut acc = 0.0;
        for i in 0..n {
            let op = Op { rpm: 800.0 + (i % 5000) as f64, spark_btdc: 10.0 + (i % 30) as f64, ..op };
            acc += cycle(&ford50, &op, h).imep_g;
        }
        let ns = t0.elapsed().as_nanos() as f64 / n as f64;
        println!("h {h}: {ns:.0} ns per event (checksum {acc:.3})");
    }
    // Determinism: same input -> bit-identical output.
    let a = cycle(&ford50, &op, 2.0);
    let b = cycle(&ford50, &op, 2.0);
    println!("bit-identical: {}", a.imep_g.to_bits() == b.imep_g.to_bits());
}
