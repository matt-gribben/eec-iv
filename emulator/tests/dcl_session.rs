//! The DCL link through the session (docs/plans/dcl.md): every `dcl_*` command on the two
//! profiled strategies, X1L (81C62 group, 19200 baud after Go CART) and CBAZA ZA0 (81C65 group,
//! 9600), against what `tests/dcl_link.rs` proves with the bare client; the refusals on A9L and on
//! a DCL strategy whose ledger has no profile; and determinism (the same commands twice, and a
//! snapshot restored).

#[path = "common/mod.rs"]
mod common;

use std::path::PathBuf;
use std::sync::OnceLock;

use eec_emu::dcl::ECHO_MODULE_ID;
use eec_emu::ledger::{Registry, StrategyLedger};
use eec_emu::session::{Command, DclMessage, Session, Value};

const X1L: &str = "public/eec-iv/openeec-X1L/X1L.bin";
const ZA0: &str = "public/eec-iv/eecanalyzer/CBAZA/ZA0.BIN";
const A9L: &str = "public/eec-iv/openeec-A9L/A9L.bin";
/// GHAJ0 (Escort RS Cosworth): DCL on in its calibration, but its ledger is a stub.
const ANTI: &str = "public/eec-iv/eecanalyzer/GHAJ0/ANTI.bin";

/// The research ledgers, loaded once.
fn registry() -> &'static Registry {
    static R: OnceLock<&'static Registry> = OnceLock::new();
    R.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations");
        Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()))
    })
}

/// A session over the research ledgers with `rel` loaded; `None` without the corpus.
fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry(registry());
    s.execute(Command::Load { path: rel.into(), image: rom }).unwrap();
    Some(s)
}

#[track_caller]
fn ok(s: &mut Session, c: Command) -> Value {
    let what = format!("{c:?}");
    s.execute(c).unwrap_or_else(|e| panic!("{what}: {e}"))
}

#[track_caller]
fn refused(s: &mut Session, c: Command) -> String {
    let what = format!("{c:?}");
    match s.execute(c) {
        Ok(v) => panic!("{what}: answered {v:?}"),
        Err(e) => e,
    }
}

fn int(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(Value::as_i64)
}

fn str_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_list).unwrap_or_else(|| panic!("{k} in {v:?}"))
}

/// The codes of a `dcl_faults` or `dcl_koeo` response, as decimal numbers.
fn codes(v: &Value, k: &str) -> Vec<i64> {
    list(v, k).iter().map(|c| int(c, "number").unwrap()).collect()
}

struct Strategy {
    path: &'static str,
    baud: i64,
    command_handler_03: u16,
}

const X1L_S: Strategy = Strategy { path: X1L, baud: 19200, command_handler_03: 0x446A };
const ZA0_S: Strategy = Strategy { path: ZA0, baud: 9600, command_handler_03: 0x5C5E };

/// Load, attach, handshake.
fn connected(s: &Strategy) -> Option<Session> {
    let mut x = session(s.path)?;
    ok(&mut x, Command::DclAttach);
    let h = ok(&mut x, Command::DclHandshake);
    assert_eq!((str_of(&h, "outcome"), int(&h, "echo"), int(&h, "baud"), int(&h, "design_baud")), (Some("ok"), Some(1), Some(s.baud), Some(s.baud)), "{}: {h:?}", s.path);
    Some(x)
}

