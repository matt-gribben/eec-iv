# P7: the DCL data link of 1GAA (GTAS4) and BABY (7af4e252)

**Result.** Both images carry a working DCL link of the 19200-baud group, and both answer a tester
in the session on every part the profile declares: the UART handshake (Echo Module ID, Go CART),
CART frames at 19200 and after command 81 at 9600, 4800 and 2400, status, the code read (26), PIDs,
the clear (02), KOEO and KOER over DCL (25) at every rate, the restart once 25 stops, the pause
(80) and its ways back, and the scan tool on the link. The fragments are
[`p7-dcl.toml`](./p7-dcl.toml) (1GAA) and [`p7-dcl-baby.toml`](./p7-dcl-baby.toml) (BABY); the
runs are [`../runs/dcl/`](../runs/dcl/) (1GAA) and [`../runs/dcl/baby/`](../runs/dcl/baby/)
(BABY); the test is `emulator/tests/dcl_boa.rs`.

Labels: **FACT** = 1GAA's or BABY's bytes, code or a run cited; **INFERENCE** = reasoned, the
reason given; **UNKNOWN**. Every address is 1GAA's unless it says otherwise.

## 1. Method

- The 17-entry command table (code, handler) was found by its bytes: **1GAA 0x51B1, BABY 0x528F,
  ANY1 0x521B** (FACT). 1GAA's handlers equal C1A1's entry for entry (C1A1's table is also at
  0x51B1, research/06-diagnostics/dcl-research/runs/cmdtable.txt); BABY's are 1GAA's + 0xDE.
- 1GAA's DCL code was aligned with **X1L's** (b35a6967, the profiled 19200 group:
  `research/09-calibrations/b35a6967/ledger.toml [dcl]`), by a difflib alignment of instruction
  shapes over `eec-dis` linear listings (X1L 0x4000-0x478D, 1GAA 0x4C00-0x5438). FACT:
  - the external-interrupt handler 1GAA 0x4C6D-0x4E3F aligns instruction for instruction with
    X1L 0x4059-0x4208, except an 11-instruction insertion at 0x4D98-0x4DB7 (the code generator's
    restart for command 26, below);
  - the command handlers 0x4E40-0x50A1 align with X1L 0x4209-0x446A, every handler X1L's + 0xC37
    (80, 21, 41, 46, 02, 01, 24, 23, 22, 43, 45, 03); 27 and 81 are X1L's + 0xC84;
  - the code list (25 at 0x50A2, 26 at 0x512A) differs: X1L sends list **bytes**, 1GAA list
    **words** (0x50EA `ldw R3a,[R38++]`), and 1GAA's 26 takes its codes from a generator (0x25F2),
    two per frame, as ZA0's 26 does (`call 2e06`).
- **Short-indexed offsets are signed.** R7A = 0x0580 (start-up 0x2177, run: R72-R7C = 0x0180 ...
  0x0780), so `[R7a+0xAC]` is 0x0580 - 0x54 = **0x052C**. The status table confirms it: frames 6/7
  read 0x052C/0x052D, the bytes the code writes as `[R7a+0xAC]`. (X1L's R7A is also 0x0580 and its
  error word 0x0528 = `[R7a+0xA8]`.)
- BABY was traced through `align/1gaa_baby_linear.addr` and confirmed on its bytes: every DCL
  instruction maps (`[dcl]` addresses listed in the BABY fragment), and its tables are 1GAA's
  bytes at moved addresses (command, status, override and PID tables, the code table 0x2398, the
  step tables 0x271C/0x2736): FACT, byte compare. RAM is 1GAA's except the self-test step byte
  (BABY `ldb R38,[R72+0x79]` at 0x260E = **0x01F9**, 1GAA 0x01F5).

## 2. The trace, item by item (1GAA; BABY in its fragment)

