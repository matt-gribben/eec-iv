//! The Authoring window (`docs/plans/analysis-workbench.md` LW2 §4.4, decision 2): where a
//! strategy's definition file is written. On the left, the census board: every lookup the run
//! (or a census) read, and every call no run reached, with where each stands; the work queue
//! first. On the right, the define panel for the selected row: define it from the run's lookup
//! record, set keys, labels and evidence, drop it, or show it in the Hex window; then the draft's
//! changes and problems, and Write. The draft is the session's (`draft_open` .. `draft_write`,
//! the commands eec-bench sends too): every change is checked by loading the whole file, and the
//! label rules apply. The draft writes only the strategy's ledger file and evidence beside it.
//! Labels, sources and evidence are shown here and nowhere else. Addresses are banked on an 8065.
//!
//! Text mode (HX3) shows the whole draft as text in place of the define panel: what is typed
//! becomes the draft (`draft_text`) once typing pauses, and the console lists what does not load
//! with its line. Preview (`draft_preview`) has the draft, as it last loaded, name the image in
//! the Hex window's tree and colours and in Instruments, with no reload; gating stays with the
//! verified ledger. The calibration editor's fields and the profile are the verified ledger's.

use crate::app::{self as app, EecApp};
use crate::authoring::{self, BoardRow, DraftView, RowState};
use crate::glossary;
use crate::theme;
use eec_emu::addr::Addr;
use eec_emu::census::CensusPlant;
use eec_emu::details::LookupKind;
use eec_emu::draft;
use eec_emu::session::{Command as SessionCommand, Value};
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(250);
/// Text mode applies the text once typing has paused this long.
const SETTLE: Duration = Duration::from_millis(400);
/// Console lines shown at most.
const CONSOLE_LINES: usize = 40;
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
    /// What the window shows of the session's draft, for its generation (`None`: no draft).
    view: Option<DraftView>,
    /// The ledger file the window last opened a draft of (opened again when the image's ledger
    /// changes).
    opened: Option<String>,
    census: Option<Vec<BoardRow>>,
    census_running: bool,
    engine: bool,
    heat: bool,
    queue_only: bool,
    /// The selected row: kind, address, and for a row with no address its call sites.
    sel: Option<(LookupKind, Option<Addr>, String)>,
    key_input: Entity<InputState>,
    value_input: Entity<InputState>,
    src_input: Entity<InputState>,
    evidence: &'static str,
    message: Option<(bool, String)>,
    tab: Tab,
    board_scroll: ScrollHandle,
    panel_scroll: ScrollHandle,
    /// The right side shows the draft as text instead of the define panel.
    text_mode: bool,
    text: Entity<TextareaState>,
    /// The text last applied to the draft, or put in the editor from it.
    text_seen: String,
    /// When the editor's text last changed while it is not applied.
    text_changed: Option<std::time::Instant>,
    /// The draft (file, generation) the editor shows.
    text_of: Option<(String, u64)>,
    /// What does not load in the editor's text, with lines.
    console: Vec<String>,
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
            if let Some(a) = this.app.upgrade() {
                a.update(cx, |a, _| {
                    if a.machine.session().preview_on() {
                        let _ = a.machine.authoring_command(SessionCommand::DraftPreview { on: false });
                    }
                });
            }
        })
        .detach();
        AuthoringWindow {
            app,
            focus,
            view: None,
            opened: None,
            census: None,
            census_running: false,
            engine: false,
            heat: false,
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
            text_of: None,
            console: Vec::new(),
            _refresh: refresh,
        }
    }

    fn say(&mut self, r: Result<String, String>) {
        self.message = Some(match r {
            Ok(m) => (true, m),
            Err(e) => (false, e),
        });
    }

    /// Runs a draft command through the session; `Ok` carries what to say.
    fn command(&mut self, cmd: SessionCommand, done: impl FnOnce(&Value) -> String, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let r = app.update(cx, |a, _| a.machine.authoring_command(cmd)).map(|v| done(&v));
        self.say(r);
    }

    /// Opens a draft of the image's ledger file when the image's ledger changed (a draft with
    /// changes is kept until it is written or discarded).
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let (file, draft) = {
            let m = &app.read(cx).machine;
            (m.ledger.as_ref().map(|l| l.source.clone()), m.session().draft().map(|d| (d.source.clone(), d.changes().len())))
        };
        if file == self.opened {
            return;
        }
        if let Some((source, n)) = &draft {
            if Some(source) == file.as_ref() {
                self.opened = file;
                return;
            }
            if *n > 0 {
                self.message = Some((false, format!("The draft of {source} has changes; Write or Discard it first")));
                return;
            }
            let _ = app.update(cx, |a, _| a.machine.authoring_command(SessionCommand::DraftDiscard));
        }
        self.opened = file.clone();
        self.census = None;
        self.sel = None;
        if file.is_some() {
            self.command(SessionCommand::DraftOpen { path: None }, |_| String::new(), cx);
            if matches!(&self.message, Some((true, m)) if m.is_empty()) {
                self.message = None;
            }
        }
    }

    /// Keeps the editor and the session's draft in step: a draft changed elsewhere (the define
    /// panel, Write, Discard, a new image) replaces the editor's text; text typed and left alone
    /// for [`SETTLE`] becomes the draft (`draft_text`), and the preview follows it.
    fn sync_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let now = app.read(cx).machine.session().draft().map(|d| (d.source.clone(), d.generation(), d.text()));
        let Some((source, generation, draft_text)) = now else {
            self.text_of = None;
            self.console.clear();
            return;
        };
        if self.text_of.as_ref() != Some(&(source.clone(), generation)) {
            self.text.update(cx, |t, cx| t.set_value(draft_text.clone(), window, cx));
            self.console = app.read(cx).machine.session().draft().map(|d| d.check_text(&draft_text).iter().map(ToString::to_string).collect()).unwrap_or_default();
            self.text_seen = draft_text;
            self.text_changed = None;
            self.text_of = Some((source, generation));
            return;
        }
        let typed = self.text.read(cx).value().to_string();
        if typed == self.text_seen {
            self.text_changed = None;
            return;
        }
        let at = *self.text_changed.get_or_insert_with(std::time::Instant::now);
        if at.elapsed() < SETTLE {
            return;
        }
        // The console's lines are the typed text's (what the editor shows), not the draft's.
        let (applied, console) = app.update(cx, |a, _| {
            let r = a.machine.authoring_command(SessionCommand::DraftText { text: typed.clone() });
            let console = a.machine.session().draft().map(|d| d.check_text(&typed).iter().map(ToString::to_string).collect::<Vec<_>>()).unwrap_or_default();
            (r.map(|_| ()), console)
        });
        self.console = console;
        if let Err(e) = applied {
            self.console.insert(0, e);
        }
        self.text_seen = typed;
        self.text_changed = None;
        self.text_of = app.read(cx).machine.session().draft().map(|d| (d.source.clone(), d.generation()));
    }

    /// Text mode: the draft as text over its console.
    fn render_text(&self) -> Div {
        let t = theme::tok();
        let c = t.c;
        let mut console = v_flex().id("auth-console").h(px(140.)).flex_none().overflow_y_scroll().px_2().py_1().gap(px(1.)).font_family(theme::mono()).text_size(px(t.t_note)).bg(c.list).border_t_1().border_color(theme::border());
        if self.text_of.is_none() {
            console = console.child(div().text_color(c.muted).child("No definition file for this image"));
        } else if self.console.is_empty() {
            console = console.child(div().text_color(c.muted).child(if self.text_changed.is_some() { "Typing" } else { "Loads" }));
        }
        for l in self.console.iter().take(CONSOLE_LINES) {
            let col = if l.contains(": missing") { c.warn } else { c.error };
            console = console.child(div().whitespace_nowrap().overflow_hidden().text_ellipsis().text_color(col).child(l.clone()));
        }
        // The kit's input sets its own text size, so the size and font go on the Textarea itself.
        v_flex()
            .flex_1()
            .min_h_0()
            .child(theme::sunken(div().flex_1().min_h_0().child(Textarea::new(&self.text).xsmall().h_full().font_family(theme::mono()).text_size(px(t.t_ui)))))
            .child(console)
    }

    /// Turns the preview on or off.
    fn set_preview(&mut self, on: bool, cx: &mut Context<Self>) {
        let said = move |_: &Value| if on { "Preview on".to_string() } else { "Preview off".to_string() };
        self.command(SessionCommand::DraftPreview { on }, said, cx);
    }

    /// The draft's view, worked out again only when the draft changed.
    fn refresh_view(&mut self, cx: &App) {
        let Some(app) = self.app.upgrade() else { return };
        match app.read(cx).machine.session().draft() {
            None => self.view = None,
            Some(d) if self.view.as_ref().is_some_and(|v| v.generation == d.generation()) => {}
            Some(d) => self.view = Some(DraftView::of(d)),
        }
    }

    fn rows(&self, cx: &App) -> Vec<BoardRow> {
        let Some(app) = self.app.upgrade() else { return Vec::new() };
        let m = &app.read(cx).machine;
        let mut rows = self.census.clone().unwrap_or_else(|| authoring::from_live(m.cursor(), m.ledger.as_deref()));
        if let Some(v) = &self.view {
            authoring::mark_draft(&mut rows, v);
        }
        if self.queue_only {
            rows.retain(|r| matches!(r.state, RowState::Undefined | RowState::Drafted));
        }
        authoring::sort(&mut rows);
        rows
    }

    /// The census of the image and its edits, in a session of its own on another thread: the
    /// main window keeps running. On an 8065 the engine conditions only.
    fn run_census(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let (copy, banked) = {
            let m = &app.read(cx).machine;
            (m.census_copy(), m.banked())
        };
        let mut copy = match copy {
            Ok(s) => s,
            Err(e) => return self.say(Err(e)),
        };
        let plant = if banked { CensusPlant::Engine } else if self.engine { CensusPlant::Both } else { CensusPlant::Bench };
        let heat = self.heat;
        self.census_running = true;
        self.message = Some((true, "Census running".into()));
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_executor()
                .spawn(async move {
                    let v = copy.execute(SessionCommand::Census { wiring: Default::default(), conditions: Vec::new(), plant, heat })?;
                    Ok::<_, String>((v, copy.read_heat().map(<[u32]>::to_vec)))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.census_running = false;
                match r {
                    Ok((v, h)) => {
                        if let (Some(h), Some(app)) = (h.filter(|_| heat), this.app.upgrade()) {
                            app.update(cx, |a, _| a.machine.add_read_heat(&h));
                        }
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
        let (k, a, sites) = self.sel.as_ref()?;
        rows.iter().find(|r| r.kind == *k && r.addr == *a && (a.is_some() || r.sites == *sites))
    }

    /// Defines the selected lookup from the run's record (layout, call sites and evidence), or
    /// with its address only when the run did not read it (a census row).
    fn define(&mut self, row: &BoardRow, cx: &mut Context<Self>) {
        let Some(at) = row.addr else { return };
        let Some(app) = self.app.upgrade() else { return };
        let live = {
            let c = app.read(cx).machine.cursor();
            match row.kind {
                LookupKind::Table => c.get(at.addr).is_some_and(|h| h.bank == at.bank),
                LookupKind::Function => c.get_fn(at.addr).is_some_and(|h| h.bank == at.bank),
            }
        };
        if live {
            return self.command(SessionCommand::DefineLookup { addr: at, kind: Some(row.kind), id: None }, |v| format!("Defined {}", v.get("entry").and_then(Value::as_str).unwrap_or("")), cx);
        }
        let section = if row.kind == LookupKind::Table { "table" } else { "function" };
        let entry = format!("{section}.{}", draft::default_id(row.kind, at.addr));
        let src = if row.conditions.is_empty() { format!("census: called at {}, not reached", row.sites) } else { format!("census: {}, read in {}", row.dims, row.conditions.join(", ")) };
        let fields = vec![("addr".to_string(), Value::Str(at.to_string())), ("label".into(), Value::Str("UNKNOWN".into())), ("src".into(), Value::Str(src))];
        let e2 = entry.clone();
        self.command(SessionCommand::Define { entry, fields, replace: true }, move |_| format!("Defined {e2}"), cx);
    }

    fn entry_of(&self, row: &BoardRow) -> Option<String> {
        row.entry.clone().or_else(|| row.addr.and_then(|a| self.view.as_ref()?.entry_at(row.kind, a).cloned()))
    }

    /// The selected entry's keys as the session's draft has them.
    fn keys_of(&self, entry: &str, cx: &App) -> Option<Vec<(String, eec_emu::toml::Value)>> {
        self.app.upgrade()?.read(cx).machine.session().draft()?.entry(entry)
    }

    fn set_key(&mut self, entry: &str, remove: bool, cx: &mut Context<Self>) {
        let key = self.key_input.read(cx).value().trim().to_string();
        let value = self.value_input.read(cx).value().to_string();
        if key.is_empty() {
            return self.say(Err("Give a key".into()));
        }
        let v = match if remove { Ok(None) } else { authoring::parse_value(&value) } {
            Ok(v) => v.as_ref().map_or(Value::Null, draft::value_of),
            Err(e) => return self.say(Err(e)),
        };
        let done = format!("{entry}.{key} {}", if remove { "removed" } else { "set" });
        self.command(SessionCommand::Define { entry: entry.to_string(), fields: vec![(key, v)], replace: false }, move |_| done, cx);
    }

    fn attach(&mut self, entry: &str, cx: &mut Context<Self>) {
        let src = self.src_input.read(cx).value().trim().to_string();
        let kind = self.evidence;
        if src.is_empty() {
            return self.say(Err("Give the evidence a source".into()));
        }
        let done = format!("{kind} evidence on {entry}");
        let cmd = SessionCommand::AttachEvidence { entry: entry.to_string(), kind: kind.into(), src: Some(src), label: None, result: None, field: None, measured: false };
        self.command(cmd, move |_| done, cx);
    }

    /// Selects the row's address in the Hex window.
    fn show_in_hex(&mut self, at: Addr, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let l = eec_emu::program::loc_of(at.bank, at.addr);
        app.update(cx, |a, cx| a.show_in_hex(l, l, cx));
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
            let key = (r.kind, r.addr, if r.addr.is_none() { r.sites.clone() } else { String::new() });
            let selected = self.sel.as_ref() == Some(&key);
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
                    .child(div().flex_none().w(px(128.)).whitespace_nowrap().font_family(theme::mono()).child(r.title()))
                    .child(div().flex_1().min_w(px(120.)).whitespace_nowrap().overflow_hidden().text_ellipsis().child(what))
                    .child(div().min_w_0().max_w(px(230.)).font_family(theme::mono()).text_color(c.muted).whitespace_nowrap().overflow_hidden().text_ellipsis().child(detail))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.sel = Some(key.clone());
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
        let mut head = h_flex().gap_2().child(div().font_family(theme::mono()).child(row.title())).child(div().flex_1().text_color(c.text_2).child(row.state.name()));
        if let Some(at) = row.addr {
            head = head.child(theme::tipped(
                "auth-hex-tip",
                Button::new("auth-hex").xsmall().label("Show in Hex").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.show_in_hex(at, cx);
                    cx.notify();
                })),
                theme::gloss("auth.Show in Hex"),
            ));
        }
        p = p.child(head);
        let entry = self.entry_of(row);
        let keys = entry.as_ref().and_then(|e| self.keys_of(e, cx));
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
                                let done = format!("{e}: {l}");
                                this.command(SessionCommand::SetLabel { entry: e.clone(), field: None, label: Some(l.into()) }, move |_| done, cx);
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
                        let done = format!("Dropped {e5}");
                        this.command(SessionCommand::DropEntry { entry: e5.clone() }, move |_| done, cx);
                        cx.notify();
                    })),
                    theme::gloss("auth.Drop entry"),
                ));
            }
            _ if row.addr.is_some() && self.view.is_some() => {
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
                let why = if self.view.is_none() { "No definition file for this image" } else { "The call's table is chosen at run time" };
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
        v_flex().gap_1().p_1().border_t_1().border_color(theme::border()).child(head).child(body)
    }
}

