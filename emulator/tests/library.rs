//! Where the tools find ledgers at run time (`docs/plans/ledger-beside-rom.md` D11, D16): the
//! repository folder from a subfolder or from the executable, the `EEC_LEDGERS_DIR` override,
//! and the tolerant library scan.

use eec_emu::ledger::Registry;
use eec_emu::library::{default_folder_in, repo_folder_from, LEDGERS_ENV};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn repo_ledgers() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations").canonicalize().unwrap()
}

/// A temp folder, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let p = std::env::temp_dir().join(format!("eec-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies the repository's `<strategy>/ledger.toml` (and its `code.sig`) into `root/<strategy>/`.
fn copy_ledger(root: &Path, strategy: &str) {
    let from = repo_ledgers().join(strategy);
    let to = root.join(strategy);
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(from.join("ledger.toml"), to.join("ledger.toml")).unwrap();
    if from.join("code.sig").is_file() {
        std::fs::copy(from.join("code.sig"), to.join("code.sig")).unwrap();
    }
}

#[test]
fn repo_folder_is_found_from_a_subfolder_and_from_the_exe() {
    let want = repo_ledgers();
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for start in [here.clone(), here.join("src"), here.join("bench/src"), want.join("GUFB/roms")] {
        assert_eq!(repo_folder_from(&start).map(|p| p.canonicalize().unwrap()), Some(want.clone()), "{}", start.display());
    }
    let exe = std::env::current_exe().unwrap();
    let root = want.parent().and_then(Path::parent).unwrap();
    if exe.starts_with(root) {
        assert_eq!(repo_folder_from(exe.parent().unwrap()).map(|p| p.canonicalize().unwrap()), Some(want.clone()), "from the test executable");
    }
    // A folder with no strategy folder below is not the repository's.
    let t = TempDir::new("no-repo");
    std::fs::create_dir_all(t.0.join("research/09-calibrations/empty")).unwrap();
    assert_eq!(repo_folder_from(&t.0), None);
}

#[test]
fn ledgers_env_overrides_and_empty_means_none() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fn env(v: Option<&'static str>) -> impl Fn(&str) -> Option<OsString> {
        move |k| if k == LEDGERS_ENV { v.map(OsString::from) } else { None }
    }
    assert_eq!(default_folder_in(env(Some("/given/folder")), std::slice::from_ref(&here)), Some(PathBuf::from("/given/folder")));
    assert_eq!(default_folder_in(env(Some("")), std::slice::from_ref(&here)), None, "an empty value means none");
    assert_eq!(default_folder_in(env(None), std::slice::from_ref(&here)).map(|p| p.canonicalize().unwrap()), Some(repo_ledgers()));
    let t = TempDir::new("env-none");
    assert_eq!(default_folder_in(env(None), std::slice::from_ref(&t.0)), None, "no repository above the start");
}

#[test]
fn scan_dirs_skips_and_reports_a_bad_file() {
    let t = TempDir::new("scan-bad");
    copy_ledger(&t.0, "GUFB");
    std::fs::create_dir_all(t.0.join("BAD")).unwrap();
    std::fs::write(t.0.join("BAD/ledger.toml"), "schema = \"ledger/1\"\n[identity\n").unwrap();
    let (reg, bad) = Registry::scan_dirs(std::slice::from_ref(&t.0));
    assert_eq!(reg.ledgers.iter().map(|l| l.strategy.as_str()).collect::<Vec<_>>(), ["GUFB"]);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].what.ends_with("BAD/ledger.toml"), "{}", bad[0].what);
    // load_dir stays strict: the same folder refuses the call.
    assert!(Registry::load_dir(&t.0).is_err());
    // A missing root is reported, not a panic.
    let (reg, bad) = Registry::scan_dirs(&[t.0.join("missing")]);
    assert!(reg.ledgers.is_empty() && bad.len() == 1);
}

#[test]
fn scan_dirs_first_root_wins_a_shared_key() {
    let (a, b) = (TempDir::new("scan-a"), TempDir::new("scan-b"));
    copy_ledger(&a.0, "GUFB");
    copy_ledger(&b.0, "GUFB");
    copy_ledger(&b.0, "b35a6967");
    let (reg, bad) = Registry::scan_dirs(&[a.0.clone(), b.0.clone()]);
    assert_eq!(reg.ledgers.len(), 2);
    let gufb = reg.ledgers.iter().find(|l| l.strategy == "GUFB").unwrap();
    assert!(gufb.source.starts_with(a.0.to_str().unwrap()), "{}", gufb.source);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].what.contains(b.0.to_str().unwrap()) && bad[0].to_string().contains("is also the key of"), "{}", bad[0]);
}
