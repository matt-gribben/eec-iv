//! The CART model and the host-side DCL client on the two handshake designs: X1L (1991 Ranger,
//! 81C62 group, CART at 19200) and CBAZA ZA0 (81C65 group, CART at 9600).
//!
//! The oracle for the wire is `carthost` (research/06-diagnostics/dcl-research/runs/): a synthetic
//! host with a minimal frame model, run before the CART existed in the emulator. These tests
//! drive the same host script through the real CART model (`cart.rs`) and the client
//! (`dcl.rs`) and require every frame of every block in its logs to come out the same: the
//! frame-ID words, the command echoes, the status bytes, every PID value and the fault code.
mod dcl_common;

use dcl_common::*;
use eec_emu::cpu::Cpu;
use eec_emu::cart::WireEvent;
use eec_emu::dcl::{self, cmd, parity_ok, value12, vp, BlockRec, Dcl, DclError, Dtc, MapEntry, Numberless, Plan, Token};

const X1L: &str = "eec-iv/openeec-X1L/X1L.bin";
const ZA0: &str = "eec-iv/eecanalyzer/CBAZA/ZA0.BIN";

/// Where each strategy keeps its PID table (3 bytes per PID: RAM address low, high, flags) and
/// the RAM byte holding the command it is executing (research §7, carthost arguments).
struct Strategy {
    path: &'static str,
    baud: u32,
    pid_table: u16,
    log: &'static str,
}

const X1L_S: Strategy = Strategy { path: X1L, baud: 19200, pid_table: 0x459A, log: "carthost-X1L.txt" };
const ZA0_S: Strategy = Strategy { path: ZA0, baud: 9600, pid_table: 0x5DDC, log: "carthost-ZA0.txt" };

/// Boot to 2 s, Echo Module ID, Go CART.
fn connected(s: &Strategy) -> Option<(Cpu, Dcl)> {
    let mut cpu = machine(s.path)?;
    let mut d = Dcl::new();
    boot(&mut cpu, &mut d, 2.0);
    assert_eq!(d.echo_module_id(&mut cpu), Ok(0x01), "{}: Echo Module ID answer", s.path);
    assert!(cpu.bus.cart().unwrap().uart_mode(), "still in UART mode before Go CART");
    assert_eq!(d.go_cart(&mut cpu), Ok(s.baud), "{}: CART rate after Go CART", s.path);
    let c = cpu.bus.cart().unwrap();
    assert!(!c.uart_mode());
    assert_eq!(c.baud(), s.baud);
    Some((cpu, d))
}

/// Run the carthost script and compare every frame with its log (blocks 0 onwards).
fn matches_carthost(s: &Strategy, log: &str, map4: bool) {
    let Some((mut cpu, mut d)) = connected(s) else { return };
    let theirs = carthost_log(log);
    let last_block = theirs.iter().map(|(b, _)| *b).max().unwrap();
    // A baud change (command 81 in block 2) is followed by the host at the first garbled word.
    d.host.expect_baud = Some(2400);
    let blocks = d.run_blocks(&mut cpu, carthost_plans(last_block as usize + 1, map4)).unwrap();
    let mine: Vec<(i64, String)> = blocks
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.frames.iter().map(move |f| (i as i64, f.carthost_line(i as i64))))
        .map(|(i, l)| (i, l.split_whitespace().collect::<Vec<_>>().join(" ")))
        .collect();
    let theirs: Vec<(i64, String)> = theirs.into_iter().filter(|(b, _)| *b >= 0).collect();
    assert!(theirs.len() > 300, "{log}: {} frame lines", theirs.len());
    // The log ends part way through its last block; every frame it has must be in the run, in order.
    let mut differ = Vec::new();
    for (k, (b, line)) in theirs.iter().enumerate() {
        match mine.get(k) {
            Some((mb, ml)) if mb == b && ml == line => {}
            other => differ.push(format!("carthost: {line}\nmodel:    {other:?}")),
        }
    }
    assert!(differ.is_empty(), "{log}: {} of {} frames differ:\n{}", differ.len(), theirs.len(), differ[..differ.len().min(5)].join("\n"));

    // The frame-ID words: with the engine stopped the data byte is 0, so IW0 is the parity
    // nibble and the frame number (research §6; babroval's capture).
    let ids: Vec<u8> = blocks[0].frames.iter().map(|f| (f.ecu(0).unwrap() >> 8) as u8).collect();
    assert_eq!(ids, [0xA0, 0xB1, 0x82, 0x93, 0xE4, 0xF5, 0xC6, 0xD7, 0x28, 0x39, 0x0A, 0x1B, 0x6C, 0x7D, 0x4E, 0x5F]);
    assert!(blocks[0].frames.iter().all(|f| f.ecu(0).unwrap() & 0xFF == 0));
}

#[test]
fn x1l_link_matches_carthost_frame_for_frame() {
    matches_carthost(&X1L_S, X1L_S.log, false);
}

