# T4J1 (CZAW0-e708e5b1) engine profile: ROM trace and runs

Image `research/09-calibrations/CZAW0-e708e5b1/roms/T4J1.BIN` (sha256 d7c0e87f...2374), mapped at
0x2000-0xFFFF (file offset = address - 0x2000). Sections 1-13 are the static trace (`eec-dis`, a
walked listing of the same image, and `xxd` of the ROM; prior runs already in the repo are cited as
"prior run"), corrected where the runs disagreed; section 14 gives the runs that closed each open
item (logs in `runs/`, tools in `tools/`). Labels: FACT (bytes, listing or run), INFERENCE (reason
given). The ledger that uses it: `research/09-calibrations/CZAW0-e708e5b1/ledger.toml`.

Base registers (FACT, CZAW0.md): Rf0 D992, Rf2 DBBA, Rf4 DD88, Rf6 E6E6, Rf8 EA42, Rfa EF44,
Rfc F1DA, Rfe FD2C. RAM bases R72 0180, R74 0280, R76 0380, R78 0480, R7A 0580 (short offsets signed).

## 1. Ignition: no selector; SAW on HSO 8; 6 cylinders

| Item | Value | Label and evidence |
|---|---|---|
| Selector byte | **none**. So no `selector` and no `edis_from` in `[plant.ignition]` (build-plan S2: `edis_from` is refused without a selector; with no selector the kind comes from `output`, EDIS-N from PIPsC) | FACT (listing, CZAW0.md §1): R98 is loaded with the SAW table 0x545A unconditionally (0x64C7, 0x6606, 0x6838: `a1,5a,54,98`); the spark routine 0x66EC-0x6838 tests no calibration type byte; no TFI branch follows it |
| 0xE6E8 (`[Rf6+2]`) = 0x00 | read only at 0x4C5E (`b3,f6,02,42`) and 0x7B6F (`9b,f6,02,00`: enables the brake input, §3), neither on the spark path | FACT |
| 0xE6F1 (`[Rf6+0x0B]`) = 0x03 | the code's "type byte" (compared with 3, 4 or 6 at 0x2C0E, 0x2C5A, 0x44A9, 0x79BA, 0x7A3E, 0x8889, 0x8BC0, 0x9955, 0x9F95, 0xA158, 0xA437, 0xA4BC); none on the spark path. 0x44A9 runs the KOEO code 654 ("transmission not in park") only when it is 6; 0xA158 picks the idle tables 0xEA08/0xE9CC when it is ≤ 3. INFERENCE: a transmission/drivetrain type, as ANY1's `trans_type` | FACT (reads); meaning INFERENCE |
| `output` | `"saw"` on **hso:8**; command table 0x545A = `58 0c 02 db 68 4c 56 00` (0x58 = ch8 high) and 0x5462 `c8 ...` (0xC8 = ch8 low) | FACT (bytes; HSO bit 4 is the level, low nibble the channel: `periph.rs` `hso_fire`) |
| `pips_per_cycle` | `scalar.pipsc` = **0xE6F6 = 0x06** (`[Rf6+0x10]`, 23 readers, e.g. launch table 0x67FF `af,f6,10,50`, air 0x84E8) | FACT |
| Cylinders | **6** (PIPsC 6, 3 PIPs per rev; 6 injector channels, §5) | FACT |
| Multi-spark | flag 0xEA50 = 0 (never added) | FACT (CZAW0.md §3) |
| W4D2 | same code, 2.0 µs tick; not this ledger | FACT (CZAW0.md) |

## 2. A/D channels: scan table 0x5422 and each channel's consumers

