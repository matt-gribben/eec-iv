//! An automatic transmission as the engine plant runs it (docs/plans/automatics.md §2): which
//! gear the valve body selects from the lever, the solenoids and road speed, the torque
//! converter, its lock-up clutch and the fluid temperature. Everything about a particular gearbox
//! comes from its [`TransmissionDef`] file; these functions hold no gearbox's numbers.
//!
//! The functions are pure: the plant ([`crate::engine`]) holds the state and calls them each
//! step.

use crate::defs::{Drive, TransmissionDef};

/// The output roles of an automatic's valve body in the ledger's vocabulary (automatics plan §3):
/// shift solenoids, the coast clutch, the converter clutch and the pressure control. A signal of
/// one of these names drives a load that is there only with a gearbox fitted.
pub const SOLENOID_ROLES: [&str; 8] = ["ss1", "ss2", "ss3", "ss4", "ss5", "ccs", "tcc", "epc"];

/// What the lever connects the output to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    /// Nothing drives the output and the parking pawl holds it.
    Park,
    /// Nothing drives the output.
    Neutral,
    Reverse,
    /// A forward gear, 1 first.
    Forward(u8),
}

impl Range {
    /// "P", "N", "R" or the forward gear's number.
    pub fn name(self) -> String {
        match self {
            Range::Park => "P".into(),
            Range::Neutral => "N".into(),
            Range::Reverse => "R".into(),
            Range::Forward(g) => g.to_string(),
        }
    }

    /// Whether the turbine drives the output.
    pub fn drives(self) -> bool {
        matches!(self, Range::Reverse | Range::Forward(_))
    }
}

/// What the plant sees of the valve body this step: each solenoid's state by role.
pub trait Solenoids {
    /// Whether the on/off solenoid `role` is on.
    fn on(&self, role: &str) -> bool;
}

impl<F: Fn(&str) -> bool> Solenoids for F {
    fn on(&self, role: &str) -> bool {
        self(role)
    }
}

/// The range the box is in for lever position `lever` (an index into the file's lever), given
/// the solenoids, the forward gear it is in now (0 when it is in none), the output shaft speed
/// (rpm) and the throttle (0..1).
///
/// A forward position takes, in order: its `hold_gear`; else the shift table's row for the
/// solenoids (a pattern no row lists keeps the gear); then at most one hydraulic shift up or down
/// from that gear on road speed and throttle (a gated shift only with its solenoid in the gated
/// state, and back down when the gate closes); then the position's `min_gear` and `max_gear`.
pub fn range(def: &TransmissionDef, lever: usize, sol: &impl Solenoids, current: u8, output_rpm: f64, throttle: f64) -> Range {
    let Some(pos) = def.lever.get(lever) else { return Range::Neutral };
    match pos.drive {
        Drive::None if pos.park => Range::Park,
        Drive::None => Range::Neutral,
        Drive::Reverse => Range::Reverse,
        Drive::Forward => {
            let top = def.forward.len() as u8;
            if let Some(h) = pos.hold_gear {
                return Range::Forward(h.clamp(1, top));
            }
            let mut g = current.clamp(1, top.max(1));
            if let Some(t) = &def.shift {
                let x = if t.solenoids.len() <= 16 {
                    let mut buf = [false; 16];
                    for (slot, r) in buf.iter_mut().zip(&t.solenoids) {
                        *slot = sol.on(r);
                    }
                    t.gear_for(&buf[..t.solenoids.len()])
                } else {
                    let pattern: Vec<bool> = t.solenoids.iter().map(|r| sol.on(r)).collect();
                    t.gear_for(&pattern)
                };
                if let Some(x) = x {
                    g = x;
                }
            }
            let throttle = throttle.clamp(0.0, 1.0);
            let gate_open = |gate: &Option<(String, bool)>| gate.as_ref().is_none_or(|(role, on)| sol.on(role) == *on);
            let up = def.hydraulic.iter().find(|h| h.from == g).filter(|h| gate_open(&h.gate) && output_rpm >= h.up.eval(throttle));
            let down = def.hydraulic.iter().find(|h| h.to == g).filter(|h| !gate_open(&h.gate) || output_rpm < h.down.eval(throttle));
            if let Some(h) = up {
                g = h.to;
            } else if let Some(h) = down {
                g = h.from;
            }
            let lo = pos.min_gear.unwrap_or(1);
            let hi = pos.max_gear.unwrap_or(top);
            Range::Forward(g.clamp(lo, hi.max(lo)))
        }
    }
}

