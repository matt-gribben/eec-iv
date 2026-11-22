# CQAB1 (XDT2): interrupts, timers and HSO, traced from the image

**Summary**

1. Thirteen priorities have live vectors: 0-7 (injectors), 9 (HSO9), 17 (INT pin), 18 (HSI0), 30 (tick, code 0x16) and 39 (code 0x1F). The masks 0x02FF / 0x8040 / 0x04 enable exactly these (17 only after a companion-chip probe succeeds). [CQAB1-07, -37, -38]
2. Priority 9 is enabled but never raised. The only code that would arm HSO9 sits behind `cmpb R0,0; je` and never runs, so HSO9 is never driven. [CQAB1-26]
3. The tick re-arms itself at entry time + 187 ticks and is the regular watchdog service, but only while the background-alive counter R77 is non-zero. [CQAB1-13, -14, -49]
4. Twelve CAM slots are reserved at start-up: slot 2n for injector n, 0x11/0x13 for HSO8, and 0x15/0x17, which are never used again. The alternate timer and the timed A/D are unused. [CQAB1-29, -30, -42, -46]
5. The tick ISR runs an expander handshake (LSO A = 0xE4, wait for LSI A = 0x64) with no timeout. The emulator's echo model answers 0xE4, so the tick never returns. The boot checks and the background conversions pass under that model. V2 needs a per-command LSI model for this image. [CQAB1-16, -17, -64]
6. Open question 8 is settled: the bank-0 ROMBANK sites are inline-argument bytes decoded as code. The one reachable `rombank 0` is a data read in the memory-read diagnostic service. [CQAB1-54, -55]

Labels and evidence for every number below are in [`CQAB1.tsv`](./CQAB1.tsv); the claim id is given in brackets. The `verified` column records the independent re-check: confirmed, corrected or disputed.

## Members

| Member | Size | File order | Bank map used | Checksum | Notes |
|---|---|---|---|---|---|
| `eec-v/eecanalyzer/CQAB1/XDT2.BIN` | 114,688 | [8, 1] | file 0x00000-0x0DFFF = bank 8, 0x0E000-0x1BFFF = bank 1, each at 0x2000-0xFFFF | code checksum sums to 0 (eec-dis) | only member; 1997 Explorer 5.0, automatic (catalogue) |

The map is eec-dis's own loader result. [CQAB1-01]

## How the code was walked

- A recursive walk driven by `eec-dis`, from the reset vector, all 80 vector words (both banks), the background task table and three further dispatch tables. [CQAB1-08]
- Inline arguments are skipped. Several look-up helpers read 2, 4, 7 or a counted number of bytes after the call. A walk that ignores them runs into data; that is how the census found bank-0 ROMBANKs. [CQAB1-09, -55]
- Result: 30,940 instructions, no illegal opcode. It includes all 9,092 PCs that `eec-run` executed in two 5M-step runs. The runs only show reachability; they do not model 8065 interrupts. [CQAB1-08]
- No BANK1-3 opcode occurs, so every SFR reference found runs in register bank 0. No ALT-prefixed instruction occurs. [CQAB1-57, -58]
- The RAM base pointers (Rd4 = 0x0280 ... Ree = 0x1680) are loaded by 8:23de. Short-index offsets are signed bytes, so `[Rd4+82]` is 0x0280 - 0x7E = 0x0202, not 0x0302. RAM addresses below use that rule. [CQAB1-71]

Boot path: `8:2000 nop; di; jump 24c3`, then `8:24c3 ldw R20,176` (SP = 0x0176) and `call 20b8`. [CQAB1-02]

Start-up also clears 0x0B and 0x0C, sets 0x11 = 0x11 (data and stack bank 1) and sets IOS b4 (memory expansion). [CQAB1-76] The background loop is a table dispatcher at 8:24ca. It calls 73 tasks from the table at 1:6462 in turn, setting R77 = 0xFF before each one. [CQAB1-10] Task 8:2505 ends each pass. [CQAB1-11]

