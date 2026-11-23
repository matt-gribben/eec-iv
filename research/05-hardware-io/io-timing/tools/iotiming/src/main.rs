// iotiming: per-strategy software timing profiler over the eec-emu 8061 core.
//
// usage: iotiming <image> [--xtal MHZ] [--warm S] [--secs S] [--pip PIN:RPM:PPR] [--wave PIN:HZ]...
//                 [--ad CH:COUNTS]... [--engine idle|dyno:RPM:THROTTLE] [--rising]
//                 [--mark HEXPC]... [--peek HEXADDR]... [--top N]
//
// All stimulus frequencies are real-world values; they are converted to emulator machine states
// with the image's crystal (state = 3 / f_xtal), so the code sees the edge spacing in timer ticks
// that it would see on its own board. Every duration is reported in machine states, and in µs at
// that crystal.
//
// Two clocks are kept:
//  - "emu": the emulator's own state count (its coarse per-instruction costs, cpu.rs base_states).
//    It drives the master timer, HSO, HSI and the watchdog in the run.
//  - "ford": the same instruction stream recounted with the Ford EEC-IV Software Manual's
//    per-instruction execution states (chapter 3 instruction pages: taken/not-taken branches,
//    internal/external operand, internal/external stack, shift counts, SIGND +4) and an interrupt
//    entry of 21/23 states (internal/external stack).
use eec_emu::decode::{AOp, AluOp, Instr, Kind, LdKind, ShiftCount, Size};
use eec_emu::engine::{EngineMode, EngineSim};
use eec_emu::harness::InputModel;
use eec_emu::{machine_with_rom, Cpu, Event};
use std::collections::{BTreeMap, BTreeSet};

/// The GUFB (A9L) ledger of the repository's ledger folder, found above this tool's folder.
fn gufb() -> Option<&'static eec_emu::ledger::StrategyLedger> {
    let dir = eec_emu::library::repo_folder_from(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))?;
    let reg = eec_emu::ledger::Registry::load_dir(&dir).ok()?;
    reg.ledgers.iter().find(|l| l.strategy == "GUFB")
}

#[derive(Default, Clone)]
struct Samples(Vec<u64>);
impl Samples {
    fn push(&mut self, v: u64) {
        self.0.push(v);
    }
    fn n(&self) -> usize {
        self.0.len()
    }
    fn summary(&self) -> Option<(u64, u64, u64, u64)> {
        if self.0.is_empty() {
            return None;
        }
        let mut v = self.0.clone();
        v.sort_unstable();
        let p = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
        Some((v[0], p(0.5), p(0.99), *v.last().unwrap()))
    }
}
#[derive(Default, Clone)]
struct SSamples(Vec<i64>);
impl SSamples {
    fn summary(&self) -> Option<(i64, i64, i64)> {
        if self.0.is_empty() {
            return None;
        }
        let mut v = self.0.clone();
        v.sort_unstable();
        Some((v[0], v[(v.len() - 1) / 2], *v.last().unwrap()))
    }
}

struct Opts {
    path: String,
    xtal: f64,
    warm: f64,
    secs: f64,
    waves: Vec<(u8, f64)>,
    ads: Vec<(u8, u16)>,
    engine: Option<String>,
    rising: bool,
    marks: Vec<u16>,
    peeks: Vec<u16>,
    top: usize,
    dcl: bool,
    trap: Option<u16>,
    span: Option<(u16, u16)>,
    defmask: Option<u8>,
}

fn parse_hex(s: &str) -> u16 {
    u16::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex")
}

fn opts() -> Opts {
    let a: Vec<String> = std::env::args().collect();
    let mut o = Opts { path: a[1].clone(), xtal: 15.0, warm: 2.0, secs: 4.0, waves: vec![], ads: vec![], engine: None, rising: false, marks: vec![], peeks: vec![], top: 30, dcl: false, trap: None, span: None, defmask: None };
    let mut i = 2;
    while i < a.len() {
        let v = a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--xtal" => o.xtal = v.parse().unwrap(),
            "--warm" => o.warm = v.parse().unwrap(),
            "--secs" => o.secs = v.parse().unwrap(),
            "--pip" => {
                let p: Vec<&str> = v.split(':').collect();
                let pin: u8 = p[0].parse().unwrap();
                let rpm: f64 = p[1].parse().unwrap();
                let ppr: f64 = p[2].parse().unwrap();
                o.waves.push((pin, rpm / 60.0 * ppr));
            }
            "--wave" => {
                let p: Vec<&str> = v.split(':').collect();
                o.waves.push((p[0].parse().unwrap(), p[1].parse().unwrap()));
            }
            "--ad" => {
                let p: Vec<&str> = v.split(':').collect();
                o.ads.push((p[0].parse().unwrap(), p[1].parse().unwrap()));
            }
            "--engine" => o.engine = Some(v.clone()),
            "--dcl" => {
                o.dcl = true;
                i += 1;
                continue;
            }
            "--rising" => {
                o.rising = true;
                i += 1;
                continue;
            }
            "--mark" => o.marks.push(parse_hex(&v)),
            "--peek" => o.peeks.push(parse_hex(&v)),
            "--trap" => o.trap = Some(parse_hex(&v)),
            "--defmask" => o.defmask = Some(parse_hex(&v) as u8),
            "--span" => {
                let p: Vec<&str> = v.split(':').collect();
                o.span = Some((parse_hex(p[0]), parse_hex(p[1])));
            }
            "--top" => o.top = v.parse().unwrap(),
            x => panic!("unknown option {x}"),
        }
        i += 2;
    }
    o
}

