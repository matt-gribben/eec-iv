//! What each input control on screen is, frame by frame (UI polish spec §5.3, the driven-signal
//! rule). GPUI-free, so the rule is unit-tested; the panels draw from it.
//!
//! A switch, checkbox, slider or segmented choice is drawn only for state the user owns. While
//! the strategy, the engine, the bench, the PIP generator or a routine changes a value, its
//! control becomes an indicator of the same footprint: a lamp for a bit, a read-only meter with
//! its number for an analog value, the value itself for a choice. A signal faster than the frame
//! rate (an HSI pin the engine drives, an HSO channel) is shown as activity with its frequency
//! and duty from the pin's edge ring, never as a level sampled per frame. The user's control
//! returns when the source lets go.

use crate::gates::Control;
use crate::machine::Machine;
use eec_emu::engine::{EngineSim, IgnitionChoice};
use eec_emu::periph::HsoEdgeRing;
use eec_emu::session::EngineSettings;

/// The least window a pin's activity is measured over (0.5 s, in states at `sps` states per
/// second): edges within it light the lamp and give its rate. A slower signal gets a longer window
/// ([`window`]).
pub fn rate_window(sps: u64) -> u64 {
    sps / 2
}

/// The longest period (1.2 s, about 0.8 Hz; in states at `sps`) a pin's window follows; a longer
/// gap between rises (a prime pulse, then cranking seconds later) is no period.
pub fn max_period(sps: u64) -> u64 {
    sps * 6 / 5
}

/// The window a pin's activity is measured over: 2.5 of its latest periods, so a periodic signal
/// always has two rises and an edge inside it (lit, with its rate, at every phase), at least
/// [`rate_window`] and at most 3 s.
pub fn window(ring: &HsoEdgeRing, sps: u64) -> u64 {
    let least = rate_window(sps);
    ring.last_period().filter(|&t| t <= max_period(sps)).map_or(least, |t| (t * 5 / 2).max(least))
}

/// What drives a value the user would otherwise set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    Engine,
    Bench,
    Routine,
}

impl Driver {
    /// The tooltip of the indicator that stands in for the control.
    pub fn tooltip(self) -> &'static str {
        match self {
            Driver::Engine => "Driven by Engine",
            Driver::Bench => "Driven by Bench",
            Driver::Routine => "Driven by Routine",
        }
    }
}

/// Activity of a pin from its edge ring: lit while edges arrive (an edge within its [`window`]),
/// with frequency (Hz) and duty (0-1) while it switches. A pin at rest is unlit whatever its
/// level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Activity {
    pub lit: bool,
    pub rate: Option<(f64, f64)>,
}

impl Activity {
    /// `sps` is the machine's states per second.
    pub fn of(ring: &HsoEdgeRing, now: u64, sps: u64) -> Activity {
        let w = window(ring, sps);
        let rate = ring.rate(now, w).map(|(f, d)| (f * sps as f64, d));
        let lit = ring.iter().last().is_some_and(|e| e.state > now.saturating_sub(w) && e.state <= now);
        Activity { lit, rate }
    }

    /// "53.3 Hz", or nothing at rest.
    pub fn hz_text(&self) -> String {
        self.rate.map_or(String::new(), |(hz, _)| format!("{hz:.1} Hz"))
    }

    /// "50 %", or nothing at rest.
    pub fn duty_text(&self) -> String {
        self.rate.map_or(String::new(), |(_, duty)| format!("{:.0} %", duty * 100.0))
    }
}

/// The user's engine controls a routine can change: the Engine sliders (RPM, throttle, rollers,
/// brake, ambient, in the units the sliders use), the gear and the dyno. The routine's run
/// puts back warm-up, faults and ignition itself (`RoutineRun::end`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserEngine {
    pub sliders: [f64; 5],
    /// Gear and dyno, when an engine was there to read them.
    pub gear_hold: Option<(u8, bool)>,
    /// An automatic's lever position and rollers hold, when the engine has one.
    pub lever: Option<usize>,
    pub hold_speed: Option<bool>,
}

impl UserEngine {
    /// The user's values: the slider positions and the engine's gear and dyno.
    pub fn read(sliders: [f64; 5], e: Option<&EngineSim>) -> UserEngine {
        UserEngine { sliders, gear_hold: e.map(|e| (e.ctl.gear, e.ctl.hold_rpm)), lever: e.and_then(|e| e.gearbox.as_ref().map(|g| g.lever)), hold_speed: e.filter(|e| e.gearbox.is_some()).map(|e| e.ctl.hold_speed) }
    }

    /// The engine command that hands the user's values back to `e`: only the controls whose
    /// value differs.
    pub fn settings(&self, e: &EngineSim) -> EngineSettings {
        let mut s = slider_settings(self.sliders, e);
        if let Some((gear, hold)) = self.gear_hold {
            s.gear = (gear != e.ctl.gear).then_some(gear);
            s.hold = (hold != e.ctl.hold_rpm).then_some(hold);
        }
        if let Some(h) = self.hold_speed.filter(|&h| h != e.ctl.hold_speed && e.gearbox.is_some()) {
            s.hold_speed = Some(h);
        }
        if let (Some(l), Some(gb)) = (self.lever, &e.gearbox) {
            s.lever = (l != gb.lever).then(|| gb.def.lever.get(l).map(|p| p.name.clone())).flatten();
        }
        s
    }
}

