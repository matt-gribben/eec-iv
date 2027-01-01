//! 8065 (EEC-V) memory system: banked external memory, the 8065 special function registers
//! chosen by access width, and on-chip RAM in four banks. Used only when the loaded image is
//! 8065 code ([`crate::cpu::CpuKind::I8065`]); the 8061 path in `bus.rs` never comes here.
//!
//! Address space as the 8065 sees it (`docs/plans/eec-v.md` §3.2-§3.3):
//! - **0x0000-0x0023: SFRs**, in RAM bank 0 only (FACT: HWREF §6-5.2). What a reference reaches
//!   depends on its width (Table 6-5): see [`Bus::sfr65_read8`] and friends.
//! - **0x0024-0x03FF: register file**, four banks of 0x100 (bank n at n·0x100). The first word
//!   of banks 1-3 (0x100, 0x200, 0x300) is a read-only zero register (FACT: HWREF §6-5.3). The
//!   CPU maps 8-bit register numbers onto this space by Table 6-6 (`cpu65.rs`); a 16-bit address
//!   below 0x400 already is a physical address (bank = A9-A8).
//! - **0x0400-0x1FFF: external RAM and I/O, common to all banks** (INFERENCE, plan M3: HWREF Fig
//!   6-25 note; all four reference images run on that model).
//! - **0x2000-0xFFFF: external memory in bank 0-15.** Instruction fetch uses the program bank
//!   latch, an external "A" operand the data bank (low nibble of byte SFR 0x11) or a ROMBANK
//!   prefix, a stack reference the stack bank (high nibble of 0x11) (FACT: HWREF §6-5.13).
//!   With memory expansion disabled (0x0A bit 4 clear, the reset state) every access goes to
//!   bank 8 (INFERENCE, plan M2). There is no roll-over at 0xFFFF.
//!
//! Interrupts and the 8065's own timers, HSO CAM, HSI FIFO and A/D pipelines are not modelled
//! here yet (EEC-V build plan V2b-V2f). The SFRs that share function with the 8061 (LSO, BIDI,
//! immediate A/D, the 16-bit master timer, HSI sample/mask/holding, HSO command/time) are passed
//! to the 8061 [`crate::periph::Periph`], ticked through [`Ext65::tick`]. The 8065 watchdog is
//! modelled here ([`Ext65::tick`]), clocked by the 24-bit master I/O timer, because its period and its servicing rule differ
//! from the 8061's.
//!
//! The common space below 0x2000 holds device windows (build plan D8, [`WINDOWS`]): reads there
//! return the host's default and every access is counted ([`Stats65::windows`]). The expander's
//! inputs follow its outputs by the traced loopback rule ([`LsiModel::Loopback`], D7).

use crate::bus::Bus;
use crate::companion::Hlos;
use crate::image::BOOT_BANK;
use crate::periph::Periph;
use crate::periph::{HsiEvent, HsoEvent};
use crate::periph65::{hso_priority, Ad65, Cam65, Hsi65, HsoFire, Irq65, IrqReg, CAM_SLOTS, SOURCES};
use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::Arc;

/// Which bank-select group an external access uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// Instruction fetch: the program bank latch.
    Fetch,
    /// External "A" operand: ROMBANK latch if the instruction is prefixed, else the data bank.
    Data,
    /// Stack body: the stack bank.
    Stack,
}

/// How a word-direct reference with an odd register number (A0 = 1) reaches the register file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordDirectA0 {
    /// HWREF Table 6-6: A0 selects the odd bank of the pair chosen by PSW bit 9, so `ldw R30,R3b`
    /// in RAM bank 0 reads word 0x13A. FACT: production code needs it (CBR2 `9:4259`
    /// `stw R2c,R23` writes 0x0122), and the VILE module logged 100 for `0x100_v001` (its last
    /// sample; the two before it read 15162). `tests/eec_v_sfr100.rs` checks both modules' logs.
    #[default]
    SelectsOddBank,
    /// A0 is ignored and the even bank of the pair is used, so `ldw R30,R3b` reads word 0x3A.
    /// FACT: the real P3M module logged 15162 (0x3B3A) for `0x100_v001`, which is this
    /// behaviour (the community calls it the "step D" silicon erratum; plan conflict K12).
    /// An odd register below 0x24 in RAM bank pair 0/1 is instead a byte reference to that SFR,
    /// read back with 0xFF above it (INFERENCE from the `0x100_v002` P3M log; `cpu65.rs`
    /// `rd_reg`).
    IgnoredEvenBank,
}

impl WordDirectA0 {
    /// Register-direct word/dword starting address. An odd result denotes the
    /// odd-SFR byte exception, not an unaligned memory word.
    pub(crate) fn address(self, rb: u8, r: u8) -> u16 {
        let bank = match self {
            Self::SelectsOddBank => (rb & 2) | (r & 1),
            Self::IgnoredEvenBank if r & 1 != 0 && rb & 2 == 0 && r < 0x24 => return r as u16,
            Self::IgnoredEvenBank => rb & 2,
        };
        (bank as u16) << 8 | (r & 0xfe) as u16
    }
}

/// The external converter's channels behind the expander (Hx-AD): `ext:0`-`ext:31`.
pub const CONVERTER_CHANNELS: usize = 32;

/// What the 8065 reads from its low-speed serial inputs (I/O expander bytes A-D at 0x15, 0x17,
/// 0x19, 0x1D). The external expander chip is UNKNOWN (plan §3.4); the default is the rule the
/// ROMs' own checks trace (build plan D7). A host setting, logged ([`Ext65::set_lsi_model`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LsiModel {
    /// LSI A = (LSO A & 0x7F), with bit 7 set unless (LSO A & 0x84) = 0x84; LSI D = the low
    /// 7 bits of LSO D (Hx-D); LSI C:B = the external converter's value for the channel a
    /// converter command names (Hx-AD: LSO A = 0x40 | ch, or 0xE1 for channel 1; ATAFF-v4r §2),
    /// else 0. LSI A meets every LSI A check the family notes
    /// list in the eight traced families (H1-H3: 0xE4 → 0x64, 0xE5 → 0x65 in the low 7 bits,
    /// code|0x40 → code|0xC0, 0xE7 → 0x67, 0xE1 → 0xE1;
    /// `research/02-processors/8065/v2-groundwork/README.md` §f.1, CDAN4-67). The LSI D echo is
    /// GW's Hx-D (RZASA, ATAFF, PYAF2, N9XJ6 and N9XL1 exchanges) and NGIC9's expander check
    /// `8:D153`, which sends LSO A = 0x70 and LSO D = 0x10 and waits with no limit for LSI A and
    /// LSI D to read them back in their low 7 bits (EEC-V V3d). Strategy-neutral: a rule, not a
    /// table.
    #[default]
    Loopback,
    /// Fixed input levels, as if every input were held (`fixed:FF,FF,FF,FF` is all pulled high;
    /// with it the banked images stall in their expander loopback test, plan §3.4).
    Fixed([u8; 4]),
    /// Byte A reads back the last byte written to LSO A with bit 7 set; B-D read 0xFF. A test
    /// responder only (plan §3.4 "echo model"); it fails the tick loopback (H1: 0xE4 must read
    /// back 0x64).
    EchoA,
}

impl LsiModel {
    /// The bytes LSI A-D read with LSO A-D at `lso`, the external converter reporting
    /// `converter` (channels 0-31, [`Ext65::converter`]).
    pub fn inputs(&self, lso: [u8; 4], converter: &[u16; CONVERTER_CHANNELS]) -> [u8; 4] {
        match *self {
            LsiModel::Loopback => {
                let a = lso[0] & 0x7F | if lso[0] & 0x84 == 0x84 { 0 } else { 0x80 };
                // Hx-AD: a start command 0x40 | ch, or the re-read command 0xE1 of channel 1
                // (RUTH's MAF on the PIP path), puts the channel's value in C (high) : B (low).
                let ch = match lso[0] {
                    c if c & 0xE0 == 0x40 => Some((c & 0x1F) as usize),
                    0xE1 => Some(1),
                    _ => None,
                };
                let [lo, hi] = ch.map_or(0, |c| converter[c]).to_le_bytes();
                [a, lo, hi, lso[3] & 0x7F]
            }
            LsiModel::Fixed(v) => v,
            LsiModel::EchoA => [(lso[0] & 0x7F) | 0x80, 0xFF, 0xFF, 0xFF],
        }
    }

    /// The model's name as eec-run, eec-bench and the session take it: `loopback`, `echo` or
    /// `fixed:AA,BB,CC,DD` (hex bytes A-D).
    pub fn name(&self) -> String {
        match self {
            LsiModel::Loopback => "loopback".into(),
            LsiModel::EchoA => "echo".into(),
            LsiModel::Fixed(v) => format!("fixed:{:02X},{:02X},{:02X},{:02X}", v[0], v[1], v[2], v[3]),
        }
    }

    /// Parses [`LsiModel::name`]'s forms.
    pub fn parse(s: &str) -> Result<LsiModel, BadLsiModel> {
        match s {
            "loopback" => return Ok(LsiModel::Loopback),
            "echo" => return Ok(LsiModel::EchoA),
            _ => {}
        }
        let bad = || BadLsiModel(s.to_string());
        let bytes = s.strip_prefix("fixed:").ok_or_else(bad)?;
        let v: Vec<u8> = bytes.split(',').map(|b| u8::from_str_radix(b.trim(), 16)).collect::<Result<_, _>>().map_err(|_| bad())?;
        let v: [u8; 4] = v.try_into().map_err(|_| bad())?;
        Ok(LsiModel::Fixed(v))
    }
}

/// The devices a machine has behind its I/O expander besides the external converter (`[machine]
/// expander`). Each is a traced exchange, named by the command byte the strategy writes to LSO A;
/// the loopback rule ([`LsiModel::Loopback`]) answers LSI A and D, and these add the data. None
/// by default: a machine with no `expander` key reads as before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpanderSpec {
    /// Register files: the command codes (low 7 bits of LSO A) of a device that keeps a word per
    /// sub-address (LSO D). A write is LSO A = code | 0x80, the sub-address, the word in LSO C:B,
    /// then LSO A = code (the strobe); a read is LSO A = code | 0x80 and the sub-address, with no
    /// word written. LSI C:B carries the word kept at the sub-address either way.
    pub registers: Vec<u8>,
    /// The command (the whole LSO A byte) whose answer carries the switch inputs in LSI B.
    pub inputs: Option<u8>,
    /// The engine-off timer.
    pub soak_timer: Option<SoakTimerSpec>,
}

/// An engine-off timer behind the expander: a counter that runs while the module is unpowered and
/// answers one command with its count. The count comes back as 11 bits (bit 0 in LSI B bit 7,
/// bits 1 to 8 in LSI C, bits 9 and 10 in LSI D bits 0 and 1) beside a 7-bit rate in LSI B bits 0
/// to 6, the layout the strategy that reads it assembles (research `r9-inputs.md` section 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoakTimerSpec {
    /// The whole LSO A byte that asks for the count.
    pub command: u8,
    /// The rate the timer reports beside its count (0 to 127).
    pub rate: u8,
    /// Seconds of unpowered time per count.
    pub unit_s: u32,
}

/// The most the engine-off timer counts (11 bits).
pub const SOAK_TIMER_MAX: u16 = 0x07FF;

impl ExpanderSpec {
    pub fn is_empty(&self) -> bool {
        self.registers.is_empty() && self.inputs.is_none() && self.soak_timer.is_none()
    }

