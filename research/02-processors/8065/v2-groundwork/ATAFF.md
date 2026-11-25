# ATAFF (RUTH): interrupts, timers and HSO, traced from the image (V2-R item 1)

One member: RUTH (`research/09-calibrations/ATAFF/roms/RUTH.bin`, VID `ATAFFE2.HEX`), the owner's lead EEC-V target (Mondeo 2.5 V6, ataff-def). Static trace only: `eec-dis` (prebuilt release binary of the `sohc-roms` worktree), byte reads and the walk scripts in `tools/v2r-fam-b/`. Nothing was run.

Labels: FACT (bank:addr with bytes), INFERENCE (reason given), UNKNOWN (only facts outside the ROM). Claim ids `ATAFF-nn` are rows of [`ATAFF.tsv`](./ATAFF.tsv). The `verified` value of every row is `follow-up`: the tracer re-read the bytes, but no independent verifier pass has been made (GW method step 3 is still to do).

**Summary**
1. Thirteen live vectors, all with bank-0 handlers: p0-7, p9, p17, p18, p30, p39. The other 27 go to the default stub 1:8763 (`pushp; popp; retei`). Banks 1, 8 and 9 use 5-byte `rombank 0; jump` stubs (ATAFF-04, -05).
2. Masks: HSO #1 = 0x023F (HSO0-5 and HSO9 only), HSO #2 = 0x8040 (p30, p39), I/O = 0x04, or 0x06 once the 0x0F00 companion answers the probe. They are rewritten from task 0x0C once per task-table cycle. First EI 8:23E2 (ATAFF-09 to -14).
3. Tick: p30, code 0x96, every 187 timer ticks from its entry time (18 MHz table). The watchdog kick in the tick is gated by Rd0, reloaded to 0xFF before each task (ATAFF-17 to -20).
4. The tick waits, with I = 0, for LSI A = 0x64 after LSO A = 0xE4 (GW H1). That is the same loop as CDAN4/CQAB1/RZASA (ATAFF-23, -24).
5. RUTH is CDAN4-shaped at the I/O level, but in a four-bank image. It has six injector channels, and p6, p7 and p9 are vectored but can never be taken: p6/p7 are masked by 0x023F, and p9's arm is switched off by calibration (1:3F04 = 00) (ATAFF-31 to -34).

## Method and bank map

- **Load.** RUTH loads as four 64 KB chunks in file order [0, 1, 8, 9]. Code is in banks 0, 8 and 9; bank 1 is calibration and data bank 1 (ATAFF-01).
- **Walk.** `tools/v2r-fam-b/famwalk.py` with `tools/v2r-fam-b/famcfg.py` does a recursive descent from reset, from all 160 vector words and from the 0x66 task words at 1:84B2. It models the inline-argument helpers (ATAFF-45). It walked 36,584 instructions.
  - The one stop left is the `call 1f1c` at 8:F0A3 (GW H6).
  - This run added the helper 0:898A, which is 0:8994 entered through a `skip`.
- **Gaps.** `tools/v2r-fam-b/gapscan.py` and `tools/v2r-fam-b/gapcheck.py` byte-scan every unwalked range for the mask, pending, watchdog and T-command encodings, then check whether each hit lies on an instruction boundary. All 8 hits lie inside other instructions or inline bytes (ATAFF-10, -46).
- **Leads only.** `tools/v2r-fam-b/gaplin.py` linear-decodes the gaps to look for further HSO writes. It found none (ATAFF-37).
- **Register bank.** No BANK1-3 instruction occurs in walked code, so every SFR reference is at register bank 0.

## 1. Vectors (GW §a)

