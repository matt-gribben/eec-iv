# Adversarial Implementation Audit — EEC Simulator / Bench / UI Workspace

**Scope:** `emulator/` workspace (~69.2k LOC across `eec-emu`, `eec-bench`, and `eec-ui`)  
**Methodology:** Direct source-code audit assuming malice, shortcuts, and incompetence; cross-checked against `AGENTS.md` architecture/research/simulation rules and prior audit claims in `docs/code-quality-findings.md`.

---

## Executive Summary

Beneath strong low-level 8061 emulation and thorough regression testing for known corpus ROMs, the workspace suffers from:
1. **Silent 8065/EEC-V correctness bugs** across the static identity walker, HSO/STO decoding, CAM SFRs, table/function discovery, disassembly, diffing, and bus reload transitions.
2. **Panics, DoS vectors, and safety holes** in the hand-rolled TOML parser, CLI argument parsers, table interpolation, and untrusted agent-facing paths.
3. **Direct violations of `AGENTS.md`**—most notably hard ledger-gating of general simulator features, remaining A9L/Mustang hardcodes in production binaries/routines, and runtime `.expect("8065")` checks instead of type-safe architecture separation. (PATS bypass is explicitly allowed, though dynamically patching ROM/RAM on every load instead of mapping PATS out into a saved ROM introduces fragile `lift_patches` bookkeeping and leaks via `Command::Read`.)
4. **Severe hot-loop performance bottlenecks**—per-instruction `HashMap` SipHash updates, per-instruction atomic `Arc::clone` and double linear scans, per-32-state 30-slot linear scans + `Vec` heap allocations on 8065, and 6+ heap allocations per millisecond in the engine physics loop.

---

## 1. Critical Correctness Bugs (Silent Wrong Behaviour)

### 1.1 `identity65.rs`: 8065 call-argument sandbox never enables memory expansion
* **Locations:** `emulator/src/identity65.rs:135, 155–175`, `emulator/src/bus65.rs:1066`
* **Bug:** `Walker::new` constructs `template = Cpu::new(bus.clone())`, which calls `reset_8065()` and sets `Ext65::expand = false`. `Walker::sandbox` sets `x.fetch_bank = bank` and `cpu.r65.mb = bank` without ever setting `x.expand = true`.
* **Impact:** Because `Ext65::bank_for` returns bank `8` whenever `!self.expand`, every sandbox execution for a callee in bank `0`, `1`, or `9` fetches instructions from **bank 8** instead of `bank`, and the return check `cpu.fetch_bank() == bank` never triggers unless bank-8 garbage enables expansion and switches to `bank`. Every non-boot-bank callee burns 20,000 instructions and degrades to `CallEnd::Unknown`.
* **Related bugs in `identity65.rs`:**
  * `identity65.rs:222, 234`: `walk(..., trial = true)` inserts into `self.pushed` and `self.args` before knowing whether the trial candidate is accepted, allowing rejected garbage candidates to permanently pollute both sets.
  * `identity65.rs:231`: `Kind::Skip` sets `after = a.wrapping_add(2)`, ignoring `ins.len` (wrong when prefixed with `rombank`, where `ins.len == 3`).
  * `identity65.rs:286–292`: every accepted pushed candidate is walked twice (once with `trial = true`, discarding `new`, then again with `trial = false`).

### 1.2 8065 HSO STO decoding is completely broken (`hso_changes_of` is dead code)
* **Locations:** `emulator/src/sto.rs:135, 140, 163–167`, `emulator/src/runtime.rs:554`, `emulator/src/harness.rs:344`
* **Bug:** `sto::hso_changes_of` was implemented to decode 8065 HSO commands (`cmd & 0x1F` / `cmd & 0x20`) vs 8061 (`cmd & 0x0F` / `cmd & 0x10`), but nothing in production calls it with `CpuKind::I8065`. Both `sto::pulses_from_hso` and `runtime::harvest` call `sto::hso_changes` (hardcoded `CpuKind::I8061`).
* **Impact:** Any 8065 strategy using an HSO pin for STO decodes the wrong channel/level bits and silently fails STO decoding.

