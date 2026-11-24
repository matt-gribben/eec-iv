# VET1 (50a1cbf8) batch 3, "idle-air-and-other": evidence

Image VET1.BIN, key v3-50a1cbf89b0f2180. Lookup records come from `details_union.json`. Listings come from `eec-dis <ret> n`, started at each return address (aligned).
Scripts are in `vet1/b3/`:
- `inl.py` decodes the inline arguments of the function stubs.
- `vars.jsonl` reads the RAM variables.
- `ab3.jsonl` runs the idle pokes.

The code is laid out like T4J1 (CZAW0) `t4j1-definition/trace-3.md`, and most routines are the same function. That gives the names, and the citations are on each entry.

## 0. Variables, stubs, axes

- Stubs (FACT, inline bytes):
  - Byte stubs 0x76E0/0x76E5/0x76E8/0x76EB and word stubs 0x7753/0x7758/0x775E take 4 inline bytes.
  - Bytes 0-1: base register Rf0+n (low nibble of the high byte) plus a 12-bit offset.
  - Bytes 2-3: the input address.
  - Base registers come from VET1.md (Rf0 = BE00, Rf4 = C368, Rf6 = C9FC, Rf8 = CF62).
- RAM bases from the stores: R6a = 0x0180, R6c = 0x0280, R6e = 0x0380, R70 = 0x0480. Offsets are signed.
- Variables (FACT by run, `vars.jsonl`):

| Var | Reading | Meaning |
|---|---|---|
| Ra4 (word) | 3600 at 900 rpm, 9998 at 2500 rpm | RPM × 4 |
| Ra7 | 97 → 67 at ad8 130 → 300 | ECT |
| Ra8 | 41 → 67 at ad9 560 → 300 | ACT |
| Ra6 | 97, unmoved by ad8 | ECT latched at start (INFERENCE) |
| 0x0312 | 3643 idle, 5792 at idle MAF 160, 3652 part | Load (1/32768 INFERENCE), compared at [R6e+92] |
| 0x0098 | 547 / 870 / 1524 | airflow (the same ratios as T4J1 Ra0) |
| 0x0257 | 99 at hsi5 110 Hz | VSS |
| 0x0757 | 224 in every state | BP byte (INFERENCE: VET1 has no BP input) |
| 0x0316 | 3838 idle; moves with ECT, ACT, MAF | idle-air demand (section 11) |
| 0x03DA | 5188 / 8250 / 4995 | not traced yet |
| 0x0314 | 5189 idle | not traced yet |

- 2 °F per count for ECT/ACT is INFERENCE, as in A9L and T4J1; ECT and ACT read the same as T4J1 at the same counts.
- Axes:
  - 0xC7A4 ECT: -10 → 0, 35 → 3, 65 → 6, 110 → 9 (×16).
  - 0xCB4E Load: 3277 → 0, 26214 → 7.
  - 0xC054 Ra4: 3000 → 0, 6000 → 3, 18000 → 9.
  - 0xC818 Load (4.4): 3277 → 0, 6554 → 2, 22938 → 7.
  - Out-of-batch normalisers, from the ROM bytes and the inline decode:
    - 0xC01A, input Rc0, at 0x9772: (0,0) (6,32) (15,48) (35,80) (60,96) (120,104) (255,112), then << 4.
    - 0xCD16, input Ra7, at 0xA2C0: (-10,0) (8,16) (13,32) (50,64) (85,96), then << 4.
    - 0xCD02, input R3c = byte 0x013D, at 0xA2D1: (0,0) (10,512) (60,1024) (255,1280).
- Sizes: the tables are 0x50 apart at 0xCB96, 0xCBE6, 0xCC36 and 0xCC86, so each is 8 × 10. 0xC7C8 → 0xC818 is also 8 × 10.
  - 0xCE6E → 0xCE98 → 0xCEC2 are 42 apart, so each is 6 × 7. 0xCEC2 → 0xCEFE is 6 × 10.
  - 0xC830 is 8 rows by its normaliser (top row 7.0).

## A/B pokes (ab3.jsonl): idle, 900 rpm, snapshot, poke, 3 s

| Poke | Result | Verdict |
|---|---|---|
| CEC2 cells 128 | Rb2 21760 → 16384 | moved (Rb2 = cell × 128) |
| CE98 cells 200 | 0x0316 3873 → 13324, Rb2 → 32640 | moved |
| CB96 cells 200 | 0x03E6 142 → 200 | moved |
| CC36 cells 20 | 0x04F6 273 → 910 | moved |
| BFE4 Y 100 | 0x0316 3873 → 4240, Rb2 21760 → 22144 | moved |
| C7C8 cells 255 | no change in what was read | not confirmed (0x04F0 not read) |
| C830 cells 255 | no change in what was read | not confirmed (destination not read) |

