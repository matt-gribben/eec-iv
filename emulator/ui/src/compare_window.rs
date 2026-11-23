//! The Compare window (`docs/plans/strategy-compare.md` CMP1): the loaded image (A, as the main
//! window has it) and another ROM (B) side by side, as ImHex's diff view shows two files: two hex
//! panes with B's scroll locked to A's through the alignment, an overview strip for each, the
//! regions that differ, and next and previous difference. The alignment, masks and region diffs
//! are the core's (`eec_emu::compare`, through `hexmodel::compare`).
//!
//! The Functions view (CMP2) lists the two images' functions as the core matches them
//! (`eec_emu::codediff`): changed pairs, all, or those on one side only, and for the selected
//! pair an aligned disassembly with changed and one-sided lines in the diff colours.
//!
//! The Calibration view (CMP3) lists every table, curve, scalar and flag either image's ledger
//! names, found on the other side (`eec_emu::caldiff`), with its values on both sides in units,
//! and copies B's bytes of an entry (or of every entry that differs) into A, which the main
//! window's machine then runs; Undo puts A's bytes back.

use crate::app::{self as app, EecApp};
use crate::hex_window::{top_row, STRIP_W};
use crate::hexmodel::{self, CalFilter, CodeLine, Comparison, FnFilter, FnRow, HexRows, RegionColours as _, Side};
use eec_emu::caldiff::{EntryDiff, Values};
use crate::theme::{self, RegionPalette};
use eec_emu::codediff::{CodeCompare, LineKind};
use eec_emu::compare::DiffKind;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);
const WIDTH: u16 = 16;

pub struct CompareWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    a: Option<Side>,
    b: Side,
    cmp: Option<Comparison>,
    mask_header: bool,
    mask_fill: bool,
    lock: bool,
    /// The selected A address (and its aligned B address).
    sel: Option<(u16, u16)>,
    scroll_a: UniformListScrollHandle,
    scroll_b: UniformListScrollHandle,
    list_scroll: ScrollHandle,
    error: Option<String>,
    view: View,
    /// The functions matched, built when the Functions view is first shown.
    code: Option<CodeCompare>,
    fn_filter: FnFilter,
    /// The selected row of the Functions list (by its A and B entries).
    fn_sel: Option<(Option<u16>, Option<u16>)>,
    lines: Vec<CodeLine>,
    fn_scroll: ScrollHandle,
    code_scroll: UniformListScrollHandle,
    /// The calibration entries, built when the Calibration view is first shown.
    cal: Option<Vec<EntryDiff>>,
    cal_filter: CalFilter,
    cal_sel: Option<String>,
    cal_values: Option<Values>,
    /// A table shows A, B or the change (B − A).
    cal_show: usize,
    cal_scroll: ScrollHandle,
    /// The last copy's outcome.
    cal_note: Option<String>,
    _refresh: Task<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Bytes,
    Functions,
    Calibration,
}

impl View {
    const ALL: [View; 3] = [View::Bytes, View::Functions, View::Calibration];
    fn label(self) -> &'static str {
        match self {
            View::Bytes => "Bytes",
            View::Functions => "Functions",
            View::Calibration => "Calibration",
        }
    }
}

impl CompareWindow {
    pub fn new(app: WeakEntity<EecApp>, b: Side, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<CompareWindow>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut w = CompareWindow {
            app,
            focus,
            a: None,
            b,
            cmp: None,
            mask_header: true,
            mask_fill: true,
            lock: true,
            sel: None,
            scroll_a: UniformListScrollHandle::new(),
            scroll_b: UniformListScrollHandle::new(),
            list_scroll: ScrollHandle::new(),
            error: None,
            view: View::Bytes,
            code: None,
            fn_filter: FnFilter::Changed,
            fn_sel: None,
            lines: Vec::new(),
            fn_scroll: ScrollHandle::new(),
            code_scroll: UniformListScrollHandle::new(),
            cal: None,
            cal_filter: CalFilter::Changed,
            cal_sel: None,
            cal_values: None,
            cal_show: 2,
            cal_scroll: ScrollHandle::new(),
            cal_note: None,
            _refresh: refresh,
        };
        w.recompute(cx);
        w
    }

    /// Takes A from the main window's machine and compares it with B.
    fn recompute(&mut self, cx: &App) {
        let Some(app) = self.app.upgrade() else { return };
        let app = app.read(cx);
        let m = &app.machine;
        let (Some(cpu), Some(rom), Some(map)) = (m.cpu.as_ref(), m.rom.as_ref(), m.region_map()) else {
            self.error = Some("No ROM".into());
            return;
        };
        let a = Side::of_machine(&rom.name, rom.image.len(), cpu, map, m.strategy_key().unwrap_or_default(), m.ledger.map(|l| l.short_name.clone()));
        self.cmp = Some(hexmodel::compare(&a, &self.b, self.mask_header, self.mask_fill));
        self.a = Some(a);
        self.error = None;
        self.code = None;
        self.cal = None;
        match self.view {
            View::Functions => self.build_code(cx),
            View::Calibration => self.build_cal(cx),
            View::Bytes => {}
        }
    }

