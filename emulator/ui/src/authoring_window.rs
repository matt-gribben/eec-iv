//! The Authoring window (`docs/plans/analysis-workbench.md` LW2 §4.4, decision 2): where a
//! strategy's definition file is written. On the left, the census board: every lookup the run
//! (or a census) read, and every call no run reached, with where each stands; the work queue
//! first. On the right, the define panel for the selected row: define it from the run's lookup
//! record, set keys, labels and evidence, drop it; then the draft's changes and problems, and
//! Write. The draft is the core's (`eec_emu::draft::Draft`): every change is checked by loading
//! the whole file, and the label rules apply. Labels, sources and evidence are shown here and
//! nowhere else.

use crate::app::{self as app, EecApp};
use crate::authoring::{self, BoardRow, DraftView, RowState};
use crate::glossary;
use crate::theme;
use eec_emu::details::LookupKind;
use eec_emu::draft::{self, Draft};
use eec_emu::session::{CensusPlant, Command as SessionCommand, Session};
use eec_emu::toml::Value as T;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(250);
/// The live editor applies the text once typing has paused this long.
const SETTLE: Duration = Duration::from_millis(400);
/// The evidence kinds the panel offers (the run kinds come from `define from the run` and the
/// bench's measured evidence).
const EVIDENCE: [&str; 4] = ["listing", "static", "rom", "xdf"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Changes,
    Problems,
}

pub struct AuthoringWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    draft: Option<Draft>,
    /// What the window shows of the draft, for its generation (`None`: no draft, or stale).
    view: Option<DraftView>,
    /// The strategy the draft is for (reopened when the image's strategy changes).
    key: Option<String>,
    census: Option<Vec<BoardRow>>,
    census_running: bool,
    engine: bool,
    queue_only: bool,
    sel: Option<(LookupKind, Option<u16>)>,
    key_input: Entity<InputState>,
    value_input: Entity<InputState>,
    src_input: Entity<InputState>,
    evidence: &'static str,
    message: Option<(bool, String)>,
    tab: Tab,
    board_scroll: ScrollHandle,
    panel_scroll: ScrollHandle,
    /// The right side shows the draft as text (the live editor) instead of the define panel.
    text_mode: bool,
    text: Entity<TextareaState>,
    /// The text last applied to the draft (or put in the editor from it).
    text_seen: String,
    /// When the editor's text last changed, while it is not applied yet.
    text_changed: Option<std::time::Instant>,
    /// The draft generation the editor shows.
    text_gen: Option<u64>,
    /// The loader's problems with the editor's text, with lines.
    console: Vec<String>,
    /// The draft names the image (tree, colours, Instruments) while on.
    preview_on: bool,
    _refresh: Task<()>,
}

