//! Optional simulated timing feedback. Continue the two existing generators'
//! phases in crank angle, using the same sector kinematics as the shaft.
use super::{ChargeError, ChargePlant, ShaftStatus};
use crate::cpu::Cpu;
use crate::periph::Periph;

#[derive(Clone, Debug)]
struct Edge {
    pin: u8,
    high: bool,
    // Absolute angular position in sectors from the handoff.
    at: f64,
    high_width: f64,
    low_width: f64,
}

impl Edge {
    fn take(p: &mut Periph, pin: u8, period: f64, high_width: f64, low_width: f64) -> Self {
        let high = p.hsi_pins() & (1 << pin) == 0;
        let at = p.hsi_remaining(pin) as f64 / period;
        p.set_hsi_square_wave(pin, 0);
        Self { pin, high, at, high_width, low_width }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Link {
    crank: u8,
    sync: u8,
    edges: Option<[Edge; 2]>,
    due: u64,
}

impl Link {
    fn mask(&self) -> u8 { (1 << self.crank) | (1 << self.sync) }
}

impl ChargePlant {
    pub fn feedback_pins(&self) -> u8 {
        self.feedback.as_ref().map_or(0, Link::mask)
    }

    pub fn feedback_active(&self) -> bool {
        self.feedback.as_ref().is_some_and(|l| l.edges.is_some())
    }

    /// Reserve a square wave per sector and one low sector per 720 degrees.
    /// Wait for a rotating publication before taking over either waveform.
    pub(crate) fn arm(&mut self, cpu: &Cpu, crank: u8, sync: u8) -> Result<(), ChargeError> {
        use ChargeError::Mismatch;
        if self.shaft_scenario().is_none() || self.rotor.is_some() || self.feedback.is_some() {
            return Err(Mismatch("idle shaft required before the first rotating publication"));
        }
        if crank > 7 || sync > 7 || crank == sync { return Err(Mismatch("two distinct HSI pins")) }
        let l = Link { crank, sync, edges: None, due: u64::MAX };
        let p = &cpu.bus.periph;
        let n = u64::from(self.profile.cylinders);
        let t = p.hsi_square_wave(crank).saturating_mul(2);
        // One-state rounding of each half-period is allowed in the seed waves.
        if n < 3 || t == 0 || p.hsi_pulse_low(crank) != 0 || p.hsi_pulse_low(sync).abs_diff(t) > 1
            || p.hsi_square_wave(sync).abs_diff(t.saturating_mul(n - 1)) > n - 1
            || p.has_scheduled_hsi(l.mask()) {
            return Err(Mismatch("uncontested square and one-sector-low seed waves"));
        }
        self.feedback = Some(l);
        Ok(())
    }

    pub(crate) fn release(&mut self, cpu: &mut Cpu) {
        if let Some(l) = self.feedback.take() {
            cpu.bus.periph.clear_hsi_schedule(l.mask());
        }
    }

    #[inline]
    pub(crate) fn feedback_due(&self, now: u64) -> bool {
        self.feedback.as_ref().is_some_and(|l| now >= l.due)
    }

    /// Service at instructions crossing sector boundaries and at each
    /// publication, not at host queries. Never queue beyond the current
    /// sector: the next one may latch a different raw mass and acceleration.
    pub(crate) fn drive_feedback(&mut self, cpu: &mut Cpu) {
        if self.feedback.is_none() { return }
        self.advance_shaft(cpu.states);
        let Some(r) = self.shaft() else { return };
        let (Some(l), Some(rotor), Some(cell)) = (&mut self.feedback, &self.rotor, &self.engine) else { return };
        let Some(d) = &cell.drive else { return };
        let p = &mut cpu.bus.periph;
        let n = f64::from(self.profile.cylinders);
        let edges = l.edges.get_or_insert_with(|| {
            let period = 2.0 * p.hsi_square_wave(l.crank) as f64;
            [Edge::take(p, l.crank, period, 0.5, 0.5), Edge::take(p, l.sync, period, n - 1.0, 1.0)]
        });
        if r.status != ShaftStatus::Running {
            p.clear_hsi_schedule(l.mask());
            l.due = u64::MAX;
            return;
        }
        let Some(f) = self.last else { return };
        let expiry = f.states.saturating_add(cell.max_age);
        let at = |s: f64| super::shaft::state_at(r.origin_states, self.profile.clock, s);
        let start = r.completed as f64;
        for edge in edges {
            while edge.at <= start + 1.0 {
                let Some(s) = rotor.crossing(d, edge.at - start) else { break };
                let t = at(s);
                if t > expiry { break }
                p.schedule_hsi_edge(t, edge.pin, edge.high);
                edge.at += if edge.high { edge.high_width } else { edge.low_width };
                edge.high = !edge.high;
            }
        }
        // When stalling or reaching the projection limit there is no
        // next full sector. Poll until the exact terminal state is resolved.
        l.due = rotor.crossing(d, 1.0).map_or(cpu.states.saturating_add(1), at)
            .min(expiry.saturating_add(1));
    }
}
