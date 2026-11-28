//! Copy lint (UI polish spec §7 S0 and the §8 "never again" list): the mechanical text rules,
//! checked on every string that can reach the screen.
//!
//! - **Source part:** every string literal in `ui/src/**/*.rs` (this file excepted). Comments,
//!   items under `#[cfg(test)]`, and the arguments of `expect`, `panic!`, `unreachable!`,
//!   `assert*!`, `eprintln!` and `println!` (never on screen) are skipped.
//! - **Value part:** core strings the UI renders, checked as values, not as source (the core keeps
//!   provenance in fields the UI never shows): the built-in definition's names, units and
//!   `used_when`; every log line and end status of each built-in routine run against a stub host;
//!   the built-in routine texts the editor shows; and the ROM load errors.
//!
//! A hit is allowed only by an entry in `copy_lint_allow.txt` (`file:needle | reason`, the needle
//! a substring of the offending string); an entry that allows nothing fails the test, so the
//! list only shrinks as the copy is fixed.

use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::phase::{PhaseReadout, PhaseSource, StartPhase};
use eec_emu::power::{KeyPosition, Release};
use eec_emu::routine::{self, RoutineHost, RoutineRun};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Banned anywhere in a string, case-sensitive.
const BANNED: &[&str] = &["\u{2014}", "\u{2013}", "\u{2026}", "...", "(s)", "docs/", ".md", "Cmd-", "(Cmd", "A/F"];
/// Banned as whole words (or phrases), any case.
const BANNED_WORDS: &[&str] = &["yet", "todo", "planned", "not supported", "not known", "assumed", "research", "engine simulator", "module", "not modelled", "not modeled", "no model", "unmodelled", "unmodeled"];

const ALLOW: &str = include_str!("copy_lint_allow.txt");

/// The rule `text` breaks first, if any.
fn rule_broken(text: &str) -> Option<&'static str> {
    if let Some(b) = BANNED.iter().find(|b| text.contains(**b)) {
        return Some(b);
    }
    let lower = text.to_lowercase();
    BANNED_WORDS.iter().copied().find(|w| has_word(&lower, w))
}

/// Whether `phrase` occurs in `text` with no letter or digit right before or after it.
fn has_word(text: &str, phrase: &str) -> bool {
    let word_char = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut from = 0;
    while let Some(i) = text[from..].find(phrase) {
        let start = from + i;
        let end = start + phrase.len();
        if !word_char(text[..start].chars().next_back()) && !word_char(text[end..].chars().next()) {
            return true;
        }
        from = start + phrase.chars().next().map_or(1, char::len_utf8);
    }
    false
}

// --------------------------------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Str(String),
    Ident(String),
    Punct(char),
}

/// Tokens of a Rust source file with their lines; comments dropped, literals unescaped.
fn lex(src: &str) -> Vec<(Tok, usize)> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1usize);
    let at = |k: usize| c.get(k).copied().unwrap_or('\0');
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            loop {
                if i >= c.len() {
                    break;
                }
                if c[i] == '/' && at(i + 1) == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && at(i + 1) == '/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == '"' {
            let start = line;
            let (s, next, lines) = string(&c, i + 1);
            out.push((Tok::Str(s), start));
            line += lines;
            i = next;
        } else if ch == '\'' {
            // A char literal ('x', '\n', '\u{..}') or a lifetime / label ('a).
            if at(i + 1) == '\\' {
                let mut k = i + 3;
                while k < c.len() && c[k] != '\'' {
                    k += 1;
                }
                i = k + 1;
            } else if at(i + 2) == '\'' {
                i += 3;
            } else {
                i += 1;
            }
        } else if ch.is_alphanumeric() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let word: String = c[s..i].iter().collect();
            // Raw and byte strings: r"..", r#".."#, b"..", br"..".
            if matches!(word.as_str(), "r" | "br") && (at(i) == '"' || at(i) == '#') {
                let mut hashes = 0;
                while at(i) == '#' {
                    hashes += 1;
                    i += 1;
                }
                if at(i) == '"' {
                    let start = line;
                    i += 1;
                    let body_start = i;
                    loop {
                        if i >= c.len() {
                            break;
                        }
                        if c[i] == '"' && (0..hashes).all(|h| at(i + 1 + h) == '#') {
                            break;
                        }
                        if c[i] == '\n' {
                            line += 1;
                        }
                        i += 1;
                    }
                    out.push((Tok::Str(c[body_start..i.min(c.len())].iter().collect()), start));
                    i += 1 + hashes;
                    continue;
                }
            }
            if word == "b" && at(i) == '"' {
                let start = line;
                let (s, next, lines) = string(&c, i + 1);
                out.push((Tok::Str(s), start));
                line += lines;
                i = next;
                continue;
            }
            out.push((Tok::Ident(word), line));
        } else {
            out.push((Tok::Punct(ch), line));
            i += 1;
        }
    }
    out
}

