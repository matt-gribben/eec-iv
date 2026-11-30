//! The start-phase strip: where the strategy is between key-on and closed loop, drawn from a
//! [`PhaseReadout`] and the phase history since the ECU last powered up.
//!
//! - Six chips, `Power-up  Prime  Crank  After-start  Warm-up  Closed loop`, `gap_2` apart: the
//!   current phase in ACCENT; each phase passed since power-up MUTED, with the time spent in it in
//!   mono; a phase off that line (Key-on, Clear flood, Underspeed, Stalling, Open loop, a
//!   self-test) takes the nearest chip's place, its text in WARN.
//! - A region chip (`Idle`, `Part`, `WOT`) once the engine runs.
//! - A detail line, data only: the prime or after-start time left, the warm-up checklist, the
//!   open-loop reason and its values, the idle speed control mode. A checklist item the strategy
//!   has no flag for (EGO on a strategy with no EGO switch count) is drawn disabled.
//! - Badges: FMEM, KAM error, Warm-up cycle, Starter overrun; before them the PATS lamp (EEC-V
//!   V4d), lit while the strategy's own immobilised flag is set, disabled without a PATS profile.
//! - Without a phase profile the phase is estimated: the chips are MUTED and `Estimated` shows.
//!
//! [`model`] is pure (and unit-tested); the views draw a [`StripModel`]. Every chip, span and
//! badge has its definition in its tooltip.

use crate::glossary;
use crate::machine::Machine;
use crate::theme::{self, Tokens};
use eec_emu::phase::{OpenLoopReason, PhaseReadout, PhaseSource, Region, StartPhase};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The chips, left to right: the phases a start passes through.
pub const MAIN: [StartPhase; 6] = [StartPhase::PowerUp, StartPhase::Prime, StartPhase::Crank, StartPhase::AfterStart, StartPhase::WarmUp, StartPhase::ClosedLoop];

/// Every phase and the label it shows (its definition is `phase.LABEL`).
pub const PHASES: [(StartPhase, &str); 15] = [
    (StartPhase::Unpowered, "Unpowered"),
    (StartPhase::PowerUp, "Power-up"),
    (StartPhase::Prime, "Prime"),
    (StartPhase::KeyOn, "Key-on"),
    (StartPhase::Crank, "Crank"),
    (StartPhase::ClearFlood, "Clear flood"),
    (StartPhase::Underspeed, "Underspeed"),
    (StartPhase::Stalling, "Stalling"),
    (StartPhase::AfterStart, "After-start"),
    (StartPhase::WarmUp, "Warm-up"),
    (StartPhase::OpenLoop, "Open loop"),
    (StartPhase::ClosedLoop, "Closed loop"),
    (StartPhase::SelfTestKoeo, "KOEO"),
    (StartPhase::SelfTestKoer, "KOER"),
    (StartPhase::Running, "Running"),
];

/// The regions and their labels (`region.LABEL`).
pub const REGIONS: [(Region, &str); 3] = [(Region::ClosedThrottle, "Idle"), (Region::Part, "Part"), (Region::Wot, "WOT")];

/// The open-loop reasons and their labels (`reason.LABEL`).
pub const REASONS: [(OpenLoopReason, &str); 11] = [
    (OpenLoopReason::LowLoad, "Low load"),
    (OpenLoopReason::Throttle, "Throttle"),
    (OpenLoopReason::WarmUp, "Warm-up"),
    (OpenLoopReason::Pips, "PIPs"),
    (OpenLoopReason::Air, "Air"),
    (OpenLoopReason::Limiter, "Limiter"),
    (OpenLoopReason::Lugging, "Lugging"),
    (OpenLoopReason::ClosedThrottle, "Closed throttle"),
    (OpenLoopReason::Economy, "Economy"),
    (OpenLoopReason::HighLoad, "High load"),
    (OpenLoopReason::Other, "Other"),
];

/// The badges, as (label, glossary key), in the order they show.
pub const BADGES: [(&str, &str); 4] = [("FMEM", "badge.FMEM"), ("KAM error", "badge.KAM"), ("Warm-up cycle", "badge.Warm-up cycle"), ("Starter overrun", "badge.Starter overrun")];

/// The idle speed control modes the strategy sets (`isc.N`).
pub const ISC_MODES: [i8; 4] = [0, -1, 1, 2];

/// The label of `p`.
pub fn label(p: StartPhase) -> &'static str {
    PHASES.iter().find(|(q, _)| *q == p).map_or("", |(_, l)| l)
}

/// The glossary key of `p`'s label.
pub fn key(p: StartPhase) -> String {
    format!("phase.{}", label(p))
}

fn region_label(r: Region) -> &'static str {
    REGIONS.iter().find(|(q, _)| *q == r).map_or("", |(_, l)| l)
}

fn reason_label(r: OpenLoopReason) -> &'static str {
    REASONS.iter().find(|(q, _)| *q == r).map_or("", |(_, l)| l)
}

/// Whether `p` is off the chips' line (it takes the nearest chip's place, in WARN).
pub fn off_line(p: StartPhase) -> bool {
    !MAIN.contains(&p) && p != StartPhase::Unpowered
}

