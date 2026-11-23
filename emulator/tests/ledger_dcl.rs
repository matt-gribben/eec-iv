//! The `[dcl]` section and the `dcl` capability (docs/plans/ledger-format.md §4.19, dcl.md §4):
//! the two research ledgers that declare it load with their profile, and every rule of the
//! loader refuses its case naming the field.

use eec_emu::defs::{Label, Refusal};
use eec_emu::ledger::{Capability, DclList, DclRelease, DclReply, DclSteps, DclSti, StrategyLedger};
use eec_emu::tables::Width;

const X1L_SOURCE: &str = "research/09-calibrations/b35a6967/ledger.toml";
const CBAZA_SOURCE: &str = "research/09-calibrations/CBAZA/ledger.toml";

/// A research ledger's text, read once at run time (nothing is compiled in).
fn repo_text(source: &'static str, cell: &'static std::sync::OnceLock<String>) -> &'static str {
    cell.get_or_init(|| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(source)).unwrap_or_else(|e| panic!("{source}: {e}")))
}

/// X1L's ledger (b35a6967).
fn x1l() -> &'static str {
    static T: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    repo_text(X1L_SOURCE, &T)
}

/// CBAZA's ledger.
fn cbaza() -> &'static str {
    static T: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    repo_text(CBAZA_SOURCE, &T)
}

fn parse(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, X1L_SOURCE, &[])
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
    let x = parse(x1l()).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(x.profile.capabilities, [Capability::Dcl]);
    assert!(x.signature.is_none() && x.definition.is_none());
    let d = x.profile.dcl.as_ref().expect("dcl profile");
    assert_eq!((d.page, d.uart_baud, d.cart_baud, d.go_cart_ccr, d.row_limit), (0x0900, Some(2400), 19200, 0x93, 13));
    assert_eq!((d.command_table, d.status_table, d.pid_table), (0x452D, 0x4560, 0x459A));
    let all = &[19200, 9600, 4800, 2400][..];
    assert_eq!((d.faults.as_slice(), d.koeo.as_slice(), d.koer.as_slice(), d.koeo_list), (all, all, all, Some(DclList { at: 0x0382, end: 0x0396, width: Width::Byte })));
    assert_eq!((d.koeo_release, d.sti), (Some(DclRelease::Restart), Some((DclSti::Hsi { pin: 3, active_low: true }, Label::Fact))));
    assert_eq!((d.test_flags, d.engine_flags, d.steps), (Some(0x2A), Some(0xE2), Some(DclSteps { index: 0x1C7, koeo: 0x2576, koer: 0x2588, code_output: 0x239E })));
    assert_eq!((d.pid_count, d.exec_lock_mask, d.override_gate_bit, d.pause.as_slice()), (Some(36), Some(0x8C0F), Some(4), &["power-on".to_string(), "sti".to_string()][..]));
    // Every command of the 17-entry table, every error-word bit, and PIDs 01-24.
    let codes: Vec<u8> = d.commands.iter().map(|c| c.code).collect();
    assert_eq!(codes, [0x01, 0x02, 0x03, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x41, 0x42, 0x43, 0x45, 0x46, 0x80, 0x81]);
    assert_eq!((d.command(0x26).map(|c| c.reply), d.command(0x23).map(|c| c.reply), d.command(0x80).map(|c| c.reply)), (Some(DclReply::Codes), Some(DclReply::Map), Some(DclReply::None)));
    assert_eq!(d.error_bits.iter().map(|b| b.bit).collect::<Vec<_>>(), (0..16).collect::<Vec<u8>>());
    assert!(d.error_bits.iter().filter(|b| b.name == "never set").map(|b| b.bit).eq([7, 8, 9]));
    assert_eq!(d.pids.iter().map(|p| p.pid).collect::<Vec<_>>(), (1..=0x24).collect::<Vec<u8>>());
    let n = d.pid(1).unwrap();
    assert_eq!((n.name.as_str(), n.label, n.unit.as_deref(), n.scale, n.scale_label), ("engine speed (N)", Label::Fact, Some("rpm"), Some(4.0), Some(Label::Fact)));
    assert_eq!((n.value(375), d.pid(4).unwrap().value(0xFFC), d.pid(0x10).unwrap().value(0xF6)), (Some(1500.0), Some(-1.0), Some(-20.0)));
    assert_eq!((d.pid(8).unwrap().label, d.pid(8).unwrap().scale_label), (Label::Inference, Some(Label::Fact)));
    assert_eq!(d.pid(0x24).unwrap().bits.iter().map(|b| b.0).collect::<Vec<_>>(), [2, 3, 4, 5, 6, 7]);
    for c in Capability::ALL.into_iter().filter(|c| *c != Capability::Dcl) {
        assert!(!x.profile.has(c), "{c}");
    }
    assert!(x.profile.key_cycle.is_none() && x.profile.self_test.is_none() && x.profile.engine.is_none());

    let z = StrategyLedger::parse(cbaza(), CBAZA_SOURCE, &[]).unwrap_or_else(|r| panic!("{r}"));
    let d = z.profile.dcl.as_ref().expect("dcl profile");
    assert_eq!((d.cart_baud, d.go_cart_ccr, d.row_limit, d.command_table, d.status_table, d.pid_table), (9600, 0x92, 6, 0x5D6E, 0x5DA2, 0x5DDC));
    assert_eq!((d.faults.as_slice(), d.koeo.as_slice(), d.koer.as_slice(), d.koeo_list), (all, all, all, Some(DclList { at: 0x072A, end: 0x073E, width: Width::Word })));
    assert_eq!((d.koeo_release, d.sti), (Some(DclRelease::Restart), Some((DclSti::Ad { channel: 11, result: 0x0114, request_below: 559, open: 1023 }, Label::Fact))));
    assert_eq!((d.test_flags, d.engine_flags, d.steps), (Some(0x2A), Some(0xE1), Some(DclSteps { index: 0x1E1, koeo: 0x2E5C, koer: 0x2E78, code_output: 0x2C68 })));
    assert_eq!((d.pid_count, d.commands.len(), d.error_bits.len()), (Some(57), 17, 16));
    assert_eq!(d.pids.iter().map(|p| p.pid).collect::<Vec<_>>(), (1..=0x39).collect::<Vec<u8>>());
    // ZA0's advance PID is the low byte of a signed word: unsigned, 0-63.75 degrees.
    assert_eq!((d.pid(4).unwrap().signed, d.pid(4).unwrap().value(0xF8)), (None, Some(62.0)));
}