    /// Parses `[machine] expander` entries: `"registers 0x6F 0x6D"` (one or more 7-bit codes),
    /// `"inputs 0xE4"`, `"soak_timer 0xE5 rate 43 unit_s 60"`. Each kind at most once.
    pub fn parse(entries: &[&str]) -> Result<ExpanderSpec, String> {
        let byte = |w: &str| w.strip_prefix("0x").and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(|| format!("'{w}' is not a byte 0xNN"));
        let mut out = ExpanderSpec::default();
        for e in entries {
            let w: Vec<&str> = e.split_whitespace().collect();
            match w.as_slice() {
                ["registers", codes @ ..] if !codes.is_empty() && codes.len() <= 16 && out.registers.is_empty() => {
                    for c in codes {
                        let c = byte(c)?;
                        if c >= 0x80 || c & 0xE0 == 0x40 || out.registers.contains(&c) {
                            return Err(format!("registers: 0x{c:02X} is a 7-bit command code, not a converter command (0x40-0x5F), named once"));
                        }
                        out.registers.push(c);
                    }
                }
                ["inputs", c] if out.inputs.is_none() => out.inputs = Some(byte(c)?),
                ["soak_timer", c, "rate", r, "unit_s", u] if out.soak_timer.is_none() => {
                    let rate = r.parse::<u8>().ok().filter(|r| *r <= 0x7F).ok_or_else(|| format!("soak_timer: rate '{r}' is not 0 to 127"))?;
                    let unit_s = u.parse::<u32>().ok().filter(|u| (1..=86_400).contains(u)).ok_or_else(|| format!("soak_timer: unit_s '{u}' is not 1 to 86400"))?;
                    out.soak_timer = Some(SoakTimerSpec { command: byte(c)?, rate, unit_s });
                }
                _ => return Err(format!("'{e}' is not \"registers 0xNN ...\", \"inputs 0xNN\" or \"soak_timer 0xNN rate N unit_s N\", each once")),
            }
        }
        let commands: Vec<u8> = out.inputs.into_iter().chain(out.soak_timer.map(|s| s.command)).collect();
        if commands.len() == 2 && commands[0] == commands[1] || commands.iter().any(|c| c & 0xE0 == 0x40 || out.registers.contains(&(c & 0x7F))) {
            return Err("each command names one device (and none is a converter command 0x40-0x5F)".into());
        }
        Ok(out)
    }
}

/// The state of a machine's expander devices ([`ExpanderSpec`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExpanderDevices {
    pub spec: ExpanderSpec,
    /// The register files' words, by (code, sub-address); a word never written reads 0.
    registers: BTreeMap<(u8, u8), u16>,
    /// A word was written to LSO B or C since LSO A last took a command with bit 7 set.
    word_written: bool,
    /// The switch inputs LSI B carries for [`ExpanderSpec::inputs`], set by the host (the plant).
    pub inputs: u8,
    /// Seconds the module was unpowered before its last power-up; `None` before the first key
    /// cycle (the timer then reads 0).
    pub off_seconds: Option<f64>,
}

impl ExpanderDevices {
    pub fn new(spec: ExpanderSpec) -> ExpanderDevices {
        ExpanderDevices { spec, ..ExpanderDevices::default() }
    }

    /// The module lost power and came back: the register files are empty (INFERENCE: the device
    /// shares the module's supply; the strategy writes its settings again after every power-up).
    fn reset(&mut self) {
        self.registers.clear();
        self.word_written = false;
    }

    /// A write of `v` to LSO register `index` (A-D), the registers holding `lso` before it.
    fn write(&mut self, index: usize, v: u8, lso: [u8; 4]) {
        match index {
            0 if v & 0x80 != 0 => self.word_written = false,
            0 => {
                // The strobe: the same code with bit 7 dropped, after a word.
                if self.word_written && lso[0] == v | 0x80 && self.spec.registers.contains(&v) {
                    self.registers.insert((v, lso[3] & 0x7F), u16::from_le_bytes([lso[1], lso[2]]));
                }
                self.word_written = false;
            }
            1 | 2 => self.word_written = true,
            _ => {}
        }
    }

    /// The engine-off timer's count for the unpowered time before this power-up.
    pub fn soak_count(&self) -> u16 {
        match (self.spec.soak_timer, self.off_seconds) {
            (Some(t), Some(s)) => (s.max(0.0) / f64::from(t.unit_s)).min(f64::from(SOAK_TIMER_MAX)) as u16,
            _ => 0,
        }
    }

    /// What the devices put on LSI B-D for the command in `lso`, over the loopback's `base`.
    fn inputs(&self, lso: [u8; 4], base: [u8; 4]) -> [u8; 4] {
        let [a, mut b, mut c, mut d] = base;
        if self.spec.registers.contains(&(lso[0] & 0x7F)) {
            [b, c] = self.registers.get(&(lso[0] & 0x7F, lso[3] & 0x7F)).copied().unwrap_or(0).to_le_bytes();
        } else if self.spec.inputs == Some(lso[0]) {
            b = self.inputs;
        } else if let Some(t) = self.spec.soak_timer.filter(|t| t.command == lso[0]) {
            let n = self.soak_count();
            b = ((n & 1) as u8) << 7 | t.rate;
            c = (n >> 1) as u8;
            d = (n >> 9) as u8 & 3;
        }
        [a, b, c, d]
    }
}

/// An expander model name [`LsiModel::parse`] does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadLsiModel(pub String);

impl fmt::Display for BadLsiModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lsi model must be loopback, echo or fixed:AA,BB,CC,DD (hex), not {:?}", self.0)
    }
}

impl std::error::Error for BadLsiModel {}

/// Machine states between two refreshes of the expander's serial shift: an LSO write is seen on
/// LSI after the next refresh, not at once (HWREF expander section; build plan V2a).
pub const EXPANDER_REFRESH_STATES: u64 = 32;

/// What a device window below 0x2000 is (build plan D8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowKind {
    /// An external device: reads return the host default 0x00, writes are counted and dropped.
    /// 0x0C00-0x0C9F: every untimed poll there waits for bit 3 = 0 (H13, v2r-items.md item 3);
    /// 0x1F00 and 0x1FFF.
    Device,
    /// The CART/EBC companion at 0x0F00-0x0F3F, silent: reads 0x00, so its register 0x54 never
    /// reads 2 and the companion's interrupt stays masked (H4).
    Companion,
    /// DUCE and HLOS at 0x0F40-0x0F7F: the registers read back as written (the duty-cycle
    /// outputs read them), and the HLOS countdown follows its key and count writes (D15, V2g).
    DuceHlos,
}

/// The device window whose writes the engine plant can read back by channel ([`Ext65::dev_shadow`]).
pub const DEVICE_WINDOW: u16 = 0x0C00;
pub const DEVICE_WINDOW_LEN: usize = 0xA0;

/// The most periods a [`Capture`] may hold.
pub const MAX_CAPTURE_PERIODS: usize = 4;

/// A frequency input a device in the device window times (`[machine] captures`): at `base` the
/// stamp of the last edge, then `periods` registers holding the last periods between edges,
/// newest first, each in counts of a `count_hz` clock. A register is a word at an even address
/// and, when `bits` is 24, its bits 16-23 in a byte read of the odd address after it (FTE1's
/// output shaft speed at 0x0C2C: research/05-hardware-io/boards/eec-v/fte1-transmission-v4r.md
/// §3). The plant sets the input's frequency; the stamp and periods follow from machine time, so
/// they do not depend on how often the plant runs.
///
/// A device with a programmable divider (`divider 0xHHHH`: the word the module writes with the
/// number of input edges one captured period spans; RUTH's road-speed input, where the module
/// widens the measure as the car speeds up, 8:3E07-8:3EC2 with the register at 0x0C14:
/// research/05-hardware-io/ataff-definition/r5-engine-vehicle.md section 5) times every N-th
/// edge. A write to the divider restarts the measure: the stamp stands still and the periods
/// read 0 until every period register holds a full period on the new count (INFERENCE: RUTH
/// takes a nonzero pair of periods after a change as valid at once, 8:3DE7-8:3E05).
#[derive(Clone, Debug, PartialEq)]
pub struct Capture {
    pub spec: CaptureSpec,
    /// The input's frequency, Hz (0: no edges).
    pub freq_hz: f64,
    /// Input edges per captured period (1 without a divider register).
    divide: u32,
    /// The divider register as written: it reads back (RUTH takes its count from it, 8:3C7C).
    divider_word: u16,
    /// A divider write restarted the measure and no capture has been shown since: the first
    /// one shown fills every period register with a full period.
    fresh: bool,
    /// From machine time `anchor_states` on, edges fall at `phase` plus whole periods; before
    /// the first of them the registers hold `anchor_edge` (the last edge, as a count) and
    /// `anchor_periods` (newest first). Reads follow from these without changing anything.
    anchor_states: u64,
    phase: f64,
    anchor_edge: f64,
    anchor_periods: [f64; MAX_CAPTURE_PERIODS],
    /// A 24-bit register's bits 16-23 as the last word read of it found them, kept for the read
    /// of its odd byte that follows (one access in the device: the halves agree).
    latch: Option<(usize, u8)>,
}

/// A `[machine]` device entry (`device_select`, `captures`) that is not of its form, with why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadSpec {
    pub spec: String,
    pub reason: String,
}

impl fmt::Display for BadSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.spec, self.reason)
    }
}

impl std::error::Error for BadSpec {}

/// Where a [`Capture`]'s registers are and how it counts (`[machine] captures`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureSpec {
    pub base: u16,
    pub periods: u8,
    /// 16 or 24.
    pub bits: u8,
    pub count_hz: u32,
    /// The divider's word register (`divider 0xHHHH`), where the device has one.
    pub divider: Option<u16>,
}

impl CaptureSpec {
    /// `"0xHHHH periods N count_hz F [bits 16|24] [divider 0xHHHH]"`, each key once.
    pub fn parse(s: &str) -> Result<CaptureSpec, BadSpec> {
        CaptureSpec::parse_text(s).map_err(|reason| BadSpec { spec: s.to_string(), reason })
    }

    fn parse_text(s: &str) -> Result<CaptureSpec, String> {
        let bad = || "not \"0xHHHH periods N count_hz F [bits 16|24] [divider 0xHHHH]\"".to_string();
        let w: Vec<&str> = s.split_whitespace().collect();
        let base = w.first().and_then(|x| u16::from_str_radix(x.strip_prefix("0x").or_else(|| x.strip_prefix("0X"))?, 16).ok()).ok_or_else(bad)?;
        let (mut periods, mut count_hz, mut bits, mut divider) = (None, None, None, None);
        let mut i = 1;
        while i < w.len() {
            let v = w.get(i + 1).ok_or_else(bad)?;
            let twice = || format!("{} is given twice", w[i]);
            match w[i] {
                "periods" if periods.is_some() => return Err(twice()),
                "count_hz" if count_hz.is_some() => return Err(twice()),
                "bits" if bits.is_some() => return Err(twice()),
                "divider" if divider.is_some() => return Err(twice()),
                "periods" => periods = Some(v.parse::<u8>().ok().filter(|n| (1..=MAX_CAPTURE_PERIODS as u8).contains(n)).ok_or_else(|| format!("periods is 1-{MAX_CAPTURE_PERIODS}"))?),
                "count_hz" => count_hz = Some(v.parse::<u32>().ok().filter(|n| (1_000..=100_000_000).contains(n)).ok_or_else(|| "count_hz is 1000-100000000".to_string())?),
                "bits" => bits = Some(v.parse::<u8>().ok().filter(|n| *n == 16 || *n == 24).ok_or_else(|| "bits is 16 or 24".to_string())?),
                "divider" => divider = Some(v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")).and_then(|x| u16::from_str_radix(x, 16).ok()).ok_or_else(|| "divider is a register address 0xHHHH".to_string())?),
                _ => return Err(bad()),
            }
            i += 2;
        }
        let (Some(periods), Some(count_hz)) = (periods, count_hz) else { return Err(bad()) };
        let bits = bits.unwrap_or(24);
        let end = base as u32 + 2 * (periods as u32 + 1);
        if base % 2 == 1 || base < DEVICE_WINDOW || end > (DEVICE_WINDOW as u32 + DEVICE_WINDOW_LEN as u32) {
            return Err(format!("the registers are even words in 0x{DEVICE_WINDOW:04X}-0x{:04X}", DEVICE_WINDOW + DEVICE_WINDOW_LEN as u16 - 1));
        }
        if let Some(d) = divider {
            let window = DEVICE_WINDOW as u32..DEVICE_WINDOW as u32 + DEVICE_WINDOW_LEN as u32 - 1;
            if d % 2 == 1 || !window.contains(&(d as u32)) || (base as u32..end).contains(&(d as u32)) {
                return Err(format!("the divider is an even word in 0x{DEVICE_WINDOW:04X}-0x{:04X}, outside the capture's own registers", DEVICE_WINDOW + DEVICE_WINDOW_LEN as u16 - 1));
            }
        }
        Ok(CaptureSpec { base, periods, bits, count_hz, divider })
    }

    /// The addresses the registers take.
    pub fn span(&self) -> std::ops::Range<u16> {
        self.base..self.base + 2 * (self.periods as u16 + 1)
    }
}

impl Capture {
    /// A capture with no edges yet.
    pub fn new(spec: CaptureSpec) -> Capture {
        Capture { spec, freq_hz: 0.0, divide: 1, divider_word: 0, fresh: false, anchor_states: 0, phase: 0.0, anchor_edge: 0.0, anchor_periods: [0.0; MAX_CAPTURE_PERIODS], latch: None }
    }

