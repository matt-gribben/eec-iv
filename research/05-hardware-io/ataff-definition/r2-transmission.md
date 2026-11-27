# RUTH (ATAFF): the transmission block, gated and named (R2, group D)

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at 8fcb448. Labels: **FACT** = code
bytes or a run; **INFERENCE** = reasoned, with what would confirm it; **UNKNOWN** = hardware the code
cannot show, bounded by the code. Addresses are `bank:addr`; RAM is written `0x....`. Image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration in bank 1 (Rf6 = 1:36DE, Rfc = 1:4F56,
Rfe = 1:63F4, Rf4 = 1:25C8, Rfa = 1:4824, Rf2 = 1:2348).

Tools (all in `tools/probes/`, nothing poked or held, the module's memory never written):

- `probe_ruth_r2d.rs`: the five R1 segments of `emulator/tests/ruth.rs`
  (`ruth_lookups_over_its_range_match_their_declarations`) with every executed `bank:pc` counted, the
  writers of chosen RAM bytes, and the range of chosen bytes per segment. Runs **P1** (coverage: 16876
  addresses, 3426 passes of task 81 in 238.7 s), **P2** (writers), **P3** (ranges, plus a sixth
  segment: a drive through five gears at 60-80 % throttle).
- `sdis.py`: `eec-dis` listings that step over inline arguments and carry P1's counts.
- `frontier.py`: the branches P1 always took one way. `xref.py`: every instruction that names a RAM
  byte (a one-byte offset is signed: `[Rde+ad]` is 0x102D, `[Re8+8e]` is 0x150E). `outflow.py`: what
  a block of code writes that executed code outside it reads.
- `tools/r2d_apply.py`: the ledger edits of this note (209 entries), with the UI copy lint's rules
  for names and `used_when`.

Reading aid: `cmpb x,n; jc` jumps when x >= n; `ldb R34,3; cmpb R34,[m]; jnc` jumps when [m] > 3.

## Summary

1. **The transmission block is switched by 1:36F3, not by 1:36F4.** `[Rf6+15]` = **1:36F3 = 00**
   is the byte the transmission code tests (13 readers; 12 with 3 or 4 as the limit, one for 0). Below 4
   the module does not read the fluid-temperature sensor (8:CA73), does not decode the range sensor or
   update the selector code (8:48B1), leaves the solenoid routine before it drives anything (8:9F5B),
   and skips the pressure output stage (8:ABF9) and the second duty output (0:A63D). All FACT, code
   and run (section 1). The README's byte, `[Rf6+16]` = 1:36F4 = 02, is a second byte with the same
   enumeration; it chooses how the **in-gear state** is made (section 6).
2. **Task 81 still runs on every pass, on frozen inputs.** The selector code 0x06FD keeps its
   power-up value 0x0E (park), so the desired and commanded gear stay at code 2 (first), no shift or
   engagement event ever happens, the fluid temperature 0x12B0 stays at its power-up value 0x01E0,
   and the scaled vehicle speed 0x102D stays 0 because its scale 0x12A0 is never written
   (1:52F4 = 00). FACT (P1-P3, section 1).
3. **Of the 209 entries, 168 are not reached and 41 are.** 167 of the 168 are behind a gate that
   this calibration closes for good (section 3): 12 behind a direct test of 1:36F3, 2 behind the
   fluid-temperature read it skips, 145 behind the frozen selector and gear, 4 behind the released
   converter clutch, 4 behind two other switches. One (1:7960, task 39) is manual-gearbox code the
   runs missed (section 5). The 41 that run: 37 in task 81, whose results nothing outside the gated
   code reads, and 4 that the partition put here but are not transmission code (1:391A and tables
   1:47B0, 1:47CE, 1:47EC).
4. **What task 81 does on this car:** it keeps the engine-speed and speed-ratio words the torque
   model reads, publishes one torque ceiling (0x0766 = 14943, from the first-gear byte 1:5F7B and the
   stall torque ratio; it never bound in the runs), keeps the gear and selector bytes at "first" and
   "park" for their readers, and computes a pressure command, shift points and a learned torque
   ratio that no executed code uses (section 2, section 4). It drives no output.
5. **Gearbox verdict: the manual INFERENCE is strengthened, to strong** (section 6). An automatic
   Mondeo V6 needs the PCM to run its gearbox; with 1:36F3 = 00 this module cannot. The manual-only
   branches run (in-gear state from engine behaviour and a switch input, task 39's out-of-gear window).
   That it is an MTX-75 stays INFERENCE (moderate): the five ratio points of task 39.
6. **Two corrections to earlier notes.** (a) The gear byte 0x12CB has a direct writer, 8:9B2C
   (trace-2 found none). (b) Task 39's functions 1:7960/7988/79B0 run when 1:36F4 is 3 or below, the
   manual side, not above 3 as trace-2 section 7 read the compare (section 5).

## 1. The switches and the state they fix

### 1.1 Three calibration bytes (FACT)

| Byte | Value | Readers | What it switches |
|---|---|---|---|
| 1:36F3 `[Rf6+15]` | 00 | 0:443A, 0:A63D, 8:3891, 8:400C, 8:4129, 8:48B1, 8:4931, 8:4986, 8:9F5B, 8:ABF9, 8:B99E, 8:CA73, 8:CA81 (limits 3 or 4; 8:3891 tests for 0) | Transmission control fitted: 4 or more. Below 4 the routines in the next table are skipped |
| 1:36F4 `[Rf6+16]` | 02 | 21 sites (0:690A, 0:7E83, 0:7EC8, 0:8247, 0:8312, 0:8343, 0:837D, 8:4992, 8:6761, 8:67C4, 8:69A7, 8:6AB7, 8:7297, 9:65C0, 9:6602, 9:70A9, 9:73CB, 9:7525, 9:75E7, 9:78AC, 9:7ECB) | How the in-gear state is made and which idle and driveability branches apply (section 6) |
| 1:52F4 `[Rfc+39E]` | 00 | 8:CA12, 8:CA37, 8:CA47, 8:CA61 | A block of four routine groups (8:C8EC, 8:BB26, 9:5F8A, 8:CAED, 9:5CAB; 8:C30B; 8:C6DA, 8:C4DA, 8:BC48, 8:BF57, 9:5D3B; 8:C3AD, 8:C64B, 8:C91E). Off |

What 1:36F3 below 4 skips (each line FACT, listing and P1: the skipped side has count 0 in 3426 passes):

| Test | Skipped | Consequence |
|---|---|---|
| 8:CA73-8:CA7A (task 82) | 8:C71B: thermistor 1:20C6 of A/D word 0x0364, the P0712/P0713 routine 8:C72D, the filter 8:C886 | Fluid temperature 0x12B0 keeps 0x01E0 and its start sum 0x1280 and count 0x14D4 stay 0 |
| 8:48B1-8:48B8 (8:48A0, task 81) | 8:49AD (A/D word 0x0368 against six windows at 1:5220, code from 1:7BD5 to 0x12D4) and 8:4B07 (the selector code) | Selector code 0x06FD is never written: its only writers are 8:4B86 and 8:4BDA, both in 8:4B07 |
| 8:9F5B-8:9F62 (8:9F51, task 81) | 8:9F9C-8:A12E: the pattern tables 1:2102 / 1:2132 (8:A07E), the solenoid bits R9D bit 0 and bit 1 (8:A0FF-8:A11E), the monitors 8:A132 / 8:A198, and 8:A1FE | No solenoid command is made |
| 8:ABF9-8:AC02 (end of 8:A499) | 8:AC03-8:AC65: output byte 0x12E1 and the write to device register **0x0F63** | The pressure output is never written |
| 0:A63D-0:A646 | 0:A648-0:A6B5: duty byte 0x12C8 and the write to device register **0x0F6F** | The second duty output is never written |
| 8:B99E-8:B9A7 (8:B99D, task 81) | 8:B9A9-8:BA22 (a switch input on Rc0 bit 1, fault word 0x0A4C) | - |
| 8:4129-8:4130 | 8:4132-8:413E | R55 bit 6 is always set |
| 8:4931, 8:400C, 8:CA81, 0:443A | 8:4A0D (range-sensor fault timers), 8:4015, 8:CA9E, 0:4443 | - |

INFERENCE: 0x0F63 is the line-pressure (EPC) output. Reason: the related strategy traced in
`boards/eec-v/fte1-transmission-v4r.md` section 1 writes its EPC byte to the same register, and
RUTH's byte is built the same way (torque x converter torque ratio, per gear, compensated by fluid
temperature, 8:AA15-8:AC65). Confirm by the board's device at 0x0F60-0x0F6F. What 0x0F6F drives is
UNKNOWN (hardware).

### 1.2 The frozen state (FACT, P2 and P3)

Power-up table **1:7CCD** (read at 8:2196-8:21B1: groups of page, count, then address-low and value
pairs) writes, among its 225 bytes (P1): 0x06FD = 0E, 0x12CA-0x12D1 = 02, 0x12D3 = 02, 0x12D4 = 0A,
0x12D5 = 08, 0x12B0 = 0x01E0, 0x14D0 = 0x01E0.

| RAM | Meaning | Value in every pass | Why |
|---|---|---|---|
| 0x06FD `[Rd6+7D]` | Selector code (02 manual 1, 04 manual 2, 06 drive, 08 overdrive, 0A neutral, 0C reverse, 0E park) | 0E | Writers behind 1:36F3 >= 4. Coding: INFERENCE from 8:48DA-8:48FA (0E and 0A give the park/neutral bit, 8 and below the forward bit, the rest reverse; 0C is tested as reverse at 8:4B2F) and the same codes in fte1-transmission-v4r.md |
| 0x14D8 `[Re6+58]` | Selector group: bit 4 forward, bit 5 park/neutral, bit 6 reverse (8:48D7-8:48FD) | 0x2020 | From 0x06FD |
| 0x150E `[Re8+8E]` | Selector one-hot (8:493C-8:4952 through 8:ADC1) | bit 7 | From 0x06FD |
| 0x12CF, 0x12CD, 0x12D3 | Desired gear code | 02 | 8:9679-8:96CB: no forward bit, so code 2 |
| 0x12CB `[Re2+4B]` | Commanded gear code (2 x gear) | 02 | 8:9B17-8:9B2C: one-hot bit 6 or 7 gives code 2. **Writer 8:9B2C** (P2: 3426 writes of 02) |
| R85 bit 6, R87 bit 2 | Gear changed this pass (8:9B4C); selector group changed (8:4904-8:4910) | 0 | No change ever |
| 0x12B0 | Fluid temperature | 0x01E0 | Never read from the sensor |
| 0x12A0 `[Re2+20]` | Scale of the transmission speed bytes | 0 | Copied from 0x06FA at 8:BFE6; that copy and both writers of 0x06FA (8:BF5F, 8:C17C) are inside 8:BF57, called only at 8:CA56 behind 1:52F4 = 00 |
| 0x102D `[Rde+AD]` | Scaled vehicle speed: high byte of 4 x vehicle speed 0x118E x 0x12A0 (0:ADCF-0:ADE7) | 00 | The scale is 0. P3: 00..00 in all six segments |
| 0x1294, 0x12AC | Turbine speed; speed ratio = turbine x 16384 / engine (8:93E5-8:93F2) | 0; 0 (0xFFFF with the engine stopped) | 8:9280-8:9292 zeroes the turbine words while the timer byte 0x1721 is 0xFF: 3421 of 3426 passes (the other 5 are the first passes, before the byte saturates: INFERENCE) |

## 2. Task 81 on this calibration, routine by routine

Task 81 (8:914E) calls 22 routines in a fixed order with no test at its head (FACT). On RUTH:

| Routine | Does (FACT, P1) | Lookups of this group |
|---|---|---|
| 8:B99D | Skips its body (1:36F3), calls 8:C2AD | - |
| 8:48A0 | Copies the selector code, makes 0x14D8 and 0x150E; skips the range decode | - |
| 9:5FDD | Net drive term 0x1692, acceleration index 0x1693, the two upshift-inhibit bits of 0x15C6 | 1:6F38, 6EC4, 6F10, t 6F5C, t 6FC0 run |
| 9:60D9 | The six shift speed points 0x1694-0x1696, 0x169A-0x169C and six engine-speed limits 0x1684-0x168E | 23 run, 2 off (1:57DE, 57F2) |
| 9:6344 | TP filter and TP rate 0x13DC; throttle-rate factor 0x12DA / 0x12DB (0 here) | t 62B0, t 62F0 off |
| 8:4189 | Learned torque ratio 0x1055 (kept in 0x089C) and correction 0x1054 | t 55AA, 1:559E run |
| 0:AD80 | TP filters, 0x102D, speed filters, the R85 / R67 throttle bits, calls 8:943F (torque ratio, 0x07C1, **0x0766**), start-temperature flags | 1:552E, 54FE off |
| 8:9634 | Desired gear: code 2 | 1:53DE off |
| 8:94DF | R5D bit 0 cleared | - |
| 8:9A52 | Commanded gear: code 2 (through the tester helper 0:43CB) | 1:53F6 and the 8:9CEB set off |
| 8:9516 | Four ratio limits, computed and dropped | 1:7150, 7168, 7174, 715C run |
| 8:9EA0 | Clears the shift flags R85 bits 4, 5, 7 | - |
| 0:B279 | Predicted speed byte 0x102E (0), anticipated engine speed 0x1292 | 1:560E runs |
| 8:9F17 | Clears R69 bit 3 | - |
| 8:9F51 | Leaves at 8:9F9A (1:36F3) | the 8:A1FE set off |
| 0:A18A | Engagement mode and flags; no engagement event | t 7788, t 77A0 off |
| 8:A499 | Pressure command from 1:5CA0 (park/neutral branch), clamps, 0x12E4, filter to 0x10F4; 8:ABF9 returns | 1:5CA0 runs; 0:A2D1, 0:A11B, 8:AA15 / 8:A63F, 8:A531 and 8:AC03 sets off |
| 8:ADE2 | Converter clutch: request R62 bit 3 cleared (gear code below 4), word 0x1242 held at its released value 1:51CC | the 8:AEA2 set and 1:587E set off |
| 0:A8D4, 0:A92F | No event (R87 bit 2, R85 bit 6 clear) | the shift-event sets off |
| 8:B97E | Cold-fluid flag R6D bit 0 (never set: constants) | 1:5C3C runs |
| 8:BAA1 | R56 bit 4 from 1:2624 and R56 bit 5 | - |

### 2.1 What leaves the block (`outflow.py`, P1)

RAM that executed code inside task 81's routines writes and executed code outside reads:

| RAM | Reader | Effect on this car |
|---|---|---|
| **0x0766** (8:94D8) | 9:2A89, one of the torque model's ceilings | = (byte 1:5F7A + gear code / 2) x 2^21 / torque ratio. Gear code 2 gives 1:5F7B = 0xFB; the ratio is the stall value 0x899A of 1:5CB0 (speed ratio 0), so 0x0766 = 0x3A5F = 14943. 9:2A90 (the ceiling taken) never ran in P1 |
| 0x12CB, 0x12CC, 0x12CF | 8:6803-8:680B (idle air), 9:28F8, 9:7F76 | Always code 2. 9:28FC and 9:7F7A test for code 6 and never match |
| 0x150E | 9:65FE (the in-gear logic) | Used only for 1:36F4 of 6 or more (9:6662) |
| 0x15C6 bits 2, 3 | 8:980D only (not executed); other bits of the byte have other writers | None |
| 0x1296, 0x12BE | 8:6678 (idle air), 9:3546 | Filtered speed term (0 here: scale 0) and the TP rate of 0:ADB6 |
| 0x1282, 0x1298 | 9:667F, 9:668D (the in-gear logic) | Turbine-derived words, 0 here |
| 0x13D4, 0x13D8 | 8:4D2E, 0:2997 | PIP period filters of 8:91A1 |
| 0x13CA | 0:82ED, 0:8414, 0:849A, 8:679B, 9:30E7, 9:73F8 | Bit 5 set at 8:B0DD while 0x1242 is negative (the released value 0xFFE0 is) |
| Flag bits in R54-R93, Rac-Rb0, Rc3 | many | Not followed bit by bit (Still open) |

No output register is written by the block on this calibration (FACT: 8:AC65, 0:A6B5 and
8:A0FF-8:A11E have count 0; the converter-clutch word 0x1242 stays at 1:51CC).

## 3. Lookup sites that are gated off (167 entries)

Every row is FACT (listing, and count 0 at the site in P1 with the gate's other side at 3426). The
ledger note of each entry carries its gate.

| Gate | Sites (routine) | Entries |
|---|---|---|
| **1:36F3 > 3 at 8:ABF9**: pressure output stage | 8:AC26, 8:AC3E, 8:AC48 | 3: 1:5CF8, 5CE0, 4AF4 |
| **1:36F3 > 3 at 8:9F5B**: solenoid routine, which alone calls 8:A1FE | 8:A2A5, A2BD, A304, A31C, A393, A3AF, A3D0, A3EC | 8: 1:5FA1, 5FB1, 60C1, 60D1, t 5FC1, 6001, 6041, 6081 |
| **1:36F3 > 3 at 0:A63D** (and its caller 8:A40A inside 8:A1FE) | 0:A667 | 1: 1:5E88 |
| **Start-sample count 0x14D4 >= 8** (0:AEEB, 0:AF18); the count rises only in 8:C886, behind 1:36F3 >= 4 | 0:AEED, 0:AF1D | 2: 1:552E, 54FE |
| **Selector out of park and neutral** (8:A49E: bit 5 of 0x14D8) | 0:A2D1 (0:A35B-0:A4F3), 0:A11B (0:A13D), 8:AA15 -> 8:AB84 -> 8:A63F (8:A640-8:A910) | 80: the engagement set 1:5C90 and 1:5D38-5F28 (16 together), 1:5C54 (3), and the 8:A63F set 1:5A96, 5F44 (3), 6182 (7), 743C (7), 74D6 (7), 7570 (7), 7618, 7628, 7638 (7), 76E0 (3), 7710 (7), 7764 (3), t 7180 (7) |
| **A gear change** (0:A934: R85 bit 6, set at 8:9B4C) | 0:A9D1, 0:AA4C, 0:AAE5, 0:AB4D | 22: 1:548E, 54AA, 54C6, 54E2, 543E, 544E, t 2A20, 1:531E (3), 534E (3), t 2A60 (3), 1:535E members 537E-53BE (3), 1:53FE members 540E-542E (3) |
| **Drive range and a pending gear change** (8:9AE0-8:9B02) | 8:9C1A (8:9CBC), 8:9CEB (8:9D59-8:9E25) | 10: 1:53F6, 5686, 5626 (3), 60E2 (3), 6142, 6162 |
| **Manual range 1 or 2 from fourth gear** (8:967C-8:9693) | 8:969A | 1: 1:53DE |
| **Gear code 4 or more** (8:AEAB-8:AEB5) | 8:AF04, 8:AF2B through 8:AF6B | 24: 1:5806, 5842, 58FE, 593A, 5976, 59B2, 59EE, 5A2A (3 each) |
| **Desired gear differs from commanded, or shift in progress** (8:A528-8:A52E) | 8:A54B, 8:A569 | 6: 1:5AA2 (5), 5B92 |
| **Engagement event** (0:A1F0: R87 bit 2) | 0:A250 | 2: t 7788, t 77A0 |
| **Converter clutch not released** (0:B1FE-0:B207: 0x1242 differs from 1:51CC) | 0:B177 | 4: 1:587E (4) |
| **1:51F4 nonzero** (8:4147 -> R59 bit 3 -> 9:60E1) | 9:60E4, 9:60F0 | 2: 1:57DE, 57F2 |
| **Scaled vehicle speed above 1:4FCD**, or 1:4FCC nonzero (9:636F-9:6382) | 9:63AF | 2: t 62B0, t 62F0 |

The selector and gear rows (145 entries: the six from "Selector out of park and neutral" to
"Engagement event") are closed by 1:36F3 at one remove: the selector code that
feeds them is written only behind 1:36F3 >= 4 (section 1.2). The converter-clutch row follows from
the gear code too (8:B617 sets R84 bit 4 on every pass; INFERENCE that this is the same cause: 8:B612
was not traced back to the request bit). The last two rows are separate switches: 1:51F4 = 00, and
the speed scale behind 1:52F4 = 00 with 1:4FCC = 00.

The trace-2 statement that "none of the lookup routines of this batch is gated" by the gearbox byte
was right for 1:36F4 and missed 1:36F3.

## 4. Lookup sites that run (41 entries)

| Site | Entries | Produces | Read by |
|---|---|---|---|
| 8:AA01 | 1:5CA0 | Pressure command, to 0x12E4 and 0x10F4 (P3: 0x00..0xB4 with throttle) | Only 8:AC2D and 0:A514, both off |
| 9:61A9-9:62B0 (2234 of 3426 passes: R7D bit 6 clear and 0x102A = 0) | 1:5716, 572A, 573E; 5752, 5766, 577A; 569E-5702 (6); 6200-6264 (6) | Upshift points 0x169A (1-2), 0x169B (2-3), 0x169C (3-4) and downshift points 0x1694 (2-1), 0x1695 (3-2), 0x1696 (4-3) | Only the desired-gear logic 8:981E-8:9879, behind 8:9660 (drive range) |
| 9:617D, 9:6192 (the other 1192 passes) | 1:57C2, 57AE | Engine-speed upshift limits 0x1684-0x1688 and downshift limits 0x168A-0x168E | Only 8:97E0-8:97FC and 8:988E-8:98AD, off |
| 9:6122-9:6150 | t 7024, 7088, 70EC | Adders 0x1697-0x1699 to the three upshift points | 9:61CA-9:622E (this routine) |
| 9:5FFC-9:6024 | 1:6F38, 6EC4, 6F10 | 0x1692 (no reader found) and the acceleration index 0x1693 | Row input of t 7024-70EC |
| 9:6093, 9:60BA | t 6F5C, 6FC0 | Bits 3 and 2 of 0x15C6: allow the 2-3 and the 3-4 upshift | Only 8:9818 and 8:982C, off |
| 8:41EC, 8:4297 (425 passes: sustained high throttle and engine speed) | t 55AA, 1:559E | Learned torque ratio 0x1055 (P3: up to 0xAC) and the correction 0x1054 (0x00..0x4D) | 9:62D1 and 9:630C (shift points only); 8:A640, off |
| 8:951F-8:953D | 1:7150, 7168, 7174, 715C | R26-R29, limits on the ratio byte 0x100F | Dropped: the compare needs a selector code of 8 or below (8:9569) |
| 0:B320 | 1:560E | Look-ahead time, into the predicted speed byte 0x102E | Only 8:9811, off |
| 8:B981 | 1:5C3C | R6D bit 0 (never set) | Only 8:9EC2, off |
| 9:2303 (routine 9:22E9), 0:8CB6-0:8CF4 (task 60) | 1:391A; t 47B0, 47CE, 47EC | Section 5 | Section 5 |

Upshift and downshift naming is FACT from the compare code: 8:981E-8:9842 set the desired gear to
8, 6 or 4 when the speed byte is above 0x169C, 0x169B or 0x169A, and 8:984E-8:9879 set it to 2, 4 or
6 when below 0x1694, 0x1695 or 0x1696. That the bytes are road speeds is INFERENCE (both sides are
0x118E-derived bytes scaled by 0x12A0).

On this calibration each of these is read on frozen axes: fluid temperature 0x01E0 and scaled
vehicle speed 0, so the functions of those two are looked up at one X only. The R1 cursor match of
their declarations therefore covers width and signs, not the range.

## 5. Entries outside task 81

- **1:7960** (task 39, 9:7603): manual-gearbox code, not reached by the runs. 9:75E4-9:75EB skips
  the block when 1:36F4 is above 3; RUTH's 02 does not skip it (FACT: 9:75ED executed 2319 times).
  It then needs the in-gear flag R73 bit 4 clear (9:75E1), bit 4 of 0x03AB clear, and bit 2 of 0x06D8
  set (engine speed more than 1:348C above the idle target, 9:7319-9:7339). Y is the length, in
  counts of the timer 0x175F (restarted at 9:667B when the in-gear flag changes), of a window after
  the car goes out of gear; inside it 9:7636-9:765F set Rc3 bit 4 and the byte 0x06D0. X is 0x079E, a
  filtered word of the routine at 9:2289-9:22C1 (which quantity: not followed here). **Why the runs
  missed it:** above 1:4838 rpm the in-gear flag follows A/D word 0x0368 against 1:5216
  (9:6652-9:6660), and the plant never took that input below the threshold, so a raised engine speed
  always read "in gear" (9:6660 never jumped in 1107 passes). The same sentence holds for 1:7988 and
  1:79B0 (not in this group).
- **1:391A**: an idle-air curve. 9:2303 runs at closed throttle (2852 passes); 8:69EC needs R69
  bit 4 (vehicle speed byte 0x1019 at or above 1:2399 + 1:239A, 8:6736-8:6745) and was not reached,
  because the vehicle speed word was zeroed on 3421 of 3427 passes (Still open 1).
- **t 47B0, 47CE, 47EC**: spark adders of task 60, weighted by 0x1654 / 0x1653 / 0x1654. The weights
  come from task 54 (8:E98F-8:EA6D) by the state byte 0x15C0, written at 8:ECDF inside the
  intake-runner monitor: INFERENCE that they follow the runner state. They run on every pass.

## 6. The gearbox

### 6.1 What 1:36F4 does (FACT, 9:65FD-9:667B)

The routine makes the in-gear flag **R73 bit 4** (cleared at 9:6670, set at 9:6678):

| 1:36F4 | Path |
|---|---|
| 0 | Never in gear (9:6609) |
| 1, 2 | Below 1:4838 rpm (or with 1:521E set and neither R7D bit 6 nor R7C bits 2, 3): from the engine's behaviour, byte 0x0286, word 0x0776 against 1:521C, load against 1:5218 / 1:521A (9:6629-9:6650). Otherwise the next line |
| up to 4 | A/D word 0x0368 against 1:5216: at or above it, in gear (9:6652-9:6660) |
| 6 and more | The selector one-hot 0x150E: park or neutral bit, not in gear (9:6662-9:666A) |

RUTH has 02: the state comes from the engine and from a switch voltage, never from a selector.
8:49B6 decodes the same A/D word as the range sensor when 1:36F3 is 4 or more: one input, a range
sensor on an automatic and a switch on a manual (INFERENCE for the switch: a clutch or neutral
switch; the pin is UNKNOWN, group C's channel map).

### 6.2 Evidence, and the verdict

| Evidence | Label | Weight |
|---|---|---|
| 1:36F3 = 00: no fluid-temperature read, no selector, no solenoid command, no pressure or second duty output (section 1.1) | FACT | New, strong. This ROM holds the whole automatic control (solenoids, pressure, converter clutch, fluid temperature, range decode), so in this family the engine module is the gearbox controller (INFERENCE; no source in the repository names a separate one for the Mondeo, and the workshop manual would confirm it). A calibration that switches all of it off is then not for an automatic car |
| 1:52F4 = 00: the speed-scale block is off, so every speed-indexed transmission lookup sits at 0 | FACT | New, supporting |
| 1:36F4 = 02 selects the in-gear logic with no selector (6.1); the manual-only task 39 block is enabled (section 5); the clutch test P0704 is eligible only below 4 (README) | FACT | As the README, now with the branch contents |
| The automatic monitors are off (1:65E6 = 00, 1:6609 = 00) | FACT | As the README |
| Task 39's five points 190/120/80/57/42 are on the axis 0x100F = engine speed / 2 / vehicle speed byte (9:6727-9:6739, 8:3D1E-8:3D30): an engine-speed to road-speed ratio, one point per gear | FACT (the axis), INFERENCE (five gears) | Supports a five-speed box; an automatic uses the commanded gear byte instead (9:7EDE) |
| The automatic code is present and task 81 runs | FACT | No weight: shared family code, and section 2 shows it drives nothing |

**Verdict: manual gearbox, INFERENCE (strong)**, raised from moderate. What would overturn it: a
second module that runs an automatic on this car, which no source names. **MTX-75 five-speed stays
INFERENCE (moderate)**; the five ratio points are the only ROM evidence for the unit and the README's
gear-set comparison stands as it was.

## Proposed new entries

For the ledger's owner to merge; none is in the ledger now. Names are INFERENCE. The gear codes'
scale (0.5: the code is 2 x gear) and the ratio's (1/128) are INFERENCE from the compares and the
arithmetic; the other RAM scales are raw counts.

```toml
[scalar.trans_control]
name      = "Transmission control fitted"
addr      = "1:0x36F3"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 0
label     = "FACT"
field_labels = { name = "INFERENCE" }
src       = "r2-transmission.md section 1.1: 13 readers, 12 with the limit 3 or 4 (8:48B1, 8:9F5B, 8:ABF9, 8:CA73, 0:A63D and others); below 4 the fluid-temperature read, the selector decode, the solenoid routine and both duty outputs are skipped"

[scalar.gearbox_type]
name      = "Gearbox type"
addr      = "1:0x36F4"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 2
label     = "FACT"
field_labels = { name = "INFERENCE" }
src       = "r2-transmission.md section 6.1 (9:65FD-9:667B: 0 never in gear, 1-2 in-gear state from the engine and a switch voltage, up to 4 the switch voltage, 6 and more the selector); 21 readers; ataff-definition/README.md Gearbox"

[scalar.trans_speed_block]
name      = "Transmission speed block enable"
addr      = "1:0x52F4"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 0
label     = "FACT"
field_labels = { name = "INFERENCE" }
src       = "r2-transmission.md section 1.1 (8:CA12, 8:CA37, 8:CA47, 8:CA61: zero skips four routine groups, among them 8:BF57, the only writer of the speed scale 0x12A0)"

[scalar.trans_torque_limit]
name      = "Transmission torque limit by gear"
addr      = "1:0x5F7A"
width     = "byte"
signed    = false
count     = 5
scale     = 1
unit      = ""
reference = [250, 251, 251, 252, 252]
label     = "FACT"
field_labels = { name = "INFERENCE", count = "INFERENCE" }
src       = "r2-transmission.md section 2.1 (8:9496-8:94D8: byte at 1:5F7A + gear code / 2, index 0 when R6D bit 1 is set, x 2^21 / torque ratio to 0x0766, a ceiling of the torque model at 9:2A89); count from gear codes 0-8, the next byte 1:5F7F is 0xFF"

[ram.selector_code]
name  = "Selector code"
addr  = "0x06FD"
width = "byte"
signed = false
scale = 1
unit  = ""
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 1.2: written only at 8:4B86 and 8:4BDA (behind 1:36F3 >= 4); power-up value 0x0E from table 1:7CCD; codes 02-0E INFERENCE from 8:48DA-8:48FA"

[ram.gear_commanded]
name  = "Commanded gear code"
addr  = "0x12CB"
width = "byte"
signed = false
scale = 0.5
unit  = "gear"
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 1.2: written at 8:9B2C (through the tester helper 0:43CB); 2 x gear (compared with 2, 4, 6, 8); 02 on every pass of the R1 segments"

[ram.gear_desired]
name  = "Desired gear code"
addr  = "0x12CF"
width = "byte"
signed = false
scale = 0.5
unit  = "gear"
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 1.2: written at 8:96CB (and by the shift steps 8:9C9D, 8:9CEB); compared with the commanded gear at 8:96D9 and 8:A528"

[ram.trans_fluid_temp]
name  = "Transmission fluid temperature"
addr  = "0x12B0"
width = "word"
signed = true
scale = 0.125
unit  = "°F"
label = "FACT"
field_labels = { name = "INFERENCE", scale = "INFERENCE", unit = "INFERENCE" }
src   = "r2-transmission.md section 1.1: filtered at 8:C8E6 from the thermistor curve 1:20C6 of A/D word 0x0364, only when 1:36F3 >= 4; otherwise the power-up value 0x01E0. Unit as trace-2.md section 0 (INFERENCE)"

[ram.trans_speed]
name  = "Scaled vehicle speed"
addr  = "0x102D"
width = "byte"
signed = false
scale = 1
unit  = ""
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 1.2: high byte of 4 x vehicle speed 0x118E x scale 0x12A0, 0xFF on overflow (0:ADCF-0:ADE7); 0 on this calibration (scale never written, 1:52F4 = 00)"

[ram.trans_torque_ceiling]
name  = "Transmission torque ceiling"
addr  = "0x0766"
width = "word"
signed = true
scale = 1
unit  = ""
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 2.1: written at 8:94D8, read at 9:2A89; 0x3A5F on every running pass of the R1 segments"

[ram.pressure_command]
name  = "Line pressure command"
addr  = "0x12E4"
width = "byte"
signed = false
scale = 1
unit  = ""
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md sections 1.1 and 4: written at 8:A617, filtered to 0x10F4 at 8:A636; the output stage 8:AC03-8:AC65 (device register 0x0F63) is behind 1:36F3 > 3"

[ram.learned_torque_ratio]
name  = "Learned torque ratio"
addr  = "0x1055"
width = "byte"
signed = false
scale = 0.0078125
unit  = ""
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 4: 8:41FB-8:4293, torque byte 0x12DF x 128 / the expected byte of table 1:55AA, rate-limited and filtered; kept in 0x089C"

[ram.in_gear]
name  = "In gear"
addr  = "0x0073"
bit   = 4
label = "FACT"
field_labels = { name = "INFERENCE" }
src   = "r2-transmission.md section 6.1: cleared at 9:6670, set at 9:6678, by the path 1:36F4 selects"
```

## Still open

1. **The vehicle-speed input barely reaches the code** (FACT, P1-P3): 8:3C31-8:3C55 zeroes the
   vehicle speed word 0x118E while byte 0x1743 is at or above 1:5248; it was written by the filter
   8:3CFC on 6 of 3427 passes, in the drive and in P3's five-gear drive alike, and the ratio byte
   0x100F read 0xFF throughout. So no run here exercised anything keyed on road speed (the second
   site of 1:391A, task 39's gear points, R69 bit 4). The input path is not this group's; it bounds
   what R1's drive segment proves.
2. **The switch input on A/D word 0x0368**: which pin, and that the plant should drive it for a
   manual car (clutch or neutral switch). Until it does, the in-gear flag reads "in gear" whenever
   the engine is above 1:4838 rpm, and 1:7960 / 7988 / 79B0 cannot be reached. Group C's channel map
   decides the pin; UNKNOWN from this trace.
3. **Device registers 0x0F63 and 0x0F6F**: the board's device and pins (UNKNOWN, hardware); and
   where R9D bits 0 and 1 (the solenoid commands) go, which was not followed because nothing reaches
   them here.
4. **Inside the gated routines** the names are as far as the call sites decide. Not followed
   further: what 8:AF6B compares the three converter-clutch curves with; the use of byte 0x12EF (no
   reader found by direct operand forms); the quantity in 0x079E; the acceleration words 0x1022 and
   0x1024 (named from their place in the vehicle-speed block, 8:3C69-8:3D64); the units of every Y
   (raw counts). An automatic calibration of this family would be needed to check any of them by
   run.
5. **Flag bits leaving task 81** (section 2.1, last row) were listed, not followed. The ones with
   executed readers outside the block: R56 bit 4 (8:BAA1), R85 bit 6 (8:6818), R87 bit 6 (9:6711),
   R80 bits (0:4BED, 8:7C63), R62 bits 0-1 are another routine's.
6. **1:36F3 values other than 0 and "4 or more"**: 8:3891 tests it for 0 only (the coolant fallback
   from fluid temperature). No reader separates 1, 2 and 3.
7. `used_when` exists only on tables in the ledger format, so the gate of each of the 181 function
   entries is in its note. The lines are plain words (the UI copy lint refuses addresses in
   `used_when` and in names); the addresses are in the notes and here.
