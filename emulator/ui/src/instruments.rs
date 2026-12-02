//! The Instruments window: a vehicle dashboard, and the strategy's calibration tables and curves as
//! tuning software shows them, with a live cursor where the module is reading.
//!
//! It reads the main window's machine on its own 10 Hz timer (not on every emulator tick), so it
//! costs little emulation speed. Tables work for any EEC-IV image: the lookup hooks are found in
//! the code (`eec_emu::tables`), every table the strategy reads is listed, and the definition of a
//! ledger verified for the image's strategy adds names, axes and units. The module readouts, the
//! CHECK ENGINE lamp and the stoichiometric ratio come from that ledger's profile.

use crate::app::{self as app, EecApp, Nav, OpenInstruments, RunPause, StepOnce, move_sel};
use crate::gates::Control;
use crate::machine::{Command, LampAnchor, Loc};
use crate::gauge::{DialStyle, Gauge, Tone, Zone};
use crate::glossary;
use crate::theme::{self, NO_VALUE, Tokens, fixed};
use crate::units;
use crate::key_switch::{self, Let, Press};
use crate::phase_strip::{self, StripModel};
use eec_emu::details::{self, LookupKind};
use eec_emu::engine::DashboardReadings;
use eec_emu::power::KeyPosition;
use eec_emu::tables::{self, Definition, FuncDef, FuncHit, Hit, TableCursor};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Defined(usize),
    Found(u16),
}

/// What an Instruments view shows (workspace-tabs.md W3): the Instruments tab (Dashboard, Engine
/// bay, Scan tool, Flash codes), or the calibration's Tables or Curves as tabs of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InsMode {
    Instruments,
    Tables,
    Curves,
}

impl InsMode {
    /// The inner tabs this mode shows (0 Dashboard, 1 Tables, 2 Curves, 3 Engine bay, 4 Scan tool,
    /// 5 Flash codes).
    fn tabs(self) -> &'static [usize] {
        match self {
            InsMode::Instruments => &[0, 3, 4, 5],
            InsMode::Tables => &[1],
            InsMode::Curves => &[2],
        }
    }
}

pub struct Instruments {
    app: WeakEntity<EecApp>,
    /// Which tabs this view shows; Tables and Curves show their one view with no tab bar.
    pub(crate) mode: InsMode,
    /// The window root's focus: the app's keys (`EecUi`) work here while it has focus.
    focus: FocusHandle,
    tab: usize,
    table: Option<Sel>,
    func: Option<Sel>,
    /// The Tables and Curves lists: focusable, so the arrow keys move their selection.
    tables_focus: FocusHandle,
    funcs_focus: FocusHandle,
    tables_scroll: ScrollHandle,
    funcs_scroll: ScrollHandle,
    /// A key moved a list's selection: scroll it into view on the next draw.
    reveal: bool,
    /// The machine state this draw's CHECK ENGINE lamp counts from: it lights for an LSO pulse
    /// since then (this window draws every 100 ms, many machine frames apart). Set by `lamp`.
    lamp_since: u64,
    lamp: LampAnchor,
    /// Show λ tables as air/fuel ratio.
    afr: bool,
    /// Show the table as a 3-D surface, not the grid; the surface's view, and where a drag that
    /// turns it last was.
    table_3d: bool,
    view_3d: crate::surface::View,
    drag_3d: Option<Point<Pixels>>,
    /// The scan tool (scan-tool plan §3.3): the link chosen, the segment, the Raw field and its
    /// target choice, and what the last jobs gave (kept while other jobs run).
    scan_kind: Option<eec_emu::session::LinkKind>,
    scan_seg: usize,
    scan_raw: Entity<gpui_kit::component::input::InputState>,
    scan_physical: bool,
    scan_codes: Vec<eec_emu::session::ScanCode>,
    scan_freeze: Vec<eec_emu::session::LiveValue>,
    scan_reply: Vec<String>,
    scan_note: Option<String>,
    /// The last self-test's codes from the tool (`None`: none run yet), and Clear asking first.
    scan_test: Option<Vec<eec_emu::session::ScanCode>>,
    scan_confirm: bool,
    /// The image count the scan results below were read on.
    scan_loads: u64,
    /// Shown as a tab of the main window, whose toolbar carries the transport: this view draws
    /// none of its own (in a window of its own it does).
    pub(crate) docked: bool,
    /// The size of the body under this view's tab bar, as last laid out: the dials and the
    /// engine bay fit it, wherever the view is drawn (`None` until the first layout).
    body: std::rc::Rc<std::cell::Cell<Option<Size<Pixels>>>>,
    _refresh: Task<()>,
    /// Lets the starter go when this window loses focus.
    _activation: Subscription,
}

/// What a frame needs from the machine, copied out so rendering does not hold the app borrowed.
struct Snap {
    has_rom: bool,
    /// The signals with an active wire fault (the Faults tab), for the dials' badges.
    faulted: Vec<String>,
    /// The image has more than one bank: table and curve addresses carry theirs (`1:2132`).
    banked: bool,
    /// The run state for the chip and the transport buttons.
    run: app::RunState,
    can_run: bool,
    can_step: bool,
    states: u64,
    /// The machine's states per second.
    sps: u64,
    definition: Option<Definition>,
    cursor: TableCursor,
    module: Option<DashboardReadings>,
    /// The module's MAF reading in its entry's unit (kg/h on A9L).
    module_maf: Option<(f64, String)>,
    /// The strategy's stoichiometric A/F (`scalar.stoich`), when its ledger gives one.
    stoich: Option<f64>,
    /// Where the strategy's rev limiter starts ([`crate::machine::Machine::rev_limit_rpm`]).
    rev_limit: Option<f64>,
    /// The boost solenoid's display name (`[plant] boost_solenoid`'s signal), when the profile
    /// names one.
    solenoid: Option<String>,
    /// The Dashboard tab's gate.
    dash_gate: Result<(), &'static str>,
    engine: Option<EngineSnap>,
    mil: Option<bool>,
    /// Each dashboard lamp's disabled note ([`lamp_disabled`]), in `DASH_LAMPS` order.
    lamp_off: [Option<&'static str>; DASH_LAMPS.len()],
    /// The DUCE is in limp-home (HLOS, EEC-V V4e).
    hlos: bool,
    /// The ledger's blend over the selected table, as a line of text.
    blend: Option<String>,
    sti: bool,
    /// Calibration bytes for the selected table / function (read from the bus).
    cells: Vec<f64>,
    points: Vec<(f64, f64)>,
    /// Lookup positions for the selected function.
    func_hit: Option<FuncHit>,
    /// The ignition key, whether the ECU has VPWR, and whether a routine drives the key (it is
    /// then an indicator); each position's gate.
    key: KeyPosition,
    module_on: bool,
    locked: bool,
    key_gates: [Result<(), &'static str>; 4],
    /// The start-phase strip: the reading and the history since the ECU last powered up.
    phase: Option<StripModel>,
    /// The Engine bay: the cylinders, sensors and parts with their states; `None` without an
    /// engine profile (its tab is then disabled with the gate's reason).
    bay: Option<crate::engine_bay::Bay>,
    bay_gate: Result<(), &'static str>,
    scan: crate::scan_tool::ScanSnap,
    flash: FlashSnap,
}

/// The Flash codes tab: the self-test output as the lamp shows it, and the codes decoded from it.
struct FlashSnap {
    gate: Result<(), &'static str>,
    lit: Option<bool>,
    counting: Option<usize>,
    /// The latest fast and slow blocks with codes, by class label.
    blocks: Vec<(&'static str, eec_emu::sto::StoBlock)>,
    /// Each code of the blocks and its description.
    texts: Vec<(String, String)>,
    koeo: Result<(), &'static str>,
    koer: Result<(), &'static str>,
    /// The KOEO or KOER routine running now, or the last one run (its outcome).
    test: Option<TestView>,
}

/// A self-test routine (the built-in KOEO or KOER) as the scan tool and the Flash codes tab show
/// it: its progress while it runs, its outcome after.
struct TestView {
    name: String,
    running: bool,
    elapsed_s: f64,
    /// What the routine is doing: its last log line.
    step: String,
    passed: usize,
    failed: usize,
    aborted: Option<String>,
    /// Each check that failed, as the routine logged it (what it wanted and what it got).
    failures: Vec<String>,
}

/// The names of the built-in self-test routines (`koeo.routine`, `koer.routine`).
pub(crate) fn self_test_names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        ["koeo.routine", "koer.routine"]
            .iter()
            .filter_map(|f| crate::routines::builtin_file(f).and_then(|(_, t)| eec_emu::routine::parse(t).ok()))
            .map(|r| r.name)
            .collect()
    })
}

/// The app's routine as a [`TestView`] when it is one of the self-test routines.
fn test_view(run: Option<&eec_emu::routine::RoutineRun>, now_s: f64) -> Option<TestView> {
    use eec_emu::routine::{LogKind, RunStatus};
    let run = run.filter(|r| self_test_names().contains(&r.routine.name))?;
    let running = run.is_running();
    // While it runs, the time since it started; after, how long it took (its last log line's).
    let elapsed_s = if running { run.started_s().map_or(0.0, |t0| (now_s - t0).max(0.0)) } else { run.log.last().map_or(0.0, |l| l.t) };
    Some(TestView {
        name: run.routine.name.clone(),
        running,
        elapsed_s,
        step: run.log.last().map(|l| l.text.clone()).unwrap_or_default(),
        passed: run.passed,
        failed: run.failed,
        aborted: match &run.status {
            RunStatus::Aborted(why) => Some(why.clone()),
            _ => None,
        },
        // The closing summary is logged on line 0; the checks are on their own lines.
        failures: run.log.iter().filter(|l| l.kind == LogKind::Fail && l.line != 0).map(|l| l.text.clone()).collect(),
    })
}

#[cfg(test)]
mod test_view_tests {
    use super::{self_test_names, test_view};

    /// The built-in KOEO and KOER routines are the self-test routines; another routine gets no
    /// test line, and a test not yet started shows no time.
    #[test]
    fn only_koeo_and_koer_get_a_test_line() {
        let names = self_test_names();
        assert_eq!(names.len(), 2, "{names:?}");
        let routine = |file: &str| eec_emu::routine::parse(crate::routines::builtin_file(file).unwrap().1).unwrap();
        let koer = eec_emu::routine::RoutineRun::new(routine("koer.routine"));
        let t = test_view(Some(&koer), 12.0).expect("KOER is a self-test");
        assert!(t.running && t.elapsed_s == 0.0 && t.aborted.is_none());
        let stall = eec_emu::routine::RoutineRun::new(routine("stall.routine"));
        assert!(test_view(Some(&stall), 12.0).is_none());
        assert!(test_view(None, 12.0).is_none());
    }
}

struct EngineSnap {
    rpm: f64,
    mph: f64,
    ect_f: f64,
    vbat: f64,
    lambda: f64,
    isc: f64,
    /// The gear, and the line under it while the drive slips ([`crate::controls::gear_slip`]).
    gear: String,
    slip: Option<String>,
    stalled: bool,
    hold: bool,
    /// Advance the coils fired at, and whether the ignition is on limp-home timing.
    fired_adv: Option<f64>,
    ign_los: bool,
    /// The plant's fuel stoichiometric A/F (for the wideband gauge).
    stoich: f64,
    /// The engine breathes through a charger (the MAP dial's wider scale).
    charged: bool,
    /// The busiest injector's duty over the last engine cycle, 0-1.
    inj_duty: f64,
}

