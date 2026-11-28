//! The Instruments window's Engine bay: a wireframe of the front half of the car seen from above,
//! with the engine's cylinders, its sensors and its parts, each with its state on hover. The
//! cylinders come from the engine file (count, banks, firing order); the parts from the strategy's
//! engine profile (a MAP sensor, an EGR valve, a cam sensor or a boost valve only where the
//! profile has one); the states from the engine plant and the module's own readings. Nothing here
//! names a strategy or an engine.
//!
//! A cylinder lights at its spark and fades over one engine cycle (720 degrees), so the firing
//! order shows at any frame rate; it is drawn red, and its tooltip says so, while the plant
//! reports knock in it (`Cyl::knock`, `None` until the plant reports knock; nothing on screen
//! mentions knock before then: the copy rule that nothing names what does not exist).

use crate::machine::Machine;
use crate::theme::{self, Tokens};
use crate::units;
use eec_emu::engine::DashboardReadings;
use gpui_kit::*;

/// The parts the bay draws, each with its definition `bay.<label>` in the glossary. The
/// optional ones (MAP sensor, Cam sensor, EGR valve, Boost valve) are drawn only where the
/// strategy's engine profile has them; the exhaust oxygen sensors one per bank.
#[cfg(test)]
pub const PARTS: [&str; 17] = [
    "Radiator",
    "Thermostat",
    "Coolant sensor",
    "Air filter",
    "Intake air sensor",
    "Mass air flow",
    "Throttle",
    "Idle valve",
    "MAP sensor",
    "Crank sensor",
    "Cam sensor",
    "Ignition",
    "EGR valve",
    "Boost valve",
    "Exhaust oxygen",
    "Battery",
    "ECU",
];

/// One cylinder as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Cyl {
    /// Its number, from 1.
    pub num: u8,
    /// Its bank, from 0, and its place along the bank from the front, from 0.
    pub bank: u8,
    pub slot: usize,
    /// Its place in the firing order, from 0.
    pub order: usize,
    /// How lit it is: 1 at its spark, falling to 0 one engine cycle later.
    pub glow: f32,
    /// Knock in its latest charge: `None` where the plant has no knock model.
    pub knock: Option<bool>,
    /// Its latest spark advance, degrees BTDC.
    pub adv: Option<f64>,
    /// Its injector is open now (`None`: no injector of its own, or no machine).
    pub inj_open: Option<bool>,
}

/// One part as drawn: its label (the glossary key's), its state for the tooltip, and whether it
/// is drawn active (a sensor with a live reading, an output switched on).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub label: &'static str,
    /// The bank, for a part drawn once per bank (the exhaust oxygen sensors).
    pub bank: Option<u8>,
    pub state: String,
    pub lit: bool,
}

/// The whole bay for one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bay {
    pub cyls: Vec<Cyl>,
    pub banks: u8,
    pub parts: Vec<Part>,
    /// The engine plant is on (else every state reads its absence).
    pub plant: bool,
}

/// How lit a cylinder is `since_deg` crank degrees after its spark: 1 at the spark, 0 one
/// engine cycle (720 degrees) later and after.
pub fn glow(since_deg: f64) -> f32 {
    (1.0 - since_deg / 720.0).clamp(0.0, 1.0) as f32
}

