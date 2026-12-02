//! A tab torn off into a window of its own (`docs/plans/workspace-tabs.md` W2): Instruments, Hex
//! or Authoring, built in this window from the state the tab carried, under a title bar with the
//! tab's name, Dock and the transport (run chip, Run or Pause, Step), so the machine can be run
//! from here. Dock, Cmd-W
//! and the window's close button put the tab back in the main window's strip, with its state:
//! whatever closes the window, the tab docks when this view is released (not while the app
//! quits, so the window comes back at the next launch).

use crate::app::{self, EecApp, ViewState, ViewTab};
use crate::authoring_window::AuthoringWindow;
use crate::glossary;
use crate::hex_window::HexWindow;
use crate::instruments::Instruments;
use crate::machine::Command;
use crate::theme;
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

/// How often the transport line redraws (the run chip's state and clock).
const REFRESH: Duration = Duration::from_millis(100);

/// The view a torn-off window holds.
pub(crate) enum TornView {
    Instruments(Entity<Instruments>),
    Constants(Entity<crate::constants_view::ConstantsView>),
    Edits(Entity<crate::edits_view::EditsView>),
    Hex(Entity<HexWindow>),
    Authoring(Entity<AuthoringWindow>),
}

pub(crate) struct TornWindow {
    app: WeakEntity<EecApp>,
    tab: ViewTab,
    view: TornView,
    focus: FocusHandle,
    title: String,
    /// Where the window is, as last laid out (kept in the settings with the tab).
    bounds: Bounds<Pixels>,
    _refresh: Task<()>,
    _bounds: Subscription,
    _release: Subscription,
}

impl TornWindow {
    /// Builds `tab`'s view in `window` from `state` (the tab's, when it had one).
    pub(crate) fn new(app: WeakEntity<EecApp>, tab: ViewTab, state: Option<ViewState>, window: &mut Window, cx: &mut Context<Self>) -> TornWindow {
        let view = match tab {
            ViewTab::Instruments | ViewTab::Tables | ViewTab::Curves | ViewTab::Emulator => {
                let v = cx.new(|cx| Instruments::new(app.clone(), window, cx));
                v.update(cx, |v, _| {
                    // The transport is on this window's own line.
                    v.docked = true;
                    v.set_mode(tab.ins_mode().unwrap_or(crate::instruments::InsMode::Instruments));
                    if let Some(ViewState::Instruments(s)) = state {
                        v.restore_state(s);
                    }
                });
                TornView::Instruments(v)
            }
            ViewTab::Constants => {
                let v = cx.new(|cx| crate::constants_view::ConstantsView::new(app.clone(), window, cx));
                if let Some(ViewState::Constants(s)) = state {
                    v.update(cx, |v, cx| v.restore_state(s, window, cx));
                }
                TornView::Constants(v)
            }
            ViewTab::Edits => TornView::Edits(cx.new(|cx| crate::edits_view::EditsView::new(app.clone(), window, cx))),
            ViewTab::Hex => {
                let v = cx.new(|cx| HexWindow::new(app.clone(), window, cx));
                if let Some(ViewState::Hex(s)) = state {
                    v.update(cx, |v, _| v.restore_state(s));
                }
                TornView::Hex(v)
            }
            ViewTab::Authoring => {
                let v = cx.new(|cx| AuthoringWindow::new(app.clone(), window, cx));
                if let Some(ViewState::Authoring(s)) = state {
                    v.update(cx, |v, _| v.restore_state(s));
                }
                TornView::Authoring(v)
            }
        };
        // However the window closes, the tab docks (decision W-D1), with its state, unless the app
        // is quitting.
        let release = cx.on_release(|this: &mut TornWindow, cx: &mut App| {
            if !app::quitting() {
                let (tab, state, bounds) = (this.tab, this.state(cx), this.bounds);
                let _ = this.app.update(cx, |a, cx| a.docked_back(tab, state, bounds, cx));
            }
        });
        // Where the window is kept in the settings follows it as it moves and resizes.
        let bounds = cx.observe_window_bounds(window, |this: &mut TornWindow, window, cx| {
            this.bounds = window.bounds();
            let (tab, b) = (this.tab, this.bounds);
            let _ = this.app.update(cx, |a, _| a.torn_moved(tab, b));
        });
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<TornWindow>, cx: &mut AsyncWindowContext| loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        TornWindow { app, tab, view, focus: cx.focus_handle(), title: String::new(), bounds: window.bounds(), _refresh: refresh, _bounds: bounds, _release: release }
    }

