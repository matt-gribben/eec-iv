//! The Compare window (`docs/plans/strategy-compare.md` CMP1): the loaded image (A, as the main
//! window has it) and another ROM (B) side by side, as ImHex's diff view shows two files: two hex
//! panes with B's scroll locked to A's through the alignment, an overview strip for each, the
//! regions that differ, and next and previous difference. The alignment, masks and region diffs
//! are the core's (`eec_emu::compare`, through `hexmodel::compare`).

use crate::app::{self as app, EecApp};
use crate::hex_window::{top_row, STRIP_W};
use crate::hexmodel::{self, Comparison, HexRows, RegionColours as _, Side};
use crate::theme::{self, RegionPalette};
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
        let summary = self.cmp.as_ref().map_or_else(String::new, |k| format!("{} changed, {} only in A, {} only in B", k.changed, k.only_a_bytes, k.only_b_bytes));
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
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_3()
            .bg(c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(chip("A", self.a.as_ref()).id("cmp-chip-a").tooltip(theme::gloss("cmp.A")))
            .child(chip("B", Some(&self.b)).id("cmp-chip-b").tooltip(theme::gloss("cmp.B")))
            .child(div().id("cmp-summary").font_family(theme::mono()).text_color(c.text_2).child(summary).tooltip(theme::gloss("cmp.Summary")))
            .child(div().flex_1())
            .child(check("cmp-mask-header", "Mask header", self.mask_header, |w, v| w.mask_header = v, cx))
            .child(check("cmp-mask-fill", "Mask fill", self.mask_fill, |w, v| w.mask_fill = v, cx))
            .child(theme::tipped(
                "cmp-lock-tip",
                Checkbox::new("cmp-lock").xsmall().tab_stop(false).label("Lock scroll").checked(self.lock).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.lock = *v;
                    cx.notify();
                })),
                theme::gloss("cmp.Lock scroll"),
            ))
            .child(theme::tipped(
                "cmp-prev-tip",
                Button::new("cmp-prev").xsmall().label("Previous").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.step(true);
                    cx.notify();
                })),
                theme::gloss("cmp.Previous"),
            ))
            .child(theme::tipped(
                "cmp-next-tip",
                Button::new("cmp-next").xsmall().label("Next").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.step(false);
                    cx.notify();
                })),
                theme::gloss("cmp.Next"),
            ));
        let footer = match (&self.a, self.sel) {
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
        let regions = self.region_list(cx);
        let (strip_a, strip_b) = (self.strip(false), self.strip(true));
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
            .child(top)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(regions)
                    .child(pane(list_a, &self.scroll_a))
                    .child(strip_a)
                    .child(div().w(px(2.)).h_full().bg(c.border))
                    .child(strip_b)
                    .child(pane(list_b, &self.scroll_b)),
            )
            .child(div().id("cmp-footer").px_2().h(px(t.row)).bg(c.surface).border_t_1().border_color(theme::border()).font_family(theme::mono()).text_color(c.text_2).whitespace_nowrap().child(footer).tooltip(theme::gloss("cmp.Selection")))
    }
}

/// The text of the Compare window's title.
pub fn title(b: &Side) -> String {
    format!("Compare with {}", b.name)
}