fn r16(cpu: &Cpu, r: u8) -> u16 {
    cpu.bus.peek16(r as u16)
}

fn ea(cpu: &Cpu, a: AOp) -> Option<u16> {
    match a {
        AOp::Direct(x) => Some(x as u16),
        AOp::Imm(_) => None,
        AOp::Indirect(x) | AOp::IndirectInc(x) => Some(r16(cpu, x & 0xFE)),
        AOp::ShortIdx(x, d) => Some(r16(cpu, x).wrapping_add(d as i16 as u16)),
        AOp::LongIdx(x, d) => Some(r16(cpu, x).wrapping_add(d)),
    }
}

fn mode_idx(a: &AOp) -> usize {
    match a {
        AOp::Direct(_) => 0,
        AOp::Imm(_) => 1,
        AOp::Indirect(_) => 2,
        AOp::IndirectInc(_) => 3,
        AOp::ShortIdx(..) => 4,
        AOp::LongIdx(..) => 5,
    }
}

/// (internal, external) execution states per address mode: direct, immediate, indirect,
/// indirect auto-increment, short indexed, long indexed. Ford EEC-IV Software Manual ch. 3.
type Tab = [(u32, u32); 6];
const T2W: Tab = [(4, 4), (5, 5), (6, 11), (7, 12), (6, 11), (7, 12)]; // AD2W, LDW, CMPW ...
const T2B: Tab = [(4, 4), (4, 4), (6, 11), (7, 12), (6, 11), (7, 12)]; // AN2B, LDB, LDZBW ...
const T3W: Tab = [(5, 5), (6, 6), (7, 12), (8, 13), (7, 12), (8, 13)]; // AD3W, AN3W
const T3B: Tab = [(5, 5), (5, 5), (7, 12), (8, 13), (7, 12), (8, 13)]; // AD3B (imm by pattern)
const TST: Tab = [(4, 4), (4, 4), (7, 12), (8, 13), (7, 12), (8, 13)]; // STW, STB
const TML2B: Tab = [(17, 17), (17, 17), (19, 24), (20, 25), (19, 24), (20, 25)];
const TDIVB: Tab = [(18, 18), (18, 18), (20, 25), (21, 26), (20, 25), (21, 26)];
const TML2W: Tab = [(26, 26), (27, 27), (28, 33), (29, 34), (28, 33), (29, 34)]; // = DIVW
const TML3B: Tab = [(18, 18), (18, 18), (20, 25), (21, 26), (20, 25), (21, 26)];
const TML3W: Tab = [(27, 27), (28, 28), (29, 34), (30, 35), (29, 34), (30, 35)];
// PUSHW: internal stack / external stack, each (internal operand, external operand)
const TPUSH_I: Tab = [(8, 8), (9, 9), (11, 15), (12, 16), (11, 15), (12, 16)];
const TPUSH_X: Tab = [(12, 12), (13, 13), (15, 19), (16, 20), (15, 19), (16, 20)];
const TPOP_I: Tab = [(12, 12), (12, 12), (14, 16), (14, 16), (14, 16), (14, 16)];
const TPOP_X: Tab = [(14, 14), (14, 14), (17, 20), (17, 20), (17, 20), (17, 20)];

fn look(t: &Tab, cpu: &Cpu, a: AOp) -> u32 {
    let (i, x) = t[mode_idx(&a)];
    match ea(cpu, a) {
        Some(e) if e >= 0x100 && !matches!(a, AOp::Direct(_)) => x,
        _ => i,
    }
}

