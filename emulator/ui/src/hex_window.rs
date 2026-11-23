//! The Hex window (`docs/plans/analysis-workbench.md` Part 5, HX1): the 64 KB map as hex, each
//! byte coloured by what it is (its ledger entry, else what the program database says), with
//! the overview strip, the selection footer, the data inspector, the ledger tree with live
//! values, and the strategy's bookmarks; and (HX2) the Data tab (checksum, read heat with the bytes
//! read that nothing defines, entropy, classes and heat over the image, the histogram) and the
//! Find tab (bytes, values, text and instructions). Everything it shows comes from `hexmodel.rs` and the
//! core (`eec_emu::regions`, `eec_emu::notes`); this file only draws it.
//!
//! It reads the main window's machine on its own 10 Hz timer, as Instruments does.

use crate::app::{self as app, EecApp};
use crate::glossary;
use crate::hexmodel::{self, Decode, FindMode, HexRows, RegionColours as _, Selection, TreeRow};
use eec_emu::datainfo::{self, Found, HeatRange, Window as DataWindow};
use gpui_kit::component::input::{Input, InputState};
use crate::theme::{self, RegionPalette};
use eec_emu::notes::{self, Bookmark, Notes};
use eec_emu::regions::RegionMap;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const REFRESH: Duration = Duration::from_millis(100);
/// The overview strip's width, px.
pub const STRIP_W: f32 = 14.0;

/// What a frame needs, copied out of the machine so drawing does not hold the app.
struct Frame {
    bytes: Vec<u8>,
    map: RegionMap,
    rows: HexRows,
    tree: Vec<TreeRow>,
    inspector: Vec<(&'static str, String)>,
    /// The strip's heat channel, one value 0-1 per strip cell (empty with no heat).
    heat: Vec<f32>,
    /// The Data tab's view, worked out only while it shows.
    data: Option<DataView>,
    /// The View tab's bytes (the selection, at most [`VIEW_MAX`]) and the column guess.
    view: Option<ViewData>,
}

/// The most bytes the View tab shows.
const VIEW_MAX: u16 = 1024;

/// What the View tab shows of the selection.
struct ViewData {
    lo: u16,
    bytes: Vec<u8>,
    /// (cols, where from) for a table.
    guess: (Option<u16>, eec_emu::visual::From),
}

/// What the Data tab shows.
struct DataView {
    first: u16,
    last: u16,
    /// (checksum table, range end, sum now) when the image has an A9L-style checksum.
    checksum: Option<(u16, u16, u16)>,
    sha256: String,
    strategy: String,
    calibration: String,
    /// (lo, hi, word sum, byte sum) of the selection.
    sel: (u16, u16, u16, u8),
    windows: Vec<DataWindow>,
    /// Of the selection when it is longer than a byte, else of the image.
    hist: [u32; 256],
    heat_on: bool,
    read: u64,
    in_entries: u64,
    undefined: Vec<HeatRange>,
}

pub struct HexWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    side_scroll: ScrollHandle,
    sel: Selection,
    /// Rows follow the entry at the cursor (a table's column count).
    follow: bool,
    decode: Decode,
    /// 0 Inspector, 1 Definition (the ledger tree), 2 Bookmarks.
    tab: usize,
    notes: Notes,
    notes_path: Option<PathBuf>,
    /// The strategy the notes were loaded for.
    notes_key: Option<String>,
    /// Where the strip was drawn, for clicks on it.
    strip_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    plot_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    frame: Option<Frame>,
    find_input: Entity<InputState>,
    scale_input: Entity<InputState>,
    find_mode: FindMode,
    find_word: bool,
    find_signed: bool,
    find_in_sel: bool,
    found: Vec<Found>,
    found_more: bool,
    find_error: Option<String>,
    /// View tab: 0 table, 1 curve, 2 words; signed cells (X for a curve); word pairs; the
    /// column count chosen (`None`: the guess).
    view_kind: usize,
    view_signed: bool,
    view_word: bool,
    view_cols: Option<u16>,
    _refresh: Task<()>,
}

/// Where a strategy's notes live: beside its ledger file when that file is on disk, else in the
/// app's folder (`EEC_NOTES_DIR`, or `notes` beside the routines folder).
pub fn notes_path(ledger_source: Option<&str>, key: &str) -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("EEC_NOTES_DIR") {
        return Some(PathBuf::from(d).join(format!("{key}.toml")));
    }
    if let Some(src) = ledger_source.map(PathBuf::from).filter(|p| p.is_file()) {
        return src.parent().map(|d| d.join("notes.toml"));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = if cfg!(target_os = "macos") { home.join("Library/Application Support") } else { std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from) };
    Some(base.join("eec-emu/notes").join(format!("{key}.toml")))
}

/// The first row a uniform list shows, from its scroll offset and the row height it measured.
pub fn top_row(h: &UniformListScrollHandle) -> usize {
    let st = h.0.borrow();
    let off = -f32::from(st.base_handle.offset().y);
    match st.last_item_size {
        Some(s) if f32::from(s.item.height) > 0.0 => (off.max(0.0) / f32::from(s.item.height)) as usize,
        _ => 0,
    }
}

