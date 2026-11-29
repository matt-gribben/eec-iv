//! Fault injection, first slice (faults plan F1): wire faults on the analogue inputs a module
//! converts, an A/D channel (`ad:`) or a channel of the external converter behind an 8065's I/O
//! expander (`ext:`).
//!
//! A fault is wiring outside the module: it is held in the session's [`FaultSet`] (part of the
//! runtime, so snapshots carry it) and compiled into [`Forces`] installed at the module's read
//! points, `Periph::ad_sample` and the expander's converter read, so it holds whatever the plant
//! writes to the input. What a wire fault reads on a named signal is the ledger's data
//! ([`crate::ledger::Wiring`]); a level the ledger does not give is not known, and the fault is
//! refused rather than given a value from here.

use std::fmt;

use crate::defs::Label;
use crate::ledger::{AnalogIn, Capability, Pin, StrategyLedger, WireLevel, Wiring};

/// The most faults a session holds at once (pending, active and expired alike).
pub const MAX_FAULTS: usize = 64;

pub type FaultId = u32;

// ------------------------------------------------------------------------------ the overlay

/// One forced input: channel `ch` reads `counts` while `from <= states < until` (machine states
/// of the module's peripherals, `Periph::states`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Force {
    pub ch: u8,
    pub from: u64,
    pub until: u64,
    pub counts: u16,
}

/// The forced inputs of one converter. The latest force added wins where two overlap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Forces {
    /// Bit `n`: channel `n` has a force (so an unfaulted conversion costs one test).
    mask: u32,
    forces: Vec<Force>,
}

impl Forces {
    pub fn new(forces: Vec<Force>) -> Forces {
        let mask = forces.iter().fold(0u32, |m, f| m | 1u32 << (f.ch & 31));
        Forces { mask, forces }
    }

    pub fn is_empty(&self) -> bool {
        self.forces.is_empty()
    }

    /// The counts channel `ch` is forced to at `states`, if any.
    #[inline]
    pub fn get(&self, ch: u8, states: u64) -> Option<u16> {
        if self.mask >> (ch & 31) & 1 == 0 {
            return None;
        }
        self.forces.iter().rev().find(|f| f.ch == ch && f.from <= states && states < f.until).map(|f| f.counts)
    }
}

// ------------------------------------------------------------------------------ faults

/// Where a fault is: a ledger signal (by name or alias) or a raw analogue input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaultTarget {
    Signal(String),
    Raw(AnalogIn),
}

impl fmt::Display for FaultTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FaultTarget::Signal(s) => f.write_str(s),
            FaultTarget::Raw(a) => f.write_str(&input_name(*a)),
        }
    }
}

/// `ad:8`, `ext:1`.
pub fn input_name(a: AnalogIn) -> String {
    match a {
        AnalogIn::Ad(n) => format!("ad:{n}"),
        AnalogIn::Ext(n) => format!("ext:{n}"),
    }
}

/// What is wrong with the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    /// The signal wire open: the input reads its open level (the ledger's `open`).
    Open,
    /// The signal shorted to signal return (`short_ground`).
    ShortGround,
    /// The signal shorted to the 5 V reference (`short_vref`).
    ShortVref,
    /// The input reads these counts (on a raw input, or on a signal by its counts).
    Counts(u16),
}

impl FaultKind {
    /// The kind as a spec writes it: `open`, `short-ground`, `short-vref`, `counts`.
    pub fn name(self) -> &'static str {
        match self {
            FaultKind::Open => "open",
            FaultKind::ShortGround => "short-ground",
            FaultKind::ShortVref => "short-vref",
            FaultKind::Counts(_) => "counts",
        }
    }

    /// The ledger key that gives a wire fault's level.
    fn level_key(self) -> Option<&'static str> {
        match self {
            FaultKind::Open => Some("open"),
            FaultKind::ShortGround => Some("short_ground"),
            FaultKind::ShortVref => Some("short_vref"),
            FaultKind::Counts(_) => None,
        }
    }

    /// Parses a kind and its value: `open`, `short-ground`, `short-vref`, `counts <n>`.
    pub fn parse(kind: &str, counts: Option<i64>) -> Result<FaultKind, FaultError> {
        match kind {
            "open" => Ok(FaultKind::Open),
            "short-ground" => Ok(FaultKind::ShortGround),
            "short-vref" => Ok(FaultKind::ShortVref),
            "counts" => match counts {
                Some(n) if (0..=u16::MAX as i64).contains(&n) => Ok(FaultKind::Counts(n as u16)),
                Some(n) => Err(FaultError::OutOfRange { what: "counts", value: n.to_string(), max: u16::MAX.to_string() }),
                None => Err(FaultError::Spec("counts takes a number: 'counts 1023'".into())),
            },
            other => Err(FaultError::UnknownKind(other.to_string())),
        }
    }
}