/// The ratio (input over output speed) of `r`; 0 where nothing drives the output.
pub fn ratio(def: &TransmissionDef, r: Range) -> f64 {
    match r {
        Range::Forward(g) => def.forward.get(usize::from(g).wrapping_sub(1)).copied().unwrap_or(0.0),
        Range::Reverse => def.reverse,
        Range::Park | Range::Neutral => 0.0,
    }
}

/// The torques at the converter, N·m: what the impeller takes from the engine and what the
/// turbine gives the gearbox. Negative when the turbine drives the engine (coasting).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConverterTorque {
    pub impeller: f64,
    pub turbine: f64,
}

/// The converter at engine (impeller) speed `ne` and turbine speed `nt`, rpm: impeller torque
/// (Ne / K(SR))², turbine torque TR(SR) times it, SR = Nt / Ne; past coupling (the turbine
/// faster) the turbine drives the engine through the overrun K with no multiplication.
pub fn converter(def: &TransmissionDef, ne: f64, nt: f64) -> ConverterTorque {
    let c = &def.converter;
    let (ne, nt) = (ne.max(0.0), nt.max(0.0));
    if ne <= 0.0 && nt <= 0.0 {
        return ConverterTorque::default();
    }
    if nt <= ne {
        let sr = if ne > 0.0 { nt / ne } else { 0.0 };
        let k = c.k_factor.eval(sr);
        // Past the K curve's last point the capacity rises without bound towards coupling: the
        // torque falls in a straight line to nothing at a speed ratio of 1.
        let last = c.k_factor.x.last().copied().unwrap_or(1.0);
        let taper = if sr > last && last < 1.0 { ((1.0 - sr) / (1.0 - last)).clamp(0.0, 1.0) } else { 1.0 };
        let t = (ne / k).powi(2) * taper;
        ConverterTorque { impeller: t, turbine: t * c.torque_ratio.eval(sr) }
    } else {
        // Overrun: the slip drives the engine.
        let slip = nt - ne;
        let t = -(slip / c.overrun_k).powi(2);
        ConverterTorque { impeller: t, turbine: t }
    }
}

/// How far the lock-up clutch is applied (0..1) for its solenoid's duty (0..1): released at or
/// below the solenoid's `release_duty`, fully applied at or above its `apply_duty`, in proportion
/// between; an on/off solenoid applies at any duty above 0. 0 in a gear the file's lock-up does
/// not allow, or with no lock-up clutch; a lock-up with no solenoid is applied in its gears.
pub fn lockup_target(def: &TransmissionDef, duty: f64, r: Range) -> f64 {
    let Some(l) = &def.converter.lockup else { return 0.0 };
    let Some(role) = l.solenoid.as_deref() else {
        return f64::from(u8::from(matches!(r, Range::Forward(g) if l.gears.contains(&g))));
    };
    let allowed = matches!(r, Range::Forward(g) if l.gears.contains(&g));
    if !allowed {
        return 0.0;
    }
    let duty = duty.clamp(0.0, 1.0);
    match def.solenoid(role).map(|s| (s.release_duty, s.apply_duty)) {
        Some((Some(lo), Some(hi))) if hi > lo => ((duty - lo) / (hi - lo)).clamp(0.0, 1.0),
        Some((_, Some(hi))) => f64::from(u8::from(duty >= hi)),
        _ => f64::from(u8::from(duty > 0.0)),
    }
}

/// The lock-up clutch's engagement one step of `dt` s on, ramping towards `target` over the
/// file's `apply_time` (release as fast).
pub fn lockup_step(def: &TransmissionDef, lock: f64, target: f64, dt: f64) -> f64 {
    let t = def.converter.lockup.as_ref().map_or(0.0, |l| l.apply_time_s);
    if t <= 0.0 {
        return target.clamp(0.0, 1.0);
    }
    let rate = dt / t;
    (lock + (target - lock).clamp(-rate, rate)).clamp(0.0, 1.0)
}

