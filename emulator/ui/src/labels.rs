//! Names for pins and channels: the strategy's ledger signals where its image matches a ledger
//! (chosen by strategy identity, not by file name), generic names elsewhere.

use eec_emu::ledger::StrategyLedger;
use std::sync::{Arc, Mutex, OnceLock, Weak};

#[cfg(test)]
use eec_emu::identity::StrategyKey;

/// `N` pin names, shared: `names[i]` is a `&str`, and they compare with an array of `&str`.
#[derive(Clone, Debug, PartialEq)]
pub struct Names<const N: usize>(pub [Arc<str>; N]);

impl<const N: usize> Names<N> {
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|s| &**s)
    }

}

impl<const N: usize> std::ops::Index<usize> for Names<N> {
    type Output = str;
    fn index(&self, i: usize) -> &str {
        &self.0[i]
    }
}

impl<const N: usize> PartialEq<[&str; N]> for Names<N> {
    fn eq(&self, other: &[&str; N]) -> bool {
        self.iter().eq(other.iter().copied())
    }
}

/// Names, shared (`Arc<str>`): built from a ledger, they outlive it as long as a holder keeps
/// them, and nothing is leaked.
#[derive(Debug, PartialEq)]
pub struct Labels {
    /// The strategy's short name, or "generic".
    pub name: Arc<str>,
    /// A/D channels 0-F.
    pub ad: Names<16>,
    /// HSI pins 0-7.
    pub hsi: Names<8>,
    /// HSO channels 0-15.
    pub hso: Names<16>,
    /// LSO port (SFR 02) bits 0-7.
    pub lso: Names<8>,
    /// Bidirectional port (SFR 03) bits 0-7.
    pub bidi: Names<8>,
    /// DUCE duty-cycle channels 0-7.
    pub dco: Names<8>,
}

const GENERIC_AD: [&str; 16] = ["AD0", "AD1", "AD2", "AD3", "AD4", "AD5", "AD6", "AD7", "AD8", "AD9", "ADA", "ADB", "ADC", "ADD", "ADE", "ADF"];
const GENERIC_HSI: [&str; 8] = ["HSI0", "HSI1", "HSI2", "HSI3", "HSI4", "HSI5", "HSI6", "HSI7"];
const GENERIC_HSO: [&str; 16] = ["HSO0", "HSO1", "HSO2", "HSO3", "HSO4", "HSO5", "HSO6", "HSO7", "HSO8", "HSO9", "HSO10", "HSO11", "HSO12", "HSO13", "HSO14", "HSO15"];
const GENERIC_LSO: [&str; 8] = ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "LSO5", "LSO6", "LSO7"];
const GENERIC_BIDI: [&str; 8] = ["BIDI0", "BIDI1", "BIDI2", "BIDI3", "BIDI4", "BIDI5", "BIDI6", "BIDI7"];
const GENERIC_DCO: [&str; 8] = ["DCO0", "DCO1", "DCO2", "DCO3", "DCO4", "DCO5", "DCO6", "DCO7"];

/// The generic names (no ledger).
pub fn generic() -> Arc<Labels> {
    static G: OnceLock<Arc<Labels>> = OnceLock::new();
    G.get_or_init(|| {
        fn names<const N: usize>(n: &[&str; N]) -> Names<N> {
            Names(std::array::from_fn(|i| Arc::from(n[i])))
        }
        Arc::new(Labels {
            name: Arc::from("generic"),
            ad: names(&GENERIC_AD),
            hsi: names(&GENERIC_HSI),
            hso: names(&GENERIC_HSO),
            lso: names(&GENERIC_LSO),
            bidi: names(&GENERIC_BIDI),
            dco: names(&GENERIC_DCO),
        })
    })
    .clone()
}

/// The ledger's names: its short name, and each pin's signal `display` name (the generic name
/// where it names none, or where the ledger does not declare `labels`).
fn from_ledger(l: &StrategyLedger) -> Labels {
    fn pick<const N: usize>(generic: &[&str; N], named: Option<&[Option<String>; N]>) -> Names<N> {
        Names(std::array::from_fn(|i| Arc::from(named.and_then(|n| n[i].as_deref()).unwrap_or(generic[i]))))
    }
    let n = l.profile.labels.as_ref();
    Labels {
        name: Arc::from(l.short_name.as_str()),
        ad: pick(&GENERIC_AD, n.map(|n| &n.ad)),
        hsi: pick(&GENERIC_HSI, n.map(|n| &n.hsi)),
        hso: pick(&GENERIC_HSO, n.map(|n| &n.hso)),
        lso: pick(&GENERIC_LSO, n.map(|n| &n.lso)),
        bidi: pick(&GENERIC_BIDI, n.map(|n| &n.bidi)),
        dco: pick(&GENERIC_DCO, n.map(|n| &n.dco)),
    }
}

