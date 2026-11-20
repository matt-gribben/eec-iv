//! Routines tab: the routine library (built-ins and the user's own), an editor, Run / Stop, and
//! the running routine's log with a pass or fail for each check (`eec_emu::routine`).

use crate::app::{BannerKind, EecApp};
use crate::routines::TEMPLATE;
use crate::theme::{self, MONO, ROW_H};
use eec_emu::routine::{self, LogKind, RunStatus};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::ops::Range;

/// Height of the bottom panel on this tab (the editor needs more room than the logs).
pub const HEIGHT: f32 = 360.0;

impl EecApp {
    pub(crate) fn render_routines(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let text = self.routine_editor.read(cx).value().to_string();
        let parsed = routine::parse(&text);
        let dirty = self.routine_sel.and_then(|i| self.library.entries.get(i)).is_none_or(|e| e.text != text);
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_start()
            .gap_3()
            .px_2()
            .py_1()
            .child(self.render_routine_list(cx))
            .child(self.render_routine_editor(&parsed, dirty, window, cx))
            .child(self.render_routine_log(cx))
            .into_any_element()
    }

    fn render_routine_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let fg = cx.theme().foreground;
        let sel_bg = cx.theme().accent;
        let busy = self.routine_running();
        let mut list = v_flex().id("routine-list").w(px(190.)).flex_none().h_full().overflow_y_scroll();
        let builtins = self.library.entries.iter().filter(|e| e.builtin()).count();
        list = list.child(theme::section("Built-in", cx));
        for (i, e) in self.library.entries.iter().enumerate() {
            if i == builtins {
                list = list.child(theme::section("Saved", cx));
            }
            let selected = self.routine_sel == Some(i);
            list = list.child(
                div()
                    .id(("routine", i))
                    .px_1()
                    .h(px(ROW_H + 2.))
                    .rounded(px(3.))
                    .text_color(fg)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .when(selected, |d| d.bg(sel_bg))
                    .when(!busy, |d| d.cursor_pointer().hover(|s| s.bg(sel_bg)))
                    .child(e.name.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if !this.routine_running() {
                            this.select_routine(Some(i), window, cx);
                        }
                    })),
            );
        }
        if builtins == self.library.entries.len() {
            list = list.child(theme::section("Saved", cx)).child(
                div().text_size(px(theme::T_NOTE)).text_color(theme::muted(cx)).child("none yet: edit a routine and Save"),
            );
        }
        list
    }

    fn render_routine_editor(&self, parsed: &Result<routine::Routine, routine::ParseError>, dirty: bool, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted(cx);
        let busy = self.routine_running();
        let sel = self.routine_sel.and_then(|i| self.library.entries.get(i));
        let builtin = sel.is_none_or(|e| e.builtin());
        let title = match (sel, dirty) {
            (Some(e), false) => e.name.clone(),
            (Some(e), true) => format!("{} (edited)", e.name),
            (None, _) => "New routine (not saved)".into(),
        };
        let status = match parsed {
            Ok(r) => div()
                .text_color(muted)
                .child(format!("{} steps{}", r.steps.len(), if r.needs_engine() { ", drives the engine simulator" } else { "" })),
            Err(e) => div().text_color(rgb(theme::BP_RED)).child(e.to_string()),
        };
        let button = |id: &'static str, label: &'static str| Button::new(id).small().label(label).tab_stop(false);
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
                        button("routine-stop", "Stop").danger().on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.cancel_routine("stopped by the user");
                            this.refocus(window, cx);
                            cx.notify();
                        }))
                    } else {
                        // The strategy's profile must allow the routine's steps, and the vehicle
                        // must be Engine for one that drives it.
                        let gate = match parsed {
                            Ok(r) if self.has_rom() => self.machine.routine_run_gate(r),
                            _ => Ok(()),
                        };
                        button("routine-run", "Run")
                            .primary()
                            .when_some(gate.err(), |b, tip| b.tooltip(tip))
                            .disabled(parsed.is_err() || !self.has_rom() || gate.is_err())
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.run_routine(cx);
                                this.refocus(window, cx);
                                cx.notify();
                            }))
                    })
                    .child(
                        button("routine-save", "Save")
                            .tooltip(if builtin { "Save as a new routine of your own" } else { "Save over this routine" })
                            .disabled(!dirty && !builtin)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.save_routine(window, cx))),
                    )
                    .child(button("routine-new", "New").disabled(busy).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.confirm_discard(window, cx, |this, window, cx| {
                            this.routine_sel = None;
                            this.routine_editor.update(cx, |t, cx| t.set_value(TEMPLATE, window, cx));
                            cx.notify();
                        });
                    })))
                    .child(button("routine-revert", "Revert").disabled(!dirty || busy || sel.is_none()).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| {
                            let sel = this.routine_sel;
                            this.select_routine(sel, window, cx);
                        },
                    )))
                    .child(button("routine-delete", "Delete").disabled(builtin || busy).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.delete_routine(window, cx);
                    }))),
            )
            .child(div().flex_1().min_h_0().font_family(MONO).text_size(px(theme::T_UI)).child(Textarea::new(&self.routine_editor).h_full()))
            .child(status.text_size(px(theme::T_NOTE)).whitespace_nowrap().overflow_hidden())
    }

    fn render_routine_log(&self, cx: &mut Context<Self>) -> Div {
        let muted = theme::muted(cx);
        let n = self.routine.as_ref().map_or(0, |r| r.log.len());
        let header = match &self.routine {
            None => div().text_color(muted).child("Run a routine to see its steps and checks here."),
            Some(r) => {
                let state = match &r.status {
                    RunStatus::Running => format!("running, step {} of {} (line {})", r.next.min(r.routine.steps.len()), r.routine.steps.len(), r.current_line),
                    RunStatus::Finished => "finished".into(),
                    RunStatus::Aborted(why) => format!("ended early: {why}"),
                };
                h_flex()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(r.routine.name.clone()))
                    .child(div().text_color(rgb(theme::LAMP_ON)).child(format!("{} passed", r.passed)))
                    .child(div().text_color(if r.failed > 0 { rgb(theme::BP_RED).into() } else { muted }).child(format!("{} failed", r.failed)))
                    .child(div().text_color(muted).whitespace_nowrap().overflow_hidden().child(state))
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
                    .child(uniform_list("routine-log", n, cx.processor(Self::routine_log_rows)).track_scroll(&self.routine_log_scroll).size_full())
                    .vertical_scrollbar(&self.routine_log_scroll),
            )
    }

    fn routine_log_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let muted = theme::muted(cx);
        let fg = cx.theme().foreground;
        let Some(run) = self.routine.as_ref() else { return Vec::new() };
        range
            .filter_map(|i| {
                let l = run.log.get(i)?;
                let (mark, colour): (&str, Hsla) = match l.kind {
                    LogKind::Pass => ("✓", rgb(theme::LAMP_ON).into()),
                    LogKind::Fail => ("✗", rgb(theme::BP_RED).into()),
                    LogKind::Info => ("·", muted),
                    LogKind::Step => (" ", fg),
                };
                let line = if l.line > 0 { format!("L{}", l.line) } else { String::new() };
                Some(
                    div()
                        .id(("routine-log", i))
                        .h(px(ROW_H))
                        .w_full()
                        .font_family(MONO)
                        .text_size(px(theme::T_UI))
                        .whitespace_nowrap()
                        .text_color(colour)
                        .child(format!("{:>7.2}s {:>4} {mark} {}", l.t, line, l.text)),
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

    /// Runs `then` now if the editor has no unsaved edits, otherwise after the user agrees to
    /// discard them.
    fn confirm_discard(&mut self, window: &mut Window, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static) {
        let text = self.routine_editor.read(cx).value().to_string();
        let saved = self.routine_sel.and_then(|i| self.library.entries.get(i)).map(|e| e.text.as_str());
        let unsaved = match saved {
            Some(s) => s != text,
            None => text != TEMPLATE && !text.trim().is_empty(),
        };
        if !unsaved {
            then(self, window, cx);
            return;
        }
        let answer = window.prompt(PromptLevel::Warning, "Discard your changes to this routine?", None, &["Discard", "Cancel"], cx);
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
                let was = self.routine_sel;
                self.routine_sel = Some(i);
                if was != Some(i) {
                    let path = self.library.entries[i].path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                    self.set_banner(BannerKind::Info, format!("Saved as {path}"));
                }
            }
            Err(e) => self.set_banner(BannerKind::Error, e),
        }
        self.refocus(window, cx);
        cx.notify();
    }

    fn delete_routine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.routine_sel else { return };
        let Some(name) = self.library.entries.get(i).filter(|e| !e.builtin()).map(|e| e.name.clone()) else { return };
        let answer = window.prompt(PromptLevel::Warning, &format!("Delete the routine \"{name}\"?"), Some("Its file is removed."), &["Delete", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    match this.library.delete(i) {
                        Ok(()) => {
                            let text = this.library.entries[0].text.clone();
                            this.routine_sel = Some(0);
                            this.routine_editor.update(cx, |t, cx| t.set_value(text, window, cx));
                        }
                        Err(e) => this.set_banner(BannerKind::Error, e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