impl Instruments {
    pub fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The lamp counts from the window's opening, not from the machine's load.
        let opened_at = app.upgrade().map_or(0, |a| a.read(cx).machine.lamp_clock());
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<Instruments>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // A blur here lets the starter go too, as in the main window (C held in this window).
        let activation = cx.observe_window_activation(window, |this: &mut Instruments, window, cx| {
            if !window.is_window_active() {
                this.on_app(cx, |a, _| {
                    a.starter_let(crate::key_switch::Let::Blur);
                });
            }
        });
        Instruments {
            mode: InsMode::Instruments,
            docked: false,
            body: Default::default(),
            app,
            focus,
            tab: 0,
            table: None,
            func: None,
            tables_focus: cx.focus_handle(),
            funcs_focus: cx.focus_handle(),
            tables_scroll: ScrollHandle::new(),
            funcs_scroll: ScrollHandle::new(),
            reveal: false,
            lamp_since: 0,
            lamp: LampAnchor::at(opened_at),
            afr: false,
            table_3d: false,
            view_3d: crate::surface::View::default(),
            drag_3d: None,
            scan_kind: None,
            scan_seg: 0,
            scan_raw: cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx).placeholder("6A 01 0C")),
            scan_physical: false,
            scan_codes: Vec::new(),
            scan_freeze: Vec::new(),
            scan_reply: Vec::new(),
            scan_note: None,
            scan_test: None,
            scan_confirm: false,
            scan_loads: 0,
            _refresh: refresh,
            _activation: activation,
        }
    }

    /// Runs `f` on the app (the transport buttons and keys act on the main window's machine),
    /// then redraws this window at once rather than on its next refresh.
    fn on_app(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut EecApp, &mut Context<EecApp>)) {
        let _ = self.app.update(cx, |a, cx| {
            f(a, cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Moves the selection of the list on show (Tables or Curves) with an arrow key, Home or End.
    fn nav(&mut self, nav: Nav, cx: &mut Context<Self>) {
        let Some(s) = self.snap(cx) else { return };
        if self.tab == 1 {
            self.table = move_sel(&table_order(&s), self.table, nav);
        } else if self.tab == 2 {
            self.func = move_sel(&func_order(&s), self.func, nav);
        }
        self.reveal = true;
        cx.notify();
    }

    fn snap(&self, cx: &App) -> Option<Snap> {
        let app = self.app.upgrade()?;
        let app = app.read(cx);
        let m = &app.machine;
        let cpu = m.cpu();
        let definition = m.definition.clone();
        let mut cells = Vec::new();
        let mut points = Vec::new();
        let mut func_hit = None;
        if let Some(cpu) = cpu {
            match self.table {
                Some(Sel::Defined(i)) => {
                    if let Some(t) = definition.as_ref().and_then(|d| d.tables.get(i)) {
                        cells = t.read(&cpu.bus);
                    }
                }
                Some(Sel::Found(a)) => {
                    if let Some(h) = m.cursor().get(a) {
                        cells = tables::read_cells(&cpu.bus, eec_emu::addr::Addr { bank: h.bank, addr: a }, found_rows(&h) * h.ncols.max(1) as usize, false);
                    }
                }
                None => {}
            }
            match self.func {
                Some(Sel::Defined(i)) => {
                    if let Some(f) = definition.as_ref().and_then(|d| d.functions.get(i)) {
                        points = f.read(&cpu.bus);
                        func_hit = m.cursor().get_fn(f.addr);
                    }
                }
                Some(Sel::Found(a)) => {
                    if let Some(h) = m.cursor().get_fn(a) {
                        points = FuncDef::read_found(&cpu.bus, a, &h);
                        func_hit = Some(h);
                    }
                }
                None => {}
            }
        }
        let engine = m.engine().map(|e| EngineSnap {
            rpm: e.state.rpm,
            mph: e.state.mph,
            ect_f: e.state.ect_c * 1.8 + 32.0,
            vbat: e.state.vbat,
            lambda: e.state.lambda.mean(),
            isc: e.out.isc_duty,
            gear: crate::controls::gear_now(e),
            slip: crate::controls::gear_slip(e),
            stalled: e.state.stalled,
            hold: e.ctl.hold_rpm,
            fired_adv: e.out.spark_adv,
            ign_los: e.ignition_status().los,
            stoich: e.cfg.stoich,
            charged: e.out.boost.is_some(),
            inj_duty: e.out.inj_duty,
        });
        let ledger = m.ledger.as_ref();
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        let module = m.readings();
        let module_maf = match (m.profile().and_then(|p| p.dashboard.as_ref()), cpu, &module) {
            (Some(d), Some(c), Some(_)) => Some((eec_emu::ledger::read_ram(&d.maf, c), d.maf.unit.clone().unwrap_or_default())),
            _ => None,
        };
        let blend = self.table.and_then(|t| if let Sel::Defined(i) = t { definition.as_ref()?.tables.get(i) } else { None }).and_then(|t| m.blend_line(t.addr));
        // Gate: CONSUMERS[engine] "ui Engine bay".
        let bay_gate = m.gate(Control::VehicleEngine);
        let bay = bay_gate.ok().and_then(|_| crate::engine_bay::model(m, module.as_ref()));
        let links = m.scan_links();
        let link = m.scan_link();
        let shown = link.map(|l| l.0).or(self.scan_kind).or(links.first().map(|o| o.kind));
        // Gate: CONSUMERS[self_test] "ui Codes".
        let flash = {
            let gate = m.gate(Control::Codes);
            let all = m.sto_blocks_now();
            let latest = |c: eec_emu::sto::PulseClass| all.iter().rev().find(|b| b.class == c && !b.codes.is_empty()).cloned();
            let blocks: Vec<(&'static str, eec_emu::sto::StoBlock)> =
                crate::panels::periph::CODE_CLASSES.into_iter().zip([latest(eec_emu::sto::PulseClass::Fast), latest(eec_emu::sto::PulseClass::Slow)]).filter_map(|(l, b)| Some((l, b?))).collect();
            let mut texts = Vec::new();
            for (_, b) in &blocks {
                for c in &b.codes {
                    let c = c.to_string();
                    if let Some(t) = m.code_text(&c).filter(|_| !texts.iter().any(|(k, _)| *k == c)) {
                        texts.push((c, t));
                    }
                }
            }
            FlashSnap {
                gate,
                lit: m.sto_lit(self.lamp_since),
                counting: m.sto_counting(),
                blocks,
                texts,
                koeo: crate::panels::periph::builtin_gate(m, "koeo.routine"),
                koer: crate::panels::periph::builtin_gate(m, "koer.routine"),
                test: test_view(app.routine.as_ref(), m.session().now_s()),
            }
        };
        let scan = crate::scan_tool::ScanSnap {
            links,
            link,
            powered: m.power().module_on(),
            state: m.scan_state(),
            live: m.scan_live(),
            frames: shown.map_or_else(Vec::new, |k| m.scan_frames(k, crate::scan_tool::FRAMES)),
            loads: m.loads(),
        };
        Some(Snap {
            faulted: {
                let (faults, now) = m.faults();
                faults.into_iter().filter(|f| f.state(now) == eec_emu::faults::FaultState::Active).map(|f| f.target).collect()
            },
            has_rom: cpu.is_some(),
            banked: m.banked(),
            run: app.run,
            can_run: m.enabled(Command::RunPause),
            can_step: m.enabled(Command::Step),
            states: cpu.map_or(0, |c| c.bus.periph.states),
            sps: m.states_per_second(),
            definition,
            cursor: m.cursor().clone(),
            module,
            module_maf,
            stoich: ledger.and_then(|l| l.scalar("stoich")).zip(cpu).and_then(|(s, c)| s.value_in(&c.bus)),
            rev_limit: m.rev_limit_rpm(),
            // Gate: CONSUMERS[engine] "ui Dashboard duty bar name" (boost_solenoid).
            solenoid: ledger.and_then(|l| {
                let pin = l.profile.engine.as_ref()?.boost_solenoid?;
                let s = l.signals.iter().find(|s| s.pin == pin)?;
                Some(s.display.clone().unwrap_or_else(|| s.name.clone()))
            }),
            dash_gate: m.gate(Control::Dashboard),
            engine,
            blend,
            // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
            mil: m.mil_lit(self.lamp_since).filter(|_| cpu.is_some()),
            lamp_off: {
                let no_lamp = m.mil_lamp() == crate::machine::MilLamp::NoLamp;
                // Gate: CONSUMERS[dashboard] "ui Dashboard": a role is missing only where the
                // dashboard is on (the gate's own reason covers the rest).
                let dash_on = m.gate(Control::Dashboard).is_ok();
                // Gate: CONSUMERS[hlos] "ui HLOS lamp" (the DUCE's state: no dashboard role).
                let hlos_off = m.gate(Control::Hlos).err();
                DASH_LAMPS.map(|l| if l == "HLOS" { hlos_off } else { lamp_disabled(l, no_lamp, |r| dash_on && !m.reading_role(r)) })
            },
            hlos: m.hlos().is_some_and(|(on, _)| on),
            sti: m.inputs().sti_grounded,
            cells,
            points,
            func_hit,
            key: m.power().key(),
            module_on: m.power().module_on(),
            locked: app.routine_running(),
            key_gates: crate::key_switch::POSITIONS.map(|(p, _)| app.key_gate(p)),
            // Gate: CONSUMERS[phase] "ui phase strip" (Estimated without it).
            phase: crate::phase_strip::of(m),
            bay,
            bay_gate,
            scan,
            flash,
        })
    }
}

/// The Engine bay tab: the bay as high as the window allows, centred.
fn render_bay(s: &Snap, body: Size<Pixels>) -> Stateful<Div> {
    let t = theme::tok();
    let h = (f32::from(body.height) - 24.0).max(200.0).min((f32::from(body.width) - 24.0) / crate::engine_bay::ASPECT);
    let body = match &s.bay {
        Some(bay) => crate::engine_bay::render(bay, h, t),
        None => div(),
    };
    h_flex().id("engine-bay").size_full().justify_center().items_center().child(body)
}

/// The Copy button of a table's or curve's header: its lookup details to the clipboard.
fn copy_button(kind: LookupKind, addr: u16, cx: &mut Context<Instruments>) -> Stateful<Div> {
    let which = (kind == LookupKind::Function) as usize;
    let probe = if which == 0 { "@copy-details-table" } else { "@copy-details-curve" };
    let tipped = theme::tipped(
        ("copy-details-tip", which),
        theme::button(
            Button::new(("copy-details", which))
                .xsmall()
                // Fixed, so the header keeps its layout in either theme's face.
                .w(px(52.))
                .label("Copy")
                .tab_stop(false)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.copy_details(kind, addr, window, cx);
                    // The kit button keeps the focus it took; the window's keys go back to the root.
                    window.focus(&this.focus, cx);
                })),
            false,
        ),
        theme::gloss("ins.Copy details"),
    );
    theme::probe(tipped, probe)
}

/// Rows to show for a table found only by its lookups: the highest row read, plus one.
/// A table's or curve's address as Instruments shows it: `b:XXXX` with its data bank on a
/// multi-bank image, `XXXX` on one bank.
pub(crate) fn at(banked: bool, bank: Option<u8>, addr: u16) -> String {
    Loc { bank: bank.filter(|_| banked), addr }.to_string()
}

fn found_rows(h: &Hit) -> usize {
    h.max_row as usize + 1
}

fn ago(snap: &Snap, state: u64) -> String {
    let s = snap.states.saturating_sub(state) as f64 / snap.sps as f64;
    if s < 0.5 { "now".into() } else { format!("{s:.1} s ago") }
}

impl Render for Instruments {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = theme::tok().c;
        let (bg, fg) = (c.bg, c.text);
        let border = theme::border();
        if let Some(app) = self.app.upgrade() {
            let a = app.read(cx);
            self.lamp_since = self.lamp.draw(a.machine.lamp_clock(), a.running());
        }
        let snap = self.snap(cx);
        // Gate: CONSUMERS[dashboard] "ui Dashboard": without a dashboard profile the tab is
        // disabled and the window shows the tables.
        let dash_tip = snap.as_ref().filter(|s| s.has_rom).and_then(|s| s.dash_gate.err());
        // Gate: CONSUMERS[engine] "ui Engine bay": without an engine profile the tab is disabled.
        let bay_tip = snap.as_ref().filter(|s| s.has_rom).and_then(|s| s.bay_gate.err());
        // No scan link: the tab is disabled with its reason.
        let scan_tip = snap.as_ref().filter(|s| s.has_rom && s.scan.links.is_empty()).map(|_| crate::gates::NO_SCAN_LINK);
        // Gate: CONSUMERS[self_test] "ui Codes": the Flash codes tab needs the self-test profile.
        let flash_tip = snap.as_ref().filter(|s| s.has_rom).and_then(|s| s.flash.gate.err());
        // Each inner tab: its label, glossary key and why it is disabled (if so).
        let inner = |ix: usize| -> (&'static str, &'static str, Option<&'static str>) {
            match ix {
                0 => ("Dashboard", "ins.Dashboard", dash_tip),
                1 => ("Tables", "ins.Tables", None),
                2 => ("Curves", "ins.Curves", None),
                3 => ("Engine bay", "ins.Engine bay", bay_tip),
                4 => ("Scan tool", "ins.Scan tool", scan_tip),
                _ => ("Flash codes", "ins.Flash codes", flash_tip),
            }
        };
        // A disabled tab on show gives way to the mode's first enabled one.
        let shown: &'static [usize] = self.mode.tabs();
        if inner(self.tab).2.is_some() || !shown.contains(&self.tab) {
            self.tab = shown.iter().copied().find(|&ix| inner(ix).2.is_none()).unwrap_or(shown[0]);
        }
        let all_off = shown.iter().all(|&ix| inner(ix).2.is_some());
        let tabs = TabBar::new("instrument-tabs")
            .underline()
            .xsmall()
            .selected_index(shown.iter().position(|&ix| ix == self.tab).unwrap_or(0))
            .on_click(cx.listener(move |this, pos: &usize, window, cx| {
                if let Some(&ix) = shown.get(*pos) {
                    this.tab = ix;
                }
                window.focus(&this.focus, cx);
                cx.notify();
            }))
            .children(shown.iter().map(|&ix| {
                let (label, key, off) = inner(ix);
                Tab::new().label(label).disabled(off.is_some()).tooltip(theme::tip(glossary::with(key, off.unwrap_or(""))))
            }));
        // The transport at the right end of the tab bar: the run chip, Run or Pause, and Step. As a
        // tab of the main window the toolbar above carries it.
        let transport = snap.as_ref().filter(|_| !self.docked).map(|s| {
            h_flex()
                .flex_none()
                .gap_2()
                .child(crate::panels::toolbar::run_chip_view(s.has_rom, s.run, "ins-run-chip"))
                .child(theme::tipped(
                    "ins-run-tip",
                    theme::main_action(
                        Button::new("ins-run")
                            .xsmall()
                            .w(px(64.))
                            .label(if s.run.running() { "Pause" } else { "Run" })
                            .tab_stop(false)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.on_app(cx, |a, _| a.toggle_run());
                                window.focus(&this.focus, cx);
                            })),
                        s.can_run,
                    ),
                    theme::tip_action(glossary::text(if s.run.running() { "tb.Pause" } else { "tb.Run" }), Box::new(RunPause)),
                ))
                .child(theme::tipped(
                    "ins-step-tip",
                    theme::button(
                        Button::new("ins-step")
                            .xsmall()
                            // Fixed, as Run is: the chip keeps its place in either theme's face.
                            .w(px(52.))
                            .label("Step")
                            .tab_stop(false)
                            .disabled(!s.can_step)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.on_app(cx, |a, _| a.step_once());
                                window.focus(&this.focus, cx);
                            })),
                        false,
                    ),
                    theme::tip_action(glossary::text("tb.Step"), Box::new(StepOnce)),
                ))
        });
        // Instruments opens only with a ROM loaded, and closes with the emulator window.
        let body = match snap {
            None => div().into_any_element(),
            Some(s) if !s.has_rom => div().into_any_element(),
            Some(_) if all_off => div().p_4().text_color(theme::muted()).child(NOTHING_TO_SHOW).into_any_element(),
            Some(s) => match self.tab {
                0 => self.render_dash(&s, window, cx).into_any_element(),
                1 => self.render_tables(&s, cx).into_any_element(),
                2 => self.render_curves(&s, cx).into_any_element(),
                3 => render_bay(&s, self.body_size(window)).into_any_element(),
                4 => self.render_scan(&s, cx).into_any_element(),
                _ => self.render_flash(&s, cx).into_any_element(),
            },
        };
        self.reveal = false;
        let root = v_flex()
            .id("instruments")
            .key_context("EecUi")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenInstruments, window, cx| {
                // This window is Instruments: bring it to the front.
                window.activate_window();
                window.focus(&this.focus, cx);
            }))
            .on_action(cx.listener(|this, _: &app::Blur, window, cx| window.focus(&this.focus, cx)));
        app::forward_app_actions(root, &self.app)
            .size_full()
            .bg(bg)
            .text_color(fg)
            .text_size(px(theme::tok().t_ui))
            // Tables and Curves are one view each: no tab bar (nor transport, when docked).
            .when(self.mode == InsMode::Instruments || transport.is_some(), |d| {
                d.child(theme::probe(
                    h_flex().px_2().gap_2().bg(c.surface).border_b_1().border_color(border).child(div().flex_1().when(self.mode == InsMode::Instruments, |d| d.child(tabs))).children(transport),
                    "ins-tabs",
                ))
            })
            .child(theme::probe(div().relative().flex_1().min_h_0().child(body).child(measure(self.body.clone())), "ins-body"))
    }
}

/// What a user chose in Instruments, carried when its tab moves to another window
/// (workspace-tabs.md W2): the tab, the table and curve selected, λ or AFR, grid or 3-D.
#[derive(Clone)]
pub(crate) struct InstrumentsState {
    tab: usize,
    table: Option<Sel>,
    func: Option<Sel>,
    afr: bool,
    table_3d: bool,
}

impl Instruments {
    /// Shows `mode`'s tabs, on its first when the tab on show is not one of them.
    pub(crate) fn set_mode(&mut self, mode: InsMode) {
        self.mode = mode;
        if !mode.tabs().contains(&self.tab) {
            self.tab = mode.tabs()[0];
        }
    }

    pub(crate) fn save_state(&self) -> InstrumentsState {
        InstrumentsState { tab: self.tab, table: self.table, func: self.func, afr: self.afr, table_3d: self.table_3d }
    }

    pub(crate) fn restore_state(&mut self, s: InstrumentsState) {
        (self.tab, self.table, self.func, self.afr, self.table_3d) = (s.tab, s.table, s.func, s.afr, s.table_3d);
        let mode = self.mode;
        self.set_mode(mode);
        self.reveal = true;
    }
}

/// The Instruments tab when the strategy has no dashboard, engine, scan or self-test profile.
const NOTHING_TO_SHOW: &str = "Nothing to show for this strategy: no dashboard, engine, scan link or self-test profile. Its tables and curves are in their own tabs.";

/// An empty layer over the body that records the body's size when it is laid out, and asks for
/// another draw when it changed (the dials then fit the new size).
fn measure(cell: std::rc::Rc<std::cell::Cell<Option<Size<Pixels>>>>) -> AnyElement {
    canvas(
        move |b, window, _| {
            if cell.get() != Some(b.size) {
                cell.set(Some(b.size));
                window.refresh();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

impl Instruments {
    /// The body's size: as last laid out, else the window's less this view's tab bar.
    fn body_size(&self, window: &Window) -> Size<Pixels> {
        self.body.get().unwrap_or_else(|| {
            let vp = window.viewport_size();
            size(vp.width, vp.height - px(INS_TABS_H))
        })
    }
}

// ----------------------------------------------------------------------------- dashboard

fn readout(label: &'static str, value: String, t: &Tokens) -> Stateful<Div> {
    readout_with(label, value, glossary::text(&format!("dash.{label}")).to_string(), t)
}

/// [`readout`] with `about` as its tooltip.
fn readout_with(label: &'static str, value: String, about: String, t: &Tokens) -> Stateful<Div> {
    v_flex()
        .id(label)
        .tooltip(theme::tip(about))
        .relative()
        .w(px(108.))
        .p_1()
        .rounded(px(t.r))
        .bg(t.c.raised)
        .text_color(t.c.text)
        .child(div().text_size(px(t.t_note)).text_color(t.c.muted).child(label))
        .child(div().font_family(t.mono).text_size(px(t.t_display_s)).child(value))
        .when(t.bevel.is_some(), |d| d.children(theme::bevel(theme::Frame::Sunken)))
}

/// The Target AFR readout: the module's Lambse1 times the strategy's stoichiometric ratio
/// (`scalar.stoich`); `None` with no readings. Without the ratio the readout is drawn disabled
/// with [`crate::gates::NO_STOICH`].
pub(crate) fn target_afr(lambse1: Option<f64>, stoich: Option<f64>) -> Result<Option<f64>, &'static str> {
    let k = stoich.ok_or(crate::gates::NO_STOICH)?;
    Ok(lambse1.map(|l| l * k))
}

/// The λ/AFR toggle over a table: none unless the table is a λ table; enabled with the
/// strategy's stoichiometric ratio, else disabled with [`crate::gates::NO_STOICH`].
pub(crate) fn afr_toggle(is_lambda: bool, stoich: Option<f64>) -> Option<Result<f64, &'static str>> {
    is_lambda.then(|| stoich.ok_or(crate::gates::NO_STOICH))
}

/// A readout with no source for its value: dimmed, `--`, the reason under its definition.
fn readout_off(label: &'static str, why: &'static str, t: &Tokens) -> Stateful<Div> {
    readout_with(label, NO_VALUE.to_string(), glossary::with(&format!("dash.{label}"), why), t).opacity(theme::DISABLED_ALPHA)
}

/// The dashboard's lamps, left to right.
pub(crate) const DASH_LAMPS: [&str; 11] = ["CHECK ENGINE", "CLOSED LOOP", "SEQUENTIAL", "CRANKING", "UNDERSPEED", "RUN", "STALLED", "IGN LOS", "SELF-TEST", "DYNO", "HLOS"];

/// The dashboard lamps lit by one reading role of the dashboard profile (§4.13).
const DASH_LAMP_ROLES: [(&str, &str); 4] = [("CLOSED LOOP", "closed_loop"), ("SEQUENTIAL", "fuel_in_sync"), ("CRANKING", "cranking"), ("UNDERSPEED", "underspeed")];

/// Why the dashboard lamp `label` is drawn disabled, if it is: CHECK ENGINE where the self-test
/// profile names no lamp output ([`crate::gates::NO_LAMP`]); a lamp whose reading role is
/// `missing` from the dashboard profile ([`crate::gates::NO_FLAG`]; SEQUENTIAL on ANY1).
pub(crate) fn lamp_disabled(label: &str, no_lamp: bool, missing: impl Fn(&str) -> bool) -> Option<&'static str> {
    if label == "CHECK ENGINE" && no_lamp {
        return Some(crate::gates::NO_LAMP);
    }
    DASH_LAMP_ROLES.iter().find(|(l, _)| *l == label).filter(|(_, role)| missing(role)).map(|_| crate::gates::NO_FLAG)
}

/// A dial with its definition in the tooltip; `i` keeps the dials apart.
/// The signals behind each small dial, by the ledger's names: a wire fault on one puts the
/// FAULT badge on the dial (ECT, battery, AFR, spark, load, ISC, MAP).
pub(crate) const DIAL_SIGNALS: [&[&str]; SMALL_DIALS] = [&["ect"], &["vpwr"], &["ego1", "ego2", "maf"], &[], &["maf", "tp"], &[], &["map"]];

/// The badge on a dial whose signal has a wire fault the user put on it (a switch's effect, not
/// the ECU's verdict: the ECU's own flag is the phase strip's FMEM).
fn fault_badge(i: usize) -> Stateful<Div> {
    div().id(("dial-fault", i)).absolute().top_0().right_0().child(theme::indicator_pill("FAULT", true, theme::Role::Warn)).tooltip(theme::gloss("dash.FAULT"))
}

fn dial(g: Gauge, i: usize, t: &Tokens, st: &DialStyle) -> Stateful<Div> {
    let about = glossary::text(&format!("dial.{}", g.label));
    g.render(t, st).id(("dial", i)).tooltip(theme::tip(about))
}

/// Why the MAP dial and the boost solenoid's duty bar are drawn disabled, if they are: where the
/// Dashboard is on and the strategy's dashboard profile maps no `map` / `boost_duty` reading
/// ([`crate::gates::NO_READING`]; boost plan B5). With the Dashboard off its own gate says why.
pub(crate) fn boost_off(dash_on: bool, r: Option<&DashboardReadings>) -> (Option<&'static str>, Option<&'static str>) {
    let off = |missing: bool| (dash_on && missing).then_some(crate::gates::NO_READING);
    (off(r.is_some_and(|r| r.map_inhg.is_none())), off(r.is_some_and(|r| r.boost_duty.is_none())))
}

/// A dial whose reading the strategy does not map: dimmed, the reason under its definition.
fn dial_off(g: Gauge, i: usize, why: &'static str, t: &Tokens, st: &DialStyle) -> Stateful<Div> {
    let about = glossary::with(&format!("dial.{}", g.label), why);
    theme::probe(g.render(t, st).id(("dial", i)).tooltip(theme::tip(about)).opacity(theme::DISABLED_ALPHA), "@dash-map")
}

/// Where the injector duty bar turns to the warning colour, %: past it an injector has little of
/// the cycle left to close in, and near 100 % it is held open (static) and meters no more fuel.
pub(crate) const INJ_DUTY_WARN: f64 = 85.0;

/// A duty as a read-only bar tile: `label`, its value in % (`--` with none) and a bar, the bar in
/// the warning colour from `warn_from` %, `about` in its tooltip.
fn bar_tile(id: &'static str, label: String, about: String, duty_pct: Option<f64>, warn_from: Option<f64>, t: &Tokens) -> Stateful<Div> {
    let share = duty_pct.unwrap_or(0.0).clamp(0.0, 100.0) as f32 / 100.0;
    let warn = duty_pct.zip(warn_from).is_some_and(|(d, w)| d >= w);
    let bar = div()
        .w_full()
        .h(px(6.))
        .rounded(px(3.))
        .bg(t.c.surface)
        .child(div().h_full().w(relative(share)).rounded(px(3.)).bg(if warn { t.c.warn } else { t.c.accent }));
    v_flex()
        .id(id)
        .tooltip(theme::tip(about))
        .relative()
        .w(px(108.))
        .p_1()
        .gap_1()
        .rounded(px(t.r))
        .bg(t.c.raised)
        .text_color(t.c.text)
        .child(div().text_size(px(t.t_note)).text_color(t.c.muted).overflow_hidden().whitespace_nowrap().child(label))
        .child(div().font_family(t.mono).text_size(px(t.t_display_s)).child(duty_pct.map_or(NO_VALUE.to_string(), |d| format!("{d:.0} %"))))
        .child(bar)
        .when(t.bevel.is_some(), |d| d.children(theme::bevel(theme::Frame::Sunken)))
}

/// The boost solenoid's duty as a read-only bar (`[readings] boost_duty`), under the solenoid's
/// display name; `off` (dimmed, `--`, [`crate::gates::NO_READING`]) where the profile maps none.
fn duty_bar(name: Option<&str>, duty_pct: Option<f64>, off: bool, t: &Tokens) -> Stateful<Div> {
    let label = name.unwrap_or("Boost solenoid").to_string();
    let about = if off { glossary::with("dash.Boost solenoid", crate::gates::NO_READING) } else { glossary::text("dash.Boost solenoid").to_string() };
    let d = bar_tile("dash-duty", label, about, duty_pct, None, t);
    theme::probe(if off { d.opacity(theme::DISABLED_ALPHA) } else { d }, "@dash-duty")
}

/// The injector duty bar: the busiest injector's open share of the engine cycle, measured on the
/// engine's injector pins (none without the engine), the bar in the warning colour from
/// [`INJ_DUTY_WARN`].
fn inj_duty_bar(duty_pct: Option<f64>, t: &Tokens) -> Stateful<Div> {
    theme::probe(bar_tile("dash-inj-duty", "Injector duty".into(), glossary::text("dash.Injector duty").to_string(), duty_pct, Some(INJ_DUTY_WARN), t), "@dash-inj-duty")
}

/// What the dials show, from the engine (when it is the vehicle) or the ECU.
pub(crate) struct DashValues {
    pub rpm: Option<f64>,
    pub mph: Option<f64>,
    pub ect: Option<f64>,
    pub vbat: Option<f64>,
    pub afr: Option<f64>,
    pub spark: Option<f64>,
    /// The ECU's commanded advance, and the advance fired when the engine reports it.
    pub spark_readout: String,
    pub load: Option<f64>,
    pub isc: Option<f64>,
    /// Where the tachometer's red zone starts: the strategy's rev limit, else [`TACH_RED`].
    pub red_rpm: Option<f64>,
    /// The ECU's manifold pressure, kPa (`[readings] map`), and whether the engine is charged
    /// (the dial's scale then reaches boost).
    pub map_kpa: Option<f64>,
    pub charged: bool,
    /// The fuel's stoichiometric air-fuel ratio: the engine's, else the strategy's
    /// (`scalar.stoich`). The AFR dial's scale and its rich, stoichiometric and lean zones follow
    /// it; with none the dial has no zones.
    pub stoich: Option<f64>,
}

/// Half the width of the AFR dial's stoichiometric zone, in lambda: within 3 % of
/// stoichiometric (lambda 0.97 to 1.03) the zone is green; below it is rich, above it lean. A
/// display band, the same for every fuel because it is set in lambda, not in AFR.
pub(crate) const STOICH_BAND: f64 = 0.03;

/// The AFR dial's scale (min, max, major, minor) for the stoichiometric ratio `stoich`: about
/// lambda 0.68 to 1.36 in five whole majors, so stoichiometric sits just left of the middle for
/// any fuel (10 to 20 by 2 for petrol at 14.64; 7 to 12 by 1 for E85 at 9.77). With no ratio the
/// 10 to 20 scale.
pub(crate) fn afr_scale(stoich: Option<f64>) -> (f64, f64, f64, f64) {
    match stoich.filter(|k| k.is_finite() && *k > 0.0) {
        Some(k) => {
            let major = (k * 0.136).round().max(1.0);
            let min = (k * 0.68 / major).round() * major;
            (min, min + 5.0 * major, major, major / 4.0)
        }
        None => (10.0, 20.0, 2.0, 0.5),
    }
}

/// The style a row of dials draws with: `st`, or without its LCD windows where a readout of
/// [`ROW_LCD_CHARS`] would not fit one on `g` (the row's dials share a size), so a row never
/// mixes windowed and bare readouts at a window size. A longer readout (the spark pair) still
/// drops its own window.
pub(crate) fn row_style(g: &Gauge, t: &Tokens, st: &DialStyle) -> DialStyle {
    let probe = Gauge { readout: "8".repeat(ROW_LCD_CHARS), ..g.clone() };
    if st.lcd.is_none() || crate::gauge::lcd_pad(&probe.layout(t), g.size / 2.0).is_some() {
        *st
    } else {
        DialStyle { lcd: None, readout: st.numeral, ..*st }
    }
}

/// The readout width a row's LCD windows are sized for: four characters (6999 rpm, 14.2 V).
pub(crate) const ROW_LCD_CHARS: usize = 4;

/// The AFR dial's zones on the scale `min`..`max`: rich, stoichiometric ([`STOICH_BAND`] either
/// side of `stoich`) and lean; none without a ratio.
pub(crate) fn afr_zones(stoich: Option<f64>, min: f64, max: f64) -> Vec<Zone> {
    let Some(k) = stoich.filter(|k| k.is_finite() && *k > 0.0) else { return Vec::new() };
    let (lo, hi) = (k * (1.0 - STOICH_BAND), k * (1.0 + STOICH_BAND));
    vec![Zone { from: min, to: lo, tone: Tone::Rich }, Zone { from: lo, to: hi, tone: Tone::Stoich }, Zone { from: hi, to: max, tone: Tone::Lean }]
}

/// The tachometer's red zone, rpm, where the strategy gives no rev limit.
pub(crate) const TACH_RED: f64 = 6000.0;

/// The tachometer's full scale: 7000 rpm, or the next thousand at least 500 rpm above a red line
/// that leaves less (RUTH's 7000 rpm cut reads on an 8000 rpm dial).
pub(crate) fn tach_max(red: Option<f64>) -> f64 {
    match red {
        Some(r) if r + 500.0 > 7000.0 => ((r + 500.0) / 1000.0).ceil() * 1000.0,
        _ => 7000.0,
    }
}

/// The dashboard body's padding, the centre column's width, the lamp row's height and the gaps
/// between the rows and the dials, px.
const DASH_PAD: f32 = 12.0;
const DASH_CENTRE_W: f32 = 250.0;
pub(crate) const DASH_LAMPS_H: f32 = 24.0;
/// The key row under the lamps: the rotary key (labelled) beside the start-phase strip, px.
pub(crate) const DASH_KEY_H: f32 = 44.0;
const DASH_GAP_BIG: f32 = 16.0;
const DASH_GAP_SMALL: f32 = 12.0;
const DASH_ROW_GAP: f32 = 12.0;
/// How far a cluster look's housing reaches past the dials, px: inside the body's padding and
/// the gap above, so it takes no space.
const HOUSING_OUT: f32 = 8.0;
/// The Instruments tab bar's height, px (the dashboard body is the window less it).
pub(crate) const INS_TABS_H: f32 = 30.0;

/// The centre column's height at most, px, in the type of `t`: the gear line, then its tiles (108
/// px wide, two to a row of the 250 px column: Injector PW, MAF, Target AFR, ACT, then the
/// injector duty and boost solenoid duty bars, so three rows), each a note line over a display
/// line in 4 px padding, a duty tile's 6 px bar and its 4 px gap beneath, 8 px between rows
/// (gap_2) and 4 px between tiles in a row (gap_1).
#[cfg(test)]
pub(crate) fn centre_h(t: &Tokens) -> f32 {
    let line = |px: f32| px * 1.25;
    let tile = 8.0 + line(t.t_note) + line(t.t_display_s) + 6.0 + 4.0;
    line(t.t_display_xl) + 8.0 + 3.0 * tile + 2.0 * 4.0
}

/// The strategy's own crank / underspeed / run state, from its flags (not the engine model's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EcuMode {
    Crank,
    Underspeed,
    Run,
}

