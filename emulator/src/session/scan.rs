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
use crate::scp::{RequestError, Sent};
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
    /// A request the user writes: a DCL command, or an SCP frame.
    Raw,
}

/// Why a link does not offer an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanRefusal {
    /// The self-test connector carries flash codes, no frames.
    FlashCodesOnly,
}

impl fmt::Display for ScanRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanRefusal::FlashCodesOnly => f.write_str("the self-test connector carries flash codes, not frames"),
        }
    }
}

/// A link and what it offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkOffer {
    pub kind: LinkKind,
    pub ops: Vec<(ScanOp, Result<(), ScanRefusal>)>,
}

impl LinkOffer {
    pub fn offers(&self, op: ScanOp) -> Result<(), ScanRefusal> {
        self.ops.iter().find(|(o, _)| *o == op).map_or(Ok(()), |(_, r)| *r)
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
    Raw(RawRequest),
    /// Ends the job under way, with no result.
    Stop,
}

impl ScanRequest {
    fn op(&self) -> Option<ScanOp> {
        match self {
            ScanRequest::Connect(_) => Some(ScanOp::Connect),
            ScanRequest::Disconnect => Some(ScanOp::Disconnect),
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

/// What a finished job gave.
#[derive(Clone, Debug, PartialEq)]
pub enum ScanResult {
    Connected(LinkStatus),
    Disconnected,
    Raw(RawReply),
}

/// Why the job under way ended without its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The module was reset, its key cycled or it powered on again.
    Restart,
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
            ScanError::Ended(EndReason::Detached) => f.write_str("the DCL link was detached during the request"),
        }
    }
}

impl std::error::Error for ScanError {}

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
    /// A job that ended as it started.
    Ready(Result<ScanResult, ScanError>),
}

/// Most an SCP request listens for its answer (`scp_request`'s bound).
pub const SCAN_MAX_WAIT_S: f64 = SCP_MAX_WAIT_S;

impl Session {
    /// The links this strategy has, each with what it offers.
    // Gate: CONSUMERS[dcl] "session scan_links".
    // Gate: CONSUMERS[self_test] "session scan_links".
    pub fn scan_links(&self) -> Vec<LinkOffer> {
        let Some(l) = self.loaded.as_ref() else { return Vec::new() };
        let all = |raw: Result<(), ScanRefusal>| vec![(ScanOp::Connect, Ok(())), (ScanOp::Disconnect, Ok(())), (ScanOp::Raw, raw)];
        let mut v = Vec::new();
        if l.image.has(Capability::Dcl) {
            v.push(LinkOffer { kind: LinkKind::Dcl, ops: all(Ok(())) });
        }
        if self.scp().is_some() {
            v.push(LinkOffer { kind: LinkKind::Scp, ops: all(Ok(())) });
        }
        if l.image.has(Capability::SelfTest) {
            v.push(LinkOffer { kind: LinkKind::SelfTest, ops: all(Err(ScanRefusal::FlashCodesOnly)) });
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

    /// Attaches the DCL link: the CART fitted and the module powered on again with it. Returns
    /// whether the self-test line was opened (the profile's `sti`, unless the user set that
    /// input).
    // Gate: CONSUMERS[dcl] "session dcl_attach".
    pub(super) fn link_attach(&mut self) -> Result<bool, AttachError> {
        let p = self.img().profile().and_then(|p| p.dcl.clone()).expect("the caller checked the capability");
        if !self.st().power.module_on() {
            return Err(AttachError::Unpowered);
        }
        if self.st().link.is_some() {
            return Err(AttachError::Attached);
        }
        // The CART's page is the machine's: 0x0900 on an 8061, the companion window on an 8065.
        let want = if self.st().cpu.bus.x65.is_some() { 0x0F00 } else { 0x0900 };
        if p.page != want {
            return Err(AttachError::Page { profile: p.page, machine: want });
        }
        // On an 8065 the CART answers through the companion window, which a ledger's map may drop.
        let companion = self.st().cpu.bus.x65.as_deref().is_none_or(|x| x.windows().at(p.page).is_some_and(|w| w.kind == crate::bus65::WindowKind::Companion));
        if !companion {
            return Err(AttachError::NoCompanion(p.page));
        }
        self.st_mut().link = Some(DclLink { page: p.page, row_limit: p.row_limit, client: Dcl::new(), task: None, done: None });
        // The self-test line open from power-on (the profile's `sti`), unless the user set that
        // input: command 25 stands in for the line, and a line the strategy reads as a request
        // starts the self-test by itself. FACT (`resolved/verify.md` §1.1, §2): CBAZA reads A/D
        // channel 11 below 559 counts as a request, and the model's power-on value is 512.
        let st = self.st_mut();
        let opened = match p.sti {
            Some((DclSti::Ad { channel, open, .. }, _)) if st.inputs.ad_set >> channel & 1 == 0 => {
                st.inputs.ad[channel as usize] = open;
                true
            }
            Some((DclSti::Hsi { pin, active_low }, _)) if !st.inputs.hsi_set => {
                st.inputs.hsi = if active_low { st.inputs.hsi | 1 << pin } else { st.inputs.hsi & !(1 << pin) };
                true
            }
            _ => false,
        };
        // The strategy sets the CART up only at start-up (X1L 2152, ZA0 216a: CCR 0x98), so the
        // module is powered on again with the CART fitted.
        self.reset().expect("the image reset once at load");
        Ok(opened)
    }

    /// Starts a job. Refusals come back at once; what the job gives, from [`Session::scan_state`].
    // Gate: CONSUMERS[dcl] "session scan_start".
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
                if k == LinkKind::Dcl && self.st().link.is_some() {
                    let st = self.st_mut();
                    st.link = None;
                    st.cpu.bus.detach_cart();
                }
                self.scan.link = None;
                self.scan.job = Some(Job::Ready(Ok(ScanResult::Disconnected)));
            }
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
        let restarts = self.restarts;
        let st = self.st_mut();
        let l = st.link.as_mut().expect("attached");
        if let Some(r) = l.start(&mut st.cpu, req) {
            l.done = Some(r);
        }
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
                self.scan.job = Some(Job::Scp { since, c_since, wait, restarts: self.restarts });
                Ok(())
            }
            (k, _) => Err(ScanError::NotForLink(k)),
        }
    }

    /// Ends the job under way with no result (the DCL host drops the plans it had queued).
    fn scan_stop(&mut self) {
        if let Some(Job::Dcl { .. }) = self.scan.job {
            if let Some(l) = self.loaded.as_mut().and_then(|l| l.state.link.as_mut()) {
                if l.task.take().is_some() {
                    l.client.host.drop_plans();
                }
                l.done = None;
            }
        }
        self.scan.job = None;
    }

    fn since_s(&self, since: u64) -> f64 {
        let st = self.st();
        st.cpu.states.saturating_sub(since) as f64 / st.cpu.states_per_second() as f64
    }

    /// Where the job is: read from the machine, so a front end can ask after any slice of
    /// running.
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
                    if self.restarts != restarts {
                        return ScanState::Failed(ScanError::Ended(EndReason::Restart));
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
            &Job::Scp { since, c_since, wait, restarts } => {
                if self.restarts != restarts {
                    return ScanState::Failed(ScanError::Ended(EndReason::Restart));
                }
                if self.st().cpu.states < since + wait {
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
