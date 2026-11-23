//! No ledger and no code signature is compiled into eec-ui (`ledger-beside-rom.md` D15). The
//! binary is read, never run. The check runs on the binary of the profile the suite runs in.

#[path = "../../tests/embedded/mod.rs"]
mod embedded;

/// A gate tooltip the app returns by reference (`gates.rs`): a literal the binary must hold, so
/// the check reads the right file. (A short literal copied into a `String` may be built from
/// immediate stores and not appear as one run of bytes.)
const CONTROL: &str = "No engine profile for this strategy";

#[test]
fn the_ui_binary_embeds_no_ledger() {
    let root = embedded::repo_ledgers(env!("CARGO_MANIFEST_DIR"));
    let needles = embedded::needles(&root);
    embedded::check_binary(std::path::Path::new(env!("CARGO_BIN_EXE_eec-ui")), CONTROL.as_bytes(), &needles);
}