| Prio | Source | Cell | Bracket |
|---|---|---|---|
| 0-5 | HSO0-5 (injectors) | 0:3FDC, 3FE1, 3FE7, 3FED, 3FF3, 3FF9 | raised only by injector opens (0xA0+n), so only with a running engine (ATAFF-31) |
| 6, 7 | HSO6, HSO7 | 0:3FFF, 0:4005 | **[masked]**: 0x023F has no bit 6 or 7 (ATAFF-32) |
| 8 | HSO8 | d | spark pulses 0x28/0x08 never carry T (ATAFF-33) |
| 9 | HSO9 | 0:2D5E | **[never raised]**: unmasked, but 0x89 is never sent (1:3F04 = 00) (ATAFF-34) |
| 10-16 | HSO A-F, FIFO half full | d | |
| 17 | INT | 0:31C7 | **[gated R62.5]**: set only after the companion probe (reg 0x54 = 2, reg 0x50 = 0x10) (ATAFF-14) |
| 18 | HSI0 pin | 0:2114 | |
| 19-29 | HSI, A/D, alternate timer, 0x10-0x15 | d | |
| 30 | HSO 0x16 | 0:21C0 | the tick |
| 31-38 | HSO 0x17-0x1E | d | |
| 39 | HSO 0x1F | 0:3FD7 | long-pulse recheck (ATAFF-35) |

- **Entry and exit.** Every handler starts with PUSHP (ATAFF-06). Handlers end in `popp; retei`, or in the common exit 0:27B3: pushp; di; four `stw R0,[R0+1f00]`; popp; popp; retei (ATAFF-08).
- **Nesting.** Only p17's tree runs an EI. The EI at 0:5A34 is followed at once by POPP, so it opens no window. The EI at 0:49DE (probe success, then RET) can let a pending source in (ATAFF-16, INFERENCE).

## 2. Enable (GW §b)

| | RUTH |
|---|---|
| 0x08 I/O mask | **0x04** at 8:247F (from Ra9); 0x06 when R62.5 is set (8:247A), and at 0:49DB on probe success |
| 0x12 HSO mask #1 | **0x023F** at 8:2482 |
| 0x16 HSO mask #2 | **0x8040** at 8:2486 |
| Pending clears | 8:23B0, 23B2, 23B4 (boot only) |
| First EI | 8:23E2 |
| Mask routine, cadence | 8:23E4 (block 8:2458-248A); boot 8:21E3, then task 0x0C (8:33F8), once per cycle of the 0x66-entry table |
| p17 gate | R62 bit 5, set at 0:49D6 after the probe |
| Claims | ATAFF-09 to -16, -46 |

- **Pending registers.** No ROM-fixed code writes a pending register other than the boot clears (ATAFF-10).
- **0x08 values.** Only 0x04 and 0x06 are written to 0x08, so no HSI-, A/D- or timer-class interrupt is ever enabled (ATAFF-13).
- **Boot table.** The boot preset table 1:7CCD writes no SFR (ATAFF-15).

## 3. HSO (GW §c)

| Channel / use | RUTH |
|---|---|
| HSO0-5, injectors | **Open.** 0xA0+n (T) from Rb7 (0:3E34 auto, 0:3E40 slot 2n); also 0x20+n without T at 0:3D0B. **Close.** n in slot 2n (0:3D3A, 0:3F16) (ATAFF-31) |
| HSO6 | 0x26/0x06 pulse from the tick, no T, while 0x03CB bit 0 is set (ATAFF-32) |
| HSO8 | 0x28 in slot 0x11, 0x08 in slot 0x13, never T (spark, ataff-def) (ATAFF-33) |
| HSO9 | never driven (1:3F04 = 00) (ATAFF-34) |
| Timer select (b6) | never |
| 0x10 timed A/D; 0x11-0x15 | only the boot reservation codes 0x11, 0x13, 0x15, 0x17, without T (ATAFF-30) |
| Software codes | 0x96 tick (p30); 0x9F long-pulse recheck (p39, armed at timer + 10,000) |
| Tick re-arm | auto, entry + [Ree+20] = 0x00BB = 187 (0:22B8) |
| Reserved slots | 0x00-0x0E even, 0x11, 0x13, 0x15, 0x17 (12) |
| Other writers | 9:304E sends close commands 0-5 (firing-order byte - 1), without T. 8:2699 is an unreferenced send (ATAFF-37) |

## 4. Timers, HSI, A/D (GW §d)

