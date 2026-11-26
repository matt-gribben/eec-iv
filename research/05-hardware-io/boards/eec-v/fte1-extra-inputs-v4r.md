# FTE1 (CDAN4-1ade4466): the extra inputs the engine plant must drive (V4-R item 7, for V4g)

Read-only research, 2026-11-26. Labels: FACT = code bytes or a run; INFERENCE = reasoned; UNKNOWN = not
found. Addresses are `bank:addr`. Tools: the prebuilt `emulator/target/release/eec-dis` and `eec-bench`
(nothing built, no source or ledger edited). Runs used a copy of the committed ledger
(`git archive HEAD research/09-calibrations/CDAN4-1ade4466`, passed with `--ledgers`) because the working
ledger was being edited while this pass ran; the image is `roms/FTE1.BIN` (sha256 8012...9082).

Reading aids (FACT, used throughout):
- One-byte offsets from the base registers are signed: `[Re6+a4]` = 0x1280 - 0x5C = 0x1224,
  `[Rdc+b4]` = 0x0834, `[Rec+d8]` = 0x1558 (stored-codes-v4r.md §1 says the same for Rdc).
- Odd word-direct register n = RAM 0x0100 + (n - 1) (Hx-W): word Ra7 = 0x01A6.
- Function calls 8:25F8 / 8:25FD / 8:25FE take 4 inline bytes decoded at 8:264E: word 1 = base select
  (bits 15-13 pick Rf0 + 2k) + 13-bit offset, word 2 = the input's RAM address. `d2 00 c0 01` =
  function Rf0 + 0xD2 (1:2132) on the word at 0x01C0.
- Code setters: 8:708D (inline record word + action), 8:7A7E (inline record word, confirms at once),
  8:7093 / 8:7A82 (record in R2a), clear 8:7C70 (inline record) / 8:7C74 (R2a). Code = word at
  1:5942 + (record - 0x0900). A byte scan for calls with an inline record found 133 sites; the ones
  used are quoted below.
- "Compiled off" = a code-byte test of the `99 00 00` / `b1 01 .. 99 01 ..` kind (as PATS at 1:8596).

## 1. A/D inputs

Lists: 8065 converter 1:5ADE (channel, RAM word), expander converter 1:5B0F (code, RAM word); MAF
(ext 1) is read apart (fte1-engine-profile.md §5). Words are the 10-bit result x 64. "Counts" = word / 64.

