//! The instrument cluster's look (View > Cluster): the Dashboard's dials, its centre tiles and the
//! housing behind them. Standard draws them in the app theme's colours; the others are cluster
//! looks of their own, the same in either theme. Every scale, red line, unit and readout stays
//! the one the strategy and the engine give, and every panel keeps its place. The looks' colours
//! and faces are in `theme.rs` (`look`).
//!
//! - Sport: a black face in a polished ring lit red from inside, bold white numerals and ticks, a
//!   glowing red-orange needle, a lit ring round the hub and a hatched red line.
//! - Digital: a backlit screen. The tachometer is a strip: an arc round the gear that runs on
//!   along the top over the centre column, lit in a blue gradient to a white cursor, the red zone
//!   a striped block. The speedometer is a ring with its number inside and a blue band sweeping
//!   round it; the small dials sweep a blue gradient to a white pointer.
//! - Classic: a matte black face, plain white numerals, a thin orange needle on a black cap, red
//!   line blocks, and the readouts in grey-green backlit LCD windows.

use gpui_kit::*;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The cluster looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClusterKind {
    /// The app theme's dials.
    #[default]
    Standard,
    Sport,
    Digital,
    Classic,
}

impl ClusterKind {
    pub const ALL: [ClusterKind; 4] = [ClusterKind::Standard, ClusterKind::Sport, ClusterKind::Digital, ClusterKind::Classic];

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            ClusterKind::Standard => "standard",
            ClusterKind::Sport => "sport",
            ClusterKind::Digital => "digital",
            ClusterKind::Classic => "classic",
        }
    }

    pub fn from_key(key: &str) -> Option<ClusterKind> {
        ClusterKind::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// The active look (an index into [`ClusterKind::ALL`]), process-wide like the theme.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub fn kind() -> ClusterKind {
    ClusterKind::ALL.get(ACTIVE.load(Ordering::Relaxed)).copied().unwrap_or_default()
}

pub fn set(kind: ClusterKind) {
    ACTIVE.store(ClusterKind::ALL.iter().position(|k| *k == kind).unwrap_or(0), Ordering::Relaxed);
}

/// The installed font families, noted once (`theme::apply`), so a look names faces in order of
/// preference and the first installed one is drawn.
static FONTS: OnceLock<Vec<String>> = OnceLock::new();

pub fn note_fonts(cx: &App) {
    FONTS.get_or_init(|| cx.text_system().all_font_names());
}

/// The first of `faces` that is installed, else the system face.
pub(crate) fn face(faces: &'static [&'static str]) -> &'static str {
    let installed = FONTS.get();
    faces.iter().copied().find(|f| installed.is_some_and(|i| i.iter().any(|n| n == f))).unwrap_or(".SystemUIFont")
}

pub use crate::theme::look;

#[cfg(test)]
mod tests {
    use super::{ClusterKind, look};
    use crate::theme::THEMES;
    use gpui_kit::Rgba;

    fn lum(c: Rgba) -> f64 {
        let ch = |v: f32| {
            let v = v as f64;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    }

    fn contrast(a: Rgba, b: Rgba) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// The keys round-trip and an unknown one is refused.
    #[test]
    fn keys_round_trip() {
        for k in ClusterKind::ALL {
            assert_eq!(ClusterKind::from_key(k.key()), Some(k));
        }
        assert_eq!(ClusterKind::from_key("beige"), None);
    }

    /// Every look, over either theme, keeps the theme's sizes (only paint differs), and its text
    /// reads: numerals, captions and readouts on the face, tile text on the tiles, gear text on
    /// the housing (4.5:1; captions and tile labels 3:1, as the theme's muted text).
    #[test]
    fn looks_keep_the_sizes_and_the_text_reads() {
        for t in THEMES {
            for k in ClusterKind::ALL {
                let l = look(k, t);
                let (a, b) = (&l.tokens, *t);
                assert_eq!([a.t_note, a.t_ui, a.t_display_s, a.t_display_xl, a.row, a.cell], [b.t_note, b.t_ui, b.t_display_s, b.t_display_xl, b.row, b.cell], "{k:?}");
                let d = l.dial;
                if k == ClusterKind::Standard {
                    continue;
                }
                assert!(contrast(d.numeral, d.face) >= 4.5, "{k:?} numerals");
                assert!(contrast(d.caption, d.face) >= 3.0, "{k:?} caption");
                let (rb, rf) = d.lcd.unwrap_or((d.face, d.readout));
                assert!(contrast(rf, rb) >= 4.5, "{k:?} readout");
                assert!(contrast(a.c.text, a.c.raised) >= 4.5, "{k:?} tile value");
                assert!(contrast(a.c.muted, a.c.raised) >= 3.0, "{k:?} tile label");
                let h = l.housing.expect("a look of its own has a housing");
                assert!(contrast(h.text, h.bg) >= 4.5 && contrast(h.muted, h.bg) >= 3.0, "{k:?} housing text");
                // A disabled tile (drawn at DISABLED_ALPHA over the housing) still reads.
                let o = l.off.unwrap_or(l.tokens);
                let a = crate::theme::DISABLED_ALPHA;
                let tile = crate::theme::mix(o.c.raised, h.bg, a);
                assert!(contrast(crate::theme::mix(o.c.muted, h.bg, a), tile) >= 2.0 && contrast(crate::theme::mix(o.c.text, h.bg, a), tile) >= 3.0, "{k:?} disabled tile");
                for z in [d.zones.rich, d.zones.stoich, d.zones.lean] {
                    assert!(contrast(z, d.face) >= 3.0, "{k:?} zone on the face");
                }
            }
        }
    }
}