/// A fault as asked for, before it is checked: the target and kind, when it starts (seconds from
/// now) and how long it lasts (seconds; none is until cleared), and a label to clear it by.
#[derive(Clone, Debug, PartialEq)]
pub struct FaultSpec {
    pub target: FaultTarget,
    pub kind: FaultKind,
    pub at_s: Option<f64>,
    pub for_s: Option<f64>,
    pub label: Option<String>,
}

/// Which faults to clear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clear {
    Id(FaultId),
    Label(String),
    /// Every fault on a target (a signal by name or alias, or a raw input).
    Target(String),
    /// The faults with this label, else those on this target (a routine's `clear fault NAME`).
    Name(String),
    All,
}

/// A fault as held: its target resolved to the input it acts on and its kind to counts, and its
/// window in session states (machine states since the image loaded; a reset does not restart
/// them, [`FaultSet`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub id: FaultId,
    /// The signal's name, or the raw input's (`ad:8`).
    pub target: String,
    pub input: AnalogIn,
    pub kind: FaultKind,
    /// What the input reads while the fault is active.
    pub counts: u16,
    /// Where the counts come from: the ledger level's label and source, or none for counts the
    /// command named.
    pub level: Option<(Label, String)>,
    pub from: u64,
    pub until: Option<u64>,
    pub label: Option<String>,
}

/// Where a fault is in its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultState {
    Pending,
    Active,
    Expired,
}

impl FaultState {
    pub fn name(self) -> &'static str {
        match self {
            FaultState::Pending => "pending",
            FaultState::Active => "active",
            FaultState::Expired => "expired",
        }
    }
}

impl Fault {
    pub fn state(&self, now: u64) -> FaultState {
        match self.until {
            _ if now < self.from => FaultState::Pending,
            Some(u) if now >= u => FaultState::Expired,
            _ => FaultState::Active,
        }
    }
}

/// Why a fault was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaultError {
    /// The spec text does not parse.
    Spec(String),
    UnknownKind(String),
    /// No signal or input of that name; the nearest name, if one is close.
    UnknownTarget { name: String, nearest: Option<String> },
    /// The signal is not an analogue input (this slice faults `ad:` and `ext:` inputs only).
    NotAnInput { name: String, pin: String },
    /// A wire fault on a signal whose ledger does not say how it is wired (no `faults`
    /// capability, or no class on the signal).
    NoWiring { name: String },
    /// The signal's ledger does not give this fault's level.
    NoLevel { name: String, key: &'static str },
    /// The level is given but UNKNOWN: name the counts to use them knowingly.
    UnknownLevel { name: String, key: &'static str },
    /// An `ext:` input on a machine without the expander's converter.
    NoConverter { name: String },
    /// An A/D channel the machine does not convert (13-15 on an 8061).
    NotConverted { name: String },
    /// A value outside its range, both as written.
    OutOfRange { what: &'static str, value: String, max: String },
    TooMany,
    NoImage,
}

impl fmt::Display for FaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FaultError::Spec(s) => write!(f, "{s}"),
            FaultError::UnknownKind(k) => write!(f, "unknown fault kind '{k}': use open, short-ground, short-vref or counts <n>"),
            FaultError::UnknownTarget { name, nearest: Some(n) } => write!(f, "no signal or input '{name}' (did you mean '{n}'?)"),
            FaultError::UnknownTarget { name, nearest: None } => write!(f, "no signal or input '{name}': name a ledger signal, or a raw input as ad:<n> or ext:<n>"),
            FaultError::NotAnInput { name, pin } => write!(f, "{name} is on {pin}; wire faults are on analogue inputs (ad: or ext:) for now"),
            FaultError::NoWiring { name } => write!(f, "the ledger does not say how {name} is wired (its class and wire-fault levels, under the faults capability); give the counts instead: '{name} counts <n>'"),
            FaultError::NoLevel { name, key } => write!(f, "the ledger does not give what {name} reads with this fault (its '{key}'); give the counts instead: '{name} counts <n>'"),
            FaultError::UnknownLevel { name, key } => write!(f, "what {name} reads with this fault is UNKNOWN (its '{key}'); give the counts to use them: '{name} counts <n>'"),
            FaultError::NoConverter { name } => write!(f, "{name}: this machine has no external converter"),
            FaultError::NotConverted { name } => write!(f, "{name}: this machine does not convert that channel"),
            FaultError::OutOfRange { what, value, max } => write!(f, "{what} {value} is out of range (0 to {max})"),
            FaultError::TooMany => write!(f, "at most {MAX_FAULTS} faults at once: clear some first"),
            FaultError::NoImage => write!(f, "no image loaded"),
        }
    }
}

