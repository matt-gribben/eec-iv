//! `src/cycle.rs` against the prototype's calibrated run,
//! `docs/plans/evidence/engine-physics/run_calibrated.txt` (from `proto.rs calib`, which ran the
//! reference integrator `cycle(.., 1.0)`: every figure here is at a 1° step unless a test says
//! otherwise). Each assertion checks a printed figure to the digits the file printed.
//!
//! The 5.0 comes from `definitions/engines/ford-302-ho-1989.toml`. The BOA and Duratec rows are
//! built from the prototype's own parameters (IVC/EVO 50/50, burn 50°, the 5.0's friction): the
//! BOA file now carries the BOB-derived 62/56 and its own friction, and there is no Duratec file.

use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::Arc;

use eec_emu::cycle::*;
use eec_emu::defs::{Doc, EngineDef};

/// The prototype's operating-point constants.
const T_MAN: f64 = 303.0;
const P_EXH: f64 = 108e3;

fn engine_50() -> CycleEngine {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("definitions/engines/ford-302-ho-1989.toml");
    let doc = Doc::parse(&std::fs::read_to_string(path).unwrap(), "ford-302-ho-1989").unwrap();
    CycleEngine::from_def(&EngineDef::from_doc(&doc).unwrap())
}

/// `proto.rs` calib(): the BOA as the prototype ran it (placeholder valve events).
fn engine_boa(friction: ChenFlynn) -> CycleEngine {
    CycleEngine { cylinders: 6, bore_m: 0.093, stroke_m: 0.072, rod_m: 0.1392, compression: 9.7, ivc_abdc: 50.0, evo_bbdc: 50.0, burn_ref_deg: 50.0, friction, ..engine_50() }
}

fn engine_duratec(friction: ChenFlynn) -> CycleEngine {
    CycleEngine { cylinders: 6, bore_m: 0.0824, stroke_m: 0.0795, rod_m: 0.1381, compression: 9.7, ivc_abdc: 50.0, evo_bbdc: 50.0, burn_ref_deg: 50.0, friction, ..engine_50() }
}

/// `op_wot`: 100 kPa / 303 K manifold, residual 5 % at 1000 K, walls 450 K.
fn wot(pre: &EnginePre, rpm: f64, ve: f64, lambda: f64, octane: f64) -> CycleIn {
    CycleIn {
        rpm,
        m_air: pre.fresh_air_kg(ve, 100e3, T_MAN),
        lambda,
        xr: 0.05,
        t_fresh: 330.0,
        t_res: 1000.0,
        spark_btdc: 0.0,
        octane,
        t_wall: 450.0,
        fuel: FuelProps::gasoline(),
    }
}

/// Warm idle: the ROM's 0.75 lb/min (20.4 kg/h) at 672 RPM, residual 15 % at 900 K.
fn idle(spark: f64) -> CycleIn {
    CycleIn {
        rpm: 672.0,
        m_air: 20.4 / 3600.0 / (672.0 / 120.0) / 8.0,
        lambda: 1.0,
        xr: 0.15,
        t_fresh: 330.0,
        t_res: 900.0,
        spark_btdc: spark,
        octane: 87.0,
        t_wall: 450.0,
        fuel: FuelProps::gasoline(),
    }
}

/// `actual` rounds to `printed` at `decimals` places.
#[track_caller]
fn printed(actual: f64, printed: f64, decimals: i32, what: &str) {
    let half = 0.5 * 10f64.powi(-decimals) + 1e-9;
    assert!((actual - printed).abs() <= half, "{what}: {actual} does not print as {printed}");
}

/// Friction intercept A (bar) from the warm idle balance at idle VE `ve` (calib step [1]).
fn idle_friction_a(pre: &EnginePre, ve: f64) -> (f64, f64, f64) {
    let o = cycle(pre, &idle(20.0));
    let m = idle(20.0).m_air;
    let p_man_kpa = m * R_GAS * T_MAN / (ve * pre.vd()) / 1000.0;
    let pmep = (102.0 - p_man_kpa) / 100.0;
    let f = pre.eng.friction;
    let sf = 672.0 * PI / 30.0 * pre.eng.stroke_m / 2.0;
    let a = o.imep_g_bar() - pmep - (f.b * o.pmax_pa + f.c * sf + f.d * sf * sf) / 1e5;
    (p_man_kpa, pmep, a)
}