/// The bay for `m`'s loaded strategy, `None` without an engine profile. `states` and `sps` are
/// the machine's clock now and its states per second.
// Gate: CONSUMERS[engine] "ui Engine bay" (the engine profile's parts and the plant).
pub fn model(m: &Machine, readings: Option<&DashboardReadings>) -> Option<Bay> {
    let prof = m.profile()?.engine.as_ref()?;
    let cpu = m.cpu();
    let e = m.engine();
    let geometry = e.map(|e| e.cfg.geometry.clone());
    let n = geometry.as_ref().map_or(prof.inj_hso.len().max(1), |g| g.firing_order.len().max(1));
    let bank_of = |c: usize| geometry.as_ref().and_then(|g| g.bank_of.get(c).copied()).unwrap_or(0);
    let banks = (0..n).map(bank_of).max().unwrap_or(0) + 1;
    let (states, sps) = cpu.map_or((0, 1), |c| (c.bus.periph.states, c.states_per_second().max(1)));
    let rpm = e.map_or(0.0, |e| e.state.rpm);
    let hso = cpu.map_or(0, |c| c.bus.periph.hso_pins);
    // One injector per cylinder (cylinder p + 1 on signal p, as the plant fuels them) only where
    // the profile has one signal a cylinder.
    let own_injectors = prof.inj_hso.len() == n && prof.inj_cylinders.is_none();
    let mut cyls = Vec::with_capacity(n);
    let mut slot_in = vec![0usize; banks as usize];
    for c in 0..n {
        let b = bank_of(c);
        let num = c as u8 + 1;
        let spark = e.and_then(|e| e.cylinder_sparks().get(c).copied().flatten());
        let since_deg = spark.map(|(at, _)| states.saturating_sub(at) as f64 / sps as f64 * rpm * 6.0);
        cyls.push(Cyl {
            num,
            bank: b,
            slot: slot_in[b as usize],
            order: geometry.as_ref().and_then(|g| g.firing_order.iter().position(|&x| x == num)).unwrap_or(c),
            glow: since_deg.filter(|_| rpm > 0.0).map_or(0.0, glow),
            knock: None,
            adv: spark.map(|(_, a)| a),
            inj_open: (own_injectors && cpu.is_some()).then(|| hso >> prof.inj_hso[c] & 1 == 1),
        });
        slot_in[b as usize] += 1;
    }
    let plant = e.is_some();
    let none = || crate::theme::NO_VALUE.to_string();
    let s = e.map(|e| &e.state);
    let mut parts = Vec::new();
    let mut put = |label: &'static str, bank: Option<u8>, state: String, lit: bool| parts.push(Part { label, bank, state, lit });
    let ecu_temp = |f: Option<f64>| f.map_or_else(none, |f| units::temp_f().show(f, 0));
    put("Radiator", None, s.map_or_else(none, |s| format!("Thermostat {:.0} % open, coolant {}", s.thermostat * 100.0, units::temp_c().show(s.ect_c, 0))), s.is_some_and(|s| s.thermostat > 0.0));
    put("Thermostat", None, s.map_or_else(none, |s| format!("{:.0} % open", s.thermostat * 100.0)), s.is_some_and(|s| s.thermostat > 0.0));
    put("Coolant sensor", None, format!("Engine {}, ECU {}", s.map_or_else(none, |s| units::temp_c().show(s.ect_c, 1)), ecu_temp(readings.map(|r| r.ect_f))), plant);
    put("Air filter", None, s.map_or_else(none, |s| format!("Air {}", units::mass_kgh().show(s.airflow_kgh, 1))), plant && rpm > 0.0);
    put("Intake air sensor", None, format!("Engine {}, ECU {}", s.map_or_else(none, |s| units::temp_c().show(s.act_c, 1)), ecu_temp(readings.map(|r| r.act_f))), plant);
    put("Mass air flow", None, s.map_or_else(none, |s| units::mass_kgh().show(s.airflow_kgh, 1)), plant && rpm > 0.0);
    put("Throttle", None, e.map_or_else(none, |e| format!("{:.0} % open", e.ctl.throttle * 100.0)), e.is_some_and(|e| e.ctl.throttle > 0.0));
    put("Idle valve", None, e.map_or_else(none, |e| format!("{:.0} % duty", e.out.isc_duty * 100.0)), e.is_some_and(|e| e.out.isc_duty > 0.0));
    if prof.map.is_some() {
        put("MAP sensor", None, e.map_or_else(none, |e| units::pressure_kpa().show(e.state.map_ratio * e.cfg.baro_kpa, 1)), plant);
    }
    put("Crank sensor", None, if plant { format!("{rpm:.0} rpm") } else { none() }, rpm > 0.0);
    if prof.cid_hsi.is_some() {
        put("Cam sensor", None, e.map_or_else(none, |e| if e.ctl.faults.cam_open { "Unplugged".into() } else if rpm > 0.0 { "Turning".into() } else { "Stopped".into() }), rpm > 0.0 && e.is_some_and(|e| !e.ctl.faults.cam_open));
    }
    put("Ignition", None, e.and_then(|e| e.out.spark_adv).map_or_else(none, |a| format!("Fired at {a:.1}° BTDC")), rpm > 0.0);
    if let Some(pin) = prof.evr {
        let on = cpu.is_some_and(|c| pin.output_on(c.bus.periph.lso, c.bus.periph.bidir_out, &c.bus));
        put("EGR valve", None, if cpu.is_some() { (if on { "Commanded on" } else { "Off" }).to_string() } else { none() }, on);
    }
    if prof.boost_solenoid.is_some() {
        put("Boost valve", None, e.and_then(|e| e.out.boost_duty).map_or_else(none, |d| format!("{:.0} % duty", d * 100.0)), e.is_some_and(|e| e.out.boost_duty.is_some_and(|d| d > 0.0)));
    }
    for b in 0..banks {
        let st = s.map_or_else(none, |s| {
            let (v, l) = (s.ego_v.bank_or_last(b as usize), s.lambda.bank_or_last(b as usize));
            if l > 0.0 { format!("{v:.2} V, λ {l:.2}") } else { format!("{v:.2} V") }
        });
        put("Exhaust oxygen", Some(b), st, s.is_some_and(|s| s.ego_v.bank_or_last(b as usize) > 0.45));
    }
    put("Battery", None, s.map_or_else(none, |s| format!("{:.1} V", s.vbat)), plant);
    let on = m.power().module_on();
    put("ECU", None, if on { "Powered".into() } else { "Unpowered".into() }, on);
    Some(Bay { cyls, banks, parts, plant })
}