/// The engine command that puts the Vehicle tab's slider positions (RPM, throttle %, rollers
/// MPH, brake %, ambient °C) into `e`: only the controls whose value differs, so a copy that
/// changes nothing sends nothing.
pub fn slider_settings(sliders: [f64; 5], e: &EngineSim) -> EngineSettings {
    let [rpm, throttle, mph, brake, ambient] = sliders;
    let c = &e.ctl;
    // Compared as the engine stores them (throttle and brake as 0-1).
    let differs = |now: f64, stored: f64, v: f64| (now != stored).then_some(v);
    EngineSettings {
        rpm: differs(c.rpm, rpm, rpm),
        throttle: differs(c.throttle, throttle / 100.0, throttle),
        mph: differs(c.mph, mph, mph),
        brake: differs(c.brake, brake / 100.0, brake),
        ambient: differs(c.ambient_c, ambient, ambient),
        ..EngineSettings::default()
    }
}

/// The user's engine controls while a routine drives the engine: kept when the routine takes
/// it, handed back when it lets go, so the user's controls return with the user's values (§5.3),
/// not the routine's last ones.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldControls(Option<UserEngine>);

impl HeldControls {
    /// Before every draw of the engine's controls: `driven` is whether a routine drives the
    /// engine now, `user` reads the user's values. Returns the values to put back on the first
    /// call after the routine lets go (it ended, failed, was stopped or was cancelled by Reset
    /// or Open); a routine that replaces another keeps the values held for the first.
    pub fn track(&mut self, driven: bool, user: impl FnOnce() -> UserEngine) -> Option<UserEngine> {
        match (driven, self.0.is_some()) {
            (true, false) => {
                self.0 = Some(user());
                None
            }
            (false, true) => self.0.take(),
            _ => None,
        }
    }
}

/// One control as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The user's bit.
    Switch { on: bool, enabled: bool },
    /// The user's analog setting.
    Slider { value: f64, enabled: bool },
    /// The user's exclusive choice (index into its options).
    Choice { index: Option<usize>, enabled: bool },
    /// A driven bit.
    Lamp { on: bool },
    /// A driven analog value; `frac` is its place on the control's range (0-1).
    Meter { value: f64, frac: f32 },
    /// A driven choice, shown as its value.
    Value { text: String },
    /// A pin switching faster than the display.
    Pulse(Activity),
}