/// The labels of `ledger`, built once per ledger while it lives (a ledger dropped with a
/// reloaded library takes its cache entry with it); generic names for no ledger.
// Gate: CONSUMERS[labels] "ui Labels".
pub fn for_ledger(ledger: Option<&Arc<StrategyLedger>>) -> Arc<Labels> {
    static BUILT: Mutex<Vec<(Weak<StrategyLedger>, Arc<Labels>)>> = Mutex::new(Vec::new());
    let Some(l) = ledger else { return generic() };
    let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
    built.retain(|(w, _)| w.strong_count() > 0);
    if let Some((_, labels)) = built.iter().find(|(w, _)| w.upgrade().is_some_and(|x| Arc::ptr_eq(&x, l))) {
        return labels.clone();
    }
    let labels = Arc::new(from_ledger(l));
    built.push((Arc::downgrade(l), labels.clone()));
    labels
}

/// The labels for an image's strategy ([`eec_emu::identity::Identity::key`]) in the repository's
/// ledgers: that ledger's for its key, generic names elsewhere.
#[cfg(test)]
pub fn for_strategy(key: StrategyKey) -> Arc<Labels> {
    for_ledger(crate::test_library::library().by_key(key))
}

/// Interrupt mask / pending bits 0-7 (vector 0x2010 + 2*bit).
pub const INT_BITS: [&str; 8] = ["HSO2", "TMR", "A/D", "HSI DAT", "EXT", "HSO1", "HSI1", "HSI0"];

/// I/O status (SFR 0A) bits 0-7, as the core models them (SM Table 5-3): HSO file full, HSI FIFO
/// 8+ entries, HSI data ready, A/D done, in interrupt service, level in service; b6-7 always read
/// as one.
pub const IOS_BITS: [&str; 8] = ["HSO full", "HSI ovf", "HSI rdy", "A/D rdy", "In svc", "Svc hi", "b6", "b7"];

/// The 8065's 40 interrupt sources, by priority (0 highest; FACT: HWREF Table 6-19, 6-20):
/// HSO codes 00-0F (pins 0-9, expander pins A-F), the I/O sources, HSO codes 10-1F. The glossary
/// key of priority p is `int65.NAME`.
pub const INT65_SOURCES: [&str; 40] = [
    "HSO 0", "HSO 1", "HSO 2", "HSO 3", "HSO 4", "HSO 5", "HSO 6", "HSO 7", "HSO 8", "HSO 9",
    "HSO A", "HSO B", "HSO C", "HSO D", "HSO E", "HSO F",
    "FIFO half", "INT pin", "HSI0", "HSI data", "HSI1", "A/D done", "Timed A/D done", "Alt timer ovf",
    "Timed A/D start", "Alt timer reset", "Counter 1", "Counter 2", "Counter 3", "Counter 4",
    "Soft 16", "Soft 17", "Soft 18", "Soft 19", "Soft 1A", "Soft 1B", "Soft 1C", "Soft 1D", "Soft 1E", "Soft 1F",
];

/// The 8065's I/O status (0A) bits 0-7 (FACT: HWREF Fig 6-33, Table 6-21).
pub const IOS65_BITS: [&str; 8] = ["CAM full", "HSI ovf", "HSI rdy", "A/D rdy", "Expansion", "HSO read", "Timed A/D", "HSO hold"];

/// SFR names for 02-0F (index = address - 2).
pub const SFR_NAMES: [&str; 14] = [
    "LSO",
    "BIDI",
    "A/D lo / cmd",
    "A/D hi / WD",
    "Timer lo",
    "Timer hi",
    "Int mask",
    "Int pending",
    "I/O status",
    "HSI sample",
    "HSI mask",
    "HSI data / HSO cmd",
    "HSI/HSO time lo",
    "HSI/HSO time hi",
];