/// Ford state count of `ins` before it executes (cpu = pre-step state). `taken` is applied by
/// the caller for conditional branches; NORM's shift count is added by the caller.
fn ford_pre(ins: &Instr, cpu: &Cpu) -> (u32, bool) {
    let spx = r16(cpu, 0x10) >= 0x100;
    let sign = if ins.signed { 4 } else { 0 };
    let mut cond = false;
    let c = match ins.kind {
        Kind::Skip | Kind::Nop | Kind::IntNop | Kind::Illegal(_) => 4,
        Kind::Unary { .. } => 4,
        Kind::Shift { count, .. } => {
            let n = match count {
                ShiftCount::Imm(n) => n as u32,
                ShiftCount::Reg(r) => (cpu.bus.peek8(r as u16) & 0x1F) as u32,
            };
            8 + n
        }
        Kind::Norm { .. } => 11,
        Kind::Sjmp { .. } | Kind::Jump { .. } => 8,
        Kind::Scall { .. } | Kind::Call { .. } => {
            if spx {
                15
            } else {
                12
            }
        }
        Kind::JBit { .. } | Kind::Djnz { .. } => {
            cond = true;
            5
        }
        Kind::Jcc { .. } => {
            cond = true;
            4
        }
        Kind::Ret | Kind::Reti | Kind::Retei => {
            if spx {
                16
            } else {
                12
            }
        }
        Kind::Pushp => {
            if spx {
                12
            } else {
                8
            }
        }
        Kind::Popp => {
            if spx {
                13
            } else {
                9
            }
        }
        Kind::Push { a } => look(if spx { &TPUSH_X } else { &TPUSH_I }, cpu, a),
        Kind::Pop { a } => look(if spx { &TPOP_X } else { &TPOP_I }, cpu, a),
        Kind::Clc | Kind::Stc | Kind::Di | Kind::Ei | Kind::Clrvt | Kind::Bank(_) => 4,
        Kind::Alu2 { op: AluOp::Mul, size, a, .. } => look(if size == Size::Byte { &TML2B } else { &TML2W }, cpu, a),
        Kind::Alu2 { op: AluOp::Div, size, a, .. } => look(if size == Size::Byte { &TDIVB } else { &TML2W }, cpu, a),
        Kind::Alu3 { op: AluOp::Mul, size, a, .. } => look(if size == Size::Byte { &TML3B } else { &TML3W }, cpu, a),
        Kind::Alu3 { size, a, .. } => look(if size == Size::Byte { &T3B } else { &T3W }, cpu, a),
        Kind::Alu2 { size, a, .. } => look(if size == Size::Byte { &T2B } else { &T2W }, cpu, a),
        Kind::Ld { kind, a, .. } => look(if kind == LdKind::Ldw { &T2W } else { &T2B }, cpu, a),
        Kind::St { a, .. } => look(&TST, cpu, a),
    };
    (c + sign, cond)
}

/// Byte ranges the instruction writes (pre-step EA).
fn dests(ins: &Instr, cpu: &Cpu) -> Vec<(u16, u16)> {
    let dbl = |s: Size| match s {
        Size::Byte => 2,
        Size::Word => 4,
        Size::Dword => 8,
    };
    match ins.kind {
        Kind::Unary { size, reg, op } => {
            let n = if op == eec_emu::decode::UnOp::Sex { dbl(size) } else { size.bytes() };
            vec![(reg as u16, n)]
        }
        Kind::Shift { size, reg, .. } => vec![(reg as u16, size.bytes())],
        Kind::Norm { count_reg, reg } => vec![(reg as u16, 4), (count_reg as u16, 1)],
        Kind::Alu3 { op, size, d, .. } => vec![(d as u16, if op == AluOp::Mul { dbl(size) } else { size.bytes() })],
        Kind::Alu2 { op, size, b, .. } => match op {
            AluOp::Cmp => vec![],
            AluOp::Mul | AluOp::Div => vec![(b as u16, dbl(size))],
            _ => vec![(b as u16, size.bytes())],
        },
        Kind::Ld { kind, b, .. } => vec![(b as u16, if kind == LdKind::Ldb { 1 } else { 2 })],
        Kind::St { size, a, .. } => ea(cpu, a).map(|e| vec![(e, size.bytes())]).unwrap_or_default(),
        Kind::Pop { a } => ea(cpu, a).map(|e| vec![(e, 2)]).unwrap_or_default(),
        Kind::Djnz { reg, .. } => vec![(reg as u16, 1)],
        _ => vec![],
    }
}

fn hits(ds: &[(u16, u16)], addr: u16) -> bool {
    ds.iter().any(|&(a, n)| addr >= a && (addr as u32) < a as u32 + n as u32)
}

#[derive(Default)]
struct BitLog {
    changes: [Vec<u64>; 8],
    writers: [BTreeSet<u16>; 8],
    writes: u64,
    write_times: Vec<u64>,
    write_pcs: BTreeMap<u16, u64>,
}
impl BitLog {
    fn note(&mut self, pc: u16, t: u64, old: u8, new: u8) {
        self.writes += 1;
        self.write_times.push(t);
        *self.write_pcs.entry(pc).or_default() += 1;
        let ch = old ^ new;
        for b in 0..8 {
            if ch & (1 << b) != 0 {
                self.changes[b].push(t);
                self.writers[b].insert(pc);
            }
        }
    }
}

#[derive(Default)]
struct ChanHso {
    cmds: u64,
    sets: u64,
    clears: u64,
    lead: SSamples,
    pcs: BTreeMap<u16, u64>,
    // successive command fire-time deltas per command byte (machine states)
    last_time: BTreeMap<u8, u64>,
    dt: BTreeMap<u8, Samples>,
    cmdset: BTreeMap<u8, u64>,
}

