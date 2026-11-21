# KOER over DCL (command 25 with the engine running): X1L and CBAZA

Key: `koer`. Date 2026-11-21. Branch `dcl-2` at `5131def`, in a detached worktree (removed at the end).
Nothing in the repo was changed.

Labels: **FACT** (listing line, ROM byte or a saved run log), **INFERENCE**, **UNKNOWN**, **CONFLICT**.

Evidence paths (all under `/private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/dcl-resolve/`):

- `koer-logs/x1l-full-raw.txt`, `koer-logs/za0-full-raw.txt`: `dclscan listing <img> 2000 ffff raw`.
  Lines marked `?` were not reached by the code walk. Short-indexed offsets of 0x80 and above are
  signed: `[R72+c0]` with R72 = 0x0180 is 0x0140.
- `koer-runs/<letter>-*.txt`: tracer runs. Each has one line per watched RAM change (sampled
  every 64 instructions) or PC hit (every instruction), and one line per CART block (frame
  numbers, status bytes, codes in list order).
  - `RING` lines are the last 400 PCs before a re-init.
  - The tracer's times are not the session's: its Go CART lands at 0.63 s, the session's at
    1.18 s. Below, times are also given from KOER entry.
- `koer-runs/S*.jsonl` and `S*.out.jsonl`: eec-bench scripts and their responses, through the
  session.
- `koer-tool/`: the tracer, `koertrace`. It is a crate on `eec-emu` with the raw `Cpu`, CART,
  `dcl::Dcl`, a PIP square wave on HSI0 and all A/D inputs at 0x200 (the session default).
  - It sends command 25 with `run_continuous`: two plans are always queued, so there is no
    silent block. `STOP_ON_CODES` + `TAIL` stops sending at the first block with codes.
  - The run lines are in `batch1.sh`, `batch2.sh` and `batch3.sh`.

## 0. CONFLICT first, because it changes the KOEO item

- **FACT.** On CBAZA the self-test input (STI) is **A/D channel 11**, read at `7988` (word
  [0x0114]). Below 0x8BC0 left-justified (10-bit 0x22F) it is read as grounded.
- The session's default A/D value is 0x200 (0x8000), so a CBAZA session starts KOEO at power-up
  by itself:

| Run | Inputs | Result |
|---|---|---|
| `H2` | Default A/D, command 03 only (no 25) | `2c1c → 2c22 → 4111` at 0.022 s; fills `159 121 334 539 552 553 556 564 563` |
| `H1` | Default A/D, command 25 | The same list goes out only because handler `5c5f` sends 0x72A whatever started the test |
| `H4` | Channel 11 = 0x3FF, command 03 | No self-test |
| `H3` | Channel 11 = 0x3FF, command 25, engine stopped, 9600 | KOEO at 3.21 s, then a re-init at 3.49 s (`2b9e → 50ca`); a frame in that block has no number (`frames [0-23…]`), as X1L KOEO at 19200 |

- Only channels 6, 8, 9, 10, 12 and 13 were also set high in the STI search: no change. The
  channel-6 change found in §4 is the MAF, not STI.
- So the CBAZA profile's `koeo = [9600]` FACT and the test `every_cbaza_member_answers_at_the_profile_rates`
  rest on an STI-started KOEO. With STI open, command 25 KOEO at 9600 restarts the module,
  the same host question as X1L at 19200. The KOEO item needs redoing with channel 11 = 1023.
- `S5`: `set_ad 11 1023` before `dcl_attach` survives the attach reset, so the session can do
  it.

## 1. Short answer (KOER)

- **FACT.** On both strategies, command 25 with the engine running starts the Engine Running
  self-test (KOER).
  - One dispatcher per strategy picks KOEO, KOER or nothing from two engine flags (§2).
  - KOER entry is 1.0 s after the first block that latches 25: X1L 9.141 s, ZA0 9.19-9.20 s in
    the tracer.
- **Runs.** KOER ran with the repo's own client host at these rates:
  - X1L: 19200 (Go CART rate) and 2400.
  - ZA0: 9600 and 2400.
  - All 8 CBAZA images in `eecanalyzer/CBAZA/`: 9600.
- **FACT.** KOER does not run the interrupts-off RAM test (`375f` never hit), and every frame of
  every block carried its number. The §14.7 caveat about frames with no IW0 does not apply to
  KOER.