pub fn sfr_name(addr: usize) -> Option<&'static str> {
    addr.checked_sub(2).and_then(|i| SFR_NAMES.get(i)).copied()
}

/// 8065 SFR names for 00-23 (index = address), each byte's read and write by width where they
/// differ (FACT: HWREF Table 6-5, `research/05-hardware-io/io-timing.md` "8065 ... differences").
/// The glossary key of address `XX` is `sfr65.XX`.
pub const SFR65_NAMES: [&str; 0x24] = [
    "Zero lo",
    "Zero hi",
    "LSO",
    "BIDI",
    "A/D lo / cmd",
    "A/D hi / WD",
    "Timer lo",
    "Timer mid / timed A/D",
    "I/O mask",
    "I/O pending",
    "I/O status / expansion",
    "HSI sample",
    "HSI mask",
    "HSI data / HSO cmd",
    "HSI/HSO time lo",
    "HSI/HSO time hi / timed A/D",
    "HSO pending 1 lo",
    "HSO pending 1 hi / bank select",
    "HSO mask 1 lo",
    "HSO mask 1 hi / timer hi",
    "HSO pending 2 lo",
    "HSO pending 2 hi / LSI A",
    "HSO mask 2 lo",
    "HSO mask 2 hi / LSI B",
    "HSO state lo",
    "HSO state hi / LSI C",
    "HSI edge mode",
    "HSO slots used",
    "HSO time/count lo",
    "HSO time/count hi / LSI D",
    "HSO last slot",
    "HSO slot select",
    "SP lo",
    "SP hi",
    "ASP lo",
    "ASP hi",
];