impl std::error::Error for FaultError {}

// ------------------------------------------------------------------------------ targets

/// A named analogue input from the ledger: its name and aliases, its input and, under the
/// `faults` capability, its wiring.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub name: String,
    pub aliases: Vec<String>,
    pub pin: Pin,
    pub input: AnalogIn,
    pub wiring: Option<Wiring>,
}

/// What can be faulted on this machine: its named analogue inputs and its raw ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetMap {
    pub targets: Vec<Target>,
    /// A/D channels converted: 16 on an 8065 (13-15 as inputs), 13 on an 8061.
    pub ad_channels: u8,
    /// The external converter's channels (none without the expander).
    pub ext_channels: u8,
    /// The ledger's other signals (outputs, pulse and switch inputs), with their pins, so a
    /// fault on one says why it is refused.
    pub others: Vec<(String, Pin)>,
}

impl TargetMap {
    /// The targets of a machine (`eight065`, with or without the expander's converter) under
    /// its ledger, if any. Signals are named targets whatever the capabilities; their wiring is
    /// read only under the `faults` capability.
    pub fn new(ledger: Option<&StrategyLedger>, eight065: bool, ext: bool) -> TargetMap {
        let faults = ledger.is_some_and(|l| l.profile.has(Capability::Faults));
        let targets = ledger
            .map(|l| {
                l.signals
                    .iter()
                    .filter_map(|s| {
                        let input = AnalogIn::of(s.pin)?;
                        Some(Target { name: s.name.clone(), aliases: s.aliases.clone(), pin: s.pin, input, wiring: if faults { s.wiring.clone() } else { None } })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let others = ledger.map(|l| l.signals.iter().filter(|s| AnalogIn::of(s.pin).is_none()).map(|s| (s.name.clone(), s.pin)).collect()).unwrap_or_default();
        TargetMap { targets, ad_channels: if eight065 { 16 } else { 13 }, ext_channels: if ext { crate::bus65::CONVERTER_CHANNELS as u8 } else { 0 }, others }
    }

    fn named(&self, name: &str) -> Option<&Target> {
        self.targets.iter().find(|t| t.name == name || t.aliases.iter().any(|a| a == name))
    }

    /// The input `name` is: a signal, or a raw `ad:<n>` / `ext:<n>` the machine has.
    fn resolve(&self, name: &str) -> Result<(String, AnalogIn, Option<&Target>), FaultError> {
        if let Some(t) = self.named(name) {
            self.check_input(&t.name, t.input)?;
            return Ok((t.name.clone(), t.input, Some(t)));
        }
        if let Ok(pin) = Pin::parse(name) {
            let Some(input) = AnalogIn::of(pin) else {
                return Err(FaultError::NotAnInput { name: name.to_string(), pin: pin.to_string() });
            };
            self.check_input(name, input)?;
            return Ok((input_name(input), input, None));
        }
        // A signal on another kind of pin.
        if let Some((n, pin)) = self.others.iter().find(|(n, _)| n == name) {
            return Err(FaultError::NotAnInput { name: n.clone(), pin: pin.to_string() });
        }
        Err(FaultError::UnknownTarget { name: name.to_string(), nearest: self.nearest(name) })
    }

    fn check_input(&self, name: &str, input: AnalogIn) -> Result<(), FaultError> {
        match input {
            AnalogIn::Ad(n) if n >= self.ad_channels as usize => Err(FaultError::NotConverted { name: name.to_string() }),
            AnalogIn::Ext(_) if self.ext_channels == 0 => Err(FaultError::NoConverter { name: name.to_string() }),
            AnalogIn::Ext(n) if n >= self.ext_channels as usize => Err(FaultError::NotConverted { name: name.to_string() }),
            _ => Ok(()),
        }
    }

    /// The closest target name to `name`, if within two edits.
    fn nearest(&self, name: &str) -> Option<String> {
        self.targets
            .iter()
            .flat_map(|t| std::iter::once(&t.name).chain(&t.aliases))
            .map(|n| (edit_distance(name, n), n))
            .filter(|(d, _)| *d <= 2)
            .min_by_key(|(d, _)| *d)
            .map(|(_, n)| n.clone())
    }
}

/// Levenshtein distance, for "did you mean" hints.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != cb) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// The level a wire fault of `kind` (open, short to ground, short to VREF) puts on the input
/// `name`, from its signal's ledger wiring (`named`; none for a raw input): refused without
/// wiring, without that level, or with the level UNKNOWN. The one rule [`FaultSet::add`] and a
/// front end's fault switches both follow.
pub fn wire_level<'a>(named: Option<&'a Target>, name: &str, kind: FaultKind) -> Result<&'a WireLevel, FaultError> {
    let key = kind.level_key().unwrap_or("");
    let wiring = named.and_then(|t| t.wiring.as_ref()).ok_or_else(|| FaultError::NoWiring { name: name.to_string() })?;
    let l = match kind {
        FaultKind::Open => &wiring.open,
        FaultKind::ShortGround => &wiring.short_ground,
        FaultKind::ShortVref => &wiring.short_vref,
        FaultKind::Counts(_) => return Err(FaultError::NoLevel { name: name.to_string(), key }),
    };
    let l = l.as_ref().ok_or_else(|| FaultError::NoLevel { name: name.to_string(), key })?;
    if l.label == Label::Unknown {
        return Err(FaultError::UnknownLevel { name: name.to_string(), key });
    }
    Ok(l)
}

// ------------------------------------------------------------------------------ the set

/// The session's faults. Times are session states: the machine's states plus every state the
/// machines before a reset ran (`Runtime::clock_base`), so a fault's window outlives a reset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaultSet {
    faults: Vec<Fault>,
    next_id: FaultId,
}

impl FaultSet {
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    pub fn is_empty(&self) -> bool {
        self.faults.is_empty()
    }

