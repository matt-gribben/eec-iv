//! Vehicle tab: what drives the ECU's inputs (Manual, Bench or Engine), the controls of that
//! source (the PIP generator in Manual; the key, start, stall, throttle, gear, brake, a dyno with RPM held
//! and the rest in Engine) and the engine's readouts beside the ECU's own (its RAM, through the
//! strategy's dashboard profile).

use crate::app::EecApp;
use crate::gates::Control;
use crate::glossary;
use crate::key_switch::{self, Let, Press};
use crate::machine::Plant;
use crate::controls::{self, Driver, EngineSlider, Kind};
use crate::theme::{self, NO_VALUE, fixed, table};
use crate::units;
use eec_emu::defs::BoostKind;
use eec_emu::engine::{DashboardReadings, EngineMode, EngineSim, IgnitionChoice};
use eec_emu::ignition::IgnitionKind;
use eec_emu::ledger::LearnedRatios;
use eec_emu::session::EngineSettings;
use eec_emu::Cpu;
use eec_emu::power::KeyPosition;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

fn f(c: f64) -> f64 {
    c * 1.8 + 32.0
}

/// `v` in the units the user chose: "71 °F", "21.7 °C" (no negative zero).
fn shown(c: units::Conv, v: f64, prec: usize) -> String {
    format!("{} {}", fixed(c.apply(v), prec), c.unit)
}

/// Width of the controls column (sliders and choices).
const CONTROLS_W: f32 = 330.0;
/// Width of one switch cell in the controls column: two to a row.
const SWITCH_CELL_W: f32 = CONTROLS_W / 2.0;
/// Width of the fault switches column, one to a row.
const FAULTS_W: f32 = 156.0;
/// Height of the tab's header row.
const HEADER_H: f32 = 28.0;
/// Height of the start-phase strip under the header (the bottom panel's default height grows by
/// it, so the engine's controls stay above the fold).
pub const PHASE_ROW_H: f32 = 24.0;
/// Height of the engine and car file row under the header (RUTH on BOB B3; the bottom panel's
/// default height grows by it too).
pub const PLANT_FILES_H: f32 = HEADER_H;
/// Width of a Vehicle segment.
pub const PLANT_SEG_W: f32 = 64.0;
/// The engine's mode text slot, in mono glyphs ("Cranking 10.0 s").
const MODE_CHARS: usize = 16;
/// Readout columns: (label, Engine, ECU) of the first group, (label, Engine) of the second.
const READOUT_1: (f32, f32, f32) = (72.0, 132.0, 104.0);
const READOUT_2: (f32, f32) = (96.0, 300.0);

/// The plants in the Vehicle choice, in order.
pub const PLANTS: [(Plant, &str); 3] = [(Plant::None, "Manual"), (Plant::Bench, "Bench"), (Plant::Engine, "Engine")];

impl EecApp {
    pub(crate) fn render_vehicle(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let plant = self.machine.plant();
        let engine = self.machine.engine().filter(|_| plant == Plant::Engine);
        // Gate: CONSUMERS[dashboard] "ui Dashboard" (the ECU column and lamps).
        let ecu = self.machine.readings();
        let header = self.render_vehicle_header(cx);
        let left = match engine {
            Some(e) => self.render_engine_controls(e, cx).into_any_element(),
            None if plant == Plant::None => self.render_pip(cx).into_any_element(),
            None => h_flex().w(px(CONTROLS_W + FAULTS_W + 12.0)).flex_none().into_any_element(),
        };
        let body = h_flex()
            .id("vehicle-body")
            .flex_1()
            .min_h_0()
            .w_full()
            .items_start()
            .gap_3()
            .px_2()
            .pt_1()
            .child(left)
            .child(theme::probe(render_readouts(engine, ecu.as_ref(), learning_rows(engine, self.machine.declares_ratio_learning(), self.machine.ratio_learning().as_ref())), "vehicle-readouts"))
            .overflow_y_scrollbar();
        let files = engine.and_then(|e| self.render_plant_files(e, cx));
        v_flex().flex_1().min_h_0().w_full().child(header).children(files).children(self.render_phase_row()).child(body).into_any_element()
    }

