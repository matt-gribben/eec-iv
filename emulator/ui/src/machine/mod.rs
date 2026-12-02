//! The emulator session: the CPU, the ROM it was built from, breakpoints, stop conditions and
//! the trace ring. Nothing here touches GPUI, so the stepping and breakpoint logic is unit-tested
//! with plain `cargo test -p eec-ui`.
//!
//! Every read of `eec_emu` peripheral state for display goes through [`Machine::periph_view`], so
//! a rename in the core only needs fixing here.
//!
//! Harness inputs ([`Inputs`]: HSI levels, STI, the PIP generator, the plant) live here too.
//! They are pushed into the CPU when they change and after every load, reset and key cycle, never
//! once per frame: re-applying them each tick would restart the square-wave generators and fight
//! the pins those generators drive. Models that must follow the outputs (the bench) run before
//! every instruction inside [`Machine::run`], as `harness::run_seconds` does.
//!
//! What the strategy allows (the plants, key cycles, STI, codes, readings) comes from the profile
//! of the ledger its image matched ([`Machine::gate`]).

use crate::controls::Driver;
use crate::gates::{self, Control};
use crate::labels::{self, Labels};
use eec_emu::details::{self, LookupKind};
use eec_emu::engine::{DashboardReadings, EngineSim};
use eec_emu::harness::InputModel;
use eec_emu::identity::Identity;
use eec_emu::ledger::{LedgerMatch, Pin, Profile, Registry, Strategy, StrategyLedger};
use std::sync::Arc;
use eec_emu::library::{self, Index, IndexLibrary, Library, Located, RegistryLibrary};
use eec_emu::periph::{DEFAULT_STATES_PER_SECOND, HSO_CAM_DEPTH, HsoEntry};
use eec_emu::phase::{PhaseReadout, StartPhase};
use eec_emu::power::{self, KeyCommand, KeyPosition, ModulePower, Release};
use eec_emu::routine::{RoutineClock, RoutineHost, RoutineRun};
use eec_emu::runtime::{self, RunLimit, StepHook, MAX_OUTPUT_HISTORY};
use eec_emu::session::{self, Command as SessionCommand, EngineSettings, PlantKind, Session, DEFAULT_START_MAX_S, MAX_LOG};
use eec_emu::sto::StoBlock;
use eec_emu::tables::{Definition, DefinitionMatch, TableCursor};
use eec_emu::{Cpu, Instr};
use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};

mod rom;
pub use rom::*;
mod types;
pub use types::*;
mod debugger;
use debugger::*;
mod lamps;
pub use lamps::*;

/// Instructions kept in the trace ring.
pub const TRACE_LEN: usize = 1000;

/// The tooltip of Run for a routine that drives the engine while the vehicle is not Engine.
pub const REQUIRES_ENGINE: &str = "Requires Engine vehicle";

/// The UI's side of a load: the ROM as opened (for its path and name). The image, its machine,
/// its identity and its code walk are the session's ([`Machine::session`]).
struct Loaded {
    rom: Rom,
}

/// The desktop front end over the one runtime every front end drives: a [`Session`] (the
/// machine, its plant, inputs, outputs, STO record, key and power, phase history and routine
/// clock), plus what only a window has: breakpoints, the stop conditions, the trace, the lamps,
/// the user's controls and the command log with each command's origin.
/// The machine time a step over or step out may take before it gives up (stopped nowhere).
pub const GOAL_SECONDS: f64 = 2.0;

pub struct Machine {
    /// The session the machine runs in: the same stepping loop, routine host, plant and STO
    /// record as eec-bench ([`Session::advance_with`], [`Session::poll_routine`]).
    session: Session,
    /// The ROM, from the first load that succeeds ([`Machine::rom`]).
    loaded: Option<Loaded>,
    pub trace_on: bool,
    pub trace: VecDeque<TraceEntry>,
    /// Harness A/D inputs (0..1023). They outlive the CPU and are re-applied after Reset / Open.
    /// Channels an input model owns ([`Machine::owned_ad`]) are driven by the model instead.
    pub ad_values: [u16; 16],
    /// Pin names for the loaded ROM.
    pub labels: Arc<Labels>,
    /// The ledger verified for the loaded image's strategy: its profile gates the plants, key
    /// cycles, STI, codes and readings.
    pub ledger: Option<Arc<StrategyLedger>>,
    /// The loaded image's strategy: [`Machine::ledger`], or an EEC-V group (identity only).
    pub strategy: Option<Strategy>,
    /// How the strategy was found at the last load (the identity card).
    pub found: Found,
    /// The image's identity verdict is ok (otherwise every gated control is "Unknown strategy").
    pub verdict_ok: bool,
    /// The user's controls; pushed into the session's inputs ([`Machine::apply_inputs`]).
    inputs: Inputs,
    /// The LSO latch at the last harvest, the output history's LSO total read so far, and the
    /// last machine state each LSO bit was high: a lamp lights for a bit that was high at any
    /// time since the frame before (a code pulse that starts and ends between two draws).
    lso_seen: u8,
    lso_read: u64,
    lso_high_at: [u64; 8],
    sto_cache: Option<StoCache>,
    /// Images loaded ([`Machine::loads`]).
    loads: u64,
    /// The engine and vehicle files this strategy's engine plant can run on, read at each load
    /// ([`Machine::plant_offer`]).
    plant_offer: Option<(Vec<String>, Vec<String>)>,
    /// Named tables for the loaded image: the verified ledger's definition, unless the ledger
    /// withholds it from this image.
    pub definition: Option<Definition>,
    /// The verified ledger withholds its definition from the loaded image (F14,
    /// `StrategyLedger::withholds_definition`): the tables read raw and the identity card's
    /// Definition row is off.
    pub definition_withheld: bool,
    /// Register file 00-FF when the last run or step started; the CPU panel highlights changes.
    pub baseline: [u8; 256],
    /// The ledgers images are matched against: none until the app's library folders are loaded
    /// ([`Machine::set_library`]).
    registry: Arc<Registry>,
    /// The library folders `registry` was read from (the identity card's Library row).
    library_roots: Vec<PathBuf>,
    /// The user index ([`Machine::set_index`]). With it, an open also looks there for the
    /// image's strategy, writes a ledger beside a ROM that has none, and records what it read or
    /// wrote; without it (tests) an open only reads.
    index: Option<Index>,
    /// Commands that changed the engine, oldest first, since the ROM was loaded; at most
    /// [`MAX_LOG`], as the session's log.
    pub log: Vec<LoggedCommand>,
    pub log_truncated: bool,
    /// Machine states run since the ROM was loaded: the log's clock.
    run_states: u64,
    /// When the pad entry at the end of the log was first written ([`PAD_COALESCE_S`]).
    coalesce_from: f64,
    /// The session's record restarts ([`Runtime::power_ons`]) this machine has caught up with:
    /// at a new one the trace, the resume point, the lamps and the decoded codes restart.
    power_ons_seen: u64,
    /// What the key controls draw before a ROM is loaded (the key On, powered).
    idle_power: ModulePower,
    /// The table cursor before a ROM is loaded (nothing read).
    idle_cursor: TableCursor,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            session: Session::with_registry(Registry::empty()),
            loaded: None,
            trace_on: false,
            trace: VecDeque::with_capacity(TRACE_LEN),
            ad_values: [0x200; 16],
            labels: labels::generic(),
            ledger: None,
            strategy: None,
            found: Found::default(),
            verdict_ok: false,
            inputs: Inputs::default(),
            lso_seen: 0,
            lso_read: 0,
            lso_high_at: [0; 8],
            sto_cache: None,
            loads: 0,
            plant_offer: None,
            definition: None,
            definition_withheld: false,
            baseline: [0; 256],
            registry: Registry::empty(),
            library_roots: Vec::new(),
            index: None,
            log: Vec::new(),
            log_truncated: false,
            run_states: 0,
            coalesce_from: 0.0,
            power_ons_seen: 0,
            idle_power: ModulePower::new(None),
            idle_cursor: TableCursor::default(),
        }
    }
}

impl Machine {
    /// A machine that matches images against `registry`.
    #[cfg(test)]
    pub fn with_registry(registry: Arc<Registry>) -> Machine {
        let mut m = Machine { registry: registry.clone(), ..Machine::default() };
        m.session.set_registry(registry);
        m
    }

    /// Matches the next loaded image against `registry`, read from the library folders `roots`;
    /// the index (if any) records its ledgers in place of the last scan's.
    pub fn set_library(&mut self, registry: Arc<Registry>, roots: Vec<PathBuf>) {
        self.registry = registry.clone();
        self.session.set_registry(registry.clone());
        self.library_roots = roots;
        if let Some(i) = self.index.as_mut() {
            i.record_library(&registry);
            if let Err(e) = i.save() {
                eprintln!("{e}");
            }
        }
    }

    /// The library folders the ledgers were read from.
    pub fn library_roots(&self) -> &[PathBuf] {
        &self.library_roots
    }

    /// Uses the user index at `path` (`None`: none): every later open also looks there, writes a
    /// ledger beside a ROM that has none, and records it.
    pub fn set_index(&mut self, path: Option<&Path>) {
        self.index = path.map(Index::load);
    }

