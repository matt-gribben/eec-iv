//! The Hex window (`docs/plans/analysis-workbench.md` Part 5, HX1 and HX2): one segment of the
//! image as hex (an 8061's 64 KB; on an 8065 the unbanked space or one bank, chosen at the top),
//! each byte coloured by what it is (its ledger entry, else what the program database says), with
//! the overview strip and its read-heat channel, the selection footer, and the side tabs:
//! Inspector (the byte read every way, and the debugger's watchpoints, one on the selection),
//! Definition (the ledger tree with live values), Bookmarks (the strategy's notes), Data (the
//! image's checksum, read heat and the bytes read that nothing defines, entropy, classes and heat
//! over the segment, the histogram), Find (bytes, numbers, text and instructions) and View (the
//! selection as a table, a curve or words, with a table's column count guessed, HX3).
//!
//! The tree and the colours follow the ledger that names the image: the verified one, or the
//! Authoring window's draft while its preview is on (`Session::naming_ledger`).
//!
//! Everything it shows comes from the session (`Session::region_map`, `image_checksum`,
//! `find_matches`, `read_heat`, the notes and the debugger) and `hexmodel.rs`; every change goes
//! through the session's commands. It reads the main window's machine on its own 10 Hz timer, as
//! Instruments does.

use crate::app::{self as app, EecApp};
use crate::glossary;
use crate::hexmodel::{self, Decode, FindMode, HexRows, Selection, TreeRow, WATCH_KINDS};
use crate::theme::{self, RegionPalette};
use eec_emu::datainfo::{self, Found, HeatRange, Window as DataWindow};
use eec_emu::debug::WatchOn;
use eec_emu::program::Loc;
use eec_emu::regions::{self, RegionKind, RegionMap};
use eec_emu::session::{Command, ImageChecksum};
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_millis(100);
/// How often the region map is rebuilt while the window shows (recorded lookups and edits).
const MAP_EVERY: Duration = Duration::from_secs(1);
/// The overview strip's width, px.
pub const STRIP_W: f32 = 14.0;
/// The side tabs, in order.
pub const TABS: [&str; 6] = ["Inspector", "Definition", "Bookmarks", "Data", "Find", "View"];
/// The View tab's kinds, in order.
pub const VIEW_KINDS: [&str; 3] = ["Table", "Curve", "Words"];
/// The most bytes the View tab shows.
const VIEW_MAX: u32 = 1024;
/// The View tab's widest table.
const VIEW_MAX_COLS: i32 = 64;

