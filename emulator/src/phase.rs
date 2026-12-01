//! The start phase: where the strategy is between key-on and closed loop, read from its own RAM
//! through the ledger's `[phase]` profile (design `docs/plans/ignition-switch.md` §3.2, build
//! plan D2).
//!
//! - Every address, bit and threshold comes from the ledger. Thresholds are read from the ROM at
//!   sample time, so a calibration edit moves the indicator with the strategy.
//! - The closed-loop tests are the ledger's `[phase] chain`, in the strategy's own test order.
//!   The first item that fails is the reason the strategy itself took for open loop.
//! - Without a phase profile the phase comes from the plant (`PhaseSource::Plant`), or from the
//!   module's power alone (`PhaseSource::PowerOnly`). Front ends show it as estimated.
//!
//! Reading has no side effects: [`read`] only peeks, so sampling never changes a run.

use std::collections::VecDeque;

use crate::cpu::Cpu;
use crate::engine::{EngineMode, EngineSim};
use crate::ledger::{ChainGuard, ChainOperand, ChainSpecTest, DashboardProfile, RamLoc, StrategyLedger};
use crate::power::{KeyPosition, ModulePower, PowerEvent};
use crate::tables::{FuncDef, TableDef, Width};

/// Where the strategy is in starting the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartPhase {
    Unpowered,
    PowerUp,
    Prime,
    KeyOn,
    Crank,
    ClearFlood,
    Underspeed,
    Stalling,
    AfterStart,
    WarmUp,
    OpenLoop,
    ClosedLoop,
    SelfTestKoeo,
    SelfTestKoer,
    /// Plant fallback only (no phase profile): the engine is turning on its own.
    Running,
}

impl StartPhase {
    pub const ALL: [StartPhase; 15] = [
        StartPhase::Unpowered,
        StartPhase::PowerUp,
        StartPhase::Prime,
        StartPhase::KeyOn,
        StartPhase::Crank,
        StartPhase::ClearFlood,
        StartPhase::Underspeed,
        StartPhase::Stalling,
        StartPhase::AfterStart,
        StartPhase::WarmUp,
        StartPhase::OpenLoop,
        StartPhase::ClosedLoop,
        StartPhase::SelfTestKoeo,
        StartPhase::SelfTestKoer,
        StartPhase::Running,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StartPhase::Unpowered => "unpowered",
            StartPhase::PowerUp => "power-up",
            StartPhase::Prime => "prime",
            StartPhase::KeyOn => "key-on",
            StartPhase::Crank => "crank",
            StartPhase::ClearFlood => "clear-flood",
            StartPhase::Underspeed => "underspeed",
            StartPhase::Stalling => "stalling",
            StartPhase::AfterStart => "after-start",
            StartPhase::WarmUp => "warm-up",
            StartPhase::OpenLoop => "open-loop",
            StartPhase::ClosedLoop => "closed-loop",
            StartPhase::SelfTestKoeo => "self-test-koeo",
            StartPhase::SelfTestKoer => "self-test-koer",
            StartPhase::Running => "running",
        }
    }

    pub fn parse(s: &str) -> Option<StartPhase> {
        let s = s.trim().to_ascii_lowercase();
        StartPhase::ALL.into_iter().find(|p| p.name() == s)
    }
}

/// The throttle region the strategy sees (APT: −1 closed, 0 part, 1 wide open).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    ClosedThrottle,
    Part,
    Wot,
}

impl Region {
    pub fn name(self) -> &'static str {
        match self {
            Region::ClosedThrottle => "idle",
            Region::Part => "part",
            Region::Wot => "wot",
        }
    }
}

/// Why the loop is open: the reason of the first chain item that fails, as the ledger names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenLoopReason {
    LowLoad,
    Throttle,
    WarmUp,
    Pips,
    Air,
    Limiter,
    Lugging,
    ClosedThrottle,
    Economy,
    HighLoad,
    /// A chain item the ledger gives `reason = "other"` (a test whose role is none of the rest),
    /// or the open-loop flag set while every item passes: the sample came before the strategy's
    /// next pass through its closed-loop tests.
    Other,
}

impl OpenLoopReason {
    pub const ALL: [OpenLoopReason; 11] = [
        OpenLoopReason::LowLoad,
        OpenLoopReason::Throttle,
        OpenLoopReason::WarmUp,
        OpenLoopReason::Pips,
        OpenLoopReason::Air,
        OpenLoopReason::Limiter,
        OpenLoopReason::Lugging,
        OpenLoopReason::ClosedThrottle,
        OpenLoopReason::Economy,
        OpenLoopReason::HighLoad,
        OpenLoopReason::Other,
    ];

    /// The ledger's name (`ledger::CHAIN_REASONS`).
    pub fn name(self) -> &'static str {
        match self {
            OpenLoopReason::LowLoad => "low_load",
            OpenLoopReason::Throttle => "throttle",
            OpenLoopReason::WarmUp => "warm_up",
            OpenLoopReason::Pips => "pips",
            OpenLoopReason::Air => "air",
            OpenLoopReason::Limiter => "limiter",
            OpenLoopReason::Lugging => "lugging",
            OpenLoopReason::ClosedThrottle => "closed_throttle",
            OpenLoopReason::Economy => "economy",
            OpenLoopReason::HighLoad => "high_load",
            OpenLoopReason::Other => "other",
        }
    }

    /// A reason a chain item may give (`other` included).
    pub fn parse(s: &str) -> Option<OpenLoopReason> {
        OpenLoopReason::ALL.into_iter().find(|r| r.name() == s)
    }
}

/// Where a readout's phase came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseSource {
    /// The strategy's own RAM, through the ledger's phase profile.
    Strategy,
    /// No phase profile: the engine plant's mode.
    Plant,
    /// No phase profile and no engine: the module's power only.
    PowerOnly,
}

impl PhaseSource {
    pub fn name(self) -> &'static str {
        match self {
            PhaseSource::Strategy => "strategy",
            PhaseSource::Plant => "plant",
            PhaseSource::PowerOnly => "power",
        }
    }
}

/// The warm-up band the strategy chose from its start coolant temperature (Check_Timers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempBand {
    Hot,
    Mid,
    Cold,
}

// ------------------------------------------------------------------------------ profile

/// A one-bit RAM flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flag {
    pub addr: u16,
    pub bit: u8,
}

impl Flag {
    pub fn read(self, cpu: &Cpu) -> bool {
        cpu.bus.peek8(self.addr) >> self.bit & 1 != 0
    }
}

fn raw_of(cpu: &Cpu, addr: u16, width: Width, signed: bool) -> i64 {
    match (width, signed) {
        (Width::Byte, false) => cpu.bus.peek8(addr) as i64,
        (Width::Byte, true) => cpu.bus.peek8(addr) as i8 as i64,
        (Width::Word, false) => cpu.bus.peek16(addr) as i64,
        (Width::Word, true) => cpu.bus.peek16(addr) as i16 as i64,
    }
}

/// A RAM value: engineering value = raw × `scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RamVal {
    pub addr: u16,
    pub width: Width,
    pub signed: bool,
    pub scale: f64,
}

impl RamVal {
    pub fn raw(self, cpu: &Cpu) -> i64 {
        raw_of(cpu, self.addr, self.width, self.signed)
    }

    pub fn value(self, cpu: &Cpu) -> f64 {
        self.raw(cpu) as f64 * self.scale
    }
}

/// A calibration (or code immediate) value, read at sample time so a calibration edit moves it.
/// `count` values follow each other at `width` steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RomVal {
    pub addr: u16,
    /// The 8065 bank the value is in (`None`: the plain space; EEC-V T1).
    pub bank: Option<u8>,
    pub width: Width,
    pub signed: bool,
    pub scale: f64,
    pub count: usize,
}

impl RomVal {
    pub fn raw_at(self, cpu: &Cpu, i: usize) -> i64 {
        let step = if self.width == Width::Word { 2 } else { 1 };
        let a = self.addr.wrapping_add((i * step) as u16);
        match self.bank {
            None => raw_of(cpu, a, self.width, self.signed),
            Some(b) => {
                let at = crate::addr::Addr::banked(b, a);
                let v = match self.width {
                    Width::Byte => cpu.bus.peek_at(at) as u16,
                    Width::Word => u16::from_le_bytes([cpu.bus.peek_at(at), cpu.bus.peek_at(at.offset(1))]),
                };
                match (self.width, self.signed) {
                    (Width::Byte, true) => v as u8 as i8 as i64,
                    (Width::Word, true) => v as i16 as i64,
                    _ => v as i64,
                }
            }
        }
    }

    pub fn raw(self, cpu: &Cpu) -> i64 {
        self.raw_at(cpu, 0)
    }

    pub fn value_at(self, cpu: &Cpu, i: usize) -> f64 {
        self.raw_at(cpu, i) as f64 * self.scale
    }

    pub fn value(self, cpu: &Cpu) -> f64 {
        self.value_at(cpu, 0)
    }
}

/// A condition bit: a one-bit flag, or a value that counts as set when non-zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bit {
    Flag(Flag),
    NonZero(RamVal),
}

impl Bit {
    pub fn read(self, cpu: &Cpu) -> bool {
        match self {
            Bit::Flag(f) => f.read(cpu),
            Bit::NonZero(v) => v.raw(cpu) != 0,
        }
    }
}

