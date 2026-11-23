//! The Program window (`docs/plans/analysis-workbench.md` AN1, §1.2): the program database as
//! views. The functions list (with how often each ran while coverage counts), and for the selected
//! function its callers and callees (the call graph around it), the references to its entry,
//! and its blocks tinted by how often they ran; a click goes to the code in the main window.
//! Below, a backward slice from a variable to the calibration feeding it, and a RAM value search
//! over time. Everything comes from the core (`eec_emu::program`, `eec_emu::slice`,
//! `eec_emu::session::ScanOp`); this file draws it.

use crate::app::{self as app, EecApp};
use crate::glossary;
use crate::theme;
use eec_emu::program::{Function, Program};
use eec_emu::session::ScanOp;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(250);
/// The most callers or callees the call graph draws a side.
const GRAPH_MAX: usize = 12;

/// A function as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct FnRow {
    pub entry: u16,
    /// Where it is entered from (reset, a vector, a call) or the lookup routine it is.
    pub what: String,
    pub instructions: usize,
    pub calls: usize,
    pub callers: usize,
    /// Executions of its instructions while coverage counted.
    pub hits: u64,
}

/// The functions list from the program database (and the coverage counts, when on).
pub fn fn_rows(p: &Program, coverage: Option<&[u32]>) -> Vec<FnRow> {
    p.functions
        .iter()
        .map(|f| FnRow {
            entry: f.entry,
            what: f.lookup.map_or_else(|| f.origins.iter().map(|o| o.name()).collect::<Vec<_>>().join(", "), |l| format!("lookup {}", l.name())),
            instructions: f.instructions,
            calls: f.calls.len(),
            callers: f.callers.len(),
            hits: coverage.map_or(0, |c| fn_hits(p, f, c)),
        })
        .collect()
}

fn fn_hits(p: &Program, f: &Function, c: &[u32]) -> u64 {
    f.blocks.iter().map(|&b| &p.blocks[b as usize]).map(|b| c.get(b.start as usize).copied().unwrap_or(0) as u64).sum()
}

/// The functions that call `f` (their entries, by call site) and that `f` calls.
pub fn neighbours(p: &Program, f: &Function) -> (Vec<(u16, u16)>, Vec<(u16, u16)>) {
    let owner = |site: u16| p.functions_at(site).first().map_or(site, |g| g.entry);
    let callers = f.callers.iter().map(|&i| &p.calls[i as usize]).map(|c| (owner(c.site), c.site)).collect();
    let mut callees: Vec<(u16, u16)> = f.calls.iter().map(|&i| &p.calls[i as usize]).map(|c| (c.target, c.site)).collect();
    callees.sort();
    (callers, callees)
}

/// The selected function as the side shows it.
struct SideData {
    entry: u16,
    instructions: usize,
    bytes: usize,
    callers: Vec<(u16, u16)>,
    /// (target, site, " lookup ..." when it is one).
    callees: Vec<(u16, u16, String)>,
    refs: Vec<(u16, String)>,
    /// (start, last byte, instructions, executions).
    blocks: Vec<(u16, u16, usize, u32)>,
    counted: bool,
}

/// The RAM value search of the window.
struct Scan {
    width: u8,
    cands: Vec<(u16, i64)>,
    steps: u32,
}