    /// What the view's user has chosen, to carry back into the strip.
    pub(crate) fn state(&self, cx: &App) -> ViewState {
        match &self.view {
            TornView::Instruments(v) => ViewState::Instruments(v.read(cx).save_state()),
            TornView::Constants(v) => ViewState::Constants(v.read(cx).save_state(cx)),
            // Edits carries nothing: it shows the net change, which is the session's.
            TornView::Edits(_) => ViewState::Edits,
            TornView::Hex(v) => ViewState::Hex(v.read(cx).save_state()),
            TornView::Authoring(v) => ViewState::Authoring(v.read(cx).save_state()),
        }
    }

    /// The view, for a front end that reads it (the shots harness).
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn view(&self) -> &TornView {
        &self.view
    }

    /// Closes this window; its release docks the tab.
    fn dock(&mut self, window: &mut Window) {
        window.remove_window();
    }
}

impl Render for TornWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let Some(app) = self.app.upgrade() else { return div().into_any_element() };
        let a = app.read(cx);
        let title = match a.machine.rom() {
            Some(r) => format!("{} · {}", self.tab.name(), r.name),
            None => self.tab.name().to_string(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let (has_rom, run, can_run, can_step) = (a.has_rom(), a.run, a.machine.enabled(Command::RunPause), a.machine.enabled(Command::Step));
        // A press on a control is the control's alone: the bar's empty part moves the window.
        let own = |el: Stateful<Div>| el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let tab = self.tab;
        let lead = own(h_flex().id("torn-lead").gap_2()
            .child(theme::tipped("torn-name-tip", div().text_color(t.c.text).child(tab.name()), theme::tip(glossary::text(tab.key()))))
            .child(theme::tipped(
                "torn-dock-tip",
                theme::button(
                    Button::new("torn-dock").xsmall().label("Dock").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, _| this.dock(window))),
                    false,
                ),
                theme::tip(glossary::text("torn.Dock")),
            )));
        let transport = own(h_flex().id("torn-transport").gap_2()
            .child(crate::panels::toolbar::run_chip_view(has_rom, run, "torn-run-chip"))
            .child(theme::tipped(
                "torn-run-tip",
                theme::main_action(
                    Button::new("torn-run").xsmall().w(px(64.)).label(if run.running() { "Pause" } else { "Run" }).tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        let _ = this.app.update(cx, |a, _| a.toggle_run());
                    })),
                    can_run,
                ),
                theme::tip_action(glossary::text(if run.running() { "tb.Pause" } else { "tb.Run" }), Box::new(app::RunPause)),
            ))
            .child(theme::tipped(
                "torn-step-tip",
                theme::button(
                    Button::new("torn-step").xsmall().w(px(52.)).label("Step").tab_stop(false).disabled(!can_step).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        let _ = this.app.update(cx, |a, _| a.step_once());
                    })),
                    false,
                ),
                theme::tip_action(glossary::text("tb.Step"), Box::new(app::StepOnce)),
            )));
        let line = TitleBar::new()
            .bg(t.c.surface)
            .border_color(theme::border())
            .child(h_flex().flex_1().h_full().pr_2().justify_between().child(lead).child(transport));
        let body = match &self.view {
            TornView::Instruments(v) => v.clone().into_any_element(),
            TornView::Constants(v) => v.clone().into_any_element(),
            TornView::Edits(v) => v.clone().into_any_element(),
            TornView::Hex(v) => v.clone().into_any_element(),
            TornView::Authoring(v) => v.clone().into_any_element(),
        };
        let root = v_flex().id("torn-root").key_context("EecUi").track_focus(&self.focus);
        app::forward_app_actions(root, &self.app)
            .size_full()
            .bg(t.c.bg)
            .text_color(t.c.text)
            .text_size(px(t.t_ui))
            // Cmd-W closes the window as anywhere (the app's Close window): the tab docks.
            .child(theme::probe(line, "torn-line"))
            .child(theme::probe(div().flex_1().min_h_0().child(body), "torn-body"))
            .into_any_element()
    }
}
