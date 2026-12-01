//! The DCL link through the session (docs/plans/dcl.md): every `dcl_*` command on the two
//! profiled strategies, X1L (81C62 group, 19200 baud after Go CART) and CBAZA ZA0 (81C65 group,
//! 9600), against what `tests/dcl_link.rs` proves with the bare client and what the part-2 research
//! ran (research/06-diagnostics/dcl-research/resolved/, verify.md overriding the others): code
//! reads, KOEO and KOER at every rate, the hold and silent hosts, the restart once command 25
//! stops, PID values with units, decoded command replies and error bits, the paused link; the
//! refusals on A9L and on a DCL strategy whose ledger has no profile; and determinism (the same
//! commands twice, and a snapshot restored).
//!
//! ZA0's self-test line is A/D channel 11, which the model powers on at 512 counts, a request
//! (verify.md §1.1). `dcl_attach` opens it; these tests also set it open (1023) explicitly
//! wherever ZA0 runs a self-test, and set 512 explicitly where they pin the requested line.

#[path = "common/mod.rs"]
mod common;

use std::path::PathBuf;
use std::sync::OnceLock;

use eec_emu::dcl::ECHO_MODULE_ID;
use eec_emu::ledger::{Registry, StrategyLedger};
use eec_emu::dcl::Numberless;
use eec_emu::power::{KeyPosition, ModulePower, PowerEvent, Release};
use eec_emu::session::{Command, DclMessage, RunLength, Session, Value};

const X1L: &str = "b35a6967/roms/X1L.bin";
const ZA0: &str = "CBAZA/roms/ZA0.BIN";
const A9L: &str = "GUFB/roms/A9L.bin";
/// GHAJ0 (Escort RS Cosworth): DCL on in its calibration, but its ledger is a stub.
const ANTI: &str = "GHAJ0/roms/ANTI.bin";

/// The research ledgers, loaded once.
fn registry() -> &'static std::sync::Arc<Registry> {
    static R: OnceLock<std::sync::Arc<Registry>> = OnceLock::new();
    R.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/09-calibrations");
        Registry::load_dir(&root).unwrap_or_else(|e| panic!("{}", e.iter().map(|r| r.to_string()).collect::<String>()))
    })
}

/// A session over the research ledgers with `rel` loaded; `None` without the corpus.
fn session(rel: &str) -> Option<Session> {
    let rom = common::required(rel)?;
    let mut s = Session::with_registry((registry()).clone());
    s.execute(Command::Load { path: rel.into(), image: rom, layout: None }).unwrap();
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

/// ZA0's self-test line open (A/D channel 11 above 855 counts; verify.md §2).
const STI_OPEN: u16 = 1023;
/// The four CART rates.
const RATES: [u32; 4] = [19200, 9600, 4800, 2400];
/// The self-test lists: X1L with its inputs at their power-on values, ZA0 with its line open
/// (koeo19200.md §1, verify.md §1.2); the KOER lists with PIP at 1500 rpm (koer.md §3).
const X1L_KOEO: [i64; 6] = [22, 26, 23, 79, 85, 87];
const ZA0_KOEO: [i64; 9] = [159, 121, 334, 539, 552, 553, 556, 564, 563];
const X1L_KOER: [i64; 8] = [21, 26, 23, 42, 18, 13, 77, 74];

fn koeo_list(st: &Strategy) -> &'static [i64] {
    if st.path == X1L {
        &X1L_KOEO
    } else {
        &ZA0_KOEO
    }
}

fn koeo(max_blocks: Option<usize>) -> Command {
    Command::DclKoeo { max_blocks, numberless: None }
}

fn run(s: &mut Session, secs: f64) -> Value {
    ok(s, Command::Run(RunLength::Seconds(secs)))
}

/// Load and, on ZA0, open the self-test line from power-on.
fn loaded(st: &Strategy) -> Option<Session> {
    let mut x = session(st.path)?;
    if st.path == ZA0 {
        ok(&mut x, Command::SetAd { channel: 11, counts: STI_OPEN });
    }
    Some(x)
}

/// Load (ZA0: the line open), attach, handshake, and change to `rate`.
fn connected_at(st: &Strategy, rate: u32) -> Option<Session> {
    let mut x = loaded(st)?;
    ok(&mut x, Command::DclAttach);
    let h = ok(&mut x, Command::DclHandshake);
    assert_eq!((str_of(&h, "outcome"), int(&h, "baud")), (Some("ok"), Some(st.baud)), "{}: {h:?}", st.path);
    if rate as i64 != st.baud {
        let b = ok(&mut x, Command::DclBaud { baud: rate });
        assert_eq!((str_of(&b, "outcome"), int(&b, "baud")), (Some("ok"), Some(rate as i64)), "{}: {b:?}", st.path);
    }
    Some(x)
}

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
        // The CART is on the board from the load (scan-tool plan SC2a): the strategy set it up at
        // start-up, and plugging the host in leaves the module running.
        assert!(s.cpu().unwrap().bus.cart().is_some(), "the board carries the CART");
        ok(&mut s, Command::Run(eec_emu::session::RunLength::Seconds(0.5)));
        let a = ok(&mut s, Command::DclAttach);
        assert!(a.get("time_s").and_then(Value::as_f64).unwrap() >= 0.5, "attach does not power the module on again");
        let link = a.get("link").unwrap();
        assert_eq!((str_of(link, "page"), str_of(link, "mode")), (Some("0x0900"), Some("uart")), "the CART as the strategy's start-up left it");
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
        assert!(s.cpu().unwrap().bus.cart().is_some(), "the host unplugs; the CART stays on the board");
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
        assert_eq!(r.get("unknown"), None);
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
/// table, and 0x81, are refused, and so is a rate dcl_baud does not know.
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
        assert!(refused(&mut s, Command::DclBaud { baud: 38400 }).contains("dcl_baud: baud is 2400, 4800, 9600 or 19200, not 38400"));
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
                assert_eq!((str_of(v, "name"), str_of(v, "name_label"), str_of(v, "unit")), (Some("engine speed (N)"), Some("FACT"), Some("rpm")));
                assert_eq!((int(v, "raw"), v.get("value")), (Some(0), Some(&Value::Num(0.0))), "engine stopped");
            }
            if pid == 0x11 {
                assert_eq!((str_of(v, "unit"), str_of(v, "scale_label")), (Some("V"), Some("INFERENCE")), "VBAT: volts depend on the input divider");
            }
            // The A/D results (word >> 6 at 0x010A-0x011E).
            if flags == 0x86 && (0x010A..=0x011E).contains(&lo) {
                assert_eq!(int(v, "raw"), Some(((cpu.bus.peek16(lo) >> 6) & 0xFFF) as i64), "{}: PID {pid:02X}", st.path);
                ad += 1;
            }
        }
        assert_eq!(ad, 24, "{}: A/D values checked (09 in eight frames, 06 and 05 in eight)", st.path);
        let names: Vec<_> = values.iter().filter(|v| int(v, "pid") == Some(9)).map(|v| str_of(v, "name")).collect();
        assert!(names.iter().all(|n| *n == Some("ITP: A/D channel 7 (throttle position)")), "{names:?}");
    }
    // ZA0 stores 6 PIDs per row (research §7).
    let Some(mut s) = connected(&ZA0_S) else { return };
    let t = s.now_s();
    assert_eq!(refused(&mut s, Command::DclPids { rows: vec![vec![1, 2, 3, 4, 5, 6, 7]] }), "dcl_pids: a row of 7 PIDs; this strategy stores 6 per frame");
    assert_eq!(s.now_s(), t);
}

