# RUTH (EEC-V group ATAFF) engine scout: static trace

Image: research/09-calibrations/ATAFF/roms/RUTH.bin (8065, banks [0,1,8,9]; code 0/8/9, calibration bank 1).
Data bank: 8:213B `ldb R11,11` sets data bank 1, so unprefixed indexed reads hit bank 1 (FACT).
Calibration pointers: 8:F062-F079 copies 8 words from 8:2062 into RF0-RFE (FACT):
Rf0=2060 Rf2=2348 Rf4=25C8 Rf6=36DE Rf8=3EE4 Rfa=4824 Rfc=4F56 Rfe=63F4 (all bank 1).
Method: eec-dis linear sweeps of each bank (lin0/1/8/9.txt in this folder) plus direct byte reads
(py/rom.py). Linear sweeps can desync after inline-argument calls, so any "absent" claim below is
INFERENCE unless stated to come from a raw-byte scan. Nothing was run.

DTC names: each helper call site and its inline status-word argument are FACT (bytes). The code name is read from the table as
1:79DA + (arg - 0x900); that mapping is INFERENCE, anchored by P1260/U1451 inside the PATS code (0:48AC-0:494D) and by P0712/P0713 as the
low/high pair on one value (8:C7AB-8:C7C4). Branch sense used throughout: `cmp x,n; jc` jumps when x >= n (checked at 0:3B51, 0:3095, 0:39EB).

## 1. Cylinder count and firing

| Finding | Value | Label | Addresses |
|---|---|---|---|
| Cylinder count byte, used as the modulo of the firing-order index | 06 | FACT | cal 1:4834 = [Rfa+10]; read at 0:39A6, wrap at 0:39E4-39F0; also bounds loops at 0:3B5A, 0:3F62, 0:2861, 9:2129, 8:5E3F (20 read sites) |
| Firing-order table, 8 slots | 01 04 02 05 03 06 (01 01 pad) | FACT (bytes, read at 0:39FB as [Rf4+5E8+i]) | 1:2BB0-2BB7 |
| Second copy of the firing order | 01 04 02 05 03 06 | FACT | 1:2C3D ([Rf4+675], read at 0:3BD4, 9:3430) |
| Per-cylinder group byte, cylinders 1-6 | 00 00 00 02 02 02 | FACT (bytes; tested with jnb B1 at 0:3A94-3A9C) | 1:2BBF-2BC4 ([Rf4+5F6+cyl]); copy 1:2C35-2C3A ([Rf4+66C+cyl]) |
| Number of groups (loop bound at 0:3B51) | 02 | FACT | 1:3717 = [Rf6+39] |
| Meaning of the two groups: cylinders 1-3 and 4-6 on two banks | — | INFERENCE: Ford V6 numbering puts 1-3 on one bank and 4-6 on the other; the firing order alternates banks |
| Second cylinder-count byte, selects the 6-cylinder rpm numerator | 06 | FACT | 1:3716 = [Rf6+38]; 8:4C38-8:4C5A (cmp 4 / 6 / 8) |
| Third cylinder selector (cylinders x 0x20) | 00C0 | FACT | 1:482A = [Rfa+6]; 9:24B3-24D6 and 0:4097-40BF (0x80 = 4, 0xC0 = 6, else 8) |
| Per-cylinder-count scale table indexed by [Rf6+38] | n=4: 2AAB, n=6: 4000, n=8: 5555 (n/24) | FACT (bytes) | 1:7EAC + n, read at 0:30DF-30E3 `ml3w R48,R67,[R48+7eac]` |
| Injector HSO channel = cylinder - 1 | HSO0-5 | FACT (code path) | 0:39F7-39FB lookup, 0:3AF4 `decw Rb2`, on command 0:3D0B `ad3b Rd,Rb2,20`, off command 0:3D3A `ldb Rd,Rb2` in slot Rb4+0x40 = 2n; PATS cut path 0:3B14 |
| HSO interrupt mask #1 (code immediate) | 0x023F = HSO0-5 and HSO9 | FACT | 8:2482 `ldw R12,23f` (CDAN4 and CCAQA write 0x02FF, eight channels) |
| Clock select byte (NOT a cylinder count here) | 02 | FACT (bytes) / INFERENCE (meaning) | 1:25CC = [Rf4+4]; 8:2426-2451 picks table 1:857E (2), 1:85DA (4), 1:8636 (6). RZASA tests the same byte against 6 and 8 and the v2 notes read it as a cylinder byte; in RUTH the three tables scale 18 : 21 : 24 (first words 5B8D / 6ACF / 7A12, tick words 00BB / 00DA / 00FA), so it selects the crystal-rate table: 18 MHz |

