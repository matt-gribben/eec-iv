//! Generated file slots, no corpus or strategy ledger needed.
use std::process::Command;

#[test]
fn missing_image_prints_the_same_usage_as_help_on_stderr() {
    let dis = env!("CARGO_BIN_EXE_eec-dis");
    let help = Command::new(dis).arg("--help").output().unwrap();
    assert!(help.status.success() && help.stderr.is_empty());
    assert!(help.stdout.starts_with(b"usage: eec-dis "));
    for args in [&[][..], &["--asm"]] {
        let out = Command::new(dis).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, help.stdout);
    }
}

fn dis(image: &[u8], args: &[&str], ok: bool) -> String {
    // Tests can run concurrently. Each test has its own thread.
    let path = std::env::temp_dir().join(format!("eec-dis-{}-{:?}.bin", std::process::id(), std::thread::current().id()));
    let mut file = std::fs::File::create_new(&path).unwrap();
    std::io::Write::write_all(&mut file, image).unwrap();
    drop(file);
    let out = Command::new(env!("CARGO_BIN_EXE_eec-dis")).arg(&path).args(args).output().unwrap();
    std::fs::remove_file(path).unwrap();
    let err = String::from_utf8(out.stderr).unwrap();
    if ok {
        assert!(out.status.success(), "{args:?}: {err}");
    } else {
        assert!(matches!(out.status.code(), Some(1 | 2)), "{args:?}: {err}");
        assert!(!err.is_empty() && !err.contains("panicked"), "{args:?}: {err}");
    }
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn compact_slots_follow_the_supplied_cpu_banks() {
    // The short second slot is bank A, not bank 1. Its end adjoins bank 9.
    let mut image = vec![0xff; 0x36000];
    image[0x19fff] = 0xf4;
    image[0x1a000] = 0xf5;
    image[0x28000] = 0xf6;
    for (start, prefix) in [("a:dfff", "a:dfff: f4"), ("9:2000", "9:2000: f5"), ("8:2000", "8:2000: f6")] {
        let text = dis(&image, &["--short-bank", "a", start, "1", "--bank-map", "0,A,9,8"], true);
        assert!(text.lines().any(|l| l.starts_with(prefix)), "{text}");
    }
    // A short first slot shifts the start of the second slot to 0xC000.
    image[0xc000] = 0xf7;
    let asm = dis(&image, &["--asm", "--bank-map", "9,8,0,1", "--short-bank", "9", "8:2000", "1"], true);
    // The assembler can use a byte directive for an opcode without a mnemonic.
    assert!(asm.starts_with("; bank 8\n") && asm.contains("; 2000: f7"), "{asm}");
}

#[test]
fn full_slots_and_unbanked_images_still_work() {
    let mut image = vec![0xff; 0x38000];
    image[0x1c000] = 0xf6;
    let text = dis(&image, &["2000", "1", "--bank-map", "0,1,8,9"], true);
    assert!(text.lines().any(|l| l.starts_with("8:2000: f6")), "{text}");
    let plain = dis(&image[..0x8000], &["2000", "1"], true);
    assert!(plain.starts_with("2000: ff"), "{plain}");
}

#[test]
fn malformed_or_ambiguous_layouts_do_not_panic_or_guess() {
    let image = vec![0xff; 0x36000];
    for args in [
        &[][..],
        &["--bank-map"],
        &["--short-bank", "1"],
        &["--bank-map", "0,1,8,9"],
        &["--bank-map", "0,1,8,9", "--short-bank"],
        &["--bank-map", "0,1,8,9", "--short-bank", "4"],
        &["--bank-map", "0,1,8,8", "--short-bank", "1"],
        &["--bank-map", "0,1,8,10", "--short-bank", "1"],
        &["--bank-map", "0,1,8,9,A", "--short-bank", "A"],
        &["--bank-map", "0,1,8,9", "--short-bank", "1", "--short-bank", "9"],
    ] {
        dis(&image, args, false);
    }
    dis(&image[..0x8000], &["2000", "bad-count"], false);
    dis(&image[..0x8000], &["z:2000"], false);
}
