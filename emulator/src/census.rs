//! The lookup census (`docs/plans/analysis-workbench.md` Part 4 §4.1, phase LW1): every
//! calibration lookup a strategy makes, which conditions read it, and the lookup call sites no
//! condition reached ("gated"), as the hand-made censuses of A9L, T4J1 and VET1 list them
//! (`research/05-hardware-io/*-definition/census.tsv`).
//!
//! The session runs the conditions (each in a fresh session of its own, so the user's is left as
//! it was) and this module turns what they recorded, with the program database, into rows.
//!
//! **Conditions.** The standard seven are the ones the T4J1 census ran (`t4j1-definition/probes/
//! gen.py`): KOEO, crank, idle, part load (2500 RPM), WOT (4500 RPM), decel and a cold start, on
//! the bench with no plant, driven by raw inputs. Which A/D channel and HSI pin each input is
//! comes from the strategy's ledger (`[signals]`) where it has one, else from the request.
//!
//! **Gated rows.** Every lookup call site the program database finds that no condition's run
//! returned through. Its table or curve address is decoded from the code by a rule, and a rule
//! is used only once it gives the address the run recorded for every read lookup it applies to
//! (and at least one): `base+constant` (`ad3w Rx,Rf8,#k` before the call, A9L) or
//! `inline base word` (the word after the call: the top 3 bits pick Rf0-Rfe, the low 13 bits
//! are the offset, T4J1). Without a verified rule the row has the call site and no address.

use std::collections::BTreeMap;

use crate::bus::Bus;
use crate::details::LookupKind;
use crate::program::{CallSite, LookupRole, Program, XrefKind};

/// Where the inputs the conditions set are wired (A/D channels, HSI pins).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wiring {
    pub vpwr: Option<u8>,
    pub maf: Option<u8>,
    pub tp: Option<u8>,
    pub ect: Option<u8>,
    pub act: Option<u8>,
    pub ego: Option<u8>,
    pub pips_per_rev: Option<u8>,
    pub bp: Option<u8>,
    pub vss: Option<u8>,
}

impl Wiring {
    /// `self`, with each field it lacks taken from `other`.
    pub fn or(self, other: Wiring) -> Wiring {
        Wiring {
            vpwr: self.vpwr.or(other.vpwr),
            maf: self.maf.or(other.maf),
            tp: self.tp.or(other.tp),
            ect: self.ect.or(other.ect),
            act: self.act.or(other.act),
            ego: self.ego.or(other.ego),
            pips_per_rev: self.pips_per_rev.or(other.pips_per_rev),
            bp: self.bp.or(other.bp),
            vss: self.vss.or(other.vss),
        }
    }

    /// The fields the standard conditions need and lack.
    pub fn missing(&self) -> Vec<&'static str> {
        [("vpwr", self.vpwr), ("maf", self.maf), ("tp", self.tp), ("ect", self.ect), ("act", self.act), ("ego", self.ego), ("bp", self.bp), ("vss", self.vss)]
            .into_iter()
            .filter(|(_, v)| v.is_none())
            .map(|(n, _)| n)
            .collect()
    }
}

/// One input step of a condition.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Ad { channel: u8, counts: u16 },
    Pip { rpm: f64, pips_per_rev: u8 },
    Wave { pin: u8, hz: f64 },
    Run { seconds: f64 },
    /// The plant (bench or engine simulator).
    Plant(crate::session::PlantKind),
    /// Engine simulator settings (the plant must be the engine).
    Engine(crate::session::EngineSettings),
    /// A built-in routine, run to its end.
    Routine(&'static str),
}

/// A condition: steps that set it up (not counted), then steps whose lookups count.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub name: &'static str,
    pub setup: Vec<Step>,
    pub counted: Vec<Step>,
}

pub const STANDARD: [&str; 7] = ["koeo", "crank", "idle", "part", "wot", "decel", "cold"];

/// The engine conditions, for a strategy whose ledger has an engine profile: the engine simulator
/// drives every input, so the lookups only a running engine reaches (MAF through its pointer,
/// closed loop, warm-up, the self-tests) are read.
pub const ENGINE: [&str; 11] = ["engine-crank", "engine-idle", "engine-idle-gear", "engine-part", "engine-purge", "engine-wot", "engine-decel", "engine-cold", "engine-drive", "self-test", "engine-koer"];

