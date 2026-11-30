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
use crate::gauge::{DialStyle, ZoneColours};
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
    /// Window, dashboard, panels.
    pub bg: Rgba,
    /// List panes and fields (disassembly, memory, logs, the routine library, inputs).
    pub list: Rgba,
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
    /// Text on a selected row.
    pub on_selected: Rgba,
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
    /// Lit lamps and pills of each status role (text roles above, fills here: a dark status
    /// colour reads as text on a light theme, a bright one as a lamp).
    pub ok_fill: Rgba,
    pub warn_fill: Rgba,
    pub error_fill: Rgba,
    pub info_fill: Rgba,
    /// Text on any lit lamp.
    pub on_status: Rgba,
    /// Tooltips and popovers.
    pub popover: Rgba,
    /// Text of disabled kit controls and input placeholders.
    pub disabled: Rgba,
    /// Gauge dial face.
    pub gauge_face: Rgba,
    /// Fill of a read-only meter.
    pub meter_fill: Rgba,
}

/// A status role: its text colour and its lamp fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Ok,
    Warn,
    Error,
    Info,
}

impl Palette {
    /// The lamp fill of `role`.
    pub fn fill(&self, role: Role) -> Rgba {
        match role {
            Role::Ok => self.ok_fill,
            Role::Warn => self.warn_fill,
            Role::Error => self.error_fill,
            Role::Info => self.info_fill,
        }
    }
}

/// The four edge colours of a two-pixel bevel, light from the top left.
#[derive(Clone, Copy, Debug)]
pub struct Bevels {
    pub hi: Rgba,
    pub light: Rgba,
    pub shadow: Rgba,
    pub dark: Rgba,
}

/// Gauge bands under the red zone: an ok band and a caution band next to the red one.
#[derive(Clone, Copy, Debug)]
pub struct Bands {
    pub ok: Rgba,
    pub caution: Rgba,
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
    /// UI families, first installed one wins.
    pub sans: &'static [&'static str],
    /// Bevelled frames (raised panels and buttons, sunken fields, lists and readouts), or none.
    pub bevel: Option<Bevels>,
    /// Section bars: a horizontal gradient behind ON_ACCENT text, or none (a MUTED heading).
    pub section_bar: Option<(Rgba, Rgba)>,
    /// Gauge bands, or none (the red zone only).
    pub bands: Option<Bands>,
    /// Kit drop shadows.
    pub shadow: bool,
}

/// The default dark theme (spec §2.1-2.4).
pub const MODERN: Tokens = Tokens {
    c: Palette {
        bg: hex(0x0B0C0E),
        list: hex(0x0B0C0E),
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
        on_selected: hex(0xECECEF),
        hover: hexa(0xFFFFFF0F),
        text_selection: hexa(0x2A5EE873),
        ok: hex(0x30D158),
        warn: hex(0xFF9F0A),
        error: hex(0xFF453A),
        live: hex(0xFFD60A),
        info: hex(0x64D2FF),
        series_1: hex(0x64D2FF),
        ok_fill: hex(0x30D158),
        warn_fill: hex(0xFF9F0A),
        error_fill: hex(0xFF453A),
        info_fill: hex(0x64D2FF),
        on_status: hex(0x0B0C0E),
        popover: hex(0x1A1B1F),
        disabled: hex(0x8E8F96),
        gauge_face: hex(0x1A1B1F),
        meter_fill: hex(0x8E8F96),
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
    mono: MONO_MODERN,
    sans: &[".SystemUIFont"],
    bevel: None,
    section_bar: None,
    bands: None,
    shadow: true,
};

/// The late-1990s dealer diagnostic look (spec §2.5): a light grey face, bevelled frames, white
/// lists with a navy selection, square corners, flat VGA status colours. Sizes are Modern's, so
/// the layout is the same in both themes. Values: `docs/plans/evidence/ui-retro/notes.md`;
/// status text is darkened from the VGA set to keep the contrast floors on the grey face.
pub const RETRO: Tokens = Tokens {
    c: Palette {
        bg: hex(0xC0C0C0),
        list: hex(0xFFFFFF),
        surface: hex(0xC0C0C0),
        raised: hex(0xC0C0C0),
        border: hex(0x808080),
        border_strong: hex(0x404040),
        text: hex(0x000000),
        text_2: hex(0x202020),
        muted: hex(0x444444),
        faint: hex(0x666666),
        accent: hex(0x000080),
        accent_hover: hex(0x0000A0),
        accent_active: hex(0x000060),
        on_accent: hex(0xFFFFFF),
        selected: hex(0x000080),
        on_selected: hex(0xFFFFFF),
        hover: hexa(0x0000801F),
        text_selection: hexa(0x00008066),
        ok: hex(0x005500),
        warn: hex(0x6B3E00),
        error: hex(0x990000),
        live: hex(0x800080),
        info: hex(0x004C78),
        series_1: hex(0x0000FF),
        ok_fill: hex(0x00C000),
        warn_fill: hex(0xFFFF00),
        error_fill: hex(0xFF0000),
        info_fill: hex(0x00FFFF),
        on_status: hex(0x000000),
        popover: hex(0xFFFFE1),
        // Darker than the reference #808080 (3.9:1 on white): it is also the kit's placeholder
        // colour, and placeholders sit on the white fields.
        disabled: hex(0x6D6D6D),
        gauge_face: hex(0xFFFFFF),
        meter_fill: hex(0x000080),
    },
    r: 0.0,
    r_sm: 0.0,
    heat_s: 0.70,
    heat_l: 0.72,
    mono: MONO_RETRO,
    sans: &["Tahoma", "Verdana", ".SystemUIFont"],
    bevel: Some(Bevels { hi: hex(0xFFFFFF), light: hex(0xDFDFDF), shadow: hex(0x808080), dark: hex(0x000000) }),
    section_bar: Some((hex(0x000080), hex(0x1084D0))),
    bands: Some(Bands { ok: hex(0x008000), caution: hex(0xFFFF00) }),
    shadow: false,
    ..MODERN
};

/// The themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeKind {
    #[default]
    Modern,
    Retro,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 2] = [ThemeKind::Modern, ThemeKind::Retro];

    pub fn tokens(self) -> &'static Tokens {
        match self {
            ThemeKind::Modern => &MODERN,
            ThemeKind::Retro => &RETRO,
        }
    }

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            ThemeKind::Modern => "modern",
            ThemeKind::Retro => "retro",
        }
    }

    pub fn from_key(key: &str) -> Option<ThemeKind> {
        ThemeKind::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// Every theme's tokens (the tests run over all of them).
#[cfg(test)]
pub const THEMES: &[&Tokens] = &[&MODERN, &RETRO];

// ----------------------------------------------------------------------------- cluster looks
// The Dashboard's cluster looks (View > Cluster, `cluster.rs`): their colours and faces.

/// Everything a look paints on the Dashboard besides the lamps and the key row.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub dial: DialStyle,
    /// The tokens the centre column draws with (the theme's sizes, the look's colours).
    pub tokens: Tokens,
    /// The tokens of a centre tile drawn disabled (no source for its value): an unlit tile that
    /// still reads at the disabled opacity on the housing; none: the same as `tokens`.
    pub off: Option<Tokens>,
    /// The housing behind the dials and the centre column, and the text drawn straight on it
    /// (the gear), or none (Standard: the dashboard's own background).
    pub housing: Option<Housing>,
    /// The tachometer as a strip (`Gauge::render_strip`), the gear in its pod.
    pub strip: bool,
}

