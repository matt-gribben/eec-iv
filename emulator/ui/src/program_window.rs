//! The Program window (`docs/plans/analysis-workbench.md` AN1, §1.2): the program database as
//! views. The functions list (with how often each ran since the load), and for the selected
//! function its call graph (callers left, callees right), the references to its entry, and its
//! blocks tinted by how often they ran; a click goes to the code in the main window. Below, a
//! backward slice from a variable to the calibration feeding it, and a RAM value search over
//! time. Everything comes from the core: the program database (`eec_emu::program`, its
//! `neighbours` the call graph's edges) and the session's `slice` and `find_value` commands,
//! which `eec-bench` runs too; this file draws them. On an 8065 every location carries its bank
//! (`8:271D`), and the call graph crosses banks.

use crate::app::{self as app, EecApp};
use crate::glossary;
use crate::theme;
use eec_emu::addr::Addr;
use eec_emu::program::{Function, Loc, Program, addr_of, bank_of};
use eec_emu::session::{Command, Value, ValueOp};
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(250);
/// The most callers or callees the call graph draws a side.
const GRAPH_MAX: usize = 12;
/// The most references the side lists.
const REFS_MAX: usize = 40;
/// The most RAM value candidates listed (the count is always given).
const CANDS_MAX: usize = 24;

/// A location as the window writes it: `36EA`, or `8:271D` on an image with banks.
pub fn short(p: &Program, l: Loc) -> String {
    let a = p.addr(l);
    match a.bank {
        Some(b) => format!("{b}:{:04X}", a.addr),
        None => format!("{:04X}", a.addr),
    }
}

/// A function as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct FnRow {
    pub entry: Loc,
    /// Where it is entered from (reset, a vector, a call) or the lookup routine it is.
    pub what: String,
    pub instructions: usize,
    pub calls: usize,
    pub callers: usize,
    /// Executions of its blocks' first instructions since the load.
    pub hits: u64,
}

/// The functions list from the program database and the session's execution counts.
pub fn fn_rows(p: &Program, executed: &[u32]) -> Vec<FnRow> {
    p.functions
        .iter()
        .map(|f| FnRow {
            entry: f.entry,
            what: f.lookup.map_or_else(|| f.origins.iter().map(|o| o.name()).collect::<Vec<_>>().join(", "), |l| format!("lookup {}", l.name())),
            instructions: f.instructions,
            calls: f.calls.len(),
            callers: f.callers.len(),
            hits: fn_hits(p, f, executed),
        })
        .collect()
}

fn fn_hits(p: &Program, f: &Function, executed: &[u32]) -> u64 {
    f.blocks.iter().map(|&b| &p.blocks[b as usize]).map(|b| executed.get(b.start as usize).copied().unwrap_or(0) as u64).sum()
}

/// The selected function as the side shows it, copied out of the machine.
struct SideData {
    entry: Loc,
    instructions: usize,
    bytes: usize,
    /// (caller's entry, call site).
    callers: Vec<(Loc, Loc)>,
    /// (target, site, "lookup ..." when it is one).
    callees: Vec<(Loc, Loc, String)>,
    /// (from, kind).
    refs: Vec<(Loc, &'static str)>,
    refs_total: usize,
    /// (start, last byte, instructions, executions).
    blocks: Vec<(Loc, Loc, usize, u32)>,
    names: std::collections::BTreeMap<Loc, String>,
}

pub struct ProgramWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    sel: Option<Loc>,
    ran_only: bool,
    list_scroll: ScrollHandle,
    side_scroll: ScrollHandle,
    /// A location typed to find its function (`8:271D`, `2A4C`).
    find_input: Entity<InputState>,
    find_error: Option<String>,
    slice_input: Entity<InputState>,
    slice: Option<Result<Value, String>>,
    slice_scroll: ScrollHandle,
    value_input: Entity<InputState>,
    scan: Option<Result<Value, String>>,
    scan_word: bool,
    /// The image the selection and results belong to (a load starts afresh).
    generation: u64,
    _refresh: Task<()>,
    _subs: Vec<Subscription>,
}