### 1.3 Loading an 8061 ROM after an 8065 ROM on the same `Bus` breaks HSI permanently
* **Locations:** `emulator/src/bus.rs:154, 170`, `emulator/src/periph.rs:429, 584, 774`
* **Bug:** `Bus::load_8065` sets `self.periph.capture_8065 = true`, but `Bus::load_rom` (8061 path) sets `self.x65 = None` without clearing `self.periph.capture_8065 = false`.
* **Impact:** Every HSI edge on the newly loaded 8061 ROM is pushed into `hsi_capture_queue` instead of the 8061 FIFO/IRQ controller, breaking PIP/STI/HSI captures and leaking memory indefinitely.
* **Related unpowered-time bug on 8065:** `Cpu::idle` → `Periph::tick_unpowered` still fires active HSI generators/schedules and pushes into `hsi_capture_queue` while `Ext65::tick` is not running, and neither `Periph::reset` nor `Ext65::reset` clears `hsi_capture_queue`. At key-on, stale unpowered edges immediately flood the booted 8065's HSI FIFO and trigger interrupts.

### 1.4 8065 SFR, CAM, and CPU semantics bugs
* **Hardcoded SFR `0x1B` (`emulator/src/bus65.rs:1166, 1196`):** `sfr65_peek8(0x1B)` hardcodes `0x1E` ("all 30 slots free") with a stale comment *"the 8065 CAM is V2e"*, ignoring `Cam65::used()` in `periph65.rs:208`. Writes to `0x1B` bit 7 (CAM slot reservation) are silently ignored.
* **Word writes to SFR `0x18`/`0x1C` (`emulator/src/bus65.rs:1221–1244`):** `sfr65_write16` falls through `_ => self.mem[a] = ...` for `0x18` and `0x1C`, bypassing `lso_exp[2]` (`0x19`) and `lso_exp[3]` (`0x1D`), while `sfr65_read16(0x18)` reads `hso_pins | (lsi_in[2] << 8)` (not `mem`) and skips incrementing `stats.lsi_reads`.
* **Side-effect bypass (`emulator/src/bus65.rs:1182`):** `sfr65_read16(0x02)` uses `sfr65_peek8` instead of `sfr65_read8`.
* **Broken signed division overflow on 8065 (`emulator/src/cpu65.rs:289`):** `div65` computes `V = hi >= d.abs() / 2`. For `divisor = 1` or `-1`, `d.abs() / 2 == 0`, so **every signed divide by `1` or `-1` (including `0 / 1` and `1 / 1`) sets `V = 1` and latches `VT = 1`**.
* **Leaked `ext_stack` cycle-cost flag (`emulator/src/cpu65.rs:619–635`):** `take65` calls `push65`, setting `self.r65.ext_stack |= sp >= 0x400` *after* `ext_stack` was taken for the previous instruction. The flag leaks into the ISR's first instruction.
* **Un-cleared sticky flag (`emulator/src/cpu.rs:346–352`):** `SHR`/`ASR` with `count == 0` fails to clear `self.f.st`.
* **Missing watchdog check after 8061 IRQ entry (`emulator/src/cpu.rs:696`):** `self.bus.periph.tick(21)` after interrupt vectoring never checks `watchdog_expired`, allowing the first ISR instruction to run past watchdog timeout.
* **DUCE HLOS unlock leak on reads (`emulator/src/companion.rs:36`):** Documentation states any other access in `0x0F40..=0x0F7F` re-locks HLOS writes, but `bus65.rs` only notifies `Hlos` on writes, never on reads.

### 1.5 Multi-bank 8065 inspection, disassembly, diff, and table tracking bugs
* **Mismatched disassembly bytes (`emulator/src/session/inspect.rs:372–374`, `emulator/src/details.rs:434`):** Both decode instructions from `cpu.fetch_bank()` via `cpu.decode_at` while printing raw hex bytes from `cpu.bus.peek8` (always bank 8), producing bogus hex next to valid mnemonics whenever executing in bank 0, 1, or 9.
* **`TableCursor` 8065 register/bank bugs (`emulator/src/tables.rs:248–315, 367`):**
  * Reads table/function operand registers from RAM bank 0 (`peek16(reg as u16)`) ignoring `PSW.RB` and 8065 odd word-direct rules.
  * Reads caller return address via `peek16(cpu.sp())` ignoring `Space::Stack`.
  * Keys `hits`, `fn_hits`, and `callers` by `u16` only—not `(Option<u8>, u16)`—causing tables/functions at identical addresses in different banks to overwrite each other.
  * `call_site` decodes in the current `cpu.fetch_bank()` rather than the caller's bank.