## 1. Vector tables

Both banks carry a full table. Bank 8 holds ROMBANK 1 trampolines; bank 1 points at the handlers directly. [CQAB1-03..06]

| Prio | Source | 8:2010+2p | Bank-8 entry | 1:2010+2p | Real handler | Kind |
|---|---|---|---|---|---|---|
| 0-7 | HSO0-HSO7 | 2073 ... 2096 | `rombank 1; jump` stub k | 803d, 8042, 8048 ... 8066 | stub → 1:806a → 1:7eb8 | live (injectors) |
| 8 | HSO8 | 2072 | lone RETEI | 64f4 | — | lone RETEI (masked) |
| 9 | HSO9 | 209b | `rombank 1; jump 84da` | 84da | 1:84da | live vector, never raised |
| 10-16 | HSOA-F, HSI FIFO half | 2072 | lone RETEI | 64f4 | — | lone RETEI |
| 17 | INT pin | 20af | `jb B5,Ra8; retei; rombank 1; jump 89db` | 64f5 (same test) | 1:89db | live, gated by Ra8 b5 |
| 18 | HSI0 pin | 20a0 | `rombank 1; jump 6507` | 6507 | 1:6507 | live |
| 19-29 | I/O, HSO 0x10-0x15 | 2072 | lone RETEI | 64f4 | — | lone RETEI |
| 30 | HSO code 0x16 | 20a5 | `rombank 1; jump 6551` | 6551 | 1:6551 | live (tick) |
| 31-38 | HSO 0x17-0x1E | 2072 | lone RETEI | 64f4 | — | lone RETEI |
| 39 | HSO code 0x1F | 20aa | `rombank 1; jump 8038` | 8038 | 1:8038 | live |

Handler detail:

| Prio | Handler | Services | Schedules next | Re-arms itself | 0x05 | Ends |
|---|---|---|---|---|---|---|
| 0-7 | 1:803d (`pushp; clrw R58`) or 1:8042+6(k-1) (`pushp; ldzbw R58,k`), then 1:806a `scall 7eb8; popp; retei` | reads timer (retry form), byte 0x18 | end of injector pulse n into reserved slot 2n, command n (pin low, no T); or code 0x9F at timer + 0x2710 if the end is out of range [CQAB1-20, -21] | no (the next start comes from the HSI0 path) | no | RETEI at 1:806d |
| 9 | 1:84da: `pushp; push 6a8c` | never runs: nothing arms HSO9 with T [CQAB1-26] | (would write HSO9 high, slot 0x15, then low, slot 0x17) | no | no | via 1:6a8c |
| 17 | 1:89db | companion chip at 0x0F00/0x0F01 (1:9c25); acknowledges 0xFC/0xFA to 0x0F00 [CQAB1-53] | none | no | no | `popp; retei` at 1:8aff-8b00 |
| 18 | 1:6507 | HSI FIFO: time 0x0E then data 0x0D, while IOS b2; HSI mask 0x0C; timer; LSO/LSI A-D [CQAB1-18, -19] | injector starts (0xA0+n / 0x20+n), HSO8 (0x28/0x08) [CQAB1-23, -24, -27] | no | 1:7bea (via 1:77ed), when R8d b3 is set [CQAB1-48] | via 1:6a8c; or `popp; retei` at 1:6506 if no data |
| 30 | 1:6551 | timer at entry → 0x0202; LSO 0x02; IOS b2 → FIFO drain; expander; 0x0C80 window; DUCE [CQAB1-13..16, -53] | itself: code 0x96 at [0x0202] + 0xBB [CQAB1-14] | yes | 1:656f, only while R77 > 0; 1:7bea on the drain path | via 1:6a8c |
| 39 | 1:8038: `pushp; scall 7fb9; popp; retei` | bytes 0x18 and 0x10 | re-runs 1:7eb8 for each high channel whose pin interrupt is not pending [CQAB1-22] | no | no | RETEI at 1:803c |

