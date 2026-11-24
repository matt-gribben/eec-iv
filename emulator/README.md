# eec-emu — Ford EEC-IV (Intel 8061) emulator

A Rust emulator for the 8061 CPU used in Ford EEC-IV engine computers.
- Built from the research corpus in [`../research`](../research). Every behaviour traces to a source or is labelled as an inference.
- Goal: run genuine EEC-IV ROM dumps, eventually the BOA Cosworth **1GAA / 1GAB / BABY** strategies.

## Status (2026-11-21)

| Milestone (`research/08-emulator-notes/readiness-report.md`) | State | Evidence |
|---|---|---|
| **M0** decode | ✅ | All **8,171** instructions in SAD's A9L listing decode to the same bytes, length, mnemonic and operands/branch targets (`tests/a9l_listing.rs`). NORM operands are excluded because SAD renders them wrongly. |
| **M1** ALU / flags | ✅ (8061) | Flag rules from Ford Software Manual Tables 3-3/3-4. Unit tests for overflow/true-sign N, carry=no-borrow, ADC/SBB Z from the result alone (Ford's Table 3-4 says otherwise; see `implementation-findings.md` F13), ST, mul/div, shifts. **A9L's own CPU self-test (HW_Check @827d) passes** (it reaches RAM_test @839a, not the failure exit @837e). |
| **M2** reset / control flow / stack | ✅ | SCALL/CALL/RET, PUSHP/POPP, DJNZ, SKIP. **A9L's own ROM checksum routine (0x7844) computes 0** on the stock image and ≠0 when 1 bit is flipped. |
| **M3** interrupts | ✅ first model | 8 vectors, mask/pending, two-level in-service gating, EI latency, DI-POPP hold-off, RETI |
| **M4** timer + watchdog | ✅ first model | Master I/O timer (÷12 states, overflow IRQ), watchdog (write 0x05, 49,152-state expiry → reset) |
| M5 HSI/HSO | ✅ first model | HSI: sample register, enable mask, 11-deep FIFO + holding register, pin interrupts, data-available interrupt, pin square-wave generators. HSO: 12-deep command file, Ford channel/interrupt rules, output pins 0-9. Spec: `research/05-hardware-io/hsi-sti-sto.md`. No crank/PIP simulation yet. |
| M6 genuine dump | ✅ smoke | **112 of 113** public EEC-IV images pass `eec-run`'s health verdict over 2M instructions: no illegal opcodes, no watchdog resets, watchdog serviced, interrupts taken. The 113th (P3M) is 8065 code. This is a smoke test: it does not prove the strategies compute correct outputs. |
| M7 self-test / KOEO | ✅ A9L | **A9L runs its KOEO self-test end to end** and its STO line decodes to Ford trouble codes (`src/sto.rs`): clean bench → fast 11/10/11, slow 11 11/10/11 11; default inputs → 22 23 34 67 79 81 82 85 87 84 / 10 / 15 (`tests/a9l_koeo.rs`). Emulated results, not compared with a real module. |
| Engine simulator | ✅ A9L, ANY1 | `src/engine.rs`: PIP with signature pulse, IDM from SPOUT, VSS, BP and every A/D sensor from an engine and vehicle model. The module's own RPM, sync, sensors, spark advance (Saftot) and pulse width match the sim. RPM comes from a torque balance driven by the module's idle-air duty, spark and delivered fuel; a 5-speed car with clutch, drag and brake; or held (dyno). EGO sensors follow λ from the delivered fuel, with exhaust delay and thermactor air: closed loop holds λ 1.00 in both banks. **KOER passes (engine ID 4, then 11)**, KOEO after a drive passes, idle is held by the module, lugging stalls, and with SPOUT pulled the TFI fires at the PIP rise (10°) and the engine idles on (`tests/engine_a9l.rs`, 15 tests). Ignition (`src/ignition.rs`): a continuous crank angle drives PIP and every crank-angle event; the engine's geometry (cylinders, firing order, banks) sets the PIP rate. TFI (any cylinder count, with LOS) or EDIS-4/6/8 (36-1 sync, SAW decode, LOS, multi-spark, wasted-spark coils, IDM), chosen from A9L's calibration (Hphidres 0x9449, PIPsC 0x9E61) or forced; A9L in EDIS mode: its sparks land at Saftot within 0.2° from 800 to 6000 RPM, measured on the crank (`tests/edis_a9l.rs`). Fuel: the sim inverts the module's own two-slope injector model with MAF at 0.3168 kg/h per count (research `a9l-tables-and-idle.md` §4), and open-loop λ then matches the commanded Lambse within 2 % from idle to WOT, warm and cold. Manifold filling makes the MAF lead the cylinders on a tip-in. Settled by emulation: EGO input inverted, 0.9 MPH per Hz VSS. Research: `research/05-hardware-io/engine-sim-a9l.md`. The plant follows the strategy's engine profile, and its geometry, displacement and injectors come from the engine the ledger's application links to (`engine::ENGINES`, kept equal to `definitions/engines/`). **ANY1 (EDIS-6) runs on its own engine, the 4.0 OHV** (EDIS E4): native EDIS-6 from its type byte, SAW on HSO 5, two injector banks of three cylinders, ISC on HSO 8; on the dyno its fired advance is its spark word and follows its own spark table (`tests/edis_any1.rs`); free running it starts, idles at about 750 RPM, closes the loop with λ 1.01, open-loop λ matches what it commands within 1 % (Lambse with its hot-air slope trim), and KOER passes with a goose (`tests/engine_any1.rs`). |
| Routines | ✅ A9L; ANY1 as pinned | `src/routine.rs`: scripted engine and vehicle use (`start`, `throttle 30 over 2`, `gear 2`, `wait until mph >= 25`, `expect rpm 650..900`, `sti ground`, `key cycle`, `expect codes 11 10 11`, `expect codes pass` (the pass code, 11 or 111, as the strategy sends it), `repeat` … `end`, and the key and start phases: `key off`, `key acc`, `key on`, `key start for 2`, `key start`, `expect phase closed-loop`, `wait until phase after-start timeout 5`, `expect phases crank after-start`) run on emulated time with pass/fail checks. Thirteen built-ins in `routines/` (cold start, city drive, highway, WOT pull, KOEO, KOER, dyno sweep, hot restart, stall, EDIS limp-home, key start, cold start by the key, flood clear) all pass headlessly on A9L, alone and back to back (`tests/routines_a9l.rs`). On ANY1's engine each one's result is pinned as it runs (`tests/engine_any1.rs`): hot restart and EDIS limp-home pass; the driving routines stall at take-off; KOER fails on 538 without a goose; KOEO under the engine plant sends 226; the phase checks see estimated phases. In the UI, the Routines tab lists them with your own (saved as `.routine` files in `~/Library/Application Support/eec-emu/routines`, or `$EEC_ROUTINES_DIR`), edits, runs and stops them, and shows a live log with a pass or fail for each check. |
| Tables and dashboard | ✅ any EEC-IV / named for A9L | `src/tables.rs`: the table and function lookup routines are found in the image's code by their instruction pattern (2-D in all 113 public EEC-IV images, 1-D in 96; the other 17 show curves without a live cursor; EEC-V images are not supported), and every lookup the strategy makes is recorded: table, column count, rows read, live position. So any ROM gets a live view of the tables and curves it reads, with no definition. Undefined curves are read with the signs the strategy's call asked for. An A9L definition (applied by strategy identity, so to the 10 GUFB images and not to GUF1, GUFA or patched A9Ls; `tables::match_definition` reports a patched copy as related when its code is close, A9L2 as "nearest verified: GUFB, 49 instructions changed", which the command layer's `info` and `definition` show; the UI's A9L labels and the bench's A9L-only commands follow the same check, not the file name) comes from the GUFB ledger (`research/09-calibrations/GUFB/ledger.toml`) and names 24 tables and 99 curves with axes and units: every calibration lookup the strategy makes has an entry, traced in the listing and checked by poke runs (`research/05-hardware-io/a9l-definition/`: census rows 137 of 139, the other two are RAM); a table is marked confirmed once the module reads it with the defined column count (`tests/tables_a9l.rs`). UI: Instruments window (⌘I): dashboard gauges, heat-mapped tables with the cells in use outlined, curves with the live input. Each lookup also keeps its call sites, and `src/details.rs` builds the details of any table or curve read (layout, raw cells, the code around each call, where each argument comes from, a ledger entry template): the Copy button on each table and curve in the UI, `lookup_details` and `undefined` in the command layer. |
| Strategy identity | ✅ any EEC-IV | `src/identity.rs`: a static walk of the code (reset, interrupt vectors, jump tables, pushed return addresses, inline call arguments found by running each callee in a sandbox) gives a strategy id (hash of the reached instructions, the vectors and the call arguments) and a calibration id (hash of the remaining bytes, jump-table cells and data above the checksum range included), written with the identity scheme (`v3-2c550ab8f545f046`), plus a verdict (`Unknown` for 8065 code and junk) and a walk-free fingerprint. Ids depend on `IDENTITY_SCHEME` and on the emulator that runs the sandbox. The 113 public images form 53 strategy ids that match the catalog's folders and checksum addresses; in the tests (`tests/identity.rs`, golden file `tests/data/identity-golden.tsv`) every catch code of a strategy shares its id, 32 KB and 56 KB copies agree, and neither randomising the bytes in which catch codes differ nor setting any byte of the A9L definition's tables and curves to 00, FF, 80, 7F or its value XOR 5A moves it; randomising every data byte from just after the last reached instruction to the checksum end leaves it unchanged in 67 of the 80 checksummed images (120 seeds each), but not in the DC, DA1 and VP1 strategies, whose last table of records runs on into their calibration (22 to 25 of 120 seeds), nor in GSALI (1 of 120); a limitation of the walk: every such seed changes the reached code, and a data word set to a table entry moves it only when the reached code moves. Jump-table cells are calibration, so a table cell pointed at another reached routine (two cells swapped, or one routine dropped from a dispatch list while it is still reached elsewhere) moves only the calibration id, and such an A9L image still matches the A9L definition. Same id means the same reached program, not identical code: the walk reaches 98.3 % of SAD's A9L code and none of its data, and 99.73 % of what a 2 s run executes across the corpus (`research/09-calibrations/strategy-identity.md`). |
| Ignition key and start phases | ✅ A9L | `src/power.rs`: the key (`Off`, `Acc`, `On`, `Start`) and module power. With the key off the ECU is unpowered: no instruction runs, RAM outside Keep-Alive Memory is lost and the outputs drop, while time and the engine plant go on (it coasts to a stop). Key on powers it up from reset; Start cranks and springs back to On; VPWR below 8 V browns the module out. `src/phase.rs`: where the strategy is in starting the engine (power-up, prime, crank, clear flood, after-start, warm-up, open loop with the first failing closed-loop test, closed loop), read from its own RAM through the ledger's `[phase]` section, whose closed-loop tests are in the ROM's own order. Sampled every 1 ms of emulated time, so the session, routines and UI see the same history. Session `key` and `phase` commands (`bench/README.md`), routine key and phase lines, and in the UI a toolbar key, a rotary key with C to crank, and a phase strip in the Vehicle tab, the dashboard and the status bar (`tests/key_a9l.rs`; design `docs/plans/ignition-switch.md`) |
| DCL / CART | ✅ 8061, off by default | `src/cart.rs`: the CART serial port of the 81C62/81C65 (HWREF ch. 16; UART and CART modes, timed in its 4.9152 MHz crystal cycles derived from the CPU state count, external interrupt), attached with `Bus::attach_cart(0x0900)`; `src/dcl.rs`: the host end and a DCL client (Echo Module ID, Go CART, commands, PID values and map, codes, KOEO). Driven through it, X1L and ZA0 reproduce every frame of the `carthost` logs, the 56 handshake images of the 57 DCL-on images answer Echo Module ID and Go CART, and DZA1 sends CART frames from start-up (`tests/dcl_*.rs`). The session and `eec-bench` drive it (the `dcl_*` commands, `docs/plans/dcl.md`) for a strategy whose ledger has a `[dcl]` profile, X1L and CBAZA: handshake, commands, PIDs, codes, KOEO and KOER at 19200, 9600, 4800 and 2400 (`tests/dcl_session.rs`). What a real tester sends in a frame with no frame number is host side (INFERENCE): the client holds its last word (dcl.md §3.2); the silent host, under which X1L restarts its link (`DclError::ModuleRestarted`), stays available. |
| M8 8065 | V1 of `docs/plans/eec-v.md` | `src/image.rs`, `src/bus65.rs`, `src/cpu65.rs`, the 8065 decoder: the 39 public EEC-V images and P3M load by content-derived bank map and pass their code checksum; BBS4, XDT2, NGIC9A5 and CBR2 boot through banking to the I/O-expander poll (`tests/eec_v*.rs`). No 8065 interrupts yet (V2), so `eec-run`'s verdict on an 8065 image includes `no-interrupts` |
| M9 trace validation | ⬜ | J3 captures in `research/11-j3-interface/captures/` are the starting point |

Speed: A9L runs at roughly **20× real time** in a release build (5M instructions ≈ 7.0 s of emulated ECU time in about 0.35 s on the development Mac). This is approximate, because per-instruction state counts are still coarse (see Known gaps). The run shows about one HSO 1 ms tick per emulated millisecond, which is consistent, but it comes from the same state counter, so it is not an independent check.

## Use

```bash
cargo test                       # decode oracle + semantics + A9L checksum + A9L boot
cargo build --release
./target/release/eec-dis ../research/09-calibrations/GUFB/roms/A9L.bin 2000 40
./target/release/eec-run ../research/09-calibrations/GUFB/roms/A9L.bin --steps 5000000
./target/release/eec-run <rom> --trace 200 --odd-report --no-watchdog
# A9L KOEO self-test with a valid KAM; prints the decoded trouble codes
./target/release/eec-run ../research/09-calibrations/GUFB/roms/A9L.bin --a9l-koeo --prerun 3 --seconds 57
# Drive it with JSON lines (for scripts and AI agents); protocol and commands: bench/README.md
echo '{"cmd":"run","seconds":2}' | ./target/release/eec-bench ../research/09-calibrations/GUFB/roms/A9L.bin
# The lookups a run read that have no ledger entry, each with its details (any EEC-IV image)
printf '%s\n' '{"cmd":"run","seconds":3}' '{"cmd":"undefined","details":true}' | ./target/release/eec-bench <rom>
# Everything known about one table or curve, to define it from (`text` is Markdown)
printf '%s\n' '{"cmd":"run","seconds":3}' '{"cmd":"lookup_details","addr":"0x9160"}' | ./target/release/eec-bench <rom>
```

**Ledgers.** No strategy ledger is compiled into any binary. `eec-run` and `eec-bench` read the
ledger folder `--ledgers DIR` names; without it, the folder `EEC_LEDGERS_DIR` names (an empty value
means none), else the repository's `research/09-calibrations`, found above the current directory
or the executable, so they match A9L to GUFB when run from the repository. `--no-ledgers` reads
no folder. Either way a ledger beside the ROM file is read first (`<stem>.ledger.toml`, else
`ledger.toml` in its folder, else in the folder above a `roms` folder), so a repository image
finds its strategy's ledger with no folder at all. The tests read the repository folder at run time.

**The UI and ledgers.** The UI reads its library folders (File > Add Library Folder…, removed from
File > Library Folders; kept as `library = <path>` lines in `ui-settings`) and `EEC_LEDGERS_DIR`
at start-up. On a fresh install there is none: add `research/09-calibrations` to match the
repository's strategies. Opening a ROM reads the ledger beside it first; where there is none, the
UI writes one there, `<stem>.ledger.toml`: extending the library's ledger of the image's strategy,
else a base ledger from the image's bytes (with `<stem>.code.sig`), ready to be filled in by hand
or by an agent on eec-bench. A folder that cannot be written keeps the ledger for the session.
Every ledger read or written beside a ROM, and every library ledger, is recorded in a small index,
`ledger-index` in `~/Library/Application Support/eec-emu/` (or `$XDG_DATA_HOME/eec-emu/`), next to
`ui-settings` and the routines; `EEC_LEDGER_INDEX` names another file. A ledger the index knows is
found again for later copies of the same strategy even after its folder is no longer a library
folder. A click on the ROM chip shows the strategy, its vehicle, where its ledger is and what it
declares.
`eec-run <rom> --write-ledger` writes a ledger beside the ROM file and exits: `<stem>.ledger.toml`
extending the ledger of the image's strategy when the ledgers have one, else a base ledger from the
image's bytes (with `<stem>.code.sig`; `<stem>.group.toml` for 8065 code). It prints the path, and
never overwrites a file (`docs/plans/ledger-format.md` §14.12; eec-bench's `ledger_write` does the
same).

`eec-run` ends with `verdict: OK` or `verdict: FAIL <reasons>`. It exits with status 3 on FAIL and status 1 if the image cannot be loaded. 56 KB images with a short trailer (eecanalyzer's `X2P.bin` has +16 bytes) are mapped using the first 0xE000 bytes.

ROM images are Ford copyright and are **not** copied into this crate. Tests read them from `../research/09-calibrations/roms/` (the public images are in the repository); most skip an absent image, the strategy-identity tests fail instead. **Exception:** `testdata/A9L_lst.txt` is the OpenEEC SAD disassembly listing, and it contains the A9L code bytes. Keep this repository private like the rest of the corpus.

## Layout

| File | Role |
|---|---|
| `src/decode.rs` | Decoder + SAD-compatible disassembly |
| `src/cpu.rs` | Execution, flags, stack, interrupt entry, coarse state timing (T1) |
| `src/bus.rs` | 64 KiB map: zero register, SFR dispatch, RAM, write-protected ROM, A0-toggle odd word access, external input ports (0x0900-0x09FF) |
| `src/periph.rs` | Interrupt controller, master timer, watchdog, A/D, HSI, HSO, LSO (with change log), BIDI |
| `src/image.rs`, `src/bus65.rs`, `src/cpu65.rs` | Image classifier (8061 or 8065, and the bank of each file slot); the 8065 banked bus and execution (`docs/plans/eec-v.md` V1) |
| `src/cart.rs`, `src/dcl.rs` | The CART serial port of the 81C62/81C65; the DCL host end and client (`docs/plans/dcl.md`) |
| `src/sto.rs` | STO decoder: pulse classes (hyper/fast/slow/level) and trouble codes |
| `src/harness.rs` | Bench side: input models (OCC/FPM from the bench profile), KOEO inputs, key cycle keeping KAM, `run_seconds` |
| `src/tables.rs` | Lookup-routine discovery, live table cursor (with each lookup's call sites), table and curve definitions (from the strategy ledgers) |
| `src/details.rs` | Lookup details: for one table or curve, the layout, raw cells, call sites with their code and argument sources, the stores after each call and a ledger entry template, as data and as Markdown (the session's `lookup_details` and `undefined`, the UI's Copy button) |
| `src/ledger.rs` | Strategy ledgers (`research/09-calibrations/<STRATEGY>/ledger.toml`, format in `docs/plans/ledger-format.md`): identity, definition, profile and capabilities, read at run time (no ledger is compiled in). `src/toml.rs` is the TOML subset it shares with `defs.rs`; `src/sha256.rs` hashes member images |
| `src/library.rs` | Where the tools find ledgers: the repository's `research/09-calibrations` (found above the current directory or the executable), `EEC_LEDGERS_DIR`, and the app's own folder |
| `src/defs.rs`, `src/cycle.rs`, `definitions/` | Engine, hardware, vehicle and build definitions and their loader; the per-event combustion model (`docs/plans/engine-physics.md` EP0) |
| `src/identity.rs` | Strategy identity: a static walk of the code from the reset and interrupt vectors (jump tables, pushed return addresses, inline call arguments); strategy id = hash of the program reached (instructions, vectors, call arguments), calibration id = hash of the rest (jump-table cells included); scheme, verdict, fingerprint, code signatures. Groups the 113 public images into 53 strategy ids (`research/09-calibrations/strategy-identity.md`, `cargo run --release --example identity_groups`) |
| `src/routine.rs`, `routines/` | Routine parser and runner, built-in routines |
| `src/engine.rs` | Engine simulator (a 5.0 V8 in a Mustang, on a strategy's engine profile): crank signal, sensors, warm-up, output measurement, the ignition choice from the calibration, and the module's own readings (`A9lReadings`, through the dashboard profile) |
| `src/ignition.rs` | Crank angle and engine geometry; the TFI and EDIS-4/6/8 ignition modules (PIP, SPOUT or SAW decode, coil firings, IDM), tested without a ROM |
| `src/power.rs` | The ignition key and module power: key positions, spring return from Start, brown-out, unpowered time, and the run slot every run loop shares |
| `src/phase.rs` | The start phase from the strategy's RAM (`PhaseProfile` from the ledger), its fallback from the plant, and the phase history |
| `src/session.rs` | The command layer: a `Session` (machine, plant, table cursor, inputs, output history, calibration edits, snapshots, command log) driven by `Command`s that return plain data. Every front end goes through it; a saved command log replays to the same machine |
| `bench/` | `eec-bench`: JSON-lines CLI over the command layer, for scripts and agents (`bench/README.md`) |
| `ui/` | GPUI front-end (`cargo run -p eec-ui`) |
| `src/bin/eec-dis.rs`, `src/bin/eec-run.rs` | CLI tools |
| `tests/` | Oracle and semantic tests. `testdata/A9L_lst.txt` = OpenEEC SAD listing. |

## Behaviours established while building (also recorded in `research/08-emulator-notes/implementation-findings.md`)

1. **8061 vectoring does not clear PSW.I.** Every A9L ISR is `pushp … di; popp; reti` with no `ei`. That only works if I is still 1 inside the ISR. Nesting is gated by the I/O-status in-service bits; RETI ends the service level.
2. **SKIP (00) is a 1-byte opcode** that continues at addr+2. The skipped byte is a separate entry point (`stc; skip; clc` idiom).
3. **A/D register format** (from A9L Read_AD):
   - The A/D low register's low nibble holds the channel converted.
   - The value is `hi<<8 | lo&F0`, left-justified.
   - Completion is I/O status **bit 3**, which is polled. I/O status bit 2 = HSI ready.
4. **Short-index displacement is signed** (Ford text, confirmed by SAD's `[R22-5a]` rendering).
5. **Odd-address word access** to external memory is modelled as addr then addr^1 (A0 toggle). This is an INFERENCE from HWREF App. A-2, which describes the memory side. The observed uses (e.g. CBAZA `stw R56,[R54+21]` with R54 = 0x0940) target the I/O-like region at 0x0940+. Their real effect is not yet verified.
6. Strategies write to addresses inside the ROM window. A9L writes 0xC000 (commented "h/w switch for console?"). ANTI and all 8 CBAZA-set strategies write-complement-compare-restore the word at 0xE002, which is a probe for whether RAM is present there. These writes are ignored and counted for now.

## Known gaps / next steps

- **Timing:** state counts are coarse (T1). Transcribe Ford pocket guide C4–C10 per-mode tables. The port and timing reference, with the emulator's differences D1-D19 (planned, not built), is `research/05-hardware-io/io-timing.md` §9.
- **Engine model:** torque, airflow, manifold volume, heat and cold-fuel-loss constants are generic estimates tuned to plausible behaviour (idle ~750 RPM at ~30 % idle-air duty, warm-up ~7 min, a -7 °C start idles). Full-load torque is low: a WOT pull in second from 20 mph to 5500 RPM takes about 15 s (a real 5.0 takes about 5). The SPOUT edge sense at the connector is still open (`research/05-hardware-io/engine-sim-a9l.md` §10). Transient fuel (accel enrichment) units are not traced.
- **GUFB (A9L) and ANY1 (58665f2f) have ledgers with an engine profile.** The bench, engine, key cycle, codes and readings need a strategy ledger that declares them; other strategies get none of them until their ledger is written. X1L and CBAZA declare only `dcl`; the other public strategies have stub ledgers (identity, members, vehicles, features) that declare no capability. The OCC model is a bench invention that makes the output tests pass, not a model of the real circuit.
- **Ignition: TFI and EDIS-4/6/8 run on A9L, and native EDIS-6 on ANY1.** Phases E1-E3 of `docs/plans/ignition-edis.md` are done: the crank, geometry, TFI and EDIS models, and A9L through EDIS (Hphidres 0x9449 = 1; PIPsC 6 or 4 for a synthetic EDIS-6 or EDIS-4). Phase E4 (build plan `docs/plans/evidence/edis-e4/build-plan.md`) is done to step S9: ANY1 declares definition, cal, labels, key cycle, self-test (STO on HSO 9), bench, dashboard and engine, and runs on its own engine in the session and the desktop UI; T4J1, VET1 and ANTI have definitions. Gaps:
  - A synthetic EDIS-6 or EDIS-4 on A9L checks spark only: the fuel side stays A9L's eight injectors on two banks of four (`IoMap::inj_bank`) and its V8 calibration, and the engine constants stay the 5.0's.
  - ANY1 has no phase profile yet (E4 step S10); its other members' engine runs are not checked; the vehicle around its engine is the 5.0 Mustang's, and on it the driving routines stall at take-off. The other native EDIS strategies (VET1 and CZAW0 are EDIS-6, ANTI is EDIS-4, DZA1 is EDIS-8) need plant profiles (pin map, sensors, the 18 MHz crystal of W4D2 and DZA1, whose ledger name is `[machine] states_per_second`, reserved for EEC-V V4).
  - Many EDIS module parameters are UNKNOWN (PIP phase, LOS entry and exit counts, the low-RPM LOS taper, multi-spark limits, IDM per burst and polarity, IDM fault codes). They are defaults from the best-ranked source and the session's `engine` status lists them under `defaults`; the ones a source states but no scope has checked (read point, valid SAW range, multi-spark code, IDM widths) are listed under `unscoped`. Scope captures (phase E6) would settle them.
  - Not modelled yet: a "VR lost" fault (phase E5, with the fault switches of the ignition panel) and dwell (display in E5; a current-limit model needs scope item 10, phase E6).
  - EDIS firings are placed at an analytic crank angle, so the real module's tooth-decode error under acceleration is not modelled. A spark whose read point and firing angle fall in the same 1 ms step (above about 44° at 6000 RPM on EDIS-8) is decided at the next step and placed at its angle in the past, with its IDM edge.
  - The UI shows the ignition, its faults and readouts in the Engine tab; the firing strip is phase E5.
  Research: `research/05-hardware-io/edis.md`, `research/05-hardware-io/engine-sim-a9l.md` §5.6.
- **Beyond calibration:** C lifting checked against the emulator, aftermarket-style patches, and a custom ROM. Plan: `docs/plans/strategy-engineering.md`.
- **Pinout view:** a 60-pin connector view showing pin states, with controls to drive inputs. Planned, not started; see `docs/plans/pinout-view.md`.
- **Virtual dyno:** steady, sweep and inertia runs on an engine or chassis rig, with power correction, run records logging what the ECU did, and A/B compare. Planned, not started; see `docs/plans/dyno.md`.
- **UI:** the A9L and ANY1 self-tests run from the UI (STI switch, Key cycle ⌘K, trouble-code panel), the Engine tab starts and drives the simulator on either strategy's engine, and the Routines tab runs scripted drives and tests. Modern and Retro themes, a native menu bar, View > Units (Imperial, Metric, UK) and a definition tooltip on every term, register, bit, pin and readout (`ui/src/glossary.rs`); spec and status: `docs/plans/ui-polish.md`. Max runs at about 7-8× real time in a release build of the UI (about 1× in a debug build), about 6.5× while a routine runs, 5.6× with the Instruments window open as well.
- **Table definitions for other strategies:** A9L (GUFB) and ANY1 (58665f2f) have verified definitions, and T4J1 (CZAW0), VET1 and ANTI (GHAJ0) have theirs applied too (EDIS E4 step S1b: each ledger declares `definition` with a code signature, and its reference image looks up every defined table it reads with the defined column count under the census's part-load run, `tests/ledger_definitions.rs`): ledger entries for the 143, 146 and 138 lookups their census runs read (`research/05-hardware-io/{t4j1,vet1,anti}-definition/`), shown in the UI under plain names with the ROM's own terms in each entry's `note`; other ROMs show their tables raw (address, size, cells), and `undefined` with `lookup_details` (or the UI's Copy button) gives each one's details and a ledger entry template to define it from. Next: the same census and definition for other strategies, and building definitions with the tool itself (discovery, probes, remap, and an agent interface), not from public XDFs. Plan: `docs/plans/definition-workbench.md`; ledger format: `docs/plans/ledger-format.md`.
- **8065 (M8):** V1 is built; V2 (interrupts, timers, HSI, A/D, the I/O expander) and V3-V5 are planned (`docs/plans/eec-v.md`). P3M and the 112 KB / 256 KB images need V2 for the health verdict.
- **Designed, not built:** fault injection: wiring, output, engine hardware and module faults; re-baselined 2026-11-22, builds after the ignition switch and EDIS E4 S7 (`docs/plans/faults.md`), Xbox controller input (`docs/plans/controller.md`), engine physics after EP0 (`docs/plans/engine-physics.md`).
- **SFR+0x100 test programs** (`research/09-calibrations/roms/test-programs/sfr-0x100/`): these probe whether direct accesses to SFR addresses hit RAM at +0x100. The real-ECU answers are in `.xls` logs, which need a BIFF reader. They are the best ground truth for the SFR read-back model.
- Inferences / unknowns kept explicit in code:
  - HSO → interrupt mapping is now from Ford (bit 5 → HSO 1, channel F → HSO 2); channels A-E without bit 5 are UNKNOWN
  - ADC/SBB Z rule (result only; Ford contradicts itself)
  - HSI: which read pops the FIFO (0x0D), HSI0/HSI1 edge polarity (both edges by default), FIFO total 11 vs 12
  - in-service nesting model
  - odd word access (external inferred, register file unknown)
  - ST rule (MCS-96 style "any 1 before the last shift"; Ford's wording is ambiguous)
  - NORM's C flag (cleared)
  - divide-by-zero result (V=1, quotient all ones)
  - instruction timing (coarse T1)
