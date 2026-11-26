# FTE1 (CDAN4-1ade4466): transmission control (V4-R, for the gearbox plant)

Read-only research, 2026-11-26. Labels: FACT = code bytes or a run; INFERENCE = reasoned; UNKNOWN = not
found. Addresses are `bank:addr`. Tools: the prebuilt `emulator/target/release/eec-dis` and `eec-bench`
(nothing built, no source or ledger edited). Image `research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`.
Builds on `fte1-extra-inputs-v4r.md` (TR, TFT, EPC monitor, VSS/OSS registers), `fte1-engine-profile.md`
(base registers, DUCE, 0x0C80 device) and `stored-codes-v4r.md` (records, setters).

Reading aids (FACT):
- One-byte offsets are signed: `[Re6+33]` = 0x12B3, `[Re6+94]` = 0x1214, `[Re6+aa]` = 0x122A,
  `[Ree+22]` = 0x16A2, `[Rfc+f0]` = 1:4540 (Rfc = 0x4450, Rfe = 0x56DE, Rf6 = 0x32EA).
- Gear codes are 2 x gear: 2, 4, 6, 8 = 1st..4th. TR codes (extra-inputs §1): 02 = 1, 04 = 2, 06 = D
  (overdrive cancelled, made in code from 08), 08 = OD, 0A = N, 0C = R, 0E = P.
- Inline-argument lookups: byte functions 8:258A / 2590 / 2595 / 259A, word functions 8:25ED / 25F3 /
  25F8 / 25FD (4 inline bytes, decoded at 8:264E: function address, input address). Byte function =
  (x, y) byte pairs, x falling, last x = 0. Tester override 8:4669 takes 7 inline bytes.
- The transmission code runs only when calibration byte 1:32F8 (`[Rf6+0E]`) > 3; it is 7 (FACT).
  Task list 8:B85A-8:B875 (gated by Rc3 bit 2): 8:C259, BF9D (desired gear), C7D1 (commanded gear),
  CBA3, CC39 (solenoids), CDFA (shift monitor), D096, D7AD (TCC), E82C, E957; 8:411D (TCC output and
  monitor) and 8:4A82 (EPC) from the 8:6C0E list.
- DTC table (1:5942) transmission entries: P0500, P0503, P0703, P0704, P0705, P0707, P0708, P0712,
  P0713, P0720, P0721, P0741, P0743, P0750, P0751, P0755, P0756, P0781, P0782, P0783, P1703, P1704,
  P1705, P1706, P1709, P1711, P1741, P1742, P1743, P1744, P1746, P1747, P1751, P1756, P1780, P1781,
  P1783. **There is no P0715 (TSS) and no P0731-P0734 (gear ratio)** (FACT, table).

## 1. Outputs