/// Code reads and KOEO at every rate on both strategies (koeo19200.md §1, §5-§6; verify.md §1.2,
/// §1.4): dcl_faults gives X1L code 15 and ZA0 code 512, dcl_koeo the whole list, equal to the list
/// in RAM, with the hold host. 15 and 512 are the Keep-Alive Memory codes of a cold start: the
/// model's KAM fails its signature check at every power-on (X1L `3b97-3bc2`, ZA0 `5258-5270` set
/// Rde bit 6), and while that bit is set the list builder sends only that code (X1L `2528-253d`,
/// ZA0 `2e0e-2e17`; commands.md §2, row 02). The rates are pinned on that list. At 19200 nibble 4 frames lose their number in every phase on both
/// strategies (ZA0 with its line open); at 4800 and 2400 never. Each rate from a fresh power-on:
/// once 25 stops the module blocks KOEO until a power-on.
#[test]
fn faults_and_koeo_at_every_rate() {
    for (st, code) in [(&X1L_S, 15), (&ZA0_S, 512)] {
        std::thread::scope(|sc| {
            for rate in RATES {
                sc.spawn(move || {
                    let Some(mut s) = connected_at(st, rate) else { return };
                    let what = format!("{} at {rate}", st.path);
                    let r = ok(&mut s, Command::DclFaults);
                    assert_eq!((str_of(&r, "outcome"), int(&r, "baud")), (Some("ok"), Some(rate as i64)), "{what}");
                    let mut c = codes(&r, "codes");
                    c.dedup();
                    assert_eq!(c, [code], "{what}");
                    let k = ok(&mut s, koeo(None));
                    assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), k.get("accepted")), (Some("ok"), Some("koeo"), Some(&Value::Bool(true))), "{what}: {k:?}");
                    assert_eq!(codes(&k, "codes"), koeo_list(st), "{what}");
                    assert_eq!(codes(&k, "ram_list"), koeo_list(st), "{what}");
                    assert_eq!((str_of(&k, "numberless"), str_of(&k, "release")), (Some("hold"), Some("restart")), "{what}");
                    let lost = int(&k, "numberless_frames").unwrap();
                    match rate {
                        19200 => assert!(lost > 0, "{what}: no frame lost its number"),
                        4800 | 2400 => assert_eq!(lost, 0, "{what}"),
                        _ => {}
                    }
                    let t = k.get("self_test").unwrap();
                    assert_eq!((t.get("koeo_running"), t.get("koeo_blocked")), (Some(&Value::Bool(true)), Some(&Value::Bool(false))), "{what}");
                    // The raw path sends the self-test token at the same rate with no remark.
                    let r = ok(&mut s, Command::DclSend(DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x425), Some(0)], rows: Vec::new(), blocks: 1 }));
                    assert_eq!((str_of(&r, "outcome"), r.get("unknown")), (Some("ok"), None), "{what}");
                });
            }
        });
    }
}

/// The silent host (nothing in a frame with no frame number) is an explicit option of dcl_koeo:
/// with it the block's command words fail, 25 is not latched and the module restarts its link
/// (koeo19200.md §4-§5; verify.md §1.2: X1L 19200 nibble 4 in every phase, ZA0 at 19200 and 9600
/// nibble 4 with its line open). The option is logged and replays.
#[test]
fn silent_host_restarts_the_module() {
    for (st, rate) in [(&X1L_S, 19200), (&ZA0_S, 19200)] {
        let Some(mut s) = connected_at(st, rate) else { return };
        let k = ok(&mut s, Command::DclKoeo { max_blocks: None, numberless: Some(Numberless::Silent) });
        assert_eq!((str_of(&k, "outcome"), str_of(&k, "numberless")), (Some("module_restarted"), Some("silent")), "{}: {k:?}", st.path);
        assert!(int(&k, "numberless_frames").unwrap() > 0, "{}: {k:?}", st.path);
        assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("uart"));
        let last = s.log().last().unwrap().clone();
        assert_eq!((str_of(&last, "cmd"), str_of(&last, "numberless")), (Some("dcl_koeo"), Some("silent")));
    }
}

/// Once command 25 stops after the self-test started, both strategies re-initialise (CART back in
/// UART mode) and block KOEO until a power-on (koeo19200.md §6; verify.md §1.4, §3.1: X1L 0.25 s
/// at 19200 to 1.34 s at 2400; ZA0 with its line open 0.73 s at 9600, 1.34 s at 2400). dcl_koeo
/// says so before it sends; reset brings KOEO back.
#[test]
fn restart_after_25_stops_and_koeo_blocked_until_power_on() {
    for st in [&X1L_S, &ZA0_S] {
        for rate in [st.baud as u32, 2400] {
            let what = format!("{} at {rate}", st.path);
            let Some(mut s) = connected_at(st, rate) else { return };
            let k = ok(&mut s, koeo(None));
            assert_eq!((str_of(&k, "outcome"), str_of(&k, "release")), (Some("ok"), Some("restart")), "{what}: {k:?}");
            // Silent blocks after the list (the block under way when dcl_koeo returned still
            // carries 25): the module restarts 0.25-1.34 s after 25 stops.
            run(&mut s, 3.0);
            assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("uart"), "{what}");
            let h = ok(&mut s, Command::DclHandshake);
            assert_eq!(str_of(&h, "outcome"), Some("ok"), "{what}: a new handshake brings the link back");
            let (t, log) = (s.now_s(), s.log().len());
            let e = refused(&mut s, koeo(None));
            assert!(e.starts_with("dcl_koeo: command 25 starts no self-test: test flags 0x002A = 0x1"), "{what}: {e}");
            assert!(e.ends_with(", bit 4 set (KOEO blocked until a power-on; the strategy sets it when a self-test ends or is aborted); send reset"), "{what}: {e}");
            assert_eq!((s.now_s(), s.log().len()), (t, log), "refusals run nothing and are not logged");
            ok(&mut s, Command::Reset);
            ok(&mut s, Command::DclHandshake);
            let k = ok(&mut s, koeo(None));
            assert_eq!(codes(&k, "codes"), koeo_list(st), "{what}: after reset");
        }
    }
    // The next command after dcl_koeo finds the link restarted (X1L at 19200: 0.25 s).
    let Some(mut s) = connected_at(&X1L_S, 19200) else { return };
    ok(&mut s, koeo(None));
    let r = ok(&mut s, Command::DclPids { rows: vec![vec![1]] });
    assert_eq!(str_of(&r, "outcome"), Some("module_restarted"), "{r:?}");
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
            ("dcl_koeo", koeo(None)),
            ("dcl_frames", Command::DclFrames { last: None }),
        ]
    };
    let Some(rom) = common::required(A9L) else { return };
    let mut gufb_only = Session::with_registry((common::gufb_only()).clone());
    gufb_only.execute(Command::Load { path: A9L.into(), image: rom, layout: None }).unwrap();
    let mut cases = vec![(gufb_only, "no strategy has one (verified: A9L (GUFB family))".to_string())];
    for rel in [A9L, ANTI] {
        let Some(mut s) = session(rel) else { return };
        let describe = str_of(s.execute(Command::Info).as_ref().unwrap().get("definition_match").unwrap(), "text").unwrap().to_string();
        cases.push((s, format!("this image's strategy is not 7af4e252 (BABY), CBAZA (CBAZA), GTAS4 (1GAA) or b35a6967 (X1L) ({describe})")));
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
        let l = registry().strategy(key).map(|s| match s {
            eec_emu::ledger::Strategy::Ledger(l) => l,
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
            assert_eq!(read(&common::member_path(&l.source, &m.image)).unwrap(), want, "{key} {}", m.id);
        }
    }
}