Speed units. 8:4C38-8:4C88 sets R77 = K / R67 (R67 = PIP period, written at 0:290F), with K picked by
[Rf6+38]: 4 -> [Ree+C] = 0x015752A0 (22.5 M), 6 -> [Ree+10] = 0x00E4E1C0 (15 M), 8 -> [Ree+14] = 0x00ABA950
(11.25 M) (FACT, bytes of the 18 MHz table 1:857E). With the 5.33 us tick of that table ([Ree+6] = 0x3000 =
0.1875 ticks per us) and three PIP edges per crank revolution, 15 M / period = rpm x 4. So R77 = rpm x 4
(INFERENCE; every cal word compared with R77 comes out round in rpm: 7000, 4500, 2500, 400 ...).

## 1b. Crank, cam and ignition inputs and outputs

| Finding | Value | Label | Addresses |
|---|---|---|---|
| HSI mask | 0xC1 = HSI0, HSI6, HSI7 (bit 1 only if 1:3F04 [Rf8+20] != 0; it is 00) | FACT | 8:2458-246E; cal 1:3F04 = 00, 1:4D32 ([Rfa+50E]) = 00 |
| HSI0 handler: period between edges into R67/Rce, edge time into [Rea+8C]; counter Rcc +1 per edge (0:2A22 scall 2840), wrapping at [Rfa+10] = 6 | — | FACT | 0:28D5-0:2A24, 0:2840-0:2878 |
| HSI0 is PIP: one edge per cylinder event, six per cycle, three per crank revolution | — | INFERENCE (from the wrap at 6 and the rpm numerator) | as above |
| HSI6 handler: on one level expects Rcc = 6 (sync), on the other sets Rcc = 6/2 = 3; writes 0x0C84/0x0C85 | — | FACT | 0:27E5-0:283F |
| HSI6 is a cam-identification (CID) signal, one level per crank revolution | — | INFERENCE | as above |
| HSI7 handler: time between edges into [Rea+AE], edge count [Rea+A0], flag R7E bit 3; the flag is checked against [Rfe+471] (02) x 6 / 2 at 0:2BAC-0:2BCA | — | FACT | 0:2879-0:289F, 0:2BAC |
| HSI7 is an ignition-module feedback (IDM-type) input | — | INFERENCE |  |
| Spark output: one HSO8 pulse per event, set 0x28 (slot 0x11) and cleared 0x08 (slot 0x13). Width R52 = R4C x [Ree+6], R4C = 0x604 + ([Re2+9E] x 0xF999 >> 8), clipped 0x044 (0x104 when R6C bit 6) to 0x704; 0x504 instead when R5F bit 2 (the underspeed flag, set below 1:2AF4, trace-2.md) is set. Then, with the block switch 1:3EF0 = 01 (0:30B7): when R5F bit 7 (the crank flag, set below 1:4838 = 0x04B0, trace-1.md) is set, or R6C bit 6 is clear and R77 < 1:3EEC = 0x0898, the word is cleared, R6C bit 6 set and 0x800 added, so it is exactly 0x0800; while R6C bit 6 is set and R77 < 1:3EEE = 0x1388, 0x800 is added to the word (0x504 gives 0x0D04); otherwise R6C bit 6 is cleared (0:30D1) and the word goes out as computed. So R6C bit 6 is a hysteresis: set below 0x0898, cleared at 0x1388 (550 and 1250 rpm, INFERENCE from R77 = rpm x 4) | — | FACT (constants and path) | 0:3079-0:30DB, 0:3118-0:31C0 |
| That pulse is an EDIS-style spark-angle word: 1540 us - 6.4 us per count (25.6 us per degree at 1/4-degree counts), 0x504 (10 degrees on that coding) when underspeed, and 0x800 (2048 us) added or set alone at low rpm by the block above. What the receiver does with the 0x0800 words is not traced yet | — | INFERENCE (strong): it is the EDIS SAW coding; no per-coil HSO, LSO or expander coil-driver code was found. Whether the EDIS function is a separate module or on the PCM board: UNKNOWN (hardware) | as above |
| Coil count | three coils (EDIS-6 wasted spark) for six cylinders would be usual | UNKNOWN (hardware): the coils are driven by the ignition module, so the ROM cannot show them; it shows only the six-cylinder PIP/SAW scheme. No code site sets P0351-P0356 or P1351 through the two DTC helpers (dtc-sites-all.txt), though the table lists them |
| HSO9 pulse (0x29/0x09, T form 0x89) | disabled: routine 0:2C73 runs only when 1:3F04 [Rf8+20] != 0 (00) | FACT | 0:2C38-0:2C3E, 0:2CC7, 0:2D31, 0:2D57 |
| HSO6 pulse (0x26 then 0x06) from the tick, width [Ree+4] >> 3, every 10th pass when [Rd4+4B] bit 0 | channel free because there are only six injectors | FACT (path); purpose INFERENCE (a periodic output, not an injector) | 0:2296-0:22B1 |
| Knock sensors | one: the only knock DTC sites are P0325 (8:E3D0) and P0326 (8:E3D9); the DTC table holds no P0330-P0334 | FACT (sites and table bytes 1:7A4A, 1:7AEC) / INFERENCE (count) | 8:E3D0, 8:E3D9 |

