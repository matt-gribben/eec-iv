//! Which controls the loaded strategy's ledger profile allows (`docs/plans/ledger-format.md`
//! §6.6). One pure function, so every gate and its tooltip is tested without a window.

use crate::machine::{LedgerState, Machine};
use crate::theme::NO_VALUE;
use eec_emu::ledger::{Capability, Profile, StrategyRef};
use eec_emu::session::{LinkKind, LinkOffer, ScanOp, ScanRefusal};

/// A control that needs part of the strategy's profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Vehicle: Bench.
    VehicleBench,
    /// Vehicle: Engine.
    VehicleEngine,
    /// The Vehicle tab's Start.
    Start,
    /// Run, for a routine that drives the engine.
    RoutineRunEngine,
    /// The Dashboard window's module readouts.
    Dashboard,
    /// Key cycle (toolbar and Cmd-K), and Run for a routine that key-cycles.
    KeyCycle,
    /// The trouble-codes section and the CHECK ENGINE lamp.
    Codes,
    /// Run, for a self-test routine with the engine stopped or absent (KOEO).
    RunKoeo,
    /// Run, for a self-test routine with the engine running (KOER).
    RunKoer,
    /// The STI switch.
    StiSwitch,
    /// The ignition key's Off and Acc, which power the module off (On and Start need no profile;
    /// the starter is [`Control::Start`]).
    KeySwitch,
    /// The PATS lamp and the key's transponder choice (EEC-V V4d).
    Pats,
    /// The HLOS lamps and the "HLOS writes stopped" fault switch (EEC-V V4e).
    Hlos,
    /// The stored codes read from RAM in Codes (EEC-V V4f).
    Obd,
}

impl Control {
    
#[cfg(test)]
    pub const ALL: [Control; 14] = [
        Control::VehicleBench,
        Control::VehicleEngine,
        Control::Start,
        Control::RoutineRunEngine,
        Control::Dashboard,
        Control::KeyCycle,
        Control::Codes,
        Control::RunKoeo,
        Control::RunKoer,
        Control::StiSwitch,
        Control::KeySwitch,
        Control::Pats,
        Control::Hlos,
        Control::Obd,
    ];

    /// A control of a capability only EEC-V ledgers declare so far (PATS, HLOS, OBD), which no
    /// EEC-IV reference ledger has.
    #[cfg(test)]
    pub fn eec_v(self) -> bool {
        matches!(self, Control::Pats | Control::Hlos | Control::Obd)
    }

    /// The capability the control needs.
    pub fn capability(self) -> Capability {
        match self {
            Control::VehicleBench => Capability::Bench,
            Control::VehicleEngine | Control::Start | Control::RoutineRunEngine => Capability::Engine,
            Control::Dashboard => Capability::Dashboard,
            Control::KeyCycle | Control::KeySwitch => Capability::KeyCycle,
            Control::Codes | Control::RunKoeo | Control::RunKoer | Control::StiSwitch => Capability::SelfTest,
            Control::Pats => Capability::Pats,
            Control::Hlos => Capability::Hlos,
            Control::Obd => Capability::Obd,
        }
    }
}

/// The tooltip when no strategy matched and the identity verdict is not ok.
pub const UNKNOWN_STRATEGY: &str = "Unknown strategy";

/// The identity card's Definition note for an image its strategy's ledger withholds the
/// definition from (F14): the strategy has one, and it is wrong for this ROM.
pub const NO_DEFINITION_FOR_ROM: &str = "No definition for this ROM";

/// The CHECK ENGINE lamp's note for a self-test profile that names no lamp output: the
/// strategy has a self-test, but no pin of its own is the lamp.
pub const NO_LAMP: &str = "No lamp output for this strategy";

/// The note of a dashboard lamp whose reading role the strategy's dashboard profile leaves out
/// (the Sequential lamps where no flag says sequential fuel is in sync): drawn disabled.
pub const NO_FLAG: &str = "No such flag in this strategy";

/// The note of a dashboard dial or bar whose reading the strategy's dashboard profile does not
/// map (the MAP dial and the boost solenoid's duty bar: boost plan B5): drawn disabled.
pub const NO_READING: &str = "No such reading in this strategy";

/// The note of the Target AFR readout and the λ tables' AFR view where the strategy's ledger
/// gives no stoichiometric ratio (`scalar.stoich`): drawn disabled.
pub const NO_STOICH: &str = "No stoichiometric ratio for this strategy";

