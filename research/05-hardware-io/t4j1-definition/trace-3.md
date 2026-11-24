# T4J1 (CZAW0) batch 3, "idle-air-and-other": evidence

Image T4J1.BIN, key v3-e708e5b1cf7b8d36. Lookup records come from `details_union.json` (part, wot, decel and cold runs).
The aligned listings come from `eec-dis <ret> 9`. Scripts are in `t4j1/b3/`: `dump.py` (records and listings), `vars.jsonl` (RAM reads) and `ab3.jsonl` (pokes and input steps).

## 0. Variables (FACT by run, unless marked otherwise)

- The function stubs 0x74AF/0x74B4/0x74BA (byte) and 0x7525/0x7530 (word) take 4 inline bytes:
  - bytes 0-1 give the base register nibble (Rf0+2n) and a 12-bit offset;
  - bytes 2-3 give the address of the input variable.
  - FACT: listing 0x74BA-0x74D3.
- Raa (word) = RPM × 4. It reads 3196-3200 at 800 rpm and 10000 at 2500 rpm.
- Rad = ECT and Rae = ACT, in thermistor-curve units. They read 97 and 41 at ad8 130 and ad9 560, which is 0xDBA6 at counts / 4. The 2 °F per count scale is INFERENCE, as in A9L.
- Rac = a latched ECT. It reads 97, and it stays 97 when ad8 300 moves Rad to 67. INFERENCE: ECT at start.
- 0x031E (word) = Load.
  - It reads 4255, 6664 and 3889 at idle MAF 110, idle MAF 160 and 2500/MAF 230.
  - It is [0x037E] / [Rf4+22] (0x95E9-0x95FF), and it is proportional to Ra0 / Raa in all three states.
  - The scale of 1/32768 is INFERENCE. 0x031F is its high byte.
- Ra0 = airflow. It reads 545, 854 and 1558, which follow the MAF curve 0xD9A6 ratios: 1 : 1.55 : 2.84 predicted, against 1 : 1.57 : 2.86 seen.
- 0x07E3 = BP. It reads 239 at hsi2 159 Hz and 189 at 140 Hz. The 1/8 inHg scale is INFERENCE.
- 0x0473 = VSS. It reads 99 at hsi5 110 Hz and 135 at 150 Hz.
- RAM bases: R72 = 0x180, R76 = 0x380, R78 = 0x480 and R7a = 0x580. They are found from the stores, which use signed offsets.

## A/B pokes (ab3.jsonl)

Method: part load (2500 rpm, MAF 230), snapshot, poke every Y or cell, run 3 s, read, undo.

| Poke | Result | Verdict |
|---|---|---|
| DBFC Y 0x4000 | 0x0524 55→27 | moved |
| DAAC Y 0 | 0x0462 7→0 | moved |
| DA8C Y 0x400 | 0x0463 1→4 | moved |
| EB0C Y 20 | 0x0299 6→20 | moved |
| E572 Y 0x4000 | 0x0316 36045→16384 | moved |
| FFE4 Y 0x100 | 0x02EA 28338→28151 | moved |
| E33E cells 20 | 0x05A0 40→80 | moved |
| E38E cells 64 | 0x05AE 192→384 | moved |
| E2FE Y 0x4000 | 0x05A8 2506→4096 | moved |
| EB22 cells 50 | 0x0310 97→70 | moved (cell + 20) |
| E932 | no move at part load | not confirmed (gated by [0x0228] < 0x800) |
| F0AE | no move at part load | not confirmed |

Not poked: every other entry.

## 1. 0xDBFC (ret 0x3686)

- Input: ldsbw R18,Rae (ACT), word stub 0x7525.
- The output is × [R76+d0] × [R7c+8d] / 0x77, then goes to byte 0x0524, which is read at 0x8DF9.
- The poke moved it.

## 2. 0xDBA6 (rets 0x7775, 0x77AA)

- Input: byte 0x0031 (A/D / 4).
- The bytes are identical to GUFB `function.thermistor`, which is FACT from CZAW0.md section 5.