impl AuthoringWindow {
    pub fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<AuthoringWindow>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // The preview ends with the window.
        cx.on_release(|this: &mut AuthoringWindow, cx: &mut App| {
            if this.preview_on {
                if let Some(a) = this.app.upgrade() {
                    a.update(cx, |a, _| a.machine.set_preview(None));
                }
            }
        })
        .detach();
        AuthoringWindow {
            app,
            focus,
            draft: None,
            view: None,
            key: None,
            census: None,
            census_running: false,
            engine: false,
            queue_only: false,
            sel: None,
            key_input: cx.new(|cx| InputState::new(window, cx).placeholder("Key")),
            value_input: cx.new(|cx| InputState::new(window, cx).placeholder("Value")),
            src_input: cx.new(|cx| InputState::new(window, cx).placeholder("Source")),
            evidence: EVIDENCE[0],
            message: None,
            tab: Tab::Changes,
            board_scroll: ScrollHandle::new(),
            panel_scroll: ScrollHandle::new(),
            text_mode: false,
            text: cx.new(|cx| TextareaState::new(window, cx)),
            text_seen: String::new(),
            text_changed: None,
            text_gen: None,
            console: Vec::new(),
            preview_on: false,
            _refresh: refresh,
        }
    }

    fn say(&mut self, r: Result<String, String>) {
        self.message = Some(match r {
            Ok(m) => (true, m),
            Err(e) => (false, e),
        });
    }

    /// Opens the draft of the image's definition file when the strategy changed (a draft with
    /// changes is kept until it is written or discarded).
    fn sync(&mut self, cx: &App) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let key = m.ledger.map(|l| l.key.to_string());
        if key == self.key {
            return;
        }
        if self.draft.as_ref().is_some_and(|d| !d.changes().is_empty()) {
            self.message = Some((false, "The image changed; the draft keeps its changes until Write or Discard".into()));
            return;
        }
        self.key = key;
        self.census = None;
        self.sel = None;
        self.draft = None;
        self.view = None;
        if let Some(l) = m.ledger {
            match Draft::open_ledger(l) {
                Ok(d) => self.draft = Some(d),
                Err(e) => self.message = Some((false, e)),
            }
        }
    }

    /// Keeps the editor and the draft in step: a draft changed elsewhere (the define panel, Write,
    /// a new image) replaces the editor's text; text typed and left alone for [`SETTLE`] becomes
    /// the draft. Then the preview follows the draft.
    fn sync_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.draft.as_ref() else {
            self.text_gen = None;
            return;
        };
        if self.text_gen != Some(d.generation()) {
            let text = d.text();
            self.text.update(cx, |t, cx| t.set_value(text.clone(), window, cx));
            self.console = d.check_text(&text);
            self.text_seen = text;
            self.text_changed = None;
            self.text_gen = Some(d.generation());
            self.update_preview(cx);
            return;
        }
        let now = self.text.read(cx).value().to_string();
        if now == self.text_seen {
            self.text_changed = None;
            return;
        }
        let at = *self.text_changed.get_or_insert_with(std::time::Instant::now);
        if at.elapsed() < SETTLE {
            return;
        }
        let Some(d) = self.draft.as_mut() else { return };
        self.console = d.check_text(&now);
        match d.set_text(&now) {
            Ok(_) => {}
            Err(e) => self.console.insert(0, e),
        }
        self.text_seen = now;
        self.text_changed = None;
        self.text_gen = Some(d.generation());
        self.update_preview(cx);
    }

    /// Names the image from the draft while the preview is on (the last text that loaded stays
    /// while the editor's does not).
    fn update_preview(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        if !self.preview_on {
            return;
        }
        let Some(Ok(l)) = self.draft.as_ref().map(|d| d.ledger()) else { return };
        app.update(cx, |a, _| a.machine.set_preview(Some(l)));
    }

    fn render_text(&self) -> Div {
        let t = theme::tok();
        let c = t.c;
        let mut console = v_flex().h(px(140.)).px_2().py_1().gap(px(1.)).font_family(theme::mono()).text_size(px(t.t_note)).bg(c.list).border_t_1().border_color(theme::border());
        if self.console.is_empty() {
            console = console.child(div().text_color(c.muted).child(if self.text_changed.is_some() { "Typing" } else { "Loads" }));
        }
        for l in self.console.iter().take(40) {
            let col = if l.contains(": missing") { c.warn } else { c.error };
            console = console.child(div().whitespace_nowrap().overflow_hidden().text_ellipsis().text_color(col).child(l.clone()));
        }
        v_flex()
            .flex_1()
            .min_h_0()
            .child(theme::sunken(div().flex_1().min_h_0().child(Textarea::new(&self.text).xsmall().h_full().font_family(theme::mono()).text_size(px(t.t_ui)))))
            .child(console)
    }

    /// The draft's view, worked out again only when the draft changed.
    fn refresh_view(&mut self) {
        match &self.draft {
            None => self.view = None,
            Some(d) if self.view.as_ref().is_some_and(|v| v.generation == d.generation()) => {}
            Some(d) => self.view = Some(DraftView::of(d)),
        }
    }

    fn rows(&self, cx: &App) -> Vec<BoardRow> {
        let Some(app) = self.app.upgrade() else { return Vec::new() };
        let m = &app.read(cx).machine;
        let mut rows = self.census.clone().unwrap_or_else(|| authoring::from_live(&m.cursor, m.ledger));
        if let Some(v) = &self.view {
            authoring::mark_draft(&mut rows, v);
        }
        if self.queue_only {
            rows.retain(|r| matches!(r.state, RowState::Undefined | RowState::Drafted));
        }
        authoring::sort(&mut rows);
        rows
    }

    fn run_census(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let Some(rom) = m.rom.as_ref() else { return };
        let (name, image, registry) = (rom.name.clone(), rom.image.clone(), m.registry());
        let plant = if self.engine { CensusPlant::Both } else { CensusPlant::Bench };
        self.census_running = true;
        self.message = Some((true, "Census running".into()));
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    let mut s = Session::with_registry(registry);
                    s.execute(SessionCommand::Load { path: name, image })?;
                    s.execute(SessionCommand::Census { wiring: Default::default(), conditions: Vec::new(), plant, heat: false })
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.census_running = false;
                match r {
                    Ok(v) => {
                        let rows = authoring::from_census(&v);
                        let (named, total) = authoring::progress(&rows);
                        this.census = Some(rows);
                        this.message = Some((true, format!("Census: {named} of {total} named")));
                    }
                    Err(e) => this.message = Some((false, e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn selected<'a>(&self, rows: &'a [BoardRow]) -> Option<&'a BoardRow> {
        let (k, a) = self.sel?;
        rows.iter().find(|r| r.kind == k && r.addr == a)
    }

    /// Defines the selected lookup from the run's record (layout and evidence), or with its
    /// address only when the run did not read it.
    fn define(&mut self, row: &BoardRow, cx: &mut Context<Self>) {
        let Some(addr) = row.addr else { return };
        let details = self.app.upgrade().map(|a| a.read(cx).machine.details(row.kind, addr));
        let Some(d) = self.draft.as_mut() else { return };
        let id = draft::default_id(row.kind, addr);
        let entries = match details {
            Some(Ok(det)) => draft::lookup_entries(&det, &id),
            _ => {
                let section = if row.kind == LookupKind::Table { "table" } else { "function" };
                let src = if row.conditions.is_empty() { format!("census: called at {}, not reached", row.sites) } else { format!("census: {}, read in {}", row.dims, row.conditions.join(", ")) };
                vec![(format!("{section}.{id}"), vec![("addr".into(), Some(T::Str(format!("0x{addr:04X}")))), ("label".into(), Some(T::Str("UNKNOWN".into()))), ("src".into(), Some(T::Str(src)))])]
            }
        };
        let saved = d.clone();
        let mut r = Ok(format!("Defined {}", entries.last().map_or(String::new(), |e| e.0.clone())));
        for (e, f) in entries {
            if let Err(err) = d.define(&e, f, true) {
                *d = saved;
                r = Err(err);
                break;
            }
        }
        self.say(r);
    }

    fn entry_of(&self, row: &BoardRow) -> Option<String> {
        row.entry.clone().or_else(|| row.addr.and_then(|a| self.view.as_ref()?.entry_at(row.kind, a).cloned()))
    }

    fn set_key(&mut self, entry: &str, remove: bool, cx: &mut Context<Self>) {
        let key = self.key_input.read(cx).value().trim().to_string();
        let value = self.value_input.read(cx).value().to_string();
        let Some(d) = self.draft.as_mut() else { return };
        let r = if key.is_empty() {
            Err("Give a key".into())
        } else {
            match if remove { Ok(None) } else { authoring::parse_value(&value) } {
                Ok(v) => d.define(entry, vec![(key.clone(), v)], false).map(|()| format!("{entry}.{key} {}", if remove { "removed" } else { "set" })),
                Err(e) => Err(e),
            }
        };
        self.say(r);
    }

    fn attach(&mut self, entry: &str, cx: &mut Context<Self>) {
        let src = self.src_input.read(cx).value().trim().to_string();
        let kind = self.evidence;
        let Some(d) = self.draft.as_mut() else { return };
        let r = if src.is_empty() {
            Err("Give the evidence a source".into())
        } else {
            d.attach(entry, vec![("kind".into(), T::Str(kind.into())), ("src".into(), T::Str(src))], None, None).map(|()| format!("{kind} evidence on {entry}"))
        };
        self.say(r);
    }

    fn board(&self, rows: &[BoardRow], cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let c = t.c;
        let mut list = v_flex().id("auth-board").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.board_scroll).px_1();
        for (i, r) in rows.iter().enumerate() {
            let dot = match r.state {
                RowState::Undefined => theme::lamp_dot(true, theme::DOT, theme::Role::Warn, false),
                RowState::Drafted => theme::lamp_dot(true, theme::DOT, theme::Role::Info, false),
                RowState::Gated => theme::lamp_dot(false, theme::DOT, theme::Role::Ok, false),
                RowState::Defined => theme::lamp_dot(true, theme::DOT, theme::Role::Ok, false),
            };
            let key = (r.kind, r.addr);
            let selected = self.sel == Some(key);
            let what = r.entry.clone().unwrap_or_else(|| r.state.name().to_string());
            let detail = if r.conditions.is_empty() { r.dims.clone() } else { format!("{}  {}", r.dims, r.conditions.join(" ")) };
            list = list.child(
                h_flex()
                    .id(("auth-row", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(c.selected))
                    .hover(|s| s.bg(c.hover))
                    .child(dot)
                    .child(div().flex_none().w(px(84.)).font_family(theme::mono()).child(r.title()))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(what))
                    .child(div().flex_none().font_family(theme::mono()).text_color(c.muted).whitespace_nowrap().child(detail))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.sel = Some(key);
                        cx.notify();
                    })),
            );
        }
        list
    }

    fn panel(&self, row: Option<&BoardRow>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let c = t.c;
        let mut p = v_flex().id("auth-panel").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.panel_scroll).p_2().gap_2();
        let Some(row) = row else {
            return p.child(div().text_color(c.muted).child("Select a lookup on the board"));
        };
        p = p.child(h_flex().gap_2().child(div().font_family(theme::mono()).child(row.title())).child(div().text_color(c.text_2).child(row.state.name())));
        let entry = self.entry_of(row);
        let keys = entry.as_ref().and_then(|e| self.draft.as_ref()?.entry(e));
        match (&entry, &keys) {
            (Some(e), Some(keys)) => {
                p = p.child(theme::section(e));
                for (i, (k, v)) in keys.iter().enumerate() {
                    let (k2, v2) = (k.clone(), authoring::show_value(v));
                    p = p.child(
                        h_flex()
                            .id(("auth-key", i))
                            .gap_2()
                            .px_1()
                            .cursor_pointer()
                            .hover(|s| s.bg(c.hover))
                            .font_family(theme::mono())
                            .child(div().flex_none().w(px(110.)).text_color(c.text_2).child(k.clone()))
                            .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(v2.clone()))
                            .tooltip(theme::tip(v2.clone()))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.key_input.update(cx, |s, cx| s.set_value(k2.clone(), window, cx));
                                this.value_input.update(cx, |s, cx| s.set_value(v2.clone(), window, cx));
                                cx.notify();
                            })),
                    );
                }
                let e1 = e.clone();
                let e2 = e.clone();
                let e3 = e.clone();
                let e4 = e.clone();
                p = p
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().w(px(110.)).child(Input::new(&self.key_input).xsmall().font_family(t.mono)))
                            .child(div().flex_1().child(Input::new(&self.value_input).xsmall().font_family(t.mono)))
                            .child(theme::tipped(
                                "auth-set-tip",
                                Button::new("auth-set").xsmall().label("Set").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.set_key(&e1, false, cx);
                                    cx.notify();
                                })),
                                theme::gloss("auth.Set"),
                            ))
                            .child(theme::tipped(
                                "auth-remove-tip",
                                Button::new("auth-remove").xsmall().label("Remove").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.set_key(&e2, true, cx);
                                    cx.notify();
                                })),
                                theme::gloss("auth.Remove"),
                            )),
                    )
                    .child({
                        const LABELS: [&str; 3] = ["FACT", "INFERENCE", "UNKNOWN"];
                        let now = keys.iter().find(|(k, _)| k == "label").and_then(|(_, v)| v.as_str()).and_then(|l| LABELS.iter().position(|x| *x == l));
                        let e = e3.clone();
                        h_flex().gap_2().child(div().id("auth-label").text_color(c.text_2).child("Label").tooltip(theme::gloss("auth.Label"))).child(theme::segmented(
                            "auth-labels",
                            LABELS.iter().map(|l| theme::Segment::new(*l)).collect(),
                            now,
                            true,
                            84.0,
                            cx.listener(move |this, ix: &usize, _, cx| {
                                let l = LABELS[*ix];
                                let r = this.draft.as_mut().map(|d| d.set_label(&e, None, Some(l)).map(|()| format!("{e}: {l}")));
                                if let Some(r) = r {
                                    this.say(r);
                                }
                                cx.notify();
                            }),
                        ))
                    })
                    .child({
                        let h = h_flex().gap_2().child(div().id("auth-evidence").text_color(c.text_2).child("Evidence").tooltip(theme::gloss("auth.Evidence"))).child(theme::segmented(
                            "auth-ev-kind",
                            EVIDENCE.iter().map(|k| theme::Segment::new(*k)).collect(),
                            EVIDENCE.iter().position(|k| *k == self.evidence),
                            true,
                            60.0,
                            cx.listener(|this, ix: &usize, _, cx| {
                                this.evidence = EVIDENCE[*ix];
                                cx.notify();
                            }),
                        ));
                        h.child(div().flex_1().child(Input::new(&self.src_input).xsmall()))
                            .child(theme::tipped(
                                "auth-attach-tip",
                                Button::new("auth-attach").xsmall().label("Attach").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.attach(&e4, cx);
                                    cx.notify();
                                })),
                                theme::gloss("auth.Attach"),
                            ))
                    });
                let e5 = e.clone();
                p = p.child(theme::tipped(
                    "auth-drop-tip",
                    Button::new("auth-drop").xsmall().label("Drop entry").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let r = this.draft.as_mut().map(|d| d.drop_entry(&e5).map(|()| format!("Dropped {e5}")));
                        if let Some(r) = r {
                            this.say(r);
                        }
                        cx.notify();
                    })),
                    theme::gloss("auth.Drop entry"),
                ));
            }
            _ if row.addr.is_some() && self.draft.is_some() => {
                let r = row.clone();
                p = p.child(theme::tipped(
                    "auth-define-tip",
                    theme::main_action(
                        Button::new("auth-define").small().label("Define").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.define(&r, cx);
                            cx.notify();
                        })),
                        true,
                    ),
                    theme::gloss("auth.Define"),
                ));
            }
            _ => {
                let why = if self.draft.is_none() { "No definition file for this image" } else { "The call's table is chosen at run time" };
                p = p.child(div().text_color(c.muted).child(why));
            }
        }
        p
    }

    fn changes(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let c = t.c;
        let head = theme::segmented(
            "auth-tabs",
            vec![theme::Segment::new("Changes"), theme::Segment::new("Problems")],
            Some(usize::from(self.tab == Tab::Problems)),
            true,
            80.0,
            cx.listener(|this, ix: &usize, _, cx| {
                this.tab = if *ix == 0 { Tab::Changes } else { Tab::Problems };
                cx.notify();
            }),
        );
        let mut body = v_flex().id("auth-changes").h(px(220.)).overflow_y_scroll().px_2().font_family(theme::mono()).text_size(px(t.t_note));
        match (self.tab, &self.view) {
            (_, None) => {}
            (Tab::Changes, Some(v)) => {
                let diff = &v.diff;
                if diff.is_empty() {
                    body = body.child(div().text_color(c.muted).child("No changes"));
                }
                for l in diff.lines().skip(2) {
                    let col = if l.starts_with('+') {
                        c.ok
                    } else if l.starts_with('-') {
                        c.error
                    } else if l.starts_with("@@") {
                        c.muted
                    } else {
                        c.text_2
                    };
                    body = body.child(div().whitespace_nowrap().text_color(col).child(l.to_string()));
                }
            }
            (Tab::Problems, Some(v)) => {
                if v.problems.is_empty() {
                    body = body.child(div().text_color(c.muted).child("None"));
                }
                for (f, r) in &v.problems {
                    body = body.child(h_flex().gap_2().child(div().text_color(c.text).child(f.clone())).child(div().text_color(if r.starts_with("missing") { c.warn } else { c.error }).child(r.clone())));
                }
            }
        }
        v_flex().gap_1().p_1().border_t_1().border_color(theme::border()).child(h_flex().child(head)).child(body)
    }
}

