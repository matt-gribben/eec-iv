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
| CVAF1 | 3 (DNL0 reference, BNQ0, MEZ0) | [CVAF1.md](./CVAF1.md) | [CVAF1.tsv](./CVAF1.tsv) |
| JCOL | 1 (JCOL_170919c2_NW, compared with CVAF1) | [JCOL.md](./JCOL.md) | [JCOL.tsv](./JCOL.tsv) |
| MPAL6 | 1 (HIA0, `Roger_Stock.bin`) | [MPAL6.md](./MPAL6.md) | [MPAL6.tsv](./MPAL6.tsv) |
| N9XJ6 | 1 | [N9XJ6.md](./N9XJ6.md) | [N9XJ6.tsv](./N9XJ6.tsv) |
| N9XL1 | 1 | [N9XL1.md](./N9XL1.md) | [N9XL1.tsv](./N9XL1.tsv) |
| ATAFF | 1 (RUTH) | [ATAFF.md](./ATAFF.md); V4-R [ATAFF-v4r.md](./ATAFF-v4r.md); V5-R [ATAFF-v5r.md](./ATAFF-v5r.md) | [ATAFF.tsv](./ATAFF.tsv) |
| PYAF2 | 1 (2L2AAC_PYAF246; on `main`, not on this branch) | [PYAF2.md](./PYAF2.md); V4-R [PYAF2-v4r.md](./PYAF2-v4r.md); V5-R [PYAF2-v5r.md](./PYAF2-v5r.md) | [PYAF2.tsv](./PYAF2.tsv) |
| 8065 (processor) | none | [v2r-items.md](./v2r-items.md) item 11 | [8065.tsv](./8065.tsv), [sm-ch3-states.tsv](./sm-ch3-states.tsv) |

The first eight rows are the 39 public EEC-V images plus P3M, traced on 2026-11-22. The next seven rows (nine images) were traced by V2-R on 2026-11-25. The V2-R residuals (items 2-11) are in [v2r-items.md](./v2r-items.md), and their rows (ids `<FAMILY>-r<item>-<n>`) are appended to the family tables. See "V2-R (2026-11-25)" at the end of this file. Each TSV has five columns: `id`, `claim`, `evidence`, `label`, `verified`. Rows with ids ending `-c1`, `-c2` ... were added by the critic pass (end of this file); their `verified` value was `critic`, meaning they have not had an independent re-derivation (five of them have since been superseded and are now `corrected`). Rows with ids `-h1-n` ... `-h8-n` and `-a-n` were added by the follow-up traces of 2026-11-22 (last section). Their `verified` value is `confirmed` or `corrected` when the follow-up verifier, or a point the verifier raised, re-derived them; `disputed` when the tracer disputed the verifier; and `follow-up` when the tracer wrote the row after the verifier pass with no independent check. A superseded row stays in its table, marked `corrected`, and its evidence ends with "Superseded by <id> (follow-up 2026-11-22)". Every cell in the tables below carries a claim id, or a bank:addr that the family note backs.

**`verified` in the V2-R rows (2026-11-25).**
- Every V2-R row is `follow-up`: the tracer wrote it and re-read its bytes, with no independent verifier pass. The `v2r-fam-b` run wrote `tracer` for the same meaning; integration mapped it to `follow-up`.
- The V5-R rows (`ATAFF-v2-nn`, `ATAFF-v5-nn`, `PYAF2-v5-nn`) use `confirmed` where that pass re-derived from the bytes a claim the `ataff-def` branch had made, and `corrected` where the re-derivation differed. ATAFF-v5-44 is `corrected` by the integration check (end of file).
- V4-R rows can carry a compound label such as "FACT (sites); INFERENCE (meaning)". The counts take the weakest part.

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
   - RAM addresses computed with an **unsigned** short-index displacement. The displacement is signed (`emulator/src/decode.rs`: `ShortIdx(m, self.u8() as i8)`), so `[Rd4+82]` with Rd4 = 0x0280 is 0x0202, not 0x0302. This affected P3M, CDAN6 and NGICA2Z, and one NGICA2Z verifier "correction". The audit compared each `[Rxx+dd]` in the notes against the base the ROM loads; a bare address written without its bracket form was caught only where it was looked up by hand, so other bare addresses were checked later: the follow-up audit of every bare address found no unsigned sum still in use (one wrong sum, 0x0370 in RZASA-c3, was a base or arithmetic error, not a sign error; RZASA-a-1, CQAB1-a-1). Every address in §f was checked against its instruction.
   - Places where NGIC9 and NGICA2Z (the same code, shifted by 0xC above 8:6637) disagreed, and two places where CDAN4 and CDAN6 (the same interrupt code) disagreed.

**Claim counts.** "Verifier verdicts (first pass)" counts only the rows the first verifier pass returned, so it is smaller than the table for some families. "Final" is the `verified` column now. No row of the first pass was refuted, and one of its verdicts is disputed (NGIC9-11: the verifier missed the fourth task list at 8:2785). The follow-up traces added 151 rows. Their verifier refuted one row (RZASA-h7-15, rewritten and marked `corrected`). Two rows are marked `disputed` (RZASA-h6-14, RZASA-h7-20); part-disputes with the verifier inside rows marked `corrected` are recorded in the evidence of RZASA-h6-6, RZASA-h6-10, CCAQA-h4-6 and CDAN4-h5-14. "Older rows changed" counts rows of the earlier passes that the follow-up reworded or superseded. A critic pass on the follow-up then corrected three more follow-up rows (NGIC9-h8-15, RZASA-a-4, RZASA-h7-17; end of the follow-up section).

| Family | Claims | FACT / INFERENCE / UNKNOWN | Verifier verdicts (first pass): confirmed / corrected / unverifiable | Final: confirmed / corrected / disputed / critic / follow-up | Changed in synthesis check | Critic pass: added / corrected | Follow-up: added / older rows changed |
|---|---|---|---|---|---|---|---|
| P3M | 111 | 93 / 16 / 2 | 73 / 19 / 0 | 75 / 34 / 0 / 1 / 1 | 7 rows | 1 / 0 | 17 / 3 |
| CCAQA | 112 | 93 / 17 / 2 | 74 / 17 / 0 | 84 / 27 / 0 / 1 / 0 | none | 1 / 0 | 20 / 3 |
| CDAN4 | 120 | 105 / 10 / 5 | 23 / 3 / 0 | 95 / 17 / 0 / 2 / 6 | 1 row | 2 / 0 | 23 / 3 |
| CDAN6 | 100 | 87 / 10 / 3 | 28 / 7 / 2 | 74 / 24 / 0 / 2 / 0 | 7 rows | 2 / 2 | 1 / 1 |
| CQAB1 | 82 | 62 / 18 / 2 | 53 / 23 / 2 | 47 / 32 / 0 / 3 / 0 | none | 3 / 1 | 1 / 0 |
| RZASA | 145 | 114 / 27 / 4 | 63 / 23 / 1 | 85 / 50 / 2 / 4 / 4 | none | 6 / 1 | 52 / 3 |
| NGIC9 | 133 | 109 / 24 / 0 | 23 / 4 / 0 | 103 / 22 / 1 / 3 / 4 | 3 rows | 5 / 0 | 34 / 4 |
| NGICA2Z | 94 | 77 / 14 / 3 | 30 / 7 / 1 | 81 / 10 / 0 / 2 / 1 | 3 rows | 3 / 0 | 3 / 1 |
| **Total** | **897** | 740 / 136 / 21 | 367 / 103 / 6 | 644 / 216 / 3 / 18 / 16 | 21 rows | 23 / 4 | 151 / 18 |

**V2-R counts (2026-11-25).** The table above is as of 2026-11-22. This one counts the tables as they are now, recomputed by `tools/check_claims.py`. "V2-R rows" are the rows the V2-R, V4-R and V5-R runs added, with the four rows of the review fix (ATAFF-rv-1, PYAF2-rv-1, RZASA-r10-5, -r10-6). The first-pass verifier columns do not apply to them. Of the 507 `follow-up` rows, 16 predate V2-R (the 2026-11-22 follow-up traces: CDAN4-h5-18 to -23, NGIC9-h2-10 to -12, NGIC9-h8-21, NGICA2Z-h8-2, P3M-h3-16, RZASA-h6-15, -h7-18, -h7-21, -h7-22), and 24 of the 515 V2-R rows are `confirmed` or `corrected` (ATAFF-v2/v5 21 + 1, PYAF2-v5-01, -02), so 491 V2-R rows have had no independent check.

