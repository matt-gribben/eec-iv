//! Analog dial gauges drawn with GPUI paths: a 270° scale with ticks, labels, an optional red
//! zone or coloured zones, and a needle. How a dial looks is a [`DialStyle`]: the theme's own
//! ([`DialStyle::standard`]) or a cluster look's (`cluster.rs`). A look may also draw the
//! tachometer as a strip ([`Gauge::render_strip`]: an arc round the gear that runs on along the
//! top of the cluster) and the large dials as rings (the readout inside an inner ring). The text
//! layout of the round dials ([`Gauge::layout`]) is the same in every style.

use crate::theme::{Bands, Tokens, mix};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::f32::consts::PI;

/// What a coloured zone of a scale means: on the AFR dial, richer than stoichiometric, around it,
/// or leaner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Rich,
    Stoich,
    Lean,
}

/// A coloured stretch of a scale, from `from` to `to` in the dial's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub from: f64,
    pub to: f64,
    pub tone: Tone,
}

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
    /// Coloured zones (the AFR dial's rich, stoichiometric and lean bands). A dial with zones
    /// draws them in place of the red zone and the theme's bands.
    pub zones: Vec<Zone>,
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

/// The dial's edge.
#[derive(Clone, Copy, Debug)]
pub enum Rim {
    /// A 1 px line.
    Line(Rgba),
    /// A polished ring shaded by a light from the top left (`dark` to `bright`), with a lit
    /// inner edge.
    Chrome { dark: Rgba, bright: Rgba, lit: Rgba },
}

/// How the red zone is drawn.
#[derive(Clone, Copy, Debug)]
pub enum Redline {
    /// A solid band.
    Solid(Rgba),
    /// Slanted bars across the tick ring over a thin band of `under`.
    Hatched { bar: Rgba, under: Rgba },
    /// A translucent band crossed by close radial bars.
    Stripes(Rgba),
    /// Separate blocks, one per minor step.
    Blocks(Rgba),
}

/// The needle: from `from` to `to` (fractions of the radius; a negative `from` is a tail past
/// the hub), `width` px at the hub, narrowing to a point when `taper`, with an optional glow and
/// a bright core line down its middle.
#[derive(Clone, Copy, Debug)]
pub struct Needle {
    pub colour: Rgba,
    pub width: f32,
    pub from: f32,
    pub to: f32,
    pub taper: bool,
    pub glow: Option<Rgba>,
    pub core: Option<Rgba>,
}

/// The value lit along the scale: a gradient from `dim` at the start of the scale to `lit` at
/// the value, over an unlit `track`, with a `cursor` bar at the value.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub dim: Rgba,
    pub lit: Rgba,
    pub track: Rgba,
    pub cursor: Rgba,
}

/// The colours of the zones of each [`Tone`].
#[derive(Clone, Copy, Debug)]
pub struct ZoneColours {
    pub rich: Rgba,
    pub stoich: Rgba,
    pub lean: Rgba,
}

impl ZoneColours {
    pub fn of(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Rich => self.rich,
            Tone::Stoich => self.stoich,
            Tone::Lean => self.lean,
        }
        .into()
    }
}

/// How a dial is painted. Every value is data; one render path serves every style.
#[derive(Clone, Copy, Debug)]
pub struct DialStyle {
    /// The face at the rim; with `face_centre`, a radial gradient to that colour at the middle.
    pub face: Rgba,
    pub face_centre: Option<Rgba>,
    pub rim: Rim,
    /// A lit ring round the hub, or none.
    pub hub_glow: Option<Rgba>,
    /// The thin arc along the scale's outer edge, or none.
    pub scale_arc: Option<Rgba>,
    pub major: Rgba,
    /// Major tick width, px, and inner end (fraction of the radius; the outer end is 0.92).
    pub major_w: f32,
    pub major_in: f32,
    /// A soft glow under the ticks (a backlit dial), or none.
    pub tick_glow: Option<Rgba>,
    pub minor: Rgba,
    pub numeral: Rgba,
    pub numeral_weight: FontWeight,
    /// The numerals' family (`None`: the theme's mono).
    pub numeral_font: Option<&'static str>,
    pub caption: Rgba,
    pub readout: Rgba,
    pub readout_weight: FontWeight,
    pub readout_font: Option<&'static str>,
    /// The readout in a backlit window (background, text), or plain.
    pub lcd: Option<(Rgba, Rgba)>,
    pub needle: Needle,
    /// The hub: its fill and its ring, or none (a needle that stops short of the centre).
    pub hub: Option<(Rgba, Rgba)>,
    /// The value lit along the scale, or none.
    pub sweep: Option<Sweep>,
    /// On a large dial, an inner ring of this colour with the readout inside it, the sweep
    /// filling the band outside it and the sweep's cursor in place of the needle; or none.
    pub ring: Option<Rgba>,
    pub redline: Redline,
    /// The red zone and the zones: radius and width, fractions of the radius.
    pub band_r: f32,
    pub band_w: f32,
    /// The theme's ok and caution bands beside the red zone, or none.
    pub bands: Option<Bands>,
    pub zones: ZoneColours,
}

