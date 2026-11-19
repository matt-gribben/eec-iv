//! JSON-lines front end to the `eec-emu` command layer (`eec_emu::session`).
//!
//! One JSON object per line in, one per line out. `{"cmd":"run","seconds":2}` becomes
//! [`Command::Run`]; the [`Response`] comes back as `{"ok":true,"cmd":"run",...}` or
//! `{"ok":false,"cmd":"run","error":"..."}`. The protocol and every command are documented in
//! `emulator/bench/README.md`.
//!
//! The mapping lives here (not in the core) so the core keeps no dependencies. The future MCP
//! server can reuse [`parse_command`] and [`to_json`].

use eec_emu::engine::EngineMode;
use eec_emu::session::{Command, EngineSettings, PlantKind, Response, RoutineSource, RunLength, Session, Value};
use serde_json::{Map, Number, Value as Json};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Every command name, in the order the README documents them.
pub const COMMANDS: &[&str] = &[
    "load", "info", "reset", "key_cycle", "run", "set_ad", "set_hsi", "set_pip_rpm", "plant", "engine", "read", "read_word", "write_ram", "poke_cal", "edits",
    "undo_edits", "snapshot", "restore", "snapshots", "diff", "lookups", "table_cells", "function_points", "disassemble", "a9l_readings", "codes", "routine",
];

// ------------------------------------------------------------------------------ Value -> JSON

/// A core value as JSON. Map order is kept.
pub fn to_json(v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Number((*i).into()),
        Value::Num(x) => Number::from_f64(*x).map_or(Json::Null, Json::Number),
        Value::Str(s) => Json::String(s.clone()),
        Value::List(l) => Json::Array(l.iter().map(to_json).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
    }
}

/// The response line for a command: `ok` first, then `cmd`, the request's `id` if it had one,
/// then the response's fields (or `error`).
pub fn response_json(cmd: Option<&str>, id: Option<&Json>, r: &Response) -> Json {
    let mut out = Map::new();
    out.insert("ok".into(), Json::Bool(r.is_ok()));
    out.insert("cmd".into(), cmd.map_or(Json::Null, |c| Json::String(c.into())));
    if let Some(id) = id {
        out.insert("id".into(), id.clone());
    }
    match r {
        Ok(Value::Map(m)) => {
            for (k, v) in m {
                out.insert(k.clone(), to_json(v));
            }
        }
        Ok(other) => {
            out.insert("value".into(), to_json(other));
        }
        Err(e) => {
            out.insert("error".into(), Json::String(e.clone()));
        }
    }
    Json::Object(out)
}

// ------------------------------------------------------------------------------ JSON -> Command

/// The fields of one request, checked as they are taken; anything left over is an error.
struct Args<'a> {
    cmd: &'a str,
    map: &'a Map<String, Json>,
    taken: Vec<&'static str>,
}

impl<'a> Args<'a> {
    fn get(&mut self, key: &'static str) -> Option<&'a Json> {
        self.taken.push(key);
        self.map.get(key).filter(|v| !v.is_null())
    }

    fn opt<T>(&mut self, key: &'static str, parse: impl Fn(&Json) -> Result<T, String>) -> Result<Option<T>, String> {
        let cmd = self.cmd;
        self.get(key).map(|v| parse(v).map_err(|e| format!("{cmd}: '{key}' {e}"))).transpose()
    }

    fn req<T>(&mut self, key: &'static str, parse: impl Fn(&Json) -> Result<T, String>) -> Result<T, String> {
        let cmd = self.cmd;
        self.opt(key, parse)?.ok_or_else(|| format!("{cmd}: missing '{key}'"))
    }

    /// Fails on keys the command does not take.
    fn finish(self) -> Result<(), String> {
        let unknown: Vec<&str> = self.map.keys().map(String::as_str).filter(|k| *k != "cmd" && *k != "id" && !self.taken.contains(k)).collect();
        if unknown.is_empty() {
            return Ok(());
        }
        let valid = if self.taken.is_empty() { "none".to_string() } else { self.taken.join(", ") };
        Err(format!("{}: unknown field(s) {} (this command takes: {valid})", self.cmd, unknown.join(", ")))
    }
}

/// An integer from a JSON number, or a string in decimal or `0x` hex.
fn int(v: &Json) -> Result<i64, String> {
    match v {
        Json::Number(n) => n.as_i64().ok_or_else(|| format!("must be a whole number, not {n}")),
        Json::String(s) => {
            let t = s.trim();
            let r = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                Some(h) => i64::from_str_radix(&h.replace('_', ""), 16),
                None => t.parse::<i64>(),
            };
            r.map_err(|_| format!("must be a number or a \"0x\" hex string, not \"{s}\""))
        }
        other => Err(format!("must be a number, not {other}")),
    }
}

