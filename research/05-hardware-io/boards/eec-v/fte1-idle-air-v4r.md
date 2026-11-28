# FTE1 (CDAN4-1ade4466): idle air control (V4-R, for the engine plant's idle)

Read-only research, 2026-11-27. Labels: FACT = code bytes or a run; INFERENCE = reasoned; UNKNOWN = not
found. Addresses are `bank:addr`. Tools: the prebuilt `emulator/target/release/eec-dis` and `eec-bench`
(nothing built, no source, ledger or test edited). Image `research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`.
Builds on `fte1-engine-profile.md` (base registers, DUCE, the 0x0C80 device), `fte1-transmission-v4r.md`
(device loop 1:66B5, TR codes, VSS) and `fte1-extra-inputs-v4r.md` (inline-argument calls, code setters).

Answer in one line: **the idle air valve is not a DUCE output.** Its duty is the word at RAM 0x0186,
sent as a byte (RAM 0x0069) to the 0x0C80 device as the word 0x0C82 with **2 in the odd byte**, under
select 0x0C8B = **0xDF**, RUTH's shape (`dev:0x0C82.2`) behind a select code the ledger does not list.
The ledger's `dco:0` placeholder reads 0 at all times, so the plant never saw the valve.

Reading aids (FACT, used throughout):
- Base registers (run, read of 0xD4-0xFF): Rd4 0x0280, Rd6 0x0380, Rd8 0x0480, Rda 0x0680, Rdc 0x0880,
  Rde 0x0980, Re0 0x0A80, Re2 0x1080, Re4 0x1180, Re6 0x1280, Re8 0x1380, Rea 0x1480, Rec 0x1580,
  Ree 0x1680, Rf0 0x2060, Rf2 0x22C4, Rf4 0x25A4, Rf6 0x32EA, Rf8 0x3924, Rfa 0x40CC, Rfc 0x4450,
  Rfe 0x56DE. One-byte offsets are signed. Rd2 (0xD2) is a byte, not a base (§3).
- Odd word-direct register n = RAM 0x0100 + (n - 1): word R87 = 0x0186, R8F = 0x018E, R83 = 0x0182
  (rpm x 4), R8B = 0x018A, R99 = 0x0198.
- Function calls 8:258A / 2590 / 2595 / 259A (byte) and 8:25ED / 25F3 / 25F8 / 25FD (word) take 4
  inline bytes (8:264E): function = 13-bit offset + R(F0 + 2k), then the input's address. Table
  lookup 8:26F4 (R3c = table, R38 = columns, R34 / R36 = scaled x / y, result in R3f). Filter 8:2684.
  Tester override 8:4669 (7 inline bytes).
- In this instruction set carry after a compare means "no borrow": `cmp a,b; jc` jumps when a >= b.
- Many limits here are compiled into the code as immediates, not calibration bytes (as the cylinder
  count is). They are quoted with the instruction's address.

## 1. The output