    pub fn span(&self) -> std::ops::Range<u16> {
        self.spec.span()
    }

    fn counts_at(&self, states: u64, sps: u64) -> f64 {
        states as f64 * f64::from(self.spec.count_hz) / sps.max(1) as f64
    }

    /// The last edge at or before `states` and the periods then (newest first).
    fn edges_at(&self, states: u64, sps: u64) -> (f64, [f64; MAX_CAPTURE_PERIODS]) {
        let mut periods = self.anchor_periods;
        if self.freq_hz <= 0.0 || states <= self.anchor_states {
            return (self.anchor_edge, periods);
        }
        let period = f64::from(self.spec.count_hz) / self.freq_hz * f64::from(self.divide);
        let now = self.counts_at(states, sps);
        let k = ((now - self.phase) / period).floor();
        if k < 1.0 {
            return (self.anchor_edge, periods);
        }
        if self.fresh {
            // The first captures after a divider write: whole periods on the new count.
            let len = (self.spec.periods as usize).min(MAX_CAPTURE_PERIODS);
            periods[..len].fill(period);
            return (self.phase + k * period, periods);
        }
        // Periods between two new edges are whole periods; the first new edge's period runs from
        // the last edge before it (after a stop, the time stopped).
        let first = self.phase + period - self.anchor_edge;
        let len = (self.spec.periods as usize).min(MAX_CAPTURE_PERIODS);
        let n = (k as usize).min(len);
        for j in 0..n {
            let p = if k as usize - (n - 1 - j) == 1 { first } else { period };
            if len > 1 {
                periods.copy_within(0..len - 1, 1);
            }
            periods[0] = p;
        }
        (self.phase + k * period, periods)
    }

    /// Sets the input's frequency at machine time `states`: the edges so far keep the old one.
    /// From a stop the first new edge comes one new period later, so a stop and a start never
    /// make an edge by themselves.
    pub fn set_freq(&mut self, freq_hz: f64, states: u64, sps: u64) {
        let freq_hz = if freq_hz.is_finite() && freq_hz > 0.0 { freq_hz } else { 0.0 };
        if states < self.anchor_states {
            // A reset restarted machine time: the edges start again from it.
            self.anchor_states = states;
            self.phase = self.counts_at(states, sps);
            self.anchor_edge = self.phase;
        }
        let (edge, periods) = self.edges_at(states, sps);
        let restart = self.freq_hz <= 0.0 && freq_hz > 0.0;
        // A capture shown since the divider write ends the restart.
        self.fresh &= edge == self.anchor_edge;
        self.anchor_states = states;
        // Edges from here on: one new period after now from a stop, else after the last edge
        // (the old phase when none has come since).
        self.phase = if restart { self.counts_at(states, sps) } else { edge.max(self.phase) };
        self.anchor_edge = edge;
        self.anchor_periods = periods;
        self.freq_hz = freq_hz;
    }

    /// Input edges per captured period.
    pub fn divide(&self) -> u32 {
        self.divide
    }

    /// A write of the divider register at machine time `states`: every captured period spans
    /// `n` input edges from here on (at least 1). The measure restarts: the stamp stands still
    /// and the periods read 0 until every period register holds a full period on the new count.
    pub fn set_divide(&mut self, n: u32, states: u64, sps: u64) {
        let (edge, _) = self.edges_at(states, sps);
        self.divider_word = n as u16;
        self.divide = n.max(1);
        self.fresh = true;
        self.anchor_states = states;
        self.anchor_edge = edge;
        self.anchor_periods = [0.0; MAX_CAPTURE_PERIODS];
        // The first capture shown is the one that fills the last period register.
        let period = if self.freq_hz > 0.0 { f64::from(self.spec.count_hz) / self.freq_hz * f64::from(self.divide) } else { 0.0 };
        self.phase = self.counts_at(states, sps) + period * f64::from(self.spec.periods - 1);
    }

    /// The register value (stamp, or period `n`, 1 first) at `states`, to `bits`: the stamp
    /// wraps, a period too long for the register reads as its largest value.
    fn register(&self, index: usize, states: u64, sps: u64) -> u32 {
        let (edge, periods) = self.edges_at(states, sps);
        let mask: u64 = if self.spec.bits == 24 { 0xFF_FFFF } else { 0xFFFF };
        if index == 0 {
            (edge.max(0.0) as u64 & mask) as u32
        } else {
            let len = (self.spec.periods as usize).min(MAX_CAPTURE_PERIODS);
            (periods[..len].get(index - 1).copied().unwrap_or(0.0).max(0.0) as u64).min(mask) as u32
        }
    }

    /// A read of `addr` (a byte, or the word at an even `addr`) at `states`; `None` outside.
    /// The odd byte of a 24-bit register gives the bits 16-23 the last word read of it latched.
    pub fn read(&self, addr: u16, word: bool, states: u64, sps: u64) -> Option<u16> {
        if let Some(d) = self.spec.divider.filter(|d| (*d..*d + 2).contains(&addr)) {
            return Some(if word { self.divider_word } else { self.divider_word >> (8 * (addr - d)) & 0xFF });
        }
        if !self.span().contains(&addr) {
            return None;
        }
        let index = ((addr - self.spec.base) / 2) as usize;
        if !word && addr % 2 == 1 && self.spec.bits == 24 {
            if let Some((_, hi)) = self.latch.filter(|l| l.0 == index) {
                return Some(u16::from(hi));
            }
        }
        let r = self.register(index, states, sps);
        Some(match (word, addr % 2, self.spec.bits) {
            (true, _, _) => r as u16,
            (false, 0, _) => r as u16 & 0xFF,
            (false, _, 24) => (r >> 16) as u16 & 0xFF,
            (false, _, _) => (r >> 8) as u16 & 0xFF,
        })
    }

    /// A CPU word read of the even register at `addr`: its low 16 bits, latching bits 16-23 for
    /// the odd byte's read.
    pub fn read_word(&mut self, addr: u16, states: u64, sps: u64) -> Option<u16> {
        if self.spec.divider == Some(addr) {
            return Some(self.divider_word);
        }
        if !self.span().contains(&addr) || addr % 2 == 1 {
            return None;
        }
        let index = ((addr - self.spec.base) / 2) as usize;
        let r = self.register(index, states, sps);
        self.latch = (self.spec.bits == 24).then_some((index, (r >> 16) as u8));
        Some(r as u16)
    }

    /// A CPU byte read: as [`Capture::read`], and the odd byte uses up the latch.
    pub fn read_byte(&mut self, addr: u16, states: u64, sps: u64) -> Option<u8> {
        let v = self.read(addr, false, states, sps)? as u8;
        if addr % 2 == 1 && self.span().contains(&addr) {
            self.latch = None;
        }
        Some(v)
    }
}

/// The most codes a [`DeviceSelect`] may list (one per channel).
pub const MAX_SELECT_CODES: usize = 16;

/// A device data word whose channel a select register in the device window picks
/// (`[machine] device_select`): a write of the data word goes to the channel at the position of
/// the select register's value in `codes` (0 is the first). A strategy that writes the channel in
/// the word's odd byte needs none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceSelect {
    /// The even data word, in the device window.
    pub data: u16,
    /// The select register, in the device window.
    pub select: u16,
    pub codes: Vec<u8>,
    /// Select codes under which the word's odd byte names the channel (`odd 0xNN ...`): a write
    /// goes to channel `codes.len()` + the odd byte, after the listed codes' channels, so the two
    /// kinds never share a channel (FTE1's idle air under 0xDF with 2 in the odd byte:
    /// research/05-hardware-io/boards/eec-v/fte1-idle-air-v4r.md).
    pub odd_codes: Vec<u8>,
}

impl DeviceSelect {
    /// `"0xHHHH select 0xHHHH codes 0xNN 0xNN ..."`: the data word, its select register and the
    /// select code of each channel in order.
    pub fn parse(s: &str) -> Result<DeviceSelect, BadSpec> {
        DeviceSelect::parse_text(s).map_err(|reason| BadSpec { spec: s.to_string(), reason })
    }

    fn parse_text(s: &str) -> Result<DeviceSelect, String> {
        let bad = || "not \"0xHHHH select 0xHHHH codes 0xNN ... [odd 0xNN ...]\"".to_string();
        let num = |x: &str| u16::from_str_radix(x.strip_prefix("0x").or_else(|| x.strip_prefix("0X"))?, 16).ok();
        let w: Vec<&str> = s.split_whitespace().collect();
        let (Some(&d), Some(&"select"), Some(&sel), Some(&"codes")) = (w.first(), w.get(1), w.get(2), w.get(3)) else { return Err(bad()) };
        let (data, select) = (num(d).ok_or_else(bad)?, num(sel).ok_or_else(bad)?);
        let in_window = |a: u16| (DEVICE_WINDOW..DEVICE_WINDOW + DEVICE_WINDOW_LEN as u16).contains(&a);
        if !in_window(data) || data % 2 == 1 {
            return Err(format!("the data word is even, in 0x{DEVICE_WINDOW:04X}-0x{:04X}", DEVICE_WINDOW + DEVICE_WINDOW_LEN as u16 - 2));
        }
        if !in_window(select) || select & !1 == data {
            return Err("the select register is in the device window, apart from the data word".to_string());
        }
        let (mut codes, mut odd_codes) = (Vec::new(), Vec::new());
        let mut odd = false;
        for c in &w[4..] {
            if *c == "odd" {
                if odd {
                    return Err("odd is given twice".to_string());
                }
                odd = true;
                continue;
            }
            let c = num(c).filter(|&c| c <= 0xFF).ok_or_else(|| format!("a code is a byte 0xNN, not {c:?}"))? as u8;
            if codes.contains(&c) || odd_codes.contains(&c) {
                return Err(format!("code 0x{c:02X} is listed twice"));
            }
            if odd { odd_codes.push(c) } else { codes.push(c) }
        }
        if codes.is_empty() || codes.len() > MAX_SELECT_CODES || odd_codes.len() > MAX_SELECT_CODES || (odd && odd_codes.is_empty()) {
            return Err(format!("1 to {MAX_SELECT_CODES} codes, and after odd 1 to {MAX_SELECT_CODES}"));
        }
        Ok(DeviceSelect { data, select, codes, odd_codes })
    }
}

/// One device window ([`WINDOWS`], [`WindowMap`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub range: RangeInclusive<u16>,
    pub kind: WindowKind,
    /// What a read of a device or the companion returns (the host default 0x00); DUCE and HLOS
    /// read back their registers.
    pub fill: u8,
}

/// The default window map for every 8065 image (build plan D8); a ledger's `[machine] mmio`
/// replaces it ([`WindowMap`]). 0x1F1C stays RAM; `[0x0D01]` is plain RAM (H6).
pub const WINDOWS: [Window; 5] = [
    Window { range: 0x0C00..=0x0C9F, kind: WindowKind::Device, fill: 0 },
    Window { range: 0x0F00..=0x0F3F, kind: WindowKind::Companion, fill: 0 },
    Window { range: 0x0F40..=0x0F7F, kind: WindowKind::DuceHlos, fill: 0 },
    Window { range: 0x1F00..=0x1F00, kind: WindowKind::Device, fill: 0 },
    Window { range: 0x1FFF..=0x1FFF, kind: WindowKind::Device, fill: 0 },
];