* **`diff` ignores 8065 banks and SFRs (`emulator/src/session/inspect.rs:172–179`):** Uses 8061 `peek8`, skips `bank1_ram`, and computes `rom_bytes_differ` only over `mem[0x2000..=0xFFFF]` (missing all edits in banks 0, 1, and 9).
* **`write_ram` clobbers 8065 SFRs and MMIO (`emulator/src/session/inspect.rs:26–34`):** Only guards `< 0x0010`, permitting raw writes into `0x0010..=0x0023` (8065 SFRs), `0x100/0x200/0x300` (zero regs), and MMIO windows.
* **`ReadWord` uses 8061 `peek16` (`emulator/src/session/mod.rs:593`):** Returns wrong bytes for 8065 SFRs, zero regs, captures, and non-boot banks.
* **`Command::Read` leaks secret PATS ROM patches (`emulator/src/session/inspect.rs:22`):** Reads `bus.peek_at` directly without lifting `host_patches`, unlike `current_image()`.

### 1.6 Engine physics and runtime harvest bugs
* **Manual transmission ignores `hold_speed` (`emulator/src/engine.rs:2566–2605`):** Chassis roller mode (`hold_speed`) is implemented only in the automatic gearbox branch (line 2536) and silently ignored for manuals.
* **Heat input during fuel cut (`emulator/src/engine.rs:2610`):** `heat_in = 244.0 * s.cyl_air_kgh` whenever `rpm > 0`, heating the coolant even at zero combustion (fuel cut / motored decel).
* **Fixed `dt` drift & jump skew (`emulator/src/engine.rs:1953, 2892`):** `step()` always uses fixed `dt = STEP_STATES / sps` and schedules `next_step = now + STEP_STATES`. Instruction overshoot drifts physics time behind machine time on every step, and large `idle()` jumps apply only a single 1 ms step while dumping the entire elapsed span into `lso_high`.
* **Silent HSO log overflow between harvests (`emulator/src/runtime.rs:27` vs `periph.rs:413`):** `HARVEST_EVERY = 1_000_000` instructions (~2 s of ECU time) while `hso_log_limit = 10_000`. Above ~5,000 HSO commands/s (high RPM), `hso_log` overflows before harvesting, permanently setting `st.sto.gap` and aborting STO decoding.

### 1.7 ROM classification, CLI, and framing bugs
* **`is_single_bank_8065` scans the vector table as code (`emulator/src/image.rs:254`):** Scans raw bytes across `0x2000..0x2400`—including `0x2010..0x205F` (the 40 interrupt vectors)—for `A1 xx xx 10|20`.
* **`match_loop` omits register check (`emulator/src/image.rs:490`):** Checks `m[j] == 0x89` without verifying `m[j + 3] == rx`.
* **`eec-run --lsi` silently clobbered (`emulator/src/bin/eec-run.rs:214, 273–279`):** `l.machine.apply(&mut cpu)` runs after `--lsi` and overwrites it with the ledger's `lsi_model`.
* **`eec-run` discards 8065 profiles and prints 8061 stats (`emulator/src/bin/eec-run.rs:281, 413`):** Sets `profile = None` on 8065 and reports zeroed 8061 HSO/HSI/bus counters.
* **`bounded::read_line` `\r\n` off-by-one (`emulator/src/bounded.rs:94`):** A line of exact length `limit` terminated by `\r\n` has 2 ending bytes (`limit + 2 > limit + 1`) and is falsely rejected as `TooLong`.

---

## 2. Panics, DoS & Safety Bugs

* **TOML parser DoS & spec bugs (`emulator/src/toml.rs`):**
  * `toml.rs:408–428`: `MAX_DEPTH = 32` is never enforced on dotted `[a.b.c...]` table headers—a file with thousands of segments builds a deeply nested `Value::Table` tree that overflows the stack on recursive `Drop`.
  * `toml.rs:108`: `Table::get` is O(N) linear scan, making large tables O(N²) to parse.
  * `toml.rs:321`: overflowing `i64` integers silently fall through to `f64` instead of failing.
  * `toml.rs:365`: arrays inside `{ ... }` inline tables call `skip_ws_nl()`, allowing multi-line inline tables despite the single-line rule.
