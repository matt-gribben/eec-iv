//! Calibration tables and functions as tuning software shows them: 2-D maps with labelled axes and
//! engineering units, 1-D curves, and a live cursor showing where the strategy is reading.
//!
//! The definitions are for A9L ([`A9L_TABLES`], [`A9L_FUNCTIONS`]); every address, axis and scale
//! comes from `research/05-hardware-io/a9l-tables-and-idle.md` (FACT from the listing and ROM
//! bytes unless the research marks it otherwise).
//!
//! Live cursor: every 2-D lookup in A9L goes through UTabLookUp at [`A9L_LOOKUP_PC`] (0x36EA) with
//! the table address in R38, the column count in R34, and 8.8 column and row positions in
//! R31.R30 and R33.R32 (research §1.2). [`TableCursor::observe`] records the latest lookup of each
//! table; call it before every instruction (it is one compare when PC is elsewhere).
//! 1-D curves take their cursor from the input's RAM or A/D value ([`Input`]).

use crate::bus::Bus;
use crate::cpu::Cpu;

/// UTabLookUp entry with 8.8 indices in R30-R33 (A9L).
pub const A9L_LOOKUP_PC: u16 = 0x36EA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Spark,
    Fuel,
    Air,
    Sensor,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Spark => "Spark",
            Group::Fuel => "Fuel",
            Group::Air => "Air and idle",
            Group::Sensor => "Sensors",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Axis {
    pub name: &'static str,
    pub unit: &'static str,
    /// Breakpoint values in `unit`, one per row or column, index 0 first.
    pub labels: &'static [f64],
}

const RPM: Axis = Axis { name: "RPM", unit: "rpm", labels: &[500.0, 700.0, 900.0, 1100.0, 1300.0, 1500.0, 2000.0, 2500.0, 3000.0, 4000.0] };
const LOAD: Axis = Axis { name: "Load", unit: "", labels: &[0.05, 0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.75] };
const PERLOAD: Axis = Axis { name: "Perload", unit: "", labels: &[0.075, 0.15, 0.275, 0.40, 0.55, 0.70, 0.80, 0.90] };
const ECT_FUEL: Axis = Axis { name: "ECT", unit: "°F", labels: &[-30.0, 0.0, 30.0, 60.0, 90.0, 120.0, 150.0, 180.0, 210.0, 240.0] };
const ATMR1: Axis = Axis { name: "Time since start", unit: "s", labels: &[0.0, 3.0, 6.0, 10.0, 15.0, 25.0, 35.0, 45.0] };
const ECT_SPARK: Axis = Axis { name: "ECT", unit: "°F", labels: &[60.0, 75.0, 91.0, 106.0, 196.0, 210.0, 230.0] };
const ECT_ACCEL: Axis = Axis { name: "ECT", unit: "°F", labels: &[-50.0, 0.0, 50.0, 100.0, 150.0, 200.0, 250.0] };
const TAR: Axis = Axis { name: "Throttle rate (Tar)", unit: "", labels: &[34.0, 64.0, 94.0, 124.0, 154.0, 184.0, 214.0, 244.0] };

/// A 2-D table: `rows` × `cols` byte cells, row-major, row 0 at the lowest row breakpoint.
#[derive(Clone, Copy, Debug)]
pub struct TableDef {
    pub name: &'static str,
    pub addr: u16,
    pub group: Group,
    pub signed: bool,
    /// Engineering value = cell × `scale`.
    pub scale: f64,
    pub unit: &'static str,
    pub decimals: usize,
    pub rows: Axis,
    pub cols: Axis,
    /// When the strategy uses it.
    pub used_when: &'static str,
}

impl TableDef {
    pub fn nrows(&self) -> usize {
        self.rows.labels.len()
    }
    pub fn ncols(&self) -> usize {
        self.cols.labels.len()
    }
    /// Cell values in engineering units, row-major.
    pub fn read(&self, bus: &Bus) -> Vec<f64> {
        (0..self.nrows() * self.ncols())
            .map(|i| {
                let b = bus.peek8(self.addr.wrapping_add(i as u16));
                let v = if self.signed { b as i8 as f64 } else { b as f64 };
                v * self.scale
            })
            .collect()
    }
    /// Bilinear interpolation at a (fractional) row and column position, as UTabLookUp does.
    pub fn interpolate(&self, cells: &[f64], row: f64, col: f64) -> f64 {
        let (nr, nc) = (self.nrows(), self.ncols());
        let r0 = (row.floor() as usize).min(nr - 1);
        let c0 = (col.floor() as usize).min(nc - 1);
        let (r1, c1) = ((r0 + 1).min(nr - 1), (c0 + 1).min(nc - 1));
        let (fr, fc) = ((row - r0 as f64).clamp(0.0, 1.0), (col - c0 as f64).clamp(0.0, 1.0));
        let at = |r: usize, c: usize| cells[r * nc + c];
        let top = at(r0, c0) + (at(r0, c1) - at(r0, c0)) * fc;
        let bottom = at(r1, c0) + (at(r1, c1) - at(r1, c0)) * fc;
        top + (bottom - top) * fr
    }
}

