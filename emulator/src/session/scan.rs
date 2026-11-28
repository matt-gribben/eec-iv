//! The scan tool's layer (`docs/plans/scan-tool.md` §3.1): what a tester plugged into the
//! module can do, as a job the session runs with the machine. A front end never chooses wire
//! bytes for a named operation; it asks for the operation, and the session picks the exchange
//! from the link and the ledger.
//!
//! - **Links** ([`Session::scan_links`]): the DCL link (`[dcl]`, capability `dcl`), the SCP bus
//!   (`[machine.scp]`: the machine has the bus controller) and the self-test connector (STI /
//!   STO, capability `self_test`). Nothing here names a strategy.
//! - **A job, not a call** ([`Session::scan_start`], [`Session::scan_state`]): one at a time.
//!   The DCL exchange runs as a [`crate::dcl::DclTask`] polled after every slot of the session's
//!   own run, so it advances in slices of any size while the module runs, and gives what the
//!   blocking `dcl_*` commands give (they run the same task to its end). An SCP request is sent
//!   from the tester node, and its answer is what the strategy sent the tester within the wait.
//! - **Connected** is read from the machine, not remembered: a DCL tool is connected while the
//!   CART is in CART mode (after a handshake, until the module restarts its link, as after a
//!   self-test), an SCP tool while it is on the bus.

use super::*;
use crate::dcl::{CommandReply, DclDone, DclError, DclRequest};
use crate::obd::{PidDefs, PidFileError, Reading};
use crate::scan_scp::{ScpDone, ScpFail, ScpPlan, ScpReader};
use crate::scp::{RequestError, Sent};
use std::collections::BTreeMap;
use std::fmt;

/// A link a ledger can declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// The DCL link on the CART (`[dcl]`).
    Dcl,
    /// The SCP bus (`[machine.scp]`), where OBD-II requests ride.
    Scp,
    /// The self-test connector: STI grounded to ask for a test, codes flashed on STO.
    SelfTest,
}

impl LinkKind {
    pub fn name(self) -> &'static str {
        match self {
            LinkKind::Dcl => "dcl",
            LinkKind::Scp => "scp",
            LinkKind::SelfTest => "self_test",
        }
    }
}

/// An operation of the scan tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScanOp {
    Connect,
    Disconnect,
    /// The module's live values, once or round and round.
    Live,
    /// The trouble codes it holds.
    Codes,
    /// Clears them.
    Clear,
    /// The values it kept when it stored a code.
    FreezeFrame,
    /// Its self-test, engine off or running, and the codes it finds.
    SelfTest,
    /// A request the user writes: a DCL command, or an SCP frame.
    Raw,
}

/// Why a link does not offer an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanRefusal {
    /// The self-test connector carries flash codes, no frames.
    FlashCodesOnly,
    /// The DCL profile lists no PIDs.
    NoPids,
    /// The ledger gives no requests the strategy answers on the bus (`[scan]`).
    NoScanProfile,
    /// The strategy's answer to this mode has no run behind it in the ledger (`[scan] modes`).
    ModeNotTraced(u8),
    /// The link carries no pending codes.
    NoPending,
    /// The link carries no freeze frame.
    NoFreezeFrame,
    /// The DCL profile names no clear command (`[dcl] clear`).
    NoClear,
    /// The ledger gives no self-test on this link (`[self_test.link]`, `[dcl] koeo`).
    NoSelfTest,
}

impl fmt::Display for ScanRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanRefusal::FlashCodesOnly => f.write_str("the self-test connector carries flash codes, not frames"),
            ScanRefusal::NoPids => f.write_str("the DCL profile lists no PIDs"),
            ScanRefusal::NoScanProfile => f.write_str("no scan profile for this strategy"),
            ScanRefusal::ModeNotTraced(m) => write!(f, "the strategy's answer to mode {m:02X} is not traced"),
            ScanRefusal::NoPending => f.write_str("this link has no pending codes"),
            ScanRefusal::NoFreezeFrame => f.write_str("this link has no freeze frame"),
            ScanRefusal::NoClear => f.write_str("the DCL profile names no clear command"),
            ScanRefusal::NoSelfTest => f.write_str("no self-test on this link"),
        }
    }
}

/// A link and what it offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkOffer {
    pub kind: LinkKind,
    pub ops: Vec<(ScanOp, Result<(), ScanRefusal>)>,
    /// Whether the link carries pending codes (a class of [`ScanOp::Codes`]).
    pub pending: Result<(), ScanRefusal>,
}

impl LinkOffer {
    pub fn offers(&self, op: ScanOp) -> Result<(), ScanRefusal> {
        self.ops.iter().find(|(o, _)| *o == op).map_or(Ok(()), |(_, r)| *r)
    }

    /// Whether the link reads codes of `class` (on-demand codes come from the self-test).
    pub fn offers_codes(&self, class: CodeClass) -> Result<(), ScanRefusal> {
        self.offers(ScanOp::Codes)?;
        match class {
            CodeClass::Pending => self.pending,
            _ => Ok(()),
        }
    }
}

/// A request the user writes.
#[derive(Clone, Debug, PartialEq)]
pub enum RawRequest {
    /// A DCL command (`code`, length nibble, 12-bit parameter), sent in two blocks.
    Dcl { code: u8, nibble: u8, param: u16 },
    /// An SCP frame from the tester, and how long to listen for the answer.
    Scp { request: crate::scp::Request, wait_s: f64 },
}

/// What the front end asks.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanRequest {
    Connect(LinkKind),
    Disconnect,
    /// The values of `pids` (all the module offers when empty); `repeat` reads them round and
    /// round until stopped ([`Session::scan_live`] has the latest).
    Live { pids: Vec<u8>, repeat: bool },
    /// The codes of a class.
    Codes(CodeClass),
    /// Clears the stored codes.
    Clear,
    /// The freeze frame's values.
    FreezeFrame,
    /// The self-test: engine off, or running.
    SelfTest(SelfTestKind),
    Raw(RawRequest),
    /// Ends the job under way, with no result.
    Stop,
}

impl ScanRequest {
    fn op(&self) -> Option<ScanOp> {
        match self {
            ScanRequest::Connect(_) => Some(ScanOp::Connect),
            ScanRequest::Disconnect => Some(ScanOp::Disconnect),
            ScanRequest::Live { .. } => Some(ScanOp::Live),
            ScanRequest::Codes(_) => Some(ScanOp::Codes),
            ScanRequest::Clear => Some(ScanOp::Clear),
            ScanRequest::FreezeFrame => Some(ScanOp::FreezeFrame),
            ScanRequest::SelfTest(_) => Some(ScanOp::SelfTest),
            ScanRequest::Raw(_) => Some(ScanOp::Raw),
            ScanRequest::Stop => None,
        }
    }
}

/// The link as the tool sees it once connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkStatus {
    pub kind: LinkKind,
    /// DCL: the CART frames' rate.
    pub baud: Option<u32>,
    /// DCL: the module's answer to Echo Module ID (when the tool handshook).
    pub echo: Option<u8>,
}

/// A frame the strategy sent the tester, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct ScpAnswer {
    /// Seconds after the request was on the bus.
    pub after_s: f64,
    pub frame: Sent,
}

/// The answer to a [`RawRequest`].
#[derive(Clone, Debug, PartialEq)]
pub enum RawReply {
    /// The two blocks that carried the command.
    Dcl(CommandReply),
    /// Whether the request got onto the bus, and the strategy's frames to the tester within the
    /// wait.
    Scp { delivered: bool, answers: Vec<ScpAnswer> },
}