    /// Finds every ledger entry of either image on the other (through the matched functions
    /// where the ledger and the alignment do not reach).
    fn build_cal(&mut self, cx: &App) {
        if self.cal.is_some() {
            return;
        }
        self.build_code(cx);
        let Some(app) = self.app.upgrade() else { return };
        let (Some(sa), Some(c)) = (&self.a, &self.cmp) else { return };
        let m = &app.read(cx).machine;
        self.cal = Some(hexmodel::cal_entries(m.program(), m.naming_ledger(), sa, &self.b, &c.alignment, self.code.as_ref()));
        let keep = self.cal_sel.clone().filter(|id| self.cal.as_ref().is_some_and(|es| es.iter().any(|e| &e.entry == id)));
        let first = self.cal.as_ref().and_then(|es| es.iter().find(|e| self.cal_filter.keeps(e)).map(|e| e.entry.clone()));
        if let Some(id) = keep.or(first) {
            self.select_cal(id, cx);
        }
    }

    fn select_cal(&mut self, id: String, cx: &App) {
        self.cal_values = None;
        if let (Some(app), Some(sa), Some(es)) = (self.app.upgrade(), &self.a, &self.cal) {
            if let Some(e) = es.iter().find(|e| e.entry == id) {
                let m = &app.read(cx).machine;
                self.cal_values = hexmodel::with_cal(None, m.naming_ledger(), sa, &self.b, |ca, cb| eec_emu::caldiff::values(ca, cb, e));
            }
        }
        self.cal_sel = Some(id);
    }

    /// Copies B's bytes of `ids` into the machine's image, then compares again.
    fn copy_cal(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let (Some(sa), Some(es)) = (&self.a, &self.cal) else { return };
        let plan: Result<Vec<(u16, Vec<u8>)>, String> = {
            let m = &app.read(cx).machine;
            hexmodel::with_cal(None, m.naming_ledger(), sa, &self.b, |ca, cb| es.iter().filter(|e| ids.contains(&e.entry)).map(|e| eec_emu::caldiff::copy_bytes(ca, cb, e)).collect())
        };
        self.cal_note = Some(match plan {
            Ok(plan) => {
                let n = plan.len();
                let r: Result<(), String> = app.update(cx, |a, cx| {
                    let r = plan.iter().try_for_each(|(addr, bytes)| a.machine.poke_cal(*addr, bytes));
                    cx.notify();
                    r
                });
                match r {
                    Ok(()) => format!("Copied {n} from B"),
                    Err(e) => e,
                }
            }
            Err(e) => e,
        });
        self.recompute(cx);
    }

    fn undo_cal(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        app.update(cx, |a, cx| {
            a.machine.undo_cal_edits();
            cx.notify();
        });
        self.cal_note = Some("A's bytes put back".into());
        self.recompute(cx);
    }