/// The chip a phase shows in: a chip's own phase in its place; Key-on, Clear flood, Underspeed and
/// KOEO (the engine not yet running) in Crank's; Open loop, KOER and the estimate's Running in
/// Closed loop's; Stalling in the place of the last chip phase before it (`last`). Unpowered in
/// none.
fn slot(p: StartPhase, last: Option<usize>) -> Option<usize> {
    use StartPhase::*;
    match p {
        Unpowered => None,
        KeyOn | ClearFlood | Underspeed | SelfTestKoeo => Some(2),
        OpenLoop | SelfTestKoer | Running => Some(5),
        Stalling => Some(last.unwrap_or(3)),
        _ => MAIN.iter().position(|q| *q == p),
    }
}

/// How a chip is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Not reached since power-up.
    Idle,
    /// The phase now (ACCENT; MUTED when estimated).
    Current,
    /// Passed since power-up (MUTED, with its time).
    Passed,
    /// A phase off the line, now, in this chip's place (WARN; MUTED when estimated).
    OffLine,
}

/// One chip: the phase it shows, how, and the seconds spent in it when passed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub phase: StartPhase,
    pub role: Role,
    pub secs: Option<f64>,
}

/// One item of the detail line: its label (with its definition under `key`) and its value, or,
/// for an item the strategy has no flag for, the note it is drawn disabled with.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub key: String,
    pub label: &'static str,
    pub value: Option<String>,
    pub disabled: Option<&'static str>,
}

/// The PATS lamp: the strategy's immobilised flag (`[profile.pats] immobilised`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatsLamp {
    Lit,
    Dark,
    /// No PATS profile, or one with no immobilised flag (route "variant"): drawn disabled with why.
    Disabled(&'static str),
}

/// What the strip shows.
#[derive(Clone, Debug, PartialEq)]
pub struct StripModel {
    /// The phase now.
    pub phase: StartPhase,
    pub chips: [Chip; 6],
    pub region: Option<Region>,
    pub detail: Vec<Detail>,
    /// The badges lit, as indices into [`BADGES`], with a value where the badge has one.
    pub badges: Vec<(usize, Option<String>)>,
    /// No phase profile: the phase is the plant's or the power's.
    pub estimated: bool,
    pub pats: PatsLamp,
    /// The FMEM badge's note: each set bit and what the strategy means by it ([`fmem_note`]).
    pub fmem_note: Option<String>,
    /// In open loop, why: the strategy's failing closed-loop test, its values and what it means
    /// ([`open_why`]), for the phase's tooltip.
    pub open_why: Option<String>,
}

/// Why the loop is open, as the phase's tooltip says it: the first closed-loop test that fails,
/// its compared values and its definition, or that the strategy's reason is not read.
pub fn open_why(reason: Option<OpenLoopReason>, operands: Option<(f64, f64)>) -> String {
    let Some(reason) = reason else { return "Why: not read; the ledger's phase profile maps no closed-loop test for it.".into() };
    let label = reason_label(reason);
    let what = glossary::text(&format!("reason.{label}")).split_once('\n').map_or("", |(_, d)| d);
    let values = operands.map_or(String::new(), |(a, b)| format!(", {} against {}", num(a), num(b)));
    glossary::join(&format!("Why: {label}{values}."), what)
}

