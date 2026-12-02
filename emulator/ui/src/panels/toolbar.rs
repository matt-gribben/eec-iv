//! Toolbar (ROM, run control, speed, Instruments, the ROM chip) and the status bar at the bottom
//! edge.

use crate::app::{BannerKind, ClearKam, EecApp, KeyCycle, OpenRom, ResetMachine, RunPause, StepOnce, StepOut, StepOver};
use crate::glossary;
use crate::key_switch::{self, Let, Press};
use crate::machine::{Command, MilLamp, Plant};
use crate::run_loop::{Speed, emulated_time};
use crate::theme::{self, NO_VALUE};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use eec_emu::power::KeyPosition;
use gpui_kit::*;
use gpui_kit::component::popover::Popover;

/// The ROM chip as the identity card's trigger: drawn as it is, open or not.
#[derive(IntoElement)]
struct ChipTrigger {
    chip: Stateful<Div>,
    open: bool,
}

impl gpui_kit::base::Selectable for ChipTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl RenderOnce for ChipTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.chip
    }
}

/// The identity card: one row per [`crate::gates::IdRow`], the label MUTED, the value in mono,
/// each with its definition (and its reason or path) in the tooltip.
fn identity_card(rows: &[crate::gates::IdRow]) -> Div {
    let t = theme::tok();
    let card = v_flex().gap_1().text_size(px(t.t_ui)).children(rows.iter().map(|r| {
        h_flex()
            .id(SharedString::from(format!("id-{}", r.label)))
            .gap_3()
            .child(div().w(px(76.)).flex_none().text_color(theme::muted()).child(r.label))
            .child(div().font_family(theme::mono()).whitespace_nowrap().child(r.value.clone()))
            .tooltip(theme::tip(glossary::with(r.key, &r.note)))
    }));
    theme::probe(card, "@identity-card")
}

/// The least width of the banner and of its slot in the toolbar while it shows: border, icon,
/// about eight characters and the close button.
pub const BANNER_MIN: f32 = 96.0;
/// The widest the ROM chip's file name is drawn (cut short with an ellipsis; the path is in its
/// tooltip), so a long name leaves the banner its room at the window's least width.
pub const ROM_NAME_MAX: f32 = 160.0;