/// The 5.0 with the unrounded friction intercept the prototype used for the rest of its run.
fn calibrated_50() -> Arc<EnginePre> {
    let pre = EnginePre::new(&engine_50(), 1.0);
    let (_, _, a) = idle_friction_a(&pre, 0.8);
    let mut eng = engine_50();
    eng.friction.a = a * 1e5;
    EnginePre::new(&eng, 1.0)
}

#[test]
fn idle_imep_mbt_and_friction_intercept() {
    // [1] idle 672 rpm, 126 mg/cyl, xr 0.15, 20 deg: IMEPg 1.785 bar; MBT 35.5 (IMEPg 1.908);
    //     burn 99 deg; qwall 0.14.  20 deg -> 1.785; 25 -> 1.850; 30 -> 1.892.
    let pre = EnginePre::new(&engine_50(), 1.0);
    let o = cycle(&pre, &idle(20.0));
    printed(o.imep_g_bar(), 1.785, 3, "IMEPg at 20°");
    printed(o.burn_deg, 99.0, 0, "burn");
    printed(o.q_wall_frac(), 0.14, 2, "wall fraction");
    let (s, om) = mbt(&pre, &idle(20.0));
    assert_eq!(s, 35.5);
    printed(om.imep_g_bar(), 1.908, 3, "IMEPg at MBT");
    for (spark, want) in [(20.0, 1.785), (25.0, 1.850), (30.0, 1.892)] {
        let got = cycle(&pre, &idle(spark)).imep_g_bar();
        printed(got, want, 3, "idle IMEPg");
        assert!((got / want - 1.0).abs() < 0.01, "within 1 %");
    }
    // Idle VE 0.8 / 0.6 / 0.5: MAP 22 / 30 / 36 kPa, PMEP 0.80 / 0.72 / 0.66, A 0.81 / 0.88 / 0.94.
    for (ve, map, pmep, a) in [(0.8, 22.0, 0.80, 0.81), (0.6, 30.0, 0.72, 0.88), (0.5, 36.0, 0.66, 0.94)] {
        let (m, p, aa) = idle_friction_a(&pre, ve);
        printed(m, map, 0, "idle MAP");
        printed(p, pmep, 2, "PMEP");
        printed(aa, a, 2, "friction A");
    }
    // "using A = 0.810": the engine file's 0.81 is that value rounded.
    printed(idle_friction_a(&pre, 0.8).2, 0.810, 3, "A used");
}

#[test]
fn knock_multiplier_search_stops_at_1_85() {
    // [2] TAU = 1.85: the smallest of 1.0 + k·0.05 that leaves >= 2° between stock A9L WOT spark
    // (fn9504) and borderline on ON 87, at VE = Peak_load (fn9C90) / 0.938.
    let stock = [(2600.0, 22.5, 0.777 / 0.938), (3500.0, 22.0, 0.855 / 0.938), (5000.0, 26.0, 0.79 / 0.938)];
    let eng = engine_50();
    let mut tau = 1.0;
    let mut k = 0;
    let pre = loop {
        let pre = EnginePre::with_model(&eng, 1.0, Model { knock_tau: tau, ..Model::default() });
        let ok = stock.iter().all(|&(rpm, sp, ve)| borderline(&pre, &wot(&pre, rpm, ve, 0.85, 87.0)).as_proto().unwrap_or(60.0) >= sp + 2.0);
        if ok || tau > 5.0 {
            break pre;
        }
        tau += 0.05;
        k += 1;
    };
    assert_eq!(k, 17);
    printed(tau, 1.85, 2, "TAU");
    assert_eq!(tau, Model::default().knock_tau, "the default is the searched value");
    //  2600 rpm: stock 22.5, MBT 23.5, borderline ON87 25.0, ON91 29.0, ON95 34.0
    //  3500 rpm: stock 22,   MBT 25.5, borderline ON87 29.0, ON91 34.0, ON95 60.0
    //  5000 rpm: stock 26,   MBT 31.0, borderline ON87 60.0, ON91 60.0, ON95 60.0
    let rows = [(0, 23.5, [25.0, 29.0, 34.0]), (1, 25.5, [29.0, 34.0, 60.0]), (2, 31.0, [60.0, 60.0, 60.0])];
    for (i, want_mbt, bls) in rows {
        let (rpm, _, ve) = stock[i];
        assert_eq!(mbt(&pre, &wot(&pre, rpm, ve, 0.85, 87.0)).0, want_mbt, "MBT at {rpm}");
        for (oct, want) in [87.0, 91.0, 95.0].into_iter().zip(bls) {
            assert_eq!(borderline(&pre, &wot(&pre, rpm, ve, 0.85, oct)).as_proto(), Some(want), "{rpm} rpm ON {oct}");
        }
    }
}