/// The ECU's mode from its readings: Crank while its cranking flag is set, Underspeed while only
/// its underspeed flag is set, Run when neither is set and it sees the engine turning. `None`
/// with no dashboard profile, or with the engine stopped.
fn ecu_mode(r: Option<&DashboardReadings>) -> Option<EcuMode> {
    let r = r?;
    if r.cranking {
        Some(EcuMode::Crank)
    } else if r.underspeed {
        Some(EcuMode::Underspeed)
    } else if r.rpm > 0.0 {
        Some(EcuMode::Run)
    } else {
        None
    }
}

/// The dial diameters for a dashboard body `w` x `h` px (less the lamp row and the key row): the
/// tachometer and speedometer, and the seven small dials. The small dials share the width; the large ones take what is left of the
/// height, at most 1.8 times a small one.
pub(crate) fn dial_sizes(w: f32, h: f32) -> (f32, f32) {
    let inner = w - 2.0 * DASH_PAD;
    let small_w = (inner - 6.0 * DASH_GAP_SMALL) / SMALL_DIALS as f32;
    let big_w = (inner - DASH_CENTRE_W - 2.0 * DASH_GAP_BIG) / 2.0;
    let avail_h = h - 2.0 * DASH_PAD - DASH_LAMPS_H - DASH_KEY_H - 3.0 * DASH_ROW_GAP;
    let small = small_w.min(avail_h * 0.38).clamp(110.0, 200.0).floor();
    let big = big_w.min(avail_h - small).min(small * 1.8).clamp(180.0, 360.0).floor();
    (big, small)
}

/// The small dials' count: ECT, battery, AFR, spark, load, ISC and MAP.
pub(crate) const SMALL_DIALS: usize = 7;

/// The MAP dial's index among the small dials.
pub(crate) const MAP_DIAL: usize = 6;

/// The MAP dial's label and scale (min, max, major, minor) in `unit` ("kPa" or "inHg"): to
/// 125 kPa for a naturally aspirated engine, to 300 kPa for a charged one; five majors, as the
/// other small dials, which keeps the numerals clear of the caption.
pub(crate) fn map_scale(unit: &str, charged: bool) -> (&'static str, (f64, f64, f64, f64)) {
    match (unit == "kPa", charged) {
        (true, false) => ("MAP kPa", (0.0, 125.0, 25.0, 5.0)),
        (true, true) => ("MAP kPa", (0.0, 300.0, 60.0, 20.0)),
        (false, false) => ("MAP inHg", (0.0, 35.0, 7.0, 1.0)),
        (false, true) => ("MAP inHg", (0.0, 90.0, 18.0, 6.0)),
    }
}

/// The dashboard's dials: the tachometer and speedometer (`big`), then ECT, battery, AFR,
/// spark, load, ISC and MAP (`small`).
pub(crate) fn dash_gauges(v: &DashValues, big: f32, small: f32) -> (Gauge, Gauge, [Gauge; SMALL_DIALS]) {
    let fmt = |x: Option<f64>, f: &dyn Fn(f64) -> String| x.map_or(NO_VALUE.to_string(), f);
    let dial = |label: &'static str, (min, max, major, minor): (f64, f64, f64, f64), red_from: Option<f64>, red_low: bool, value: Option<f64>, readout: String| Gauge {
        label,
        min,
        max,
        major,
        minor,
        label_div: 1.0,
        red_from,
        red_low,
        zones: Vec::new(),
        value,
        readout,
        size: small,
        large: false,
    };
    let tach = Gauge { label: "RPM × 1000", min: 0.0, max: tach_max(v.red_rpm), major: 1000.0, minor: 250.0, label_div: 1000.0, red_from: Some(v.red_rpm.unwrap_or(TACH_RED)), red_low: false, zones: Vec::new(), value: v.rpm, readout: fmt(v.rpm, &|x| fixed(x, 0)), size: big, large: true };
    // Speed and ECT in the user's units (View > Units); the scales follow.
    let (sc, tc) = (units::speed_mph(), units::temp_f());
    let metric_speed = sc.unit != "mph";
    let mph = v.mph.map(|x| sc.apply(x));
    let (speed_label, speed_max, speed_major, speed_minor) = if metric_speed { ("km/h", 240.0, 40.0, 10.0) } else { ("mph", 140.0, 20.0, 5.0) };
    let speedo = Gauge { label: speed_label, min: 0.0, max: speed_max, major: speed_major, minor: speed_minor, label_div: 1.0, red_from: None, red_low: false, zones: Vec::new(), value: mph, readout: fmt(mph, &|x| fixed(x, 0)), size: big, large: true };
    let ect = v.ect.map(|x| tc.apply(x));
    let (ect_label, ect_scale, ect_red) = if tc.unit == "°C" { ("ECT °C", ECT_SCALE_C, 110.0) } else { ("ECT °F", ECT_SCALE, 230.0) };
    let small_dials = [
        // A cold start reads inside the scale: -40 °F (-40 °C) up.
        dial(ect_label, ect_scale, Some(ect_red), false, ect, fmt(ect, &|x| fixed(x, 0))),
        dial("Battery V", (8.0, 18.0, 2.0, 0.5), Some(11.0), true, v.vbat, fmt(v.vbat, &|x| fixed(x, 1))),
        // Rich, stoichiometric and lean zones about the fuel's own ratio, in place of a red zone.
        {
            let scale = afr_scale(v.stoich);
            Gauge { zones: afr_zones(v.stoich, scale.0, scale.1), ..dial("AFR", scale, None, false, v.afr, fmt(v.afr, &|x| fixed(x, 1))) }
        },
        dial("Spark °BTDC", (0.0, 50.0, 10.0, 2.0), None, false, v.spark, v.spark_readout.clone()),
        dial("Load %", (0.0, 100.0, 20.0, 5.0), None, false, v.load, fmt(v.load, &|x| fixed(x, 0))),
        dial("ISC %", (0.0, 100.0, 20.0, 5.0), None, false, v.isc, fmt(v.isc, &|x| fixed(x, 0))),
        // The ECU's own MAP in the user's pressure unit (View > Units).
        {
            let pc = units::pressure_kpa();
            let map = v.map_kpa.map(|x| pc.apply(x));
            let (label, scale) = map_scale(&pc.unit, v.charged);
            dial(label, scale, None, false, map, fmt(map, &|x| fixed(x, 1)))
        },
    ];
    (tach, speedo, small_dials)
}

/// The ECT dial: min, max, major and minor step, °F.
pub(crate) const ECT_SCALE: (f64, f64, f64, f64) = (-40.0, 260.0, 60.0, 20.0);
/// The ECT dial in °C.
pub(crate) const ECT_SCALE_C: (f64, f64, f64, f64) = (-40.0, 140.0, 40.0, 10.0);

impl Instruments {
    fn render_dash(&self, s: &Snap, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let c = t.c;
        let e = s.engine.as_ref();
        let r = s.module.as_ref();
        let fmt = |v: Option<f64>, f: &dyn Fn(f64) -> String| v.map_or(NO_VALUE.to_string(), f);
        let values = DashValues {
            rpm: e.map(|e| e.rpm).or(r.map(|r| r.rpm)),
            mph: e.map(|e| e.mph),
            ect: e.map(|e| e.ect_f).or(r.map(|r| r.ect_f)),
            vbat: e.map(|e| e.vbat).or(r.map(|r| r.vbat)),
            afr: e.filter(|e| e.lambda > 0.0).map(|e| e.lambda * e.stoich),
            spark: r.map(|r| r.spark_adv),
            spark_readout: spark_readout(r.map(|r| r.spark_adv), e.and_then(|e| e.fired_adv)),
            load: r.map(|r| r.load * 100.0),
            isc: e.map(|e| e.isc * 100.0),
            red_rpm: s.rev_limit,
            map_kpa: r.and_then(|r| r.map_inhg).map(|m| m * units::KPA_PER_INHG),
            charged: e.is_some_and(|e| e.charged),
            stoich: e.map(|e| e.stoich).filter(|k| *k > 0.0).or(s.stoich),
        };
        let dash_on = s.dash_gate.is_ok();
        let (map_off, duty_off) = boost_off(dash_on, r);
        let body = self.body_size(window);
        let (big, small) = dial_sizes(f32::from(body.width), f32::from(body.height));
        let (tach, speedo, gauges) = dash_gauges(&values, big, small);
        // The cluster look (View > Cluster): the dials, the centre column and the housing behind
        // them. Standard is the theme's own.
        let look = crate::cluster::look(crate::cluster::kind(), t);
        let (lt, st) = (&look.tokens, &look.dial);
        let off = look.off.as_ref().unwrap_or(lt);
        let (big_st, small_st) = (row_style(&tach, lt, st), row_style(&gauges[0], lt, st));
        let (gear_text, gear_muted) = look.housing.map_or((c.text, c.muted), |h| (h.text, h.muted));
        let gear = e.map_or(NO_VALUE.to_string(), |e| e.gear.clone());
        // One lamp row across the top, each lamp's definition in its tooltip.
        let lit = [
            (s.mil == Some(true), theme::Role::Warn),
            (r.is_some_and(|r| r.closed_loop), theme::Role::Ok),
            (r.is_some_and(|r| r.fuel_in_sync), theme::Role::Ok),
            (ecu_mode(r) == Some(EcuMode::Crank), theme::Role::Warn),
            (ecu_mode(r) == Some(EcuMode::Underspeed), theme::Role::Warn),
            (ecu_mode(r) == Some(EcuMode::Run), theme::Role::Ok),
            (e.is_some_and(|e| e.stalled), theme::Role::Error),
            (e.is_some_and(|e| e.ign_los), theme::Role::Error),
            (s.sti, theme::Role::Info),
            (e.is_some_and(|e| e.hold), theme::Role::Info),
            (s.hlos, theme::Role::Error),
        ];
        let lamps = h_flex().w_full().h(px(DASH_LAMPS_H)).flex_none().justify_center().gap_1().children(DASH_LAMPS.iter().zip(lit).enumerate().map(|(i, (&label, (on, role)))| {
            // A lamp with no source (CHECK ENGINE with no lamp output, a role the profile leaves
            // out): disabled, the reason in its tooltip.
            // Eleven pills since V4e's HLOS: 6 px a side, so the row fits the window's least
            // width (900 px).
            let pill = match s.lamp_off[i] {
                Some(why) => theme::indicator_pill(label, false, role).px_1p5().opacity(theme::DISABLED_ALPHA).id(("dash-lamp", i)).tooltip(theme::tip(glossary::with(&format!("lamp.{label}"), why))),
                None => theme::indicator_pill(label, on, role).px_1p5().id(("dash-lamp", i)).tooltip(theme::tip(glossary::text(&format!("lamp.{label}")))),
            };
            // The tooltip shots rest on the first lamp and on SEQUENTIAL.
            match label {
                "CHECK ENGINE" => theme::probe(pill, "@dash-lamp").into_any_element(),
                "SEQUENTIAL" => theme::probe(pill, "@dash-sequential").into_any_element(),
                _ => pill.into_any_element(),
            }
        }));
        let clutch = e.and_then(|e| e.slip.clone());
        // The tachometer: round, or a strip that arcs round the gear and runs along the top over
        // the centre column.
        let tach_el = if look.strip {
            let about = glossary::text(&format!("dial.{}", tach.label));
            let font: SharedString = st.readout_font.unwrap_or(t.mono).into();
            let pod_gear = v_flex()
                .id("dash-gear")
                .tooltip(theme::gloss("dash.GEAR"))
                .items_center()
                .child(div().text_size(px(t.t_note)).text_color(st.caption).child("GEAR"))
                .child(div().font_family(font).font_weight(FontWeight::MEDIUM).text_size(px(t.t_display_xl)).line_height(px(t.t_display_xl * 1.1)).text_color(gear_text).child(gear.clone()))
                .when_some(clutch.clone(), |d, c| d.child(div().font_family(t.mono).text_size(px(t.t_note)).text_color(st.caption).child(c)))
                .into_any_element();
            tach.clone().render_strip(lt, &big_st, big + DASH_GAP_BIG + DASH_CENTRE_W, pod_gear).id(("dial", 6usize)).tooltip(theme::tip(about))
        } else {
            dial(tach.clone(), 6, lt, &big_st)
        };
        let centre = v_flex()
            .w(px(DASH_CENTRE_W))
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                // With a strip tachometer the gear reads in its pod; the row keeps its place.
                h_flex()
                    .id(if look.strip { "dash-gear-place" } else { "dash-gear" })
                    .when(!look.strip, |d| d.tooltip(theme::gloss("dash.GEAR")))
                    .when(look.strip, |d| d.opacity(0.))
                    .gap_2()
                    .items_end()
                    .child(div().text_size(px(t.t_note)).text_color(gear_muted).child("GEAR"))
                    .child(div().font_family(t.mono).text_size(px(t.t_display_xl)).text_color(gear_text).child(gear.clone()))
                    .when_some(clutch.clone(), |d, c| d.child(div().font_family(t.mono).text_size(px(t.t_note)).text_color(gear_muted).child(c))),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_1()
                    .child(readout("Injector PW", fmt(r.map(|r| r.pw_ms), &|v| format!("{v:.2} ms")), lt))
                    .child(readout("MAF", s.module_maf.as_ref().map_or(NO_VALUE.to_string(), |(v, u)| units::for_unit(u).show(*v, 1).trim_end().to_string()), lt))
                    .child(match target_afr(r.map(|r| r.lambse1), s.stoich) {
                        Ok(v) => readout("Target AFR", fmt(v, &|v| format!("{v:.2}")), lt),
                        Err(why) => readout_off("Target AFR", why, off),
                    })
                    .child(readout("ACT", fmt(r.map(|r| r.act_f), &|v| units::temp_f().show(v, 0)), lt))
                    .child(inj_duty_bar(e.map(|e| e.inj_duty * 100.0), lt))
                    .child(duty_bar(s.solenoid.as_deref(), r.and_then(|r| r.boost_duty), duty_off.is_some(), if duty_off.is_some() { off } else { lt })),
            );
        v_flex()
            .id("dash")
            .size_full()
            .overflow_y_scroll()
            .p(px(DASH_PAD))
            .gap(px(DASH_ROW_GAP))
            .items_center()
            .bg(c.bg)
            .child(theme::probe(lamps, "dash-lamps"))
            .child(theme::probe(self.render_key_row(s, cx), "dash-key-row"))
            .child(
                // The cluster: the large dials with the centre column, then the small dials, on
                // the look's housing (a backdrop that takes no space, so every look lays out the
                // same).
                v_flex()
                    .relative()
                    .items_center()
                    .gap(px(DASH_ROW_GAP))
                    .when_some(look.housing, |d, h| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(-HOUSING_OUT))
                                .bottom(px(-HOUSING_OUT))
                                .left(px(-HOUSING_OUT))
                                .right(px(-HOUSING_OUT))
                                .rounded(px(18.))
                                .bg(linear_gradient(180., linear_color_stop(h.top, 0.), linear_color_stop(h.bg, 1.)))
                                .border_1()
                                .border_color(h.edge),
                        )
                    })
                    .child(h_flex().gap(px(DASH_GAP_BIG)).items_center().child(tach_el).child(centre).child(dial(speedo, 7, lt, &big_st)))
                    .child(h_flex().gap(px(DASH_GAP_SMALL)).children(gauges.into_iter().enumerate().map(|(i, g)| match map_off.filter(|_| i == MAP_DIAL) {
                        Some(why) => dial_off(g, i, why, lt, &small_st),
                        None => {
                            let faulted = DIAL_SIGNALS[i].iter().any(|n| s.faulted.iter().any(|f| f == n));
                            theme::probe(dial(g, i, lt, &small_st), if i == MAP_DIAL { "@dash-map" } else { "dash-dial" }).relative().when(faulted, |d| d.child(fault_badge(i)))
                        }
                    }))),
            )
    }
}