The common exit 1:6a8c writes 0 twice to external 0x1F00 under DI, then `popp; popp; retei`. [CQAB1-12] No ISR uses the ALT stack. [CQAB1-58]

## 2. Interrupt enable

| Site | Write | Value | Condition | Context |
|---|---|---|---|---|
| 8:2001, 8:20b8 | DI | — | — | reset, init [CQAB1-32] |
| 8:242b | byte 0x08 | 0x04 | always | routine 8:23de [CQAB1-34] |
| 8:2431 | byte 0x08 | 0x06 | Ra8 bit 5 set | same |
| 8:2434 | word 0x12 | 0x02FF | always | same |
| 8:2438 | word 0x16 | 0x8040 | always | same |
| 1:8b88 | byte 0x08 | 0x06 | companion chip answered the probe (reg 0x54 = 2, reg 0x50 = 0x10) | end of 1:8b01, background or p17 [CQAB1-35] |
| 8:23b6 / 23b8 / 23ba | byte 0x09 / word 0x10 / word 0x14 | 0 | always, just before the first EI | init [CQAB1-33] |
| 8:23dc | EI | — | after the first tick is armed | init [CQAB1-32] |

- 8:23de runs once at start-up (8:214d) and again on every background pass from task 8:30ec. Each run brackets the mask writes with `pushp; di ... popp`. [CQAB1-34]
- Ra8 is zero at the first mask write. The RAM clear (0x0034-0x0171) covers it, nothing writes it before 8:214d, and only 1:8b83 sets bit 5. So the first I/O mask is 0x04. [CQAB1-36]
- No other write to 0x08, 0x09, 0x10, 0x12, 0x14 or 0x16 exists in the walk. [CQAB1-33]
- EI also occurs inside p17. 1:9c25 (companion-chip access) runs `di ... ei` only on its read branch (R3a b7 clear). p17 takes that branch (1:89f8, 8a20, 8b0b, 8b20) and also reaches 1:8b8b EI. p30 reaches 9c25 only with R3a = 0xC2/0xC0 (write branch, no EI), and p18 reaches no EI. So only p17 nests, by software, and V2 must allow it. [CQAB1-40]

**Enabled in a normal run:** priorities 0-7, 9, 18, 30 and 39. Priority 17 is enabled only if the chip at 0x0F00 answers. The ROM sets the condition; whether a real module answers is a hardware question. [CQAB1-37, -38] The enabled set equals the live-vector set. Priority 9 is enabled but never raised, so the sources that can fire are 0-7, 18, 30, 39 and (conditionally) 17. [CQAB1-26]

## 3. HSO

All 16 write sites put the time in word 0x0E, then the command in 0x0D. Three of them (1:843d, 1:84ad, 1:84d3) are in the HSO9 code that never runs. [CQAB1-26, -43]

Only some writes first wait for IOS b7 (holding register full) to clear. [CQAB1-75]
- **Waits:** 8:2120, 8:2141, 1:65f1, 1:73e2, 1:7403, 1:7e62 (and 1:84ca, in the HSO9 code).
- **No wait:** the first write of each ISR sequence (1:7364, 1:73c1, 1:7d86, 1:7f71, 1:7f8c); the first tick at 8:23c8-23d2; the injector starts after 1:7e51 jumps past the 1:7e62 wait.
- **Back to back:** 1:7d88/7d8b and 1:7db7/7dba write two commands with no wait between them.

The V2 holding-register model has to cope with that.