Not poked: every other entry.

## 1. 0x9715-0x97EA group (T4J1 section 5)

- 0xCB6E: input R1a = `ldsbw Ra7` (0x971E), signed word, flat 0.
  - R18 × Y; the high word goes to 0x04F8 (0x972B), which is read at 0x6D9A/0x6DAB.
- 0xCB4E: input 0x0312. It gives the row of the CB96 group (stw R32 at 0x9741) and the row of 0xC7C8 (0x97BE).
- 0x9747: `cmpw R16,[0x023A]; jc`.
  - When it jumps: the pair 0xCB96/0xCC36.
  - Otherwise: the pair 0xCBE6/0xCC86.
  - This is the T4J1 0x96D1 split.
- 0xCB96/0xCBE6: cell × [Rf4+5f] >> 2 → 0x03E6 (0x976E). The poke gave 0x03E6 = cell.
- 0xCC36/0xCC86:
  - Rows: 0xC01A(Rc0) << 4. Columns: R9e (ECT).
  - The result goes through the 0xA110 × Rb4 term to 0x04F6 (0x97A2).
- 0xC7A4 (Ra7): Y << 4 → R9e (0x97AE-0x97B1).
- 0xC7C8: cell × [Rf4+60] (0x97CC), × 0xC7B0 (Ra4, flat 16384), then `shldw` → R14:R16, returned.
  - The caller at 0x9718 stores R16 to 0x04F0 (0x971A).

## 2. 0xC4A6 (ret 0x9861)

- Input: Ra7 (inline). The output goes to R42 by `ldsbw`.
- Points: 0 at or above 10 counts (20 °F), -30 at or below 0.

## 3. 0xC054, 0xC818, 0xC830 (rets 0x98A3, 0x98B0, 0x98BE)

- 0xC054 (Ra4): Y >> 4 → R30, the 4.4 column.
- 0xC818 (0x0312): the 4.4 row.
- 0xC830: cell → R3e (0x98BE), × [Rf4+6e] + [Rf4+6c], clamped 0..0x2D00, << 2, then compared with [Rf4+74].
- This is reached when R26.6 is clear and the 0x9867-0x988A calibration tests pass. Its use is not traced yet.

## 4. 0xBEA8 (ret 0x9ACC)

- It runs only when [Rfa+6] bit 0 is set (0x9AAC-0x9AB0). Otherwise 0x9AB3 clears Rce, [0x0222] and [0x0214].
- Input: Ra6. Y → 0x022E (0x9ACC).
- When Rdc.7 is set, it clears 0x022C. Otherwise [0x022E] × 4 is compared with 0x022C.
- Points: 15 when warm, 19 at 30 counts, 255 at or below 15. Its use is not traced yet.

## 5. 0xD66A, 0xD674 (rets 0x9DE8, 0x9DF7) (T4J1 section 9)

- 0xD66A: input 0x0757. Y → R41, and R40 = Y << 7 (0x9DE8-0x9DED).
- 0xD674: input 0x0098 (flat 0).
  - 0x9DF7: `ml2w R38,0xEF00` then `divw R38,R40`.
  - The result goes to R40 (0x9E03, stored 1798) and is read in the spark code at 0x2BBC and later.

## 6. 0xA2C0-0xA325: idle-air base (T4J1 section 12)

- Column: 0xCD16(Ra7) << 4 → R30 (0xA2C7-0xA2CA).
- Row: 0xCD02(byte 0x013D) → R32 (0xA2D8).
- R18.1 picks the table (0xA2DE):
  - When set: 0xCE6E (KOEO/crank/cold), × 0xCDBC(R1a).
  - When clear: 0xCE98 (running), × 0xCDAA(R1a).
- `ml3b R20,R38,R3b; shrw R20,2` (0xA301).
- R1a = R40 >> 1, clamped to 255 (0xA2B2-0xA2BD). R40 = R3e >> 7 (0xA2A9).
- 0xCDF6 (Ra4) → R30. 0xCE0E (Ra8) × R30 >> 7, added to R20 (0xA31F-0xA325).
- Then [Rf6+c8], [Rf4+a6] and [Rf6+be] are added under flags (0xA335-0xA34A).

