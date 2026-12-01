//! Run a ROM from reset and report what happened.
//!
//! `eec-run <rom.bin> [--steps N] [--trace N] [--no-watchdog]`
//!   --steps N      instructions to execute (default 5,000,000)
//!   --trace N      print the first N executed instructions
//!   --no-watchdog  disable the watchdog model
//!   --odd-report   list instructions that made odd-address word accesses or wrote into the ROM window
//!   --seconds S    run for S seconds of emulated time instead of a step count
//!   --hsi HEX      drive the HSI pins (bit n = HSIn, 1 = high; default FF)
//!   --koeo     the strategy's KOEO bench: STI grounded, in-range sensors, BP pulses, OCC/FPM
//!                  models (needs a bench and a self-test profile)
//!   --prerun S     (with --koeo) first run S seconds with STI open, then key-cycle keeping
//!                  Keep-Alive Memory, so the strategy sees a valid KAM signature (needs a
//!                  key-cycle profile)
//!   --sto-bit N    LSO bit carrying STO for the decoded-codes summary (default: the self-test
//!                  profile's line, an LSO bit or an HSO channel)
//!   --ledgers DIR  match the image against the ledgers of DIR/*/ledger.toml (one bad file
//!                  refuses the run)
//!   --no-ledgers   match against no ledger
//!   --write-ledger write a ledger beside the ROM file and exit: one that extends the ledger of
//!                  the image's strategy (or EEC-V group) when the ledgers have one, else a base
//!                  ledger from the image's bytes (ledger-format.md §14.12); prints its path.
//!                  Refused when a ledger is already beside the ROM
//!   Without either: the folder EEC_LEDGERS_DIR names (empty: none), else the repository's
//!   research/09-calibrations found above the current directory or the executable; files that
//!   do not load are reported on stderr and skipped. No ledger is built into the program.
//!
//! The profiles come from the strategy ledger verified for the image's strategy (8061 images).
//!
//! 8065 (EEC-V) images are recognised from the image and run on the 8065 core; the report then
//! prints addresses as `bank:addr` and adds the 8065 counters; interrupts are counted by the
//! 8065's 40 priorities. 8065-only options:
//!   --lsi MODEL        the I/O expander's input model: `loopback` (the default: LSI A follows
//!                      LSO A by the rule the ROMs' own checks trace), `echo` (LSI A reads back
//!                      LSO A with bit 7 set) or `fixed:AA,BB,CC,DD` (hex bytes A-D); the real
//!                      expander chip is unknown. `--lsi-echo` is `--lsi echo`.
//!   --odd-word-even    word-direct references with an odd register stay in the even RAM bank,
//!                      and below 0x24 reach the odd SFR byte alone (the behaviour the real P3M
//!                      module showed), instead of HWREF Table 6-6
//!   --bank-map 1,8     CPU bank held by each file slot, overriding detection
//!   --short-bank 1     with --bank-map, a 216 KB dump's bank whose slot holds 0x2000-0xDFFF
//!   --int 0|1          the INT pin's level (a host input; P3M's H5 holds it low)
//!   --windows          print the device-window access census (address, reads, writes)
//! Host inputs for either kind:
//!   --ad CH=VALUE      A/D channel CH (hex 0-F) reads VALUE (10-bit counts, decimal or 0x hex)
use eec_emu::bus65::{LsiModel, WordDirectA0};
use eec_emu::harness::{self, BenchPlant, InputModel, Static};
use eec_emu::ledger::{Pin, Profile, Registry, SelfTestProfile};
use eec_emu::library::{locate_probe, Located, Probe, RegistryLibrary};
use eec_emu::sto::PulseClass;
use eec_emu::{Cpu, CpuKind, Event};
use std::collections::HashMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: eec-run <rom.bin> [--steps N | --seconds S] [--trace N] [--no-watchdog] [--odd-report]");
        eprintln!("                 [--hsi HEX] [--koeo [--prerun S]] [--sto-bit N] [--ledgers DIR | --no-ledgers] [--write-ledger]");
        eprintln!("                 8065 images: [--lsi MODEL] [--odd-word-even] [--bank-map 1,8 [--short-bank 1]]");
        std::process::exit(2);
    }
    let mut steps: u64 = 5_000_000;
    let mut trace: u64 = 0;
    let mut wd = true;
    let mut odd_report = false;
    let mut seconds: Option<f64> = None;
    let mut hsi: Option<u8> = None;
    let mut koeo_bench = false;
    let mut sto_bit: Option<u8> = None;
    let mut ledgers: Option<String> = None;
    let mut no_ledgers = false;
    let mut write_ledger = false;
    let mut prerun: Option<f64> = None;
    let mut lsi: Option<LsiModel> = None;
    let mut ad_set: Vec<(usize, u16)> = Vec::new();
    let mut int_pin: Option<bool> = None;
    let mut windows = false;
    let mut odd_word_even = false;
    let mut bank_map: Option<Vec<u8>> = None;
    let mut short_bank: Option<u8> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--steps" => {
                steps = args[i + 1].parse().expect("steps");
                i += 1;
            }
            "--trace" => {
                trace = args[i + 1].parse().expect("trace");
                i += 1;
            }
            "--seconds" => {
                seconds = Some(args[i + 1].parse().expect("seconds"));
                i += 1;
            }
            "--hsi" => {
                hsi = Some(u8::from_str_radix(&args[i + 1], 16).expect("hex HSI pin byte"));
                i += 1;
            }
            "--sto-bit" => {
                let b: u8 = args[i + 1].parse().expect("sto bit 0-7");
                if b > 7 {
                    eprintln!("--sto-bit must be 0-7");
                    std::process::exit(2);
                }
                sto_bit = Some(b);
                i += 1;
            }
            "--ledgers" => {
                ledgers = Some(args[i + 1].clone());
                i += 1;
            }
            "--no-ledgers" => no_ledgers = true,
            "--write-ledger" => write_ledger = true,
            "--prerun" => {
                prerun = Some(args[i + 1].parse().expect("prerun seconds"));
                i += 1;
            }
            "--short-bank" => {
                short_bank = Some(u8::from_str_radix(args[i + 1].trim(), 16).expect("--short-bank: a hex bank, e.g. 1"));
                i += 1;
            }
            "--bank-map" => {
                bank_map = Some(args[i + 1].split(',').map(|b| u8::from_str_radix(b.trim(), 16).expect("bank map: hex banks, e.g. 1,8")).collect());
                i += 1;
            }
            "--lsi-echo" => lsi = Some(LsiModel::EchoA),
            "--ad" => {
                let parsed = args.get(i + 1).and_then(|v| {
                    let (c, n) = v.split_once('=')?;
                    let ch = usize::from_str_radix(c.trim(), 16).ok().filter(|c| *c < 16)?;
                    let n = n.trim();
                    let val = match n.strip_prefix("0x") { Some(h) => u16::from_str_radix(h, 16).ok()?, None => n.parse().ok()? };
                    (val <= 0x3FF).then_some((ch, val))
                });
                match parsed {
                    Some(p) => ad_set.push(p),
                    None => {
                        eprintln!("--ad takes CH=VALUE: channel 0-F, 10-bit counts");
                        std::process::exit(2)
                    }
                }
                i += 1;
            }
            "--windows" => windows = true,
            "--int" => {
                int_pin = match args.get(i + 1).map(String::as_str) {
                    Some("0") => Some(false),
                    Some("1") => Some(true),
                    _ => {
                        eprintln!("--int takes 0 or 1");
                        std::process::exit(2)
                    }
                };
                i += 1;
            }
            "--lsi" => {
                match args.get(i + 1).map(|v| LsiModel::parse(v)) {
                    Some(Ok(m)) => lsi = Some(m),
                    Some(Err(e)) => {
                        eprintln!("{e}");
                        std::process::exit(2)
                    }
                    None => {
                        eprintln!("--lsi needs a model");
                        std::process::exit(2)
                    }
                }
                i += 1;
            }
            "--odd-word-even" => odd_word_even = true,
            "--koeo" => koeo_bench = true,
            "--no-watchdog" => wd = false,
            "--odd-report" => odd_report = true,
            a => {
                eprintln!("unknown arg {}", a);
                std::process::exit(2)
            }
        }
        i += 1;
    }
    let image = match eec_emu::bounded::read_file(&args[1], eec_emu::bounded::MAX_IMAGE_BYTES) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: cannot read {}: {}", args[1], e);
            std::process::exit(1)
        }
    };
    if short_bank.is_some() && bank_map.is_none() {
        eprintln!("error: --short-bank goes with --bank-map");
        std::process::exit(2);
    }
    let layout = bank_map.map(|map| eec_emu::image::BankLayout { map, short: short_bank });
    let loaded = eec_emu::machine_with_layout(&image, layout.as_ref());
    let mut cpu = match loaded {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: cannot load {}: {}", args[1], e);
            std::process::exit(1)
        }
    };
    let is65 = cpu.kind() == CpuKind::I8065;
    if let Some(info) = &cpu.bus.image {
        println!("image: {}", info.summary());
    }
    if !is65 && image.len() != 0x10000 && image.len() > 0xE000 {
        println!("note: image is {} bytes; only the first 0xE000 were mapped at 0x2000", image.len());
    }
    for &(ch, v) in &ad_set {
        cpu.bus.periph.ad_inputs[ch] = v;
    }
    if let Some(x) = cpu.bus.x65.as_deref_mut() {
        if let Some(m) = lsi {
            x.set_lsi_model(m);
        }
        if let Some(level) = int_pin {
            x.set_int_pin(level);
        }
        if odd_word_even {
            x.word_direct_a0 = WordDirectA0::IgnoredEvenBank;
        }
        println!("8065 options: expander inputs {}; odd word-direct {:?}", x.lsi_model().name(), x.word_direct_a0);
    }
    // The profile of the ledger verified for the image's strategy (8061 images only).
    let registry = match (&ledgers, no_ledgers) {
        (Some(_), true) => {
            eprintln!("--ledgers and --no-ledgers exclude each other");
            std::process::exit(2)
        }
        (Some(d), false) => Registry::load_dir(std::path::Path::new(d)).unwrap_or_else(|rs| {
            for r in rs {
                eprintln!("{r}");
            }
            std::process::exit(2)
        }),
        (None, true) => Registry::empty(),
        (None, false) => match eec_emu::library::default_folder() {
            None => Registry::empty(),
            Some(d) => {
                let (reg, bad) = Registry::scan_dirs(&[d]);
                for r in bad {
                    eprintln!("{r}");
                }
                reg
            }
        },
    };
    if write_ledger {
        match eec_emu::library::write_ledger_for(std::path::Path::new(&args[1]), &image, &RegistryLibrary(registry.clone()), false) {
            Ok(w) => {
                println!("ledger written ({}): {}", w.form.name(), w.path.display());
                std::process::exit(0)
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1)
            }
        }
    }
    // The ledger beside the image's file, else the library's of its key (ledger-format.md §5.1):
    // its machine (the crystal, an 8065's odd word-direct rule) for both kinds, its profile for
    // an 8061 image.
    let ledger = {
        let map = eec_emu::identity::code_map(&cpu.bus);
        let id = eec_emu::identity::identify_with(&cpu.bus, &map);
        let located = locate_probe(Some(std::path::Path::new(&args[1])), &Probe::with_identity(&image, &id), &RegistryLibrary(registry.clone()));
        if let Located::Mismatch { reason, .. } | Located::MismatchStop { reason, .. } = &located {
            eprintln!("note: the ledger beside the image is not used: {reason}");
        }
        located.ledger()
    };
    if let Some(l) = &ledger {
        println!("ledger: {} ({})", l.title(), l.key);
        l.machine.apply(&mut cpu);
        // The command line's choice wins over the ledger's.
        if let (true, Some(x)) = (odd_word_even, cpu.bus.x65.as_deref_mut()) {
            x.word_direct_a0 = WordDirectA0::IgnoredEvenBank;
        }
    }
    let profile: Option<&Profile> = if is65 { None } else { ledger.as_ref().map(|l| &l.profile) };
    // Gate: CONSUMERS[key_cycle] "eec-run --prerun", CONSUMERS[self_test] "eec-run --sto-bit",
    // Gate: CONSUMERS[self_test] "eec-run --koeo", CONSUMERS[bench] "eec-run --koeo".
    let kam = profile.and_then(|p| p.key_cycle.as_ref()).map(|k| k.kam.clone());
    if prerun.is_some() && kam.is_none() {
        eprintln!("--prerun needs a key-cycle profile");
        std::process::exit(2);
    }
    let koeo = profile.and_then(|p| Some((p.bench.as_ref()?, p.self_test.as_ref()?)));
    if koeo_bench && koeo.is_none() {
        eprintln!("--koeo needs a bench and a self-test profile");
        std::process::exit(2);
    }
    // The STO line: --sto-bit N (an LSO bit) overrides the self-test profile's line, and keeps
    // its fast-block digit order.
    let sto: Option<SelfTestProfile> = match (sto_bit, profile.and_then(|p| p.self_test.as_ref())) {
        (Some(b), Some(t)) => Some(SelfTestProfile { sto_line: Pin::Lso(b), ..t.clone() }),
        (Some(b), None) => Some(SelfTestProfile {
            sto: "sto".into(),
            sto_line: Pin::Lso(b),
            sti: String::new(),
            sti_line: Pin::Hsi(0),
            sti_counts: None,
            mil_bit: None,
            code_table: None,
            stored_codes: None,
            vip: None,
            fast_digit_order: [1, 2, 3],
            prompt: None,
        }),
        (None, t) => t.cloned(),
    };
    // An HSO line is decoded from the HSO command log, which must hold the whole run.
    if sto.as_ref().is_some_and(|t| t.sto_hso().is_some()) {
        cpu.bus.periph.hso_log_limit = cpu.bus.periph.hso_log_limit.max(harness::HSO_STO_LOG_LIMIT);
    }
    let mut key_on = cpu.states;
    cpu.bus.periph.watchdog_enabled = wd;
    let mut model: Box<dyn InputModel> = Box::new(Static);
    if let (Some(p), Some(kam)) = (prerun, kam) {
        let pre = harness::run_seconds(&mut cpu, &mut Static, p);
        harness::key_cycle(&mut cpu, &kam);
        // Decode only what happens after key-on (LSO is 0 after the reset, and so is an HSO pin).
        cpu.bus.periph.clear_lso_log();
        key_on = cpu.states;
        println!(
            "prerun {:.1} s with STI open ({} instructions, {} watchdog resets, {} illegal), then key cycle (KAM kept)",
            p, pre.instructions, pre.watchdog_resets, pre.illegal
        );
    }
    let start_states = cpu.states;
    if let (true, Some((bench, self_test))) = (koeo_bench, koeo) {
        harness::koeo_inputs(bench, self_test, &mut cpu);
        model = Box::new(BenchPlant::from_profile(bench));
    }
    if let Some(p) = hsi {
        cpu.bus.periph.set_hsi_pins(p);
    }
    // The machine's rate converts --seconds to states, and states back to seconds below.
    let sps = cpu.states_per_second() as f64;
    let end_states = seconds.map(|s| start_states + (s * sps) as u64);
    if end_states.is_some() {
        steps = u64::MAX;
    }

    // Direct-indexed PC histogram (16 lazily-allocated 64K pages; bank 0 for the 8061).
    let mut pc_hist: [Option<Box<[u64; 0x10000]>>; 16] = std::array::from_fn(|_| None);
    let at = |cpu: &Cpu| if is65 { (cpu.fetch_bank() as u32) << 16 | cpu.pc as u32 } else { cpu.pc as u32 };
    let show = |k: u32| if is65 { format!("{:x}:{:04x}", k >> 16, k & 0xFFFF) } else { format!("{:04x}", k) };
    let dis = |cpu: &Cpu, k: u32| if is65 { cpu.decode_in_bank((k >> 16) as u8, k as u16) } else { cpu.decode_at(k as u16) };
    let mut illegal: Vec<(u16, u8)> = Vec::new();
    let mut wd_resets = Vec::new();
    let mut odd_sites: HashMap<u32, u64> = HashMap::new();
    let mut rom_write_sites: HashMap<u32, u64> = HashMap::new();
    for n in 0..steps {
        if end_states.is_some_and(|e| cpu.states >= e) {
            break;
        }
        model.update(&mut cpu);
        if n < trace {
            let ins = cpu.decode_at(cpu.pc);
            if is65 {
                let asp = cpu.bus.mem[0x22] as u16 | (cpu.bus.mem[0x23] as u16) << 8;
                let x = cpu.bus.x65.as_deref().unwrap();
                println!("{:>8} {:x}:{:04x}: {:<32} SP={:04x} ASP={:04x} PSW={:04x} BS={:02x} X={}", n, cpu.fetch_bank(), cpu.pc, ins.to_string(), cpu.sp(), asp, cpu.psw(), x.bank_select, x.expand as u8);
            } else {
                println!("{:>8} {:04x}: {:<24} SP={:04x} PSW={:04x}", n, cpu.pc, ins.to_string(), cpu.sp(), cpu.f.psw());
            }
        }
        let bank = if is65 { (cpu.fetch_bank() & 0x0F) as usize } else { 0 };
        let pc = cpu.pc;
        let page = match &mut pc_hist[bank] {
            Some(p) => p,
            slot => slot.insert(vec![0u64; 0x10000].into_boxed_slice().try_into().expect("64K")),
        };
        page[pc as usize] += 1;
        let rom_writes = |cpu: &Cpu| cpu.bus.x65.as_deref().map_or(cpu.bus.stats.rom_writes, |x| x.stats.rom_writes);
        // 8065: odd word-direct register references (Table 6-6); 8061: odd external word accesses.
        let odd_count = |cpu: &Cpu| cpu.bus.x65.as_deref().map_or(cpu.bus.stats.odd_word_accesses, |x| x.stats.odd_word_direct);
        let (odd0, rw0) = if odd_report { (odd_count(&cpu), rom_writes(&cpu)) } else { (0, 0) };
        let ev = cpu.step();
        if odd_report {
            let pc0 = ((bank as u32) << 16) | pc as u32;
            if odd_count(&cpu) != odd0 {
                *odd_sites.entry(pc0).or_default() += 1;
            }
            if rom_writes(&cpu) != rw0 {
                *rom_write_sites.entry(pc0).or_default() += 1;
            }
        }
        match ev {
            Event::Illegal { addr, op } => {
                if illegal.len() < 20 {
                    illegal.push((addr, op));
                }
            }
            Event::WatchdogReset => wd_resets.push(n),
            _ => {}
        }
    }
    let ms = cpu.states as f64 / sps * 1000.0;
    // Three crystal clocks per state.
    let crystal_mhz = 3.0 * sps / 1e6;
    println!("--- summary ---");
    println!("instructions: {}   machine states: {}  (~{:.1} ms of 8061 time @ {crystal_mhz} MHz)", cpu.stats.instructions, cpu.states, ms);
    println!("final PC {}  SP {:04x}  PSW {:04x}", show(at(&cpu)), cpu.sp(), cpu.psw());
    if is65 {
        let x = cpu.bus.x65.as_deref().expect("8065");
        let taken: Vec<String> = x.stats.interrupts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(p, n)| format!("p{p} {n}")).collect();
        println!("interrupts taken by priority: {}", if taken.is_empty() { "none".to_string() } else { taken.join(", ") });
    } else {
        println!("interrupts taken by bit [HSO2,TMR,AD,HSIdat,EXT,HSO1,HSI1,HSI0]: {:?}", cpu.stats.interrupts);
    }
    println!(
        "watchdog kicks: {}  watchdog resets: {} (main-run steps {:?})",
        cpu.bus.periph.watchdog_kicks,
        cpu.stats.watchdog_resets,
        &wd_resets[..wd_resets.len().min(5)]
    );
    println!("illegal opcodes: {} {:?}", cpu.stats.illegal, illegal.iter().map(|(a, o)| format!("{:04x}:{:02x}", a, o)).collect::<Vec<_>>());
    println!("ROM writes attempted: {} last {:?}   odd word accesses: ext {} (A0-toggle) internal {}", cpu.bus.stats.rom_writes, cpu.bus.stats.last_rom_write, cpu.bus.stats.odd_word_accesses, cpu.bus.stats.odd_word_internal);
    println!("HSO commands queued now: {}  HSO events fired: {}  overflows: {}", cpu.bus.periph.hso_cam.len(), cpu.bus.periph.hso_fired, cpu.bus.periph.hso_overflows);
    println!("HSI pins {:02x} mask {:02x}  captures {} lost {}  queued {}", cpu.bus.periph.hsi_pins(), cpu.bus.periph.hsi_mask, cpu.bus.periph.hsi_captures, cpu.bus.periph.hsi_lost, cpu.bus.periph.hsi_queued());
    if let Some(x) = cpu.bus.x65.as_deref() {
        let st = &x.stats;
        let per = |v: &[u64]| v.iter().enumerate().filter(|(_, n)| **n > 0).map(|(b, n)| format!("{b:x}:{n}")).collect::<Vec<_>>().join(" ");
        println!("8065: fetch bank {:x}  PSW.MB {:x}  RB {}  expansion {}  bank select {:02x} (data {:x}, stack {:x})", cpu.fetch_bank(), cpu.r65.mb, cpu.r65.rb, x.expand, x.bank_select, x.bank_select & 0xF, x.bank_select >> 4);
        println!("8065: ROMBANK by bank [{}]  program bank switches {}  BANKn [{}]  ALT {}  RETEI {}  odd word-direct {}", per(&st.rombank), st.bank_switches, per(&st.bankn), st.alt, st.retei, st.odd_word_direct);
        println!(
            "8065: fetches outside ROM {}  first bad fetch {:?}  absent-bank reads {}  ROM-window writes {} last {:?}  expander input reads {}",
            st.fetch_outside_rom,
            st.first_bad_fetch.map(|(b, a)| format!("{b:x}:{a:04x}")),
            st.absent_bank_reads,
            st.rom_writes,
            st.last_rom_write.map(|(b, a, v)| format!("{b:x}:{a:04x}={v:02x}")),
            st.lsi_reads
        );
    }
    let t0 = start_states as f64 / sps;
    let blocks = match &sto {
        Some(t) => {
            let blocks = harness::sto_blocks_on(&cpu, t, key_on);
            match t.sto_line {
                Pin::Hso(ch) => println!("STO (HSO {}): {} block(s), times since key-on", ch, blocks.len()),
                line => println!("STO (LSO bit {}): {} block(s), times since key-on", line.number(), blocks.len()),
            }
            blocks
        }
        None => {
            println!("STO: no self-test profile for this strategy (give --sto-bit N)");
            Vec::new()
        }
    };
    for b in &blocks {
        let what = match b.class {
            PulseClass::Fast | PulseClass::Slow => {
                let (od, cont) = b.split_at_separator();
                format!("codes {:?}  (on-demand {:?} | continuous {:?})", b.codes, od, cont)
            }
            _ => format!("{} pulse(s)", b.pulses),
        };
        println!("  {:<6} {:9.3}-{:9.3} s  {}", format!("{:?}", b.class), b.start - t0, b.end - t0, what);
    }
    // A code is complete once the decoder's next-code gap has passed after it.
    if let Some(b) = blocks.iter().rev().find(|b| b.class.code_gap().is_some()) {
        let gap = b.class.code_gap().unwrap_or(0.0);
        let run_end = cpu.bus.periph.states as f64 / sps;
        if run_end - b.end < gap {
            println!("  note: the run ended {:.2} s after the last pulse; the last code may be cut off", run_end - b.end);
        }
    }
    if let Some(at) = cpu.bus.periph.lso_log_truncated_at {
        println!(
            "  warning: LSO change log full ({} entries) at {:.3} s; nothing after that was decoded",
            cpu.bus.periph.lso_log_limit,
            at as f64 / sps - t0
        );
    }
    // An HSO STO line's log, which only an HSO line decodes from.
    let hso_full = sto.as_ref().filter(|t| t.sto_hso().is_some()).and_then(|t| harness::sto_log_full_at(&cpu, t));
    if let Some(at) = hso_full {
        println!(
            "  warning: HSO command log full ({} entries) at {:.3} s; nothing after that was decoded",
            cpu.bus.periph.hso_log_limit,
            at as f64 / sps - t0
        );
    }
    if odd_report {
        let mut v: Vec<_> = odd_sites.into_iter().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1));
        println!("odd word access sites:");
        for (pc, n) in v.iter().take(10) {
            println!("  {} {:>8}  {}", show(*pc), n, dis(&cpu, *pc));
        }
        let mut v: Vec<_> = rom_write_sites.into_iter().collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1));
        println!("ROM-window write sites:");
        for (pc, n) in v.iter().take(10) {
            println!("  {} {:>8}  {}", show(*pc), n, dis(&cpu, *pc));
        }
    }
    // Health verdict (exit status 3 if unhealthy): no illegal opcodes, no watchdog resets,
    // the watchdog was serviced, and at least one interrupt was taken.
    // The machine's own verdict (`health::verdict`), with eec-run's HSO-log check after the LSO
    // one, and the watchdog check dropped when the watchdog model is off.
    let mut problems: Vec<&str> = eec_emu::health::verdict(&cpu).into_iter().filter(|p| wd || *p != "no-watchdog-kicks").collect();
    if hso_full.is_some() {
        let at = problems.iter().position(|p| *p == "no-watchdog-kicks" || *p == "no-interrupts").unwrap_or(problems.len());
        problems.insert(at, "hso-log-full");
    }
    if let (true, Some(x)) = (windows, cpu.bus.x65.as_deref()) {
        println!("device windows (address: reads, writes):");
        let mut addrs: Vec<u16> = x.stats.windows.keys().map(|&(a, _)| a).collect();
        addrs.dedup();
        for a in addrs {
            let n = |w: bool| x.stats.windows.get(&(a, w)).copied().unwrap_or(0);
            println!("  {a:04x}: {} {}", n(false), n(true));
        }
        println!("HLOS: count {:#06x}, last written {:#06x}, entered {}", x.hlos.count, x.hlos.last_written, x.hlos.entries);
    }
    let mut top: Vec<(u32, u64)> = Vec::new();
    for (bank, page) in pc_hist.iter().enumerate() {
        let Some(page) = page else { continue };
        let base = (bank as u32) << 16;
        for (pc, &n) in page.iter().enumerate() {
            if n > 0 {
                top.push((base | pc as u32, n));
            }
        }
    }
    top.sort_by_key(|e| std::cmp::Reverse(e.1));
    println!("hottest PCs:");
    for (pc, n) in top.iter().take(12) {
        println!("  {} {:>10}  {}", show(*pc), n, dis(&cpu, *pc));
    }
    if problems.is_empty() {
        println!("verdict: OK");
    } else {
        println!("verdict: FAIL {}", problems.join(","));
        std::process::exit(3);
    }
}