/// One side of a chain compare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operand {
    Ram(RamVal),
    Rom(RomVal),
    Const(i64),
}

impl Operand {
    /// The raw value, as the strategy compares it (with its entry's width and sign).
    pub fn raw(self, cpu: &Cpu) -> i64 {
        match self {
            Operand::Ram(v) => v.raw(cpu),
            Operand::Rom(v) => v.raw(cpu),
            Operand::Const(n) => n,
        }
    }

    /// The engineering value, for display.
    pub fn value(self, cpu: &Cpu) -> f64 {
        match self {
            Operand::Ram(v) => v.value(cpu),
            Operand::Rom(v) => v.value(cpu),
            Operand::Const(n) => n as f64,
        }
    }

    fn signed(self) -> Option<bool> {
        match self {
            Operand::Ram(v) => Some(v.signed),
            Operand::Rom(v) => Some(v.signed),
            Operand::Const(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    pub fn parse(s: &str) -> Option<Cmp> {
        Some(match s {
            "eq" => Cmp::Eq,
            "ne" => Cmp::Ne,
            "lt" => Cmp::Lt,
            "le" => Cmp::Le,
            "gt" => Cmp::Gt,
            "ge" => Cmp::Ge,
            _ => return None,
        })
    }

    pub fn holds(self, a: i64, b: i64) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Ne => a != b,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

/// When a chain item is tested.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guard {
    When(Bit),
    Unless(Bit),
}

impl Guard {
    /// The item is tested now.
    pub fn applies(self, cpu: &Cpu) -> bool {
        match self {
            Guard::When(b) => b.read(cpu),
            Guard::Unless(b) => !b.read(cpu),
        }
    }
}

/// What a chain item tests. Each form passes when the loop may stay closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChainTest {
    Need(Bit),
    Clear(Bit),
    Cmp { a: Operand, cmp: Cmp, b: Operand },
}

/// One closed-loop test, in the strategy's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChainItem {
    pub reason: OpenLoopReason,
    pub guard: Option<Guard>,
    pub test: ChainTest,
}

impl ChainItem {
    /// The item passes (an item its guard skips passes).
    pub fn passes(&self, cpu: &Cpu) -> bool {
        if self.guard.is_some_and(|g| !g.applies(cpu)) {
            return true;
        }
        match self.test {
            ChainTest::Need(b) => b.read(cpu),
            ChainTest::Clear(b) => !b.read(cpu),
            ChainTest::Cmp { a, cmp, b } => cmp.holds(a.raw(cpu), b.raw(cpu)),
        }
    }

    /// The compared values (engineering units), for a compare item.
    pub fn operands(&self, cpu: &Cpu) -> Option<(f64, f64)> {
        match self.test {
            ChainTest::Cmp { a, b, .. } => Some((a.value(cpu), b.value(cpu))),
            _ => None,
        }
    }
}

/// How closed loop shows in RAM.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClosedTest {
    /// A closed-loop flag that is set (Clflg ≠ 0).
    Set(Bit),
    /// No closed-loop flag: the open-loop flag is clear ([`read`] also needs every chain item to
    /// pass, since the strategy clears the flag before its tests).
    NotOpen(Flag),
}

impl ClosedTest {
    pub fn holds(self, cpu: &Cpu) -> bool {
        match self {
            ClosedTest::Set(b) => b.read(cpu),
            ClosedTest::NotOpen(f) => !f.read(cpu),
        }
    }
}

/// The EGO switch count the warm-up latch needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EgoGate {
    pub switches: RamVal,
    pub need: RomVal,
}

/// The strategy's phase variables, from its ledger. Addresses only: every value is read when
/// sampled.
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseProfile {
    pub cranking: Flag,
    pub underspeed: Flag,
    pub rpmx4: RamVal,
    pub putmr: RamVal,
    /// The power-up delay against `putmr`; `None` where the strategy has none (RUTH).
    pub tkyon2: Option<RomVal>,
    pub tslpip: RamVal,
    pub pump_timeout: RomVal,
    pub pump: Flag,
    pub vpiptm: RomVal,
    pub ectcnt: Option<RamVal>,
    pub apt: RamVal,
    pub wot: Flag,
    pub atmr1: RamVal,
    pub atmr2: RamVal,
    pub tcstrt: RamVal,
    pub cthigh: RomVal,
    pub ctlow: RomVal,
    /// The Check_Timers band thresholds: hot Atmr1; mid Atmr1, Atmr2; cold Atmr1, Atmr2.
    pub cl_timers: RomVal,
    pub wrmego: Flag,
    /// The thermactor air flag; `None` where the strategy has none (RUTH).
    pub chkair: Option<Flag>,
    pub olflg: Flag,
    pub closed: ClosedTest,
    pub ego: Option<EgoGate>,
    /// The after-start enrichment curve (row by Atmr1) and its table.
    pub after_start: Option<(FuncDef, TableDef)>,
    /// The closed-loop tests in the strategy's order.
    pub chain: Vec<ChainItem>,
    pub iscflg: RamVal,
    /// `[phase] predicates`: what the reader asks of RAM (self-test, no PIP, stalling, the
    /// throttle region), each test with its name.
    pub predicates: Vec<(&'static str, Option<Guard>, ChainTest)>,
    pub fmem: RamVal,
    /// The ledger's names for the `fmem` byte's bits (empty where none is traced).
    pub fmem_bits: Vec<crate::ledger::RamBit>,
    pub warm_up: Flag,
    pub kam_error: Flag,
}

/// Resolves the entries a phase profile names, each refusal naming the role or chain item.
struct Resolve<'a>(&'a StrategyLedger);

impl<'a> Resolve<'a> {
    fn ram(&self, what: &str, target: &str) -> Result<&'a RamLoc, String> {
        let id = target.strip_prefix("ram.").ok_or_else(|| format!("{what}: {target} is not a ram entry"))?;
        self.0.ram(id).map(|e| &e.loc).ok_or_else(|| format!("{what}: {target} names no entry"))
    }

    fn scale(&self, target: &str) -> f64 {
        target.strip_prefix("ram.").and_then(|id| self.0.ram(id)).and_then(|e| e.scale).unwrap_or(1.0)
    }

    fn flag(&self, what: &str, target: &str) -> Result<Flag, String> {
        match self.ram(what, target)? {
            RamLoc::Bit { addr, bit } => Ok(Flag { addr: *addr, bit: *bit }),
            _ => Err(format!("{what}: {target} is not a one-bit flag")),
        }
    }

    fn value(&self, what: &str, target: &str) -> Result<RamVal, String> {
        match self.ram(what, target)? {
            RamLoc::Value { addr, width, signed, .. } => Ok(RamVal { addr: *addr, width: *width, signed: *signed, scale: self.scale(target) }),
            RamLoc::Bit { .. } => Err(format!("{what}: {target} is a bit, not a value")),
            RamLoc::Sum(_) => Err(format!("{what}: {target} is a sum of RAM values, not one address")),
        }
    }

    fn bit(&self, what: &str, target: &str) -> Result<Bit, String> {
        match self.ram(what, target)? {
            RamLoc::Bit { addr, bit } => Ok(Bit::Flag(Flag { addr: *addr, bit: *bit })),
            RamLoc::Value { .. } => self.value(what, target).map(Bit::NonZero),
            RamLoc::Sum(_) => Err(format!("{what}: {target} is a sum of RAM values, not one address")),
        }
    }

    fn rom(&self, what: &str, target: &str) -> Result<RomVal, String> {
        let id = target.strip_prefix("scalar.").ok_or_else(|| format!("{what}: {target} is not a scalar entry"))?;
        let s = self.0.scalar(id).ok_or_else(|| format!("{what}: {target} names no entry"))?;
        let addr = s.addr.ok_or_else(|| format!("{what}: {target} has no addr (a value with no single address)"))?;
        let width = s.width.ok_or_else(|| format!("{what}: {target} has no width"))?;
        Ok(RomVal { addr, bank: s.bank, width, signed: s.signed, scale: s.scale.unwrap_or(1.0), count: s.count })
    }

    fn operand(&self, what: &str, o: &ChainOperand) -> Result<Operand, String> {
        match o {
            ChainOperand::Int(n) => Ok(Operand::Const(*n)),
            ChainOperand::Entry(t) if t.starts_with("scalar.") => self.rom(what, t).map(Operand::Rom),
            ChainOperand::Entry(t) => self.value(what, t).map(Operand::Ram),
        }
    }
}

