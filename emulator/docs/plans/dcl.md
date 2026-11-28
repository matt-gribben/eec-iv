# DCL part 2: the DCL link from the session and eec-bench

**Status:** built 2026-11-21, branch `dcl-2` from main `8f1fc90` (main `fb7120a` merged in), merged to main `28cc065`, with the
part-2 research that settled what the first profile left open (§3). Part 1 (branch `dcl-model`, merged) built
the CART model (`src/cart.rs`) and the host end of the wire with a blocking client (`src/dcl.rs`),
proved against the `carthost` runs (`tests/dcl_*.rs`). Part 2 makes that client usable from
`session.rs`, and so from `eec-bench` (and later the UI and an MCP server), gated by a new ledger
capability, `dcl`, whose data is a `[dcl]` section of the strategy's ledger.

Labels as in the corpus: **FACT** (strategy code, a run log, Ford's HWREF, cited), **INFERENCE**,
**UNKNOWN**, **CONFLICT**. "Research" = `research/06-diagnostics/dcl-research/cart-register-map.md`;
"notes" = `research/06-diagnostics/technical-notes.md` §14.

## 1. What part 2 adds

| Piece | Where |
|---|---|
| Capability `dcl` and section `[dcl]` (with `[dcl.commands]`, `[dcl.error_bits]`, `[dcl.pids]`) | `src/ledger.rs`; `ledger-format.md` §4.19, §6.1 |
| `[dcl]` for the two strategies the research decoded: X1L (`b35a6967`, 81C62 group, 19200) and CBAZA (81C65 group, 9600), with the part-2 research (`resolved/`): every rate, KOER, the self-test line, every command, the error word, PID units and scales | `research/09-calibrations/{b35a6967,CBAZA}/ledger.toml` |
| The host's hold rule in frames with no frame number (§3.2), the silent host kept as an option | `src/dcl.rs` |
| The client steps any machine (`dcl::Machine`), so the session runs it through its own loop (plant, table cursor, STO harvest) | `src/dcl.rs` |
| Ten session commands, `dcl` in `info` | `src/session.rs` |
| The same commands over JSON | `bench/src/lib.rs`, `bench/README.md` |

Nothing else changes. No other strategy gets a profile. (Until scan-tool SC2, 2026-11-28, a session
that never attached the link ran exactly as before; since then a DCL strategy's board carries the
CART from the load and its self-test line is open, as on the real module, so its runs with no tool
plugged in see the strategy's CART writes land on the chip.) (Since 2026-11-23 nothing is built in, `ledger-format.md` §1.2: a session
finds X1L's or CBAZA's ledger beside the image or in its library folder. The UI finds it the same
way and shows the declared `dcl` capability as a tick on its identity card; it has no DCL panel,
`ledger-beside-rom.md` D19.)

## 2. Evidence for each command

"Resolved" = [`research/06-diagnostics/dcl-research/resolved/`](../../../research/06-diagnostics/dcl-research/resolved/README.md), the part-2 reports:
[`koeo19200.md`](../../../research/06-diagnostics/dcl-research/resolved/koeo19200.md), [`koer.md`](../../../research/06-diagnostics/dcl-research/resolved/koer.md), [`commands.md`](../../../research/06-diagnostics/dcl-research/resolved/commands.md),
[`pids.md`](../../../research/06-diagnostics/dcl-research/resolved/pids.md) and [`verify.md`](../../../research/06-diagnostics/dcl-research/resolved/verify.md), which overrides the other four where they
disagree.

| Command | Wire | Evidence | Label |
|---|---|---|---|
| Echo Module ID | UART 2400 8N2: `00×5 01 82 00 00 00 83`; reply `01` | X1L `40c9-40ce`, ZA0 `5850`; every handshake image (`dcl_catalogue.rs`) | FACT |
| Go CART | `00×5 01 04 00 00 00 05`; CCR 0x93 (19200) or 0x92 (9600) | X1L `40fa/4108`, ZA0 `5893/58a1`; research §4-§5 | FACT |
| Command block | IW1 of frames 0-3: `01 B0`, `FF 5F`, token, parameter; runs in the next block. Frame 0 is read only for bit 0, frame 1 must be exactly 0xFFF or no data slots go out | X1L `4123-4231`, `4209-420d`, `41b1-41bb`; ZA0 `59e3`, `599e`; research §6-§7; resolved `commands.md` §1; `carthost` logs matched frame for frame | FACT |
| Command table | 17 entries (code, handler); what each does, its arguments and its reply (`[dcl.commands]`) | X1L 0x452D, ZA0 0x5D6E (`runs/cmdtable.txt`, every CBAZA image); resolved `commands.md` §2 | FACT |
| Status bytes | IW1 of frames 4-B from a 16-word table of RAM addresses | X1L 0x4560, ZA0 0x5DA2 (research §6; ZA0's latch copy `591d-592e`, resolved `commands.md` §2) | FACT |
| Error word | status frames 6/7; every bit's setter and reader (`[dcl.error_bits]`); bits 7-9 are never set | X1L 0x528, ZA0 0x3CE; resolved `commands.md` §7, `verify.md` §3.3 | FACT |
| PID values | 41 (map) then 21; value = RAM byte or word from the PID table, shifted, 12 bits | X1L 0x459A (36 entries), ZA0 0x5DDC (57); every value equal to its RAM (`dcl_link.rs`); resolved `pids.md` §1 | FACT |
| PID names, units, scales | `[dcl.pids]`: what each PID's RAM is, from the code that writes it, and its scale from runs | resolved `pids.md` §2-§3, `verify.md` §2, §3.4 | FACT where the ROM decides it; INFERENCE for Ford's names and for scales that rest on hardware or on code not traced (§3.3) |
| Map row size | 13 PIDs (X1L), 6 (ZA0) | X1L `42a8-42c6`, ZA0 `5a81` | FACT |
| Set baud | 81, parameter = CCR bits 0-1 (the handler takes the low byte unmasked: 0x40 pauses, 0x80 resets every frame, so `dcl_baud` masks it) | X1L `451b-451f`; resolved `commands.md` §6 | FACT |
| Read codes | 26; codes as hex digits; at every rate | X1L `446b-451a` (code 15), ZA0 `5ce7-5d5b` (512); no handler reads the rate (resolved `koeo19200.md` §1, §6) | FACT |
| KOEO, KOER | 25 in every block. The flag is the DCL form of the self-test line; the dispatcher runs KOEO with the engine stopped and KOER with it running; the list goes out from the code-output step | X1L `4470`, `5a18-5a21`, `2329-2368`; ZA0 `5c5f`, `7795-7798`, `2bd3-2c28`; resolved `koeo19200.md`, `koer.md`, `verify.md` §1 | FACT |
| Pause | 80: CCR 0x40 (81 with parameter 0x40 also sets bit 6); the link comes back only through the strategy's init | X1L `4232`, ZA0 `5a0c`; resolved `commands.md` §5 | FACT |

## 3. What the ROM decides, what the host chooses, and what stays outside both

The rule: anything the strategy's code decides is FACT, read from the code or run on the model,
never UNKNOWN. Only what a real tester chooses to send (host side) and facts about the hardware
can be INFERENCE or UNKNOWN. Where neither the research nor a run settles a message and its reply,
the command is refused with a plain message naming what is not known.

Every CBAZA member, not only ZA0, answers the handshake, a code read and KOEO at 9600 with its
self-test line open (`tests/dcl_session.rs`), and the profile's tables are the same bytes in all of
them.

### 3.1 FACT: settled by the part-2 research

| Question | Answer | Evidence |
|---|---|---|
| KOEO and code reads at each rate | Both strategies answer at 19200, 9600, 4800 and 2400. No command handler reads the rate: the baud byte is read only to rewrite the CCR each frame. `[dcl] faults` and `koeo` list all four | X1L `41be`, `451f`, `40eb`; ZA0 `59ab`, `5d60`, `5884`; resolved `koeo19200.md` §1, §6; `verify.md` §1.2, §1.4; `dcl_session.rs` `faults_and_koeo_at_every_rate` |
| Frames with no frame number | KOEO runs an ALU and RAM test with interrupts off (X1L `375f-38aa`, 16.3 ms; ZA0 `4ecb-503b`). When it falls where a CART interrupt is due the handler runs late and one to four frames go out with IW0 a receive slot: X1L at 19200 nibble 4 (every phase), nibble E (62 of 101 phases) and 9600 nibble 4 (84 of 101); ZA0 with its line open at 19200 nibble 4 and E and 9600 nibble 4. Never at 9600 nibble E, 4800 or 2400. KOER runs no RAM test | resolved `koeo19200.md` §2, `verify.md` §1.2 (model runs: 101 boot phases per case); `dcl_link.rs` `numberless_frames_at_the_named_phases` |
| What the handler does with a host word in such a frame | It never reads IW0; it reads IW1 once per run and files it under the frame number it was building, so the word is taken as frame N and/or N + 1, N (the last number the host saw) being 0 or 1 in every run. Table below | X1L `4123-41af`, `4167-4181`, `4209-420d`, `41b1-41bb`; resolved `koeo19200.md` §3-§4, `verify.md` §1.3 |
| When command 25 stops | X1L and ZA0 re-initialise (CART back in UART mode) 0.25 s (19200) to 1.34 s (2400) after the last block that latched 25, whether the host goes silent, sends 03 or sends 26, and block that self-test until a power-on (`koeo_release = "restart"`). Not while the self-test line requests: the line and the command share one request bit (X1L Re7 bit 1, ZA0 Ree bit 7), so the line holds the test and `release` reads `held`. During ZA0 KOER step 0x21 the handler (`4dbc`) sets Rdf bit 5, which skips the request check (`2ba4`), and keeps it while cal `[R82+77]` is non-zero (1 in ZA0). X1L's steps 0x17-0x1A (handler `36a0`) set Re9 bit 5 likewise (`22fd`) but clear it at once when cal `[R7e+5a]` is 0, as in X1L (`36a3-36a9`) | X1L `22e3-22f7`, `22fa-2300`, `390c`, `3918-3927`; ZA0 `2ba7 → 2b9e → 50ca`, `50db-50e7`; step tables X1L `0x2588`, ZA0 `0x2E78`; resolved `koeo19200.md` §6, `verify.md` §1.4, §3.1; `dcl_session.rs` `restart_after_25_stops_and_koeo_blocked_until_power_on`, `the_requested_line_holds_the_self_test` |
| KOER | Command 25 with the engine running starts KOER (dispatcher on the engine flags: stopped → KOEO, running above the KOER speed → KOER, in between → nothing). ZA0 first checks the vehicle speed against a calibration limit and Re7 bit 7 (`2bf6-2c10`); either failing sets test-flags bit 3 (`2c2f`) and KOER is blocked until a power-on (`za0_koer_refused_above_its_speed_limit`); X1L sets no bit before KOER starts and aborts a running KOER instead (`2303-231d` → `22f7`: Re7 bit 7, or VSBAR `Rab` above cal `[Rf4+da]`). X1L at 1500 rpm sends 21 26 23 42 18 13 77 74 from 88.6 s after entry (step 0x16); ZA0 159 from 22.5 s (MAF at its power-on value, step 0x28) or 116 121 172 213 334 411 543 from 67.6 s (MAF in range, step 0x18). At every rate | resolved `koer.md` §2-§5; `dcl_session.rs` `x1l_koer_at_every_rate`, `za0_koer_at_every_rate`, `za0_koer_with_the_maf_in_range`, `self_test_branch_from_the_engine_flags` |
| A list left from a code read | After 26, X1L's list-ready flag stays set, so a later KOER sends its list as it fills. The session therefore takes a KOER list only at the code-output step with the wire list equal to the list in RAM. (koer's "send 26 first" would not clear it: verify §3.2) | X1L `4506-4517`, `22c3-22ce`; resolved `koer.md` §5.3, `verify.md` §3.2; `dcl_session.rs` `koer_after_a_code_read_is_whole` |
| ZA0's self-test line | A/D channel 11 (`[0x0114]`): below 559 counts it requests the self-test. The model's power-on value of every channel, 512 counts, is a request, so ZA0 self-tests at power-up unless the line is opened; the load opens it (1023, an open connector; scan-tool SC2) unless the user sets the channel before the module runs. The same input also gives the Rea.7 bit X1L takes from its own channel 11 | ZA0 `778a-7798`, `7988-79a8`; resolved `verify.md` §1.1, §2, `koer.md` §0; `dcl_session.rs` `cbaza_sti_default_starts_koeo` |
| Every command code | What each of the 17 does, its arguments and its reply (`[dcl.commands]`; `dcl_command` decodes the reply by it) | resolved `commands.md` §2 |
| The error word | Every bit's setter and reader; Go CART's 0xBC1F locks RAM execution (0x8C0F) and turns the 46 overrides off (bit 4) until command 01 | resolved `commands.md` §7; `dcl_session.rs` `command_replies_and_error_bits_decoded` |
| Command 46 | An A/D input override: 13 values written left-justified into the A/D result words the ROM table names, while bit 4 is clear and the host keeps streaming (ZA0 also needs its arm byte). On ZA0 an override of 0x114 starts and ends the self-test | resolved `commands.md` §3 |
| Commands 43 and 45 | Write RAM and call it from the background while the error word has no lock bit | resolved `commands.md` §4 |
| ZA0's UART command 05 | Stores a Keep-Alive Memory pair (A, B); with A != 0 and B = 0xFF − A a second set of calibration values is used for A power-ups (`uart05`) | ZA0 `5862-5877`, `9e1f-9e32`, `2087-20a4`; resolved `commands.md` §7a |
| How the link comes back from a pause | Command 80 (CCR 0x40), and command 81 with parameter 0x40 (CCR 0x70 on X1L, 0x50 on ZA0), set CCR bit 6 and stop the frames. No wire input resumes it; only the strategy's init: a power-on, or the self-test line (X1L HSI3; ZA0 A/D 11) through the self-test it starts. Released while KOEO or KOER runs, the strategy re-initialises; so the line works only while a request would start a test: with the engine stopped and KOEO not blocked (test-flags bit 4 clear), or with the engine running, KOER not blocked (bit 3 clear) and the line held until KOER runs (its entry conditions, X1L `233d-2347`, ZA0 `2bde-2bf1`: in the model's runs, PIP at 1500 rpm from power-on, KOER started 5.75-6 s after power-on). After any KOEO or KOER has ended, or between the KOEO and KOER speeds, only a power-on. `dcl_command` answers `paused` with the ways the module's state allows, and the commands that need the link refuse until then | X1L `22e3-2300`, `2329-2368`, `390c`; ZA0 `2b87-2ba7`, `2bd3-2c2f`, `50ca`; resolved `commands.md` §5; `dcl_session.rs` `command_80_pauses_and_the_ways_back`, `pause_after_koeo_needs_a_power_on`, `pause_with_the_engine_running`, `command_81_with_0x40_pauses` |
| The frame-1 enable value | Exactly 0xFFF (`FF 5F`), compared as a whole word | X1L `41b1-41bb`; resolved `commands.md` §1 |
| PID table lengths | X1L 36 entries, ZA0 57; past them the strategy reads bytes that are not PID entries (no bound check) | resolved `pids.md` §1, `verify.md` §3.4 |