    /// The image's strategy (`docs/plans/ledger-format.md` §6.6): the ledger beside the ROM, else
    /// the library's (and the index's) by key or EEC-V group. With an index, a ROM with no
    /// ledger beside it gets one written there (extending the library's, else a base ledger), or
    /// held in memory when its folder cannot be written; what was read or written is recorded.
    /// Nothing here fails the load.
    fn find_strategy(registry: &Arc<Registry>, index: &mut Option<Index>, rom: &Rom, id: &Identity) -> (Option<Strategy>, Found) {
        let probe = library::Probe::with_identity(&rom.image, id);
        let path = rom.path.as_deref();
        let indexed = index.as_ref().map(|i| IndexLibrary { registry: registry.clone(), index: i.clone() });
        let plain = RegistryLibrary(registry.clone());
        let lib: &dyn Library = match &indexed {
            Some(l) => l,
            None => &plain,
        };
        // An old `<stem>.group.toml` beside the ROM becomes `<stem>.ledger.toml` first (EEC-V V3c,
        // D11), where the app writes beside ROMs at all (it has an index).
        let converted = match (index.is_some(), path) {
            (true, Some(p)) => library::convert_beside_group(p, &rom.image, lib).unwrap_or_else(|e| {
                eprintln!("{}: the group file beside it was not converted: {e}", p.display());
                None
            }),
            _ => None,
        };
        let located = library::locate_probe(path, &probe, lib);
        let mut strategy = located.strategy();
        let mut found = Found { sha256: probe.sha256.clone(), ..Found::of(located) };
        if converted.is_some() && found.state == LedgerState::Beside {
            found.state = LedgerState::Written;
        }
        let (Some(index), Some(path)) = (index.as_mut(), path) else { return (strategy, found) };
        match library::ledger_to_write(&found.located, &rom.image, &rom.name) {
            None => {}
            Some(Err(e)) => eprintln!("{}: no ledger written: {e}", path.display()),
            Some(Ok(lt)) => match library::write_beside(path, &lt) {
                Ok(written) => {
                    let again = library::locate_probe(Some(path), &probe, lib);
                    match again.strategy() {
                        // A shared file of another strategy stays marked on this open (D4).
                        Some(s) if found.state == LedgerState::Mismatch => {
                            strategy = Some(s);
                            found.located = again;
                        }
                        Some(s) => {
                            strategy = Some(s);
                            found = Found { sha256: probe.sha256.clone(), ..Found::of(again) };
                            if found.state == LedgerState::Beside {
                                found.state = LedgerState::Written;
                            }
                        }
                        None => eprintln!("{}: the ledger written does not match the image", written.display()),
                    }
                }
                Err(library::WriteError::ReadOnly(dir)) => match library::in_memory(path, &lt, lib) {
                    Ok(s) => {
                        strategy = Some(s);
                        found.state = LedgerState::Memory;
                        found.path = Some(dir);
                    }
                    Err(e) => eprintln!("{}: {e}", path.display()),
                },
                Err(e) => eprintln!("{e}"),
            },
        }
        if let (Some(s), Some(file)) = (&strategy, found.beside_file()) {
            index.record_beside(library::Kind::of(s.as_ref()), &s.as_ref().key(), file);
            if let Err(e) = index.save() {
                eprintln!("{e}");
            }
        }
        (strategy, found)
    }