/// A look's housing: a vertical gradient from `top` to `bg`, its edge, and the text on it.
#[derive(Clone, Copy, Debug)]
pub struct Housing {
    pub top: Rgba,
    pub bg: Rgba,
    pub edge: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
}

pub const WHITE: Rgba = hex(0xFFFFFF);
pub const BLACK: Rgba = hex(0x000000);

/// The zones of the AFR dial on a dark face: blue rich, green stoichiometric, red lean.
const DARK_ZONES: ZoneColours = ZoneColours { rich: RICH_ON_DARK, stoich: hex(0x2FD158), lean: hex(0xFF3B30) };

/// The AFR dial's rich zone on a dark face and on a light one (the flat VGA blue).
pub const RICH_ON_DARK: Rgba = hex(0x2F8CFF);
pub const RICH_ON_LIGHT: Rgba = hex(0x0000FF);

/// The look `kind` over the theme `t`.
pub fn look(kind: crate::cluster::ClusterKind, t: &Tokens) -> Look {
    use crate::cluster::{ClusterKind, face};
    use crate::gauge::{Needle, Redline, Rim, Sweep};
    let tokens = |c: Palette| Tokens { c, bevel: None, section_bar: None, bands: None, shadow: false, r: 4.0, r_sm: 2.0, ..*t };
    match kind {
        ClusterKind::Standard => Look { dial: DialStyle::standard(t), tokens: *t, off: None, housing: None, strip: false },
        // A black face in a polished ring lit red from inside, bold white numerals and ticks, a
        // glowing red-orange needle, a lit ring round the hub, a hatched red line.
        ClusterKind::Sport => {
            let sans = face(&["Helvetica Neue", "Arial", "Liberation Sans", "DejaVu Sans"]);
            Look {
                dial: DialStyle {
                    face: hex(0x050506),
                    face_centre: Some(hex(0x1C1C20)),
                    rim: Rim::Chrome { dark: hex(0x2A2A2E), bright: hex(0xD9DDE3), lit: hex(0xFF3A22) },
                    hub_glow: Some(hex(0xFF2A1A)),
                    scale_arc: None,
                    major: hex(0xFFFFFF),
                    major_w: 3.0,
                    major_in: 0.75,
                    tick_glow: Some(hex(0xFFFFFF)),
                    minor: hex(0xD8D8D8),
                    numeral: hex(0xFFFFFF),
                    numeral_weight: FontWeight::BOLD,
                    numeral_font: Some(sans),
                    caption: hex(0xCFCFD4),
                    readout: hex(0xFFFFFF),
                    readout_weight: FontWeight::SEMIBOLD,
                    readout_font: Some(sans),
                    lcd: None,
                    needle: Needle { colour: hex(0xFF3B1F), width: 4.5, from: 0.13, to: 0.86, taper: true, glow: Some(hex(0xFF2A1A)), core: Some(hex(0xFFB29E)) },
                    hub: Some((hex(0x101012), hex(0xFF3A22))),
                    sweep: None,
                    ring: None,
                    redline: Redline::Hatched { bar: hex(0xF2F2F2), under: hex(0xFF2A1A) },
                    band_r: 0.88,
                    band_w: 0.07,
                    bands: None,
                    zones: DARK_ZONES,
                },
                tokens: tokens(Palette {
                    bg: hex(0x050505),
                    surface: hex(0x26262A),
                    raised: hex(0x121214),
                    border: hex(0x2A2A2E),
                    border_strong: hex(0x3A3A3E),
                    text: hex(0xFFFFFF),
                    text_2: hex(0xD6D6D6),
                    muted: hex(0xA2A2A8),
                    faint: hex(0x5A5A60),
                    accent: hex(0xFF3B1F),
                    warn: hex(0xFFB020),
                    ..t.c
                }),
                off: None,
                housing: Some(Housing { top: hex(0x141416), bg: hex(0x030303), edge: hex(0x3A1A16), text: hex(0xFFFFFF), muted: hex(0xA2A2A8) }),
                strip: false,
            }
        }
        // A backlit screen: the tachometer a strip that arcs round the gear and runs along the
        // top, lit in a blue gradient to a white cursor with a striped red block; the
        // speedometer a ring with its number inside, the blue band sweeping round it.
        ClusterKind::Digital => {
            let sans = face(&["Avenir Next", "Helvetica Neue", "Arial", "DejaVu Sans"]);
            Look {
                dial: DialStyle {
                    face: hex(0x03050A),
                    face_centre: Some(hex(0x0D1526)),
                    rim: Rim::Line(hex(0x4A5566)),
                    hub_glow: None,
                    scale_arc: Some(hex(0x2A3344)),
                    major: hex(0xF4F6FA),
                    major_w: 1.5,
                    major_in: 0.82,
                    tick_glow: None,
                    minor: hex(0x7F8899),
                    numeral: hex(0xF4F6FA),
                    numeral_weight: FontWeight::MEDIUM,
                    numeral_font: Some(sans),
                    caption: hex(0xA7B0BF),
                    readout: hex(0xFFFFFF),
                    readout_weight: FontWeight::MEDIUM,
                    readout_font: Some(sans),
                    lcd: None,
                    needle: Needle { colour: hex(0xFFFFFF), width: 2.5, from: 0.76, to: 0.97, taper: false, glow: Some(hex(0x5AA2FF)), core: None },
                    hub: None,
                    sweep: Some(Sweep { dim: hex(0x0A2350), lit: hex(0x3D8EFF), track: hex(0x0B111C), cursor: hex(0xFFFFFF) }),
                    ring: Some(hex(0x8C97AA)),
                    redline: Redline::Stripes(hex(0xFF3B3B)),
                    band_r: 0.965,
                    band_w: 0.035,
                    bands: None,
                    zones: DARK_ZONES,
                },
                tokens: tokens(Palette {
                    bg: hex(0x04060A),
                    surface: hex(0x1A2230),
                    raised: hex(0x0B1019),
                    border: hex(0x262E3C),
                    border_strong: hex(0x3A4150),
                    text: hex(0xF4F6FA),
                    text_2: hex(0xC8CED8),
                    muted: hex(0x8E97A6),
                    faint: hex(0x4A5262),
                    accent: hex(0x3D8EFF),
                    warn: hex(0xFF9F0A),
                    ..t.c
                }),
                off: None,
                housing: Some(Housing { top: hex(0x0C111B), bg: hex(0x020306), edge: hex(0x3A4352), text: hex(0xF4F6FA), muted: hex(0x8E97A6) }),
                strip: true,
            }
        }
        // A matte black face, plain white numerals, a thin orange needle on a black cap, red
        // line blocks, and the readouts in grey-green backlit LCD windows.
        ClusterKind::Classic => {
            let din = face(&["DIN Alternate", "Arial", "Liberation Sans", "DejaVu Sans"]);
            let (lcd_bg, lcd_fg) = (hex(0xAEB89E), hex(0x1C2418));
            Look {
                dial: DialStyle {
                    face: hex(0x0C0C0C),
                    face_centre: Some(hex(0x181818)),
                    rim: Rim::Line(hex(0x3A3A3A)),
                    hub_glow: None,
                    scale_arc: None,
                    major: hex(0xF5F5F5),
                    major_w: 2.5,
                    major_in: 0.74,
                    tick_glow: None,
                    minor: hex(0xD0D0D0),
                    numeral: hex(0xF5F5F5),
                    numeral_weight: FontWeight::NORMAL,
                    numeral_font: Some(din),
                    caption: hex(0xD0D0D0),
                    readout: lcd_fg,
                    readout_weight: FontWeight::MEDIUM,
                    readout_font: None,
                    lcd: Some((lcd_bg, lcd_fg)),
                    needle: Needle { colour: hex(0xFF8A1A), width: 3.0, from: -0.18, to: 0.88, taper: true, glow: None, core: None },
                    hub: Some((hex(0x0A0A0A), hex(0x2E2E2E))),
                    sweep: None,
                    ring: None,
                    redline: Redline::Blocks(hex(0xE8262B)),
                    band_r: 0.90,
                    band_w: 0.07,
                    bands: None,
                    zones: DARK_ZONES,
                },
                tokens: tokens(Palette {
                    bg: hex(0x161616),
                    surface: hex(0x8E987F),
                    raised: lcd_bg,
                    border: hex(0x8E987F),
                    border_strong: hex(0x6E7862),
                    text: lcd_fg,
                    text_2: hex(0x2A3324),
                    muted: hex(0x3E4A36),
                    faint: hex(0x6E7862),
                    accent: lcd_fg,
                    warn: hex(0x8A2A00),
                    ..t.c
                }),
                // Unlit, a tile is the housing's grey with light print: the LCD's dark ink at the
                // disabled opacity would not read on the housing.
                off: Some(tokens(Palette { raised: hex(0x202020), surface: hex(0x303030), border: hex(0x303030), text: hex(0xF5F5F5), text_2: hex(0xD0D0D0), muted: hex(0xBDBDBD), accent: hex(0xBDBDBD), ..t.c })),
                housing: Some(Housing { top: hex(0x1E1E1E), bg: hex(0x101010), edge: hex(0x2E2E2E), text: hex(0xF5F5F5), muted: hex(0xBDBDBD) }),
                strip: false,
            }
        }
    }
}