#[test]
fn x1l_link_with_four_map_words_matches_carthost() {
    matches_carthost(&X1L_S, "carthost-X1L-map4.txt", true);
}

#[test]
fn za0_link_matches_carthost_frame_for_frame() {
    matches_carthost(&ZA0_S, ZA0_S.log, false);
}

/// The first frame after Go CART: the software reset leaves FLR 0x0F and TCR 0x8000, so it is
/// 15 receive slots and no ECU word (HWREF Table 16-6); the first interrupt comes at its end.
/// HWREF Figure 16-10: the reset goes straight to IW slot 0, so the idle and sync words come
/// after those 15 slots, and the next frame's first IW slot starts 17 slots after the reset.
#[test]
fn first_frame_after_go_cart_is_the_reset_frame() {
    for s in [&X1L_S, &ZA0_S] {
        let Some((cpu, d)) = connected(s) else { return };
        // The Go CART reset: the last CCR change to a value with the reset bit and CART mode.
        let c = cpu.bus.cart().unwrap();
        let reset = c.stats.ccr_changes.iter().rev().find(|&&(_, v)| v & 0x88 == 0x80).expect("Go CART reset").0;
        let f = d.host.preamble.iter().find(|f| f.at > reset).expect("a frame before frame 0");
        assert_eq!(f.flr, Some(15));
        assert_eq!(f.tcr, Some(0x8000));
        assert_eq!(f.slots.len(), 15);
        assert!(f.slots.iter().all(|s| *s == dcl::Slot::Silent), "{:?}", f.slots);
        // Its IW0 (a silent receive slot) ends one slot after the reset: no idle or sync slot
        // comes before it.
        let slot = 24 * eec_emu::periph::STATES_PER_SECOND / s.baud as u64;
        let t = f.at - reset;
        assert!(t.abs_diff(slot) < slot / 4, "{}: reset frame's IW0 ended {t} states after the reset, want {slot}", s.path);
    }
}

/// The status command: the echo of the command received (frame 5 of the block that sent it) and
/// executed (frame 4 of the next block), the error word Go CART sets (0xBC1F), and ROM bytes
/// 0x200A/0x200B in frames A/B.
#[test]
fn command_echoes_and_status_bytes() {
    for s in [&X1L_S, &ZA0_S] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        let mut words = Vec::new();
        for t in [cmd::STATUS, cmd::CLEAR_ERRORS] {
            let r = d.command(&mut cpu, t, 0).unwrap();
            assert_eq!(r.received_echo(), Some(t.code), "{} {t:?}", s.path);
            assert_eq!(r.executing_echo(), Some(t.code), "{} {t:?}", s.path);
            let st = r.run.status();
            assert_eq!(st.rom_200a, Some([cpu.bus.peek8(0x200A), cpu.bus.peek8(0x200B)]), "{}", s.path);
            words.push(st.error_word.unwrap());
        }
        // Go CART sets the error word to 0xBC1F (X1L 40f2); bit 12 (command-word parity, set by
        // the silent blocks before) is cleared at the end of a block with valid command words
        // (X1L 412e-4138); command 01 ANDs the word with 0x1000 (X1L 4348).
        assert_eq!(words[0], 0xBC1F & !0x1000, "{}: {:04x}", s.path, words[0]);
        assert_eq!(words[1] & !0x1000, 0, "{}: {:04x}", s.path, words[1]);
    }
}

/// Every PID value read over the link equals the RAM its PID table entry names, read when the
/// frame that carried it ended (the moment carthost checked; research §11).
#[test]
fn pid_values_equal_the_ram_their_table_entries_name() {
    for s in [&X1L_S, &ZA0_S] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        let words = |p: u8| Some(vp(p, 8));
        let rows: Vec<Vec<Option<u16>>> = CARTHOST_ROWS.iter().map(|r| r.iter().map(|&p| words(p)).collect()).collect();
        let t21 = Token::new(0x21, 6);
        for p in [Plan::command(Token::new(0x41, 6), 0), Plan::command(t21, 0).with_rows(rows), Plan::command(t21, 0), Plan::command(t21, 0), Plan::silent()] {
            d.host.queue(p);
        }
        let mut checked = 0;
        let mut nonzero = std::collections::BTreeSet::new();
        let mut seen = d.host.frames_closed;
        let end = cpu.states + 20 * eec_emu::periph::STATES_PER_SECOND;
        while d.host.queued() > 0 || d.host.current.as_ref().is_some_and(|b| b.plan.is_some()) {
            assert!(cpu.states < end, "{}: blocks did not complete", s.path);
            cpu.step();
            d.service(&mut cpu);
            if d.host.frames_closed == seen {
                continue;
            }
            seen = d.host.frames_closed;
            let Some(b) = d.host.current.as_ref() else { continue };
            // The blocks of plans 2-4 run command 21 (sent in plans 1-3); 41 ran in plan 1's block.
            let Some(plan) = b.plan else { continue };
            if plan < 2 {
                continue;
            }
            let f = d.host.last_frame().unwrap().clone();
            let Some(id) = f.id else { continue };
            let row = &CARTHOST_ROWS[id as usize % 4];
            for slot in 2..f.slots.len() {
                let Some(w) = f.ecu(slot) else { continue };
                assert!(parity_ok(w), "{}: F{id:X} slot {slot} word {w:04x}", s.path);
                let pid = row[slot - 2];
                let e = s.pid_table + 3 * (pid as u16 - 1);
                // Bytewise: entries start at odd addresses, where a word read toggles A0.
                let addr = cpu.bus.peek8(e) as u16 | (cpu.bus.peek8(e + 1) as u16) << 8;
                let flags = cpu.bus.peek8(e + 2);
                let raw = if addr == 0 {
                    0
                } else if flags & 0x80 != 0 {
                    cpu.bus.peek16(addr)
                } else {
                    cpu.bus.peek8(addr) as u16
                };
                let expect = (raw >> (flags & 0x0F)) & 0x0FFF;
                assert_eq!(value12(w), expect, "{}: F{id:X} slot {slot} PID {pid:02X} -> [{addr:04x}]", s.path);
                checked += 1;
                if expect != 0 {
                    nonzero.insert(expect);
                }
            }
        }
        // Two blocks of 16 frames, five slots (X1L) or fewer (PIDs with no RAM are still sent).
        assert!(checked >= 120, "{}: {checked} values checked", s.path);
        assert!(nonzero.len() >= 3, "{}: values {nonzero:?}", s.path);
    }
}

