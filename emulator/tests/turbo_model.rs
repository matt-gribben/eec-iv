//! The turbocharger model (boost plan B3; `src/induction.rs`, research
//! `docs/plans/evidence/boost/model.md` §5.5-§5.9, §7) on the YB 2.0's `[boost]` hardware, apart
//! from any ROM: the shaft starts from rest, the engine breathes through a stopped compressor,
//! boost follows the solenoid's duty, the dump valve vents a tip-out, the actuator's per-step
//! bleed averages to its steady curve, and the 1 ms linearised-implicit step follows a 0.1 ms
//! explicit one.
use eec_emu::defs::PlantDef;
use eec_emu::engine::ChargedParts;
use eec_emu::induction::{Conditions, Turbo, TurboDrive, TurboFlows, TurboState};

fn parts() -> Turbo {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = PlantDef::find(&[here], "ford-cosworth-yb-2.0-turbo").unwrap();
    match ChargedParts::turbo(d.turbo.as_ref().expect("the YB file's [boost] is a turbo"), d.displacement_l) {
        ChargedParts::Turbo { parts, .. } => *parts,
        _ => unreachable!(),
    }
}

fn at(rpm: f64, throttle: f64, idle: f64) -> Conditions {
    Conditions { p_amb: 101_325.0, t_amb: 303.15, t_cool: 303.15, throttle, idle, rpm, runner: 0.0 }
}

fn drive(duty: f64) -> TurboDrive {
    TurboDrive { duty, fuel_air: 1.0 / (14.64 * 0.8), burn: 1.0, wastegate_shut: false }
}

/// `secs` of 1 ms steps; the last flows.
fn hold(t: &Turbo, c: &Conditions, st: &mut TurboState, d: &TurboDrive, secs: f64) -> TurboFlows {
    let mut f = TurboFlows::default();
    for _ in 0..(secs * 1000.0).round() as usize {
        f = t.step(c, st, d, 1e-3);
    }
    f
}

/// The torque form (model.md §5.7): from a stopped shaft a full-throttle tip-in at 4000 rpm spools
/// the turbo (the energy form never would: zero power at zero speed).
#[test]
fn the_turbo_starts_from_rest() {
    let t = parts();
    let mut st = Turbo::at_rest(&at(4000.0, 0.0, 0.0));
    assert_eq!(st.w, 0.0);
    hold(&t, &at(4000.0, 1.0, 0.0), &mut st, &drive(0.43), 0.2);
    let early = st.w;
    hold(&t, &at(4000.0, 1.0, 0.0), &mut st, &drive(0.43), 4.0);
    eprintln!("after 0.2 s {:.0} rpm, after 4.2 s {:.0} rpm, MAP {:.1} kPa", early * 30.0 / std::f64::consts::PI, st.w * 30.0 / std::f64::consts::PI, st.p[3] / 1e3);
    assert!(early > 0.0 && st.w * 30.0 / std::f64::consts::PI > 100_000.0 && st.p[3] > 150e3);
}

/// Extension 2 of model.md §5.8: below a pressure ratio of 1 the compressor is a restriction, so
/// at 800 rpm with the throttle shut and the shaft held stopped the manifold settles within 2 kPa
/// of the pass-through's (the same intake with no compressor).
#[test]
fn a_stopped_compressor_passes_air() {
    let t = parts();
    let c = at(800.0, 0.0, 0.3);
    let mut st = Turbo::at_rest(&c);
    for _ in 0..6000 {
        t.step(&c, &mut st, &drive(0.0), 1e-3);
        st.w = 0.0;
    }
    let mut p = [c.p_amb; 2];
    for _ in 0..6000 {
        p = t.intake.step(&c, p, 1e-3);
    }
    eprintln!("stopped shaft {:.1} kPa, pass-through {:.1} kPa", st.p[3] / 1e3, p[1] / 1e3);
    assert!((st.p[3] - p[1]).abs() <= 2e3);
}

/// More duty bleeds the actuator more, so the wastegate opens later and boost rises (the ROM's
/// sign: anti-definition/trace-4.md section 2): steady full-throttle MAP at 4350 rpm rises with
/// each step of duty from 0 to 60 %, and at 0 % it is the spring's boost.
#[test]
fn boost_rises_with_duty() {
    let t = parts();
    let c = at(4350.0, 1.0, 0.0);
    let mut last = 0.0;
    for duty in [0.0, 0.2, 0.3, 0.4, 0.5, 0.6] {
        let mut st = Turbo::at_rest(&c);
        hold(&t, &c, &mut st, &drive(duty), 10.0);
        eprintln!("{duty:.1}: {:.1} kPa", st.p[3] / 1e3);
        assert!(st.p[3] > last + 1e3, "{duty}: {:.1} kPa after {:.1}", st.p[3] / 1e3, last / 1e3);
        last = st.p[3];
    }
}

/// A tip-out from full boost: the dump valve opens on the pressure across the shut throttle and
/// returns the compressor's air to its inlet, so 0.5 s later its outlet is within 30 kPa of
/// ambient and at least 30 kPa below the same turbo's with no dump valve, whose compressor is
/// left pushing against the shut throttle. (The manifold is at deep vacuum behind the shut
/// throttle either way: the valve vents the outlet towards the inlet, not the manifold.)
#[test]
fn the_dump_valve_vents_a_tip_out() {
    let after = |t: &Turbo| {
        let mut st = Turbo::at_rest(&at(4000.0, 1.0, 0.0));
        hold(t, &at(4000.0, 1.0, 0.0), &mut st, &drive(0.43), 8.0);
        let boost = st.p[1];
        hold(t, &at(4000.0, 0.0, 0.0), &mut st, &drive(0.43), 0.5);
        (boost, st)
    };
    let t = parts();
    let (boost, st) = after(&t);
    let (_, none) = after(&Turbo { a_dump: 0.0, ..t });
    eprintln!("compressor outlet {:.1} kPa at boost; 0.5 s after the tip-out {:.1} kPa with the dump valve ({:.2} open), {:.1} without", boost / 1e3, st.p[1] / 1e3, st.x_dump, none.p[1] / 1e3);
    assert!(boost > 180e3 && st.x_dump > 0.5, "boosting, then the valve open");
    assert!(st.p[1] - 101_325.0 <= 30e3 && none.p[1] - st.p[1] >= 30e3, "{:.1} kPa against {:.1} without", st.p[1] / 1e3, none.p[1] / 1e3);
}

