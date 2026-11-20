//! Names for pins and channels: the strategy's ledger signals where its image matches a ledger
//! (chosen by strategy identity, not by file name), generic names elsewhere.

use eec_emu::ledger::{Registry, StrategyLedger};
use std::sync::{Mutex, OnceLock};

#[cfg(test)]
use eec_emu::{identity::StrategyKey, tables};

pub struct Labels {
    /// The strategy's short name, or "generic".
    pub name: &'static str,
    /// A/D channels 0-F.
    pub ad: [&'static str; 16],
    /// HSI pins 0-7.
    pub hsi: [&'static str; 8],
    /// LSO port (SFR 02) bits 0-7.
    pub lso: [&'static str; 8],
    /// Bidirectional port (SFR 03) bits 0-7.
    pub bidi: [&'static str; 8],
}

pub static GENERIC: Labels = Labels {
    name: "generic",
    ad: ["AD0", "AD1", "AD2", "AD3", "AD4", "AD5", "AD6", "AD7", "AD8", "AD9", "AD10", "AD11", "AD12", "AD13", "AD14", "AD15"],
    hsi: ["HSI0", "HSI1", "HSI2", "HSI3", "HSI4", "HSI5", "HSI6", "HSI7"],
    lso: ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "LSO5", "LSO6", "LSO7"],
    bidi: ["BIDI0", "BIDI1", "BIDI2", "BIDI3", "BIDI4", "BIDI5", "BIDI6", "BIDI7"],
};

/// The ledger's names: its short name, and each pin's signal `display` name (the generic name
/// where it names none, or where the ledger does not declare `labels`).
fn from_ledger(l: &'static StrategyLedger) -> Labels {
    fn pick<const N: usize>(generic: &[&'static str; N], named: Option<&'static [Option<String>; N]>) -> [&'static str; N] {
        std::array::from_fn(|i| named.and_then(|n| n[i].as_deref()).unwrap_or(generic[i]))
    }
    let n = l.profile.labels.as_ref();
    Labels {
        name: l.short_name.as_str(),
        ad: pick(&GENERIC.ad, n.map(|n| &n.ad)),
        hsi: pick(&GENERIC.hsi, n.map(|n| &n.hsi)),
        lso: pick(&GENERIC.lso, n.map(|n| &n.lso)),
        bidi: pick(&GENERIC.bidi, n.map(|n| &n.bidi)),
    }
}

/// The labels of `ledger`, built once per built-in ledger; generic names for no ledger.
// Gate: CONSUMERS[labels] "ui Labels".
pub fn for_ledger(ledger: Option<&'static StrategyLedger>) -> &'static Labels {
    static BUILT: OnceLock<Vec<Labels>> = OnceLock::new();
    static OTHERS: Mutex<Vec<(usize, &'static Labels)>> = Mutex::new(Vec::new());
    let built = BUILT.get_or_init(|| Registry::builtin().ledgers.iter().map(from_ledger).collect());
    let Some(l) = ledger else { return &GENERIC };
    if let Some(i) = Registry::builtin().ledgers.iter().position(|b| std::ptr::eq(b, l)) {
        return &built[i];
    }
    // A ledger from outside the built-in registry: built once per ledger and kept.
    let mut others = OTHERS.lock().unwrap_or_else(|e| e.into_inner());
    let key = l as *const StrategyLedger as usize;
    match others.iter().find(|(k, _)| *k == key) {
        Some((_, labels)) => labels,
        None => {
            let labels: &'static Labels = Box::leak(Box::new(from_ledger(l)));
            others.push((key, labels));
            labels
        }
    }
}

/// The labels for an image's strategy ([`eec_emu::identity::Identity::key`]): the built-in
/// ledger's for its key, generic names elsewhere.
#[cfg(test)]
pub fn for_strategy(key: StrategyKey) -> &'static Labels {
    for_ledger(Registry::builtin().by_key(key))
}

/// Interrupt mask / pending bits 0-7 (vector 0x2010 + 2*bit).
pub const INT_BITS: [&str; 8] = ["HSO2", "TMR", "AD", "HSIdat", "EXT", "HSO1", "HSI1", "HSI0"];

/// I/O status (SFR 0A) bits 0-7, as the core models them (SM Table 5-3): HSO file full, HSI FIFO
/// 8+ entries, HSI data ready, A/D done, in interrupt service, level in service; b6-7 always read
/// as one (labelled "b6=1" / "b7=1" so they do not look like counts).
pub const IOS_BITS: [&str; 8] = ["HSO full", "HSI ovf", "HSI rdy", "AD rdy", "in svc", "svc hi", "b6=1", "b7=1"];

/// SFR names for 02-0F (index = address - 2).
pub const SFR_NAMES: [&str; 14] = [
    "LSO",
    "BIDI",
    "AD lo / cmd",
    "AD hi / WD",
    "timer lo",
    "timer hi",
    "int mask",
    "int pending",
    "I/O status",
    "HSI sample",
    "HSI mask",
    "HSI data / HSO cmd",
    "HSI time / HSO time lo",
    "HSI time / HSO time hi",
];

pub fn sfr_name(addr: usize) -> Option<&'static str> {
    addr.checked_sub(2).and_then(|i| SFR_NAMES.get(i)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_from_strategy() {
        use eec_emu::identity::{StrategyId, IDENTITY_SCHEME};
        assert_eq!(for_strategy(tables::GUFB).name, "A9L");
        assert_eq!(tables::GUFB.scheme, IDENTITY_SCHEME);
        // Another strategy, or the GUFB id under another scheme, gets the generic names.
        assert_eq!(for_strategy(StrategyKey { id: StrategyId(tables::GUFB.id.0 ^ 1), ..tables::GUFB }).name, "generic");
        assert_eq!(for_strategy(StrategyKey { scheme: tables::GUFB.scheme + 1, ..tables::GUFB }).name, "generic");
        assert_eq!(sfr_name(0x02), Some("LSO"));
        assert_eq!(sfr_name(0x0F), Some("HSI time / HSO time hi"));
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
        let l = eec_emu::ledger::Registry::builtin().by_key(tables::GUFB).unwrap();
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
        assert_eq!(l.profile.key_cycle.as_ref().map(|k| k.kam.clone()), Some(0x0700..=0x07FF));
        assert!(l.profile.bench.is_some());
    }

    /// U1: the labels come from the ledger: GUFB's short name and its signals' display names on
    /// their pins (generic names where it names none); a key with no ledger gets "generic".
    #[test]
    fn labels_from_the_ledger() {
        use eec_emu::identity::StrategyId;
        let l = for_strategy(tables::GUFB);
        assert_eq!(l.name, "A9L");
        assert_eq!(l.ad, ["TAR", "VCAL", "VPWR", "OCC", "SCCS", "EGO2", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "AD13", "AD14", "AD15"]);
        assert_eq!(l.hsi, ["PIP", "KI", "BP", "STI", "HSI4", "CID", "VSS", "IDM"]);
        assert_eq!(l.lso, ["SCVAC", "DOL", "EVR", "ISC", "SCVNT", "MIL", "ACC/WD", "FP"]);
        assert_eq!(l.bidi, ["BIDI0", "CANP", "SHIFT", "AM1", "AM2", "FAN", "FANHI", "BIDI7"]);
        // Built once: the same labels each time.
        assert!(std::ptr::eq(l, for_strategy(tables::GUFB)));
        assert_eq!(for_strategy(StrategyKey { id: StrategyId(1), ..tables::GUFB }).name, "generic");
        assert!(std::ptr::eq(for_ledger(None), &GENERIC));
    }

    /// M1 (UI half): a ledger loaded from a directory (a GUFB copy with short name A9X)
    /// replaces the built-in one, and its labels carry its name.
    #[test]
    fn labels_follow_a_directory_ledger() {
        use eec_emu::ledger::BUILTIN;
        let root = std::env::temp_dir().join(format!("eec-ui-ledgers-{}", std::process::id()));
        let dir = root.join("GUFB");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("code.sig"), BUILTIN[0].signature).unwrap();
        std::fs::write(dir.join("ledger.toml"), BUILTIN[0].text.replacen("short_name = \"A9L\"", "short_name = \"A9X\"", 1)).unwrap();
        let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{e:?}"));
        let l = reg.by_key(tables::GUFB).unwrap();
        assert_eq!(for_ledger(Some(l)).name, "A9X");
        assert!(std::ptr::eq(for_ledger(Some(l)), for_ledger(Some(l))), "built once");
        assert_eq!(for_ledger(Some(l)).hsi[3], "STI");
        assert_eq!(for_strategy(tables::GUFB).name, "A9L", "the built-in registry is unchanged");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
