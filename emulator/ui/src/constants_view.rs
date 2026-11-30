//! The Constants tab (`docs/plans/constants-editor.md` CE1): every scalar and flag of the
//! strategy's verified definition, each with its value now, and an editor for the one selected.
//! Every edit goes through the session's `set_cal`, `revert_cal` and `undo_edits`
//! (`eec_emu::caledit`): this view computes no bytes. A value is shown as the image's bytes give
//! it (under a host patch, the image's own byte), so what is shown is what is stored.

use crate::app::EecApp;
use crate::glossary;
use crate::theme;
use eec_emu::caledit::{CalEditError, CalTarget, CalValue, ConstantRow, Store};
use eec_emu::tables::Width;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

/// How often the view looks for a changed image (an edit made elsewhere, a reload).
const REFRESH: Duration = Duration::from_millis(200);

/// What a user chose here, carried when the tab moves to another window (workspace-tabs.md W2).
#[derive(Clone)]
pub(crate) struct ConstantsState {
    sel: Option<String>,
    filter: String,
}

pub(crate) struct ConstantsView {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    rows: Vec<ConstantRow>,
    /// The machine's edit version the rows were read at.
    version: Option<(u64, eec_emu::session::EditVersion)>,
    /// The selected row, by [`row_key`].
    sel: Option<String>,
    filter: Entity<InputState>,
    value: Entity<InputState>,
    /// The last edit's outcome: whether it was refused, and what to say.
    message: Option<(bool, String)>,
    list_scroll: ScrollHandle,
    /// Scroll the selected row into view on the next draw (a selection made elsewhere).
    reveal: bool,
    _subs: Vec<Subscription>,
    _refresh: Task<()>,
}

/// A row's key: its entry, and its element for an array (`scalar.knock#3`).
fn row_key(r: &ConstantRow) -> String {
    format!("{}#{}", r.entry, r.index.unwrap_or(0))
}

/// A value for a field or a readout: every digit it has, at most 6 decimals.
fn exact(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A readout: the value and its unit.
fn with_unit(v: Option<f64>, unit: &str) -> String {
    match v {
        Some(v) if unit.is_empty() => exact(v),
        Some(v) => format!("{} {unit}", exact(v)),
        None => theme::NO_VALUE.to_string(),
    }
}

/// What the value field holds as a value: `0x1F` or `#31` is the stored number itself (raw),
/// anything else a number in the row's units.
pub(crate) fn parse_entry(text: &str) -> Result<CalValue, &'static str> {
    let t = text.trim();
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return i64::from_str_radix(h, 16).map(CalValue::Raw).map_err(|_| "not a hex number");
    }
    if let Some(d) = t.strip_prefix('#') {
        return d.trim().parse::<i64>().map(CalValue::Raw).map_err(|_| "not a whole number after #");
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).map(CalValue::Eng).ok_or("not a number")
}

/// How a row's bytes hold its value, in words.
fn storage(r: &ConstantRow) -> String {
    match r.store {
        Some(Store::Number { width, signed, scale }) => {
            let w = if width == Width::Word { "word" } else { "byte" };
            let s = if signed { ", signed" } else { "" };
            if scale == 1.0 { format!("{w}{s}") } else { format!("{w}{s}, x{}", exact(scale)) }
        }
        Some(Store::Bit(b)) => format!("bit {b}"),
        Some(Store::Bytes) | None => "fixed value, no address".into(),
    }
}

/// Why a row cannot be edited here, in words.
fn lock_text(e: &CalEditError) -> String {
    match e {
        CalEditError::Code { .. } => "Inside the code: not editable here".into(),
        CalEditError::NoAddress { .. } => "A fixed value in the code, with no address of its own".into(),
        CalEditError::DefinitionWithheld => "The definition does not hold for this image".into(),
        other => other.to_string(),
    }
}

