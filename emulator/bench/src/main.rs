//! `eec-bench [<rom.bin>] [--script <file.jsonl>]`
//!
//! Drives the emulator with JSON lines: one request per line on stdin (or from the script file),
//! one response per line on stdout. With a ROM argument the image is loaded first and the load
//! response is the first output line. See `emulator/bench/README.md`.
//!
//! Exit status: 0 when every request succeeded, 3 when any response had `"ok":false`, 1 when the
//! ROM or script cannot be read or the ROM does not load, 2 for bad arguments.
use eec_bench::{base_dir, response_json, serve, Served};
use eec_emu::session::{Command, Session};
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::exit;

const USAGE: &str = "usage: eec-bench [<rom.bin>] [--script <file.jsonl>]
  Reads one JSON request per line from stdin (or the script) and writes one JSON response per line.
  Example: echo '{\"cmd\":\"run\",\"seconds\":2}' | eec-bench A9L.bin
  Protocol and commands: emulator/bench/README.md";

fn main() {
    let mut rom: Option<PathBuf> = None;
    let mut script: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--script" => match args.next() {
                Some(p) => script = Some(p.into()),
                None => usage_error("--script needs a file"),
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            s if s.starts_with('-') => usage_error(&format!("unknown option {s}")),
            s if rom.is_none() => rom = Some(s.into()),
            s => usage_error(&format!("unexpected argument {s}")),
        }
    }
    let mut session = Session::new();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut failed = false;
    if let Some(path) = &rom {
        let image = std::fs::read(path).unwrap_or_else(|e| {
            eprintln!("error: cannot read {}: {e}", path.display());
            exit(1)
        });
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let r = session.execute(Command::Load { name, image });
        let ok = r.is_ok();
        let _ = writeln!(out, "{}", response_json(Some("load"), None, &r));
        let _ = out.flush();
        if !ok {
            exit(1);
        }
    }
    let result: io::Result<Served> = match &script {
        Some(p) => {
            let f = std::fs::File::open(p).unwrap_or_else(|e| {
                eprintln!("error: cannot read {}: {e}", p.display());
                exit(1)
            });
            serve(&mut session, BufReader::new(f), &mut out, &base_dir(Some(p)))
        }
        None => serve(&mut session, io::stdin().lock(), &mut out, &base_dir(None)),
    };
    match result {
        Ok(s) => failed |= s.errors > 0,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {}
        Err(e) => {
            eprintln!("error: {e}");
            exit(1);
        }
    }
    exit(if failed { 3 } else { 0 });
}

fn usage_error(msg: &str) -> ! {
    eprintln!("error: {msg}\n{USAGE}");
    exit(2)
}
