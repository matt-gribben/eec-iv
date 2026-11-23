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
    let scope = crate::details::Scope { cpu: &w.cpu, cursor: &cursor, code: &w.map, identity: &w.id, ledger: None, image: "" };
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
    if w.is_8065() {
        let short8: String = w.sha256.chars().take(8).collect();
        let short_name = if stem.chars().all(|c| c.is_ascii_alphanumeric()) { stem.to_string() } else { short8.clone() };
        let id = member_id(stem, &[]);
        t.push_str(&format!("# Written by eec-emu beside {shown} from the image alone (ledger-format.md §14.12): 8065 code has\n"));
        t.push_str("# no strategy key yet, so this is an EEC-V group-style file named by the image's sha256.\n\n");
        t.push_str("[identity]\n");
        t.push_str(&format!("group      = {}\n", q(&format!("eecv-{short8}"))));
        t.push_str(&format!("strategy   = {}\n", q(&short8)));
        t.push_str(&format!("short_name = {}\n", q(&short_name)));
        t.push_str("label      = \"FACT\"\n");
        t.push_str("src        = \"the first 8 hex digits of the image's sha256 (computed by eec-emu); 8065 code has no strategy key\"\n\n");
        group_member(&mut t, &id, name, size, w);
        t.push_str(UNKNOWN_APPLICATION);
        t.push_str("[features]\n");
        let processor = if w.info.bank_map.len() == 1 { format!("8065 code in a {} single-bank image", size_text(size)) } else { "8065".to_string() };
        fact_line(&mut t, "processor", &processor, "eec-emu image classification");
        let banks: Vec<String> = w.info.bank_map.iter().map(|b| format!("{b:x}")).collect();
        fact_line(&mut t, "banks", &format!("{} ({}, file slots hold banks [{}]; {})", w.info.bank_map.len(), size_text(size), banks.join(", "), w.info.detected_by), "eec-emu image classification");
        fact_line(&mut t, "checksum", &checksum_8065(w), "eec-emu code checksum");
        return Ok(LedgerText { form: Form::Group, stem: stem.to_string(), group_style: true, text: t, sig: None });
    }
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
    fact_line(&mut t, "processor", "8061", "eec-emu image classification");
    fact_line(&mut t, "banks", &format!("1 ({} image)", size_text(size)), "eec-emu image classification");
    fact_line(&mut t, "checksum", &checksum_8061(w), "eec-emu identity checksum table");
    fact_line(&mut t, "lookups", &lookups_text(&w.cpu.bus), "eec-emu lookup-routine patterns");
    t.push_str("\n[profile]\ncapabilities = []\n");
    let calls = table_calls_comment(w);
    if !calls.is_empty() {
        t.push('\n');
        t.push_str(&calls);
    }
    Ok(LedgerText { form: Form::Base, stem: stem.to_string(), group_style: false, text: t, sig: Some(sig) })
}

/// The base ledger of an image (§14.12), from its bytes alone: a pure function. `file_name` is
/// the image's file name (its stem names the files). An 8061 image gets a ledger and its code
/// signature; an 8065 image a group-style file. Refused for an image that does not load, and
/// for an 8061 image whose identity verdict is not ok (nothing is written for those).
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
/// folder is named `roms`.
pub fn beside_candidates(rom: &Path) -> Vec<(PathBuf, bool)> {
    let dir = rom.parent().filter(|d| !d.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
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

/// Whether the ledger file `path` names the image: its key (or the key it extends) is the
/// image's, or one of its members has the image's sha256.
fn names_image(path: &Path, w: &Walked) -> bool {
    let Some(tree) = std::fs::read_to_string(path).ok().and_then(|t| parse_toml(&t).ok()) else { return false };
    let key = w.id.key().to_string();
    if let Some(Value::Table(it)) = tree.get("identity") {
        if ["key", "extends"].iter().any(|k| it.get(k).and_then(Value::as_str) == Some(key.as_str())) {
            return true;
        }
    }
    let Some(Value::Table(members)) = tree.get("members") else { return false };
    members.entries.iter().any(|m| matches!(&m.value, Value::Table(m) if m.get("sha256").and_then(Value::as_str) == Some(w.sha256.as_str())))
}

/// A ledger written beside a ROM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub path: PathBuf,
    pub form: Form,
}

/// Writes the ledger beside the ROM file `rom` (whose bytes are `image`), as eec-bench's
/// `ledger_write` and `eec-run --write-ledger` do:
/// 1. refused when a ledger is already beside it: the image's own file, or a shared file
///    (`ledger.toml`, `group.toml`, D4) that names the image; a shared file of another strategy
///    is passed over;
/// 2. unless `force_base`, an extends ledger when `reg` holds a ledger with the image's key, or
///    an EEC-V group with a member of the image's sha256;
/// 3. else a base ledger ([`base_ledger`]).
pub fn write_ledger_for(rom: &Path, image: &[u8], reg: &crate::ledger::Registry, force_base: bool) -> Result<Written, String> {
    use crate::ledger::StrategyRef;
    let name = rom.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| format!("{} is not an image file", rom.display()))?;
    let (name, stem) = names(&name)?;
    let w = Walked::new(image)?;
    for (p, own) in beside_candidates(rom) {
        if p.is_file() && (own || names_image(&p, &w)) {
            return Err(format!("a ledger is already beside the image: {}", p.display()));
        }
    }
    let parent = if force_base {
        None
    } else {
        reg.by_key(w.id.key()).map(StrategyRef::Ledger).or_else(|| reg.groups.iter().find(|g| g.members.iter().any(|m| m.sha256 == w.sha256)).map(StrategyRef::Group))
    };
    let lt = match parent {
        Some(p) => extends_from(&w, &name, &stem, image.len(), p)?,
        None => base_from(&w, &name, &stem, image.len())?,
    };
    let path = write_beside(rom, &lt).map_err(|e| e.to_string())?;
    Ok(Written { path, form: lt.form })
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