/// An undeclared capability is absent even when its section is present (§6.1); a ledger that
/// declares `dcl` and any other capability needs its signature, one that declares only `dcl`
/// does not (§4.19).
#[test]
fn dcl_section_without_the_capability_and_the_signature_rule() {
    let off = parse(&edit(x1l(), "capabilities = [\"dcl\"]", "capabilities = []")).unwrap_or_else(|r| panic!("{r}"));
    assert!(off.profile.dcl.is_none() && off.profile.capabilities.is_empty());
    refused(&edit(x1l(), "capabilities = [\"dcl\"]", "capabilities = [\"dcl\", \"phase\"]"), "identity.signature", "a ledger that declares a capability other than dcl needs its code signature");
}

/// One case per rule of §4.19, each naming the field.
#[test]
fn dcl_refusals_name_the_field() {
    let t = x1l();
    let page = "page          = { v = \"0x0900\", label = \"FACT\",";
    let cases: Vec<(String, &str, &str)> = vec![
        // A required key missing, or UNKNOWN.
        (edit(t, page, "# page"), "capability.dcl", "dcl needs dcl.page (FACT or INFERENCE)"),
        (edit(t, "pid_table     = { v = \"0x459A\", label = \"FACT\",", "pid_table     = { label = \"UNKNOWN\","), "capability.dcl", "dcl needs dcl.pid_table"),
        // The capability with no [dcl] section at all.
        (t[..t.find("# The DCL link").unwrap()].to_string(), "capability.dcl", "dcl needs [dcl] (§4.19)"),
        // Values.
        (edit(t, page, "page          = { v = \"0x0980\", label = \"FACT\","), "dcl.page", "0x0980 is not 0x0900"),
        (edit(t, page, "page          = { v = \"0x0A00\", label = \"FACT\","), "dcl.page", "0x0A00 is not 0x0900"),
        (edit(t, page, "page          = { v = \"0x0F00\", label = \"FACT\","), "dcl.page", "0x0F00 is not 0x0900"),
        (edit(t, page, "page          = { v = 2304, label = \"FACT\","), "dcl.page", "v is an address string"),
        (edit(t, "uart_baud     = { v = 2400,", "uart_baud     = { v = 9600,"), "dcl.uart_baud", "9600 is outside 2400-2400"),
        (edit(t, "cart_baud     = { v = 19200,", "cart_baud     = { v = 38400,"), "dcl.cart_baud", "38400 is not a CART rate"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 146,"), "dcl.go_cart_ccr", "does not select CART mode at 19200 baud"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 155,"), "dcl.go_cart_ccr", "does not select CART mode"),
        // Bits 3 and 0-1 right, but no reset bit (a UART-to-CART change needs it) or no interrupt.
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 19,"), "dcl.go_cart_ccr", "CCR 19 (0x13) does not select CART mode at 19200 baud with the reset and interrupt bits"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 131,"), "dcl.go_cart_ccr", "CCR 131 (0x83) does not select CART mode"),
        (edit(t, "go_cart_ccr   = { v = 147,", "go_cart_ccr   = { v = 256,"), "dcl.go_cart_ccr", "256 is outside 0-255"),
        (edit(t, "row_limit     = { v = 13,", "row_limit     = { v = 15,"), "dcl.row_limit", "15 is outside 1-14"),
        (edit(t, "faults        = { v = [19200, 9600, 4800, 2400],", "faults        = { v = [19200, 19200],"), "dcl.faults", "19200 is listed twice"),
        (edit(t, "faults        = { v = [19200, 9600, 4800, 2400],", "faults        = { v = [38400],"), "dcl.faults", "is not a CART rate"),
        // 2400 + 2^32 and -2^32 + 19200 are not 2400 and 19200.
        (edit(t, "faults        = { v = [19200, 9600, 4800, 2400],", "faults        = { v = [19200, 4294969696],"), "dcl.faults", "Int(4294969696) is not a CART rate"),
        (edit(t, "faults        = { v = [19200, 9600, 4800, 2400],", "faults        = { v = [-4294948096],"), "dcl.faults", "Int(-4294948096) is not a CART rate"),
        (edit(t, "faults        = { v = [19200, 9600, 4800, 2400],", "faults        = { v = [],"), "dcl.faults", "an empty rate list"),
        (edit(t, "koeo          = { v = [19200, 9600, 4800, 2400],", "koeo          = { v = 2400,"), "dcl.koeo", "v is an array of rates"),
        (edit(t, "koeo_width    = { v = \"byte\",", "# koeo_width"), "dcl.koeo_width", "missing: koeo_list, koeo_end and koeo_width go together"),
        (edit(t, "koeo_end      = { v = \"0x0396\",", "# koeo_end"), "dcl.koeo_end", "missing: koeo_list, koeo_end and koeo_width go together"),
        (edit(t, "koeo_end      = { v = \"0x0396\",", "koeo_end      = { v = \"0x0382\","), "dcl.koeo_end", "0x0382 does not end a list of byte entries from 0x0382"),
        (edit(t, "koeo_width    = { v = \"byte\",", "koeo_width    = { v = \"long\","), "dcl.koeo_width", "width is \"byte\" or \"word\""),
        (edit(t, "koeo_release  = { v = \"restart\",", "koeo_release  = { v = \"later\","), "dcl.koeo_release", "koeo_release is \"restart\" or \"none\""),
        (edit(t, "koer          = { v = [19200, 9600, 4800, 2400],", "koer          = { v = [19200, 1200],"), "dcl.koer", "Int(1200) is not a CART rate"),
        // sti.
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "sti           = { v = \"pin\", pin = 3,"), "dcl.sti", "v is the line's kind, \"hsi\" or \"ad\", not \"pin\""),
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "sti           = { v = \"hsi\", pin = 8,"), "dcl.sti.pin", "8 is outside 0-7"),
        (edit(t, "sti           = { v = \"hsi\", pin = 3, active = \"low\",", "sti           = { v = \"hsi\", pin = 3, active = \"down\","), "dcl.sti.active", "active is \"low\" or \"high\""),
        (edit(t, "sti           = { v = \"hsi\", pin = 3, active = \"low\",", "sti           = { v = \"hsi\", pin = 3,"), "dcl.sti.active", "missing: a \"hsi\" line needs pin, active"),
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "sti           = { v = \"hsi\", channel = 11, pin = 3,"), "dcl.sti.channel", "channel belongs to another kind of line than \"hsi\""),
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "sti           = { v = \"hsi\", colour = 3, pin = 3,"), "dcl.sti.colour", "unknown key 'colour'"),
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "sti           = { v = \"hsi\", pin = \"3\","), "dcl.sti.pin", "pin is an integer, not a"),
        // pause names the line, so [dcl] needs it.
        (edit(t, "sti           = { v = \"hsi\", pin = 3,", "# sti           = { v = \"hsi\", pin = 3,"), "dcl.pause", "pause names \"sti\", and [dcl] has no sti line"),
        // Groups that go together.
        (edit(t, "engine_flags  = { v = \"0x00E2\",", "# engine_flags  = { v = \"0x00E2\","), "dcl.engine_flags", "missing: test_flags and engine_flags go together"),
        (edit(t, "code_output   = { v = \"0x239E\",", "# code_output   = { v = \"0x239E\","), "dcl.code_output", "missing: test_index, koeo_steps, koer_steps and code_output go together"),
        // Values.
        (edit(t, "pid_count     = { v = 36,", "pid_count     = { v = 0,"), "dcl.pid_count", "0 is outside 1-255"),
        (edit(t, "pid_count     = { v = 36,", "pid_count     = { v = 35,"), "dcl.pids.p24", "PID 0x24 is past pid_count 35"),
        (edit(t, "exec_lock_mask = { v = \"0x8C0F\",", "exec_lock_mask = { v = \"0x8c0f\","), "dcl.exec_lock_mask", "is not a hex value written"),
        (edit(t, "exec_lock_mask = { v = \"0x8C0F\",", "exec_lock_mask = { v = 35855,"), "dcl.exec_lock_mask", "v is a hex string, not a integer"),
        (edit(t, "frame1_enable = { v = \"0x0FFF\",", "frame1_enable = { v = \"0x1FFF\","), "dcl.frame1_enable", "0x1FFF is above 0xFFF"),
        (edit(t, "override_gate_bit = { v = 4,", "override_gate_bit = { v = 16,"), "dcl.override_gate_bit", "16 is outside 0-15"),
        (edit(t, "uart_commands = { v = [\"0x82\", \"0x80\", \"0x04\"],", "uart_commands = { v = [\"0x82\", \"0x182\"],"), "dcl.uart_commands", "\"0x182\" is not a byte written \"0x82\""),
        (edit(t, "uart_commands = { v = [\"0x82\", \"0x80\", \"0x04\"],", "uart_commands = { v = [\"0x82\", \"0x82\"],"), "dcl.uart_commands", "\"0x82\" is listed twice"),
        (edit(t, "uart_commands = { v = [\"0x82\", \"0x80\", \"0x04\"],", "uart_commands = { v = [],"), "dcl.uart_commands", "a non-empty array of strings, not an empty one"),
        (edit(t, "pause         = { v = [\"power-on\", \"sti\"],", "pause         = { v = [\"power-on\", \"jumper\"],"), "dcl.pause", "\"jumper\" is not a way back"),
        // [dcl.commands] and [dcl.error_bits].
        (edit(t, "c26 = {", "c2G = {"), "dcl.commands.c2G", "a command key is c and two lowercase hex digits"),
        (edit(t, "args = \"none\", reply = \"codes\", label = \"FACT\", src = \"X1L 446b;", "args = \"none\", reply = \"list\", label = \"FACT\", src = \"X1L 446b;"), "dcl.commands.c26.reply", "reply is one of status, codes, pid_values, dmr_bytes, mixed, map, none, not \"list\""),
        (edit(t, "args = \"none\", reply = \"codes\", label = \"FACT\", src = \"X1L 446b;", "args = \"none\", label = \"FACT\", src = \"X1L 446b;"), "dcl.commands.c26.reply", "missing"),
        (edit(t, "b15 = {", "b16 = {"), "dcl.error_bits.b16", "an error-word bit key is b0 to b15"),
        (edit(t, "c01 = { v = \"clear the error word", "c01 = { v = 1, w = \"clear the error word"), "dcl.commands.c01", "v is the command's meaning, not a"),
        (edit(t, "args = \"none\", reply = \"codes\", label = \"FACT\", src = \"X1L 446b;", "args = \"none\", reply = 26, label = \"FACT\", src = \"X1L 446b;"), "dcl.commands.c26.reply", "reply is a string, not a"),
        (edit(t, "b0  = { v = \"RAM write (43): address-low parity\",", "b0  = { v = 0,"), "dcl.error_bits.b0", "v is the bit's name, not a"),
        (t.replacen("[dcl]\n", "[dcl]\nerror_bits = 1\n", 1).replacen("[dcl.error_bits]\n", "[dcl.error_bits_gone]\n", 1), "dcl.error_bits", "error_bits is a [dcl.error_bits] section"),
        (edit(t, "b15 = {", "b015 = {"), "dcl.error_bits.b015", "an error-word bit key is b0 to b15"),
        // [dcl.pids] units, scales and bits.
        (edit(t, "unit = \"rpm\", scale = 4,", "unit = \"revs\", scale = 4,"), "dcl.pids.p01.unit", "unit \"revs\" is not one the loader knows"),
        (edit(t, "unit = \"rpm\", scale = 4,", "unit = \"rpm\","), "dcl.pids.p01", "unit and scale go together"),
        (edit(t, "unit = \"rpm\", scale = 4,", "unit = \"rpm\", scale = 0,"), "dcl.pids.p01.scale", "scale is a non-zero number"),
        (edit(t, "unit = \"rpm\", scale = 4, scale_label = \"FACT\",", "unit = \"rpm\", scale = 4,"), "dcl.pids.p01.scale_label", "missing: a scale needs its label"),
        (edit(t, "unit = \"rpm\", scale = 4, scale_label = \"FACT\",", "unit = \"rpm\", scale = 4, scale_label = \"SURE\","), "dcl.pids.p01.scale_label", "label is FACT, INFERENCE or UNKNOWN"),
        (edit(t, "scale = 0.25, scale_label = \"FACT\", signed = 12,", "scale = 0.25, scale_label = \"FACT\", signed = 16,"), "dcl.pids.p04.signed", "signed is 8 (a signed byte) or 12"),
        (edit(t, "p02 = { v = \"none (always 0)\",", "p02 = { v = \"none (always 0)\", signed = 8,"), "dcl.pids.p02.signed", "signed needs a scale"),
        (edit(t, "bits = { b2 = \"MAP/BP frequency missing\",", "bits = { b12 = \"MAP/BP frequency missing\","), "dcl.pids.p24.bits.b12", "a bit key is b0 to b11"),
        (edit(t, "bits = { b2 = \"MAP/BP frequency missing\",", "unit = \"1\", scale = 1, scale_label = \"FACT\", bits = { b2 = \"MAP/BP frequency missing\","), "dcl.pids.p24.bits", "a bitmap PID has bits, not a scale"),
        (edit(t, "bits = { b2 = \"MAP/BP frequency missing\",", "bits = { b2 = 2,"), "dcl.pids.p24.bits.b2", "a bit's name is a string, not a"),
        (edit(t, "p02 = { v = \"none (always 0)\",", "p02 = { v = \"none (always 0)\", bits = 3,"), "dcl.pids.p02.bits", "bits is an inline table { b5 = \"name\" }, not a"),
        (edit(t, "unit = \"rpm\", scale = 4,", "unit = \"rpm\", scale = 4, offset = \"-40\","), "dcl.pids.p01.offset", "offset is a number, not"),
        (edit(t, "unit = \"rpm\", scale = 4, scale_label = \"FACT\",", "unit = \"rpm\", scale = 4, scale_label = 1,"), "dcl.pids.p01.scale_label", "scale_label is a string, not a"),
        // Keys.
        (edit(t, "[dcl]\n", "[dcl]\nbaud = { v = 1, label = \"FACT\", src = \"x\" }\n"), "dcl.baud", "unknown key 'baud'"),
        (edit(t, "[dcl]\n", "[dcl]\nmystery = 1\n"), "dcl.mystery", "unknown key 'mystery'"),
        (edit(t, "p01 = { v = \"engine speed (N)\"", "p1 = { v = \"engine speed (N)\""), "dcl.pids.p1", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p01 = { v = \"engine speed (N)\"", "p00 = { v = \"engine speed (N)\""), "dcl.pids.p00", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p0b = { v = \"IVCAL", "p0B = { v = \"IVCAL"), "dcl.pids.p0B", "a PID key is p and two lowercase hex digits"),
        (edit(t, "p05 = { v = \"IACT: A/D channel 9 (air charge temperature)\",", "p05 = { v = 5,"), "dcl.pids.p05", "v is the PID's name"),
        (edit(t, "p05 = { v = \"IACT: A/D channel 9 (air charge temperature)\", unit = \"A/D counts\", scale = 1, scale_label = \"FACT\", label = \"FACT\",", "p05 = { v = \"IACT\", unit = \"A/D counts\", scale = 1, scale_label = \"FACT\", label = \"GUESS\","), "dcl.pids.p05.label", "label is FACT, INFERENCE or UNKNOWN"),
        (edit(t, "label = \"FACT\", src = \"X1L [0112] word >> 6; KOEO codes 54/64 at 1020/5 counts; research/06-diagnostics/dcl-research/resolved/pids.md section 2\" }", "label = \"FACT\" }"), "dcl.pids.p05.src", "a FACT or INFERENCE field needs a src"),
        // A field without a label, and a bare value.
        (edit(t, "row_limit     = { v = 13, label = \"FACT\",", "row_limit     = { v = 13,"), "dcl.row_limit.label", "missing"),
        (edit(t, "row_limit     = { v = 13, label = \"FACT\", src = \"research/06-diagnostics/dcl-research/cart-register-map.md section 7, command 41: X1L 42a8-42c6 stores 13 map bytes per frame row\" }", "row_limit     = 13"), "dcl.row_limit", "a field is an inline table"),
    ];
    for (text, field, reason) in &cases {
        refused(text, field, reason);
    }
    // A rule on the values also holds with the capability off: the section is always checked.
    let off = edit(x1l(), "capabilities = [\"dcl\"]", "capabilities = []");
    refused(&edit(&off, "row_limit     = { v = 13,", "row_limit     = { v = 15,"), "dcl.row_limit", "15 is outside 1-14");
}