impl Instruments {
    /// The key row under the lamps: the rotary key (labelled) and its VPWR lamp, then the
    /// start-phase strip: the chips and the region, and under them the detail line and the badges.
    /// The key acts on the main window's machine; Start is held while the pointer is down on it.
    // Gate: CONSUMERS[phase] "ui phase strip" (the snapshot's strip; Estimated without it).
    fn render_key_row(&self, s: &Snap, cx: &mut Context<Self>) -> Div {
        let key = key_switch::rotary(
            s.key,
            s.module_on,
            key_switch::ROTARY_DASH,
            s.key_gates,
            s.locked,
            cx.listener(|this, p: &KeyPosition, window, cx| {
                let p = *p;
                this.on_app(cx, |a, _| a.set_key(p));
                window.focus(&this.focus, cx);
            }),
            cx.listener(|this, down: &bool, window, cx| {
                if *down {
                    this.on_app(cx, |a, _| a.starter_press(Press::Pointer));
                    window.focus(&this.focus, cx);
                } else {
                    this.on_app(cx, |a, _| {
                        a.starter_let(Let::PointerUp);
                    });
                }
            }),
        );
        let strip = s.phase.as_ref().map(|m| {
            v_flex()
                .flex_none()
                .gap_1()
                .child(phase_strip::chips(m, "dash-chip"))
                .child(h_flex().gap_3().child(phase_strip::detail(m, "dash-detail")).child(phase_strip::badges(m, "dash-badge")))
        });
        h_flex().w_full().h(px(DASH_KEY_H)).flex_none().justify_center().items_start().gap_3().child(theme::probe(key, "@dash-key")).children(strip)
    }
}

// --------------------------------------------------------------------------- scan tool

/// What a scan-tool button does.
type ScanAction = Box<dyn Fn(&mut Instruments, &mut Window, &mut Context<Instruments>)>;

impl Instruments {
    /// Starts a scan-tool job on the main window's machine; a refusal goes to the note line.
    fn scan(&mut self, req: eec_emu::session::ScanRequest, cx: &mut Context<Self>) {
        let mut err = None;
        self.on_app(cx, |a, _| {
            if let Err(e) = a.machine.scan_start(req) {
                err = Some(crate::scan_tool::error_text(&e));
            }
        });
        self.scan_note = err;
    }

    /// The Scan tool tab: the link line, the segments, and the segment's body.
    fn render_scan(&mut self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        use crate::gates::scan_gate;
        use crate::scan_tool::{self as st, link_label};
        use eec_emu::session::{CodeClass, LinkKind, ScanOp, ScanRequest, ScanResult, ScanState, SelfTestKind};
        let t = theme::tok();
        let sc = &s.scan;
        // Another image: what the tool read of the last one goes.
        if self.scan_loads != sc.loads {
            self.scan_loads = sc.loads;
            self.scan_kind = None;
            self.scan_codes.clear();
            self.scan_freeze.clear();
            self.scan_reply.clear();
            self.scan_note = None;
            self.scan_test = None;
            self.scan_confirm = false;
            // A strategy whose only link is the self-test connector opens on Self-test, where its
            // tests are.
            if !sc.links.is_empty() && sc.links.iter().all(|o| o.kind == LinkKind::SelfTest) {
                self.scan_seg = 2;
            }
        }
        // Keep what the last jobs gave, for their segments.
        match &sc.state {
            ScanState::Done(ScanResult::Codes(c)) => self.scan_codes = c.clone(),
            ScanState::Done(ScanResult::Cleared) => self.scan_codes.clear(),
            ScanState::Done(ScanResult::FreezeFrame { values, .. }) => self.scan_freeze = values.clone(),
            ScanState::Done(ScanResult::SelfTest { codes }) => self.scan_test = Some(codes.clone()),
            ScanState::Done(ScanResult::Raw(r)) => {
                self.scan_reply = match r {
                    eec_emu::session::RawReply::Scp { answers, .. } => answers.iter().map(|a| format!("{:6.1} ms  {}", a.after_s * 1000.0, a.frame.data().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "))).collect(),
                    eec_emu::session::RawReply::Dcl(c) => vec![format!("Received {}  Executing {}", c.received_echo().map_or(NO_VALUE.into(), |e| format!("{e:02X}")), c.executing_echo().map_or(NO_VALUE.into(), |e| format!("{e:02X}")))],
                }
            }
            _ => {}
        }
        let plugged = sc.link.is_some();
        let connected = sc.link.is_some_and(|l| l.1);
        let kind = sc.link.map(|l| l.0).or(self.scan_kind).or(sc.links.first().map(|o| o.kind));
        let offer = kind.and_then(|k| sc.offer(k));
        let busy = matches!(sc.state, ScanState::Busy { .. });
        let gate = |op: ScanOp| -> Result<(), &'static str> {
            if busy {
                return Err("Busy");
            }
            scan_gate(op, offer, plugged, connected, sc.powered)
        };
        let codes_gate = |class: CodeClass| gate(ScanOp::Codes).and(offer.map_or(Ok(()), |o| o.offers_codes(class).map_err(crate::gates::scan_refusal)));
        let button = |id: &'static str, label: &'static str, ok: Result<(), &'static str>, on: ScanAction, cx: &mut Context<Self>| {
            let about = glossary::with(&format!("scan.{label}"), ok.err().unwrap_or(""));
            div().id(id).flex_none().tooltip(theme::tip(about)).child(theme::button(
                Button::new(id).xsmall().label(label).tab_stop(false).disabled(ok.is_err()).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    on(this, window, cx);
                    window.focus(&this.focus, cx);
                    cx.notify();
                })),
                false,
            ))
        };
        // The link line: the links (fixed once connected), Connect or Disconnect, the status.
        let links: Vec<LinkKind> = sc.links.iter().map(|o| o.kind).collect();
        let selector = (links.len() > 1).then(|| {
            let items = links.iter().map(|&k| theme::Segment::new(link_label(k)).about(glossary::text(&format!("scan.{}", link_label(k))))).collect();
            let keys = links.clone();
            theme::segmented("scan-link", items, kind.and_then(|k| links.iter().position(|&x| x == k)), !connected && !busy, 72.0, cx.listener(move |this, i: &usize, _, cx| {
                this.scan_kind = keys.get(*i).copied();
                cx.notify();
            }))
        });
        let single = (links.len() == 1).then(|| div().id("scan-link-one").font_weight(FontWeight::SEMIBOLD).child(link_label(links[0])).tooltip(theme::gloss(&format!("scan.{}", link_label(links[0])))));
        // Connect until connected; Disconnect while plugged in (connected or not).
        let k = kind;
        let connect = (!connected).then(|| {
            button("scan-connect", "Connect", gate(ScanOp::Connect), Box::new(move |this, _, cx| {
                if let Some(k) = k {
                    this.scan(ScanRequest::Connect(k), cx);
                }
            }), cx)
        });
        let disconnect = plugged.then(|| button("scan-disconnect", "Disconnect", gate(ScanOp::Disconnect), Box::new(|this, _, cx| this.scan(ScanRequest::Disconnect, cx)), cx));
        let status = match (&sc.state, connected) {
            (ScanState::Busy { since_s, .. }, _) => format!("Busy {since_s:.1} s"),
            (_, true) => "Connected".to_string(),
            (_, false) if !sc.powered => st::UNPOWERED_TEXT.to_string(),
            _ => "Not connected".to_string(),
        };
        let line = h_flex().gap_3().items_center().children(selector).children(single).children(connect).children(disconnect).child(div().text_color(theme::muted()).child(status));
        // The segments.
        let segs = theme::segmented(
            "scan-seg",
            st::SEGMENTS.iter().map(|l| theme::Segment::new(*l).about(glossary::text(&format!("scan.{l}")))).collect(),
            Some(self.scan_seg),
            true,
            84.0,
            cx.listener(|this, i: &usize, _, cx| {
                this.scan_seg = *i;
                cx.notify();
            }),
        );
        let note = |text: String| div().text_size(px(t.t_note)).text_color(theme::muted()).child(text);
        let mut body = v_flex().gap_1().w_full();
        if kind == Some(LinkKind::SelfTest) && self.scan_seg != 2 && self.scan_seg != 3 {
            body = body.child(note(st::FLASH_ONLY.into()));
        }
        match self.scan_seg {
            0 => {
                let streaming = busy && matches!(sc.state, ScanState::Busy { op: ScanOp::Live, .. });
                let read = button("scan-read", "Read", gate(ScanOp::Live), Box::new(|this, _, cx| this.scan(ScanRequest::Live { pids: Vec::new(), repeat: false }, cx)), cx);
                let stream = if streaming {
                    button("scan-stop", "Stop", Ok(()), Box::new(|this, _, cx| this.scan(ScanRequest::Stop, cx)), cx)
                } else {
                    button("scan-stream", "Stream", gate(ScanOp::Live), Box::new(|this, _, cx| this.scan(ScanRequest::Live { pids: Vec::new(), repeat: true }, cx)), cx)
                };
                body = body.child(h_flex().gap_2().child(read).child(stream));
                body = body.child(value_table("scan-live", &sc.live));
            }
            1 => {
                let codes = |class: CodeClass| Box::new(move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| this.scan(ScanRequest::Codes(class), cx));
                body = body.child(
                    h_flex()
                        .gap_2()
                        .child(button("scan-stored", "Stored", codes_gate(CodeClass::Stored), codes(CodeClass::Stored), cx))
                        .child(button("scan-pending", "Pending", codes_gate(CodeClass::Pending), codes(CodeClass::Pending), cx))
                        .children((!self.scan_confirm).then(|| button("scan-clear", "Clear", gate(ScanOp::Clear), Box::new(|this, _, _| this.scan_confirm = true), cx)))
                        .child(button("scan-freeze", "Freeze frame", gate(ScanOp::FreezeFrame), Box::new(|this, _, cx| this.scan(ScanRequest::FreezeFrame, cx)), cx)),
                );
                if self.scan_confirm {
                    body = body.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child("Clear the stored codes?")
                            .child(button("scan-clear-yes", "Clear", gate(ScanOp::Clear), Box::new(|this, _, cx| {
                                this.scan_confirm = false;
                                this.scan(ScanRequest::Clear, cx);
                            }), cx))
                            .child(button("scan-clear-no", "Cancel", Ok(()), Box::new(|this, _, _| this.scan_confirm = false), cx)),
                    );
                }
                if self.scan_codes.is_empty() {
                    body = body.child(note("None".into()));
                }
                for (i, c) in self.scan_codes.iter().enumerate() {
                    let class = if c.class == CodeClass::Stored { "Stored" } else { "Pending" };
                    body = body.child(
                        h_flex()
                            .id(("scan-code", i))
                            .gap_3()
                            .child(div().w(px(56.)).flex_none().font_family(t.mono).child(c.code.clone()))
                            .child(div().flex_1().min_w_0().child(c.text.as_ref().map_or(String::new(), |x| x.text.to_string())))
                            .child(div().flex_none().text_color(theme::muted()).child(class))
                            .tooltip(theme::gloss(&format!("scan.{class}"))),
                    );
                }
                if !self.scan_freeze.is_empty() {
                    body = body.child(div().pt_2().font_weight(FontWeight::SEMIBOLD).child("Freeze frame")).child(value_table("scan-freeze", &self.scan_freeze));
                }
            }
            2 => {
                let sto = kind == Some(LinkKind::SelfTest);
                let test = |k: SelfTestKind, file: &'static str| -> ScanAction {
                    Box::new(move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                        if sto {
                            this.on_app(cx, |a, _| {
                                if let Some(r) = crate::routines::builtin_file(file).and_then(|(_, t)| eec_emu::routine::parse(t).ok()) {
                                    a.start_routine(r);
                                }
                            });
                        } else {
                            this.scan(ScanRequest::SelfTest(k), cx);
                            // The engine-running test asks for switches: the operator works
                            // them while it runs, as the tool's prompt says.
                            if k == SelfTestKind::Koer {
                                this.on_app(cx, |a, _| {
                                    if !a.machine.koer_switches().is_empty() {
                                        if let Some(r) = crate::routines::builtin_file("koer-switches.routine").and_then(|(_, t)| eec_emu::routine::parse(t).ok()) {
                                            a.start_routine(r);
                                        }
                                    }
                                });
                            }
                        }
                    })
                };
                // On the connector the tests are the session's routines: none while one runs.
                let lock = if sto && s.locked { Err(crate::key_switch::ROUTINE_RUNNING) } else { Ok(()) };
                let (g_koeo, g_koer) = if sto { (s.flash.koeo.and(gate(ScanOp::SelfTest)), s.flash.koer.and(gate(ScanOp::SelfTest))) } else { (gate(ScanOp::SelfTest), gate(ScanOp::SelfTest)) };
                let (g_koeo, g_koer) = (lock.and(g_koeo), lock.and(g_koer));
                body = body.child(h_flex().gap_2().child(button("scan-koeo", "Run KOEO", g_koeo, test(SelfTestKind::Koeo, "koeo.routine"), cx)).child(button("scan-koer", "Run KOER", g_koer, test(SelfTestKind::Koer, "koer.routine"), cx)));
                if sto {
                    body = body.children(s.flash.test.as_ref().map(|t| test_line(t, "scan-test-cancel", cx)));
                    body = body.children(flash_rows(&s.flash));
                } else {
                    match &self.scan_test {
                        None => body = body.child(note("None".into())),
                        Some(c) if c.is_empty() => body = body.child(div().child("Pass")),
                        Some(c) => {
                            for (i, c) in c.iter().enumerate() {
                                body = body.child(
                                    h_flex()
                                        .id(("scan-test", i))
                                        .gap_3()
                                        .child(div().w(px(56.)).flex_none().font_family(t.mono).child(c.code.clone()))
                                        .child(div().flex_1().min_w_0().child(c.text.as_ref().map_or(String::new(), |x| x.text.to_string()))),
                                );
                            }
                        }
                    }
                }
            }
            3 => {
                if sc.frames.is_empty() {
                    body = body.child(note("None".into()));
                }
                for (i, f) in sc.frames.iter().enumerate() {
                    body = body.child(div().id(("scan-frame", i)).font_family(t.mono).text_size(px(t.t_note)).whitespace_nowrap().child(f.clone()));
                }
            }
            _ => {
                let dcl = kind == Some(LinkKind::Dcl);
                let target = (!dcl).then(|| {
                    theme::segmented(
                        "scan-target",
                        ["Functional", "Physical"].iter().map(|l| theme::Segment::new(*l).about(glossary::text(&format!("scan.{l}")))).collect(),
                        Some(usize::from(self.scan_physical)),
                        !busy,
                        72.0,
                        cx.listener(|this, i: &usize, _, cx| {
                            this.scan_physical = *i == 1;
                            cx.notify();
                        }),
                    )
                });
                let field = div().w(px(200.)).flex_none().child(gpui_kit::component::input::Input::new(&self.scan_raw).xsmall().font_family(t.mono));
                let send = button("scan-send", "Send", gate(ScanOp::Raw), Box::new(move |this, _, cx| {
                    let text = this.scan_raw.read(cx).value().to_string();
                    match st::raw_request(&text, dcl, this.scan_physical) {
                        Some(r) => this.scan(ScanRequest::Raw(r), cx),
                        None => this.scan_note = Some(st::INVALID_REQUEST.into()),
                    }
                }), cx);
                body = body.child(h_flex().gap_2().items_center().children(target).child(field).child(send));
                for (i, l) in self.scan_reply.iter().enumerate() {
                    body = body.child(div().id(("scan-reply", i)).font_family(t.mono).child(l.clone()));
                }
            }
        }
        let failed = match &sc.state {
            ScanState::Failed(e) => Some(st::error_text(e)),
            _ => None,
        };
        let warn = failed.or(self.scan_note.clone()).map(|e| div().text_size(px(t.t_note)).text_color(t.c.warn).child(e));
        v_flex().id("scan-tool").size_full().p_3().gap_2().overflow_y_scroll().child(line).child(h_flex().child(segs)).children(warn).child(body)
    }
}

