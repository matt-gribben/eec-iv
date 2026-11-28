//! A scan tool's reader on the SCP bus (scan-tool plan §3.1, SC3-SC4): requests sent one at a
//! time from the tester node, answers taken as SAE J1979 says a tool takes them, polled after
//! every slot of the session's run so a job advanced in slices of any size reads what one
//! advanced at once reads.
//!
//! J1979 APR2002 (FACT for the standard; `research/06-diagnostics/scan-tool-links.md` §2): a
//! functional request goes to function 0x6A from the tester 0xF1 and is answered on 0x6B
//! (Table 11, PDF 13); an answer starts within P2 = 100 ms of the request or of the previous
//! answer, and a tool that does not know how many answers come waits P2 after each (Table 4 and
//! §4.1.3.2, PDF 6-7); a request a module does not support gets no answer on J1850 (§4.1.4.1).
//! Supported PIDs come from the maps at PID 00, 20, 40 ... (Table A1, PDF 60).

use crate::obd::supported;
use crate::scp::{Controller, Request, RequestError, Sent, Target, TESTER};
use std::collections::BTreeMap;

/// J1979's functional request target and answer function on J1850 (Table 11, PDF 13).
pub const J1979_REQUEST: u8 = 0x6A;
pub const J1979_RESPONSE: u8 = 0x6B;
/// P2 on J1850, seconds (Table 4, PDF 6).
pub const P2_S: f64 = 0.1;
/// Longest a request may wait for the bus before the tool gives it up, seconds.
pub const DELIVERY_S: f64 = 1.0;
/// Most answer frames one request collects (a code list is one frame per three codes).
pub const MAX_ANSWERS: usize = 32;
/// Most PIDs a live list reads.
pub const MAX_LIVE_PIDS: usize = 64;

/// A functional J1979 request with `data`.
pub fn obd_request(data: &[u8]) -> Request {
    Request { listen: vec![J1979_RESPONSE], ..Request::new(Target::Functional(J1979_REQUEST), data) }
}

/// A supported-PID map request: mode 02 names the freeze frame, frame 00, the one J1979
/// mandates (§5.2.1, PDF 17).
fn map_request(mode: u8, map: u8) -> Vec<u8> {
    if mode == 2 { vec![mode, map, 0x00] } else { vec![mode, map] }
}

/// What a request's answers are.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Expect {
    /// One answer whose data starts with these bytes (mode + 0x40, and the PID); P2 with none.
    One(Vec<u8>),
    /// Every answer until P2 passes with none.
    Many,
    /// Every answer within this many states of the request.
    For(u64),
}

/// The reader's plan.
#[derive(Clone, Debug, PartialEq)]
pub enum ScpPlan {
    /// The supported-PID maps from PID 00 (of `mode`: 1 current data, 2 freeze frame), then each
    /// PID of `pids` the module offers (all it offers when empty), once or round and round.
    Live { mode: u8, pids: Vec<u8>, repeat: bool },
    /// Mode 03 (stored), 07 (pending) or any list mode: every answer frame.
    List { mode: u8 },
    /// Mode 04: the one answer `44`.
    Clear,
    /// A request as the user wrote it, listened to for `wait` states.
    Raw { request: Request, wait: u64 },
}

/// Where the reader is.
#[derive(Clone, Debug)]
enum Phase {
    /// The request is waiting for the bus (the chip's count when it was queued).
    Queued { since: u64, heard: u64 },
    /// The request was on the bus at chip count `at`; `next` is the strategy's next frame to
    /// look at (its number among all it has sent); the last answer came at `last`.
    Listening { at: u64, next: u64, last: u64 },
}

/// A PID's last answer: its data bytes (after mode and PID) and the chip count it came at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PidAnswer {
    pub data: Vec<u8>,
    pub at: u64,
}

