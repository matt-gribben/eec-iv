//! `[scan]` (ledger-format §4.20, scan-tool plan SC3): RUTH's section read, and one refusal per
//! rule, each naming its field.

use eec_emu::defs::Refusal;
use eec_emu::ledger::{Capability, ScanProtocol, StrategyLedger};

const RUTH_SOURCE: &str = "research/09-calibrations/ATAFF/ledger.toml";

fn ruth() -> &'static str {
    static T: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    T.get_or_init(|| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(RUTH_SOURCE)).unwrap())
}

fn sig() -> &'static [u8] {
    static S: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    S.get_or_init(|| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations/ATAFF/code.sig")).unwrap())
}

fn parse(text: &str) -> Result<StrategyLedger, Refusal> {
    StrategyLedger::parse(text, RUTH_SOURCE, sig())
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

#[test]
fn ruths_scan_section_reads() {
    let l = parse(ruth()).unwrap_or_else(|e| panic!("{e}"));
    assert!(l.profile.has(Capability::Scan));
    let s = l.profile.scan.as_ref().unwrap();
    assert_eq!((s.protocol, s.pid_file.as_str()), (ScanProtocol::J1979Pwm, "j1979-pids"));
    assert_eq!(s.modes, [1, 2, 3, 4, 7]);
    assert_eq!(s.physical, [0x03, 0x13, 0x31, 0x32, 0x33, 0x3F, 0xB1]);
}

#[test]
fn scan_refusals_name_the_field() {
    let t = ruth();
    let modes = "modes    = { v = [1, 2, 3, 4, 7],";
    let scp = t.find("[machine.scp]").unwrap();
    let after = scp + t[scp..].find("\n\n").unwrap();
    let no_scp = format!("{}{}", &t[..scp], &t[after..]);
    for (text, field, reason) in [
        (no_scp, "scan.bus", "needs [machine.scp]"),
        (edit(t, "bus      = \"scp\"", "bus      = \"can\""), "scan.bus", "bus is \"scp\""),
        (edit(t, "bus      = \"scp\"\n", ""), "scan.bus", "no bus"),
        (edit(t, "protocol = { v = \"j1979-pwm\",", "protocol = { v = \"j1850\","), "scan.protocol", "protocol is one of"),
        (edit(t, "pid_file = { v = \"j1979-pids\",", "pid_file = { v = \"J1979 PIDs\","), "scan.pid_file", "lower-case"),
        (edit(t, modes, "modes    = { v = [1, 16],"), "scan.modes", "each mode is 1 to 15"),
        (edit(t, modes, "modes    = { v = [],"), "scan.modes", "a list of 1 to 64 modes"),
        (edit(t, "physical = { v = [3, 19,", "physical = { v = [3, 256,"), "scan.physical", "each mode is 1 to 255"),
    ] {
        refused(&text, field, reason);
    }
    // The capability with no [scan].
    let at = t.find("\n[scan]\n").unwrap();
    let end = at + 1 + t[at + 1..].find("\n\n").unwrap();
    refused(&format!("{}{}", &t[..at], &t[end..]), "capability.scan", "scan needs [scan]");
    // An unknown key.
    match parse(&edit(t, "bus      = \"scp\"", "bus      = \"scp\"\nnode     = 16")) {
        Ok(_) => panic!("an unknown key loaded"),
        Err(r) => assert!(r.problems.iter().any(|p| p.field.starts_with("scan")), "{r}"),
    }
}
