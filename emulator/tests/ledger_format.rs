//! The ledger walker's refusals (`docs/plans/ledger-format.md` §2, §6, §12: L2 and L3), on
//! edits of the built-in GUFB ledger text. Needs no ROM.

use eec_emu::defs::Refusal;
use eec_emu::ledger::{Capability, StrategyLedger, BUILTIN, PHASE_ROLES};

const SOURCE: &str = "research/09-calibrations/GUFB/ledger.toml";

fn text() -> &'static str {
    BUILTIN[0].text
}

fn parse(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, SOURCE, BUILTIN[0].signature, false)
}

/// `text` with `from` replaced (exactly once) by `to`.
#[track_caller]
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique in the ledger");
    text.replacen(from, to, 1)
}

/// The 1-based line of the first line containing `needle`.
#[track_caller]
fn line_of(text: &str, needle: &str) -> usize {
    text.lines().position(|l| l.contains(needle)).unwrap_or_else(|| panic!("{needle:?} not in the text")) + 1
}

/// `text` without the line `key = …` of section `[section]`.
#[track_caller]
fn remove_key(text: &str, section: &str, key: &str) -> String {
    let header = format!("[{section}]");
    let mut out = Vec::new();
    let (mut inside, mut done) = (false, false);
    for l in text.lines() {
        if l.starts_with('[') {
            inside = l.trim() == header;
        }
        let is_key = l.split('=').next().is_some_and(|k| k.trim() == key) && l.contains('=');
        if inside && !done && is_key && !l.starts_with('[') {
            done = true;
            continue;
        }
        out.push(l);
    }
    assert!(done, "no {key} in [{section}]");
    out.join("\n") + "\n"
}

/// A signal line without its `display = "…"`.
fn strip_display(l: &str) -> String {
    match l.find(", display = \"") {
        Some(i) => {
            let rest = &l[i + ", display = \"".len()..];
            let end = rest.find('"').unwrap() + 1;
            format!("{}{}", &l[..i], &rest[end..])
        }
        None => l.to_string(),
    }
}

#[track_caller]
fn refused(text: &str, field: &str, reason: &str) -> Refusal {
    let r = match parse(text) {
        Ok(_) => panic!("{field}: loaded"),
        Err(r) => r,
    };
    assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(reason)), "{field} / {reason}:\n{r}");
    r
}

#[test]
fn the_unedited_text_loads() {
    parse(text()).unwrap_or_else(|r| panic!("{r}"));
}

