# Verification of the four DCL reports (koeo19200, koer, commands, pids)

Key: `verify`. I worked from branch `dcl-2` at `86a6ead`, in a detached worktree (`wt-verify`) that has since been removed. Nothing in any repo worktree was edited.

**Labels**
- FACT: a listing line, a ROM byte, or a saved run.
- INFERENCE, UNKNOWN, CONFLICT.
- "Model": a choice the emulator makes, not the ROM. Two such choices matter here: every A/D channel defaults to 0x200 counts (`periph.rs:300`), and the CART timing.

**Evidence** is under `/private/tmp/claude-501/-Users-matthew-Development-Personal/2885fd0b-b2a1-44ca-bb0d-be4f7d167239/scratchpad/dcl-resolve/verify/`:
- `x1l-raw.lst`, `za0-raw.lst`: my own `dclscan listing <img> 2000 ffff raw`.
- `harness/`: koeo19200's probe with one change, an `AD=ch:counts,...` environment variable applied at power-on.
- `harness-pip/`: the same probe, plus `PIP=rpm/ppr` (a square wave on HSI0).
  - Both `Cargo.toml` files point at `wt-verify/emulator`, which has been removed. To rebuild, recreate a worktree at `86a6ead` under that name.
- `runs/*.tsv`, `runs/trace-*.txt`: probe sweeps and traces.
- `bench/*.jsonl`, `bench/*.out.jsonl`: eec-bench scripts and their responses (built from `86a6ead`).

---

## 0. Verdicts