/// A protocol failure after the machine ran is an ok response with its outcome, and it is logged,
/// so a replay runs it too: command 80 (pause: CCR 0x40, interrupt off; commands.md §5) stops the
/// frames, so the block that would run it never completes, and the outcome is paused, with the
/// ways back the profile names. Twice from the same image, the same response and the same
/// machine.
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
    assert_eq!(
        (str_of(&r, "outcome"), str_of(&r, "message")),
        (Some("paused"), Some("the module paused its CART (CCR 0x40, bit 6) and serves no link until it re-initialises: a power-on (reset), or the self-test line requested and released (HSI3 low, then high: set_hsi)")),
        "{r:?}"
    );
    assert_eq!(str_of(&r, "handler"), Some("0x4232"));
    assert_eq!(str_of(r.get("command").unwrap(), "reply"), Some("none"));
    assert_eq!(str_of(log.last().unwrap(), "cmd"), Some("dcl_command"));
    let again = run().unwrap();
    assert_eq!((r, states, log), again);
}

/// Every CBAZA member, not only ZA0 (the image the research read), answers the handshake at 9600,
/// sends trouble codes over DCL at 9600, and sends its self-test list at 9600 with its self-test
/// line open, equal to the list in RAM.
#[test]
fn every_cbaza_member_answers_at_the_profile_rates() {
    let l = match registry().strategy("v3-55916edcdf4a3345").unwrap() {
        eec_emu::ledger::Strategy::Ledger(l) => l,
        _ => unreachable!(),
    };
    assert_eq!(l.members.len(), 9);
    for m in &l.members {
        let Some(mut s) = session(&common::member_path(&l.source, &m.image)) else { return };
        ok(&mut s, Command::SetAd { channel: 11, counts: STI_OPEN });
        ok(&mut s, Command::DclAttach);
        let h = ok(&mut s, Command::DclHandshake);
        assert_eq!((str_of(&h, "outcome"), int(&h, "echo"), int(&h, "baud")), (Some("ok"), Some(1), Some(9600)), "{}: {h:?}", m.id);
        let f = ok(&mut s, Command::DclFaults);
        assert_eq!(str_of(&f, "outcome"), Some("ok"), "{}", m.id);
        assert!(!list(&f, "codes").is_empty(), "{}: no code", m.id);
        let k = ok(&mut s, koeo(None));
        assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), k.get("accepted")), (Some("ok"), Some("koeo"), Some(&Value::Bool(true))), "{}: {k:?}", m.id);
        let c = codes(&k, "codes");
        assert!(!c.is_empty(), "{}", m.id);
        assert_eq!(c, codes(&k, "ram_list"), "{}", m.id);
    }
}

/// KOER: dcl_koeo with the engine running (PIP at 1500 rpm: X1L 3 pulses per revolution, ZA0 4)
/// runs the Engine Running self-test the strategy's flags predict (koer.md §2), at every rate, and
/// stops once the self-test is at its code-output step. X1L sends 21 26 23 42 18 13 77 74 at step
/// 0x16. ZA0 takes one of two paths on its MAF input (A/D 6): at the model's power-on value (512
/// counts) the short path, 159 at step 0x28; with the MAF in range (192 counts) the long path, 116
/// 121 172 213 334 411 543 at step 0x18 (koer.md §3). Each list equals the list in RAM. No frame
/// loses its number (KOER runs no RAM test).
fn koer_at_every_rate(st: &'static Strategy, maf: Option<u16>, want: &'static [i64], index: i64) {
    std::thread::scope(|sc| {
        for rate in RATES {
            sc.spawn(move || {
                let what = format!("{} KOER at {rate}", st.path);
                let Some(mut s) = loaded(st) else { return };
                if let Some(counts) = maf {
                    ok(&mut s, Command::SetAd { channel: 6, counts });
                }
                ok(&mut s, Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(if st.path == X1L { 3 } else { 4 }) });
                ok(&mut s, Command::DclAttach);
                run(&mut s, 3.0);
                ok(&mut s, Command::DclHandshake);
                if rate as i64 != st.baud {
                    ok(&mut s, Command::DclBaud { baud: rate });
                }
                let k = ok(&mut s, koeo(None));
                assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), k.get("accepted")), (Some("ok"), Some("koer"), Some(&Value::Bool(true))), "{what}: {k:?}");
                assert_eq!(codes(&k, "codes"), want, "{what}");
                assert_eq!(codes(&k, "ram_list"), want, "{what}");
                assert_eq!(int(&k, "numberless_frames"), Some(0), "{what}");
                let t = k.get("self_test").unwrap();
                assert_eq!((t.get("koer_running"), int(t, "test_index")), (Some(&Value::Bool(true)), Some(index)), "{what}");
            });
        }
    });
}

#[test]
fn x1l_koer_at_every_rate() {
    koer_at_every_rate(&X1L_S, None, &X1L_KOER, 0x16);
}

/// ZA0's short path (its MAF at the model's power-on value).
#[test]
fn za0_koer_at_every_rate() {
    koer_at_every_rate(&ZA0_S, None, &[159], 0x28);
}