/// The two sides of a clutch for one step: the slip (input faster positive, rad/s), how fast the
/// slip would grow with no clutch torque (rad/s²), and each side's inertia (kg·m²).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClutchSides {
    pub slip: f64,
    pub free_slip_accel: f64,
    pub input_inertia: f64,
    pub output_inertia: f64,
}

/// The torque (N·m) a clutch passes from its input to its output over a step of `dt` s, at
/// `engagement` (0..1) of `capacity` N·m: the torque that would end the step with no slip, held
/// to the capacity. A clutch holding less than its capacity therefore sticks (no slip and no
/// oscillation, whatever the step); past its capacity it slips at the capacity.
pub fn clutch_torque(sides: ClutchSides, capacity: f64, engagement: f64, dt: f64) -> f64 {
    let cap = capacity.max(0.0) * engagement.clamp(0.0, 1.0);
    let inv = 1.0 / sides.input_inertia.max(1e-9) + 1.0 / sides.output_inertia.max(1e-9);
    if cap <= 0.0 || dt <= 0.0 {
        return 0.0;
    }
    let stick = (sides.slip / dt + sides.free_slip_accel) / inv;
    stick.clamp(-cap, cap)
}

/// The ratio one step of `dt` s on while a shift moves from `from` to `to` over `shift_time`
/// s: in a straight line, reaching `to` exactly.
pub fn ratio_step(current: f64, to: f64, from: f64, shift_time: f64, dt: f64) -> f64 {
    if shift_time <= 0.0 || from == to {
        return to;
    }
    let step = (to - from).abs() * dt / shift_time;
    if (to - current).abs() <= step {
        to
    } else {
        current + step * (to - current).signum()
    }
}

/// An on/off solenoid's shift valve one step of `dt` s on: its signal pressure `level` (0 the
/// solenoid's off state, 1 its on state) moves towards the drive `driven` as a first-order lag
/// that is 90 % of the way after `response_s` (the file's `response`; time constant
/// `response_s / ln 10`). The valve reads on at and above half way. With no response it follows
/// the drive at once. A real solenoid's armature and the valve's oil column do not follow a
/// drive that drops for a millisecond or two; a steady change takes effect after
/// `response_s * ln 2 / ln 10` s.
pub fn solenoid_step(level: f64, driven: bool, response_s: Option<f64>, dt: f64) -> f64 {
    let target = if driven { 1.0 } else { 0.0 };
    match response_s {
        Some(r) if r > 0.0 => {
            let tau = r / std::f64::consts::LN_10;
            level + (target - level) * (1.0 - (-dt / tau).exp())
        }
        _ => target,
    }
}

/// The fluid temperature one step of `dt` s on: first order towards the coolant plus the file's
/// rise, over its time constant.
pub fn tft_step(def: &TransmissionDef, tft_c: f64, coolant_c: f64, dt: f64) -> f64 {
    let Some(t) = &def.tft else { return coolant_c };
    let target = coolant_c + t.rise_over_coolant_k;
    if t.time_constant_s <= 0.0 {
        return target;
    }
    tft_c + (target - tft_c) * (dt / t.time_constant_s).min(1.0)
}

/// An automatic gearbox as the plant holds it between steps (out of `EngineState`, so a manual
/// car's state is unchanged).
#[derive(Clone, Debug)]
pub struct Gearbox {
    pub def: std::sync::Arc<TransmissionDef>,
    /// The lever position (an index into the file's lever).
    pub lever: usize,
    pub range: Range,
    /// The forward gear last selected (0 before the first).
    pub gear: u8,
    /// The ratio the gearbox runs at now (moving between gears during a shift); 0 in P and N.
    pub ratio: f64,
    shift_from: f64,
    pub turbine_rpm: f64,
    pub output_rpm: f64,
    /// The lock-up clutch's engagement, 0..1.
    pub lock: f64,
    pub tft_c: f64,
    /// The car rolls backward (the plant's speed is a size; this is its direction).
    pub backward: bool,
    /// Each solenoid's state as the plant last read it, in the file's solenoid order, and the
    /// lock-up solenoid's duty (0..1).
    pub solenoids: Vec<bool>,
    /// Each solenoid's shift valve signal pressure, 0 (off) to 1 (on), in the file's solenoid
    /// order ([`solenoid_step`]); `solenoids` is whether it is at or past half way.
    pub solenoid_level: Vec<f64>,
    pub lockup_duty: f64,
    /// The torques of the last step, N·m: the impeller's load on the engine, the turbine's, and
    /// what the lock-up clutch passed.
    pub impeller_nm: f64,
    pub turbine_nm: f64,
    pub clutch_nm: f64,
}