| | RUTH |
|---|---|
| Master timer | 0x13/0x06/0x13 retry idiom; never written (ATAFF-29) |
| Tick | 187 ticks from entry; crystal 18 MHz (INFERENCE, ATAFF-19) |
| Alternate timer | unused (0x11 once at boot) |
| A/D | immediate only, on chip, from task 0x08 (list 1:7B82). A second list goes through the expander. The tick's A/D (0:2EC1, every 8th tick while 0x1579 bit 5) takes the expander branch. No timed A/D (ATAFF-38, -39) |
| HSI mask 0x0C | 0xC1 (bit 1 only if 1:3F04 != 0; it is 00) |
| HSI mode 0x1A | 0x00 |
| FIFO service | p18 and the tick (0:22CA scall 211b) (ATAFF-26) |
| Unload order | time 0x0E, then data 0x0D (ATAFF-27) |
| Boot flush | data reads only while IOS b2 (ATAFF-28) |
| Byte reads of word SFRs | 0x18 and 0x10 bit tests in p39 (0:3F6D ...) and the injector scheduler (0:3E26) (H9) |

## 5. Watchdog (GW §e)

| Tick kick | Gate | Other ISR-context references | Background / boot |
|---|---|---|---|
| 0:21DE `incb R5` | Rd0, `djnz` from 0xFF reloaded per task (8:24EB) and at 5 long-task sites. The 255th tick of one task stops the kicks, sets 0x08A9 bit 7 and stores Rcf in 0x0887 (ATAFF-20) | none found in the p18/p0-7 trees | 0:27D4, 0:3B71, 8:7E08 `incb`; A/D reads 8:25ED (task 0x08) and 0:2EE9 (off); boot 8:21F5, RAM clear 8:24D8 (ATAFF-22) |

- **0x1B bit 6.** No code tests it (ATAFF-47).
- **0x08A9.** The byte is not cleared at boot (ATAFF-21). So "bit 7 set" is not an overrun observable on its own; use the PC of 0:21C8 instead.

## 6. Expander (LSI/LSO), §f.1

LSI A checks and the H3 verdict are in ATAFF-40.
- **H3 holds.** The tick loopback 0xE4 → 0x64, the boot loopback 0xE5 → 0x65 (low 7 bits), the A/D exchanges (ch|0x40 → ch|0xC0) and 0xE1 → 0xE1 are all met by H3.
- **Not covered by H3** (ATAFF-41).
  - 8:E416 needs LSI A = 0x66 after LSO A = 0x66, and LSI B = 3. It is reached only inside routine 8:E2AE, whose first rpm gate needs R77 (rpm × 4) above [Rf8+1C]. R77 stays 0 with no HSI0 edges, so an idle run never reaches it. For an engine-running run in that rpm window, keep LSI B bits 0-1 = 1, or the harness would need a different LSI A rule for 0x66.
  - The bank-9 exchanges compare LSI D's low 7 bits with the LSO D byte written. H3 says nothing about LSI D. Proposed: LSI D = LSO D & 0x7F (echo of the low 7 bits). Their reach conditions are not traced.
- **X1 window.** The tick reads and polls 0x0C80-0x0C9F. 0:2444 spins with I = 0 while 0x0C8A bit 3 reads 1 (ATAFF-43, -44). This belongs to V2-R item 3; it is listed here because it can hang the tick.

## 7. §f.2 row for ATAFF

| Must be taken, no stimulus | Must be taken with a stimulus | Must never be taken | p30 observable (FACT) | HSI-side observable |
|---|---|---|---|---|
| p30: entry gaps of 187 ticks plus entry latency, never shorter (the base is the entry time). First entry at boot timer + 3. Needs H1 to return | p18 with H7 (HSI0/6/7 edges). p0-5 at injector opens with T (running engine: H7 at cranking speed or above). p39 after an injector end 65,536 or more ticks ahead. p17 after the probe (H4 lifted, reg 0x54 = 2, reg 0x50 = 0x10) | every `d` priority (8, 10-16, 19-29, 31-38); p6 and p7 (masked); p9 (never raised); p17 under H4 | word **0x0214** = timer at entry (0:21C1 `stw R6,[Rd2+94]`, Rd2 = 0x0280); byte **R94** +1 per completed tick, after the loopback (0:2393, so it needs H1); PC 0:21C8 never executed while every task ends within 254 ticks (INFERENCE) | count(18), or a fetch at 0:2114 / the push of 0x27B3 at 0:2118. Not RAM written by the HSI body, because the tick runs that body too (0:22CD) |

