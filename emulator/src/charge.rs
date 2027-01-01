//! Four-stroke cylinder air from a controller's completed charge publications.
//! An estimate is not a firing event. Neither the reference word nor the meter
//! integral is substituted when the strategy has not yet supplied a valid fill.

use crate::addr::Addr;
use crate::cpu::Cpu;
use crate::identity::{CalibrationId, Identity, StrategyKey};
use crate::toml::{parse_toml, Value};
use std::fmt;
use std::sync::Arc;

mod cell;
mod feedback;
mod shaft;
pub use cell::{ChargeCycle, CycleStatus};
pub use shaft::{ChargeSector, CompletedSector, ShaftReading, ShaftStatus, SECTOR_HISTORY};

pub const MAX_PROFILE_BYTES: usize = 16384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChargeError {
    Field(String),
    Syntax(String),
    Mismatch(&'static str),
}

impl fmt::Display for ChargeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(k) => write!(f, "invalid, missing or unknown charge field: {k}"),
            Self::Syntax(s) => write!(f, "charge profile: {s}"),
            Self::Mismatch(s) => write!(f, "charge profile does not match {s}"),
        }
    }
}
impl std::error::Error for ChargeError {}

#[derive(Clone, Debug)]
struct Source {
    name: String,
    word: u16,
    flag: Option<(u16, u8)>,
    site: Option<(Addr, u16)>,
}

/// Only configured sources need an instruction hook. Keep history in
/// the bound plant, never in the profile shared across saved states.
#[derive(Clone, Debug)]
struct SourceClock {
    source: usize,
    writer: Addr,
    next_pc: u16,
    observed: Option<(u64, u16)>,
}

/// A straight-line load of the selected word followed by a store elsewhere.
#[derive(Clone, Copy, Debug)]
struct CopySite {
    reader: Addr,
    writer: Addr,
    next_pc: u16,
    word: u16,
}

/// One specific export. Addresses are physical RAM or explicit CPU bank:ROM.
#[derive(Clone, Debug)]
pub struct ChargeProfile {
    pub name: String,
    pub src: String,
    pub litres: f64,
    pub cylinders: u8,
    pub valves_per_cylinder: u8,
    strategy: StrategyKey,
    calibration: CalibrationId,
    clock: u64,
    count_at: Addr,
    divisor: Addr,
    writer: Addr,
    next_pc: u16,
    selected: u16,
    speed: u16,
    speed_sites: Vec<(Addr, u16)>,
    speed_scale: u16,
    counts_per_lb: u32,
    sources: Vec<Source>,
    copy: Option<CopySite>,
}

fn field(key: &str) -> ChargeError {
    ChargeError::Field(key.into())
}

fn ram(s: &str, word: bool) -> Option<u16> {
    let a = Addr::parse(s).ok()?;
    (a.bank.is_none() && (0x24..0x2000).contains(&a.addr) && (!word || a.addr & 1 == 0)).then_some(a.addr)
}