fn main() {
    let o = opts();
    let rom = std::fs::read(&o.path).expect("read image");
    let mut cpu = machine_with_rom(&rom).expect("load");
    let sps_real = o.xtal * 1e6 / 3.0; // machine states per real second on this board
    let us = |s: u64| s as f64 / sps_real * 1e6;
    let mut eng: Option<EngineSim> = None;
    let mut dyno: Option<(f64, f64)> = None;
    let mut last_ramp = 0u64;
    if let Some(e) = &o.engine {
        // GUFB's ledger, read at run time from the repository (nothing is compiled in).
        let sim = gufb().and_then(EngineSim::for_ledger);
        let mut sim = sim.expect("the GUFB ledger (research/09-calibrations) declares an engine profile");
        sim.set_temperature(90.0);
        sim.ctl.mode = EngineMode::Crank;
        sim.ctl.auto_start = true;
        if let Some(rest) = e.strip_prefix("dyno:") {
            let p: Vec<&str> = rest.split(':').collect();
            dyno = Some((p[0].parse::<f64>().unwrap(), p[1].parse::<f64>().unwrap()));
        }
        eng = Some(sim);
    }
    for &(ch, v) in &o.ads {
        cpu.bus.periph.ad_inputs[ch as usize] = v;
    }
    cpu.bus.periph.hsi_irq_rising_only = o.rising;
    for &(pin, hz) in &o.waves {
        let half = (sps_real / hz / 2.0).round() as u64;
        cpu.bus.periph.set_hsi_square_wave(pin, half);
    }
    let warm_end = (o.warm * sps_real) as u64;
    let mut dcl = eec_emu::dcl::Dcl::new();
    let mut dcl_state = 0u8; // 0 off/not yet, 1 streaming
    if o.dcl {
        cpu.bus.attach_cart(0x0900);
    }
    let pid_tok = eec_emu::dcl::Token::new(0x21, 6);
    let end = ((o.warm + o.secs) * sps_real) as u64;

    // ---- records
    let mut ford: u64 = 0; // ford clock (all levels)
    let mut ford_bg: u64 = 0; // ford clock, base level only
    let mut emu_bg: u64 = 0;
    let (mut def_emu, mut def_ford) = (0u64, 0u64);
    let mut isr_stack: Vec<(u8, u64, u64)> = vec![]; // (bit, entry emu, entry ford)
    let mut irq_n = [0u64; 8];
    let mut irq_iv = vec![Samples::default(); 8];
    let mut irq_last = [None::<u64>; 8];
    let mut irq_dur_emu = vec![Samples::default(); 8];
    let mut irq_dur_ford = vec![Samples::default(); 8];
    let mut irq_lat = vec![Samples::default(); 8];
    let mut pend_since = [None::<u64>; 8];
    let mut irq_ford_sum = [0u64; 8];
    let mut di_start: Option<(u64, u64, u16)> = None;
    let mut di_win: Vec<(u64, u64, u16)> = vec![];
    let mut marks: BTreeMap<u16, Vec<(u64, u64, u64)>> = o.marks.iter().map(|&m| (m, vec![])).collect();
    let mut entries: BTreeMap<u16, (u64, Samples, Option<u64>)> = BTreeMap::new();
    let mut lso = BitLog::default();
    let mut bidi = BitLog::default();
    let mut ext: BTreeMap<u16, BitLog> = BTreeMap::new();
    let mut ad: BTreeMap<u8, (Samples, Option<u64>, BTreeMap<u16, u64>, u64)> = BTreeMap::new();
    let mut ad_seq: Vec<u8> = vec![];
    let mut wd_last: Option<u64> = None;
    let mut wd_iv = Samples::default();
    let mut wd_pcs: BTreeMap<u16, u64> = BTreeMap::new();
    let mut mask_w: BTreeMap<(u16, u8), u64> = BTreeMap::new();
    let mut hsimask_w: BTreeMap<(u16, u8), u64> = BTreeMap::new();
    let mut hso: BTreeMap<u8, ChanHso> = BTreeMap::new();
    let mut cam_max = 0usize;
    let mut hsi_q_max = 0usize;
    let mut hsi_age = Samples::default();
    let mut hsi_pop_pcs: BTreeMap<u16, u64> = BTreeMap::new();
    let mut hsi_lost0 = 0u64;
    let mut hso_ovf0 = 0u64;
    let mut instr_n = 0u64;
    let (mut emu_total, mut ford_total) = (0u64, 0u64);
    let mut wd_resets = 0u64;
    let mut illegal = 0u64;
    let mut recording = false;
    let mut prev_dep0_xfer = false;
    let mut trapped = false;
    let mut span_open: Option<(u64, u64)> = None;
    let mut span_emu = Samples::default();
    let mut span_ford = Samples::default();
    let mut ring: std::collections::VecDeque<(u16, usize, u16)> = std::collections::VecDeque::new();

    while cpu.states < end {
        if !recording && cpu.states >= warm_end {
            recording = true;
            hsi_lost0 = cpu.bus.periph.hsi_lost;
            hso_ovf0 = cpu.bus.periph.hso_overflows;
        }
        if let Some(e) = eng.as_mut() {
            if let Some((rpm, thr)) = dyno {
                if e.ctl.mode == EngineMode::Run && e.state.mode_s > 3.0 && cpu.states - last_ramp > 4096 {
                    last_ramp = cpu.states;
                    // ramp to the dyno point once the engine has started on its own
                    e.ctl.hold_rpm = true;
                    e.ctl.rpm = (e.ctl.rpm.max(e.state.rpm) + 5.0).min(rpm);
                    e.ctl.throttle = thr;
                    e.ctl.mph = e.ctl.rpm / 6000.0 * 120.0;
                    e.ctl.gear = 4;
                }
            }
            e.update(&mut cpu);
        }
        if o.dcl {
            if dcl_state == 0 && cpu.states >= (2.2 * sps_real) as u64 && !recording {
                let a = dcl.echo_module_id(&mut cpu);
                let b = dcl.go_cart(&mut cpu);
                let c = dcl.read_pid_values(&mut cpu, &[vec![1, 2, 3, 4, 5]]).map(|v| v.len());
                eprintln!("dcl: echo {:?} go_cart {:?} pid values {:?} at {:.3}s", a, b, c, cpu.states as f64 / sps_real);
                dcl_state = 1;
            }
            dcl.service(&mut cpu);
            if dcl_state == 1 && dcl.host.queued() == 0 {
                dcl.host.queue(eec_emu::dcl::Plan::command(pid_tok, 0));
            }
        }
        let pc = cpu.pc;
        if recording && o.trap == Some(pc) && !trapped {
            trapped = true;
            println!("TRAP at {:04x} t={:.6}s depth {} SP {:04x}; last instructions:", pc, cpu.states as f64 / sps_real, isr_stack.len(), r16(&cpu, 0x10));
            for (p, d, sp) in ring.iter() {
                println!("  {:04x} depth {} SP {:04x}  {}", p, d, sp, cpu.decode_at(*p));
            }
        }
        if ring.len() >= 80 {
            ring.pop_front();
        }
        ring.push_back((pc, isr_stack.len(), r16(&cpu, 0x10)));
        let ins = cpu.decode_at(pc);
        let (fc0, cond) = ford_pre(&ins, &cpu);
        let ds = dests(&ins, &cpu);
        let depth = isr_stack.len();
        let s0 = cpu.states;
        let lso0 = cpu.bus.periph.lso;
        let bidi0 = cpu.bus.periph.bidir_out;
        let ext0: Vec<(u16, u8)> = ds.iter().flat_map(|&(a, n)| (a..a.saturating_add(n)).filter(|x| (0x0900..=0x09FF).contains(x)).map(|x| (x, cpu.bus.peek8(x))).collect::<Vec<_>>()).collect();
        let cam0 = cpu.bus.periph.hso_cam.len();
        let fired0 = cpu.bus.periph.hso_fired;
        let timer0 = cpu.bus.periph.timer;
        let q0 = cpu.bus.periph.hsi_queued();
        let cap0 = cpu.bus.periph.hsi_captures;
        let hold_t = cpu.bus.periph.peek_sfr(0x0E) as u16 | (cpu.bus.periph.peek_sfr(0x0F) as u16) << 8;
        let kicks0 = cpu.bus.periph.watchdog_kicks;
        let ev = cpu.step();
        instr_n += 1;
        match ev {
            Event::WatchdogReset => {
                wd_resets += 1;
                isr_stack.clear();
                continue;
            }
            Event::Illegal { .. } => illegal += 1,
            _ => {}
        }
        let irq = if let Event::Interrupt { bit, .. } = ev { Some(bit) } else { None };
        let entry_cost_emu = if irq.is_some() { 21 } else { 0 };
        let s1 = cpu.states - entry_cost_emu; // end of the instruction itself
        // taken?
        let next = ins.addr.wrapping_add(ins.len as u16);
        let after_pc = if irq.is_some() { cpu.bus.peek16(r16(&cpu, 0x10)) } else { cpu.pc };
        let mut fc = fc0;
        if cond && after_pc != next {
            fc += 4;
        }
        if let Kind::Norm { count_reg, .. } = ins.kind {
            fc += (cpu.bus.peek8(count_reg as u16) & 0x1F) as u32;
        }
        ford += fc as u64;
        if depth == 0 {
            ford_bg += fc as u64;
            emu_bg += s1 - s0;
            if recording && Some(cpu.bus.periph.int_mask) == o.defmask {
                def_emu += s1 - s0;
                def_ford += fc as u64;
            }
        }
        if recording {
            emu_total += s1 - s0;
            ford_total += fc as u64;
        }
        // RETI closes the innermost ISR
        if matches!(ins.kind, Kind::Reti) {
            if let Some((bit, e_emu, e_ford)) = isr_stack.pop() {
                if recording {
                    irq_dur_emu[bit as usize].push(s1 - e_emu);
                    irq_dur_ford[bit as usize].push(ford - e_ford);
                    irq_ford_sum[bit as usize] += ford - e_ford;
                }
            }
        }
        // span: from START to the next END (emu states, ford states)
        if recording {
            if let Some((a, b)) = o.span {
                if pc == a && span_open.is_none() {
                    span_open = Some((s0, ford - fc as u64));
                } else if pc == b {
                    if let Some((se, fe)) = span_open.take() {
                        span_emu.push(s1 - se);
                        span_ford.push(ford - fe);
                    }
                }
            }
        }
        // marks
        if recording {
            if let Some(v) = marks.get_mut(&pc) {
                v.push((s0, ford_bg, ford));
            }
        }
        // base-level transfer targets
        if depth == 0 && irq.is_none() {
            if prev_dep0_xfer && recording {
                let e = entries.entry(pc).or_insert((0, Samples::default(), None));
                e.0 += 1;
                if let Some(l) = e.2 {
                    e.1.push(s0 - l);
                }
                e.2 = Some(s0);
            }
            prev_dep0_xfer = matches!(ins.kind, Kind::Call { .. } | Kind::Scall { .. } | Kind::Ret);
        }
        // interrupt entry
        let spx = r16(&cpu, 0x10) >= 0x100;
        if let Some(bit) = irq {
            let ec = if spx { 23 } else { 21 };
            let e_ford = ford;
            ford += ec;
            if recording {
                ford_total += ec;
                emu_total += 21;
                irq_n[bit as usize] += 1;
                if let Some(l) = irq_last[bit as usize] {
                    irq_iv[bit as usize].push(s1 - l);
                }
                let lat = pend_since[bit as usize].map(|p| s1.saturating_sub(p)).unwrap_or(0);
                irq_lat[bit as usize].push(lat);
            }
            irq_last[bit as usize] = Some(s1);
            pend_since[bit as usize] = None;
            isr_stack.push((bit, s1, e_ford));
        }
        let pend = cpu.bus.periph.int_pending & cpu.bus.periph.int_mask;
        for b in 0..8 {
            if pend & (1 << b) != 0 && pend_since[b].is_none() {
                pend_since[b] = Some(s1);
            } else if pend & (1 << b) == 0 {
                pend_since[b] = None;
            }
        }
        // DI windows at base level
        if isr_stack.is_empty() {
            if !cpu.f.i && di_start.is_none() {
                di_start = Some((s1, ford, pc));
            } else if cpu.f.i {
                if let Some((se, fe, p)) = di_start.take() {
                    if recording {
                        di_win.push((s1 - se, ford - fe, p));
                    }
                }
            }
        }
        if !recording {
            continue;
        }
        // writes
        if hits(&ds, 0x02) {
            lso.note(pc, s1, lso0, cpu.bus.periph.lso);
        }
        if hits(&ds, 0x03) {
            bidi.note(pc, s1, bidi0, cpu.bus.periph.bidir_out);
        }
        for (a, old) in ext0 {
            let new = cpu.bus.peek8(a);
            ext.entry(a).or_default().note(pc, s1, old, new);
        }
        if hits(&ds, 0x04) {
            let ch = cpu.bus.periph.peek_sfr(0x04) & 0x0F;
            let e = ad.entry(ch).or_insert((Samples::default(), None, BTreeMap::new(), 0));
            if let Some(l) = e.1 {
                e.0.push(s1 - l);
            }
            e.1 = Some(s1);
            *e.2.entry(pc).or_default() += 1;
            e.3 += 1;
            if ad_seq.len() < 400 {
                ad_seq.push(ch);
            }
        }
        if cpu.bus.periph.watchdog_kicks != kicks0 {
            if let Some(l) = wd_last {
                wd_iv.push(s1 - l);
            }
            wd_last = Some(s1);
            *wd_pcs.entry(pc).or_default() += 1;
        }
        if hits(&ds, 0x08) {
            *mask_w.entry((pc, cpu.bus.periph.int_mask)).or_default() += 1;
        }
        if hits(&ds, 0x0C) {
            *hsimask_w.entry((pc, cpu.bus.periph.hsi_mask)).or_default() += 1;
        }
        // HSO commands entered this step
        let p = &cpu.bus.periph;
        let fired = (p.hso_fired - fired0) as usize;
        let len1 = p.hso_cam.len();
        cam_max = cam_max.max(len1);
        let newn = (len1 + fired).saturating_sub(cam0);
        if newn > 0 && hits(&ds, 0x0D) {
            for e in &p.hso_cam[len1.saturating_sub(newn)..] {
                let ch = e.cmd & 0x0F;
                let c = hso.entry(ch).or_default();
                c.cmds += 1;
                if ch <= 9 {
                    if e.cmd & 0x10 != 0 {
                        c.sets += 1
                    } else {
                        c.clears += 1
                    }
                }
                *c.cmdset.entry(e.cmd).or_default() += 1;
                let lead = e.time.wrapping_sub(timer0) as i16 as i64;
                c.lead.0.push(lead);
                *c.pcs.entry(pc).or_default() += 1;
                let fire = (s1 as i64 + lead * 12).max(0) as u64;
                if let Some(lt) = c.last_time.insert(e.cmd, fire) {
                    c.dt.entry(e.cmd).or_default().push(fire.saturating_sub(lt));
                }
            }
        }
        // HSI pops
        let q1 = p.hsi_queued();
        hsi_q_max = hsi_q_max.max(q1).max(q0);
        let pops = (q0 + (p.hsi_captures - cap0) as usize).saturating_sub(q1);
        if pops > 0 {
            hsi_age.push(timer0.wrapping_sub(hold_t) as u64 * 12);
            *hsi_pop_pcs.entry(pc).or_default() += 1;
        }
    }

    // ---------------------------------------------------------------- report
    let p = &cpu.bus.periph;
    println!("# iotiming {}", std::env::args().skip(1).collect::<Vec<_>>().join(" "));
    println!("image {}  xtal {} MHz  state {:.4} us  timer tick {:.3} us", o.path, o.xtal, 3.0 / o.xtal, 36.0 / o.xtal);
    println!("recorded {:.3} s real (after {:.3} s warm-up); instructions {}; watchdog resets {}; illegal {}", o.secs, o.warm, instr_n, wd_resets, illegal);
    println!("emu states recorded {}  ford-recount states {}  ratio ford/emu {:.3}", emu_total, ford_total, ford_total as f64 / emu_total.max(1) as f64);
    println!("base-level share: emu {:.1}% of states", 100.0 * emu_bg as f64 / cpu.states as f64);
    if let Some(m) = o.defmask {
        println!("base level with INT_Mask = {:02x} (deferred level): emu {:.1}% of recorded states, ford {:.1}% of recorded ford states", m, 100.0 * def_emu as f64 / emu_total.max(1) as f64, 100.0 * def_ford as f64 / ford_total.max(1) as f64);
    }
    println!("final: SP {:04x}  INT_Mask {:02x}  HSI_Mask {:02x}  LSO {:02x}  BIDI {:02x}  pending {:02x}", r16(&cpu, 0x10), p.int_mask, p.hsi_mask, p.lso, p.bidir_out, p.int_pending);
    for a in &o.peeks {
        println!("peek {:04x} = {:04x}", a, cpu.bus.peek16(*a));
    }
    if let Some(e) = &eng {
        let r = eec_emu::engine::A9lReadings::read_with(e.cfg.ledger.dashboard(), &cpu);
        println!("engine: sim rpm {:.0}  module rpm {:.0}  synced {}  spark {:.1}  pw {:.2} ms  mode {:?}", e.state.rpm, r.rpm, r.synced, r.spark_adv, r.pw_ms, e.ctl.mode);
    }
    let names = ["HSO2 0x2010", "TIMER_OVF 0x2012", "AD_DONE 0x2014", "HSI_DATA 0x2016", "EXT_INT 0x2018", "HSO1 0x201A", "HSI1 0x201C", "HSI0 0x201E"];
    println!("\n## interrupts (rates per real second; durations entry..RETI inclusive of nesting)");
    println!("vector              n     rate/s   interval us min/med/max            dur emu us min/med/p99/max          dur ford us min/med/p99/max          latency us med/p99/max   ford load %");
    for b in 0..8 {
        if irq_n[b] == 0 {
            continue;
        }
        let iv = irq_iv[b].summary().map(|(a, m, _, x)| format!("{:9.1}/{:9.1}/{:9.1}", us(a), us(m), us(x))).unwrap_or_default();
        let de = irq_dur_emu[b].summary().map(|(a, m, q, x)| format!("{:7.1}/{:7.1}/{:7.1}/{:7.1}", us(a), us(m), us(q), us(x))).unwrap_or_default();
        let df = irq_dur_ford[b].summary().map(|(a, m, q, x)| format!("{:7.1}/{:7.1}/{:7.1}/{:7.1}", us(a), us(m), us(q), us(x))).unwrap_or_default();
        let la = irq_lat[b].summary().map(|(_, m, q, x)| format!("{:6.1}/{:6.1}/{:6.1}", us(m), us(q), us(x))).unwrap_or_default();
        println!("{:16} {:7} {:9.1}  {}  {}  {}  {}  {:5.1}", names[b], irq_n[b], irq_n[b] as f64 / o.secs, iv, de, df, la, 100.0 * us(irq_ford_sum[b]) / 1e6 / o.secs);
    }
    println!("INT_Mask writes (pc, value, count): {}", mask_w.iter().map(|((pc, v), n)| format!("{:04x}:{:02x}x{}", pc, v, n)).collect::<Vec<_>>().join(" "));
    println!("HSI_Mask writes (pc, value, count): {}", hsimask_w.iter().map(|((pc, v), n)| format!("{:04x}:{:02x}x{}", pc, v, n)).collect::<Vec<_>>().join(" "));
    let mut di = di_win.clone();
    di.sort_by_key(|w| std::cmp::Reverse(w.1));
    println!("base-level interrupt-disabled windows: {}  longest (ford us, emu us, DI pc): {}", di.len(), di.iter().take(5).map(|(e, f, pc)| format!("{:.1}/{:.1}@{:04x}", us(*f), us(*e), pc)).collect::<Vec<_>>().join(" "));

    if let Some((a, b)) = o.span {
        let f = |s: &Samples| s.summary().map(|(x, m, q, y)| format!("{:.1}/{:.1}/{:.1}/{:.1}", us(x), us(m), us(q), us(y))).unwrap_or("-".into());
        println!("\nspan {:04x}->{:04x}: n {}  emu us min/med/p99/max {}  ford us {}", a, b, span_emu.n(), f(&span_emu), f(&span_ford));
    }
    println!("\n## background markers (interval between hits: emu us min/med/max; base-level-only ford us min/med/max)");
    for (m, v) in &marks {
        let mut ie = Samples::default();
        let mut ib = Samples::default();
        let mut ia = Samples::default();
        for w in v.windows(2) {
            ie.push(w[1].0 - w[0].0);
            ib.push(w[1].1 - w[0].1);
            ia.push(w[1].2 - w[0].2);
        }
        let f = |s: &Samples| s.summary().map(|(a, m, _, x)| format!("{:.0}/{:.0}/{:.0}", us(a), us(m), us(x))).unwrap_or("-".into());
        println!("mark {:04x}: hits {}  emu-wall {}  ford-bg-only {}  ford-all {}", m, v.len(), f(&ie), f(&ib), f(&ia));
    }
    let mut ent: Vec<_> = entries.iter().collect();
    ent.sort_by_key(|(_, e)| std::cmp::Reverse(e.0));
    println!("base-level routine entries (after call/ret at depth 0), top {}: pc count med-interval-us max-interval-us", o.top);
    for (pc, e) in ent.iter().take(o.top) {
        let s = e.1.summary();
        println!("  {:04x} {:6} {:9.0} {:9.0}", pc, e.0, s.map(|x| us(x.1)).unwrap_or(0.0), s.map(|x| us(x.3)).unwrap_or(0.0));
    }

    println!("\n## HSO (lead = time tag - timer when the command was written, ticks; dt = interval between successive commands with the same byte, by fire time, us min/med/max)");
    println!("CAM max occupancy {} of 12; holding-register overwrites {}; commands fired {}", cam_max, p.hso_overflows - hso_ovf0, p.hso_fired);
    for (ch, c) in &hso {
        let l = c.lead.summary().map(|(a, m, x)| format!("{}/{}/{}", a, m, x)).unwrap_or_default();
        let dts: Vec<String> = c.dt.iter().filter_map(|(cmd, s)| s.summary().map(|(a, m, _, x)| format!("{:02x}:{:.0}/{:.0}/{:.0}us", cmd, us(a), us(m), us(x)))).collect();
        println!("ch {:x}: cmds {:6} sets {:6} clears {:6} lead ticks min/med/max {}  cmd bytes {}  pcs {}  dt {}", ch, c.cmds, c.sets, c.clears, l, c.cmdset.iter().map(|(k, v)| format!("{:02x}x{}", k, v)).collect::<Vec<_>>().join(","), c.pcs.iter().map(|(k, v)| format!("{:04x}x{}", k, v)).collect::<Vec<_>>().join(","), dts.join(" "));
    }

    println!("\n## HSI");
    println!("FIFO+holding max occupancy {}  lost {}  captures {}  pops {}", hsi_q_max, p.hsi_lost - hsi_lost0, p.hsi_captures, hsi_age.n());
    if let Some((a, m, q, x)) = hsi_age.summary() {
        println!("age at pop (emu, from time tag): min {:.1} med {:.1} p99 {:.1} max {:.1} us", us(a), us(m), us(q), us(x));
    }
    println!("pop pcs: {}", hsi_pop_pcs.iter().map(|(k, v)| format!("{:04x}x{}", k, v)).collect::<Vec<_>>().join(" "));

    println!("\n## A/D starts per channel (interval emu us min/med/max; writer pcs)");
    for (ch, e) in &ad {
        let s = e.0.summary().map(|(a, m, _, x)| format!("{:.0}/{:.0}/{:.0}", us(a), us(m), us(x))).unwrap_or_default();
        println!("ch {:2}: starts {:6} rate {:8.1}/s  interval {}  pcs {}", ch, e.3, e.3 as f64 / o.secs, s, e.2.iter().map(|(k, v)| format!("{:04x}x{}", k, v)).collect::<Vec<_>>().join(","));
    }
    println!("first starts in order: {}", ad_seq.iter().take(120).map(|c| format!("{}", c)).collect::<Vec<_>>().join(" "));

    println!("\n## watchdog");
    if let Some((a, m, _, x)) = wd_iv.summary() {
        println!("kicks {}  interval us min {:.1} med {:.1} max {:.1}  pcs {}", wd_iv.n() + 1, us(a), us(m), us(x), wd_pcs.iter().map(|(k, v)| format!("{:04x}x{}", k, v)).collect::<Vec<_>>().join(" "));
    }

    let port = |name: &str, l: &BitLog| {
        let wi = {
            let mut s = Samples::default();
            for w in l.write_times.windows(2) {
                s.push(w[1] - w[0]);
            }
            s.summary().map(|(a, m, _, x)| format!("{:.0}/{:.0}/{:.0}", us(a), us(m), us(x))).unwrap_or("-".into())
        };
        println!("{}: writes {}  write interval us min/med/max {}  writer pcs {}", name, l.writes, wi, l.write_pcs.iter().map(|(k, v)| format!("{:04x}x{}", k, v)).collect::<Vec<_>>().join(","));
        for b in 0..8 {
            let c = &l.changes[b];
            if c.is_empty() {
                continue;
            }
            let mut s = Samples::default();
            for w in c.windows(2) {
                s.push(w[1] - w[0]);
            }
            let st = s.summary().map(|(a, m, _, x)| format!("{:.0}/{:.0}/{:.0}", us(a), us(m), us(x))).unwrap_or("-".into());
            println!("   bit {}: changes {:6}  interval us min/med/max {}  changing pcs {}", b, c.len(), st, l.writers[b].iter().map(|x| format!("{:04x}", x)).collect::<Vec<_>>().join(","));
        }
    };
    println!("\n## ports");
    port("LSO 0x02", &lso);
    port("BIDI 0x03", &bidi);
    for (a, l) in &ext {
        if l.writes > 0 {
            port(&format!("EXT {:04x}", a), l);
        }
    }
}