What the late handler does with each word, by the frame it files it under (FACT, X1L code;
ZA0's handler has the same structure, resolved `koeo19200.md` §4):

| Word read as frame | Silent or bad parity | `00 A0` (bit 0 clear) | `01 B0` | `FF 5F` (0xFFF) | The token (`25 94`) |
|---|---|---|---|---|---|
| 0 | default block (command 00) → restart | no dispatch → restart | dispatch | dispatch | dispatch |
| 1 | default block → restart | no data slots this block | no data slots this block | data slots | no data slots this block |
| 2 | default block → restart | command 00 → restart | command 01 → restart | command FF → restart | command 25 |
| 3 | default block → restart | parameter | parameter | parameter | parameter |

### 3.2 INFERENCE: the host's choice in a frame with no frame number

What a Ford tester sends in IW1 of a frame that comes with no frame number is not in any source.
The session's host sends the words of frame N + 1 (N = the last frame number it saw) and does not
count the frame (`dcl::Numberless::Hold`, the default). This is a host-side choice, labelled
INFERENCE; the evidence that it is the rule that completes in every case is the model runs below
(FACT, 101 boot phases per case unless stated). "Complete" = the whole list, equal to RAM, and no
restart for 3 s.

X1L (resolved `koeo19200.md` §5):

| Host word in a numberless frame | 19200 n4 | 19200 nE | 9600 n4 | 9600 nE, 4800, 2400 |
|---|---|---|---|---|
| Nothing (the silent host) | restart 101 | complete 39, restart 62 | complete 17, restart 84 | complete |
| Bad parity | restart 101 | 39 / 62 | 17 / 84 | complete |
| `00 A0` | complete 26, restart 75 | complete 79, restart 22 | complete 93, restart 8 | complete |
| `01 B0`, `FF 5F`, the last word again, the last frame number's word again (doncreat0r's adapter) | complete 91, restart 10 | complete 101 | complete 101 | complete |
| The token always | complete 101 | complete 101 | complete 101 | complete |
| Next frame's word, counting the frame | complete 101 | complete 101 | complete 101 | complete |
| Next frame's word, not counting (the hold rule) | complete 101 | complete 101 | complete 101 | complete |