impl ProgramWindow {
    pub fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<ProgramWindow>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let generation = app.upgrade().map_or(0, |a| a.read(cx).machine.generation());
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder("Find function"));
        let slice_input = cx.new(|cx| InputState::new(window, cx).placeholder("Address"));
        // Enter finds the function, or runs the slice.
        let subs = vec![
            cx.subscribe_in(&find_input, window, |this: &mut ProgramWindow, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.find_function(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&slice_input, window, |this: &mut ProgramWindow, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.run_slice(cx);
                    cx.notify();
                }
            }),
        ];
        ProgramWindow {
            app,
            focus,
            sel: None,
            ran_only: false,
            list_scroll: ScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
            find_input,
            find_error: None,
            slice_input,
            slice: None,
            slice_scroll: ScrollHandle::new(),
            value_input: cx.new(|cx| InputState::new(window, cx).placeholder("Value")),
            scan: None,
            scan_word: true,
            generation,
            _refresh: refresh,
            _subs: subs,
        }
    }

    /// Selects the function whose entry is the typed location, or the one whose code holds it,
    /// and scrolls the list to it.
    fn find_function(&mut self, cx: &mut Context<Self>) {
        let text = self.find_input.read(cx).value().trim().to_string();
        let Some(a) = self.app.upgrade() else { return };
        let found = {
            let m = &a.read(cx).machine;
            let Some(p) = m.program() else { return };
            Addr::parse_loose(&text).map_err(|_| format!("Not an address: {text}")).and_then(|addr| {
                let l = p.loc(addr)?;
                let entry = p.function(l).map(|f| f.entry).or_else(|| p.functions_at(l).first().map(|f| f.entry)).ok_or_else(|| format!("{text} is in no function"))?;
                let row = p.functions.iter().position(|f| f.entry == entry);
                Ok((entry, row))
            })
        };
        match found {
            Ok((entry, row)) => {
                self.find_error = None;
                self.ran_only = false;
                if let Some(r) = row {
                    self.list_scroll.scroll_to_item(r);
                }
                self.select(entry, cx);
            }
            Err(e) => self.find_error = Some(e),
        }
    }

    /// Shows `l` in the main window's disassembly.
    fn goto(&self, l: Loc, cx: &mut Context<Self>) {
        if let Some(a) = self.app.upgrade() {
            a.update(cx, |a, cx| {
                let banked = a.machine.program().is_some_and(|p| p.banked);
                let bank = if banked { bank_of(l) } else { a.machine.fetch_bank() };
                a.goto_disasm(bank, addr_of(l));
                cx.notify();
            });
        }
    }

    fn select(&mut self, l: Loc, cx: &mut Context<Self>) {
        self.sel = Some(l);
        self.goto(l, cx);
    }

    /// Runs an analysis command through the session.
    fn run(&self, cmd: Command, cx: &mut Context<Self>) -> Result<Value, String> {
        let Some(a) = self.app.upgrade() else { return Err("No ROM".into()) };
        a.update(cx, |a, _| a.machine.analysis_command(cmd))
    }

    fn run_slice(&mut self, cx: &mut Context<Self>) {
        let text = self.slice_input.read(cx).value().trim().to_string();
        self.slice = Some(match Addr::parse_loose(&text) {
            Ok(addr) => self.run(Command::Slice { addr, len: 2 }, cx),
            Err(_) => Err(format!("Not an address: {text}")),
        });
    }

    fn scan_step(&mut self, op: ValueOp, cx: &mut Context<Self>) {
        let width = if self.scan_word { 2 } else { 1 };
        self.scan = Some(self.run(Command::FindValue { op, width, signed: false }, cx));
    }

    /// What the side shows of the selected function.
    fn side_data(&self, p: &Program, executed: &[u32]) -> Option<SideData> {
        let f = self.sel.and_then(|e| p.function(e))?;
        let (callers, callees) = p.neighbours(f);
        let lookup = |t: Loc| p.function(t).and_then(|g| g.lookup).map(|l| format!("lookup {}", l.name())).unwrap_or_default();
        let callees: Vec<(Loc, Loc, String)> = callees.into_iter().map(|(t, s)| (t, s, lookup(t))).collect();
        let all_refs = p.xrefs_to(f.entry, 1);
        let refs: Vec<_> = all_refs.iter().take(REFS_MAX).map(|x| (x.from, x.kind.name())).collect();
        let blocks: Vec<_> = f
            .blocks
            .iter()
            .map(|&bi| &p.blocks[bi as usize])
            .map(|b| (b.start, b.end.saturating_sub(1), b.instructions, executed.get(b.start as usize).copied().unwrap_or(0)))
            .collect();
        let mut names = std::collections::BTreeMap::new();
        for l in callers.iter().flat_map(|c| [c.0, c.1]).chain(callees.iter().flat_map(|c| [c.0, c.1])).chain(std::iter::once(f.entry)) {
            names.entry(l).or_insert_with(|| short(p, l));
        }
        for &(l, _) in &refs {
            names.entry(l).or_insert_with(|| short(p, l));
        }
        for &(s, e, _, _) in &blocks {
            names.entry(s).or_insert_with(|| short(p, s));
            names.entry(e).or_insert_with(|| short(p, e));
        }
        Some(SideData { entry: f.entry, instructions: f.instructions, bytes: f.bytes, callers, callees, refs, refs_total: all_refs.len(), blocks, names })
    }

    fn side(&self, d: Option<SideData>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (c, muted) = (t.c, t.c.muted);
        let mut side = v_flex().id("prog-side").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.side_scroll).p_2().gap_1();
        let link = |id: (&'static str, usize), text: String, at: Loc, select: bool, cx: &mut Context<Self>| {
            div().id(id).px_1().rounded(px(t.r)).cursor_pointer().hover(|s| s.bg(c.hover)).font_family(theme::mono()).child(text).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if select {
                    this.select(at, cx);
                } else {
                    this.goto(at, cx);
                }
                cx.notify();
            }))
        };
        let Some(d) = d else {
            return side.child(div().text_color(muted).child("Select a function"));
        };
        let name = |l: &Loc| d.names.get(l).cloned().unwrap_or_default();
        side = side
            .child(div().font_family(theme::mono()).child(format!("{}  {} instructions, {} bytes", name(&d.entry), d.instructions, d.bytes)))
            .child(theme::section_tip("Call graph", "prog-graph", glossary::text("prog.Call graph")))
            .child(self.graph(&d, cx))
            .child(theme::section_tip("Called from", "prog-callers", glossary::text("prog.Called from")));
        if d.callers.is_empty() {
            side = side.child(div().text_color(muted).child("No calls (entered another way)"));
        }
        for (i, (owner, site)) in d.callers.iter().enumerate() {
            side = side.child(link(("prog-caller", i), format!("{}  at {}", name(owner), name(site)), *owner, true, cx));
        }
        side = side.child(theme::section_tip("Calls", "prog-callees", glossary::text("prog.Calls")));
        if d.callees.is_empty() {
            side = side.child(div().text_color(muted).child("None"));
        }
        for (i, (target, site, role)) in d.callees.iter().enumerate() {
            side = side.child(link(("prog-callee", i), format!("{}  at {}  {role}", name(target), name(site)), *target, true, cx));
        }
        side = side.child(theme::section_tip("References", "prog-refs", glossary::text("prog.References")));
        for (i, (from, kind)) in d.refs.iter().enumerate() {
            side = side.child(link(("prog-ref", i), format!("{}  {kind}", name(from)), *from, false, cx));
        }
        if d.refs_total > d.refs.len() {
            side = side.child(div().text_color(muted).child(format!("{} more", d.refs_total - d.refs.len())));
        }
        side = side.child(theme::section_tip("Blocks", "prog-blocks", glossary::text("prog.Blocks")));
        let max = d.blocks.iter().map(|b| b.3).max().unwrap_or(0).max(1);
        for (i, &(start, last, ins, hits)) in d.blocks.iter().enumerate() {
            let tint = (hits > 0).then(|| t.heat(((hits as f64).ln_1p() / (max as f64).ln_1p()).clamp(0.0, 1.0)));
            side = side.child(
                h_flex()
                    .id(("prog-block", i))
                    .gap_2()
                    .px_1()
                    .cursor_pointer()
                    .font_family(theme::mono())
                    .when_some(tint, |el, h| el.bg(h))
                    .hover(|s| s.bg(c.hover))
                    .child(div().w(px(theme::mono_w(15, t.t_ui))).flex_none().child(format!("{}-{}", name(&start), name(&last).rsplit(':').next().unwrap_or_default())))
                    .child(div().w(px(60.)).flex_none().text_color(muted).child(format!("{ins} ins")))
                    .child(div().child(if hits > 0 { hits.to_string() } else { String::new() }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.goto(start, cx);
                        cx.notify();
                    })),
            );
        }
        side
    }

    /// The call graph around the function: its callers in a column on the left, it in the middle,
    /// its callees on the right, a line from each caller to it and from it to each callee. Up to
    /// [`GRAPH_MAX`] a side; a click on a node selects that function.
    fn graph(&self, d: &SideData, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let c = t.c;
        let name = |l: &Loc| d.names.get(l).cloned().unwrap_or_default();
        let mut callers: Vec<Loc> = d.callers.iter().map(|x| x.0).collect();
        callers.sort_unstable();
        callers.dedup();
        let mut callees: Vec<(Loc, String)> = d.callees.iter().map(|x| (x.0, x.2.clone())).collect();
        callees.sort_by_key(|x| x.0);
        callees.dedup_by_key(|x| x.0);
        let (more_l, more_r) = (callers.len().saturating_sub(GRAPH_MAX), callees.len().saturating_sub(GRAPH_MAX));
        callers.truncate(GRAPH_MAX);
        callees.truncate(GRAPH_MAX);
        let row = t.row + 6.0;
        let node_w = theme::mono_w(22, t.t_note) + 12.0;
        let gap = 60.0;
        let col = [0.0, node_w + gap, 2.0 * (node_w + gap)];
        let nodes_h = callers.len().max(callees.len()).max(1) as f32 * row;
        // The "more" nodes sit in a row of their own under the columns.
        let h = nodes_h + if more_l > 0 || more_r > 0 { row } else { 0.0 } + 4.0;
        let mid_y = (nodes_h - row) / 2.0;
        let y = move |i: usize, n: usize| (nodes_h - n as f32 * row) / 2.0 + i as f32 * row;
        let (nl, nr) = (callers.len(), callees.len());
        let line: Hsla = c.border_strong.into();
        let edges = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let at = |x: f32, yy: f32| point(b.origin.x + px(x), b.origin.y + px(yy + row / 2.0 - 2.0));
                let mut draw = |from: Point<Pixels>, to: Point<Pixels>| {
                    // A level edge is a 1 px bar: a stroked path with no height draws nothing.
                    if (from.y - to.y).abs() < px(0.5) {
                        window.paint_quad(fill(Bounds { origin: point(from.x, from.y), size: size(to.x - from.x, px(1.)) }, line));
                        return;
                    }
                    let mut p = PathBuilder::stroke(px(1.));
                    p.move_to(from);
                    p.line_to(to);
                    if let Ok(path) = p.build() {
                        window.paint_path(path, line);
                    }
                };
                for i in 0..nl {
                    draw(at(col[0] + node_w, y(i, nl)), at(col[1], mid_y));
                }
                for i in 0..nr {
                    draw(at(col[1] + node_w, mid_y), at(col[2], y(i, nr)));
                }
            },
        )
        .absolute()
        .size_full();
        let node = |id: (&'static str, usize), x: f32, yy: f32, text: String, target: Option<Loc>, strong: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .absolute()
                .left(px(x))
                .top(px(yy))
                .w(px(node_w))
                .h(px(row - 4.0))
                .px_1()
                .flex()
                .items_center()
                .rounded(px(t.r))
                .border_1()
                .border_color(if strong { c.accent } else { c.border_strong })
                .bg(if strong { c.selected } else { c.raised })
                .when(strong, |d| d.text_color(c.on_selected))
                .font_family(theme::mono())
                .text_size(px(t.t_note))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
                .when_some(target, |el, a| {
                    el.cursor_pointer().hover(|s| s.border_color(c.accent)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select(a, cx);
                        cx.notify();
                    }))
                })
        };
        let mut g = div().relative().w(px(col[2] + node_w)).h(px(h)).child(edges);
        for (i, a) in callers.iter().enumerate() {
            g = g.child(node(("prog-g-caller", i), col[0], y(i, nl), name(a), Some(*a), false, cx));
        }
        g = g.child(node(("prog-g-self", 0), col[1], mid_y, name(&d.entry), None, true, cx));
        for (i, (a, role)) in callees.iter().enumerate() {
            g = g.child(node(("prog-g-callee", i), col[2], y(i, nr), format!("{} {role}", name(a)), Some(*a), false, cx));
        }
        if more_l > 0 {
            g = g.child(node(("prog-g-more-l", 0), col[0], nodes_h, format!("{more_l} more"), None, false, cx));
        }
        if more_r > 0 {
            g = g.child(node(("prog-g-more-r", 0), col[2], nodes_h, format!("{more_r} more"), None, false, cx));
        }
        if nl == 0 {
            g = g.child(div().absolute().left(px(col[0])).top(px(mid_y)).text_color(c.muted).child("No callers"));
        }
        div().child(g)
    }

    fn tools(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let (c, muted) = (t.c, t.c.muted);
        let label_w = 150.0;
        let mut tools = v_flex().p_2().gap_1().border_t_1().border_color(theme::border()).bg(c.surface);
        // Slice.
        tools = tools.child(
            h_flex()
                .gap_2()
                .child(div().w(px(label_w)).flex_none().child(theme::section_tip("Slice", "prog-slice", glossary::text("prog.Slice"))))
                .child(div().w(px(100.)).child(Input::new(&self.slice_input).xsmall().font_family(t.mono)))
                .child(theme::tipped(
                    "prog-slice-go-tip",
                    Button::new("prog-slice-go").xsmall().label("Slice").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.run_slice(cx);
                        cx.notify();
                    })),
                    theme::gloss("prog.Slice"),
                )),
        );
        match &self.slice {
            Some(Ok(v)) => {
                let num = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
                let cal = v.get("calibration").and_then(Value::as_list).unwrap_or(&[]);
                let looked: Vec<String> = cal
                    .iter()
                    .filter(|h| h.get("via").and_then(Value::as_str) != Some("read"))
                    .map(|h| h.get("entry").and_then(Value::as_str).or_else(|| h.get("addr").and_then(Value::as_str)).unwrap_or_default().to_string())
                    .collect();
                let unresolved = v.get("unresolved_lookups").and_then(Value::as_list).map_or(0, |l| l.len());
                tools = tools.child(div().text_color(c.text_2).child(format!(
                    "{}: {} instructions, {} RAM bytes, {} calibration addresses ({} tables and curves){}{}",
                    v.get("addr").and_then(Value::as_str).unwrap_or_default(),
                    num("instructions"),
                    num("ram_bytes"),
                    cal.len(),
                    looked.len(),
                    if unresolved > 0 { format!(", {unresolved} lookup calls with the address in a register") } else { String::new() },
                    if v.get("truncated").and_then(Value::as_bool) == Some(true) { ", cut short" } else { "" }
                )));
                tools = tools.child(
                    div()
                        .id("prog-slice-list")
                        .max_h(px(5.0 * t.row))
                        .overflow_y_scroll()
                        .track_scroll(&self.slice_scroll)
                        .font_family(theme::mono())
                        .text_size(px(t.t_note))
                        .text_color(muted)
                        .child(looked.join("  ")),
                );
            }
            Some(Err(e)) => tools = tools.child(div().text_color(c.error).child(e.clone())),
            None => {}
        }
        // RAM value search.
        let step = |id: &'static str, label: &'static str, op: ValueOp, cx: &mut Context<Self>| {
            Button::new(id).xsmall().label(label).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.scan_step(op, cx);
                cx.notify();
            }))
        };
        let value = |this: &Self, cx: &App| this.value_input.read(cx).value().trim().parse::<f64>().ok();
        let ops = h_flex()
            .gap_1()
            .child(div().w(px(label_w)).flex_none().child(theme::section_tip("Find a RAM value", "prog-scan", glossary::text("prog.Find a RAM value"))))
            .child(theme::segmented(
                "prog-scan-width",
                vec![theme::Segment::new("Byte").about(glossary::text("prog.Byte")), theme::Segment::new("Word").about(glossary::text("prog.Word"))],
                Some(usize::from(self.scan_word)),
                true,
                44.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.scan_word = *ix == 1;
                    cx.notify();
                }),
            ))
            .child(theme::tipped("prog-scan-start-tip", step("prog-scan-start", "Start", ValueOp::Start, cx), theme::gloss("prog.Start")))
            .child(theme::tipped("prog-scan-changed-tip", step("prog-scan-changed", "Changed", ValueOp::Changed, cx), theme::gloss("prog.Changed")))
            .child(theme::tipped("prog-scan-same-tip", step("prog-scan-same", "Same", ValueOp::Unchanged, cx), theme::gloss("prog.Same")))
            .child(theme::tipped("prog-scan-up-tip", step("prog-scan-up", "Up", ValueOp::Increased, cx), theme::gloss("prog.Up")))
            .child(theme::tipped("prog-scan-down-tip", step("prog-scan-down", "Down", ValueOp::Decreased, cx), theme::gloss("prog.Down")))
            .child(div().w(px(70.)).child(Input::new(&self.value_input).xsmall().font_family(t.mono)))
            .child(theme::tipped(
                "prog-scan-times-tip",
                Button::new("prog-scan-times").xsmall().label("Times").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(k) = value(this, cx) {
                        this.scan_step(ValueOp::Ratio { ratio: k, tolerance: 0.03 }, cx);
                    }
                    cx.notify();
                })),
                theme::gloss("prog.Times"),
            ))
            .child(theme::tipped(
                "prog-scan-equals-tip",
                Button::new("prog-scan-equals").xsmall().label("Equals").on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(v) = value(this, cx) {
                        this.scan_step(ValueOp::Equals(v), cx);
                    }
                    cx.notify();
                })),
                theme::gloss("prog.Equals"),
            ));
        tools = tools.child(ops);
        match &self.scan {
            Some(Ok(v)) => {
                let cands = v.get("candidates").and_then(Value::as_list).unwrap_or(&[]);
                let list: Vec<String> = cands
                    .iter()
                    .take(CANDS_MAX)
                    .map(|c| {
                        let a = c.get("addr").and_then(Value::as_str).unwrap_or_default().trim_start_matches("0x");
                        let n = c.get("value").and_then(Value::as_i64).unwrap_or(0);
                        match c.get("name").and_then(Value::as_str) {
                            Some(name) => format!("{a}={n} {name}"),
                            None => format!("{a}={n}"),
                        }
                    })
                    .collect();
                tools = tools
                    .child(div().text_color(c.text_2).child(format!(
                        "Step {}: {} candidates",
                        v.get("step").and_then(Value::as_i64).unwrap_or(0),
                        v.get("count").and_then(Value::as_i64).unwrap_or(0)
                    )))
                    .child(div().font_family(theme::mono()).text_size(px(t.t_note)).text_color(muted).child(list.join("  ")));
            }
            Some(Err(e)) => tools = tools.child(div().text_color(c.error).child(e.clone())),
            None => {}
        }
        tools
    }
}

