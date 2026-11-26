# FTE1 (CDAN4-1ade4466) on the engine plant: facts for a minimal dyno profile

Read-only research, 2026-11-26. Labels follow the repo's rules: FACT = a ROM byte/trace or a document states it;
INFERENCE = reasoned; UNKNOWN = not found. "This pass" = a static read made for this note with the prebuilt
`emulator/target/release/eec-dis` (copied to the scratchpad, not rebuilt) and a byte reader; nothing was run.
Addresses are `bank:addr`. FTE1 file layout: slot 0 = bank 1 (file offset = addr - 0x2000), slot 1 = bank 8
(file offset = 0xE000 + addr - 0x2000).

Short source names used below:
- **V4R** = `research/05-hardware-io/boards/eec-v/rom-evidence-v4r.md` (§n), **XF** = its claim table `rom-evidence-v4r.tsv` (XF-v4-n)
- **GW** = `research/02-processors/8065/v2-groundwork/README.md` (§n); **CD** = `.../v2-groundwork/CDAN4.md`; **CDT** = `.../CDAN4.tsv` (CDAN4-nn)
- **V2RI** = `.../v2-groundwork/v2r-items.md`; **RE** = `research/05-hardware-io/boards/eec-v/rom-evidence.md`
- **PD** = `emulator/docs/plans/evidence/eec-v/plan-deltas.md` (row n); **LF** = `emulator/docs/plans/ledger-format.md`
- **LED** = `research/09-calibrations/CDAN4-1ade4466/ledger.toml`; **RUTH** = `research/09-calibrations/ATAFF/ledger.toml` (lines 11591-11666)
- **C104** = `research/05-hardware-io/boards/eec-v/connector-104.md`; **PATS** = `research/06-diagnostics/pats.md`

---

## 1. Image

