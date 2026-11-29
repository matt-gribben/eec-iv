//! The run loop: a frame's budget of machine time, the pacer, the stops and the toasts.

use super::*;

impl EecApp {
    // ------------------------------------------------------------------ run loop

    pub(super) fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Under the harness a timer wake (a hover's test clock) runs a frame at the simulated time.
        #[cfg(all(test, feature = "shots"))]
        if let Some(t) = self.sim_now {
            return self.frame(t, &move || t, window, cx);
        }
        self.frame(Instant::now(), &Instant::now, window, cx);
        self.feed_sound();
    }

    /// The engine sound's share of a tick: the firings the frame ran, played while the machine
    /// runs at real time (1x); paused or faster, it fades out.
    pub(super) fn feed_sound(&mut self) {
        let live = self.running() && self.speed == Speed::X1;
        let clock = self.machine.cpu().map(|c| (c.states, c.states_per_second() as f64));
        let Some(sound) = self.sound.as_mut() else { return };
        match (self.machine.engine(), clock) {
            (Some(e), Some((states, sps))) => sound.feed(Some(e), states, sps, live),
            _ => sound.feed(None, 0, 1.0, false),
        }
    }

    /// Turns the engine sound on (opening the default output device) or off.
    pub(crate) fn set_sound(&mut self, on: bool) {
        if !on {
            self.sound = None;
            return;
        }
        if self.sound.is_none() {
            match crate::sound_out::EngineSound::open(SOUND_VOLUME) {
                Ok(s) => self.sound = Some(s),
                Err(e) => self.toast(crate::app::BannerKind::Error, e),
            }
        }
    }

    pub(crate) fn sound_on(&self) -> bool {
        self.sound.is_some()
    }

    /// One run-loop frame at `now`: the time since the last frame gives the state budget, and
    /// `clock` ends the frame's work after [`FRAME_BUDGET`] (the screenshot harness passes a
    /// simulated `now` and a clock that stands still, so its frames are reproducible).
    pub(super) fn frame(&mut self, now: Instant, clock: &dyn Fn() -> Instant, window: &mut Window, cx: &mut Context<Self>) {
        let dt = now.duration_since(self.last_tick);
        self.last_tick = now;
        self.track_held(window, cx);
        if self.ad_sliders_stale {
            self.sync_ad_sliders(window, cx);
            cx.notify();
        }
        if self.engine_from_sliders_pending {
            self.engine_from_sliders_pending = false;
            let s = &self.engine_sliders;
            let val = |e: &Entity<SliderState>| e.read(cx).value().start() as f64;
            let sliders = [val(&s.rpm), val(&s.throttle), val(&s.mph), val(&s.brake), val(&s.ambient)];
            if let Some(s) = self.machine.engine().map(|e| controls::slider_settings(sliders, e)) {
                self.engine_ui(s);
            }
        }
        if !self.running() || !self.has_rom() {
            // A control used while paused (a refused engine command) still shows its toast now.
            self.show_toasts(window, cx);
            return;
        }
        let budget = self.pacer.budget(self.speed, dt, self.machine.states_per_second() as f64);
        let deadline = now + FRAME_BUDGET;
        let out = if self.routine_running() {
            // Polled after the slider copy above, so a plant switch made by Run keeps the
            // routine's settings.
            self.poll_routine();
            let mut total = RunOutcome::default();
            while total.states < budget && total.stop.is_none() && clock() < deadline {
                let now = self.machine.cpu().map_or(0, |c| c.bus.periph.states);
                let out = self.machine.run(self.routine_clock.slice(now, budget - total.states), u64::MAX, || clock() >= deadline);
                total.states += out.states;
                total.instructions += out.instructions;
                total.stop = out.stop;
                self.poll_routine();
                if !self.routine_running() || out.states == 0 {
                    break;
                }
            }
            // A routine that ended in this frame hands the controls back before the draw.
            self.track_held(window, cx);
            if self.routine_drives_engine() {
                self.sync_engine_sliders(window, cx);
            }
            if self.tab == BottomTab::Routines && self.routine_log_scroll.is_scrolled_to_end() != Some(false) {
                self.routine_log_scroll.scroll_to_bottom();
            }
            total
        } else {
            self.machine.run(budget, u64::MAX, || clock() >= deadline)
        };
        self.pacer.consume(self.speed, out.states);
        let end = clock();
        if let Some(cpu) = self.machine.cpu() {
            self.meter.record(end, cpu.states);
        }
        if self.has_rom() {
            self.reg_changes.track(now, &self.machine.regs());
        }
        match out.stop {
            Some(r) => self.stopped(r),
            // At most FOLLOW_EVERY apart, so the listing does not jump every frame.
            None if self.last_follow.is_none_or(|t| now.duration_since(t) >= FOLLOW_EVERY) => {
                self.last_follow = Some(now);
                self.pc_mark = self.machine.cpu().map(|c| c.pc);
                self.show_pc(false);
            }
            None => {}
        }
        self.toast_new_resets(window, cx);
        self.show_toasts(window, cx);
        // Follow the tail only while the list is at its end (None: nothing to scroll yet), so the
        // user can scroll back through the log while the emulator runs.
        if self.tab == BottomTab::HsoLog && self.hso_scroll.is_scrolled_to_end() != Some(false) {
            self.hso_scroll.scroll_to_bottom();
        }
        if self.tab == BottomTab::Trace && self.machine.trace_on && self.trace_scroll.is_scrolled_to_end() != Some(false) {
            self.trace_scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    /// Effective speed (emulated / wall time), while running.
    pub(crate) fn effective_speed(&self) -> Option<f64> {
        if self.running() { self.meter.ratio(self.machine.states_per_second() as f64) } else { None }
    }

    /// Toasts watchdog resets that did not stop the run, at most once per [`WD_TOAST_EVERY`].
    /// Resets in between are counted into the next toast (the status line shows the running total).
    pub(super) fn toast_new_resets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let resets = self.machine.cpu().map_or(0, |c| c.stats.watchdog_resets);
        if self.machine.break_on().watchdog {
            self.seen_wd_resets = resets; // the run chip already says so
        } else if resets > self.seen_wd_resets && self.last_wd_toast.is_none_or(|t| self.now().duration_since(t) >= WD_TOAST_EVERY) {
            let n = resets - self.seen_wd_resets;
            self.seen_wd_resets = resets;
            self.last_wd_toast = Some(self.now());
            struct WdToast;
            window.push_notification(
                Notification::warning(watchdog_toast(n, resets)).id::<WdToast>(),
                cx,
            );
        }
    }
}