- **FACT.** The module sends nothing in the data slots until the code output step. It then sends
  the whole list in every block until the test ends.

| | Codes start, after entry | Codes | Re-init, after entry |
|---|---|---|---|
| X1L, default inputs | 88.6 s | `21 26 23 42 18 13 77 74` | 409.5 s |
| ZA0, MAF in range (ch6 = 0x0C0) | 67.6 s | `116 121 172 213 334 411 543` | 349.0 s |
| ZA0, default MAF (0x200) | 22.5 s (short path) | `159` | 61.0 s |

- **FACT.** The KOER list ends with the module re-initialising itself even while 25 is still
  held. The CART goes back to UART at 2400 (CCR 0x18), and KOEO and KOER stay blocked until a
  power-on (§5.6).
- **FACT.** One block without command 25, at any point up to and including the code output
  step, also re-initialises the module (§5.2).

## 2. How the ROM chooses

### X1L (`b35a6967`), the dispatcher at 2329-2368

```
2329 jb  B7,Re2,2356        ; Re2.7 engine stopped     -> KOEO branch
232c jb  B2,Re2,ret         ; Re2.2 below run speed    -> nothing
232f jb  B1,Re7,2334        ; Re7.1 self-test request (STI or command 25), else ret
2334 ldb R42,[01a8]; cmpb 8; jnc ret        ; request held >= 1 s (1/8 s units)
233d jnb B2,R2a,ret                         ; R2a.2: 4 s after power-on
2340 ldw R42,[0140]; cmpb R43,18; jnc ret   ; >= 6 s after power-on (1/1024 s word)
2349 jb  B3,R2a,2365                        ; R2a.3: KOER blocked
234c orb R2a,20                             ; R2a.5: KOER running
234f scall 2369; push [R3a+2588]; ret       ; KOER list
2356 jnb B1,Re7,ret; 2359 jb B4,R2a,2365    ; R2a.4: KOEO blocked
235c scall 2369; push [R3a+2576]; ret       ; KOEO list
```

| Item | What it is | Label, evidence |
|---|---|---|
| Re7.1 | Set at `5a18`; cleared at `5a21` unless R49.3 (command 25 latched) or Rc8.3 (STI) | FACT, listing |
| R49.3 | Set by handler `4470`; cleared at the start of every CART interrupt at `41a0` | FACT, listing |
| Rc8.3 | Bit 3 of the HSI sample inverted (`3fdc-3ff7`): STI is HSI3, grounded = low. HSI pins 0xFF leave it open | FACT, listing and runs |
| [0x01A8] | Timer entry `41 a8 01 02 e7` at ROM 0x9335: counts while Re7.1 is set. Cleared at `8ee4` | FACT, ROM and runs |
| [0x0140] | Power-on timer, 1/1024 s | FACT, runs (`m141`) |
| Ra8 | 4 × rpm. PIP at 1500, 800 and 500 rpm (3 per rev) gave 0x1768, 0x0C7C and 0x07D0 | FACT, runs |
| Re2.7 | Cleared when Ra8 > 1000 ([ad62]) with PIP count >= 8 and Rb1 >= [ad5c]; set when Ra8 < 200 ([ad64]) (`55a2-55ce`). That is, clear above 250 rpm, set below 50 rpm | FACT |
| Re2.2 | Set when Ra8 < 1200 ([ad5e]); cleared when Ra8 >= 3200 (1200 + [ad60] 2000) (`55ec-5611`). That is, clear at 800 rpm and above, set again below 300 rpm | FACT |
| Step index | [0x01C7] (`246a`/`248f`) | FACT |
| Table at 0x2576 | KOEO from index 0. KOER from 0x2588 = index 9, so KOER step n is entry n + 9 | FACT |

KOER entries in the 0x2576 table (FACT, ROM words):

| KOER step | Handler |
|---|---|
| 0-21 | 3128 2380 31e1 3200 3226 3242 326e 32a6 32c1 32ea 3303 339c 33a8 33c3 3409 3425 3467 34eb 34f8 3515 3547 3566 |
| 22 | 239e (code output) |
| 23-26 | 36a0 ×4 |
| 27-30 | 36c7 36ee 3701 3906 (re-init) |
| 31-33 | 3625 239e 3906 |

### CBAZA (ZA0 and all members), the dispatcher at 2bd3-2c28: the same structure

