//! The charged breathing's numerics (boost plan D4, the B6 numerics review): the 1 ms
//! linearised-implicit step against a 20 µs explicit Euler reference, over every pressure and
//! the turbo's shaft speed, on the engine files' own hardware, through idle, a tip-in, a tip-out
//! and (for the turbo) a fuel cut; and no step of either solver comes out non-finite.
use eec_emu::defs::PlantDef;
use eec_emu::engine::ChargedParts;
use eec_emu::induction::{nonfinite_steps, Conditions, Roots, Turbo, TurboDrive};

fn parts(id: &str) -> ChargedParts {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let d = PlantDef::find(&[here], id).unwrap();
    match (&d.roots, &d.turbo) {
        (Some(r), _) => ChargedParts::roots(r, d.displacement_l),
        (_, Some(t)) => ChargedParts::turbo(t, d.displacement_l),
        _ => panic!("{id} has no [boost]"),
    }
}

fn at(rpm: f64, throttle: f64, idle: f64) -> Conditions {
    Conditions { p_amb: 101_325.0, t_amb: 300.0, t_cool: 300.0, throttle, idle, rpm, runner: 0.0 }
}

/// Idle 2 s, a tip-in to full throttle for 3 s, a tip-out for 2 s, at `rpm`; the throttle and the
/// "burn" share (the turbo's fuel cut) as functions of the time in ms.
///
/// A throttle stepped in one millisecond is the hardest input the step sees (a real throttle
/// takes tens of ms): the 1 ms step lags the reference most in the 50 ms after each step event,
/// so the bounds are tight away from them and looser within them.
fn near_event(ms: usize) -> bool {
    // The start from rest (the engine at speed from the first step) is one too.
    [0usize, 2000, 4400, 5000].iter().any(|&e| ms >= e && ms < e + 50)
}
fn schedule(ms: usize) -> (f64, f64) {
    let throttle = if (2000..5000).contains(&ms) { 1.0 } else { 0.0 };
    // A fuel cut for the last 0.6 s at full throttle.
    let burn = if (4400..5000).contains(&ms) { 0.0 } else { 1.0 };
    (throttle, burn)
}

/// The Roots blower: the 1 ms implicit step within 2 kPa of the 20 µs explicit one on every
/// pressure away from the throttle's steps (1.1 kPa in the run; within 50 ms of a 1 ms step the
/// blower inlet differs by up to 15 kPa at 5000 rpm for a few ms), and its two temperatures
/// within 15 K, through idle, tip-in and tip-out.
#[test]
fn roots_implicit_follows_a_fine_explicit_step() {
    let ChargedParts::Roots { parts: r, .. } = parts("ford-essex-3.8-sc-1994") else { panic!("a Roots file") };
    let before = nonfinite_steps();
    for rpm in [800.0, 3000.0, 5000.0] {
        let mut a = Roots::at_rest(&at(rpm, 0.0, 0.3));
        let mut b = a;
        let (mut worst_p, mut worst_t, mut steady_p) = ([0.0f64; 4], 0.0f64, [0.0f64; 4]);
        for ms in 0..7000 {
            let (throttle, _) = schedule(ms);
            let c = at(rpm, throttle, 0.3);
            let vented = throttle > 0.5;
            r.step(&c, &mut a, vented, 1e-3);
            for _ in 0..50 {
                r.step_explicit(&c, &mut b, vented, 2e-5);
            }
            for i in 0..4 {
                let e = (a.p[i] - b.p[i]).abs();
                worst_p[i] = worst_p[i].max(e);
                if !near_event(ms) {
                    steady_p[i] = steady_p[i].max(e);
                }
            }
            worst_t = worst_t.max((a.t_bo - b.t_bo).abs()).max((a.t_bi - b.t_bi).abs());
        }
        let kpa = |p: [f64; 4]| p.map(|p| (p / 100.0).round() / 10.0);
        eprintln!("Roots {rpm} rpm: worst kPa {:?} (away from the steps {:?}), worst K {worst_t:.1}", kpa(worst_p), kpa(steady_p));
        assert!(worst_p.iter().all(|&p| p <= 16e3), "{rpm} rpm: pressures {worst_p:?}");
        assert!(steady_p.iter().all(|&p| p <= 2e3), "{rpm} rpm: away from the steps {steady_p:?}");
        assert!(worst_t <= 15.0, "{rpm} rpm: temperatures {worst_t:.1} K");
    }
    assert_eq!(nonfinite_steps(), before, "no non-finite step");
}

/// The turbo: the same through idle, tip-in, a fuel cut and a tip-out, at the solenoid's base
/// duty: every pressure within 3 kPa away from the steps (0.9 kPa in the run); within 50 ms of
/// one the intake side within 8 kPa, the exhaust side (its smaller volumes, stiffer) within
/// 20 kPa. The shaft is the step's explicit part (1 ms Euler on the torque balance): during the
/// spool at 5000 rpm it lags the reference by up to 4.4 % (bound 5 % away, 6 % anywhere).
#[test]
fn turbo_implicit_follows_a_fine_explicit_step() {
    let ChargedParts::Turbo { parts: t, .. } = parts("ford-cosworth-yb-2.0-turbo") else { panic!("a turbo file") };
    let t: &Turbo = &t;
    let before = nonfinite_steps();
    for rpm in [900.0, 3000.0, 5000.0] {
        let mut a = Turbo::at_rest(&at(rpm, 0.0, 0.3));
        a.heat = 1.0;
        let mut b = a;
        let (mut worst_p, mut worst_w, mut steady_p, mut steady_w) = ([0.0f64; 6], 0.0f64, [0.0f64; 6], 0.0f64);
        for ms in 0..7000 {
            let (throttle, burn) = schedule(ms);
            let c = at(rpm, throttle, 0.3);
            let d = TurboDrive { duty: 0.43, fuel_air: 1.0 / 12.0, burn, wastegate_shut: false };
            t.step(&c, &mut a, &d, 1e-3);
            for _ in 0..50 {
                t.step_explicit(&c, &mut b, &d, 2e-5);
            }
            let ew = (a.w - b.w).abs() / b.w.max(1000.0);
            worst_w = worst_w.max(ew);
            for i in 0..6 {
                let e = (a.p[i] - b.p[i]).abs();
                worst_p[i] = worst_p[i].max(e);
                if !near_event(ms) {
                    steady_p[i] = steady_p[i].max(e);
                }
            }
            if !near_event(ms) {
                steady_w = steady_w.max(ew);
            }
        }
        let kpa = |p: [f64; 6]| p.map(|p| (p / 100.0).round() / 10.0);
        eprintln!("Turbo {rpm} rpm: worst kPa {:?} (away {:?}), shaft {:.1} % (away {:.1} %)", kpa(worst_p), kpa(steady_p), worst_w * 100.0, steady_w * 100.0);
        assert!(worst_p[..4].iter().all(|&p| p <= 8e3) && worst_p[4..].iter().all(|&p| p <= 20e3) && worst_w <= 0.06, "{rpm} rpm: {worst_p:?}, shaft {worst_w:.3}");
        assert!(steady_p.iter().all(|&p| p <= 3e3) && steady_w <= 0.05, "{rpm} rpm: away from the steps {steady_p:?}, shaft {steady_w:.3}");
    }
    assert_eq!(nonfinite_steps(), before, "no non-finite step");
}