/// A PID's value as the tool shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveValue {
    pub pid: u8,
    /// The PID's name; `None` where no definition names it (shown raw).
    pub name: Option<Arc<str>>,
    /// The bytes or word the module sent.
    pub raw: Vec<u8>,
    /// What the definition reads from them (none without one).
    pub readings: Vec<Reading>,
    /// Session seconds it arrived.
    pub at_s: f64,
}

/// The self-test a tool asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelfTestKind {
    /// Key on, engine off.
    Koeo,
    /// Key on, engine running.
    Koer,
}

/// Which codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeClass {
    /// Stored: confirmed, and the lamp's (OBD-II mode 03; DCL command 26).
    Stored,
    /// Pending: failed in this or the last driving cycle, not yet stored (OBD-II mode 07).
    Pending,
    /// Found by a self-test.
    OnDemand,
}

/// A code as the tool lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ScanCode {
    /// As the strategy's codes are written: `112`, `P0340`.
    pub code: String,
    pub class: CodeClass,
    /// The word or number on the wire.
    pub raw: u16,
    /// Its human description from the strategy's `[codes]`; `None` where no source gives one.
    pub text: Option<crate::codes::CodeText>,
}

/// What a finished job gave.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanResult {
    Connected(LinkStatus),
    Disconnected,
    /// The values read, and the PIDs asked that went unanswered.
    Live { values: Vec<LiveValue>, unanswered: Vec<u8> },
    Codes(Vec<ScanCode>),
    /// The module acknowledged the clear.
    Cleared,
    /// The freeze frame's values (mode 02, frame 00), and the PIDs that went unanswered.
    FreezeFrame { values: Vec<LiveValue>, unanswered: Vec<u8> },
    /// A self-test's codes (none: a pass).
    SelfTest { codes: Vec<ScanCode> },
    Raw(RawReply),
}

/// Why the job under way ended without its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The module was reset, its key cycled or it powered on again.
    Restart,
    /// The module lost its power (the key off, or the battery).
    Unpowered,
    /// The DCL link was detached.
    Detached,
}

/// A refusal or a failure, printed the same by every front end.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanError {
    NoImage,
    /// The strategy has no such link.
    NoLink(LinkKind),
    /// The tool is plugged into another link.
    OnOtherLink(LinkKind),
    NotConnected,
    Unpowered,
    NotOffered(ScanOp, ScanRefusal),
    /// One job at a time.
    Busy,
    /// The DCL link would not attach.
    Attach(AttachError),
    Dcl(DclError),
    Scp(RequestError),
    /// The request is written for another link than the one the tool is on.
    NotForLink(LinkKind),
    /// A value outside its range.
    Bounds(&'static str),
    Ended(EndReason),
    /// The PID file the ledger names does not load.
    PidFile(PidFileError),
    /// The request did not get onto the bus.
    NotDelivered,
    /// The module did not answer (the supported-PID map, the clear).
    NoAnswer,
    /// The module refused the request: its own answer, ending in its status byte.
    Refused(Vec<u8>),
    /// The self-test's results did not come in time.
    NotReady,
    /// The module's flags say a self-test request starts no test now (DCL, `test_flags` and
    /// `engine_flags`).
    NoSelfTestNow(SelfTestBar),
    /// The module's flags say a request starts the other test now (DCL: one command for both).
    WrongTest { asked: SelfTestKind, runs: SelfTestKind },
}

/// Why the module starts no self-test now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfTestBar {
    /// The engine turns, but below the speed the strategy runs its engine-running test at.
    BelowRunningSpeed,
    /// The test ran (or was stopped) since the last power-on; the module blocks it until the next.
    UntilPowerOn(SelfTestKind),
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::NoImage => f.write_str(NO_IMAGE),
            ScanError::NoLink(k) => write!(f, "this strategy has no {} link", link_text(*k)),
            ScanError::OnOtherLink(k) => write!(f, "the tool is on the {} link; disconnect it first", link_text(*k)),
            ScanError::NotConnected => f.write_str("the tool is not connected"),
            ScanError::Unpowered => f.write_str("the ECU is unpowered"),
            ScanError::NotOffered(_, r) => write!(f, "{r}"),
            ScanError::Busy => f.write_str("the tool is busy with another request"),
            ScanError::Attach(e) => write!(f, "{e}"),
            ScanError::Dcl(e) => write!(f, "{e}"),
            ScanError::Scp(e) => write!(f, "{e}"),
            ScanError::NotForLink(k) => write!(f, "the request is not one the {} link carries", link_text(*k)),
            ScanError::Bounds(what) => f.write_str(what),
            ScanError::Ended(EndReason::Restart) => f.write_str("the ECU restarted during the request"),
            ScanError::Ended(EndReason::Unpowered) => f.write_str("the ECU lost its power during the request"),
            ScanError::Ended(EndReason::Detached) => f.write_str("the DCL link was detached during the request"),
            ScanError::PidFile(e) => write!(f, "{e}"),
            ScanError::NotDelivered => f.write_str("the request did not get onto the bus"),
            ScanError::NoAnswer => f.write_str("the module did not answer"),
            ScanError::Refused(b) => write!(f, "the ECU refused it: {}", b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")),
            ScanError::NotReady => f.write_str("the self-test's results did not come in time"),
            ScanError::NoSelfTestNow(SelfTestBar::BelowRunningSpeed) => f.write_str("the engine is turning below the speed the ECU runs its engine-running test at"),
            ScanError::NoSelfTestNow(SelfTestBar::UntilPowerOn(k)) => write!(f, "the ECU blocks its {} test until it powers on again", test_text(*k)),
            ScanError::WrongTest { asked, runs } => write!(f, "the ECU would run its {} test now, not its {} test", test_text(*runs), test_text(*asked)),
        }
    }
}

impl std::error::Error for ScanError {}

fn test_text(k: SelfTestKind) -> &'static str {
    match k {
        SelfTestKind::Koeo => "engine-off",
        SelfTestKind::Koer => "engine-running",
    }
}

fn link_text(k: LinkKind) -> &'static str {
    match k {
        LinkKind::Dcl => "DCL",
        LinkKind::Scp => "SCP",
        LinkKind::SelfTest => "self-test",
    }
}

/// Why the DCL link does not attach (`dcl_attach`, a DCL connect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachError {
    /// The strategy has no DCL profile.
    NoDcl,
    /// The board carries no CART (the machine was built without it).
    NoCart,
    Unpowered,
    Attached,
    /// The profile's CART page is not this machine's.
    Page { profile: u16, machine: u16 },
    /// The window map has no companion window at the CART's page.
    NoCompanion(u16),
}

impl fmt::Display for AttachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttachError::NoDcl => f.write_str("this strategy has no DCL link"),
            AttachError::NoCart => f.write_str("the board carries no CART"),
            AttachError::Unpowered => f.write_str("the ECU is unpowered"),
            AttachError::Attached => f.write_str("the DCL link is already attached"),
            AttachError::Page { profile, machine } => write!(f, "the profile's CART page 0x{profile:04X} is not this machine's (0x{machine:04X})"),
            AttachError::NoCompanion(p) => write!(f, "this machine's window map has no companion window at 0x{p:04X}"),
        }
    }
}

/// Where the job is.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanState {
    Idle,
    Busy { op: ScanOp, since_s: f64 },
    Done(ScanResult),
    Failed(ScanError),
}

