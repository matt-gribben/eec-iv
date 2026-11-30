//! File > Save and Save As… (`docs/plans/constants-editor.md` CE2, §7): the questions a save
//! asks, the file picker, and the unsaved state (the title, the Edits tab's count, and the
//! question before Open ROM…, Close window and Quit). The bytes, the checksum fix and the rebase
//! are the session's (`save_image`); this file only asks and reports.

use super::*;
use eec_emu::session::SaveCheck;

/// What waits on the unsaved edits: it goes ahead once they are saved or discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leave {
    /// Open ROM…: the file picker.
    Open,
    /// The main window closes (the app quits with it).
    Close,
    Quit,
}

/// The main window and its app, for the app-wide Quit to ask first.
pub(crate) struct MainApp {
    pub(crate) window: AnyWindowHandle,
    pub(crate) app: WeakEntity<EecApp>,
}

impl Global for MainApp {}

/// Quit (the app menu, Cmd-Q): asks first when the image has unsaved edits.
pub fn quit(cx: &mut App) {
    let main = cx.try_global::<MainApp>().map(|m| (m.window, m.app.clone()));
    if let Some((window, app)) = main
        && app.upgrade().is_some_and(|a| a.read(cx).unsaved_now())
        && window.update(cx, |_, window, cx| app.update(cx, |a, cx| a.leave(Leave::Quit, window, cx))).is_ok()
    {
        return;
    }
    set_quitting();
    cx.quit();
}

/// The checksum part of a save's questions: whether to fix it, and what to say.
struct ChecksumPlan {
    fix: bool,
    /// The sum changes and no word is named to fix it: the user is warned first.
    warn: bool,
    note: Option<String>,
}

fn checksum_plan(c: &SaveCheck) -> ChecksumPlan {
    match (&c.checksum, c.sum_changed(), &c.fix) {
        (None, _, _) | (Some(_), false, _) => ChecksumPlan { fix: false, warn: false, note: None },
        (Some(_), true, Some(f)) => ChecksumPlan { fix: true, warn: false, note: Some(format!("The checksum is balanced at {}, the word the strategy's definition names for it.", f.at)) },
        (Some(_), true, None) => ChecksumPlan { fix: false, warn: true, note: None },
    }
}