/// `solve_ve`: VE that meets `target` N·m at min(MBT, borderline) spark (40 damped steps).
fn solve_ve(pre: &EnginePre, rpm: f64, target: f64, octane: f64) -> (f64, f64, f64, f64, CycleOut) {
    let mut ve = 0.8;
    let mut r = (0.0, 0.0, 0.0, CycleOut::default());
    for _ in 0..40 {
        let op = wot(pre, rpm, ve, 0.85, octane);
        let (s_mbt, _) = mbt(pre, &op);
        let s_bl = borderline(pre, &op).as_proto().unwrap_or(0.0);
        let o = cycle(pre, &CycleIn { spark_btdc: s_mbt.min(s_bl), ..op });
        let t = pre.brake_torque_nm(&o, rpm, 100e3, P_EXH);
        r = (s_mbt, s_bl, t, o);
        ve *= (target / t).powf(0.9);
    }
    (ve, r.0, r.1, r.2, r.3)
}

#[test]
fn ve_needed_for_published_ratings() {
    // [3] VE needed at min(MBT, borderline) spark, lambda 0.85, 100 kPa / 303 K, 108 kPa exhaust.
    let f50 = calibrated_50();
    let fr = f50.eng.friction;
    let boa = EnginePre::new(&engine_boa(fr), 1.0);
    let dur = EnginePre::new(&engine_duratec(fr), 1.0);
    // (engine, rpm, target N·m, ON) -> VE, Load, MBT, borderline, IMEPg, FMEP, pmax, wall, burn, blowdown °C
    type Row<'a> = (&'a EnginePre, f64, f64, f64, [f64; 10]);
    let rows: [Row; 8] = [
        (&f50, 3000.0, 372.9, 87.0, [0.874, 0.820, 24.5, 26.0, 11.44, 1.88, 55.0, 0.07, 59.0, 876.0]),
        (&f50, 4200.0, 347.6, 87.0, [0.853, 0.800, 28.5, 40.5, 11.16, 2.24, 52.0, 0.06, 67.0, 896.0]),
        (&f50, 3200.0, 407.0, 87.0, [0.942, 0.884, 23.5, 24.5, 12.39, 1.97, 59.0, 0.07, 57.0, 858.0]),
        (&f50, 4200.0, 381.5, 87.0, [0.917, 0.861, 27.5, 35.0, 12.05, 2.27, 57.0, 0.06, 64.0, 874.0]),
        (&boa, 4500.0, 275.0, 91.0, [1.035, 0.971, 18.5, 22.5, 14.26, 2.40, 76.0, 0.06, 45.0, 817.0]),
        (&boa, 5750.0, 238.2, 91.0, [0.949, 0.891, 22.0, 60.0, 13.05, 2.77, 68.0, 0.06, 52.0, 848.0]),
        (&dur, 4250.0, 220.0, 91.0, [0.973, 0.913, 18.5, 24.0, 13.38, 2.43, 70.0, 0.07, 46.0, 832.0]),
        (&dur, 6250.0, 191.0, 91.0, [0.924, 0.867, 23.0, 60.0, 12.70, 3.18, 66.0, 0.06, 54.0, 857.0]),
    ];
    for (pre, rpm, target, oct, w) in rows {
        let what = format!("{}-cyl {rpm} rpm {target} N·m", pre.eng.cylinders);
        let (ve, s_mbt, s_bl, t, o) = solve_ve(pre, rpm, target, oct);
        printed(ve, w[0], 3, &format!("{what}: VE"));
        printed(ve * 0.938, w[1], 3, &format!("{what}: Load"));
        assert_eq!(s_mbt, w[2], "{what}: MBT");
        assert_eq!(s_bl, w[3], "{what}: borderline");
        printed(t, target, 1, &format!("{what}: torque"));
        // The same torque from the per-event share: every cylinder's torque_nm() less pumping
        // and friction.
        let cyl = pre.eng.cylinders as f64;
        let losses = ((P_EXH - 100e3) + pre.fmep_pa(rpm, o.pmax_pa)) * pre.vd() * cyl / (4.0 * PI);
        printed(o.torque_nm() * cyl - losses, target, 1, &format!("{what}: torque from torque_nm"));
        printed(o.imep_g_bar(), w[4], 2, &format!("{what}: IMEPg"));
        printed(pre.fmep_pa(rpm, o.pmax_pa) / 1e5, w[5], 2, &format!("{what}: FMEP"));
        printed(o.pmax_bar(), w[6], 0, &format!("{what}: pmax"));
        printed(o.q_wall_frac(), w[7], 2, &format!("{what}: wall"));
        printed(o.burn_deg, w[8], 0, &format!("{what}: burn"));
        printed(o.egt_k(P_EXH) - 273.15, w[9], 0, &format!("{what}: blowdown T"));
    }
}

