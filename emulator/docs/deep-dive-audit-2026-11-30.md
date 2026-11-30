# Deep-Dive Implementation Audit — `eec-iv` / `emulator/` Workspace

**Date:** 2026-11-30  
**Base commit:** `4d12320b` (`ruth-bob-torque-oil-friction`, plus 12 uncommitted modified files in working tree); verified against `04d771f1` (see below)  
**Scope:** `emulator/` workspace (~87.8k LOC across `eec-emu`, `eec-bench`, and `eec-ui`), plus `definitions/` and `tests/`  
**Methodology:** Adversarial source-level audit of hardware emulation, physical plant models, data/parser layer, session/UI/CLI architecture, performance hot paths, and `AGENTS.md` compliance. Every finding below is verified directly from source lines.

---

## Verification against `04d771f1` (2026-11-30)

Every finding was re-read against the code at `04d771f1`. Line numbers above are from `4d12320b` and are stale.

* **Wrong, no change:** 1.9(c), 3.3.2, 3.4.2 (`cyl` comes from a validated permutation), 3.6 NaN (`defs.rs` rejects `full <= open`), 4.3.3 (`bank_of` is the voice's only input today), the 4.4 `run_hsi_generators` burst (unpowered time runs in 120-state slots), 6.2 multi-line arrays (valid TOML 1.0), 6.3 corpus skips (the corpus is tracked in git).
* **Re-specified by research** (`research/08-emulator-notes/audit-2026-11-30-traces.md`):
  * 1.1: 0x1B b4-b0 count *empty unreserved* slots. The real gap was that the CAM modelled no reservation (0x1B b7) and no manual load, which 78 of 80 corpus 8065 images use at boot. Built on branch `cam-reservation`.
  * 1.9(d): 0x18 and 0x1C are word read-only. The word read of 0x18 returned the LSI byte as its high byte; it should return HSO8-15.
* **Severity lowered:**
  * 1.2 Critical → High: the HSI mask is cleared at reset, so the FIFO is not flooded; only priorities 18/20 were raised stale.
  * 1.3 → Medium.
  * 1.6 → Low: production always builds a fresh `Bus`.
  * 1.7 → Low.
* **Missed by the audit:**
  * `Bus::peek_at` with no bank falls back to the 8061 view on an 8065.
  * `ui/src/hex_window.rs` reads files unbounded.
  * Leaving the engine plant also leaves the expander switch bits and the MAP wave running.
  * `Voice::render` allocates on the audio thread.
* **Fixed on branch `audit-fixes-a` (batch A):** 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9(a), 1.9(b), and the 1.9(d) 0x18/0x1C part.
* **Pre-existing failures, also on `main`:** `engine_natural::natural_breathing_is_pinned`, `key_a9l::clear_flood_at_wot_cranking`, `key_a9l::phase_follows_a9l_flags_through_a_cold_start`.

---

## Executive Summary

The codebase has strong 8061 instruction coverage and extensive corpus regression tests, but a ruthless pass across the ~88k LOC workspace exposes serious defects across six areas:

1. **Critical 8061/8065 hardware emulation bugs** — hardcoded placeholder SFR `0x1B`, 8065 IRQs surviving full power-down, unbounded `hsi_capture_queue` growth and stale edge replay across key-off/on, pre-tick HSO timestamps on 8065, `ext_stack` cycle-cost leakage on 8065 interrupt entry, missing watchdog check during 8061 vectoring, and bus-reuse HSI corruption.
2. **Half-integrated 8065 support in core tooling** — `disassemble`, `diff`, `write_ram`, `ReadWord`, `TableCursor`, `sto::hso_changes`, `Program::build`, and `rev_limit_rpm` still leak flat 8061 assumptions onto banked 8065 images, silently producing wrong output or corrupting state.
3. **Engine, vehicle, and thermodynamic modelling errors** — continuous physics clock drift relative to CPU states, broken manual-car low-speed braking and inverted engine-braking efficiency, negative `cylinder_flow` on high-vacuum/boosted overrun, dropped TFI SPOUT pulses, underflow/mis-mapping on cylinder/port indexing, and distorted low-load overrun afterfire temperatures in the uncommitted `TorqueMap` WIP.
4. **Severe hot-path performance & real-time audio bugs** — a 1 kHz heap-allocating ROM table scan in `phase.rs` (`after_start_end`), unconditional per-instruction writes into an 8 MiB `Session::executed` buffer, per-millisecond `Vec<bool>` clones in `Gearbox::select`, unbounded `StoTrack::edges`, and a blocking `Mutex` + allocation + wrong cache key (`bank_of`) in `ui/src/sound_out.rs`.
5. **Direct `AGENTS.md` architectural violations** — public API field `"a9l_features"`, A9L-tuned `Model::default().knock_tau` applied globally to all engines, hardcoded `research/09-calibrations` defaults in production binaries, bounded I/O bypasses (`fs::read`/`fs::read_to_string`), 157 `Result<_, String>` production signatures, and multi-thousand-line monoliths (`ledger.rs` at 8,464 LOC).
6. **Parser, CLI, and data robustness issues** — reachable panics in `eec-run` CLI parsing and `dcl::pid_values`, silent `i64 -> f64` overflow coercion and multiline-in-inline-table bypass in `toml.rs`, silent directory-missing success in `DefSet::load_dir`, and workspace/test hygiene issues.

---

## 1. Critical Hardware & CPU Emulation Bugs (8061 / 8065)

### 1.1 [High] 8065 SFR `0x1B` returns hardcoded `0x1E` instead of live CAM usage
* **Location:** `emulator/src/bus65.rs:1460-1463` (cf. `emulator/src/periph65.rs:208`)
* **Details:** Even though `Ext65::cam` and `Cam65::used()` are implemented and wired to `0x0D`/`0x1E`/`0x1F`, `sfr65_peek8(0x1B)` still returns `0x1E | if self.x65().watchdog_reset_flag { 0x40 } else { 0 }` (with a stale comment `"the 8065 CAM is V2e"`).
* **Impact:** Any 8065 strategy checking `0x1B` for remaining/used HSO CAM slots is always told all 30 slots are free.

### 1.2 [Critical] 8065 power-down leaves IRQs intact, leaks `hsi_capture_queue` unboundedly, and floods the FIFO on power-up
* **Locations:** `emulator/src/power.rs:413-443`, `emulator/src/periph.rs:546-548`, `emulator/src/bus65.rs:1036-1064`
* **Details:**
  1. `ModulePower::power_down()` and `power_up()` clear `cpu.bus.periph.int_mask` and `int_pending` (8061 registers), but **never clear `x65.irq.mask` or `x65.irq.pending`** (`Ext65::reset()` intentionally preserves them across warm resets).
  2. While unpowered, `Cpu::idle()` → `Periph::tick_unpowered()` still runs HSI generators and schedules, calling `set_hsi_pins_at()`. When `capture_8065 == true`, it pushes `(new, changed, at)` into `periph.hsi_capture_queue`. Because `Ext65::tick()` does not run while unpowered, `hsi_capture_queue` grows without bound for the entire key-off duration, and neither `Periph::reset()` nor `Ext65::reset()` clears it.
* **Impact:** On 8065 key-off/on cycles: (a) interrupt masks and pending IRQs survive full power loss; (b) long unpowered soaks with an active HSI generator leak memory without limit; (c) the very first instruction after power-up drains every unpowered-era edge into the freshly booted 8065 HSI FIFO and raises interrupts 16/18/19/20 with stale timestamps.

### 1.3 [High] 8065 HSO edges and wire-fault clocks are stamped pre-tick
* **Locations:** `emulator/src/bus65.rs:1158, 1170-1188, 1246`
* **Details:** In `Ext65::tick`, `self.fault_states = periph.states` and the entire `for c in counts_before + 1..=counts_after` CAM-matching loop (`hso_execute` stamping `let at = periph.states`) execute **before** `periph.tick_io(states)` advances `periph.states`.
* **Impact:** Unlike the 8061 path (`periph.rs:789`, which computes `self.states - self.prescale`), every 8065 HSO event and pin edge is stamped with the *start* of the instruction rather than the timer-match state. Multiple CAM matches during a multi-tick instruction or `tick_halted()` all receive the exact same stale timestamp, skewing pulse-width/SAW/injector measurements.

### 1.4 [Medium] 8065 interrupt entry leaks `ext_stack` into the ISR's first instruction
* **Locations:** `emulator/src/cpu65.rs:241, 560, 572`
* **Details:** `take65()` calls `push65(self.pc, false)`, which sets `self.r65.ext_stack |= sp >= 0x400`. `step_8065()` never clears `self.r65.ext_stack` after `take65()`.
* **Impact:** On the first instruction executed inside the ISR, `external_states(..., std::mem::take(&mut self.r65.ext_stack))` falsely charges extra external-stack states (+2 to +4 states) even if that instruction does not touch an external stack.

### 1.5 [Medium] 8061 interrupt vectoring skips watchdog expiry check
* **Location:** `emulator/src/cpu.rs:592-593`
* **Details:** Interrupt entry advances peripherals by 21 states (`self.bus.periph.tick(21)`) without checking `self.bus.periph.watchdog_expired`.
* **Impact:** A watchdog expiry occurring during interrupt entry is deferred until after the ISR's first instruction executes; if that instruction writes SFR `0x05`, or modifies control flow, the reset timing is wrong.

### 1.6 [High] Reusing a `Bus` from an 8065 ROM to an 8061 ROM permanently breaks 8061 HSI
* **Locations:** `emulator/src/bus.rs:161, 176-184`
* **Details:** `Bus::load_8065` sets `self.periph.capture_8065 = true`, but `Bus::load_rom` (8061 branch) clears `self.x65 = None` without setting `self.periph.capture_8065 = false`.
* **Impact:** Any 8061 ROM loaded onto a reused `Bus` routes all HSI transitions into the unused `hsi_capture_queue` instead of the 8061 HSI FIFO/interrupt controller.

### 1.7 [Medium] `Bus::write_rom_at` lacks bounds checking
* **Location:** `emulator/src/bus.rs:138-146`
* **Details:** `let range = at.addr as usize..at.addr as usize + bytes.len();` slices `self.mem[range]` directly with no check against `0x10000`. Any internal or library caller passing a slice crossing `0xFFFF` panics.

### 1.8 [Medium] HSI edges are delivered out of chronological order
* **Locations:** `emulator/src/periph.rs:646-677`
* **Details:** `run_hsi_generators()` iterates pins `0..8` in pin-index order (draining all edges of pin 0 up to `self.states` before checking pin 1), and runs *all* generator edges before *any* `run_hsi_schedule()` edges.
* **Impact:** When multiple HSI inputs transition within the same instruction or `tick_unpowered()` quantum, captures enter the HSI FIFO out of chronological order and record incorrect 8-bit `pins` snapshots.

### 1.9 [Low/Medium] Instruction edge-case inconsistencies (8061 vs 8065)
* **`DIV` remainder register wrap** (`cpu.rs:514` vs `cpu65.rs:482`): 8061 writes the remainder to `(b as u16).wrapping_add(size.bytes())` (spilling into external RAM `0x0100` when `b = 0xFF`/`0xFE`), whereas 8065 wraps inside `u8` (`b.wrapping_add(...)`).
* **`SKIP` under prefix** (`cpu.rs:424` vs `cpu65.rs:384`): 8061 sets `pc = ins.addr.wrapping_add(2)` (skipping 0 bytes after `FE 00`), while 8065 sets `pc = next.wrapping_add(1)`.
* **Unwrapped `addr + 2` in 8065 odd-SFR `rd_reg`/`wr_reg`** (`cpu65.rs:175-176, 187-189`): currently masked only because `rmap` returns odd `< 0x24`, but inconsistent with `wrapping_add(2)` in `rd65`/`wr65`.
* **8065 word writes to `0x18`/`0x1C`** (`bus65.rs:1508-1533`): `sfr65_write16` does not route high bytes `0x19` (LSO C) or `0x1D` (LSO D) through `sfr65_write8`/`write_lso`, falling through to raw `self.mem` writes.

---

## 2. Half-Integrated 8065 Support in Core Tooling (Silent Data Corruption)

### 2.1 [High] `disassemble` mixes bank-1/9 mnemonics with bank-8 hex bytes
* **Location:** `emulator/src/session/inspect.rs:390-405`
* **Details:** `cpu.decode_at(a as u16)` decodes in `cpu.fetch_bank()`, while the very next line formats the raw bytes using `cpu.bus.peek8((a + i) as u16)`, which always reads `bus.mem` (bank 8).
* **Impact:** Whenever an 8065 CPU is executing in bank 0, 1, or 9, `disassemble` emits mismatched hex bytes and mnemonics.

### 2.2 [High] HSO-based STO decoding is broken on 8065 (`hso_changes_of` unused)
* **Locations:** `emulator/src/runtime.rs:647`, `emulator/src/sto.rs:146-148, 167`
* **Details:** `sto::hso_changes_of` handles 8065 command encoding (`cmd & 0x1F` / `cmd & 0x20`), but `runtime::harvest` and `sto::pulses_from_hso` call `sto::hso_changes`, which hardcodes `CpuKind::I8061` (`cmd & 0x0F` / `cmd & 0x10`).
* **Impact:** Any 8065 strategy using an HSO pin for STO decodes wrong channel and level bits.

### 2.3 [High] `TableCursor` corrupts lookups on 8065 images
* **Locations:** `emulator/src/tables.rs:219-280, 321-334`
* **Details:**
  1. `enter_fn`, `record_table`, and `record_fn` read register operands and return addresses with 8061 `bus.peek8`/`bus.peek16`, ignoring `PSW.RB` register banking (`0x0100..0x03FF`) and external `Space::Stack`.
  2. `hits` and `fn_hits` are keyed only by `u16` address (`(u16, Hit)`), ignoring `bank: Option<u8>`. Tables or functions at the same offset in different banks collide and overwrite each other.
  3. `call_site()` decodes via `cpu.decode_at(at)` in the current `fetch_bank()` and only checks 2- and 3-byte call encodings, missing 4- and 5-byte `ROMBANK`-prefixed calls.

### 2.4 [High] `ReadWord`, `write_ram`, `diff`, and `rev_limit_rpm` bypass 8065 memory rules
* **`Command::ReadWord`** (`emulator/src/session/mod.rs:658`): calls 8061 `bus.peek16(addr)`, reading 8061 SFRs instead of 8065 SFRs/windows/zero regs.
* **`Machine::rev_limit_rpm`** (`emulator/ui/src/machine/mod.rs:617`): uses `cpu.bus.peek16(s.addr?)`, ignoring `s.bank`.
* **`Session::write_ram`** (`emulator/src/session/inspect.rs:26-34`): writes directly to `bus.mem[0x0010..rom_start]`, allowing callers on 8065 to corrupt SFR backing storage `0x0010..0x0023` and hardware zero registers `0x0100`/`0x0200`/`0x0300` while refusing writes to 8065 bank-1 RAM (`1:0xF000..0xF4FF`).
* **`Session::diff`** (`emulator/src/session/inspect.rs:171-189`): scans only 8061 `peek8(0..0x2000)` and `mem[0x2000..]`, completely missing 8065 SFRs, bank-1 RAM (`x65.bank1_ram`), and non-boot ROM banks (`0`, `1`, `9` — `poke_cal` on bank 1/9 reports `rom_bytes_differ: 0`).

### 2.5 [Medium] `Program::build` overflows across bank boundaries at `0xFFFF`
* **Locations:** `emulator/src/program.rs:195, 646-662`
* **Details:** `Loc` packs `(bank << 16) | addr`, yet fall-through (`at + ins.len as Loc`), `Skip` (`at + 2`), and `CallSite::return_to()` (`site + len + args`) add in `u32` without masking to 16 bits, bleeding from `bank:0xFFFF` into `(bank + 1):0x0000`.

### 2.6 [Medium] Fragile single-bank 8065 classification
* **Location:** `emulator/src/image.rs:216-226`
* **Details:** `is_single_bank_8065` scans *raw unaligned bytes* over `0x2000..0x2400` for `m[a] == 0xA1 && matches!(m[a + 3], 0x10 | 0x20)` without decoding instructions. Any operand, constant, or data byte matching that 4-byte pattern misclassifies the processor architecture. Similarly, `has_vid` (`image.rs:206-209`) requires uppercase `.HEX` in `0xFF06..0xFF30` to distinguish banks 0 and 9 automatically.

---

## 3. Engine, Vehicle & Thermodynamic Modelling Errors

### 3.1 [High] Engine physics clock drifts behind CPU time and drops large time jumps
* **Locations:** `emulator/src/engine.rs:2485-2489, 3718`
* **Details:** `EngineSim::update` runs `self.step(cpu, now)` when `now >= self.next_step`, integrates a fixed `dt = STEP_STATES as f64 / sps`, and sets `self.next_step = now + STEP_STATES`.
* **Impact:** Because instruction boundaries overshoot `next_step` by ~5–30 states on every 1 ms step, the physics clock drifts ~0.2–0.5% behind CPU time (multiple seconds over long runs). Any larger gap (e.g., unpowered time) is silently collapsed into one 1 ms step, and `Crank::begin` (`ignition.rs:285-295`) can emit past-dated PIP edges or jump crank angle discontinuously when `at <= now`.

### 3.2 [High] Manual vehicle physics: missing static brake, inverted engine braking, permanently slipping clutch
* **Locations:** `emulator/src/engine.rs:3201, 3211-3222` (contrast with automatic at `3146-3148, 3179`)
* **Details:**
  1. When `v <= 0.05` (`!moving`), `resist` zeroes both rolling resistance **and `ctl.brake`**. Holding 100% brake while stopped on a manual car does not hold the vehicle and induces 1 kHz brake chattering around `0.05 m/s`.
  2. Engine braking (`t_clutch < 0`) computes `t_clutch * ratio * eff / wheel_radius` (multiplying by `driveline_efficiency` instead of dividing as the automatic path correctly does).
  3. The manual clutch is a hardcoded viscous damper `(30.0 * (w_e - w_wheel_e)).clamp(-600.0 * clutch, 600.0 * clutch)` that never locks (permanently slipping ~95 RPM at 300 N·m, dissipating ~3 kW) and caps torque at 600 N·m regardless of vehicle definition.

### 3.3 [High] Negative cylinder airflow on deep overrun / boosted backpressure; division by zero in `restriction_incompressible`
* **Locations:** `emulator/src/induction.rs:73-85`
* **Details:**
  1. `cylinder_flow` computes `ve = ve0 * (rc - (p_em / p_im).max(0.2).powf(1.0 / GAMMA)) / (rc - 1.0)` with no non-negative clamp. Under high exhaust backpressure and deep manifold vacuum (`p_im` near `P_FLOOR = 5 kPa`), `(p_em / p_im)^(1/1.4) > rc`, producing negative `ve` and negative `cyl_air_kgh`, which propagates into `fuel_air`, `lambda`, manifold sweep rate, and `coolant_heat_w`.
  2. `restriction_incompressible` computes `(pu / (c * t_us)).sqrt()` with no guard against `c == 0.0` (`Inf`/`NaN`).

### 3.4 [Medium] TFI drops multiple SPOUT edges per step; cylinder/port indexing bugs
* **Locations:** `emulator/src/ignition.rs:84-86, 367-377`, `emulator/src/engine.rs:2606, 2645`
* **Details:**
  1. `TfiModel::measure` checks `spout.sets != self.seen_sets` and reads only `spout.last_set` (`HsoPinRecord`) instead of walking `HsoEdgeRing`; multiple SPOUT pulses inside one step are silently collapsed into the last one.
  2. `EngineGeometry::bank(cyl)` (`ignition.rs:84-86`) and `engine.rs:2606, 2645` subtract `1` from `cyl: u8` without checking `cyl > 0` (debug panic / release wrap on `0`).
  3. `apply_ignition` indexes `self.ports.get(s.cyl as usize - 1)`, assuming port index `k` is cylinder `k + 1`. On bank-fired engines without `injector_cylinders` (`ports.len() == 2`), cylinders 3..N silently evaluate `(air, vapour) = (0.0, 0.0)` for audio and afterfire.

### 3.5 [Medium] Uncommitted WIP `TorqueMap` corrupts low-load overrun afterfire physics
* **Locations:** `emulator/src/cycle.rs:642-652`, `emulator/src/engine.rs:2619-2621`
* **Details:** In the working-tree diff, `TorqueMap::slice` replaces low-load `xb` (burned fraction at EVO) and `egt` (blowdown exhaust temperature) with higher-load column `j + 1` whenever `best_at(&tpg, j) < 0.85 * wide_open`, and sweeps are computed solely at `lambda = 1.0`. Overrun/decel afterfire therefore uses fabricated high-load stoichiometric values rather than the actual light-load/rich-or-lean cycle state.

### 3.6 [Low/Medium] Thermal `warmup_rate` mismatch and `NaN` thermostat trap
* **Locations:** `emulator/src/engine.rs:2943, 3234-3272`
* **Details:** `warmup_rate` scales `ect_c` and `intake_c` soak (up to 1000×), while `act_c` (`dt / tau`) and `ego_hot_s` (`dt`) still run at 1× real time. If `thermostat_open_c == thermostat_full_c`, `(ect - open) / (full - open)` yields `NaN`, `.clamp(0.0, 1.0)` preserves `NaN`, and `ect_c` permanently becomes `NaN`.

---

## 4. Performance & Real-Time Audio Bottlenecks

### 4.1 [Critical] 1 kHz heap-allocating ROM table scan in `phase.rs`
* **Locations:** `emulator/src/phase.rs:647-684, 943-956, 1066-1071`
* **Details:** Every `PhaseTracker::STRIDE` (5,000 states = 1 ms), `Sampler::sample` runs `phase::read`.
  1. `p.gate(cpu)` allocates a `Vec<(OpenLoopReason, bool)>` on every millisecond.
  2. Whenever the ECU is running and not in closed loop (cold start, warm-up, WOT, decel), `after_start()` calls `after_start_end(cpu)` **before** checking `has_after_start_test()`.
  3. `after_start_end()` allocates two `Vec`s (`t.read(&cpu.bus)` and `f.read(&cpu.bus)`) and iterates `(lo..=hi)` (up to 65,536 steps on a 16-bit function) calling `FuncDef::eval` **1,000 times per emulated second** on static ROM bytes—often discarding the result immediately when `holds("after_start")` is false.
* **Fix:** Check `has_after_start_test()` / `holds("after_start")` first, cache `after_start_end` per ROM (invalidate only on `PokeCal`), and avoid allocating `Vec` inside the hot `Sampler` path.

### 4.2 [High] Unconditional 8 MiB per-instruction execution counter in `Session`
* **Locations:** `emulator/src/session/mod.rs:407-412, 1066`
* **Details:** Every 8065 load allocates `self.executed = vec![0u64; 0x10_0000]` (8 MiB), and `Session`'s `StepHook::exec` performs a random write into it on **every executed instruction**—even in `eec-ui` where coverage is never queried—thrashing L1/L2 CPU caches. It is also never cleared on `reset()` or `restore()`.

### 4.3 [High] Real-time audio thread blocks on `Mutex`, allocates, and caches voices by wrong key
* **Locations:** `emulator/ui/src/sound_out.rs:47, 114-146`
* **Details:**
  1. The `cpal` real-time callback locks the same `Mutex<Feed>` that `EngineSound::feed()` holds while building `Voice::for_engine` and ingesting firings, risking priority inversion and audio buffer underruns.
  2. `self.scratch.resize(frames, [0.0; 2])` allocates on the audio thread when buffer sizes grow.
  3. Voice invalidation checks only `*b != e.cfg.geometry.bank_of` (`sound_out.rs:124`). Switching between two V8s (e.g., 302 ↔ 4.6) or two V6s (Cologne ↔ Duratec ↔ BOB) shares the same `bank_of` and silently reuses the wrong engine's `Voice`.

### 4.4 [Medium] Additional per-step allocations, unbounded buffers, and load stalls
* **`Gearbox::select`** (`emulator/src/gearbox.rs:288-290`): clones `self.solenoids` (`Vec<bool>`) on every 1 ms step just to satisfy the borrow checker.
* **`StoTrack::edges`** (`emulator/src/runtime.rs:647, 658`): plain `Vec<PortChange>` with **no cap** (unlike `OutputHistory`), growing without bound on long runs.
* **`Periph::run_hsi_generators`** (`emulator/src/periph.rs:672`): `while self.states >= self.hsi_square_next[i]` iterates edge-by-edge during `idle()`, executing millions of iterations synchronously on long unpowered soaks with active waves.
* **`Passthrough::from_standard_air`** (`emulator/src/induction.rs:277`): runs up to `16 × 6 × 2,000 = 192,000` 2×2 Jacobian solves synchronously when constructing an engine with `VeReference::StandardAir`.

---

## 5. Architecture & `AGENTS.md` Rule Violations

### 5.1 [High] Strategy-specific API names, constants, and repo paths in production code
Directly violates `AGENTS.md` Non-Negotiable Architecture Rules #1, #2, #3, #4:
* **Public JSON field named `"a9l_features"`** (`emulator/src/session/mod.rs:1164`): `Command::Info` exposes a strategy-specific field name in the production protocol.
* **A9L-tuned global knock constant** (`emulator/src/cycle.rs:33-48`): `Model::default()` bakes in a `knock_tau` tuned specifically *"that leaves 2° between stock A9L WOT spark and borderline on ON 87"* (computed via a 17-iteration `tau += 0.05` loop to preserve prototype IEEE-754 rounding) and applies it to every engine.
* **Hardcoded repository ledger path in production defaults** (`emulator/src/library.rs:26`, `emulator/bench/src/main.rs:85`, `emulator/src/bin/eec-run.rs:214`): `pub const REPO_LEDGERS: &str = "research/09-calibrations"` is baked into default library resolution for `eec-bench` and `eec-run`.
* **19-byte hardcoded opcode pattern matching** (`emulator/src/tables.rs:103-118`): `find_hooks` matches exact literal machine-code byte sequences for 1-D/2-D lookups and silently returns `None` if two copies exist in different banks.

### 5.2 [High] Bounded I/O bypasses & silent directory failures
Violates `AGENTS.md` Engineering Standards ("Bounded I/O and parsing"):
* **`DefSet::load_dir`** (`emulator/src/defs.rs:3366-3377`): uses unbounded `std::fs::read_to_string(&p)` (bypassing `bounded.rs`), and `let Ok(rd) = std::fs::read_dir(root.join(dir)) else { continue }` silently returns `Ok(DefSet { docs: [] })` when a root or subdirectory is missing or unreadable.
* **`Session::write_ledger`** (`emulator/src/session/mod.rs:514`): reads the ROM file with unbounded `std::fs::read(&rom)` instead of `bounded::read_file`.

### 5.3 [Medium] State leaked when switching away from `Plant::Engine`
* **Locations:** `emulator/src/session/mod.rs:1634-1646`, `emulator/src/runtime.rs:64-78`
* **Details:** Switching from `Plant::Engine` to `None`/`Bench` never zeroes 8065 hardware `captures` frequencies (`oss`, `tss`, `vss_cap`), and `Plant::owned_ports()` omits `[plant.inputs] switches` ports (`Brake`/`Ac`), leaving stale capture clocks and input port bits active.

### 5.4 [Medium] Typed-error standard & monolith bloat
* **157 `Result<_, String>` signatures** remain in production code across `emulator/src`, `emulator/bench/src`, and `emulator/ui/src`, contradicting the typed domain error contract in `AGENTS.md`.
* **God-file monoliths:** `ledger.rs` (8,464 LOC), `engine.rs` (4,660 LOC), `defs.rs` (3,732 LOC), and `routine.rs` (2,832 LOC) combine parsing, schemas, domain logic, validation, and tests into four files totaling ~19.7k LOC.

---

## 6. Parser, CLI, Robustness & Workspace Hygiene Issues

### 6.1 [High] Reachable panics from CLI & public APIs
* **`eec-run` CLI arg parser** (`emulator/src/bin/eec-run.rs:84-135`): indexes `args[i + 1]` with no length check and calls `.expect(...)`; passing a trailing flag (`--steps`, `--seconds`, `--hsi`, `--sto-bit`, `--ledgers`, `--prerun`, `--short-bank`, `--bank-map`) panics.
* **`dcl::pid_values`** (`emulator/src/dcl/task.rs:610-614`): public function computes `id as usize % rows.len()`, panicking with division by zero when `rows` is empty.

### 6.2 [Medium] Custom TOML parser defects (`emulator/src/toml.rs`)
* **Silent `i64 -> f64` overflow coercion** (`toml.rs:312-317`): integers outside `i64` range silently fall through to `f64::from_str`, rounding and changing type to `Value::Float` instead of erroring.
* **Lax number validation** (`toml.rs:299-317`): strips `_` globally before validation (accepting `1__2`, `_1`, `1_`), accepts leading zeros (`01`) and trailing dots (`1.`), and checks `0x`/`0o`/`0b` case-sensitively (`0X10` bypasses the base-prefix check).
* **Multiline arrays inside single-line inline tables** (`toml.rs:354`): `inline_table()` delegates values to `value()` → `array()` (`skip_ws_nl()`), allowing newlines inside `{ ... }` despite enforcing single-line inline tables elsewhere.
* **`O(K²)` table insertion/lookup** (`toml.rs:101-107`): `Table::get` and `Table::get_mut` linearly scan `Vec<Entry>` on every key lookup and duplicate-key check.

### 6.3 [Low/Medium] Test & repository hygiene
* **Silent corpus test skips** (`emulator/tests/common/mod.rs:34-36`): hundreds of integration tests return early if `research/09-calibrations` is absent, producing false-green `cargo test` runs in clean checkouts without the private/copyrighted corpus.
* **Stale docs & workspace artifacts:**
  * `emulator/ui/src/main.rs:5` still claims `eec-ui` auto-loads A9L from the research corpus when invoked with no ROM argument (no longer true in `EecApp::new`).
  * `emulator/target` is 20 GB; `.claude/worktrees/agent-a01de6f624df219be` is a 1.2 GB stale worktree duplicating repository files; 12 files are uncommitted in the working tree.

---

## Recommended Remediation Order

1. **8065 correctness & power-cycle safety (P0):**
   * Clear `x65.irq` and `periph.hsi_capture_queue` on power-down/power-up; drop unpowered HSI pushes into `hsi_capture_queue`.
   * Reset `periph.capture_8065 = false` in `Bus::load_rom` (8061 path); add bounds check to `Bus::write_rom_at`.
   * Wire 8065 SFR `0x1B` to `CAM_SLOTS - cam.used()`; advance `periph.states` / compute exact timer-match timestamps in `Ext65::tick`; clear `r65.ext_stack` after `take65()`.
   * Fix 8065 tooling: call `sto::hso_changes_of(cpu.kind(), ...)`, fix `disassemble` byte fetches for `fetch_bank()`, fix `TableCursor` register-bank/bank-keying/ROMBANK `call_site`, and update `ReadWord`, `write_ram`, `diff`, `rev_limit_rpm`, and `Program::build` for 16-bit banked addresses.
2. **Hot-path performance & real-time audio (P1):**
   * Cache `PhaseProfile::after_start_end` per ROM/edit, check `has_after_start_test()` before scanning, and eliminate per-1 ms `Vec` allocations in `phase::read` and `Gearbox::select`.
   * Make `Session::executed` opt-in (or clear on reset/restore) so `eec-ui` and normal runs do not thrash 8 MiB of cache per instruction.
   * Decouple `EngineSound` with a pre-allocated ring/channel (no `Mutex` or `resize` on the `cpal` thread) and key voices by engine identity instead of `bank_of`.
   * Cap `StoTrack::edges` and make `run_hsi_generators` / `run_hsi_schedule` chronologically ordered and O(1) across long `idle()` spans.
3. **Plant physics accuracy (P1):**
   * Anchor `EngineSim::next_step` on a fixed grid (no overshoot drift) and handle multi-step gaps cleanly.
   * Fix manual car static brake/rolling resistance, engine-braking efficiency direction, and sticky/locking clutch coupling.
   * Clamp `cylinder_flow` VE ≥ 0, guard `restriction_incompressible` against `c <= 0`, switch `TfiModel::measure` to `HsoEdgeRing`, guard `cyl == 0`, and fix low-load `TorqueMap` `xb`/`egt` handling.
4. **Architecture, parser & CLI hardening (P2):**
   * Remove `"a9l_features"`, A9L-tuned `knock_tau`, and hardcoded `REPO_LEDGERS` production defaults; clear 8065 captures and switch ports on `set_plant`.
   * Enforce `bounded.rs` in `DefSet::load_dir` and `Session::write_ledger`, and fail explicitly on missing definition directories.
   * Fix `toml.rs` integer overflow coercion and number/inline-table validation; fix `eec-run` CLI bounds checks and `dcl::pid_values` empty-slice panic; begin splitting `ledger.rs`, `engine.rs`, and `defs.rs`.