| Item | Value | Label | Source |
|---|---|---|---|
| Duty word | **RAM 0x0186** (word R87). 0 = no drive, **0x8000 = 100 %**. Written at 1:B13C (running, from the transfer table x 128, clipped to 0x8000), 1:A6D9 (cranking and before the loop is armed: high byte from function 1:3544 of the start ECT byte R78), 1:A69A (0x8000 or 0 in the output test, Rbb bit 7 / bit 6), 1:A6F0 (fixed 0x4000) | FACT (code, run) | 1:A660-1:A706, 1:B098-1:B143 |
| Output byte | **RAM 0x0069** (R69) = duty word x 255 x 2 >> 16 (0x8000 -> 255). Run: word 0x4480 -> byte 136 | FACT (code, run) | 1:B247-1:B252 |
| Hardware write | A second loop on the 0x0C80 device, every fourth tick, two entries in turn (index R67): control **0x0C8B = 0xDF**, word **0x0C82 = (RAM byte 0x68 + n) with n + 1 in the odd byte**, wait on 0x0C8A bit 3, then 0x0C8B |= 0x20, read the word back (one retry if it differs or 0x0C8A bit 2 is set). So 0x0C82 = duty, 0x0C83 = **2** for idle air (n = 1, R69) and 1 for the other duty (n = 0, R68) | FACT (code) | 1:699B-1:6A07; reached from the tick at 1:66B0-1:66B3 (R62 bit 1) |
| Feedback | byte **R76** = odd byte of the word read back, bits 0-1 cleared. Idle air: bits 2-3 (fault when set; checked against the duty 0x1333). Six counts (0x173B above 5) -> record 0x094A = **P1504**. 0 = healthy; the emulator window reads 0 (run: R76 = 0) | FACT (code, table) | 1:69ED-1:69F0, 1:B26C-1:B2A7; 1:5942 + 0x4A = 0x1504 |
| The other duty on the same select | R68 = word 0x018E (R8F) x 255 x 2 >> 16, odd byte 1: a PI loop on the DPFE word R99 (0x0198) against 0x1472, i.e. the **EGR vacuum regulator**; its feedback is R76 bits 4-5 | FACT (code); name INFERENCE | 1:C0E9-1:C121, 1:C167-1:C34D |
| DUCE | not used for idle air. The only callers of the DCO width routine 8:FBAF are 8:B4E1 (DCO 2, duty word 0x0350; **correction, fte1-held-inputs-v4r.md §1.1: this call is dead code, 8:B267 always branches past it, and the purge valve is software-pulsed on device channel 3 bit 4**) and 8:EB7A (DCO 3, TCC). Run: all eight width words 0x1306-0x1315 read 0 at a warm closed-throttle idle | FACT (code, run) | 8:FBAF-8:FBCB, 8:B4DA, 8:EB73 |
| Polarity | more duty = more air: the transfer table rises with the air asked for, and the loop raises the duty when rpm is below the target (§4) | FACT (code, run) | 1:361C, §4 |
| Frequency / period | **UNKNOWN.** The CPU sends an 8-bit duty; the device makes the waveform. No period is written for it anywhere. HLOS (limp) has its own idle-air registers: period 0x0F64 = 0x0021, width 0x0F66 = 0x0021 (8:FBA8), so in limp mode the valve is driven by the DUCE/HLOS chip, at full width if width = high time (INFERENCE) | UNKNOWN / FACT (HLOS bytes) | rom-evidence-v4r.md §3 |
| Connector | pin 83 "idle air control" on every 104-pin chart | FACT (charts); that this device output is pin 83 is INFERENCE | connector-104.md §2 |

The first device loop (1:66B5-1:6724, six bit channels under select FE FD FB F7 EF 7F) is unchanged
and unrelated: its RAM bytes 0x6A-0x6F read `04 04 01 04 00 03` at idle (run).

## 2. Desired idle speed

Desired rpm byte **0x1456** (16 rpm per count; previous value 0x1457). Error word 0x1444 = 0x1456 x 64
- rpm x 4 (1:AC41-1:AC4C). Built at 1:A778-1:AA33:

