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

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::defs::Refusal;
use crate::identity::StrategyKey;
use crate::ledger::{ExtendsFile, ExtendsMembers, Origin, Registry, Strategy, StrategyGroup, StrategyLedger, StrategyRef, Where};
use std::sync::Arc;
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
        if let Some(b) = crate::bounded::read_file_max(&sig).ok().and_then(|b| b.get(8..72).map(<[u8]>::to_vec)) {
            out.push(b);
        }
    }
    let str_at = |t: &Table, section: &str, key: &str| match t.get(section) {
        Some(Value::Table(s)) => s.get(key).and_then(Value::as_str).map(str::to_string),
        _ => None,
    };
    for file in files_named(root, "ledger.toml").into_iter().chain(files_named(root, "group.toml")) {
        let Some(tree) = crate::bounded::read_text_max(&file).ok().and_then(|t| parse_toml(&t).ok()) else { continue };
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

// ------------------------------------------------------------------ ledgers written beside a ROM

/// What a written ledger file is (`docs/plans/ledger-format.md` §14.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A base ledger of an 8061 image: identity, its one member, what the bytes show, no
    /// capability, and a code signature (`S.ledger.toml` and `S.code.sig`).
    Base,
    /// A group-style base file of an 8065 image, which has no strategy key yet (`S.group.toml`).
    Group,
    /// One member added to a library ledger or EEC-V group (§4.21): `S.ledger.toml`, or
    /// `S.group.toml` under a group.
    Extends,
}

impl Form {
    /// `"base"`, `"group"` or `"extends"`.
    pub fn name(self) -> &'static str {
        match self {
            Form::Base => "base",
            Form::Group => "group",
            Form::Extends => "extends",
        }
    }
}

/// A ledger made for one image, not yet written: its text, its code signature (a base ledger
/// only) and the file names it takes beside the image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerText {
    pub form: Form,
    /// The image file's stem: the files are `<stem>.ledger.toml` (or `.group.toml`) and
    /// `<stem>.code.sig`.
    pub stem: String,
    /// Written as `<stem>.group.toml` (an 8065 image, or a child of an EEC-V group).
    pub group_style: bool,
    pub text: String,
    pub sig: Option<Vec<u8>>,
}

impl LedgerText {
    /// `<stem>.ledger.toml` or `<stem>.group.toml`.
    pub fn file_name(&self) -> String {
        format!("{}.{}.toml", self.stem, if self.group_style { "group" } else { "ledger" })
    }

    /// `<stem>.code.sig`, when there is a signature.
    pub fn sig_name(&self) -> Option<String> {
        self.sig.as_ref().map(|_| format!("{}.code.sig", self.stem))
    }
}

/// Why [`write_beside`] wrote nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The folder cannot be written (permission denied, or a read-only file system).
    ReadOnly(PathBuf),
    /// A file of that name is already there; it is never overwritten.
    Exists(PathBuf),
    /// Any other failure, as text.
    Io(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::ReadOnly(d) => write!(f, "cannot write beside the image: {} is read-only", d.display()),
            WriteError::Exists(p) => write!(f, "a ledger is already beside the image: {}", p.display()),
            WriteError::Io(e) => write!(f, "cannot write beside the image: {e}"),
        }
    }
}

/// A TOML basic string.
fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if c.is_control() => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The image's file name (the last component of `file_name`) and its stem.
fn names(file_name: &str) -> Result<(String, String), String> {
    let name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name).to_string();
    let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || name.starts_with('.') {
        return Err(format!("{file_name:?} is not an image file name"));
    }
    Ok((name, stem))
}

/// A member id from the file stem (§14.7: lower case, every run of other characters `-`),
/// starting with a letter, and not one of `taken`.
fn member_id(stem: &str, taken: &[&str]) -> String {
    let mut id = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.ends_with('-') && !id.is_empty() {
            id.push('-');
        }
    }
    while id.ends_with('-') {
        id.pop();
    }
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        id = if id.is_empty() { "image".into() } else { format!("image-{id}") };
    }
    let mut out = id.clone();
    let mut n = 2;
    while taken.contains(&out.as_str()) {
        out = format!("{id}-{n}");
        n += 1;
    }
    out
}

/// Bytes as `N KB` (or `N KB+M B`).
fn size_text(n: usize) -> String {
    match (n / 1024, n % 1024) {
        (k, 0) => format!("{k} KB"),
        (k, b) => format!("{k} KB+{b} B"),
    }
}

/// One image, loaded and walked once: what every writer reads.
struct Walked {
    cpu: crate::Cpu,
    map: crate::identity::CodeMap,
    id: crate::identity::Identity,
    info: crate::image::ImageInfo,
    banks: crate::image::Banks,
    sha256: String,
}

impl Walked {
    fn new(image: &[u8]) -> Result<Walked, String> {
        if image.is_empty() {
            return Err("the image is empty".into());
        }
        let (info, banks) = crate::image::classify(image)?;
        let cpu = crate::machine_with_rom(image)?;
        let map = crate::identity::code_map(&cpu.bus);
        let id = crate::identity::identify_with(&cpu.bus, &map);
        Ok(Walked { cpu, map, id, info, banks, sha256: crate::sha256::hex(image) })
    }

    fn is_8065(&self) -> bool {
        self.info.kind == crate::cpu::CpuKind::I8065
    }

    fn probe(&self) -> Probe {
        Probe {
            key: Some(self.id.key()),
            sha256: self.sha256.clone(),
            banks: if self.is_8065() { self.banks.iter().map(|(b, m)| (*b, crate::sha256::digest(m))).collect() } else { Vec::new() },
        }
    }
}

const WRITTEN_SRC: &str = "computed from the image file by eec-emu";

/// The ledger member lines of an 8061 image (§4.2), under `[members.<id>]`.
fn ledger_member(out: &mut String, id: &str, name: &str, size: usize, w: &Walked) {
    out.push_str(&format!("[members.{id}]\n"));
    out.push_str(&format!("image              = {}\n", q(name)));
    out.push_str(&format!("size               = {size}\n"));
    out.push_str(&format!("sha256             = {}\n", q(&w.sha256)));
    out.push_str(&format!("calibration        = {}\n", q(&w.id.calibration.to_string())));
    out.push_str(&format!("fingerprint        = {}\n", q(&w.id.fingerprint.to_string())));
    out.push_str("definition_checked = false\n");
    out.push_str("label              = \"FACT\"\n");
    out.push_str(&format!("src                = {}\n\n", q(WRITTEN_SRC)));
}

/// The member lines of a group-style file (§14.8): no identity on 8065 code.
fn group_member(out: &mut String, id: &str, name: &str, size: usize, w: &Walked) {
    out.push_str(&format!("[members.{id}]\n"));
    out.push_str(&format!("image  = {}\n", q(name)));
    out.push_str(&format!("size   = {size}\n"));
    out.push_str(&format!("sha256 = {}\n", q(&w.sha256)));
    out.push_str("label  = \"FACT\"\n");
    out.push_str(&format!("src    = {}\n\n", q(WRITTEN_SRC)));
}

/// `[application.all]` with an UNKNOWN vehicle: no vehicle fact is in the image.
const UNKNOWN_APPLICATION: &str = "[application.all]\nsummary = \"UNKNOWN\"\nvehicle = { label = \"UNKNOWN\", src = \"not in the image\" }\n\n";

fn fact_line(out: &mut String, key: &str, v: &str, src: &str) {
    out.push_str(&format!("{key:<9} = {{ v = {}, label = \"FACT\", src = {} }}\n", q(v), q(src)));
}