## 2. Air metering and emissions

| Finding | Value | Label | Addresses |
|---|---|---|---|
| Air metering | MAF | INFERENCE (strong): MAF DTCs P0102/P0103 (1:79E4/79E6) and P1100/P1101 are in the table, P1101 is set at 0:6938 and 8:322A; no MAP code (P0105-P0108) is in the table; air per cylinder is formed as flow / (rpm x [Rf6+38]) at 9:8B0B-9:8B1D | FACT for the bytes and sites |
| A/D path | analogue inputs go through an external converter on LSSO A/B/C (0x15/0x17/0x19), since [Rf4+1B6] (1:277E) = 00 selects that branch at 0:2ECB; a fast two-slot scan alternates channels 02 and 03 (1:7C88) into a 16-entry history at 0x10A8 / 0x10C8 | FACT | 0:2EC1-0:2F51 |
| Full A/D channel map (ECT, ACT, TP, MAF, HEGO) | — | not traced (leads: 0:2EC1 fast scan; 9:32D3, 9:5014, 9:5554 LSSO A sequences) |
| HEGO count | two, one upstream per bank. Upstream tests run for both banks (P1131/P1132 and P1151/P1152 at 0:5F5E-0:5FAC; bank 2 gated by the group count 1:3717 = 02 at 0:5D42-0:5D57 and 0:5E08-0:5E12, so this repeats the group byte). The downstream lack-of-switch tests P1137/P1138 and P1157/P1158 (verdict 0:5FBA-0:601D, bits of 0x15AE) always take their clear path: cal byte 1:273A = 00 sets their pass bits in states 5 and 6 (0:5D5A-0:5D89, 0:5E3D-0:5E72) on every pass | FACT (paths and bytes) / INFERENCE (no downstream sensor fitted, as the manual's one HO2S per bank; the value meanings of 1:273A, 0 none, 1 or 2 sensors, 3 another mode, come from about 25 compare sites) |
| Catalyst monitors | P0420 (bank 1) at 0:94E8 and P0430 (bank 2) at 0:9500; their enable (R89 bit 0 at 0:94DF, set at 8:769C; 1:273A compares at 0:951E and 0:95BB) is not traced yet | FACT (sites) |
| Idle air control | P0505 set at 0:6A4B | FACT (site) |
| EGR | P0400 at 0:7E36 | FACT (site); hardware fitted: INFERENCE |
| Canister purge | P0443 at 9:82B1 | FACT (site) |
| Duty-cycle outputs on the 0x0F40 companion | four channels have periods at 8:E048: ch0 07CF, ch2 0682, ch4 0D04, ch6 1A0A; ch4 is fed from 0x1212 (9:8B70-9:8BAC), ch6 from 0x1374 (8:CAE2-8:CAE9) | FACT; what each drives: not traced |

## 3. Engine-specific features

| Finding | Value | Label | Addresses |
|---|---|---|---|
| Fuel cut rev limit | 7000 rpm: [Rfe+5C] / [Rfe+5E] = 0x1B58 (1:6450, 1:6452), turned into a PIP period (6-cylinder numerator / rpm / 4) at 9:24B3-9:24F6 into 0x07FC; injectors are cut at 0:3AD0-0:3AF1 when the PIP period is below it | FACT (bytes and path) / INFERENCE (unit: rpm) |
| Other rpm thresholds round in rpm x 4 | 1:3EF6 = 7000, 1:673C = 4500, 1:2626 = 4000 ... (full list in r77.py output) | FACT |
| IMRC | an IMRC monitor exists (P1512, P1513, P1516-P1520, P1537, P1538 at 8:EC77-8:EFE0); it runs unless R60 bit 1 (a test mode, 8:73BA-8:73CB); it reads one runner input, since the second input is used only when [Rf2+25] (1:236D) != 0, and it is 00 | FACT (code and bytes) / INFERENCE (the hardware is fitted) |
| IMRC switch rpm | not found | not traced (lead: the input routines 8:ED77-8:ED98 and their callers) |
| Spark present (not a diesel) | spark-angle output on HSO8, 0:3118-0:31C0 | FACT; a 1.8 TD would not use this module at all |
| Idle rpm targets | — | not traced |
| Injector flow, displacement scaling | — | not traced (lead: air charge per cylinder is formed at 9:8B0F-9:8B1D as flow / (rpm x [Rf6+38])) |
| Crystal | 18 MHz table selected | INFERENCE: [Rf4+4] = 02 picks 1:857E, whose words are 0.75 of the 24 MHz table's (tick 187 vs 250) |

## 4. Gearbox

| Finding | Value | Label | Addresses |
|---|---|---|---|
| Transmission-type selector | 1:36F4 [Rf6+16] = 02 | FACT (byte) |  |
| Split at 3: TR-sensor self-test P1705 is set only when the selector is 3 or more | 02 skips it | FACT (path) | 0:690A-0:6913 (`cmpb R34,3; jnc 691c`) |
| Split at 4: the gear used by the 0x074D logic is the shift-logic gear byte [Re2+4B] only when the selector is 4 or more; below 4 it is digital input 0x074A bit 0 | 02 takes the digital-input branch | FACT (path) | 9:7ECB-9:7EE7 |
| Split at 4: the clutch-pedal test P0704 is eligible only below 4 | 02 is eligible; the test is still off because [Rf6+61] (1:373F) = 00 | FACT (path, bytes) | 9:65BA-9:65EC |
| Park/neutral switch test P1709 only when the selector equals 3 | not run | FACT | 8:4992-8:499B |
| Automatic monitors off | gear-ratio tests P0731-P0734 need [Rfe+1F2] (1:65E6) != 0: it is 00 (9:5D7E); routine 8:C4DA needs [Rfe+215] (1:6609) != 0: it is 00 | FACT |  |
| Automatic code is still present | P0731-P0734, P0741, P0750/P0755 (8:A16B, 8:A1D1), EPC P1746/P1747, TFT P0712/P0713/P1711, TR P0705-P0708; gear-to-solenoid tables 1:2102 and 1:2132 are populated | FACT (sites, bytes); shared family code, so it does not show the gearbox fitted |
| Gear-shaped breakpoints | x axes 200/190, 120, 80, 57, 42 in several (x, y) tables at 1:7870-1:7950; the five-point set 190/120/80/57/42 (1:78D6, byte pairs) is in the ratio of the MTX-75 five-speed gears 3.42/2.14/1.45/1.03/0.77 | FACT (bytes) / INFERENCE (weak: that these are per-gear N/V points; the ratios are general knowledge) |
| Verdict | manual (five-speed MTX-75 likely) | INFERENCE, moderate: on all three selector splits 02 falls on the side without the TR sensor and without the shift-logic gear, and every automatic monitor whose enable was read is 00. Not FACT, because the selector's meaning comes from its uses, not a label, and the vehicle-speed input route was not traced |

## 5. Comparison with the other 8065 groups

- CDAN4's V6 builds have cylinder count 6 and firing order 1,4,2,5,3,6 (v2-groundwork CDAN4.md, CDAN4-75), and CCAQA A4X2 (3.8 V6) has a 6 at 1:30AF and
  HSO0-5 injectors. RUTH has the same firing order and six injector channels.
- RUTH's I/O shape matches CDAN4: HSI mask 0xC1, a single spark pulse on HSO8 in slots 0x11/0x13, no per-coil HSO (CDAN4.md section HSO; open question 6
  there asks whether HSO8 drives an external module). RUTH's SAW constants (0x604 = 1540 us base, 25.6 us per degree, +0x800 = 2048 us) match the EDIS SAW coding, whose nominal base is 1536 us (general knowledge); whether the receiver is a
  separate module is a hardware fact (UNKNOWN).