/// `uart_baud` is optional (a strategy that starts in CART mode has no UART phase): absent or
/// UNKNOWN, the profile loads without it. A word list ends on a whole word.
#[test]
fn uart_baud_optional_and_word_list_end() {
    let x = |text: &str| parse(text).unwrap_or_else(|r| panic!("{r}")).profile.dcl.expect("dcl profile");
    let line = x1l().lines().find(|l| l.starts_with("uart_baud ")).unwrap();
    assert_eq!(x(&edit(x1l(), line, "")).uart_baud, None);
    assert_eq!(x(&edit(x1l(), "uart_baud     = { v = 2400, label = \"FACT\",", "uart_baud     = { label = \"UNKNOWN\",")).uart_baud, None);
    // An "ad" line whose open level would request the self-test, and an A/D channel that is not
    // converted.
    let za = |from: &str, to: &str, field: &str, reason: &str| match StrategyLedger::parse(&edit(cbaza(), from, to), CBAZA_SOURCE, &[]) {
        Ok(_) => panic!("{field}: loaded"),
        Err(r) => assert!(r.problems.iter().any(|p| p.field == field && p.reason.contains(reason)), "{field} / {reason}:\n{r}"),
    };
    za("request_below = 559, open = 1023", "request_below = 559, open = 558", "dcl.sti.open", "open 558 is below request_below 559: it would request the self-test");
    za("channel = 11, result", "channel = 13, result", "dcl.sti.channel", "13 is outside 0-12");
    za("channel = 11, result = \"0x0114\",", "channel = 11, result = 276,", "dcl.sti.result", "result is an address string");
    za("override_arm_value = { v = \"0xB2\",", "# override_arm_value = { v = \"0xB2\",", "dcl.override_arm_value", "missing: override_arm and override_arm_value go together");
    za("uart05        = { v = [\"0x08B9\", \"0x08BA\"],", "uart05        = { v = [\"0x08B9\"],", "dcl.uart05", "uart05 is the pair of KAM bytes (A, B), not 1 addresses");
    za("uart05        = { v = [\"0x08B9\", \"0x08BA\"],", "uart05        = { v = [\"0x08B9\", \"KAM\"],", "dcl.uart05", "\"KAM\" is not an address");
    let z = edit(cbaza(), "koeo_end      = { v = \"0x073E\",", "koeo_end      = { v = \"0x073D\",");
    match StrategyLedger::parse(&z, CBAZA_SOURCE, &[]) {
        Ok(_) => panic!("loaded"),
        Err(r) => assert!(r.problems.iter().any(|p| p.field == "dcl.koeo_end" && p.reason.contains("0x073D does not end a list of word entries from 0x072A")), "{r}"),
    }
}

