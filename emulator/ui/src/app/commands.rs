//! The toolbar's and the menus' commands: open, reset, key cycle, run and pause, step.

use super::*;

impl EecApp {
    // ------------------------------------------------------------------ commands

    /// A ROM read from `path` (the command line, Open ROM): loaded, or the read error as a banner
    /// with the path in its tooltip (the machine, if any, carries on).
    pub(crate) fn opened(&mut self, path: &Path, rom: Result<Rom, String>) {
        match rom {
            Ok(rom) => self.load_rom(rom),
            Err(e) => self.set_banner_detail(BannerKind::Error, e, display_path(path)),
        }
    }

    pub(crate) fn load_rom(&mut self, rom: Rom) {
        let (name, size) = (rom.name.clone(), rom.image.len());
        if size == 0 {
            // Checked before loading, so the current machine (if any) is left alone.
            self.set_banner(BannerKind::Error, format!("Can't load {name}: empty file"));
            return;
        }
        self.cancel_routine("ROM opened");
        // The outgoing image's kept memory is saved before the new image replaces it.
        self.save_kam();
        match self.machine.load(rom) {
            Ok(()) => {
                self.restore_kam();
                self.labels = self.machine.labels.clone();
                self.ad_sliders_stale = true; // the bench may have set sensor values
                self.run = RunState::Paused;
                self.banner = None;
                self.seen_wd_resets = 0;
                self.last_wd_toast = None;
                if let Some((kind, text)) = rom_size_notice(&name, size, self.machine.cpu().and_then(|c| c.bus.image.as_ref())) {
                    self.set_banner(kind, text);
                }
                if self.machine.found.state == crate::machine::LedgerState::Memory
                    && let Some(dir) = self.machine.found.path.clone()
                    && !self.memory_toasted.contains(&dir)
                {
                    eprintln!("Can't write beside the ROM: {}", dir.display());
                    self.memory_toasted.push(dir);
                    self.toast(BannerKind::Info, LEDGER_IN_MEMORY);
                }
                self.disasm_sel = None;
                self.listing.clear();
                self.rebuild_listing();
                self.rebase_clock();
                self.show_pc(true);
            }
            Err(e) => self.set_banner(BannerKind::Error, e),
        }
    }

    pub(super) fn rebuild_listing(&mut self) {
        let (listing, m) = (&mut self.listing, &self.machine);
        if let Some(cpu) = m.cpu() {
            if listing.rows.is_empty() {
                listing.bank = m.fetch_bank();
            }
            let base = if listing.rows.is_empty() { cpu.bus.rom_start } else { listing.base };
            let bank = listing.bank;
            listing.build(base, |a| m.decode(bank, a).map_or(1, |i| i.len));
        }
    }

    /// The listing's row for `addr` in program bank `bank` (the listing switches to that bank):
    /// with `exact`, `addr` made a row start; otherwise the row containing it.
    pub(crate) fn listing_row(&mut self, bank: u8, addr: u16, exact: bool) -> Option<usize> {
        let (listing, m) = (&mut self.listing, &self.machine);
        let cpu = m.cpu()?;
        if listing.set_bank(bank) {
            listing.build(cpu.bus.rom_start, |a| m.decode(bank, a).map_or(1, |i| i.len));
        }
        if exact {
            Some(listing.ensure(addr, |a| m.decode(bank, a).map_or(1, |i| i.len)))
        } else {
            listing.nearest_row(addr)
        }
    }

    /// The app's clock: the wall clock, or under the screenshot harness the simulated time of the
    /// frame it drives, so no timestamp the app takes reads the wall clock inside a simulated run.
    pub(super) fn now(&self) -> Instant {
        #[cfg(all(test, feature = "shots"))]
        if let Some(t) = self.sim_now {
            return t;
        }
        Instant::now()
    }

    pub(crate) fn rebase_clock(&mut self) {
        self.pacer.reset();
        self.meter.reset();
        self.last_tick = self.now();
    }

