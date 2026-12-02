//! The ledger walker's refusals (`docs/plans/ledger-format.md` §2, §6, §12: L2 and L3), on
//! edits of the GUFB ledger text (read from the repository at run time). Needs no ROM.

mod common;

use eec_emu::defs::Refusal;
use eec_emu::ledger::{Capability, StrategyLedger, PHASE_ROLES};

const SOURCE: &str = "research/09-calibrations/GUFB/ledger.toml";

fn text() -> &'static str {
    common::gufb_text()
}

fn parse(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, SOURCE, common::gufb_sig())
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

/// `text` without the section `[section]` (its header and keys, up to the next header).
#[track_caller]
fn remove_section(text: &str, section: &str) -> String {
    let header = format!("[{section}]");
    let mut out = Vec::new();
    let (mut inside, mut done) = (false, false);
    for l in text.lines() {
        if l.starts_with('[') {
            inside = l.trim() == header;
            done |= inside;
        }
        if !inside {
            out.push(l);
        }
    }
    assert!(done, "no [{section}]");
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
    let egr_label = "note      = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\nlabel     = \"FACT\"\n";
    let egr_src = "src       = \"a9l-tables-and-idle.md:57\"\n";
    // (edited text, field, reason, the text on the line it must name)
    let cases: Vec<(String, &str, &str, &str)> = vec![
        // Unknown key, unknown section.
        (edit(t, "[table.spark_base]\n", "[table.spark_base]\ncolour = \"red\"\n"), "table.spark_base.colour", "unknown key", "colour = \"red\""),
        (format!("{t}\n[gizmo]\nx = 1\n"), "gizmo", "unknown section", "[gizmo]"),
        // Labels and sources.
        (edit(t, egr_label, "note      = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\n"), "table.spark_egr.label", "missing", "[table.spark_egr]"),
        (edit(t, egr_label, "note      = \"Part throttle, times the EGR activity Egract (0x16E) / 64.\"\nlabel     = \"PROBABLE\"\n"), "table.spark_egr.label", "FACT, INFERENCE or UNKNOWN", "\"PROBABLE\""),
        (edit(t, egr_src, ""), "table.spark_egr.src", "FACT needs a src", "[table.spark_egr]"),
        (edit(t, "occ_base_counts       = { v = 256, label = \"INFERENCE\"", "occ_base_counts       = { v = 256, label = \"UNKNOWN\""), "bench.occ_base_counts", "an UNKNOWN field has no v", "occ_base_counts"),
        (edit(t, "field_labels = { scale = \"INFERENCE\", unit = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66", "field_labels = { colour = \"INFERENCE\", unit = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66"), "table.accel_enrichment.field_labels.colour", "not a key of the entry", "colour = \"INFERENCE\""),
        (edit(t, "field_labels = { scale = \"INFERENCE\", unit = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66", "field_labels = { scale = \"UNKNOWN\", unit = \"INFERENCE\" }\nsrc          = \"a9l-tables-and-idle.md:66"), "table.accel_enrichment.field_labels.scale", "FACT or INFERENCE", "scale = \"UNKNOWN\""),
        // Syntax and value forms.
        (edit(t, "full   = 32", "full   = 0x20"), "file", "only decimal numbers", "full   = 0x20"),
        (edit(t, "addr       = \"0x9B30\"", "addr       = \"0x9b30\""), "function.injector_offset.addr", "not written 0xHHHH", "\"0x9b30\""),
        // A banked table loads (EEC-V T1); a RAM entry is in common RAM and takes no bank.
        (edit(t, "[ram.rpmx4]\nname   = \"Rpmx4\"\naddr   = \"0x00AE\"", "[ram.rpmx4]\nname   = \"Rpmx4\"\naddr   = \"1:0x00AE\""), "ram.rpmx4.addr", "a RAM address is in common RAM", "1:0x00AE"),
        (edit(t, "pip      = { pin = \"hsi:0\"", "pip      = { pin = \"hsi:9\""), "signal.pip.pin", "hsi takes 0-7", "hsi:9"),
        // References.
        (edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"ram.rpmx5\""), "readings.rpm", "names no entry", "ram.rpmx5"),
        (edit(t, "cols      = \"ect_spark\"", "cols      = \"ect_sparks\""), "table.spark_ect.cols", "no axis 'ect_sparks'", "\"ect_sparks\""),
        (edit(t, "addr      = \"0x9664\"", "addr      = \"0x9574\""), "table.spark_egr.addr", "table.spark_base is also at 0x9574", "addr      = \"0x9574\"\nname      = \"EGR"),
        (edit(t, "inj8     = ", "inj9     = "), "signals", "no gaps", "[signals]"),
        // Schema, folder, key scheme, reserved names.
        (edit(t, "schema = \"ledger/1\"", "schema = \"ledger/2\""), "schema", "schema is \"ledger/1\"", "ledger/2"),
        (edit(t, "key        = \"v3-", "key        = \"v2-"), "identity.key", "key is scheme 2; this build computes schemes 3 (8061) and 4 (8065); regenerate", "key        = \"v2-"),
        (format!("{t}\n[machine]\nbank_map = {{ v = [8, 9], label = \"FACT\", src = \"x\" }}\n"), "machine.bank_map", "belongs to its file", "bank_map"),
        (edit(t, "\"engine\", \"phase\"]", "\"engine\", \"phase\", \"checksum\"]"), "capability.checksum", "is reserved (workbench phase 5)", "capabilities = "),
        // Signal wiring (faults plan §2.3): analogue inputs only, a level needs the class, counts
        // within the pin's range, a known class.
        (edit(t, "evp      = { pin = \"ad:12\", display = \"EVP\",", "evp      = { pin = \"ad:12\", display = \"EVP\", open = { v = 5, label = \"UNKNOWN\", src = \"x\" },"), "signal.evp.class", "need the signal's class", "evp      = { pin"),
        (edit(t, "evp      = { pin = \"ad:12\", display = \"EVP\",", "evp      = { pin = \"ad:12\", display = \"EVP\", class = { v = \"ratiometric\", label = \"FACT\", src = \"x\" }, short_vref = { v = 1024, label = \"FACT\", src = \"x\" },"), "signal.evp.short_vref.v", "0-1023", "evp      = { pin"),
        (edit(t, "evp      = { pin = \"ad:12\", display = \"EVP\",", "evp      = { pin = \"ad:12\", display = \"EVP\", class = { v = \"piezo\", label = \"FACT\", src = \"x\" },"), "signal.evp.class", "thermistor, ratiometric, absolute or switch", "evp      = { pin"),
        (edit(t, "inj8     = { pin = \"hso:8\",", "inj8     = { pin = \"hso:8\", class = { v = \"absolute\", label = \"FACT\", src = \"x\" },"), "signal.inj8.class", "for analogue inputs", "inj8     = { pin"),
        // RAM bit names: inside the value's width, known keys, every field given.
        (edit(t, "{ bit = 7, name = \"ECT\"", "{ bit = 8, name = \"ECT\""), "ram.fmem.bits", "outside the value's 8 bits", "bits         = ["),
        (edit(t, "{ bit = 7, name = \"ECT\"", "{ bit = 7, colour = \"red\", name = \"ECT\""), "ram.fmem.bits", "unknown key \"colour\"", "bits         = ["),
        (edit(t, "{ bit = 5, name = \"ACT\"", "{ bit = 7, name = \"ACT\""), "ram.fmem.bits", "bit 7 is named twice", "bits         = ["),
        (edit(t, "{ bit = 5, name = \"ACT\", about = \"Afmflag: an ACT failure is latched (monitor bits 0-1).\", label = \"FACT\"", "{ bit = 5, name = \"ACT\", about = \"Afmflag: an ACT failure is latched (monitor bits 0-1).\", label = \"SURE\""), "ram.fmem.bits", "FACT, INFERENCE or UNKNOWN", "bits         = ["),
        // Form B fields: a label, a v for FACT and INFERENCE, a src for FACT and INFERENCE.
        (edit(t, "occ_step_counts       = { v = 48, label = \"INFERENCE\", src", "occ_step_counts       = { v = 48, src"), "bench.occ_step_counts.label", "missing", "occ_step_counts       = { v = 48, src"),
        (edit(t, "bp_half_period_states = { v = 15700, label = \"FACT\"", "bp_half_period_states = { label = \"FACT\""), "bench.bp_half_period_states", "a FACT or INFERENCE field needs a v", "bp_half_period_states = { label"),
        (edit(t, "label = \"INFERENCE\", src = \"harness.rs:74 at ecfc395 (0x100)\" }", "label = \"INFERENCE\" }"), "bench.occ_base_counts.src", "a FACT or INFERENCE field needs a src", "occ_base_counts       = { v = 256, label = \"INFERENCE\" }"),
        // Signals: a label, and a src for FACT and INFERENCE.
        (edit(t, "tar      = { pin = \"ad:0\", display = \"TAR\", label = \"FACT\", src", "tar      = { pin = \"ad:0\", display = \"TAR\", src"), "signal.tar.label", "missing", "tar      = { pin"),
        (edit(t, "inj8     = { pin = \"hso:8\", label = \"FACT\", src = \"engine-sim-a9l.md section 5.2\" }", "inj8     = { pin = \"hso:8\", label = \"FACT\" }"), "signal.inj8.src", "FACT needs a src", "inj8     = { pin"),
        // A source key that [sources] does not define.
        (edit(t, egr_src, "src       = \"S-NOPE\"\n"), "table.spark_egr.src", "src names S-NOPE, which is not in [sources]", "src       = \"S-NOPE\""),
        // self_test.mil names a signal on an output pin (STI is an input).
        (edit(t, "mil          = \"signal.sto\"", "mil          = \"signal.sti\""), "self_test.mil", "mil names a signal on an output pin", "mil          = \"signal.sti\""),
        // A reserved section.
        (format!("{t}\n[engine]\nnumcyl = 8\n"), "engine", "is reserved (engine-physics EP1)", "[engine]"),
        // Conversions other than raw × scale are reserved.
        (edit(t, "[table.spark_base]\n", "[table.spark_base]\noffset = 0.5\n"), "table.spark_base.offset", "is reserved (workbench phase 4b)", "offset = 0.5"),
        (edit(t, "[scalar.ol_time]\n", "[scalar.ol_time]\nequation = \"12500000/X\"\n"), "scalar.ol_time.equation", "is reserved (workbench phase 4b)", "equation = "),
        (edit(t, "[function.maf]\n", "[function.maf]\nequation = \"(X/256)+0.5\"\n"), "function.maf.equation", "is reserved (workbench phase 4b)", "equation = "),
        // A port outside the external I/O range.
        (edit(t, "port_out:0x092F.1", "port_out:0x0F2F.1"), "signal.am1_port.pin", "port pins are in the external I/O range 0x0900-0x09FF", "am1_port = "),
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
    let r = StrategyLedger::parse(text(), "research/09-calibrations/GUFX/ledger.toml", common::gufb_sig()).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "identity.strategy" && p.reason.contains("the folder is \"GUFX\" but the strategy is \"GUFB\"")), "{r}");
    // Beside a ROM the folder may be named anything (D10), and the origin says where it was read.
    let beside = StrategyLedger::parse_with(text(), "/roms/GUFX/ledger.toml", common::gufb_sig(), eec_emu::ledger::Where::Beside).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(beside.origin, eec_emu::ledger::Origin::Beside);
    // The signature must be the ledger's.
    let r = StrategyLedger::parse(&edit(text(), "strategy   = \"GUFB\"", "strategy   = \"GUFX\""), "x.toml", common::gufb_sig()).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "identity.signature"), "{r}");
    // A signature named for the strategy but of another key.
    let (_, other_key) = renamed("GUFB", "v3-2c550ab8f545f047", "A9L");
    let r = StrategyLedger::parse(text(), "x.toml", &other_key).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "identity.signature" && p.reason.contains("is the signature of GUFB (v3-2c550ab8f545f047)")), "{r}");
}

/// `xdf_title` is accepted on scalars and flags, as on tables and functions.
/// A RAM value's bit names load in bit order, each with its label (the FMEM badge's notes).
/// A two-state switch on an analogue pin (a neutral/drive switch) takes the class `switch`, with
/// its levels and codes as any analogue input (faults plan §2.3).
#[test]
fn a_switch_on_an_analogue_pin_takes_its_wiring() {
    let t = text();
    let from = "nds      = { pin = \"ad:10\", display = \"NDS\",";
    let to = "nds      = { pin = \"ad:10\", display = \"NDS\", class = { v = \"switch\", label = \"INFERENCE\", src = \"x\" }, open = { v = 1023, label = \"INFERENCE\", src = \"x\" }, short_ground = { v = 0, label = \"INFERENCE\", src = \"x\" }, expect = { open = \"67\", label = \"INFERENCE\", src = \"x\" },";
    let l = parse(&edit(t, from, to)).unwrap_or_else(|r| panic!("{r:?}"));
    let w = l.signal("nds").and_then(|s| s.wiring.as_ref()).expect("nds has its wiring");
    assert_eq!(w.class, eec_emu::ledger::InputClass::Switch);
    assert_eq!(w.class.name(), "switch");
    assert_eq!(w.open.as_ref().map(|l| l.counts), Some(1023));
    assert_eq!(w.short_ground.as_ref().map(|l| l.counts), Some(0));
    assert!(w.short_vref.is_none());
    assert_eq!(w.expect.as_ref().and_then(|e| e.open.as_deref()), Some("67"));
}

#[test]
fn ram_bit_names_load_in_bit_order() {
    let l = parse(text()).unwrap_or_else(|r| panic!("{r}"));
    let fmem = l.ram("fmem").expect("ram.fmem");
    let names: Vec<(u8, &str)> = fmem.bits.iter().map(|b| (b.bit, b.name.as_str())).collect();
    assert_eq!(names, [(1, "BP"), (3, "MAF"), (4, "TP"), (5, "ACT"), (6, "EVP / PFE"), (7, "ECT")]);
    assert_eq!(fmem.bit_name(1).map(|b| b.label), Some(eec_emu::defs::Label::Inference));
    assert!(fmem.bit_name(0).is_none() && fmem.bit_name(2).is_none(), "untraced bits are not named");
}

#[test]
fn xdf_title_on_scalars_and_flags() {
    let t = edit(text(), "[scalar.ol_time]\n", "[scalar.ol_time]\nxdf_title = \"Ol_time\"\n");
    let t = edit(&t, "[ram.rpmx4]\n", "[flag.mfasw]\nname      = \"Mfasw\"\naddr      = \"0x8FDD\"\nbit       = 0\nxdf_title = \"Managed fuel-air switch\"\nlabel     = \"INFERENCE\"\nsrc       = \"engine-sim-a9l.md:500\"\n\n[ram.rpmx4]\n");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(l.scalar("ol_time").unwrap().xdf_title.as_deref(), Some("Ol_time"));
    assert_eq!(l.flags.iter().find(|f| f.id == "mfasw").unwrap().xdf_title.as_deref(), Some("Managed fuel-air switch"));
}

/// The GUFB text and signature under another strategy name, key and short name.
fn renamed(strategy: &str, key: &str, short_name: &str) -> (String, Vec<u8>) {
    let mut sig = eec_emu::identity::CodeSignature::from_bytes(common::gufb_sig()).unwrap();
    sig.name = strategy.into();
    sig.key = key.parse().unwrap();
    let t = edit(text(), "strategy   = \"GUFB\"", &format!("strategy   = \"{strategy}\""));
    let t = edit(&t, "key        = \"v3-2c550ab8f545f046\"", &format!("key        = \"{key}\""));
    let t = edit(&t, "short_name = \"A9L\"", &format!("short_name = \"{short_name}\""));
    (t, sig.to_bytes())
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
    // cal: the reference member has no catch code.
    cases.push((remove_key(t, "members.openeec-a9l", "catch"), Capability::Cal, "a catch code on the reference member".into()));
    // definition: no table, and every function out of the definition.
    let mut no_defs = t.to_string();
    for id in parse(t).unwrap().tables.iter().map(|x| x.id.clone()) {
        no_defs = remove_section(&no_defs, &format!("table.{id}"));
    }
    for f in parse(t).unwrap().functions.iter().filter(|f| f.definition) {
        no_defs = edit(&no_defs, &format!("[function.{}]\n", f.id), &format!("[function.{}]\ndefinition = false\n", f.id));
    }
    cases.push((no_defs, Capability::Definition, "at least one [table.*] or [function.*] in the definition".into()));
    // fuel_in_sync (EDIS E4 S5, fuel_in_sync_is_optional) and lugtmr (RUTH R4) are optional, so
    // they are not in this list.
    for role in ["rpm", "cranking", "underspeed", "synced", "ect_f", "act_f", "vbat", "bp_inhg", "maf", "spark_adv", "pw_ms", "lambse1", "closed_loop", "load"] {
        cases.push((remove_key(t, "readings", role), Capability::Dashboard, format!("readings.{role}")));
    }
    // A reading of the wrong kind or unit.
    cases.push((edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"ram.putmr\""), Capability::Dashboard, "readings.rpm to name a number with unit \"rpm\"".into()));
    cases.push((edit(t, "cranking     = \"ram.cranking\"", "cranking     = \"ram.rpmx4\""), Capability::Dashboard, "readings.cranking to name a bit or flag entry".into()));
    // fpm and fpm_follows are optional together (VET1 has no pump-monitor check), so each
    // alone is the refusal here.
    cases.push((remove_key(t, "bench", "koeo_ad_counts"), Capability::Bench, "bench.koeo_ad_counts".into()));
    // RUTH R8: a converter channel takes a word (0-65535), an A/D channel 10 bits: 2000 on TP (an
    // A/D signal) passes the shape check and fails the pin's own range.
    cases.push((edit(t, "[\"tp\", 176]", "[\"tp\", 2000]"), Capability::Bench, "bench.koeo_ad_counts naming signals on ad or ext pins, each count within its input (0-1023 on an A/D channel)".into()));
    // BP and OCC are optional since the RUTH engine profile (EEC-V), each group together or not
    // at all, so one key alone is the refusal here; bench_bp_and_occ_are_optional covers none.
    for key in ["bp", "bp_half_period_states"] {
        cases.push((remove_key(t, "bench", key), Capability::Bench, "bench.bp and bench.bp_half_period_states together, or neither".into()));
    }
    for key in ["occ", "occ_outputs", "occ_base_counts", "occ_step_counts"] {
        cases.push((remove_key(t, "bench", key), Capability::Bench, "bench.occ, bench.occ_outputs, bench.occ_base_counts and bench.occ_step_counts together, or none".into()));
    }
    for key in ["fpm", "fpm_follows"] {
        cases.push((remove_key(t, "bench", key), Capability::Bench, "bench.fpm and bench.fpm_follows together, or neither".into()));
    }
    for key in ["injector_banks", "driven_hsi", "driven_ad", "pips_per_rev"] {
        cases.push((remove_key(t, "plant", key), Capability::Engine, format!("plant.{key}")));
    }
    // tar_counts and sccs_counts are required exactly with their signal (EDIS E4 S6): each case
    // below has one without the other.
    for key in ["vcal_counts", "vpwr_volts_per_count", "nds_neutral_counts", "nds_in_gear_counts", "maf_vcal_ratio", "ego_inverted"] {
        cases.push((remove_key(t, "plant.inputs", key), Capability::Engine, format!("plant.inputs.{key}")));
    }
    for s in ["tar", "sccs"] {
        cases.push((remove_key(t, "plant.inputs", &format!("{s}_counts")), Capability::Engine, format!("plant.inputs.{s}_counts with signal.{s}")));
        cases.push((without_signal(t, s), Capability::Engine, format!("signal.{s} with plant.inputs.{s}_counts")));
    }
    // The selector is optional (S2); without it GUFB's edis_from is left alone, which
    // edis_from_needs_a_selector covers.
    for key in ["output", "pips_per_cycle"] {
        cases.push((remove_key(t, "plant.ignition", key), Capability::Engine, format!("plant.ignition.{key}")));
    }
    // spout is the signal GUFB's `output` names (the_spark_signal_is_the_one_output_names).
    // ego2 and nds are optional (ego2_and_nds_are_optional), so they are not in this list; nor
    // are vss, bp, evr, vcal, vpwr and evp since the RUTH engine profile (EEC-V): an optional
    // signal GUFB still names elsewhere is refused there (below).
    for s in ["pip", "idm", "spout", "isc", "am1", "am2", "inj1", "maf", "tp", "ect", "act", "ego1"] {
        cases.push((remove_key(t, "signals", s), Capability::Engine, format!("signal.{s}")));
    }
    cases.push((remove_key(t, "signals", "vss"), Capability::Engine, "plant.driven_hsi naming signals on hsi pins".into()));
    cases.push((remove_key(t, "signals", "evp"), Capability::Engine, "plant.driven_ad naming signals on ad or ext pins".into()));
    for s in ["vcal", "vpwr"] {
        let input = if s == "vcal" { "vcal_counts" } else { "vpwr_volts_per_count" };
        cases.push((remove_key(t, "signals", s), Capability::Engine, format!("signal.{s} with plant.inputs.{input}")));
    }
    for (f, role) in [("maf", "maf.curve"), ("thermistor", "thermistor.curve")] {
        let no_role = remove_key(&remove_key(t, &format!("function.{f}"), "role"), &format!("function.{f}"), "axes");
        cases.push((no_role, Capability::Engine, format!("a function with role {role}")));
    }
    // The dead time is optional since the RUTH engine profile (an EEC-V module with no dead-time
    // function): without it the engine loads and the plant takes none.
    let no_dead = remove_key(&remove_key(t, "function.injector_offset", "role"), "function.injector_offset", "axes");
    let e = parse(&no_dead).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert!(e.dead_time.is_none() && e.injector_dead_time(12.0) == 0.0);
    for (role, kind) in PHASE_ROLES {
        cases.push((remove_key(t, "phase", role), Capability::Phase, format!("phase.{role} naming a {kind} entry")));
    }
    // A phase role naming the wrong kind of entry.
    cases.push((edit(t, "putmr         = \"ram.putmr\"", "putmr         = \"scalar.tkyon2\""), Capability::Phase, "phase.putmr naming a ram entry".into()));
    for (text, c, what) in &cases {
        refused(text, &format!("capability.{}", c.name()), what);
    }
    // engine needs bench; not dashboard since the RUTH engine profile (an engine whose readings
    // are not mapped yet).
    let no_bench = edit(t, "\"dashboard\", \"bench\", \"engine\"", "\"dashboard\", \"engine\"");
    refused(&no_bench, "capability.engine", "the bench capability");
    let no_dash = edit(t, "\"self_test\", \"dashboard\", \"bench\"", "\"self_test\", \"bench\"");
    let l = parse(&no_dash).unwrap_or_else(|r| panic!("{r}"));
    assert!(l.profile.engine.is_some() && l.profile.dashboard.is_none());
    // An undeclared capability is absent even with its sections present, and missing entries are
    // then not refused.
    let partial = remove_key(&edit(t, "\"engine\", \"phase\"]", "\"engine\"]"), "phase", "fn018");
    let l = parse(&partial).unwrap_or_else(|r| panic!("{r}"));
    assert!(!l.profile.has(Capability::Phase) && l.profile.phase.is_none());
    assert!(l.profile.engine.is_some());
}

/// A module with nothing running (a blank image) whose RAM the tests write by hand.
fn blank_cpu() -> eec_emu::Cpu {
    eec_emu::machine_with_rom(&[0xFF; 0x8000]).unwrap()
}