/// The FMEM badge's note for the byte `value`: each set bit, highest first, with the ledger's
/// name, meaning and label for it, or that the ledger does not trace it.
pub fn fmem_note(value: u8, bits: &[eec_emu::ledger::RamBit]) -> String {
    (0..8u8)
        .rev()
        .filter(|b| value >> b & 1 == 1)
        .map(|b| match bits.iter().find(|x| x.bit == b) {
            Some(x) => format!("{:02X} {}: {} ({})", 1u8 << b, x.name, x.about, x.label.as_str()),
            None => format!("{:02X}: the ledger does not trace this bit (UNKNOWN)", 1u8 << b),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Seconds as a passed chip shows them: `0.89 s`, `12.3 s`, `123 s`.
pub fn secs(s: f64) -> String {
    let s = s.max(0.0);
    if s < 10.0 {
        format!("{s:.2} s")
    } else if s < 100.0 {
        format!("{s:.1} s")
    } else {
        format!("{s:.0} s")
    }
}

/// A value compared in the closed-loop chain: whole numbers plain, others to two places.
fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 { format!("{v:.0}") } else { format!("{v:.2}") }
}

/// The strip for the reading `r`, the history since the ECU last powered up (seconds, phase;
/// oldest first), the time now and whether the starter overruns a running engine.
pub fn model(r: &PhaseReadout, history: &[(f64, StartPhase)], now_s: f64, starter_overrun: bool) -> StripModel {
    let powered = r.phase != StartPhase::Unpowered;
    // Seconds in each phase since power-up, summing repeat visits; the last entry runs to now.
    let mut spent: Vec<(StartPhase, f64)> = Vec::new();
    if powered {
        for (i, &(t, p)) in history.iter().enumerate() {
            let end = history.get(i + 1).map_or(now_s, |e| e.0);
            match spent.iter_mut().find(|(q, _)| *q == p) {
                Some(e) => e.1 += end - t,
                None => spent.push((p, end - t)),
            }
        }
    }
    // The last chip phase before now, for Stalling's place.
    let last = history.iter().rev().filter(|(_, p)| *p != r.phase).find_map(|(_, p)| MAIN.iter().position(|q| q == p));
    let here = slot(r.phase, last);
    let chips = std::array::from_fn(|i| {
        let own = MAIN[i];
        if here == Some(i) {
            let role = if off_line(r.phase) { Role::OffLine } else { Role::Current };
            return Chip { phase: r.phase, role, secs: None };
        }
        match spent.iter().find(|(q, _)| *q == own) {
            Some(&(_, s)) => Chip { phase: own, role: Role::Passed, secs: Some(s) },
            None => Chip { phase: own, role: Role::Idle, secs: None },
        }
    });
    let mut detail = Vec::new();
    let item = |key: &str, label: &'static str, value: Option<String>| Detail { key: key.to_string(), label, value, disabled: None };
    match r.phase {
        StartPhase::Prime => {
            if let Some(left) = r.prime_left_s {
                detail.push(item("detail.Prime", "Prime", Some(format!("{left:.2} s"))));
            }
        }
        StartPhase::AfterStart => {
            if let Some(left) = r.after_start_left_s {
                detail.push(item("detail.After-start", "After-start", Some(format!("{left:.0} s"))));
                if let Some(a) = r.atmr1 {
                    detail.push(item("detail.Atmr1", "Atmr1", Some(format!("{a:.0}/{:.0}", a + left))));
                }
            }
        }
        StartPhase::WarmUp => {
            detail.push(item("phase.Warm-up", "Warm-up", None));
            if let Some(g) = &r.closed_loop {
                detail.push(item("detail.Atmr1", "Atmr1", Some(format!("{:.0}/{:.0}", g.atmr1, g.atmr1_need))));
                if let Some(need) = g.atmr2_need {
                    detail.push(item("detail.Atmr2", "Atmr2", Some(format!("{:.0}/{need:.0}", g.atmr2))));
                }
                match g.ego_need {
                    Some(need) => detail.push(item("detail.EGO", "EGO", Some(format!("{}/{need}", g.ego_switches)))),
                    // No EGO switch count in this strategy's warm-up (its phase profile maps
                    // none): the item is drawn disabled, not hidden.
                    None => detail.push(Detail { disabled: Some(crate::gates::NO_FLAG), ..item("detail.EGO", "EGO", None) }),
                }
            }
            if let Some(c) = r.chkair {
                detail.push(item("detail.Chkair", "Chkair", Some(if c { "on" } else { "off" }.into())));
            }
        }
        // The reason the strategy took for open loop, only while open loop is the phase.
        StartPhase::OpenLoop => {
            if let Some(reason) = r.open_reason {
                let label = reason_label(reason);
                detail.push(item(&format!("reason.{label}"), label, r.open_operands.map(|(a, b)| format!("{}/{}", num(a), num(b)))));
            }
        }
        _ => {}
    }
    if powered && let Some(n) = r.isc_mode {
        let key = if ISC_MODES.contains(&n) { format!("isc.{n}") } else { "detail.Iscflg".to_string() };
        detail.push(Detail { key, label: "Iscflg", value: Some(n.to_string()), disabled: None });
    }
    let mut badges = Vec::new();
    if powered {
        if r.fmem != 0 {
            badges.push((0, Some(format!("{:02X}", r.fmem))));
        }
        if r.kam_error {
            badges.push((1, None));
        }
        if r.warm_up_cycle_counted {
            badges.push((2, None));
        }
    }
    if starter_overrun {
        badges.push((3, None));
    }
    let open_why = (r.phase == StartPhase::OpenLoop).then(|| open_why(r.open_reason, r.open_operands));
    StripModel { phase: r.phase, chips, region: r.region.filter(|_| powered), detail, badges, estimated: r.source != PhaseSource::Strategy, pats: PatsLamp::Disabled(crate::gates::tooltip(eec_emu::ledger::Capability::Pats)), fmem_note: None, open_why }
}

/// The PATS lamp for the machine now: lit while the module is powered and the strategy's
/// immobilised flag is set.
// Gate: CONSUMERS[pats] "ui PATS lamp".
pub fn pats_lamp(m: &Machine) -> PatsLamp {
    if let Err(why) = m.gate(crate::gates::Control::Pats) {
        return PatsLamp::Disabled(why);
    }
    let Some(flag) = m.profile().and_then(|p| p.pats.as_ref()).and_then(|p| p.immobilised.as_ref()) else { return PatsLamp::Disabled(crate::gates::NO_FLAG) };
    match m.cpu() {
        Some(cpu) if m.power().module_on() && flag.read_flag(cpu) => PatsLamp::Lit,
        _ => PatsLamp::Dark,
    }
}

/// The strip for the machine now: its phase reading, the history since the ECU last powered up
/// and the engine's starter overrun. `None` with no ROM.
// Gate: CONSUMERS[phase] "ui phase strip" (Estimated without it: the reading is the plant's or the
// power's, and the strip says so).
pub fn of(m: &Machine) -> Option<StripModel> {
    let r = m.phase()?;
    let now = m.cpu()?.states as f64 / m.states_per_second() as f64;
    let overrun = m.engine().is_some_and(|e| e.state.starter_overrun);
    let base = model(&r, &m.phase_since_power_on(), now, overrun);
    let fmem_note = base.badges.iter().any(|(i, _)| *i == 0).then(|| fmem_note(r.fmem, &m.fmem_bits()));
    Some(StripModel { pats: pats_lamp(m), fmem_note, ..base })
}

// ----------------------------------------------------------------------------------- widths

/// Advance of a UI-face character, as a fraction of the font size (a little over either
/// theme's face, as the status bar's labels take it).
const UI_ADVANCE: f32 = 0.55;
/// Characters of a passed chip's time (`12.3 s`).
const SECS_CHARS: usize = 6;
/// Space between a chip's label and its time, px.
const CHIP_GAP: f32 = 4.0;
/// A chip's padding and border, both sides together, px.
const CHIP_FRAME: f32 = 10.0;
/// Space between chips (`gap_2`), px.
pub const CHIPS_GAP: f32 = 8.0;

fn ui_w(text: &str, size: f32) -> f32 {
    (text.chars().count() as f32 * size * UI_ADVANCE).ceil()
}

/// The fixed width of chip `i` at the note size `size`: its own label and a time, or the
/// longest label that can take its place.
pub fn chip_w(i: usize, size: f32) -> f32 {
    let own = ui_w(label(MAIN[i]), size) + CHIP_GAP + theme::mono_w(SECS_CHARS, size);
    let guests = PHASES.iter().filter(|(p, _)| off_line(*p) && (slot(*p, Some(i)) == Some(i))).map(|(_, l)| ui_w(l, size)).fold(0.0, f32::max);
    own.max(guests) + CHIP_FRAME
}

/// The width of the region chip.
pub fn region_w(size: f32) -> f32 {
    REGIONS.iter().map(|(_, l)| ui_w(l, size)).fold(0.0, f32::max) + CHIP_FRAME
}

/// The width of the six chips and the region chip, `gap_2` apart.
#[cfg(test)]
pub fn chips_row_w(size: f32) -> f32 {
    (0..MAIN.len()).map(|i| chip_w(i, size)).sum::<f32>() + region_w(size) + CHIPS_GAP * MAIN.len() as f32
}

/// The width of the status bar's phase segment: the longest label.
pub fn status_w(size: f32) -> f32 {
    PHASES.iter().map(|(_, l)| ui_w(l, size)).fold(0.0, f32::max)
}

// ------------------------------------------------------------------------------------ views

/// The tooltip of something an estimated phase shows: its definition, then `Estimated`.
fn about(key: &str, estimated: bool) -> String {
    glossary::with(key, if estimated { glossary::text("phase.Estimated") } else { "" })
}

/// The tooltip of phase `p` in `m`: its definition, why the loop is open when `p` is the open
/// loop now, then `Estimated`.
fn phase_about(m: &StripModel, p: StartPhase) -> String {
    let why = m.open_why.as_deref().filter(|_| p == m.phase).unwrap_or("");
    glossary::join(&glossary::join(glossary::text(&key(p)), why), if m.estimated { glossary::text("phase.Estimated") } else { "" })
}

/// One chip, `w` px wide.
fn chip(c: &Chip, w: f32, m: &StripModel, id: (&'static str, usize), t: &Tokens) -> Stateful<Div> {
    let estimated = m.estimated;
    let p = t.c;
    let base = div()
        .id(id)
        .w(px(w))
        .flex_none()
        .px(px(t.chip_px))
        .py(px(t.chip_py))
        .rounded(px(t.r_sm))
        .border_1()
        .whitespace_nowrap()
        .overflow_hidden()
        .tooltip(theme::tip(phase_about(m, c.phase)));
    let row = h_flex().gap(px(CHIP_GAP)).child(label(c.phase));
    match tone(c.role, estimated) {
        Tone::Estimated => base.border_color(p.muted).text_color(p.muted).child(row),
        Tone::Accent => base.bg(p.accent).border_color(p.accent).text_color(p.on_accent).child(row),
        Tone::Warn => base.border_color(p.warn).text_color(p.warn).child(row),
        Tone::Passed => base.border_color(p.border).text_color(p.muted).child(row.when_some(c.secs, |d, s| d.child(div().font_family(t.mono).child(secs(s))))),
        Tone::Idle => base.border_color(p.border).text_color(p.disabled).child(row),
    }
}

/// How a chip is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    /// The phase now: ACCENT fill.
    Accent,
    /// The phase now when estimated, on the line or off it: MUTED, as the status bar shows it.
    Estimated,
    /// An off-line phase: WARN.
    Warn,
    /// Passed since power-up: MUTED with its time.
    Passed,
    /// Not reached.
    Idle,
}

/// The tone of a chip in `role`: the phase now, on the line or off it, is MUTED when estimated.
fn tone(role: Role, estimated: bool) -> Tone {
    match role {
        Role::Current | Role::OffLine if estimated => Tone::Estimated,
        Role::Current => Tone::Accent,
        Role::OffLine => Tone::Warn,
        Role::Passed => Tone::Passed,
        Role::Idle => Tone::Idle,
    }
}

/// The chips and the region chip, one row; ids start `prefix`.
pub fn chips(m: &StripModel, prefix: &'static str) -> Div {
    let t = theme::tok();
    let size = t.t_note;
    let region = m.region.map(|r| {
        let l = region_label(r);
        div()
            .id((prefix, 6usize))
            .w(px(region_w(size)))
            .flex_none()
            .px(px(t.chip_px))
            .py(px(t.chip_py))
            .rounded(px(t.r_sm))
            .border_1()
            .border_color(t.c.border_strong)
            .text_color(t.c.text)
            .flex()
            .justify_center()
            .child(l)
            .tooltip(theme::tip(about(&format!("region.{l}"), m.estimated)))
    });
    h_flex()
        .flex_none()
        .gap(px(CHIPS_GAP))
        .text_size(px(size))
        .children(m.chips.iter().enumerate().map(|(i, c)| chip(c, chip_w(i, size), m, (prefix, i), t)))
        .children(region)
}

/// The detail line: each item's label in the UI face and its value in mono, then `Estimated`
/// when the phase is estimated; ids start `prefix`.
pub fn detail(m: &StripModel, prefix: &'static str) -> Div {
    let t = theme::tok();
    h_flex()
        .flex_none()
        .gap_3()
        .text_size(px(t.t_note))
        .whitespace_nowrap()
        .children(m.detail.iter().enumerate().map(|(i, d)| {
            let row = h_flex().id((prefix, i)).flex_none().gap_1();
            match d.disabled {
                Some(note) => row.child(div().text_color(t.c.disabled).child(d.label)).tooltip(theme::tip(glossary::with(&d.key, note))),
                None => row
                    .child(div().text_color(t.c.muted).child(d.label))
                    .when_some(d.value.clone(), |e, v| e.child(div().font_family(t.mono).child(v)))
                    .tooltip(theme::gloss(&d.key)),
            }
        }))
        .when(m.estimated, |d| d.child(div().id((prefix, 99usize)).flex_none().text_color(t.c.muted).child("Estimated").tooltip(theme::gloss("phase.Estimated"))))
}

/// The PATS lamp, then the badges lit, as pills; ids start `prefix`.
pub fn badges(m: &StripModel, prefix: &'static str) -> Div {
    let t = theme::tok();
    let lamp = match m.pats {
        PatsLamp::Disabled(why) => theme::indicator_disabled("PATS").id((prefix, 100usize)).tooltip(theme::tip(glossary::with("lamp.PATS", why))),
        lit => theme::indicator("PATS", lit == PatsLamp::Lit, theme::Role::Warn).id((prefix, 100usize)).tooltip(theme::gloss("lamp.PATS")),
    };
    h_flex().flex_none().gap_1().items_center().child(lamp).children(m.badges.iter().map(|(i, value)| {
        let (l, key) = BADGES[*i];
        let role = if *i == 2 { theme::Role::Info } else { theme::Role::Warn };
        let fill = t.c.fill(role);
        h_flex()
            .id((prefix, *i))
            .flex_none()
            .gap_1()
            .px(px(t.chip_px))
            .py(px(t.chip_py))
            .rounded(px(t.r))
            .bg(fill)
            .text_color(t.c.on_status)
            .text_size(px(t.t_note))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .child(l)
            .when_some(value.clone(), |d, v| d.child(div().font_family(t.mono).child(v)))
            .map(|d| match (*i, &m.fmem_note) {
                (0, Some(note)) => d.tooltip(theme::tip(glossary::with(key, note))),
                _ => d.tooltip(theme::gloss(key)),
            })
    }))
}

/// The status bar's phase segment: the phase now in a fixed slot (WARN off the line, MUTED when
/// estimated), the phase's definition in its tooltip.
pub fn status_segment(m: &StripModel) -> Stateful<Div> {
    let t = theme::tok();
    let colour = if m.estimated {
        t.c.muted
    } else if off_line(m.phase) {
        t.c.warn
    } else {
        t.c.text
    };
    let text = glossary::join(glossary::text("sb.Phase"), &phase_about(m, m.phase));
    div()
        .id("status-phase")
        .w(px(status_w(t.t_note)))
        .flex_none()
        .whitespace_nowrap()
        .overflow_hidden()
        .text_color(colour)
        .child(label(m.phase))
        .tooltip(theme::tip(text))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_fmem_note_names_each_set_bit_or_says_it_is_not_traced() {
        use eec_emu::defs::Label;
        use eec_emu::ledger::RamBit;
        let bit = |b: u8, name: &str, label| RamBit { bit: b, name: name.into(), about: format!("{name} about"), label, src: "x".into() };
        let bits = [bit(6, "Baro not learned", Label::Fact), bit(3, "MAF", Label::Inference)];
        assert_eq!(super::fmem_note(0x40, &bits), "40 Baro not learned: Baro not learned about (FACT)");
        assert_eq!(super::fmem_note(0x49, &bits), "40 Baro not learned: Baro not learned about (FACT)\n08 MAF: MAF about (INFERENCE)\n01: the ledger does not trace this bit (UNKNOWN)");
        assert_eq!(super::fmem_note(0, &bits), "");
    }

    use super::{BADGES, MAIN, PHASES, Role, StripModel, chip_w, chips_row_w, label, model, secs};
    use eec_emu::phase::{ClosedLoopGate, OpenLoopReason, PhaseReadout, PhaseSource, Region, StartPhase, TempBand};
    use eec_emu::power::KeyPosition;
    use StartPhase::*;

    fn reading(phase: StartPhase) -> PhaseReadout {
        let mut r = PhaseReadout::bare(phase, PhaseSource::Strategy, KeyPosition::On, phase != Unpowered);
        r.isc_mode = Some(0);
        r
    }

    fn roles(m: &StripModel) -> Vec<(StartPhase, Role)> {
        m.chips.iter().map(|c| (c.phase, c.role)).collect()
    }

    /// Every phase has a label, one each; the chips are the line a start passes through.
    #[test]
    fn every_phase_has_one_label() {
        for p in StartPhase::ALL {
            assert_eq!(PHASES.iter().filter(|(q, _)| *q == p).count(), 1, "{p:?}");
            assert!(!label(p).is_empty());
        }
        assert_eq!(MAIN.map(label), ["Power-up", "Prime", "Crank", "After-start", "Warm-up", "Closed loop"]);
    }

    /// Priming after the power-up: Power-up passed with its time, Prime current, the rest not
    /// reached; the detail line gives the prime time left.
    #[test]
    fn priming_shows_power_up_passed() {
        let mut r = reading(Prime);
        r.prime_left_s = Some(0.42);
        let m = model(&r, &[(0.0, PowerUp), (0.114, Prime)], 0.6, false);
        assert_eq!(roles(&m), vec![(PowerUp, Role::Passed), (Prime, Role::Current), (Crank, Role::Idle), (AfterStart, Role::Idle), (WarmUp, Role::Idle), (ClosedLoop, Role::Idle)]);
        assert_eq!(m.chips[0].secs.map(secs).as_deref(), Some("0.11 s"));
        assert_eq!(m.detail[0].label, "Prime");
        assert_eq!(m.detail[0].value.as_deref(), Some("0.42 s"));
        assert!(!m.estimated && m.region.is_none());
    }

    /// Key-on (the prime over, no crank yet) takes Crank's place in WARN; Prime shows the time
    /// it took.
    #[test]
    fn key_on_takes_the_crank_chip() {
        let m = model(&reading(KeyOn), &[(0.0, PowerUp), (0.114, Prime), (1.003, KeyOn)], 3.0, false);
        assert_eq!(m.chips[2], super::Chip { phase: KeyOn, role: Role::OffLine, secs: None });
        assert_eq!(m.chips[1].secs.map(secs).as_deref(), Some("0.89 s"));
    }

    /// A phase visited twice shows the time of both visits; Stalling takes the place of the chip
    /// phase it left, and Open loop Closed loop's.
    #[test]
    fn repeat_visits_add_up_and_off_line_phases_take_the_nearest_chip() {
        let h = [(0.0, PowerUp), (0.1, Prime), (1.0, KeyOn), (2.0, Crank), (2.5, KeyOn), (3.0, Crank), (3.5, AfterStart), (20.0, Stalling)];
        let m = model(&reading(Stalling), &h, 20.5, false);
        assert_eq!(m.chips[2].secs, Some(1.0), "two half-second cranks");
        assert_eq!(m.chips[3], super::Chip { phase: Stalling, role: Role::OffLine, secs: None });
        let mut r = reading(OpenLoop);
        r.region = Some(Region::Part);
        r.open_reason = Some(OpenLoopReason::HighLoad);
        r.open_operands = Some((2.5, 2.0));
        let h = [(0.0, PowerUp), (0.1, Prime), (1.0, Crank), (1.5, AfterStart), (46.0, ClosedLoop), (70.0, OpenLoop)];
        let m = model(&r, &h, 71.0, false);
        assert_eq!(m.chips[5], super::Chip { phase: OpenLoop, role: Role::OffLine, secs: None });
        assert_eq!(m.chips[4].role, Role::Idle, "a warm engine skips warm-up");
        assert_eq!(m.region, Some(Region::Part));
        assert_eq!((m.detail[0].label, m.detail[0].value.as_deref(), m.detail[0].key.as_str()), ("High load", Some("2.50/2"), "reason.High load"));
    }

    /// The open-loop reason shows only in open loop, though every reading carries one.
    #[test]
    fn the_reason_shows_only_in_open_loop() {
        let mut r = reading(Crank);
        r.open_reason = Some(OpenLoopReason::LowLoad);
        let m = model(&r, &[], 1.0, false);
        assert!(m.detail.iter().all(|d| !d.key.starts_with("reason.")), "{:?}", m.detail);
        assert_eq!(m.open_why, None);
    }

    /// The open-loop phase's tooltip says why: the failing test, its values and what it means,
    /// on the chip and the status bar alike; no reason read says so.
    #[test]
    fn the_open_loop_tooltip_says_why() {
        let mut r = reading(OpenLoop);
        r.open_reason = Some(OpenLoopReason::HighLoad);
        r.open_operands = Some((2.5, 2.0));
        let m = model(&r, &[], 1.0, false);
        let tip = super::phase_about(&m, OpenLoop);
        assert_eq!(tip, "Open loop\nFuel from the tables alone, with no oxygen-sensor trim.\nWhy: High load, 2.50 against 2.\nTime at high load against the open-loop time.");
        assert!(!super::phase_about(&m, ClosedLoop).contains("Why"), "only the phase now says why");
        r.open_reason = Some(OpenLoopReason::Lugging);
        r.open_operands = None;
        assert!(model(&r, &[], 1.0, false).open_why.unwrap().starts_with("Why: Lugging.\nHigh load at low RPM."));
        r.open_reason = None;
        assert!(model(&r, &[], 1.0, false).open_why.unwrap().starts_with("Why: not read"));
    }

    /// Warm-up: the checklist of the band's timers, the EGO switches and Chkair.
    #[test]
    fn warm_up_lists_what_it_waits_for() {
        let mut r = reading(WarmUp);
        r.chkair = Some(false);
        r.isc_mode = Some(1);
        r.closed_loop = Some(ClosedLoopGate { band: TempBand::Mid, atmr1: 64.0, atmr1_need: 100.0, atmr2: 0.0, atmr2_need: Some(0.0), timers_met: false, ego_switches: 0, ego_need: Some(1), chain: Vec::new() });
        let m = model(&r, &[(0.0, PowerUp)], 70.0, false);
        let line: Vec<_> = m.detail.iter().map(|d| format!("{} {}", d.label, d.value.clone().unwrap_or_default()).trim().to_string()).collect();
        assert_eq!(line, ["Warm-up", "Atmr1 64/100", "Atmr2 0/0", "EGO 0/1", "Chkair off", "Iscflg 1"]);
        assert_eq!(m.detail.last().map(|d| d.key.as_str()), Some("isc.1"));
    }

    /// Unpowered: no chip lit and no stale times from the last power-up; the starter overrun
    /// badge follows the engine, the rest the strategy.
    #[test]
    fn unpowered_lights_nothing() {
        let m = model(&reading(Unpowered), &[(0.0, PowerUp), (0.1, Prime)], 5.0, false);
        assert!(m.chips.iter().all(|c| c.role == Role::Idle), "{:?}", m.chips);
        assert!(m.detail.is_empty() && m.badges.is_empty());
        let mut r = reading(ClosedLoop);
        r.fmem = 0x04;
        r.kam_error = true;
        let m = model(&r, &[], 1.0, true);
        assert_eq!(m.badges.iter().map(|(i, v)| (BADGES[*i].0, v.clone())).collect::<Vec<_>>(), vec![("FMEM", Some("04".to_string())), ("KAM error", None), ("Starter overrun", None)]);
    }

    /// Without a phase profile the phase is estimated, and the estimate's Running takes Closed
    /// loop's place.
    #[test]
    fn an_estimated_phase_says_so() {
        let r = PhaseReadout::bare(Running, PhaseSource::Plant, KeyPosition::On, true);
        let m = model(&r, &[(0.0, KeyOn), (1.0, Crank), (1.5, Running)], 2.0, false);
        assert!(m.estimated);
        assert_eq!(m.chips[5], super::Chip { phase: Running, role: Role::OffLine, secs: None });
        assert_eq!(m.chips[2].role, Role::Passed);
    }

    /// An estimated phase is MUTED wherever it is drawn: the current chip and an off-line phase
    /// in its chip alike, as the status bar draws it; a strategy's phase keeps ACCENT and WARN.
    #[test]
    fn an_estimated_phase_is_muted() {
        use super::{Tone, tone};
        assert_eq!(tone(Role::Current, true), Tone::Estimated);
        assert_eq!(tone(Role::OffLine, true), Tone::Estimated);
        assert_eq!(tone(Role::Current, false), Tone::Accent);
        assert_eq!(tone(Role::OffLine, false), Tone::Warn);
        assert_eq!(tone(Role::Passed, true), Tone::Passed);
        assert_eq!(tone(Role::Idle, true), Tone::Idle);
        // The estimate's Running, off the line in Closed loop's chip, is drawn MUTED.
        let r = PhaseReadout::bare(Running, PhaseSource::Plant, KeyPosition::On, true);
        let m = model(&r, &[(0.0, KeyOn), (1.0, Crank), (1.5, Running)], 2.0, false);
        assert_eq!(tone(m.chips[5].role, m.estimated), Tone::Estimated);
    }

    /// On the A9L machine from the key Off: the strip of the machine primes after power-up, with
    /// Power-up passed in its time; while Off it lights nothing; cranked to a run, Crank is passed.
    #[test]
    fn the_machines_strip_follows_the_key() {
        use crate::machine::Origin;
        use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
        use eec_emu::power::{KeyCommand, Release};
        let Some(mut m) = crate::machine::tests::a9l_engine() else { return };
        let run = |m: &mut crate::machine::Machine, s: f64| {
            m.run((s * DEFAULT_STATES_PER_SECOND as f64) as u64, u64::MAX, || false);
        };
        let key = |m: &mut crate::machine::Machine, position, release| m.key_command(KeyCommand { position, release }, Origin::Ui).unwrap();
        key(&mut m, KeyPosition::Off, Release::None);
        run(&mut m, 0.5);
        let off = super::of(&m).expect("a ROM");
        assert_eq!(off.phase, Unpowered);
        assert!(off.chips.iter().all(|c| c.role == Role::Idle));
        key(&mut m, KeyPosition::On, Release::None);
        run(&mut m, 0.5);
        let prime = super::of(&m).expect("a ROM");
        assert_eq!(roles(&prime)[..3], [(PowerUp, Role::Passed), (Prime, Role::Current), (Crank, Role::Idle)]);
        let up = prime.chips[0].secs.expect("Power-up's time");
        assert!((0.1..0.13).contains(&up), "Power-up {up} s");
        assert!(prime.detail[0].label == "Prime" && !prime.estimated, "{:?}", prime.detail);
        key(&mut m, KeyPosition::Start, Release::Running { max_s: 10.0 });
        run(&mut m, 3.0);
        let ran = super::of(&m).expect("a ROM");
        assert_eq!(ran.chips[2].role, Role::Passed, "{:?}", ran.chips);
        assert!(ran.region.is_some());
    }

    /// EDIS E4 S10: on ANY1's own engine (hot, the Hot button's settings), from the key Off: On
    /// for 2 s, then Start until it runs. The strip is the strategy's (not estimated), and its
    /// phases since power-up are `key_any1`'s hot start: Power-up, Prime, Key-on, Crank,
    /// Underspeed, Warm-up, Closed loop, with no After-start. In warm-up the detail line's EGO item
    /// is drawn disabled with "No such flag in this strategy" (ANY1 has no EGO switch count), and
    /// the hot band's Atmr1 target is 20 s.
    #[test]
    fn any1_phase_strip_follows_a_hot_start() {
        use crate::machine::Origin;
        use eec_emu::periph::DEFAULT_STATES_PER_SECOND;
        use eec_emu::power::{KeyCommand, Release};
        let Some(mut m) = crate::machine::tests::any1_edis6_machine() else { return };
        let hot = crate::panels::engine::hot_settings(m.engine().unwrap());
        m.engine_command(hot, Origin::Ui).unwrap();
        m.break_on_mut().watchdog = false;
        let run = |m: &mut crate::machine::Machine, s: f64| {
            for _ in 0..(s / 0.05).round() as usize {
                m.run((0.05 * DEFAULT_STATES_PER_SECOND as f64) as u64, u64::MAX, || false);
            }
        };
        let key = |m: &mut crate::machine::Machine, position, release| m.key_command(KeyCommand { position, release }, Origin::Ui).unwrap();
        key(&mut m, KeyPosition::Off, Release::None);
        run(&mut m, 0.5);
        key(&mut m, KeyPosition::On, Release::None);
        run(&mut m, 2.0);
        key(&mut m, KeyPosition::Start, Release::Running { max_s: 10.0 });
        let mut warm = None;
        for _ in 0..160 {
            run(&mut m, 0.25);
            let strip = super::of(&m).expect("a ROM");
            assert!(!strip.estimated, "the strategy's own phase");
            if strip.phase == WarmUp && warm.is_none() {
                warm = Some(strip.detail.clone());
            }
            if strip.phase == ClosedLoop {
                break;
            }
        }
        let phases: Vec<StartPhase> = m.phase_since_power_on().into_iter().map(|(_, p)| p).collect();
        assert_eq!(phases, [PowerUp, Prime, KeyOn, Crank, Underspeed, WarmUp, ClosedLoop]);
        let warm = warm.expect("a warm-up reading");
        let ego = warm.iter().find(|d| d.label == "EGO").expect("the EGO item");
        assert_eq!((ego.disabled, ego.value.as_deref(), ego.key.as_str()), (Some(crate::gates::NO_FLAG), None, "detail.EGO"));
        let atmr1 = warm.iter().find(|d| d.label == "Atmr1").and_then(|d| d.value.clone()).expect("Atmr1");
        assert!(atmr1.ends_with("/20"), "the hot band: {atmr1}");
        let strip = super::of(&m).unwrap();
        assert_eq!(strip.chips.map(|c| c.role), [Role::Passed, Role::Passed, Role::Passed, Role::Idle, Role::Passed, Role::Current], "{:?}", strip.chips);
    }

    /// V4d: the PATS lamp. GUFB (no PATS profile) draws it disabled with the profile's reason; on
    /// NGIC9A5 at cranking PIPs it stays dark with the valid key (route (c) laid), and with no
    /// transponder and a Reset it lights from the strategy's own flag.
    #[test]
    fn the_pats_lamp_follows_the_strategys_flag() {
        use crate::machine::Rom;
        use super::PatsLamp;
        use eec_emu::power::Transponder;
        let Some(gufb) = crate::machine::tests::a9l_engine() else { return };
        assert_eq!(super::pats_lamp(&gufb), PatsLamp::Disabled("No immobiliser profile for this strategy"));
        let corpus = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let Ok(rom) = Rom::from_path(corpus.join("NGIC9/roms/12AF_NGIC9A5.256k.bin")) else { return };
        let mut m = crate::test_library::machine();
        m.load(rom).unwrap();
        m.break_on_mut().watchdog = false;
        let crank = |m: &mut crate::machine::Machine| {
            m.set_inputs(|i| {
                i.pip_rpm = 800.0;
            });
            m.run(2 * m.states_per_second(), u64::MAX, || false);
        };
        crank(&mut m);
        assert_eq!((super::pats_lamp(&m), m.transponder()), (PatsLamp::Dark, Transponder::Valid));
        m.set_transponder(Transponder::None).unwrap();
        m.reset().unwrap();
        crank(&mut m);
        assert_eq!(super::pats_lamp(&m), PatsLamp::Lit);
        assert_eq!(super::of(&m).map(|s| s.pats), Some(PatsLamp::Lit));
    }

    /// Each chip is wide enough for its own label and a time, and for every phase that can take
    /// its place, whatever the history; a passed chip's time fits its slot.
    #[test]
    fn chips_fit_their_slots() {
        for s in [0.004, 9.995, 99.94, 999.4] {
            assert!(secs(s).chars().count() <= 6, "{}", secs(s));
        }
        for i in 0..MAIN.len() {
            assert!(chip_w(i, 11.0) >= 50.0, "chip {i}");
        }
        assert!(chip_w(3, 11.0) > chip_w(1, 11.0), "After-start is wider than Prime");
        assert!(chips_row_w(11.0) < 720.0, "{}", chips_row_w(11.0));
    }
}
