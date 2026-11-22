# V2 groundwork: interrupts, timers and HSO in the EEC-V strategies

This folder holds a trace, made from the public ROM images, of how every EEC-V strategy family and P3M use the 8065 interrupt controller, the timers and the HSO. It is the ROM-derived oracle for phase V2 of [`emulator/docs/plans/eec-v.md`](../../../../emulator/docs/plans/eec-v.md). No emulator code was written for it.

Traced 2026-11-22. Labels: **FACT** (bank:addr with the bytes or the `eec-dis` line, or a byte compare), **INFERENCE** (with the reason), **UNKNOWN** (only for facts outside the ROM: silicon behaviour and what external hardware returns).

| Family | Images | Note | Claim table |
|---|---|---|---|
| P3M | 1 (`eec-iv/mercury64/KID2/P3M.bin`, single bank 8) | [P3M.md](./P3M.md) | [P3M.tsv](./P3M.tsv) |
| CCAQA | 2 (A4X2, VML0) | [CCAQA.md](./CCAQA.md) | [CCAQA.tsv](./CCAQA.tsv) |
| CDAN4 | 23 (BBS4 reference) | [CDAN4.md](./CDAN4.md) | [CDAN4.tsv](./CDAN4.tsv) |
| CDAN6 | 1 (JJE1) | [CDAN6.md](./CDAN6.md) | [CDAN6.tsv](./CDAN6.tsv) |
| CQAB1 | 1 (XDT2) | [CQAB1.md](./CQAB1.md) | [CQAB1.tsv](./CQAB1.tsv) |
| RZASA | 2 (CBR2 reference, MPON) | [RZASA.md](./RZASA.md) | [RZASA.tsv](./RZASA.tsv) |
| NGIC9 | 9 (12AF_NGIC9A5 reference) | [NGIC9.md](./NGIC9.md) | [NGIC9.tsv](./NGIC9.tsv) |
| NGICA2Z | 1 (22VA_NGICA2Z) | [NGICA2Z.md](./NGICA2Z.md) | [NGICA2Z.tsv](./NGICA2Z.tsv) |

That is the 39 public EEC-V images plus P3M. Each TSV has five columns: `id`, `claim`, `evidence`, `label`, `verified`. Rows with ids ending `-c1`, `-c2` ... were added by the critic pass (end of this file); their `verified` value is `critic`, meaning they have not had an independent re-derivation. Every cell in the tables below carries a claim id, or a bank:addr that the family note backs.

## Method

1. **Bank maps.** `eec-dis`'s own loader result, with the code checksum summing to 0 in every image:

   | Family | File order | Mapping |
   |---|---|---|
   | P3M | [8] | one 56 KB chunk = bank 8 at 0x2000-0xFFFF; expansion never enabled |
   | CCAQA, CDAN4, CDAN6 | [1, 8] | two 56 KB chunks, each at 0x2000-0xFFFF |
   | CQAB1 | [8, 1] | two 56 KB chunks, each at 0x2000-0xFFFF |
   | RZASA, NGIC9, NGICA2Z | [0, 1, 8, 9] | four 64 KB chunks |

2. **Walk.** Each family was walked by a recursive descent over the prebuilt `eec-dis`, from the reset vector (8:2000), every vector word in every bank, the background task tables and the computed-dispatch tables, following ROMBANK-prefixed calls and jumps. Each walk models the strategy's inline-argument helpers; without that, data decodes as code, which is where the earlier census's illegal stops and stray BANK2/BANK3 sites came from. Linear-sweep hits were used only as leads and each one was confirmed or rejected against the walk. `eec-run` was used for reachability hints only.
3. **Verifier pass.** An independent agent re-derived a set of rows of each table from the bytes and returned a verdict per row. The family author then checked every verdict against the bytes, accepted it or disputed it, and wrote the result to the `verified` column.
4. **Synthesis check** (this README). The cross-family tables were built from the notes. These parts were then checked against the bytes again: every §f observable, the vector words of P3M and the 112 KB families, the disputed and conflicting items in §g.4, and the RAM base loads used for address arithmetic. The RZASA and NGIC stub targets and most cells of §b-§e are taken from the verified notes. The check found two kinds of error, now fixed in the notes and TSVs (rows listed at the end):
   - RAM addresses computed with an **unsigned** short-index displacement. The displacement is signed (`emulator/src/decode.rs`: `ShortIdx(m, self.u8() as i8)`), so `[Rd4+82]` with Rd4 = 0x0280 is 0x0202, not 0x0302. This affected P3M, CDAN6 and NGICA2Z, and one NGICA2Z verifier "correction". The audit compared each `[Rxx+dd]` in the notes against the base the ROM loads; a bare address written without its bracket form was caught only where it was looked up by hand, so other bare addresses in the notes may still carry the unsigned sum. Every address in §f was checked against its instruction.
   - Places where NGIC9 and NGICA2Z (the same code, shifted by 0xC above 8:6637) disagreed, and two places where CDAN4 and CDAN6 (the same interrupt code) disagreed.

**Claim counts.** "Verifier verdicts" counts only the rows the verifier pass returned, so it is smaller than the table for some families. "Final" is the `verified` column now. No row was refuted. One verdict is disputed (NGIC9-11: the verifier missed the fourth task list at 8:2785).

| Family | Claims | FACT / INFERENCE / UNKNOWN | Verifier verdicts: confirmed / corrected / unverifiable | Final: confirmed / corrected / disputed / critic | Changed in synthesis check | Critic pass: added / corrected |
|---|---|---|---|---|---|---|
| P3M | 94 | 81 / 11 / 2 | 73 / 19 / 0 | 65 / 28 / 0 / 1 | 7 rows | 1 / 0 |
| CCAQA | 92 | 78 / 12 / 2 | 74 / 17 / 0 | 74 / 17 / 0 / 1 | none | 1 / 0 |
| CDAN4 | 97 | 85 / 9 / 3 | 23 / 3 / 0 | 88 / 7 / 0 / 2 | 1 row | 2 / 0 |
| CDAN6 | 99 | 86 / 10 / 3 | 28 / 7 / 2 | 73 / 24 / 0 / 2 | 7 rows | 2 / 2 |
| CQAB1 | 81 | 61 / 18 / 2 | 53 / 23 / 2 | 46 / 32 / 0 / 3 | none | 3 / 1 |
| RZASA | 93 | 76 / 14 / 3 | 63 / 23 / 1 | 63 / 24 / 0 / 6 | none | 6 / 1 |
| NGIC9 | 99 | 84 / 15 / 0 | 23 / 4 / 0 | 87 / 6 / 1 / 5 | 3 rows | 5 / 0 |
| NGICA2Z | 91 | 74 / 14 / 3 | 30 / 7 / 1 | 79 / 9 / 0 / 3 | 3 rows | 3 / 0 |
| **Total** | **746** | 625 / 103 / 18 | 367 / 103 / 6 | 575 / 147 / 1 / 23 | 21 rows | 23 / 4 |

"Corrected" in the final column means the row text was changed after a check, by the author, the verifier or this synthesis. It does not mean the row is still wrong. Every UNKNOWN row is a fact outside the ROM (§h).

**Two words used below.**
- A **lone RETEI** is a vector that points at a single `F1` byte. A **default stub** is a vector that points at `pushp; popp; retei` (RZASA 1:DF06, NGIC 8:34EC). Neither is ever unmasked in any image.
- A source is **vectored** if its vector reaches its own handler, **unmasked** if a mask write ever sets its bit, and **raised** if reachable code can set its pending bit. A correct emulator takes an interrupt only when all three hold.


## a. Live vector matrix

Cells give the real handler as bank:addr, after following any trampoline. `—` is a lone RETEI and `d` the default stub. Brackets mark a vectored handler that a correct run does not take freely:
- **[masked]**: its mask bit is never set;
- **[never raised]**: unmasked, but no reachable code raises it;
- **[gated]**: the vector stub or handler returns at once until the flag named is set, and the mask bit is set only then;
- **[console only]**, **[never armed]**: see the family note.

How other banks reach the handler:
- **P3M:** one table, 8:2010-205F, no trampolines (P3M-10).
- **CCAQA, CDAN4, CDAN6, CQAB1:** bank 8 holds 5-byte `rombank 1; jump` trampolines to the bank-1 handler. The p17 stub tests the gate flag in both banks (CCAQA-13 to -15, CDAN4-10 to -16, CDAN6-12 to -16, CQAB1-03 to -07).
- **RZASA:** live vectors are `jump`/`sjmp` in bank 0 and `rombank 0; jump` in banks 1, 8 and 9. Default vectors go to 1:DF06 (MPON 1:DF96) (RZASA-09 to -11).
- **NGIC9, NGICA2Z:** bank 8 uses 3-byte ljmp stubs at 8:2072+3p. Banks 0 and 9 use `rombank 8; jump` stubs at n:2060+5p, and bank 1 at 1:86A4+5p (NGIC9-05, -06; NGICA2Z-12, -13).