/// The Hex window's text colours for each region kind, per theme (`hexmodel::colour`). Each reads
/// at 4.5:1 on the theme's `list` colour (`hexmodel::tests::region_colours_meet_the_contrast_floor`).
#[derive(Clone, Copy, Debug)]
pub struct RegionPalette {
    pub table: Rgba,
    pub curve: Rgba,
    pub scalar: Rgba,
    pub flag: Rgba,
    pub ram: Rgba,
    pub code: Rgba,
    pub args: Rgba,
    pub jump: Rgba,
    pub header: Rgba,
    pub data: Rgba,
    pub fill: Rgba,
}

pub const MODERN_REGIONS: RegionPalette = RegionPalette {
    table: hex(0x5AC8FA),
    curve: hex(0xBF8CFF),
    scalar: hex(0xFFB86B),
    flag: hex(0xFF7EB6),
    ram: hex(0x7EE0A1),
    code: hex(0xB4B5BB),
    args: hex(0xD8C88A),
    jump: hex(0x9FD7D0),
    header: hex(0xE0E0A0),
    data: hex(0xECECEF),
    fill: hex(0x8E8F96),
};

pub const RETRO_REGIONS: RegionPalette = RegionPalette {
    table: hex(0x00507A),
    curve: hex(0x5B2A99),
    scalar: hex(0x8A4B00),
    flag: hex(0x99004D),
    ram: hex(0x006B2E),
    code: hex(0x202020),
    args: hex(0x5E5200),
    jump: hex(0x00605A),
    header: hex(0x5E5E00),
    data: hex(0x000000),
    fill: hex(0x6D6D6D),
};

impl RegionPalette {
    pub fn for_theme(kind: ThemeKind) -> &'static RegionPalette {
        match kind {
            ThemeKind::Modern => &MODERN_REGIONS,
            ThemeKind::Retro => &RETRO_REGIONS,
        }
    }
}

impl Tokens {
    /// The table heat colour at `t` (0 = lowest cell, 1 = highest).
    pub fn heat(&self, t: f64) -> Hsla {
        let t = t.clamp(0.0, 1.0) as f32;
        hsla((1.0 - t) * 0.62, self.heat_s, self.heat_l, 1.0)
    }
}

/// The active theme (an index into [`ThemeKind::ALL`]). The theme is process-wide (one per app),
/// so it is read without a context: list-row processors and gauges draw with it too.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// The active theme.
pub fn kind() -> ThemeKind {
    ThemeKind::ALL.get(ACTIVE.load(Ordering::Relaxed)).copied().unwrap_or_default()
}

/// The active theme's tokens.
pub fn tok() -> &'static Tokens {
    kind().tokens()
}

/// The monospace faces: macOS ships Menlo and Courier New; elsewhere DejaVu Sans Mono and
/// Liberation Mono (metric-compatible with Courier New) are the common ones, and a missing face
/// falls back to a proportional one, which breaks every column the UI lines up.
const MONO_MODERN: &str = if cfg!(target_os = "macos") { "Menlo" } else { "DejaVu Sans Mono" };
const MONO_RETRO: &str = if cfg!(target_os = "macos") { "Courier New" } else { "Liberation Mono" };

/// The fixed-pitch family for numbers.
pub fn mono() -> &'static str {
    tok().mono
}

/// What a readout shows when it has no value.
pub const NO_VALUE: &str = "--";

/// `v` with `prec` decimals, never a negative zero: a value that rounds to zero shows as `0`,
/// whatever its sign.
pub fn fixed(v: f64, prec: usize) -> String {
    let s = format!("{v:.prec$}");
    match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|ch| ch == '0' || ch == '.') => rest.to_string(),
        _ => s,
    }
}

/// The theme and units saved in the settings. The system appearance is never followed.
pub fn install(cx: &mut App) {
    let saved = crate::settings::load();
    crate::units::set(saved.units);
    crate::cluster::set(saved.cluster);
    apply(saved.theme, cx);
}

