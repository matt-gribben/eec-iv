//! The scan tool: a tab of the Instruments window (scan-tool plan §3.3, owner 2026-11-28). A tool
//! on the strategy's links (DCL, the SCP bus, the self-test connector): Connect, live data, codes
//! with their descriptions, the frames on the wire and a request written by hand. Everything runs
//! through the session's scan layer (`eec_emu::session::scan`); this module holds the panel's
//! labels and turns the session's results into text. The gates are `gates::scan_gate`.

use eec_emu::obd::Reading;
use eec_emu::session::{LinkKind, LinkOffer, LiveValue, ScanError, ScanState, SelfTestKind};

/// The link selector's labels, in [`LinkKind`] order of `kind_of`.
pub const LINKS: [&str; 3] = ["DCL", "SCP", "Self-test connector"];
/// The segments.
pub const SEGMENTS: [&str; 5] = ["Live data", "Codes", "Self-test", "Frames", "Raw"];
/// The buttons and choices (their glossary keys).
#[cfg(test)]
pub const BUTTONS: [&str; 15] = ["Connect", "Disconnect", "Read", "Stream", "Stop", "Stored", "Pending", "Clear", "Freeze frame", "Send", "Functional", "Physical", "Run KOEO", "Run KOER", "Cancel"];
/// The note on the segments the self-test connector cannot serve.
pub const FLASH_ONLY: &str = "This connector carries flash codes only: run KOEO or KOER under Self-test.";
/// Frames the Frames segment lists.
pub const FRAMES: usize = 24;

pub fn link_label(k: LinkKind) -> &'static str {
    match k {
        LinkKind::Dcl => LINKS[0],
        LinkKind::Scp => LINKS[1],
        LinkKind::SelfTest => LINKS[2],
    }
}

/// What the panel reads of the session each frame.
#[derive(Clone, Debug)]
pub struct ScanSnap {
    pub links: Vec<LinkOffer>,
    pub link: Option<(LinkKind, bool)>,
    pub powered: bool,
    pub state: ScanState,
    pub live: Vec<LiveValue>,
    pub frames: Vec<String>,
    /// The machine's image count ([`crate::machine::Machine::loads`]).
    pub loads: u64,
}

impl ScanSnap {
    /// The offer of link `k`.
    pub fn offer(&self, k: LinkKind) -> Option<&LinkOffer> {
        self.links.iter().find(|o| o.kind == k)
    }
}

/// A number as a tool shows it: whole where it is whole, else up to three decimals.
pub fn number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A reading's value as text.
pub fn reading_text(r: &Reading) -> String {
    match r {
        Reading::Map(p) => format!("{} PIDs", p.len()),
        // "1" is the spelling of no unit (a ratio).
        Reading::Value { value: Some(v), unit, .. } if unit.is_empty() || &**unit == "1" => number(*v),
        Reading::Value { value: Some(v), unit, .. } => format!("{} {unit}", number(*v)),
        Reading::Value { value: None, .. } => crate::theme::NO_VALUE.into(),
        // A field of one named bit is a flag: on or off.
        Reading::Bits { set, named: 1, .. } => if set.is_empty() { "Off" } else { "On" }.into(),
        Reading::Bits { set, .. } if set.is_empty() => "None".into(),
        Reading::Bits { set, .. } => set.iter().map(|s| &**s).collect::<Vec<_>>().join(", "),
        Reading::State { state: Some(s), .. } => s.to_string(),
        Reading::State { raw, .. } => format!("{raw:02X}"),
        Reading::Code { code: Some(c), .. } => c.to_string(),
        Reading::Code { code: None, .. } => "None".into(),
    }
}