fn ranged<T: TryFrom<i64>>(v: &Json, lo: i64, hi: i64) -> Result<T, String> {
    let i = int(v)?;
    if i < lo || i > hi {
        return Err(format!("must be {lo} to {hi} (0x{lo:X} to 0x{hi:X}), not {i}"));
    }
    T::try_from(i).map_err(|_| "out of range".to_string())
}

fn addr(v: &Json) -> Result<u16, String> {
    ranged(v, 0, 0xFFFF)
}

fn byte(v: &Json) -> Result<u8, String> {
    ranged(v, 0, 0xFF)
}

fn u16v(v: &Json) -> Result<u16, String> {
    ranged(v, 0, 0xFFFF)
}

fn u64v(v: &Json) -> Result<u64, String> {
    ranged(v, 0, i64::MAX)
}

fn usizev(v: &Json) -> Result<usize, String> {
    ranged(v, 0, u32::MAX as i64)
}

fn num(v: &Json) -> Result<f64, String> {
    match v {
        Json::Number(n) => n.as_f64().ok_or_else(|| "must be a number".to_string()),
        other => Err(format!("must be a number, not {other}")),
    }
}

fn boolean(v: &Json) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| format!("must be true or false, not {v}"))
}

fn string(v: &Json) -> Result<String, String> {
    v.as_str().map(str::to_string).ok_or_else(|| format!("must be a string, not {v}"))
}

/// Bytes from an array of numbers (`[64, "0x41"]`) or a hex string (`"40 41 42"`, `"404142"`).
fn bytes(v: &Json) -> Result<Vec<u8>, String> {
    match v {
        Json::Array(a) => a.iter().map(byte).collect(),
        Json::String(s) => {
            let h: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            if !h.len().is_multiple_of(2) || !h.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("must be hex digit pairs like \"40 41 42\", not \"{s}\""));
            }
            Ok((0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("checked")).collect())
        }
        other => Err(format!("must be an array of bytes or a hex string, not {other}")),
    }
}

fn mode(v: &Json) -> Result<EngineMode, String> {
    match v.as_str() {
        Some("off") => Ok(EngineMode::Off),
        Some("crank" | "start") => Ok(EngineMode::Crank),
        Some("run") => Ok(EngineMode::Run),
        _ => Err(format!("must be \"off\", \"crank\" or \"run\", not {v}")),
    }
}

fn plant(v: &Json) -> Result<PlantKind, String> {
    match v.as_str() {
        Some("none") => Ok(PlantKind::None),
        Some("bench") => Ok(PlantKind::Bench),
        Some("engine") => Ok(PlantKind::Engine),
        _ => Err(format!("must be \"none\", \"bench\" or \"engine\", not {v}")),
    }
}