impl DialStyle {
    /// The dial of the theme `t`: its face, text and status colours.
    pub fn standard(t: &Tokens) -> DialStyle {
        let c = t.c;
        DialStyle {
            face: c.gauge_face,
            face_centre: None,
            rim: Rim::Line(c.border),
            hub_glow: None,
            scale_arc: Some(c.faint),
            major: c.text,
            major_w: 2.0,
            major_in: 0.76,
            tick_glow: None,
            minor: c.faint,
            numeral: c.text_2,
            numeral_weight: FontWeight::NORMAL,
            numeral_font: None,
            caption: c.muted,
            readout: c.text,
            readout_weight: FontWeight::NORMAL,
            readout_font: None,
            lcd: None,
            needle: Needle { colour: c.text, width: 2.0, from: -0.12, to: 0.80, taper: false, glow: None, core: None },
            hub: Some((c.border_strong, c.border_strong)),
            sweep: None,
            ring: None,
            redline: Redline::Solid(c.error_fill),
            band_r: 0.88,
            band_w: 0.07,
            bands: t.bands,
            // A light face takes the flat VGA blue; a dark one a brighter blue that reads on it.
            zones: ZoneColours { rich: if t.bevel.is_some() { crate::theme::RICH_ON_LIGHT } else { crate::theme::RICH_ON_DARK }, stoich: c.ok_fill, lean: c.error_fill },
        }
    }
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
/// A ring dial's inner ring, as a fraction of the radius.
const RING_R: f32 = 0.47;

const START_DEG: f32 = 135.0;
const SWEEP_DEG: f32 = 270.0;

fn angle(frac: f32) -> f32 {
    (START_DEG + SWEEP_DEG * frac.clamp(0.0, 1.0)) * PI / 180.0
}

// ----------------------------------------------------------------------------- painting

fn col(v: Rgba) -> Hsla {
    v.into()
}

fn glow(v: Rgba, a: f32) -> Hsla {
    col(v).opacity(a)
}

/// Painting about a centre point.
#[derive(Clone, Copy)]
struct Pen {
    x: f32,
    y: f32,
}

impl Pen {
    fn at(&self, a: f32, rad: f32) -> Point<Pixels> {
        point(px(self.x + rad * a.cos()), px(self.y + rad * a.sin()))
    }

    /// The points of the scale's arc from `f0` to `f1` (fractions of the scale) at `rad`.
    fn arc_pts(&self, f0: f32, f1: f32, rad: f32) -> Vec<Point<Pixels>> {
        let n = (((f1 - f0) * SWEEP_DEG) / 2.0).ceil().max(2.0) as usize;
        (0..=n).map(|i| self.at(angle(f0 + (f1 - f0) * i as f32 / n as f32), rad)).collect()
    }