/// What a frame needs, copied out of the machine so drawing does not hold the app.
struct Frame {
    /// The shown segment's bytes, from its first location.
    bytes: Vec<u8>,
    rows: HexRows,
    tree: Vec<TreeRow>,
    inspector: Vec<(&'static str, String)>,
    /// The strip's heat channel, one value 0-1 per strip cell (empty with no heat).
    heat: Vec<f32>,
    /// The debugger's watchpoints (text, bank, first address).
    watches: Vec<(String, Option<u8>, u16)>,
    /// The Data tab's view, worked out only while it shows.
    data: Option<DataView>,
    /// The View tab's bytes and column guess, worked out only while it shows.
    view: Option<ViewData>,
}

/// The View tab's last column guess: (selection and sign, when, (count, where from)).
type ViewGuess = ((Loc, Loc, bool), Instant, (Option<u16>, eec_emu::visual::From));

/// What the View tab shows of the selection.
struct ViewData {
    /// The selection's first location, and its bytes (at most [`VIEW_MAX`]).
    lo: Loc,
    bytes: Vec<u8>,
    /// The column count for a table, and where it came from.
    guess: Option<(Option<u16>, eec_emu::visual::From)>,
}

/// What the Data tab shows.
struct DataView {
    checksum: Option<ImageChecksum>,
    sha256: String,
    strategy: String,
    calibration: String,
    /// (word sum, byte sum) of the selection.
    sel: (u16, u8),
    windows: Vec<DataWindow>,
    /// Of the selection when it is longer than a byte, else of the segment.
    hist: [u32; 256],
    heat_on: bool,
    read: u64,
    in_entries: u64,
    undefined: Vec<HeatRange>,
}

pub struct HexWindow {
    app: WeakEntity<EecApp>,
    focus: FocusHandle,
    /// Another window's "Show in Hex", revealed again on the next frame: the first reveal can
    /// change the rows' width, and the list scrolls right once it has rows of that width.
    revealed: Option<(Loc, Loc)>,
    scroll: UniformListScrollHandle,
    side_scroll: ScrollHandle,
    sel: Selection,
    /// The segment shown (an index into the map's segments).
    segment: usize,
    /// Rows follow the entry at the cursor (a table's column count).
    follow: bool,
    decode: Decode,
    tab: usize,
    watch_on: WatchOn,
    /// The region map, rebuilt every [`MAP_EVERY`], at a new image and when what names the
    /// image changes (the session's naming generation).
    map: Option<(RegionMap, Instant, String, u64)>,
    notes_path: Option<PathBuf>,
    /// The strategy the notes were loaded for.
    notes_key: Option<String>,
    /// Where the strip and plot were drawn, for clicks on them.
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
    /// A message under the find fields, and whether it is an error.
    find_note: Option<(String, bool)>,
    /// View tab: the kind (an index into [`VIEW_KINDS`]), signed cells (X for a curve), word
    /// pairs, and the column count chosen (`None`: the guess).
    view_kind: usize,
    view_signed: bool,
    view_word: bool,
    view_cols: Option<u16>,
    /// The last column guess: (selection and sign, when, the guess).
    view_guess: Option<ViewGuess>,
    _refresh: Task<()>,
}

/// The app's notes folder: `EEC_NOTES_DIR`, else the platform's data folder.
pub fn notes_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("EEC_NOTES_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = if cfg!(target_os = "macos") { home.join("Library/Application Support") } else { std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from) };
    Some(base.join("eec-emu/notes"))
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
            revealed: None,
            scroll: UniformListScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
            sel: Selection::at(0x2000),
            segment: 0,
            follow: true,
            decode: Decode::Ascii,
            tab: 0,
            watch_on: WatchOn::Write,
            map: None,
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
            find_note: None,
            view_kind: 0,
            view_signed: false,
            view_word: false,
            view_cols: None,
            view_guess: None,
            _refresh: refresh,
        }
    }

    /// The region map now.
    pub fn region_map(&self) -> Option<&RegionMap> {
        self.map.as_ref().map(|m| &m.0)
    }

    /// The segment shown, as (first, last) location.
    fn span(&self) -> Option<(Loc, Loc)> {
        let s = self.region_map()?.segments().get(self.segment)?;
        Some((s.lo_loc(), s.hi_loc()))
    }

    /// Selects `lo..=hi` (in one segment), shows its segment and scrolls it into view.
    pub fn reveal(&mut self, lo: Loc, hi: Loc) {
        self.sel = Selection { anchor: lo, cursor: hi };
        let Some(map) = self.region_map() else { return };
        let seg = hexmodel::segment_of(map, lo);
        let s = &map.segments()[seg];
        let (w, align) = if self.follow { hexmodel::follow(map, lo) } else { (hexmodel::DEFAULT_WIDTH, s.lo_loc()) };
        let rows = HexRows::new(s.lo_loc(), s.hi_loc(), w, align);
        self.segment = seg;
        self.scroll.scroll_to_item_strict(rows.row_of(lo), ScrollStrategy::Center);
    }

    /// Runs a debugger or notes command through the session; the notes are saved after a change.
    fn command(&mut self, cmd: Command, cx: &mut Context<Self>) -> Result<(), String> {
        let app = self.app.upgrade().ok_or("No ROM")?;
        let saves = matches!(cmd, Command::Bookmark { .. } | Command::Unbookmark { .. });
        let text = app.update(cx, |a, cx| {
            let r = a.machine.debug_command(cmd);
            cx.notify();
            r.map(|_| a.machine.session().notes().to_toml())
        })?;
        if saves && let Some(p) = &self.notes_path {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            std::fs::write(p, text).map_err(|e| format!("Can't save the notes: {e}"))?;
        }
        Ok(())
    }

    /// Loads the notes of the image's strategy when it changed.
    fn sync_notes(&mut self, key: String, cx: &mut Context<Self>) {
        if Some(&key) == self.notes_key.as_ref() {
            return;
        }
        self.notes_key = Some(key);
        let Some(app) = self.app.upgrade() else { return };
        self.notes_path = app.read(cx).machine.session().notes_path(notes_dir().as_deref());
        if let Some(text) = self.notes_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            // Notes for another strategy, or a file that does not parse, are left on disk.
            let _ = app.update(cx, |a, _| a.machine.debug_command(Command::Notes { text: Some(text) }));
        }
    }

    fn add_bookmark(&mut self, cx: &mut Context<Self>) {
        let Some(map) = self.region_map() else { return };
        let (lo, hi) = (self.sel.lo(), self.sel.hi());
        let name = match map.at(lo) {
            Some(r) if r.entry.is_some() && r.lo == lo && r.hi == hi => r.name.clone().unwrap_or_else(|| r.entry.clone().unwrap_or_default()),
            _ => hexmodel::span(map, lo, hi),
        };
        let base = eec_emu::notes::slug(&name);
        let Some(app) = self.app.upgrade() else { return };
        let taken: Vec<String> = app.read(cx).machine.session().notes().bookmarks.iter().map(|b| b.id.clone()).collect();
        let mut id = base.clone();
        let mut k = 2;
        while taken.contains(&id) {
            id = format!("{base}_{k}");
            k += 1;
        }
        let len = self.sel.len().min(0xFFFF) as u16;
        let addr = map.addr(lo);
        let _ = self.command(Command::Bookmark { id: Some(id), name, addr, len, comment: String::new(), color: None, this_calibration: false }, cx);
    }

    /// Reads what this frame shows from the app.
    fn read(&mut self, cx: &mut Context<Self>) -> Option<()> {
        let app = self.app.upgrade()?;
        let (key, naming) = {
            let s = app.read(cx).machine.session();
            s.cpu()?;
            (s.strategy_key_text(), s.naming_generation())
        };
        let stale = self.map.as_ref().is_none_or(|(_, at, k, g)| *k != key || *g != naming || at.elapsed() >= MAP_EVERY);
        if stale {
            let fresh = self.map.as_ref().is_none_or(|(_, _, k, _)| *k != key);
            let map = app.read(cx).machine.session().region_map().ok()?;
            let start = fresh.then(|| hexmodel::start_loc(&map));
            self.map = Some((map, Instant::now(), key.clone(), naming));
            if let Some(at) = start {
                self.reveal(at, at);
            }
        }
        self.sync_notes(key, cx);
        let app = app.read(cx);
        let m = &app.machine;
        let s = m.session();
        let cpu = s.cpu()?;
        let map = &self.map.as_ref()?.0;
        let banked = map.banked();
        self.segment = self.segment.min(map.segments().len().saturating_sub(1));
        let (lo, hi) = self.span()?;
        if !(lo..=hi).contains(&self.sel.cursor) {
            self.sel = Selection::at(lo);
        }
        let bytes = datainfo::bytes(&cpu.bus, banked, lo, hi);
        let (w, align) = if self.follow { hexmodel::follow(map, self.sel.cursor) } else { (hexmodel::DEFAULT_WIDTH, lo) };
        let rows = HexRows::new(lo, hi, w, align);
        let tree = m.naming_ledger().map(|l| hexmodel::ledger_rows(l, map, cpu)).unwrap_or_default();
        let a = self.sel.cursor;
        let (b, b1) = (regions::byte(&cpu.bus, banked, a), regions::byte(&cpu.bus, banked, a + 1));
        let word = u16::from_le_bytes([b, b1]);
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
        if let Some((RegionKind::Table, Some(k), signed)) = r.map(|r| (r.kind, r.scale, r.signed)) {
            inspector.push(("value", hexmodel::compact(if signed { b as i8 as f64 } else { b as f64 } * k)));
        }
        if let Some(row) = tree.iter().find(|t| matches!(t.section, "ram" | "scalars") && t.at == a) {
            inspector.push(("value", row.value.map(|v| format!("{} {}", hexmodel::compact(v), row.unit).trim().to_string()).unwrap_or_default()));
        }
        if let Some(i) = s.program().ok().and_then(|p| p.instr(a)) {
            inspector.push(("instruction", i.to_string()));
        }
        let heat = s.read_heat();
        if let Some(h) = heat {
            inspector.push(("reads", h.get(a as usize).copied().unwrap_or(0).to_string()));
        }
        let strip_heat = heat.map(|h| hexmodel::heat_cells(h, lo, hi, 512)).unwrap_or_default();
        let watches = s.debugger().watchpoints().iter().map(|w| (hexmodel::watch_text(w), w.bank, w.lo)).collect();
        let data = (self.tab == 3).then(|| {
            let none: [u32; 0] = [];
            let h = heat.unwrap_or(&none);
            let (sl, sh) = (self.sel.lo(), self.sel.hi());
            let hist = if sh > sl { datainfo::histogram(&cpu.bus, banked, sl, sh) } else { datainfo::histogram(&cpu.bus, banked, lo, hi) };
            let ranges = datainfo::heat_ranges(map, h, lo, hi);
            let rom = |r: &&HeatRange| !matches!(r.kind, RegionKind::Ram | RegionKind::Memory | RegionKind::Register | RegionKind::Sfr | RegionKind::ZeroRegister);
            let read = ranges.iter().filter(rom).map(|r| (r.hi - r.lo) as u64 + 1).sum();
            let in_entries = ranges.iter().filter(rom).filter(|r| r.entry.is_some()).map(|r| (r.hi - r.lo) as u64 + 1).sum();
            let image = s.current_image().unwrap_or_default();
            DataView {
                checksum: s.image_checksum().ok().flatten(),
                sha256: eec_emu::sha256::hex(&image),
                strategy: s.strategy_key_text(),
                calibration: s.calibration_text(),
                sel: (datainfo::word_sum(&cpu.bus, banked, sl, sh), datainfo::byte_sum(&cpu.bus, banked, sl, sh)),
                windows: datainfo::windows(&cpu.bus, map, h, lo, hi, ((hi - lo + 1) / 256).max(16)),
                hist,
                heat_on: heat.is_some(),
                read,
                in_entries,
                undefined: ranges.into_iter().filter(|r| r.entry.is_none() && (r.kind.is_calibration() || matches!(r.kind, RegionKind::Data | RegionKind::Fill))).take(400).collect(),
            }
        });
        let view = (self.tab == 5).then(|| {
            let (sl, sh) = (self.sel.lo(), self.sel.hi());
            let sh = sh.min(sl + VIEW_MAX - 1);
            let bytes = datainfo::bytes(&cpu.bus, banked, sl, sh);
            // The guess walks the code's lookup calls: worked out again when the selection or the
            // sign changes, else every MAP_EVERY (the run may read the table meanwhile).
            let key = (sl, sh, self.view_signed);
            let guess = (self.view_kind == 0).then(|| match &self.view_guess {
                Some((k, at, g)) if *k == key && at.elapsed() < MAP_EVERY => *g,
                _ => {
                    let g = s.column_guess(map.addr(sl), &bytes, self.view_signed).map_or((None, eec_emu::visual::From::Flat), |g| (g.cols, g.from));
                    self.view_guess = Some((key, Instant::now(), g));
                    g
                }
            });
            ViewData { lo: sl, bytes, guess }
        });
        self.frame = Some(Frame { bytes, rows, tree, inspector, heat: strip_heat, watches, data, view });
        Some(())
    }

    fn hex_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let (Some(f), Some(map)) = (&self.frame, self.region_map()) else { return Vec::new() };
        let t = theme::tok();
        let pal = RegionPalette::for_theme(theme::kind());
        let (muted, sel_bg, sel_fg) = (t.c.muted, t.c.selected, t.c.on_selected);
        let decode = self.decode;
        let sel = self.sel;
        let lo = f.rows.lo;
        range
            .map(|r| {
                let addrs = f.rows.row(r);
                let start = f.rows.row_start(r);
                let mut row = h_flex().id(("hex-row", r)).h(px(t.row)).font_family(theme::mono()).text_size(px(t.t_ui)).whitespace_nowrap();
                let first = map.addr(start.max(lo as i64) as Loc);
                let label = match first.bank {
                    Some(b) => format!("{b}:{:04X}", first.addr as i64 - (start.max(lo as i64) - start)),
                    None => format!("{:04X}", (first.addr as i64 - (start.max(lo as i64) - start)).max(0)),
                };
                row = row.child(div().w(px(t.t_ui * theme::MONO_ADVANCE * 8.0)).text_color(muted).child(label));
                // Padding where the first row starts before the segment.
                let pad = (*addrs.start() as i64 - start) as usize;
                for _ in 0..pad {
                    row = row.child(div().w(px(t.t_ui * theme::MONO_ADVANCE * 3.0)));
                }
                let mut decoded = String::new();
                for a in addrs.clone() {
                    let b = f.bytes[(a - lo) as usize];
                    let region = map.at(a);
                    let in_sel = sel.contains(a);
                    decoded.push_str(&decode.cell(b, region));
                    row = row.child(
                        div()
                            .id(("hex-byte", a as usize))
                            .w(px(t.t_ui * theme::MONO_ADVANCE * 3.0))
                            .text_color(if in_sel { sel_fg } else { hexmodel::colour(pal, region.map_or(RegionKind::Data, |r| r.kind)) })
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
        let (Some(f), Some(map), Some((lo, hi))) = (&self.frame, self.region_map(), self.span()) else { return div().id("hex-strip") };
        let pal = RegionPalette::for_theme(theme::kind());
        let colours: Vec<Hsla> = hexmodel::strip(map, lo, hi, 512).iter().map(|k| hexmodel::colour(pal, *k).into()).collect();
        let span = (hi - lo + 1) as f32;
        let view = {
            let top = top_row(&self.scroll);
            let v0 = ((f.rows.row_start(top) - lo as i64).max(0) as f32 / span).min(1.0);
            (v0, (v0 + 40.0 * f.rows.width as f32 / span).min(1.0))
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
                    window.paint_quad(fill(Bounds { origin: point(b.origin.x + b.size.width - px(4.), y), size: size(px(4.), hh.max(px(1.))) }, Hsla { a: *v, ..warn }));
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
                        let a = lo + (fy * (hi - lo) as f32) as Loc;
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
        let what = match hexmodel::find_what(self.find_mode, &text, &scale, self.find_word, self.find_signed) {
            Ok(w) => w,
            Err(e) => {
                self.find_note = Some((e, true));
                return;
            }
        };
        let (Some(app), Some(map)) = (self.app.upgrade(), self.region_map()) else { return };
        let range = self.find_in_sel.then(|| (map.addr(self.sel.lo()), map.addr(self.sel.hi())));
        match app.read(cx).machine.session().find_matches(&what, range.map(|r| r.0), range.map(|r| r.1), Some(500)) {
            Ok((found, more, _)) => {
                self.find_note = found.is_empty().then(|| ("Not found".to_string(), false));
                self.found = found;
                self.found_more = more;
            }
            Err(e) => self.find_note = Some((e, true)),
        }
    }

    fn render_inspector(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let muted = t.c.muted;
        let Some(f) = &self.frame else { return body };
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
        // The debugger's watchpoints, and one on the selection.
        let kinds = WATCH_KINDS.iter().map(|(_, l)| theme::Segment::new(*l).about(glossary::text(&format!("hexw.{l}")))).collect();
        body = body
            .child(theme::section_tip("Watchpoints", "hexw-section", glossary::text("hexw.Watchpoints")))
            .child(
                h_flex()
                    .gap_2()
                    .child(theme::segmented(
                        "hexw-kind",
                        kinds,
                        WATCH_KINDS.iter().position(|(w, _)| *w == self.watch_on),
                        true,
                        52.0,
                        cx.listener(|this, ix: &usize, _, cx| {
                            this.watch_on = WATCH_KINDS[*ix].0;
                            cx.notify();
                        }),
                    ))
            )
            .child(
                h_flex()
                    .child(theme::tipped(
                        "hexw-add-tip",
                        theme::button(
                            Button::new("hexw-add").xsmall().label("Watch selection").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(map) = this.region_map() {
                                    let cmd = this.sel.watch(map, this.watch_on);
                                    let _ = this.command(cmd, cx);
                                }
                                cx.notify();
                            })),
                            false,
                        ),
                        theme::gloss("hexw.Watch selection"),
                    )),
            );
        if f.watches.is_empty() {
            body = body.child(div().text_color(muted).child("No watchpoints"));
        }
        for (i, (text, bank, lo)) in f.watches.iter().cloned().enumerate() {
            body = body.child(
                h_flex()
                    .id(("hexw", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.c.hover))
                    .font_family(theme::mono())
                    .child(div().flex_1().child(text))
                    .child(div().id(("hexw-remove", i)).flex_none().px_1().text_color(muted).child("✕").tooltip(theme::gloss("hexw.Remove")).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let _ = this.command(Command::Unwatch { addr: Some(eec_emu::addr::Addr { bank, addr: lo }) }, cx);
                        cx.stop_propagation();
                        cx.notify();
                    })))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(at) = this.region_map().and_then(|m| m.loc(eec_emu::addr::Addr { bank, addr: lo })) {
                            this.reveal(at, at);
                        }
                        cx.notify();
                    })),
            );
        }
        body
    }

    fn render_data(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, c) = (t.c.muted, t.c);
        let (Some(d), Some(map), Some((lo, hi))) = (self.frame.as_ref().and_then(|f| f.data.as_ref()), self.region_map(), self.span()) else { return body };
        let line = |k: &'static str, v: String| h_flex().gap_2().child(div().w(px(90.)).flex_none().text_color(muted).child(k)).child(div().font_family(theme::mono()).whitespace_nowrap().overflow_hidden().text_ellipsis().child(v));
        body = body.child(theme::section_tip("Checksum", "hexd-checksum", glossary::text("hexd.Checksum")));
        match &d.checksum {
            Some(k) => {
                let range = |(l, h): &(eec_emu::addr::Addr, eec_emu::addr::Addr)| match l.bank {
                    Some(b) => format!("{b}:{:04X}-{:04X}", l.addr, h.addr),
                    None => format!("{:04X}-{:04X}", l.addr, h.addr),
                };
                let ranges: Vec<String> = k.ranges.iter().map(range).collect();
                let table = k.table.map(|t| format!(", table {t:04X}")).unwrap_or_default();
                body = body.child(line("Range", format!("{}{table}", ranges.join(", ")))).child(
                    h_flex()
                        .gap_2()
                        .child(div().w(px(90.)).flex_none().text_color(muted).child("Sum"))
                        .child(theme::lamp_dot(true, theme::DOT, if k.holds() { theme::Role::Ok } else { theme::Role::Error }, false))
                        .child(div().font_family(theme::mono()).child(if k.holds() { format!("{:04X}, holds", k.sum) } else { format!("{:04X}, fix {:04X}", k.sum, k.fix()) })),
                );
            }
            None => body = body.child(div().text_color(muted).child("No checksum found")),
        }
        let (ws, bs) = d.sel;
        body = body
            .child(line("Selection", format!("{}: word {ws:04X}, byte {bs:02X}", hexmodel::span(map, self.sel.lo(), self.sel.hi()))))
            .child(div().id("hexd-sha").child(line("SHA-256", d.sha256.clone())).tooltip(theme::tip(d.sha256.clone())))
            .child(line("Strategy", d.strategy.clone()))
            .child(line("Calibration", d.calibration.clone()));
        // Read heat.
        body = body.child(theme::section_tip("Read heat", "hexd-heat", glossary::text("hexd.Read heat"))).child(theme::tipped(
            "hexd-heat-on-tip",
            Checkbox::new("hexd-heat-on").xsmall().tab_stop(false).label("Count reads").checked(d.heat_on).on_click(cx.listener(|this, v: &bool, _, cx| {
                let _ = this.command(Command::TrackReads { on: *v }, cx);
                cx.notify();
            })),
            theme::gloss("hexd.Count reads"),
        ));
        if d.read > 0 {
            body = body.child(line("Read", format!("{} bytes, {} in entries", d.read, d.in_entries)));
            body = body.child(theme::section_tip("Read, not defined", "hexd-undefined", glossary::text("hexd.Read, not defined")));
            for (i, r) in d.undefined.iter().enumerate() {
                let (rl, rh) = (r.lo, r.hi);
                let span = hexmodel::span(map, rl, rh);
                body = body.child(
                    h_flex()
                        .id(("hexd-undef", i))
                        .gap_2()
                        .px_1()
                        .rounded(px(t.r))
                        .cursor_pointer()
                        .hover(|s| s.bg(c.hover))
                        .font_family(theme::mono())
                        .child(div().flex_none().w(px(104.)).child(span))
                        .child(div().flex_1().text_color(muted).child(r.kind.name()))
                        .child(div().flex_none().text_color(muted).child(r.reads.to_string()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.reveal(rl, rh);
                            cx.notify();
                        })),
                );
            }
        }
        // Entropy, classes and heat over the segment.
        let pal = RegionPalette::for_theme(theme::kind());
        let cols: Vec<(f32, Hsla, f32)> = d.windows.iter().map(|w| (w.entropy as f32 / 8.0, hexmodel::colour(pal, w.main_class()).into(), w.reads as f32)).collect();
        let max_reads = cols.iter().map(|x| x.2).fold(0.0f32, f32::max);
        let (text2, warn): (Hsla, Hsla) = (c.text_2.into(), c.warn.into());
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
        body = body.child(theme::section_tip("Over the range", "hexd-plot", glossary::text("hexd.Over the range"))).child(
            div().id("hexd-plot-area").h(px(96.)).w_full().cursor_pointer().child(plot).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if let Some(b) = pb.get() {
                        let fx = ((e.position.x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                        let a = lo + (fx * (hi - lo) as f32) as Loc;
                        this.reveal(a, a);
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
                        vec![theme::Segment::new("Byte").about(glossary::text("hexd.Byte")), theme::Segment::new("Word").about(glossary::text("hexd.Word"))],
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
        if let Some((note, error)) = &self.find_note {
            body = body.child(div().text_color(if *error { c.error } else { muted }).child(note.clone()));
        }
        if !self.found.is_empty() {
            body = body.child(div().text_color(muted).child(format!("{}{} found", self.found.len(), if self.found_more { "+" } else { "" })));
        }
        let Some(map) = self.region_map() else { return body };
        for (i, r) in self.found.iter().enumerate() {
            let (lo, hi) = (r.at, r.at + r.len.max(1) as Loc - 1);
            let at = map.describe(lo);
            body = body.child(
                h_flex()
                    .id(("hexd-found", i))
                    .gap_2()
                    .px_1()
                    .rounded(px(t.r))
                    .cursor_pointer()
                    .hover(|s| s.bg(c.hover))
                    .font_family(theme::mono())
                    .child(div().flex_none().w(px(56.)).child(hexmodel::short(map, lo)))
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

    /// The View tab: the selection as a table (cells coloured low to high, the column count
    /// guessed or chosen), a curve of byte or word pairs, or words.
    fn render_view(&self, mut body: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = theme::tok();
        let (muted, c) = (t.c.muted, t.c);
        let (Some(v), Some(map)) = (self.frame.as_ref().and_then(|f| f.view.as_ref()), self.region_map()) else { return body };
        body = body.child(
            h_flex()
                .gap_2()
                .child(theme::segmented(
                    "hexv-kind",
                    VIEW_KINDS.iter().map(|k| theme::Segment::new(*k).about(glossary::text(&format!("hexv.{k}")))).collect(),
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
            return body.child(div().text_color(muted).child("Select two or more bytes"));
        }
        let signed = self.view_signed;
        match self.view_kind {
            0 => {
                let guessed = v.guess.and_then(|g| g.0);
                let cols = self.view_cols.or(guessed).unwrap_or(hexmodel::DEFAULT_WIDTH).max(1);
                let said = match v.guess {
                    Some((Some(g), from)) => format!("{g} from the {}", from.name()),
                    _ => "Every width fits".to_string(),
                };
                fn step(d: i32) -> impl Fn(&mut HexWindow, &ClickEvent, &mut Window, &mut Context<HexWindow>) {
                    move |this, _, _, cx| {
                        let guessed = this.frame.as_ref().and_then(|f| f.view.as_ref()).and_then(|v| v.guess).and_then(|g| g.0);
                        let now = this.view_cols.or(guessed).unwrap_or(hexmodel::DEFAULT_WIDTH) as i32;
                        this.view_cols = Some((now + d).clamp(1, VIEW_MAX_COLS) as u16);
                        cx.notify();
                    }
                }
                body = body.child(
                    h_flex()
                        .gap_2()
                        .child(div().text_color(muted).child("Columns"))
                        .child(Button::new("hexv-less").xsmall().label("-").tab_stop(false).on_click(cx.listener(step(-1))))
                        .child(div().font_family(theme::mono()).child(cols.to_string()))
                        .child(Button::new("hexv-more").xsmall().label("+").tab_stop(false).on_click(cx.listener(step(1))))
                        .child(theme::tipped(
                            "hexv-guess-tip",
                            Button::new("hexv-guess").xsmall().label("Guess").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.view_cols = None;
                                cx.notify();
                            })),
                            theme::gloss("hexv.Guess"),
                        ))
                        .child(div().text_color(muted).whitespace_nowrap().child(said)),
                );
                let rows = eec_emu::visual::as_table(&v.bytes, cols, signed);
                let (lo_v, hi_v) = rows.iter().flatten().fold((i64::MAX, i64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
                let span = (hi_v - lo_v).max(1) as f64;
                let mut grid = v_flex().gap(px(1.)).font_family(theme::mono()).text_size(px(t.t_note));
                for (r, row) in rows.iter().enumerate() {
                    let mut line = h_flex().gap(px(1.));
                    for (k, x) in row.iter().enumerate() {
                        let at = v.lo + (r * cols as usize + k) as Loc;
                        let tip = format!("{}  row {r}, column {k}", hexmodel::short(map, at));
                        line = line.child(div().id(("hexv-cell", at as usize)).w(px(28.)).flex_none().text_right().px(px(2.)).bg(t.heat((*x - lo_v) as f64 / span)).text_color(c.text).child(x.to_string()).tooltip(theme::tip(tip)));
                    }
                    grid = grid.child(line);
                }
                body = body.child(div().id("hexv-grid").overflow_x_scroll().child(grid));
            }
            1 => {
                let pairs = eec_emu::visual::as_pairs(&v.bytes, self.view_word, signed, false);
                body = body.child(theme::tipped(
                    "hexv-word-tip",
                    Checkbox::new("hexv-word").xsmall().tab_stop(false).label("Word pairs").checked(self.view_word).on_click(cx.listener(|this, b: &bool, _, cx| {
                        this.view_word = *b;
                        cx.notify();
                    })),
                    theme::gloss("hexv.Word pairs"),
                ));
                if pairs.is_empty() {
                    return body.child(div().text_color(muted).child("Select a whole pair"));
                }
                let range = |v: &mut dyn Iterator<Item = f64>| v.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
                let (x0, x1) = range(&mut pairs.iter().map(|p| p.0 as f64));
                let (y0, y1) = range(&mut pairs.iter().map(|p| p.1 as f64));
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
                body = body.child(theme::sunken(div().h(px(120.)).w_full().p_1().child(plot)));
                let w = if self.view_word { 4 } else { 2 };
                for (i, (x, y)) in pairs.iter().enumerate().take(64) {
                    let at = v.lo + (i * w) as Loc;
                    body = body.child(h_flex().gap_3().font_family(theme::mono()).child(div().w(px(56.)).text_color(muted).child(hexmodel::short(map, at))).child(div().w(px(70.)).child(format!("X {x}"))).child(div().child(format!("Y {y}"))));
                }
            }
            _ => {
                for (i, w) in eec_emu::visual::as_words(&v.bytes, signed).iter().enumerate().take(256) {
                    let at = v.lo + (2 * i) as Loc;
                    body = body.child(h_flex().gap_3().font_family(theme::mono()).child(div().w(px(56.)).text_color(muted).child(hexmodel::short(map, at))).child(div().child(w.to_string())));
                }
            }
        }
        body
    }

    fn render_side(&mut self, cx: &mut Context<Self>) -> Div {
        let t = theme::tok();
        let muted = t.c.muted;
        let mut tabs = TabBar::new("hex-side-tabs").underline().xsmall().selected_index(self.tab).on_click(cx.listener(|this, ix: &usize, _, cx| {
            this.tab = *ix;
            cx.notify();
        }));
        for name in TABS {
            tabs = tabs.child(Tab::new().label(name).tooltip(theme::gloss(&format!("hex.{name}"))));
        }
        let mut body = v_flex().id("hex-side-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.side_scroll).p_2().gap(px(1.)).bg(t.c.list);
        let (Some(f), Some(map)) = (&self.frame, self.region_map()) else { return v_flex().child(tabs) };
        match self.tab {
            0 => body = self.render_inspector(body, cx),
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
                    let (lo, hi) = (row.at, row.at + row.len.max(1) - 1);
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
                            .tooltip(theme::tip(format!("{}\n{} {} ({} bytes)", row.entry, hexmodel::short(map, row.at), row.layout, row.len)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.reveal(lo, hi);
                                cx.notify();
                            })),
                    );
                }
            }
            2 => {
                body = body.child(theme::tipped(
                    "hex-add-bookmark-tip",
                    theme::button(
                        Button::new("hex-add-bookmark").xsmall().label("Add bookmark").tab_stop(false).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.add_bookmark(cx);
                            cx.notify();
                        })),
                        false,
                    ),
                    theme::gloss("hex.Add bookmark"),
                ));
                let marks = self.app.upgrade().map(|a| a.read(cx).machine.session().notes().bookmarks.clone()).unwrap_or_default();
                if marks.is_empty() {
                    body = body.child(div().text_color(muted).child("No bookmarks"));
                }
                for (i, b) in marks.into_iter().enumerate() {
                    let id = b.id.clone();
                    let (Some(lo), Some(hi)) = (map.loc(b.at()), map.loc(eec_emu::addr::Addr { bank: b.bank, addr: b.hi })) else { continue };
                    let span = hexmodel::span(map, lo, hi);
                    body = body.child(
                        h_flex()
                            .id(("bookmark", i))
                            .gap_2()
                            .px_1()
                            .rounded(px(t.r))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.c.hover))
                            .child(div().flex_1().whitespace_nowrap().overflow_hidden().text_ellipsis().child(b.name.clone()))
                            .child(div().flex_none().font_family(theme::mono()).text_color(muted).child(span))
                            .child(div().id(("bookmark-remove", i)).flex_none().px_1().text_color(muted).child("✕").tooltip(theme::gloss("hex.Remove bookmark")).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                let _ = this.command(Command::Unbookmark { id: id.clone() }, cx);
                                cx.stop_propagation();
                                cx.notify();
                            })))
                            .when(!b.comment.is_empty(), |d| d.tooltip(theme::tip(b.comment.clone())))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.reveal(lo, hi);
                                cx.notify();
                            })),
                    );
                }
            }
            3 => body = self.render_data(body, cx),
            4 => body = self.render_find(body, cx),
            _ => body = self.render_view(body, cx),
        }
        v_flex().w(px(340.)).flex_none().h_full().border_l_1().border_color(theme::border()).child(h_flex().px_2().bg(t.c.surface).child(tabs)).child(body)
    }
}