/// L2: one case per rule; each refusal names the field path and the line.
#[test]
fn refusals_name_the_line_and_field() {
    let t = text();
    let egr_label = "used_when = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\nlabel     = \"FACT\"\n";
    let egr_src = "src       = \"a9l-tables-and-idle.md:57\"\n";
    // (edited text, field, reason, the text on the line it must name)
    let cases: Vec<(String, &str, &str, &str)> = vec![
        // Unknown key, unknown section.
        (edit(t, "[table.spark_base]\n", "[table.spark_base]\ncolour = \"red\"\n"), "table.spark_base.colour", "unknown key", "colour = \"red\""),
        (format!("{t}\n[gizmo]\nx = 1\n"), "gizmo", "unknown section", "[gizmo]"),
        // Labels and sources.
        (edit(t, egr_label, "used_when = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\n"), "table.spark_egr.label", "missing", "[table.spark_egr]"),
        (edit(t, egr_label, "used_when = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\nlabel     = \"PROBABLE\"\n"), "table.spark_egr.label", "FACT, INFERENCE or UNKNOWN", "\"PROBABLE\""),
        (edit(t, egr_src, ""), "table.spark_egr.src", "FACT needs a src", "[table.spark_egr]"),
        (edit(t, "occ_base_counts       = { v = 256, label = \"INFERENCE\"", "occ_base_counts       = { v = 256, label = \"UNKNOWN\""), "bench.occ_base_counts", "an UNKNOWN field has no v", "occ_base_counts"),
        (edit(t, "field_labels = { scale = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66", "field_labels = { colour = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66"), "table.accel_enrichment.field_labels.colour", "not a key of the entry", "colour = \"INFERENCE\""),
        (edit(t, "field_labels = { scale = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66", "field_labels = { scale = \"UNKNOWN\" }\nsrc          = \"a9l-tables-and-idle.md:66"), "table.accel_enrichment.field_labels.scale", "FACT or INFERENCE", "scale = \"UNKNOWN\""),
        // Syntax and value forms.
        (edit(t, "full   = 32", "full   = 0x20"), "file", "only decimal numbers", "full   = 0x20"),
        (edit(t, "addr       = \"0x9B30\"", "addr       = \"0x9b30\""), "function.injector_offset.addr", "not written 0xHHHH", "\"0x9b30\""),
        (edit(t, "addr      = \"0x9664\"", "addr      = \"8:0x9664\""), "table.spark_egr.addr", "banked addresses need EEC-V T1", "8:0x9664"),
        (edit(t, "pip      = { pin = \"hsi:0\"", "pip      = { pin = \"hsi:9\""), "signal.pip.pin", "hsi takes 0-7", "hsi:9"),
        // References.
        (edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"ram.rpmx5\""), "readings.rpm", "names no entry", "ram.rpmx5"),
        (edit(t, "cols      = \"ect_spark\"", "cols      = \"ect_sparks\""), "table.spark_ect.cols", "no axis 'ect_sparks'", "\"ect_sparks\""),
        (edit(t, "addr      = \"0x9664\"", "addr      = \"0x9574\""), "table.spark_egr.addr", "table.spark_base is also at 0x9574", "addr      = \"0x9574\"\nname      = \"EGR"),
        (edit(t, "inj8     = ", "inj9     = "), "signals", "no gaps", "[signals]"),
        // Schema, folder, key scheme, reserved names.
        (edit(t, "schema = \"ledger/1\"", "schema = \"ledger/2\""), "schema", "schema is \"ledger/1\"", "ledger/2"),
        (edit(t, "key        = \"v3-", "key        = \"v2-"), "identity.key", "key is scheme 2; this build computes scheme 3; regenerate", "key        = \"v2-"),
        (format!("{t}\n[machine]\nstates_per_second = 5000000\n"), "machine", "is reserved (EEC-V V4)", "[machine]"),
        (edit(t, "\"engine\", \"phase\"]", "\"engine\", \"phase\", \"faults\"]"), "capability.faults", "is reserved (faults)", "capabilities = "),
    ];
    for (text, field, reason, on_line) in cases {
        let r = refused(&text, field, reason);
        let p = r.problems.iter().find(|p| p.field == field && p.reason.contains(reason)).unwrap();
        // A needle spanning lines names its first line.
        let first = on_line.split('\n').collect::<Vec<_>>();
        let want = if first.len() > 1 {
            text.find(on_line).map(|i| text[..i].matches('\n').count() + 1).unwrap()
        } else {
            line_of(&text, on_line)
        };
        assert!(p.reason.starts_with(&format!("line {want}: ")), "{field}: {} (want line {want})", p.reason);
    }
    // The folder must be named after the strategy.
    let r = StrategyLedger::parse(text(), "research/09-calibrations/GUFX/ledger.toml", BUILTIN[0].signature, false).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "identity.strategy" && p.reason.contains("the folder is \"GUFX\" but the strategy is \"GUFB\"")), "{r}");
    // The signature must be the ledger's.
    let r = StrategyLedger::parse(&edit(text(), "strategy   = \"GUFB\"", "strategy   = \"GUFX\""), "x.toml", BUILTIN[0].signature, false).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "identity.signature"), "{r}");
}