    /// The engine and the car the engine plant runs this strategy on (RUTH on BOB B3): a menu of
    /// the engine files it can run (its cylinder count) and one of the vehicle files, each naming
    /// the file in use. Held while a routine drives the engine.
    fn render_plant_files(&self, e: &EngineSim, cx: &mut Context<Self>) -> Option<Div> {
        let (engines, vehicles) = self.machine.plant_offer()?.clone();
        let t = theme::tok();
        let scripted = self.routine_drives_engine();
        let now_engine = e.cfg.engine_id.clone();
        let now_vehicle = e.cfg.vehicle.as_ref().map(|v| v.id.clone());
        let menu = |id: &'static str, label: &'static str, key: &'static str, current: String, items: Vec<String>, engine: bool, cx: &mut Context<Self>| {
            let app = cx.entity().downgrade();
            let button = Button::new(id)
                .xsmall()
                .tab_stop(false)
                .disabled(scripted)
                .child(div().font_family(t.mono).child(current.clone()))
                .dropdown_menu(move |mut menu, _, _| {
                    for item in &items {
                        let (app, item, checked) = (app.clone(), item.clone(), *item == current);
                        menu = menu.item(PopupMenuItem::element({
                            let item = item.clone();
                            move |_, _| div().text_size(px(theme::tok().t_ui)).font_family(theme::mono()).child(item.clone())
                        }).checked(checked).on_click(move |_, window, cx| {
                            let _ = app.update(cx, |this, cx| {
                                let (e, v) = if engine { (Some(item.clone()), this.machine.plant_files_chosen().1) } else { (this.machine.plant_files_chosen().0, Some(item.clone())) };
                                if let Err(why) = this.machine.set_plant_files(e, v) {
                                    eprintln!("plant files: {why}");
                                }
                                this.refocus(window, cx);
                                cx.notify();
                            });
                        }));
                    }
                    menu
                });
            h_flex()
                .gap_2()
                .items_center()
                .child(div().id(label).w(px(theme::SLIDER_LABEL_W)).flex_none().text_color(t.c.muted).child(label).tooltip(theme::gloss(key)))
                .child(div().id(SharedString::from(format!("{id}-tip"))).flex_none().child(button).tooltip(theme::gloss(key)))
        };
        let row = h_flex()
            .id("plant-files")
            .h(px(PLANT_FILES_H))
            .flex_none()
            .w_full()
            .gap_4()
            .px_2()
            .border_b_1()
            .border_color(t.c.border)
            .child(menu("plant-engine", "Engine", "veh.Engine file", now_engine, engines, true, cx))
            .children(now_vehicle.map(|v| menu("plant-car", "Car", "veh.Car file", v, vehicles, false, cx)));
        Some(theme::probe(div().w_full().child(row), "plant-files"))
    }

    /// The start-phase strip, full width under the header: the chips and the region, the detail
    /// line, and the badges at the right. Shown with a ROM, whatever the vehicle.
    fn render_phase_row(&self) -> Option<Div> {
        let m = crate::phase_strip::of(&self.machine)?;
        let t = theme::tok();
        Some(theme::probe(
            h_flex()
                .h(px(PHASE_ROW_H))
                .flex_none()
                .w_full()
                .gap_3()
                .px_2()
                .overflow_hidden()
                .border_b_1()
                .border_color(t.c.border)
                .child(crate::phase_strip::chips(&m, "veh-chip"))
                .child(crate::phase_strip::detail(&m, "veh-detail"))
                .child(div().flex_1())
                .child(crate::phase_strip::badges(&m, "veh-badge")),
            "veh-phase",
        ))
    }

    /// The ignition key and its VPWR lamp, `Vehicle` with its choice, Start, Stall and the
    /// engine's mode, then the ECU's state lamps.
    fn render_vehicle_header(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let has_rom = self.has_rom();
        let plant = self.machine.plant();
        let scripted = self.routine_drives_engine();
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let gates = [Ok(()), self.machine.gate(Control::VehicleBench), self.machine.gate(Control::VehicleEngine)];
        let segments = PLANTS
            .iter()
            .zip(gates)
            .map(|((_, label), gate)| theme::Segment::new(*label).about(glossary::text(&format!("plant.{label}"))).gated(if has_rom { gate } else { Ok(()) }))
            .collect();
        let selected = PLANTS.iter().position(|(p, _)| *p == plant);
        // A routine that drives the engine holds the vehicle at Engine while it runs.
        let select = theme::segmented(
            "plant",
            segments,
            selected,
            has_rom && !scripted,
            PLANT_SEG_W,
            cx.listener(move |this: &mut EecApp, ix: &usize, window, cx| {
                let Some(&(p, _)) = PLANTS.get(*ix) else { return };
                let gate = match p {
                    Plant::None => Ok(()),
                    // Gate: CONSUMERS[bench] "ui Vehicle: Bench".
                    Plant::Bench => this.machine.gate(Control::VehicleBench),
                    // Gate: CONSUMERS[engine] "ui Vehicle: Engine".
                    Plant::Engine => this.machine.gate(Control::VehicleEngine),
                };
                if gate.is_ok() && !this.routine_drives_engine() {
                    this.set_inputs(|inp| inp.plant = p);
                }
                this.refocus(window, cx);
                cx.notify();
            }),
        );
        // Gate: CONSUMERS[engine] "ui Start".
        let start_gate = self.machine.gate(Control::Start);
        let engine = self.machine.engine().filter(|_| plant == Plant::Engine);
        let mode = engine.map(|e| e.mode());
        let mode_text = engine.map_or(String::new(), |e| match e.mode() {
            EngineMode::Off if e.state.stalled => "Stalled".to_string(),
            EngineMode::Off => "Off".to_string(),
            EngineMode::Crank => format!("Cranking {:.1} s", e.state.mode_s),
            EngineMode::Run => format!("Running {:.0} s", e.state.mode_s),
        });
        // Start turns the key to Start until the engine runs (the key's own gate: no routine, the
        // engine profile and vehicle).
        let key_start = self.key_gate(KeyPosition::Start);
        let start = theme::main_action(
            Button::new("engine-start")
                .xsmall()
                .label("Start")
                .tab_stop(false)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if this.machine.plant() == Plant::Engine && !this.routine_drives_engine() {
                        this.start_engine();
                    }
                    this.refocus(window, cx);
                    cx.notify();
                })),
            mode == Some(EngineMode::Off) && start_gate.is_ok() && key_start.is_ok() && !scripted,
        );
        let start = theme::tipped_about("engine-start-tip", start, glossary::text("veh.Start"), start_gate.err().filter(|_| has_rom));
        // Stall: the engine stops with the key left where it is.
        let stop = theme::button(
            Button::new("engine-stall")
                .xsmall()
                .label("Stall")
                .tab_stop(false)
                .disabled(mode.is_none_or(|m| m == EngineMode::Off) || !has_rom || scripted)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if this.machine.engine().is_some() {
                        this.engine_ui(EngineSettings { mode: Some(EngineMode::Off), ..EngineSettings::default() });
                    }
                    this.refocus(window, cx);
                    cx.notify();
                })),
            false,
        );
        let stop = theme::tipped("engine-stall-tip", stop, theme::gloss("veh.Stall"));
        // The engine sound: the app's, not the engine's, so a routine leaves it to the user.
        let sound = div().id("engine-sound-cell").flex_none().tooltip(theme::gloss("veh.Sound")).child(
            Switch::new("engine-sound").xsmall().tab_stop(false).label("Sound").checked(self.sound_on()).on_click(cx.listener(|this: &mut EecApp, on: &bool, window, cx| {
                this.set_sound(*on);
                this.refocus(window, cx);
                cx.notify();
            })),
        );
        // The ignition key, at the left; Start is held while the pointer is down on it.
        let key = theme::probe(
            key_switch::rotary(
                self.machine.power().key(),
                self.machine.power().module_on() && has_rom,
                key_switch::ROTARY_HEADER,
                key_switch::POSITIONS.map(|(p, _)| self.key_gate(p)),
                has_rom && self.routine_running(),
                cx.listener(|this, p: &KeyPosition, window, cx| {
                    this.set_key(*p);
                    this.refocus(window, cx);
                    cx.notify();
                }),
                cx.listener(|this, down: &bool, window, cx| {
                    if *down {
                        this.starter_press(Press::Pointer);
                        this.refocus(window, cx);
                        cx.notify();
                    } else if this.starter_let(Let::PointerUp) {
                        cx.notify();
                    }
                }),
            ),
            "@veh-key",
        );
        // The key's transponder, as the immobiliser reads it: a valid key lets the session lay the
        // strategy's PATS route. Disabled with the profile's reason without the PATS capability.
        // Gate: CONSUMERS[pats] "ui key transponder".
        let pats_gate = if has_rom { self.machine.gate(Control::Pats) } else { Ok(()) };
        let route = self.machine.profile().and_then(|p| p.pats.as_ref()).map(|p| p.route);
        let transponder = theme::segmented(
            "transponder",
            key_switch::TRANSPONDERS.iter().map(|(_, l)| theme::Segment::new(*l).about(glossary::text(&key_switch::transponder_key(l, route))).gated(pats_gate)).collect(),
            key_switch::TRANSPONDERS.iter().position(|(t, _)| *t == self.machine.transponder()),
            // Locked while a routine runs, as the key is.
            has_rom && pats_gate.is_ok() && !self.routine_running(),
            key_switch::TRANSPONDER_SEG_W,
            cx.listener(|this: &mut EecApp, ix: &usize, window, cx| {
                if let Some(&(t, _)) = key_switch::TRANSPONDERS.get(*ix).filter(|_| !this.routine_running())
                    && let Err(e) = this.machine.set_transponder(t)
                {
                    this.toast(crate::app::BannerKind::Error, e);
                }
                this.refocus(window, cx);
                cx.notify();
            }),
        );
        let transponder = h_flex()
            .flex_none()
            .gap_1()
            .child(div().id("transponder-label").flex_none().text_color(t.c.muted).child("Transponder").tooltip(theme::gloss("key.Transponder")))
            .child(theme::probe(div().flex_none().child(transponder), "transponder-select"));
        // The ECU's own state bits, driven by the strategy: lamps. Without a dashboard profile
        // they are disabled, with the profile's reason under each one's definition (no state is
        // claimed); so is a lamp whose reading role the profile leaves out (Sequential on ANY1).
        // Gate: CONSUMERS[dashboard] "ui Dashboard" (the ECU column and lamps).
        let dash = self.machine.gate(Control::Dashboard);
        let off = dash.err().filter(|_| has_rom).unwrap_or("");
        let r = self.machine.readings();
        let lamps = h_flex().id("ecu-lamps").flex_none().gap_3().children(ECU_LAMPS.iter().enumerate().map(|(i, &(label, reading, on, role))| {
            let missing = dash.is_ok() && !self.machine.reading_role(reading);
            let about = glossary::with(&format!("ecu.{label}"), if missing { crate::gates::NO_FLAG } else { off });
            match (dash, missing) {
                (Ok(()), false) => theme::indicator(label, r.as_ref().is_some_and(on), role),
                _ => theme::indicator_disabled(label),
            }
            .id(("ecu-lamp", i))
            .tooltip(theme::tip(about))
        }));
        // The DUCE's limp-home mode (EEC-V V4e): the chip's own state, not the strategy's RAM,
        // so it needs no dashboard profile; disabled with the reason without the HLOS capability.
        // Gate: CONSUMERS[hlos] "ui HLOS lamp".
        let hlos = match self.machine.gate(Control::Hlos) {
            Ok(()) => theme::indicator("HLOS", self.machine.hlos().is_some_and(|(on, _)| on), theme::Role::Error).id("ecu-hlos").tooltip(theme::gloss("ecu.HLOS")),
            Err(why) => theme::indicator_disabled("HLOS").id("ecu-hlos").tooltip(theme::tip(glossary::with("ecu.HLOS", if has_rom { why } else { "" }))),
        };
        let lamps = lamps.child(hlos);
        h_flex()
            .h(px(HEADER_H))
            .flex_none()
            .w_full()
            .gap_2()
            .px_2()
            .border_b_1()
            .border_color(t.c.border)
            .child(key)
            .child(transponder)
            .child(div().w_2())
            .child(div().id("vehicle-label").w(px(theme::SLIDER_LABEL_W)).flex_none().text_color(t.c.muted).child("Vehicle").tooltip(theme::gloss("veh.Vehicle")))
            .child(theme::probe(div().flex_none().child(select), "vehicle-select"))
            .child(div().w_2())
            .child(start)
            .child(stop)
            .child(div().id("engine-mode").w(px(theme::mono_w(MODE_CHARS, t.t_ui))).flex_none().font_family(t.mono).whitespace_nowrap().child(mode_text).tooltip(theme::gloss("veh.mode")))
            .child(theme::probe(sound, "engine-sound"))
            .child(div().flex_1())
            .child(lamps)
    }

    /// Manual: the PIP generator's rate (the one RPM control of this vehicle).
    fn render_pip(&self, _cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let pip = controls::pip(&self.machine);
        let row = match pip.kind {
            Kind::Meter { value, frac } => theme::slider_row(
                "PIP",
                theme::meter("pip-driven", frac, pip.by.unwrap_or(Driver::Engine), glossary::text("veh.PIP")).into_any_element(),
                format!("{value:.0} rpm"),
                false,
                glossary::text("veh.PIP"),
                glossary::text("veh.PIP"),
            ),
            Kind::Slider { value, enabled } => {
                theme::slider_row("PIP", Slider::new(&self.rpm_slider).disabled(!enabled).into_any_element(), format!("{value:.0} rpm"), !enabled, glossary::text("veh.PIP"), glossary::text("veh.PIP"))
            }
            _ => div(),
        };
        h_flex()
            .w(px(CONTROLS_W + FAULTS_W + 12.0))
            .flex_none()
            .items_start()
            .child(theme::probe(div().w(px(CONTROLS_W)).flex_none().child(row.text_size(px(t.t_note))), "pip-row"))
    }

    /// Cranks the engine with the key: Start until it runs ([`EecApp::crank`]), running the
    /// emulator if it was paused.
    pub(crate) fn start_engine(&mut self) {
        self.crank();
    }

    /// Whether a running routine drives the engine (its controls are then the routine's).
    pub(crate) fn routine_drives_engine(&self) -> bool {
        self.routine.as_ref().is_some_and(|r| r.is_running() && r.routine.needs_engine())
    }

    /// The engine's controls as [`controls::engine`] draws them: sliders, switches and choices the
    /// user owns; while a routine drives the engine, a read-only meter, lamp or value for each.
    /// The sliders and choices take one column, the fault switches a second.
    fn render_engine_controls(&self, e: &EngineSim, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = theme::muted();
        let sl = &self.engine_sliders;
        let scripted = self.routine_drives_engine();
        let slider_entity = |s: EngineSlider| match s {
            EngineSlider::Throttle => &sl.throttle,
            EngineSlider::Brake => &sl.brake,
            EngineSlider::Rpm => &sl.rpm,
            EngineSlider::Rollers => &sl.mph,
            EngineSlider::Ambient => &sl.ambient,
        };
        let row = |s: EngineSlider, label: &'static str, fmt: &dyn Fn(f64) -> String| {
            let c = controls::engine_slider(e, s, scripted);
            let about = glossary::text(&format!("veh.{label}"));
            match c.kind {
                Kind::Meter { value, frac } => {
                    theme::slider_row(label, theme::meter(SharedString::from(format!("driven-{}", s.id())), frac, Driver::Routine, about).into_any_element(), fmt(value), false, about, about)
                }
                Kind::Slider { value, enabled } => theme::slider_row(label, Slider::new(slider_entity(s)).disabled(!enabled).into_any_element(), fmt(value), !enabled, about, about),
                _ => div(),
            }
        };
        // A switch the user owns, or (while a routine runs) a lamp of its state, in a fixed cell
        // `w` wide, so the switches and the lamps that stand in for them take the same rows.
        let switch = |id: String, label: String, on: bool, w: f32| -> AnyElement {
            let about = glossary::text(&switch_key(&label));
            let cell = div().id(SharedString::from(format!("{id}-cell"))).w(px(w)).h(px(t.row_ctrl)).flex_none().flex().items_center().overflow_hidden();
            match controls::engine_switch(id.clone(), on, scripted).kind {
                Kind::Switch { on, .. } => cell.tooltip(theme::tip(about)).child(
                    Switch::new(SharedString::from(id.clone()))
                    .xsmall()
                    .tab_stop(false)
                    .label(label)
                    .checked(on)
                    .on_click(cx.listener(move |this: &mut EecApp, on: &bool, window, cx| {
                        let on = *on;
                        let free = !this.routine_drives_engine();
                        if id == HLOS_SWITCH {
                            if free && let Err(e) = this.machine.stop_hlos_writes(on) {
                                this.toast(crate::app::BannerKind::Error, e);
                            }
                            this.refocus(window, cx);
                            cx.notify();
                            return;
                        }
                        let s = match (this.machine.engine(), this.machine.cpu()) {
                            (Some(e), Some(cpu)) if free => Some(switch_settings(e, cpu, &id, on)),
                            _ => None,
                        };
                        if let Some(s) = s {
                            this.engine_ui(s);
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
                )
                .into_any_element(),
                // The lamp carries its own tooltip (the definition and the routine).
                _ => cell.child(theme::driven_lamp(SharedString::from(id), label, on, Driver::Routine, about)).into_any_element(),
            }
        };
        // Dyno, Rollers hold, Gearbox unplugged and Signature PIP sit with the controls; the
        // fault switches have a column.
        let (mut main_switches, mut faults) = (Vec::new(), Vec::new());
        for (id, label, on) in controls::engine_switches(e) {
            if id == "hold-rpm" || id == "hold-speed" || id == "gearbox-unplugged" || id == "sig-pip" {
                main_switches.push(switch(id, label, on, SWITCH_CELL_W));
            } else {
                faults.push(switch(id, label, on, FAULTS_W));
            }
        }
        // The DUCE's fault (EEC-V V4e, D15): the module's, not the engine's, so it is shown only
        // where the strategy declares HLOS.
        // Gate: CONSUMERS[hlos] "ui HLOS writes stopped".
        if self.machine.gate(Control::Hlos).is_ok() {
            faults.push(switch(HLOS_SWITCH.into(), "HLOS writes stopped".into(), self.machine.hlos().is_some_and(|(_, stopped)| stopped), FAULTS_W));
        }
        // A choice the user owns: segments of `w` px; while a routine runs, its value.
        // `prefix.LABEL` is each option's definition, `about` the choice's.
        let choice = |id: &'static str, prefix: &'static str, about: &'static str, labels: Vec<String>, c: controls::Ctl, w: f32, set: fn(&EngineSim, usize) -> EngineSettings, cx: &mut Context<EecApp>| -> AnyElement {
            let n = labels.len();
            match c.kind {
                Kind::Choice { index, enabled } => theme::segmented(
                    id,
                    labels.into_iter().map(|l| {
                        let def = glossary::def(&format!("{prefix}.{l}")).unwrap_or(about);
                        theme::Segment::new(l).about(def)
                    }).collect(),
                    index,
                    enabled,
                    w,
                    cx.listener(move |this: &mut EecApp, ix: &usize, window, cx| {
                        let free = !this.routine_drives_engine();
                        if let Some(s) = this.machine.engine().filter(|_| free).map(|e| set(e, *ix)) {
                            this.engine_ui(s);
                        }
                        this.refocus(window, cx);
                        cx.notify();
                    }),
                )
                .into_any_element(),
                Kind::Value { text } => theme::driven_value(SharedString::from(format!("driven-{id}")), text, w * n as f32, Driver::Routine, about).into_any_element(),
                _ => div().into_any_element(),
            }
        };
        let all = controls::engine(e, scripted);
        let find = |id: &str| all.iter().find(|c| c.id == id).cloned().unwrap_or_else(|| controls::engine_choice(id.to_string(), None, String::new(), false, scripted));
        let gear = choice("gear", "gear", glossary::text("veh.Gear"), controls::gear_labels(e), find("gear"), if e.gearbox.is_some() { 28.0 } else { 22.0 }, controls::gear_choice_settings, cx);
        let ignition = choice(
            "ignition",
            "ign",
            glossary::text("veh.Ignition"),
            IgnitionChoice::ALL.iter().map(|&c| controls::ignition_label(c)).collect(),
            find("ignition"),
            52.0,
            |_, i| EngineSettings { ignition: Some(IgnitionChoice::ALL[i]), ..EngineSettings::default() },
            cx,
        );
        let warmup = choice("warmup", "warmup", glossary::text("veh.Warm-up"), controls::WARMUP_RATES.iter().map(|r| format!("{r}x")).collect(), find("warmup"), 40.0, |_, i| EngineSettings { warmup_rate: Some(controls::WARMUP_RATES[i]), ..EngineSettings::default() }, cx);
        let labelled = |label: &'static str, control: AnyElement| {
            h_flex()
                .gap_2()
                .h(px(t.row_ctrl))
                .child(div().id(SharedString::from(format!("label-{label}"))).w(px(theme::SLIDER_LABEL_W)).flex_none().text_color(muted).child(label).tooltip(theme::tip(glossary::text(&format!("veh.{label}")))))
                .child(control)
        };

        let column = v_flex()
            .gap_1()
            .flex_none()
            .w(px(CONTROLS_W))
            .child(row(EngineSlider::Throttle, "Throttle", &|v| format!("{v:.0} %")))
            .child(labelled("Gear", gear).child(match &e.gearbox {
                // An automatic: the converter clutch in place of the driver's.
                Some(gb) => div().id("clutch").font_family(t.mono).text_color(muted).whitespace_nowrap().child(format!("Lock-up {:.0} %", gb.lock * 100.0)).tooltip(theme::gloss("veh.Lock-up")),
                None => div().id("clutch").font_family(t.mono).text_color(muted).whitespace_nowrap().child(format!("Clutch {:.0} %", e.state.clutch * 100.0)).tooltip(theme::gloss("veh.Clutch")),
            }))
            .child(row(EngineSlider::Brake, "Brake", &|v| format!("{v:.0} %")))
            .children(switch_rows(main_switches))
            .child(theme::probe(row(EngineSlider::Rpm, "RPM", &|v| format!("{v:.0}")), "rpm-row"))
            .child(row(EngineSlider::Rollers, "Rollers", &|v| shown(units::speed_mph(), v, 0)))
            .child(row(EngineSlider::Ambient, "Ambient", &|v| shown(units::temp_c(), v, 0)))
            .child(
                labelled("Warm-up", warmup)
                    .child(theme::tipped("engine-cold-tip", theme::button(Button::new("engine-cold").xsmall().label("Cold").tab_stop(false).disabled(scripted).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            if let Some(a) = this.machine.engine().map(|e| e.ctl.ambient_c) {
                                this.engine_ui(EngineSettings { temperature: Some(a), ..EngineSettings::default() });
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        },
                    )), false), theme::gloss("veh.Cold")))
                    .child(theme::probe(theme::tipped("engine-hot-tip", theme::button(Button::new("engine-hot").xsmall().label("Hot").tab_stop(false).disabled(scripted).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            if let Some(e) = this.machine.engine() {
                                this.engine_ui(hot_settings(e));
                            }
                            this.refocus(window, cx);
                            cx.notify();
                        },
                    )), false), theme::tip(glossary::with("veh.Hot", &format!("Coolant {}", shown(units::temp_c(), 90.0, 0))))), "@engine-hot")),
            )
            .child(labelled("Ignition", ignition));
        h_flex()
            .flex_none()
            .items_start()
            .gap_3()
            .child(theme::probe(column, "engine-controls"))
            .child(theme::probe(v_flex().gap_1().w(px(FAULTS_W)).flex_none().children(faults), "engine-switches"))
    }
}