    pub(crate) fn start_run(&mut self) {
        // Space does nothing while Run is disabled.
        if !self.machine.enabled(Command::RunPause) {
            return;
        }
        self.machine.begin_run();
        self.run = RunState::Running;
        self.reg_changes.restart();
        self.last_follow = None;
        self.pc_mark = None;
        if self.banner.as_ref().is_some_and(|b| b.kind != BannerKind::Error) {
            self.banner = None;
        }
        self.rebase_clock();
    }

    /// Pauses a run. A stop the run chip shows stays shown.
    pub(crate) fn pause(&mut self) {
        if self.run == RunState::Running {
            self.run = RunState::Paused;
        }
        self.lamps_from_now();
        self.show_pc(true);
    }

    /// The lamps count from now: paused they show the latch, and after a step what the step set.
    pub(super) fn lamps_from_now(&mut self) {
        let now = self.machine.lamp_clock();
        self.lamp = LampAnchor::at(now);
        self.lamp_since = now;
    }

    pub(crate) fn running(&self) -> bool {
        self.run.running()
    }

    /// Reset and Key cycle: the run chip no longer shows the last stop; a run in progress goes on.
    pub(super) fn clear_stop(&mut self) {
        if let RunState::Stopped(_) = self.run {
            self.run = RunState::Paused;
        }
    }

    pub(crate) fn toggle_run(&mut self) {
        if self.running() { self.pause() } else { self.start_run() }
    }

    pub(crate) fn set_speed(&mut self, s: Speed) {
        self.speed = s;
        self.rebase_clock(); // re-anchor the pacer: no catch-up burst
    }

    /// Makes `kind` the theme of both windows and remembers it.
    pub(crate) fn set_theme(&mut self, kind: theme::ThemeKind, cx: &mut App) {
        theme::apply(kind, cx);
        self.settings.theme = kind;
        settings::save(&self.settings);
        cx.refresh_windows();
    }

    /// Makes `kind` the Dashboard's cluster look and remembers it.
    pub(crate) fn set_cluster(&mut self, kind: crate::cluster::ClusterKind, cx: &mut App) {
        crate::cluster::set(kind);
        self.settings.cluster = kind;
        settings::save(&self.settings);
        cx.refresh_windows();
    }

    /// Makes `u` the display units of both windows and remembers it.
    pub(crate) fn set_units(&mut self, u: crate::units::UnitSystem, cx: &mut App) {
        crate::units::set(u);
        self.settings.units = u;
        settings::save(&self.settings);
        cx.refresh_windows();
    }

