//! Assembler: `eec-asm <src.s> -o <out> [--format image|bin] [--list <file>]`
//!
//! Syntax: `docs/plans/assembler.md` §3 (the syntax `eec-dis --asm` prints). `image` (the
//! default) writes a 56 KB image of 0x2000-0xFFFF, gaps 0xFF, that `eec-run` and the UI load
//! like any ROM; `bin` writes the bytes from the lowest to the highest address emitted.
use eec_emu::asm::assemble_file;
use std::path::PathBuf;
use std::process::exit;

const USAGE: &str = "usage: eec-asm <src.s> -o <out> [--format image|bin] [--list <file>]";

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut src, mut out, mut list, mut format) = (None, None, None, "image".to_string());
    while let Some(a) = args.next() {
        let mut value = |name: &str| {
            args.next().unwrap_or_else(|| {
                eprintln!("{name} needs a value\n{USAGE}");
                exit(2)
            })
        };
        match a.as_str() {
            "-o" => out = Some(PathBuf::from(value("-o"))),
            "--list" => list = Some(PathBuf::from(value("--list"))),
            "--format" => format = value("--format"),
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ if src.is_none() && !a.starts_with('-') => src = Some(PathBuf::from(a)),
            _ => {
                eprintln!("unexpected argument `{a}`\n{USAGE}");
                exit(2)
            }
        }
    }
    let (Some(src), Some(out)) = (src, out) else {
        eprintln!("{USAGE}");
        exit(2)
    };
    let prog = assemble_file(&src).unwrap_or_else(|errs| {
        for e in &errs {
            eprintln!("{e}");
        }
        eprintln!("{} error{}", errs.len(), if errs.len() == 1 { "" } else { "s" });
        exit(1)
    });
    let bytes = match format.as_str() {
        "image" => prog.to_image().unwrap_or_else(|e| {
            eprintln!("{e} (use --format bin)");
            exit(1)
        }),
        "bin" => prog.to_bin(),
        f => {
            eprintln!("unknown format `{f}`\n{USAGE}");
            exit(2)
        }
    };
    let write = |p: &PathBuf, b: &[u8]| {
        std::fs::write(p, b).unwrap_or_else(|e| {
            eprintln!("{}: {e}", p.display());
            exit(1)
        })
    };
    write(&out, &bytes);
    if let Some(l) = &list {
        write(l, prog.listing_text().as_bytes());
    }
    match prog.extent() {
        Some((lo, hi)) => eprintln!("{:?}: 0x{lo:04x}-0x{hi:04x}, {} bytes written to {}", prog.cpu, bytes.len(), out.display()),
        None => eprintln!("{:?}: nothing emitted, {} bytes written to {}", prog.cpu, bytes.len(), out.display()),
    }
}
