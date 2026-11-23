//! Where ledgers are found at run time (`docs/plans/ledger-beside-rom.md` D15-D17). No ledger
//! and no code signature is compiled into any binary: a session, eec-run, eec-bench and the UI
//! read the ledgers of a library folder (`research/09-calibrations` in the repository, or any
//! folder of strategy folders the user names) when they start.
//!
//! - [`repo_folder_from`] and [`repo_folder`]: the repository's ledger folder, found by walking
//!   up from a start folder (the current directory, then the executable's).
//! - [`default_folder`]: the folder eec-bench and eec-run use when no `--ledgers` is given:
//!   `EEC_LEDGERS_DIR` (empty: none), else the repository folder.
//! - [`app_dir`]: the app's own folder (`~/Library/Application Support/eec-emu` on macOS,
//!   `$XDG_DATA_HOME/eec-emu` elsewhere), shared by the UI settings and the routines.
//! - [`corpus_needles`]: byte strings that only a copy of the corpus's ledgers or code
//!   signatures would hold, for the test that no binary embeds them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::toml::{parse_toml, Table, Value};

/// The ledger folder's path below a repository root.
pub const REPO_LEDGERS: &str = "research/09-calibrations";

/// The environment variable that names the default ledger folder of eec-bench and eec-run (an
/// empty value: none).
pub const LEDGERS_ENV: &str = "EEC_LEDGERS_DIR";

/// Whether `dir` holds at least one `*/ledger.toml`.
fn holds_ledgers(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|rd| rd.filter_map(|e| e.ok()).any(|e| e.path().join("ledger.toml").is_file()))
}

/// The first `research/09-calibrations` that holds at least one `*/ledger.toml`, searching
/// `start` and its ancestors.
pub fn repo_folder_from(start: &Path) -> Option<PathBuf> {
    start.ancestors().map(|a| a.join(REPO_LEDGERS)).find(|d| holds_ledgers(d))
}

/// [`repo_folder_from`] the current directory, then from the running executable's folder.
pub fn repo_folder() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    cwd.iter().chain(exe.iter()).find_map(|s| repo_folder_from(s))
}

/// The default ledger folder with the environment given as a lookup: [`LEDGERS_ENV`] when it is
/// set (an empty value means none), else [`repo_folder_from`] each of `starts` in order.
pub fn default_folder_in(env: impl Fn(&str) -> Option<OsString>, starts: &[PathBuf]) -> Option<PathBuf> {
    match env(LEDGERS_ENV) {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(PathBuf::from(v)),
        None => starts.iter().find_map(|s| repo_folder_from(s)),
    }
}

/// [`default_folder_in`] the process environment, starting from the current directory and then
/// the executable's folder.
pub fn default_folder() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let starts: Vec<PathBuf> = cwd.into_iter().chain(exe).collect();
    default_folder_in(|k| std::env::var_os(k), &starts)
}

/// The app's folder: `~/Library/Application Support/eec-emu` on macOS, `$XDG_DATA_HOME/eec-emu`
/// (else `~/.local/share/eec-emu`) elsewhere; `None` without a home folder. The environment is
/// given as a lookup, so tests pass their own.
pub fn app_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let home = PathBuf::from(env("HOME")?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from)
    };
    Some(base.join("eec-emu"))
}

/// Every file named `name` under `root` (any depth), in path order.
fn files_named(root: &Path, name: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                walk(&p, name, out);
            } else if p.file_name().is_some_and(|f| f == name) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, name, &mut out);
    out.sort();
    out
}

/// Byte strings only a copy of the ledgers or code signatures under `root` would hold:
/// - for every `code.sig`, bytes 8..72 (after the magic: the scheme, the key, the name and the
///   first entries);
/// - for every `ledger.toml` and `group.toml`, its `[identity] key` (or `group`) text and every
///   member's `sha256` text.
///
/// Nothing the program itself writes (template text) is a needle, so a ledger the program wrote
/// and someone committed later cannot trip the check. Empty when `root` holds none.
pub fn corpus_needles(root: &Path) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for sig in files_named(root, "code.sig") {
        if let Some(b) = std::fs::read(&sig).ok().and_then(|b| b.get(8..72).map(<[u8]>::to_vec)) {
            out.push(b);
        }
    }
    let str_at = |t: &Table, section: &str, key: &str| match t.get(section) {
        Some(Value::Table(s)) => s.get(key).and_then(Value::as_str).map(str::to_string),
        _ => None,
    };
    for file in files_named(root, "ledger.toml").into_iter().chain(files_named(root, "group.toml")) {
        let Some(tree) = std::fs::read_to_string(&file).ok().and_then(|t| parse_toml(&t).ok()) else { continue };
        out.extend(str_at(&tree, "identity", "key").or_else(|| str_at(&tree, "identity", "group")).map(String::into_bytes));
        if let Some(Value::Table(members)) = tree.get("members") {
            for m in &members.entries {
                if let Value::Table(m) = &m.value {
                    out.extend(m.get("sha256").and_then(Value::as_str).map(|s| s.as_bytes().to_vec()));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Test helpers for the crate's own unit tests: the repository's ledgers, read at run time (test
/// binaries are not shipped, so they may name the source tree).
#[cfg(test)]
pub(crate) mod tests {
    use crate::ledger::{Registry, StrategyLedger};
    use std::sync::OnceLock;

    /// The repository's ledger folder, loaded once with [`Registry::load_dir`].
    pub(crate) fn library() -> &'static Registry {
        static REG: OnceLock<&'static Registry> = OnceLock::new();
        REG.get_or_init(|| {
            let dir = super::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository's ledger folder");
            Registry::load_dir(&dir).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()))
        })
    }

    /// The GUFB (A9L) ledger of [`library`].
    pub(crate) fn gufb() -> &'static StrategyLedger {
        library().ledgers.iter().find(|l| l.strategy == "GUFB").expect("the GUFB ledger")
    }

    /// GUFB's `cal:` view.
    pub(crate) fn gufb_cal() -> crate::defs::Ledger {
        library().cal_ledgers().into_iter().find(|l| l.strategy == "GUFB").expect("GUFB declares cal")
    }

    /// The text of the GUFB ledger file and the bytes of its `code.sig`.
    pub(crate) fn gufb_files() -> (String, Vec<u8>) {
        let p = std::path::Path::new(&gufb().source);
        (std::fs::read_to_string(p).unwrap(), std::fs::read(p.with_file_name("code.sig")).unwrap())
    }

    #[test]
    fn the_repo_folder_is_found_and_holds_gufb() {
        assert!(gufb().source.ends_with("GUFB/ledger.toml"), "{}", gufb().source);
        assert!(!super::corpus_needles(&super::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()).is_empty());
    }
}