| Item | Value | Label | Source |
|---|---|---|---|
| Path | `research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN` | FACT | LED `[members.eecanalyzer-fte1]` |
| Size | 114688 bytes (112 KB, 2 x 56 KB) | FACT | LED; `roms/public/catalog.tsv` row 133 (LED says 131) |
| sha256 | `80125270d482d997d9e56509bc8094387e31e8781fe324b989c4c3af05ae9082` | FACT | LED; re-hashed in this pass, matches |
| Twin | LJC1.BIN (sha256 3d80d8d6...) differs in 10 bytes, none on the spark path | FACT | V4R §7, XF-v4-14 |
| Bank map | file slots [1, 8], each 0x2000-0xFFFF; boot stub at 8:2000 (`FF FA E7 AE 04`); code checksum sums to 0 | FACT | CDT CDAN4-01; eec-dis header line in this pass |
| VID | 1:FF06 = "CDAN4BH.HEX", 1:FF14 = "F7SFAB *" (read as F7SF-12A650-AB, as RUTH's VID was read) | FACT bytes / INFERENCE reading | this pass; LED `box_code` lists F7SF |
| Vehicle | F7SF Thunderbird/Cougar 4.6 V8, automatic, hardware ML2-334/334A | FACT (vendor) | PATS:224; RE §3 (FS1 [CAT]) |
| PATS | **off by its own bytes**: 1:8596, 1:7B2B, 8:23AB = `99 00 00` (BBS4: `99 01 00`). No `pats_*` keys needed | FACT | V4R §7, XF-v4-14, PATS:224/:279, PD 101 (re-read in this pass) |
| Crystal | 18 MHz -> `[machine] states_per_second = 6000000` (already in LED) | INFERENCE (strong) | GW §d "Crystal the code implies: 18 MHz, INFERENCE (strong)" for CDAN4; tick = 187 ticks = 0.997 ms (CDT CDAN4-60) |
| Crystal, extra support (this pass) | the SAW encoder converts µs to timer ticks with x 0x2FFF / 0x10000 = 0.1875 tick/µs, i.e. a 5.333 µs master tick = 32 states at 6 MHz (18 MHz / 3). The rpm numerator (item 3) also fits 5.333 µs | FACT code (1:72ED `6d,ff,2f,50`, XF-v4-19); INFERENCE (crystal) | XF-v4-19; this pass |
| word_direct_a0 | Hx-W: odd word-direct register n = bank-1 RAM 0x100 + (n-1) (word R83 = 0x0182, R7D = 0x017C, R8D = 0x018C). `[machine] word_direct_a0 = "odd_bank"` (the emulator default `WordDirectA0::SelectsOddBank`, so it can be left out) | FACT code / INFERENCE (reading) | V4R §7 "Addresses", XF-v4-15, PD 105, GW §f.1 Hx-W; `emulator/src/bus65.rs:55-61`, `ledger.rs:3748-3753` |
| Harness conditions | H1, H2/H3 (LSI A loopback rule), H4, H6 (0xE002), H7 (HSI0 edges), H8, H9 (byte reads of 0x10/0x18), H13 (0x0C8A bit 3 clear), Hx-W; Hx-AD (the expander converter answers: the strategy reads ext channels, item 5) | FACT (each from the ROM) | GW §f.1; CD §6; CDT CDAN4-r3-1; item 5 below |
| KAM | boot clears 0x0176-0x05FF, 0x0700-0x0713, 0x071E-0x0737, 0x0742-0x075B, 0x1000-0x1743; signature 0x0800 = AA, 0x0ABE = C6, 0x0BB2 = 75; KAM = **0x075C-0x0BFF** (+ 0x0600-0x06FF and islands 0x0714-0x071D, 0x0738-0x0741, 0x1744-0x17FF). Clear lists FACT; "uncleared = KAM" and the 0x0BFF top are INFERENCE; init-table presets not subtracted (upper bound) | FACT / INFERENCE | CDT CDAN4-r8-1 (BBS4; same clear list in all CDAN4); V2RI item 8 table. Only needed for `key_cycle`, not for the dyno |
| Live interrupts | p0-7 injectors, p18 HSI0, p30 tick (HSO 0x16, 187 ticks), p39 long pulses; p9 never in FTE1; p17 only after the 0x0F00 handshake | FACT | CD §1-2, GW §f.2, oracle.tsv CDAN4 rows |

## 2. Cylinders, firing order, injectors, banks

| Item | Value | Label | Source |
|---|---|---|---|
| Cylinders | 8, compiled in (not calibration): `ldzbw R58,8` at 1:7063 (byte 1:7064 = 08), 1:7F76, `ldzbw R48,8` at 1:72DE; 43 code sites hold 8 in every V8 image, 6 in every V6 | FACT | RE §1; XF-v4-21; CDT CDAN4-75; re-read in this pass (1:7063 = `AD 08 58`) |
| Firing table | 1:2E65 = `01 03 07 02 06 05 04 08` (= 1-3-7-2-6-5-4-8) | FACT bytes; INFERENCE that the run is the order | XF-v4-1; CDT CDAN4-30; re-read in this pass |
| Injector channel | HSO n = cylinder - 1, n read from [Rf4+0x8C1+i] = 1:2E65 at 1:7C0A (`ldzbw R58,[R48+8c1]`), 1:7C18 `decw R58`; open 0xA0+n (0x20+n if width < 0x96), close 0x00+n in slot 2n | FACT code; INFERENCE (the HSO0-7 role, CDT CDAN4-30) | CD §3; CDT CDAN4-30, -47 |
| Signals | inj1 = hso:0 (cyl 1) ... inj8 = hso:7 (cyl 8) | FACT (channel = cyl - 1) | as above |
| Bank bytes | 1:2E5D-2E64 = `00 00 00 00 02 02 02 02` just before the firing table (V6 RCX5: `00 00 00 02 02 02 00 00`), read at 1:7B3C and 1:7E72 (`ldzbw ...,[R..+8b9]`, Rf4 + 0x8B9 = 0x2E5D) - RUTH's group bytes (1:2BBF = 00 00 00 02 02 02) in CDAN4's layout | FACT bytes and reads (this pass); INFERENCE that they are the fuel banks | this pass; RUTH `[plant] injector_banks` src |
| `injector_banks` | `[0, 0, 0, 0, 1, 1, 1, 1]` (cyl 1-4 bank 1, 5-8 bank 2, Ford V8 numbering) | INFERENCE | bank bytes above; GUFB's same array (LF §4.16) |
| Coil-pair bytes | 1:31A9, 31AD, 31C1, 31C5, 31F1, 31F5 = 4 in V8 (3 in V6): read as coil-pair counts (wasted spark, 4 coils) | FACT bytes / INFERENCE role | RE §1 "Also FACT" |
| HLOS (limp) values | 8:FBA8 = `21 00 21 00 B8 0B 00 10`: ISC period 0x0021, ISC width 0x0021, INJ PW 0x0BB8, 0x0F6C = 0; count 1:56E0 = 0x29AB | FACT | V4R §3; XF-v4-9, -10 |

## 3. Crank / cam inputs

| Item | Value | Label | Source |
|---|---|---|---|
| HSI mask | 0x0C = 0xC1 (HSI0, HSI6, HSI7); edge/mode 0x1A = 0x00 | FACT | CD §2, §4 (8:2446, 8:2449); FTE1 is switch group C, mask 0xC1 (CD Members) |
| HSI0 | handler 1:6B25 (from p18 1:64C9 FIFO loop, data bit 0). Runs the spark (1:6E12, 1:7043 -> 1:7160 -> SAW encoder) and injector schedulers | FACT | CDT CDAN4-24; V4R §7 "Event adders" |
| HSI0 = PIP at cylinder rate | **New support (this pass):** the HSI0 handler keeps the event-to-event period in word R8D:R7F (1:6B37 `sb3w R48,Rd3,[Rd4+8a]`, 1:6BEF `ldw R8d,R48`, 1:6BF2 `ldb R7f,R4a`); the rpm word R83 (0x0182) = K / that period (1:9B12-1:9B35, divide 8:680F), K picked by the cylinder count from 1:62A6: for 8, words 1:62AE = 0x00AB and 1:62B4 = 0xA94C, **K = 0x00ABA94C = 11,249,996**; for 6 (RCX5, same bytes), 0x00E4E1B8 = 14,999,992 = 4/3 x K8. K scales as 1 / (events per rev) only if one HSI0 event is one cylinder event; at 5.333 µs per tick, 4 events per rev gives rpm word = **rpm x 4** (11.25e6 = 4 x 60 x 187,500 / 4), which fits the spark-column breakpoints (0x07D0 / 0x1F40 / 0x2EE0 / 0x4E20 = 500 / 2000 / 3000 / 5000 rpm) and RUTH's own rpm x 4. A 36-1 tooth input would make the rpm word 9x larger | FACT (code, bytes); INFERENCE (strong) that HSI0 is a cylinder-rate PIP and the word is rpm x 4 | this pass. V4R §2/§9 and PD 106 still list "HSI0 event or tooth counting" open for CDAN4 |
| `pips_per_rev` | 4 | INFERENCE (from the row above) | this pass |
| `pips_per_cycle` | 8: no calibration byte; the code byte 1:7064 = 08 (`ldzbw R58,8` at 1:7063) can be the byte scalar the plant reads (the loader needs a byte `scalar.*` with an address, `ledger.rs` engine check "plant.ignition.pips_per_cycle naming a byte scalar with an address") | FACT byte; the scalar on a code byte is the PD 102 option | V4R §7 "PIPsC", XF-v4-21, PD 102; `emulator/src/ledger.rs` (engine block) |
| HSI6 | handler 1:707B: on its edge (gated by cal byte [Rf6+5] = 1:32EF = 01 and R60 bit 6) it re-phases the event index byte Rd3 from [Rfa+4] (1:40D0) and counts [Rd6+89] - RUTH's CID shape (re-phases its PIP counter) | FACT code; INFERENCE name "CID" | CDT CDAN4-24; this pass |
| HSI7 | handler 1:6A75: stores the edge time ([Rd6+96], [Rec+68]) and on the other level the pulse length [Rd6+94], checked against limits from Rfe+0xCA - a pulse-width monitor, RUTH's IDM slot | FACT code; INFERENCE name "IDM" | CDT CDAN4-24; this pass |
| HSI1 | not enabled in FTE1 (only CCA1, LLX4) | FACT | CD §2 |
| Crank sensor | the vehicle has a 36-1 CKP (vendor text) on connector pins 21/22, coils on 26/52/78/104 (1997 Crown Vic / F150 4.6, same 104-pin map). The 8065 sees one PIP-rate input (above), so the 36-1 decode and coil drive are outside the 8065, on the board (INFERENCE, as RUTH's ledger concluded for its in-PCM EDIS) | FACT (vendor, charts) / INFERENCE | LED `[features] ignition`; C104 §2-3; RE §5 item 3 |
| Still open | (a) which HSI0 edge(s) produce a SAW (both calls 1:6E12 and 1:7043 sit in code reached for HSI0; the falling-edge branch 1:6E76 was not walked to the end); (b) the 0x0C8B/0x0C8D driver bytes (D18 (2)); (c) the CID gate's meaning; (d) IDM polarity | UNKNOWN / open | V4R §9 item 2; PD 106 |

## 4. Spark

| Item | Value | Label | Source |
|---|---|---|---|
| Output | **HSO8**, one pulse per HSI0 event: forced low 0x08 at timer + 2, high 0x28 (slot 0x11), low 0x08 (slot 0x13) after the width. Below rpm word 0x0708 the high edge is at timer + 4 on the event; above (Raf bit 1, 1:7250) at event time [Rd4+8A] (0x020A) + R8D x [1:5D28] / 0x10000 (1:5D28 = 0x5555, picked by the compiled 8 at 1:72DE) | FACT (code) | V4R §7 "Output"; XF-v4-12, -20; CD §3 |
| Signal | `saw = { pin = "hso:8" }`; `[plant.ignition] output = "saw"` | FACT | V4R §7 "What V4b can take"; PD 100 |
| SAW coding | width µs = 0x0604 - q x 0x0667 / 256 = **1540 - 6.40 µs per quarter degree = 1540 - 25.6 µs per degree** (q = commanded word, 0.25 deg). Limits 0x0044 µs (0x0104 with R9b bit 3) to 0x0704 µs. R9b bit 2: fixed 0x0504 (10 deg). Ticks = µs x 0x2FFF / 0x10000 -> [Rd4+86] (0x0206) | FACT (code: 1:7280 `fe,6d,99,f9,4c`, 1:7285, 1:7288, 1:72A7-1:72DE, 1:72ED) | V4R §7 "SAW encode"; XF-v4-19 |
| Decode vs EDIS | EDIS reads 1536 - 25.6 µs/deg; the ROM writes 1540: decode offset -0.156 deg (as RUTH, PD 85) | INFERENCE (EDIS-type decode) | V4R §7; PD 85 |
| Multi-spark | below rpm word **0x1838** (to 0x1900 once R9b bit 3 is set) +0x0800 µs is added; the first event in that band, and any event with R9b bit 7, sends 0x0800 alone. At rpm x 4 that band is below about **1550-1600 rpm** (rpm reading INFERENCE). Kept by `cmpb R0,#01` at 1:72B1 | FACT code; INFERENCE rpm | V4R §7; XF-v4-19, -21 |
| Selector | **none**: no calibration byte chooses SAW (no `selector`, no `edis_from`) | FACT | V4R §7 "Selector"; PD 102 |
| `pips_per_cycle` | fixed 8 (code byte 1:7064) | FACT | §3 above |
| `saw_counter` | not decided by the ROM for FTE1. With a held rpm above the multi-spark band one pulse falls per read and either decode works; RUTH took `"restart"` (its stage is in the module, as FTE1's must be). Stand-in: `"restart"` | UNKNOWN; stand-in INFERENCE | RUTH `[plant.ignition] saw_counter`; LF §4.16 |
| Commanded word | **RAM 0x138A** ([Re8+0A], Re8 = 0x1380), signed, 0.25 deg; previous value to [Re8+0C] (0x138C). Written on each HSI0 event at 1:7235-1:723D from R7D (0x017C) + event adders [Re8+F9] / [Re8+F8] (unless [Re2+D7] bit 4), clamp 2. **This is the word the SAW encoder reads: P1 compares fired against it** | FACT | V4R §7 "Commanded word"; XF-v4-18; PD 100, 103 |
| Advance word (task) | word R7D = RAM 0x017C, written at 1:CB7A (then 8:4669 tester-override path, 1:CB96) | FACT / INFERENCE (8:4669 role) | XF-v4-17 |
| Clamp 1 | -0x28..0xB4 quarter degrees = **-10..+45 deg**, code immediates 1:CB62 `bd,d8,38`, 1:CB6F `ad,b4,38` | FACT | V4R §7; XF-v4-17 |
| Clamp 2 | <= [Rd8+68] = **[0x04E8]** when byte R8D bit 1 or [Ree+B4] (0x1634) > 0; <= [Re8+32] = **[0x13B2]** (writers 1:84DB, 1:851B, 1:8581); skipped when [Re2+D7] (0x1057) bit 4 | FACT | V4R §7; XF-v4-18 |
| Base table | **1:3B6D** = Rf8 + 0x249 (Rf8 = 0x3924), **11 columns x 9 rows, signed bytes, 0.5 deg** per count (table byte x 2 = quarter degrees: scale [Rf8+16] = 1:393A = 0x0800, offset [Rf8+0A] = 1:392E = 0), data bank 1 | FACT (address, size, bytes); INFERENCE (units) | V4R §7 "Base table", "Scale"; XF-v4-16, -17 |
| Base table bytes (this pass) | rows 0-1 all 80 (40 deg); row 2 `68 80 ...`; row 3 `10 32 46 56 56 64 66 69 68 70 74`; row 4 `-2 12 22 30 32 40 40 50 46 50 62`; row 5 `-2 0 1 15 16 22 24 26 26 36 40`; row 6 `-10 -2 2 1 10 14 20 20 20 28 28`; row 7 `-10 -6 1 4 8 13 22 24 24 24 30`; row 8 (1:3BC5) `-10 -8 1 4 7 9 12 15 17 19 22` | FACT bytes | this pass; row 8 matches XF-v4-16 |
| Column axis | rpm word R83 (0x0182) through normaliser **1:3FB0** (pairs 0x4E20->0x0A00, 0x2EE0->0x0800, 0x1F40->0x0600, 0x07D0->0; high byte = column) -> 0x1380 ([Re8]); inline args at 1:CD99 `call 8:25FD` + `8C 86 82 01` | FACT | V4R §7 "Inputs"; XF-v4-15 |
| Row axis | load word **0x135A** ([Re8+DA], written at 1:CCA3 as [Re2+2C] << 15 / 0x1972) through **1:3F8C** (0x7333->8, 0x0CCD->0) -> 0x137E ([Re8+FE]); inline 1:CDB2 + `68 86 5A 13`. Rows = load 0.1..0.9 if 0x8000 = 1.0 | FACT; INFERENCE (load scale) | V4R §7; XF-v4-15 |
| Lookup | 1:CCC6 `scall D02B` -> 1:D02B (`pushp; stc`; X = [Re8], Y = [Re8+FE], R38 = 0x0B) -> 1:D041 `rombank 8; call 26EF` -> **8:26EF** (`orb R99,80` signed, skip over the PUSHP at 8:26F4) -> adcb pattern **8:26F5**. Key the hook on 8:26F5, not 8:26F4 | FACT | V4R §7 "Lookup"; XF-v4-16; PD 104 |
| Term chain | task 45 (1:6480 = 0xFF3D -> 8:FF3D `rombank 1; call CB13`); min-select of [Re8+1A] (base table x 64 + adders), [Re8+2C], [Re8+18]; + [Re8+2A]; cap [Re8+22]; then min([Re8+1E] + [Re8+28], [Re8+16]) | FACT | V4R §7 "Term 0x139A", "Min-select", "Task"; XF-v4-17 |
| Gate byte | **[0x13CD]** ([Re8+4D]) = code of the winning term: **2** = base table (via [Re8+4F]); 12 = the same plus 10 via [Re8+50]; 1 = [Re8+18]; 0x0A = Rbe bit 4 override ([Rd8+DA] = 0x045A); 0 = R9b bit 2 fixed 10 deg; 6/7 cap; 8/9 [Re8+20]. A table poke (P2) shows only while [0x13CD] is 2 or 12 | FACT (codes) | V4R §7 "Min-select", "Overrides"; PD 103 |
| rpm word | **0x0182** (word R83 under Hx-W; byte R83 is a flag byte). 0x1838 is a threshold *on this word* (multi-spark), not an address | FACT (code); INFERENCE (rpm x 4) | V4R §7; XF-v4-15; §3 above |
| Dyno window for P1 | hold rpm word above 0x1900 (above ~1600 rpm at rpm x 4; e.g. 2000-3000 rpm) and above 0x0708; or model +0x0800 µs below it | FACT thresholds / INFERENCE rpm | PD 103 |

## 5. A/D and converter inputs

**8065 converter (`ad:<ch>`)** - background task bg04 8:3028-3052 walks the list at **1:5ADE**: 3-byte records (channel, RAM word address), `FF` end at 1:5B0E; the stored word is the 10-bit result left-justified (R39 = 0x05, R38 = 0x04 & 0xF0) (FACT, this pass; CDT CDAN4-59; same channel order as CDAN6-62).

| ch | RAM word | Role | Label | Evidence |
|---|---|---|---|---|
| 0 | 0x01C0 | ? | UNKNOWN | 1:5ADE list |
| 1 | 0x01C6 | ? | UNKNOWN | |
| 2 | 0x01A6 | ? (8:3128 compares it with 0x8000 in a selector) | UNKNOWN | |
| 3 | 0x04F2, F4, F6, F8 (4 samples per pass) -> averaged into **0x04FA** ([Rd8+7A], 1:F6B1-1:F6CE) | **TP** | INFERENCE (RUTH's TP is also ch 3, four samples averaged) | this pass |
| 5 | 0x01D0 | ? (8:329E range checks 0x0780..0xFA00, fault reporter 8:7A7E) | UNKNOWN | this pass |
| 6 | 0x01CA | ? | UNKNOWN | |
| 7 | 0x01A4 | ? | UNKNOWN | |
| 8 | 0x019E | **ECT**: 8:34FE `ldw R24,R9F` -> thermistor function (8:25F8, inline `D2 00 24 00` = Rf0 + 0xD2 = **1:2132**) -> asr 3 -> [Rec+D0] = **0x1550**; range faults through 8:708D with inline offsets 04/06 = DTC table 1:5942 entries **P0117/P0118** | FACT (code, table) / INFERENCE (unit) | this pass |
| 9 | 0x01A0 | **ACT**: 8:33A2 `ldw R24,RA1` -> same function 1:2132 -> asr 3 -> [Rec+CE] = **0x154E**; offsets 00/02 = **P0112/P0113** | FACT / INFERENCE (unit) | this pass |
| 12 | 0x01CE | ? | UNKNOWN | |
| 13 | 0x0482 | ? | UNKNOWN | |
| 14 | 0x0484 | ? | UNKNOWN | |
| 15 | 0x01A2 | ? | UNKNOWN | |

DTC word table 1:5942 (this pass): `0112 0113 0117 0118 0125 1742 1744 1747 0750 0755 0102 0103 1120 0122 0123 ...` (BCD P-codes; index = byte offset / 2 from the 8:708D inline byte).

**Expander converter (`ext:<code>`, Hx-AD)** - the same task, second list at **1:5B0F** (code, RAM word), LSO A = 0x40 | code ([1:5ABF] = 0x40), busy while (LSI A & 0xE0) = 0x40, done = 0xC0 | code, value = LSI regs 0x19:0x17; column hard-coded 1 (8:3056 `ldzbw R46,2; shrw 1`) (FACT, this pass; V4R §5 "CDAN4 ... hard-code the column"; CD §6 code list 1,2,3,4,5,8,9,0x0D; BBS4 run `hw-requirements/runs/eecv/...BBS4...txt` lso_expander_A 42 43 44 45 48 49 4D).

| code | RAM word | Role | Label | Evidence |
|---|---|---|---|---|
| 1 | **0x01C8** (word RC9) | **MAF**: read on the HSI0 path (LSO A 0xE1, 1:6D1F/1:6EEB, 1:7411-1:7438) and in the background (1:A461-1:A4B8); out-of-range unless 0x12C0..0xF500 (1:743E `89,c0,12,4a` - the same 0x12C0 limit as RUTH); transfer = function Rf0 + 0x44 = **1:20A4** (30 word pairs, X falling 0xFFFF..0x0000, Y 6784..50) -> [Re8+D8] = **0x1358** | FACT (code, bytes); INFERENCE (name "MAF", y unit 0.1 kg/h as RUTH) | this pass |
| 2 | 0x01A8 (and the tick's fast scan, codes 1:62F8 = 02 02 03 03, into 0x0420+/0x0400 ring, 1:70F9-1:715F) | **HEGO1** (upstream, fast-scanned) | INFERENCE (as RUTH ext 2) | this pass |
| 3 | 0x01B0 (+ fast scan) | **HEGO2** (upstream bank 2) | INFERENCE | this pass |
| 4 | 0x01AC (read 1:D5B5) | downstream HO2S? | INFERENCE (weak; RUTH ext 4/5 downstream, ATAFF-v4r.md §2) | this pass |
| 5 | 0x01B4 (read 1:D5D4) | downstream HO2S? | INFERENCE (weak) | this pass |
| 8 | 0x019C (word R9D) | **VPWR**: 8:31D8-8:3202: hi16(0x5014 x [Rf6+6] = 1:32F0 = 0xB32C) = 14347; x word / 65536, saturate at 0x1FE1, >> 5 -> byte [Re2+8] = 0x1088. Read as volts x 16 that is 0.02736 V per 10-bit count = **0.000427 V per converter-word count**, exactly RUTH's and GUFB's scale | FACT (code, bytes); INFERENCE (volts x 16) | this pass; RUTH `vpwr_volts_per_count` |
| 9 | 0x1224 | ? | UNKNOWN | |
| 0x0D | 0x01C4 | ? | UNKNOWN | |

**Plant curves the loader requires** (`emulator/src/ledger.rs` engine block: functions with roles `maf.curve` and `thermistor.curve`, with `reference` pairs, X falling):

| Function | addr | Pairs (X word, Y raw), FACT bytes read this pass |
|---|---|---|
| thermistor.curve | 1:2132, word, x unsigned, y signed, y x 0.125 = °F (INFERENCE, as RUTH 1:20C6) | [65535,-1352],[60288,-368],[58240,-162],[57344,-75],[56384,-3],[53376,155],[49024,314],[43392,472],[33088,717],[15040,1206],[11264,1365],[7360,1595],[4672,1840],[640,2720],[0,2720] (15 pairs; as unsigned y: -1352 = 64184) |
| maf.curve | 1:20A4, word, unsigned, y x 0.1 kg/h (INFERENCE) | [65535,6784],[65472,6784],[62208,5873],[58944,5055],[55680,4323],[52352,3672],[49728,3204],[47168,2781],[44544,2400],[41920,2058],[39296,1751],[36672,1479],[34048,1238],[31424,1027],[28800,842],[27520,758],[26176,681],[24896,609],[23552,543],[22272,482],[20928,425],[19648,373],[18304,326],[17024,283],[15744,244],[13120,177],[10496,123],[7872,81],[5248,50],[0,50] (30 pairs). NB 65535 and 65472 are both > neighbours: X still falls strictly |
| injectors.dead_time | not traced (optional; RUTH has none) | UNKNOWN |

KOEO / resting counts (stand-ins):
- ECT and ACT at 68 °F through 1:2132 (Y = 544 raw): X = 43392 - 72/245 x 10304 = 40364 -> **631 counts** (RUTH used 633). INFERENCE.
- TP closed **176** counts (EEC-IV and RUTH stand-in). INFERENCE.
- `maf_zero_flow_counts` 7488 (RUTH's 117 x 64) is above FTE1's 0x12C0 floor too. INFERENCE.
- HEGO network: `ego_inverted` / `ego_zero_counts` / `ego_counts_per_volt` not traced for FTE1; RUTH's (true, 65472, 13094) are the only stand-in. UNKNOWN; stand-in INFERENCE (weak).

## 6. Outputs other than injectors and spark

| Item | Value | Label | Source |
|---|---|---|---|
| DUCE | every fourth tick 1:672A-1:678A: keys ED/CB, HLOS count [Rfe+2], then 8 DCO (period, width) pairs to 0x0F40+: periods from bank-8 table **8:FB38** (`0682 0AD9 0D04 1387 0000 0D04 0AD9 8234`, period = word - 1), widths from RAM **0x1306 + 2n**. What each DCO drives: not traced (the words 0x1306, 0x1308, 0x1314 are filtered values written at 8:BADE, 1:A78C, 8:B8B0; their roles are open) | FACT (code, bytes); UNKNOWN (roles) | this pass; V4R §4 (RCX5 8:FB38) |
| 0x0C80 output device | tick 1:66B5-1:6724: six channels n = 0..5 in turn: control 0x0C8B = 1:5BF2+n (FE FD FB F7 EF 7F), word 0x0C82 = RAM byte 0x6A+n masked by 1:5BEC+n (CC CC DF FC FF FF), then 0x0C8B |= 1:5BF8+n; busy-polls 0x0C8A bit 3 (H13). Also 1:65ED: 0x0C8B = F7, 0x0C82 = R6D & mask. R6F = the low nibble of an output byte with tester overrides (1:E3FA-1:E449) | FACT (code); INFERENCE (bit-output driver, unlike RUTH's ISC duty on 0x0C82 channel 2) | this pass; CDT CDAN4-r3-1 |
| **Idle air (ISC)** | **not traced.** Connector pin 83 is "idle air control" on every 104-pin chart; HLOS writes an ISC period/width (so the ISC is a DUCE-type output in limp mode, INFERENCE). Which DCO or device channel carries it is open | UNKNOWN | C104 §2; V4R §3 |
| EVR, fuel pump, MIL/STO, fans | not traced for CDAN4 (pins 47, 80 on the charts) | UNKNOWN | C104 §2; V4R §9 |
| Stored codes | reporter 8:7A7E (CDAN), DTC words 1:5942...; not traced | open | V4R §8-9; PD 107 |

## 7. Dashboard RAM roles (none written in any ledger yet)

| Role | RAM | Scale | Label | Source |
|---|---|---|---|---|
| rpm | word 0x0182 | rpm x 4 | FACT addr / INFERENCE scale | V4R §7; §3 above |
| ECT | word 0x1550 ([Rec+D0], Rec = 0x1580) | °F (y / 8 of 1:2132) | FACT addr / INFERENCE unit | this pass |
| ACT | word 0x154E | °F | FACT / INFERENCE | this pass |
| VPWR | byte 0x1088 ([Re2+8]) | volts x 16 | FACT / INFERENCE | this pass |
| MAF flow | word 0x1358 ([Re8+D8]) | 0.1 kg/h | FACT / INFERENCE | this pass |
| MAF raw | word 0x01C8 | converter word | FACT | this pass |
| load | word 0x135A | 0x8000 = 1.0? | FACT / INFERENCE | V4R §7 |
| spark | word 0x138A | 0.25 deg BTDC, signed | FACT | V4R §7 |
| TP | word 0x04FA | 10-bit x 64 | FACT / INFERENCE (TP) | this pass |
| Stoich / AFR target | not traced | | UNKNOWN | - |
| closed loop, cranking, sync flags | not traced | | UNKNOWN | - |

Base registers (8:2403-8:2437, FACT): Rd4 0x0280, Rd6 0x0380, Rd8 0x0480, Rda 0x0680, Rdc 0x0880, Rde 0x0980, Re0 0x0A80, Re2 0x1080, Re4 0x1180, Re6 0x1280, Re8 0x1380, Rea 0x1480, Rec 0x1580, Ree 0x1680. Calibration bases (8:2062, FACT): Rf0 0x2060, Rf2 0x22C4, Rf4 0x25A4, Rf6 0x32EA, Rf8 0x3924, Rfa 0x40CC, Rfc 0x4450, Rfe 0x56DE (bank 1).

## 8. The engine: Ford 4.6 SOHC 2V Modular V8 (F7SF Thunderbird / Cougar, 1997)

Network note: en.wikipedia.org is not reachable from this session (DNS refused), and `research/10-sources` holds no 4.6 source, so every non-ROM value below is general knowledge (the ledger's `S-GK`, "no fetched source") and must be labelled INFERENCE until a source is fetched.

| Item | Value | Label | Source |
|---|---|---|---|
| Engine | 4.6 L SOHC 2-valve Modular V8, 90 deg, one chain-driven cam per bank | INFERENCE | S-GK; LED `valves` "4.6 GT 2 per cylinder" (S-MCD, FACT for the GT; the T-Bird 4.6 is the same 2V family, INFERENCE) |
| Cylinders | 8 | FACT | ROM, item 2 |
| Firing order | 1-3-7-2-6-5-4-8 | FACT | ROM 1:2E65 |
| Bore x stroke | 90.2 mm (3.552 in) x 90.0 mm (3.543 in) | INFERENCE | S-GK |
| Displacement | 4601 cm3 (281 cu in); calc pi/4 x 9.02^2 x 9.0 x 8 = 4600.6 | INFERENCE (calc from S-GK) | S-GK |
| Rod length | 150.7 mm (5.933 in) | INFERENCE | S-GK |
| Compression | 9.0:1 | INFERENCE | S-GK |
| Bank of cylinder | [1,1,1,1,2,2,2,2] (Ford: 1-4 right bank) | INFERENCE | ROM bank bytes 1:2E5D (FACT bytes) + Ford numbering |
| Ratings | 1996-97 Thunderbird/Cougar 4.6: about 205 hp @ 4500, 280 lb-ft @ 3000; 1996-98 Mustang GT 215 hp @ 4400, 285 lb-ft @ 3500 | INFERENCE | S-GK |
| Injectors | 19 lb/h class (about 2.39 g/s) | INFERENCE (weak); the FTE1 slope scalars are not traced | S-GK |
| Thermostat | opens about 188-195 °F (87-90 °C) | INFERENCE | S-GK; the existing files use the plant stand-in 89/100 °C |
| Max rpm | UNKNOWN (no ROM fuel cut traced; the plant stand-in is 6400) | UNKNOWN | - |
| Idle rpm | UNKNOWN (strategy target not traced) | UNKNOWN | - |

Format of the existing engine files (`emulator/definitions/engines/*.toml`, schema `engine/1`, format doc `docs/plans/engine-physics.md §6`): header `schema`, `id`, `name`, `note`; sections `[geometry]` (cylinders, bank_angle, bore, stroke, displacement, rod_length, compression, chamber_volume?, firing_order, bank_of_cylinder, valves_per_cyl, intake/exhaust_valve_d), `[cam]` (adv_duration/lift/ivo/ivc_abdc/evo_bbdc/evc/drive), `[induction]` (aspiration, manifold_volume, runner_length, variable_intake), `[ratings]` (+ `[ratings.curve] label`), `[fuel] octane_required`, `[friction]` (chen-flynn a/b/c/d, inertia), `[model]` (burn_ref, wiebe_a/m, heat_mult, knock_tau_mult), `[plant]` (displacement L, injector_low_flow / injector_flow g/s, injector_breakpoint g, thermostat_open/full degC, tp_closed/tp_wot counts, stoich, max_rpm) and `[sources]`. Every value is `{ v, unit, label, src }`; UNKNOWN entries keep the unit and drop `v`. `ford-302-ho-1989.toml` (8 cyl, 1-3-7-2-6-5-4-8, banks [1,1,1,1,2,2,2,2]) is the closest template; `ford-duratec-2.5-24v-v6.toml` shows the RUTH-era style (plant stand-ins labelled "carried over from its compiled defaults"). A ledger names its engine file in `[application.all] engine = { v = "<id>", ... }` (RUTH line 62; `ledger.rs` APPLICATION_FACTS).

## 9. What is still UNKNOWN that a minimal dyno proof needs, and stand-ins

The loader's engine capability (`emulator/src/ledger.rs`, engine block) requires: the `bench` capability with `[bench] koeo_ad_counts`; signals `pip` and `idm` on hsi pins, `isc` on an lso/hso/dco/dev pin, `maf`, `tp`, `ect`, `act`, `ego1` on ad/ext pins, `inj1..injN` on hso pins, the spark signal named by `output` on an hso pin; `[plant] injector_banks`, `driven_hsi`, `driven_ad`, `pips_per_rev`; `[plant.inputs] ego_inverted`; `[plant.ignition] output` and `pips_per_cycle` (a byte scalar with an address); functions with roles `maf.curve` and `thermistor.curve`; plus `vpwr_volts_per_count` when `vpwr` is named.

| Needed | Status | Labelled stand-in |
|---|---|---|
| `pip` pin | hsi:0, cylinder-rate | INFERENCE (strong), §3 |
| `idm` pin (required by the loader) | hsi:7 handler is a pulse-width monitor | `idm = hsi:7`, INFERENCE; `idm_inverted` UNKNOWN: stand-in true as RUTH ("the handler takes every entry, polarity a host choice") |
| `cid` | hsi:6 re-phase handler | optional; `cid = hsi:6`, INFERENCE; include in `driven_hsi` only if the injector sync needs it (not needed for spark) |
| `pips_per_cycle` scalar | code byte 1:7064 = 08 | `[scalar.pipsc] addr = "1:0x7064", width = "byte", reference = 8, label FACT, src XF-v4-21` |
| `saw_counter` | not ROM-decided for FTE1 | `"restart"`, INFERENCE, as RUTH |
| `isc` (required) | **UNKNOWN** which DCO/device channel | a placeholder pin with label UNKNOWN (e.g. one DCO of the 8:FB38 table), noting it only feeds idle air and has no effect at a held dyno rpm. Better: trace the writer of the ISC duty (lead: HLOS ISC period/width imply a DUCE channel; DCO widths are RAM 0x1306 + 2n) |
| `tp` | ad:3 (avg 0x04FA) | INFERENCE |
| `ect`, `act` | ad:8, ad:9 | FACT (DTC P0117/P0118, P0112/P0113 offsets), name FACT by DTC |
| `maf` | ext:1 | INFERENCE (strong) |
| `ego1`, `ego2` | ext:2, ext:3 | INFERENCE |
| `vpwr` + `vpwr_volts_per_count` | ext:8, 0.000427 | INFERENCE (same arithmetic as RUTH, §5) |
| thermistor.curve, maf.curve | 1:2132 (15 pairs), 1:20A4 (30 pairs) | FACT bytes; units INFERENCE |
| `koeo_ad_counts` | | `[["tp",176],["ect",631],["act",631]]` INFERENCE |
| EGO network | not traced | RUTH's `ego_inverted = true`, 65472 / 13094, INFERENCE (weak) |
| `maf_zero_flow_counts` | | 7488 INFERENCE |
| `injector_banks` | bytes 1:2E5D | `[0,0,0,0,1,1,1,1]` INFERENCE |
| `driven_hsi` / `driven_ad` | | `["pip","idm"]` (+ `"cid"`), `["tp","ect","act","maf","ego1","ego2","vpwr"]` |
| `pips_per_rev` | | 4, INFERENCE |
| Engine file | no 4.6 file exists | new `ford-modular-4.6-sohc-2v-v8` (name is a suggestion) with S-GK values labelled INFERENCE; injector flow to be fitted on the first run as RUTH's was |
| Crystal | 18 MHz | `[machine] states_per_second = 6000000` already in LED (INFERENCE strong) |
| LSI model | the CDAN4 rule (H3) | the emulator's default LSI model, as RUTH (no `lsi_model` key); check H1 0xE4->0x64, H2 0xE1->0xE1, 0xE7->0x67 |
| 0x0C80 window | must read bit 3 clear (H13) | default 0x00 device window (PD 89/90) |
| P1 rpm window | multi-spark below rpm word 0x1838/0x1900 | hold 2000-3000 rpm (rpm word 0x1F40-0x2EE0) |
| P2 gate | [0x13CD] must be 2 or 12 | read 0x13CD in the test; poke 1:3B6D cells inside the held (rpm, load) cell |
| Stoich / AFR target word, closed-loop flag, cranking flag | not traced | plant stoich 14.64 stand-in; no `[readings]`/`[phase]` needed for the dyno (RUTH has neither) |
| Which HSI0 edge fires | open | stand-in: plant drives PIP with both edges as for RUTH; `restart` counter tolerates two SAWs per read |

Sketch of the RUTH-shaped sections (values from the tables above; every label as given there):

```toml
[scalar.pipsc]       # addr "1:0x7064", width byte, reference 8, FACT (XF-v4-21; code byte, no cal byte)
[function.f_2132]    # role "thermistor.curve", word, y_signed, y_scale 0.125 °F, reference = 15 pairs above
[function.f_20a4]    # role "maf.curve", word, y_scale 0.1 kg/h, reference = 30 pairs above
[signals]  pip hsi:0 | cid hsi:6 | idm hsi:7 | saw hso:8 | inj1..inj8 hso:0..7 | tp ad:3 | ect ad:8 | act ad:9
           maf ext:1 | ego1 ext:2 | ego2 ext:3 | vpwr ext:8 | isc <UNKNOWN placeholder>
[bench]    koeo_ad_counts = [["tp",176],["ect",631],["act",631]]
[plant]    injector_banks [0,0,0,0,1,1,1,1]; driven_hsi ["pip","idm"]; driven_ad [...]; pips_per_rev 4   (no pats_*)
[plant.inputs]   ego_inverted true; maf_zero_flow_counts 7488; ego_zero_counts 65472; ego_counts_per_volt 13094; vpwr_volts_per_count 0.000427
[plant.ignition] output "saw"; pips_per_cycle "scalar.pipsc"; idm_inverted true; saw_counter "restart"   (no selector / edis_from)
[machine]  states_per_second 6000000 (present)   [profile] capabilities ["definition","bench","engine"]
```