impl Kind {
    /// Whether the user sets this control (a switch, slider or choice).
    pub fn user_owned(&self) -> bool {
        matches!(self, Kind::Switch { .. } | Kind::Slider { .. } | Kind::Choice { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ctl {
    pub id: String,
    pub kind: Kind,
    /// Who drives it, when the user does not.
    pub by: Option<Driver>,
}

fn ctl(id: impl Into<String>, kind: Kind, by: Option<Driver>) -> Ctl {
    Ctl { id: id.into(), kind, by }
}

fn frac(v: f64, min: f64, max: f64) -> f32 {
    ((v - min) / (max - min)).clamp(0.0, 1.0) as f32
}

/// HSI pin `i`: the user's switch, or the activity of the source that drives it (the PIP
/// control's generator drives HSI0 as activity too, with no other source named). A pin STI
/// grounds is a lamp of its level: the user's STI switch owns it, or, while `routine_sti`, the
/// routine.
pub fn hsi_pin(m: &Machine, i: usize, routine_sti: bool) -> Ctl {
    let id = format!("hsi{i}");
    let Some(p) = m.cpu().map(|c| &c.bus.periph) else {
        return ctl(id, Kind::Switch { on: m.inputs().pins[i], enabled: false }, None);
    };
    if let Some(by) = m.hsi_driver(i) {
        return ctl(id, Kind::Pulse(Activity::of(&p.hsi_edges[i], p.states, p.states_per_second)), Some(by));
    }
    if i == 0 && m.pip_generated() {
        return ctl(id, Kind::Pulse(Activity::of(&p.hsi_edges[i], p.states, p.states_per_second)), None);
    }
    if m.sti_level_pin() == Some(i as u8) && m.inputs().sti_grounded {
        let level = p.hsi_pins() >> i & 1 == 1;
        return ctl(id, Kind::Lamp { on: level }, routine_sti.then_some(Driver::Routine));
    }
    ctl(id, Kind::Switch { on: m.inputs().pins[i], enabled: true }, None)
}

/// STI grounded: the user's switch, or a lamp while a routine that grounds STI runs.
pub fn sti(m: &Machine, routine_sti: bool) -> Ctl {
    let grounded = m.inputs().sti_grounded;
    if routine_sti {
        return ctl("sti", Kind::Lamp { on: grounded }, Some(Driver::Routine));
    }
    // Gate: CONSUMERS[self_test] "ui STI switch".
    let gate = m.gate(Control::StiSwitch);
    ctl("sti", Kind::Switch { on: grounded && gate.is_ok(), enabled: m.has_rom() && gate.is_ok() }, None)
}

/// Top of the PIP control's range, rpm.
pub const PIP_MAX_RPM: f64 = 8000.0;

/// The PIP control: the user's generator rate, or (while the engine sends PIP) the engine's
/// speed measured from the PIP pin's edges.
pub fn pip(m: &Machine) -> Ctl {
    let engine_pip = m.owned_hsi() & 1 != 0;
    match m.cpu().map(|c| &c.bus.periph) {
        Some(p) if engine_pip => {
            let rpm = Activity::of(&p.hsi_edges[0], p.states, p.states_per_second).rate.map_or(0.0, |(hz, _)| hz * 60.0 / m.pips_per_rev());
            ctl("pip", Kind::Meter { value: rpm, frac: frac(rpm, 0.0, PIP_MAX_RPM) }, Some(Driver::Engine))
        }
        p => ctl("pip", Kind::Slider { value: m.inputs().pip_rpm as f64, enabled: p.is_some() }, None),
    }
}

/// A/D channel `ch`: the user's slider (raw counts), or the live value the plant drives.
pub fn ad(m: &Machine, ch: usize) -> Ctl {
    let id = format!("ad{ch}");
    let owned = m.owned_ad() >> ch & 1 == 1;
    match m.cpu() {
        Some(c) if owned => {
            let raw = c.bus.periph.ad_inputs[ch] as f64;
            let by = if m.engine().is_some() { Driver::Engine } else { Driver::Bench };
            ctl(id, Kind::Meter { value: raw, frac: frac(raw, 0.0, 1023.0) }, Some(by))
        }
        c => ctl(id, Kind::Slider { value: m.ad_values[ch] as f64, enabled: c.is_some() }, None),
    }
}

/// HSO channel `ch`: an output the strategy drives, always activity.
pub fn hso_channel(m: &Machine, ch: usize) -> Option<Ctl> {
    let p = &m.cpu()?.bus.periph;
    Some(ctl(format!("hso{ch}"), Kind::Pulse(Activity::of(&p.hso_edges[ch], p.states, p.states_per_second)), None))
}

pub const HSO_CHANNELS: usize = 10;

/// Warm-up rates the Warm-up choice offers.
pub const WARMUP_RATES: [f64; 4] = [1.0, 10.0, 60.0, 300.0];
/// Gears the Gear choice offers.
/// The gear choice's labels: neutral, then the linked vehicle's gears (neutral alone with none);
/// on an automatic, its lever positions as its transmission file names them.
/// The gear the vehicle is in: on a manual the driver's gear ("N" or 1-5), on an automatic the
/// range the gearbox has engaged ("P", "R", "N" or the forward gear), not the lever.
pub fn gear_now(e: &EngineSim) -> String {
    match &e.gearbox {
        Some(gb) => gb.range.name(),
        None if e.ctl.gear == 0 => "N".to_string(),
        None => e.ctl.gear.to_string(),
    }
}

/// The engine and turbine speeds, rpm, at least this far apart: the converter clutch slips. A
/// clutch that holds sticks and the turbine turns with the engine (to well under 0.1 rpm in the
/// plant), however hard it is applied; a display threshold, not a property of the clutch.
const LOCKUP_SLIP_RPM: f64 = 1.0;

/// The line under the gear while the drive slips: the driver's clutch part way in a gear, or an
/// automatic's converter clutch applied and slipping in a driving range (how hard it is applied);
/// `None` otherwise.
pub fn gear_slip(e: &EngineSim) -> Option<String> {
    match &e.gearbox {
        Some(gb) => (gb.range.drives() && gb.lock > 0.005 && (e.state.rpm - gb.turbine_rpm).abs() >= LOCKUP_SLIP_RPM).then(|| format!("Lock-up {:.0} %", gb.lock * 100.0)),
        None => (e.ctl.gear > 0 && e.state.clutch < 0.99).then(|| format!("Clutch {:.0} %", e.state.clutch * 100.0)),
    }
}

pub fn gear_labels(e: &EngineSim) -> Vec<String> {
    if let Some(gb) = &e.gearbox {
        return gb.def.lever.iter().map(|p| p.name.clone()).collect();
    }
    std::iter::once("N".to_string()).chain((1..=e.cfg.gear_count()).map(|g| g.to_string())).collect()
}

/// The engine command the gear choice's option `ix` sends: the gear, or on an automatic the
/// lever position.
pub fn gear_choice_settings(e: &EngineSim, ix: usize) -> EngineSettings {
    match &e.gearbox {
        Some(gb) => EngineSettings { lever: gb.def.lever.get(ix).map(|p| p.name.clone()), ..EngineSettings::default() },
        None => EngineSettings { gear: Some(ix as u8), ..EngineSettings::default() },
    }
}

/// One engine slider: its id, label, range and the control value it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineSlider {
    Throttle,
    Brake,
    Rpm,
    Rollers,
    Ambient,
}

impl EngineSlider {
    pub const ALL: [EngineSlider; 5] = [EngineSlider::Throttle, EngineSlider::Brake, EngineSlider::Rpm, EngineSlider::Rollers, EngineSlider::Ambient];

    pub fn id(self) -> &'static str {
        match self {
            EngineSlider::Throttle => "throttle",
            EngineSlider::Brake => "brake",
            EngineSlider::Rpm => "rpm",
            EngineSlider::Rollers => "rollers",
            EngineSlider::Ambient => "ambient",
        }
    }

    /// The control's value and its range, in the units the slider uses.
    pub fn value(self, e: &EngineSim) -> (f64, f64, f64) {
        let c = &e.ctl;
        match self {
            EngineSlider::Throttle => (c.throttle * 100.0, 0.0, 100.0),
            EngineSlider::Brake => (c.brake * 100.0, 0.0, 100.0),
            EngineSlider::Rpm => (c.rpm, 300.0, 6400.0),
            EngineSlider::Rollers => (c.mph, 0.0, 120.0),
            EngineSlider::Ambient => (c.ambient_c, -20.0, 45.0),
        }
    }

    /// Whether the user can move it now (RPM and Rollers set the dyno; Brake is idle on it).
    pub fn enabled(self, e: &EngineSim) -> bool {
        match self {
            EngineSlider::Rpm | EngineSlider::Rollers => e.ctl.hold_rpm,
            EngineSlider::Brake => !e.ctl.hold_rpm,
            EngineSlider::Throttle | EngineSlider::Ambient => true,
        }
    }
}

/// An engine slider: the user's, or (while a routine drives the engine) a meter of the value.
pub fn engine_slider(e: &EngineSim, s: EngineSlider, scripted: bool) -> Ctl {
    let (v, lo, hi) = s.value(e);
    if scripted {
        return ctl(s.id(), Kind::Meter { value: v, frac: frac(v, lo, hi) }, Some(Driver::Routine));
    }
    ctl(s.id(), Kind::Slider { value: v, enabled: s.enabled(e) }, None)
}

/// An engine switch: the user's, or a lamp of its state while a routine drives the engine.
pub fn engine_switch(id: impl Into<String>, on: bool, scripted: bool) -> Ctl {
    if scripted {
        return ctl(id, Kind::Lamp { on }, Some(Driver::Routine));
    }
    ctl(id, Kind::Switch { on, enabled: true }, None)
}

/// An engine choice: the user's, or its value while a routine drives the engine.
pub fn engine_choice(id: impl Into<String>, index: Option<usize>, text: String, enabled: bool, scripted: bool) -> Ctl {
    if scripted {
        return ctl(id, Kind::Value { text }, Some(Driver::Routine));
    }
    ctl(id, Kind::Choice { index, enabled }, None)
}

/// The ignition choice's label for `c`.
pub fn ignition_label(c: IgnitionChoice) -> String {
    match c {
        IgnitionChoice::Auto => "Auto".to_string(),
        c => c.name().to_uppercase(),
    }
}

/// The engine's switches: (id, label, on), as drawn in the Vehicle controls.
pub fn engine_switches(e: &EngineSim) -> Vec<(String, String, bool)> {
    use eec_emu::ignition::IgnitionKind;
    let tfi = e.ignition.kind() == IgnitionKind::Tfi;
    let mut v = vec![("hold-rpm".to_string(), "Dyno".to_string(), e.ctl.hold_rpm)];
    // An automatic on rollers: the road speed held, the engine free.
    if e.gearbox.is_some() {
        v.push(("hold-speed".into(), "Rollers hold".into(), e.ctl.hold_speed));
    }
    // The gearbox's connector unplugged, on any car whose strategy names gearbox signals (an
    // automatic's, or the strategy's solenoids in a car with a manual box).
    if !e.gearbox_connector().is_empty() {
        v.push(("gearbox-unplugged".into(), "Gearbox unplugged".into(), e.ctl.faults.gearbox_unplugged));
    }
    // The runners' vacuum chain, on an engine whose runners have a vacuum actuator: the solenoid
    // held open (as engine conversions run it) and the actuator's hose off.
    if e.runner().is_some_and(|r| r.vacuum.is_some()) {
        v.push(("runner-solenoid-open".into(), "Runner solenoid held open".into(), e.ctl.faults.runner_solenoid_held_open));
        v.push(("runner-hose-off".into(), "Runner vacuum hose off".into(), e.ctl.faults.runner_vacuum_hose_off));
    }
    if tfi {
        v.push(("sig-pip".into(), "Signature PIP".into(), e.ctl.signature_pip));
    }
    v.push(("spark-out-open".into(), if tfi { "SPOUT disconnected" } else { "SAW disconnected" }.into(), e.ctl.faults.spark_out_open));
    for c in 0..e.ignition_status().coil_fires.len() as u8 {
        v.push((format!("coil-open-{c}"), format!("Coil {} open", (b'A' + c) as char), e.ctl.faults.coil_open >> c & 1 == 1));
    }
    // A user fault on an engine with a wastegate (boost plan D10).
    if matches!(e.charged(), Some(eec_emu::engine::ChargedParts::Turbo { .. })) {
        v.push(("wastegate-shut".into(), "Wastegate stuck shut".into(), e.ctl.faults.wastegate_shut));
    }
    // A frequency MAP sensor the plant drives for the module (F2).
    if e.reads_map() {
        v.push(("map-open".into(), "MAP sensor unplugged".into(), e.ctl.faults.map_open));
    }
    // The cam (CID) signal the plant drives for the module (EEC-V V4c).
    if e.has_cam() {
        v.push(("cam-open".into(), "Cam open".into(), e.ctl.faults.cam_open));
    }
    // The driver's A/C request, where the profile names its switch input.
    if e.has_ac_switch() {
        v.push(("ac".into(), "A/C".into(), e.ctl.ac));
    }
    // The driver steering against a load, where the profile or the car has a use for it.
    if e.has_steering() {
        v.push(("steer".into(), "Steering".into(), e.ctl.steer));
    }
    // An automatic's overdrive cancel button, where the profile maps its switch input.
    if e.has_od_cancel() {
        v.push(("od-cancel".into(), "O/D cancel".into(), e.ctl.od_cancel));
    }
    v
}

/// Every engine control as drawn.
pub fn engine(e: &EngineSim, scripted: bool) -> Vec<Ctl> {
    let mut v: Vec<Ctl> = EngineSlider::ALL.iter().map(|&s| engine_slider(e, s, scripted)).collect();
    v.extend(engine_switches(e).into_iter().map(|(id, _, on)| engine_switch(id, on, scripted)));
    let labels = gear_labels(e);
    // An automatic's lever moves on the dyno too (a car on rollers); a manual's gear does not.
    let (gear, enabled) = match &e.gearbox {
        Some(gb) => (gb.lever, true),
        None => (e.ctl.gear as usize, !e.ctl.hold_rpm),
    };
    let gear = gear.min(labels.len() - 1);
    v.push(engine_choice("gear", Some(gear), labels[gear].clone(), enabled, scripted));
    let rate = WARMUP_RATES.iter().position(|&r| r == e.ctl.warmup_rate);
    v.push(engine_choice("warmup", rate, format!("{}x", e.ctl.warmup_rate), true, scripted));
    let ign = IgnitionChoice::ALL.iter().position(|&i| i == e.ctl.ignition);
    v.push(engine_choice("ignition", ign, ignition_label(e.ctl.ignition), true, scripted));
    v
}

/// Every input control of the main window, as drawn now. `scripted`: a routine drives the
/// engine; `routine_sti`: a routine grounds and opens STI.
#[cfg(test)]
pub fn all(m: &Machine, scripted: bool, routine_sti: bool) -> Vec<Ctl> {
    let mut v: Vec<Ctl> = (0..8).map(|i| hsi_pin(m, i, routine_sti)).collect();
    v.push(sti(m, routine_sti));
    v.push(pip(m));
    v.extend((0..16).map(|ch| ad(m, ch)));
    v.extend((0..HSO_CHANNELS).filter_map(|ch| hso_channel(m, ch)));
    if let Some(e) = m.engine() {
        v.extend(engine(e, scripted));
    }
    v
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{Activity, Driver, HeldControls, Kind, UserEngine, all};
    use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
    use crate::machine::{Machine, Origin, Plant, Rom};
    use eec_emu::routine::{self, RoutineRun};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn a9l() -> Option<Machine> {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
        // Skip only without the research tree; with it, a missing image fails the test.
        if !path.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).is_some_and(|c| c.is_dir()) {
            return None;
        }
        let rom = Rom::from_path(path).expect("the A9L ROM is in the repository");
        let mut m = crate::test_library::machine();
        m.load(rom).expect("A9L loads");
        Some(m)
    }

    /// The Vehicle tab's switches follow `edis_from` through the fitted module (no UI edit):
    /// GUFB's ledger text with `edis_from = 4` on the A9L image, under the engine plant.
    /// Hphidres 2 keeps the TFI's switches (Signature PIP, SPOUT, its one coil); 4 fits an
    /// EDIS-8, with the SAW and its four coils, and the Ignition readout follows.
    /// EEC-V V4c: "Cam open" is a fault switch on an engine whose plant drives a cam (VET1's CID)
    /// and absent where it drives none (ANY1).
    #[test]
    fn cam_open_switch_follows_the_cam() {
        let lib = crate::test_library::library();
        let engine = |strategy: &str| {
            let l = lib.ledgers.iter().find(|l| l.strategy == strategy).unwrap_or_else(|| panic!("{strategy}"));
            eec_emu::engine::EngineSim::for_ledger(l).unwrap_or_else(|| panic!("{strategy} engine"))
        };
        let ids = |e: &eec_emu::engine::EngineSim| super::engine_switches(e);
        assert!(ids(&engine("50a1cbf8")).iter().any(|(id, label, on)| id == "cam-open" && label == "Cam open" && !on));
        assert!(!ids(&engine("58665f2f")).iter().any(|(id, ..)| id == "cam-open"));
    }

    #[test]
    fn coil_switches_follow_edis_from() {
        use eec_emu::ledger::{Registry, StrategyLedger};
        let Some(stock) = a9l() else { return };
        let image = stock.rom().unwrap().image.clone();
        let (text, sig) = crate::test_library::gufb_files();
        let from = "edis_from      = { v = 1,";
        assert_eq!(text.matches(from).count(), 1, "GUFB's edis_from");
        let l = StrategyLedger::parse(&text.replacen(from, "edis_from      = { v = 4,", 1), "research/09-calibrations/GUFB/ledger.toml", &sig).unwrap_or_else(|r| panic!("{r}"));
        let reg = Registry::from_ledgers(vec![l]);
        let hph = reg.ledgers[0].scalar("hphidres").and_then(|s| s.addr).expect("scalar.hphidres") as usize;
        let tfi = ["Dyno", "Signature PIP", "SPOUT disconnected", "Coil A open"];
        let edis8 = ["Dyno", "SAW disconnected", "Coil A open", "Coil B open", "Coil C open", "Coil D open"];
        for (byte, kind, want) in [(2u8, "TFI", &tfi[..]), (4, "EDIS-8", &edis8[..])] {
            let mut m = Machine::with_registry(reg.clone());
            m.set_inputs(|i| i.plant = Plant::Engine);
            m.load(Rom::from_bytes(None, image.clone())).unwrap();
            assert_eq!(m.plant(), Plant::Engine);
            m.cpu_mut().unwrap().bus.mem[hph] = byte;
            m.run(DEFAULT_STATES_PER_SECOND / 5, u64::MAX, || false);
            let e = m.engine().expect("the engine");
            let got: Vec<String> = super::engine_switches(e).into_iter().map(|(_, label, _)| label).collect();
            assert_eq!(got, want, "Hphidres {byte}");
            let (_, own) = crate::panels::engine::readouts(Some(e), None);
            assert_eq!(own.iter().find(|r| r.label == "Ignition").map(|r| r.engine.as_str()), Some(kind), "Hphidres {byte}");
        }
    }

    /// Touches every control a routine can drive: the engine's sliders, switches and choices,
    /// and STI.
    const DRIVER: &str = "\
name Driven
ambient 25
warmup 10
engine-temp 80
start
wait 3
throttle 20 over 1
gear 1
brake 10
wait 1
sti ground
hold 1500
rollers 30
wait 1
spark-out open
wait 1
spark-out connected
gear N
hold off
ignition tfi
sti open
warmup 1
ambient 15
wait 1
";

    /// The driven-signal rule (spec §5.3): with the Engine vehicle running and a routine
    /// driving it, no switch, slider or choice on screen changes state without the user; the
    /// values the engine and the routine change show on indicators, and the PIP pin as activity.
    #[test]
    fn nothing_the_user_owns_moves_by_itself() {
        let mut m = a9l().expect("the A9L ROM is in the repository");
        m.set_inputs(|i| i.plant = Plant::Engine);
        let mut run = RoutineRun::new(routine::parse(DRIVER).expect("the test routine parses"));
        let (scripted, sti) = (run.routine.needs_engine(), run.routine.uses_self_test());
        assert!(scripted && sti);
        let mut seen: HashMap<String, Kind> = HashMap::new();
        let mut changed: HashMap<String, usize> = HashMap::new();
        let mut pulses = 0;
        let mut sti_pin_by_routine = 0;
        let sti_pin = format!("hsi{}", m.sti_level_pin().expect("an HSI STI"));
        m.with_host(|h| run.poll(h));
        for _ in 0..(30 * 60) {
            if !run.is_running() {
                break;
            }
            m.run(100_000, u64::MAX, || false);
            m.with_host(|h| run.poll(h));
            let running = run.is_running();
            for c in all(&m, scripted && running, sti && running) {
                if c.id == "hsi0" && matches!(c.kind, Kind::Pulse(a) if a.rate.is_some()) {
                    pulses += 1;
                }
                // The STI pin the routine grounds: a lamp with the routine's mark and tooltip.
                if c.id == sti_pin && matches!(c.kind, Kind::Lamp { .. }) {
                    assert_eq!(c.by, Some(Driver::Routine), "{c:?}");
                    sti_pin_by_routine += 1;
                }
                if let Some(prev) = seen.get(&c.id) {
                    if prev.user_owned() && c.kind.user_owned() {
                        assert_eq!(prev, &c.kind, "{} changed with no user input", c.id);
                    }
                    if *prev != c.kind {
                        *changed.entry(c.id.clone()).or_default() += 1;
                    }
                }
                if running {
                    assert!(!c.kind.user_owned() || c.by.is_none(), "{c:?}");
                    if ["throttle", "brake", "rpm", "rollers", "ambient", "hold-rpm", "gear", "warmup", "ignition", "sti"].contains(&c.id.as_str()) {
                        assert_eq!(c.by, Some(Driver::Routine), "{c:?}");
                    }
                }
                seen.insert(c.id.clone(), c.kind);
            }
        }
        assert_eq!(run.status, routine::RunStatus::Finished, "{:?}", run.log.last());
        assert!(pulses > 10, "the engine's PIP shows as activity with a rate");
        assert!(sti_pin_by_routine > 10, "the STI pin shows the routine grounding it");
        // The routine's changes reached the screen, on indicators.
        for id in ["throttle", "brake", "rollers", "ambient", "gear", "hold-rpm", "spark-out-open", "sti", "pip"] {
            assert!(changed.get(id).copied().unwrap_or(0) > 0, "{id} never changed: {changed:?}");
        }
        // The routine has ended: the user's controls are back.
        let after = all(&m, false, false);
        let get = |id: &str| after.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}")).clone();
        assert!(matches!(get("throttle").kind, Kind::Slider { .. }));
        assert!(matches!(get("hold-rpm").kind, Kind::Switch { .. }));
        assert!(matches!(get("gear").kind, Kind::Choice { index: Some(0), .. }));
        assert!(matches!(get("sti").kind, Kind::Switch { on: false, .. }));
        assert_eq!(get("hsi0").by, Some(Driver::Engine));
        assert_eq!(get("pip").by, Some(Driver::Engine));
    }

