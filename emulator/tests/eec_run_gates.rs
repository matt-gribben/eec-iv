//! P6 (eec-run half): the command-line runner's capability gates (`CONSUMERS`: "eec-run
//! --prerun" for key_cycle, "eec-run --a9l-koeo" for self_test and bench). An image with no
//! verified ledger is refused with exit code 2 and the gate's text; the verified A9L runs.
mod common;

use std::process::Command;

fn eec_run(rom: &std::path::Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_eec-run")).env_remove("EEC_LEDGERS_DIR").arg(rom).args(args).output().expect("eec-run starts");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn eec_run_refuses_koeo_and_prerun_without_their_profiles() {
    const A9P: &str = "d444a58c/roms/A9P.BIN";
    const A9L: &str = "GUFB/roms/A9L.bin";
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

/// `--write-ledger` (ledger-format.md §14.12): on a temp copy of A9L, with the repository's
/// ledgers, eec-run writes an extends ledger of GUFB beside the copy, prints its path and exits 0;
/// a second run is refused (exit 1) and writes nothing; with no ledgers a second copy gets a
/// base ledger and its code signature.
#[test]
fn write_ledger_flag() {
    let Some(bytes) = common::a9l_image() else { return };
    let dir = std::env::temp_dir().join(format!("eec-run-write-ledger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("A9L-copy.bin"), &bytes).unwrap();
    std::fs::write(dir.join("A9L-base.bin"), &bytes).unwrap();
    let run = |rom: &str, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_eec-run")).env_remove("EEC_LEDGERS_DIR").arg(dir.join(rom)).args(args).output().expect("eec-run starts");
        (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let ledgers = common::corpus();
    let ledgers = ledgers.to_str().unwrap();
    let (code, out, err) = run("A9L-copy.bin", &["--ledgers", ledgers, "--write-ledger"]);
    assert_eq!(code, 0, "{out}{err}");
    let written = dir.join("A9L-copy.ledger.toml");
    assert!(out.contains(&format!("ledger written (extends): {}\n", written.display())), "{out}");
    assert!(std::fs::read_to_string(&written).unwrap().contains("extends = \"v3-2c550ab8f545f046\""));
    let (code, _, err) = run("A9L-copy.bin", &["--ledgers", ledgers, "--write-ledger"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains(&format!("a ledger is already beside the image: {}", written.display())), "{err}");
    let (code, out, err) = run("A9L-base.bin", &["--no-ledgers", "--write-ledger"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("ledger written (base): {}\n", dir.join("A9L-base.ledger.toml").display())), "{out}");
    assert!(dir.join("A9L-base.code.sig").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A relative ROM path finds the ledger beside the file as an absolute one does (ledger-format.md
/// §5.1), with no ledger folder: a bare name from inside `roms/`, and `roms/<file>` from the
/// strategy folder (whose name the folder check reads).
#[test]
fn relative_rom_path_finds_its_ledger_beside() {
    if common::a9l_image().is_none() {
        return;
    }
    let gufb = common::corpus().join("GUFB");
    for (dir, rom) in [(gufb.join("roms"), "A9L.bin"), (gufb.clone(), "roms/A9L.bin")] {
        let out = Command::new(env!("CARGO_BIN_EXE_eec-run")).current_dir(&dir).env_remove("EEC_LEDGERS_DIR").args([rom, "--no-ledgers", "--seconds", "0.01"]).output().expect("eec-run starts");
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(0), "{stderr}");
        assert!(stdout.contains("ledger: GUFB (A9L) (v3-2c550ab8f545f046)\n"), "{rom} from {}: {stdout}{stderr}", dir.display());
    }
}

/// EDIS E4 S3: eec-run finds the ledger beside ANY1.bin and prints the codes it decodes from
/// HSO 9, the fast block's digits put back in order; `--hsi F7` grounds STI (HSI 3). The debug
/// binary, so it stays off the release stream.
#[test]
fn eec_run_decodes_any1_codes_from_hso() {
    const ANY1: &str = "58665f2f/roms/ANY1.bin";
    if common::required(ANY1).is_none() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_eec-run"))
        .env_remove("EEC_LEDGERS_DIR")
        .arg(common::corpus().join(ANY1))
        .args(["--hsi", "F7", "--seconds", "60"])
        .output()
        .expect("eec-run starts");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("STO (HSO 9):"), "{text}");
    assert!(text.contains("on-demand [159, 121, 522, 539, 226, 565, 556] | continuous [512]"), "{text}");
    assert!(!text.contains("HSO command log full"), "{text}");
}