## 3. 0xE83A (ret 0x794A)

- Input: Ra0. The output is added to Rd2 and clamped. It is read at WOT only.

## 4. 0xDAAC, 0xDA8C (rets 0x9220/0x9509 and 0x9238/0x9513)

- Inputs: Raa and 0x031E.
- Y + 0x80 goes to the bytes 0x0462 (column) and 0x0463 (row).
- At 0x933E: index = [0x0463] × 10 + [0x0462], into the array Rf4+0x836. This is the A9L adaptive-cell scheme (GUFB `axis.adapt_row`).
- The pokes moved both.

## 5. 0x95E9-0x9715 group

| Lookup | Input | Role in the code |
|---|---|---|
| 0xE2D2 | Rad | Column ×16 to Ra4. The recorded column 7.4375 at Rad 97 matches. |
| 0xDB36 | 0x031E | Row, 8 rows (top Y 7.0). |
| 0xE33E | rows 0xDB36, columns 0xE2D2 | × [Rf4+80], × 0xE326 (Raa, flat 0.5), to 0x05A0. |
| 0xE2FE | Rae | × R18, to 0x05A8. |
| 0xE2DE | 0x031E | Same points as 0xDB36. Row of 0xE38E. |
| 0xE38E | | Output to 0x05AE. |
| 0xE42E | rows 0xDAE0(Rc7), columns ECT | Output to 0x05A6. All cells are 64. |

- At 0x96D1, R16 against [0x059E] picks the pair 0xE38E/0xE42E or the pair 0xE3DE/0xE47E.
- The four tables are 0x50 apart, so each is 8 × 10.
- 0xE42E has the same form as GUFB `table.isc_multiplier` (INFERENCE). The census A/B showed no effect on spark.
- 0x05A0, 0x05A6, 0x05A8 and 0x05AE are read at 0x6B13-0x6B8A. That use is not traced yet.

## 6. 0xDF0E (ret 0x97AD)

- Input: Rad. The output goes to R42 (ldsbw).

## 7. 0xDB1A, 0xE4CE, 0xE4E6

- 0xDB1A: input Raa. Its output is the column (>> 4, 4.4 format) of 0xE4E6, and Ra4, the column of 0xF00E/0xF05E. The recorded column 7.0 at 2500 rpm matches.
- 0xE4CE: input 0x031E. Its output is the 4.4 row of 0xE4E6, through the variant 0x75EE. The recorded row 0.625 matches.
- 0xE4E6: the output goes to R3e. Its use is not traced yet.

## 8. 0x9A89-0x9AE7 (read at part load only)

- Cell lookups:
  - 0xF00E: rows Ra6 (0xDB36), columns Ra4 (RPM), weighted by [0x032B] through 0x9EB9.
  - 0xF05E: weighted by 0xEFF8.
- The two are summed, then × 0xEFEC (Rad) × 0xF004 (Rae), × [Rfa+4c].
- 0xEFF8's input is BP (0x07E3).
- INFERENCE: this is the EGR rate, sea level and altitude, the A9L form (GUFB `table.egr_sea`/`table.egr_alt`).

## 9. 0xF0AE, 0xF0B8 (rets 0x9D50, 0x9D5F)

- 0xF0AE: input BP (0x07E3). The output goes to R41, then 0xEF00 / R40.
- 0xF0B8: input Ra0, flat 0.

## 10. 0xE932 (ret 0x9F45)

- Input: Rac. Y << 8 goes to Rbe. It is skipped when [0x0228] >= 0x800.

## 11. 0xA019-0xA06D sum into R40

| Lookup | Input |
|---|---|
| 0xDA5E | Rad |
| 0xDA7E | Rae (flat 0) |
| 0xF170 | 0x0145 (flat 0) |
| 0xE8F0 | Rac (when Rc7 < [Rf6+80]) |

- Each output is added to R40. The sum is clamped by [Rfa+82]/[Rfa+83].
- R40 is the desired idle speed (section 17).