Scan loop 0x53F1-0x541E (`ldw R30,5422`; `ad3b R4,R0,[R30]` starts a conversion; the 10-bit result
is stored left-justified, `stw R34,[R32]` at 0x5419). Table bytes at 0x5422:
`00 18 01 | 01 0a 01 | 02 06 01 | 03 08 01 | 04 16 01 | 05 44 02 | 07 1a 01 | 08 0c 01 | 09 0e 01 | 0a 12 01 | 0b 14 01 | 0c 10 01 | ff`
Channel 6 is not in the table: it is converted directly (0x4400 `ldb R4,6` in KOEO; Vmaf code
reads its word 0x011C at 0x68FF). Codes named below are Ford's 3-digit KOEO/KOER codes the ROM logs
for the channel (code meaning: Ford's code list, INFERENCE; the code word, address and limits: FACT).

| Ch | RAM word | Consumers (FACT, listing) | Role | Label |
|---|---|---|---|---|
| 0 | 0x0118 | KOEO 638/637/636 window at 0x4461-0x448D; thermistor-style fn 0xDA1E at 0x7C8A; ECT substitute at 0x77CB only when 0xE6F2 ≥ 4 (0xE6F2 = 0x00) | **TOT** (transmission oil temperature: codes 636-638) | role INFERENCE (codes); the windows are open in this cal: [0xF1FC] = 0 and [0xF1FA] = 65472, [0xFECC] = 65472, [0xFECE] = 0, so no TOT code can be logged (FACT) |
| 1 | 0x010A | divisor of Vmaf (`divw R50,[R72+8a]` 0x6907) and of the battery and ch5 scales (0x7B84, 0x7BB7) | **VCAL** | FACT |
| 2 | 0x0106 | `ml2w R34,[R72+86]` 0x7BE2 → Vbat×16 byte **0x032E** (`stb R3e,[R76+ae]` 0x7C03); KOEO 513 when [0xFD4C] = 12800 (200 counts) > ch2 (0x44F0) | **VPWR** | FACT |
| 3 | 0x0108 | output-circuit check: copied before (0x4339) and subtracted after (0x4348) each output toggle (§6) | **OCC** | FACT |
| 4 | 0x0116 | EGO compare 0x7C55 → Reb.7 (0x7A82-0x7AA3); Reb.7 → bank 2 (0x8CBF) | **EGO2** (bank 2) and **FPM** (§2a) | FACT |
| 5 | 0x0244 | × (0x400000/VCAL, clamped 0x79-0x86) >> 7 → 0x0286 (0x7B7B-0x7BAD); 0x0286 read by KOEO 624/625 at 0x45D9-0x4604, a step skipped on T4J1 (R9C.2 clear) | EPC feedback (624/625 are "EPC solenoid" codes) | INFERENCE; not needed on T4J1 |
| 6 | 0x011C | Vmaf = ch6 × 0x2800 / VCAL → 0x031A (0x68FF-0x6910); curve 0xD9A6 → 0x031C; KOEO 159 for 60-979 counts, 158 at 980 and above (0x4400-0x4425); KOER 159 window 9600-25600 (150-400 counts) at 0x481E | **MAF** | FACT |
| 7 | 0x011A | KOEO 122 (< [0xFD7A] = 80 counts), 123 (> [0xFD78] = 990), 121 (outside 145-265) at 0x44FA-0x4510; R9A = TP above closed (trace-2) | **TP** | FACT |
| 8 | 0x010C | thermistor 0xDBA6 → [0x05CD] → **Rad** (0x7790-0x782A, when inside [0xFD86]/[0xFD84] window); KOEO 117 (< 40 counts), 118 (> 935), 116 (outside 63-717) | **ECT** | FACT |
| 9 | 0x010E | thermistor 0xDBA6 → **Rae** (0x775E-0x778D); KOEO 112 (< 40), 113 (> 935), 114 (outside 63-717) | **ACT** | FACT |
| 10 | 0x0112 | Re7.7 (0x79C8, `cmpw R14,8000`); KOEO 522 when [0xFEEA] ≠ 0 and Re7.7 (0x4491-0x449B); six-window TR decode 0x7CC1 only when 0xE6F2 ≥ 4 (it is 0) | **NDS** | FACT (code 522 = in gear during KOEO) |
| 11 | 0x0114 | EGO compare 0x7C55 → Rea.7 (0x7A58-0x7A7C); Rea.7 → bank 1 (0x8C9A) | **EGO1** (bank 1) and **STI** (§2a) | FACT |
| 12 | 0x0110 | 0x4141, 0x858F, 0x9CD8, 0x9CF8 (EGR position reads); KOER 332/337 path | **EVP** | role INFERENCE (EGR codes 332/337 and A9L's layout) |
| 13-15 | — | not in the scan table and no direct conversion found | not used | FACT for 13-14 (table); CZAW0.md saw 15 converted once (start-up) |

EGO compare 0x7C55: see §2a. Which HEGO band is rich depends on the input network; ANY1 is
inverted, high counts = lean (ANY1.md §8.6); runs `ego_11_700` and `ego_4_700` show the same here
(section 14.3): `ego_inverted = true` is FACT.

### 2a. ch11 and ch4 each carry two signals (a 4-band decode), and STI is one of them

0x7C55 returns two bits from one A/D word (FACT, listing): `ldb R16,1; cmpw R14,d600; jc` /
`ldb R16,3; cmpw R14,8bc0; jc` / `clrb R16; cmpw R14,6b00; jc` / `ldb R16,2`, then `shrb R16,1`:
carry = band bit 0, R16 = band bit 1.

| Band (counts) | carry (bit 0) | R16 (bit 1) |
|---|---|---|
| ≥ 856 (≥ 0xD600) | 1 | 0 |
| 559-855 (0x8BC0-0xD5FF) | 1 | 1 |
| 428-558 (0x6B00-0x8BBF) | 0 | 0 |
| < 428 | 0 | 1 |

| Line | carry → | R16 → | Evidence | Label |
|---|---|---|---|---|
| ch11 (0x0114), 0x7A58-0x7A7C | **Ree.7 set when carry = 0** (or R4E.1) | Rea.7 | Ree.7's only writers are 0x7A5C/0x7A66 (`71,7f,ee` / `91,80,ee`; byte scan of the whole code area, no byte store to Ree); Ree.7 is the self-test request in every self-test path: KOEO entry 0x2C80, KOER entry 0x2C3D, waits 0x4CB2/0x4CDD/0x4CFC, and timer 0xD3F9 counts 0x01BE (1/1024 s) while Ree.7 | FACT: **STI is ad:11 pulled below 559 counts**, not an HSI line |
| ch4 (0x0116), 0x7A82-0x7AA3 | **Ref.5 set when carry = 1** | Reb.7 | Ref.5's only writers are 0x7A86/0x7A8D (byte scan of the whole code area). Readers: the KOEO pump-monitor steps 0x45A1 (543 if clear with the pump on) and 0x45AF (542 if set with the pump off), and a **running** check 0x2F79-0x2FC2: pump on (R46.7) and Ref.5 clear, or pump off and Ref.5 set, for [0x01C6] (1/8 s) ≥ [0xFD83] = 8 (1 s) → R2C.1 (fault); also 0x4FA0 | FACT: **FPM is ad:4 at or above 559 counts**, checked while running too |
| Rea.7 / Reb.7 | — | — | per-bank HEGO state: 0x8C9A `jnb B7,Rea` → Ree.1 for bank 1 (R16 = 0); 0x8CBF `jnb B7,Reb` → Ree.1 for bank 2 (R16 = [0xE6F7] = 2); changes set R27.3 / R27.0 (switch events) | FACT |

R4E.1, the other route into Ree.7, is set only at **0x5F6E**, reached through a message-id table at
0x607F-0x60AE (`25 6e 5f`: id 0x25 → 0x5F6E; ids 02, 03, 21-27, 41-46, 80, 81 beside it) and
cleared at 0x5C9C: a self-test request over the data link (DCL, 9600 group) (FACT for the table and
the setter; DCL meaning INFERENCE). A bench without a link uses ad:11.

Corroboration (prior run, INFERENCE): the hw-requirements base run holds every A/D channel at 0x200
(512 counts, band 428-558 = STI low) and logs LSO bits 4-7 changing (`lso_writers 5946
or=11110000`), bit 5 being STO.

So with STI open (ch11 ≥ 559) the HEGO 1 swings between ≥ 856 and 559-855; grounding STI moves
it down a band (428-558 / < 428) without losing the HEGO bit. The same holds for ch4 with the pump
monitor (pump powered: ≥ 559). Which of the two bands is rich is the input network's direction:
ANY1 reads lean above 855 (ANY1.md §8.6, same 856 boundary), so ≥ 856 = lean here is INFERENCE.
The census runs held ad11 at 200 counts, which this decode reads as STI grounded (FACT by the
table above; whether those runs entered self-test was not checked).

## 3. HSI lines and input ports

HSI dispatch 0x5684-0x56EC on the change mask R89 (FACT, listing):

| Line | Handler | Role | Label |
|---|---|---|---|
| hsi:0 | 0x6312 | **PIP** (period, rpm Raa; 0x0128 time-since-PIP cleared at 0x632D) | FACT |
| hsi:1 | flag only, 0x56C7-0x56E6 (R4C.5, R2E.0), only when [0xEA6F] ≠ 0 (= 1) | **KI** (knock); KOER code 225 "knock not sensed" exists (0x4C4E) | FACT that it is enabled; name INFERENCE (code 225) |
| hsi:2 | 0x66CA: period between edges → 0x0344, count Rb2 | **BP** (frequency); KOEO 126 at 0x43DF-0x43F5 when [0xDBC4] = 1: no edge for > [0xFE6E] = 154 counts of the 1/1024 s timer 0x012F (150 ms), or 0x0344 outside [0xFE5C] = 1200 .. [0xFE5E] = 1861 ticks; BP byte 0x07E3 from 0x0344 at 0x80EE | FACT (code 126 = BARO) |
| hsi:3 | 0x570A, only when R9C.2, which is set only when [0xE6F2] = 7 (0x2DF5-0x2E03, 0xAA52-0xAA60); 0xE6F2 = 0 | a timed input of a configuration not used here | FACT: **unused on T4J1** |
| hsi:4 | not dispatched; its level is debounced into Rd0.4 (0x59E6 `ldb R50,Rb`, 0x59ED-0x5A01) | **A/C** request: KOEO 539 when Rd0.4 (0x449F-0x44A2) | FACT (level use); name INFERENCE (code 539) |
| hsi:5 | 0x66A8 → VSS byte 0x0473 | **VSS** (enabled by [0xDBBC] = 2) | FACT (CZAW0.md; trace-3 runs) |
| hsi:6 | 0x665F, counts against PIPsC × 16 | **CID** (always enabled, 0x21B4) | INFERENCE (A9L's CID shape, CZAW0.md) |
| hsi:7 | 0x51F6: on a rising edge (R8D.7 set) R50 = now − time of the last falling edge → 0x01EA (0x51F9-0x51FE); on a falling edge that **low time** is decoded against table 0xFDEA (±[0xFDFC] = 30 ticks): ≈213 → 0x5393 (clears Re4.3); ≈ 640/213/320/213/213/427 → fault index (0x52BC); **≈ 27 (0-57 ticks, ≤ 137 µs) → Re4.3 set (0x5249)**, otherwise Re4.3 cleared (0x5290). 213 ticks (511 µs) and 27 ticks (65 µs) are the EDIS module's running and key-on IDM pulses (512 µs, 64 µs; `ignition.rs` EdisParams, [DAI]) timed as LOW parts: the line rests high and pulses low (section 14.4) | **IDM**; KOEO 226 when [0xFF08] = 200 ≠ 0 and Re4.3 clear (0x44E2-0x44EB) | FACT (code 226 = IDM) |
| mask | 0xEF (prior run, hw-requirements `hsi_mask ef 21c0`) | | FACT |

Input port 0x0930 and BIDI bits 0-1 are debounced into Rd1 = (0x0930 << 2) | (R3 & 3)
(0x59D5-0x59E3; FACT):

| Bit | Rd1 | Use | Label |
|---|---|---|---|
| port_in:0x0930.0 | Rd1.2 | → R27.4 when [0xE6EF] ≠ 0 (= 0, off) (0x7F0C); KOEO 519 (PSPS) only then | FACT: unused on T4J1 |
| port_in:0x0930.1 | Rd1.3 | R28.6/R28.3 toggle (0xCC7E-0xCC9E), next to the LSO3 writer | role UNKNOWN |
| port_in:0x0930.2 | Rd1.4 | → Rbd.2 when [0xE790] ≠ 0 (0x7C2D) | role UNKNOWN |
| port_in:0x0930.3 | Rd1.5 | **octane**: spark + [0xEA8A] (0x2581-0x258A) and KOEO 341 when [0xEA71] = 1 (0x44D4-0x44DD) | FACT (code 341 = octane adjust) |
| port_in:0x0930.4 | Rd1.6 | → Rea.1 (brake on/off) only when [0xE6E8] ≠ 0 (= 0, off) (0x7B6F); KOER 536 is the BOO code | FACT: unused on T4J1 |

## 4. Outputs

### HSO
| Pin | Role | Evidence | Label |
|---|---|---|---|
| hso:0..5 | **injectors 1-6** (descriptor table 0x546A, 22 bytes each: `af 72 00 1n ...` set = 0x10+n, clear = 0x00+n) | §5 | FACT |
| hso:6 | Re8.7: cmd 0x16/0x06 (0x5877-0x588F), when [0xE7AC] = 1; OCC test code **564** toggles Re8.7 | **fan** (low-speed / electro-drive fan) | FACT (code 564 = EDF) |
| hso:7 | running (R2A.6 clear, 0x5899-0x58B3): **Re8.6** ([0xE7BF] = 1), the bit OCC code **562** (auxiliary fan) toggles; during KOEO (R2A.6 = the KOEO bit, set at 0x41A6) the routing swaps and HSO 7 carries Re8.5 (0x58B5-0x58CD) | fan 2 | FACT (routing); fan names from the codes INFERENCE |
| hso:8 | SAW (§1) | | FACT |
| hso:9 | one short pulse per PIP, table 0x544A (0x59 / 0xC9) | UNKNOWN (tach or module feedback, INFERENCE weak; CZAW0.md) | FACT that it runs |
| 0x2A | software timer (STO bit clock, 0x5934-0x5939) | | FACT |

### LSO (image R46, written to LSO at 0x5946 `ldb R2,R50`; BIDI image R47 at 0x5949)
| Pin | Role | Evidence | Label |
|---|---|---|---|
| lso:0 | OCC 552 (AIR bypass) only when [0xE722] = 1 (= 0); also written at 0x4977/0xA81F-0xA867 (AIR logic, R25.6) | AIR bypass, not fitted | FACT (code), fitted UNKNOWN |
| lso:1, lso:2 | OCC 621 / 622 (shift solenoids 1 and 2) only when R9C.2 ([0xE6F2] = 7); written at 0xB61D-0xB64C | SS1, SS2 | FACT (codes); not tested on T4J1 |
| lso:3 | Rbd.1 (0xCCA6-0xCCC5) | UNKNOWN | |
| lso:4 | on when [0xE718] = 1 and (not cranking and [0x037C] ≥ [0xE71A] = 9227, or TP R9A ≥ [0xE71C] = 34560) (0xD065-0xD083) | UNKNOWN (an air/load-driven switch) | FACT (logic) |
| lso:5 | **STO** (and MIL, as GUFB's `lso:5`) | R46.5 = R52.0 at 0x5834-0x583A; 0x4110/0x4118 set/clear it through Rdc.7/Rdc.6; code digits from the Rda shift register (0x57C5-0x5830) | FACT |
| lso:6 | set/cleared at 0xD035/0xD048 (Rea.2/Rea.3 timing with ECT, 0x0335, Rc7) and at 0x47DE | UNKNOWN (A9L-family WAC/thermactor slot, INFERENCE weak) | |
| lso:7 | **fuel pump** | on while 0x0128 (time since PIP, 1/1024 s) < 0x400 (0x99F8-0x9A08); OCC 556 | FACT |

### DUCE outputs (period table 0xD514; width = period × duty at 0xD587-0xD59C to 0x0942 + 4n)
| DCO | Period (raw) | Duty source (caller) | Role | Label |
|---|---|---|---|---|
| DCO0 (0x0940/0x0942) | 793 | Rbe (0xA7C9) | **ISC** (idle-air region 0xA6CB-0xA7C9; trace-3 §14) | FACT (path); role INFERENCE |
| DCO1 (0x0944/0x0946) | 1388 | Rd4 (0x9EB5) | **EVR** (KOEO 558 toggles DCO1, 0x4297) | FACT |
| DCO2 (0x0948/0x094A) | 27777 | [0x0120] (0xAA4E) | **CANP** (KOEO 565 toggles DCO2, 0x429E) | FACT |
| DCO3 (0x094C/0x094E) | 0 | on/off 0x0000/0xFFFF (0x58E8-0x58F4): running **Re8.5** ([0xE7AD] = 1; OCC code **563**, high fan); in KOEO Re8.6 | fan 3 | FACT (routing) |
| DCO4 (0x0950/0x0952) | 4166 | [0x0360] (0xCEC4) | UNKNOWN | |
| VFS 0x0963 | — | [0x0236] when Re7.4 (0x58FC) | UNKNOWN (constant on the bench, hw-requirements) | |

FORMAT GAP (for the build agent): `Pin` has no DUCE space, so ISC/EVR/CANP/DCO3 cannot be named
as pins; and the bench reads OCC outputs only from lso/bidi/port bits, so the OCC steps on Re8.x
(HSO 6/7, DCO3) and on DCO1/DCO2 cannot be modelled as written.

## 5. Injectors: sequential, six channels, two fuel banks, firing order 1-4-2-5-3-6

| Item | Value | Evidence | Label |
|---|---|---|---|
| Mode | **sequential**, one HSO per cylinder, once per cycle | descriptor per injector at 0x546A + 0x16 × (k − 1) (0x6F17-0x6F1E `sb2b R54,1; ml3b R98,R54,16; ad2w R98,546a`); prior run: HSO 0-5 set in the order 0,3,1,4,2,5 (hw-requirements item 3) | FACT |
| Firing-order table | **0xE569** (`[Rf4+0x7E1]`) = `01 04 02 05 03 06 07 08 ff`, indexed by the PIP position byte [0x0446+R56] (0x6ED3-0x6EE0, 0x7082) | ROM bytes; the run order 0,3,1,4,2,5 is this table minus 1 | FACT |
| Channel ↔ cylinder | ROM cylinder k → descriptor k − 1 → **HSO k − 1** (HSO 0 = cylinder 1 … HSO 5 = cylinder 6) | 0x6F17 | FACT (ROM numbering); that the ROM's numbering is Ford's cylinder numbering is INFERENCE |
| Fuel bank per cylinder | bytes **0xE561-0xE568** (`[Rf4+0x7D8+k]`) = `00 00 00 02 02 02 00 00`: cylinders 1-3 read pulse word **0x02D4**, cylinders 4-6 read **0x02D6** (0x6F22-0x6F2C `ldw R54,[R54+2d4]`) | `injector_banks = [0, 0, 0, 1, 1, 1]` | FACT |
| HEGO per bank | bank 1 (0x02D8 λ, 0x02D4 pulse) ← EGO1 ad:11; bank 2 (0x02DA, 0x02D6) ← EGO2 ad:4; bank 2 runs only when [0xE6F7] bit 1 (= 2) (0x8C8C-0x8CC8, 0x8FBC) | 2 HEGOs | FACT |
| While cranking | injection per PIP vs per cycle not read statically (prior hw-requirements run: CZAW0 keeps its pattern or fires all; not checked) | | open |
| Dead time | fn 0xE548 of Vbat×16 (0x032E), ×0x0D06 at 0x7C17 (CZAW0.md §5) | | FACT; role INFERENCE |
| Slopes | slope in use 0x0384 = [0xDE28] = 29360 ÷ f(0x05A8) (0x900D-0x902C, call 0x9775); high slope 0x0382 = 0x0384 × [0xDE26] = 19923 / 29360 (0x9046-0x9050); breakpoint [0xDDA6] = 671 → 0x0386; offset 0x0388 (0x9054-0x905E); used at 0x6C58-0x6CD1 | units not settled (0x05A8 is an ACT-driven word, trace-3 §5) | FACT (code, bytes); flow in lb/h: open |
| Stoichiometry | **14.64**: `ml2w R40,0x8BE4` at **0x8FCB** (`6d,e4,8b,40`), then `divw R40,[R16+2d8]` (λ) → fuel 0x038A/0x038C. 0x8BE4 = 35812 = 32768 × 16 / 14.64 (calc: 35812.0) | | FACT (immediate); the /16 is taken back by `shrdw R40,4` at 0x8FDC |

## 6. Self-test

| Item | Value | Evidence | Label |
|---|---|---|---|
| STI | **ad:11 below 559 counts** (Ree.7, §2a); also R4E.1 (set elsewhere, e.g. a link request) | 0x7A58-0x7A66 | FACT; FORMAT GAP: `self_test.sti` names a signal; here it is a band of an A/D line shared with EGO1 |
| STO | **lso:5** (R46.5); GUFB names the same bit `sto` with alias `mil` | 0x5834-0x583A, 0x4110/0x4118 | FACT |
| Code format | 3-digit BCD words (0x0158 = code 158) | `ldw R1a,158` at 0x441B; inline words after `scall 470c` | FACT |
| Digit order, fast mode | **[2, 3, 1]**: 0x2D30-0x2D3E `ldb R1a,R33; clrb R33; shlw R32,4; orb R32,R1a` when Rdc.0, the shape of ANY1's 0x250F-0x251A | listing | FACT (code shape); a run to confirm the pulse train is open |
| Codes of this run | buffer **0x06B2**, words, 0-terminated, at most 10 (0x4710-0x471F `cmpw R30,12`) | | FACT |
| Continuous-memory table | **0x2B1A**, 87 BCD words: 112 113 117 118 121 122 123 124 125 126 157 158 171 172 173 175 176 177 179 181 182 183 184 185 186 187 188 189 191 192 211 212 214 215 216 217 227 228 229 231 232 233 234 235 236 237 238 239 241 243 315 316 326 327 332 336 337 413 414 415 416 452 461 528 536 542 543 556 617 618 619 624 628 637 638 639 642 645 646 647 648 656 657 659 667 668 675 | read at 0x2E9B `ldw R3a,[R30+2b1a]`, index < 0x57 | FACT |
| Stored codes | bits at **0x07E7..0x07F1** (11 bytes), index i → byte 0x07E7 + i/8, bit i mod 8 (0x2E70-0x2E99); none → 111, or 512 when Rde.6 | | FACT |
| VIP | **R2A**: b6 = KOEO (0x41A6), b5 = KOER (0x2C76), b3 = KOER refused (0x2C93), b2 = 4 s after power-up (0x2BE8) | | FACT |
| KOEO entry | cranking flag Re1.7 set (engine stopped) and Ree.7 (STI) and not R2A.4 → step table **0x2EAE**: 4187, 41CE, 43BF, 442F, 4211, 4588, 45AA, 45B8, 45D0, 45EC, 45F2, 2CCC (code output), 4611, 461A | 0x2C80-0x2C88 | FACT |
| KOER entry | not cranking, not underspeed (Re1.2), Ree.7, STI low ≥ 1 s ([0x01BF] ≥ 4), R2A.2, power-up timer [0x0125] ≥ 0x18 (6 s; the word 0x0124 counts 1/1024 s and wraps), not in drive (Re7.7, type byte 3), VSS [0x0473] ≤ [0xE740] = 10 → R2A.5, step table **0x2ECA** | 0x2C37-0x2C79 | FACT |

KOEO checks (FACT: code words, addresses and limit bytes; code names are Ford's list, INFERENCE):

| Step | Check | Code |
|---|---|---|
| 0x41D7 | ROM checksum 0x4202 list | 511 |
| 0x43BF-0x43D5 | ECT ch8: < 40 counts / > 935 / outside 63-717 | 117 / 118 / 116 |
| 0x43DF-0x43F5 | BP edges (§3) | 126 |
| 0x4400-0x4425 | MAF ch6 below 60 counts ([0xFE62] = 3840) passes; 60-979 counts: 159 (`jnc 4421` → `ldw R1a,159`); 980 and above ([0xFE68] = 62720): 158 | 159 / 158 |
| 0x4431-0x4447 | ACT ch9: < 40 / > 935 / outside 63-717 | 112 / 113 / 114 |
| 0x4461-0x448D | TOT ch0 (windows open in this cal) | 638 / 637 / 636 |
| 0x4491 | NDS: in drive (ch10 ≥ 512 counts → Re7.7, 0x79C8-0x79F0) with [0xFEEA] = 1 | 522 |
| 0x449F | A/C: HSI 4 high | 539 |
| 0x44A6 | TR ch10 window (type byte 6 only; off) | 654 |
| 0x44C5 | PSPS ([0xE6EF] = 0: off) | 519 |
| 0x44D4 | octane port 0x0930.3 high | 341 |
| 0x44E2 | IDM not seen (Re4.3 clear) | 226 |
| 0x44F0 | VPWR ch2 < 200 counts | 513 |
| 0x44FA-0x4510 | TP ch7: < 80 / > 990 / outside 145-265 | 122 / 123 / 121 |
| 0x4211 (OCC, ch3 change ≥ limit at [0xFD2C + 0x27A + offset]) | LSO0 (552, only [0xE722] = 1; limit 0), **LSO7 fuel pump 556 (30 counts)**, **Re8.7 → HSO 6 fan 564 (36)**, **Re8.5 563 (36; on HSO 7 during KOEO)**, **Re8.6 562 (15; on DCO3 during KOEO)**, **DCO1 EVR 558 (20)**, **DCO2 CANP 565 (30)**, LSO1 621 / LSO2 622 (R9C.2 only; limit 0) | |
| 0x4588 / 0x45AA | pump on: FPM (ad4 carry, Ref.5) must be set, else 543; pump off: must be clear, else 542 | 543 / 542 |
| 0x45B8-0x4604 | EPC check on 0x0286 (ch5) after `call bb60`; **not run on T4J1**: 0x45B8 `jnb B2,R9c,460c` skips it while R9C.2 is clear ([0xE6F2] ≠ 7) | 624 / 625 |

KOER codes logged by 0x473F-0x4C9E (for the record): 998, 112/113/117/118/122/123/158/157 (from
R22/R23 flags), 412/411 (RPM 0x0032 vs [0xFDA2]/[0xFDA6] = 1000), 159 (MAF 150-400 counts), 116,
636, 121, 114, 173/137/172/136 (HEGO rich/lean per bank), 314/311/317 (thermactor), 213 (SAW),
332/337 (EGR), 538/129/167/225 (dynamic response: rpm, MAF, TP, knock), 536 (BOO), 521 (PSPS),
543, 632 (O/D cancel switch), 090.

## 7. Dashboard readings (RAM)

| Role | RAM | Form | Evidence | Label |
|---|---|---|---|---|
| rpm | **Raa (0x00AA)** word, × 0.25 rpm | | CZAW0.md §2 (7992 at 2000 rpm, prior run); trace-2 | FACT |
| cranking | **Re1.7** | §8 | 0x76C5 set, 0x76B1 clear | FACT |
| underspeed | **Re1.2** (also the fixed-10° SAW mode) | §8 | 0x7702 set, 0x76FE clear | FACT |
| ect_f | **Rad (0x00AD)** signed byte, 2 °F | from ch8 via 0xDBA6 (0x77A3-0x782A) | FACT; scale INFERENCE (A9L) |
| act_f | **Rae (0x00AE)** signed byte, 2 °F | from ch9 (0x776E-0x778D) | FACT; scale INFERENCE |
| ECT at start (tcstrt) | **Rac (0x00AC)** | latched (trace-3 §0 runs); used by 0x7662 | FACT (prior run) |
| vbat | **0x032E** byte, Vbat × 16 (1/16 V) | 0x7BB1-0x7C03: ([0xE6F4] = 0x2800 << 16) / VCAL, clamped 0x4189-0x8DFD, × [0xE6EC] = 0xB32C >> 16, × ch2 >> 16, << 3: at VCAL and ch2 both 512 counts this is 0xDF = 223 = 13.94 V, so **0.02722 V per count** of ch2 at VCAL 512 (calc), ANY1's value | FACT (code, bytes, calc); 1/16 V INFERENCE |
| bp_inhg | **0x07E3** byte, 1/8 inHg | from 0x0344 at 0x80EE; 239 at 159 Hz (trace-3 prior run) | FACT; scale INFERENCE |
| maf | **0x031C** word (curve 0xD9A6 output, 0x695D) | 0.3168 kg/h per count is A9L's | FACT; unit INFERENCE |
| spark_adv | **0x0554** signed word, quarter-degrees, after the clamp [0xEA51] = 0 .. [0xEA52] = 200 (0x6766-0x6798) | CZAW0.md §3 | FACT |
| pw (bank 1 / 2) | **0x02D4 / 0x02D6** words | 0x6D1B; read per injector at 0x6F2C | FACT for address; µs scale open |
| lambse1 / lambse2 | **0x02D8 / 0x02DA** words, λ × 32768 | closed loop 0x8DD2-0x8DED; open loop 0x8AB9-0x8ABD stores both; `sb2w R38,8000` at 0x8B4E | FACT; scale INFERENCE (A9L) |
| closed_loop | **!Re2.4** (Re2.4 set = open loop at 0x895D; cleared at 0x8AE9 on the closed-loop path) | §8 | FACT |
| load | **0x031E** word, 1/32768 | = [0x037E] × 32768 / [0xDDAA] (0x95E9-0x95FF) | FACT; scale INFERENCE |
| tp | R9A word (TP above closed × 64, trace-2) | | FACT (prior run) |
| vss | 0x0473 byte | | FACT (prior run); unit UNKNOWN |
| time since start | 0x00C7 byte, 1 s, counts while Re1.7 is clear (timer 0xD39D) | | FACT |
| synced | none: no signature-PIP sync flag identified for EDIS (CID path not traced) | | open |

## 8. Phase: crank, underspeed, closed loop

Crank and underspeed, 0x7688-0x7705 (FACT, listing and bytes). The thresholds are functions of ECT
(Rad), not scalars as on ANY1, but both functions are flat in this calibration:

| Flag | Rule | Bytes | Label |
|---|---|---|---|
| Cranking set | not cranking and Raa < [0xEF86] (`[Rfa+42]`) = 600 (**150 rpm**) | 0x76BF-0x76C5 | FACT |
| Cranking cleared | Raa > fn **0xF140**(Rad) → 0x05D2 (flat **1800 = 450 rpm**), [0x043F] ≥ 8 and Rb1 ≥ [0xEF82] = **4** PIPs | 0x768E-0x76B1 | FACT |
| Underspeed set | Raa < fn **0xF158**(Rad) (flat **1200 = 300 rpm**), and always while cranking | 0x76E7-0x76F3, 0x7702 | FACT |
| Underspeed cleared | Raa > fn 0xF158 + [0xEF84] = 1400 (**2600 = 650 rpm**) | 0x76F5-0x76FE | FACT |

Fixed 10° SAW while Re1.2 (CZAW0.md §3). Fuel pump: lso:7 while time since PIP 0x0128 (1/1024 s,
cleared by the PIP handler at 0x632D) < **0x0400 (1 s)**, immediate at 0x99FD.

Closed-loop chain, 0x88ED-0x895B, in ROM order: **Red.0** is cleared at 0x88ED and set at 0x8948
by the first test that fails; then 0x894B: Red.0 or **Ref.1** → open loop (Ref.1, 0x7B57-0x7B65: set when KAM byte **0x07E4** has bit 1 and, with two HEGOs ([0xE6F7] = 2), bit 0 too. Bit 1 (0x7AD7-0x7AF5): bank 1's λ 0x02D8 sat at a clip ([0xDE00] = 24576 or [0xDDFE] = 40960) for [0x04C0] (1 s timer while R27.7) ≥ [0xE7C8] = 60 s; bit 0 the same for bank 2 (0x02DA, [0x04C1], 0x7B05-0x7B54). Each bit also skips its bank's closed loop (0x8C94, 0x8CB6). A KAM fault clears 0x07E4 (0x5569), so a fresh KAM starts with Ref.1 clear); [0x04E9] < [0xDDD2] = 0
→ open (cannot fail: the limit is 0); otherwise the closed-loop path 0x8AE3. Open-loop path sets
Re2.4 (0x895D). Flag roles below are FACT where a writer is cited, else INFERENCE:

| # | Test (open loop when …) | Addr | Writer / meaning |
|---|---|---|---|
| 1 | R24.0 set | 0x88F0 | WOT: TP R9A > [0xEF52]+[0xEF4E] (0x772C-0x7747, Rd6 = 1); `reason throttle` |
| 2 | Re4.2 set | 0x88F3 | 0x9EC1-0x9F21 (only when [0xE70C] = 1): set at 0x9F15 when a coil's fault counter is at its limit, byte 0x0187 / 0x0188 against [0xFF11] / [0xFF12] = 100, 0x0189 against [0xFF13] = 100 with more than 4 PIPs a cycle ([0xE6F6] = 6), 0x0194 against [0xFF1E] only with 8; else cleared (0x9F1A). These are the counters of codes 215, 216, 217, 238 (0x0166 + code index 33, 34, 35, 46 of 0x2B1A): the PIP handler counts a spark with no IDM pulse since the last into byte 0x0200 + coil (0x65A6-0x65E5, Re0.4 set by the IDM handler at 0x5215), the 1 s check 0x3C6E-0x3C8D compares each with its limit, and the fault counter 0x404B raises the code's counter by [Rfe + index + 0x21B] on a fault pass (down by 1 otherwise) and stores the code at [Rfe + index + 0x1C4]. The coil's cylinder word (0xE710-0xE714: 1 and 5, 4 and 3, 2 and 6) goes to 0x052A and those two injectors are skipped (0x6EF6-0x6F03): a failed coil; `other`. Run: clear with every coil sound (test `t4j1_chain_guards_are_the_roms`); with one of the plant's coils open the counter passes 100 within 1 s, the code (215, 217 or 216) is stored and Re4.2 set (test `t4j1_an_open_coil_cuts_its_pair`) |
| 3 | Ref.2 clear | 0x88F6 | warm-up timer 0x7662 (0x8805-0x8812): start ECT Rac ≥ [0xE6E9] = 85 (170 °F): ≥ 10 s since start ([0xDDCD]); Rac > [0xE6EA] = 28 (56 °F): ≥ 50 s ([0xDDCE]) and [0x00C8] ≥ 0; else [0x00C7] ≥ 0 and [0x00C8] ≥ 2; `warm_up` |
| 4 | R25.6 clear | 0x88F9 | 0xA7F3: always set when [0xE722] = 0 (no thermactor); `air` |
| 5 | Re7.2 set | 0x88FC | 0x8678: limiter on word 0x0290 (output-shaft/vehicle speed) above [0xEF54..0xEF5C] = 40000 (never on this cal); `limiter` |
| 6 | R9D.4 set | 0x88FF | 0x63CC: RPM limiter active in the PIP handler; `limiter` |
| 7 | R4D.3 set | 0x8902 | 0x63D4: injection cut by the RPM limiter; `limiter` |
| 8 | R24.3 set | 0x8905 | 0xD34D: VSS 0x0473 > [0xDDEA] = 255 (cleared below [0xDDEB] = 255); `other` |
| 9 | Re9.1 set | 0x8908 | 0x8886: ECT in ([0xDDD6] = 0, [0xDDD7] = 60), [0x0131] ≥ [0xDDD8] = 40, Ref.2; `other` |
| 10 | Rec.6 and [0x0138] ≥ [0xDDDE] = 0 | 0x890F | Rec.6 set at 0xD2A5 when 0x0320 ≥ fn 0xDF8A(ECT) (flat 33751), cleared at 0xD2B4 below it less [0xDDE0] = 983; 0x0320 is written at 0x8583 and with [0xE6EE] = 1 follows Load 0x031E (0x855B-0x8562; run: within 1 %, peak about 19300 at full throttle), so never set on this calibration; `high_load` (FACT) |
| 11 | Rec.4 and [0x0138] ≥ [0xDDDF] = 32 (4 s) | 0x8918 | Rec.4 cleared at 0xD2D6, set at 0xD2DF when Reb.2 (0x0320 ≥ fn 0xDFA6(RPM), 0xD2B7-0xD2D3, hysteresis [0xDDE0]) and R26.2 (ECT Rad ≥ [0xDDD3] = 90 for [0xDDD4], timer 0x013A, 0x8818-0x8844); run: set 4 s into full throttle, the loop opening 4 s later; `high_load` (FACT) |
| 12 | Rec.0 and [0x0138] ≥ [0xDDE8] = 0 | 0x8921 | Rec.0 cleared at 0xD31F, set at 0xD333 when R29.0 (Load ≤ fn 0xDFC2(RPM) = 1409 flat, cleared above it plus [0xDDE6] = 492), R29.1 (road speed ≥ [0xDE3F] = 0: always) and [0x012E] ≥ [0xDE3E] = 0 (always): light load, as on an overrun; run: clear at idle (Load about 5400) and at full throttle; `low_load` (FACT) |
| 13 | Rb0 < [0xDE47] = 36 | 0x892A | Rb0 counts PIPs (0x645C), cleared at 0x99AB; `pips` |
| 14 | R48.4 and [0x0130] > [0xE74B] = 120 | 0x8931 | R48.4 cleared at 0xD21E, set at 0xD236 when Rad > [0xE6E9] = 85 (170 °F), closed throttle (Rd6.7), not in drive (Re7.7) and R24.1 (RPM below fn 0xD1FA × 32 + [0xE706]); timer 0x0130 (1 s, Re8.1 up / Re8.0 down) stops at [0xE74B] + [0xE74C] = 120 (0xD23F-0xD256), so the guard (above 120) never opens the loop on this calibration; run: R48.4 set at the warm idle, 0x0130 = 120 and closed loop after 160 s; `closed_throttle` (FACT) |
| 15 | [0x0132] > [0xDDE9] = 255 | 0x893E | timer 0x0132 (1 s while Ref.3); `other` |

([0x0138] is a 1/8 s timer, entry 0xD407.) Closed loop proper (0x8AE3-0x8B47, 0x8C8C-0x8DED):
per-bank λ ramps on 0x02D8/0x02DA from Ree.1 (Rea.7/Reb.7). Open-loop λ: table 0xE174 minus
startup 0xE124 (0x89B9-0x8A4D); WOT λ: 0xE0D4 when Ref.2 and R26.2 (0x89B1-0x8A4F): the cell at RPM
(fn 0xDFDE) and 0x0320 (fn 0xDFF6) × fn 0xE08A(ECT) × fn 0xE00E(ACT) × the ramp 0x015A (all 1.0
warm) to Lambse1/2 (0x8A4F-0x8ABD). The table's high-load, high-speed cells are below 128 (its
last row 102 × 7, 96, 83, 83; trace-2's "all 128" is wrong): run, test
`t4j1_full_load_mixture_is_its_wot_table`: at wot-pull's L19 point the module asks λ 0.742 and
the plant delivers 0.749; with every cell at 128 it asks 1.000.

## 9. Limits, idle, stoichiometry, KAM

| Item | Value | Evidence | Label |
|---|---|---|---|
| PIP-period floor | [0x0552] ← [Rf0 + 0x0E + (PIPsC − 4)] = **[0xD9A2] = 1282 ticks** (3.077 ms, **6500 rpm** at 3 PIPs/rev); shorter PIPs dropped (0x6341-0x634E) | 0x8284-0x8299 | FACT |
| RPM limiter | [0x04E6] / [0x04E8] = period of the pair picked at 0x8707-0x8751 from [0xEF5E..0xEF6C] (Raa units): hot (Rad > [0xEF72] = 125, 250 °F, and [0x03C1] bit 1) **28000 / 13200** (7000 / 3300 rpm), then 28000 / 17200, **28000 / 28000** (neutral), **24000 / 28000** (in drive, Re7.7): cut when both periods < [0x04E6] (0x63B0-0x63D7), Re7.0 above [0x04E8] (0x6387-0x6393) | | FACT (bytes, code); which pair applies when and the cut pattern: open (run) |
| Spark clamp | min [0xEA51] = 0, max [0xEA52] = 200 (50°) | 0x6766-0x677D | FACT |
| Multi-spark | [0xEA50] = 0 (off) | CZAW0.md | FACT |
| Stoichiometry | **14.64** | §5, 0x8FCB | FACT |
| Desired idle | R40 sum: ECT adders fn 0xDA5E/0xDA6E (0 above Rad 88/95 = 176/190 °F, 33/50 below 140/150 °F), ACT fn 0xDA7E (flat 0), floor fn of 0x0145; bases [0xE74E] = 88 (neutral) / [0xE752] = 69 (drive), [0xE750] = 106 / [0xE754] = 75 when R2E.1; A/C adder [0xE75A] = 13 / [0xE75C] = 6 (0x9FD5-0xA1CF); 0x015C = RPM/16 (trace-3 §17) | prior run: 0x015C = 66 warm (1056 rpm), taken with ad10 (NDS) not set, i.e. at the bench default, which at ≥ 512 counts this ROM reads as in drive | FACT (bytes, code). Run (test `t4j1_desired_idle_is_the_roms`): the base words are R40 units of 8 rpm, 0x015C = R40 / 2 (RPM / 16): warm in neutral 0x015C = [0xE74E] / 2 = 44 (704 rpm); the after-start adder fn 0xE8F0(Rac) (38 at a hot start, 50 at a cold one) holds while Rc7 < [0xE766] = 25 s (0xA082-0xA090), then 0x015C falls through the filter 0x0158: 63 (1008 rpm) 5 s after a hot restart, 85 (1360 rpm) 5 s after a −7 °C start |
| KAM | reset clears **0x0016-0x0727** (0x203E-0x204B `cmpw R14,728`) and nothing above it, so KAM = **0x0728..0x08FF** (RAM ends at 0x08FF; 0x0900 up is the DUCE/ports). It holds BP 0x07E3, the HEGO-fault byte 0x07E4, stored codes 0x07E7-0x07F1 (cleared with 0x07E7-0x0849 by 0x4104 on a KAM fault), and the KAM signature 0x07DC = 0xAA, 0x07DD = 0xC6, 0x0858 = 0x75 checked at 0x552D-0x553D (R7C = 0x0856; a mismatch sets R28.7 and Rde.6 and clears 0x07E4, 0x5551-0x5569); R2A and 0x04F9 are kept across a reset (0x2036, 0x205E) | | FACT |
| Transmission type | 0xE6F1 = 3 (NDS used, TR and shift-solenoid tests off; 0xE6F2 = 0) | §1, §6 | FACT (bytes); "automatic with NDS, transmission control not in this module" INFERENCE |

## 10. Engine facts the ROM implies (for the engine/1 and vehicle/1 files)

| Fact | Value | Evidence | Label |
|---|---|---|---|
| Cylinders | 6 | PIPsC 0xE6F6 = 6; 6 injector channels | FACT |
| Firing order | **1-4-2-5-3-6** | table 0xE569 | FACT (ROM numbering) |
| Banks | cylinders 1-3 on fuel bank 1 (EGO1, ad:11), 4-6 on bank 2 (EGO2, ad:4) | 0xE561-0xE566 | FACT |
| Displacement | **≈ 3.80 L**: load divisor [0xDDAA] = 7169; Load = air × 32768 / 7169 here (A9L/ANY1: × 8192 / Engdisp). With ANY1's 0.0882816 cm³ per count per cylinder (ANY1.md §11.2) and 0x037E in units 4× A9L's Archg, 7169 × 0.0882816 × 6 = 3797 cm³. Check on prior runs (trace-3: Load 3889 at 2500 rpm, MAF 230 counts; 4255 at 800 rpm, MAF 110): MAF curve × 0.3168 kg/h at 1.225 g/l gives 3.83 L and 3.75 L | | INFERENCE (units are A9L's; the factor 4 is read from the code shape, not proven) |
| Aspiration | **not settled**. For NA: the WOT λ, open-loop λ and HEGO tables' load axes top at 1.05; no MAP input or boost actuator found. Against: base spark 0xEB9D keeps distinct cells in its load rows 1.2 and 1.4 (row 8 col 0 = 0, falling from row 6), `spk_load5` and `mbt_load6` reach 1.6, lso:4 switches on above air word 0x037C = [0xE71A] = 9227 (load ≈ 1.29 by the divisor) or TP ≥ [0xE71C], and the MAF curve gives 28 % more flow per volt than ANY1's 4.0 (16384 → 2087 against 1632) | | FACT (bytes); the reading is open. It decides NA 3.8 or supercharged 3.8 for the engine file and whether the plant's missing boost model matters |
| Knock sensor | present: KI enabled ([0xEA6F] = 1), KOER 225 | §3 | FACT (enable); hardware INFERENCE |
| Ignition | EDIS-6, SAW on hso:8, no selector | §1 | FACT |
| Injector flow | not settled (§5 slopes; units open) | | open |
| Transmission | automatic with an NDS input (type byte 3); KOER refuses in drive | §6, §9 | INFERENCE |
| Vehicle | ledger [application.all]: Ford Thunderbird 3.8, 1994-95, US (S-MS, S-CT) | ledger | FACT (sources), not from the ROM |

No existing engine file is this engine (the three are the 302 HO, the Cologne 4.0 OHV and the
Cosworth BOA 2.9), so a new `engine/1` file is needed (3.8 L V6, firing order and banks from §10);
the ROM gives no bore, stroke, compression or valve data.

## 11. What a [bench] for KOEO "111" needs (from §3, §6; for the build agent to run)

- A/D: ad11 **< 559 counts** to request self-test (STI), e.g. 500 (band 428-558: STI low, HEGO
  "lean" bit); ad7 TP 145-265 (e.g. 180); ad6 MAF < 60 (e.g. 16; 60-979 gives 159); ad10 NDS < 512 (e.g. 256); ad2
  VPWR ≥ 200; ad8/ad9 63-717 (512 is fine); ad4 must follow the pump: ≥ 559 while lso:7 is on,
  < 559 while it is off (542/543); ad3 OCC must rise ≥ 30 / 36 / 36 / 15 / 20 / 30 counts when
  lso:7 / Re8.7 (hso:6) / Re8.5 (hso:7 in KOEO) / Re8.6 (DCO3 in KOEO) / DCO1 /
  DCO2 switch.
- HSI: hsi4 (A/C) low; hsi7 IDM low time ≤ ~57 ticks (≤ 137 µs) before step 0x442F. Corrected by
  run (section 14.4): a square wave cannot do it (3700 Hz loses edges and clears Re4.3 again, 3800 Hz
  and above trips the watchdog); the EDIS key-on pulse, 64 µs low every 262.144 ms, does. hsi2 BP
  edges every 1200-1861 ticks (2.88-4.47 ms: a 112-174 Hz square, both edges counted), never 150 ms
  without an edge.
- Port 0x0930.3 (octane) low.
- Format: STI as an A/D band, FPM as an A/D band on the EGO2 line and DCO pins were already in the
  format (VET1's profile); OCC outputs on HSO pins, an IDM pulse train on the bench and an EDIS IDM
  line resting high were added for T4J1 (section 14.4). EVP (ad12) must be 18-511 counts or KOEO
  posts 335 (section 14.2), which this static list missed.

## 12. [plant] summary for the build agent

- `injector_banks = [0, 0, 0, 1, 1, 1]` on inj1..inj6 = hso:0..hso:5 (FACT, §5); `pips_per_rev = 3`.
- `driven_hsi`: pip, bp (KOEO 126 and the BP byte), vss, idm (KOEO 226); ki and cid optional
  (whether sequential phasing needs CID: open).
- `driven_ad`: vcal 1, vpwr 2, occ 3, ego2/fpm 4, maf 6, tp 7, ect 8, act 9, nds 10, ego1/sti 11;
  ch0 TOT (windows open), ch5 EPC feedback and ch12 EVP read but not needed to run.
- `[plant.inputs]`: `maf_vcal_ratio = 10240` (0x2800 at 0x6903, FACT); `vpwr_volts_per_count =
  0.02722` at VCAL 512 (0x7BB1-0x7C03, calc §7); VCAL 512 counts (bench value, INFERENCE); NDS neutral 256 / in gear 512 (threshold 512 at 0x79CC, FACT); EGO: lean ≥ 856,
  rich 559-855 with STI open and the pump monitor high (INFERENCE direction, FACT bands).
- `[plant.ignition]`: `output = "saw"` (hso:8), no `selector`, no `edis_from`, `pips_per_cycle =
  "scalar.pipsc"` (0xE6F6).

## 13. Open after the static trace (each is closed or narrowed in section 14)

1. **STI on ad:11.** Confirm with a KOEO run: ad11 at 500 counts starts KOEO, at 700 does not;
   and that the census runs (ad11 = 200) were in self-test. Decide how the format names an STI
   that is an A/D band shared with EGO1 (format gap).
2. **EGO direction and bands.** ego_pairing-style run: ad11 at 900 vs 700 counts (STI open) moves
   bank 1 (0x02D8, inj 1-3) which way; ad4 at 900 vs 700 with the pump on moves bank 2. Expected
   (INFERENCE): ≥ 856 = lean (enrich).
3. **FPM on ad:4** and the 542/543 steps: the bench and the plant must make ad4 follow lso:7 across
   559 counts, while running too (0x2F79-0x2FC2 faults after 1 s of disagreement).
4. **KOEO pass ("111")** with §11's inputs; the OCC model for Re8.7/Re8.5/Re8.6 (HSO 6/7, DCO3) and
   DCO1/DCO2 (format gap); the IDM low time that sets Re4.3 (≤ 57 ticks by the table; check a
   100 µs half-period square passes and a 250 µs one (ANY1's 2 kHz) fails); BP half-period window 1200-1861 ticks.
5. **Fast-mode digit order** [2, 3, 1] on lso:5 (shape is ANY1's; pulse timing 0x0823/0x0341/0x8B0B
   words at 0x57FC-0x5815 not converted to ms).
6. **Pulse-width scale**: HSO 0 high time against 0x02D4 (and the dead-time 0x0388/fn 0xE548 term)
   at 2-3 speeds; then the injector flow in lb/h from a steady state (as ANY1.md §11.1), since the
   slope words 0xDE28 = 29360 / 0xDE26 = 19923 and the ACT-driven divisor 0x05A8 have no unit yet.
7. **Displacement check**: Load 0x031E against MAF and rpm at 2-3 steady points to confirm 3.80 L
   (7169 with the ×4 air unit) rather than another reading of the divisor.
8. **Desired idle in rpm**: the units of the base words [0xE74E] = 88 / [0xE752] = 69 (and the
   R2E.1 pair) against 0x015C at warm idle in neutral and in drive (prior run: 1056 rpm warm).
9. **RPM limiter**: which pair of [0xEF5E..0xEF6C] applies in neutral / drive / hot, and the cut
   pattern (R4D.3 skips injection; Re7.0 above [0x04E8]); expected 7000 rpm neutral, 6000/7000 in
   drive; the PIP floor gives 6500 rpm, so the 7000 rpm values may never act (INFERENCE).
10. **CID**: whether the plant must drive hsi:6 for the sequential phase (injection ran with PIP
    only in prior runs; cylinder phase vs PIP not checked).
11. **Cranking fuel pattern** (all channels per PIP or the running pattern).
12. The roles of lso:3, lso:4, lso:6, DCO4, port 0x0930.1/.2: harness facts beyond the codes found
    (HSO 7 / DCO3 routing is settled in §4).
13. **Closed-loop timing**: the chain's Rec.6/Rec.4/Rec.0 windows and R48.4 writer were not
    traced; a hot-start run gives when Re2.4 clears (ANY1's closed_loop run shape).
14. **NA or supercharged 3.8** (§10 Aspiration): the evidence points both ways; a WOT run (load
    reached at full MAF, what lso:4 does) and the vehicle sources must decide which engine file.
15. **Vehicle facts not in the ROM**: transmission model, VSS pulses per mile, bore/stroke,
    compression, injector part.

## 14. Runs that closed the open items

Every run is `emulator/target/release/eec-bench` on T4J1.BIN, driven by the Python in `tools/`
(`tb.py` holds the bench inputs: the section 11 A/D values, ad11 500 counts). A run log holds the
requests (`>`) and the responses (`<`). `koeo_var.py` runs the built-in KOEO routine on the bench
with one `[bench]` value changed in a scratch copy of the strategy folder (the change is the log's
first line) or with A/D values set first.

### 14.1 Addresses aligned with VET1

`tools/` holds no listing; the alignment was made with `edis-native/tools/align.py`, its base
registers set to VET1's (one side) and T4J1's (the other), on VET1's and T4J1's walked listings:
6047 of T4J1's 12709 listing lines aligned. Roles taken from it (FACT where the T4J1 code at the
site was read, INFERENCE where only the alignment names the role): Putmr 0x0124 (0x2C4E), Tslpip
0x0128 (0x99F8), the pump compare 0x99FD, Tkyon2 [0xEFBC] (0x78DF-0x78E3), Vpiptm [0xFDFE]
(0x5259-0x5262), Check_Timers 0x7662 (CThigh 0xE6E9, CTlow 0xE6EA; the timer list at Rf4 + 0x45 =
0xDDCD from 0x8808), APT Rd6 and WOT R24.0 (0x7709-0x774E), Ectcnt 0x043F (0x76A5), Synflg R2E.6
(0x66A1), KAM fault R28.7 (0x5551), warm-up R25.1 (0x92E9-0x92FF, the shape of VET1's
0x3FC8-0x3FDD), Load 0x031E (0x95FF), MAF 0x031C (0x695D); and by operand counts Fmem R9e (VET1's
Rde at 18 sites), Lugtmr 0x0131 (VET1's 0x0135 at 4), Iscflg 0x015D (12), Ldflg Re9.1 (VET1's Re5).
VET1's chain timers 0x0134/0x0135/0x0136/0x013C sit 4 bytes higher than T4J1's 0x0130/0x0131/
0x0132/0x0138.

### 14.2 KOEO on the bench

| Run | Inputs | Codes (fast block) | Settles |
|---|---|---|---|
| `koeo_raw_idm0`, `koeo_raw_idm2000` | bare bench (no OCC model), ad11 500, IDM none / 2 kHz | buffer 0x06B2: 226, 556, 564, 563, 562, 558, 565; R2A = 0x44 | KOEO starts at ad11 500 counts; the OCC codes of section 6 |
| `koeo_ad11_200`, `_427`, `_429`, `_558` | ad11 at those counts | R2A = 0x44, KOEO | STI below 559 counts (FACT) |
| `koeo_ad11_559`, `_700`, `_900` | | R2A = 0x04, no self-test | none at 559 and above (FACT). The census runs held ad11 at 200 counts: a self-test request; with the engine running KOER needs more (section 6), so whether they ran in self-test was not checked |
| `koeo_bench` | the ledger's `[bench]` | 111, 10, 111 (slow 111 111 10 111 111) | KOEO passes |
| `koeo_occ_no_fp`, `_edf`, `_fan2`, `_hedf`, `_evr`, `_canp` | one output left out of `occ_outputs` | 556, 564, 563, 562, 558, 565 | each OCC step; during KOEO HSO 7 carries Re8.5 (563) and DUCE 3 Re8.6 (562) |
| `koeo_no_idm` | IDM low time 1200 states (100 ticks) | 226 | the IDM step |
| `koeo_raw_idm3000`, `_3700` | square waves | 226 | 0x01EA reads 56-57 ticks at 3700 Hz yet Re4.3 is set only part of the time: lost edges give non-matching times that clear it (0x5290) |
| `koeo_raw_idm3800`, `_3900`, `_4000`, `_5000` | square waves | none, watchdog resets (27-3238) | the HSI load stops the module |
| `koeo_idm_dai` | 64 µs low every 262.144 ms | 111 | the EDIS key-on pulse passes (the ledger's choice) |
| `koeo_ac_high` | `koeo_hsi_low = []` | 539 | A/C must be low |
| `koeo_no_fpm`, `koeo_fpm_high` | pump monitor 480 / 1000 counts always | 543 / 542 | the monitor on ad4 at 559 counts |
| `koeo_nds_512`, `koeo_tp_280`, `koeo_maf_60`, `koeo_evp_512` | ad10 512, ad7 280, ad6 60, ad12 512 | 522, 121, 159, 335 | EVP's KOEO window: scall 0x4720 at 0x4447 with the inline words 0x0110, 0xF160, 0xF15C, 335, 335; [0xF15E] = 0x04B0 (18 counts) and [0xF15C] = 0x8000 (512 counts) |
| `koeo_bp_slow`, `koeo_bp_fast` | BP half period 24000 / 14000 states | 126 / 126 | BP's window of 1200-1861 ticks (15700 states = 1308 ticks passes) |
| `koeo_engine` | the engine plant, key cycle, STI grounded | 111, 10, 111 | IDM passes with the line resting high; the plant mirrors the pump on ad4 (the off level, 480 counts, with LSO 7 off; EGO2 with it on). Taken again in the T4J1 profile review: before it the plant held a cold EGO2 (927-1000 counts) on ad4 whatever the pump did, KOEO sent 542 and the running check stored it |
| `key_on_engine` | the engine plant, key cycle, the key left at On 15 s | stored-code bytes 0x07E7-0x07F1 all 0 at 3, 6 and 15 s; ad4 480 counts, R46 = 0x60 (pump off) | the running check 0x2F79-0x2FC2 (1 s of the pump and Ref.5 disagreeing) stores nothing. Before the review 0x07EF.1 (code 542, table index 65) was set by 6 s |

### 14.3 Engine runs and the bench at speed

- `pw_1500`, `pw_2500`: HSO 0-5 high 1405 and 921 ticks = 2 x 0x02D4 + 0x0304 (488 and 246, with
  429): the pulse scale is 4.8 µs per count of 0x02D4/0x02D6 and 2.4 µs of 0x0304 (FACT). Load
  0x031E = 7884 at 1500 rpm and 4730 at 2500 rpm with MAF 0x031C = 159 (50.4 kg/h at A9L's 0.3168):
  air per intake 186.8 and 112.1 mg, so Load 1.0 is 776 mg per cylinder, 3.80 l at 1.225 g/l at
  both speeds (calc; INFERENCE through the MAF unit and the air density). This settles the
  displacement reading of section 10.
- `inj_flow`: the module's slope word 0x0384 = 36943 at 82 °F intake air (0x0382 = 25068, 0x0386 =
  297, 0x0388 = 141). The plant's injectors are fitted to what T4J1 asks for open loop at 20 °C
  (test `t4j1_fuel_asked_is_fuel_delivered`): 6.28 g/s below 9.22 mg a pulse and 4.262 g/s above,
  the two slopes in the ratio [0xDE26] / [0xDE28] = 19923 / 29360 (0.6786, FACT); the fit holds λ
  within 1.5 % of Lambse from 2 to 5.6 ms (INFERENCE: the module's own model stands in for the
  unsourced injectors, as for ANY1). With hotter intake air T4J1 divides by a smaller 0x0384
  (32306 at 35 °C: the ACT-driven word 0x05A8), asking for more fuel than Lambse; the plant does
  not model that term (open).
- `ego_11_700`, `ego_4_700`: at 1500 rpm with both sensors at 1000 counts the module drives both
  banks' λ to its clip 0.75 (it reads lean); 700 counts (the 559-855 band) on ad11 raises Lambse1
  alone (0.750 to 0.818 in 0.5 s), on ad4 Lambse2 alone: at and above 856 counts is lean, 559-855
  rich (FACT; `ego_inverted = true`).
- `eng_hot_start`, `idle_neutral`: hot start on the plant (88 °C, dyno 700 rpm, then free): closed
  loop at once, λ near 1 on both banks, idle settling at 730-750 rpm with the module's desired idle
  0x015C (RPM / 16) at 45, 720 rpm, warm in neutral (still falling then: 44, 704 rpm, once the
  after-start adder has gone, section 9) (FACT; the rpm unit of [0xE74E] = 88 is not
  needed: 0x015C is the module's own target). No stored code, R2E = 0xD0 (synced).
- `idle_neutral_rest_low`: the same with the plant's IDM resting low (before
  `[plant.ignition] idm_inverted`): the stored-code bit for table index 48 (0x0241, code 241) is
  set at 0x07ED.0 (FACT). The handler times LOW parts, so a rest-low line gives it the long gaps.
- `revlimit_neutral`: hot, free in neutral, full throttle: 0x04E6 = 0x04E8 = 1190 ticks (7000 rpm,
  the pair 28000 / 28000) and no cut; the plant's own limit (6400 rpm, its stand-in `max_rpm`)
  holds the engine first. The in-gear pair is 24000 / 28000 (cut 6000 rpm) by the bytes (section 9).
- `eng_no_cid` (tool `nocid.py`): `eng_hot_start` with the plant not driving CID (a copy of the
  ledger whose `driven_hsi` leaves cid out). The engine starts and runs: closed loop from the
  second sample, idle settling at 733-737 rpm, but R2E stays 0x00 (never synced), R2C.6 is set
  from 20 s, and the stored-code bit for table index 32 of 0x2B1A (code 214, Ford's "cam
  position sensor circuit failure", INFERENCE) is set at 0x07EB.0 (FACT for the bits). So CID is
  needed for sequential phasing and for a clean code memory, and the plant drives it.

### 14.4 What the runs changed in the format

- `[bench] occ_outputs` may name `hso` pins (`koeo_occ_no_edf`, `_fan2`).
- `[bench] koeo_idm_low_states`: the IDM heartbeat as a pulse train (`koeo_raw_idm*`,
  `koeo_idm_dai`, `koeo_bench`).
- `[plant.ignition] idm_inverted`: the EDIS model's IDM line rests high and pulses low
  (`idle_neutral_rest_low`, `idle_neutral`, `koeo_engine`).
- `[bench] fpm` on a channel the plant drives (ad4, EGO2): the plant writes the bench's `off`
  level while the followed output (LSO 7) is off and its EGO2 sensor while it is on, as section
  13.3 asks (`koeo_engine`, `key_on_engine`; VET1 the same). The ROM's bands would also let a
  stopped pump drop EGO2 one band (section 2a); with the engine stopped the HEGO bit is not read,
  so the off level stands in (INFERENCE: the board's network is hardware, UNKNOWN).

### 14.5 Aspiration and vehicle (decided as INFERENCE)

T4J1 and W4D2 (CZAW0-8c36ca25) are one strategy; W4D2 runs a 2.0 µs tick (CZAW0.md). Their
calibrations share the Load divisor [0xDDAA] = 7169, the slopes [0xDE26] / [0xDE28], LSO 4's
thresholds [0xE718] / [0xE71A] / [0xE71C] and the MAF curve 0xD9A6 at the same X with every Y in the
ratio 1.200 (3556 / 2964, 2087 / 1739: the tick ratio 2.4 / 2.0, so the same meter). They differ in
the transmission bytes (T4J1 [0xE6F1] = 3, [0xE6F2] = 0; W4D2 6 and 7: shift solenoids, TR and EPC)
and the rev limiter pairs. [MC] names W4D2 'T-Bird SC 3.8L'. In 1994-95 the Thunderbird's
automatics were the 4R70W, controlled by the engine module, and the M5R2 manual was the Super
Coupe's alone (S-WTB in the ledger). T4J1 controls no transmission, so it fits the manual Super
Coupe, the supercharged 3.8 (INFERENCE). Against: the WOT λ and HEGO load axes stop at 1.05.
The engine file is `emulator/definitions/engines/ford-essex-3.8-sc-1994.toml`, the vehicle file
`emulator/definitions/vehicles/ford-thunderbird-sc-manual-1994.toml`. The plant has no boost model,
so the engine runs as naturally aspirated: part load holds, full load does not (`routines_t4j1_wot_pull`).

### 14.6 Review runs (T4J1 profile review)

Each is a test in `emulator/tests/engine_t4j1.rs`; the runs are the tests' own (their stderr
prints the values quoted).

- `t4j1_desired_idle_is_the_roms`: the desired idle of section 9, at the routines' misses. The
  stall routine's L22 (5 s after the restart) reads 1255 rpm against the ROM's own 1008 rpm, above
  the routine's band; cold-start's L11 reads 1635 rpm against the ROM's 1360 rpm (the plant's
  cold idle, as ANY1).
- `t4j1_full_load_mixture_is_its_wot_table`: wot-pull's L19 λ is the WOT table's (section 8).
- `t4j1_koer_goose_at_its_own_prompt`: KOER (STI grounded at a warm idle) raises the idle to
  1600 rpm (0x015C = 100), lowers it to 992 rpm from about 63 s, checks |0x015C × 64 − 0x0104|
  against [0xFDA6] = 1000 (250 rpm) at about 73 s (0x4B51-0x4B6D: 411; the limit address comes
  inline as 0xF07A, resolved through Rfe at 0x456D-0x4584), prompts for the goose with a 0.4 s
  STO pulse at 75.4 s and logs 538 at about 91 s when no rise came. No goose: 172, 538. The goose
  (60 % for 1 s) from 1 s after the prompt begins: 172, 225 (225: knock not sensed on the goose; the plant drives no
  knock sensor). The koer routine's goose at about 66 s (written for ANY1's prompt) gives 411
  (the engine still coming down from it at the check) and 538 (none in T4J1's window).
- `t4j1_chain_guards_are_the_roms`: the guards of section 8 rows 2, 10-12 and 14 at a 160 s warm
  idle and through a full-throttle pull in second (ad4 stays at 559 counts and above with the
  pump on and EGO2 rich, and no code is stored).
- `t4j1_an_open_coil_cuts_its_pair`: Re4.2 (section 8 row 2) with each of the plant's three coils
  open at a warm idle. The plant's coils A, B and C are the ROM's codes 215 (cylinders 1 and 5),
  217 (2 and 6) and 216 (4 and 3).
- `t4j1_cranks_on_all_six_then_runs_sequential`: the cranking fuel pattern. While Re1.7 (cranking)
  all six injectors open together (31.9 ms at −7 °C, 37.5 ms at 20 °C, 200 rpm); once it clears,
  one injector per PIP in the firing order 1-4-2-5-3-6, before the CID sync (R2E = 0xD0 later).

### 14.7 Still open

- LSO 3, LSO 4, LSO 6, DUCE 4 and port 0x0930 bits 1-2: harness roles (the codes name none).
- The fast-mode pulse timings at 0x57FC-0x5815 in ms (the decoder reads them: 111 and single codes
  decode in the runs above).
- The hot-air fuel term (0x0384 against 0x05A8) in the plant.
- Vehicle facts not in the ROM: gear and axle ratios, tyres, mass, VSS pulses per mile.

## 15. Boost-build runs (boost-model.md B0, 2026-11-26)

Runs on today's naturally aspirated engine plant through the session API (the probe is
`research/05-hardware-io/anti-definition/probes/b0-probe.rs`, test `b0_t4j1`; output in
`runs/b0-t4j1.log`). FACT (run) unless marked.

- **LSO 4 (item 7).** Each built-in routine was replayed line by line, sampling R46 every 0.1 s
  of every `wait`. LSO 4 was never on in `koer`, `highway`, `city-drive`, `dyno-sweep` or
  `stall`. In `wot-pull` it was on from the full-throttle step (21.3 s) to the tip-out (47.3 s),
  switched by the TP term: R9A = 42176 at the switch (≥ [0xE71C] 34560), with the air term far
  below its threshold (0x037C = 2425 against [0xE71A] 9227). On the NA plant the air term never
  switches it.
- **WOT-reference air (item 9).** Hot (ECT 95 °C), held at 2000, 3000 and 4000 rpm, throttle
  100 %: 0x05C8 = 7427, 8057, 8057 with ACT 86 °C, and 7522, 8161, 8161 with ACT 81.7 °C. The ratio
  to the row-9 cell (165, 179, 179) is constant over rpm, so **0x05C8 = 0.90 × cell × 56 ×
  R14 / 32768**, in 0x037E's own units (Load 1.0 = 7169 ≈ cell 128 × 56), with the run's
  R14 / 32768 = 0.893 and 0.905 (the air-density ratio (460 + 100) / (460 + T °F) is 0.866 and
  0.876 there; the rest is the module's ECT and BP terms). This corrects `t4j1-rom.md` §2's "R38 =
  cell × 112 at R14 = 32768 (twice the air)": the factor two does not appear in the run. So the
  boost build's WOT reference in 0x037E's units is **0x05C8 / 0.90**.
- On the NA plant the module's WOT air 0x037E reads 3984-3506 (Load 0.56-0.49) against that
  reference of Load 1.29-1.40 at standard conditions: the gap the supercharger closes.

## 16. The supercharged plant against the ROM (boost-model.md B2, 2026-11-26)

T4J1 on its own engine file with the Roots blower, intercooler and SBS-vented bypass
(`definitions/engines/ford-essex-3.8-sc-1994.toml` `[boost]`). FACT (run) unless marked; the
tests named hold each number.

- **WOT load follows the ROM's reference** (`t4j1_wot_load_follows_its_reference`). Hot, on the
  dyno at full throttle for 8 s: 0x037E against 0x05C8 / 0.90 reads 0.913, 0.919, 0.943 and 0.960
  at 2000, 3000, 4000 and 5000 rpm (inside ±10 %), SBS on, Rec.6 set, the bypass shut. The plant's
  boost is 65-87 kPa and its torque 254-321 N·m over those points, against the published 12 psi
  (83 kPa) and 447 N·m (crank, at the top of the curve). The fit is the drive ratio 2.5 (inside
  2.4-2.6) and a leakage area of 9e-5 m² (INFERENCE, D8).
- **B2-R.** No source for the 1994-95 drive ratio or bypass schedule was found beyond those
  already cited; the D8 fit stands, labelled. 12 psi is consistent with the run.
- **The bypass follows vacuum and SBS** (`t4j1_bypass_follows_vacuum_and_sbs`). At 10 % throttle
  and 2500 rpm the bypass is open (at 20 % the manifold is at 93 kPa, too little vacuum to open
  it). It is shut at full throttle and 3000 rpm, and reopens within 0.3 s of a tip-out (MAP
  17.8 kPa). With [0xE71A..0xE71D] = 0xFF in the image, SBS stays off at 60 % throttle and the
  bypass follows vacuum alone within 0.15.
- **The injectors (researched 2026-11-26).** The 1994-95 SC's injector is Ford F4SE-B1A, Bosch
  0280150967, the EV1 "blue top" (a 1994-95 SC remanufactured listing:
  https://www.bigdawgdiesel.com/gas-injectors/reman-oem-fuel-injector-for-1994-1995-ford-thunderbird-3-8l-supercharged-vin-r/;
  Racetronix: https://www.racetronix.biz/product.asp?ic=0280150967 "Ford # F4SE-B1A", sold as
  36-38 lb/hr on n-heptane). SCCoA owners give Ford's manual as 35 lb/hr and one measured
  34.6 lb/hr; the 1989-93 cars had 30 lb/hr red tops
  (https://www.sccoa.com/forums/threads/94-95-fuel-injector-color-and-size.40557/). A Bosch table
  gives 359 cc/min at 3 bar, 4.23 g/s at Ford's 270 kPa across the injector
  (https://www-performanceparts.app.ford.com/download/pdfs/ProperlySelectingEFIComp.pdf). The
  engine file's `injector_flow` 4.262 g/s, fitted only to T4J1's own slopes (section 14), is
  within 1-3 % of that (35 lb/hr = 4.41 g/s, 34.6 = 4.36). INFERENCE (forum and vendor sources),
  but it agrees with the ROM.
- **Finding: the injectors run flat out above about 5000 rpm at full throttle.** Past the 1.05
  load axis of 0xE0D4 the module asks its last row, 83/128 = 0.648. On the dyno at full throttle
  (8 s, hot) the plant reads:

  | rpm | cylinder air g/s | injector open | λ / Lambse | torque N·m | power hp |
  |---|---|---|---|---|---|
  | 2500 | 109 | 38 % | 0.782 / 0.773 | 295 | 104 |
  | 3500 | 160 | 60 % | 0.712 / 0.703 | 322 | 158 |
  | 4400 | 203 | 84 % | 0.656 / 0.648 | 320 | 198 |
  | 5000 | 229 | 95 % | 0.655 / 0.648 | 316 | 222 |
  | 5445 | 247 | 99 % | 0.672 / 0.648 | 313 | 240 |

  The air at 4400 rpm is about what the rated 230 hp needs, so the plant's air is not the cause:
  with the ROM's 0.648 the real part also runs at 80-95 % from 4400 to 5000 rpm (INFERENCE).
  Above that each pulse is longer than the cycle, the next set lands while the pin is still high,
  and the pin drops only for a moment every other cycle. Until 2026-11-26 the plant counted those
  pulses by a width that no longer meant anything and delivered 16.9 g/s (λ 2.0, 236 N·m) at
  5445 rpm. It now counts an injector open 95 % of the last cycle or more by its open time,
  25.2 g/s against the 25.6 of six held open (`t4j1_full_load_mixture_is_its_wot_table`).
  An open time is counted per pulse begun in the cycle, so a bank fired twice a cycle (A9L) keeps
  each pulse's own fuel. On A9L the fix also moves one outcome: KOER run after the stall routine
  now ends with the bare separator, after a watchdog reset that happened before the fix too
  (`io-timing.md` §12.3).
- **The plant's torque is low.** 320 N·m at 2500-5445 rpm against the rated 447 N·m at 2500 (330
  lb·ft) and 230 hp at 4400 (373 N·m): with the air about right, the torque per gram of air is
  14-35 % low. Open for EP4 (the combustion model), not a boost item.
- **Finding: the shortest pulse at closed throttle.** At 2000 rpm with the throttle shut, the
  supercharged plant's cylinders take about 25 kg/h against the NA divider's 35 (the
  pressure-ratio VE term at deep vacuum, D8). The fuel asked is then below T4J1's shortest pulse,
  and the module holds 1.75 ms, so λ is richer than Lambse (`t4j1_fuel_asked_is_fuel_delivered`).
  On the dyno at 2800 rpm closed throttle (Linux UI run, 2026-11-26) the same holds deeper:
  1.75 ms, λ 0.42 against Lambse 1.00. INFERENCE: either the real engine breathes more at that
  vacuum than the D8 VE term gives (the bypass return, which the model sends round the blower,
  also feeds the cylinders' charge temperature), or the car runs decel fuel shut-off there, which
  the dyno's held rpm does not reach. Open for the boost build's review.
- **The charged path at idle** (`t4j1_charged_path_idles_where_the_na_plant_did`, the blower
  replaced by a pass-through): MAP 24.1 kPa against the divider's 24.1 at warm idle; at 3000 rpm
  closed throttle 10.6 kPa against 7.8; at 3000 rpm WOT 99.7 against 82.0 (reported, D8).