    fn cal_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let muted = t.c.muted;
        let mut list = v_flex().id("cmp-cal").w(px(300.)).flex_none().h_full().overflow_y_scroll().track_scroll(&self.cal_scroll).p_2().gap(px(1.)).bg(t.c.list).border_r_1().border_color(theme::border());
        list = list.child(theme::section("Calibration")).child(
            div().pb_1().child(theme::segmented(
                "cmp-cal-filter",
                CalFilter::ALL.iter().map(|f| theme::Segment::new(f.label()).about(crate::glossary::text(&format!("cmpc.{}", f.label())))).collect(),
                CalFilter::ALL.iter().position(|f| *f == self.cal_filter),
                true,
                78.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.cal_filter = CalFilter::ALL[*ix];
                    cx.notify();
                }),
            )),
        );
        let Some(es) = &self.cal else { return list.child(div().text_color(muted).child("No ROM")) };
        let rows: Vec<&EntryDiff> = es.iter().filter(|e| self.cal_filter.keeps(e)).collect();
        if rows.is_empty() {
            list = list.child(div().text_color(muted).child("None"));
        }
        for (i, e) in rows.into_iter().enumerate() {
            let sel = self.cal_sel.as_deref() == Some(e.entry.as_str());
            let detail = match (&e.a, &e.b) {
                (None, _) => "only in B".to_string(),
                (_, None) => "only in A".to_string(),
                _ if e.differs() => format!("{} of {}", e.changed, e.elements),
                _ => "same".to_string(),
            };
            let colour: Hsla = match (&e.a, &e.b) {
                (None, _) => RegionPalette::for_theme(theme::kind()).only_b.into(),
                (_, None) => RegionPalette::for_theme(theme::kind()).only_a.into(),
                _ if e.differs() => t.c.live.into(),
                _ => t.c.text.into(),
            };
            let tip = format!("{}\n{}", e.entry, e.how.map_or_else(|| "Not found in the other image".to_string(), |h| format!("Found by {}", crate::glossary::text(&format!("cmpc.{}", h.name())))));
            let id = e.entry.clone();
            list = list.child(
                h_flex()
                    .id(("cmp-cal-row", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .when(sel, |d| d.bg(t.c.selected).text_color(t.c.on_selected))
                    .when(!sel, |d| d.hover(|s| s.bg(t.c.hover)))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().when(!sel, |d| d.text_color(colour)).child(e.name.clone().unwrap_or_else(|| e.entry.clone())))
                    .child(div().flex_none().font_family(theme::mono()).when(!sel, |d| d.text_color(muted)).child(detail))
                    .tooltip(theme::tip(tip))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select_cal(id.clone(), cx);
                        cx.notify();
                    })),
            );
        }
        list
    }

    fn cal_detail(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, live) = (t.c.muted, t.c.live);
        let pal = RegionPalette::for_theme(theme::kind());
        let mut pane = v_flex().id("cmp-cal-detail").flex_1().min_w_0().h_full().overflow_y_scroll().p_3().gap_2().bg(t.c.list);
        let e = self.cal.as_ref().and_then(|es| es.iter().find(|e| Some(&e.entry) == self.cal_sel.as_ref()));
        let Some(e) = e else { return pane.child(div().text_color(muted).child("Choose an entry")) };
        let span = |r: &Option<eec_emu::regions::Region>| r.as_ref().map_or_else(|| "none".to_string(), |r| format!("{:04X}-{:04X}", r.lo, r.hi));
        let edits = self.app.upgrade().map_or(0, |a| a.read(cx).machine.cal_edits.len());
        let changed_ids: Vec<String> = self.cal.as_ref().map(|es| es.iter().filter(|e| e.differs()).map(|e| e.entry.clone()).collect()).unwrap_or_default();
        let one = vec![e.entry.clone()];
        let can_copy = e.a.is_some() && e.b.is_some() && e.differs();
        pane = pane
            .child(h_flex().gap_3().child(div().text_size(px(t.t_ui + 2.0)).child(e.name.clone().unwrap_or_else(|| e.entry.clone()))).child(div().font_family(theme::mono()).text_color(muted).child(e.entry.clone())))
            .child(
                h_flex()
                    .gap_3()
                    .font_family(theme::mono())
                    .text_color(t.c.text_2)
                    .child(format!("A {}  B {}", span(&e.a), span(&e.b)))
                    .child(e.how.map_or_else(String::new, |h| {
                        format!("found by {}", match h {
                            eec_emu::caldiff::How::Ledger => "name",
                            eec_emu::caldiff::How::Alignment => "byte alignment",
                            eec_emu::caldiff::How::Code => "matched code",
                        })
                    }))
                    .child(if e.differs() { format!("{} of {} differ", e.changed, e.elements) } else { String::new() }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(theme::tipped("cmp-copy-tip", theme::main_action(Button::new("cmp-copy").xsmall().label("Copy B to A").tab_stop(false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.copy_cal(one.clone(), cx);
                        cx.notify();
                    })), can_copy), theme::gloss("cmp.Copy B to A")))
                    .child(theme::tipped("cmp-copy-all-tip", Button::new("cmp-copy-all").xsmall().label(format!("Copy all {} changed", changed_ids.len())).tab_stop(false).disabled(changed_ids.is_empty()).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.copy_cal(changed_ids.clone(), cx);
                        cx.notify();
                    })), theme::gloss("cmp.Copy all changed")))
                    .child(theme::tipped("cmp-undo-tip", Button::new("cmp-undo").xsmall().label(format!("Undo copies ({edits})")).tab_stop(false).disabled(edits == 0).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.undo_cal(cx);
                        cx.notify();
                    })), theme::gloss("cmp.Undo copies")))
                    .when_some(self.cal_note.clone(), |d, n| d.child(div().text_color(muted).child(n))),
            );
        let cell_w = px(52.);
        match &self.cal_values {
            Some(Values::Table { rows, cols, row_name, col_name, unit, a, b }) => {
                let show = self.cal_show;
                pane = pane.child(
                    h_flex().gap_3().child(theme::segmented(
                        "cmp-cal-show",
                        ["A", "B", "Change"].iter().map(|v| theme::Segment::new(*v).about(crate::glossary::text(&format!("cmpc.show {v}")))).collect(),
                        Some(show),
                        true,
                        64.0,
                        cx.listener(|this, ix: &usize, _, cx| {
                            this.cal_show = *ix;
                            cx.notify();
                        }),
                    ))
                    .child(div().text_color(muted).child(format!("{unit}; rows {row_name}, columns {col_name}"))),
                );
                let nc = cols.len().max(1);
                let mut grid = v_flex().font_family(theme::mono()).child(
                    h_flex().child(div().w(cell_w)).children(cols.iter().map(|c| div().w(cell_w).text_color(muted).child(hexmodel::number(*c, 2)))),
                );
                for (r, label) in rows.iter().enumerate() {
                    let mut line = h_flex().child(div().w(cell_w).text_color(muted).child(hexmodel::number(*label, 2)));
                    for c in 0..nc {
                        let i = r * nc + c;
                        let (x, y) = (a.get(i).copied().unwrap_or(0.0), b.get(i).copied().unwrap_or(0.0));
                        let differs = x != y;
                        let text = match show {
                            0 => hexmodel::number(x, 2),
                            1 => hexmodel::number(y, 2),
                            _ if differs => hexmodel::number(y - x, 2),
                            _ => "·".to_string(),
                        };
                        line = line.child(div().w(cell_w).text_color(if differs { live } else if show == 2 { muted } else { t.c.text }).child(text));
                    }
                    grid = grid.child(line);
                }
                pane = pane.child(grid);
            }
            Some(Values::Curve { x_unit, y_unit, a, b }) => {
                let (ca, cb): (Hsla, Hsla) = (pal.only_a.into(), pal.only_b.into());
                let (pa, pb) = (a.clone(), b.clone());
                let plot = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let all: Vec<(f64, f64)> = pa.iter().chain(&pb).copied().collect();
                        if all.is_empty() {
                            return;
                        }
                        let (x0, x1) = all.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
                        let (y0, y1) = all.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
                        let (w, h) = (f32::from(bounds.size.width) - 16.0, f32::from(bounds.size.height) - 16.0);
                        let at = |p: (f64, f64)| {
                            let fx = if x1 > x0 { (p.0 - x0) / (x1 - x0) } else { 0.5 };
                            let fy = if y1 > y0 { (p.1 - y0) / (y1 - y0) } else { 0.5 };
                            point(bounds.origin.x + px(8.0 + fx as f32 * w), bounds.origin.y + px(8.0 + (1.0 - fy as f32) * h))
                        };
                        for (pts, colour) in [(&pa, ca), (&pb, cb)] {
                            if pts.len() < 2 {
                                continue;
                            }
                            let mut p = PathBuilder::stroke(px(2.));
                            p.move_to(at(pts[0]));
                            for q in &pts[1..] {
                                p.line_to(at(*q));
                            }
                            if let Ok(path) = p.build() {
                                window.paint_path(path, colour);
                            }
                        }
                    },
                )
                .w(px(520.))
                .h(px(220.));
                pane = pane
                    .child(h_flex().gap_3().child(div().text_color(ca).child("A")).child(div().text_color(cb).child("B")).child(div().text_color(muted).child(format!("x in {x_unit}, y in {y_unit}"))))
                    .child(div().w(px(520.)).h(px(220.)).border_1().border_color(theme::border()).child(plot));
                let n = a.len().max(b.len());
                let mut pts = v_flex().font_family(theme::mono());
                for i in 0..n {
                    let f = |v: Option<&(f64, f64)>| v.map_or_else(|| "-".to_string(), |p| format!("{}, {}", hexmodel::number(p.0, 2), hexmodel::number(p.1, 2)));
                    let differs = a.get(i) != b.get(i);
                    pts = pts.child(h_flex().gap_3().when(differs, |d| d.text_color(live)).child(div().w(px(200.)).child(format!("A {}", f(a.get(i))))).child(format!("B {}", f(b.get(i)))));
                }
                pane = pane.child(pts);
            }
            Some(Values::Scalar { unit, a, b }) => {
                let mut list = v_flex().font_family(theme::mono());
                for i in 0..a.len().max(b.len()) {
                    let f = |v: Option<&f64>| v.map_or_else(|| "-".to_string(), |x| format!("{} {unit}", hexmodel::number(*x, 3)));
                    let differs = a.get(i) != b.get(i);
                    list = list.child(h_flex().gap_3().when(differs, |d| d.text_color(live)).child(div().w(px(200.)).child(format!("A {}", f(a.get(i))))).child(format!("B {}", f(b.get(i)))));
                }
                pane = pane.child(list);
            }
            Some(Values::Flag { bit, a, b }) => {
                let f = |v: bool| if v { "set" } else { "clear" };
                pane = pane.child(div().font_family(theme::mono()).when(a != b, |d| d.text_color(live)).child(format!("bit {bit}: A {}, B {}", f(*a), f(*b))));
            }
            None => pane = pane.child(div().text_color(muted).child("No values: the entry is in one image only")),
        }
        pane
    }

    /// Matches the two images' functions (A from the machine's program database).
    fn build_code(&mut self, cx: &App) {
        if self.code.is_some() {
            return;
        }
        let Some(app) = self.app.upgrade() else { return };
        let (Some(sa), Some(c)) = (&self.a, &self.cmp) else { return };
        let Some(prog) = app.read(cx).machine.program() else { return };
        self.code = hexmodel::code_compare(prog, sa, &self.b, &c.alignment);
        let sel = self.fn_sel.and_then(|(a, _)| a);
        self.fn_sel = None;
        match sel {
            Some(a) => self.select_fn(Some(a), None),
            None => {
                if let Some(r) = self.code.as_ref().and_then(|cc| hexmodel::fn_rows(cc, self.fn_filter).into_iter().next()) {
                    self.select_fn(r.a, r.b);
                }
            }
        }
    }

    fn select_fn(&mut self, a: Option<u16>, b: Option<u16>) {
        self.fn_sel = Some((a, b));
        self.lines = match (&self.code, &self.a, a) {
            (Some(cc), Some(sa), Some(a)) => hexmodel::code_lines(cc, sa, &self.b, a),
            _ => Vec::new(),
        };
        // Open on the first difference (a long function's may be far down).
        match self.lines.iter().position(|l| l.line.kind != LineKind::Same) {
            Some(i) => self.code_scroll.scroll_to_item_strict(i, ScrollStrategy::Center),
            None => self.code_scroll.scroll_to_item_strict(0, ScrollStrategy::Top),
        }
    }

    /// The next (or previous) row of the Functions list, wrapping.
    fn step_fn(&mut self, back: bool) {
        let Some(cc) = &self.code else { return };
        let rows = hexmodel::fn_rows(cc, self.fn_filter);
        if rows.is_empty() {
            return;
        }
        let at = rows.iter().position(|r| Some((r.a, r.b)) == self.fn_sel);
        let i = match (at, back) {
            (None, _) => 0,
            (Some(i), false) => (i + 1) % rows.len(),
            (Some(i), true) => (i + rows.len() - 1) % rows.len(),
        };
        let (a, b) = (rows[i].a, rows[i].b);
        self.select_fn(a, b);
    }

    fn line_colour(kind: LineKind) -> Hsla {
        let t = theme::tok();
        let pal = RegionPalette::for_theme(theme::kind());
        match kind {
            LineKind::Same => t.c.text.into(),
            LineKind::Changed => t.c.live.into(),
            LineKind::OnlyA => pal.only_a.into(),
            LineKind::OnlyB => pal.only_b.into(),
        }
    }

    fn fn_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let muted = t.c.muted;
        let mut list = v_flex().id("cmp-fns").w(px(300.)).flex_none().h_full().overflow_y_scroll().track_scroll(&self.fn_scroll).p_2().gap(px(1.)).bg(t.c.list).border_r_1().border_color(theme::border());
        list = list.child(theme::section("Functions")).child(
            div().pb_1().child(theme::segmented(
                "cmp-fn-filter",
                FnFilter::ALL.iter().map(|f| theme::Segment::new(f.label()).about(crate::glossary::text(&format!("cmpf.{}", f.label())))).collect(),
                FnFilter::ALL.iter().position(|f| *f == self.fn_filter),
                true,
                78.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.fn_filter = FnFilter::ALL[*ix];
                    cx.notify();
                }),
            )),
        );
        let Some(cc) = &self.code else {
            return list.child(div().text_color(muted).child(if self.a.is_some() { "No program database for B" } else { "No ROM" }));
        };
        let rows: Vec<FnRow> = hexmodel::fn_rows(cc, self.fn_filter);
        if rows.is_empty() {
            list = list.child(div().text_color(muted).child("None"));
        }
        for (i, r) in rows.into_iter().enumerate() {
            let sel = self.fn_sel == Some((r.a, r.b));
            let addr = |x: Option<u16>| x.map_or_else(|| "----".to_string(), |x| format!("{x:04X}"));
            let detail = match r.state {
                LineKind::OnlyA => "only in A".to_string(),
                LineKind::OnlyB => "only in B".to_string(),
                _ => format!("{:.0} %", r.similarity * 100.0),
            };
            let tip = match r.round {
                Some(round) => format!("A {} and B {}\nMatched by {}", addr(r.a), addr(r.b), crate::glossary::text(&format!("cmpf.{}", round.name()))),
                None => format!("{} {}\nNo match in the other image", if r.a.is_some() { "A" } else { "B" }, addr(r.a.or(r.b))),
            };
            let (a, b) = (r.a, r.b);
            list = list.child(
                h_flex()
                    .id(("cmp-fn", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .when(sel, |d| d.bg(t.c.selected).text_color(t.c.on_selected))
                    .when(!sel, |d| d.hover(|s| s.bg(t.c.hover)))
                    .font_family(theme::mono())
                    .child(div().flex_none().when(!sel, |d| d.text_color(Self::line_colour(r.state))).child(format!("{}  {}", addr(r.a), addr(r.b))))
                    .child(div().flex_1())
                    .child(div().flex_none().when(!sel, |d| d.text_color(muted)).child(detail))
                    .tooltip(theme::tip(tip))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select_fn(a, b);
                        cx.notify();
                    })),
            );
        }
        list
    }

    fn code_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let t = theme::tok();
        let muted = t.c.muted;
        let addr_w = px(t.t_ui * theme::MONO_ADVANCE * 6.0);
        range
            .filter_map(|i| self.lines.get(i).map(|l| (i, l.clone())))
            .map(|(i, l)| {
                let colour = Self::line_colour(l.line.kind);
                let addr = |x: Option<u16>| x.map_or_else(String::new, |x| format!("{x:04X}"));
                let (a, b) = (l.line.a, l.line.b);
                let is_sel = self.sel.is_some_and(|s| Some(s.0) == a && Some(s.1) == b);
                h_flex()
                    .id(("cmp-line", i))
                    .h(px(t.row))
                    .w_full()
                    .font_family(theme::mono())
                    .text_size(px(t.t_ui))
                    .whitespace_nowrap()
                    .when(is_sel, |d| d.bg(t.c.selected))
                    .child(div().w(addr_w).flex_none().text_color(muted).child(addr(a)))
                    .child(div().flex_1().min_w_0().overflow_hidden().text_color(colour).child(l.a_text))
                    .child(div().w(addr_w).flex_none().text_color(muted).child(addr(b)))
                    .child(div().flex_1().min_w_0().overflow_hidden().text_color(colour).child(l.b_text))
                    .child(div().w(px(80.)).flex_none().text_color(muted).child(l.line.why.unwrap_or("")))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        // Selects the line's bytes, so the Bytes view opens on them.
                        if let (Some(a), Some(b)) = (a, b) {
                            this.go(a, b);
                        } else if let Some(a) = a {
                            this.sel = Some((a, this.cmp.as_ref().and_then(|c| c.alignment.b_of(a)).unwrap_or(a)));
                        } else if let Some(b) = b {
                            this.sel = Some((this.sel.map_or(0, |s| s.0), b));
                        }
                        cx.notify();
                    }))
            })
            .collect()
    }

    fn code_pane(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let c = t.c;
        let head = |label: &'static str, key: &'static str| div().id(key).flex_1().text_color(c.text_2).child(label).tooltip(theme::gloss(key));
        let addr_w = px(t.t_ui * theme::MONO_ADVANCE * 6.0);
        let header = h_flex()
            .h(px(t.row))
            .px_2()
            .font_family(theme::mono())
            .border_b_1()
            .border_color(theme::border())
            .child(div().w(addr_w).flex_none())
            .child(head("A", "cmp.A"))
            .child(div().w(addr_w).flex_none())
            .child(head("B", "cmp.B"))
            .child(div().w(px(80.)).flex_none().text_color(c.text_2).child("Change"));
        let list = uniform_list("cmp-code", self.lines.len(), cx.processor(Self::code_rows)).track_scroll(&self.code_scroll).size_full();
        v_flex().flex_1().min_w_0().h_full().bg(c.list).child(header).child(div().relative().flex_1().min_h_0().px_2().child(list).vertical_scrollbar(&self.code_scroll))
    }

    fn rows(side: &Side) -> HexRows {
        HexRows::new(side.first, side.last, WIDTH, side.first)
    }

    /// Selects A address `a` (and its aligned B address) and scrolls both panes to it.
    fn go(&mut self, a: u16, b: u16) {
        self.sel = Some((a, b));
        if let Some(sa) = &self.a {
            self.scroll_a.scroll_to_item_strict(Self::rows(sa).row_of(a), ScrollStrategy::Center);
        }
        self.scroll_b.scroll_to_item_strict(Self::rows(&self.b).row_of(b), ScrollStrategy::Center);
    }

    fn step(&mut self, back: bool) {
        let from = self.sel.map_or(0, |s| s.0);
        if let Some((a, b)) = self.cmp.as_ref().and_then(|c| c.step(from, back)) {
            self.go(a, b);
        }
    }

    fn pane_rows(&self, side_b: bool, range: Range<usize>, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let (Some(sa), Some(c)) = (&self.a, &self.cmp) else { return Vec::new() };
        let side = if side_b { &self.b } else { sa };
        let rows = Self::rows(side);
        let t = theme::tok();
        let pal = RegionPalette::for_theme(theme::kind());
        let (muted, sel_bg, sel_fg) = (t.c.muted, t.c.selected, t.c.on_selected);
        let sel = self.sel.map(|(a, b)| if side_b { b } else { a });
        let id = if side_b { "cmp-b" } else { "cmp-a" };
        range
            .map(|r| {
                let mut row = h_flex().id((id, r)).h(px(t.row)).font_family(theme::mono()).text_size(px(t.t_ui)).whitespace_nowrap();
                row = row.child(div().w(px(t.t_ui * theme::MONO_ADVANCE * 6.0)).text_color(muted).child(format!("{:04X}", rows.row_start(r).max(0))));
                for x in rows.row(r) {
                    let x = x as u16;
                    let byte = side.bytes[x as usize];
                    let diff = hexmodel::diff_at(&c.diffs, x, side_b);
                    let is_sel = sel == Some(x);
                    let colour = pal.of_diff(t, diff, side.map.at(x).kind);
                    row = row.child(
                        div()
                            .id((if side_b { "cmp-byte-b" } else { "cmp-byte-a" }, x as usize))
                            .w(px(t.t_ui * theme::MONO_ADVANCE * 3.0))
                            .text_color(if is_sel { sel_fg } else { colour })
                            .when(is_sel, |d| d.bg(sel_bg))
                            .when(diff.is_some() && !is_sel, |d| d.underline())
                            .child(format!(" {byte:02X}"))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    let (a, b) = match (&this.cmp, side_b) {
                                        (Some(c), false) => (x, c.alignment.b_of(x).unwrap_or(x)),
                                        _ => (x, x),
                                    };
                                    this.sel = Some(if side_b { (a, x) } else { (a, b) });
                                    cx.notify();
                                }),
                            ),
                    );
                }
                row
            })
            .collect()
    }

    fn rows_a(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        self.pane_rows(false, range, cx)
    }

    fn rows_b(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        self.pane_rows(true, range, cx)
    }

    fn strip(&self, side_b: bool) -> Stateful<Div> {
        let (Some(sa), Some(c)) = (&self.a, &self.cmp) else { return div().id("cmp-strip") };
        let side = if side_b { &self.b } else { sa };
        let t = theme::tok();
        let pal = RegionPalette::for_theme(theme::kind());
        let cells = hexmodel::strip(&side.map, side.first, side.last, 512, &c.diffs, side_b);
        let colours: Vec<Hsla> = cells.iter().map(|k| pal.of_diff(t, k.diff, k.kind).into()).collect();
        div()
            .id(if side_b { "cmp-strip-b" } else { "cmp-strip-a" })
            .w(px(STRIP_W))
            .h_full()
            .flex_none()
            .tooltip(theme::gloss("cmp.Overview"))
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        let h = b.size.height / colours.len().max(1) as f32;
                        for (i, c) in colours.iter().enumerate() {
                            window.paint_quad(fill(Bounds { origin: point(b.origin.x, b.origin.y + h * i as f32), size: size(b.size.width, h.max(px(1.))) }, *c));
                        }
                    },
                )
                .size_full(),
            )
    }

    fn region_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let muted = t.c.muted;
        let mut list = v_flex().id("cmp-regions").w(px(300.)).flex_none().h_full().overflow_y_scroll().track_scroll(&self.list_scroll).p_2().gap(px(1.)).bg(t.c.list).border_r_1().border_color(theme::border());
        let Some(c) = &self.cmp else { return list };
        list = list.child(theme::section("Differences"));
        if c.regions.is_empty() && c.only_b.is_empty() {
            list = list.child(div().text_color(muted).child("None"));
        }
        for (i, d) in c.regions.iter().enumerate() {
            let r = &d.region;
            let name = r.name.clone().or_else(|| r.entry.clone()).unwrap_or_else(|| r.kind.name().to_string());
            let detail = match (d.cells, d.max_delta) {
                (Some(n), Some(m)) => format!("{n} cells, {}", hexmodel::compact(m)),
                (None, Some(m)) => format!("{} bytes, {}", d.changed, hexmodel::compact(m)),
                _ => format!("{} bytes", d.changed),
            };
            let (a, b) = (r.lo, d.b_lo.unwrap_or(r.lo));
            let first = c.diffs.iter().find(|x| x.kind != DiffKind::OnlyB && x.a >= r.lo as u32 && x.a <= r.hi as u32).map_or((a, b), |x| (x.a as u16, x.b as u16));
            list = list.child(
                h_flex()
                    .id(("cmp-region", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.c.hover))
                    .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_ellipsis().child(name))
                    .child(div().flex_none().font_family(theme::mono()).text_color(muted).child(detail))
                    .tooltip(theme::tip(format!("{}\n{:04X}-{:04X} {}", r.entry.clone().unwrap_or_else(|| r.kind.name().into()), r.lo, r.hi, hexmodel::layout_text(r))))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.go(first.0, first.1);
                        cx.notify();
                    })),
            );
        }
        if !c.only_b.is_empty() {
            list = list.child(theme::section("Only in B"));
            for (i, (r, n)) in c.only_b.iter().enumerate() {
                let lo = r.lo;
                list = list.child(
                    h_flex()
                        .id(("cmp-only-b", i))
                        .gap_2()
                        .px_1()
                        .cursor_pointer()
                        .hover(|s| s.bg(t.c.hover))
                        .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_ellipsis().child(r.name.clone().unwrap_or_else(|| r.kind.name().to_string())))
                        .child(div().flex_none().font_family(theme::mono()).text_color(muted).child(format!("{n} bytes")))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.sel = Some((this.sel.map_or(0, |s| s.0), lo));
                            this.scroll_b.scroll_to_item_strict(Self::rows(&this.b).row_of(lo), ScrollStrategy::Center);
                            cx.notify();
                        })),
                );
            }
        }
        list
    }
}

