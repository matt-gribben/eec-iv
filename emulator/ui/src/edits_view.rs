//! The Edits tab (`docs/plans/constants-editor.md` CE1): the tune as it stands, every run of bytes
//! that differs from the image as loaded, named by what owns it, with each changed value before and
//! after; Revert on a row or on all, and Undo. Read from `Session::net_changes`; every change goes
//! through the session's `revert_cal` and `undo_edits`.

use crate::app::EecApp;
use crate::glossary;
use crate::theme;
use eec_emu::caledit::{CalTarget, NetChange};
use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(200);

pub(crate) struct EditsView {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    rows: Vec<NetChange>,
    version: Option<(u64, (usize, u32, usize))>,
    message: Option<(bool, String)>,
    scroll: ScrollHandle,
    _refresh: Task<()>,
}

/// A value for a readout: every digit it has, at most 6 decimals.
fn exact(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Bytes as hex pairs.
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

/// Where in an entry a changed value is: its element, cell or point.
fn place(t: &CalTarget) -> String {
    match t {
        CalTarget::Scalar { index, .. } if *index > 0 => format!("[{index}]"),
        CalTarget::TableCell { row, col, .. } => format!("row {row}, col {col}"),
        CalTarget::CurvePoint { point, axis, .. } => format!("point {point} {}", if *axis == eec_emu::caledit::CurveAxis::X { "X" } else { "Y" }),
        _ => String::new(),
    }
}

impl EditsView {
    pub(crate) fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> EditsView {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<EditsView>, cx: &mut AsyncWindowContext| loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        EditsView { app, focus: cx.focus_handle(), rows: Vec::new(), version: None, message: None, scroll: ScrollHandle::new(), _refresh: refresh }
    }

    fn refresh_rows(&mut self, cx: &App) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let v = m.edit_version();
        if self.version != Some(v) {
            self.rows = m.net_changes();
            self.version = Some(v);
        }
    }

    /// Reverts the runs `targets` name, as one action.
    pub(crate) fn revert(&mut self, targets: Vec<CalTarget>, cx: &mut Context<Self>) {
        let r = self.app.update(cx, |a, cx| {
            let r = a.machine.revert_cal(targets);
            cx.notify();
            r
        });
        self.after(r.unwrap_or_else(|_| Err("the app has closed".into())), "Reverted", cx);
    }

    /// Reverts every change, as one action.
    pub(crate) fn revert_all(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<CalTarget> = self.rows.iter().flat_map(NetChange::revert_targets).collect();
        if !targets.is_empty() {
            self.revert(targets, cx);
        }
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let r = self.app.update(cx, |a, cx| {
            let r = a.machine.undo_edits(Some(1));
            cx.notify();
            r
        });
        self.after(r.unwrap_or_else(|_| Err("the app has closed".into())), "Undone", cx);
    }

    fn after(&mut self, r: Result<eec_emu::session::Value, String>, done: &str, cx: &mut Context<Self>) {
        self.version = None;
        self.refresh_rows(cx);
        self.message = Some(match r {
            Ok(_) => (false, done.to_string()),
            Err(e) => (true, e),
        });
        cx.notify();
    }

    /// The rows shown (the shots harness counts them).
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn rows(&self) -> &[NetChange] {
        &self.rows
    }
}

impl Render for EditsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_rows(cx);
        let t = theme::tok();
        let muted = theme::muted();
        let n = self.rows.len();
        let header = h_flex()
            .flex_none()
            .gap_2()
            .px_2()
            .py(px(t.header_py))
            .bg(t.c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(div().flex_1().child(match n {
                0 => "No changes from the image as loaded".to_string(),
                1 => "1 change from the image as loaded".to_string(),
                n => format!("{n} changes from the image as loaded"),
            }))
            .children(self.message.as_ref().map(|(refused, text)| div().text_size(px(t.t_note)).text_color(if *refused { t.c.error.into() } else { muted }).child(text.clone())))
            .child(theme::tipped(
                "edits-undo-tip",
                theme::button(Button::new("edits-undo").xsmall().label("Undo").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx))), false),
                theme::tip(glossary::text("cal.Undo")),
            ))
            .child(theme::tipped(
                "edits-revert-all-tip",
                theme::button(Button::new("edits-revert-all").xsmall().label("Revert all").tab_stop(false).disabled(n == 0).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.revert_all(cx))), false),
                theme::tip(glossary::text("cal.Revert all")),
            ));
        let mut list = v_flex().id("edits-list").track_scroll(&self.scroll).overflow_y_scroll().flex_1().min_h_0().p_2().gap_2();
        for (i, r) in self.rows.iter().enumerate() {
            let title = r.name.clone().or_else(|| r.entry.clone()).unwrap_or_else(|| format!("{} bytes", r.kind.unwrap_or("data")));
            let targets = r.revert_targets();
            let mut body = v_flex().gap(px(2.)).font_family(theme::mono());
            if r.values.is_empty() {
                body = body.child(format!("{}  →  {}", hex(&r.old), hex(&r.new)));
            } else {
                for v in &r.values {
                    let at = place(&v.target);
                    body = body.child(if at.is_empty() { format!("{}  →  {}", exact(v.was), exact(v.value)) } else { format!("{at:<18} {}  →  {}", exact(v.was), exact(v.value)) });
                }
            }
            list = list.child(
                h_flex()
                    .id(("edit", i))
                    .flex_none()
                    .items_start()
                    .gap_3()
                    .p_2()
                    .rounded(px(t.r))
                    .bg(t.c.list)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(h_flex().gap_2().child(div().font_weight(FontWeight::SEMIBOLD).child(title)).child(div().text_color(muted).font_family(theme::mono()).child(format!("{}  {} bytes", r.at, r.old.len()))))
                            .child(body),
                    )
                    .child(theme::button(
                        Button::new(("edit-revert", i)).xsmall().label("Revert").tab_stop(false).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.revert(targets.clone(), cx))),
                        false,
                    )),
            );
        }
        v_flex()
            .id("edits")
            .track_focus(&self.focus)
            .size_full()
            .bg(t.c.bg)
            .text_color(t.c.text)
            .text_size(px(t.t_ui))
            .child(theme::probe(header, "edits-header"))
            .child(theme::probe(list, "edits-list"))
    }
}