/// One ECU state lamp: its label, its reading role (§4.13), the reading that lights it, and its
/// role.
pub type EcuLamp = (&'static str, &'static str, fn(&DashboardReadings) -> bool, theme::Role);

/// The ECU's state lamps in the Vehicle header.
pub const ECU_LAMPS: [EcuLamp; 5] = [
    ("Cranking", "cranking", |r| r.cranking, theme::Role::Warn),
    ("Underspeed", "underspeed", |r| r.underspeed, theme::Role::Warn),
    ("Synced", "synced", |r| r.synced, theme::Role::Ok),
    ("Sequential", "fuel_in_sync", |r| r.fuel_in_sync, theme::Role::Ok),
    ("Closed loop", "closed_loop", |r| r.closed_loop, theme::Role::Ok),
];

/// The id of the "HLOS writes stopped" switch (the module's fault, beside the engine's).
pub const HLOS_SWITCH: &str = "hlos-writes";

/// The switches beside the controls, two to a row (each is half the column wide).
fn switch_rows(switches: Vec<AnyElement>) -> Vec<gpui::Div> {
    let mut rows = Vec::new();
    let mut it = switches.into_iter().peekable();
    while it.peek().is_some() {
        rows.push(h_flex().w_full().children(it.by_ref().take(2)));
    }
    rows
}