impl EecApp {
    pub(crate) fn render_toolbar(&mut self, cx: &mut Context<Self>) -> Div {
        let has_rom = self.has_rom();
        let border = theme::border();
        let muted = theme::muted();
        // The ROM chip: name, size and strategy (when known), the full path in its tooltip; a
        // click opens the identity card.
        let rom = self.machine.rom().map(|r| (r.name.clone(), rom_size(r.image.len()), self.machine.ledger.as_ref().map(|_| self.labels.name.to_string()).or(self.machine.strategy.as_ref().map(|s| s.as_ref().short_name().to_string()))));
        let mark = crate::gates::chip_mark(self.machine.found.state).map(|t| (t, self.machine.found.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()));
        let card = crate::gates::identity_rows(&self.machine);
        let card_open = self.identity_open;
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle" (and the key, which must give VPWR).
        let key_gate = self.machine.key_cycle_gate();
        // Gate: CONSUMERS[key_cycle] "ui Clear KAM".
        let has_kam = self.machine.kam_key().is_some();
        let rom_path: Option<SharedString> =
            self.machine.rom().and_then(|r| r.path.as_ref()).map(|p| p.display().to_string().into());
        // gpui-component buttons and checkboxes prevent the root's focus-on-mouse-down, so each
        // control hands focus back itself (otherwise Space / S could land in a go-to box).
        let refocus = |this: &mut EecApp, window: &mut Window, cx: &mut Context<EecApp>| {
            this.refocus(window, cx);
            cx.notify();
        };

        let toolbar = h_flex()
            .w_full()
            .flex_wrap()
            .gap_2()
            .px(px(theme::tok().pad_pane))
            .py(px(theme::tok().header_py))
            .bg(theme::tok().c.surface)
            .border_b_1()
            .border_color(border)
            .child(theme::probe(theme::tipped("open-tip",
                theme::button(Button::new("open")
                    .xsmall()
                    .label("Open ROM")
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        refocus(this, window, cx);
                        this.open_rom_dialog(window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Open ROM"), Box::new(OpenRom)),
            ), "@tb-open"))
            .child(theme::vsep())
            .child(theme::tipped(
                "run-tip",
                theme::main_action(Button::new("run")
                    .xsmall()
                    .w(px(64.))
                    .label(if self.running() { "Pause" } else { "Run" })
                    .tab_stop(false)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.toggle_run();
                        refocus(this, window, cx);
                    })), self.machine.enabled(Command::RunPause)),
                theme::tip_action(glossary::text(if self.running() { "tb.Pause" } else { "tb.Run" }), Box::new(RunPause)),
            ))
            .child(theme::tipped(
                "step-tip",
                theme::button(Button::new("step")
                    .xsmall()
                    .label("Step")
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Step))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_once();
                        refocus(this, window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Step"), Box::new(StepOnce)),
            ))
            .child(theme::tipped(
                "step-over-tip",
                theme::button(Button::new("step-over")
                    .xsmall()
                    .label("Over")
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Step))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_goal(false);
                        refocus(this, window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Step over"), Box::new(StepOver)),
            ))
            .child(theme::tipped(
                "step-out-tip",
                theme::button(Button::new("step-out")
                    .xsmall()
                    .label("Out")
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Step))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_goal(true);
                        refocus(this, window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Step out"), Box::new(StepOut)),
            ))
            .child(theme::tipped(
                "reset-tip",
                theme::button(Button::new("reset")
                    .xsmall()
                    .label("Reset")
                    .tab_stop(false)
                    .disabled(!self.machine.enabled(Command::Reset))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reset();
                        refocus(this, window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Reset"), Box::new(ResetMachine)),
            ))
            .child(theme::probe(
                div().id("key-cycle-tip").flex_none().child(
                    theme::button(Button::new("key-cycle")
                        .xsmall()
                        .label("Key cycle")
                        .tab_stop(false)
                        .disabled(!self.machine.enabled(Command::KeyCycle))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.key_cycle();
                            refocus(this, window, cx);
                        })), false),
                ).map(|d| match key_gate.err().filter(|_| has_rom) {
                    Some(tip) => d.tooltip(theme::tip(glossary::with("tb.Key cycle", tip))),
                    None => d.tooltip(theme::tip_action(glossary::text("tb.Key cycle"), Box::new(KeyCycle))),
                }),
                "@tb-key-cycle",
            ))
            .child(theme::tipped(
                "clear-kam-tip",
                theme::button(Button::new("clear-kam")
                    .xsmall()
                    .label("Clear KAM")
                    .tab_stop(false)
                    .disabled(!(has_kam && self.machine.enabled(Command::Reset)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.clear_kam();
                        refocus(this, window, cx);
                    })), false),
                theme::tip_action(glossary::text("tb.Clear KAM"), Box::new(ClearKam)),
            ))
            // The ignition key; Start is held while the pointer is down on it. A pointer coming up
            // anywhere lets go only the starter a pointer pressed, and takes no focus.
            .child(theme::probe(
                key_switch::segments(
                    self.machine.power().key(),
                    key_switch::POSITIONS.map(|(p, _)| self.key_gate(p)),
                    cx.listener(move |this, p: &KeyPosition, window, cx| {
                        this.set_key(*p);
                        refocus(this, window, cx);
                    }),
                    cx.listener(move |this, down: &bool, window, cx| {
                        if *down {
                            this.starter_press(Press::Pointer);
                            refocus(this, window, cx);
                        } else if this.starter_let(Let::PointerUp) {
                            cx.notify();
                        }
                    }),
                ),
                "@tb-key",
            ))
            .child(theme::vsep())
            .child(theme::segmented(
                "speed",
                Speed::ALL.iter().map(|s| theme::Segment::new(s.label()).about(glossary::text(&format!("speed.{}", s.label())))).collect(),
                Speed::ALL.iter().position(|s| *s == self.speed),
                true,
                36.0,
                cx.listener(move |this, ix: &usize, window, cx| {
                    if let Some(&s) = Speed::ALL.get(*ix) {
                        this.set_speed(s);
                    }
                    refocus(this, window, cx);
                }),
            ))
            // The free space: the banner, when one shows, as one line in the toolbar (so the
            // panels never move and nothing covers them). While it shows the slot keeps
            // BANNER_MIN, so its icon, a few characters and its close button are never clipped.
            .child({
                let slot = h_flex().flex_1().min_w_0().overflow_hidden().children(self.render_banner(cx));
                if self.banner.is_some() { theme::probe(slot.min_w(px(BANNER_MIN)), "@banner-slot") } else { slot }
            })
            .when_some(rom, |d, (name, size, strategy)| {
                let chip = theme::probe(
                    h_flex()
                        .id("rom-name")
                        .gap_3()
                        .text_color(muted)
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .child(div().max_w(px(ROM_NAME_MAX)).overflow_hidden().text_ellipsis().child(name))
                        .child(div().font_family(theme::mono()).child(size))
                        .when_some(strategy, |d, s| d.child(div().font_family(theme::mono()).child(s.to_string())))
                        .tooltip(theme::tip(glossary::with("tb.rom", rom_path.as_deref().unwrap_or("")))),
                    "@rom-name",
                );
                d.when_some(mark, |d, (text, path)| {
                    use gpui_kit::component::{Icon, IconName};
                    d.child(theme::probe(
                        div()
                            .id("rom-mark")
                            .flex_none()
                            .child(Icon::new(IconName::TriangleAlert).xsmall().text_color(theme::tok().c.warn))
                            .tooltip(theme::tip(glossary::join(text, &path))),
                        "@rom-mark",
                    ))
                })
                .child(
                    Popover::new("identity")
                        .anchor(Anchor::TopRight)
                        .trigger(ChipTrigger { chip, open: card_open })
                        .open(card_open)
                        .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                            this.identity_open = *open;
                            this.refocus(window, cx);
                            cx.notify();
                        }))
                        .content(move |_, _, _| identity_card(&card)),
                )
            });
        theme::probe(toolbar, "toolbar")
    }

    /// The banner (§3.1): a load failure or a ROM size notice as a one-line chip in the toolbar,
    /// at the controls' height, in its role's colour, cut short with an ellipsis where the
    /// toolbar has no room; the whole text (and the path, if any) in its tooltip. It is at least
    /// [`BANNER_MIN`] wide, as its slot is, so the close button always shows.
    fn render_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use gpui_kit::component::{Icon, IconName};
        let b = self.banner.as_ref()?;
        let t = theme::tok();
        let (icon, role) = match b.kind {
            BannerKind::Info => (IconName::Info, t.c.info),
            BannerKind::Warning => (IconName::TriangleAlert, t.c.warn),
            BannerKind::Error => (IconName::CircleX, t.c.error),
        };
        let about = glossary::join(&b.text, b.detail.as_deref().unwrap_or(""));
        // A bare icon inside the chip's border (an xsmall button is the chip's full height).
        let close = div()
            .id("banner-close")
            .flex_none()
            .size(px(16.))
            .mr(px(1.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(t.r))
            .cursor_pointer()
            .hover(|d| d.bg(theme::mix(role, t.c.list, 0.16)))
            .child(Icon::new(IconName::Close).xsmall().text_color(role))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.banner = None;
                this.refocus(window, cx);
                cx.notify();
            }));
        let chip = h_flex()
            .id("banner")
            .h(px(20.))
            .flex_shrink(1.)
            .min_w(px(BANNER_MIN))
            .gap_1()
            .pl(px(t.chip_px))
            .rounded(px(t.r))
            .border_1()
            .border_color(role)
            .bg(theme::banner_fill(t, role))
            .text_color(role)
            .text_size(px(t.t_ui))
            .child(Icon::new(icon).xsmall().flex_none().text_color(role))
            .child(div().id("banner-text").flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(b.text.clone()).tooltip(theme::tip(about)))
            .child(theme::probe(close, "@banner-close"));
        Some(theme::probe(chip, "@banner").into_any_element())
    }

    fn render_run_chip(&self) -> Stateful<Div> {
        run_chip_view(self.has_rom(), self.run, "run-chip")
    }

    /// The status bar at the bottom edge, one 22 px row of fixed slots: the run chip, Time and
    /// Speed; with the Engine vehicle a strip of RPM, λ, spark, load and the loop; the start
    /// phase; the MIL; the running routine (a click shows it); then, right aligned, the debugger
    /// counters. Counters that do not fit `window_w` are left out, the least used first; the start
    /// phase gives way before any of them.
    pub(crate) fn render_status(&mut self, window_w: f32, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        // A status item with the definition of `key` in its tooltip.
        let item = move |key: &'static str, label: &'static str, value: String, chars: usize| status_item(t.t_note, label, value, chars).id(key).tooltip(theme::gloss(key));
        let bar = h_flex()
            .h(px(STATUS_H))
            .flex_none()
            .w_full()
            .overflow_hidden()
            .gap(px(STATUS_GAP))
            .px_2()
            .bg(t.c.surface)
            .border_t_1()
            .border_color(theme::border())
            .text_size(px(t.t_note))
            .child(self.render_run_chip());
        let Some(cpu) = self.machine.cpu() else {
            return theme::probe(bar, "status");
        };

        let eff = match self.effective_speed() {
            Some(r) => format!("{r:.2}x"),
            None => NO_VALUE.into(),
        };
        // What sits left of the counters (they give way to it).
        let (mut vehicle, mut routine) = (false, false);
        let mut bar = bar
            .child(item("status.Time", "Time", emulated_time(cpu.states, cpu.states_per_second() as f64), 11))
            .child(
                div()
                    .id("eff")
                    .child(status_item(t.t_note, "Speed", format!("{eff} ({})", self.speed.label()), 13))
                    .tooltip(theme::tip(glossary::with("status.Speed", "Emulated / wall, 1 s"))),
            );

        // The vehicle strip: the engine's RPM and λ, the ECU's target, spark, load and loop.
        if let (Plant::Engine, Some(e)) = (self.machine.plant(), self.machine.engine()) {
            let r = self.machine.readings();
            let lam = e.state.lambda.iter().next().copied().filter(|l| *l > 0.0).map_or(NO_VALUE.to_string(), |l| format!("{l:.2}"));
            let target = r.as_ref().map_or(NO_VALUE.to_string(), |r| format!("{:.2}", r.lambse1));
            let ecu = |f: &dyn Fn(&eec_emu::engine::DashboardReadings) -> String| r.as_ref().map_or(NO_VALUE.to_string(), f);
            bar = bar.child(
                h_flex()
                    .id("vehicle-strip")
                    .flex_none()
                    .gap(px(STATUS_GAP))
                    .child(item("status.rpm", "", format!("{:.0} rpm", e.state.rpm), 8))
                    .child(item("status.λ", "λ", format!("{lam}/{target}"), 9))
                    .child(item("status.Spark", "Spark", status_spark(r.as_ref()), 6))
                    .child(item("status.Load", "Load", ecu(&|r| format!("{:.0} %", r.load * 100.0)), 5))
                    .child(item("status.loop", "", ecu(&|r| if r.closed_loop { "CL".into() } else { "OL".into() }), 2)),
            );
            vehicle = true;
        }

        // The start phase, after the vehicle strip, in the room the counters leave (the MIL below
        // counts as shown: every arm draws it, lit, gated off or disabled).
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        let mil_lamp = self.machine.mil_lamp();
        let mil_shows = true;
        let routine_shows = self.routine.as_ref().is_some_and(|r| r.is_running());
        if status_phase_shown(window_w, t.t_note, vehicle, mil_shows, routine_shows)
            && let Some(m) = crate::phase_strip::of(&self.machine)
        {
            bar = bar.child(theme::probe(crate::phase_strip::status_segment(&m), "status-phase"));
        }

        // The MIL, where the self-test profile names its bit (gated: off, with the reason).
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        let lso = self.machine.lso_lit(self.lamp_since);
        match mil_lamp {
            MilLamp::Bit(b) => {
                let about = glossary::with("status.MIL", &glossary::identity(glossary::Port::Lso, b as usize));
                bar = bar.child(div().id("status-mil").flex_none().child(theme::indicator_sized("MIL", lso >> b & 1 == 1, theme::Role::Warn, theme::MIL_DOT)).tooltip(theme::tip(about)));
            }
            MilLamp::Pin(_) => {
                let about = glossary::with("status.MIL", &self.machine.mil_about().unwrap_or_default());
                let on = self.machine.mil_lit(self.lamp_since).unwrap_or(false);
                bar = bar.child(div().id("status-mil").flex_none().child(theme::indicator_sized("MIL", on, theme::Role::Warn, theme::MIL_DOT)).tooltip(theme::tip(about)));
            }
            MilLamp::Gated(tip) => {
                bar = bar.child(div().id("status-mil").flex_none().child(theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT)).tooltip(theme::tip(glossary::with("status.MIL", tip))));
            }
            // A self-test with no lamp output: drawn disabled, the reason in its tooltip.
            MilLamp::NoLamp => {
                let lamp = theme::indicator_sized("MIL", false, theme::Role::Warn, theme::MIL_DOT).opacity(theme::DISABLED_ALPHA);
                bar = bar.child(theme::probe(div().id("status-mil").flex_none().child(lamp).tooltip(theme::tip(glossary::with("status.MIL", crate::gates::NO_LAMP))), "@status-mil"));
            }
        }

        // The running routine; a click shows its log.
        if let Some(r) = self.routine.as_ref().filter(|r| r.is_running()) {
            let n = r.routine.steps.len();
            bar = bar.child(theme::probe(
                h_flex()
                    .id("status-routine")
                    .w(px(ROUTINE_W))
                    .flex_none()
                    .gap_2()
                    .cursor_pointer()
                    .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(r.routine.name.clone()))
                    .child(div().flex_none().font_family(t.mono).whitespace_nowrap().child(format!("Step {}/{n}", r.next.min(n))))
                    .tooltip(theme::gloss("status.routine"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.select_tab(crate::app::BottomTab::Routines);
                        this.refocus(window, cx);
                        cx.notify();
                    })),
                "status-routine",
            ));
            routine = true;
        }

        // The debugger counters, right aligned, in the order of COUNTERS.
        let interrupts = eec_emu::health::interrupts_taken(cpu);
        let values = [
            group(cpu.stats.instructions),
            group(cpu.bus.periph.watchdog_kicks),
            group(cpu.stats.watchdog_resets),
            group(cpu.stats.illegal),
            group(interrupts),
            group(self.machine.breakpoints().len() as u64),
        ];
        let shown = status_counters_shown(window_w, t.t_note, vehicle, mil_shows, routine);
        let counters = h_flex().id("status-counters").flex_none().gap(px(STATUS_GAP)).children(
            COUNTERS.iter().zip(values).zip(shown).filter(|(_, on)| *on).map(|(((label, chars, _), v), _)| {
                status_item(t.t_note, label, v, *chars).id(*label).tooltip(theme::tip(glossary::text(&format!("counter.{label}"))))
            }),
        );
        theme::probe(bar.child(div().flex_1()).child(theme::probe(counters, "status-counters")), "status")
    }
}

