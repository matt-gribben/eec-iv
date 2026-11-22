# ANTI (GHAJ0) batch 3, "idle-boost-and-other": evidence

Image ANTI.bin, key v3-39262206ff495d80. Lookup records: `details_union.json`. Listings: `b3/sdis.py <addr> <n>`
(eec-dis that steps over the 4-byte inline argument of the stubs 0x7768/0x776D/0x7770/0x7773/0x77DB/0x77E0/0x77E3/0x77E6
and prints curve and input). Pokes: `b3/ab3.py` (output `b3/ab3.out`). Generator: `b3/gen3.py`.

## 0. Conventions and variables

- Inline argument (FACT, bytes): word 1 = base index << 13 | offset (Rf0..Rfe), word 2 = input address. An input
  "RAM 0x0030 / 0x003C / 0x0014 / 0x001C" in the census is a register (R30, R3c, R14, R1c) loaded just before the call.
- RAM bases (as VET1, offsets signed): R6a = 0x0180, R6c = 0x0280, R6e = 0x0380, R70 = 0x0480.
- Table stubs 0x78A1/0x78B0: R30 = row, R32 = column, R34 = columns, R38 = address (FACT, 0x93AD-0x93C2). Wrapper 0x9FF3
  loads R30 = R9E, R32 = Ra0.
- Table sizes from ROM spacing: 0xCAC2 → 0xCB12 → 0xCB62 (0x50: 8 x 10); 0xCC52 → 0xCCA2 → 0xCCF2 (8 x 10);
  0xD20A → 0xD234 → 0xD25E (42: 6 x 7); 0xD25E → curve 0xD29A (60: 6 x 10); 0xC223 → curve 0xC274 (81: 8 x 10, INFERENCE).
- Axes in def-3 are index axes (values 0..n-1); the breakpoints sit in the normaliser curves (reference pairs in
  `b3/dump.txt`).
- Words read in `ab3.py` (warm, ECT ad8 130; idle 900 rpm with HSI5 40 Hz / part 2500 / WOT 4500 rpm MAF 850):

| Word | idle | part | WOT | Meaning |
|---|---|---|---|---|
| Rb0 | 14720 | 19968 | 32384 | ISC duty word (0x8000 = 100 %); not the HSO 6 duty (README, Conflicts: run hso6.jsonl) |
| 0x032E = 0x0330 | 32000 | 32000 | 25344 | open-loop λ word (32768 = 1.0, INFERENCE) |
| 0x0320 | 1864 | 3714 | 6194 | idle-air demand (BP-corrected 0x014C) |
| 0x03A8 | 11947 | 7521 | 37118 | load << 15 / f(RPM) |
| 0x014C | 2560 | 4410 | 6890 | idle-air sum R20 |
| 0x0150 | 0 | 1851 | 4331 | decel term (capped R1c) |
| 0x0156 | 1536 | 1536 | 1536 | filtered R40 (ECT/ACT/start adders) |
| 0x04E6 | 21 | 27 | 276 | transient-fuel target |
| 0x0468 | 144 | 144 | 144 | RPM + ACT idle-air term |

## A/B pokes (ab3.py, poke after settling, 3 s, every state)

| Poke | Moved | Verdict |
|---|---|---|
| D25E cells 0 / 255 | Rb0 → 0 / 32640 (all states) | FACT: D25E writes Rb0 |
| CB12 cells 200 | 0x032E → 50432 (all) | FACT |
| CAC2 cells 0 | 0x032E 32000 → 32768; WOT 25344 → 26112 | FACT |
| C9AE flat 128 | 0x032E → 64512; WOT 51456 | FACT |
| C0B4 / C0C4 flat +40 | 0x0156 1536 → 6656, 0x014C, 0x0320, 0x0150, Rb0 up | FACT |
| D0FC flat +40 | 0x0156 → 5120, Rb0 up | FACT |
| D186 flat +400 | 0x0468 144 → 544, 0x014C, 0x0320, Rb0 up | FACT |
| CBE2 flat 0 | 0x04E6 21 → 171, 27 → 226, 276 → 857 | FACT |
| C124 Y 0 | nothing read moved | destination not read |
| D202 flat 0 | nothing (Y is already 0 at BP 239) | consistent |

## 1. Open-loop fuel, 0x9200-0x9500 (to 0x032E/0x0330)

- 0x934B-0x9394: open-loop off path stores 0x8000 to [R70+46]/[R70+48]; λ = 0x8000 + ... from Ra9.
- 0x939E: scall 0x9556 (R3c multiplier: 0xC9BA / 0xC9D2 / ...), R36 = [Rf4+40], scall 0x9628: R30 = (ACT x w + ECT x (128 - w)) >> 7.
- C118(R30) → row, C15C(0x031E) → column, table CB12 (Rf4+0x374) → R3E, x C9AE(ACT), << 2 (0x93C5-0x93DA).
- Again with [Rf4+41]: C118(R30) row, C0EA(Rbe) column, table CAC2 (Rf4+0x324); 0x9402 subtracts the cell, x word 0x0158, x R3c → 0x9494 stores 0x032E/0x0330.
- C90E (ret 0x9279) / C91C: limit for counter 0x013C; past it, 0x0158 steps by 1 toward 0x0100 (0x9282-0x929E).
- C9BA (0x95C2): Rce.7 set, R26.6 or type byte <= 3. C9D2 (0x9615): Rce.7 clear, Rce.0, [Rf4+46] <= 0x04F6 (WOT-only in census). Both flat 128.

