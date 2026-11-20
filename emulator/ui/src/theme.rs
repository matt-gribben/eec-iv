//! Design tokens (UI polish spec §2) and the small shared building blocks drawn with them.
//!
//! Every colour, type size, radius, row height and spacing step is a field of one value set,
//! [`Tokens`]. [`MODERN`] is the default set; another theme is another `Tokens` value. Code reads
//! the active set through [`tok`], and [`apply`] pushes it into the gpui-component kit theme so
//! the kit's widgets (buttons, switches, inputs, tabs, banners) follow.

use gpui_kit::component::{Theme, ThemeMode, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::atomic::{AtomicUsize, Ordering};

pub use crate::controls::{Activity, Driver};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, v_flex};

/// An opaque colour from `0xRRGGBB`.
pub const fn hex(v: u32) -> Rgba {
    Rgba { r: ((v >> 16) & 0xFF) as f32 / 255.0, g: ((v >> 8) & 0xFF) as f32 / 255.0, b: (v & 0xFF) as f32 / 255.0, a: 1.0 }
}

/// A colour with alpha from `0xRRGGBBAA`.
pub const fn hexa(v: u32) -> Rgba {
    Rgba { r: ((v >> 24) & 0xFF) as f32 / 255.0, g: ((v >> 16) & 0xFF) as f32 / 255.0, b: ((v >> 8) & 0xFF) as f32 / 255.0, a: (v & 0xFF) as f32 / 255.0 }
}

/// Colour roles (spec §2.1). Each role is used for its meaning only.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Window, dashboard, list panes.
    pub bg: Rgba,
    /// Header bars, tab bar, plot area, status bar.
    pub surface: Rgba,
    /// Table header cells, readout tiles, gauge face, popovers.
    pub raised: Rgba,
    /// Hairlines, grid, gauge rim; never the only carrier of state.
    pub border: Rgba,
    /// Separators, gauge hub, the SFR boundary rule.
    pub border_strong: Rgba,
    /// Primary text and values, gauge readout, needle and major ticks.
    pub text: Rgba,
    /// Secondary values, gauge numerals.
    pub text_2: Rgba,
    /// Labels, captions, axes, off-lamp text, the no-value placeholder.
    pub muted: Rgba,
    /// Non-text only: minor ticks, dim arc, off-lamp ring.
    pub faint: Rgba,
    /// Primary button, checked, selected segment, PC row, chip on, focus ring, tab underline.
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_active: Rgba,
    /// Text on `accent`.
    pub on_accent: Rgba,
    /// Selected list row.
    pub selected: Rgba,
    /// Hover on any row or cell.
    pub hover: Rgba,
    /// Text selection in inputs.
    pub text_selection: Rgba,
    /// On, pass, live state.
    pub ok: Rgba,
    /// MIL, warnings, CRANKING, ECU vs Engine disagreement.
    pub warn: Rgba,
    /// Breakpoint, fail, mismatch, red zone, STALLED, invalid input.
    pub error: Rgba,
    /// Live cursor (tables, curves) and changed bytes.
    pub live: Rgba,
    /// Informational lamps; the mark of an indicator a source drives.
    pub info: Rgba,
    /// Curve line and points (a data series, not a selection).
    pub series_1: Rgba,
    /// Text on any lit lamp.
    pub on_status: Rgba,
}

/// One theme: colour roles, type scale (§2.3), radii, spacing and rows (§2.4), in px.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub c: Palette,
    /// Axis ticks and curve point labels, mono only.
    pub t_micro: f32,
    /// Captions, `section()` headings, status bar.
    pub t_note: f32,
    /// Body, all data, all control labels.
    pub t_ui: f32,
    /// Pane titles, the empty-state title.
    pub t_title: f32,
    /// Dashboard only: readout tile values, large-dial numerals, large-dial readout, gear.
    pub t_display_s: f32,
    pub t_display_m: f32,
    pub t_display_l: f32,
    pub t_display_xl: f32,
    /// Every control, row, tile and pill.
    pub r: f32,
    /// Flag and interrupt chips only.
    pub r_sm: f32,
    /// Register grid rows.
    pub row_dense: f32,
    /// Every text or data row.
    pub row: f32,
    /// A row with a slider, switch or button.
    pub row_ctrl: f32,
    /// Heat-map and curve point cells.
    pub cell: f32,
    /// Vertical padding of header bars.
    pub header_py: f32,
    /// Chip padding, horizontal and vertical.
    pub chip_px: f32,
    pub chip_py: f32,
    /// Padding of main-window panes and of Instruments content panes.
    pub pad_pane: f32,
    pub pad_pane_ins: f32,
    /// The table heat ramp: hue runs from blue (low) to red (high) at this saturation and
    /// lightness, chosen so `text` on any cell keeps a WCAG ratio of at least 4.54 (the test
    /// `heat_ramp_keeps_the_text_floor`).
    pub heat_s: f32,
    pub heat_l: f32,
    /// Fixed-pitch family for every number.
    pub mono: &'static str,
}

