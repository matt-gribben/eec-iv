//! The Compare window (`docs/plans/strategy-compare.md` CMP1): the loaded image (A, as the main
//! window has it) and another ROM (B) side by side, as ImHex's diff view shows two files: two hex
//! panes with B's scroll locked to A's through the alignment, an overview strip for each, the
//! regions that differ, and next and previous difference. The alignment, masks and region diffs
//! are the core's (`eec_emu::compare`, through `hexmodel::compare`).
//!
//! The Functions view (CMP2) lists the two images' functions as the core matches them
//! (`eec_emu::codediff`): changed pairs, all, or those on one side only, and for the selected
//! pair an aligned disassembly with changed and one-sided lines in the diff colours.

use crate::app::{self as app, EecApp};
use crate::hex_window::{top_row, STRIP_W};
use crate::hexmodel::{self, CodeLine, Comparison, FnFilter, FnRow, HexRows, RegionColours as _, Side};
use crate::theme::{self, RegionPalette};
use eec_emu::codediff::{CodeCompare, LineKind};
use eec_emu::compare::DiffKind;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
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
    /// The Functions view is showing (else Bytes).
    functions: bool,
    /// The functions matched, built when the Functions view is first shown.
    code: Option<CodeCompare>,
    fn_filter: FnFilter,
    /// The selected row of the Functions list (by its A and B entries).
    fn_sel: Option<(Option<u16>, Option<u16>)>,
    lines: Vec<CodeLine>,
    fn_scroll: ScrollHandle,
    code_scroll: UniformListScrollHandle,
    _refresh: Task<()>,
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
            functions: false,
            code: None,
            fn_filter: FnFilter::Changed,
            fn_sel: None,
            lines: Vec::new(),
            fn_scroll: ScrollHandle::new(),
            code_scroll: UniformListScrollHandle::new(),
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
        if self.functions {
            self.build_code(cx);
        }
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
        if self.functions {
            self.build_code(cx);
        }
        let summary = match (&self.code, self.functions) {
            (Some(cc), true) => {
                let changed = cc.pairs.iter().filter(|p| !p.counts.identical()).count();
                format!("{} matched, {changed} changed, {} only in A, {} only in B", cc.pairs.len(), cc.only_a.len(), cc.only_b.len())
            }
            _ => self.cmp.as_ref().map_or_else(String::new, |k| format!("{} changed, {} only in A, {} only in B", k.changed, k.only_a_bytes, k.only_b_bytes)),
        };
        let functions = self.functions;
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
                ["Bytes", "Functions"].iter().map(|v| theme::Segment::new(*v).about(crate::glossary::text(&format!("cmp.{v}")))).collect(),
                Some(usize::from(functions)),
                true,
                78.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.functions = *ix == 1;
                    cx.notify();
                }),
            ))
            .child(div().id("cmp-summary").font_family(theme::mono()).text_color(c.text_2).child(summary).tooltip(theme::gloss(if functions { "cmp.Function summary" } else { "cmp.Summary" })))
            .child(div().flex_1())
            .when(!functions, |d| {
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
            .child(theme::tipped(
                "cmp-prev-tip",
                Button::new("cmp-prev").xsmall().label("Previous").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.functions { this.step_fn(true) } else { this.step(true) }
                    cx.notify();
                })),
                theme::gloss(if functions { "cmp.Previous function" } else { "cmp.Previous" }),
            ))
            .child(theme::tipped(
                "cmp-next-tip",
                Button::new("cmp-next").xsmall().label("Next").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.functions { this.step_fn(false) } else { this.step(false) }
                    cx.notify();
                })),
                theme::gloss(if functions { "cmp.Next function" } else { "cmp.Next" }),
            ));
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
        let body = if functions {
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