/// ZA0's long path, with the MAF in range (A/D 6 = 192 counts).
#[test]
fn za0_koer_with_the_maf_in_range() {
    koer_at_every_rate(&ZA0_S, Some(192), &[116, 121, 172, 213, 334, 411, 543], 0x18);
}

/// ZA0 checks the vehicle speed before KOER starts (`2c02-2c10`: the speed byte `[047D]` above
/// its calibration limit, a check its calibration turns on) and, when it fails, sets test-flags
/// bit 3 (`2c2f`) without starting KOER. dcl_koeo, which predicted KOER, says so when no list
/// comes, and the next one is refused naming the bit. X1L sets no bit before KOER starts.
#[test]
fn za0_koer_refused_above_its_speed_limit() {
    let Some(mut s) = loaded(&ZA0_S) else { return };
    ok(&mut s, Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(4) });
    ok(&mut s, Command::SetHsiWave { pin: 5, hz: 66.67 });
    ok(&mut s, Command::DclAttach);
    run(&mut s, 7.0);
    ok(&mut s, Command::DclHandshake);
    let k = ok(&mut s, koeo(Some(40)));
    assert_eq!((str_of(&k, "outcome"), str_of(&k, "test")), (Some("not_finished"), Some("koer")), "{k:?}");
    assert_eq!(str_of(&k, "message"), Some("no self-test list came within 40 blocks: the strategy set test-flags bit 3 (KOER blocked until a power-on) without starting it"));
    let t = k.get("self_test").unwrap();
    assert_eq!((t.get("koer_blocked"), t.get("koer_running")), (Some(&Value::Bool(true)), Some(&Value::Bool(false))));
    let e = refused(&mut s, koeo(None));
    assert!(e.ends_with(", bit 3 set (KOER blocked until a power-on; the strategy sets it when a self-test ends or is aborted; some strategies also set it when a check before KOER starts fails, ZA0 at 2c2f); send reset"), "{e}");
}

/// With the self-test line requested the module does not re-initialise once command 25 stops: the
/// line and the command share one request bit (X1L `22e6`, ZA0 `2b8a`, `2ba7`), so the request
/// holds the test. dcl_koeo and dcl_command 25 say so (release "held"), and the link stays in
/// CART mode.
#[test]
fn the_requested_line_holds_the_self_test() {
    for st in [&X1L_S, &ZA0_S] {
        let what = st.path;
        let Some(mut s) = session(st.path) else { return };
        if st.path == X1L {
            ok(&mut s, Command::DclAttach);
            ok(&mut s, Command::SetHsi { pins: 0xF7 });
        } else {
            ok(&mut s, Command::SetAd { channel: 11, counts: 512 });
            ok(&mut s, Command::DclAttach);
        }
        ok(&mut s, Command::DclHandshake);
        let k = ok(&mut s, koeo(None));
        assert_eq!((str_of(&k, "outcome"), str_of(&k, "release")), (Some("ok"), Some("held")), "{what}: {k:?}");
        assert_eq!(k.get("sti").and_then(|v| v.get("request")), Some(&Value::Bool(true)));
        assert_eq!(codes(&k, "codes"), koeo_list(st), "{what}");
        run(&mut s, 3.0);
        assert_eq!(link_mode(&mut s).0.as_deref(), Some("cart"), "{what}");
        let r = ok(&mut s, Command::DclCommand { code: 0x25, nibble: 4, param: 0 });
        assert_eq!(str_of(r.get("self_test").unwrap(), "release"), Some("held"), "{what}: {r:?}");
        run(&mut s, 3.0);
        assert_eq!(str_of(&ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 }), "outcome"), Some("ok"), "{what}");
    }
}

/// KOER after a code read: X1L's list-ready flag is left set by command 26, so the KOER list goes
/// out as it fills (koer.md §5.3, run S4: 21 26 23 from 28 s after entry). dcl_koeo still returns
/// the whole list: it waits for the code-output step (verify.md §3.2).
#[test]
fn koer_after_a_code_read_is_whole() {
    let Some(mut s) = loaded(&X1L_S) else { return };
    ok(&mut s, Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(3) });
    ok(&mut s, Command::DclAttach);
    run(&mut s, 3.0);
    ok(&mut s, Command::DclHandshake);
    ok(&mut s, Command::DclBaud { baud: 2400 });
    ok(&mut s, Command::DclFaults);
    let k = ok(&mut s, koeo(None));
    assert_eq!((str_of(&k, "outcome"), str_of(&k, "test"), codes(&k, "codes")), (Some("ok"), Some("koer"), X1L_KOER.to_vec()), "{k:?}");
}

/// What command 25 starts is the strategy's choice, from its engine flags (koer.md §2): KOEO
/// stopped, KOER running, nothing in between (X1L at 500 rpm: Re2 bit 2 set; ZA0 at 350 rpm).
/// dcl_koeo refuses the last before it sends.
#[test]
fn self_test_branch_from_the_engine_flags() {
    for (st, rpm, ppr) in [(&X1L_S, 500.0, 3), (&ZA0_S, 350.0, 4)] {
        let Some(mut s) = loaded(st) else { return };
        ok(&mut s, Command::SetPipRpm { rpm, pips_per_rev: Some(ppr) });
        ok(&mut s, Command::DclAttach);
        run(&mut s, 3.0);
        ok(&mut s, Command::DclHandshake);
        let e = refused(&mut s, koeo(None));
        assert!(e.starts_with("dcl_koeo: the engine is turning below the speed this strategy runs KOER at (engine flags 0x00E"), "{}: {e}", st.path);
        assert!(e.ends_with(": bit 7 clear, bit 2 set), so command 25 starts no self-test"), "{e}");
    }
}

/// Command 25 through dcl_command: two blocks. With the engine stopped the dispatcher starts KOEO
/// at once (X1L `2356-235c`: no hold time on the KOEO branch), so the response says the module will
/// re-initialise once 25 stops, and the next command finds it restarted (koer.md S2, verify.md §4).
/// With the engine between the KOEO and KOER speeds (X1L at 500 rpm) no self-test starts.
#[test]
fn command_25_through_dcl_command() {
    for rate in [19200, 2400] {
        let Some(mut s) = connected_at(&X1L_S, rate) else { return };
        let r = ok(&mut s, Command::DclCommand { code: 0x25, nibble: 4, param: 0 });
        let t = r.get("self_test").unwrap();
        assert_eq!((t.get("koeo_running"), str_of(t, "release")), (Some(&Value::Bool(true)), Some("restart")), "{rate}: {r:?}");
        assert_eq!(str_of(r.get("command").unwrap(), "reply"), Some("codes"));
        let r = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
        assert_eq!(str_of(&r, "outcome"), Some("module_restarted"), "{rate}: {r:?}");
    }
    let Some(mut s) = loaded(&X1L_S) else { return };
    ok(&mut s, Command::SetPipRpm { rpm: 500.0, pips_per_rev: Some(3) });
    ok(&mut s, Command::DclAttach);
    run(&mut s, 3.0);
    ok(&mut s, Command::DclHandshake);
    let r = ok(&mut s, Command::DclCommand { code: 0x25, nibble: 4, param: 0 });
    assert_eq!(str_of(r.get("self_test").unwrap(), "release"), Some("not_started"), "{r:?}");
    assert_eq!(str_of(&ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 }), "outcome"), Some("ok"));
}