pub const A9L_TABLES: &[TableDef] = &[
    TableDef { name: "Base part-throttle spark", addr: 0x9574, group: Group::Spark, signed: false, scale: 0.25, unit: "° BTDC", decimals: 1, rows: LOAD, cols: RPM,
        used_when: "Part throttle. Blended towards the load-management table by Lugtmr (0x145) / 32, which counts up whenever Load is above about 0.02 at 1600 RPM and over." },
    TableDef { name: "Load-management spark, sea level", addr: 0x95C4, group: Group::Spark, signed: false, scale: 0.25, unit: "° BTDC", decimals: 1, rows: LOAD, cols: RPM,
        used_when: "Part throttle, weight Lugtmr/32 (0x145): the table in use when cruising above 1600 RPM, 4 s after any light-load moment." },
    TableDef { name: "Load-management spark, altitude", addr: 0x9614, group: Group::Spark, signed: false, scale: 0.25, unit: "° BTDC", decimals: 1, rows: LOAD, cols: RPM,
        used_when: "As the sea-level table, weighted by barometric pressure (no weight at sea level)." },
    TableDef { name: "EGR spark adder", addr: 0x9664, group: Group::Spark, signed: false, scale: 0.25, unit: "°", decimals: 1, rows: LOAD, cols: RPM,
        used_when: "Part throttle, times the EGR activity Egract (0x16E) / 64." },
    TableDef { name: "Part-throttle spark vs ECT", addr: 0x9710, group: Group::Spark, signed: true, scale: 0.25, unit: "°", decimals: 1, rows: LOAD, cols: ECT_SPARK,
        used_when: "Part throttle, added to the base spark." },
    TableDef { name: "Open-loop fuel (λ)", addr: 0x9BF0, group: Group::Fuel, signed: false, scale: 1.0 / 128.0, unit: "λ", decimals: 3, rows: PERLOAD, cols: ECT_FUEL,
        used_when: "Open loop only. λ = cell/128 (A/F = 14.64 × λ), times the ACT and WOT multipliers, less the startup enrichment." },
    TableDef { name: "Startup enrichment (Δλ)", addr: 0x9C40, group: Group::Fuel, signed: false, scale: 1.0 / 128.0, unit: "Δλ", decimals: 3, rows: ATMR1, cols: ECT_FUEL,
        used_when: "Open loop; subtracted from the open-loop λ, fading out over 45 s from the start (Atmr1, 0xC8)." },
    TableDef { name: "Injector timing (end of injection)", addr: 0x9160, group: Group::Fuel, signed: false, scale: 4.0, unit: "crank °", decimals: 0, rows: LOAD, cols: RPM,
        used_when: "Running with sequential injection." },
    TableDef { name: "Accel enrichment", addr: 0x91CB, group: Group::Fuel, signed: false, scale: 1.0, unit: "", decimals: 0, rows: ECT_ACCEL, cols: TAR,
        used_when: "Throttle opening faster than Aetar (Tar 20). Relative units (the absolute scale is not traced)." },
    TableDef { name: "MAF backflow correction", addr: 0x9BA0, group: Group::Air, signed: false, scale: 1.0 / 128.0, unit: "×", decimals: 3, rows: LOAD, cols: RPM,
        used_when: "Always: multiplies the air charge measured each PIP." },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    Byte,
    Word,
}

/// What drives a 1-D curve, for its cursor: raw X in the function's own units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// Unsigned word in RAM.
    RamU16(u16),
    /// Signed byte in RAM.
    RamI8(u16),
    /// Unsigned byte in RAM.
    RamU8(u16),
    /// A/D channel counts / 4.
    AdQuarter(usize),
    /// Not known.
    None,
}