/// The SCP reader: one request at a time, as a tool does.
#[derive(Clone, Debug)]
pub struct ScpReader {
    plan: ScpPlan,
    sps: u64,
    /// The request under way and what it expects.
    request: Request,
    expect: Expect,
    phase: Phase,
    answers: Vec<Sent>,
    /// Live: the map being read (0x00, 0x20 ...), the PIDs offered, the PIDs to read and the
    /// next, the last answer of each, PIDs that went unanswered, passes completed.
    map: Option<u8>,
    pub offered: Vec<u8>,
    to_read: Vec<u8>,
    next: usize,
    pub latest: BTreeMap<u8, PidAnswer>,
    pub unanswered: Vec<u8>,
    pub passes: u64,
    finished: Option<Result<ScpDone, ScpFail>>,
}

/// What a finished plan gave.
#[derive(Clone, Debug, PartialEq)]
pub enum ScpDone {
    /// Live (once): the PIDs read.
    Live,
    /// The answer frames, oldest first.
    Frames { delivered: bool, answers: Vec<Sent> },
}

/// Why a plan stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScpFail {
    Request(RequestError),
    /// The request did not get onto the bus within [`DELIVERY_S`].
    NotDelivered,
    /// No supported-PID map came (the module does not answer the mode).
    NoMap,
}

impl ScpReader {
    /// Starts `plan` on `c`: its first request queued. `sps`: the machine's states a second.
    pub fn start(plan: ScpPlan, c: &mut Controller, sps: u64) -> Result<ScpReader, ScpFail> {
        let (request, expect, map) = match &plan {
            ScpPlan::Live { mode, .. } => (obd_request(&map_request(*mode, 0x00)), Expect::One(vec![mode + 0x40, 0x00]), Some(0x00)),
            ScpPlan::List { mode } => (obd_request(&[*mode]), Expect::Many, None),
            ScpPlan::Clear => (obd_request(&[0x04]), Expect::One(vec![0x44]), None),
            ScpPlan::Raw { request, wait } => (request.clone(), Expect::For(*wait), None),
        };
        let mut r = ScpReader {
            plan,
            sps,
            request: request.clone(),
            expect,
            phase: Phase::Queued { since: 0, heard: 0 },
            answers: Vec::new(),
            map,
            offered: Vec::new(),
            to_read: Vec::new(),
            next: 0,
            latest: BTreeMap::new(),
            unanswered: Vec::new(),
            passes: 0,
            finished: None,
        };
        r.send(c, request, r.expect.clone())?;
        Ok(r)
    }

    fn send(&mut self, c: &mut Controller, request: Request, expect: Expect) -> Result<(), ScpFail> {
        c.request(&request).map_err(ScpFail::Request)?;
        self.request = request;
        self.expect = expect;
        self.answers.clear();
        self.phase = Phase::Queued { since: c.now(), heard: c.heard_count };
        Ok(())
    }

    pub fn finished(&self) -> Option<&Result<ScpDone, ScpFail>> {
        self.finished.as_ref()
    }

    fn p2(&self) -> u64 {
        (P2_S * self.sps as f64).round() as u64
    }

    /// After a slot: follows the request under way, and starts the next when it is answered.
    pub fn poll(&mut self, c: &mut Controller) {
        if self.finished.is_some() {
            return;
        }
        let now = c.now();
        match self.phase {
            Phase::Queued { since, heard } => {
                if c.heard_count > heard && c.waiting() == 0 {
                    let at = c.heard.back().map_or(now, |h| h.at);
                    let next = c.heard.back().map_or(c.frames, |h| h.frames);
                    self.phase = Phase::Listening { at, next, last: at };
                    self.take_answers(c);
                } else if now.saturating_sub(since) as f64 > DELIVERY_S * self.sps as f64 {
                    self.finished = Some(Err(ScpFail::NotDelivered));
                }
            }
            Phase::Listening { .. } => self.take_answers(c),
        }
        let Phase::Listening { at, last, .. } = self.phase else { return };
        let done = match &self.expect {
            Expect::One(head) => self.answers.iter().any(|s| s.data().starts_with(head)) || now.saturating_sub(last) > self.p2(),
            Expect::Many => now.saturating_sub(last) > self.p2(),
            Expect::For(w) => now.saturating_sub(at) >= *w,
        };
        if done {
            self.answered(c);
        }
    }