// ------------------------------------------------------------------------------------- layout

/// A point of the bay in its own units: x across 0-1, y from the nose (0) back to the bulkhead
/// (1); the drawing scales both by the view's height and centres the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub x: f32,
    pub y: f32,
}

/// The bay's width over its height.
pub const ASPECT: f32 = 0.78;
/// A cylinder's radius, in the bay's height units.
pub const CYL_R: f32 = 0.03;

/// Where cylinder `c` sits: one column a bank down the block, front to back, the banks either
/// side of the middle (a single bank on it).
pub fn cyl_at(c: &Cyl, banks: u8, per_bank: usize) -> At {
    let x = match banks {
        1 => 0.5,
        _ => 0.5 + (c.bank as f32 - (banks as f32 - 1.0) / 2.0) * 0.17,
    };
    let (top, bottom) = (0.29, 0.64);
    // A V's banks are offset along the crank (its throws stagger them), by STAGGER of a step;
    // the spacing leaves room for it.
    const STAGGER: f32 = 0.35;
    let span = (per_bank as f32 - 1.0).max(0.0) + if banks > 1 { STAGGER } else { 0.0 };
    let step = if span > 0.0 { (bottom - top) / span } else { 0.0 };
    let stagger = if banks > 1 && c.bank % 2 == 1 { step * STAGGER } else { 0.0 };
    At { x, y: top + step * c.slot as f32 + stagger }
}

/// Where part `label` sits (the exhaust oxygen sensor of `bank`).
pub fn part_at(label: &str, bank: Option<u8>, banks: u8) -> At {
    let side = |b: u8| if banks == 1 { 0.78 } else if b == 0 { 0.22 } else { 0.78 };
    match label {
        "Radiator" => At { x: 0.5, y: 0.075 },
        "Thermostat" => At { x: 0.62, y: 0.17 },
        "Coolant sensor" => At { x: 0.68, y: 0.21 },
        "Air filter" => At { x: 0.18, y: 0.14 },
        "Intake air sensor" => At { x: 0.24, y: 0.21 },
        "Mass air flow" => At { x: 0.17, y: 0.42 },
        "Throttle" => At { x: 0.5, y: 0.75 },
        "Idle valve" => At { x: 0.41, y: 0.79 },
        "MAP sensor" => At { x: 0.59, y: 0.79 },
        "Crank sensor" => At { x: 0.5, y: 0.225 },
        "Cam sensor" => At { x: 0.6, y: 0.255 },
        "Ignition" => At { x: 0.4, y: 0.255 },
        "EGR valve" => At { x: 0.66, y: 0.71 },
        "Boost valve" => At { x: 0.3, y: 0.82 },
        "Exhaust oxygen" => At { x: side(bank.unwrap_or(0)), y: 0.8 },
        "Battery" => At { x: 0.84, y: 0.16 },
        "ECU" => At { x: 0.82, y: 0.9 },
        _ => At { x: 0.5, y: 0.5 },
    }
}

/// The parts that cannot share a place: their points are at least this far apart (bay units).
#[cfg(test)]
pub const MIN_GAP: f32 = 0.05;

// ------------------------------------------------------------------------------------- render