/// The tooltip of a control whose capability the profile lacks. The bench is grouped under the
/// engine profile.
pub fn tooltip(c: Capability) -> &'static str {
    match c {
        Capability::Engine | Capability::Bench => "No engine profile for this strategy",
        Capability::Dashboard => "No dashboard profile for this strategy",
        Capability::KeyCycle => "No key-cycle profile for this strategy",
        Capability::SelfTest => "No self-test profile for this strategy",
        Capability::Dcl => "No DCL profile for this strategy",
        Capability::Definition => "No definition for this strategy",
        Capability::Pats => "No immobiliser profile for this strategy",
        Capability::Obd => "No stored-code table for this strategy",
        Capability::Hlos => "No limp-home profile for this strategy",
        Capability::Scan => "No scan profile for this strategy",
        Capability::Faults => "No wiring profile for this strategy",
        Capability::Cal | Capability::Labels | Capability::Phase => "Unknown strategy",
    }
}

/// `Ok` when the control is allowed; otherwise the tooltip of the disabled control. `matched`:
/// a strategy (a ledger or an EEC-V group) matched the image.
pub fn gate(c: Control, verdict_ok: bool, matched: bool, profile: Option<&Profile>) -> Result<(), &'static str> {
    lacks(c.capability(), verdict_ok, matched, profile).map_or(Ok(()), Err)
}

/// Why `cap` is off, or `None` when it is on. A matched profile that lacks the capability names
/// it, even where the image's code walk failed (a strategy matched by its key whose code the walk
/// cannot follow), and so does a matched strategy with no profile (an EEC-V group, whose walk the
/// 8061 identity cannot follow). "Unknown strategy" is only for a failed walk with nothing
/// matched, or a profile that declares the capability while the walk failed.
pub fn lacks(cap: Capability, verdict_ok: bool, matched: bool, profile: Option<&Profile>) -> Option<&'static str> {
    match profile {
        Some(p) if !p.has(cap) => Some(tooltip(cap)),
        None if matched => Some(tooltip(cap)),
        _ if !verdict_ok => Some(UNKNOWN_STRATEGY),
        Some(_) => None,
        None => Some(tooltip(cap)),
    }
}

/// One row of the identity card (the ROM chip's popover): its label, its value, the glossary key
/// of its tooltip, and the tooltip's second line (a missing capability's reason, or a path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdRow {
    pub label: &'static str,
    pub value: String,
    pub key: &'static str,
    pub note: String,
}

/// The mark of a capability the strategy declares.
pub const HAS: &str = "\u{2713}";

/// The card's capability rows: label, glossary key, capability.
pub const CARD_CAPABILITIES: [(&str, &str, Capability); 10] = [
    ("Definition", "id.Definition", Capability::Definition),
    ("Dashboard", "id.Dashboard", Capability::Dashboard),
    ("Self-test", "id.Self-test", Capability::SelfTest),
    ("Key cycle", "id.Key cycle", Capability::KeyCycle),
    ("Engine", "id.Engine", Capability::Engine),
    ("DCL", "id.DCL", Capability::Dcl),
    ("PATS", "id.PATS", Capability::Pats),
    ("OBD", "id.OBD", Capability::Obd),
    ("HLOS", "id.HLOS", Capability::Hlos),
    ("Scan", "id.Scan", Capability::Scan),
];

/// The strategy's names as the card shows them: its short name, then the strategy in brackets
/// when the two differ.
pub fn strategy_text(s: StrategyRef) -> String {
    if s.short_name() == s.strategy() { s.short_name().to_string() } else { format!("{} ({})", s.short_name(), s.strategy()) }
}