impl ChargeProfile {
    pub fn parse(text: &str) -> Result<Self, ChargeError> {
        if text.len() > MAX_PROFILE_BYTES {
            return Err(field("size"));
        }
        let t = parse_toml(text).map_err(|e| ChargeError::Syntax(e.to_string()))?;
        let keys = ["name", "src", "litres", "cylinders", "valves_per_cylinder", "strategy", "calibration",
            "states_per_second", "count_at", "divisor", "writer", "next_pc", "selected", "speed",
            "speed_counts_per_rpm", "speed_writer", "speed_next_pc", "speed_writers", "counts_per_lb", "sources", "copy"];
        for entry in &t.entries {
            if !keys.contains(&entry.key.as_str()) {
                return Err(field(&entry.key));
            }
        }
        let string = |k| t.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(|| field(k));
        let number = |k, max| t.get(k).and_then(Value::as_int).filter(|n| (1..=max).contains(n)).ok_or_else(|| field(k));
        let rom = |k| Addr::parse(string(k)?).ok().filter(|a| a.bank.is_some() && a.addr >= 0x2000).ok_or_else(|| field(k));
        let word = |k| ram(string(k)?, true).ok_or_else(|| field(k));
        let writer = rom("writer")?;
        let next = rom("next_pc")?;
        if writer.bank != next.bank || !matches!(next.addr.checked_sub(writer.addr), Some(1..=7)) {
            return Err(field("next_pc"));
        }
        // A strategy may compute speed in one routine and clear it in
        // another. Keep an exact pre-PC and fall-through pair for each.
        let mut speed_sites = Vec::new();
        let mut add_speed = |at: Addr, end: Addr, key: &str| {
            if at == writer || at.bank.is_none() || at.addr < 0x2000 || at.bank != end.bank
                || !matches!(end.addr.checked_sub(at.addr), Some(1..=7))
                || speed_sites.iter().any(|&(other, _)| other == at)
            {
                return Err(field(key));
            }
            speed_sites.push((at, end.addr));
            Ok(())
        };
        let single = t.get("speed_writer").is_some() || t.get("speed_next_pc").is_some();
        if let Some(list) = t.get("speed_writers") {
            let Value::Array(rows) = list else { return Err(field("speed_writers")) };
            if single || !(1..=8).contains(&rows.len()) { return Err(field("speed_writers")) }
            for (i, row) in rows.iter().enumerate() {
                let key = format!("speed_writers[{i}]");
                let Value::Table(r) = row else { return Err(field(&key)) };
                if r.entries.len() != 2 { return Err(field(&key)) }
                let addr = |k| r.get(k).and_then(Value::as_str).and_then(|v| Addr::parse(v).ok()).ok_or_else(|| field(&key));
                add_speed(addr("writer")?, addr("next_pc")?, &key)?;
            }
        } else if single {
            add_speed(rom("speed_writer")?, rom("speed_next_pc")?, "speed_next_pc")?;
        }
        let divisor = rom("divisor")?;
        if divisor.addr & 1 != 0 {
            return Err(field("divisor"));
        }
        let Some(Value::Array(rows)) = t.get("sources") else { return Err(field("sources")) };
        if !(1..=16).contains(&rows.len()) {
            return Err(field("sources"));
        }
        let mut sources = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let bad = || field(&format!("sources[{index}]"));
            let Value::Table(r) = row else { return Err(bad()) };
            let name = r.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(bad)?;
            let word = r.get("word").and_then(Value::as_str).and_then(|s| ram(s, true)).ok_or_else(bad)?;
            let site = if r.get("writer").is_some() || r.get("next_pc").is_some() {
                let addr = |k| r.get(k).and_then(Value::as_str).and_then(|v| Addr::parse(v).ok()).ok_or_else(bad);
                let at = addr("writer")?;
                let end = addr("next_pc")?;
                if at.bank.is_none() || at.addr < 0x2000 || at.bank != end.bank
                    || !matches!(end.addr.checked_sub(at.addr), Some(1..=7))
                    || at == writer || speed_sites.iter().any(|&(other, _)| other == at)
                    || sources.iter().any(|s: &Source| s.site.is_some_and(|(other, _)| other == at))
                {
                    return Err(bad());
                }
                Some((at, end.addr))
            } else { None };
            let fields = if site.is_some() { 4 } else { 2 };
            let flag = if index + 1 == rows.len() && r.entries.len() == fields {
                None
            } else {
                if r.entries.len() != fields + 2 { return Err(bad()) }
                let addr = r.get("flag").and_then(Value::as_str).and_then(|s| ram(s, false)).ok_or_else(bad)?;
                let bit = r.get("bit").and_then(Value::as_int).filter(|b| (0..8).contains(b)).ok_or_else(bad)?;
                Some((addr, 1 << bit))
            };
            if sources.iter().any(|s: &Source| s.name == name || s.flag == flag) { return Err(bad()) }
            sources.push(Source { name: name.into(), word, flag, site });
        }
        let selected = word("selected")?;
        let speed = word("speed")?;
        let copy = if let Some(entry) = t.get("copy") {
            let Value::Table(row) = entry else { return Err(field("copy")) };
            let addr = |k| row.get(k).and_then(Value::as_str).and_then(|v| Addr::parse(v).ok())
                .filter(|a| a.bank.is_some() && a.addr >= 0x2000).ok_or_else(|| field("copy"));
            let read = addr("reader")?;
            let write = addr("writer")?;
            let end = addr("next_pc")?;
            let dest = row.get("word").and_then(Value::as_str).and_then(|s| ram(s, true)).ok_or_else(|| field("copy.word"))?;
            let overlaps = |a: Addr, next: u16| a.bank == read.bank && a.addr < end.addr && next > read.addr;
            if row.entries.len() != 4 || read.bank != write.bank || write.bank != end.bank
                || !matches!(write.addr.checked_sub(read.addr), Some(1..=7))
                || !matches!(end.addr.checked_sub(write.addr), Some(1..=7))
                || dest == selected || dest == speed || overlaps(writer, next.addr)
                || speed_sites.iter().any(|&(a, n)| overlaps(a, n))
                || sources.iter().any(|s| s.word == dest || s.site.is_some_and(|(a, n)| overlaps(a, n))) {
                return Err(field("copy"));
            }
            Some(CopySite { reader: read, writer: write, next_pc: end.addr, word: dest })
        } else { None };
        Ok(Self {
            name: string("name")?.into(), src: string("src")?.into(),
            litres: t.get("litres").and_then(Value::as_f64).filter(|n| *n > 0.0 && n.is_finite()).ok_or_else(|| field("litres"))?,
            cylinders: number("cylinders", 255)? as u8,
            valves_per_cylinder: number("valves_per_cylinder", 255)? as u8,
            strategy: string("strategy")?.parse().map_err(|_| field("strategy"))?,
            calibration: string("calibration")?.parse().map_err(|_| field("calibration"))?,
            clock: number("states_per_second", u32::MAX as i64)? as u64,
            count_at: rom("count_at")?, divisor, writer, next_pc: next.addr,
            selected, speed, speed_sites, copy,
            speed_scale: number("speed_counts_per_rpm", 65535)? as u16,
            counts_per_lb: number("counts_per_lb", u32::MAX as i64)? as u32,
            sources,
        })
    }

    fn reference(&self, cpu: &Cpu) -> u16 {
        u16::from_le_bytes([cpu.bus.peek_at(self.divisor), cpu.bus.peek_at(self.divisor.offset(1))])
    }

    pub fn bind(self, cpu: &Cpu, id: &Identity) -> Result<ChargePlant, ChargeError> {
        use ChargeError::Mismatch;
        if self.strategy != id.key() || self.calibration != id.calibration { return Err(Mismatch("image identity")) }
        if self.clock != cpu.states_per_second() { return Err(Mismatch("machine clock")) }
        let image = cpu.bus.image.as_ref().ok_or(Mismatch("image layout"))?;
        for (a, len) in [(self.writer, (self.next_pc - self.writer.addr) as usize), (self.count_at, 1), (self.divisor, 2)] {
            if !image.slots.iter().any(|s| s.bank == a.bank && s.holds(a.addr, len)) { return Err(Mismatch("mapped banks")) }
        }
        for &(a, next) in &self.speed_sites {
            if !image.slots.iter().any(|s| s.bank == a.bank && s.holds(a.addr, (next - a.addr) as usize)) {
                return Err(Mismatch("mapped speed writer"));
            }
        }
        let mut source_clocks = Vec::new();
        for (source, s) in self.sources.iter().enumerate() {
            let Some((writer, next_pc)) = s.site else { continue };
            let len = usize::from(next_pc - writer.addr);
            if !image.slots.iter().any(|b| b.bank == writer.bank && b.holds(writer.addr, len)) {
                return Err(Mismatch("mapped source writer"));
            }
            source_clocks.push(SourceClock { source, writer, next_pc, observed: None });
        }
        if let Some(site) = self.copy {
            let len = usize::from(site.next_pc - site.reader.addr);
            if !image.slots.iter().any(|b| b.bank == site.reader.bank && b.holds(site.reader.addr, len)) {
                return Err(Mismatch("mapped copy sites"));
            }
        }
        if cpu.bus.peek_at(self.count_at) != self.cylinders { return Err(Mismatch("cylinder count")) }
        if self.reference(cpu) == 0 { return Err(Mismatch("nonzero reference")) }
        Ok(ChargePlant { profile: Arc::new(self), last: None, publications: 0, rejected: 0,
            engine: None, rotor: None, feedback: None, speed_update: None, source_clocks,
            pending_copy: None, saved_copy: None })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedUpdate {
    pub writer: Addr,
    pub states: u64,
    pub raw: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Publication { Speed { writer: Addr, next_pc: u16 }, Source(usize), Fill, ReadCopy, StoreCopy }

/// One confirmed transfer, not an extra fill. Boot copies need not have
/// any corresponding foreground publication.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargeCopy {
    pub read_states: u64,
    pub states: u64,
    pub raw: u16,
    pub fill: Option<Fill>,
}

/// Last accepted foreground estimate. Flow is the equivalent steady speed
/// demand, not the upstream meter or the delayed background flow word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub states: u64,
    pub raw: u16,
    pub reference: u16,
    pub load_q15: u16,
    pub saturated: bool,
    pub speed_raw: u16,
    /// Last observed completion of the declared speed writer as of this
    /// fill, if the word still matched. Not the sensor capture time.
    pub speed_states: Option<u64>,
    /// Captured at the same time as speed_states, not the current writer.
    pub speed_writer: Option<Addr>,
    /// Last matching completion of the selected candidate, not the final
    /// fill store. Neither time necessarily dates the physical measurement.
    pub source_states: Option<u64>,
    pub source_writer: Option<Addr>,
    pub rpm: f64,
    pub grams: f64,
    pub cyl_air_kgh: f64,
    source: usize,
}

