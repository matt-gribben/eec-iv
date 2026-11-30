//! Routines: run, cancel, poll on the grid, and the engine controls they hold.

use super::*;

impl EecApp {
    // ------------------------------------------------------------------ routines

    pub(crate) fn routine_running(&self) -> bool {
        self.routine.as_ref().is_some_and(RoutineRun::is_running)
    }

    /// Parses the editor's text and runs it; the emulator starts if it was paused. Does nothing
    /// while Run is disabled ([`Machine::routine_run_gate`]): no ROM, a parse error (shown in the
    /// editor), or a routine the strategy or the vehicle can't run.
    pub(crate) fn run_routine(&mut self, cx: &mut Context<Self>) {
        let text = self.routine_editor.read(cx).value().to_string();
        let Ok(r) = routine_core::parse(&text) else { return };
        self.start_routine(r);
    }

    /// Runs `r` (the editor's routine, or a built-in such as KOEO); does nothing while Run is
    /// disabled for it. Returns whether it started.
    pub(crate) fn start_routine(&mut self, r: routine_core::Routine) -> bool {
        if !self.has_rom() || self.machine.routine_run_gate(&r).is_err() {
            return false;
        }
        self.cancel_routine("Replaced");
        // The routine drives the key from here: a starter the window holds is let go first.
        self.starter_let(Let::Routine);
        self.routine = Some(RoutineRun::new(r));
        self.routine_clock = RoutineClock::new(self.machine.states_per_second());
        self.routine_gen = self.machine.generation();
        if !self.running() {
            self.start_run();
        }
        true
    }

    /// Stops the running routine, if any. The Vehicle tab's sliders, gear and dyno, and with
    /// them the engine's controls, return to the user's values before the next draw
    /// ([`EecApp::track_held`]).
    pub(crate) fn cancel_routine(&mut self, why: &str) {
        if let Some(run) = self.routine.as_mut().filter(|r| r.is_running()) {
            self.machine.cancel_routine(run);
            if let Some(l) = run.log.last_mut() {
                l.text = why.to_string();
            }
            run.status = RunStatus::Aborted(why.to_string());
        }
    }

    /// Polls the routine at its grid points ([`RoutineClock`]); reports a key cycle it made and
    /// its end.
    pub(super) fn poll_routine(&mut self) {
        let Some(mut run) = self.routine.take() else { return };
        if run.is_running() {
            if self.machine.generation() != self.routine_gen {
                // Reset or Open outside the routine: its deadlines are on the old clock.
                self.machine.cancel_routine(&mut run);
            } else if self.machine.poll_routine(&mut run, &mut self.routine_clock) {
                if self.machine.generation() != self.routine_gen {
                    self.routine_gen = self.machine.generation();
                    self.after_key_cycle();
                }
                if !run.is_running() {
                    self.report_routine_end(&run);
                }
            }
        }
        self.routine = Some(run);
    }

    pub(super) fn report_routine_end(&mut self, run: &RoutineRun) {
        if let Some(mut t) = routine_toast(run, self.tab == BottomTab::Routines) {
            if let Some(codes) = self.self_test_codes(run) {
                t.text = format!("{}: codes {codes}", t.text);
            }
            self.toasts.push(t);
        }
    }

    /// The codes a self-test routine (the built-in KOEO or KOER) got: the last fast block the
    /// ECU sent since the routine started, each code with its description where it has one.
    fn self_test_codes(&self, run: &RoutineRun) -> Option<String> {
        if !crate::instruments::self_test_names().contains(&run.routine.name) {
            return None;
        }
        let since = run.started_s()?;
        let block = self.machine.sto_blocks_now().into_iter().rev().find(|b| b.class == eec_emu::sto::PulseClass::Fast && !b.codes.is_empty() && b.start >= since)?;
        let words: Vec<String> = block
            .codes
            .iter()
            .map(|c| {
                let c = c.to_string();
                match self.machine.code_text(&c) {
                    Some(t) => format!("{c} ({t})"),
                    None => c,
                }
            })
            .collect();
        Some(words.join(", "))
    }

    /// A routine took the engine (keep the user's controls) or let it go (put them back in the
    /// sliders and the engine). Called at the start of every frame, after the routine's poll and
    /// before every draw, so the user's sliders are never drawn at the routine's values.
    pub(super) fn track_held(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let driven = self.routine_drives_engine();
        let s = &self.engine_sliders;
        let sliders = [&s.rpm, &s.throttle, &s.mph, &s.brake, &s.ambient];
        let engine = self.machine.engine();
        let Some(user) = self.held.track(driven, || UserEngine::read(sliders.map(|e| e.read(cx).value().start() as f64), engine)) else { return };
        for (slider, v) in sliders.into_iter().zip(user.sliders) {
            slider.update(cx, |st, cx| st.set_value(v as f32, window, cx));
        }
        if let Some(s) = self.machine.engine().map(|e| user.settings(e)) {
            self.engine_ui(s);
        }
    }

