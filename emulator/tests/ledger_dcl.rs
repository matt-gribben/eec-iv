//! The `[dcl]` section and the `dcl` capability (docs/plans/ledger-format.md §4.19, dcl.md §4):
//! the two research ledgers that declare it load with their profile, and every rule of the
//! loader refuses its case naming the field.

use eec_emu::defs::{Label, Refusal};
use eec_emu::ledger::{Capability, StrategyLedger};
use eec_emu::tables::Width;

const X1L: &str = include_str!("../../research/09-calibrations/b35a6967/ledger.toml");
const X1L_SOURCE: &str = "research/09-calibrations/b35a6967/ledger.toml";
const CBAZA: &str = include_str!("../../research/09-calibrations/CBAZA/ledger.toml");
const CBAZA_SOURCE: &str = "research/09-calibrations/CBAZA/ledger.toml";

fn parse(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, X1L_SOURCE, &[], false)
}

#[track_caller]
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} is not unique");
    text.replacen(from, to, 1)
}

#[track_caller]
fn refused(text: &str, field: &str, reason: &str) {
    match parse(text) {
        Ok(_) => panic!("{field}: loaded"),
        Err(r) => assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(reason)), "{field} / {reason}:\n{r}"),
    }
}

/// The profiled research ledgers load with `dcl` as their only capability, no signature, and the
/// values of the file.
#[test]
fn x1l_and_cbaza_declare_dcl() {
    let x = parse(X1L).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(x.profile.capabilities, [Capability::Dcl]);
    assert!(x.signature.is_none() && x.definition.is_none());
    let d = x.profile.dcl.as_ref().expect("dcl profile");
    assert_eq!((d.page, d.uart_baud, d.cart_baud, d.go_cart_ccr, d.row_limit), (0x0900, 2400, 19200, 0x93, 13));
    assert_eq!((d.command_table, d.status_table, d.pid_table), (0x452D, 0x4560, 0x459A));
    assert_eq!((d.faults.as_slice(), d.koeo.as_slice(), d.koeo_list), (&[19200, 2400][..], &[2400][..], Some((0x0382, Width::Byte))));
    assert_eq!(d.pids.iter().map(|p| (p.pid, p.label)).collect::<Vec<_>>(), [1, 5, 6, 7, 8, 9, 0xB].map(|p| (p, Label::Inference)));
    assert_eq!(d.pid(1).map(|p| p.name.as_str()), Some("N (engine speed)"));
    for c in Capability::ALL.into_iter().filter(|c| *c != Capability::Dcl) {
        assert!(!x.profile.has(c), "{c}");
    }
    assert!(x.profile.key_cycle.is_none() && x.profile.self_test.is_none() && x.profile.engine.is_none());

    let z = StrategyLedger::parse(CBAZA, CBAZA_SOURCE, &[], false).unwrap_or_else(|r| panic!("{r}"));
    let d = z.profile.dcl.as_ref().expect("dcl profile");
    assert_eq!((d.cart_baud, d.go_cart_ccr, d.row_limit, d.command_table, d.status_table, d.pid_table), (9600, 0x92, 6, 0x5D6E, 0x5DA2, 0x5DDC));
    assert_eq!((d.faults.as_slice(), d.koeo.as_slice(), d.koeo_list), (&[9600, 2400][..], &[9600][..], Some((0x072A, Width::Word))));
}

/// An undeclared capability is absent even when its section is present (§6.1); a ledger that
/// declares `dcl` and any other capability needs its signature, one that declares only `dcl`
/// does not (§4.19).
#[test]
fn dcl_section_without_the_capability_and_the_signature_rule() {
    let off = parse(&edit(X1L, "capabilities = [\"dcl\"]", "capabilities = []")).unwrap_or_else(|r| panic!("{r}"));
    assert!(off.profile.dcl.is_none() && off.profile.capabilities.is_empty());
    refused(&edit(X1L, "capabilities = [\"dcl\"]", "capabilities = [\"dcl\", \"phase\"]"), "identity.signature", "a ledger that declares a capability other than dcl needs its code signature");
}