/// The run chip: `No ROM`, `Running`, `Paused`, or `Stopped` and the reason (ERROR for a
/// breakpoint or an illegal opcode, WARN for a watchdog reset), in a fixed-width slot. The status
/// bar and the Instruments tab bar show it, probed as `probe`.
pub fn run_chip_view(has_rom: bool, run: crate::app::RunState, probe: &'static str) -> Stateful<Div> {
    let t = theme::tok();
    let (text, role) = crate::app::run_chip(has_rom, run);
    let colour: Hsla = match role {
        Some(theme::Role::Error) => t.c.error.into(),
        Some(theme::Role::Warn) => t.c.warn.into(),
        Some(theme::Role::Ok) => t.c.ok.into(),
        Some(theme::Role::Info) => t.c.info.into(),
        None => t.c.text.into(),
    };
    // "Stopped" in the UI face, the reason (with its hex) in mono.
    let (state, reason) = match text.split_once("  ") {
        Some((s, r)) => (s.to_string(), Some(r.to_string())),
        None => (text, None),
    };
    // A step with no power names why; every other state has its own definition.
    let about = if has_rom && run == crate::app::RunState::Stopped(crate::machine::StopReason::Unpowered) { glossary::text("status.No power") } else { glossary::text(&format!("run.{state}")) };
    theme::probe(
        h_flex()
            .id(probe)
            .tooltip(theme::tip(about))
            .w(px(RUN_CHIP_W))
            .flex_none()
            .gap_2()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_color(colour)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(state))
            .children(reason.map(|r| div().font_family(t.mono).child(r))),
        probe,
    )
}

