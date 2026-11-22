//! Which controls the loaded strategy's ledger profile allows (`docs/plans/ledger-format.md`
//! §6.6). One pure function, so every gate and its tooltip is tested without a window.

use eec_emu::ledger::{Capability, Profile};

/// A control that needs part of the strategy's profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Vehicle: Bench.
    VehicleBench,
    /// Vehicle: Engine.
    VehicleEngine,
    /// The Vehicle tab's Start.
    Start,
    /// Run, for a routine that drives the engine.
    RoutineRunEngine,
    /// The Dashboard window's module readouts.
    Dashboard,
    /// Key cycle (toolbar and Cmd-K), and Run for a routine that key-cycles.
    KeyCycle,
    /// The trouble-codes section and the CHECK ENGINE lamp.
    Codes,
    /// Run, for a self-test routine with the engine stopped or absent (KOEO).
    RunKoeo,
    /// Run, for a self-test routine with the engine running (KOER).
    RunKoer,
    /// The STI switch.
    StiSwitch,
    /// The ignition key's Off and Acc, which power the module off (On and Start need no profile;
    /// the starter is [`Control::Start`]).
    KeySwitch,
}

impl Control {
    #[cfg(test)]
    pub const ALL: [Control; 11] = [
        Control::VehicleBench,
        Control::VehicleEngine,
        Control::Start,
        Control::RoutineRunEngine,
        Control::Dashboard,
        Control::KeyCycle,
        Control::Codes,
        Control::RunKoeo,
        Control::RunKoer,
        Control::StiSwitch,
        Control::KeySwitch,
    ];

    /// The capability the control needs.
    pub fn capability(self) -> Capability {
        match self {
            Control::VehicleBench => Capability::Bench,
            Control::VehicleEngine | Control::Start | Control::RoutineRunEngine => Capability::Engine,
            Control::Dashboard => Capability::Dashboard,
            Control::KeyCycle | Control::KeySwitch => Capability::KeyCycle,
            Control::Codes | Control::RunKoeo | Control::RunKoer | Control::StiSwitch => Capability::SelfTest,
        }
    }
}

/// The tooltip when the identity verdict is not ok; it takes precedence over the others.
pub const UNKNOWN_STRATEGY: &str = "Unknown strategy";

/// The tooltip of a control whose capability the profile lacks. The bench is grouped under the
/// engine profile.
pub fn tooltip(c: Capability) -> &'static str {
    match c {
        Capability::Engine | Capability::Bench => "No engine profile for this strategy",
        Capability::Dashboard => "No dashboard profile for this strategy",
        Capability::KeyCycle => "No key-cycle profile for this strategy",
        Capability::SelfTest => "No self-test profile for this strategy",
        Capability::Dcl => "No DCL profile for this strategy",
        Capability::Definition | Capability::Cal | Capability::Labels | Capability::Phase => "Unknown strategy",
    }
}

/// `Ok` when the control is allowed; otherwise the tooltip of the disabled control.
pub fn gate(c: Control, verdict_ok: bool, profile: Option<&Profile>) -> Result<(), &'static str> {
    if !verdict_ok {
        return Err(UNKNOWN_STRATEGY);
    }
    let cap = c.capability();
    if profile.is_some_and(|p| p.has(cap)) { Ok(()) } else { Err(tooltip(cap)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eec_emu::ledger::Registry;

    /// P6 (UI half): with no profile every control is refused with its capability's tooltip, and
    /// an identity verdict that is not ok gives "Unknown strategy" first, profile or not.
    #[test]
    fn no_ledger_disables_every_gated_control() {
        let want = |c: Control| match c {
            Control::VehicleBench | Control::VehicleEngine | Control::Start | Control::RoutineRunEngine => "No engine profile for this strategy",
            Control::Dashboard => "No dashboard profile for this strategy",
            Control::KeyCycle | Control::KeySwitch => "No key-cycle profile for this strategy",
            Control::Codes | Control::RunKoeo | Control::RunKoer | Control::StiSwitch => "No self-test profile for this strategy",
        };
        let gufb = &Registry::builtin().ledgers[0].profile;
        for c in Control::ALL {
            assert_eq!(gate(c, true, None), Err(want(c)), "{c:?}");
            assert_eq!(gate(c, false, None), Err(UNKNOWN_STRATEGY), "{c:?}");
            assert_eq!(gate(c, false, Some(gufb)), Err(UNKNOWN_STRATEGY), "{c:?}");
            assert_eq!(gate(c, true, Some(gufb)), Ok(()), "{c:?}");
        }
    }

    /// A profile with one capability removed refuses exactly the controls of that capability.
    #[test]
    fn each_control_follows_its_capability() {
        let gufb = &Registry::builtin().ledgers[0].profile;
        for cap in [Capability::KeyCycle, Capability::SelfTest, Capability::Dashboard, Capability::Bench, Capability::Engine] {
            let mut p = gufb.clone();
            p.capabilities.retain(|c| *c != cap);
            for c in Control::ALL {
                let want = if c.capability() == cap { Err(tooltip(cap)) } else { Ok(()) };
                assert_eq!(gate(c, true, Some(&p)), want, "{cap} {c:?}");
            }
        }
    }
}