#[test]
fn mbt_at_3000_wot_and_50_percent_burned() {
    // Plan EP0 proof: 5.0 WOT 3000 RPM MBT 24.5° ±0.5 (at the re-rating VE 0.874).
    let pre = calibrated_50();
    let (s, o) = mbt(&pre, &wot(&pre, 3000.0, 0.874, 0.85, 87.0));
    assert!((s - 24.5).abs() <= 0.5, "MBT {s}");
    // Plan §9: MBT puts 50 % burned at 8° ATDC ±3° (the run gives about 7°; 6° at a 1° step).
    assert!((5.0..=11.0).contains(&o.th50), "50 % burned at {}", o.th50);
}

#[test]
fn borderline_spark_against_octane() {
    // [4] borderline (onset before 95 % burned), WOT lambda 0.85, VE 0.85; MBT at ON 91.
    let fr = calibrated_50().eng.friction;
    let engines = [
        (EnginePre::new(&engine_50(), 1.0), 3000.0, [26.0, 28.0, 30.5, 32.5, 35.5, 60.0], 25.0),
        (EnginePre::new(&engine_boa(fr), 1.0), 4500.0, [27.0, 30.0, 60.0, 60.0, 60.0, 60.0], 20.5),
        (EnginePre::new(&engine_duratec(fr), 1.0), 4250.0, [25.0, 28.0, 33.0, 60.0, 60.0, 60.0], 20.0),
    ];
    for (pre, rpm, want, want_mbt) in engines {
        for (oct, w) in [85.0, 87.0, 89.0, 91.0, 93.0, 95.0].into_iter().zip(want) {
            assert_eq!(borderline(&pre, &wot(&pre, rpm, 0.85, 0.85, oct)).as_proto(), Some(w), "{rpm} rpm ON {oct}");
        }
        assert_eq!(mbt(&pre, &wot(&pre, rpm, 0.85, 0.85, 91.0)).0, want_mbt);
    }
}

#[test]
fn borderline_rises_with_octane() {
    // Plan §9 new test, on every step size a build might pick.
    for step in [1.0, 2.0] {
        let pre = EnginePre::new(&engine_50(), step);
        let mut last = -1.0;
        for oct in [83.0, 85.0, 87.0, 89.0, 91.0, 93.0] {
            let Borderline::At(s) = borderline(&pre, &wot(&pre, 3000.0, 0.85, 0.85, oct)) else {
                panic!("step {step}: no borderline in the sweep at ON {oct}");
            };
            assert!(s > last, "step {step}: borderline {s} at ON {oct} not above {last}");
            last = s;
        }
        // And the knock integral at a fixed spark falls as octane rises.
        let ki = |oct: f64| cycle(&pre, &CycleIn { spark_btdc: 20.0, ..wot(&pre, 3000.0, 0.85, 0.85, oct) }).knock_integral;
        assert!(ki(95.0) < ki(91.0) && ki(91.0) < ki(87.0));
    }
}