/// The lookup routines [`crate::tables::find_hooks`] found, as the `[features] lookups` text.
fn lookups_text(bus: &crate::Bus) -> String {
    let h = crate::tables::find_hooks(bus);
    let mut parts = Vec::new();
    match h.table {
        Some(t) => parts.push(format!("2-D table routine at 0x{:04X} (table R{:x}, columns R{:x}, row R{:x}, column R{:x})", t.pc, t.base, t.ncols, t.row, t.col)),
        None => parts.push("no 2-D table routine found".into()),
    }
    for (what, f) in [("byte", h.byte_fn), ("word", h.word_fn)] {
        match f {
            Some(f) => parts.push(format!("{what} function search at 0x{:04X} (function R{:x}, input R{:x})", f.entry, f.ptr, f.input)),
            None => parts.push(format!("no {what} function search found")),
        }
    }
    parts.join("; ")
}

/// The 8061 `[features] checksum` text: the A9L-style table's range and address when its range
/// sums to zero (the catalogue's form), else none found.
fn checksum_8061(w: &Walked) -> String {
    match (w.id.fingerprint.checksum_table, w.id.checksum_end) {
        (Some(t), Some(e)) => format!("2000-{:04x} @{t:04x} sums to zero", e.wrapping_sub(1)),
        _ => "table not found".into(),
    }
}

/// The 8065 `[features] checksum` text: the code-derived checksum ([`crate::image::code_checksum`])
/// under the detected bank order, with its ranges.
fn checksum_8065(w: &Walked) -> String {
    match crate::image::code_checksum(&w.banks) {
        Some((sum, ranges)) => {
            let rs: Vec<String> = ranges.iter().map(|(b, end)| format!("{}:2000-{end:04X}", b.map_or_else(|| "data bank".to_string(), |b| format!("{b:x}")))).collect();
            let total = if sum == 0 { "sums to zero".to_string() } else { format!("sums to {sum:04X}, not zero") };
            format!("{total} under the detected bank order ({})", rs.join(", "))
        }
        None => "no checksum loop found".into(),
    }
}

/// The commented list of the 2-D table lookups the walk reaches, to start a definition from.
fn table_calls_comment(w: &Walked) -> String {
    let cursor = crate::tables::TableCursor::for_image(&w.cpu.bus);
    let scope = crate::details::Scope { cpu: &w.cpu, cursor: &cursor, code: &w.map, identity: &w.id, ledger: None, definition_withheld: false, image: "", prog: None, bank: None };
    let calls = crate::details::static_table_calls(&scope);
    if calls.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "# 2-D table lookups the code reaches, found without a run: the call, and the table and its\n\
         # column count where the code before the call gives them as constants. A table address\n\
         # formed from a register is shown as its instruction. The bench's `undefined` and\n\
         # `lookup_details` give the tables a run reads.\n",
    );
    for c in calls {
        let cols = c.ncols.map_or_else(|| "columns not a constant".to_string(), |n| format!("ncols = {n}"));
        match &c.addr {
            Ok(a) if *a < w.cpu.bus.rom_start => out.push_str(&format!("# call at 0x{:04X} to 0x{:04X}: a table in RAM at 0x{a:04X}, {cols}\n", c.call, c.target)),
            Ok(a) => out.push_str(&format!("# [table.t_{a:04x}] addr = \"0x{a:04X}\" {cols}  (call at 0x{:04X} to 0x{:04X})\n", c.call, c.target)),
            Err(text) if !text.is_empty() => out.push_str(&format!("# call at 0x{:04X} to 0x{:04X}: table from `{}`, {cols}\n", c.call, c.target, text.split_whitespace().collect::<Vec<_>>().join(" "))),
            Err(_) => out.push_str(&format!("# call at 0x{:04X} to 0x{:04X}: table address not set before the call, {cols}\n", c.call, c.target)),
        }
    }
    out
}