/// A string body from `i` (after the opening quote): its unescaped text, the index after the
/// closing quote, and the newlines it spans.
fn string(c: &[char], mut i: usize) -> (String, usize, usize) {
    let mut s = String::new();
    let mut lines = 0;
    while i < c.len() && c[i] != '"' {
        if c[i] == '\\' && i + 1 < c.len() {
            i += 1;
            match c[i] {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '0' => s.push('\0'),
                'u' => {
                    let mut k = i + 2;
                    let mut hex = String::new();
                    while k < c.len() && c[k] != '}' {
                        hex.push(c[k]);
                        k += 1;
                    }
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        s.push(ch);
                    }
                    i = k;
                }
                '\n' => {
                    // Line continuation: the newline and the next line's indent are dropped.
                    lines += 1;
                    while i + 1 < c.len() && c[i + 1].is_whitespace() {
                        if c[i + 1] == '\n' {
                            lines += 1;
                        }
                        i += 1;
                    }
                }
                other => s.push(other),
            }
        } else {
            if c[i] == '\n' {
                lines += 1;
            }
            s.push(c[i]);
        }
        i += 1;
    }
    (s, i + 1, lines)
}

/// Calls whose string arguments never reach the screen.
const OFF_SCREEN: &[&str] = &["expect", "panic", "unreachable", "assert", "assert_eq", "assert_ne", "debug_assert", "eprintln", "println", "todo", "unimplemented"];