/// The value a PID's table entry names in RAM now: 3 bytes per PID (RAM address low, high,
/// flags: bit 7 word, bits 0-3 shift), 12 bits (X1L `4241-4282`).
fn pid_ram(cpu: &Cpu, table: u16, pid: u8) -> u16 {
    let e = table + 3 * (pid as u16 - 1);
    // Bytewise: entries start at odd addresses, where a word read toggles A0.
    let addr = cpu.bus.peek8(e) as u16 | (cpu.bus.peek8(e + 1) as u16) << 8;
    let flags = cpu.bus.peek8(e + 2);
    let raw = if addr == 0 {
        0
    } else if flags & 0x80 != 0 {
        cpu.bus.peek16(addr)
    } else {
        cpu.bus.peek8(addr) as u16
    };
    (raw >> (flags & 0x0F)) & 0x0FFF
}

/// Command 23 sends the PID map back, decoded: one PID per data slot, the numbers sent with 41.
/// X1L stores one byte per slot (marker nibble 0); ZA0's shared map marks PID entries with
/// nibble 8 (research §7).
#[test]
fn pid_map_reads_back_decoded() {
    for (s, marker) in [(&X1L_S, 0u8), (&ZA0_S, 8)] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        let rows: Vec<Vec<u8>> = CARTHOST_ROWS.iter().map(|r| r.to_vec()).collect();
        let values = d.read_pid_values(&mut cpu, &rows).unwrap();
        assert_eq!(values.len(), 16 * 5, "{}: {values:?}", s.path);
        let map = d.read_pid_map(&mut cpu, 5).unwrap();
        assert_eq!(map.len(), 16);
        for (f, entries) in map {
            let want: Vec<Option<MapEntry>> = CARTHOST_ROWS[f as usize % 4].iter().map(|&pid| Some(MapEntry { pid, marker })).collect();
            assert_eq!(entries, want, "{} F{f:X}", s.path);
        }
    }
}

/// The 9600 group stores 6 map words per frame row, the 19200 group 13 (research §7). A wider
/// row would wrap into the next row and come back under the wrong PID, so the client refuses
/// it; rows up to the limit come back right.
#[test]
fn pid_rows_up_to_the_strategy_row_size() {
    let rows = |w: usize| -> Vec<Vec<u8>> { (0..4).map(|r| (0..w).map(|i| (1 + (r * w + i) % 0x18) as u8).collect()).collect() };
    for (s, limit) in [(&ZA0_S, 6usize), (&X1L_S, 13)] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        assert_eq!(d.row_limit, limit, "{}", s.path);
        assert_eq!(d.read_pid_values(&mut cpu, &rows(limit + 1)), Err(DclError::RowTooWide { width: limit + 1, limit }));
        assert_eq!(d.read_pid_map(&mut cpu, limit + 1), Err(DclError::RowTooWide { width: limit + 1, limit }));
        let v = d.read_pid_values(&mut cpu, &rows(limit)).unwrap();
        assert_eq!(v.len(), 16 * limit, "{}", s.path);
        for x in &v {
            assert_eq!(x.value, pid_ram(&cpu, s.pid_table, x.pid), "{}: F{:X} slot {} PID {:02X}", s.path, x.frame, x.slot, x.pid);
        }
    }
}