impl ConstantsView {
    pub(crate) fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> ConstantsView {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter"));
        let value = cx.new(|cx| InputState::new(window, cx).placeholder("Value"));
        let subs = vec![
            cx.subscribe_in(&filter, window, |_: &mut ConstantsView, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&value, window, |this: &mut ConstantsView, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.apply(window, cx);
                }
            }),
        ];
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<ConstantsView>, cx: &mut AsyncWindowContext| loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        ConstantsView { app, focus: cx.focus_handle(), rows: Vec::new(), version: None, sel: None, filter, value, message: None, list_scroll: ScrollHandle::new(), reveal: false, _subs: subs, _refresh: refresh }
    }

    pub(crate) fn save_state(&self, cx: &App) -> ConstantsState {
        ConstantsState { sel: self.sel.clone(), filter: self.filter.read(cx).value().to_string() }
    }

    pub(crate) fn restore_state(&mut self, s: ConstantsState, window: &mut Window, cx: &mut Context<Self>) {
        self.sel = s.sel;
        self.filter.update(cx, |f, cx| f.set_value(s.filter, window, cx));
        self.version = None;
        self.reveal = true;
    }

    /// Reads the rows again when the image's bytes may have changed.
    fn refresh_rows(&mut self, cx: &App) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let v = m.edit_version();
        if self.version != Some(v) {
            self.rows = m.constants();
            self.version = Some(v);
        }
    }

    fn selected(&self) -> Option<&ConstantRow> {
        self.sel.as_ref().and_then(|k| self.rows.iter().find(|r| row_key(r) == *k))
    }

    /// Selects row `key` and puts its value in the field.
    pub(crate) fn select(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.rows.iter().find(|r| row_key(r) == key).and_then(|r| r.value).map(exact).unwrap_or_default();
        self.sel = Some(key);
        self.message = None;
        self.reveal = true;
        self.value.update(cx, |v, cx| v.set_value(text, window, cx));
        cx.notify();
    }

    /// Harness: types `text` into the value field.
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn type_value(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.value.update(cx, |v, cx| v.set_value(text.to_string(), window, cx));
    }

    /// Harness: the rows as read.
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn rows(&self) -> &[ConstantRow] {
        &self.rows
    }

    /// Stores what the field holds in the selected constant.
    pub(crate) fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.selected().map(|r| r.target.clone()) else { return };
        let text = self.value.read(cx).value().to_string();
        let value = match parse_entry(&text) {
            Ok(v) => v,
            Err(why) => {
                self.message = Some((true, format!("\"{}\" is {why}", text.trim())));
                cx.notify();
                return;
            }
        };
        self.edit(target, value, window, cx);
    }

    /// Sets a flag row on or off.
    fn set_flag(&mut self, target: CalTarget, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(target, CalValue::Raw(i64::from(on)), window, cx);
    }

    fn edit(&mut self, target: CalTarget, value: CalValue, window: &mut Window, cx: &mut Context<Self>) {
        let r = self.app.update(cx, |a, cx| {
            let r = a.machine.set_cal(vec![(target, value)]);
            cx.notify();
            r
        });
        self.after(r.unwrap_or_else(|_| Err("the app has closed".into())), "Stored", window, cx);
    }

    /// Writes the selected constant's bytes as loaded back.
    fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.selected().map(|r| r.target.clone()) else { return };
        let r = self.app.update(cx, |a, cx| {
            let r = a.machine.revert_cal(vec![target]);
            cx.notify();
            r
        });
        self.after(r.unwrap_or_else(|_| Err("the app has closed".into())), "Reverted", window, cx);
    }

    /// Undoes the last edit action, wherever it was made.
    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let r = self.app.update(cx, |a, cx| {
            let r = a.machine.undo_edits(Some(1));
            cx.notify();
            r
        });
        self.after(r.unwrap_or_else(|_| Err("the app has closed".into())), "Undone", window, cx);
    }

    /// After an edit: the rows again, the field showing the value now stored, and what happened.
    fn after(&mut self, r: Result<eec_emu::session::Value, String>, done: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.version = None;
        self.refresh_rows(cx);
        self.message = Some(match r {
            Ok(_) => (false, done.to_string()),
            Err(e) => (true, e),
        });
        if let Some(text) = self.selected().and_then(|r| r.value).map(exact) {
            self.value.update(cx, |v, cx| v.set_value(text, window, cx));
        }
        cx.notify();
    }

    fn render_list(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let needle = self.filter.read(cx).value().to_lowercase();
        let mut list = v_flex().id("constants-list").track_scroll(&self.list_scroll).overflow_y_scroll().flex_1().min_h_0().gap(px(1.));
        for (n, r) in self.rows.iter().filter(|r| needle.is_empty() || r.name.to_lowercase().contains(&needle) || r.entry.to_lowercase().contains(&needle)).enumerate() {
            let key = row_key(r);
            let selected = self.sel.as_deref() == Some(key.as_str());
            if selected && self.reveal {
                self.list_scroll.scroll_to_item(n);
            }
            let changed = r.was.is_some();
            let value = with_unit(r.value, &r.unit);
            let row = h_flex()
                .id(SharedString::from(format!("const-{key}")))
                .flex_none()
                .h(px(t.row_ctrl))
                .px_1()
                .gap_2()
                .rounded(px(t.r))
                .cursor_pointer()
                .when(r.locked.is_some(), |d| d.text_color(theme::muted()))
                .when(selected, |d| d.bg(t.c.selected).text_color(t.c.on_selected))
                .when(!selected, |d| d.hover(|s| s.bg(t.c.hover)))
                // The changed mark: a value no longer as loaded (a lit dot; none for the others).
                .child(if changed { theme::lamp_dot(true, theme::DOT, theme::Role::Warn, false) } else { div().flex_none().w(px(theme::DOT)) })
                .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(r.name.clone()))
                .when(r.host_patched, |d| d.child(div().flex_none().text_size(px(t.t_note)).text_color(theme::muted()).child("patched")))
                .child(div().flex_none().font_family(theme::mono()).child(value))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.select(key.clone(), window, cx)));
            list = list.child(row);
        }
        self.reveal = false;
        list
    }

    fn render_detail(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = theme::muted();
        let Some(r) = self.selected() else {
            return v_flex().p_3().text_color(muted).child("Select a constant");
        };
        let line = |label: &'static str, value: String| h_flex().gap_2().child(div().w(px(96.)).flex_none().text_color(muted).child(label)).child(div().font_family(theme::mono()).child(value));
        let at = r.at.map_or_else(|| theme::NO_VALUE.to_string(), |a| a.to_string());
        let mut pane = v_flex()
            .id("const-detail")
            .p_3()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(r.name.clone()))
            .child(line("Entry", r.entry.clone()))
            .child(line("Address", at))
            .child(line("Stored as", storage(r)))
            .child(line("Now", with_unit(r.value, &r.unit)));
        if let Some(w) = r.was {
            pane = pane.child(line("In the file", with_unit(Some(w), &r.unit)));
        }
        if let Some(v) = r.reference {
            pane = pane.child(line("Reference", with_unit(Some(v), &r.unit)));
        }
        if r.host_patched {
            pane = pane.child(div().text_size(px(t.t_note)).text_color(muted).child("A host route patches this byte on the bus: the ECU sees the patch, this is the image's own byte."));
        }
        let editor = match (&r.locked, r.store) {
            (Some(e), _) => div().text_color(muted).child(lock_text(e)).into_any_element(),
            (None, Some(Store::Bit(_))) => {
                let (target, on) = (r.target.clone(), r.value == Some(1.0));
                Checkbox::new("const-flag")
                    .xsmall()
                    .tab_stop(false)
                    .label("Set")
                    .checked(on)
                    .on_click(cx.listener(move |this, v: &bool, window, cx| this.set_flag(target.clone(), *v, window, cx)))
                    .into_any_element()
            }
            (None, _) => h_flex()
                .gap_2()
                .child(div().w(px(140.)).child(Input::new(&self.value).xsmall().font_family(t.mono)))
                .child(theme::tipped(
                    "const-apply-tip",
                    theme::main_action(Button::new("const-apply").xsmall().label("Apply").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.apply(window, cx))), true),
                    theme::tip(glossary::text("cal.Apply")),
                ))
                .into_any_element(),
        };
        pane = pane.child(editor).child(
            h_flex()
                .gap_2()
                .child(theme::tipped(
                    "const-revert-tip",
                    theme::button(Button::new("const-revert").xsmall().label("Revert").tab_stop(false).disabled(r.was.is_none()).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.revert(window, cx))), false),
                    theme::tip(glossary::text("cal.Revert")),
                ))
                .child(theme::tipped(
                    "const-undo-tip",
                    theme::button(Button::new("const-undo").xsmall().label("Undo").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.undo(window, cx))), false),
                    theme::tip(glossary::text("cal.Undo")),
                )),
        );
        if let Some((refused, text)) = &self.message {
            pane = pane.child(div().text_size(px(t.t_note)).text_color(if *refused { t.c.error.into() } else { muted }).child(text.clone()));
        }
        div().child(pane)
    }
}

