//! P6 (eec-run half): the command-line runner's capability gates (`CONSUMERS`: "eec-run
//! --prerun" for key_cycle, "eec-run --a9l-koeo" for self_test and bench). An image with no
//! verified ledger is refused with exit code 2 and the gate's text; the verified A9L runs.
mod common;

use std::process::Command;

fn eec_run(rom: &std::path::Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_eec-run")).arg(rom).args(args).output().expect("eec-run starts");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn eec_run_refuses_koeo_and_prerun_without_their_profiles() {
    const A9P: &str = "public/eec-iv/eecanalyzer/GUF1/A9P.BIN";
    const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";
    if common::required(A9P).is_none() || common::required(A9L).is_none() {
        return;
    }
    let a9p = common::corpus().join(A9P);
    let (code, err) = eec_run(&a9p, &["--a9l-koeo", "--seconds", "0.05"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--a9l-koeo needs a bench and a self-test profile"), "{err}");
    let (code, err) = eec_run(&a9p, &["--a9l-koeo", "--prerun", "0.05", "--seconds", "0.05"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("--prerun needs a key-cycle profile"), "{err}");
    // The verified A9L has every profile and runs.
    let a9l = common::corpus().join(A9L);
    let (code, err) = eec_run(&a9l, &["--a9l-koeo", "--prerun", "0.05", "--seconds", "0.05"]);
    assert_eq!(code, 0, "{err}");
}