    /// Checks `spec` against the machine's targets and adds it at session time `now`, with
    /// `states_per_s` to turn its seconds into states. Nothing changes on an error.
    pub fn add(&mut self, map: &TargetMap, spec: &FaultSpec, now: u64, states_per_s: f64) -> Result<FaultId, FaultError> {
        if self.faults.len() >= MAX_FAULTS {
            return Err(FaultError::TooMany);
        }
        let (target, input, named) = match &spec.target {
            FaultTarget::Signal(name) => map.resolve(name)?,
            FaultTarget::Raw(a) => {
                let name = input_name(*a);
                map.check_input(&name, *a)?;
                (name, *a, None)
            }
        };
        let (counts, level) = match spec.kind {
            FaultKind::Counts(n) => {
                if n > input.max_counts() {
                    return Err(FaultError::OutOfRange { what: "counts", value: n.to_string(), max: input.max_counts().to_string() });
                }
                (n, None)
            }
            kind => {
                let l = wire_level(named, &target, kind)?;
                (l.counts, Some((l.label, l.src.clone())))
            }
        };
        let secs = |what: &'static str, s: Option<f64>| -> Result<u64, FaultError> {
            match s {
                None => Ok(0),
                Some(s) if s.is_finite() && (0.0..=1e6).contains(&s) => Ok((s * states_per_s).round() as u64),
                Some(s) => Err(FaultError::OutOfRange { what, value: format!("{s} s"), max: "1000000 s".into() }),
            }
        };
        let from = now + secs("at", spec.at_s)?;
        let until = match spec.for_s {
            Some(_) => Some(from + secs("for", spec.for_s)?.max(1)),
            None => None,
        };
        let id = self.next_id + 1;
        self.next_id = id;
        self.faults.push(Fault { id, target, input, kind: spec.kind, counts, level, from, until, label: spec.label.clone() });
        Ok(id)
    }