    /// The points of a whole circle, or of the angles `a0` to `a1` (radians), at `rad`.
    fn circle_pts(&self, a0: f32, a1: f32, rad: f32) -> Vec<Point<Pixels>> {
        let n = (((a1 - a0).abs() * 180.0 / PI) / 3.0).ceil().max(8.0) as usize;
        (0..=n).map(|i| self.at(a0 + (a1 - a0) * i as f32 / n as f32, rad)).collect()
    }
}

fn stroke(window: &mut Window, pts: &[Point<Pixels>], w: f32, colour: Hsla) {
    let Some((first, rest)) = pts.split_first() else { return };
    let mut p = PathBuilder::stroke(px(w));
    p.move_to(*first);
    for q in rest {
        p.line_to(*q);
    }
    if let Ok(path) = p.build() {
        window.paint_path(path, colour);
    }
}

fn fill(window: &mut Window, pts: &[Point<Pixels>], colour: Hsla) {
    let Some((first, rest)) = pts.split_first() else { return };
    let mut p = PathBuilder::fill();
    p.move_to(*first);
    for q in rest {
        p.line_to(*q);
    }
    p.close();
    if let Ok(path) = p.build() {
        window.paint_path(path, colour);
    }
}

/// A filled disc of radius `rad`.
fn disc(window: &mut Window, pen: Pen, rad: f32, colour: Hsla) {
    fill(window, &pen.circle_pts(0.0, 2.0 * PI, rad), colour);
}

/// The scale's arc from `f0` to `f1` at `rad`, `w` wide, shading from `from` to `to` along it
/// (`curve` > 1 keeps the start dim longer).
#[allow(clippy::too_many_arguments)]
fn gradient_arc(window: &mut Window, pen: Pen, f0: f32, f1: f32, rad: f32, w: f32, from: Rgba, to: Rgba, curve: f32) {
    if f1 <= f0 {
        return;
    }
    let n = (((f1 - f0) * SWEEP_DEG) / 4.0).ceil().max(1.0) as usize;
    let step = (f1 - f0) / n as f32;
    for i in 0..n {
        let a = f0 + step * i as f32;
        // Each piece overlaps the next a little, so no seam shows between them.
        let b = (a + step * 1.4).min(f1);
        let k = ((i as f32 + 0.5) / n as f32).powf(curve);
        stroke(window, &pen.arc_pts(a, b, rad), w, col(mix(to, from, k)));
    }
}

/// The chrome ring's width, as a fraction of the radius.
const CHROME_W: f32 = 0.06;

/// The face inside a rim `inset` px wide: `face_centre` in the middle darkening to `face` at the
/// edge (an inset shadow, so the gradient is smooth and drawn in one piece).
fn face_disc(st: &DialStyle, size: f32, inset: f32) -> Div {
    let d = size - 2.0 * inset;
    let r = d / 2.0;
    div()
        .absolute()
        .left(px(inset - 1.0))
        .top(px(inset - 1.0))
        .size(px(d))
        .rounded_full()
        .bg(st.face_centre.unwrap_or(st.face))
        .shadow(vec![BoxShadow::new(px(0.), px(0.), st.face.into()).blur_radius(px(r * 0.7)).spread_radius(px(r * 0.06)).inset()])
}

/// A glow under a stroke: wide faint layers narrowing to the stroke.
fn glow_stroke(window: &mut Window, pts: &[Point<Pixels>], w: f32, colour: Rgba) {
    for (k, a) in [(4.0, 0.06), (3.0, 0.09), (2.2, 0.14), (1.6, 0.22)] {
        stroke(window, pts, w * k, glow(colour, a));
    }
}

impl Gauge {
    fn frac(&self, v: f64) -> f32 {
        ((v - self.min) / (self.max - self.min)) as f32
    }

    /// The number of major intervals on the scale.
    fn majors(&self) -> i64 {
        ((self.max - self.min) / self.major).round() as i64
    }