/// The engine conditions ([`ENGINE`]).
pub fn engine_conditions() -> Vec<Condition> {
    use crate::engine::EngineMode;
    use crate::session::{EngineSettings, PlantKind};
    let plant = || Step::Plant(PlantKind::Engine);
    let start = |c: f64| Step::Engine(EngineSettings { mode: Some(EngineMode::Crank), temperature: Some(c), ..EngineSettings::default() });
    let hold = |rpm: f64, throttle: f64| Step::Engine(EngineSettings { hold: Some(true), rpm: Some(rpm), throttle: Some(throttle), ..EngineSettings::default() });
    let run = |seconds| Step::Run { seconds };
    let warm = vec![plant(), start(85.0), run(6.0)];
    // Idle in gear, the roller holding 650 rpm (an automatic in drive at a stop).
    let in_gear = Step::Engine(EngineSettings { hold: Some(true), rpm: Some(650.0), throttle: Some(0.0), gear: Some(1), ..EngineSettings::default() });
    vec![
        Condition { name: "engine-crank", setup: vec![plant()], counted: vec![start(85.0), run(1.0)] },
        Condition { name: "engine-idle", setup: warm.clone(), counted: vec![run(15.0)] },
        Condition { name: "engine-idle-gear", setup: warm.clone(), counted: vec![in_gear, run(15.0)] },
        Condition { name: "engine-part", setup: warm.clone(), counted: vec![hold(2500.0, 25.0), run(15.0)] },
        // Canister purge starts 165-220 s after a start (scalar.purge_timers on GUFB).
        Condition { name: "engine-purge", setup: warm.clone(), counted: vec![hold(2500.0, 25.0), run(240.0)] },
        Condition { name: "engine-wot", setup: warm.clone(), counted: vec![hold(3000.0, 100.0), run(3.0), hold(5000.0, 100.0), run(8.0)] },
        Condition { name: "engine-decel", setup: warm.clone(), counted: vec![hold(2500.0, 25.0), run(8.0), hold(2500.0, 0.0), run(8.0)] },
        Condition { name: "engine-cold", setup: vec![plant()], counted: vec![start(-7.0), run(25.0)] },
        Condition { name: "engine-drive", setup: vec![plant()], counted: vec![Step::Routine("city-drive")] },
        Condition { name: "self-test", setup: vec![Step::Plant(PlantKind::Bench)], counted: vec![Step::Routine("koeo")] },
        Condition { name: "engine-koer", setup: vec![plant()], counted: vec![Step::Routine("koer")] },
    ]
}

/// The standard conditions (`gen.py`), on `w` (which must have no missing field).
pub fn standard_conditions(w: &Wiring) -> Vec<Condition> {
    let ad = |pairs: &[(Option<u8>, u16)]| pairs.iter().filter_map(|&(c, v)| c.map(|channel| Step::Ad { channel, counts: v })).collect::<Vec<Step>>();
    let warm = ad(&[(w.vpwr, 700), (w.ect, 130), (w.act, 560), (w.tp, 180), (w.maf, 110), (w.ego, 200)]);
    let cold = ad(&[(w.vpwr, 700), (w.ect, 820), (w.act, 780), (w.tp, 180), (w.maf, 130), (w.ego, 200)]);
    let ppr = w.pips_per_rev.unwrap_or(4);
    let bp = w.bp.map(|pin| vec![Step::Wave { pin, hz: 159.0 }]).unwrap_or_default();
    let pip = |rpm| vec![Step::Pip { rpm, pips_per_rev: ppr }];
    let vss = |hz| w.vss.map(|pin| vec![Step::Wave { pin, hz }]).unwrap_or_default();
    let run = |seconds| vec![Step::Run { seconds }];
    let cat = |parts: Vec<Vec<Step>>| parts.concat();
    let warm_idle = cat(vec![warm.clone(), bp.clone(), pip(800.0), run(10.0)]);
    vec![
        Condition { name: "koeo", setup: vec![], counted: cat(vec![warm.clone(), bp.clone(), run(5.0)]) },
        Condition { name: "crank", setup: vec![], counted: cat(vec![warm.clone(), bp.clone(), pip(200.0), run(4.0)]) },
        Condition { name: "idle", setup: warm_idle.clone(), counted: run(15.0) },
        Condition { name: "part", setup: warm_idle.clone(), counted: cat(vec![pip(2500.0), vss(110.0), ad(&[(w.tp, 380), (w.maf, 230)]), run(15.0)]) },
        Condition {
            name: "wot",
            setup: warm_idle.clone(),
            counted: cat(vec![pip(2500.0), vss(80.0), ad(&[(w.tp, 920), (w.maf, 320)]), run(2.0), pip(4500.0), vss(150.0), run(10.0)]),
        },
        Condition {
            name: "decel",
            setup: warm_idle,
            counted: cat(vec![pip(2500.0), vss(110.0), ad(&[(w.tp, 380), (w.maf, 230)]), run(8.0), ad(&[(w.tp, 180), (w.maf, 60)]), run(8.0)]),
        },
        Condition { name: "cold", setup: vec![], counted: cat(vec![cold, bp, pip(200.0), run(3.0), pip(1200.0), run(20.0)]) },
    ]
}

