//! Trouble-code descriptions (scan-tool plan §3.5; owner, 2026-11-28: every flash code and every
//! error code shown carries its human description). A description is data with a source, never
//! code: one definitions file a code family (`definitions/codes/<family>.toml`, schema `codes`),
//! named by the strategy's ledger (`[codes] families`), with the ledger's own entries
//! (`[codes.text]`) first where its line differs. A code with no entry shows bare.

use crate::defs::Label;
use crate::toml::{parse_toml, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Most codes a family file may hold.
pub const MAX_CODES: usize = 4096;
/// Longest description, characters.
pub const MAX_TEXT: usize = 80;

/// How a family writes its codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeStyle {
    /// Digits: EEC-IV flash and DCL codes (`112`).
    Decimal,
    /// A letter and four hex digits: OBD-II (`P0340`).
    Obd2,
}

/// One code's description and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeText {
    pub text: Arc<str>,
    pub label: Label,
    pub src: Arc<str>,
    /// The family file it came from, or `None` for the ledger's own entry.
    pub family: Option<Arc<str>>,
}

/// A family file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeFamily {
    pub family: Arc<str>,
    pub title: Arc<str>,
    pub style: CodeStyle,
    pub source: Arc<str>,
    pub codes: BTreeMap<String, CodeText>,
}

/// Why a family file is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeFileError {
    pub file: String,
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for CodeFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} line {}: {}", self.file, self.line, self.reason)
    }
}

impl std::error::Error for CodeFileError {}

/// Whether `code` is written as `style` writes codes.
pub fn code_fits(style: CodeStyle, code: &str) -> bool {
    match style {
        CodeStyle::Decimal => !code.is_empty() && code.len() <= 4 && code.bytes().all(|b| b.is_ascii_digit()),
        CodeStyle::Obd2 => code.len() == 5 && matches!(code.as_bytes()[0], b'P' | b'C' | b'B' | b'U') && code[1..].bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)),
    }
}

/// A description as the copy rules want it: brief, one line, no trailing period.
pub fn text_fits(t: &str) -> bool {
    !t.is_empty() && t.chars().count() <= MAX_TEXT && !t.contains('\n') && !t.ends_with('.')
}

impl CodeFamily {
    pub fn parse(text: &str, file: &str) -> Result<CodeFamily, CodeFileError> {
        let err = |line: usize, reason: String| CodeFileError { file: file.to_string(), line, reason };
        let root = parse_toml(text).map_err(|e| err(e.line, e.msg))?;
        let Some(Value::Table(head)) = root.get("file") else { return Err(err(1, "no [file] table".into())) };
        let line = |k: &str| head.entries.iter().find(|e| e.key == k).map_or(1, |e| e.line);
        if head.get("schema").and_then(Value::as_str) != Some("codes") {
            return Err(err(line("schema"), "file.schema is not \"codes\"".into()));
        }
        let s = |k: &str| head.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(Arc::<str>::from).ok_or_else(|| err(line(k), format!("file.{k} is a non-empty string")));
        let family = s("family")?;
        let style = match head.get("format").and_then(Value::as_str) {
            Some("decimal") => CodeStyle::Decimal,
            Some("obd2") => CodeStyle::Obd2,
            _ => return Err(err(line("format"), "file.format is \"decimal\" or \"obd2\"".into())),
        };
        let (title, source) = (s("title")?, s("source")?);
        let Some(Value::Table(rows)) = root.get("code") else { return Err(err(1, "no [code.*] entries".into())) };
        if rows.entries.len() > MAX_CODES {
            return Err(err(1, format!("more than {MAX_CODES} codes")));
        }
        let mut codes = BTreeMap::new();
        for e in &rows.entries {
            if !code_fits(style, &e.key) {
                return Err(err(e.line, format!("code.{}: not a {} code", e.key, if style == CodeStyle::Decimal { "decimal" } else { "P/C/B/U" })));
            }
            let Value::Table(t) = &e.value else { return Err(err(e.line, format!("code.{}: not a table", e.key))) };
            let at = |k: &str| t.entries.iter().find(|x| x.key == k).map_or(e.line, |x| x.line);
            let label = match t.get("label").and_then(Value::as_str) {
                Some("FACT") => Label::Fact,
                Some("INFERENCE") => Label::Inference,
                _ => return Err(err(at("label"), format!("code.{}: label is FACT or INFERENCE (an UNKNOWN code is left out and listed as a gap)", e.key))),
            };
            let text = t.get("text").and_then(Value::as_str).filter(|x| text_fits(x)).ok_or_else(|| err(at("text"), format!("code.{}: text is one line of 1 to {MAX_TEXT} characters with no trailing period", e.key)))?;
            let src = t.get("src").and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or_else(|| err(at("src"), format!("code.{}: no src", e.key)))?;
            codes.insert(e.key.clone(), CodeText { text: text.into(), label, src: src.into(), family: Some(family.clone()) });
        }
        Ok(CodeFamily { family, title, style, source, codes })
    }

    /// The file `<name>.toml` under `definitions/codes/`, up the folders from each place in `near`.
    pub fn find(name: &str, near: &[&Path]) -> Option<PathBuf> {
        let file = format!("{name}.toml");
        near.iter().flat_map(|p| p.ancestors()).flat_map(|a| [a.join("emulator/definitions/codes").join(&file), a.join("definitions/codes").join(&file)]).find(|p| p.is_file())
    }

    pub fn load(path: &Path) -> Result<CodeFamily, CodeFileError> {
        let file = path.display().to_string();
        let text = crate::bounded::read_text(path, crate::bounded::MAX_TEXT_BYTES).map_err(|e| CodeFileError { file: file.clone(), line: 0, reason: e.to_string() })?;
        CodeFamily::parse(&text, &file)
    }

    pub fn for_name(name: &str, near: &[&Path]) -> Result<CodeFamily, CodeFileError> {
        let path = CodeFamily::find(name, near).ok_or_else(|| CodeFileError { file: format!("definitions/codes/{name}.toml"), line: 0, reason: "not found beside the ledger or the working folder".into() })?;
        CodeFamily::load(&path)
    }
}

/// A strategy's descriptions: its own entries, then its families in the ledger's order. An own
/// entry with no text (`label = "UNKNOWN"`) stops the look-up: the family's words do not apply to
/// this strategy, and the code shows bare.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeBook {
    pub own: BTreeMap<String, Option<CodeText>>,
    pub families: Vec<Arc<CodeFamily>>,
    /// The ledger says the families are another line's words (`families` INFERENCE): a family's
    /// description reads as INFERENCE for this strategy.
    pub families_inferred: bool,
}

impl CodeBook {
    /// The description of `code` (as the strategy's format writes it), if any source gives one.
    pub fn text(&self, code: &str) -> Option<CodeText> {
        match self.own.get(code) {
            Some(own) => own.clone(),
            None => {
                let mut t = self.families.iter().find_map(|f| f.codes.get(code)).cloned()?;
                if self.families_inferred && t.label == Label::Fact {
                    t.label = Label::Inference;
                }
                Some(t)
            }
        }
    }

    /// Whether the ledger says, for `code`, that no description applies.
    pub fn withheld(&self, code: &str) -> bool {
        matches!(self.own.get(code), Some(None))
    }
}
