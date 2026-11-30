//! The gearbox's connector (automatics plan §6): which of a strategy's signals run through the
//! harness to its gearbox, and what each does while that connector is unplugged. The condition is
//! the plant's (`ignition::Faults::gearbox_unplugged`, set per session), usable on any vehicle: a
//! module whose automatic is disconnected, or a module that drives an automatic fitted to a car
//! with a manual box.
//!
//! Unplugged, every signal the connector carries is open:
//! - a solenoid's drive ([`Line::Output`]) carries no load: no current flows, so the valve body
//!   sees the solenoid off whatever the module drives, and the module's output monitor sees no
//!   load ([`GearboxConnector::load_present`], the one rule every monitor consults);
//! - an analogue input ([`Line::Analog`]) reads its open-wire level, the level the faults
//!   framework gives for an open signal wire ([`crate::faults::wire_level`]); where the ledger
//!   gives none, or gives it as UNKNOWN, the input is left as it is and the status says so;
//! - a speed sensor ([`Line::Pulses`], a `cap:` or `hsi:` pin) gives no pulses;
//! - any other pin ([`Line::Other`], a switch) is listed but not modelled.
//!
//! Which signals: the ledger's `[plant.transmission] connector` list where it gives one (the
//! strategy's traced harness), else every signal named by a gearbox role ([`ROLES`]) or by a
//! solenoid role of the car's transmission file. Nothing here names a strategy.

use crate::defs::{Label, TransmissionDef};
use crate::faults::{wire_level, FaultError, FaultKind, Target};
use crate::ledger::{AnalogIn, Pin, StrategyLedger};

/// The gearbox roles of the automatics plan §3 that run through a gearbox's own connector: the
/// solenoids, the range sensor, the fluid temperature, the speed sensors in the box, and a
/// pressure solenoid's monitor. The road speed sensor (`vss`), the brake and the driver's
/// switches are the car's, not the gearbox's.
pub const ROLES: [&str; 16] = ["ss1", "ss2", "ss3", "ss4", "ccs", "tcc", "epc", "range", "range1", "range2", "range3", "range4", "tft", "oss", "tss", "epc_monitor"];

/// What one of the connector's signals is, and what it does unplugged.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A solenoid's drive: unplugged, no load.
    Output(Pin),
    /// An analogue input: unplugged, its open-wire level and its label, or the reason the level is
    /// not known.
    Analog { input: AnalogIn, open: Result<(u16, Label), String> },
    /// A speed sensor: unplugged, no pulses.
    Pulses(Pin),
    /// Any other pin: listed, not modelled.
    Other(Pin),
}

impl Line {
    /// `output`, `analog`, `pulses` or `other`.
    pub fn kind(&self) -> &'static str {
        match self {
            Line::Output(_) => "output",
            Line::Analog { .. } => "analog",
            Line::Pulses(_) => "pulses",
            Line::Other(_) => "other",
        }
    }

    pub fn pin(&self) -> Pin {
        match self {
            Line::Output(p) | Line::Pulses(p) | Line::Other(p) => *p,
            Line::Analog { input: AnalogIn::Ad(n), .. } => Pin::Ad(*n as u8),
            Line::Analog { input: AnalogIn::Ext(n), .. } => Pin::Ext(*n as u8),
        }
    }

    /// What the line does unplugged, in words for a status.
    pub fn open_text(&self) -> String {
        match self {
            Line::Output(_) => "no load".into(),
            Line::Analog { open: Ok((counts, label)), .. } => format!("{counts} counts ({})", label.as_str()),
            Line::Analog { open: Err(why), .. } => format!("not modelled: {why}"),
            Line::Pulses(_) => "no pulses".into(),
            Line::Other(_) => "not modelled".into(),
        }
    }
}

/// One of the connector's signals.
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectorSignal {
    pub name: String,
    pub line: Line,
}

/// The signals that run through the gearbox's connector.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GearboxConnector {
    pub signals: Vec<ConnectorSignal>,
    /// The ledger lists them (`[plant.transmission] connector`); otherwise they are the roles'.
    pub listed: bool,
}