/// The Flash codes tab's labels (their glossary keys).
#[cfg(test)]
pub(crate) const FLASH_LABELS: [&str; 4] = ["CHECK ENGINE", "Counting", "Run KOEO", "Run KOER"];

/// The latest fast and slow code blocks, each code with its description.
fn flash_rows(f: &FlashSnap) -> Vec<Div> {
    let text = |c: &str| f.texts.iter().find(|(k, _)| k == c).map(|(_, t)| t.clone());
    if f.blocks.is_empty() {
        return vec![div().text_size(px(theme::tok().t_note)).text_color(theme::muted()).child("None")];
    }
    let heading = div().pt_1().font_weight(FontWeight::SEMIBOLD).child("Codes the ECU sent");
    std::iter::once(heading).chain(f.blocks.iter().map(|(label, b)| crate::panels::periph::code_row(label, b, &text))).collect()
}

/// The self-test routine's line: while it runs, its name, the time since it started, what it is
/// doing and a Cancel button; after, how it ended.
fn test_line(t: &TestView, id: &'static str, cx: &mut Context<Instruments>) -> Div {
    let tok = theme::tok();
    if t.running {
        let cancel = div().id(id).flex_none().tooltip(theme::gloss("scan.Cancel")).child(theme::button(
            Button::new(id).xsmall().label("Cancel").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.on_app(cx, |a, _| a.cancel_routine("Stopped"));
                window.focus(&this.focus, cx);
                cx.notify();
            })),
            false,
        ));
        h_flex()
            .gap_3()
            .items_center()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Running {}", t.name)))
            .child(div().font_family(tok.mono).child(format!("{:.0} s", t.elapsed_s)))
            .child(div().flex_1().min_w_0().text_color(theme::muted()).whitespace_nowrap().overflow_hidden().child(t.step.clone()))
            .child(cancel)
    } else {
        let outcome = match (&t.aborted, t.failed) {
            (Some(why), _) => format!("{} stopped: {why}", t.name),
            (None, 0) => format!("{} finished in {:.0} s: {} checks passed", t.name, t.elapsed_s, t.passed),
            (None, n) => format!("{} finished in {:.0} s: {} checks passed, {n} failed", t.name, t.elapsed_s, t.passed),
        };
        let warn: Hsla = tok.c.error.into();
        v_flex()
            .gap_1()
            .child(div().text_color(if t.failed > 0 || t.aborted.is_some() { warn } else { theme::muted() }).child(outcome))
            .children(t.failures.iter().map(|f| div().pl_3().text_color(warn).child(format!("Failed: {f}"))))
    }
}

impl Instruments {
    /// The Flash codes tab (owner, 2026-11-28): the self-test output as the CHECK ENGINE lamp
    /// flashes it, the pulses of the digit being flashed, Run KOEO and Run KOER (the session's
    /// self-test routines, as the Codes pane runs them), and the codes decoded, each with its
    /// description.
    fn render_flash(&mut self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = &s.flash;
        let run = |id: &'static str, label: &'static str, file: &'static str, ok: Result<(), &'static str>, cx: &mut Context<Self>| {
            div().id(id).flex_none().tooltip(theme::tip(glossary::with(&format!("flash.{label}"), ok.err().unwrap_or("")))).child(theme::button(
                Button::new(id).xsmall().label(label).tab_stop(false).disabled(ok.is_err() || s.locked).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.on_app(cx, |a, _| {
                        if let Some(r) = crate::routines::builtin_file(file).and_then(|(_, t)| eec_emu::routine::parse(t).ok()) {
                            a.start_routine(r);
                        }
                    });
                    window.focus(&this.focus, cx);
                })),
                false,
            ))
        };
        let lamp = div().id("flash-lamp").child(theme::indicator_sized("CHECK ENGINE", f.lit.unwrap_or(false), theme::Role::Warn, theme::MIL_DOT * 2.0)).tooltip(theme::gloss("flash.CHECK ENGINE"));
        let counting = div().id("flash-count").font_family(theme::tok().mono).child(match f.counting {
            Some(n) => format!("Counting {n}"),
            None => NO_VALUE.to_string(),
        }).tooltip(theme::gloss("flash.Counting"));
        v_flex()
            .id("flash-codes")
            .size_full()
            .p_3()
            .gap_3()
            .overflow_y_scroll()
            .child(h_flex().gap_4().items_center().child(lamp).child(counting))
            .child(h_flex().gap_2().child(run("flash-koeo", "Run KOEO", "koeo.routine", f.koeo, cx)).child(run("flash-koer", "Run KOER", "koer.routine", f.koer, cx)))
            .children(f.test.as_ref().map(|t| test_line(t, "flash-cancel", cx)))
            .children(flash_rows(f))
    }
}

/// Live or freeze-frame values: PID, name, value.
fn value_table(id: &'static str, values: &[eec_emu::session::LiveValue]) -> Div {
    let t = theme::tok();
    if values.is_empty() {
        return div().text_size(px(t.t_note)).text_color(theme::muted()).child("None");
    }
    v_flex().children(values.iter().enumerate().map(|(i, v)| {
        let (pid, name, value) = crate::scan_tool::value_row(v);
        h_flex()
            .id((id, i))
            .gap_3()
            .when(!name.is_empty(), |d| d.tooltip(theme::tip(name.clone())))
            .child(div().w(px(24.)).flex_none().font_family(t.mono).text_color(theme::muted()).child(pid))
            .child(div().w(px(360.)).flex_none().whitespace_nowrap().overflow_hidden().child(name))
            .child(div().flex_1().min_w_0().font_family(t.mono).child(value))
    }))
}

// ----------------------------------------------------------------------------- tables

/// A row of the Tables or Curves list; `mono` for a row that is an address and numbers.
fn list_item(id: (&'static str, usize), text: String, mono: bool, badge: Option<(&'static str, Rgba, Option<SharedString>)>, selected: bool) -> Stateful<Div> {
    let t = theme::tok();
    let (sel_bg, sel_fg, hover_bg) = (t.c.selected, t.c.on_selected, t.c.hover);
    div()
        .id(id)
        .px_1()
        .py(px(2.))
        .rounded(px(t.r))
        .cursor_pointer()
        .hover(|s| s.bg(hover_bg))
        .active(|s| s.bg(sel_bg))
        .when(selected, |d| theme::probe(d.bg(sel_bg).text_color(sel_fg), "@list-sel"))
        .child(
            h_flex()
                .gap_1()
                .when_some(badge, |d, (b, c, tip)| {
                    d.child(
                        div()
                            .id(ElementId::NamedInteger(format!("{}-badge", id.0).into(), id.1 as u64))
                            .w(px(12.))
                            .flex_none()
                            .text_color(theme::row_text(t, c, selected))
                            .child(b)
                            .when_some(tip, |d, t| d.tooltip(theme::tip(t))),
                    )
                })
                .child(div().whitespace_nowrap().overflow_hidden().when(mono, |d| d.font_family(t.mono)).child(text)),
        )
}

/// The entries of a definition in list order: grouped, the groups in the order they first
/// appear, each group's entries in definition order (so a group heads the list once).
pub(crate) fn grouped<G: PartialEq + Copy>(groups: &[G]) -> Vec<usize> {
    let mut order: Vec<G> = Vec::new();
    for g in groups {
        if !order.contains(g) {
            order.push(*g);
        }
    }
    order.iter().flat_map(|g| groups.iter().enumerate().filter(move |(_, x)| *x == g).map(|(i, _)| i)).collect()
}

/// The Tables list top to bottom: the defined tables by group, then the undefined ones read.
fn table_order(s: &Snap) -> Vec<Sel> {
    let defined = s.definition.as_ref().map_or(Vec::new(), |d| grouped(&d.tables.iter().map(|t| t.group).collect::<Vec<_>>()));
    defined.into_iter().map(Sel::Defined).chain(found_tables(s).into_iter().map(|(a, _)| Sel::Found(a))).collect()
}

/// The Curves list top to bottom.
fn func_order(s: &Snap) -> Vec<Sel> {
    let defined = s.definition.as_ref().map_or(Vec::new(), |d| grouped(&d.functions.iter().map(|f| f.group).collect::<Vec<_>>()));
    defined.into_iter().map(Sel::Defined).chain(found_funcs(s).into_iter().map(|(a, _)| Sel::Found(a))).collect()
}

/// Tables read that the definition does not have (the `undefined` command's list).
fn found_tables(s: &Snap) -> Vec<(u16, Hit)> {
    details::undefined(&s.cursor, s.definition.as_ref()).into_iter().filter(|u| u.0 == LookupKind::Table).filter_map(|(_, a)| Some((a, s.cursor.get(a)?))).collect()
}

/// Curves read that the definition does not have.
fn found_funcs(s: &Snap) -> Vec<(u16, FuncHit)> {
    details::undefined(&s.cursor, s.definition.as_ref()).into_iter().filter(|u| u.0 == LookupKind::Function).filter_map(|(_, a)| Some((a, s.cursor.get_fn(a)?))).collect()
}

/// A list pane of the Tables or Curves tab: focusable, the arrow keys, Home and End move its
/// selection.
fn list_pane(id: &'static str, focus: &FocusHandle, scroll: &ScrollHandle, cx: &mut Context<Instruments>) -> Stateful<Div> {
    v_flex()
        .id(id)
        .key_context(app::LIST_CONTEXT)
        .track_focus(focus)
        .track_scroll(scroll)
        .on_action(cx.listener(|this, _: &app::ListPrev, _, cx| this.nav(Nav::Prev, cx)))
        .on_action(cx.listener(|this, _: &app::ListNext, _, cx| this.nav(Nav::Next, cx)))
        .on_action(cx.listener(|this, _: &app::ListFirst, _, cx| this.nav(Nav::First, cx)))
        .on_action(cx.listener(|this, _: &app::ListLast, _, cx| this.nav(Nav::Last, cx)))
        .w(px(260.))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .p_2()
        .gap(px(1.))
        .bg(theme::tok().c.list)
}