/// Makes `kind` the active theme and pushes its tokens into the kit theme, so kit widgets use the
/// same roles: `.primary()` buttons, checked switches and (in Modern) checkboxes, the focus ring and the tab
/// underline in the accent; hover and selected rows apart; banners in the status colours. The
/// kit's own base (dark for Modern, light for Retro) is reloaded first, so nothing of the other
/// theme is left behind.
pub fn apply(kind: ThemeKind, cx: &mut App) {
    crate::cluster::note_fonts(cx);
    let index = ThemeKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    ACTIVE.store(index, Ordering::Relaxed);
    let t = kind.tokens();
    let c = t.c;
    let h = |v: Rgba| -> Hsla { v.into() };
    let installed = cx.text_system().all_font_names();
    let sans: SharedString = t.sans.iter().find(|f| f.starts_with('.') || installed.iter().any(|n| n == *f)).copied().unwrap_or(".SystemUIFont").into();
    Theme::change(if t.bevel.is_some() { ThemeMode::Light } else { ThemeMode::Dark }, None, cx);
    Theme::update(cx, |th| {
        th.font_family = sans;
        th.shadow = t.shadow;
        th.background = h(c.list);
        th.foreground = h(c.text);
        th.muted_foreground = h(c.disabled);
        th.border = h(c.border);
        th.input = h(c.border);
        th.tab_bar = h(c.surface);
        th.popover = h(c.popover);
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
        if t.bevel.is_some() {
            // Bevelled buttons are the face colour with black text; the default button is told
            // apart by its ring (`button`).
            let (face, fg) = (h(c.raised), h(c.text));
            th.button = face;
            th.button_hover = face;
            th.button_active = face;
            th.button_foreground = fg;
            th.button_primary = face;
            th.button_primary_hover = face;
            th.button_primary_active = face;
            th.button_primary_foreground = fg;
            th.secondary_foreground = fg;
            th.tab_foreground = h(c.muted);
            th.tab_active_foreground = fg;
            th.colors.list = h(c.list);
        }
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

/// How a [`bevel`] frame sits: raised (panels, buttons), sunken (fields, lists, readouts), or a
/// raised default button with its extra black ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Raised,
    Sunken,
    Default,
}

/// The theme's two-pixel bevel for a box, as an absolute overlay child (`.children(bevel(..))`):
/// it covers the box's edge and takes no space, so a bevelled box keeps its Modern size. gpui
/// gives an element one border colour, so each pixel ring is two nested elements, one for the
/// top-left edges and one for the bottom-right. `None` in a theme without bevels.
pub fn bevel(frame: Frame) -> Option<Div> {
    let b = tok().bevel?;
    // (outer top-left, outer bottom-right, inner top-left, inner bottom-right)
    let (otl, obr, itl, ibr) = match frame {
        Frame::Raised => (b.hi, b.dark, b.light, b.shadow),
        Frame::Default => (b.dark, b.dark, b.hi, b.shadow),
        Frame::Sunken => (b.shadow, b.hi, b.dark, b.light),
    };
    let edge = |d: Div, tl: bool, colour: Rgba| if tl { d.border_t_1().border_l_1() } else { d.border_b_1().border_r_1() }.border_color(colour);
    let inner = edge(div().size_full(), true, itl);
    let inner = edge(div().size_full(), false, ibr).child(inner);
    let outer = edge(div().size_full(), true, otl).child(inner);
    Some(edge(div().absolute().top_0().left_0().size_full(), false, obr).child(outer))
}

/// A kit button in the theme's frame: Retro draws its raised bevel over it (with the default
/// button's ring for the region's main action, `default`); Modern leaves it as it is.
pub fn button(b: gpui_kit::component::button::Button, default: bool) -> AnyElement {
    match bevel(if default { Frame::Default } else { Frame::Raised }) {
        Some(frame) => div().relative().flex_none().child(b).child(frame).into_any_element(),
        None => b.into_any_element(),
    }
}

/// The kit's `.xsmall()` checkbox indicator: a 0.75 rem (12 px) square, 0.125 of its size (1.5 px)
/// below the top of its row. [`checkbox`] draws its well over exactly that box.
pub const CHECKBOX_BOX: f32 = 12.0;
pub const CHECKBOX_TOP: f32 = 1.5;

/// The Retro tick, 7 x 7 px: the top row of each 3 px column, left to right.
pub const TICK_COLUMNS: [f32; 7] = [2., 3., 4., 3., 2., 1., 0.];
/// Where the tick starts inside the well (inside its 2 px bevel, with 1 px clear on the right and
/// at the bottom of the 8 px inside).
pub const TICK_AT: (f32, f32) = (2., 2.);

/// A kit checkbox (`.xsmall()`) in the theme's frame: Retro draws a white well in the sunken
/// bevel over the kit's indicator, with a solid black tick when `checked` (Win98's, seven
/// columns 3 px tall); Modern leaves it as it is. The well has no listeners, so a click on the box
/// or the label still reaches the checkbox.
pub fn checkbox(cb: gpui_kit::component::checkbox::Checkbox, checked: bool) -> AnyElement {
    let Some(frame) = bevel(Frame::Sunken) else { return cb.into_any_element() };
    let c = tok().c;
    let ink = c.text;
    let tick = TICK_COLUMNS.iter().enumerate().map(move |(i, &top)| {
        div().absolute().left(px(TICK_AT.0 + i as f32)).top(px(TICK_AT.1 + top)).w(px(1.)).h(px(3.)).bg(ink)
    });
    let well = div()
        .absolute()
        .left_0()
        .top(px(CHECKBOX_TOP))
        .size(px(CHECKBOX_BOX))
        .bg(c.list)
        .child(frame)
        .when(checked, |d| d.children(tick));
    div().relative().flex_none().child(cb).child(well).into_any_element()
}

/// A region's main action (Run, Start, Use Engine, the routine's Run, Open ROM in the empty
/// state): filled in the accent while enabled. Disabled, it is drawn as every disabled button is
/// (border and a muted label), because the accent at the kit's disabled alpha all but vanishes
/// on the window background; in Retro it then loses the default button's ring too.
pub fn main_action(b: gpui_kit::component::button::Button, enabled: bool) -> AnyElement {
    use gpui_kit::component::Disableable as _;
    use gpui_kit::component::button::ButtonVariants as _;
    button(if enabled { b.primary() } else { b.disabled(true) }, enabled)
}

/// `el` with a sunken bevel over it (a field, a list, a readout) in a theme with bevels.
pub fn sunken<E: ParentElement>(el: E) -> E {
    sunken_if(el, true)
}

fn sunken_if<E: ParentElement>(mut el: E, on: bool) -> E {
    if on {
        el.extend(bevel(Frame::Sunken).map(|f| f.into_any_element()));
    }
    el
}

/// Layout probe for the screenshot harness (`shots.rs`): while it is on, every probed box records
/// its window bounds, which the harness reads and clears per shot to compare the two themes'
/// layouts. Off (always, outside the harness) nothing is added.
pub fn probe<E: ParentElement>(mut el: E, name: &'static str) -> E {
    if PROBE.load(Ordering::Relaxed) {
        el.extend([canvas(move |b, _, _| record_bounds(name, b), |_, _, _, _| {}).absolute().top_0().left_0().size_full().into_any_element()]);
    }
    el
}

static PROBE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static BOUNDS: std::cell::RefCell<std::collections::BTreeMap<&'static str, [i32; 4]>> = Default::default();
}

fn record_bounds(name: &'static str, b: Bounds<Pixels>) {
    let r = |v: Pixels| f32::from(v).round() as i32;
    BOUNDS.with(|m| m.borrow_mut().insert(name, [r(b.origin.x), r(b.origin.y), r(b.size.width), r(b.size.height)]));
}

/// Turns the layout probe on (the harness, before its first window).
#[cfg(all(test, feature = "shots"))]
pub(crate) fn probe_on() {
    PROBE.store(true, Ordering::Relaxed);
}

/// The bounds recorded since the last call (`name x y w h` per probed box), and clears them, so
/// one drawn frame gives the panels of exactly that frame.
#[cfg(all(test, feature = "shots"))]
pub(crate) fn take_bounds() -> std::collections::BTreeMap<&'static str, [i32; 4]> {
    BOUNDS.with(|m| std::mem::take(&mut *m.borrow_mut()))
}