    #[cfg(test)]
    pub fn majors_for_test(&self) -> i64 {
        self.majors()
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

    /// Where a ring dial's caption and readout go, inside its inner ring: the readout at the
    /// largest display size that fits the ring. The numerals are [`Gauge::layout`]'s.
    pub fn ring_layout(&self, t: &Tokens) -> Layout {
        let lay = self.layout(t);
        let r = self.size / 2.0;
        let inner = r * RING_R;
        let chars = self.readout.chars().count();
        let readout_px = if text_w(chars, t.t_display_xl) + 12.0 <= inner * 2.0 * 0.86 { t.t_display_xl } else { t.t_display_l };
        let (cw, rw) = (text_w(self.label.chars().count(), lay.caption_px), text_w(chars, readout_px));
        Layout {
            caption: Rect { x: r - cw / 2.0, y: r - inner * 0.58 - line_h(lay.caption_px) / 2.0, w: cw, h: line_h(lay.caption_px) },
            readout: Rect { x: r - rw / 2.0, y: r - line_h(readout_px) / 2.0 + inner * 0.1, w: rw, h: line_h(readout_px) },
            readout_px,
            ..lay
        }
    }

    /// The scale's ticks, zones and red zone, the sweep and the needle, about `pen`.
    fn paint(&self, window: &mut Window, pen: Pen, r: f32, st: &DialStyle) {
        let g = self;
        let radial = |window: &mut Window, a: f32, r0: f32, r1: f32, w: f32, colour: Hsla| stroke(window, &[pen.at(a, r0), pen.at(a, r1)], w, colour);
        let arc = |window: &mut Window, f0: f32, f1: f32, rad: f32, w: f32, colour: Hsla| {
            if f1 > f0 {
                stroke(window, &pen.arc_pts(f0, f1, rad), w, colour)
            }
        };
        let ring = st.ring.filter(|_| g.large);
        // The rim's inner edge (its shaded ring is the face box's gradient behind the face).
        if let Rim::Chrome { dark, lit, .. } = st.rim {
            stroke(window, &pen.circle_pts(0.0, 2.0 * PI, r * (1.0 - CHROME_W)), 1.0, col(dark));
            for (w, a) in [(r * 0.05, 0.10), (r * 0.03, 0.2), (r * 0.012, 0.55)] {
                stroke(window, &pen.circle_pts(0.0, 2.0 * PI, r - r * 0.07), w, glow(lit, a));
            }
        }
        // The lit ring round the hub.
        if let Some(gc) = st.hub_glow {
            let rad = r * 0.16;
            let pts = pen.circle_pts(0.0, 2.0 * PI, rad);
            for (w, a) in [(0.14, 0.05), (0.10, 0.08), (0.07, 0.12), (0.045, 0.2), (0.028, 0.35)] {
                stroke(window, &pts, r * w, glow(gc, a));
            }
            stroke(window, &pts, (r * 0.016).max(1.5), col(mix(gc, crate::theme::WHITE, 0.85)));
        }
        if let Some(a) = st.scale_arc {
            arc(window, 0.0, 1.0, r * 0.92, 1.5, col(a));
        }
        let value_f = g.value.map(|v| g.frac(v).clamp(0.0, 1.0));
        // The value lit along the scale, under the ticks. On a dial with zones the sweep runs in
        // the minor ticks' grey, so it never reads as one of the zones' colours.
        if let Some(sw) = st.sweep {
            let (dim, lit) = if g.zones.is_empty() { (sw.dim, sw.lit) } else { (mix(st.minor, sw.track, 0.25), st.minor) };
            match ring {
                Some(_) => {
                    // A wide band from the inner ring out to the ticks: one gradient brightening
                    // towards the value, shaded darker towards the ring by fine translucent
                    // layers, and a lit outer edge.
                    let (r0, r1) = (r * (RING_R + 0.02), r * 0.86);
                    let (mid, wide) = ((r0 + r1) / 2.0, r1 - r0);
                    arc(window, 0.0, 1.0, mid, wide, col(sw.track));
                    if let Some(f) = value_f {
                        gradient_arc(window, pen, 0.0, f, mid, wide, mix(dim, sw.track, 0.6), lit, 1.8);
                        let shade = mix(st.face, crate::theme::BLACK, 0.5);
                        let layers = 10;
                        let lw = wide * 0.6 / layers as f32;
                        for j in 0..layers {
                            let q = j as f32 / layers as f32;
                            arc(window, 0.0, f, r0 + lw * (j as f32 + 0.5), lw * 1.05, glow(shade, 0.55 * (1.0 - q)));
                        }
                        arc(window, 0.0, f, r1 - 1.0, 2.0, col(mix(lit, crate::theme::WHITE, 0.7)));
                    }
                }
                None => {
                    arc(window, 0.0, 1.0, r * 0.88, r * 0.06, col(sw.track));
                    if let Some(f) = value_f {
                        gradient_arc(window, pen, 0.0, f, r * 0.88, r * 0.11, mix(dim, sw.track, 0.08), mix(lit, sw.track, 0.25), 1.6);
                        gradient_arc(window, pen, 0.0, f, r * 0.88, r * 0.06, dim, lit, 1.6);
                    }
                }
            }
        }
        let (band_r, band_w) = (r * st.band_r, r * st.band_w);
        if !g.zones.is_empty() {
            // Zones in place of the red zone and the theme's bands, each clamped to the scale.
            for z in &g.zones {
                let (f0, f1) = (g.frac(z.from).clamp(0.0, 1.0), g.frac(z.to).clamp(0.0, 1.0));
                if st.face_centre.is_some() {
                    arc(window, f0, f1, band_r, band_w * 2.2, st.zones.of(z.tone).opacity(0.12));
                }
                arc(window, f0, f1, band_r, band_w, st.zones.of(z.tone));
            }
        } else if let Some(rf) = g.red_from {
            let (a, b) = if g.red_low { (0.0, g.frac(rf)) } else { (g.frac(rf), 1.0) };
            let (a, b) = (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
            // Flat bands (a theme with bands): ok over the rest of the scale, caution over the
            // tenth next to the red zone.
            if let Some(bands) = st.bands {
                let edge = g.frac(rf).clamp(0.0, 1.0);
                let (c0, c1) = if g.red_low { (edge, (edge + 0.1).min(1.0)) } else { ((edge - 0.1).max(0.0), edge) };
                let (ok0, ok1) = if g.red_low { (c1, 1.0) } else { (0.0, c0) };
                arc(window, ok0, ok1, band_r, band_w, bands.ok.into());
                arc(window, c0, c1, band_r, band_w, bands.caution.into());
            }
            match st.redline {
                Redline::Solid(red) => arc(window, a, b, band_r, band_w, col(red)),
                Redline::Hatched { bar, under } => {
                    for (w, al) in [(0.10, 0.08), (0.06, 0.16), (0.03, 0.4)] {
                        arc(window, a, b, r * 0.95, r * w, glow(under, al));
                    }
                    arc(window, a, b, r * 0.95, (r * 0.014).max(1.5), col(under));
                    let n = (((b - a) * SWEEP_DEG) / 3.0).ceil().max(1.0) as i32;
                    let lean = 3.0 * PI / 180.0;
                    for i in 0..=n {
                        let f = a + (b - a) * i as f32 / n as f32;
                        stroke(window, &[pen.at(angle(f) - lean, r * 0.82), pen.at(angle(f), r * 0.93)], 1.5, col(bar));
                    }
                }
                Redline::Stripes(red) => {
                    gradient_arc(window, pen, a, b, band_r, band_w, mix(red, st.face, 0.25), mix(red, st.face, 0.55), 1.0);
                    let n = (((b - a) * SWEEP_DEG) / 2.0).ceil().max(1.0) as i32;
                    for i in 0..=n {
                        radial(window, angle(a + (b - a) * i as f32 / n as f32), band_r - band_w / 2.0, band_r + band_w / 2.0, 1.0, col(red));
                    }
                }
                Redline::Blocks(red) => {
                    let step = if g.minor > 0.0 { (g.minor / (g.max - g.min)) as f32 } else { 0.02 };
                    let mut f = a;
                    while f < b - 1e-4 {
                        let end = (f + step).min(b);
                        arc(window, f + step * 0.12, end - step * 0.12, band_r, band_w, col(red));
                        f = end;
                    }
                }
            }
        }
        // The ticks: minors, then majors, over a soft glow on a backlit dial.
        let span = g.max - g.min;
        let n_minor = if g.minor > 0.0 { (span / g.minor).round() as i64 } else { 0 };
        let n_major = g.majors();
        if let Some(tg) = st.tick_glow {
            for i in 0..=n_major {
                radial(window, angle(i as f32 / n_major as f32), r * st.major_in, r * 0.92, st.major_w * 2.6, glow(tg, 0.16));
            }
        }
        for i in (0..=n_minor).filter(|_| n_minor > 0) {
            radial(window, angle(i as f32 / n_minor as f32), r * 0.84, r * 0.92, 1.0, col(st.minor));
        }
        for i in 0..=n_major {
            radial(window, angle(i as f32 / n_major as f32), r * st.major_in, r * 0.92, st.major_w, col(st.major));
        }
        if let Some(f) = value_f {
            let a = angle(f);
            match (ring, st.sweep) {
                // A ring dial: the sweep's cursor across the band, in place of the needle.
                (Some(_), Some(sw)) => {
                    let pts = [pen.at(a, r * RING_R), pen.at(a, r * 0.93)];
                    glow_stroke(window, &pts, 3.0, sw.lit);
                    stroke(window, &pts, 3.0, col(sw.cursor));
                }
                _ => self.paint_needle(window, pen, r, a, &st.needle),
            }
        }
        // A ring dial's inner ring, over the band, with the readout inside it.
        if let Some(rc) = ring {
            let rad = r * RING_R;
            disc(window, pen, rad, col(mix(st.face, crate::theme::BLACK, 0.55)));
            let pts = pen.circle_pts(0.0, 2.0 * PI, rad);
            if let Some(sw) = st.sweep {
                stroke(window, &pts, 6.0, glow(sw.lit, 0.12));
            }
            stroke(window, &pts, 1.5, col(rc));
        }
    }

    fn paint_needle(&self, window: &mut Window, pen: Pen, r: f32, a: f32, nd: &Needle) {
        let w = (r * 0.03).max(nd.width);
        let (r0, r1) = (r * nd.from, r * nd.to);
        if let Some(gc) = nd.glow {
            glow_stroke(window, &[pen.at(a, r0), pen.at(a, r1)], w, gc);
        }
        if nd.taper {
            // A long narrow wedge from the hub (or the tail) to a rounded point.
            let (nx, ny) = (-a.sin(), a.cos());
            let side = |rad: f32, half: f32, s: f32| point(px(pen.x + rad * a.cos() + s * half * nx), px(pen.y + rad * a.sin() + s * half * ny));
            fill(window, &[side(r0, w / 2.0, 1.0), side(r1, w * 0.14, 1.0), side(r1, w * 0.14, -1.0), side(r0, w / 2.0, -1.0)], col(nd.colour));
            if let Some(core) = nd.core {
                stroke(window, &[pen.at(a, r0 + (r1 - r0) * 0.08), pen.at(a, r1 - 1.0)], (w * 0.22).max(1.0), col(core));
            }
        } else {
            stroke(window, &[pen.at(a, r0), pen.at(a, r1)], w, col(nd.colour));
            if let Some(core) = nd.core {
                stroke(window, &[pen.at(a, r0), pen.at(a, r1)], (w * 0.35).max(1.0), col(core));
            }
        }
    }

    pub fn render(self, t: &Tokens, st: &DialStyle) -> Div {
        let st = *st;
        let size = self.size;
        let r = size / 2.0;
        let lay = self.layout(t);
        let lcd_pad = lcd_pad(&lay, r);
        let ring = st.ring.is_some() && self.large;
        let ticks = {
            let g = self.clone();
            canvas(|_, _, _| {}, move |bounds, _, window, _| g.paint(window, Pen { x: f32::from(bounds.origin.x) + r, y: f32::from(bounds.origin.y) + r }, r, &st)).absolute().top_0().left_0().size(px(size))
        };
        let numeral_font: SharedString = st.numeral_font.unwrap_or(t.mono).into();
        let face = match st.rim {
            // A polished ring lit from the top left: the box's gradient, the face inset in it.
            Rim::Chrome { dark, bright, .. } => div()
                .bg(linear_gradient(135., linear_color_stop(bright, 0.), linear_color_stop(dark, 1.)))
                .border_1()
                .border_color(dark)
                .child(face_disc(&st, size, r * CHROME_W)),
            Rim::Line(c) => div().bg(st.face).border_1().border_color(c).when(st.face_centre.is_some(), |d| d.child(face_disc(&st, size, 0.0))),
        };
        let mut face = face.relative().flex_none().size(px(size)).rounded_full().child(ticks);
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
                    .font_family(numeral_font.clone())
                    .font_weight(st.numeral_weight)
                    .text_color(st.numeral)
                    .child(text),
            );
        }
        let readout_font = SharedString::from(st.readout_font.unwrap_or(t.mono));
        if ring {
            // The caption and the readout inside the inner ring, the readout as large as fits.
            let rl = self.ring_layout(t);
            let at = |b: Rect| div().absolute().left_0().w(px(size)).top(px(b.y)).h(px(b.h)).flex().items_center().justify_center().whitespace_nowrap();
            return face
                .child(at(rl.caption).text_size(px(rl.caption_px)).text_color(st.caption).child(self.label.to_uppercase()))
                .child(at(rl.readout).text_size(px(rl.readout_px)).font_family(readout_font).font_weight(st.readout_weight).text_color(st.readout).child(self.readout));
        }
        // Hub; the caption above it and the readout below it, clear of the numerals.
        let centred = |b: Rect, size_px: f32| div().absolute().left_0().w(px(size)).top(px(b.y)).h(px(b.h)).flex().items_center().justify_center().whitespace_nowrap().text_size(px(size_px));
        let readout_text = div().font_family(readout_font).font_weight(st.readout_weight).child(self.readout);
        let readout = match st.lcd {
            // A readout too wide for a window inside the face at that height (the dial's chord
            // at the readout's foot) is drawn as plain text in the numerals' colour instead.
            Some((bg, fg)) if let Some(pad) = lcd_pad => centred(lay.readout, lay.readout_px).child(
                readout_text
                    .px(px(pad))
                    .rounded(px(2.))
                    .bg(linear_gradient(180., linear_color_stop(mix(bg, crate::theme::WHITE, 0.82), 0.), linear_color_stop(bg, 1.)))
                    .text_color(fg)
                    .border_1()
                    .border_color(Hsla::from(fg).opacity(0.35)),
            ),
            Some(_) => centred(lay.readout, lay.readout_px).text_color(st.numeral).child(readout_text),
            None => centred(lay.readout, lay.readout_px).text_color(st.readout).child(readout_text),
        };
        let hub = st.hub.map(|(fill, ring)| {
            let hub = div().absolute().left(px(lay.hub.x)).top(px(lay.hub.y)).size(px(lay.hub.w)).rounded_full().border_1().border_color(ring);
            // A domed cap on a dark look: lit from the top left; the theme's flat disc otherwise.
            if st.face_centre.is_some() { hub.bg(linear_gradient(135., linear_color_stop(mix(fill, crate::theme::WHITE, 0.75), 0.), linear_color_stop(fill, 1.))) } else { hub.bg(fill) }
        });
        face.children(hub).child(centred(lay.caption, lay.caption_px).text_color(st.caption).child(self.label)).child(readout)
    }