pub struct ProgramWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    sel: Option<u16>,
    ran_only: bool,
    list_scroll: ScrollHandle,
    side_scroll: ScrollHandle,
    slice_input: Entity<InputState>,
    slice: Option<Result<(u16, eec_emu::slice::Slice), String>>,
    value_input: Entity<InputState>,
    scan: Option<Scan>,
    scan_word: bool,
    _refresh: Task<()>,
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
        // Coverage counts while the window is open, and stops (with its cost) when it closes.
        if let Some(a) = app.upgrade() {
            a.update(cx, |a, _| a.machine.set_coverage(true));
        }
        cx.on_release(|this: &mut ProgramWindow, cx: &mut App| {
            if let Some(a) = this.app.upgrade() {
                // The disassembly's coverage bar may still want the counts.
                a.update(cx, |a, _| {
                    let keep = a.coverage_on;
                    a.machine.set_coverage(keep);
                });
            }
        })
        .detach();
        ProgramWindow {
            app,
            focus,
            sel: None,
            ran_only: false,
            list_scroll: ScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
            slice_input: cx.new(|cx| InputState::new(window, cx).placeholder("Address")),
            slice: None,
            value_input: cx.new(|cx| InputState::new(window, cx).placeholder("Value")),
            scan: None,
            scan_word: true,
            _refresh: refresh,
        }
    }

    fn goto(&self, addr: u16, cx: &mut Context<Self>) {
        if let Some(a) = self.app.upgrade() {
            a.update(cx, |a, cx| {
                a.goto_disasm(addr);
                cx.notify();
            });
        }
    }

    fn run_slice(&mut self, cx: &mut Context<Self>) {
        let text = self.slice_input.read(cx).value().trim().to_string();
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let addr = text.trim_start_matches("0x").trim_start_matches("0X");
        self.slice = Some(match u16::from_str_radix(addr, 16) {
            Ok(a) => m.slice(a, 2).map(|s| (a, s)).ok_or_else(|| "No ROM".to_string()),
            Err(_) => Err(format!("Not an address: {text}")),
        });
    }

    fn scan_step(&mut self, op: ScanOp, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let Some(cpu) = m.cpu.as_ref() else { return };
        let bus = &cpu.bus;
        let width = self.scan.as_ref().map_or(if self.scan_word { 2 } else { 1 }, |s| s.width);
        let read = |a: u16| if width == 1 { bus.peek8(a) as i64 } else { bus.peek16(a) as i64 };
        match (op, self.scan.take()) {
            (ScanOp::Start, _) | (_, None) => {
                let step = if width == 2 { 2 } else { 1 };
                self.scan = Some(Scan { width, cands: (0x18u16..bus.rom_start).step_by(step).map(|a| (a, read(a))).collect(), steps: 1 });
            }
            (op, Some(mut s)) => {
                s.cands = s.cands.into_iter().filter_map(|(a, last)| {
                    let now = read(a);
                    op.keeps(last, now).then_some((a, now))
                }).collect();
                s.steps += 1;
                self.scan = Some(s);
            }
        }
    }

    /// What the side shows of the selected function, copied out of the machine.
    fn side_data(&self, p: &Program, coverage: Option<&[u32]>) -> Option<SideData> {
        let f = self.sel.and_then(|e| p.function(e))?;
        let (callers, callees) = neighbours(p, f);
        let callees = callees.into_iter().map(|(t, s)| (t, s, p.function(t).and_then(|g| g.lookup).map(|l| format!("  lookup {}", l.name())).unwrap_or_default())).collect();
        let refs = p.xrefs_to(f.entry, 1).iter().take(40).map(|x| (x.from, format!("{:?}", x.kind))).collect();
        let blocks = f
            .blocks
            .iter()
            .map(|&bi| &p.blocks[bi as usize])
            .map(|b| (b.start, b.end.saturating_sub(1).min(0xFFFF) as u16, b.instructions, coverage.and_then(|cv| cv.get(b.start as usize)).copied().unwrap_or(0)))
            .collect();
        Some(SideData { entry: f.entry, instructions: f.instructions, bytes: f.bytes, callers, callees, refs, blocks, counted: coverage.is_some() })
    }

    fn side(&self, d: Option<SideData>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (c, muted) = (t.c, t.c.muted);
        let mut side = v_flex().id("prog-side").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.side_scroll).p_2().gap_1();
        let link = |id: (&'static str, usize), text: String, addr: u16, select: bool, cx: &mut Context<Self>| {
            div().id(id).px_1().rounded(px(t.r)).cursor_pointer().hover(|s| s.bg(c.hover)).font_family(theme::mono()).child(text).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if select {
                    this.sel = Some(addr);
                }
                this.goto(addr, cx);
                cx.notify();
            }))
        };
        let Some(d) = d else {
            return side.child(div().text_color(muted).child("Select a function"));
        };
        side = side
            .child(div().font_family(theme::mono()).child(format!("{:04X}  {} instructions, {} bytes", d.entry, d.instructions, d.bytes)))
            .child(theme::section_tip("Call graph", "prog-graph", glossary::text("prog.Call graph")))
            .child(self.graph(&d, cx))
            .child(theme::section_tip("Called from", "prog-callers", glossary::text("prog.Called from")));
        if d.callers.is_empty() {
            side = side.child(div().text_color(muted).child("Not called (an entry)"));
        }
        for (i, (owner, site)) in d.callers.iter().enumerate() {
            side = side.child(link(("prog-caller", i), format!("{owner:04X}  at {site:04X}"), *owner, true, cx));
        }
        side = side.child(theme::section_tip("Calls", "prog-callees", glossary::text("prog.Calls")));
        for (i, (target, site, role)) in d.callees.iter().enumerate() {
            side = side.child(link(("prog-callee", i), format!("{target:04X}  at {site:04X}{role}"), *target, true, cx));
        }
        side = side.child(theme::section_tip("References", "prog-refs", glossary::text("prog.References")));
        for (i, (from, kind)) in d.refs.iter().enumerate() {
            side = side.child(link(("prog-ref", i), format!("{from:04X}  {kind}"), *from, false, cx));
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
                    .child(div().w(px(90.)).child(format!("{start:04X}-{last:04X}")))
                    .child(div().w(px(60.)).text_color(muted).child(format!("{ins} ins")))
                    .child(div().child(if d.counted { hits.to_string() } else { String::new() }))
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
        let mut callers: Vec<u16> = d.callers.iter().map(|x| x.0).collect();
        callers.dedup();
        let mut callees: Vec<(u16, String)> = d.callees.iter().map(|x| (x.0, x.2.trim().to_string())).collect();
        callees.dedup_by_key(|x| x.0);
        let (more_l, more_r) = (callers.len().saturating_sub(GRAPH_MAX), callees.len().saturating_sub(GRAPH_MAX));
        callers.truncate(GRAPH_MAX);
        callees.truncate(GRAPH_MAX);
        const ROW: f32 = 24.0;
        const NODE_W: f32 = 150.0;
        const COL: [f32; 3] = [0.0, 210.0, 420.0];
        let rows = callers.len().max(callees.len()).max(1) + usize::from(more_l > 0 || more_r > 0);
        let h = rows as f32 * ROW + 4.0;
        let mid_y = (h - ROW) / 2.0;
        let y = move |i: usize, n: usize| (h - n as f32 * ROW) / 2.0 + i as f32 * ROW;
        let (nl, nr) = (callers.len(), callees.len());
        let line: Hsla = c.border_strong.into();
        let edges = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let at = |x: f32, yy: f32| point(b.origin.x + px(x), b.origin.y + px(yy + ROW / 2.0 - 2.0));
                let mut draw = |from: Point<Pixels>, to: Point<Pixels>| {
                    let mut p = PathBuilder::stroke(px(1.));
                    p.move_to(from);
                    p.line_to(to);
                    if let Ok(path) = p.build() {
                        window.paint_path(path, line);
                    }
                };
                for i in 0..nl {
                    draw(at(COL[0] + NODE_W, y(i, nl)), at(COL[1], mid_y));
                }
                for i in 0..nr {
                    draw(at(COL[1] + NODE_W, mid_y), at(COL[2], y(i, nr)));
                }
            },
        )
        .absolute()
        .size_full();
        let node = |id: (&'static str, usize), x: f32, yy: f32, text: String, target: Option<u16>, strong: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .absolute()
                .left(px(x))
                .top(px(yy))
                .w(px(NODE_W))
                .h(px(ROW - 4.0))
                .px_1()
                .rounded(px(t.r))
                .border_1()
                .border_color(if strong { c.accent } else { c.border_strong })
                .bg(if strong { c.selected } else { c.raised })
                .font_family(theme::mono())
                .text_size(px(t.t_note))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
                .when_some(target, |el, a| {
                    el.cursor_pointer().hover(|s| s.border_color(c.accent)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.sel = Some(a);
                        this.goto(a, cx);
                        cx.notify();
                    }))
                })
        };
        let mut g = div().relative().w(px(COL[2] + NODE_W)).h(px(h)).child(edges);
        for (i, a) in callers.iter().enumerate() {
            g = g.child(node(("prog-g-caller", i), COL[0], y(i, nl), format!("{a:04X}"), Some(*a), false, cx));
        }
        g = g.child(node(("prog-g-self", 0), COL[1], mid_y, format!("{:04X}", d.entry), None, true, cx));
        for (i, (a, role)) in callees.iter().enumerate() {
            g = g.child(node(("prog-g-callee", i), COL[2], y(i, nr), format!("{a:04X} {role}"), Some(*a), false, cx));
        }
        if more_l > 0 {
            g = g.child(node(("prog-g-more-l", 0), COL[0], h - ROW, format!("+{more_l} more"), None, false, cx));
        }
        if more_r > 0 {
            g = g.child(node(("prog-g-more-r", 0), COL[2], h - ROW, format!("+{more_r} more"), None, false, cx));
        }
        if nl == 0 {
            g = g.child(div().absolute().left(px(COL[0])).top(px(mid_y)).text_color(c.muted).child("an entry"));
        }
        div().child(g)
    }

    fn tools(&self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let (c, muted) = (t.c, t.c.muted);
        let mut tools = v_flex().p_2().gap_1().border_t_1().border_color(theme::border()).bg(c.surface);
        // Slice.
        tools = tools.child(
            h_flex()
                .gap_2()
                .child(div().w(px(150.)).flex_none().child(theme::section_tip("Slice", "prog-slice", glossary::text("prog.Slice"))))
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
            Some(Ok((a, s))) => {
                let tables: Vec<String> = s.cal.values().filter(|h| h.via != eec_emu::slice::Via::Read).map(|h| format!("{:04X}", h.addr)).collect();
                tools = tools.child(div().text_color(c.text_2).child(format!(
                    "{a:04X}: {} instructions, {} RAM bytes, {} calibration addresses ({} tables and curves){}",
                    s.instructions.len(),
                    s.ram.len(),
                    s.cal.len(),
                    tables.len(),
                    if s.truncated { ", cut short" } else { "" }
                )));
                tools = tools.child(div().font_family(theme::mono()).text_size(px(t.t_note)).text_color(muted).child(tables.join(" ")));
            }
            Some(Err(e)) => tools = tools.child(div().text_color(c.error).child(e.clone())),
            None => {}
        }
        // RAM value search.
        let mut ops = h_flex()
            .gap_1()
            .child(div().w(px(150.)).flex_none().child(theme::section_tip("Find a RAM value", "prog-scan", glossary::text("prog.Find a RAM value"))))
            .child(theme::segmented(
                "prog-scan-width",
                vec![theme::Segment::new("Byte"), theme::Segment::new("Word")],
                Some(usize::from(self.scan_word)),
                self.scan.is_none(),
                44.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.scan_word = *ix == 1;
                    cx.notify();
                }),
            ));
        let step = |id: &'static str, label: &'static str, op: ScanOp, cx: &mut Context<Self>| {
            Button::new(id).xsmall().label(label).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.scan_step(op, cx);
                cx.notify();
            }))
        };
        ops = ops
            .child(theme::tipped("prog-scan-start-tip", step("prog-scan-start", "Start", ScanOp::Start, cx), theme::gloss("prog.Start")))
            .child(step("prog-scan-changed", "Changed", ScanOp::Changed, cx))
            .child(step("prog-scan-same", "Same", ScanOp::Unchanged, cx))
            .child(step("prog-scan-up", "Up", ScanOp::Increased, cx))
            .child(step("prog-scan-down", "Down", ScanOp::Decreased, cx))
            .child(div().w(px(70.)).child(Input::new(&self.value_input).xsmall().font_family(t.mono)))
            .child(theme::tipped(
                "prog-scan-times-tip",
                Button::new("prog-scan-times").xsmall().label("Times").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Ok(k) = this.value_input.read(cx).value().trim().parse::<f64>() {
                        this.scan_step(ScanOp::Ratio { ratio: k, tolerance: 0.03 }, cx);
                    }
                    cx.notify();
                })),
                theme::gloss("prog.Times"),
            ))
            .child(theme::tipped(
                "prog-scan-equals-tip",
                Button::new("prog-scan-equals").xsmall().label("Equals").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Ok(v) = this.value_input.read(cx).value().trim().parse::<f64>() {
                        this.scan_step(ScanOp::Equals(v), cx);
                    }
                    cx.notify();
                })),
                theme::gloss("prog.Equals"),
            ));
        tools = tools.child(ops);
        if let Some(s) = &self.scan {
            let list: Vec<String> = s.cands.iter().take(24).map(|(a, v)| format!("{a:04X}={v}")).collect();
            tools = tools
                .child(div().text_color(c.text_2).child(format!("Step {}: {} candidates", s.steps, s.cands.len())))
                .child(div().font_family(theme::mono()).text_size(px(t.t_note)).text_color(muted).child(list.join("  ")));
        }
        tools
    }
}