/// A status item: its label in a fixed box, then the value in a fixed mono slot of `chars`.
fn status_item(size: f32, label: &'static str, value: String, chars: usize) -> Div {
    let t = theme::tok();
    h_flex()
        .flex_none()
        .gap_1()
        .when(!label.is_empty(), |d| d.child(div().w(px(label_width(label, size))).flex_none().text_color(t.c.muted).whitespace_nowrap().child(label)))
        .child(div().w(px((chars as f32 * size * MONO_ADVANCE).ceil())).flex_none().text_right().font_family(t.mono).whitespace_nowrap().child(value))
}

/// Height of the status bar, px.
pub const STATUS_H: f32 = 22.0;
/// Space between the status bar's slots, px.
const STATUS_GAP: f32 = 12.0;
/// Width of the MIL indicator in the status bar, px.
const MIL_W: f32 = 36.0;
/// Width of the routine segment (name, then `Step a/b`), px.
const ROUTINE_W: f32 = 200.0;
/// Advance of a UI-face character for a label's fixed width, as a fraction of the font size (a
/// little over the average of either theme's face, so a label always fits its box, and the box
/// is the same in both themes).
const LABEL_ADVANCE: f32 = 0.55;

/// The fixed width of a status label, px.
fn label_width(label: &str, size: f32) -> f32 {
    (label.chars().count() as f32 * size * LABEL_ADVANCE).ceil()
}

