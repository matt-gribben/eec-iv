# Code Quality & Decoupling Findings — EEC Simulator / Bench Workspace

**Date:** 2026-11-25  
**Scope:** `emulator/` workspace (~51.8k LOC across `eec-emu`, `eec-bench`, and `eec-ui`)

---

## Executive Summary

The workspace has a strong engineering foundation: `cargo clippy --workspace --all-targets -- -D warnings` passes cleanly, `eec-emu` has zero external dependencies, execution and replay are deterministic, and test coverage is extensive (31 integration test suites plus unit tests).

However, two systemic themes limit long-term robustness and the goal of building a **general-purpose EEC simulator, debugger, and decompiler**:
1. **Structural and lifetime debt:** `Box::leak`-based `&'static` registries, a split-brain `Session` vs. UI `Machine` architecture, unbounded I/O/recursion at agent-facing boundaries, and multi-thousand-line god modules.
2. **Deep coupling to specific ROMs, vehicles, and strategy ledgers:** A9L/GUFB/Mustang 5.0 assumptions, exact 8061 lookup-routine byte patterns, hardcoded strategy flag bits, and mandatory ledger gating that blocks general-purpose simulation and reverse engineering of unknown ROMs.

---

## Part 1: Code Quality Analysis

### Top 3 Issues

#### 1. Permanent Memory Leaks via `Box::leak` (`&'static` Lifetime Infection)
* **Locations:**
  * `src/ledger.rs` (4 `Box::leak` sites in `Registry::new` / `load_dir` / `scan_dirs`)
  * `src/library.rs` (11 `Box::leak` sites for `StrategyLedger`, `StrategyGroup`, `ExtendsFile`)
  * `ui/src/labels.rs` (1 `Box::leak` site for `Labels`)
* **Problem:** Runtime-loaded data is leaked to obtain `&'static` references, infecting `Session`, `Machine`, `EecApp`, `A9lBench`, and `EngineConfig`. Every ledger reload, UI library folder edit, ROM open with a beside-ROM ledger, or `ledgers` command in `eec-bench` (or a future long-running MCP server) permanently leaks heap memory and prevents clean session teardown and test isolation.
* **Recommendation:** Replace `&'static T` with `Arc<T>` (`Arc<Registry>`, `Arc<StrategyLedger>`, `Arc<Labels>`, `Arc<BenchProfile>`). Cloning an `Arc` is O(1), thread-safe, and reclaims memory deterministically when replaced or dropped.

#### 2. Split-Brain Frontend Architecture (`ui/src/machine.rs` Duplicates `src/session.rs`)
* **Locations:** `src/session.rs` (3,926 LOC) vs. `ui/src/machine.rs` (2,984 LOC).
* **Problem:** `src/session.rs` documents a core design invariant: *"Every front end (the eec-bench JSON CLI now; an MCP server and the UI later) drives the emulator through `Session::execute`, so they cannot drift apart."* In practice, `ui/src/machine.rs` does not use `Session`. It re-implements `Plant`/`Model`, `Inputs`, `StoTrack`/`StoCache`, `Loaded`, `RoutineHost`, `PhaseTracker`, `ModulePower`, command logging, and ledger resolution independently. New features (e.g., DCL, snapshots, calibration edits) and bug fixes must be implemented twice and risk silent behavioral divergence.
* **Recommendation:** Extract a shared runtime controller (or have `Machine` compose `Session`) so `eec-bench`, `eec-ui`, and any future front end share a single state machine, stepping loop, and `RoutineHost`.

#### 3. Unbounded I/O & Recursion Limits at Untrusted Input Boundaries
* **Locations:**
  * `bench/src/lib.rs`: `next_line` uses unbounded `input.read_until(b'\n', buf)`; `parse_command("load")` calls `std::fs::read(&full)` with no file-size cap (likewise in `bench/src/main.rs` and `ui/src/machine.rs`); `base.join(&path)` permits path traversal outside `base`.
  * `src/toml.rs`: `Parser::array()` and `Parser::inline_table()` recursively call `Parser::value()` with no nesting-depth guard.