/// A lookup a condition's run recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub kind: LookupKind,
    pub addr: u16,
    /// Tables: columns and the most rows seen. Curves: word pairs, signs.
    pub cols: u8,
    pub rows_seen: u16,
    pub word: bool,
    pub x_signed: bool,
    pub y_signed: Option<bool>,
    pub count: u64,
    pub returns: Vec<u16>,
}

/// What the census knows of one lookup's calls, from `lookup_details`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallFacts {
    pub stubs: Vec<u16>,
    pub stores: Vec<u16>,
}

/// One census row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: LookupKind,
    /// `None`: a gated call whose address no verified rule decodes.
    pub addr: Option<u16>,
    pub dims: String,
    pub entry: Option<String>,
    pub read: bool,
    pub conditions: Vec<&'static str>,
    pub returns: Vec<u16>,
    pub stubs: Vec<u16>,
    pub region: Option<String>,
    pub count: u64,
    pub stores: Vec<u16>,
    /// Gated rows: the call sites.
    pub call_sites: Vec<u16>,
    pub reason: String,
}

/// An address-decoding rule, with its record on the read lookups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// `ad3w Rx,Rb,#k` (a base register plus a constant) before the call, in its block.
    BaseConstant,
    /// The word after the call: Rf0 + 2 × (bits 15-13) plus bits 12-0.
    InlineBaseWord,
}

impl Rule {
    pub const ALL: [Rule; 2] = [Rule::BaseConstant, Rule::InlineBaseWord];

    pub fn name(self) -> &'static str {
        match self {
            Rule::BaseConstant => "base+constant",
            Rule::InlineBaseWord => "inline base word",
        }
    }

    /// The address this rule gives for the call, if it applies.
    pub fn decode(self, prog: &Program, bus: &Bus, call: &CallSite) -> Option<u16> {
        match self {
            Rule::BaseConstant => {
                let b = prog.block_at(call.site)?;
                let lo = prog.instrs.partition_point(|i| i.addr < b.start);
                let before: Vec<u16> = prog.instrs[lo..].iter().take_while(|i| i.addr < call.site).map(|i| i.addr).collect();
                before.iter().rev().take(12).find_map(|&a| prog.xrefs_from(a).into_iter().find(|x| x.kind == XrefKind::Addr).map(|x| x.to))
            }
            Rule::InlineBaseWord => {
                if call.args < 2 {
                    return None;
                }
                // Two bytes in address order: inline words often sit at odd addresses, where a
                // bus word read would model the A0 toggle.
                let at = call.site.wrapping_add(call.len as u16);
                let w = bus.peek8(at) as u16 | (bus.peek8(at.wrapping_add(1)) as u16) << 8;
                let reg = 0xF0 + 2 * (w >> 13) as u8;
                Some(prog.base(reg)?.value.wrapping_add(w & 0x1FFF))
            }
        }
    }
}

/// How a rule did on the read lookups called through one stub (call target): matches,
/// mismatches, and whether it is used for that stub's unread calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleRecord {
    pub rule: Rule,
    pub stub: u16,
    pub matches: usize,
    pub mismatches: usize,
}

impl RuleRecord {
    pub fn verified(&self) -> bool {
        self.matches > 0 && self.mismatches == 0
    }
}

fn kind_of(role: LookupRole) -> LookupKind {
    if role == LookupRole::Table { LookupKind::Table } else { LookupKind::Function }
}

/// `Rf4+0x1E6`: the nearest base register at or below `addr` (Rf0-Rfe only).
pub fn region(prog: &Program, addr: u16) -> Option<String> {
    prog.bases.iter().filter(|b| b.reg >= 0xF0 && b.value <= addr).max_by_key(|b| b.value).map(|b| format!("R{:02x}+0x{:X}", b.reg, addr - b.value))
}