    /// With no plant every pin and channel is the user's; the PIP generator drives HSI0 (as
    /// activity) while the PIP control runs; the bench drives its BP pin and its A/D channels.
    #[test]
    fn sources_take_controls_over_and_give_them_back() {
        let mut m = a9l().expect("the A9L ROM is in the repository");
        m.set_inputs(|i| i.plant = Plant::None);
        let none = all(&m, false, false);
        assert!(none.iter().filter(|c| c.id.starts_with("hsi") || c.id.starts_with("ad") || c.id == "pip").all(|c| c.kind.user_owned()));
        m.set_inputs(|i| i.pip_rpm = 800.0);
        m.run(400_000, u64::MAX, || false);
        let generated = all(&m, false, false);
        let hsi0 = generated.iter().find(|c| c.id == "hsi0").unwrap();
        assert_eq!(hsi0.by, None, "the user's PIP control drives it");
        assert!(matches!(hsi0.kind, Kind::Pulse(a) if a.rate.is_some_and(|(hz, d)| (hz - 800.0 * m.pips_per_rev() / 60.0).abs() < 1.0 && (d - 0.5).abs() < 0.05)), "{hsi0:?}");
        assert!(matches!(generated.iter().find(|c| c.id == "pip").unwrap().kind, Kind::Slider { value, .. } if value == 800.0));
        m.set_inputs(|i| {
            i.pip_rpm = 0.0;
            i.plant = Plant::Bench;
        });
        m.run(400_000, u64::MAX, || false);
        let bench = all(&m, false, false);
        let bp = m.profile().unwrap().bench.as_ref().unwrap().bp.expect("A9L's bench has BP").hsi as usize;
        assert_eq!(bench.iter().find(|c| c.id == format!("hsi{bp}")).unwrap().by, Some(Driver::Bench));
        assert!(bench.iter().any(|c| c.id.starts_with("ad") && c.by == Some(Driver::Bench) && matches!(c.kind, Kind::Meter { .. })));
        assert!(bench.iter().find(|c| c.id == "hsi1").unwrap().kind.user_owned(), "KI stays the user's on the bench");
        m.set_inputs(|i| i.plant = Plant::None);
        assert!(all(&m, false, false).iter().filter(|c| c.id.starts_with("hsi") || c.id.starts_with("ad")).all(|c| c.kind.user_owned()));
    }