/// Where the companion's and DUCE/HLOS's registers are: their addresses are fixed, so a map that
/// has either window has it here.
pub const COMPANION_WINDOW: RangeInclusive<u16> = 0x0F00..=0x0F3F;
pub const DUCE_HLOS_WINDOW: RangeInclusive<u16> = 0x0F40..=0x0F7F;

/// The register an 8065 reads the expander's input byte B from (LSI B). A `port_in` signal at
/// this address is a bit of the switch inputs the expander returns for the machine's inputs
/// command ([`ExpanderSpec::inputs`]).
pub const LSI_B: u16 = 0x0017;
/// Where a window may lie: external RAM below the banked space, above the register file.
pub const WINDOW_SPACE: RangeInclusive<u16> = 0x0400..=0x1FFF;
/// The most windows a map may hold.
pub const MAX_WINDOWS: usize = 32;

/// The window `addr` falls in on the default map, if any.
#[inline]
pub fn window_at(addr: u16) -> Option<WindowKind> {
    match addr {
        0x0C00..=0x0C9F | 0x1F00 | 0x1FFF => Some(WindowKind::Device),
        0x0F00..=0x0F3F => Some(WindowKind::Companion),
        0x0F40..=0x0F7F => Some(WindowKind::DuceHlos),
        _ => None,
    }
}

/// Why a window map is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MmioError {
    /// More than [`MAX_WINDOWS`] windows.
    TooMany(usize),
    /// A window outside [`WINDOW_SPACE`], or ending before it starts.
    OutOfSpace(RangeInclusive<u16>),
    /// Two windows share an address.
    Overlap(RangeInclusive<u16>, RangeInclusive<u16>),
    /// The companion or DUCE/HLOS window anywhere but at its registers, or twice.
    Fixed(WindowKind, RangeInclusive<u16>),
}

impl fmt::Display for MmioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = |r: &RangeInclusive<u16>| format!("0x{:04X}..0x{:04X}", r.start(), r.end());
        match self {
            MmioError::TooMany(n) => write!(f, "{n} windows; at most {MAX_WINDOWS}"),
            MmioError::OutOfSpace(w) => write!(f, "{} is outside 0x{:04X}..0x{:04X}", r(w), WINDOW_SPACE.start(), WINDOW_SPACE.end()),
            MmioError::Overlap(a, b) => write!(f, "{} overlaps {}", r(a), r(b)),
            MmioError::Fixed(k, w) => {
                let at = if *k == WindowKind::Companion { &COMPANION_WINDOW } else { &DUCE_HLOS_WINDOW };
                write!(f, "{} at {}: its registers are at {}, once", k.name(), r(w), r(at))
            }
        }
    }
}

impl WindowKind {
    /// The kind as `[machine] mmio` spells it.
    pub fn name(self) -> &'static str {
        match self {
            WindowKind::Device => "device",
            WindowKind::Companion => "companion",
            WindowKind::DuceHlos => "duce_hlos",
        }
    }

    pub fn parse(s: &str) -> Option<WindowKind> {
        [WindowKind::Device, WindowKind::Companion, WindowKind::DuceHlos].into_iter().find(|k| k.name() == s)
    }
}

/// A machine's device windows below 0x2000: the default ([`WINDOWS`]) or a ledger's `[machine]
/// mmio`, with a lookup by address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowMap {
    windows: Arc<[Window]>,
    /// One byte per address below 0x2000: 0 for none, else the window's index plus one.
    lut: Arc<[u8]>,
}

impl Default for WindowMap {
    fn default() -> WindowMap {
        WindowMap::new(WINDOWS.to_vec()).expect("the default map is valid")
    }
}

impl WindowMap {
    /// A map of `windows`, refused where they break [`MmioError`]'s rules.
    pub fn new(mut windows: Vec<Window>) -> Result<WindowMap, MmioError> {
        if windows.len() > MAX_WINDOWS {
            return Err(MmioError::TooMany(windows.len()));
        }
        windows.sort_by_key(|w| *w.range.start());
        for w in &windows {
            if w.range.start() > w.range.end() || !WINDOW_SPACE.contains(w.range.start()) || !WINDOW_SPACE.contains(w.range.end()) {
                return Err(MmioError::OutOfSpace(w.range.clone()));
            }
        }
        for pair in windows.windows(2) {
            if pair[0].range.end() >= pair[1].range.start() {
                return Err(MmioError::Overlap(pair[0].range.clone(), pair[1].range.clone()));
            }
        }
        for (kind, at) in [(WindowKind::Companion, &COMPANION_WINDOW), (WindowKind::DuceHlos, &DUCE_HLOS_WINDOW)] {
            let of: Vec<&Window> = windows.iter().filter(|w| w.kind == kind).collect();
            if let Some(w) = of.iter().find(|w| w.range != *at).or(of.get(1)) {
                return Err(MmioError::Fixed(kind, w.range.clone()));
            }
        }
        let mut lut = vec![0u8; 0x2000];
        for (i, w) in windows.iter().enumerate() {
            for a in w.range.clone() {
                lut[a as usize] = i as u8 + 1;
            }
        }
        Ok(WindowMap { windows: windows.into(), lut: lut.into() })
    }

    pub fn windows(&self) -> &[Window] {
        &self.windows
    }

    /// The window holding `addr`, if any.
    #[inline]
    pub fn at(&self, addr: u16) -> Option<&Window> {
        match self.lut.get(addr as usize).copied().unwrap_or(0) {
            0 => None,
            i => Some(&self.windows[i as usize - 1]),
        }
    }

    /// Whether the map has the DUCE and HLOS registers.
    pub fn has_duce_hlos(&self) -> bool {
        self.windows.iter().any(|w| w.kind == WindowKind::DuceHlos)
    }
}

/// The data-bank-1 range kept as RAM on an image whose bank 1 holds 0xFF there (D8's content
/// rule: 27 images, RZASA's init writes there; CDAN4, CDAN6 and CQAB1 hold code or data).
pub const BANK1_RAM: RangeInclusive<u16> = 0xF000..=0xF4FF;

/// What the host chose or found for an 8065 machine, in order (`Ext65::log`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostNote {
    /// The expander input model.
    Lsi(LsiModel),
    /// Bank 1 holds 0xFF through [`BANK1_RAM`], so data-bank-1 writes there are kept as RAM.
    Bank1Ram,
    /// The first data-bank-1 write into [`BANK1_RAM`] (bank-1 RAM in use).
    Bank1RamWritten { addr: u16 },
    /// A window map other than the default (`[machine] mmio`), with this many windows.
    Windows(usize),
}

/// Machine states per count of the master I/O timer (FACT: HWREF Fig 6-34).
pub const MASTER_TIMER_STATES: u64 = 32;

/// Machine states between overflows of master I/O timer bit 7 into bit 8: the timer counts once
/// every 32 states (FACT: HWREF Fig 6-34, "CAM circuits increment master I/O timer once every 32
/// machine states"), so bit 7 overflows every 256 counts.
pub const WATCHDOG_TICK_STATES: u64 = 32 * 256;

/// The watchdog is a divide-by-16 counter of those overflows; it resets the 8065 when it wraps
/// from F to 0 (FACT: HWREF §6-5.17). From a reference that clears it, that is 122,880 to 131,072
/// states depending on the timer phase (FACT: HWREF Table 6-8 "122,880 (min)", and
/// 368,640/Fxtal to 393,216/Fxtal seconds at 3 clocks per state).
pub const WATCHDOG_COUNT: u64 = 16;

/// Counters an 8065 run keeps (for `eec-run` and tests).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stats65 {
    /// Interrupt entries by priority (D4: the 8061's `CpuStats.interrupts` stays 8 wide).
    pub interrupts: [u64; SOURCES],
    /// ROMBANK-prefixed instructions executed, by bank nibble.
    pub rombank: [u64; 16],
    /// Program bank switches made by a ROMBANK-prefixed taken branch.
    pub bank_switches: u64,
    /// BANKn executed, by n.
    pub bankn: [u64; 4],
    /// ALT-modified instructions executed.
    pub alt: u64,
    /// RETEI executed.
    pub retei: u64,
    /// Word-direct references with an odd register number.
    pub odd_word_direct: u64,
    /// Instruction fetches from below 0x2000 (RAM or SFRs): the PC left the code.
    pub fetch_outside_rom: u64,
    /// First (bank, address) of an instruction fetched outside ROM or from an absent bank.
    pub first_bad_fetch: Option<(u8, u16)>,
    /// Reads from a bank the image does not hold (they return 0xFF).
    pub absent_bank_reads: u64,
    /// Writes into the ROM window, and the last (bank, address, value).
    pub rom_writes: u64,
    pub last_rom_write: Option<(u8, u16, u8)>,
    /// ROM writes by (bank, address), counted (X5: the ROM-write log).
    pub rom_write_log: BTreeMap<(u8, u16), u64>,
    /// Byte reads of the LSI registers (expander inputs).
    pub lsi_reads: u64,
    /// Device-window accesses by (address, write), counted ([`WINDOWS`]).
    pub windows: BTreeMap<(u16, bool), u64>,
}

impl Default for Stats65 {
    fn default() -> Stats65 {
        Stats65 {
            interrupts: [0; SOURCES],
            rombank: [0; 16],
            bank_switches: 0,
            bankn: [0; 4],
            alt: 0,
            retei: 0,
            odd_word_direct: 0,
            fetch_outside_rom: 0,
            first_bad_fetch: None,
            absent_bank_reads: 0,
            rom_writes: 0,
            last_rom_write: None,
            rom_write_log: BTreeMap::new(),
            lsi_reads: 0,
            windows: BTreeMap::new(),
        }
    }
}