impl Render for ProgramWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        let (rows, data) = match self.app.upgrade() {
            Some(a) => {
                let m = &a.read(cx).machine;
                match m.program() {
                    Some(p) => {
                        let cov = m.coverage.as_deref();
                        let mut rows = fn_rows(p, cov);
                        if self.ran_only {
                            rows.retain(|r| r.hits > 0);
                        }
                        (rows, self.side_data(p, cov))
                    }
                    None => (Vec::new(), None),
                }
            }
            None => (Vec::new(), None),
        };
        let side = self.side(data, cx);
        let mut list = v_flex().id("prog-functions").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.list_scroll).px_1();
        for (i, r) in rows.iter().enumerate() {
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
                    .hover(|s| s.bg(c.hover))
                    .font_family(theme::mono())
                    .child(div().w(px(44.)).flex_none().child(format!("{entry:04X}")))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(r.what.clone()))
                    .child(div().w(px(40.)).flex_none().text_right().child(r.instructions.to_string()))
                    .child(div().w(px(60.)).flex_none().text_right().text_color(theme::row_text(&t, c.muted, selected)).child(if r.hits > 0 { r.hits.to_string() } else { String::new() }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.sel = Some(entry);
                        this.goto(entry, cx);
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
                    .child(v_flex().w(px(380.)).flex_none().h_full().bg(c.list).border_r_1().border_color(theme::border()).child(list).vertical_scrollbar(&self.list_scroll))
                    .child(v_flex().flex_1().min_w_0().h_full().child(side)),
            )
            .child(tools)
    }
}