/// Turns one request object into a command. `base` resolves relative `load` paths.
pub fn parse_command(request: &Json, base: &Path) -> Result<Command, String> {
    let map = request.as_object().ok_or("a request must be a JSON object like {\"cmd\":\"info\"}")?;
    let cmd = map.get("cmd").and_then(Json::as_str).ok_or_else(|| format!("missing \"cmd\" (one of: {})", COMMANDS.join(", ")))?;
    let mut a = Args { cmd, map, taken: Vec::new() };
    let c = match cmd {
        "load" => {
            let path = a.req("path", string)?;
            let full = base.join(&path);
            let image = std::fs::read(&full).map_err(|e| format!("load: cannot read {}: {e}", full.display()))?;
            let name = full.file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
            Command::Load { name, image }
        }
        "info" => Command::Info,
        "reset" => Command::Reset,
        "key_cycle" => Command::KeyCycle,
        "run" => match (a.opt("seconds", num)?, a.opt("instructions", u64v)?) {
            (Some(s), None) => Command::Run(RunLength::Seconds(s)),
            (None, Some(n)) => Command::Run(RunLength::Instructions(n)),
            _ => return Err("run: give exactly one of 'seconds' or 'instructions'".into()),
        },
        "set_ad" => Command::SetAd { channel: a.req("channel", |v| ranged(v, 0, 15))?, counts: a.req("counts", |v| ranged(v, 0, 1023))? },
        "set_hsi" => Command::SetHsi { pins: a.req("pins", byte)? },
        "set_pip_rpm" => Command::SetPipRpm { rpm: a.req("rpm", num)? },
        "plant" => Command::Plant(a.req("plant", plant)?),
        "engine" => Command::Engine(EngineSettings {
            mode: a.opt("mode", mode)?,
            rpm: a.opt("rpm", num)?,
            hold: a.opt("hold", boolean)?,
            throttle: a.opt("throttle", num)?,
            brake: a.opt("brake", num)?,
            gear: a.opt("gear", |v| ranged(v, 0, 5))?,
            mph: a.opt("mph", num)?,
            ambient: a.opt("ambient", num)?,
            temperature: a.opt("temperature", num)?,
            warmup_rate: a.opt("warmup_rate", num)?,
        }),
        "read" => Command::Read { addr: a.req("addr", addr)?, len: a.opt("len", u16v)?.unwrap_or(1) },
        "read_word" => Command::ReadWord { addr: a.req("addr", addr)? },
        "write_ram" => Command::WriteRam { addr: a.req("addr", addr)?, bytes: a.req("bytes", bytes)? },
        "poke_cal" => Command::PokeCal { addr: a.req("addr", addr)?, bytes: a.req("bytes", bytes)? },
        "edits" => Command::Edits,
        "undo_edits" => Command::UndoEdits { last: a.opt("last", usizev)? },
        "snapshot" => Command::Snapshot { name: a.req("name", string)? },
        "restore" => Command::Restore { name: a.req("name", string)? },
        "snapshots" => Command::Snapshots,
        "diff" => {
            let a_name = a.req("a", string)?;
            let b = a.opt("b", string)?.filter(|b| b != "current");
            Command::Diff { a: a_name, b }
        }
        "lookups" => Command::Lookups,
        "table_cells" => Command::TableCells {
            addr: a.req("addr", addr)?,
            rows: a.req("rows", u16v)?,
            cols: a.req("cols", u16v)?,
            signed: a.opt("signed", boolean)?.unwrap_or(false),
        },
        "function_points" => Command::FunctionPoints {
            addr: a.req("addr", addr)?,
            word: a.opt("word", boolean)?.unwrap_or(false),
            x_signed: a.opt("x_signed", boolean)?.unwrap_or(false),
            y_signed: a.opt("y_signed", boolean)?.unwrap_or(false),
        },
        "disassemble" => Command::Disassemble { addr: a.req("addr", addr)?, count: a.opt("count", u16v)?.unwrap_or(20) },
        "a9l_readings" => Command::A9lReadings,
        "codes" => Command::Codes,
        "routine" => {
            let source = match (a.opt("text", string)?, a.opt("builtin", string)?) {
                (Some(t), None) => RoutineSource::Text(t),
                (None, Some(b)) => RoutineSource::Builtin(b),
                _ => return Err("routine: give exactly one of 'text' or 'builtin'".into()),
            };
            Command::Routine { source, max_seconds: a.opt("max_seconds", num)? }
        }
        other => return Err(format!("unknown command '{other}' (one of: {})", COMMANDS.join(", "))),
    };
    a.finish()?;
    Ok(c)
}

// ------------------------------------------------------------------------------ the loop

/// Handles one input line. Blank lines and lines starting with `#` or `//` give no response.
pub fn handle_line(session: &mut Session, line: &str, base: &Path) -> Option<Json> {
    let t = line.trim();
    if t.is_empty() || t.starts_with('#') || t.starts_with("//") {
        return None;
    }
    let request: Json = match serde_json::from_str(t) {
        Ok(v) => v,
        Err(e) => return Some(response_json(None, None, &Err(format!("not valid JSON: {e}")))),
    };
    let name = request.get("cmd").and_then(Json::as_str);
    let id = request.get("id");
    let r = parse_command(&request, base).and_then(|c| session.execute(c));
    Some(response_json(name, id, &r))
}

/// What [`serve`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Served {
    pub responses: usize,
    pub errors: usize,
}

/// Reads requests from `input` until it ends, writing one response line each (flushed, so a
/// driver reading the pipe sees every answer at once).
pub fn serve(session: &mut Session, input: impl BufRead, mut output: impl Write, base: &Path) -> io::Result<Served> {
    let mut s = Served::default();
    for line in input.lines() {
        let line = line?;
        if let Some(r) = handle_line(session, &line, base) {
            s.responses += 1;
            if r.get("ok") != Some(&Json::Bool(true)) {
                s.errors += 1;
            }
            writeln!(output, "{r}")?;
            output.flush()?;
        }
    }
    Ok(s)
}

