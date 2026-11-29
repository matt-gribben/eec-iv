//! A calibration table as a 3-D surface, as tuning software draws one: the row axis and the column
//! axis on the floor, the table's value as height, one quad per cell gap coloured by its value.
//! Pure geometry (no GPUI): the view's yaw and pitch, an orthographic projection fitted to a box,
//! the quads ordered back to front for the painter, the axis edges facing the viewer for the
//! labels, and the live lookup's point on the surface.
//!
//! Breakpoints are evenly spaced, by index, as the grid view shows them: an axis whose
//! breakpoints bunch up (RPM 500, 600, 800, 1200, ...) keeps every cell the same width, so the
//! surface's shape is the table's shape cell for cell.

/// Height of the value axis against the floor's side (the floor is 1 × 1).
const HEIGHT: f64 = 0.6;
/// The margin kept round the drawing for its labels, pixels: across, and up and down.
const PAD_X: f64 = 96.0;
const PAD_Y: f64 = 46.0;

/// The viewer's angles, degrees: yaw turns the table about the vertical, pitch tilts the view
/// down onto it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub yaw: f64,
    pub pitch: f64,
}

impl Default for View {
    /// A three-quarter view from above, the first column on the left.
    fn default() -> View {
        View { yaw: -40.0, pitch: 28.0 }
    }
}

/// The pitch the view may take: from nearly edge-on to nearly straight down.
pub const PITCH: std::ops::RangeInclusive<f64> = 5.0..=85.0;

impl View {
    /// The view turned by a drag of `dx`, `dy` pixels: half a degree a pixel, yaw wrapping,
    /// pitch held inside [`PITCH`].
    pub fn dragged(self, dx: f64, dy: f64) -> View {
        let yaw = (self.yaw + dx * 0.5 + 180.0).rem_euclid(360.0) - 180.0;
        let pitch = (self.pitch + dy * 0.5).clamp(*PITCH.start(), *PITCH.end());
        View { yaw, pitch }
    }
}

/// A point of the table's space: `col` and `row` as fractional indexes, `value` in the
/// table's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TablePoint {
    pub row: f64,
    pub col: f64,
    pub value: f64,
}

/// One cell gap's quad on screen: its four corners, its mean value as 0-1 of the table's range
/// (for the heat colour), and its depth (larger is nearer).
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub pts: [(f32, f32); 4],
    pub t: f64,
    pub depth: f64,
}

/// A labelled tick on screen: where it sits and which breakpoint or value it labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub at: (f32, f32),
    /// The breakpoint index (rows, columns) or the value (height).
    pub of: f64,
}

/// Where the axis names go on screen: each the centre of its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisTitles {
    pub rows: (f32, f32),
    pub cols: (f32, f32),
    pub value: (f32, f32),
}

/// The surface of `cells` (`nrows` × `ncols`, row-major) seen from `view`, fitted into a
/// `w` × `h` box.
#[derive(Clone, Debug)]
pub struct Surface {
    nrows: usize,
    ncols: usize,
    cells: Vec<f64>,
    lo: f64,
    hi: f64,
    view: View,
    /// Screen = (x × scale + ox, y × scale + oy) after rotation.
    scale: f64,
    ox: f64,
    oy: f64,
}