| Input | Pin | RAM (raw -> processed) | Meaning | Valid range / check | Label | Source |
|---|---|---|---|---|---|---|
| TFT | ad:0 | 0x01C0 -> thermistor 1:2132 -> 0x1558 (1/8 F) | transmission fluid temperature | P0712 above 0x0A98 (339 F: below ~11 counts); P0713 below 0xFE98 (-45 F: above ~942 counts); KOEO window 0x00A0..0x0780 (20..240 F) else P1711. Only when cal byte 1:32F8 > 3 (it is 7) | FACT (code, DTC) | 8:37B4 (`d2 00 c0 01`), 8:37F0-8:3822, 8:387A-8:3895 |
| FTP | ad:1 | 0x01C6, copied to 0x01C2 (8:30FE) -> function Rf4+0x18E -> 0x148E | fuel tank pressure | P0453 above 0x209A, P0452 below 0xDC00 (signed, after the transfer) | FACT (code, DTC); **not called in FTE1**: evap type byte 8:97A8 = 01 takes the purge-flow path only (8:97A7-8:97C6) | 8:A1D1 (`8e 41 c2 01`), 8:A1E7-8:A220 |
| TR | ad:2 | 0x01A6 -> range code 0x129A (raw), 0x1299 (used) | analogue transmission range sensor | six windows, table 1:4452 (words): below 0x0F00 = low fault (P0707), 0x0F00-0x3BC0 code 02 (1), -0x5FC0 code 04 (2), -0x8600 code 08 (OD), -0xAE80 code 0A (N), -0xDB00 code 0C (R), -0xF280 code 0E (P), above = high fault (P0708); codes at 1:5B25. Self-test wants P (0xDEC0..0xE400) or N (0x8CC0..0x9880) else P1705. P/N flag at 8:313A (code 0A or 0E) | FACT (code, DTC); gear names INFERENCE (the P and N self-test windows fix two of them) | 8:3CF1-8:3D4C, 8:3CAC-8:3CCF, 8:3E0A-8:3E37; chosen over the digital TR (8:B565) by 1:40F0 = 00 (8:30F0) |
| TP | ad:3 | 0x04F2..F8 -> 0x04FA | throttle position | P0122/P0123/P0121/P1120/P1124 sites 8:3B84-8:3C12 (not re-read here) | INFERENCE (profile) | fte1-engine-profile.md §5 |
| ACP | ad:5 | 0x01D0 -> function Rf6+0x158 -> 0x0396 | A/C pressure transducer | P1461 above 0xFA00, P1462 below 0x0780 | FACT (code, DTC); **compiled off**: 8:322A `99 00 00; je` always skips to the clear | 8:322A-8:32FB |
| PSP | ad:6 | 0x01CA -> flag R92.b7 (above 0x8000) | power-steering pressure switch on an analogue pin | switch: either side is valid; P1650/P1651 in the self-test | INFERENCE (the flag's only reader 8:36F9 sits in the P1650/P1651 routine); **off by calibration** 1:32F3 = 00 (8:36F3) | 8:31B8, 8:36F3-8:3761 |
| DPFE | ad:7 | 0x01A4 -> filtered 0x0198; learned zero 0x0834 / 0x0836 (KAM) | EGR differential pressure (EGR flow / position) | P1400 below 0x0280 (10 counts); P1401 above 0xFDC0 (1015 counts); P0402 when above learned zero + 0x1E00 (120 counts) with EGR off; flow rise expected with EGR on (P0401, thresholds not read) | FACT (code, DTC via flag records 0x153C/0x153F/0x1539 -> 8:2E3F-8:2FD6) | 1:BF73-1:BFEA, 8:280A-8:288A |
| ECT, ACT | ad:8, ad:9 | 0x019E, 0x01A0 | as today | P0117/P0118, P0112/P0113 | FACT | profile §5 |
| HO2S heater current | ad:12 | 0x01CE -> function Rf6+0x11C x [1:577C] / VPWR -> 0x0878 / 0x0876 | heater current sense | read only inside the heater monitor state machine (states 0x64-0x66); limits not read | INFERENCE (strong) | 1:E221 (`1c 61 ce 01`), 1:E22A-1:E258 |
| IMRC monitor 1 | ad:13 | 0x0482 | intake runner control monitor | two states: 0xC800..0xFFC0 (high) and at most 0xBB80 (low); P1516 only when the state disagrees with the command for 255 counts | FACT (code, DTC) | 8:FA50-8:FAE3 |
| IMRC monitor 2 | ad:14 | 0x0484 | second monitor | as above, P1517; **compiled off** (8:FA9B `99 00 00; je`) | FACT | 8:FA9B-8:FAA6 |
| Purge solenoid monitor | ad:15 | 0x01A2 | canister purge valve circuit | duty word 0x0350 at 0x7D71 or more: must read below [0x14A0]; duty 0: must read above [0x14A2]; else filter 0x149E above 0x0200 -> P0443 | FACT (code, DTC); limit values not evaluated | 8:9B70-8:9BC5 |
| HO2S11, HO2S21 | ext:2, ext:3 | 0x01A8 -> 0x01B8 (signed), 0x01AA (clamped); 0x01B0 -> 0x01BA, 0x01B2 | upstream | see §3 | FACT (P1131/P1132, P1151/P1152 bits) | 1:D5F8, 1:F2AC-1:F5D4 |
| **HO2S12** | ext:4 | 0x01AC -> 0x01BC (signed), 0x01AE (clamped at 0); self-test filter 0x1574; monitor min/max 0x071E/0x0720 | downstream bank 1 | see §3; P0136, P0138, P1137/P1138 | **FACT** (code, DTC) | 1:D5B5, 1:F2C8, 1:F39D-1:F3A3 -> 1:F5E6 (P1138) / 1:F600 (P1137) |
| **HO2S22** | ext:5 | 0x01B4 -> 0x01BE, 0x01B6; 0x1578; 0x0742/0x0744 | downstream bank 2 | P0156, P0158, P1157/P1158 | **FACT** | 1:D5D4, 1:F300, 1:F3B1 -> 1:F61A / 1:F634 |
| VPWR | ext:8 | 0x019C | as today | | INFERENCE | profile §5 |
| **EPC monitor** | ext:9 | 0x1224 -> 0x126E | electronic pressure control solenoid feedback | must be at least the expected word R30 = 0x6F5F - 0x68 x command (byte 0x12BE, also written to 0x0F63) + 2 x (VPWR byte 0x1088 - 0xA0) x 0x6C, saturating (8:4B2F-8:4B6A). Below it: counter 0x157C +5 per pass, P1747 at 0xFA; no upper limit in this routine | **FACT** (code, DTC, run) | 8:4B6F-8:4C36 |
| **Purge flow sensor** | ext:0x0D | 0x01C4 | PFS | P1445 above 0xFC80, P1444 below 0x0780 (30..1010 counts valid); flow check 8:B2FC wants it inside the same window | **FACT** (code, DTC, run) | 8:97D2-8:980E |

Not present (FACT, from the DTC table 1:5942: 184 words): no MAP or BARO code (P0105-P0109, P1106) and
no fuel-level code (P0460-P0463), and no reader of a spare channel was found. Channels 4, 10, 11 are
not in the list.

Emulator facts that matter for V4g (FACT, `emulator/src/periph.rs` 272, 781; `bus65.rs` 196-197):
- A/D channels 13-15 read 0 whatever is set (an 8061 rule); FTE1 converts all three. A run with
  `set_ad` 13/14/15 = 1000/900/800 left 0x0482, 0x0484, 0x01A2 at 0 (channel 12 = 700 gave 0xAF00).
- The device window 0x0C00-0x0C9F and the companion window 0x0F00-0x0F3F read 0, so every input in §2
  reads 0.
- The plant has no role for ext 4, 5, 9, 0x0D; they read 0.

## 2. Gearbox and digital inputs

HSI mask is 0xC1 (PIP, CID, IDM): **no speed input is on an HSI pin** (FACT, profile §3).

| Input | Where | RAM | Meaning / check | Label | Source |
|---|---|---|---|---|---|
| VSS | device 0x0C18 (edge count word), 0x0C1A-0x0C1D (two 24-bit periods) | speed word 0x12D6 = 0x0062F9D6 / (mean period >> 4); x2 at 0x1202; filtered 0x1200; byte 0x1207 | vehicle speed. P0500: in gear under load (Rb7.b7) with byte 0x1207 below 0x0A for 0x28 counts; P0503: step above 0x0A00 between samples, 0x50 times | FACT (code, DTC); units UNKNOWN | 8:400C-8:40AE, 8:3ED5-8:3FE8 |
| OSS | device 0x0C2C (count), 0x0C2E-0x0C2F (period) | 0x127A = 0x338CCA60 / period / (4 x [1:4486] = 6) | output shaft speed. P0721 on jumps above [1:448C]; P0720 at 8:6CA3 (not read). Only with 1:32F8 > 3 | FACT (code, DTC) | 8:B727-8:B817 |
| TSS | none found | | no P0715 in the DTC table | FACT (table) | 1:5942 |
| TR (digital) | 0x0F30 bit 2, 0x0C84 bits 0, 4 | | unused: 1:40F0 = 0 selects the analogue TR | FACT | 8:B5A2-8:B5C4 |
| FPM | 0x0F30 bit 0 (byte R56, debounced at 1:6662-1:6681) | | fuel pump monitor: pump commanded on (0x1554 = 0x8000) and bit 0 clear for 0x10 counts with VPWR byte above 0xA0 -> **P0231**; pump off and bit set -> P0232 | FACT (code, DTC, run) | 8:ED3A-8:ED80 |
| TCS (O/D cancel) | 0x0F30 bit 1 | | P1780 in the self-test | INFERENCE (DTC nearby) | 8:395F-8:39BF |
| Octane bar | 0x0F30 bit 3 | | P1390 | INFERENCE | 8:9276 |
| BOO | expander digital read, byte R57 bit 3 (LSO A command from 1:5AC6, read at 1:6647-1:6660) | | brake switch, P1703 self-test | INFERENCE | 8:34C3-8:34F8 |
| ACCS | R57 bit 4 | | A/C demand, P1464 self-test | INFERENCE | 8:EDDF-8:EDFF |
| 4x4L | 0x0C84 bit 2 (byte R65 = 0x0C84 ^ 4) | | P1781 | INFERENCE | 8:E923-8:E951 |
| AIR monitor | 0x0C84 bit 3 | | secondary air, P0412/P1413/P1414 | INFERENCE | 8:AC9C-8:B07B |

Gear commands (outputs, not traced beyond the DTC sites): shift solenoids P0750/P0755 at 8:CD9E/8:CDE3,
P0751/P0756 at 1:B4AE/1:B4C5; converter clutch P0743 at 8:41BE, P0741/P1741-P1744 at 8:4508-8:4548,
1:B743; EPC command byte 0x12BE -> register 0x0F63 (8:4AE5-8:4AE9). UNKNOWN: which pins.

Plausible values (INFERENCE unless marked):
- TR counts (window centres, FACT windows): P 923 (self-test 891..912, use 901), R 787, N 587
  (self-test 563..610), OD 459, 2 311, 1 150. **The default 512 counts reads as OD** (FACT, run:
  0x129A = 08), so today the dyno runs "in gear at 0 mph".
- TFT: near ECT once warm; 180 F = about 156 counts through 1:2132; 512 counts reads 91 F (FACT, run:
  0x1558 = 0x02D6).
- VSS / OSS: frequency proportional to mph through the device's capture registers; scale UNKNOWN (the
  device's tick is not known). Zero is valid in P/N.

## 3. Downstream HO2S: what the strategy expects

- Conversion (FACT, 1:D903): value = (word & ~0x0020) x 0x1AB1 >> 18; **bit 5 of the word (0x0020) is a
  sign**: set = negative. Upstream and downstream share it. Thresholds on the value: 0x01CD (self-test
  switch point), 0x019A / 0x0200 (downstream monitor), 0x0600 (over-voltage). Read as 0.45, 0.40, 0.50
  and 1.50 V the value is 1024 per volt, i.e. **about 39283 word counts per volt, not inverted, zero at
  0, full scale 1.67 V** (INFERENCE). P0131/P0151 then are "negative voltage", their OBD-II meaning.
- Downstream monitor (FACT, 1:ECAD-1:ECFF, 1:EFAA-1:EFF8): while its state machine (byte 0x0456,
  states 4-8) runs, it keeps the minimum and maximum of 0x01AE / 0x01B6. Pass = **minimum at most
  0x019A and maximum at least 0x0200** (seen below 0.40 V and above 0.50 V); else P0136 / P0156
  (records from table 1:6314). Above 0x0600 -> P0138 / P0158 (1:E810, table 1:630C).
- So (INFERENCE): steady is fine in closed loop, and wanted for the catalyst monitor (P0420/P0430,
  1:F86F-1:F9BC, compares downstream with upstream activity); but the sensor must follow the mixture
  when it stays rich or lean for seconds (the monitor's forced excursions, fuel cut). A plant sensor
  behind an oxygen-storage delay does both: about 0.6-0.7 V steady at stoichiometry, below 0.4 V after
  sustained lean, above 0.5 V after sustained rich. A pin held at one voltage fails P0136/P0156.
- KOER self-test (1:F315-1:F640): downstream filtered values 0x1574 / 0x1578 against 0x01CD; P1137/P1138,
  P1157/P1158.
- FACT (run, §4 variant C): with ext 4/5 at 0 and the upstream sensors read as active, P0136 and P0156
  go pending within 5 minutes.

Open (UNKNOWN): the upstream loop does not hold lambda 1 on the plant in any variant tried (§4). The
ledger's HEGO stand-in (RUTH's inverted 65472 / 13094) gives words whose bit 5 is arbitrary, so the
strategy sees the sign flip (run: 0x01A8 = 0xD468 -> 0x01B8 = 0xFA78, 0x01B0 = 0xD455 -> 0x01BA = 0x0588).
V4g should give FTE1's network its own numbers and keep bit 5 clear; the polarity is not proved by a run.

## 4. Runs

Routine as `emulator/tests/eec_v_plant.rs` `on_the_dyno` (2000 rpm hold, throttle 15 %), then `run`;
records read at 0x0900 len 368; pending = byte 0 & 0x0F, stored = byte 0 & 0x20.

A. Base, 67 s (same at 127, 307 and 607 s):

| Record | Code | State | Cause |
|---|---|---|---|
| 0x09F2 | P1000 | stored (A0 80) | OBD monitors not complete; set at once on blank KAM (stored-codes-v4r.md). Not an input fault |
| 0x09F8 | P0231 | stored | FPM bit (0x0F30 bit 0) reads 0 with the pump on |
| 0x0A04 | P1270 | stored | rev limiter flag 0x02DF bit 6, set in the PIP handler (1:6BA9-1:6BC7) when Rb1.b3 is set; Rb1.b3 comes from the EPC monitor (8:4BE8) (this path INFERENCE). **Caused by ext 9** (FACT, run B) |
| 0x090E | P1747 | pending (C1 28) | EPC monitor ext 9 reads 0, below the expected word |
| 0x096C | P1444 | pending | purge flow sensor ext 0x0D reads 0, below 0x0780 |

Plant state in A: lambda 1.38 / 1.85 to 2.79, torque negative: the limiter behind P1270 is cutting fuel.

B. Stand-ins by calibration edit (`poke_cal`, each a FACT about cause):
- `1:5B21 = 08` (ext list entry 0x0D reads the VPWR channel, 0x81E7): P1444 gone, rest unchanged.
- `1:5B1E = 08` (ext 9 reads 0x81E7): **P1747 and P1270 gone**; lambda 0.94 / 0.93.
- both, plus `8:ED4F = 20 3C FF` (skips the FPM-low branch): **only P1000 left after 67 s and after
  607 s**; lambda 0.92 / 0.91 (rich, not closed).

C. Scratch ledger with `ego_inverted = false`, zero 64, 39283 per volt, plus the two list edits: lambda
0.66-0.68; after 307 s P0131, P0151, P1131, P1151 and **P0136, P0156** pending (the rich word 0x82AF has
bit 5 set, so it reads negative). With 1:D914 also edited to ignore the sign: P1132/P1152 at 67 s and
P0136/P0156 at 307 s, lambda still 0.68. Inconclusive on polarity; it shows the downstream codes do
come once the monitor runs.

## 5. Proposed plant roles for V4g

Must have (remove the codes of run A):

| Role | Pin | Drive |
|---|---|---|
| `epc_monitor` | ext:9 | at or above the expected word. Simplest: hold high (33255 passed; no upper limit in 8:4B6F). Faithful: 0x6F5F - 0x68 x EPC command + supply term + margin, the command read from 0x0F63 |
| `purge_flow` | ext:0x0D | inside 0x0780..0xFC80; a rest value near 0x2000 rising with purge duty (the rise wanted by P1443 is not read) |
| `fpm` | port 0x0F30 bit 0 | high while the pump is commanded on, low when off (the bench profile's `fpm` line already takes a `port_in`; it needs to reach the 8065 companion window) |

Needed once the monitors run:

| Role | Pin | Drive |
|---|---|---|
| `ego3`, `ego4` (HO2S12, HO2S22) | ext:4, ext:5 | post-catalyst sensor per bank: delayed, damped copy of the bank's mixture (steady about 0.6-0.7 V in closed loop, crossing 0.40 / 0.50 V on sustained lean / rich), never above 1.5 V; word bit 5 clear |
| `ego1`, `ego2` network | ext:2, ext:3 | FTE1's own scale (about 39283 per volt, sign bit 0x0020 clear); polarity to settle |
| `range` | ad:2 | the selector position: P 901, N 587 counts on the dyno and at start; OD 459 when driving |
| `tft` | ad:0 | fluid temperature through 1:2132, tracking coolant with a lag; 11..942 counts valid |
| `egr_position` (DPFE) | ad:7 | zero-flow voltage (INFERENCE: about 0.5-1.0 V, 100-200 counts) plus a rise with EGR flow; 10..1015 counts valid, at most zero + 120 counts with EGR off |
| `vss`, `oss` | device 0x0C18.., 0x0C2C.. | edge count and period from mph and gear; 0 in P/N |
| `imrc_monitor` | ad:13 | follows the IMRC command (high 0xC800..0xFFC0, low at most 0xBB80); needs channels 13-15 converted on an 8065 |
| `purge_monitor` | ad:15 | high with the purge valve off, low when fully on |
| `heater_current` | ad:12 | HO2S heater current; limits not read |

Not needed for FTE1 (compiled or calibrated off): `ftp` ad:1, `acp` ad:5, `psp` ad:6, IMRC 2 ad:14,
digital TR. No `tss`, MAP/BARO or fuel level exists in this strategy. Switches (BOO, TCS, ACCS, 4x4L,
octane bar) only matter in the self-test.

## 6. Open

- VSS / OSS scale and the device's register model (0x0C00 capture channels).
- EPC monitor: a faithful law (what the sensed word is physically); 8:4BD6 uses function Rfc+0xCBA on 0x1230.
- P0401 / P1443 / P0443 / heater thresholds; the downstream monitor's entry conditions (state 0x0456).
- HEGO polarity and why the fuel loop sits at lambda 0.92 with the faults removed.
- LJC1 not checked (10 bytes differ, INFERENCE: same inputs).