ZA0 with its self-test line open (resolved `verify.md` §1.2; 21 phases at 4800 and 2400):

| Host word in a numberless frame | 19200 n4 | 19200 nE | 9600 n4 | 9600 nE | 4800, 2400 |
|---|---|---|---|---|---|
| Nothing | restart 101 | restart 58, complete 43 | restart 89, complete 12 | complete 101 | complete |
| Next frame's word, counting the frame | restart 21, complete 80 | complete 101 | complete 101 | complete 101 | complete |
| Last frame number's word again (doncreat0r) | restart 54, complete 47 | complete 101 | complete 101 | complete 101 | complete |
| The token always | complete 101 | complete 101 | complete 101 | complete 101 | complete |
| Next frame's word, not counting (the hold rule) | complete 101 | complete 101 | complete 101 | complete 101 | complete |

Only the hold rule and the token-always rule complete everywhere; counting fails on ZA0 because two
numberless frames can follow frame 1, and the count then puts the parameter word where the
handler files frame 2's command (verify §1.3). The silent host stays available as
`"numberless": "silent"` on `dcl_koeo`, so its restart remains reachable (`dcl_session.rs`
`silent_host_restarts_the_module`, `dcl_link.rs` `numberless_frames_at_the_named_phases`). Other
evidence on the tester (FACT about those tools, INFERENCE about a Ford tester): babroval's capture
switches to 2400 baud before every KOEO, code read and PID read, so it never meets a numberless
frame; doncreat0r's adapter resends the last frame's word.