| Function | Resource | RAM command | Polarity / scale | Monitor | Label | Source |
|---|---|---|---|---|---|---|
| SS1 | 0x0C80 output device, channel 2 (control 0x0C8B = 0xFB, data 0x0C82), **bit 0** | byte **R6C (0x006C) bit 0**; copies Rbf bit 2, Rbf bit 3 (before the tester override) | 1 = the state the truth table calls "1" for gear 1 and gear 4. Written to the device unchanged (AND 0xDF). Energised = 1 is INFERENCE (it fits the 4R70W pattern, §2); the level at the pin is UNKNOWN | feedback byte **R72 (0x0072) bit 0** = high byte of the word read back from 0x0C82 on channel 2; 1 = fault. 40 passes (`[Rfc+F9]`, 1:4549) -> P0750 | FACT (code, run) | 8:CD11-8:CD41 (command), 1:66B5-1:6724 (device loop), 8:CD6F-8:CDA1 (P0750) |
| SS2 | same device, channel 2, **bit 1** | **R6C bit 1**; copies Rbf bit 1, Raa bit 3 | as SS1 | **R72 bit 1**; 40 passes (1:454A) -> P0755 | FACT (code, run) | 8:CD41-8:CD59, 8:CDB4-8:CDE6 |
| SS3 / coast clutch | none found | | | no P0760/P0765 in the table; R6C bits 2 and 4 are written at 8:EA96 and 8:EA5B/8:EC87, outside the transmission tasks (roles not traced) | FACT (table) / UNKNOWN (bits 2, 4) | 1:5942 |
| TCC | **DUCE DCO 3**: period 0x0F4C = 8:FB3E word 0x1387 - 1, width 0x0F4E | duty word **0x1240** (`[Re6+C0]`, after the tester override); desired duty 0x123C (`[Re6+BC]`); width copy RAM 0x130C | 0 = off, **0x8000 = full on**; width = duty x 2 x 0x1387 >> 16 (0x4000 -> 0x09C3, 0x8000 -> 0x1387) | **R72 bit 5** (the device reports the TCC driver too): checked only while the duty is exactly 0 or 0x8000 and unchanged, VPWR byte >= 0xA0; 0x28 counts (0x1688) -> P0743 | FACT (code, run) | 8:413C-8:4173, 8:EB73, 8:FBAF-8:FBCB; 8:4176-8:41CB |
| EPC | register **0x0F63** (byte, in the DUCE window, not one of the 8 DCO pairs) | byte **0x12BE** (`[Re6+3E]`) | 0..0xFF; which end is high pressure is UNKNOWN. Run: 0xA6 in 1st at 2000 rpm / 15 % throttle, 0x92-0x98 in 2nd, 0xA9 in 3rd, 0xE1 in 4th, 0xA1 in R | EPC monitor ext:9 (extra-inputs §1): P1747, P1746 | FACT (code, run) | 8:4A8D-8:4AE9, 8:4B2F-8:4C36 |

Notes:
- FACT: none of these is an HSO channel or an expander LSO bit.
- Output test states (FACT, code): **Rbb bit 6** = everything off (both solenoids 0, TCC 0, EPC 0);
  **Rbb bit 7** = everything on (both 1, TCC 0x8000, EPC 0xC8). 8:CCE9-8:CCFD, 8:4144-8:415B,
  8:4A98-8:4AA9. Who sets them is not traced (INFERENCE: the output test mode).
- The 0x0C80 device (FACT, 1:66B5-1:6724): six channels in turn; channel n writes control
  0x0C8B = 1:5BF2+n (FE FD FB F7 EF 7F), the word 0x0C82 = RAM byte 0x6A+n AND 1:5BEC+n
  (CC CC DF FC FF FF, high byte 0), waits on 0x0C8A bit 3, ORs 1:5BF8+n into 0x0C8B, reads the word
  0x0C82 back and stores its **high byte in RAM 0x70+n** (after one retry when the word differs from
  what was written or 0x0C8A bit 2 is set). So 0x70-0x75 are fault bytes and 0 = no fault.
- Emulator fact (source read, `emulator/src/bus65.rs` 1060-1066): `dev_channels` keys a device write
  by (even address, value of the odd byte). FTE1 selects the channel with 0x0C8B and writes
  0x0C82/0x0C83 = (data, 0), so all six channels land on key (0x0C82, 0). A `dev:` pin cannot pick
  channel 2 today; the RAM byte 0x006C is the usable source until the model keys on the 0x0C8B select.
  The window reads 0, so R70-R75 = 0 (no driver fault) - right for a healthy plant.
- Connector pins: the US 104-pin charts give 1 and 27 as shift solenoids and 53 as transmission/TCC
  (`connector-104.md` §2-3). Which of 1/27 is SS1, and the TCC and EPC pins: UNKNOWN from the ROM.

## 2. Gears: RAM, truth table, schedule

Gear RAM (FACT, code; names are descriptions):

