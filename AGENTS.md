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

## Non-Negotiable Research Rule: Trace It Through the ROM, Don't Assume

Every ECU behaviour the system models or a ledger declares must be traced through the ROM and defined in the system's own terms, never guessed or patched around.

1. **Trace first:** Before mapping a pin, register, RAM value, scale, polarity, table or control loop, trace it in the ROM (disassembly with `eec-dis`, runs in `eec-bench` or the session) and record the evidence (`bank:addr`, run numbers) with FACT / INFERENCE / UNKNOWN labels in a research note and in the ledger's `src`.
2. **Define it in the system:** Express what the trace finds through the system's generic mechanisms (ledger signals, `[machine]`, `[plant]` keys, definition files, pin kinds). If the mechanism is missing, extend the system generically; do not special-case the strategy.
3. **No placeholders that pass for answers:** A pin, value or role that is not traced is marked UNKNOWN or `PLACEHOLDER` in its `src`, said so in the report, and tracked until traced. Never leave a stand-in that makes a test pass silently.
4. **No fixes by assumption:** When a strategy misbehaves on the plant (stalls, runs lean, sets a code), find the cause in the ROM and the trace before changing the plant, a ledger value or a test. Do not tune plant constants, hold inputs, or work around a run (for example starting it on the dyno) to hide a behaviour that is not understood; if a workaround is unavoidable for now, label it and list the open trace that will remove it.
5. **INFERENCE needs reasons:** An inference states the evidence it rests on and what would confirm it. Facts from documents or the web are cited, and are confirmed against the ROM where the ROM decides them.

## Non-Negotiable Simulation Rule: Emulate Real-World Use

The system simulates and emulates how these ECUs are really used. Every fix, test and check must stay within what could happen to a real module in a real vehicle, on a real bench or on a real dyno.

1. **Never change the ECU to make a check pass:** No test, fix or workaround writes the module's calibration, RAM or code (`PokeCal`, pokes, patched images) to remove or quieten a behaviour the real ECU would show. A calibration edit is allowed only when the edit is itself the subject of the test, as a tuner's change to a table followed by the module being seen to follow it.
2. **Never hold the plant where a real engine could not be:** Do not pin a plant input (coolant, intake air, speed, a sensor) at a value or rate that a real engine, vehicle or test cell would not give it. A real test condition (a cold-soaked vehicle, rollers turning, a dyno cell's conditioned coolant or air) is allowed when the test names which one it is.
3. **Observe like a datalogger or a dyno operator:** Checks read the engine, the module's RAM and the image's bytes, and wait for the state they mean to test (temperatures settled, the loop closed, a flag confirmed on a second read) instead of sampling at an arbitrary instant the module does not decide.
4. **Plant changes are physical modelling:** A change to the plant models the physics, with its source or its PLACEHOLDER / INFERENCE label under the research rule. It is never a constant tuned until a test passes.
5. **Experiments are not fixes:** Pokes, input holds and plant toggles are legitimate diagnostic experiments in research, to isolate a cause, when the note labels them as experiments. They never become the fix or a test's method.

## Non-Negotiable Completeness Rule: A Ledger Is Complete or It Is Not Done

A strategy ledger described as full or complete defines everything its code reads and wires every
pin it uses. The definition of done, and how to drive the tools to reach it, is
[`emulator/docs/agent-tools.md`](emulator/docs/agent-tools.md) §6:
1. **Nothing undefined:** no lookup left after the census and every applicable routine, and no
   calibration byte left in read heat. Every table, curve, scalar and flag has a traced name, axes
   traced to named RAM variables, and units.
2. **No placeholder names:** never "Unidentified", an address or "Input at 0x..." as a name. A
   role the trace cannot settle is a blocker, reported as such, not a finished entry.
3. **Every input wired for faults:** class, open, short-to-ground and short-to-reference levels,
   and the code its range test sets, each proved by a wire-fault test.
4. **Every profile the code supports declared and proved by a test.**

Report anything not closed as a blocker, with what was tried. Never report a partial ledger as
complete.

## Engineering Standards

* **No `Box::leak` for runtime-loaded data:** Use `Arc<T>` for shared immutable state (registries, ledgers, profiles, labels) so reloads and long-lived sessions never leak memory.
* **Single source of truth across front ends:** All front ends (`eec-bench`, `eec-ui`, future MCP servers) must drive the same core session/runtime layer rather than duplicating state machines or `RoutineHost` implementations.
* **Bounded I/O and parsing:** Enforce explicit size limits on line/file reads and recursion depth limits in parsers (e.g., `src/toml.rs`), especially at CLI/agent boundaries.
* **Typed domain contracts:** Prefer structured error enums and strongly typed domain models over `Result<T, String>` and untyped maps.

## Tools: How to Investigate and Define a Strategy

**Use the session's tools for research, not ad-hoc scripts.** Read [`emulator/docs/agent-tools.md`](emulator/docs/agent-tools.md) before tracing ROM behaviour or writing a ledger. It says which tool answers which question, the order to use them in, and how they serve the rules above:

* **Code structure:** the program database (`program`, `function`, `xrefs`, `cal_reads`, `coverage`).
* **Confirming at run time:** the debugger (`watch`, `break`, `step_over`, `stack`, `eval`, `last_writer`).
* **The bytes:** the hex workspace (`regions`, `inspect`, `read_heat`, `find`, `checksum`).
* **Defining tables and curves:** `census`, `axis`, `probe` and `sweep`, which replace the hand-run Python probe scripts.
* **Writing the ledger with its evidence:** the draft (`draft_open`, `define_lookup`, `define`, `attach_evidence`, `draft_write`, `reverify`).

They run through `eec-bench` (JSON lines; field reference in [`emulator/bench/README.md`](emulator/bench/README.md)) and answer the same in the UI. On an 8065, addresses are banked (`1:0x2132`).