/// dcl_attach fits the CART (the module restarts), dcl_handshake answers Echo Module ID with 0x01
/// and Go CART brings the frames at the design rate; info shows the link; dcl_detach removes it
/// and the machine runs on. Commands that need the link are refused without it, and the
/// handshake is refused once the link is in CART mode.
#[test]
fn attach_handshake_and_detach() {
    for st in [&X1L_S, &ZA0_S] {
        let Some(mut s) = session(st.path) else { return };
        let info = ok(&mut s, Command::Info);
        assert_eq!(info.get("dcl"), Some(&Value::Null));
        assert_eq!(list(&info, "capabilities"), [Value::Str("dcl".into())]);
        for c in [Command::DclHandshake, Command::DclFaults, Command::DclFrames { last: None }, Command::DclDetach] {
            assert!(refused(&mut s, c).contains("the DCL link is not attached (send dcl_attach first)"));
        }
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(0.5)));
        let a = ok(&mut s, Command::DclAttach);
        assert_eq!(a.get("time_s").and_then(Value::as_f64), Some(0.0), "attach powers the module on again");
        let link = a.get("link").unwrap();
        assert_eq!((str_of(link, "page"), str_of(link, "mode"), int(link, "ccr")), (Some("0x0900"), Some("cart"), Some(0)), "the hardware-reset CART");
        assert!(refused(&mut s, Command::DclAttach).contains("already attached"));
        let h = ok(&mut s, Command::DclHandshake);
        assert_eq!((int(&h, "echo"), int(&h, "baud")), (Some(1), Some(st.baud)), "{h:?}");
        let info = ok(&mut s, Command::Info);
        let d = info.get("dcl").unwrap();
        assert_eq!((str_of(d, "mode"), int(d, "baud"), int(d, "host_baud"), int(d, "uart_bytes")), (Some("cart"), Some(st.baud), Some(st.baud), Some(1)), "{d:?}");
        let cart = s.cpu().unwrap().bus.cart().unwrap();
        assert!(!cart.uart_mode() && cart.baud() as i64 == st.baud);
        assert!(refused(&mut s, Command::DclHandshake).contains(&format!("the link is in CART mode at {} baud", st.baud)));
        // Running services the host: blocks keep arriving.
        let before = int(ok(&mut s, Command::Info).get("dcl").unwrap(), "blocks").unwrap();
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(2.0)));
        let after = int(ok(&mut s, Command::Info).get("dcl").unwrap(), "blocks").unwrap();
        assert!(after > before, "{before} -> {after}");
        let d = ok(&mut s, Command::DclDetach);
        assert_eq!(d.get("link"), Some(&Value::Null));
        assert!(s.cpu().unwrap().bus.cart().is_none());
        assert_eq!(ok(&mut s, Command::Info).get("dcl"), Some(&Value::Null));
        let r = ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(0.5)));
        assert_eq!((int(&r, "illegal"), int(&r, "watchdog_resets")), (Some(0), Some(0)));
    }
}

/// dcl_send: raw UART bytes in UART mode (Echo Module ID gets 0x01), and a raw block plan in CART
/// mode (the status command 03 written word by word: the strategy echoes it). Each shape is
/// refused in the other mode.
#[test]
fn raw_messages() {
    for st in [&X1L_S, &ZA0_S] {
        let Some(mut s) = session(st.path) else { return };
        ok(&mut s, Command::DclAttach);
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(1.0)));
        let words = DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x103), Some(0)], rows: Vec::new(), blocks: 2 };
        assert!(refused(&mut s, Command::DclSend(words.clone())).contains("words go out in CART mode"));
        let r = ok(&mut s, Command::DclSend(DclMessage::Uart { bytes: ECHO_MODULE_ID.to_vec(), listen_s: 1.0 }));
        assert_eq!(str_of(&r, "outcome"), Some("ok"));
        let reply: Vec<i64> = list(&r, "reply").iter().map(|b| int(b, "byte").unwrap()).collect();
        assert_eq!(reply, [1], "{}", st.path);
        ok(&mut s, Command::DclHandshake);
        assert!(refused(&mut s, Command::DclSend(DclMessage::Uart { bytes: vec![0], listen_s: 0.1 })).contains("bytes go out in UART mode"));
        let r = ok(&mut s, Command::DclSend(words));
        assert_eq!(r.get("unknown"), Some(&Value::Null), "a status command is known at every rate");
        let blocks = list(&r, "blocks");
        assert_eq!(blocks.len(), 2);
        let status = blocks[1].get("status").unwrap();
        assert_eq!((int(status, "executing"), int(status, "received")), (Some(3), Some(3)), "{}", st.path);
        // The host's words with parity in IW1 of frames 0-3 of the first block.
        let f0 = &list(&blocks[0], "frames")[0];
        let iw1 = &list(f0, "slots")[1];
        assert_eq!((str_of(iw1, "from"), str_of(iw1, "wire"), iw1.get("parity")), (Some("host"), Some("01 B0"), Some(&Value::Bool(true))));
        // Bad words are refused before anything runs.
        let t = s.now_s();
        let bad = DclMessage::Block { words: [Some(0x1000), None, None, None], rows: Vec::new(), blocks: 1 };
        assert!(refused(&mut s, Command::DclSend(bad)).contains("12-bit values"));
        assert_eq!(s.now_s(), t);
    }
}