| RAM | Meaning | Source |
|---|---|---|
| 0x129A / 0x1299 | TR code raw / used (OD 08 becomes D 06 when R8f bit 4 or Rba bit 6 is set) | 8:3E3A-8:3EC2 |
| 0x12B1 | gear the schedule wants | 8:C2DC-8:C614 (written 8:C614, 8:C006) |
| 0x12B2 | the same after the delay timer 0x164A (`[Ree+CA]`, from `[Rfc+6C..72]`) | 8:C6D4-8:C752 |
| 0x12BD | next gear to command (one step, or a sequence from the tables at 1:44DA-1:44E6) | 8:C753-8:C7D0 |
| **0x12B3** | **commanded gear** (copy 0x0842); previous 0x12BA | 8:C7D1-8:C869 |
| **0x12B4** | gear whose solenoid pattern is output | 8:CCD6 |
| 0x122A | ratio word of the commanded gear (§4) | 8:CCDA-8:CCE5 |
| Rb4 bit 1 | set in the pass where the commanded gear changes; Rb5 bit 7 = shift in progress | 8:C87E-8:C887, 8:CC1A |

Selector (FACT, 8:C7D1-8:C858, one-hot of the TR code by 1:C38E): TR 1 -> 8:C970 (1st, 2nd above a
speed), TR 2 -> 8:C9FC (2nd, 3rd), TR D or OD -> follows 0x12B2 up (8:CA48) or down (8:CAD3), P / R / N
-> code 2. D (06) caps the schedule at 3rd (8:C604-8:C611). Calibration switch: **1:44D3 bit 0 = fixed
gear, gear code 1:44D2** (8:C826-8:C833; shipped 0, 8).

**Truth table** (FACT bytes and a run): table 1:4C22, 5 columns x 7 rows (8:CCA3-8:CCC1 through
8:26F4): column = commanded gear code / 2 - 1, row = TR code / 2 - 1; all 7 rows are `01 00 02 03 03`.
Bit 0 -> SS1, bit 1 -> SS2 (8:CCCA-8:CCD6, 8:CCFF-8:CD23).

| Commanded gear (0x12B3) | Table byte | SS1 (R6C b0) | SS2 (R6C b1) | Ratio word 1:4540+ | Ratio |
|---|---|---|---|---|---|
| 1 (02) | 01 | 1 | 0 | 0xB5B2 | 2.839 |
| 2 (04) | 00 | 0 | 0 | 0x6385 | 1.555 |
| 3 (06) | 02 | 0 | 1 | 0x4000 | 1.000 |
| 4 (08) | 03 | 1 | 1 | 0x2CAC | 0.698 |
| (0A, column 4) | 03 | 1 | 1 | 0x2850 | 0.630 (never commanded here) |

P, R and N use the 1st-gear column (run: R6C = 01 in P, R, N). This is the 4R70W pattern (INFERENCE:
gearbox name; the ratios 2.84 / 1.55 / 1.00 / 0.70 are its ratios). Exceptions in code: during a
change to 1st or 2nd in the first half of a counter period (`[Rfc+F8]` = 80, `[Rfc+FB]` = 2) the byte
`[Rfc+FB]` replaces the table (8:CC63-8:CC81); a 1:4C22 lookup with fixed indices runs when timer
0x165C is live in 2nd (8:CC83-8:CCA1).

**Shift schedule** (FACT, 8:C2FE-8:C614): each line is a byte function of the throttle byte 0x01DB
(high byte of the relative throttle word 0x01DA; run: 0x19 at 15 % throttle) giving a speed byte. An
upshift is taken when the speed byte 0x12AC exceeds the line; a downshift when 0x12AB is below it.
The line is main + signed adders (functions at 1:4A06/4A2E/4A86 x byte 0x12B7, byte 0x1148, a term in
0x128E) x multiplier 0x12B8 / 0x80 (run: 0x80) (8:C654-8:C6A9). The highest gear is tested first.
Speed bytes are 0.5 mph per count (INFERENCE, §3).