impl Render for AuthoringWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        self.sync(cx);
        self.sync_text(window, cx);
        self.refresh_view();
        let rows = self.rows(cx);
        let (named, total) = authoring::progress(&rows);
        let file = self.draft.as_ref().map_or_else(|| "No definition file".to_string(), |d| d.file.display().to_string());
        let (changed, problems) = self.view.as_ref().map_or((0, 0), |v| (v.changes.len(), v.problems.len()));
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_3()
            .bg(c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(div().id("auth-file").flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().font_family(theme::mono()).child(file).tooltip(theme::gloss("auth.File")))
            .child(div().id("auth-progress").font_family(theme::mono()).text_color(c.text_2).child(format!("{named} of {total} named, {changed} changed, {problems} to fix")).tooltip(theme::gloss("auth.Progress")))
            .child(theme::tipped(
                "auth-engine-tip",
                Checkbox::new("auth-engine").xsmall().tab_stop(false).label("Engine").checked(self.engine).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.engine = *v;
                    cx.notify();
                })),
                theme::gloss("auth.Engine"),
            ))
            .child(theme::tipped(
                "auth-census-tip",
                Button::new("auth-census").xsmall().label("Run census").disabled(self.census_running).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.run_census(cx);
                    cx.notify();
                })),
                theme::gloss("auth.Run census"),
            ))
            .child(theme::segmented(
                "auth-mode",
                vec![theme::Segment::new("Panel").about(glossary::text("auth.Panel")), theme::Segment::new("Text").about(glossary::text("auth.Text"))],
                Some(usize::from(self.text_mode)),
                true,
                56.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.text_mode = *ix == 1;
                    cx.notify();
                }),
            ))
            .child(theme::tipped(
                "auth-preview-tip",
                Checkbox::new("auth-preview").xsmall().tab_stop(false).label("Preview").checked(self.preview_on).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.preview_on = *v;
                    if *v {
                        this.update_preview(cx);
                    } else if let Some(a) = this.app.upgrade() {
                        a.update(cx, |a, _| a.machine.set_preview(None));
                    }
                    cx.notify();
                })),
                theme::gloss("auth.Preview"),
            ))
            .child(theme::tipped(
                "auth-queue-tip",
                Checkbox::new("auth-queue").xsmall().tab_stop(false).label("To define only").checked(self.queue_only).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.queue_only = *v;
                    cx.notify();
                })),
                theme::gloss("auth.To define only"),
            ))
            .child(theme::tipped(
                "auth-write-tip",
                theme::main_action(
                    Button::new("auth-write").xsmall().label("Write").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        let r = this.draft.as_mut().map(|d| d.write(None).map(|w| format!("Wrote {}", w.join(", "))));
                        if let Some(r) = r {
                            this.say(r);
                        }
                        cx.notify();
                    })),
                    changed > 0,
                ),
                theme::gloss("auth.Write"),
            ))
            .child(theme::tipped(
                "auth-discard-tip",
                Button::new("auth-discard").xsmall().label("Discard").disabled(changed == 0).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.key = None;
                    if let Some(d) = this.draft.take() {
                        this.say(Ok(format!("Discarded {} change{}", d.changes().len(), if d.changes().len() == 1 { "" } else { "s" })));
                    }
                    cx.notify();
                })),
                theme::gloss("auth.Discard"),
            ));
        let sel = self.selected(&rows).cloned();
        let board = self.board(&rows, cx);
        let panel = self.panel(sel.as_ref(), cx);
        let changes = self.changes(cx);
        let footer = self.message.clone().map_or_else(String::new, |(_, m)| m);
        let footer_col = match &self.message {
            Some((false, _)) => c.error,
            _ => c.text_2,
        };
        let root = v_flex().id("authoring-window").key_context("EecUi").track_focus(&self.focus).on_action(cx.listener(|this, _: &app::Blur, window, cx| window.focus(&this.focus, cx)));
        app::forward_app_actions(root, &self.app)
            .size_full()
            .bg(c.bg)
            .text_color(c.text)
            .text_size(px(t.t_ui))
            .child(top)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(v_flex().w(px(560.)).flex_none().h_full().bg(c.list).border_r_1().border_color(theme::border()).child(board).vertical_scrollbar(&self.board_scroll))
                    .child(if self.text_mode { v_flex().flex_1().min_w_0().h_full().child(self.render_text()) } else { v_flex().flex_1().min_w_0().h_full().child(panel).child(changes) }),
            )
            .child(div().id("auth-footer").px_2().h(px(t.row)).bg(c.surface).border_t_1().border_color(theme::border()).whitespace_nowrap().text_color(footer_col).child(footer))
    }
}
