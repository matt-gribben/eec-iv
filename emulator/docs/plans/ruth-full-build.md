# RUTH full build: the sub-steps

Written 2026-11-27, after EEC-V V4 and the cold-start plant merged to `main` (e5a0509). It splits
build plan §0.5 (`evidence/eec-v/build-plan.md`, "The RUTH full build") into steps that are built
one at a time on `claude/busy-gauss-4n3rk0`, each committed and checked with the owner before the
next. AGENTS.md binds every step: trace through the ROM (FACT / INFERENCE / UNKNOWN with
`bank:addr` and runs), the generic mechanisms only, and the real-world rule (no ECU memory changes
or held inputs to make a check pass).

**PATS (owner, 2026-11-27).** Route (d), the PATS module emulated over the EBC, is the target;
route (c), the calibration switch laid as host patches, stays meanwhile as a named real-world
condition, a PATS-delete tune. Route (b), RAM held every pass, writes the module's memory and is
not used for RUTH.

Inputs: `research/05-hardware-io/ataff-definition/` (census of 488 lookups, traces 1-3, the
engine verdict, `ignition-hardware.md`), ATAFF-v4r and ATAFF-v5r, `research/09-calibrations/
ATAFF/ledger.toml` (466 functions, 115 tables, 83 axes, 10 scalars from the census; `[plant]`,
`[bench]`, `[machine]` from the early start), the Duratec engine file and the Mondeo vehicle file.

| Step | What | Done when |
|---|---|---|
| R1 | Validate the declarations by running RUTH: drive it through key-on, crank, cold and hot idle, warm-up, part throttle and WOT on the dyno, overrun and the rev limit, record every lookup the session's cursor sees (bank, columns, width, signs), and compare each with its ledger entry. Correct what the run contradicts; list what no run reached. | A test pins that every structure the runs look up matches its declaration; the member's `definition_checked` is set if the reached set is complete enough, or the unreached entries are listed |
| R2 | Trace the open roles (345 entries whose role is not traced): units, flag writers, the A/D and expander channel map, every output and what it drives, dashboard RAM, idle targets, fuel scaling (base fuel constant, injector slope, stoich), the IMRC switch rpm, the rev and fuel cuts. Fable research agents, in groups, with runs. | Each entry's role is FACT or INFERENCE with its trace, or UNKNOWN bounded by the code |
| R3 | The closed-loop and phase chain with its thresholds; the EBC traced from RUTH's code (helper 0:5A1D, the priority-17 handler, the query descriptors) and modelled as a generic SCP bus-controller peripheral; on it, PATS route (d): a PATS module that answers RUTH's query 0x28 (header 43 97) in-frame, 0x7F for a valid key and nothing or a wrong code otherwise, so the unmodified ROM checks the key (a wrong key starts, cuts fuel about 1 s after it runs above underspeed, sets P1260 and U1451, and locks out after four starts through KAM 0x08F7); and the OBD-II and self-test path (KOEO and KOER entry, the code store) on the same model. | Route (d) is RUTH's default with a valid key and passes the start and lock-out runs; route (c) stays selectable as a PATS-delete tune; register semantics labelled from the code |
| R4 | RUTH's engine profile in its ledger: `[readings]`, `[self_test]` where supported, `[bench]`, `[plant]`, `[plant.inputs]`, `[plant.ignition]` (with `msd_max_rpm` before the multi-spark band is swept), `[phase]`, pins and labels, the engine and vehicle links, `[profile.pats]`. | The ledger loads with every capability the traces prove |
| R5 | Fix the Duratec engine and Mondeo vehicle files where the runs disagree; settle the displacement CONFLICT if the ROM holds a constant. | Each change sourced or labelled |
| R6 | README section "RUTH and the Cosworth 2.9 24v (BOA/BOB)": what transfers to a BOB profile and what will differ, each row labelled. | Written |
| R7 | Tests: `tests/engine_ruth.rs` (starts, idles, closes the loop on both banks, the rev and fuel cuts), `tests/ledger_ruth.rs` (the readings against RAM, the phase), every built-in routine as run. | Full suite and clippy clean |
| R8 | UI: RUTH opens through its ledger with every capability it proves, glossary terms for its new signals, capability gating, shots in both themes from the Linux harness (`ui/shoot-linux.sh`). | Shots read; then V5a |