### 3.3 Decided by the ROM but not traced yet

The emulator runs the ROM, so in these cases the session does what the strategy does; the reports
did not trace why. None is UNKNOWN: each can be read from the code or run.

| Item | Where | What the profile and session do |
|---|---|---|
| ZA0's exact KOEO/KOER speed limits | table read at `73b4 call 71f2` (runs bound them: KOEO at 200 rpm, nothing at 350, KOER at 500) | `dcl_koeo` reads the engine flags the ROM sets, not the limits |
| What ZA0 does when 25 drops during KOER step 0x21 | the handler `4dbc` sets Rdf.5 (kept while cal `[R82+77]` is non-zero, 1 in ZA0), which skips the request check at `2ba4`; X1L's matching bit (Re9.5, steps 0x17-0x1A) is cleared at once in X1L (cal `[R7e+5a]` = 0). The model's KOER runs stay at the code-output step while the request holds, so step 0x21 was not reached | not tested; `release` reports the restart the code-output step gives |
| When the KOER end skips its re-init | `3906 jb B3,Rdc` / `jb B2,R2b` (writers `3e09`, `3d97`, `2453`, `2d18`) | not tested |
| What ZA0's alternate calibration values (UART 05) do with the engine running | readers `9f29-9f40`, `a22a`, `2805`, `842e`, `8b55`, `9f60` | `uart05` is reference only |
| What Rea.7 and Ref.5 do downstream | `8842`, `2ef7`, `2f34`, `4e9e` | named only as their sources in `[dcl.pids]` notes |
| PID scales resting on code not read | X1L EGRDC's 100 % point (its EVR output); ZA0's pulse-width tick factor (its HSO add); ZA0 PID 35's source `[02d6]`; X1L PID 03's factor (R3a at `542b`) | `scale_label = "INFERENCE"` |
| C3P1 and the other 19200-group strategies | not swept; under the hold host C3P1 sends its list at 19200 in the model (`dcl_link.rs`) | no profile |