| Line | Function | Pairs (throttle byte, speed byte) |
|---|---|---|
| 1-2 up | 1:4A1A | (255,88) (190,88) (166,72) (125,64) (88,52) (50,30) (25,21) (0,21) |
| 2-3 up | 1:4A72 | (255,170) (190,170) (163,132) (150,126) (125,112) (56,68) (38,55) (10,48) (0,48) |
| 3-4 up | 1:4ACA | (255,200) (100,200) (75,179) (56,123) (38,92) (12,68) (0,68) |
| 2-1 down | 1:4AF2 | (255,60) (166,60) (166,19) (0,19) |
| 3-2 down | 1:4B1A | (255,136) (166,136) (166,90) (150,90) (106,60) (75,44) (56,42) (0,42) |
| 4-3 down | 1:4B42 | (255,190) (125,190) (100,130) (56,70) (38,68) (18,61) (0,61) |

Alternate lines with Rc5 bit 2 set: 1:49E6, 1:5902, 1:5912 (up), 1:49F6, 1:5922, 1:5912 (down). The
base functions 1:455E, 45AA, 45F6, 4584, 45D0, 461C are flat 0. Engine-speed upshifts (8:C33E-8:C392,
8:C619): limits `[Rfc+4A..60]` against 0x1216. Not read: 8:C53C-8:C604 (Rb9 bit 1 branch).

## 3. Speed inputs

HSI mask 0xC1: no speed input is an HSI event (FACT, profile §3). Both speeds come from the 0x0C00
device. Each value is read as a word at an even address and then a byte at the next odd address, the
byte used as bits 16-23 (FACT, code: `ldw R34,[0C2E]; ldzbw R36,[0C2F]`, R36 the high word of the
divisor). INFERENCE: the device returns 24-bit values that way (a flat byte map would repeat the
middle byte); the emulator window reads 0 today.

| Input | Registers | RAM | Scale | Checks | Label | Source |
|---|---|---|---|---|---|---|
| OSS | 0x0C2C/0x0C2D = 24-bit event stamp (a change = a new edge); 0x0C2E/0x0C2F = 24-bit period P | raw **0x127A** = 0x338CCA60 / (P x 4 x `[1:4486]`), filtered **0x1274** (`[Rfc+28]`) | 864,864,864 / (24 P). With 1:4486 = 6 teeth and a 900.9 kHz count (1.11 us): **rpm x 4, 6 pulses per output-shaft rev** (INFERENCE: the same count makes the VSS constant 8000 pulses per mile, and 0x55 below then gives 2550 output revs per mile = a 3.27 axle on a 780 rev/mile tyre). Periods below 0x05A3 with a zero top byte are dropped; no new edge for 255 passes -> 0 | **P0721**: step above 0x07D0 (500 rpm) between samples, count 0x12B0 above 0x50 (1:448F); **P0720**: engine running, Rb7 bit 7 set, 0x1274 below 0x0640 (400 rpm) for more than 0x28 counts (0x1690); sets R8f bit 5 = OSS failed | FACT (code); scale INFERENCE | 8:B71E-8:B817, 8:BAE2-8:BAF1, 8:6C6F-8:6CD5 |
| VSS | 0x0C18/0x0C19 stamp; 0x0C1A/0x0C1B and 0x0C1C/0x0C1D two periods | **0x12D6** = 0x0062F9D6 / (mean period >> 4); 0x1202 = x 2; filtered 0x1206; byte 0x1207 | 103,783,776 / P: with the 900.9 kHz count and 8000 pulses per mile, **0x12D6 = mph x 256**, byte 0x1207 = mph x 2 (INFERENCE) | P0500, P0503 (extra-inputs §2); R8f bit 6 = VSS failed | FACT (code); scale INFERENCE | 8:400C-8:40AE, 8:3ED5-8:3FE8 |
| TSS | none | calculated turbine speed **0x1278** = ratio word 0x122A x 0x1274 >> 14 (rpm x 4) | | none (no P0715) | FACT | 8:B975-8:B991 |
| Speed byte | | **0x12AA** = 0x1274 / 0x55 when 1:32F8 = 7 and the OSS is healthy; else from the VSS byte 0x1207 x 4 x 0x122E >> 16 (run: 0x122E = 0x4000); 0x12AC / 0x12AB for up / down lines | 0.5 mph per count (INFERENCE) | | FACT (code) | 8:BAFD-8:BB7E, 1:F730-1:F7CE |
| Engine speed | | 0x1214 = filtered rpm word 0x0182 (rpm x 4) | | | FACT | 8:B8A2-8:B8B0 |
| Slip | | 0x1260 = abs(0x1214 - 0x1278); signed slip 0x1256; speed ratio 0x1230 = 0x1278 / 0x1214 (0x4000 = 1) | rpm x 4 | §5 | FACT | 8:B995-8:B9AE, 8:E7D1 |
| TR, TFT, EPC monitor | ad:2, ad:0, ext:9 | 0x129A, 0x1558 / 0x121C, 0x1224 | extra-inputs §1 | P0707/P0708, P0712/P0713, P1747 | FACT | extra-inputs §1 |
| O/D cancel | 0x0F30 bit 1 (INFERENCE) -> Rba bit 6 | TR code 08 -> 06 | | P1780 (self-test) | FACT (8:3E8A-8:3EA0); switch INFERENCE | |
| Brake | R57 bit 3 (extra-inputs §2) | | | P1703 (self-test); its use in the TCC logic is not traced | INFERENCE | |