    /// Cmd-L: puts the keys in the disassembly's go-to field, its text selected.
    pub(crate) fn focus_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_rom() {
            return;
        }
        self.goto_input.update(cx, |st, cx| {
            st.focus(window, cx);
            st.select_all(window, cx);
        });
    }

    /// What the menu bar shows now.
    pub(super) fn menu_state(&self) -> crate::menus::MenuState {
        crate::menus::MenuState {
            has_rom: self.has_rom(),
            unsaved: self.unsaved_now(),
            can_key_cycle: self.machine.enabled(Command::KeyCycle),
            can_clear_kam: self.machine.kam_key().is_some() && self.machine.enabled(Command::Reset),
            can_key_off: self.key_gate(KeyPosition::Off).is_ok(),
            can_key_on: self.key_gate(KeyPosition::On).is_ok(),
            can_crank: self.key_gate(KeyPosition::Start).is_ok(),
            speed: self.speed,
            break_on: self.machine.break_on(),
            trace: self.machine.trace_on,
            coverage: self.coverage_on,
            theme: theme::kind(),
            cluster: crate::cluster::kind(),
            library: self.settings.library.iter().map(|p| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())).collect(),
            units: crate::units::system(),
            torn: self.torn.iter().filter_map(|x| super::ViewTab::ALL.iter().position(|&t| t == x.tab).map(|i| (i, x.tab.name()))).collect(),
        }
    }

    pub(crate) fn step_once(&mut self) {
        if !self.machine.enabled(Command::Step) {
            return;
        }
        self.run = RunState::Paused; // a new stop from this step replaces it below
        self.lamps_from_now();
        let out = self.machine.step();
        if let Some(r) = out.stop {
            self.stopped(r);
        }
        self.show_pc(true);
    }

    /// Step over (`out` false: a call at the PC runs until it returns) or step out (`out`: the
    /// routine at the PC runs until it returns to its caller).
    pub(crate) fn step_goal(&mut self, out: bool) {
        if !self.machine.enabled(Command::Step) {
            return;
        }
        self.run = RunState::Paused;
        self.lamps_from_now();
        let out = if out { self.machine.step_out() } else { self.machine.step_over() };
        if let Some(r) = out.stop {
            self.stopped(r);
        }
        self.show_pc(true);
    }

    pub(crate) fn reset(&mut self) {
        // Cmd-R does nothing while Reset is disabled.
        if !self.machine.enabled(Command::Reset) {
            return;
        }
        self.cancel_routine("Reset");
        match self.machine.reset() {
            Ok(()) => {
                // No begin_run here, even while running: the fresh CPU never stopped at its
                // reset vector, so a breakpoint there must still fire.
                self.seen_wd_resets = 0;
                self.last_wd_toast = None;
                self.clear_stop();
                self.rebase_clock();
                self.show_pc(true);
            }
            Err(e) => self.set_banner(BannerKind::Error, e),
        }
    }

    /// Power off and on keeping Keep-Alive Memory (the self-test needs a valid KAM to pass).
    pub(crate) fn key_cycle(&mut self) {
        // Cmd-K does nothing while Key cycle is disabled (no key-cycle profile, or the key Off or
        // Acc), and so leaves a running routine alone.
        if !self.machine.enabled(Command::KeyCycle) {
            return;
        }
        self.cancel_routine("Key cycle");
        match self.machine.key_cycle() {
            Ok(()) => self.after_key_cycle(),
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// Saves the module's kept memory for the image open now (kam_store.rs); quietly nothing for
    /// a strategy with no key-cycle profile.
    pub(crate) fn save_kam(&mut self) {
        let (Some(key), Some(bytes)) = (self.machine.kam_key(), self.machine.kam_bytes()) else { return };
        if let Err(e) = crate::kam_store::save(&key, &bytes) {
            eprintln!("Can't save KAM: {e}");
        }
    }

    /// Puts back the kept memory saved for the image just opened, if there is one: the module
    /// powers up on it as in a car whose battery stayed connected. A file that no longer fits the
    /// strategy (its kept range changed) is left unused.
    fn restore_kam(&mut self) {
        let Some(key) = self.machine.kam_key() else { return };
        let Some(bytes) = crate::kam_store::load(&key) else { return };
        match self.machine.kam_restore(bytes) {
            Ok(()) => self.after_key_cycle(),
            Err(e) => eprintln!("Can't restore KAM for {key}: {e}"),
        }
    }

    /// Clear KAM: the battery disconnected. A power-on reset (the module keeps nothing), and the
    /// copy saved for this image between launches is deleted.
    pub(crate) fn clear_kam(&mut self) {
        // Gate: CONSUMERS[key_cycle] "ui Clear KAM".
        let Some(key) = self.machine.kam_key() else { return };
        if !self.machine.enabled(Command::Reset) {
            return;
        }
        self.reset();
        if let Err(e) = crate::kam_store::clear(&key) {
            self.toast(BannerKind::Error, format!("Can't delete the saved KAM: {e}"));
        }
    }

    pub(super) fn after_key_cycle(&mut self) {
        self.seen_wd_resets = self.machine.cpu().map_or(0, |c| c.stats.watchdog_resets);
        self.clear_stop();
        // Inside a frame (a routine's key cycle) `last_tick` is that frame's start, and from Cmd-K
        // under one tick old: only the pacer and meter restart, so no catch-up burst follows.
        self.pacer.reset();
        self.meter.reset();
        self.show_pc(true);
    }
}