    /// The tachometer as a strip: an arc round a pod on the left (where the gear and the engine
    /// speed read) that runs on as a straight line along the top for `reach` px from the dial's
    /// left edge (over the centre column), the value lit along it with the sweep's gradient and
    /// cursor, the red zone striped. The box is the dial's own `size` square; the line paints
    /// past it to the right.
    pub fn render_strip(self, t: &Tokens, st: &DialStyle, reach: f32, gear: AnyElement) -> Div {
        let st = *st;
        let size = self.size;
        let tr = Track::new(size, reach);
        let lay = self.layout(t);
        let numeral_font: SharedString = st.numeral_font.unwrap_or(t.mono).into();
        let readout_font: SharedString = st.readout_font.unwrap_or(t.mono).into();
        let paint = {
            let g = self.clone();
            canvas(|_, _, _| {}, move |bounds, _, window, _| g.paint_strip(window, (f32::from(bounds.origin.x), f32::from(bounds.origin.y)), &tr, &st))
                .absolute()
                .top_0()
                .left_0()
                .w(px(reach))
                .h(px(size))
        };
        let inset = tr.r - (tr.rb - tr.bw / 2.0);
        let mut pod = div().relative().flex_none().size(px(size)).when(st.face_centre.is_some(), |d| d.child(face_disc(&st, size, inset + 1.0))).child(paint);
        let n = self.majors();
        for i in 0..=n {
            let text = format_label((self.min + self.major * i as f64) / self.label_div);
            let (w, h) = (text_w(text.chars().count(), lay.numeral_px), line_h(lay.numeral_px));
            let (x, y) = tr.numeral_at(tr.total * i as f32 / n as f32, h);
            pod = pod.child(
                div()
                    .absolute()
                    .left(px(x - w / 2.0 - 8.0))
                    .top(px(y - h / 2.0))
                    .w(px(w + 16.0))
                    .h(px(h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(lay.numeral_px))
                    .font_family(numeral_font.clone())
                    .font_weight(st.numeral_weight)
                    .text_color(st.numeral)
                    .child(text),
            );
        }
        let r = tr.r;
        let row = |top: f32, h: f32| div().absolute().left_0().w(px(size)).top(px(top)).h(px(h)).flex().items_center().justify_center().whitespace_nowrap();
        let ro_h = line_h(lay.readout_px);
        pod.child(div().absolute().left_0().w(px(size)).top(px(r * STRIP_GEAR_TOP)).flex().justify_center().child(gear))
            .child(row(r * STRIP_READOUT_TOP, ro_h).text_size(px(lay.readout_px)).font_family(readout_font).font_weight(st.readout_weight).text_color(st.readout).child(self.readout))
            .child(row(r * STRIP_READOUT_TOP + ro_h, line_h(lay.caption_px)).text_size(px(lay.caption_px)).text_color(st.caption).child(self.label))
    }

    fn paint_strip(&self, window: &mut Window, origin: (f32, f32), tr: &Track, st: &DialStyle) {
        let (ox, oy) = origin;
        let pt = |s: f32, off: f32| {
            let (x, y) = tr.at(s, off);
            point(px(ox + x), px(oy + y))
        };
        // Points along the track from `s0` to `s1` at `off` from its centre line, finely on the
        // arc and at its ends on the line.
        let along = |s0: f32, s1: f32, off: f32| -> Vec<Point<Pixels>> {
            let mut v = vec![pt(s0, off)];
            let arc_end = tr.arc_len.min(s1);
            let mut s = s0;
            while s + 4.0 < arc_end {
                s += 4.0;
                v.push(pt(s, off));
            }
            if s0 < tr.arc_len && s1 > tr.arc_len {
                v.push(pt(tr.arc_len, off));
            }
            v.push(pt(s1, off));
            v
        };
        let across = |window: &mut Window, s: f32, o0: f32, o1: f32, w: f32, colour: Hsla| stroke(window, &[pt(s, o0), pt(s, o1)], w, colour);
        let bw = tr.bw;
        let sw = st.sweep.unwrap_or(Sweep { dim: st.minor, lit: st.major, track: st.face, cursor: st.major });
        // The rest of the pod's circle.
        let pen = Pen { x: ox + tr.r, y: oy + tr.r };
        stroke(window, &pen.circle_pts(1.5 * PI, 0.75 * PI + 2.0 * PI, tr.rb), 1.0, col(mix(st.minor, st.face, 0.35)));
        // The unlit track and its edges.
        stroke(window, &along(0.0, tr.total, 0.0), bw, col(sw.track));
        let edge = col(mix(st.minor, st.face, 0.45));
        stroke(window, &along(0.0, tr.total, bw / 2.0 + 0.5), 1.0, edge);
        stroke(window, &along(0.0, tr.total, -bw / 2.0 - 0.5), 1.0, edge);
        // The red zone: a translucent band crossed by close bars.
        let s_of = |v: f64| self.frac(v).clamp(0.0, 1.0) * tr.total;
        if let Some(rf) = self.red_from {
            let (a, b) = if self.red_low { (0.0, s_of(rf)) } else { (s_of(rf), tr.total) };
            let red = match st.redline {
                Redline::Solid(c) | Redline::Stripes(c) | Redline::Blocks(c) => c,
                Redline::Hatched { under, .. } => under,
            };
            stroke(window, &along(a, b, 0.0), bw, col(mix(red, sw.track, 0.38)));
            let mut s = a + 1.5;
            while s < b {
                across(window, s, -bw / 2.0, bw / 2.0, 1.2, col(red));
                s += 3.5;
            }
            stroke(window, &along(a, b, bw / 2.0 + 0.5), 1.5, col(red));
        }
        // The value: a gradient from dim at zero to bright at the value, then the cursor.
        let value_s = self.value.map(s_of);
        if let Some(sv) = value_s.filter(|s| *s > 0.5) {
            let n = (sv / 8.0).ceil().max(1.0) as usize;
            let step = sv / n as f32;
            for i in 0..n {
                let s0 = step * i as f32;
                let k = ((i as f32 + 0.5) / n as f32).powf(1.8);
                stroke(window, &along(s0, (s0 + step * 1.4).min(sv), 0.0), bw, col(mix(sw.lit, sw.dim, k)));
            }
        }
        // The ticks: majors across the band, minors on its outer half.
        let minors = if self.minor > 0.0 { ((self.max - self.min) / self.minor).round() as i64 } else { 0 };
        for i in (0..=minors).filter(|_| minors > 0) {
            across(window, tr.total * i as f32 / minors as f32, bw * 0.1, bw / 2.0, 1.0, col(st.minor));
        }
        let majors = self.majors();
        for i in 0..=majors {
            across(window, tr.total * i as f32 / majors as f32, -bw / 2.0, bw / 2.0 + 2.0, 1.5, col(st.major));
        }
        if let Some(sv) = value_s {
            let pts = [pt(sv, -bw / 2.0 - 3.0), pt(sv, bw / 2.0 + 3.0)];
            glow_stroke(window, &pts, 3.0, sw.lit);
            stroke(window, &pts, 3.0, col(sw.cursor));
        }
    }
}

/// Where the strip tachometer's gear sits in its pod, and the engine speed under it: the top of
/// each, as fractions of the radius.
pub(crate) const STRIP_GEAR_TOP: f32 = 0.50;
pub(crate) const STRIP_READOUT_TOP: f32 = 1.30;

/// The strip tachometer's path: an arc of radius `rb` about the pod's centre from the scale's
/// start (bottom left) round to the top, then a straight line to the right; `s` is the distance
/// along it, px, and an offset is outwards from it (away from the pod, upwards on the line).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Track {
    pub r: f32,
    pub rb: f32,
    pub bw: f32,
    pub arc_len: f32,
    pub total: f32,
}

impl Track {
    pub fn new(size: f32, reach: f32) -> Track {
        let r = size / 2.0;
        let rb = r * 0.90;
        let arc_len = rb * 0.75 * PI;
        Track { r, rb, bw: r * 0.085, arc_len, total: arc_len + (reach - r - 2.0).max(0.0) }
    }