/// The 8065 part of the machine: banks, bank-select state and the SFRs that the 8061
/// [`crate::periph::Periph`] does not have.
#[derive(Clone, Debug)]
pub struct Ext65 {
    /// Contents of each external bank that the image holds, except the boot bank (64 KB each;
    /// only 0x2000-0xFFFF is used). Shared, because the CPU never writes ROM.
    pub banks: [Option<Arc<Vec<u8>>>; 16],
    /// The image holds the boot bank (8). Its only copy is `Bus::mem[0x2000..]`, so edits made
    /// there (session calibration and code edits) are what the 8065 fetches and reads.
    pub boot_in_mem: bool,
    /// The bank driving instruction fetch (the output latch; PSW.MB follows it as `cpu65.rs`
    /// describes).
    pub fetch_bank: u8,
    /// SFR 0x11 (byte): data bank in the low nibble, stack bank in the high nibble.
    pub bank_select: u8,
    /// 0x0A bit 4: memory expansion enabled.
    pub expand: bool,
    /// ROMBANK latch for the data operand of the instruction being executed.
    pub rombank: Option<u8>,
    pub word_direct_a0: WordDirectA0,
    /// The expander's input model ([`Ext65::set_lsi_model`]).
    lsi: LsiModel,
    /// The device windows below 0x2000 ([`Ext65::set_windows`]).
    windows: WindowMap,
    /// The devices behind the expander (`[machine] expander`); none by default.
    pub expander: ExpanderDevices,
    /// Last bytes written to LSO expander registers A-D (0x15, 0x17, 0x19, 0x1D).
    pub lso_exp: [u8; 4],
    /// LSI A-D as the last expander refresh shifted them in ([`EXPANDER_REFRESH_STATES`]).
    pub lsi_in: [u8; 4],
    /// Input lines of LSI A-D the host drives itself, outside the input model ([`Ext65::drive_lsi`]):
    /// a mask per byte, and the levels of those bits.
    lsi_driven: [u8; 4],
    lsi_levels: [u8; 4],
    /// What the external converter behind the expander reports per channel (Hx-AD), as the
    /// word LSI C:B carries: set by the host (the engine plant's `ext:` inputs); 0 with none.
    pub converter: [u16; CONVERTER_CHANNELS],
    /// Wire faults on the converter's inputs ([`crate::faults`]): forced counts by channel and
    /// window, applied where the module reads the converter, so they hold whatever the plant
    /// writes to [`Ext65::converter`].
    pub ext_faults: crate::faults::Forces,
    /// The peripherals' states at the last tick, the clock of [`Ext65::ext_faults`]' windows.
    fault_states: u64,
    /// The device window 0x0C00-0x0C9F as the module last wrote it (reads still return the host
    /// default, H13), and each channel's last low byte: a word written at an even address there
    /// is (low byte, channel in the high byte), as RUTH's idle-air duty at 0x0C82 channel 2
    /// (ATAFF-v5r §2.4). Read by the engine plant's `dev:` pins.
    pub dev_shadow: [u8; DEVICE_WINDOW_LEN],
    /// Each device channel's last data byte, by (even data address, channel): the channel is the
    /// odd byte of the word, or, for a data word a [`DeviceSelect`] names, the position of the
    /// select register's code at the time of the write.
    pub dev_channels: std::collections::BTreeMap<(u16, u8), u8>,
    /// The device data words whose channel a select register picks (`[machine] device_select`).
    pub device_select: Vec<DeviceSelect>,
    /// The frequency inputs the device times (`[machine] captures`).
    pub captures: Vec<Capture>,
    /// Machine states since reset, for the expander refresh.
    pub expander_states: u64,
    /// Data-bank-1 RAM over [`BANK1_RAM`], where the image's bank 1 is 0xFF there (D8).
    pub bank1_ram: Option<Box<[u8]>>,
    /// What the host chose and found, in order ([`HostNote`]).
    pub log: Vec<HostNote>,
    /// The 40-source interrupt controller (not reset by reset).
    pub irq: Irq65,
    /// The HSO unit: holding buffer, 30 command slots, time register (V2e).
    pub cam: Cam65,
    /// The expander HSO pins HSOA-F (codes 0x0A-0x0F), bit n = HSO(0x0A + n).
    pub hso_exp: u8,
    /// Timed A/D conversions started by HSO code 0x10 (V2f runs them).
    pub timed_ad_starts: u64,
    /// The instruction being executed read the master timer's low word (a word read of 0x06):
    /// no interrupt is taken after it or after the next one (C6).
    pub timer_low_read: bool,
    /// The HSI unit (V2f): 15-deep FIFO, holding registers, edge mode.
    pub hsi: Hsi65,
    /// The A/D: immediate and timed (V2f).
    pub ad: Ad65,
    /// The external INT pin's level (a host input, pulled up); a rising edge raises priority 17.
    pub int_pin: bool,
    /// The DUCE's HLOS countdown (D15, V2g).
    pub hlos: Hlos,
    /// The SCP bus controller in the companion window, where the machine has one
    /// (`[machine.scp]`); without it the window is silent.
    pub scp: Option<Box<crate::scp::Controller>>,
    /// 0x1B bit 6: the last reset was a watchdog reset (FACT: HWREF Table 6-14). A read of 0x1B
    /// clears it (FACT: HWREF §6-5.17.3).
    pub watchdog_reset_flag: bool,
    /// The watchdog runs only after the first write to 0x05 since reset (FACT: HWREF §6-5.17.1,
    /// "Following an 8065 power-up, the timer's operation is disabled", and Fig 6-34 "1st write to
    /// 0005 after any 8065 reset enables watchdog timer operation").
    pub watchdog_running: bool,
    /// Bit-7 overflows counted since the last reference to 0x05.
    pub watchdog_count: u64,
    /// Machine states since reset: the master I/O timer counts one per 32 of them (24 bits,
    /// [`Ext65::master_timer`]), and the watchdog is clocked by its bit 7 overflowing.
    pub timer_states: u64,
    /// The alternate I/O timer (16 bits), one count per master-timer count; its overflow raises
    /// priority 23 (HWREF §6-5.9.4). Its HSI2 degree mode and its resets by HSI3 or HSO code
    /// 0x11 come with V2e/V2f (INFERENCE: the count rate is the master timer's).
    pub alt_timer: u16,
    pub stats: Stats65,
}

impl Ext65 {
    /// The 8065 state for an image holding `banks`. The boot bank's contents are not kept here:
    /// the caller places them in `Bus::mem` (`Bus::load_rom`).
    pub fn new(banks: &[(u8, Vec<u8>)]) -> Ext65 {
        let mut b: [Option<Arc<Vec<u8>>>; 16] = Default::default();
        let mut boot_in_mem = false;
        for (n, m) in banks {
            if *n == BOOT_BANK {
                boot_in_mem = true;
            } else {
                b[*n as usize & 0xF] = Some(Arc::new(m.clone()));
            }
        }
        // D8's content rule: bank 1 all 0xFF over the RAM range.
        let bank1_ram = banks
            .iter()
            .find(|(n, _)| *n == 1)
            .filter(|(_, m)| m.get(*BANK1_RAM.start() as usize..=*BANK1_RAM.end() as usize).is_some_and(|r| r.iter().all(|&v| v == 0xFF)))
            .map(|_| vec![0xFF; BANK1_RAM.len()].into_boxed_slice());
        let lsi = LsiModel::default();
        let mut log = vec![HostNote::Lsi(lsi)];
        if bank1_ram.is_some() {
            log.push(HostNote::Bank1Ram);
        }
        Ext65 {
            banks: b,
            boot_in_mem,
            fetch_bank: 8,
            bank_select: 0,
            expand: false,
            rombank: None,
            word_direct_a0: WordDirectA0::default(),
            lsi,
            windows: WindowMap::default(),
            expander: ExpanderDevices::default(),
            lso_exp: [0; 4],
            lsi_in: lsi.inputs([0; 4], &[0; CONVERTER_CHANNELS]),
            lsi_driven: [0; 4],
            lsi_levels: [0; 4],
            converter: [0; CONVERTER_CHANNELS],
            ext_faults: crate::faults::Forces::default(),
            fault_states: 0,
            dev_shadow: [0; DEVICE_WINDOW_LEN],
            dev_channels: std::collections::BTreeMap::new(),
            device_select: Vec::new(),
            captures: Vec::new(),
            expander_states: 0,
            bank1_ram,
            log,
            irq: Irq65::default(),
            cam: Cam65::default(),
            hso_exp: 0,
            timed_ad_starts: 0,
            timer_low_read: false,
            hsi: Hsi65::default(),
            ad: Ad65::default(),
            int_pin: true,
            hlos: Hlos::default(),
            scp: None,
            watchdog_reset_flag: false,
            watchdog_running: false,
            watchdog_count: 0,
            timer_states: 0,
            alt_timer: 0,
            stats: Stats65::default(),
        }
    }

    /// Reset state (FACT: HWREF §6-5.13.6): expansion off, bank select 0, fetch from bank 8.
    pub fn reset(&mut self) {
        self.fetch_bank = 8;
        self.bank_select = 0;
        self.expand = false;
        self.rombank = None;
        self.watchdog_running = false;
        self.watchdog_count = 0;
        self.timer_states = 0;
        self.alt_timer = 0;
        self.expander_states = 0;
        self.expander.reset();
        // The device's outputs drop with the module (a solenoid pattern goes all-off).
        self.dev_shadow = [0; DEVICE_WINDOW_LEN];
        self.dev_channels.clear();
        for c in &mut self.captures {
            let f = c.freq_hz;
            *c = Capture::new(c.spec);
            c.set_freq(f, 0, 1);
        }
        // Reset empties the CAM and the buffer, auto-load mode, pins low (HWREF Table 6-23); the
        // FIFO and holding registers empty, conversions stop (the edge mode is indeterminate:
        // kept).
        self.cam = Cam65::default();
        self.hlos.reset();
        // The bus controller shares the module's reset (INFERENCE: the strategy configures it
        // again after every reset).
        if let Some(c) = self.scp.as_deref_mut() {
            c.reset();
        }
        self.hsi.fifo.clear();
        self.hsi.hold = None;
        self.ad.immediate.busy = 0;
        self.ad.timed.busy = 0;
        self.hso_exp = 0;
    }

    /// Drives the INT pin (a host input: H5 holds it low on P3M). A rising edge raises priority
    /// 17, two states later on the chip (HWREF Table 6-19; not modelled to the state).
    pub fn set_int_pin(&mut self, level: bool) {
        if level && !self.int_pin {
            self.irq.raise(17);
        }
        self.int_pin = level;
    }

    /// LSI A-D now: the input model's bytes and, under the loopback rule, the machine's devices.
    /// The word converter channel `ch` gives the module now: a wire fault's level while one is
    /// active, else the plant's.
    pub fn converter_seen(&self, ch: usize) -> u16 {
        let Some(&v) = self.converter.get(ch) else { return 0 };
        self.ext_faults.get(ch as u8, self.fault_states).unwrap_or(v)
    }

    fn expander_inputs(&self) -> [u8; 4] {
        let base = if self.ext_faults.is_empty() {
            self.lsi.inputs(self.lso_exp, &self.converter)
        } else {
            let mut seen = self.converter;
            for (ch, v) in seen.iter_mut().enumerate() {
                if let Some(f) = self.ext_faults.get(ch as u8, self.fault_states) {
                    *v = f;
                }
            }
            self.lsi.inputs(self.lso_exp, &seen)
        };
        let mut v = if self.lsi == LsiModel::Loopback && !self.expander.spec.is_empty() { self.expander.inputs(self.lso_exp, base) } else { base };
        for (i, b) in v.iter_mut().enumerate() {
            *b = *b & !self.lsi_driven[i] | self.lsi_levels[i] & self.lsi_driven[i];
        }
        v
    }

    /// Drives input line `bit` of LSI byte `reg` (0 = A to 3 = D) at `level`, or (`None`) leaves
    /// it to the input model again: a line wired to something outside the expander, such as an
    /// output driver's monitor. The module sees it at the next refresh, as any input.
    pub fn drive_lsi(&mut self, reg: usize, bit: u8, level: Option<bool>) {
        let (Some(mask), Some(lv)) = (self.lsi_driven.get_mut(reg), self.lsi_levels.get_mut(reg)) else { return };
        let m = 1u8 << (bit & 7);
        match level {
            Some(on) => {
                *mask |= m;
                *lv = *lv & !m | if on { m } else { 0 };
            }
            None => {
                *mask &= !m;
                *lv &= !m;
            }
        }
    }

    /// A write to LSO register `index` (A-D): the devices see it, then the register takes it.
    fn write_lso(&mut self, index: usize, v: u8) {
        if !self.expander.spec.is_empty() {
            self.expander.write(index, v, self.lso_exp);
        }
        self.lso_exp[index] = v;
    }

    /// The expander's input model.
    pub fn lsi_model(&self) -> LsiModel {
        self.lsi
    }

    /// Chooses the expander's input model (a host setting), logged; the inputs follow at once.
    pub fn set_lsi_model(&mut self, m: LsiModel) {
        self.lsi = m;
        self.lsi_in = self.expander_inputs();
        self.log.push(HostNote::Lsi(m));
    }

    /// The device windows below 0x2000.
    pub fn windows(&self) -> &WindowMap {
        &self.windows
    }

    /// Replaces the device windows (a ledger's `[machine] mmio`), logged.
    pub fn set_windows(&mut self, map: WindowMap) {
        if map != self.windows {
            self.log.push(HostNote::Windows(map.windows().len()));
            self.windows = map;
        }
    }

    /// The 24-bit master I/O timer: one count per 32 machine states since reset (FACT: HWREF Fig
    /// 6-34).
    pub fn master_timer(&self) -> u32 {
        (self.timer_states / MASTER_TIMER_STATES) as u32 & 0xFF_FFFF
    }

