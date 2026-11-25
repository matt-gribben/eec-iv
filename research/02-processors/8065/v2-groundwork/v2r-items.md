# V2-R items 2-11: the V2 residuals (follow-up trace, 2026-11-25)

Plan: `emulator/docs/plans/evidence/eec-v/build-plan.md` §3 V2-R, items 2 to 11. Static only: linear listings
from the prebuilt `eec-dis` (sohc-roms release build, run read-only), byte reads, and `python3 -I` scripts in
[`tools/v2r-items/`](./tools/v2r-items/). The ROM files were read from the main checkout's `research/09-calibrations/` (PYAF2 is
on main, not on `eecv-research`). Nothing was built or run.

**Files.** Claim rows, GW's five columns (`id`, `claim`, `evidence`, `label`, `verified`), appended to the
family claim table of this folder for each family touched: `ATAFF.tsv`, `CCAQA.tsv`, `CDAN4.tsv`, `CQAB1.tsv`,
`CVAF1.tsv`, `MPAL6.tsv`, `N9XL1.tsv`, `NGIC9.tsv` (12ND rows included, as 12ND is a note under NGIC9),
`NGICA2Z.tsv`, `P3M.tsv`, `PYAF2.tsv`, `RZASA.tsv`, and `8065.tsv` (processor facts, item 11). Ids are `<FAMILY>-r<item>-<n>`; `verified` is
`follow-up` (written by the tracer, no independent check). They are assembled from `tools/v2r-items/rows/item*.txt` by
`tools/v2r-items/build_tsv.py`. Oracle rows: [`oracle.tsv`](./oracle.tsv), columns family, priority, kind (must or
must-not), stimulus, gap_ticks, observable, label, claim. SM ch. 3 transcription:
[`sm-ch3-states.tsv`](./sm-ch3-states.tsv).