impl Gearbox {
    pub fn new(def: std::sync::Arc<TransmissionDef>, fluid_c: f64) -> Gearbox {
        let n = def.solenoids.len();
        // The range the lever gives with every solenoid off, so a box read before its first step
        // (a parked car on opening) is in it.
        let r = range(&def, def.default_lever, &|_: &str| false, 0, 0.0, 0.0);
        Gearbox {
            lever: def.default_lever,
            range: r,
            gear: if let Range::Forward(g) = r { g } else { 0 },
            ratio: 0.0,
            shift_from: 0.0,
            turbine_rpm: 0.0,
            output_rpm: 0.0,
            lock: 0.0,
            tft_c: fluid_c,
            backward: false,
            solenoids: vec![false; n],
            solenoid_level: vec![0.0; n],
            lockup_duty: 0.0,
            impeller_nm: 0.0,
            turbine_nm: 0.0,
            clutch_nm: 0.0,
            def,
        }
    }

    /// The lever position's name.
    pub fn lever_name(&self) -> &str {
        self.def.lever.get(self.lever).map_or("", |p| p.name.as_str())
    }

    /// The solenoid `role`'s state as last read.
    pub fn solenoid_on(&self, role: &str) -> bool {
        self.def.solenoids.iter().position(|s| s.role == role).is_some_and(|i| self.solenoids[i])
    }

    /// The solenoids one step of `dt` s on, solenoid `i` (in the file's solenoid order) driven
    /// on when `driven(i)`: its valve moves by the file's `response` ([`solenoid_step`]) and
    /// reads on at half way.
    pub fn drive_solenoids(&mut self, driven: impl Fn(usize) -> bool, dt: f64) {
        let def = self.def.clone();
        for (i, s) in def.solenoids.iter().enumerate() {
            let d = driven(i);
            let lv = solenoid_step(self.solenoid_level[i], d, s.response_s, dt);
            self.solenoid_level[i] = lv;
            self.solenoids[i] = lv >= 0.5;
        }
    }

    /// One step's selection: the range for the lever, solenoids, output speed and throttle; a
    /// new gear starts a shift (the ratio moves from where it is over the file's shift time); the
    /// lock-up clutch moves towards what its solenoid asks in this range.
    pub fn select(&mut self, throttle: f64, dt: f64) {
        let def = self.def.clone();
        let sols = self.solenoids.clone();
        let on = |role: &str| def.solenoids.iter().position(|s| s.role == role).is_some_and(|i| sols[i]);
        let r = range(&def, self.lever, &on, self.gear, self.output_rpm, throttle);
        let target = ratio(&def, r);
        if r != self.range {
            self.shift_from = self.ratio;
            // A forward range's gear; none outside them, so a forward range starts again from
            // what the solenoids and the hydraulics give.
            self.gear = match r {
                Range::Forward(g) => g,
                _ => 0,
            };
            self.range = r;
        }
        self.ratio = match r {
            // From P or N the drive engages at once (the garage shift's own timing is not
            // modelled); between gears the ratio moves over the shift time.
            Range::Park | Range::Neutral => 0.0,
            _ if self.shift_from == 0.0 => target,
            _ => ratio_step(self.ratio, target, self.shift_from, def.shift_time_s, dt),
        };
        let want = lockup_target(&def, self.lockup_duty, r);
        self.lock = lockup_step(&def, self.lock, want, dt);
    }