| X1L | ZA0 | Evidence |
|---|---|---|
| Re2.7 | Re1.7 | FACT, `2bd3` |
| Re2.2 | Re1.2 | FACT, `2bd6` |
| Re7.1 | Ree.7, set at `7798` when STI reads grounded (`7988` returns no carry) or R4e.1 (command 25: set at `5c5f`, cleared at `598d`) | FACT |
| [0x01A8] >= 8 | [0x0150] high byte >= 4: a 1/1024 s word, so 1 s | FACT, `2bde`; runs `m151` |
| [0x0140] | [0x0122] | FACT, `2bea`; runs `m123` |
| R2a.5 | R2a.5 (`2c12`) | FACT |
| KOER table | 0x2E78 = index 14 of 0x2E5C | FACT |
| Step index | [0x01E1] (`2d50`) | FACT |

- ZA0 sets R2a.3 (KOER blocked) at `2c2f` before entry when `[Rf6+f]` >= 3 and Re7.7 is set,
  or when byte `[R78+fd]` > `[Rf6+72]` while cal byte `[Rf2+2]` != 0. X1L has the same checks
  inside the KOER guard at `2303-231d`, where they re-initialise. INFERENCE: the second check is
  a vehicle-speed limit.
- ZA0's rpm limits come from a table lookup (`73b4 call 71f2`). Runs bound them, with default
  inputs and STI open:

| PIP (V8, 4 per rev) | Result | Run |
|---|---|---|
| 200 rpm | KOEO | `M-za0-200rpm` |
| 350 rpm | Nothing | `M-za0-350rpm` |
| 500 rpm | KOER | `K` |
| 1500 rpm | KOER | — |

### The branch, run (FACT)

| Run | Engine | Result |
|---|---|---|
| `A` (X1L 19200) | 0 rpm | KOEO `235c → 2d88 → 375f`, then a re-init at 8.30 s (the known KOEO 19200 case) |
| `B` (X1L) | 500 rpm | 59 blocks with 25 accepted (`exec 37`); no `234c`, no `235c` |
| X1L | 1500 rpm | KOER |
| `E` (X1L 2400) | 0 rpm, PIP at 1500 rpm from 8.0 s during KOEO code output | Re-init at 8.09 s (`22e9 jnb B7,Re2 → 22f7 → 390c`) |
| `D` (X1L) | 1500 rpm, PIP stopped at 20 s, during KOER step 2 | For the next 4.8 s Re2 toggled only bits 0-1 (`91e6`/`9236`). Re2.7 never set, no re-init, step 2 ran on. The KOER guard `22fa-2327` has no rpm test |

## 3. What KOER sends over DCL (FACT, runs)

- Status frames 4/5 show `25` executing and received from the block after the first 25.
- The error word is 0xAC1F while the list is not ready, and 0xEC1F (bit 14) once it is. Bit 14
  is set by `44b1-44b4`, which runs only after R49.2.
- The list is the KOEO list: X1L bytes at 0x0382, ZA0 words at 0x072A. X1L sends it at `23b0`,
  which sets R49.2. Handlers `4470` and `5c5f` do not distinguish KOEO from KOER.

### X1L, 1500 rpm, default inputs

Runs `x1l-1500-19200-n4-long`, `F` (2400) and `N` (19200, held to the end). Entry was at 9.141 s.

| After entry (s) | Step | Event |
|---|---|---|
| 0 | 0 = 3128 | Entry |
| 0.01-8.0 | 1 = 2380 | STO code routine (`2395/2440`). INFERENCE: the engine ID code (cylinder byte [0xAFF7] = 6 feeds it) |
| 8.0-28.0 | 2 = 31e1 | 20 s |
| 28.0 | 3 | Posts 21, 26, 23 |
| 28.0-40.0 | 4-5 | Posts 42 |
| 40.0 | — | Index 5 → 0x0B (steps 6-10 skipped) |
| 40.0-56.0 | 0x0B-0x0D | Posts 18 at 56.0 |
| 56.0-72.0 | 0x0E-0x12 | Posts 13 |
| 73.5-88.5 | 0x15 = 3566 | 15 s; posts 77 and 74 |
| 88.5 | 0x16 = 239e | `23b0`: list ready |
| 88.6 | — | Every block from here carries `21 26 23 42 18 13 77 74` |
| 88.5-289.6 | 0x16 | STO output (`23d4` repeat at 89.5, `23e8` at 185.6, `23fd` at 289.6) |
| 289.6-409.5 | 0x17-0x1A = 36a0 | Four 30 s steps |
| 409.5 | 0x1E = 3906 | `390c` re-init (`N`, ring log). Codes were on the wire to the end: 2292 blocks |