| Command(s) | Channel | S/R | Timer | T | Slot | Sites | Purpose |
|---|---|---|---|---|---|---|---|
| 0x00-0x0E even, 0x11, 0x13, 0x15, 0x17 | slot number | 0 | master | 0 | same as the code, reserved | 8:212c (init) | placeholders [CQAB1-29, -31] |
| 0x96 | 0x16 | 0 | master | 1 | auto-load | 8:23d2, 1:666c | periodic tick, p30 [CQAB1-14, -32] |
| 0xA0-0xA7 | HSO0-7 | 1 | master | 1 | 2n or auto-load | 1:7e9d, 1:7ea9 | injector start, raises p0-7 [CQAB1-23] |
| 0x20-0x27 | HSO0-7 | 1 | master | 0 | auto-load | 1:7e9d, 1:7d8b | short-pulse injector start (width < 0x96 ticks) [CQAB1-23, -24] |
| 0x00-0x07 | HSO0-7 | 0 | master | 0 | 2n | 1:7f78, 1:7dba | injector end [CQAB1-20, -24] |
| 0x9F | 0x1F | 0 | master | 1 | auto-load | 1:7f93 | re-check far injector ends, p39 [CQAB1-21] |
| 0x28 / 0x08 | HSO8 | 1 / 0 | master | 0 | 0x11 / 0x13 | 1:73eb; 1:736c, 1:73c9, 1:740c | spark-type pulse [CQAB1-27, -28] |
| (0x29 / 0x09 / 0x89) | HSO9 | — | master | — | 0x15 / 0x17 | 1:84ad, 1:84d3, 1:843d | in code that never runs; HSO9 is not driven [CQAB1-26] |

By group:
- **Injectors (HSO0-7):** the ROM loads 8 as the channel count. The channel is the cylinder from the firing-order table at 1:2FF5 (1-3-7-2-6-5-4-8) minus 1. Channels 0-3 take the pulse width at 0x1326, channels 4-7 the width at 0x1328 (table 1:2FED). [CQAB1-23, -25]
- **Spark/SAW:** HSO8 carries a high pulse with no interrupt. It rises at the last HSI0 edge time plus an offset (or at timer + 4) and lasts [0x0206] ticks. Whether it is SPOUT is not settled. [CQAB1-27, -28, -67]
- **HSO9:** never driven. [CQAB1-26]
- **Periodic tick:** code 0x16 with T, which is priority 30.
- **Software interrupts 0x16-0x1F:** 0x16 (the tick) and 0x1F (the injector re-check). 0x17 appears only as an init placeholder without T.
- **Not used:** timed A/D start (0x10), alternate-timer reset (0x11, apart from the init placeholder) and counters (0x12-0x15, apart from the placeholders 0x13 and 0x15). [CQAB1-42, -46]

**Manual load and reserved slots:**
- At start-up the ROM reserves slots 0x17, 0x15, 0x13, 0x11 and 0x0E-0x00 (even): it sets 0x1B bit 7, writes each slot through 0x1F = slot + 0x40, then sets 0x1F bit 7. [CQAB1-29]
- Each slot then serves one output. Slots 0x15/0x17 (HSO9) are never used after start-up. That leaves 18 auto-load slots. [CQAB1-30]
- Slot clear: 0x1F = 2n + 0x20 at 1:7e54, only when a new injector start comes before the stored end of the last pulse. [CQAB1-23]
- 0x1E (last slot used) and 0x1C/0x1D (time/count read) are never read. A read of 0x1D is an LSI D read. [CQAB1-42]
- Byte 0x18 (HSO output state) is read to see which injector pins are high. [CQAB1-22, -23]

The background never writes 0x0D after start-up. Every HSO scheduler is reached from p18, or from p30 through the FIFO drain. [CQAB1-39]

## 4. Timers, HSI and A/D

- **Master timer:** 22 sites read high byte, low word, then the high byte again, and retry if it changed (three of them are in the HSO9 code). 21 sites take single reads. Nothing writes 0x06 or 0x13. [CQAB1-41]
- **Alternate timer:** unused. No command has bit 6 set, slots 30 and 31 are never touched, and p23 is masked. [CQAB1-42]
- **HSI:**
  - 0x0C (mask) = 0xC1: HSI0, HSI6, HSI7. 0x1A (edge/mode) = 0.
  - Both are rewritten on every background pass. [CQAB1-44]
  - FIFO reads take the time (0x0E) before the data (0x0D). [CQAB1-18]
  - The handlers act on rising and falling levels. So edge/mode 0 must mean "either edge" (C23). [CQAB1-45]
  - HSI6/HSI7 edges are serviced only when HSI0 interrupts or the tick sees IOS b2. [CQAB1-15, -18]