    /// The 8065's clock for `states` machine states: the master and alternate timers, the
    /// watchdog they clock, the expander refresh, then the 8061 peripherals the 8065 still shares
    /// (build plan D5's staged handover). Called only from `Cpu` (after an instruction, and from
    /// `Cpu::tick_halted`), never for unpowered time, so an unpowered module's timer and watchdog
    /// stand still. Returns true when the watchdog times out.
    pub fn tick(&mut self, periph: &mut Periph, states: u32) -> bool {
        // `periph.states` is still the start of this span; it reaches the end in `tick_io`.
        let start = periph.states;
        self.fault_states = start;
        let before = self.expander_states / EXPANDER_REFRESH_STATES;
        self.expander_states += states as u64;
        if self.expander_states / EXPANDER_REFRESH_STATES != before {
            self.lsi_in = self.expander_inputs();
        }
        let timer_start = self.timer_states;
        let counts_before = timer_start / MASTER_TIMER_STATES;
        let expired = self.watchdog_tick(states as u64);
        let counts_after = self.timer_states / MASTER_TIMER_STATES;
        // Each master-timer count is one turn of the CAM's carousel: the alternate timer counts,
        // the holding buffer loads, then every slot matching its timer executes.
        for c in counts_before + 1..=counts_after {
            // The machine state at which the master timer reached count `c`: a command it matches
            // executes, and is logged, then (as the 8061's `hso_match` dates its own).
            let at = start + (c * MASTER_TIMER_STATES - timer_start);
            let (alt, wrapped) = self.alt_timer.overflowing_add(1);
            self.alt_timer = alt;
            if wrapped {
                self.irq.raise(23);
            }
            self.cam.load();
            if !self.cam.is_empty() {
                let mut fired = [HsoFire::default(); CAM_SLOTS];
                let n = self.cam.match_into(c as u16, self.alt_timer, &mut fired);
                for &f in &fired[..n] {
                    self.hso_execute(f, periph, at);
                }
            }
        }
        // The pins and generators outside the chip (D5's handover is complete: the 8061 timer,
        // FIFO, A/D and HSO file stay idle on an 8065).
        periph.tick_io(states);
        // The CPU's next reads of a faulted converter channel see the fault as of now.
        self.fault_states = periph.states;
        // A CART in the companion window ([dcl] page 0x0F00) runs on the machine's time; its
        // interrupt reaches the controller as the external INT line's (source 17, the companion's
        // priority-17 interrupt: eec-v.md §3.7, INFERENCE for the CART on this path).
        if let Some(c) = periph.cart.as_deref_mut() {
            let mut int = 0u8;
            c.advance(periph.states, periph.states_per_second, &mut int);
            if int != 0 {
                self.irq.raise(17);
            }
        }
        // The bus controller's INT line reaches the source its profile names.
        if let Some(c) = self.scp.as_deref_mut() {
            if c.advance(states as u64, periph.states_per_second) {
                self.irq.raise(c.profile().interrupt);
            }
        }
        self.hsi_drain(periph);
        self.hlos.tick(states as u64);
        // The A/D: each conversion reads its input at its end, through `ad_sample` (D3).
        if self.ad.immediate.run(states) {
            self.ad.immediate.result = periph.ad_sample(self.ad.immediate.channel);
            self.irq.raise(21);
        }
        if self.ad.timed.run(states) {
            self.ad.timed.result = periph.ad_sample(self.ad.timed.channel);
            self.irq.raise(22);
        }
        expired
    }

    /// Moves the HSI edges `Periph` queued into the FIFO, each tagged with the master timer at
    /// its machine state; HSI0 and HSI1 transitions raise priorities 18 and 20 whatever the mask
    /// (as on the 8061, SM 5-15); a capture reaching the holding registers raises 19, the FIFO
    /// reaching half full 16.
    fn hsi_drain(&mut self, periph: &mut Periph) {
        if periph.hsi_capture_queue.is_empty() {
            return;
        }
        let now = periph.states;
        let mask = periph.hsi_mask;
        let rising_only = self.hsi.edge_mode;
        for &(pins, changed, at) in &periph.hsi_capture_queue {
            let behind = now.saturating_sub(at);
            let time = (self.timer_states.saturating_sub(behind) / MASTER_TIMER_STATES) as u16;
            for (pin, p) in [(0u8, 18u8), (1, 20)] {
                if changed >> pin & 1 == 1 && (rising_only >> pin & 1 == 0 || pins >> pin & 1 == 1) {
                    self.irq.raise(p);
                }
            }
            let before = self.hsi.fifo.len();
            if self.hsi.edge(pins, changed, mask, time) && before < 8 && self.hsi.fifo.len() >= 8 {
                self.irq.raise(16);
            }
            if self.hsi.transfer() {
                self.irq.raise(19);
            }
        }
        periph.hsi_capture_queue.clear();
    }

    /// Executes a matched HSO command (HWREF Table 6-11; io-timing.md §3.2): codes 0x00-0x09 set
    /// or clear their pin (the shared records), 0x0A-0x0F the expander pins HSOA-F, 0x10 starts a
    /// timed A/D, 0x11 resets the alternate timer, 0x12-0x15 start or stop event counters 1-4,
    /// 0x16-0x1F do nothing but their interrupt. T (bit 7) raises the code's priority, on every
    /// code (C4's default: yes on 0x10-0x15 too). Each one goes in the shared HSO log.
    fn hso_execute(&mut self, f: HsoFire, periph: &mut Periph, at: u64) {
        let (code, set) = (f.cmd & 0x1F, f.cmd & 0x20 != 0);
        if periph.hso_log.len() < periph.hso_log_limit {
            periph.hso_log.push(HsoEvent { time: f.time, cmd: f.cmd, state: at });
        }
        periph.hso_fired += 1;
        match code {
            0x00..=0x09 => periph.set_hso_pin(code, set, at),
            0x0A..=0x0F => {
                let m = 1 << (code - 0x0A);
                self.hso_exp = if set { self.hso_exp | m } else { self.hso_exp & !m };
            }
            0x10 => {
                self.timed_ad_starts += 1;
                let ch = self.ad.timed_cmd;
                self.ad.timed.start(ch);
            }
            0x11 => self.alt_timer = 0,
            0x12..=0x15 => self.cam.counter_control((code - 0x12) as usize, set),
            _ => {}
        }
        if f.cmd & 0x80 != 0 {
            self.irq.raise(hso_priority(code));
        }
    }

    /// A byte reference to 0x05 (read or write) clears the watchdog; the first write since reset
    /// also starts it (FACT: HWREF §6-5.17: "software must reference the timer at least once every
    /// watchdog period ... Any address mode can be used in the reference; however, a byte
    /// reference must be used").
    pub fn watchdog_reference(&mut self, write: bool) {
        self.watchdog_count = 0;
        if write {
            self.watchdog_running = true;
        }
    }

    /// Advance the watchdog clock by `states`. Returns true when the watchdog times out.
    fn watchdog_tick(&mut self, states: u64) -> bool {
        let before = self.timer_states / WATCHDOG_TICK_STATES;
        self.timer_states += states;
        if !self.watchdog_running {
            return false;
        }
        self.watchdog_count += self.timer_states / WATCHDOG_TICK_STATES - before;
        self.watchdog_count >= WATCHDOG_COUNT
    }

    /// The bank an external access in `space` goes to.
    #[inline]
    pub fn bank_for(&self, space: Space) -> u8 {
        if !self.expand {
            return 8;
        }
        match space {
            Space::Fetch => self.fetch_bank,
            Space::Data => self.rombank.unwrap_or(self.bank_select & 0x0F),
            Space::Stack => self.bank_select >> 4,
        }
    }

    /// The image holds `bank`.
    #[inline]
    pub fn has_bank(&self, bank: u8) -> bool {
        (bank == BOOT_BANK && self.boot_in_mem) || self.banks[bank as usize & 0xF].is_some()
    }

    /// Data-bank-1 RAM at `addr`, where the content rule keeps it ([`BANK1_RAM`]).
    #[inline]
    fn bank1_ram_at(&self, bank: u8, addr: u16) -> Option<usize> {
        (bank == 1 && BANK1_RAM.contains(&addr) && self.bank1_ram.is_some()).then(|| (addr - BANK1_RAM.start()) as usize)
    }
}

/// Register pairs that are byte-only: a word read returns the even byte with 0xFF above it.
/// FACT: the P3M and VILE logs of `0x100_v002` read words 0x08, 0x0A, 0x0C, 0x1A and 0x1E as
/// 0xFF00, 0xFF68, 0xFF00, 0xFF00 and 0xFF00/0xFF1F: all five byte-only pairs the program reads
/// show 0xFF in the high byte. INFERENCE: the rule holds for these pairs; the other pairs return
/// both bytes.
const BYTE_ONLY_PAIRS: [u8; 5] = [0x08, 0x0A, 0x0C, 0x1A, 0x1E];

impl Bus {
    fn x65(&self) -> &Ext65 {
        self.x65.as_deref().expect("8065 access on an 8061 machine")
    }
    fn x65m(&mut self) -> &mut Ext65 {
        self.x65.as_deref_mut().expect("8065 access on an 8061 machine")
    }

    /// Byte `addr` (>= 0x2000) of external `bank`, without side effects; 0xFF where the image has
    /// no such bank. The boot bank is read from `mem`.
    #[inline]
    pub fn rom65(&self, bank: u8, addr: u16) -> u8 {
        let x = self.x65();
        if bank == BOOT_BANK && x.boot_in_mem {
            return self.mem[addr as usize];
        }
        match &x.banks[bank as usize & 0xF] {
            Some(m) => m[addr as usize],
            None => 0xFF,
        }
    }

    /// 8065 I/O status / memory expansion register (0x0A). FACT: HWREF Fig 6-33 / Table 6-21:
    /// b0 HSO CAM or holding buffer full, b1 HSI FIFO potential overflow (3 or fewer of 15 free),
    /// b2 HSI data available, b3 immediate A/D done, b4 memory expansion enable, b5 HSO time/count
    /// read register full, b6 timed A/D done, b7 HSO output holding buffer full.
    /// - b0 (every CAM slot full) and b7 (holding buffer full) from the 8065 CAM (V2e);
    /// - b1, b2 from the 15-deep FIFO and b3, b6 from the A/D (V2f);
    /// - b5 reads 1 (no HSO read register): the idle value every logged P3M/VILE sample shows
    ///   (FACT: `0x100_v002` logs, 0x0A = 0x68), and b6 reads 1 while no timed conversion runs.
    pub fn ios65(&self) -> u8 {
        let x = self.x65();
        let bit = |on: bool, m: u8| if on { m } else { 0 };
        // b0 every CAM slot full and b7 its holding buffer full (V2e); b1 3 or fewer FIFO
        // entries free, b2 HSI data available, b3 the immediate A/D idle or done, b6 no timed
        // conversion in progress (V2f; C24's idle 1); b5 keeps its logged idle 1.
        bit(x.cam.full(), 0x01)
            | bit(x.hsi.near_full(), 0x02)
            | bit(x.hsi.hold.is_some(), 0x04)
            | bit(x.ad.immediate.busy == 0, 0x08)
            | bit(x.expand, 0x10)
            | 0x20
            | bit(x.ad.timed.busy == 0, 0x40)
            | bit(x.cam.hold.is_some(), 0x80)
    }

    /// Byte read of an 8065 SFR (0x00-0x23) with its side effects: the value is
    /// [`Bus::sfr65_peek8`]'s.
    pub fn sfr65_read8(&mut self, a: u8) -> u8 {
        match a {
            0x05 => {
                self.x65m().watchdog_reference(false);
                self.periph.watchdog_kicks += 1;
                self.sfr65_peek8(a)
            }
            0x02 | 0x03 | 0x0B | 0x0C => self.periph.read_sfr(a),
            // H8: a lone 0x0D read pops the FIFO (the next capture moves up).
            0x0D => {
                let v = self.sfr65_peek8(a);
                let x = self.x65m();
                if x.hsi.hold.is_some() && x.hsi.pop() {
                    x.irq.raise(19);
                }
                v
            }
            0x1B => {
                let v = self.sfr65_peek8(a);
                self.x65m().watchdog_reset_flag = false;
                v
            }
            0x15 | 0x17 | 0x19 | 0x1D => {
                self.x65m().stats.lsi_reads += 1;
                self.sfr65_peek8(a)
            }
            _ => self.sfr65_peek8(a),
        }
    }