    /// Loads `rom` into the session, its strategy found as the app finds it (beside the ROM, in
    /// the library or the index, a ledger written where none was), and keeps the ROM for its
    /// name. On error nothing changes.
    pub fn load(&mut self, rom: Rom) -> Result<(), String> {
        let bench_was = self.plant() == Plant::Bench;
        // Gate: CONSUMERS[bench] "ui bench plant" (the KOEO A/D presets, when the bench profile
        // changes with the image).
        let ledger_was = self.ledger.clone().filter(|l| l.profile.bench.as_ref().is_some());
        // The lookup routines, the definition, the labels and the profile come from the image's
        // code (one walk of it, `identity::identify`), not its file name, so any EEC-IV ROM gets a
        // live table view and only a verified strategy gets its ledger's names and profile.
        let path = rom.path.as_ref().map_or_else(|| rom.name.clone(), |p| p.display().to_string());
        let (registry, index) = (self.registry.clone(), &mut self.index);
        let mut found = None;
        let loaded = self.session.load_found(path, rom.image.clone(), None, |_, id| {
            let (strategy, f) = Machine::find_strategy(&registry, index, &rom, id);
            let located = f.located.clone();
            found = Some((strategy.clone(), f));
            (located, strategy)
        });
        if let Err(e) = loaded {
            return Err(e.replacen("cannot load", "Can't load", 1));
        }
        let (strategy, found) = found.expect("the session asks for the strategy");
        self.strategy = strategy;
        self.found = found;
        self.ledger = self.strategy.as_ref().and_then(|s| s.ledger().cloned());
        let id = self.session.identity().expect("loaded");
        self.verdict_ok = id.verdict.is_ok();
        // Gate: CONSUMERS[labels] "ui Labels".
        self.labels = labels::for_ledger(self.ledger.as_ref());
        // Gate: CONSUMERS[definition] "ui instruments tables and curves". Not for an image the
        // ledger withholds its definition from (F14), as the session decides it.
        self.definition_withheld = self.ledger.as_ref().is_some_and(|l| l.withholds_definition(&rom.image, &id.calibration.to_string()));
        self.definition = match &self.ledger {
            Some(l) if l.definition.is_some() && !self.definition_withheld => DefinitionMatch::from_ledger_match(&LedgerMatch::Verified(l.clone())).verified(),
            _ => None,
        };
        // Units as the UI writes them ("°BTDC").
        if let Some(d) = self.definition.as_mut() {
            use crate::instruments::display_unit;
            for t in &mut d.tables {
                t.unit = display_unit(&t.unit);
                t.rows.unit = display_unit(&t.rows.unit);
                t.cols.unit = display_unit(&t.cols.unit);
            }
            for f in &mut d.functions {
                f.x_unit = display_unit(&f.x_unit);
                f.y_unit = display_unit(&f.y_unit);
            }
        }
        self.loaded = Some(Loaded { rom });
        self.loads += 1;
        self.plant_offer = self.session.plant_file_offer();
        // A new image starts a new log, as a session's `load` does.
        self.log.clear();
        self.log_truncated = false;
        self.run_states = 0;
        // A grounded STI does not carry over to a strategy whose STI switch is disabled (it
        // could not be opened again).
        // Gate: CONSUMERS[self_test] "ui STI switch".
        if self.gate(Control::StiSwitch).is_err() {
            self.inputs.sti_grounded = false;
        }
        // The bench's KOEO presets apply when the bench starts, and when it becomes another
        // strategy's bench; reopening the same strategy keeps the values the user set.
        let same_bench = matches!((&ledger_was, &self.ledger), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        if self.plant() == Plant::Bench && (!bench_was || !same_bench) {
            self.bench_presets();
        }
        // The session's load started the plant, the inputs and the key afresh: the user's
        // controls go back in.
        self.apply_inputs();
        self.after_swap();
        Ok(())
    }

    /// Reloads the current ROM image (a power-on reset). A running engine stops. The key stays
    /// where it is (a RESET-pin reset does not turn it): with it Off or Acc the new machine stays
    /// unpowered. The machine's states restart, so a START hold and the run anchor go, and the
    /// power and phase histories start again (build plan D21).
    pub fn reset(&mut self) -> Result<(), String> {
        if self.loaded.is_none() {
            return Err("no ROM loaded".into());
        }
        self.session.execute(SessionCommand::Reset).map_err(|e| e.to_string())?;
        self.after_swap();
        Ok(())
    }

    /// The key's transponder as the immobiliser reads it (EEC-V V4d).
    pub fn transponder(&self) -> eec_emu::power::Transponder {
        self.session.transponder()
    }

    /// Sets the key's transponder: the session lays the strategy's PATS route for a valid key and
    /// lifts it otherwise (eec-v.md §3.7). Refused without the PATS capability.
    pub fn set_transponder(&mut self, t: eec_emu::power::Transponder) -> Result<(), String> {
        // Gate: CONSUMERS[pats] "ui key transponder".
        self.gate(Control::Pats)?;
        self.session.execute(SessionCommand::SetTransponder { transponder: t }).map_err(|e| e.to_string())?;
        self.sync();
        Ok(())
    }

    /// The scan tool's links, each with what it offers (scan-tool plan §3.3).
    pub fn scan_links(&self) -> Vec<eec_emu::session::LinkOffer> {
        self.session.scan_links()
    }

    /// The link the tool is plugged into, and whether it is connected.
    pub fn scan_link(&self) -> Option<(eec_emu::session::LinkKind, bool)> {
        self.session.scan_link()
    }

    pub fn scan_state(&self) -> eec_emu::session::ScanState {
        self.session.scan_state()
    }

    /// The live list's latest values.
    pub fn scan_live(&self) -> Vec<eec_emu::session::LiveValue> {
        self.session.scan_live()
    }

    /// Starts a scan-tool job on the session; the refusal otherwise.
    pub fn scan_start(&mut self, req: eec_emu::session::ScanRequest) -> Result<(), eec_emu::session::ScanError> {
        self.session.scan_start(req)?;
        self.sync();
        Ok(())
    }

    /// The last `n` frames on link `kind`, oldest first.
    pub fn scan_frames(&self, kind: eec_emu::session::LinkKind, n: usize) -> Vec<String> {
        self.session.scan_frames(kind, n)
    }

    /// The human description of a code (`112`, `P0340`) from the strategy's `[codes]`; `None`
    /// where no source gives one.
    pub fn code_text(&self, code: &str) -> Option<String> {
        self.session.code_text(code).map(|t| t.text.to_string())
    }

    /// The codes the strategy keeps in RAM (EEC-V V4f); `None` without the OBD capability.
    pub fn stored_codes(&self) -> Option<Vec<eec_emu::ledger::StoredCode>> {
        self.session.stored_codes()
    }

    /// The DUCE's HLOS state on an 8065: (entered, the write fault on); `None` on an 8061 or with
    /// no ROM.
    pub fn hlos(&self) -> Option<(bool, bool)> {
        self.session.hlos()
    }

    /// The "HLOS writes stopped" fault (D15): the DUCE drops the strategy's count writes, so it
    /// enters limp-home. Refused without the HLOS capability.
    pub fn stop_hlos_writes(&mut self, on: bool) -> Result<(), String> {
        // Gate: CONSUMERS[hlos] "ui HLOS writes stopped".
        self.gate(Control::Hlos)?;
        self.session.execute(SessionCommand::StopHlosWrites { on }).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Power off and on again keeping Keep-Alive Memory (RAM outside KAM is lost), like turning
    /// the key. A running engine stops with the power. The STO log restarts, so the codes panel
    /// shows only this key cycle. Refused while the key is Off or Acc, before anything changes.
    pub fn key_cycle(&mut self) -> Result<(), String> {
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle".
        self.gate(Control::KeyCycle)?;
        if self.loaded.is_none() {
            return Err("no ROM loaded".into());
        }
        self.session.execute(SessionCommand::KeyCycle).map_err(|e| e.to_string())?;
        self.after_swap();
        Ok(())
    }

    /// The name the loaded image's kept memory is saved under between launches: its strategy and
    /// calibration as identified at load (an edited calibration is another module's memory).
    /// `None` without an image or without a key-cycle profile (nothing says which RAM is kept).
    pub fn kam_key(&self) -> Option<String> {
        // Gate: CONSUMERS[key_cycle] "ui KAM between launches".
        self.gate(Control::KeyCycle).ok()?;
        self.loaded.as_ref()?;
        let id = self.session.identity()?;
        Some(format!("{}-{}", id.strategy, id.calibration))
    }

    /// The bytes a power loss keeps now (the session's `kam_read`), or `None` where the strategy
    /// has no key-cycle profile.
    pub fn kam_bytes(&mut self) -> Option<Vec<u8>> {
        self.kam_key()?;
        let v = self.session.execute(SessionCommand::KamRead).ok()?;
        let hex = v.get("bytes")?.as_str()?;
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect()
    }

    /// Puts back kept bytes from an earlier launch and powers the module off and on keeping them
    /// (the session's `kam_restore`): the car's battery stayed connected in between.
    pub fn kam_restore(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        // Gate: CONSUMERS[key_cycle] "ui KAM between launches".
        self.gate(Control::KeyCycle)?;
        self.session.execute(SessionCommand::KamRestore { bytes }).map_err(|e| e.to_string())?;
        self.after_swap();
        Ok(())
    }

    /// After a load, reset or key cycle (the session has restarted its records): the window's
    /// own records restart too.
    fn after_swap(&mut self) {
        self.sync();
        self.restart_records();
    }

    /// Catches up with what the session did by itself (a routine's STI, key or key cycle, a
    /// power-on edge in a run): at a record restart ([`Runtime::power_ons`]) the window's
    /// records restart, and the STI switch shows what the session's input says.
    fn sync(&mut self) {
        let Some(rt) = self.session.runtime() else { return };
        let (power_ons, sti) = (rt.power_ons, rt.inputs.sti_grounded);
        if self.has_sti() {
            self.inputs.sti_grounded = sti;
        }
        if power_ons != self.power_ons_seen {
            self.restart_records();
        }
    }

    /// The trace, the resume point, the lamps and the decoded codes restart (the module's
    /// records did: a load, reset, key cycle or power-on edge), and the baseline is taken again.
    fn restart_records(&mut self) {
        self.power_ons_seen = self.session.runtime().map_or(0, |r| r.power_ons);
        self.trace.clear();
        self.session.debugger_mut().machine_changed();
        self.lso_seen = 0;
        self.lso_read = 0;
        self.lso_high_at = [0; 8];
        self.sto_cache = None;
        self.mark_baseline();
    }

    /// Bumped on every image loaded (not on a reset or key cycle): what a front end shows of the
    /// last image's scan-tool results goes with it.
    pub fn loads(&self) -> u64 {
        self.loads
    }

    /// Bumped on every load, reset and key cycle (a routine's among them), so time and speed
    /// anchors can be re-based. A power-on edge keeps it (build plan D23).
    pub fn generation(&self) -> u64 {
        self.session.restarts()
    }

    // ------------------------------------------------------------------ calibration editor

    /// The verified ledger's constants (`Session::constants`).
    pub fn constants(&self) -> Vec<eec_emu::caledit::ConstantRow> {
        self.session.constants()
    }

    /// The net change against the image as loaded (`Session::net_changes`).
    pub fn net_changes(&self) -> Vec<eec_emu::caledit::NetChange> {
        self.session.net_changes()
    }

    /// Changes when the editor's views must be read again: the image loaded, an edit, an undo, a
    /// revert, a host route laid or lifted, a save.
    pub fn edit_version(&self) -> (u64, eec_emu::session::EditVersion) {
        (self.loads, self.session.edit_version())
    }

    /// What a save starts from (`Session::save_check`).
    pub fn save_check(&self) -> Option<eec_emu::session::SaveCheck> {
        self.session.save_check()
    }

    /// Whether the image differs from its file.
    pub fn unsaved(&self) -> bool {
        self.session.unsaved()
    }

    /// Saves the image to `path` (`save_image`), its checksum fixed first when `fix`; the ROM's
    /// path and name are then the file's. The word the fix set, if it set one.
    pub fn save_image(&mut self, path: &std::path::Path, fix: bool) -> Result<Option<String>, String> {
        let r = self.session.execute(SessionCommand::SaveImage { path: path.display().to_string(), fix_checksum: fix })?;
        if let Some(l) = self.loaded.as_mut() {
            l.rom.path = Some(path.to_path_buf());
            l.rom.name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        }
        Ok(r.get("fixed_at").and_then(eec_emu::session::Value::as_str).map(str::to_string))
    }

    /// Calibration edits as one action (`set_cal`): the session's response, or why it refused.
    pub fn set_cal(&mut self, edits: Vec<(eec_emu::caledit::CalTarget, eec_emu::caledit::CalValue)>) -> Result<eec_emu::session::Value, String> {
        self.session.execute(SessionCommand::SetCal { edits })
    }

    /// The image's bytes as loaded, back over each target, as one action (`revert_cal`).
    pub fn revert_cal(&mut self, targets: Vec<eec_emu::caledit::CalTarget>) -> Result<eec_emu::session::Value, String> {
        self.session.execute(SessionCommand::RevertCal { targets })
    }

    /// Undoes the last `n` actions, or all (`undo_edits`).
    pub fn undo_edits(&mut self, n: Option<usize>) -> Result<eec_emu::session::Value, String> {
        self.session.execute(SessionCommand::UndoEdits { last: n })
    }

    /// The session the window drives, read-only (the Hex window reads its region map, notes,
    /// debugger and read heat; changes go through [`Machine::debug_command`]).
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn inputs(&self) -> &Inputs {
        &self.inputs
    }

    /// The machine, once a ROM is loaded.
    pub fn cpu(&self) -> Option<&Cpu> {
        self.session.cpu()
    }

    #[cfg(test)]
    pub fn cpu_mut(&mut self) -> Option<&mut Cpu> {
        self.session.cpu_mut()
    }

    /// The image has more than one program bank: addresses are shown and keyed with their bank.
    pub fn banked(&self) -> bool {
        self.cpu().and_then(|c| c.bus.image.as_ref()).is_some_and(|i| i.bank_map.len() > 1)
    }

    /// The bank instructions are fetched from now (the boot bank on a one-bank image).
    pub fn fetch_bank(&self) -> u8 {
        self.cpu().map_or(BOOT_BANK, |c| c.fetch_bank())
    }

    /// `addr` in `bank`, the bank named only on a multi-bank image.
    pub fn loc(&self, bank: u8, addr: u16) -> Loc {
        Loc { bank: self.banked().then_some(bank), addr }
    }

    /// The instruction at `addr` in program bank `bank`, without side effects.
    pub fn decode(&self, bank: u8, addr: u16) -> Option<Instr> {
        let cpu = self.cpu()?;
        Some(if cpu.kind() == eec_emu::CpuKind::I8065 { cpu.decode_in_bank(bank, addr) } else { cpu.decode_at(addr) })
    }

    /// The byte at `addr` as an access to program or data bank `bank` would read it, without side
    /// effects (an 8061 has one bank).
    pub fn peek(&self, bank: u8, addr: u16) -> u8 {
        match self.cpu() {
            Some(c) if c.bus.x65.is_some() => c.bus.peek65(bank, addr),
            Some(c) => c.bus.peek8(addr),
            None => 0xFF,
        }
    }

    /// The table cursor: the latest lookup of each calibration table and curve.
    pub fn cursor(&self) -> &TableCursor {
        self.session.runtime().map_or(&self.idle_cursor, |r| &r.cursor)
    }

    /// The loaded ROM.
    pub fn rom(&self) -> Option<&Rom> {
        self.loaded.as_ref().map(|l| &l.rom)
    }

    /// Machine states per emulated second: the loaded machine's rate, else the default. Every
    /// conversion between states and seconds, rpm or Hz in the UI uses it.
    pub fn states_per_second(&self) -> u64 {
        self.cpu().map_or(DEFAULT_STATES_PER_SECOND, |c| c.states_per_second())
    }

    pub fn has_rom(&self) -> bool {
        self.loaded.is_some()
    }

    /// The loaded ROM, given up with the machine (a test that loads it into another).
    #[cfg(test)]
    pub(crate) fn into_rom(self) -> Option<Rom> {
        self.loaded.map(|l| l.rom)
    }

    /// The verified ledger's profile.
    pub fn profile(&self) -> Option<&Profile> {
        self.ledger.as_ref().map(|l| &l.profile)
    }

    /// The engine speed where the strategy's rev limiter starts, rpm, for the tachometer's red
    /// zone: the PIP period of its first fuel cut (`scalar.rev_half_period`, else
    /// `scalar.rev_cut_period`; a word in ms per count), read from the loaded image, at the
    /// engine profile's PIPs per revolution; else a cut speed the strategy keeps in rpm
    /// (`scalar.rev_cut_rpm`, unit rpm: RUTH's 1:6450, RUTH R8). `None` without an engine
    /// profile or any of them.
    // Gate: CONSUMERS[engine] "ui tachometer red zone" (pips_per_rev).
    pub fn rev_limit_rpm(&self) -> Option<f64> {
        let cpu = self.cpu()?;
        let ppr = self.profile()?.engine.as_ref()?.pips_per_rev as f64;
        let l = self.ledger.as_ref()?;
        if let Some(s) = l.scalar("rev_half_period").or_else(|| l.scalar("rev_cut_period")) {
            if s.width != Some(eec_emu::tables::Width::Word) || s.unit.as_deref() != Some("ms") {
                return None;
            }
            let period_ms = cpu.bus.peek16(s.addr?) as f64 * s.scale?;
            return (period_ms > 0.0 && ppr > 0.0).then(|| 60_000.0 / (period_ms * ppr));
        }
        let s = l.scalar("rev_cut_rpm").filter(|s| s.unit.as_deref() == Some("rpm"))?;
        s.value_in(&cpu.bus).filter(|r| *r > 0.0)
    }

    /// Everything known about the `kind` lookup at `addr`, as Markdown to define it from: the
    /// session's `lookup_details` bundle ([`eec_emu::details`]), built from the verified ledger
    /// (not the display units of [`Machine::definition`]), without its table and curve entries
    /// when it withholds its definition from this ROM.
    pub fn lookup_details(&self, kind: LookupKind, addr: u16) -> Result<String, String> {
        let (Some(Loaded { rom }), Some(rt), Some(code), Some(identity)) = (self.loaded.as_ref(), self.session.runtime(), self.session.code_map(), self.session.identity()) else { return Err("No ROM".into()) };
        let scope = details::Scope { cpu: &rt.cpu, cursor: &rt.cursor, code, identity, ledger: self.ledger.as_deref(), definition_withheld: self.definition_withheld, image: &rom.name, prog: None, bank: None };
        details::details(&scope, addr, Some(kind)).map(|d| d.text())
    }

    /// Whether the loaded strategy allows control `c`; otherwise the tooltip of the disabled
    /// control. Every gated control in the UI asks here.
    pub fn gate(&self, c: Control) -> Result<(), &'static str> {
        gates::gate(c, self.verdict_ok, self.strategy.is_some(), self.profile())
    }

    /// PIP edges per crankshaft revolution for the PIP RPM control: the core's rule for every
    /// front end ([`session::pips_per_rev_for`]).
    // Gate: CONSUMERS[engine] "ui PIP pulses per revolution" (through the session's rule).
    pub fn pips_per_rev(&self) -> f64 {
        session::pips_per_rev_for(self.ledger.as_deref()) as f64
    }

    /// Whether the strategy allows routine `r` to run: the engine for a routine that drives it,
    /// a self-test profile for STI and codes steps (KOEO, or KOER with the engine), a key-cycle
    /// profile for key cycles. Otherwise the tooltip of the disabled Run.
    pub fn routine_gate(&self, r: &eec_emu::routine::Routine) -> Result<(), &'static str> {
        // Gate: CONSUMERS[engine] "ui routine Run".
        if r.needs_engine() {
            self.gate(Control::RoutineRunEngine)?;
        }
        // Gate: CONSUMERS[self_test] "ui Run KOEO", CONSUMERS[self_test] "ui Run KOER".
        if r.uses_self_test() {
            self.gate(if r.needs_engine() { Control::RunKoer } else { Control::RunKoeo })?;
        }
        // Gate: CONSUMERS[key_cycle] "ui routine key cycle".
        if r.uses_key_cycle() {
            self.gate(Control::KeyCycle)?;
        }
        Ok(())
    }