- **A/D:** immediate only.
  - Background task 8:2e46 converts 17 entries (channel 3 four times) and polls IOS b3.
  - It enables interrupts around each conversion.
  - 0x07, 0x0F, HSO 0x10 and IOS b6 are never used. [CQAB1-46]
- **Tick period:** entry time + 0xBB = 187 ticks, which is 0.997 ms at 18 MHz plus the entry latency. [CQAB1-47] The ROM never reads the tick's scheduled time back. Instead it stores the entry time at 0x0202 and adds 187 to that, so the period drifts by the latency. This agrees with io-timing §1.3.1.

## 5. Watchdog (byte 0x05)

| Site | Instruction | Context |
|---|---|---|
| 8:2466 | `incb R5` | RAM-clear loop, start-up |
| 8:215a | `incb R5` | start-up |
| 1:6aa1 | `incb R5` | start-up routine 1:6a9d |
| 1:656f | `incb R5` | p30 tick, only while R77 > 0 after `djnz` |
| 1:7bea | `incb R5` | p18/p30 path 1:77ed, when R8d b3 is set and the counter bit 0 is set, with the DUCE 0xCBED writes |
| 8:a46e | `incb R5` | RAM test 8:a460 under DI (background; its gate failed in eec-run) |
| 8:2e62 | `ldb R39,R5` | immediate A/D high-byte read, background task 8:2e46 |

[CQAB1-48]

In a normal run the tick is the service. The background reloads R77 = 0xFF before each task dispatch. From 0xFF the tick kicks 254 times; on the 255th tick R77 reaches 0 and the tick stops kicking until the next reload. So a task that runs 255 ticks or more (about 254 ms) stops the tick's kicks, and only 1:7bea (while R8d b3 is set) is left. [CQAB1-49] 0x1B bit 6 (the watchdog-reset flag) is never read. [CQAB1-50]

**The DUCE second watchdog (HLOS).** The ROM writes the keys 0xED / 0xCB and then the count to 0x0F61. It does this from the tick sub-task at 1:6767, from the crank path at 1:7bec and from the RAM test.
- The count is the word at [Rfe+2] = 1:5752 = 0x29AB.
- Rfe = 0x5750 is one of eight base pointers that task 0 (8:fe21) copies from 8:2062. [CQAB1-72]
- 0x29AB × 18 states is 32.0 ms at 18 MHz. That agrees with 18 MHz but is only a weak hint: P3M, which is 18 MHz by two features, writes a count of 16.7 ms. [CQAB1-73]

## 6. I/O expander (LSI/LSO)

| When | Writes | Expects | Site |
|---|---|---|---|
| Boot, before EI | LSO A 0xEE→0x6E, B 0x24; A 0xE8→0x68, D 0x03, C 0xBE, B 0xAF; A 0xE9→0x69, B 0x01 | — | 8:2182-21bd via 8:246e [CQAB1-51] |
| Boot loopback | LSO A 0xE5 | (LSI A & 0x7F) == 0x65, no timeout; LSI A b7 → 0xFFFF at 0x048A | 8:21c6-21ea [CQAB1-51] |
| Every tick (ISR) | LSO A 0xE4 | LSI A == 0x64 exactly, no timeout | 1:6684-669d [CQAB1-16] |
| HSI0 edge (ISR) | LSO A 0xE7, later 0xE1 | HSI0 low only: LSI A == 0x67; a mismatch only sets Raa b7. HSI0 high reads nothing | 1:6b6d, 1:6ee6-6f27, 1:6d5b [CQAB1-19] |
| Background conversions | LSO A code\|0x40 | wait while (LSI A & 0xE0) == 0x40, then LSI A == code\|0xC0; result LSI C:B | 8:2e72-2ebf [CQAB1-52] |

What the external chip returns is a hardware question. The table only gives what the ROM expects. [CQAB1-69]