/// A small upper-case section header; in a theme with section bars, ON_ACCENT text on the bar's
/// gradient. The bar keeps the heading's outer size (its padding becomes margin).
pub fn section(title: &str) -> Div {
    let t = tok();
    let d = h_flex().w_full().text_size(px(t.t_note)).font_weight(FontWeight::SEMIBOLD);
    match t.section_bar {
        Some((from, to)) => d
            .mt_2()
            .mb_1()
            .px_1()
            .bg(linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)))
            .text_color(t.c.on_accent),
        None => d.pt_2().pb_1().text_color(muted()),
    }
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

/// The dot of a lamp: on, a disc of the role's fill; off, a faint ring with no fill (on and off
/// differ in shape as well as colour). With bevels the lit disc keeps a dark rim (flat-shaded).
/// `driven`: a source drives the bit, and the ring is INFO whether lit or not. Every round mark
/// in the panels is this dot, at [`DOT`] (the MIL at [`MIL_DOT`]).
pub fn lamp_dot(on: bool, size: f32, role: Role, driven: bool) -> Div {
    let t = tok();
    let c = t.c;
    let fill = c.fill(role);
    let rim = if driven { c.info } else if on { lit_rim(t, fill) } else { c.faint };
    div().size(px(size)).flex_none().rounded_full().border_1().border_color(rim).when(on, |d| d.bg(fill))
}

/// Text of colour `color` on a list row: on a selected row every text, a status badge or the
/// muted text of a busy list included, takes the selected row's text colour, which is the one
/// that reads on the selection.
pub fn row_text(t: &Tokens, color: Rgba, selected: bool) -> Rgba {
    if selected { t.c.on_selected } else { color }
}

/// `a` mixed into `b` at `k` (0-1), opaque.
pub fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    Rgba { r: a.r * k + b.r * (1.0 - k), g: a.g * k + b.g * (1.0 - k), b: a.b * k + b.b * (1.0 - k), a: 1.0 }
}

/// The banner's background for a message in `role_text` (ERROR, WARN or INFO): a light tint of
/// the role over the list colour, opaque.
pub fn banner_fill(t: &Tokens, role_text: Rgba) -> Rgba {
    mix(role_text, t.c.list, 0.08)
}

/// The rim of a lit lamp filled with `fill`: the fill itself, or with bevels the dark bevel edge,
/// so the lit shape meets the non-text floor on the grey face where a flat VGA fill does not.
pub fn lit_rim(t: &Tokens, fill: Rgba) -> Rgba {
    t.bevel.map_or(fill, |b| b.dark)
}

/// The dot of an indicator in panels, px.
pub const DOT: f32 = 8.0;
/// The MIL's dot, px (one size up: it is the one lamp a driver looks for).
pub const MIL_DOT: f32 = 10.0;

/// The mark of a control a source drives (beside a meter or a driven value): a lit INFO dot.
fn driven_mark() -> Div {
    lamp_dot(true, DOT, Role::Info, false)
}

/// A tooltip builder for a fixed text, at the control label size ([`Tokens::t_ui`]; the kit's
/// own tooltips are a step larger).
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).text_size(px(tok().t_ui)).build(window, cx)
}

/// A [`tip`] that also shows the key binding of `action` (from the keymap, never typed).
pub fn tip_action(text: impl Into<SharedString>, action: Box<dyn Action>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).action(action.as_ref(), Some("EecUi")).text_size(px(tok().t_ui)).build(window, cx)
}