/// The default dark theme (spec §2.1-2.4).
pub const MODERN: Tokens = Tokens {
    c: Palette {
        bg: hex(0x0B0C0E),
        surface: hex(0x121316),
        raised: hex(0x1A1B1F),
        border: hex(0x2A2B31),
        border_strong: hex(0x3A3B41),
        text: hex(0xECECEF),
        text_2: hex(0xB4B5BB),
        muted: hex(0x8E8F96),
        faint: hex(0x6A6B72),
        accent: hex(0x2A5EE8),
        accent_hover: hex(0x3A6CF0),
        accent_active: hex(0x2352CC),
        on_accent: hex(0xFFFFFF),
        selected: hexa(0x2A5EE847),
        hover: hexa(0xFFFFFF0F),
        text_selection: hexa(0x2A5EE873),
        ok: hex(0x30D158),
        warn: hex(0xFF9F0A),
        error: hex(0xFF453A),
        live: hex(0xFFD60A),
        info: hex(0x64D2FF),
        series_1: hex(0x64D2FF),
        on_status: hex(0x0B0C0E),
    },
    t_micro: 10.0,
    t_note: 11.0,
    t_ui: 12.0,
    t_title: 14.0,
    t_display_s: 16.0,
    t_display_m: 20.0,
    t_display_l: 28.0,
    t_display_xl: 44.0,
    r: 4.0,
    r_sm: 2.0,
    row_dense: 16.0,
    row: 18.0,
    row_ctrl: 22.0,
    cell: 24.0,
    header_py: 6.0,
    chip_px: 4.0,
    chip_py: 1.0,
    pad_pane: 8.0,
    pad_pane_ins: 12.0,
    heat_s: 0.50,
    heat_l: 0.28,
    mono: "Menlo",
};

/// Every theme. [`apply`] selects one by its index here.
pub const THEMES: &[&Tokens] = &[&MODERN];

impl Tokens {
    /// The table heat colour at `t` (0 = lowest cell, 1 = highest).
    pub fn heat(&self, t: f64) -> Hsla {
        let t = t.clamp(0.0, 1.0) as f32;
        hsla((1.0 - t) * 0.62, self.heat_s, self.heat_l, 1.0)
    }
}

/// Index into [`THEMES`] of the active theme. The theme is process-wide (one per app), so it is
/// read without a context: list-row processors and gauges draw with it too.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// The active theme's tokens.
pub fn tok() -> &'static Tokens {
    THEMES.get(ACTIVE.load(Ordering::Relaxed)).copied().unwrap_or(&MODERN)
}

/// The fixed-pitch family for numbers.
pub fn mono() -> &'static str {
    tok().mono
}

/// What a readout shows when it has no value.
pub const NO_VALUE: &str = "--";

/// Dark only (a product decision): the system appearance is never followed.
pub fn install(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    apply(0, cx);
}

/// Makes `t` the active token set and pushes it into the kit theme, so kit widgets use the same
/// roles: `.primary()` buttons, checked switches and checkboxes, the focus ring and the tab
/// underline in the accent; hover and selected rows apart; banners in the status colours.
pub fn apply(theme: usize, cx: &mut App) {
    let theme = theme.min(THEMES.len() - 1);
    ACTIVE.store(theme, Ordering::Relaxed);
    let t = THEMES[theme];
    let c = t.c;
    let h = |v: Rgba| -> Hsla { v.into() };
    Theme::update(cx, |th| {
        th.background = h(c.bg);
        th.foreground = h(c.text);
        th.muted_foreground = h(c.muted);
        th.border = h(c.border);
        th.input = h(c.border);
        th.tab_bar = h(c.surface);
        th.popover = h(c.raised);
        th.popover_foreground = h(c.text);
        th.primary = h(c.accent);
        th.primary_hover = h(c.accent_hover);
        th.primary_active = h(c.accent_active);
        th.primary_foreground = h(c.on_accent);
        // `.primary()` buttons paint from their own tokens, not from `primary`.
        th.button_primary = h(c.accent);
        th.button_primary_hover = h(c.accent_hover);
        th.button_primary_active = h(c.accent_active);
        th.button_primary_foreground = h(c.on_accent);
        th.ring = h(c.accent);
        th.selection = h(c.text_selection);
        th.list_active = h(c.selected);
        th.list_active_border = h(c.accent);
        th.list_hover = h(c.hover);
        th.accent = h(c.hover);
        th.accent_foreground = h(c.text);
        th.slider_bar = h(c.accent);
        th.slider_thumb = h(c.text);
        th.danger = h(c.error);
        th.warning = h(c.warn);
        th.success = h(c.ok);
        th.info = h(c.info);
        th.radius = px(t.r);
        th.radius_lg = px(t.r);
        th.mono_font_family = t.mono.into();
    });
}