/// The glossary key of the engine switch labelled `label` (one entry for every coil).
pub fn switch_key(label: &str) -> String {
    if label.starts_with("Coil ") && label.ends_with(" open") { "switch.Coil open".into() } else { format!("switch.{label}") }
}

/// The engine command that flipping the engine switch `id` sends. A coil switch sends the whole
/// open-coil mask with its bit changed, limited to the coils of the ignition the engine command
/// checks against (`ignition_kind_on` with the calibration in `cpu` now, as the command does):
/// bits left set by a module with more coils are dropped, since the command would refuse them.
fn switch_settings(e: &EngineSim, cpu: &Cpu, id: &str, on: bool) -> EngineSettings {
    let mut s = EngineSettings::default();
    match id {
        "hold-rpm" => s.hold = Some(on),
        "hold-speed" => s.hold_speed = Some(on),
        "sig-pip" => s.signature_pip = Some(on),
        "spark-out-open" => s.spark_out_open = Some(on),
        "wastegate-shut" => s.wastegate_shut = Some(on),
        "map-open" => s.map_open = Some(on),
        "gearbox-unplugged" => s.gearbox_unplugged = Some(on),
        "runner-solenoid-open" => s.runner_solenoid_held_open = Some(on),
        "runner-hose-off" => s.runner_vacuum_hose_off = Some(on),
        "cam-open" => s.cam_open = Some(on),
        "ac" => s.ac = Some(on),
        "steer" => s.steer = Some(on),
        "od-cancel" => s.od_cancel = Some(on),
        _ => {
            if let Some(c) = id.strip_prefix("coil-open-").and_then(|c| c.parse::<u8>().ok()) {
                let coils = e.ignition_kind_on(e.ctl.ignition, cpu).coils();
                let mask = e.ctl.faults.coil_open & ((1u16 << coils) - 1) as u8;
                s.coil_open = Some(if on { mask | 1 << c } else { mask & !(1 << c) });
            }
        }
    }
    s
}

