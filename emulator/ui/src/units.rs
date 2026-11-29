//! Display units (View > Units): Imperial (US), Metric, or UK (metric with miles and mph).
//! Values inside the emulator and the ledger keep their own units; only what the UI shows is
//! converted. Each conversion is affine (`v · scale + offset`), so it commutes with linear
//! interpolation and a converted curve can be evaluated at a converted input.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitSystem {
    /// °F, mph, inHg, lb·ft, lb/h.
    #[default]
    Imperial,
    /// °C, km/h, kPa, N·m, kg/h, g/s.
    Metric,
    /// °C, mph, kPa, N·m, kg/h, g/s.
    Uk,
}

impl UnitSystem {
    pub const ALL: [UnitSystem; 3] = [UnitSystem::Imperial, UnitSystem::Metric, UnitSystem::Uk];

    /// The settings file's word for it.
    pub fn key(self) -> &'static str {
        match self {
            UnitSystem::Imperial => "imperial",
            UnitSystem::Metric => "metric",
            UnitSystem::Uk => "uk",
        }
    }

    pub fn from_key(k: &str) -> Option<UnitSystem> {
        UnitSystem::ALL.into_iter().find(|u| u.key() == k)
    }

    fn metric_temps(self) -> bool {
        self != UnitSystem::Imperial
    }
}

static ACTIVE: AtomicU8 = AtomicU8::new(0);

/// The units the UI shows now.
pub fn system() -> UnitSystem {
    UnitSystem::ALL[ACTIVE.load(Ordering::Relaxed) as usize % 3]
}

pub fn set(u: UnitSystem) {
    ACTIVE.store(UnitSystem::ALL.iter().position(|&x| x == u).unwrap_or(0) as u8, Ordering::Relaxed);
}

/// A conversion to the unit shown: `v · scale + offset`, written with `unit`.
#[derive(Clone, Debug, PartialEq)]
pub struct Conv {
    pub unit: String,
    scale: f64,
    offset: f64,
}

impl Conv {
    fn new(unit: &str, scale: f64, offset: f64) -> Conv {
        Conv { unit: unit.to_string(), scale, offset }
    }

    /// No conversion; the unit as given.
    pub fn same(unit: &str) -> Conv {
        Conv::new(unit, 1.0, 0.0)
    }

    pub fn apply(&self, v: f64) -> f64 {
        v * self.scale + self.offset
    }

    /// `v` converted for an axis label or reading: rounded to 0.1 when converted, so a
    /// calibration's whole °F breakpoints do not show as 15.5555… °C.
    pub fn axis(&self, v: f64) -> f64 {
        if self.scale == 1.0 && self.offset == 0.0 { v } else { (self.apply(v) * 10.0).round() / 10.0 }
    }

    /// `v` converted, with `decimals` places and the unit ("71 °F", "21.7 °C").
    pub fn show(&self, v: f64, decimals: usize) -> String {
        format!("{} {}", crate::theme::fixed(self.apply(v), decimals), self.unit)
    }
}

/// From °F.
pub fn temp_f() -> Conv {
    temp_f_in(system())
}

fn temp_f_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::new("°C", 5.0 / 9.0, -32.0 * 5.0 / 9.0) } else { Conv::same("°F") }
}

/// From °C.
pub fn temp_c() -> Conv {
    temp_c_in(system())
}

fn temp_c_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::same("°C") } else { Conv::new("°F", 9.0 / 5.0, 32.0) }
}

/// From mph.
pub fn speed_mph() -> Conv {
    speed_mph_in(system())
}

fn speed_mph_in(u: UnitSystem) -> Conv {
    if u == UnitSystem::Metric { Conv::new("km/h", 1.609344, 0.0) } else { Conv::same("mph") }
}

pub const KPA_PER_INHG: f64 = 3.386389;

/// From inHg.
pub fn pressure_inhg() -> Conv {
    pressure_inhg_in(system())
}

fn pressure_inhg_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::new("kPa", KPA_PER_INHG, 0.0) } else { Conv::same("inHg") }
}

/// From kPa.
pub fn pressure_kpa() -> Conv {
    pressure_kpa_in(system())
}

fn pressure_kpa_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::same("kPa") } else { Conv::new("inHg", 1.0 / KPA_PER_INHG, 0.0) }
}

