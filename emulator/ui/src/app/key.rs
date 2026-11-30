//! The ignition key: its positions, the starter held, a crank until the engine runs.

use super::*;

impl EecApp {
    // ------------------------------------------------------------------ the key

    /// Whether the window's key controls may turn the key to `pos` now; otherwise the tooltip of
    /// the disabled control (empty when its definition says enough). They need a ROM, and no
    /// routine running (it drives the key). Off and Acc power the ECU off, so they need the
    /// key-cycle profile; Start needs the engine profile and the Engine vehicle to crank.
    pub(crate) fn key_gate(&self, pos: KeyPosition) -> Result<(), &'static str> {
        if !self.has_rom() {
            return Err("");
        }
        if self.routine_running() {
            return Err(key_switch::ROUTINE_RUNNING);
        }
        match pos {
            // Gate: CONSUMERS[key_cycle] "ui key switch".
            KeyPosition::Off | KeyPosition::Acc => self.machine.gate(crate::gates::Control::KeySwitch),
            KeyPosition::On => Ok(()),
            // Gate: CONSUMERS[engine] "ui Start".
            KeyPosition::Start => {
                self.machine.gate(crate::gates::Control::Start)?;
                if self.machine.plant() == crate::machine::Plant::Engine { Ok(()) } else { Err("") }
            }
        }
    }

    /// Turns the key to Off, Acc or On (Start is the starter's: [`EecApp::starter_press`] or
    /// [`EecApp::crank`]). Does nothing while the control is disabled ([`EecApp::key_gate`]) or
    /// the key is already there. Into On from paused, the emulator runs.
    pub(crate) fn set_key(&mut self, pos: KeyPosition) {
        if pos == KeyPosition::Start || pos == self.machine.power().key() || self.key_gate(pos).is_err() {
            return;
        }
        match self.machine.key_command(KeyCommand { position: pos, release: Release::None }, Origin::Ui) {
            Ok(()) if pos.vpwr() && !self.running() => self.start_run(),
            Ok(()) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// `[` and `]`: the key one step towards Off or On ([`key_switch::step`]), never into Start.
    pub(crate) fn key_step(&mut self, dir: i8) {
        if self.has_rom() {
            self.set_key(key_switch::step(self.machine.power().key(), dir));
        }
    }

    /// The starter pressed by `by`: the key to Start, held until let go ([`EecApp::starter_let`]).
    /// From paused, the emulator runs.
    pub(crate) fn starter_press(&mut self, by: Press) {
        if self.key_gate(KeyPosition::Start).is_err() {
            return;
        }
        match self.starter.press(by, &mut self.machine) {
            Ok(true) if !self.running() => self.start_run(),
            Ok(_) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// Lets the starter go for `why`, when what pressed it is what comes up (or for a blur or a
    /// routine, whatever pressed it): the key springs back to On. Returns whether it moved.
    pub(crate) fn starter_let(&mut self, why: Let) -> bool {
        match self.starter.release(why, &mut self.machine) {
            Ok(moved) => moved,
            Err(e) => {
                self.toast(BannerKind::Error, e);
                false
            }
        }
    }

    /// Cranks until the engine runs: the key to Start, back to On when the engine runs or after
    /// [`DEFAULT_START_MAX_S`]. The Start button's and the Run menu's (a menu item cannot be
    /// held). From paused, the emulator runs.
    pub(crate) fn crank(&mut self) {
        if self.key_gate(KeyPosition::Start).is_err() {
            return;
        }
        let k = KeyCommand { position: KeyPosition::Start, release: Release::Running { max_s: DEFAULT_START_MAX_S } };
        match self.machine.key_command(k, Origin::Ui) {
            Ok(()) if !self.running() => self.start_run(),
            Ok(()) => {}
            Err(e) => self.toast(BannerKind::Error, e),
        }
    }

    /// Shows the Hex tab (the image as hex by region, with the inspector, watchpoints, the
    /// ledger tree, bookmarks, data and find).
    pub(crate) fn open_hex(&mut self, cx: &mut Context<Self>) {
        self.select_view(super::ViewTab::Hex, cx);
    }

    /// Shows the Authoring tab (the census board and the draft of the strategy's ledger file).
    pub(crate) fn open_authoring(&mut self, cx: &mut Context<Self>) {
        self.select_view(super::ViewTab::Authoring, cx);
    }

    /// Opens the Program window (functions, the call graph, references, blocks, slices and the
    /// RAM value search), or brings it to the front.
    pub(crate) fn open_program(&mut self, cx: &mut Context<Self>) {
        if !self.machine.has_rom() {
            return;
        }
        if let Some(h) = self.program
            && h.update(cx, |_, window, _| window.activate_window()).is_ok()
        {
            return;
        }
        let app = cx.entity().downgrade();
        cx.defer(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1160.), px(780.)), cx))),
                window_min_size: Some(size(px(900.), px(520.))),
                titlebar: Some(TitlebarOptions { title: Some("Program".into()), ..Default::default() }),
                ..Default::default()
            };
            let weak = app.clone();
            let opened = gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| crate::program_window::ProgramWindow::new(weak, window, cx)));
            let _ = app.update(cx, |this, cx| {
                match opened {
                    Ok((h, _)) => this.program = Some(h),
                    Err(e) => this.set_banner(BannerKind::Error, format!("Can't open Program: {e}")),
                }
                cx.notify();
            });
        });
    }

    /// Shows `lo..=hi` in the Hex tab.
    pub(crate) fn show_in_hex(&mut self, lo: eec_emu::program::Loc, hi: eec_emu::program::Loc, cx: &mut Context<Self>) {
        self.hex_reveal = Some((lo, hi));
        self.open_hex(cx);
        if let Some(h) = self.views.hex.clone() {
            h.update(cx, |_, cx| cx.notify());
        }
    }

    /// Shows the Instruments tab (dashboard, tables, curves, engine bay, scan tool, flash codes).
    pub(crate) fn open_instruments(&mut self, cx: &mut Context<Self>) {
        // Cmd-I does nothing while Instruments is disabled.
        if self.machine.enabled(Command::Instruments) {
            self.select_view(super::ViewTab::Instruments, cx);
        }
    }
}