/// `name` with control characters (a line break would end a comment line) written `?`.
fn comment_text(name: &str) -> String {
    name.chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// The base ledger of an 8061 image, or the group-style file of an 8065 image.
fn base_from(w: &Walked, name: &str, stem: &str, size: usize) -> Result<LedgerText, String> {
    let shown = comment_text(name);
    let mut t = String::from("schema = \"ledger/1\"\n\n");
    if !w.id.verdict.is_ok() {
        return Err(format!("no ledger is written for an image whose identity verdict is not ok ({})", w.id.verdict));
    }
    let key = w.id.key();
    let strategy: String = key.id.to_string().chars().take(8).collect();
    let sig = crate::identity::CodeSignature::of(&w.cpu.bus, &w.map, &strategy, key).to_bytes();
    let id = member_id(stem, &[]);
    t.push_str(&format!("# Written by eec-emu beside {shown} from the image alone (ledger-format.md §14.12): a base\n"));
    t.push_str("# ledger for a strategy no library ledger knows. Its tables, curves and profile are for a\n");
    t.push_str("# person or an agent to add from bench runs (undefined, lookup_details, poke_cal A/B runs).\n\n");
    t.push_str("[identity]\n");
    t.push_str(&format!("key        = {}\n", q(&key.to_string())));
    t.push_str(&format!("strategy   = {}\n", q(&strategy)));
    t.push_str(&format!("short_name = {}\n", q(&strategy)));
    t.push_str(&format!("signature  = {}\n", q(&format!("{stem}.code.sig"))));
    t.push_str(&format!("reference  = {}\n", q(&id)));
    t.push_str("label      = \"FACT\"\n");
    t.push_str("src        = \"the image's identity scheme 3 key and code signature (computed by eec-emu)\"\n\n");
    ledger_member(&mut t, &id, name, size, w);
    t.push_str(UNKNOWN_APPLICATION);
    t.push_str("[features]\n");
    if w.is_8065() {
        // 8065 code has a key since EEC-V V3b, so its base ledger is a ledger and a signature
        // (V3c), not the group-style file of before.
        let processor = if w.info.bank_map.len() == 1 { format!("8065 code in a {} single-bank image", size_text(size)) } else { "8065".to_string() };
        fact_line(&mut t, "processor", &processor, "eec-emu image classification");
        let banks: Vec<String> = w.info.bank_map.iter().map(|b| format!("{b:x}")).collect();
        fact_line(&mut t, "banks", &format!("{} ({}, file slots hold banks [{}]; {})", w.info.bank_map.len(), size_text(size), banks.join(", "), w.info.detected_by), "eec-emu image classification");
        fact_line(&mut t, "checksum", &checksum_8065(w), "eec-emu code checksum");
    } else {
        fact_line(&mut t, "processor", "8061", "eec-emu image classification");
        fact_line(&mut t, "banks", &format!("1 ({} image)", size_text(size)), "eec-emu image classification");
        fact_line(&mut t, "checksum", &checksum_8061(w), "eec-emu identity checksum table");
        fact_line(&mut t, "lookups", &lookups_text(&w.cpu.bus), "eec-emu lookup-routine patterns");
    }
    t.push_str("\n[profile]\ncapabilities = []\n");
    let calls = if w.is_8065() { String::new() } else { table_calls_comment(w) };
    if !calls.is_empty() {
        t.push('\n');
        t.push_str(&calls);
    }
    Ok(LedgerText { form: Form::Base, stem: stem.to_string(), group_style: false, text: t, sig: Some(sig) })
}

/// The base ledger of an image (§14.12), from its bytes alone: a pure function. `file_name` is
/// the image's file name (its stem names the files). The image gets a ledger and its code
/// signature (an 8065 image too since EEC-V V3c). Refused for an image that does not load, or
/// whose identity verdict is not ok (nothing is written for those).
pub fn base_ledger(image: &[u8], file_name: &str) -> Result<LedgerText, String> {
    let (name, stem) = names(file_name)?;
    base_from(&Walked::new(image)?, &name, &stem, image.len())
}

fn extends_from(w: &Walked, name: &str, stem: &str, size: usize, parent: crate::ledger::StrategyRef) -> Result<LedgerText, String> {
    use crate::ledger::StrategyRef;
    let taken = parent.member_ids();
    let id = member_id(stem, &taken);
    let mut t = String::from("schema = \"ledger/1\"\n\n");
    t.push_str(&format!("# Written by eec-emu beside {}: this image's member of the library strategy below\n", comment_text(name)));
    t.push_str("# (ledger-format.md §4.21). Everything else comes from that ledger.\n\n");
    t.push_str("[identity]\n");
    t.push_str(&format!("extends = {}\n", q(&parent.key())));
    t.push_str("label   = \"FACT\"\n");
    match parent {
        StrategyRef::Ledger(l) => {
            if w.id.key() != l.key {
                return Err(format!("the image's key is {}, not {}'s {}", w.id.key(), l.strategy, l.key));
            }
            t.push_str("src     = \"the image's identity scheme 3 key equals the parent's (computed by eec-emu)\"\n\n");
            ledger_member(&mut t, &id, name, size, w);
            Ok(LedgerText { form: Form::Extends, stem: stem.to_string(), group_style: false, text: t, sig: None })
        }
        StrategyRef::Group(g) => {
            let how = if g.members.iter().any(|m| m.sha256 == w.sha256) { "the image's sha256 equals a member's of the parent group" } else { "the image's code banks equal the parent group's (computed by eec-emu)" };
            t.push_str(&format!("src     = {}\n\n", q(how)));
            group_member(&mut t, &id, name, size, w);
            Ok(LedgerText { form: Form::Extends, stem: stem.to_string(), group_style: true, text: t, sig: None })
        }
    }
}

/// An extends ledger (§4.21) that adds the image to `parent`: one member (with its calibration
/// and fingerprint under a strategy key, the §14.8 form under an EEC-V group). Refused when the
/// image does not load, or its key is not the parent ledger's.
pub fn extends_ledger(image: &[u8], file_name: &str, parent: crate::ledger::StrategyRef) -> Result<LedgerText, String> {
    let (name, stem) = names(file_name)?;
    extends_from(&Walked::new(image)?, &name, &stem, image.len(), parent)
}

/// Writes `new` to `path` only if nothing is there: through a temporary file in the same folder,
/// linked into place (a link never replaces a file), so no reader sees half a file.
fn write_new(dir: &Path, path: &Path, bytes: &[u8]) -> Result<(), WriteError> {
    let io = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => WriteError::ReadOnly(dir.to_path_buf()),
        std::io::ErrorKind::AlreadyExists => WriteError::Exists(path.to_path_buf()),
        _ => WriteError::Io(format!("{}: {e}", path.display())),
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(io)?;
    let linked = match std::fs::hard_link(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(WriteError::Exists(path.to_path_buf())),
        // A file system with no links (FAT): rename, after checking nothing is there.
        Err(_) if path.exists() => Err(WriteError::Exists(path.to_path_buf())),
        Err(_) => std::fs::rename(&tmp, path).map_err(io),
    };
    let _ = std::fs::remove_file(&tmp);
    linked
}

/// Writes `lt` beside the image `rom` (in its folder): the code signature first, then the
/// ledger, so a ledger never names a missing signature. Nothing is overwritten: when either file
/// is there, nothing is written. Returns the ledger's path.
pub fn write_beside(rom: &Path, lt: &LedgerText) -> Result<PathBuf, WriteError> {
    let dir = match rom.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let ledger = dir.join(lt.file_name());
    let sig = lt.sig_name().map(|n| dir.join(n));
    for p in std::iter::once(&ledger).chain(sig.iter()) {
        if p.exists() {
            return Err(WriteError::Exists(p.clone()));
        }
    }
    if let (Some(p), Some(bytes)) = (&sig, &lt.sig) {
        write_new(&dir, p, bytes)?;
    }
    if let Err(e) = write_new(&dir, &ledger, lt.text.as_bytes()) {
        if let Some(p) = &sig {
            let _ = std::fs::remove_file(p);
        }
        return Err(e);
    }
    Ok(ledger)
}

/// The files that may be the ledger beside the ROM `rom` (D4), in lookup order, each with
/// whether it is the image's own (per-image) file: `S.ledger.toml` and `S.group.toml` in its
/// folder, then `ledger.toml` and `group.toml` there, then in the parent folder when the ROM's
/// folder is named `roms`. A relative `rom` is taken from the current directory, and the paths
/// returned are absolute.
pub fn beside_candidates(rom: &Path) -> Vec<(PathBuf, bool)> {
    // Absolute (not canonical) first, so a bare file name has a folder name to test for `roms`
    // and a strategy folder's file has its folder name for the folder check.
    let rom = std::path::absolute(rom).unwrap_or_else(|_| rom.to_path_buf());
    let dir = rom_dir(&rom);
    let stem = rom.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = vec![(dir.join(format!("{stem}.ledger.toml")), true), (dir.join(format!("{stem}.group.toml")), true), (dir.join("ledger.toml"), false), (dir.join("group.toml"), false)];
    if dir.file_name().is_some_and(|n| n == "roms") {
        if let Some(up) = dir.parent() {
            out.push((up.join("ledger.toml"), false));
            out.push((up.join("group.toml"), false));
        }
    }
    out
}

/// A ledger written beside a ROM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub form: Form,
}

/// Writes the ledger beside the ROM file `rom` (whose bytes are `image`), as eec-bench's
/// `ledger_write` and `eec-run --write-ledger` do, after [`locate_probe`] over `lib`:
/// 1. refused when a ledger is already beside it ([`Located::Beside`], [`Located::BesideGroup`],
///    or the image's own file that does not match it, [`Located::MismatchStop`]); a shared file
///    of another strategy ([`Located::Mismatch`]) is passed over;
/// 2. unless `force_base`, an extends ledger when `lib` holds the image's strategy (or its EEC-V
///    group, by sha256 or by shared code banks);
/// 3. else a base ledger ([`base_ledger`]).
pub fn write_ledger_for(rom: &Path, image: &[u8], lib: &dyn Library, force_base: bool) -> Result<Written, String> {
    let name = rom.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| format!("{} is not an image file", rom.display()))?;
    let (name, stem) = names(&name)?;
    let w = Walked::new(image)?;
    let parent = match locate_probe(Some(rom), &w.probe(), lib) {
        Located::Beside { path, .. } | Located::BesideGroup { path, .. } | Located::MismatchStop { path, .. } => return Err(format!("a ledger is already beside the image: {}", path.display())),
        Located::Mismatch { then, .. } => then.parent(),
        other => other.parent(),
    };
    let lt = match parent.filter(|_| !force_base) {
        Some(p) => extends_from(&w, &name, &stem, image.len(), p.as_ref())?,
        None => base_from(&w, &name, &stem, image.len())?,
    };
    let path = write_beside(rom, &lt).map_err(|e| e.to_string())?;
    Ok(Written { path, form: lt.form })
}