impl Surface {
    /// `None` for a table with no cells or a row count that does not divide them.
    pub fn new(cells: &[f64], ncols: usize, view: View, w: f32, h: f32) -> Option<Surface> {
        if ncols == 0 || cells.is_empty() || !cells.len().is_multiple_of(ncols) || cells.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let nrows = cells.len() / ncols;
        let (lo, hi) = cells.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let mut s = Surface { nrows, ncols, cells: cells.to_vec(), lo, hi, view, scale: 1.0, ox: 0.0, oy: 0.0 };
        // Fit the box's eight corners, so the drawing keeps its size as the view turns and the
        // values change.
        let corners: Vec<(f64, f64)> = [0.0, 1.0].iter().flat_map(|&x| [0.0, 1.0].iter().flat_map(move |&z| [0.0, 1.0].map(|y| (x, y, z)))).map(|(x, y, z)| s.rotate(x - 0.5, y * HEIGHT - HEIGHT / 2.0, z - 0.5)).map(|(sx, sy, _)| (sx, sy)).collect();
        let (x0, x1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let (y0, y1) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        // Room for the labels outside the box: the values left of it, the breakpoints round it.
        let (fit_w, fit_h) = ((w as f64 - 2.0 * PAD_X).max(1.0), (h as f64 - 2.0 * PAD_Y).max(1.0));
        s.scale = (fit_w / (x1 - x0).max(1e-9)).min(fit_h / (y1 - y0).max(1e-9));
        s.ox = w as f64 / 2.0 - (x0 + x1) / 2.0 * s.scale;
        s.oy = h as f64 / 2.0 - (y0 + y1) / 2.0 * s.scale;
        Some(s)
    }

    /// The table's lowest and highest value.
    pub fn range(&self) -> (f64, f64) {
        (self.lo, self.hi)
    }

    /// Model space: x across the columns, z across the rows (each -0.5..0.5), y up. Turned by
    /// yaw about y, then tilted by pitch about the screen's horizontal: screen x right, screen y
    /// down, depth toward the viewer.
    fn rotate(&self, x: f64, y: f64, z: f64) -> (f64, f64, f64) {
        let (sy, cy) = self.view.yaw.to_radians().sin_cos();
        let (sp, cp) = self.view.pitch.to_radians().sin_cos();
        let (x1, z1) = (x * cy - z * sy, x * sy + z * cy);
        // Looking down by `pitch`: height goes up the screen by cos, floor depth by sin.
        let screen_y = -(y * cp - z1 * sp);
        let depth = y * sp + z1 * cp;
        (x1, screen_y, depth)
    }

    /// The model point of a table point: fractional indexes across the floor, the value as height.
    fn model(&self, p: TablePoint) -> (f64, f64, f64) {
        let fx = if self.ncols > 1 { p.col / (self.ncols - 1) as f64 } else { 0.5 };
        let fz = if self.nrows > 1 { p.row / (self.nrows - 1) as f64 } else { 0.5 };
        let fy = if self.hi > self.lo { (p.value - self.lo) / (self.hi - self.lo) } else { 0.5 };
        (fx - 0.5, fy * HEIGHT - HEIGHT / 2.0, fz - 0.5)
    }

    /// A table point on screen, with its depth.
    pub fn project(&self, p: TablePoint) -> (f32, f32, f64) {
        let (x, y, z) = self.model(p);
        let (sx, sy, d) = self.rotate(x, y, z);
        ((sx * self.scale + self.ox) as f32, (sy * self.scale + self.oy) as f32, d)
    }

    fn at(&self, r: usize, c: usize) -> TablePoint {
        TablePoint { row: r as f64, col: c as f64, value: self.cells[r * self.ncols + c] }
    }

    /// The quads between neighbouring breakpoints, farthest first. A one-row or one-column table
    /// has no quads (see [`Surface::lines`]).
    pub fn quads(&self) -> Vec<Quad> {
        let span = (self.hi - self.lo).max(1e-12);
        let mut out = Vec::with_capacity(self.nrows.saturating_sub(1) * self.ncols.saturating_sub(1));
        for r in 0..self.nrows.saturating_sub(1) {
            for c in 0..self.ncols.saturating_sub(1) {
                let corners = [self.at(r, c), self.at(r, c + 1), self.at(r + 1, c + 1), self.at(r + 1, c)];
                let proj = corners.map(|p| self.project(p));
                let mean = corners.iter().map(|p| p.value).sum::<f64>() / 4.0;
                let t = if self.hi > self.lo { (mean - self.lo) / span } else { 0.5 };
                let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                out.push(Quad { pts: proj.map(|p| (p.0, p.1)), t, depth });
            }
        }
        out.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        out
    }

    /// The breakpoint lines of a table with one row or one column (a ribbon has no area): each
    /// line's points on screen.
    pub fn lines(&self) -> Vec<Vec<(f32, f32)>> {
        let pts = |it: &mut dyn Iterator<Item = TablePoint>| it.map(|p| self.project(p)).map(|p| (p.0, p.1)).collect::<Vec<_>>();
        if self.nrows == 1 {
            vec![pts(&mut (0..self.ncols).map(|c| self.at(0, c)))]
        } else if self.ncols == 1 {
            vec![pts(&mut (0..self.nrows).map(|r| self.at(r, 0)))]
        } else {
            Vec::new()
        }
    }

    /// The floor's corner nearest the viewer, as (row, col) indexes.
    fn near_corner(&self) -> (f64, f64) {
        let (rmax, cmax) = ((self.nrows - 1) as f64, (self.ncols - 1) as f64);
        let floor = |r: f64, c: f64| TablePoint { row: r, col: c, value: self.lo };
        [(0.0, 0.0), (0.0, cmax), (rmax, 0.0), (rmax, cmax)].into_iter().max_by(|a, b| self.project(floor(a.0, a.1)).2.total_cmp(&self.project(floor(b.0, b.1)).2)).unwrap_or((0.0, 0.0))
    }

    /// The column labels: one per breakpoint along the floor edge nearest the viewer (the row
    /// at the near corner), at most one every `min_gap` pixels.
    pub fn col_ticks(&self, min_gap: f32) -> Vec<Tick> {
        let (r, _) = self.near_corner();
        self.thin((0..self.ncols).map(|c| Tick { at: self.floor_at(r, c as f64), of: c as f64 }).collect(), min_gap)
    }

    /// The row labels, along the other floor edge through the near corner.
    pub fn row_ticks(&self, min_gap: f32) -> Vec<Tick> {
        let (_, c) = self.near_corner();
        self.thin((0..self.nrows).map(|r| Tick { at: self.floor_at(r as f64, c), of: r as f64 }).collect(), min_gap)
    }

    /// The value labels, up the vertical edge at the floor corner leftmost on screen: `values`
    /// placed by height (those outside the table's range are dropped).
    pub fn value_ticks(&self, values: &[f64]) -> Vec<Tick> {
        let (rmax, cmax) = ((self.nrows - 1) as f64, (self.ncols - 1) as f64);
        let corners = [(0.0, 0.0), (0.0, cmax), (rmax, 0.0), (rmax, cmax)];
        let (r, c) = corners.into_iter().min_by(|a, b| self.floor_at(a.0, a.1).0.total_cmp(&self.floor_at(b.0, b.1).0)).unwrap_or((0.0, 0.0));
        values.iter().filter(|&&v| v >= self.lo - 1e-9 && v <= self.hi + 1e-9).map(|&v| {
            let p = self.project(TablePoint { row: r, col: c, value: v });
            Tick { at: (p.0, p.1), of: v }
        }).collect()
    }

    /// [`Surface::value_ticks`] less those within `gap` pixels of any of `floor` (the row and
    /// column labels meet the value edge at its foot).
    pub fn value_ticks_clear(&self, values: &[f64], floor: &[Tick], gap: f32) -> Vec<Tick> {
        self.value_ticks(values).into_iter().filter(|v| floor.iter().all(|f| ((f.at.0 - v.at.0).powi(2) + (f.at.1 - v.at.1).powi(2)).sqrt() >= gap)).collect()
    }

    /// The vertical edge the value labels sit on: its foot and its top, on screen.
    pub fn value_edge(&self) -> [(f32, f32); 2] {
        let t = self.value_ticks(&[self.lo, self.hi]);
        match t.as_slice() {
            [a, b] => [a.at, b.at],
            _ => {
                let p = self.floor_at(0.0, 0.0);
                [p, p]
            }
        }
    }

    /// The floor's outline (at the table's lowest value), on screen.
    pub fn floor(&self) -> [(f32, f32); 4] {
        let (rmax, cmax) = ((self.nrows - 1) as f64, (self.ncols - 1) as f64);
        [self.floor_at(0.0, 0.0), self.floor_at(0.0, cmax), self.floor_at(rmax, cmax), self.floor_at(rmax, 0.0)]
    }

    fn floor_at(&self, r: f64, c: f64) -> (f32, f32) {
        let p = self.project(TablePoint { row: r, col: c, value: self.lo });
        (p.0, p.1)
    }

    /// Ticks kept at least `min_gap` apart on screen, the first and last always kept.
    fn thin(&self, ticks: Vec<Tick>, min_gap: f32) -> Vec<Tick> {
        let n = ticks.len();
        let mut out: Vec<Tick> = Vec::new();
        for (i, t) in ticks.into_iter().enumerate() {
            let far = |a: &Tick| ((a.at.0 - t.at.0).powi(2) + (a.at.1 - t.at.1).powi(2)).sqrt() >= min_gap;
            if i == 0 || out.last().is_some_and(far) {
                out.push(t);
            } else if i + 1 == n {
                // The last breakpoint replaces a kept one too near it.
                out.pop();
                out.push(t);
            }
        }
        out
    }

    /// The axis names' places: the row and column names out from the middle of their floor edge
    /// (the edges the breakpoint labels are on), `row_gap` and `col_gap` pixels beyond it, away
    /// from the floor's centre; the value name `value_gap` pixels above the top of the value edge.
    pub fn axis_titles(&self, row_gap: f32, col_gap: f32, value_gap: f32) -> AxisTitles {
        let (rmax, cmax) = ((self.nrows - 1) as f64, (self.ncols - 1) as f64);
        let (r, c) = self.near_corner();
        let centre = self.floor_at(rmax / 2.0, cmax / 2.0);
        let out = |mid: (f32, f32), gap: f32| {
            let (dx, dy) = (mid.0 - centre.0, mid.1 - centre.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-3 { (mid.0, mid.1 + gap) } else { (mid.0 + dx / len * gap, mid.1 + dy / len * gap) }
        };
        let top = self.value_edge()[1];
        AxisTitles { rows: out(self.floor_at(rmax / 2.0, c), row_gap), cols: out(self.floor_at(r, cmax / 2.0), col_gap), value: (top.0, top.1 - value_gap) }
    }

    /// The live lookup on screen: its point on the surface and the point under it on the floor.
    pub fn cursor(&self, row: f64, col: f64, value: f64) -> ((f32, f32), (f32, f32)) {
        let p = self.project(TablePoint { row, col, value });
        ((p.0, p.1), self.floor_at(row, col))
    }
}

#[cfg(test)]
mod tests {
    use super::{Surface, TablePoint, View};

    fn table() -> Vec<f64> {
        // 3 rows × 4 columns rising to the far corner.
        (0..3).flat_map(|r| (0..4).map(move |c| (r * 4 + c) as f64)).collect()
    }

    /// The surface stays inside its box, clear of the label margin, at any view.
    #[test]
    fn fits_the_box_at_any_view() {
        for yaw in [-180.0, -90.0, -40.0, 0.0, 45.0, 135.0] {
            for pitch in [5.0, 28.0, 85.0] {
                let s = Surface::new(&table(), 4, View { yaw, pitch }, 600.0, 400.0).unwrap();
                for q in s.quads() {
                    for (x, y) in q.pts {
                        assert!((90.0..=510.0).contains(&x) && (40.0..=360.0).contains(&y), "yaw {yaw} pitch {pitch}: ({x}, {y})");
                    }
                }
            }
        }
    }

    /// Higher values sit higher on screen, and the quads come farthest first.
    #[test]
    fn height_is_up_and_quads_are_back_to_front() {
        let s = Surface::new(&table(), 4, View::default(), 600.0, 400.0).unwrap();
        let low = s.project(TablePoint { row: 1.0, col: 1.0, value: 0.0 });
        let high = s.project(TablePoint { row: 1.0, col: 1.0, value: 11.0 });
        assert!(high.1 < low.1, "up the screen: {high:?} {low:?}");
        let q = s.quads();
        assert_eq!(q.len(), 2 * 3);
        assert!(q.windows(2).all(|w| w[0].depth <= w[1].depth));
        assert!(q.iter().all(|q| (0.0..=1.0).contains(&q.t)));
    }

    /// A flat table draws at mid height; a one-row table is a line, not quads; bad shapes are refused.
    #[test]
    fn flat_ribbon_and_bad_shapes() {
        let flat = Surface::new(&[5.0; 6], 3, View::default(), 300.0, 200.0).unwrap();
        assert!(flat.quads().iter().all(|q| q.t == 0.5));
        let ribbon = Surface::new(&[1.0, 2.0, 3.0], 3, View::default(), 300.0, 200.0).unwrap();
        assert!(ribbon.quads().is_empty());
        assert_eq!(ribbon.lines().first().map(Vec::len), Some(3));
        assert!(Surface::new(&[1.0, 2.0, 3.0], 2, View::default(), 300.0, 200.0).is_none());
        assert!(Surface::new(&[], 2, View::default(), 300.0, 200.0).is_none());
        assert!(Surface::new(&[f64::NAN, 1.0], 2, View::default(), 300.0, 200.0).is_none());
    }

    /// Dragging turns the yaw freely and holds the pitch in its range.
    #[test]
    fn drag_turns_and_clamps() {
        let v = View { yaw: 170.0, pitch: 80.0 }.dragged(40.0, 40.0);
        assert!((v.yaw - (-170.0)).abs() < 1e-9, "{v:?}");
        assert_eq!(v.pitch, 85.0);
        assert_eq!(View::default().dragged(0.0, -1000.0).pitch, 5.0);
    }

    /// The axis names sit outside the floor, beyond the middle of their edges, and the value
    /// name above the value edge, at any view.
    #[test]
    fn axis_titles_sit_outside() {
        for yaw in [-150.0, -40.0, 30.0, 120.0] {
            let s = Surface::new(&table(), 4, View { yaw, pitch: 30.0 }, 600.0, 400.0).unwrap();
            let t = s.axis_titles(40.0, 30.0, 16.0);
            let c = s.floor_at(1.0, 1.5);
            let d = |p: (f32, f32)| ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt();
            let (r, col) = s.near_corner();
            assert!(d(t.rows) > d(s.floor_at(1.0, col)) + 39.0, "yaw {yaw}: rows {t:?}");
            assert!(d(t.cols) > d(s.floor_at(r, 1.5)) + 29.0, "yaw {yaw}: cols {t:?}");
            assert!(t.value.1 < s.value_edge()[1].1, "yaw {yaw}: value {t:?}");
        }
    }

    /// Labels: every breakpoint while there is room, thinned (keeping both ends) when not; the
    /// value labels inside the range only; the cursor's foot is on the floor below its point.
    #[test]
    fn ticks_and_cursor() {
        let cells: Vec<f64> = (0..16 * 16).map(|i| i as f64).collect();
        let big = Surface::new(&cells, 16, View::default(), 900.0, 600.0).unwrap();
        assert_eq!(big.col_ticks(1.0).len(), 16);
        let thin = big.col_ticks(80.0);
        assert!(thin.len() < 16 && thin.first().map(|t| t.of) == Some(0.0) && thin.last().map(|t| t.of) == Some(15.0), "{thin:?}");
        assert_eq!(big.value_ticks(&[-10.0, 0.0, 100.0, 255.0, 300.0]).len(), 3);
        let floor = [big.row_ticks(1.0), big.col_ticks(1.0)].concat();
        let clear = big.value_ticks_clear(&[0.0, 100.0, 255.0], &floor, 20.0);
        assert!(clear.iter().all(|t| t.of != 0.0), "the floor's value label meets a breakpoint label: {clear:?}");
        let ((_, py), (_, fy)) = big.cursor(3.5, 7.25, 200.0);
        assert!(py < fy, "the point is above its foot");
    }
}