impl Instruments {
    fn render_tables(&mut self, s: &Snap, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let (ok, err) = (theme::tok().c.ok, theme::tok().c.error);
        // Default selection: the top of the list.
        if self.table.is_none() {
            self.table = table_order(s).first().copied();
        }
        let mut list = list_pane("table-list", &self.tables_focus, &self.tables_scroll, cx);
        // The child index of the selected row, to scroll it into view after a key.
        let mut n = 0usize;
        let mut sel_child = None;
        if let Some(d) = &s.definition {
            list = list.child(definition_header(&d.name));
            n += 1;
            let mut group = None;
            for i in grouped(&d.tables.iter().map(|t| t.group).collect::<Vec<_>>()) {
                let t = &d.tables[i];
                if group != Some(t.group) {
                    group = Some(t.group);
                    list = list.child(theme::section_tip(t.group.name(), ("table-group", n), glossary::text(&format!("group.{}", t.group.name()))));
                    n += 1;
                }
                let badge = match tables::confirmed(t, &s.cursor) {
                    Some(true) => ("✓", ok, Some(glossary::text("ins.Read with defined size").into())),
                    Some(false) => ("✗", err, s.cursor.get(t.addr).map(|h| glossary::with("ins.Read with other size", &format!("Read with {} columns", h.ncols)).into())),
                    None => ("", ok, None),
                };
                let selected = self.table == Some(Sel::Defined(i));
                if selected {
                    sel_child = Some(n);
                }
                list = list.child(list_item(("def-table", i), t.name.clone(), false, Some(badge), selected).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.table = Some(Sel::Defined(i));
                    window.focus(&this.tables_focus, cx);
                    cx.notify();
                })));
                n += 1;
            }
        }
        let found = found_tables(s);
        list = list.child(theme::section_tip("Undefined", "undefined-section", glossary::text("ins.Undefined")));
        n += 1;
        if s.cursor.hooks().table.is_none() {
            list = list.child(div().id("no-lookup").text_size(px(theme::tok().t_note)).text_color(muted).child("No lookup routine").tooltip(theme::gloss("ins.No lookup routine")));
            n += 1;
        } else if found.is_empty() {
            list = list.child(div().id("none-read").text_size(px(theme::tok().t_note)).text_color(muted).child("None read").tooltip(theme::gloss("ins.None read")));
            n += 1;
        }
        for (k, &(a, h)) in found.iter().enumerate() {
            let selected = self.table == Some(Sel::Found(a));
            if selected {
                sel_child = Some(n);
            }
            list = list.child(list_item(("found-table", k), format!("{}  {}+ × {}", at(s.banked, h.bank, a), found_rows(&h), h.ncols), true, None, selected).tooltip(theme::gloss("ins.found table")).on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| {
                    this.table = Some(Sel::Found(a));
                    window.focus(&this.tables_focus, cx);
                    cx.notify();
                },
            )));
            n += 1;
        }
        if let Some(ix) = sel_child.filter(|_| self.reveal) {
            self.tables_scroll.scroll_to_item(ix);
        }
        h_flex().size_full().items_start().child(list).child(self.render_table_grid(s, cx))
    }

    fn render_table_grid(&self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        let muted = theme::muted();
        let border = theme::border();
        let tk = theme::tok();
        let mut out = v_flex().id("table-grid").flex_1().h_full().overflow_scroll().p(px(theme::tok().pad_pane_ins)).gap_2();
        // What is selected, as one shape: name, cells, column labels, row labels, format.
        // The axes' names and units for the live line ("ECT 61.9 °F").
        let mut axes = (("Row".to_string(), String::new()), ("Col".to_string(), String::new()));
        let (title, addr, ncols, row_name, col_name, row_labels, col_labels, unit, decimals, used_when, is_lambda) = match self.table {
            Some(Sel::Defined(i)) => {
                let Some(t) = s.definition.as_ref().and_then(|d| d.tables.get(i)) else { return out };
                let fmt_axis = |a: &tables::Axis| {
                    let c = units::for_unit(&a.unit);
                    a.labels.iter().map(|v| fmt_num(c.axis(*v))).collect::<Vec<_>>()
                };
                axes = ((t.rows.name.clone(), units::for_unit(&t.rows.unit).unit), (t.cols.name.clone(), units::for_unit(&t.cols.unit).unit));
                (t.name.clone(), t.addr, t.ncols(), axis_title(&t.rows), axis_title(&t.cols), fmt_axis(&t.rows), fmt_axis(&t.cols), t.unit.clone(), t.decimals, t.used_when.clone(), t.unit == "λ")
            }
            Some(Sel::Found(a)) => {
                let Some(h) = s.cursor.get(a) else { return out };
                let n = h.ncols.max(1) as usize;
                (
                    format!("Table {}", at(s.banked, h.bank, a)),
                    a,
                    n,
                    "Row".into(),
                    "Col".into(),
                    (0..found_rows(&h)).map(|i| i.to_string()).collect(),
                    (0..n).map(|i| i.to_string()).collect(),
                    "u8".into(),
                    0,
                    String::new(),
                    false,
                )
            }
            None => return out.child(div().text_color(muted).child("No table")),
        };
        let hit = s.cursor.get(addr);
        let def_bank = match self.table {
            Some(Sel::Defined(i)) => s.definition.as_ref().and_then(|d| d.tables.get(i)).and_then(|t| t.bank),
            _ => None,
        };
        let shown_at = at(s.banked, def_bank.or(hit.and_then(|h| h.bank)), addr);
        let stoich = s.stoich.filter(|_| is_lambda);
        let show_afr = stoich.is_some() && self.afr;
        let shown = |v: f64| match stoich {
            Some(k) if show_afr => v * k,
            _ => v,
        };
        let cells: Vec<f64> = s.cells.iter().map(|&v| shown(v)).collect();
        let (lo, hi) = cells.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let dec = if show_afr { 1 } else { decimals };
        let unit = if show_afr { "AFR".to_string() } else { unit };
        // Header: title, then address, size and unit as separate spans. An undefined table's
        // title already names its address, and its row count is the rows read so far.
        let defined = matches!(self.table, Some(Sel::Defined(_)));
        let nrows = cells.len() / ncols.max(1);
        let span = |key: &'static str, t: String| div().id(key).font_family(theme::mono()).text_color(muted).child(t).tooltip(theme::gloss(key));
        let unit_about = glossary::join(glossary::text("ins.unit"), glossary::def(&format!("ins.{unit}")).unwrap_or(""));
        let mut head = h_flex()
            .gap_3()
            .items_center()
            .child(div().text_size(px(theme::tok().t_title)).font_weight(FontWeight::SEMIBOLD).child(title.clone()))
            .when(defined, |d| d.child(span("ins.addr", shown_at)))
            .child(span("ins.size", if defined { format!("{nrows} × {ncols}") } else { format!("{nrows}+ × {ncols}") }))
            .when(!unit.is_empty(), |d| d.child(div().id("ins.unit").font_family(theme::mono()).text_color(muted).child(unit.clone()).tooltip(theme::tip(unit_about))));
        // A λ table offers the AFR view; without the strategy's stoichiometric ratio the toggle
        // is drawn disabled with the reason.
        if let Some(gate) = afr_toggle(is_lambda, s.stoich) {
            let why = gate.err().unwrap_or("");
            head = head.child(theme::segmented(
                "afr-toggle",
                vec![theme::Segment::new("λ").about(glossary::with("ins.λ", why)), theme::Segment::new("AFR").about(glossary::with("ins.AFR", why))],
                Some(show_afr as usize),
                stoich.is_some(),
                40.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.afr = *ix == 1;
                    cx.notify();
                }),
            ));
        }
        // Grid or 3-D surface.
        head = head.child(theme::segmented(
            "table-view",
            vec![theme::Segment::new("Grid").about(glossary::text("ins.Grid").to_string()), theme::Segment::new("3D").about(glossary::text("ins.3D").to_string())],
            Some(self.table_3d as usize),
            true,
            40.0,
            cx.listener(|this, ix: &usize, _, cx| {
                this.table_3d = *ix == 1;
                this.drag_3d = None;
                cx.notify();
            }),
        ));
        out = out.child(head.child(div().flex_1()).child(copy_button(LookupKind::Table, addr, cx)));
        // What the definition says the table is for: one line under the title.
        if !used_when.is_empty() {
            out = out.child(div().id("used-when").w_full().text_color(muted).whitespace_nowrap().overflow_hidden().text_ellipsis().child(used_when.clone()).tooltip(theme::tip(glossary::with("ins.used when", &used_when))));
        }
        // Live line.
        let live = match hit {
            Some(h) => {
                let v = shown(tables::interpolate(&s.cells, ncols, h.row, h.col));
                let fmt_v = fixed(v, dec.max(1));
                let (rv, cv) = match self.table {
                    Some(Sel::Defined(i)) => {
                        let t = &s.definition.as_ref().unwrap().tables[i];
                        (fmt_num(units::for_unit(&t.rows.unit).axis(t.rows.value_at(h.row))), fmt_num(units::for_unit(&t.cols.unit).axis(t.cols.value_at(h.col))))
                    }
                    _ => (format!("{:.2}", h.row), format!("{:.2}", h.col)),
                };
                let stale = s.states.saturating_sub(h.state) > s.sps;
                h_flex()
                    .id("table-live")
                    .gap_3()
                    .child(live_state(!stale))
                    .child(div().id("table-lookup").font_family(theme::mono()).child(format!("{}, {}  →  {fmt_v}", axis_reading(&axes.0.0, &axes.0.1, &rv), axis_reading(&axes.1.0, &axes.1.1, &cv))).tooltip(theme::gloss("ins.lookup")))
                    .child(div().id("table-reads").font_family(theme::mono()).text_color(muted).child(format!("{}, {} reads", ago(s, h.state), h.count)).tooltip(theme::gloss("ins.reads")))
                    .when(hit.is_some_and(|h| h.ncols as usize != ncols), |d| {
                        d.child(div().id("table-other-size").text_color(tk.c.error).child(format!("Read with {} columns", hit.unwrap().ncols)).tooltip(theme::gloss("ins.Read with other size")))
                    })
            }
            None => h_flex().id("table-not-read").text_color(muted).child("Not read since reset").tooltip(theme::gloss("ins.Not read since reset")),
        };
        out = out.child(live);
        // The ledger's blend relation over this table.
        if let Some(b) = &s.blend {
            out = out.child(div().id("table-blend").text_color(muted).child(b.clone()).tooltip(theme::gloss("ins.blend")));
        }
        if self.table_3d {
            let live = hit.map(|h| (h.row, h.col, shown(tables::interpolate(&s.cells, ncols, h.row, h.col))));
            let names = SurfaceNames { rows: row_name, cols: col_name, value: value_title(&title, &unit) };
            return out.child(self.render_surface(&cells, ncols, &row_labels, &col_labels, names, live, dec, cx));
        }
        // Grid.
        let cw = 58.0;
        let ch = tk.cell;
        let cell_box = |text: String| div().w(px(cw)).h(px(ch)).flex_none().flex().items_center().justify_center().font_family(theme::mono()).child(text);
        // The axis titles above the grid: the row axis over the row labels, the column axis over
        // the column headers.
        let axis_title_cell = |key: &'static str, name: &str, w: f32, text: String| {
            let about = glossary::join(glossary::text(key), glossary::term(name).unwrap_or(""));
            div().id(key).w(px(w)).flex_none().px_1().text_size(px(tk.t_note)).text_color(muted).whitespace_nowrap().overflow_hidden().text_ellipsis().child(text).tooltip(theme::tip(about))
        };
        let mut grid = v_flex()
            .gap(px(1.))
            .child(
                h_flex()
                    .gap(px(1.))
                    .child(axis_title_cell("ins.row axis", &axes.0.0, cw + 20.0, row_name.clone()))
                    .child(axis_title_cell("ins.col axis", &axes.1.0, (cw + 1.0) * ncols as f32 - 1.0, col_name.clone())),
            )
            .child(
                h_flex()
                    .gap(px(1.))
                    .child(cell_box(String::new()).w(px(cw + 20.0)))
                    .children(col_labels.iter().map(|l| cell_box(l.clone()).text_color(muted).bg(tk.c.raised).relative().children(theme::bevel(theme::Frame::Raised)))),
            );
        let near = hit.map(|h| (h.row.round() as usize, h.col.round() as usize));
        let used = hit.map(|h| (h.row.floor() as usize, h.col.floor() as usize));
        for r in 0..nrows {
            let mut row = h_flex().gap(px(1.)).child(cell_box(row_labels.get(r).cloned().unwrap_or_default()).w(px(cw + 20.0)).text_color(muted).bg(tk.c.raised).relative().children(theme::bevel(theme::Frame::Raised)));
            for c in 0..ncols {
                let v = cells[r * ncols + c];
                let t = if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
                let in_use = used.is_some_and(|(r0, c0)| (r0..=r0 + 1).contains(&r) && (c0..=c0 + 1).contains(&c));
                let nearest = near == Some((r, c));
                row = row.child(
                    cell_box(fixed(v, dec))
                        .bg(tk.heat(t))
                        .border_1()
                        .border_color(if nearest { tk.c.live.into() } else if in_use { Hsla::from(tk.c.live).opacity(0.45) } else { border })
                        .when(nearest, |d| d.border_2()),
                );
            }
            grid = grid.child(row);
        }
        out.child(grid)
    }

    /// The table as a 3-D surface (`crate::surface`): one quad per cell gap in its value's heat
    /// colour, the floor outline and the value edge, the breakpoints and values as labels, and
    /// the live lookup as a point on the surface with a line to the floor. Drag to turn it.
    #[allow(clippy::too_many_arguments)]
    fn render_surface(&self, cells: &[f64], ncols: usize, row_labels: &[String], col_labels: &[String], names: SurfaceNames, live: Option<(f64, f64, f64)>, dec: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = theme::tok();
        let muted = theme::muted();
        let (w, h) = (680.0f32, 420.0f32);
        let Some(surf) = crate::surface::Surface::new(cells, ncols, self.view_3d, w, h) else {
            return div().id("table-3d").text_color(muted).child("No surface for this table");
        };
        let (lo, hi) = surf.range();
        let (vlo, vhi, step) = nice_ticks(lo, hi, 5);
        let values: Vec<f64> = tick_values(vlo, vhi, step);
        let col_ticks = surf.col_ticks(34.0);
        let row_ticks = surf.row_ticks(18.0);
        let value_ticks = surf.value_ticks_clear(&values, &[row_ticks.clone(), col_ticks.clone()].concat(), 20.0);
        let quads = surf.quads();
        let lines = surf.lines();
        let floor = surf.floor();
        let edge = surf.value_edge();
        let cursor = live.map(|(r, c, v)| surf.cursor(r, c, v));
        let heat: Vec<Hsla> = quads.iter().map(|q| tk.heat(q.t)).collect();
        let (edge_c, frame_c, live_c, series) = (theme::border().opacity(0.9), Hsla::from(tk.c.border_strong), Hsla::from(tk.c.live), Hsla::from(tk.c.accent));
        let chart = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let at = |p: (f32, f32)| point(b.origin.x + px(p.0), b.origin.y + px(p.1));
                let stroke = |window: &mut Window, pts: &[(f32, f32)], wdt: f32, c: Hsla| {
                    let mut p = PathBuilder::stroke(px(wdt));
                    for (i, &q) in pts.iter().enumerate() {
                        if i == 0 { p.move_to(at(q)) } else { p.line_to(at(q)) }
                    }
                    if let Ok(path) = p.build() {
                        window.paint_path(path, c);
                    }
                };
                let mut outline = floor.to_vec();
                outline.push(floor[0]);
                stroke(window, &outline, 1.0, frame_c);
                stroke(window, &edge, 1.0, frame_c);
                for (q, c) in quads.iter().zip(&heat) {
                    let mut p = PathBuilder::fill();
                    p.move_to(at(q.pts[0]));
                    for &v in &q.pts[1..] {
                        p.line_to(at(v));
                    }
                    p.close();
                    if let Ok(path) = p.build() {
                        window.paint_path(path, *c);
                    }
                    let mut e = q.pts.to_vec();
                    e.push(q.pts[0]);
                    stroke(window, &e, 1.0, edge_c);
                }
                for l in &lines {
                    stroke(window, l, 2.0, series);
                }
                if let Some((p, foot)) = cursor {
                    stroke(window, &[foot, p], 1.0, live_c);
                    stroke(window, &[(p.0 - 4.0, p.1), (p.0 + 4.0, p.1)], 8.0, live_c);
                }
            },
        )
        .w(px(w))
        .h(px(h));
        // Labels over the canvas: columns under their floor edge, rows beside theirs (on the
        // side away from the middle), values left of the value edge.
        let label_h = tk.t_micro * 1.3;
        let tick = |text: String| div().absolute().font_family(tk.mono).text_size(px(tk.t_micro)).text_color(muted).whitespace_nowrap().child(text);
        let mid_x = w / 2.0;
        let col_divs = col_ticks.iter().map(|t| tick(col_labels.get(t.of as usize).cloned().unwrap_or_default()).left(px(t.at.0 - 30.0)).top(px(t.at.1 + 4.0)).w(px(60.)).flex().justify_center());
        let row_divs = row_ticks.iter().map(|t| {
            let d = tick(row_labels.get(t.of as usize).cloned().unwrap_or_default()).top(px(t.at.1 - label_h / 2.0)).w(px(56.)).flex();
            if t.at.0 < mid_x { d.left(px(t.at.0 - 62.0)).justify_end() } else { d.left(px(t.at.0 + 6.0)) }
        });
        // The axis names, on the plot beside their axes, in the text colour (the tick labels are
        // muted), kept inside the plot.
        let titles = surf.axis_titles(84.0, 50.0, 18.0);
        let title_w = 200.0f32;
        let title = |id: &'static str, text: String, at: (f32, f32), about: &'static str| {
            div()
                .id(id)
                .absolute()
                .left(px((at.0 - title_w / 2.0).clamp(2.0, w - title_w - 2.0)))
                .top(px((at.1 - label_h).clamp(2.0, h - 2.0 * label_h - 2.0)))
                .w(px(title_w))
                .flex()
                .justify_center()
                .text_size(px(tk.t_note))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tk.c.text)
                .whitespace_nowrap()
                .child(text)
                .tooltip(theme::gloss(about))
        };
        let title_divs = [
            title("table-3d-rows", names.rows.clone(), titles.rows, "ins.row axis"),
            title("table-3d-cols", names.cols.clone(), titles.cols, "ins.col axis"),
            title("table-3d-value", names.value.clone(), titles.value, "ins.3D height"),
        ];
        let value_divs = value_ticks.iter().map(|t| tick(fixed(t.of, dec.min(2))).left(px(t.at.0 - 58.0)).top(px(t.at.1 - label_h / 2.0)).w(px(52.)).flex().justify_end());
        let plot = div()
            .id("table-3d")
            .relative()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .border_1()
            .border_color(theme::border())
            .bg(if tk.bevel.is_some() { tk.c.list } else { tk.c.surface })
            .cursor_grab()
            .child(chart)
            .children(col_divs)
            .children(row_divs)
            .children(value_divs)
            .children(title_divs)
            .children(theme::bevel(theme::Frame::Sunken))
            .tooltip(theme::gloss("ins.3D view"))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| {
                this.drag_3d = Some(e.position);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                match (this.drag_3d, e.pressed_button) {
                    (Some(from), Some(MouseButton::Left)) => {
                        let d = e.position - from;
                        this.view_3d = this.view_3d.dragged(f64::from(f32::from(d.x)), f64::from(f32::from(d.y)));
                        this.drag_3d = Some(e.position);
                        cx.notify();
                    }
                    (Some(_), _) => this.drag_3d = None,
                    _ => {}
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| {
                this.drag_3d = None;
                cx.notify();
            }));
        let spacing = div().id("table-3d-axes").text_size(px(tk.t_note)).text_color(muted).child("Breakpoints evenly spaced").tooltip(theme::gloss("ins.3D axes"));
        let reset = theme::button(
            Button::new("table-3d-reset").xsmall().label("Reset view").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.view_3d = crate::surface::View::default();
                window.focus(&this.focus, cx);
                cx.notify();
            })),
            false,
        );
        v_flex().id("table-3d-box").gap_2().child(plot).child(h_flex().gap_3().items_center().child(spacing).child(div().flex_1()).child(reset))
    }
}

/// The height axis's name: the table's name with the unit shown, a trailing unit in the name
/// ("Open-loop fuel (λ)") replaced by it ("Open-loop fuel (AFR)").
fn value_title(name: &str, unit: &str) -> String {
    let base = match name.rfind(" (") {
        Some(i) if name.ends_with(')') && !unit.is_empty() => &name[..i],
        _ => name,
    };
    name_and_unit(base, unit)
}

/// The axis names a 3-D surface writes on itself.
struct SurfaceNames {
    rows: String,
    cols: String,
    value: String,
}

fn axis_title(a: &tables::Axis) -> String {
    name_and_unit(&a.name, &units::for_unit(&a.unit).unit)
}

/// "ECT (°F)", or just the name when the unit is empty or only repeats it ("RPM", not
/// "RPM (rpm)").
fn name_and_unit(name: &str, unit: &str) -> String {
    if unit.is_empty() || unit.eq_ignore_ascii_case(name) { name.to_string() } else { format!("{name} ({unit})") }
}

/// `value` with its unit: a space before it, none before an angle ("12.5°", "31.0°BTDC") or
/// with no unit.
pub(crate) fn with_unit(value: &str, unit: &str) -> String {
    if unit.is_empty() {
        value.to_string()
    } else if unit.starts_with('°') && !unit.starts_with("°F") && !unit.starts_with("°C") {
        format!("{value}{unit}")
    } else {
        format!("{value} {unit}")
    }
}

/// An axis or input at `value` for a live line: "ECT 61.9 °F", "RPM 1230" (a unit that only
/// repeats the name is dropped, as in [`name_and_unit`]).
pub(crate) fn axis_reading(name: &str, unit: &str, value: &str) -> String {
    let unit = if unit.eq_ignore_ascii_case(name) { "" } else { unit };
    format!("{name} {}", with_unit(value, unit))
}

/// A unit as the UI writes it: no space inside an angle unit ("°BTDC", not "° BTDC").
pub(crate) fn display_unit(unit: &str) -> String {
    unit.replace("° ", "°")
}

/// The definition's name over its list: a plain header (it is data, not a section label).
fn definition_header(name: &str) -> Div {
    // flex_none: in a list taller than its pane, a clipped child would otherwise shrink to nothing.
    div().flex_none().pt_1().pb_1().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().child(name.to_string())
}

/// A lamp and `Live` while the strategy reads the table or curve, `Idle` once it has not for a
/// second.
fn live_state(live: bool) -> Stateful<Div> {
    let c = theme::tok().c;
    h_flex()
        .id("live-state")
        .tooltip(theme::gloss("ins.Live"))
        .gap_1()
        .child(theme::lamp_dot(live, theme::DOT, theme::Role::Ok, false))
        .child(div().text_color(if live { c.ok } else { c.muted }).child(if live { "Live" } else { "Idle" }))
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() >= 1.0 {
        format!("{}", v.round() as i64)
    } else if v.abs() < 10.0 {
        let s = fixed(v, 3);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    } else {
        fixed(v, 1)
    }
}

/// The dashboard's Spark readout: the ECU's commanded advance, and the advance the coils fired at
/// when the ignition reports one ("15.0 / 14.8"), never a negative zero.
fn spark_readout(commanded: Option<f64>, fired: Option<f64>) -> String {
    match (commanded, fired) {
        (Some(c), Some(f)) => format!("{} / {}", fixed(c, 1), fixed(f, 1)),
        (c, _) => c.map_or(NO_VALUE.to_string(), |v| fixed(v, 1)),
    }
}

/// A plot axis over `lo..hi`: the bounds widened to whole multiples of a round step (1, 2, 2.5
/// or 5 times a power of ten), the smallest such step giving at most `max` intervals.
pub(crate) fn nice_ticks(lo: f64, hi: f64, max: usize) -> (f64, f64, f64) {
    let (lo, hi) = if hi > lo { (lo, hi) } else { (lo - 1.0, lo + 1.0) };
    let max = max.max(1) as f64;
    // Steps are m × 10^e, computed as a division for negative e so 0.1 × 6 is 0.6, not
    // 0.6000000000000001.
    let times = |v: f64, e: i32| if e < 0 { v / 10f64.powi(-e) } else { v * 10f64.powi(e) };
    let mut e = ((hi - lo) / max).log10().floor() as i32;
    loop {
        for m in [1.0, 2.0, 2.5, 5.0] {
            let step = times(m, e);
            let (a, b) = ((lo / step).floor(), (hi / step).ceil());
            if b - a <= max {
                return (times(a * m, e), times(b * m, e), step);
            }
        }
        e += 1;
    }
}

/// The grid lines from `lo` to `hi` every `step` (as [`nice_ticks`] gives them).
pub(crate) fn tick_values(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    let n = ((hi - lo) / step).round() as i64;
    (0..=n).map(|i| lo + step * i as f64).map(|v| if v.abs() < step * 1e-9 { 0.0 } else { v }).collect()
}

// ----------------------------------------------------------------------------- curves