    /// Clears the faults `which` names; their ids.
    pub fn clear(&mut self, map: &TargetMap, which: &Clear) -> Vec<FaultId> {
        let on_target = |f: &Fault, t: &str| f.target == t || map.named(t).is_some_and(|n| n.input == f.input) || Pin::parse(t).ok().and_then(AnalogIn::of) == Some(f.input);
        let hit = |f: &Fault| match which {
            Clear::Id(id) => f.id == *id,
            Clear::Label(l) => f.label.as_deref() == Some(l.as_str()),
            Clear::Target(t) => on_target(f, t),
            Clear::Name(n) if self.faults.iter().any(|f| f.label.as_deref() == Some(n.as_str())) => f.label.as_deref() == Some(n.as_str()),
            Clear::Name(n) => on_target(f, n),
            Clear::All => true,
        };
        let gone: Vec<FaultId> = self.faults.iter().filter(|f| hit(f)).map(|f| f.id).collect();
        self.faults.retain(|f| !gone.contains(&f.id));
        gone
    }

    /// The overlay for a machine whose states started at session state `base`: the A/D forces
    /// and the external converter's. A window before the machine began is cut to its start.
    pub fn compile(&self, base: u64) -> (Forces, Forces) {
        let mut ad = Vec::new();
        let mut ext = Vec::new();
        for f in &self.faults {
            let until = f.until.map_or(u64::MAX, |u| u.saturating_sub(base));
            if until == 0 {
                continue;
            }
            let (list, ch) = match f.input {
                AnalogIn::Ad(n) => (&mut ad, n),
                AnalogIn::Ext(n) => (&mut ext, n),
            };
            list.push(Force { ch: ch as u8, from: f.from.saturating_sub(base), until, counts: f.counts });
        }
        (Forces::new(ad), Forces::new(ext))
    }
}

// ------------------------------------------------------------------------------ specs

/// Parses a fault spec, as routines, the UI and `fault_add {"spec": …}` write it:
/// `<target> <kind> [<counts>] [at <s>] [for <s>] [as <label>]`, e.g. `ect open for 2`,
/// `ext:1 counts 0 as maf-dead`.
pub fn parse_spec(text: &str) -> Result<FaultSpec, FaultError> {
    let usage = "a fault is '<target> <kind> [at <s>] [for <s>] [as <label>]', kind open, short-ground, short-vref or counts <n>: 'ect open for 2'";
    let words: Vec<&str> = text.split_whitespace().collect();
    let (Some(target), Some(kind)) = (words.first(), words.get(1)) else {
        return Err(FaultError::Spec(usage.into()));
    };
    let mut rest = &words[2..];
    let counts = if *kind == "counts" {
        let Some((n, r)) = rest.split_first() else { return Err(FaultError::Spec("counts takes a number: 'counts 1023'".into())) };
        rest = r;
        Some(parse_int(n).ok_or_else(|| FaultError::Spec(format!("counts takes a number, not '{n}'")))?)
    } else {
        None
    };
    let kind = FaultKind::parse(kind, counts)?;
    let mut spec = FaultSpec { target: target_of(target), kind, at_s: None, for_s: None, label: None };
    while let Some((&word, r)) = rest.split_first() {
        let Some((&value, r)) = r.split_first() else { return Err(FaultError::Spec(format!("'{word}' needs a value; {usage}"))) };
        rest = r;
        let secs = || value.trim_end_matches('s').parse::<f64>().map_err(|_| FaultError::Spec(format!("'{word}' takes seconds, not '{value}'")));
        match word {
            "at" => spec.at_s = Some(secs()?),
            "for" => spec.for_s = Some(secs()?),
            "as" => spec.label = Some(value.to_string()),
            _ => return Err(FaultError::Spec(format!("unexpected '{word}'; {usage}"))),
        }
    }
    Ok(spec)
}

