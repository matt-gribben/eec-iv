# PYAF2: interrupts, timers and HSO, traced from the image (V2-R item 1, new image)

One member: `research/09-calibrations/PYAF2/roms/2L2AAC_PYAF246.256k.bin` (2002 Explorer Sport Trac, 4.0 SOHC V6, automatic; VID `PYAF246.HEX`). The image is not in the plan's family list yet. It is on `main`, not on the `eecv-research` branch. Static trace only (same tools as [ATAFF.md](./ATAFF.md)). Claim ids `PYAF2-nn` are rows of [`PYAF2.tsv`](./PYAF2.tsv). Every `verified` value is `follow-up`: the tracer re-read the bytes, but there has been no independent verifier pass.

**Summary**
1. **Shape.** The code is RZASA-shaped (CBR2), with different bytes (PYAF2-03). Live vectors: p0-7, p17, p18, p30-34 and p39, all with bank-0 handlers. The other 25 go to the default stub 1:D51A (PYAF2-04, -05).
2. **Masks.**
   - Values: HSO #1 = 0x00FF; HSO #2 = 0x8040; I/O = 0x04, or 0x06 after the companion probe.
   - The HSI mask is 0xC3. HSI1 is enabled, because a `cmpb R0,1` test never matches.
   - The dispatcher opens HSO #2 = 0x87C0 for one NOP at 8:2463. That is the only point where p31-34 can enter (PYAF2-06 to -09).
3. **Tick and p39.** p30 runs every 250 ticks and p39 every 2,000, from the 24 MHz-shaped clock table. RUTH reads a different calibration byte and selects the 18 MHz table from the same family (PYAF2-14 to -17).
4. **Tick loopback.** The tick has the H1 loopback (0xE4 → 0x64), but only on one tick in four (PYAF2-19, -20). The watchdog kick is gated by R96 (PYAF2-18).
5. **Differences from RZASA.** p32 is never armed: no 0x98 command is ever written. p34 (0x9A) is armed, at two sites, one of which looks like a commanded gear change. No 0x10/0x30 timed-A/D pair is commanded. HSO9 is driven without T, and HSO9's interrupt is masked (PYAF2-24 to -29).

## Method

- **Walk.** As in ATAFF.md: 54,890 walked instructions. The 6 `invalid` stops of the earlier run were inline bytes of the helper 9:2D11, which takes 7 bytes and was added in this run (PYAF2-38). One stop is left, the H6 `call 1f1c`.
- **Gap scan.** It has 2 hits, both inside other instructions (PYAF2-10).
- **Register banks.** PYAF2 uses BANK1-3 (as RZASA). Only register-bank-0 references are counted as SFRs.
- **Odd word-direct operands.** These (R1B, R15, R91, R93, R95 as words) are read as bank-1 RAM, by HWREF Table 6-6, the way GW reads RZASA's R3F. That mapping is labelled INFERENCE where a claim depends on it.

## 1. Vectors (GW §a)

| Prio | Cell | Bracket |
|---|---|---|
| 0-7 | 0:4FA4, 4FAA, 4FB1, 4FB8, 4FBF, 4FC6, 4FCD, 4FD4 | raised by injector opens 0xA0+n (running engine). Which n a V6 uses is not traced |
| 17 | 0:6476 | **[gated Rc6.4]** (probe: reg 0x54 = 2, reg 0x50 = 0x10) (PYAF2-11, -12) |
| 18 | 0:2409 | |
| 30 | 0:251D | tick |
| 31 | 0:246A | taken only on the NOP at 8:2463; arm sites gated (PYAF2-26) |
| 32 | 0:2485 | **[never armed]**: no 0x98 command, no list address in 0x1494 (PYAF2-24) |
| 33 | 0:24A0 | taken only on the NOP at 8:2463; three arm sites (PYAF2-26) |
| 34 | 0:24BB | taken only on the NOP at 8:2463; two arm sites, one a gear-change shape (PYAF2-26) |
| 39 | 0:24D6 | periodic, no stimulus (PYAF2-15) |
| others | d (1:D51A) | |

- **Entry.** Every handler starts with PUSHP.
- **Exit.** p31-34 end `popp; ret` and leave I = 0 (PYAF2-22). The others end `popp; retei`, or in the common exit 0:2FF8 (PYAF2-21).

## 2. Enable (GW §b)

| | PYAF2 |
|---|---|
| 0x08 | **0x04** at 8:23C0 (0x06 if Rc6.4); `orb R8,2` at 0:65F6 on probe success |
| 0x12 | **0x00FF** at 8:23C3 |
| 0x16 | **0x8040** at 8:23C7 and 8:2465; **0x87C0** (from bank-1 RAM 0x0194) at 8:245F for one NOP |
| Pending clears | 8:2319, 231B, 231D (boot only) |
| First EI | 8:235A, then `reteialt` at 8:244D (PYAF2-13) |
| Mask routine, cadence | 8:235C: boot 8:21ED, then task 8:2E4D in the main list 1:AF68 (PYAF2-07) |
| p17 gate | Rc6 bit 4, set at 0:65F1 (PYAF2-11) |

## 3. HSO (GW §c)