impl GearboxConnector {
    /// The connector of a strategy under ledger `l`, on a car with `transmission` (none on a
    /// manual car).
    pub fn of(l: &StrategyLedger, transmission: Option<&TransmissionDef>) -> GearboxConnector {
        // Gate: CONSUMERS[engine] "EngineSim::for_ledger" (built only for the engine plant).
        let listed = l.profile.engine.as_ref().and_then(|e| e.transmission.connector.clone());
        let names: Vec<String> = match &listed {
            Some(v) => v.clone(),
            None => {
                let mut v: Vec<String> = ROLES.iter().map(|r| r.to_string()).collect();
                for s in transmission.iter().flat_map(|t| &t.solenoids) {
                    if !v.contains(&s.role) {
                        v.push(s.role.clone());
                    }
                }
                v.retain(|n| l.signal(n).is_some());
                v
            }
        };
        let signals = names
            .iter()
            .filter_map(|n| {
                let s = l.signal(n)?;
                let line = match s.pin {
                    Pin::Lso(_) | Pin::Bidi(_) | Pin::Hso(_) | Pin::Dco(_) | Pin::PortOut { .. } | Pin::Dev { .. } | Pin::DevBit { .. } | Pin::Reg { .. } => Line::Output(s.pin),
                    Pin::Ad(_) | Pin::Ext(_) => {
                        let input = AnalogIn::of(s.pin).expect("an analogue pin");
                        let target = Target { name: s.name.clone(), aliases: s.aliases.clone(), pin: s.pin, input, wiring: s.wiring.clone() };
                        let open = match wire_level(Some(&target), &s.name, FaultKind::Open) {
                            Ok(level) => Ok((level.counts, level.label)),
                            Err(e @ (FaultError::NoWiring { .. } | FaultError::NoLevel { .. } | FaultError::UnknownLevel { .. })) => Err(open_unknown(&e)),
                            Err(e) => Err(e.to_string()),
                        };
                        Line::Analog { input, open }
                    }
                    Pin::Cap { .. } | Pin::Hsi(_) => Line::Pulses(s.pin),
                    other => Line::Other(other),
                };
                Some(ConnectorSignal { name: s.name.clone(), line })
            })
            .collect();
        GearboxConnector { signals, listed: listed.is_some() }
    }

    pub fn is_empty(&self) -> bool {
        self.signals.is_empty()
    }

    /// The solenoid drives the connector carries.
    pub fn outputs(&self) -> impl Iterator<Item = Pin> + Clone + '_ {
        self.signals.iter().filter_map(|s| match s.line {
            Line::Output(p) => Some(p),
            _ => None,
        })
    }

    /// Whether the load on output `pin` is there: false for an output the connector carries
    /// while it is `unplugged`, true otherwise. The one rule the plant (the valve body) and every
    /// output monitor (an 8061's OCC bench model, an 8065 expander's solenoid monitor) consult.
    pub fn load_present(&self, unplugged: bool, pin: Pin) -> bool {
        !(unplugged && self.outputs().any(|p| p == pin))
    }

    /// The analogue inputs that read an open-wire level while `unplugged`, with their counts.
    pub fn open_inputs(&self, unplugged: bool) -> impl Iterator<Item = (AnalogIn, u16)> + '_ {
        self.signals.iter().filter(move |_| unplugged).filter_map(|s| match &s.line {
            Line::Analog { input, open: Ok((counts, _)) } => Some((*input, *counts)),
            _ => None,
        })
    }

    /// Whether speed sensor `pin` gives no pulses (`unplugged` and on the connector).
    pub fn stops_pulses(&self, unplugged: bool, pin: Pin) -> bool {
        unplugged && self.signals.iter().any(|s| s.line == Line::Pulses(pin))
    }
}

/// Why an open level is not known, for the status.
fn open_unknown(e: &FaultError) -> String {
    match e {
        FaultError::NoWiring { .. } => "the ledger gives no wiring for it".into(),
        FaultError::NoLevel { .. } => "the ledger gives no open level".into(),
        _ => "its open level is UNKNOWN".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one rule: an output on the connector has no load only while unplugged; others always.
    #[test]
    fn load_present_follows_the_connector() {
        let c = GearboxConnector {
            signals: vec![
                ConnectorSignal { name: "tcc".into(), line: Line::Output(Pin::Hso(1)) },
                ConnectorSignal { name: "range".into(), line: Line::Analog { input: AnalogIn::Ad(5), open: Ok((1023, Label::Inference)) } },
                ConnectorSignal { name: "tft".into(), line: Line::Analog { input: AnalogIn::Ad(6), open: Err("UNKNOWN".into()) } },
                ConnectorSignal { name: "oss".into(), line: Line::Pulses(Pin::Hsi(2)) },
            ],
            listed: true,
        };
        assert!(c.load_present(false, Pin::Hso(1)));
        assert!(!c.load_present(true, Pin::Hso(1)));
        assert!(c.load_present(true, Pin::Lso(4)), "not on the connector");
        assert_eq!(c.open_inputs(true).collect::<Vec<_>>(), [(AnalogIn::Ad(5), 1023)], "a level not known is left alone");
        assert_eq!(c.open_inputs(false).count(), 0);
        assert!(c.stops_pulses(true, Pin::Hsi(2)) && !c.stops_pulses(false, Pin::Hsi(2)) && !c.stops_pulses(true, Pin::Hsi(5)));
        assert_eq!(c.signals[2].line.open_text(), "not modelled: UNKNOWN");
    }
}