/// The SFR name of register `addr` on a CPU of `kind`: 02-0F on an 8061, 00-23 on an 8065.
pub fn sfr_name_for(kind: eec_emu::CpuKind, addr: usize) -> Option<&'static str> {
    match kind {
        eec_emu::CpuKind::I8061 => sfr_name(addr),
        eec_emu::CpuKind::I8065 => SFR65_NAMES.get(addr).copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_library::{gufb, gufb_files, library};

    fn gufb_key() -> StrategyKey {
        gufb().key
    }

    #[test]
    fn preset_from_strategy() {
        use eec_emu::identity::{StrategyId, IDENTITY_SCHEME};
        assert_eq!(&*for_strategy(gufb_key()).name, "A9L");
        assert_eq!(gufb_key().scheme, IDENTITY_SCHEME);
        // Another strategy, or the GUFB id under another scheme, gets the generic names.
        assert_eq!(&*for_strategy(StrategyKey { id: StrategyId(gufb_key().id.0 ^ 1), ..gufb_key() }).name, "generic");
        assert_eq!(&*for_strategy(StrategyKey { scheme: gufb_key().scheme + 1, ..gufb_key() }).name, "generic");
        assert_eq!(sfr_name(0x02), Some("LSO"));
        assert_eq!(sfr_name(0x04), Some("A/D lo / cmd"));
        assert_eq!(sfr_name(0x0F), Some("HSI/HSO time hi"));
        assert_eq!(sfr_name(0x10), None);
        assert_eq!(sfr_name(0x00), None);
    }

    /// The GUFB ledger's pin names, MIL line and KAM range are the hand-written A9L preset's on
    /// `ecfc395`, frozen here (its placeholders "spare", "-" and "?" are pins the ledger leaves
    /// unnamed).
    #[test]
    fn ledger_names_match_the_frozen_a9l_preset() {
        const AD: [&str; 16] = ["TAR", "VCAL", "VPWR", "OCC", "SCCS", "EGO2", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "spare", "spare", "spare"];
        const HSI: [&str; 8] = ["PIP", "KI", "BP", "STI", "-", "CID", "VSS", "IDM"];
        const LSO: [&str; 8] = ["SCVAC", "DOL", "EVR", "ISC", "SCVNT", "MIL", "ACC/WD", "FP"];
        const BIDI: [&str; 8] = ["?", "CANP", "SHIFT", "AM1", "AM2", "FAN", "FANHI", "?"];
        let l = library().by_key(gufb_key()).unwrap();
        let n = l.profile.labels.as_ref().unwrap();
        let same = |what: &str, preset: &[&str], got: &[Option<String>]| {
            assert_eq!(preset.len(), got.len(), "{what}");
            for (i, (p, g)) in preset.iter().zip(got).enumerate() {
                let want = if matches!(*p, "spare" | "-" | "?") { None } else { Some(*p) };
                assert_eq!(g.as_deref(), want, "{what}{i}");
            }
        };
        same("AD", &AD, &n.ad);
        same("HSI", &HSI, &n.hsi);
        same("LSO", &LSO, &n.lso);
        same("BIDI", &BIDI, &n.bidi);
        assert_eq!(l.short_name, "A9L");
        assert_eq!(l.profile.self_test.as_ref().unwrap().mil_bit, Some(5));
        assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.ranges().to_vec()), Some(vec![0x0700..=0x07FF]));
        assert!(l.profile.bench.is_some());
    }

    /// U1: the labels come from the ledger: GUFB's short name and its signals' display names on
    /// their pins (generic names where it names none); a key with no ledger gets "generic".
    #[test]
    fn labels_from_the_ledger() {
        use eec_emu::identity::StrategyId;
        let l = for_strategy(gufb_key());
        assert_eq!(&*l.name, "A9L");
        assert_eq!(l.ad, ["TAR", "VCAL", "VPWR", "OCC", "SCCS", "EGO2", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "ADD", "ADE", "ADF"]);
        assert_eq!(l.hsi, ["PIP", "KI", "BP", "STI", "HSI4", "CID", "VSS", "IDM"]);
        assert_eq!(l.hso, generic().hso, "GUFB's HSO signals name no display");
        assert_eq!(l.lso, ["SCVAC", "DOL", "EVR", "ISC", "SCVNT", "MIL", "ACC/WD", "FP"]);
        assert_eq!(l.bidi, ["BIDI0", "CANP", "SHIFT", "AM1", "AM2", "FAN", "FANHI", "BIDI7"]);
        // Built once: the same labels each time.
        assert!(Arc::ptr_eq(&l, &for_strategy(gufb_key())));
        assert_eq!(&*for_strategy(StrategyKey { id: StrategyId(1), ..gufb_key() }).name, "generic");
        assert!(Arc::ptr_eq(&for_ledger(None), &generic()));
    }

    /// M1 (UI half): a ledger loaded from another directory (a GUFB copy with short name A9X)
    /// gets labels of its own carrying its name; the repository's GUFB keeps its own.
    #[test]
    fn labels_follow_a_directory_ledger() {
        use eec_emu::ledger::Registry;
        let (text, sig) = gufb_files();
        let root = std::env::temp_dir().join(format!("eec-ui-ledgers-{}", std::process::id()));
        let dir = root.join("GUFB");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("code.sig"), sig).unwrap();
        std::fs::write(dir.join("ledger.toml"), text.replacen("short_name = \"A9L\"", "short_name = \"A9X\"", 1)).unwrap();
        let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{e:?}"));
        let l = reg.by_key(gufb_key()).unwrap();
        assert_eq!(&*for_ledger(Some(l)).name, "A9X");
        assert!(Arc::ptr_eq(&for_ledger(Some(l)), &for_ledger(Some(l))), "built once");
        assert_eq!(&for_ledger(Some(l)).hsi[3], "STI");
        assert_eq!(&*for_strategy(gufb_key()).name, "A9L", "the repository's ledger is unchanged");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The HSO chips follow the ledger: ANY1's channels under its signals' display names (HSO 5
    /// is SAW), the rest generic; GUFB's HSO signals name no `display`, so its chips stay
    /// generic.
    #[test]
    fn hso_names_follow_the_ledger() {
        let any1 = library().ledgers.iter().find(|l| l.strategy == "58665f2f").expect("the ANY1 ledger");
        let l = for_ledger(Some(any1));
        assert_eq!(&*l.name, "ANY1");
        assert_eq!(&l.hso[5], "SAW");
        assert_eq!(l.hso, ["HSO0", "TCC", "DOL", "HSO3", "KTS", "SAW", "INJ1", "INJ2", "ISC", "STO", "HSO10", "HSO11", "HSO12", "HSO13", "HSO14", "HSO15"]);
        assert_eq!(l.hsi, ["PIP", "KI", "BP", "STI", "A/C", "VSS", "CID", "IDM"]);
        assert_eq!(for_strategy(gufb_key()).hso, generic().hso);
        assert!(crate::controls::HSO_CHANNELS <= generic().hso.0.len());
    }
}