/// dcl_command: echoes, the handler from the strategy's command table, the status bytes with the
/// RAM address each comes from (the profile's status table), the ROM bytes 0x200A/0x200B, and the
/// command parameter (command 22 sets the DMR base to parameter × 16). A code that is not in the
/// table, and 0x81, are refused.
#[test]
fn commands_through_the_profile() {
    for st in [&X1L_S, &ZA0_S] {
        let Some(mut s) = connected(st) else { return };
        let r = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
        assert_eq!((str_of(&r, "outcome"), str_of(&r, "handler")), (Some("ok"), Some(format!("0x{:04X}", st.command_handler_03).as_str())));
        assert_eq!((int(&r, "received_echo"), int(&r, "executing_echo")), (Some(3), Some(3)));
        let status = list(&r, "blocks")[1].get("status").unwrap();
        let bus = &s.cpu().unwrap().bus;
        let rom: Vec<Value> = vec![bus.peek8(0x200A).into(), bus.peek8(0x200B).into()];
        assert_eq!(status.get("rom_200a").and_then(Value::as_list), Some(rom.as_slice()));
        let sources: Vec<(i64, Option<&str>)> = list(status, "sources").iter().map(|x| (int(x, "frame").unwrap(), str_of(x, "addr"))).collect();
        assert_eq!(sources.len(), 8);
        assert_eq!(sources[6], (0xA, Some("0x200A")));
        if st.path == X1L {
            // research §6: frame 4 = 0x524 (command executing), 6/7 = the error word 0x528.
            assert_eq!((sources[0], sources[2]), ((4, Some("0x0524")), (6, Some("0x0528"))));
        }
        let r = ok(&mut s, Command::DclCommand { code: 0x22, nibble: 6, param: 0x1FF });
        assert_eq!(int(&r, "executing_echo"), Some(0x22));
        assert_eq!(int(list(&r, "blocks")[1].get("status").unwrap(), "dmr_base"), Some(0x1FF0));
        let t = s.now_s();
        assert!(refused(&mut s, Command::DclCommand { code: 0x30, nibble: 1, param: 0 }).contains("command 0x30 is not in this strategy's command table"));
        assert!(refused(&mut s, Command::DclCommand { code: 0x81, nibble: 4, param: 0 }).contains("use dcl_baud"));
        assert_eq!(s.now_s(), t, "refusals run nothing");
    }
}

/// dcl_pids: the values come back under the PIDs asked for, decoded through the profile: the PID
/// table entry read from the ROM (X1L PID 01 = [00A8] word >> 4, research §7), the INFERENCE
/// name where `[dcl.pids]` gives one, and the raw value, which for the A/D PIDs (static with the
/// engine stopped) equals the RAM the entry names. A row wider than the strategy stores is
/// refused before anything runs.
#[test]
fn pid_values_decoded_through_the_profile() {
    let rows = vec![vec![0x01, 0x11, 0x09, 0x0D, 0x0E], vec![0x06, 0x10, 0x05, 0x0F, 0x15]];
    for st in [&X1L_S, &ZA0_S] {
        let Some(mut s) = connected(st) else { return };
        let r = ok(&mut s, Command::DclPids { rows: rows.clone() });
        assert_eq!(str_of(&r, "outcome"), Some("ok"));
        let values = list(&r, "values");
        assert_eq!(values.len(), 16 * 5, "{}", st.path);
        let cpu = s.cpu().unwrap();
        let mut ad = 0;
        for v in values {
            let (frame, slot, pid) = (int(v, "frame").unwrap(), int(v, "slot").unwrap(), int(v, "pid").unwrap());
            assert_eq!(pid, rows[frame as usize % 2][slot as usize - 2] as i64, "{v:?}");
            let e = v.get("entry").unwrap();
            let table: i64 = if st.path == X1L { 0x459A } else { 0x5DDC };
            let at = table + 3 * (pid - 1);
            assert_eq!(str_of(e, "at"), Some(format!("0x{at:04X}").as_str()));
            let lo = cpu.bus.peek8(at as u16) as u16 | (cpu.bus.peek8(at as u16 + 1) as u16) << 8;
            let flags = cpu.bus.peek8(at as u16 + 2);
            let want_addr = if lo == 0 { Value::Null } else { Value::Str(format!("0x{lo:04X}")) };
            assert_eq!(e.get("addr"), Some(&want_addr));
            assert_eq!((str_of(e, "width"), int(e, "shift")), (Some(if flags & 0x80 != 0 { "word" } else { "byte" }), Some((flags & 0xF) as i64)));
            if pid == 1 {
                assert_eq!((str_of(v, "name"), str_of(v, "name_label")), (Some("N (engine speed)"), Some("INFERENCE")));
                assert_eq!(int(v, "raw"), Some(0), "engine stopped");
            }
            if pid == 0x11 {
                assert_eq!(v.get("name"), Some(&Value::Null));
            }
            // The A/D results (word >> 6 at 0x010A-0x011E).
            if flags == 0x86 && (0x010A..=0x011E).contains(&lo) {
                assert_eq!(int(v, "raw"), Some(((cpu.bus.peek16(lo) >> 6) & 0xFFF) as i64), "{}: PID {pid:02X}", st.path);
                ad += 1;
            }
        }
        assert_eq!(ad, 24, "{}: A/D values checked (09 in eight frames, 06 and 05 in eight)", st.path);
        if st.path == X1L {
            let names: Vec<_> = values.iter().filter(|v| int(v, "pid") == Some(9)).map(|v| str_of(v, "name")).collect();
            assert!(names.iter().all(|n| *n == Some("ITP")));
        }
    }
    // ZA0 stores 6 PIDs per row (research §7).
    let Some(mut s) = connected(&ZA0_S) else { return };
    let t = s.now_s();
    assert_eq!(refused(&mut s, Command::DclPids { rows: vec![vec![1, 2, 3, 4, 5, 6, 7]] }), "dcl_pids: a row of 7 PIDs; this strategy stores 6 per frame");
    assert_eq!(s.now_s(), t);
}

