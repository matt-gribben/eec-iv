//! The Instruments window: a vehicle dashboard, and the strategy's calibration tables and curves as
//! tuning software shows them, with a live cursor where the module is reading.
//!
//! It reads the main window's machine on its own 10 Hz timer (not on every emulator tick), so it
//! costs little emulation speed. Tables work for any EEC-IV image: the lookup hooks are found in
//! the code (`eec_emu::tables`), every table the strategy reads is listed, and the definition of a
//! ledger verified for the image's strategy adds names, axes and units. The module readouts, the
//! CHECK ENGINE lamp and the stoichiometric ratio come from that ledger's profile.

use crate::app::EecApp;
use crate::gates::Control;
use crate::gauge::Gauge;
use crate::theme::{self, NO_VALUE, Tokens};
use eec_emu::engine::{A9lReadings, EngineMode};
use eec_emu::periph::STATES_PER_SECOND;
use eec_emu::tables::{self, Definition, FuncDef, FuncHit, Hit, TableCursor};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Defined(usize),
    Found(u16),
}

pub struct Instruments {
    app: WeakEntity<EecApp>,
    tab: usize,
    table: Option<Sel>,
    func: Option<Sel>,
    /// Show λ tables as air/fuel ratio.
    afr: bool,
    _refresh: Task<()>,
}

/// What a frame needs from the machine, copied out so rendering does not hold the app borrowed.
struct Snap {
    has_rom: bool,
    states: u64,
    definition: Option<Definition>,
    cursor: TableCursor,
    module: Option<A9lReadings>,
    /// The module's MAF reading in its entry's unit (kg/h on A9L).
    module_maf: Option<(f64, String)>,
    /// The strategy's stoichiometric A/F (`scalar.stoich`), when its ledger gives one.
    stoich: Option<f64>,
    /// The Dashboard tab's gate.
    dash_gate: Result<(), &'static str>,
    engine: Option<EngineSnap>,
    mil: Option<bool>,
    /// The ledger's blend over the selected table, as a line of text.
    blend: Option<String>,
    sti: bool,
    /// Calibration bytes for the selected table / function (read from the bus).
    cells: Vec<f64>,
    points: Vec<(f64, f64)>,
    /// Lookup positions for the selected function.
    func_hit: Option<FuncHit>,
}

struct EngineSnap {
    rpm: f64,
    mph: f64,
    ect_f: f64,
    vbat: f64,
    lambda: f64,
    isc: f64,
    gear: u8,
    mode: EngineMode,
    stalled: bool,
    hold: bool,
    clutch: f64,
    /// Advance the coils fired at, and whether the ignition is on limp-home timing.
    fired_adv: Option<f64>,
    ign_los: bool,
    /// The plant's fuel stoichiometric A/F (for the wideband gauge).
    stoich: f64,
}