| Family | Claims now | FACT / INFERENCE / UNKNOWN | confirmed / corrected / disputed / critic / follow-up | V2-R rows |
|---|---|---|---|---|
| P3M | 114 | 95 / 17 / 2 | 75 / 34 / 0 / 1 / 4 | 3 |
| CCAQA | 116 | 96 / 18 / 2 | 84 / 27 / 0 / 1 / 4 | 4 |
| CDAN4 | 132 | 114 / 13 / 5 | 95 / 17 / 0 / 2 / 18 | 12 |
| CDAN6 | 100 | 87 / 10 / 3 | 74 / 24 / 0 / 2 / 0 | 0 |
| CQAB1 | 83 | 63 / 18 / 2 | 47 / 32 / 0 / 3 / 1 | 1 |
| RZASA | 165 | 129 / 32 / 4 | 85 / 50 / 2 / 4 / 24 | 20 |
| NGIC9 | 156 | 128 / 28 / 0 | 103 / 22 / 1 / 3 / 27 | 23 |
| NGICA2Z | 95 | 78 / 14 / 3 | 81 / 10 / 0 / 2 / 2 | 1 |
| CVAF1 | 58 | 49 / 9 / 0 | 0 / 0 / 0 / 0 / 58 | 58 |
| JCOL | 15 | 13 / 2 / 0 | 0 / 0 / 0 / 0 / 15 | 15 |
| MPAL6 | 40 | 34 / 6 / 0 | 0 / 0 / 0 / 0 / 40 | 40 |
| N9XJ6 | 30 | 28 / 2 / 0 | 0 / 0 / 0 / 0 / 30 | 30 |
| N9XL1 | 21 | 19 / 2 / 0 | 0 / 0 / 0 / 0 / 21 | 21 |
| ATAFF | 192 | 154 / 38 / 0 | 21 / 1 / 0 / 0 / 170 | 192 |
| PYAF2 | 91 | 71 / 19 / 1 | 2 / 0 / 0 / 0 / 89 | 91 |
| 8065 | 4 | 3 / 1 / 0 | 0 / 0 / 0 / 0 / 4 | 4 |
| **Total** | **1,412** | 1,161 / 229 / 22 | 667 / 217 / 3 / 18 / 507 | 515 |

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
| RZASA | 0-7, 17, 18, 30-34, 39 | 0-7, 17, 18, 30, 32, 33, 39, each of p31-33 only on the NOP at 8:304F (§b). p32 is armed with no stimulus from the periodic list (RZASA-c2). p33 never without HSI0 edges, under H4 and H12, while the selector code stays 0x0E (RZASA-h7-16; §h.2 #7). Its periodic-task site 9:5f22 needs word timer 0x1540 <= 0x80, which only a 0x0F00-device message of type 5 with byte 2 = 0x0C gives (handler 0:759f, store 0:75cc), so H4 closes it even with edges (RZASA-h7-17). With H7, p33 can come from 9:8e91 (HSI0 path) or from the tick site 0:2c55 on a commanded gear change (RZASA-h7-15). p31 only on the HSI0 path, on an event that leaves HSI0 low, while byte 0x0374 bit 7 is set. Under H4, only the load-rise detector 0:3643 sets that bit (0:36e4); with H4 lifted, a long tester request to the copy at 0:6b6c could too (RZASA-h6-10). Word 0x01A6 is air per HSI0 event (flow x period), not a speed. The detector needs word 0x01A6 to rise at least 0x7E (MPON 0x93) above a reference that task 8:fe68 re-captures every main pass, [0xF220] = 3, and signed byte 0x79 in 0x3D-0x7F (MPON 0x15-0x7F). Task 8:fe44 clears the bit. So p31 is not taken with a steady HSI0 rate and steady analogue inputs (RZASA-h6-1 to -16). p34 never armed (RZASA-33) |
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
| **Pending clears** (0x09, 0x10, 0x14) | 8:2166, 2168, 216A (boot and soft restart) | 8:225B, 225D, 225F | 8:23D9, 23DB, 23DD | same | 8:23B6, 23B8, 23BA | 8:233C, 233E, 2340 | 8:2167, 2169, 216B (reset, and the tester-driven warm restart 0:5262 in NGIC9 and NGICA2Z, NGIC9-h8-15, NGICA2Z-h8-2) |
| **First EI that leaves I set** | 8:21CE | 8:2281 | 8:23FF | 8:23FF | 8:23DC | 8:2384, then `reteialt` | 8:24FA |
| **Mask routine and cadence** | 0x65E2: boot 8:20FC, then task 0x5F73 each pass | 8:2283: boot 8:2165, then task 5 (8:399E) each pass | 8:2401: boot 8:214D, then bg05 (8:30D7) once per cycle of the 72-entry task table | same | 8:23DE: boot 8:214D, then task 8:30EC each pass | block 8:2400-2413: boot, then task 8:324C each pass | 8:2502: boot 8:2176, then 8:275C at the end of each pass |
| **Gate for p17 (INT)** | none: mask bit 1 is set from calibration | Rb1.5, set only at 1:73F5 when companion reg 0x54 = 2, reg 0x50 = 0x10 and (reg 0x53 & 0x70) = 0x70 | Ra8.5, set only at 1:88CC when reg 0x54 = 2 and reg 0x50 = 0x10 | same | Ra8.5, set at 1:8B83, same probe | Ra3.5, probe 0:62F5, same values; cleared again if a later probe fails | R99.7, set at 8:AD18 / 8:AD24, same values |
| Claims | P3M-21 to -29 | CCAQA-31 to -39 | CDAN4-31 to -41 | CDAN6-37 to -48 | CQAB1-32 to -38 | RZASA-23 to -33 | NGIC9-17 to -28; NGICA2Z-36 to -44 |

Common to all eight:
- Nothing ever writes a pending register except the boot clears, so no source is raised by software (P3M-24, CCAQA-37, CDAN4-37, CDAN6-c2, CQAB1-c2, RZASA-30, NGIC9-17, NGICA2Z-36). In CDAN4 and CDAN6 there is no ROM-fixed pending write, but host data on the 0x0F00 message paths can write any address (CDAN4-h5-10, -h5-18 to -h5-21; §f.1 H4).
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
| CCAQA | 1:5A44 `incb` | R6F, reloaded per task at 8:235B (about 255 ms) | 8:F225 (tick A/D read, every 4th tick while [Rec+a9] bit 5; that bit stays 0 in an idle run, so this read never runs there, CCAQA-h4-18); 1:5FE3, 1:644F reads and 1:6AF5 `incb` on the HSI path | 8:3617 (task 4), 8:3FEE (task 5) | 8:2170, 8:2327; 8:99F2 self-test | CCAQA-62 to -66 |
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
| H4 | **Companion at 0x0F00/0x0F01 silent**: register 0x54 does not read 2 | all banked families | keeps p17 masked, so p17 count = 0. To test p17, model reg 0x54 = 2 and reg 0x50 = 0x10 (CCAQA also needs (reg 0x53 & 0x70) = 0x70). It also keeps the NGIC p31 period at 2,000 ticks after the first ~1.53M ticks: every run-time writer of 0x0B77 other than the timer list sits behind R99 bit 7 (NGIC9-h8-12). It shuts RZASA's p33 site 9:5f22, even with HSI0 edges (RZASA-h7-17). When H4 is lifted to test p17 in CDAN4/CDAN6, every 0x0F00 frame must be 4 to 36 bytes long, with frame byte 0 in 0-3. A service 0x2A request must be at most 15 bytes. Each receive poll must end on a 0x0F02 word that is even and 0x0000-0x001E, because bg27 may resend with it. No tester download (0x34/0x36) may target 0x00-0x23, and no 0xB1 jump may be used. Otherwise masks, pending registers or the bank register can be written from bg27/bg70 (CDAN4-h5-23) |
| H5 | **INT pin held low** | P3M | P3M unmasks p17 from calibration, with no probe (P3M-21). This also keeps the INT-link override of Ra2 off (task 0x764C, table 0x4992 entry 12; P3M-h3-2) |
| H6 | **[0x0D01] reads neither 0x2A nor 0x3B; 0xE002 (1:E002) does not keep a write** | P3M (both); CCAQA (0x3B); every banked family (0xE002) | 0x2A turns on the P3M console path and p31; 0x3B makes the background call RAM at 0x1000 / 0x1800; a writable 0xE002 makes it call RAM at 0x1F1C (P3M-07, -20; CCAQA-72, -73; CDAN6-92; CQAB1-77) |
| H7 | **HSI0 edges**, including rising data | P3M, CCAQA, CDAN4, CDAN6, CQAB1, RZASA | needed to raise p18. CCAQA records the edge time only on an accepted change to 1 (CCAQA-70). CCAQA: HSI5 must read 0 in every FIFO entry made by the HSI0 stimulus, because 1:59bf counts a vehicle-speed pulse on each entry whose data bit 5 is 1 (CCAQA-h4-10); the tick reaches the FIFO loop only through 1:5b57 (IOS bit 2). RZASA: p31 needs events that leave HSI0 at level 0, because 1:319D = 1 (RZASA-h6-2). P3M: see the H7 note below the table |
| H8 | **A lone read of 0x0D pops the HSI FIFO** and clears IOS b2 when it empties | all | every boot flush reads only 0x0D in a loop while IOS b2 is set (P3M-87, NGICA2Z-80) |
| H9 | **Byte reads of 0x10 and 0x18 return the real low byte** | CDAN4, CDAN6, CQAB1, RZASA | the p39 handler and the injector scheduler bit-test them (CDAN4-79, CDAN6-86, CQAB1-63, RZASA-30). Silicon behaviour is UNKNOWN; this is what the ROM expects |
| H10 | **EI is followed by one serviceable instruction**: a pending interrupt is taken after the first instruction after EI | RZASA | p31-33 can only enter on the NOP at 8:304F (RZASA-76) |
| H11 | **A/D channel 11 reads high** (0x8BC0 or above) for a normal run | P3M | low starts the key-on self-test and the ROM checksum; that is the case for the checksum and the 8:4380 kick (P3M-69, -70) |
| H12 | **RZASA power-up RAM that the boot neither clears nor presets.** Either keep-alive byte 0x07A1 reads 0, or the first main-list pass sees selector code 0x0E. The second holds when the selector inputs read low (R56 bit 2, R66 bits 0 and 4, and word 0x015A at or below its threshold decode to 0x0E) and bytes 0x0A00, 0x0A04 and 0x0A06 have bit 7 clear. Zeroed RAM with low selector inputs meets both | RZASA | with a drive code on the first pass, a 0x07A1 above the first commanded gear is a downward gear change, which arms p33 from the tick. Bit 7 in 0x0A00/04/06 forces drive code 8 through 0xF1BE (RZASA-h7-18, -h7-21, -h7-22). Keep-alive word 0x07EC is not part of H12 (RZASA-h7-20) |

**Conditions added by V2-R (2026-11-25).** H13 is the plan's name (D8). The `Hx-` tags are provisional: the plan numbers them when it is re-baselined. Hx-AD and Hx-D come from the V4-R notes. Hx-ADE and Hx-W were named at integration, for conditions the notes state without a tag (`plan-deltas.md`, choice 5).

| # | Condition | Families | Why (claim) |
|---|---|---|---|
| H13 | **The 0x0C80-0x0C9F window reads 0x00**, or at least bit 3 clear in 0x0C8A, 0x0C95 and 0x0C96 | every banked family except CCAQA, which never addresses the window | every untimed poll on the window waits for bit 3 = 0. CDAN4, CDAN6, CQAB1, RUTH and PYAF2 poll in the tick with I = 0. Timed polls (RZASA 0:21B6, PYAF2 0:2177 on 0x0C8C bit 1) end at their deadlines whatever the reply (NGIC9-r3-1, CDAN4-r3-1, RZASA-r3-1, CVAF1-r3-1, ATAFF-r3-1, PYAF2-r3-1) |
| Hx-AD | **The expander's external converter answers.** After LSO A = 0x40\|ch (0xE1 for ch 1), LSI A = 0xC0\|ch when done and LSI C:B carry the value of channel ch | ATAFF and PYAF2 (FACT); RZASA reads its flow input through the same registers (RZASA-h6-13); the other RZASA-derived 256 KB families by INFERENCE | without it RUTH and PYAF2 read MAF and every expander word as 0 (ATAFF-v4-10 to -17; PYAF2-v4r.md §2; rom-evidence-v4r.md §5) |
| Hx-D | **LSI D echoes the LSO D byte written**, at least its low 7 bits (RZASA compares the low 5) | RZASA (with H7), ATAFF, PYAF2, N9XJ6, N9XL1 | RZASA's HSI-tree exchanges 0:2F88 and 0:306B loop for ever without it, and an idle run reaches none of them (RZASA-r2-1, -r2-2). RUTH's bank-9 exchanges (ATAFF-41), PYAF2 (PYAF2-36), N9XJ6 8:BF6E (N9XJ6-30), N9XL1 8:CC61 |
| Hx-ADE | **The immediate A/D echoes the started channel** in the low nibble of 0x04 | ATAFF (task 4, 8:25E0-25E7); CCAQA's tick scan (the note below) | otherwise RUTH's task 4 retries for ever, the tick's kicks stop after 255 ticks and the watchdog resets (ATAFF-v2-30) |
| Hx-W | **An odd word-direct register operand addresses bank-1 RAM** 0x100 + (n - 1) (HWREF Table 6-6), the same cells an indexed access reaches | CVAF1, JCOL, MPAL6, PYAF2, ATAFF, as RZASA's R3F (§b); CDAN4 FTE1 (XF-v4-15) | MPAL6's p39 loads ASP from word-direct Rf5, which the boot copy fills at indexed 0x01F4 (MPAL6-08); CVAF1's writes to R9 and Rd at 0:473B and 0:469D are RAM, not the pending register and the HSO command (CVAF1-25). RUTH: the word pair 0:33A2 `ldw R48,R93` / 0:33A5 `stw R48,R95` / 0:33BB `stw R4C,R93` is 0x0192/0x0194 here; if the odd bit were ignored instead (the emulator's `WordDirectA0::IgnoredEvenBank` variant), 0:33A5 would write 0x94-0x95 over the tick counter R94 (ATAFF-25, ATAFF-rv-1). The rpm word 8:4C88 `stw R34,R77` would sit on the flag bytes R76 and R77. PYAF2's R93 tick counter depends on it the same way (PYAF2-19, -41) |

