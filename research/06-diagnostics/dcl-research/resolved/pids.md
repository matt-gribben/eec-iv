# PIDs of X1L (b35a6967) and ZA0 (CBAZA): names, units, scales, from the code and from runs

Key: `pids`. Branch `dcl-2` at `5131def`, run in a detached worktree (`wt-pids`, removed at the end).
Evidence files are under `scratchpad/dcl-resolve/pids/`. Labels: FACT (code or run, cited),
INFERENCE, UNKNOWN (only for facts outside the ROM), CONFLICT. Where a name is still a guess the
quantity, its writer and its run values are given as FACT and the name as INFERENCE.

## 0. Method and tools

- `pids/pidxref.rs` (a `dclscan` bin, copied here): runs one image from reset with a PIP square wave
  on HSI0 (X1L 3 PIPs/rev, ZA0 4), other square waves (`sq=pin:half`), fixed A/D inputs
  (`ad=ch:counts`), optional pokes (`orat=t:addr:mask`) and dumps; logs every instruction that reads
  or writes each PID's RAM (A operand and register operands, plus a byte-diff after each step for
  writes); prints the value the PID handler sends. `spout=ch` measures the spark advance from the
  SPOUT rising edges against the PIP rises (the emulator's `tfi_advance` rule, PIP rise at 10° BTDC).
  `hsopw` prints HSO pulse widths.
- The engine plant (`engine.rs`) runs only GUFB's pinout and X1L/CBAZA have only the `dcl`
  capability, so the "plant" here is the synthetic PIP wave plus fixed sensor counts. Every value
  check below is against those inputs.
- Listings: `pids/x1l.lst`, `pids/za0.lst` (the `listing raw` tool, 2000-FFFF). Runs:
  `pids/x1l-1500.txt`, `pids/za0-1500.txt` (xref, 10 s), `pids/*-fast-{800,3000,5000}.txt`,
  `pids/*-inrange-1500.txt` (sensors in range), `pids/x1l-koeo-sweep.txt`,
  `pids/za0-koeo-sweep.txt`, `pids/fmem-sweep.txt`, `pids/x1l-adtable.hex`, `pids/za0-adtable.hex`,
  `pids/x1l-tables.hex`, `pids/za0-tables.hex`.
- Base pointers (FACT, run): X1L R72=0180 R74=0280 R76=0380 R78=0480 R7a=0580 R7c=0780,
  Rf0=9A00 Rf4=9D36 Rf6=A5D0 Rf8=A664 Rfa=AD44 Rfe=AFE8. ZA0 R72=0180 R74=0280 R76=0380 R78=0480
  R7a=0580 R7c=0680 R7e=08CE, Rf0=D8E4 Rf2=DAFA Rf4=DCCC Rf6=E674 Rfa=EF5A Rfc=F232 Rfe=FD8A.
  Short-indexed displacements are signed (`[R72+90]` = 0x0110).

## 1. How a PID value is formed (FACT)

- X1L `4241-4282`, ZA0 `5a1b-5a5f`: entry = table + 3*(PID-1); address low, high, flags. Flag
  bit 7: word, else byte (`ldzbw`, zero-extended). The word is shifted right by the flags register
  (`shrw R3a,R32`); the 8061 uses the low 5 bits of the count register (emulator `cpu.rs:479`). In
  every entry of both tables bits 4-6 are 0, so the shift is `flags & 0x0F`: FACT.
- `4311` / `5af1`: the low 12 bits are kept, the top nibble is replaced by parity. So a word PID with
  shift 0 (X1L 04, 1A, 1B; ZA0 1A, 1B) sends the low 12 bits; a signed value is a 12-bit two's
  complement; a byte PID of a signed byte (ECT, ACT) arrives zero-extended (0x00-0xFF) and must be
  sign-extended from 8 bits by the host.
- Address 0 reads R0 = 0: those PIDs always send 0 (FACT).
- **Table length (FACT).** X1L: 36 entries, PIDs 01-24 (0x459A-0x4605); 0x4606-0x460B is a word table
  indexed by cylinder count (`5fde push [R14+4606]`, R14 = [Rfe+f]-4), code from 0x460C. ZA0: 57
  entries, PIDs 01-39 (0x5DDC-0x5E86), code from 0x5E87.
- **No bound on the PID number (FACT).** Command 41 (X1L `42a8-42c6`, ZA0 `5a81-5a9f`) stores the low
  byte of each slot; FFFF or a parity/XOR failure stores 0 (PID 00, skipped by 21). Command 21 indexes
  the table with no limit. PID 25-FF on X1L and 3A-FF on ZA0 decode bytes that are not PID entries
  (X1L PID 25 = `00 19 AB` = word at 0x1900, shift 11); what those addresses read on a module depends
  on which memory is fitted (UNKNOWN, hardware).

## 2. A/D results and what each channel is (FACT unless marked)

A/D scan tables (FACT): X1L `3abb-3ae6` with table 0x3AEC; ZA0 `5101-512c` with table 0x5132. Each
result is stored left-justified (`an3b R34,R4,f0; ldb R35,R5`): RAM = count10 << 6. The A/D PIDs use
shift 6, so they send the 10-bit count (0-1023). Run: every A/D PID equals the count fed
(`*-1500.txt`, `*-inrange-1500.txt`).

| Ch | X1L RAM | ZA0 RAM | Sensor | Evidence | Label |
|---|---|---|---|---|---|
| 0 | - | 0118 | TOT (transmission oil temperature) thermistor | ZA0 `79ab-79bd`: range check [Rfc+24]/[Rfc+26], then word function 0xD976 (-320 at high counts to 2416 at low counts, a thermistor shape); no KOEO code at 5 or 1020 | quantity FACT; name TOT INFERENCE |
| 1 | 010e | 010a | VCAL (ratiometric reference) | divisor of MAF and VPWR: X1L `4f78 divw R50,[010e]`, `5a2a-5a33`; ZA0 `6605-6616`, `78b6` | FACT (role) |
| 2 | 010a | 0106 | VPWR | KOEO: X1L code 19 goes at 1020 counts; ZA0 513 goes at 1020 | FACT |
| 3 | 010c | 0108 | OCC (output circuit check, the KOEO actuator test) | X1L `303f-3073` and ZA0 `42c3-42d2` are GUFB `Sub71`/`Sub72` (7aa1-7ad5) instruction for instruction: save [OCC], switch an output, compare abs(difference) with a per-circuit limit, post the code | FACT |
| 4 | 011a | 0116 | EGO bank 2 | X1L `5981-599f`: compared with 0xD5C0 (855 counts), Rea.6 rich flag, bank 6 to `5a9d`; ZA0 `77b4-77d5`: classifier `7988` (0xD600/0x8BC0/0x6B00), Reb.7 | FACT (EGO input); "bank 2" INFERENCE |
| 5 | - | 0256 | not in any PID | | |
| 6 | (read elsewhere) | 011c | MAF | KOEO: X1L 26 → 56 at 1020; ZA0 159 → 158 at 1020; FMEM bit 3 both | FACT |
| 7 | 011e | 011a | TP | KOEO: X1L 63 at 5, 53 at 1020; ZA0 122/123; FMEM bit 4 both | FACT |
| 8 | 0110 | 010c | ECT | KOEO: X1L 61/51; ZA0 117/118; FMEM bit 7 both | FACT |
| 9 | 0112 | 010e | ACT (IAT) | KOEO: X1L 64/54; ZA0 112/113; FMEM bit 5 both | FACT |
| 10 | 0116 | 0112 | X1L: two-state input (≥ 0x8000 sets Re7.7, `5908-5912`), NDS by GUFB's layout; CBAZA: transmission range sensor (six windows at Rfc+10E, `79f4-7a42`, code to [023b]); the routine runs only when [E684] ≥ 4 (FCL0, S4M1, U4P0, W4H0 = 7; ZA0, J4J1, L4C1, T4M0 = 0) | code; FCL0 run | FACT (behaviour); NDS name INFERENCE |
| 11 | 0118 | 0114 | EGO bank 1 | X1L `595e-597c` (0xD5C0, Rea.7, bank 5); ZA0 `778a-77ae` (`7988`, Rea.7) | FACT (EGO input); "bank 1" INFERENCE |
| 12 | 0114 | 0110 | EVP (EGR valve position) | ZA0 KOEO 327 at 5, 337 at 1020. X1L (no KOEO code): `5689-56a1` range check → [0206], FMEM Re0.6; [0206] is the feedback of the EGR duty loop `7881-78d2` (error = desired [03e4]/2 − [0206]/2 → Rd6) | ZA0 FACT; X1L FACT (role from the EGR loop) |

Code meaning source: Ford's two- and three-digit code lists, `research/06-diagnostics/tables.md` §8-§9
(51/61 ECT, 54/64 ACT, 53/63 TP, 26/56 MAF, 19 VPWR; 117/118 ECT, 112/113 IAT, 122/123 TP, 158/159
MAF, 327/337 EVP, 513 internal voltage). The pairing of channel and code is FACT from the runs.

KOEO triggers used (FACT, runs): X1L starts the self-test with HSI3 low (STI) and writes the list at
0x382 (`x1l-koeo-sweep.txt`; baseline `22 26 23 79 19 85 87`; with a 159 Hz wave on HSI2, 22 goes).
ZA0 does not start on any single HSI low in 14 s; setting R4e bit 1 (the bit command 25 sets at
`5c5f`) starts it and the list at 0x72A fills within 4.5 s (baseline `159 121 334 539 513 552 553
556 564`). That also settles the research's "INFERENCE that the flag starts the self-test" for ZA0:
FACT.

## 3. Per-PID results

Units below are of the value **sent** (12 bits after the shift). "RAM scale" is per count of the
RAM variable.

### X1L (b35a6967), table 0x459A, 36 entries

| PID | Entry | Name | Unit and scale of the sent value | Evidence | Label |
|---|---|---|---|---|---|
| 01 | [00a8] w >>4 | N, engine speed | rpm = sent × 4 (Ra8 = rpm × 4) | `5ec4-5ef2`: constant(cyl)/PIP period. Runs: 800→200, 1500→374, 3000→749, 5000→1248 sent | FACT |
| 02 | none | (MAP slot) | always 0 | entry `00 00 00` | FACT |
| 03 | [07bd] b | BP, barometric pressure (KAM, learned) | 0.125 inHg per count (INFERENCE); 128-240 = clamp | KAM word 07BC, high byte; learned at high load from (air charge / R3a) × 0x77AE (29.92 × 1024) at `5c64-5cab`, clamped to [Rf8+62]=0xF000 / [Rf8+64]=0x8000; default [Rf6+7e]=0xC0 (`2107-211b`). The consumer `58aa-58b7` multiplies by [07bd] and divides by 0x1DE0 = 239 × 32, as GUFB `5222` divides Bp by 0xEF (239 = 29.88 inHg at 1/8 inHg). In-range run: 197-216 while learning | quantity FACT; scale INFERENCE. CONFLICT to settle: with the 0x77AE form the learned byte is 119.7 × (air/R3a), which equals 239 at standard only if air/R3a = 2 there; R3a's scale (function call `542b` on ACT) is not traced |
| 04 | [00be] w | SAFTOT, spark advance | ° BTDC = sent/4, signed 12-bit | `7cb7-7cba`. This is the advance **before** the interrupt adders: `4b2f-4b5e` adds a per-cylinder byte, clamps to [Rf8+26]/[Rf8+27] and stores the result to 025A, which drives SPOUT. Runs (adders 0): 70→17.54° measured, 101→25.0°, 104→26.03° (the 800 rpm point, 40, measured 1.3-1.8° late and is left out) | FACT |
| 05 | [0112] w >>6 | IACT | A/D count 0-1023 (ch 9) | §2 | FACT |
| 06 | [0110] w >>6 | IECT | A/D count (ch 8) | §2 | FACT |
| 07 | [0114] w >>6 | IEVP (IEGR in doncreat0r's list) | A/D count (ch 12) | §2 | FACT |
| 08 | [0118] w >>6 | IEGO1 | A/D count (ch 11) | §2 | FACT |
| 09 | [011e] w >>6 | ITP | A/D count (ch 7) | §2 | FACT |
| 0A | none, flags 86 | (an A/D slot with no channel) | always 0 | entry `00 00 86` | FACT |
| 0B | [010e] w >>6 | IVCAL | A/D count (ch 1) | §2 | FACT |
| 0C | [035c] w >>4 | FUELPW1, injector pulse width bank 1 | 76.8 µs per count (RAM × 4.8 µs), injector offset not included | `52e3-52f9`: off time = on time + 2 × [035c] (2.4 µs ticks). Run: 2×1446×2.4 = 6940.8 µs + offset = 9753.6 µs measured on HSO 6/7 | FACT |
| 0D | [0360] w >>4 | LAMBSE1, desired λ bank 1 | λ = sent/2048 | `6d00-6d16` is GUFB `Sub21` (4c68) instruction for instruction: fuel = air × 0x117C / Lambse × KAMRF [07b4]; GUFB `ram.lambse1` 1/32768 | FACT |
| 0E | [00d4] b | APT, throttle mode | 0xFF closed, 0 part, 1 WOT (a signed byte: -1/0/1) | `564e-5667`: sets 1 with R24.0 (WOT), FF clearing it, 0; readers test bit 7 and compare with 1 (`8b73`) | FACT |
| 0F | [00ae] b | ACT | °F = 2 × (signed byte) | `56a8-56d0`: ch 9 through function 0x9D08, bytes equal GUFB `function.thermistor` (y_scale 2 °F) | FACT |
| 10 | [00ad] b | ECT | °F = 2 × (signed byte) | `56d6-5738`: ch 8 through 0x9D08, filtered (`54a6`); FMEM ramp at `56f5-5716` | FACT |
| 11 | [0366] b | VBAT | 1/16 V per count (INFERENCE), saturates at 255 | `5a24-5a75`: VPWR × cal/VCAL, filtered. Runs: VPWR 300/500 at VCAL 512 → 131/218 = 0.4367 × count; GUFB VPWR 0.02737 V/count × 16 = 0.4379 | arithmetic FACT; volts INFERENCE (input divider is hardware) |
| 12 | none, flags 84 | | always 0 | | FACT |
| 13 | [00d6] w >>4 | EGRDC, EGR duty | % = sent × 100/2048 (clamp 0x7333 = 90 %) | `7881-791c`: PI loop on EVP error, clamp 0x7333; 0 when EGR is off (`78cd`, `7917`). 0 in every run here (EGR off). ZA0's Rd6 goes through the DUCE duty routine with 0x8000 = 100 % | writer FACT; 0x8000 = 100 % on X1L INFERENCE (its EVR output code is not read) |
| 14 | none | | always 0 | | FACT |
| 15 | [00b4] w >>4 | ISCDTY, idle air duty | % = sent × 100/2048 | `8645-8671` clamp 0x8000; `86fc`: on time = Rb4 × 0x1458/65536 ticks of a 0xA2C-tick (6.25 ms) period, so 0x8000 = 100 % | FACT |
| 16 | none | | always 0 | | FACT |
| 17 | [00ab] b | VSBAR, filtered vehicle speed | 0.9 per Hz of VSS; mph = sent/2 at 8000 pulses/mile | `5de6-5e2b` is GUFB `Update_MPH` (3ce5-3d59) instruction for instruction (96,000,000 / ticks per pulse, then filter); high byte of Raa. Run: 66.67 Hz on HSI5 → 60 | FACT (Hz); mph INFERENCE (GUFB XDF LSFVS = X/2 mph; pulses/mile is the sensor) |
| 18 | [0272] w >>4 | VS, unfiltered vehicle speed | 14.4 per Hz; mph = sent/32 at 8000 ppm | `5e1d`. Run: 66.67 Hz → RAM 15360 (230.4 × f) | FACT (Hz); mph INFERENCE |
| 19 | none | | always 0 | | FACT |
| 1A | [0500] w | BITMAP_0 | bits (sent = low 12 bits) | `6e8f-6ebb`: b5 Rea.1 (set at `5a15` when cal [Rf6+3] ≠ 0 and Rc9.6); b6 Re7.7 (ch 10 ≥ 512, `5908-5912`); b7 R46.7 (on while [0144] < 0x400, i.e. less than 1 s since the last PIP: `74b5-74c6`, the fuel-pump rule); b8 R47.6 and b9 R46.0 (set together at `8c40-8c43`, cleared at `8b9f-8ba2` when a sensor in Re0 & 0xB8 has failed); b10 R47.1 (cleared at `3f04`); b11 R46.6 (`8d7e-8de3`: throttle mode, [Rf6+48..4b] thresholds, the WOT A/C cut-out pattern) | bit sources and conditions FACT; names (fuel pump b7, A/C cut-out b11) INFERENCE; R46/R47 as the LSO/BIDI output images INFERENCE |
| 1B | [0502] w | BITMAP_1 | bits | `6ebf-6ed9`: b0 = not Re3.4 (Re3.4 set at `67ac` with LAMBSE, cleared `67e0`); b1 R27.4 (= Rc9.0, `5952-5958`); b2 Rea.3 (set `8dec` when Ree.7 and R46.6 clear, cleared `8df0`); b4 Rc8.7 | bit sources FACT; names INFERENCE (not assigned here) |
| 1C | [011a] w >>6 | IEGO2 | A/D count (ch 4) | §2 | FACT |
| 1D | [035e] w >>4 | FUELPW2 | as 0C | `5057` | FACT |
| 1E-23 | [0508]-[050d] b | none | always 0 | no instruction reads or writes 0508-050D except the RAM clear at `203d`: text search of the listing (`+508`..`+50d`, `R7a+88`..`+8d`, immediates), byte search of the image for `08 05`..`0d 05` (every hit is a shift count or the PID table itself, `pids/hitline.py`), and the xref run. The UART buffer is 0x50E-0x513 (`40a3`) | FACT |
| 24 | [00e0] b | FMEM_FLAGS, sensor failure flags | bits | runs (`fmem-sweep.txt`): b2 MAP/BP frequency missing (clears with 159 Hz on HSI2), b3 MAF, b4 TP, b5 ACT, b7 ECT; b6 EVP (`5686`, set by the code-setting routine `2d63`) | FACT (b2-b5, b7); b6 FACT from code, not run |

### ZA0 (CBAZA), table 0x5DDC, 57 entries

| PID | Entry | Name | Unit and scale | Evidence | Label |
|---|---|---|---|---|---|
| 01 | [00ac] w >>4 | N | rpm = sent × 4 | `7f0f-7f34`. Runs 800→200, 1500→374, 3000→750, 5000→1250 | FACT |
| 02 | none | | 0 | | FACT |
| 03 | [085f] b | BP (KAM) | 0.125 inHg (INFERENCE) | same scheme as X1L (`7d57-7dbc`, 0x77AE); clamps [Rf2+8] = [Rf2+a] = 0xE000, default [Rf6+e2] = 0xE0: BP is fixed at 224 in this calibration | FACT (quantity, fixed value); scale INFERENCE |
| 04 | [046c] **byte** | SAFTOT, low byte | ° BTDC = sent/4, **0-63.75° only** | `6336 stw R54,[046c]` writes a signed word; the PID reads its low byte. Runs: 40→10.0°, 120→30.0° measured on HSO 8 | FACT. A negative advance arrives as 0xF8 etc. (reads as 62°); the host cannot tell |
| 05-09, 0B, 1C | A/D | IACT, IECT, IEVP, IEGO1, ITP, IVCAL, IEGO2 | A/D counts | §2 (ZA0 channels: 9, 8, 12, 11, 7, 1, 4) | FACT |
| 0A, 12, 14, 16, 19, 31, 39 | none | | 0 | | FACT |
| 0C / 1D | [0328] / [032a] w >>4 | FUELPW1 / 2 | 76.8 µs per count (INFERENCE) | writer `6a8f` (interrupt); readers `6ca3`, `7067` (copied to 0396 + 2·n per injector). Run: 2×3580×2.4 = 17.18 ms + offset = 19.45 ms measured | quantity FACT; the ×2 tick factor INFERENCE (ZA0's add to the HSO time is not read) |
| 0D / 2C | [032c] / [032e] w >>4 | LAMBSE1 / 2 | λ = sent/2048 | `864c-8650` writer same form as X1L; `8b82-8b86`: air/(0xEA3D × Lambse) where 0xEA3D = 14.64 × 4096 | FACT |
| 0E | [00d8] b | APT | FF/0/1 | `7414-7427` as X1L | FACT |
| 0F / 10 | [00b0] / [00af] b | ACT / ECT | °F = 2 × signed byte | function 0xDAE6, bytes equal GUFB's thermistor (`7478`, `7511-753c`) | FACT |
| 11 | [0331] b | VBAT | 1/16 V (INFERENCE) | `78fd-7935`, same arithmetic and same run result as X1L | as X1L |
| 13 | [00d6] w >>4 | EGRDC | % = sent × 100/2048 | output `9b91`: `d38b` writes high word of (2 × Rd6 × period) to DUCE DCO, so 0x8000 = 100 % | FACT |
| 15 | [00be] w >>4 | ISCDTY | % = sent × 100/2048 | `a5c2-a5dd` clamp 0x8000; output `a67d` → `d38b` ch 0 | FACT |
| 17 / 18 | [047d] b / [047e] w >>4 | VSBAR / VS | as X1L (0.9 and 14.4 per Hz; mph = sent/2 and sent/32 at 8000 pulses/mile) | `7af1-7bcc` (VSS routine, same form). Run: 66.67 Hz on HSI5 → [047d] 60, [047e] 15360 | FACT (Hz); mph INFERENCE |
| 1A | [052e] w | BITMAP_0 | bits | `8c9a-8cb4`: b5 Rd3.6, b6 Re7.7, b7 R46.7, b11 R28.3 | sources FACT |
| 1B | [0530] w | BITMAP_1 | bits | `8cb8-8ce2`: b0 = not Re2.4, b2 [07c7].1, b4 = not R8f.7, b5 R46.0, b6 R47.5, b8 R28.6 | sources FACT |
| 1E-23 | [053b]-[0540] | none | always 0 | no reference: text search of the listing, byte search for `3b 05`..`40 05` and `7a bb`..`7a c0` (hits: the PID table at 5E33-5E42 and branch displacements at 21a7, 21b8, 3839, cfb6, cff4; DD66 is calibration data) | FACT |
| 24 | [00a0] b | FMEM_FLAGS | bits | runs: b3 MAF, b4 TP, b5 ACT, b7 ECT; b6 EVP (`7446`) | FACT |
| 25 | [00a1] b | FMEM_FLAG2 | bits | written by the code-setting routine `40c5-40e6` (as Ra0), `2dcf` (clears b5), `3089` (clears b6); b6 selects the VSS default path (`7bb6`) | quantity FACT; bit names INFERENCE (b6 = VSS failure) |
| 26 | [0314] w >>4 | MAF voltage | V = sent/256 × VCAL/2.5 (sent/256 V at nominal VCAL) | `6605-6616`: [011c] (ch 6) × 0x2800 / [010a] (VCAL). Runs: ch6 400/VCAL 100 → 40960; ch6 120/VCAL 512 → 2400 | FACT; 2.5 V VCAL INFERENCE |
| 27 | [0318] w >>4 | LOAD | fraction = sent/2048 | `257e-258c`, `812a-8138`, `90ec-90fe`: air charge [0378] × 32768 / [Rf4+22]; falls with rpm at fixed MAF (800→1370, 3000→1129, 5000→754 sent) | FACT (form); "fraction of the calibrated maximum charge" INFERENCE |
| 28 / 29 | [085a] / [085c] w >>4 | KAMRF1 / 2 | 256 RAM = 1.0 (sent 16 = 1.0) | `905d-9099`: 2-D KAM table lookup + 0x80; multiplies the fuel at `8b77-8b7f` | quantity FACT; 1.0 = 256 INFERENCE (value with empty KAM) |
| 2A | [0620] b | DSDRPM, desired idle | rpm = sent × 16 | `a1a1-a1ad`: [0620] << 6 compared with Rac (rpm × 4). Run: 53 → 848 rpm warm, 68-73 cold | FACT |
| 2B | [00d4] w >>4 | RATCH, closed-throttle TP | TP count = sent/4 | `763d-767e`, `820e-8246`: minimum of TP, capped at [Rf0+2]; Raa − Rd4 = relative TP. Run: TP 180 → 0x2D00 | FACT |
| 2D | [00cc] b | ATMR1, seconds since leaving crank | 1 s per count | copy of the timer [018c] kept by the table-driven timer routine (`cf73-d005`, table D28C); cleared with Re1.7 at `d015-d01f`. Runs: ZA0 5 at 6 s, 7 at 8 s; FCL0 13 at 14 s | count rate FACT; reset event (Re1.7 = crank) INFERENCE |
| 2E | [0108] w >>6 | IOCC (A/D ch 3) | count | §2 | FACT |
| 2F | [0112] w >>6 | A/D ch 10, transmission range sensor (MLP) | count | §2; the window ladder `79f4-7a42` (FCL0 run below) | FACT |
| 30 | [026c] w >>4 | transmission: a 0x8000-clamped fraction from a table lookup × [02f4] (`c553-c570`), ramped at `c6e9-c6f4` | % = sent × 100/2048 if it is a duty (INFERENCE) | writers FACT; 0 in ZA0 (routine off, [E684] = 0) and in the FCL0 run | quantity FACT; name (shift/EPC pressure duty) INFERENCE |
| 32 | [0239] b | current gear (shift scheduler) | code 2, 4, 6, ... | `b0d4-b10f`: written with KAM [0852] after up/down-shift steps (`b27d`, `b1f6`); start value [Rfc+23] = 6. FCL0 run: 2, 4, 6 | FACT (writer, values); gear = code/2 INFERENCE |
| 33 | [02c2] w >>4 | follows [0280]: 4 × [0280] capped (`c6fb-c70b`) or rate limited (`c901-c914`) | | FCL0 run: 0x3FC0 | writers FACT; name INFERENCE (filtered slip) |
| 34 | [0280] w >>3 | abs([02c6] − [02a2]) (`a959-a965`, `c955-c95c`) | rpm = sent × 2 (RAM is rpm × 4) | FCL0 run at 1500 rpm, 60 mph-equivalent VSS: 5894-6000 = Rac, i.e. the second term was 0 | RAM unit FACT (run); name (converter slip) INFERENCE |
| 35 | [029a] w >>4 | [02d6] × k / 128, k = 0x200·8/VCAL clamped to 0x79-0x86 (`78ad-78df`) | | 0x5500 at VCAL 512, 0x58FC at VCAL 100 | arithmetic FACT; what [02d6] is: not traced (its writer is the next step) |
| 36 | [028e] b | a calibration byte chosen by transmission state (`b7e3-b811`: FF when Rb5.4, else [Rfc+10c] limited by [Rfc+f6] under failure flags) | | FCL0 run: 0, 8, B4, FF | writer FACT; name INFERENCE (TCC/shift-solenoid duty byte) |
| 37 | [0118] w >>6 | ITOT (A/D ch 0) | count | §2 (thermistor-shaped function 0xD976, -40 to 302 if 1/8 °F) | count FACT; name INFERENCE |
| 38 | [023b] b | transmission range (selector) code | 02, 04, 08, 0A, 0C, 06 | `79f4-7aa2`: ch 10 against six windows at [Rfc+10E] (FCL0: 60-202, 202-349, 349-502, 502-661, 661-826, 826-970 counts) → codes from 0x79C5 (`0e 0c 0a 08 04 02`), window 5 from [R82+fd], 6 forced at `7a9f`. FCL0 run (`pids/fcl0-xref.txt`): 100→02, 280→04, 420→08, 580→0A, 720→0C, 900→06. ZA0: routine off ([E684] = 0, `79cb`), 023B keeps its start value 0x0E | FACT; position names (P/R/N/D/2/1) INFERENCE |

## 4. Comparison with doncreat0r's list (technical-notes §14.6)

Matches the code: 01 N, 04 SAFTOT, 05 IACT, 06 IECT, 07 IEGR (an EVP input), 08 IEGO1, 09 ITP, 0B
IVCAL, 0C FUELPW1, 0D LAMBSE1, 0E APT, 0F ACT, 10 ECT, 11 VBAT, 13 EGRDC, 15 ISCDTY, 17 VSBAR,
18 VS, 1A/1B bitmaps, 24/25 FMEM flags, 26 MAF, 27 LOAD, 28 KAMRF1, 2A DSDRPM, 2B RATCH.
Differs: 02/03 (doncreat0r MAP/BP): 02 has no RAM in either strategy; 03 is the learned BP. 12
(MAP_FREQ): no RAM in either. The ledger's existing INFERENCE names (01, 05-09, 0B) are confirmed.

## 5. What the profile and the session should change

**Ledger (`[dcl.pids]`, ledger-format §4.19).** Allow, besides `v`, `label`, `src`:
`unit` (string), `scale` (number or "1/n"), `offset` (number, default 0), `signed` (bool: the 12-bit
value is two's complement), `sign8` (bool: a signed byte sent zero-extended), `bits` (table of
`b<n> = "name"` for bitmaps), `note`. Mirror `[ram.*]`. Add a `[dcl]` key `pid_count` (FACT: X1L 36,
CBAZA 57). Proposed entries (label as in §3):

```toml
# X1L
p01 = { v = "N", unit = "rpm", scale = 4, label = "FACT", src = "X1L 5ec4-5ef2; runs pids/x1l-fast-*.txt" }
p02 = { v = "none", scale = 0, label = "FACT", src = "entry 00 00 00 at 0x459D" }
p03 = { v = "BP", unit = "inHg", scale = 0.125, label = "INFERENCE", src = "X1L 5c64-5cab, 2107-211b; scale from GUFB ram.bp", note = "learned barometric pressure, KAM 0x7BD" }
p04 = { v = "SAFTOT", unit = "° BTDC", scale = 0.25, signed = true, label = "FACT", src = "X1L 7cb7-7cba, 4b3c; SPOUT runs" }
p05 = { v = "IACT", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 9; KOEO 54/64" }
p06 = { v = "IECT", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 8; KOEO 51/61" }
p07 = { v = "IEVP", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 12; EGR loop 7881-78d2" }
p08 = { v = "IEGO1", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 11; 595e (855-count threshold)" }
p09 = { v = "ITP", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 7; KOEO 53/63" }
p0b = { v = "IVCAL", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 1; divisor at 4f78, 5a2a" }
p0c = { v = "FUELPW1", unit = "ms", scale = 0.0768, label = "FACT", src = "X1L 52e3-52f9; run", note = "without the injector offset" }
p0d = { v = "LAMBSE1", unit = "λ", scale = "1/2048", label = "FACT", src = "X1L 6d00-6d16 = GUFB Sub21" }
p0e = { v = "APT", sign8 = true, label = "FACT", src = "X1L 564e-5667", note = "-1 closed, 0 part, 1 WOT" }
p0f = { v = "ACT", unit = "°F", scale = 2, sign8 = true, label = "FACT", src = "X1L 56a8-56d0; function 0x9D08 = GUFB thermistor" }
p10 = { v = "ECT", unit = "°F", scale = 2, sign8 = true, label = "FACT", src = "X1L 56d6-5738" }
p11 = { v = "VBAT", unit = "V", scale = 0.0625, label = "INFERENCE", src = "X1L 5a24-5a75; runs (0.4367 per VPWR count at VCAL 512)" }
p13 = { v = "EGRDC", unit = "%", scale = 0.048828125, label = "INFERENCE", src = "X1L 7881-791c (clamp 0x7333)" }
p15 = { v = "ISCDTY", unit = "%", scale = 0.048828125, label = "FACT", src = "X1L 8645-8671, 86fc" }
p17 = { v = "VSBAR", unit = "mph", scale = 0.5, label = "INFERENCE", src = "X1L 5de6-5e2b = GUFB Update_MPH; 0.9 per Hz FACT; 8000 pulses/mile from GUFB XDF" }
p18 = { v = "VS", unit = "mph", scale = 0.03125, label = "INFERENCE", src = "as p17; 14.4 per Hz FACT" }
p1a = { v = "BITMAP_0", label = "FACT", src = "X1L 6e8f-6ebb", bits = { b5 = "Rea.1", b6 = "NDS (ch 10 >= 512)", b7 = "R46.7", b8 = "R47.6", b9 = "R46.0", b10 = "R47.1", b11 = "R46.6" } }
p1b = { v = "BITMAP_1", label = "FACT", src = "X1L 6ebf-6ed9", bits = { b0 = "not Re3.4", b1 = "R27.4", b2 = "Rea.3", b4 = "Rc8.7" } }
p1c = { v = "IEGO2", unit = "A/D counts", scale = 1, label = "FACT", src = "ch 4; 5981 (855-count threshold)" }
p1d = { v = "FUELPW2", unit = "ms", scale = 0.0768, label = "FACT", src = "X1L 5057" }
p1e = { v = "none (always 0)", label = "FACT", src = "0x508 never written" }  # also p1f-p23
p24 = { v = "FMEM_FLAGS", label = "FACT", src = "runs pids/fmem-sweep.txt", bits = { b2 = "MAP/BP", b3 = "MAF", b4 = "TP", b5 = "ACT", b6 = "EVP", b7 = "ECT" } }
```

CBAZA: the same keys for 01, 05-0B, 0C-11, 13, 15, 17, 18, 1A-1D, 24 (with its own `src`s from §3),
plus `p04` with `scale = 0.25` and a note "low byte of the advance word: 0-63.75°, a negative
advance reads high", `p26 = MAF voltage, V, 1/256`, `p27 LOAD 1/2048`, `p28/p29 KAMRF 1/16`
(INFERENCE), `p2a DSDRPM rpm 16`, `p2b RATCH, A/D counts, 0.25`, `p2c LAMBSE2`, `p2f ITRS`,
`p2d ATMR1, s, 1`, `p2e IOCC`, `p32` gear code, `p34` slip rpm scale 2, `p37 ITOT`, `p38`
transmission range code; 30, 33, 35, 36 with the INFERENCE names of §3.

**Session `dcl_pids`.**
- Refuse a PID above `pid_count` ("dcl_pids: PID 0x25 is past this strategy's PID table (36
  entries); the ECU reads bytes that are not a PID entry there"), or, if the owner prefers to let it
  run (the ECU accepts it), return `in_table: false` and no name. `dcl_send` stays the raw path.
- Each value: add `value` = decoded (sign per `signed`/`sign8`, then × scale + offset), `unit`,
  `label` of the scale; keep `raw` and `entry`.

**Tests (`tests/dcl_session.rs`).**
1. X1L at a PIP wave of 1500 rpm (3/rev): PID 01 raw = 374 ± 1, value 1496-1500 rpm; ZA0 (4/rev) the
   same.
2. X1L PID 04 value equals the advance measured from SPOUT within 0.25° (in-range sensors: 25.0°);
   ZA0 PID 04 = 40 → 10°.
3. A/D: feed distinct counts; PIDs 05-09, 0B, 1C (and ZA0 2E, 2F, 37) return them exactly (the
   existing check, extended to every A/D PID).
4. ECT/ACT: in-range counts 136/564 → PID 10 = 94 (188 °F), PID 0F = 41 (82 °F) in both.
5. VSS: X1L with 66.67 Hz on HSI5 → PID 18 raw 960, PID 17 raw 60.
6. ZA0 PID 26 with ch6 120 and VCAL 512 → raw 150 (RAM 2400).
7. Refusal past the table: X1L PID 0x25, ZA0 PID 0x3A.
8. Every member of CBAZA: the 57 entries are the same bytes (checked here: 0x5DDC-0x5E86 hash the
   same in all eight images); extend the existing span check from 27×3 to 57×3 bytes.
9. CBAZA transmission range (FCL0, a member with [E684] = 7): `set_ad` ch 10 = 100, 280, 420, 580,
   720 → PID 38 = 2, 4, 8, 10, 12; ZA0 keeps 14.

Feasibility: the session has `set_ad`, `set_hsi`, `set_pip_rpm` and `set_hsi_wave`
(`session.rs:1425-1477`), refused only when the plant drives that pin; a `dcl`-only strategy has no
plant, so tests 1-6 and 9 can run through the session after `dcl_attach`/`dcl_handshake`. Test 2
needs the HSO edge record (`cpu.bus.periph.hso_edges`), which the test can read through `s.cpu()`.