/// F11 (EDIS E4 S5): a `[readings]` flag mapped `"!ram.<id>"` reads the inverse of its entry.
/// `split_invert` is the one parser of the form; the profile keeps the role in `inverted`, and
/// `read_with` gives the inverse of the plain mapping on the same RAM, both ways.
#[test]
fn an_inverted_flag_reads_the_inverse() {
    use eec_emu::engine::DashboardReadings;
    use eec_emu::ledger::split_invert;
    assert_eq!(split_invert("!ram.olflg"), (true, "ram.olflg"));
    assert_eq!(split_invert("ram.clflg"), (false, "ram.clflg"));
    let plain = parse(text()).unwrap_or_else(|r| panic!("{r}"));
    let inv = parse(&edit(text(), "closed_loop  = \"ram.clflg\"", "closed_loop  = \"!ram.clflg\"")).unwrap_or_else(|r| panic!("{r}"));
    let (pd, id) = (plain.profile.dashboard.as_ref().unwrap(), inv.profile.dashboard.as_ref().unwrap());
    assert!(pd.inverted.is_empty());
    assert_eq!(id.inverted, ["closed_loop"]);
    assert_eq!(id.closed_loop, pd.closed_loop, "the same entry, read inverted");
    let mut cpu = blank_cpu();
    for v in [0u8, 1] {
        cpu.bus.write8(0x0210, v);
        let (p, i) = (DashboardReadings::read_with(pd, None, &cpu), DashboardReadings::read_with(id, None, &cpu));
        assert_eq!((p.closed_loop, i.closed_loop), (v != 0, v == 0), "Clflg {v}");
        assert_eq!(DashboardReadings { closed_loop: p.closed_loop, ..i }, p, "only the inverted role differs");
    }
}

/// F11: the `!` form is for flags in `[readings]` only. On a number role it is refused at its
/// line, and `[phase]` takes no `!` (a chain item uses `clear` and `unless` instead, §4.17).
#[test]
fn bang_is_refused_on_a_number_role() {
    let t = text();
    let r = refused(&edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"!ram.rpmx4\""), "readings.rpm", "! only on a flag");
    let line = line_of(&edit(t, "rpm          = \"ram.rpmx4\"", "rpm          = \"!ram.rpmx4\""), "\"!ram.rpmx4\"");
    assert!(r.problems.iter().any(|p| p.field == "readings.rpm" && p.reason.starts_with(&format!("line {line}:"))), "{r}");
    refused(&edit(t, "lugtmr       = \"ram.lugtmr\"", "lugtmr       = \"!ram.lugtmr\""), "readings.lugtmr", "! only on a flag");
    // Refused whether or not the capability is declared: the line itself is wrong.
    let undeclared = edit(t, "\"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"]", "\"self_test\", \"bench\"]");
    refused(&edit(&undeclared, "vbat         = \"ram.vbat\"", "vbat         = \"!ram.vbat\""), "readings.vbat", "! only on a flag");
    refused(&edit(t, "cranking      = \"ram.cranking\"", "cranking      = \"!ram.cranking\""), "phase.cranking", "no ! form in [phase]");
}

/// F3 (EDIS E4 S5): `readings.fuel_in_sync` may be left out. The dashboard loads with
/// `fuel_in_sync: None`, and the reading is false whatever R2E.7 holds. A line that is there must
/// still name a flag.
#[test]
fn fuel_in_sync_is_optional() {
    use eec_emu::engine::DashboardReadings;
    let l = parse(&remove_key(text(), "readings", "fuel_in_sync")).unwrap_or_else(|r| panic!("{r}"));
    let d = l.profile.dashboard.as_ref().expect("dashboard without fuel_in_sync");
    assert_eq!(d.fuel_in_sync, None);
    assert!(d.entry("fuel_in_sync").is_none() && d.entry("synced").is_some());
    let mut cpu = blank_cpu();
    cpu.bus.write8(0x002E, 0xC0);
    let r = DashboardReadings::read_with(d, None, &cpu);
    assert_eq!((r.synced, r.fuel_in_sync), (true, false));
    let full = parse(text()).unwrap();
    assert!(DashboardReadings::read_with(full.profile.dashboard.as_ref().unwrap(), None, &cpu).fuel_in_sync, "GUFB maps R2E.7");
    refused(
        &edit(text(), "fuel_in_sync = \"ram.fuel_in_sync\"", "fuel_in_sync = \"ram.rpmx4\""),
        "capability.dashboard",
        "readings.fuel_in_sync to name a bit or flag entry",
    );
}

/// T37: `[phase] chain` items are checked at load (§4.17): an unknown reason, an unknown `cmp`,
/// both guards, a target of the wrong kind, and a missing chain are refused, each naming the
/// item and the `chain` line.
#[test]
fn phase_chain_items_are_checked() {
    let t = text();
    let line = format!("line {}:", line_of(t, "chain = ["));
    let cases: Vec<(String, &str, &str)> = vec![
        (edit(t, "reason = \"low_load\"", "reason = \"low_loads\""), "phase.chain[0].reason", "unknown reason \"low_loads\""),
        (edit(t, "cmp = \"eq\", b = \"scalar.pipnum\"", "cmp = \"is\", b = \"scalar.pipnum\""), "phase.chain[3].cmp", "unknown cmp \"is\""),
        (edit(t, "when = \"ram.mfa_on\",", "when = \"ram.mfa_on\", unless = \"ram.hltmr_off\","), "phase.chain[8]", "when or unless, not both"),
        (edit(t, "need = \"ram.qclol\"", "need = \"scalar.pipnum\""), "phase.chain[0].need", "\"scalar.pipnum\" is not a ram entry"),
        (edit(t, "b = \"scalar.niold\"", "b = \"table.startup_enrichment\""), "phase.chain[7].b", "is not a ram or scalar entry"),
        (edit(t, "unless = \"ram.hltmr_off\"", "unless = \"scalar.ol_time\""), "phase.chain[9].unless", "is not a ram entry"),
        (edit(t, "need = \"ram.chkair\" }", "need = \"ram.chkair\", clear = \"ram.ldflg\" }"), "phase.chain[4]", "one test"),
    ];
    for (text, field, reason) in &cases {
        let r = refused(text, field, reason);
        assert!(r.problems.iter().any(|p| p.field == *field && p.reason.starts_with(&line)), "{field} names the chain line:\n{r}");
    }
    // A missing chain (the whole array cut) is what the phase capability needs.
    let start = t.find("# The closed-loop tests of Update_clolp").unwrap();
    let end = start + t[start..].find("\n]\n").unwrap() + 3;
    let no_chain = format!("{}{}", &t[..start], &t[end..]);
    assert!(!no_chain.contains("chain = ["));
    refused(&no_chain, "capability.phase", "phase.chain");
    // Without the capability, the chain is not needed.
    let undeclared = edit(&no_chain, "\"engine\", \"phase\"]", "\"engine\"]");
    let l = parse(&undeclared).unwrap_or_else(|r| panic!("{r}"));
    assert!(l.profile.phase.is_none());
}

/// EDIS E4 S10 (§4.17): `clflg`, `egosss` and `egocl1` are optional phase roles. Without
/// `clflg` closed loop is the open-loop flag clear; without `egosss` and `egocl1` the warm-up
/// latch needs no EGO switch count. The two EGO roles come together: either one alone is refused.
#[test]
fn optional_phase_roles_may_be_absent() {
    use eec_emu::ledger::PHASE_OPTIONAL_ROLES;
    use eec_emu::phase::{ClosedTest, PhaseProfile};
    assert_eq!(PHASE_OPTIONAL_ROLES.map(|r| r.0), ["clflg", "egosss", "egocl1", "tkyon2", "chkair", "ectcnt"]);
    assert!(PHASE_ROLES.iter().all(|r| !PHASE_OPTIONAL_ROLES.contains(r)), "an optional role is not also required");
    let t = text();
    let without = |roles: &[&str]| roles.iter().fold(t.to_string(), |acc, r| remove_key(&acc, "phase", r));
    // All three absent: loads, and the profile follows the open-loop flag with no EGO gate.
    let leaked: &'static StrategyLedger = Box::leak(Box::new(parse(&without(&["clflg", "egosss", "egocl1"])).unwrap_or_else(|r| panic!("{r}"))));
    let ph = leaked.profile.phase.as_ref().expect("a phase profile");
    // GUFB keeps tkyon2, chkair and ectcnt, optional since RUTH R4.
    assert_eq!(ph.roles.len(), PHASE_ROLES.len() + 3);
    let p = PhaseProfile::from_ledger(leaked).unwrap();
    assert_eq!(p.closed, ClosedTest::NotOpen(p.olflg));
    assert!(p.ego.is_none());
    // RUTH R4: without tkyon2, chkair and ectcnt it loads too, with no power-up delay, no air
    // flag and no ECT counter.
    let leaked: &'static StrategyLedger = Box::leak(Box::new(parse(&without(&["tkyon2", "chkair", "ectcnt"])).unwrap_or_else(|r| panic!("{r}"))));
    let p = PhaseProfile::from_ledger(leaked).unwrap();
    assert!(p.tkyon2.is_none() && p.chkair.is_none() && p.ectcnt.is_none());
    // clflg alone may go; the EGO pair stays.
    let leaked: &'static StrategyLedger = Box::leak(Box::new(parse(&without(&["clflg"])).unwrap_or_else(|r| panic!("{r}"))));
    let p = PhaseProfile::from_ledger(leaked).unwrap();
    assert!(matches!(p.closed, ClosedTest::NotOpen(_)) && p.ego.is_some());
    // GUFB with all three: Set(clflg) and an EGO gate.
    let leaked: &'static StrategyLedger = Box::leak(Box::new(parse(t).unwrap()));
    let p = PhaseProfile::from_ledger(leaked).unwrap();
    assert!(matches!(p.closed, ClosedTest::Set(_)) && p.ego.is_some());
    // One of the EGO pair without the other is refused.
    refused(&without(&["egocl1"]), "capability.phase", "phase.egosss and phase.egocl1 together");
    refused(&without(&["egosss"]), "capability.phase", "phase.egosss and phase.egocl1 together");
    // An optional role naming the wrong kind is still refused at its line.
    refused(&edit(t, "egocl1        = \"scalar.egocl1\"", "egocl1        = \"ram.egosss\""), "phase.egocl1", "is not a scalar entry");
    refused(&edit(t, "tkyon2        = \"scalar.tkyon2\"", "tkyon2        = \"ram.putmr\""), "phase.tkyon2", "is not a scalar entry");
}

/// EDIS E4 S10 (§4.17): a chain item may give `reason = "other"`, a test whose role is none of
/// the rest; the profile reads it as `OpenLoopReason::Other`.
#[test]
fn chain_reason_other_is_accepted() {
    use eec_emu::phase::{OpenLoopReason, PhaseProfile};
    let t = edit(text(), "{ reason = \"lugging\",", "{ reason = \"other\",  ");
    let leaked: &'static StrategyLedger = Box::leak(Box::new(parse(&t).unwrap_or_else(|r| panic!("{r}"))));
    assert_eq!(leaked.profile.phase.as_ref().unwrap().chain[6].reason, "other");
    let p = PhaseProfile::from_ledger(leaked).unwrap();
    assert_eq!(p.chain[6].reason, OpenLoopReason::Other);
    refused(&edit(text(), "{ reason = \"lugging\",", "{ reason = \"others\", "), "phase.chain[6].reason", "unknown reason \"others\"");
}

/// §5.2: the member an image file is. A file whose sha256 a member gives is that member; else the
/// one member with its calibration id, narrowed by size; a tie the ledger cannot break is none.
#[test]
fn member_for_breaks_calibration_ties() {
    let l = parse(text()).unwrap();
    let id = |file: &[u8], cal: &str| l.member_for(file, cal).map(|m| m.id.as_str());
    // a3m and a3m1 share a calibration id and a size: an unknown file of that size is neither.
    assert_eq!(id(&[0u8; 57344], "53f9894cb8c250bc"), None);
    // openeec-a9l and dantob-a9l share a calibration id; their sizes differ.
    assert_eq!(id(&[0u8; 32768], "74a5214be4686901"), Some("openeec-a9l"));
    assert_eq!(id(&[0u8; 57344], "74a5214be4686901"), Some("dantob-a9l"));
    // One member with the calibration id, whatever the size.
    assert_eq!(id(&[0u8; 100], "a76d7a790e34642e"), Some("kvitek-a9l"));
    assert_eq!(id(&[0u8; 100], "0000000000000000"), None);
    // The file's sha256 decides first: a ledger whose a3m1 gives the digest of these bytes.
    let file = [7u8; 57344];
    let digest = eec_emu::sha256::hex(&file);
    let t = edit(text(), "b94acfaf4c0af7ab6bd53e84153197d58a1a48ab5aa05b6b70b6f9168599ed57", &digest);
    let l2 = parse(&t).unwrap();
    assert_eq!(l2.member_for(&file, "53f9894cb8c250bc").map(|m| m.id.as_str()), Some("a3m1"));
    assert_eq!(l2.member_for(&file, "0000000000000000").map(|m| m.id.as_str()), Some("a3m1"));
}

/// §5.2, F14: `definition_differs = true` marks a member the ledger's definition is known wrong
/// for. It is refused on the reference member (whose bytes the definition is FACT for) and
/// together with `definition_checked = true`; on any other member it loads, and is false when
/// absent.
#[test]
fn definition_differs_is_refused_on_the_reference_member_or_when_checked() {
    let member = |id: &str| format!("[members.{id}]\n");
    let differs = |id: &str| edit(text(), &member(id), &format!("{}definition_differs = true\n", member(id)));
    let l = parse(&differs("dantob-a9l")).unwrap_or_else(|r| panic!("{r}"));
    assert!(l.member("dantob-a9l").unwrap().definition_differs);
    assert!(l.members.iter().filter(|m| m.id != "dantob-a9l").all(|m| !m.definition_differs));
    assert!(parse(text()).unwrap().members.iter().all(|m| !m.definition_differs), "absent means false");
    let r = refused(&differs("openeec-a9l"), "members.openeec-a9l.definition_differs", "definition_differs on the reference member");
    assert_eq!(r.problems.len(), 2, "the reference member is also checked: {r}");
    refused(&differs("openeec-a9l"), "members.openeec-a9l.definition_differs", "definition_differs with definition_checked = true");
    // a9m is checked (tests/identity.rs) and is not the reference.
    let r = refused(&differs("a9m"), "members.a9m.definition_differs", "definition_differs with definition_checked = true");
    assert_eq!(r.problems.len(), 1, "{r}");
    refused(&edit(&differs("dantob-a9l"), "definition_differs = true", "definition_differs = 1"), "members.dantob-a9l.definition_differs", "expected true or false");
}

/// Each profile `Option` is `Some` exactly when its capability is declared.
#[test]
fn profile_options_follow_the_capability_list() {
    let t = text();
    let full = parse(t).unwrap();
    let p = &full.profile;
    assert!(p.key_cycle.is_some() && p.self_test.is_some() && p.dashboard.is_some() && p.bench.is_some() && p.engine.is_some() && p.phase.is_some() && p.labels.is_some());
    assert!(full.definition.is_some());
    let none = parse(&edit(t, "capabilities = [\"definition\", \"cal\", \"labels\", \"faults\", \"key_cycle\", \"self_test\", \"dashboard\", \"bench\", \"engine\", \"phase\"]", "capabilities = []")).unwrap();
    let p = &none.profile;
    assert!(p.capabilities.is_empty());
    assert!(p.key_cycle.is_none() && p.self_test.is_none() && p.dashboard.is_none() && p.bench.is_none() && p.engine.is_none() && p.phase.is_none() && p.labels.is_none());
    assert!(none.definition.is_none());
    for c in Capability::ALL {
        assert!(!p.has(c));
    }
}

