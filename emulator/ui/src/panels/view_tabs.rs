//! The main window's tab strip (`docs/plans/workspace-tabs.md` W1): Emulator, Instruments, Hex and
//! Authoring as top-level tabs above the toolbar. A tab's view is built in the main window the
//! first time its tab is shown and kept, so what it showed comes back with it. The toolbar under
//! the strip serves every tab: run, key and speed belong to the machine, not to one view.

use crate::app::{EecApp, ViewTab};
use crate::theme;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;

/// Why a tab with nothing to show is disabled.
pub(crate) const NO_ROM: &str = "Open a ROM first";

impl EecApp {
    /// Whether tab `t` has something to show, else why not.
    pub(crate) fn view_gate(&self, t: ViewTab) -> Result<(), &'static str> {
        match t {
            ViewTab::Emulator => Ok(()),
            ViewTab::Instruments | ViewTab::Hex | ViewTab::Authoring if !self.has_rom() => Err(NO_ROM),
            ViewTab::Instruments | ViewTab::Hex | ViewTab::Authoring => Ok(()),
        }
    }

    /// Shows tab `t` when it has something to show; its view is built on the next draw.
    pub(crate) fn select_view(&mut self, t: ViewTab, cx: &mut Context<Self>) {
        if self.view_gate(t).is_ok() {
            self.view = t;
            cx.notify();
        }
    }

    /// The tab strip, on the surface colour across the top of the window.
    pub(crate) fn render_view_tabs(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let c = theme::tok().c;
        let selected = ViewTab::ALL.iter().position(|&t| t == self.view).unwrap_or(0);
        let tabs = TabBar::new("view-tabs")
            .underline()
            .xsmall()
            .selected_index(selected)
            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                if let Some(&t) = ViewTab::ALL.get(*ix) {
                    this.select_view(t, cx);
                }
                this.refocus(window, cx);
            }))
            .children(ViewTab::ALL.map(|t| {
                let gate = self.view_gate(t).err();
                Tab::new().label(t.name()).disabled(gate.is_some()).tooltip(theme::tip(crate::glossary::with(t.key(), gate.unwrap_or(""))))
            }));
        theme::probe(h_flex().id("view-strip").flex_none().px_2().bg(c.surface).border_b_1().border_color(theme::border()).child(div().flex_1().child(tabs)), "view-tabs")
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
        ViewTab::Hex => views.hex.is_none(),
        ViewTab::Authoring => views.authoring.is_none(),
    };
    if !missing {
        return;
    }
    match t {
        ViewTab::Emulator => {}
        ViewTab::Instruments => {
            let v = cx.new(|cx| crate::instruments::Instruments::new(app.clone(), window, cx));
            v.update(cx, |v, _| v.docked = true);
            this.update(cx, |a, cx| {
                a.views.instruments = Some(v);
                cx.notify();
            });
        }
        ViewTab::Hex => {
            let v = cx.new(|cx| crate::hex_window::HexWindow::new(app.clone(), window, cx));
            this.update(cx, |a, cx| {
                a.views.hex = Some(v);
                cx.notify();
            });
        }
        ViewTab::Authoring => {
            let v = cx.new(|cx| crate::authoring_window::AuthoringWindow::new(app.clone(), window, cx));
            this.update(cx, |a, cx| {
                a.views.authoring = Some(v);
                cx.notify();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that brings in gpui's `test` attribute, which shadows the built-in one.
    use crate::app::ViewTab;

    #[test]
    fn every_tab_has_a_glossary_entry() {
        for t in ViewTab::ALL {
            assert!(!crate::glossary::text(t.key()).is_empty(), "{}", t.name());
        }
    }
}