#[test]
fn lambda_and_dilution_sweeps() {
    // [5] lambda sweep, 5.0 3000 rpm VE 0.855, ON 95, at MBT: (lambda, MBT, IMEPg, burn).
    let pre = calibrated_50();
    let rows = [
        (0.45, 0.0, 0.00, 0.0),
        (0.60, 0.0, 0.00, 0.0),
        (0.75, 27.0, 10.86, 64.0),
        (0.85, 24.5, 11.18, 60.0),
        (0.90, 24.5, 11.18, 59.0),
        (1.00, 25.5, 10.87, 61.0),
        (1.10, 27.5, 9.96, 65.0),
        (1.20, 30.5, 9.17, 72.0),
        (1.35, 37.5, 8.12, 86.0),
        (1.50, 49.5, 7.13, 111.0),
        (1.60, 60.0, 6.37, 140.0),
        (1.70, 0.0, 0.00, 0.0),
    ];
    for (lam, s, imep, burn) in rows {
        let (got_s, o) = mbt(&pre, &wot(&pre, 3000.0, 0.855, lam, 95.0));
        assert_eq!(got_s, s, "lambda {lam}: MBT");
        printed(o.imep_g_bar(), imep, 2, &format!("lambda {lam}: IMEPg"));
        printed(o.burn_deg, burn, 0, &format!("lambda {lam}: burn"));
    }
    // Part load 2000 rpm, 60 kPa-equivalent charge (VE 0.8), residual/EGR sweep at MBT.
    let rows = [(0.05, 30.5, 5.87, 75.0), (0.10, 32.0, 5.86, 78.0), (0.15, 34.0, 5.83, 82.0), (0.20, 37.0, 5.78, 88.0), (0.25, 43.0, 5.68, 100.0), (0.30, 54.5, 5.46, 124.0)];
    for (xr, s, imep, burn) in rows {
        let op = CycleIn { rpm: 2000.0, m_air: pre.fresh_air_kg(0.8, 60e3, T_MAN), lambda: 1.0, xr, t_fresh: 330.0, t_res: 900.0, spark_btdc: 0.0, octane: 91.0, t_wall: 450.0, fuel: FuelProps::gasoline() };
        let (got_s, o) = mbt(&pre, &op);
        assert_eq!(got_s, s, "xr {xr}: MBT");
        printed(o.imep_g_bar(), imep, 2, &format!("xr {xr}: IMEPg"));
        printed(o.burn_deg, burn, 0, &format!("xr {xr}: burn"));
    }
}

#[test]
fn step_size_error_against_a_quarter_degree() {
    // Cost section: 5.0 WOT 3200 rpm, VE 0.85, lambda 0.85, 22°: IMEPg 11.080 / 10.956 / 10.710
    // at 1 / 2 / 4° against 11.175 at 0.25° (−0.84 / −1.96 / −4.16 %); pmax 48.73 / 48.71 / 48.76
    // against 48.79.
    let eng = engine_50();
    let at = |step: f64| {
        let pre = EnginePre::new(&eng, step);
        cycle(&pre, &CycleIn { spark_btdc: 22.0, ..wot(&pre, 3200.0, 0.85, 0.85, 87.0) })
    };
    let r = at(0.25);
    printed(r.imep_g_bar(), 11.175, 3, "IMEPg at 0.25°");
    printed(r.pmax_bar(), 48.79, 2, "pmax at 0.25°");
    for (step, imep, pct, pmax) in [(1.0, 11.080, -0.84, 48.73), (2.0, 10.956, -1.96, 48.71), (4.0, 10.710, -4.16, 48.76)] {
        let o = at(step);
        printed(o.imep_g_bar(), imep, 3, &format!("IMEPg at {step}°"));
        printed((o.imep_g_bar() / r.imep_g_bar() - 1.0) * 100.0, pct, 2, &format!("error at {step}°"));
        printed(o.pmax_bar(), pmax, 2, &format!("pmax at {step}°"));
    }
}