/// From kPa, for a line pressure (a refrigerant's or a fluid's), quoted in psi outside Metric
/// where inHg suits only manifold pressure.
pub fn line_pressure_kpa() -> Conv {
    line_pressure_kpa_in(system())
}

fn line_pressure_kpa_in(u: UnitSystem) -> Conv {
    if u == UnitSystem::Metric { Conv::same("kPa") } else { Conv::new("psi", 0.145_037_74, 0.0) }
}

/// From N·m.
pub fn torque_nm() -> Conv {
    torque_nm_in(system())
}

fn torque_nm_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::same("N·m") } else { Conv::new("lb·ft", 0.737_562_15, 0.0) }
}

/// From kg/h.
pub fn mass_kgh() -> Conv {
    mass_kgh_in(system())
}

fn mass_kgh_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::same("kg/h") } else { Conv::new("lb/h", 2.204_622_6, 0.0) }
}

/// From g/s.
pub fn mass_gps() -> Conv {
    mass_gps_in(system())
}

fn mass_gps_in(u: UnitSystem) -> Conv {
    if u.metric_temps() { Conv::same("g/s") } else { Conv::new("lb/h", 3600.0 / 453.592_37, 0.0) }
}

/// The conversion for a definition's unit string; units it does not know are shown as they are.
pub fn for_unit(unit: &str) -> Conv {
    for_unit_in(unit, system())
}

fn for_unit_in(unit: &str, u: UnitSystem) -> Conv {
    match unit.trim() {
        "°F" | "° F" | "degF" => temp_f_in(u),
        "°C" | "° C" | "degC" => temp_c_in(u),
        "mph" | "MPH" => speed_mph_in(u),
        "inHg" => pressure_inhg_in(u),
        "kPa" => pressure_kpa_in(u),
        "kg/h" => mass_kgh_in(u),
        "g/s" => mass_gps_in(u),
        "N·m" | "Nm" => torque_nm_in(u),
        other => Conv::same(other),
    }
}

#[cfg(test)]
mod tests {
    use super::{UnitSystem, for_unit_in, line_pressure_kpa_in, mass_gps_in, pressure_inhg_in, speed_mph_in, temp_c_in, temp_f_in, torque_nm_in};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * b.abs().max(1.0)
    }

    /// Each system's units, and the conversions at known points.
    #[test]
    fn systems_pick_their_units_and_convert() {
        use UnitSystem::*;
        assert_eq!(temp_f_in(Imperial).unit, "°F");
        assert!(close(temp_f_in(Metric).apply(212.0), 100.0) && close(temp_f_in(Uk).apply(-40.0), -40.0));
        assert!(close(temp_c_in(Imperial).apply(90.0), 194.0));
        assert_eq!((speed_mph_in(Imperial).unit.as_str(), speed_mph_in(Uk).unit.as_str()), ("mph", "mph"));
        assert!(close(speed_mph_in(Metric).apply(60.0), 96.56064));
        assert!(close(pressure_inhg_in(Metric).apply(29.92), 101.32075));
        assert!(close(torque_nm_in(Imperial).apply(100.0), 73.756215));
        assert!(close(mass_gps_in(Imperial).apply(1.0), 7.936641));
        assert_eq!(mass_gps_in(Uk).unit, "g/s");
        assert!(close(line_pressure_kpa_in(Imperial).apply(1000.0), 145.03774) && line_pressure_kpa_in(Uk).unit == "psi");
        assert_eq!(line_pressure_kpa_in(Metric).unit, "kPa");
    }

    /// Definition units map to their quantity; unknown units pass through unchanged.
    #[test]
    fn definition_units_map_to_their_quantity() {
        assert_eq!(for_unit_in("°F", UnitSystem::Uk).unit, "°C");
        assert_eq!(for_unit_in("mph", UnitSystem::Uk).unit, "mph");
        assert_eq!(for_unit_in("mph", UnitSystem::Metric).unit, "km/h");
        let rpm = for_unit_in("rpm", UnitSystem::Metric);
        assert_eq!((rpm.unit.as_str(), rpm.apply(1234.5)), ("rpm", 1234.5));
    }

    /// `show` never prints a negative zero.
    #[test]
    fn show_has_no_negative_zero() {
        assert_eq!(temp_f_in(UnitSystem::Metric).show(32.01, 0), "0 °C");
        assert_eq!(temp_f_in(UnitSystem::Imperial).show(71.4, 0), "71 °F");
    }
}