/// The bay drawn `h` px high: the wireframe on a canvas, and over it a hover target for every
/// cylinder and part, each with its definition and its state.
pub fn render(bay: &Bay, h: f32, t: &Tokens) -> Div {
    let pal = t.c;
    let w = h * ASPECT;
    let per_bank = (0..bay.banks).map(|b| bay.cyls.iter().filter(|c| c.bank == b).count()).max().unwrap_or(1);
    let wire = {
        let bay = bay.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let o = bounds.origin;
                let p = |x: f32, y: f32| point(o.x + px(x * w), o.y + px(y * h));
                let stroke = |window: &mut Window, pts: &[(f32, f32)], width: f32, colour: Hsla, close: bool| {
                    let mut b = PathBuilder::stroke(px(width));
                    for (i, &(x, y)) in pts.iter().enumerate() {
                        if i == 0 { b.move_to(p(x, y)) } else { b.line_to(p(x, y)) }
                    }
                    if close {
                        b.close();
                    }
                    if let Ok(path) = b.build() {
                        window.paint_path(path, colour);
                    }
                };
                let rect = |window: &mut Window, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, colour: Hsla| stroke(window, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], width, colour, true);
                let circle = |window: &mut Window, c: At, r_h: f32, colour: Hsla, fill: bool| {
                    let rx = r_h / ASPECT;
                    let mut b = if fill { PathBuilder::fill() } else { PathBuilder::stroke(px(1.5)) };
                    for k in 0..=36 {
                        let a = k as f32 * std::f32::consts::TAU / 36.0;
                        let q = p(c.x + rx * a.cos(), c.y + r_h * a.sin());
                        if k == 0 { b.move_to(q) } else { b.line_to(q) }
                    }
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, colour);
                    }
                };
                let line: Hsla = pal.text_2.into();
                let faint: Hsla = pal.faint.into();
                // The body: the nose's curve, the sides, the front wheels and the windscreen's
                // foot at the bulkhead (the front half of the car, as the cluster draws it).
                let mut nose = vec![(0.1, 0.16)];
                for k in 0..=16 {
                    let a = std::f32::consts::PI * (1.0 + k as f32 / 16.0);
                    nose.push((0.5 + 0.4 * a.cos(), 0.16 + 0.13 * a.sin()));
                }
                nose.push((0.9, 0.16));
                stroke(window, &nose, 1.5, line, false);
                stroke(window, &[(0.1, 0.16), (0.08, 1.0)], 1.5, line, false);
                stroke(window, &[(0.9, 0.16), (0.92, 1.0)], 1.5, line, false);
                rect(window, 0.02, 0.26, 0.09, 0.44, 1.5, line);
                rect(window, 0.91, 0.26, 0.98, 0.44, 1.5, line);
                stroke(window, &[(0.12, 0.93), (0.3, 0.9), (0.7, 0.9), (0.88, 0.93)], 1.5, line, false);
                stroke(window, &[(0.1, 0.97), (0.9, 0.97)], 1.0, faint, false);
                // Radiator and its hoses to the thermostat and the block.
                rect(window, 0.22, 0.06, 0.78, 0.09, 1.5, line);
                for k in 0..12 {
                    let x = 0.25 + k as f32 * 0.045;
                    stroke(window, &[(x, 0.062), (x, 0.088)], 1.0, faint, false);
                }
                stroke(window, &[(0.66, 0.09), (0.62, 0.17), (0.6, 0.26)], 1.5, faint, false);
                stroke(window, &[(0.34, 0.09), (0.36, 0.26)], 1.5, faint, false);
                // The block, its heads (one a bank) and the crank pulley at the front.
                let (bx0, bx1) = if bay.banks > 1 { (0.3, 0.7) } else { (0.38, 0.62) };
                rect(window, bx0, 0.24, bx1, 0.68, 1.5, line);
                for b in 0..bay.banks {
                    let x = cyl_at(&Cyl { num: 0, bank: b, slot: 0, order: 0, glow: 0.0, knock: None, adv: None, inj_open: None }, bay.banks, per_bank).x;
                    rect(window, x - 0.07, 0.27, x + 0.07, 0.66, 1.0, faint);
                }
                circle(window, At { x: 0.5, y: 0.225 }, 0.022, line, false);
                // Air: filter box, duct past the MAF to the throttle and the plenum.
                rect(window, 0.12, 0.1, 0.26, 0.18, 1.5, line);
                stroke(window, &[(0.19, 0.18), (0.17, 0.42), (0.2, 0.72), (0.46, 0.75)], 2.0, line, false);
                rect(window, 0.44, 0.69, 0.56, 0.84, 1.5, line);
                // Exhaust: a manifold off each bank to a pipe back past the oxygen sensor.
                for b in 0..bay.banks {
                    let sx = part_at("Exhaust oxygen", Some(b), bay.banks).x;
                    let hx = cyl_at(&Cyl { num: 0, bank: b, slot: 0, order: 0, glow: 0.0, knock: None, adv: None, inj_open: None }, bay.banks, per_bank).x;
                    let edge = if sx < 0.5 { hx - 0.07 } else { hx + 0.07 };
                    stroke(window, &[(edge, 0.34), (sx, 0.4), (sx, 0.95)], 2.0, line, false);
                }
                // Battery and ECU outlines.
                rect(window, 0.79, 0.12, 0.89, 0.2, 1.5, line);
                rect(window, 0.76, 0.86, 0.88, 0.94, 1.5, line);
                // Cylinders: lit at the spark, fading over the cycle; red with knock.
                let lit: Hsla = pal.accent.into();
                let knock: Hsla = pal.error_fill.into();
                for c in &bay.cyls {
                    let at = cyl_at(c, bay.banks, per_bank);
                    if c.knock == Some(true) {
                        circle(window, at, CYL_R, knock, true);
                    } else if c.glow > 0.0 {
                        circle(window, at, CYL_R, lit.opacity(0.15 + 0.85 * c.glow), true);
                    }
                    circle(window, at, CYL_R, line, false);
                    // The injector, a stub on the inside of the head; filled while open.
                    let ix = if at.x <= 0.5 { at.x + CYL_R / ASPECT + 0.02 } else { at.x - CYL_R / ASPECT - 0.02 };
                    let inj = At { x: ix, y: at.y };
                    circle(window, inj, 0.008, if c.inj_open == Some(true) { lit } else { faint }, c.inj_open == Some(true));
                }
                // Parts: a ring, filled while live.
                for part in &bay.parts {
                    let at = part_at(part.label, part.bank, bay.banks);
                    circle(window, at, 0.011, if part.lit { lit } else { line }, part.lit);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w(px(w))
        .h(px(h))
    };
    let mut root = div().relative().flex_none().w(px(w)).h(px(h)).child(wire);
    let target = |id: (&'static str, usize), at: At, d: f32, about: String| {
        div().id(id).absolute().left(px(at.x * w - d / 2.0)).top(px(at.y * h - d / 2.0)).size(px(d)).tooltip(theme::tip(about))
    };
    let cyl_d = (CYL_R * 2.0 * h).max(14.0);
    for (i, c) in bay.cyls.iter().enumerate() {
        let at = cyl_at(c, bay.banks, per_bank);
        root = root.child(target(("bay-cyl", i), at, cyl_d, cyl_about(c)));
        // Its number, centred on the bore.
        root = root.child(
            div()
                .absolute()
                .left(px(at.x * w - cyl_d / 2.0))
                .top(px(at.y * h - cyl_d / 2.0))
                .size(px(cyl_d))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(t.t_note))
                .font_family(t.mono)
                .text_color(if c.glow > 0.5 { pal.on_accent } else { pal.text })
                .child(c.num.to_string()),
        );
    }
    for (i, part) in bay.parts.iter().enumerate() {
        let at = part_at(part.label, part.bank, bay.banks);
        root = root.child(target(("bay-part", i), at, 18.0, part_about(part)));
    }
    root
}

