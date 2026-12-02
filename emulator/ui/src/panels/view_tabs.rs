//! The main window's tab strip (`docs/plans/workspace-tabs.md` W1, W2): Emulator, Instruments, Hex
//! and Authoring as top-level tabs in the window's title bar, beside the window controls. A tab drags along the strip to reorder it,
//! or off it onto the window's content to open in a window of its own (`crate::torn_window`); the
//! order and the torn-off windows are kept in the settings. A tab's view is built in the main window the
//! first time its tab is shown and kept, so what it showed comes back with it. The toolbar under
//! the strip serves every tab: run, key and speed belong to the machine, not to one view.

use crate::app::{EecApp, Torn, ViewState, ViewTab};
use crate::theme;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The options of a window whose title bar the app draws (the main window, with the tab strip in
/// it, and a torn-off tab's, with Dock and the transport): the window controls sit 2 px lower than
/// the kit's, level with the labels in the bar. The title is still set, for the Window menu and
/// Mission Control, though the bar does not show it.
pub(crate) fn window_options(title: String) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some(title.into()), traffic_light_position: Some(point(px(9.), px(11.))), ..TitleBar::title_bar_options() }),
        ..TitleBar::window_options()
    }
}

/// Why a tab with nothing to show is disabled.
pub(crate) const NO_ROM: &str = "Open a ROM first";
/// The Constants tab with no definition, or one that names no scalar or flag.
pub(crate) const NO_CONSTANTS: &str = "No constants defined for this strategy: edit its bytes in the Hex tab";

