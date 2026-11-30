//! The ledger draft as session commands (`docs/plans/analysis-workbench.md` Part 4 §4.3, phase
//! LW2): open a strategy ledger file, define and change entries, set labels, attach evidence
//! (a probe, sweep or axis run with its command log), write it back in place, and `reverify` a
//! ledger against its reference member.
//!
//! The draft writes only the ledger file it was opened on (the loaded image's ledger, or a file
//! the user named) and evidence logs in the `evidence/` folder beside it. Addresses are banked on
//! an 8065 (`1:0x47CE`); call sites come from the program database (`8:0xC71C`).

use super::*;
use crate::draft::{self, Draft};
use crate::program::Loc;

/// How `reverify` replays an evidence log: runs its request lines in a fresh session (`&Path`
/// is the log's folder) and gives the last response's command and value, or the first error.
pub type Replay = dyn Fn(&mut Session, &str, &Path) -> Result<(String, Value), String> + Sync;

/// A replayed log's outcome, per job.
type Replayed = Option<Result<(String, Value), String>>;

/// No draft is open.
pub(super) const NO_DRAFT: &str = "no draft is open (draft_open first)";

/// Commands that build or change a draft: an evidence log leaves them out, since the replaying
/// session has no draft (and its image is loaded already).
const NOT_REPLAYED: [&str; 12] = ["load", "ledgers", "draft_open", "define", "define_lookup", "set_label", "attach_evidence", "drop_entry", "draft_discard", "draft_write", "draft_text", "draft_preview"];

impl Session {
    pub(super) fn draft_ref(&self) -> Result<&Draft, String> {
        self.draft.as_deref().ok_or_else(|| NO_DRAFT.into())
    }