Conditions per V2-R family (from each note's §f.1):

| Family | Needs |
|---|---|
| CVAF1, JCOL | H1, H2, H3, H4, H6 (0xE002), H7, H8, H9, H10, H13, Hx-W |
| MPAL6 | H1 (the loopback runs on one tick in four), H2, H3, H4, H6, H7, H8, H9, H10, H13, Hx-W |
| N9XJ6, N9XL1 | H2/H3, H4, H6, H8, Hx-D. H1 does not apply |
| ATAFF | H1, H2/H3, H4, H6 (`call 1f1c` at 8:F0A3), H7, H8, H9, H13, Hx-AD, Hx-D, Hx-ADE, Hx-W |
| PYAF2 | H1 (every fourth tick), H3, H4, H6, H7, H8, H10, H13, Hx-AD, Hx-D, Hx-W |

**H7 in a running-engine P3M test** (P3M-h3-1, -10, -12 to -16). Ra2 = ((11,250,703 div hi16(P<<n)) << n) >> 16. P is the rising-to-rising HSI0 period in ticks and n the normalise count. Task 0x6748 is in all three task lists and writes Ra2 on the pass after an accepted rising edge that came with R95.4 set. That is normally the second accepted rising edge after boot or a stall. The exception: if an edge is accepted after 0x060A has reached 0x333 but before task 0x6748's next pass, Ra2 is computed from that edge's period (about 0.8 s, Ra2 about 75) on the pass after the stall branch (P3M-h3-15). Ra2 is held between edges and cleared once no accepted rising edge has come for 0x333 timer units (about 0.80 s). In lists 0 and 1, Re0.7 clears only when P <= 9,344 ticks (Ra2 > 0x04B0) and the gates at 8:5CC8-5CD5 pass. While clear, it is set again when P >= 56,254 ticks (Ra2 < 0x00C8). In list 2, Re0.7 holds its value. The 0x272C exit (8:3EF4-3F1B) reruns the RAM clear and OR table, so Ra2 = 0 and Re0.7 = 1, and the module restarts at list 0 (P3M-h3-16). With no HSI0 edges, Ra2 = 0 and Re0.7 = 1 for the whole run.

### f.2 Assertions per family

Notation: `count(p) > 0` means taken at least once in the run; `count(p) = 0` means never taken.

| Family | Must be taken with no stimulus | Must be taken with a stimulus | Must never be taken (count = 0) | p30 observable (FACT) | HSI-side observable (FACT) |
|---|---|---|---|---|---|
| **P3M** | p30: first entry at boot timer + 3; after that, entries no more than 188 ticks plus entry latency apart. Gaps can be shorter, because the early re-arm at 8:4191 targets timer + 0x26 to 0x1D5 (P3M-34) | p18 with H7; p0-7 once injector pulses overlap (engine running); p17 on each INT rising edge | every `—` priority, including p8 and p9: 0x88 sets pending bit 8 but mask #1 = 0x00FF (P3M-41); p31 under H6 | word **0x020C** = timer at each entry (8:4153 `stw R6,[R64+8c]`, R64 = 0x0280); **Rc3 bit 3** toggles each entry (8:42CB); byte **0x0269** counts down every second entry and is refilled to 0xFF by the main loop (8:21E0) | no RAM write is unique to p18: count(18), or a PC hit at 8:40C3/40C6 (P3M-78) |
| **CCAQA** | p30: gaps of 187 ticks plus entry latency (never shorter, since the base is the entry time). Idle run: byte 0x1629 bit 5 stays 0, so the tick never calls 8:f204. That means no immediate A/D from the tick, and no tick access to 0x05 other than the R6f-gated incb at 1:5a44. Word 0x162C is written 0 on every tick (1:5b27). The harness supplies no A/D for the tick (CCAQA-h4-18) | p18 with H7; p0-7 and p9 when events on one channel overlap; p17 after the companion check | every `—` priority, including p39 | **R5B** +1 per entry (1:5BC3, the only writer); word **0x0202** = timer at entry (1:5A27 `stw R6,[Rd2+82]`, seeded at 8:227A) | count(18). Supporting: words 0x020A/0x020C, the time of the last accepted HSI0 change to 1 (CCAQA-70) |
| **CDAN4** | p30: gaps of 187 ticks plus entry latency | p18 with H7; p0-7 (0-5 on V6) at injector openings with T; p39 after an injector end 65,536 or more ticks ahead; p9 only in CCA1 and LLX4, once word 0x1370 is non-zero; p17 after the probe | every `—` priority; p9 in the 21 members other than CCA1 and LLX4 | **R62** +1 per completed tick (1:66A9, after the loopback at 1:6641-6660, so it needs H1); word **0x0202** = timer at entry (1:6514); **R77** never reaches 0 | count(18), or execution at 1:64C9 / 8:20A0. Byte 0x60 and the 0xE7 LSO A write also come from the tick's FIFO poll (1:663F) (CDAN4-71) |
| **CDAN6** | as CDAN4 | as CDAN4, without p9 | every `—` priority; p9 | as CDAN4: **R62** (1:66A9, after H1), word **0x0202** (1:6514) | count(18), or execution at 1:64C9 / 8:20A0. Words 0x0474 and 0x020A also move on the tick's FIFO poll (CDAN6-78) |
| **CQAB1** | p30: gaps of 187 ticks plus entry latency | p18 with H7; p0-7; p39; p17 after the probe | every `—` priority; p9 | **R62** +1 per completed tick (1:66E6, after the loopback at 1:6684-669D, so it needs H1); word **0x0202** = timer at entry (1:6552) | count(18), or a fetch at 8:20A0 / 1:6507 from the interrupt sequence. R60 and 0x020A also move on the tick's drain (CQAB1-62) |
| **RZASA** | p30: gaps of 281 ticks plus entry latency (base is the timer read at 0:2532); p39: gaps of about 2,250 ticks plus the handler's run time (re-armed at timer + [Rce+9e] = 2,250 at 0:21ab, near the end of the handler, RZASA-21). p32 (INFERENCE, RZASA-c2): armed from periodic-list task 8:fcf4 at timer + 6,474, taken on the next dispatcher NOP (H10), list address 0xABC6 in word 0x02EE; its entry shows as word 0x02EA ([Rd2+6a]) = saved ASP, non-zero, until 8:3183 clears it. Every p31-33 entry has **stacked return address 8:3050** | p18 with H7; p0-7; p33 only with H7 (9:8e91, gates not traced) or on a commanded gear change (0:2c55). Count not asserted. 9:5f22 only once H4 is lifted and a type-5 message with byte 2 = 0x0C has cleared word timer 0x1540 (RZASA-h7-15, -h7-17). p31 (INFERENCE, RZASA-h6-11): needs H7 and signed byte 0x79 in 0x3D-0x7F (MPON 0x15-0x7F), from a warm temperature input or the temperature-sensor fault ramp to 0x62 (MPON 0x69). Then, once [0xF220] = 3, word 0x01A6 must step up by at least 0x7E (MPON 0x93) within one main pass, for example a step up in the flow input at a fixed HSI0 rate. The flow input must stay inside its calibrated range, or byte 0x00A7 bit 0 switches word 0x01A6 to [0x0296]. Byte 0x0639 = 3 and 0x0374 bit 7 show it is armed. 0x97 is armed at timer + 3, and the entry runs list 0xABC2 (MPON 0xAC52) = 8:fe44, 8:3183; p17 after the probe | every `d` priority; p34; p31 without H7 (RZASA-c4), and under H7 with a steady HSI0 rate and steady analogue inputs (INFERENCE, RZASA-h6-11). Byte 0x79 is rewritten from the temperature input on every pass, so the boot preset 0x1E does not hold it off. p33 without H7, under H4 and H12, with the selector code constant at 0x0E (RZASA-h7-16, -h7-19) | **R64** +1 per completed tick (0:272B, after the loopback at 0:2691-26AA, so it needs H1); **R76** below 0xFF shows only that the tick was entered (0:253A). p39: R22 (ASP, word 0x22) and word R3B (bank-1 RAM 0x013A) switch to the periodic list | count(18), or PC 0:24C2, or return address 0x2D5B pushed at 0:24C7 (RZASA-72) |
| **NGIC9, NGICA2Z** | p30: exactly one per 250 ticks on average (drift-free: Rb8 += 0xFA); p31: one per 6,000 ticks until byte timer 0x0B77 passes 0x30 (0x0D44 bit 2 follows 0x0B77 <= 0x30; the timer gains 1 per 31,250 ticks and saturates at 0xFF), about 1,531,250 ticks after reset. Then one per 2,000 for the rest of the run under H4 (NGIC9-c2, NGIC9-h8-1 to -h8-21, NGICA2Z-c2, NGICA2Z-h8-1, -h8-2); p32: one per 5,000 ticks, word Re0 += 0x1388 per entry (NGIC9 8:7748, NGICA2Z 8:7754) | p17 only after the probe (H4 lifted). With H4 lifted (R99 bit 7 set at 8:AD18, NGICA2Z 8:AD24), the tester can bring back the 6,000-tick p31 period in four ways. (1) Every companion message whose first byte is 0 clears 0x0B77 at 0:2797, so p31 runs at 6,000 for the next 48-49 timer periods. (2) A self-test mode started by service 0x31 ends in a warm restart (0:363a -> 0:5262 -> 8:24fc -> 8:20ea). Its RAM clear 8:20f7 zeroes 0x0B77, 0x0D44, the timer-list base 0x0657-0x065B and R99. The first timer-list pass then adds about (24-bit master timer)/31,250 periods, so a 6,000 phase follows only if that timer is under about 1.53M ticks. (3) Services 0x34/0x36 can write 0x0B77 directly. (4) Download mode (task list 0xBC: no 8:E908, no 0:2128) freezes 0x0B77 and 0x0D44 bit 2, and 0x0B77 can wrap when the timer list resumes (NGIC9-h8-1, -h8-10, -h8-13, -h8-15 to -h8-19) | **p18**, even with HSI0 edges: mask bit 2 is never set; p0-16, p19-29, p33-39 | word **Rb6** +1 per entry (8:301B); byte **Rb5** +1 per body pass (8:3322); **Rb8** += 0xFA per entry (8:31EE). p31: word **Rd4** +1 per entry (8:4C6E) | count(18) = 0, and HSI data serviced from inside p30: byte reads of 0x0D at 8:2FAD with R9F following the pins (NGIC9-79, -80; NGICA2Z-76, -77) |

**The V2-R families (2026-11-25).** Same columns. The claims are in each note's §f.2 row and in `oracle.tsv`.

| Family | Must be taken with no stimulus | Must be taken with a stimulus | Must never be taken (count = 0) | p30 observable (FACT) | HSI-side observable (FACT) |
|---|---|---|---|---|---|
| **CVAF1** | p30: gaps of 250 ticks plus entry latency (base: the timer read at 0:2278); the first entry about 3 ticks after the boot timer read at 8:23AC. p39: gaps of 2,000 ticks plus the handler's run time (re-armed at 0:21A2). p32 (INFERENCE): armed at timer + 5,755 by periodic-list task 8:FA23, taken on the NOP at 8:2DF0. Every p31-34 entry stacks 8:2DF1 | p18 with H7; p0-7 at starts 0xA0+n (engine running); p17 after the probe. p33: count not asserted (three arm sites behind data gates) | every default priority (10-16, 19-29, 35-38); p8; p9 (0x89 only behind [1:4778] = 0); p31 and p34 (no 0x97 or 0x9A written, INFERENCE); p17 under H4 | byte **R64** +1 per completed tick (0:24A4, needs H1); R77 below 0xFF shows only that the tick was entered | count(18), or a fetch at 0:21B7 with the push of 0x2A1D at 0:21BB |
| **JCOL** | as CVAF1 (JCOL-15) | as CVAF1 | as CVAF1, and p22 even after 8:33B8 sets I/O pending bit 6 (JCOL-06) | as CVAF1 | as CVAF1 |
| **MPAL6** | p30: gaps of 250 ticks plus entry latency (base: 0:2250); the first entry about 3 ticks after 8:23B1. p39: gaps of 2,000 plus the run time (0:223F). Every p31/p33/p34 entry stacks 8:24D3 | p18 with H7; p0-7 at starts 0xA0+n; p17 after the probe. p31, p33, p34: count not asserted | every default priority (10-16, 19-29, 35-38); p32 (default stub, never armed); p8 and p9 (INFERENCE: cylinder count 1:5C4A = 8); p17 under H4 | byte **R70** +1 per entry (0:23C2, before the loopback); R70 passes 2 only if H1 answers | count(18), or 0:210B with the push of 0x2B17 at 0:2110 |
| **N9XJ6** | p30: one per 219 ticks on average (drift-free, Rb8 += 0xDB at 8:2F2F); p31: one per 1,750 ticks for the whole run; p32: one per 4,375 ticks | p17 only after the probe | **p18**, even with HSI0 edges; p0-16, p19-29, p33-39 | word **Rb6** +1 per entry (8:2E11); byte **Rb5** +1 per body pass (8:3003); word 0x0AD8 = timer at entry; p31: word **Rd4** +1 per entry (8:435C) | count(18) = 0, and the FIFO drained inside p30 (byte reads of 0x0D at 8:2DA4, Ra0 following the pins) |
| **N9XL1** | as N9XJ6 (219, 1,750 and 4,375 ticks) | p17 only after the probe | as N9XJ6 | **Rb6** +1 per entry (8:2FB3); **Rb5** +1 per body pass (8:32B0); **Rb8** += 0xDB (8:3183); word 0x0AD0 = timer at entry; p31: **Rd4** +1 (8:4A9D) | count(18) = 0, and byte reads of 0x0D at 8:2F46 with R9F following the pins |
| **ATAFF** | p30: the first entry at boot timer + 3, then gaps of 187 ticks plus entry latency (base: 0:21C1). Needs H1, H13 and Hx-ADE to keep running | p18 with H7; p0-5 at each long-pulse start 0xA0+n; p39 after an injector close 65,536 or more ticks ahead (0x9F at timer + 10,000); p17 after the probe | every default priority (8, 10-16, 19-29, 31-38); p6 and p7 (masked, 0x12 = 0x023F); p9 (never raised, 1:3F04 = 00); p17 under H4 | word **0x0214** = timer at each entry (0:21C1); byte **R94** +1 per completed loopback (0:2393, needs H1; "only writer" needs Hx-W and is INFERENCE, ATAFF-25) | count(18), or 0:2114, or the push of 0x27B3 at 0:2118 |
| **PYAF2** | p30: gaps of 250 ticks plus entry latency (base: 0:2524). p39: gaps of about 2,000 ticks plus the run time to 0:2512 | p18 with H7; p0-5 on long injector pulses (INFERENCE); p17 after the probe. p31, p33, p34: taken only on the NOP at 8:2463, return address 8:2464; count not asserted | every default priority (8-16, 19-29, 35-38); p32 (no 0x98 anywhere, INFERENCE); p6, p7 (INFERENCE); p17 under H4 | byte **R93** +1 per entry (0:25C9; "only writer" is INFERENCE); PC **0:2605** past the loopback on every fourth entry (needs H1) | count(18), or 0:2409, or the push of 0x2FF8 at 0:240E |

**The oracle file.** Every assertion above, for all fifteen families, is one row of [`oracle.tsv`](./oracle.tsv): 220 rows with the columns `family`, `priority`, `kind` (must or must-not), `stimulus`, `gap_ticks` (expected gap, blank if none), `observable`, `label` and `claim`. A priority cell can hold a list or ranges (`8, 10-16`) or `-` for a non-interrupt assertion; it names the interrupt the assertion is about, so NGIC9's, NGICA2Z's, N9XJ6's and N9XL1's FIFO drain inside p30 is a priority-30 row, not a priority-18 row. The two optional checks below (the CCAQA tick A/D scan and RZASA's first boot frame) are rows too. Proof 2 for the new families: p30 with no stimulus and p18 under H7 (CVAF1, JCOL, MPAL6, ATAFF, PYAF2); p30-32 and count(18) = 0 with edges (N9XJ6, N9XL1, as NGIC).

**CCAQA tick A/D scan with a stimulus** (optional test; CCAQA-h4-8, -h4-11, -h4-15, -h4-16, -h4-19). To open the gate (byte 0x1629 bit 5) the harness needs all of these: an HSI0 cylinder period of 2143-2999 ticks (A4X2) or 1940-2811 ticks (VML0); HSI5 at one pulse per 1125-2766 ticks (A4X2) or 1535-2766 ticks (VML0); ECT on ch8 with word 4747-11236; ACT on ch9 with word 20256-59562; closed loop for more than 10 s with both LAMBSE in 0x7334-0x8CCC; and load inside the window. The A/D model must also complete immediate conversions and echo the channel number in the low nibble of 0x04, or the tick spins at 8:f213 or 8:f21f with I = 0. The RAM test in task 0x38 (8:99e4) writes and reads back 0x1000-0x17FF under DI, so the RAM model must read back what was written.

**RZASA first boot expander frame as an M3 check** (INFERENCE, RZASA-h1-10). With an M3-correct bus, the first frame's D byte (8:221C) is 0x08. A bus that does not keep data-bank-1 RAM writes at 0xF000-0xF4C1 gives 0x0A in both members. A DIVW that failed to set V on this overflow would give 0x0F.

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
| 12 | Where tester-supplied jump targets go | all banked | a RAM word written only by diagnostic service 0xB1 from the request (0x1004 in CQAB1 and RZASA; 0x0B6C in NGIC9 and NGICA2Z; CCAQA 1:74A8/1:8197 and CDAN4 1:89C6/1:9992 are the same kind. CDAN4's word is 0x1004: among ROM-fixed code only service 0xB1 at 1:9674 writes it, but a frame over 0x0A28 bytes also reaches it, CDAN4-h5-11, -h5-21) |
| 13 | What the outputs drive: HSO8 and HSO9 as SPOUT, SAW or tach; LSO3 in RZASA; pins A-F | all | single pulses timed from the HSI0 edge (INFERENCE: spark) |
| 14 | The crystal of a real module | all | 18 MHz in five families; NGIC constants imply 24 MHz; RZASA open (§d) |
| 15 | What the 0x0F00 device sends: frame byte 0 (the ROM expects 0-3 and does not bound it), frame length (no limit), and the 0x0F02 word that ends each poll (bg27 reuses it as a message index at 1:892b). Also what a tester sends to services 0x34/0x36, 0x23/0x2C and 0xB1. Also, on the silicon, the order of the store and the auto-increment when `stb Rx,[R46++]` stores into R46 itself (service 0x2A) | CDAN4, CDAN6 | the limits in §f.1 H4 (CDAN4-h5-14, -h5-22, -h5-23) |
| 16 | Power-up content of RAM the boot does not clear (RZASA 0x07A1; 0x0A00, 0x0A04, 0x0A06 bit 7) | RZASA | the ROM takes whatever keep-alive RAM holds; H12 is the harness choice (RZASA-h7-13) |
| 17 | What a tester sends to the NGIC diagnostic receiver: the message index at 0:2320 has no range check (index 185 would run the 0:4BB2 `ad3w R6` word write), the receive fill at 0:22FB/0:2313 has no length bound, and 0:32BA calls an address the tester supplies | NGIC9, NGICA2Z | none of these can change a 0:42E8 or 0:42E5 length; all run behind R99 bit 7 (NGIC9-h2-13) |

### h.2 Decided by the ROM, trace still to finish

None of these is UNKNOWN. Each is a code path whose outcome the ROM fixes and that is not finished. The follow-up traces of 2026-11-22 closed #1, #3, #4, #5 and #8, the setter, gates and steady-input verdict of #6, and the idle case of #7 (list below the table). Three rows remain, narrowed. #2 changes no row of §a-§f. #6's open part sets only the size of the p31 stimulus in §f.2. #7's open part matters with HSI0 edges or a drive selector code, where §f.2 asserts no p33 count, and it also decides whether the selector code that the idle-run assertion assumes stays at 0x0E.

| # | Item | Where to start |
|---|---|---|
| 2 | NGIC9, NGICA2Z: 0:42E8 takes 6 inline bytes at all 28 sites, and 0:42E5 takes 4 at its 26, given R86 bit 6 clear on entry to bank 0 (NGIC9-h2-2, -h2-3; NGICA2Z-h2-1). The base case NGIC9-h2-8 is INFERENCE: the bank-8 pointer stores listed in NGIC9-h2-12 are not yet traced to rule out 0x0086. It matters: with bit 6 set on entry, 10 sites would take 4 bytes (NGIC9-h2-10) | the long-indexed bank-8 stores with a variable index (8:2805 ... 8:6661), the upward runs 8:2479, 8:abbe and 8:9413/9449, the pointers at 8:4938-4952 and 8:8418/8438, and the stack depth (NGIC9-h2-12; NGICA2Z shifted by 0xC above 8:6637) |
| 6 | RZASA: the size of the p31 stimulus. The setter of 0x0374 bit 7 and the gates are closed (below) | the scale of word 0x01A6 against the flow input and the HSI0 period (0:4d6f, 0:4e2b-0:4f69); the run-time values of the limits the CBR2 clamp 0:5250-0:5286 applies: Ra1 (word 0x01A0), [0x136E], [0x028C] and [0x0286] (RZASA-h6-14); the triggers of R8c bit 3, byte 0x064F bit 3 and R9a bit 0, which also switch word 0x01A6 to [0x0296] through byte 0x00A7 bit 0 (9:be71-9:be86, RZASA-h6-16). The steady-input verdict (INFERENCE, RZASA-h6-11) assumes those switches hold still too (RZASA-h6-16) |
| 7 | RZASA: p33 with HSI0 edges or a drive selector code. The idle case is closed (below). The 0:29E3-0:2B5C path compares word 0x03F0 ([Rd4+70]), not 0x0370 (RZASA-a-1, -h7-8) | the with-edges gates of 9:8d49-9:8e91 ([0x03FD] bits 5 and 7, cal 1:319D against R62 bit 0, the R50 ratios); with a drive selector code (6, 8 or 0x0A), the desired-gear schedule 8:d2af / 9:6c0f / 8:d4ac at standstill and the engaged-gear byte 0x1289 (9:fc85); the run-time writers of 0x0A00/0x0A04/0x0A06 and of R91 bit 6, which decide whether [0xF1BE] stays 0 after the first pass, and so whether the selector code stays 0x0E in an idle run, as §f.2 assumes (RZASA-h7-15, -h7-16, -h7-21, -h7-22) |

**V2-R (2026-11-25).** #2 is closed for walked code: 0:42E8 takes 6 inline bytes at all 28 sites and 0:42E5 takes 4 at its 26. Only tester services 0x2A and 0x36 can change byte 0x0086. The stack depth stays INFERENCE (NGIC9-r5-1 to -r5-6). For #7, the selector question is closed for the idle run. 1:5A37 = 01 selects monitor 9:6188, whose counters 0xF1C2/0xF1C4 never rise with raw code 0x0E, so [0xF1BE] stays 0 and the code stays 0x0E. "No other setter" stays INFERENCE because 0:F88D's 15 callers are not bounded (RZASA-r6-1 to -r6-8). The with-edges case of #7 and the stimulus size of #6 are still open (V4-R progress in `research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md` §6).

**Closed in the follow-up (2026-11-22).**

- **#1, RZASA first boot expander frame** (8:221C): C = 0x00, D = 0x08 in both members (RZASA-h1-1 to -h1-9). The §h.2 wording "and calls 9:6C0F" was wrong: 9:6C0F is not reached at boot, because 9:6BBD (MPON 9:6C61) clears byte 0x1049.
- **#3, P3M Ra2 scaling.** Task 0x6748 writes Ra2 at 8:67BA as ((11,250,703 div hi16(P<<n)) << n) >> 16, with P the HSI0 rising-to-rising period in ticks. Ra2 = 4 x rpm at 18 MHz (INFERENCE: crystal and one PIP per firing), so 0x00C8 is 50 rpm and 0x04B0 is 300 rpm. With no PIP, Ra2 = 0 for the whole run (P3M-h3-1 to -h3-17).
- **#4, CCAQA tick A/D scan gate** (CCAQA-h4-4 to -h4-8, -h4-10, -h4-19, -h4-20). In an idle run, bit 5 of 0x1629 ([Rec+a9]) stays 0. It is set only at 8:f016, behind R89 bit 5 and behind [Rec+a4] bit 3. R89 bit 5 is set only at 8:7a82, once the engine-running flag (Ra4 bit 2 clear) has been clear for a total of at least 4 s since power-up. Ra4 is 0x84 from the boot OR table, and clearing bit 2 needs engine speed from HSI0 edges. [Rec+a4] bit 3 needs vehicle speed from HSI5 pulses and engine speed from HSI0. No A/D input alone opens it. The old wording, "the outcome then depends only on the harness's A/D inputs", was wrong.
- **#5, CDAN4 0x0F00 message handlers** (CDAN4-h5-1 to -h5-23). For the ids the ROM queues, 1:5dd4 reaches only 1:73c5 (id 0x28), which writes no SFR. 1:8f41, 8dfc, 9719 and 973c, and the 18 services of 1:5e12, are dispatched from 1:5e02 in bg27/bg70 behind Ra8.5. None has a ROM-fixed write to a mask, a pending register or 0x0D/0x0E, and no I change is left unpaired. The ROM does not validate device or tester data, and these host-dependent paths can write any of them: services 0x34/0x36 (any address) and the 0xB1 jump; frame byte 0 of 4 or more (0xAE byte-writes 0x0011/0x0012, 0xB7 plants a queue id and status, and some entries call RAM); the bg27 resend at 1:892b, which indexes 1:5dd4 with the last 0x0F02 word; frames over 36 bytes (no length limit from 0x05DC); and service 0x2A requests of 16 bytes or more (frame byte 15 overwrites the loop counter; frame byte 29 overwrites the pointer's low byte). See §h.1 #15 and §f.1 H4. The same holds in CDAN6 (CDAN4-h5-17).
- **#6, RZASA byte 0x0374 bit 7.** Only one instruction sets it: 0:36e4 `orb R74,80` under BANK3, in the load-rise detector 0:3643, which runs only on HSI0 events that leave HSI0 at level 0. Task 8:fe44 clears it. Word 0x01A6 is air per HSI0 event (flow x period), not a speed. p31 is not taken with a steady HSI0 rate and steady analogue inputs (INFERENCE) (RZASA-h6-1 to -h6-16). Left over, as §h.2 row 6: the scale of word 0x01A6 against the flow input and the period, the run-time values of the limits Ra1, [0x136E], [0x028C] and [0x0286] that CBR2 applies, and the other triggers of byte 0x00A7 bit 0.
- **#7, RZASA p33 in an idle run.** Never armed or taken, so count(33) = 0, under H4 and H12 (INFERENCE; RZASA-h7-1 to -h7-22). The arithmetic and the writer lists are FACT. 9:5f22 is shut for two reasons; 0:2c55 needs a downward commanded gear change: an upward one cannot arm while word 0x03F0 is 0, H12 rules out a downward change on the first pass, and with the selector code held at 0x0E the gear stays 2 from then on (RZASA-h7-19, -h7-22). 9:8e91 is on the HSI0 path only.
- **#8, NGIC9/NGICA2Z byte 0x0B77** (NGIC9-h8-1 to -h8-21, NGICA2Z-h8-1, -h8-2). Under H4 the only run-time writer is the timer list, so p31 runs at 6,000 ticks for the first ~1,531,250 ticks and at 2,000 for the rest of the run. Every other writer (0:2797 on each first-byte-0 message, the service-0x31 warm restart through 8:20f7, service 0x36) needs the companion, and download mode can freeze the timer. Left over: the verifier's candidate stores outside the walk at 8:558f-8:5656 and 8:2eed-2ef7, and most pop/stw lookalikes after inline-argument helpers, were bounded only by the verifier's ranges (NGIC9-h8-20); this is why NGIC9-h8-12 is INFERENCE.
- **Method 4 bare-address audit** (RZASA-a-1 to -a-4, CDAN6-a-1, CQAB1-a-1). No bare RAM address in the eight TSVs or notes still carries an unsigned short-index sum. The one wrong address, 0x0370 in RZASA-c3, is 0x03F0.

Closed in this run: the P3M state table 0x272C has 42 entries (§g.4 #8). Closed in the critic pass: CQAB1's census bank-0 ROMBANK sites (CQAB1-c3); RZASA's p32 arming (RZASA-c2); NGIC's tick-write gate in a plain run (NGIC9-c3); NGIC's p31 period rule (NGIC9-c2).

## Rows changed by the synthesis check

Every changed row is marked `corrected` and its evidence field carries a "Synthesis check 2026-11-22" note.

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
| RZASA p33 arming sites and their gates; p31 arming only on the HSI0 path, behind byte 0x0374 bit 7, set only by the load-rise detector 0:3643 (found later, RZASA-h6-1) | RZASA-c3, RZASA-c4 (both superseded in the follow-up) |
| RZASA command value at each of the 31 0x0D write sites | RZASA-c5 |
| RZASA crystal: the table in use is round at 18 MHz | RZASA-c6 (INFERENCE, weak) |
| NGIC p31 period: 6,000 ticks until software timer 0x0B77 (RAM timer list 1:87B6, walked by task 8:E908) passes 0x30, about 1.53M ticks after reset, then 2,000 | NGIC9-c2, NGICA2Z-c2 (INFERENCE for 'then'; superseded by NGIC9-h8-12, -h8-18 and NGICA2Z-h8-1) |
| NGIC tick HSO write happens on every entry in a plain run | NGIC9-c3 |
| NGIC bank-0 helper 0:42E8 inline-length rule (h.2 #2 narrowed) | NGIC9-c4 (superseded by NGIC9-h2-4) |
| Pending registers written only at boot, and no 0x1C/0x1E use, for the families that had no row | CDAN6-c2, CQAB1-c2, CDAN4-c2, NGIC9-c5, NGICA2Z-c3 |
| CQAB1 census bank-0 ROMBANK sites: only 1:93fb is reachable | CQAB1-c3 (closes CQAB1-56) |

**Fixed**

- Byte quotes. A script compared every `bank:addr bytes` quote in the eight TSVs with the ROMs (2,997 after this pass). Four were wrong and are corrected (marked `corrected`, with a note): CDAN6-20 (1:7ae5 is `af,4d,...`, 1:7b7f is `2a,2e`), CDAN6-46 (1:88dd is `2f,6b`), RZASA-13 (`ldzbw R5a,1` is at 0:5f52, not 0:5f50). The other 18 mismatches (15 in earlier rows, 3 in RZASA-c2) quote a named member (CCA1, MPON, NGIC9A5) and match that member.
- §a: the RZASA live-set line now says which of p31-33 are armed and how. §b: the "common to all eight" lines cite a row per family. §c: the NGIC slot parentheticals said the same slots twice in hex as if they differed. §d: RZASA crystal. §e: CDAN4's R77 count (254 kicked ticks, as CQAB1). §f.2: RZASA p32, p33 and p31 assertions, p39 re-arm base; NGIC p31 period and a p32 observable (word Re0). §h.2: items #6-#8 added, #2 narrowed, the "none changes §a-§f" sentence made exact.
- Claim counts above recomputed from the TSVs.

**Still open after this pass**

- ROM-decided, not finished at the end of this pass: §h.2 #1-#8. The follow-up traces (last section) closed all of them except #2, the stimulus size of #6 and the non-idle part of #7. At the end of this pass the ones that mattered for the oracle were #6, #7 and #8, which needed the walk's pointer stores resolved, and #5 had not been shown free of mask, pending or 0x0D writes.
- The bare-address signed-displacement audit (Method 4) was partial at the end of this pass: only bracketed `[Rxx+dd]` forms were checked mechanically. The follow-up audit closed it (RZASA-a-1 to -a-4, CDAN6-a-1, CQAB1-a-1).
- Outside the ROM: §h.1 unchanged. (the follow-up added §h.1 #15 to #17).

## Follow-up traces (2026-11-22)

A further run traced the eight ROM-decided items of §h.2 and the bare-address audit left open above, with the same tools and rules (no build; the prebuilt `eec-dis` and `eec-run`, and Python byte work). Each item had a tracer and an independent verifier; the tracer then checked every verdict against the bytes. New rows carry ids `-h1-n` ... `-h8-n` and `-a-n`, and the `verified` values are as defined at the top of this file.

| Item | Result | Rows |
|---|---|---|
| §h.2 #1, RZASA first boot expander frame | closed: C = 0x00, D = 0x08 in both members; 9:6C0F is not reached at boot | RZASA-h1-1 to -h1-10 |
| §h.2 #2, NGIC 0:42E8 inline lengths | narrowed: 6 bytes at all 28 sites and 4 at the 26 0:42E5 sites, given bit 6 clear on entry to bank 0 (INFERENCE base case); the corrected walk adds 1,240 instruction bytes and no mask, pending or 0x0D write | NGIC9-h2-1 to -h2-13, NGICA2Z-h2-1 |
| §h.2 #3, P3M Ra2 scaling | closed: Ra2 = 4 x rpm at 18 MHz (INFERENCE for the crystal and the PIP count) | P3M-h3-1 to -h3-17 |
| §h.2 #4, CCAQA tick A/D scan gate | closed: shut for the whole of an idle run, whatever the A/D inputs | CCAQA-h4-1 to -h4-20 |
| §h.2 #5, CDAN4 0x0F00 message handlers | closed: no ROM-fixed mask, pending or 0x0D/0x0E write; host data can write any of them (§f.1 H4, §h.1 #15) | CDAN4-h5-1 to -h5-23 |
| §h.2 #6, RZASA byte 0x0374 bit 7 | closed: set only at 0:36e4 in the load-rise detector 0:3643; p31 not taken with steady inputs (INFERENCE). The size of the stimulus that arms p31 stays open (§h.2 row 6) | RZASA-h6-1 to -h6-16 |
| §h.2 #7, RZASA p33 in an idle run | idle case closed (count 0 under H4 and new H12, INFERENCE); the with-edges and drive-code cases stay open | RZASA-h7-1 to -h7-22 |
| §h.2 #8, NGIC byte 0x0B77 | closed: p31 at 6,000 then 2,000 ticks for the rest of a plain run; four tester-driven ways back to 6,000 | NGIC9-h8-1 to -h8-21, NGICA2Z-h8-1, -h8-2 |
| Method 4 bare-address audit | closed: no unsigned sum left; RZASA-c3's 0x0370 is 0x03F0 | RZASA-a-1 to -a-4, CDAN6-a-1, CQAB1-a-1 |

**Rows of earlier passes changed.** Each is marked `corrected`, and its evidence ends with a "Follow-up 2026-11-22" note or a "Superseded by ... (follow-up 2026-11-22)" note. None was deleted.
- Superseded: RZASA-58 (by -h1-1, -h1-4, -h1-8), RZASA-c3 (by -h7-1, -h7-6, -h7-8, -h7-10, -h7-16, -a-1), RZASA-c4 (by -h6-1), NGIC9-84 (by -h2-9), NGIC9-85 (by -h2-5), NGIC9-c2 (by -h8-12, -h8-18), NGIC9-c4 (by -h2-4), NGICA2Z-c2 (by NGICA2Z-h8-1), CCAQA-88 (by -h4-4, -h4-12), CDAN4-04 (by -h5-2, -h5-5, -h5-6), CDAN4-86 (by -h5-11).
- Reworded: RZASA-58 (boot frame C/D), RZASA-c3 (0x0370 to 0x03F0), CCAQA-62 and -64 (8:f225 never runs in an idle run), CDAN4-04 and -22 (message dispatch targets), CDAN6-94 (wording: the writers named are those of word 0x100A), P3M-70, -71 and -84 (rpm scaling; Re0.7 hysteresis).

**Critic pass on the follow-up** (2026-11-22). These rows were changed and marked `corrected`, each with a "Critic pass 2026-11-22" note in its evidence: NGIC9-h8-15 (RAM clear ranges; list index 0x0601, not 0x0701), NGIC9-h8-3 (evidence: RAM clear ranges), RZASA-a-4 (put in the past tense), RZASA-h7-17 (the message that clears 0x1540 is type 5 with byte 2 = 0x0C). Evidence notes only: NGIC9-h8-20, RZASA-h6-10 (its last sentence also replaced). §h.2 gained row 6.

**Other documents.** eec-v.md §3.3 P3: the RZASA p31 clause now names the setter of 0x0374 bit 7 (RZASA-h6-1, -h6-11). io-timing.md is unchanged; no vector changed, so §6.1 stands. Proposed, not edited: io-timing §1.3.1, P3M row, could add two more constants of the same kind, 0x5B8E at 8:9B52 (x 8 = 187,504 ticks per second, a 1/1024 s software timer unit) and 0xB7 at 8:67D3 (183 ticks per unit); they support 18 MHz only as INFERENCE (P3M-h3-11).

**Tool.** [`tools/ptrstores.py`](./tools/ptrstores.py) finds and resolves every RAM write in the walked code of an RZASA or NGIC image (stdlib Python over the prebuilt `eec-dis`; run `python3 -I tools/ptrstores.py [IMAGE ...] [--targets hex,...]`). It walks by recursive descent with the inline-argument helpers and the register bank per instruction, classifies each store (`ptr`, `abs`, `bank`, `inc`, `stack`), and resolves each pointer store's target by backward def-use to exact, range, bound or unresolved, with per-image models for the table-driven writers. Its docstring lists its limits; a "no hit" covers walked code only. Outputs in [`tools/out/`](./tools/out/):

| File | Rows | Targets | Pointer stores | exact / exact-global / range / superset / bound / model / unresolved (of them unresolved-wide) |
|---|---|---|---|---|
| CBR2.ptrstores.tsv | 9,733 | 0x0370, 0x0371, 0x0374, 0x03F0, 0x03F1, 0x0482 | 3,310 | 415 / 2,525 / 242 / 25 / 21 / 3 / 79 (14) |
| MPON.ptrstores.tsv | 9,737 | the same | 3,311 | 416 / 2,524 / 246 / 27 / 16 / 3 / 79 (14) |
| NGIC9A5.ptrstores.tsv | 3,899 | 0x0B77 | 1,933 | 55 / 1,763 / 70 / 0 / 9 / 2 / 34 (0) |
| NGICA2Z.ptrstores.tsv | 3,899 | 0x0B77 | 1,933 | 55 / 1,763 / 70 / 0 / 9 / 2 / 34 (0) |

The RZASA outputs were rerun after the audit with 0x03F0/0x03F1, the word 0:2A16 really reads, added to the wrong 0x0370 that §h.2 #7 once named (RZASA-a-4). Items #6-#8 used these outputs as leads and bounded every remaining store by hand in the rows. The outputs predate the tool's last edit. A rerun in the critic pass gave the same counts for CBR2, NGIC9A5 and NGICA2Z, and for MPON range 241 and bound 21 (not 246 and 16); 4 to 59 lines per image differ, mostly in the reason and notes columns. The header warns that cap hits make runs differ. Some range rows print a negative lower bound as `0x-002`. Other scratch scripts are in `/private/tmp/claude-501/v2fu/` (not durable; every row quotes its bytes).

## V2-R (2026-11-25)

Build plan step V2-R (`emulator/docs/plans/evidence/eec-v/build-plan.md` §3). Static only: the walkers and scans in `tools/v2r-fam-a/`, `tools/v2r-fam-b/` and `tools/v2r-items/`, run with `python3 -I` over a prebuilt `eec-dis` and the images. No emulator was built or run. Each tool reads the binary from `EEC_DIS`, the images from `EEC_CALIBRATIONS` (default `research/09-calibrations`), and where it needs them the checkout root from `EEC_ROOT` and this folder's `tools/` from `EEC_GW_TOOLS`. The large intermediate files (the `eec-dis` caches and linear listings) are not kept. The walk dumps that the "only writer" claims cite are kept: `tools/v2r-fam-b/out/*.walked.txt`, `tools/v2r-items/cbr2walk.txt` and `tools/v2r-items/ptr/`. PYAF2's image is on `main` (0bfce5a), not on this branch, so its rows were traced and checked against the main checkout's `research/09-calibrations/PYAF2/`.

**What was added.**

| Item | Result | Where |
|---|---|---|
| 1. The six untraced groups and PYAF2 | notes, claim tables and §f.2 rows for CVAF1 (3 images), JCOL, MPAL6, N9XJ6, N9XL1, ATAFF (RUTH) and PYAF2 | the family notes; §f.1 and §f.2 above |
| 2-11. The V2 residuals | H3's two gaps (CCAQA's wait is bounded; RZASA needs Hx-D with edges); H13 in every family; BBS4 8:945B and the 0x0B79 writers; NGIC 0:42E8 (§h.2 #2); RZASA's selector writers (§h.2 #7, idle run); NGIC's first 250 ticks and its 17 reserved slots; the external KAM range per family; 12ND's layout; RZASA PATS (partial); the 8065 operand and stack costs from SM ch. 3 | [v2r-items.md](./v2r-items.md); rows `<FAMILY>-r<item>-<n>` in the family tables; `8065.tsv`; `sm-ch3-states.tsv` (`text_line` is the line of the `pdftotext` output that `tools/v2r-items/smstates.py` reads) |
| V4-R and V5-R rows for RUTH and PYAF2 | channels, A/D through the expander, ignition, DUCE/HLOS, PATS, KAM, spark path and the V5a keys | `ATAFF-v4r.md`, `ATAFF-v5r.md`, `PYAF2-v4r.md`, `PYAF2-v5r.md`; rows `-v4-n`, `-v2-nn`, `-v5-nn` in `ATAFF.tsv` and `PYAF2.tsv`. The cross-family V4-R note is `research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md` |
| The oracle file | 220 rows, every §f.2 assertion of the fifteen families | [oracle.tsv](./oracle.tsv) |

**Integration (2026-11-25).** The outputs of five runs were merged here. These points needed a decision.

| # | Where | Disagreement or gap | Resolution |
|---|---|---|---|
| 1 | ATAFF, PYAF2 oracle rows | three passes (v2r-fam-b, V4-R, V5-R) each wrote rows for the same assertions | one row per (priority, kind, stimulus), citing the union of the claim ids. V5-R's 27 one-row-per-default-priority rows became one group row per family |
| 2 | PYAF2 p0-7 | v2r-fam-b: "p0-7 for the channels the injector schedule uses"; V4-R and V5-R: p0-5 | p0-5 must (long pulses only, INFERENCE). p6 and p7 must-not, because no command names channel 6 or 7 with T (INFERENCE, PYAF2-v4-15) |
| 3 | PYAF2 tick loopback | V5-R: "on ticks with R93 bit 1 clear"; v2r-fam-b: "bits 0 and 1 both clear" | bits 0 and 1, every fourth tick: 0:25CB `jnb B0,R93` falls through to 0:25CE `jump 2ff8` when bit 0 is set, before the bit-1 test at 0:25DD (FACT, bytes re-read) |
| 4 | PYAF2 R93 +1 per entry | v2r-fam-b: INFERENCE (sole writer); V4-R and V5-R: FACT (every entry reaches 0:25C9) | INFERENCE. The reach is FACT, but "+1 per entry" as an observable also rests on "no other byte writer" |
| 5 | PYAF2 p31-34 | V5-R had them as must-not "outside the one-NOP window" | p32 must-not (no 0x98 command, never armed). p31, p33 and p34: a "must" row (each entry is on the NOP at 8:2463 and stacks 8:2464), with the count not asserted |
| 6 | ATAFF p39 | v2r-fam-b put 10,000 (the arm offset) in `gap_ticks` | `gap_ticks` blank, because p39 is not periodic there; the offset is in the observable |
| 7 | must-not rows for masked or never-raised sources | stimulus "none" in V5-R, "any" in the others | "any" |
| 8 | CVAF1's data-bank-1 row (v2r-items) | one row named every family | split into one row per family (must for CVAF1, JCOL, MPAL6, RZASA, PYAF2; must-not for CCAQA, ATAFF, N9XJ6, N9XL1, NGIC9, NGICA2Z) |
| 9 | JCOL's oracle row | "as CVAF1" in every column | expanded into one JCOL row per CVAF1 row, citing JCOL-15 |
| 10 | V4-R against V5-R (ATAFF-v5r.md §4a) | the LSI B/C reply with no model (0xFF or 0); a pin-kind name for expander inputs (`ext:` or `lsi:`); the use of the name H13 | the plan's H13 is kept for the 0x0C80 window; Hx-AD and Hx-D are provisional tags. The other two are plan choices, recorded side by side in `emulator/docs/plans/evidence/eec-v/plan-deltas.md` |
| 11 | ATAFF-v5-44 | "1:672D = 01" | 1:672D reads 05 in RUTH (8:70D9 `b3,ff,39,03,3c` ldb R3c,[Rfe+339]). Row marked `corrected`; the P1504 verdict is unchanged |

**Checks.** Run `python3 -I tools/check_claims.py --cal <research/09-calibrations>` (stdlib only). It checks:
- that every claim table has the five columns and the agreed vocabularies;
- that ids are unique;
- that `oracle.tsv` has its eight columns, and that every claim it cites exists;
- every `b:addr xx,yy` and `b:addr = XX` byte quote in the tables, against the family's reference image.

When a quote does not match the reference image, the checker tries only the family's other members and the images the same line names. It prints each such hit with the image that matched. Two strings that look like quotes are not quotes of the image, and the script lists them: the route-(c) patch value `1:2067 = 00` (RUTH holds 01), and PYAF2-v5r.md's citation of V4-R's earlier reading.

Result on this commit, with the main checkout's images:
- 1,408 rows and no structural problem;
- 3,743 quotes match: 3,711 in the reference image and 32 in a member or a named image;
- 0 mismatches after the ATAFF-v5-44 fix.

With the `--quotes` option the V2-R, V4-R and V5-R notes, `rom-evidence-v4r.*`, `key-census.md` and `V3R.tsv` also give 0 mismatches. With this branch's own `research/09-calibrations`, PYAF2's 388 quotes are reported as not checked, because the image is missing. CQAB1's older rows mostly use quote forms the checker does not parse, so its count is small. The 2026-11-22 critic script used other forms (2,997 quotes).

For each hand-transcribed oracle row, every bank:addr, RAM address and register in the observable was also looked for in the text of the cited claims. Rows that failed gained the claim that holds the address. A few items remain only in the README's own words or as derived addresses:
- the window bounds 0x0C80/0x0C9F of the H13 rows;
- 0x013A, the Table 6-6 address of R3B;
- 0x02EA, which is [Rd2+6a] with Rd2 = 0x0280;
- 0:2605, the instruction after the loopback's `jne` at 0:2603.

The rows taken from the runs were not rewritten. Some of them name a register by its address (0x0077 for R77) or cite an item note rather than a claim row.

**Tool names in the claim tables.** A bare `tools/<name>.py` in a row's evidence names the tools of the run that wrote the row:

| Rows | Tools |
|---|---|
| `<FAMILY>-nn` of CVAF1, JCOL, MPAL6 | `tools/v2r-fam-a/` |
| `<FAMILY>-nn` of N9XJ6, N9XL1, ATAFF, PYAF2 | `tools/v2r-fam-b/` |
| `-r<item>-<n>` | `tools/v2r-items/` |
| `-v4-n` (and `XF-v4-n`) | `emulator/docs/plans/evidence/eec-v/research/v4r/tools/` |
| `ATAFF-v2-nn`, `ATAFF-v5-nn`, `PYAF2-v5-nn` | `emulator/docs/plans/evidence/eec-v/research/v5r/tools/` |
| any row | `tools/ptrstores.py` is this folder's own tool |

"v4r" and "v5r" in a row name the V4-R and V5-R runs, whose notes are `ATAFF-v4r.md`, `PYAF2-v4r.md`, `ATAFF-v5r.md` and `PYAF2-v5r.md`.

**Open after V2-R (ROM-decided, with leads in the notes).**
- **No independent verifier pass on any V2-R row** (Method step 3): 491 of the 515 V2-R rows are `follow-up` (counts above). This is the first thing to run before V2h asserts these rows, starting with the claims `oracle.tsv` cites; `plan-deltas.md` choice 8 carries it to the re-baseline.
- **V4-R items still open** (rom-evidence-v4r.md §9, with the step each gates): D18 (1) and (2) for every family but ATAFF and PYAF2 (V4c); the crank input and DCO roles (V4b, V4g); the gear schedule and downstream inputs (V4g); PATS internals (V4d); the stored-code tables (V4.4). Item 8 is traced for FTE1 (rom-evidence-v4r.md §7).
- **CVAF1.**
  - p33's three arm sites under an idle harness: 0x0481 < 0x80 (9:53CD); R48 bit 0 with 0x047E < 0x80 (0:2939); 9:92C8.
  - How the periodic list is consumed across p39 entries (this fixes the p32 gap).
- **JCOL.** Whether the illegal-opcode sites 9:9514 and 9:982D under task 8:F9F9 are reached under the idle harness.
- **MPAL6.**
  - The p31, p33 and p34 gates: 0x1206 bit 7; the paths to 0:26BE and 9:6B21; 0x031D; the branches of 8:EF79.
  - The p8/p9 must-not rests on the cylinder count (INFERENCE).
- **ATAFF.**
  - Where the bank-9 LSI D exchanges are reached from.
  - The index range of 0x0212 (9:302D).
  - The writer of 0x03CB bit 0 (0:A115).
  - The MIL bit; R99's role; word 0x0780.
- **PYAF2.**
  - The arm gates of p31, p33 and p34.
  - The range of R82.
  - Which HSO channels the V6 schedule uses with T.
  - The immobilised flag and PATS route (lead: the readers of [0xF392]).
  - The eight-record DTC reader 1:BE27.
- **N9XJ6, N9XL1.** About 10.8 KB unwalked, with real code that has no known entry (8:4A20) and the HSO event-queue code (8:2C44 / 8:2DE6). N9XJ6's tick HSO write (NGIC9-r7-5).
- **RZASA.**
  - The PATS time to immobilise with no transceiver reply (RZASA-r10-4).
  - The 15 callers of 0:F88D (RZASA-r6-7).
  - The bank-9 expander loops against H3 plus Hx-D (RZASA-r2-3).
- **KAM (item 8).** The boot init-table presets are not yet subtracted from the KAM ranges, so each range is an upper bound.
- **Timers.** Whether RUTH 0x16CA and PYAF2 0x163E are since-reset timers like CBR2 0x1534.

**Outside the ROM (UNKNOWN), new.** What the hardware returns:
- on LSI D after an expander write (Hx-D);
- on LSI C:B from the external converter (Hx-AD);
- on 0x0C8A;
- what IOS bit 0 means for N9XL1's boot EI windows.

Also the crystal: CVAF1, JCOL, MPAL6 and PYAF2 select the 24 MHz-shaped clock tables, and RUTH the 18 MHz ones. That the selector byte is a clock-rate choice is INFERENCE, strong (the tables it indexes scale 18:21:24, and RUTH selects 18 MHz with 02 on a V6, PYAF2-rv-1). Which crystal is fitted is a host fact and stays open (PYAF2-17), so V2d keeps the crystal settable and logged per image, with the selected table as the default (`plan-deltas.md` conflict 7).