impl Instruments {
    fn render_curves(&mut self, s: &Snap, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let ok = theme::tok().c.ok;
        if self.func.is_none() {
            self.func = func_order(s).first().copied();
        }
        let mut list = list_pane("func-list", &self.funcs_focus, &self.funcs_scroll, cx);
        let mut n = 0usize;
        let mut sel_child = None;
        if let Some(d) = &s.definition {
            list = list.child(definition_header(&d.name));
            n += 1;
            let mut group = None;
            for i in grouped(&d.functions.iter().map(|f| f.group).collect::<Vec<_>>()) {
                let f = &d.functions[i];
                if group != Some(f.group) {
                    group = Some(f.group);
                    list = list.child(theme::section_tip(f.group.name(), ("func-group", n), glossary::text(&format!("group.{}", f.group.name()))));
                    n += 1;
                }
                let badge = if s.cursor.get_fn(f.addr).is_some() { ("✓", ok, Some(glossary::text("ins.Read").into())) } else { ("", ok, None) };
                let selected = self.func == Some(Sel::Defined(i));
                if selected {
                    sel_child = Some(n);
                }
                list = list.child(list_item(("def-func", i), f.name.clone(), false, Some(badge), selected).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.func = Some(Sel::Defined(i));
                    window.focus(&this.funcs_focus, cx);
                    cx.notify();
                })));
                n += 1;
            }
        }
        let found = found_funcs(s);
        list = list.child(theme::section_tip("Undefined", "undefined-section", glossary::text("ins.Undefined")));
        n += 1;
        let h = s.cursor.hooks();
        if h.byte_fn.is_none() && h.word_fn.is_none() {
            list = list.child(div().id("no-lookup").text_size(px(theme::tok().t_note)).text_color(muted).child("No lookup routine").tooltip(theme::gloss("ins.No lookup routine")));
            n += 1;
        } else if found.is_empty() {
            list = list.child(div().id("none-read").text_size(px(theme::tok().t_note)).text_color(muted).child("None read").tooltip(theme::gloss("ins.None read")));
            n += 1;
        }
        for (k, &(a, fh)) in found.iter().enumerate() {
            let selected = self.func == Some(Sel::Found(a));
            if selected {
                sel_child = Some(n);
            }
            list = list.child(list_item(("found-func", k), format!("{}  {}", at(s.banked, fh.bank, a), if fh.word { "word" } else { "byte" }), true, None, selected).tooltip(theme::gloss("ins.found curve")).on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| {
                    this.func = Some(Sel::Found(a));
                    window.focus(&this.funcs_focus, cx);
                    cx.notify();
                },
            )));
            n += 1;
        }
        if let Some(ix) = sel_child.filter(|_| self.reveal) {
            self.funcs_scroll.scroll_to_item(ix);
        }
        h_flex().size_full().items_start().child(list).child(self.render_curve(s, cx))
    }

    /// Puts the lookup details of the selected table or curve on the clipboard, and confirms it
    /// with a toast in this window.
    pub(crate) fn copy_details(&mut self, kind: LookupKind, addr: u16, window: &mut Window, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let bank = match kind {
            LookupKind::Function => m.cursor().get_fn(addr).and_then(|h| h.bank),
            _ => m.cursor().get(addr).and_then(|h| h.bank),
        };
        let shown = at(m.banked(), bank, addr);
        let note = match m.lookup_details(kind, addr) {
            Ok(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                Notification::info(format!("Copied {shown} details"))
            }
            Err(e) => Notification::error(e),
        };
        window.push_notification(note, cx);
        app.update(cx, |a, _| a.toasts_shown += 1);
    }

    fn render_curve(&self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        let muted = theme::muted();
        let c = theme::tok().c;
        let (grid, series, live_c): (Hsla, Hsla, Hsla) = (c.border.into(), c.series_1.into(), c.live.into());
        let out = v_flex().id("curve").flex_1().h_full().overflow_scroll().p(px(theme::tok().pad_pane_ins)).gap_2();
        let def: Option<&FuncDef> = match self.func {
            Some(Sel::Defined(i)) => s.definition.as_ref().and_then(|d| d.functions.get(i)),
            _ => None,
        };
        // The input's name and unit and the output's unit, for the live line.
        let (x_name, x_unit, y_unit) = match def {
            Some(f) => (f.x_name.clone(), units::for_unit(&f.x_unit).unit, units::for_unit(&f.y_unit).unit),
            None => ("X raw".to_string(), String::new(), String::new()),
        };
        // The curve in the user's units (View > Units); the conversions are affine, so the
        // converted curve evaluated at the converted input is the converted output.
        let (xc, yc) = match def {
            Some(f) => (units::for_unit(&f.x_unit), units::for_unit(&f.y_unit)),
            None => (units::Conv::same(""), units::Conv::same("")),
        };
        let (title, addr, x_label, y_label, y_dec) = match (self.func, def) {
            (Some(Sel::Defined(_)), Some(f)) => (f.name.clone(), f.addr, name_and_unit(&f.x_name, &xc.unit), yc.unit.clone(), f.y_decimals),
            (Some(Sel::Found(a)), _) => (format!("Curve {}", at(s.banked, s.cursor.get_fn(a).and_then(|h| h.bank), a)), a, "X raw".to_string(), "Y raw".to_string(), 0),
            _ => return out.child(div().text_color(muted).child("No curve")),
        };
        // The axes' definitions: input and output, and the input's term where the glossary has it.
        let (x_about, y_about) = match def {
            Some(f) => (glossary::join(glossary::text("ins.x axis"), glossary::term(&f.x_name).unwrap_or("")), glossary::text("ins.y axis").to_string()),
            None => (glossary::text("ins.X raw").to_string(), glossary::text("ins.Y raw").to_string()),
        };
        let conv_pts: Vec<(f64, f64)> = s.points.iter().map(|&(x, y)| (xc.apply(x), yc.apply(y))).collect();
        let pts = &conv_pts;
        let input = s.func_hit.map(|h| match def {
            Some(f) => xc.apply(f.input_value(h.input)),
            None => match (h.word, h.x_signed) {
                (false, true) => h.input as u8 as i8 as f64,
                (true, true) => h.input as i16 as f64,
                _ => h.input as f64,
            },
        });
        let y_at = input.map(|x| FuncDef::eval(pts, x));
        let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        // The end points carry the sentinel X (the full input range); plot the breakpoints between
        // them so the interesting part fills the chart.
        let inner: Vec<_> = if pts.len() > 3 { pts[1..pts.len() - 1].to_vec() } else { pts.clone() };
        let (px0, px1) = inner.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let span = (px1 - px0).max(1e-9);
        let (mut vx0, mut vx1) = ((px0 - span * 0.1).max(x0), (px1 + span * 0.1).min(x1));
        // Keep the live input in view.
        if let Some(x) = input {
            vx0 = vx0.min(x - span * 0.05).max(x0);
            vx1 = vx1.max(x + span * 0.05).min(x1);
        }
        // Snap both axes to round steps; every grid line gets its label.
        let (vx0, vx1, x_step) = nice_ticks(vx0, vx1, 8);
        let (vy0, vy1, y_step) = nice_ticks(y0, y1, 5);
        let (w, h) = (640.0f32, 280.0f32);
        let x_ticks = tick_values(vx0, vx1, x_step);
        let y_ticks = tick_values(vy0, vy1, y_step);
        let (grid_x, grid_y) = (x_ticks.clone(), y_ticks.clone());
        let chart_pts = pts.clone();
        let cursor = input.zip(y_at);
        let chart = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let map = |x: f64, y: f64| {
                    let fx = ((x - vx0) / (vx1 - vx0)).clamp(0.0, 1.0) as f32;
                    let fy = ((y - vy0) / (vy1 - vy0)).clamp(0.0, 1.0) as f32;
                    point(b.origin.x + px(fx * w), b.origin.y + px((1.0 - fy) * h))
                };
                let stroke = |window: &mut Window, pts: &[Point<Pixels>], wdt: f32, c: Hsla| {
                    let mut p = PathBuilder::stroke(px(wdt));
                    for (i, &q) in pts.iter().enumerate() {
                        if i == 0 { p.move_to(q) } else { p.line_to(q) }
                    }
                    if let Ok(path) = p.build() {
                        window.paint_path(path, c);
                    }
                };
                for &y in &grid_y {
                    stroke(window, &[map(vx0, y), map(vx1, y)], 1.0, grid);
                }
                for &x in &grid_x {
                    stroke(window, &[map(x, vy0), map(x, vy1)], 1.0, grid);
                }
                // Clip the sentinel ends to the view.
                let line: Vec<_> = chart_pts.iter().map(|&(x, y)| map(x.clamp(vx0, vx1), y)).collect();
                stroke(window, &line, 2.0, series);
                for &(x, y) in &chart_pts {
                    if (vx0..=vx1).contains(&x) {
                        let c = map(x, y);
                        stroke(window, &[point(c.x - px(3.), c.y), point(c.x + px(3.), c.y)], 6.0, series);
                    }
                }
                if let Some((x, y)) = cursor {
                    let xc = x.clamp(vx0, vx1);
                    stroke(window, &[map(xc, vy0), map(xc, vy1)], 1.0, live_c);
                    let c = map(xc, y);
                    stroke(window, &[point(c.x - px(4.), c.y), point(c.x + px(4.), c.y)], 8.0, live_c);
                }
            },
        )
        .w(px(w))
        .h(px(h));
        let tk = theme::tok();
        let tick = |v: f64| div().absolute().font_family(tk.mono).text_size(px(tk.t_micro)).text_color(muted).whitespace_nowrap().child(fmt_num(v));
        let label_h = tk.t_micro * 1.3;
        let fy = |y: f64| ((1.0 - (y - vy0) / (vy1 - vy0)) as f32) * h;
        let fx = |x: f64| (((x - vx0) / (vx1 - vx0)) as f32) * w;
        // Y labels right aligned beside their lines; X labels centred under theirs.
        let y_axis = div().relative().w(px(48.)).h(px(h)).flex_none().children(y_ticks.iter().map(|&y| tick(y).right_0().top(px(fy(y) - label_h / 2.0))));
        let x_axis = div().relative().w(px(w)).h(px(label_h)).children(x_ticks.iter().map(|&x| tick(x).left(px(fx(x) - 30.0)).w(px(60.)).flex().justify_center()));
        let chart_box = v_flex()
            .gap_1()
            .child(h_flex().child(div().w(px(52.)).flex_none()).child(div().id("curve-y-label").text_size(px(tk.t_note)).text_color(muted).child(y_label.clone()).tooltip(theme::tip(y_about.clone()))))
            .child(
                h_flex()
                    .gap_1()
                    .items_start()
                    .child(y_axis)
                    // The plot area: SURFACE, or a white graph inside a sunken frame with bevels.
                    .child(div().relative().border_1().border_color(theme::border()).bg(if tk.bevel.is_some() { c.list } else { c.surface }).child(chart).children(theme::bevel(theme::Frame::Sunken))),
            )
            .child(h_flex().gap_1().child(div().w(px(48.)).flex_none()).child(x_axis))
            .child(h_flex().gap_1().child(div().w(px(48.)).flex_none()).child(div().id("curve-x-label").w(px(w)).flex().justify_center().text_size(px(tk.t_note)).text_color(muted).child(x_label.clone()).tooltip(theme::tip(x_about.clone()))));
        let live = match (input, y_at, s.func_hit) {
            (Some(x), Some(y), Some(hh)) => h_flex()
                .id("curve-live")
                .gap_3()
                .child(live_state(s.states.saturating_sub(hh.state) <= s.sps))
                .child(div().id("curve-lookup").font_family(theme::mono()).child(format!("{}  →  {}", axis_reading(&x_name, &x_unit, &fmt_num(x)), with_unit(&fixed(y, y_dec.max(1)), &y_unit))).tooltip(theme::gloss("ins.lookup")))
                .child(div().id("curve-reads").font_family(theme::mono()).text_color(muted).child(format!("{}, {} reads", ago(s, hh.state), hh.count)).tooltip(theme::gloss("ins.reads"))),
            _ => h_flex().id("curve-not-read").text_color(muted).child("Not read since reset").tooltip(theme::gloss("ins.Not read since reset")),
        };
        // The breakpoints as a 1-D table.
        let cellw = 64.0;
        let row = |id: &'static str, label: String, about: String, vals: Vec<(String, bool)>| {
            h_flex()
                .gap(px(1.))
                .child(theme::table::label_cell(label, 90.).id(id).h(px(tk.cell)).flex().items_center().text_size(px(tk.t_note)).tooltip(theme::tip(about)))
                .children(vals.into_iter().map(move |(v, dim)| theme::table::num_cell(v, cellw).h(px(tk.cell)).flex().items_center().justify_end().bg(c.raised).when(dim, |d| d.text_color(muted))))
        };
        // The end points' X is the sentinel of the full input range: shown muted.
        let n_pts = pts.len();
        let sentinel = |i: usize| n_pts > 3 && (i == 0 || i == n_pts - 1);
        let xs = pts.iter().enumerate().map(|(i, p)| (fmt_num(p.0), sentinel(i))).collect();
        let ys = pts.iter().map(|p| (fixed(p.1, y_dec), false)).collect();
        let span = |key: &'static str, t: String| div().id(key).font_family(theme::mono()).text_color(muted).child(t).tooltip(theme::gloss(key));
        out.child(
            h_flex()
                .gap_3()
                .child(div().text_size(px(theme::tok().t_title)).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(def.is_some(), |d| d.child(span("ins.addr", at(s.banked, def.and_then(|f| f.bank).or(s.cursor.get_fn(addr).and_then(|h| h.bank)), addr))))
                .child(span("ins.points", format!("{} points", pts.len())))
                .child(div().flex_1())
                .child(copy_button(LookupKind::Function, addr, cx)),
        )
            .child(live)
            .child(chart_box)
            .child(div().id("curve-points").max_w_full().overflow_x_scroll().child(v_flex().gap(px(1.)).child(row("curve-x-row", x_label, x_about, xs)).child(row("curve-y-row", y_label, y_about, ys))))
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{EcuMode, ecu_mode, fmt_num, lamp_disabled, spark_readout, DASH_CENTRE_W, DASH_LAMPS, DASH_GAP_BIG, DASH_GAP_SMALL, DASH_KEY_H, DASH_LAMPS_H, DASH_PAD, DASH_ROW_GAP, DashValues, ECT_SCALE, INS_TABS_H, axis_reading, dash_gauges, dial_sizes, display_unit, grouped, name_and_unit, nice_ticks, tick_values, value_title, with_unit};

    /// The 3-D height axis's name: the shown unit replaces a unit already in the name.
    #[test]
    fn value_title_replaces_the_names_unit() {
        assert_eq!(value_title("Open-loop fuel (λ)", "AFR"), "Open-loop fuel (AFR)");
        assert_eq!(value_title("Base spark", "°BTDC"), "Base spark (°BTDC)");
        assert_eq!(value_title("Table 9BF0", ""), "Table 9BF0");
    }
    use crate::theme::THEMES;

    /// The Instruments window's minimum and default sizes, and some between and beyond.
    const WINDOWS: [(f32, f32); 5] = [(900., 560.), (1000., 600.), (1240., 760.), (1440., 900.), (1920., 1080.)];

    /// The dashboard's mode lamps follow the strategy's flags: exactly one of Crank, Underspeed
    /// and Run, or none with no readings or a stopped engine.
    /// U6 (EDIS E4 S5): a lamp whose reading role the dashboard profile leaves out is drawn
    /// disabled with "No such flag in this strategy"; ANY1 has no `fuel_in_sync`, so SEQUENTIAL is
    /// the one lamp. CHECK ENGINE keeps its own note, and lamps the profile does not feed (RUN,
    /// STALLED, ...) are never disabled by a role.
    #[test]
    fn a_missing_reading_role_shows_its_lamp_disabled() {
        let any1 = |r: &str| r == "fuel_in_sync";
        let off: Vec<_> = DASH_LAMPS.iter().map(|l| lamp_disabled(l, false, any1)).collect();
        let want: Vec<Option<&str>> = DASH_LAMPS.iter().map(|l| (*l == "SEQUENTIAL").then_some(crate::gates::NO_FLAG)).collect();
        assert_eq!(off, want);
        // GUFB maps every role and names its lamp: nothing is disabled. With GUFB's own profile
        // as the source this also checks every role a lamp reads is a dashboard role.
        let gufb = crate::test_library::gufb().profile.dashboard.as_ref().unwrap();
        assert!(DASH_LAMPS.iter().all(|l| lamp_disabled(l, false, |r| gufb.entry(r).is_none()).is_none()));
        // A profile with no lamp output: CHECK ENGINE has its own note.
        assert_eq!(lamp_disabled("CHECK ENGINE", true, any1), Some(crate::gates::NO_LAMP));
        // Four lamps read a role: CLOSED LOOP, SEQUENTIAL, CRANKING and UNDERSPEED.
        let fed: Vec<&str> = DASH_LAMPS.iter().copied().filter(|l| lamp_disabled(l, false, |_| true).is_some()).collect();
        assert_eq!(fed, ["CLOSED LOOP", "SEQUENTIAL", "CRANKING", "UNDERSPEED"]);
    }

    #[test]
    fn ecu_mode_follows_the_strategy_flags() {
        use eec_emu::engine::DashboardReadings;
        let r = |cranking, underspeed, rpm| DashboardReadings { cranking, underspeed, rpm, ..Default::default() };
        assert_eq!(ecu_mode(None), None);
        assert_eq!(ecu_mode(Some(&r(true, true, 180.0))), Some(EcuMode::Crank));
        assert_eq!(ecu_mode(Some(&r(false, true, 250.0))), Some(EcuMode::Underspeed));
        assert_eq!(ecu_mode(Some(&r(false, false, 800.0))), Some(EcuMode::Run));
        assert_eq!(ecu_mode(Some(&r(false, false, 0.0))), None);
    }

    /// The Spark readout and the curve numbers never show a negative zero.
    #[test]
    fn readouts_have_no_negative_zero() {
        assert_eq!(spark_readout(Some(-0.0), Some(-0.03)), "0.0 / 0.0");
        assert_eq!(spark_readout(Some(0.0), None), "0.0");
        assert_eq!(spark_readout(Some(12.5), Some(-2.0)), "12.5 / -2.0");
        assert_eq!(spark_readout(None, Some(3.0)), "--");
        assert_eq!(spark_readout(None, None), "--");
        assert_eq!(fmt_num(-0.0001), "0");
        assert_eq!(fmt_num(-0.25), "-0.25");
        assert_eq!(fmt_num(-12.04), "-12.0");
        assert_eq!(fmt_num(1600.0), "1600");
    }

    /// L11: the dials are sized from the window, and the lamp row, the key row, the large dials
    /// with the centre column and the seven small dials fit its width and height.
    #[test]
    fn dials_fit_the_window() {
        for (w, h) in WINDOWS {
            let body_h = h - INS_TABS_H;
            let (big, small) = dial_sizes(w, body_h);
            let inner = w - 2.0 * DASH_PAD;
            assert!(2.0 * big + DASH_CENTRE_W + 2.0 * DASH_GAP_BIG <= inner, "{w}x{h}: large row {big}");
            assert!(super::SMALL_DIALS as f32 * small + (super::SMALL_DIALS - 1) as f32 * DASH_GAP_SMALL <= inner, "{w}x{h}: small row {small}");
            assert!(DASH_LAMPS_H + DASH_KEY_H + big + small + 3.0 * DASH_ROW_GAP + 2.0 * DASH_PAD <= body_h, "{w}x{h}: {big} + {small} too tall");
            // The centre column sits in the big row too: with the duty bar it has three rows of
            // tiles, which may stand taller than the tachometer in a short window.
            for t in THEMES {
                let row = big.max(super::centre_h(t));
                assert!(DASH_LAMPS_H + DASH_KEY_H + row + small + 3.0 * DASH_ROW_GAP + 2.0 * DASH_PAD <= body_h, "{w}x{h}: the centre column {} with {small} too tall", super::centre_h(t));
            }
            assert!(big > small, "{w}x{h}: the tachometer is the larger dial");
        }
        // Not fixed: a wider window gets larger dials.
        assert!(dial_sizes(1240., 730.).1 > dial_sizes(900., 530.).1);
    }

    /// The key row fits the narrowest window: the labelled rotary key and its VPWR lamp, then
    /// the six chips and the region chip at their widest, `gap_3` apart; and the key's height
    /// (the dial and its labels) and two lines of the strip fit the row.
    #[test]
    fn the_key_row_fits_the_window() {
        use crate::key_switch::{ROTARY_DASH, rotary_h, switch_w};
        use crate::phase_strip::chips_row_w;
        let t = crate::theme::tok();
        for (w, _) in WINDOWS {
            let inner = w - 2.0 * DASH_PAD;
            let row = switch_w(ROTARY_DASH) + 12.0 + chips_row_w(t.t_note);
            assert!(row <= inner, "{w}: key row {row} in {inner}");
        }
        assert!(rotary_h(ROTARY_DASH) <= DASH_KEY_H);
        assert!(2.0 * (t.t_note * 1.3 + 2.0 * t.chip_py + 2.0) + 4.0 <= DASH_KEY_H, "two strip lines");
    }

    fn worst_case(charged: bool) -> DashValues {
        DashValues {
            rpm: Some(6999.0),
            mph: Some(139.0),
            ect: Some(-40.0),
            vbat: Some(14.4),
            afr: Some(14.7),
            spark: Some(34.5),
            spark_readout: "34.5 / 30.1".into(),
            load: Some(100.0),
            isc: Some(100.0),
            red_rpm: None,
            map_kpa: Some(if charged { 288.0 } else { 118.0 }),
            charged,
            stoich: Some(14.64),
        }
    }

    /// L11: on every dial, at every window size and in both themes, the caption above the hub
    /// and the readout below it collide with no numeral (the min and max ticks included), nor
    /// with the hub, and stay inside the dial.
    #[test]
    fn dial_text_clears_the_numerals() {
        for (t, charged) in THEMES.iter().flat_map(|t| [(t, false), (t, true)]) {
            for (w, h) in WINDOWS {
                let (big, small) = dial_sizes(w, h - INS_TABS_H);
                let (tach, speedo, small_dials) = dash_gauges(&worst_case(charged), big, small);
                for g in [tach, speedo].into_iter().chain(small_dials) {
                    let lay = g.layout(t);
                    for (text, b) in &lay.numerals {
                        assert!(!lay.caption.overlaps(b), "{w}x{h} {}: caption over numeral {text}", g.label);
                        assert!(!lay.readout.overlaps(b), "{w}x{h} {}: readout over numeral {text}", g.label);
                    }
                    assert!(!lay.caption.overlaps(&lay.hub) && !lay.readout.overlaps(&lay.hub), "{w}x{h} {}: text over the hub", g.label);
                    assert!(lay.readout.y + lay.readout.h <= g.size && lay.readout.w <= g.size * 0.9, "{w}x{h} {}: readout outside the dial", g.label);
                    assert!(lay.caption.y >= 0.0 && lay.caption.w <= g.size * 0.9, "{w}x{h} {}: caption outside the dial", g.label);
                }
            }
        }
    }

    /// The compact type step (gauge.rs COMPACT) across every window width from 900 to 1920 px in
    /// 10 px steps (at the height of a 16:10 window), with the MAP dial on both pressure units and
    /// both scales: no caption or readout over a numeral, nor outside its dial (the numerics of
    /// dial_text_clears_the_numerals, swept: the review's 1006-1050 px band included).
    #[test]
    fn dial_text_clears_the_numerals_at_every_width() {
        use super::{map_scale, MAP_DIAL};
        for t in THEMES {
            for w in (900..=1920).step_by(10) {
                let w = w as f32;
                let h = (w * 0.625).max(560.0);
                let (big, small) = dial_sizes(w, h - INS_TABS_H);
                for charged in [false, true] {
                    let (_, _, dials) = dash_gauges(&worst_case(charged), big, small);
                    let mut all: Vec<crate::gauge::Gauge> = dials.to_vec();
                    for unit in ["kPa", "inHg"] {
                        let (label, (min, max, major, minor)) = map_scale(unit, charged);
                        all.push(crate::gauge::Gauge { label, min, max, major, minor, value: Some(max * 0.9), readout: format!("{:.1}", max * 0.9), ..dials[MAP_DIAL].clone() });
                    }
                    for g in all {
                        let lay = g.layout(t);
                        for (text, b) in &lay.numerals {
                            assert!(!lay.caption.overlaps(b) && !lay.readout.overlaps(b), "{w} px {}: text over numeral {text}", g.label);
                        }
                        assert!(lay.readout.y + lay.readout.h <= g.size && lay.readout.w <= g.size * 0.9, "{w} px {}: readout outside", g.label);
                        assert!(lay.caption.y >= 0.0 && lay.caption.w <= g.size * 0.9, "{w} px {}: caption outside", g.label);
                    }
                }
            }
        }
    }

    /// Every dial's scale is a whole number of major and minor steps (the ticks and numerals
    /// land on their values), and a cold engine reads inside the ECT scale.
    #[test]
    fn scales_are_whole_steps() {
        let (tach, speedo, small_dials) = dash_gauges(&worst_case(false), 300., 150.);
        for g in [tach, speedo].into_iter().chain(small_dials) {
            for step in [g.major, g.minor] {
                let n = (g.max - g.min) / step;
                assert!((n - n.round()).abs() < 1e-9, "{}: {} to {} by {step}", g.label, g.min, g.max);
            }
        }
        let (min, max, _, _) = ECT_SCALE;
        assert!(min <= -40.0 && max >= 260.0, "ECT {min} to {max}");
    }

    /// The AFR dial's scale follows the fuel's stoichiometric ratio in five whole majors, with
    /// stoichiometric inside it, and its zones run rich, stoichiometric, lean across the whole
    /// scale with the stoichiometric zone 3 % of the ratio either side of it; no ratio, no zones.
    #[test]
    fn the_afr_dial_follows_the_fuel() {
        use super::{STOICH_BAND, afr_scale, afr_zones};
        use crate::gauge::Tone;
        assert_eq!(afr_scale(Some(14.64)), (10.0, 20.0, 2.0, 0.5), "petrol keeps the 10 to 20 scale");
        assert_eq!(afr_scale(None), (10.0, 20.0, 2.0, 0.5));
        for k in [6.47, 9.77, 14.64, 14.5, 17.2] {
            let (min, max, major, minor) = afr_scale(Some(k));
            assert!(min < k * 0.9 && max > k * 1.1, "{k}: {min} to {max}");
            assert!(((max - min) / major - 5.0).abs() < 1e-9 && ((max - min) / minor).fract().abs() < 1e-9, "{k}: whole steps");
            let z = afr_zones(Some(k), min, max);
            assert_eq!(z.iter().map(|z| z.tone).collect::<Vec<_>>(), [Tone::Rich, Tone::Stoich, Tone::Lean]);
            assert_eq!((z[0].from, z[2].to), (min, max));
            assert!(z[0].to == z[1].from && z[1].to == z[2].from);
            assert!((z[1].from - k * (1.0 - STOICH_BAND)).abs() < 1e-9 && (z[1].to - k * (1.0 + STOICH_BAND)).abs() < 1e-9);
        }
        assert!(afr_zones(None, 10.0, 20.0).is_empty() && afr_zones(Some(0.0), 10.0, 20.0).is_empty());
        // The dashboard's AFR dial carries the zones and no red zone.
        let (_, _, dials) = dash_gauges(&worst_case(false), 300., 150.);
        let afr = &dials[2];
        assert_eq!((afr.label, afr.red_from, afr.zones.len()), ("AFR", None, 3));
    }

    /// The Classic look's LCD windows are chosen per row: at every window size each row's
    /// dials all have windows or none do, a window chosen always fits its dial, and from the
    /// default Instruments size (1240 x 760) up both rows have them.
    #[test]
    fn lcd_windows_are_chosen_per_row_and_fit() {
        use super::{ROW_LCD_CHARS, row_style};
        use crate::cluster::{ClusterKind, look};
        use crate::gauge::lcd_pad;
        for t in THEMES {
            let l = look(ClusterKind::Classic, t);
            for (w, h) in WINDOWS {
                let (big, small) = dial_sizes(w, h - INS_TABS_H);
                let (tach, speedo, dials) = dash_gauges(&worst_case(false), big, small);
                let rows = [vec![tach, speedo], dials.to_vec()];
                for row in &rows {
                    let st = row_style(&row[0], &l.tokens, &l.dial);
                    for g in row {
                        assert_eq!(row_style(g, &l.tokens, &l.dial).lcd.is_some(), st.lcd.is_some(), "{w}x{h} {}: one choice per row", g.label);
                        if st.lcd.is_some() {
                            let probe = crate::gauge::Gauge { readout: "8".repeat(ROW_LCD_CHARS), ..g.clone() };
                            assert!(lcd_pad(&probe.layout(&l.tokens), g.size / 2.0).is_some(), "{w}x{h} {}", g.label);
                        }
                    }
                    if w >= 1240.0 {
                        assert!(st.lcd.is_some(), "{w}x{h} {}: windows from the default size up", row[0].label);
                    }
                }
            }
        }
    }

    /// The strip tachometer (Digital) at every window size: its numerals stay clear of the gear
    /// block and the engine speed readout in the pod, the readout and its caption stay inside
    /// the dial, and the line along the top ends inside the centre column.
    #[test]
    fn the_strip_tachometer_fits_at_every_size() {
        use crate::gauge::{Rect, STRIP_GEAR_TOP, STRIP_READOUT_TOP, Track};
        for t in THEMES {
            for (w, h) in WINDOWS {
                let (big, small) = dial_sizes(w, h - INS_TABS_H);
                let (tach, _, _) = dash_gauges(&worst_case(false), big, small);
                let reach = big + DASH_GAP_BIG + DASH_CENTRE_W;
                let tr = Track::new(big, reach);
                let lay = tach.layout(t);
                let r = big / 2.0;
                let line = |px: f32| px * 1.25;
                // GEAR, the gear (its line height 1.1), a clutch line; the widest: "Clutch 100 %".
                let lines = [(4.0, line(t.t_note)), (1.0, t.t_display_xl * 1.1), (12.0, line(t.t_note))];
                let mut top = r * STRIP_GEAR_TOP;
                let gear_lines: Vec<Rect> = lines
                    .iter()
                    .map(|&(chars, lh)| {
                        let size = if lh > line(t.t_note) { t.t_display_xl } else { t.t_note };
                        let w = chars * size * 0.62;
                        let b = Rect { x: r - w / 2.0, y: top, w, h: lh };
                        top += lh;
                        b
                    })
                    .collect();
                let gear = Rect { x: 0.0, y: r * STRIP_GEAR_TOP, w: big, h: top - r * STRIP_GEAR_TOP };
                let ro_w = 4.0 * lay.readout_px * 0.62;
                let readout = Rect { x: r - ro_w / 2.0, y: r * STRIP_READOUT_TOP, w: ro_w, h: line(lay.readout_px) + line(lay.caption_px) };
                assert!(gear.y + gear.h <= readout.y, "{w}x{h}: the gear over the readout");
                assert!(readout.y + readout.h <= big, "{w}x{h}: the readout below the dial");
                let n = tach.majors_for_test();
                for i in 0..=n {
                    let text = format!("{}", i);
                    let (nw, nh) = (lay.numeral_px * 0.62 * text.len() as f32, line(lay.numeral_px));
                    let (x, y) = tr.numeral_at(tr.total * i as f32 / n as f32, nh);
                    let b = Rect { x: x - nw / 2.0, y: y - nh / 2.0, w: nw, h: nh };
                    assert!(gear_lines.iter().all(|g| !b.overlaps(g)) && !b.overlaps(&readout), "{w}x{h}: numeral {i} over the pod's text");
                }
                let (end_x, _) = tr.at(tr.total, 0.0);
                assert!(end_x <= reach && end_x > big + DASH_GAP_BIG, "{w}x{h}: the line ends at {end_x}");
            }
        }
    }

    /// Digital's ring speedometer at every window size, on both speed scales: the caption and
    /// the readout sit inside the inner ring, clear of every numeral.
    #[test]
    fn the_ring_speedometer_text_clears_the_numerals() {
        use crate::cluster::{ClusterKind, look};
        for t in THEMES {
            let l = look(ClusterKind::Digital, t);
            let ring_r = 0.47;
            for (w, h) in WINDOWS {
                let (big, small) = dial_sizes(w, h - INS_TABS_H);
                for (label, max, major) in [("mph", 140.0, 20.0), ("km/h", 240.0, 40.0)] {
                    let (_, speedo, _) = dash_gauges(&worst_case(false), big, small);
                    let g = crate::gauge::Gauge { label, max, major, minor: major / 4.0, readout: format!("{}", max as i64 - 1), ..speedo };
                    let lay = g.ring_layout(&l.tokens);
                    let r = g.size / 2.0;
                    for b in [lay.caption, lay.readout] {
                        // Every corner inside the ring.
                        for (x, y) in [(b.x, b.y), (b.x + b.w, b.y), (b.x, b.y + b.h), (b.x + b.w, b.y + b.h)] {
                            assert!(((x - r).powi(2) + (y - r).powi(2)).sqrt() <= r * ring_r, "{w}x{h} {label}: text outside the ring");
                        }
                        for (text, n) in &lay.numerals {
                            assert!(!b.overlaps(n), "{w}x{h} {label}: text over numeral {text}");
                        }
                    }
                }
            }
        }
    }

    /// L12: each group heads the list once, whatever order the definition gives its entries in.
    #[test]
    fn a_group_heads_the_list_once() {
        assert_eq!(grouped(&['s', 'f', 's', 'a', 'f']), vec![0, 2, 1, 4, 3]);
        assert_eq!(grouped::<u8>(&[]), Vec::<usize>::new());
        let reg = crate::test_library::library();
        for d in reg.ledgers.iter().filter_map(|l| l.definition.as_ref()) {
            let lists = [d.tables.iter().map(|t| t.group).collect::<Vec<_>>(), d.functions.iter().map(|f| f.group).collect()];
            for groups in lists {
                let order = grouped(&groups);
                let mut sorted = order.clone();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..groups.len()).collect::<Vec<_>>(), "every entry once");
                let runs: Vec<_> = order.iter().map(|&i| groups[i]).collect::<Vec<_>>().windows(2).filter(|w| w[0] != w[1]).count().checked_add(1).into_iter().collect();
                let mut distinct = Vec::new();
                for g in &groups {
                    if !distinct.contains(g) {
                        distinct.push(*g);
                    }
                }
                assert_eq!(runs, vec![distinct.len()], "{}: one header per group", d.name);
            }
        }
    }

    /// L12: the curve plot's bounds snap out to round steps, with at most the asked number of
    /// grid lines, and each line is a whole step.
    #[test]
    fn plot_axes_snap_to_round_steps() {
        assert_eq!(nice_ticks(0.0, 7000.0, 8), (0.0, 7000.0, 1000.0));
        assert_eq!(nice_ticks(-3.2, 47.1, 6), (-10.0, 50.0, 10.0));
        assert_eq!(nice_ticks(0.62, 1.04, 5), (0.6, 1.1, 0.1));
        for (lo, hi, max) in [(-8192.0, 8191.8, 8), (0.0, 0.0, 5), (512.0, 3968.0, 8), (-0.31, 0.27, 5), (12.0, 13.0, 4)] {
            let (a, b, step) = nice_ticks(lo, hi, max);
            assert!(a <= lo && b >= hi, "{lo}..{hi}: {a}..{b}");
            let n = (b - a) / step;
            assert!(n <= max as f64 + 1e-9 && (n - n.round()).abs() < 1e-6, "{lo}..{hi}: {n} intervals of {step}");
            let mant = step / 10f64.powf(step.log10().floor());
            assert!([1.0, 2.0, 2.5, 5.0].iter().any(|m| (m - mant).abs() < 1e-9), "{lo}..{hi}: step {step}");
            let ticks = tick_values(a, b, step);
            assert_eq!(ticks.len() as f64, n.round() + 1.0);
            assert!((ticks[ticks.len() - 1] - b).abs() < step * 1e-6);
        }
        assert_eq!(tick_values(-0.2, 0.2, 0.1)[2], 0.0, "zero is zero, not -0");
    }

    /// Live lines put the unit after the number (§3.1): a space before it, none before an angle.
    #[test]
    fn live_values_carry_their_unit_after_the_number() {
        assert_eq!(axis_reading("ECT", "°F", "61.9"), "ECT 61.9 °F");
        assert_eq!(axis_reading("RPM", "rpm", "1230"), "RPM 1230");
        assert_eq!(axis_reading("Perload", "", "0.275"), "Perload 0.275");
        assert_eq!(with_unit("31.0", &display_unit("° BTDC")), "31.0°BTDC");
        assert_eq!(with_unit("12.5", "°"), "12.5°");
        assert_eq!(with_unit("3.20", "ms"), "3.20 ms");
        assert_eq!(display_unit("° BTDC"), "°BTDC");
        assert_eq!(display_unit("°F"), "°F");
    }

    /// An axis or curve input is named once: "RPM", not "RPM (rpm)"; a unit that says more is kept.
    #[test]
    fn a_unit_that_repeats_the_name_is_dropped() {
        assert_eq!(name_and_unit("RPM", "rpm"), "RPM");
        assert_eq!(name_and_unit("Load", ""), "Load");
        assert_eq!(name_and_unit("ECT", "°F"), "ECT (°F)");
        let reg = crate::test_library::library();
        for d in reg.ledgers.iter().filter_map(|l| l.definition.as_ref()) {
            for f in &d.functions {
                let x = name_and_unit(&f.x_name, &f.x_unit);
                assert!(!x.to_lowercase().contains(&format!("{} ({})", f.x_name, f.x_name).to_lowercase()), "{}: {x}", f.name);
            }
        }
    }

    /// Boost plan B5: the seventh small dial is the ECU's MAP in the user's pressure unit, scaled
    /// to 125 kPa (35 inHg) for a naturally aspirated engine and 300 kPa (90 inHg) for a charged
    /// one, every scale a whole number of steps; dimmed with "No such reading in this strategy"
    /// where the profile maps no MAP reading, as is the duty bar with no duty reading.
    #[test]
    fn the_map_dial_and_the_duty_bar() {
        use super::{boost_off, map_scale, MAP_DIAL, SMALL_DIALS};
        use eec_emu::engine::DashboardReadings;
        assert_eq!(SMALL_DIALS, 7);
        for charged in [false, true] {
            let (big, small) = dial_sizes(1240., 730.);
            let (_, _, dials) = dash_gauges(&DashValues { map_kpa: Some(190.0), charged, ..worst_case(charged) }, big, small);
            let g = &dials[MAP_DIAL];
            assert!(g.label.starts_with("MAP "), "{}", g.label);
            assert_eq!(g.max, if g.label == "MAP kPa" { if charged { 300.0 } else { 125.0 } } else if charged { 90.0 } else { 35.0 });
            assert!(g.value.is_some_and(|v| v > 0.0), "{:?}", g.value);
        }
        for unit in ["kPa", "inHg"] {
            for charged in [false, true] {
                let (_, (min, max, major, minor)) = map_scale(unit, charged);
                let steps = |d: f64| ((max - min) / d - ((max - min) / d).round()).abs() < 1e-9;
                assert!(steps(major) && steps(minor) && (major / minor - (major / minor).round()).abs() < 1e-9, "{unit} {charged}");
                assert_eq!(((max - min) / major).round(), 5.0, "five majors");
            }
        }
        let anti = DashboardReadings { map_inhg: Some(56.0), boost_duty: Some(50.0), ..DashboardReadings::default() };
        let a9l = DashboardReadings::default();
        assert_eq!(boost_off(true, Some(&anti)), (None, None), "ANTI maps both");
        let no = Some(crate::gates::NO_READING);
        assert_eq!(boost_off(true, Some(&a9l)), (no, no), "A9L maps neither");
        assert_eq!(boost_off(false, Some(&a9l)), (None, None), "the Dashboard's own gate says why");
    }
}