/// A target as written: a raw input (`ad:8`, `ext:1`) or a signal name.
pub fn target_of(s: &str) -> FaultTarget {
    match Pin::parse(s).ok().and_then(AnalogIn::of) {
        Some(a) => FaultTarget::Raw(a),
        None => FaultTarget::Signal(s.to_string()),
    }
}

fn parse_int(s: &str) -> Option<i64> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => i64::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::InputClass;

    const SPS: f64 = 1_000_000.0;

    fn level(counts: u16, label: Label) -> Option<WireLevel> {
        Some(WireLevel { counts, label, src: "test".into() })
    }

    /// A machine with ECT on ad:8 (open and ground known, VREF UNKNOWN), TP on ad:3 with no
    /// wiring, MAF on ext:1 and an output on hso:1.
    fn map() -> TargetMap {
        let wiring = Wiring { class: InputClass::Thermistor, class_label: Label::Fact, class_src: "test".into(), open: level(1023, Label::Inference), short_ground: level(0, Label::Fact), short_vref: level(1023, Label::Unknown), expect: None };
        TargetMap {
            targets: vec![
                Target { name: "ect".into(), aliases: vec!["coolant".into()], pin: Pin::Ad(8), input: AnalogIn::Ad(8), wiring: Some(wiring) },
                Target { name: "tp".into(), aliases: vec![], pin: Pin::Ad(3), input: AnalogIn::Ad(3), wiring: None },
                Target { name: "maf".into(), aliases: vec![], pin: Pin::Ext(1), input: AnalogIn::Ext(1), wiring: None },
            ],
            ad_channels: 13,
            ext_channels: 32,
            others: vec![("fp".into(), Pin::Lso(7))],
        }
    }

    fn add(set: &mut FaultSet, text: &str, now: u64) -> Result<FaultId, FaultError> {
        set.add(&map(), &parse_spec(text).unwrap(), now, SPS)
    }

    /// A force holds only inside its window; the latest of two overlapping wins; an unfaulted
    /// channel is untouched.
    #[test]
    fn forces_hold_in_their_window() {
        let f = Forces::new(vec![Force { ch: 8, from: 100, until: 200, counts: 1023 }, Force { ch: 8, from: 150, until: u64::MAX, counts: 0 }]);
        assert_eq!(f.get(8, 99), None);
        assert_eq!(f.get(8, 100), Some(1023));
        assert_eq!(f.get(8, 150), Some(0));
        assert_eq!(f.get(8, 10_000), Some(0));
        assert_eq!(f.get(7, 150), None);
        assert!(Forces::default().get(8, 0).is_none());
    }

    /// A wire fault reads the ledger's level for the signal, by name or alias.
    #[test]
    fn a_wire_fault_reads_the_ledgers_level() {
        let mut s = FaultSet::default();
        add(&mut s, "ect open", 0).unwrap();
        add(&mut s, "coolant short-ground", 0).unwrap();
        let f = s.faults();
        assert_eq!((f[0].target.as_str(), f[0].counts, f[0].level.as_ref().map(|l| l.0)), ("ect", 1023, Some(Label::Inference)));
        assert_eq!((f[1].target.as_str(), f[1].counts), ("ect", 0));
    }

    /// A level the ledger does not give, or gives as UNKNOWN, is refused; named counts are not.
    #[test]
    fn an_unknown_level_is_refused() {
        let mut s = FaultSet::default();
        assert_eq!(add(&mut s, "ect short-vref", 0), Err(FaultError::UnknownLevel { name: "ect".into(), key: "short_vref" }));
        assert_eq!(add(&mut s, "tp open", 0), Err(FaultError::NoWiring { name: "tp".into() }));
        assert!(add(&mut s, "tp counts 0", 0).is_ok());
        assert!(s.faults()[0].level.is_none());
    }

    /// Targets are checked against the machine: names with a suggestion, raw channels it
    /// converts, counts within the input's range.
    #[test]
    fn targets_are_checked() {
        let mut s = FaultSet::default();
        assert_eq!(add(&mut s, "ecr open", 0), Err(FaultError::UnknownTarget { name: "ecr".into(), nearest: Some("ect".into()) }));
        assert_eq!(add(&mut s, "ad:14 counts 5", 0), Err(FaultError::NotConverted { name: "ad:14".into() }));
        assert_eq!(add(&mut s, "ad:8 counts 1024", 0), Err(FaultError::OutOfRange { what: "counts", value: "1024".into(), max: "1023".into() }));
        assert!(add(&mut s, "ext:1 counts 65535", 0).is_ok());
        assert!(matches!(add(&mut s, "hso:1 open", 0), Err(FaultError::NotAnInput { .. })));
        assert_eq!(add(&mut s, "fp open", 0), Err(FaultError::NotAnInput { name: "fp".into(), pin: "lso:7".into() }));
        let no_ext = TargetMap { ext_channels: 0, ..map() };
        assert_eq!(s.add(&no_ext, &parse_spec("maf counts 0").unwrap(), 0, SPS), Err(FaultError::NoConverter { name: "maf".into() }));
    }

    /// `at` and `for` become a window in session states; the status follows it.
    #[test]
    fn a_window_from_at_and_for() {
        let mut s = FaultSet::default();
        add(&mut s, "ect open at 1 for 2", 500).unwrap();
        let f = &s.faults()[0];
        assert_eq!((f.from, f.until), (1_000_500, Some(3_000_500)));
        assert_eq!(f.state(1_000_499), FaultState::Pending);
        assert_eq!(f.state(1_000_500), FaultState::Active);
        assert_eq!(f.state(3_000_500), FaultState::Expired);
    }

    /// Compiling for a machine that began at session state `base` shifts the windows to its own
    /// states, and drops one that ended before it began.
    #[test]
    fn compile_shifts_to_the_machines_states() {
        let mut s = FaultSet::default();
        add(&mut s, "ect open at 0 for 1", 0).unwrap();
        add(&mut s, "maf counts 7 at 3", 0).unwrap();
        let (ad, ext) = s.compile(2_000_000);
        assert!(ad.is_empty());
        assert_eq!(ext.get(1, 999_999), None);
        assert_eq!(ext.get(1, 1_000_000), Some(7));
    }

    /// Clearing by id, label, target (name, alias or pin) and all.
    #[test]
    fn clearing() {
        let mut s = FaultSet::default();
        add(&mut s, "ect open as a", 0).unwrap();
        add(&mut s, "ect short-ground", 0).unwrap();
        add(&mut s, "ad:3 counts 9", 0).unwrap();
        add(&mut s, "maf counts 0", 0).unwrap();
        assert_eq!(s.clear(&map(), &Clear::Label("a".into())), vec![1]);
        assert_eq!(s.clear(&map(), &Clear::Target("coolant".into())), vec![2]);
        assert_eq!(s.clear(&map(), &Clear::Target("tp".into())), vec![3]);
        add(&mut s, "ad:3 counts 9 as ect", 0).unwrap();
        assert_eq!(s.clear(&map(), &Clear::Name("ect".into())), vec![5], "a label before a target");
        assert_eq!(s.clear(&map(), &Clear::Name("tp".into())), Vec::<FaultId>::new());
        assert_eq!(s.clear(&map(), &Clear::All), vec![4]);
        assert!(s.is_empty());
    }

    /// Specs parse with their options; bad ones say what a spec is.
    #[test]
    fn specs_parse() {
        let s = parse_spec("ext:1 counts 0x10 at 5 for 2.5s as dead").unwrap();
        assert_eq!(s, FaultSpec { target: FaultTarget::Raw(AnalogIn::Ext(1)), kind: FaultKind::Counts(16), at_s: Some(5.0), for_s: Some(2.5), label: Some("dead".into()) });
        assert!(matches!(parse_spec("ect"), Err(FaultError::Spec(_))));
        assert!(matches!(parse_spec("ect melted"), Err(FaultError::UnknownKind(_))));
        assert!(matches!(parse_spec("ect open for"), Err(FaultError::Spec(_))));
        assert!(matches!(parse_spec("ect open soon 3"), Err(FaultError::Spec(_))));
    }

    /// The 64-fault limit.
    #[test]
    fn at_most_64() {
        let mut s = FaultSet::default();
        for _ in 0..MAX_FAULTS {
            add(&mut s, "ad:1 counts 0", 0).unwrap();
        }
        assert_eq!(add(&mut s, "ad:1 counts 0", 0), Err(FaultError::TooMany));
    }
}