- At 2400 (`F`) the codes are the same, 88.6 s after entry.
- Code meanings (INFERENCE, `research/06-diagnostics/tables.md` §8):

| Code | Meaning |
|---|---|
| 21 | ECT |
| 26 | MAF |
| 23 | TP |
| 42 | Rich |
| 18 | Timing/IDM |
| 13 | ISC rpm |
| 77 | Goose not performed |
| 74 | BOO not depressed |

- The last two are operator actions nobody did. INFERENCE: step 0x15 is the goose window,
  because 77 is posted at its end.

### ZA0, 1500 rpm, STI open, MAF channel 6 = 0x0C0 (runs `W`, `Y`)

Run `V-za0-ch*-0c0` set each channel to 0x0C0 in turn; only channel 6 removes code 159. Entry
was at 9.204 s.

| After entry (s) | Step | Event |
|---|---|---|
| 0 | 0 = 464e | Entry |
| 0.01-6.4 | 1 = 2c4a | STO code routine. INFERENCE: the engine ID code |
| 6.4-22.3 | 2 = 4704 | 16 s |
| 22.3 | 3-7 | Posts 116, 121 |
| 22.3-31.4 | 7 | Posts 172 |
| 31.4 | — | Index → 0x0C |
| 36.4-52.4 | 0x0E | Posts 213 |
| 57.4 | 0x10 | Posts 334 |
| 57.4-67.4 | 0x13 | Posts 411 |
| 67.4 | 0x14 | Posts 543; index → 0x18 = 2c68 (code output) |
| 67.6 | — | Every block from here carries `116 121 172 213 334 411 543` |
| 67.5-228.5 | 0x18 | STO output |
| 228.5-349.0 | 0x19 (4c50), then 0x20 (4d8a/4dbc/4dd2) | 120 s |
| 349.0 | 0x26 = 50c4 | `50ca` re-init (`Y`, ring log) |

Code meanings (INFERENCE, tables.md §9):

| Code | Meaning |
|---|---|
| 116 | ECT |
| 121 | TP |
| 172 | Lean |
| 213 | SPOUT |
| 334 | EGR |
| 411 | ISC low rpm |
| 543 | Fuel pump |

### ZA0 with default MAF (0x200): the short path

- **FACT.** `472e` (step 3) posts 159. `4740-474e`: when the last code is 159, R38 = 0x27; the
  index goes 03 → 27 → 28 (2c68, code output).
- After the code output comes table entry 55 = 50c4, then the re-init. `4ba1` (table entry
  49) was not reached on this path.
- Times after entry: codes from 22.5 s, `50c4` at 54.6 s, re-init at 61.0 s.
- `L` and `O-<member>` show the same on all 8 CBAZA images (re-init within ±0.02 s of each
  other); `I` shows it at 2400.
- The ninth CBAZA ledger member is not in `eecanalyzer/CBAZA/` and was not run.

## 4. Command 25 dropped (FACT, runs)

| Run | When 25 stopped | Result |
|---|---|---|
| `C` (X1L) | Mid-KOER, step 1 | Re-init 4.6 s later (`22fd/2300 jnb B1,Re7 → 22f7 → 390c`) |
| `J` (ZA0) | Mid-KOER | Re-init (`2ba7 → 2b9e → 50ca`) |
| `U` (X1L, 2400) | At the first block with codes | Re-init 2.2 s later (`22f7 → 390c`) |
| `P` (ZA0, short path) | At the first block with codes | Re-init 0.56 s later |
| `X` (ZA0, MAF in range) | At the first block with codes | Re-init 0.96 s later |
| `G`, `S1` (X1L) | `dcl_send` batches of 8; the gap between calls is one silent block | Re-init at the first gap |
| `S2` (X1L, session at 2400) | `dcl_command 25` (two blocks), then `dcl_command 03` | KOER starts (R2a = 0x24, step 1); the 03 command reports `module_restarted` |

- Not run: dropping 25 during X1L steps 0x17-0x1A or ZA0 0x19-0x20.
- In those steps X1L `36a0` sets Re9.5, which skips the `2300` request check. `36bf` and `36d1`
  then branch on Re7.1. INFERENCE: dropping 25 there moves to a later step rather than
  re-initialising at once. Settle it with a `STOP_ON_CODES`-style run that stops at index 0x17.