/// The string literals of a source file that can reach the screen, with their lines.
pub(crate) fn screen_strings(src: &str) -> Vec<(String, usize)> {
    let toks = lex(src);
    let mut out = Vec::new();
    // For each open parenthesis: whether it belongs to an off-screen call (or is inside one).
    let mut parens: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        // `#[cfg(test)]` takes the next item out: up to its `;` or through its `{ .. }`.
        if is_cfg_test(&toks, i) {
            let mut k = i + 7;
            // Further attributes on the same item.
            while matches!(toks.get(k), Some((Tok::Punct('#'), _))) && matches!(toks.get(k + 1), Some((Tok::Punct('['), _))) {
                let mut depth = 0;
                k += 1;
                while let Some((t, _)) = toks.get(k) {
                    match t {
                        Tok::Punct('[') => depth += 1,
                        Tok::Punct(']') => {
                            depth -= 1;
                            if depth == 0 {
                                k += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    k += 1;
                }
            }
            while let Some((t, _)) = toks.get(k) {
                match t {
                    Tok::Punct(';') => {
                        k += 1;
                        break;
                    }
                    Tok::Punct('{') => {
                        let mut depth = 0;
                        while let Some((t, _)) = toks.get(k) {
                            match t {
                                Tok::Punct('{') => depth += 1,
                                Tok::Punct('}') => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                            k += 1;
                        }
                        k += 1;
                        break;
                    }
                    _ => k += 1,
                }
            }
            i = k;
            continue;
        }
        match &toks[i].0 {
            Tok::Punct('(') => {
                let inside = parens.last().copied().unwrap_or(false);
                let callee = match (i.checked_sub(1).map(|k| &toks[k].0), i.checked_sub(2).map(|k| &toks[k].0)) {
                    (Some(Tok::Ident(f)), _) => Some(f),
                    (Some(Tok::Punct('!')), Some(Tok::Ident(f))) => Some(f),
                    _ => None,
                };
                parens.push(inside || callee.is_some_and(|f| OFF_SCREEN.contains(&f.as_str())));
            }
            Tok::Punct(')') => {
                parens.pop();
            }
            Tok::Str(s) if !parens.last().copied().unwrap_or(false) => out.push((s.clone(), toks[i].1)),
            _ => {}
        }
        i += 1;
    }
    out
}

fn is_cfg_test(toks: &[(Tok, usize)], i: usize) -> bool {
    let want = [Tok::Punct('#'), Tok::Punct('['), Tok::Ident("cfg".into()), Tok::Punct('('), Tok::Ident("test".into()), Tok::Punct(')'), Tok::Punct(']')];
    toks.len() >= i + want.len() && toks[i..i + want.len()].iter().zip(&want).all(|((t, _), w)| t == w)
}

// --------------------------------------------------------------------------------- the values

/// A routine host with a fake clock: no CPU, an engine that is never stepped (it "starts" as soon
/// as it is cranked), no module readings, no codes. It has a key, and a phase that follows the key
/// and the engine's mode, so the key and phase lines run as far as on a real host.
struct StubHost {
    t: f64,
    engine: Option<EngineSim>,
    key: KeyPosition,
    history: Vec<(f64, StartPhase)>,
}

impl StubHost {
    fn new(engine: Option<EngineSim>) -> StubHost {
        StubHost { t: 0.0, engine, key: KeyPosition::On, history: Vec::new() }
    }

    fn stub_phase(&self) -> StartPhase {
        match (self.key.vpwr(), self.engine.as_ref().map(|e| e.mode())) {
            (false, _) => StartPhase::Unpowered,
            (true, Some(EngineMode::Crank)) => StartPhase::Crank,
            (true, Some(EngineMode::Run)) => StartPhase::Running,
            _ => StartPhase::KeyOn,
        }
    }
}

impl RoutineHost for StubHost {
    fn now_s(&self) -> f64 {
        self.t
    }
    fn engine(&mut self) -> Option<&mut EngineSim> {
        self.engine.as_mut()
    }
    fn readings(&self) -> Option<eec_emu::engine::DashboardReadings> {
        None
    }
    fn set_sti(&mut self, _: bool) {}
    fn key_cycle(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn codes(&mut self) -> Vec<eec_emu::sto::StoBlock> {
        Vec::new()
    }
    /// Records the position; START cranks the stub engine, as `start` does.
    fn set_key(&mut self, position: KeyPosition, _: Release) -> Result<(), String> {
        match (position, self.engine.as_mut()) {
            (KeyPosition::Start, None) => return Err("START needs an engine to crank".into()),
            (KeyPosition::Start, Some(e)) => e.crank(),
            (p, Some(e)) if !p.ignition() => e.stop(),
            _ => {}
        }
        self.key = position;
        self.history.push((self.t, self.stub_phase()));
        Ok(())
    }
    fn phase(&self) -> Option<PhaseReadout> {
        let source = if self.engine.is_some() { PhaseSource::Plant } else { PhaseSource::PowerOnly };
        Some(PhaseReadout::bare(self.stub_phase(), source, self.key, self.key.vpwr()))
    }
    fn phase_history(&self) -> Vec<(f64, StartPhase)> {
        self.history.clone()
    }
}

/// The engine of every repository ledger that declares one (GUFB's TFI and ANY1's EDIS-6 among
/// them), so each one's strings are checked.
fn every_engine() -> Vec<EngineSim> {
    let engines: Vec<EngineSim> = crate::test_library::library().ledgers.iter().filter_map(EngineSim::for_ledger).collect();
    assert!(!engines.is_empty(), "a ledger with an engine");
    engines
}

/// Every log line and end status of the built-in routines, run against the stub host with each
/// engine and without one, and stopped by the user.
fn routine_strings() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (file, text) in routine::BUILTIN {
        let r = routine::parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
        for engine in every_engine().into_iter().map(Some).chain([None]) {
            let mut host = StubHost::new(engine);
            let mut run = RoutineRun::new(r.clone());
            while run.is_running() && host.t < 5000.0 {
                run.poll(&mut host);
                if let Some(e) = host.engine.as_mut().filter(|e| e.mode() == EngineMode::Crank) {
                    e.set_mode(EngineMode::Run);
                }
                host.t += 0.25;
            }
            out.extend(run.log.iter().map(|l| l.text.clone()));
            if let routine::RunStatus::Aborted(why) = &run.status {
                out.insert(why.clone());
            }
        }
        for engine in every_engine() {
            let mut host = StubHost::new(Some(engine));
            let mut run = RoutineRun::new(r.clone());
            run.poll(&mut host);
            run.cancel(&mut host);
            out.extend(run.log.iter().map(|l| l.text.clone()));
            if let routine::RunStatus::Aborted(why) = &run.status {
                out.insert(why.clone());
            }
        }
    }
    out
}

/// The rendered core values, as (where, text).
fn value_strings() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let reg = crate::test_library::library();
    // The identity card's Strategy and Vehicle values, exactly as shown, for every strategy.
    for s in reg.strategies() {
        out.push((format!("identity card {}", s.key()), crate::gates::strategy_text(s)));
        out.push((format!("identity card {}", s.key()), crate::gates::vehicle_text(s, "")));
    }
    for l in &reg.ledgers {
        let Some(d) = &l.definition else { continue };
        out.push(("definition".into(), d.name.clone()));
        for t in &d.tables {
            for s in [&t.name, &t.unit, &t.used_when, &t.rows.name, &t.rows.unit, &t.cols.name, &t.cols.unit] {
                out.push((format!("table {}", t.name), s.clone()));
            }
            out.push(("group".into(), t.group.name().to_string()));
        }
        for f in &d.functions {
            for s in [&f.name, &f.x_name, &f.x_unit, &f.y_unit] {
                out.push((format!("curve {}", f.name), s.clone()));
            }
        }
    }
    for s in routine_strings() {
        out.push(("routine log".into(), s));
    }
    for (file, text) in routine::BUILTIN {
        for line in text.lines() {
            out.push((format!("routines/{file}"), line.to_string()));
        }
    }
    for size in [0usize, 0x10001, 0x1C000, 0x20000, 0x40000, 0x50000] {
        if let Err(e) = eec_emu::machine_with_rom(&vec![0xFF; size]) {
            out.push(("load error".into(), e));
        }
    }
    out
}

// ------------------------------------------------------------------------- used_when lines

/// The strategy's own identifiers in a table's `used_when` line, which the Instruments window
/// shows under the table's title: an address (`0x...`, or four hex digits with a letter, in either
/// case), a bracketed operand, a ledger id (`table.`, `axis.`, `function.`, `ram.`, `scalar.`,
/// `flag.`), a flag bit (`R24.0`), a function (`fn9C90`), or a RAM, scalar or flag name from
/// `names` (the strategy's own mnemonics). A name passes only as an abbreviation the glossary
/// defines, in capitals (ECT, ACT, BP): a mnemonic such as Atmr1 does not, even where the glossary
/// defines it for an axis, because the line's tooltip never shows that definition. Four digits
/// alone pass as a number (1600 RPM); an address of digits only is not caught.
fn raw_identifiers(text: &str, names: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for b in ["0x", "[", "]", "table.", "axis.", "function.", "ram.", "scalar.", "flag."] {
        if text.contains(b) {
            out.push(b.to_string());
        }
    }
    let hex = |c: char| c.is_ascii_digit() || ('A'..='F').contains(&c);
    for word in text.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).filter(|w| !w.is_empty()) {
        let word = word.trim_end_matches('.');
        let chars: Vec<char> = word.chars().collect();
        let address = chars.len() == 4 && chars.iter().all(|c| c.is_ascii_hexdigit()) && chars.iter().any(|c| c.is_ascii_digit()) && chars.iter().any(|c| c.is_ascii_alphabetic());
        let flag_bit = word.strip_prefix('R').and_then(|r| r.split_once('.')).is_some_and(|(reg, bit)| {
            (1..=2).contains(&reg.len()) && reg.chars().all(|c| c.is_ascii_hexdigit()) && bit.len() == 1 && ('0'..='7').contains(&bit.chars().next().unwrap_or('9'))
        });
        let function = word.strip_prefix("fn").is_some_and(|f| f.len() == 4 && f.chars().all(hex));
        for part in word.split(['.', '_']).filter(|p| !p.is_empty()) {
            let abbreviation = part.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && crate::glossary::term(part).is_some();
            if names.contains(part) && !abbreviation {
                out.push(part.to_string());
            }
        }
        if address || flag_bit || function {
            out.push(word.to_string());
        }
    }
    out
}

/// The RAM, scalar and flag names of `l`, as the strategy spells them.
fn strategy_names(l: &eec_emu::ledger::StrategyLedger) -> BTreeSet<String> {
    l.ram.iter().map(|r| r.name.clone()).chain(l.scalars.iter().map(|s| s.name.clone())).chain(l.flags.iter().map(|f| f.name.clone())).collect()
}

/// Every built-in table's `used_when` line is plain words: no addresses, ledger ids, flag bits or
/// strategy mnemonics.
#[test]
fn used_when_lines_have_no_strategy_identifiers() {
    let reg = crate::test_library::library();
    let mut bad = Vec::new();
    for l in &reg.ledgers {
        let names = strategy_names(l);
        let Some(d) = &l.definition else { continue };
        for t in &d.tables {
            let ids = raw_identifiers(&t.used_when, &names);
            if !ids.is_empty() {
                bad.push(format!("{}: {:?} in {:?}", t.name, ids, t.used_when));
            }
        }
    }
    assert!(bad.is_empty(), "used_when lines with the strategy's own identifiers:\n{}", bad.join("\n"));
}

/// Every library definition's table, curve and function names and their axis and input names
/// are plain words: no address, bracket, ledger id, flag bit or `fnXXXX`
/// (`raw_identifiers` with no mnemonics: a mnemonic such as Load or Atmr1 passes here, since a
/// definition name shows its own glossary tooltip), and no word that is a library ledger's
/// `strategy` key or a member's catch code of three or more characters, unless that word is
/// itself a glossary term.
#[test]
fn definition_names_have_no_strategy_identifiers() {
    let reg = crate::test_library::library();
    let mut codes = BTreeSet::new();
    for l in &reg.ledgers {
        codes.insert(l.strategy.clone());
        codes.extend(l.members.iter().filter_map(|m| m.catch.clone()));
    }
    codes.retain(|c| c.chars().count() >= 3);
    assert!(codes.contains("GUFB") && codes.contains("58665f2f") && codes.contains("ANY1"), "{codes:?}");
    let mut bad = Vec::new();
    let mut seen = 0;
    for l in &reg.ledgers {
        let Some(d) = &l.definition else { continue };
        let names = d.tables.iter().flat_map(|t| [&t.name, &t.rows.name, &t.cols.name]).chain(d.functions.iter().flat_map(|f| [&f.name, &f.x_name]));
        for n in names {
            seen += 1;
            let mut ids = raw_identifiers(n, &BTreeSet::new());
            for word in n.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).filter(|w| !w.is_empty()) {
                let word = word.trim_end_matches('.');
                if codes.contains(word) && crate::glossary::term(word).is_none() {
                    ids.push(word.to_string());
                }
            }
            if !ids.is_empty() {
                bad.push(format!("{}: {:?} in {:?}", l.strategy, ids, n));
            }
        }
    }
    assert!(seen > 100, "{seen} names");
    assert!(bad.is_empty(), "definition names with a strategy's identifiers:\n{}", bad.join("\n"));
}