/// A PID's offset is added after the scale (`value = sent × scale + offset`; neither research
/// ledger sets one), and the error word's lock and gate tests: RAM execution is locked when any
/// bit of `exec_lock_mask` is set, not only when all are (one lock bit alone already locks; the
/// strategy then sets the whole mask, X1L `6e50-6e8a`, ZA0 `8c64-8c90`).
#[test]
fn pid_offset_and_error_word_tests() {
    let x = parse(&edit(x1l(), "unit = \"rpm\", scale = 4,", "unit = \"rpm\", scale = 4, offset = -40,")).unwrap_or_else(|r| panic!("{r}"));
    let d = x.profile.dcl.as_ref().unwrap();
    assert_eq!((d.pid(1).unwrap().offset, d.pid(1).unwrap().value(375)), (-40.0, Some(1460.0)));
    let x = parse(x1l()).unwrap();
    let d = x.profile.dcl.as_ref().unwrap();
    assert_eq!(d.pid(1).unwrap().offset, 0.0);
    let locked: Vec<Option<bool>> = [0x0001, 0x0008, 0x0400, 0x0800, 0x8000, 0x8C0F, 0x0000, 0x1000, 0x7000, 0x03F0].iter().map(|&w| d.exec_locked(w)).collect();
    assert_eq!(locked, [true, true, true, true, true, true, false, false, false, false].map(Some));
    assert_eq!((d.overrides_gated(0x0010), d.overrides_gated(0xFFEF), d.overrides_gated(0xAC1F)), (Some(true), Some(false), Some(true)));
}