    /// A routine takes the engine: the user's values are kept (read once, before the sliders
    /// follow the routine). It lets go: they come back once. A routine that replaces another
    /// (no frame in between with the engine free) keeps the first values.
    #[test]
    fn the_users_slider_values_come_back_when_the_routine_lets_go() {
        let user = UserEngine { sliders: [700.0, 5.0, 3.0, 10.0, 25.0], gear_hold: Some((0, false)), lever: None, hold_speed: None };
        let routine = UserEngine { sliders: [1500.0, 30.0, 0.0, 0.0, 25.0], gear_hold: Some((3, true)), lever: None, hold_speed: None };
        let mut held = HeldControls::default();
        assert_eq!(held.track(false, || user), None, "free: nothing held");
        assert_eq!(held.track(true, || user), None, "taken: held");
        // While the routine runs the sliders show its values; they are not read again.
        for _ in 0..3 {
            assert_eq!(held.track(true, || panic!("read while held")), None);
        }
        assert_eq!(held.track(false, || routine), Some(user), "let go: the user's values");
        assert_eq!(held.track(false, || routine), None, "handed back once");
        assert_eq!(held, HeldControls::default());
        held.track(true, || user);
        held.track(true, || routine); // Replaced: no free frame between the two routines.
        assert_eq!(held.track(false, || routine), Some(user));
    }