- RZASA tests the same byte [Rf4+4] against 6 and 8; the v2 notes read it as RZASA's cylinder byte. In RUTH it is compared with 2, 4 and 6 and selects
  clock-rate tables, so it is not a cylinder count here (CONFLICT with reading that byte the same way across families).
- The code banks match no other image (census), so these are layout parallels, not shared bytes.

## 6. Verdict on "Mondeo 2.5 V6"

**Supported** for "six-cylinder V engine with Ford V6 numbering": three separate cylinder selectors = 6 (1:4834, 1:3716, 1:482A), firing order
1-4-2-5-3-6 twice in calibration (1:2BB0, 1:2C3D), the 0x023F HSO mask in code (8:2482: six injector interrupts), per-bank grouping 1-3 / 4-6 (1:2BBF), the
6-cylinder rpm numerator, and upstream HEGO tests for both banks (live through the group count 1:3717 = 02, so not separate evidence; the catalyst monitors' enable is not traced yet). The Mondeo Mk2 Zetec 1.8/2.0 are four-cylinder (firing 1-3-4-2) and the 1.8 TD has no
spark: all three are contradicted. The only six in the Mondeo Mk2 range was the Duratec 25 2.5 V6 (general knowledge), so the hypothesis holds.

Evidence against, or limits: every six-cylinder fact except the 0x023F mask is calibration read by generic 4/6/8 code, so the code alone would also
serve a four or an eight; "2.5 litres" is not read from the ROM (no displacement constant was traced), so the capacity is INFERENCE from the range; the
97BB-12A650 prefix also covers four-cylinder modules. Gearbox: manual, INFERENCE (section 4). Ignition: EDIS-style signals (SAW on HSO8, PIP on HSI0,
IDM-type HSI7, CID on HSI6), INFERENCE strong; whether the EDIS function is a separate module, and the coil count, are UNKNOWN (hardware).

Not traced in this pass (ROM-decidable, leads given above): the A/D channel map, idle rpm targets, injector flow and displacement scaling,
the IMRC switch rpm, and what the four duty-cycle channels drive.

Work files: lin0/1/8/9.txt (sweeps), dtc-sites.txt and dtc-sites-all.txt (DTC helper call sites: inline arg = status word, code = word at
1:79DA + (arg - 0x900)), py/*.py (scanners).