/// The debugger counters, in display order: label, value slot in characters, and the order they
/// give way in when the bar is short (lowest first).
pub const COUNTERS: [(&str, usize, u8); 6] = [
    ("Instructions", 13, 5),
    ("WD kicks", 11, 2),
    ("WD resets", 5, 4),
    ("Illegal", 5, 1),
    ("Interrupts", 11, 3),
    ("Breakpoints", 3, 0),
];

/// The estimated width of a status item: its label, a 4 px gap and a mono slot of `chars`.
pub fn status_item_width(label: &str, chars: usize, size: f32) -> f32 {
    let label_w = if label.is_empty() { 0.0 } else { label_width(label, size) + 4.0 };
    label_w + (chars as f32 * size * MONO_ADVANCE).ceil()
}

/// The estimated width of the vehicle strip.
fn vehicle_strip_width(size: f32) -> f32 {
    let items = [("", 8), ("λ", 9), ("Spark", 6), ("Load", 5), ("", 2)];
    items.iter().map(|(l, c)| status_item_width(l, *c, size)).sum::<f32>() + STATUS_GAP * (items.len() - 1) as f32
}

/// The counters the status bar shows in a window `window_w` px wide at the note size `size`,
/// with or without the vehicle strip, the MIL and the routine segment to their left.
pub fn status_counters_shown(window_w: f32, size: f32, vehicle: bool, mil: bool, routine: bool) -> [bool; 6] {
    let w = |label: &str, chars: usize| status_item_width(label, chars, size);
    fit_counters(status_counters_avail(window_w, size, vehicle, mil, routine), &COUNTERS.map(|(l, c, _)| w(l, c)), &COUNTERS.map(|c| c.2), STATUS_GAP)
}