/// EEC-V V3c, D11 rule (b): an old `<stem>.group.toml` beside `rom` (a copy of a library group,
/// or the group-style base file this program wrote for 8065 code before V3c, perhaps filled in by
/// hand) becomes `<stem>.ledger.toml`, when there is no `<stem>.ledger.toml` and no
/// `<stem>.group.toml.old` yet:
/// - an extends file of the library ledger of the image's key, when there is one;
/// - else a base ledger with the image's key (and `<stem>.code.sig`), aliasing the old group id,
///   and keeping the old file's `[sources]`, `[application.*]`, `[features]` and `[catalogue]`
///   where it has them.
///
/// The old file is renamed `<stem>.group.toml.old`: never deleted, never overwritten. Returns
/// the ledger written and the old file's new path, or `None` when there was nothing to convert.
/// A write that fails puts the old file back.
pub fn convert_beside_group(rom: &Path, image: &[u8], lib: &dyn Library) -> Result<Option<(PathBuf, PathBuf)>, String> {
    let name = rom.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| format!("{} is not an image file", rom.display()))?;
    let (name, stem) = names(&name)?;
    let dir = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let (group, ledger, old) = (dir.join(format!("{stem}.group.toml")), dir.join(format!("{stem}.ledger.toml")), dir.join(format!("{stem}.group.toml.old")));
    if !group.is_file() || ledger.exists() || old.exists() {
        return Ok(None);
    }
    let text = crate::bounded::read_text_max(&group).map_err(|e| format!("{}: {e}", group.display()))?;
    let tree = parse_toml(&text).map_err(|e| format!("{}: line {}: {}", group.display(), e.line, e.msg))?;
    let old_id = tree.get("identity").and_then(|i| match i {
        crate::toml::Value::Table(t) => t.get("group").or_else(|| t.get("extends")).and_then(|v| v.as_str()).map(str::to_string),
        _ => None,
    });
    let w = Walked::new(image)?;
    let lt = match lib.by_key(w.id.key()) {
        Some(p) => extends_from(&w, &name, &stem, image.len(), StrategyRef::Ledger(&p))?,
        None => {
            let mut lt = base_from(&w, &name, &stem, image.len())?;
            if let Some(id) = old_id.as_deref().filter(|g| g.starts_with("eecv-")) {
                lt.text = lt.text.replacen("\nstrategy   = ", &format!("\naliases    = [{}]\nstrategy   = ", q(id)), 1);
            }
            lt.text = keep_hand_filled(&lt.text, &text);
            lt
        }
    };
    std::fs::rename(&group, &old).map_err(|e| format!("{}: {e}", group.display()))?;
    match write_beside(rom, &lt) {
        Ok(path) => Ok(Some((path, old))),
        Err(e) => {
            let _ = std::fs::rename(&old, &group);
            Err(e.to_string())
        }
    }
}

/// `written` (a base ledger's text) with the old group file's own `[sources]`,
/// `[application.*]`, `[features]` and `[catalogue]` sections in place of the generated ones,
/// where the old file has them: what a person filled in by hand is kept.
fn keep_hand_filled(written: &str, old: &str) -> String {
    let sections = |t: &str| -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
        for line in t.split_inclusive('\n') {
            if line.starts_with('[') && !line.starts_with("[[") {
                out.push((line.trim_end().to_string(), line.to_string()));
            } else {
                out.last_mut().expect("one").1.push_str(line);
            }
        }
        out
    };
    let kept = |h: &str| h == "[sources]" || h == "[features]" || h == "[catalogue]" || h.starts_with("[application.");
    let old_s: Vec<(String, String)> = sections(old).into_iter().filter(|(h, _)| kept(h)).collect();
    let has = |want: &dyn Fn(&str) -> bool| old_s.iter().any(|(h, _)| want(h));
    let mut out = String::new();
    let mut placed = false;
    for (h, body) in sections(written) {
        let replaced = (h == "[sources]" && has(&|x| x == "[sources]")) || (h == "[features]" && has(&|x| x == "[features]")) || (h.starts_with("[application.") && has(&|x| x.starts_with("[application.")));
        if replaced {
            if !placed {
                for (_, b) in &old_s {
                    out.push_str(b);
                    if !b.ends_with("\n\n") {
                        out.push('\n');
                    }
                }
                placed = true;
            }
            continue;
        }
        out.push_str(&body);
    }
    out
}

/// The ledger to write beside the image `file_name` (bytes `image`) after [`locate`] found
/// `found`, as the UI does on every open (D5): `None` when a ledger is already beside it (or the
/// image's own file does not match it, which the user decides); an extends ledger of the library
/// strategy found (after a shared file of another strategy, too); else a base ledger. A refusal
/// (an image that does not load, or whose identity verdict is not ok) is the error.
pub fn ledger_to_write(found: &Located, image: &[u8], file_name: &str) -> Option<Result<LedgerText, String>> {
    match found {
        Located::Beside { .. } | Located::BesideGroup { .. } | Located::MismatchStop { .. } => None,
        Located::Mismatch { then, .. } => ledger_to_write(then, image, file_name),
        Located::InLibrary { parent } => Some(extends_ledger(image, file_name, parent.as_ref())),
        Located::Unknown => Some(base_ledger(image, file_name)),
    }
}

// ---------------------------------------------------------------- finding the ledger of a ROM

/// What [`locate`] needs of an image: its strategy key, its sha256, and the sha256 of each
/// mapped bank (an 8065 image).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    /// The identity walk's key ([`crate::identity::identify`]); `None` for an image that does not
    /// load. 8065 code has no identity scheme yet, but its key still names a ledger written for
    /// it, as P3MA's does.
    pub key: Option<StrategyKey>,
    /// 64 lower-case hex digits.
    pub sha256: String,
    /// (bank, sha256 of its mapped 64 KB), file order; empty for an 8061 image.
    pub banks: Vec<(u8, [u8; 32])>,
}

impl Probe {
    /// The probe of an image whose identity is already computed (`id`, from
    /// [`crate::identity::identify`]): no second walk.
    pub fn with_identity(image: &[u8], id: &crate::identity::Identity) -> Probe {
        Probe { key: Some(id.key()), sha256: crate::sha256::hex(image), banks: image_banks(image) }
    }

    /// The probe of an image: one identity walk for an 8061 image. An image that does not load
    /// has no key.
    pub fn of(image: &[u8]) -> Probe {
        match Walked::new(image) {
            Ok(w) => w.probe(),
            Err(_) => Probe { key: None, sha256: crate::sha256::hex(image), banks: Vec::new() },
        }
    }
}

/// The banks of an 8065 image, each with the sha256 of its mapped 64 KB, in file order; empty
/// for an 8061 image or one whose banks cannot be told apart.
pub fn image_banks(image: &[u8]) -> Vec<(u8, [u8; 32])> {
    match crate::image::classify(image) {
        Ok((info, banks)) if info.kind == crate::cpu::CpuKind::I8065 => banks.iter().map(|(b, m)| (*b, crate::sha256::digest(m))).collect(),
        _ => Vec::new(),
    }
}