pub fn muted() -> Hsla {
    tok().c.muted.into()
}

pub fn border() -> Hsla {
    tok().c.border.into()
}

/// A small upper-case section header.
pub fn section(title: &str) -> Div {
    h_flex()
        .w_full()
        .pt_2()
        .pb_1()
        .text_size(px(tok().t_note))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(muted())
        .child(title.to_uppercase())
}

/// A named bit shown as a chip: filled in the accent when set.
pub fn chip(label: impl Into<SharedString>, on: bool) -> Div {
    let t = tok();
    let c = t.c;
    div()
        .px(px(t.chip_px))
        .py(px(t.chip_py))
        .rounded(px(t.r_sm))
        .border_1()
        .text_size(px(tok().t_note))
        .font_family(t.mono)
        .map(|d| if on { d.bg(c.accent).border_color(c.accent).text_color(c.on_accent) } else { d.border_color(c.border).text_color(c.muted) })
        .child(label.into())
}

/// The dot of a lamp: on, a disc of the role colour; off, a faint ring with no fill (on and off
/// differ in shape as well as colour).
pub fn lamp_dot(on: bool, size: f32, on_colour: Rgba) -> Div {
    let c = tok().c;
    div().size(px(size)).flex_none().rounded_full().border_1().map(|d| if on { d.bg(on_colour).border_color(on_colour) } else { d.border_color(c.faint) })
}

/// The dot of an indicator in panels, px.
pub const DOT: f32 = 8.0;

/// A tooltip builder for a fixed text.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// An indicator, dot form (panels): the dot and a MUTED caption. Off is a FAINT ring, on a disc
/// of `role`.
pub fn indicator(label: impl Into<SharedString>, on: bool, role: Rgba) -> Div {
    h_flex().gap_1().text_size(px(tok().t_note)).child(lamp_dot(on, DOT, role)).child(div().text_color(muted()).child(label.into()))
}

/// An indicator, pill form (dashboard): off a FAINT ring with MUTED text, on filled in `role`
/// with ON_STATUS text.
pub fn indicator_pill(label: &'static str, on: bool, role: Rgba) -> Div {
    let t = tok();
    let c = t.c;
    div()
        .px_2()
        .py_1()
        .rounded(px(t.r))
        .border_1()
        .text_size(px(t.t_note))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|d| if on { d.bg(role).border_color(role).text_color(c.on_status) } else { d.border_color(c.faint).text_color(c.muted) })
        .child(label)
}

/// "label  value" in one line with a monospace value.
pub fn kv(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    h_flex()
        .gap_2()
        .child(div().text_color(muted()).child(label.into()))
        .child(div().font_family(mono()).child(value.into()))
}