impl EecApp {
    /// Whether tab `t` has something to show, else why not.
    pub(crate) fn view_gate(&self, t: ViewTab) -> Result<(), &'static str> {
        match t {
            ViewTab::Emulator => Ok(()),
            _ if !self.has_rom() => Err(NO_ROM),
            ViewTab::Constants if !self.machine.ledger.as_ref().is_some_and(|l| !l.scalars.is_empty() || !l.flags.is_empty()) => Err(NO_CONSTANTS),
            _ => Ok(()),
        }
    }

    /// Shows tab `t` when it has something to show; its view is built on the next draw. A tab torn
    /// off into its own window brings that window to the front instead.
    pub(crate) fn select_view(&mut self, t: ViewTab, cx: &mut Context<Self>) {
        if self.view_gate(t).is_err() {
            return;
        }
        if let Some(w) = self.torn.iter().find(|x| x.tab == t).map(|x| x.window) {
            cx.defer(move |cx: &mut App| {
                let _ = w.update(cx, |_, window, _| window.activate_window());
            });
            return;
        }
        if self.view != t {
            // The focus may be in the view leaving: give it to the window, so its keys still act.
            self.refocus_later(cx);
        }
        self.view = t;
        cx.notify();
    }

    /// The tabs in the strip, in order: every tab not torn off.
    pub(crate) fn docked_tabs(&self) -> Vec<ViewTab> {
        self.order.iter().copied().filter(|t| !self.torn.iter().any(|x| x.tab == *t)).collect()
    }

    /// Moves tab `t` to just before `before` in the strip (a drop on that tab).
    pub(crate) fn move_tab(&mut self, t: ViewTab, before: ViewTab, cx: &mut Context<Self>) {
        if t == before {
            return;
        }
        self.order.retain(|&x| x != t);
        let i = self.order.iter().position(|&x| x == before).unwrap_or(self.order.len());
        self.order.insert(i, t);
        self.save_tabs();
        cx.notify();
    }

    /// Tears tab `t` off into a window of its own, at `at` (screen points, the window's top left)
    /// or centred, at its last size: its view leaves the strip with what its user chose.
    pub(crate) fn tear_off(&mut self, t: ViewTab, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if !t.can_tear() || self.view_gate(t).is_err() || self.torn.iter().any(|x| x.tab == t) {
            return;
        }
        let state = self.take_state(t, cx);
        if self.view == t {
            self.view = self.docked_tabs().into_iter().find(|&x| x != t).unwrap_or(ViewTab::Emulator);
        }
        let size = self.torn_sizes.iter().find(|(x, _)| *x == t).map(|(_, s)| *s).unwrap_or_else(|| default_size(t));
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let bounds = match at {
                Some(origin) => Bounds { origin, size },
                None => Bounds::centered(None, size, cx),
            };
            open_torn(app, t, state, bounds, cx);
        });
        self.refocus_later(cx);
        cx.notify();
    }

    /// Re-opens tab `t`'s window where the settings last had it (a launch).
    pub(crate) fn reopen_torn(&mut self, t: ViewTab, b: [f32; 4], cx: &mut Context<Self>) {
        if !t.can_tear() || self.view_gate(t).is_err() || self.torn.iter().any(|x| x.tab == t) {
            return;
        }
        let app = cx.entity().downgrade();
        let bounds = Bounds { origin: point(px(b[0]), px(b[1])), size: size(px(b[2]), px(b[3])) };
        cx.defer(move |cx: &mut App| open_torn(app, t, None, bounds, cx));
    }

    /// Window > Dock *name*: closes tab `t`'s window, whose release docks it.
    pub(crate) fn dock(&mut self, t: ViewTab, cx: &mut Context<Self>) {
        if let Some(w) = self.torn.iter().find(|x| x.tab == t).map(|x| x.window) {
            cx.defer(move |cx: &mut App| {
                let _ = w.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    /// Tab `t`'s window closed: the tab is back in the strip and shown, its view built from
    /// `state` on the next draw; its window's size is kept for the next tear.
    pub(crate) fn docked_back(&mut self, t: ViewTab, state: ViewState, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.torn.retain(|x| x.tab != t);
        self.pending.retain(|(x, _)| *x != t);
        self.pending.push((t, state));
        self.remember_size(t, bounds);
        self.view = t;
        self.save_tabs();
        self.refocus_later(cx);
        cx.notify();
    }

    /// Tab `t`'s window moved or was resized.
    pub(crate) fn torn_moved(&mut self, t: ViewTab, bounds: Bounds<Pixels>) {
        if let Some(x) = self.torn.iter_mut().find(|x| x.tab == t) {
            x.bounds = bounds;
            self.save_tabs();
        }
    }

    /// The state of tab `t`'s view, taken out of the strip: its built view's, else what it
    /// carried back and has not shown since.
    fn take_state(&mut self, t: ViewTab, cx: &mut Context<Self>) -> Option<ViewState> {
        let built = match t {
            ViewTab::Emulator => None,
            ViewTab::Instruments | ViewTab::Tables | ViewTab::Curves => self.views.instruments_of(t).and_then(|v| v.take()).map(|v| ViewState::Instruments(v.read(cx).save_state())),
            ViewTab::Constants => self.views.constants.take().map(|v| ViewState::Constants(v.read(cx).save_state(cx))),
            ViewTab::Edits => self.views.edits.take().and(None),
            ViewTab::Hex => self.views.hex.take().map(|v| ViewState::Hex(v.read(cx).save_state())),
            ViewTab::Authoring => self.views.authoring.take().map(|v| ViewState::Authoring(v.read(cx).save_state())),
        };
        let carried = self.pending.iter().position(|(x, _)| *x == t).map(|i| self.pending.remove(i).1);
        built.or(carried)
    }

    /// The last size of tab `t`'s window, for the next tear (kept until then, not saved).
    fn remember_size(&mut self, t: ViewTab, b: Bounds<Pixels>) {
        self.torn_sizes.retain(|(x, _)| *x != t);
        self.torn_sizes.push((t, b.size));
    }

    /// Saves the strip's order and the torn-off windows.
    fn save_tabs(&mut self) {
        self.settings.tabs = self.order.iter().map(|t| t.name().to_string()).collect();
        let r = |p: Pixels| f32::from(p).round();
        self.settings.torn = self.torn.iter().map(|x| (x.tab.name().to_string(), [r(x.bounds.origin.x), r(x.bounds.origin.y), r(x.bounds.size.width), r(x.bounds.size.height)])).collect();
        crate::settings::save(&self.settings);
    }

    /// The strip's order from the settings: the tabs named there first, then any it lacks.
    pub(crate) fn order_from(names: &[String]) -> Vec<ViewTab> {
        let mut order: Vec<ViewTab> = Vec::new();
        for t in names.iter().filter_map(|n| ViewTab::from_name(n)) {
            if !order.contains(&t) {
                order.push(t);
            }
        }
        // A tab the saved order lacks (one added since) goes after its built-in predecessor.
        for (i, t) in ViewTab::ALL.into_iter().enumerate() {
            if !order.contains(&t) {
                let at = ViewTab::ALL[..i].iter().rev().find_map(|p| order.iter().position(|x| x == p)).map_or(0, |p| p + 1);
                order.insert(at, t);
            }
        }
        order
    }

    /// The tab strip, in the window's title bar on the surface colour. The bar's empty part moves
    /// the window and a double click on it zooms; a press on a tab is the tab's alone (select,
    /// reorder, tear off), so it never moves the window.
    pub(crate) fn render_view_tabs(&mut self, cx: &mut Context<Self>) -> TitleBar {
        let c = theme::tok().c;
        let docked = self.docked_tabs();
        let selected = docked.iter().position(|&t| t == self.view).unwrap_or(0);
        let shown = docked.clone();
        let tabs = TabBar::new("view-tabs")
            .underline()
            .xsmall()
            .selected_index(selected)
            .on_click(cx.listener(move |this, ix: &usize, window, cx| {
                if let Some(&t) = shown.get(*ix) {
                    this.select_view(t, cx);
                }
                this.refocus(window, cx);
            }))
            .children(docked.into_iter().map(|t| {
                let gate = self.view_gate(t).err();
                let mut tab = Tab::new().label(t.name()).disabled(gate.is_some()).tooltip(theme::tip(crate::glossary::with(t.key(), gate.unwrap_or(""))));
                // The Edits tab carries the count of changes from the file, drawn only while there
                // are any, so no tab stands apart from its neighbours with nothing beside it.
                let n = if t == ViewTab::Edits { self.net_count() } else { 0 };
                if n > 0 {
                    tab = tab.suffix(div().text_xs().text_color(theme::muted()).child(n.min(999).to_string()));
                }
                // Drag along the strip to reorder; a tab that can be torn off drags off it too.
                theme::probe(tab, t.probe())
                    .on_drag(DraggedTab(t), |d: &DraggedTab, _, _, cx| cx.new(|_| d.clone()))
                    .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(c.hover))
                    .on_drop(cx.listener(move |this, d: &DraggedTab, _, cx| this.move_tab(d.0, t, cx)))
            }));
        let strip = div()
            .id("view-strip")
            .flex_none()
            .h_full()
            .flex()
            .items_end()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(tabs);
        theme::probe(TitleBar::new().bg(c.surface).border_color(theme::border()).child(strip), "view-tabs")
    }

    /// The window's content as a drop target while a tab is dragged: releasing a tab over it
    /// tears the tab off at the pointer (W2). A note says so while the drag is on.
    pub(crate) fn tear_target(&mut self, body: AnyElement, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = theme::tok().c;
        let dragging = cx.has_active_drag();
        div()
            .id("view-drop")
            .relative()
            .size_full()
            .child(body)
            .when(dragging, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_2()
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(div().px_3().py_1().rounded(px(theme::tok().r)).bg(c.surface).border_1().border_color(theme::border()).child("Release here to open the tab in its own window")),
                )
            })
            .on_drop(cx.listener(|this, d: &DraggedTab, window, cx| {
                let at = window.bounds().origin + window.mouse_position();
                this.tear_off(d.0, Some(at), cx);
            }))
    }

    /// The view of the tab shown, other than the Emulator's (whose panels the caller draws); a
    /// view not built yet is built in this window after the draw, and the body is empty until then.
    pub(crate) fn view_element(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // A tab whose gate closed (the ROM was closed) falls back to the Emulator.
        if self.view_gate(self.view).is_err() {
            self.view = ViewTab::Emulator;
        }
        let shown = match self.view {
            ViewTab::Emulator => return None,
            ViewTab::Instruments => self.views.instruments.clone().map(|v| v.into_any_element()),
            ViewTab::Tables => self.views.tables.clone().map(|v| v.into_any_element()),
            ViewTab::Curves => self.views.curves.clone().map(|v| v.into_any_element()),
            ViewTab::Constants => self.views.constants.clone().map(|v| v.into_any_element()),
            ViewTab::Edits => self.views.edits.clone().map(|v| v.into_any_element()),
            ViewTab::Hex => self.views.hex.clone().map(|v| v.into_any_element()),
            ViewTab::Authoring => self.views.authoring.clone().map(|v| v.into_any_element()),
        };
        if shown.is_none() {
            // Built outside this view's update: a view's constructor reads the app.
            let (t, app, win) = (self.view, cx.entity().downgrade(), window.window_handle());
            cx.defer(move |cx: &mut App| {
                let _ = win.update(cx, |_, window, cx| build_view(t, app, window, cx));
            });
        }
        Some(shown.unwrap_or_else(|| div().into_any_element()))
    }
}