"Vehicle should be moving" flag Rb7 bit 7 (FACT, 8:45DD-8:4664): set when 0x1274 >= 0x0A28 or byte
0x1207 >= 0x1E; the load-based branch is skipped because 1:32F7 = 6 (> 3). So with OSS and VSS both
at 0 neither P0720 nor P0500 can set (run: none in 67 s).

Gear-ratio checks: none exist as codes. What the ROM has instead is a **shift monitor** (FACT code,
INFERENCE reading; 8:CDFA-8:CF73, 8:CFAA-8:D014):
- Armed on a single upshift (0x12B3 = 0x12B9 + 2) with TFT 0x00A0..0x0898 (20..275 F), throttle word
  0x01DA above 0x2300 / 0x2300 / 0x1B80 and speed byte above 26 / 58 / 82 (13 / 29 / 41 mph) for
  1-2 / 2-3 / 3-4 (1:48B6, 1:48BC), and the steady-throttle flags.
- It stores the engine speed (0x1222) and waits for 0x1214 to fall by 0x121A = 4 x 100 counts (4 x 50
  with Raf bit 3; 1:48AD, 1:48AE), i.e. **100 rpm (50 rpm)**, while throttle stays within 0x0500 /
  0x0140 and speed within 30 / 2 counts. Pass: the fall is seen and 100 ms (1:48AC) go by. Fail: the
  shift-in-progress flag clears first.
- A fail adds 2 (1:5735) to RAM 0x033E + k; at 6 (1:5734) the record 0x09FE + 2k is confirmed through
  8:7A82: **P0781, P0782, P0783**. Passes count in 0x128A + k. When all three shifts have been tested
  (0x10EA bits 7-5), 1:B3C7-1:B4D2 maps the pattern of failures to P0751/P1751 (SS1) and P0756/P1756
  (SS2).

## 4. Ratios

FACT: words at 1:4540 (`[Rfc+F0]`), 0x4000 = 1.0: **0xB5B2 (2.839), 0x6385 (1.555), 0x4000 (1.000),
0x2CAC (0.698)**, then 0x2850 (0.630, column 4). Selected by the commanded gear into 0x122A
(8:CCDA-8:CCE5; run: the word follows the gear). Uses: calculated turbine speed and slip (§3). No
tolerance or timer is attached to the ratio itself. Axle and tyre do not enter except through
`[Re6+AE]` (0x122E) in the VSS-based speed byte.