/// The detector finds each kind of identifier and passes plain words, numbers and the glossary's
/// abbreviations.
#[test]
fn raw_identifiers_are_found() {
    let names: BTreeSet<String> = ["Lugtmr", "Egract", "Bp", "ECT", "Mfamul", "Atmr1"].map(String::from).into();
    let found = |t: &str| raw_identifiers(t, &names);
    // The old GUFB lines.
    assert_eq!(found("Part throttle. Weight 1 - Lugtmr/32"), ["Lugtmr"]);
    assert_eq!(found("Part throttle. × Egract/64"), ["Egract"]);
    assert_eq!(found("MAF failed, TP good. × Bp/239, plus bypass air"), ["Bp"]);
    // A mnemonic the glossary defines for another surface (the warm-up checklist's Atmr1) does
    // not pass: the line's tooltip does not show that definition.
    assert_eq!(found("Open loop. Subtracted from λ, decays over 45 s (Atmr1)"), ["Atmr1"]);
    // Four hex digits with a letter, in either case.
    assert_eq!(found("Blend c51e"), ["c51e"]);
    // Lines of the ledgers not built in.
    assert!(!found("R24.0 (WOT), Reb.1 clear and 0x02DC != 0xFFFF; Cell << 8 x 0xC51E(ACT)").is_empty());
    assert!(found("R24.0 (WOT)").contains(&"R24.0".to_string()));
    assert_eq!(found("Re9.2 and R26.2; else table.ol_lambda"), ["table.", "Re9.2", "R26.2"]);
    assert!(found("When R16 >= [0x023A] (0x9747); else 0xCBE6").contains(&"[".to_string()));
    assert_eq!(found("x fnDEF6(ACT) / 0x7780"), ["0x", "fnDEF6"]);
    assert_eq!(found("Blend 95C4"), ["95C4"]);
    // Plain words, numbers and defined abbreviations pass.
    assert!(found("Part throttle. Gives way to load-management spark above 1600 RPM").is_empty());
    assert!(found("Part throttle with EGR enabled. × BP weight, ECT and ACT multipliers").is_empty());
    assert!(found("Open loop. Subtracted from λ, fades over 45 s after start").is_empty());
    assert!(found("Fade the face of the cafe").is_empty());
}