impl Instruments {
    pub fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<Instruments>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Instruments { app, tab: 0, table: None, func: None, afr: false, _refresh: refresh }
    }

    fn snap(&self, cx: &App) -> Option<Snap> {
        let app = self.app.upgrade()?;
        let app = app.read(cx);
        let m = &app.machine;
        let cpu = m.cpu.as_ref();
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
                    if let Some(h) = m.cursor.get(a) {
                        cells = tables::read_cells(&cpu.bus, a, found_rows(&h) * h.ncols.max(1) as usize, false);
                    }
                }
                None => {}
            }
            match self.func {
                Some(Sel::Defined(i)) => {
                    if let Some(f) = definition.as_ref().and_then(|d| d.functions.get(i)) {
                        points = f.read(&cpu.bus);
                        func_hit = m.cursor.get_fn(f.addr);
                    }
                }
                Some(Sel::Found(a)) => {
                    if let Some(h) = m.cursor.get_fn(a) {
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
            gear: e.ctl.gear,
            mode: e.ctl.mode,
            stalled: e.state.stalled,
            hold: e.ctl.hold_rpm,
            clutch: e.state.clutch,
            fired_adv: e.out.spark_adv,
            ign_los: e.ignition_status().los,
            stoich: e.cfg.stoich,
        });
        let ledger = m.ledger;
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        let module = m.readings();
        let module_maf = match (m.profile().and_then(|p| p.dashboard.as_ref()), cpu, &module) {
            (Some(d), Some(c), Some(_)) => Some((eec_emu::ledger::read_ram(&d.maf, c), d.maf.unit.clone().unwrap_or_default())),
            _ => None,
        };
        let blend = self.table.and_then(|t| if let Sel::Defined(i) = t { definition.as_ref()?.tables.get(i) } else { None }).and_then(|t| m.blend_line(t.addr));
        Some(Snap {
            has_rom: cpu.is_some(),
            states: cpu.map_or(0, |c| c.bus.periph.states),
            definition,
            cursor: m.cursor.clone(),
            module,
            module_maf,
            stoich: ledger.and_then(|l| l.scalar("stoich")).and_then(|s| s.value),
            dash_gate: m.gate(Control::Dashboard),
            engine,
            blend,
            // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
            mil: m.mil_bit().zip(cpu).map(|(b, c)| c.bus.periph.lso >> b & 1 == 1),
            sti: m.inputs().sti_grounded,
            cells,
            points,
            func_hit,
        })
    }
}

/// Rows to show for a table found only by its lookups: the highest row read, plus one.
fn found_rows(h: &Hit) -> usize {
    h.max_row as usize + 1
}

fn ago(snap: &Snap, state: u64) -> String {
    let s = snap.states.saturating_sub(state) as f64 / STATES_PER_SECOND as f64;
    if s < 0.5 { "now".into() } else { format!("{s:.1} s ago") }
}

impl Render for Instruments {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = theme::tok().c;
        let (bg, fg) = (c.bg, c.text);
        let border = theme::border();
        let snap = self.snap(cx);
        // Gate: CONSUMERS[dashboard] "ui Dashboard": without a dashboard profile the tab is
        // disabled and the window shows the tables.
        let dash_tip = snap.as_ref().filter(|s| s.has_rom).and_then(|s| s.dash_gate.err());
        let dash_off = dash_tip.is_some();
        if dash_off && self.tab == 0 {
            self.tab = 1;
        }
        let tabs = TabBar::new("instrument-tabs")
            .underline()
            .xsmall()
            .selected_index(self.tab)
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.tab = *ix;
                cx.notify();
            }))
            .child(Tab::new().label("Dashboard").disabled(dash_off).when_some(dash_tip, |t, tip| t.tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))))
            .child(Tab::new().label("Tables"))
            .child(Tab::new().label("Curves"));
        // Instruments opens only with a ROM loaded, and closes with the emulator window.
        let body = match snap {
            None => div().into_any_element(),
            Some(s) if !s.has_rom => div().into_any_element(),
            Some(s) => match self.tab {
                0 => self.render_dash(&s, cx).into_any_element(),
                1 => self.render_tables(&s, cx).into_any_element(),
                _ => self.render_curves(&s, cx).into_any_element(),
            },
        };
        v_flex()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .text_size(px(theme::tok().t_ui))
            .child(theme::probe(h_flex().px_2().bg(c.surface).border_b_1().border_color(border).child(tabs), "ins-tabs"))
            .child(theme::probe(div().flex_1().min_h_0().child(body), "ins-body"))
    }
}

// ----------------------------------------------------------------------------- dashboard

fn readout(label: &'static str, value: String, t: &Tokens) -> Div {
    v_flex()
        .relative()
        .w(px(108.))
        .p_1()
        .rounded(px(t.r))
        .bg(t.c.raised)
        .child(div().text_size(px(t.t_note)).text_color(t.c.muted).child(label))
        .child(div().font_family(t.mono).text_size(px(t.t_display_s)).child(value))
        .children(theme::bevel(theme::Frame::Sunken))
}