impl PhaseProfile {
    /// The ledger's `[phase]` profile, with every entry resolved to an address. The error names
    /// the role or chain item that does not resolve: a scalar with no address, a RAM sum, a bit
    /// where a value is needed, or a compare whose two sides differ in sign.
    // Gate: CONSUMERS[phase] "PhaseProfile::from_ledger" (Estimated without it)
    pub fn from_ledger(l: &StrategyLedger) -> Result<PhaseProfile, String> {
        let map = l.profile.phase.as_ref().ok_or_else(|| "the ledger has no phase profile".to_string())?;
        let r = Resolve(l);
        let t = |role: &str| -> Result<(String, &str), String> {
            let target = map.get(role).ok_or_else(|| format!("phase.{role} is missing"))?;
            Ok((format!("phase.{role}"), target))
        };
        let flag = |role: &str| t(role).and_then(|(w, x)| r.flag(&w, x));
        let value = |role: &str| t(role).and_then(|(w, x)| r.value(&w, x));
        let rom = |role: &str| t(role).and_then(|(w, x)| r.rom(&w, x));
        let after_start = {
            let (w, f) = t("fn018")?;
            let (wt, tb) = t("startup_table")?;
            let f = f.strip_prefix("function.").and_then(|id| l.function(id)).ok_or_else(|| format!("{w}: {f} names no function"))?;
            let tb = tb.strip_prefix("table.").and_then(|id| l.table(id)).ok_or_else(|| format!("{wt}: {tb} names no table"))?;
            Some((f.def.clone(), tb.def.clone()))
        };
        // One item of `chain` or `predicates`: its guard and its test.
        let item = |key: &str, i: usize, c: &crate::ledger::ChainSpec| -> Result<(Option<Guard>, ChainTest), String> {
            let at = |k: &str| format!("phase.{key}[{i}].{k}");
            let guard = match &c.guard {
                None => None,
                Some(ChainGuard::When(x)) => Some(Guard::When(r.bit(&at("when"), x)?)),
                Some(ChainGuard::Unless(x)) => Some(Guard::Unless(r.bit(&at("unless"), x)?)),
            };
            let test = match &c.test {
                ChainSpecTest::Need(x) => ChainTest::Need(r.bit(&at("need"), x)?),
                ChainSpecTest::Clear(x) => ChainTest::Clear(r.bit(&at("clear"), x)?),
                ChainSpecTest::Cmp { a, cmp, b } => {
                    let (a, b) = (r.operand(&at("a"), a)?, r.operand(&at("b"), b)?);
                    if let (Some(sa), Some(sb)) = (a.signed(), b.signed()) {
                        if sa != sb {
                            return Err(format!("phase.{key}[{i}]: a and b differ in sign (signed {sa} against {sb})"));
                        }
                    }
                    let cmp = Cmp::parse(cmp).ok_or_else(|| format!("{}: unknown cmp {cmp:?}", at("cmp")))?;
                    ChainTest::Cmp { a, cmp, b }
                }
            };
            Ok((guard, test))
        };
        let mut chain = Vec::with_capacity(map.chain.len());
        for (i, c) in map.chain.iter().enumerate() {
            let reason = OpenLoopReason::parse(c.reason).ok_or_else(|| format!("phase.chain[{i}].reason: unknown reason {:?}", c.reason))?;
            let (guard, test) = item("chain", i, c)?;
            chain.push(ChainItem { reason, guard, test });
        }
        let mut predicates = Vec::with_capacity(map.predicates.len());
        for (i, c) in map.predicates.iter().enumerate() {
            let (guard, test) = item("predicates", i, c)?;
            predicates.push((c.reason, guard, test));
        }
        // The optional roles (EDIS E4 S10): without a closed-loop flag, closed loop is the
        // open-loop flag clear; without the EGO switch count, the warm-up latch needs none.
        let olflg = flag("olflg")?;
        let closed = match map.get("clflg") {
            Some(x) => ClosedTest::Set(r.bit("phase.clflg", x)?),
            None => ClosedTest::NotOpen(olflg),
        };
        let ego = match (map.get("egosss"), map.get("egocl1")) {
            (Some(_), Some(_)) => Some(EgoGate { switches: value("egosss")?, need: rom("egocl1")? }),
            (None, None) => None,
            _ => return Err("phase.egosss and phase.egocl1 come together".into()),
        };
        Ok(PhaseProfile {
            cranking: flag("cranking")?,
            underspeed: flag("underspeed")?,
            rpmx4: value("rpmx4")?,
            putmr: value("putmr")?,
            tkyon2: map.get("tkyon2").map(|_| rom("tkyon2")).transpose()?,
            tslpip: value("tslpip")?,
            pump_timeout: rom("pump_timeout")?,
            pump: flag("pump")?,
            vpiptm: rom("vpiptm")?,
            ectcnt: map.get("ectcnt").map(|_| value("ectcnt")).transpose()?,
            apt: value("apt")?,
            wot: flag("wot")?,
            atmr1: value("atmr1")?,
            atmr2: value("atmr2")?,
            tcstrt: value("tcstrt")?,
            cthigh: rom("cthigh")?,
            ctlow: rom("ctlow")?,
            cl_timers: rom("cl_timers")?,
            wrmego: flag("wrmego")?,
            chkair: map.get("chkair").map(|_| flag("chkair")).transpose()?,
            olflg,
            closed,
            ego,
            after_start,
            chain,
            iscflg: value("iscflg")?,
            predicates,
            fmem: value("fmem")?,
            fmem_bits: map.get("fmem").and_then(|t| t.strip_prefix("ram.")).and_then(|id| l.ram(id)).map_or_else(Vec::new, |e| e.bits.clone()),
            warm_up: flag("warm_up")?,
            kam_error: flag("kam_error")?,
        })
    }

    /// Whether the `[phase] predicates` test `name` holds: any of its items whose guard applies
    /// passes. A name the profile gives no item never holds.
    pub fn holds(&self, name: &str, cpu: &Cpu) -> bool {
        self.predicates.iter().filter(|(n, ..)| *n == name).any(|&(_, guard, test)| ChainItem { reason: OpenLoopReason::Other, guard, test }.passes(cpu) && guard.is_none_or(|g| g.applies(cpu)))
    }

    /// Closed loop as the strategy decides it. With a closed-loop flag ([`ClosedTest::Set`]),
    /// that flag. Without one ([`ClosedTest::NotOpen`]) the open-loop flag clear and every chain
    /// item passing: the strategy clears the flag before its tests and sets it again when one
    /// fails (ANY1: 0x7323 and 0x7386, EDIS E4 S10), so a sample between the two reads it clear.
    pub fn closed_loop(&self, cpu: &Cpu) -> bool {
        self.closed.holds(cpu) && (matches!(self.closed, ClosedTest::Set(_)) || self.chain.iter().all(|c| c.passes(cpu)))
    }

    /// The dashboard's `closed_loop` reading under this profile ([`PhaseProfile::closed_loop`]),
    /// where the dashboard maps it as the inverse (`!`) of the open-loop flag the profile's
    /// [`ClosedTest::NotOpen`] reads (ANY1's `"!ram.olflg"`); `None` otherwise, where the
    /// reading is its flag alone (ledger-format §4.13).
    pub fn dashboard_closed_loop(&self, d: &DashboardProfile, cpu: &Cpu) -> Option<bool> {
        let ClosedTest::NotOpen(f) = self.closed else { return None };
        let same = d.inverted.contains(&"closed_loop") && matches!(d.closed_loop.loc, RamLoc::Bit { addr, bit } if addr == f.addr && bit == f.bit);
        same.then(|| self.closed_loop(cpu))
    }

    /// The smallest Atmr1 (seconds) at which the after-start enrichment is over: the curve gives
    /// a row (fractional rows interpolate between their two neighbours) whose cells are all
    /// zero. `None` without the curve, or when no such row is reached.
    pub fn after_start_end(&self, cpu: &Cpu) -> Option<f64> {
        let (f, t) = self.after_start.as_ref()?;
        let (nr, nc) = (t.nrows(), t.ncols());
        let cells = t.read(&cpu.bus);
        if nr == 0 || nc == 0 || cells.len() < nr * nc {
            return None;
        }
        let zero = |r: usize| cells[r * nc..(r + 1) * nc].iter().all(|c| *c == 0.0);
        if !(0..nr).any(zero) {
            return None;
        }
        let pts = f.read(&cpu.bus);
        let (first, last) = (pts.first()?.0, pts.last()?.0);
        if f.x_scale <= 0.0 {
            return None;
        }
        let (lo, hi) = ((first / f.x_scale).floor() as i64, (last / f.x_scale).ceil() as i64);
        (lo..=hi).map(|raw| raw as f64 * f.x_scale).find(|&x| {
            let y = FuncDef::eval(&pts, x).max(0.0);
            let (a, b) = ((y.floor() as usize).min(nr - 1), (y.ceil() as usize).min(nr - 1));
            zero(a) && zero(b)
        })
    }

    /// Whether the profile states the strategy's own after-start test (`[phase] predicates` items
    /// named `after_start`).
    pub fn has_after_start_test(&self) -> bool {
        self.predicates.iter().any(|(n, ..)| *n == "after_start")
    }

    /// After-start now, at Atmr1 `atmr1` (seconds): `Some(left)` while it lasts, `left` the
    /// seconds of enrichment the table still gives where [`PhaseProfile::after_start_end`] finds an
    /// end. With `after_start` predicate items the strategy's own test decides (a strategy whose
    /// after-start table never reaches an all-zero row, or whose after-start path ends on a
    /// condition, not a time); without them, Atmr1 below the table's end, as before.
    pub fn after_start(&self, cpu: &Cpu, atmr1: f64) -> Option<Option<f64>> {
        let left = self.after_start_end(cpu).filter(|end| atmr1 < *end).map(|end| end - atmr1);
        if self.has_after_start_test() {
            self.holds("after_start", cpu).then_some(left)
        } else {
            left.map(Some)
        }
    }