/// dcl_faults: X1L sends code 15 and ZA0 code 512 (research §11), at the design rate and at 2400
/// after dcl_baud; at a rate the profile has no code read for, the command is refused naming the
/// rates where it is known.
#[test]
fn faults_over_dcl() {
    for (st, code) in [(&X1L_S, 15), (&ZA0_S, 512)] {
        let Some(mut s) = connected(st) else { return };
        let r = ok(&mut s, Command::DclFaults);
        assert_eq!((str_of(&r, "outcome"), int(&r, "baud")), (Some("ok"), Some(st.baud)));
        let mut c = codes(&r, "codes");
        c.dedup();
        assert_eq!(c, [code], "{}", st.path);
        assert_eq!(str_of(&list(&r, "codes")[0], "hex"), Some(code.to_string().as_str()));
        let b = ok(&mut s, Command::DclBaud { baud: 2400 });
        assert_eq!((str_of(&b, "outcome"), int(&b, "baud"), int(&b, "executing_echo")), (Some("ok"), Some(2400), Some(3)));
        let mut c = codes(&ok(&mut s, Command::DclFaults), "codes");
        c.dedup();
        assert_eq!(c, [code], "{} at 2400", st.path);
        assert_eq!(ok(&mut s, Command::DclBaud { baud: 4800 }).get("baud"), Some(&Value::Int(4800)));
        let t = s.now_s();
        let e = refused(&mut s, Command::DclFaults);
        let known = if st.path == X1L { "19200 or 2400" } else { "9600 or 2400" };
        assert_eq!(e, format!("dcl_faults: what this strategy sends for a code read at 4800 baud is not known; it is known at {known} baud (dcl_baud)"));
        // The same gate on the command itself.
        let e = refused(&mut s, Command::DclCommand { code: 0x26, nibble: 4, param: 0 });
        assert_eq!(e, format!("dcl_command: what this strategy sends for a code read at 4800 baud is not known; it is known at {known} baud (dcl_baud)"));
        assert_eq!(s.now_s(), t);
        assert!(refused(&mut s, Command::DclBaud { baud: 38400 }).contains("baud is 2400, 4800, 9600 or 19200"));
    }
}

/// dcl_koeo: ZA0 at 9600 sends its self-test list (159 121 334 539 ...), which equals the list in
/// RAM read through the profile. X1L at 19200 straight after Go CART is refused (what a tester
/// sends in a frame with no frame number is UNKNOWN, research §14.7); at 2400 it sends 22 26 23
/// 79 85 87. ZA0 at 2400 has no run: refused.
#[test]
fn koeo_over_dcl() {
    let Some(mut s) = connected(&ZA0_S) else { return };
    let r = ok(&mut s, Command::DclKoeo { max_blocks: None });
    assert_eq!((str_of(&r, "outcome"), r.get("accepted")), (Some("ok"), Some(&Value::Bool(true))));
    let c = codes(&r, "codes");
    assert_eq!(c[..4], [159, 121, 334, 539]);
    assert_eq!(c, codes(&r, "ram_list"));
    ok(&mut s, Command::DclBaud { baud: 2400 });
    assert_eq!(refused(&mut s, Command::DclKoeo { max_blocks: None }), "dcl_koeo: what this strategy sends for the self-test at 2400 baud is not known; it is known at 9600 baud (dcl_baud)");

    let Some(mut s) = connected(&X1L_S) else { return };
    let t = s.now_s();
    assert_eq!(refused(&mut s, Command::DclKoeo { max_blocks: Some(10) }), "dcl_koeo: what this strategy sends for the self-test at 19200 baud is not known; it is known at 2400 baud (dcl_baud)");
    for nibble in [4, 0xE] {
        assert_eq!(
            refused(&mut s, Command::DclCommand { code: 0x25, nibble, param: 0 }),
            "dcl_command: what this strategy sends for the self-test at 19200 baud is not known; it is known at 2400 baud (dcl_baud)"
        );
    }
    assert_eq!(s.now_s(), t);
    // dcl_send stays raw: it sends the self-test token at 19200, and its response says the rate
    // has no run behind it (the outcome is the model's; what a module does there is not known).
    ok(&mut s, Command::Snapshot { name: "19200".into() });
    let r = ok(&mut s, Command::DclSend(DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x425), Some(0)], rows: Vec::new(), blocks: 2 }));
    assert_eq!(str_of(&r, "unknown"), Some("dcl_send: what this strategy sends for the self-test at 19200 baud is not known; it is known at 2400 baud (dcl_baud)"));
    ok(&mut s, Command::Restore { name: "19200".into() });
    ok(&mut s, Command::DclBaud { baud: 2400 });
    let r = ok(&mut s, Command::DclKoeo { max_blocks: Some(40) });
    assert_eq!(codes(&r, "codes"), [22, 26, 23, 79, 85, 87]);
    assert_eq!(codes(&r, "codes"), codes(&r, "ram_list"));
    assert!(refused(&mut s, Command::DclKoeo { max_blocks: Some(0) }).contains("max_blocks must be 1 to 200"));
}