impl Render for CompareWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        if self.a.is_none() {
            self.recompute(cx);
        }
        // B follows A's scroll through the alignment.
        if let (true, Some(sa), Some(cmp)) = (self.lock, &self.a, &self.cmp) {
            let top = Self::rows(sa).row_start(top_row(&self.scroll_a)).max(sa.first as i64) as u16;
            let b = cmp.alignment.b_of(top).unwrap_or(top);
            let row_b = Self::rows(&self.b).row_of(b);
            if top_row(&self.scroll_b) != row_b {
                self.scroll_b.scroll_to_item_strict(row_b, ScrollStrategy::Top);
            }
        }
        let chip = |label: &str, s: Option<&Side>| {
            let text = s.map_or_else(String::new, |s| {
                let cal = if s.calibration.is_empty() { String::new() } else { format!("  cal {}", s.calibration) };
                format!("{label}  {}  {}{cal}{}", s.name, s.strategy, s.ledger.as_ref().map(|l| format!("  {l}")).unwrap_or_default())
            });
            div().px_2().rounded(px(t.r)).bg(c.raised).font_family(theme::mono()).whitespace_nowrap().child(text)
        };
        match self.view {
            View::Functions => self.build_code(cx),
            View::Calibration => self.build_cal(cx),
            View::Bytes => {}
        }
        let functions = self.view == View::Functions;
        let calibration = self.view == View::Calibration;
        let summary = match (&self.code, functions) {
            _ if calibration => self.cal.as_ref().map_or_else(String::new, |es| {
                let found = es.iter().filter(|e| e.a.is_some() && e.b.is_some()).count();
                format!("{} entries, {} differ, {} in one image only", es.len(), es.iter().filter(|e| e.differs()).count(), es.len() - found)
            }),
            (Some(cc), true) => {
                let changed = cc.pairs.iter().filter(|p| !p.counts.identical()).count();
                format!("{} matched, {changed} changed, {} only in A, {} only in B", cc.pairs.len(), cc.only_a.len(), cc.only_b.len())
            }
            _ => self.cmp.as_ref().map_or_else(String::new, |k| format!("{} changed, {} only in A, {} only in B", k.changed, k.only_a_bytes, k.only_b_bytes)),
        };
        let check = |id: &'static str, label: &'static str, on: bool, f: fn(&mut CompareWindow, bool), cx: &mut Context<Self>| {
            theme::tipped(
                format!("{id}-tip"),
                Checkbox::new(id).xsmall().tab_stop(false).label(label).checked(on).on_click(cx.listener(move |this, v: &bool, _, cx| {
                    f(this, *v);
                    this.recompute(cx);
                    cx.notify();
                })),
                theme::gloss(&format!("cmp.{label}")),
            )
        };
        // Two rows: what is compared, then the view and its controls.
        let ids = h_flex()
            .px_2()
            .pt_1()
            .gap_3()
            .bg(c.surface)
            .child(chip("A", self.a.as_ref()).id("cmp-chip-a").tooltip(theme::gloss("cmp.A")))
            .child(chip("B", Some(&self.b)).id("cmp-chip-b").tooltip(theme::gloss("cmp.B")));
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_3()
            .bg(c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(theme::segmented(
                "cmp-view",
                View::ALL.iter().map(|v| theme::Segment::new(v.label()).about(crate::glossary::text(&format!("cmp.{}", v.label())))).collect(),
                View::ALL.iter().position(|v| *v == self.view),
                true,
                84.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.view = View::ALL[*ix];
                    cx.notify();
                }),
            ))
            .child(div().id("cmp-summary").font_family(theme::mono()).text_color(c.text_2).child(summary).tooltip(theme::gloss(if calibration { "cmp.Calibration summary" } else if functions { "cmp.Function summary" } else { "cmp.Summary" })))
            .child(div().flex_1())
            .when(self.view == View::Bytes, |d| {
                d.child(check("cmp-mask-header", "Mask header", self.mask_header, |w, v| w.mask_header = v, cx))
                    .child(check("cmp-mask-fill", "Mask fill", self.mask_fill, |w, v| w.mask_fill = v, cx))
                    .child(theme::tipped(
                        "cmp-lock-tip",
                        Checkbox::new("cmp-lock").xsmall().tab_stop(false).label("Lock scroll").checked(self.lock).on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.lock = *v;
                            cx.notify();
                        })),
                        theme::gloss("cmp.Lock scroll"),
                    ))
            })
            .when(!calibration, |d| d.child(theme::tipped(
                "cmp-prev-tip",
                Button::new("cmp-prev").xsmall().label("Previous").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.view == View::Functions { this.step_fn(true) } else { this.step(true) }
                    cx.notify();
                })),
                theme::gloss(if functions { "cmp.Previous function" } else { "cmp.Previous" }),
            )))
            .when(!calibration, |d| d.child(theme::tipped(
                "cmp-next-tip",
                Button::new("cmp-next").xsmall().label("Next").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.view == View::Functions { this.step_fn(false) } else { this.step(false) }
                    cx.notify();
                })),
                theme::gloss(if functions { "cmp.Next function" } else { "cmp.Next" }),
            )));
        let fn_footer = match (functions, &self.code, self.fn_sel) {
            (true, Some(cc), Some((Some(a), _))) => cc.pair_of_a(a).map(|p| {
                let k = p.counts;
                format!("A {:04X}  B {:04X}  matched by {}  {} same, {} changed, {} only in A, {} only in B", p.a, p.b, p.round.name(), k.same, k.changed, k.only_a, k.only_b)
            }),
            _ => None,
        };
        let footer = match (&self.a, self.sel) {
            _ if fn_footer.is_some() => fn_footer.unwrap_or_default(),
            (Some(sa), Some((a, b))) => format!(
                "A {a:04X} = {:02X}  B {b:04X} = {:02X}  {}",
                sa.bytes[a as usize],
                self.b.bytes[b as usize],
                sa.map.describe(a)
            ),
            _ => self.error.clone().unwrap_or_default(),
        };
        let count_a = self.a.as_ref().map_or(0, |s| Self::rows(s).count());
        let count_b = Self::rows(&self.b).count();
        let list_a = uniform_list("cmp-rows-a", count_a, cx.processor(Self::rows_a)).track_scroll(&self.scroll_a).size_full();
        let list_b = uniform_list("cmp-rows-b", count_b, cx.processor(Self::rows_b)).track_scroll(&self.scroll_b).size_full();
        let pane = |list: UniformList, scroll: &UniformListScrollHandle| div().relative().flex_1().min_w_0().h_full().px_2().bg(c.list).child(list).vertical_scrollbar(scroll);
        let body = if calibration {
            h_flex().flex_1().min_h_0().child(self.cal_list(cx)).child(self.cal_detail(cx))
        } else if functions {
            h_flex().flex_1().min_h_0().child(self.fn_list(cx)).child(self.code_pane(cx))
        } else {
            let regions = self.region_list(cx);
            let (strip_a, strip_b) = (self.strip(false), self.strip(true));
            h_flex()
                .flex_1()
                .min_h_0()
                .child(regions)
                .child(pane(list_a, &self.scroll_a))
                .child(strip_a)
                .child(div().w(px(2.)).h_full().bg(c.border))
                .child(strip_b)
                .child(pane(list_b, &self.scroll_b))
        };
        let root = v_flex()
            .id("compare-window")
            .key_context("EecUi")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &app::Blur, window, cx| window.focus(&this.focus, cx)))
            .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| cx.notify()));
        app::forward_app_actions(root, &self.app)
            .size_full()
            .bg(c.bg)
            .text_color(c.text)
            .text_size(px(t.t_ui))
            .child(ids)
            .child(top)
            .child(body)
            .child(div().id("cmp-footer").px_2().h(px(t.row)).bg(c.surface).border_t_1().border_color(theme::border()).font_family(theme::mono()).text_color(c.text_2).whitespace_nowrap().child(footer).tooltip(theme::gloss("cmp.Selection")))
    }
}

/// The text of the Compare window's title.
pub fn title(b: &Side) -> String {
    format!("Compare with {}", b.name)
}