// ------------------------------------------------------------------------------------ the test

struct Allow {
    file: String,
    needle: String,
    used: bool,
}

fn allow_list() -> Vec<Allow> {
    ALLOW
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (entry, reason) = l.rsplit_once(" | ").unwrap_or_else(|| panic!("allow entry without a reason: {l}"));
            assert!(!reason.trim().is_empty(), "allow entry without a reason: {l}");
            let (file, needle) = entry.split_once(':').unwrap_or_else(|| panic!("allow entry is not file:needle: {l}"));
            Allow { file: file.trim().to_string(), needle: needle.trim().to_string(), used: false }
        })
        .collect()
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            source_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "copy_lint.rs" && n != "tests.rs") {
            // A module's tests.rs is its test module (`mod tests;`): never displayed.
            out.push(p);
        }
    }
}

/// Every breach in the UI source and the rendered core values: (file, line or 0, text, rule).
fn breaches() -> Vec<(String, usize, String, &'static str)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    source_files(&root, &mut files);
    assert!(files.len() >= 15, "found only {} source files", files.len());
    let mut out = Vec::new();
    for f in files {
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let src = std::fs::read_to_string(&f).unwrap();
        for (s, line) in screen_strings(&src) {
            if let Some(rule) = rule_broken(&s) {
                out.push((rel.clone(), line, s, rule));
            }
        }
    }
    for (_, s) in value_strings() {
        if let Some(rule) = rule_broken(&s) {
            out.push(("value".into(), 0, s, rule));
        }
    }
    out
}