/// ZA0 with its self-test line at the model's power-on value (512 counts, set explicitly before
/// the module runs): the strategy reads a request and runs KOEO from power-up with no command 25
/// (koer.md §0, run H2; verify.md §1.1). This pins the model default. Without it the board's line
/// is open from the load (scan-tool plan SC2a).
#[test]
fn cbaza_sti_default_starts_koeo() {
    let Some(mut s) = session(ZA0) else { return };
    ok(&mut s, Command::SetAd { channel: 11, counts: 512 });
    let a = ok(&mut s, Command::DclAttach);
    let sti = a.get("sti").unwrap();
    assert_eq!((str_of(sti, "input"), int(sti, "level"), sti.get("request")), (Some("A/D 11"), Some(512), Some(&Value::Bool(true))));
    ok(&mut s, Command::DclHandshake);
    run(&mut s, 8.0);
    let r = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
    assert_eq!(r.get("self_test").unwrap_or(&Value::Null), &Value::Null);
    let cpu = s.cpu().unwrap();
    assert_eq!(cpu.bus.peek8(0x2A) & 0x40, 0x40, "KOEO running (R2a bit 6)");
    let list: Vec<i64> = (0..10u16).map(|i| cpu.bus.peek16(0x72A + 2 * i)).take_while(|&w| w != 0).map(|w| format!("{w:x}").parse().unwrap()).collect();
    assert_eq!(list, ZA0_KOEO);
    // Without the explicit value the line is open from the load.
    let Some(mut s) = session(ZA0) else { return };
    let a = ok(&mut s, Command::DclAttach);
    let sti = a.get("sti").unwrap();
    assert_eq!((int(sti, "level"), sti.get("request")), (Some(1023), Some(&Value::Bool(false))));
}

/// dcl_koeo stops at max_blocks: when the list has not come in two blocks alike by then, the
/// outcome is not_finished (not ok with no codes), and the command is logged.
#[test]
fn koeo_not_finished_within_max_blocks() {
    let Some(mut s) = connected_at(&ZA0_S, 9600) else { return };
    ok(&mut s, Command::Snapshot { name: "linked".into() });
    let r = ok(&mut s, koeo(Some(10)));
    assert_eq!((str_of(&r, "outcome"), str_of(&r, "message"), int(&r, "blocks")), (Some("not_finished"), Some("no self-test list came within 10 blocks"), Some(10)), "{r:?}");
    assert!(list(&r, "codes").is_empty());
    assert_eq!(str_of(s.log().last().unwrap(), "cmd"), Some("dcl_koeo"));
    ok(&mut s, Command::Restore { name: "linked".into() });
    // The full run: ok, the same session.
    let r = ok(&mut s, koeo(None));
    assert_eq!(str_of(&r, "outcome"), Some("ok"));
    let n = int(&r, "blocks").unwrap();
    // One block short of the stop: the list came once (or not at all), and is not taken as whole.
    let Some(mut s) = connected_at(&ZA0_S, 9600) else { return };
    let r = ok(&mut s, koeo(Some(n as usize - 1)));
    assert_eq!(str_of(&r, "outcome"), Some("not_finished"), "{r:?}");
    assert!(refused(&mut s, koeo(Some(0))).contains("max_blocks must be 1 to 2000"));
}

/// Command 80 pauses the link (CCR 0x40); later DCL commands are refused at once naming the ways
/// back, and from a fresh link with the engine stopped both bring it back (commands.md §5): a
/// power-on (reset), and the self-test line requested for a second and released (X1L HSI3 low
/// then high; ZA0 A/D 11 below 559 counts then open), which starts KOEO and, released,
/// re-initialises the module; then a new handshake works.
#[test]
fn command_80_pauses_and_the_ways_back() {
    for st in [&X1L_S, &ZA0_S] {
        let Some(mut s) = connected_at(st, st.baud as u32) else { return };
        ok(&mut s, Command::Snapshot { name: "linked".into() });
        let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        assert_eq!(str_of(&r, "outcome"), Some("paused"), "{r:?}");
        let d = ok(&mut s, Command::Info).get("dcl").cloned().unwrap();
        assert_eq!((str_of(&d, "mode"), int(&d, "ccr")), (Some("cart"), Some(0x40)));
        let e = refused(&mut s, Command::DclFaults);
        assert!(e.starts_with("dcl_faults: the module paused its CART (CCR 0x40, bit 6)"), "{e}");
        let e = refused(&mut s, Command::DclSend(DclMessage::Block { words: [Some(1), Some(0xFFF), Some(0x103), Some(0)], rows: Vec::new(), blocks: 1 }));
        assert!(e.starts_with("dcl_send: the module paused its CART"), "{e}");
        let e = refused(&mut s, Command::DclSend(DclMessage::Uart { bytes: ECHO_MODULE_ID.to_vec(), listen_s: 0.5 }));
        assert!(e.starts_with("dcl_send: the module paused its CART"), "{e}");
        assert!(refused(&mut s, Command::DclHandshake).starts_with("dcl_handshake: the module paused its CART"));
        // The self-test line, requested and released.
        if st.path == X1L {
            ok(&mut s, Command::SetHsi { pins: 0xF7 });
            run(&mut s, 1.0);
            ok(&mut s, Command::SetHsi { pins: 0xFF });
        } else {
            ok(&mut s, Command::SetAd { channel: 11, counts: 0 });
            run(&mut s, 1.0);
            ok(&mut s, Command::SetAd { channel: 11, counts: STI_OPEN });
        }
        run(&mut s, 0.5);
        assert_eq!(str_of(ok(&mut s, Command::Info).get("dcl").unwrap(), "mode"), Some("uart"), "{}", st.path);
        assert_eq!(str_of(&ok(&mut s, Command::DclHandshake), "outcome"), Some("ok"), "{}", st.path);
        // A power-on.
        ok(&mut s, Command::Restore { name: "linked".into() });
        ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        ok(&mut s, Command::Reset);
        assert_eq!(str_of(&ok(&mut s, Command::DclHandshake), "outcome"), Some("ok"), "{}", st.path);
    }
}