| Report | Verdict |
|---|---|
| koeo19200 | **X1L: confirmed.** I re-ran four policies over 21 phases at 19200 n4: the same split. **ZA0: overturned.** Every ZA0 result was measured with the self-test line requested from power-up (the model's 0x200 A/D default). With that line open, ZA0 loses frame numbers at 19200 and at 9600, the profile's own rate. The current host then restarts the module, and the "counting" host fails 21 of 101 phases (§1). The proposed host rule (arm frame N+1, do not count) still completes every ZA0 phase I ran. "ZA0 never restarts after 25 stops" and `koeo_release = "none"` were also measured with the line requested (§1.4). |
| koer | Confirmed: the dispatcher, the thresholds, the KOER code list at 2400, the "blocked until power-on" rule, and the CBAZA self-test CONFLICT. Two statements are overstated (§3.2): "the KOER list always ends in a re-init", and the stale-list trap as a general `dcl_koeo` hazard (it did not occur for KOEO). |
| commands | Confirmed: the error-bit setters (bits 7-9 are never set), the frame-0/frame-1 readers, the 46 target tables, the UART 05 handler and rule, the 80 handler, and the cal bytes. One label conflicts with pids (channel 11, §2). |
| pids | Confirmed: the table lengths, PID 25 → 0x1900 shift 11, PIDs 01/0F/10 through eec-bench, the CBAZA table identity, and that its ZA0 self-test trigger was not confounded. Overstated: ZA0 channel 11 as "EGO bank 1, FACT", and "every entry has a scale except one" (§4.4). |

---

## 1. ZA0 KOEO with the self-test line open: koeo19200's ZA0 half does not hold

### 1.1 Why the earlier ZA0 runs did not test DCL KOEO

**FACT (code).** ZA0's self-test request bit is Ree.7:
- `778a ldw R14,[R72+94]` reads 0x0114, the channel 11 A/D result.
- `7791 scall 7988`, `7793 jnc 7798`, `7795 jnb B1,R4e`, `7798 orb Ree,80`.
- So Ree.7 is set when the result is below 0x8BC0 (559 counts), or when command 25's flag R4e.1 is set.
- The dispatcher reads Ree.7 at `2bd9` and `2c1c`.
- The abort path `2ba7 jnb B7,Ree → 2b9e` re-initialises the module when the request goes away.

The model gives every channel 0x200 = 512 counts, which is below 559. So in every default-input ZA0 run, the self-test was requested from power-up:
- koer `H2`: `4111` at 0.022 s.
- commands `boot2a-ZA0`: R2a.6 is set at 0.21 s.

koeo19200's ZA0 probe used that default. Its "ZA0 never reaches the RAM test `4ecb`" follows from the code:
- `4111 jb B5,R2c,413a` skips the test once `4131 orb R2c,20` has run.
- The test is therefore once per power-up, and it had already run at boot.

**FACT (run).** With channel 11 = 1023, every ZA0 run enters `4ecb` 6.95 to 18.02 ms after command 25's flag. That is the minimum and maximum of `ram_test_ms − flag_ms` over all 2,360 rows of `runs/za0-sti1023-*.tsv`.

### 1.2 Sweeps with channel 11 = 1023

FACT (runs). The probe is koeo19200's. The boot time is 2 s + k × 7.919 ms, with k = 0..100 at 19200 and 9600, and k = 0..20 at 4800 and 2400. "Complete" means the full list `159 121 334 539 552 553 556 564 563`, equal to RAM 0x72A, with no restart for 3 s.

| Host word in a numberless frame | 19200 n4 | 19200 nE | 9600 n4 | 9600 nE | 4800 n4 / nE | 2400 n4 / nE |
|---|---|---|---|---|---|---|
| Nothing (today's `DclHost`) | **restart 101/101** | restart 58, complete 43 | **restart 89**, complete 12 | complete 101 | complete 21 / 21 | complete 21 (n4); 5 / 5 (nE) |
| Next frame's word, not counting (`PredictHold`, the host koeo19200 proposes) | complete 101 | complete 101 | complete 101 | complete 101 | complete | complete |
| Next frame's word, counting (`PredictCount`) | **restart 21**, complete 80 | complete 101 | complete 101 | complete 101 | complete | complete |
| The token always | complete 101 | complete 101 | complete 101 | complete 101 | complete | complete |
| Last frame number's word again (doncreat0r's adapter) | **restart 54**, complete 47 | complete 101 | complete 101 | complete 101 | complete | complete |
| Numberless frames per run (Nothing) | 2-4 | 0-3 | 0-2 | 0 | 0 | 0 |
| Max interrupt latency | 13.77 ms | | 13.75 ms | 0.21 ms | 0.19 ms | 0.19 ms (n4) |

Files:
- `runs/za0-sti1023-19200-4.tsv`, `-19200-E.tsv`, `-9600-4.tsv`, `-9600-E.tsv`, `-4800-{4,E}.tsv`, `-2400-{4,E}.tsv`.
- 2400 nE: the 12 s sweep (`-2400-E.tsv`) ended before the list arrived (`NONE` in every row, RAM list already complete). Re-run with 40 s over 5 phases (`-2400-E-40s.tsv`): complete in all 25 runs at 12.16 s.
- Default inputs, for contrast: `runs/za0-default-9600-4.tsv`, complete in 5 of 5 phases, no RAM test, latency at most 0.18 ms.

FACT (session, koeo19200's prototype host, built at `5131def` with its all-rate ledgers; `bench/c3-za0-stiopen-proto.jsonl`, `bench/c4-za0-stiopen-proto-19200.jsonl`). With channel 11 = 1023, `dcl_koeo` gives the full 9-code list:
- at 9600 in 36 blocks;
- at 19200 (after `dcl_baud 19200`) in 64 blocks, equal to RAM 0x72A.

So the proposed host itself, not only the probe's hold policy, works on ZA0 with the line open.

FACT (session, 86a6ead): `bench/b2-za0-stiopen.jsonl`. Steps: `set_ad 11 1023`, `dcl_attach`, `dcl_handshake` (9600), `dcl_koeo`. Result: **`module_restarted`**. So at 9600, the rate the profile labels FACT, the shipped session host fails once the line is open.

### 1.3 Why counting fails on ZA0

FACT, from the traces `runs/trace-za0-19200-4-predict-k2.txt` and `-hold-k2.txt`:
- Frame 0 is read in time. The RAM test starts 7.7 ms later (`172.742 ms`), and the frame-1 interrupt is held for 12.86 ms.
- **Two** wire frames go out with no number. The late handler reads the first one's IW1 as frame 1. The next handler run reads the second one's IW1 as frame 2.
- The counting host takes the two numberless frames as frames 2 and 3. It sends the token, then the parameter word `00 A0`.
- The handler files `00 A0` as frame 2, so the command is 00. 25 is not latched, and the module re-initialises (`2ba7 → 2b9e`).
- The hold host sends the frame-2 word (the token) in both numberless frames. The block latches 25, and only the frame-1 data enable is lost (the late handler reads `25 94` as frame 1).

This is the case koeo19200's own §8 caveat names: a numberless frame filed as frame 2 or later. Its claim that counting "also passed every run" is true only of X1L.

**Gap check.** `gap_after_frame` (the last frame number seen before the first numberless frame) over all 2,360 rows, every policy: 0 in 875 rows, 1 in 420, none (`-`) in 1,065. It is never 2 or more. koeo19200's premise that N is 0 or 1 therefore holds on ZA0 too. The hold rule is right in every phase I ran (FACT, runs).

### 1.4 After the list, and code reads, with the line open

FACT (runs `runs/za0-sti1023-after.tsv`, `-after-2400.tsv`; hold host, channel 11 = 1023). After the list, the host keeps sending 25 for 2 s, then switches to silent blocks, to 03, or to 26. In every case ZA0 re-initialises:
- **9600 nE** (3 phases): list at 9.15 s, 25 stops at 11.15 s, restart at 11.88 s. That is **0.73 s** after 25 stops, whether the host goes silent, sends 03 or sends 26.
- **2400 n4** (2 phases): list at 10.24 s, 25 stops at 12.24 s, restart at 13.58 s. That is **1.34 s** after, for all three modes.
- The code path is koer's `2ba7 jnb B7,Ree → 2b9e → 50ca` (listing, §2). Ree.7 drops once neither channel 11 nor R4e.1 requests the test.
- `50ca-50e7` (my listing) is X1L's `390c-3927` instruction for instruction: `call 2032`, then with R2a.6 `an2b R2a,bb; orb R2a,10`.
- FACT (run `bench/c3`, prototype host):
  - `dcl_command 3` after `dcl_koeo` → `module_restarted`;
  - 2 s later R2a = 0x10;
  - `dcl_handshake` works, and a second `dcl_koeo` returns no codes in 40 blocks, with R2a = 0x14 (KOEO blocked).
- The prototype is built at `5131def`, before `a11e361` added `not_finished`, so it answers `ok` with `codes: []`. On 86a6ead the same case on X1L answers `not_finished` (`b1`). Either way the session should say "blocked until power-on" from `test_flags` bit 4.

So **CBAZA's `koeo_release` is "restart", the same as X1L's.** koeo19200's "ZA0 never restarts" is an artefact of the requested line. A session `dcl_koeo` on ZA0 must therefore say the same as on X1L: the module restarts once 25 stops, and (`50db-50e7`, koer) KOEO is then blocked until power-on.

Code reads (command 26) with the line open (`runs/za0-sti1023-faults.tsv`):
- ZA0 gives 512 at 19200, 9600, 4800 and 2400, wire equal to RAM, in 3 of 3 phases each.
- No numberless frames.
- koeo19200's `faults` = all four rates holds for CBAZA (FACT).

### 1.5 What this changes in koeo19200's recommendations

- **CBAZA `koeo`.** All four rates are FACT only with the session host changed to the hold rule.
  - Today's host gives `module_restarted` at 9600 n4 in 89 of 101 phases (and in the session run `b2`), at 19200 n4 in 101, and at 19200 nE in 58.
  - The note koeo19200 wanted for X1L alone ("frames lose their number at ...") applies to CBAZA as well: 19200 n4/nE and 9600 n4.
- **The counting host is not an acceptable alternative.** It fails 21 of 101 phases on ZA0 at 19200 n4. Keep the hold rule (`last_id + 1`, not counted).
- **doncreat0r's rule.** It fails 54 of 101 phases on ZA0 at 19200 n4 (10 of 101 on X1L). That bounds the tester question further. It stays INFERENCE that a tester uses any of these rules.
- **`koeo_release` for CBAZA.** "none" was measured with the line requested. With the line open it is **"restart"** (§1.4).
- **Tests.**
  - The existing `every_cbaza_member_answers_at_the_profile_rates` passes only because the default A/D leaves the self-test requested.
  - Every CBAZA KOEO test must set channel 11 ≥ 559 counts before `dcl_attach`. koer's S5 shows this survives the attach.
  - Add a ZA0 numberless-frame case: 9600 n4, boot 2.0 s (k = 0), channel 11 = 1023. Nothing → restart; hold → complete. 19200 n4 at k = 2 separates the hold and counting rules.

---

## 2. Channel 11 on ZA0: pids says "EGO bank 1", koer and commands say "STI". The ROM decides both.

**FACT (code, `7988-79a8` and `778a-77b1`).** The classifier returns carry and R16 for the left-justified result R14:

| Counts (10-bit) | R14 | Carry (≥ 0x8BC0) | R16 | Ree.7 (self-test request) | Rea.7 |
|---|---|---|---|---|---|
| 856-1023 | ≥ 0xD600 | 1 | 0 | clear | 0 |
| 559-855 | 0x8BC0-0xD5FF | 1 | 1 | clear | 1 |
| 428-558 | 0x6B00-0x8BBF | 0 | 0 | **set** | 0 |
| 0-427 | < 0x6B00 | 0 | 1 | **set** | 1 |

- One A/D input carries two binary signals.
  - Ree.7 is the self-test request: dispatcher `2bd9` and `2c1c`, abort `2ba7`, and the self-test steps `4bab`, `4dca`, `5040`.
  - Rea.7 (`77a0-77ae`, toggle flag R27.3) is the same bit X1L derives from its own channel 11 with one threshold, 0xD5C0 (855 counts, X1L `595e-597c`). On ZA0, Rea.7 is read at `8842` into Ree.1.
- With the request clear, ZA0's Rea.7 threshold equals X1L's (855/856 counts). With the request set, it drops to 428.
- A second reader agrees. ZA0 `4e79-4e9b` reads 0x0114 again, passes it with `[Rfe+5c]` through `call 7266`, and compares the result with 0x6AC0, or with 0xD5C0 when R4e.1 (command 25) is set. The ROM shifts the threshold by request source, as it does in `7988`.
- INFERENCE: the self-test connector pulls the same pin down by a fixed step, and the ROM decodes both signals. What is wired to the pin is hardware, so UNKNOWN.
- So both labels are partial:
  - pids' "EGO bank 1 (FACT)" is overstated. What the ROM shows is "the Rea.7 input", and the EGO name is INFERENCE carried over from X1L.
  - koer's and commands' "STI = channel 11" is FACT for the request bit, but leaves out the second bit.
- **ZA0 PID 08 reads this channel** (table entry 8 = `14 01 86` → 0x0114, shift 6). A host sees the STI step in PID 08.
- **"Open = 1023" is one of two open bands.**
  - 559-855 counts is also "no request", but sets Rea.7.
  - pids' probe used 700 counts (`pidxref.rs:72`, channel c = 40 + 60c), which is the 559-855 band. So its ZA0 runs had the line open, and its "setting R4e.1 starts the self-test" is not confounded (FACT).
- The second channel goes through the same classifier: [0x0116], channel 4, `77b4-77d5`. Its carry goes to Ref.5 (readers `2ef7`, `2f34`, `4e9e`) and R16 to Reb.7. pids calls it "EGO bank 2". The same caveat applies, and what Ref.5 means is not traced.
- **Command 46 can drive the line.** ZA0's 46 target table at 0x5DC2 (bytes `0e01 0c01 1401 ...`) has entry 2 = 0x0114. commands' runs show 46 starting and ending the self-test.
- **Profile key.** Use one schema (koer's and commands' differ):

```toml
sti = { kind = "ad", channel = 11, result = "0x0114", request_below = 559, open = 1023, label = "FACT",
        src = "ZA0 778a-7798, 7988-79a8; dispatcher 2bd9/2c1c; abort 2ba7",
        note = "559-855 counts is also open but sets Rea.7 (77a0); the session uses 1023" }
# X1L
sti = { kind = "hsi", pin = 3, active = "low", label = "FACT", src = "X1L 3fdc-3ff7 (Rc8 = HSI ^ 8), 5a1e" }
```

  `dcl_attach` should apply `open` unless the user has set that input, as koer proposes.

---

## 3. Claims re-derived, per report

### 3.1 koeo19200

| Claim | Check | Result |
|---|---|---|
| No handler reads the baud byte | grep of `x1l-raw.lst` for `[R7a+96]`: `40eb stb`, `41be ldb`, `451f stb`. ZA0 `[R76+54]`: `5884 stb`, `59ab ldb`, `5d60 stb` | FACT, confirmed |
| The handler never reads IW0 | IW0 is only written (`40ce`, `419b`; ZA0 `5850`, `5988`). No `+900`/`+901` read in either image | FACT, confirmed |
| IW1 is read only for R34 ≤ 3 | `4167 cmpb R34,3; jgtu 4184`, then `4177 ldw R3a,[902]`, `417e an2b R3b,f`, `4181 stw [R38]` | FACT, confirmed |
| Frame 1 must be exactly 0xFFF | `41b1 ldw R42,[R7a+a2]; xrw R42,fff; je 41be; an2b R3c,3` | FACT, confirmed |
| R49.3 means "25 latched"; 0x2x commands run every frame | `4470 orb R49,8`, `41a0 an2b R49,f7`, `41a7 jb B5,R42,41af` | FACT, confirmed |
| Self-test → `375f` once per power-up | `2d88 jb B7,Ref,2db0`, `2d8e call 375f`, `2db0 orb Ref,80` | FACT, confirmed |
| X1L 19200 n4 policy table | `runs/x1l-19200-4.tsv`, k = 0..20: Nothing restarts 21/21; doncreat0r's rule restarts 2/21 (k = 9, 15); hold and token complete 21/21 | FACT, reproduced (koeo19200 had 10/101 for doncreat0r) |
| X1L restarts after 25 stops | `22e3-22f7`, `390c-3915` read. Session run `b1` (2400): R2a = 0x44 after the list; after the restart the handshake works | FACT, confirmed |
| ZA0: no numberless frames at any rate; restarts never; RAM test "not traced" | §1 | **Overturned** (measured with the self-test requested). With the line open: numberless frames at 19200 n4/nE and 9600 n4; a restart after 25 stops; the RAM test `4ecb` runs in every run |

koeo19200 also leaves out one thing the ROM decides:
- **After X1L's restart, KOEO is blocked until power-on.**
  - `3921 jnb B6,R2a; 3924 an2b R2a,bb; 3927 orb R2a,10` sets the "KOEO blocked" bit 4. Only the reset path clears it.
  - FACT (run `b1`):
  - after the restart, `dcl_handshake` and `dcl_baud 2400` work, but a second `dcl_koeo` gives `not_finished` after 60 blocks, with R2a = 0x14;
  - the restart happened during the 3 s silent `run`: `b1`'s `dcl_command` line failed on a missing `nibble` and sent nothing.
- So koeo19200's test 3 should also assert that a second `dcl_koeo` is reported as blocked (or `not_finished`) until `reset`.

### 3.2 koer

| Claim | Check | Result |
|---|---|---|
| X1L dispatcher `2329-2368` | ROM bytes at 0x2325 (my linear listing desyncs there): `2329 3f e2 2a` jb B7,Re2,2356; `232c 3a e2 03` jb B2,Re2 → `2332 20 34` sjmp 2368 (ret); `232f 39 e7 02` jb B1,Re7,2334; `2334 ldb R42,[R72+28]` = [0x1A8]; `2338 cmpb 8`; `233d jnb B2,R2a`; `2340 [R72+c0]` = [0x140]; `2349 jb B3,R2a`; `234c orb R2a,20`; `2351 push [R3a+2588]`; `2356 jnb B1,Re7`; `2359 jb B4,R2a`; `235e push [R3a+2576]` | FACT, confirmed (koer's listing folds the `2332` sjmp into "ret") |
| Speed thresholds | Cal words at 0xAD5C: `04ff b004 d007 e803 c800` → [ad5e] = 1200, [ad60] = 2000, [ad62] = 1000, [ad64] = 200 | FACT, confirmed |
| X1L KOER list at 2400 | `runs/x1l-koer-2400-pip1500.tsv` (my PIP harness, 1500 rpm, 3 per rev, token every block, 110 s): wire = RAM = `21 26 23 42 18 13 77 74`, no RAM test, no numberless frame, max latency 0.46 ms | FACT, reproduced |
| Re-init blocks the next test until power-on | `3918-3927` read; run `b1` (KOEO case) | FACT, confirmed |
| CBAZA KOEO with the line open restarts at 9600 | session run `b2` and §1 | FACT, confirmed |
| "The KOER list ends with the module re-initialising itself" | `3906 jb B3,Rdc,3930; 3909 jb B2,R2b,3930` returns **without** re-init when Rdc.3 or R2b.2 is set. Writers: Rdc.3 `3e09`/`3d97`; R2b.2 `2453`, `2d18` (inside `2d12`, called at KOEO entry `2d8b` and at `392a`), cleared at `3def` | **Overstated.** True in koer's run N; conditional in the ROM. The conditions are ROM-decided and were not traced |
| Stale-list trap makes `dcl_koeo` return a partial list | `b1` (86a6ead, 2400) and `c1` (prototype host, 19200): `dcl_faults`, then `dcl_koeo` with the engine stopped → the full list `22 26 23 79 85 87` both times (`c1`: 19 blocks; 24 blocks without the code read, `c2`) | FACT for KOER (koer run S4). **Not reproduced for KOEO** at 2400 or 19200. **koer's remedy is wrong by the code** (see below the table) |

**koer's remedy.** koer says to send one block of 26 before 25 to clear the stale flag. The code says this does not work:
- R49.2 ("list ready") is cleared only at `4506-4517`: at frame 0xF of a block whose **received** frame-2 command ([0x51C]) is 26.
- A 26 received in block N is **executed** in block N+1: `446b orb R49,10` requests a list.
- The background `22c3-22ce` (`jnb B4,R49; jb B2,R49; scall 2528; an2b R49,ef; orb R49,4`) then rebuilds the code list and sets R49.2 again.
- So one block of 26 before 25 ends with R49.2 set, which is the trap again. No wire sequence clears R49.2 without a 26 being executed after it.
- Label: FACT for the code path; not run.
- The fix is koer's other rule: stop only when `test_index` is at or past the code-output step (X1L 0x16 for KOER) and the wire list equals RAM. Drop the "26 first" step.

### 3.3 commands

| Claim | Check | Result |
|---|---|---|
| Error bits 7-9 never set | Every R35 value before the `4355` bit setter in `4059-452d`: 0xC (`4174`), 6 (`429f`), 5 (`42a8`), 4 (`42e1`), 0-3 (`43c4` + `incb`), 0xA (`4411`), 0xB (`4443`), 0xE (`44b1`). Whole-word writers: `2143`, `40f6`, `4350`, `6e81`, plus the byte writers `4138` and `44a4` | FACT, confirmed |
| Frame 0: only bit 0, one reader; frame 1: one reader | `[R7a+a0]` only at `4209`; `[R7a+a2]` only at `41b1`; ZA0 `[R76+46]` only at `59e3`, `[R76+48]` only at `599e` | FACT, confirmed |
| 46 target tables | X1L 0x4580: `1201 1001 1801 1a01 1401 0a01 0000 0c01 0000 1e01 0e01 0000 0000`. ZA0 0x5DC2: `0e01 0c01 1401 1601 1001 0601 1201 0801 0000 1a01 0a01 0000 0000` | FACT, confirmed |
| UART 05 | `5862 cmpb R33,5`, `5867-5873` store to `[R7e+eb]`/`[R7e+ec]`. R7e = 0x8CE with a signed displacement gives 0x8B9/0x8BA. `9e1f-9e32`: A ≠ 0 and B = 0xFF − A → `orb R93,10`. Cal 0xE75A = 0x0000 | FACT, confirmed |
| 80 | `4232 ldw R42,4040; stw [928]; pop R0; pop R0; sjmp 41f1` | FACT, confirmed |
| ZA0 silent-block limit | 0xFDAB = 0x0F | FACT, confirmed |

The STI-recovery and channel-11 statements are covered in §2. A gap: the effect of the UART 05 alternate values with the engine running is ROM-decided and can be run. commands says so itself.

### 3.4 pids

| Claim | Check | Result |
|---|---|---|
| X1L table: 36 entries; 0x4606 is a cylinder-count word table | Entry 36 at 0x4603 = `e0 00 00` ([00e0], FMEM). `5fd6 ldzbw R14,[Rfe+f]; sb2w R14,4; 5fde push [R14+4606]` → words 0x1900, 0x10AB, 0x0C80 for 4/6/8 cylinders. `4252-4258`: `decb; ml3b ×3; ad2w 459a` with no bound | FACT, confirmed |
| PID 0x25 → 0x1900, word, shift 11 | Session `bench/b4` entry: `{"at":"0x4606","addr":"0x1900","width":"word","shift":11}`, raw 0 in the model | FACT, confirmed (the value read there depends on hardware: UNKNOWN) |
| ZA0 table: 57 entries | 0x5E84-0x5E86 = `00 00 00` (PID 39), 0x5E87 is code (`call 5e87` at `53f2`). The 171-byte span hashes the same (`eb39bafaa46b`) in all 8 CBAZA images | FACT, confirmed |
| PID 01 = rpm/4; ECT/ACT at 136/564 counts → 94/41 | `bench/b4` (X1L, PIP 1500/3): PID 01 raw 375, 05 = 564, 06 = 136, 0F = 41, 10 = 94 | FACT, confirmed (375 is within pids' 374 ± 1) |
| ZA0 PID 08 = channel 11 | entry `14 01 86` | FACT. The name "IEGO1" is INFERENCE; see §2 |

Overstatements:
- **"Every entry has a name, unit and scale except one" is overstated.** Several scales the ROM decides are still INFERENCE in pids' own table:
  - the X1L EGRDC 100% point (the EVR output routine was not read);
  - ZA0's pulse-width tick factor (its HSO add was not read);
  - ZA0 PID 35's source [02d6] (writer not traced);
  - the X1L PID 03 factor (the scale of R3a at `542b`, not traced).
- Scales that do rest on outside facts are properly INFERENCE: VBAT volts (input divider), mph (pulses per mile), and Ford's names.

---

## 4. Contradictions between the reports, and what to adopt

| Topic | Reports | Resolution |
|---|---|---|
| `dcl_command 25` | koeo19200: allow at every rate. koer: refuse and point to `dcl_self_test` | FACT on both strategies with the line open: 25 must be in every block. Two blocks of 25 start a test, and the next block without 25 re-initialises the module, which then blocks that test until power-on. **Adopt:** no rate refusal; `dcl_command 25` runs, and its response decodes `test_flags` and says that the next command restarts the module. Refusing it would hide a ROM-decided path. (Whether to refuse is a design choice, not a FACT.) |
| `sti` key | koer: `{hsi=3, open=high}` / `{ad=11, open=1023, grounded_below=559}`. commands: `{kind, pin, active}` / `{kind, channel, result, request_below=0x8BC0}` | One schema, §2 |
| CBAZA `koeo_release` | koeo19200: "none" | Measured with the line requested. With the line open it is "restart", 0.73 s (9600) to 1.34 s (2400) after 25 stops (§1.4) |
| "N is 0 or 1"; counting also works | koeo19200 | N ∈ {0, 1} holds on ZA0 too. Counting fails on ZA0 (§1.3) |
| ZA0 channel 11 | pids: EGO bank 1. koer/commands: STI | Both, §2 |
| KOEO reference lists | pids: X1L `22 26 23 79 19 85 87`, ZA0 with 513 and no 563. koeo19200/koer: X1L `22 26 23 79 85 87`, ZA0 `... 556 564 563` | No conflict. The lists depend on the inputs: pids used 40 + 60c counts per channel (VPWR on channel 2 = 160 counts gives code 19/513); the others used 0x200. With channel 11 = 1023, ZA0's list is unchanged (§1.2). Tests must pin the inputs |

---

## 5. Still left open in the reports, though the ROM decides it

- **koer**
  - ZA0's exact KOEO/KOER speed limits. They are bounded by runs (200/350/500 rpm); the table at `73b4 call 71f2` was not read.
  - Dropping 25 during X1L steps 0x17-0x1A and ZA0 0x19-0x20.
  - The `3906` re-init conditions Rdc.3 and R2b.2.
  - `koer` rates not run (X1L 9600/4800; ZA0 19200/4800). KOER runs no RAM test (my 2400 run: latency 0.46 ms), so no numberless frame is expected. Still, run them before listing them as FACT.
- **koeo19200**
  - C3P1 and the other 19200-group strategies: not swept.
- **commands**
  - The UART 05 alternate calibration with the engine running.
  - What Ref.5 and Rea.7 do downstream (`8842`, `2ef7`, `4e9e`).
- **pids:** see §3.4.

These stay outside the ROM:
- what a Ford tester sends in a numberless frame, and at which rate it runs KOEO;
- what is wired to ZA0 channel 11 and channel 4;
- which memory answers at 0x1900;
- real CART timing (the phase counts are the model's).

---

## 6. Exact changes (consolidated)

**`[dcl]`, X1L (`research/09-calibrations/b35a6967/ledger.toml`)**
- `faults = [19200, 9600, 4800, 2400]`, FACT.
- `koeo = [19200, 9600, 4800, 2400]`, FACT, with the note "frames lose their number at 19200 n4/nE and 9600 n4 during the RAM test `375f-38aa`; complete in every phase with the session host's hold rule".
- `koeo_release = "restart"`, FACT (`5a18-5a21`, `22e3-22f7`, `390c`), and "KOEO then blocked until power-on" (`3921-3927`).
- `sti` as §2.
- `test_flags = "0x002A"`, `test_index = "0x01C7"`, `engine_flags = "0x00E2"`.
- `koer = [19200, 2400]` (FACT, runs).
- The commands report's keys (error word and lock, frame-0/frame-1 values, the override and exec addresses).
- `pid_count = 36`.

**`[dcl]`, CBAZA**
- `faults` and `koeo` as X1L. The `koeo` note now names 19200 n4/nE and 9600 n4.
- `koeo_release = "restart"`, FACT (`2ba7 → 2b9e → 50ca`; runs `za0-sti1023-after*.tsv`), and KOEO then blocked until power-on (`50db-50e7`).
- `sti` as §2.
- `test_flags = "0x002A"`, `test_index = "0x01E1"`, `engine_flags = "0x00E1"`.
- `koer = [9600, 2400]`.
- `pid_count = 57`.

**Session**
1. `DclHost`: in a silent-IW0 frame inside a planned block, arm frame `last_id + 1` without counting (the koeo19200 prototype). Doc comment: INFERENCE about testers; FACT that it completes every phase run on X1L, and on ZA0 with the line open (probe sweeps plus session runs `c3`/`c4`). Do **not** use the counting variant.
2. `dcl_attach` applies the profile's `sti` open level unless the user set that input. CBAZA: channel 11 = 1023.
3. Rate gates: none for 25/26 on either strategy.
4. `dcl_koeo` (or koer's `dcl_self_test`). Drop koer's "one block of 26 first" (§3.2):
   - Before sending, predict the test from `engine_flags` and `test_flags`. Report "blocked until power-on" when bit 4 (KOEO) or bit 3 (KOER) is set.
   - Report `numberless_frames`, and `release` from the profile.
5. `dcl_command 25`: as in §4.
6. `dcl.md` §3: remove the two rate rows and the "after the list" row. Rewrite the `not_finished` row: on both strategies, with the line open, a gap aborts the test and re-initialises the module. The row's ZA0 8-block example came from the requested line.

**Tests**
- Add `za0_numberless_frames_at_9600`: channel 11 = 1023, 9600 n4. The silent host restarts; the hold host gives the 9-code list.
- Add `za0_hold_vs_count_at_19200`: n4, k = 2. Count restarts; hold completes.
- Add `x1l_koeo_blocked_after_release`: `b1`.
- Every CBAZA test sets channel 11 ≥ 559 first; `every_cbaza_member_answers_at_the_profile_rates` must run with it set.
- Keep `cbaza_sti_default_starts_koeo` (koer test 7) as an explicit pin of the model default.