### 3.4 UNKNOWN or INFERENCE: outside the ROM

| What | Why it is outside the ROM | Behaviour |
|---|---|---|
| What a real Ford tester sends in a frame with no frame number, and at which rate it runs KOEO | host side | the hold rule (§3.2), INFERENCE; the silent host on request |
| What a tester sends between blocks and how long it holds 25 | host side | INFERENCE: it holds 25 throughout (any gap aborts the test on both strategies, FACT); between session commands the host sends blocks with no command, so the module re-initialises once a self-test command returns |
| The operator's brake and goose during KOER | the driver | DCL carries no prompt; `test_index` in the response shows the step |
| What is wired to ZA0's A/D channels 11 and 4, and the self-test connector's levels | hardware | the session opens the line at 1023 counts; the EGO names of PIDs 08 and 1C are INFERENCE |
| Which memory answers at 0x1900 (X1L PID 0x25) and the other addresses past the PID tables | hardware (memory fitted) | `dcl_pids` refuses a PID past `pid_count` |
| Real 8061/CART timing | hardware: which boot phases lose a frame number on a module | the phase counts are the model's |
| Whether a module has the CART chip and transceiver fitted; which 81C62 design level | hardware | the CART is fitted from the load on a strategy with a DCL profile (scan-tool SC2); the first-level FLR rule stays off (part 1's choice) |
| Volts (VBAT, MAF), mph, the input dividers and the VSS pulses per mile | hardware | those scales are `scale_label = "INFERENCE"` |
| Ford's names for PIDs, error bits, command 46 and UART 05 | outside the ROM | names follow doncreat0r's list where it has one; what the ROM does with each is FACT |

Protocol outcomes that happen after the machine ran (no echo, no frames, the module restarted its
link, the link paused, a timeout, the list not whole) are answered `ok` with an `outcome` field,
never as an error: an error is not logged, and a command that ran the machine must be in the log
for a replay to match. Errors are kept for refusals made before anything runs (gate, link not
attached, wrong mode, paused link, bad argument, a self-test the strategy blocks or would not start).

## 4. Ledger: `[dcl]` and the `dcl` capability

Form B fields (ledger-format.md §4.19), all with `label` and `src`. The keys the capability needs:

| Key | v | X1L | CBAZA (read from ZA0) |
|---|---|---|---|
| `page` | address (0x0900 only: the page the model is proven on) | `"0x0900"` | `"0x0900"` |
| `cart_baud` | rate Go CART selects | 19200 | 9600 |
| `go_cart_ccr` | CCR value of Go CART (integer), with the reset and interrupt bits; reference only | 147 (0x93) | 146 (0x92) |
| `row_limit` | PIDs per frame row | 13 | 6 |
| `command_table` | address | `"0x452D"` | `"0x5D6E"` |
| `status_table` | address | `"0x4560"` | `"0x5DA2"` |
| `pid_table` | address | `"0x459A"` | `"0x5DDC"` |

Optional keys (§4.19 has the rules):

| Key | X1L | CBAZA |
|---|---|---|
| `uart_baud` | 2400 | 2400 |
| `faults`, `koeo`, `koer` | all four rates | all four rates |
| `koeo_list`, `koeo_end`, `koeo_width` | `"0x0382"`, `"0x0396"`, `"byte"` | `"0x072A"`, `"0x073E"`, `"word"` |
| `koeo_release` | `"restart"` | `"restart"` |
| `sti` | `{ v = "hsi", pin = 3, active = "low" }` | `{ v = "ad", channel = 11, result = "0x0114", request_below = 559, open = 1023 }` |
| `test_flags`, `engine_flags` | `"0x002A"`, `"0x00E2"` | `"0x002A"`, `"0x00E1"` |
| `test_index`, `koeo_steps`, `koer_steps`, `code_output` | `"0x01C7"`, `"0x2576"`, `"0x2588"`, `"0x239E"` | `"0x01E1"`, `"0x2E5C"`, `"0x2E78"`, `"0x2C68"` |
| `pid_count` | 36 | 57 |
| `error_word`, `exec_lock_mask`, `override_gate_bit` | `"0x0528"`, `"0x8C0F"`, 4 | `"0x03CE"`, `"0x8C0F"`, 4 |
| `exec_address`, `override_table`, `override_targets` | `"0x052A"`, `"0x052E"`, `"0x4580"` | `"0x03D0"`, `"0x0710"`, `"0x5DC2"` |
| `override_arm`, `override_arm_value`, `override_silent_blocks` | | `"0x064E"`, `"0xB2"`, 15 |
| `uart_commands` | `["0x82", "0x80", "0x04"]` | `["0x82", "0x80", "0x05", "0x04"]` |
| `uart05` | | `["0x08B9", "0x08BA"]` |
| `pause` | `["power-on", "sti"]` | `["power-on", "sti"]` |
| `frame1_enable` | `"0x0FFF"` | `"0x0FFF"` |

`[dcl.commands]` (17 entries each), `[dcl.error_bits]` (b0-b15) and `[dcl.pids]` (X1L 01-24, ZA0
01-39: name, unit, scale, sign, bits) complete the profile.

The capability requires the seven keys above, each FACT or INFERENCE, and a CCR value that selects
CART mode at `cart_baud` with the reset bit (HWREF §16-4.2.2: bit 3 changes only with a reset) and
the interrupt enable. `uart_baud` and `go_cart_ccr` are reference: the session sends the fixed Echo
Module ID and Go CART messages at 2400 baud and checks the frame rate against `cart_baud`. The rate
lists are reference too: the session runs code reads and the self-test at any rate, since no
handler reads it. A ledger that declares only `dcl` needs no `code.sig`: the signature serves the
related search, which the DCL gate does not use, and a signature would make the stub a related
candidate for other strategies' images (§14.7 changes).

UI tooltip: `No DCL profile for this strategy`. Session refusals use the one template (§6.4) with
the noun `a DCL`: `dcl_handshake needs a DCL profile, and this image's strategy is not b35a6967
(X1L) or CBAZA (CBAZA) (...)`.

## 5. Session and eec-bench commands

Every command is gated on `dcl` and is a [`Command`] variant: logged and replayed (except
`dcl_frames`, a query). The link (the CART, the host and its record of frames) lives in the
session state, so snapshots, restores and replays carry it. Times are emulated; all commands are
deterministic.

| Command | Fields | Does | Response |
|---|---|---|---|
| `dcl_attach` | | Plugs the host into the CART the board carries from the load (scan-tool SC2; the strategy set the CART up at start-up: X1L `2152`, ZA0 `216a`); the module runs on, and the host hears the wire from then. `reset` keeps the link | `link`, `sti`, `time_s` |
| `dcl_detach` | | Unplugs the host; the CART stays on the board and the machine runs on | `link` (`null`), `time_s` |
| `dcl_handshake` | | Echo Module ID (three tries, 1 s each), then Go CART; the host follows the frames to their rate. Refused once the strategy has the CART in CART mode | `outcome` (`unexpected_rate` when the frames come at another rate than `cart_baud`), `echo`, `baud`, `design_baud`, `link` |
| `dcl_send` | `bytes`, `listen_s` (UART mode) | Sends raw UART bytes at 2400, listens | `outcome`, `mode`, `sent`, `reply` [`{time_s, byte}`] |
| `dcl_send` | `words` (4, 12-bit or null), `rows`, `blocks` (CART mode) | Sends a raw block plan (the host adds parity) in `blocks` consecutive blocks | `outcome`, `mode`, `blocks` |
| `dcl_command` | `code`, `nibble`, `param` | One command in two blocks; refused if `code` is not in the strategy's command table, and for 81 (`dcl_baud`) | `outcome` (`paused` after 80), `handler`, `command` (`[dcl.commands]`), `received_echo`, `executing_echo`, `reply` (decoded by the command's reply kind), `self_test` (code 25: the flags and `release`: `restart`, `held` while the self-test line requests, `not_started`), `blocks` |
| `dcl_baud` | `baud` | Command 81 and the confirming status command | `outcome`, `baud`, `requested`, `received_echo`, `executing_echo` |
| `dcl_pids` | `pids` (one row, or rows) | 41 then 21; values decoded through the profile; a PID past `pid_count` is refused | `outcome`, `values` [`{frame, slot, pid, name, name_label, raw, value, unit, scale_label, bits, entry}`] |
| `dcl_faults` | | Command 26 in four blocks | `outcome`, `baud`, `codes` [`{hex, number}`] |
| `dcl_koeo` | `max_blocks`, `numberless` | Predicts the test from the flags (refused when blocked until power-on, or when the engine turns below the KOER speed), then command 25 in every block until the list is whole (KOER: at the code-output step, equal to RAM) | `outcome` (`not_finished`, `unexpected_test`), `baud`, `test`, `codes`, `blocks`, `accepted`, `ram_list`, `numberless`, `numberless_frames`, `release` (`held` while the self-test line requests), `self_test`, `sti` |
| `dcl_frames` | `last` | The last blocks the host recorded, decoded (query, not logged) | `blocks` |

Every response that ran the machine also has `message` (`null` when `outcome` is `ok`) and
`time_s`.

A block in JSON: `{ index, frames: [{ frame, baud, flr, tcr, slots: [{ from, word, wire, parity }] }],
status: { executing, received, error_word, error_bits, exec_locked, overrides_gated, dmr_base, rom_200a, sources } }`,
where `from` is `ecu`, `host`, `silent` or `both`, `error_bits` names each set bit of the error word
(`[dcl.error_bits]`), and `sources` names the RAM address each status byte came from (the profile's
status table).

`info` gains `dcl`: `null`, or `{ page, mode ("uart" or "cart"), ccr, baud, host_baud, blocks, frames, uart_bytes }`
(the link as the model has it; read from the session state, not the profile).

## 6. Later

The DCL UI (link panel, PID list, codes over DCL) is the scan tool's (`scan-tool.md`, built
2026-11-28): the Instruments window's Scan tool tab connects on the DCL link, reads the profile's
PIDs, the codes by command 26 with their descriptions, clears with `[dcl] clear`, and runs the
self-test by command 25, through the same resumable client the `dcl_*` commands use
(`src/dcl/task.rs`).