/// Cycle the strategy's self-test line: requested for `hold_s`, then released, then 0.5 s.
fn sti_cycle(s: &mut Session, st: &Strategy, hold_s: f64) {
    if st.path == X1L {
        ok(s, Command::SetHsi { pins: 0xF7 });
        run(s, hold_s);
        ok(s, Command::SetHsi { pins: 0xFF });
    } else {
        ok(s, Command::SetAd { channel: 11, counts: 0 });
        run(s, hold_s);
        ok(s, Command::SetAd { channel: 11, counts: STI_OPEN });
    }
    run(s, 0.5);
}

fn link_mode(s: &mut Session) -> (Option<String>, Option<i64>) {
    let d = ok(s, Command::Info).get("dcl").cloned().unwrap();
    (str_of(&d, "mode").map(str::to_string), int(&d, "ccr"))
}

/// The self-test line brings a paused link back only through the self-test it starts (X1L
/// `22e3-2300`, `2329-2368`; ZA0 `2b87-2ba7`, `2bd3-2c28`). After a KOEO has ended the strategy
/// blocks KOEO until a power-on (test flags bit 4), so the line starts nothing: the paused
/// message names only a power-on, with why, and a line cycle leaves the link paused. A reset
/// brings it back.
#[test]
fn pause_after_koeo_needs_a_power_on() {
    for st in [&X1L_S, &ZA0_S] {
        let what = st.path;
        let Some(mut s) = connected_at(st, 2400) else { return };
        assert_eq!(str_of(&ok(&mut s, koeo(None)), "outcome"), Some("ok"), "{what}");
        run(&mut s, 3.0);
        ok(&mut s, Command::DclHandshake);
        let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        let m = str_of(&r, "message").unwrap().to_string();
        assert_eq!(str_of(&r, "outcome"), Some("paused"), "{what}");
        assert!(m.starts_with("the module paused its CART (CCR 0x40, bit 6) and serves no link until it re-initialises: a power-on (reset) (the self-test line starts no self-test: test flags 0x002A = 0x1"), "{what}: {m}");
        assert!(m.ends_with(", bit 4 set (KOEO blocked until a power-on; the strategy sets it when a self-test ends or is aborted))"), "{what}: {m}");
        sti_cycle(&mut s, st, 1.5);
        assert_eq!(link_mode(&mut s), (Some("cart".into()), Some(0x40)), "{what}: still paused");
        assert!(refused(&mut s, Command::DclHandshake).starts_with("dcl_handshake: the module paused its CART"), "{what}");
        ok(&mut s, Command::Reset);
        assert_eq!(str_of(&ok(&mut s, Command::DclHandshake), "outcome"), Some("ok"), "{what}");
    }
}

/// With the engine running the line starts KOER only once the strategy's entry conditions hold
/// (X1L `233d-2347`, ZA0 `2bde-2bf1`: R2a bit 2 and timers; with PIP at 1500 rpm from power-on,
/// KOER starts 5.75-6 s after power-on), so the paused message says to hold it until KOER runs. Paused 3 s after power-on, a
/// 1 s cycle leaves the link paused, a 4 s hold brings it back (KOER runs, the release
/// re-initialises). Between the KOEO and KOER speeds the line starts nothing: a power-on only.
#[test]
fn pause_with_the_engine_running() {
    for st in [&X1L_S, &ZA0_S] {
        let what = st.path;
        let ppr = if st.path == X1L { 3 } else { 4 };
        let Some(mut s) = loaded(st) else { return };
        ok(&mut s, Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(ppr) });
        ok(&mut s, Command::DclAttach);
        run(&mut s, 3.0);
        ok(&mut s, Command::DclHandshake);
        let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        let m = str_of(&r, "message").unwrap();
        assert!(m.contains(", or the self-test line requested until KOER runs (test flags bit 5) and then released ("), "{what}: {m}");
        assert!(m.starts_with("the module paused its CART (CCR 0x40, bit 6) and serves no link until it re-initialises: a power-on"), "{what}: {m}");
        ok(&mut s, Command::Snapshot { name: "paused".into() });
        sti_cycle(&mut s, st, 1.0);
        assert_eq!(link_mode(&mut s), (Some("cart".into()), Some(0x40)), "{what}: 1 s starts no KOER");
        ok(&mut s, Command::Restore { name: "paused".into() });
        sti_cycle(&mut s, st, 4.0);
        assert_eq!(link_mode(&mut s).0.as_deref(), Some("uart"), "{what}: KOER ran and the release re-initialised");
        assert_eq!(str_of(&ok(&mut s, Command::DclHandshake), "outcome"), Some("ok"), "{what}");

        // Between the speeds.
        let Some(mut s) = loaded(st) else { return };
        ok(&mut s, Command::SetPipRpm { rpm: if st.path == X1L { 500.0 } else { 350.0 }, pips_per_rev: Some(ppr) });
        ok(&mut s, Command::DclAttach);
        run(&mut s, 7.0);
        ok(&mut s, Command::DclHandshake);
        let r = ok(&mut s, Command::DclCommand { code: 0x80, nibble: 1, param: 0 });
        let m = str_of(&r, "message").unwrap();
        assert!(m.contains("a power-on (reset) (the engine is turning below the speed this strategy runs KOER at (engine flags 0x00E"), "{what}: {m}");
        assert!(m.ends_with(": bit 7 clear, bit 2 set), so the self-test line starts no self-test)"), "{what}: {m}");
        assert!(!m.contains("requested"), "{what}: {m}");
        sti_cycle(&mut s, st, 4.0);
        assert_eq!(link_mode(&mut s), (Some("cart".into()), Some(0x40)), "{what}: still paused");
    }
}

/// Command 81 with parameter 0x40 (raw dcl_send; dcl_baud masks the rate and dcl_command refuses
/// 81) pauses the CART too: CCR 0x70 on X1L, 0x50 on ZA0, bit 6 set with the interrupt bit. The
/// session sees the pause, refuses the commands that need the link, and the line cycle brings it
/// back from a fresh link.
#[test]
fn command_81_with_0x40_pauses() {
    for (st, ccr) in [(&X1L_S, 0x70), (&ZA0_S, 0x50)] {
        let what = st.path;
        let Some(mut s) = connected_at(st, st.baud as u32) else { return };
        let r = ok(&mut s, Command::DclSend(DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x481), Some(0x040)], rows: Vec::new(), blocks: 2 }));
        assert_eq!(str_of(&r, "outcome"), Some("paused"), "{what}: {r:?}");
        assert!(str_of(&r, "message").unwrap().starts_with(&format!("the module paused its CART (CCR 0x{ccr:02X}, bit 6)")), "{what}: {r:?}");
        assert_eq!(link_mode(&mut s), (Some("cart".into()), Some(ccr)));
        let t = s.now_s();
        assert!(refused(&mut s, Command::DclFaults).starts_with(&format!("dcl_faults: the module paused its CART (CCR 0x{ccr:02X}, bit 6)")), "{what}");
        assert_eq!(s.now_s(), t);
        sti_cycle(&mut s, st, 1.0);
        assert_eq!(str_of(&ok(&mut s, Command::DclHandshake), "outcome"), Some("ok"), "{what}");
    }
}