**Labels.** FACT (bank:addr with bytes, or a byte compare), INFERENCE (reason given), UNKNOWN (only host or
hardware facts). Short-index displacements are signed; long-index ones (odd operand byte) are not. Every
`b:addr xx,yy` quote in the TSVs was compared with the ROM by `tools/v2r-items/checkquotes.py`: 372 quotes, 0
mismatches (two quotes in N9XL1-r8-1 are N9XJ6's bytes, as the row says).

**Linear sweeps.** Most scans here run over linear listings, which desynchronise after inline-argument
calls. A sweep hit is used as FACT only when the instruction was re-decoded from its own address (`eec-dis`
at that address, or a clean resume after the helper's inline bytes); "no other writer" claims that rest on a
sweep are INFERENCE unless a walk (the GW `ptrstores.py` outputs in `tools/v2r-items/ptr/`, or `tools/v2r-items/cbr2walk.txt`)
backs them.

---

## Item 2. H3's two gaps

| Family | Answer | Rows |
|---|---|---|
| CCAQA | The LSI A bit-5 wait is 8:4A9A: while bit 5 is set, wait up to 1:4B71 = 50 units of 183 ticks; on timeout set DTC record 0x0932 and return. It never hangs. It runs only in VML0 (cal gates 1:3098 > 3 and 1:4B70 = 1; A4X2 has 0 and 0). Under H3 bit 5 follows LSO A bit 5 (R55 bit 5 = Rc7 bit 3), so a VML0 test must not assert anything about record 0x0932 | CCAQA-r2-1 to -r2-3 |
| RZASA | H3 meets the LSI A side of the HSI-tree exchanges, but 0:2F88 and 0:306B also require (LSI D & 0x1F) = the LSO D written (3, 0x0C) and loop for ever otherwise. H3 gives LSI D = 0. So RZASA with HSI0 edges needs an LSI D echo, the condition v4r calls Hx-D. 0:4E2B (LSI A only, 0xE1) passes under H3. An idle run reaches none of them | RZASA-r2-1 to -r2-3 |
| ATAFF, PYAF2 | covered by the v4r trace (H3 is enough for LSI A; Hx-AD and Hx-D are needed). This pass shows Hx-D is cross-family | ATAFF-r2-1 |

## Item 3. H13 and data-bank-1 RAM

- **Every spin loop on 0x0C80-0x0C9F in every banked family waits for bit 3 = 0**, on 0x0C8A, 0x0C95 (CVAF1,
  JCOL, MPAL6) or 0x0C96 (RZASA, NGIC, N9XL1, PYAF2). No untimed loop needs a 1 or a value, so D8's default
  (0x00 for the whole window) exits every one. Timed polls (for example RZASA's transceiver link 0:21B6 and
  PYAF2's 0:2177 on 0x0C8C bit 1) end by their deadlines whatever the reply; the scan does not cover them. Spin sites per image are in the rows. CCAQA never addresses the window;
  P3M reads it once. The loops in 0x0C00-0x0C7F are "read until two reads agree" counter latches, which a
  constant reply exits at once (NGIC9-r3-1, CDAN4-r3-1, RZASA-r3-1, ATAFF-r3-1, PYAF2-r3-1, CVAF1-r3-1, -r3-2).
- **D8's content rule** matches 27 images now (PYAF2 added). Eight of them write data-bank RAM at
  0xF000-0xF4FF: RZASA x2, CVAF1 x3, JCOL, MPAL6, PYAF2, each with a boot clear of part of it. The other 19
  (CCAQA x2, ATAFF, N9XJ6, N9XL1, NGIC9 x12, NGICA x2) show no write there; RUTH's one scan hit is a pointer
  coincidence (CVAF1-r3-3 to -r3-5).

## Item 4. BBS4 8:945B and the 0x0B79 writers

- 8:945B has one caller, 8:92B7, inside the self-test block 8:9286 (RAM tests 0x0400-0x0BFF and
  0x1000-0x17FF under DI, then the checksum), which bg66 (8:6C0E) offers once per task-table cycle and which
  runs only while byte 0x0463 = 0x0A. CDAN4.md's "bg66 RAM test at 8:9422" is the same block (CDAN4-r4-1 to
  -r4-3).
- 0x0463 becomes 0x0A only through diagnostic service 0x31 routine 0x81 (1:9440 sets R89 bit 7), which is
  refused while gate byte 0x1019 is 0 or 2, and which runs behind Ra8.5 (companion). So a plain run never
  reaches the checksum; proof 3 needs D9's lifted-H4 harness, as for NGIC (CDAN4-r4-4 to -r4-6).
- **Gate timing, new:** 0x1019 is 0 until up-timer word 0x160E (one count per 183.1 ticks, reset at boot)
  exceeds 0x1000, about 750,200 ticks after reset; NGIC's 0x0B79 is 0 until word 0x064E (one count per 244.1
  ticks) exceeds 0x1000, about 1,000,200 ticks. Outside self-test both then read 1, which the request needs.
  The 0x0B79 writers are 0:2209 (every pass), 0:213B (overwritten in the same pass) and the reset clear
  (CDAN4-r4-7, -r4-8, NGIC9-r4-1 to -r4-3, NGICA2Z-r4-1).
- The same design (routine 0x81, gate byte, 0x1000 timer, RAM test plus checksum) is in all 23 CDAN4
  members, CDAN6, RUTH (8:7E41, gate 0x138C), PYAF2 (8:B5A7, gate 0x1614) and CBR2 (gate 0x101B)
  (CDAN4-r4-9, ATAFF-r4-1, PYAF2-r4-1, RZASA-r4-1).

## Item 5. NGIC 0:42E8

The full-walk resolver bounds every bank-8 store that NGIC9-h2-12 left open; the remaining open rows are
bounded by hand. The only stores that can reach 0x0086 are the reset clear (0) and tester services 0x2A and
0x36 behind R99 bit 7. So NGIC9-h2-8's base case is FACT for walked code (the stack depth stays
INFERENCE): **0:42E8 takes 6 inline bytes at all 28 sites, 0:42E5 takes 4 at its 26**. No other image has a
helper whose length depends on a flag (NGIC9-r5-1 to -r5-6).