## 5. TCC

- Command (FACT, 8:D7AD list; 8:D849-8:D928): flag Rb7 bit 6 = lock wanted by speed. In gears 2-4
  (index (gear code - 4) x 10) lock when the speed byte 0x12AA is above the lock function, release
  when below the unlock function, each a byte function of the throttle byte plus adders:

  | Gear | Lock (1:4D26 + 20k) | Unlock (1:4DDA + 20k) |
  |---|---|---|
  | 2 | flat 210 (never in practice) | flat 200 |
  | 3 | (255,198) (100,198) (75,177) (56,121) (38,90) (38,48) (25,30) (0,30) | (255,160) (94,160) (75,80) (63,40) (48,26) (0,26) |
  | 4 | (255,190) (94,190) (50,116) (33,86) (25,58) (0,58) | (255,160) (94,160) (66,120) (56,100) (43,56) (0,56) |

  With Rb6 bit 6 (temperature flag from ECT byte R79 and TFT, 8:D7D6-8:D808) the lines at 1:4D62 /
  1:4E16 are used instead (12 / 26 / 28 lock, 8 / 20 / 24 unlock). Further gates (ECT, TFT, throttle
  word limits 1:4864-1:486A, shift in progress, TR) and the slip-controlled ramp of 0x123C
  (8:D98E-8:DFD0, target slip 0x1262) are not read in full.
- Calibration switch (FACT, 8:E49D-8:E4BA): `[Rfc+334]` (1:4784) = 1 writes `[Rfc+394]` (1:47E4)
  straight to 0x123C. Shipped 0.
- Slip check (FACT, 8:4240-8:4332, 8:4516-8:4561): slip = abs(0x1256). When the desired duty is at
  least `[Rfc+3D8]` = 0x8000 (fully applied), the timer 0x1689 is above 0x18 and slip is above 0x0320
  (**200 rpm**), flag Rae bit 2 is set; if that still holds 0x18 counts later with TFT at most 0x0898
  the counter 0x157D gains 3; at 0x0F **P0741** is confirmed (and P1744 through 8:708D). Slip at most
  200 rpm clears the flag. P1741 at 8:44FE-8:4508 (counter 0x03B1 above 1:47B3) and P1742 / P1743 at
  1:B746 / 1:B76F: not read.
- Driver check: P0743 (§1).

## 6. Runs

Routine `ambient 20 / warmup 1 / engine-temp 88 / hold 2000 / start / wait 3 / throttle 15 / wait 4`
on the engine plant, then `run`; records 0x0900 len 368, shown when byte 0 & 0x2F.

A. Base, read at 7, 22, 37, 52, 67 s (all the same): TR 0x129A = 0x1299 = 08 (channel undriven, 512
counts = OD). Gears 0x12B1..B4 = 02 02 02 02. **R6C = 01** (SS1 1, SS2 0). R70-R75 = 0. TCC 0x123C =
0x1240 = 0, 0x130C = 0. EPC 0x12BE = 0x0F63 = 0xA6. OSS 0x127A = 0x1274 = 0, VSS 0x12D6 = 0, speed
bytes 0, turbine 0x1278 = 0, slip 0x1256 = 0xE15E (about -7840 = -1960 rpm), ratio 0x122A = 0xB5B2,
throttle byte 0x19, Rb7 = 0, R8f = 0. Codes: **P1000 only** (0x09F2 = A0 80). No transmission code.

B. Truth table by calibration edit: 1:4C31 (row OD, column 1st) = 2, 3, 0, 1 -> R6C = 02, 03, 00, 01.