- **H rows.**
  - Needed: H1, H2/H3 (§6), H4 (keeps p17 at 0), H6 (the `call 1f1c` at 8:F0A3), H7 (for p18, p0-5), H8, H9 (p39 and the injector scheduler), and Hx-W (GW README §f.1): RUTH's word stores to odd registers go to bank-1 RAM 0x100 + (n - 1). Without it 0:33A5 `stw R48,R95` would overwrite the tick counter R94, so the R94 observable's "only writer" holds only under Hx-W (ATAFF-25, ATAFF-rv-1).
  - New (proposed): LSI D low-7 echo for the bank-9 exchanges, and an X1 reply for 0x0C8A that clears bit 3 (ATAFF-44).
- **Proof 2.** HSO source p30 with no stimulus; HSI source p18 under H7, proved by count(18).

## Open points

1. Is LSI D's low-7 echo what the hardware returns? (UNKNOWN, hardware.) The ROM expects it at 9:50B8, 9:5571, 9:55CD and 9:5A71, and the reach conditions of those exchanges are not traced.
2. Where the bank-9 LSI D exchanges are reached from, and the index range of byte 0x0212 used by 9:302D (ATAFF-37).
3. The run-time writer of 0x03CB bit 0 (0:A115), which starts the HSO6 pulses: not traced.
4. No verifier pass yet. Every row is `follow-up`.

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2-R item 1 | "ATAFF from `ataff-def` if it has committed the rows (D10)" | `ataff-def` has committed engine facts (rom-scout, census, traces), but none of the GW §a-§f rows. This note supplies them; D10 can cite ATAFF.md/ATAFF.tsv. | ataff-def README §Status; ATAFF-04 to -44 |
| V2-R, oracle | eight traced families plus six new | ATAFF's §f.2 row: p30 at 187; p6, p7 and p9 must-not; observables 0x0214 and R94 | ATAFF-17, -25, -32, -34 |
| GW README §f.1, V2a (review fix) | ATAFF needs "H1, H2/H3, H4, H6, H7, H8, H9, H13, Hx-AD, Hx-D, Hx-ADE"; V2a's odd word-direct alias check names MPAL6 only | add Hx-W to ATAFF's needs and ATAFF to the Hx-W families; the R94 oracle row is INFERENCE with Hx-W in its stimulus, as PYAF2's R93 row; V2a's check also pins RUTH: after 0:33A5 `stw R48,R95`, byte 0x94 is unchanged and word 0x0194 = R48 | ATAFF-25, ATAFF-rv-1; PYAF2-19, -41 |
| V2b/V2e (8065 IOS, HSO) | the expander model is the GW H3 rule | Add a settable LSI D rule (default: echo the low 7 bits) and an LSI B value. RUTH's bank-9 exchanges and its engine-running exchange 8:E416 need them; H3 alone does not cover them | ATAFF-41 |
| V2g (X1 log) | 0x0C80-0x0C9F replies for NGIC9/CBR2 | RUTH's tick also polls 0x0C8A bit 3 with I = 0 (0:243F); the default reply must not hold bit 3 at 1 | ATAFF-43, -44 |
| ataff-def rom-scout §1b | "HSI mask 0xC1 = HSI0, HSI6, HSI7 (bit 1 only if 1:3F04 != 0)" plus "[Rfa+50E] adds HSI6" | The `orb 0x40` on [Rfa+50E] is a no-op, because 0xC1 already has bit 6. The mask is 0xC1, or 0xC3 if 1:3F04 != 0 | ATAFF-11 |
| ataff-def rom-scout §2 | "analogue inputs go through an external converter on LSSO A/B/C" | Both paths exist. Task 0x08 (8:25D1) runs immediate on-chip conversions on the 1:7B82 list, then an expander list. Only the tick's 0:2EC1 is expander-only | ATAFF-38 |