/// The banks every member image of `g` found under its folder shares, byte for byte (bank and
/// sha256, in bank order): what a new image of the group must hold to match it by its code
/// (`docs/plans/ledger-beside-rom.md` D13, tier 2). Empty unless at least two member images are
/// read; a missing image, or one whose banks cannot be told apart, is left out.
pub fn shared_banks(g: &StrategyGroup) -> Vec<(u8, [u8; 32])> {
    let dir = Path::new(&g.source).parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let sets: Vec<Vec<(u8, [u8; 32])>> = g.members.iter().filter_map(|m| crate::bounded::read_file_max(dir.join(&m.image)).ok()).map(|b| image_banks(&b)).filter(|v| !v.is_empty()).collect();
    if sets.len() < 2 {
        return Vec::new();
    }
    let mut out: Vec<(u8, [u8; 32])> = sets[0].iter().filter(|bh| sets[1..].iter().all(|s| s.contains(bh))).copied().collect();
    out.sort();
    out
}

/// Whether an image with these `banks` holds every shared bank of `g` (none when `g` has none).
pub fn shares_banks(g: &StrategyGroup, banks: &[(u8, [u8; 32])]) -> bool {
    !g.shared_banks.is_empty() && g.shared_banks.iter().all(|bh| banks.contains(bh))
}

/// Whether the image of `sha256` is a member of `g` (tier 1).
fn is_member(g: &StrategyGroup, sha256: &str) -> bool {
    g.members.iter().any(|m| m.sha256.eq_ignore_ascii_case(sha256))
}

/// Where [`locate`] looks for an image's strategy once no ledger beside the ROM gave it.
pub trait Library {
    /// The ledger of strategy `key`.
    fn by_key(&self, key: StrategyKey) -> Option<Arc<StrategyLedger>>;
    /// The EEC-V group the image is a member of (its sha256), else the group whose shared banks
    /// it holds (`docs/plans/ledger-beside-rom.md` D13).
    fn group_for(&self, image_sha: &str, banks: &[(u8, [u8; 32])]) -> Option<Arc<StrategyGroup>>;
    /// The ledger or group an extends file names (`v3-…` or `eecv-…`): never an extends file
    /// itself.
    fn parent(&self, extends: &str) -> Option<Strategy>;
    /// The library's own strategy read from the file at `canonical`, so a file both beside a ROM
    /// and in a library folder is one strategy (D20).
    fn by_source(&self, canonical: &Path) -> Option<Strategy>;
}

/// A [`Library`] of one registry: the session, eec-bench, eec-run and the tests.
#[derive(Clone, Debug)]
pub struct RegistryLibrary(pub Arc<Registry>);

impl Library for RegistryLibrary {
    fn by_key(&self, key: StrategyKey) -> Option<Arc<StrategyLedger>> {
        self.0.by_key(key).cloned()
    }

    fn group_for(&self, image_sha: &str, banks: &[(u8, [u8; 32])]) -> Option<Arc<StrategyGroup>> {
        let gs = &self.0.groups;
        gs.iter().find(|g| is_member(g, image_sha)).or_else(|| gs.iter().find(|g| shares_banks(g, banks))).cloned()
    }

    fn parent(&self, extends: &str) -> Option<Strategy> {
        self.0.strategy(extends)
    }

    fn by_source(&self, canonical: &Path) -> Option<Strategy> {
        self.0.by_source(canonical)
    }
}

/// What [`locate`] found for an image.
#[derive(Clone, Debug)]
pub enum Located {
    /// A ledger beside the ROM that verifies against the image (the image's key is its key):
    /// a ledger, an extends ledger merged with its parent, or an orphan (its parent not found).
    Beside { ledger: Arc<StrategyLedger>, path: PathBuf },
    /// An EEC-V group file beside the ROM that the image is a member of (or shares the code
    /// banks of).
    BesideGroup { group: Arc<StrategyGroup>, path: PathBuf },
    /// A shared file beside the ROM (`ledger.toml` or `group.toml`) that does not verify or does
    /// not load, so it is not used; `then` is what the lookup found after it.
    Mismatch { path: PathBuf, reason: String, then: Box<Located> },
    /// The image's own file (`S.ledger.toml` or `S.group.toml`) that does not verify or does not
    /// load. The lookup stops: the file names this image, so the user decides.
    MismatchStop { path: PathBuf, reason: String },
    /// No ledger beside the ROM; the library holds the image's strategy (by key), else its EEC-V
    /// group (by sha256 or by shared banks).
    InLibrary { parent: Strategy },
    /// Nothing found.
    Unknown,
}

impl Located {
    /// The strategy found: beside the ROM, in the library, or after a shared file that did not
    /// match.
    pub fn strategy(&self) -> Option<Strategy> {
        match self {
            Located::Beside { ledger, .. } => Some(Strategy::Ledger(ledger.clone())),
            Located::BesideGroup { group, .. } => Some(Strategy::Group(group.clone())),
            Located::Mismatch { then, .. } => then.strategy(),
            Located::InLibrary { parent } => Some(parent.clone()),
            Located::MismatchStop { .. } | Located::Unknown => None,
        }
    }

    /// The strategy ledger found ([`Located::strategy`] when it is a ledger, not a group): its
    /// profile gates the strategy-specific features.
    pub fn ledger(&self) -> Option<Arc<StrategyLedger>> {
        match self.strategy() {
            Some(Strategy::Ledger(l)) => Some(l),
            _ => None,
        }
    }

    /// The library strategy to extend when nothing is beside the ROM.
    fn parent(&self) -> Option<Strategy> {
        match self {
            Located::InLibrary { parent } => Some(parent.clone()),
            _ => None,
        }
    }

    /// `"beside"`, `"library"`, `"mismatch"`, `"orphan"` (an extends file beside the ROM whose
    /// parent is not found) or `"none"`: the session's `info.ledger_state`.
    pub fn state(&self) -> &'static str {
        let orphan = |x: Option<&crate::ledger::Extension>| x.is_some_and(|x| x.parent == crate::ledger::ParentState::Missing);
        match self {
            Located::Beside { ledger, .. } if orphan(ledger.extends.as_ref()) => "orphan",
            Located::BesideGroup { group, .. } if orphan(group.extends.as_ref()) => "orphan",
            Located::Beside { .. } | Located::BesideGroup { .. } => "beside",
            Located::Mismatch { .. } | Located::MismatchStop { .. } => "mismatch",
            Located::InLibrary { .. } => "library",
            Located::Unknown => "none",
        }
    }

    /// The file that decided [`Located::state`]: the file beside the ROM (the one that did not
    /// match, for a mismatch), or the library strategy's source; `None` when nothing was found.
    pub fn source(&self) -> Option<String> {
        match self {
            Located::Beside { path, .. } | Located::BesideGroup { path, .. } | Located::Mismatch { path, .. } | Located::MismatchStop { path, .. } => Some(path.display().to_string()),
            Located::InLibrary { parent } => Some(parent.as_ref().source().to_string()),
            Located::Unknown => None,
        }
    }
}