/// The directory relative `load` paths resolve against: the script's directory for `--script`,
/// otherwise the working directory.
pub fn base_dir(script: Option<&Path>) -> PathBuf {
    script.and_then(Path::parent).filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(v: Json) -> Result<Command, String> {
        parse_command(&v, Path::new("."))
    }

    #[test]
    fn requests_map_to_commands() {
        assert_eq!(parse(json!({"cmd":"run","seconds":2})), Ok(Command::Run(RunLength::Seconds(2.0))));
        assert_eq!(parse(json!({"cmd":"run","instructions":1000})), Ok(Command::Run(RunLength::Instructions(1000))));
        assert_eq!(parse(json!({"cmd":"read","addr":"0x9574","len":4})), Ok(Command::Read { addr: 0x9574, len: 4 }));
        assert_eq!(parse(json!({"cmd":"poke_cal","addr":38260,"bytes":"40 41"})), Ok(Command::PokeCal { addr: 0x9574, bytes: vec![0x40, 0x41] }));
        assert_eq!(parse(json!({"cmd":"write_ram","addr":"0x300","bytes":[1,"0x02"]})), Ok(Command::WriteRam { addr: 0x300, bytes: vec![1, 2] }));
        assert_eq!(parse(json!({"cmd":"diff","a":"x","b":"current"})), Ok(Command::Diff { a: "x".into(), b: None }));
        assert_eq!(parse(json!({"cmd":"set_hsi","pins":"0xF7"})), Ok(Command::SetHsi { pins: 0xF7 }));
        let e = parse(json!({"cmd":"engine","mode":"crank","throttle":10,"gear":2})).unwrap();
        let Command::Engine(s) = e else { panic!() };
        assert_eq!((s.mode, s.throttle, s.gear, s.rpm), (Some(EngineMode::Crank), Some(10.0), Some(2), None));
    }

    #[test]
    fn bad_requests_say_what_is_wrong() {
        for (req, part) in [
            (json!({"cmd":"run"}), "exactly one"),
            (json!({"cmd":"run","seconds":1,"instructions":5}), "exactly one"),
            (json!({"cmd":"read","addr":"0x10000"}), "0 to 65535"),
            (json!({"cmd":"read","addr":"zz"}), "hex string"),
            (json!({"cmd":"read","adr":1}), "missing 'addr'"),
            (json!({"cmd":"info","bogus":1}), "unknown field(s) bogus"),
            (json!({"cmd":"set_ad","channel":3,"counts":2000}), "0 to 1023"),
            (json!({"cmd":"poke_cal","addr":1,"bytes":"123"}), "hex digit pairs"),
            (json!({"cmd":"fly"}), "unknown command 'fly'"),
            (json!({"seconds":1}), "missing \"cmd\""),
            (json!([1]), "JSON object"),
            (json!({"cmd":"plant","plant":"car"}), "\"none\", \"bench\""),
        ] {
            let e = parse(req.clone()).unwrap_err();
            assert!(e.contains(part), "{req}: {e}");
        }
    }

    #[test]
    fn responses_put_ok_first_and_flatten_the_fields() {
        let r: Response = Ok(Value::Map(vec![("x".into(), Value::Int(1)), ("y".into(), Value::Num(0.5))]));
        let id = json!(7);
        assert_eq!(response_json(Some("run"), Some(&id), &r).to_string(), r#"{"ok":true,"cmd":"run","id":7,"x":1,"y":0.5}"#);
        let e: Response = Err("nope".into());
        assert_eq!(response_json(Some("run"), None, &e).to_string(), r#"{"ok":false,"cmd":"run","error":"nope"}"#);
    }

    #[test]
    fn the_loop_answers_every_line_and_keeps_going_after_errors() {
        let mut s = Session::new();
        let input = "# comment\n\n{\"cmd\":\"info\"}\nnot json\n{\"cmd\":\"run\",\"seconds\":1}\n";
        let mut out = Vec::new();
        let served = serve(&mut s, input.as_bytes(), &mut out, Path::new(".")).unwrap();
        assert_eq!(served, Served { responses: 3, errors: 3 });
        let lines: Vec<Json> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(lines[0]["error"].as_str().unwrap().contains("no image loaded"));
        assert!(lines[1]["error"].as_str().unwrap().contains("not valid JSON"));
    }

    #[test]
    fn every_command_is_known() {
        for c in COMMANDS {
            let e = parse(json!({"cmd": c})).err().unwrap_or_default();
            assert!(!e.contains("unknown command"), "{c}");
        }
    }
}
