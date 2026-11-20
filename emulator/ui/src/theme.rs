//! Colours, type and small shared building blocks (on top of gpui-kit's dark theme).

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub const MONO: &str = "Menlo";
pub const T_UI: f32 = 12.0;
pub const T_NOTE: f32 = 11.0;
/// Pane titles and the empty-state title.
pub const T_TITLE: f32 = 14.0;
pub const ROW_H: f32 = 18.0;
/// What a readout shows when it has no value.
pub const NO_VALUE: &str = "--";

pub const PC_BG: u32 = 0x1F4FC4;
pub const BP_RED: u32 = 0xFF453A;
pub const CHANGED: u32 = 0xFFD60A;
pub const SFR_BG: u32 = 0x2A2340;
pub const LAMP_OFF: u32 = 0x3A3B41;
pub const LAMP_ON: u32 = 0x30D158;
pub const MIL_ON: u32 = 0xFF9F0A;
pub const WARN: u32 = 0xFF9F0A;
pub const CHIP_ON: u32 = 0x2F6BFF;
/// Informational marks: the dot on an indicator that stands in for a driven control.
pub const INFO: u32 = 0x64D2FF;

pub fn install(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
}

pub fn muted(cx: &App) -> Hsla {
    cx.theme().muted_foreground
}

pub fn border(cx: &App) -> Hsla {
    cx.theme().border
}

/// A small upper-case section header.
pub fn section(title: &str, cx: &App) -> Div {
    h_flex()
        .w_full()
        .pt_2()
        .pb_1()
        .text_size(px(T_NOTE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(muted(cx))
        .child(title.to_uppercase())
}

/// A named bit shown as a chip: filled when set.
pub fn chip(label: impl Into<SharedString>, on: bool, cx: &App) -> Div {
    let t = cx.theme();
    let (border, muted) = (t.border, t.muted_foreground);
    div()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(3.))
        .border_1()
        .text_size(px(T_NOTE))
        .font_family(MONO)
        .map(|d| if on { d.bg(rgb(CHIP_ON)).border_color(rgb(CHIP_ON)).text_color(rgb(0xFFFFFF)) } else { d.border_color(border).text_color(muted) })
        .child(label.into())
}

/// A round lamp with a caption.
pub fn lamp(label: impl Into<SharedString>, on: bool, size: f32, on_colour: u32, cx: &App) -> Div {
    h_flex()
        .gap_1()
        .text_size(px(T_NOTE))
        .child(div().size(px(size)).flex_none().rounded_full().bg(rgb(if on { on_colour } else { LAMP_OFF })))
        .child(div().text_color(muted(cx)).child(label.into()))
}

/// "label  value" in one line with a monospace value.
pub fn kv(label: impl Into<SharedString>, value: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .gap_2()
        .child(div().text_color(muted(cx)).child(label.into()))
        .child(div().font_family(MONO).child(value.into()))
}


/// What drives a value the user would otherwise set (UI polish spec §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    Engine,
    Bench,
    Routine,
    Generator,
}

impl Driver {
    /// The tooltip of the indicator that stands in for the control.
    pub fn tooltip(self) -> &'static str {
        match self {
            Driver::Engine => "Driven by Engine",
            Driver::Bench => "Driven by Bench",
            Driver::Routine => "Driven by Routine",
            Driver::Generator => "Driven by Generator",
        }
    }
}

/// A read-only bar standing in for a slider whose value a source drives: an INFO dot, then the
/// track filled to `frac` (0-1), in the slider's footprint. The caller adds the number beside it.
pub fn meter(id: impl Into<ElementId>, frac: f32, by: Driver, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let frac = frac.clamp(0.0, 1.0);
    h_flex()
        .id(id)
        .w_full()
        .h(px(16.))
        .gap_1()
        .child(div().size(px(6.)).flex_none().rounded_full().bg(rgb(INFO)))
        .child(
            div()
                .flex_1()
                .h(px(4.))
                .rounded(px(2.))
                .bg(t.border)
                .child(div().h_full().rounded(px(2.)).bg(t.muted_foreground).w(relative(frac))),
        )
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(by.tooltip()).build(window, cx))
}

/// A lamp standing in for a switch whose state a source drives: an INFO dot when nothing else
/// lights it, the label, and the tooltip naming the source.
pub fn driven_lamp(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, by: Driver, cx: &App) -> Stateful<Div> {
    h_flex()
        .id(id)
        .gap_1()
        .text_size(px(T_NOTE))
        .child(div().size(px(10.)).flex_none().rounded_full().bg(rgb(if on { LAMP_ON } else { LAMP_OFF })).border_1().border_color(rgb(INFO)))
        .child(div().text_color(muted(cx)).child(label.into()))
        .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(by.tooltip()).build(window, cx))
}