/// The command parameter is the 12-bit frame-3 word: command 22 with parameter 0x1FF sets the
/// DMR base to 0x1FF0 (X1L `4385-438c`: base = word << 4), reported in status frames 8/9.
#[test]
fn command_parameter_carries_12_bits() {
    assert_eq!(Plan::command(cmd::DMR_VALUES, 0x1FF).iw1[3], Some(dcl::with_parity(0x1FF)));
    let Some((mut cpu, mut d)) = connected(&X1L_S) else { return };
    let r = d.command(&mut cpu, cmd::DMR_VALUES, 0x1FF).unwrap();
    assert_eq!(r.executing_echo(), Some(0x22));
    assert_eq!(r.run.status().dmr_base, Some(0x1FF0));
}

/// Command 81 changes the rate; the block that runs it has no status bytes, so `set_baud`
/// confirms the change from the frames' rate and a status command at the new rate.
#[test]
fn set_baud_confirms_the_new_rate() {
    for s in [&X1L_S, &ZA0_S] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        let r = d.set_baud(&mut cpu, 0).unwrap();
        assert_eq!(r.baud, 2400);
        assert_eq!((r.set.received_echo(), r.set.executing_echo()), (None, None), "{}: no status in the block that runs 81", s.path);
        assert!(r.set.run.frames.iter().filter(|f| f.id.is_some_and(|id| id >= 1)).all(|f| f.baud == 2400));
        assert_eq!((r.confirm.received_echo(), r.confirm.executing_echo()), (Some(0x03), Some(0x03)), "{}", s.path);
        assert_eq!(cpu.bus.cart().unwrap().baud(), 2400);
    }
}

/// The fault code read over DCL equals the one in the RAM the strategy keeps its codes in.
///
/// There is no STO harness for X1L or ZA0 (`harness.rs` is A9L only), so the comparison is with
/// RAM: X1L's code list at 0x396 (bytes, zero-terminated; `446b-451a`), and for ZA0 what its
/// fetch routine `2e06` computes from RAM: 512 if Rde bit 6 is set, else the codes of the set bits
/// of the bitmap at 0x863 from the ROM table at 0x2AE8, else 111.
#[test]
fn fault_code_over_dcl_equals_the_ram_path() {
    for s in [&X1L_S, &ZA0_S] {
        let Some((mut cpu, mut d)) = connected(s) else { return };
        let mut over_dcl = d.read_faults(&mut cpu).unwrap();
        over_dcl.sort();
        over_dcl.dedup();
        let mut ram: Vec<Dtc> = if s.path == X1L {
            (0x396..0x3B6).map(|a| cpu.bus.peek8(a)).take_while(|&b| b != 0).map(|b| Dtc(b as u16)).collect()
        } else if cpu.bus.peek8(0xDE) & 0x40 != 0 {
            vec![Dtc(0x512)]
        } else {
            let v: Vec<Dtc> = (0..0x3Eu16)
                .filter(|i| cpu.bus.peek8(0x863 + (i >> 3)) >> (i & 7) & 1 != 0)
                .map(|i| Dtc(cpu.bus.peek16(0x2AE8 + 2 * i)))
                .collect();
            if v.is_empty() {
                vec![Dtc(0x111)]
            } else {
                v
            }
        };
        ram.sort();
        assert!(!ram.is_empty(), "{}", s.path);
        assert_eq!(over_dcl, ram, "{}", s.path);
    }
    // What the runs show (carthost): X1L code 15, ZA0 code 512.
}

/// KOEO over DCL (command 25), sent in every block. ZA0 returns its code list at 0x72A over the
/// link; here its A/D inputs keep the model's power-on value (512 counts), which ZA0 reads as its
/// self-test line requested, so the self-test already runs from power-up and its RAM test is
/// over before the link starts (`resolved/verify.md` §1.1; with the line open see
/// `numberless_frames_at_the_named_phases`). This pins that model default. X1L fills its list at
/// 0x382; at 2400 baud (after command 81) it then sends that list in every block. (At 19200
/// straight after Go CART: `koeo_at_19200_depends_on_how_the_host_arms_its_words`.)
#[test]
fn self_test_over_dcl() {
    let Some((mut cpu, mut d)) = connected(&ZA0_S) else { return };
    // KOEO running (R2a bit 6, ZA0 `4134`) before any command 25: started by the line.
    assert_eq!(cpu.bus.peek8(0x2A) & 0x40, 0x40, "ZA0 self-test from power-up with A/D 11 at 512 counts");
    let r = d.trigger_self_test(&mut cpu, 60).unwrap();
    assert!(r.accepted);
    let list: Vec<Dtc> = (0..24u16).map(|i| cpu.bus.peek16(0x72A + 2 * i)).take_while(|&w| w != 0).map(Dtc).collect();
    assert!(list.len() >= 4, "{list:?}");
    assert_eq!(r.codes, list, "ZA0 codes over DCL after {} blocks", r.blocks);
    let digits: Vec<u16> = r.codes.iter().map(|c| c.number().unwrap()).collect();
    assert_eq!(digits[..4], [159, 121, 334, 539]);

    // X1L at 2400: its KOEO list reaches the wire.
    let Some((mut cpu, mut d)) = connected(&X1L_S) else { return };
    d.set_baud(&mut cpu, 0).unwrap();
    let resets = cpu.bus.cart().unwrap().stats.soft_resets;
    let r = d.trigger_self_test(&mut cpu, 40).unwrap();
    assert!(r.accepted);
    let list: Vec<Dtc> = (0x382..0x396).map(|a| cpu.bus.peek8(a)).take_while(|&b| b != 0).map(|b| Dtc(b as u16)).collect();
    assert!(list.len() >= 4, "{list:?}");
    assert_eq!(r.codes, list, "X1L codes over DCL after {} blocks", r.blocks);
    assert_eq!(r.codes.iter().map(|c| c.number().unwrap()).collect::<Vec<_>>(), [22, 26, 23, 79, 85, 87]);
    // It keeps sending them: ten more blocks, the same list, no restart.
    let more = d.run_continuous(&mut cpu, Plan::command(Token::new(0x25, 4), 0), 10, |_| false).unwrap();
    assert!(more.iter().all(|b| dcl::codes_in(b) == list));
    let c = cpu.bus.cart().unwrap();
    assert!(!c.uart_mode() && c.stats.soft_resets == resets);
}