/// The Hot button: a hot restart, coolant at 90 °C and intake air 15 °C above ambient.
pub(crate) fn hot_settings(e: &EngineSim) -> EngineSettings {
    EngineSettings { coolant: Some(90.0), intake_air: Some(e.ctl.ambient_c + 15.0), ..EngineSettings::default() }
}

/// The ignition in use: "TFI", "EDIS-8".
fn ignition_kind(e: &EngineSim) -> String {
    e.ignition.kind().name().to_uppercase()
}

/// The module's spark output as the ignition reads it: a SAW width for an EDIS (`-` before the
/// first read and after the crank stops), SPOUT for a TFI.
fn spark_output(st: &eec_emu::ignition::IgnitionStatus) -> String {
    let decoded = st.decoded_adv.map_or(NO_VALUE.into(), |a| format!("{}°", fixed(a, 2)));
    match (st.kind, st.saw_us) {
        (IgnitionKind::Edis(_), Some(w)) => format!("SAW {w:.1} µs = {decoded}"),
        (IgnitionKind::Edis(_), None) => format!("SAW {NO_VALUE} = {decoded}"),
        (IgnitionKind::Tfi, _) => format!("SPOUT = {decoded}"),
    }
}

fn ignition_state(st: &eec_emu::ignition::IgnitionStatus) -> String {
    let mut v = Vec::new();
    if !st.synced {
        v.push("No sync".to_string());
    }
    if st.los {
        v.push(format!("LOS ({} fired)", st.los_fires));
    }
    if st.bad_reads > 0 {
        v.push(format!("{} bad reads", st.bad_reads));
    }
    if st.msd {
        v.push("Multi-spark".into());
    }
    if st.misses > 0 {
        v.push(format!("{} misfired", st.misses));
    }
    if v.is_empty() { NO_VALUE.to_string() } else { v.join(", ") }
}

/// How far an ECU value may sit from the engine's before it is drawn in WARN.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tolerance {
    /// In the row's unit.
    Abs(f64),
    /// As a fraction of the engine's value.
    Rel(f64),
}

/// Whether the ECU's value `ecu` disagrees with the engine's `engine` beyond `tol`.
pub fn disagrees(engine: f64, ecu: f64, tol: Tolerance) -> bool {
    let d = (ecu - engine).abs();
    match tol {
        Tolerance::Abs(t) => d > t + 1e-9,
        Tolerance::Rel(t) => d > t * engine.abs() + 1e-9,
    }
}

/// One readout row: the engine's value and the ECU's (`NO_VALUE` where there is none), and
/// whether the ECU's disagrees with the engine's. `off` is why the row is drawn disabled (the
/// engine lacks the part), shown under its definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Readout {
    pub label: &'static str,
    pub engine: String,
    pub ecu: String,
    pub warn: bool,
    pub off: Option<&'static str>,
}

/// Why the Boost group is disabled (boost plan D12).
pub const NATURALLY_ASPIRATED: &str = "Naturally aspirated: this engine has no supercharger or turbo";
pub const NO_SOLENOID: &str = "No boost solenoid for this strategy";
pub const NO_BLOWER: &str = "This engine has a turbo, not a supercharger";
pub const NO_TURBO: &str = "This engine has a supercharger, not a turbo";
/// The readouts of inputs a strategy's engine profile may lack (EEC-V V4g).
pub const NO_DOWNSTREAM: &str = "No downstream oxygen sensors in this strategy's profile";
pub const NO_EGR_FEEDBACK: &str = "No EGR position input in this strategy's profile";
pub const NO_GEARS: &str = "No vehicle for this strategy: neutral only";
pub const NO_AUTOMATIC: &str = "This vehicle has no automatic gearbox";
/// Why the ratio-learning rows are disabled: the ledger's `[readings]` declares none.
pub const NO_RATIO_LEARNING: &str = "No gear ratio learning in this strategy's profile";

/// What the module has learned of an automatic's ratios, ECU column rows: the forward gears
/// with a learned ratio, and the factor adopted from them with "kept" while the strategy keeps
/// it. Disabled, with the reason, on a vehicle with no automatic or a ledger that declares no
/// ratio learning; `NO_VALUE` with the module unpowered.
pub fn learning_rows(e: Option<&EngineSim>, declared: bool, l: Option<&LearnedRatios>) -> Vec<Readout> {
    let off = if e.is_some_and(|e| e.gearbox.is_none()) { Some(NO_AUTOMATIC) } else { (!declared).then_some(NO_RATIO_LEARNING) };
    let gears = l.filter(|_| off.is_none()).map_or_else(|| NO_VALUE.to_string(), |l| {
        let got: Vec<String> = l.gears.iter().enumerate().filter(|(_, g)| g.is_some()).map(|(i, _)| (i + 1).to_string()).collect();
        match got.len() {
            0 => "None".to_string(),
            n if n == l.gears.len() => "All".to_string(),
            _ => got.join(", "),
        }
    });
    let factor = l.filter(|_| off.is_none()).and_then(|l| l.factor.map(|f| format!("{f:.3}{}", if l.kept == Some(true) { " kept" } else { "" })));
    let row = |label: &'static str, ecu: String| Readout { label, engine: NO_VALUE.to_string(), ecu, warn: false, off };
    vec![row("Ratios learned", gears), row("Ratio factor", factor.unwrap_or_else(|| NO_VALUE.to_string()))]
}

/// The gear readout: a manual's gear (N for neutral), or an automatic's range with its lever
/// position (`3 (OD)`, `P`).
fn gear_shown(e: &EngineSim) -> String {
    match &e.gearbox {
        Some(gb) => {
            let r = controls::gear_now(e);
            if r == gb.lever_name() { r } else { format!("{r} ({})", gb.lever_name()) }
        }
        None => controls::gear_now(e),
    }
}