## 7. 0xCDEA (ret 0xA09F)

- Input: Ra6. `clrb R14; ldb R15,R38` (Y << 8) → Rb2 (0xA0B0).
- It also clears 0x0436/0x0438 and stores Rcc to 0x0150.
- KOEO/crank/cold only. The curve is flat 127, so Rb2 = 32512.

## 8. 0xA127-0xA1B4: sum into R40 (T4J1 section 11)

| Lookup | Input | Condition |
|---|---|---|
| 0xBFE4 | Ra7 | |
| 0xBFF4 | Ra8 | |
| 0xD6FC | 0x041F | Re4.2 (0xA150) |
| 0xCD6C | Ra6 | Rc0 < [Rf6+b0] (0xA17B) |

- Each output is added to R40.
- After 0xD6FC, R40 is capped at [Rfa+5a] (0xA166).
- After 0xCD6C, R40 is limited to [Rf0+6] - [Rf6+a2] (0xA19F-0xA1B1).
- The BFE4 poke moved 0x0316 and Rb2.

## 9. 0xA7CB-0xA805: ISC transfer

- 0xCD44 (word 0x0316): column (0xA7D2).
- 0xCD24 (word 0x03DA): row (stw R32 at 0xA7DC).
- 0xCEC2: cell (low byte cleared, `clrb R3a`) × [Rf4+a2] + [Rf4+a4], clamped to 0x8000 → Rb2 (0xA805).
- Rb2 is read at 0x468B, 0x4D22 and 0x4D29.
- The poke gives Rb2 = cell × 128. Rb2 as ISC duty with 0x8000 = 100% is INFERENCE.

## 10. 0xA45B-0xA534 (part, WOT and decel) (T4J1 section 13)

| Lookup | Input | Role in the code |
|---|---|---|
| 0xCDCE | 0x0152 | Y (× [Rfe+7a] >> 7 when R92.5) subtracted from [0x0152] → R1c, floored at 0 |
| 0xCEFE | R14 = Ra4 - R40 | Recorded 7118 at Ra4 9998, so R40 = 2880 |
| 0xCF1A | VSS 0x0257 | × 0xCEFE >> 7, clamped to 0x1FD7 (0xA4A3-0xA4AF) |
| 0xC8BC | R14 | + R3e → R1c, capped by R30 (0xA4C3-0xA4CC) |
| 0xCE1A | R3c | min(R1c, Y) → 0x0152 (0xA534), read at 0xA465 |

## 11. 0xA736-0xA7A9: idle-air demand terms

- 0xCD92: input 0x014C, signed both ways, flat 0. Y → 0x0478 and R42.
- 0xCD7A: input [0x0476] - [0x014C], flat 0. Y → 0x047A.
- R42 + Y is added to R20, clamped 0..0x7FFF (0xA75D-0xA776).
- 0xCE66 (0x0757, flat 0): Y << 4 is subtracted from R20, floored at 0. Then [Rf6+82] is subtracted, floored at 0.
- 0xA809: × 0xEF / [R74+95]. The result is capped at [Rf6+84] → 0x0316 (0xA7A9).
- So 0x0316 = the idle-air demand fed to the 0xCEC2 transfer (INFERENCE from the chain and the pokes).

## 12. 0xDA9A, 0xD71E

- 0xDA9A (0x0098): (Y << 5) + airflow is the divisor of airflow × 0x8000 (`shrw R32,1`), giving 0x0410 (0xA942-0xA958).
- 0xD71E: input R42 (recorded 41 = ACT), flat 40960. Compared with 0x0324/0x0326 (0xAAB6/0xAABF). It has the same form as T4J1 0xF192.

## 13. Thresholds (0xAF30-0xB05A)

- 0xD10E (byte 0x0134): Y << 5 + [Rf6+32], compared with Ra4, sets R24.1. A second threshold, + [Rf6+34], follows.
- 0xCFDA (Ra4, flat 0): compared with Load 0x0312 → Re9.7.
- 0xC4EC: input R3c = `ldsbw Ra7` (0xB006). Compared with word 0x0314 → Re4.7, hysteresis [Rf4+40].
- 0xC508 (Ra4): compared with 0x0314 → Rdd.6, hysteresis [Rf4+40].
- 0xC524 (Ra4, flat 0): compared with 0x0312 → Rdd.5, hysteresis [Rf4+46].

## 14. 0xD791 (ret 0xB529)