## Item 6. RZASA 0x0A00/04/06 and R91 bit 6

Bit 7 of 0x0A00, 0x0A04, 0x0A06 is the "fault present" bit of DTC records P0705, P0708 and P1704
(transmission range sensor; P-code reading INFERENCE). Calibration byte [Rfc+00fd] = 1:5A37 (a long index)
chooses between two selector monitors (9:6019-6024); it is 01 in CBR2 and MPON, so the live monitor is 9:6188
and 9:605E does not run. 9:6188 keeps two counters in data-bank-1 RAM, words 0xF1C2 and 0xF1C4: 0xF1C2 rises
while the raw selector code [0x1271] is above 0xF0, 0xF1C4 while it is 0x15-0xF0, and each falls back to 0
otherwise. Its set sites 9:627A (0x0A06), 9:62A6 (0x0A04) and 9:62B4 (0x0A00) fire only when a counter
reaches its calibrated limit, and 9:6296 stores R91 with bit 6 set unless both counters are 0. So with H12's
low selector inputs (raw code 0x0E) the counters stay 0, [0xF1BE] stays 0 and the selector code stays 0x0E:
RZASA-h7-16's idle count(33) = 0 needs nothing beyond H12. The register-argument callers of the set helper (0:F88D, 15 sites)
are not all bounded, so "no other setter" is INFERENCE (RZASA-r6-1 to -r6-8). Not applicable to RUTH; PYAF2
has a reader of eight records including 0x0A00-0x0A06 (lead) (ATAFF-r6-1, PYAF2-r6-1).

## Item 7. NGIC's first 250 ticks and reserved slots

- **Reserved slots: 17, not 18.** Slots 0, 1, 2-13 (injectors, six cylinders), 18, 20, 21 (NGIC9-r7-1).
- Injector n opens with 0x20+n in slot 2+2n and closes with n in slot 3+2n; HSO0 uses slots 2 and 3. The tick's
  command 0x00 for the first 250 entries is an auto-load at Rb8 + 0x14, the same command as injector 0's close.
  In an idle run nothing is open, so it changes no pin; with HSI0 edges in the first 250 ticks it could end an
  injector-0 pulse early (INFERENCE) (NGIC9-r7-2 to -r7-5).

## Item 8. External KAM

| Family | Boot clear (external part) | Signature (AA, C6, 75) | KAM range holding it |
|---|---|---|---|
| P3M | 0x0166-0x089D | 0x094A, 0x0954, 0x099E | **0x089E-0x0BFF, one range** |
| CCAQA | 0x0700-0x071B, 0x0726-0x0747, 0x0752-0x0757, 0x1000-0x17FF | 0x083A, 0x083B, 0x0832 | 0x0758-0x0BFF (+ 0x0400-0x06FF and islands) |
| CDAN4, CDAN6 | 0x0400-0x05FF, 0x0700-0x0713, 0x071E-0x0737, 0x0742-0x075B, 0x1000-0x1743 | 0x0800, 0x0ABE, 0x0BB2 | 0x075C-0x0BFF (+ 0x0600-0x06FF and islands) |
| CQAB1 | as CDAN4, first block to 0x060A | 0x0800, 0x0ABC, 0x0BB2 | 0x075C-0x0BFF |
| RZASA | 0x0400-0x0693, 0x071A-0x0729, 0x0734-0x0749, 0x0754-0x076F, 0x0C98-0x0EDF, 0x1000-0x17D9 | 0x06A5, 0x0B1C, 0x0BCA | two: 0x0694-0x0719 and 0x0770-0x0BFF |
| NGIC9, NGICA, N9XL1, N9XJ6 | 0x0600-0x0BFF, 0x0D00-0x0EFF, 0x1000-0x120C (N9X: to 0x11A6 / 0x1185) | 0x040B, 0x0480 (N9XJ6 0x047E), 0x05CA (N9XJ6 0x05C8) | **0x0400-0x05FF, one range** |
| ATAFF | 0x0400-0x05E7, 0x0600-0x06DE, 0x0700-0x0711, 0x071A-0x0731, 0x073A-0x07C1, 0x0D00-0x0EFF, 0x1000-0x17EB | 0x0886, 0x08C7, 0x0A7C | 0x07C2-0x0BFF (+ islands) |
| PYAF2 | 0x0400-0x05ED, 0x0600-0x06EB, 0x0710-0x071F, 0x0728-0x073D, 0x0746-0x074B, 0x0D00-0x0EC3, 0x1000-0x179D | 0x0830, 0x0877, 0x0AD8 | 0x074C-0x0BFF (+ islands) |
| CVAF1, JCOL | 0x0400-0x065B, 0x0714-0x0723, 0x072E-0x0743, 0x074E-0x0762, 0x0C96-0x0EFF, 0x1000-0x17DD | 0x066D, 0x0AFC, 0x0BAA | two: 0x065C-0x0713 and 0x0764-0x0BFF |
| MPAL6 | 0x0400-0x0607, 0x062C-0x073D, 0x0746-0x075B, 0x0764-0x0769, 0x0D00-0x0EFF, 0x1000-0x17F5 | 0x0858, 0x08AA, 0x0B00 | 0x076A-0x0BFF (+ islands) |