/// D5 and model.md §5.8.4 (b): driven by the pin's share of each 1 ms step (a 40 Hz PWM at 45 %:
/// 11 of every 25 steps high, then a partial step), the actuator's pressure averages to the steady
/// two-orifice curve at the same duty within 1 kPa.
#[test]
fn the_bleed_averages_to_its_curve() {
    let t = parts();
    let (p_c, p_af, duty) = (190e3, 99e3, 0.45);
    let c = at(4000.0, 1.0, 0.0);
    let mut st = Turbo::at_rest(&c);
    st.p[0] = p_af;
    st.p[1] = p_c;
    // The chamber alone: the pressures held, the actuator integrated as the step does.
    let k = 287.0 * c.t_amb / t.v_act;
    let (mut sum, mut n) = (0.0, 0);
    for i in 0..4000 {
        let phase = (i % 25) as f64;
        let share = (25.0 * duty - phase).clamp(0.0, 1.0);
        let g0 = t.actuator_inflow(st.p_act, p_c, p_af, c.t_amb, share);
        let h = 1.0;
        let slope = k * (t.actuator_inflow(st.p_act + h, p_c, p_af, c.t_amb, share) - g0) / h;
        st.p_act += 1e-3 * k * g0 / (1.0 - 1e-3 * slope);
        if i >= 2000 {
            sum += st.p_act;
            n += 1;
        }
    }
    let mean = sum / n as f64;
    let want = t.actuator_steady(p_c, p_af, duty);
    eprintln!("per-step mean {:.2} kPa, steady curve {:.2} kPa", mean / 1e3, want / 1e3);
    assert!((mean - want).abs() <= 1e3);
}

/// model.md §7: the 1 ms linearised-implicit step against explicit 0.1 ms steps over a tip-in,
/// 8 s at full throttle and a tip-out at 4000 rpm: the manifold within 1.5 kPa throughout.
#[test]
fn the_implicit_step_follows_a_fine_explicit_one() {
    let t = parts();
    let mut a = Turbo::at_rest(&at(4000.0, 0.1, 0.0));
    // A running engine: its exhaust already hot (the rest state's is cold, heat 0).
    a.heat = 1.0;
    let mut b = a;
    let d = drive(0.43);
    let mut worst = 0.0f64;
    for ms in 0..10_000 {
        let throttle = if (1000..9000).contains(&ms) { 1.0 } else { 0.1 };
        let c = at(4000.0, throttle, 0.0);
        t.step(&c, &mut a, &d, 1e-3);
        for _ in 0..10 {
            t.step_explicit(&c, &mut b, &d, 1e-4);
        }
        worst = worst.max((a.p[3] - b.p[3]).abs());
    }
    eprintln!("worst manifold difference {:.2} kPa", worst / 1e3);
    assert!(worst <= 1.5e3);
}

/// The exhaust's heat follows the fuel burned (boost B4): at 4000 rpm and full throttle on the
/// solenoid's duty, a fuel cut (burn 0) takes the turbine's gas down toward the motored
/// temperature behind the engine file's lag, the shaft slows and the boost falls; with the lag
/// absent the fuel is ignored and the boost holds.
#[test]
fn a_fuel_cut_cools_the_turbine_and_the_boost_falls() {
    let t = parts();
    let (lag, motored) = (t.tau_heat.expect("the YB's exhaust_heat_lag"), t.t_em_motored.expect("the YB's exhaust_temp_motored"));
    let c = at(4000.0, 1.0, 0.0);
    let mut st = Turbo::at_rest(&c);
    st.heat = 1.0;
    let fired = hold(&t, &c, &mut st, &drive(0.43), 8.0);
    let fired_kpa = st.p[3] / 1e3;
    let cut = TurboDrive { burn: 0.0, ..drive(0.43) };
    let after = hold(&t, &c, &mut st, &cut, 5.0 * lag);
    eprintln!("fired: {:.0} K, {fired_kpa:.1} kPa; cut: {:.0} K, {:.1} kPa", fired.t_em, after.t_em, st.p[3] / 1e3);
    assert!(st.heat < 0.01 && (after.t_em - motored).abs() < 0.02 * (fired.t_em - motored), "the gas at the motored floor: {:.0} K", after.t_em);
    let mut boosted = Turbo::at_rest(&c);
    boosted.heat = 1.0;
    hold(&t, &c, &mut boosted, &drive(0.43), 8.0);
    assert!(boosted.p[3] - st.p[3] > 30e3, "the boost falls: {:.1} against {:.1} kPa", st.p[3] / 1e3, boosted.p[3] / 1e3);
    // No lag in the file: the fuel is ignored.
    let plain = Turbo { tau_heat: None, ..t };
    let mut a = Turbo::at_rest(&c);
    hold(&plain, &c, &mut a, &drive(0.43), 8.0);
    hold(&plain, &c, &mut a, &cut, 5.0);
    assert!((a.p[3] - boosted.p[3]).abs() < 1e3, "heat 1 whatever the fuel: {:.1} against {:.1} kPa", a.p[3] / 1e3, boosted.p[3] / 1e3);
}