    /// One step of the converter and lock-up clutch at engine speed `ne_rpm`. With drive, the
    /// turbine turns at the output speed times the ratio and `sides` describes the clutch's two
    /// sides (engine and the car seen at the turbine); without, the turbine follows the engine
    /// freely. Returns (load on the engine, torque into the gearbox), N·m.
    pub fn couple(&mut self, ne_rpm: f64, engine_net_nm: f64, engine_inertia: f64, out_inertia: f64, out_load_nm: f64, dt: f64) -> (f64, f64) {
        self.turbine_rpm = if self.range.drives() {
            // Turned by the output; against the way the car moves the turbine is held (taken
            // as standing: the converter at stall).
            let along = (self.range == Range::Reverse) == self.backward;
            if along { self.output_rpm * self.ratio } else { 0.0 }
        } else {
            // Free: nothing loads the turbine, so it turns with the impeller and the converter
            // passes nothing (its drag in P and N is not modelled).
            ne_rpm
        };
        let c = converter(&self.def, ne_rpm, self.turbine_rpm);
        let rad = std::f64::consts::PI / 30.0;
        let clutch = match &self.def.converter.lockup {
            Some(l) if self.range.drives() && self.lock > 0.0 => {
                let sides = ClutchSides {
                    slip: (ne_rpm - self.turbine_rpm) * rad,
                    free_slip_accel: (engine_net_nm - c.impeller) / engine_inertia - (c.turbine - out_load_nm) / out_inertia,
                    input_inertia: engine_inertia,
                    output_inertia: out_inertia,
                };
                clutch_torque(sides, l.capacity_nm, self.lock, dt)
            }
            _ => 0.0,
        };
        self.impeller_nm = c.impeller;
        self.turbine_nm = c.turbine;
        self.clutch_nm = clutch;
        let into = if self.range.drives() { c.turbine + clutch } else { 0.0 };
        (c.impeller + clutch, into)
    }