/// A folder's ledger loads from its file (nothing else is in the registry); a bad file refuses
/// the whole load.
#[test]
fn load_dir_reads_a_folder_and_refuses() {
    use eec_emu::ledger::Registry;
    let root = std::env::temp_dir().join(format!("eec-ledgers-{}", std::process::id()));
    let dir = root.join("GUFB");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("code.sig"), common::gufb_sig()).unwrap();
    std::fs::write(dir.join("ledger.toml"), edit(text(), "short_name = \"A9L\"", "short_name = \"A9X\"")).unwrap();
    let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    assert_eq!(reg.ledgers.len(), 1);
    let l = reg.by_key(common::gufb_key()).unwrap();
    assert_eq!(l.short_name, "A9X");
    assert_eq!(l.origin, eec_emu::ledger::Origin::Library);
    assert_eq!(l.source, dir.join("ledger.toml").display().to_string());
    assert_eq!(reg.list_with(Capability::Engine), "GUFB (A9X)");
    // A bad file refuses the call, naming the file.
    std::fs::write(dir.join("ledger.toml"), edit(text(), "full   = 32", "full   = \"32\"")).unwrap();
    let e = Registry::load_dir(&root).unwrap_err();
    assert!(e.iter().any(|r| r.what.contains("GUFB/ledger.toml") && r.names("relation.lom_blend.full")), "{e:?}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// Two directory ledgers with one key are refused, naming both files; with distinct keys they
/// load, and the §6.4 refusal lists every ledger with the capability (", " and " or ").
#[test]
fn load_dir_lists_several_ledgers_and_refuses_a_shared_key() {
    use eec_emu::ledger::Registry;
    let root = std::env::temp_dir().join(format!("eec-ledgers-many-{}", std::process::id()));
    let write = |folder: &str, key: &str, short: &str| {
        let dir = root.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let (t, sig) = renamed(folder, key, short);
        std::fs::write(dir.join("code.sig"), sig).unwrap();
        std::fs::write(dir.join("ledger.toml"), t).unwrap();
    };
    // GUFB itself, as in the repository.
    std::fs::create_dir_all(root.join("GUFB")).unwrap();
    std::fs::write(root.join("GUFB/code.sig"), common::gufb_sig()).unwrap();
    std::fs::write(root.join("GUFB/ledger.toml"), text()).unwrap();
    write("GUFC", "v3-00000000000000c1", "A9C");
    let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    assert_eq!(reg.list_with(Capability::Engine), "GUFB (A9L) or GUFC (A9C)");
    write("GUFD", "v3-00000000000000d1", "A9D");
    let reg = Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    assert_eq!(reg.ledgers.len(), 3);
    assert_eq!(reg.list_with(Capability::Engine), "GUFB (A9L), GUFC (A9C) or GUFD (A9D)");
    assert_eq!(
        reg.refusal(Capability::Engine, "plant engine", "unverified: LA3", "; use set_ad"),
        "plant engine needs an engine profile, and this image's strategy is not GUFB (A9L), GUFC (A9C) or GUFD (A9D) (unverified: LA3); use set_ad"
    );
    // GUFE has GUFC's key: the call is refused, naming both files.
    write("GUFE", "v3-00000000000000c1", "A9E");
    let e = Registry::load_dir(&root).unwrap_err();
    let gufc = root.join("GUFC").join("ledger.toml").display().to_string();
    assert!(
        e.iter().any(|r| r.what.contains("GUFE/ledger.toml") && r.names("identity.key") && r.to_string().contains(&format!("v3-00000000000000c1 is also the key of {gufc}"))),
        "{e:?}"
    );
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
            } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_none_or(|n| n != "tests.rs") {
                // A module's tests.rs is its test module (`mod tests;`), not production code.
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

/// V2-0b (AGENTS.md rule 4): no production name carries a strategy's catch code. `A9lBench` is
/// `BenchPlant`, `A9lReadings` is `DashboardReadings`, `Command::A9lReadings` is
/// `Command::Readings` (the wire still accepts `a9l_readings`) and `--a9l-koeo` is `--koeo`.
#[test]
fn no_strategy_names_in_production_items() {
    let mut bad = Vec::new();
    for (file, n, line) in production_lines() {
        let code = code_of(&line);
        let mut rest = code;
        while let Some(at) = rest.find("A9l") {
            let before = &rest[..at];
            if !before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                bad.push(format!("{file}:{n}: {}", line.trim()));
                break;
            }
            rest = &rest[at + 3..];
        }
        if code.contains("--a9l-") {
            bad.push(format!("{file}:{n}: {}", line.trim()));
        }
    }
    assert!(bad.is_empty(), "strategy names in production items:\n{}", bad.join("\n"));
}

/// N1: no production code names an item that was once generated from the GUFB ledger or a
/// wrapper over a compiled-in GUFB (all deleted: nothing is compiled in, `ledger-beside-rom.md`
/// D7), and no UI string literal names A9L (no image is built in: V2-0b removed the default ROM).
#[test]
fn no_hard_coded_a9l_in_production() {
    const FORBIDDEN: [&str; 25] = [
        "EngineConfig::default(",
        "BenchPlant::default(",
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
        "BenchPlant::new(",
        "DashboardReadings::read(",
        "tables::a9l(",
        "a9l_koeo_inputs(",
        "builtin_gufb(",
        "LedgerRef::gufb(",
        "BUILTIN[0]",
        "PORT_0930",
    ];
    let mut bad = Vec::new();
    for (file, n, line) in production_lines() {
        let code = code_of(&line);
        if code.trim_start().starts_with("#[cfg(test)]") {
            continue;
        }
        for tok in FORBIDDEN {
            let Some(at) = code.find(tok) else { continue };
            // A longer name is not a use.
            let before = &code[..at];
            if before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            bad.push(format!("{file}:{n}: {tok}: {}", line.trim()));
        }
        if file.starts_with("ui/src") {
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

/// The other direction: every production line that reads a capability's profile, or asks for a
/// capability's gate, is inside a function whose gate comment names that capability (in the
/// comment block above the `fn` or in its body before the read). So with
/// `consumers_match_the_gate_sites`, `CONSUMERS` lists every reader. The functions that read a
/// profile on behalf of gated callers, or that report the capability list itself, are listed
/// below by file and function with the reason.
#[test]
fn every_profile_read_is_a_listed_consumer() {
    // What a read of each capability looks like in code.
    let reads: [(Capability, &[&str]); 7] = [
        (Capability::Dcl, &[".dcl.as_ref()", "Capability::Dcl"]),
        (Capability::Phase, &[".phase.as_ref()", "Capability::Phase"]),
        (Capability::KeyCycle, &[".key_cycle.as_ref()", "Capability::KeyCycle", "Control::KeyCycle", "Control::KeySwitch"]),
        (
            Capability::SelfTest,
            &[".self_test.as_ref()", "Capability::SelfTest", "Control::Codes", "Control::RunKoeo", "Control::RunKoer", "Control::StiSwitch"],
        ),
        (Capability::Dashboard, &[".dashboard.as_ref()", ".ledger.dashboard()", "Capability::Dashboard", "Control::Dashboard"]),
        (Capability::Bench, &[".bench.as_ref()", ".ledger.bench()", "Capability::Bench", "Control::VehicleBench"]),
        (
            Capability::Engine,
            &[".engine.as_ref()", ".ledger.engine()", "Capability::Engine", "Control::VehicleEngine", "Control::Start", "Control::RoutineRunEngine"],
        ),
    ];
    // (file, function, capability, reason): readers that are not consumers of their own.
    const SIM: &str = "inside an EngineSim, which is built only from a LedgerRef, and LedgerRef::new needs the engine profile (and so the bench profile): CONSUMERS[engine] \"EngineSim::for_ledger\"";
    let mechanism: &[(&str, &str, Capability, &str)] = &[
        ("src/engine.rs", "new", Capability::Bench, SIM),
        ("src/engine.rs", "profile", Capability::Engine, SIM),
        ("src/engine.rs", "attach", Capability::Bench, SIM),
        ("src/engine.rs", "drive_inputs", Capability::Engine, SIM),
        ("src/engine.rs", "drive_inputs", Capability::Bench, SIM),
        ("src/runtime.rs", "owned_ports", Capability::Bench, SIM),
        ("src/session/mod.rs", "sto_line", Capability::SelfTest, "the STO line for its callers, \"session sto_blocks\" and \"session STO harvest\""),
        ("src/session/dcl_link.rs", "dcl_profile", Capability::Dcl, "the DCL profile for its callers, the session dcl_* commands, each with its gate comment"),
        ("src/session/mod.rs", "info", Capability::KeyCycle, "info reports the capability list (a9l_features, §6.5)"),
        ("src/session/mod.rs", "info", Capability::SelfTest, "info reports the capability list (a9l_features, §6.5)"),
        ("src/session/mod.rs", "info", Capability::Dashboard, "info reports the capability list (a9l_features, §6.5)"),
        ("src/session/mod.rs", "info", Capability::Bench, "info reports the capability list (a9l_features, §6.5)"),
        ("src/session/mod.rs", "info", Capability::Engine, "info reports the capability list (a9l_features, §6.5)"),
        ("ui/src/instruments.rs", "render_dash", Capability::Engine, "the snapshot's engine state (s.engine), not a profile"),
        ("ui/src/copy_lint.rs", "stub_phase", Capability::Engine, "the copy lint's stub host's own engine (self.engine), not a profile"),
    ];
    // The files that define the profile and the gates.
    let skip = ["src/ledger.rs", "ui/src/gates.rs"];
    let lines = production_lines();
    let fn_name = |code: &str| -> Option<String> {
        let i = code.find("fn ")?;
        if i > 0 && !code.as_bytes()[i - 1].is_ascii_whitespace() {
            return None;
        }
        let name: String = code[i + 3..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        (!name.is_empty() && code[i + 3 + name.len()..].starts_with(['(', '<'])).then_some(name)
    };
    let mut bad = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    for (idx, (file, n, line)) in lines.iter().enumerate() {
        if skip.contains(&file.as_str()) {
            continue;
        }
        let code = code_of(line);
        for (cap, pats) in &reads {
            if !pats.iter().any(|p| code.contains(p)) {
                continue;
            }
            // The enclosing function: the nearest `fn` line above in the same file.
            let mut f = idx;
            let name = loop {
                if lines[f].0 != *file {
                    break None;
                }
                if let Some(name) = fn_name(code_of(&lines[f].2)) {
                    break Some((f, name));
                }
                if f == 0 {
                    break None;
                }
                f -= 1;
            };
            let Some((f, name)) = name else {
                bad.push(format!("{file}:{n}: a {cap} read outside a function"));
                continue;
            };
            // The comment block above the fn (comments and attributes), and the body to the read.
            let mut start = f;
            while start > 0 && lines[start - 1].0 == *file && {
                let t = lines[start - 1].2.trim_start();
                t.starts_with("//") || t.starts_with("#[")
            } {
                start -= 1;
            }
            let tag = format!("CONSUMERS[{}]", cap.name());
            if lines[start..=idx].iter().any(|(_, _, l)| l.contains(&tag)) {
                continue;
            }
            if let Some(m) = mechanism.iter().find(|(mf, mn, mc, _)| *mf == file && *mn == name && mc == cap) {
                used.insert((m.0, m.1, m.2));
                continue;
            }
            bad.push(format!("{file}:{n}: fn {name} reads {cap} with no gate comment: {}", line.trim()));
        }
    }
    let stale: Vec<_> = mechanism.iter().filter(|(f, n, c, _)| !used.contains(&(*f, *n, *c))).collect();
    assert!(bad.is_empty() && stale.is_empty(), "profile reads with no CONSUMERS row:\n{}\nmechanism entries that read nothing: {stale:?}", bad.join("\n"));
}

/// Values a consumer cannot use are refused at load: an OCC output or the pump's relay on an
/// input pin (the bench reads them through `Pin::output_on`), an ignition scalar that is not a
/// byte (the simulator reads it with `peek8`), VCAL at 0 counts (`maf_counts` divides by it), a
/// blend whose `full` is 0 or whose `a` is not one of its tables, a member of size 0, and a plant
/// curve whose X does not fall.
#[test]
fn values_the_consumers_cannot_use_are_refused() {
    let t = text();
    let thermistor = "reference  = [[255, 236], [232, 236], [224, 251], [209, 10], [184, 23], [73, 67], [37, 90], [20, 111], [13, 127], [0, 127]]";
    let rising = "reference  = [[0, 127], [13, 127], [20, 111], [37, 90], [73, 67], [184, 23], [209, 10], [224, 251], [232, 236], [255, 236]]";
    let cases: Vec<(String, &str, &str)> = vec![
        (edit(t, "v = [\"fp\", \"evr\", \"canp\", \"am1_port\", \"am2_port\"]", "v = [\"fp\", \"evr\", \"canp\", \"am1_port\", \"tar\"]"), "capability.bench", "bench.occ_outputs naming signals on lso, bidi, dco, hso or port pins"),
        (edit(t, "fpm_follows           = { v = \"fp\"", "fpm_follows           = { v = \"tar\""), "capability.bench", "bench.fpm_follows naming a signal on an lso, bidi, dco, port, dev or reg pin"),
        (edit(t, "pips_per_cycle = \"scalar.pipsc\"", "pips_per_cycle = \"scalar.tkyon2\""), "capability.engine", "plant.ignition.pips_per_cycle naming a byte scalar with an address"),
        (edit(t, "selector       = \"scalar.hphidres\"", "selector       = \"scalar.tkyon2\""), "capability.engine", "plant.ignition.selector naming a byte scalar with an address"),
        (edit(t, "vcal_counts          = { v = 512,", "vcal_counts          = { v = 0,"), "plant.inputs.vcal_counts", "0 is outside 1-1023"),
        (edit(t, "{ v = 0.02737, unit = \"V\"", "{ v = 0, unit = \"V\""), "plant.inputs.vpwr_volts_per_count", "v is a positive number"),
        (edit(t, "{ v = 0.02737, unit = \"V\"", "{ v = -0.02737, unit = \"V\""), "plant.inputs.vpwr_volts_per_count", "v is a positive number"),
        (edit(t, "full   = 32", "full   = 0"), "relation.lom_blend.full", "full is at least 1"),
        (edit(t, "a      = \"spark_base\"", "a      = \"spark_egr\""), "relation.lom_blend.a", "a = 'spark_egr' is not in tables"),
        (edit(t, "b      = \"spark_lom_sea\"", "b      = \"spark_egr\""), "relation.lom_blend.b", "b = 'spark_egr' is not in tables"),
        (
            edit(t, "size               = 32768\nsha256             = \"b65e", "size               = 0\nsha256             = \"b65e"),
            "members.openeec-a9l.size",
            "size is at least 1",
        ),
        (edit(t, thermistor, rising), "capability.engine", "function.thermistor (role thermistor.curve) with at least two reference pairs and X falling strictly"),
    ];
    for (text, field, reason) in &cases {
        refused(text, field, reason);
    }
}

const OUTPUT_SPOUT: &str = "output         = { v = \"spout\",";
const OUTPUT_SAW: &str = "output         = { v = \"saw\",";
const EDIS_FROM_1: &str = "edis_from      = { v = 1,";

/// GUFB's text with Hphidres's reference set to `r` (and `signed` to `signed`).
fn hphidres_reference(t: &str, r: i64, signed: bool) -> String {
    edit(
        t,
        "width     = \"byte\"\nsigned    = false\nscale     = 1\nunit      = \"\"\nreference = 0\nlabel     = \"FACT\"\nsrc       = \"research/09-calibrations/ignition-by-strategy.md",
        &format!("width     = \"byte\"\nsigned    = {signed}\nscale     = 1\nunit      = \"\"\nreference = {r}\nlabel     = \"FACT\"\nsrc       = \"research/09-calibrations/ignition-by-strategy.md"),
    )
}

/// F1 (ignition-edis.md "Proposal for E4"): `edis_from` is refused without a selector, a
/// selector is refused without `edis_from`, and `edis_from` is 1-255.
#[test]
fn edis_from_needs_a_selector() {
    let t = text();
    refused(&remove_key(t, "plant.ignition", "selector"), "plant.ignition.edis_from", "edis_from needs a selector");
    refused(&remove_key(t, "plant.ignition", "edis_from"), "plant.ignition.selector", "a selector needs edis_from");
    refused(&edit(t, EDIS_FROM_1, "edis_from      = { v = 0,"), "plant.ignition.edis_from", "0 is outside 1-255");
    refused(&edit(t, EDIS_FROM_1, "edis_from      = { v = 256,"), "plant.ignition.edis_from", "256 is outside 1-255");
    let r = refused(&edit(t, EDIS_FROM_1, "edis_from      = { v = \"4\","), "plant.ignition.edis_from", "v is an integer");
    assert!(r.problems.iter().all(|p| p.field != "plant.ignition.selector"), "{r}");
}

/// `idm_inverted` (T4J1: its IDM handler times the low part of each pulse) is a boolean, false
/// without the key; the EDIS model's IDM line then rests high and pulses low.
#[test]
fn idm_inverted_is_a_boolean_and_off_without_it() {
    let t = text();
    assert!(!parse(t).unwrap().profile.engine.unwrap().ignition.idm_inverted, "GUFB");
    let key = |v: &str| edit(t, EDIS_FROM_1, &format!("idm_inverted   = {{ v = {v}, label = \"FACT\", src = \"t4j1-definition/profile-trace.md\" }}\n{EDIS_FROM_1}"));
    assert!(parse(&key("true")).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap().ignition.idm_inverted);
    refused(&key("1"), "plant.ignition.idm_inverted", "v is true or false");
}

/// The selector scalar must carry its reference member's byte (§4.7 makes `reference` optional
/// on scalars in general).
#[test]
fn a_selector_needs_a_reference() {
    let t = text();
    let no_ref = edit(t, "unit      = \"\"\nreference = 0\nlabel     = \"FACT\"\nsrc       = \"research/09-calibrations/ignition-by-strategy.md", "unit      = \"\"\nlabel     = \"FACT\"\nsrc       = \"research/09-calibrations/ignition-by-strategy.md");
    let r = refused(&no_ref, "plant.ignition.selector", "scalar.hphidres has no reference");
    let p = r.problems.iter().find(|p| p.reason.contains("has no reference")).unwrap();
    assert!(p.reason.starts_with(&format!("line {}: ", line_of(&no_ref, "selector       = \"scalar.hphidres\""))), "{r}");
}

/// The selector's reference byte, unsigned, is at least `edis_from` exactly when `output` is
/// `"saw"`; a mismatch names both.
#[test]
fn the_selector_reference_must_agree_with_output() {
    let t = text();
    // GUFB: reference 0, edis_from 1, "spout" (loads); "saw" with 0 is refused.
    refused(&edit(t, OUTPUT_SPOUT, OUTPUT_SAW), "plant.ignition.selector", "scalar.hphidres's reference 0 is below edis_from 1, but output is \"saw\"");
    // Reference 4 from 4: EDIS, so "spout" is refused and "saw" loads; 3 from 4 is TFI.
    let four = edit(&hphidres_reference(t, 4, false), EDIS_FROM_1, "edis_from      = { v = 4,");
    refused(&four, "plant.ignition.selector", "scalar.hphidres's reference 4 is at least edis_from 4, but output is \"spout\"");
    parse(&edit(&four, OUTPUT_SPOUT, OUTPUT_SAW)).unwrap_or_else(|r| panic!("{r}"));
    let three = edit(&hphidres_reference(t, 3, false), EDIS_FROM_1, "edis_from      = { v = 4,");
    parse(&three).unwrap_or_else(|r| panic!("{r}"));
    refused(&edit(&three, OUTPUT_SPOUT, OUTPUT_SAW), "plant.ignition.selector", "reference 3 is below edis_from 4");
    // Unsigned: a signed reference of -1 is the byte 255, at least 128.
    let minus = edit(&hphidres_reference(t, -1, true), EDIS_FROM_1, "edis_from      = { v = 128,");
    refused(&minus, "plant.ignition.selector", "scalar.hphidres's reference 255 is at least edis_from 128, but output is \"spout\"");
    parse(&edit(&minus, OUTPUT_SPOUT, OUTPUT_SAW)).unwrap_or_else(|r| panic!("{r}"));
}

/// `"coil"` is refused with or without a selector: no surveyed strategy fires coils from the
/// EEC, so there is no kind to select.
#[test]
fn coil_output_is_refused() {
    let t = text();
    let coil = edit(t, OUTPUT_SPOUT, "output         = { v = \"coil\",");
    refused(&coil, "plant.ignition.output", "v is \"spout\" or \"saw\"");
    let bare = remove_key(&remove_key(&coil, "plant.ignition", "selector"), "plant.ignition", "edis_from");
    refused(&bare, "plant.ignition.output", "v is \"spout\" or \"saw\"");
}

/// With no selector (and no `edis_from`), `engine` still loads and the kind comes from
/// `output`: "spout" is TFI and "saw" EDIS-N, N from PIPs per cycle, on any calibration.
#[test]
fn no_selector_takes_the_kind_from_output() {
    use eec_emu::engine::{EngineSim, IgnitionChoice};
    use eec_emu::ignition::{EdisVariant, IgnitionKind};
    use eec_emu::ledger::Registry;
    let bare = remove_key(&remove_key(text(), "plant.ignition", "selector"), "plant.ignition", "edis_from");
    let mut cpu = eec_emu::machine_with_rom(&[0xFF; 0x8000]).unwrap();
    let pipsc = common::gufb_ref().engine().ignition.pips_per_cycle.addr.unwrap() as usize;
    for (out, want) in [(OUTPUT_SPOUT, IgnitionKind::Tfi), (OUTPUT_SAW, IgnitionKind::Edis(EdisVariant::Edis6))] {
        let l = parse(&edit(&bare, OUTPUT_SPOUT, out)).unwrap_or_else(|r| panic!("{r}"));
        let ign = &l.profile.engine.as_ref().expect("engine with no selector").ignition;
        assert_eq!((ign.selector.is_none(), ign.edis_from), (true, None));
        let reg = Registry::from_ledgers(vec![l]);
        let e = EngineSim::for_ledger(&reg.ledgers[0]).unwrap();
        // Any selector-like byte is ignored; PIPsC 6 gives EDIS-6.
        for hph in [0u8, 1, 4, 0xFF] {
            cpu.bus.mem[0x9449] = hph;
            cpu.bus.mem[pipsc] = 6;
            assert_eq!(e.ignition_kind_on(IgnitionChoice::Auto, &cpu), want, "{out} Hphidres {hph}");
        }
        assert_eq!(e.ignition_selector_id(), None);
    }
}

/// D6: the HSO tick is the crystal's, machine-wide, so `hso_tick_us` points to the name V4
/// reserved for it.
#[test]
fn hso_tick_us_points_to_the_crystal_key() {
    let t = edit(text(), EDIS_FROM_1, &format!("hso_tick_us    = {{ v = 2.0, label = \"FACT\", src = \"x\" }}\n{EDIS_FROM_1}"));
    let r = refused(&t, "plant.ignition.hso_tick_us", "'hso_tick_us' is reserved: the crystal is [machine] states_per_second");
    assert!(r.problems.iter().all(|p| !p.reason.contains("(EDIS E4)")), "{r}");
    // The other two stay reserved for this plan.
    let t = edit(text(), EDIS_FROM_1, &format!("saw_formula    = 1\n{EDIS_FROM_1}"));
    refused(&t, "plant.ignition.saw_formula", "'saw_formula' is reserved (EDIS E4)");
}

/// GUFB's text without signal `s` (`tar` or `sccs`) and its `driven_ad` entry.
fn without_signal(t: &str, s: &str) -> String {
    let t = remove_key(t, "signals", s);
    let entry = format!("\"{s}\", ");
    let at = t.find("driven_ad      = { v = [").expect("GUFB's driven_ad");
    let i = at + t[at..].find(&entry).expect("the signal in driven_ad");
    format!("{}{}", &t[..i], &t[i + entry.len()..])
}

const SPOUT_SIGNAL: &str = "spout    = { pin = \"hso:5\", aliases = [\"saw\"]";

/// F4 (EDIS E4 S6): the spark signal is the one `[plant.ignition] output` names, by its name or
/// an alias. GUFB's "spout" is HSO 5, and so is "saw" (an alias of spout: A9L's SAW is the SPOUT
/// pin). A signal named `saw` on HSO 9 gives the spark on HSO 9; a signal under the other name
/// with no alias does not stand in, and the signal must be on an HSO pin.
#[test]
fn the_spark_signal_is_the_one_output_names() {
    assert_eq!(parse(text()).unwrap().profile.engine.unwrap().spark_hso, 5);
    let bare = remove_key(&remove_key(text(), "plant.ignition", "selector"), "plant.ignition", "edis_from");
    let alias = parse(&edit(&bare, OUTPUT_SPOUT, OUTPUT_SAW)).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(alias.profile.engine.unwrap().spark_hso, 5);
    let saw = edit(&edit(&bare, SPOUT_SIGNAL, "saw      = { pin = \"hso:9\""), OUTPUT_SPOUT, OUTPUT_SAW);
    let l = parse(&saw).unwrap_or_else(|r| panic!("{r}"));
    let e = l.profile.engine.as_ref().unwrap();
    assert_eq!((e.ignition.output.as_str(), e.spark_hso, e.io_map().spark_hso), ("saw", 9, 9));
    refused(&edit(&saw, OUTPUT_SAW, OUTPUT_SPOUT), "capability.engine", "engine needs signal.spout on an hso pin");
    let no_alias = edit(&bare, SPOUT_SIGNAL, "spout    = { pin = \"hso:5\"");
    refused(&edit(&no_alias, OUTPUT_SPOUT, OUTPUT_SAW), "capability.engine", "engine needs signal.saw on an hso pin");
    refused(&edit(&saw, "saw      = { pin = \"hso:9\"", "saw      = { pin = \"lso:5\""), "capability.engine", "engine needs signal.saw on an hso pin");
}

const ISC_SIGNAL: &str = "isc      = { pin = \"lso:3\"";

/// F4: `isc` may be an LSO bit (GUFB), an HSO channel's duty (ANY1's HSO 8) or a DUCE channel
/// (VET1's DCO 0); no other space. (The refusal names `dco` since VET1's profile.)
#[test]
fn isc_may_be_an_hso_duty() {
    use eec_emu::ledger::Pin;
    assert_eq!(parse(text()).unwrap().profile.engine.unwrap().isc, Pin::Lso(3));
    let hso = parse(&edit(text(), ISC_SIGNAL, "isc      = { pin = \"hso:9\"")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(hso.profile.engine.unwrap().isc, Pin::Hso(9));
    let dco = parse(&edit(text(), ISC_SIGNAL, "isc      = { pin = \"dco:0\"")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(dco.profile.engine.unwrap().isc, Pin::Dco(0));
    for pin in ["bidi:7", "ad:13", "port_out:0x092F.6"] {
        refused(&edit(text(), ISC_SIGNAL, &format!("isc      = {{ pin = \"{pin}\"")), "capability.engine", "engine needs signal.isc on an lso, hso, dco or dev pin");
    }
    // A device channel (RUTH's idle-air valve, EEC-V).
    let dev = parse(&edit(text(), ISC_SIGNAL, "isc      = { pin = \"dev:0x0C82.2\"")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(dev.profile.engine.unwrap().isc, Pin::Dev { addr: 0x0C82, ch: 2 });
    for pin in ["dev:0x0C83.2", "dev:0x2000.1", "dev:1:0x0C82.1", "dev:0x0C82", "dev:0x0C82.2.8", "dev:0x0C82.2.x"] {
        assert!(parse(&edit(text(), ISC_SIGNAL, &format!("isc      = {{ pin = \"{pin}\""))).is_err(), "{pin}");
    }
    // Automatics T2: a device channel's bit is an on/off pin, not a duty for the valve.
    assert_eq!(Pin::parse("dev:0x0C82.2.1"), Ok(Pin::DevBit { addr: 0x0C82, ch: 2, bit: 1 }));
    assert_eq!(Pin::DevBit { addr: 0x0C82, ch: 2, bit: 1 }.to_string(), "dev:0x0C82.2.1");
    refused(&edit(text(), ISC_SIGNAL, "isc      = { pin = \"dev:0x0C82.2.1\""), "capability.engine", "engine needs signal.isc on an lso, hso, dco or dev pin");
}

/// `evr` may be an LSO bit (GUFB's LSO 2) or a DUCE channel (VET1's DCO 1); `dco` takes 0-7.
#[test]
fn evr_may_be_a_duce_channel() {
    use eec_emu::ledger::Pin;
    let evr = "evr      = { pin = \"lso:2\"";
    assert_eq!(parse(text()).unwrap().profile.engine.unwrap().evr, Some(Pin::Lso(2)));
    // GUFB's OCC outputs name evr: the bench counts a DUCE channel too.
    let no_occ = text();
    let dco = parse(&edit(no_occ, evr, "evr      = { pin = \"dco:1\"")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(dco.profile.engine.unwrap().evr, Some(Pin::Dco(1)));
    refused(&edit(no_occ, evr, "evr      = { pin = \"hso:12\""), "capability.engine", "engine needs signal.evr on an lso or dco pin");
    refused(&edit(text(), evr, "evr      = { pin = \"dco:8\""), "signal.evr.pin", "dco takes 0-7");
}

/// F4: `am1` and `am2` may each be an LSO, BIDI or port-out bit (ANY1: LSO 0 and port 0x092F
/// bit 4); an HSO channel, an HSI pin or an input port is refused.
#[test]
fn air_management_may_be_any_output_pin() {
    use eec_emu::ledger::Pin;
    let (am1, am2) = ("am1      = { pin = \"bidi:3\"", "am2      = { pin = \"bidi:4\"");
    let e = parse(text()).unwrap().profile.engine.unwrap();
    assert_eq!((e.am1, e.am2), (Some(Pin::Bidi(3)), Some(Pin::Bidi(4))));
    let moved = edit(&edit(text(), am1, "am1      = { pin = \"lso:0\""), am2, "am2      = { pin = \"port_out:0x092F.4\"");
    let e = parse(&moved).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!((e.am1, e.am2), (Some(Pin::Lso(0)), Some(Pin::PortOut { addr: 0x092F, bit: 4 })));
    for (line, n) in [(am1, "am1"), (am2, "am2")] {
        for pin in ["hso:9", "hsi:4", "port_in:0x0930.5"] {
            let t = edit(text(), line, &format!("{n}      = {{ pin = \"{pin}\""));
            refused(&t, "capability.engine", &format!("engine needs signal.{n} on an lso, bidi or port_out pin"));
        }
    }
}

/// F4: TAR and SCCS are optional. Without the signal, its count and its `driven_ad` entry the
/// profile has no channel and no count for it; one without the other is refused
/// (`declared_capability_needs_its_fields`).
#[test]
fn tar_and_sccs_are_optional_with_their_counts() {
    let e = parse(text()).unwrap().profile.engine.unwrap();
    assert_eq!((e.ad.tar, e.inputs.tar_counts, e.ad.sccs, e.inputs.sccs_counts), (Some(0), Some(700), Some(4), Some(690)));
    let mut t = text().to_string();
    for s in ["tar", "sccs"] {
        t = remove_key(&without_signal(&t, s), "plant.inputs", &format!("{s}_counts"));
        let e = parse(&t).unwrap_or_else(|r| panic!("{s}: {r}")).profile.engine.unwrap();
        assert_eq!((e.ad.tar, e.inputs.tar_counts), (None, None), "{s}");
        // The other channels keep their places.
        assert_eq!((e.ad.vcal, e.ad.maf, e.ad.evp), (Some(1), eec_emu::ledger::AnalogIn::Ad(6), Some(12)));
    }
    let e = parse(&t).unwrap().profile.engine.unwrap();
    assert_eq!((e.ad.sccs, e.inputs.sccs_counts), (None, None));
    assert_eq!(e.driven_ad, 0x1FFF & !(1 << 0) & !(1 << 4));
}

/// EGO2 and NDS are optional too (ANTI: one HEGO and no neutral-drive input): without the signal
/// and its `driven_ad` entry the profile has no channel for it, and without NDS no levels; the
/// NDS levels without the signal are refused.
#[test]
fn ego2_and_nds_are_optional() {
    let e = parse(text()).unwrap().profile.engine.unwrap();
    assert_eq!((e.ad.ego2, e.ad.nds, e.inputs.nds_neutral_counts), (Some(eec_emu::ledger::AnalogIn::Ad(5)), Some(10), Some(704)));
    let t = without_signal(text(), "ego2");
    let e = parse(&t).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!((e.ad.ego2, e.ad.ego1, e.ad.nds), (None, eec_emu::ledger::AnalogIn::Ad(11), Some(10)));
    let t = without_signal(&t, "nds").replace("[\"nds\", 704], ", "");
    refused(&t, "capability.engine", "signal.nds with plant.inputs.nds_neutral_counts");
    let t = remove_key(&remove_key(&t, "plant.inputs", "nds_neutral_counts"), "plant.inputs", "nds_in_gear_counts");
    let e = parse(&t).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!((e.ad.nds, e.inputs.nds_neutral_counts, e.inputs.nds_in_gear_counts), (None, None, None));
    assert_eq!(e.driven_ad & (1 << 5 | 1 << 10), 0);
}

const BANKS_LINE: &str = "injector_banks = { v = [0, 0, 0, 0, 1, 1, 1, 1], label = \"FACT\"";

/// GUFB's text with `[plant] injector_cylinders = <v>`.
fn with_cylinders(v: &str) -> String {
    let at = text().find(BANKS_LINE).expect("GUFB's injector_banks");
    let end = at + text()[at..].find('\n').unwrap();
    insert_after(text(), &text()[at..end], &format!("injector_cylinders = {{ v = {v}, label = \"INFERENCE\", src = \"test\" }}"))
}

/// F5: `[plant] injector_cylinders` is optional (GUFB has none: one cylinder each) and, when
/// present, has one entry of 1-8 per injector signal (ANY1's two channels feed three each).
#[test]
fn injector_cylinders_has_one_entry_per_injector() {
    assert_eq!(parse(text()).unwrap().profile.engine.unwrap().inj_cylinders, None);
    let l = parse(&with_cylinders("[1, 1, 1, 1, 1, 1, 1, 2]")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(l.profile.engine.unwrap().inj_cylinders, Some(vec![1, 1, 1, 1, 1, 1, 1, 2]));
    for v in ["[1, 1, 1, 1, 1, 1, 1]", "[3, 3]", "[1, 1, 1, 1, 1, 1, 1, 1, 1]"] {
        refused(&with_cylinders(v), "capability.engine", "engine needs plant.injector_cylinders with one entry per injector");
    }
    for v in ["[1, 1, 1, 1, 1, 1, 1, 0]", "[1, 1, 1, 1, 1, 1, 1, 9]", "[]", "3", "[\"3\"]"] {
        refused(&with_cylinders(v), "plant.injector_cylinders", "v is an array of cylinder counts 1-8, one per injector");
    }
}

/// GUFB's text with `[plant] isc_flow = <v>`.
fn with_isc_flow(v: &str) -> String {
    // GUFB's own `isc_flow` (N1) is taken out first: the key may stand once.
    let base: String = text().lines().filter(|l| !l.starts_with("isc_flow ")).map(|l| format!("{l}\n")).collect();
    let at = base.find(BANKS_LINE).expect("GUFB's injector_banks");
    let end = at + base[at..].find('\n').unwrap();
    insert_after(&base, &base[at..end], &format!("isc_flow = {{ v = {v}, label = \"INFERENCE\", src = \"test\" }}"))
}

/// `[plant] isc_flow` (VET1 profile review) is optional: without it the valve flows in
/// proportion to the duty (GUFB had none until N1; it now carries the inverse of its function
/// 0x9256, na-breathing.md section 5); present, it is at least two [duty, flow] pairs within 0-1, duty rising
/// strictly and flow not falling, interpolated and held at its ends.
#[test]
fn isc_flow_is_a_rising_curve() {
    let g = parse(text()).unwrap().profile.engine.unwrap();
    assert_eq!((g.isc_flow.as_ref().map(|c| (c.len(), c[0], c[9])), g.cid_hsi), (Some((10, (0.1, 0.0), (1.0, 1.0))), None));
    // 37 % duty: between 28 % (0.0511) and 39 % (0.1064).
    assert!((g.isc_flow_share(0.37) - 0.09635).abs() < 1e-4);
    let none: String = text().lines().filter(|l| !l.starts_with("isc_flow ")).map(|l| format!("{l}\n")).collect();
    let g = parse(&none).unwrap().profile.engine.unwrap();
    assert_eq!((g.isc_flow.clone(), g.isc_flow_share(0.37)), (None, 0.37));
    let l = parse(&with_isc_flow("[[0.2, 0], [0.6, 0.5], [1, 1]]")).unwrap_or_else(|r| panic!("{r}"));
    let e = l.profile.engine.unwrap();
    assert_eq!(e.isc_flow, Some(vec![(0.2, 0.0), (0.6, 0.5), (1.0, 1.0)]));
    for (d, q) in [(0.1, 0.0), (0.2, 0.0), (0.4, 0.25), (0.8, 0.75), (1.0, 1.0)] {
        assert!((e.isc_flow_share(d) - q).abs() < 1e-12, "{d}: {}", e.isc_flow_share(d));
    }
    for v in ["[[0.5, 0.5]]", "[[0.5, 0], [0.5, 1]]", "[[0, 0.5], [1, 0.4]]", "[[0, 0], [1.5, 1]]", "[[0, -0.1], [1, 1]]", "[0, 1]", "[[0, 0, 0], [1, 1, 1]]", "0.5"] {
        refused(&with_isc_flow(v), "plant.isc_flow", "v is an array of at least two [duty, flow] pairs within 0-1, duty rising and flow not falling");
    }
}

const VCAL_LINE: &str = "vcal_counts          = { v = 512,";

/// F13: `[plant.inputs] maf_zero_flow_counts` is optional; without it the MAF sensor's no-flow
/// output is 117 counts (GUFB, unchanged), with it the plant writes its value below the curve
/// and nothing changes above.
#[test]
fn maf_zero_flow_counts_defaults_to_117() {
    let gufb = parse(text()).unwrap().profile.engine.unwrap();
    assert_eq!((gufb.inputs.maf_zero_flow_counts, gufb.maf_counts(0.0)), (117, 117));
    let sixteen = edit(text(), VCAL_LINE, &format!("maf_zero_flow_counts = {{ v = 16, label = \"INFERENCE\", src = \"test\" }}\n{VCAL_LINE}"));
    let e = parse(&sixteen).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!((e.inputs.maf_zero_flow_counts, e.maf_counts(0.0)), (16, 16));
    for i in 0..=1100 {
        let u = i as f64 * 2.7;
        let (want, got) = (gufb.maf_counts(u), e.maf_counts(u));
        assert!(got == want || (want, got) == (117, 16), "at {u}: {got}, GUFB {want}");
    }
    // 0-65535: an MAF on an 8065's converter channel reads the converter word.
    for v in ["65536", "-1"] {
        let t = edit(text(), VCAL_LINE, &format!("maf_zero_flow_counts = {{ v = {v}, label = \"INFERENCE\", src = \"test\" }}\n{VCAL_LINE}"));
        refused(&t, "plant.inputs.maf_zero_flow_counts", "outside 0-65535");
    }
}

/// GUFB's STO signal moved to an HSO pin (F10), with no `mil`, which stays on an LSO pin.
fn sto_on(pin: &str) -> String {
    let t = edit(text(), "sto      = { pin = \"lso:5\"", &format!("sto      = {{ pin = \"{pin}\""));
    edit(&t, "mil          = \"signal.sto\"\n", "")
}

/// F10: `self_test.sto` may name a signal on an HSO pin; the profile's line is that channel,
/// with no LSO bit, and the lamp is unnamed. RUTH R8: `mil` may name any output (here the HSO
/// line itself): the lamp is `Profile::mil`, with no LSO bit; on an input it is refused.
#[test]
fn sto_on_an_hso_pin_is_accepted() {
    use eec_emu::ledger::Pin;
    let l = parse(&sto_on("hso:9")).unwrap_or_else(|r| panic!("{r}"));
    let st = l.profile.self_test.as_ref().expect("self_test");
    assert_eq!((st.sto_line, st.sto_hso(), st.sto_lso(), st.mil_bit, l.profile.mil), (Pin::Hso(9), Some(9), None, None, None));
    let t = edit(&sto_on("hso:9"), "vip          = \"ram.vip\"", "vip          = \"ram.vip\"\nmil          = \"signal.sto\"");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((l.profile.self_test.as_ref().unwrap().mil_bit, l.profile.mil), (None, Some(Pin::Hso(9))));
    let t = edit(&sto_on("hso:9"), "vip          = \"ram.vip\"", "vip          = \"ram.vip\"\nmil          = \"signal.pip\"");
    refused(&t, "self_test.mil", "mil names a signal on an output pin");
}

/// F10: a `port_out` STO is refused: nothing records port writes, so there would be nothing to
/// decode from.
#[test]
fn sto_on_a_port_out_pin_is_refused() {
    refused(&sto_on("port_out:0x092F.5"), "self_test.sto", "self_test.sto on a port_out pin: no change record to decode from");
    refused(&sto_on("port_out:0x092F.5"), "capability.self_test", "self_test.sto naming a signal on an lso or hso pin");
}

/// GUFB's text with `[bench]` given `lines` after its `fpm_follows` line.
fn bench_with(lines: &str) -> String {
    let at = text().lines().find(|l| l.starts_with("fpm_follows")).expect("fpm_follows");
    edit(text(), at, &format!("{at}\n{lines}"))
}

/// F12 and the IDM heartbeat (§4.15): `koeo_hsi_low` names signals on HSI pins, and
/// `koeo_idm_half_period_states` is a positive integer that needs the `idm` signal on an HSI pin,
/// resolved into `BenchProfile.idm_hsi`. GUFB sets neither key: nothing held low, no heartbeat.
#[test]
fn koeo_idm_needs_an_idm_signal_on_an_hsi_pin() {
    let src = "label = \"FACT\", src = \"research/05-hardware-io/edis-native/ANY1.md section 9.4\"";
    let low = |v: &str| format!("koeo_hsi_low = {{ v = {v}, {src} }}");
    let idm = |v: &str| format!("koeo_idm_half_period_states = {{ v = {v}, {src} }}");
    let b = parse(text()).unwrap().profile.bench.unwrap();
    assert_eq!((b.koeo_hsi_low.len(), b.koeo_idm_half_period_states, b.idm_hsi), (0, None, None), "GUFB");
    let l = parse(&bench_with(&format!("{}\n{}", low("[\"cid\", \"vss\"]"), idm("1250")))).unwrap_or_else(|r| panic!("{r}"));
    let b = l.profile.bench.unwrap();
    assert_eq!((b.koeo_hsi_low, b.koeo_idm_half_period_states, b.idm_hsi), (vec![5, 6], Some(1250), Some(7)));
    // The heartbeat needs signal.idm on an hsi pin.
    let off_hsi = edit(&bench_with(&idm("1250")), "idm      = { pin = \"hsi:7\"", "idm      = { pin = \"lso:3\"");
    let r = refused(&off_hsi, "bench.koeo_idm_half_period_states", "needs signal.idm on an hsi pin");
    let p = r.problems.iter().find(|p| p.field == "bench.koeo_idm_half_period_states").unwrap();
    assert!(p.reason.starts_with(&format!("line {}: ", line_of(&off_hsi, "koeo_idm_half_period_states"))), "{r}");
    refused(&bench_with(&idm("0")), "bench.koeo_idm_half_period_states", "0 is outside 1-");
    refused(&bench_with(&idm("\"2 kHz\"")), "bench.koeo_idm_half_period_states", "v is an integer");
    // A low time makes the heartbeat a pulse train (T4J1's key-on IDM); it needs the half period.
    let lowt = |v: &str| format!("koeo_idm_low_states = {{ v = {v}, {src} }}");
    let l = parse(&bench_with(&format!("{}\n{}", idm("1310400"), lowt("320")))).unwrap_or_else(|r| panic!("{r}"));
    let b = l.profile.bench.unwrap();
    assert_eq!((b.koeo_idm_half_period_states, b.koeo_idm_low_states, b.idm_hsi), (Some(1_310_400), Some(320), Some(7)));
    refused(&bench_with(&lowt("320")), "bench.koeo_idm_low_states", "needs bench.koeo_idm_half_period_states");
    refused(&bench_with(&format!("{}\n{}", idm("1250"), lowt("0"))), "bench.koeo_idm_low_states", "0 is outside 1-");
    // Every line held low is a signal on an hsi pin.
    refused(&bench_with(&low("[\"fp\"]")), "bench.koeo_hsi_low", "signal.fp is not on an hsi pin");
    refused(&bench_with(&low("[\"nope\"]")), "bench.koeo_hsi_low", "no signal 'nope'");
    refused(&bench_with(&low("[4]")), "bench.koeo_hsi_low", "v names signals");
}

/// `sti` may be an A/D channel with the counts it reads grounded (`sti_grounded_counts`, VET1's
/// ad11); an HSI line takes no counts, and an A/D line needs them.
#[test]
fn sti_may_be_an_ad_line_with_its_grounded_counts() {
    use eec_emu::ledger::Pin;
    let sig = "sti      = { pin = \"hsi:3\"";
    let counts = "sti          = \"signal.sti\"\nsti_grounded_counts = { v = 480, label = \"FACT\", src = \"vet1-definition/profile-trace.md\" }";
    let with_counts = |t: &str| edit(t, "sti          = \"signal.sti\"", counts);
    let ad = edit(text(), sig, "sti      = { pin = \"ad:14\"");
    let t = parse(&with_counts(&ad)).unwrap_or_else(|r| panic!("{r}")).profile.self_test.unwrap();
    assert_eq!((t.sti_line, t.sti_hsi(), t.sti_ad()), (Pin::Ad(14), None, Some((14, 480))));
    let hsi = parse(text()).unwrap().profile.self_test.unwrap();
    assert_eq!((hsi.sti_hsi(), hsi.sti_ad()), (Some(3), None));
    refused(&ad, "capability.self_test", "self_test.sti naming a signal on an hsi pin, or on an ad pin with self_test.sti_grounded_counts");
    refused(&with_counts(text()), "capability.self_test", "self_test.sti naming a signal on an hsi pin, or on an ad pin with self_test.sti_grounded_counts");
    // Grounding holds the channel over whatever drives it; opening lets it go.
    let mut p = eec_emu::periph::Periph::new();
    assert_eq!(t.apply_sti(&mut p, 0xFF, true), 0xFF);
    assert_eq!(p.ad_hold, Some((14, 480)));
    t.apply_sti(&mut p, 0xFF, false);
    assert_eq!(p.ad_hold, None);
    assert_eq!(hsi.apply_sti(&mut p, 0xFF, true), 0xF7);
}

/// The EGO input network may be given (`ego_zero_counts`, `ego_counts_per_volt`, both or neither,
/// VET1's 1071 and 480); without it the plant keeps its stage line, 1367 - 1137 x V.
#[test]
fn the_ego_network_is_optional_and_paired() {
    let anchor = text().lines().find(|l| l.starts_with("ego_inverted")).expect("ego_inverted").to_string();
    let zero = "ego_zero_counts      = { v = 1071, label = \"INFERENCE\", src = \"vet1-definition/profile-trace.md\" }";
    let gain = "ego_counts_per_volt  = { v = 480, label = \"INFERENCE\", src = \"vet1-definition/profile-trace.md\" }";
    let gufb = parse(text()).unwrap_or_else(|r| panic!("{r}"));
    let i = &gufb.profile.engine.as_ref().unwrap().inputs;
    assert_eq!(i.ego_network, None);
    assert_eq!((i.ego_counts(0.45, true), i.ego_counts(0.85, true)), (eec_emu::engine::ego_counts(0.45, true), eec_emu::engine::ego_counts(0.85, true)));
    let both = edit(text(), &anchor, &format!("{anchor}\n{zero}\n{gain}"));
    let l = parse(&both).unwrap_or_else(|r| panic!("{r}"));
    let i = &l.profile.engine.as_ref().unwrap().inputs;
    assert_eq!(i.ego_network, Some((1071.0, 480.0)));
    assert_eq!((i.ego_counts(0.45, true), i.ego_counts(1.0, true), i.ego_counts(0.45, false), i.ego_counts(0.0, true)), (855, 591, 1000, 1000));
    let why = "plant.inputs.ego_zero_counts and plant.inputs.ego_counts_per_volt together, or neither";
    refused(&edit(text(), &anchor, &format!("{anchor}\n{zero}")), "capability.engine", why);
    refused(&edit(text(), &anchor, &format!("{anchor}\n{gain}")), "capability.engine", why);
}

/// The pump monitor may be an A/D channel with its [off, on] counts (`fpm_ad_counts`, VET1's ad4);
/// a port bit takes no counts, an A/D channel needs them. The bench drives the channel at the
/// level the followed output asks for; an engine plant that drives the channel itself keeps it.
#[test]
fn the_pump_monitor_may_be_an_ad_channel() {
    use eec_emu::harness::{BenchPlant, InputModel};
    use eec_emu::ledger::FpmLine;
    let sig = "fpm      = { pin = \"port_in:0x0930.2\"";
    let counts = "fpm_follows           = { v = \"fp\", label = \"INFERENCE\", src = \"harness.rs\" }\nfpm_ad_counts         = { v = [480, 1000], label = \"INFERENCE\", src = \"vet1-definition/profile-trace.md\" }";
    let with_counts = |t: &str| {
        let line = t.lines().find(|l| l.starts_with("fpm_follows")).expect("fpm_follows").to_string();
        edit(t, &line, counts)
    };
    let ad = edit(text(), sig, "fpm      = { pin = \"ad:14\"");
    let l = parse(&with_counts(&ad)).unwrap_or_else(|r| panic!("{r}"));
    let b = l.profile.bench.clone().unwrap();
    assert_eq!(b.fpm.as_ref().map(|f| f.line), Some(FpmLine::Ad { channel: 14, off: 480, on: 1000 }));
    refused(&ad, "capability.bench", "bench.fpm naming a signal on a port_in pin, or on an ad pin with bench.fpm_ad_counts");
    refused(&with_counts(text()), "capability.bench", "bench.fpm naming a signal on a port_in pin, or on an ad pin with bench.fpm_ad_counts");
    refused(&edit(&with_counts(&ad), "v = [480, 1000]", "v = [480]"), "bench.fpm_ad_counts", "v is [off, on], two counts 0-1023");
    // The bench model: the pump (LSO 7) off, then on.
    let b: &'static _ = Box::leak(Box::new(b));
    let mut bench = BenchPlant::from_profile(b);
    let mut cpu = eec_emu::Cpu::new(eec_emu::Bus::new());
    assert_eq!(bench.owned_ad() >> 14 & 1, 1);
    bench.update(&mut cpu);
    assert_eq!(cpu.bus.periph.ad_inputs[14], 480);
    cpu.bus.periph.lso = 0x80;
    bench.update(&mut cpu);
    assert_eq!(cpu.bus.periph.ad_inputs[14], 1000);
}

/// The thermactor pair is optional: with neither `am1` nor `am2` the plant has no air pump;
/// one without the other is refused.
#[test]
fn air_management_is_both_or_neither() {
    let drop = |t: &str, start: &str| t.lines().filter(|l| !l.starts_with(start)).collect::<Vec<_>>().join("\n");
    let neither = drop(&drop(text(), "am1      = "), "am2      = ");
    let e = parse(&neither).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!((e.am1, e.am2), (None, None));
    refused(&drop(text(), "am2      = "), "capability.engine", "engine needs signal.am1 and signal.am2 together, or neither");
}

/// F9: `fast_digit_order` is a field whose `v` is a permutation of 1, 2 and 3; absent, the
/// order is as sent.
#[test]
fn fast_digit_order_is_a_permutation_of_one_to_three() {
    let line = |v: &str| format!("vip          = \"ram.vip\"\nfast_digit_order = {{ v = {v}, label = \"FACT\", src = \"research/05-hardware-io/edis-native/ANY1.md section 9.4\" }}");
    let with = |v: &str| edit(text(), "vip          = \"ram.vip\"", &line(v));
    let l = parse(&with("[2, 3, 1]")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(l.profile.self_test.as_ref().unwrap().fast_digit_order, [2, 3, 1]);
    assert_eq!(parse(text()).unwrap().profile.self_test.as_ref().unwrap().fast_digit_order, [1, 2, 3]);
    for bad in ["[1, 1, 2]", "[1, 2]", "[0, 1, 2]", "[1, 2, 3, 4]", "[2, 3, 4]", "\"231\""] {
        refused(&with(bad), "self_test.fast_digit_order", "v is a permutation of [1, 2, 3]");
    }
}

/// §4.14: `[self_test] prompt` is a field whose `v` is how the prompt shows, with the driver's
/// control that answers it and the seconds it is held; the control must be one `[plant.inputs]
/// switches` maps to an input (GUFB maps none, so every prompt is refused there); an UNKNOWN
/// prompt declares none, and absent there is none.
#[test]
fn a_self_test_prompt_names_its_form_control_and_hold() {
    let with = |inner: &str| edit(text(), "vip          = \"ram.vip\"", &format!("vip          = \"ram.vip\"\nprompt = {{ {inner} }}"));
    let src = "src = \"research/05-hardware-io/boa-definition/GTAS4.md section 6\"";
    assert_eq!(parse(text()).unwrap().profile.self_test.as_ref().unwrap().prompt, None);
    let unknown = parse(&with("label = \"UNKNOWN\"")).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(unknown.profile.self_test.as_ref().unwrap().prompt, None);
    let r = refused(&with(&format!("v = \"slow_pulse\", control = \"kickdown\", hold_s = 1.5, label = \"FACT\", {src}")), "self_test.prompt.control", "kickdown: [plant.inputs] switches maps no input to it");
    let line = line_of(&with("label = \"UNKNOWN\""), "prompt = {");
    assert!(r.problems.iter().any(|p| p.field == "self_test.prompt.control" && p.reason.starts_with(&format!("line {line}: "))), "{r}");
    for (inner, field, reason) in [
        ("v = \"two_pulses\", control = \"brake\", hold_s = 1, label = \"FACT\"", "self_test.prompt", "v is how the prompt shows, one of slow_pulse, not \"two_pulses\""),
        ("v = 1, control = \"brake\", hold_s = 1, label = \"FACT\"", "self_test.prompt", "one of slow_pulse, not a"),
        ("v = \"slow_pulse\", control = \"horn\", hold_s = 1, label = \"FACT\"", "self_test.prompt.control", "one of brake, ac, kickdown, steering, od_cancel, not \"horn\""),
        ("v = \"slow_pulse\", hold_s = 1, label = \"FACT\"", "self_test.prompt.control", "missing"),
        ("v = \"slow_pulse\", control = \"brake\", label = \"FACT\"", "self_test.prompt.hold_s", "missing"),
        ("v = \"slow_pulse\", control = \"brake\", hold_s = 0, label = \"FACT\"", "self_test.prompt.hold_s", "above 0 and at most 60"),
        ("v = \"slow_pulse\", control = \"brake\", hold_s = 61, label = \"FACT\"", "self_test.prompt.hold_s", "above 0 and at most 60"),
        ("v = \"slow_pulse\", control = \"brake\", hold_s = 1, label = \"FACT\", hold = 2", "self_test.prompt.hold", "unknown key 'hold'"),
    ] {
        refused(&with(&format!("{inner}, {src}")), field, reason);
    }
}

/// §2.3: a src is required for INFERENCE as for FACT, on an entry and on a signal; and the
/// self-test lines are on their pin spaces (STO on an LSO pin, STI on an HSI pin).
#[test]
fn inference_needs_a_src_and_self_test_pins_their_space() {
    let t = text();
    refused(&remove_key(t, "axis.rpm", "src"), "axis.rpm.src", "INFERENCE needs a src");
    let acc = "acc_wd   = { pin = \"lso:6\", display = \"ACC/WD\", label = \"INFERENCE\", src = \"emulator/testdata/A9L_lst.txt:25 (LSO header names bit 6 ACC/WD); ui/src/labels.rs:37 at ecfc395\", note";
    refused(&edit(t, acc, "acc_wd   = { pin = \"lso:6\", display = \"ACC/WD\", label = \"INFERENCE\", note"), "signal.acc_wd.src", "INFERENCE needs a src");
    refused(&edit(t, "sto          = \"signal.sto\"", "sto          = \"signal.sti\""), "capability.self_test", "self_test.sto naming a signal on an lso or hso pin");
    refused(&edit(t, "sti          = \"signal.sti\"", "sti          = \"signal.sto\""), "capability.self_test", "self_test.sti naming a signal on an hsi pin");
}

/// More walker rules, one case each: those that protect a consumer.
#[test]
fn more_walker_rules_refuse() {
    let t = text();
    let cases: Vec<(String, &str, &str)> = vec![
        (remove_key(t, "members.openeec-a9l", "sha256"), "members.openeec-a9l.sha256", "the reference member needs a sha256"),
        (edit(t, "{ v = 0.02737, unit = \"V\"", "{ v = 0.02737, unit = \"furlongs\""), "plant.inputs.vpwr_volts_per_count.unit", "unit \"furlongs\" is not one the loader knows"),
        (remove_key(t, "function.isc_flow", "reference"), "function.isc_flow.reference", "a curve with a role needs its reference pairs"),
        (edit(t, "\"engine\", \"phase\"]", "\"engine\", \"phase\", \"cal\"]"), "capability.cal", "listed twice"),
        (edit(t, "v = [\"0x0700..0x07FF\"]", "v = [\"0x0700..0x07FF\", \"0x0780..0x08FF\"]"), "profile.kam", "apart from each other"),
        (edit(t, "v = [\"0x0700..0x07FF\"]", "v = [\"0x0800..0x08FF\", \"0x0700..0x07FF\"]"), "profile.kam", "ascending"),
        (edit(t, "mil          = \"signal.sto\"", "mil          = \"signal.nope\""), "self_test.mil", "names no signal entry"),
        (edit(t, "occ                   = \"signal.occ\"", "occ                   = \"signal.nope\""), "bench.occ", "names no signal"),
        (edit(t, "selector       = \"scalar.hphidres\"", "selector       = \"scalar.nope\""), "plant.ignition.selector", "names no scalar"),
        (edit(t, "[table.spark_base]\n", "[table.spark_base]\nevidence = [{ kind = \"rumour\", src = \"x\" }]\n"), "table.spark_base.evidence[0].kind", "evidence kind is one of"),
    ];
    for (text, field, reason) in &cases {
        refused(text, field, reason);
    }
}

/// K2's other half: production code reads a capability's profile only in the forms K2 scans
/// (`.dashboard.as_ref()` and the like). A `Profile { dashboard: … }` pattern, or a bare field
/// read such as `p.dashboard.is_some()` or `profile.engine == …`, would hide a consumer from
/// `every_profile_read_is_a_listed_consumer`, so none may appear outside the files that define
/// the profile and the gates. A pattern split over several lines is not seen.
#[test]
fn profile_fields_are_read_only_in_scanned_forms() {
    let fields = ["key_cycle", "self_test", "dashboard", "bench", "engine"];
    let skip = ["src/ledger.rs", "ui/src/gates.rs"];
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut bad = Vec::new();
    for (file, n, line) in production_lines() {
        if skip.contains(&file.as_str()) {
            continue;
        }
        let code = code_of(&line);
        for f in fields {
            // A destructuring pattern.
            if let Some(i) = code.find("Profile {") {
                let rest = &code[i..];
                if rest.match_indices(f).any(|(j, _)| {
                    let before = rest[..j].chars().last().is_some_and(ident);
                    let after = rest[j + f.len()..].trim_start();
                    !before && (after.starts_with(':') || after.starts_with(',') || after.starts_with('}'))
                }) {
                    bad.push(format!("{file}:{n}: Profile pattern binds {f}: {}", line.trim()));
                }
            }
            // A field read not followed by `.as_ref()`.
            let dot = format!(".{f}");
            for (j, _) in code.match_indices(&dot) {
                let after = &code[j + dot.len()..];
                if after.chars().next().is_some_and(ident) || after.starts_with('(') || after.starts_with(".as_ref()") {
                    continue;
                }
                let recv: String = code[..j].chars().rev().take_while(|c| ident(*c) || matches!(c, '(' | ')' | '?')).collect::<Vec<_>>().into_iter().rev().collect();
                let profile_like = recv.ends_with("profile") || recv.ends_with("profile()") || recv.ends_with("profile()?") || recv == "p";
                if profile_like || matches!(f, "key_cycle" | "self_test" | "dashboard") {
                    bad.push(format!("{file}:{n}: bare read of {f}: {}", line.trim()));
                }
            }
        }
    }
    // A relation line reads the module's RAM (§6.1: a dashboard consumer): each read of
    // `.relations` sits in a function whose body has a CONSUMERS[dashboard] gate comment before it.
    let lines = production_lines();
    for (idx, (file, n, line)) in lines.iter().enumerate() {
        if skip.contains(&file.as_str()) || !code_of(line).contains(".relations") {
            continue;
        }
        let mut body = lines[..idx].iter().rev().take_while(|(f, _, l)| f == file && !code_of(l).contains("fn "));
        if !body.any(|(_, _, l)| l.contains("CONSUMERS[dashboard]")) {
            bad.push(format!("{file}:{n}: a relation read with no dashboard gate comment: {}", line.trim()));
        }
    }
    assert!(bad.is_empty(), "profile reads K2 cannot see:\n{}", bad.join("\n"));
}

// ------------------------------------------------- strategy description, stubs and groups (§14)

const STUB: &str = include_str!("data/ledgers/CBAZA/ledger.toml");
const STUB_SOURCE: &str = "tests/data/ledgers/CBAZA/ledger.toml";
const GROUP: &str = include_str!("data/ledgers/CCAQA/group.toml");
const GROUP_SOURCE: &str = "tests/data/ledgers/CCAQA/group.toml";

fn parse_stub(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, STUB_SOURCE, &[])
}

fn parse_group(text: &str) -> Result<eec_emu::ledger::StrategyGroup, Refusal> {
    eec_emu::ledger::StrategyGroup::parse(text, GROUP_SOURCE)
}

/// E1: a stub ledger (identity, members, vehicles, features, catalogue, `capabilities = []`, no
/// signature) parses with no capability, profile, definition or signature, and its description
/// holds the file's facts with their labels; a group file parses into a group. Both load from a
/// directory, the group apart from the ledgers.
#[test]
fn stub_and_group_forms_parse() {
    use eec_emu::ledger::{FactLabel, Registry};
    let l = parse_stub(STUB).unwrap_or_else(|r| panic!("{r}"));
    let p = &l.profile;
    assert!(p.capabilities.is_empty());
    assert!(p.key_cycle.is_none() && p.self_test.is_none() && p.dashboard.is_none() && p.bench.is_none() && p.engine.is_none() && p.phase.is_none() && p.labels.is_none());
    assert!(l.definition.is_none() && l.signature.is_none() && l.conflicts.is_empty());
    assert_eq!((l.strategy.as_str(), l.short_name.as_str(), l.members.len()), ("CBAZA", "CBAZA", 9));
    assert_eq!(l.reference_member().id, "eecanalyzer-fcl0");
    assert_eq!(l.reference_member().catch.as_deref(), Some("FCL0"));
    assert_eq!(l.reference_member().meta.label_of("catch"), eec_emu::defs::Label::Inference);
    let d = &l.description;
    assert_eq!(d.applications.len(), 1);
    let a = &d.applications[0];
    assert_eq!((a.id.as_str(), a.members.as_ref(), a.summary.as_str()), ("all", None, "'94-95 Mustang 5.0 (SN95)"));
    assert_eq!(a.facts.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["vehicle", "years", "market", "engine_code", "displacement", "valves", "aspiration", "transmission"]);
    let years = a.fact("years").unwrap();
    assert_eq!((years.v.as_deref(), years.label, years.src.as_deref()), (Some("1994-95"), FactLabel::Fact, Some("S-MS, S-CT")));
    let engine_code = a.fact("engine_code").unwrap();
    assert_eq!((engine_code.v.as_deref(), engine_code.label), (None, FactLabel::Unknown));
    assert_eq!(a.engine(), None);
    assert_eq!(d.feature("cylinders").and_then(|f| f.v.as_deref()), Some("8"));
    assert_eq!(d.feature("pats").map(|f| (f.label, f.note.as_deref())), Some((FactLabel::Unknown, Some("UNKNOWN: no VID block in the image and no PATS routine identified"))));
    assert!(d.feature("injection").is_none() && d.feature("transmission_control").is_none(), "the catalogue records neither");
    let c = d.catalogue.as_ref().unwrap();
    assert_eq!((c.family.as_str(), c.row, c.section.as_str(), c.notes.len()), ("EEC-IV", 8, "sn95", 2));
    assert_eq!(c.strategy_name.v.as_deref(), Some("CBAZA"));

    let g = parse_group(GROUP).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((g.group.as_str(), g.strategy.as_str(), g.members.len()), ("eecv-CCAQA", "CCAQA", 2));
    assert_eq!(g.description.catalogue.as_ref().map(|c| c.family.as_str()), Some("EEC-V"));
    let checksum = g.description.feature("checksum").unwrap();
    assert_eq!(checksum.label, FactLabel::Conflict);
    assert!(checksum.v.as_deref().unwrap().contains(" | "));

    // From a directory: the stub joins the ledgers, the group is held apart.
    let reg = Registry::load_dir(std::path::Path::new("tests/data/ledgers")).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()));
    assert_eq!(reg.ledgers.len(), 1);
    assert_eq!(reg.groups.len(), 1);
    assert_eq!(reg.ledgers[0].source, STUB_SOURCE);
    assert_eq!(reg.groups[0].source, GROUP_SOURCE);
    for c in Capability::ALL {
        assert_eq!(reg.list_with(c), "", "{c}: a stub declares none");
    }
    assert!(reg.strategy("eecv-CCAQA").is_some() && reg.strategy("v3-55916edcdf4a3345").is_some() && reg.strategy("eecv-NOPE").is_none());
}

/// `text` with the line `from` (unique) followed by `line`.
#[track_caller]
fn insert_after(text: &str, from: &str, line: &str) -> String {
    edit(text, from, &format!("{from}\n{line}"))
}

/// E2: the description's refusals, one case each, each naming the entry path and the line.
#[test]
fn description_refusals_name_the_line_and_field() {
    let t = STUB;
    let market = "market = { v = \"US\", label = \"INFERENCE\", src = \"S-CT\" }";
    let years = "years = { v = \"1994-95\", label = \"FACT\", src = \"S-MS, S-CT\" }";
    let summary = "summary = \"'94-95 Mustang 5.0 (SN95)\"";
    let cases: Vec<(String, &str, &str)> = vec![
        (edit(t, market, "market = { v = \"US\", label = \"MAYBE\", src = \"S-CT\" }"), "application.all.market.label", "FACT, INFERENCE, UNKNOWN or CONFLICT"),
        (edit(t, years, "years = { label = \"FACT\", src = \"S-MS, S-CT\" }"), "application.all.years", "needs a v"),
        (edit(t, years, "years = { v = \"1994-95\", label = \"FACT\" }"), "application.all.years.src", "needs a src"),
        (edit(t, years, "years = { v = \"1994-95\", label = \"FACT\", src = \"S-NOPE\" }"), "application.all.years.src", "not in [sources]"),
        (edit(t, "engine_code = { label = \"UNKNOWN\"", "engine_code = { v = \"Windsor\", label = \"UNKNOWN\""), "application.all.engine_code", "has no v"),
        (edit(t, market, "market = { v = \"US\", label = \"CONFLICT\", src = \"S-CT\" }"), "application.all.market.v", "'A [src] | B [src]'"),
        (edit(t, market, "market = { v = \"US\", label = \"INFERENCE\", src = \"S-CT\", unit = \"L\" }"), "application.all.market.unit", "unknown key"),
        (edit(t, market, "market = \"US\""), "application.all.market", "inline table"),
        (remove_key(t, "application.all", "vehicle"), "application.all.vehicle", "missing"),
        (remove_key(t, "application.all", "summary"), "application.all.summary", "missing"),
        (edit(t, market, "colour = { v = \"red\", label = \"FACT\", src = \"S-CT\" }"), "application.all.colour", "unknown key"),
        (insert_after(t, summary, "members = [\"eecanalyzer-nope\"]"), "application.all.members", "no member 'eecanalyzer-nope'"),
        (insert_after(t, summary, "members = [\"eecanalyzer-fcl0\", \"eecanalyzer-fcl0\"]"), "application.all.members", "listed twice"),
        (insert_after(t, summary, "members = []"), "application.all.members", "covers nothing"),
        (insert_after(t, summary, "engine = { v = \"Ford 302\", label = \"INFERENCE\", src = \"S-CT\" }"), "application.all.engine", "not an engine definition id"),
        (edit(t, "[features]", "[features]\nturbo = { v = \"no\", label = \"FACT\", src = \"S-CT\" }"), "features.turbo", "unknown key"),
        (edit(t, "family = \"EEC-IV\"", "family = \"EEC-VI\""), "catalogue.family", "\"EEC-IV\" or \"EEC-V\""),
        (edit(t, "row = 8", "row = 0"), "catalogue.row", "at least 1"),
        (edit(t, "section = \"sn95\"", "section = \"SN 95\""), "catalogue.section", "[a-z0-9]+"),
        (remove_key(t, "catalogue", "strategy_name"), "catalogue.strategy_name", "missing"),
        (edit(t, "capabilities = []", "capabilities = [\"phase\"]"), "identity.signature", "needs its code signature"),
        (edit(t, "catch              = \"FCL0\"", "catch              = \"FCL 0\""), "members.eecanalyzer-fcl0.catch", "ASCII letters and digits"),
    ];
    for (text, field, reason) in cases {
        let r = parse_stub(&text).expect_err(field);
        let p = r.problems.iter().find(|p| p.field == field).unwrap_or_else(|| panic!("{field}: {r}"));
        assert!(p.reason.starts_with("line ") && p.reason.contains(reason), "{field}: {}", p.reason);
    }
    // The catch code may be left out (a file name that is not a catch code).
    let no_catch = remove_key(&remove_key(t, "members.eecanalyzer-fcl0", "catch"), "members.eecanalyzer-fcl0", "field_labels");
    assert_eq!(parse_stub(&no_catch).unwrap_or_else(|r| panic!("{r}")).reference_member().catch, None);

    // Group files: no profile, no key, no identity calibration on a member.
    let g = GROUP;
    let group_cases: Vec<(String, &str, &str)> = vec![
        (format!("{g}\n[profile]\ncapabilities = []\n"), "profile", "EEC-V group file holds identity, members"),
        (format!("{g}\n[table.x]\naddr = \"0x9000\"\n"), "table", "EEC-V group file holds identity, members"),
        (edit(g, "group      = \"eecv-CCAQA\"", "key        = \"v3-55916edcdf4a3345\""), "identity.key", "unknown key"),
        (edit(g, "group      = \"eecv-CCAQA\"", "group      = \"eecv-CCAQB\""), "identity.group", "eecv-CCAQA"),
        (insert_after(g, "image  = \"public/eec-v/eecanalyzer/CCAQA/A4X2.BIN\"", "calibration = \"0123456789abcdef\""), "members.eecanalyzer-a4x2.calibration", "EEC-V V3"),
        (remove_key(g, "members.eecanalyzer-a4x2", "sha256"), "members.eecanalyzer-a4x2.sha256", "missing"),
    ];
    for (text, field, reason) in group_cases {
        let r = parse_group(&text).expect_err(field);
        let p = r.problems.iter().find(|p| p.field == field).unwrap_or_else(|| panic!("{field}: {r}"));
        assert!(p.reason.starts_with("line ") && p.reason.contains(reason), "{field}: {}", p.reason);
    }
    // A strategy ledger refuses the group form, and a group folder must be named after it.
    assert!(parse_stub(&edit(t, "key        = \"v3-55916edcdf4a3345\"", "group      = \"eecv-CBAZA\"")).unwrap_err().names("identity.group"));
    assert!(eec_emu::ledger::StrategyGroup::parse(GROUP, "x/CCAQB/group.toml").unwrap_err().names("identity.strategy"));
}

/// D1 of the ledger-beside-ROM plan (§4.2): a member's `image` is a path relative to the
/// ledger's own folder, with no `..` component and no leading `/`, in a ledger and a group file.
#[test]
fn member_image_is_relative_to_the_ledger_folder() {
    let t = text();
    let ok = "image              = \"roms/A9L.bin\"";
    for bad in ["../roms/A9L.bin", "roms/../A9L.bin", "/abs/A9L.bin", ""] {
        refused(&edit(t, ok, &format!("image              = \"{bad}\"")), "members.openeec-a9l.image", "relative to the ledger's folder");
    }
    let g = "image  = \"public/eec-v/eecanalyzer/CCAQA/A4X2.BIN\"";
    let e = parse_group(&edit(GROUP, g, "image  = \"../A4X2.BIN\"")).unwrap_err();
    assert!(e.problems.iter().any(|p| p.field.ends_with(".image") && p.reason.contains("relative to the ledger's folder")), "{e}");
}

/// A folder holding both a ledger and a group file, and two groups with one id, are refused by
/// `load_dir`, naming the files.
#[test]
fn load_dir_refuses_a_ledger_and_a_group_in_one_folder() {
    use eec_emu::ledger::Registry;
    let root = std::env::temp_dir().join(format!("eec-ledgers-groups-{}", std::process::id()));
    let dir = root.join("CCAQA");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("group.toml"), GROUP).unwrap();
    assert_eq!(Registry::load_dir(&root).unwrap_or_else(|e| panic!("{e:?}")).groups.len(), 1);
    std::fs::write(dir.join("ledger.toml"), STUB).unwrap();
    let e = Registry::load_dir(&root).unwrap_err();
    assert!(e.iter().any(|r| r.what.contains("CCAQA/group.toml") && r.names("file") && r.to_string().contains("not both")), "{e:?}");
    std::fs::remove_file(dir.join("ledger.toml")).unwrap();
    let other = root.join("CCAQB");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("group.toml"), GROUP.replace("CCAQA", "CCAQB").replace("eecv-CCAQB", "eecv-CCAQA")).unwrap();
    let e = Registry::load_dir(&root).unwrap_err();
    assert!(e.iter().any(|r| r.names("identity.group")), "{e:?}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// Flattens a response into `path = value` lines, for a golden file a diff can read.
fn flatten(prefix: &str, v: &eec_emu::session::Value, out: &mut Vec<String>) {
    use eec_emu::session::Value as V;
    match v {
        V::Map(m) if !m.is_empty() => m.iter().for_each(|(k, x)| flatten(&if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") }, x, out)),
        V::List(l) if !l.is_empty() => l.iter().enumerate().for_each(|(i, x)| flatten(&format!("{prefix}[{i}]"), x, out)),
        v => out.push(format!("{prefix} = {v:?}")),
    }
}

/// E3: the session `strategy` response for the stub fixture equals `tests/data/strategy-cbaza.txt`
/// (one `path = value` line per leaf). `EEC_WRITE_GOLDEN=1` rewrites it, for a deliberate change of
/// the response only.
#[test]
fn stub_ledger_matches_the_golden() {
    let reg = eec_emu::ledger::Registry::load_dir(std::path::Path::new("tests/data/ledgers")).unwrap_or_else(|e| panic!("{e:?}"));
    let s = eec_emu::session::Session::with_registry((reg).clone());
    let v = s.strategy_value("v3-55916edcdf4a3345").unwrap();
    let mut lines = Vec::new();
    flatten("", &v, &mut lines);
    let text = lines.join("\n") + "\n";
    let path = std::path::Path::new("tests/data/strategy-cbaza.txt");
    if std::env::var_os("EEC_WRITE_GOLDEN").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let want = std::fs::read_to_string(path).expect("tests/data/strategy-cbaza.txt (EEC_WRITE_GOLDEN=1 writes it)");
    assert_eq!(text, want);
}

// ------------------------------------------------------------------------ extends ledgers (U3)

const CHILD_SOURCE: &str = "/tmp/MyRoms/A9L-copy.ledger.toml";
const A9L_SHA: &str = "b65e5384964ca324555f58370af73debf23a559b7aa497fc13ebee00c9d7b42e";

/// An extends file of GUFB (§4.21) with one member, the A9L image copied as `A9L-copy.bin`.
fn child_text() -> String {
    format!(
        "schema = \"ledger/1\"

[identity]
extends = \"{}\"
label   = \"FACT\"
src     = \"the image's identity scheme 3 key equals the parent's (computed by eec-emu)\"

[members.a9l-copy]
image              = \"A9L-copy.bin\"
size               = 32768
sha256             = \"{A9L_SHA}\"
calibration        = \"74a5214be4686901\"
fingerprint        = \"ck@786a-resete15f86ff41b9fc5a\"
definition_checked = false
label              = \"FACT\"
src                = \"computed from the image by eec-emu\"
",
        common::gufb_key()
    )
}

fn parse_child(text: &str) -> Result<eec_emu::ledger::ExtendsFile, Refusal> {
    eec_emu::ledger::ExtendsFile::parse(text, CHILD_SOURCE)
}

/// U3: a child of GUFB with one new member merges into a ledger with GUFB's identity, names,
/// signature, definition and profile; its members are the child's then GUFB's (the reference
/// still GUFB's), `member_for` picks the child's member for an image both list, and the sources
/// and applications of both files are kept, each application naming its own file's members.
#[test]
fn extends_merges_identity_members_and_sources() {
    use eec_emu::ledger::{Origin, ParentState};
    let g = common::gufb();
    let s_ms = g.sources.iter().find(|(k, _)| k == "S-MS").expect("GUFB cites S-MS").1.clone();
    let text = format!(
        "{}\n[sources]\nS-MS = \"{s_ms}\"\nS-COPY = \"the copy's notes\"\n\n[application.copy]\nsummary = \"unknown\"\nvehicle = {{ label = \"UNKNOWN\", src = \"S-COPY\" }}\n",
        child_text()
    );
    let child = parse_child(&text).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((child.extends.as_str(), child.origin), (g.key.to_string().as_str(), Origin::Beside));
    let l = StrategyLedger::with_parent(&child, g).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((l.key, l.strategy.as_str(), l.name.as_deref(), l.short_name.as_str()), (g.key, "GUFB", g.name.as_deref(), "A9L"));
    assert_eq!(l.signature, g.signature);
    assert_eq!(l.profile, g.profile);
    assert_eq!(l.definition, g.definition);
    assert_eq!(l.identity, g.identity, "the identity's label and src are the parent's");
    assert_eq!((l.source.as_str(), l.origin), (CHILD_SOURCE, Origin::Beside));
    let ext = l.extends.as_ref().expect("an extends ledger");
    assert_eq!((ext.key.as_str(), &ext.parent), (g.key.to_string().as_str(), &ParentState::Found(g.source.clone())));
    let ids: Vec<&str> = l.members.iter().map(|m| m.id.as_str()).collect();
    let want: Vec<&str> = std::iter::once("a9l-copy").chain(g.members.iter().map(|m| m.id.as_str())).collect();
    assert_eq!(ids, want);
    assert_eq!(l.reference_member().id, g.reference_member().id, "the reference is still the parent's");
    let a9l = common::a9l_image().unwrap_or_else(|| A9L_SHA.as_bytes().to_vec());
    if a9l.len() == 32768 {
        assert_eq!(l.member_for(&a9l, "74a5214be4686901").map(|m| m.id.as_str()), Some("a9l-copy"), "the child's member comes first");
        assert_eq!(g.member_for(&a9l, "74a5214be4686901").map(|m| m.id.as_str()), Some("openeec-a9l"));
    }
    // Sources: the parent's, then the child's new token; a repeated token with the same text once.
    assert_eq!(l.sources.len(), g.sources.len() + 1);
    assert_eq!(l.sources.last().map(|(k, _)| k.as_str()), Some("S-COPY"));
    // Applications: the parent's, then the child's, each naming its own file's members.
    let apps: Vec<(&str, Vec<String>)> = l.description.applications.iter().map(|a| (a.id.as_str(), a.members.clone().unwrap())).collect();
    let gufb_ids: Vec<String> = g.members.iter().map(|m| m.id.clone()).collect();
    assert_eq!(apps, [("all", gufb_ids), ("copy", vec!["a9l-copy".to_string()])]);
    assert_eq!((&l.description.features, &l.description.catalogue), (&g.description.features, &g.description.catalogue));
    // The file is the child's; the entries' tree is the parent's.
    assert_eq!(l.file_value(), eec_emu::ledger::tree_value(&child.tree));
    assert_eq!(l.tree.entries.len(), g.tree.entries.len());
    assert_eq!(eec_emu::ledger::extends_of(&text), Some(g.key.to_string()));
    assert_eq!(eec_emu::ledger::extends_of(common::gufb_text()), None);
}

/// U3: an extends file holds identity (`extends`, label, src), members, sources and
/// applications only; every other section and identity key is the parent's, each refused with
/// its line and field.
#[test]
fn extends_refuses_every_other_section() {
    let base = child_text();
    let sections = [
        "features", "catalogue", "axis", "table", "function", "scalar", "flag", "ram", "relation", "signals", "profile", "readings", "self_test", "bench", "plant", "phase", "dcl",
    ];
    for sec in sections {
        let text = format!("{base}\n[{sec}]\nx = 1\n");
        let line = text.lines().position(|l| l == format!("[{sec}]")).unwrap() + 1;
        let r = parse_child(&text).expect_err(sec);
        let p = r.problems.iter().find(|p| p.field == sec).unwrap_or_else(|| panic!("{sec}: {r}"));
        assert_eq!(p.reason, format!("line {line}: an extends ledger takes [{sec}] from its parent"), "{sec}");
    }
    let key = common::gufb_key().to_string();
    for (k, v) in [("key", key.as_str()), ("strategy", "GUFB"), ("name", "x"), ("short_name", "A9L"), ("signature", "code.sig"), ("reference", "a9l-copy"), ("group", "eecv-X")] {
        let text = base.replacen("label   = \"FACT\"", &format!("{k} = \"{v}\"\nlabel   = \"FACT\""), 1);
        let r = parse_child(&text).expect_err(k);
        let p = r.problems.iter().find(|p| p.field == format!("identity.{k}")).unwrap_or_else(|| panic!("{k}: {r}"));
        assert_eq!(p.reason, format!("line 5: an extends ledger takes its identity from {key}"), "{k}");
        assert_eq!(r.problems.len(), 1, "{k}: one problem, not an unknown key too: {r}");
    }
    // The extends value itself: a key of this scheme or an EEC-V group id.
    for (v, reason) in [("v2-2c550ab8f545f046", "scheme 2"), ("GUFB", "not \"GUFB\""), ("eecv-", "not an EEC-V group id")] {
        let r = parse_child(&base.replacen(&key, v, 1)).expect_err(v);
        assert!(r.problems.iter().any(|p| p.field == "identity.extends" && p.reason.contains(reason)), "{v}: {r}");
    }
    // A member needs the §4.2 keys, and an application names only this file's members.
    let r = parse_child(&remove_key(&base, "members.a9l-copy", "fingerprint")).unwrap_err();
    assert!(r.names("members.a9l-copy.fingerprint"), "{r}");
    let r = parse_child(&format!("{base}\n[application.x]\nmembers = [\"openeec-a9l\"]\nsummary = \"x\"\nvehicle = {{ label = \"UNKNOWN\" }}\n")).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "application.x.members" && p.reason.contains("no member 'openeec-a9l'")), "{r}");
    let r = parse_child(&remove_section(&base, "members.a9l-copy")).unwrap_err();
    assert!(r.names("members"), "{r}");
    // Read as a ledger, an extends file is refused with one problem.
    let r = StrategyLedger::parse_with(&base, CHILD_SOURCE, &[], eec_emu::ledger::Where::Beside).unwrap_err();
    assert_eq!(r.problems.len(), 1, "{r}");
    assert!(r.names("identity.extends") && r.to_string().contains("merged with its parent"), "{r}");
}

/// U3: a merge is refused when a member id is the parent's, when the parent extends a ledger
/// itself (one level), when the parent is not the one named, when the kinds differ (a key needs
/// a ledger, a group id a group), and when a source token has another text or an application id
/// is the parent's.
#[test]
fn extends_refuses_member_id_collision_and_chains_and_kind_mismatch() {
    use eec_emu::ledger::StrategyGroup;
    let g = common::gufb();
    let base = child_text();
    let refused = |text: &str, field: &str, reason: &str| {
        let child = parse_child(text).unwrap_or_else(|r| panic!("{r}"));
        let r = StrategyLedger::with_parent(&child, g).expect_err(field);
        assert!(r.what.contains(CHILD_SOURCE), "{r}");
        assert!(r.problems.iter().any(|p| p.field == field && p.reason.starts_with("line ") && p.reason.contains(reason)), "{field} / {reason}: {r}");
    };
    refused(&base.replace("[members.a9l-copy]", "[members.openeec-a9l]"), "members.openeec-a9l", &format!("'openeec-a9l' is also a member of {}", g.source));
    refused(&format!("{base}\n[sources]\nS-MS = \"another text\"\n"), "sources.S-MS", "with another text");
    refused(&format!("{base}\n[application.all]\nsummary = \"x\"\nvehicle = {{ label = \"UNKNOWN\" }}\n"), "application.all", "is also in");
    refused(&base.replace(&g.key.to_string(), "v3-00000000000000c1"), "identity.extends", "extends names v3-00000000000000c1");
    // A chain: the merged ledger cannot be a parent.
    let merged = StrategyLedger::with_parent(&parse_child(&base).unwrap(), g).unwrap();
    let second = parse_child(&base.replace("a9l-copy", "a9l-copy2")).unwrap();
    let r = StrategyLedger::with_parent(&second, &merged).unwrap_err();
    assert!(r.problems.iter().any(|p| p.reason.contains(&format!("extends is one level: {CHILD_SOURCE} extends {}", g.key))), "{r}");
    // Kinds: a strategy key with a group parent, a group id with a ledger parent.
    let group = StrategyGroup::parse(GROUP, GROUP_SOURCE).unwrap();
    let r = StrategyGroup::with_parent(&parse_child(&base).unwrap(), &group).unwrap_err();
    assert!(r.names("identity.extends") && r.to_string().contains(&format!("needs a ledger, and {GROUP_SOURCE} is a group file")), "{r}");
    let gchild = parse_child(&group_child_text()).unwrap_or_else(|r| panic!("{r}"));
    let r = StrategyLedger::with_parent(&gchild, g).unwrap_err();
    assert!(r.names("identity.extends") && r.to_string().contains(&format!("eecv-CCAQA needs a group file, and {} is a ledger", g.source)), "{r}");
}

/// U3 (D12): with no parent found, the child becomes an orphan: the key from `extends`, the
/// key's first 8 hex digits as its names, the child's members, no signature, definition,
/// profile or capability, and `parent` Missing.
#[test]
fn extends_orphan_has_no_profile() {
    use eec_emu::ledger::{ParentState, Registry, StrategyGroup};
    let child = parse_child(&child_text()).unwrap();
    let o = StrategyLedger::orphan(&child).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(o.key, common::gufb_key());
    assert_eq!((o.strategy.as_str(), o.short_name.as_str(), o.name.as_deref()), ("2c550ab8", "2c550ab8", None));
    assert_eq!(o.members.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a9l-copy"]);
    assert_eq!(o.reference_member().id, "a9l-copy");
    assert!(o.signature.is_none() && o.definition.is_none() && o.profile.capabilities.is_empty());
    assert!(o.profile.engine.is_none() && o.profile.bench.is_none() && o.profile.dashboard.is_none() && o.profile.dcl.is_none());
    assert!(o.functions.is_empty() && o.tables.is_empty() && o.description.features.is_empty() && o.description.catalogue.is_none());
    assert_eq!(o.extends.as_ref().map(|e| &e.parent), Some(&ParentState::Missing));
    assert_eq!(o.file_value(), eec_emu::ledger::tree_value(&child.tree));
    let reg = Registry::from_ledgers(vec![o]);
    for c in Capability::ALL {
        assert_eq!(reg.list_with(c), "", "{c}");
    }
    // A group-style child's orphan is a group; each kind refuses the other's orphan.
    let gchild = parse_child(&group_child_text()).unwrap();
    let go = StrategyGroup::orphan(&gchild).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((go.group.as_str(), go.strategy.as_str(), go.short_name.as_str(), go.members.len()), ("eecv-CCAQA", "CCAQA", "CCAQA", 1));
    assert!(go.description.features.is_empty() && go.description.catalogue.is_none());
    assert!(StrategyLedger::orphan(&gchild).is_err() && StrategyGroup::orphan(&child).is_err());
}

/// A group-style extends file (§4.21, §14.8 members) of the CCAQA fixture, with one new member.
fn group_child_text() -> String {
    "schema = \"ledger/1\"

[identity]
extends = \"eecv-CCAQA\"
label   = \"FACT\"
src     = \"the image's code banks equal the group's (computed by eec-emu)\"

[members.new-cal]
image  = \"NEW.BIN\"
size   = 114688
sha256 = \"0000000000000000000000000000000000000000000000000000000000000001\"
label  = \"FACT\"
src    = \"computed from the image by eec-emu\"
"
    .to_string()
}

/// U3: a group-style child of the CCAQA fixture adds a member before the group's; the group id,
/// names, features and catalogue are the group's; a §4.2 identity key on a group member is
/// refused as in a group file.
#[test]
fn extends_group_child_adds_a_member() {
    use eec_emu::ledger::{Origin, ParentState, StrategyGroup, StrategyRef};
    let group = StrategyGroup::parse(GROUP, GROUP_SOURCE).unwrap();
    assert!(group.extends.is_none() && group.origin == Origin::Library);
    let child = parse_child(&group_child_text()).unwrap_or_else(|r| panic!("{r}"));
    let m = StrategyGroup::with_parent(&child, &group).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!((m.group.as_str(), m.strategy.as_str(), m.short_name.as_str()), ("eecv-CCAQA", "CCAQA", "CCAQA"));
    assert_eq!(m.members.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["new-cal", "eecanalyzer-a4x2", "eecanalyzer-vml0"]);
    assert_eq!((&m.description.features, &m.description.catalogue), (&group.description.features, &group.description.catalogue));
    assert_eq!((m.source.as_str(), m.origin), (CHILD_SOURCE, Origin::Beside));
    assert_eq!(m.extends.as_ref().map(|e| &e.parent), Some(&ParentState::Found(GROUP_SOURCE.into())));
    assert_eq!(m.description.applications[0].members.as_deref(), Some(&["eecanalyzer-a4x2".to_string(), "eecanalyzer-vml0".to_string()][..]), "the group's application names the group's members");
    assert_eq!(StrategyRef::Group(&m).origin(), Origin::Beside);
    assert_eq!(StrategyRef::Group(&m).member_ids().len(), 3);
    let r = parse_child(&group_child_text().replace("image  = \"NEW.BIN\"", "image  = \"NEW.BIN\"\ncalibration = \"0123456789abcdef\"")).unwrap_err();
    assert!(r.problems.iter().any(|p| p.field == "members.new-cal.calibration" && p.reason.contains("EEC-V V3")), "{r}");
}

/// U3: the `ledger` response gains `extends` (`{ key, parent_source }`, after `origin`) only for
/// an extends ledger; GUFB's keys are unchanged. Its `file` is the child's.
#[test]
fn extends_json_only_when_extending() {
    use eec_emu::ledger::Registry;
    use eec_emu::session::{Command, Session, Value};
    let g = common::gufb();
    let keys = |v: &Value| -> Vec<String> {
        let Value::Map(m) = v else { panic!("{v:?}") };
        m.iter().map(|(k, _)| k.clone()).collect()
    };
    assert!(g.summary_value().get("extends").is_none());
    let merged = StrategyLedger::with_parent(&parse_child(&child_text()).unwrap(), g).unwrap();
    let x = merged.summary_value();
    let Some(Value::Map(e)) = x.get("extends") else { panic!("{x:?}") };
    assert_eq!(e, &vec![("key".to_string(), Value::Str(g.key.to_string())), ("parent_source".to_string(), Value::Str(g.source.clone()))]);
    let o = StrategyLedger::orphan(&parse_child(&child_text()).unwrap()).unwrap();
    assert_eq!(o.summary_value().get("extends").and_then(|e| e.get("parent_source")), Some(&Value::Null));
    let Some(rom) = common::a9l_image() else { return };
    let mut s = common::session();
    s.execute(Command::Load { path: "A9L.bin".into(), image: rom.clone(), layout: None }).unwrap();
    let plain = s.ledger_value().unwrap();
    assert_eq!(keys(&plain), ["key", "strategy", "short_name", "source", "origin", "match", "related", "member", "capabilities", "conflicts", "file"]);
    let mut s = Session::with_registry((Registry::from_ledgers(vec![merged])).clone());
    s.execute(Command::Load { path: "A9L-copy.bin".into(), image: rom, layout: None }).unwrap();
    let v = s.ledger_value().unwrap();
    assert_eq!(keys(&v), ["key", "strategy", "short_name", "source", "origin", "extends", "match", "related", "member", "capabilities", "conflicts", "file"]);
    assert_eq!(v.get("member"), Some(&Value::Str("a9l-copy".into())));
    assert_eq!(v.get("source"), Some(&Value::Str(CHILD_SOURCE.into())));
    assert_eq!(v.get("capabilities"), plain.get("capabilities"), "the parent's profile");
    let Some(Value::Map(file)) = v.get("file") else { panic!() };
    assert_eq!(file.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["schema", "identity", "members"], "the child's own file");
}

/// D11: an extends file in a library folder, as `<folder>/ledger.toml` or `group.toml`, is
/// refused by both loaders with one problem: it lives beside its ROM.
#[test]
fn extends_file_in_a_library_folder_is_refused() {
    use eec_emu::ledger::Registry;
    let root = std::env::temp_dir().join(format!("eec-ledgers-extends-{}", std::process::id()));
    for (folder, file, text) in [("GUFB", "ledger.toml", child_text()), ("CCAQA", "group.toml", group_child_text())] {
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(folder)).unwrap();
        std::fs::write(root.join(folder).join(file), &text).unwrap();
        let e = Registry::load_dir(&root).unwrap_err();
        assert_eq!(e.len(), 1, "{e:?}");
        assert_eq!(e[0].problems.len(), 1, "{e:?}");
        assert!(e[0].what.contains(&format!("{folder}/{file}")) && e[0].names("identity.extends") && e[0].to_string().contains("an extends ledger lives beside its ROM"), "{e:?}");
        let (reg, bad) = Registry::scan_dirs(std::slice::from_ref(&root));
        assert!(reg.ledgers.is_empty() && reg.groups.is_empty());
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].to_string().contains("an extends ledger lives beside its ROM"), "{bad:?}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// V2d (D6): `[machine] states_per_second` is read, with its label and source, and checked.
#[test]
fn machine_states_per_second_is_read() {
    let t = format!("{}\n[machine]\nstates_per_second = {{ v = 6000000, label = \"FACT\", src = \"io-timing.md §1.3\" }}\n", text());
    let l = parse(&t).expect("loads");
    assert_eq!(l.machine.states_per_second, Some(6_000_000));
    let bad = format!("{}\n[machine]\nstates_per_second = {{ v = 600, label = \"FACT\", src = \"x\" }}\n", text());
    refused(&bad, "machine.states_per_second", "600 is outside 1000000-10000000");
    // Every crystal ledger D6 lists carries it, and the library's machine is applied at load.
    let lib = eec_emu::ledger::Registry::load_dir(&common::corpus()).unwrap_or_else(|r| panic!("{r:?}"));
    for (strategy, sps) in [("CZAW0-8c36ca25", 6_000_000), ("CZAJL", 6_000_000), ("CBAZ0-0435285a", 6_000_000), ("T23B", 4_000_000), ("P3MA", 6_000_000), ("CZAW0-e708e5b1", 0)] {
        let l = lib.ledgers.iter().find(|l| l.strategy == strategy).unwrap_or_else(|| panic!("{strategy}"));
        assert_eq!(l.machine.states_per_second.unwrap_or(0), sps, "{strategy}");
    }
}


/// V2d (C4): `word_direct_a0` sets the 8065's odd word-direct rule; P3MA's ledger says
/// "ignored" (the P3M module's logs).
#[test]
fn word_direct_a0_from_the_ledger() {
    use eec_emu::bus65::WordDirectA0;
    let t = format!("{}\n[machine]\nword_direct_a0 = {{ v = \"ignored\", label = \"INFERENCE\", src = \"x\" }}\n", text());
    assert_eq!(parse(&t).expect("loads").machine.word_direct_a0, Some(WordDirectA0::IgnoredEvenBank));
    let bad = format!("{}\n[machine]\nword_direct_a0 = {{ v = \"even\", label = \"FACT\", src = \"x\" }}\n", text());
    refused(&bad, "machine.word_direct_a0", "word_direct_a0 is \"odd_bank\" or \"ignored\"");
    let lib = eec_emu::ledger::Registry::load_dir(&common::corpus()).unwrap_or_else(|r| panic!("{r:?}"));
    let p3ma = lib.ledgers.iter().find(|l| l.strategy == "P3MA").expect("P3MA");
    assert_eq!(p3ma.machine.word_direct_a0, Some(WordDirectA0::IgnoredEvenBank));
}


/// EEC-V T1 (V3a): tables, curves, scalars and flags take a bank (`1:0x2132`); a RAM entry is
/// in common RAM and takes none.
#[test]
fn ledger_accepts_banked_addresses() {
    let t = edit(text(), "[table.spark_base]\naddr      = \"0x9574\"", "[table.spark_base]\naddr      = \"1:0x9574\"");
    let t = edit(&t, "[scalar.ol_time]\nname      = \"Ol_time\"\naddr      = \"0x9AA0\"", "[scalar.ol_time]\nname      = \"Ol_time\"\naddr      = \"1:0x9AA0\"");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    let def = l.definition.as_ref().unwrap();
    let table = def.tables.iter().find(|x| x.addr == 0x9574).unwrap();
    assert_eq!(table.at(), eec_emu::addr::Addr::banked(1, 0x9574));
    let s = l.scalar("ol_time").unwrap();
    assert_eq!(s.at(), Some(eec_emu::addr::Addr::banked(1, 0x9AA0)));
    // The unbanked entries are unchanged.
    assert!(def.tables.iter().filter(|x| x.addr != 0x9574).all(|x| x.bank.is_none()));
    // A bank above 15 is refused with the address rule.
    let bad = edit(text(), "[table.spark_base]\naddr      = \"0x9574\"", "[table.spark_base]\naddr      = \"16:0x9574\"");
    let r = parse(&bad).unwrap_err();
    assert!(r.to_string().contains("bad bank"), "{r}");
}

/// A banked table reads its own bank: on XDT2 (banks 8 and 1), a table at 1:0x3000 reads bank
/// 1's bytes, not the boot bank's at the same address.
#[test]
fn banked_scalar_reads_its_bank() {
    let Some(rom) = common::required("CQAB1/roms/XDT2.BIN") else { return };
    let cpu = eec_emu::machine_with_rom(&rom).unwrap();
    let t = edit(text(), "[table.spark_base]\naddr      = \"0x9574\"", "[table.spark_base]\naddr      = \"1:0x3000\"");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    let table = l.definition.as_ref().unwrap().tables.iter().find(|x| x.bank == Some(1)).unwrap().clone();
    let n = table.nrows() * table.ncols();
    let want: Vec<f64> = (0..n).map(|i| cpu.bus.rom65(1, 0x3000 + i as u16) as f64 * table.scale).collect();
    let boot: Vec<f64> = (0..n).map(|i| cpu.bus.mem[0x3000 + i] as f64 * table.scale).collect();
    assert_eq!(table.read(&cpu.bus), want);
    assert_ne!(want, boot, "bank 1 and the boot bank differ there");
}

/// Since the RUTH engine profile (EEC-V): the bench's BP wave and OCC are optional, each as a
/// group; an engine may leave out VSS, BP, EVR, VCAL, VPWR and EVP; and a sensor may be a channel
/// of an 8065's external converter (`ext:`), which the plant drives as the converter's word.
#[test]
fn bench_bp_and_occ_are_optional() {
    use eec_emu::ledger::{AnalogIn, Pin};
    let mut t = text().to_string();
    for key in ["bp", "bp_half_period_states", "occ", "occ_outputs", "occ_base_counts", "occ_step_counts"] {
        t = remove_key(&t, "bench", key);
    }
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    let b = l.profile.bench.as_ref().unwrap();
    assert_eq!((b.bp, b.occ.is_none()), (None, true));
    // The engine without the 8061 inputs: drop them from the signals, driven lists and inputs.
    for s in ["vss", "bp", "evr", "vcal", "vpwr", "evp"] {
        t = remove_key(&t, "signals", s);
    }
    t = edit(&t, "driven_hsi     = { v = [\"pip\", \"bp\", \"vss\", \"idm\"]", "driven_hsi     = { v = [\"pip\", \"idm\"]");
    t = edit(&t, "driven_ad      = { v = [\"tar\", \"vcal\", \"vpwr\", \"occ\", \"sccs\", \"ego2\", \"maf\", \"tp\", \"ect\", \"act\", \"nds\", \"ego1\", \"evp\"]", "driven_ad      = { v = [\"tar\", \"sccs\", \"ego2\", \"maf\", \"tp\", \"ect\", \"act\", \"nds\", \"ego1\"]");
    for key in ["vcal_counts", "vpwr_volts_per_count", "maf_vcal_ratio"] {
        t = remove_key(&t, "plant.inputs", key);
    }
    t = edit(&t, "koeo_ad_counts        = { v = [[\"tp\", 176], [\"nds\", 704], [\"evp\", 96]]", "koeo_ad_counts        = { v = [[\"tp\", 176], [\"nds\", 704]]");
    // And the MAF on converter channel 1, as RUTH's.
    t = edit(&t, "maf      = { pin = \"ad:6\"", "maf      = { pin = \"ext:1\"");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r}"));
    let e = l.profile.engine.as_ref().unwrap();
    assert_eq!((e.vss_hsi, e.bp_hsi, e.evr), (None, None, None));
    assert_eq!((e.ad.vcal, e.ad.vpwr, e.ad.evp, e.ad.maf), (None, None, None, AnalogIn::Ext(1)));
    assert_eq!((e.driven_ad & 1 << 6, e.driven_ext), (0, 1 << 1));
    assert_eq!((e.inputs.vcal_counts, e.inputs.vpwr_volts_per_count, e.inputs.maf_vcal_ratio), (None, None, None));
    // With no VCAL the MAF counts are the curve's X itself, up to the converter's word.
    assert_eq!(e.maf_counts(0.0), e.inputs.maf_zero_flow_counts);
    assert!(Pin::parse("ext:31").is_ok() && Pin::parse("ext:32").is_err());
}

/// Format F1 (boost plan B2): `[plant] boost_solenoid` names the signal that drives the boost
/// solenoid, on an lso, hso or dco pin; another pin space, or no such signal, is refused.
#[test]
fn boost_solenoid_names_an_lso_hso_or_dco_signal() {
    use eec_emu::ledger::Pin;
    const PIPS: &str = "pips_per_rev   = { v = 4,";
    let with = |sig: &str| edit(text(), PIPS, &format!("boost_solenoid = {{ v = \"{sig}\", label = \"INFERENCE\", src = \"test\" }}\n{PIPS}"));
    let e = parse(&with("sto")).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!(e.boost_solenoid, Some(Pin::Lso(5)));
    let e = parse(&with("spout")).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap();
    assert_eq!(e.boost_solenoid, Some(Pin::Hso(5)));
    for bad in ["tp", "nosuch"] {
        refused(&with(bad), "capability.engine", "plant.boost_solenoid naming a signal on an lso, hso or dco pin");
    }
    assert_eq!(parse(text()).unwrap().profile.engine.unwrap().boost_solenoid, None);
}

/// Format F2 (boost plan B4): `[plant] map_input` names the signal of a frequency MAP sensor on an
/// HSI pin the plant drives (`driven_hsi`), and needs a function with role `map.curve`; a signal
/// on another pin space, an HSI pin the plant does not drive, or no such curve is refused. (The
/// accepted form is ANTI's, tests/engine_anti.rs anti_map_input_reads_back_through_its_curve.)
#[test]
fn map_input_names_a_driven_hsi_signal_and_needs_its_curve() {
    const PIPS: &str = "pips_per_rev   = { v = 4,";
    let with = |sig: &str| edit(text(), PIPS, &format!("map_input = {{ v = \"{sig}\", label = \"INFERENCE\", src = \"test\" }}\n{PIPS}"));
    refused(&with("sto"), "capability.engine", "plant.map_input naming a signal on an hsi pin");
    refused(&with("ki"), "capability.engine", "plant.map_input's signal in plant.driven_hsi");
    refused(&with("bp"), "capability.engine", "a function with role map.curve and its reference");
    assert!(parse(text()).unwrap().profile.engine.unwrap().map.is_none());
}

/// Format F3 (boost plan B4): `[readings] map` and `boost_duty` are optional (GUFB names
/// neither), and each must name a number in its unit: inHg for the module's manifold pressure, %
/// for its solenoid duty.
#[test]
fn readings_map_and_boost_duty_are_optional_numbers() {
    const LUG: &str = "lugtmr       = \"ram.";
    let d = parse(text()).unwrap().profile.dashboard.unwrap();
    assert_eq!((d.map.is_none(), d.boost_duty.is_none()), (true, true));
    for (role, unit) in [("map", "inHg"), ("boost_duty", "%")] {
        // vbat is a number in V: the wrong unit for either.
        let t = edit(text(), LUG, &format!("{role} = \"ram.vbat\"\n{LUG}"));
        refused(&t, "capability.dashboard", &format!("readings.{role} to name a number with unit {unit:?}"));
    }
}

/// `[readings] gear_ratios` (with `gear_ratio_unset`), `ratio_factor` and `ratio_factor_kept`:
/// what a strategy learns of its automatic's ratios, read with or without the dashboard. GUFB
/// declares none; each line's wrong forms are refused at its line.
#[test]
fn readings_ratio_learning_loads_and_refuses() {
    const LUG: &str = "lugtmr       = \"ram.";
    assert!(parse(text()).unwrap().profile.ratio_learning.is_none());
    let with = |lines: &str| edit(text(), LUG, &format!("{lines}\n{LUG}"));
    let unset = "gear_ratio_unset = { v = 0, label = \"FACT\", src = \"x\" }";
    let ok = with(&format!("gear_ratios = [\"ram.rpmx4\", \"ram.lugtmr\"]\n{unset}\nratio_factor = \"ram.load\"\nratio_factor_kept = \"ram.cranking\""));
    let l = parse(&ok).unwrap_or_else(|r| panic!("{r}")).profile.ratio_learning.unwrap();
    assert_eq!((l.gears.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), l.unset), (vec!["rpmx4", "lugtmr"], 0));
    assert_eq!((l.factor.unwrap().id.as_str(), l.kept.unwrap().id.as_str()), ("load", "cranking"));
    refused(&with(&format!("gear_ratios = [\"ram.cranking\"]\n{unset}")), "readings.gear_ratios", "is not a word or byte value");
    refused(&with(&format!("gear_ratios = \"ram.rpmx4\"\n{unset}")), "readings.gear_ratios", "one per forward gear");
    refused(&with("gear_ratios = [\"ram.rpmx4\"]"), "readings.gear_ratio_unset", "with gear_ratios");
    refused(&with(&format!("gear_ratios = [\"ram.rpmx4\"]\n{unset}\nratio_factor = \"ram.cranking\"")), "readings.ratio_factor", "names a number entry");
    refused(&with(&format!("gear_ratios = [\"ram.rpmx4\"]\n{unset}\nratio_factor_kept = \"ram.load\"")), "readings.ratio_factor_kept", "names a bit or flag entry");
    refused(&with("ratio_factor = \"ram.load\""), "readings.ratio_factor", "only with readings.gear_ratios");
}

/// `[self_test] koer_switches`: the driver's controls the engine-running self-test wants worked,
/// each once and each one `[plant.inputs] switches` maps to an input (GUFB maps none, so even
/// the brake is refused there; EXIT's three load in the catalogue).
#[test]
fn koer_switches_name_mapped_controls_once() {
    assert!(parse(text()).unwrap().profile.koer_switches.is_empty());
    let with = |v: &str| edit(text(), "[self_test]\n", &format!("[self_test]\nkoer_switches = {{ v = {v}, label = \"FACT\", src = \"x\" }}\n"));
    refused(&with("[\"brake\"]"), "self_test.koer_switches", "brake: [plant.inputs] switches maps no input to it");
    refused(&with("[\"brake\", \"brake\"]"), "self_test.koer_switches", "each once");
    refused(&with("[\"horn\"]"), "self_test.koer_switches", "od_cancel");
    refused(&with("[]"), "self_test.koer_switches", "each once");
}

/// V4a: `[machine]` takes the expander model, a window map and route (b)'s held writes, each
/// with its label and source; the map replaces the default, the writes go through `[ram]`
/// entries, and each key's bad forms are refused.
#[test]
fn machine_keys_load() {
    use eec_emu::bus65::{LsiModel, WindowKind};
    use eec_emu::ledger::PatsTarget;
    // GUFB's text as an EEC-V strategy's: lsi_model and mmio are an 8065's keys.
    let eecv = edit(text(), "family = \"EEC-IV\"", "family = \"EEC-V\"");
    let with = |body: &str| format!("{eecv}\n[machine]\n{body}\n");
    refused(&format!("{}\n[machine]\nlsi_model = {{ v = \"echo\", label = \"FACT\", src = \"x\" }}\n", text()), "machine.lsi_model", "is an 8065's, and the catalogue gives this strategy as EEC-IV");
    let ok = with(concat!(
        "lsi_model  = { v = \"fixed:FF,00,00,7F\", label = \"INFERENCE\", src = \"x\" }\n",
        "mmio       = { v = [\"0x0C00..0x0C9F device\", \"0x0C80..0x0C80 device\", \"0x0F40..0x0F7F duce_hlos\"], label = \"FACT\", src = \"x\" }\n",
    ));
    refused(&ok, "machine.mmio", "overlaps");
    let ok = with(concat!(
        "lsi_model  = { v = \"fixed:FF,00,00,7F\", label = \"INFERENCE\", src = \"x\" }\n",
        "mmio       = { v = [\"0x0C00..0x0C7F device\", \"0x0C80..0x0C9F device=0x08\", \"0x0F40..0x0F7F duce_hlos\", \"0x1F00 device\"], label = \"FACT\", src = \"x\" }\n",
        "pats_state = { v = [\"ram.cranking=0\", \"ram.ect=0x80\"], label = \"INFERENCE\", src = \"x\" }\n",
    ));
    let l = parse(&ok).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(l.machine.lsi_model, Some(LsiModel::Fixed([0xFF, 0, 0, 0x7F])));
    // Automatics T2: a select register keys a device word's channels; both in a device window.
    let sel = with("device_select = { v = [\"0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB\"], label = \"FACT\", src = \"x\" }");
    let d = &parse(&sel).unwrap_or_else(|r| panic!("{r:?}")).machine.device_select;
    // A selected word's channel is one of the select's codes (three here: 0-2).
    let pin = |p: &str| edit(&sel, ISC_SIGNAL, &format!("ss1      = {{ pin = \"{p}\", label = \"FACT\", src = \"x\" }}\n{ISC_SIGNAL}"));
    parse(&pin("dev:0x0C82.2.0")).unwrap_or_else(|r| panic!("{r:?}"));
    refused(&pin("dev:0x0C82.3.0"), "signal.ss1.pin", "device_select gives 0x0C82 3 channels");
    assert_eq!(d.iter().map(|d| (d.data, d.select, d.codes.clone())).collect::<Vec<_>>(), [(0x0C82, 0x0C8B, vec![0xFE, 0xFD, 0xFB])]);
    refused(&format!("{}\n[machine]\ndevice_select = {{ v = [\"0x0C82 select 0x0C8B codes 0xFE\"], label = \"FACT\", src = \"x\" }}\n", text()), "machine.device_select", "is an 8065's");
    // Automatics T3: captures, and a capture pin must name one.
    let cap = with("captures = { v = [\"0x0C2C periods 1 count_hz 900900\", \"0x0C18 periods 2 count_hz 900900 bits 24\"], label = \"INFERENCE\", src = \"x\" }");
    let c = &parse(&cap).unwrap_or_else(|r| panic!("{r:?}")).machine.captures;
    assert_eq!(c.iter().map(|c| (c.base, c.periods, c.bits, c.count_hz)).collect::<Vec<_>>(), [(0x0C2C, 1, 24, 900_900), (0x0C18, 2, 24, 900_900)]);
    let oss = |pin: &str| edit(&cap, ISC_SIGNAL, &format!("oss      = {{ pin = \"{pin}\", label = \"FACT\", src = \"x\" }}\n{ISC_SIGNAL}"));
    refused(&oss("cap:0x0C30"), "signal.oss.pin", "cap:0x0C30 names no [machine] captures entry");
    parse(&oss("cap:0x0C2C")).unwrap_or_else(|r| panic!("{r:?}"));
    let map = l.machine.mmio.as_ref().expect("mmio");
    assert_eq!(map.windows().len(), 4);
    assert_eq!(map.at(0x0C90).map(|w| (w.kind, w.fill)), Some((WindowKind::Device, 0x08)));
    assert_eq!(map.at(0x0F00), None, "the map replaces the default: no companion");
    assert!(map.has_duce_hlos() && l.machine.has_duce_hlos());
    assert_eq!(l.machine.pats_state.iter().map(|w| w.at).collect::<Vec<_>>(), [PatsTarget::Bit { addr: 0x00A1, bit: 7, set: false }, PatsTarget::Byte { addr: 0x00B0, v: 0x80 }]);
    // GUFB itself has none of them: the defaults.
    let g = parse(text()).unwrap();
    assert_eq!((g.machine.lsi_model, g.machine.mmio.is_none(), g.machine.pats_state.len()), (None, true, 0));
    for (body, field, reason) in [
        ("lsi_model = { v = \"wiggle\", label = \"FACT\", src = \"x\" }", "machine.lsi_model", "lsi model must be loopback, echo or fixed"),
        ("mmio = { v = [\"0x0300..0x03FF device\"], label = \"FACT\", src = \"x\" }", "machine.mmio", "is outside 0x0400..0x1FFF"),
        ("mmio = { v = [\"0x0E00..0x0E3F companion\"], label = \"FACT\", src = \"x\" }", "machine.mmio", "its registers are at 0x0F00..0x0F3F"),
        ("mmio = { v = [\"0x0C00 gizmo\"], label = \"FACT\", src = \"x\" }", "machine.mmio", "kind device, device=0xNN, companion or duce_hlos"),
        ("pats_state = { v = [\"0x1510=0\"], label = \"FACT\", src = \"x\" }", "machine.pats_state", "goes through a [ram] entry"),
        ("pats_state = { v = [\"ram.nope=1\"], label = \"FACT\", src = \"x\" }", "machine.pats_state", "no ram.nope"),
        ("pats_state = { v = [\"ram.cranking=2\"], label = \"FACT\", src = \"x\" }", "machine.pats_state", "does not fit ram.cranking"),
        ("pats_state = { v = [], label = \"FACT\", src = \"x\" }", "machine.pats_state", "at least one write"),
        ("pats_state = { v = [\"ram.cranking=0\", \"ram.cranking=1\"], label = \"FACT\", src = \"x\" }", "machine.pats_state", "ram.cranking is written twice"),
        ("device_select = { v = [\"0x0C82 select 0x0C8B codes\"], label = \"FACT\", src = \"x\" }", "machine.device_select", "1 to 16 codes"),
        ("device_select = { v = [\"0x0C82 select 0x0C8B codes 0xFE\", \"0x0C82 select 0x0C8A codes 0xFE\"], label = \"FACT\", src = \"x\" }", "machine.device_select", "0x0C82 is selected twice"),
        ("device_select = { v = [\"0x0F00 select 0x0C8B codes 0xFE\"], label = \"FACT\", src = \"x\" }", "machine.device_select", "the data word is even, in 0x0C00-0x0C9E"),
        ("device_select = { v = \"0x0C82\", label = \"FACT\", src = \"x\" }", "machine.device_select", "an array of entries"),
        ("captures = { v = [\"0x0C2C periods 1 count_hz 900900\", \"0x0C2E periods 1 count_hz 900900\"], label = \"FACT\", src = \"x\" }", "machine.captures", "0x0C2E overlaps another capture"),
        ("captures = { v = [\"0x0F40 periods 1 count_hz 900900\"], label = \"FACT\", src = \"x\" }", "machine.captures", "even words in 0x0C00-0x0C9F"),
        ("captures = { v = [\"0x0C2C periods 9 count_hz 900900\"], label = \"FACT\", src = \"x\" }", "machine.captures", "periods is 1-4"),
    ] {
        refused(&with(body), field, reason);
    }
    // V4d: the hold writes RAM, never an SFR (0x00-0x23 on an 8065: writes there have side effects).
    let sfr = with("pats_state = { v = [\"ram.synced=1\"], label = \"FACT\", src = \"x\" }").replace("addr  = \"0x002E\"\nbit   = 6", "addr  = \"0x0014\"\nbit   = 6");
    refused(&sfr, "machine.pats_state", "ram.synced at 0x14 is an SFR (below 0x24)");
    // Nor ROM (0x2000 up) nor a window of the machine's map (the default map's 0x0C00-0x0C9F).
    let rom = with("pats_state = { v = [\"ram.synced=1\"], label = \"FACT\", src = \"x\" }").replace("addr  = \"0x002E\"\nbit   = 6", "addr  = \"0x2010\"\nbit   = 6");
    refused(&rom, "machine.pats_state", "is not below 0x2000");
    let dev = with("pats_state = { v = [\"ram.synced=1\"], label = \"FACT\", src = \"x\" }").replace("addr  = \"0x002E\"\nbit   = 6", "addr  = \"0x0C10\"\nbit   = 6");
    refused(&dev, "machine.pats_state", "ram.synced at 0x0C10 is in a window of the machine's map");
    // V4d moved the immobiliser out of [plant]: the old keys are refused with where they went.
    refused(&text().replace("[plant]\n", "[plant]\npats_off = { v = 0, label = \"FACT\", src = \"x\" }\n"), "plant.pats_off", "the immobiliser is in [profile.pats]");
}

/// V4a: `[profile] kam` takes several ranges (an 8065's KAM is split: D14); a power loss keeps
/// each of them and clears what lies between.
#[test]
fn several_kam_ranges() {
    let t = edit(text(), "v = [\"0x0700..0x07FF\"]", "v = [\"0x0600..0x060F\", \"0x0700..0x07FF\"]");
    let l = parse(&t).unwrap_or_else(|r| panic!("{r:?}"));
    let kam = &l.profile.key_cycle.as_ref().expect("key_cycle").kam;
    assert_eq!(kam.ranges(), [0x0600..=0x060F, 0x0700..=0x07FF]);
    assert!(kam.contains(0x0605) && kam.contains(0x07FF) && !kam.contains(0x0610) && !kam.contains(0x06FF));
    let mut cpu = eec_emu::machine_with_rom(&[0xFF; 0x8000]).unwrap();
    for a in 0x0600..0x0800 {
        cpu.bus.mem[a] = 0x5A;
    }
    eec_emu::harness::lose_ram(&mut cpu, Some(kam));
    assert!((0x0600..=0x060F).chain(0x0700..=0x07FF).all(|a| cpu.bus.mem[a] == 0x5A), "both ranges kept");
    assert!((0x0610..0x0700).all(|a| cpu.bus.mem[a] == 0), "the gap cleared");
    refused(&edit(text(), "v = [\"0x0700..0x07FF\"]", &format!("v = [{}]", (0..17).map(|i| format!("\"0x{:04X}..0x{:04X}\"", 0x0400 + i * 16, 0x0400 + i * 16 + 7)).collect::<Vec<_>>().join(", "))), "profile.kam", "at most 16");
}

/// V4h: a signal's connector pin, with its own label and source; a pin on two signals, one
/// without its source, or one out of range is refused.
#[test]
fn signal_connector_pins() {
    let with = |a: &str, b: &str| edit(&edit(text(), "sto      = { pin = \"lso:5\"", &format!("sto      = {{ connector = {a}, pin = \"lso:5\"")), "sti      = { pin = \"hsi:3\"", &format!("sti      = {{ connector = {b}, pin = \"hsi:3\""));
    let ok = with("{ pin = 17, label = \"INFERENCE\", src = \"x\" }", "{ pin = 48, label = \"INFERENCE\", src = \"x\" }");
    let l = parse(&ok).unwrap_or_else(|r| panic!("{r:?}"));
    let pin = |n: &str| l.signals.iter().find(|s| s.name == n).and_then(|s| s.connector.as_ref()).map(|c| c.pin);
    assert_eq!((pin("sto"), pin("sti")), (Some(17), Some(48)));
    refused(&with("{ pin = 17, label = \"INFERENCE\", src = \"x\" }", "{ pin = 17, label = \"INFERENCE\", src = \"x\" }"), "signal.sto.connector", "pin 17 is signal.sti's too");
    refused(&with("{ pin = 17, label = \"INFERENCE\" }", "{ pin = 48, label = \"INFERENCE\", src = \"x\" }"), "signal.sto.connector", "connector is { pin = 1-256, label, src }");
    refused(&with("{ pin = 300, label = \"INFERENCE\", src = \"x\" }", "{ pin = 48, label = \"INFERENCE\", src = \"x\" }"), "signal.sto.connector", "pin = 1-256");
}

/// §4.24: `[connector]` harness pins, keyed by pin number, each with its function, label and
/// source, in pin order. A pin a signal's connector holds, a key that is not a pin, a pin with
/// no source (UNKNOWN too), an unknown key, and a function on two lines are refused.
#[test]
fn harness_pins() {
    let with = |body: &str| format!("{}\n[connector]\n{body}\n", edit(text(), "sto      = { pin = \"lso:5\"", "sto      = { connector = { pin = 17, label = \"INFERENCE\", src = \"x\" }, pin = \"lso:5\""));
    let ok = with("90 = { function = \"VREF\", label = \"INFERENCE\", src = \"x\" }\n21 = { function = \"CKP +\", label = \"UNKNOWN\", src = \"x\", note = \"y\" }");
    let l = parse(&ok).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(l.harness.iter().map(|h| (h.pin, h.function.as_str())).collect::<Vec<_>>(), [(21, "CKP +"), (90, "VREF")]);
    assert!(parse(text()).unwrap().harness.is_empty(), "the section is optional");
    refused(&with("17 = { function = \"x\", label = \"INFERENCE\", src = \"x\" }"), "connector.17", "pin 17 is signal.sto's connector pin");
    refused(&with("0 = { function = \"x\", label = \"INFERENCE\", src = \"x\" }"), "connector.0", "a key is a pin number 1-256");
    refused(&with("pin = { function = \"x\", label = \"INFERENCE\", src = \"x\" }"), "connector.pin", "a key is a pin number 1-256");
    refused(&with("21 = { function = \"x\", label = \"UNKNOWN\" }"), "connector.21.src", "needs a label and a src");
    refused(&with("21 = { function = \"x\", label = \"INFERENCE\" }"), "connector.21.src", "INFERENCE needs a src");
    refused(&with("21 = { function = \"x\", kind = \"y\", label = \"INFERENCE\", src = \"x\" }"), "connector.21.kind", "unknown key");
    refused(&with("21 = { function = \"a\\nb\", label = \"INFERENCE\", src = \"x\" }"), "connector.21.function", "one line");
    refused(&with("21 = { label = \"INFERENCE\", src = \"x\" }"), "connector.21.function", "");
}

/// B1: a switch or a two-level state may be an HSI line the plant does not drive (GUFB's unused KI
/// and CID pins stand in for an A/C request and a pressure switch), a state on a digital pin
/// takes levels 0 or 1, and `ac_cutout` names one output and its cutting level, needs the
/// driver's request among the switches and never comes with `ac_clutch`. An HSI line in
/// `driven_hsi` or the self-test input is refused as a switch, and so is a digital state with a
/// count for a level.
#[test]
fn hsi_switches_digital_states_and_the_ac_cutout() {
    use eec_emu::ledger::{DriverControl, Pin, PlantState};
    let with = |body: &str| edit(text(), "[plant.inputs]\n", &format!("[plant.inputs]\n{body}\n"));
    let row = |k: &str, v: &str| format!("{k} = {{ v = {v}, label = \"INFERENCE\", src = \"x\" }}");
    let good = [row("switches", "[[\"ki\", \"ac\"]]"), row("states", "[[\"cid\", \"ac_high_pressure\", 1, 0]]"), row("ac_cutout", "[[\"acc_wd\", 1]]")].join("\n");
    let l = parse(&with(&good)).unwrap_or_else(|r| panic!("{r}"));
    let inp = &l.profile.engine.as_ref().expect("engine").inputs;
    assert_eq!(inp.switches, [(Pin::Hsi(1), DriverControl::Ac)]);
    assert_eq!(inp.states, [(Pin::Hsi(5), PlantState::AcHighPressure, 1, 0)]);
    assert_eq!((inp.ac_cutout, inp.ac_clutch), (Some((Pin::Lso(6), true)), None));
    assert_eq!(inp.hsi_lines(), 1 << 1 | 1 << 5, "the plant owns both lines");
    let switch = row("switches", "[[\"ki\", \"ac\"]]");
    for (body, field, reason) in [
        (row("switches", "[[\"pip\", \"ac\"]]"), "plant.inputs.switches", "pip: a port_in, lsi_x or hsi signal the plant does not drive already"),
        (row("switches", "[[\"sti\", \"ac\"]]"), "plant.inputs.switches", "not the self-test input"),
        (row("states", "[[\"cid\", \"ac_high_pressure\", 2, 0]]"), "plant.inputs.states", "levels 0 or 1"),
        (row("states", "[[\"idm\", \"steering\", 0, 1]]"), "plant.inputs.states", "an hsi pin not in plant.driven_hsi"),
        (format!("{switch}\n{}", row("ac_cutout", "[[\"acc_wd\", 2]]")), "plant.inputs.ac_cutout", "an output signal and its level 0 or 1"),
        (format!("{switch}\n{}", row("ac_cutout", "[[\"ki\", 1]]")), "plant.inputs.ac_cutout", "ki: an output signal"),
        (format!("{switch}\n{}", row("ac_cutout", "[[\"acc_wd\", 1], [\"sto\", 1]]")), "plant.inputs.ac_cutout", "one cut-out output"),
        (format!("{switch}\n{}\n{}", row("ac_cutout", "[[\"acc_wd\", 1]]"), row("ac_clutch", "[[\"sto\", 1]]")), "plant.inputs.ac_cutout", "not with ac_clutch"),
        (row("ac_cutout", "[[\"acc_wd\", 1]]"), "plant.inputs.ac_cutout", "needs the driver's request in plant.inputs.switches"),
    ] {
        refused(&with(&body), field, reason);
    }
}

/// V4g: held inputs. A signal on an ad pin named in driven_ad loads; a modelled role, a signal held
/// twice, one not driven, and ego_post_tau_s without downstream sensors are refused.
#[test]
fn held_inputs() {
    let with = |body: &str| edit(text(), "[plant.inputs]\n", &format!("[plant.inputs]\n{body}\n"));
    let l = parse(&with("held = { v = [[\"occ\", 300]], label = \"INFERENCE\", src = \"x\" }")).unwrap_or_else(|r| panic!("{r:?}"));
    let inp = &l.profile.engine.as_ref().expect("engine").inputs;
    assert_eq!((inp.held.len(), inp.held_running.len()), (1, 0));
    refused(&with("held = { v = [[\"tp\", 300]], label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.held", "tp: the plant drives it already");
    refused(&with("held = { v = [[\"occ\", 300]], label = \"INFERENCE\", src = \"x\" }\nheld_running = { v = [[\"occ\", 1]], label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.held_running", "held twice");
    refused(&with("held = { v = [[\"occ\", 2000]], label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.held", "counts in its range");
    refused(&with("held = { v = [[\"sto\", 1]], label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.held", "named in plant.driven_ad");
    refused(&with("held = { v = \"occ\", label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.held", "[signal, value] pairs");
    refused(&with("ego_post_tau_s = { v = 2.0, label = \"INFERENCE\", src = \"x\" }"), "plant.inputs.ego_post_tau_s", "goes with signal.ego3 or ego4");
    // The EGO network's zero may be 0, and the converter word's step is 1-1024 (FTE1: 64).
    let net = with("ego_zero_counts = { v = 0, label = \"FACT\", src = \"x\" }\nego_counts_per_volt = { v = 480, label = \"FACT\", src = \"x\" }\nego_word_step = { v = 64, label = \"FACT\", src = \"x\" }");
    let inputs = parse(&net).unwrap_or_else(|r| panic!("{r:?}")).profile.engine.unwrap().inputs;
    assert_eq!((inputs.ego_network, inputs.ego_word_step), (Some((0.0, 480.0)), 64));
    refused(&with("ego_word_step = { v = 0, label = \"FACT\", src = \"x\" }"), "plant.inputs.ego_word_step", "");
    refused(&with("ego_zero_counts = { v = -1, label = \"FACT\", src = \"x\" }\nego_counts_per_volt = { v = 480, label = \"FACT\", src = \"x\" }"), "plant.inputs.ego_zero_counts", "v is a number, 0 or more");
    let inp = eec_emu::ledger::PlantInputs { ego_network: Some((0.0, 39285.0)), ego_word_step: 64, ..parse(text()).unwrap().profile.engine.unwrap().inputs };
    let w = |v: f64| inp.ego_counts_for(v, false, eec_emu::ledger::AnalogIn::Ext(2));
    assert_eq!((w(0.45), w(0.85), w(0.05), w(5.0)), (0x4500, 0x8280, 0x07C0, 0xFFC0), "a 10-bit reading x 64, the top a whole step");
}

/// V4f: the stored codes' layout and format. GUFB's are bits and decimal codes (the defaults);
/// `records` takes its record size and stored mask, both; OBD-II codes need a word table, and the
/// RAM must cover every entry.
#[test]
fn stored_codes_layout_and_format() {
    use eec_emu::ledger::{CodeFormat, StoredLayout};
    let caps = edit(text(), "\"engine\", \"phase\"]", "\"engine\", \"phase\", \"obd\"]");
    let obd = |l: &StrategyLedger| l.profile.obd.clone().expect("obd");
    let g = obd(&parse(&caps).unwrap_or_else(|r| panic!("{r:?}")));
    // BCD bytes, 37 of the table's 40 (A9L 0x70C4-0x70FA; code-descriptions.md section 4.1).
    assert_eq!((g.layout, g.format, g.table.count, g.entries, g.ram.count), (StoredLayout::Bits, CodeFormat::Bcd, 40, 37, 5));
    let st = |extra: &str| edit(&caps, "stored_codes = \"ram.stored_codes\"\n", &format!("stored_codes = \"ram.stored_codes\"\n{extra}\n"));
    let records = st("stored_layout = { v = \"records\", label = \"FACT\", src = \"x\" }\nstored_record_bytes = { v = 1, label = \"FACT\", src = \"x\" }\nstored_mask = { v = 32, label = \"FACT\", src = \"x\" }");
    refused(&records, "self_test.stored_codes", "at least 37 bytes below 0x10000 (one record for each of 37 entries)");
    refused(&st("stored_layout = { v = \"records\", label = \"FACT\", src = \"x\" }"), "self_test.stored_layout", "both of them");
    refused(&st("stored_mask = { v = 1, label = \"FACT\", src = \"x\" }"), "self_test.stored_layout", "go with stored_layout \"records\"");
    refused(&st("stored_layout = { v = \"fifo\", label = \"FACT\", src = \"x\" }"), "self_test.stored_layout", "v is one of bits, records");
    let fmt = "code_format  = { v = \"bcd\",";
    let obd2 = edit(&caps, fmt, "code_format  = { v = \"obd2\",");
    refused(&obd2, "self_test.code_table", "a word array with an address (code_format obd2)");
    assert_eq!(obd(&parse(&edit(&caps, fmt, "code_format  = { v = \"decimal\",")).unwrap()).format, CodeFormat::Decimal, "a byte table may be decimal");
    // Checked without the capability too (Fable's V4f review): a ledger naming the two is held to them.
    refused(&edit(&obd2, "\"engine\", \"phase\", \"obd\"]", "\"engine\", \"phase\"]"), "self_test.code_table", "a word array");
    // stored_count: at most the table's entries; it bounds what is read.
    let count = "stored_count = { v = 37,";
    refused(&edit(&caps, count, "stored_count = { v = 41,"), "self_test.stored_count", "at most the table's 40 entries");
    let few = obd(&parse(&edit(&caps, count, "stored_count = { v = 8,")).unwrap_or_else(|r| panic!("{r:?}")));
    assert_eq!(few.entries, 8);
    // The bits layout read on GUFB's own image: entry n at bit n % 8 of byte n / 8 (the order is
    // provisional for GUFB: ledger-format §4.14), each the table's BCD code; entries past the 37
    // the strategy scans are not read.
    if let Some(image) = common::a9l_image() {
        let mut cpu = eec_emu::machine_with_rom(&image).unwrap();
        let table: Vec<u8> = (0..40).map(|i| cpu.bus.peek8(0x7143 + i)).collect();
        let codes = |cpu: &eec_emu::Cpu| g.read(cpu).into_iter().map(|c| (c.index, c.code)).collect::<Vec<_>>();
        assert!(codes(&cpu).is_empty());
        cpu.bus.mem[0x07C4] = 0b0000_0001; // entry 0
        cpu.bus.mem[0x07C5] = 0b0000_0010; // entry 9
        cpu.bus.mem[0x07C8] = 0b1000_0000; // entry 39, past the scan
        assert_eq!(codes(&cpu), [(0, "51".to_string()), (9, "14".to_string())], "entries 0 and 9 hold 0x{:02X} and 0x{:02X}", table[0], table[9]);
    }
    // OBD-II words: the letter from bits 15-14, the first digit from bits 13-12.
    for (w, code) in [(0x0117, Some("P0117")), (0x9602, Some("B1602")), (0xD451, Some("U1451")), (0x4300, Some("C0300")), (0x1000, Some("P1000")), (0, None), (0xFFFF, None)] {
        assert_eq!(CodeFormat::Obd2.code(w).as_deref(), code, "{w:04X}");
    }
    assert_eq!((CodeFormat::Decimal.code(81).as_deref(), CodeFormat::Decimal.code(0)), (Some("81"), None));
    // BCD words (ANY1, VET1, T4J1, ANTI): the hex digits read as the decimal code.
    assert_eq!((CodeFormat::Bcd.code(0x0112).as_deref(), CodeFormat::Bcd.code(0x0566).as_deref(), CodeFormat::Bcd.code(0)), (Some("112"), Some("566"), None));
    // BCD bytes (A9L), and words or bytes with a digit above 9: not codes.
    assert_eq!((CodeFormat::Bcd.code(0x51).as_deref(), CodeFormat::Bcd.code(0x8C), CodeFormat::Bcd.code(0xFF), CodeFormat::Bcd.code(0xFFFF)), (Some("51"), None, None, None));
}

/// V4a: `pats`, `obd` and `hlos` are capabilities, no longer reserved: each loads with what it
/// needs and is refused without it.
#[test]
fn pats_obd_hlos_are_capabilities() {
    use eec_emu::ledger::PatsRoute;
    let caps = |extra: &str| edit(text(), "\"engine\", \"phase\"]", &format!("\"engine\", \"phase\", {extra}]"));
    // obd: GUFB's self-test names its code table and its stored codes.
    let l = parse(&caps("\"obd\"")).unwrap_or_else(|r| panic!("{r:?}"));
    assert!(l.profile.has(Capability::Obd));
    refused(&remove_key(&caps("\"obd\""), "self_test", "stored_codes"), "capability.obd", "self_test.code_table and self_test.stored_codes");
    // hlos: an EEC-V strategy, with the DUCE and HLOS registers in its machine's window map (the
    // default map has them).
    refused(&caps("\"hlos\""), "capability.hlos", "an EEC-V strategy");
    let eecv_hlos = edit(&caps("\"hlos\""), "family = \"EEC-IV\"", "family = \"EEC-V\"");
    assert!(parse(&eecv_hlos).unwrap_or_else(|r| panic!("{r:?}")).profile.has(Capability::Hlos));
    let no_duce = format!("{eecv_hlos}\n[machine]\nmmio = {{ v = [\"0x0C00..0x0C9F device\"], label = \"FACT\", src = \"x\" }}\n");
    refused(&no_duce, "capability.hlos", "the DUCE and HLOS window");
    // pats: a route, the flag for routes state and switch, the switch for route switch, the held
    // writes exactly for route state.
    let pats = |section: &str| format!("{}\n[profile.pats]\n{section}\n", caps("\"pats\""));
    let variant = parse(&pats("route = { v = \"variant\", label = \"FACT\", src = \"x\" }")).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(variant.profile.pats.as_ref().map(|p| (p.route, p.immobilised.is_none(), p.off.is_none())), Some((PatsRoute::Variant, true, true)));
    let switch = pats(concat!(
        "route       = { v = \"switch\", label = \"FACT\", src = \"x\" }\n",
        "immobilised = \"ram.cranking\"\n",
        "switch      = \"scalar.hphidres\"\n",
        "off         = { v = 0, label = \"FACT\", src = \"x\" }\n",
    ));
    let l = parse(&switch).unwrap_or_else(|r| panic!("{r:?}"));
    let p = l.profile.pats.as_ref().expect("pats");
    assert_eq!((p.route, p.immobilised.as_ref().map(|r| r.id.as_str()), p.off.map(|o| (o.switch.addr, o.value))), (PatsRoute::Switch, Some("cranking"), Some((0x9449, 0))));
    refused(&caps("\"pats\""), "capability.pats", "pats needs [profile.pats]");
    refused(&pats("route = { v = \"switch\", label = \"FACT\", src = \"x\" }"), "capability.pats", "profile.pats.immobilised");
    refused(&pats("route = { v = \"teleport\", label = \"FACT\", src = \"x\" }"), "profile.pats.route", "\"variant\", \"state\", \"switch\" or \"module\"");
    refused(&pats("route = { v = \"state\", label = \"FACT\", src = \"x\" }\nimmobilised = \"ram.cranking\""), "capability.pats", "machine.pats_state exactly when");
    let state = format!(
        "{}\n[machine]\npats_state = {{ v = [\"ram.cranking=0\"], label = \"INFERENCE\", src = \"x\" }}\n",
        pats("route = { v = \"state\", label = \"FACT\", src = \"x\" }\nimmobilised = \"ram.cranking\"")
    );
    assert_eq!(parse(&state).unwrap_or_else(|r| panic!("{r:?}")).profile.pats.map(|p| p.route), Some(PatsRoute::State));
    refused(&pats("route = { v = \"variant\", label = \"FACT\", src = \"x\" }\noff = { v = 0, label = \"FACT\", src = \"x\" }"), "profile.pats", "go with route \"switch\"");
    refused(&pats("route = { v = \"switch\", label = \"FACT\", src = \"x\" }\nimmobilised = \"ram.ect\"\nswitch = \"scalar.hphidres\"\noff = { v = 0, label = \"FACT\", src = \"x\" }"), "profile.pats.immobilised", "ram.ect is not a flag");
    // Route module (RUTH R3): the query's bytes, the accepted answer and the machine's bus
    // controller (an 8065's); the answers for the other keys and the delete tune's switch are
    // optional.
    let module = |keys: &str, machine: &str| {
        let section = format!("route = {{ v = \"module\", label = \"FACT\", src = \"x\" }}\nimmobilised = \"ram.cranking\"\n{keys}");
        edit(&format!("{}\n{machine}", pats(&section)), "family = \"EEC-IV\"", "family = \"EEC-V\"")
    };
    let keys = "query = { v = [67, 151], label = \"FACT\", src = \"x\" }\nok = { v = 127, label = \"FACT\", src = \"x\" }\nwrong = { v = 0, label = \"INFERENCE\", src = \"x\" }\n";
    let scp = "[machine.scp]\ncontroller = { v = \"ebc\", label = \"INFERENCE\", src = \"x\" }\ninterrupt = { v = 17, label = \"FACT\", src = \"x\" }\n";
    let l = parse(&module(keys, scp)).unwrap_or_else(|r| panic!("{r:?}"));
    let p = l.profile.pats.as_ref().expect("pats");
    assert_eq!((p.route, p.module.clone()), (PatsRoute::Module, Some(eec_emu::ledger::PatsModule { query: vec![0x43, 0x97], ok: 0x7F, wrong: Some(0), none: None })));
    assert_eq!(l.machine.scp, Some(eec_emu::scp::ScpProfile { interrupt: 17, bit_rate: 41_600 }));
    let node = |key| p.module.as_ref().unwrap().node(key).answers[0].reply.clone();
    use eec_emu::power::Transponder;
    assert_eq!((node(Transponder::Valid), node(Transponder::Wrong), node(Transponder::None)), (vec![0x7F], vec![0], vec![]), "no `none` answer: the module is silent");
    refused(&module(keys, ""), "capability.pats", "[machine.scp]");
    refused(&module("ok = { v = 127, label = \"FACT\", src = \"x\" }\n", scp), "capability.pats", "profile.pats.query");
    refused(&module(&keys.replace("[67, 151]", "[67, 300]"), scp), "profile.pats.query", "1 to 8 bytes");
    refused(&module(&format!("{keys}off = {{ v = 0, label = \"FACT\", src = \"x\" }}\n"), scp), "profile.pats", "switch (a byte scalar with an address) and off come together");
    refused(&module(keys, &scp.replace("ebc", "other")), "machine.scp.controller", "ebc");
    refused(&pats("route = { v = \"variant\", label = \"FACT\", src = \"x\" }\nok = { v = 127, label = \"FACT\", src = \"x\" }"), "profile.pats", "go with route \"module\"");
    // Route "switch" may carry the module's keys: route (d) as the choice a session may take in
    // the tune's place (RUTH, owner 2026-11-27); then [machine.scp] is needed as for "module".
    let switch_with_module = |machine: &str| {
        let section = format!("route = {{ v = \"switch\", label = \"FACT\", src = \"x\" }}\nimmobilised = \"ram.cranking\"\nswitch = \"scalar.hphidres\"\noff = {{ v = 0, label = \"FACT\", src = \"x\" }}\n{keys}");
        edit(&format!("{}\n{machine}", pats(&section)), "family = \"EEC-IV\"", "family = \"EEC-V\"")
    };
    match parse(&switch_with_module(scp)) {
        Ok(l) => {
            let p = l.profile.pats.as_ref().expect("pats");
            assert!(p.route == PatsRoute::Switch && p.off.is_some() && p.module.as_ref().is_some_and(|m| m.ok == 0x7F), "{p:?}");
        }
        Err(r) => panic!("{r:?}"),
    }
    refused(&switch_with_module(""), "capability.pats", "[machine.scp]");
    // An 8061 has no companion bus controller.
    refused(&format!("{}\n{scp}", text()), "machine.scp", "an 8065's");
}

/// V4a: a member may give its file's bank order (a dump whose order detection cannot find);
/// it needs the member's sha256, by which the registry finds it.
#[test]
fn member_bank_map() {
    let sha = "openeec-a9l";
    let t = text();
    let at = t.find(&format!("[members.{sha}]")).unwrap();
    let insert = at + t[at..].find('\n').unwrap() + 1;
    let with = |line: &str| format!("{}{line}\n{}", &t[..insert], &t[insert..]);
    let l = parse(&with("bank_map = [8, 9, 0, 1]\nshort_bank = 1")).unwrap_or_else(|r| panic!("{r:?}"));
    let m = l.members.iter().find(|m| m.id == sha).unwrap();
    assert_eq!(m.layout.as_ref().map(|l| (l.map.clone(), l.short)), Some((vec![8, 9, 0, 1], Some(1))));
    let reg = eec_emu::ledger::Registry::from_ledgers(vec![l.clone()]);
    let found = reg.layout_for(m.sha256.as_deref().unwrap()).map(|(l, lay)| (l.key, lay.map));
    assert_eq!(found, Some((l.key, vec![8, 9, 0, 1])));
    assert!(reg.layout_for(&"0".repeat(64)).is_none());
    refused(&with("bank_map = [8, 8]"), &format!("members.{sha}.bank_map"), "distinct banks");
    refused(&with("bank_map = [8, 9]\nshort_bank = 2"), &format!("members.{sha}.short_bank"), "one of the bank_map's banks");
}

/// V4a: `[dcl] page` takes 0x0F00, the 8065's companion window, beside the 8061's 0x0900 (io-timing
/// D19's CART item); any other page is refused. The session's `dcl_attach` then refuses a page
/// that is not its machine's.
#[test]
fn dcl_page_0f00_on_an_8065() {
    let dir = common::corpus().join("CBAZA");
    let text = std::fs::read_to_string(dir.join("ledger.toml")).unwrap();
    // CBAZA declares only dcl, so it has no code signature (§4.19).
    let sig: Vec<u8> = std::fs::read(dir.join("code.sig")).unwrap_or_default();
    let parse_at = |t: &str| StrategyLedger::parse(t, "research/09-calibrations/CBAZA/ledger.toml", &sig);
    let page = |p: &str| text.replacen("page          = { v = \"0x0900\"", &format!("page          = {{ v = \"{p}\""), 1);
    assert_eq!(parse_at(&page("0x0F00")).unwrap_or_else(|r| panic!("{r:?}")).profile.dcl.as_ref().map(|d| d.page), Some(0x0F00));
    let r = parse_at(&page("0x0E00")).expect_err("refused");
    assert!(r.problems.iter().any(|p| p.field == "dcl.page" && p.reason.contains("0x0900 (an 8061, mask option A) or 0x0F00")), "{r:?}");
    // The CBAZA image is an 8061: a profile asking for the 8065's page cannot attach.
    let Some(rom) = common::required("CBAZA/roms/ZA0.BIN") else { return };
    let l = parse_at(&page("0x0F00")).unwrap();
    let mut s = eec_emu::session::Session::with_registry(eec_emu::ledger::Registry::from_ledgers(vec![l]));
    s.execute(eec_emu::session::Command::Load { path: "x.bin".into(), image: rom, layout: None }).unwrap();
    let e = s.execute(eec_emu::session::Command::DclAttach).unwrap_err();
    assert!(e.contains("CART page 0x0F00 is not this machine's (0x0900)"), "{e}");
}

/// EEC-V V4b (review): the phase capability needs the reader's `no_pip` and `stalling`
/// predicates; an unknown test name, or an item with no test, is refused.
#[test]
fn phase_predicates_are_checked() {
    let t = text();
    let line = |name: &str| t.lines().find(|l| l.contains(&format!("test = \"{name}\""))).unwrap().to_string();
    let no_pip: String = t.lines().filter(|l| !l.contains("test = \"no_pip\"")).map(|l| format!("{l}\n")).collect();
    refused(&no_pip, "capability.phase", "test = \"no_pip\"");
    refused(&edit(t, &line("stalling"), ""), "capability.phase", "test = \"stalling\"");
    refused(&edit(t, "test = \"koeo\"", "test = \"koe\""), "phase.predicates[0].test", "unknown test \"koe\"");
    refused(&edit(t, "{ test = \"koer\",            need = \"ram.vip_self_test\" }", "{ test = \"koer\" }"), "phase.predicates[1]", "one test");
}

/// V4h (Fable's review): a pin's reading is what the module sees: an A/D channel's hold over the
/// plant's value and 10 bits of it, an HSO channel above 9 no pin, a port as the bus reads it.
#[test]
fn pin_reading_is_the_modules() {
    use eec_emu::ledger::{Pin, PinReading};
    let Some(image) = common::a9l_image() else { return };
    let mut cpu = eec_emu::machine_with_rom(&image).unwrap();
    cpu.bus.periph.ad_inputs[3] = 0x5FF;
    assert_eq!(Pin::Ad(3).reading(&cpu.bus), PinReading::Counts(0x1FF));
    cpu.bus.periph.ad_hold = Some((3, 100));
    assert_eq!(Pin::Ad(3).reading(&cpu.bus), PinReading::Counts(100));
    cpu.bus.periph.hso_pins = 1 << 12 | 1 << 2;
    assert_eq!((Pin::Hso(12).reading(&cpu.bus), Pin::Hso(2).reading(&cpu.bus)), (PinReading::Level(false), PinReading::Level(true)));
    cpu.bus.set_input_bit(0x0930, 2, true);
    assert_eq!(Pin::PortIn { addr: 0x0930, bit: 2 }.reading(&cpu.bus), PinReading::Level(true));
    assert_eq!((PinReading::Counts(7).to_string(), PinReading::Duty(0.5).to_string(), PinReading::Level(false).active()), ("7 counts".into(), "50 %".into(), false));
}

/// Automatics T4: `[plant.transmission]` gives the module's networks under an automatic's
/// sensors; road speed may sit on an HSI pin or a device capture.
#[test]
fn plant_transmission_keys_load() {
    use eec_emu::ledger::{AnalogIn, TransmissionInputs};
    let g = parse(text()).unwrap();
    assert_eq!(g.profile.engine.as_ref().unwrap().transmission, TransmissionInputs::default());
    assert_eq!(g.profile.engine.as_ref().unwrap().vss_cap, None);
    let t = format!(
        "{}\n[plant.transmission]\nrange_pull_up = {{ v = 560, unit = \"ohm\", label = \"INFERENCE\", src = \"x\" }}\ntft_pull_up = {{ v = 20000, unit = \"ohm\", label = \"INFERENCE\", src = \"x\" }}\n",
        text()
    );
    let l = parse(&t).unwrap_or_else(|r| panic!("{r:?}"));
    let tr = l.profile.engine.unwrap().transmission;
    assert_eq!((tr.range_pull_up_ohm, tr.tft_pull_up_ohm, tr.vref()), (Some(560.0), Some(20000.0), 5.0));
    // P on the 4R70W's ladder (4188 ohm) under 560 ohm: 902 counts, the chart's 4.41 V.
    assert_eq!(TransmissionInputs::divider_counts(4188.0, 560.0, AnalogIn::Ad(2)), 902);
    assert_eq!(TransmissionInputs::divider_counts(4188.0, 560.0, AnalogIn::Ext(2)), 902 * 64);
    assert_eq!(TransmissionInputs::divider_counts(f64::INFINITY, 560.0, AnalogIn::Ad(2)), 1023, "an open sensor reads full scale");
    refused(&t.replace("v = 560,", "v = 0,"), "plant.transmission.range_pull_up", "v is a number 1-1000000");
    refused(&format!("{t}reference = {{ v = 5, label = \"FACT\", src = \"x\" }}\n"), "plant.transmission.reference", "");
    refused(&edit(text(), "vss      = { pin = \"hsi:6\"", "vss      = { pin = \"ad:12\""), "capability.engine", "engine needs signal.vss on an hsi or cap pin");
}

/// B3b: `runner` takes a row with the feedback input (`[input, output, open-line counts]`) or an
/// output-only row (`[output]`, a module that reads no position back). Refused: a row of another
/// shape, an output-only row naming an input, a second row, and a feedback input the plant drives
/// already.
#[test]
fn the_runner_row_may_be_output_only() {
    use eec_emu::ledger::{Pin, RunnerRow};
    let with = |body: &str| edit(text(), "[plant.inputs]\n", &format!("[plant.inputs]\n{body}\n"));
    let row = |v: &str| format!("runner = {{ v = {v}, label = \"INFERENCE\", src = \"x\" }}");
    let inputs = |v: &str| parse(&with(&row(v))).unwrap_or_else(|r| panic!("{r}")).profile.engine.unwrap().inputs;
    assert_eq!(inputs("[[\"acc_wd\"]]").runner, Some(RunnerRow { output: Pin::Lso(6), feedback: None }));
    assert_eq!(inputs("[[\"occ\", \"acc_wd\", 1000]]").runner.map(|r| r.feedback.map(|f| f.1)), Some(Some(1000)));
    let shape = "[feedback input signal, output signal, open-line counts] or [output signal]";
    for (v, reason) in [
        ("[[\"acc_wd\", 1]]", shape),
        ("[[\"occ\", \"acc_wd\"]]", shape),
        ("[[\"occ\"]]", "occ, an output signal (a row with no feedback input)"),
        ("[[\"acc_wd\"], [\"sto\"]]", "one row"),
        ("[[\"tp\", \"acc_wd\", 1000]]", "the plant does not drive already"),
    ] {
        refused(&with(&row(v)), "plant.inputs.runner", reason);
    }
}