/// One case per rule of §4.19, each naming the field.
#[test]
fn dcl_refusals_name_the_field() {
    let t = X1L;
    let page = "page          = { v = \"0x0900\", label = \"FACT\",";
    let cases: Vec<(String, &str, &str)> = vec![
        // A required key missing, or UNKNOWN.
        (edit(t, page, "# page"), "capability.dcl", "dcl needs dcl.page (FACT or INFERENCE)"),
        (edit(t, "pid_table     = { v = \"0x459A\", label = \"FACT\",", "pid_table     = { label = \"UNKNOWN\","), "capability.dcl", "dcl needs dcl.pid_table"),
        // Values.
        (edit(t, page, "page          = { v = \"0x0980\", label = \"FACT\","), "dcl.page", "is not a page from 0x0900 to 0x0F00"),
        (edit(t, page, "page          = { v = \"0x1000\", label = \"FACT\","), "dcl.page", "is not a page from 0x0900 to 0x0F00"),
        (edit(t, page, "page          = { v = 2304, label = \"FACT\","), "dcl.page", "v is an address string"),
        (edit(t, "uart_baud     = { v = 2400,", "uart_baud     = { v = 9600,"), "dcl.uart_baud", "9600 is outside 2400-2400"),
        (edit(t, "cart_baud     = { v = 19200,", "cart_baud     = { v = 38400,"), "dcl.cart_baud", "38400 is not a CART rate"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 146,"), "dcl.go_cart_ccr", "does not select CART mode at 19200 baud"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 155,"), "dcl.go_cart_ccr", "does not select CART mode"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 256,"), "dcl.go_cart_ccr", "256 is outside 0-255"),
        (edit(t, "row_limit     = { v = 13,", "row_limit     = { v = 15,"), "dcl.row_limit", "15 is outside 1-14"),
        (edit(t, "faults        = { v = [19200, 2400],", "faults        = { v = [19200, 19200],"), "dcl.faults", "19200 is listed twice"),
        (edit(t, "faults        = { v = [19200, 2400],", "faults        = { v = [38400],"), "dcl.faults", "is not a CART rate"),
        (edit(t, "faults        = { v = [19200, 2400],", "faults        = { v = [],"), "dcl.faults", "an empty rate list"),
        (edit(t, "koeo          = { v = [2400],", "koeo          = { v = 2400,"), "dcl.koeo", "v is an array of rates"),
        (edit(t, "koeo_width    = { v = \"byte\",", "# koeo_width"), "dcl.koeo_width", "missing: koeo_list needs koeo_width"),
        (edit(t, "koeo_width    = { v = \"byte\",", "koeo_width    = { v = \"long\","), "dcl.koeo_width", "width is \"byte\" or \"word\""),
        // Keys.
        (edit(t, "[dcl]\n", "[dcl]\nbaud = { v = 1, label = \"FACT\", src = \"x\" }\n"), "dcl.baud", "unknown key 'baud'"),
        (edit(t, "[dcl]\n", "[dcl]\nmystery = 1\n"), "dcl.mystery", "unknown key 'mystery'"),
        (edit(t, "p01 = { v = \"N (engine speed)\"", "p1 = { v = \"N (engine speed)\""), "dcl.pids.p1", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p01 = { v = \"N (engine speed)\"", "p00 = { v = \"N (engine speed)\""), "dcl.pids.p00", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p0b = { v = \"IVCAL\"", "p0B = { v = \"IVCAL\""), "dcl.pids.p0B", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p05 = { v = \"IACT\", label = \"INFERENCE\",", "p05 = { v = 5, label = \"INFERENCE\","), "dcl.pids.p05", "v is the PID's name"),
        (edit(t, "p05 = { v = \"IACT\", label = \"INFERENCE\",", "p05 = { v = \"IACT\", label = \"GUESS\","), "dcl.pids.p05.label", "label is FACT, INFERENCE or UNKNOWN"),
        (edit(t, "p05 = { v = \"IACT\", label = \"INFERENCE\", src = \"research/06-diagnostics/dcl-research/cart-register-map.md section 7: [0112] >> 6, an A/D result; research/06-diagnostics/technical-notes.md section 14.6 (doncreat0r's list)\" }", "p05 = { v = \"IACT\", label = \"INFERENCE\" }"), "dcl.pids.p05.src", "a FACT or INFERENCE field needs a src"),
        // A field without a label, and a bare value.
        (edit(t, "row_limit     = { v = 13, label = \"FACT\",", "row_limit     = { v = 13,"), "dcl.row_limit.label", "missing"),
        (edit(t, "row_limit     = { v = 13, label = \"FACT\", src = \"research/06-diagnostics/dcl-research/cart-register-map.md section 7, command 41: X1L 42a8-42c6 stores 13 map bytes per frame row\" }", "row_limit     = 13"), "dcl.row_limit", "a field is an inline table"),
    ];
    for (text, field, reason) in &cases {
        refused(text, field, reason);
    }
    // A rule on the values also holds with the capability off: the section is always checked.
    let off = edit(X1L, "capabilities = [\"dcl\"]", "capabilities = []");
    refused(&edit(&off, "row_limit     = { v = 13,", "row_limit     = { v = 15,"), "dcl.row_limit", "15 is outside 1-14");
}
