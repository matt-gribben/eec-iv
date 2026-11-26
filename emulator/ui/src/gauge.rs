//! Analog dial gauges drawn with GPUI paths: a 270° scale with ticks, labels and an optional red
//! zone, and a needle.

use crate::theme::Tokens;
use gpui_kit::*;
use std::f32::consts::PI;

/// A dial: `value` on a scale from `min` to `max`.
#[derive(Clone)]
pub struct Gauge {
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    /// Labelled ticks every `major`, small ticks every `minor`.
    pub major: f64,
    pub minor: f64,
    /// Label = value / `label_div` (e.g. 1000 for a tachometer reading ×1000).
    pub label_div: f64,
    /// Red zone from this value to `max` (or from `min` up to it, with `red_low`).
    pub red_from: Option<f64>,
    pub red_low: bool,
    pub value: Option<f64>,
    /// Readout under the needle hub.
    pub readout: String,
    pub size: f32,
    /// A large dial (the tachometer and speedometer): the larger text steps.
    pub large: bool,
}

/// A box in a dial, px from its top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    #[cfg(test)]
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// Where a dial's text goes: the numerals, the caption above the hub and the readout below it.
#[derive(Clone, Debug)]
pub struct Layout {
    pub numerals: Vec<(String, Rect)>,
    pub caption: Rect,
    pub readout: Rect,
    pub hub: Rect,
    pub numeral_px: f32,
    pub caption_px: f32,
    pub readout_px: f32,
}

/// Width of a text of `chars` characters at `size` px, a little over either theme's face.
fn text_w(chars: usize, size: f32) -> f32 {
    chars as f32 * size * 0.62
}

/// Line height of text at `size` px.
fn line_h(size: f32) -> f32 {
    size * 1.25
}

/// A small dial narrower than this, px, numbers its scale at the note size.
const COMPACT: f32 = 130.0;

/// Numerals sit on this fraction of the radius.
const NUMERAL_R: f32 = 0.64;
/// The caption's centre above the hub, and the readout's top below it, as fractions of the radius.
const CAPTION_UP: f32 = 0.335;
const READOUT_DOWN: f32 = 0.6;

const START_DEG: f32 = 135.0;
const SWEEP_DEG: f32 = 270.0;

fn angle(frac: f32) -> f32 {
    (START_DEG + SWEEP_DEG * frac.clamp(0.0, 1.0)) * PI / 180.0
}

impl Gauge {
    fn frac(&self, v: f64) -> f32 {
        ((v - self.min) / (self.max - self.min)) as f32
    }

    /// The number of major intervals on the scale.
    fn majors(&self) -> i64 {
        ((self.max - self.min) / self.major).round() as i64
    }

    /// Where the text goes, on the type scale of a large or a small dial.
    pub fn layout(&self, t: &Tokens) -> Layout {
        // A small dial under COMPACT px across (seven in the narrowest windows) sets its numerals,
        // caption and readout a step smaller, so the text clears the numerals and fits the dial.
        let compact = !self.large && self.size < COMPACT;
        let numeral_small = if compact { t.t_note } else { t.t_ui };
        let caption_small = if compact { t.t_micro } else { t.t_note };
        let readout_small = if compact { t.t_title } else { t.t_display_s };
        let (numeral_px, caption_px, readout_px) = if self.large { (t.t_display_m, t.t_ui, t.t_display_l) } else { (numeral_small, caption_small, readout_small) };
        let r = self.size / 2.0;
        let n = self.majors();
        let numerals = (0..=n)
            .map(|i| {
                let text = format_label((self.min + self.major * i as f64) / self.label_div);
                let a = angle(i as f32 / n as f32);
                let (cx, cy) = (r + r * NUMERAL_R * a.cos(), r + r * NUMERAL_R * a.sin());
                let (w, h) = (text_w(text.chars().count(), numeral_px), line_h(numeral_px));
                (text, Rect { x: cx - w / 2.0, y: cy - h / 2.0, w, h })
            })
            .collect();
        let hub_d = self.size * 0.08;
        let caption_w = text_w(self.label.chars().count(), caption_px);
        let readout_w = text_w(self.readout.chars().count(), readout_px);
        Layout {
            numerals,
            caption: Rect { x: r - caption_w / 2.0, y: r - r * CAPTION_UP - line_h(caption_px) / 2.0, w: caption_w, h: line_h(caption_px) },
            readout: Rect { x: r - readout_w / 2.0, y: r + r * READOUT_DOWN, w: readout_w, h: line_h(readout_px) },
            hub: Rect { x: r - hub_d / 2.0, y: r - hub_d / 2.0, w: hub_d, h: hub_d },
            numeral_px,
            caption_px,
            readout_px,
        }
    }