| Item | Value | Label | Evidence |
|---|---|---|---|
| DCL switched on | [Rf6+8] = [0xCBF2] = 0x07 (BABY [0xCC8C] = 0x07) | FACT | 0x217F-0x2191: bit 1 -> R49 bit 1 (DCL on), bit 2 set -> no CART start; run: R49 = 0x62 on both |
| page | 0x0900 | FACT | every CART access is `[R0+0x09xx]` |
| UART start | CCR 0x9898 (2400) | FACT | 0x214D-0x2158 |
| UART messages | 0x82 echo, 0x80 pause, 0x04 Go CART | FACT | 0x4CD0-0x4D0E (X1L 40bc-40fa) |
| Go CART | CCR 0x93, baud byte 0x051B = 3, error word 0xBC1F | FACT | 0x4CF4-0x4D1C; run handshake: frames at 19200 |
| frame 1 enable | 0x0526 must be 0xFFF | FACT | 0x4DE8-0x4DF2 |
| command table | 0x51B1, 17 entries | FACT | 0x4E40-0x4E68 |
| status table | 0x51E4: frames 4-B = 0x528, 0x520, 0x52C, 0x52D, 0x530, 0x531, 0x200A, 0x200B | FACT | 0x5084-0x50A1 |
| row size | 13 | FACT | 0x4EC5 `ml2b R38,0xD`; PID map 0x061C, DMR map 0x054C |
| PID table | 0x521E, 36 entries; 0x528A is a cylinder-count word table | FACT | 0x4E78-0x4EB9; 0x6D38 |
| error word | 0x052C, bits as X1L's (R35 values at each setter) | FACT | 0x4F8C and its callers |
| execute lock | 0x8C0F; execute address 0x052E | FACT | 0x7B7A-0x7BAF; 0x5044 |
| overrides | table 0x0532, targets 0x5204 (13 A/D words), gate bit 4, no arm byte | FACT | 0x4EFE-0x4F2C, 0x7B4C-0x7B79 |
| A/D words | 0x10A ad2, 0x10C ad3, 0x10E ad1, 0x110 ad8, 0x112 ad9, 0x114 ad12, 0x116 ad10, 0x118 ad11, 0x11A ad4, 0x11E ad7 | FACT | run `ad_words` (channel n at 100 + 10n counts) |
| self-test list | 0x0382-0x03A9, 20 words; word f in IW(nibble), word f + 16 in IW(nibble - 1) | FACT | 0x50C7-0x5115 |
| code read (26) | the generator 0x25F2: the codes of the set bits of 0x0724 (code table 0x22C2, 75 entries), 111 when none, 512 alone when Rdb bit 6 (the KAM check failed, 0x479A) | FACT | 0x25F2-0x2639, 0x512A-0x519E, 0x4D98-0x4DB7; runs handshake (512), clear (118, then 111) |
| clear (02) | zeroes 10 bytes from 0x0724 | FACT | 0x4F67; run clear |
| self-test request | Re7 bit 1 = R49 bit 3 (command 25) or Rc6 bit 3 (HSI 3 low, debounced) | FACT | 0x6757-0x6760, 0x4BED-0x4C08 |
| dispatcher | engine flags 0x00E2: bit 7 KOEO, bit 2 nothing, neither KOER; test flags 0x002A: 6 KOEO running, 5 KOER running, 4 / 3 blocked | FACT | 0x236F-0x2412, 0x6303-0x6379, 0x4449-0x4458 |
| engine flags limits | bit 7 set below 100 rpm, cleared above 400; bit 2 set below 450, cleared at 600 (Ra6 = rpm x 4 against [Rfa+0x20], [Rfa+0x1E], [Rfa+0x1A], + [Rfa+0x1C]) | FACT | 0x6303-0x6379, cal 0x190, 0x640, 0x708, 0x258 (both images) |
| steps | step byte 0x01F5 (BABY 0x01F9); KOEO table 0x2646, KOER 0x2660; code output 0x2450 (KOEO step 0xA, KOER 0x16 and 0x20) | FACT | 0x2413-0x2418, 0x2538, 0x2408, 0x23F7, 0x2464 |
| release | the module re-initialises once 25 stops after the test started | FACT | 0x2383/0x443B (R10 = 0x900, call 0x2032); run koeo: CART back in UART mode (CCR 0x18), KOEO then refused (bit 4) |
| pause | command 80 CCR 0x40; back by a power-on or the self-test line's KOEO | FACT | 0x4E69; run pause |