/// dcl_send (block plan) and dcl_pids answer a failure after the machine ran with an ok response
/// and its outcome, and are logged, as dcl_command is: command 80 (pause) written word by word
/// pauses the link; a PID read straight after KOEO finds the module restarting (command 25
/// stopped). Twice from the same image, the same responses and the same machine.
#[test]
fn send_and_pids_failures_after_running_are_logged() {
    let run = || -> Option<(Vec<Value>, u64, Vec<Value>)> {
        let mut s = connected(&X1L_S)?;
        let t = s.now_s();
        ok(&mut s, Command::Snapshot { name: "linked".into() });
        let a = ok(&mut s, Command::DclSend(DclMessage::Block { words: [Some(0x001), Some(0xFFF), Some(0x180), Some(0)], rows: Vec::new(), blocks: 3 }));
        assert!(s.now_s() > t);
        ok(&mut s, Command::Restore { name: "linked".into() });
        ok(&mut s, koeo(None));
        let t = s.now_s();
        let b = ok(&mut s, Command::DclPids { rows: vec![vec![1]] });
        assert!(s.now_s() > t);
        Some((vec![a, b], s.cpu().unwrap().states, s.log().to_vec()))
    };
    let Some((r, states, log)) = run() else { return };
    assert_eq!((str_of(&r[0], "outcome"), str_of(&r[1], "outcome")), (Some("paused"), Some("module_restarted")), "{r:?}");
    let names: Vec<&str> = log.iter().map(|c| str_of(c, "cmd").unwrap()).collect();
    assert_eq!(names[names.len() - 2..], ["dcl_koeo", "dcl_pids"]);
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
    let text = std::fs::read_to_string(common::corpus().join("b35a6967/ledger.toml")).unwrap();
    let from = "koeo_end      = { v = \"0x0396\",";
    assert_eq!(text.matches(from).count(), 1);
    let text = text.replacen(from, "koeo_end      = { v = \"0x0386\",", 1);
    let l = StrategyLedger::parse(&text, "research/09-calibrations/b35a6967/ledger.toml", &[]).unwrap_or_else(|r| panic!("{r}"));
    let Some(rom) = common::required(X1L) else { return };
    let mut s = Session::with_registry((Registry::from_ledgers(vec![l])).clone());
    s.execute(Command::Load { path: X1L.into(), image: rom, layout: None }).unwrap();
    ok(&mut s, Command::DclAttach);
    ok(&mut s, Command::DclHandshake);
    ok(&mut s, Command::DclBaud { baud: 2400 });
    let r = ok(&mut s, koeo(Some(40)));
    assert_eq!(codes(&r, "codes"), X1L_KOEO);
    assert_eq!(codes(&r, "ram_list"), [22, 26, 23, 79]);
}

/// PID values decoded through the profile with their units (pids.md §3), against the inputs the
/// session drives (X1L and CBAZA have no engine plant: the PIP wave and the A/D inputs are the
/// plant): PID 01 reads the engine speed of the PIP wave (1500 rpm: sent 374-375, × 4 rpm); ECT
/// and ACT at 136 and 564 counts read 94 and 41 (× 2 °F, signed bytes); PID 08 sends the A/D
/// count of channel 11 (on ZA0, the self-test line: 1023 open). A PID past the strategy's table
/// is refused before anything runs.
#[test]
fn pids_with_units_against_the_pip_wave() {
    for (st, ppr, past) in [(&X1L_S, 3, 0x25u8), (&ZA0_S, 4, 0x3A)] {
        let Some(mut s) = loaded(st) else { return };
        ok(&mut s, Command::SetAd { channel: 8, counts: 136 });
        ok(&mut s, Command::SetAd { channel: 9, counts: 564 });
        ok(&mut s, Command::SetPipRpm { rpm: 1500.0, pips_per_rev: Some(ppr) });
        ok(&mut s, Command::DclAttach);
        run(&mut s, 5.0);
        ok(&mut s, Command::DclHandshake);
        let r = ok(&mut s, Command::DclPids { rows: vec![vec![0x01, 0x10, 0x0F, 0x08, 0x24]] });
        let values = list(&r, "values");
        let one = |pid: i64| values.iter().find(|v| int(v, "pid") == Some(pid)).unwrap_or_else(|| panic!("PID {pid:02X} in {r:?}"));
        let (rpm, ect, act, ad11, fmem) = (one(1), one(0x10), one(0x0F), one(0x08), one(0x24));
        let raw = int(rpm, "raw").unwrap();
        assert!((374..=375).contains(&raw), "{}: {rpm:?}", st.path);
        assert_eq!((rpm.get("value"), str_of(rpm, "unit"), str_of(rpm, "scale_label")), (Some(&Value::Num(raw as f64 * 4.0)), Some("rpm"), Some("FACT")));
        assert_eq!((int(ect, "raw"), ect.get("value"), str_of(ect, "unit")), (Some(94), Some(&Value::Num(188.0)), Some("degF")), "{}", st.path);
        assert_eq!((int(act, "raw"), act.get("value")), (Some(41), Some(&Value::Num(82.0))), "{}", st.path);
        let want = if st.path == ZA0 { STI_OPEN } else { 512 };
        assert_eq!((int(ad11, "raw"), ad11.get("value"), str_of(ad11, "unit"), str_of(ad11, "name_label")), (Some(want as i64), Some(&Value::Num(want as f64)), Some("A/D counts"), Some("INFERENCE")));
        // A bitmap: its set bits by name, no value.
        assert_eq!(fmem.get("value"), Some(&Value::Null));
        let bits = list(fmem, "bits");
        let raw = int(fmem, "raw").unwrap();
        assert_eq!(bits.len() as u32, (raw as u32 & 0xFC).count_ones(), "{}: {fmem:?}", st.path);
        let t = s.now_s();
        assert_eq!(refused(&mut s, Command::DclPids { rows: vec![vec![1, past]] }), format!("dcl_pids: PID 0x{past:02X} is past this strategy's PID table ({} entries); the strategy reads bytes there that are not a PID entry", past - 1));
        assert_eq!(s.now_s(), t);
    }
}

