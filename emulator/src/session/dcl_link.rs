//! The DCL link commands: the CART, the host at the other end of its wire, and the blocks
//! they exchange (`docs/plans/dcl.md`).

use super::*;

// ------------------------------------------------------------------------------ the DCL link

/// Longest raw UART message `dcl_send` sends, bytes.
pub const MAX_DCL_BYTES: usize = 64;
/// Longest `dcl_send` listening time, emulated seconds.
pub const MAX_DCL_LISTEN_S: f64 = 5.0;
/// Most blocks one `dcl_send` sends.
pub const MAX_DCL_BLOCKS: u8 = 8;
/// Most blocks `dcl_koeo` sends; its defaults for KOEO and for KOER. FACT (`resolved/koer.md`
/// §3): X1L's KOER list comes 88.6 s after entry, about 640 blocks at 19200 with nibble 4.
pub const MAX_DCL_KOEO_BLOCKS: usize = 2000;
pub const DEFAULT_DCL_KOEO_BLOCKS: usize = 60;
pub const DEFAULT_DCL_KOER_BLOCKS: usize = 1000;
/// Most blocks `dcl_frames` returns.
pub const MAX_DCL_FRAMES: usize = 16;
/// Data rows of a `dcl_send` block: IW2 to IWE.
pub const MAX_DCL_ROW: usize = 13;

/// What a DCL command reports when the protocol did not go as asked after the machine ran:
/// `(outcome, message)`. Never an error, so the command stays in the log and a replay matches.
pub(super) fn dcl_outcome(e: &DclError) -> (&'static str, String) {
    let code = match e {
        DclError::Timeout(_) => "timeout",
        DclError::NoFrames => "no_frames",
        DclError::BaudNotChanged { .. } => "baud_not_changed",
        DclError::ModuleRestarted => "module_restarted",
        DclError::NotUartMode => "not_uart_mode",
        DclError::NoCart => "no_cart",
        DclError::RowTooWide { .. } => "row_too_wide",
        DclError::EmptyMap => "empty_map",
        DclError::Paused => "paused",
    };
    (code, e.to_string())
}