impl Render for ProgramWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        let mut rows = Vec::new();
        let mut data = None;
        let mut names: Vec<String> = Vec::new();
        if let Some(a) = self.app.upgrade() {
            let m = &a.read(cx).machine;
            // A new image: the selection and the results were the old one's.
            if m.generation() != self.generation {
                self.generation = m.generation();
                self.sel = None;
                self.slice = None;
                self.scan = None;
            }
            if let Some(p) = m.program() {
                let executed = m.executed();
                rows = fn_rows(p, executed);
                if self.ran_only {
                    rows.retain(|r| r.hits > 0);
                }
                names = rows.iter().map(|r| short(p, r.entry)).collect();
                data = self.side_data(p, executed);
            }
        }
        let side = self.side(data, cx);
        let entry_w = theme::mono_w(if names.iter().any(|n| n.contains(':')) { 7 } else { 5 }, t.t_ui);
        let mut list = v_flex().id("prog-functions").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.list_scroll).px_1();
        for (i, (r, name)) in rows.iter().zip(names).enumerate() {
            let entry = r.entry;
            let selected = self.sel == Some(entry);
            list = list.child(
                h_flex()
                    .id(("prog-fn", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(c.selected).text_color(c.on_selected))
                    .when(!selected, |d| d.hover(|s| s.bg(c.hover)))
                    .font_family(theme::mono())
                    .child(div().w(px(entry_w)).flex_none().child(name))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(r.what.clone()))
                    .child(div().w(px(40.)).flex_none().text_right().child(r.instructions.to_string()))
                    .child(div().w(px(70.)).flex_none().text_right().text_color(theme::row_text(t, c.muted, selected)).child(if r.hits > 0 { r.hits.to_string() } else { String::new() }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select(entry, cx);
                        cx.notify();
                    })),
            );
        }
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_3()
            .bg(c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(div().id("prog-count").font_family(theme::mono()).text_color(c.text_2).child(format!("{} functions", rows.len())).tooltip(theme::gloss("prog.Functions")))
            .child(div().id("prog-cols").text_color(c.muted).child("Entry, entered from, instructions, runs").tooltip(theme::gloss("prog.Runs")))
            .child(theme::tipped("prog-find-tip", div().w(px(130.)).child(Input::new(&self.find_input).xsmall().font_family(t.mono)), theme::gloss("prog.Find function")))
            .when_some(self.find_error.clone(), |d, e| d.child(div().text_color(c.error).child(e)))
            .child(theme::tipped(
                "prog-ran-tip",
                Checkbox::new("prog-ran").xsmall().tab_stop(false).label("Ran only").checked(self.ran_only).on_click(cx.listener(|this, v: &bool, _, cx| {
                    this.ran_only = *v;
                    cx.notify();
                })),
                theme::gloss("prog.Ran only"),
            ));
        let tools = self.tools(cx);
        let root = v_flex().id("program-window").key_context("EecUi").track_focus(&self.focus).on_action(cx.listener(|this, _: &app::Blur, window, cx| window.focus(&this.focus, cx)));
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
                    .child(v_flex().w(px(400.)).flex_none().h_full().bg(c.list).border_r_1().border_color(theme::border()).child(list).vertical_scrollbar(&self.list_scroll))
                    .child(v_flex().flex_1().min_w_0().h_full().child(side)),
            )
            .child(tools)
    }
}