/// Every DCL command is refused with the one template (ledger-format.md §6.4, noun "a DCL") on
/// A9L (with the built-in and with the research ledgers) and on a DCL strategy whose ledger is a
/// stub (GHAJ0 ANTI, DCL on in its calibration); nothing runs.
#[test]
fn refused_without_a_dcl_profile() {
    let all = || {
        vec![
            ("dcl_attach", Command::DclAttach),
            ("dcl_detach", Command::DclDetach),
            ("dcl_handshake", Command::DclHandshake),
            ("dcl_send", Command::DclSend(DclMessage::Uart { bytes: ECHO_MODULE_ID.to_vec(), listen_s: 1.0 })),
            ("dcl_command", Command::DclCommand { code: 3, nibble: 1, param: 0 }),
            ("dcl_baud", Command::DclBaud { baud: 2400 }),
            ("dcl_pids", Command::DclPids { rows: vec![vec![1]] }),
            ("dcl_faults", Command::DclFaults),
            ("dcl_koeo", Command::DclKoeo { max_blocks: None }),
            ("dcl_frames", Command::DclFrames { last: None }),
        ]
    };
    let Some(rom) = common::required(A9L) else { return };
    let mut builtin = Session::new();
    builtin.execute(Command::Load { path: A9L.into(), image: rom }).unwrap();
    let mut cases = vec![(builtin, "no strategy has one (verified: A9L (GUFB family))".to_string())];
    for rel in [A9L, ANTI] {
        let Some(mut s) = session(rel) else { return };
        let describe = str_of(s.execute(Command::Info).as_ref().unwrap().get("definition_match").unwrap(), "text").unwrap().to_string();
        cases.push((s, format!("this image's strategy is not CBAZA (CBAZA) or b35a6967 (X1L) ({describe})")));
    }
    for (mut s, tail) in cases {
        let log = s.log().len();
        for (what, c) in all() {
            assert_eq!(refused(&mut s, c), format!("{what} needs a DCL profile, and {tail}"));
        }
        assert_eq!(s.now_s(), 0.0);
        assert_eq!(s.log().len(), log, "refusals are not logged");
        assert!(s.cpu().unwrap().bus.cart().is_none());
        let info = s.execute(Command::Info).unwrap();
        assert!(!list(&info, "capabilities").contains(&Value::Str("dcl".into())));
    }
}

/// Responses, RAM, states and the command log of one scripted session.
type Run = (Vec<Value>, Vec<u8>, u64, Vec<Value>);

