# Agent Instructions

## Non-Negotiable Architecture Rule: General-Purpose EEC System Only

**NEVER hardcode ROM, calibration, strategy, or engine/vehicle specifics into the system.**

This project is a general-purpose EEC-IV (Intel 8061) and EEC-V (Intel 8065) simulator, debugger, and decompiler. Production code across `eec-emu`, `eec-bench`, and `eec-ui` MUST NOT be tied to any specific ROM (e.g., A9L), strategy (e.g., GUFB, CBAZA), calibration, or vehicle/engine (e.g., 1989–93 Mustang 5.0 / V8 / T5).

Specifically:
1. **No hardcoded ROM or corpus paths:** Do not bake specific ROM file paths (such as `A9L.bin`) or repo-specific ledger paths into production binaries or defaults.
2. **No hardcoded engine, vehicle, or sensor constants:** Displacement, firing order, cylinder count, gear ratios, injector slopes, thermostat temperatures, throttle/MAF/stoich constants, and default PIP/STI pin assumptions must be data-driven via external definitions or user configuration—never hardcoded in Rust structs or constructors.
3. **No hardcoded strategy machine-code patterns or RAM/flag bit layouts:** Table/function discovery, start-phase tracking, and diagnostics must not rely on single-strategy opcode byte sequences, fixed RAM addresses, or strategy-specific flag bit positions (e.g., A9L `VIP_flags`).
4. **No strategy-specific API, CLI, or type names:** Use generic domain names (`BenchPlant`, `DashboardReadings`, `--koeo`, etc.), never strategy or catch-code names (`A9lBench`, `A9lReadings`, `--a9l-koeo`, `v8_a9l`).
5. **Ledgers are optional overlays, not hard gates:** Core simulation, debugging, power/key control, STO decoding, bench/engine plants, and disassembly/decompilation must work on unknown or modified ROMs using user-supplied or generic configurations, without requiring a verified strategy ledger match.
6. **Tests vs. production:** Strategy/ROM-specific fixtures (such as A9L regression tests) belong strictly in test code and external test data, never in production code paths or embedded production assets.

## Engineering Standards

* **No `Box::leak` for runtime-loaded data:** Use `Arc<T>` for shared immutable state (registries, ledgers, profiles, labels) so reloads and long-lived sessions never leak memory.
* **Single source of truth across front ends:** All front ends (`eec-bench`, `eec-ui`, future MCP servers) must drive the same core session/runtime layer rather than duplicating state machines or `RoutineHost` implementations.
* **Bounded I/O and parsing:** Enforce explicit size limits on line/file reads and recursion depth limits in parsers (e.g., `src/toml.rs`), especially at CLI/agent boundaries.
* **Typed domain contracts:** Prefer structured error enums and strongly typed domain models over `Result<T, String>` and untyped maps.
