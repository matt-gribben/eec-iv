//! Strategy-specific names for pins and channels, with generic fallbacks.
//!
//! The A9L names apply to images that run the strategy the built-in A9L definition is verified
//! on (`tables::GUFB`, chosen by strategy identity, not by file name): the same
//! `Definition::applies_to` check that applies the definition.
//!
//! The A9L names come from the openEEC A9L disassembly comments (research corpus). Lamp polarity
//! is not known yet, so the UI shows raw bit values.

use eec_emu::harness;
use eec_emu::identity::StrategyKey;
use eec_emu::tables;
use std::ops::RangeInclusive;

pub struct Labels {
    pub name: &'static str,
    /// A/D channels 0-F.
    pub ad: [&'static str; 16],
    /// HSI pins 0-7.
    pub hsi: [&'static str; 8],
    /// LSO port (SFR 02) bits 0-7.
    pub lso: [&'static str; 8],
    /// Bidirectional port (SFR 03) bits 0-7.
    pub bidi: [&'static str; 8],
    /// LSO bit drawn as the large self-test / check-engine lamp (also the STO line decoded
    /// into trouble codes).
    pub mil_bit: Option<u8>,
    /// Keep-Alive Memory range, kept across a key cycle. `None`: unknown, so no key cycle.
    pub kam: Option<RangeInclusive<u16>>,
    /// The A9L bench models (in-range sensors, BP pulses, OCC/FPM) apply to this strategy.
    pub a9l_bench: bool,
}

pub static A9L: Labels = Labels {
    name: "A9L",
    ad: ["TAR", "VCAL", "VPWR", "OCC", "SCCS", "EGO2", "MAF", "TP", "ECT", "ACT", "NDS", "EGO1", "EVP", "spare", "spare", "spare"],
    hsi: ["PIP", "KI", "BP", "STI", "-", "CID", "VSS", "IDM"],
    lso: ["SCVAC", "DOL", "EVR", "ISC", "SCVNT", "MIL", "ACC/WD", "FP"],
    bidi: ["?", "CANP", "SHIFT", "AM1", "AM2", "FAN", "FANHI", "?"],
    mil_bit: Some(5),
    kam: Some(harness::A9L_KAM),
    a9l_bench: true,
};

pub static GENERIC: Labels = Labels {
    name: "generic",
    ad: ["AD0", "AD1", "AD2", "AD3", "AD4", "AD5", "AD6", "AD7", "AD8", "AD9", "AD10", "AD11", "AD12", "AD13", "AD14", "AD15"],
    hsi: ["HSI0", "HSI1", "HSI2", "HSI3", "HSI4", "HSI5", "HSI6", "HSI7"],
    lso: ["LSO0", "LSO1", "LSO2", "LSO3", "LSO4", "LSO5", "LSO6", "LSO7"],
    bidi: ["BIDI0", "BIDI1", "BIDI2", "BIDI3", "BIDI4", "BIDI5", "BIDI6", "BIDI7"],
    mil_bit: None,
    kam: None,
    a9l_bench: false,
};

/// Picks a preset from the image's strategy ([`eec_emu::identity::Identity::key`]): the A9L
/// names where the built-in A9L definition applies, generic names elsewhere.
pub fn for_strategy(key: StrategyKey) -> &'static Labels {
    if tables::a9l().applies_to(key) { &A9L } else { &GENERIC }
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
}