/// L3: every capability refuses, by name, each required entry that is missing.
#[test]
fn declared_capability_needs_its_fields() {
    let t = text();
    let mut cases: Vec<(String, Capability, String)> = vec![
        (remove_key(t, "identity", "name"), Capability::Definition, "identity.name".into()),
        (remove_key(t, "profile", "kam"), Capability::KeyCycle, "profile.kam".into()),
        (remove_key(t, "self_test", "sto"), Capability::SelfTest, "self_test.sto".into()),
        (remove_key(t, "self_test", "sti"), Capability::SelfTest, "self_test.sti".into()),
        (t.lines().map(strip_display).collect::<Vec<_>>().join("\n"), Capability::Labels, "at least one signal with a display name".into()),
    ];
    // cal: no function keeps a role.
    let mut no_roles = t.to_string();
    for f in ["injector_offset", "isc_flow", "maf", "thermistor", "bp_transfer"] {
        no_roles = remove_key(&remove_key(&no_roles, &format!("function.{f}"), "role"), &format!("function.{f}"), "axes");
    }
    cases.push((no_roles, Capability::Cal, "at least one function with role, axes and reference".into()));
    for role in ["rpm", "cranking", "underspeed", "synced", "fuel_in_sync", "ect_f", "act_f", "vbat", "bp_inhg", "maf", "spark_adv", "pw_ms", "lambse1", "closed_loop", "load", "lugtmr"] {
        cases.push((remove_key(t, "readings", role), Capability::Dashboard, format!("readings.{role}")));
    }
    // A reading of the wrong kind or unit.
    cases.push((edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"ram.putmr\""), Capability::Dashboard, "readings.rpm to name a number with unit \"rpm\"".into()));
    cases.push((edit(t, "cranking     = \"ram.cranking\"", "cranking     = \"ram.rpmx4\""), Capability::Dashboard, "readings.cranking to name a bit or flag entry".into()));
    for key in ["bp", "bp_half_period_states", "koeo_ad_counts", "occ", "occ_outputs", "occ_base_counts", "occ_step_counts", "fpm", "fpm_follows"] {
        cases.push((remove_key(t, "bench", key), Capability::Bench, format!("bench.{key}")));
    }
    for key in ["injector_banks", "driven_hsi", "driven_ad", "pips_per_rev"] {
        cases.push((remove_key(t, "plant", key), Capability::Engine, format!("plant.{key}")));
    }
    for key in ["tar_counts", "vcal_counts", "vpwr_volts_per_count", "sccs_counts", "nds_neutral_counts", "nds_in_gear_counts", "maf_vcal_ratio", "ego_inverted"] {
        cases.push((remove_key(t, "plant.inputs", key), Capability::Engine, format!("plant.inputs.{key}")));
    }
    for key in ["output", "selector", "pips_per_cycle"] {
        cases.push((remove_key(t, "plant.ignition", key), Capability::Engine, format!("plant.ignition.{key}")));
    }
    for s in ["pip", "idm", "spout", "vss", "isc", "evr", "am1", "am2", "inj1", "tar", "vcal", "vpwr", "sccs", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"] {
        cases.push((remove_key(t, "signals", s), Capability::Engine, format!("signal.{s}")));
    }
    for (f, role) in [("maf", "maf.curve"), ("thermistor", "thermistor.curve"), ("injector_offset", "injectors.dead_time")] {
        let no_role = remove_key(&remove_key(t, &format!("function.{f}"), "role"), &format!("function.{f}"), "axes");
        cases.push((no_role, Capability::Engine, format!("a function with role {role}")));
    }
    for (role, kind) in PHASE_ROLES {
        cases.push((remove_key(t, "phase", role), Capability::Phase, format!("phase.{role} naming a {kind} entry")));
    }
    // A phase role naming the wrong kind of entry.
    cases.push((edit(t, "tkyon2        = \"scalar.tkyon2\"", "tkyon2        = \"ram.putmr\""), Capability::Phase, "phase.tkyon2 naming a scalar entry".into()));
    for (text, c, what) in &cases {
        refused(text, &format!("capability.{}", c.name()), what);
    }
    // engine needs bench and dashboard.
    let no_bench = edit(t, "\"dashboard\", \"bench\", \"engine\"", "\"dashboard\", \"engine\"");
    refused(&no_bench, "capability.engine", "the bench capability");
    let no_dash = edit(t, "\"self_test\", \"dashboard\", \"bench\"", "\"self_test\", \"bench\"");
    refused(&no_dash, "capability.engine", "the dashboard capability");
    // An undeclared capability is absent even with its sections present, and missing entries are
    // then not refused.
    let partial = remove_key(&edit(t, "\"engine\", \"phase\"]", "\"engine\"]"), "phase", "fn018");
    let l = parse(&partial).unwrap_or_else(|r| panic!("{r}"));
    assert!(!l.profile.has(Capability::Phase) && l.profile.phase.is_none());
    assert!(l.profile.engine.is_some());
}