/// The census rows from the lookups each condition read (`per_condition`: condition name and
/// the lookups whose count rose during it), with `facts` from `lookup_details` and `entry` names.
pub fn rows(
    prog: &Program,
    bus: &Bus,
    per_condition: &[(&'static str, Vec<Seen>)],
    facts: &BTreeMap<(u8, u16), CallFacts>,
    entry: impl Fn(LookupKind, u16) -> Option<String>,
) -> (Vec<Row>, Vec<RuleRecord>) {
    let key = |k: LookupKind| if k == LookupKind::Table { 0u8 } else { 1u8 };
    // The read lookups, merged over the conditions.
    let mut read: BTreeMap<(u8, u16), Row> = BTreeMap::new();
    for (cond, seen) in per_condition {
        for s in seen {
            let dims = match s.kind {
                LookupKind::Table => format!("{} cols x >={} rows seen, byte", s.cols, s.rows_seen),
                LookupKind::Function => format!("{} pairs{}{}", if s.word { "word" } else { "byte" }, if s.x_signed { " x signed" } else { "" }, if s.y_signed == Some(true) { " y signed" } else { "" }),
            };
            let r = read.entry((key(s.kind), s.addr)).or_insert_with(|| Row {
                kind: s.kind,
                addr: Some(s.addr),
                dims: dims.clone(),
                entry: entry(s.kind, s.addr),
                read: true,
                conditions: Vec::new(),
                returns: Vec::new(),
                stubs: Vec::new(),
                region: region(prog, s.addr),
                count: 0,
                stores: Vec::new(),
                call_sites: Vec::new(),
                reason: String::new(),
            });
            if s.kind == LookupKind::Table && s.rows_seen as usize > dims_rows(&r.dims) {
                r.dims = dims;
            }
            r.conditions.push(cond);
            r.count += s.count;
            r.returns.extend(&s.returns);
        }
    }
    for ((k, a), r) in read.iter_mut() {
        r.returns.sort_unstable();
        r.returns.dedup();
        if let Some(f) = facts.get(&(*k, *a)) {
            r.stubs = f.stubs.clone();
            r.stores = f.stores.clone();
        }
    }
    // The rules, checked per stub on the read lookups' calls.
    let mut records: BTreeMap<(u16, usize), RuleRecord> = BTreeMap::new();
    let mut returned: Vec<u16> = Vec::new();
    for r in read.values() {
        for &ret in &r.returns {
            let Some(call) = prog.call_returning_to(ret) else { continue };
            returned.push(call.site);
            for (ri, &rule) in Rule::ALL.iter().enumerate() {
                let rec = records.entry((call.target, ri)).or_insert(RuleRecord { rule, stub: call.target, matches: 0, mismatches: 0 });
                match rule.decode(prog, bus, call) {
                    Some(a) if Some(a) == r.addr => rec.matches += 1,
                    Some(_) => rec.mismatches += 1,
                    None => {}
                }
            }
        }
    }
    returned.sort_unstable();
    returned.dedup();
    // The rules usable for a stub: verified on it; for a stub no run read through, verified on
    // every stub of the same lookup role and inline argument count (and on at least one).
    let role_args = |t: u16| prog.calls.iter().find(|c| c.target == t).map(|c| (c.lookup, c.args));
    let usable = |call: &CallSite| -> Vec<Rule> {
        let own: Vec<&RuleRecord> = records.values().filter(|r| r.stub == call.target && r.verified()).collect();
        let mut pick: Vec<(Rule, usize)> = if !own.is_empty() {
            own.iter().map(|r| (r.rule, r.matches)).collect()
        } else {
            Rule::ALL
                .iter()
                .filter_map(|&rule| {
                    let group: Vec<&RuleRecord> = records.values().filter(|r| r.rule == rule && role_args(r.stub) == Some((call.lookup, call.args))).collect();
                    let (m, x): (usize, usize) = group.iter().fold((0, 0), |(m, x), r| (m + r.matches, x + r.mismatches));
                    (m > 0 && x == 0).then_some((rule, m))
                })
                .collect()
        };
        pick.sort_by_key(|p| std::cmp::Reverse(p.1));
        pick.into_iter().map(|p| p.0).collect()
    };
    // Gated: lookup calls no run returned through.
    let mut gated: BTreeMap<(u8, u16), Row> = BTreeMap::new();
    let mut unknown: Vec<Row> = Vec::new();
    for call in prog.calls.iter().filter(|c| c.lookup.is_some() && returned.binary_search(&c.site).is_err()) {
        let kind = kind_of(call.lookup.unwrap());
        let addr = usable(call).iter().find_map(|r| r.decode(prog, bus, call));
        let row = |addr: Option<u16>| Row {
            kind,
            addr,
            dims: String::new(),
            entry: addr.and_then(|a| entry(kind, a)),
            read: false,
            conditions: Vec::new(),
            returns: Vec::new(),
            stubs: vec![call.target],
            region: addr.and_then(|a| region(prog, a)),
            count: 0,
            stores: Vec::new(),
            call_sites: Vec::new(),
            reason: String::new(),
        };
        match addr {
            // A call to a lookup some run read through another call is not a gated lookup.
            Some(a) if read.contains_key(&(key(kind), a)) => read.get_mut(&(key(kind), a)).unwrap().call_sites.push(call.site),
            Some(a) => {
                let g = gated.entry((key(kind), a)).or_insert_with(|| row(Some(a)));
                g.call_sites.push(call.site);
                if !g.stubs.contains(&call.target) {
                    g.stubs.push(call.target);
                }
            }
            None => {
                let mut g = row(None);
                g.call_sites.push(call.site);
                unknown.push(g);
            }
        }
    }
    for g in gated.values_mut().chain(unknown.iter_mut()) {
        g.reason = if g.entry.is_some() { "gated: no condition read it (defined)".into() } else { "gated: no condition read it".into() };
    }
    let mut out: Vec<Row> = read.into_values().chain(gated.into_values()).collect();
    out.sort_by_key(|r| (r.addr.is_none(), r.addr, r.call_sites.first().copied()));
    out.extend(unknown);
    (out, records.into_values().filter(|r| r.matches + r.mismatches > 0).collect())
}

fn dims_rows(dims: &str) -> usize {
    dims.split(">=").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn hexes(v: &[u16]) -> String {
    v.iter().map(|a| format!("0x{a:04X}")).collect::<Vec<_>>().join(",")
}

/// The census as TSV, in the hand-made censuses' columns (`hint` and `batch` left for the
/// author).
pub fn tsv(rows: &[Row]) -> String {
    let mut s = String::from("address\tkind\tdims\tentry\tread\tconditions\treturns\tlookup_stub\tregion\tcount\tstores_after\thint\tbatch\tundefined_reason\tcall_sites\n");
    for r in rows {
        let reason = if r.read && r.entry.is_none() { "read; no entry" } else { r.reason.as_str() };
        s.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t\t\t{}\t{}\n",
            r.addr.map(|a| format!("0x{a:04X}")).unwrap_or_default(),
            r.kind.name(),
            r.dims,
            r.entry.clone().unwrap_or_default(),
            if r.read { "y" } else { "n" },
            r.conditions.join(","),
            hexes(&r.returns),
            hexes(&r.stubs),
            r.region.clone().unwrap_or_default(),
            r.count,
            hexes(&r.stores),
            reason,
            hexes(&r.call_sites),
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_conditions_follow_gen_py() {
        let w = Wiring { vpwr: Some(2), maf: Some(6), tp: Some(7), ect: Some(8), act: Some(9), ego: Some(11), pips_per_rev: Some(3), bp: Some(2), vss: Some(5) };
        assert!(w.missing().is_empty());
        let c = standard_conditions(&w);
        assert_eq!(c.iter().map(|c| c.name).collect::<Vec<_>>(), STANDARD);
        // koeo: the six warm A/D values, BP, 5 s.
        assert_eq!(c[0].counted.len(), 8);
        assert_eq!(c[0].counted[7], Step::Run { seconds: 5.0 });
        // wot: 2500 then 4500 RPM at 3 PIPs per rev.
        assert!(c[4].counted.contains(&Step::Pip { rpm: 4500.0, pips_per_rev: 3 }));
        let total: f64 = c.iter().flat_map(|c| c.setup.iter().chain(&c.counted)).map(|s| if let Step::Run { seconds } = s { *seconds } else { 0.0 }).sum();
        assert_eq!(total, 5.0 + 4.0 + 25.0 + 25.0 + 22.0 + 26.0 + 23.0);
        assert_eq!(Wiring::default().missing().len(), 8);
    }
}