impl Fill {
    /// Age of the speed observation paired with this fill, not the newest
    /// independent writer. Pass self.states for the publication-time age.
    pub fn speed_age_at(&self, states: u64) -> Option<u64> {
        states.checked_sub(self.speed_states?)
    }

    pub fn source_age_at(&self, states: u64) -> Option<u64> {
        states.checked_sub(self.source_states?)
    }
}

#[derive(Clone, Debug)]
pub struct ChargePlant {
    profile: Arc<ChargeProfile>,
    engine: Option<Arc<cell::Cell>>,
    rotor: Option<shaft::Rotor>,
    feedback: Option<feedback::Link>,
    speed_update: Option<SpeedUpdate>,
    source_clocks: Vec<SourceClock>,
    pending_copy: Option<(u64, u16, Option<Fill>)>,
    saved_copy: Option<ChargeCopy>,
    last: Option<Fill>,
    publications: u64,
    rejected: u64,
}

impl ChargePlant {
    pub fn profile(&self) -> &ChargeProfile { &self.profile }
    pub fn fill(&self) -> Option<Fill> { self.last }
    pub fn saved_copy(&self) -> Option<ChargeCopy> { self.saved_copy }
    pub fn speed_update(&self) -> Option<SpeedUpdate> { self.speed_update }
    pub fn max_age_states(&self) -> Option<u64> { self.engine.as_ref().map(|c| c.max_age) }
    pub fn max_speed_age_states(&self) -> Option<u64> { self.engine.as_ref()?.max_speed_age }
    pub fn source(&self) -> Option<&str> { self.last.map(|f| self.profile.sources[f.source].name.as_str()) }
    pub fn publications(&self) -> u64 { self.publications }
    pub fn rejected(&self) -> u64 { self.rejected }

