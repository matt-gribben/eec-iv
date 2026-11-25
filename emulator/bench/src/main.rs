//! `eec-bench [--ledgers <dir> | --no-ledgers] [<rom.bin>] [--script <file.jsonl>]` or
//! `eec-bench [--ledgers <dir> | --no-ledgers] --replay <log.jsonl>`
//!
//! Drives the emulator with JSON lines: one request per line on stdin (or from the script file),
//! one response per line on stdout. With a ROM argument the image is loaded first and the load
//! response is the first output line. `--replay` runs a saved command log in a fresh session and
//! stops at the first command that fails. `--ledgers` loads the strategy ledgers in a directory
//! first (as the `ledgers` request does), and its response is the first output line. Without it
//! the session uses the default folder (`EEC_LEDGERS_DIR`, empty: none; else the repository's
//! `research/09-calibrations` found above the current directory or the executable), read
//! tolerantly and logged for replay, with no response line; `--no-ledgers` uses none, logged as
//! a `ledgers` request with `dir: null`. No ledger is built into the program. See
//! `emulator/bench/README.md`.
//!
//! Exit status: 0 when every request succeeded, 3 when any response had `"ok":false`, 1 when the
//! ROM or script cannot be read or the ROM does not load, 2 for bad arguments.
use eec_bench::{base_dir, replay, response_json, serve, Served};
use eec_emu::session::{Command, Session};
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::exit;

const USAGE: &str = "usage: eec-bench [--ledgers <dir> | --no-ledgers] [<rom.bin>] [--script <file.jsonl>]
       eec-bench [--ledgers <dir> | --no-ledgers] --replay <log.jsonl>
  Reads one JSON request per line from stdin (or the script) and writes one JSON response per line.
  --replay runs a command log (from {\"cmd\":\"log\"}) in a fresh session, checking each load's
  image hash, and stops at the first command that fails.
  --ledgers loads the strategy ledgers in <dir>/*/ledger.toml. Without it: the folder
  EEC_LEDGERS_DIR names (empty: none), else the repository's research/09-calibrations.
  --no-ledgers loads none.
  Example: echo '{\"cmd\":\"run\",\"seconds\":2}' | eec-bench A9L.bin
  Commands: send {\"cmd\":\"help\"}. Protocol: emulator/bench/README.md";

fn open(p: &Path) -> BufReader<std::fs::File> {
    BufReader::new(std::fs::File::open(p).unwrap_or_else(|e| {
        eprintln!("error: cannot read {}: {e}", p.display());
        exit(1)
    }))
}

fn main() {
    let mut rom: Option<PathBuf> = None;
    let mut script: Option<PathBuf> = None;
    let mut replay_file: Option<PathBuf> = None;
    let mut ledgers: Option<String> = None;
    let mut no_ledgers = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--script" => match args.next() {
                Some(p) => script = Some(p.into()),
                None => usage_error("--script needs a file"),
            },
            "--replay" => match args.next() {
                Some(p) => replay_file = Some(p.into()),
                None => usage_error("--replay needs a file"),
            },
            "--ledgers" => match args.next() {
                Some(d) => ledgers = Some(d),
                None => usage_error("--ledgers needs a directory"),
            },
            "--no-ledgers" => no_ledgers = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            s if s.starts_with('-') => usage_error(&format!("unknown option {s}")),
            s if rom.is_none() => rom = Some(s.into()),
            s => usage_error(&format!("unexpected argument {s}")),
        }
    }
    if replay_file.is_some() && (rom.is_some() || script.is_some()) {
        usage_error("--replay runs on its own: the log has its own load");
    }
    if ledgers.is_some() && no_ledgers {
        usage_error("--ledgers and --no-ledgers exclude each other");
    }
    let mut session = Session::new();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if let Some(dir) = &ledgers {
        // Logged ahead of every load; an absolute path replays from any directory.
        let logged = std::path::absolute(dir).map_or_else(|_| dir.clone(), |p| p.display().to_string());
        let r = session.load_ledgers(Some(&logged), Path::new("."));
        let ok = r.is_ok();
        let _ = writeln!(out, "{}", response_json(Some("ledgers"), None, &r));
        let _ = out.flush();
        if !ok {
            exit(1);
        }
    } else {
        // The default folder: read tolerantly, logged for replay, no response line. A replayed
        // log's own `ledgers` request replaces it. None (`--no-ledgers`, an empty
        // EEC_LEDGERS_DIR, or no folder found) is logged too, as `dir: null`, so a replay of the
        // log has none even where the default folder exists.
        match eec_emu::library::default_folder().filter(|_| !no_ledgers) {
            Some(dir) => {
                let dir = std::path::absolute(&dir).unwrap_or(dir);
                let (reg, bad) = eec_emu::ledger::Registry::scan_dirs(std::slice::from_ref(&dir));
                for r in bad {
                    eprintln!("{r}");
                }
                session.use_library(&dir.display().to_string(), reg);
            }
            None => session.use_no_ledgers(),
        }
    }
    if let Some(path) = &rom {
        let image = eec_emu::bounded::read_file(path, eec_emu::bounded::MAX_IMAGE_BYTES).unwrap_or_else(|e| {
            eprintln!("error: cannot read {}: {e}", path.display());
            exit(1)
        });
        // The command log records this path; an absolute one replays from any directory.
        let logged = std::path::absolute(path).unwrap_or_else(|_| path.clone());
        let r = session.execute(Command::Load { path: logged.display().to_string(), image, layout: None });
        let ok = r.is_ok();
        let _ = writeln!(out, "{}", response_json(Some("load"), None, &r));
        let _ = out.flush();
        if !ok {
            exit(1);
        }
    }
    let result: io::Result<Served> = match (&replay_file, &script) {
        (Some(p), _) => replay(&mut session, open(p), &mut out, &base_dir(Some(p))),
        (None, Some(p)) => serve(&mut session, open(p), &mut out, &base_dir(Some(p))),
        (None, None) => serve(&mut session, io::stdin().lock(), &mut out, &base_dir(None)),
    };
    let failed = match result {
        Ok(s) => s.errors > 0,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => false,
        Err(e) => {
            eprintln!("error: {e}");
            exit(1);
        }
    };
    exit(if failed { 3 } else { 0 });
}

fn usage_error(msg: &str) -> ! {
    eprintln!("error: {msg}\n{USAGE}");
    exit(2)
}