/// The readouts in two groups side by side: the rows the ECU also reads (Engine and ECU
/// columns), then the engine's own (Engine column). With no engine (Manual, Bench) the engine's
/// values are `NO_VALUE`; with no dashboard profile, the ECU's.
pub fn readouts(e: Option<&EngineSim>, r: Option<&DashboardReadings>) -> (Vec<Readout>, Vec<Readout>) {
    let none = || NO_VALUE.to_string();
    let eng = |v: &dyn Fn(&EngineSim) -> String| e.map_or_else(none, v);
    let ecu = |v: &dyn Fn(&DashboardReadings) -> String| r.map_or_else(none, v);
    // Both values, compared with `tol` where both exist.
    let cmp = |ev: Option<f64>, rv: Option<f64>, tol: Tolerance| match (ev, rv) {
        (Some(a), Some(b)) => disagrees(a, b, tol),
        _ => false,
    };
    let row = |label: &'static str, engine: String, ecu: String, warn: bool| Readout { label, engine, ecu, warn, off: None };
    let lam = |l: f64| if l > 0.0 { format!("{l:.3}") } else { none() };
    let lam_mean = e.and_then(|e| {
        let v: Vec<f64> = e.state.lambda.iter().copied().filter(|l| *l > 0.0).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    });
    let maf_counts = e.map(|e| e.state.airflow_kgh / e.cfg.maf_kgh_per_unit);
    let first = vec![
        row("RPM", eng(&|e| format!("{:.0}", e.state.rpm)), ecu(&|r| format!("{:.0}", r.rpm)), cmp(e.map(|e| e.state.rpm), r.map(|r| r.rpm), Tolerance::Abs(50.0))),
        row("Speed", eng(&|e| shown(units::speed_mph(), e.state.mph, 1)), none(), false),
        row("ECT", eng(&|e| shown(units::temp_c(), e.state.ect_c, 1)), ecu(&|r| shown(units::temp_f(), r.ect_f, 0)), cmp(e.map(|e| f(e.state.ect_c)), r.map(|r| r.ect_f), Tolerance::Abs(3.0))),
        row("ACT", eng(&|e| shown(units::temp_c(), e.state.act_c, 1)), ecu(&|r| shown(units::temp_f(), r.act_f, 0)), false),
        row(
            "MAF",
            eng(&|e| format!("{} ({:.0})", shown(units::mass_kgh(), e.state.airflow_kgh, 1), e.state.airflow_kgh / e.cfg.maf_kgh_per_unit)),
            ecu(&|r| format!("{}", r.maf)),
            cmp(maf_counts, r.map(|r| r.maf as f64), Tolerance::Rel(0.05)),
        ),
        // The module's own MAP where its profile reads one (F3: ANTI's boost loop), within 3 kPa.
        row(
            "MAP",
            eng(&|e| shown(units::pressure_kpa(), e.state.map_ratio * e.cfg.baro_kpa, 1)),
            r.and_then(|r| r.map_inhg).map_or_else(none, |m| shown(units::pressure_inhg(), m, 1)),
            cmp(e.map(|e| e.state.map_ratio * e.cfg.baro_kpa), r.and_then(|r| r.map_inhg).map(|m| m * units::KPA_PER_INHG), Tolerance::Abs(3.0)),
        ),
        row(
            "λ 1/2",
            eng(&|e| e.state.lambda.iter().map(|&l| lam(l)).collect::<Vec<_>>().join(" / ")),
            ecu(&|r| format!("{:.3} target", r.lambse1)),
            cmp(lam_mean, r.map(|r| r.lambse1), Tolerance::Abs(0.03)),
        ),
        row(
            "Spark",
            e.and_then(|e| e.out.spark_adv).map_or_else(none, |a| format!("{}°", fixed(a, 1))),
            ecu(&|r| format!("{}°", fixed(r.spark_adv, 1))),
            cmp(e.and_then(|e| e.out.spark_adv), r.map(|r| r.spark_adv), Tolerance::Abs(2.0)),
        ),
        row("Injector PW", eng(&|e| format!("{:.2} ms", e.out.inj_pw_ms.first().copied().unwrap_or(0.0))), ecu(&|r| format!("{:.2} ms", r.pw_ms)), false),
        row("Battery", eng(&|e| format!("{:.2} V", e.state.vbat)), ecu(&|r| format!("{:.2} V", r.vbat)), false),
        row("Baro", eng(&|e| shown(units::pressure_kpa(), e.cfg.baro_kpa, 1)), ecu(&|r| shown(units::pressure_inhg(), r.bp_inhg, 1)), false),
    ];
    let own = |label: &'static str, v: &dyn Fn(&EngineSim) -> String| row(label, eng(v), none(), false);
    // The charging parts (boost plan D12): disabled, with the reason, on an engine without them.
    let charged = e.is_some_and(|e| e.out.boost.is_some());
    let part = |label: &'static str, v: &dyn Fn(&EngineSim) -> String, off: Option<&'static str>| Readout { off: e.and(off), ..own(label, v) };
    let natural = (!charged).then_some(NATURALLY_ASPIRATED);
    let solenoid = natural.or(e.filter(|e| e.out.boost_duty.is_none()).map(|_| NO_SOLENOID));
    let kind = |k: BoostKind| e.and_then(|e| e.out.boost).is_some_and(|b| b.kind == k);
    let blower = natural.or((!kind(BoostKind::Roots)).then_some(NO_BLOWER));
    let turbo = natural.or((!kind(BoostKind::Turbo)).then_some(NO_TURBO));
    let second = vec![
        own("Torque", &|e| shown(units::torque_nm(), e.state.torque_nm, 0)),
        own("Fuel", &|e| shown(units::mass_gps(), e.state.fuel_gps, 2)),
        own("Injector duty", &|e| format!("{:.0} %", e.out.inj_duty * 100.0)),
        own("EGO", &|e| format!("{} V", e.state.ego_v.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" / "))),
        // The downstream sensors, the EGR position and the gear (V4g): disabled, with the reason,
        // where the profile or the vehicle lacks them.
        // Gate: CONSUMERS[engine] "ui Vehicle readouts".
        part("λ 3/4", &|e| e.state.lambda_post.iter().map(|&l| if l > 0.0 { format!("{l:.3}") } else { NO_VALUE.to_string() }).collect::<Vec<_>>().join(" / "), e.filter(|e| e.cfg.ledger.engine().ad.ego3.is_none() && e.cfg.ledger.engine().ad.ego4.is_none()).map(|_| NO_DOWNSTREAM)),
        part("EGO 3/4", &|e| format!("{} V", e.state.ego_post_v.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" / ")), e.filter(|e| e.cfg.ledger.engine().ad.ego3.is_none() && e.cfg.ledger.engine().ad.ego4.is_none()).map(|_| NO_DOWNSTREAM)),
        part("EGR position", &|e| format!("{}", e.evp_counts()), e.filter(|e| e.cfg.ledger.engine().ad.evp.is_none()).map(|_| NO_EGR_FEEDBACK)),
        part("Gear", &gear_shown, e.filter(|e| e.cfg.gear_count() == 0 && e.gearbox.is_none()).map(|_| NO_GEARS)),
        part("Turbine speed", &|e| e.gearbox.as_ref().map_or_else(|| NO_VALUE.to_string(), |g| format!("{:.0} rpm", g.turbine_rpm)), e.filter(|e| e.gearbox.is_none()).map(|_| NO_AUTOMATIC)),
        part("Lock-up", &|e| e.gearbox.as_ref().map_or_else(|| NO_VALUE.to_string(), |g| format!("{:.0} %", g.lock * 100.0)), e.filter(|e| e.gearbox.is_none()).map(|_| NO_AUTOMATIC)),
        own("ISC duty", &|e| format!("{:.0} %", e.out.isc_duty * 100.0)),
        own("EGR duty", &|e| format!("{:.0} %", e.out.evr_duty * 100.0)),
        own("Thermostat", &|e| format!("{:.0} % open", e.state.thermostat * 100.0)),
        part("Boost", &|e| boost(e, &|b| shown(units::pressure_kpa(), b.boost_kpa, 1)), natural),
        part("Blower speed", &|e| part_of(e, BoostKind::Roots, &|b| format!("{:.0} rpm", b.blower_rpm)), blower),
        part("Bypass", &|e| part_of(e, BoostKind::Roots, &|b| format!("{:.0} % open", b.bypass * 100.0)), blower),
        part("Turbo speed", &|e| part_of(e, BoostKind::Turbo, &|b| format!("{:.0} krpm", b.turbo_rpm / 1000.0)), turbo),
        part("Wastegate", &|e| part_of(e, BoostKind::Turbo, &|b| format!("{:.0} % open", b.wastegate * 100.0)), turbo),
        part("Charge temp", &|e| boost(e, &|b| shown(units::temp_c(), b.charge_c, 1)), natural),
        part("Boost solenoid", &|e| e.out.boost_duty.map_or_else(|| NO_VALUE.to_string(), |d| format!("{:.0} %", d * 100.0)), solenoid),
        own("Ignition", &ignition_kind),
        own("Spark output", &|e| spark_output(&e.ignition_status())),
        own("Ignition state", &|e| ignition_state(&e.ignition_status())),
        own("Pulse widths", &|e| e.out.inj_pw_ms.iter().map(|w| format!("{w:.1}")).collect::<Vec<_>>().join(" ")),
        own("Coil firings", &|e| e.ignition_status().coil_fires.iter().enumerate().map(|(i, n)| format!("{}:{n}", (b'A' + i as u8) as char)).collect::<Vec<_>>().join(" ")),
    ];
    (first, second)
}