    /// The fluid one step on, towards the coolant.
    pub fn warm(&mut self, coolant_c: f64, dt: f64) {
        self.tft_c = tft_step(&self.def, self.tft_c, coolant_c, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::{Doc, TransmissionDef};

    fn file(rel: &str) -> String {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("definitions").join(rel);
        std::fs::read_to_string(p).unwrap()
    }

    fn def_from(text: &str) -> TransmissionDef {
        TransmissionDef::from_doc(&Doc::parse(text, "test").unwrap_or_else(|r| panic!("{r}"))).unwrap_or_else(|r| panic!("{r}"))
    }

    fn r4() -> TransmissionDef {
        def_from(&file("transmissions/4r70w.toml"))
    }

    fn sol(ss1: bool, ss2: bool) -> impl Fn(&str) -> bool {
        move |r: &str| match r {
            "ss1" => ss1,
            "ss2" => ss2,
            _ => false,
        }
    }

    fn lever(d: &TransmissionDef, name: &str) -> usize {
        d.lever_index(name).unwrap()
    }

    /// The 4R70W's truth table through its lever (S-MK8-OBD's solenoid chart).
    #[test]
    fn truth_table_selects_the_gear() {
        let d = r4();
        let od = lever(&d, "OD");
        let pats = [((true, false), 1), ((false, false), 2), ((false, true), 3), ((true, true), 4)];
        for ((a, b), g) in pats {
            assert_eq!(range(&d, od, &sol(a, b), 1, 1000.0, 0.2), Range::Forward(g), "{a} {b}");
        }
        // The lever decides P, R and N whatever the solenoids; 2 and 1 stop at 2nd.
        assert_eq!(range(&d, lever(&d, "P"), &sol(true, true), 4, 0.0, 0.0), Range::Park);
        assert_eq!(range(&d, lever(&d, "R"), &sol(true, false), 0, 0.0, 0.0), Range::Reverse);
        assert_eq!(range(&d, lever(&d, "N"), &sol(true, false), 0, 0.0, 0.0), Range::Neutral);
        assert_eq!(range(&d, lever(&d, "2"), &sol(true, true), 4, 1000.0, 0.2), Range::Forward(2));
        assert_eq!(range(&d, lever(&d, "1"), &sol(true, false), 1, 500.0, 0.2), Range::Forward(1));
        assert_eq!(range(&d, lever(&d, "1"), &sol(false, true), 1, 500.0, 0.2), Range::Forward(2));
        assert_eq!((ratio(&d, Range::Forward(1)), ratio(&d, Range::Reverse), ratio(&d, Range::Park)), (2.84, 2.32, 0.0));
    }

    /// With every solenoid off (no power, or the key off) the box holds its failsafe gear.
    #[test]
    fn all_off_is_the_failsafe() {
        let d = r4();
        let off = |_: &str| false;
        for current in [1, 2, 3, 4] {
            assert_eq!(range(&d, lever(&d, "OD"), &off, current, 2000.0, 0.5), Range::Forward(2));
        }
    }

    /// A box with hydraulic shifts (the AOD's kind) moves up and down a gear on output speed and
    /// throttle, and a gated shift waits for its solenoid.
    #[test]
    fn hydraulic_rows_shift_by_speed() {
        let curve = |name: &str, y: &str| format!("[{name}]\norigin = \"model\"\nlabel = \"INFERENCE\"\nsrc = \"x\"\nx_unit = \"1\"\ny_unit = \"rpm\"\nx = [0.0, 1.0]\ny = {y}\n");
        let row = |n: &str, from: u8, up: &str, down: &str, gate: &str| {
            format!(
                "[hydraulic.{n}]\nfrom = {{ v = {from}, label = \"INFERENCE\", src = \"x\" }}\nto = {{ v = {}, label = \"INFERENCE\", src = \"x\" }}\n{gate}{}{}",
                from + 1,
                curve(&format!("hydraulic.{n}.up"), up),
                curve(&format!("hydraulic.{n}.down"), down)
            )
        };
        let base = file("transmissions/4r70w.toml");
        let start = base.find("# One row per gear").unwrap();
        let end = base.find("[converter]").unwrap();
        let mut text = format!("{}{}", &base[..start], &base[end..]);
        text.push('\n');
        text += &row("s12", 1, "[500, 1500]", "[300, 900]", "");
        text += &row("s23", 2, "[900, 2500]", "[600, 1500]", "");
        text += &row("s34", 3, "[1300, 3000]", "[1000, 2200]", "gate = { v = \"ss1\", label = \"INFERENCE\", src = \"x\" }\ngate_on = { v = false, label = \"INFERENCE\", src = \"x\" }\n");
        let d = def_from(&text);
        let od = lever(&d, "OD");
        let off = |_: &str| false;
        // Light throttle: up through the gears as speed rises, one step at a time.
        let mut g = 1;
        let mut seen = vec![];
        for rpm in [400.0, 600.0, 1000.0, 1400.0, 1400.0] {
            if let Range::Forward(x) = range(&d, od, &off, g, rpm, 0.0) {
                g = x;
            }
            seen.push(g);
        }
        assert_eq!(seen, [1, 2, 3, 4, 4]);
        // Full throttle holds the lower gear to a higher speed.
        assert_eq!(range(&d, od, &off, 1, 1000.0, 1.0), Range::Forward(1));
        // Down again under the down curve, not before (hysteresis).
        assert_eq!(range(&d, od, &off, 2, 800.0, 0.0), Range::Forward(2));
        assert_eq!(range(&d, od, &off, 2, 250.0, 0.0), Range::Forward(1));
        // The gated 3-4 shift: closed while ss1 is on, and 4th falls back to 3rd when it closes.
        let ss1_on = |r: &str| r == "ss1";
        assert_eq!(range(&d, od, &ss1_on, 3, 2000.0, 0.0), Range::Forward(3));
        assert_eq!(range(&d, od, &ss1_on, 4, 2000.0, 0.0), Range::Forward(3));
    }

    /// At stall the converter takes (Ne / K)² and doubles it; near coupling it passes little.
    #[test]
    fn converter_stalls_and_couples() {
        let d = r4();
        let k = d.converter.k_factor.eval(0.0);
        let stall = converter(&d, 2000.0, 0.0);
        assert!((stall.impeller - (2000.0 / k).powi(2)).abs() < 1e-9);
        assert!((stall.turbine / stall.impeller - 2.0).abs() < 1e-12);
        // Stall speed: where the impeller takes the engine's torque. About 2400 rpm at 400 N·m
        // with K 120 (the 1998 chart gives 2116-2471 rpm).
        let ne = k * 400.0_f64.sqrt();
        assert!((2300.0..2500.0).contains(&ne), "{ne}");
        // Near coupling: little torque, no multiplication.
        let near = converter(&d, 2000.0, 1960.0);
        assert!(near.impeller < 0.1 * stall.impeller && (near.turbine - near.impeller).abs() < 1e-9);
        // Coasting: the turbine drives the engine.
        let coast = converter(&d, 1500.0, 1800.0);
        assert!(coast.impeller < 0.0 && coast.turbine == coast.impeller);
        assert_eq!(converter(&d, 0.0, 0.0), ConverterTorque::default());
    }

    /// The lock-up clutch: applied only in its gears and by duty, it pulls the slip between two
    /// spinning inertias to nothing.
    #[test]
    fn lockup_pulls_slip_to_zero() {
        let d = r4();
        // Duty: 20 % releases, 90 % applies fully (the file's tcc).
        assert_eq!(lockup_target(&d, 0.1, Range::Forward(3)), 0.0);
        assert!((lockup_target(&d, 0.55, Range::Forward(3)) - 0.5).abs() < 1e-12);
        assert_eq!(lockup_target(&d, 1.0, Range::Forward(4)), 1.0);
        assert_eq!(lockup_target(&d, 1.0, Range::Forward(1)), 0.0, "not in 1st (S-MK8-OBD)");
        assert_eq!(lockup_target(&d, 1.0, Range::Neutral), 0.0);
        // Engine (0.2 kg·m²) at 2500 rpm and turbine side (0.5 kg·m² seen at the turbine) at
        // 2200 rpm, the engine making 150 N·m against a 150 N·m load: the clutch brings them
        // together.
        let (ie, it) = (0.2, 0.5);
        let rpm = std::f64::consts::PI / 30.0;
        let (mut we, mut wt, mut lock) = (2500.0 * rpm, 2200.0 * rpm, 0.0);
        let dt = 0.001;
        let cap = d.converter.lockup.as_ref().unwrap().capacity_nm;
        let mut slips = vec![];
        for i in 0..3000 {
            lock = lockup_step(&d, lock, 1.0, dt);
            let c = converter(&d, we / rpm, wt / rpm);
            let (te, tt) = (150.0 - c.impeller, c.turbine - 150.0);
            let sides = ClutchSides { slip: we - wt, free_slip_accel: te / ie - tt / it, input_inertia: ie, output_inertia: it };
            let tc = clutch_torque(sides, cap, lock, dt);
            we += (te - tc) / ie * dt;
            wt += (tt + tc) / it * dt;
            if i % 500 == 499 {
                slips.push(((we - wt) / rpm).round());
            }
        }
        assert_eq!(lock, 1.0);
        assert!(slips.windows(2).all(|w| w[1] <= w[0]), "slip falls: {slips:?}");
        assert!(((we - wt) / rpm).abs() < 0.01, "slip {} rpm", (we - wt) / rpm);
        // Past its capacity it slips at the capacity.
        let big = ClutchSides { slip: 100.0, free_slip_accel: 0.0, input_inertia: ie, output_inertia: it };
        assert_eq!((clutch_torque(big, 600.0, 0.5, dt), clutch_torque(ClutchSides { slip: -100.0, ..big }, 600.0, 0.5, dt)), (300.0, -300.0));
        assert_eq!(clutch_torque(big, 600.0, 0.0, dt), 0.0);
    }

    /// Review fixes: in P and N nothing loads the engine (the free turbine turns with it), and
    /// the converter passes nothing at coupling, so there is no step there on a light coast.
    #[test]
    fn a_free_turbine_loads_nothing() {
        let d = std::sync::Arc::new(r4());
        let mut g = Gearbox::new(d.clone(), 20.0);
        for ne in [800.0, 3000.0, 6000.0] {
            let (load, into) = g.couple(ne, 100.0, 0.25, f64::INFINITY, 0.0, 0.001);
            assert_eq!((load, into, g.turbine_rpm), (0.0, 0.0, ne), "{ne} rpm in P");
        }
        assert_eq!(converter(&d, 2000.0, 2000.0), ConverterTorque::default());
        let just_below = converter(&d, 2000.0, 1999.0);
        let just_above = converter(&d, 2000.0, 2001.0);
        assert!(just_below.impeller.abs() < 0.5 && just_above.impeller.abs() < 0.5, "{just_below:?} {just_above:?}");
        // Leaving the forward ranges forgets the gear.
        let on = |_: &str| false;
        let _ = on;
        g.lever = d.lever_index("OD").unwrap();
        g.select(0.2, 0.01);
        assert_eq!((g.range, g.gear), (Range::Forward(2), 2));
        g.lever = d.lever_index("N").unwrap();
        g.select(0.2, 0.01);
        assert_eq!((g.range, g.gear), (Range::Neutral, 0));
    }

    #[test]
    fn shifts_and_fluid_move_over_time() {
        let d = r4();
        let mut r = 2.84;
        let mut steps = 0;
        while r != 1.55 {
            r = ratio_step(r, 1.55, 2.84, d.shift_time_s, 0.01);
            steps += 1;
        }
        assert!((40..=41).contains(&steps), "0.4 s at 10 ms: {steps}");
        let mut t = 20.0;
        for _ in 0..600 {
            t = tft_step(&d, t, 90.0, 1.0);
        }
        // One time constant: about 63 % of the way from 20 to 90 degC.
        assert!((t - (90.0 - 70.0 * (-1.0_f64).exp())).abs() < 0.2, "{t}");
    }

    /// An on/off solenoid's valve is 90 % of the way after its response and reads on at half
    /// way; with no response it follows the drive at once.
    #[test]
    fn a_solenoid_valve_follows_its_response() {
        let (r, dt) = (0.03, 0.001);
        let mut lv = 0.0;
        let mut on_after = None;
        for i in 1..=30 {
            lv = solenoid_step(lv, true, Some(r), dt);
            if on_after.is_none() && lv >= 0.5 {
                on_after = Some(i);
            }
        }
        assert!((lv - 0.9).abs() < 1e-9, "90 % after the response: {lv}");
        // Half way after response x ln 2 / ln 10, about 9 ms.
        assert_eq!(on_after, Some(10));
        assert_eq!(solenoid_step(1.0, false, None, dt), 0.0);
        assert_eq!(solenoid_step(0.0, true, None, dt), 1.0);
    }

    /// The A4LDE in 4th (solenoid C on) on its file's solenoid response: a drive that drops for
    /// 1 or 2 ms a few times a second, as EXIT's LSO A does (r-transmission.md section 12), leaves
    /// the box in 4th at every 1 ms step; a real change of pattern (C off: 3rd) still shifts once
    /// the valve has moved, and back again.
    #[test]
    fn the_box_holds_its_gear_through_a_dropout_and_still_shifts() {
        let d = std::sync::Arc::new(def_from(&file("transmissions/a4lde.toml")));
        assert!(d.solenoid("ss3").and_then(|s| s.response_s).is_some(), "the file gives a response");
        let ss3 = d.solenoids.iter().position(|s| s.role == "ss3").unwrap();
        let mut g = Gearbox::new(d.clone(), 80.0);
        g.lever = d.lever_index("D").unwrap();
        g.output_rpm = 1500.0;
        let dt = 0.001;
        let step = |g: &mut Gearbox, c: bool| {
            g.drive_solenoids(|i| i == ss3 && c, dt);
            g.select(0.12, dt);
        };
        for _ in 0..200 {
            step(&mut g, true);
        }
        assert_eq!(g.range, Range::Forward(4));
        // Three seconds of the drive with a 1 or 2 ms dropout every 400 ms.
        for ms in 0..3000u32 {
            let p = ms % 400;
            let dropped = p == 0 || (p == 1 && ms % 800 == 1);
            step(&mut g, !dropped);
            assert_eq!(g.range, Range::Forward(4), "at {ms} ms");
        }
        // Solenoid C off for good: 3rd once its valve is past half way (about 9 ms), not before.
        let mut shifted = None;
        for ms in 1..=100 {
            step(&mut g, false);
            if shifted.is_none() && g.range == Range::Forward(3) {
                shifted = Some(ms);
            }
        }
        let at = shifted.expect("shifts to 3rd");
        assert!((5..=15).contains(&at), "3rd after {at} ms");
        for _ in 0..100 {
            step(&mut g, true);
        }
        assert_eq!(g.range, Range::Forward(4), "and back to 4th");
    }
}