    /// The point `s` along the path, `off` outwards from it, px from the pod's top left.
    pub fn at(&self, s: f32, off: f32) -> (f32, f32) {
        if s <= self.arc_len {
            let a = 0.75 * PI + s / self.rb;
            (self.r + (self.rb + off) * a.cos(), self.r + (self.rb + off) * a.sin())
        } else {
            (self.r + (s - self.arc_len), self.r - self.rb - off)
        }
    }

    /// Where a numeral `h` px high is centred for the point `s`: inside the band.
    pub fn numeral_at(&self, s: f32, h: f32) -> (f32, f32) {
        self.at(s, -(self.bw / 2.0 + 4.0 + h * 0.55))
    }
}

/// An LCD window's side padding, as a fraction of the readout's text size.
const LCD_PAD: f32 = 0.35;

/// The side padding of the readout's LCD window on a dial of radius `r`: [`LCD_PAD`] of the text
/// size, less where the face is narrower at the window's foot (a small dial), down to 1 px; none
/// when even that does not fit (the window is then left out).
pub(crate) fn lcd_pad(lay: &Layout, r: f32) -> Option<f32> {
    let foot = lay.readout.y + lay.readout.h - r;
    let half_chord = (r * r - foot * foot).max(0.0).sqrt();
    let room = half_chord - lay.readout.w / 2.0 - 2.0;
    (room >= 1.0).then(|| room.min(lay.readout_px * LCD_PAD))
}

fn format_label(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.1}") }
}
