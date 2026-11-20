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