/// A charged engine's breathing value, or a dash on one without the part.
fn boost(e: &EngineSim, v: &dyn Fn(&eec_emu::engine::BoostOut) -> String) -> String {
    e.out.boost.as_ref().map_or_else(|| NO_VALUE.to_string(), v)
}

/// A value of one kind of charger's part (a blower's or a turbo's), or a dash on another engine.
fn part_of(e: &EngineSim, kind: BoostKind, v: &dyn Fn(&eec_emu::engine::BoostOut) -> String) -> String {
    e.out.boost.as_ref().filter(|b| b.kind == kind).map_or_else(|| NO_VALUE.to_string(), v)
}

/// The readouts: the first group with Engine and ECU columns (an ECU value that disagrees with
/// the engine's in WARN), the second with the engine's own values.
fn render_readouts(e: Option<&EngineSim>, r: Option<&DashboardReadings>, learned: Vec<Readout>) -> Div {
    let c = theme::tok().c;
    let (mut first, second) = readouts(e, r);
    first.extend(learned);
    let none = |v: &str| v == NO_VALUE;
    let engine_head = if e.is_some() { "Engine" } else { NO_VALUE };
    let (l1, e1, r1) = READOUT_1;
    let (l2, e2) = READOUT_2;
    let group1 = v_flex()
        .flex_none()
        .child(
            table::row()
                .child(table::header_cell("", l1, false))
                .child(table::header_cell(engine_head, e1, true).id("readout-engine-1").tooltip(theme::gloss("veh.Engine")))
                .child(table::header_cell("ECU", r1, true).id("readout-ecu").tooltip(theme::gloss("veh.ECU"))),
        )
        .children(first.into_iter().map(|row| {
            let about = glossary::with(&format!("readout.{}", row.label), row.off.unwrap_or(""));
            let label = table::label_cell(row.label, l1).id(SharedString::from(format!("readout-{}", row.label))).when(row.off.is_some(), |d| d.text_color(c.muted)).tooltip(theme::tip(about));
            // The tooltip shots rest on the ECT row.
            table::row()
                .child(if row.label == "ECT" { theme::probe(label, "@readout-ect") } else { label })
                .child(table::num_cell(row.engine.clone(), e1).when(none(&row.engine), |d| d.text_color(c.muted)))
                .child(table::num_cell(row.ecu.clone(), r1).map(|d| if none(&row.ecu) || row.off.is_some() { d.text_color(c.muted) } else if row.warn { d.text_color(c.warn) } else { d }))
        }));
    let group2 = v_flex()
        .flex_none()
        .child(table::row().child(table::header_cell("", l2, false)).child(table::header_cell(engine_head, e2, true).id("readout-engine-2").tooltip(theme::gloss("veh.Engine"))))
        .children(second.into_iter().map(|row| {
            let about = glossary::with(&format!("readout.{}", row.label), row.off.unwrap_or(""));
            let label = table::label_cell(row.label, l2).id(SharedString::from(format!("readout-{}", row.label))).when(row.off.is_some(), |d| d.text_color(c.muted)).tooltip(theme::tip(about));
            // The boost shots rest on the Boost row.
            table::row()
                .child(if row.label == "Boost" { theme::probe(label, "@readout-boost") } else { label })
                .child(table::num_cell(row.engine.clone(), e2).when(none(&row.engine) || row.off.is_some(), |d| d.text_color(c.muted)))
        }));
    h_flex().flex_none().items_start().gap_3().child(group1).child(group2)
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{Tolerance, disagrees, hot_settings, ignition_state, readouts, spark_output, switch_settings};
    use crate::machine::{Machine, Origin, Plant, Rom};
    use crate::theme::NO_VALUE;
    use eec_emu::engine::DashboardReadings;
    use eec_emu::ignition::{EdisModel, EdisParams, EdisVariant, Ignition, IgnitionKind, TfiParams};
    use std::path::PathBuf;

    /// An EDIS reads "SAW" whether or not it has read one yet (at key-on, while cranking before
    /// the first read, after a stall); a TFI reads "SPOUT".
    #[test]
    fn spark_output_names_the_edis_saw_before_the_first_read() {
        let fresh = Ignition::Edis(Box::new(EdisModel::new(EdisParams::new(EdisVariant::Edis8)))).status(eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
        assert_eq!(fresh.saw_us, None);
        assert_eq!(spark_output(&fresh), "SAW -- = --");
        let mut read = fresh.clone();
        (read.saw_us, read.decoded_adv) = (Some(1100.0), Some(17.03));
        assert_eq!(spark_output(&read), "SAW 1100.0 µs = 17.03°");
        let mut tfi = Ignition::new(IgnitionKind::Tfi, TfiParams::default()).status(eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
        assert_eq!(spark_output(&tfi), "SPOUT = --");
        // Never a negative zero.
        tfi.decoded_adv = Some(-0.001);
        assert_eq!(spark_output(&tfi), "SPOUT = 0.00°");
    }

    /// The ignition rows show the kind alone and the state in sentence case; a torque that
    /// rounds to zero is never "-0".
    #[test]
    fn engine_rows_show_values_only() {
        let mut m = a9l_engine();
        m.engine_mut().expect("the engine").state.torque_nm = -0.3;
        let e = m.engine().expect("the engine");
        let (_, own) = readouts(Some(e), None);
        let get = |label: &str| own.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("{label}")).engine.clone();
        assert_eq!(get("Torque"), format!("0 {}", crate::units::torque_nm().unit));
        assert_eq!(get("Ignition"), "TFI");
        let mut st = Ignition::Edis(Box::new(EdisModel::new(EdisParams::new(EdisVariant::Edis8)))).status(eec_emu::periph::DEFAULT_STATES_PER_SECOND as f64);
        (st.synced, st.los, st.msd, st.misses) = (false, false, true, 2);
        assert_eq!(ignition_state(&st), "No sync, Multi-spark, 2 misfired");
    }

    /// The Vehicle tab's switches and the Hot button go through the engine command: a coil
    /// switch on a TFI drops a bit an EDIS-8 left set (the command would refuse it), and Hot
    /// sets coolant and intake air apart.
    #[test]
    fn switches_and_hot_send_engine_commands() {
        let mut m = a9l_engine();
        m.engine_mut().expect("the engine").ctl.faults.coil_open = 0x80; // coil H, from an EDIS-8
        let (e, cpu) = (m.engine().expect("the engine"), m.cpu().unwrap());
        let s = switch_settings(e, cpu, "coil-open-0", true);
        assert_eq!(s.coil_open, Some(1));
        m.engine_command(s, Origin::Ui).expect("accepted on a TFI");
        let s = switch_settings(m.engine().unwrap(), m.cpu().unwrap(), "sig-pip", false);
        m.engine_command(s, Origin::Ui).unwrap();
        let s = switch_settings(m.engine().unwrap(), m.cpu().unwrap(), "hold-rpm", true);
        m.engine_command(s, Origin::Ui).unwrap();
        let s = hot_settings(m.engine().unwrap());
        m.engine_command(s, Origin::Ui).unwrap();
        let e = m.engine().unwrap();
        assert_eq!((e.ctl.faults.coil_open, e.ctl.signature_pip, e.ctl.hold_rpm), (1, false, true));
        assert_eq!((e.state.ect_c, e.state.act_c), (90.0, e.ctl.ambient_c + 15.0));
        assert_eq!(m.log.len(), 4);
    }

    /// L4: an ECU value disagrees once it is beyond its row's tolerance, not at it.
    #[test]
    fn disagreement_starts_beyond_the_tolerance() {
        assert!(!disagrees(1000.0, 1050.0, Tolerance::Abs(50.0)));
        assert!(disagrees(1000.0, 1051.0, Tolerance::Abs(50.0)));
        assert!(disagrees(1000.0, 949.0, Tolerance::Abs(50.0)), "either side");
        assert!(!disagrees(0.95, 0.98, Tolerance::Abs(0.03)));
        assert!(disagrees(0.95, 0.99, Tolerance::Abs(0.03)));
        assert!(!disagrees(200.0, 210.0, Tolerance::Rel(0.05)));
        assert!(disagrees(200.0, 211.0, Tolerance::Rel(0.05)));
    }

    fn a9l_engine() -> Machine {
        let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/GUFB/roms/A9L.bin"));
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(path).expect("the A9L ROM is in the repository")).expect("A9L loads");
        m.set_inputs(|i| i.plant = Plant::Engine);
        // Running, so spark and λ have values.
        m.engine_mut().expect("the engine").set_mode(eec_emu::engine::EngineMode::Crank);
        m.run(4 * eec_emu::periph::DEFAULT_STATES_PER_SECOND, u64::MAX, || false);
        m
    }

    /// L4: with no engine every Engine value is NO_VALUE and nothing is in WARN; with the engine,
    /// an ECU value off by more than its tolerance (RPM 50, ECT 3 °F, MAF 5 %, spark 2°, λ 0.03)
    /// is flagged on its own row only.
    #[test]
    fn readouts_flag_the_rows_that_disagree() {
        let (a, b) = readouts(None, Some(&DashboardReadings::default()));
        assert!(a.iter().chain(&b).all(|r| r.engine == NO_VALUE && !r.warn), "{a:?}");
        assert!(a.iter().any(|r| r.ecu != NO_VALUE), "the ECU still reads without an engine");
        assert!(readouts(None, None).0.iter().all(|r| r.ecu == NO_VALUE));

        let m = a9l_engine();
        let e = m.engine().expect("the engine");
        // The ECU reading exactly what the engine shows.
        let lam = e.state.lambda.iter().copied().filter(|l| *l > 0.0).collect::<Vec<_>>();
        let same = DashboardReadings {
            rpm: e.state.rpm,
            ect_f: e.state.ect_c * 1.8 + 32.0,
            maf: (e.state.airflow_kgh / e.cfg.maf_kgh_per_unit).round() as u16,
            spark_adv: e.out.spark_adv.unwrap_or(0.0),
            lambse1: if lam.is_empty() { 1.0 } else { lam.iter().sum::<f64>() / lam.len() as f64 },
            ..DashboardReadings::default()
        };
        let warned = |r: &DashboardReadings| readouts(Some(e), Some(r)).0.into_iter().filter(|x| x.warn).map(|x| x.label).collect::<Vec<_>>();
        assert_eq!(warned(&same), Vec::<&str>::new());
        assert_eq!(warned(&DashboardReadings { rpm: same.rpm + 51.0, ..same.clone() }), ["RPM"]);
        assert_eq!(warned(&DashboardReadings { rpm: same.rpm + 49.0, ..same.clone() }), Vec::<&str>::new());
        assert_eq!(warned(&DashboardReadings { ect_f: same.ect_f - 3.5, ..same.clone() }), ["ECT"]);
        assert_eq!(warned(&DashboardReadings { ect_f: same.ect_f - 2.5, ..same.clone() }), Vec::<&str>::new(), "ECT within 3 °F");
        assert_eq!(warned(&DashboardReadings { maf: same.maf + 200, ..same.clone() }), ["MAF"]);
        // MAP: the module's own value only where its profile reads one (F3), within 3 kPa.
        let map_row = |r: &DashboardReadings| readouts(Some(e), Some(r)).0.into_iter().find(|x| x.label == "MAP").unwrap();
        assert_eq!(map_row(&same).ecu, NO_VALUE, "no MAP reading on A9L");
        let kpa = e.state.map_ratio * e.cfg.baro_kpa;
        let inhg = kpa / crate::units::KPA_PER_INHG;
        assert!(map_row(&DashboardReadings { map_inhg: Some(inhg), ..same.clone() }).ecu != NO_VALUE);
        assert_eq!(warned(&DashboardReadings { map_inhg: Some(inhg + 2.5 / crate::units::KPA_PER_INHG), ..same.clone() }), Vec::<&str>::new());
        assert_eq!(warned(&DashboardReadings { map_inhg: Some(inhg + 3.5 / crate::units::KPA_PER_INHG), ..same.clone() }), ["MAP"]);
        assert!(e.out.spark_adv.is_some() && !lam.is_empty() && e.state.rpm > 300.0, "the engine runs");
        assert_eq!(warned(&DashboardReadings { spark_adv: same.spark_adv + 2.5, ..same.clone() }), ["Spark"]);
        assert_eq!(warned(&DashboardReadings { spark_adv: same.spark_adv - 1.5, ..same.clone() }), Vec::<&str>::new());
        assert_eq!(warned(&DashboardReadings { lambse1: same.lambse1 + 0.05, ..same.clone() }), ["λ 1/2"]);
        assert_eq!(warned(&DashboardReadings { lambse1: same.lambse1 + 0.02, ..same.clone() }), Vec::<&str>::new(), "λ within 0.03");
        assert_eq!(warned(&DashboardReadings { maf: (same.maf as f64 * 1.03).round() as u16, ..same.clone() }), Vec::<&str>::new());
    }
}
