//! The no-embedded check shared by the crates that ship a binary (`ledger-beside-rom.md` D15):
//! a shipped binary holds no byte string that only a copy of the corpus's ledgers or code
//! signatures would hold. The needles come from the corpus at run time
//! ([`eec_emu::library::corpus_needles`]), never from the program's own template text.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The repository's ledger folder, found above `start` (a crate's manifest folder).
pub fn repo_ledgers(start: &str) -> PathBuf {
    eec_emu::library::repo_folder_from(Path::new(start)).expect("the repository's ledger folder")
}

/// The corpus needles, checked: there are many, and they include GUFB's key and the slice of its
/// `code.sig` after the magic, so a reader that found nothing cannot pass.
pub fn needles(root: &Path) -> Vec<Vec<u8>> {
    let n = eec_emu::library::corpus_needles(root);
    assert!(n.len() > 100, "{} needles", n.len());
    assert!(n.contains(&b"v3-2c550ab8f545f046".to_vec()), "GUFB's key is a needle");
    let sig = std::fs::read(root.join("GUFB/code.sig")).expect("GUFB's code.sig");
    assert!(n.contains(&sig[8..72].to_vec()), "GUFB's code.sig is a needle");
    assert!(n.iter().all(|x| x.len() >= 8), "every needle is at least 8 bytes");
    // The search finds them where they are: in the ledger file and in the code signature.
    let text = std::fs::read(root.join("GUFB/ledger.toml")).expect("GUFB's ledger");
    assert!(found(&text, &n).len() > 2, "the key and the member hashes are found in GUFB's ledger");
    assert_eq!(found(&sig, &n).len(), 1, "the slice is found in GUFB's code.sig");
    n
}

/// The needles that occur in `hay` (indexed by their first 8 bytes, one pass).
pub fn found(hay: &[u8], needles: &[Vec<u8>]) -> Vec<String> {
    let mut by_prefix: HashMap<[u8; 8], Vec<&Vec<u8>>> = HashMap::new();
    for n in needles {
        by_prefix.entry(n[..8].try_into().unwrap()).or_default().push(n);
    }
    let mut out = Vec::new();
    for i in 0..hay.len().saturating_sub(7) {
        let Some(list) = by_prefix.get(&hay[i..i + 8]) else { continue };
        for n in list {
            if hay[i..].starts_with(n) {
                out.push(String::from_utf8_lossy(n).into_owned());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `binary` holds `control` (so the reader reads the right file) and no needle.
pub fn check_binary(binary: &Path, control: &[u8], needles: &[Vec<u8>]) {
    let bytes = std::fs::read(binary).unwrap_or_else(|e| panic!("{}: {e}", binary.display()));
    assert!(!control.is_empty() && bytes.windows(control.len()).any(|w| w == control), "{} does not hold {:?}: not the binary, or not read", binary.display(), String::from_utf8_lossy(control));
    let hits = found(&bytes, needles);
    assert!(hits.is_empty(), "{} embeds ledger or code.sig bytes: {hits:?}", binary.display());
}