/// What a user had in Authoring, carried when its tab moves to another window (workspace-tabs.md
/// W2): the census board (a census takes a while), the selected row, the board's switches and
/// the panel's tab.
#[derive(Clone)]
pub(crate) struct AuthoringState {
    census: Option<Vec<BoardRow>>,
    sel: Option<(LookupKind, Option<Addr>, String)>,
    engine: bool,
    heat: bool,
    queue_only: bool,
    tab: Tab,
}

impl AuthoringWindow {
    pub(crate) fn save_state(&self) -> AuthoringState {
        AuthoringState { census: self.census.clone(), sel: self.sel.clone(), engine: self.engine, heat: self.heat, queue_only: self.queue_only, tab: self.tab }
    }

    pub(crate) fn restore_state(&mut self, s: AuthoringState) {
        self.census = s.census;
        self.sel = s.sel;
        (self.engine, self.heat, self.queue_only, self.tab) = (s.engine, s.heat, s.queue_only, s.tab);
    }
}

impl Render for AuthoringWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        self.sync(cx);
        self.sync_text(window, cx);
        self.refresh_view(cx);
        let rows = self.rows(cx);
        let (named, total) = authoring::progress(&rows);
        let banked = self.app.upgrade().is_some_and(|a| a.read(cx).machine.banked());
        let preview_on = self.app.upgrade().is_some_and(|a| a.read(cx).machine.session().preview_on());
        let file = self.view.as_ref().map_or_else(|| "No definition file".to_string(), |v| v.file.clone());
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
                Checkbox::new("auth-engine").xsmall().tab_stop(false).label("Engine").checked(self.engine || banked).disabled(banked).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.engine = *v;
                    cx.notify();
                })),
                theme::gloss("auth.Engine"),
            ))
            .child(theme::tipped(
                "auth-heat-tip",
                Checkbox::new("auth-heat").xsmall().tab_stop(false).label("Heat").checked(self.heat).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.heat = *v;
                    cx.notify();
                })),
                theme::gloss("auth.Heat"),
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
                Checkbox::new("auth-preview").xsmall().tab_stop(false).label("Preview").checked(preview_on).disabled(self.view.is_none()).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.set_preview(*v, cx);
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
                        let wrote = |v: &Value| {
                            let files: Vec<&str> = v.get("written").and_then(Value::as_list).unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
                            format!("Wrote {}", files.join(", "))
                        };
                        this.command(SessionCommand::DraftWrite { path: None }, wrote, cx);
                        cx.notify();
                    })),
                    changed > 0,
                ),
                theme::gloss("auth.Write"),
            ))
            .child(theme::tipped(
                "auth-discard-tip",
                Button::new("auth-discard").xsmall().label("Discard").disabled(changed == 0).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.opened = None;
                    let said = |v: &Value| {
                        let n = v.get("changes").and_then(Value::as_i64).unwrap_or(0);
                        format!("Discarded {n} change{}", if n == 1 { "" } else { "s" })
                    };
                    this.command(SessionCommand::DraftDiscard, said, cx);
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