/// Each profile `Option` is `Some` exactly when its capability is declared.
#[test]
fn profile_options_follow_the_capability_list() {
    let t = text();
    let full = parse(t).unwrap();
    let p = &full.profile;
    assert!(p.key_cycle.is_some() && p.self_test.is_some() && p.dashboard.is_some() && p.bench.is_some() && p.engine.is_some() && p.phase.is_some() && p.labels.is_some());
    assert!(full.definition.is_some());
    let none = parse(&edit(t, "capabilities = [\"definition\", \"cal\", \"labels\", \"key_cycle\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"]", "capabilities = []")).unwrap();
    let p = &none.profile;
    assert!(p.capabilities.is_empty());
    assert!(p.key_cycle.is_none() && p.self_test.is_none() && p.dashboard.is_none() && p.bench.is_none() && p.engine.is_none() && p.phase.is_none() && p.labels.is_none());
    assert!(none.definition.is_none());
    for c in Capability::ALL {
        assert!(!p.has(c));
    }
}

/// A directory ledger with a built-in one's key replaces it; a bad file refuses the whole load.
#[test]
fn load_dir_replaces_and_refuses() {
    use eec_emu::ledger::Registry;
    let root = std::env::temp_dir().join(format!("eec-ledgers-{}", std::process::id()));
    let dir = root.join("GUFB");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("code.sig"), BUILTIN[0].signature).unwrap();
    std::fs::write(dir.join("ledger.toml"), edit(text(), "short_name = \"A9L\"", "short_name = \"A9X\"")).unwrap();
    let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    assert_eq!(reg.ledgers.len(), BUILTIN.len());
    let l = reg.by_key(eec_emu::tables::GUFB).unwrap();
    assert_eq!(l.short_name, "A9X");
    assert!(!l.builtin);
    assert_eq!(l.source, dir.join("ledger.toml").display().to_string());
    assert_eq!(reg.list_with(Capability::Engine), "GUFB (A9X)");
    // A bad file refuses the call, naming the file.
    std::fs::write(dir.join("ledger.toml"), edit(text(), "full   = 32", "full   = \"32\"")).unwrap();
    let e = Registry::load_dir(&root).unwrap_err();
    assert!(e.iter().any(|r| r.what.contains("GUFB/ledger.toml") && r.names("relation.lom_blend.full")), "{e:?}");
    std::fs::remove_dir_all(&root).unwrap();
}

// --------------------------------------------------------------------- production source scans

/// Production sources: `src/**/*.rs` (bins included), `bench/src` and `ui/src`, each up to its
/// in-source test module, as (path relative to the crate, 1-based line, line).
fn production_lines() -> Vec<(String, usize, String)> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for d in ["src", "bench/src", "ui/src"] {
        walk(&root.join(d), &mut files);
    }
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let rel = f.strip_prefix(&root).unwrap().display().to_string();
        let text = std::fs::read_to_string(&f).unwrap();
        for (i, l) in text.lines().enumerate() {
            if l.trim_start().starts_with("mod tests") || l.trim_start().starts_with("pub(crate) mod tests") {
                break;
            }
            out.push((rel.clone(), i + 1, l.to_string()));
        }
    }
    out
}

/// The code part of a line: nothing after `//` outside a string literal.
fn code_of(l: &str) -> &str {
    let mut in_str = false;
    let b = l.as_bytes();
    for i in 0..b.len() {
        match b[i] {
            b'"' if i == 0 || b[i - 1] != b'\\' => in_str = !in_str,
            b'/' if !in_str && b.get(i + 1) == Some(&b'/') => return &l[..i],
            _ => {}
        }
    }
    l
}

/// The functions that keep the old A9L paths over the built-in GUFB ledger (§7.3 rule 2), by
/// file: the only production code allowed to name the built-in ledger.
const WRAPPERS: [(&str, &[&str]); 4] = [
    ("src/engine.rs", &["a9l", "default", "thermistor_counts", "maf_counts", "injector_dead_time", "read"]),
    ("src/harness.rs", &["new", "default", "a9l_koeo_inputs"]),
    ("src/tables.rs", &["a9l", "gufb_signature"]),
    ("src/ledger.rs", &["builtin_gufb", "gufb"]),
];