/// A live value's row: the PID, its name (or the raw bytes' note), and its value; a PID with
/// several readings joins them.
pub fn value_row(v: &LiveValue) -> (String, String, String) {
    let hex = v.raw.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
    let name = v.name.as_deref().unwrap_or("").to_string();
    let value = if v.readings.is_empty() {
        hex
    } else {
        v.readings
            .iter()
            .map(|r| {
                let t = reading_text(r);
                match r {
                    // A second reading names itself (an O2 sensor's trim).
                    Reading::Value { name: n, .. } | Reading::Bits { name: n, .. } | Reading::State { name: n, .. } if v.readings.len() > 1 && **n != *name => format!("{n}: {t}"),
                    _ => t,
                }
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    (format!("{:02X}", v.pid), name, value)
}

/// A Raw field that does not read as a request.
pub const INVALID_REQUEST: &str = "Invalid request";

/// A scan-tool refusal or failure in the window's words.
pub fn error_text(e: &ScanError) -> String {
    use crate::gates::{scan_refusal, NOT_CONNECTED, UNPOWERED};
    use eec_emu::dcl::DclError;
    use eec_emu::session::{EndReason, SelfTestBar};
    let test = |k: SelfTestKind| if k == SelfTestKind::Koeo { "KOEO" } else { "KOER" };
    match e {
        ScanError::NoImage => "No ROM loaded".into(),
        ScanError::NoLink(k) => format!("No {} link for this strategy", link_label(*k)),
        ScanError::OnOtherLink(k) => format!("Disconnect from {} first", link_label(*k)),
        ScanError::NotConnected => NOT_CONNECTED.into(),
        ScanError::Unpowered => UNPOWERED.into(),
        ScanError::NotOffered(_, r) => scan_refusal(*r).into(),
        ScanError::Busy => "Busy".into(),
        ScanError::Attach(_) => "Can't connect to the DCL link".into(),
        ScanError::Dcl(DclError::Paused) => "Can't connect: the ECU paused its link".into(),
        ScanError::Dcl(DclError::NoFrames) => "Can't connect: no frames from the ECU".into(),
        ScanError::Dcl(DclError::ModuleRestarted) => "Can't finish: the ECU restarted its link".into(),
        ScanError::Dcl(DclError::Timeout(_)) => "Can't finish: no answer in time".into(),
        ScanError::Dcl(_) => "Can't finish the request".into(),
        ScanError::Scp(_) | ScanError::NotDelivered => "Can't send the request".into(),
        ScanError::NotForLink(_) | ScanError::Bounds(_) => INVALID_REQUEST.into(),
        ScanError::Ended(EndReason::Restart) => "Can't finish: the ECU restarted".into(),
        ScanError::Ended(EndReason::Unpowered) => "Can't finish: the ECU lost power".into(),
        ScanError::Ended(EndReason::Detached) => "Can't finish: the link was unplugged".into(),
        ScanError::PidFile(_) => "Can't read the PID file".into(),
        ScanError::NoAnswer => "No answer".into(),
        ScanError::Refused(b) => format!("Refused: {}", b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")),
        ScanError::NotReady => "No results in time".into(),
        ScanError::NoSelfTestNow(SelfTestBar::BelowRunningSpeed) => "Engine too slow for KOER".into(),
        ScanError::NoSelfTestNow(SelfTestBar::UntilPowerOn(k)) => format!("Can't run {} again until the key cycles", test(*k)),
        ScanError::WrongTest { runs: SelfTestKind::Koeo, .. } => "Start the engine for KOER".into(),
        ScanError::WrongTest { .. } => "Stop the engine for KOEO".into(),
    }
}

/// The status of a tool on an unpowered module.
pub const UNPOWERED_TEXT: &str = "Unpowered";

/// The Raw field's text as a request: on DCL the command, the length nibble and the parameter in
/// hex ("03 1 000"); on SCP the target then the data in hex ("6A 01 0C"), to the target as a
/// function or, `physical`, as a node. A functional request to J1979's 0x6A listens on 0x6B,
/// where J1979 answers it (§5, the PWM header); any other function listens to nothing more.
pub fn raw_request(text: &str, dcl: bool, physical: bool) -> Option<eec_emu::session::RawRequest> {
    use eec_emu::scp::{Request, Target};
    use eec_emu::session::RawRequest;
    if dcl {
        let p: Vec<&str> = text.split_whitespace().collect();
        let [c, n, v] = p.as_slice() else { return None };
        let code = u8::from_str_radix(c, 16).ok()?;
        let nibble = u8::from_str_radix(n, 16).ok().filter(|n| *n <= 0xF)?;
        let param = u16::from_str_radix(v, 16).ok().filter(|v| *v <= 0x0FFF)?;
        return Some(RawRequest::Dcl { code, nibble, param });
    }
    let b = parse_hex(text)?;
    let (&target, data) = b.split_first()?;
    if data.is_empty() {
        return None;
    }
    let request = if physical {
        Request::new(Target::Physical(target), data)
    } else {
        let listen = if target == 0x6A { vec![0x6B] } else { Vec::new() };
        Request { listen, ..Request::new(Target::Functional(target), data) }
    };
    Some(RawRequest::Scp { request, wait_s: 0.5 })
}

/// Hex bytes as written in the Raw field ("6A 01 00", "6a0100").
pub fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let digits: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.is_empty() || digits.len() % 2 == 1 || digits.len() > 24 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..digits.len()).step_by(2).map(|i| u8::from_str_radix(&digits[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    /// Every scan error reads as the window's own words: a capital first, no full stop, no
    /// "module", and brief.
    #[test]
    fn every_scan_error_has_brief_window_words() {
        use eec_emu::dcl::DclError;
        use eec_emu::session::{AttachError, EndReason, ScanError as E, ScanOp, ScanRefusal, SelfTestBar, SelfTestKind as K};
        let all = [
            E::NoImage, E::NoLink(LinkKind::Dcl), E::OnOtherLink(LinkKind::Scp), E::NotConnected, E::Unpowered,
            E::NotOffered(ScanOp::Codes, ScanRefusal::ModeNotTraced(7)), E::Busy, E::Attach(AttachError::NoCart),
            E::Dcl(DclError::Paused), E::Dcl(DclError::NoFrames), E::Dcl(DclError::ModuleRestarted), E::Dcl(DclError::EmptyMap),
            E::NotForLink(LinkKind::Dcl), E::Bounds("x"), E::Ended(EndReason::Restart), E::Ended(EndReason::Unpowered), E::Ended(EndReason::Detached),
            E::NotDelivered, E::NoAnswer, E::Refused(vec![0x7F, 0x04, 0x22]), E::NotReady,
            E::NoSelfTestNow(SelfTestBar::BelowRunningSpeed), E::NoSelfTestNow(SelfTestBar::UntilPowerOn(K::Koer)),
            E::WrongTest { asked: K::Koer, runs: K::Koeo }, E::WrongTest { asked: K::Koeo, runs: K::Koer },
        ];
        for e in all {
            let t = error_text(&e);
            assert!(t.chars().next().is_some_and(char::is_uppercase) && !t.ends_with('.') && t.len() <= 48 && !t.to_lowercase().contains("module"), "{e:?}: {t}");
        }
        assert_eq!(error_text(&E::Refused(vec![0x7F, 0x04, 0x22])), "Refused: 7F 04 22");
        assert_eq!(error_text(&E::WrongTest { asked: K::Koer, runs: K::Koeo }), "Start the engine for KOER");
    }

    use super::*;

    #[test]
    fn numbers_and_hex() {
        assert_eq!((number(728.5), number(88.0), number(2.77), number(-9.375)), ("728.5".into(), "88".into(), "2.77".into(), "-9.375".into()));
        assert_eq!(parse_hex("6A 01 00"), Some(vec![0x6A, 0x01, 0x00]));
        assert_eq!(parse_hex("6a0100"), Some(vec![0x6A, 0x01, 0x00]));
        assert_eq!((parse_hex(""), parse_hex("6A 0"), parse_hex("ZZ"), parse_hex("é1")), (None, None, None, None));
    }
}