| Term | Value | Label | Source |
|---|---|---|---|
| Base, P or N | **800 rpm** (immediate 0x64 << 4 in 0.5 rpm units, word 0x13FA) | FACT (code, run) | 1:AA35, 1:AA65 |
| Base, in gear | **560 rpm** (immediate 0x46 << 4), reached through the filter 8:2684 when the in-drive flag R93 bit 6 is set | FACT (code, run) | 1:AA3D, 1:AA6B-1:AA78 |
| Cold adder | byte 0x1459 (8 rpm per count), from function **1:216E** of the ECT byte R79 (signed, 2 F per count): 113..85 -> 0, 45..33 -> 19 (152 rpm), 0 and below -> 25 (200 rpm), above 118 -> 7 (56 rpm). Run: 88 C -> 0; 20 C -> 19 | FACT (bytes, run); ECT unit INFERENCE (95 at 88 C, 34 at 20 C) | 1:A7E0, 1:216E |
| After-start adder | + function 1:34D8 (flat 14 = 112 rpm) while the timer 0x16F4 is below function 1:34F4 (flat 30). Run: target 912 rpm for the first 30 s after a warm start, then down through a rate limit (0x1450) to 800 by about 45 s | FACT (code, run) | 1:A868-1:A88C, 1:A8CF-1:A903 |
| ACT adders | functions 1:218E and 1:34E6 of the ACT byte R7A: flat 0 | FACT (bytes) | 1:A7FF, 1:A8A8 |
| Low battery | flag Rb4 bit 5 from the filtered supply byte 0x1209 (set below 0xB0 = 11 V, cleared at 0xC8 = 12.5 V) raises flags R9e bits 6-7; the adder they select was not followed | FACT (flag); UNKNOWN (effect) | 1:A778-1:A7C7 |
| A/C adder | word 0x13F8, 0x48 (36 rpm) when Ra3 bit 2 (A/C, from R97 bit 4) and in gear | FACT (code); the A/C input pin is not traced | 1:A947-1:A983 |
| Upper limit | word 0x13F2: 4080 rpm in P/N; **752 rpm in gear** once the time since start 0x1731 passes 2 s | FACT (code, run) | 1:AA39, 1:AA7C-1:AA8A |
| Lower limit | byte 0x145F << 4 | FACT (code); writer not traced | 1:A9F6-1:AA05 |
| Other set | With Rc2 bit 0 (set at 8:A9CF from the KAM bytes 0x0838 / 0x0839) the immediates are 600 / 600 rpm, limit 1104, and function 1:217E replaces 1:216E. Not set in any run | FACT (code); meaning UNKNOWN | 1:AA41-1:AA4C, 1:A7E9 |

In-drive flag (FACT, 8:311A-8:31B2): calibration 1:32F7 = 6 selects the range sensor; raw flag Ra0
bit 7 = TR code 0x1299 neither 0x0A (N) nor 0x0E (P); R93 bit 6 follows after the delay function
1:290C of ECT (4 counts warm) on timer 0x169E. Run: lever P -> R93 bit 6 clear, target 800; lever OD
(TR 08) -> R93 = 0x46, target 560.

## 3. The loop

The strategy is air-based (RUTH's and VET1's shape): a desired air flow is built, the air that passes
the closed throttle is taken off, and a table turns the rest into a duty. Task list 1:A756: 1:A76F
(target), 1:AA90 (feed-forward air), 1:AC40 (error), 1:ACC8 (dashpot), 1:AE42 (mode), 1:AEEB
(integrator, total), 1:B098 (duty), 1:B179 (learning). Air words are in one unit throughout; read as
1/4096 lb/min they give sensible flows (INFERENCE: GUFB's and VET1's unit; the full-open valve is then
2.37 lb/min and the warm P/N feed-forward 0.82 lb/min).