/// What a user chose in Hex, carried when its tab moves to another window (workspace-tabs.md
/// W2): the segment, the selection, the decode, the side tab, follow.
#[derive(Clone)]
pub(crate) struct HexState {
    segment: usize,
    sel: Selection,
    decode: Decode,
    tab: usize,
    follow: bool,
}

impl HexWindow {
    pub(crate) fn save_state(&self) -> HexState {
        HexState { segment: self.segment, sel: self.sel, decode: self.decode, tab: self.tab, follow: self.follow }
    }

    pub(crate) fn restore_state(&mut self, s: HexState) {
        (self.segment, self.sel, self.decode, self.tab, self.follow) = (s.segment, s.sel, s.decode, s.tab, s.follow);
        self.revealed = None;
    }
}

impl Render for HexWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::tok();
        let c = t.c;
        let has = self.read(cx).is_some();
        // Another window asked to show a range here ("Show in Hex"), once the map is read.
        if let Some((lo, hi)) = self.revealed.take() {
            self.reveal(lo, hi);
        }
        if has && let Some((lo, hi)) = self.app.upgrade().and_then(|a| a.update(cx, |a, _| a.hex_reveal.take())) {
            self.reveal(lo, hi);
            self.revealed = Some((lo, hi));
        }
        let decode = self.decode;
        let segs = Decode::ALL.iter().map(|d| theme::Segment::new(d.label()).about(glossary::text(&format!("hex.{}", d.label())))).collect();
        let mut top = h_flex()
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
        // An 8065's segments: the unbanked space and each bank of the image.
        if let Some(map) = self.region_map().filter(|m| m.segments().len() > 1) {
            let banks = map.segments().iter().map(|s| theme::Segment::new(hexmodel::segment_label(s)).about(glossary::text(if s.bank.is_some() { "hex.Bank" } else { "hex.Unbanked" }))).collect();
            top = top.child(theme::segmented(
                "hex-segment",
                banks,
                Some(self.segment),
                true,
                72.0,
                cx.listener(|this, ix: &usize, _, cx| {
                    if let Some(s) = this.region_map().and_then(|m| m.segments().get(*ix)).copied() {
                        this.segment = *ix;
                        this.sel = Selection::at(s.lo_loc());
                        this.scroll.scroll_to_item_strict(0, ScrollStrategy::Top);
                    }
                    cx.notify();
                }),
            ));
        }
        let footer = self.region_map().map(|m| self.sel.footer(m)).unwrap_or_default();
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
                    .child(div().relative().flex_1().min_w_0().h_full().px_2().bg(c.list).when(!has, |d| d.child(div().text_color(c.muted).child("No ROM"))).child(list).vertical_scrollbar(&self.scroll))
                    .child(strip)
                    .child(side),
            )
            .child(div().id("hex-footer").px_2().h(px(t.row)).bg(c.surface).border_t_1().border_color(theme::border()).font_family(theme::mono()).text_color(c.text_2).whitespace_nowrap().child(footer).tooltip(theme::gloss("hex.Selection")))
    }
}