    /// The draft open in this session, if any (a front end shows it).
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_deref()
    }

    /// Applies one edit to the draft and gives its status.
    pub(super) fn draft_edit(&mut self, f: impl FnOnce(&mut Draft) -> Result<(), String>) -> Response {
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        f(d)?;
        Ok(self.draft_ref()?.status())
    }

    /// The draft commands, which work on a ledger file with or without an image. `None` for any
    /// other command.
    pub(super) fn draft_command(&mut self, cmd: &Command) -> Option<Response> {
        Some(match cmd {
            Command::DraftOpen { path } => self.draft_open(path.clone()),
            Command::Draft { entry } => self.draft_status(entry.as_deref()),
            Command::Define { entry, fields, replace } => {
                let fields = fields.iter().map(|(k, v)| (k.clone(), draft::toml_of(v))).collect();
                self.draft_edit(|d| d.define(entry, fields, *replace))
            }
            Command::SetLabel { entry, field, label } => self.draft_edit(|d| d.set_label(entry, field.as_deref(), label.as_deref())),
            Command::DropEntry { entry } => self.draft_edit(|d| d.drop_entry(entry)),
            Command::DraftDiff => self.draft_ref().map(|d| {
                let changes = d.changes().into_iter().map(|(e, how)| map([("entry", e.into()), ("change", how.into())])).collect();
                map([("changes", Value::List(changes)), ("diff", d.diff().into())])
            }),
            Command::DraftWrite { path } => (|| {
                let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
                let written = d.write(path.as_deref().map(Path::new))?;
                Ok(map([("written", Value::List(written.into_iter().map(Value::from).collect())), ("draft", d.status())]))
            })(),
            Command::DraftDiscard => self.draft.take().ok_or_else(|| NO_DRAFT.to_string()).map(|d| {
                let n = d.changes().len();
                map([("discarded", d.source.clone().into()), ("changes", n.into())])
            }),
            Command::DraftText { text } => self.draft_text(text),
            Command::DraftPreview { on } => self.draft_preview(*on),
            _ => return None,
        })
    }

    fn draft_status(&self, entry: Option<&str>) -> Response {
        let d = self.draft_ref()?;
        let mut v = d.status();
        if let (Some(e), Value::Map(m)) = (entry, &mut v) {
            let keys = d.entry(e).ok_or_else(|| format!("the draft has no {e}"))?;
            m.push(("entry".into(), Value::Map(keys.iter().map(|(k, t)| (k.clone(), draft::value_of(t))).collect())));
        }
        Ok(v)
    }

    fn draft_open(&mut self, path: Option<String>) -> Response {
        if let Some(d) = &self.draft {
            let n = d.changes().len();
            check(n == 0, || format!("the draft of {} has {n} changed entr{} (draft_write or draft_discard it first)", d.source, if n == 1 { "y" } else { "ies" }))?;
        }
        let d = match path {
            Some(p) => Draft::open_file(Path::new(&p)).map_err(|e| format!("draft_open: {e}"))?,
            None => {
                let l = self
                    .loaded
                    .as_ref()
                    .and_then(|l| l.image.ledger.clone())
                    .ok_or("no ledger is verified for the loaded image (or no image is loaded): give draft_open the ledger's path")?;
                Draft::open_ledger(&l).map_err(|e| format!("draft_open: {e}"))?
            }
        };
        let v = d.status();
        self.draft = Some(Box::new(d));
        Ok(v)
    }

    /// `[identity]` keys of the draft: the reference member's id and its keys.
    fn draft_reference(d: &Draft) -> Result<(String, Vec<(String, crate::toml::Value)>), String> {
        let id = d.entry("identity").ok_or("the draft has no [identity]")?;
        let reference = id.iter().find(|(n, _)| n == "reference").and_then(|(_, v)| v.as_str()).map(str::to_string).ok_or("the draft's [identity] has no reference member")?;
        let member = d.entry(&format!("members.{reference}")).ok_or_else(|| format!("the draft has no [members.{reference}]"))?;
        Ok((reference, member))
    }

    /// The call sites the run returned to from the lookups of `addr`, as the program database
    /// spells them (banked on an 8065), or `ret <addr>` where no call returns there.
    fn lookup_call_sites(&self, addr: u16) -> Vec<String> {
        let prog = self.program().ok();
        let mut out: Vec<String> = Vec::new();
        for r in self.lookup_returns(addr) {
            let s = match prog.and_then(|p| crate::census::call_for_return(p, r).map(|c| p.addr(c.site as Loc))) {
                Some(a) => a.to_string(),
                None => format!("ret {r}"),
            };
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    pub(super) fn define_lookup(&mut self, at: Addr, kind: Option<LookupKind>, id: Option<String>) -> Response {
        let det = self.lookup_details(at.addr, kind)?;
        if let (Some(want), Some(got)) = (at.bank, det.bank) {
            check(want == got, || format!("the lookup the run recorded at 0x{:04X} is in bank {got}, not bank {want}", at.addr))?;
        }
        let here = Addr { bank: det.bank, addr: det.addr };
        if let Some((e, _)) = &det.entry {
            return Err(format!("{here} is already defined in the ledger as {e}"));
        }
        let id = id.unwrap_or_else(|| draft::default_id(det.kind, det.addr));
        let calls = self.lookup_call_sites(det.addr);
        let entries = draft::lookup_entries(&det, &id, &calls);
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        for (e, _) in &entries {
            check(d.entry(e).is_none(), || format!("the draft already has {e}"))?;
        }
        if let Some(e) = d.entry_at(det.kind, here) {
            return Err(format!("{here} is already defined in the draft as {e}"));
        }
        let saved = d.clone();
        for (e, fields) in entries {
            if let Err(err) = d.define(&e, fields, true) {
                **d = *saved;
                return Err(err);
            }
        }
        let mut v = d.status();
        if let Value::Map(m) = &mut v {
            m.insert(0, ("entry".into(), format!("{}.{id}", det.kind.name()).into()));
        }
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn attach_evidence(&mut self, entry: &str, kind: String, src: Option<String>, label: Option<String>, result: Option<String>, field: Option<String>, measured: bool) -> Response {
        use crate::toml::Value as T;
        let mut ev: Vec<(String, T)> = vec![("kind".into(), T::Str(kind))];
        let mut log = None;
        if measured {
            let (req, resp) = self.last_measure.clone().ok_or("no probe, sweep or axis has run since the load")?;
            let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("probe").to_string();
            let d = self.draft_ref()?;
            let (reference, member) = Self::draft_reference(d)?;
            // The run must be on the reference member: evidence is FACT for that image only.
            let img = self.img();
            let want_sha = member.iter().find(|(k, _)| k == "sha256").and_then(|(_, v)| v.as_str());
            let want_size = member.iter().find(|(k, _)| k == "size").and_then(|(_, v)| v.as_int());
            let ok = match want_sha {
                Some(h) => crate::sha256::hex(&img.bytes) == h,
                None => want_size == Some(img.bytes.len() as i64),
            };
            check(ok, || format!("the loaded image ({}) is not the reference member {reference}: measured evidence runs on the reference member", img.name))?;
            check(!self.log_truncated, || "the session's command log is truncated, so the run cannot be replayed".into())?;
            let mut lines: Vec<String> = self.log.iter().filter(|c| !c.get("cmd").and_then(Value::as_str).is_some_and(|n| NOT_REPLAYED.contains(&n))).map(Value::json).collect();
            lines.push(req.json());
            let path = d.new_log_path(entry);
            let summary = draft::measure_summary(&cmd, &resp);
            let text = format!("{}\n", lines.join("\n"));
            ev.push(("src".into(), T::Str(src.unwrap_or_else(|| format!("{cmd} on {reference} ({})", img.name)))));
            ev.push(("label".into(), T::Str(label.unwrap_or_else(|| "FACT".into()))));
            ev.push(("log".into(), T::Str(path.clone())));
            ev.push(("result".into(), T::Str(result.unwrap_or_else(|| summary.clone()))));
            ev.push(("expect".into(), T::Str(summary)));
            log = Some((path, text));
        } else {
            ev.push(("src".into(), T::Str(src.ok_or("evidence needs a src (or measured: the last probe, sweep or axis)")?)));
            if let Some(l) = label {
                ev.push(("label".into(), T::Str(l)));
            }
            if let Some(r) = result {
                ev.push(("result".into(), T::Str(r)));
            }
        }
        let d = self.draft.as_mut().ok_or(NO_DRAFT)?;
        d.attach(entry, ev, field.as_deref(), log)?;
        Ok(d.status())
    }

    /// Re-checks a ledger against what it claims (analysis-workbench §4.3): the reference
    /// member's size and hash; every function, scalar and flag `reference` against its bytes
    /// (in their banks on an 8065); every table inside the image; and, with `logs`, every
    /// evidence log replayed on the reference member in a fresh session (`replay` runs a log's
    /// request lines and gives the last response's command name and value, or the first error),
    /// its result compared with the evidence's `expect` where it has one. The ledger is the file
    /// at `path`, else the open draft (whose logs not yet written are replayed from it), else
    /// the loaded image's. The reference member's image is read from beside the ledger file (its
    /// `image` path). `only` limits the checks to those entries (`kind.id`); empty checks all.
    pub fn reverify(&self, path: Option<&str>, logs: bool, only: &[String], replay: &Replay) -> Response {
        let owned: StrategyLedger;
        let (l, file): (&StrategyLedger, std::path::PathBuf) = match (path, &self.draft) {
            (Some(p), _) => {
                let d = Draft::open_file(Path::new(p)).map_err(|e| format!("reverify: {e}"))?;
                owned = d.ledger().map_err(|r| r.to_string())?;
                (&owned, d.file.clone())
            }
            (None, Some(d)) => {
                owned = d.ledger().map_err(|r| format!("the draft does not load, so it cannot be re-checked: {r}"))?;
                (&owned, d.file.clone())
            }
            (None, None) => {
                let l = self.loaded.as_ref().and_then(|x| x.image.ledger.as_deref()).ok_or("reverify: give a ledger path, open a draft, or load an image with a verified ledger")?;
                (l, Path::new(&l.source).to_path_buf())
            }
        };
        let folder = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let m = &l.members[l.reference];
        let rom = folder.join(&m.image);
        let bytes = crate::bounded::read_file(&rom, crate::bounded::MAX_IMAGE_BYTES).map_err(|e| format!("reverify: the reference member's image {} cannot be read: {e}", rom.display()))?;
        let fresh = || -> Result<Session, String> {
            // The ledger being re-checked, alone: its member is what it is checked against.
            let mut s = Session::with_registry(Registry::from_ledgers(vec![l.clone()]));
            s.execute(Command::Load { path: rom.display().to_string(), image: bytes.clone(), layout: m.layout.clone() })?;
            Ok(s)
        };
        // The image's own bytes, as the file has them (a session's machine may carry the PATS
        // route's patches).
        let mut bus = crate::bus::Bus::new();
        bus.load_rom_with_layout(&bytes, m.layout.as_ref()).map_err(|e| format!("reverify: {}: {e}", rom.display()))?;
        let wanted = |e: &str| only.is_empty() || only.iter().any(|o| o == e);
        let mut checks = draft::image_checks(l, &bytes, &bus, bus.rom_start);
        checks.retain(|c| wanted(&c.entry) || (c.entry.starts_with("members.") && only.is_empty()));
        // Each log once (several entries can cite one), replayed in parallel in fresh sessions.
        let resolve = |p: &str| draft::resolve_log(&file, p);
        let mut jobs: Vec<(String, String, std::path::PathBuf)> = Vec::new();
        let mut uses: Vec<(String, usize, Option<String>)> = Vec::new();
        for kind in draft::ENTRY_KINDS {
            let Some(crate::toml::Value::Table(sec)) = l.tree.get(kind) else { continue };
            for e in &sec.entries {
                let crate::toml::Value::Table(t) = &e.value else { continue };
                let Some(crate::toml::Value::Array(items)) = t.get("evidence") else { continue };
                for it in items {
                    let crate::toml::Value::Table(ev) = it else { continue };
                    let Some(log) = ev.get("log").and_then(|v| v.as_str()) else { continue };
                    let entry = format!("{kind}.{}", e.key);
                    if !wanted(&entry) {
                        continue;
                    }
                    let lf = resolve(log);
                    // A draft's logs not written yet are replayed from the draft.
                    let pending = self.draft.as_ref().filter(|_| path.is_none()).and_then(|d| d.logs.iter().find(|(p, _)| p == log)).map(|(_, t)| t.clone());
                    match pending.map_or_else(|| crate::bounded::read_text_max(&lf).map_err(|e| e.to_string()), Ok) {
                        Err(_) => checks.push(draft::Check { entry, check: "log", ok: false, detail: format!("{log} cannot be read") }),
                        Ok(_) if !logs => checks.push(draft::Check { entry, check: "log", ok: true, detail: format!("{log} present (not replayed)") }),
                        Ok(text) => {
                            let j = jobs.iter().position(|(p, _, _)| p == log).unwrap_or_else(|| {
                                jobs.push((log.to_string(), text, lf.parent().unwrap_or(Path::new(".")).to_path_buf()));
                                jobs.len() - 1
                            });
                            uses.push((entry, j, ev.get("expect").and_then(|v| v.as_str()).map(str::to_string)));
                        }
                    }
                }
            }
        }
        let logs_run = jobs.len();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let results: std::sync::Mutex<Vec<Replayed>> = std::sync::Mutex::new(vec![None; jobs.len()]);
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len().max(1));
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((_, text, dir)) = jobs.get(i) else { break };
                    let r = fresh().and_then(|mut s| replay(&mut s, text, dir));
                    results.lock().expect("no worker panics holding it")[i] = Some(r);
                });
            }
        });
        let results = results.into_inner().expect("workers finished");
        for (entry, j, expect) in uses {
            let log = &jobs[j].0;
            let c = match (results[j].as_ref().expect("every job ran"), expect) {
                (Err(err), _) => draft::Check { entry, check: "log", ok: false, detail: format!("{log}: {err}") },
                (Ok(_), None) => draft::Check { entry, check: "log", ok: true, detail: format!("{log} replays") },
                (Ok((cmd, v)), Some(want)) => {
                    let got = draft::measure_summary(cmd, v);
                    let ok = got == want;
                    draft::Check { entry, check: "expect", ok, detail: if ok { format!("{log}: {got}") } else { format!("{log}: now {got}; the ledger expects {want}") } }
                }
            };
            checks.push(c);
        }
        let failed: Vec<&draft::Check> = checks.iter().filter(|c| !c.ok).collect();
        let check_value = |c: &draft::Check| map([("entry", c.entry.clone().into()), ("check", c.check.into()), ("ok", c.ok.into()), ("detail", c.detail.clone().into())]);
        Ok(map([
            ("ledger", l.source.clone().into()),
            ("member", m.id.clone().into()),
            ("checks", checks.len().into()),
            ("logs_replayed", logs_run.into()),
            ("passed", failed.is_empty().into()),
            ("failed", Value::List(failed.iter().map(|c| check_value(c)).collect())),
            ("all", Value::List(checks.iter().map(check_value).collect())),
        ]))
    }
}
