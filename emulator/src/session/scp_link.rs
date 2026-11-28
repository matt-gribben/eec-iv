//! A tester on the machine's SCP bus (`[machine.scp]`, [`crate::scp`]): the `scp_request` and
//! `scp_frames` commands, and the routine steps `scan` and `expect scan` through
//! [`RoutineHost`]. The tester is a node on the bus like any other module: its request takes the
//! bus, meets the bus controller's filters as the strategy set them, and the strategy's own
//! code answers. Nothing here knows a strategy, an address or a mode: the request names them.

use super::*;
use crate::scp::{Controller, Exchange, Request, Sent, Target};

/// How long `scp_request` runs the machine for the answer where the request gives no `wait_s`,
/// and the most it may.
pub const SCP_DEFAULT_WAIT_S: f64 = 0.5;
pub const SCP_MAX_WAIT_S: f64 = 60.0;

fn bytes_value(bytes: &[u8]) -> Value {
    byte_list(bytes)
}

fn with_crc(wire: &[u8]) -> Vec<u8> {
    let mut w = wire.to_vec();
    w.push(crate::scp::crc(wire));
    w
}

impl Session {
    pub(super) fn scp(&self) -> Option<&Controller> {
        self.cpu()?.bus.x65.as_deref()?.scp.as_deref()
    }

    /// Sends `request` from a tester on the bus (it stays on the bus afterwards, as a tool left
    /// plugged in; a load takes it off). The machine does not run.
    pub fn scp_send(&mut self, request: &Request) -> Result<(), SessionError> {
        let c = self.loaded.as_mut().and_then(|l| l.state.cpu.bus.x65.as_deref_mut()).and_then(|x| x.scp.as_deref_mut()).ok_or(SessionError::NoScp)?;
        c.request(request).map_err(SessionError::Scp)
    }

    /// The tester's last request and the strategy's frames it has acknowledged since.
    pub fn scp_exchange(&self) -> Option<Exchange> {
        self.scp()?.exchange()
    }

    /// Emulated seconds (the session's clock) at the bus controller's state count `at`.
    fn scp_time(&self, c: &Controller, at: u64) -> f64 {
        let sps = self.st().cpu.states_per_second() as f64;
        self.now_s() - c.now().saturating_sub(at) as f64 / sps
    }

    fn sent_value(&self, c: &Controller, s: &Sent) -> Vec<(&'static str, Value)> {
        vec![
            ("time_s", self.scp_time(c, s.at).into()),
            ("wire", bytes_value(&s.wire())),
            ("target", u64::from(s.bytes.get(1).copied().unwrap_or(0)).into()),
            ("source", u64::from(s.source).into()),
            ("data", bytes_value(s.data())),
            ("acknowledged_by", s.by.clone().into()),
            ("in_frame", bytes_value(&s.reply)),
        ]
    }

    /// The `scp_request` command: the request sent, the machine run for `wait_s`, and what the
    /// strategy sent the tester in that time.
    pub(super) fn scp_request(&mut self, request: &Request, wait_s: Option<f64>) -> Result<Value, SessionError> {
        let wait = wait_s.unwrap_or(SCP_DEFAULT_WAIT_S);
        if !(wait.is_finite() && wait > 0.0 && wait <= SCP_MAX_WAIT_S) {
            return Err(SessionError::ScpWait);
        }
        let wire = request.wire().map_err(SessionError::Scp)?;
        self.scp_send(request)?;
        self.advance_seconds(wait);
        let c = self.scp().ok_or(SessionError::NoScp)?;
        let sps = self.st().cpu.states_per_second() as f64;
        let e = c.exchange().unwrap_or(Exchange { request: None, responses: Vec::new(), others: 0 });
        let heard = e.request.as_ref();
        let request_value = map_vec(vec![
            ("wire", bytes_value(&with_crc(&wire))),
            // False while the frame still waits (an unpowered module's bus does not run).
            ("delivered", heard.is_some().into()),
            // The index the controller queued it under; null when its filters did not pass it.
            ("match", heard.and_then(|h| h.index).map(u64::from).into()),
            ("time_s", heard.map(|h| self.scp_time(c, h.at)).into()),
        ]);
        let responses = e
            .responses
            .iter()
            .map(|s| {
                let mut v = vec![("after_ms", (s.at.saturating_sub(heard.map_or(s.at, |h| h.at)) as f64 * 1000.0 / sps).into())];
                v.extend(self.sent_value(c, s));
                map_vec(v)
            })
            .collect();
        Ok(map([("request", request_value), ("responses", Value::List(responses)), ("other_frames", e.others.into()), ("time_s", self.now_s().into())]))
    }

    /// The `scp_frames` query: the last frames on the bus as a monitor on it would list them,
    /// the strategy's (`sent`) and other nodes' (`heard`), with the controller's counts.
    pub(super) fn scp_frames(&self, last: Option<usize>) -> Result<Value, SessionError> {
        let c = self.scp().ok_or(SessionError::NoScp)?;
        let n = last.unwrap_or(usize::MAX);
        let sent: Vec<Value> = c.log.iter().skip(c.log.len().saturating_sub(n)).map(|s| map_vec(self.sent_value(c, s))).collect();
        let heard: Vec<Value> = c
            .heard
            .iter()
            .skip(c.heard.len().saturating_sub(n))
            .map(|h| map([("time_s", self.scp_time(c, h.at).into()), ("wire", bytes_value(&with_crc(&h.wire))), ("match", h.index.map(u64::from).into())]))
            .collect();
        Ok(map([
            ("sent", Value::List(sent)),
            ("heard", Value::List(heard)),
            ("frames", c.frames.into()),
            ("acknowledged", c.answered.into()),
            ("resets", c.resets.into()),
            ("refused", c.refused.into()),
            ("nodes", Value::List(c.nodes().iter().map(|n| n.name.clone().into()).collect())),
            ("waiting", c.waiting().into()),
        ]))
    }
}

/// The request of an `scp_request` as the protocol writes it.
pub(super) fn request_fields(r: &Request, wait_s: Option<f64>, put: &mut dyn FnMut(&str, Value)) {
    match r.target {
        Target::Functional(t) => put("functional", t.into()),
        Target::Physical(t) => put("physical", t.into()),
    }
    if let Some(k) = r.kind {
        put("type", k.into());
    }
    put("source", r.source.into());
    if !r.listen.is_empty() {
        put("listen", byte_list(&r.listen));
    }
    put("data", byte_list(&r.data));
    if let Some(s) = wait_s {
        put("wait_s", Value::Num(s));
    }
}