## 7. V2 proof 2 sources

| Kind | Source | Vector path | Observable |
|---|---|---|---|
| HSO | priority 30, code 0x16 | 8:204c → 8:20a5 → 1:6551 (or 1:204c → 1:6551) | 0x0202 = timer at entry (1:6552); next 0x96 at +0xBB; R62 +1 per tick (1:66e6), once the expander handshake completes [CQAB1-61] |
| HSI | priority 18, HSI0 pin | 8:2034 → 8:20a0 → 1:6507 (or 1:2034 → 1:6507) | the vector fetch itself (the per-priority interrupt count, or a fetch at 8:20a0 / 1:6507 from the interrupt sequence). R60 (1:6514) and 0x020A (1:6d78) only show that HSI data was serviced, by p18 or by the tick's drain [CQAB1-62] |

- No timer source is enabled (byte 0x08 is only ever 0x04 or 0x06). On a bench with no HSI0 edges, only priority 30 fires (plus 17 if the companion chip answers). [CQAB1-39, -62]
- No RAM write is unique to the p18 entry. The tick also drains the FIFO through 1:650e whenever IOS b2 is set. So the HSI half of the proof has to count vector entries, not RAM changes. [CQAB1-62]
- So proof 2 for CQAB1 needs an HSI0 stimulus.
- It also needs an expander model that answers the tick handshake. Otherwise the tick ISR never returns. [CQAB1-16, -17]

## 8. Contradictions and corrections

| # | Document says | The ROM shows | Claim |
|---|---|---|---|
| 1 | tables.md §5b: 0x10-0x17 are word-only | the ROM bit-tests byte 0x10 to see whether a pin interrupt is still pending (1:7fd1-801e) | CQAB1-63 |
| 2 | eec-v.md §3.4: "echo the low 7 bits, bit 7 = 1" gets past the expander | true for the boot checks and the background conversions. The tick handshake needs 0xE4 → 0x64, so under that model the tick ISR never returns. Bit 7 of the reply is expected to vary by command | CQAB1-64 |
| 3 | eec-v.md §10 q8: 7 ROMBANK sites target bank 0 | they are inline-argument bytes decoded as code. The one reachable `rombank 0` (1:93fb) and one `rombank 9` (1:93e8) are data reads in the memory-read service | CQAB1-54..56 |
| 4 | io-timing §1.3.1 (table header): the tick "kicks the watchdog" | it kicks only while R77 > 0 | CQAB1-68 |
| 5 | eec-v.md P5 and P8 both use 0x05 | the A/D task reads 0x05 after every conversion. If reads count (C26), the background also services the watchdog, but only from the same main loop that keeps R77 reloaded | CQAB1-65 |
| 6 | eec-v.md M3: external RAM 0x0400-0x1FFF is common | the RAM test covers 0x0400-0x0BFF and 0x1000-0x17FF only. 0x0C80-0x0C8F, 0x0F00-0x0F6E, 0x1F00 and 0x1FFF are used as devices | CQAB1-53, -66 |
| 7 | eec-v.md K2/§10 q3: the 0x0C80 device is seen in CBR2 | CQAB1 uses it too (tick sub-tasks) | CQAB1-53 |
| 8 | strategy-catalog: CQAB1 ignition UNKNOWN | HSO0-7 are the injectors, HSO8 a spark-type pulse with no interrupt, HSO9 never driven | CQAB1-67 |
| 9 | io-timing C23: edge/mode polarity open | edge/mode 0 has to mean "either edge" for this ROM to work | CQAB1-45 |

Confirmed unchanged:
- The eec-v.md P3 census of live vectors (0-7, 9, 17, 18, 30, 39). Priority 9's vector is live, but the source is never raised. [CQAB1-07, -26]
- The tick at 1:6667 with 187 ticks. [CQAB1-14]

## Changes after independent verification

Verifiers re-derived every claim from the bytes. The `verified` column in the TSV gives the outcome per row. The main changes:

- **Signed offsets.** Short-index offsets are signed, so the RAM addresses built on Rd4, Rdc, Re2, Re8 and Rd8 move down by 0x100 where the offset is 0x80 or more: tick entry time 0x0202, HSI0 edge time 0x020A/0x020C, HSO8 width 0x0206, jump word 0x1004, self-test state 0x0461. Some verifier notes used the unsigned sum; the TSV records that disagreement. [CQAB1-13, -19, -26, -27, -59, -61, -62, -71, -74]
- **HSO9 never runs.** Its only starter, 1:83e3, begins `cmpb R0,0; je 8405`. The p9 and HSO9 rows were rewritten. [CQAB1-26, -28, -30, -39, -43, -67]
- **HSI0 edge.** With HSI0 high the routine never reads the expander. With HSI0 low it compares LSI A with 0x67 only. [CQAB1-19]
- **Nesting.** Only p17 runs an EI. [CQAB1-40]
- **Echo model.** Only the tick handshake fails under it. [CQAB1-64]
- **Smaller fixes.** Stub addresses (-07), the injector width table and slot-clear condition (-23), the RAM-clear range (-36), the timer read list (-41), the R77 count (-49), the device-window list (-53), the bank-0 ROMBANK reproduction (-55, -56), the 0xB1 service as the writer of the jump word (-60), the RAM-test caller, gate and tester trigger (-74), the 1:7bea condition (-48), and the unwaited HSO writes (-75).

## Open points

- **Computed jump.** At 1:8c7b and 1:9c94 the ROM jumps to the address held at 0x1004. Diagnostic service 0xB1 (1:994c) stores that address from the tester's request, in session state 3. It is taken to be a tester 'execute at address' service, outside a normal run. [CQAB1-59, -60]
- **External 0x1F00/0x1FFF.** The ROM writes these at every ISR exit and every background pass. The device behind them is not on the HWREF map. [CQAB1-11, -12, -69]
- **Absent bank.** A tester can request a ROMBANK 9 read in this two-bank module; what the 8065 returns then is a silicon fact. [CQAB1-54, -69]
- **Reserved CAM slots.** Whether a reserved slot keeps its command after it fires is a silicon fact. [CQAB1-70]
- **Self-test path.** The RAM test 8:a2d1 is called from background task 8:7500 (slot 0x86). It runs only when the self-test state byte 0x0461 is 0x0A. The state machine at 1:b536 sets that only when R9b b7 (set at start-up, and again while the speed word R83 < 0x140) and Rbc b5 are both set. Rbc b5 is set only at 8:76d2, after R89 b7, which only diagnostic service 0x31 sets (request byte 3 = 0x81). So the RAM test is a tester-requested self-test, not part of a normal run. In eec-run the entry ran but the gate failed. [CQAB1-74]
- **Development RAM.** Task 0 probes for writable memory at 1:E002 and, if found, calls code at 0x1F1C. It is taken to be a development-hardware hook. [CQAB1-77, -78]
- **Scratch tools.** The walker and its outputs live in `/private/tmp/claude-501/cqab1`, which is not durable. The evidence column quotes the disassembly so each row can be checked with `eec-dis` alone.
- **Over-approximate contexts.** The walk ignores branch conditions. Some context labels are wider than a real run, e.g. 1:6a8c from the start-up call 1:6a9d. [CQAB1-08]

## Critic pass (2026-11-22)

Rows added with ids `-c1` ... (`verified` = `critic`). See the README's Critic pass section.

- Both banks: every vector resolves to the handlers above; p17 enters through gate stubs 8:20AF / 1:64F5 (CQAB1-c1).
- Pending registers are written only at 8:23b6-23ba; no 0x1C or 0x1E reference (CQAB1-c2).
- The census's bank-0 ROMBANK count: an inline-aware walk reaches only 1:93fb; a naive walk adds four sites in the data block 1:2a80-2ac0 and 8:da1e (`10 30`). CQAB1-56 is settled (CQAB1-c3).