#[test]
fn copy_lint() {
    let mut allow = allow_list();
    let mut bad = Vec::new();
    for (file, line, text, rule) in breaches() {
        let mut allowed = false;
        for a in allow.iter_mut().filter(|a| a.file == file && text.contains(&a.needle)) {
            a.used = true;
            allowed = true;
        }
        if !allowed {
            bad.push(format!("{file}:{line}: {rule:?} in {text:?}"));
        }
    }
    let stale: Vec<String> = allow.iter().filter(|a| !a.used).map(|a| format!("{}:{}", a.file, a.needle)).collect();
    assert!(bad.is_empty(), "UI text breaks the copy rules (fix it, or allow it with a reason in copy_lint_allow.txt):\n{}", bad.join("\n"));
    assert!(stale.is_empty(), "copy_lint_allow.txt entries that allow nothing (delete them):\n{}", stale.join("\n"));
}

/// The value part sees enough of the routines to mean something: a run that aborted on its
/// first poll would give a handful of lines, not this many.
#[test]
fn routine_strings_cover_the_built_ins() {
    let s = routine_strings();
    assert!(s.len() >= 60, "only {} distinct routine log lines", s.len());
    assert!(s.iter().any(|l| l.starts_with("gear ")), "gear steps ran");
    // The key routines run past their key steps on the stub: the starter, the phase checks and
    // what follows them.
    // (`phase warm-up` until RUTH R7 made cold-start-key strategy-neutral: key-start's wait for
    // after-start is the phase step now.)
    for start in ["key off", "key start: cranking", "key start for ", "phases", "wait until phase after-start", "wait until phase closed-loop", "throttle 0 %"] {
        assert!(s.iter().any(|l| l.starts_with(start)), "no routine line starts with {start:?}");
    }
}