/// `outcome` and `message` fields: `"ok"` and null, or the outcome of `e` (for a paused link,
/// with the ways back the profile names and the module's state allows).
pub(super) fn outcome_fields(e: Option<&DclError>, p: &DclProfile, cpu: &Cpu) -> [(&'static str, Value); 2] {
    match e {
        None => [("outcome", "ok".into()), ("message", Value::Null)],
        Some(DclError::Paused) => [("outcome", "paused".into()), ("message", pause_text(p, cpu).into())],
        Some(e) => {
            let (o, m) = dcl_outcome(e);
            [("outcome", o.into()), ("message", m.into())]
        }
    }
}

/// What a self-test request (command 25, or the self-test line) starts now, from the strategy's
/// flags (`test_flags`, `engine_flags`): `Ok(true)` KOER, `Ok(false)` KOEO, or `Err` with why it
/// starts nothing (`by` names the request) and whether that is a test blocked until a power-on. `None` without the flags in the profile. FACT (X1L
/// `2329-2368`, ZA0 `2bd3-2c28`; `resolved/koer.md` §2): engine-flags bit 7 (stopped) set runs
/// KOEO; bits 7 and 2 (below the KOER speed) clear runs KOER; bit 2 alone runs nothing;
/// test-flags bit 4 (KOEO) or 3 (KOER) set blocks that test until a power-on. The strategy sets
/// them when a self-test ends or is aborted (X1L `3918-3927`, ZA0 `50db-50e7`), and ZA0 sets bit
/// 3 also when a check before KOER starts fails (`2bf6-2c10` → `2c2f`: vehicle speed above its
/// limit, or Re7 bit 7). The command and the line share one request bit (X1L Re7 bit 1, ZA0 Ree
/// bit 7), so the same rule holds for both.
pub(super) fn self_test_start(p: &DclProfile, cpu: &Cpu, by: &str) -> Option<Result<bool, (String, bool)>> {
    let (Some(tf), Some(ef)) = (p.test_flags, p.engine_flags) else { return None };
    let (t, e) = (cpu.bus.peek8(tf), cpu.bus.peek8(ef));
    let koer = if e & 0x80 != 0 {
        false
    } else if e & 0x04 != 0 {
        return Some(Err((format!("the engine is turning below the speed this strategy runs KOER at (engine flags 0x{ef:04X} = 0x{e:02X}: bit 7 clear, bit 2 set), so {by} starts no self-test"), false)));
    } else {
        true
    };
    let (bit, name) = if koer { (3, "KOER") } else { (4, "KOEO") };
    if t >> bit & 1 == 1 {
        let also = if koer { "; some strategies also set it when a check before KOER starts fails, ZA0 at 2c2f" } else { "" };
        let why = format!("{by} starts no self-test: test flags 0x{tf:04X} = 0x{t:02X}, bit {bit} set ({name} blocked until a power-on; the strategy sets it when a self-test ends or is aborted{also})");
        return Some(Err((why, true)));
    }
    Some(Ok(koer))
}

/// What a paused link needs (`pause` and `sti` of the profile; `resolved/commands.md` §5). The
/// self-test line brings the link back only through the self-test it starts: released while KOEO
/// or KOER runs, the strategy re-initialises (X1L `22e3-22f7`, `22fa-2300`, `390c`; ZA0
/// `2b87-2b9e`, `2ba1-2ba7`, `50ca`). So it is named only while a request would start one
/// ([`self_test_start`]); KOER starts only once its entry conditions hold (X1L `233d-2347`, ZA0
/// `2bde-2bf1`: R2a bit 2 and timers; in the model's runs, PIP at 1500 rpm from power-on, KOER
/// started 5.75-6 s after power-on),
/// so the line must be held until KOER runs. Otherwise, and after a KOEO or KOER has ended, only a
/// power-on.
pub(super) fn pause_text(p: &DclProfile, cpu: &Cpu) -> String {
    let ccr = cpu.bus.cart().map_or(0, |c| c.ccr());
    let head = format!("the module paused its CART (CCR 0x{ccr:02X}, bit 6) and serves no link until it re-initialises");
    let mut ways = Vec::new();
    let mut not_sti = None;
    for w in &p.pause {
        match w.as_str() {
            "power-on" => ways.push("a power-on (reset, or dcl_detach and dcl_attach)".to_string()),
            "sti" => {
                let Some((s, _)) = p.sti else { continue };
                match self_test_start(p, cpu, "the self-test line") {
                    None | Some(Ok(false)) => ways.push(format!("the self-test line requested and released ({})", sti_cycle(s))),
                    Some(Ok(true)) => ways.push(format!("the self-test line requested until KOER runs (test flags bit 5) and then released ({})", sti_cycle(s))),
                    Some(Err((why, _))) => not_sti = Some(why),
                }
            }
            _ => {}
        }
    }
    let mut text = if ways.is_empty() { head } else { format!("{head}: {}", ways.join(", or ")) };
    if let Some(why) = not_sti {
        text.push_str(&format!(" ({why})"));
    }
    text
}

/// Whether the session's inputs set the self-test line to a request (`sti` of the profile).
pub(super) fn sti_request(st: &State, p: &DclProfile) -> Option<bool> {
    let (s, _) = p.sti?;
    Some(match s {
        DclSti::Hsi { pin, active_low } => (st.inputs.hsi >> pin & 1 == 1) != active_low,
        DclSti::Ad { channel, request_below, .. } => st.inputs.ad[channel as usize] < request_below,
    })
}

/// How to request and release the self-test line with the session's inputs.
pub(super) fn sti_cycle(s: DclSti) -> String {
    match s {
        DclSti::Hsi { pin, active_low } => {
            let (on, off) = if active_low { ("low", "high") } else { ("high", "low") };
            format!("HSI{pin} {on}, then {off}: set_hsi")
        }
        DclSti::Ad { channel, request_below, .. } => format!("A/D channel {channel} below {request_below} counts, then above: set_ad"),
    }
}

pub(super) fn numberless_name(h: Numberless) -> &'static str {
    match h {
        Numberless::Hold => "hold",
        Numberless::Silent => "silent",
    }
}

/// The self-test line as the session's inputs set it: which input, its level, and whether the
/// strategy reads it as a request (`sti` of the profile).
pub(super) fn sti_value(st: &State, p: &DclProfile) -> Value {
    let Some((s, label)) = p.sti else { return Value::Null };
    match s {
        DclSti::Hsi { pin, active_low } => {
            let high = st.inputs.hsi >> pin & 1 == 1;
            map([
                ("input", format!("HSI{pin}").into()),
                ("level", if high { "high" } else { "low" }.into()),
                ("request", (high != active_low).into()),
                ("label", label.as_str().into()),
            ])
        }
        DclSti::Ad { channel, request_below, .. } => {
            let counts = st.inputs.ad[channel as usize];
            map([
                ("input", format!("A/D {channel}").into()),
                ("level", counts.into()),
                ("request", (counts < request_below).into()),
                ("label", label.as_str().into()),
            ])
        }
    }
}

/// The self-test flags (`test_flags`, `test_index` of the profile) as the module has them now.
pub(super) fn test_value(cpu: &Cpu, p: &DclProfile) -> Value {
    let Some(tf) = p.test_flags else { return Value::Null };
    let f = cpu.bus.peek8(tf);
    map([
        ("test_flags", f.into()),
        ("koeo_running", (f & 0x40 != 0).into()),
        ("koer_running", (f & 0x20 != 0).into()),
        ("koeo_blocked", (f & 0x10 != 0).into()),
        ("koer_blocked", (f & 0x08 != 0).into()),
        ("test_index", p.steps.map(|s| cpu.bus.peek8(s.index)).into()),
    ])
}

