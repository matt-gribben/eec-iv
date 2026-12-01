//! The engine file's `[egr]` (plan `docs/plans/bob-plant-models.md` piece 2): read into a typed
//! `EgrDef`, all of its keys and curves or none, refused beside a `[boost]` or without an
//! `[induction]`, and refused for a bad feedback kind or a falling valve area. The engines whose
//! pins hold (the 5.0, the 4.0) give none.

use eec_emu::defs::{Doc, EgrDef, EgrFeedback, PlantDef};

fn text(id: &str) -> String {
    std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("definitions/engines/{id}.toml"))).unwrap()
}

fn parse(t: &str) -> Doc {
    Doc::parse(t, "test").unwrap_or_else(|r| panic!("{r}"))
}

/// The `[egr]` block of the BOB file, from its comment to the next section that is not `egr`.
fn egr_block() -> String {
    let t = text("ford-cosworth-bob-2.9-24v");
    let start = t.find("# Exhaust gas recirculation").unwrap();
    let end = t[start..].find("[ratings]").unwrap() + start;
    t[start..end].to_string()
}

#[test]
fn the_bob_and_boa_files_give_their_egr() {
    let bob = EgrDef::from_doc(&parse(&text("ford-cosworth-bob-2.9-24v"))).unwrap().expect("the BOB's [egr]");
    assert_eq!(bob.feedback, EgrFeedback::Dpfe);
    assert!((bob.orifice_area_m2 - 4.876e-5).abs() < 1e-9);
    assert!((bob.gas_temp_k - 773.15).abs() < 1e-9);
    assert_eq!(bob.valve_area_at(0.0), 0.0);
    assert!((bob.valve_area_at(1.0) - 61.9e-6).abs() < 1e-12);
    assert!((bob.sensor.eval(0.0) - 0.5).abs() < 1e-12, "DPFE rest");
    assert_eq!(bob.back_pressure.at(0.005), 0.0);
    let twin = EgrDef::from_doc(&parse(&text("ford-cosworth-bob-2.9-24v-vis-switch"))).unwrap();
    assert_eq!(twin, Some(bob));
    let boa = EgrDef::from_doc(&parse(&text("ford-cosworth-boa-2.9-24v"))).unwrap().expect("the BOA's [egr]");
    assert_eq!(boa.feedback, EgrFeedback::Pfe);
    assert!((boa.sensor.eval(0.0) - 3.25).abs() < 1e-12, "PFE rest");
    for id in ["ford-302-ho-1989", "ford-cologne-4.0-ohv-1993"] {
        assert!(PlantDef::from_doc(&parse(&text(id))).unwrap().egr.is_none(), "{id}");
    }
}

#[test]
fn egr_is_all_or_none_and_typed() {
    let t = text("ford-cosworth-bob-2.9-24v");
    // A key cut: refused naming it.
    let cut: String = t.lines().filter(|l| !l.starts_with("response     =")).map(|l| format!("{l}\n")).collect();
    let r = PlantDef::from_doc(&parse(&cut)).unwrap_err();
    assert_eq!(r.fields(), vec!["egr.response"], "{r}");
    // A feedback the plant does not know.
    let bad = t.replace("feedback     = { v = \"dpfe\"", "feedback     = { v = \"evp\"");
    let r = PlantDef::from_doc(&parse(&bad)).unwrap_err();
    assert_eq!(r.fields(), vec!["egr.feedback"], "{r}");
    // A valve area that falls with the duty.
    let falling = t.replace("y      = [0.0, 0.0, 61.9, 61.9]", "y      = [0.0, 0.0, 61.9, 10.0]");
    let r = PlantDef::from_doc(&parse(&falling)).unwrap_err();
    assert_eq!(r.fields(), vec!["egr.valve_area"], "{r}");
    // A curve missing: refused naming it.
    let start = t.find("[egr.back_pressure]").unwrap();
    let end = t[start..].find("[ratings]").unwrap() + start;
    let no_curve = format!("{}{}", &t[..start], &t[end..]);
    let r = PlantDef::from_doc(&parse(&no_curve)).unwrap_err();
    assert_eq!(r.fields(), vec!["egr.back_pressure"], "{r}");
    // Beside a [boost]: refused, every key and curve named.
    let sc = text("ford-essex-3.8-sc-1994");
    let at = sc.find("[sources]\n").unwrap() + "[sources]\n".len();
    let bob = text("ford-cosworth-bob-2.9-24v");
    let sources: String = bob.lines().filter(|l| ["S-EGR-NOTE", "S-FORD-OBD04", "S-PCED99-EGR", "S-TOMCO34", "S-SMP98", "S-DAC88"].iter().any(|k| l.starts_with(&format!("{k} ")))).map(|l| format!("{l}\n")).collect();
    let sec = sc.find("[sources]").unwrap();
    let charged = format!("{}{}{}{}", &sc[..sec], egr_block(), &sc[sec..at], sources) + &sc[at..];
    let r = PlantDef::from_doc(&parse(&charged)).unwrap_err();
    let mut want: Vec<&str> = EgrDef::KEYS.iter().chain(EgrDef::CURVES.iter()).copied().collect();
    let mut got = r.fields();
    want.sort();
    got.sort();
    assert_eq!(got, want, "{r}");
}