The clear lists are FACT (each clear call and its bounds); "the uncleared spans are KAM" and the top end
0x0BFF (the RAM test's top) are INFERENCE. The boot init tables (RZASA 1:925F, CVAF1 from 8:21A9, MPAL6
1:9874, P3M from 8:20A8, NGIC 1:8576) preset some cells after the clear and were not subtracted, so each range
is an upper bound on KAM in the plan's sense ("neither clears nor presets"). D14's P3M branch: a single range, so V2g can give P3MA's ledger
`[profile] kam` = 0x089E-0x0BFF and open the key cycle (P3M-r8-1 to -r8-3; the other rows per family).

## Item 9. 12ND

12ND holds only bank 1 and bank 9 (stub and VID); its code banks 0 and 8 are blank. The loader's rule 1 finds
no boot stub (the only FF FA slot is the self-jump bank-9 stub), so it refuses the image with "cannot tell
the banks apart"; with a forced map [0, 1, 8, 9] there is no code and no checksum loop. The NGIC checksum with
NGIC9 code banks sums to 0x2A09, and no order of 12ND's own slots sums to 0. The catalogue's note should give
these reasons (NGIC9-r9-1 to -r9-6).

## Item 10. RZASA PATS with no transceiver reply (partial)

The reply-byte test after the link call always continues (1:B37E), so a missing reply shows only through the
link-error and frame bits; sub-state 3 of table 1:99F2 is the immobilise call itself (1:B6DC); the down-counters
are 0x15EE/0x15F0 (pats.md's 0x14EE/0x14F0 is a base error), in units of [Rce+30] = 35,156 ticks (0.1875 s at
18 MHz) with loads 0x18, 0x10, 0x28 and 0x1E0 (RZASA-r10-1 to -r10-4). CDAN Mustang images under blank KAM: consistent
with pats.md:283 (CDAN4-r10-1).

**Review fix (2026-11-25): the immobilise is reached at once; the release is still open.** On CBR2 from a blank-KAM
start, the first pass of the PATS task calls the SET helper 1:B787 on both branches of 1:B4D8, reply or not: through
1:B6DC when R2D bit 5 is set, and through 1:B545 otherwise, because [0x08EC] is 0 and not 7, 4 or 8 (RZASA-r10-5).
So a 2M run on CBR2 reaches the immobilised flag 0x1510 bit 7, which the injector gate 0:577C/0:5780 tests. RZASA-r10-2
said 1:B545 needs state 4; it is reached for every state other than 7 and 8. The pats.md addresses 0x1510 and
0x1045 stand: the displacements 0x90 and 0xC5 are signed (Rea = 0x1580, Re0 = 0x1080), so a reviewer's 0x1610 and
0x1145 are wrong. What clears the flag again is open (RZASA-r10-6). The CLEAR helper 1:B79C has four callers. Under
H13 the EEPROM reloads as zeros, which would clear F427 bit 4 and send each later pass to 1:B383. But a reload only
happens when the shadow F420-F427 differs from its KAM image, and the write-back task 1:C157 (next in the list 1:A990
after the PATS task) makes them equal after pass 1. The release then depends on the link routine 0:21B6's status bits
(R36 bits 5 and 6, R45 bits 3, 5 and 6) with no reply, which is the remaining trace. The time the flag holds is therefore
not a number yet; the plan delta below says what V2h's CBR2 verdict accepts until it is.