/// dcl_command decodes the reply words and the error word through the profile ([dcl.commands],
/// [dcl.error_bits]; commands.md §2, §7): after Go CART the error word is 0xAC1F (bits 0-4, 10, 11,
/// 13, 15: RAM execution locked and overrides off until 01); 01 clears it. Command 26 replies with
/// codes, 23 with the PID map entries, 22 with bytes.
#[test]
fn command_replies_and_error_bits_decoded() {
    for (st, code) in [(&X1L_S, 15), (&ZA0_S, 512)] {
        let Some(mut s) = connected_at(st, st.baud as u32) else { return };
        let r = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
        let status = list(&r, "blocks")[1].get("status").unwrap();
        assert_eq!(int(status, "error_word"), Some(0xAC1F), "{}", st.path);
        let bits: Vec<i64> = list(status, "error_bits").iter().map(|b| int(b, "bit").unwrap()).collect();
        assert_eq!(bits, [0, 1, 2, 3, 4, 10, 11, 13, 15]);
        assert_eq!((status.get("exec_locked"), status.get("overrides_gated")), (Some(&Value::Bool(true)), Some(&Value::Bool(true))));
        assert_eq!(str_of(&list(status, "error_bits")[8], "name"), Some("RAM execute locked: set with 0x8C0F when any lock bit (0-3, 10, 11) is set, and by start-up and Go CART"));
        let r = ok(&mut s, Command::DclCommand { code: 0x01, nibble: 1, param: 0 });
        assert_eq!(str_of(r.get("command").unwrap(), "meaning"), Some("clear the error word except bit 12 (error &= 0x1000)"));
        let r = ok(&mut s, Command::DclCommand { code: 0x03, nibble: 1, param: 0 });
        let status = list(&r, "blocks")[1].get("status").unwrap();
        assert_eq!((int(status, "error_word"), status.get("exec_locked"), status.get("overrides_gated")), (Some(0), Some(&Value::Bool(false)), Some(&Value::Bool(false))), "{}", st.path);
        // Codes.
        ok(&mut s, Command::DclFaults);
        let r = ok(&mut s, Command::DclCommand { code: 0x26, nibble: 4, param: 0 });
        let reply = r.get("reply").unwrap();
        assert_eq!(str_of(reply, "kind"), Some("codes"));
        let mut c = codes(reply, "codes");
        c.dedup();
        assert_eq!(c, [code], "{}", st.path);
        // The PID map read back.
        ok(&mut s, Command::DclPids { rows: vec![vec![0x01, 0x11, 0x09]] });
        let r = ok(&mut s, Command::DclCommand { code: 0x23, nibble: 4, param: 0 });
        let reply = r.get("reply").unwrap();
        assert_eq!(str_of(reply, "kind"), Some("map"));
        let frame0: Vec<i64> = list(reply, "entries").iter().filter(|e| int(e, "frame") == Some(0)).map(|e| int(e, "entry").unwrap()).collect();
        assert_eq!(frame0, [0x01, 0x11, 0x09], "{}: {reply:?}", st.path);
        // Bytes from the DMR base.
        let r = ok(&mut s, Command::DclCommand { code: 0x22, nibble: 4, param: 0x020 });
        assert_eq!(str_of(r.get("reply").unwrap(), "kind"), Some("dmr_bytes"));
        assert_eq!(int(list(&r, "blocks")[1].get("status").unwrap(), "dmr_base"), Some(0x200));
    }
}

/// The module's power on a DCL strategy, for the two tests below. No ledger declares both `dcl`
/// and `key_cycle` (CBAZA and X1L declare only `dcl`; GUFB has no DCL profile), so the session's
/// power is given a Keep-Alive Memory range directly: with none the module never powers off.
fn power_with_kam(s: &mut Session) -> &mut ModulePower {
    let p = s.power_mut().unwrap();
    if p.kam().is_none() {
        *p = ModulePower::new(Some((0x0700..=0x07FF).into()));
    }
    p
}

/// Every DCL command that runs the machine is refused up front while the module is unpowered
/// (ignition-switch build plan D10); nothing runs. `dcl_detach` and `dcl_frames` run nothing.
#[test]
fn dcl_refused_while_unpowered() {
    let Some(mut s) = connected(&ZA0_S) else { return };
    let now = s.cpu().unwrap().states;
    power_with_kam(&mut s).set_key(KeyPosition::Off, Release::None, now, eec_emu::periph::DEFAULT_STATES_PER_SECOND).unwrap();
    run(&mut s, 0.01);
    assert!(!s.power().unwrap().module_on());
    let states = s.cpu().unwrap().states;
    for (what, c) in [
        ("dcl_attach", Command::DclAttach),
        ("dcl_handshake", Command::DclHandshake),
        ("dcl_send", Command::DclSend(DclMessage::Uart { bytes: ECHO_MODULE_ID.to_vec(), listen_s: 1.0 })),
        ("dcl_command", Command::DclCommand { code: 3, nibble: 1, param: 0 }),
        ("dcl_baud", Command::DclBaud { baud: 2400 }),
        ("dcl_pids", Command::DclPids { rows: vec![vec![1]] }),
        ("dcl_faults", Command::DclFaults),
        ("dcl_koeo", koeo(None)),
    ] {
        assert_eq!(refused(&mut s, c), format!("{what}: the ECU is unpowered"));
    }
    assert_eq!(s.cpu().unwrap().states, states, "nothing ran");
    ok(&mut s, Command::DclFrames { last: None });
    ok(&mut s, Command::DclDetach);
}

/// T40: a START held for a time springs back inside a DCL command, because the client runs the
/// machine through the same run slot as `run` (D10): the key is back at On 0.2 s after it was
/// turned, in the middle of a 1 s listen.
#[test]
fn dcl_time_springs_the_key_back() {
    let Some(mut s) = session(ZA0) else { return };
    ok(&mut s, Command::DclAttach);
    // Start-up puts the CART in UART mode, as raw_messages does.
    run(&mut s, 1.0);
    let t0 = s.cpu().unwrap().states;
    // START with no engine is refused at the apply point; the hold itself is what is tested.
    s.power_mut().unwrap().set_key(KeyPosition::Start, Release::For(0.2), t0, eec_emu::periph::DEFAULT_STATES_PER_SECOND).unwrap();
    ok(&mut s, Command::DclSend(DclMessage::Uart { bytes: ECHO_MODULE_ID.to_vec(), listen_s: 1.0 }));
    let p = s.power().unwrap();
    assert_eq!(p.key(), KeyPosition::On);
    let back = p.events().iter().find_map(|e| match *e {
        PowerEvent::Key { state, from: KeyPosition::Start, to: KeyPosition::On } => Some(state),
        _ => None,
    });
    let back = back.expect("START sprang back") - t0;
    let end = s.cpu().unwrap().states - t0;
    assert!((1_000_000..1_000_000 + 1_000).contains(&back), "back {back} states after the turn");
    assert!(end > back + 1_000_000, "inside the command: it ran {end} states");
}