* **Path traversal in `eec-bench` (`emulator/bench/src/lib.rs:684`):** `base.join(&path)` has no root confinement; untrusted scripts/agents can read arbitrary files (up to 16 MiB) via `load` or `ledgers`.
* **Production panics / underflows / NaN:**
  * `emulator/src/tables.rs:487` (`interpolate`): `nr - 1` underflow panic when `cells.len() < ncols`.
  * `emulator/src/tables.rs:422` (`Axis::position`): division by zero → `NaN` when adjacent breakpoints are equal.
  * `emulator/src/engine.rs:2747`: `(c.tp_wot - c.tp_closed)` underflow panic if `tp_wot < tp_closed`.
  * `emulator/src/engine.rs:2089`: `s.cyl as usize - 1` underflow panic if `s.cyl == 0`.
  * `emulator/src/image.rs:446`: `code_checksum` panics on `banks[0]` if `banks` is empty.
  * `emulator/src/companion.rs:149`: `u8 >> n` shift-overflow panic if `n >= 8`.
  * `emulator/src/bus.rs:136`: `write_rom_at` slices `at.addr..at.addr + bytes.len()` without bounds checking.
  * `emulator/src/periph.rs:619`: `self.states + half_period_states` overflows `u64` on huge periods (wrapping in release into a runaway loop).
  * `emulator/src/bin/eec-run.rs:85–129` & `emulator/src/bin/eec-dis.rs:29–34`: unchecked `args[i + 1]` and `.expect(...)` panic on bad CLI args.
* **Unbounded state & stale caching:**
  * `emulator/src/runtime.rs:254`: `StoTrack.edges` grows without bound and is cloned into every snapshot.
  * `emulator/src/dcl.rs:711`: `rec.frames` inside `Receiver::Block` grows without bound if frame 0 stops arriving.
  * `emulator/src/library.rs:979–1042`: global `MergeCache` retains strong `Arc<StrategyLedger>` references across library reloads (up to 256 entries), and `ParseCache`'s `Stamp` ignores `code.sig` changes.

---

## 3. Architecture & `AGENTS.md` Violations