/// The room the counters have, px: the window less the bar's side padding (`px_2`), the run chip,
/// Time, Speed, the vehicle strip, the MIL and the routine segment, and the gap before the
/// counters.
fn status_counters_avail(window_w: f32, size: f32, vehicle: bool, mil: bool, routine: bool) -> f32 {
    let w = |label: &str, chars: usize| status_item_width(label, chars, size);
    let mut left = RUN_CHIP_W + w("Time", 11) + w("Speed", 13) + 2.0 * STATUS_GAP;
    if vehicle {
        left += STATUS_GAP + vehicle_strip_width(size);
    }
    if mil {
        left += STATUS_GAP + MIL_W;
    }
    if routine {
        left += STATUS_GAP + ROUTINE_W;
    }
    window_w - 16.0 - left - STATUS_GAP
}

/// Whether the start-phase segment shows: it takes only the room the counters that show leave,
/// so it gives way before any of them.
pub fn status_phase_shown(window_w: f32, size: f32, vehicle: bool, mil: bool, routine: bool) -> bool {
    let shown = status_counters_shown(window_w, size, vehicle, mil, routine);
    let used: Vec<f32> = COUNTERS.iter().zip(shown).filter(|(_, on)| *on).map(|((l, c, _), _)| status_item_width(l, *c, size)).collect();
    let counters_w = used.iter().sum::<f32>() + STATUS_GAP * used.len().saturating_sub(1) as f32;
    status_counters_avail(window_w, size, vehicle, mil, routine) - counters_w >= crate::phase_strip::status_w(size) + STATUS_GAP
}