    pub(crate) fn restart(&mut self) {
        self.rotor = None;
        self.last = None;
        self.pending_copy = None;
        self.saved_copy = None;
        self.speed_update = None;
        for clock in &mut self.source_clocks { clock.observed = None; }
        self.publications = 0;
        self.rejected = 0;
    }

    #[inline]
    pub(crate) fn observation_at(&self, cpu: &Cpu) -> Option<Publication> {
        let matches = |a: Addr| cpu.pc == a.addr && Some(cpu.fetch_bank()) == a.bank;
        if matches(self.profile.writer) { return Some(Publication::Fill) }
        if let Some(c) = self.profile.copy {
            if matches(c.reader) { return Some(Publication::ReadCopy) }
            if matches(c.writer) { return Some(Publication::StoreCopy) }
        }
        self.profile.speed_sites.iter().find(|(a, _)| matches(*a))
            .map(|&(writer, next_pc)| Publication::Speed { writer, next_pc })
            .or_else(|| self.source_clocks.iter().position(|s| matches(s.writer)).map(Publication::Source))
    }

    pub(crate) fn copy_read(&mut self, cpu: &Cpu) {
        let Some(c) = self.profile.copy else { return };
        self.pending_copy = (cpu.pc == c.writer.addr && Some(cpu.fetch_bank()) == c.writer.bank).then(|| {
            let a = self.profile.selected;
            let raw = u16::from_le_bytes([cpu.bus.peek65(0, a), cpu.bus.peek65(0, a + 1)]);
            (cpu.states, raw, self.last.filter(|f| f.raw == raw && f.states <= cpu.states))
        });
    }