/// The same commands from the same image give the same responses and the same machine; a
/// snapshot carries the link, so a restore and the same command give the same words again; the
/// log holds every DCL command but the dcl_frames query; reset keeps the link.
#[test]
fn deterministic_and_carried_by_snapshots() {
    let script = || {
        vec![
            Command::DclAttach,
            Command::DclHandshake,
            Command::DclCommand { code: 0x03, nibble: 1, param: 0 },
            Command::DclPids { rows: vec![vec![1, 0x11, 9]] },
            Command::DclFaults,
            Command::DclFrames { last: Some(2) },
        ]
    };
    let run = || -> Option<Run> {
        let mut s = session(X1L)?;
        let out = script().into_iter().map(|c| ok(&mut s, c)).collect();
        let cpu = s.cpu().unwrap();
        Some((out, (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect(), cpu.states, s.log().to_vec()))
    };
    let Some(a) = run() else { return };
    let b = run().unwrap();
    assert_eq!(a.0, b.0, "responses");
    assert_eq!(a.1, b.1, "RAM");
    assert_eq!(a.2, b.2, "states");
    let names: Vec<&str> = a.3.iter().map(|c| str_of(c, "cmd").unwrap()).collect();
    assert_eq!(names, ["load", "dcl_attach", "dcl_handshake", "dcl_command", "dcl_pids", "dcl_faults"]);

    let mut s = connected(&ZA0_S).unwrap();
    ok(&mut s, Command::Snapshot { name: "linked".into() });
    let x = ok(&mut s, Command::DclCommand { code: 0x26, nibble: 4, param: 0 });
    let frames_x = ok(&mut s, Command::DclFrames { last: Some(2) });
    ok(&mut s, Command::Restore { name: "linked".into() });
    let y = ok(&mut s, Command::DclCommand { code: 0x26, nibble: 4, param: 0 });
    let frames_y = ok(&mut s, Command::DclFrames { last: Some(2) });
    assert_eq!(x, y);
    assert_eq!(frames_x, frames_y);

    // reset keeps the link: the module starts again in UART mode and the handshake works again.
    // The host starts again with the module: no block, frame or UART byte from before.
    assert!(int(ok(&mut s, Command::Info).get("dcl").unwrap(), "blocks").unwrap() > 0);
    ok(&mut s, Command::Reset);
    assert!(s.cpu().unwrap().bus.cart().is_some());
    let d = ok(&mut s, Command::Info).get("dcl").cloned().unwrap();
    assert_eq!((int(&d, "blocks"), int(&d, "frames"), int(&d, "uart_bytes"), str_of(&d, "mode")), (Some(0), Some(0), Some(0), Some("cart")), "{d:?}");
    assert_eq!(list(&ok(&mut s, Command::DclFrames { last: Some(16) }), "blocks"), &[] as &[Value]);
    let h = ok(&mut s, Command::DclHandshake);
    assert_eq!((int(&h, "echo"), int(&h, "baud")), (Some(1), Some(9600)));
}

/// The profile's tables (command, status and the first 27 PID entries) are the same bytes in
/// every member of each profiled strategy as in the image the research read (X1L; ZA0 for
/// CBAZA), so one profile holds for all of them.
#[test]
fn profile_tables_are_the_same_in_every_member() {
    for key in ["v3-b35a69675b64be0f", "v3-55916edcdf4a3345"] {
        let l: &StrategyLedger = registry().strategy(key).map(|s| match s {
            eec_emu::ledger::StrategyRef::Ledger(l) => l,
            _ => panic!("{key} is a group"),
        }).unwrap();
        let p = l.profile.dcl.as_ref().unwrap();
        let read = |rel: &str| -> Option<Vec<u8>> {
            let rom = common::required(rel)?;
            let cpu = eec_emu::machine_with_rom(&rom).unwrap();
            let span = |a: u16, n: u16| (a..a + n).map(|x| cpu.bus.peek8(x)).collect::<Vec<u8>>();
            Some([span(p.command_table, 51), span(p.status_table, 32), span(p.pid_table, 27 * 3)].concat())
        };
        let reference = if key.contains("55916") { ZA0 } else { X1L };
        let Some(want) = read(reference) else { return };
        for m in &l.members {
            assert_eq!(read(&m.image).unwrap(), want, "{key} {}", m.id);
        }
    }
}

/// A protocol failure after the machine ran is an ok response with its outcome, and it is logged,
/// so a replay runs it too: command 80 (pause: CCR 0x40, interrupt off; research §7) stops the
/// frames, so the block that would run it never completes. Twice from the same image, the same
/// response and the same machine.
#[test]
fn a_failure_after_running_is_logged_with_its_outcome() {
    let run = || -> Option<(Value, u64, Vec<Value>)> {
        let mut s = connected(&X1L_S)?;
        let t = s.now_s();
        let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        assert!(s.now_s() > t, "the machine ran");
        Some((r, s.cpu().unwrap().states, s.log().to_vec()))
    };
    let Some((r, states, log)) = run() else { return };
    assert_eq!((str_of(&r, "outcome"), str_of(&r, "message")), (Some("timeout"), Some("timeout waiting for CART blocks")), "{r:?}");
    assert_eq!(str_of(&r, "handler"), Some("0x4232"));
    assert_eq!(str_of(log.last().unwrap(), "cmd"), Some("dcl_command"));
    let again = run().unwrap();
    assert_eq!((r, states, log), again);
}

/// Every CBAZA member, not only ZA0 (the image the research read), answers the handshake at 9600,
/// sends trouble codes over DCL at 9600, and sends its self-test list at 9600, equal to the list in
/// RAM: the profile's `faults` and `koeo` rates hold for all nine.
#[test]
fn every_cbaza_member_answers_at_the_profile_rates() {
    let l = match registry().strategy("v3-55916edcdf4a3345").unwrap() {
        eec_emu::ledger::StrategyRef::Ledger(l) => l,
        _ => unreachable!(),
    };
    assert_eq!(l.members.len(), 9);
    for m in &l.members {
        let Some(mut s) = session(&m.image) else { return };
        ok(&mut s, Command::DclAttach);
        let h = ok(&mut s, Command::DclHandshake);
        assert_eq!((str_of(&h, "outcome"), int(&h, "echo"), int(&h, "baud")), (Some("ok"), Some(1), Some(9600)), "{}: {h:?}", m.id);
        let f = ok(&mut s, Command::DclFaults);
        assert_eq!(str_of(&f, "outcome"), Some("ok"), "{}", m.id);
        assert!(!list(&f, "codes").is_empty(), "{}: no code", m.id);
        let k = ok(&mut s, Command::DclKoeo { max_blocks: None });
        assert_eq!((str_of(&k, "outcome"), k.get("accepted")), (Some("ok"), Some(&Value::Bool(true))), "{}: {k:?}", m.id);
        let c = codes(&k, "codes");
        assert!(!c.is_empty(), "{}", m.id);
        assert_eq!(c, codes(&k, "ram_list"), "{}", m.id);
    }
}

/// KOER over DCL (command 25 with the engine running) has no run and no code reading (dcl.md §3):
/// dcl_koeo and dcl_command 25 are refused while the PIP input is on, and after PIP stops while
/// the RAM PID 01 reads (the strategy's engine speed, INFERENCE) is not zero yet. Nothing runs and
/// nothing is logged. Once it reads zero, KOEO is allowed again.
#[test]
fn koer_over_dcl_is_refused() {
    for (st, rate, pid01) in [(&X1L_S, 2400, "0x00A8"), (&ZA0_S, 9600, "0x00AC")] {
        let Some(mut s) = session(st.path) else { return };
        ok(&mut s, Command::DclAttach);
        ok(&mut s, Command::SetPipRpm { rpm: 1000.0, pips_per_rev: None });
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(2.0)));
        ok(&mut s, Command::DclHandshake);
        if rate != st.baud {
            ok(&mut s, Command::DclBaud { baud: rate as u32 });
        }
        let (t, log) = (s.now_s(), s.log().len());
        let pip = "what this strategy does with the self-test with the engine running (KOER) is not known, and the engine is turning (the PIP input is on)";
        assert_eq!(refused(&mut s, Command::DclKoeo { max_blocks: None }), format!("dcl_koeo: {pip}"), "{}", st.path);
        assert_eq!(refused(&mut s, Command::DclCommand { code: 0x25, nibble: 4, param: 0 }), format!("dcl_command: {pip}"));
        ok(&mut s, Command::SetPipRpm { rpm: 0.0, pips_per_rev: None });
        let e = refused(&mut s, Command::DclKoeo { max_blocks: None });
        assert!(e.starts_with("dcl_koeo: what this strategy does with the self-test with the engine running (KOER) is not known, and the engine is turning (PID 01 (engine speed, INFERENCE) reads "), "{e}");
        assert!(e.ends_with(&format!(" from {pid01})")), "{e}");
        assert_eq!(s.now_s(), t, "refusals run nothing");
        assert_eq!(s.log().len(), log + 1, "only set_pip_rpm is logged");
        // The strategy's engine speed falls to zero a few seconds after PIP stops.
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(4.0)));
        let v = ok(&mut s, Command::DclPids { rows: vec![vec![1]] });
        assert!(list(&v, "values").iter().all(|v| int(v, "raw") == Some(0)), "{}: {v:?}", st.path);
        if st.path == ZA0 {
            // Not refused: command 25 goes out and the strategy takes it. (In this run no list
            // comes within 60 blocks after the engine ran: not_finished, not an empty ok.)
            let k = ok(&mut s, Command::DclKoeo { max_blocks: None });
            assert_eq!((str_of(&k, "outcome"), k.get("accepted")), (Some("not_finished"), Some(&Value::Bool(true))), "{k:?}");
        }
    }
}