## 2. Transient fuel, 0x9D7F-0xA0D4

- 0x9E5D: time delta from R84 → [R6e+b2/b4]; CBE2(ECT) << 4 → R9E; C140(load 0x031C) → Ra0; wrapper 0x9FF3 table CC52 (Rf4+0x4B4); cell x [Rf4+56] x CBFA(RPM) << 1 → 0x04E6 (0x9EAF).
- 0x9EE5: 0x04E6 - 0x0236 sign picks table 0xCCF2 with CC32(RPM) (rising) or CCA2 (Rf4+0x504) with CC12(RPM) (falling); result >> 14 → 0x04E4; R1c = R20 << 8 / 0x04E4 (0x9F38-0x9F44): a time-constant division. Transient-fuel (wall-wetting) reading is INFERENCE.
- 0xA06B: C8CA(ECT) → R42 (flat 0). 0xA0AD: C124(RPM) >> 4 row, CD42(load) column, table C223 (Rf2+0x5F); 0xA0D4: cell x [Rf2+c] + [Rf2+a], clamp 0..0x2D00, << 2, compare [Rf2+12]: VET1's 0x98BE shape. C124 is also called at 0x9D7F (→ R9E, with C0F8 → Ra0), outside this batch's tables.

## 3. BP and the start / adder terms, 0xA5D8-0xA9B6

- 0xA5D8: D9C6(0x0757) → R41, R40 = Y << 7; D9D0(0x0098) x 0xEF00 / R40 → R40. D9C6 pairs (255,255) (196,213) (162,185) (0,64); D9D0 flat 0.
- 0xA852: when word 0x012E < 0x800: D17A(0x00A6) → Rb0 high byte (start ISC duty); 0xA875: Rdc.3 and Rdc.4 load Rb0 = [Rf6+10c].
- 0xA8F0: R40 = C0B4(ECT) + C0C4(ACT), + DA58(0x03EC) (x [Rf4+87] >> 7), + D438(0x0138) on Re2.2, cap [Rfa+58], + [Rf6+9c] or D0FC(0x00A6) by Rbe against [Rf6+a9]/[Rf6+a8]; >> 1, filter 0x784C into 0x0156 (0xA9AA).

## 4. Idle air to Rb0, 0xAAC6-0xB07E

- R30 = 0xFF; D14C (R18.1) or D13A → R20; D0A6(ECT) << 4 row, D092(byte 0x0141 [R6a+c1]) column, table D20A (Rf6+0x2D6) or D234 (Rf6+0x300); R20 = Y x cell >> 2 (0xAB0F).
- R18.0: D186(RPM) + D19E(ACT) → R1a, + R20, → 0x0468.
- 0xACA8-0xAD8B: decel term: D15E(0x0150), CDB6(RPM), D29A(Ra4 - R40) cap, D2B6(0x04EF), CDCA(Ra4 - R40), D1B6(R3c) cap → 0x0150.
- 0xAFBC: D122(0x014A) → 0x0464, D10A(0x0462 - 0x014A) → 0x0466, sum into R20; 0xAFF7: R20 << 1 → 0x014C.
- 0xAFFC: R30 = R20 - D202(BP) << 4 - [Rf6+7a], scall 0xB082 (x 0xEF / [R74+97]: BP ratio), cap [Rf6+7c] → 0x0320. C846(RPM): 0x03A8 = (0x031C << 15) / Y.
- D0D4(0x0320) row, D0B4(0x03A8) column, table D25E (Rf6+0x32A) → Rb0 = cell x [Rf4+88] + [Rf4+8a], cap 0x8000 (0xB063-0xB07E).
- Verdict (pin corrected afterwards: HSO 6 carries 0x02E0, see README Conflicts): the duty Rb0 is written by an idle-air chain with VET1's layout (0x014C sum, BP term, transfer table, start-ECT duty): ISC, INFERENCE (strong). It reaches 32384 (99 %) at WOT because the demand row and column follow load (0x0320, 0x03A8). No wastegate output found in this batch.

## 5. Load thresholds, 0xB6D1-0xB81A

- D438(0x0138) << 5 + [Rf6+30] vs Ra4 → R24.1 (0xB6D8).
- D382(RPM) vs load 0x031C → Re7.7 (flat 0). C92A(ECT) vs word 0x031E → Re2.7 (flat 62259). C946(RPM) vs 0x031E → Rdb.6 (52429 below 2250 rpm, 24576 from 6500 rpm). C962(RPM) vs 0x031C → Rdb.5 (flat 0). Hysteresis [Rf4+38], [Rf4+3a]. Uses of the flags not traced.