    /// The warm-up band and its timers (Check_Timers), the EGO count, and each chain item.
    fn gate(&self, cpu: &Cpu) -> ClosedLoopGate {
        let tcstrt = self.tcstrt.raw(cpu);
        let t = |i: usize| self.cl_timers.value_at(cpu, i);
        let (band, atmr1_need, atmr2_need) = if tcstrt >= self.cthigh.raw(cpu) {
            (TempBand::Hot, t(0), None)
        } else if tcstrt > self.ctlow.raw(cpu) {
            (TempBand::Mid, t(1), Some(t(2)))
        } else {
            (TempBand::Cold, t(3), Some(t(4)))
        };
        let (atmr1, atmr2) = (self.atmr1.value(cpu), self.atmr2.value(cpu));
        let timers_met = atmr1 >= atmr1_need && atmr2_need.is_none_or(|n| atmr2 >= n);
        let sat = |v: i64| v.clamp(0, u8::MAX as i64) as u8;
        ClosedLoopGate {
            band,
            atmr1,
            atmr1_need,
            atmr2,
            atmr2_need,
            timers_met,
            ego_switches: self.ego.map_or(0, |e| sat(e.switches.raw(cpu))),
            ego_need: self.ego.map(|e| sat(e.need.raw(cpu))),
            chain: self.chain.iter().map(|c| (c.reason, c.passes(cpu))).collect(),
        }
    }
}

// ------------------------------------------------------------------------------ readout

/// The closed-loop conditions, live: the warm-up band and timers, the EGO switch count, and
/// each chain item in the strategy's order with whether it passes.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedLoopGate {
    pub band: TempBand,
    pub atmr1: f64,
    pub atmr1_need: f64,
    pub atmr2: f64,
    /// `None` in the hot band, which tests Atmr1 only.
    pub atmr2_need: Option<f64>,
    pub timers_met: bool,
    pub ego_switches: u8,
    pub ego_need: Option<u8>,
    pub chain: Vec<(OpenLoopReason, bool)>,
}

/// One phase reading.
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseReadout {
    pub phase: StartPhase,
    pub source: PhaseSource,
    pub key: KeyPosition,
    pub module_on: bool,
    /// From APT once the engine runs (after-start, warm-up, open and closed loop); from the
    /// throttle in the plant fallback.
    pub region: Option<Region>,
    /// The first chain item that fails, in the strategy's order: the reason it took for open
    /// loop. `Other` when the open-loop flag is set while every item passes.
    pub open_reason: Option<OpenLoopReason>,
    /// The failing item's compared values (`a`, `b`), for a compare item.
    pub open_operands: Option<(f64, f64)>,
    pub pump_on: bool,
    /// Seconds of the power-up fuel-pump prime left, while priming.
    pub prime_left_s: Option<f64>,
    /// Seconds of after-start enrichment left, during after-start.
    pub after_start_left_s: Option<f64>,
    pub closed_loop: Option<ClosedLoopGate>,
    pub isc_mode: Option<i8>,
    pub start_ect_f: Option<f64>,
    pub putmr_s: Option<f64>,
    pub tslpip_s: Option<f64>,
    pub atmr1: Option<f64>,
    pub atmr2: Option<f64>,
    pub apt: Option<i8>,
    pub egosss: Option<f64>,
    pub wrmego: Option<bool>,
    pub chkair: Option<bool>,
    pub fmem: u8,
    pub warm_up_cycle_counted: bool,
    pub kam_error: bool,
}

impl PhaseReadout {
    fn empty(phase: StartPhase, source: PhaseSource, power: &ModulePower) -> PhaseReadout {
        PhaseReadout::bare(phase, source, power.key(), power.module_on())
    }

    /// A reading with only the phase, its source and the power filled in: for a host that has
    /// no strategy RAM to read (a test stub).
    pub fn bare(phase: StartPhase, source: PhaseSource, key: KeyPosition, module_on: bool) -> PhaseReadout {
        PhaseReadout {
            phase,
            source,
            key,
            module_on,
            region: None,
            open_reason: None,
            open_operands: None,
            pump_on: false,
            prime_left_s: None,
            after_start_left_s: None,
            closed_loop: None,
            isc_mode: None,
            start_ect_f: None,
            putmr_s: None,
            tslpip_s: None,
            atmr1: None,
            atmr2: None,
            apt: None,
            egosss: None,
            wrmego: None,
            chkair: None,
            fmem: 0,
            warm_up_cycle_counted: false,
            kam_error: false,
        }
    }
}


/// The phase now, in the design's order (§3.2 steps 1-10, step 11 as build plan D2 gives it):
/// 1. unpowered; 2. no profile: the plant fallback; 3. self-test; 4. power-up; 5. cranking:
///    prime or key-on while no PIP comes (Rpmx4 0, or Tslpip past Vpiptm), else clear flood or
///    crank; 6. underspeed; 7. stalling; 8. closed loop;
///    9. after-start (the profile's `after_start` test, else the table's end); 10. warm-up (the
///    EGO latch is unset); 11. warm-up while the chain's
///    `warm_up` item fails, else open loop with the first failing item's reason.
pub fn read(profile: Option<&PhaseProfile>, cpu: &Cpu, power: &ModulePower, plant: Option<&EngineSim>) -> PhaseReadout {
    let source = match (profile, plant) {
        (Some(_), _) => PhaseSource::Strategy,
        (None, Some(_)) => PhaseSource::Plant,
        (None, None) => PhaseSource::PowerOnly,
    };
    let mut r = PhaseReadout::empty(StartPhase::Unpowered, source, power);
    if !power.module_on() {
        return r;
    }
    let Some(p) = profile else {
        r.phase = StartPhase::KeyOn;
        if let Some(e) = plant {
            r.phase = if e.state.stalled {
                StartPhase::Stalling
            } else {
                match e.mode() {
                    EngineMode::Off => StartPhase::KeyOn,
                    EngineMode::Crank => StartPhase::Crank,
                    EngineMode::Run => StartPhase::Running,
                }
            };
            let th = e.ctl.throttle;
            r.region = Some(if th < 0.02 {
                Region::ClosedThrottle
            } else if th > 0.9 {
                Region::Wot
            } else {
                Region::Part
            });
        }
        return r;
    };

    // The values every phase shows.
    let putmr = p.putmr.value(cpu);
    let tslpip = p.tslpip.value(cpu);
    let atmr1 = p.atmr1.value(cpu);
    let apt = p.apt.raw(cpu);
    r.pump_on = p.pump.read(cpu);
    r.putmr_s = Some(putmr);
    r.tslpip_s = Some(tslpip);
    r.atmr1 = Some(atmr1);
    r.atmr2 = Some(p.atmr2.value(cpu));
    r.apt = Some(apt.clamp(i8::MIN as i64, i8::MAX as i64) as i8);
    r.egosss = p.ego.map(|e| e.switches.value(cpu));
    r.wrmego = Some(p.wrmego.read(cpu));
    r.chkair = p.chkair.map(|f| f.read(cpu));
    r.isc_mode = Some(p.iscflg.raw(cpu).clamp(i8::MIN as i64, i8::MAX as i64) as i8);
    r.start_ect_f = Some(p.tcstrt.value(cpu));
    r.fmem = p.fmem.raw(cpu) as u8;
    r.warm_up_cycle_counted = p.warm_up.read(cpu);
    r.kam_error = p.kam_error.read(cpu);
    let gate = p.gate(cpu);
    let failing = p.chain.iter().find(|c| !c.passes(cpu));
    let closed = p.closed_loop(cpu);
    r.open_reason = match failing {
        Some(c) => Some(c.reason),
        None if closed => None,
        None => Some(OpenLoopReason::Other),
    };
    r.open_operands = failing.and_then(|c| c.operands(cpu));
    let warm_up_failing = gate.chain.iter().any(|(reason, ok)| *reason == OpenLoopReason::WarmUp && !ok);
    r.closed_loop = Some(gate);

    r.phase = if p.holds("koeo", cpu) {
        StartPhase::SelfTestKoeo
    } else if p.holds("koer", cpu) {
        StartPhase::SelfTestKoer
    } else if p.tkyon2.as_ref().is_some_and(|t| putmr < t.value(cpu)) {
        StartPhase::PowerUp
    } else if p.cranking.read(cpu) {
        // No PIP yet: the profile's `no_pip` test, the strategy's own "not turned since power-up
        // or the stall" (A9L: Rpmx4 is 0, or First_pip R2D.4 clear; the second is needed at
        // key-on, where the reset init list starts Rpmx4 at 400 RPM and only the stall rule clears
        // it, 0.8 s later). A PIP-gap timeout is not this test: a slow crank exceeds it between
        // PIPs.
        if p.holds("no_pip", cpu) {
            let timeout = p.pump_timeout.value(cpu);
            if r.pump_on && putmr < timeout {
                r.prime_left_s = Some((timeout - tslpip).max(0.0));
                StartPhase::Prime
            } else {
                StartPhase::KeyOn
            }
        } else if p.wot.read(cpu) {
            StartPhase::ClearFlood
        } else {
            StartPhase::Crank
        }
    } else if p.underspeed.read(cpu) {
        StartPhase::Underspeed
    } else if p.holds("stalling", cpu) {
        StartPhase::Stalling
    } else {
        r.region = Some(if p.holds("closed_throttle", cpu) {
            Region::ClosedThrottle
        } else if p.holds("wide_open", cpu) {
            Region::Wot
        } else {
            Region::Part
        });
        if closed {
            StartPhase::ClosedLoop
        } else if let Some(left) = p.after_start(cpu, atmr1) {
            r.after_start_left_s = left;
            StartPhase::AfterStart
        } else if !p.wrmego.read(cpu) || warm_up_failing {
            StartPhase::WarmUp
        } else {
            StartPhase::OpenLoop
        }
    };
    r
}