impl HexWindow {
    pub fn new(app: WeakEntity<EecApp>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let refresh = cx.spawn_in(window, async move |this: WeakEntity<HexWindow>, cx: &mut AsyncWindowContext| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        HexWindow {
            app,
            focus,
            scroll: UniformListScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
            sel: Selection::at(0x2000),
            follow: true,
            decode: Decode::Ascii,
            tab: 0,
            notes: Notes::default(),
            notes_path: None,
            notes_key: None,
            strip_bounds: Rc::new(Cell::new(None)),
            plot_bounds: Rc::new(Cell::new(None)),
            frame: None,
            find_input: cx.new(|cx| InputState::new(window, cx).placeholder("Find")),
            scale_input: cx.new(|cx| InputState::new(window, cx).placeholder("Scale")),
            find_mode: FindMode::Bytes,
            find_word: true,
            find_signed: false,
            find_in_sel: false,
            found: Vec::new(),
            found_more: false,
            find_error: None,
            view_kind: 0,
            view_signed: false,
            view_word: false,
            view_cols: None,
            _refresh: refresh,
        }
    }

    /// Selects `lo..=hi` and scrolls it into view.
    pub fn reveal(&mut self, lo: u16, hi: u16) {
        self.sel = Selection { anchor: lo, cursor: hi };
        if let Some(f) = &self.frame {
            let (w, align) = if self.follow { hexmodel::follow(&f.map, lo) } else { (hexmodel::DEFAULT_WIDTH, 0) };
            let rows = HexRows::new(0, 0xFFFF, w, align);
            self.scroll.scroll_to_item_strict(rows.row_of(lo), ScrollStrategy::Center);
        }
    }

    /// Loads the notes of the image's strategy when it changed.
    fn sync_notes(&mut self, key: Option<String>, ledger_source: Option<String>) {
        if key == self.notes_key {
            return;
        }
        self.notes_key = key.clone();
        self.notes = Notes { strategy: key.clone(), bookmarks: Vec::new() };
        self.notes_path = key.as_deref().and_then(|k| notes_path(ledger_source.as_deref(), k));
        if let Some(text) = self.notes_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            if let Ok(n) = Notes::from_toml(&text) {
                if n.strategy.is_none() || n.strategy == key {
                    self.notes = Notes { strategy: key, ..n };
                }
            }
        }
    }