    pub(crate) fn copy_written(&mut self, cpu: &Cpu) {
        // An intervening foreground store, even of the same word, must
        // not redate the pending read. Never join across a missing read.
        let Some(c) = self.profile.copy else { return };
        self.saved_copy = self.pending_copy.take().and_then(|(read_states, raw, fill)| {
            let stored = u16::from_le_bytes([cpu.bus.peek65(0, c.word), cpu.bus.peek65(0, c.word + 1)]);
            (cpu.pc == c.next_pc && Some(cpu.fetch_bank()) == c.writer.bank
                && stored == raw && cpu.states > read_states)
                .then_some(ChargeCopy { read_states, states: cpu.states, raw, fill })
        });
    }

    pub(crate) fn source_written(&mut self, cpu: &Cpu, index: usize) {
        let clock = &mut self.source_clocks[index];
        let a = self.profile.sources[clock.source].word;
        clock.observed = (cpu.pc == clock.next_pc && clock.writer.bank == Some(cpu.fetch_bank())).then(|| {
            let raw = u16::from_le_bytes([cpu.bus.peek65(0, a), cpu.bus.peek65(0, a + 1)]);
            (cpu.states, raw)
        });
    }

    pub(crate) fn speed_written(&mut self, cpu: &Cpu, writer: Addr, next_pc: u16) {
        let p = &self.profile;
        self.speed_update = (next_pc == cpu.pc && writer.bank == Some(cpu.fetch_bank())).then(|| SpeedUpdate {
            writer, states: cpu.states,
            raw: u16::from_le_bytes([cpu.bus.peek65(0, p.speed), cpu.bus.peek65(0, p.speed + 1)]),
        });
    }

    /// Called only after a successful instruction at the declared writer.
    pub(crate) fn published(&mut self, cpu: &Cpu) {
        // Advance with the previous signal first. A store cannot change the
        // charge already latched by a cylinder, even at a coincident edge.
        self.advance_shaft(cpu.states);
        let p = &self.profile;
        self.publications += 1;
        let byte = |a| cpu.bus.peek65(0, a); // common area below 0x2000
        let word = |a: u16| u16::from_le_bytes([byte(a), byte(a + 1)]);
        // A partially traced selector may have no default. Select by
        // flags first: equal source words do not establish provenance.
        let selected = p.sources.iter().position(|s| s.flag.is_none_or(|(a, mask)| byte(a) & mask != 0));
        let raw = word(p.selected);
        let reference = p.reference(cpu);
        let Some(source) = selected.filter(|&i| {
            cpu.pc == p.next_pc && Some(cpu.fetch_bank()) == p.writer.bank && raw == word(p.sources[i].word)
                && reference != 0 && cpu.bus.peek_at(p.count_at) == p.cylinders
        }) else {
            self.rejected += 1;
            self.last = None;
            self.shaft_signal();
            return;
        };
        let speed_raw = word(p.speed);
        let speed = self.speed_update.filter(|s| s.raw == speed_raw && s.states <= cpu.states);
        let observed = self.source_clocks.iter().find(|c| c.source == source).and_then(|clock| {
            let (states, value) = clock.observed?;
            (value == raw && states <= cpu.states).then_some((states, clock.writer))
        });
        let rpm = f64::from(speed_raw) / f64::from(p.speed_scale);
        let grams = f64::from(raw) * 453.59237 / f64::from(p.counts_per_lb);
        let q = (u32::from(raw) << 15) / u32::from(reference);
        self.last = Some(Fill {
            states: cpu.states, raw, reference, load_q15: q.min(65535) as u16, saturated: q > 65535,
            speed_raw, rpm, grams, source,
            speed_states: speed.map(|s| s.states), speed_writer: speed.map(|s| s.writer),
            source_states: observed.map(|s| s.0), source_writer: observed.map(|s| s.1),
            // One induction per cylinder in two revolutions, g/min to kg/h.
            cyl_air_kgh: grams * rpm * f64::from(p.cylinders) * 0.03,
        });
        self.shaft_signal();
    }
}