| Stage | What the code does | Label | Source |
|---|---|---|---|
| Feed-forward air 0x12E4 | cell of table **1:35CE** (P/N) or **1:35A4** (in gear), 7 columns by ECT (function 1:3466), 6 rows by time since start 0x1731 (function 1:3452: 0, 5, 10, 30 s), times function **1:360A** (P/N) or **1:35F8** (gear) of the target byte, >> 2; plus the A/C air 0x1454 (functions 1:38CC, 1:38E4 and others, only with Raa bit 1), the fan adder 0x1458 << 4 (0x29 when the fan flag R98 bit 3 is on) and 0x12E2 (off: 1:32F3 = 0). Run, warm P/N: 66 x 100 >> 2 + 32 = 1682 | FACT (code, bytes, run) | 1:AA90-1:AB42 |
| Closed-throttle flag | byte **Rd2**: 0xFF closed, 0 part, 1 wide open, from the throttle against its closed reference (word 0x018A, run 0x2DA4 = 183 counts). Run: 0xFF at 0 % throttle, 00 at 5 % and more | FACT (code, run) | 1:9FA2-1:9FCF |
| Dashpot 0x1448 | off idle: rises with (filtered throttle 0x1446 - reference - 0x340) x 0xA3D7 and functions 1:3658, 1:3674, limit 0x1FD7. At closed throttle it falls each pass by function 1:3528 of itself. Run: 1945 at 5-40 % throttle and 1300 rpm, duty word 0x4580-0x4900; 0 at idle | FACT (code, run) | 1:ACC8-1:AE40 |
| Arming | R92 bit 3 is set once the start counter 0x049F reaches 8 and rpm is above target - 500 (1:ACA5-1:ACC3); it is cleared with the crank flag R9b bit 7 (rpm word below 0xC8 = 50 rpm, 1:9F2B-1:9F3B). Before it: open-loop duty from function **1:3544** of R78 (>= 30: 45 = 35 %; 20: 77 = 60 %; 0 and below: 127 = 99 %; 127: 58). While cranking the same, but 0 once 0x1610 (run: ms since the last PIP) reaches 0x800: key on, engine off -> 35 % for 2 s, then 0 | FACT (code, run) | 1:A6A4-1:A6D9 |
| Mode byte 0x145B | 0 off idle; 1 = closed loop (closed throttle, armed, dashpot at most 0x19A, speed byte 0x1205 at most 10, rpm at most target + 90); 2 = rpm above target + 90 (integrates down only while valve air remains); 0xFF = moving (0x1205 above 10) or other gates. 0x1205 is the high byte of the filtered vehicle speed 0x1204: 10 = 5 mph if 0x1207 is mph x 2 (INFERENCE, transmission note §3) | FACT (code, run); speed unit INFERENCE | 1:AE42-1:AEE9, 8:40EE |
| Feedback | **integral only**: the proportional and derivative functions 1:2F40 and 1:2F20 are flat 0. Integrator 0x143C:0x143E (32-bit), step = error x dt / (0x200 when low, 0x400 when high) / target; limits **-0x666..+0x666** (lower limit 0 just after a change of learning cell). Not stepped up while the duty is above 0x7EB8; starts once timer 0x16D4 reaches 0x20 | FACT (code, bytes, run) | 1:AEEB-1:B00A, 1:B053-1:B07B |
| Learned term (KAM) | four words at **0x082A + 2 x cell**, cell 0x145D = (A/C on, Raa bit 1) + 2 x (not in gear): 0x082A gear, 0x082C gear + A/C, 0x082E P/N, 0x0830 P/N + A/C. When mode = 1, the error has stayed within 0x80 (32 rpm) for 16 counts of 0x1670 and the integrator is not 0, one count moves from the integrator to the cell per 5 passes; cell limits -0x666..+0x666 | FACT (code, run) | 1:B179-1:B245 |
| Total air 0x146A | 2 x (feed-forward (at most 0x3FEB) + dashpot / 2 + integrator / 2 + cell / 2), not below 0 | FACT (code, run) | 1:B017-1:B092 |
| Valve air 0x1438 | (total - function 1:3550 of 0x0855 << 4 - (2 x 0x0368 + **0x0733**)) x 0xEF / byte 0x0855. Run: 0x0855 = 216, 0x0368 = 0, so 1955 units (about 12 kg/h if 1/4096 lb/min) are taken as air past the closed throttle. 0x0855 is a pressure byte (0xEF = 29.9 inHg x 8: INFERENCE) | FACT (code, run) | 1:B098-1:B0CB |
| Duty | table **1:361C**, 10 columns by valve air (function **1:3494**), 6 rows by 0x1452 = load 0x135A / function 1:2766 of rpm (function 1:3474); cell x 128 -> duty word, at most 0x8000. Tester override, then R87 | FACT (code, bytes, run) | 1:B0CF-1:B13C |
| Limits and fallbacks | duty 0..0x8000 (table top 253 = 0x7E80 = 98.8 %); fixed **0x4000 (50 %)** when R8e bits 3 and 4 are both set = a MAF code (records 0x0914 / 0x0916, P0102 / P0103) and a throttle code (0x0918-0x091C, P1120 / P0122 / P0123) together; Rbe bit 6 freezes the word | FACT (code, table) | 1:A6EA-1:A6FF, 1:CAD6-1:CAE7, 8:3C33-8:3C4B |