impl Instruments {
    fn render_dash(&self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let c = t.c;
        let e = s.engine.as_ref();
        let r = s.module.as_ref();
        let rpm = e.map(|e| e.rpm).or(r.map(|r| r.rpm));
        let ect = e.map(|e| e.ect_f).or(r.map(|r| r.ect_f));
        let vbat = e.map(|e| e.vbat).or(r.map(|r| r.vbat));
        let afr = e.filter(|e| e.lambda > 0.0).map(|e| e.lambda * e.stoich);
        let fmt = |v: Option<f64>, f: &dyn Fn(f64) -> String| v.map_or(NO_VALUE.to_string(), f);
        let big = 290.0;
        let small = 168.0;
        let tach = Gauge { label: "RPM × 1000", min: 0.0, max: 7000.0, major: 1000.0, minor: 250.0, label_div: 1000.0, red_from: Some(6000.0), red_low: false, value: rpm, readout: fmt(rpm, &|v| format!("{v:.0}")), size: big };
        let mph = e.map(|e| e.mph);
        let speedo = Gauge { label: "mph", min: 0.0, max: 140.0, major: 20.0, minor: 5.0, label_div: 1.0, red_from: None, red_low: false, value: mph, readout: fmt(mph, &|v| format!("{v:.0}")), size: big };
        let gauges = [
            Gauge { label: "ECT °F", min: 100.0, max: 260.0, major: 40.0, minor: 10.0, label_div: 1.0, red_from: Some(230.0), red_low: false, value: ect, readout: fmt(ect, &|v| format!("{v:.0}")), size: small },
            Gauge { label: "Battery V", min: 8.0, max: 18.0, major: 2.0, minor: 0.5, label_div: 1.0, red_from: Some(11.0), red_low: true, value: vbat, readout: fmt(vbat, &|v| format!("{v:.1}")), size: small },
            Gauge { label: "AFR", min: 10.0, max: 20.0, major: 2.0, minor: 0.5, label_div: 1.0, red_from: Some(17.0), red_low: false, value: afr, readout: fmt(afr, &|v| format!("{v:.1}")), size: small },
            Gauge {
                label: "Spark °BTDC",
                min: 0.0,
                max: 50.0,
                major: 10.0,
                minor: 2.0,
                label_div: 1.0,
                red_from: None,
                red_low: false,
                value: r.map(|r| r.spark_adv),
                readout: match (r.map(|r| r.spark_adv), e.and_then(|e| e.fired_adv)) {
                    (Some(c), Some(f)) => format!("{c:.1} / {f:.1}"),
                    (c, _) => fmt(c, &|v| format!("{v:.1}")),
                },
                size: small,
            },
            Gauge { label: "Load %", min: 0.0, max: 100.0, major: 20.0, minor: 5.0, label_div: 1.0, red_from: None, red_low: false, value: r.map(|r| r.load * 100.0), readout: fmt(r.map(|r| r.load * 100.0), &|v| format!("{v:.0}")), size: small },
            Gauge { label: "ISC %", min: 0.0, max: 100.0, major: 20.0, minor: 5.0, label_div: 1.0, red_from: None, red_low: false, value: e.map(|e| e.isc * 100.0), readout: fmt(e.map(|e| e.isc * 100.0), &|v| format!("{v:.0}")), size: small },
        ];
        let gear = e.map_or(NO_VALUE.to_string(), |e| if e.gear == 0 { "N".into() } else { e.gear.to_string() });
        let lamps = h_flex()
            .flex_wrap()
            .justify_center()
            .gap_1()
            .child(theme::indicator_pill("CHECK ENGINE", s.mil == Some(true), theme::Role::Warn))
            .child(theme::indicator_pill("CLOSED LOOP", r.is_some_and(|r| r.closed_loop), theme::Role::Ok))
            .child(theme::indicator_pill("SEQUENTIAL", r.is_some_and(|r| r.fuel_in_sync), theme::Role::Ok))
            .child(theme::indicator_pill("CRANKING", e.is_some_and(|e| e.mode == EngineMode::Crank), theme::Role::Warn))
            .child(theme::indicator_pill("STALLED", e.is_some_and(|e| e.stalled), theme::Role::Error))
            .child(theme::indicator_pill("IGN LOS", e.is_some_and(|e| e.ign_los), theme::Role::Error))
            .child(theme::indicator_pill("SELF-TEST", s.sti, theme::Role::Info))
            .child(theme::indicator_pill("DYNO", e.is_some_and(|e| e.hold), theme::Role::Info));
        let centre = v_flex()
            .w(px(250.))
            .items_center()
            .gap_2()
            .child(lamps)
            .child(
                h_flex()
                    .gap_2()
                    .items_end()
                    .child(div().text_size(px(t.t_note)).text_color(c.muted).child("GEAR"))
                    .child(div().font_family(t.mono).text_size(px(t.t_display_xl)).child(gear))
                    .when_some(e.filter(|e| e.gear > 0 && e.clutch < 0.99), |d, e| d.child(div().font_family(t.mono).text_size(px(t.t_note)).text_color(c.muted).child(format!("Clutch {:.0} %", e.clutch * 100.0)))),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_1()
                    .child(readout("Injector PW", fmt(r.map(|r| r.pw_ms), &|v| format!("{v:.2} ms")), t))
                    .child(readout("MAF", s.module_maf.as_ref().map_or(NO_VALUE.to_string(), |(v, u)| format!("{v:.1} {u}")), t))
                    .child(readout("Target AFR", fmt(r.zip(s.stoich).map(|(r, k)| r.lambse1 * k), &|v| format!("{v:.2}")), t))
                    .child(readout("ACT", fmt(r.map(|r| r.act_f), &|v| format!("{v:.0} °F")), t)),
            );
        let _ = cx;
        v_flex()
            .id("dash")
            .size_full()
            .overflow_y_scroll()
            .p(px(t.pad_pane_ins))
            .gap_3()
            .items_center()
            .bg(c.bg)
            .child(h_flex().gap_4().items_center().child(tach.render(t)).child(centre).child(speedo.render(t)))
            .child(h_flex().gap_3().children(gauges.into_iter().map(|g| g.render(t))))
    }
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
        .when(selected, |d| d.bg(sel_bg).text_color(sel_fg))
        .child(
            h_flex()
                .gap_1()
                .when_some(badge, |d, (b, c, tip)| {
                    d.child(
                        div()
                            .id(ElementId::NamedInteger(format!("{}-badge", id.0).into(), id.1 as u64))
                            .w(px(12.))
                            .flex_none()
                            .text_color(c)
                            .child(b)
                            .when_some(tip, |d, t| d.tooltip(move |window, cx| Tooltip::new(t.clone()).build(window, cx))),
                    )
                })
                .child(div().whitespace_nowrap().overflow_hidden().when(mono, |d| d.font_family(t.mono)).child(text)),
        )
}