/// N1: no production code reads a generated A9L item or calls a built-in wrapper (outside the
/// re-export lines, `src/builtin.rs` and the wrappers themselves), and no UI string literal
/// names A9L except the developer default ROM path.
#[test]
fn no_hard_coded_a9l_in_production() {
    const FORBIDDEN: [&str; 25] = [
        "EngineConfig::default(",
        "A9lBench::default(",
        "A9L_KAM",
        "a9l_pins::",
        "a9l_cal::",
        "MAF_CURVE",
        "THERMISTOR",
        "INJ_OFFSET",
        "A9L_KOEO_AD",
        "A9L_BP_HALF_PERIOD",
        "engine::pins::",
        "pins::",
        "A9L_LEDGER",
        "tables::GUFB",
        "gufb::GUFB",
        "IoMap::a9l(",
        "EngineSim::a9l(",
        "A9lBench::new(",
        "A9lReadings::read(",
        "tables::a9l(",
        "a9l_koeo_inputs(",
        "builtin_gufb(",
        "LedgerRef::gufb(",
        "BUILTIN[0]",
        "PORT_0930",
    ];
    let mut bad = Vec::new();
    let mut current_fn: Option<String> = None;
    let mut last_file = String::new();
    for (file, n, line) in production_lines() {
        if file != last_file {
            current_fn = None;
            last_file = file.clone();
        }
        if file == "src/builtin.rs" {
            continue;
        }
        let code = code_of(&line);
        if let Some(i) = code.find("fn ") {
            let name: String = code[i + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !name.is_empty() {
                current_fn = Some(name);
            }
        }
        let t = code.trim_start();
        // Re-exports of the generated items (`pub use crate::builtin::gufb::…`, and the
        // associated constants `= crate::builtin::gufb::…`), and the UI tests' own imports.
        if t.contains("crate::builtin::gufb::") || t.starts_with("#[cfg(test)]") || t.starts_with("use eec_emu::{engine, harness::a9l_pins}") {
            continue;
        }
        let in_wrapper = WRAPPERS.iter().any(|(f, fns)| *f == file && current_fn.as_deref().is_some_and(|c| fns.contains(&c)));
        for tok in FORBIDDEN {
            let Some(at) = code.find(tok) else { continue };
            // A definition (`fn a9l_koeo_inputs(`) or a longer name is not a use.
            let before = &code[..at];
            if before.ends_with("fn ") || before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            if !in_wrapper {
                bad.push(format!("{file}:{n}: {tok}: {}", line.trim()));
            }
        }
        if file.starts_with("ui/src") && !(file == "ui/src/app.rs" && code.contains("openeec-A9L/A9L.bin")) {
            let mut rest = code;
            while let Some(a) = rest.find('"') {
                let after = &rest[a + 1..];
                let Some(b) = after.find('"') else { break };
                if after[..b].contains("A9L") {
                    bad.push(format!("{file}:{n}: string names A9L: {}", line.trim()));
                }
                rest = &after[b + 1..];
            }
        }
    }
    assert!(bad.is_empty(), "hard-coded A9L in production:\n{}", bad.join("\n"));
}

/// The capability list matches what each consumer reads: every gate site in production code
/// carries `Gate: CONSUMERS[<capability>] "<site>"`, and the set of those comments is exactly
/// `ledger::CONSUMERS` (every row's sites, and no site the table lacks). The gates' behaviour is
/// `each_capability_gates_exactly_its_consumers` (tests/ledger_gufb.rs) and the UI gate tests.
#[test]
fn consumers_match_the_gate_sites() {
    use eec_emu::ledger::CONSUMERS;
    use std::collections::BTreeSet;
    let mut found: BTreeSet<(String, String)> = BTreeSet::new();
    for (file, n, line) in production_lines() {
        let mut rest = line.as_str();
        while let Some(i) = rest.find("CONSUMERS[") {
            let after = &rest[i + "CONSUMERS[".len()..];
            let Some(close) = after.find(']') else { break };
            let cap = &after[..close];
            let tail = &after[close + 1..];
            let (Some(q0), true) = (tail.find('"'), true) else { panic!("{file}:{n}: a gate comment without a site") };
            let site_tail = &tail[q0 + 1..];
            let q1 = site_tail.find('"').unwrap_or_else(|| panic!("{file}:{n}: unterminated site"));
            assert!(Capability::parse(cap).is_some(), "{file}:{n}: unknown capability {cap}");
            found.insert((cap.to_string(), site_tail[..q1].to_string()));
            rest = &site_tail[q1 + 1..];
        }
    }
    let want: BTreeSet<(String, String)> = CONSUMERS.iter().flat_map(|(c, sites)| sites.iter().map(move |s| (c.name().to_string(), s.to_string()))).collect();
    let missing: Vec<_> = want.difference(&found).collect();
    let extra: Vec<_> = found.difference(&want).collect();
    assert!(missing.is_empty() && extra.is_empty(), "CONSUMERS rows with no gate site: {missing:?}\ngate sites not in CONSUMERS: {extra:?}");
    // Every capability has its row, in Capability::ALL order.
    assert_eq!(CONSUMERS.iter().map(|(c, _)| *c).collect::<Vec<_>>(), Capability::ALL.to_vec());
}