/// Builds tab `t`'s view in `window` for the app, once.
fn build_view(t: ViewTab, app: WeakEntity<EecApp>, window: &mut Window, cx: &mut App) {
    let Some(this) = app.upgrade() else { return };
    let views = &this.read(cx).views;
    let missing = match t {
        ViewTab::Emulator => false,
        ViewTab::Instruments => views.instruments.is_none(),
        ViewTab::Tables => views.tables.is_none(),
        ViewTab::Curves => views.curves.is_none(),
        ViewTab::Constants => views.constants.is_none(),
        ViewTab::Edits => views.edits.is_none(),
        ViewTab::Hex => views.hex.is_none(),
        ViewTab::Authoring => views.authoring.is_none(),
    };
    if !missing {
        return;
    }
    // What the tab carried back from its own window, if it was torn off.
    let state = this.update(cx, |a, _| a.pending.iter().position(|(x, _)| *x == t).map(|i| a.pending.remove(i).1));
    match t {
        ViewTab::Emulator => {}
        ViewTab::Instruments | ViewTab::Tables | ViewTab::Curves => {
            let v = cx.new(|cx| crate::instruments::Instruments::new(app.clone(), window, cx));
            v.update(cx, |v, _| {
                v.docked = true;
                v.set_mode(t.ins_mode().expect("an Instruments tab"));
                if let Some(ViewState::Instruments(s)) = state {
                    v.restore_state(s);
                }
            });
            this.update(cx, |a, cx| {
                if let Some(slot) = a.views.instruments_of(t) {
                    *slot = Some(v);
                }
                cx.notify();
            });
        }
        ViewTab::Constants => {
            let v = cx.new(|cx| crate::constants_view::ConstantsView::new(app.clone(), window, cx));
            if let Some(ViewState::Constants(s)) = state {
                v.update(cx, |v, cx| v.restore_state(s, window, cx));
            }
            this.update(cx, |a, cx| {
                a.views.constants = Some(v);
                cx.notify();
            });
        }
        ViewTab::Edits => {
            let v = cx.new(|cx| crate::edits_view::EditsView::new(app.clone(), window, cx));
            this.update(cx, |a, cx| {
                a.views.edits = Some(v);
                cx.notify();
            });
        }
        ViewTab::Hex => {
            let v = cx.new(|cx| crate::hex_window::HexWindow::new(app.clone(), window, cx));
            if let Some(ViewState::Hex(s)) = state {
                v.update(cx, |v, _| v.restore_state(s));
            }
            this.update(cx, |a, cx| {
                a.views.hex = Some(v);
                cx.notify();
            });
        }
        ViewTab::Authoring => {
            let v = cx.new(|cx| crate::authoring_window::AuthoringWindow::new(app.clone(), window, cx));
            if let Some(ViewState::Authoring(s)) = state {
                v.update(cx, |v, _| v.restore_state(s));
            }
            this.update(cx, |a, cx| {
                a.views.authoring = Some(v);
                cx.notify();
            });
        }
    }
}