### PIDs

All 36 entries are read from the table; each `src` names its RAM and the trace. FACT for 33.
**INFERENCE**: PID 04 (Rbc): FACT that it is a word added into the spark word at 0x5801 (stored
as 0x0258, quarter-degrees signed, research/05-hardware-io/edis-native/ANY1.md section 3); its
name as a spark term and the quarter-degree scale are INFERENCE from that sum and from its place
in the table (X1L's PID 04 is SAFTOT). What would confirm it: a `watch` of Rbc against the spark
word with the engine running, the other summand R52 traced. PID 17/18 mph scales assume 8000
pulses per mile (INFERENCE, as X1L's); the per-Hz figures are FACT from ANY1.md. PID 24 names
only bits 5 and 7 (the others are not traced on 1GAA).

## 3. Runs

1GAA in `runs/dcl/`, BABY in `runs/dcl/baby/` (the same scripts). Each `.jsonl` says on its first
line what it is for; the `.log` is beside it. They run with the scratch ledger copies the fragments
make (`runs/dcl/mkcopy.sh`, then `runs/dcl/run.sh 1GAA|BABY SCRIPT`), except `ad_words`, which
needs no ledger.

| Run | 1GAA | BABY |
|---|---|---|
| ad_words | the A/D word map above | the same |
| handshake | echo 1, 19200; 03 echoed (handler 0x50A1); codes 512; PIDs equal to RAM; KOEO not finished in 60 blocks (needs 91) | the same (03 handler 0x517F) |
| koeo | KOEO 159 121 335 522 539 226 565 556 558 629 566 576 in 91 blocks at 19200, = RAM, step 0xA; 3 s later the CART in UART mode; KOEO then refused (bit 4) | the same list in 91 blocks, = RAM, step 0xA; restart and block the same |
| rate_9600 / 4800 / 2400 | baud ok; codes 512; KOEO the same list in 42 / 23 / 13 blocks | the same, 42 / 23 / 13 blocks |
| koer, koer_9600 / 4800 / 2400 | engine plant warm at idle in Park: KOER 538 536 = RAM, step 0x16, in 480 / 241 / 123 / 63 blocks | the same list, step 0x16, in 480 / 241 / 122 / 63 blocks |
| clear | an open coolant wire at idle 60 s, mended, key cycle: 26 sends 118 (stored_codes 118); 02 zeroes 0x0724-0x072D; 26 sends 111 | the same (02 handler 0x5045) |
| scan | scan_links offers dcl live/codes/clear/self_test; connect 19200; live PIDs 1, 16, 17; codes 118 described; clear; codes 111; scan_self_test koeo **fails at 19200** (blockers); at 9600 it returns the list | the same |
| pause | 80 paused; HSI 3 grounded 2 s and released: link back in UART mode, handshake ok; 80 again: only a power-on named (KOEO blocked); reset: handshake ok | the same |

A slip caught by the runs: the first BABY fragment carried `koer_steps` 0x280C (the address
translated twice by the helper that moved 1GAA's values to BABY's). KOER over DCL on BABY then
reached step 0x16 with the list sent, but `dcl_koeo` never saw the code-output step in the wrong
table and the module re-initialised once 25 stopped (outcome `module_restarted`). With 0x2736
(BABY `0x24CD push [R3a+0x2736]`, entries 0x16 and 0x20 = 0x2526, read on BABY's bytes) every
rate passes; the logs in `runs/dcl/baby/koer*.log` are the corrected runs. Every other BABY value
was checked against BABY's bytes (tables compared byte for byte with 1GAA's, the mapped code read
with `eec-dis`).

## 4. What the profile needs

- The fragments: `[dcl]`, `[dcl.commands]`, `[dcl.error_bits]`, `[dcl.pids]`, appended to
  `research/09-calibrations/GTAS4/ledger.toml` (p7-dcl.toml) and
  `research/09-calibrations/7af4e252/ledger.toml` (p7-dcl-baby.toml).
- `[profile] capabilities`: add **`dcl`** to both. **`scan` is not needed**: the scan tool's DCL
  link is gated by `dcl` alone (`emulator/src/session/scan.rs` `scan_links`); `scan` is the SCP
  bus's profile. Code descriptions over the scan tool come from the ledgers' existing `[codes]`.
- The test `emulator/tests/dcl_boa.rs` relies on: capability `dcl`; the `[dcl]` keys `page`,
  `cart_baud`, `go_cart_ccr`, `row_limit`, `command_table`, `status_table`, `pid_table`,
  `pid_count`, `koeo_list`/`koeo_end`/`koeo_width`, `sti`, `test_flags`/`engine_flags`,
  `test_index`/`koeo_steps`/`koer_steps`/`code_output`, `koeo_release`, `pause`, `clear`, `koeo`,
  `koer`, `faults`; `[dcl.commands]` c02, c03, c25, c80; `[dcl.pids]` p01, p03, p05, p06, p09, p0b,
  p0d, p0f, p10, p11 (and the scan's p16, p17); and the ledgers' existing `faults` (`ect open`),
  `obd` (`stored_codes`) and `engine` capabilities.
- Checked before the merge: `cargo test --release -p eec-emu --test dcl_boa` with the session's
  registry pointed for the run at `emulator/target/fragcheck/dcl-p7` (`runs/dcl/mkcopy.sh`: each
  ledger with its fragment appended and `dcl` added): 6 of 6 pass (handshake, status, codes and
  PIDs against RAM; KOEO at every rate with the restart and block; KOER at every rate; a stored
  code read and cleared; the scan tool; the pause). The file reads the repository's ledgers, so
  it fails with "No DCL profile" until the fragments and the capability are merged.
- `tools/check_fragment.sh` on each ledger with its fragment: loads, reverify 73 checks pass.

## 5. Blockers

1. **The scan tool's KOEO over DCL at 19200 does not finish on these images.** The scan job asks
   for the self-test with no block bound of its own (`emulator/src/session/scan.rs` line 827:
   `dcl_self_test_request(&p, None, ...)`), so it gets `DEFAULT_DCL_KOEO_BLOCKS` = 60
   (`dcl_link.rs` line 18), about 8.5 s at 19200. GTAS4's KOEO (output-circuit checks and the
   driver-switch prompt) puts its list out after 91 blocks (run koeo), so `scan_self_test koeo`
   reports "the self-test's results did not come in time" (run scan). `dcl_koeo` with
   `max_blocks` 600 works at every rate, and so does the scan tool once the link is at 9600 (42
   blocks). Tried: the scan job's `max_s` (default 150 s) does not lift it, since the bound is in
   blocks. The fix is generic, in the session (bound the scan job's self-test by `max_s` or by
   the profile), and is outside this package (no emulator source edits). The test proves the scan
   tool's self-test at 9600 and says so.
2. **PID 04's name and scale** are INFERENCE (section 2, PIDs), not traced to a named variable.
3. **PID 24's bits** other than 5 (ACT) and 7 (ECT) are not traced.
4. KOER's list on the engine plant (538 536) is what the module stores at a steady idle with no
   operator action; whether a full KOER (brake, throttle) is reachable through the plant is not
   part of this package.