/// What the screenshot harness (`shots.rs`) selects in a list.
#[cfg(all(test, feature = "shots"))]
#[derive(Clone, Copy)]
pub(crate) enum Pick {
    /// The list's default (the first defined entry).
    Default,
    /// The defined entry of this name.
    Named(&'static str),
    /// The first entry the definition does not have.
    FirstUndefined,
}

#[cfg(all(test, feature = "shots"))]
impl Instruments {
    /// Harness: shows tab `tab` (0 Dashboard, 1 Tables, 2 Curves) with these selections, as the
    /// list clicks and the λ / AFR segments would. Panics on a name the definition lacks.
    pub(crate) fn show(&mut self, tab: usize, table: Pick, func: Pick, afr: bool, cx: &mut Context<Self>) {
        let app = self.app.upgrade().expect("app");
        let m = &app.read(cx).machine;
        let d = m.definition.as_ref();
        self.tab = tab;
        self.afr = afr;
        self.table = match table {
            Pick::Default => None,
            Pick::Named(n) => Some(Sel::Defined(d.and_then(|d| d.tables.iter().position(|t| t.name == n)).unwrap_or_else(|| panic!("no table {n:?}")))),
            Pick::FirstUndefined => m.cursor().tables().into_iter().find(|(a, _)| d.is_none_or(|d| d.table_at(*a).is_none())).map(|(a, _)| Sel::Found(a)),
        };
        self.func = match func {
            Pick::Default => None,
            Pick::Named(n) => Some(Sel::Defined(d.and_then(|d| d.functions.iter().position(|f| f.name == n)).unwrap_or_else(|| panic!("no curve {n:?}")))),
            Pick::FirstUndefined => m.cursor().functions().into_iter().find(|(a, _)| d.is_none_or(|d| d.function_at(*a).is_none())).map(|(a, _)| Sel::Found(a)),
        };
        cx.notify();
    }

    /// Harness: the table as the 3-D surface (the Grid / 3D segments), at the default view.
    pub(crate) fn show_3d(&mut self, on: bool, cx: &mut Context<Self>) {
        self.table_3d = on;
        self.view_3d = crate::surface::View::default();
        cx.notify();
    }

    /// Harness: the row of the Tables list selected, counted from the top of the list.
    pub(crate) fn table_row(&self, cx: &App) -> Option<usize> {
        let s = self.snap(cx)?;
        table_order(&s).iter().position(|x| Some(*x) == self.table)
    }

    /// Harness: the rows of the Tables list.
    pub(crate) fn table_rows(&self, cx: &App) -> usize {
        self.snap(cx).map_or(0, |s| table_order(&s).len())
    }
}