## 12. 0xEA08, 0xE9CC, 0xE93E, 0xE8D0

- 0xEA08: input R40 >> 1, clamped to 255.
- 0xE9CC: 7 columns. It is chosen by R3E.1 at 0xA22B over 0xE9A2. It is 6 rows, because 0xE9A2 + 42 = 0xE9CC. Its inputs are traced in section 17.
- 0xE93E: input Raa, flat 307. The output goes to 0x03BC when R25.0.
- 0xE8D0: input word 0x0332. The output is clamped to 0xC00 and goes to 0x05B2.

## 13. 0xA389-0xA488 (read at part, WOT and decel)

| Lookup | Input | Role in the code |
|---|---|---|
| 0xEA1A | R14 = Raa - R40, floored at 0 | |
| 0xEA36 | VSS 0x0473 | × the 0xEA1A output >> 7, clamped to 0x1FD7 |
| 0xE8FE | R14 | Flat 0. Adds to R1c. |
| 0xE956 | R3c | min(R1c, Y) to 0x0152 |
| 0xE916 | 0x0152 | Read in decel only. |

## 14. 0xE894, 0xE8C4 (rets 0xA6F9, 0xA70B)

- 0xE894: input word 0x0322. Its points have the same shape as GUFB `function.isc_flow`: Y runs 3277 to 32768, and X tops out at 8684 against 9626.
- 0xE894's output (R40) is multiplied by 0xE8C4 (input 0x031F, Load high byte, flat 128).
- INFERENCE: the ISC transfer. No role is given, because the path to the ISC output is not traced yet.

## 15. 0xFFE4, 0xF192

- 0xFFE4: input Ra0. The output goes to 0x02EA, and the poke moved it.
- 0xF192: input Rae, flat 40960. It is compared with [R74+58]/[R74+5a].

## 16. 0xD621-0xD675

- 0xEB18: input Raa >> 7, flat 0. Y << 7 + [Rf8+26] goes to 0x030E, the multiplier at 0xD5FE.
- 0xEAC4 (Raa) and 0xEAF0 (0x031E) are the normalisers of 0xEB22: 11 columns and 7 rows. The recorded column 4.0 at 2500 rpm matches.
- 0xEB22: cell + [Rf8+28] goes to 0x0310, and is added to R86 at 0xD613. INFERENCE: injection timing (GUFB `table.inj_timing` shape).
- 0xEB0C: input Raa >> 7. The output goes to 0x0299.
- 0xE572: input Raa, flat. The output goes to 0x0316, which is read at 0x56CD.

## 17. Idle-air inputs (S1b review)

From the listing (FACT unless marked). Tools: `eec-dis` with a resync after inline-argument calls
(0x74AF/0x74BA/0x7530 take 4 inline bytes), the timer table walker below, and `eec-bench` runs.

- **Base pointers at run time:** R72 0x0180, R74 0x0280, R76 0x0380, R78 0x0480, R7A 0x0580;
  Rf0 0xD992, Rf2 0xDBBA, Rf4 0xDD88, Rf6 0xE6E6, Rf8 0xEA42, Rfa 0xEF44, Rfc 0xF1DA, Rfe 0xFD2C.
  Short index offsets are signed: [R72+b9] is 0x0139.
- **Timer table 0xD38A** (loaded at 0xD087, walker 0xD0B2-0xD160, the same entry format as ANTI's
  0xBA73: ctrl, address, then mask and register when ctrl.0; "set" means any mask bit set).
  Entries used here: 0xD3DC/0xD3E1 byte 0x0145, 1 s, up while Rbd.7, down while Rbd.6;
  0xD441 word 0x0332, 1/1024 s, while Re8 & 0x84; 0xD3A7 byte 0x0139, 1 s, while Re1.2 is clear.