    fn save_notes(&self) {
        if let Some(p) = &self.notes_path {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, self.notes.to_toml());
        }
    }

    fn add_bookmark(&mut self) {
        let Some(f) = &self.frame else { return };
        let (lo, hi) = (self.sel.lo(), self.sel.hi());
        let r = f.map.at(lo);
        let name = match (&r.entry, &r.name) {
            (Some(_), Some(n)) if r.lo == lo && r.hi == hi => n.clone(),
            _ => format!("{lo:04X}-{hi:04X}"),
        };
        let mut id = notes::slug(&name);
        let base = id.clone();
        let mut k = 2;
        while self.notes.bookmarks.iter().any(|b| b.id == id) {
            id = format!("{base}_{k}");
            k += 1;
        }
        self.notes.set_bookmark(Bookmark { id, name, lo, hi, comment: String::new(), color: None, calibration: None });
        self.save_notes();
    }

    /// Reads what this frame shows from the app.
    fn read(&mut self, cx: &App) -> Option<()> {
        let app = self.app.upgrade()?;
        let app = app.read(cx);
        let m = &app.machine;
        let cpu = m.cpu.as_ref()?;
        let map = m.region_map()?;
        let bytes: Vec<u8> = (0..=0xFFFFu32).map(|a| cpu.bus.peek8(a as u16)).collect();
        let (w, align) = if self.follow { hexmodel::follow(&map, self.sel.cursor) } else { (hexmodel::DEFAULT_WIDTH, 0) };
        let rows = HexRows::new(0, 0xFFFF, w, align);
        let tree = m.naming_ledger().map(|l| hexmodel::ledger_rows(l, &map, cpu)).unwrap_or_default();
        let a = self.sel.cursor;
        let (b, word) = (cpu.bus.peek8(a), cpu.bus.peek16(a));
        let r = map.at(a);
        let mut inspector = vec![
            ("at", map.describe(a)),
            ("u8", b.to_string()),
            ("s8", (b as i8).to_string()),
            ("binary", format!("{b:08b}")),
            ("u16", word.to_string()),
            ("s16", (word as i16).to_string()),
            ("hex", format!("{b:02X}  {word:04X}")),
        ];
        if let (eec_emu::regions::RegionKind::Table, Some(k)) = (r.kind, r.scale) {
            let v = if r.signed { b as i8 as f64 } else { b as f64 } * k;
            inspector.push(("value", hexmodel::compact(v)));
        }
        if let Some(row) = tree.iter().find(|t| t.section == "ram" && t.addr == a) {
            inspector.push(("value", row.value.map(hexmodel::compact).unwrap_or_default()));
        }
        if m.region_map().is_some_and(|mm| mm.at(a).kind == eec_emu::regions::RegionKind::Code) {
            inspector.push(("instruction", cpu.decode_at(a).to_string()));
        }
        let key = m.strategy_key();
        let source = m.ledger.map(|l| l.source.clone());
        let heat = m.heat().map(|h| hexmodel::heat_cells(h, 0, 0xFFFF, 512)).unwrap_or_default();
        let data = (self.tab == 3).then(|| {
            let image = m.rom.as_ref().map_or(&[][..], |r| r.image.as_slice());
            let first = cpu.bus.rom_start;
            let last = (first as usize + image.len().max(1) - 1).min(0xFFFF) as u16;
            let walk = m.walk();
            let checksum = walk.and_then(|(_, id)| Some((id.fingerprint.checksum_table?, id.checksum_end?))).map(|(t, e)| (t, e, datainfo::word_sum(&cpu.bus, 0x2000, e)));
            let (lo, hi) = (self.sel.lo(), self.sel.hi());
            let hist = if hi > lo { datainfo::histogram(&cpu.bus, lo, hi) } else { datainfo::histogram(&cpu.bus, first, last) };
            let heat = m.heat().unwrap_or(&[]);
            let ranges = datainfo::heat_ranges(&map, heat, first);
            let read = ranges.iter().map(|r| (r.hi - r.lo) as u64 + 1).sum();
            let in_entries = ranges.iter().filter(|r| r.entry.is_some()).map(|r| (r.hi - r.lo) as u64 + 1).sum();
            DataView {
                first,
                last,
                checksum,
                sha256: eec_emu::sha256::hex(image),
                strategy: walk.map(|(_, id)| id.key().to_string()).unwrap_or_default(),
                calibration: walk.map(|(_, id)| id.calibration.to_string()).unwrap_or_default(),
                sel: (lo, hi, datainfo::word_sum(&cpu.bus, lo & !1, hi), datainfo::byte_sum(&cpu.bus, lo, hi)),
                windows: datainfo::windows(&cpu.bus, &map, heat, first, last, 256),
                hist,
                heat_on: m.debugger.track_reads,
                read,
                in_entries,
                undefined: ranges.into_iter().filter(|r| r.entry.is_none()).take(400).collect(),
            }
        });
        let view = (self.tab == 5).then(|| {
            let lo = self.sel.lo();
            let hi = self.sel.hi().min(lo.saturating_add(VIEW_MAX - 1));
            let bytes: Vec<u8> = (lo as u32..=hi as u32).map(|a| cpu.bus.peek8(a as u16)).collect();
            let g = m.column_guess(lo, &bytes, self.view_signed);
            ViewData { lo, bytes, guess: (g.0, g.1) }
        });
        self.frame = Some(Frame { bytes, map, rows, tree, inspector, heat, data, view });
        self.sync_notes(key, source);
        Some(())
    }

    fn hex_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let Some(f) = &self.frame else { return Vec::new() };
        let t = theme::tok();
        let pal = RegionPalette::for_theme(theme::kind());
        let (muted, sel_bg, sel_fg) = (t.c.muted, t.c.selected, t.c.on_selected);
        let decode = self.decode;
        let sel = self.sel;
        range
            .map(|r| {
                let addrs = f.rows.row(r);
                let start = f.rows.row_start(r);
                let mut row = h_flex().id(("hex-row", r)).h(px(t.row)).font_family(theme::mono()).text_size(px(t.t_ui)).whitespace_nowrap();
                row = row.child(div().w(px(t.t_ui * theme::MONO_ADVANCE * 6.0)).text_color(muted).child(format!("{:04X}", start.max(0))));
                // Padding where the first row starts before 0.
                let pad = (*addrs.start() as i64 - start) as usize;
                for _ in 0..pad {
                    row = row.child(div().w(px(t.t_ui * theme::MONO_ADVANCE * 3.0)));
                }
                let mut decoded = String::new();
                for a in addrs.clone() {
                    let a = a as u16;
                    let b = f.bytes[a as usize];
                    let region = f.map.at(a);
                    let in_sel = sel.contains(a);
                    decoded.push_str(&decode.cell(b, region));
                    row = row.child(
                        div()
                            .id(("hex-byte", a as usize))
                            .w(px(t.t_ui * theme::MONO_ADVANCE * 3.0))
                            .text_color(if in_sel { sel_fg } else { pal.of(region.kind) })
                            .when(in_sel, |d| d.bg(sel_bg))
                            .child(format!(" {b:02X}"))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    if e.modifiers.shift {
                                        this.sel.cursor = a;
                                    } else {
                                        this.sel = Selection::at(a);
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                                if e.pressed_button == Some(MouseButton::Left) && this.sel.cursor != a {
                                    this.sel.cursor = a;
                                    cx.notify();
                                }
                            })),
                    );
                }
                row.child(div().pl_3().text_color(muted).child(decoded))
            })
            .collect()
    }

    fn render_strip(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(f) = &self.frame else { return div().id("hex-strip") };
        let pal = RegionPalette::for_theme(theme::kind());
        let cells = hexmodel::strip(&f.map, 0, 0xFFFF, 512, &[], false);
        let colours: Vec<Hsla> = cells.iter().map(|c| pal.of(c.kind).into()).collect();
        let view = {
            let top = top_row(&self.scroll);
            let lo = f.rows.row_start(top).max(0) as f32 / 65536.0;
            (lo, (lo + 0.02).min(1.0))
        };
        let accent: Hsla = theme::tok().c.accent.into();
        let warn: Hsla = theme::tok().c.warn.into();
        let heat = f.heat.clone();
        let bounds = self.strip_bounds.clone();
        let strip = canvas(
            move |b, _, _| bounds.set(Some(b)),
            move |b, _, window, _| {
                let n = colours.len().max(1) as f32;
                let h = b.size.height / n;
                for (i, c) in colours.iter().enumerate() {
                    let y = b.origin.y + h * i as f32;
                    window.paint_quad(fill(Bounds { origin: point(b.origin.x, y), size: size(b.size.width, h.max(px(1.))) }, *c));
                }
                // The heat channel: the strip's right edge, brighter where the strategy reads more.
                let hn = heat.len().max(1) as f32;
                let hh = b.size.height / hn;
                for (i, v) in heat.iter().enumerate().filter(|(_, v)| **v > 0.0) {
                    let y = b.origin.y + hh * i as f32;
                    let c = Hsla { a: *v, ..warn };
                    window.paint_quad(fill(Bounds { origin: point(b.origin.x + b.size.width - px(4.), y), size: size(px(4.), hh.max(px(1.))) }, c));
                }
                let (v0, v1) = view;
                let y0 = b.origin.y + b.size.height * v0;
                let vh = (b.size.height * (v1 - v0)).max(px(3.));
                window.paint_quad(outline(Bounds { origin: point(b.origin.x, y0), size: size(b.size.width, vh) }, accent, BorderStyle::Solid));
            },
        )
        .size_full();
        let bounds = self.strip_bounds.clone();
        div()
            .id("hex-strip")
            .w(px(STRIP_W))
            .h_full()
            .flex_none()
            .cursor_pointer()
            .tooltip(theme::gloss("hex.Overview"))
            .child(strip)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(b) = bounds.get() {
                        let fy = ((e.position.y - b.origin.y) / b.size.height).clamp(0.0, 1.0);
                        let a = (fy * 65535.0) as u16;
                        this.reveal(a, a);
                        cx.notify();
                    }
                }),
            )
    }

    /// Runs the find panel's search over the image or the selection.
    fn run_find(&mut self, cx: &mut Context<Self>) {
        let text = self.find_input.read(cx).value().to_string();
        let scale = self.scale_input.read(cx).value().to_string();
        let pattern = match hexmodel::find_pattern(self.find_mode, &text, &scale, self.find_word, self.find_signed) {
            Ok(p) => p,
            Err(e) => {
                self.find_error = Some(e);
                return;
            }
        };
        let Some(app) = self.app.upgrade() else { return };
        let m = &app.read(cx).machine;
        let (Some(cpu), Some((code, _))) = (m.cpu.as_ref(), m.walk()) else { return };
        let (lo, hi) = if self.find_in_sel { (self.sel.lo(), self.sel.hi()) } else { (cpu.bus.rom_start, 0xFFFF) };
        let (found, more) = datainfo::find(cpu, code, &pattern, lo, hi, 500);
        self.find_error = found.is_empty().then(|| "Not found".to_string());
        self.found = found;
        self.found_more = more;
    }

    fn render_data(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, c) = (t.c.muted, t.c);
        let Some(d) = self.frame.as_ref().and_then(|f| f.data.as_ref()) else { return body };
        let line = |k: &'static str, v: String| h_flex().gap_2().child(div().w(px(90.)).flex_none().text_color(muted).child(k)).child(div().font_family(theme::mono()).whitespace_nowrap().overflow_hidden().text_ellipsis().child(v));
        body = body.child(theme::section_tip("Checksum", "hexd-checksum", glossary::text("hexd.Checksum")));
        match d.checksum {
            Some((table, end, sum)) => {
                let ok = sum == 0;
                body = body
                    .child(line("Range", format!("2000-{end:04X}, table {table:04X}")))
                    .child(h_flex().gap_2().child(div().w(px(90.)).flex_none().text_color(muted).child("Sum")).child(theme::lamp_dot(true, theme::DOT, if ok { theme::Role::Ok } else { theme::Role::Error }, false)).child(div().font_family(theme::mono()).child(if ok { format!("{sum:04X}, holds") } else { format!("{sum:04X}, fix {:04X}", 0u16.wrapping_sub(sum)) })));
            }
            None => body = body.child(div().text_color(muted).child("No checksum table")),
        }
        let (lo, hi, ws, bs) = d.sel;
        body = body
            .child(line("Selection", format!("{lo:04X}-{hi:04X}: word {ws:04X}, byte {bs:02X}")))
            .child(div().id("hexd-sha").child(line("SHA-256", d.sha256.clone())).tooltip(theme::tip(d.sha256.clone())))
            .child(line("Strategy", d.strategy.clone()))
            .child(line("Calibration", d.calibration.clone()));
        // Read heat.
        let heat_on = d.heat_on;
        body = body.child(theme::section_tip("Read heat", "hexd-heat", glossary::text("hexd.Read heat"))).child(theme::tipped(
            "hexd-heat-on-tip",
            Checkbox::new("hexd-heat-on").xsmall().tab_stop(false).label("Count reads").checked(heat_on).on_click(cx.listener(|this, v: &bool, _, cx| {
                if let Some(app) = this.app.upgrade() {
                    app.update(cx, |a, _| a.machine.set_track_reads(*v));
                }
                cx.notify();
            })),
            theme::gloss("hexd.Count reads"),
        ));
        if d.read > 0 {
            body = body.child(line("Read", format!("{} bytes, {} in entries", d.read, d.in_entries)));
            body = body.child(theme::section_tip("Read, not defined", "hexd-undefined", glossary::text("hexd.Read, not defined")));
            for (i, r) in d.undefined.iter().enumerate() {
                let (lo, hi) = (r.lo, r.hi);
                body = body.child(
                    h_flex()
                        .id(("hexd-undef", i))
                        .gap_2()
                        .px_1()
                        .rounded(px(t.r))
                        .cursor_pointer()
                        .hover(|s| s.bg(c.hover))
                        .font_family(theme::mono())
                        .child(div().flex_none().w(px(84.)).child(if lo == hi { format!("{lo:04X}") } else { format!("{lo:04X}-{hi:04X}") }))
                        .child(div().flex_1().text_color(muted).child(r.kind.name()))
                        .child(div().flex_none().text_color(muted).child(r.reads.to_string()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.reveal(lo, hi);
                            cx.notify();
                        })),
                );
            }
        }
        // Entropy, classes and heat over the image.
        let pal = RegionPalette::for_theme(theme::kind());
        let cols: Vec<(f32, Hsla, f32)> = d
            .windows
            .iter()
            .map(|w| {
                let (k, _) = datainfo::CLASSES.iter().zip(&w.classes).max_by_key(|(_, n)| **n).expect("classes");
                (w.entropy as f32 / 8.0, pal.of(*k).into(), w.reads as f32)
            })
            .collect();
        let max_reads = cols.iter().map(|x| x.2).fold(0.0f32, f32::max);
        let (text2, warn): (Hsla, Hsla) = (c.text_2.into(), c.warn.into());
        let span = (d.first, d.last);
        let pb = self.plot_bounds.clone();
        let plot = canvas(
            move |b, _, _| pb.set(Some(b)),
            move |b, _, window, _| {
                let n = cols.len().max(1) as f32;
                let w = b.size.width / n;
                let band = px(6.);
                let bars = b.size.height - band * 2.0;
                for (i, (e, k, r)) in cols.iter().enumerate() {
                    let x = b.origin.x + w * i as f32;
                    window.paint_quad(fill(Bounds { origin: point(x, b.origin.y), size: size(w.max(px(1.)), band) }, *k));
                    let hgt = bars * *e;
                    window.paint_quad(fill(Bounds { origin: point(x, b.origin.y + band + bars - hgt), size: size(w.max(px(1.)), hgt) }, text2));
                    if *r > 0.0 && max_reads > 0.0 {
                        let a = ((*r + 1.0).ln() / (max_reads + 1.0).ln()).max(0.15);
                        window.paint_quad(fill(Bounds { origin: point(x, b.origin.y + band + bars), size: size(w.max(px(1.)), band) }, Hsla { a, ..warn }));
                    }
                }
            },
        )
        .size_full();
        let pb = self.plot_bounds.clone();
        body = body.child(theme::section_tip("Over the image", "hexd-plot", glossary::text("hexd.Over the image"))).child(
            div()
                .id("hexd-plot-area")
                .h(px(96.))
                .w_full()
                .cursor_pointer()
                .child(plot)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        if let Some(b) = pb.get() {
                            let fx = ((e.position.x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                            let a = span.0 as f32 + fx * (span.1 - span.0) as f32;
                            this.reveal(a as u16, a as u16);
                            cx.notify();
                        }
                    }),
                ),
        );
        let hist = d.hist;
        let hmax = hist.iter().copied().max().unwrap_or(0) as f32;
        let histogram = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let w = b.size.width / 256.0;
                for (i, n) in hist.iter().enumerate().filter(|(_, n)| **n > 0) {
                    let hgt = b.size.height * ((*n as f32 + 1.0).ln() / (hmax + 1.0).ln());
                    window.paint_quad(fill(Bounds { origin: point(b.origin.x + w * i as f32, b.origin.y + b.size.height - hgt), size: size(w.max(px(1.)), hgt) }, text2));
                }
            },
        )
        .size_full();
        body.child(theme::section_tip("Histogram", "hexd-hist", glossary::text("hexd.Histogram"))).child(div().h(px(56.)).w_full().child(histogram))
    }

    fn render_find(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, c) = (t.c.muted, t.c);
        let segs = FindMode::ALL.iter().map(|m| theme::Segment::new(m.label()).about(glossary::text(&format!("hexd.{}", m.label())))).collect();
        body = body
            .child(theme::segmented(
                "hexd-find-mode",
                segs,
                FindMode::ALL.iter().position(|m| *m == self.find_mode),
                true,
                60.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.find_mode = FindMode::ALL[*ix];
                    cx.notify();
                }),
            ))
            .child(Input::new(&self.find_input).xsmall().font_family(t.mono));
        if self.find_mode == FindMode::Value {
            body = body.child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(90.)).child(Input::new(&self.scale_input).xsmall().font_family(t.mono)))
                    .child(theme::segmented(
                        "hexd-find-width",
                        vec![theme::Segment::new("Byte"), theme::Segment::new("Word")],
                        Some(usize::from(self.find_word)),
                        true,
                        48.0,
                        cx.listener(|this, ix: &usize, _, cx| {
                            this.find_word = *ix == 1;
                            cx.notify();
                        }),
                    ))
                    .child(theme::tipped(
                        "hexd-find-signed-tip",
                        Checkbox::new("hexd-find-signed").xsmall().tab_stop(false).label("Signed").checked(self.find_signed).on_click(cx.listener(|this, v: &bool, _, cx| {
                            this.find_signed = *v;
                            cx.notify();
                        })),
                        theme::gloss("hexd.Signed"),
                    )),
            );
        }
        body = body.child(
            h_flex()
                .gap_2()
                .child(theme::tipped(
                    "hexd-find-sel-tip",
                    Checkbox::new("hexd-find-sel").xsmall().tab_stop(false).label("In selection").checked(self.find_in_sel).on_click(cx.listener(|this, v: &bool, _, cx| {
                        this.find_in_sel = *v;
                        cx.notify();
                    })),
                    theme::gloss("hexd.In selection"),
                ))
                .child(div().flex_1())
                .child(theme::tipped(
                    "hexd-find-go-tip",
                    theme::main_action(
                        Button::new("hexd-find-go").xsmall().label("Find").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.run_find(cx);
                            cx.notify();
                        })),
                        true,
                    ),
                    theme::gloss("hexd.Find"),
                )),
        );
        if let Some(e) = &self.find_error {
            body = body.child(div().text_color(if e == "Not found" { muted } else { c.error }).child(e.clone()));
        }
        if !self.found.is_empty() {
            body = body.child(div().text_color(muted).child(format!("{}{} found", self.found.len(), if self.found_more { "+" } else { "" })));
        }
        let map = self.frame.as_ref().map(|f| f.map.clone());
        for (i, r) in self.found.iter().enumerate() {
            let (lo, hi) = (r.addr, r.addr.saturating_add(r.len.max(1) - 1));
            let at = map.as_ref().map(|m| m.describe(lo)).unwrap_or_default();
            body = body.child(
                h_flex()
                    .id(("hexd-found", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .hover(|s| s.bg(c.hover))
                    .font_family(theme::mono())
                    .child(div().flex_none().w(px(44.)).child(format!("{lo:04X}")))
                    .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(r.text.clone()))
                    .child(div().flex_none().max_w(px(120.)).whitespace_nowrap().overflow_hidden().text_ellipsis().text_color(muted).child(at.clone()))
                    .tooltip(theme::tip(at))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.reveal(lo, hi);
                        cx.notify();
                    })),
            );
        }
        body
    }

    fn render_view(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, c) = (t.c.muted, t.c);
        let Some(v) = self.frame.as_ref().and_then(|f| f.view.as_ref()) else { return body };
        const KINDS: [&str; 3] = ["Table", "Curve", "Words"];
        body = body.child(
            h_flex()
                .gap_2()
                .child(theme::segmented(
                    "hexv-kind",
                    KINDS.iter().map(|k| theme::Segment::new(*k).about(glossary::text(&format!("hexv.{k}")))).collect(),
                    Some(self.view_kind),
                    true,
                    52.0,
                    cx.listener(|this, ix: &usize, _, cx| {
                        this.view_kind = *ix;
                        cx.notify();
                    }),
                ))
                .child(theme::tipped(
                    "hexv-signed-tip",
                    Checkbox::new("hexv-signed").xsmall().tab_stop(false).label("Signed").checked(self.view_signed).on_click(cx.listener(|this, b: &bool, _, cx| {
                        this.view_signed = *b;
                        cx.notify();
                    })),
                    theme::gloss("hexv.Signed"),
                )),
        );
        if v.bytes.len() < 2 {
            return body.child(div().text_color(muted).child("Select the bytes to view"));
        }
        let signed = self.view_signed;
        let val = move |b: u8| if signed { b as i8 as i64 } else { b as i64 };
        match self.view_kind {
            0 => {
                let cols = self.view_cols.or(v.guess.0).unwrap_or(16).max(1);
                let guess = match v.guess {
                    (Some(g), from) => format!("guess {g} from {}", from.name()),
                    (None, _) => "every width fits".to_string(),
                };
                fn step(d: i32) -> impl Fn(&mut HexWindow, &ClickEvent, &mut Window, &mut Context<HexWindow>) {
                    move |this, _, _, cx| {
                        let now = this.view_cols.or(this.frame.as_ref().and_then(|f| f.view.as_ref()).and_then(|v| v.guess.0)).unwrap_or(16) as i32;
                        this.view_cols = Some((now + d).clamp(1, 64) as u16);
                        cx.notify();
                    }
                }
                body = body.child(
                    h_flex()
                        .gap_2()
                        .child(div().text_color(muted).child("Columns"))
                        .child(Button::new("hexv-less").xsmall().label("-").on_click(cx.listener(step(-1))))
                        .child(div().font_family(theme::mono()).child(cols.to_string()))
                        .child(Button::new("hexv-more").xsmall().label("+").on_click(cx.listener(step(1))))
                        .child(theme::tipped(
                            "hexv-guess-tip",
                            Button::new("hexv-guess").xsmall().label("Guess").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.view_cols = None;
                                cx.notify();
                            })),
                            theme::gloss("hexv.Guess"),
                        ))
                        .child(div().text_color(muted).child(guess)),
                );
                let cells: Vec<i64> = v.bytes.iter().map(|&b| val(b)).collect();
                let (lo_v, hi_v) = (cells.iter().copied().min().unwrap_or(0), cells.iter().copied().max().unwrap_or(0));
                let span = (hi_v - lo_v).max(1) as f64;
                let mut grid = v_flex().gap(px(1.)).font_family(theme::mono()).text_size(px(t.t_note));
                for (r, row) in cells.chunks(cols as usize).enumerate() {
                    let mut line = h_flex().gap(px(1.));
                    for (k, x) in row.iter().enumerate() {
                        let a = v.lo as usize + r * cols as usize + k;
                        line = line.child(
                            div().id(("hexv-cell", a)).w(px(26.)).flex_none().text_right().px(px(2.)).bg(t.heat((*x - lo_v) as f64 / span)).text_color(c.text).child(x.to_string()).tooltip(theme::tip(format!("{a:04X}  row {r} col {k}"))),
                        );
                    }
                    grid = grid.child(line);
                }
                body = body.child(div().id("hexv-grid").overflow_x_scroll().child(grid));
            }
            1 => {
                let pairs = eec_emu::visual::as_pairs(&v.bytes, self.view_word, self.view_signed, false);
                body = body.child(theme::segmented(
                    "hexv-width",
                    vec![theme::Segment::new("Byte"), theme::Segment::new("Word")],
                    Some(usize::from(self.view_word)),
                    true,
                    48.0,
                    cx.listener(|this, ix: &usize, _, cx| {
                        this.view_word = *ix == 1;
                        cx.notify();
                    }),
                ));
                let (xs, ys): (Vec<f64>, Vec<f64>) = pairs.iter().map(|&(x, y)| (x as f64, y as f64)).unzip();
                let range = |v: &[f64]| (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
                let ((x0, x1), (y0, y1)) = (range(&xs), range(&ys));
                let mark: Hsla = c.accent.into();
                let pts: Vec<(f32, f32)> = pairs.iter().map(|&(x, y)| (((x as f64 - x0) / (x1 - x0).max(1.0)) as f32, ((y as f64 - y0) / (y1 - y0).max(1.0)) as f32)).collect();
                let plot = canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        for (x, y) in &pts {
                            let px_ = b.origin.x + b.size.width * *x;
                            let py_ = b.origin.y + b.size.height * (1.0 - *y);
                            window.paint_quad(fill(Bounds { origin: point(px_ - px(2.), py_ - px(2.)), size: size(px(4.), px(4.)) }, mark));
                        }
                    },
                )
                .size_full();
                body = body.child(div().h(px(120.)).w_full().child(plot));
                for (i, (x, y)) in pairs.iter().enumerate().take(64) {
                    body = body.child(h_flex().gap_3().font_family(theme::mono()).child(div().w(px(24.)).text_color(muted).child(i.to_string())).child(div().w(px(70.)).child(format!("X {x}"))).child(div().child(format!("Y {y}"))));
                }
            }
            _ => {
                for (i, w) in eec_emu::visual::as_words(&v.bytes, self.view_signed).iter().enumerate().take(256) {
                    let a = v.lo as usize + 2 * i;
                    body = body.child(h_flex().gap_3().font_family(theme::mono()).child(div().w(px(44.)).text_color(muted).child(format!("{a:04X}"))).child(div().child(w.to_string())));
                }
            }
        }
        body
    }

    fn render_side(&mut self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = t.c.muted;
        let tabs = TabBar::new("hex-side-tabs")
            .underline()
            .xsmall()
            .selected_index(self.tab)
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.tab = *ix;
                cx.notify();
            }))
            .child(Tab::new().label("Inspector").tooltip(theme::gloss("hex.Inspector")))
            .child(Tab::new().label("Definition").tooltip(theme::gloss("hex.Definition")))
            .child(Tab::new().label("Bookmarks").tooltip(theme::gloss("hex.Bookmarks")))
            .child(Tab::new().label("Data").tooltip(theme::gloss("hex.Data")))
            .child(Tab::new().label("Find").tooltip(theme::gloss("hex.Find")))
            .child(Tab::new().label("View").tooltip(theme::gloss("hex.View")));
        let mut body = v_flex().id("hex-side-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.side_scroll).p_2().gap(px(1.)).bg(t.c.list);
        let Some(f) = &self.frame else { return v_flex().child(tabs) };
        match self.tab {
            0 => {
                for (i, (k, v)) in f.inspector.iter().enumerate() {
                    body = body.child(
                        h_flex()
                            .id(("insp", i))
                            .gap_2()
                            .child(div().w(px(80.)).flex_none().text_color(muted).child(*k))
                            .child(div().font_family(theme::mono()).whitespace_nowrap().overflow_hidden().text_ellipsis().child(v.clone()))
                            .tooltip(theme::gloss(&format!("hex.{k}"))),
                    );
                }
            }
            1 => {
                if f.tree.is_empty() {
                    body = body.child(div().text_color(muted).child("No definition"));
                }
                let mut section = "";
                for (i, row) in f.tree.iter().enumerate() {
                    if row.section != section {
                        section = row.section;
                        body = body.child(theme::section(section));
                    }
                    let (lo, hi) = (row.addr, (row.addr as u32 + row.len.max(1) - 1).min(0xFFFF) as u16);
                    let selected = self.sel.lo() == lo && self.sel.hi() == hi;
                    let value = row.value.map(|v| format!("{} {}", hexmodel::compact(v), row.unit)).unwrap_or_else(|| row.layout.clone());
                    body = body.child(
                        h_flex()
                            .id(("tree", i))
                            .gap_2()
                            .px_1()
                            .rounded(px(t.r))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.c.hover))
                            .when(selected, |d| d.bg(t.c.selected).text_color(t.c.on_selected))
                            .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_ellipsis().child(row.name.clone()))
                            .child(div().flex_none().font_family(theme::mono()).text_color(if selected { t.c.on_selected } else { muted }).child(value))
                            .tooltip(theme::tip(format!("{}\n{:04X} {} ({} bytes)", row.entry, row.addr, row.layout, row.len)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.reveal(lo, hi);
                                cx.notify();
                            })),
                    );
                }
            }
            3 => body = self.render_data(body, cx),
            4 => body = self.render_find(body, cx),
            5 => body = self.render_view(body, cx),
            _ => {
                body = body.child(theme::tipped(
                    "hex-add-bookmark-tip",
                    Button::new("hex-add-bookmark").xsmall().label("Add bookmark").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.add_bookmark();
                        cx.notify();
                    })),
                    theme::gloss("hex.Add bookmark"),
                ));
                if self.notes.bookmarks.is_empty() {
                    body = body.child(div().text_color(muted).child("No bookmarks"));
                }
                for (i, b) in self.notes.bookmarks.clone().into_iter().enumerate() {
                    let (lo, hi, id) = (b.lo, b.hi, b.id.clone());
                    body = body.child(
                        h_flex()
                            .id(("bookmark", i))
                            .gap_2()
                            .px_1()
                            .rounded(px(t.r))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.c.hover))
                            .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_ellipsis().child(b.name.clone()))
                            .child(div().flex_none().font_family(theme::mono()).text_color(muted).child(format!("{lo:04X}-{hi:04X}")))
                            .child(
                                div()
                                    .id(("bookmark-remove", i))
                                    .flex_none()
                                    .px_1()
                                    .text_color(muted)
                                    .child("✕")
                                    .tooltip(theme::gloss("hex.Remove bookmark"))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.notes.remove_bookmark(&id);
                                        this.save_notes();
                                        cx.stop_propagation();
                                        cx.notify();
                                    })),
                            )
                            .when(!b.comment.is_empty(), |d| d.tooltip(theme::tip(b.comment.clone())))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.reveal(lo, hi);
                                cx.notify();
                            })),
                    );
                }
            }
        }
        v_flex().w(px(380.)).flex_none().h_full().border_l_1().border_color(theme::border()).child(h_flex().px_2().bg(t.c.surface).child(tabs)).child(body)
    }
}