/// The folder of the ROM file `rom` (`.` for a bare file name).
fn rom_dir(rom: &Path) -> PathBuf {
    rom.parent().filter(|d| !d.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// The image's strategy (`docs/plans/ledger-beside-rom.md` D4, D13), reading only:
/// 1. with `rom` given, the first of [`beside_candidates`] that exists, when it loads and
///    verifies against the image (a ledger: the image's key is its key; a group file: the image
///    is a member, or holds its shared banks). An extends file is merged with its parent from
///    `lib`, or is an orphan. A file the library also holds is the library's own (D20). The
///    image's own file that does not verify stops the lookup; a shared one is passed over;
/// 2. else `lib`: the ledger of the image's key, else the EEC-V group of its sha256 or of its
///    shared banks;
/// 3. else [`Located::Unknown`].
///
/// One walk of the code for an 8061 image ([`Probe::of`]); [`locate_probe`] takes the probe of
/// an image already walked.
pub fn locate(rom: Option<&Path>, image: &[u8], lib: &dyn Library) -> Located {
    locate_probe(rom, &Probe::of(image), lib)
}

/// [`locate`] with the image's probe already made.
pub fn locate_probe(rom: Option<&Path>, probe: &Probe, lib: &dyn Library) -> Located {
    if let Some(rom) = rom {
        let dir = rom_dir(&std::path::absolute(rom).unwrap_or_else(|_| rom.to_path_buf()));
        if let Some((path, own)) = beside_candidates(rom).into_iter().find(|(p, _)| p.is_file()) {
            // A strategy folder's own file (above `roms/`) is a library file: its folder is named
            // after its strategy (D10).
            let at = if path.parent() == Some(dir.as_path()) { Where::Beside } else { Where::Library };
            let reason = match read_beside(&path, at, lib) {
                Ok(s) => match verify(s.as_ref(), probe, &path) {
                    Ok(()) => {
                        return match s {
                            Strategy::Ledger(ledger) => Located::Beside { ledger, path },
                            Strategy::Group(group) => Located::BesideGroup { group, path },
                        };
                    }
                    Err(r) => r,
                },
                Err(r) => r,
            };
            return if own { Located::MismatchStop { path, reason } } else { Located::Mismatch { path, reason, then: Box::new(in_library(probe, lib)) } };
        }
    }
    in_library(probe, lib)
}

/// The bank order a member gives the file whose sha256 is `sha` (a dump detection cannot order:
/// ledger-format.md §4.2), with the ledger that gives it: the ledger beside `rom` first (as
/// [`locate_probe`] reads it), then the library's.
pub fn layout_for(rom: Option<&Path>, sha: &str, lib: &dyn Library, registry: &Registry) -> Option<(Arc<StrategyLedger>, crate::image::BankLayout)> {
    let beside = rom.and_then(|rom| {
        let dir = rom_dir(&std::path::absolute(rom).unwrap_or_else(|_| rom.to_path_buf()));
        let (path, _) = beside_candidates(rom).into_iter().find(|(p, _)| p.is_file())?;
        let at = if path.parent() == Some(dir.as_path()) { Where::Beside } else { Where::Library };
        match read_beside(&path, at, lib).ok()? {
            Strategy::Ledger(l) => {
                let lay = l.members.iter().find(|m| m.sha256.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(sha))).and_then(|m| m.layout.clone())?;
                Some((l, lay))
            }
            Strategy::Group(_) => None,
        }
    });
    beside.or_else(|| registry.layout_for(sha))
}

fn in_library(probe: &Probe, lib: &dyn Library) -> Located {
    let found = probe.key.and_then(|k| lib.by_key(k)).map(Strategy::Ledger).or_else(|| lib.group_for(&probe.sha256, &probe.banks).map(Strategy::Group));
    found.map_or(Located::Unknown, |parent| Located::InLibrary { parent })
}

/// Whether the strategy read from `path` is the image's.
fn verify(s: StrategyRef<'_>, probe: &Probe, path: &Path) -> Result<(), String> {
    match (s, probe.key) {
        (StrategyRef::Ledger(l), Some(k)) if l.key == k => Ok(()),
        (StrategyRef::Ledger(l), Some(k)) => Err(format!("{} is the ledger of {}, and the image's strategy key is {k}", path.display(), l.key)),
        (StrategyRef::Ledger(l), None) => Err(format!("{} is the ledger of {}, and the image has no strategy key (it does not load)", path.display(), l.key)),
        (StrategyRef::Group(g), _) if is_member(g, &probe.sha256) || shares_banks(g, &probe.banks) => Ok(()),
        (StrategyRef::Group(g), _) => Err(format!("{} is the group file of {}, and the image is not a member and does not hold its shared code banks", path.display(), g.group)),
    }
}

/// A file's identity for the caches: its canonical path, modification time and length.
type Stamp = (PathBuf, Option<std::time::SystemTime>, u64);

/// A file read beside a ROM, parsed once per [`Stamp`].
#[derive(Clone)]
enum Parsed {
    Strategy(Strategy),
    Extends(Arc<ExtendsFile>),
}

type ParseCache = HashMap<(Stamp, bool), Result<Parsed, String>>;
/// Merged extends files by stamp and parent (the parent's address), each with the parent it was
/// merged with: held, so that address names the same parent while the entry lives.
type MergeCache = HashMap<(Stamp, usize), (Option<Strategy>, Result<Strategy, String>)>;

/// Most entries either cache keeps; a full cache is emptied (the files are read again).
const MAX_CACHED: usize = 256;

/// The process-wide caches of files read beside ROMs (D20): parsed files by stamp, and extends
/// files merged with a parent by stamp and parent. A file read again unchanged is parsed once;
/// the caches hold `Arc`s and are bounded, so nothing outlives them.
fn caches() -> &'static Mutex<(ParseCache, MergeCache)> {
    static C: OnceLock<Mutex<(ParseCache, MergeCache)>> = OnceLock::new();
    C.get_or_init(|| Mutex::new((HashMap::new(), HashMap::new())))
}

fn refusal_text(r: Refusal) -> String {
    r.to_string().trim_end().to_string()
}

/// The `[identity] signature` file a ledger text names, read from `dir`; empty when it names
/// none or the file cannot be read (the parse then says so).
fn signature_bytes(text: &str, dir: &Path) -> Vec<u8> {
    let name = parse_toml(text).ok().and_then(|t| match t.get("identity") {
        Some(Value::Table(it)) => it.get("signature").and_then(Value::as_str).map(str::to_string),
        _ => None,
    });
    name.and_then(|n| crate::bounded::read_file_max(dir.join(n)).ok()).unwrap_or_default()
}

/// The ledger or group file at `path`, read beside a ROM (`at`: [`Where::Library`] for a
/// strategy folder's own file): the library's own strategy when `lib` holds the file, else the
/// file parsed (once per stamp), an extends file merged with its parent from `lib` or made an
/// orphan. The origin is [`Origin::Beside`] for a file the library does not hold.
fn read_beside(path: &Path, at: Where, lib: &dyn Library) -> Result<Strategy, String> {
    let canonical = std::fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Some(s) = lib.by_source(&canonical) {
        return Ok(s);
    }
    let meta = std::fs::metadata(&canonical).map_err(|e| format!("{}: {e}", path.display()))?;
    let stamp: Stamp = (canonical.clone(), meta.modified().ok(), meta.len());
    let cached = caches().lock().unwrap_or_else(|e| e.into_inner()).0.get(&(stamp.clone(), at == Where::Library)).cloned();
    let parsed = match cached {
        Some(p) => p,
        None => {
            let p = parse_beside(path, at);
            let mut c = caches().lock().unwrap_or_else(|e| e.into_inner());
            if c.0.len() >= MAX_CACHED {
                c.0.clear();
            }
            c.0.insert((stamp.clone(), at == Where::Library), p.clone());
            p
        }
    }?;
    let x = match parsed {
        Parsed::Strategy(s) => return Ok(s),
        Parsed::Extends(x) => x,
    };
    let parent = top_parent(lib, &x.extends);
    let addr = match &parent {
        Some(Strategy::Ledger(l)) => Arc::as_ptr(l) as usize,
        Some(Strategy::Group(g)) => Arc::as_ptr(g) as usize,
        None => 0,
    };
    if let Some((_, m)) = caches().lock().unwrap_or_else(|e| e.into_inner()).1.get(&(stamp.clone(), addr)).cloned() {
        return m;
    }
    let merged = merge(&x, parent.as_ref(), None);
    let mut c = caches().lock().unwrap_or_else(|e| e.into_inner());
    if c.1.len() >= MAX_CACHED {
        c.1.clear();
    }
    c.1.insert((stamp, addr), (parent, merged.clone()));
    merged
}