/// Which counters fit in `avail` px, given their `widths` and the order they give way in
/// (`yield_order`, lowest first): drops counters until the rest, with `gap` between them, fit.
pub fn fit_counters<const N: usize>(avail: f32, widths: &[f32; N], yield_order: &[u8; N], gap: f32) -> [bool; N] {
    let mut shown = [true; N];
    let total = |shown: &[bool; N]| {
        let n = shown.iter().filter(|s| **s).count();
        widths.iter().zip(shown).filter(|(_, s)| **s).map(|(w, _)| w).sum::<f32>() + gap * n.saturating_sub(1) as f32
    };
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by_key(|&i| yield_order[i]);
    for i in order {
        if total(&shown) <= avail {
            break;
        }
        shown[i] = false;
    }
    shown
}

/// Width of the run chip: `Stopped` and the longest reason (`Illegal opcode C1 at 2001`).
pub const RUN_CHIP_W: f32 = 232.0;

/// Advance of one fixed-pitch character, as a fraction of the font size (Menlo 0.602, Courier
/// New 0.600).
const MONO_ADVANCE: f32 = 0.61;

/// A ROM size for the chip: "32 KB", or the bytes when it is not a whole KB ("1,000 bytes").
pub fn rom_size(n: usize) -> String {
    if n > 0 && n.is_multiple_of(1024) { format!("{} KB", n / 1024) } else { format!("{} bytes", group(n as u64)) }
}