## 5. What the host must do

1. **Start KOER (FACT).**
   - Engine running: X1L at or above 800 rpm since start, and never below 300 rpm after that.
     ZA0 between 350 and 500 rpm with default inputs.
   - At least 6 s after power-on.
   - STI open.
   - Command 25 latched for at least 1 s.
2. **Hold it (FACT).** Command 25 in every block, with no gap and no other command, from then
   until the test ends. Each CART interrupt clears the request bit, and only a block whose
   latched command is 25 sets it again (§4).
3. **Know when codes are ready (FACT).**
   - Before the code output step the data slots are empty: X1L `447b jnb B2,R49 → 449a`; ZA0
     `5c6a`.
   - Ready is shown two ways: codes in IW(nibble)/IW(nibble−1), and error-word bit 14.
   - Empty blocks do not mean "no codes".
   - **Stale-list trap (FACT, `S4`).**
     - X1L clears R49.2 only when the incoming command is 26 (`4506-4517`).
     - After `dcl_faults`, a later 25 with the engine running sends the KOER list as it fills:
       `21 26 23` from 28 s after entry.
     - `dcl_koeo` stopped there on "two equal blocks" and returned `[21, 26, 23]`, with the
       ROM at step 5.
4. **Allow the time (FACT).**
   - Codes come 88.6 s after entry on X1L and 67.6 s on ZA0 (22.5 s on the short path).
   - The test runs on to 409.5 s and 349.0 s after entry.
   - In blocks:
     - X1L at 19200: 640 blocks to codes, about 2900 to the end.
     - X1L at 2400: about 80 to codes.
     - ZA0 at 9600: 245 to codes.
5. **Operator actions.**
   - FACT: the codes 74/77 show the ECU waits for brake and goose in fixed windows.
   - INFERENCE for which steps they are.
   - DCL carries no prompt. A tester can time them from entry, or read `test_index`.
6. **After the end (FACT).**
   - Every re-init (end or abort) keeps R2a bits 5/6 through `2032` (`2048-2053`), then:
     - X1L `3918-3927`: after KOER, `R2a = R2a & 0xDB | 0x18`; after KOEO, `& 0xBB | 0x10`.
     - ZA0 `50db-50e7`: the same.
   - Only the reset-vector path `2002 → 21b0 clrb R2a` clears bits 3/4.
   - Runs `C` and `J` read R2a = 0x18, then 0x1C.
   - So no second self-test happens without a power-on (`reset` or `dcl_attach`), and the link
     needs a new handshake.

## 6. The `[dcl]` profile and session changes

### Profile, Form B with `label` and `src`

| Key | X1L | CBAZA | Label |
|---|---|---|---|
| `koer` | `[19200, 2400]` | `[9600, 2400]` (9600 on 8 images, 2400 on ZA0) | FACT, runs |
| `test_flags` | `"0x002A"` | `"0x002A"` | FACT |
| `test_index` | `"0x01C7"` | `"0x01E1"` | FACT |
| `engine_flags` (stopped bit 7, below-run-speed bit 2) | `"0x00E2"` | `"0x00E1"` | FACT (X1L `55a2-5611`, ZA0 `736d-73cf`) |
| `sti` | `{ hsi = 3, open = "high" }` | `{ ad = 11, open = 1023, grounded_below = 559 }` | FACT (X1L `3fdc-3ff7`, `5a1e`; ZA0 `7988`, `7795`; runs `H1`-`H4`) |

Bits of `test_flags`, the same in both:

| Bit | Mask | Meaning | X1L | ZA0 |
|---|---|---|---|---|
| 2 | 0x04 | 4 s after power-on | `22e0` | `2b84` |
| 3 | 0x08 | KOER blocked | `2349`, `391e` | `2bf3`, `2c2f` |
| 4 | 0x10 | KOEO blocked | `2359`, `3927` | `2c1f`, `50e7` |
| 5 | 0x20 | KOER running | `234c` | `2c12` |
| 6 | 0x40 | KOEO running | `2db3` | `4134` |

The KOER list is `koeo_list`/`koeo_width`; no new list key is needed. FACT.

### Session