    /// What a byte read of an 8065 SFR returns, without its side effects (a debugger's view: a
    /// peek equals a CPU read).
    pub fn sfr65_peek8(&self, a: u8) -> u8 {
        match a {
            0x00 | 0x01 => 0,
            0x02 | 0x03 | 0x05 | 0x0B | 0x0C => match a {
                // The immediate A/D result high byte (V2f).
                0x05 => self.x65().ad.immediate.high(),
                a => self.periph.peek_sfr(a),
            },
            0x04 => self.x65().ad.immediate.low(),
            // The HSI holding registers (V2f).
            0x0D => self.x65().hsi.hold.map_or(0, |e: HsiEvent| e.pins),
            0x0E => self.x65().hsi.hold.map_or(0, |e| e.time as u8),
            // Byte 0x07: timed A/D result low; byte 0x0F: timed A/D result high (Table 6-5).
            0x07 => self.x65().ad.timed.low(),
            0x0F => self.x65().ad.timed.high(),
            0x1A => self.x65().hsi.edge_mode,
            0x0A => self.ios65(),
            // The interrupt registers; byte reads of the word pairs give the low byte (H9).
            0x08 | 0x09 | 0x10 | 0x12 | 0x14 | 0x16 => self.x65().irq.read(IrqReg::at(a).expect("listed")) as u8,
            0x11 => self.x65().bank_select,
            // Master I/O timer, high byte of its 24 bits; byte 0x06 its low byte.
            0x13 => (self.x65().master_timer() >> 16) as u8,
            0x06 => self.x65().master_timer() as u8,
            // HSO used slot count: b4-b0 the slots #0-#29 empty and not reserved, b5 the
            // selected slot's full flag, b7 the R latch (`Cam65::slot_status`), and b6 the
            // watchdog-reset flag, cleared by any read (FACT: HWREF Table 6-14, p.6-39, PDF 171;
            // 6-5.17.3, PDF 217; audit-2026-11-30-traces.md §1). After reset 0x1E, or 0x5E after
            // a watchdog reset (C2).
            0x1B => self.x65().cam.slot_status() | if self.x65().watchdog_reset_flag { 0x40 } else { 0 },
            0x15 | 0x17 | 0x19 | 0x1D => self.x65().lsi_in[lsi_index(a)],
            0x1E => self.x65().cam.last_used,
            0x1F => self.x65().cam.select,
            // HSO output state, pins 0-7 (FACT: HWREF Table 6-5; io-timing.md section 7.1). A
            // program reads it to see which outputs are high: CDAN4 re-runs an injector close too
            // far ahead for one timer turn only for the pins this byte shows open
            // (fte1-cold-start-v4r.md section 3).
            0x18 => self.periph.hso_pins as u8,
            _ => self.mem[a as usize],
        }
    }

    /// Word read of an 8065 SFR; A0 is ignored (FACT: HWREF 6-14).
    pub fn sfr65_read16(&mut self, a: u8) -> u16 {
        let a = a & !1;
        match a {
            0x00 => 0,
            a if BYTE_ONLY_PAIRS.contains(&a) => self.sfr65_read8(a) as u16 | 0xFF00,
            0x10 | 0x12 | 0x14 | 0x16 => self.x65().irq.read(IrqReg::at(a).expect("listed")),
            // Master I/O timer low and middle bytes; no interrupt after this read or the next
            // instruction (C6).
            0x06 => {
                self.x65m().timer_low_read = true;
                self.x65().master_timer() as u16
            }
            0x02 | 0x04 => self.sfr65_peek8(a) as u16 | (self.sfr65_peek8(a + 1) as u16) << 8,
            0x0E => self.x65().hsi.hold.map_or(0, |e| e.time),
            // The HSO output state, pins 0-15: the access width picks the register, so the high
            // byte is HSO8-15, not the LSI byte a byte read of 0x19 gives (FACT: HWREF Table
            // 6-5, PDF 147; CVAF1 0:4aa9-4ac9 tests word 0x18 bit 9 for HSO channel 9;
            // audit-2026-11-30-traces.md §5).
            0x18 => self.periph.hso_pins,
            // The HSO time/count register: loaded only by a manual-load slot read, which the CAM
            // does not model yet, so it reads as reset left it (FACT: HWREF 6-5.9.1.6, p.6-40,
            // PDF 172; Table 6-23 clears it).
            0x1C => 0,
            _ => self.mem[a as usize] as u16 | (self.mem[a as usize + 1] as u16) << 8,
        }
    }

    /// Byte write of an 8065 SFR.
    pub fn sfr65_write8(&mut self, a: u8, v: u8) {
        match a {
            // Read-only.
            0x00 | 0x01 | 0x06 | 0x0B | 0x13 => {}
            // Only bit 7, the R latch, is writable (FACT: HWREF Fig 6-14, PDF 171).
            0x1B => self.x65m().cam.reserve = v & 0x80 != 0,
            0x05 => {
                self.x65m().watchdog_reference(true);
                self.periph.write_sfr(a, v);
            }
            0x02 | 0x03 | 0x0C => self.periph.write_sfr(a, v),
            // The immediate A/D command (V2f).
            0x04 => self.x65m().ad.immediate.start(v),
            0x1A => self.x65m().hsi.edge_mode = v,
            // HSO command and time go to the 8065's CAM (V2e), not the 8061 file.
            0x0D => self.x65m().cam.write_command(v),
            0x0E | 0x0F => self.x65m().cam.write_time_byte(a == 0x0F, v),
            0x1E => self.x65m().cam.last_used = v & 0x1F,
            0x1F => self.x65m().cam.write_select(v),
            0x07 => self.x65m().ad.timed_cmd = v,
            0x08 | 0x09 => self.x65m().irq.write(IrqReg::at(a).expect("listed"), v as u16),
            // A byte write to a word SFR is sign-extended into the word (FACT: HWREF 6-14 "A load
            // byte to a word-length SFR results in a sign-extended word value"; INFERENCE: any
            // byte write, not only LDB).
            0x10 | 0x12 | 0x14 | 0x16 => self.x65m().irq.write(IrqReg::at(a).expect("listed"), v as i8 as i16 as u16),
            // Only bit 4 (memory expansion enable) is writable (FACT: HWREF 6-5.13.1.1).
            0x0A => self.x65m().expand = v & 0x10 != 0,
            0x11 => self.x65m().bank_select = v,
            0x15 | 0x17 | 0x19 | 0x1D => self.x65m().write_lso(lsi_index(a), v),
            // 0x18 (HSO output state) and 0x1C (time/count) are word read-only registers: writes
            // are not stored (FACT: HWREF Table 6-5, PDF 147).
            0x18 | 0x1C => {}
            _ => self.mem[a as usize] = v,
        }
    }

    /// Word write of an 8065 SFR; A0 is ignored.
    pub fn sfr65_write16(&mut self, a: u8, v: u16) {
        let a = a & !1;
        match a {
            // 0x18 and 0x1C are word read-only (FACT: HWREF Table 6-5, PDF 147); the LSO bytes C
            // and D sit on the byte rows 0x19/0x1D only (INFERENCE: a word write reaches neither).
            0x00 | 0x06 | 0x18 | 0x1C => {}
            // A word write to 0x04 is the A/D command alone: the watchdog at 0x05 takes byte
            // references only (FACT: HWREF §6-5.17). INFERENCE: the high byte goes nowhere.
            0x04 => self.sfr65_write8(0x04, v as u8),
            // A word write to 0x0C writes the HSI transition mask alone. INFERENCE from the
            // `0x100_v002` logs: VILE's word write to 0x0C (indirect test) leaves I/O status at
            // 0x68, while P3M's byte write to 0x0D in the same test raises bits 0 and 7 (0xE9),
            // so the word write did not reach 0x0D.
            0x0C => self.sfr65_write8(0x0C, v as u8),
            0x10 | 0x12 | 0x14 | 0x16 => self.x65m().irq.write(IrqReg::at(a).expect("listed"), v),
            0x0E => self.x65m().cam.time = v,
            0x02 | 0x08 | 0x0A | 0x1A | 0x1E => {
                self.sfr65_write8(a, v as u8);
                self.sfr65_write8(a + 1, (v >> 8) as u8);
            }
            _ => {
                self.mem[a as usize] = v as u8;
                self.mem[a as usize + 1] = (v >> 8) as u8;
            }
        }
    }

    /// Byte read at a 16-bit address on an 8065 machine.
    #[inline]
    pub fn read65(&mut self, addr: u16, space: Space) -> u8 {
        let v = self.read65_untapped(addr, space);
        if self.tap_reads && space != Space::Fetch {
            let bank = (addr >= 0x2000).then(|| self.x65().bank_for(space));
            self.tap_read(bank, addr, v);
        }
        v
    }

    #[inline(always)]
    fn read65_untapped(&mut self, addr: u16, space: Space) -> u8 {
        match addr {
            0x0000..=0x0023 => self.sfr65_read8(addr as u8),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => 0,
            // The register file never holds a window (WINDOW_SPACE starts at 0x0400).
            0x0024..=0x03FF => self.mem[addr as usize],
            0x0400..=0x1FFF => match self.x65().windows.at(addr).map(|w| (w.kind, w.fill)) {
                Some(w) => {
                    *self.x65m().stats.windows.entry((addr, false)).or_default() += 1;
                    // A CART on the companion's page answers for its registers.
                    if w.0 == WindowKind::Companion {
                        if let Some(v) = self.periph.cart.as_deref_mut().and_then(|c| c.cpu_read(addr)) {
                            return v;
                        }
                        // So does a bus controller, for its ports.
                        if let Some(v) = self.x65m().scp.as_deref_mut().and_then(|c| c.cpu_read(addr - COMPANION_WINDOW.start())) {
                            return v;
                        }
                    }
                    let sps = self.periph.states_per_second;
                    let x = self.x65m();
                    let now = x.expander_states;
                    if let Some(v) = x.captures.iter_mut().find_map(|c| c.read_byte(addr, now, sps)) {
                        return v;
                    }
                    self.window_peek(addr, w)
                }
                None => self.mem[addr as usize],
            },
            _ => {
                let x = self.x65m();
                let b = x.bank_for(space);
                if !x.has_bank(b) {
                    x.stats.absent_bank_reads += 1;
                }
                if space != Space::Fetch {
                    if let Some(i) = x.bank1_ram_at(b, addr) {
                        return x.bank1_ram.as_ref().expect("checked")[i];
                    }
                }
                self.rom65(b, addr)
            }
        }
    }

    /// Sets the frequency of the capture whose registers start at `base` (a plant's speed
    /// sensor), at this machine time; false when the machine has none there.
    pub fn set_capture_freq(&mut self, base: u16, hz: f64) -> bool {
        let sps = self.periph.states_per_second;
        let Some(x) = self.x65.as_deref_mut() else { return false };
        let now = x.expander_states;
        match x.captures.iter_mut().find(|c| c.spec.base == base) {
            Some(c) => {
                c.set_freq(hz, now, sps);
                true
            }
            None => false,
        }
    }

    /// A capture register's value at this machine time ([`Capture::read`]); `None` outside one.
    fn capture_read(&self, addr: u16, word: bool) -> Option<u16> {
        let x = self.x65.as_deref()?;
        let sps = self.periph.states_per_second;
        x.captures.iter().find_map(|c| c.read(addr, word, x.expander_states, sps))
    }

    /// What a read in a device window returns ([`WindowKind`]): an input port the host set at
    /// that address (`Bus::input_ports`, V4g: a plant's input bit, such as a fuel pump monitor),
    /// else the window's fill for a device or the silent companion (the host default 0x00); the
    /// registers for DUCE and HLOS.
    #[inline]
    fn window_peek(&self, addr: u16, (kind, fill): (WindowKind, u8)) -> u8 {
        match kind {
            WindowKind::DuceHlos => self.mem[addr as usize],
            WindowKind::Device | WindowKind::Companion => self.input_ports.iter().find(|p| p.0 == addr).map_or(fill, |p| p.1),
        }
    }

    /// Word read at a 16-bit address on an 8065 machine. On chip, A0 is ignored (word locations,
    /// HWREF 6-5.3.5); off chip, the second byte toggles A0 as on the 8061 (`Bus::read16`).
    pub fn read65w(&mut self, addr: u16, space: Space) -> u16 {
        if addr < 0x24 {
            return self.sfr65_read16(addr as u8);
        }
        // A capture register answers a word read with its low 16 bits as one access.
        if addr & 1 == 0 && self.x65().windows.at(addr).is_some() {
            let sps = self.periph.states_per_second;
            let x = self.x65m();
            let now = x.expander_states;
            if let Some(v) = x.captures.iter_mut().find_map(|c| c.read_word(addr, now, sps)) {
                // Counted as the two byte reads it stands for.
                *x.stats.windows.entry((addr, false)).or_default() += 1;
                *x.stats.windows.entry((addr | 1, false)).or_default() += 1;
                return v;
            }
        }
        let (a0, a1) = if addr < 0x400 { (addr & !1, addr | 1) } else { (addr, addr ^ 1) };
        self.read65(a0, space) as u16 | (self.read65(a1, space) as u16) << 8
    }