// ------------------------------------------------------------------------------ tracker

/// How many phase changes [`PhaseTracker`] keeps; the oldest is dropped first.
pub const HISTORY_LIMIT: usize = 256;

/// The phase history: sampled on an absolute grid of machine states, so every host gets the
/// same history for the same commands at the same times. `Clone`, so a snapshot carries it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhaseTracker {
    pub current: Option<StartPhase>,
    /// The machine state of the last change.
    pub since: u64,
    /// Each change (machine state, new phase), oldest first, at most [`HISTORY_LIMIT`].
    pub history: VecDeque<(u64, StartPhase)>,
    next: u64,
    /// A change out of closed loop not yet seen on [`PhaseTracker::OUT_SAMPLES`] samples in a
    /// row (machine state and phase of the first, samples so far): it is taken, at the first
    /// one's state, when that many read the same phase or a sample reads another phase that is
    /// not closed loop either; closed loop again drops it. A strategy that rebuilds a closed-loop
    /// condition on every pass reads open for a moment inside it: VET1 clears Wrmego at 0x88E5
    /// and sets it again at 0x88F2, a few instructions later; T4J1 clears it at 0x8805 and sets
    /// it at 0x8812 after the timer check 0x7662, a window of up to 1.4 ms with the interrupts
    /// it takes (FACT, listing; run in the T4J1 profile review), so two samples can fall in it.
    /// A change into open loop is held the same way, and closed loop following it drops it: a
    /// strategy that sets its warm-up flag a few instructions before the chain that clears its
    /// open-loop flag reads open loop, warm, for part of the pass the loop closes on (ANY1 sets
    /// Wrmego at 0x7215, after Check_Timers, and clears R98.2 at 0x7323, testing Wrmego at
    /// 0x7329: ANY1.md; seen on one sample of a hot start, cold-start-fixes.md F7).
    pending: Option<(u64, StartPhase, u8)>,
}

impl PhaseTracker {
    /// States between samples: 1 ms of machine time.
    pub const STRIDE: u64 = 5_000;

    /// Samples in a row out of closed loop, or into open loop, before the change is taken (see
    /// `pending`).
    pub const OUT_SAMPLES: u8 = 3;

    /// A sample is due at `now`.
    #[inline]
    pub fn due(&self, now: u64) -> bool {
        now >= self.next
    }

    /// Record the reading taken at `now`; the next sample is due at the next grid point.
    pub fn sample(&mut self, now: u64, r: &PhaseReadout) {
        match self.pending.take() {
            // The reading out of closed loop was a moment inside a pass.
            Some(_) if r.phase == StartPhase::ClosedLoop => {}
            // Another phase, or the same one long enough: the change was real.
            Some((at, p, n)) if r.phase != p || n + 1 >= Self::OUT_SAMPLES => self.change(at, p),
            Some((at, p, n)) => self.pending = Some((at, p, n + 1)),
            None if self.current == Some(StartPhase::ClosedLoop) && r.phase != StartPhase::ClosedLoop => {
                self.pending = Some((now, r.phase, 1));
            }
            None if r.phase == StartPhase::OpenLoop && self.current != Some(StartPhase::OpenLoop) => {
                self.pending = Some((now, r.phase, 1));
            }
            None => {}
        }
        if self.pending.is_none() && self.current != Some(r.phase) {
            self.change(now, r.phase);
        }
        self.next = (now / Self::STRIDE + 1) * Self::STRIDE;
    }

    fn change(&mut self, now: u64, phase: StartPhase) {
        if self.current == Some(phase) {
            return;
        }
        if self.history.len() >= HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back((now, phase));
        self.current = Some(phase);
        self.since = now;
    }

    /// The changes at or after machine state `s`.
    pub fn since_state(&self, s: u64) -> impl Iterator<Item = &(u64, StartPhase)> {
        self.history.iter().filter(move |e| e.0 >= s)
    }

    /// The changes since the module last powered up (the last On event `power` keeps; all of
    /// them when it has none), as (emulated seconds, phase). The session's `phase` command with
    /// history. `sps` is the machine's states per second.
    pub fn since_power_on(&self, power: &ModulePower, sps: u64) -> Vec<(f64, StartPhase)> {
        let on = power.events().iter().rev().find_map(|e| match e {
            PowerEvent::On { state } => Some(*state),
            _ => None,
        });
        Self::seconds(self.since_state(on.unwrap_or(0)), sps)
    }

    /// Every change kept (at most [`HISTORY_LIMIT`], across power cycles), as (emulated seconds,
    /// phase). Every routine host's `phase_history`, which `expect phases` cuts at the routine's
    /// start. `sps` is the machine's states per second.
    pub fn all(&self, sps: u64) -> Vec<(f64, StartPhase)> {
        Self::seconds(self.history.iter(), sps)
    }

    fn seconds<'a>(it: impl Iterator<Item = &'a (u64, StartPhase)>, sps: u64) -> Vec<(f64, StartPhase)> {
        it.map(|&(s, p)| (s as f64 / sps as f64, p)).collect()
    }
}

/// What a run slot needs to sample the phase: the history and the strategy's profile, if any.
pub struct Sampler<'a> {
    pub tracker: &'a mut PhaseTracker,
    pub profile: Option<&'a PhaseProfile>,
}