1. **`dcl_self_test` replaces `dcl_koeo`**, or `dcl_koeo` gains these fields.
   - Fields: `max_s` (emulated, default 450, max 900) instead of `max_blocks`.
   - Before sending anything, predict the branch from the ROM state: `engine_flags` and
     `test_flags`.
     - Stopped → `koeo`. Running and not below run speed → `koer`. Otherwise `none`.
     - Bit 3 or 4 set → blocked; refuse with "needs a power-on".
   - Apply the rate gate to the predicted test (`koeo` or `koer` list) as a refusal before
     anything runs, as the plan requires. The 1 s hold is short enough for the flags not to
     change in the normal case.
     - After the run, report the test the ROM actually ran (`test_flags` bit 5/6).
     - If it differs from the prediction, return `outcome` `"unexpected_test"`.
   - Send 25 with `run_continuous`.
   - Stop rule: stop only when the ROM's test is at its code output step or later and two
     blocks carry the same codes. "At the code output step" is X1L R49.2 set with `test_index`
     >= 0x16, or ZA0 R4e.5. Simplest: compare the wire list with `ram_list` and require
     `test_index` to have stopped changing for one block.
   - Also clear the stale list first: send one block of command 26 before the first 25 (X1L
     `4506-4517`). That is wire behaviour a tester could do; label it INFERENCE that a tester
     does.
   - Response fields: `test`, `test_index`, `codes`, `ram_list`, `blocks`, `accepted`,
     `codes_from_s`, `outcome`.
   - Say in the response that the module is still in the test. After the command returns,
     the next block without 25 re-initialises it (`S3`: R2a = 0x24 at step 22 after
     `dcl_koeo` returned).
   - Offer `until_end: true`: keep sending 25 until the ROM's own re-init. Report it as
     `outcome` `"ended"`, not `module_restarted`, when it comes at `3906` (X1L) or `50c4`
     (ZA0), that is with the step index on that step.
2. **`dcl_command` with 25**: refuse it and name `dcl_self_test`. Two blocks start KOER with the
   engine running, and the next command restarts the module (`S2`). `dcl_send` stays raw; its
   doc should say a silent block between calls ends a running self-test (`S1`).
3. **STI.** `dcl_attach` sets the profile's `sti` input open (CBAZA channel 11 = 1023) unless
   the user set it. Without that, a CBAZA session self-tests at power-up.
4. **The engine.** No profile has an engine. `set_pip_rpm` with 3 (X1L) or 4 (CBAZA) pulses per
   rev is enough, as all the runs above show. A `none` prediction names which flag (`engine_flags`
   bit 7 or 2) stops it.

### Test cases (deterministic)

1. `koer_x1l_2400`.
   - Steps: PIP 1500/3, attach, handshake, `dcl_baud 2400`, run 3 s, `dcl_self_test`.
   - Expect: `test` = `koer`; codes `21 26 23 42 18 13 77 74` equal to `ram_list`; about 83
     blocks; `test_index` 0x16; no restart. This is `S3` today.
2. `koer_x1l_19200_until_end` (slow, about 420 s emulated).
   - Expect: codes from block 734 (88.6 s after entry); `ended` at `3906`; R2a = 0x18 after.
3. `koer_cbaza_9600_each_member`.
   - Steps: channel 11 = 1023, PIP 1500/4.
   - Expect: `koer`, codes `[159]`; with `until_end`, `ended` 61.0 s after entry.
   - Add channel 6 = 0x0C0 on ZA0: codes `116 121 172 213 334 411 543`.
4. `koer_after_code_read_is_not_partial`: `dcl_faults`, then `dcl_self_test` on X1L at 2400. It
   must not return `[21, 26, 23]` (`S4` today).
5. `koer_aborts_on_a_gap`: X1L KOER started, one silent block. Expect `module_restarted`,
   R2a = 0x18, and `dcl_self_test` refused as blocked until `reset`.
6. `self_test_branch`: X1L at 0, 500 and 1500 rpm predicts `koeo`, `none` and `koer`; ZA0 at
   200, 350 and 500 rpm the same.
7. `cbaza_sti_default_starts_koeo`: ZA0, default A/D, command 03 only. R2a bit 6 is set and the
   list is in RAM. It pins §0 until `dcl_attach` sets STI open.

## 7. UNKNOWN (outside the ROM)

- **What a real tester sends between blocks, and how long it holds 25.** INFERENCE: it holds
  25 throughout, since any gap aborts on both strategies.
- **The operator's brake, steering and goose timing on a car.**

Everything else above was run or read from the ROM.