    /// The strategy's frames to the tester since the request, kept in order.
    fn take_answers(&mut self, c: &Controller) {
        let Phase::Listening { ref mut next, ref mut last, .. } = self.phase else { return };
        if c.frames <= *next {
            return;
        }
        let first = c.frames - c.log.len() as u64;
        for (i, s) in c.log.iter().enumerate() {
            if first + (i as u64) < *next || s.by.as_deref() != Some(TESTER) {
                continue;
            }
            *last = s.at;
            if self.answers.len() < MAX_ANSWERS {
                self.answers.push(s.clone());
            }
        }
        *next = c.frames;
    }

    /// The request under way is answered (or P2 passed): record it and send the next.
    fn answered(&mut self, c: &mut Controller) {
        let answers = std::mem::take(&mut self.answers);
        let ScpPlan::Live { mode, pids, repeat } = self.plan.clone() else {
            let delivered = matches!(self.phase, Phase::Listening { .. });
            self.finished = Some(Ok(ScpDone::Frames { delivered, answers }));
            return;
        };
        let head = mode + 0x40;
        // Mode 02 answers carry the frame number after the PID (J1979 Table 29, PDF 17).
        let skip = if mode == 2 { 3 } else { 2 };
        if let Some(map) = self.map {
            let a = answers.iter().find(|s| s.data().len() >= skip + 4 && s.data()[0] == head && s.data()[1] == map);
            let Some(a) = a else {
                if map == 0 {
                    self.finished = Some(Err(ScpFail::NoMap));
                    return;
                }
                return self.begin_pids(c, mode, &pids, repeat);
            };
            let bytes = &a.data()[skip..skip + 4];
            self.offered.extend(supported(map + 1, bytes).into_iter().filter(|p| p % 0x20 != 0));
            if bytes[3] & 1 == 1 && map < 0xE0 {
                self.map = Some(map + 0x20);
                let next = obd_request(&map_request(mode, map + 0x20));
                if let Err(e) = self.send(c, next, Expect::One(vec![head, map + 0x20])) {
                    self.finished = Some(Err(e));
                }
                return;
            }
            return self.begin_pids(c, mode, &pids, repeat);
        }
        let pid = self.to_read[self.next];
        match answers.iter().find(|s| s.data().len() > skip && s.data()[0] == head && s.data()[1] == pid) {
            Some(a) => {
                self.latest.insert(pid, PidAnswer { data: a.data()[skip..].to_vec(), at: a.at });
                self.unanswered.retain(|&p| p != pid);
            }
            None if !self.unanswered.contains(&pid) => self.unanswered.push(pid),
            None => {}
        }
        self.next += 1;
        if self.next >= self.to_read.len() {
            self.passes += 1;
            if !repeat {
                self.finished = Some(Ok(ScpDone::Live));
                return;
            }
            self.next = 0;
        }
        self.read_next(c, mode);
    }

    fn begin_pids(&mut self, c: &mut Controller, mode: u8, pids: &[u8], repeat: bool) {
        self.map = None;
        self.to_read = if pids.is_empty() { self.offered.clone() } else { pids.iter().copied().filter(|p| self.offered.contains(p)).collect() };
        self.to_read.truncate(MAX_LIVE_PIDS);
        if self.to_read.is_empty() {
            self.passes += 1;
            if !repeat {
                self.finished = Some(Ok(ScpDone::Live));
            }
            return;
        }
        self.next = 0;
        self.read_next(c, mode);
    }

    fn read_next(&mut self, c: &mut Controller, mode: u8) {
        let pid = self.to_read[self.next];
        // Mode 02 names the freeze frame: frame 00, the one J1979 mandates (§5.2.1, PDF 17).
        let data = if mode == 2 { vec![mode, pid, 0x00] } else { vec![mode, pid] };
        if let Err(e) = self.send(c, obd_request(&data), Expect::One(vec![mode + 0x40, pid])) {
            self.finished = Some(Err(e));
        }
    }
}