* **Problem:** `eec-bench` is explicitly designed for scripts and AI agents. An oversized input line, a large file path passed to `load`, or a deeply nested TOML payload (`[[[[...`) can OOM or abort the process via stack overflow.
* **Recommendation:** Enforce hard byte caps on line reads (`BufRead::take(MAX_LINE_BYTES)`) and ROM/ledger reads (check metadata length or cap reads before allocating), add a recursion depth limit (`MAX_DEPTH`) in `toml::Parser`, and provide an opt-in root-confinement check for `load`/`ledgers` paths in agent/script mode.

---

### Top 3 Areas for Improvement

#### 1. Decompose God Modules & God Structs
* **Locations:**
  * `src/ledger.rs`: 5,159 LOC (99 structs/enums/impl blocks in one file)
  * `src/session.rs`: 3,926 LOC (3,648 production LOC, 40+ command handlers in one `impl Session`)
  * `ui/src/machine.rs`: 2,984 LOC
  * `ui/src/app.rs`: 1,728 LOC (`EecApp` holds ~45 fields mixing transport, disassembly, memory, routines, engine sliders, and window state)
* **Recommendation:** Split into cohesive submodules:
  * `src/ledger/` → `types.rs`, `profile.rs`, `parser.rs`, `registry.rs`, `format.rs`
  * `src/session/` → `value.rs`, `command.rs`, `state.rs`, `dcl.rs`, `snapshot.rs`
  * Decompose `EecApp` into focused GPUI state structs (run-loop/transport, disassembly/navigation, engine controls, routine editor).

#### 2. Replace Stringly-Typed Errors & Untyped `Value` Maps with Typed Domain Contracts
* **Locations:** `Result<T, String>` across 12 core modules (`session.rs`, `library.rs`, `ledger.rs`, `phase.rs`, `routine.rs`, `power.rs`, `bus.rs`, etc.); `Session::execute` returning `Value::Map(Vec<(String, Value)>)`; parallel `COMMANDS` table + manual JSON parser in `bench/src/lib.rs`.
* **Recommendation:** Introduce structured error enums (`SessionError`, `LedgerError`, `LoadError` with semantic variants such as `NoImage`, `MissingCapability(Capability)`, `InvalidArgument`, `Io`) so front ends can handle errors programmatically instead of matching error text. Separate typed domain responses from wire serialization (`ToValue`) and unify command schema/parsing so `Command`, `COMMANDS`, and `Command::to_value` cannot drift.

#### 3. Make 8061 / 8065 Architecture Invariants Type-Safe
* **Locations:** `src/cpu.rs` (757 LOC) + `src/cpu65.rs` (612 LOC); `src/bus.rs` + `src/bus65.rs` (471 LOC).
* **Problem:** `Cpu` always embeds `r65: Regs65` and `Bus` holds `x65: Option<Box<Ext65>>`. Execution relies on scattered `if self.bus.x65.is_some()` branches and 9 `.expect("8065...")` calls in `cpu65.rs` and `bus65.rs` to enforce an invariant the type system should guarantee.
* **Recommendation:** Model the two architectures with a tagged enum or trait abstraction (`CpuCore::I8061` vs. `CpuCore::I8065`) so 8065-only state exists only in the 8065 variant, making invalid cross-architecture state unrepresentable at compile time and eliminating `.expect("8065")` panics.

---

## Part 2: Hardcoded ECU / ROM / Strategy / Ledger Coupling Audit

To serve as a **general-purpose EEC simulator, debugger, and decompiler**, the core emulator and UI should operate cleanly on *any* 8061/8065 binary without assuming a specific ROM, vehicle, strategy, or ledger. Below are all identified areas where specific ECU/ROM/strategy assumptions are hardcoded in production code.

### 1. Hardcoded Vehicle, Engine, and ROM Constants