/// The session's tool: the link it is plugged into and its job.
#[derive(Clone, Debug, Default)]
pub(super) struct Scan {
    link: Option<LinkKind>,
    job: Option<Job>,
    /// The PID file, read once a live list needs it.
    pids: Option<Arc<PidDefs>>,
}

impl Scan {
    pub(super) fn drop_job(&mut self) {
        self.job = None;
    }
}

#[derive(Clone, Debug)]
enum Job {
    /// A DCL exchange on the link's task ([`crate::runtime::DclLink::task`]).
    Dcl { op: ScanOp, since: u64, restarts: u64 },
    /// An SCP request: sent at `since` (the controller's count `c_since`), answered up to
    /// `wait` states later.
    Scp { since: u64, c_since: u64, wait: u64, restarts: u64 },
    /// A live list on the SCP reader ([`crate::runtime::Runtime::scp_reader`]).
    Live { since: u64, restarts: u64 },
    /// Codes, a clear or the freeze frame on the SCP reader.
    Reader { op: ScanOp, class: CodeClass, since: u64, restarts: u64 },
    /// Codes or a clear on the DCL link's task.
    DclOp { op: ScanOp, since: u64, restarts: u64 },
    /// A live list on the DCL link's task, repeating or not.
    DclLive { since: u64, restarts: u64 },
    /// A job that ended as it started.
    Ready(Result<ScanResult, ScanError>),
}

/// Most an SCP request listens for its answer (`scp_request`'s bound).
pub const SCAN_MAX_WAIT_S: f64 = SCP_MAX_WAIT_S;

impl Session {
    /// The links this strategy has, each with what it offers.
    // Gate: CONSUMERS[dcl] "session scan_links".
    // Gate: CONSUMERS[self_test] "session scan_links".
    // Gate: CONSUMERS[scan] "session scan_links".
    pub fn scan_links(&self) -> Vec<LinkOffer> {
        let Some(l) = self.loaded.as_ref() else { return Vec::new() };
        let ops = |live, codes, clear, freeze, test, raw| {
            vec![(ScanOp::Connect, Ok(())), (ScanOp::Disconnect, Ok(())), (ScanOp::Live, live), (ScanOp::Codes, codes), (ScanOp::Clear, clear), (ScanOp::FreezeFrame, freeze), (ScanOp::SelfTest, test), (ScanOp::Raw, raw)]
        };
        let mut v = Vec::new();
        if l.image.has(Capability::Dcl) {
            let d = l.image.profile().and_then(|p| p.dcl.as_ref());
            let pids = if d.is_some_and(|d| !d.pids.is_empty()) { Ok(()) } else { Err(ScanRefusal::NoPids) };
            let clear = if d.is_some_and(|d| d.clear.is_some()) { Ok(()) } else { Err(ScanRefusal::NoClear) };
            let test = if d.is_some_and(|d| !d.koeo.is_empty() || !d.koer.is_empty()) { Ok(()) } else { Err(ScanRefusal::NoSelfTest) };
            v.push(LinkOffer { kind: LinkKind::Dcl, ops: ops(pids, Ok(()), clear, Err(ScanRefusal::NoFreezeFrame), test, Ok(())), pending: Err(ScanRefusal::NoPending) });
        }
        if self.scp().is_some() {
            let scan = l.image.profile().filter(|_| l.image.has(Capability::Scan)).and_then(|p| p.scan.as_ref());
            let mode = |m: u8| match scan {
                None => Err(ScanRefusal::NoScanProfile),
                Some(s) if s.modes.contains(&m) => Ok(()),
                Some(_) => Err(ScanRefusal::ModeNotTraced(m)),
            };
            let codes = mode(3).or_else(|_| mode(7));
            let test = match (scan, l.image.profile().and_then(|p| p.self_test_link.as_ref())) {
                (None, _) => Err(ScanRefusal::NoScanProfile),
                (Some(_), Some(_)) => Ok(()),
                (Some(_), None) => Err(ScanRefusal::NoSelfTest),
            };
            v.push(LinkOffer { kind: LinkKind::Scp, ops: ops(mode(1), codes, mode(4), mode(2), test, Ok(())), pending: mode(7) });
        }
        if l.image.has(Capability::SelfTest) {
            let no = Err(ScanRefusal::FlashCodesOnly);
            // The connector's test is STI grounded and STO read: the session's KOEO and KOER
            // routines, which the panel runs as the Codes pane does.
            v.push(LinkOffer { kind: LinkKind::SelfTest, ops: ops(no, no, no, no, Ok(()), no), pending: no });
        }
        v
    }

    /// The link the tool is plugged into, and whether it is connected (read from the machine).
    pub fn scan_link(&self) -> Option<(LinkKind, bool)> {
        let k = self.scan.link?;
        let st = self.state()?;
        let connected = match k {
            LinkKind::Dcl => st.link.is_some() && st.cpu.bus.cart().is_some_and(|c| !c.uart_mode() && !dcl::is_paused(c)),
            LinkKind::Scp => self.scp().is_some(),
            LinkKind::SelfTest => true,
        };
        Some((k, connected))
    }

    fn scan_powered(&self) -> Result<(), ScanError> {
        if self.st().power.module_on() {
            Ok(())
        } else {
            Err(ScanError::Unpowered)
        }
    }

    /// Plugs the DCL host into the CART the board carries ([`Image::dcl_fit`]): the module runs
    /// on undisturbed, and the host hears the wire from now.
    // Gate: CONSUMERS[dcl] "session dcl_attach".
    pub(super) fn link_attach(&mut self) -> Result<(), AttachError> {
        let page = self.img().dcl_fit(&self.st().cpu)?;
        let row_limit = self.img().profile().and_then(|p| p.dcl.as_ref()).map_or(6, |p| p.row_limit);
        if !self.st().power.module_on() {
            return Err(AttachError::Unpowered);
        }
        if self.st().link.is_some() {
            return Err(AttachError::Attached);
        }
        let st = self.st_mut();
        let c = st.cpu.bus.cart_mut().ok_or(AttachError::NoCart)?;
        c.host_take_events();
        st.link = Some(DclLink { page, row_limit, client: Dcl::new(), task: None, done: None, repeat: false, latest: None });
        Ok(())
    }