#[cfg(test)]
mod tests {
    use super::{fn_rows, short};
    use crate::machine::Rom;
    use eec_emu::session::{Command, Value, ValueOp};
    use std::path::PathBuf;

    fn machine(rel: &str) -> Option<crate::machine::Machine> {
        let corpus = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations"));
        if !corpus.is_dir() {
            return None;
        }
        let rom = Rom::from_path(corpus.join(rel)).expect("the image is in the corpus");
        let mut m = crate::test_library::machine();
        m.load(rom).expect("it loads");
        Some(m)
    }

    /// The window's views on A9L: functions with their runs, each caller of the table routine
    /// listing it among its callees at that site, and the slice and value search through the
    /// session.
    #[test]
    fn functions_and_their_neighbours_on_a9l() {
        let Some(mut m) = machine("GUFB/roms/A9L.bin") else { return };
        let one_second = m.states_per_second();
        m.run(one_second, u64::MAX, || false);
        let p = m.program().unwrap();
        let rows = fn_rows(p, m.executed());
        assert_eq!(rows.len(), p.functions.len());
        assert!(rows.iter().any(|r| r.entry == 0x2000 && r.what.contains("reset") && r.hits > 0), "the reset path ran");
        assert!(rows.iter().any(|r| r.what == "lookup table"));
        let lookup = p.functions.iter().find(|f| f.lookup == Some(eec_emu::program::LookupRole::Table)).unwrap();
        let (callers, _) = p.neighbours(lookup);
        assert!(!callers.is_empty());
        let (owner, site) = callers[0];
        let (_, callees) = p.neighbours(p.function(owner).unwrap());
        assert!(callees.iter().any(|&(t, s)| t == lookup.entry && s == site));
        let name = short(p, lookup.entry);
        assert!(name.len() == 4 && u16::from_str_radix(&name, 16).is_ok(), "{name}");
        let v = m.analysis_command(Command::Slice { addr: eec_emu::addr::Addr { bank: None, addr: 0x029A }, len: 2 }).unwrap();
        let cal = v.get("calibration").and_then(Value::as_list).unwrap();
        assert!(cal.iter().any(|c| c.get("entry").and_then(Value::as_str) == Some("table.spark_base")));
        let v = m.analysis_command(Command::FindValue { op: ValueOp::Start, width: 2, signed: false }).unwrap();
        assert!(v.get("count").and_then(Value::as_i64).unwrap() > 4000);
        // Only the analysis commands go through this door.
        assert!(m.analysis_command(Command::Reset).is_err());
    }

    /// On an 8065 the window writes each location with its bank, and the lookup entry 8:271D has
    /// callers in banks 0, 8 and 9.
    #[test]
    fn locations_carry_their_bank_on_ruth() {
        let Some(m) = machine("ATAFF/roms/RUTH.bin") else { return };
        let p = m.program().unwrap();
        let f = p.function(eec_emu::program::loc_of(Some(8), 0x271D)).unwrap();
        assert_eq!(short(p, f.entry), "8:271D");
        let (callers, _) = p.neighbours(f);
        let banks: std::collections::BTreeSet<String> = callers.iter().map(|&(e, _)| short(p, e).split(':').next().unwrap().to_string()).collect();
        assert_eq!(banks, ["0", "8", "9"].into_iter().map(String::from).collect());
    }
}