impl Instruments {
    fn render_tables(&mut self, s: &Snap, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let (ok, err) = (theme::tok().c.ok, theme::tok().c.error);
        // Default selection: the first defined table, else the first one found.
        if self.table.is_none() {
            self.table = if s.definition.as_ref().is_some_and(|d| !d.tables.is_empty()) {
                Some(Sel::Defined(0))
            } else {
                s.cursor.tables().first().map(|&(a, _)| Sel::Found(a))
            };
        }
        let mut list = v_flex().id("table-list").w(px(260.)).flex_none().h_full().overflow_y_scroll().p_2().gap(px(1.)).bg(theme::tok().c.list);
        if let Some(d) = &s.definition {
            list = list.child(definition_header(&d.name));
            let mut group = None;
            for (i, t) in d.tables.iter().enumerate() {
                if group != Some(t.group) {
                    group = Some(t.group);
                    list = list.child(div().pt_1().text_size(px(theme::tok().t_note)).text_color(muted).child(t.group.name()));
                }
                let badge = match tables::confirmed(t, &s.cursor) {
                    Some(true) => ("✓", ok, Some("Read with defined size".into())),
                    Some(false) => ("✗", err, s.cursor.get(t.addr).map(|h| format!("Read with {} columns", h.ncols).into())),
                    None => ("", ok, None),
                };
                list = list.child(list_item(("def-table", i), t.name.clone(), false, Some(badge), self.table == Some(Sel::Defined(i))).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.table = Some(Sel::Defined(i));
                        cx.notify();
                    },
                )));
            }
        }
        let found: Vec<_> = s.cursor.tables().into_iter().filter(|(a, _)| s.definition.as_ref().is_none_or(|d| d.table_at(*a).is_none())).collect();
        list = list.child(theme::section("Undefined"));
        if s.cursor.hooks().table.is_none() {
            list = list.child(div().text_size(px(theme::tok().t_note)).text_color(muted).child("No lookup routine"));
        } else if found.is_empty() {
            list = list.child(div().text_size(px(theme::tok().t_note)).text_color(muted).child("None read"));
        }
        for (k, &(a, h)) in found.iter().enumerate() {
            list = list.child(
                list_item(("found-table", k), format!("{a:04X}  {}+ × {}", found_rows(&h), h.ncols), true, None, self.table == Some(Sel::Found(a))).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.table = Some(Sel::Found(a));
                        cx.notify();
                    },
                )),
            );
        }
        h_flex().size_full().items_start().child(list).child(self.render_table_grid(s, cx))
    }

    fn render_table_grid(&self, s: &Snap, cx: &mut Context<Self>) -> Stateful<Div> {
        let muted = theme::muted();
        let border = theme::border();
        let tk = theme::tok();
        let mut out = v_flex().id("table-grid").flex_1().h_full().overflow_scroll().p(px(theme::tok().pad_pane_ins)).gap_2();
        // What is selected, as one shape: name, cells, column labels, row labels, format.
        let (title, addr, ncols, row_name, col_name, row_labels, col_labels, unit, decimals, used_when, is_lambda) = match self.table {
            Some(Sel::Defined(i)) => {
                let Some(t) = s.definition.as_ref().and_then(|d| d.tables.get(i)) else { return out };
                let fmt_axis = |a: &tables::Axis| a.labels.iter().map(|v| fmt_num(*v)).collect::<Vec<_>>();
                (t.name.clone(), t.addr, t.ncols(), axis_title(&t.rows), axis_title(&t.cols), fmt_axis(&t.rows), fmt_axis(&t.cols), t.unit.clone(), t.decimals, t.used_when.clone(), t.unit == "λ")
            }
            Some(Sel::Found(a)) => {
                let Some(h) = s.cursor.get(a) else { return out };
                let n = h.ncols.max(1) as usize;
                (
                    format!("Table {a:04X}"),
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
        let span = |t: String| div().font_family(theme::mono()).text_color(muted).child(t);
        let mut head = h_flex()
            .gap_3()
            .items_center()
            .child(div().text_size(px(theme::tok().t_title)).font_weight(FontWeight::SEMIBOLD).child(title))
            .when(defined, |d| d.child(span(format!("{addr:04X}"))))
            .child(span(if defined { format!("{nrows} × {ncols}") } else { format!("{nrows}+ × {ncols}") }))
            .when(!unit.is_empty(), |d| d.child(span(unit.clone())));
        if stoich.is_some() {
            head = head.child(theme::segmented(
                "afr-toggle",
                vec![theme::Segment::new("λ"), theme::Segment::new("AFR")],
                Some(self.afr as usize),
                true,
                40.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.afr = *ix == 1;
                    cx.notify();
                }),
            ));
        }
        out = out.child(head);
        // Live line.
        let live = match hit {
            Some(h) => {
                let v = shown(tables::interpolate(&s.cells, ncols, h.row, h.col));
                let fmt_v = format!("{v:.prec$}", prec = dec.max(1));
                let (rv, cv) = match self.table {
                    Some(Sel::Defined(i)) => {
                        let t = &s.definition.as_ref().unwrap().tables[i];
                        (fmt_num(t.rows.value_at(h.row)), fmt_num(t.cols.value_at(h.col)))
                    }
                    _ => (format!("{:.2}", h.row), format!("{:.2}", h.col)),
                };
                let stale = s.states.saturating_sub(h.state) > STATES_PER_SECOND;
                h_flex()
                    .gap_3()
                    .child(live_state(!stale))
                    .child(div().font_family(theme::mono()).child(format!("{row_name} {rv}, {col_name} {cv}  →  {fmt_v}")))
                    .child(div().font_family(theme::mono()).text_color(muted).child(format!("{}, {} reads", ago(s, h.state), h.count)))
                    .when(hit.is_some_and(|h| h.ncols as usize != ncols), |d| {
                        d.child(div().text_color(tk.c.error).child(format!("Read with {} columns", hit.unwrap().ncols)))
                    })
            }
            None => h_flex().text_color(muted).child("Not read since reset"),
        };
        out = out.child(live);
        // The ledger's blend relation over this table.
        if let Some(b) = &s.blend {
            out = out.child(div().text_color(muted).child(b.clone()));
        }
        // Grid.
        let cw = 58.0;
        let ch = tk.cell;
        let cell_box = |text: String| div().w(px(cw)).h(px(ch)).flex_none().flex().items_center().justify_center().font_family(theme::mono()).child(text);
        let mut grid = v_flex().gap(px(1.)).child(
            h_flex()
                .gap(px(1.))
                .child(cell_box(String::new()).w(px(cw + 20.0)).text_size(px(tk.t_note)).text_color(muted).child(format!("{row_name} \\ {col_name}")))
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
                    cell_box(format!("{v:.dec$}"))
                        .bg(tk.heat(t))
                        .border_1()
                        .border_color(if nearest { tk.c.live.into() } else if in_use { Hsla::from(tk.c.live).opacity(0.45) } else { border })
                        .when(nearest, |d| d.border_2()),
                );
            }
            grid = grid.child(row);
        }
        out.child(grid).when(!used_when.is_empty(), |d| d.child(div().max_w(px(760.)).text_size(px(theme::tok().t_note)).text_color(muted).child(used_when)))
    }
}