## Item 11. 8065 operand and stack costs

SM ch. 3 is in the corpus (`research/10-sources/EEC-IV_Software_Manual.pdf`); its 279 "Execution States"
entries are transcribed in `sm-ch3-states.tsv` (42 lost in OCR). In every plain n/m pair (109 parsed) the
external column is the internal one + 5; PUSHW and POPW are the exception (external operand +4 and +2).
External stack: CALL/SCALL +3, RET/RETEI/PUSHP/POPP/PUSHW +4, direct POPW +2, indexed POPW +3/+4; ROMBANK +4;
the 8065 treats an operand at 0x0400 and above as external. D3's "+4/+5" default is confirmed and can be made
exact (8065-r11-1 to -r11-4). Proposed text for io-timing.md beside D2 (:1108), for the re-baseline run:

> **8065 external terms (SM ch. 3, 4-6).** On the 8065 an operand is external when any of A10-A15 is set
> (0x0400 and above). Each indirect, auto-increment, short- or long-indexed form costs its internal count plus
> 5 states with an external operand (every plain n/m pair of SM ch. 3), except PUSHW (+ 4: 11 to 15, 12 to 16)
> and POPW (+ 2: 14 to 16). With an external stack (SP at 0x0400 or above): CALL and SCALL + 3, RET, RETEI,
> PUSHP, POPP and PUSHW + 4, direct POPW + 2, the indirect and indexed POPW forms + 3/+ 4 (14/16 internal,
> 17/20 external). ROMBANK adds 4 states. Transcription:
> `research/02-processors/8065/v2-groundwork/sm-ch3-states.tsv`. The n/m reading is INFERENCE (the notation key is lost in the OCR).

## RUTH (ATAFF) and PYAF2, per item

| Item | ATAFF (RUTH) | PYAF2 |
|---|---|---|
| 2 | applies: v4r Hx-AD, Hx-D; Hx-D is cross-family (ATAFF-r2-1) | applies: LSI D & 0x1F = 0x0C check (v4r), Hx-D |
| 3 | applies: 0x0C8A bit 3 polls at 0:243F, 0:2726; no data-bank-1 writes | applies: seven bit-3 polls; writes data-bank RAM (989 sites) |
| 4 | applies: same checksum and request design (8:7E41, gate 0x138C, timer 0x16CA) | applies: 8:B5A7, gate 0x1614, timer 0x163E |
| 5 | n/a: no flag-dependent helper | n/a: no flag-dependent helper |
| 6 | n/a: no forced-drive reader of this shape | open: reader of eight DTC records at 1:BE27 |
| 7 | n/a: RZASA-style auto-load tick | n/a: RZASA-style auto-load tick |
| 8 | applies: main range 0x07C2-0x0BFF, signature 0x0886/0x08C7/0x0A7C | applies: main range 0x074C-0x0BFF, signature 0x0830/0x0877/0x0AD8 |
| 9 | n/a | n/a |
| 10 | left to V5-R (v5r §2.1) | open: RZASA design; template r10-1 to -r10-6 |
| 11 | applies (processor) | applies (processor) |

## Open (ROM-decided), with leads

1. RZASA PATS with no reply: the flag is set on the first pass (RZASA-r10-5); what releases it needs 0:21B6's R36
   and R45 bits with no reply, then the handlers 1:B5AF-1:B6B8 and 1:9A04 (RZASA-r10-6).