/// A tab being dragged: drawn under the pointer as its label.
#[derive(Clone)]
pub(crate) struct DraggedTab(pub(crate) ViewTab);

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        div().px_2().py_1().rounded(px(t.r)).bg(t.c.surface).border_1().border_color(theme::border()).text_size(px(t.t_ui)).text_color(t.c.text).child(self.0.name())
    }
}

/// A tab's window size the first time it is torn off (the sizes its window had before W1).
fn default_size(t: ViewTab) -> Size<Pixels> {
    match t {
        ViewTab::Hex => size(px(1180.), px(760.)),
        ViewTab::Constants | ViewTab::Edits => size(px(1000.), px(700.)),
        ViewTab::Authoring => size(px(1240.), px(800.)),
        ViewTab::Instruments | ViewTab::Tables | ViewTab::Curves | ViewTab::Emulator => size(px(1240.), px(760.)),
    }
}

/// Opens tab `t` in a window of its own at `bounds`, with `state`; records it torn off, or says
/// why it could not open (the tab stays in the strip, with its state).
fn open_torn(app: WeakEntity<EecApp>, t: ViewTab, state: Option<ViewState>, bounds: Bounds<Pixels>, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(720.), px(480.))),
        ..window_options(t.name().to_string())
    };
    let (weak, kept) = (app.clone(), state.clone());
    let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::torn_window::TornWindow::new(weak, t, state, window, cx)));
    let _ = app.update(cx, |a, cx| {
        match opened {
            Ok((window, _)) => {
                a.torn.push(Torn { tab: t, window, bounds });
                a.save_tabs();
            }
            Err(e) => {
                if let Some(s) = kept {
                    a.pending.push((t, s));
                }
                a.set_banner(crate::app::BannerKind::Error, format!("Can't open {} in a window: {e}", t.name()));
            }
        }
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in gpui's `test` attribute, which shadows the built-in one.
    use crate::app::ViewTab;

    /// A saved order keeps its tabs' order; a tab it lacks goes after its built-in predecessor.
    #[test]
    fn a_saved_order_gains_new_tabs_in_place() {
        use crate::app::EecApp;
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let order = EecApp::order_from(&names(&["Hex", "Emulator", "Instruments", "Authoring"]));
        assert_eq!(order, vec![ViewTab::Hex, ViewTab::Emulator, ViewTab::Instruments, ViewTab::Tables, ViewTab::Curves, ViewTab::Constants, ViewTab::Edits, ViewTab::Authoring]);
        assert_eq!(EecApp::order_from(&[]), ViewTab::ALL.to_vec());
    }

    #[test]
    fn every_tab_has_a_glossary_entry() {
        for t in ViewTab::ALL {
            assert!(!crate::glossary::text(t.key()).is_empty(), "{}", t.name());
        }
    }
}