fn axis_title(a: &tables::Axis) -> String {
    name_and_unit(&a.name, &a.unit)
}

/// "ECT (°F)", or just the name when the unit is empty or only repeats it ("RPM", not
/// "RPM (rpm)").
fn name_and_unit(name: &str, unit: &str) -> String {
    if unit.is_empty() || unit.eq_ignore_ascii_case(name) { name.to_string() } else { format!("{name} ({unit})") }
}

/// The definition's name over its list: a plain header (it is data, not a section label).
fn definition_header(name: &str) -> Div {
    // flex_none: in a list taller than its pane, a clipped child would otherwise shrink to nothing.
    div().flex_none().pt_1().pb_1().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().overflow_hidden().child(name.to_string())
}

/// A lamp and `Live` while the strategy reads the table or curve, `Idle` once it has not for a
/// second.
fn live_state(live: bool) -> Div {
    let c = theme::tok().c;
    h_flex()
        .gap_1()
        .child(theme::lamp_dot(live, theme::DOT, theme::Role::Ok, false))
        .child(div().text_color(if live { c.ok } else { c.muted }).child(if live { "Live" } else { "Idle" }))
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() >= 1.0 {
        format!("{}", v.round() as i64)
    } else if v.abs() < 10.0 {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        format!("{v:.1}")
    }
}