#[test]
fn cost_section_rows_at_the_prototypes_fast_settings() {
    // The cost section came from `proto.rs fast`, a separate run that never searched TAU: it ran
    // with the TAU default 1.4 (proto.rs main), not the calibrated 1.85, so its knock column needs
    // that model. Same operating point as above. Each row: point count (the prototype printed
    // v.len(), one more than the steps), IMEPg, error against 0.25°, pmax, knock onset xb.
    let eng = engine_50();
    let at = |step: f64| {
        let pre = EnginePre::with_model(&eng, step, Model { knock_tau: 1.4, ..Model::default() });
        let o = cycle(&pre, &CycleIn { spark_btdc: 22.0, ..wot(&pre, 3200.0, 0.85, 0.85, 87.0) });
        (pre.steps() + 1, o)
    };
    let (_, r) = at(0.25);
    let xb = |o: &CycleOut| o.knock_xb.expect("knock onset");
    assert!((xb(&r) - 0.976_808_329_357_288_8).abs() < 1e-12, "knock at 0.25°: {:?}", r.knock_xb);
    let rows = [
        (1.0, 246, 11.080, -0.84, 48.73, 0.979_070_801_150_976_4),
        (2.0, 124, 10.956, -1.96, 48.71, 0.986_375_171_244_382_6),
        (3.0, 83, 10.833, -3.06, 48.72, 0.986_375_171_244_382_6),
        (4.0, 63, 10.710, -4.16, 48.76, 0.986_375_171_244_382_6),
    ];
    for (step, points, imep, pct, pmax, knock) in rows {
        let (n, o) = at(step);
        assert_eq!(n, points, "points at {step}°");
        printed(o.imep_g_bar(), imep, 3, &format!("IMEPg at {step}°"));
        printed((o.imep_g_bar() / r.imep_g_bar() - 1.0) * 100.0, pct, 2, &format!("error at {step}°"));
        printed(o.pmax_bar(), pmax, 2, &format!("pmax at {step}°"));
        assert!((xb(&o) - knock).abs() < 1e-12, "knock at {step}°: {:?}", o.knock_xb);
    }
    // At the calibrated TAU the same point does not knock: the 1.85 search moved it clear.
    let pre = EnginePre::new(&eng, 2.0);
    assert_eq!(cycle(&pre, &CycleIn { spark_btdc: 22.0, ..wot(&pre, 3200.0, 0.85, 0.85, 87.0) }).knock_xb, None);
}

/// The cost section's `chk` column: the sum of IMEPg (bar) over the prototype's benchmark
/// workload (`proto.rs` bench_fast: 400 000 events, RPM 800-5799, spark 10-39°, the 3200 RPM
/// charge), at TAU 1.4.
fn cost_checksum(step: f64) -> f64 {
    let pre = EnginePre::with_model(&engine_50(), step, Model { knock_tau: 1.4, ..Model::default() });
    let base = CycleIn { spark_btdc: 22.0, ..wot(&pre, 3200.0, 0.85, 0.85, 87.0) };
    let mut acc = 0.0;
    for i in 0..400_000u32 {
        acc += cycle(&pre, &CycleIn { rpm: 800.0 + (i % 5000) as f64, spark_btdc: 10.0 + (i % 30) as f64, ..base }).imep_g_bar();
    }
    acc
}

#[test]
fn cost_section_checksum_at_1_deg() {
    // "fast h 1: ... (chk 4280274.9)": at 1° every step from IVC to EVO is whole, so cycle.rs and
    // the prototype's cycle_fast take the same steps over the whole RPM × spark range.
    printed(cost_checksum(1.0), 4280274.9, 1, "chk at 1°");
}

#[test]
fn cost_section_checksum_at_2_deg() {
    // The prototype printed 4221640.5 here. Its cycle_fast took a full 2° last step, past EVO;
    // cycle.rs, like the reference cycle(), clips the last step to the 1° left before EVO
    // (step_tables_end_at_evo), which gives 4221642.0. Regression value for cycle.rs.
    printed(cost_checksum(2.0), 4221642.0, 1, "chk at 2°");
}