/// `el` (a kit button or switch, which would build its tooltip a step larger) in a box of its
/// own size that carries the tooltip `tip`.
pub fn tipped(id: impl Into<ElementId>, el: impl IntoElement, tip: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Stateful<Div> {
    div().id(id).flex_none().child(el).tooltip(tip)
}

/// `el` in a box of its own size whose tooltip is the definition `about`, then `state` (a gate)
/// when there is one ([`tipped`]).
pub fn tipped_about(id: impl Into<ElementId>, el: AnyElement, about: &str, state: Option<&str>) -> AnyElement {
    tipped(id, el, tip(crate::glossary::join(about, state.unwrap_or("")))).into_any_element()
}

/// A tooltip builder for the definition of the glossary entry `key`.
pub fn gloss(key: &str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    tip(crate::glossary::text(key))
}

/// A [`section`] header with the tooltip `about`.
pub fn section_tip(title: &str, id: impl Into<ElementId>, about: impl Into<SharedString>) -> Stateful<Div> {
    section(title).id(id).tooltip(tip(about))
}

/// A [`kv`] line with the tooltip `about`.
pub fn kv_tip(id: impl Into<ElementId>, label: impl Into<SharedString>, value: impl Into<SharedString>, about: impl Into<SharedString>) -> Stateful<Div> {
    kv(label, value).id(id).tooltip(tip(about))
}

/// An indicator, dot form (panels): the dot and a MUTED caption. Off is a FAINT ring, on a disc
/// of `role`.
pub fn indicator(label: impl Into<SharedString>, on: bool, role: Role) -> Div {
    indicator_sized(label, on, role, DOT)
}

/// An [`indicator`] with no source to show (a capability the profile lacks): drawn disabled, so
/// it claims no state. The caller adds the profile's tooltip.
pub fn indicator_disabled(label: impl Into<SharedString>) -> Div {
    indicator(label, false, Role::Ok).opacity(DISABLED_ALPHA)
}

/// The opacity of a control drawn disabled.
pub const DISABLED_ALPHA: f32 = 0.5;

/// An [`indicator`] with a dot of `size` px ([`MIL_DOT`] for the MIL).
pub fn indicator_sized(label: impl Into<SharedString>, on: bool, role: Role, size: f32) -> Div {
    h_flex().gap_1().text_size(px(tok().t_note)).child(lamp_dot(on, size, role, false)).child(div().text_color(muted()).child(label.into()))
}

/// An indicator, pill form (dashboard): off a FAINT ring with MUTED text, on filled in `role`
/// with ON_STATUS text. With bevels, off is sunken and on raised.
pub fn indicator_pill(label: &'static str, on: bool, role: Role) -> Div {
    let t = tok();
    let c = t.c;
    let fill = c.fill(role);
    div()
        .relative()
        .px_2()
        .py_1()
        .rounded(px(t.r))
        .border_1()
        .text_size(px(t.t_note))
        .font_weight(FontWeight::SEMIBOLD)
        .map(|d| if on { d.bg(fill).border_color(fill).text_color(c.on_status) } else { d.border_color(c.faint).text_color(c.muted) })
        .child(label)
        .children(bevel(if on { Frame::Raised } else { Frame::Sunken }))
}

/// "label  value" in one line with a monospace value.
pub fn kv(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    h_flex()
        .gap_2()
        .child(div().text_color(muted()).child(label.into()))
        .child(div().font_family(mono()).child(value.into()))
}

/// A column's header bar: 28 px, SURFACE, a BORDER rule under it, the title in 12 px semibold
/// with the tooltip `about` (the tools after it keep their own). Tools go after it
/// (`.child(..)`); a `div().flex_1()` pushes them right.
pub fn header_bar_tip(title: impl Into<SharedString>, id: impl Into<ElementId>, about: impl Into<SharedString>) -> Div {
    let t = tok();
    header_row().child(div().id(id).flex_none().text_size(px(t.t_ui)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(title.into()).tooltip(tip(about)))
}

/// A [`header_bar_tip`] with no title: the column's tools (the right column's segments) fill it.
pub fn header_row() -> Div {
    let t = tok();
    h_flex()
        .h(px(28.))
        .flex_none()
        .w_full()
        .gap_2()
        .px(px(t.pad_pane))
        .relative()
        .bg(t.c.surface)
        .border_b_1()
        .border_color(t.c.border)
        .children(bevel(Frame::Raised))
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
pub fn slider_row(label: impl Into<SharedString>, control: AnyElement, value: impl Into<SharedString>, dim: bool, about: impl Into<SharedString>, value_about: impl Into<SharedString>) -> Div {
    let t = tok();
    let label: SharedString = label.into();
    let value_about: SharedString = value_about.into();
    let value_id = ElementId::Name(format!("value-{label}").into());
    h_flex()
        .h(px(t.row_ctrl))
        .w_full()
        .gap_2()
        .child(div().id(ElementId::Name(format!("label-{label}").into())).w(px(SLIDER_LABEL_W)).flex_none().text_color(t.c.muted).whitespace_nowrap().child(label).tooltip(tip(about)))
        .child(div().flex_1().min_w_0().when(dim, |d| d.opacity(0.35)).child(control))
        .child(
            div()
                .id(value_id)
                .w(px(SLIDER_VALUE_W))
                .flex_none()
                .text_right()
                .font_family(t.mono)
                .whitespace_nowrap()
                .text_color(if dim { t.c.muted } else { t.c.text })
                .child(value.into())
                .tooltip(tip(value_about)),
        )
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

    /// With the tooltip `about` (its definition).
    pub fn about(self, about: impl Into<SharedString>) -> Segment {
        let about: SharedString = about.into();
        Segment { tooltip: (!about.is_empty()).then_some(about), ..self }
    }

    /// Disabled when `gate` is an error, its reason on a line after the definition.
    pub fn gated(self, gate: Result<(), &'static str>) -> Segment {
        match gate {
            Ok(()) => self,
            Err(why) => {
                let text = crate::glossary::join(self.tooltip.as_deref().unwrap_or(""), why);
                Segment { disabled: true, tooltip: Some(text.into()), ..self }
            }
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
    let id: SharedString = id.into();
    let on_select = std::rc::Rc::new(on_select);
    let n = items.len();
    segment_group(id.clone()).children(items.into_iter().enumerate().map(move |(i, s)| {
        let sel = selected == Some(i);
        let live = enabled && !s.disabled;
        let f = on_select.clone();
        segment_cell(&id, i, n, s.label, sel, live, seg_w)
            .when_some(s.tooltip, |d, text| d.tooltip(tip(text)))
            .when(live && !sel, |d| d.on_click(move |_, window, cx| f(&i, window, cx)))
    }))
}

/// The frame of a [`segmented`] control, for its cells ([`segment_cell`]).
pub fn segment_group(id: SharedString) -> Stateful<Div> {
    let t = tok();
    h_flex()
        .id(ElementId::Name(id))
        .flex_none()
        .h(px(20.))
        .rounded(px(t.r))
        .border_1()
        .border_color(t.c.border)
        .overflow_hidden()
        .text_size(px(t.t_ui))
}

/// Cell `i` of `n` in a [`segment_group`], `seg_w` px wide (the last one takes what is left):
/// `sel` filled in the accent, `live` (enabled) with its hover and press states. No tooltip and
/// no handler: the caller adds them.
pub fn segment_cell(group: &SharedString, i: usize, n: usize, label: SharedString, sel: bool, live: bool, seg_w: f32) -> Stateful<Div> {
    let c = tok().c;
    div()
        .id(ElementId::NamedInteger(group.clone(), i as u64))
        .w(px(seg_w))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .relative()
        .when(i > 0, |d| d.border_l_1().border_color(c.border))
        .when(i + 1 == n, |d| d.flex_1())
        .map(|d| match (sel, live) {
            (true, true) => d.bg(c.accent).text_color(c.on_accent),
            (true, false) => d.bg(Hsla::from(c.accent).opacity(0.35)).text_color(c.on_accent),
            (false, true) => d.text_color(c.text).cursor_pointer().hover(|h| h.bg(c.hover)).active(|a| a.bg(c.selected)),
            (false, false) => d.text_color(c.faint),
        })
        .child(label)
        .children(bevel(if sel { Frame::Sunken } else { Frame::Raised }))
}

/// A read-only box in a segmented control's footprint (`width`), standing in for a choice a
/// source drives: an INFO dot and the value, with the source in the tooltip.
pub fn driven_value(id: impl Into<ElementId>, text: impl Into<SharedString>, width: f32, by: Driver, about: &str) -> Stateful<Div> {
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
        .relative()
        .bg(t.c.list)
        .child(driven_mark())
        .child(div().font_family(t.mono).whitespace_nowrap().child(text.into()))
        .children(bevel(Frame::Sunken))
        .tooltip(tip(crate::glossary::join(about, by.tooltip())))
}

/// The go-to address field (disassembly and memory): mono, 130 px, its definition in the tooltip;
/// an invalid address gives it an ERROR border and `Invalid address` under the definition until
/// the next edit.
pub fn goto_input(id: &'static str, state: &Entity<InputState>, invalid: bool, enabled: bool) -> Stateful<Div> {
    let t = tok();
    div()
        .id(id)
        .w(px(130.))
        .flex_none()
        .relative()
        // Invalid, the ERROR border stays on while the field keeps focus (no focus ring over it).
        .child(Input::new(state).xsmall().font_family(t.mono).disabled(!enabled).when(invalid, |i| i.focus_bordered(false).border_color(t.c.error)))
        .when(!invalid, |d| d.children(bevel(Frame::Sunken)))
        .tooltip(tip(crate::glossary::join(crate::glossary::text("disasm.Go to"), if invalid { "Invalid address" } else { "" })))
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
            .relative()
            .bg(t.c.raised)
            .text_size(px(t.t_note))
            .text_color(t.c.muted)
            .whitespace_nowrap()
            .when(right, |d| d.text_right())
            .child(text.into())
            .children(super::bevel(super::Frame::Raised))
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
pub fn meter(id: impl Into<ElementId>, frac: f32, by: Driver, about: &str) -> Stateful<Div> {
    let c = tok().c;
    let frac = frac.clamp(0.0, 1.0);
    h_flex()
        .id(id)
        .w_full()
        .h(px(16.))
        .gap_1()
        .child(driven_mark())
        .child(match tok().bevel {
            // A sunken white track with the bar in the gauge colour.
            Some(_) => sunken(div().relative().flex_1().h(px(10.)).p(px(2.)).bg(c.list).child(div().h_full().bg(c.meter_fill).w(relative(frac)))),
            None => div().flex_1().h(px(4.)).rounded(px(2.)).bg(c.border).child(div().h_full().rounded(px(2.)).bg(c.meter_fill).w(relative(frac))),
        })
        .tooltip(tip(crate::glossary::join(about, by.tooltip())))
}

/// A lamp standing in for a switch whose state a source drives: an INFO ring, filled OK when on,
/// the label, and the tooltip naming the source.
pub fn driven_lamp(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, by: Driver, about: &str) -> Stateful<Div> {
    h_flex()
        .id(id)
        .gap_1()
        .text_size(px(tok().t_note))
        .child(lamp_dot(on, DOT, Role::Ok, true))
        .child(div().text_color(muted()).child(label.into()))
        .tooltip(tip(crate::glossary::join(about, by.tooltip())))
}

/// Width of the switch (or lamp) column of a pin row.
pub const PIN_CONTROL_W: f32 = 32.0;
/// Width of the name column of a pin row.
pub const PIN_NAME_W: f32 = 42.0;
/// The gap between the columns of a pin row (`gap_1`).
const PIN_GAP: f32 = 4.0;
/// Glyph advance of the mono fonts as a fraction of the size (Menlo 0.602, Courier New 0.600),
/// rounded up, for sizing fixed slots.
pub const MONO_ADVANCE: f32 = 0.61;
/// The frequency slot of a pin row, in mono glyphs: "NNNN.N Hz".
pub const HZ_CHARS: usize = 9;
/// The duty slot of a pin row, in mono glyphs: "NNN %".
pub const DUTY_CHARS: usize = 5;
/// The width the kit's overlay scrollbar takes at the right edge of a scrolling pane (thumb
/// inset and width while dragged); content keeps clear of it.
pub const SCROLL_GUTTER: f32 = 12.0;

/// Width of `chars` mono glyphs at `size` px.
pub fn mono_w(chars: usize, size: f32) -> f32 {
    (chars as f32 * size * MONO_ADVANCE).ceil()
}

/// Width of one pin row at the note size `t_note`: control, name, frequency and duty slots. The
/// switch a user owns and the activity a source drives take the same row.
pub fn pin_row_w(t_note: f32) -> f32 {
    PIN_CONTROL_W + PIN_NAME_W + mono_w(HZ_CHARS, t_note) + mono_w(DUTY_CHARS, t_note) + 3.0 * PIN_GAP
}

/// The pin row's frame, [`pin_row_w`] wide and `h` high, columns `PIN_GAP` apart.
fn pin_frame(h: f32) -> Div {
    let t = tok();
    h_flex().w(px(pin_row_w(t.t_note))).flex_none().h(px(h)).gap(px(PIN_GAP)).text_size(px(t.t_note))
}

/// The pin row's control column and name.
fn pin_head(control: impl IntoElement, name: impl Into<SharedString>) -> [Div; 2] {
    [
        div().w(px(PIN_CONTROL_W)).flex_none().flex().items_center().child(control),
        div().w(px(PIN_NAME_W)).flex_none().whitespace_nowrap().overflow_hidden().child(name.into()),
    ]
}

/// The pin row's frequency and duty slots.
fn pin_slots(hz: String, duty: String) -> [Div; 2] {
    let t = tok();
    let slot = |chars: usize, text: String| div().w(px(mono_w(chars, t.t_note))).flex_none().text_right().font_family(t.mono).text_color(t.c.muted).whitespace_nowrap().child(text);
    [slot(HZ_CHARS, hz), slot(DUTY_CHARS, duty)]
}

/// A pin the user owns (its switch, or a level lamp): the pin row with empty slots, the tooltip
/// `about` (the pin's definition, then any state line).
pub fn pin(id: impl Into<ElementId>, control: AnyElement, name: impl Into<SharedString>, h: f32, about: impl Into<SharedString>) -> Stateful<Div> {
    pin_frame(h).children(pin_head(control, name)).children(pin_slots(String::new(), String::new())).id(id).tooltip(tip(about))
}

/// A pin that switches faster than the display: lit while edges arrive, its frequency and duty
/// in fixed slots (from the pin's edge ring), never a level sampled per frame. The lamp and name
/// take the pin's definition `about` and, for a pin a source drives (the INFO ring), the source;
/// the slots take what they show.
pub fn pulse(id: impl Into<ElementId>, name: impl Into<SharedString>, a: Activity, by: Option<Driver>, h: f32, about: &str) -> Stateful<Div> {
    let what = crate::glossary::join(about, by.map_or("", |b| b.tooltip()));
    let part = || h_flex().flex_none().h_full().gap(px(PIN_GAP));
    pin_frame(h)
        .id(id)
        .child(part().id("pin").children(pin_head(lamp_dot(a.lit, DOT, Role::Ok, by.is_some()), name)).tooltip(tip(what)))
        .child(part().id("pin-rate").children(pin_slots(a.hz_text(), a.duty_text())).tooltip(gloss("inputs.pulse")))
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that glob brings in gpui's `test` attribute, which shadows the built-in one.
    use super::{RETRO, THEMES as ALL, Tokens, hex, hexa};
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

    /// A value that rounds to zero never shows a minus sign; others keep theirs.
    #[test]
    fn fixed_has_no_negative_zero() {
        use super::fixed;
        assert_eq!(fixed(-0.3, 0), "0");
        assert_eq!(fixed(-0.0, 1), "0.0");
        assert_eq!(fixed(-0.04, 1), "0.0");
        assert_eq!(fixed(-0.6, 0), "-1");
        assert_eq!(fixed(-12.3, 1), "-12.3");
        assert_eq!(fixed(3.0, 0), "3");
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

    /// `top` (with its alpha) over the opaque `under`.
    fn over(top: Rgba, under: Rgba) -> Rgba {
        let a = top.a;
        Rgba { r: top.r * a + under.r * (1.0 - a), g: top.g * a + under.g * (1.0 - a), b: top.b * a + under.b * (1.0 - a), a: 1.0 }
    }

    /// Every text role reads at 4.5:1 on every surface it sits on, non-text marks (faint ticks and
    /// rings, the accent fill) at 3:1, and text on the accent, on a selected row or on a lit lamp
    /// at 4.5:1, in every theme.
    #[test]
    fn every_theme_meets_the_contrast_floors() {
        for t in ALL {
            let c = t.c;
            let surfaces = [("bg", c.bg), ("list", c.list), ("surface", c.surface), ("raised", c.raised), ("popover", c.popover), ("gauge_face", c.gauge_face)];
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
            // `disabled` is also the kit's placeholder colour ("Go to"), which is text a user reads
            // on a field (`list`). Disabled labels on the face are exempt from the floor.
            let r = contrast(c.disabled, c.list);
            assert!(r >= 4.5, "disabled (placeholder) on list: {r:.2}");
            let r = contrast(c.on_accent, c.accent);
            assert!(r >= 4.5, "on_accent on accent: {r:.2}");
            let r = contrast(c.on_selected, over(c.selected, c.list));
            assert!(r >= 4.5, "on_selected on selected: {r:.2}");
            // The PC row, running and paused, and a selected row, in the colours the disassembly
            // draws them with, over the list.
            for (running, pc, sel) in [(true, true, false), (false, true, false), (false, false, true)] {
                let (fill, text) = crate::panels::disasm::pc_row_fill_in(t, running, pc, sel);
                let (fill, text): (Rgba, Rgba) = (fill.expect("a fill").into(), text.expect("a text colour").into());
                let r = contrast(text, over(fill, c.list));
                assert!(r >= 4.5, "text on the disassembly row (running {running}, pc {pc}): {r:.2}");
            }
            // On a selected list row every text (a status badge, a busy list's muted name) reads.
            for (tn, x) in [("text", c.text), ("muted", c.muted), ("ok", c.ok), ("error", c.error)] {
                let r = contrast(super::row_text(t, x, true), over(c.selected, c.list));
                assert!(r >= 4.5, "{tn} on a selected row: {r:.2}");
            }
            // A lit lamp's rim against everything a lamp sits on (the non-text floor of §2.1).
            for role in [super::Role::Ok, super::Role::Warn, super::Role::Error, super::Role::Info] {
                for (sn, s) in [("bg", c.bg), ("surface", c.surface), ("list", c.list), ("raised", c.raised)] {
                    let r = contrast(super::lit_rim(t, c.fill(role)), s);
                    assert!(r >= 3.7, "{role:?} lamp rim on {sn}: {r:.2}");
                }
            }
            // The banner is opaque, and its message reads on it.
            for (tn, x) in [("error", c.error), ("warn", c.warn), ("info", c.info)] {
                let f = super::banner_fill(t, x);
                assert_eq!(f.a, 1.0, "the banner is opaque");
                let r = contrast(x, f);
                assert!(r >= 4.5, "{tn} banner text: {r:.2}");
            }
            // Lamps are filled with the fill roles (the text roles where a theme has no separate
            // fill).
            for (sn, s) in [("ok_fill", c.ok_fill), ("warn_fill", c.warn_fill), ("error_fill", c.error_fill), ("info_fill", c.info_fill)] {
                let r = contrast(c.on_status, s);
                assert!(r >= 4.5, "on_status on {sn}: {r:.2}");
            }
            // In a dark theme `live` is bright enough to carry lamp text too. A light theme's
            // `live` is a dark text colour (changed bytes on the grey face) and is never a fill.
            if t.bevel.is_none() {
                let r = contrast(c.on_status, c.live);
                assert!(r >= 4.5, "on_status on live: {r:.2}");
            }
        }
    }

    /// Retro takes its frame and selection colours from the reference palette
    /// (`docs/plans/evidence/ui-retro/notes.md`), keeps every size of Modern (the layout is the
    /// same in both themes) and has square corners.
    #[test]
    fn retro_follows_the_reference_and_keeps_the_layout() {
        let (m, r) = (&super::MODERN, &RETRO);
        let b = r.bevel.expect("retro draws bevels");
        let eq = |a: Rgba, v: u32| a == hex(v);
        assert!(eq(r.c.bg, 0xC0C0C0) && eq(r.c.list, 0xFFFFFF) && eq(r.c.selected, 0x000080) && eq(r.c.on_selected, 0xFFFFFF));
        assert!(eq(b.hi, 0xFFFFFF) && eq(b.light, 0xDFDFDF) && eq(b.shadow, 0x808080) && eq(b.dark, 0x000000));
        assert!(eq(r.c.popover, 0xFFFFE1) && eq(r.c.series_1, 0x0000FF) && eq(r.c.meter_fill, 0x000080));
        assert!(eq(r.c.warn_fill, 0xFFFF00) && eq(r.c.error_fill, 0xFF0000));
        assert_eq!((r.r, r.r_sm), (0.0, 0.0));
        assert!(m.bevel.is_none() && m.section_bar.is_none() && m.bands.is_none());
        let sizes = |t: &Tokens| {
            [t.t_micro, t.t_note, t.t_ui, t.t_title, t.t_display_s, t.t_display_m, t.t_display_l, t.t_display_xl, t.row_dense, t.row, t.row_ctrl, t.cell, t.header_py, t.chip_px, t.chip_py, t.pad_pane, t.pad_pane_ins]
        };
        assert_eq!(sizes(m), sizes(r));
        assert_eq!(r.sans[0], "Tahoma");
        assert!(m.sans.iter().chain(r.sans).all(|f| !f.is_empty()));
    }

    /// Cell text stays readable on every colour of the heat ramp (floor [`HEAT_FLOOR`]).
    #[test]
    fn heat_ramp_keeps_the_text_floor() {
        for t in ALL {
            let floor = (0..=200).map(|i| contrast(t.c.text, Tokens::heat(t, i as f64 / 200.0).into())).fold(f64::MAX, f64::min);
            assert!(floor >= HEAT_FLOOR, "heat floor {floor:.2} ({})", t.mono);
            // The ramp runs from blue to red: low and high differ in hue.
            let (lo, hi): (Rgba, Rgba) = (t.heat(0.0).into(), t.heat(1.0).into());
            assert!(lo.b > lo.r && hi.r > hi.b, "{lo:?} {hi:?}");
        }
    }

    /// Colours come from the tokens only: no colour literal outside this file (gpui's
    /// constructors, this file's `hex`/`hexa`, or an `Rgba` struct literal).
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
                if ["rgb(0x", "rgba(0x", "hsla(", "hex(0x", "hexa(0x", "Rgba {"].iter().any(|n| line.contains(n)) {
                    hits.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
                }
            }
        }
        assert!(hits.is_empty(), "colour literals outside theme.rs:\n{}", hits.join("\n"));
    }

    /// The source files of ui/src as (file name, code before the test module).
    fn sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut out = Vec::new();
        for sub in [dir.clone(), dir.join("panels")] {
            for e in std::fs::read_dir(&sub).expect("ui/src is readable").flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).expect("source is readable");
                    // The code only: the test modules quote what they look for.
                    let code = text.split("#[cfg(test)]\nmod tests").next().unwrap_or("").to_string();
                    out.push((p.file_name().unwrap().to_string_lossy().into_owned(), code));
                }
            }
        }
        assert!(out.len() > 10);
        out
    }

    /// One lamp style: every round mark in the panels is `lamp_dot` (the gauges draw their own
    /// hub, the disassembly its breakpoint mark), and a panel's lamps are DOT or MIL_DOT, never a
    /// literal size.
    #[test]
    fn every_round_mark_is_the_lamp_dot() {
        let mut hits = Vec::new();
        for (name, text) in sources() {
            let allowed = match name.as_str() {
                "gauge.rs" => usize::MAX,
                "theme.rs" => 1,  // in lamp_dot
                "disasm.rs" => 1, // the breakpoint mark (spec §2.4), not a lamp
                _ => 0,
            };
            let n = text.matches("rounded_full()").count();
            if n > allowed {
                hits.push(format!("{name}: {n}"));
            }
            // The size argument of every call: a token (or `size`, passed through by
            // `indicator_sized`).
            for (at, _) in text.match_indices("lamp_dot(") {
                let before = text[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') || text[..at].ends_with("fn ") {
                    continue;
                }
                let args = &text[at + "lamp_dot(".len()..];
                let size = args.split(',').nth(1).unwrap_or("").trim();
                if !["DOT", "MIL_DOT", "theme::DOT", "theme::MIL_DOT", "size"].contains(&size) {
                    hits.push(format!("{name}: lamp_dot size {size:?}"));
                }
            }
        }
        assert!(hits.is_empty(), "round marks outside lamp_dot, or a literal dot size: {hits:?}");
    }

    /// A region's main action goes through `main_action`, which drops the accent fill when it is
    /// disabled: no `.primary()` anywhere else.
    #[test]
    fn primary_buttons_go_through_main_action() {
        for (name, text) in sources() {
            let n = text.lines().filter(|l| l.contains(".primary()") && !l.trim_start().starts_with("//")).count();
            assert_eq!(n, usize::from(name == "theme.rs"), "{name}");
        }
    }
}
