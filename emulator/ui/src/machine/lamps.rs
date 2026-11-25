//! When the window's lamps count from, so a pulse shorter than a frame still lights.

/// Where a window's lamps count from ([`Machine::lso_lit`]), moved on by its draws: a draw lights
/// what was high since the last draw at which the machine had moved on, so a pulse inside any of
/// the frames between two draws shows on the next one, however many frames ran, and a redraw
/// with no machine time between (a hover, a resize) shows the same lamps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LampAnchor {
    pub(super) since: u64,
    pub(super) last: u64,
}

impl LampAnchor {
    /// Counting from machine state `now`: the lamps show the latch until the machine moves on.
    pub fn at(now: u64) -> LampAnchor {
        LampAnchor { since: now, last: now }
    }

    /// A draw at machine state `now`: the state the lamps it draws count from. After a load,
    /// reset or key cycle (the clock starts again, and so do the lamps' records) it counts from
    /// the restart. With the machine stopped (`running` false: paused, at a stop) this draw still
    /// shows what was high since the last one, and the draws after it the latch.
    pub fn draw(&mut self, now: u64, running: bool) -> u64 {
        if now < self.last {
            self.since = 0;
            self.last = now;
        } else if now != self.last {
            self.since = self.last;
            self.last = now;
        }
        let since = self.since;
        if !running {
            self.since = now;
        }
        since
    }
}