/// The vehicle as the card shows it: the summary of the application that covers the image
/// (`image_sha`, by its member), else of the strategy's first (an image added to a library
/// strategy beside its ROM is covered by none of the library's own), cut at its first `;`;
/// [`NO_VALUE`] when there is none or it is not known.
pub fn vehicle_text(s: StrategyRef, image_sha: &str) -> String {
    // Every member that is this image (a copy written beside its ROM repeats a library member).
    let members: Vec<&str> = match s {
        StrategyRef::Ledger(l) => l.members.iter().filter(|m| m.sha256.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(image_sha))).map(|m| m.id.as_str()).collect(),
        StrategyRef::Group(g) => g.members.iter().filter(|m| m.sha256.eq_ignore_ascii_case(image_sha)).map(|m| m.id.as_str()).collect(),
    };
    let apps = &s.description().applications;
    let covers = |a: &&eec_emu::ledger::Application| a.members.as_ref().is_none_or(|ms| ms.iter().any(|m| members.contains(&m.as_str())));
    let app = apps.iter().find(covers).filter(|_| !members.is_empty()).or(apps.first());
    let text = app.map(|a| a.summary.split(';').next().unwrap_or("")).unwrap_or_default();
    known_clauses(text)
}

/// A summary without its comma-separated clauses that say "unknown" in any case ("engine
/// unknown" is a gap, not a fact for the card; build plan D20); [`NO_VALUE`] when nothing is
/// left. A comma inside parentheses splits nothing a kept clause loses: the kept clauses are
/// joined again with ", ".
pub fn known_clauses(text: &str) -> String {
    let kept: Vec<&str> = text.split(',').map(str::trim).filter(|c| !c.is_empty() && !c.to_lowercase().contains("unknown")).collect();
    if kept.is_empty() { NO_VALUE.into() } else { kept.join(", ") }
}

/// The Ledger row's value for `state`.
pub fn ledger_text(state: LedgerState) -> &'static str {
    match state {
        LedgerState::None => NO_VALUE,
        LedgerState::Beside => "Beside ROM",
        LedgerState::Library => "Library",
        LedgerState::Written => "Written",
        LedgerState::Memory => "This session",
        LedgerState::Mismatch => "Does not match",
        LedgerState::Orphan => "Parent not found",
    }
}

/// The chip's mark for a strategy file that is not used as found, with its tooltip.
pub fn chip_mark(state: LedgerState) -> Option<&'static str> {
    match state {
        LedgerState::Mismatch => Some("Ledger does not match this ROM"),
        LedgerState::Orphan => Some("Parent ledger not found"),
        _ => None,
    }
}