- **R40 is the desired idle speed.** The 0xA019-0xA06D sum (ECT, ACT and start-ECT adders) is
  halved and clamped, filtered at 0x0158 (0xA0B9-0xA0E9), takes the drive/neutral and other adders
  (0xA14F-0xA1CC), and at 0xA2B1-0xA2C8 is halved, clamped to 255, stored to 0x015C and shifted
  left 6. 0xA2CC then stores R40 - Raa (RPM x 4) to 0x014C, and 0xA3DD forms Raa - R40. So the
  byte is RPM / 16 and the sum counts 8 rpm. Run: 0x015C = 66 warm (1056 rpm), 82 with ECT 700
  counts (1312 rpm).
- **0xEA08 / 0xE9F6** (ret 0xA1FC): input R30 = R40 >> 1 clamped (0xA1E4-0xA1EF), the same byte
  as 0x015C. 0xEA08 when R3E.1, else 0xE9F6. Y to R20 (0xA205).
- **0xE9CC / 0xE9A2** (ret 0xA236): rows from byte 0x0139 through 0xE872 (0xA215, 0xA219),
  columns from ECT through 0xE886 (0xA208, x 16 at 0xA212), the same calls and inline bytes as the
  spark ceiling adder 0xEE22 at 0x267B-0x2690. 0x75EE widens a 4.4 byte and falls into 0x75FD,
  so the breakpoints are those of `axis.ceil_r139` and `axis.ceil_ect7`. 0xE9CC when R3E.1, else
  0xE9A2. Cell x R20 >> 2 (0xA236-0xA239): R20 is the idle-air demand, which after the RPM, decel
  and kick terms is stored to 0x014E and goes on to 0x0322 (less [Rf6+4e], x 0xEF / byte
  0x07E3, capped; 0xA6CB-0xA6EE), the input of 0xE894.
- **R3E.1** is cleared at 0xA14F and set at 0xA161 when R26.6 is clear or the type byte 0xE6F1
  is 3 or less. 0xE6F1 = 3, so 0xEA08 and 0xE9CC are always used here.
- **0xF170** (ret 0xA056): R40 = max(R40, Y), a floor. Input byte 0x0145, the timer above,
  capped by byte 0xF3DF (0xA116-0xA121). Rbd.7 (0xA10A-0xA113): Re1.7 clear, Rb9.5 (battery
  0x032E below 0xEFCA = 176, cleared at 200, 0xA0EC-0xA101) and Rd6.7 (Rd6 = 0xFF: TP at or below
  [Rfa+8], 0x7706-0x774E). Rbd.6 (0xA127-0xA139): timer 0x0431 at least 0xEFC8 and the battery at
  200 or more. Run: VPWR 300 counts and TP 60 counts at idle: Rbd = 0x84, 0x0145 = 19 after 20 s.
- **0xE8D0** (ret 0xA293): input word 0x0332, the timer above, cleared at 0x6206 when Re8.2 and
  Re8.7 are both clear. Re8.2 is set at 0x6245 when ECT is above 0xE7BB (220 °F; R48.2,
  0x6212-0x6225), or on R9E.7, R91.0 or the Rea.2 / VSS test (0x622B-0x6242). The term is added
  to R20 only when byte 0xE7AC is not 0, Re8.2 is set and word 0x0334 is at least [Rf4+c8]
  (0xA277-0xA28A). Y 410 at 0 falls to 0 at 4096 (4 s): a kick that fades.
- **0xE956** (ret 0xA480): input R3c = word 0x0366 - R40, floored at 0 (0xA449-0xA452). 0x0366
  is stored from Raa at 0x9FBE on every pass except at closed throttle (Rd6.7), where it follows
  RPM down and takes a rise only under the type-byte tests (0x9F92-0x9FBE). So the input is RPM
  above the idle target, x 4.
- **0xDA1E** (ret 0x7C91): input word 0x0118. The A/D scan stores channel results through table
  0x5422 (channel, address): its first entry `00 18 01` sends channel 0 to 0x0118 (store at
  0x5419, the 10-bit result left-justified). Single-stepping from reset shows the 0x5419 store
  and the RAM test at 0x5117-0x5127 as its only writers. 32768 in every run is the bench's 512
  counts on channel 0. Which sensor drives channel 0 is a vehicle fact.