/// The parent an extends file names, when it is not an extends file itself (one level, §4.21).
fn top_parent(lib: &dyn Library, extends: &str) -> Option<Strategy> {
    lib.parent(extends).filter(|p| match p {
        Strategy::Ledger(l) => l.extends.is_none(),
        Strategy::Group(g) => g.extends.is_none(),
    })
}

/// `x` merged with `parent`, or made an orphan; with `origin` when given.
fn merge(x: &ExtendsFile, parent: Option<&Strategy>, origin: Option<Origin>) -> Result<Strategy, String> {
    match (parent, &x.members) {
        (Some(Strategy::Ledger(p)), _) => StrategyLedger::with_parent(x, p).map(|mut l| {
            l.origin = origin.unwrap_or(l.origin);
            Strategy::Ledger(Arc::new(l))
        }),
        (Some(Strategy::Group(p)), _) => StrategyGroup::with_parent(x, p).map(|mut g| {
            g.origin = origin.unwrap_or(g.origin);
            Strategy::Group(Arc::new(g))
        }),
        (None, ExtendsMembers::Ledger(_)) => StrategyLedger::orphan(x).map(|mut l| {
            l.origin = origin.unwrap_or(l.origin);
            Strategy::Ledger(Arc::new(l))
        }),
        (None, ExtendsMembers::Group(_)) => StrategyGroup::orphan(x).map(|mut g| {
            g.origin = origin.unwrap_or(g.origin);
            Strategy::Group(Arc::new(g))
        }),
    }
    .map_err(refusal_text)
}

/// Parses the file at `path`: an extends file, a group file (a name ending `group.toml`), else
/// a ledger with the signature it names. The caller caches it.
fn parse_beside(path: &Path, at: Where) -> Result<Parsed, String> {
    let text = crate::bounded::read_text_max(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let group = path.file_name().is_some_and(|n| n.to_string_lossy().ends_with("group.toml"));
    parse_text(&text, path, group, at, Origin::Beside, || signature_bytes(&text, &rom_dir(path)))
}

/// Parses `text`, the file at `path` (read or not yet written): an extends file, a group file
/// (`group`), else a ledger with the signature `sig` gives.
fn parse_text(text: &str, path: &Path, group: bool, at: Where, origin: Origin, sig: impl FnOnce() -> Vec<u8>) -> Result<Parsed, String> {
    let source = path.display().to_string();
    if crate::ledger::extends_of(text).is_some() {
        return ExtendsFile::parse(text, &source).map(|x| Parsed::Extends(Arc::new(x))).map_err(refusal_text);
    }
    if group {
        let mut g = StrategyGroup::parse_with(text, &source, at).map_err(refusal_text)?;
        g.origin = origin;
        g.shared_banks = shared_banks(&g);
        return Ok(Parsed::Strategy(Strategy::Group(Arc::new(g))));
    }
    let mut l = StrategyLedger::parse_with(text, &source, &sig(), at).map_err(refusal_text)?;
    l.origin = origin;
    Ok(Parsed::Strategy(Strategy::Ledger(Arc::new(l))))
}

/// The ledger `lt`, made for the ROM `rom` whose folder could not be written, held in memory
/// for this process only ([`Origin::Memory`]): parsed as if written beside it, an extends ledger
/// merged with its parent from `lib` (or an orphan). Each call parses it again; the caller
/// holds the result for as long as it needs it.
pub fn in_memory(rom: &Path, lt: &LedgerText, lib: &dyn Library) -> Result<Strategy, String> {
    let path = rom_dir(&std::path::absolute(rom).unwrap_or_else(|_| rom.to_path_buf())).join(lt.file_name());
    let sig = lt.sig.clone().unwrap_or_default();
    match parse_text(&lt.text, &path, lt.group_style, Where::Beside, Origin::Memory, || sig)? {
        Parsed::Strategy(s) => Ok(s),
        Parsed::Extends(x) => merge(&x, top_parent(lib, &x.extends).as_ref(), Some(Origin::Memory)),
    }
}

// --------------------------------------------------------------------------------- the user index

/// The environment variable that names the user index file (`docs/plans/ledger-beside-rom.md`
/// D17); otherwise it is `ledger-index` in [`app_dir`].
pub const INDEX_ENV: &str = "EEC_LEDGER_INDEX";

/// The user index file: [`INDEX_ENV`] when set, else `ledger-index` in [`app_dir`].
pub fn index_path(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    match env(INDEX_ENV) {
        Some(v) if !v.is_empty() => Some(PathBuf::from(v)),
        _ => app_dir(env).map(|d| d.join("ledger-index")),
    }
}

const INDEX_HEADER: &str = "# eec-emu ledger index 1";

/// Where an index entry came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A ledger of a library folder: rewritten on every scan.
    Library,
    /// A ledger read or written beside a ROM.
    Beside,
}

/// What an index entry's file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ledger,
    Group,
    /// An extends file: never a parent.
    Extends,
}

impl Kind {
    /// The kind of a strategy's file.
    pub fn of(s: StrategyRef) -> Kind {
        match s {
            StrategyRef::Ledger(l) if l.extends.is_some() => Kind::Extends,
            StrategyRef::Group(g) if g.extends.is_some() => Kind::Extends,
            StrategyRef::Ledger(_) => Kind::Ledger,
            StrategyRef::Group(_) => Kind::Group,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Ledger => "ledger",
            Kind::Group => "group",
            Kind::Extends => "extends",
        }
    }
}

/// One line of the index: a strategy key (`v3-…`), EEC-V group id (`eecv-…`), or for an extends
/// file the parent it names, and the file's absolute path; for a library group, its shared banks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    pub scope: Scope,
    pub kind: Kind,
    pub key: String,
    pub path: PathBuf,
    pub banks: Vec<(u8, [u8; 32])>,
}

impl IndexEntry {
    fn line(&self) -> Option<String> {
        let path = self.path.to_str().filter(|p| !p.contains(['\t', '\n', '\r']))?;
        let scope = if self.scope == Scope::Library { "library" } else { "beside" };
        let mut l = format!("{scope}\t{}\t{}\t{path}", self.kind.name(), self.key);
        if !self.banks.is_empty() {
            let banks: Vec<String> = self.banks.iter().map(|(b, h)| format!("{b:x}={}", crate::sha256::to_hex(h))).collect();
            l.push('\t');
            l.push_str(&banks.join(","));
        }
        Some(l)
    }

    fn parse(line: &str) -> Option<IndexEntry> {
        let f: Vec<&str> = line.split('\t').collect();
        let scope = match *f.first()? {
            "library" => Scope::Library,
            "beside" => Scope::Beside,
            _ => return None,
        };
        let kind = match *f.get(1)? {
            "ledger" => Kind::Ledger,
            "group" => Kind::Group,
            "extends" => Kind::Extends,
            _ => return None,
        };
        let (key, path) = (f.get(2)?.to_string(), PathBuf::from(f.get(3)?));
        let banks = match f.get(4) {
            None => Vec::new(),
            Some(b) => b.split(',').map(|x| x.split_once('=').and_then(|(b, h)| Some((u8::from_str_radix(b, 16).ok()?, crate::sha256::from_hex(h)?)))).collect::<Option<Vec<_>>>()?,
        };
        if key.is_empty() || !path.is_absolute() {
            return None;
        }
        Some(IndexEntry { scope, kind, key, path, banks })
    }