- Input: R1c. Flat 1. Y → R17. Traced in section 16: R1c is vehicle speed, R17 a delay.

## 15. Engine-size clue (INFERENCE)

- Load × RPM / airflow: VET1 gives 3643 × 3600 / 547 ≈ 23,980 at idle and 3652 × 9998 / 1524 ≈ 23,960 at part load.
- T4J1 gives 4255 × 3200 / 545 ≈ 24,980, from its trace-3 section 0.
- So the load scaling constant is about 0.96 of T4J1's. That bounds displacement relative to T4J1 only if the airflow units match, which is not traced.

## 16. Idle-air inputs, 0x0757 and 0xD791 (S1b review)

From the listing (FACT unless marked). Base pointers at run time: R6A 0x0180, R6C 0x0280,
R6E 0x0380, R70 0x0480, R72 0x0580, R74 0x07C2; Rf0 0xBE00, Rf2 0xC0F4, Rf4 0xC368, Rf6 0xC9FC,
Rf8 0xCF62, Rfa 0xD50C, Rfc 0xD766, Rfe 0xD7E2. Timer table 0xB2F4 (loaded at 0xB210, walker
0xB219-), in ANTI's format.

- **R40 is the desired idle speed**, as on T4J1: at 0xA36C-0xA383 it is halved, clamped, stored to
  0x015C and shifted left 6; 0xA387 stores R40 - Ra4 (RPM x 4) and 0xA48A forms Ra4 - R40. The sum
  counts 8 rpm. It is filtered at 0x0158, toward word 0x020A instead when R92.5 or R9A.4
  (0xA280-0xA2AF).
- **0xCDBC / 0xCDAA** (rets 0xA2F0, 0xA301): input R1a = R40 >> 1 clamped (0xA2B2-0xA2BD), the
  desired idle speed byte. Y x the 0xCE6E / 0xCE98 cell >> 2 to R20.
- **0xD6FC** (ret 0xA150): always added to R40 when reached (0xA149-0xA15D; the 0x0134 term after
  it only when Re4.2). Input byte 0x041F: timer entries 0xB376 (1 s, up while Re1.2) and 0xB37B
  (down while Re1.3), capped by byte 0xD790 (0xB1CF-0xB1D9). Re1.2 (0xB1C3-0xB1DF): Rdc.7 clear,
  Re3.0 (VPWR 0x0329 below [Rfa+5d], cleared at [Rfa+5c]) and Rd0.7 (closed throttle). Re1.3
  (0xB1E4-0xB1F3): Rc5 at least [Rfa+5b] and VPWR at least [Rfa+5c]. The same code as T4J1's
  0x0145.
- **0xCE1A** (ret 0xA52C): input R3c = word 0x037A - R40, floored (0xA4F5-0xA4FE). 0x037A is stored
  from Ra4 at 0xA110 on every pass except at closed throttle (Rd0.7), where it follows RPM down
  and takes a rise only under the type-byte tests (0xA0F0-0xA110).
- **0xD791** (ret 0xB529): input R1c = byte 0x0257, vehicle speed (0xB4B2). The routine runs only
  when byte 0xCA0C = 2 (0xB4A8), and the curve is read only below the TP threshold [Rf8+46]
  (0xB516-0xB520). Y to R17, stored at 0xB5A8 to 0x0429, which timer entry 0xB354 counts down in
  1/8 s. 0x0429 is tested against 0 at 0xB770 and 0xB78A, where R47.6 is set and cleared; R47.6
  drives 0x046C/0x0952 at 0xB45B-0xB470. So Y is a delay in 1/8 s.
- **Byte 0x0757** is the high byte of word 0x0756, a filter (0x7B8C-0x7BB1, rate [Rfa+66], clamped
  to [Rf2+8]/[Rf2+a]) of byte 0x0554. The BP sensor's period path (0x7B06-0x7B88) needs Rc.2,
  and the HSI2 BP input is not enabled (0xC100 = 0, edis-native/VET1.md §4). Otherwise, at full
  throttle (RPM, TP, load and time windows [Rf2+e]-[Rf2+1e], 0x7AA1-0x7ADB), 0x0554 = load 0x0312
  x 0x77AE / (0xC144 of ACT x 0x054A) (0x7AE2-0x7B00). At power-up (0x2113, 0x559A) and out of
  range it is byte 0xCB0A = 224. INFERENCE: a BP inferred from the load at full throttle (the
  census's 210 after WOT); the 1/8 inHg scale is not checked.
