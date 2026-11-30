//! Routines tab: the routine library (built-ins and the user's own), an editor, Run / Stop, and
//! the running routine's log with a pass or fail for each check (`eec_emu::routine`).

use crate::app::{BannerKind, EecApp, Nav, move_sel};
use crate::routines::TEMPLATE;
use crate::theme;
use eec_emu::routine::{self, LogKind, RunStatus};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;

impl EecApp {
    pub(crate) fn render_routines(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let text = self.routine_editor.read(cx).value().to_string();
        let parsed = routine::parse(&text);
        let dirty = self.routine_sel.and_then(|i| self.library.entries.get(i)).is_none_or(|e| e.text != text);
        // The library scrolls when it is longer than the panel; the bar says there is more.
        let list = div().relative().w(px(190.)).flex_none().h_full().child(self.render_routine_list(cx)).vertical_scrollbar(&self.routine_list_scroll);
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_start()
            .gap_3()
            .px_2()
            .py_1()
            .child(list)
            .child(self.render_routine_editor(&parsed, dirty, window, cx))
            .child(self.render_routine_log(cx))
            .into_any_element()
    }

    fn render_routine_list(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (fg, sel_fg, sel_bg, hover_bg) = (t.c.text, t.c.on_selected, t.c.selected, t.c.hover);
        // While a routine runs the list is muted and does not take clicks or keys.
        let busy = self.routine_running();
        let mut list = v_flex()
            .id("routine-list")
            .key_context(crate::app::LIST_CONTEXT)
            .track_focus(&self.routine_list_focus)
            .track_scroll(&self.routine_list_scroll)
            .on_action(cx.listener(|this, _: &crate::app::ListPrev, window, cx| this.routine_nav(Nav::Prev, window, cx)))
            .on_action(cx.listener(|this, _: &crate::app::ListNext, window, cx| this.routine_nav(Nav::Next, window, cx)))
            .on_action(cx.listener(|this, _: &crate::app::ListFirst, window, cx| this.routine_nav(Nav::First, window, cx)))
            .on_action(cx.listener(|this, _: &crate::app::ListLast, window, cx| this.routine_nav(Nav::Last, window, cx)))
            .size_full()
            .overflow_y_scroll();
        let builtins = self.library.entries.iter().filter(|e| e.builtin()).count();
        // Every child keeps its height (`flex_none`): a library longer than the panel scrolls, where
        // flex's default shrink would squeeze each row and clip its name.
        list = list.child(theme::section_tip("Built-in", "routines-builtin", crate::glossary::text("routine.Built-in")).flex_none());
        let mut n = 1usize;
        let mut sel_child = None;
        for (i, e) in self.library.entries.iter().enumerate() {
            if i == builtins {
                list = list.child(theme::section_tip("Saved", "routines-saved", crate::glossary::text("routine.Saved")).flex_none());
                n += 1;
            }
            let selected = self.routine_sel == Some(i);
            if selected {
                sel_child = Some(n);
            }
            list = list.child(
                div()
                    .id(("routine", i))
                    .flex_none()
                    .px_1()
                    .h(px(theme::tok().row_ctrl))
                    .rounded(px(t.r))
                    .text_color(if busy { theme::muted() } else { fg.into() })
                    .whitespace_nowrap()
                    .overflow_hidden()
                    // Selected, busy or not, in the selected row's text colour (muted would vanish).
                    .when(selected, |d| theme::probe(d.bg(sel_bg).text_color(theme::row_text(t, sel_fg, true)), "@routine-sel"))
                    .when(!busy, |d| d.active(|s| s.bg(sel_bg)))
                    .when(!busy, |d| d.cursor_pointer().hover(|s| s.bg(hover_bg)))
                    .child(e.name.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if !this.routine_running() {
                            window.focus(&this.routine_list_focus, cx);
                            this.select_routine(Some(i), window, cx);
                        }
                    })),
            );
            n += 1;
        }
        if builtins == self.library.entries.len() {
            list = list.child(theme::section_tip("Saved", "routines-saved", crate::glossary::text("routine.Saved")).flex_none()).child(
                div().flex_none().text_size(px(theme::tok().t_note)).text_color(theme::muted()).child("None"),
            );
        }
        if let Some(ix) = sel_child.filter(|_| self.routine_reveal) {
            self.routine_list_scroll.scroll_to_item(ix);
        }
        self.routine_reveal = false;
        list
    }

    /// Moves the routine selection with an arrow key, Home or End (not while a routine runs).
    pub(crate) fn routine_nav(&mut self, nav: Nav, window: &mut Window, cx: &mut Context<Self>) {
        if self.routine_running() {
            return;
        }
        let order: Vec<usize> = (0..self.library.entries.len()).collect();
        let to = move_sel(&order, self.routine_sel, nav);
        if to != self.routine_sel {
            self.routine_reveal = true;
            self.select_routine(to, window, cx);
        }
    }

    fn render_routine_editor(&self, parsed: &Result<routine::Routine, routine::ParseError>, dirty: bool, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let busy = self.routine_running();
        let sel = self.routine_sel.and_then(|i| self.library.entries.get(i));
        let builtin = sel.is_none_or(|e| e.builtin());
        let title = match (sel, dirty) {
            (Some(e), false) => e.name.clone(),
            (Some(e), true) => format!("{} (edited)", e.name),
            (None, _) => "Untitled".into(),
        };
        let status = match parsed {
            Ok(r) => div()
                .id("routine-status")
                .tooltip(theme::gloss("routine.status"))
                .font_family(theme::mono())
                .text_color(muted)
                .child(format!("{} steps{}", r.steps.len(), if r.needs_engine() { ", Engine" } else { "" })),
            Err(e) => div().id("routine-status").text_color(theme::tok().c.error).child(e.to_string()),
        };
        let button = |id: &'static str, label: &'static str| Button::new(id).xsmall().label(label).tab_stop(false);
        v_flex()
            .flex_1()
            .min_w(px(300.))
            .h_full()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().whitespace_nowrap().overflow_hidden().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(if busy {
                        let stop = theme::button(button("routine-stop", "Stop").danger().on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.cancel_routine("Stopped");
                            this.refocus(window, cx);
                            cx.notify();
                        })), false);
                        theme::tipped("routine-stop-tip", stop, theme::gloss("routine.Stop")).into_any_element()
                    } else {
                        // The strategy's profile must allow the routine's steps, and the vehicle
                        // must be Engine for one that drives it.
                        let gate = match parsed {
                            Ok(r) if self.has_rom() => self.machine.routine_run_gate(r),
                            _ => Ok(()),
                        };
                        let run = theme::main_action(button("routine-run", "Run")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.run_routine(cx);
                                this.refocus(window, cx);
                                cx.notify();
                            })), parsed.is_ok() && self.has_rom() && gate.is_ok());
                        theme::tipped_about("routine-run-tip", run, crate::glossary::text("routine.Run"), gate.err())
                    })
                    .child(theme::tipped(
                        "routine-save-tip",
                        theme::button(button("routine-save", if builtin { "Save as" } else { "Save" })
                            .disabled(!dirty && !builtin)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.save_routine(window, cx))), false),
                        theme::gloss(if builtin { "routine.Save as" } else { "routine.Save" }),
                    ))
                    .child(theme::tipped("routine-new-tip", theme::button(button("routine-new", "New").disabled(busy).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.confirm_discard(window, cx, |this, window, cx| {
                            this.routine_sel = None;
                            this.routine_editor.update(cx, |t, cx| t.set_value(TEMPLATE, window, cx));
                            cx.notify();
                        });
                    })), false), theme::gloss("routine.New")))
                    .child(theme::tipped("routine-revert-tip", theme::button(button("routine-revert", "Revert").disabled(!dirty || busy || sel.is_none()).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            let sel = this.routine_sel;
                            this.select_routine(sel, window, cx);
                        },
                    )), false), theme::gloss("routine.Revert")))
                    .child(theme::tipped("routine-delete-tip", theme::button(button("routine-delete", "Delete").disabled(builtin || busy).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.delete_routine(window, cx);
                    })), false), theme::gloss("routine.Delete"))),
            )
            // The kit's input sets its own text size, so the size and font go on the Textarea
            // itself (its style is applied last).
            .child(theme::sunken(div().flex_1().min_h_0().child(Textarea::new(&self.routine_editor).xsmall().h_full().font_family(theme::mono()).text_size(px(theme::tok().t_ui)))))
            .child(status.text_size(px(theme::tok().t_note)).whitespace_nowrap().overflow_hidden())
    }

    fn render_routine_log(&self, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted();
        let c = theme::tok().c;
        let n = self.routine.as_ref().map_or(0, |r| r.log.len());
        let header = match &self.routine {
            None => div().id("routine-result"),
            Some(r) => {
                let state = match &r.status {
                    RunStatus::Running => format!("Step {}/{}", r.next.min(r.routine.steps.len()), r.routine.steps.len()),
                    RunStatus::Finished => "Finished".into(),
                    RunStatus::Aborted(why) => format!("Aborted: {why}"),
                };
                h_flex()
                    .id("routine-result")
                    .tooltip(theme::gloss("routine.result"))
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(r.routine.name.clone()))
                    .child(div().font_family(theme::mono()).text_color(c.ok).child(format!("{} passed", r.passed)))
                    .child(div().font_family(theme::mono()).text_color(if r.failed > 0 { c.error.into() } else { muted }).child(format!("{} failed", r.failed)))
                    .child(div().font_family(theme::mono()).text_color(muted).whitespace_nowrap().overflow_hidden().child(state))
            }
        };
        v_flex()
            .w(px(420.))
            .flex_none()
            .h_full()
            .gap_1()
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .bg(c.list)
                    .child(uniform_list("routine-log", n, cx.processor(Self::routine_log_rows)).track_scroll(&self.routine_log_scroll).size_full())
                    .vertical_scrollbar(&self.routine_log_scroll)
                    .children(theme::bevel(theme::Frame::Sunken)),
            )
    }

    fn routine_log_rows(&mut self, range: Range<usize>, _: &mut Window, _: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let muted = theme::muted();
        let c = theme::tok().c;
        let fg: Hsla = c.text.into();
        let Some(run) = self.routine.as_ref() else { return Vec::new() };
        range
            .filter_map(|i| {
                let l = run.log.get(i)?;
                let (mark, colour): (&str, Hsla) = match l.kind {
                    LogKind::Pass => ("✓", c.ok.into()),
                    LogKind::Fail => ("✗", c.error.into()),
                    LogKind::Info => (" ", muted),
                    LogKind::Step => (" ", fg),
                };
                let line = if l.line > 0 { format!("L{}", l.line) } else { String::new() };
                Some(
                    div()
                        .id(("routine-log", i))
                        .h(px(theme::tok().row))
                        .w_full()
                        .font_family(theme::mono())
                        .text_size(px(theme::tok().t_ui))
                        .whitespace_nowrap()
                        .text_color(colour)
                        .child(format!("{:>7.2} s {:>4} {mark} {}", l.t, line, l.text))
                        .tooltip(theme::gloss("routine.log")),
                )
            })
            .collect()
    }

    /// Puts library entry `i` (or nothing) in the editor, asking first if there are unsaved edits.
    pub(crate) fn select_routine(&mut self, i: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_discard(window, cx, move |this, window, cx| {
            let text = i.and_then(|i| this.library.entries.get(i)).map_or(String::new(), |e| e.text.clone());
            this.routine_sel = i;
            this.routine_editor.update(cx, |t, cx| t.set_value(text, window, cx));
            cx.notify();
        });
    }

    /// Whether the editor holds edits that are not saved.
    fn editor_unsaved(&self, cx: &App) -> bool {
        let text = self.routine_editor.read(cx).value().to_string();
        match self.routine_sel.and_then(|i| self.library.entries.get(i)).map(|e| e.text.as_str()) {
            Some(s) => s != text,
            None => text != TEMPLATE && !text.trim().is_empty(),
        }
    }

    /// Runs the built-in routine `file` (Run KOEO, Run KOER) and shows its log; the editor shows
    /// it too, unless it holds unsaved edits (they are kept, with no prompt). Does nothing while a
    /// routine runs or while Run is disabled for it.
    pub(crate) fn run_builtin(&mut self, file: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((i, text)) = crate::routines::builtin_file(file) else { return };
        let Ok(r) = routine::parse(text) else { return };
        if self.routine_running() || !self.start_routine(r) {
            return;
        }
        if !self.editor_unsaved(cx) {
            self.routine_sel = Some(i);
            self.routine_editor.update(cx, |t, cx| t.set_value(text, window, cx));
        }
        self.select_tab(crate::app::BottomTab::Routines);
    }

    /// Runs `then` now if the editor has no unsaved edits, otherwise after the user agrees to
    /// discard them.
    fn confirm_discard(&mut self, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static) {
        if !self.editor_unsaved(cx) {
            then(self, window, cx);
            return;
        }
        let answer = window.prompt(PromptLevel::Warning, "Discard changes?", None, &["Discard", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| then(this, window, cx));
            }
        })
        .detach();
    }

    fn save_routine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.routine_editor.read(cx).value().to_string();
        match self.library.save(self.routine_sel, &text) {
            Ok(i) => {
                self.routine_sel = Some(i);
                let file = self.library.entries[i].path.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                self.toast(BannerKind::Info, format!("Saved {file}"));
            }
            Err(e) => self.toast(BannerKind::Error, e),
        }
        self.show_toasts(window, cx);
        self.refocus(window, cx);
        cx.notify();
    }

    fn delete_routine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.routine_sel else { return };
        let Some(name) = self.library.entries.get(i).filter(|e| !e.builtin()).map(|e| e.name.clone()) else { return };
        let answer = window.prompt(PromptLevel::Warning, &format!("Delete \"{name}\"?"), None, &["Delete", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    match this.library.delete(i) {
                        Ok(()) => {
                            let text = this.library.entries[0].text.clone();
                            this.routine_sel = Some(0);
                            this.routine_editor.update(cx, |t, cx| t.set_value(text, window, cx));
                        }
                        Err(e) => this.toast(BannerKind::Error, e),
                    }
                    this.show_toasts(window, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