/// A cylinder's tooltip: its definition, then its number, bank and firing position, its latest
/// spark and its injector, and knock only where the plant reports it.
pub fn cyl_about(c: &Cyl) -> String {
    let none = theme::NO_VALUE;
    let spark = c.adv.map_or(none.to_string(), |a| format!("{a:.1}° BTDC"));
    let inj = match c.inj_open {
        Some(true) => "open",
        Some(false) => "closed",
        None => none,
    };
    let knock = match c.knock {
        Some(true) => ", knocking",
        _ => "",
    };
    format!(
        "{}\nCylinder {}, bank {}, {} in the firing order\nLast spark {spark}, injector {inj}{knock}",
        crate::glossary::text("bay.Cylinder"),
        c.num,
        c.bank + 1,
        ordinal(c.order + 1),
    )
}

/// A part's tooltip: its definition, then its state.
pub fn part_about(p: &Part) -> String {
    let name = match p.bank {
        Some(b) => format!("{} (bank {})", p.label, b + 1),
        None => p.label.to_string(),
    };
    crate::glossary::join(crate::glossary::text(&format!("bay.{}", p.label)), &format!("{name}: {}", p.state))
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::{ASPECT, At, CYL_R, Cyl, MIN_GAP, PARTS, Part, cyl_about, cyl_at, glow, ordinal, part_about, part_at};

    fn cyls(banks: u8, n: usize) -> Vec<Cyl> {
        let per = n / banks as usize;
        (0..n).map(|i| Cyl { num: i as u8 + 1, bank: (i / per) as u8, slot: i % per, order: i, glow: 0.0, knock: None, adv: None, inj_open: None }).collect()
    }

    /// A cylinder is lit at its spark and dark one cycle on.
    #[test]
    fn a_cylinder_fades_over_one_cycle() {
        assert_eq!((glow(0.0), glow(360.0), glow(720.0), glow(1000.0)), (1.0, 0.5, 0.0, 0.0));
    }

    /// Four, six and eight cylinders, in one bank or two: every bore inside the block, none
    /// overlapping another, and the parts apart from each other and from the bores.
    #[test]
    fn the_bay_lays_out_any_engine() {
        for (banks, n) in [(1u8, 4usize), (1, 6), (2, 6), (2, 8)] {
            let cs = cyls(banks, n);
            let per = n / banks as usize;
            let pts: Vec<At> = cs.iter().map(|c| cyl_at(c, banks, per)).collect();
            for (i, a) in pts.iter().enumerate() {
                assert!((0.3..=0.7).contains(&a.x) && (0.26..=0.66).contains(&a.y), "{banks}x{n}: {a:?}");
                for b in &pts[i + 1..] {
                    let d = (((a.x - b.x) * ASPECT).powi(2) + (a.y - b.y).powi(2)).sqrt();
                    assert!(d >= 2.0 * CYL_R, "{banks}x{n}: bores overlap at {a:?} {b:?}");
                }
            }
            let mut parts: Vec<At> = PARTS.iter().filter(|l| **l != "Exhaust oxygen").map(|l| part_at(l, None, banks)).collect();
            parts.extend((0..banks).map(|b| part_at("Exhaust oxygen", Some(b), banks)));
            for (i, a) in parts.iter().enumerate() {
                for b in &parts[i + 1..] {
                    let d = (((a.x - b.x) * ASPECT).powi(2) + (a.y - b.y).powi(2)).sqrt();
                    assert!(d >= MIN_GAP * ASPECT * 0.6, "{banks}x{n}: parts at {a:?} and {b:?}");
                }
                for c in &pts {
                    let d = (((a.x - c.x) * ASPECT).powi(2) + (a.y - c.y).powi(2)).sqrt();
                    assert!(d > CYL_R, "{banks}x{n}: a part on a bore at {a:?}");
                }
            }
        }
    }

    /// The tooltips: a cylinder's place in the firing order and its knock state; a part's bank.
    #[test]
    fn tooltips_say_what_they_show() {
        let c = Cyl { num: 4, bank: 1, slot: 0, order: 1, glow: 1.0, knock: None, adv: Some(12.5), inj_open: Some(false) };
        let t = cyl_about(&c);
        assert!(t.contains("Cylinder 4, bank 2, 2nd in the firing order\nLast spark 12.5° BTDC, injector closed") && !t.contains("knock"), "{t}");
        // Knock appears only where the plant reports it.
        assert!(cyl_about(&Cyl { knock: Some(true), ..c.clone() }).ends_with("injector closed, knocking"));
        let p = Part { label: "Exhaust oxygen", bank: Some(1), state: "0.80 V".into(), lit: true };
        assert!(part_about(&p).ends_with("Exhaust oxygen (bank 2): 0.80 V"), "{}", part_about(&p));
        assert_eq!((ordinal(1), ordinal(2), ordinal(3), ordinal(11), ordinal(22)), ("1st".into(), "2nd".into(), "3rd".into(), "11th".into(), "22nd".into()));
    }
}