    pub fn render(self, t: &Tokens) -> Div {
        let pal = t.c;
        let size = self.size;
        let r = size / 2.0;
        let lay = self.layout(t);
        let bands = t.bands;
        let ticks = {
            let g = self.clone();
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let c = point(bounds.origin.x + px(r), bounds.origin.y + px(r));
                    let at = |a: f32, rad: f32| point(c.x + px(rad * a.cos()), c.y + px(rad * a.sin()));
                    let line = |window: &mut Window, a: f32, r0: f32, r1: f32, w: f32, colour: Hsla| {
                        let mut p = PathBuilder::stroke(px(w));
                        p.move_to(at(a, r0));
                        p.line_to(at(a, r1));
                        if let Ok(path) = p.build() {
                            window.paint_path(path, colour);
                        }
                    };
                    let arc = |window: &mut Window, f0: f32, f1: f32, rad: f32, w: f32, colour: Hsla| {
                        let mut p = PathBuilder::stroke(px(w));
                        let n = 48;
                        for i in 0..=n {
                            let pt = at(angle(f0 + (f1 - f0) * i as f32 / n as f32), rad);
                            if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                        }
                        if let Ok(path) = p.build() {
                            window.paint_path(path, colour);
                        }
                    };
                    let fg: Hsla = pal.text.into();
                    let dim: Hsla = pal.faint.into();
                    let red: Hsla = pal.error_fill.into();
                    arc(window, 0.0, 1.0, r * 0.92, 1.5, dim);
                    if let Some(rf) = g.red_from {
                        let (a, b) = if g.red_low { (0.0, g.frac(rf)) } else { (g.frac(rf), 1.0) };
                        // Flat bands (a theme with bands): ok over the rest of the scale, caution
                        // over the tenth next to the red zone.
                        if let Some(bands) = bands {
                            let edge = g.frac(rf).clamp(0.0, 1.0);
                            let (c0, c1) = if g.red_low { (edge, (edge + 0.1).min(1.0)) } else { ((edge - 0.1).max(0.0), edge) };
                            let (ok0, ok1) = if g.red_low { (c1, 1.0) } else { (0.0, c0) };
                            arc(window, ok0, ok1, r * 0.88, r * 0.07, bands.ok.into());
                            arc(window, c0, c1, r * 0.88, r * 0.07, bands.caution.into());
                        }
                        arc(window, a, b, r * 0.88, r * 0.07, red);
                    }
                    let span = g.max - g.min;
                    if g.minor > 0.0 {
                        let n = (span / g.minor).round() as i64;
                        for i in 0..=n {
                            line(window, angle(i as f32 / n as f32), r * 0.84, r * 0.92, 1.0, dim);
                        }
                    }
                    let n = g.majors();
                    for i in 0..=n {
                        line(window, angle(i as f32 / n as f32), r * 0.76, r * 0.92, 2.0, fg);
                    }
                    if let Some(v) = g.value {
                        let a = angle(g.frac(v));
                        line(window, a, -r * 0.12, r * 0.80, (r * 0.03).max(2.0), fg);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size(px(size))
        };
        let mut face = div()
            .relative()
            .flex_none()
            .size(px(size))
            .rounded_full()
            .bg(pal.gauge_face)
            .border_1()
            .border_color(pal.border)
            .child(ticks);
        // Major labels, each centred on its point of the scale.
        for (text, b) in lay.numerals {
            face = face.child(
                div()
                    .absolute()
                    .left(px(b.x - 8.0))
                    .top(px(b.y))
                    .w(px(b.w + 16.0))
                    .h(px(b.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(lay.numeral_px))
                    .font_family(t.mono)
                    .text_color(pal.text_2)
                    .child(text),
            );
        }
        // Hub; the caption above it and the readout below it, clear of the numerals.
        let centred = |b: Rect, size_px: f32| div().absolute().left_0().w(px(size)).top(px(b.y)).h(px(b.h)).flex().items_center().justify_center().whitespace_nowrap().text_size(px(size_px));
        face.child(div().absolute().left(px(lay.hub.x)).top(px(lay.hub.y)).size(px(lay.hub.w)).rounded_full().bg(pal.border_strong))
            .child(centred(lay.caption, lay.caption_px).text_color(pal.muted).child(self.label))
            .child(centred(lay.readout, lay.readout_px).font_family(t.mono).text_color(pal.text).child(self.readout))
    }
}

fn format_label(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.1}") }
}
