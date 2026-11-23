//! No ledger and no code signature is compiled into eec-run or eec-dis (`ledger-beside-rom.md`
//! D15), and no source file of the workspace embeds a research or ROM file. The check runs on
//! the binaries of the profile the suite runs in, so `--release` checks the release binaries.

mod embedded;

use std::path::{Path, PathBuf};
use std::process::Command;

/// The first line of what `bin` writes when run with `args` (stdout, else stderr).
fn first_line(bin: &str, args: &[&str]) -> String {
    let out = Command::new(bin).args(args).env_remove("EEC_LEDGERS_DIR").output().unwrap();
    let text = if out.stdout.is_empty() { out.stderr } else { out.stdout };
    String::from_utf8(text).unwrap().lines().next().expect("a usage line").to_string()
}

#[test]
fn the_cli_binaries_embed_no_ledger() {
    let root = embedded::repo_ledgers(env!("CARGO_MANIFEST_DIR"));
    let needles = embedded::needles(&root);
    for bin in [env!("CARGO_BIN_EXE_eec-run"), env!("CARGO_BIN_EXE_eec-dis")] {
        // Run with no argument, each prints its usage, whose first line is in the binary.
        let usage = first_line(bin, &[]);
        assert!(usage.starts_with("usage: "), "{bin}: {usage}");
        embedded::check_binary(Path::new(bin), usage.as_bytes(), &needles);
    }
}

/// The text of every `include_str!(…)` and `include_bytes!(…)` call in `text`.
fn include_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for mac in [concat!("include_", "str!("), concat!("include_", "bytes!(")] {
        let mut rest = text;
        while let Some(i) = rest.find(mac) {
            let after = &rest[i + mac.len()..];
            let mut depth = 1;
            let end = after
                .char_indices()
                .find(|&(_, c)| {
                    depth += match c {
                        '(' => 1,
                        ')' => -1,
                        _ => 0,
                    };
                    depth == 0
                })
                .map_or(after.len(), |(j, _)| j);
            out.push(after[..end].to_string());
            rest = &after[end..];
        }
    }
    out
}

/// No `.rs` file of the workspace (the crates' sources, tests and examples) embeds a file of the
/// research tree or a ROM, and no build script names the research tree.
#[test]
fn no_source_embeds_a_research_file() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for d in ["src", "tests", "examples", "bench/src", "bench/tests", "ui/src", "ui/tests"] {
        walk(&root.join(d), &mut files);
    }
    assert!(files.len() > 50, "{} files", files.len());
    let mut bad = Vec::new();
    let mut seen = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        for arg in include_args(&text) {
            seen += 1;
            if arg.contains("research/") || arg.contains("roms/") {
                bad.push(format!("{}: {arg}", f.strip_prefix(&root).unwrap().display()));
            }
        }
    }
    assert!(seen > 0, "the scan finds the includes that are allowed (routines, test data)");
    assert!(bad.is_empty(), "embedded research or ROM files:\n{}", bad.join("\n"));
    for b in ["build.rs", "bench/build.rs", "ui/build.rs"] {
        if let Ok(text) = std::fs::read_to_string(root.join(b)) {
            assert!(!text.contains("research/"), "{b} names the research tree");
        }
    }
}