| Area | Location | What Is Hardcoded |
| :--- | :--- | :--- |
| **Default ROM baked into UI** | `ui/src/app.rs:212-213` | `DEFAULT_ROM` points via `env!("CARGO_MANIFEST_DIR")` to `../../research/09-calibrations/GUFB/roms/A9L.bin`. |
| **Repo-relative ledger discovery** | `src/library.rs:27` | `REPO_LEDGERS = "research/09-calibrations"` walks parent directories looking for this specific repo layout. |
| **Mustang 5.0 Fox-body engine/vehicle** | `src/engine.rs:365-413` | `EngineConfig::for_ledger` hardcodes a 1989–93 Ford Mustang 5.0 HO: `EngineGeometry::v8_a9l()` (4.94 L V8, firing order `1-3-7-2-6-5-4-8`), Borg-Warner T5 gear ratios `[2.95, 1.94, 1.34, 1.00, 0.63]`, 2.73 final drive, 1550 kg mass, `CdA = 0.72`, stock 19 lb/h two-slope injectors (`3.289`/`2.475` g/s, `3.447e-3` g breakpoint), 192 °F thermostat (`89`/`100 °C`), `tp_closed = 176`, `tp_wot = 900`, `stoich = 14.64`, `max_rpm = 6400`, `vss_mph_per_hz = 0.9`. |
| **A9L firing order & geometry** | `src/ignition.rs:37-52` | `EngineGeometry::v8_a9l()` is the default 8-cylinder geometry inside `EngineGeometry::standard(8, ...)`. |
| **A9L calibration-driven ignition toggle** | `src/engine.rs:271, 895` | `EngineConfig::ignition_from_a9l_calibration: bool` reads specific calibration bytes (`Hphidres`, `PIPsC`) expecting 4/6/8 values and falls back to `8` cylinders otherwise. |
| **A9L stoichiometric constant** | `src/cycle.rs:252` | Default gasoline model uses `stoich = 14.64` (noted as A9L ROM constant `0x117C`). |
| **V8 / A9L pin defaults** | `ui/src/machine.rs:193-198`, `src/session.rs` | `DEFAULT_PIPS_PER_REV = 4.0` (V8), `DEFAULT_STI_PIN = 3` (HSI3). |
| **Built-in routines tuned to A9L / Mustang** | `emulator/routines/*.routine` (embedded via `include_str!` in `src/routine.rs:64-78`) | `koeo.routine` asserts `expect codes 11 10 11`; `koer.routine` waits for `rpm >= 1350` and asserts `expect codes 11`; `wot-pull.routine` asserted `airflow > 400` kg/h in 2nd gear (fixed 2026-11-28, RUTH R7: `ve > 0.4`, volumetric efficiency from the engine file's displacement); `city-drive`/`highway`/`cold-start` assume a 5-speed manual Mustang idle of `600..950` RPM and specific phase names (`power-up prime key-on`, `clear-flood`). |

### 2. Hardcoded Strategy Machine-Code Patterns & Internal Bit Layouts

| Area | Location | What Is Hardcoded |
| :--- | :--- | :--- |
| **Table & Function Lookup Hooks** | `src/tables.rs:76-107` | `find_hooks()` scans for exact 8061 machine-code byte sequences from GUFB/A9L's lookup routines (`ml3b` sequence `5c .. 74 .. d3 02 17 .. 64 ..` and 1-D search `cmp`/`jb`/`jc`/`sjmp`/`jge`/`ad2w`/`sjmp` with exact relative offsets `[0xDB, 0x0A, 0x20, 0x02, 0xD6, 0x06]` and `[0x27, 0xED]`). Any strategy compiled/written with different register allocation, branch layout, or 8065 banked lookups gets zero hooks. |
| **Start-Phase State Machine & Flag Bits** | `src/phase.rs:754-856` | Hardcodes `const VIP_KOEO: u32 = 6; const VIP_KOER: u32 = 5;` directly from A9L's `VIP_flags` register, and hardcodes A9L-specific startup semantics (e.g., `putmr`, `tslpip > vpiptm`, `rpmx4 == 0` for key-on prime, `apt < 0` for closed throttle). |
| **Static Code Walker Heuristics** | `src/identity.rs:25-95` | Jump-table detection (`push [reg]` + `ret` within 12 instructions, `MAX_TABLE_MISSES = 8`), adjacency rules (`MIN_ALONE = 12`), and 8061-only reset/vector assumptions (`0x2000`, `0x2010..=0x201F`) are tuned around EEC-IV 8061 corpus idioms and do not generalize cleanly to 8065 multi-bank code. |
| **FPM / OCC Bench Assumptions** | `src/harness.rs:108-131` | `A9lBench` assumes a linear `base + step * count` OCC A/D model and that writing the fuel-pump monitor port clears all other bits on that external port (`(on as u8) << p.fpm_bit`). |

### 3. Hard Ledger-Gating of General Simulator & Debugger Features

* **Locations:** `src/ledger.rs:84-114` (`CONSUMERS`), `src/session.rs:1325-1337` (`Session::need`), `ui/src/gates.rs`.
* **Problem:** General hardware/bench capabilities are locked behind a **verified, exact-code-match strategy ledger**:
  * Without a matching ledger, the emulator refuses `key_cycle`, `key`, `plant bench`, `plant engine`, `codes` (STO decoding), `phase`, `dcl_*`, `a9l_readings`, and `lookups`/`undefined` classification.
  * Even a patched ROM (e.g., a user-tuned A9L2) or an unknown ROM being reverse-engineered is treated as "related" or "unknown" and denied these features—even though a hardware engineer/reverse engineer should be able to manually configure a KAM range, STO pin, pinout, or generic engine/bench plant to probe *any* binary.

### 4. Strategy-Specific Naming in Public APIs, CLI, and Protocols

* `src/harness.rs`: `pub struct A9lBench` (used across `session.rs`, `engine.rs`, `ui/src/machine.rs`, `eec-run.rs`).
* `src/engine.rs`: `pub struct A9lReadings`, `EngineConfig::ignition_from_a9l_calibration`, `EngineGeometry::v8_a9l`.
* `src/session.rs` & `bench/src/lib.rs`: `Command::A9lReadings` and wire command `"a9l_readings"`.
* `src/bin/eec-run.rs`: `--a9l-koeo` CLI flag.

---

## Recommended Path to a General-Purpose EEC Simulator / Debugger / Decompiler

1. **Decouple Core Hardware & Debugger from Ledgers:**
   * Treat ledgers as **optional symbol/metadata overlays** (like DWARF/PDB/XDF files in a general debugger), never as hard gates on simulator hardware.
   * Allow manual or profile-selected configuration of KAM range, STO LSO bit, STI HSI pin, CART page, and generic bench/engine plants so unknown and modified ROMs can be simulated, debugged, and probed freely.
2. **Externalize Vehicle/Engine Physics & Routines:**
   * Move the Mustang 5.0 / T5 constants out of `EngineConfig::for_ledger` into data-driven engine/vehicle definitions (leveraging the `defs` TOML system already started in `src/defs.rs`), with a clearly labeled generic default profile.
   * Remove `DEFAULT_ROM` (`A9L.bin`) and `REPO_LEDGERS` coupling from production UI/CLI defaults, or isolate them behind a dev/example flag.
3. **Generalize Reverse-Engineering & Decompiler Passes:**
   * Replace single-pattern byte matching in `src/tables.rs` with configurable/pluggable pattern recognizers (or symbolic/dataflow table-lookup detection) that work across 8061 and 8065 strategies.
   * Move `VIP_KOEO`/`VIP_KOER` bit indices and phase predicates out of `src/phase.rs` constants into data-driven profile definitions.
4. **Rename Strategy-Specific Public Symbols:**
   * Rename `A9lBench` → `BenchPlant`, `A9lReadings` → `DashboardReadings`, `Command::A9lReadings` → `Command::Readings` (keeping a deprecated `"a9l_readings"` wire alias if needed), and `--a9l-koeo` → `--koeo`.

---

## Where each finding is fixed (owner decision 2026-11-25: interleaved, no separate pass)

Each build fixes the findings in the area it touches, and every build adds no new violation of
AGENTS.md. The build order is in `emulator/docs/plans/ROADMAP.md`: EEC-V V2 → V3 → boost → V4 →
the RUTH build → V5 → emissions. The steps named here carry these items in their plans:
`evidence/eec-v/build-plan.md` §0.6, `boost-model.md` and `emissions-cycles.md`.

| Finding | Fixed in | What "fixed" means |
|---|---|---|
| Part 1 issue 1: `Box::leak` registries (`ledger.rs`, `library.rs`, `labels.rs`) | EEC-V V3c | `Arc` for registries, ledgers, groups, extends files, labels, profiles; reload drops the old ones |
| Part 1 issue 2: `Machine` duplicates `Session` | EEC-V V2-0b | the UI composes `Session` (or one shared runtime controller): one stepping loop, `RoutineHost`, `PhaseTracker`, `ModulePower`, plant and STO tracking; bench and UI routine logs identical |
| Part 1 issue 3: unbounded I/O and TOML recursion | EEC-V V3a | byte caps on line, ROM and ledger reads; `MAX_DEPTH` in `toml::Parser`; opt-in root confinement for agent paths |
| Part 1 improvement 1: god modules | `session.rs`, `machine.rs`, `app.rs`: V2-0b; `ledger.rs`: V3c | the submodule splits the finding lists |
| Part 1 improvement 2: stringly-typed errors | `SessionError`/`LoadError`: V3a; `LedgerError`: V3c | typed error enums on the paths those steps change; wire text unchanged |
| Part 1 improvement 3: 8061/8065 invariants | EEC-V V2b | a tagged CPU core; 8065-only state only in the 8065 variant; no `.expect("8065")` |
| Part 2 §1: `DEFAULT_ROM` (A9L.bin) in the UI | EEC-V V2-0b | no production default ROM (a dev or example flag only) |
| Part 2 §1: `REPO_LEDGERS` | EEC-V V3c | a dev default only; production reads library folders and the user index |
| Part 2 §1: Mustang engine constants in `EngineConfig::for_ledger`; `v8_a9l` geometry; `stoich = 14.64` in `cycle.rs` | boost (between V3 and V4) | engine values from the engine definition file; no compiled `ENGINES` row for a new engine; no V8 default |
| Part 2 §1: Mustang vehicle constants (T5 ratios, final drive, mass, CdA, crr) | EEC-V V4b | vehicle values from the vehicle definition file the ledger names; A9L keeps its values through its own vehicle file |
| Part 2 §1: `ignition_from_a9l_calibration` | EEC-V V4c | a generic, profile-driven ignition read |
| Part 2 §1: `DEFAULT_PIPS_PER_REV`, `DEFAULT_STI_PIN` | EEC-V V2-0b | from the profile, or a generic configurable default |
| Part 2 §1: built-in routines tuned to A9L/Mustang | emissions (after V5) | each routine's expectations from the profile, or named per strategy in test data |
| Part 2 §2: `find_hooks` byte patterns (`tables.rs`) | EEC-V V3d | pattern-driven hooks across 8061 and 8065 (any `jb`, the `adcb` 2-D shape, every bank, the data bank rule) |
| Part 2 §2: `VIP_KOEO`/`VIP_KOER` and phase predicates (`phase.rs`) | EEC-V V4b | bit indices and predicates in the phase profile |
| Part 2 §2: identity walker heuristics (`identity.rs`) | EEC-V V3b | the 8065 rules of `evidence/eec-v/key-census.md`; 8061 keys byte-identical |
| Part 2 §2: FPM/OCC bench assumptions (`harness.rs`) | EEC-V V4a | bench models from profile data |
| Part 2 §3: ledger gating of general features | EEC-V V3c | ledgers are optional overlays; KAM range, STO line, STI pin, CART page and a generic plant can be set by hand on any ROM |
| Part 2 §4: `A9lBench`, `A9lReadings`, `Command::A9lReadings`/`"a9l_readings"`, `--a9l-koeo` | EEC-V V2-0b | `BenchPlant`, `DashboardReadings`, `Command::Readings` (wire alias kept), `--koeo`; a test greps production code for `A9l` |