    /// Spec §5.3: a routine stopped after it changed the gear, the dyno and the sliders hands
    /// every one of them back to the user's values, in the engine as well as on screen.
    #[test]
    fn a_stopped_routine_gives_back_the_gear_and_the_dyno() {
        let mut m = a9l().expect("the A9L ROM is in the repository");
        m.set_inputs(|i| i.plant = Plant::Engine);
        let sliders = [900.0, 0.0, 3.0, 5.0, 20.0];
        let mut held = HeldControls::default();
        let read = |m: &Machine| UserEngine::read(sliders, m.engine());
        // The user's own: gear N, no dyno.
        let before = read(&m);
        assert_eq!(before.gear_hold, Some((0, false)));
        held.track(true, || read(&m));
        let mut run = RoutineRun::new(routine::parse("name Gear\nstart\nwait 1\ngear 3\nhold 2500\nthrottle 30\nwait 30\n").expect("parses"));
        m.with_host(|h| run.poll(h));
        // 3 s: past `hold`, well inside the last wait.
        for _ in 0..150 {
            m.run(100_000, u64::MAX, || false);
            m.with_host(|h| run.poll(h));
        }
        let e = m.engine().expect("the engine");
        assert_eq!((e.ctl.gear, e.ctl.hold_rpm, e.ctl.rpm), (3, true, 2500.0), "the routine drove them");
        assert!(run.is_running());
        m.cancel_routine(&mut run);
        let back = held.track(false, || panic!("read on release")).expect("handed back");
        let s = back.settings(m.engine().expect("the engine"));
        m.engine_command(s, Origin::Ui).expect("in range");
        assert_eq!(m.log.len(), 1, "one command hands everything back: {:?}", m.log);
        let e = m.engine().expect("the engine");
        assert_eq!((e.ctl.gear, e.ctl.hold_rpm), (0, false), "gear and dyno are the user's again");
        assert_eq!((e.ctl.rpm, e.ctl.throttle, e.ctl.mph, e.ctl.brake, e.ctl.ambient_c), (900.0, 0.0, 3.0, 0.05, 20.0));
        let after = all(&m, false, false);
        let get = |id: &str| after.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}")).kind.clone();
        assert!(matches!(get("gear"), Kind::Choice { index: Some(0), .. }));
        assert!(matches!(get("hold-rpm"), Kind::Switch { on: false, .. }));
    }

    /// Spec §5.3: a fast signal's lamp is lit while edges arrive, never by the level a stopped
    /// pin rests at.
    #[test]
    fn a_pin_at_rest_is_unlit_whatever_its_level() {
        use eec_emu::periph::{HsoEdge, HsoEdgeRing};
        let mut ring = HsoEdgeRing::default();
        for k in 0..20u64 {
            ring.push(HsoEdge { state: 1_000 + 10_000 * k, high: k % 2 == 0 });
        }
        let last = ring.iter().last().unwrap().state;
        assert!(Activity::of(&ring, last + 1, DEFAULT_STATES_PER_SECOND).lit, "switching: lit");
        ring.push(HsoEdge { state: last + 10_000, high: true });
        let rest = Activity::of(&ring, last + 10 * super::rate_window(DEFAULT_STATES_PER_SECOND), DEFAULT_STATES_PER_SECOND);
        assert_eq!(rest, Activity { lit: false, rate: None }, "resting high: unlit");
    }

    /// A slow periodic signal (VSS at walking pace, PIP at the generator's lowest step, an
    /// injector fired once per engine cycle at a slow crank) is lit with its rate at every phase, down to about 0.8 Hz; once it
    /// stops, the lamp goes out after 2.5 periods (0.5 s for a fast signal).
    #[test]
    fn slow_pulses_stay_lit_with_their_rate() {
        use super::{max_period, rate_window, window};
        use eec_emu::periph::{HsoEdge, HsoEdgeRing};
        let sps = DEFAULT_STATES_PER_SECOND as f64;
        for hz in [1.67, 3.33, 13.3] {
            let period = (sps / hz).round() as u64;
            let edges: Vec<HsoEdge> = (0..12u64).flat_map(|i| [HsoEdge { state: 1_000 + i * period, high: true }, HsoEdge { state: 1_000 + i * period + period / 2, high: false }]).collect();
            // The ring as it stands at `now`: the edges so far.
            let at = |now: u64| {
                let mut ring = HsoEdgeRing::default();
                edges.iter().filter(|e| e.state <= now).for_each(|e| ring.push(*e));
                ring
            };
            let start = 1_000 + 8 * period;
            for k in 0..50u64 {
                let now = start + k * 3 * period / 50;
                let a = Activity::of(&at(now), now, DEFAULT_STATES_PER_SECOND);
                let (f, d) = a.rate.unwrap_or_else(|| panic!("{hz} Hz at {now}: no rate"));
                assert!(a.lit, "{hz} Hz at {now}: unlit");
                assert!((f - hz).abs() / hz < 0.02, "{hz} Hz read as {f}");
                assert!((d - 0.5).abs() < 0.05, "{hz} Hz duty {d}");
            }
            // Stopped: unlit once its window has passed since the last edge.
            let ring = at(u64::MAX);
            let last = ring.iter().last().unwrap().state;
            let w = window(&ring, DEFAULT_STATES_PER_SECOND);
            assert!((rate_window(DEFAULT_STATES_PER_SECOND)..=3 * DEFAULT_STATES_PER_SECOND).contains(&w), "{hz} Hz window {w}");
            assert_eq!(Activity::of(&ring, last + w + 1, DEFAULT_STATES_PER_SECOND), Activity { lit: false, rate: None }, "{hz} Hz stopped");
            if hz > 4.0 {
                assert_eq!(w, rate_window(DEFAULT_STATES_PER_SECOND), "a fast signal keeps the 0.5 s window");
            }
        }
        // A lone edge after a long quiet does not widen the window.
        let mut ring = HsoEdgeRing::default();
        ring.push(HsoEdge { state: 1_000, high: true });
        ring.push(HsoEdge { state: 2_000, high: false });
        ring.push(HsoEdge { state: 1_000 + 5 * DEFAULT_STATES_PER_SECOND, high: true });
        assert!(ring.last_period().unwrap() > max_period(DEFAULT_STATES_PER_SECOND));
        assert_eq!(window(&ring, DEFAULT_STATES_PER_SECOND), rate_window(DEFAULT_STATES_PER_SECOND));
        let at = 1_000 + 5 * DEFAULT_STATES_PER_SECOND;
        assert_eq!(Activity::of(&ring, at + 1, DEFAULT_STATES_PER_SECOND), Activity { lit: true, rate: None }, "a lone pulse lights with no rate");
        assert!(!Activity::of(&ring, at + rate_window(DEFAULT_STATES_PER_SECOND) + 1, DEFAULT_STATES_PER_SECOND).lit);
    }

    /// The pin row's frequency and duty fit their fixed slots at the extremes.
    #[test]
    fn pulse_texts_fit_their_slots() {
        use crate::theme::{DUTY_CHARS, HZ_CHARS};
        for (hz, duty) in [(9999.94, 0.9996), (0.05, 0.0), (400.0, 0.5)] {
            let a = Activity { lit: true, rate: Some((hz, duty)) };
            assert!(a.hz_text().chars().count() <= HZ_CHARS, "{:?}", a.hz_text());
            assert!(a.duty_text().chars().count() <= DUTY_CHARS, "{:?}", a.duty_text());
        }
        assert_eq!(Activity { lit: true, rate: Some((53.33, 0.5)) }.hz_text(), "53.3 Hz");
        assert_eq!(Activity { lit: true, rate: Some((53.33, 0.5)) }.duty_text(), "50 %");
        assert_eq!(Activity { lit: false, rate: None }.hz_text(), "");
    }
}