/// dcl_koeo stops at max_blocks: when the list has not come in two blocks alike by then, the
/// outcome is not_finished (not ok with no codes), and the command is logged.
#[test]
fn koeo_not_finished_within_max_blocks() {
    let Some(mut s) = connected(&ZA0_S) else { return };
    ok(&mut s, Command::Snapshot { name: "linked".into() });
    let r = ok(&mut s, Command::DclKoeo { max_blocks: Some(10) });
    assert_eq!((str_of(&r, "outcome"), str_of(&r, "message"), int(&r, "blocks")), (Some("not_finished"), Some("no self-test list came within 10 blocks"), Some(10)), "{r:?}");
    assert!(list(&r, "codes").is_empty());
    assert_eq!(str_of(s.log().last().unwrap(), "cmd"), Some("dcl_koeo"));
    ok(&mut s, Command::Restore { name: "linked".into() });
    // The full run: ok, the same session.
    let r = ok(&mut s, Command::DclKoeo { max_blocks: None });
    assert_eq!(str_of(&r, "outcome"), Some("ok"));
    let n = int(&r, "blocks").unwrap();
    // One block short of the stop: the list came once (or not at all), and is not taken as whole.
    let Some(mut s) = connected(&ZA0_S) else { return };
    let r = ok(&mut s, Command::DclKoeo { max_blocks: Some(n as usize - 1) });
    assert_eq!(str_of(&r, "outcome"), Some("not_finished"), "{r:?}");
}