| Use | PYAF2 |
|---|---|
| HSO0-7 injectors | open 0xA0+n (T) from R87; 0x20+n without T at 0:51D6, 9:4EAB; close n (PYAF2-28) |
| HSO9 | 0x29 in slot 0x15, 0x09 in slot 0x17, no T; masked (PYAF2-29) |
| Pin A | 0x2A / 0x0A pulse pairs (0:23CC, 0:7CD1) |
| Timer select, 0x10 timed A/D, 0x11-0x15 | never, except the boot reservation codes (PYAF2-29, -30) |
| Software codes | 0x96 tick; 0x9F p39; 0x97 (p31); 0x99 (p33, three sites); 0x9A (p34, two sites); **no 0x98** (PYAF2-24) |
| Tick re-arm | auto, R6 + [Rea+56] = 250, R6 read inside the handler (PYAF2-14) |
| Reserved slots | 0x00-0x0E even, 0x11, 0x13, 0x15, 0x17 (12) (PYAF2-30) |

## 4. Timers, HSI, A/D (GW §d)

| | PYAF2 |
|---|---|
| Master timer | retry idiom; never written |
| Tick / p39 | 250 / 2,000 ticks (table 1:B2C8); crystal open (PYAF2-17) |
| A/D | immediate only (task 8:25FC, list 1:9990, plus an expander list) (PYAF2-33) |
| HSI mask / 0x1A | **0xC3** / 0x00 |
| FIFO service | p18 and the tick (0:25C1) (PYAF2-31) |
| Byte reads of word SFRs | 0x18 in the injector scheduler (0:4BE7); 0x10 bit tests in the long-pulse code (0:4F4B ...) (H9) |
| Data bank 1 | boot clears 0xF000-0xF403 as RAM (PYAF2-37) |
| X1 window | 0:2E34 spins with I = 0 while 0x0C8A bit 3 reads 1, on R93-bit-1 ticks (PYAF2-40; as RUTH) |

## 5. Watchdog (GW §e)

- **Tick kick and gate.** The tick kicks at 0:2545 `incb R5`. The gate is R96, `djnz` from 0xFF reloaded per task. On expiry the tick sets 0x0865 bit 7 and saves ASP in 0x0832 (PYAF2-18).
- **Other references.** PYAF2-34 lists them.
- **0x1B bit 6.** Never tested (PYAF2-39).

## 6. Expander, §f.1

- **H1.** Applies, every 4th tick (PYAF2-20).
- **H3.** Meets every exact and low-7-bit LSI A check found (PYAF2-35).
- **Beyond H3.** Several exchanges also compare LSI D's low 5 or 7 bits with a code, which H3 does not define (PYAF2-36). This is the same gap as ATAFF-41.

## 7. §f.2 row for PYAF2

| Must be taken, no stimulus | With a stimulus | Must never be taken | p30 observable | HSI-side observable |
|---|---|---|---|---|
| p30: gaps of 250 ticks plus entry latency (base: a timer read inside the handler). p39: gaps of about 2,000 ticks plus the handler's run time. Needs H1 and an X1 reply that clears 0x0C8A bit 3 (PYAF2-40) | p18 with H7; p0-7 at injector opens; p17 after the probe (H4 lifted). p31, p33, p34: count not asserted (arm gates not traced) | every `d` priority (8-16, 19-29, 35-38); **p32** (never armed); p17 under H4 | byte **R93** (0x0093) +1 per entry (0:25C9); PC **0:2605** (past the loopback) on every 4th entry, needs H1; word 0x0190 non-zero while the periodic list runs (p39) | count(18), or a fetch at 0:2409 / the push of 0x2FF8 at 0:240E |

- **Every p31, p33 or p34 entry** has stacked return address 8:2464 (PYAF2-09).
- **Proof 2.** p30 with no stimulus; p18 under H7.

## Open points

1. **p31, p33, p34 arm gates.** The arm sites are FACT; the gates are not traced. This is the RZASA §h.2 #6/#7 work, repeated for PYAF2's addresses.
2. **Crystal.** The selector byte 1:251A = 06 picks the 250-tick table, so it is open whether that byte means the crystal (PYAF2-17).
3. **Injector channels.** Which of HSO0-7 the V6 uses is not traced.
4. **Verifier pass.** None yet.

## Plan deltas

| Step | Current text | Proposed change | Evidence |
|---|---|---|---|
| V2-R item 1 | six groups: CVAF1, JCOL, MPAL6, N9XJ6, N9XL1, ATAFF | Add PYAF2 as a seventh group (one image), with note and claim table PYAF2.md/.tsv. "51 banked images" in V2.2/V2h becomes 52 once the census takes PYAF2 | this note; PYAF2 group.toml (not in the census) |
| V2-R, oracle | — | PYAF2 rows: p30 at 250, p39 at about 2,000, p32 must-not, p31/p33/p34 not asserted | PYAF2-14, -15, -24 |
| V2e (HSO) | RZASA's p33 behaviour is the model for the one-NOP window | The window's arm sources differ per image. PYAF2 arms 0x97, 0x99 and 0x9A, not 0x98. Tests must take the codes from the oracle rows, not from RZASA | PYAF2-24, -26 |
| V2d (clock) | crystal per family from K9 | PYAF2 selects the 24 MHz-shaped table (250/2,000), and RUTH the 18 MHz one from the same family. A per-image crystal choice (settable, logged) is needed, not a per-family one | PYAF2-16, -17; ATAFF-18 |
| V2b/V2e (expander) | H3 for LSI A only | LSI D rule needed (as ATAFF) | PYAF2-36 |