    /// Whether the file is still there and still names the entry's key (or group id, or for an
    /// extends file its parent).
    fn is_current(&self) -> bool {
        let Some(tree) = crate::bounded::read_text_max(&self.path).ok().and_then(|t| parse_toml(&t).ok()) else { return false };
        let Some(Value::Table(it)) = tree.get("identity") else { return false };
        let field = match self.kind {
            Kind::Ledger => "key",
            Kind::Group => "group",
            Kind::Extends => "extends",
        };
        it.get(field).and_then(Value::as_str) == Some(self.key.as_str()) && (self.kind == Kind::Extends || it.get("extends").is_none())
    }
}

/// The user index (D17): every library-folder ledger and every ledger read or written beside a
/// ROM, by key, in a small file. A convenience, never the source of truth: stale lines are
/// skipped when read and dropped when written, and a write that fails is ignored by callers.
#[derive(Clone, Debug)]
pub struct Index {
    path: PathBuf,
    entries: Vec<IndexEntry>,
}

impl Index {
    /// The index at `path`, its stale lines (a missing file, or one that no longer names the
    /// line's key) and unreadable lines skipped; empty when the file is missing.
    pub fn load(path: &Path) -> Index {
        let text = crate::bounded::read_text_max(path).unwrap_or_default();
        let entries = text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).filter_map(IndexEntry::parse).filter(IndexEntry::is_current).collect();
        Index { path: path.to_path_buf(), entries }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Library lines first (in folder order), then beside lines (in the order recorded).
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    /// Replaces every library line with the ledgers and groups of `reg` (a scan of the library
    /// folders), in its order.
    pub fn record_library(&mut self, reg: &Registry) {
        let abs = |s: &str| std::fs::canonicalize(s).unwrap_or_else(|_| PathBuf::from(s));
        let mut lib: Vec<IndexEntry> = reg.ledgers.iter().map(|l| IndexEntry { scope: Scope::Library, kind: Kind::Ledger, key: l.key.to_string(), path: abs(&l.source), banks: Vec::new() }).collect();
        lib.extend(reg.groups.iter().map(|g| IndexEntry { scope: Scope::Library, kind: Kind::Group, key: g.group.clone(), path: abs(&g.source), banks: g.shared_banks.clone() }));
        lib.extend(self.entries.drain(..).filter(|e| e.scope == Scope::Beside));
        self.entries = lib;
    }

    /// Records a file read or written beside a ROM (replacing any line for the same file).
    pub fn record_beside(&mut self, kind: Kind, key: &str, path: &Path) {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.entries.retain(|e| !(e.scope == Scope::Beside && e.path == path));
        self.entries.push(IndexEntry { scope: Scope::Beside, kind, key: key.to_string(), path, banks: Vec::new() });
    }

    /// Writes the index (creating its folder): to a temporary file, renamed into place.
    pub fn save(&self) -> Result<(), String> {
        let dir = self.path.parent().filter(|d| !d.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut text = format!("{INDEX_HEADER}\n");
        for l in self.entries.iter().filter_map(IndexEntry::line) {
            text.push_str(&l);
            text.push('\n');
        }
        let tmp = dir.join(format!(".ledger-index.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &self.path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("{}: {e}", self.path.display())
        })
    }

    /// The beside files of `kind` with `key`, in the order recorded.
    fn beside(&self, kind: Kind, key: &str) -> impl Iterator<Item = &Path> {
        let key = key.to_string();
        self.entries.iter().filter(move |e| e.scope == Scope::Beside && e.kind == kind && e.key == key).map(|e| e.path.as_path())
    }

    fn beside_of(&self, kind: Kind) -> impl Iterator<Item = &Path> {
        self.entries.iter().filter(move |e| e.scope == Scope::Beside && e.kind == kind).map(|e| e.path.as_path())
    }
}

/// The UI's [`Library`]: the ledgers of its library folders (scanned into `registry`), then the
/// ledgers and group files the index records beside ROMs (read on demand, cached by stamp).
/// Extends files are never parents.
pub struct IndexLibrary {
    pub registry: Arc<Registry>,
    pub index: Index,
}

impl IndexLibrary {
    /// The file at `path` as a strategy that is not an extends file.
    fn read(&self, path: &Path) -> Option<Strategy> {
        let at = if path.file_name().is_some_and(|n| n == "ledger.toml" || n == "group.toml") { Where::Library } else { Where::Beside };
        read_beside(path, at, &RegistryLibrary(self.registry.clone())).ok().filter(|s| Kind::of(s.as_ref()) != Kind::Extends)
    }
}

impl Library for IndexLibrary {
    fn by_key(&self, key: StrategyKey) -> Option<Arc<StrategyLedger>> {
        self.registry.by_key(key).cloned().or_else(|| {
            self.index.beside(Kind::Ledger, &key.to_string()).find_map(|p| match self.read(p) {
                Some(Strategy::Ledger(l)) if l.key == key => Some(l),
                _ => None,
            })
        })
    }

    fn group_for(&self, image_sha: &str, banks: &[(u8, [u8; 32])]) -> Option<Arc<StrategyGroup>> {
        RegistryLibrary(self.registry.clone()).group_for(image_sha, banks).or_else(|| {
            let gs: Vec<Arc<StrategyGroup>> = self.index.beside_of(Kind::Group).filter_map(|p| match self.read(p) {
                Some(Strategy::Group(g)) => Some(g),
                _ => None,
            }).collect();
            gs.iter().find(|g| is_member(g, image_sha)).or_else(|| gs.iter().find(|g| shares_banks(g, banks))).cloned()
        })
    }

    fn parent(&self, extends: &str) -> Option<Strategy> {
        self.registry.strategy(extends).or_else(|| {
            let kind = if extends.starts_with("eecv-") { Kind::Group } else { Kind::Ledger };
            self.index.beside(kind, extends).find_map(|p| self.read(p)).filter(|s| s.as_ref().key() == extends)
        })
    }

    fn by_source(&self, canonical: &Path) -> Option<Strategy> {
        self.registry.by_source(canonical)
    }
}

/// Test helpers for the crate's own unit tests: the repository's ledgers, read at run time (test
/// binaries are not shipped, so they may name the source tree).
#[cfg(test)]
pub(crate) mod tests {
    use crate::ledger::{Registry, StrategyLedger};
    use std::sync::Arc;
    use std::sync::OnceLock;

    /// The repository's ledger folder, loaded once with [`Registry::load_dir`].
    pub(crate) fn library() -> &'static Arc<Registry> {
        static REG: OnceLock<Arc<Registry>> = OnceLock::new();
        REG.get_or_init(|| {
            let dir = super::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository's ledger folder");
            Registry::load_dir(&dir).unwrap_or_else(|rs| panic!("{}", rs.iter().map(|r| r.to_string()).collect::<String>()))
        })
    }

    /// The GUFB (A9L) ledger of [`library`].
    pub(crate) fn gufb() -> &'static Arc<StrategyLedger> {
        library().ledgers.iter().find(|l| l.strategy == "GUFB").expect("the GUFB ledger")
    }

    /// GUFB's `cal:` view.
    pub(crate) fn gufb_cal() -> crate::defs::Ledger<'static> {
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