impl Sampler<'_> {
    /// Sample when the grid says so ([`PhaseTracker::due`]).
    #[inline]
    pub fn sample(&mut self, cpu: &Cpu, power: &ModulePower, plant: Option<&EngineSim>) {
        if self.tracker.due(cpu.states) {
            let r = read(self.profile, cpu, power, plant);
            self.tracker.sample(cpu.states, &r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{run_seconds_sampled, Static};
    use crate::ledger::StrategyLedger;
    use crate::machine_with_rom;
    use crate::power::{apply_key, KeyCommand, Release};

    fn flag(addr: u16, bit: u8) -> Flag {
        Flag { addr, bit }
    }
    fn ram(addr: u16, width: Width, signed: bool, scale: f64) -> RamVal {
        RamVal { addr, width, signed, scale }
    }
    fn rom(addr: u16, width: Width, signed: bool, scale: f64, count: usize) -> RomVal {
        RomVal { addr, bank: None, width, signed, scale, count }
    }

    /// T24: GUFB's profile has the addresses and bits of design §3.2, and its chain is the
    /// listing's (4267-42a0) in the same order with the same guards, compares and operands.
    #[test]
    fn profile_from_gufb_ledger_matches_the_listing() {
        use Width::{Byte, Word};
        let p = PhaseProfile::from_ledger(crate::library::tests::gufb()).unwrap();
        let k = 1.0 / 1024.0;
        assert_eq!((p.cranking, p.underspeed), (flag(0x00A1, 7), flag(0x00A1, 2)));
        assert_eq!(p.rpmx4, ram(0x00AE, Word, false, 0.25));
        assert_eq!(p.putmr, ram(0x0134, Word, false, k));
        assert_eq!(p.tkyon2, Some(rom(0x9482, Word, false, k, 1)));
        assert_eq!(p.tslpip, ram(0x013E, Word, false, k));
        assert_eq!(p.pump_timeout, rom(0x50F6, Word, false, k, 1));
        assert_eq!(p.pump, flag(0x0046, 7));
        assert_eq!(p.vpiptm, rom(0x8ED6, Word, false, k, 1));
        assert_eq!(p.ectcnt, Some(ram(0x0265, Byte, false, 1.0)));
        assert_eq!(p.apt, ram(0x00D0, Byte, true, 1.0));
        assert_eq!(p.wot, flag(0x0024, 0));
        assert_eq!((p.atmr1, p.atmr2), (ram(0x00C8, Byte, false, 1.0), ram(0x00C9, Byte, false, 1.0)));
        assert_eq!(p.tcstrt, ram(0x00AD, Byte, true, 2.0));
        assert_eq!((p.cthigh, p.ctlow), (rom(0x9E5E, Byte, true, 2.0, 1), rom(0x9E5F, Byte, true, 2.0, 1)));
        assert_eq!(p.cl_timers, rom(0x9A8C, Byte, false, 1.0, 5));
        assert_eq!((p.wrmego, p.chkair, p.olflg), (flag(0x00EF, 2), Some(flag(0x0025, 6)), flag(0x00EE, 2)));
        assert_eq!(p.closed, ClosedTest::Set(Bit::NonZero(ram(0x0210, Byte, false, 1.0))));
        assert_eq!(p.ego, Some(EgoGate { switches: ram(0x02A4, Byte, false, 1.0), need: rom(0x9A98, Byte, false, 1.0, 1) }));
        let (f, t) = p.after_start.as_ref().unwrap();
        assert_eq!((f.addr, t.addr), (0x8C90, 0x9C40));
        assert_eq!(p.iscflg, ram(0x0157, Byte, true, 1.0));
        assert_eq!(p.fmem.addr, 0x00C5);
        // The predicates (EEC-V V4b): the VIP bits of 0x002A, and A9L's no-PIP, stall and
        // throttle-region tests, as GUFB's ledger states them.
        let names: Vec<&str> = p.predicates.iter().map(|(n, ..)| *n).collect();
        assert_eq!(names, ["koeo", "koer", "no_pip", "no_pip", "stalling", "closed_throttle", "wide_open"]);
        assert_eq!(p.predicates[0].2, ChainTest::Need(Bit::Flag(flag(0x002A, 6))));
        assert_eq!(p.predicates[1].2, ChainTest::Need(Bit::Flag(flag(0x002A, 5))));
        assert_eq!((p.warm_up, p.kam_error), (flag(0x0025, 1), flag(0x0028, 7)));

        use OpenLoopReason::*;
        let b = |a, bit| Bit::Flag(flag(a, bit));
        let byte = |a| Operand::Ram(ram(a, Byte, false, 1.0));
        let want = vec![
            ChainItem { reason: LowLoad, guard: None, test: ChainTest::Need(b(0x00EE, 3)) },
            ChainItem { reason: Throttle, guard: None, test: ChainTest::Need(b(0x0029, 2)) },
            ChainItem { reason: WarmUp, guard: None, test: ChainTest::Need(b(0x00EF, 2)) },
            ChainItem { reason: Pips, guard: None, test: ChainTest::Cmp { a: byte(0x00B3), cmp: Cmp::Eq, b: Operand::Rom(rom(0x9AD1, Byte, false, 1.0, 1)) } },
            ChainItem { reason: Air, guard: None, test: ChainTest::Need(b(0x0025, 6)) },
            ChainItem { reason: Limiter, guard: None, test: ChainTest::Clear(b(0x00E7, 2)) },
            ChainItem { reason: Lugging, guard: None, test: ChainTest::Clear(b(0x00E9, 1)) },
            ChainItem {
                reason: ClosedThrottle,
                guard: Some(Guard::When(b(0x00D0, 0))),
                test: ChainTest::Cmp { a: byte(0x0144), cmp: Cmp::Le, b: Operand::Rom(rom(0x9048, Byte, false, 1.0, 1)) },
            },
            ChainItem {
                reason: Economy,
                guard: Some(Guard::When(b(0x00EC, 0))),
                test: ChainTest::Cmp { a: Operand::Rom(rom(0x8FDD, Byte, false, 1.0, 1)), cmp: Cmp::Eq, b: Operand::Const(0) },
            },
            ChainItem {
                reason: HighLoad,
                guard: Some(Guard::Unless(b(0x0029, 0))),
                test: ChainTest::Cmp { a: Operand::Ram(ram(0x014C, Byte, false, 0.125)), cmp: Cmp::Le, b: Operand::Rom(rom(0x9AA0, Byte, false, 0.125, 1)) },
            },
        ];
        assert_eq!(p.chain, want);
        // Every ledger reason name maps to a reason, and back.
        for n in crate::ledger::CHAIN_REASONS {
            assert_eq!(OpenLoopReason::parse(n).map(OpenLoopReason::name), Some(n));
        }
        assert_eq!(OpenLoopReason::parse("other"), Some(OpenLoopReason::Other));
        for ph in StartPhase::ALL {
            assert_eq!(StartPhase::parse(ph.name()), Some(ph));
        }
    }

    /// A synthetic image whose ROM holds the hand-built profile's calibration values.
    fn scratch_machine() -> Cpu {
        let mut image = vec![0xFFu8; 0x8000];
        image[..2].copy_from_slice(&[0x27, 0xFE]);
        let mut put = |addr: u16, bytes: &[u8]| {
            let o = (addr - 0x2000) as usize;
            image[o..o + bytes.len()].copy_from_slice(bytes);
        };
        put(0x3000, &113u16.to_le_bytes()); // tkyon2
        put(0x3002, &1024u16.to_le_bytes()); // pump timeout
        put(0x3004, &90u16.to_le_bytes()); // vpiptm
        put(0x3006, &[85, 28, 60, 100, 0, 0, 3]); // cthigh, ctlow, cl_timers
        put(0x3010, &1000u16.to_le_bytes()); // high-load limit A
        put(0x3012, &300u16.to_le_bytes()); // limit B
        put(0x3014, &200u16.to_le_bytes()); // limit C
        put(0x3016, &[4]); // pips needed
        machine_with_rom(&image).unwrap()
    }

    /// An ANY1-shaped profile on scratch RAM: no closed-loop flag (the open-loop flag decides),
    /// no EGO gate, no after-start curve, three high-load items on one timer each behind its own
    /// guard bit, and a `ge` PIP count.
    fn scratch_profile() -> PhaseProfile {
        use Width::{Byte, Word};
        let k = 1.0 / 1024.0;
        let timer = Operand::Ram(ram(0x0322, Word, false, 1.0));
        let limit = |a| Operand::Rom(rom(a, Word, false, 1.0, 1));
        let high = |guard_bit, l| ChainItem {
            reason: OpenLoopReason::HighLoad,
            guard: Some(Guard::When(Bit::Flag(flag(0x0320, guard_bit)))),
            test: ChainTest::Cmp { a: timer, cmp: Cmp::Le, b: limit(l) },
        };
        PhaseProfile {
            cranking: flag(0x0300, 7),
            underspeed: flag(0x0300, 2),
            rpmx4: ram(0x0302, Word, false, 0.25),
            putmr: ram(0x0304, Word, false, k),
            tkyon2: Some(rom(0x3000, Word, false, k, 1)),
            tslpip: ram(0x0306, Word, false, k),
            pump_timeout: rom(0x3002, Word, false, k, 1),
            pump: flag(0x0308, 7),
            vpiptm: rom(0x3004, Word, false, k, 1),
            ectcnt: Some(ram(0x030A, Byte, false, 1.0)),
            apt: ram(0x030B, Byte, true, 1.0),
            wot: flag(0x030C, 0),
            atmr1: ram(0x030D, Byte, false, 1.0),
            atmr2: ram(0x030E, Byte, false, 1.0),
            tcstrt: ram(0x030F, Byte, true, 2.0),
            cthigh: rom(0x3006, Byte, true, 2.0, 1),
            ctlow: rom(0x3007, Byte, true, 2.0, 1),
            cl_timers: rom(0x3008, Byte, false, 1.0, 5),
            wrmego: flag(0x0310, 2),
            chkair: Some(flag(0x0311, 6)),
            olflg: flag(0x0312, 2),
            closed: ClosedTest::NotOpen(flag(0x0312, 2)),
            ego: None,
            after_start: None,
            chain: vec![
                high(7, 0x3010),
                high(6, 0x3012),
                high(5, 0x3014),
                ChainItem { reason: OpenLoopReason::Pips, guard: None, test: ChainTest::Cmp { a: Operand::Ram(ram(0x0324, Byte, false, 1.0)), cmp: Cmp::Ge, b: Operand::Rom(rom(0x3016, Byte, false, 1.0, 1)) } },
                ChainItem { reason: OpenLoopReason::WarmUp, guard: None, test: ChainTest::Need(Bit::Flag(flag(0x0326, 0))) },
                ChainItem { reason: OpenLoopReason::Air, guard: None, test: ChainTest::Need(Bit::Flag(flag(0x0311, 6))) },
            ],
            iscflg: ram(0x0313, Byte, true, 1.0),
            // A9L's own predicates on these addresses (VIP_flags at 0x0314, b6 KOEO, b5 KOER).
            predicates: {
                let (rpmx4, tslpip, vpiptm, apt) = (Operand::Ram(ram(0x0302, Word, false, 0.25)), Operand::Ram(ram(0x0306, Word, false, k)), Operand::Rom(rom(0x3004, Word, false, k, 1)), Operand::Ram(ram(0x030B, Byte, true, 1.0)));
                let cmp = |a, c, b| ChainTest::Cmp { a, cmp: c, b };
                vec![
                    ("koeo", None, ChainTest::Need(Bit::Flag(flag(0x0314, 6)))),
                    ("koer", None, ChainTest::Need(Bit::Flag(flag(0x0314, 5)))),
                    ("no_pip", None, cmp(rpmx4, Cmp::Eq, Operand::Const(0))),
                    ("no_pip", None, cmp(tslpip, Cmp::Gt, vpiptm)),
                    ("stalling", None, cmp(tslpip, Cmp::Gt, vpiptm)),
                    ("closed_throttle", None, cmp(apt, Cmp::Lt, Operand::Const(0))),
                    ("wide_open", None, cmp(apt, Cmp::Gt, Operand::Const(0))),
                ]
            },
            fmem: ram(0x0315, Byte, false, 1.0),
            fmem_bits: Vec::new(),
            warm_up: flag(0x0316, 1),
            kam_error: flag(0x0316, 7),
        }
    }

    /// T25: the chain gives the first failing reason in ledger order (a guard-skipped item
    /// passes), ClosedLoop when the open-loop flag is clear, and WarmUp when the chain's warm_up
    /// item fails behind an earlier failing item.
    #[test]
    fn chain_reports_the_first_open_reason() {
        let mut cpu = scratch_machine();
        let p = scratch_profile();
        let power = ModulePower::new(None);
        let m = &mut cpu.bus.mem;
        m[0x0304..0x0306].copy_from_slice(&2000u16.to_le_bytes()); // Putmr past TKYON2
        m[0x0310] = 1 << 2; // the EGO latch (step 10) is set
        m[0x0311] = 1 << 6; // Chkair
        m[0x0324] = 4; // PIPs
        m[0x0326] = 1; // the chain's warm-up bit
        m[0x030D] = 80; // Atmr1
        let read = |cpu: &Cpu| read(Some(&p), cpu, &power, None);
        let r = read(&cpu);
        assert_eq!((r.phase, r.source, r.open_reason, r.region), (StartPhase::ClosedLoop, PhaseSource::Strategy, None, Some(Region::Part)));
        assert_eq!(r.closed_loop.as_ref().unwrap().ego_need, None);

        // The open-loop flag set while every item passes.
        cpu.bus.mem[0x0312] = 1 << 2;
        let r = read(&cpu);
        assert_eq!((r.phase, r.open_reason), (StartPhase::OpenLoop, Some(OpenLoopReason::Other)));

        // The timer at 500: item 0 (limit 1000) passes; item 1 (limit 300) fails while its guard
        // is set, and is skipped while it is clear; then item 2 (limit 200) fails.
        cpu.bus.mem[0x0322..0x0324].copy_from_slice(&500u16.to_le_bytes());
        cpu.bus.mem[0x0320] = 0b1100_0000;
        let r = read(&cpu);
        assert_eq!((r.phase, r.open_reason, r.open_operands), (StartPhase::OpenLoop, Some(OpenLoopReason::HighLoad), Some((500.0, 300.0))));
        cpu.bus.mem[0x0320] = 0b1000_0000;
        assert_eq!(read(&cpu).open_reason, Some(OpenLoopReason::Other), "guards skip items 1 and 2");
        cpu.bus.mem[0x0320] = 0b1010_0000;
        let r = read(&cpu);
        assert_eq!((r.open_reason, r.open_operands), (Some(OpenLoopReason::HighLoad), Some((500.0, 200.0))));
        let gate = r.closed_loop.unwrap();
        assert_eq!(gate.chain.iter().map(|c| c.1).collect::<Vec<_>>(), [true, true, false, true, true, true]);
        // The open-loop flag clear while an item fails (a sample inside the strategy's pass,
        // between its clear and its set): still open loop, with that item's reason.
        cpu.bus.mem[0x0312] = 0;
        assert_eq!(read(&cpu).phase, StartPhase::OpenLoop);
        cpu.bus.mem[0x0312] = 1 << 2;
        cpu.bus.mem[0x0320] = 0;

        // `ge`: 5 PIPs pass, 3 fail.
        cpu.bus.mem[0x0324] = 5;
        assert_eq!(read(&cpu).open_reason, Some(OpenLoopReason::Other));
        cpu.bus.mem[0x0324] = 3;
        let r = read(&cpu);
        assert_eq!((r.phase, r.open_reason, r.open_operands), (StartPhase::OpenLoop, Some(OpenLoopReason::Pips), Some((3.0, 4.0))));

        // The chain's warm-up item fails behind the failing PIP item: WarmUp, and the reason is
        // still the first failing item.
        cpu.bus.mem[0x0326] = 0;
        let r = read(&cpu);
        assert_eq!((r.phase, r.open_reason), (StartPhase::WarmUp, Some(OpenLoopReason::Pips)));
        // The EGO latch unset is warm-up whatever the chain says (step 10).
        cpu.bus.mem[0x0326] = 1;
        cpu.bus.mem[0x0324] = 4;
        cpu.bus.mem[0x0310] = 0;
        assert_eq!(read(&cpu).phase, StartPhase::WarmUp);
        cpu.bus.mem[0x0310] = 1 << 2;

        // The earlier steps: stalling, underspeed, crank, clear flood, prime, key-on, power-up,
        // self-test.
        cpu.bus.mem[0x0306..0x0308].copy_from_slice(&100u16.to_le_bytes());
        assert_eq!(read(&cpu).phase, StartPhase::Stalling);
        cpu.bus.mem[0x0300] = 1 << 2;
        assert_eq!(read(&cpu).phase, StartPhase::Underspeed);
        cpu.bus.mem[0x0300] = 1 << 7 | 1 << 2;
        cpu.bus.mem[0x0302] = 4;
        cpu.bus.mem[0x0306..0x0308].copy_from_slice(&10u16.to_le_bytes());
        let r = read(&cpu);
        assert_eq!((r.phase, r.region), (StartPhase::Crank, None));
        cpu.bus.mem[0x030C] = 1;
        assert_eq!(read(&cpu).phase, StartPhase::ClearFlood);
        // Rpmx4 non-zero with no PIP inside the PIP timeout (its reset value at key-on): no crank.
        cpu.bus.mem[0x0306..0x0308].copy_from_slice(&100u16.to_le_bytes());
        cpu.bus.mem[0x0308] = 1 << 7;
        cpu.bus.mem[0x0304..0x0306].copy_from_slice(&500u16.to_le_bytes());
        assert_eq!(read(&cpu).phase, StartPhase::Prime);
        cpu.bus.mem[0x0302] = 0;
        let r = read(&cpu);
        assert_eq!(r.phase, StartPhase::Prime);
        assert!((r.prime_left_s.unwrap() - (1024.0 - 100.0) / 1024.0).abs() < 1e-9);
        cpu.bus.mem[0x0304..0x0306].copy_from_slice(&1100u16.to_le_bytes());
        assert_eq!(read(&cpu).phase, StartPhase::KeyOn, "past the prime the pump runs on from PIPs");
        cpu.bus.mem[0x0304..0x0306].copy_from_slice(&100u16.to_le_bytes());
        assert_eq!(read(&cpu).phase, StartPhase::PowerUp);
        cpu.bus.mem[0x0314] = 1 << 6;
        assert_eq!(read(&cpu).phase, StartPhase::SelfTestKoeo);
        cpu.bus.mem[0x0314] = 1 << 5;
        assert_eq!(read(&cpu).phase, StartPhase::SelfTestKoer);
    }

    /// `after_start` predicates decide after-start when the profile has them (a strategy whose
    /// after-start path ends on flags, with a table that has no all-zero row): after-start while
    /// any item holds, warm-up once none does; closed loop still comes first. Without items, no
    /// table, no after-start (the scratch profile has no curve).
    #[test]
    fn after_start_predicates_decide_after_start() {
        let mut cpu = scratch_machine();
        let mut p = scratch_profile();
        let power = ModulePower::new(None);
        let m = &mut cpu.bus.mem;
        m[0x0304..0x0306].copy_from_slice(&2000u16.to_le_bytes()); // Putmr past TKYON2
        m[0x0311] = 1 << 6;
        m[0x0324] = 4;
        m[0x0326] = 1;
        m[0x0312] = 1 << 2; // open loop
        m[0x0310] = 0; // the warm-up latch unset
        assert_eq!(read(Some(&p), &cpu, &power, None).phase, StartPhase::WarmUp, "no items, no curve: warm-up");
        // Two items: the after-start path runs while either flag is clear (RUTH 9:7972-9:7978).
        p.predicates.push(("after_start", None, ChainTest::Clear(Bit::Flag(flag(0x0310, 2)))));
        p.predicates.push(("after_start", None, ChainTest::Clear(Bit::Flag(flag(0x0317, 2)))));
        let r = read(Some(&p), &cpu, &power, None);
        assert_eq!((r.phase, r.after_start_left_s), (StartPhase::AfterStart, None));
        cpu.bus.mem[0x0310] = 1 << 2;
        assert_eq!(read(Some(&p), &cpu, &power, None).phase, StartPhase::AfterStart, "the second flag still clear");
        cpu.bus.mem[0x0317] = 1 << 2;
        assert_eq!(read(Some(&p), &cpu, &power, None).phase, StartPhase::OpenLoop, "both set: the path is over");
        cpu.bus.mem[0x0317] = 0;
        cpu.bus.mem[0x0312] = 0;
        assert_eq!(read(Some(&p), &cpu, &power, None).phase, StartPhase::ClosedLoop, "closed loop comes first");
    }

    /// The warm-up band follows Check_Timers: hot tests Atmr1 alone, mid and cold Atmr1 and
    /// Atmr2.
    #[test]
    fn warm_up_band_follows_check_timers() {
        let mut cpu = scratch_machine();
        let p = scratch_profile();
        let gate = |cpu: &mut Cpu, tcstrt: i8, a1: u8, a2: u8| {
            cpu.bus.mem[0x030F] = tcstrt as u8;
            cpu.bus.mem[0x030D] = a1;
            cpu.bus.mem[0x030E] = a2;
            let g = p.gate(cpu);
            (g.band, g.atmr1_need, g.atmr2_need, g.timers_met)
        };
        assert_eq!(gate(&mut cpu, 85, 60, 0), (TempBand::Hot, 60.0, None, true));
        assert_eq!(gate(&mut cpu, 85, 59, 0), (TempBand::Hot, 60.0, None, false));
        assert_eq!(gate(&mut cpu, 84, 100, 0), (TempBand::Mid, 100.0, Some(0.0), true));
        assert_eq!(gate(&mut cpu, 29, 99, 0), (TempBand::Mid, 100.0, Some(0.0), false));
        assert_eq!(gate(&mut cpu, 28, 0, 3), (TempBand::Cold, 0.0, Some(3.0), true));
        assert_eq!(gate(&mut cpu, -10, 70, 2), (TempBand::Cold, 0.0, Some(3.0), false));
    }

    /// T18a: with no phase profile and no plant the phase comes from power alone.
    #[test]
    fn no_profile_falls_back() {
        let mut cpu = scratch_machine();
        let mut power = ModulePower::new(Some((0x0700..=0x07FF).into()));
        let r = read(None, &cpu, &power, None);
        assert_eq!((r.phase, r.source, r.module_on), (StartPhase::KeyOn, PhaseSource::PowerOnly, true));
        assert_eq!((r.region, r.open_reason, r.closed_loop.is_none()), (None, None, true));
        apply_key(&mut power, None, &mut cpu, &KeyCommand { position: KeyPosition::Off, release: Release::None }).unwrap();
        let r = read(None, &cpu, &power, None);
        assert_eq!((r.phase, r.source, r.key, r.module_on), (StartPhase::Unpowered, PhaseSource::PowerOnly, KeyPosition::Off, false));
    }

    /// The ledger text with `from` replaced once, as a `'static` ledger.
    fn edited(from: &str, to: &str) -> std::sync::Arc<StrategyLedger> {
        let (t, sig) = crate::library::tests::gufb_files();
        assert_eq!(t.matches(from).count(), 1, "{from:?}");
        let l = StrategyLedger::parse(&t.replacen(from, to, 1), "test", &sig).unwrap_or_else(|r| panic!("{r}"));
        std::sync::Arc::new(l)
    }

    /// T38: `from_ledger` names the role or chain item it cannot resolve.
    #[test]
    fn from_ledger_names_what_it_cannot_resolve() {
        let e = PhaseProfile::from_ledger(&edited("tkyon2        = \"scalar.tkyon2\"", "tkyon2        = \"scalar.stoich\"")).unwrap_err();
        assert!(e.contains("phase.tkyon2") && e.contains("scalar.stoich") && e.contains("no addr"), "{e}");
        let e = PhaseProfile::from_ledger(&edited("a = \"ram.ppctr\"", "a = \"ram.pw_total\"")).unwrap_err();
        assert!(e.contains("phase.chain[3].a") && e.contains("ram.pw_total") && e.contains("sum"), "{e}");
        let e = PhaseProfile::from_ledger(&edited("b = \"scalar.pipnum\"", "b = \"ram.apt\"")).unwrap_err();
        assert!(e.contains("phase.chain[3]") && e.contains("sign"), "{e}");
        let e = PhaseProfile::from_ledger(&edited("rpmx4         = \"ram.rpmx4\"", "rpmx4         = \"ram.cranking\"")).unwrap_err();
        assert!(e.contains("phase.rpmx4") && e.contains("a bit, not a value"), "{e}");
        let e = PhaseProfile::from_ledger(&edited("\"engine\", \"phase\"]", "\"engine\"]")).unwrap_err();
        assert!(e.contains("no phase profile"), "{e}");
    }

    /// The tracker samples on the absolute grid, keeps changes only, and is bounded.
    #[test]
    fn tracker_samples_on_the_absolute_grid() {
        let mut t = PhaseTracker::default();
        let power = ModulePower::new(None);
        let r = |phase| PhaseReadout::empty(phase, PhaseSource::PowerOnly, &power);
        assert!(t.due(0));
        t.sample(7_300, &r(StartPhase::KeyOn));
        assert!(!t.due(9_999) && t.due(10_000), "the next grid point, not 7,300 + STRIDE");
        t.sample(10_040, &r(StartPhase::KeyOn));
        assert_eq!((t.history.len(), t.since), (1, 7_300));
        t.sample(15_000, &r(StartPhase::Crank));
        assert_eq!((t.current, t.since), (Some(StartPhase::Crank), 15_000));
        assert_eq!(t.since_state(10_000).collect::<Vec<_>>(), [&(15_000, StartPhase::Crank)]);
        for i in 0..2 * HISTORY_LIMIT as u64 {
            t.sample(20_000 + i * PhaseTracker::STRIDE, &r(if i % 2 == 0 { StartPhase::KeyOn } else { StartPhase::Crank }));
        }
        assert_eq!(t.history.len(), HISTORY_LIMIT);
    }

    /// A reading out of closed loop on one or two samples alone (a flag cleared and set again
    /// inside one pass) is no change; three in a row are, or one followed by another phase that
    /// is not closed loop, at the first sample's state.
    #[test]
    fn one_sample_out_of_closed_loop_is_no_change() {
        use StartPhase::*;
        let mut t = PhaseTracker::default();
        let power = ModulePower::new(None);
        let r = |phase| PhaseReadout::empty(phase, PhaseSource::PowerOnly, &power);
        let step = PhaseTracker::STRIDE;
        for (i, p) in [WarmUp, ClosedLoop, WarmUp, ClosedLoop, OpenLoop, OpenLoop, Stalling].into_iter().enumerate() {
            t.sample(i as u64 * step, &r(p));
        }
        assert_eq!(t.history.iter().copied().collect::<Vec<_>>(), [(0, WarmUp), (step, ClosedLoop), (4 * step, OpenLoop), (6 * step, Stalling)]);
        let mut t = PhaseTracker::default();
        for (i, p) in [ClosedLoop, Unpowered, KeyOn].into_iter().enumerate() {
            t.sample(i as u64 * step, &r(p));
        }
        assert_eq!(t.history.iter().copied().collect::<Vec<_>>(), [(0, ClosedLoop), (step, Unpowered), (2 * step, KeyOn)]);
        // T4J1's Wrmego window (0x8805-0x8812) on two samples, then a change that holds.
        let mut t = PhaseTracker::default();
        for (i, p) in [ClosedLoop, AfterStart, AfterStart, ClosedLoop, OpenLoop, OpenLoop, OpenLoop].into_iter().enumerate() {
            t.sample(i as u64 * step, &r(p));
        }
        assert_eq!(t.history.iter().copied().collect::<Vec<_>>(), [(0, ClosedLoop), (4 * step, OpenLoop)]);
        // ANY1's pass that closes the loop (Wrmego at 0x7215 before R98.2 at 0x7323): open loop
        // on one sample on the way in is no change; held three samples, or followed by another
        // phase, it is, at its first sample's state.
        let mut t = PhaseTracker::default();
        for (i, p) in [WarmUp, OpenLoop, ClosedLoop, ClosedLoop].into_iter().enumerate() {
            t.sample(i as u64 * step, &r(p));
        }
        assert_eq!(t.history.iter().copied().collect::<Vec<_>>(), [(0, WarmUp), (2 * step, ClosedLoop)]);
        let mut t = PhaseTracker::default();
        for (i, p) in [WarmUp, OpenLoop, OpenLoop, OpenLoop, ClosedLoop, OpenLoop, WarmUp].into_iter().enumerate() {
            t.sample(i as u64 * step, &r(p));
        }
        assert_eq!(t.history.iter().copied().collect::<Vec<_>>(), [(0, WarmUp), (step, OpenLoop), (4 * step, ClosedLoop), (5 * step, OpenLoop), (6 * step, WarmUp)]);
    }

    /// Through the run slot: the history is the same however the run is sliced, and records the
    /// off edge as Unpowered.
    #[test]
    fn slot_samples_do_not_depend_on_slicing() {
        let run = |slices: usize| {
            let mut cpu = scratch_machine();
            let mut power = ModulePower::new(Some((0x0700..=0x07FF).into()));
            let mut tracker = PhaseTracker::default();
            let mut s = Sampler { tracker: &mut tracker, profile: None };
            for i in 0..slices {
                if i == slices / 2 {
                    apply_key(&mut power, None, &mut cpu, &KeyCommand { position: KeyPosition::Off, release: Release::None }).unwrap();
                }
                run_seconds_sampled(&mut cpu, &mut Static, &mut power, Some(&mut s), 0.02 / slices as f64);
            }
            tracker
        };
        let (one, many) = (run(2), run(20));
        assert_eq!(one.history, many.history);
        assert_eq!(one.history.iter().map(|h| h.1).collect::<Vec<_>>(), [StartPhase::KeyOn, StartPhase::Unpowered]);
    }

    /// GUFB has a closed-loop flag (`ClosedTest::Set`): its dashboard reading is that flag alone,
    /// never the chain rule of an open-loop-flag strategy (EDIS E4 branch review).
    #[test]
    fn gufb_dashboard_closed_loop_is_its_flag() {
        let l = crate::library::tests::gufb();
        let p = PhaseProfile::from_ledger(l).unwrap();
        assert!(matches!(p.closed, ClosedTest::Set(_)));
        let cpu = machine_with_rom(&[0xFF; 0x8000]).unwrap();
        assert_eq!(p.dashboard_closed_loop(l.profile.dashboard.as_ref().unwrap(), &cpu), None);
    }
}
