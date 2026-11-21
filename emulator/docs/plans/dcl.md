# DCL part 2: the DCL link from the session and eec-bench

**Status:** 2026-11-21, branch `dcl-2` from main `8f1fc90`. Part 1 (branch `dcl-model`, merged) built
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
| Capability `dcl` and section `[dcl]` (with `[dcl.pids]`) | `src/ledger.rs`; `ledger-format.md` §4.19, §6.1 |
| `[dcl]` for the two strategies the research decoded: X1L (`b35a6967`, 81C62 group, 19200) and CBAZA (81C65 group, 9600) | `research/09-calibrations/{b35a6967,CBAZA}/ledger.toml` |
| The client steps any machine (`dcl::Machine`), so the session runs it through its own loop (plant, table cursor, STO harvest) | `src/dcl.rs` |
| Ten session commands, `dcl` in `info` | `src/session.rs` |
| The same commands over JSON | `bench/src/lib.rs`, `bench/README.md` |

Nothing else changes. No other strategy gets a profile, the built-in registry stays GUFB alone (so
the DCL commands work only after `ledgers {dir}` loads the research ledgers; the UI, which uses the
built-in registry, sees no `dcl` capability), and a session that never attaches the link runs
exactly as before.

## 2. Evidence for each command

| Command | Wire | Evidence | Label |
|---|---|---|---|
| Echo Module ID | UART 2400 8N2: `00×5 01 82 00 00 00 83`; reply `01` | X1L `40c9-40ce`, ZA0 `5850`; every handshake image (`dcl_catalogue.rs`) | FACT |
| Go CART | `00×5 01 04 00 00 00 05`; CCR 0x93 (19200) or 0x92 (9600) | X1L `40fa/4108`, ZA0 `5893/58a1`; research §4-§5 | FACT |
| Command block | IW1 of frames 0-3: `01 B0`, `FF 5F`, token, parameter; runs in the next block | X1L `4123-4231`; research §6-§7; `carthost` logs matched frame for frame | FACT (code, model runs) |
| Command table | 17 entries (code, handler) | X1L 0x452D, ZA0 0x5D6E (`runs/cmdtable.txt`, every CBAZA image) | FACT |
| Status bytes | IW1 of frames 4-B from a 16-word table of RAM addresses | X1L 0x4560, ZA0 0x5DA2 (research §6) | FACT; that ZA0's entries mean what X1L's do is INFERENCE |
| PID values | 41 (map) then 21; value = RAM byte or word from the PID table, shifted, 12 bits | X1L 0x459A, ZA0 0x5DDC (research §7); every value equal to its RAM (`dcl_link.rs`) | FACT |
| PID names | PID 01 engine speed; X1L 05-0B the A/D inputs | research §6, §7; doncreat0r's list (notes §14.6) | INFERENCE |
| Map row size | 13 PIDs (X1L), 6 (ZA0) | X1L `42a8-42c6`, ZA0 `5a81` | FACT |
| Set baud | 81, parameter = CCR bits 0-1 | X1L `451b-451f`; run 81/00 → 2400 | FACT |
| Read codes | 26; codes as hex digits | X1L `446b-451a` (code 15), ZA0 `5ce7-5d5b` (512); `carthost` logs at 2400, `dcl_link.rs` at the design rate | FACT (code, model runs) |
| KOEO | 25, sent in every block; the codes of the self-test list | X1L `4470` (list 0x382, bytes), ZA0 `5c5f` (list 0x72A, words); `self_test_over_dcl` | FACT that the list goes out; INFERENCE that the flag starts the self-test |

## 3. What stays UNKNOWN, and what the emulator does there

The rule: where the research has no run and no code reading for a message and its reply, the
command is refused with a plain message naming what is not known. The emulator never guesses.

Every CBAZA member, not only ZA0, answers the handshake, a code read and KOEO at 9600 in the model
(`tests/dcl_session.rs`), and the profile's tables are the same bytes in all of them.