impl Render for ConstantsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_rows(cx);
        let t = theme::tok();
        let list = v_flex()
            .w(px(460.))
            .flex_none()
            .h_full()
            .gap_1()
            .p_2()
            .border_r_1()
            .border_color(theme::border())
            .child(Input::new(&self.filter).xsmall())
            .child(theme::probe(self.render_list(cx), "constants-list"));
        h_flex()
            .id("constants")
            .track_focus(&self.focus)
            .size_full()
            .bg(t.c.bg)
            .text_color(t.c.text)
            .text_size(px(t.t_ui))
            .child(list)
            .child(theme::probe(div().flex_1().min_w_0().h_full().child(self.render_detail(cx)), "constants-detail"))
    }
}

#[cfg(test)]
mod tests {
    use super::parse_entry;
    use eec_emu::caledit::CalValue;

    #[test]
    fn the_field_takes_a_value_or_a_raw_number() {
        assert_eq!(parse_entry(" 14.7 "), Ok(CalValue::Eng(14.7)));
        assert_eq!(parse_entry("0x1F"), Ok(CalValue::Raw(31)));
        assert_eq!(parse_entry("#31"), Ok(CalValue::Raw(31)));
        assert_eq!(parse_entry("-3"), Ok(CalValue::Eng(-3.0)));
        assert!(parse_entry("abc").is_err() && parse_entry("0xZZ").is_err() && parse_entry("inf").is_err());
    }
}