Transfer table 1:361C (duty byte; rows 0-5 are low to high load ratio) and its column axis:

| Column | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| Valve air (1:3494 inverted) | 164 | 410 | 1024 | 1638 | 3031 | 4853 | 6676 | 8028 | 9257 | 9708 |
| Row 0 | 0 | 51 | 77 | 102 | 136 | 154 | 179 | 207 | 228 | 253 |
| Rows 1-2 | 0 | 64 | 84 | 102 | 131 | 154 | 179 | 205 | 228 | 253 |
| Row 3 | 0 | 64 | 87 | 108 | 138 | 166 | 205 | 205 | 228 | 253 |
| Row 4 | 0 | 64 | 87 | 115 | 138 | 166 | 205 | 205 | 253 | 253 |
| Row 5 | 0 | 90 | 102 | 115 | 138 | 166 | 205 | 253 | 253 | 253 |

At idle the row index is 0.1 to 0.2 (run: 0x1452 = 3300-5900 of 32768). Feed-forward tables (bytes):
1:35CE rows = `196 131 112 99 90 86 70`, `180 131 112 98 90 83 70`, `172 125 109 95 86 80 64`,
`161 122 106 93 86 74 64`, `141 115 102 90 80 70 64`, `141 106 96 86 77 70 64`; 1:35A4 is the same
within 4 counts. Function 1:360A (target byte -> factor): 31 -> 68, 50 -> 100, 63 -> 118, 75 -> 141,
255 -> 253; 1:35F8: 31 -> 72, 50 -> 140, 63 -> 205, 69 -> 251, 75 and up -> 253.

What the loop needs from the plant (FACT unless marked):
- PIP for rpm; closed throttle seen as closed (Rd2 = 0xFF: run, 176 counts does it).
- ECT (target, feed-forward column, crank duty) and time since start.
- The range code on ad:2: P or N against anything else moves the target between 800 and 560 rpm and
  picks the feed-forward table and the learning cell (run: it already works).
- Vehicle speed below 5 mph (0x1205 at most 10) for closed loop: a moving car at closed throttle gets
  mode 0xFF, no integration (not run: needs a rolling plant).
- Supply at or above 11 V, or the low-battery flags come on (plant: 12.4 V, flags clear).
- MAF and throttle without codes (else the fixed 50 %).
- Device feedback R76 = 0 (the window reads 0 today).
- A/C: flag Raa bit 1 (from R97 bit 4, 8:EE06-8:EE34) adds air and rpm and changes the cell. Its input
  pin is not traced; it is off in every run. Power steering: off by calibration (1:32F3 = 0, extra
  inputs §1). The fan adder comes from the module's own fan flags (R98, 8:EF90-8:F092), not an input.

## 4. Runs

All on the engine plant, ambient 20, lever as stated, closed throttle. RAM read with `read`.

A. Committed ledger (`isc = dco:0`), dyno hold, warm 88 C, lever P. Times are seconds since the start
(byte 0x1731). The target is 912 rpm for the first 30 s, 816 at 35 s, 800 from 50 s:

| Held rpm | Duty word 0x0186 at 10 / 20 / 35 s | R69 at 35 s | Integrator 0x143E at 10 / 20 / 35 s | Mode |
|---|---|---|---|---|
| 500 | 0x4680 / 0x4600 / 0x4400 | 135 | 1638 / 1638 / 1638 (at its limit) | 1 |
| 800 | 0x3E80 / 0x4680 / 0x4480 | 136 | 668 / 1638 / 1638 | 1 |
| 850 | 0x3B00 / 0x4200 / 0x4480 | 136 | 372 / 993 / 1606 | 1 |
| 900 | 0x3700 / 0x3800 / 0x3480 | 104 | 71 / 191 / 164 (falls once the target drops below 900) | 1 |
| 1000 | 0x3300 / 0x2900 / 0x0000 | 0 | -263 / -701 / -1437 | 1, then 2 |
| 1500 | 0 / 0 / 0 | 0 | | |