| UNKNOWN | Behaviour |
|---|---|
| KOEO over DCL at 19200 baud on X1L. The outcome depends on what the host sends in a frame that arrives with no frame number (the self-test's RAM test holds the CART interrupt off); what a real tester sends there is UNKNOWN (research §14.7) | X1L's `[dcl] koeo` lists only 2400 baud. `dcl_koeo` (and `dcl_command` with code 25) at any other rate is refused: "dcl_koeo: what this strategy sends for the self-test at 19200 baud is not known; it is known at 2400 baud (dcl_baud)" |
| KOEO and code reads at rates the research did not run (ZA0 at 19200, 4800 or 2400 for KOEO; either strategy at 4800 for codes) | Refused the same way, from the `faults` and `koeo` rate lists, for `dcl_faults`, `dcl_koeo` and `dcl_command` with code 26 or 25. `dcl_send` stays the one raw path: it sends the words it is given, and when the token word (IW1 of frame 2) is 26 or 25 at such a rate (or 25 with the engine turning) its response says so in `unknown` |
| KOER over DCL (command 25 with the engine running): no run, no code reading | `dcl_koeo` and `dcl_command` with code 25 are refused while the engine turns: "dcl_koeo: what this strategy does with the self-test with the engine running (KOER) is not known, and the engine is turning (...)". Turning = the session's PIP input is on (`set_pip_rpm`, or the engine plant turning), or the RAM PID 01 reads through the strategy's PID table (X1L 0x00A8, ZA0 0x00AC) is not zero; that this RAM is the engine speed is INFERENCE. In the model it stays non-zero for a few seconds after PIP stops |
| What a self-test that has not sent its whole list means | `dcl_koeo` stops after `max_blocks`; when no two consecutive blocks carried the same non-empty list by then, the outcome is `not_finished` (never `ok` with no codes). Each call is a run of its own, and between calls the host sends blocks with no command; what a self-test makes of that gap is the model's (ZA0 at 9600, calls of 8 blocks: `not_finished` four times, the list on the fifth) |
| Most bits of the DCL error word, command 46, ZA0's UART command 05, the frame-1 enable value 0xFFF | Shown raw; `dcl_command` sends any code in the strategy's table and shows the reply words undecoded |
| How the link recovers from command 80 (pause) | `dcl_command` sends it if asked and reports an outcome that is not `ok`. Model runs (X1L, at 19200 and at 2400): `timeout`, the frames stopping and the CART staying in CART mode (CCR 0x40, X1L `4232`; ZA0 `5a0c ldw R42,4040`). `reset`, or `dcl_detach` and `dcl_attach`, start again |
| What a tester sends once the self-test list has come (X1L) | Nothing more: after `dcl_koeo` the host sends blocks with no command. Model runs (X1L at 2400): the link stays in CART mode for over a second, then the module restarts it (UART mode, so the next command answers `module_restarted` and a new `dcl_handshake` is needed). Code reading (research §14.7): at the end of the self-test X1L re-initialises (`22e3-22f7`, `390c-3915`) when command 25 is not the latched command. Whether a real module restarts depends on what a real tester keeps sending, which is UNKNOWN. ZA0 at 9600 answers a status command straight after `dcl_koeo` in the model runs |
| Whether a given module has the CART chip and transceiver fitted; which 81C62 design level | The CART is fitted only on `dcl_attach`; the first-level FLR rule stays off (part 1's choice) |
| PID names, units and scales beyond the INFERENCE names | Raw 12-bit values and the table entry (address, width, shift) read from the ROM; no unit, no scaling |

Protocol outcomes that happen after the machine ran (no echo, no frames, the module restarted its
link, a timeout) are answered `ok` with an `outcome` field, never as an error: an error is not
logged, and a command that ran the machine must be in the log for a replay to match. Errors are
kept for refusals made before anything runs (gate, link not attached, wrong mode, bad argument).

## 4. Ledger: `[dcl]` and the `dcl` capability

Form B fields (ledger-format.md §4.19), all with `label` and `src`:

| Key | v | X1L | CBAZA (read from ZA0) |
|---|---|---|---|
| `page` | address (0x0900 only: the page the model is proven on) | `"0x0900"` | `"0x0900"` |
| `uart_baud` | 2400; optional (a strategy that starts in CART mode has none); reference only | 2400 | 2400 |
| `cart_baud` | rate Go CART selects | 19200 | 9600 |
| `go_cart_ccr` | CCR value of Go CART (integer), with the reset and interrupt bits; reference only | 147 (0x93) | 146 (0x92) |
| `row_limit` | PIDs per frame row | 13 | 6 |
| `command_table` | address | `"0x452D"` | `"0x5D6E"` |
| `status_table` | address | `"0x4560"` | `"0x5DA2"` |
| `pid_table` | address | `"0x459A"` | `"0x5DDC"` |
| `faults` | rates with a code read behind them | `[19200, 2400]` | `[9600, 2400]` |
| `koeo` | rates with a KOEO run behind them | `[2400]` | `[9600]` |
| `koeo_list`, `koeo_end`, `koeo_width` | the self-test list, and the end the sending loop bounds it with | `"0x0382"`, `"0x0396"` (`44ad`), `"byte"` | `"0x072A"`, `"0x073E"` (`5c88`), `"word"` |

`[dcl.pids]`: `p<hex> = { v = "<name>", label, src }`, names only (INFERENCE).

`faults` and `koeo` may be UNKNOWN (no `v`): the command is then refused at every rate.

The capability requires every key but `uart_baud`, `faults`, `koeo`, `koeo_list`, `koeo_end`,
`koeo_width` and `[dcl.pids]`, each FACT or INFERENCE, and a CCR value that selects CART mode at
`cart_baud` with the reset bit (HWREF §16-4.2.2: bit 3 changes only with a reset) and the
interrupt enable. `uart_baud` and `go_cart_ccr` are reference: the session sends the fixed Echo
Module ID and Go CART messages at 2400 baud and checks the frame rate against `cart_baud`. A ledger that
declares only `dcl` needs no `code.sig`: the signature serves the related search, which the DCL
gate does not use, and a signature would make the stub a related candidate for other strategies'
images (§14.7 changes).

UI tooltip (later): `No DCL profile for this strategy`. Session refusals use the one template
(§6.4) with the noun `a DCL`: `dcl_handshake needs a DCL profile, and this image's strategy is not
b35a6967 (X1L) or CBAZA (CBAZA) (...)`.

## 5. Session and eec-bench commands

Every command is gated on `dcl` and is a [`Command`] variant: logged and replayed (except
`dcl_frames`, a query). The link (the CART, the host and its record of frames) lives in the
session state, so snapshots, restores and replays carry it. Times are emulated; all commands are
deterministic.

| Command | Fields | Does | Response |
|---|---|---|---|
| `dcl_attach` | | Fits the CART at the profile's page and plugs in the host, then a power-on reset (the strategy sets the CART up only at start-up: X1L `2152`, ZA0 `216a`). `reset` keeps the link | `link`, `time_s` |
| `dcl_detach` | | Removes the CART and the host; the machine runs on | `link` (`null`), `time_s` |
| `dcl_handshake` | | Echo Module ID (three tries, 1 s each), then Go CART; the host follows the frames to their rate. Refused once the strategy has the CART in CART mode | `outcome` (`unexpected_rate` when the frames come at another rate than `cart_baud`), `echo`, `baud`, `design_baud`, `link` |
| `dcl_send` | `bytes`, `listen_s` (UART mode) | Sends raw UART bytes at 2400, listens | `outcome`, `mode`, `sent`, `reply` [`{time_s, byte}`] |
| `dcl_send` | `words` (4, 12-bit or null), `rows`, `blocks` (CART mode) | Sends a raw block plan (the host adds parity) in `blocks` consecutive blocks | `outcome`, `unknown` (`null`, or the refusal `dcl_command` would give for the token in `words[2]`: 26 or 25 at a rate the profile has no run for, 25 with the engine turning), `mode`, `blocks` |
| `dcl_command` | `code`, `nibble`, `param` | One command in two blocks; refused if `code` is not in the strategy's command table, for 81 (`dcl_baud`), and for 26 and 25 at a rate the profile has no run for | `outcome`, `handler`, `received_echo`, `executing_echo`, `blocks` (each with its `status`) |
| `dcl_baud` | `baud` | Command 81 and the confirming status command | `outcome`, `baud`, `requested`, `received_echo`, `executing_echo` |
| `dcl_pids` | `pids` (one row, or rows) | 41 then 21; values decoded through the profile | `outcome`, `values` [`{frame, slot, pid, name, name_label, raw, entry}`] |
| `dcl_faults` | | Command 26 in four blocks (refused at a rate not in `faults`) | `outcome`, `baud`, `codes` [`{hex, number}`] |
| `dcl_koeo` | `max_blocks` | Command 25 in every block until the list repeats (refused at a rate not in `koeo`, and with the engine turning) | `outcome` (`not_finished` when the list did not come in two blocks alike within `max_blocks`), `baud`, `codes`, `blocks`, `accepted`, `ram_list` (the list in RAM, from `koeo_list` to `koeo_end` or the first zero) |
| `dcl_frames` | `last` | The last blocks the host recorded, decoded (query, not logged) | `blocks` |

Every response that ran the machine also has `message` (`null` when `outcome` is `ok`) and
`time_s`.

A block in JSON: `{ index, frames: [{ frame, baud, flr, tcr, slots: [{ from, word, wire, parity }] }],
status: { executing, received, error_word, dmr_base, rom_200a, sources } }`, where `from` is `ecu`,
`host`, `silent` or `both`, and `sources` names the RAM address each status byte came from
(the profile's status table).

`info` gains `dcl`: `null`, or `{ page, mode ("uart" or "cart"), ccr, baud, host_baud, blocks, frames, uart_bytes }`
(the link as the model has it; read from the session state, not the profile).

## 6. Later

The DCL UI (link panel, PID list, codes over DCL) goes in the UI polish's S9 feature homes.