#[cfg(test)]
mod tests {
    use super::{fn_rows, neighbours};

    #[test]
    fn functions_and_their_neighbours_on_a9l() {
        let path = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin"));
        let Ok(rom) = crate::machine::Rom::from_path(path) else { return };
        let mut m = crate::machine::Machine::default();
        m.load(rom).unwrap();
        m.set_coverage(true);
        m.run(eec_emu::periph::STATES_PER_SECOND, u64::MAX, || false);
        let p = m.program().unwrap();
        let rows = fn_rows(p, m.coverage.as_deref());
        assert_eq!(rows.len(), p.functions.len());
        assert!(rows.iter().any(|r| r.entry == 0x2000 && r.what.contains("reset") && r.hits > 0), "the reset path ran");
        assert!(rows.iter().any(|r| r.what == "lookup table"));
        // Each caller of the table lookup routine lists it among its callees, at that call site.
        let lookup = p.functions.iter().find(|f| f.lookup == Some(eec_emu::program::LookupRole::Table)).unwrap();
        let (callers, _) = neighbours(p, lookup);
        assert!(!callers.is_empty());
        let (owner, site) = callers[0];
        let (_, callees) = neighbours(p, p.function(owner).unwrap());
        assert!(callees.iter().any(|&(t, s)| t == lookup.entry && s == site));
        // The slice from Saftot through the window's path reaches the spark tables.
        let s = m.slice(0x029A, 2).unwrap();
        assert!(s.cal.contains_key(&0x9574) && s.cal.contains_key(&0x95C4));
    }
}