Below the target the integrator climbs and the duty rises; above it both fall to 0: the loop pushes
the right way. Held at the target (800, from 50 to 95 s): integrator 1603 -> 1457 while the P/N cell
0x082E learns 35 -> 181. In all of these the plant's own `isc_duty` stays 0.0 and the DCO widths 0.

B. Same, lever OD (TR code 08, R93 = 0x46): target 560 rpm, upper limit 752.

| Held rpm | Duty word | Integrator | Cell 0x082A |
|---|---|---|---|
| 450 | 0x4000 -> 0x3F80 | 1638 | 0 |
| 560 | 0x2A00 -> 0x2A80 | 45 -> 0 | 18 -> 63 |
| 700, 900 | 0 | -931, -1043 | 0 |

C. Cold, 20 C, lever P: target 1056 rpm (800 + 152 + 112), 944 after the start adder. Hold 800: duty
0x5380 -> 0x4D80; hold 1200: 0x4100 -> 0x2C80.

D. Free start, committed ledger, warm: 460 rpm at 0.75 s, 500 at 1.25 s, stalled by 1.75 s, with the
module asking for 0x2D00, then 0x3E00 and 0x3A80 (35 %, 48 %, 46 %) throughout and the plant reading 0.

E. **The valve connected.** A scratch copy of the ledger with `isc = dev:0x0C82.2` and the
`[machine] device_select` line removed (so the bus keys the write by its odd byte, as for RUTH; the
shift solenoid pins are wrong in that copy, which does not matter in P). Hold 800 for 30 s, then
`hold off`:

| Seconds after release | rpm | Plant valve duty | Duty word | Integrator | Cell 0x082E | Air kg/h | Lambda |
|---|---|---|---|---|---|---|---|
| 0 | 800 | 54.9 % | 0x4680 | 1638 | 0 | 31.0 | 1.07 |
| 1 | 893 | 53.7 % | 0x4500 | 1630 | 0 | 31.8 | 1.03 |
| 10 | 869 | 51.0 % | 0x4180 | 1339 | 0 | 31.0 | 1.01 |
| 30 | 834 | 46.7 % | 0x3B80 | 841 | 0 | 29.8 | 0.99 |
| 60 | 827 | 42.7 % | 0x3700 | 361 | 63 | 28.9 | 1.00 |
| 90 | 817 | 39.6 % | 0x3300 | -24 | 132 | 28.0 | 1.00 |

**The engine idles on its own and settles towards 800 rpm.** Cold (20 C, released from 1000): 940,
1134, 1109, 1069, 1040, 1008 rpm at 5 s steps towards the target 944. Lever OD, released from a hold
at the target 560: it stays running between 507 and 611 rpm (the idle spark moves with it). Released
from a hold away from the target in OD (520 or 600) it stalled within 5 s: the hold had wound the
integrator to a limit first, which is the dyno's doing, not the valve's.

F. The same with `[plant] isc_flow` set to the inverse of table 1:361C (§5): in P it holds 767-779 rpm
with the integrator pinned at +1638 and the cell climbing slowly; in OD it stalls 1 s after release
(valve share 0.13 at 33 % duty, air 13 kg/h). The plant's valve is sized for a valve in proportion to
its duty (`engine.rs` `breathe_natural`: area 0.01 + 0.10 x valve); with the ROM's curve the same
opening passes too little.

G. The free start still stalls with the valve connected (scratch ledger, warm): 557 rpm at 0.75 s,
then 502, 501, 220, 0, with lambda 0.54 for the first second and the spark falling to -3 degrees. That
is a start problem (fuel while cranking, then idle spark), not an idle-air one; not followed here.

## 5. What the ledger should say