    /// Starts a job. Refusals come back at once; what the job gives, from [`Session::scan_state`].
    // Gate: CONSUMERS[dcl] "session scan_start".
    // Gate: CONSUMERS[scan] "session scan_start".
    pub fn scan_start(&mut self, req: ScanRequest) -> Result<(), ScanError> {
        if self.loaded.is_none() {
            return Err(ScanError::NoImage);
        }
        if req == ScanRequest::Stop {
            self.scan_stop();
            return Ok(());
        }
        if matches!(self.scan_state(), ScanState::Busy { .. }) {
            return Err(ScanError::Busy);
        }
        let op = req.op().expect("not Stop");
        match req {
            ScanRequest::Connect(kind) => {
                let offer = self.scan_links().into_iter().find(|o| o.kind == kind).ok_or(ScanError::NoLink(kind))?;
                offer.offers(op).map_err(|r| ScanError::NotOffered(op, r))?;
                match self.scan.link {
                    Some(k) if k != kind => return Err(ScanError::OnOtherLink(k)),
                    _ => {}
                }
                match kind {
                    LinkKind::Dcl => self.dcl_connect()?,
                    LinkKind::Scp => {
                        self.scan_powered()?;
                        self.scan.link = Some(kind);
                        self.scan.job = Some(Job::Ready(Ok(ScanResult::Connected(LinkStatus { kind, baud: None, echo: None }))));
                    }
                    LinkKind::SelfTest => {
                        self.scan.link = Some(kind);
                        self.scan.job = Some(Job::Ready(Ok(ScanResult::Connected(LinkStatus { kind, baud: None, echo: None }))));
                    }
                }
            }
            ScanRequest::Disconnect => {
                let k = self.scan.link.ok_or(ScanError::NotConnected)?;
                match k {
                    // The host unplugs; the CART stays on the board.
                    LinkKind::Dcl => self.st_mut().link = None,
                    // The tester leaves the bus.
                    LinkKind::Scp => {
                        if let Some(c) = self.loaded.as_mut().and_then(|l| l.state.cpu.bus.x65.as_deref_mut()).and_then(|x| x.scp.as_deref_mut()) {
                            c.remove_node(crate::scp::TESTER);
                        }
                    }
                    LinkKind::SelfTest => {}
                }
                self.scan.link = None;
                self.scan.job = Some(Job::Ready(Ok(ScanResult::Disconnected)));
            }
            ScanRequest::Live { pids, repeat } => self.scan_live_start(pids, repeat)?,
            // On-demand codes are the self-test's answer, not a list the module keeps.
            ScanRequest::Codes(CodeClass::OnDemand) => return Err(ScanError::Bounds("on-demand codes come from the self-test")),
            ScanRequest::Codes(class) => self.scan_codes_start(ScanOp::Codes, class)?,
            ScanRequest::Clear => self.scan_codes_start(ScanOp::Clear, CodeClass::Stored)?,
            ScanRequest::FreezeFrame => self.scan_codes_start(ScanOp::FreezeFrame, CodeClass::Stored)?,
            ScanRequest::SelfTest(kind) => self.scan_self_test_start(kind)?,
            ScanRequest::Raw(raw) => self.scan_raw(raw)?,
            ScanRequest::Stop => unreachable!("handled above"),
        }
        Ok(())
    }

    /// A DCL connect: the link attached if it is not, then the handshake, or, with the CART
    /// already sending frames, the rate they come at.
    fn dcl_connect(&mut self) -> Result<(), ScanError> {
        self.scan_powered()?;
        let p = self.img().profile().and_then(|p| p.dcl.clone()).expect("offered with the capability");
        if self.st().link.is_none() {
            self.link_attach().map_err(ScanError::Attach)?;
        }
        let c = self.st().cpu.bus.cart().expect("attached");
        if dcl::is_paused(c) {
            return Err(ScanError::Dcl(DclError::Paused));
        }
        let req = if c.uart_mode() || c.ccr() == 0 {
            DclRequest::Handshake { row_limit: Some(p.row_limit) }
        } else {
            // A tool joining a link already in CART mode knows the design's row size.
            self.st_mut().link.as_mut().expect("attached").client.row_limit = p.row_limit;
            DclRequest::DetectBaud
        };
        self.scan.link = Some(LinkKind::Dcl);
        self.dcl_job(ScanOp::Connect, req);
        Ok(())
    }

    /// Starts `req` on the link's task.
    fn dcl_job(&mut self, op: ScanOp, req: DclRequest) {
        let since = self.st().cpu.states;
        let restarts = self.st().power_ons;
        let st = self.st_mut();
        st.link.as_mut().expect("attached").begin(&mut st.cpu, req, false);
        self.scan.job = Some(Job::Dcl { op, since, restarts });
    }

    fn scan_raw(&mut self, raw: RawRequest) -> Result<(), ScanError> {
        let (k, connected) = self.scan_link().ok_or(ScanError::NotConnected)?;
        let offer = self.scan_links().into_iter().find(|o| o.kind == k).ok_or(ScanError::NoLink(k))?;
        offer.offers(ScanOp::Raw).map_err(|r| ScanError::NotOffered(ScanOp::Raw, r))?;
        match (k, raw) {
            (LinkKind::Dcl, RawRequest::Dcl { code, nibble, param }) => {
                if !connected {
                    return Err(ScanError::NotConnected);
                }
                self.scan_powered()?;
                if nibble > 0xF || param > 0x0FFF {
                    return Err(ScanError::Bounds("the nibble is 0-15 and the parameter 0-4095"));
                }
                if code == dcl::cmd::SET_BAUD.code {
                    return Err(ScanError::Bounds("command 0x81 changes the rate, which the tool follows only through a connect"));
                }
                self.dcl_job(ScanOp::Raw, DclRequest::Command(Token::new(code, nibble), param));
                Ok(())
            }
            (LinkKind::Scp, RawRequest::Scp { request, wait_s }) => {
                self.scan_powered()?;
                if !(wait_s.is_finite() && wait_s > 0.0 && wait_s <= SCAN_MAX_WAIT_S) {
                    return Err(ScanError::Bounds("the wait is above 0 and at most 60 s"));
                }
                self.scp_send(&request).map_err(|e| match e {
                    SessionError::Scp(e) => ScanError::Scp(e),
                    _ => ScanError::NoLink(LinkKind::Scp),
                })?;
                let since = self.st().cpu.states;
                let c_since = self.scp().map_or(0, |c| c.now());
                let wait = (wait_s * self.st().cpu.states_per_second() as f64).round() as u64;
                self.scan.job = Some(Job::Scp { since, c_since, wait, restarts: self.st().power_ons });
                Ok(())
            }
            (k, _) => Err(ScanError::NotForLink(k)),
        }
    }

    /// Ends the job under way with no result (the DCL host drops the plans it had queued).
    fn scan_stop(&mut self) {
        self.scan.drop_job();
        if let Some(st) = self.loaded.as_mut().map(|l| &mut l.state) {
            if let Some(l) = st.link.as_mut() {
                l.stop_task();
            }
            st.scp_reader = None;
        }
    }

    /// The PID file the ledger's `[scan]` names, read once.
    // Gate: CONSUMERS[scan] "session scan_live".
    fn pid_defs(&mut self) -> Result<Arc<PidDefs>, ScanError> {
        if let Some(d) = &self.scan.pids {
            return Ok(d.clone());
        }
        let l = self.img().ledger.clone().ok_or(ScanError::NotOffered(ScanOp::Live, ScanRefusal::NoScanProfile))?;
        let name = l.profile.scan.as_ref().map(|s| s.pid_file.clone()).ok_or(ScanError::NotOffered(ScanOp::Live, ScanRefusal::NoScanProfile))?;
        let cwd = std::env::current_dir().unwrap_or_default();
        let d = Arc::new(PidDefs::for_name(&name, &[std::path::Path::new(&l.source), cwd.as_path()]).map_err(ScanError::PidFile)?);
        self.scan.pids = Some(d.clone());
        Ok(d)
    }