C. TR by `set_ad` channel 2 (3 s each): 901 -> 0E, 787 -> 0C, 587 -> 0A, 459 -> 08: gear 02, R6C 01
(EPC 0xA1 in R). 311 -> 04: **gear 04, R6C 00**, EPC 0xC0. 150 -> 02: gear 02, R6C 01.

D. Fixed gear by calibration (1:44D3 = 1, 1:44D2 = code), 3 s each, twice round:

| 1:44D2 | 0x12B3 / 0x12B4 | R6C | 0x122A | EPC |
|---|---|---|---|---|
| 02 | 02 / 02 | 01 | 0xB5B2 | 0xA6 |
| 04 | 04 / 04 | 00 | 0x6385 | 0x98, 0x92 |
| 06 | 06 / 06 | 02 | 0x4000 | 0xAA, 0xA9 |
| 08 | 08 / 08 | 03 | 0x2CAC | 0xE3, 0xE1 |

E. TCC by calibration (1:4784 = 1), in fixed 4th: 1:47E4 = 0x4000 -> 0x123C = 0x1240 = 0x4000, RAM
0x130C = register 0x0F4E = **0x09C3**, period 0x0F4C = 0x1386. 0x8000 -> **0x1387**. Held 63 s at full
duty with OSS 0: counter 0x157D = 0, no P0741, no P0743, no shift-monitor counts; P1000 only.

A repeat of E (fixed 4th from the start, read at 0x157D / 0x1689 / Rae) gave counter 0x157D = 0, timer
0x1689 = 0, Rae = 0 and P1000 only after 63 s at full duty: the monitor's gates are not met at 0 mph.
EPC read 0x64 and slip 0x1FE0 in that repeat (0xA6 and 0xE15E in the first): the working ledger was
being edited by another task between the two runs, so EPC and slip values here are not a reference.

F. Zeroing the six main shift lines did not shift at 0 mph (the test is "speed above the line").

## 7. What the gearbox plant must drive

- Read: R6C bits 0-1 (or device channel 2 once the model keys on 0x0C8B), DCO 3 duty (0x0F4E /
  0x0F4C), EPC byte 0x0F63.
- Drive: `range` on ad:2 (P 901, R 787, N 587, OD 459, 2 311, 1 150 counts); OSS as a 24-bit stamp
  and period at 0x0C2C-0x0C2F with period = 900,900 / (output rpm x 6 / 60); VSS likewise at
  0x0C18-0x0C1D with period = 900,900 / (mph x 8000 / 3600) (both scales INFERENCE); TFT; EPC monitor.
- Stay consistent: output rpm = engine-side turbine rpm / ratio of the gear the solenoids select;
  OSS and VSS agree (2550 output revs per mile); OSS steps below 500 rpm per sample; with TCC duty
  0x8000 engine rpm within 200 rpm of OSS x ratio; on each upshift under load the engine speed falls
  by more than 100 rpm before the shift ends. A dyno that holds rpm through a shift fails the last one.
- Leave R70-R75 at 0 (no driver fault).

## 8. Open

- The 0x0C00 device read model (24-bit word + byte reads) and its count rate: scales are INFERENCE.
- Pin of each output; SS polarity at the pin; which EPC end is high pressure; the EPC law
  (8:4AAD-8:4AE2 functions 1:5631 and others not decoded).
- R6C bits 2 and 4; setters of Rbb bits 6 / 7.
- TCC apply gates and the slip ramp in full; P1741, P1742, P1743; brake and O/D-cancel paths into TCC.
- Shift monitor pass/fail reading is INFERENCE (not run: needs a moving plant); the P0751/P0756
  mapping at 1:B3C7 is not decoded branch by branch.
- Manual 1 / 2 speed limits (8:C970, 8:C9FC), the sequence tables 1:44DA-1:44E6, engine-speed
  upshifts, the Rb9 bit 1 branch 8:C53C.
- LJC1 not checked.