    /// Whether Run may start routine `r`: the strategy must allow its steps
    /// ([`Machine::routine_gate`]), and a routine that drives the engine needs Engine as the
    /// vehicle. Otherwise the tooltip of the disabled Run.
    pub fn routine_run_gate(&self, r: &eec_emu::routine::Routine) -> Result<(), &'static str> {
        self.routine_gate(r)?;
        if r.needs_engine() && self.plant() != Plant::Engine {
            return Err(REQUIRES_ENGINE);
        }
        Ok(())
    }

    /// What drives HSI pin `i` when it is not the user's switch: the plant (the engine or the
    /// bench). `None` for a pin the user owns, or one the user's PIP control drives
    /// ([`Machine::pip_generated`]).
    pub fn hsi_driver(&self, i: usize) -> Option<Driver> {
        if self.owned_hsi() >> i & 1 == 1 {
            return Some(if self.engine().is_some() { Driver::Engine } else { Driver::Bench });
        }
        if self.generator_pins() >> i & 1 == 1 && !(i == 0 && self.pip_generated()) {
            return Some(Driver::Bench);
        }
        None
    }

    /// The PIP generator's rate: the PIP control's in Manual, the one vehicle that shows it;
    /// 0 (off) with any other vehicle, so a rate left set never drives HSI0 out of sight. The
    /// control keeps the value for the user's return to Manual.
    pub fn pip_generator_rpm(&self) -> f32 {
        if self.plant() == Plant::None { self.inputs.pip_rpm } else { 0.0 }
    }

    /// Whether the PIP control's generator drives HSI0 now.
    pub fn pip_generated(&self) -> bool {
        self.owned_hsi() & 1 == 0 && self.pip_half_period(self.pip_generator_rpm()) != 0
    }

    /// The PIP generator's rate as a square wave, Hz (0 = off), at [`Machine::pips_per_rev`].
    fn pip_hz(&self, rpm: f32) -> f64 {
        if rpm < 1.0 { 0.0 } else { rpm as f64 / 60.0 * self.pips_per_rev() }
    }

    /// The STI pin, where the self-test profile gives one.
    pub fn sti_pin(&self) -> Option<u8> {
        // Gate: CONSUMERS[self_test] "ui STI switch".
        self.gate(Control::StiSwitch).ok()?;
        self.profile()?.self_test.as_ref().and_then(|t| t.sti_hsi())
    }

    /// The STI line's A/D channel and grounded counts, where the self-test profile puts STI on
    /// an A/D channel.
    pub fn sti_ad(&self) -> Option<(u8, u16)> {
        // Gate: CONSUMERS[self_test] "ui STI switch".
        self.gate(Control::StiSwitch).ok()?;
        self.profile()?.self_test.as_ref().and_then(|t| t.sti_ad())
    }

    /// Whether the self-test profile gives an STI line (an HSI pin or an A/D channel).
    pub fn has_sti(&self) -> bool {
        self.sti_pin().is_some() || self.sti_ad().is_some()
    }

    /// The pin a grounded STI pulls low: the self-test profile's HSI pin; none when its STI is an
    /// A/D line, or with no self-test profile (STI is never grounded then: the switch and the
    /// routines' STI need the profile, and a load clears it).
    pub fn sti_level_pin(&self) -> Option<u8> {
        self.sti_pin()
    }

    /// The plant in use: the one asked for, where this strategy allows it.
    pub fn plant(&self) -> Plant {
        // Gate: CONSUMERS[bench] "ui Vehicle: Bench", CONSUMERS[engine] "ui Vehicle: Engine".
        let allowed = match self.inputs.plant {
            Plant::None => true,
            Plant::Bench => self.gate(Control::VehicleBench).is_ok(),
            Plant::Engine => self.gate(Control::VehicleEngine).is_ok(),
        };
        if allowed { self.inputs.plant } else { Plant::None }
    }

    /// Whether the bench is running.
    pub fn bench_active(&self) -> bool {
        self.plant() == Plant::Bench
    }

    /// The ignition key, the module's power and the START hold, which the key controls draw.
    pub fn power(&self) -> &ModulePower {
        self.session.power().unwrap_or(&self.idle_power)
    }

    /// The engine simulator, while it is the plant.
    /// The engine files this strategy can run on and the vehicle files, by id (RUTH on BOB B3);
    /// `None` without an engine profile.
    pub fn plant_offer(&self) -> Option<&(Vec<String>, Vec<String>)> {
        self.plant_offer.as_ref()
    }

    /// Runs the engine plant on the engine and vehicle files named (`None`: the ledger's link)
    /// through the session's `plant_files`; a running engine is rebuilt on them and the user's
    /// controls go back in.
    pub fn set_plant_files(&mut self, engine: Option<String>, vehicle: Option<String>) -> Result<(), String> {
        self.session.execute(SessionCommand::PlantFiles { engine, vehicle }).map_err(|e| e.to_string())?;
        self.apply_inputs();
        self.after_swap();
        Ok(())
    }

    /// The engine and vehicle files chosen in place of the ledger's links (`None`: the link).
    pub fn plant_files_chosen(&self) -> (Option<String>, Option<String>) {
        let f = self.session.plant_files();
        (f.engine.clone(), f.vehicle.clone())
    }

    pub fn engine(&self) -> Option<&EngineSim> {
        self.session.engine()
    }

    #[cfg(test)]
    pub fn engine_mut(&mut self) -> Option<&mut EngineSim> {
        match &mut self.session.runtime_mut()?.plant {
            runtime::Plant::Engine(e) => Some(e),
            _ => None,
        }
    }

    /// Changes the engine's controls: the one apply point for every engine control the UI and
    /// the controller have. The settings are checked and applied as the session's `engine`
    /// command does ([`session::apply_engine_settings`]), then logged. Settings that name no
    /// control change nothing and are not logged; a refused command changes nothing.
    pub fn engine_command(&mut self, s: EngineSettings, origin: Origin) -> Result<(), String> {
        if s == EngineSettings::default() {
            return Ok(());
        }
        if self.engine().is_none() {
            return Err("the vehicle is not the engine".into());
        }
        // The session's `engine` command: the ignition check (build plan D19) and the settings.
        self.session.execute(SessionCommand::Engine(s.clone())).map_err(|e| e.to_string())?;
        let t_s = self.run_states as f64 / self.states_per_second() as f64;
        self.record(LoggedCommand { t_s, origin, cmd: SessionCommand::Engine(s).to_value() });
        Ok(())
    }

    /// Adds or clears wire faults: the session's `fault_add` or `fault_clear`, checked there (the
    /// one validator), then logged with its time. A refused command changes and logs nothing.
    pub fn fault_command(&mut self, cmd: SessionCommand, origin: Origin) -> Result<(), String> {
        if !matches!(cmd, SessionCommand::FaultAdd { .. } | SessionCommand::FaultClear { .. }) {
            return Err("not a fault command".into());
        }
        if self.loaded.is_none() {
            return Err("no ROM loaded".into());
        }
        self.session.execute(cmd.clone()).map_err(|e| e.to_string())?;
        let t_s = self.run_states as f64 / self.states_per_second() as f64;
        self.push_log(LoggedCommand { t_s, origin, cmd: cmd.to_value() });
        Ok(())
    }

    /// What can be faulted on the loaded machine (none without a ROM).
    pub fn fault_target_map(&self) -> Option<eec_emu::faults::TargetMap> {
        self.session.fault_target_map()
    }

    /// The ledger's names for the bits of the phase profile's `fmem` byte (none without a
    /// profile, or where none is traced).
    pub fn fmem_bits(&self) -> Vec<eec_emu::ledger::RamBit> {
        self.session.phase_profile().map_or_else(Vec::new, |p| p.fmem_bits.clone())
    }

    /// What the module reads on analogue input `a` now, a wire fault's level included (none
    /// without a ROM).
    pub fn input_counts(&self, a: eec_emu::ledger::AnalogIn) -> Option<u16> {
        self.session.cpu().map(|cpu| a.seen(cpu))
    }

    /// The faults on the harness, and session states now (their windows' clock).
    pub fn faults(&self) -> (Vec<eec_emu::faults::Fault>, u64) {
        self.session.runtime().map_or((Vec::new(), 0), |rt| (rt.faults.faults().to_vec(), rt.session_states()))
    }

    /// Turns the key: the one logged apply point for the key, wherever the UI or the controller
    /// sends it. Applied through [`power::apply_key`] (Off and Acc need the key-cycle profile),
    /// then logged in the non-blocking form the session's `key` command takes, with its time.
    /// Key entries are never coalesced: a pad press and release, however close, are two entries
    /// (build plan D4). A refused command changes and logs nothing.
    pub fn key_command(&mut self, k: KeyCommand, origin: Origin) -> Result<(), String> {
        self.turn_key(k)?;
        let t_s = self.run_states as f64 / self.states_per_second() as f64;
        self.push_log(LoggedCommand { t_s, origin, cmd: key_log_command(&k).to_value() });
        Ok(())
    }

    /// Turns the key through [`power::apply_key`] and does the housekeeping of the power-on edge
    /// it made ([`Machine::powered_up`]). Off and Acc power the module off, so they need the
    /// key-cycle profile; On and Start need none. Routines come here too, unlogged (build plan
    /// D22).
    // Gate: CONSUMERS[key_cycle] "ui key switch" (Off and Acc only; On and Start need no KAM).
    fn turn_key(&mut self, k: KeyCommand) -> Result<(), String> {
        if !k.position.vpwr() {
            self.gate(Control::KeySwitch)?;
        }
        if self.loaded.is_none() {
            return Err("no ROM loaded".into());
        }
        // The session's key: the one apply point, with its power-on housekeeping.
        RoutineHost::set_key(&mut self.session, k.position, k.release)?;
        self.sync();
        Ok(())
    }

    /// The start phase now: from the strategy's RAM through the ledger's phase profile, else the
    /// engine plant's mode, else the module's power alone. `None` with no ROM.
    pub fn phase(&self) -> Option<PhaseReadout> {
        RoutineHost::phase(&self.session)
    }

    /// The start-phase changes since the ECU last powered up, as (emulated seconds, phase), oldest
    /// first: what the phase strip times its passed chips from.
    pub fn phase_since_power_on(&self) -> Vec<(f64, StartPhase)> {
        self.session.runtime().map_or_else(Vec::new, |r| r.phase.since_power_on(&r.power, r.cpu.states_per_second()))
    }

    /// Adds `c` to the log, coalescing pad commands ([`PAD_COALESCE_S`]).
    fn record(&mut self, c: LoggedCommand) {
        if let Some(last) = self.log.last_mut() {
            let same_fields = |a: &session::Value, b: &session::Value| match (a, b) {
                (session::Value::Map(a), session::Value::Map(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0),
                _ => false,
            };
            if c.origin == Origin::Pad && last.origin == Origin::Pad && c.t_s - self.coalesce_from <= PAD_COALESCE_S && same_fields(&last.cmd, &c.cmd) {
                *last = c;
                return;
            }
        }
        self.push_log(c);
    }

    /// Adds `c` to the log as its own entry, up to [`MAX_LOG`].
    fn push_log(&mut self, c: LoggedCommand) {
        if self.log.len() >= MAX_LOG {
            self.log_truncated = true;
            return;
        }
        self.coalesce_from = c.t_s;
        self.log.push(c);
    }

    /// Changes the harness inputs and pushes them into the CPU. Turning the bench on also sets its
    /// in-range sensor values (on A9L TP, NDS, EVP), which the user can then move.
    pub fn set_inputs(&mut self, f: impl FnOnce(&mut Inputs)) {
        let bench_was = self.bench_active();
        f(&mut self.inputs);
        if !bench_was && self.bench_active() {
            self.bench_presets();
        }
        self.apply_inputs();
    }

    // Gate: CONSUMERS[bench] "ui bench plant" (the KOEO A/D presets).
    fn bench_presets(&mut self) {
        let Some(l) = self.ledger.clone() else { return };
        let Some(b) = l.profile.bench.as_ref() else { return };
        // The A/D presets the UI shows and holds; a converter channel (EEC-V) is the bench's.
        for &(input, v) in &b.koeo_ad {
            if let eec_emu::ledger::AnalogIn::Ad(ch) = input {
                self.ad_values[ch] = v;
            }
        }
    }

    /// HSI pins driven by a generator or by the plant (their switches have no effect): the
    /// plant's own pins (on the bench its rest-low lines and IDM heartbeat, `BenchPlant::owned_hsi`),
    /// the PIP control's generator and the bench's BP wave, as the runtime counts them
    /// ([`runtime::generator_pins`]).
    pub fn generator_pins(&self) -> u8 {
        self.session.runtime().map_or(0, runtime::generator_pins)
    }

    /// A/D channels the plant drives (their sliders have no effect).
    pub fn owned_ad(&self) -> u16 {
        self.session.runtime().map_or(0, |r| r.plant.owned_ad())
    }

    /// Half period of the PIP square wave for `rpm` at [`Machine::pips_per_rev`].
    pub fn pip_half_period(&self, rpm: f32) -> u64 {
        session::wave_half_period(self.pip_hz(rpm), self.states_per_second())
    }

    /// HSI pins the plant drives itself (scheduled edges or its own generators).
    pub fn owned_hsi(&self) -> u8 {
        self.session.runtime().map_or(0, |r| r.plant.owned_hsi())
    }

    /// Pushes [`Inputs`] and the A/D values into the session: the plant the user chose (the
    /// session's `plant` command), then the runtime's inputs (the A/D values, the pin levels with
    /// STI, the PIP generator) through the runtime's one apply point
    /// ([`runtime::apply_inputs`]). Generators are only (re)started when their rate changes, and
    /// pins a generator or the plant drives keep their current level, so calling this again with
    /// unchanged inputs changes nothing.
    // Gate: CONSUMERS[bench] "ui bench plant" (the bench model and its BP wave).
    fn apply_inputs(&mut self) {
        let kind = match self.plant() {
            Plant::None => PlantKind::None,
            Plant::Bench => PlantKind::Bench,
            Plant::Engine => PlantKind::Engine,
        };
        if self.session.runtime().is_some_and(|r| r.plant.kind() != kind) {
            // Allowed: plant() offers only what the strategy's profile has.
            if let Err(e) = self.session.execute(SessionCommand::Plant(kind)) {
                eprintln!("plant: {e}");
            }
        }
        let levels = self.inputs.levels(self.sti_level_pin());
        let ad_hold = self.sti_ad().filter(|_| self.inputs.sti_grounded);
        let sti_grounded = self.inputs.sti_grounded && self.has_sti();
        let hz = self.pip_hz(self.pip_generator_rpm());
        let ppr = self.pips_per_rev() as u8;
        let ad = self.ad_values;
        let Some(rt) = self.session.runtime_mut() else { return };
        let i = &mut rt.inputs;
        i.ad = ad;
        i.hsi = levels;
        i.wave_hz[0] = hz;
        i.pips_per_rev = ppr;
        i.ad_hold = ad_hold;
        i.sti_grounded = sti_grounded;
        runtime::apply_inputs(rt);
    }

    /// The STO line (an LSO bit or an HSO channel), where the self-test profile gives it.
    fn sto_line(&self) -> Option<Pin> {
        // Gate: CONSUMERS[self_test] "ui Codes".
        self.gate(Control::Codes).ok()?;
        self.profile()?.self_test.as_ref().map(|t| t.sto_line)
    }

    /// The fast-block digit order the self-test profile gives ([1, 2, 3] without one).
    fn sto_order(&self) -> [u8; 3] {
        // Gate: CONSUMERS[self_test] "ui Codes".
        self.profile().and_then(|p| p.self_test.as_ref()).map_or([1, 2, 3], |t| t.fast_digit_order)
    }

    /// The LSO bit drawn as the CHECK ENGINE lamp, where the self-test profile names one.
    pub fn mil_bit(&self) -> Option<u8> {
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        self.gate(Control::Codes).ok()?;
        self.profile()?.self_test.as_ref()?.mil_bit
    }

    /// The fault lamp on any output the module drives (`self_test.mil`, `Profile::mil`), where
    /// the strategy has its self-test or its stored codes (a stored-code-only strategy's lamp on
    /// a device bit, as RUTH's).
    pub fn mil_pin(&self) -> Option<Pin> {
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        // Gate: CONSUMERS[obd] "ui CHECK ENGINE lamp".
        if self.gate(Control::Codes).is_err() && self.gate(Control::Obd).is_err() {
            return None;
        }
        self.profile()?.mil
    }

    /// What the CHECK ENGINE lamp shows: the self-test profile's LSO bit, or the lamp on another
    /// output; off with the gate's reason without a self-test profile; off and disabled for a
    /// profile that names no lamp.
    pub fn mil_lamp(&self) -> MilLamp {
        // Gate: CONSUMERS[self_test] "ui CHECK ENGINE lamp".
        match (self.mil_bit(), self.mil_pin(), self.gate(Control::Codes)) {
            (Some(b), _, _) => MilLamp::Bit(b),
            (None, Some(p), _) => MilLamp::Pin(p),
            (None, None, Err(tip)) => MilLamp::Gated(tip),
            (None, None, Ok(())) => MilLamp::NoLamp,
        }
    }

    /// Whether the CHECK ENGINE lamp is lit: an LSO bit high at any time since `since` (as
    /// [`Machine::lso_lit`]), another output as the module drives it now; `None` with no lamp or
    /// no machine.
    pub fn mil_lit(&self, since: u64) -> Option<bool> {
        let cpu = self.cpu()?;
        match self.mil_lamp() {
            MilLamp::Bit(b) | MilLamp::Pin(Pin::Lso(b)) => Some(self.lso_lit(since) >> b & 1 == 1),
            MilLamp::Pin(p) => Some(p.output_on(cpu.bus.periph.lso, cpu.bus.periph.bidir_out, &cpu.bus)),
            MilLamp::Gated(_) | MilLamp::NoLamp => None,
        }
    }

    /// The STO blocks decoded now, not cached (the Instruments window reads them each draw).
    pub fn sto_blocks_now(&self) -> Vec<StoBlock> {
        let (Some(line), order) = (self.sto_line(), self.sto_order()) else { return Vec::new() };
        self.session.runtime().map_or_else(Vec::new, |rt| runtime::sto_blocks(rt, line, order))
    }

    /// The self-test output line now (an LSO bit lit since `since`, as the lamp is): the Flash
    /// codes tab's lamp. `None` without a self-test profile.
    pub fn sto_lit(&self, since: u64) -> Option<bool> {
        let line = self.sto_line()?;
        let cpu = self.cpu()?;
        Some(match line {
            Pin::Lso(b) => self.lso_lit(since) >> b & 1 == 1,
            p => p.output_on(cpu.bus.periph.lso, cpu.bus.periph.bidir_out, &cpu.bus),
        })
    }

    /// The pulses of the slow-code digit being flashed now ([`eec_emu::sto::digit_count`]).
    /// `None` when no digit is being flashed.
    pub fn sto_counting(&self) -> Option<usize> {
        let line = self.sto_line()?;
        let rt = self.session.runtime()?;
        let now = rt.cpu.bus.periph.states as f64 / rt.cpu.states_per_second().max(1) as f64;
        eec_emu::sto::digit_count(&eec_emu::runtime::sto_pulses(rt, line), now)
    }

    /// The CHECK ENGINE lamp's output in words for its tooltip: the lamp signal's name and pin.
    pub fn mil_about(&self) -> Option<String> {
        let p = self.mil_pin()?;
        let name = self.ledger.as_ref().and_then(|l| l.signals.iter().find(|s| s.pin == p)).map(|s| s.display.clone().unwrap_or_else(|| s.name.clone()));
        Some(match name {
            Some(n) => format!("{n} ({p})"),
            None => p.to_string(),
        })
    }

    /// Whether the dashboard profile maps reading `role` (§4.13): false without the dashboard
    /// gate, and for an optional role the profile leaves out (`fuel_in_sync` on ANY1). A lamp
    /// whose role is missing is drawn disabled with [`crate::gates::NO_FLAG`].
    pub fn reading_role(&self, role: &str) -> bool {
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        self.gate(Control::Dashboard).is_ok() && self.profile().and_then(|p| p.dashboard.as_ref()).is_some_and(|d| d.entry(role).is_some())
    }

    /// What the module has learned of an automatic's ratios, where the ledger declares it
    /// ([`eec_emu::session::Session::ratio_learning`]).
    pub fn ratio_learning(&self) -> Option<eec_emu::ledger::LearnedRatios> {
        self.session.ratio_learning()
    }

    /// The switches the engine-running self-test wants worked (`[self_test] koer_switches`).
    pub fn koer_switches(&self) -> Vec<eec_emu::ledger::DriverControl> {
        self.profile().map_or_else(Vec::new, |p| p.koer_switches.clone())
    }

    /// Whether the ledger declares ratio learning (`[readings] gear_ratios`).
    pub fn declares_ratio_learning(&self) -> bool {
        self.profile().is_some_and(|p| p.ratio_learning.is_some())
    }

    /// The module's own readings, where the dashboard profile gives them.
    pub fn readings(&self) -> Option<DashboardReadings> {
        // Gate: CONSUMERS[dashboard] "ui Dashboard".
        self.gate(Control::Dashboard).ok()?;
        let d = self.profile()?.dashboard.as_ref()?;
        let _ = d;
        RoutineHost::readings(&self.session)
    }

    /// The ledger's blend relation over the table at `addr`, where the dashboard profile allows
    /// reading the module's RAM: the weight's name and value, and each table's share, e.g.
    /// "Blend  9574 75 %  95C4 25 %  Lugtmr 8/32".
    pub fn blend_line(&self, addr: u16) -> Option<String> {
        // Gate: CONSUMERS[dashboard] "ui relation lines".
        self.gate(Control::Dashboard).ok()?;
        let (l, cpu) = (self.ledger.as_ref()?, self.cpu()?);
        let in_rel = |id: &String| l.table(id).is_some_and(|t| t.def.addr == addr);
        let r = l.relations.iter().find(|r| r.kind == "blend" && r.tables.iter().any(in_rel))?;
        let (a, b) = (l.table(&r.a)?, l.table(&r.b)?);
        let w = l.ram(r.weight.strip_prefix("ram.")?)?;
        let full = r.full.max(1);
        let v = (w.read_raw(cpu) as i64).clamp(0, full);
        let pct = v as f64 / full as f64 * 100.0;
        Some(format!("Blend  {:04X} {:.0} %  {:04X} {:.0} %  {} {v}/{full}", a.def.addr, 100.0 - pct, b.def.addr, pct, w.name))
    }

    /// Whether `cmd`'s toolbar button is enabled. Its shortcut and its menu item do nothing while
    /// it is not: the button and the action handler both ask here.
    pub fn enabled(&self, cmd: Command) -> bool {
        match cmd {
            Command::KeyCycle => self.can_key_cycle(),
            Command::RunPause | Command::Step | Command::Reset | Command::Instruments => self.has_rom(),
        }
    }

    /// Whether Key cycle does anything now: a ROM is loaded, the strategy has a key-cycle
    /// profile and the key gives VPWR. Cmd-K is a no-op otherwise.
    pub fn can_key_cycle(&self) -> bool {
        self.has_rom() && self.key_cycle_gate().is_ok()
    }

    /// Whether Key cycle may run, else the tooltip of the disabled control: the strategy's
    /// key-cycle profile first, then the key, which must be On or Start (a key cycle from Off or
    /// Acc has no meaning, and [`power::key_cycle`] refuses it).
    pub fn key_cycle_gate(&self) -> Result<(), &'static str> {
        // Gate: CONSUMERS[key_cycle] "ui toolbar Key cycle".
        self.gate(Control::KeyCycle)?;
        if self.power().key().vpwr() { Ok(()) } else { Err(power::IGNITION_OFF) }
    }

    /// Stamps when each LSO bit was last high (see [`Machine::lso_lit`]) from the LSO changes
    /// the run harvested into the session's output history since the last look.
    fn read_lamps(&mut self) {
        let Some(rt) = self.session.runtime() else { return };
        let (o, p) = (&rt.outputs, &rt.cpu.bus.periph);
        let new = o.lso_total.saturating_sub(self.lso_read).min(o.lso.len() as u64) as usize;
        // A bit high before a change was high until it.
        let stamp = |high_at: &mut [u64; 8], value: u8, state: u64| (0..8).filter(|b| value >> b & 1 == 1).for_each(|b| high_at[b] = high_at[b].max(state));
        let mut prev = self.lso_seen;
        for ch in o.lso.iter().skip(o.lso.len() - new) {
            stamp(&mut self.lso_high_at, prev, ch.state);
            prev = ch.value;
        }
        stamp(&mut self.lso_high_at, p.lso, p.states);
        self.lso_seen = p.lso;
        self.lso_read = o.lso_total;
    }

    /// The LSO bits to light: those high now, and those high at any time after machine state
    /// `since` (a window's [`LampAnchor`]), so a pulse shorter than a frame still shows on the
    /// MIL. The LSO register readout stays the latch.
    pub fn lso_lit(&self, since: u64) -> u8 {
        let Some(cpu) = self.cpu() else { return 0 };
        (0..8).filter(|&b| self.lso_high_at[b] > since).fold(cpu.bus.periph.lso, |v, b| v | 1 << b)
    }

    /// The machine state lamps count from (see [`Machine::lso_lit`]): now.
    pub fn lamp_clock(&self) -> u64 {
        self.cpu().map_or(0, |c| c.bus.periph.states)
    }

    /// Trouble-code blocks decoded from the STO line (the self-test profile's) since the last load,
    /// reset or key cycle. Re-decoded when a new STO edge arrives, and every 0.1 s of emulated
    /// time so a code completes once enough quiet has followed it.
    pub fn sto_blocks(&mut self) -> &[StoBlock] {
        let (Some(line), order) = (self.sto_line(), self.sto_order()) else { return &[] };
        let Some(rt) = self.session.runtime() else { return &[] };
        let key = (rt.sto.edges.len(), rt.sto.gap, rt.cpu.bus.periph.states / STO_REFRESH_STATES);
        if self.sto_cache.as_ref().is_none_or(|c| c.key != key) {
            self.sto_cache = Some(StoCache { key, blocks: runtime::sto_blocks(rt, line, order) });
        }
        self.sto_cache.as_ref().map_or(&[], |c| &c.blocks)
    }

    /// The core's LSO log overflowed between two harvests, or an HSO line lost commands, so
    /// codes after this many emulated seconds are not decoded.
    pub fn sto_log_full_at(&self) -> Option<f64> {
        Some(self.session.runtime()?.sto.gap? as f64 / self.states_per_second() as f64)
    }

    pub fn set_ad(&mut self, ch: usize, value: u16) {
        let v = value.min(1023);
        if let Some(slot) = self.ad_values.get_mut(ch) {
            *slot = v;
        }
        // The plant may drive this channel: the value is kept and used once it stops.
        if let Some(rt) = self.session.runtime_mut().filter(|_| ch < 16) {
            rt.inputs.ad[ch] = v;
            runtime::apply_inputs(rt);
        }
    }

    pub fn regs(&self) -> [u8; 256] {
        let mut r = [0u8; 256];
        if let Some(cpu) = self.cpu() {
            for (i, b) in r.iter_mut().enumerate() {
                *b = cpu.bus.peek8(i as u16);
            }
        }
        r
    }

    /// Register bank `bank` (0-3) of an 8065's register file, 256 bytes from `bank` x 0x100: bank 0
    /// is [`Machine::regs`] (with the SFRs), banks 1-3 start with their zero register. An 8061
    /// has bank 0 only.
    pub fn regs_in(&self, bank: u8) -> [u8; 256] {
        match self.cpu() {
            Some(c) if bank > 0 && c.bus.x65.is_some() => std::array::from_fn(|i| c.bus.peek65(BOOT_BANK, (bank as u16 & 3) * 0x100 + i as u16)),
            _ => self.regs(),
        }
    }

    pub fn mark_baseline(&mut self) {
        self.baseline = self.regs();
    }

    /// The breakpoints: the session's debugger's, which every front end runs with.
    pub fn breakpoints(&self) -> &Breakpoints {
        &self.session.debugger().breakpoints
    }

    pub fn breakpoints_mut(&mut self) -> &mut Breakpoints {
        &mut self.session.debugger_mut().breakpoints
    }

    /// Which events stop a run (the session's debugger's).
    pub fn break_on(&self) -> BreakOn {
        self.session.debugger().break_on
    }

    pub fn break_on_mut(&mut self) -> &mut BreakOn {
        &mut self.session.debugger_mut().break_on
    }

    /// Call when the user starts a run. If the machine is resting where it last stopped on a
    /// breakpoint (or where a step left it), that instruction runs without stopping again; a
    /// breakpoint anywhere else, including at the reset vector of a fresh CPU, still fires (the
    /// core debugger's resume rule).
    pub fn begin_run(&mut self) {
        self.session.debugger_mut().begin_run();
        self.mark_baseline();
    }

    /// Executes exactly one instruction (ignoring a breakpoint at PC). While the module is
    /// unpowered there is none to execute: it returns at once with [`StopReason::Unpowered`].
    pub fn step(&mut self) -> RunOutcome {
        if self.has_rom() && !self.power().module_on() {
            return RunOutcome { stop: Some(StopReason::Unpowered), ..RunOutcome::default() };
        }
        self.mark_baseline();
        if let Some(at) = self.cpu().map(eec_emu::debug::code_at) {
            self.session.debugger_mut().begin_step(at);
        }
        self.run_inner(u64::MAX, 1, || false, true)
    }

    /// Step over: a call at the PC runs until it returns (the session's [`Session::step_over_goal`]),
    /// any other instruction is one step. At most [`GOAL_SECONDS`] of machine time.
    pub fn step_over(&mut self) -> RunOutcome {
        match self.session.step_over_goal() {
            Some(goal) => self.run_goal(goal),
            None => self.step(),
        }
    }

    /// Step out: runs until the routine at the PC returns to its caller. At most
    /// [`GOAL_SECONDS`] of machine time.
    pub fn step_out(&mut self) -> RunOutcome {
        match self.session.step_out_goal() {
            Some(goal) => self.run_goal(goal),
            None => RunOutcome::default(),
        }
    }

    /// Runs from the PC (the instruction there runs even on a breakpoint) toward `goal`.
    fn run_goal(&mut self, goal: eec_emu::debug::Goal) -> RunOutcome {
        if self.has_rom() && !self.power().module_on() {
            return RunOutcome { stop: Some(StopReason::Unpowered), ..RunOutcome::default() };
        }
        self.mark_baseline();
        let Some((at, per_s)) = self.cpu().map(|c| (eec_emu::debug::code_at(c), c.states_per_second())) else { return RunOutcome::default() };
        self.session.debugger_mut().begin_step(at);
        self.session.debugger_mut().set_goal(goal);
        self.run_inner((GOAL_SECONDS * per_s as f64) as u64, u64::MAX, || false, true)
    }

    /// Runs a ledger-draft command through the session (the Authoring window): open, change,
    /// write or discard the draft of the strategy's ledger file. They leave the machine's state
    /// as it is.
    pub fn authoring_command(&mut self, cmd: SessionCommand) -> Result<eec_emu::session::Value, String> {
        use SessionCommand as C;
        if !matches!(
            cmd,
            C::DraftOpen { .. } | C::Draft { .. } | C::Define { .. } | C::DefineLookup { .. } | C::SetLabel { .. } | C::AttachEvidence { .. } | C::DropEntry { .. } | C::DraftDiff | C::DraftWrite { .. } | C::DraftDiscard
        ) {
            return Err("not a draft command".into());
        }
        self.session.execute(cmd)
    }

    /// Runs a program-analysis command through the session (the Program window): a backward
    /// slice, a step of the RAM value search, or the call graph around a function. They leave the
    /// machine's state as it is.
    pub fn analysis_command(&mut self, cmd: SessionCommand) -> Result<eec_emu::session::Value, String> {
        use SessionCommand as C;
        if !matches!(cmd, C::Slice { .. } | C::FindValue { .. } | C::CallGraph { .. }) {
            return Err("not an analysis command".into());
        }
        self.session.execute(cmd)
    }

    /// The program database of the loaded image (built on first use), or `None` with no ROM.
    pub fn program(&self) -> Option<&eec_emu::program::Program> {
        self.has_rom().then(|| self.session.program().ok()).flatten()
    }

    /// Executions per code location since the load ([`eec_emu::program::Loc`]), for the
    /// disassembly's coverage strip and the Program window.
    pub fn executed(&self) -> &[u32] {
        self.session.executed()
    }

    /// A copy of the loaded image and its edits in a session of its own, for a census on another
    /// thread ([`Session::census_copy`]).
    pub fn census_copy(&self) -> Result<Session, String> {
        self.session.census_copy()
    }

    /// Adds a census's read heat to the session's (the Hex window's heat strip shows it).
    pub fn add_read_heat(&mut self, heat: &[u32]) {
        self.session.add_read_heat(heat);
    }

    /// Runs a debugger or notes command through the session (watchpoints, read heat, bookmarks,
    /// notes): the commands that leave the machine's state as it is.
    pub fn debug_command(&mut self, cmd: SessionCommand) -> Result<eec_emu::session::Value, String> {
        debug_assert!(matches!(
            cmd,
            SessionCommand::Watch { .. } | SessionCommand::Unwatch { .. } | SessionCommand::TrackReads { .. } | SessionCommand::Bookmark { .. } | SessionCommand::Unbookmark { .. } | SessionCommand::Notes { .. }
        ));
        self.session.execute(cmd)
    }

    /// Runs until `max_states` machine states or `max_instructions` have executed, a stop
    /// condition fires, or `out_of_time()` returns true (polled every
    /// [`runtime::CHECK_EVERY`] slots).
    ///
    /// The session's stepping loop ([`Session::advance_with`]), the one every front end runs,
    /// with the debugger as its hook: breakpoints and the trace apply only to executed
    /// instructions. Unpowered slots count against `max_states` only, so an
    /// instruction-bounded run (a step) ends with [`StopReason::Unpowered`] when the module is
    /// unpowered, and a run bounded by states (the run loop's frames) lets unpowered time pass.
    /// A power-on edge inside the run restarts the trace and the resume point at once.
    pub fn run(&mut self, max_states: u64, max_instructions: u64, out_of_time: impl FnMut() -> bool) -> RunOutcome {
        self.run_inner(max_states, max_instructions, out_of_time, false)
    }

    /// [`Machine::run`]; `stepped`: a step, after which the machine rests where a later run resumes
    /// without reporting a breakpoint there.
    fn run_inner(&mut self, max_states: u64, max_instructions: u64, out_of_time: impl FnMut() -> bool, stepped: bool) -> RunOutcome {
        let Some(start_states) = self.cpu().map(|c| c.states) else { return RunOutcome::default() };
        let by_instructions = max_instructions != u64::MAX;
        let limit = RunLimit {
            end: (max_states != u64::MAX).then(|| start_states.saturating_add(max_states)),
            max: by_instructions.then_some(max_instructions),
            key_back: false,
            task_done: false,
        };
        let banked = self.banked();
        let hook = TraceHook { trace: self.trace_on.then_some(&mut self.trace), banked, out_of_time };
        let (t, core_stop) = self.session.advance_debug(limit, hook, by_instructions);
        let rest = self.cpu().map_or(eec_emu::debug::CodeAt::new(BOOT_BANK, 0), eec_emu::debug::code_at);
        let stepped = stepped && core_stop.is_none() && !t.stopped_unpowered;
        self.session.debugger_mut().end(t.instructions, core_stop.as_ref(), rest, stepped);
        let mut stop = core_stop.map(stop_reason);
        if t.stopped_unpowered && stop.is_none() {
            stop = Some(StopReason::Unpowered);
        }
        self.sync();
        self.run_states += t.states;
        self.read_lamps();
        RunOutcome { instructions: t.instructions, states: t.states, stop }
    }

    pub fn periph_view(&self) -> Option<PeriphView> {
        let rt = self.session.runtime()?;
        let (cpu, outputs) = (&rt.cpu, &rt.outputs);
        let bus = &cpu.bus;
        let p = &bus.periph;
        // An 8065's immediate A/D is its own (V2f).
        let (ad_lo, ad_hi) = if bus.x65.is_some() { (bus.peek65(8, 0x04), bus.peek65(8, 0x05)) } else { (bus.peek8(0x04), bus.peek8(0x05)) };
        Some(PeriphView {
            lso: p.lso,
            bidi: bus.peek8(0x03),
            bidi_out: p.bidir_out,
            timer: p.timer,
            int_mask: p.int_mask,
            int_pending: p.int_pending,
            in_service: p.in_service_depth(),
            // An 8065's I/O status has its own layout (IOS65_BITS).
            io_status: if bus.x65.is_some() { bus.peek65(8, 0x0A) } else { bus.peek8(0x0A) },
            hsi_mask: p.hsi_mask,
            hsi_pins: bus.peek8(0x0B),
            // An 8065's CAM is its own (30 command slots; #30 and #31 hold the timers).
            hso_cam: match bus.x65.as_deref() {
                Some(x) => x.cam.slots.iter().flatten().map(|s| HsoEntry { time: s.time, cmd: s.cmd }).collect(),
                None => p.hso_cam.clone(),
            },
            hso_cam_depth: if bus.x65.is_some() { eec_emu::periph65::CAM_SLOTS } else { HSO_CAM_DEPTH },
            // The session moves the core's log into its output history at every run's end.
            hso_fired: outputs.hso_total as usize,
            hso_log_limit: MAX_OUTPUT_HISTORY,
            hso_log_full: outputs.hso_lost > 0,
            hso_overflows: p.hso_overflows,
            ad_channel: ad_lo & 0x0F,
            ad_result: ((ad_hi as u16) << 2) | (ad_lo >> 6) as u16,
            watchdog_enabled: p.watchdog_enabled,
            interrupts: cpu.stats.interrupts,
            duce: std::array::from_fn(|n| Pin::duce_duty(bus, n as u8)),
            expander: bus.x65.as_deref().map(|x| ExpanderView { enabled: x.expand, lso: x.lso_exp, lsi: x.lsi_in, model: x.lsi_model().name() }),
            irq65: bus.x65.as_deref().map(|x| Irq65View {
                pending: x.irq.pending,
                mask: x.irq.mask,
                taken: x.stats.interrupts,
                timer: x.master_timer(),
                alt_timer: x.alt_timer,
                watchdog_running: x.watchdog_running,
                watchdog_count: x.watchdog_count,
                watchdog_reset: x.watchdog_reset_flag,
                timed_ad: (x.ad.timed.channel, x.ad.timed.result),
                hlos: (x.hlos.count, x.hlos.armed, x.hlos.entries > 0),
            }),
        })
    }

    /// One HSO log entry: (HSO time, command, machine state when it fired).
    pub fn hso_event(&self, i: usize) -> Option<(u16, u8, u64)> {
        let e = self.session.runtime()?.outputs.hso.get(i)?;
        Some((e.time, e.cmd, e.state))
    }

    /// HSO commands in the session's output history (the newest [`MAX_OUTPUT_HISTORY`]).
    pub fn hso_len(&self) -> usize {
        self.session.runtime().map_or(0, |r| r.outputs.hso.len())
    }

    // ------------------------------------------------------------------ routines

    /// Polls the routine at its grid point if it is due ([`Session::poll_routine`]: the session
    /// is the routine's host, as in eec-bench), then catches up with what it did. Returns
    /// whether it polled.
    pub fn poll_routine(&mut self, run: &mut RoutineRun, clock: &mut RoutineClock) -> bool {
        let polled = self.session.poll_routine(run, clock);
        self.sync();
        polled
    }

    /// Runs `f` with the session as the routine's host (a test's own poll), then catches up
    /// with what it did.
    #[cfg(test)]
    pub fn with_host<T>(&mut self, f: impl FnOnce(&mut Session) -> T) -> T {
        let out = f(&mut self.session);
        self.sync();
        out
    }

    /// Cancels a running routine (its engine controls go back) through the session.
    pub fn cancel_routine(&mut self, run: &mut RoutineRun) {
        run.cancel(&mut self.session);
        self.sync();
    }
}

/// A key command as the session's `key` command takes it, in its non-blocking form: START's
/// release as `hold_s`, `hold` or `release: running` (with `max_s` when it is not the session's
/// default). The other positions take no release fields.
fn key_log_command(k: &KeyCommand) -> SessionCommand {
    let (mut hold_s, mut hold, mut release, mut max_s) = (None, false, false, None);
    if k.position == KeyPosition::Start {
        match k.release {
            Release::None => {}
            Release::For(s) => hold_s = Some(s),
            Release::Held => hold = true,
            Release::Running { max_s: m } => {
                release = true;
                max_s = (m != DEFAULT_START_MAX_S).then_some(m);
            }
        }
    }
    SessionCommand::Key { position: k.position, hold_s, hold, release, until: false, max_s }
}

#[cfg(test)]
pub(crate) mod tests;