/// The question's detail: the stock-image note and the checksum note.
fn question_detail(c: &SaveCheck, plan: &ChecksumPlan) -> Option<String> {
    let member = c.member.as_ref().map(|_| "The file open now is a known stock image.".to_string());
    let lines: Vec<String> = member.into_iter().chain(plan.note.clone()).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl EecApp {
    /// Whether the image differs from its file, cached on the edit version (read every frame).
    pub(crate) fn unsaved_now(&self) -> bool {
        self.edit_marks.get().is_some_and(|(_, unsaved, _)| unsaved)
    }

    /// The net change count for the Edits tab, cached as [`EecApp::unsaved_now`] is.
    pub(crate) fn net_count(&self) -> usize {
        self.edit_marks.get().map_or(0, |(_, _, n)| n)
    }

    /// Reads the unsaved state again when the edits or the image changed.
    pub(crate) fn refresh_edit_marks(&self) {
        let v = self.machine.edit_version();
        if self.edit_marks.get().is_some_and(|(at, _, _)| at == v) {
            return;
        }
        let unsaved = self.machine.unsaved();
        let n = if unsaved { self.machine.net_changes().len() } else { 0 };
        self.edit_marks.set(Some((v, unsaved, n)));
    }

    /// File > Save (`as_new` false) and Save As… (`as_new`): the questions, then the save, then
    /// `then` once it is saved.
    pub(crate) fn save(&mut self, as_new: bool, then: Option<Leave>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(check) = self.machine.save_check() else { return };
        if !as_new && !check.unsaved && then.is_none() {
            return;
        }
        let plan = checksum_plan(&check);
        let loaded = self.machine.rom().and_then(|r| r.path.clone());
        let name = self.machine.rom().map_or_else(String::new, |r| r.name.clone());
        let dir = loaded.as_deref().and_then(Path::parent).map_or_else(|| std::env::current_dir().unwrap_or_default(), Path::to_path_buf);
        let warning = plan.warn.then(|| {
            window.prompt(
                PromptLevel::Warning,
                "The saved file will fail its own ROM check",
                Some("The edits change the checksum, and the strategy's definition names no word to balance it with. The ECU's ROM test fails on this file."),
                &["Save Anyway", "Cancel"],
                cx,
            )
        });
        let fix = plan.fix;
        let detail = question_detail(&check, &plan);
        cx.spawn_in(window, async move |this, cx| {
            if let Some(w) = warning
                && w.await != Ok(0)
            {
                return;
            }
            // Save asks first: a new file (the default), or over the file open now.
            let over = match (as_new, &loaded) {
                (false, Some(path)) => {
                    let Ok(answer) = this.update_in(cx, |_, window, cx| window.prompt(PromptLevel::Info, "Save the edits as a new file?", detail.as_deref(), &["New File", "Overwrite", "Cancel"], cx)) else { return };
                    match answer.await {
                        Ok(0) => None,
                        Ok(1) => Some(path.clone()),
                        _ => return,
                    }
                }
                _ => None,
            };
            let path = match over {
                Some(p) => p,
                None => {
                    let Ok(rx) = this.update(cx, |_, cx| cx.prompt_for_new_path(&dir, Some(&name))) else { return };
                    match rx.await {
                        Ok(Ok(Some(p))) => p,
                        _ => return,
                    }
                }
            };
            let _ = this.update_in(cx, |this, window, cx| {
                if this.write_save(&path, fix) {
                    if let Some(l) = then {
                        this.go(l, window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes the image to `path` (the checksum fixed first when `fix`): a toast when saved, the
    /// refusal as a banner. Whether it saved.
    pub(crate) fn write_save(&mut self, path: &Path, fix: bool) -> bool {
        match self.machine.save_image(path, fix) {
            Ok(fixed) => {
                let text = match fixed {
                    Some(at) => format!("Saved {}, checksum balanced at {at}", file_name(path)),
                    None => format!("Saved {}", file_name(path)),
                };
                self.toast(BannerKind::Info, text);
                true
            }
            Err(e) => {
                self.set_banner_detail(BannerKind::Error, e, display_path(path));
                false
            }
        }
    }

    /// Before `leave`: with unsaved edits, asks Save, Discard or Cancel; otherwise goes ahead.
    pub(crate) fn leave(&mut self, leave: Leave, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_edit_marks();
        if !self.unsaved_now() || self.discarded {
            self.go(leave, window, cx);
            return;
        }
        let name = self.machine.rom().map_or_else(String::new, |r| r.name.clone());
        let answer = window.prompt(PromptLevel::Warning, &format!("Save the edits to {name}?"), Some("They are lost if they are not saved."), &["Save", "Discard", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            let a = answer.await;
            let _ = this.update_in(cx, |this, window, cx| match a {
                Ok(0) => this.save(false, Some(leave), window, cx),
                Ok(1) => {
                    this.discarded = leave != Leave::Open;
                    this.go(leave, window, cx);
                }
                _ => {}
            });
        })
        .detach();
    }

    /// Does what waited on the unsaved edits.
    fn go(&mut self, leave: Leave, window: &mut Window, cx: &mut Context<Self>) {
        match leave {
            Leave::Open => self.open_rom_picker(cx),
            Leave::Close => {
                self.discarded = true;
                window.remove_window();
            }
            Leave::Quit => {
                set_quitting();
                cx.quit();
            }
        }
    }

    /// The main window's close button: asks first with unsaved edits (and keeps the window).
    pub(crate) fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.refresh_edit_marks();
        if !self.unsaved_now() || self.discarded || quitting() {
            return true;
        }
        self.leave(Leave::Close, window, cx);
        false
    }
}