#[test]
fn lexer_and_rules() {
    let src = r####"
        // "yet" in a comment
        /* nested /* "module" */ still comment */
        fn a<'a>(x: &'a str) -> char { let _ = 'y'; let _ = '\''; let _ = "on screen"; '"' }
        const R: &str = r#"raw "quoted" research"#;
        fn b() { x.expect("not supported yet"); unreachable!("planned"); let _ = format!("{}", "shown"); }
        #[cfg(test)]
        mod tests { fn t() { let _ = "research in a test"; } }
        #[cfg(test)]
        #[allow(dead_code)]
        fn helper() { let _ = "module in a helper"; }
        fn c() { let _ = "after \"the\" tests\
                 joined"; }
    "####;
    let got: Vec<String> = screen_strings(src).into_iter().map(|(s, _)| s).collect();
    assert_eq!(got, ["on screen", "raw \"quoted\" research", "{}", "shown", "after \"the\" testsjoined"]);
    assert_eq!(rule_broken("Not known"), Some("not known"));
    assert_eq!(rule_broken("the Module flags"), Some("module"));
    assert_eq!(rule_broken("modules"), None);
    assert_eq!(rule_broken("a \u{2014} b"), Some("\u{2014}"));
    assert_eq!(rule_broken("3 check(s)"), Some("(s)"));
    assert_eq!(rule_broken("Open ROM..."), Some("..."));
    assert_eq!(rule_broken("Show A/F"), Some("A/F"));
    assert_eq!(rule_broken("yesterday"), None);
    assert_eq!(rule_broken("cmd-o"), None);
}