1. **Dynamic PATS ROM/RAM patching on every load (`emulator/src/session/mod.rs:990–1030`, `emulator/src/runtime.rs:297, 422`):** While bypassing PATS is explicitly permitted, doing it dynamically on every load—patching ROM bytes + recalculating the checksum balance (`PatsRoute::Switch`) or rewriting ECU RAM after every single instruction (`PatsRoute::State`)—creates unnecessary runtime overhead and fragile `lift_patches` / `patches_lifted` bookkeeping (which `Command::Read` already misses). Ideally PATS should be mapped out once and saved as a new ROM image rather than re-applied at runtime on every load.
2. **Hard ledger-gating remains everywhere (`emulator/src/session/mod.rs:1420–1660`):** Violates Architecture Rule #5 (*"Ledgers are optional overlays, not hard gates"*). `plant bench`, `plant engine`, `codes`, `key_cycle`, `key off/acc`, `dcl_attach`, and `stop_hlos_writes` all refuse to operate without a verified strategy ledger.
3. **Production A9L / Mustang / strategy hardcodes:**
   * `emulator/src/session/mod.rs:965`: `"a9l_features"` key in production `info` output (Rule #4).
   * `emulator/src/session/mod.rs:1328`: PIP hardcoded to `HSI0` in `set_pip_rpm` (Rule #2).
   * `emulator/routines/*.routine` (embedded via `include_str!`): hardcoded Mustang 5-speed gears `1..5`, `airflow > 400` (fixed 2026-11-28: `ve > 0.4`, per swept volume), `rpm 600..950`, `rpm 6000`, `wait 57` KOEO, `rpm >= 1350` KOER (Rules #2 & #6).
   * `emulator/src/tables.rs:101–128`: hardcoded 1-D opcode/offset sequences (`[0xDB, 0x0A, 0x20, 0x02, 0xD6, 0x06]`, `[0x27, 0xED]`), returning `None` if a multi-bank ROM holds two copies of the lookup routine (Rule #3).
   * `emulator/src/cycle.rs:47–55`: `for _ in 0..17 { tau += 0.05; }` reproducing a float-rounding artifact fitted to stock A9L WOT spark.
4. **Runtime `.expect("8065")` architecture checks:** `cpu65.rs` (10 sites) and `bus65.rs` (12 sites) still enforce 8061/8065 invariants via runtime panics instead of a tagged CPU core.

---

## 4. Performance Bottlenecks

| # | Location | Frequency | Bottleneck |
| :--- | :--- | :--- | :--- |
| **1** | `emulator/src/harness.rs:146–167`, `emulator/src/bus.rs:248–260` | **Every instruction** (~500k–1M/s) | `BenchPlant::update` runs on every instruction (for both bench and engine plants): atomic `Arc::clone` + drop (`self.profile.clone()`), 8-iteration DCO scan even when `occ_dco == 0`, and double linear scan of `input_ports` in `set_input_bit` → `set_input_port`. |
| **2** | `emulator/src/periph65.rs:208, 230`, `emulator/src/bus65.rs:300, 975, 1255, 1349, 1443` | **Every 32 states** (~150k/s) & every MMIO | `Cam65::matches` scans all 30 slots every 32 states (even when empty) and allocates a `Vec<HsoFire>` on every match; `hsi_drain` uses `mem::take` (free + realloc); `Capture::edges_at` clones a `Vec<f64>` on every read and 3×/ms on `set_capture_freq`; `write65` looks up `windows.at(addr)` three times; `peek65` calls `cart.peek` twice. |
| **3** | `emulator/src/engine.rs:2131, 2171, 2448, 2740`, `emulator/src/periph.rs:254`, `emulator/src/gearbox.rs:73` | **1,000× / emulated sec** | Every 1 ms engine step heap-allocates `rings: Vec`, `events: Vec`, `recent: Vec` (≤4 items), `put: Vec`, `HsoEdgeRing::rate`'s `Vec<u64>`, `gearbox::range`'s `Vec<bool>`, and 3× `Capture::edges_at` `Vec<f64>` clones. |
| **4** | `emulator/src/bin/eec-run.rs:345, 369` | **Every instruction** | Updates a `HashMap<u32, u64>` (SipHash) on every single executed instruction for `pc_hist` instead of indexing a flat table. |
| 5 | `emulator/src/sto.rs:165` | Per HSO STO decode | Clones up to 1,000,000 `HsoEvent`s (~16 MB) into a temporary `Vec` just to filter by `[from, to]`. |
| 6 | `emulator/src/details.rs:751` | Per `lookup_details` | Decodes every instruction in the entire ROM from scratch for every store after every call site. |
| 7 | `emulator/src/session/mod.rs:1430` | Per `plant engine` | Parses engine and vehicle TOML files from disk twice. |
| 8 | `emulator/ui/src/app/run_loop.rs`, `listing.rs`, `debugger.rs` | UI main thread | Emulation, ~200 ms+ ROM identity walks, and full 20k-row `Listing::ensure` rebuilds run synchronously on the main UI thread; `trace_on` decodes every instruction twice. |

---

## 5. Artificial Limitations

* **`emulator/bench/src/lib.rs:212, 759`:** `engine.gear` hardcoded to `0..=5`, blocking 6+ speed manuals even though `VehicleDef::gears` is data-driven.
* **`emulator/bench/src/lib.rs:254–269`:** `read_word`, `lookup_details`, `table_cells`, `function_points`, and `disassemble` only accept plain `u16` addresses (no `bank:addr` syntax for 8065). `coil_open` is documented as `0-15` (line 222) while parsed as `0-255` (line 772).
* **`emulator/src/image.rs:208`:** Rejects standard 128 KB (2×64 KB) and 192 KB (3×64 KB) multi-bank 8065 dumps.
* **`emulator/src/engine.rs:2242–2270` & `runtime.rs:554`:** `boost_solenoid`, `evr`, and `sto_line` silently ignore pin kinds outside a narrow hardcoded subset.

---

## 6. Dead Code, God Modules & Build Hygiene

* **801 lines of unwired dead code (`emulator/src/cycle.rs`):** Full Wiebe/Woschni/knock closed-cycle engine model is never called from `engine.rs` (only `ChenFlynn` and `FuelProps` are imported by `defs.rs`).
* **God modules:** `emulator/src/ledger.rs` grew from 5,159 LOC to **7,340 LOC**; `emulator/src/engine.rs` is 3,867 LOC; `emulator/src/defs.rs` is 3,076 LOC.
* **Clippy fails today:** `cargo clippy --workspace --all-targets -- -D warnings` currently fails on `clippy::single-range-in-vec-init` in `emulator/tests/engine_t4j1.rs:91`, `emulator/tests/ledger_gufb.rs:367`, and `emulator/ui/src/labels.rs:264`, contradicting `docs/code-quality-findings.md`.