/// 1234567 -> "1,234,567".
pub fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The status bar's Spark: the ECU's commanded advance with one decimal and never a negative
/// zero, or `--` with no readings (the module unpowered, or no dashboard profile).
pub(crate) fn status_spark(r: Option<&eec_emu::engine::DashboardReadings>) -> String {
    r.map_or(NO_VALUE.to_string(), |r| format!("{}°", theme::fixed(r.spark_adv, 1)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn digit_grouping() {
        assert_eq!(super::group(0), "0");
        assert_eq!(super::group(999), "999");
        assert_eq!(super::group(1000), "1,000");
        assert_eq!(super::group(1234567), "1,234,567");
    }

    /// Counters give way in their order, lowest first, until the rest fit; all fit when there
    /// is room.
    #[test]
    fn counters_give_way_in_order() {
        use super::{COUNTERS, STATUS_GAP, fit_counters, status_item_width};
        let widths = COUNTERS.map(|(l, c, _)| status_item_width(l, c, 11.0));
        let order = COUNTERS.map(|c| c.2);
        let total = widths.iter().sum::<f32>() + STATUS_GAP * 5.0;
        assert_eq!(fit_counters(total, &widths, &order, STATUS_GAP), [true; 6]);
        // Breakpoints (its count is also in the disassembly header) goes first, then Illegal.
        assert_eq!(fit_counters(total - 1.0, &widths, &order, STATUS_GAP), [true, true, true, true, true, false]);
        let without_two = total - widths[5] - widths[3] - 2.0 * STATUS_GAP;
        assert_eq!(fit_counters(without_two, &widths, &order, STATUS_GAP), [true, true, true, false, true, false]);
        // Instructions stays to the last.
        assert_eq!(fit_counters(widths[0], &widths, &order, STATUS_GAP), [true, false, false, false, false, false]);
        assert_eq!(fit_counters(0.0, &widths, &order, STATUS_GAP), [false; 6]);
    }

    /// The status bar at the main window's default width (1280 px) with the MIL: every counter
    /// but Breakpoints fits.
    #[test]
    fn status_bar_fits_the_default_window() {
        use super::status_counters_shown;
        // The function the status bar is laid out with.
        assert_eq!(status_counters_shown(1280.0, 11.0, false, true, false), [true, true, true, true, true, false]);
        // Everything left of the counters at once: Instructions still shows.
        assert!(status_counters_shown(1280.0, 11.0, true, true, true)[0]);
    }

    /// The start-phase segment gives way before any counter: at 1280 px it shows with the vehicle
    /// strip and the MIL, but not with the MIL alone (every counter but Breakpoints takes the room)
    /// or with a routine running as well; at 1500 px it shows with everything.
    #[test]
    fn the_phase_segment_gives_way_first() {
        use super::status_phase_shown;
        assert!(status_phase_shown(1280.0, 11.0, true, true, false));
        assert!(!status_phase_shown(1280.0, 11.0, false, true, false));
        assert!(!status_phase_shown(1280.0, 11.0, true, true, true));
        assert!(status_phase_shown(1500.0, 11.0, true, true, true));
        assert!(status_phase_shown(1440.0, 11.0, false, true, false));
    }

    /// Spark never reads as a negative zero; with no readings it is `--`.
    #[test]
    fn status_spark_has_no_negative_zero() {
        use super::status_spark;
        use eec_emu::engine::DashboardReadings;
        let r = |spark_adv| DashboardReadings { spark_adv, ..Default::default() };
        assert_eq!(status_spark(Some(&r(-0.0))), "0.0°");
        assert_eq!(status_spark(Some(&r(-0.04))), "0.0°");
        assert_eq!(status_spark(Some(&r(-2.5))), "-2.5°");
        assert_eq!(status_spark(Some(&r(15.0))), "15.0°");
        assert_eq!(status_spark(None), "--");
    }

    #[test]
    fn rom_sizes() {
        assert_eq!(super::rom_size(0x8000), "32 KB");
        assert_eq!(super::rom_size(0xE000), "56 KB");
        assert_eq!(super::rom_size(1000), "1,000 bytes");
        assert_eq!(super::rom_size(0x8001), "32,769 bytes");
    }
}