impl Render for HexWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        let has = self.read(cx).is_some();
        let decode = self.decode;
        let segs = Decode::ALL.iter().map(|d| theme::Segment::new(d.label()).about(glossary::text(&format!("hex.{}", d.label())))).collect();
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_3()
            .bg(c.surface)
            .border_b_1()
            .border_color(theme::border())
            .child(theme::tipped(
                "hex-follow-tip",
                Checkbox::new("hex-follow").xsmall().tab_stop(false).label("Fit rows to entry").checked(self.follow).on_click(cx.listener(|this, on: &bool, _, cx| {
                    this.follow = *on;
                    cx.notify();
                })),
                theme::gloss("hex.Fit rows to entry"),
            ))
            .child(theme::segmented(
                "hex-decode",
                segs,
                Decode::ALL.iter().position(|d| *d == decode),
                true,
                64.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    this.decode = Decode::ALL[*ix];
                    cx.notify();
                }),
            ));
        let footer = self.frame.as_ref().map(|f| self.sel.footer(&f.map)).unwrap_or_default();
        let count = self.frame.as_ref().map_or(0, |f| f.rows.count());
        let list = uniform_list("hex-rows", count, cx.processor(Self::hex_rows)).track_scroll(&self.scroll).size_full();
        let side = self.render_side(cx);
        let strip = self.render_strip(cx);
        let root = v_flex().id("hex-window").key_context("EecUi").track_focus(&self.focus).on_action(cx.listener(|this, _: &app::Blur, window, cx| window.focus(&this.focus, cx)));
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
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .px_2()
                            .bg(c.list)
                            .when(!has, |d| d.child(div().text_color(c.muted).child("No ROM")))
                            .child(list)
                            .vertical_scrollbar(&self.scroll),
                    )
                    .child(strip)
                    .child(side),
            )
            .child(div().id("hex-footer").px_2().h(px(t.row)).bg(c.surface).border_t_1().border_color(theme::border()).font_family(theme::mono()).text_color(c.text_2).whitespace_nowrap().child(footer).tooltip(theme::gloss("hex.Selection")))
    }
}