    /// Starts a live list on the link the tool is connected to.
    // Gate: CONSUMERS[scan] "session scan_live".
    // Gate: CONSUMERS[dcl] "session scan_live".
    fn scan_live_start(&mut self, pids: Vec<u8>, repeat: bool) -> Result<(), ScanError> {
        let (k, connected) = self.scan_link().ok_or(ScanError::NotConnected)?;
        let offer = self.scan_links().into_iter().find(|o| o.kind == k).ok_or(ScanError::NoLink(k))?;
        offer.offers(ScanOp::Live).map_err(|r| ScanError::NotOffered(ScanOp::Live, r))?;
        if !connected {
            return Err(ScanError::NotConnected);
        }
        self.scan_powered()?;
        if pids.len() > crate::scan_scp::MAX_LIVE_PIDS {
            return Err(ScanError::Bounds("at most 64 PIDs in a live list"));
        }
        let since = self.st().cpu.states;
        let restarts = self.st().power_ons;
        match k {
            LinkKind::Scp => {
                self.pid_defs()?;
                let sps = self.st().cpu.states_per_second();
                let st = self.st_mut();
                let c = st.cpu.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut()).ok_or(ScanError::NoLink(LinkKind::Scp))?;
                let r = ScpReader::start(ScpPlan::Live { mode: 1, pids, repeat }, c, sps).map_err(|e| scp_fail(&e))?;
                st.scp_reader = Some(r);
                self.scan.job = Some(Job::Live { since, restarts });
            }
            LinkKind::Dcl => {
                let p = self.img().profile().and_then(|p| p.dcl.clone()).expect("offered with the profile");
                let listed: Vec<u8> = p.pids.iter().map(|x| x.pid).filter(|x| pids.is_empty() || pids.contains(x)).collect();
                if listed.is_empty() {
                    return Err(ScanError::Bounds("none of those PIDs is in the DCL profile"));
                }
                let rows: Vec<Vec<u8>> = listed.chunks(p.row_limit.max(1)).take(16).map(<[u8]>::to_vec).collect();
                let st = self.st_mut();
                st.link.as_mut().expect("connected").begin(&mut st.cpu, DclRequest::PidValues(rows), repeat);
                self.scan.job = Some(Job::DclLive { since, restarts });
            }
            LinkKind::SelfTest => return Err(ScanError::NotOffered(ScanOp::Live, ScanRefusal::FlashCodesOnly)),
        }
        Ok(())
    }

    /// Starts codes, a clear or the freeze frame on the connected link.
    // Gate: CONSUMERS[scan] "session scan_start".
    // Gate: CONSUMERS[dcl] "session scan_start".
    fn scan_codes_start(&mut self, op: ScanOp, class: CodeClass) -> Result<(), ScanError> {
        let (k, connected) = self.scan_link().ok_or(ScanError::NotConnected)?;
        let offer = self.scan_links().into_iter().find(|o| o.kind == k).ok_or(ScanError::NoLink(k))?;
        offer.offers(op).map_err(|r| ScanError::NotOffered(op, r))?;
        if !connected {
            return Err(ScanError::NotConnected);
        }
        self.scan_powered()?;
        let since = self.st().cpu.states;
        let restarts = self.st().power_ons;
        match k {
            LinkKind::Scp => {
                let plan = match (op, class) {
                    (ScanOp::Codes, c) => {
                        let m = if c == CodeClass::Stored { 3 } else { 7 };
                        let traced = self.img().profile().and_then(|p| p.scan.as_ref()).is_some_and(|s| s.modes.contains(&m));
                        if !traced {
                            return Err(ScanError::NotOffered(op, ScanRefusal::ModeNotTraced(m)));
                        }
                        ScpPlan::List { mode: m }
                    }
                    (ScanOp::Clear, _) => ScpPlan::Clear,
                    _ => {
                        self.pid_defs()?;
                        ScpPlan::Live { mode: 2, pids: Vec::new(), repeat: false }
                    }
                };
                let sps = self.st().cpu.states_per_second();
                let st = self.st_mut();
                let c = st.cpu.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut()).ok_or(ScanError::NoLink(LinkKind::Scp))?;
                let r = ScpReader::start(plan, c, sps).map_err(|e| scp_fail(&e))?;
                st.scp_reader = Some(r);
                self.scan.job = Some(Job::Reader { op, class, since, restarts });
            }
            LinkKind::Dcl => {
                if op == ScanOp::Codes {
                    offer.offers_codes(class).map_err(|r| ScanError::NotOffered(op, r))?;
                }
                let p = self.img().profile().and_then(|p| p.dcl.clone()).expect("offered with the profile");
                let req = match op {
                    ScanOp::Codes => DclRequest::Faults,
                    // The command with no data: length nibble 1, as every no-argument command is sent.
                    _ => DclRequest::Command(Token::new(p.clear.expect("offered with clear"), 1), 0),
                };
                let st = self.st_mut();
                st.link.as_mut().expect("connected").begin(&mut st.cpu, req, false);
                self.scan.job = Some(Job::DclOp { op, since, restarts });
            }
            LinkKind::SelfTest => return Err(ScanError::NotOffered(op, ScanRefusal::FlashCodesOnly)),
        }
        Ok(())
    }

    /// Starts the self-test on the connected link: on SCP the ledger's `[self_test.link]`
    /// requests (asked of the module's node, the results polled once a second until the ledger's
    /// `deadline_s`); on DCL command 25 as `dcl_koeo` sends it, refused when the strategy's flags
    /// say it would start no test or the other one.
    // Gate: CONSUMERS[scan] "session scan_start".
    // Gate: CONSUMERS[dcl] "session scan_start".
    fn scan_self_test_start(&mut self, kind: SelfTestKind) -> Result<(), ScanError> {
        let op = ScanOp::SelfTest;
        let (k, connected) = self.scan_link().ok_or(ScanError::NotConnected)?;
        let offer = self.scan_links().into_iter().find(|o| o.kind == k).ok_or(ScanError::NoLink(k))?;
        offer.offers(op).map_err(|r| ScanError::NotOffered(op, r))?;
        if k == LinkKind::SelfTest {
            return Err(ScanError::NotOffered(op, ScanRefusal::FlashCodesOnly));
        }
        if !connected {
            return Err(ScanError::NotConnected);
        }
        self.scan_powered()?;
        let since = self.st().cpu.states;
        let restarts = self.st().power_ons;
        let sps = self.st().cpu.states_per_second();
        match k {
            LinkKind::Scp => {
                let link = self.img().profile().and_then(|p| p.self_test_link.clone()).ok_or(ScanError::NotOffered(op, ScanRefusal::NoSelfTest))?;
                let start = if kind == SelfTestKind::Koeo { link.koeo } else { link.koer };
                // A tool asks for the results once a second until they come, or the ledger's
                // deadline passes.
                let deadline = (link.deadline_s * sps as f64) as u64;
                let plan = ScpPlan::SelfTest { start, results: link.results, started: link.started, poll: sps, deadline };
                let st = self.st_mut();
                let c = st.cpu.bus.x65.as_deref_mut().and_then(|x| x.scp.as_deref_mut()).ok_or(ScanError::NoLink(LinkKind::Scp))?;
                st.scp_reader = Some(ScpReader::start(plan, c, sps).map_err(|e| scp_fail(&e))?);
                self.scan.job = Some(Job::Reader { op, class: CodeClass::OnDemand, since, restarts });
            }
            LinkKind::Dcl => {
                let p = self.img().profile().and_then(|p| p.dcl.clone()).expect("offered with the profile");
                // One command starts both tests; the module's flags choose which (or none).
                let kind_of = |koer: bool| if koer { SelfTestKind::Koer } else { SelfTestKind::Koeo };
                match super::dcl_link::self_test_start(&p, &self.st().cpu, "command 25") {
                    Some(Err((_, super::dcl_link::NoStart::BelowKoerSpeed))) => return Err(ScanError::NoSelfTestNow(SelfTestBar::BelowRunningSpeed)),
                    Some(Err((_, super::dcl_link::NoStart::Blocked { koer }))) => return Err(ScanError::NoSelfTestNow(SelfTestBar::UntilPowerOn(kind_of(koer)))),
                    Some(Ok(koer)) if kind_of(koer) != kind => return Err(ScanError::WrongTest { asked: kind, runs: kind_of(koer) }),
                    _ => {}
                }
                let req = self.dcl_self_test_request(&p, None, dcl::Numberless::Hold).expect("the flags start a test");
                let st = self.st_mut();
                st.link.as_mut().expect("connected").begin(&mut st.cpu, req, false);
                self.scan.job = Some(Job::DclOp { op, since, restarts });
            }
            LinkKind::SelfTest => unreachable!("refused above"),
        }
        Ok(())
    }

    /// A code as the tool lists it, with its description.
    fn scan_code(&self, code: String, class: CodeClass, raw: u16) -> ScanCode {
        let text = self.code_text(&code);
        ScanCode { code, class, raw, text }
    }

    fn session_s(&self, states_ago: u64) -> f64 {
        let st = self.st();
        self.now_s() - states_ago as f64 / st.cpu.states_per_second() as f64
    }

    /// The latest value of each PID of the live list under way or just ended: what the tool's
    /// screen shows.
    /// The last `n` frames on link `kind` as a monitor on it shows them, oldest first: on SCP the
    /// session time, who sent it and the bytes; on DCL the host's frame records.
    pub fn scan_frames(&self, kind: LinkKind, n: usize) -> Vec<String> {
        let Some(st) = self.loaded.as_ref().map(|l| &l.state) else { return Vec::new() };
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ");
        let mut lines: Vec<String> = match kind {
            LinkKind::Scp => {
                let Some(c) = st.cpu.bus.x65.as_deref().and_then(|x| x.scp.as_deref()) else { return Vec::new() };
                let sps = st.cpu.states_per_second().max(1) as f64;
                let now = self.now_s();
                let at = |a: u64| now - c.now().saturating_sub(a) as f64 / sps;
                // The newest `n` of each side, merged newest first.
                let ecu = c.log.iter().rev().take(n).map(|f| (f.at, format!("{:9.3}  ECU   {}", at(f.at), hex(&f.wire()))));
                let tool = c.heard.iter().rev().take(n).map(|h| (h.at, format!("{:9.3}  Tool  {}", at(h.at), hex(&h.wire))));
                let mut all: Vec<(u64, String)> = tool.chain(ecu).collect();
                all.sort_by_key(|l| std::cmp::Reverse(l.0));
                all.into_iter().take(n).map(|l| l.1).collect()
            }
            LinkKind::Dcl => {
                let Some(l) = st.link.as_ref() else { return Vec::new() };
                l.client.host.blocks.iter().rev().flat_map(|b| b.frames.iter().rev().map(move |f| f.carthost_line(b.index as i64))).take(n).collect()
            }
            LinkKind::SelfTest => Vec::new(),
        };
        lines.reverse();
        lines
    }

    // Gate: CONSUMERS[scan] "session scan_live".
    // Gate: CONSUMERS[dcl] "session scan_live".
    pub fn scan_live(&self) -> Vec<LiveValue> {
        let Some(st) = self.state() else { return Vec::new() };
        match &self.scan.job {
            Some(Job::Live { .. }) | Some(Job::Reader { op: ScanOp::FreezeFrame, .. }) => {
                let (Some(r), Some(c)) = (st.scp_reader.as_ref(), self.scp()) else { return Vec::new() };
                let defs = self.scan.pids.as_deref();
                r.latest
                    .iter()
                    .map(|(&pid, a)| {
                        let def = defs.and_then(|d| d.get(pid));
                        LiveValue {
                            pid,
                            name: def.map(|d| d.name.clone()),
                            raw: a.data.clone(),
                            readings: def.and_then(|d| d.decode(&a.data)).unwrap_or_default(),
                            at_s: self.session_s(c.now().saturating_sub(a.at)),
                        }
                    })
                    .collect()
            }
            Some(Job::DclLive { .. }) => {
                let Some(l) = st.link.as_ref() else { return Vec::new() };
                let d = match (&l.latest, &l.done) {
                    (_, Some(Ok(d))) if !l.repeat => d,
                    (Some(d), _) => d,
                    _ => return Vec::new(),
                };
                let DclDone::Pids(values) = d else { return Vec::new() };
                let p = self.img().profile().and_then(|p| p.dcl.as_ref());
                // One value per PID: the last frame that carried it.
                let mut by: BTreeMap<u8, &crate::dcl::PidValue> = BTreeMap::new();
                for v in values {
                    by.insert(v.pid, v);
                }
                by.into_values()
                    .map(|v| {
                        let n = p.and_then(|p| p.pid(v.pid));
                        let mut readings = Vec::new();
                        if let Some(n) = n {
                            // A bitmap PID (named bits, no scale) reads as its bits alone.
                            let value = n.value(v.value);
                            if value.is_some() || n.bits.is_empty() {
                                readings.push(Reading::Value { name: n.name.as_str().into(), value, unit: n.unit.as_deref().unwrap_or("").into() });
                            }
                            if !n.bits.is_empty() {
                                readings.push(Reading::Bits { name: n.name.as_str().into(), set: n.bits.iter().filter(|(b, _)| v.value >> b & 1 == 1).map(|(_, x)| Arc::from(x.as_str())).collect(), named: n.bits.len() });
                            }
                        }
                        LiveValue { pid: v.pid, name: n.map(|n| Arc::from(n.name.as_str())), raw: v.value.to_be_bytes().to_vec(), readings, at_s: self.session_s(st.cpu.states.saturating_sub(v.at)) }
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Why a job started at the module's power-on count `power_ons` cannot finish: the module
    /// powered on again since (a reset or a key cycle), or it is off.
    fn scan_ended(&self, power_ons: u64) -> Option<EndReason> {
        let st = self.st();
        if st.power_ons != power_ons {
            Some(EndReason::Restart)
        } else if !st.power.module_on() {
            Some(EndReason::Unpowered)
        } else {
            None
        }
    }

    fn since_s(&self, since: u64) -> f64 {
        let st = self.st();
        st.cpu.states.saturating_sub(since) as f64 / st.cpu.states_per_second() as f64
    }

    /// Where the job is: read from the machine, so a front end can ask after any slice of
    /// running.
    // Gate: CONSUMERS[dcl] "session scan_state".
    pub fn scan_state(&self) -> ScanState {
        let Some(job) = &self.scan.job else { return ScanState::Idle };
        if self.loaded.is_none() {
            return ScanState::Idle;
        }
        match job {
            Job::Ready(Ok(r)) => ScanState::Done(r.clone()),
            Job::Ready(Err(e)) => ScanState::Failed(e.clone()),
            &Job::Dcl { op, since, restarts } => {
                let Some(l) = self.st().link.as_ref() else { return ScanState::Failed(ScanError::Ended(EndReason::Detached)) };
                if l.task.is_some() {
                    if let Some(why) = self.scan_ended(restarts) {
                        return ScanState::Failed(ScanError::Ended(why));
                    }
                    return ScanState::Busy { op, since_s: self.since_s(since) };
                }
                match &l.done {
                    None => ScanState::Failed(ScanError::Ended(EndReason::Restart)),
                    Some(Err(e)) => ScanState::Failed(ScanError::Dcl(e.clone())),
                    Some(Ok(d)) => match d {
                        DclDone::Handshake { error: Some(e), .. } => ScanState::Failed(ScanError::Dcl(e.clone())),
                        DclDone::Handshake { echo, baud, .. } => ScanState::Done(ScanResult::Connected(LinkStatus { kind: LinkKind::Dcl, baud: *baud, echo: *echo })),
                        DclDone::Baud(b) => ScanState::Done(ScanResult::Connected(LinkStatus { kind: LinkKind::Dcl, baud: Some(*b), echo: None })),
                        DclDone::Command(c) => ScanState::Done(ScanResult::Raw(RawReply::Dcl(c.clone()))),
                        d => unreachable!("not a scan job's result: {d:?}"),
                    },
                }
            }
            &Job::Live { since, restarts } => {
                // The reader goes when the module powers on again (the runtime's after_power).
                let Some(r) = self.st().scp_reader.as_ref() else { return ScanState::Failed(ScanError::Ended(self.scan_ended(restarts).unwrap_or(EndReason::Restart))) };
                match r.finished() {
                    None => {
                        if let Some(why) = self.scan_ended(restarts) {
                            return ScanState::Failed(ScanError::Ended(why));
                        }
                        ScanState::Busy { op: ScanOp::Live, since_s: self.since_s(since) }
                    }
                    Some(Err(e)) => ScanState::Failed(scp_fail(e)),
                    Some(Ok(_)) => {
                        ScanState::Done(ScanResult::Live { values: self.scan_live(), unanswered: r.unanswered.clone() })
                    }
                }
            }
            &Job::Reader { op, class, since, restarts } => {
                // The reader goes when the module powers on again (the runtime's after_power).
                let Some(r) = self.st().scp_reader.as_ref() else { return ScanState::Failed(ScanError::Ended(self.scan_ended(restarts).unwrap_or(EndReason::Restart))) };
                match r.finished() {
                    None => {
                        if let Some(why) = self.scan_ended(restarts) {
                            return ScanState::Failed(ScanError::Ended(why));
                        }
                        ScanState::Busy { op, since_s: self.since_s(since) }
                    }
                    Some(Err(e)) => ScanState::Failed(scp_fail(e)),
                    Some(Ok(ScpDone::Live)) => ScanState::Done(ScanResult::FreezeFrame { values: self.scan_live(), unanswered: r.unanswered.clone() }),
                    Some(Ok(ScpDone::SelfTest { frames, .. })) => {
                        // The results: the mode's answer byte, then three codes a frame (r3-obd-runs.md
                        // runs 7 and 8: 73 15 18 06 03 02 31).
                        let codes = frames
                            .iter()
                            .flat_map(|a| a.data()[1..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from(c[0]) << 8 | u16::from(c[1])).collect::<Vec<_>>())
                            .filter(|&w| w != 0)
                            .map(|w| self.scan_code(crate::obd::Dtc(w).to_string(), CodeClass::OnDemand, w))
                            .collect();
                        ScanState::Done(ScanResult::SelfTest { codes })
                    }
                    Some(Ok(ScpDone::Frames { answers, .. })) => match op {
                        ScanOp::Clear if answers.iter().any(|a| a.data().first() == Some(&0x44)) => ScanState::Done(ScanResult::Cleared),
                        // A negative answer to mode 04 (7F 04 code, J1979 §6.4) is the module's
                        // refusal, kept as it came.
                        ScanOp::Clear => match answers.iter().find(|a| a.data().first() == Some(&0x7F) && a.data().get(1) == Some(&0x04)) {
                            Some(a) => ScanState::Failed(ScanError::Refused(a.data().to_vec())),
                            None => ScanState::Failed(ScanError::NoAnswer),
                        },
                        _ => {
                            // Three codes a frame, two bytes each, zero filled (J1979 Tables 39 and 77).
                            let head = if class == CodeClass::Stored { 0x43 } else { 0x47 };
                            let codes = answers
                                .iter()
                                .filter(|a| a.data().first() == Some(&head))
                                .flat_map(|a| a.data()[1..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from(c[0]) << 8 | u16::from(c[1])).collect::<Vec<_>>())
                                .filter(|&w| w != 0)
                                .map(|w| self.scan_code(crate::obd::Dtc(w).to_string(), class, w))
                                .collect();
                            ScanState::Done(ScanResult::Codes(codes))
                        }
                    },
                }
            }
            &Job::DclOp { op, since, restarts } => {
                let Some(l) = self.st().link.as_ref() else { return ScanState::Failed(ScanError::Ended(EndReason::Detached)) };
                if l.task.is_some() {
                    if let Some(why) = self.scan_ended(restarts) {
                        return ScanState::Failed(ScanError::Ended(why));
                    }
                    return ScanState::Busy { op, since_s: self.since_s(since) };
                }
                match &l.done {
                    Some(Err(e)) => ScanState::Failed(ScanError::Dcl(e.clone())),
                    Some(Ok(DclDone::Codes(c))) => ScanState::Done(ScanResult::Codes(c.iter().map(|d| self.scan_code(d.to_string(), CodeClass::Stored, d.0)).collect())),
                    Some(Ok(DclDone::SelfTest(t))) if t.finished => ScanState::Done(ScanResult::SelfTest { codes: t.codes.iter().map(|d| self.scan_code(d.to_string(), CodeClass::OnDemand, d.0)).collect() }),
                    Some(Ok(DclDone::SelfTest(_))) => ScanState::Failed(ScanError::NotReady),
                    Some(Ok(DclDone::Command(c))) => {
                        let code = self.img().profile().and_then(|p| p.dcl.as_ref()).and_then(|d| d.clear);
                        if c.executing_echo().is_some() && c.executing_echo() == code {
                            ScanState::Done(ScanResult::Cleared)
                        } else {
                            ScanState::Failed(ScanError::NoAnswer)
                        }
                    }
                    Some(Ok(d)) => unreachable!("not a codes job's result: {d:?}"),
                    None => ScanState::Failed(ScanError::Ended(EndReason::Restart)),
                }
            }
            &Job::DclLive { since, restarts, .. } => {
                let Some(l) = self.st().link.as_ref() else { return ScanState::Failed(ScanError::Ended(EndReason::Detached)) };
                if l.task.is_some() {
                    if let Some(why) = self.scan_ended(restarts) {
                        return ScanState::Failed(ScanError::Ended(why));
                    }
                    return ScanState::Busy { op: ScanOp::Live, since_s: self.since_s(since) };
                }
                match &l.done {
                    Some(Err(e)) => ScanState::Failed(ScanError::Dcl(e.clone())),
                    Some(Ok(_)) => ScanState::Done(ScanResult::Live { values: self.scan_live(), unanswered: Vec::new() }),
                    None => ScanState::Failed(ScanError::Ended(EndReason::Restart)),
                }
            }
            &Job::Scp { since, c_since, wait, restarts } => {
                if self.st().power_ons != restarts {
                    return ScanState::Failed(ScanError::Ended(EndReason::Restart));
                }
                if self.st().cpu.states < since + wait {
                    if let Some(why) = self.scan_ended(restarts) {
                        return ScanState::Failed(ScanError::Ended(why));
                    }
                    return ScanState::Busy { op: ScanOp::Raw, since_s: self.since_s(since) };
                }
                let Some(c) = self.scp() else { return ScanState::Failed(ScanError::NoLink(LinkKind::Scp)) };
                let e = c.exchange();
                let heard = e.as_ref().and_then(|e| e.request.as_ref());
                let sps = self.st().cpu.states_per_second() as f64;
                let answers = e
                    .as_ref()
                    .map(|e| {
                        e.responses
                            .iter()
                            .filter(|s| s.at <= c_since + wait)
                            .map(|s| ScpAnswer { after_s: s.at.saturating_sub(heard.map_or(s.at, |h| h.at)) as f64 / sps, frame: s.clone() })
                            .collect()
                    })
                    .unwrap_or_default();
                ScanState::Done(ScanResult::Raw(RawReply::Scp { delivered: heard.is_some_and(|h| h.at <= c_since + wait), answers }))
            }
        }
    }
}

/// The scan layer's error for a reader's failure.
fn scp_fail(e: &ScpFail) -> ScanError {
    match e {
        ScpFail::Request(e) => ScanError::Scp(*e),
        ScpFail::NotDelivered => ScanError::NotDelivered,
        ScpFail::NoMap | ScpFail::NoAnswer => ScanError::NoAnswer,
        ScpFail::Refused(b) => ScanError::Refused(b.clone()),
        ScpFail::NotReady => ScanError::NotReady,
    }
}

// ------------------------------------------------------------------------------ JSON (bench)

/// Longest a `scan_*` command runs the machine for its job, emulated seconds, and its default
/// (above a self-test's results deadline, `[self_test.link] deadline_s`, whose cap is 600 s).
pub const SCAN_CMD_MAX_S: f64 = 600.0;
pub const SCAN_CMD_DEFAULT_S: f64 = 150.0;
/// A repeating live list's default run.
pub const SCAN_STREAM_DEFAULT_S: f64 = 2.0;

fn bytes_list(b: &[u8]) -> Value {
    Value::List(b.iter().map(|x| (*x).into()).collect())
}

fn reading_value(r: &Reading) -> Value {
    match r {
        Reading::Map(p) => map([("pids", bytes_list(p))]),
        Reading::Value { name, value, unit } => map([("name", name.to_string().into()), ("value", (*value).into()), ("unit", unit.to_string().into())]),
        Reading::Bits { name, set, .. } => map([("name", name.to_string().into()), ("set", Value::List(set.iter().map(|x| x.to_string().into()).collect()))]),
        Reading::State { name, state, raw } => map([("name", name.to_string().into()), ("state", state.as_ref().map(|x| x.to_string()).into()), ("raw", (*raw).into())]),
        Reading::Code { name, code } => map([("name", name.to_string().into()), ("code", code.map(|c| c.to_string()).into())]),
    }
}

fn live_value(v: &LiveValue) -> Value {
    map([
        ("pid", v.pid.into()),
        ("name", v.name.as_ref().map(|n| n.to_string()).into()),
        ("raw", bytes_list(&v.raw)),
        ("readings", Value::List(v.readings.iter().map(reading_value).collect())),
        ("time_s", v.at_s.into()),
    ])
}

fn class_name(c: CodeClass) -> &'static str {
    match c {
        CodeClass::Stored => "stored",
        CodeClass::Pending => "pending",
        CodeClass::OnDemand => "on_demand",
    }
}

fn code_value(c: &ScanCode) -> Value {
    map([
        ("code", c.code.clone().into()),
        ("class", class_name(c.class).into()),
        ("raw", c.raw.into()),
        ("text", c.text.as_ref().map(|t| t.text.to_string()).into()),
        ("label", c.text.as_ref().map(|t| t.label.as_str()).into()),
    ])
}

fn result_value(r: &ScanResult) -> Value {
    match r {
        ScanResult::Connected(l) => map([("result", "connected".into()), ("link", l.kind.name().into()), ("baud", l.baud.into()), ("echo", l.echo.into())]),
        ScanResult::Disconnected => map([("result", "disconnected".into())]),
        ScanResult::Live { values, unanswered } => map([("result", "live".into()), ("values", Value::List(values.iter().map(live_value).collect())), ("unanswered", bytes_list(unanswered))]),
        ScanResult::Codes(c) => map([("result", "codes".into()), ("codes", Value::List(c.iter().map(code_value).collect()))]),
        ScanResult::Cleared => map([("result", "cleared".into())]),
        ScanResult::FreezeFrame { values, unanswered } => map([("result", "freeze_frame".into()), ("values", Value::List(values.iter().map(live_value).collect())), ("unanswered", bytes_list(unanswered))]),
        ScanResult::SelfTest { codes } => map([("result", "self_test".into()), ("codes", Value::List(codes.iter().map(code_value).collect()))]),
        ScanResult::Raw(RawReply::Dcl(c)) => map([("result", "raw".into()), ("received_echo", c.received_echo().into()), ("executing_echo", c.executing_echo().into())]),
        ScanResult::Raw(RawReply::Scp { delivered, answers }) => map([
            ("result", "raw".into()),
            ("delivered", (*delivered).into()),
            ("answers", Value::List(answers.iter().map(|a| map([("after_ms", (a.after_s * 1000.0).into()), ("data", bytes_list(a.frame.data()))])).collect())),
        ]),
    }
}

fn op_name(op: ScanOp) -> &'static str {
    match op {
        ScanOp::Connect => "connect",
        ScanOp::Disconnect => "disconnect",
        ScanOp::Live => "live",
        ScanOp::Codes => "codes",
        ScanOp::Clear => "clear",
        ScanOp::FreezeFrame => "freeze",
        ScanOp::SelfTest => "self_test",
        ScanOp::Raw => "raw",
    }
}

impl Session {
    /// The `scan_links` query: each link and, for each operation, `true` or why not.
    pub(super) fn scan_links_value(&self) -> Value {
        let links = self
            .scan_links()
            .iter()
            .map(|o| {
                let ops: Vec<(&str, Value)> = o.ops.iter().map(|(op, r)| (op_name(*op), r.map_or_else(|e| Value::from(e.to_string()), |_| true.into()))).collect();
                map([("link", o.kind.name().into()), ("ops", map_vec(ops))])
            })
            .collect();
        let link = self.scan_link();
        map([("links", Value::List(links)), ("plugged", link.map(|l| l.0.name()).into()), ("connected", link.is_some_and(|l| l.1).into())])
    }

    /// The `scan_state` query, and the end of every `scan_*` command.
    pub(super) fn scan_state_value(&self) -> Value {
        let mut v = match self.scan_state() {
            ScanState::Idle => vec![("state", "idle".into())],
            ScanState::Busy { op, since_s } => vec![("state", "busy".into()), ("op", op_name(op).into()), ("since_s", since_s.into())],
            ScanState::Done(r) => vec![("state", "done".into()), ("result", result_value(&r))],
            ScanState::Failed(e) => vec![("state", "failed".into()), ("message", e.to_string().into())],
        };
        if matches!(&self.scan.job, Some(Job::Live { .. } | Job::DclLive { .. })) && matches!(self.scan_state(), ScanState::Busy { .. }) {
            v.push(("values", Value::List(self.scan_live().iter().map(live_value).collect())));
        }
        v.push(("time_s", self.now_s().into()));
        map_vec(v)
    }

    /// A `scan_*` command: the job started, the machine run in 50 ms slices until it ends or
    /// `max_s` passes (a repeating live list runs that long and goes on), and where it is.
    pub(super) fn scan_cmd(&mut self, request: ScanRequest, max_s: Option<f64>) -> Response {
        let what = format!("scan_{}", request.op().map_or("stop", op_name));
        let repeat = matches!(request, ScanRequest::Live { repeat: true, .. });
        let limit = max_s.unwrap_or(if repeat { SCAN_STREAM_DEFAULT_S } else { SCAN_CMD_DEFAULT_S });
        check(limit.is_finite() && limit > 0.0 && limit <= SCAN_CMD_MAX_S, || format!("{what}: max_s must be above 0 and at most {SCAN_CMD_MAX_S}"))?;
        self.scan_start(request).map_err(|e| format!("{what}: {e}"))?;
        let mut ran = 0.0;
        // A repeating list stays busy while it streams; any job that ends stops the run.
        while ran < limit && matches!(self.scan_state(), ScanState::Busy { .. }) {
            self.advance_seconds(0.05);
            ran += 0.05;
        }
        Ok(self.scan_state_value())
    }
}