2. RZASA register-argument DTC setter 0:F88D: bound the 15 call sites' R2a away from 0x0A00/04/06 (RZASA-r6-7).
3. RZASA bank-9 expander loops (9:300E ... 9:BF3F) against H3 plus an LSI D echo (RZASA-r2-3).
4. PYAF2: the DTC-record reader 1:BE27 and its p33 equivalent; its PATS timers and sub-states.
5. N9XJ6's tick HSO write (not the NGIC byte sequence) (NGIC9-r7-5).
6. RUTH's 0x16CA, PYAF2's 0x163E, CBR2's 0x1534 as since-reset timers (CBR2 0x1534 is a timer-list cell, flags
   0x22, from `tools/v2r-items/cdantl.py`; the other two not traced).

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| D8 (H13 text), V2a | "reads return the host default (0x00 with the serial-EEPROM busy bit `[0x0C8A].b3` = 0) ... NGIC9 spins on that bit at `8:F3F2`" | name every busy bit the families poll: bit 3 of 0x0C8A, 0x0C95 (CVAF1, JCOL, MPAL6) and 0x0C96 (RZASA, NGIC, N9XL1, PYAF2); every poll in every family waits for 0, so the 0x00 default stays right; add that the CDAN/CQAB1/RUTH tick polls 0x0C8A with the tick held (every fourth tick) | NGIC9-r3-1, CDAN4-r3-1, RZASA-r3-1, ATAFF-r3-1, PYAF2-r3-1, CVAF1-r3-1 |
| D8 (data-bank-1 RAM), V2g | "The content rule holds on 26 of the 51 images ... The only traced user of that RAM is RZASA" | 27 images with PYAF2; users: RZASA x2, CVAF1 x3, JCOL, MPAL6, PYAF2 (boot clears 0xF000-0xF4C1, -0xF1B6, -0xF1D9, -0xF403); V2g's window test expects writes on those 8 and none on the other 19 | CVAF1-r3-3, -r3-4 |
| D7, V2a (expander default) | "H3 ... meets every LSI A check"; "LSI B-D read 0 unless set" | add an LSI D echo (low 5 bits of LSO D at least) to the default: RZASA's HSI-tree exchanges 0:2F88 / 0:306B loop for ever without it, as do RUTH's and PYAF2's (v4r Hx-D). Any V2e/V2f test that applies H7 to RZASA needs it | RZASA-r2-1, -r2-2, ATAFF-r2-1 |
| V2f / oracle (CCAQA) | H3 gap "CCAQA's timed wait on LSI A bit 5" | the wait is bounded (50 units, then DTC record 0x0932) and runs only in VML0; no hang; assert nothing on record 0x0932 in VML0 | CCAQA-r2-1 to -r2-3 |
| V2h proof 3 harness (D9) | "presents the diagnostic request at 0x0F02-0x0F03" | present it only after the gate opens: NGIC word 0x064E > 0x1000 (about 1.0M ticks after reset), BBS4 word 0x160E > 0x1000 (about 750k ticks). A 2M-instruction run may end before that (INFERENCE: tens of states per instruction), so the proof-3 run must be long enough or start the request late. BBS4 also needs bg66's conditions (R9B bit 7: R83 < 0xC8) | NGIC9-r4-2, -r4-3, CDAN4-r4-5, -r4-7, -r4-8 |
| eec-v.md §5 V2 proof 3, CDAN4.md:210 | BBS4 8:945B "is the checksum reached in a plain run, or only by the bg66 RAM test" | it is reached only through service 0x31 routine 0x81, like NGIC 0:450C; the RAM test and checksum are one block (8:9286) | CDAN4-r4-1 to -r4-6 |
| GW §h.2 #2, V3's walk | 0:42E8 lengths rest on INFERENCE NGIC9-h2-8 | FACT for walked code: 6 bytes at all 28 sites, 4 at the 26 0:42E5 sites; only tester services 0x2A/0x36 can change it | NGIC9-r5-1 to -r5-5 |
| GW §h.2 #7, §f.2 RZASA, H12 | "the run-time writers of 0x0A00/0x0A04/0x0A06 and of R91 bit 6 ... decide whether [0xF1BE] stays 0" | closed for the idle run: 1:5A37 = 01 selects monitor 9:6188; its set sites (9:627A, 9:62A6, 9:62B4) and R91 bit-6 store (9:6296) need counters 0xF1C2/0xF1C4 to rise, which raw code 0x0E never does, so [0xF1BE] = 0 and the code stays 0x0E (INFERENCE only for the unbounded 0:F88D callers). V2's RZASA oracle can watch 0xF1C2/0xF1C4 stay 0 | RZASA-r6-1 to -r6-8 |
| NGIC9.md:207, GW §c, build-plan V2e | "NGIC9 keeps 18 slots reserved" | 17 slots (0, 1, 2-13, 18, 20, 21) | NGIC9-r7-1 |
| GW §c note "NGIC's first 250 ticks", V2e | "Confirm in V2 that this does not cut across the HSO0 injector slots" | answered: it is an auto-load of command 0x00 at Rb8 + 0x14; harmless in an idle run; with HSI0 edges in the first 250 ticks it can end an injector-0 pulse early (INFERENCE). Add the oracle rows in `oracle.tsv` | NGIC9-r7-2 to -r7-4 |
| D14, V2g (P3MA ledger) | "if it finds a single range V2g gives P3MA's ledger `key_cycle` and its `[profile] kam`" | single range found: 0x089E-0x0BFF (top end INFERENCE from the RAM test; init-table presets from 8:20A8 not subtracted, so check them before writing the ledger); NGIC/N9X also single (0x0400-0x05FF); RZASA and CVAF1 two ranges; the others one main range plus islands (V4a) | P3M-r8-1 to -r8-3, NGIC9-r8-1, -r8-2 |
| pats.md:167 (RZASA §2.2) | "Down-counters 0x14EE and 0x14F0" | 0x15EE and 0x15F0 ([Rea+6e]/[Rea+70], Rea = 0x1580); units of [Rce+30] = 35,156 ticks (0.1875 s at 18 MHz) | RZASA-r10-3 |
| pats.md:311, V2-R item 10 | "how long after key-on the PCM immobilises with no transceiver reply" | partly answered (review fix): from blank KAM the first PATS pass sets 0x1510 bit 7 (1:B545 or 1:B6DC) whatever the reply; whether and when it is released is open, on 0:21B6's R36/R45 bits with no reply (RZASA-r10-6) | RZASA-r10-1 to -r10-6 |
| V2h CBR2 2M verdict, oracle RZASA p0-7 (review fix) | "a 2M run on CBR2 may reach it" (V2-R item 10) | CBR2's verdict treats an immobilise reached through 1:B545 or 1:B6DC as expected (logged, not a failure) until RZASA-r10-6 is traced; the RZASA p0-7 oracle row is asserted on CBR2 only while 0x1510 bit 7 is clear, or with route (b) holding it clear | RZASA-r10-5, -r10-6; 0:577C-0:57AE |
| strategy-catalog 12ND note | "banks 0 and 8 are all FF, so the census cannot place it" | add the loader's reason (no boot stub: the only FF FA slot is the self-jump bank-9 stub) and that no checksum loop exists without bank 0 | NGIC9-r9-1 to -r9-6 |
| io-timing.md D2 (:1108), D3, V2d | "+ 4-5 per external operand or stack operation" (INFERENCE default) | exact SM values (see item 11's proposed text); D3's fallback is not needed | 8065-r11-1 to -r11-4 |
| §1.3 corpus, D8 counts, V2-R | 51 banked images; content rule on 26 | PYAF2 is the 52nd image and the 27th content-rule match; give it V2-R oracle rows (v4r PYAF2 note and the PYAF2 rows here) | CVAF1-r3-3; PYAF2-r3-1, -r4-1, -r8-1 |