Pin. The write is RUTH's (`dev:0x0C82.2`: data byte at 0x0C82, channel 2 in the odd byte), but FTE1's
ledger has `[machine] device_select` on 0x0C82 for the shift solenoids, and the bus then (a) files a
data write only under the select codes listed, (b) ignores the odd byte (`emulator/src/bus65.rs`
1381-1395). Select 0xDF is not listed, so the idle-air write is dropped. No pin kind reads it today:
`reg:0x0069` would read the same byte from RAM, but `isc` only takes lso, hso, dco or dev
(`emulator/src/ledger.rs` 5984, `engine.rs` 2063-2072).

Needed in the bus model (one of):
1. A select code whose writes are keyed by the odd byte. For example an optional tail on the entry,
   `"0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7 0xEF 0x7F odd 0xDF"`: while 0x0C8B holds 0xDF, the
   write of the odd byte v files the data byte under channel (number of codes + v). The low byte is
   written first (`bus65.rs` 1429-1430), so the odd-byte write sees both. Idle air is then channel
   6 + 2 = 8 and the EGR regulator 6 + 1 = 7. The loader's check "channel below the number of codes"
   (`ledger.rs` 6354-6358) must admit them. The syntax is a suggestion; the rule is what matters.
2. Or let `isc` (and `evr`) take a `reg:` pin read as byte / 255: `reg:0x0069`. Smaller, but it reads
   the RAM byte and not the device write.

Proposed lines, with rule 1:

```toml
[signals]
isc = { connector = { pin = 83, label = "INFERENCE", src = "research/05-hardware-io/boards/eec-v/connector-104.md section 2: idle air control on every 104-pin chart; that this device output is that pin is INFERENCE" }, pin = "dev:0x0C82.8", display = "IAC", label = "FACT", src = "research/05-hardware-io/boards/eec-v/fte1-idle-air-v4r.md section 1: duty word 0x0186 (0x8000 = 100 %) x 255 x 2 >> 16 -> R69 (1:B247), written as word 0x0C82 with 2 in the odd byte under select 0x0C8B = 0xDF (1:699B-1:6A07); run: with the valve read the engine idles at 800 rpm in P" }

[machine]
device_select = { v = ["0x0C82 select 0x0C8B codes 0xFE 0xFD 0xFB 0xF7 0xEF 0x7F odd 0xDF"], ... }

[ram.isc_duty]         # 0x0186, word, scale 100/32768, "%"
[ram.idle_target]      # 0x1456, byte, scale 16, "rpm"
[ram.isc_mode]         # 0x145B, byte: 1 closed loop, 2 above target, 0xFF not idling
[ram.isc_integrator]   # 0x143E, word, signed, limits -1638..1638
[ram.isc_learned]      # 0x082A, word, signed, count 4 (gear, gear + A/C, P/N, P/N + A/C)
```

With rule 2 the pin is `reg:0x0069` and `device_select` stays as it is.

**Added 2026-11-27 (N1, emulator/docs/plans/na-breathing.md):** the engine file's idle valve now has the ROM's
full-open flow (9708 = 2.37 lb/min) and closed-plate air (0x0733 = 0.45 lb/min), and the ledger
carries the curve below; FTE1 idles warm in P at 803 rpm on 43.5 % duty. The paragraph that follows
is the note as written before that.

`[plant] isc_flow`: **leave it out for now** (flow in proportion to duty). Run E idles in P warm, P
cold and OD that way; run F shows the ROM's curve starves the present plant valve. The curve, for
when the valve's full-open flow can be set (the ROM's own figures, if the unit is 1/4096 lb/min: full
open 9708 = 2.37 lb/min = 64 kg/h, closed-throttle air 0x0733 = 0.45 lb/min = 12 kg/h, against the
plant's about 45 and 6.5 kg/h, estimated from runs A and E), is row 0 of 1:361C over the column air / 9708, duty = byte / 256:

```toml
isc_flow = { v = [[0.0, 0.0169], [0.1992, 0.0422], [0.3008, 0.1055], [0.3984, 0.1687], [0.5313, 0.3122], [0.6016, 0.4999], [0.6992, 0.6877], [0.8086, 0.8269], [0.8906, 0.9535], [0.9883, 1.0]], label = "INFERENCE", src = "table 1:361C row 0 and function 1:3494 (FACT bytes); the share is INFERENCE" }
```

Also worth having in the ledger: function entries for 1:216E, 1:3544, 1:360A, 1:35F8, 1:3494, 1:3474
and tables 1:35CE, 1:35A4, 1:361C (sizes above); an `evr` signal on the same device (channel 7 under
rule 1, duty word 0x018E); the comment above `[scalar.pipsc]` and the `isc` src no longer need to say
"not traced".

Dyno advice for tests: release from a hold at the target (800 in P, 560 in gear, 944 cold at 20 C
after 30 s), or the integrator starts at a limit.

## 6. Lean running at part throttle (seen in passing)

Run (committed ledger, hold 1300, warm, lever P, 23 s after the start):

| Throttle | Plant air kg/h | Air word 0x1358 | Load 0x135A | Charge 0x10AC | Injector pulse ms | Lambda |
|---|---|---|---|---|---|---|
| 5 % | 19.9 | 198 | 0x10B8 | 851 | 1.702 | 1.07 |
| 10 % | 38.5 | 384 | 0x202F | 1638 | | 1.24 |
| 15 % | 55.9 | 558 | 0x2EA1 | 2374 | | 1.30 |
| 25 % | 82.2 | 822 | 0x448F | 3491 | 5.595 | 1.35 |
| 40 % | 105.6 | 1055 | 0x57E4 | 4473 | | 1.26 |

- FACT (run): the module reads the plant's air correctly in the ledger's unit (0x1358 = kg/h x 10),
  its load follows the plant's manifold pressure (0x448F = 0.54 against 56.3 / 101.3 = 0.56), each
  injector fires once per cycle (92.3 ms apart at 1300 rpm), both banks agree, the EGR duty 0x018E is
  0 and the idle-air duty has no part in it (the plant read 0 throughout).
- FACT (run): the plant counts the whole pulse as fuel (5.595 ms x 2.39 g/s = the fuel its lambda
  implies), so no dead time is taken off; the ROM's own offset would make the gap larger, not smaller.
- INFERENCE: for lambda 1 at 25 % the pulse needs an injector of about 3.2-3.5 g/s (25-28 lb/h)
  against the engine file's 2.39 g/s (19 lb/h, itself INFERENCE), or the module's air unit is not
  0.1 kg/h per count of function 1:20A4. The ROM's injector slope and its commanded lambda are not
  traced, so the cause is **UNKNOWN**; the two things to trace are the injector slope words and the
  pulse calculation's constant.
- One more figure against the 0.1 kg/h unit: load = charge << 15 / 0x1972 (1:CCA3, fte1-engine-profile.md §4), so a load
  of 1.0 is 6514 charge counts; the plant's air per cylinder event at 25 % (0.264 g for 3491 counts)
  makes that 0.49 g, where a 4.6 litre V8 cylinder holds about 0.69 g of standard air. Either the
  plant's volumetric efficiency is low against the ROM's load scale or the air unit is about 1.4 times
  larger than assumed; that would make the mixture richer, not leaner, so it does not explain the lean
  running by itself.

## 7. Open

- The device's PWM frequency and the level at the pin; the HLOS idle-air registers' units.
- The air unit (1/4096 lb/min is INFERENCE) and the pressure byte 0x0855 (run: 216).
- The A/C request input (R97 bit 4) and its path; the low-battery adder; the lower target limit
  0x145F; Rc2 bit 0 (alternative idle set from KAM 0x0838 / 0x0839); Rbe bit 5 / 6 (tester).
- The dashpot's rise in full; the decay rate in time units; timers 0x16D4, 0x1670, 0x16F4 units.
- The free start (run G) and the in-gear release away from the target.
- LJC1 not checked (its 10 differing bytes are outside this code: not re-verified here).