impl Input {
    pub fn read(self, cpu: &Cpu) -> Option<f64> {
        let b = &cpu.bus;
        Some(match self {
            Input::RamU16(a) => b.peek16(a) as f64,
            Input::RamI8(a) => b.peek8(a) as i8 as f64,
            Input::RamU8(a) => b.peek8(a) as f64,
            Input::AdQuarter(ch) => (*b.periph.ad_inputs.get(ch)? / 4) as f64,
            Input::None => return None,
        })
    }
}

/// A 1-D function: (X, Y) pairs with X descending from its maximum, ending at its minimum.
#[derive(Clone, Copy, Debug)]
pub struct FuncDef {
    pub name: &'static str,
    pub addr: u16,
    pub group: Group,
    pub width: Width,
    pub x_signed: bool,
    pub y_signed: bool,
    /// Engineering value = raw × scale.
    pub x_scale: f64,
    pub x_name: &'static str,
    pub x_unit: &'static str,
    pub y_scale: f64,
    pub y_unit: &'static str,
    pub y_decimals: usize,
    pub input: Input,
}

const RPMX4: u16 = 0xAE;
const ECT_RAM: u16 = 0xB0;
const ACT_RAM: u16 = 0xB1;
const VBAT_RAM: u16 = 0x211;
const VMAF_RAM: u16 = 0x24E;

pub const A9L_FUNCTIONS: &[FuncDef] = &[
    FuncDef { name: "WOT spark vs RPM", addr: 0x9504, group: Group::Spark, width: Width::Word, x_signed: false, y_signed: false, x_scale: 0.25, x_name: "RPM", x_unit: "rpm", y_scale: 0.25, y_unit: "° BTDC", y_decimals: 1, input: Input::RamU16(RPMX4) },
    FuncDef { name: "Closed-throttle spark vs RPM", addr: 0x94AC, group: Group::Spark, width: Width::Word, x_signed: true, y_signed: true, x_scale: 0.25, x_name: "RPM", x_unit: "rpm", y_scale: 0.25, y_unit: "° BTDC", y_decimals: 1, input: Input::RamU16(RPMX4) },
    FuncDef { name: "WOT fuel multiplier vs RPM", addr: 0x9B80, group: Group::Fuel, width: Width::Word, x_signed: false, y_signed: false, x_scale: 0.25, x_name: "RPM", x_unit: "rpm", y_scale: 1.0 / 128.0, y_unit: "× λ", y_decimals: 3, input: Input::RamU16(RPMX4) },
    FuncDef { name: "Open-loop fuel multiplier vs ACT", addr: 0x9B48, group: Group::Fuel, width: Width::Byte, x_signed: true, y_signed: false, x_scale: 2.0, x_name: "ACT", x_unit: "°F", y_scale: 1.0 / 64.0, y_unit: "× λ", y_decimals: 3, input: Input::RamI8(ACT_RAM) },
    FuncDef { name: "Cranking pulse width vs ECT", addr: 0x987A, group: Group::Fuel, width: Width::Word, x_signed: true, y_signed: false, x_scale: 2.0, x_name: "ECT", x_unit: "°F", y_scale: 1000.0 / 262_144.0, y_unit: "ms", y_decimals: 2, input: Input::RamI8(ECT_RAM) },
    FuncDef { name: "Decel fuel cut vs RPM", addr: 0x9DE8, group: Group::Fuel, width: Width::Word, x_signed: false, y_signed: false, x_scale: 0.25, x_name: "RPM", x_unit: "rpm", y_scale: 1.0 / 128.0, y_unit: "× fuel", y_decimals: 2, input: Input::RamU16(RPMX4) },
    FuncDef { name: "Injector offset vs battery", addr: 0x9B30, group: Group::Fuel, width: Width::Byte, x_signed: false, y_signed: false, x_scale: 1.0 / 16.0, x_name: "Battery", x_unit: "V", y_scale: 0.03125, y_unit: "ms", y_decimals: 3, input: Input::RamU8(VBAT_RAM) },
    FuncDef { name: "Peak load vs RPM", addr: 0x9C90, group: Group::Air, width: Width::Word, x_signed: false, y_signed: false, x_scale: 0.25, x_name: "RPM", x_unit: "rpm", y_scale: 1.0 / 32768.0, y_unit: "Load", y_decimals: 3, input: Input::RamU16(RPMX4) },
    FuncDef { name: "Idle-air valve flow (ISC transfer)", addr: 0x9256, group: Group::Air, width: Width::Word, x_signed: false, y_signed: false, x_scale: 1.0 / 4096.0, x_name: "Bypass air", x_unit: "lb/min", y_scale: 100.0 / 32768.0, y_unit: "% duty", y_decimals: 1, input: Input::None },
    FuncDef { name: "MAF transfer", addr: 0x8DE2, group: Group::Sensor, width: Width::Word, x_signed: false, y_signed: false, x_scale: 1.0 / 4096.0, x_name: "MAF signal", x_unit: "V", y_scale: 0.3168, y_unit: "kg/h", y_decimals: 1, input: Input::RamU16(VMAF_RAM) },
    FuncDef { name: "ECT / ACT thermistor", addr: 0x8DB0, group: Group::Sensor, width: Width::Byte, x_signed: false, y_signed: true, x_scale: 4.0, x_name: "ECT input", x_unit: "A/D counts", y_scale: 2.0, y_unit: "°F", y_decimals: 0, input: Input::AdQuarter(0x8) },
];