#[test]
fn engine_file_cycle_is_bit_identical_on_repeat() {
    let eng = engine_50();
    let pre_a = EnginePre::new(&eng, 2.0);
    let pre_b = EnginePre::new(&eng, 2.0);
    let shared = Arc::clone(&pre_a);
    for (rpm, ve, lam, spark, oct) in [(672.0, 0.3, 1.0, 20.0, 87.0), (3000.0, 0.874, 0.85, 24.5, 87.0), (5000.0, 0.9, 0.9, 45.0, 85.0)] {
        let inp = CycleIn { spark_btdc: spark, ..wot(&pre_a, rpm, ve, lam, oct) };
        let a = cycle(&pre_a, &inp);
        for o in [cycle(&pre_b, &inp), cycle(&shared, &inp), cycle(&pre_a, &inp)] {
            let bits = |c: &CycleOut| {
                [c.imep_g_pa, c.work_j, c.pmax_pa, c.th_pmax, c.th50, c.burn_deg, c.q_fuel_j, c.q_wall_j, c.knock_p_pa, c.knock_integral, c.t_evo_k, c.p_evo_pa, c.knock_xb.unwrap_or(-1.0)].map(f64::to_bits)
            };
            assert_eq!(bits(&a), bits(&o), "{rpm} rpm");
        }
    }
}

/// Cost per event at 2° (plan §4.6 budget: ≤ 20 µs). The prototype's workload: 5.0 WOT, RPM
/// 800-5799, spark 10-39°. Best of 20 repeats of 50 000 events (the best repeat is the one
/// least disturbed by other load on the machine). Release only:
/// `cargo test --release --test cycle_calibrated -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_event_cost_at_2_deg() {
    let eng = engine_50();
    let pre = EnginePre::new(&eng, 2.0);
    let base = CycleIn { spark_btdc: 22.0, ..wot(&pre, 3200.0, 0.85, 0.85, 87.0) };
    let n = 50_000u32;
    let mut best = f64::INFINITY;
    for _ in 0..20 {
        let t0 = std::time::Instant::now();
        let mut acc = 0.0;
        for i in 0..n {
            let inp = CycleIn { rpm: 800.0 + (i % 5000) as f64, spark_btdc: 10.0 + (i % 30) as f64, ..base };
            acc += cycle(std::hint::black_box(&pre), std::hint::black_box(&inp)).imep_g_pa;
        }
        std::hint::black_box(acc);
        best = best.min(t0.elapsed().as_nanos() as f64 / n as f64);
    }
    println!("cycle at 2°: {best:.0} ns per event ({} steps)", pre.steps());
    assert!(best <= 20_000.0, "{best:.0} ns per event at 2° exceeds the 20 µs budget");
}

/// Recirculated exhaust dilutes the charge and slows its burn, so best spark comes earlier: in
/// the cycle itself (2000 rpm part load, 10 % more burned gas than the 10 % residual), and in the
/// engine plant's torque map read at the dilution's burn multiplier (`dilution_burn`, the flame
/// speed's `1 - 2.06 x^0.77` term) at the loads where engines recirculate.
#[test]
fn dilution_moves_best_spark_earlier() {
    let pre = calibrated_50();
    let op = |xr: f64| CycleIn { rpm: 2000.0, m_air: pre.fresh_air_kg(0.8, 60e3, T_MAN), lambda: 1.0, xr, t_fresh: 330.0, t_res: 900.0, spark_btdc: 0.0, octane: 91.0, t_wall: 450.0, fuel: FuelProps::gasoline() };
    let ((s0, o0), (s1, o1)) = (mbt(&pre, &op(0.10)), mbt(&pre, &op(0.20)));
    assert!(s1 > s0 && o1.burn_deg > o0.burn_deg, "cycle: MBT {s0} -> {s1}, burn {} -> {}", o0.burn_deg, o1.burn_deg);
    // The multiplier: 1 with nothing added, rising with the share.
    assert_eq!(dilution_burn(0.1, 0.0), 1.0);
    assert!(dilution_burn(0.1, 0.05) > 1.0 && dilution_burn(0.1, 0.10) > dilution_burn(0.1, 0.05));
    let map = TorqueMap::of(&engine_50(), (0.15, 0.05), true);
    for (rpm, load) in [(1500.0, 0.3), (2000.0, 0.4), (3000.0, 0.5)] {
        let k = map.egr_burn(load, 0.10);
        assert!(k > 1.0, "{rpm} rpm load {load}: k {k}");
        let (dry, wet) = (map.mbt(rpm, load, 1.0), map.mbt(rpm, load, k));
        assert!(wet > dry + 1.0, "{rpm} rpm load {load}: MBT {dry:.1} dry, {wet:.1} with 10 % EGR (k {k:.3})");
    }
}