pub(super) fn map_vec(pairs: Vec<(&str, Value)>) -> Value {
    Value::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// `info.dcl`: the link as the model has it, or null when detached.
pub(super) fn link_value(st: &State) -> Value {
    let Some(l) = &st.link else { return Value::Null };
    let Some(c) = st.cpu.bus.cart() else { return Value::Null };
    let h = &l.client.host;
    map([
        ("page", hex(l.page)),
        ("mode", if c.uart_mode() { "uart" } else { "cart" }.into()),
        ("ccr", c.ccr().into()),
        ("baud", c.baud().into()),
        ("host_baud", c.host.baud.into()),
        ("blocks", h.blocks.back().map_or(0, |b| b.index + 1).into()),
        ("frames", h.frames_closed.into()),
        ("uart_bytes", h.uart_rx.len().into()),
    ])
}

pub(super) fn slot_value(s: &Slot) -> Value {
    let (from, w) = match *s {
        Slot::None => ("none", None),
        Slot::Ecu(w) => ("ecu", Some(w)),
        Slot::Host(w) => ("host", Some(w)),
        Slot::Silent => ("silent", None),
        Slot::Collided(w) => ("both", Some(w)),
    };
    map([("from", from.into()), ("word", w.into()), ("wire", w.map(dcl::wire_text).into()), ("parity", w.map(dcl::parity_ok).into())])
}

/// One block as JSON (`docs/plans/dcl.md` §5): its frames, slot by slot, and the status bytes of
/// frames 4-B with the RAM address each comes from (the profile's status table).
pub(super) fn block_value(b: &BlockRec, p: &DclProfile, cpu: &Cpu) -> Value {
    let frames = b
        .frames
        .iter()
        .map(|f| {
            map([
                ("frame", f.id.into()),
                ("baud", f.baud.into()),
                ("flr", f.flr.into()),
                ("tcr", f.tcr.into()),
                ("slots", Value::List(f.slots.iter().map(slot_value).collect())),
            ])
        })
        .collect();
    let st = b.status();
    let sources = (4..=0xBu8).map(|f| map([("frame", f.into()), ("addr", p.status_source(&cpu.bus, f).map_or(Value::Null, hex))])).collect();
    // The error word bit by bit, named by the profile (`[dcl.error_bits]`).
    let bits = st.error_word.map(|w| {
        Value::List(
            (0..16u8)
                .filter(|b| w >> b & 1 == 1)
                .map(|b| {
                    let e = p.error_bits.iter().find(|e| e.bit == b);
                    map([("bit", b.into()), ("name", e.map(|e| e.name.clone()).into()), ("label", e.map(|e| e.label.as_str()).into())])
                })
                .collect(),
        )
    });
    let locked = st.error_word.and_then(|w| p.exec_locked(w));
    let gated = st.error_word.and_then(|w| p.overrides_gated(w));
    map([
        ("index", b.index.into()),
        ("frames", Value::List(frames)),
        (
            "status",
            map([
                ("executing", st.executing.into()),
                ("received", st.received.into()),
                ("error_word", st.error_word.into()),
                ("error_bits", bits.into()),
                ("exec_locked", locked.into()),
                ("overrides_gated", gated.into()),
                ("dmr_base", st.dmr_base.into()),
                ("rom_200a", st.rom_200a.map_or(Value::Null, |r| Value::List(vec![r[0].into(), r[1].into()]))),
                ("sources", Value::List(sources)),
            ]),
        ),
    ])
}

pub(super) fn dtc_value(d: &dcl::Dtc) -> Value {
    map([("hex", d.to_string().into()), ("number", d.number().into())])
}

/// The self-test list in RAM, read through the profile: from `koeo_list` up to `koeo_end` (the
/// bound of the strategy's sending loop) or the first zero.
pub(super) fn ram_codes(cpu: &Cpu, l: crate::ledger::DclList) -> Vec<dcl::Dtc> {
    let step = if l.width == Width::Word { 2 } else { 1 };
    (l.at..l.end)
        .step_by(step)
        .map(|at| if l.width == Width::Word { cpu.bus.peek16(at) } else { cpu.bus.peek8(at) as u16 })
        .take_while(|&c| c != 0)
        .map(dcl::Dtc)
        .collect()
}

/// The data slots of the block that ran a command, decoded by what the profile says its reply
/// carries (`[dcl.commands]` `reply`): the code list, the map entries, or the data words.
pub(super) fn reply_value(b: &BlockRec, kind: Option<DclReply>) -> Value {
    let Some(kind) = kind else { return Value::Null };
    let words = || {
        b.data_words()
            .into_iter()
            .filter(|&(_, _, w)| dcl::parity_ok(w))
            .map(|(f, s, w)| map([("frame", f.into()), ("slot", s.into()), ("value", dcl::value12(w).into())]))
            .collect::<Vec<Value>>()
    };
    let body = match kind {
        DclReply::Codes => ("codes", Value::List(dcl::codes_in_list_order(b).iter().map(dtc_value).collect())),
        DclReply::Map => (
            "entries",
            Value::List(
                b.data_words()
                    .into_iter()
                    .filter(|&(_, _, w)| dcl::parity_ok(w))
                    .map(|(f, s, w)| map([("frame", f.into()), ("slot", s.into()), ("entry", (w as u8).into()), ("marker", ((dcl::value12(w) >> 8) as u8).into())]))
                    .collect(),
            ),
        ),
        DclReply::PidValues | DclReply::DmrBytes | DclReply::Mixed => ("values", Value::List(words())),
        DclReply::Status | DclReply::None => ("values", Value::List(Vec::new())),
    };
    map([("kind", kind.name().into()), body])
}

impl Session {
    /// The DCL profile for its callers, the `dcl_*` commands (each names its gate site), or the
    /// §6.4 refusal for `what`.
    pub(super) fn dcl_profile(&self, what: &str) -> Result<DclProfile, String> {
        let l = self.need(Capability::Dcl, what, "")?;
        Ok(l.profile.dcl.clone().expect("declared with the capability"))
    }

    /// The attached link's CART, or the refusal for `what`.
    pub(super) fn dcl_cart(&self, what: &str) -> Result<&crate::cart::Cart, String> {
        let st = self.st();
        match (&st.link, st.cpu.bus.cart()) {
            (Some(_), Some(c)) => Ok(c),
            _ => Err(format!("{what}: the DCL link is not attached (send dcl_attach first)")),
        }
    }

    /// The link must be in CART mode (after the handshake), and not paused.
    pub(super) fn dcl_cart_mode(&self, what: &str) -> Result<u32, String> {
        let p = &self.dcl_profile(what)?;
        let c = self.dcl_cart(what)?;
        check(!c.uart_mode(), || format!("{what}: the link is in UART mode (send dcl_handshake first)"))?;
        check(!dcl::is_paused(c), || format!("{what}: {}", pause_text(p, &self.st().cpu)))?;
        Ok(c.baud())
    }

    /// Runs `f` with the link's client over the session's machine ([`Stepper`]), then harvests
    /// the outputs. The caller has checked that the link is attached.
    pub(super) fn with_dcl<T>(&mut self, f: impl FnOnce(&mut Dcl, &mut Stepper) -> T) -> T {
        let Loaded { image, state: st } = self.loaded_mut();
        let sto_line = image.sto_line();
        let profile = image.phase_profile.as_ref().ok();
        let mut link = st.link.take().expect("checked by the caller");
        let r = {
            let mut m = Stepper { st: &mut *st, profile, sto_line, since_harvest: 0 };
            f(&mut link.client, &mut m)
        };
        harvest(st, sto_line);
        st.link = Some(link);
        r
    }

    /// DCL commands run the machine (or power it on again), so they are refused while the module
    /// is unpowered (build plan D10). `dcl_detach` and `dcl_frames` run nothing.
    pub(super) fn dcl_powered(&self, what: &str) -> Result<(), String> {
        check(self.st().power.module_on(), || format!("{what}: the ECU is unpowered"))
    }

    /// The machine's state count, to tell whether a failed DCL step ran it.
    pub(super) fn states_now(&self) -> u64 {
        self.st().cpu.states
    }

    // Gate: CONSUMERS[dcl] "session dcl_attach".
    pub(super) fn dcl_attach(&mut self) -> Response {
        let p = &self.dcl_profile("dcl_attach")?;
        self.dcl_powered("dcl_attach")?;
        check(self.st().link.is_none(), || "dcl_attach: the DCL link is already attached".into())?;
        // The CART's page is the machine's: 0x0900 on an 8061, the companion window on an 8065.
        let want = if self.st().cpu.bus.x65.is_some() { 0x0F00 } else { 0x0900 };
        check(p.page == want, || format!("dcl_attach: the profile's CART page 0x{:04X} is not this machine's (0x{want:04X})", p.page))?;
        // On an 8065 the CART answers through the companion window, which a ledger's map may drop.
        let companion = self.st().cpu.bus.x65.as_deref().is_none_or(|x| x.windows().at(p.page).is_some_and(|w| w.kind == crate::bus65::WindowKind::Companion));
        check(companion, || format!("dcl_attach: this machine's window map has no companion window at 0x{:04X}", p.page))?;
        self.st_mut().link = Some(DclLink { page: p.page, row_limit: p.row_limit, client: Dcl::new() });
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
        self.reset()?;
        let sti = match sti_value(self.st(), p) {
            Value::Map(mut m) => {
                m.push(("opened".into(), opened.into()));
                Value::Map(m)
            }
            v => v,
        };
        Ok(map([("link", link_value(self.st())), ("sti", sti), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_detach".
    pub(super) fn dcl_detach(&mut self) -> Response {
        self.dcl_profile("dcl_detach")?;
        self.dcl_cart("dcl_detach")?;
        let st = self.st_mut();
        st.link = None;
        st.cpu.bus.detach_cart();
        Ok(map([("link", Value::Null), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_handshake".
    pub(super) fn dcl_handshake(&mut self) -> Response {
        let p = &self.dcl_profile("dcl_handshake")?;
        self.dcl_powered("dcl_handshake")?;
        let c = self.dcl_cart("dcl_handshake")?;
        // CART mode with a CCR the strategy wrote (not the hardware-reset 0x00, which start-up
        // replaces with UART mode within milliseconds): the module takes no UART message now
        // (the model drops UART characters in CART mode; Go CART is a UART-phase message).
        check(!dcl::is_paused(c), || format!("dcl_handshake: {}", pause_text(p, &self.st().cpu)))?;
        check(c.uart_mode() || c.ccr() == 0, || format!("dcl_handshake: the link is in CART mode at {} baud; the handshake is a UART-phase exchange", c.baud()))?;
        let (echo, baud, err) = self.with_dcl(|d, m| {
            let echo = match d.echo_module_id(m) {
                Ok(b) => b,
                Err(e) => return (None, None, Some(e)),
            };
            match d.go_cart(m) {
                Ok(b) => {
                    // The design's row size, from the profile (go_cart guesses it from the rate).
                    d.row_limit = p.row_limit;
                    (Some(echo), Some(b), None)
                }
                Err(e) => (Some(echo), None, Some(e)),
            }
        });
        let [o, msg] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        let (o, msg) = match (baud, err.as_ref()) {
            (Some(b), None) if b != p.cart_baud => (("outcome", "unexpected_rate".into()), ("message", format!("the frames came at {b} baud, not the profile's {}", p.cart_baud).into())),
            _ => (o, msg),
        };
        Ok(map_vec(vec![
            o,
            msg,
            ("echo", echo.into()),
            ("baud", baud.into()),
            ("design_baud", p.cart_baud.into()),
            ("link", link_value(self.st())),
            ("time_s", self.now_s().into()),
        ]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_send".
    pub(super) fn dcl_send(&mut self, msg: DclMessage) -> Response {
        let p = &self.dcl_profile("dcl_send")?;
        self.dcl_powered("dcl_send")?;
        let c = self.dcl_cart("dcl_send")?;
        match msg {
            DclMessage::Uart { bytes, listen_s } => {
                check(!dcl::is_paused(c), || format!("dcl_send: {}", pause_text(p, &self.st().cpu)))?;
                check(c.uart_mode(), || "dcl_send: bytes go out in UART mode, and the link is in CART mode (send words)".into())?;
                check(!bytes.is_empty() && bytes.len() <= MAX_DCL_BYTES, || format!("dcl_send: 1 to {MAX_DCL_BYTES} bytes"))?;
                check(listen_s.is_finite() && (0.0..=MAX_DCL_LISTEN_S).contains(&listen_s), || format!("dcl_send: listen_s must be 0 to {MAX_DCL_LISTEN_S}"))?;
                let sps = self.st().cpu.states_per_second();
                let (reply, err) = self.with_dcl(|d, m| {
                    let seen = d.host.uart_rx.len();
                    if let Err(e) = d.send_uart(m, &bytes) {
                        return (Vec::new(), Some(e));
                    }
                    d.run_for(m, (listen_s * sps as f64) as u64);
                    (d.host.uart_rx[seen..].to_vec(), None)
                });
                let reply = reply.iter().map(|&(at, b)| map([("time_s", (at as f64 / sps as f64).into()), ("byte", b.into())])).collect();
                let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
                Ok(map_vec(vec![o, m, ("mode", "uart".into()), ("sent", bytes.len().into()), ("reply", Value::List(reply)), ("time_s", self.now_s().into())]))
            }
            DclMessage::Block { words, rows, blocks } => {
                check(!c.uart_mode(), || "dcl_send: words go out in CART mode, and the link is in UART mode (send bytes, or dcl_handshake first)".into())?;
                check(!dcl::is_paused(c), || format!("dcl_send: {}", pause_text(p, &self.st().cpu)))?;
                check((1..=MAX_DCL_BLOCKS).contains(&blocks), || format!("dcl_send: blocks must be 1 to {MAX_DCL_BLOCKS}"))?;
                check(rows.iter().all(|r| r.len() <= MAX_DCL_ROW), || format!("dcl_send: a row holds at most {MAX_DCL_ROW} words (IW2 to IWE)"))?;
                let all = words.iter().flatten().chain(rows.iter().flatten().flatten());
                check(all.clone().all(|&w| w <= 0x0FFF), || "dcl_send: words are 12-bit values, 0 to 4095 (the host adds the parity nibble)".into())?;
                let plan = Plan { iw1: words.map(|w| w.map(dcl::with_parity)), rows: rows.iter().map(|r| r.iter().map(|w| w.map(dcl::with_parity)).collect()).collect() };
                let before = self.states_now();
                let r = self.with_dcl(|d, m| d.run_blocks(m, vec![plan; blocks as usize]));
                let (list, err) = match r {
                    Ok(b) => (b, None),
                    Err(e) if self.states_now() == before => return Err(format!("dcl_send: {e}")),
                    Err(e) => (Vec::new(), Some(e)),
                };
                let cpu = &self.st().cpu;
                let [o, m] = outcome_fields(err.as_ref(), p, cpu);
                Ok(map_vec(vec![o, m, ("mode", "cart".into()), ("blocks", Value::List(list.iter().map(|b| block_value(b, p, cpu)).collect())), ("time_s", self.now_s().into())]))
            }
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_command".
    pub(super) fn dcl_command(&mut self, code: u8, nibble: u8, param: u16) -> Response {
        let p = &self.dcl_profile("dcl_command")?;
        self.dcl_powered("dcl_command")?;
        self.dcl_cart_mode("dcl_command")?;
        check(nibble <= 0xF && param <= 0x0FFF, || "dcl_command: nibble is 0-15 and param 0-4095".into())?;
        check(code != dcl::cmd::SET_BAUD.code, || "dcl_command: command 0x81 changes the rate; use dcl_baud".into())?;
        let handler = p
            .command_handler(&self.st().cpu.bus, code)
            .ok_or_else(|| format!("dcl_command: command 0x{code:02X} is not in this strategy's command table (0x{:04X})", p.command_table))?;
        let info = p.command(code).map_or(Value::Null, |c| {
            map([("meaning", c.meaning.clone().into()), ("args", c.args.clone().into()), ("reply", c.reply.name().into()), ("label", c.label.as_str().into())])
        });
        let before = self.states_now();
        let r = self.with_dcl(|d, m| d.command(m, Token::new(code, nibble), param));
        let st = self.st();
        let cpu = &st.cpu;
        // Command 25: the self-test flags after it, and what the module does once 25 stops.
        let self_test = if code == dcl::cmd::SELF_TEST.code {
            let running = p.test_flags.map(|tf| cpu.bus.peek8(tf) & 0x60 != 0);
            let release = match (running, sti_request(st, p), p.koeo_release) {
                (Some(false), _, _) => "not_started",
                (Some(true), Some(true), Some(_)) => "held",
                (Some(true), _, Some(DclRelease::Restart)) => "restart",
                (Some(true), _, Some(DclRelease::None)) => "none",
                _ => "unknown",
            };
            match test_value(cpu, p) {
                Value::Map(mut m) => {
                    m.push(("release".into(), release.into()));
                    Value::Map(m)
                }
                v => v,
            }
        } else {
            Value::Null
        };
        match r {
            Ok(reply) => Ok(map_vec(vec![
                ("outcome", "ok".into()),
                ("message", Value::Null),
                ("handler", hex(handler)),
                ("command", info),
                ("received_echo", reply.received_echo().into()),
                ("executing_echo", reply.executing_echo().into()),
                ("reply", reply_value(&reply.run, p.command(code).map(|c| c.reply))),
                ("self_test", self_test),
                ("blocks", Value::List(vec![block_value(&reply.sent, p, cpu), block_value(&reply.run, p, cpu)])),
                ("time_s", self.now_s().into()),
            ])),
            Err(e) if self.states_now() == before => Err(format!("dcl_command: {e}")),
            Err(e) => {
                let [o, m] = outcome_fields(Some(&e), p, &self.st().cpu);
                Ok(map_vec(vec![
                    o,
                    m,
                    ("handler", hex(handler)),
                    ("command", info),
                    ("received_echo", Value::Null),
                    ("executing_echo", Value::Null),
                    ("reply", Value::Null),
                    ("self_test", self_test),
                    ("blocks", Value::List(Vec::new())),
                    ("time_s", self.now_s().into()),
                ]))
            }
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_baud".
    pub(super) fn dcl_baud(&mut self, baud: u32) -> Response {
        let p = &self.dcl_profile("dcl_baud")?;
        self.dcl_powered("dcl_baud")?;
        self.dcl_cart_mode("dcl_baud")?;
        let bits = crate::ledger::DCL_RATES.iter().position(|&b| b == baud).ok_or_else(|| format!("dcl_baud: baud is 2400, 4800, 9600 or 19200, not {baud}"))? as u8;
        let r = self.with_dcl(|d, m| d.set_baud(m, bits));
        let (echo, err) = match &r {
            Ok(c) => ((c.confirm.received_echo(), c.confirm.executing_echo()), None),
            Err(e) => ((None, None), Some(e)),
        };
        let [o, m] = outcome_fields(err, p, &self.st().cpu);
        let c = self.st().cpu.bus.cart().expect("attached");
        Ok(map_vec(vec![o, m, ("baud", c.baud().into()), ("requested", baud.into()), ("received_echo", echo.0.into()), ("executing_echo", echo.1.into()), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_pids".
    pub(super) fn dcl_pids(&mut self, rows: Vec<Vec<u8>>) -> Response {
        let p = &self.dcl_profile("dcl_pids")?;
        self.dcl_powered("dcl_pids")?;
        self.dcl_cart_mode("dcl_pids")?;
        check(rows.iter().any(|r| !r.is_empty()), || "dcl_pids: no PID in the map".into())?;
        check(rows.len() <= 16 && rows.iter().flatten().all(|&p| p != 0), || "dcl_pids: up to 16 rows of PIDs 1-255".into())?;
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        check(width <= p.row_limit, || format!("dcl_pids: a row of {width} PIDs; this strategy stores {} per frame", p.row_limit))?;
        // Past the table the strategy reads bytes that are not PID entries (FACT: no bound on the
        // PID number, X1L 4241-4282, ZA0 5a1b-5a5f); what those addresses hold on a module
        // depends on the memory fitted (X1L PID 0x25 reads 0x1900), which is hardware.
        if let Some(n) = p.pid_count {
            if let Some(&x) = rows.iter().flatten().find(|&&x| x as u16 > n) {
                return Err(format!("dcl_pids: PID 0x{x:02X} is past this strategy's PID table ({n} entries); the strategy reads bytes there that are not a PID entry"));
            }
        }
        let before = self.states_now();
        let r = self.with_dcl(|d, m| d.read_pid_values(m, &rows));
        let (values, err) = match r {
            Ok(v) => (v, None),
            Err(e) if self.states_now() == before => return Err(format!("dcl_pids: {e}")),
            Err(e) => (Vec::new(), Some(e)),
        };
        let bus = &self.st().cpu.bus;
        let values = values
            .iter()
            .map(|v| {
                let name = p.pid(v.pid);
                let entry = p.pid_entry(bus, v.pid).map_or(Value::Null, |e| {
                    map([("at", hex(e.at)), ("addr", if e.addr == 0 { Value::Null } else { hex(e.addr) }), ("width", if e.word { "word" } else { "byte" }.into()), ("shift", e.shift.into())])
                });
                let bits = name.filter(|n| !n.bits.is_empty()).map(|n| {
                    Value::List(n.bits.iter().filter(|(b, _)| v.value >> b & 1 == 1).map(|(b, x)| map([("bit", (*b).into()), ("name", x.clone().into())])).collect())
                });
                map([
                    ("frame", v.frame.into()),
                    ("slot", v.slot.into()),
                    ("pid", v.pid.into()),
                    ("name", name.map(|n| n.name.clone()).into()),
                    ("name_label", name.map(|n| n.label.as_str()).into()),
                    ("raw", v.value.into()),
                    ("value", name.and_then(|n| n.value(v.value)).into()),
                    ("unit", name.and_then(|n| n.unit.clone()).into()),
                    ("scale_label", name.and_then(|n| n.scale_label).map(|l| l.as_str()).into()),
                    ("bits", bits.into()),
                    ("entry", entry),
                ])
            })
            .collect();
        let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        Ok(map_vec(vec![o, m, ("values", Value::List(values)), ("time_s", self.now_s().into())]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_faults".
    pub(super) fn dcl_faults(&mut self) -> Response {
        let p = &self.dcl_profile("dcl_faults")?;
        self.dcl_powered("dcl_faults")?;
        let baud = self.dcl_cart_mode("dcl_faults")?;
        let r = self.with_dcl(|d, m| d.read_faults(m));
        let (codes, err) = match r {
            Ok(c) => (c, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let [o, m] = outcome_fields(err.as_ref(), p, &self.st().cpu);
        Ok(map_vec(vec![o, m, ("baud", baud.into()), ("codes", Value::List(codes.iter().map(dtc_value).collect())), ("time_s", self.now_s().into())]))
    }

    /// The self-test command 25 starts, from the strategy's flags before anything is sent
    /// ([`self_test_start`]); refused when it starts none. `None` without the flags in the
    /// profile.
    pub(super) fn dcl_predict(&self, p: &DclProfile, what: &str) -> Result<Option<bool>, String> {
        match self_test_start(p, &self.st().cpu, "command 25") {
            None => Ok(None),
            Some(Ok(koer)) => Ok(Some(koer)),
            Some(Err((why, true))) => Err(format!("{what}: {why}; send reset")),
            Some(Err((why, false))) => Err(format!("{what}: {why}")),
        }
    }

    // Gate: CONSUMERS[dcl] "session dcl_koeo".
    pub(super) fn dcl_koeo(&mut self, max_blocks: Option<usize>, numberless: Option<Numberless>) -> Response {
        let p = &self.dcl_profile("dcl_koeo")?;
        self.dcl_powered("dcl_koeo")?;
        let baud = self.dcl_cart_mode("dcl_koeo")?;
        let koer = self.dcl_predict(p, "dcl_koeo")?;
        let n = max_blocks.unwrap_or(if koer == Some(true) { DEFAULT_DCL_KOER_BLOCKS } else { DEFAULT_DCL_KOEO_BLOCKS });
        check((1..=MAX_DCL_KOEO_BLOCKS).contains(&n), || format!("dcl_koeo: max_blocks must be 1 to {MAX_DCL_KOEO_BLOCKS}"))?;
        let host = numberless.unwrap_or_default();
        // KOER: the list is whole only once the self-test is at its code-output step; a list left
        // in RAM by an earlier code read goes out while the KOER list fills (`resolved/koer.md`
        // §5.3, `resolved/verify.md` §3.2).
        let ready_at = match (koer, p.steps) {
            (Some(true), Some(s)) => Some((s.index, s.koer, s.code_output)),
            _ => None,
        };
        let list = p.koeo_list;
        let (r, lost) = self.with_dcl(|d, m| {
            d.host.numberless = host;
            let before = d.host.numberless_frames;
            let t = Token::new(dcl::cmd::SELF_TEST.code, 4);
            let r = match ready_at {
                Some((index, table, output)) => d.trigger_self_test_until(m, t, n, |cpu, codes| {
                    let at_output = cpu.bus.peek16(table.wrapping_add(2 * cpu.bus.peek8(index) as u16)) == output;
                    at_output && list.is_none_or(|l| ram_codes(cpu, l) == codes)
                }),
                None => d.trigger_self_test_with(m, t, n),
            };
            d.host.numberless = Numberless::Hold;
            (r, d.host.numberless_frames - before)
        });
        let (codes, blocks, accepted, finished, err) = match r {
            Ok(t) => (t.codes, t.blocks, t.accepted, t.finished, None),
            Err(e) => (Vec::new(), 0, false, false, Some(e)),
        };
        // The self-test list in RAM, read through the profile: from koeo_list up to koeo_end (the
        // bound of the strategy's sending loop) or the first zero.
        let st = self.st();
        let bus = &st.cpu.bus;
        let ram: Value = match p.koeo_list {
            Some(l) => Value::List(ram_codes(&st.cpu, l).iter().map(dtc_value).collect()),
            None => Value::Null,
        };
        // The test the strategy ran: test-flags bit 6 (KOEO running) or 5 (KOER running).
        let ran = p.test_flags.map(|tf| bus.peek8(tf)).and_then(|f| match (f & 0x40 != 0, f & 0x20 != 0) {
            (true, false) => Some(false),
            (false, true) => Some(true),
            _ => None,
        });
        let name = |k: bool| if k { "koer" } else { "koeo" };
        // The predicted test's block bit, clear before the call (dcl_predict), now set with no
        // test running: the strategy refused the request (ZA0's checks before KOER, `2c2f`).
        let blocked_now = match (koer, p.test_flags) {
            (Some(k), Some(tf)) => ran.is_none() && bus.peek8(tf) >> (if k { 3 } else { 4 }) & 1 == 1,
            _ => false,
        };
        let [o, m] = match (&err, finished) {
            (None, _) if koer.is_some() && ran.is_some() && ran != koer => [
                ("outcome", "unexpected_test".into()),
                ("message", format!("the flags predicted {} and the strategy ran {}", name(koer.unwrap()).to_uppercase(), name(ran.unwrap()).to_uppercase()).into()),
            ],
            (None, false) if codes.is_empty() && blocked_now => [
                ("outcome", "not_finished".into()),
                ("message", format!("no self-test list came within {n} blocks: the strategy set test-flags bit {} ({} blocked until a power-on) without starting it", if koer == Some(true) { 3 } else { 4 }, name(koer == Some(true)).to_uppercase()).into()),
            ],
            (None, false) if codes.is_empty() => [("outcome", "not_finished".into()), ("message", format!("no self-test list came within {n} blocks").into())],
            (None, false) => [("outcome", "not_finished".into()), ("message", format!("the self-test list did not come whole within {n} blocks").into())],
            _ => outcome_fields(err.as_ref(), p, &st.cpu),
        };
        // What the module does once 25 stops: re-initialise (`koeo_release`), unless the
        // self-test line still requests the test, which holds it (the line and the command share
        // the request bit: X1L `22e6`, ZA0 `2b8a`, `2ba7`; runs: no restart in 3 s on either).
        let release = match (&err, sti_request(st, p), p.koeo_release) {
            (None, Some(true), Some(_)) => Value::from("held"),
            (None, _, Some(DclRelease::Restart)) => Value::from("restart"),
            (None, _, Some(DclRelease::None)) => Value::from("none"),
            _ => Value::Null,
        };
        Ok(map_vec(vec![
            o,
            m,
            ("baud", baud.into()),
            ("test", koer.map(name).into()),
            ("codes", Value::List(codes.iter().map(dtc_value).collect())),
            ("blocks", blocks.into()),
            ("accepted", accepted.into()),
            ("ram_list", ram),
            ("numberless", numberless_name(host).into()),
            ("numberless_frames", lost.into()),
            ("release", release),
            ("self_test", test_value(&st.cpu, p)),
            ("sti", sti_value(st, p)),
            ("time_s", self.now_s().into()),
        ]))
    }

    // Gate: CONSUMERS[dcl] "session dcl_frames".
    pub(super) fn dcl_frames(&self, last: Option<usize>) -> Response {
        let p = &self.dcl_profile("dcl_frames")?;
        self.dcl_cart("dcl_frames")?;
        let n = last.unwrap_or(1);
        check((1..=MAX_DCL_FRAMES).contains(&n), || format!("dcl_frames: last must be 1 to {MAX_DCL_FRAMES}"))?;
        let st = self.st();
        let h = &st.link.as_ref().expect("attached").client.host;
        let skip = h.blocks.len().saturating_sub(n);
        Ok(map([("blocks", Value::List(h.blocks.iter().skip(skip).map(|b| block_value(b, p, &st.cpu)).collect()))]))
    }
}