    /// While a routine drives the engine, the Vehicle tab's sliders follow its controls.
    pub(super) fn sync_engine_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.machine.engine() else { return };
        let c = &e.ctl;
        let s = &self.engine_sliders;
        for (slider, v) in [(&s.rpm, c.rpm), (&s.throttle, c.throttle * 100.0), (&s.mph, c.mph), (&s.brake, c.brake * 100.0), (&s.ambient, c.ambient_c)] {
            let v = v as f32;
            slider.update(cx, |st, cx| {
                if (st.value().start() - v).abs() > 0.01 {
                    st.set_value(v, window, cx);
                }
            });
        }
    }

    /// Changes the harness inputs (HSI switches, STI, PIP, plant) in the machine. A new engine
    /// simulator picks up the Vehicle tab's slider positions.
    pub(crate) fn set_inputs(&mut self, f: impl FnOnce(&mut Inputs)) {
        self.machine.set_inputs(f);
        self.ad_sliders_stale = true;
        self.engine_from_sliders_pending = true;
    }

    pub(super) fn sync_ad_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (slider, &v) in self.ad_sliders.iter().zip(&self.machine.ad_values) {
            slider.update(cx, |s, cx| {
                if s.value().start() != v as f32 {
                    s.set_value(v as f32, window, cx);
                }
            });
        }
        self.ad_sliders_stale = false;
    }

    /// The emulator stopped by itself: the run chip shows why (no banner).
    pub(super) fn stopped(&mut self, reason: StopReason) {
        self.run = RunState::Stopped(reason);
        self.show_pc(true);
    }

    /// Brings PC into view. `exact` (paused) makes PC a row start, re-syncing the listing.
    pub(super) fn show_pc(&mut self, exact: bool) {
        if !self.follow_pc {
            return;
        }
        let Some(pc) = self.machine.cpu().map(|c| c.pc) else { return };
        let bank = self.machine.fetch_bank();
        // A running listing in another bank waits for the next exact show (a pause, a step).
        let row = if exact || self.listing.bank == bank { self.listing_row(bank, pc, exact) } else { None };
        if let Some(row) = row {
            self.disasm_scroll.scroll_to_item(row, ScrollStrategy::Center);
        }
    }

    pub(super) fn goto_flag(&mut self, which: Goto) -> &mut bool {
        match which {
            Goto::Disasm => &mut self.goto_invalid,
            Goto::Memory => &mut self.mem_invalid,
        }
    }

    /// Enter in a go-to field. A valid address scrolls there and gives focus back to the root;
    /// an invalid one marks the field (ERROR border, tooltip) and keeps its text selected in it,
    /// until the next edit. No banner either way.
    pub(crate) fn submit_goto(&mut self, which: Goto, window: &mut Window, cx: &mut Context<Self>) {
        let input = match which {
            Goto::Disasm => self.goto_input.clone(),
            Goto::Memory => self.mem_input.clone(),
        };
        match parse_loc(&input.read(cx).value()) {
            Ok((bank, a)) => {
                match which {
                    Goto::Disasm => self.goto_disasm(bank.unwrap_or(self.listing.bank), a),
                    Goto::Memory => {
                        if let Some(b) = bank {
                            self.mem_bank = b;
                        }
                        self.mem_scroll.scroll_to_item_strict(a as usize / 16, ScrollStrategy::Top)
                    }
                }
                *self.goto_flag(which) = false;
                window.focus(&self.focus, cx);
            }
            Err(_) => {
                *self.goto_flag(which) = true;
                input.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
            }
        }
        cx.notify();
    }

    /// F9: a breakpoint on or off at the selected row, or at the PC with no row selected.
    pub(crate) fn toggle_breakpoint(&mut self) {
        let Some(pc) = self.machine.cpu().map(|c| c.pc) else { return };
        let (bank, addr) = self.disasm_sel.unwrap_or((self.machine.fetch_bank(), pc));
        self.machine.breakpoints_mut().toggle_at(bank, addr);
    }

    /// Shows `addr` in program bank `bank` in the disassembly (Follow PC goes off).
    pub(crate) fn goto_disasm(&mut self, bank: u8, addr: u16) {
        let Some(row) = self.listing_row(bank, addr, true) else { return };
        self.follow_pc = false;
        self.disasm_scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
    }

    /// Open ROM…: asks first when the image has unsaved edits, then the file picker.
    pub(crate) fn open_rom_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(Leave::Open, window, cx);
    }

    /// The Open ROM file picker.
    pub(crate) fn open_rom_picker(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open ROM".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = path.clone();
            let rom = cx.background_executor().spawn(async move { Rom::from_path(read) }).await;
            let _ = this.update(cx, |this, cx| {
                this.opened(&path, rom);
                cx.notify();
            });
        })
        .detach();
    }

    /// File > Add Library Folder…: a folder of strategy folders, read now and at every start.
    pub(crate) fn add_library_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Add".into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| {
                this.add_library_folder(path);
                cx.notify();
            });
        })
        .detach();
    }

    /// Adds `dir` to the library folders (once), saves the setting and reads the library again.
    pub(crate) fn add_library_folder(&mut self, dir: PathBuf) {
        let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
        if !self.settings.library.contains(&dir) {
            self.settings.library.push(dir);
            settings::save(&self.settings);
        }
        self.read_library();
    }

    /// File > Library Folders > the `n`th: stops reading it, after a confirm.
    pub(crate) fn remove_library_folder(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.settings.library.get(n).cloned() else { return };
        let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
        let answer = window.prompt(PromptLevel::Warning, &format!("Stop reading \"{name}\"?"), None, &["Remove", "Cancel"], cx);
        cx.spawn(async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                this.settings.library.retain(|p| *p != dir);
                settings::save(&this.settings);
                this.read_library();
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens or closes the identity card (the screenshot harness).
    #[cfg(all(test, feature = "shots"))]
    pub(crate) fn show_identity(&mut self, open: bool) {
        self.identity_open = open;
    }

    /// Reads the library folders again: the next ROM opened matches against them, and the index
    /// records them.
    pub(super) fn read_library(&mut self) {
        let (registry, roots, refused) = library_registry(&self.settings.library);
        self.machine.set_library(registry, roots);
        if refused {
            self.toast(BannerKind::Warning, LEDGERS_REFUSED);
        }
    }
}