impl FuncDef {
    /// The curve's points in engineering units, X ascending.
    pub fn read(&self, bus: &Bus) -> Vec<(f64, f64)> {
        let (step, min) = match (self.width, self.x_signed) {
            (Width::Byte, false) => (2u16, 0i64),
            (Width::Byte, true) => (2, -128),
            (Width::Word, false) => (4, 0),
            (Width::Word, true) => (4, -32768),
        };
        let mut pts = Vec::new();
        for i in 0..64u16 {
            let a = self.addr.wrapping_add(i * step);
            let (x, y) = match self.width {
                Width::Byte => {
                    let (x, y) = (bus.peek8(a), bus.peek8(a.wrapping_add(1)));
                    (if self.x_signed { x as i8 as i64 } else { x as i64 }, if self.y_signed { y as i8 as f64 } else { y as f64 })
                }
                Width::Word => {
                    let (x, y) = (bus.peek16(a), bus.peek16(a.wrapping_add(2)));
                    (if self.x_signed { x as i16 as i64 } else { x as i64 }, if self.y_signed { y as i16 as f64 } else { y as f64 })
                }
            };
            pts.push((x as f64 * self.x_scale, y * self.y_scale));
            if x <= min {
                break;
            }
        }
        pts.reverse();
        pts
    }

    /// Y at `x` (engineering units), linear between points and flat beyond the ends.
    pub fn eval(points: &[(f64, f64)], x: f64) -> f64 {
        let Some(&(x0, y0)) = points.first() else { return 0.0 };
        if x <= x0 {
            return y0;
        }
        for w in points.windows(2) {
            let ((xa, ya), (xb, yb)) = (w[0], w[1]);
            if x <= xb {
                return if xb > xa { ya + (yb - ya) * (x - xa) / (xb - xa) } else { yb };
            }
        }
        points.last().map_or(0.0, |p| p.1)
    }

    /// The live input in engineering units.
    pub fn input_value(&self, cpu: &Cpu) -> Option<f64> {
        self.input.read(cpu).map(|raw| raw * self.x_scale)
    }
}

/// The latest lookup of one table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Fractional row and column positions (row 0 = the first breakpoint).
    pub row: f64,
    pub col: f64,
    /// Machine state of the lookup.
    pub state: u64,
}

/// The latest lookup of each table, recorded at the lookup routine.
#[derive(Clone, Debug, Default)]
pub struct TableCursor {
    hits: Vec<(u16, Hit)>,
}

impl TableCursor {
    /// Records the lookup about to run, if PC is at the lookup routine.
    #[inline]
    pub fn observe(&mut self, cpu: &Cpu) {
        if cpu.pc == A9L_LOOKUP_PC {
            self.record(cpu);
        }
    }

    #[cold]
    fn record(&mut self, cpu: &Cpu) {
        let b = &cpu.bus;
        let table = b.peek16(0x38);
        if table < 0x100 {
            return; // adaptive fuel points R38 at register pairs, not a calibration table
        }
        let pos = |frac: u16, int: u16| b.peek8(int) as f64 + b.peek8(frac) as f64 / 256.0;
        let hit = Hit { col: pos(0x30, 0x31), row: pos(0x32, 0x33), state: b.periph.states };
        match self.hits.iter_mut().find(|(a, _)| *a == table) {
            Some(slot) => slot.1 = hit,
            None => self.hits.push((table, hit)),
        }
    }

    pub fn get(&self, table: u16) -> Option<Hit> {
        self.hits.iter().find(|(a, _)| *a == table).map(|&(_, h)| h)
    }

    pub fn clear(&mut self) {
        self.hits.clear();
    }
}