/// The same session twice gives the same words, the same RAM and the same CART state; and a
/// snapshot (`Clone`) taken mid-frame runs on identically.
#[test]
fn the_same_session_twice_gives_the_same_words() {
    let run = || -> Option<(Vec<BlockRec>, Vec<u8>, eec_emu::cart::CartStats, u64)> {
        let (mut cpu, mut d) = connected(&X1L_S)?;
        d.host.expect_baud = Some(2400);
        let b = d.run_blocks(&mut cpu, carthost_plans(12, false)).unwrap();
        let ram = (0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect();
        Some((b, ram, cpu.bus.cart().unwrap().stats.clone(), cpu.states))
    };
    let Some(a) = run() else { return };
    let b = run().unwrap();
    assert_eq!(a.0, b.0, "words");
    assert_eq!(a.1, b.1, "RAM");
    assert_eq!(a.2, b.2, "CART counters");
    assert_eq!(a.3, b.3, "states");

    let Some((mut cpu, mut d)) = connected(&ZA0_S) else { return };
    d.run_for(&mut cpu, 123_457);
    let (mut cpu2, mut d2) = (cpu.clone(), d.clone());
    let plans = || vec![Plan::command(cmd::STATUS, 0), Plan::command(Token::new(0x26, 4), 0), Plan::silent()];
    let x = d.run_blocks(&mut cpu, plans()).unwrap();
    let y = d2.run_blocks(&mut cpu2, plans()).unwrap();
    assert_eq!(x, y);
    assert_eq!(cpu.states, cpu2.states);
    assert_eq!((0..0x2000u16).map(|a| cpu.bus.peek8(a)).collect::<Vec<_>>(), (0..0x2000u16).map(|a| cpu2.bus.peek8(a)).collect::<Vec<_>>());
}

/// What a host that arms its words from the sync word saw: whether the CART went back to UART
/// mode, and the low 12 bits of the non-zero ECU data words (IW2 on) with valid parity.
struct SyncHostRun {
    restarted: bool,
    words: Vec<u16>,
}

/// A host other than [`dcl::DclHost`]: it sends `01 B0`, `FF 5F`, `token`, parameter 0 in IW1 of
/// frames 0-3 of every block, and arms each word when the sync word ends, for the frame number
/// one after the last it saw (a frame with no IW0 counts as that number). `DclHost` arms only
/// after IW0 arrives in the same frame. Neither is claimed to be what a real tester does.
fn sync_armed_host(cpu: &mut Cpu, token: Token, secs: u64) -> SyncHostRun {
    let words = [vp(0x01, 0), vp(0xFF, 0xF), token.word(), dcl::with_parity(0)];
    let mut last_id = 0xFu8;
    let mut predicted = 0u8;
    let mut out = Vec::new();
    let end = cpu.states + secs * eec_emu::periph::STATES_PER_SECOND;
    while cpu.states < end {
        cpu.step();
        let c = cpu.bus.cart_mut().unwrap();
        if c.uart_mode() {
            return SyncHostRun { restarted: true, words: out };
        }
        if !c.host_has_events() {
            continue;
        }
        for e in c.host_take_events() {
            match e {
                WireEvent::Sync { .. } => {
                    predicted = (last_id + 1) & 0xF;
                    if predicted < 4 {
                        c.host_arm(1, words[predicted as usize]);
                    }
                }
                WireEvent::EcuWord { slot: 0, word, .. } if parity_ok(word) => {
                    last_id = (word >> 8 & 0xF) as u8;
                    if last_id < 4 {
                        c.host_arm(1, words[last_id as usize]);
                    }
                }
                WireEvent::Silent { slot: 0, .. } => last_id = predicted,
                WireEvent::EcuWord { slot, word, .. } if slot >= 2 && parity_ok(word) && value12(word) != 0 => out.push(value12(word)),
                _ => {}
            }
        }
    }
    SyncHostRun { restarted: false, words: out }
}

const C3P1: &str = "eec-iv/eecanalyzer/LHBL0/C3P1.BIN";
/// X1L's KOEO list with the inputs at their power-on values (RAM 0x382; the codes as hex digits).
const X1L_KOEO: [u16; 6] = [0x22, 0x26, 0x23, 0x79, 0x85, 0x87];
const C3P1_S: Strategy = Strategy { path: C3P1, baud: 19200, pid_table: 0x291A, log: "" };

/// KOEO (command 25) at 19200 straight after Go CART, on X1L and LHBL0 C3P1 (both 19200 group).
/// The self-test's RAM test runs with interrupts off (X1L `375f-38aa`, C3P1 `82f7-844a`), the CART
/// interrupt is serviced late, and frames go out with IW0 a receive slot (no frame number). What
/// the host sends there is a host-side choice ([`dcl::Numberless`]); the strategy's handling of
/// each word is FACT (X1L; `resolved/koeo19200.md` §3-§4). With nothing sent (the explicit silent
/// option) the block's command words fail, command 25 is no longer latched, and the strategy
/// re-initialises its link (X1L `22e3-22f7`, `390c`). The client's default host (hold: frame N+1's
/// words, the frame not counted) keeps 25 latched and X1L sends its list. A host that arms from
/// the sync word and counts the numberless frame gets the codes too on X1L. That C3P1 takes the
/// same branches is INFERENCE (only its outcomes are pinned here: model runs).
#[test]
fn koeo_at_19200_depends_on_how_the_host_arms_its_words() {
    for s in [&X1L_S, &C3P1_S] {
        // The silent host, length nibble 4: the module restarts its link.
        let Some((mut cpu, mut d)) = connected(s) else { return };
        d.host.numberless = Numberless::Silent;
        let resets = cpu.bus.cart().unwrap().stats.soft_resets;
        assert_eq!(d.trigger_self_test(&mut cpu, 10), Err(DclError::ModuleRestarted), "{}", s.path);
        assert!(d.host.numberless_frames > 0, "{}", s.path);
        let c = cpu.bus.cart().unwrap();
        assert!(c.uart_mode() && c.stats.soft_resets > resets, "{}: CART back in UART mode", s.path);
        // The handshake works again.
        let mut d = Dcl::new();
        d.run_for(&mut cpu, eec_emu::periph::STATES_PER_SECOND);
        assert_eq!(d.echo_module_id(&mut cpu), Ok(0x01), "{}", s.path);
        assert_eq!(d.go_cart(&mut cpu), Ok(19200), "{}", s.path);

        // The codes the strategy sends at 2400 baud after command 81 (no frame loses its number
        // there).
        let want: Vec<u16> = if s.path == X1L {
            X1L_KOEO.to_vec()
        } else {
            let (mut cpu, mut d) = connected(s).unwrap();
            d.set_baud(&mut cpu, 0).unwrap();
            d.trigger_self_test(&mut cpu, 40).unwrap().codes.iter().map(|c| c.0).collect()
        };
        assert!(want.len() >= 6, "{}: {want:x?}", s.path);

        // The client's default host (hold): the list, the same as at 2400.
        let (mut cpu, mut d) = connected(s).unwrap();
        let r = d.trigger_self_test(&mut cpu, 40).unwrap();
        assert!(r.finished && r.numberless_frames > 0, "{}: {r:?}", s.path);
        assert_eq!(r.codes.iter().map(|c| c.0).collect::<Vec<_>>(), want, "{}", s.path);
        assert!(!cpu.bus.cart().unwrap().uart_mode());

        // A host that arms from the sync word and counts the numberless frame.
        let (mut cpu, _) = connected(s).unwrap();
        let run = sync_armed_host(&mut cpu, Token::new(0x25, 4), 10);
        assert!(!run.restarted, "{}: sync-armed host", s.path);
        let mut distinct = run.words.clone();
        distinct.sort();
        distinct.dedup();
        let mut want_sorted = want.clone();
        want_sorted.sort();
        assert_eq!(distinct, want_sorted, "{}: codes seen by the sync-armed host", s.path);

        // Doncreat0r's token 25 3E (length nibble E) with the silent host: X1L sends its list,
        // C3P1 still restarts.
        let (mut cpu, mut d) = connected(s).unwrap();
        d.host.numberless = Numberless::Silent;
        let r = d.trigger_self_test_with(&mut cpu, cmd::SELF_TEST, 30);
        if s.path == X1L {
            let codes: Vec<u16> = r.unwrap().codes.iter().map(|c| c.0).collect();
            assert_eq!(codes, want, "{}", s.path);
        } else {
            assert_eq!(r, Err(DclError::ModuleRestarted), "{}", s.path);
        }
    }
}

/// ZA0's self-test line is A/D channel 11 (ZA0 `778a-7798`, `7988-79a8`): below 559 counts it
/// reads as a request. The model's power-on value of every channel is 512 counts, so a ZA0 run
/// that leaves it there starts its self-test at power-up (`resolved/verify.md` §1.1). The tests
/// that send command 25 to ZA0 open the line: 1023 counts from power-on.
const ZA0_STI_OPEN: u16 = 1023;

/// One self-test case at a boot phase: the strategy, the rate, the length nibble, the boot time in
/// steps of 7.919 ms after 2 s (`resolved/koeo19200.md`: boot = 2 s + k × 7.919 ms), and the
/// A/D channel 11 value from power-on.
struct Phase {
    s: &'static Strategy,
    rate: u32,
    nibble: u8,
    k: u32,
    ad11: Option<u16>,
}

/// Boot to the phase, Echo Module ID, Go CART, command 81 to the rate if it is not the design's.
fn connected_at(p: &Phase) -> Option<(Cpu, Dcl)> {
    let mut cpu = machine(p.s.path)?;
    if let Some(v) = p.ad11 {
        cpu.bus.periph.ad_inputs[11] = v;
    }
    let mut d = Dcl::new();
    let sps = eec_emu::periph::STATES_PER_SECOND;
    d.run_for(&mut cpu, 2 * sps + (p.k as f64 * 7.919e-3 * sps as f64) as u64);
    assert_eq!(d.echo_module_id(&mut cpu), Ok(0x01), "{}", p.s.path);
    assert_eq!(d.go_cart(&mut cpu), Ok(p.s.baud), "{}", p.s.path);
    if p.rate != p.s.baud {
        let bits = [2400, 4800, 9600, 19200].iter().position(|&r| r == p.rate).unwrap() as u8;
        assert_eq!(d.set_baud(&mut cpu, bits).map(|c| c.baud), Ok(p.rate), "{}", p.s.path);
    }
    Some((cpu, d))
}

/// The self-test list each strategy sends (its RAM list, which the tests also compare): X1L with
/// the inputs at their power-on values, ZA0 with its self-test line open.
fn koeo_list(s: &Strategy) -> Vec<u16> {
    if s.path == X1L {
        X1L_KOEO.to_vec()
    } else {
        [0x159, 0x121, 0x334, 0x539, 0x552, 0x553, 0x556, 0x564, 0x563].to_vec()
    }
}

/// KOEO with the hold host at `p`: the whole list, no restart, and the RAM list the same.
#[track_caller]
fn hold_completes(p: &Phase) -> Option<u64> {
    let (mut cpu, mut d) = connected_at(p)?;
    let what = format!("{} {} n{:X} k{}", p.s.path, p.rate, p.nibble, p.k);
    let r = d.trigger_self_test_with(&mut cpu, Token::new(0x25, p.nibble), 80).unwrap_or_else(|e| panic!("{what}: {e}"));
    let want = koeo_list(p.s);
    assert!(r.finished && r.accepted, "{what}: {r:?}");
    assert_eq!(r.codes.iter().map(|c| c.0).collect::<Vec<_>>(), want, "{what}");
    let ram: Vec<u16> = if p.s.path == X1L {
        (0x382..0x396).map(|a| cpu.bus.peek8(a) as u16).take_while(|&b| b != 0).collect()
    } else {
        (0..10u16).map(|i| cpu.bus.peek16(0x72A + 2 * i)).take_while(|&w| w != 0).collect()
    };
    assert_eq!(ram, want, "{what}: RAM list");
    assert!(!cpu.bus.cart().unwrap().uart_mode(), "{what}");
    Some(r.numberless_frames)
}

/// The phases `resolved/koeo19200.md` §8 and `resolved/verify.md` §6 name, each run with both
/// hosts: frames lose their number (FACT, model runs) and the silent host's module restarts
/// while the hold host gets the whole list. X1L at 19200 nibble 4 and at 9600 nibble 4 at boot
/// 2.0 s; at 19200 nibble E at 2.0 s + 15.838 ms (k = 2), while at 2.0 s nibble E loses none. ZA0
/// with its self-test line open, at 9600 nibble 4 at 2.0 s and at 19200 nibble 4 at k = 2, where
/// a host that counts the numberless frame (the sync-armed host) also loses the self-test
/// (verify §1.3).
#[test]
fn numberless_frames_at_the_named_phases() {
    let cases = [
        Phase { s: &X1L_S, rate: 19200, nibble: 4, k: 0, ad11: None },
        Phase { s: &X1L_S, rate: 19200, nibble: 0xE, k: 2, ad11: None },
        Phase { s: &X1L_S, rate: 9600, nibble: 4, k: 0, ad11: None },
        Phase { s: &ZA0_S, rate: 9600, nibble: 4, k: 0, ad11: Some(ZA0_STI_OPEN) },
        Phase { s: &ZA0_S, rate: 19200, nibble: 4, k: 2, ad11: Some(ZA0_STI_OPEN) },
    ];
    for p in &cases {
        let what = format!("{} {} n{:X} k{}", p.s.path, p.rate, p.nibble, p.k);
        let Some(n) = hold_completes(p) else { return };
        assert!(n > 0, "{what}: no frame lost its number");
        let (mut cpu, mut d) = connected_at(p).unwrap();
        d.host.numberless = Numberless::Silent;
        assert_eq!(d.trigger_self_test_with(&mut cpu, Token::new(0x25, p.nibble), 80), Err(DclError::ModuleRestarted), "{what}: silent host");
        assert!(d.host.numberless_frames > 0 && cpu.bus.cart().unwrap().uart_mode(), "{what}");
    }
    // X1L 19200 nibble E at 2.0 s: no frame loses its number.
    assert_eq!(hold_completes(&Phase { s: &X1L_S, rate: 19200, nibble: 0xE, k: 0, ad11: None }), Some(0));
    // The counting host on ZA0 at 19200 nibble 4, k = 2: it files the parameter word as frame 2's
    // command, 25 is not latched, and the module re-initialises.
    let (mut cpu, _) = connected_at(&cases[4]).unwrap();
    assert!(sync_armed_host(&mut cpu, Token::new(0x25, 4), 10).restarted, "ZA0 19200 n4 k2: counting host");
}

/// A reduced phase sweep with the hold host (`resolved/koeo19200.md` §5 and `resolved/verify.md`
/// §1.2 ran 101 phases each): every case in which frames lose their number completes at six boot
/// phases, and each case loses a number in at least one of them.
#[test]
fn hold_host_completes_at_every_phase_swept() {
    for (s, rate, nibble, ad11) in [
        (&X1L_S, 19200, 4, None),
        (&X1L_S, 19200, 0xE, None),
        (&X1L_S, 9600, 4, None),
        (&ZA0_S, 19200, 4, Some(ZA0_STI_OPEN)),
        (&ZA0_S, 19200, 0xE, Some(ZA0_STI_OPEN)),
        (&ZA0_S, 9600, 4, Some(ZA0_STI_OPEN)),
    ] {
        let mut lost = 0;
        for k in [0, 3, 7, 11, 15, 19] {
            let Some(n) = hold_completes(&Phase { s, rate, nibble, k, ad11 }) else { return };
            lost += n;
        }
        assert!(lost > 0, "{} {rate} n{nibble:X}: no frame lost its number in the sweep", s.path);
    }
}

/// Command 25 sends list entry f in IW(nibble) of frame f and entry f+16 in IW(nibble-1)
/// (AHACA `5083-50d5`; AHACB the same list at 0x380). With 17 codes the wire order puts entry 16
/// second; the self-test result comes back in list order.
#[test]
fn koeo_codes_come_back_in_list_order() {
    let s = Strategy { path: "eec-iv/eecanalyzer/AHACB/HOG0.bin", baud: 9600, pid_table: 0x5220, log: "" };
    let Some((mut cpu, mut d)) = connected(&s) else { return };
    let r = d.trigger_self_test(&mut cpu, 60).unwrap();
    assert!(r.accepted);
    let list: Vec<Dtc> = (0..20u16).map(|i| cpu.bus.peek16(0x380 + 2 * i)).take_while(|&w| w != 0).map(Dtc).collect();
    assert!(list.len() > 16, "{list:?}");
    assert_eq!(r.codes, list, "after {} blocks", r.blocks);
    let wire = dcl::codes_in(d.host.blocks.back().unwrap());
    assert_eq!((wire[0], wire[1]), (list[0], list[16]), "wire order: frame 0 carries entries 0 and 16");
}

/// Go CART is accepted only in UART mode. A 9600-group module moved to 19200 by command 81 still
/// stores 6 PIDs per row; a second Go CART is refused, so the client keeps its row limit and
/// refuses a 7-wide row instead of reading values under the wrong PID.
#[test]
fn go_cart_is_refused_once_the_cart_is_in_cart_mode() {
    let Some((mut cpu, mut d)) = connected(&ZA0_S) else { return };
    assert_eq!(d.row_limit, 6);
    assert_eq!(d.set_baud(&mut cpu, 3).map(|r| r.baud), Ok(19200));
    assert_eq!(d.go_cart(&mut cpu), Err(DclError::NotUartMode));
    assert_eq!(d.row_limit, 6);
    let rows = vec![vec![0x11, 0x0F, 0x09, 0x0D, 0x0E, 0x10, 0x15], vec![0x03, 0x1A, 0x1B, 0x05, 0x06, 0x0B, 0x0C]];
    assert_eq!(d.read_pid_values(&mut cpu, &rows), Err(DclError::RowTooWide { width: 7, limit: 6 }));
    // Six-wide rows at 19200 still come back under the right PID.
    let v = d.read_pid_values(&mut cpu, &[rows[0][..6].to_vec(), rows[1][..6].to_vec()]).unwrap();
    assert_eq!(v.len(), 16 * 6);
    for x in &v {
        assert_eq!(x.value, pid_ram(&cpu, ZA0_S.pid_table, x.pid), "F{:X} slot {} PID {:02X}", x.frame, x.slot, x.pid);
    }
}