Every table in every image was checked (critic pass): the 103 vector tables of the 40 images (P3M 1 bank; the 27 two-bank images 2 each; the 12 four-bank images 4 each; 4,120 vector words) resolve, per priority, to the cells below in every bank, and every member of a family gives the same cells. In the two-bank families the p17 stub is a bank-local gate (`jb B5,Rxx,+1; retei`) in each bank before the shared handler (P3M-c1, CCAQA-c1, CDAN4-c1, CDAN6-c1, CQAB1-c1, RZASA-c1, NGIC9-c1, NGICA2Z-c1).

In every banked family the stub has no PUSHP; the handler's first instruction is PUSHP, so it runs while PSW.MB still names the interrupted bank (INFERENCE from the M1 rule; CDAN4-16, NGIC9-09).

| Prio | Source | P3M | CCAQA | CDAN4 | CDAN6 | CQAB1 | RZASA | NGIC9 | NGICA2Z |
|---|---|---|---|---|---|---|---|---|---|
| 0 | HSO 0x00 (pin 0) | 8:5A9D | 1:6E89 | 1:7FEF | 1:7FEF | 1:803D | 0:5F4A | d | d |
| 1 | HSO 0x01 (pin 1) | 8:5AA2 | 1:6E8E | 1:7FF4 | 1:7FF4 | 1:8042 | 0:5F50 | d | d |
| 2 | HSO 0x02 (pin 2) | 8:5AA8 | 1:6E94 | 1:7FFA | 1:7FFA | 1:8048 | 0:5F57 | d | d |
| 3 | HSO 0x03 (pin 3) | 8:5AAE | 1:6E9A | 1:8000 | 1:8000 | 1:804E | 0:5F5E | d | d |
| 4 | HSO 0x04 (pin 4) | 8:5AB4 | 1:6EA0 | 1:8006 | 1:8006 | 1:8054 | 0:5F65 | d | d |
| 5 | HSO 0x05 (pin 5) | 8:5ABA | 1:6EA6 | 1:800C | 1:800C | 1:805A | 0:5F6C | d | d |
| 6 | HSO 0x06 (pin 6) | 8:5AC0 | 1:6EAC | 1:8012 | 1:8012 | 1:8060 | 0:5F73 | d | d |
| 7 | HSO 0x07 (pin 7) | 8:5AC6 | 1:6EB2 | 1:8018 | 1:8018 | 1:8066 | 0:5F7A | d | d |
| 8 | HSO 0x08 (pin 8) | — | — | — | — | — | d | d | d |
| 9 | HSO 0x09 (pin 9) | — | 1:7262 | 1:848C [raised only in CCA1, LLX4] | 1:848C [never raised] | 1:84DA [never raised] | d | d | d |
| 10 | HSO 0x0A (expander pin A) | — | — | — | — | — | d | d | d |
| 11 | HSO 0x0B (expander pin B) | — | — | — | — | — | d | d | d |
| 12 | HSO 0x0C (expander pin C) | — | — | — | — | — | d | d | d |
| 13 | HSO 0x0D (expander pin D) | — | — | — | — | — | d | d | d |
| 14 | HSO 0x0E (expander pin E) | — | — | — | — | — | d | d | d |
| 15 | HSO 0x0F (expander pin F) | — | — | — | — | — | d | d | d |
| 16 | HSI FIFO half full | — | — | — | — | — | d | d | d |
| 17 | INT pin | 8:43E1 | 1:7274 [gated Rb1.5] | 1:8724 [gated Ra8.5] | 1:8724 [gated Ra8.5] | 1:89DB [gated Ra8.5] | 0:61C5 [gated Ra3.5] | 8:AD51 [gated R99.7] | 8:AD5D [gated R99.7] |
| 18 | HSI0 pin | 8:40C3 | 1:5990 | 1:64C9 | 1:64C9 | 1:6507 | 0:24C2 | 8:2F7D [masked] | 8:2F7D [masked] |
| 19 | HSI data available | — | — | — | — | — | d | d | d |
| 20 | HSI1 pin | — | — | — | — | — | d | d | d |
| 21 | immediate A/D done | — | — | — | — | — | d | d | d |
| 22 | timed A/D done | — | — | — | — | — | d | d | d |
| 23 | alternate timer overflow | — | — | — | — | — | d | d | d |
| 24 | HSO 0x10 (timed A/D start) | — | — | — | — | — | d | d | d |
| 25 | HSO 0x11 (alt timer reset) | — | — | — | — | — | d | d | d |
| 26 | HSO 0x12 (event counter #1) | — | — | — | — | — | d | d | d |
| 27 | HSO 0x13 (event counter #2) | — | — | — | — | — | d | d | d |
| 28 | HSO 0x14 (event counter #3) | — | — | — | — | — | d | d | d |
| 29 | HSO 0x15 (event counter #4) | — | — | — | — | — | d | d | d |
| 30 | HSO 0x16 (software) | 8:4152 | 1:5A26 | 1:6513 | 1:6513 | 1:6551 | 0:252B | 8:300E | 8:300E |
| 31 | HSO 0x17 (software) | 8:A2AB [console only] | — | — | — | — | 0:2103 | 8:4C52 | 8:4C52 |
| 32 | HSO 0x18 (software) | — | — | — | — | — | 0:211E | 8:76C9 | 8:76D5 |
| 33 | HSO 0x19 (software) | — | — | — | — | — | 0:2139 | d | d |
| 34 | HSO 0x1A (software) | — | — | — | — | — | 0:2154 [never armed] | d | d |
| 35 | HSO 0x1B (software) | — | — | — | — | — | d | d | d |
| 36 | HSO 0x1C (software) | — | — | — | — | — | d | d | d |
| 37 | HSO 0x1D (software) | — | — | — | — | — | d | d | d |
| 38 | HSO 0x1E (software) | — | — | — | — | — | d | d | d |
| 39 | HSO 0x1F (software) | — | — | 1:7FEA | 1:7FEA | 1:8038 | 0:216F | d | d |

**Live sets in one line each.**

| Family | Vectored handlers | Can actually be taken in a run |
|---|---|---|
| P3M | 0-7, 17, 18, 30, 31 | 0-7, 17, 18, 30. p31 only with a console ([0x0D01] = 0x2A) |
| CCAQA | 0-7, 9, 17, 18, 30 | all of them. p17 only after the companion check. p39 is a lone RETEI here |
| CDAN4 | 0-7, 9, 17, 18, 30, 39 | 0-7, 17, 18, 30, 39. p9 only in CCA1 and LLX4 (CDAN4-21, -95) |
| CDAN6 | 0-7, 9, 17, 18, 30, 39 | 0-7, 17, 18, 30, 39. p9 never (CDAN6-25) |
| CQAB1 | 0-7, 9, 17, 18, 30, 39 | 0-7, 17, 18, 30, 39. p9 never (CQAB1-26) |
| RZASA | 0-7, 17, 18, 30-34, 39 | 0-7, 17, 18, 30, 32, 33, 39, each of p31-33 only on the NOP at 8:304F (§b). p32 is armed with no stimulus from the periodic list (RZASA-c2). p33 only when RAM state allows (RZASA-c3). p31 only on the HSI0 path and only while byte 0x0374 bit 7 is set; what sets that bit was not found (RZASA-c4, §h.2 #6). p34 never armed (RZASA-33) |
| NGIC9, NGICA2Z | 17, 18, 30, 31, 32 | 17, 30, 31, 32. p18 never: I/O mask bit 2 is never set (NGIC9-24, NGICA2Z-15) |

**Entry, exit and nesting.** These are the points where the ROM departs from "entry clears I; RETEI returns".

| Family | Ends | Software nesting |
|---|---|---|
| P3M | every handler ends `popp; retei` or a lone RETEI | none: no handler runs EI (P3M-26, -90) |
| CCAQA | POPP; RETEI, or RET into the common epilogue 1:5C8B (PUSHP; DI; two `bank0; stw R0,[R0+1f00]`; POPP; POPP; RETEI) | p17 only: the companion read helper 1:8137 runs DI ... EI (CCAQA-24). p30 reaches 1:8137 only on its write path, with no EI (CCAQA-29) |
| CDAN4, CDAN6 | `popp; retei`, or the common exit 1:6A4F (`pushp; di; bank0; stw R0,[R0+1f00]` twice; `popp; popp; retei`) | p17 only, from 1:88D4 EI until `popp` at 1:8848. The EI at 1:993A sits inside PUSHP/POPP and opens no window (CDAN4-90, CDAN6-26, -36) |
| CQAB1 | as CDAN4, common exit 1:6A8C | p17 only, through 1:9C25's read branch and 1:8B8B (CQAB1-40) |
| RZASA | `popp; retei`, or the shared epilogue 0:2D5B (four writes of word 0x1F00 under DI, then two POPPs and RETEI at 0:2D77). **p31-34 end `popp; ret`, with no RETEI**, and leave I = 0 by design (RZASA-20, -77) | none inside handlers. The task scheduler runs on the ALT stack, and p31-34 and p39 rewrite ASP (word 0x22) (RZASA-68, -84) |
| NGIC9, NGICA2Z | `retei` at 8:320C (nested tick), 8:34EB, 8:4E09, 8:77E9 / 8:77F5, 8:AE70 / 8:AE7C | by design. The p30 body runs with I set and only p30 unmasked; p31 lets p30 in; p32 lets p30 and p31 in (NGIC9-36, NGICA2Z-20). p17 runs with I set after its first chip read, because the helper 8:AD3A (NGICA2Z 8:AD46) runs `di ... ei; ret` without PUSHP (NGIC9-47, NGICA2Z-33) |

## b. Enabled sources and mask writes

All mask writes found by the walks are listed. In every family the masks are written under PUSHP/DI ... POPP, at boot and again from a background task, so a model must expect them to be rewritten while running.

| | P3M | CCAQA | CDAN4 | CDAN6 | CQAB1 | RZASA | NGIC9 / NGICA2Z |
|---|---|---|---|---|---|---|---|
| **0x08 I/O mask** (byte) | **0x06** at 8:6683 (0x04, plus 0x02 because Re2.4 = bit 1 of cal byte 0xB374 = 0x07) | **0x04** at 8:22EC; 0x06 at 8:22F2 if Rb1.5; 0x06 at 1:73FA | **0x04** at 8:244E; 0x06 at 8:2454 and 1:88D1 if Ra8.5 | as CDAN4 | **0x04** at 8:242B; 0x06 at 8:2431 and 1:8B88 if Ra8.5 | **0x04** at 8:2402; 0x06 at 8:2408 if Ra3.5; `orb R8,2` at 0:6345 | **0x00** at 8:2553 from [0x0B60]; 0x02 once R99.7 is set; reload at 8:AD1D / 8:AD29. Handlers write 0 on entry and restore on exit |
| **0x12 HSO mask #1** (word) | 0x00FF at 8:6686 | 0x02FF at 8:22F5 | 0x02FF at 8:2457 | 0x02FF at 8:2457 | 0x02FF at 8:2434 | 0x00FF at 8:240B | **0x0000** at 8:2557 and in each handler |
| **0x16 HSO mask #2** (word) | 0x00C0 at 8:668A | 0x0040 at 8:22F9 | 0x8040 at 8:245B | 0x8040 at 8:245B | 0x8040 at 8:2438 | 0x8040 at 8:240F and 8:3051; word R3F (odd, so bank-1 RAM 0x013E by Table 6-6; 0x87C0) at 8:304B for one NOP | 0x01C0 at 8:255B; 0x0040 inside the p30 body and p31; 0x00C0 inside p32 |
| **Pending clears** (0x09, 0x10, 0x14) | 8:2166, 2168, 216A (boot and soft restart) | 8:225B, 225D, 225F | 8:23D9, 23DB, 23DD | same | 8:23B6, 23B8, 23BA | 8:233C, 233E, 2340 | 8:2167, 2169, 216B (reset, and NGICA2Z's tester-driven restart 0:5262) |
| **First EI that leaves I set** | 8:21CE | 8:2281 | 8:23FF | 8:23FF | 8:23DC | 8:2384, then `reteialt` | 8:24FA |
| **Mask routine and cadence** | 0x65E2: boot 8:20FC, then task 0x5F73 each pass | 8:2283: boot 8:2165, then task 5 (8:399E) each pass | 8:2401: boot 8:214D, then bg05 (8:30D7) once per cycle of the 72-entry task table | same | 8:23DE: boot 8:214D, then task 8:30EC each pass | block 8:2400-2413: boot, then task 8:324C each pass | 8:2502: boot 8:2176, then 8:275C at the end of each pass |
| **Gate for p17 (INT)** | none: mask bit 1 is set from calibration | Rb1.5, set only at 1:73F5 when companion reg 0x54 = 2, reg 0x50 = 0x10 and (reg 0x53 & 0x70) = 0x70 | Ra8.5, set only at 1:88CC when reg 0x54 = 2 and reg 0x50 = 0x10 | same | Ra8.5, set at 1:8B83, same probe | Ra3.5, probe 0:62F5, same values; cleared again if a later probe fails | R99.7, set at 8:AD18 / 8:AD24, same values |
| Claims | P3M-21 to -29 | CCAQA-31 to -39 | CDAN4-31 to -41 | CDAN6-37 to -48 | CQAB1-32 to -38 | RZASA-23 to -33 | NGIC9-17 to -28; NGICA2Z-36 to -44 |

Common to all eight:
- Nothing ever writes a pending register except the boot clears, so no source is raised by software (P3M-24, CCAQA-37, CDAN4-37, CDAN6-c2, CQAB1-c2, RZASA-30, NGIC9-17, NGICA2Z-36).
- No image ever sets I/O mask bits 0, 3, 4, 5, 6 or 7. So no image enables the HSI FIFO half-full, HSI data available, HSI1, either A/D-done or the alternate-timer overflow interrupt. This follows from the complete lists of 0x08 values in the row above: 0x00, 0x02, 0x04 and 0x06 only (claims in the last row).
- The 8065 master timer has no overflow interrupt. So **no image enables any timer interrupt**.
- **RZASA's one-NOP window.** 8:304E `ei`, 8:304F `nop`, 8:3050 `di`, with 0x16 = 0x87C0 written just before. Prio 31-34 can only be taken if a pending interrupt is serviced after the single NOP. That is the 8065 EI-latency rule in io-timing §2.7 (RZASA-76).


## c. HSO command usage

Command byte decode as in io-timing §3.2: b4-b0 channel, b5 S/R level, b6 timer select, b7 T (raise the interrupt). "Slot n" is a manual-load slot and "auto" is auto-load. Purposes marked INFERENCE are read from code shape: injectors from per-cylinder loops over the firing-order table, and spark from a single pulse timed from the HSI0 edge.

| Channel / use | P3M | CCAQA | CDAN4 | CDAN6 | CQAB1 | RZASA | NGIC9 / NGICA2Z |
|---|---|---|---|---|---|---|---|
| **HSO0-7, injectors (INFERENCE)** | 8 channels. Start 0x20+n or 0xA0+n (T) in slot 2n (8:59BC); end 0x00+n in slot 2n+1 (8:5A30, 8:42A2) | HSO0-5 (A4X2) or 0-7 (VML0). n\|0x20 or n\|0xA0 (T) in slot 2n; close n in slot 2n+1 | HSO0-7 (0-5 in V6 builds). 0xA0+n (T), or 0x20+n when the width is below 0x96, auto or slot 2n; close 0x00+n in slot 2n | as CDAN4, 8 channels | as CDAN4. 0x20+n always auto; close n in slot 2n | 0xA0+n (T) at 0:5B8B/5B97; 0x20+n at 0:6174, 8:7278; end n in slot 2n | HSO0-5 only. 0x20-0x25 on, 0x00-0x05 off, slots 2-13, no T (8:2858) |
| T on injector starts | only when the previous end is still pending and the new start is at or after it (P3M-35) | only when a close is still pending (CCAQA-19) | when the width is 0x96 or more (CDAN4-47) | same (CDAN6-51) | same (CQAB1-23) | 0xA0+n always has T (RZASA-36) | never |
| **HSO8** | 0x28 (no T) / 0x88 (T, but p8 is masked), auto from queue records (8:4046) | 0x28 slot 0x11, 0x08 slot 0x13, never T | 0x28 slot 0x11, 0x08 slot 0x13; forced low 0x08 at timer+2 | same | same | only the boot placeholder 0x08 in slot 8 | 0x28 / 0x08, auto (8:38EC / 8:38F7) |
| **HSO9** | never: 8:52A6 returns because cal byte 0xB6BA = 0 (P3M-93) | 0x29 slot 0x15, 0x09 slot 0x17; 0x89 (T, raises p9) when a new request comes more than 6 ticks before the running pulse ends | 0x29 slot 0x15, 0x09 slot 0x17 from p9; 0x89 (T) only in CCA1 and LLX4 | never driven: 1:8395 `cmpb R0,0; je 83b7` (CDAN6-25) | never driven: 1:83E3 `cmpb R0,0; je 8405` (CQAB1-26) | 0x29 slot 0x15, then 0x09 slot 0x17: the ignition-type pulse (INFERENCE, RZASA-38, -39) | 0x29 / 0x09 in slots 20 / 21 (0x14 / 0x15, the same in both), from the HSI0 edge: spark (INFERENCE) |
| **Other pins** | none after the boot reservation | HSO7 (A4X2), expander pins A, B, C, D, F as auto on/off pairs | placeholders only | placeholders only | placeholders only | pin A (0x2A / 0x0A) pulse trains | HSO6 (0x26 / 0x06); HSOC (0x0C / 0x2C, task 8:BEEA / 8:BEF6); HSOF bit stream (0x2F / 0x0F) from the p30 coroutine; HSO7 only from bank-0 self-test code |
| **Timer select (b6)** | never | never | never | never | never | never | never |
| **0x10 timed A/D start** | never | never | never | never | never | 0x30 then 0x10 as a set/clear pair in the tick, with no timed-A/D set-up (RZASA-43, -80) | never |
| **0x11 alt timer reset; 0x12-0x15 counters** | never | 0x11, 0x13, 0x15 once at boot (reservation) | 0x11, 0x13, 0x15 once at boot | same | same | same | never |
| **Software codes 0x16-0x1F** | 0x96 tick (p30); 0x97 console (p31, console only) | 0x96 tick; 0x17 once at boot without T | 0x96 tick; 0x9F long-pulse re-check (p39); 0x17 once at boot without T | same | same | 0x96 tick; 0x9F periodic (p39); 0x97, 0x98, 0x99 task lists (p31-33); no 0x9A | 0x96 tick (slot 0); 0x97 (slot 1, p31); 0x98 (slot 18, p32) |
| **Tick re-arm** | auto, entry + 0xBC = 188 ticks (8:42B6/42BB), early-tick targets at 8:4191 | auto, entry + 0xBB = 187 (1:5B47) | auto, entry + 0xBB (1:662F) | same | auto, entry + 0xBB (1:666C) | auto, now + [Rce+56] = 281 (0:2537) | manual slot 0, Rb8 += 0xFA = 250 (8:31EE / 8:3237), no drift |
| **Reserved slots** | 0-15 | 0x00-0x0F, 0x11, 0x13, 0x15, 0x17 (20) | 0x00-0x0E even, 0x11, 0x13, 0x15, 0x17 (12) | same | same; 0x15/0x17 never used again | same | 0, 1, 2-13, 18, 20, 21 (hex 0x00, 0x01, 0x02-0x0D, 0x12, 0x14, 0x15; the same in both), each with the reserve sequence |
| Claims | P3M-30 to -46, -93 | CCAQA-40 to -53 | CDAN4-42 to -53 | CDAN6-49 to -56 | CQAB1-20 to -31, -42, -43 | RZASA-34 to -45, -85 | NGIC9-29 to -62, -91; NGICA2Z-18 to -57 |

Notes:
- **Boot reservation commands.** CCAQA, CDAN4, CDAN6, CQAB1 and RZASA write command = slot number into each reserved slot at timer + 3, with 0x1B bit 7 set and no T. So codes 0x11, 0x13, 0x15 and 0x17 go out once at boot without an interrupt (CDAN6-53). Whether a reserved slot fires again on a timer wrap is a silicon fact (RZASA-81, CQAB1-70).
- **NGIC's first 250 ticks.** The p30 write at 8:302A sends [0x0958], which is 0 until the HSOF coroutine starts at Rb6 ≥ 250 (cal word 1:26BE = 0x00FA). So each of the first 250 ticks sends command 0x00, HSO0 low (NGIC9-30, NGICA2Z-23).
- **CAM read-back registers.** 0x1E (last slot used) and the 0x1C/0x1D time/count read are never used by any image. 0x1D is only ever LSI/LSO D (P3M-51, CCAQA-52, CDAN4-c2, CDAN6-58, CDAN6-c2, CQAB1-42, CQAB1-c2, RZASA-44, RZASA-50, NGIC9-c5, NGICA2Z-c3).
- **Holding register.** CQAB1 writes some commands back to back without waiting for IOS b7 (1:7D88/7D8B, 1:7DB7/7DBA), so the V2 holding-register model must accept that (CQAB1-75).

## d. Timers, HSI, A/D and manual load

| | P3M | CCAQA | CDAN4 | CDAN6 | CQAB1 | RZASA | NGIC9 / NGICA2Z |
|---|---|---|---|---|---|---|---|
| **Master timer** | 24-bit: word 0x06 plus byte 0x13 as bits 23-16; 18 of 19 byte reads of 0x13 pair with a 0x06 read; never written | 24-bit; never written | `ldb R13; ldw R6; cmpb R13; jne` retry idiom; never written | same | same | 0x13/0x06/0x13 retry; never written; one byte read of 0x06 at 1:BEF9 | same idiom (8:263D, 8:2F8D) |
| **Tick period** | 188 ticks from entry | 187 from entry | 187 from entry | 187 from entry | 187 from entry | 281 (8 cylinders); p39 every 2,250 | 250, drift-free; p31 2,000 or 6,000; p32 5,000 |
| **Crystal the code implies** | 18 MHz, FACT (two features) | 18 MHz, FACT | 18 MHz, INFERENCE (strong) | same | same | open. The 8-cylinder table in use (281 / 2,250 ticks) is round at 18 MHz (1.5 ms / 12.000 ms); the unused default table (250 / 2,000) is round at 24 MHz (1 ms / 8 ms) and 16 MHz (INFERENCE, weak; RZASA-c6) | 24 MHz, INFERENCE (strong): 8:E926 (NGICA2Z 8:E932) `divw R40,7a12` and 8:52F9 `ml2w R24,431b` assume a 4 µs tick. Conflicts with HWREF's 20 MHz maximum |
| **Alternate timer** | unused | unused (0x11 once at boot) | unused | unused | unused | unused (0x11 once at boot) | unused |
| **A/D** | immediate only, IOS b3 polled | immediate only | immediate only | immediate only | immediate only | immediate only | immediate only |
| **Timed A/D** (0x07, 0x0F, IOS b6) | never | never | never | never | never | never (but HSO channel 0x10 commanded) | never |
| **HSI mask 0x0C** | 0xA1 | 0xE1 (A4X2), 0xE9 (VML0) | 0xC1; 0xC3 in CCA1, LLX4 | 0xC1 | 0xC1 | 0xCB | 0xFF less bit 2 (kept only in 12CD, 12ZE) and bit 4 while R9E.7: 0xFB or 0xEB |
| **HSI edge/mode 0x1A** | 0x20 | 0x20 | 0x00 | 0x00 | 0x00 | 0x00 | 0x00 |
| **HSI FIFO service** | p18 and the tick | p18 and the tick | p18 and the tick (1:663F) | same | p18 and the tick (1:650E) | p18 and the tick (0:2688) | the tick only (8:3259, 3272, 27B6, 2956 → 8:2F88) |
| **FIFO unload order** | time 0x0E, then data 0x0D | same | same | same | same | same | same |
| **Boot flush** | data reads only, while IOS b2 | data reads only | data reads only | data reads only | data reads only (8:23BC-23C3) | data reads only | data reads only (8:216D-2174) |
| **Manual-load sequence** | 0x1F = 0x41+2ch, time, command, then 0x1F \|= 0x80; `clrb R1F` before auto-load | 0x1F at 35 sites | `0x1F = 0x40+slot`, time, command, `0x1F \|= 0x80`; clear with bit 5 | same; waits for IOS b7 first | same; slot clear 0x1F = 2n + 0x20 | write at R5C+0x40, clear at R5C+0x20 | wait IOS b7; 0x1F = 0x40\|slot; 0x1B = 0x80; time; command; 0x1F = 0xC0\|slot; wait; 0x1F = 0; 0x1B = 0 |
| **Byte reads of word SFRs** | none | none | 0x10 and 0x18 (p39, injector scheduler) | 0x10 and 0x18 (17 sites) | 0x10 and 0x18 | 0x10 (bit tests), 0x18; 0x06 once | 0x18 once (8:BC2B / 8:BC37) |
| Claims | P3M-47 to -55 | CCAQA-54 to -61 | CDAN4-53 to -60 | CDAN6-57 to -67, -85 | CQAB1-41 to -47, -63 | RZASA-30, -45 to -54 | NGIC9-63 to -72; NGICA2Z-58 to -68 |


## e. Watchdog service

Any byte reference to 0x05, read or write, services the 8065 watchdog (HWREF; io-timing §2.8). An A/D high-byte read of 0x05 therefore counts as a kick. Six families (P3M, CCAQA, CDAN4, CDAN6, CQAB1, RZASA) gate the tick's kick with a software counter that the background loop reloads before each task. NGIC9 and NGICA2Z have no such counter.

| Family | Tick (p30) kick | Gate on the tick kick | Other ISR-context references | Background references | Boot / test references | Claims |
|---|---|---|---|---|---|---|
| P3M | 8:4380 `incb R5`, every second entry | countdown byte 0x0269 ([R64+E9]), reloaded to 0xFF by the main loop per task: a task of about 0.51 s stops it | HSI0 path: 8:4B7E `ldb R59,R5` on each PIP edge, 8:5463, 8:5908 `incb` (low speed only) | 8:3F6A A/D read | 8:2084 RAM clear; 8:3E3F RAM test; 8:3370 self-test. The checksum loop 8:3305-330B has none | P3M-56 to -63 |
| CCAQA | 1:5A44 `incb` | R6F, reloaded per task at 8:235B (about 255 ms) | 8:F225 (tick A/D read, every 4th tick while [Rec+a9] bit 5); 1:5FE3, 1:644F reads and 1:6AF5 `incb` on the HSI path | 8:3617 (task 4), 8:3FEE (task 5) | 8:2170, 8:2327; 8:99F2 self-test | CCAQA-62 to -66 |
| CDAN4 | 1:6531 `incb` | R77, reloaded to 0xFF per task: `djnz` kicks on 254 ticks, and the 255th tick of one task stops the kicks (as CQAB1) | 1:7B9C `incb` on the HSI0/injector path when R8D.3 and the counter is odd | 8:3044 `ldb R39,R5` (bg04 A/D); 8:9422 (bg66 RAM test) | 1:6A64, 8:215A, 8:2489 | CDAN4-26, -29, -61, -62 |
| CDAN6 | 1:6531 | R77 | 1:7B9C, same condition | 8:3044; 8:941E | 1:6A64, 8:215A, 8:2489 | CDAN6-32, -68, -69 |
| CQAB1 | 1:656F | R77: kicks 254 times from 0xFF | 1:7BEA on the drain path when R8D b3 | 8:2E62 A/D read | 8:2466, 8:215A, 1:6AA1; 8:A46E RAM test (tester-requested only) | CQAB1-48, -49 |
| RZASA | 0:2556 | R76, reset by the dispatcher and 12 long-task sites | 0:57DD `incb` and 0:4D90 read, after an HSI0 change | `incb` at 0:2224, 0:2332, 1:BE09, 1:C971, 8:8241; reads at 0:D53F, 0:D587, 8:31C8, 9:448D, 9:B680 | 0:2D7C, 8:245C, 8:247E; 0:DF5B (CBR2 only) | RZASA-17, -18, -55 to -57 |
| NGIC9 / NGICA2Z | 8:3387 `incb`, in the p30 body every 8th pass (Rb5 bits 0-2 = 0): 2,000 ticks = 64,000 states | none (nested ticks collapse into one rerun, so overruns stretch it) | 8:2FB6, 8:2FB8 `clrb R5` twice per FIFO entry (polled from p30); 8:4D2B A/D read in p31 | 8:4BD4 A/D read | 8:2105, 8:34F3, 8:F3B8 (NGICA2Z 8:F3C4); bank-0 RAM test 0:44E1 and checksum 0:4512-4550 (self-test only) | NGIC9-40, -73, -74; NGICA2Z-69, -70 |

- **Reset cause.** 0x1B bit 6 is read only by NGIC9 and NGICA2Z, at 8:25EE. A watchdog reset increments word 0x0404; any other reset increments word 0x0402 (NGICA2Z-71; same bytes in NGIC9A5). No other family tests it.
- **What "watchdog serviced" proves.** In every family, background A/D reads also reference 0x05. So "serviced" alone does not show the tick ran; use the §f observables (CCAQA-69).


## f. V2 oracle

This is what a correct V2 emulator must do on each family. Each row can be turned into a test assertion. "Count" means the emulator's per-priority interrupt entry count (the vector fetch from n:2010+2p), which V2 needs anyway (`CpuStats.interrupts` grows to 40 entries). Tick rates are in master-timer ticks (32 states each).

### f.1 Harness conditions the oracle assumes

| # | Condition | Families | Why (claim) |
|---|---|---|---|
| H1 | **LSI A answers the tick loopback**: after LSO A = 0xE4, LSI A reads exactly 0x64 | CDAN4, CDAN6, CQAB1, RZASA | the tick ISR loops with I = 0 until it sees 0x64 (CDAN4-66, CDAN6-33, CQAB1-16, RZASA-78). The eec-v.md §3.4 echo model returns 0xE4 and hangs the first tick |
| H2 | **LSI A answers the other checks**: 0xE5 gives low 7 bits 0x65; code\|0x40 gives code\|0xC0; 0xE7 gives 0x67; 0xE1 gives 0xE1 | CDAN4, CDAN6, CQAB1, RZASA, NGIC9, NGICA2Z | boot loopback and background handshakes (CDAN4-64, -65, -68; RZASA-59; NGIC9-76, -77) |
| H3 | **One LSI rule that meets H1 and H2 in all eight families**: LSI A = (LSO A & 0x7F), with bit 7 set unless (LSO A & 0x84) = 0x84 | all | CDAN4-67. Checked against every LSI A check the family notes list: the tick, boot and handshake checks above. Not covered: CCAQA's timed wait on LSI A bit 5 in self-test task 0x38 and RZASA's run-time expander reads in the HSI tree, which the notes do not spell out (INFERENCE). RZASA's "echo with bit 7 inverted" passes RZASA but fails CDAN4's 0xE1 check at 1:741A |
| H4 | **Companion at 0x0F00/0x0F01 silent**: register 0x54 does not read 2 | all banked families | keeps p17 masked, so p17 count = 0. To test p17, model reg 0x54 = 2 and reg 0x50 = 0x10 (CCAQA also needs (reg 0x53 & 0x70) = 0x70) |
| H5 | **INT pin held low** | P3M | P3M unmasks p17 from calibration, with no probe (P3M-21) |
| H6 | **[0x0D01] reads neither 0x2A nor 0x3B; 0xE002 (1:E002) does not keep a write** | P3M (both); CCAQA (0x3B); every banked family (0xE002) | 0x2A turns on the P3M console path and p31; 0x3B makes the background call RAM at 0x1000 / 0x1800; a writable 0xE002 makes it call RAM at 0x1F1C (P3M-07, -20; CCAQA-72, -73; CDAN6-92; CQAB1-77) |
| H7 | **HSI0 edges**, including rising data | P3M, CCAQA, CDAN4, CDAN6, CQAB1, RZASA | needed to raise p18. CCAQA records the edge time only on an accepted change to 1 (CCAQA-70) |
| H8 | **A lone read of 0x0D pops the HSI FIFO** and clears IOS b2 when it empties | all | every boot flush reads only 0x0D in a loop while IOS b2 is set (P3M-87, NGICA2Z-80) |
| H9 | **Byte reads of 0x10 and 0x18 return the real low byte** | CDAN4, CDAN6, CQAB1, RZASA | the p39 handler and the injector scheduler bit-test them (CDAN4-79, CDAN6-86, CQAB1-63, RZASA-30). Silicon behaviour is UNKNOWN; this is what the ROM expects |
| H10 | **EI is followed by one serviceable instruction**: a pending interrupt is taken after the first instruction after EI | RZASA | p31-33 can only enter on the NOP at 8:304F (RZASA-76) |
| H11 | **A/D channel 11 reads high** (0x8BC0 or above) for a normal run | P3M | low starts the key-on self-test and the ROM checksum; that is the case for the checksum and the 8:4380 kick (P3M-69, -70) |

### f.2 Assertions per family

Notation: `count(p) > 0` means taken at least once in the run; `count(p) = 0` means never taken.

| Family | Must be taken with no stimulus | Must be taken with a stimulus | Must never be taken (count = 0) | p30 observable (FACT) | HSI-side observable (FACT) |
|---|---|---|---|---|---|
| **P3M** | p30: first entry at boot timer + 3; after that, entries no more than 188 ticks plus entry latency apart. Gaps can be shorter, because the early re-arm at 8:4191 targets timer + 0x26 to 0x1D5 (P3M-34) | p18 with H7; p0-7 once injector pulses overlap (engine running); p17 on each INT rising edge | every `—` priority, including p8 and p9: 0x88 sets pending bit 8 but mask #1 = 0x00FF (P3M-41); p31 under H6 | word **0x020C** = timer at each entry (8:4153 `stw R6,[R64+8c]`, R64 = 0x0280); **Rc3 bit 3** toggles each entry (8:42CB); byte **0x0269** counts down every second entry and is refilled to 0xFF by the main loop (8:21E0) | no RAM write is unique to p18: count(18), or a PC hit at 8:40C3/40C6 (P3M-78) |
| **CCAQA** | p30: gaps of 187 ticks plus entry latency (never shorter, since the base is the entry time) | p18 with H7; p0-7 and p9 when events on one channel overlap; p17 after the companion check | every `—` priority, including p39 | **R5B** +1 per entry (1:5BC3, the only writer); word **0x0202** = timer at entry (1:5A27 `stw R6,[Rd2+82]`, seeded at 8:227A) | count(18). Supporting: words 0x020A/0x020C, the time of the last accepted HSI0 change to 1 (CCAQA-70) |
| **CDAN4** | p30: gaps of 187 ticks plus entry latency | p18 with H7; p0-7 (0-5 on V6) at injector openings with T; p39 after an injector end 65,536 or more ticks ahead; p9 only in CCA1 and LLX4, once word 0x1370 is non-zero; p17 after the probe | every `—` priority; p9 in the 21 members other than CCA1 and LLX4 | **R62** +1 per completed tick (1:66A9, after the loopback at 1:6641-6660, so it needs H1); word **0x0202** = timer at entry (1:6514); **R77** never reaches 0 | count(18), or execution at 1:64C9 / 8:20A0. Byte 0x60 and the 0xE7 LSO A write also come from the tick's FIFO poll (1:663F) (CDAN4-71) |
| **CDAN6** | as CDAN4 | as CDAN4, without p9 | every `—` priority; p9 | as CDAN4: **R62** (1:66A9, after H1), word **0x0202** (1:6514) | count(18), or execution at 1:64C9 / 8:20A0. Words 0x0474 and 0x020A also move on the tick's FIFO poll (CDAN6-78) |
| **CQAB1** | p30: gaps of 187 ticks plus entry latency | p18 with H7; p0-7; p39; p17 after the probe | every `—` priority; p9 | **R62** +1 per completed tick (1:66E6, after the loopback at 1:6684-669D, so it needs H1); word **0x0202** = timer at entry (1:6552) | count(18), or a fetch at 8:20A0 / 1:6507 from the interrupt sequence. R60 and 0x020A also move on the tick's drain (CQAB1-62) |
| **RZASA** | p30: gaps of 281 ticks plus entry latency (base is the timer read at 0:2532); p39: gaps of about 2,250 ticks plus the handler's run time (re-armed at timer + [Rce+9e] = 2,250 at 0:21ab, near the end of the handler, RZASA-21). p32 (INFERENCE, RZASA-c2): armed from periodic-list task 8:fcf4 at timer + 6,474, taken on the next dispatcher NOP (H10), list address 0xABC6 in word 0x02EE; its entry shows as word 0x02EA ([Rd2+6a]) = saved ASP, non-zero, until 8:3183 clears it. Every p31-33 entry has **stacked return address 8:3050** | p18 with H7; p0-7; p33 when byte 0x0482 < 0x80 in task 8:fcfa, or from the 0x0C00-device routine (RZASA-c3); p17 after the probe | every `d` priority; p34; p31 without H7 (RZASA-c4). With H7, p31 also needs byte 0x0374 bit 7 (§h.2 #6) | **R64** +1 per completed tick (0:272B, after the loopback at 0:2691-26AA, so it needs H1); **R76** below 0xFF shows only that the tick was entered (0:253A). p39: R22 (ASP, word 0x22) and word R3B (bank-1 RAM 0x013A) switch to the periodic list | count(18), or PC 0:24C2, or return address 0x2D5B pushed at 0:24C7 (RZASA-72) |
| **NGIC9, NGICA2Z** | p30: exactly one per 250 ticks on average (drift-free: Rb8 += 0xFA); p31: one per 6,000 ticks for about the first 1,531,250 ticks after reset, then one per 2,000 (0x0D44 bit 2 follows byte timer 0x0B77 <= 0x30; the timer gains 1 per 31,250 ticks; NGIC9-c2, NGICA2Z-c2; 'then' is INFERENCE); p32: one per 5,000 ticks, word Re0 += 0x1388 per entry (NGIC9 8:7748, NGICA2Z 8:7754) | p17 only after the probe (H4 lifted) | **p18**, even with HSI0 edges: mask bit 2 is never set; p0-16, p19-29, p33-39 | word **Rb6** +1 per entry (8:301B); byte **Rb5** +1 per body pass (8:3322); **Rb8** += 0xFA per entry (8:31EE). p31: word **Rd4** +1 per entry (8:4C6E) | count(18) = 0, and HSI data serviced from inside p30: byte reads of 0x0D at 8:2FAD with R9F following the pins (NGIC9-79, -80; NGICA2Z-76, -77) |

**Proof 2, per family.** The plan's wording, "interrupts taken from at least one HSO source and one HSI or timer source", is met like this:
- **P3M, CCAQA, CDAN4, CDAN6, CQAB1, RZASA:** HSO source p30 (code 0x16) with no stimulus. HSI source p18 (HSI0 pin), only under H7, and proved by count(18), because no RAM write is unique to p18.
- **NGIC9, NGICA2Z:** HSO sources p30, p31 and p32. There is no HSI or timer interrupt to take. The proof is count(18) = 0 with HSI edges present, plus the FIFO being drained inside p30.
- **No family** enables a timer interrupt.


## g. Contradictions with the plan and the references, resolved

"Edited" means the document was changed to match; where the wording differs from what was first proposed, the Status cell says how. "Proposed" means the document was left unchanged, with the reason.

### g.1 eec-v.md

| # | Where | It says | The ROMs show | Status |
|---|---|---|---|---|
| 1 | §3.3 P3 | "in the 112 KB images the live vectors are priorities 0-7, 9, 17, 18, 30 and 39; all others point at a lone RETEI" | CCAQA has no p39. p9 is never raised in CDAN6, CQAB1 and 21 of 23 CDAN4 members. The 256 KB families differ, and their defaults are `pushp; popp; retei`, not a lone RETEI (§a; CCAQA-78, CDAN6-25, CQAB1-26, RZASA-11, -74, NGIC9-07) | **Edited** |
| 2 | §3.3 P3 | "Entry ... clears I"; RETEI ends a handler | RZASA p31-34 end `popp; ret` and leave I = 0. p17 runs EI in CCAQA, CDAN4, CDAN6, CQAB1 and NGIC. NGIC re-enables inside p30-32 with narrowed masks. So V2 must allow software nesting (§a) | **Edited** (added to P3) |
| 3 | §5 V2 proof 2 | "interrupts taken from at least one HSO source and one HSI or timer source" | No family enables a timer interrupt. NGIC9 and NGICA2Z enable no HSI interrupt either. The other six need a harness HSI0 stimulus (§f) | **Edited** (per-family sources) |
| 4 | §10 q8 | why 7 ROMBANK sites target bank 0 in CQAB1 | data decoded as code; the one reachable `rombank 0` is a common-area read in a diagnostic service (CQAB1-54, -55). CDAN4 and CDAN6 do read bank-0 ROM at 1:9A80 (CDAN4-83, CDAN6-08) | **Edited** (answered) |
| 5 | §10 q9; §9 K5 | how NGIC9 bank-0 code is reached: "UNKNOWN (INFERENCE: computed calls)" | twelve `rombank 0; call` stubs in the background task table plus 8:AB27 (NGIC9-11, -12; NGICA2Z-78) | q9 **edited** (answered). K5 **edited**: "was UNKNOWN ... **Answered: §10 q9.**", with the stubs, the computed push at 8:2632 and 8:AB27 |
| 6 | §3.4 | the echo model ("low 7 bits, bit 7 = 1") "gets past both" | CDAN4, CDAN6, CQAB1 and RZASA run a tick loopback, 0xE4 → exactly 0x64, with I = 0, and the echo model returns 0xE4, so the first tick never returns. CCAQA has no boot LSI poll at all. In CDAN6 the boot loopback comes before the E0/40 poll (CDAN4-66, -67; CQAB1-64; RZASA-78; CCAQA-79; CDAN6-88) | **Edited** (§3.4 "Traced" block, §3.3 P9, §8 Risks, §9 K3). The tick loop is FACT; the hang under echo is INFERENCE (CDAN4-67, CQAB1-64, RZASA-78). The H3 rule is INFERENCE. CCAQA enables expansion at boot but waits on no LSI value there; K3 names it as the exception. The boot loopback runs before EI, ahead of the E0/40 poll, in CDAN4, CDAN6 and CQAB1 (8:21c6) and NGIC9/NGICA2Z (8:21F3), not in CDAN6 only (CDAN4-64, CQAB1-51, NGIC9-76) |
| 7 | §5 V2 proof 3 | the NGIC9 checksum 0:450C runs in the emulator | it runs only in the bank-0 self-test. That starts on diagnostic service 0x31 routine 0x81, which sets byte 0x0D42 bit 7, and also needs R7D bit 7 (0:2DB3 → 0:2E13 → 0:3896 → 0:38C6 → 0:3D28; NGICA2Z-56, -79). A plain run does not reach it. P3M's checksum runs at key-on only with A/D channel 11 low (P3M-70, -89) | **Edited**, with the full gate (0x0B79 neither 0 nor 2, 0x0D42 bit 7, R7D bit 7). The X4 EBC stub receives nothing, so the text says the harness must present the request at 0x0F02-0x0F03, where service task 0:22E1 receives it (byte 0 = 0, byte 2 = 0x31, byte 3 = 0x81), not write it into the 0x0D18 buffer. P3M added: the checksum runs at key-on only with channel 11 low or Re2.1 set by INT command 0x25 (P3M-70, -89) |
| 8 | §5 V2 proof 4 | the CBR2 dispatcher loop at 8:3055 runs "with interrupts enabled" | 8:3055 runs with I = 0 (DI at 8:3050). I = 1 holds in the tasks after `reteialt`, and for the one NOP at 8:304F (RZASA-79) | **Edited** |
| 9 | §3.3 P5, io-timing §1.3.1 header | the tick "kicks the watchdog" | only while a software counter survives (P3M 0x0269, CCAQA R6F, CDAN4/CDAN6/CQAB1 R77, RZASA R76), or every 8th body pass (NGIC) (§e) | io-timing §1.3.1 **edited**, with the exception "NGIC9 ungated" and a paragraph naming each gate counter (NGIC9 kicks at 8:3387 every 8th body pass, plus 8:2FB6/8:2FB8 per FIFO entry drained; NGIC9-40). §3.3 P5 **proposed**, left unchanged: it says only "Serviced by referencing 0x05" and makes no claim that the tick always kicks |
| 10 | §3.2 M3 | external RAM 0x0400-0x1FFF is common, plain RAM | devices answer at 0x0C00-0x0C9F, 0x0F00-0x0F7F, 0x1F00 and 0x1FFF in the banked families. RZASA uses data-bank-1 0xF000-0xF4C1 as RAM (CQAB1-53, -66; RZASA-64, -67, -75) | **Edited** (M3 and §3.5 X5). RZASA's data-bank-1 RAM is 0xF000-0xF4F5: the boot clear stops at 0xF4C1 and the init table at 1:925F also writes 0xF4F0-0xF4F5. X5 now says CBR2's F000-F009 writes are the start of that boot clear, not probes |
| 11 | §4 row 1c | CCAQA uses BANK3 | no BANK1-3 in reachable code in any family; the census decoded inline-argument bytes (CCAQA-80, CDAN4-81) | **Edited** |
| 12 | §3.8, §10 q13 | CDAN4 is the 4.6 V8 | 10 of 23 CDAN4 members are V6 builds (CDAN4-75) | **Edited** (§3.8: "the 13 V8 members of CDAN4"; q13 names the ten V6 builds and asks EDIS-8 or EDIS-6 per build) |
| 13 | §9 K9 | crystal: 18 MHz for P3M, CCAQA, CDAN4, CDAN6, CQAB1; 15-20 MHz for RZASA and NGIC9 | NGIC9 and NGICA2Z hold two time constants that both assume a 4 µs tick, i.e. 24 MHz (INFERENCE, strong; NGICA2Z-66, -67), against HWREF's 20 MHz maximum | **Edited** (K9 and §8 Risks; still open until a module is measured). K9 also gives RZASA 18 MHz (INFERENCE, weak; RZASA-c6). tables.md §8 clock row amended to match |

### g.2 io-timing.md

| # | Where | It says | The ROMs show | Status |
|---|---|---|---|---|
| 1 | §6.1 ROM check | P3M only | cross-family line added | **Edited** |
| 2 | §2.3 Unload | "nothing moves in until both are read" | every boot flush reads 0x0D alone in a loop until IOS b2 clears, so a lone data read must pop the entry (H8; P3M-87, NGICA2Z-80). Whether the next entry loads without a time read is silicon behaviour (UNKNOWN) | **Edited**. The flush bytes are FACT and "pops" is INFERENCE; whether the next entry moves in is a new §12.1 UNKNOWN row |
| 3 | §2.7 Polled vs EI latency | "none during ... EI ... the instruction after each" | RZASA's `ei; nop; di` window needs the interrupt to be taken after the NOP. That matches the 8065 EI-latency row, not the "instruction after EI" reading of the Polled row (RZASA-76) | **Edited**, as an explicit EI exception in the Polled row. It names p31-33 as the sources this window serves (p34 is unmasked there but never armed; RZASA-33) |
| 4 | §2.8 board watchdog | HLOS count writers: P3M, CDAN4, RZASA, NGIC9 | CCAQA (0x29AB / 0x29B5 at 0x0F61), CDAN6 (10,667 = 0x29AB) and CQAB1 (0x29AB) write it too (CCAQA-81, CDAN6-83, CQAB1-72) | **Edited** |
| 5 | §1.3.1 P3M row | [R6C+0x50]/[R6C+0x4E] as the HSI2 edge time and period | HSI2 is masked (0x0C = 0xA1), so that code never runs; the 18 MHz result still stands on the constant (P3M-82) | **Edited** |
| 6 | C23 | HSI handler dispatches HSI0, 1, 2, 6, 7 (P3M) | only HSI0, HSI5 and HSI7 can change in P3M (P3M-83). CQAB1 handles both levels with 0x1A = 0, so 0 must mean "either edge" for it to work (CQAB1-45). That supports the pocket-guide polarity (lean B), as INFERENCE | **Edited** (§10 C23 and the §12.1 C23 row) |
| 7 | §7.1 | 0x10-0x11 and 0x18-0x19 are word only | four families read 0x10 and 0x18 by byte (H9) | **Edited** (§7.1 and a new §12.1 row). The "real low byte" inference covers CDAN4, CDAN6, CQAB1 and RZASA; NGIC9's one byte read of 0x18 (8:BC2B) and RZASA's byte read of word 0x06 (1:BEF9, RZASA-54) are FACT as reads only |

### g.3 tables.md §5b

| # | It says | The ROMs show | Status |
|---|---|---|---|
| 1 | "typical stub = PUSHP + ROMBANK/JUMP into shared ISR body + POPP/RETEI" | every banked family uses a bare `rombank n; jump` stub; the PUSHP is the handler's first instruction (CDAN4-80, CDAN6-90, NGIC9-82, CCAQA-17) | **Edited**. Also covers unused priorities: a lone RETEI in the two-bank families, the default stub `pushp; popp; retei` in RZASA and NGIC |
| 2 | 0x10-0x11 word only | byte bit tests of 0x10 in CDAN4, CDAN6, CQAB1 and RZASA (H9) | **Edited** (SFR Access cell, the note below it, and the Table 6-20 Pri 3 cell) |

### g.4 Between the family notes (fixed in the notes in this run)

| # | Notes | Disagreement | Resolution (FACT) |
|---|---|---|---|
| 1 | P3M, CDAN6, NGICA2Z vs CCAQA, CDAN4, CQAB1, RZASA | some RAM addresses were computed with unsigned short-index displacements | signed rule applied. P3M word 0x020C (was 0x030C), byte 0x0269 (0x0369), 0x094F / 0x0950 (0x0A4F / 0x0A50), word 0x0606 (0x706). CDAN6 0x0202, 0x020A/0x020C, 0x0474, 0x100A, 0x101A. NGICA2Z 0x0D42 (the verifier's 0x0E42 withdrawn), 0x1114. NGIC9 0x0958 (was 0x09D8) |
| 2 | NGIC9 vs NGICA2Z | p17 "runs with I clear" | 8:AD6E `scall ad3a`; 8:AD43 `di` ... 8:AD4F `ei`; 8:AD50 `ret`, no PUSHP. So p17 runs with I set after its first read (NGIC9-47) |
| 3 | NGIC9 vs NGICA2Z | HSOC "only as a skipped 0x0C" | task 8:BEEA (entry 13 of the default list) sends 0x2C / 0x0C at 8:BF86 / 8:BF90 (NGIC9-59) |
| 4 | NGIC9 vs NGICA2Z | HSOF command 0x00 "on the very first tick" | 0x00 on every tick until Rb6 ≥ [1:26BE] = 0x00FA (8:304A-3054) (NGIC9-30) |
| 5 | CDAN4 vs CDAN6 | CDAN4 gave byte 0x60 and the 0xE7 write as p18 observables | both are also written by the tick's FIFO poll (1:663F `scall 64d0`); only count(18) proves p18 (CDAN4-71) |
| 6 | CDAN4 vs CDAN6 | CDAN6 said ROMBANK names only banks 1 and 8, and the handshake writes code \| 0x10 | 1:9A80 `rombank 0; ldw R34,[R0+8000]` is reachable in CDAN6 too (CDAN6-08); bank-1 bytes 0x5ABE-0x5AC5 = 60 40 F0 E0 40 40 C0 C0, so the OR byte is 0x40 (CDAN6-73) |
| 7 | CDAN6 on CDAN4 | CDAN6 suspected CDAN4 of the same p9 error | no error: CDAN4 already limits p9 to CCA1 and LLX4, whose 1:8395 reads `cmpb R0,1` (byte compare of all 23 members, CDAN4-21) |
| 8 | P3M author vs verifier | state table 0x272C has 42 or 39 entries | 42 (states 0x00-0x29). FACT: the shared tail 8:38F1 `incb R40` is entered from 8:3A2C (0x27 → 0x28), 8:25CD (0x28 → 0x29) and 8:3D18 (0x25 → 0x26), and 8:35F5 sets 0x27. INFERENCE: no state above 0x29, because no tail entry lies in the 0x3EF4 handler and no literal load exceeds 0x27 (P3M-05) |


## h. Open points

### h.1 Outside the ROM (UNKNOWN)

These are silicon behaviour or what external hardware returns. V2 should make each one a settable harness or profile value and log the choice.

| # | Question | Families | What the ROM expects |
|---|---|---|---|
| 1 | What the companion at 0x0F00/0x0F01 returns to the probe | all banked | reg 0x54 = 2 and reg 0x50 = 0x10 (CCAQA also (reg 0x53 & 0x70) = 0x70) before p17 is unmasked |
| 2 | What the I/O expander chip returns on LSI A-D, and what the LSI/LSO pins mean | all | the replies in §f H1-H3 |
| 3 | What a byte read of 0x10, 0x18 or 0x06 returns on the 8065 | CDAN4, CDAN6, CQAB1, RZASA | the real low byte (H9) |
| 4 | The polarity of 0x1A (rising-only vs either edge; io-timing C23) | all | CQAB1 needs 0 to mean "either edge" |
| 5 | Whether a lone 0x0D read loads the next FIFO entry without a time read | all | that it pops (H8) |
| 6 | Whether a reserved CAM slot fires again on a 65,536-tick wrap | CCAQA, CDAN4, CDAN6, CQAB1, RZASA | nothing: the ROM rewrites every reserved slot before use |
| 7 | Whether reading 0x1B in a read-modify-write clears bit 6 | CCAQA (8:2148, 8:215C), RZASA | no ROM test of bit 6 except NGIC's 8:25EE |
| 8 | What HSO channel 0x10 does when commanded with no timed-A/D set-up | RZASA | a set/clear pair 281 ticks apart |
| 9 | What a bank-0 read returns on a two-bank module (1:9A80), and a bank-9 read in CQAB1's memory-read service | CDAN4, CDAN6, CQAB1 | — |
| 10 | What sits at 0x1F00, 0x1FFF, 0x1F1C and 0x0C00-0x0C9F | all banked | writes of 0 to 0x1F00 at every ISR exit; a call to 0x1F1C only if 0xE002 is writable |
| 11 | What [0x0D01] reads on a bare module | P3M, CCAQA | neither 0x2A nor 0x3B (H6) |
| 12 | Where tester-supplied jump targets go | all banked | a RAM word written only by diagnostic service 0xB1 from the request (0x1004 in CQAB1 and RZASA; 0x0B6C in NGIC9 and NGICA2Z; CCAQA 1:74A8/1:8197 and CDAN4 1:89C6/1:9992 are the same kind) |
| 13 | What the outputs drive: HSO8 and HSO9 as SPOUT, SAW or tach; LSO3 in RZASA; pins A-F | all | single pulses timed from the HSI0 edge (INFERENCE: spark) |
| 14 | The crystal of a real module | all | 18 MHz in five families; NGIC constants imply 24 MHz; RZASA open (§d) |

### h.2 Decided by the ROM, trace still to finish

None of these is UNKNOWN. Each is a code path whose outcome the ROM fixes and that this run did not finish. #1-#4 cannot change a row of §a-§f. #5 has not been shown free of mask, pending or 0x0D writes. #6-#8 decide INFERENCE cells of §a and §f (marked there).

| # | Item | Where to start |
|---|---|---|
| 1 | RZASA: the LSO C and D bytes of the first boot expander frame (8:221C) are whatever R37/R38 hold after the boot call 8:21FB `rombank 0; call c731` | 0:C731 loads R34 = 3, so the branch at 0:C73D always calls 9:2128, which computes from RAM 0xF30F-0xF343 and calls 9:6C0F (an inline-argument helper). Trace that tree to its last write of R37/R38 (RZASA-58) |
| 2 | NGIC9, NGICA2Z: the inline length of bank-0 helper 0:42E8 at each call site. Calls to 0:42E5 always take 4 bytes; a call to 0:42E8 takes 6 unless an earlier 0:42E5 call returned with R86 bit 6 still set (NGIC9-c4) | the path state between 0:42E5 returns and 0:42E8 calls; bit 6 is cleared only at 0:4329 and 0:51C3 (NGIC9-84, -c4). Self-test code only |
| 3 | P3M: the scaling of Ra2 (the engine-speed word) to rpm | the writer of Ra2 from the PIP period (P3M-70) |
| 4 | CCAQA: whether the tick A/D scan gate ([Rec+a9] bit 5, set by task 0x22) is open in an idle run | the limits [Rf4+12c..13a] are calibration; the outcome then depends only on the harness's A/D inputs (CCAQA-88) |
| 5 | CDAN4: 0x0F00 message handlers beyond the five tabled ones | the message dispatch at 1:5DD4 (CDAN4-04) |
| 6 | RZASA: the writer of byte 0x0374 bit 7, the gate of the only p31 arming site. Cleared at boot, not in either boot table, no direct-form or immediate-based indexed store, no ROM word 0x0374 | the 228 pointer stores of the walk (RZASA-c4) |
| 7 | RZASA: whether p33 is armed in an idle run: the value 9:5D1C computes into byte 0x0482 (armed when below 0x80; both boot tables preset 0x80), and the 0:29E3-0:2B5C path to 0:2C36 (Rab bits 0-1, word 0x0370, RAM limits 0xF230-0xF23E) | 9:5D1C; 0:29E3 (RZASA-c3) |
| 8 | NGIC9, NGICA2Z: any writer, other than the timer list 1:87B6, that resets byte 0x0B77 ([R6c+29]). It decides whether p31 returns to 6,000 ticks after the first 1.53M ticks. No direct-form or immediate-based indexed store does | the pointer stores, and the diagnostic service handlers (NGIC9-c2) |

Closed in this run: the P3M state table 0x272C has 42 entries (§g.4 #8). Closed in the critic pass: CQAB1's census bank-0 ROMBANK sites (CQAB1-c3); RZASA's p32 arming (RZASA-c2); NGIC's tick-write gate in a plain run (NGIC9-c3); NGIC's p31 period rule (NGIC9-c2).

## Rows changed by the synthesis check

Every changed row is marked `corrected` and its evidence field ends with a "Synthesis check 2026-11-22" note.

| Family | Rows | Change |
|---|---|---|
| P3M | P3M-05 | the 0x272C state table has 42 live entries, traced |
| P3M | P3M-59, -60, -61, -70, -77, -89 | signed displacements: 0x020C, 0x0269, 0x094F, 0x0950; and 0x0606 (was 0x706) in P3M-70 |
| CDAN4 | CDAN4-71 | p18 needs count(18); byte 0x60 and the 0xE7 write are not proof on their own |
| CDAN6 | CDAN6-30, -31, -76, -78, -94 | signed displacements: 0x0202, 0x020A/0x020C, 0x0474, 0x100A, 0x101A |
| CDAN6 | CDAN6-08 | reachable `rombank 0` at 1:9A80 |
| CDAN6 | CDAN6-73 | the handshake writes code \| 0x40, not \| 0x10 |
| NGIC9 | NGIC9-30 | byte 0x0958; command 0x00 for the first 250 ticks |
| NGIC9 | NGIC9-47 | p17 runs with I set after its first chip read |
| NGIC9 | NGIC9-59 | HSOC 0x2C / 0x0C from task 8:BEEA |
| NGICA2Z | NGICA2Z-07, -36, -56 | signed displacements: 0x1114, 0x0D42 (the verifier's 0x0E42 withdrawn) |

The notes P3M.md, CDAN4.md, CDAN6.md, NGIC9.md and NGICA2Z.md were edited to match, together with NGIC9's crystal open point (carried over from NGICA2Z).

## Critic pass

A completeness check of this folder and the edits to eec-v.md, io-timing.md and the 8065 notes, made 2026-11-22 with the same tools and rules. New rows carry ids `-c1`, `-c2` ... and `verified` = `critic`. Scratch scripts are in `/private/tmp/claude-501/v2critic/` (not durable; every row quotes its bytes).

**Added**

| What | Rows |
|---|---|
| Every vector table of every image: 103 tables, 4,120 words, trampolines and p17 gate stubs followed. Every bank and every family member gives the §a cells | P3M-c1, CCAQA-c1, CDAN4-c1, CDAN6-c1, CQAB1-c1, RZASA-c1, NGIC9-c1, NGICA2Z-c1 |
| RZASA p32 is armed with no stimulus, from periodic-list task 8:fcf4, at timer + 6,474 | RZASA-c2 (INFERENCE for "taken") |
| RZASA p33 arming sites and their gates; p31 arming only on the HSI0 path, behind byte 0x0374 bit 7, whose setter was not found | RZASA-c3, RZASA-c4 |
| RZASA command value at each of the 31 0x0D write sites | RZASA-c5 |
| RZASA crystal: the table in use is round at 18 MHz | RZASA-c6 (INFERENCE, weak) |
| NGIC p31 period: 6,000 ticks until software timer 0x0B77 (RAM timer list 1:87B6, walked by task 8:E908) passes 0x30, about 1.53M ticks after reset, then 2,000 | NGIC9-c2, NGICA2Z-c2 (INFERENCE for 'then') |
| NGIC tick HSO write happens on every entry in a plain run | NGIC9-c3 |
| NGIC bank-0 helper 0:42E8 inline-length rule (h.2 #2 narrowed) | NGIC9-c4 |
| Pending registers written only at boot, and no 0x1C/0x1E use, for the families that had no row | CDAN6-c2, CQAB1-c2, CDAN4-c2, NGIC9-c5, NGICA2Z-c3 |
| CQAB1 census bank-0 ROMBANK sites: only 1:93fb is reachable | CQAB1-c3 (closes CQAB1-56) |

**Fixed**

- Byte quotes. A script compared every `bank:addr bytes` quote in the eight TSVs with the ROMs (2,997 after this pass). Four were wrong and are corrected (marked `corrected`, with a note): CDAN6-20 (1:7ae5 is `af,4d,...`, 1:7b7f is `2a,2e`), CDAN6-46 (1:88dd is `2f,6b`), RZASA-13 (`ldzbw R5a,1` is at 0:5f52, not 0:5f50). The other 18 mismatches (15 in earlier rows, 3 in RZASA-c2) quote a named member (CCA1, MPON, NGIC9A5) and match that member.
- §a: the RZASA live-set line now says which of p31-33 are armed and how. §b: the "common to all eight" lines cite a row per family. §c: the NGIC slot parentheticals said the same slots twice in hex as if they differed. §d: RZASA crystal. §e: CDAN4's R77 count (254 kicked ticks, as CQAB1). §f.2: RZASA p32, p33 and p31 assertions, p39 re-arm base; NGIC p31 period and a p32 observable (word Re0). §h.2: items #6-#8 added, #2 narrowed, the "none changes §a-§f" sentence made exact.
- Claim counts above recomputed from the TSVs.

**Still open after this pass**

- ROM-decided, not finished: §h.2 #1-#8. The ones that matter for the oracle are #6 (RZASA 0x0374 writer: it decides whether p31 can be taken with HSI0 edges), #7 (whether RZASA p33 is taken in an idle run) and #8 (any reset of NGIC 0x0B77). Each needs the walk's pointer stores resolved (228 in RZASA CBR2), which this pass did not do. #5 (CDAN4 message handlers) has not been shown to be free of mask, pending or 0x0D writes.
- The bare-address signed-displacement audit (Method 4) is still partial: only bracketed `[Rxx+dd]` forms were checked mechanically.
- Outside the ROM: §h.1 unchanged.