/// A column's header bar: 28 px, SURFACE, a BORDER rule under it, the title in 12 px semibold.
/// Tools go after it (`.child(..)`); a `div().flex_1()` pushes them right.
pub fn header_bar(title: impl Into<SharedString>) -> Div {
    let t = tok();
    h_flex()
        .h(px(28.))
        .flex_none()
        .w_full()
        .gap_2()
        .px(px(t.pad_pane))
        .bg(t.c.surface)
        .border_b_1()
        .border_color(t.c.border)
        .child(div().flex_none().text_size(px(t.t_ui)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(title.into()))
}

/// The empty state of a pane: a MUTED title and one optional action, centred.
pub fn empty(title: impl Into<SharedString>, action: Option<AnyElement>) -> Div {
    let t = tok();
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .child(div().text_size(px(t.t_title)).text_color(t.c.muted).child(title.into()))
        .children(action)
}

/// A 1 px separator between toolbar groups.
pub fn vsep() -> Div {
    div().w(px(1.)).h(px(16.)).flex_none().bg(tok().c.border_strong)
}

/// Width of the label column of a [`slider_row`].
pub const SLIDER_LABEL_W: f32 = 64.0;
/// Width of the value column of a [`slider_row`].
pub const SLIDER_VALUE_W: f32 = 56.0;

/// A control row: label (64 px, MUTED), the control (flex), the value (56 px, mono, right
/// aligned), ROW_CTRL high. `dim`: a disabled control, drawn at 35 % with a MUTED value.
pub fn slider_row(label: impl Into<SharedString>, control: AnyElement, value: impl Into<SharedString>, dim: bool) -> Div {
    let t = tok();
    h_flex()
        .h(px(t.row_ctrl))
        .w_full()
        .gap_2()
        .child(div().w(px(SLIDER_LABEL_W)).flex_none().text_color(t.c.muted).whitespace_nowrap().child(label.into()))
        .child(div().flex_1().min_w_0().when(dim, |d| d.opacity(0.35)).child(control))
        .child(div().w(px(SLIDER_VALUE_W)).flex_none().text_right().font_family(t.mono).whitespace_nowrap().text_color(if dim { t.c.muted } else { t.c.text }).child(value.into()))
}

/// One option of a [`segmented`] control.
pub struct Segment {
    pub label: SharedString,
    pub disabled: bool,
    /// Shown on hover (the reason a disabled option is unavailable).
    pub tooltip: Option<SharedString>,
}

impl Segment {
    pub fn new(label: impl Into<SharedString>) -> Segment {
        Segment { label: label.into(), disabled: false, tooltip: None }
    }

    /// Disabled with `tooltip`, when `gate` is an error.
    pub fn gated(self, gate: Result<(), &'static str>) -> Segment {
        match gate {
            Ok(()) => self,
            Err(tip) => Segment { disabled: true, tooltip: Some(tip.into()), ..self },
        }
    }
}

/// An exclusive choice drawn as joined segments of `seg_w` px each: the selected one filled in
/// the accent. `on_select` gets the index of a clicked, enabled, unselected segment.
pub fn segmented(
    id: impl Into<SharedString>,
    items: Vec<Segment>,
    selected: Option<usize>,
    enabled: bool,
    seg_w: f32,
    on_select: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let t = tok();
    let c = t.c;
    let id: SharedString = id.into();
    let on_select = std::rc::Rc::new(on_select);
    let n = items.len();
    h_flex()
        .id(ElementId::Name(id.clone()))
        .flex_none()
        .h(px(20.))
        .rounded(px(t.r))
        .border_1()
        .border_color(c.border)
        .overflow_hidden()
        .text_size(px(t.t_ui))
        .children(items.into_iter().enumerate().map(move |(i, s)| {
            let sel = selected == Some(i);
            let live = enabled && !s.disabled;
            let f = on_select.clone();
            div()
                .id(ElementId::NamedInteger(id.clone(), i as u64))
                .w(px(seg_w))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .when(i > 0, |d| d.border_l_1().border_color(c.border))
                .when(i + 1 == n, |d| d.flex_1())
                .map(|d| match (sel, live) {
                    (true, true) => d.bg(c.accent).text_color(c.on_accent),
                    (true, false) => d.bg(Hsla::from(c.accent).opacity(0.35)).text_color(c.on_accent),
                    (false, true) => d.text_color(c.text).cursor_pointer().hover(|h| h.bg(c.hover)).active(|a| a.bg(c.selected)),
                    (false, false) => d.text_color(c.faint),
                })
                .child(s.label)
                .when_some(s.tooltip, |d, text| d.tooltip(tip(text)))
                .when(live && !sel, |d| d.on_click(move |_, window, cx| f(&i, window, cx)))
        }))
}

/// A read-only box in a segmented control's footprint (`width`), standing in for a choice a
/// source drives: an INFO dot and the value, with the source in the tooltip.
pub fn driven_value(id: impl Into<ElementId>, text: impl Into<SharedString>, width: f32, by: Driver) -> Stateful<Div> {
    let t = tok();
    h_flex()
        .id(id)
        .flex_none()
        .w(px(width))
        .h(px(20.))
        .px_1()
        .gap_1()
        .rounded(px(t.r))
        .border_1()
        .border_color(t.c.border)
        .child(div().size(px(6.)).flex_none().rounded_full().bg(t.c.info))
        .child(div().font_family(t.mono).whitespace_nowrap().child(text.into()))
        .tooltip(tip(by.tooltip()))
}

/// The go-to address field (disassembly and memory): mono, 130 px; an invalid address gives it
/// an ERROR border and the tooltip `Invalid address` until the next edit.
pub fn goto_input(id: &'static str, state: &Entity<InputState>, invalid: bool, enabled: bool) -> Stateful<Div> {
    let t = tok();
    div()
        .id(id)
        .w(px(130.))
        .flex_none()
        .child(Input::new(state).xsmall().font_family(t.mono).disabled(!enabled).when(invalid, |i| i.border_color(t.c.error)))
        .when(invalid, |d| d.tooltip(tip("Invalid address")))
}

/// Table cells: headers on RAISED in MUTED 11 px, numbers mono and right aligned.
pub mod table {
    use super::tok;
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::*;

    /// A header cell `w` px wide (left aligned; `right` for a numeric column).
    pub fn header_cell(text: impl Into<SharedString>, w: f32, right: bool) -> Div {
        let t = tok();
        div()
            .w(px(w))
            .flex_none()
            .px_1()
            .bg(t.c.raised)
            .text_size(px(t.t_note))
            .text_color(t.c.muted)
            .whitespace_nowrap()
            .when(right, |d| d.text_right())
            .child(text.into())
    }

    /// A row label cell.
    pub fn label_cell(text: impl Into<SharedString>, w: f32) -> Div {
        div().w(px(w)).flex_none().px_1().text_color(tok().c.muted).whitespace_nowrap().overflow_hidden().child(text.into())
    }

    /// A value cell: mono, right aligned.
    pub fn num_cell(text: impl Into<SharedString>, w: f32) -> Div {
        div().w(px(w)).flex_none().px_1().font_family(tok().mono).text_right().whitespace_nowrap().overflow_hidden().child(text.into())
    }

    /// A data row, ROW high.
    pub fn row() -> Div {
        div().flex().flex_row().items_center().h(px(tok().row))
    }
}

/// A read-only bar standing in for a slider whose value a source drives: an INFO dot, then the
/// track filled to `frac` (0-1), in the slider's footprint. The caller adds the number beside it.
pub fn meter(id: impl Into<ElementId>, frac: f32, by: Driver) -> Stateful<Div> {
    let c = tok().c;
    let frac = frac.clamp(0.0, 1.0);
    h_flex()
        .id(id)
        .w_full()
        .h(px(16.))
        .gap_1()
        .child(div().size(px(6.)).flex_none().rounded_full().bg(c.info))
        .child(
            div()
                .flex_1()
                .h(px(4.))
                .rounded(px(2.))
                .bg(c.border)
                .child(div().h_full().rounded(px(2.)).bg(c.muted).w(relative(frac))),
        )
        .tooltip(tip(by.tooltip()))
}

/// A lamp standing in for a switch whose state a source drives: an INFO ring, filled OK when on,
/// the label, and the tooltip naming the source.
pub fn driven_lamp(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, by: Driver) -> Stateful<Div> {
    let c = tok().c;
    h_flex()
        .id(id)
        .gap_1()
        .text_size(px(tok().t_note))
        .child(div().size(px(10.)).flex_none().rounded_full().border_1().border_color(c.info).when(on, |d| d.bg(c.ok)))
        .child(div().text_color(muted()).child(label.into()))
        .tooltip(tip(by.tooltip()))
}

/// Width of the switch (or lamp) column of a pin row.
pub const PIN_CONTROL_W: f32 = 32.0;

/// A pin that switches faster than the display: lit while edges arrive, its frequency and duty
/// beside it (from the pin's edge ring), never a level sampled per frame. A pin a source drives
/// carries the INFO ring and the source in its tooltip.
pub fn pulse(id: impl Into<ElementId>, label: impl Into<SharedString>, a: Activity, by: Option<Driver>, label_w: f32) -> Stateful<Div> {
    let t = tok();
    let c = t.c;
    let dot = div()
        .size(px(10.))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(if by.is_some() { c.info } else if a.lit { c.ok } else { c.faint })
        .when(a.lit, |d| d.bg(c.ok));
    h_flex()
        .id(id)
        .gap_1()
        .text_size(px(t.t_note))
        .child(div().w(px(PIN_CONTROL_W)).flex_none().flex().items_center().child(dot))
        .child(div().w(px(label_w)).flex_none().whitespace_nowrap().child(label.into()))
        .child(div().font_family(t.mono).text_color(c.muted).whitespace_nowrap().child(a.text()))
        .when_some(by, |d, by| d.tooltip(tip(by.tooltip())))
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{THEMES as ALL, Tokens, hex, hexa};
    use gpui_kit::Rgba;

    /// The lowest contrast of `text` on any heat-map cell (WCAG ratio).
    const HEAT_FLOOR: f64 = 4.54;

    /// WCAG 2 contrast ratio of two opaque colours.
    fn contrast(a: Rgba, b: Rgba) -> f64 {
        let lin = |c: f32| {
            let c = c as f64;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let lum = |c: Rgba| 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn hex_literals_decode() {
        let c = hex(0x2A5EE8);
        assert_eq!(((c.r * 255.0).round(), (c.g * 255.0).round(), (c.b * 255.0).round(), c.a), (42.0, 94.0, 232.0, 1.0));
        let a = hexa(0xFFFFFF0F);
        assert_eq!(((a.r * 255.0).round(), (a.a * 255.0).round()), (255.0, 15.0));
        // The measured values of spec §2.1, as a check on the formula.
        assert!((contrast(hex(0xECECEF), hex(0x0B0C0E)) - 16.6).abs() < 0.05);
        assert!((contrast(hex(0xFFFFFF), hex(0x2A5EE8)) - 5.43).abs() < 0.01);
    }

    /// Every text role reads at 4.5:1 on every surface it sits on, non-text marks (faint ticks and
    /// rings, the accent fill) at 3:1, and text on the accent or on a lit lamp at 4.5:1, in every
    /// theme.
    #[test]
    fn every_theme_meets_the_contrast_floors() {
        for t in ALL {
            let c = t.c;
            let surfaces = [("bg", c.bg), ("surface", c.surface), ("raised", c.raised)];
            let text = [
                ("text", c.text),
                ("text_2", c.text_2),
                ("muted", c.muted),
                ("ok", c.ok),
                ("warn", c.warn),
                ("error", c.error),
                ("live", c.live),
                ("info", c.info),
                ("series_1", c.series_1),
            ];
            for (sn, s) in surfaces {
                for (tn, x) in text {
                    let r = contrast(x, s);
                    assert!(r >= 4.5, "{tn} on {sn}: {r:.2}");
                }
                for (tn, x) in [("faint", c.faint), ("accent", c.accent)] {
                    let r = contrast(x, s);
                    assert!(r >= 3.0, "{tn} on {sn}: {r:.2}");
                }
            }
            let r = contrast(c.on_accent, c.accent);
            assert!(r >= 4.5, "on_accent on accent: {r:.2}");
            for (sn, s) in [("ok", c.ok), ("warn", c.warn), ("error", c.error), ("live", c.live), ("info", c.info)] {
                let r = contrast(c.on_status, s);
                assert!(r >= 4.5, "on_status on {sn}: {r:.2}");
            }
        }
    }

    /// Cell text stays readable on every colour of the heat ramp (floor [`HEAT_FLOOR`]).
    #[test]
    fn heat_ramp_keeps_the_text_floor() {
        for t in ALL {
            let floor = (0..=200).map(|i| contrast(t.c.text, Tokens::heat(t, i as f64 / 200.0).into())).fold(f64::MAX, f64::min);
            assert!(floor >= HEAT_FLOOR, "heat floor {floor:.2}");
            // The ramp runs from blue to red: low and high differ in hue.
            let (lo, hi): (Rgba, Rgba) = (t.heat(0.0).into(), t.heat(1.0).into());
            assert!(lo.b > lo.r && hi.r > hi.b, "{lo:?} {hi:?}");
        }
    }

    /// Colours come from the tokens only: no colour literal outside this file.
    #[test]
    fn no_colour_literals_outside_the_theme() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).expect("ui/src is readable").flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        assert!(files.len() > 10, "{files:?}");
        let mut hits = Vec::new();
        for f in files.iter().filter(|f| !f.ends_with("theme.rs")) {
            let text = std::fs::read_to_string(f).expect("source is readable");
            for (i, line) in text.lines().enumerate() {
                if ["rgb(0x", "rgba(0x", "hsla("].iter().any(|n| line.contains(n)) {
                    hits.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
                }
            }
        }
        assert!(hits.is_empty(), "colour literals outside theme.rs:\n{}", hits.join("\n"));
    }
}
