//! No ledger and no code signature is compiled into eec-bench (`ledger-beside-rom.md` D15). The
//! check runs on the binary of the profile the suite runs in.

#[path = "../../tests/embedded/mod.rs"]
mod embedded;

#[test]
fn the_bench_binary_embeds_no_ledger() {
    let root = embedded::repo_ledgers(env!("CARGO_MANIFEST_DIR"));
    let needles = embedded::needles(&root);
    let bin = env!("CARGO_BIN_EXE_eec-bench");
    let out = std::process::Command::new(bin).arg("--help").env_remove("EEC_LEDGERS_DIR").output().unwrap();
    let usage = String::from_utf8(out.stdout).unwrap().lines().next().expect("the usage").to_string();
    assert!(usage.starts_with("usage: eec-bench"), "{usage}");
    embedded::check_binary(std::path::Path::new(bin), usage.as_bytes(), &needles);
}