// ----------------------------------------------------------------------------- curves

impl Instruments {
    fn render_curves(&mut self, s: &Snap, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let ok = theme::tok().c.ok;
        if self.func.is_none() {
            self.func = if s.definition.as_ref().is_some_and(|d| !d.functions.is_empty()) {
                Some(Sel::Defined(0))
            } else {
                s.cursor.functions().first().map(|&(a, _)| Sel::Found(a))
            };
        }
        let mut list = v_flex().id("func-list").w(px(260.)).flex_none().h_full().overflow_y_scroll().p_2().gap(px(1.)).bg(theme::tok().c.list);
        if let Some(d) = &s.definition {
            list = list.child(definition_header(&d.name));
            let mut group = None;
            for (i, f) in d.functions.iter().enumerate() {
                if group != Some(f.group) {
                    group = Some(f.group);
                    list = list.child(div().pt_1().text_size(px(theme::tok().t_note)).text_color(muted).child(f.group.name()));
                }
                let badge = if s.cursor.get_fn(f.addr).is_some() { ("✓", ok, Some("Read".into())) } else { ("", ok, None) };
                list = list.child(list_item(("def-func", i), f.name.clone(), false, Some(badge), self.func == Some(Sel::Defined(i))).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.func = Some(Sel::Defined(i));
                        cx.notify();
                    },
                )));
            }
        }
        let found: Vec<_> = s.cursor.functions().into_iter().filter(|(a, _)| s.definition.as_ref().is_none_or(|d| d.function_at(*a).is_none())).collect();
        list = list.child(theme::section("Undefined"));
        let h = s.cursor.hooks();
        if h.byte_fn.is_none() && h.word_fn.is_none() {
            list = list.child(div().text_size(px(theme::tok().t_note)).text_color(muted).child("No lookup routine"));
        } else if found.is_empty() {
            list = list.child(div().text_size(px(theme::tok().t_note)).text_color(muted).child("None read"));
        }
        for (k, &(a, fh)) in found.iter().enumerate() {
            list = list.child(
                list_item(("found-func", k), format!("{a:04X}  {}", if fh.word { "word" } else { "byte" }), true, None, self.func == Some(Sel::Found(a))).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.func = Some(Sel::Found(a));
                        cx.notify();
                    },
                )),
            );
        }
        h_flex().size_full().items_start().child(list).child(self.render_curve(s))
    }

    fn render_curve(&self, s: &Snap) -> Stateful<Div> {
        let muted = theme::muted();
        let c = theme::tok().c;
        let (grid, series, live_c): (Hsla, Hsla, Hsla) = (c.border.into(), c.series_1.into(), c.live.into());
        let out = v_flex().id("curve").flex_1().h_full().overflow_scroll().p(px(theme::tok().pad_pane_ins)).gap_2();
        let def: Option<&FuncDef> = match self.func {
            Some(Sel::Defined(i)) => s.definition.as_ref().and_then(|d| d.functions.get(i)),
            _ => None,
        };
        let (title, addr, x_label, y_label, y_dec) = match (self.func, def) {
            (Some(Sel::Defined(_)), Some(f)) => (f.name.clone(), f.addr, name_and_unit(&f.x_name, &f.x_unit), f.y_unit.clone(), f.y_decimals),
            (Some(Sel::Found(a)), _) => (format!("Curve {a:04X}"), a, "X raw".to_string(), "Y raw".to_string(), 0),
            _ => return out.child(div().text_color(muted).child("No curve")),
        };
        let pts = &s.points;
        let input = s.func_hit.map(|h| match def {
            Some(f) => f.input_value(h.input),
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
        let (vy0, vy1) = if y1 > y0 { (y0 - (y1 - y0) * 0.05, y1 + (y1 - y0) * 0.05) } else { (y0 - 1.0, y1 + 1.0) };
        let (w, h) = (640.0f32, 280.0f32);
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
                for i in 0..=4 {
                    let f = i as f64 / 4.0;
                    stroke(window, &[map(vx0, vy0 + (vy1 - vy0) * f), map(vx1, vy0 + (vy1 - vy0) * f)], 1.0, grid);
                    stroke(window, &[map(vx0 + (vx1 - vx0) * f, vy0), map(vx0 + (vx1 - vx0) * f, vy1)], 1.0, grid);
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
        let axis = |v: f64| div().font_family(tk.mono).text_size(px(tk.t_micro)).text_color(muted).child(fmt_num(v));
        let chart_box = h_flex()
            .gap_1()
            .items_start()
            .child(v_flex().h(px(h)).justify_between().items_end().w(px(48.)).child(axis(vy1)).child(div().text_size(px(tk.t_note)).text_color(muted).child(y_label.clone())).child(axis(vy0)))
            .child(
                v_flex()
                    // The plot area: SURFACE, or a white graph inside a sunken frame with bevels.
                    .child(div().relative().border_1().border_color(theme::border()).bg(if tk.bevel.is_some() { c.list } else { c.surface }).child(chart).children(theme::bevel(theme::Frame::Sunken)))
                    .child(h_flex().w(px(w)).justify_between().child(axis(vx0)).child(div().text_size(px(tk.t_note)).text_color(muted).child(x_label.clone())).child(axis(vx1))),
            );
        let live = match (input, y_at, s.func_hit) {
            (Some(x), Some(y), Some(hh)) => h_flex()
                .gap_3()
                .child(live_state(s.states.saturating_sub(hh.state) <= STATES_PER_SECOND))
                .child(div().font_family(theme::mono()).child(format!("{x_label} {}  →  {y:.prec$} {y_label}", fmt_num(x), prec = y_dec.max(1))))
                .child(div().font_family(theme::mono()).text_color(muted).child(format!("{}, {} reads", ago(s, hh.state), hh.count))),
            _ => h_flex().text_color(muted).child("Not read since reset"),
        };
        // The breakpoints as a 1-D table.
        let cellw = 64.0;
        let row = |label: String, vals: Vec<String>| {
            h_flex()
                .gap(px(1.))
                .child(theme::table::label_cell(label, 90.).h(px(tk.cell)).flex().items_center().text_size(px(tk.t_note)))
                .children(vals.into_iter().map(move |v| theme::table::num_cell(v, cellw).h(px(tk.cell)).flex().items_center().justify_end().bg(c.raised)))
        };
        let xs = pts.iter().map(|p| fmt_num(p.0)).collect();
        let ys = pts.iter().map(|p| format!("{:.prec$}", p.1, prec = y_dec)).collect();
        let span = |t: String| div().font_family(theme::mono()).text_color(muted).child(t);
        out.child(
            h_flex()
                .gap_3()
                .child(div().text_size(px(theme::tok().t_title)).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(def.is_some(), |d| d.child(span(format!("{addr:04X}"))))
                .child(span(format!("{} points", pts.len()))),
        )
            .child(live)
            .child(chart_box)
            .child(div().id("curve-points").max_w_full().overflow_x_scroll().child(v_flex().gap(px(1.)).child(row(x_label, xs)).child(row(y_label, ys))))
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::name_and_unit;

    /// An axis or curve input is named once: "RPM", not "RPM (rpm)"; a unit that says more is kept.
    #[test]
    fn a_unit_that_repeats_the_name_is_dropped() {
        assert_eq!(name_and_unit("RPM", "rpm"), "RPM");
        assert_eq!(name_and_unit("Load", ""), "Load");
        assert_eq!(name_and_unit("ECT", "°F"), "ECT (°F)");
        let reg = eec_emu::ledger::Registry::builtin();
        for d in reg.ledgers.iter().filter_map(|l| l.definition.as_ref()) {
            for f in &d.functions {
                let x = name_and_unit(&f.x_name, &f.x_unit);
                assert!(!x.to_lowercase().contains(&format!("{} ({})", f.x_name, f.x_name).to_lowercase()), "{}: {x}", f.name);
            }
        }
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
            Pick::FirstUndefined => m.cursor.tables().into_iter().find(|(a, _)| d.is_none_or(|d| d.table_at(*a).is_none())).map(|(a, _)| Sel::Found(a)),
        };
        self.func = match func {
            Pick::Default => None,
            Pick::Named(n) => Some(Sel::Defined(d.and_then(|d| d.functions.iter().position(|f| f.name == n)).unwrap_or_else(|| panic!("no curve {n:?}")))),
            Pick::FirstUndefined => m.cursor.functions().into_iter().find(|(a, _)| d.is_none_or(|d| d.function_at(*a).is_none())).map(|(a, _)| Sel::Found(a)),
        };
        cx.notify();
    }
}