/// The link after KOEO and after command 80, in the model (X1L at 2400): command 80 (pause) alone
/// stops the frames (timeout) and the link stays in CART mode; after dcl_koeo the module stays in
/// CART mode for a while, then restarts its link (UART mode) with no further command
/// (research §14.7: the self-test ends without command 25 latched, `22e3-22f7`).
#[test]
fn x1l_link_after_koeo_and_after_command_80() {
    let Some(mut s) = connected(&X1L_S) else { return };
    ok(&mut s, Command::DclBaud { baud: 2400 });
    ok(&mut s, Command::Snapshot { name: "2400".into() });
    let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
    assert_eq!(str_of(&r, "outcome"), Some("timeout"), "{r:?}");
    assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("cart"));
    ok(&mut s, Command::Restore { name: "2400".into() });

    assert_eq!(str_of(&ok(&mut s, Command::DclKoeo { max_blocks: None }), "outcome"), Some("ok"));
    ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(1.0)));
    assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("cart"));
    ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(2.0)));
    assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("uart"));
    let r = ok(&mut s, Command::DclHandshake);
    assert_eq!((str_of(&r, "outcome"), int(&r, "baud")), (Some("ok"), Some(19200)), "a new handshake brings the link back");
}

/// dcl_send (block plan) and dcl_pids answer a stall after the machine ran with an ok response and
/// its outcome, and are logged, as dcl_command is: command 80 (pause) written word by word stops
/// the frames, and a PID read after it times out. Twice from the same image, the same responses
/// and the same machine.
#[test]
fn send_and_pids_failures_after_running_are_logged() {
    let run = || -> Option<(Vec<Value>, u64, Vec<Value>)> {
        let mut s = connected(&X1L_S)?;
        let t = s.now_s();
        let a = ok(&mut s, Command::DclSend(DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x180), Some(0)], rows: Vec::new(), blocks: 3 }));
        assert!(s.now_s() > t);
        let t = s.now_s();
        let b = ok(&mut s, Command::DclPids { rows: vec![vec![1]] });
        assert!(s.now_s() > t);
        Some((vec![a, b], s.cpu().unwrap().states, s.log().to_vec()))
    };
    let Some((r, states, log)) = run() else { return };
    assert_eq!((str_of(&r[0], "outcome"), str_of(&r[1], "outcome")), (Some("timeout"), Some("timeout")), "{r:?}");
    let names: Vec<&str> = log.iter().map(|c| str_of(c, "cmd").unwrap()).collect();
    assert_eq!(names[names.len() - 2..], ["dcl_send", "dcl_pids"]);
    assert_eq!((r, states, log), run().unwrap());
}

/// DCL commands run the machine as `run` does: the table and function lookups the strategy makes
/// meanwhile are recorded (the handshake's and the code read's).
#[test]
fn dcl_commands_record_lookups() {
    let total = |s: &mut Session| -> i64 {
        let l = ok(s, Command::Lookups);
        ["tables", "functions"].iter().flat_map(|k| list(&l, k).iter().map(|h| int(h, "count").unwrap())).sum()
    };
    let Some(mut s) = session(X1L) else { return };
    ok(&mut s, Command::DclAttach);
    assert_eq!(total(&mut s), 0);
    ok(&mut s, Command::DclHandshake);
    let a = total(&mut s);
    assert!(a > 0, "lookups during the handshake");
    ok(&mut s, Command::DclFaults);
    assert!(total(&mut s) > a, "lookups during the code read");
}

/// ram_list reads the self-test list only up to the profile's koeo_end (the bound of the
/// strategy's sending loop): with the end moved to 4 bytes after the start, X1L's list of six
/// codes shows its first four in RAM.
#[test]
fn ram_list_stops_at_koeo_end() {
    let text = include_str!("../../research/09-calibrations/b35a6967/ledger.toml");
    let from = "koeo_end      = { v = \"0x0396\",";
    assert_eq!(text.matches(from).count(), 1);
    let text = text.replacen(from, "koeo_end      = { v = \"0x0386\",", 1);
    let l = StrategyLedger::parse(&text, "research/09-calibrations/b35a6967/ledger.toml", &[], false).unwrap_or_else(|r| panic!("{r}"));
    let Some(rom) = common::required(X1L) else { return };
    let mut s = Session::with_registry(Registry::from_ledgers(vec![l]));
    s.execute(Command::Load { path: X1L.into(), image: rom }).unwrap();
    ok(&mut s, Command::DclAttach);
    ok(&mut s, Command::DclHandshake);
    ok(&mut s, Command::DclBaud { baud: 2400 });
    let r = ok(&mut s, Command::DclKoeo { max_blocks: Some(40) });
    assert_eq!(codes(&r, "codes"), [22, 26, 23, 79, 85, 87]);
    assert_eq!(codes(&r, "ram_list"), [22, 26, 23, 79]);
}
