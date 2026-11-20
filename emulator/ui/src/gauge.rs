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
}

const START_DEG: f32 = 135.0;
const SWEEP_DEG: f32 = 270.0;

fn angle(frac: f32) -> f32 {
    (START_DEG + SWEEP_DEG * frac.clamp(0.0, 1.0)) * PI / 180.0
}

impl Gauge {
    fn frac(&self, v: f64) -> f32 {
        ((v - self.min) / (self.max - self.min)) as f32
    }

    pub fn render(self, t: &Tokens) -> Div {
        let pal = t.c;
        let size = self.size;
        let r = size / 2.0;
        // Text on the type scale: a large dial (the tachometer and speedometer) or a small one.
        let large = size >= 200.0;
        let (numeral_px, label_px, readout_px) = if large { (t.t_display_m, t.t_ui, t.t_display_l) } else { (t.t_ui, t.t_note, t.t_display_s) };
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
                    let n = (span / g.major).round() as i64;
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
        // Major labels.
        let n = ((self.max - self.min) / self.major).round() as i64;
        let font = numeral_px;
        for i in 0..=n {
            let v = self.min + self.major * i as f64;
            let a = angle(i as f32 / n as f32);
            let (x, y) = (r + r * 0.6 * a.cos(), r + r * 0.6 * a.sin());
            let text = format_label(v / self.label_div);
            face = face.child(
                div()
                    .absolute()
                    .left(px(x - 20.0))
                    .top(px(y - font * 0.7))
                    .w(px(40.0))
                    .flex()
                    .justify_center()
                    .text_size(px(font))
                    .font_family(t.mono)
                    .text_color(pal.text_2)
                    .child(text),
            );
        }
        // Hub, label and readout.
        let hub = size * 0.08;
        face.child(div().absolute().left(px(r - hub / 2.0)).top(px(r - hub / 2.0)).size(px(hub)).rounded_full().bg(pal.border_strong))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w(px(size))
                    .top(px(r + r * 0.22))
                    .flex()
                    .justify_center()
                    .text_size(px(label_px))
                    .text_color(pal.muted)
                    .child(self.label),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w(px(size))
                    .top(px(r + r * 0.40))
                    .flex()
                    .justify_center()
                    .font_family(t.mono)
                    .text_size(px(readout_px))
                    .text_color(pal.text)
                    .child(self.readout),
            )
    }
}

fn format_label(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.1}") }
}