    /// Byte write at a 16-bit address on an 8065 machine. ROM is write-protected (writes are
    /// counted by bank and address); data-bank-1 RAM keeps its writes where the content rule
    /// holds ([`BANK1_RAM`]); a device window counts its writes and drops them (DUCE and HLOS
    /// keep theirs until V2g).
    pub fn write65(&mut self, addr: u16, v: u8, space: Space) {
        if self.tap_writes {
            let bank = (addr >= 0x2000).then(|| self.x65().bank_for(space));
            self.tap_write(bank, addr, v);
        }
        match addr {
            0x0000..=0x0023 => self.sfr65_write8(addr as u8, v),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => {}
            0x0400..=0x1FFF => {
                let Some(kind) = self.x65().windows.at(addr).map(|w| w.kind) else {
                    self.mem[addr as usize] = v;
                    return;
                };
                *self.x65m().stats.windows.entry((addr, true)).or_default() += 1;
                if kind == WindowKind::Companion {
                    if self.periph.cart.as_deref_mut().is_some_and(|c| c.cpu_write(addr, v)) {
                        return;
                    }
                    let sps = self.periph.states_per_second;
                    if self.x65m().scp.as_deref_mut().is_some_and(|c| c.cpu_write(addr - COMPANION_WINDOW.start(), v, sps)) {
                        return;
                    }
                }
                if (DEVICE_WINDOW..DEVICE_WINDOW + DEVICE_WINDOW_LEN as u16).contains(&addr) {
                    let sps = self.periph.states_per_second;
                    let x = self.x65m();
                    let i = (addr - DEVICE_WINDOW) as usize;
                    x.dev_shadow[i] = v;
                    let data = addr & !1;
                    // A capture's divider register: the measure restarts on the new count.
                    let now = x.expander_states;
                    let word = u32::from(x.dev_shadow[(data - DEVICE_WINDOW) as usize]) | u32::from(x.dev_shadow[(data - DEVICE_WINDOW) as usize + 1]) << 8;
                    for c in x.captures.iter_mut().filter(|c| c.spec.divider == Some(data)) {
                        c.set_divide(word, now, sps);
                    }
                    match x.device_select.iter().find(|d| d.data == data) {
                        // A select register picks the channel: the data byte goes to the channel
                        // whose code the register holds now; none while it holds no code.
                        Some(d) if addr == data => {
                            let sel = x.dev_shadow[(d.select - DEVICE_WINDOW) as usize];
                            if let Some(ch) = d.codes.iter().position(|&c| c == sel) {
                                x.dev_channels.insert((data, ch as u8), x.dev_shadow[(data - DEVICE_WINDOW) as usize]);
                            }
                        }
                        // The data word's odd byte: under an `odd` code it names the channel (after
                        // the listed codes'); otherwise it is no channel byte of its own.
                        Some(d) => {
                            let sel = x.dev_shadow[(d.select - DEVICE_WINDOW) as usize];
                            if d.odd_codes.contains(&sel) {
                                if let Ok(ch) = u8::try_from(d.codes.len() + usize::from(v)) {
                                    x.dev_channels.insert((data, ch), x.dev_shadow[i - 1]);
                                }
                            }
                        }
                        None if addr & 1 == 1 => {
                            x.dev_channels.insert((data, v), x.dev_shadow[i - 1]);
                        }
                        None => {}
                    }
                }
                if kind == WindowKind::DuceHlos {
                    self.x65m().hlos.write(addr, v);
                    self.mem[addr as usize] = v;
                }
            }
            0x0024..=0x03FF => self.mem[addr as usize] = v,
            _ => {
                let x = self.x65m();
                let b = x.bank_for(space);
                if space != Space::Fetch {
                    if let Some(i) = x.bank1_ram_at(b, addr) {
                        let ram = x.bank1_ram.as_mut().expect("checked");
                        if !x.log.iter().any(|n| matches!(n, HostNote::Bank1RamWritten { .. })) {
                            x.log.push(HostNote::Bank1RamWritten { addr });
                        }
                        ram[i] = v;
                        return;
                    }
                }
                x.stats.rom_writes += 1;
                x.stats.last_rom_write = Some((b, addr, v));
                *x.stats.rom_write_log.entry((b, addr)).or_default() += 1;
            }
        }
    }

    pub fn write65w(&mut self, addr: u16, v: u16, space: Space) {
        if addr < 0x24 {
            return self.sfr65_write16(addr as u8, v);
        }
        let (a0, a1) = if addr < 0x400 { (addr & !1, addr | 1) } else { (addr, addr ^ 1) };
        self.write65(a0, v as u8, space);
        self.write65(a1, (v >> 8) as u8, space);
    }

    /// Byte at `addr` without side effects, as an 8065 data read from `bank` would see it
    /// (below 0x2000 the common space): a peek equals a CPU read.
    pub fn peek65(&self, bank: u8, addr: u16) -> u8 {
        match addr {
            0x0000..=0x0023 => self.sfr65_peek8(addr as u8),
            0x0100 | 0x0101 | 0x0200 | 0x0201 | 0x0300 | 0x0301 => 0,
            0x0024..=0x03FF => self.mem[addr as usize],
            0x0400..=0x1FFF => match self.x65().windows.at(addr) {
                Some(w) => {
                    if w.kind == WindowKind::Companion {
                        if let Some(v) = self.periph.cart.as_deref().and_then(|c| c.peek(addr)) {
                            return v;
                        }
                        if let Some(v) = self.x65().scp.as_deref().and_then(|c| c.peek(addr - COMPANION_WINDOW.start())) {
                            return v;
                        }
                    }
                    self.capture_read(addr, false).map_or_else(|| self.window_peek(addr, (w.kind, w.fill)), |v| v as u8)
                }
                None => self.mem[addr as usize],
            },
            _ => match self.x65().bank1_ram_at(bank, addr) {
                Some(i) => self.x65().bank1_ram.as_ref().expect("checked")[i],
                None => self.rom65(bank, addr),
            },
        }
    }
}

fn lsi_index(a: u8) -> usize {
    match a {
        0x15 => 0,
        0x17 => 1,
        0x19 => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod expander_tests {
    use super::*;

    /// A line the host drives (a driver's monitor) overrides the input model's bit at the next
    /// refresh, under the loopback rule and the others, and is handed back with `None`.
    #[test]
    fn a_driven_input_line_overrides_the_model() {
        let mut x = Ext65::new(&[]);
        x.lso_exp = [0xE0, 0, 0, 0];
        assert_eq!(x.expander_inputs()[0], 0xE0);
        x.drive_lsi(0, 4, Some(true));
        x.drive_lsi(0, 6, Some(false));
        x.drive_lsi(3, 0, Some(true));
        assert_eq!(x.expander_inputs(), [0xB0, 0, 0, 1]);
        x.set_lsi_model(LsiModel::Fixed([0; 4]));
        assert_eq!(x.expander_inputs(), [0x10, 0, 0, 1]);
        x.drive_lsi(0, 4, None);
        x.drive_lsi(0, 6, None);
        x.drive_lsi(3, 0, None);
        assert_eq!(x.expander_inputs(), [0, 0, 0, 0]);
        // Past D is ignored.
        x.drive_lsi(4, 0, Some(true));
        assert_eq!(x.expander_inputs(), [0, 0, 0, 0]);
    }

    fn spec() -> ExpanderSpec {
        ExpanderSpec::parse(&["registers 0x6F 0x6D", "inputs 0xE4", "soak_timer 0xE5 rate 43 unit_s 60"]).unwrap()
    }

    #[test]
    fn expander_entries_parse_and_refuse() {
        let s = spec();
        assert_eq!((s.registers.clone(), s.inputs), (vec![0x6F, 0x6D], Some(0xE4)));
        assert_eq!(s.soak_timer, Some(SoakTimerSpec { command: 0xE5, rate: 43, unit_s: 60 }));
        assert!(ExpanderSpec::default().is_empty() && !s.is_empty());
        for bad in [
            vec!["registers"],
            vec!["registers 0xED"],
            vec!["registers 0x41"],
            vec!["registers 0x6D 0x6D"],
            vec!["registers 0x6D", "registers 0x6F"],
            vec!["inputs 0x44"],
            vec!["inputs 0xE4", "soak_timer 0xE4 rate 43 unit_s 60"],
            vec!["inputs 0xED", "registers 0x6D"],
            vec!["soak_timer 0xE5 rate 128 unit_s 60"],
            vec!["soak_timer 0xE5 rate 43 unit_s 0"],
            vec!["timer 0xE5"],
        ] {
            assert!(ExpanderSpec::parse(&bad).is_err(), "{bad:?}");
        }
    }

    /// A register file keeps the word written with a strobe and returns it on a read; a read's
    /// own bit-7 drop, with no word written, stores nothing; a reset empties it.
    #[test]
    fn a_register_file_keeps_what_the_strobe_wrote() {
        let mut d = ExpanderDevices::new(spec());
        let mut lso = [0u8; 4];
        let mut write = |d: &mut ExpanderDevices, i: usize, v: u8| {
            d.write(i, v, lso);
            lso[i] = v;
            lso
        };
        // Write 0x031D to (0x6D, 3): command with bit 7, sub-address, C, B, then the strobe.
        for (i, v) in [(0, 0xED), (3, 3), (2, 0x03), (1, 0x1D), (0, 0x6D)] {
            write(&mut d, i, v);
        }
        let read = |d: &ExpanderDevices, lso: [u8; 4]| d.inputs(lso, [0x6D, 0, 0, lso[3] & 0x7F]);
        assert_eq!(read(&d, [0x6D, 0x1D, 0x03, 3]), [0x6D, 0x1D, 0x03, 3]);
        // A read of another sub-address gives 0; the stale C and B are not stored by an
        // acknowledge that drops bit 7.
        for (i, v) in [(0, 0xED), (3, 0), (0, 0x6D)] {
            write(&mut d, i, v);
        }
        assert_eq!(read(&d, [0xED, 0x1D, 0x03, 0]), [0x6D, 0, 0, 0]);
        // A code the machine does not name is left to the loopback's bytes.
        assert_eq!(d.inputs([0x6A, 9, 9, 3], [0xEA, 7, 8, 3]), [0xEA, 7, 8, 3]);
        d.reset();
        assert_eq!(read(&d, [0xED, 0, 0, 3]), [0x6D, 0, 0, 3]);
    }

    /// The switch inputs ride LSI B for their command only; the engine-off timer answers its
    /// command with the count and the rate in the layout its strategy assembles.
    #[test]
    fn inputs_and_the_soak_timer_answer_their_commands() {
        let mut d = ExpanderDevices::new(spec());
        d.inputs = 0x18;
        assert_eq!(d.inputs([0xE4, 0, 0, 0], [0x64, 0, 0, 0]), [0x64, 0x18, 0, 0]);
        assert_eq!(d.inputs([0xE6, 0, 0, 0], [0x66, 0, 0, 0]), [0x66, 0, 0, 0]);
        // Before the first key cycle the timer reads 0.
        assert_eq!((d.soak_count(), d.inputs([0xE5, 0, 0, 0], [0x65, 0, 0, 0])), (0, [0x65, 43, 0, 0]));
        // 601 minutes: 0x259 = bit 0 set, bits 1-8 = 0x2C, bits 9-10 = 1.
        d.off_seconds = Some(601.0 * 60.0 + 59.0);
        assert_eq!((d.soak_count(), d.inputs([0xE5, 0, 0, 0x7F], [0x65, 0, 0, 0x7F])), (601, [0x65, 0x80 | 43, 0x2C, 1]));
        d.off_seconds = Some(1e9);
        assert_eq!(d.soak_count(), SOAK_TIMER_MAX);
    }
}