/// The identity card of the loaded image (`docs/plans/ledger-beside-rom.md` U6): Strategy,
/// Vehicle, Ledger, Library, then one row per capability (a tick, or [`NO_VALUE`] with the
/// reason the matching controls give). Text only: nothing here is a control.
pub fn identity_rows(m: &Machine) -> Vec<IdRow> {
    let row = |label, value: String, key, note: String| IdRow { label, value, key, note };
    let sha = &m.found.sha256;
    let roots = m.library_roots();
    let mut rows = vec![
        row("Strategy", m.strategy.as_ref().map_or(NO_VALUE.into(), |s| strategy_text(s.as_ref())), "id.Strategy", String::new()),
        row("Vehicle", m.strategy.as_ref().map_or(NO_VALUE.into(), |s| vehicle_text(s.as_ref(), sha)), "id.Vehicle", String::new()),
        row("Ledger", ledger_text(m.found.state).into(), "id.Ledger", m.found.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
        row("Library", roots.len().to_string(), "id.Library", roots.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")),
    ];
    for (label, key, cap) in CARD_CAPABILITIES {
        // Gate: the card's capability rows read every declared capability, dcl included (D19).
        let why = match lacks(cap, m.verdict_ok, m.strategy.is_some(), m.profile()) {
            None if cap == Capability::Definition && m.definition_withheld => Some(NO_DEFINITION_FOR_ROM),
            why => why,
        };
        let (value, note) = match why {
            None => (HAS.to_string(), String::new()),
            Some(why) => (NO_VALUE.to_string(), why.to_string()),
        };
        rows.push(row(label, value, key, note));
    }
    rows
}

/// The tooltip of a scan-tool control the link refuses (scan-tool plan §3.3).
pub fn scan_refusal(r: ScanRefusal) -> &'static str {
    match r {
        ScanRefusal::FlashCodesOnly => "The self-test connector carries flash codes",
        ScanRefusal::NoPids => "No PIDs in the DCL profile",
        ScanRefusal::NoScanProfile => "No scan profile for this strategy",
        ScanRefusal::ModeNotTraced(_) => "Not in this strategy's scan profile",
        ScanRefusal::NoPending => "No pending codes on this link",
        ScanRefusal::NoFreezeFrame => "No freeze frame on this link",
        ScanRefusal::NoClear => "No clear command in the DCL profile",
        ScanRefusal::NoSelfTest => "No self-test on this link",
    }
}

/// Without a scan link.
pub const NO_SCAN_LINK: &str = "No scan link for this strategy";
/// A request before Connect.
pub const NOT_CONNECTED: &str = "Not connected";
/// A request to an unpowered module.
pub const UNPOWERED: &str = "The ECU is unpowered";

/// Whether the scan tool's `op` may run: `offer` the link chosen (`None`: the strategy has
/// none), `plugged` the tool into it, `connected` on it, `powered` the module (scan-tool plan
/// §3.3). `Ok`, or the disabled control's tooltip.
pub fn scan_gate(op: ScanOp, offer: Option<&LinkOffer>, plugged: bool, connected: bool, powered: bool) -> Result<(), &'static str> {
    let offer = offer.ok_or(NO_SCAN_LINK)?;
    offer.offers(op).map_err(scan_refusal)?;
    match op {
        ScanOp::Disconnect if !plugged => Err(NOT_CONNECTED),
        ScanOp::Disconnect => Ok(()),
        _ if !powered && offer.kind != LinkKind::SelfTest => Err(UNPOWERED),
        ScanOp::Connect => Ok(()),
        _ if !connected => Err(NOT_CONNECTED),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    /// Every scan operation against each state, for a DCL-only, an SCP and an STO-only link and
    /// for a strategy with none (scan-tool SC5).
    #[test]
    fn scan_gate_gives_each_reason() {
        use eec_emu::session::{LinkKind, LinkOffer, ScanOp, ScanRefusal};
        const OPS: [ScanOp; 7] = [ScanOp::Connect, ScanOp::Disconnect, ScanOp::Live, ScanOp::Codes, ScanOp::Clear, ScanOp::FreezeFrame, ScanOp::Raw];
        let offer = |kind, refused: &[(ScanOp, ScanRefusal)]| LinkOffer { kind, ops: OPS.iter().map(|&o| (o, refused.iter().find(|(r, _)| *r == o).map_or(Ok(()), |(_, w)| Err(*w)))).collect(), pending: Ok(()) };
        let dcl = offer(LinkKind::Dcl, &[(ScanOp::FreezeFrame, ScanRefusal::NoFreezeFrame), (ScanOp::Clear, ScanRefusal::NoClear)]);
        let scp = offer(LinkKind::Scp, &[]);
        let sto: Vec<(ScanOp, ScanRefusal)> = OPS[2..].iter().map(|&o| (o, ScanRefusal::FlashCodesOnly)).collect();
        let sto = offer(LinkKind::SelfTest, &sto);
        for op in OPS {
            assert_eq!(scan_gate(op, None, false, false, true), Err(NO_SCAN_LINK), "{op:?}");
        }
        for o in [&dcl, &scp] {
            assert_eq!(scan_gate(ScanOp::Connect, Some(o), false, false, true), Ok(()));
            assert_eq!(scan_gate(ScanOp::Connect, Some(o), false, false, false), Err(UNPOWERED));
            assert_eq!(scan_gate(ScanOp::Disconnect, Some(o), false, false, true), Err(NOT_CONNECTED));
            assert_eq!(scan_gate(ScanOp::Disconnect, Some(o), true, true, false), Ok(()), "unplug an unpowered module");
            assert_eq!(scan_gate(ScanOp::Disconnect, Some(o), true, false, true), Ok(()), "unplug a tool that is not connected");
            assert_eq!(scan_gate(ScanOp::Live, Some(o), false, false, true), Err(NOT_CONNECTED));
            assert_eq!(scan_gate(ScanOp::Live, Some(o), true, true, false), Err(UNPOWERED));
            assert_eq!(scan_gate(ScanOp::Live, Some(o), true, true, true), Ok(()));
            assert_eq!(scan_gate(ScanOp::Raw, Some(o), true, true, true), Ok(()));
        }
        assert_eq!(scan_gate(ScanOp::FreezeFrame, Some(&dcl), true, true, true), Err("No freeze frame on this link"));
        assert_eq!(scan_gate(ScanOp::Clear, Some(&dcl), true, true, true), Err("No clear command in the DCL profile"));
        assert_eq!(scan_gate(ScanOp::Connect, Some(&sto), false, false, false), Ok(()), "the connector needs no power");
        for op in [ScanOp::Live, ScanOp::Codes, ScanOp::Raw] {
            assert_eq!(scan_gate(op, Some(&sto), true, true, true), Err("The self-test connector carries flash codes"));
        }
    }

    use super::*;

    /// P6 (UI half): with no profile every control is refused with its capability's tooltip, and
    /// an identity verdict that is not ok gives "Unknown strategy" first, profile or not.
    #[test]
    fn no_ledger_disables_every_gated_control() {
        let want = |c: Control| match c {
            Control::VehicleBench | Control::VehicleEngine | Control::Start | Control::RoutineRunEngine => "No engine profile for this strategy",
            Control::Dashboard => "No dashboard profile for this strategy",
            Control::KeyCycle | Control::KeySwitch => "No key-cycle profile for this strategy",
            Control::Codes | Control::RunKoeo | Control::RunKoer | Control::StiSwitch => "No self-test profile for this strategy",
            Control::Pats => "No immobiliser profile for this strategy",
            Control::Hlos => "No limp-home profile for this strategy",
            Control::Obd => "No stored-code table for this strategy",
        };
        let gufb = &crate::test_library::gufb().profile;
        for c in Control::ALL {
            assert_eq!(gate(c, true, false, None), Err(want(c)), "{c:?}");
            assert_eq!(gate(c, false, false, None), Err(UNKNOWN_STRATEGY), "{c:?}");
            // GUFB (EEC-IV) has every control's capability but the EEC-V ones (PATS, HLOS, OBD),
            // which it names first.
            let eecv = c.eec_v();
            assert_eq!(gate(c, false, true, Some(gufb)), Err(if eecv { want(c) } else { UNKNOWN_STRATEGY }), "{c:?}");
            assert_eq!(gate(c, true, true, Some(gufb)), if eecv { Err(want(c)) } else { Ok(()) }, "{c:?}");
            // A matched strategy with no profile (an EEC-V group) names the capability.
            assert_eq!(gate(c, false, true, None), Err(want(c)), "{c:?}");
            assert_eq!(gate(c, true, true, None), Err(want(c)), "{c:?}");
        }
    }

    /// A profile with one capability removed refuses exactly the controls of that capability.
    #[test]
    fn each_control_follows_its_capability() {
        let gufb = &crate::test_library::gufb().profile;
        for cap in [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine] {
            let mut p = gufb.clone();
            p.capabilities.retain(|c| *c != cap);
            for c in Control::ALL {
                let want = if c.capability() == cap || !gufb.has(c.capability()) { Err(tooltip(c.capability())) } else { Ok(()) };
                assert_eq!(gate(c, true, true, Some(&p)), want, "{cap} {c:?}");
            }
        }
    }

    /// Every repository ledger gates each control by its own profile; a strategy matched by its
    /// key whose code walk fails (P3MA) names the missing capability, not "Unknown strategy".
    #[test]
    fn every_strategy_gates_by_its_profile() {
        let lib = crate::test_library::library();
        assert!(lib.ledgers.len() > 40);
        for l in &lib.ledgers {
            for c in Control::ALL {
                let want = if l.profile.has(c.capability()) { Ok(()) } else { Err(tooltip(c.capability())) };
                assert_eq!(gate(c, true, true, Some(&l.profile)), want, "{} {c:?}", l.strategy);
                if !l.profile.has(c.capability()) {
                    assert_eq!(gate(c, false, true, Some(&l.profile)), want, "{} {c:?}: the profile's reason first", l.strategy);
                }
            }
        }
        let p3ma = lib.ledgers.iter().find(|l| l.strategy == "P3MA").expect("P3MA");
        for c in Control::ALL {
            assert_eq!(gate(c, false, true, Some(&p3ma.profile)), Err(tooltip(c.capability())), "P3MA {c:?}");
            assert_eq!(gate(c, false, false, None), Err(UNKNOWN_STRATEGY), "{c:?}");
        }
    }

    /// The card's rows for A9L, A9P (a stub), X1L (DCL only), P3MA (its walk fails), a ledger
    /// written beside a copy, and an image no ledger names.
    #[test]
    fn identity_rows_for_a9l_a9p_x1l_p3ma_written_and_none() {
        use crate::machine::tests::{a9l_copy, spin_rom, temp_dir};
        use crate::machine::Rom;
        let corpus = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let open = |rel: &str| {
            let mut m = crate::test_library::machine();
            m.load(Rom::from_path(corpus.join(rel)).unwrap()).unwrap();
            m
        };
        let view = |m: &Machine| identity_rows(m).into_iter().map(|r| (r.label, r.value)).collect::<Vec<_>>();
        let caps = |rows: &[(&str, String)]| rows[4..].iter().map(|(_, v)| if v == HAS { '+' } else { '-' }).collect::<String>();
        let a9l = view(&open("GUFB/roms/A9L.bin"));
        assert_eq!(a9l[..3], [("Strategy", "A9L (GUFB)".into()), ("Vehicle", "Mustang 5.0 Fox, MAF, manual".into()), ("Ledger", "Beside ROM".into())]);
        assert_eq!(caps(&a9l), "+++++-----");
        let a9p_m = open("d444a58c/roms/A9P.BIN");
        let a9p = view(&a9p_m);
        assert_eq!(a9p[0].1, "A9P (d444a58c)");
        assert_eq!(caps(&a9p), "----------");
        let rows = identity_rows(&a9p_m);
        assert_eq!(rows[9].note, "No DCL profile for this strategy");
        assert_eq!(rows[4].note, "No definition for this strategy");
        assert_eq!(rows[2].note, corpus.join("d444a58c/ledger.toml").display().to_string(), "the file in the tooltip");
        assert_eq!(caps(&view(&open("b35a6967/roms/X1L.bin"))), "-----+----");
        let p3ma_m = open("P3MA/roms/P3M.bin");
        // 8065 code has a key since EEC-V V3b: the identity verdict is ok, and P3MA's stub
        // ledger (no capability) is matched by it.
        assert!(p3ma_m.verdict_ok);
        let p3ma = identity_rows(&p3ma_m);
        assert!(p3ma[4..].iter().all(|r| r.value == NO_VALUE && r.note.starts_with("No ")), "{p3ma:?}");
        // Written beside a copy, with the library: the parent's vehicle covers the new member.
        let dir = temp_dir("rows");
        let rom = a9l_copy(&dir);
        let mut m = crate::test_library::machine();
        m.set_index(Some(&dir.join("index")));
        m.load(Rom::from_path(rom).unwrap()).unwrap();
        let written = view(&m);
        assert_eq!(written[..3], a9l[..2].iter().cloned().chain([("Ledger", "Written".to_string())]).collect::<Vec<_>>()[..]);
        assert_eq!(caps(&written), "+++++-----");
        let _ = std::fs::remove_dir_all(dir);
        // No ledger at all.
        let mut none = Machine::default();
        none.load(spin_rom()).unwrap();
        let rows = view(&none);
        assert_eq!(rows[..4], [("Strategy", NO_VALUE.into()), ("Vehicle", NO_VALUE.into()), ("Ledger", NO_VALUE.into()), ("Library", "0".into())]);
        assert_eq!(caps(&rows), "----------");
    }

    /// An EEC-V image opened by its own path with the library matches its ledger (the groups are
    /// ledgers since EEC-V V3c): the chip and the card name it, the Ledger row says where it came
    /// from, and every gated control and capability row gives the capability's reason (the
    /// ledgers are stubs but for NGIC9's PATS profile and stored codes, V4d and V4f), not "Unknown
    /// strategy".
    #[test]
    fn eec_v_ledger_card() {
        use crate::machine::Rom;
        let corpus = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        for rel in ["CQAB1/roms/XDT2.BIN", "NGIC9/roms/12BE_NGIC9B3.256k.bin"] {
            let mut m = crate::test_library::machine();
            m.load(Rom::from_path(corpus.join(rel)).unwrap()).unwrap();
            assert!(matches!(&m.strategy, Some(eec_emu::ledger::Strategy::Ledger(l)) if l.aliases.iter().any(|a| a.starts_with("eecv-"))), "{rel}");
            let p = m.profile().cloned().expect("a profile");
            let pats = rel.starts_with("NGIC9");
            assert!(m.verdict_ok && p.capabilities == if pats { vec![Capability::Pats, Capability::Obd] } else { vec![] }, "{rel}");
            for c in Control::ALL {
                assert_eq!(m.gate(c), if p.has(c.capability()) { Ok(()) } else { Err(tooltip(c.capability())) }, "{rel} {c:?}");
            }
            let rows = identity_rows(&m);
            assert_ne!(rows[0].value, NO_VALUE, "{rel}");
            for (r, (label, _, cap)) in rows[4..].iter().zip(CARD_CAPABILITIES).filter(|(_, (_, _, cap))| !p.has(*cap)) {
                assert_eq!((r.label, r.value.as_str(), r.note.as_str()), (label, NO_VALUE, tooltip(cap)), "{rel}");
            }
            assert!(rows.iter().all(|r| r.note != UNKNOWN_STRATEGY), "{rel}");
        }
    }

    /// V4a: the card has the capability rows (PATS, OBD and HLOS after DCL, Scan since scan-tool
    /// SC3), each with its definition, and XDT2's (a stub ledger) gives each new row its reason;
    /// the fourteen rows fit under the toolbar of the least window (560 px) in every theme.
    #[test]
    fn card_has_ten_rows_and_fits() {
        use crate::machine::Rom;
        assert_eq!(CARD_CAPABILITIES.len(), 10);
        assert_eq!(CARD_CAPABILITIES[6..].iter().map(|(l, k, _)| (*l, *k)).collect::<Vec<_>>(), [("PATS", "id.PATS"), ("OBD", "id.OBD"), ("HLOS", "id.HLOS"), ("Scan", "id.Scan")]);
        for (_, key, _) in CARD_CAPABILITIES {
            assert!(!crate::glossary::text(key).is_empty(), "{key}");
        }
        let corpus = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut m = crate::test_library::machine();
        m.load(Rom::from_path(corpus.join("CQAB1/roms/XDT2.BIN")).unwrap()).unwrap();
        let rows = identity_rows(&m);
        assert_eq!(rows.len(), 14);
        let notes: Vec<&str> = rows[10..].iter().map(|r| r.note.as_str()).collect();
        assert_eq!(notes, ["No immobiliser profile for this strategy", "No stored-code table for this strategy", "No limp-home profile for this strategy", "No scan profile for this strategy"]);
        for t in crate::theme::THEMES {
            let h = rows.len() as f32 * (t.t_ui * 1.25 + 4.0);
            assert!(h + 2.0 * 40.0 <= 560.0, "{h} px");
        }
    }

    /// The Vehicle row: the summary cut at its first `;` (so no aside reaches the card), and
    /// nothing for a summary that is not known.
    #[test]
    fn vehicle_row_is_the_summary_up_to_its_first_semicolon() {
        let lib = crate::test_library::library();
        let vet1 = lib.ledgers.iter().find(|l| l.short_name == "VET1" || l.strategy == "50a1cbf8").expect("VET1");
        assert_eq!(vehicle_text(StrategyRef::Ledger(vet1), ""), "1994 Ford Explorer 4.0 OHV V6, automatic");
        for l in &lib.ledgers {
            let v = vehicle_text(StrategyRef::Ledger(l), "");
            assert!(!v.contains(';') && !v.contains("UNKNOWN"), "{}: {v}", l.strategy);
        }
        assert!(lib.groups.is_empty(), "the EEC-V groups are ledgers since EEC-V V3c");
    }

    /// D20: a clause that says "unknown" in any case is dropped, the rest kept (commas inside
    /// parentheses survive); only a summary with nothing else gives the empty value. RUTH's card
    /// (ATAFF's ledger) has no gap text.
    #[test]
    fn ataff_card_has_no_gap_text() {
        assert_eq!(known_clauses("Mondeo Mk2 (Europe, Genk-built 1996), engine unknown"), "Mondeo Mk2 (Europe, Genk-built 1996)");
        assert_eq!(known_clauses("UNKNOWN"), NO_VALUE);
        assert_eq!(known_clauses("Unknown vehicle, unknown engine"), NO_VALUE);
        assert_eq!(known_clauses("1994 Ford Explorer 4.0 OHV V6, automatic"), "1994 Ford Explorer 4.0 OHV V6, automatic");
        let lib = crate::test_library::library();
        let ataff = lib.ledgers.iter().find(|l| l.short_name == "ATAFF").expect("ATAFF's ledger");
        let v = vehicle_text(StrategyRef::Ledger(ataff), "");
        assert!(v.starts_with("Mondeo Mk2") && v.contains("(Europe, Genk-built 1996)") && !v.to_lowercase().contains("unknown"), "{v}");
    }
}
