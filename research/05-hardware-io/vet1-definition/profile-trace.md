# VET1 (50a1cbf8) engine profile: static ROM trace

Image `research/09-calibrations/50a1cbf8/roms/VET1.BIN` (57344 bytes, one member). Worktree
`.claude/worktrees/edis-e4`. Sections 1-13 are the static trace, corrected where the runs
disagreed (each correction says so and names its run). Section 14 lists the runs that closed the
trace's open items; their logs are in `runs/` beside this file and the drivers in `tools/`
(`tools/vb.py` drives `emulator/target/release/eec-bench`; each driver writes its `runs/*.log`).
The ledger's engine profile (`research/09-calibrations/50a1cbf8/ledger.toml`) is built from both.

Labels: **FACT** = listing (instruction bytes at the address given) or ROM bytes; **INFERENCE** =
reasoned, reason given; **UNKNOWN** = a hardware fact the ROM does not decide.

## 0. Method and tools (all in this scratchpad folder)

- `bin/eec-dis` (a copy of `emulator/target/release/eec-dis`, not rebuilt): a linear listing of
  0x2000-0xBDFF, `vet1.lin` / `v1.lin` (de-duplicated).
- `tools/align_vet1.py` (copy of `research/05-hardware-io/edis-native/tools/align.py` with VET1's
  bases) against `emulator/testdata/A9L_lst.txt`: 2949 VET1 instructions aligned, output `a9l.ann`,
  `a9l.map`. Gives A9L's names.
- `tools/align_any1.py` (the same tool with ANY1's bases as the reference) against a linear listing
  of ANY1.bin (`any1.code.lin`): **14800 of 22295 VET1 instructions aligned**, output `any1.ann`,
  `any1.map`. Every "aligned ANY1 0xNNNN" below is from this file. VET1's code is ANY1's code at
  other addresses for most of the engine-management routines (and T4J1/ANTI's for the spark/fuel
  table layout, as the definition traces say).
- `tools/rom.py` reads bytes, words and Ford functions; `tools/ann.py START END [file]` prints an
  address range of an annotated listing.
- Caveat: the listing is linear, not walked. Code is read in sync (checked against every routine
  cited); inline-argument calls (stubs 0x76E0-0x76EB, 0x7753-0x775E, 4 bytes after the call) show as
  junk instructions after the `call`, and were decoded by hand (`word = base nibble | 12-bit offset`,
  then the input address).

## 1. Bases and core RAM (FACT)

| Item | Value | Evidence |
|---|---|---|
| ROM bases | Rf0 BE00, Rf2 C0F4, Rf4 C368, Rf6 C9FC, Rf8 CF62, Rfa D50C, Rfc D766, Rfe D7E2 | table at 0x201E (bytes), VET1.md |
| RAM bases | R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480, R72 0x0580, R74 0x07C2 | init 0x8296-0x82B2 (`ldw R6a,180` ... `ldw R40,742; ad2w R40,80; ldw R74,R40`); short offsets sign-extended |
| Reset clear | 0x0016-0x0693 (loop 0x2032-0x2046, `ldw R14,16` ... `cmpw R14,694`), called with SP R10 = 0x0696 (0x2161) | FACT |
| KAM bytes used | 0x0742-0x07C0 (accesses at 0x0742-0x0761, 0x0793, 0x079C, 0x07B2-0x07C0); CM bits 0x0758-0x0761, CM counters 0x0763+, inferred BP 0x0756/0x0757, adaptive cells 0x074E/0x0750, HEGO-fault byte 0x0744, EVP zero 0x07C0 | FACT (access sites). **Key-cycle keep range INFERENCE: `0x0700..0x07FF`** (as ANY1; covers every KAM access and stays above the cleared 0x0016-0x0693 and the stack at 0x0694-0x0695). The run that settles it: KOEO with and without the keep (CM 512 or not) |

## 2. Ignition (`[plant.ignition]`)

| Item | Value | Label / evidence |
|---|---|---|
| Selector | `scalar.ign_type` byte **0xC9FE** = 4 (`ldb R53,[Rf6+2]`) | FACT 0x6009-0x6012: `cmpb R53,4; jnc; orb R93,4` (R93.2 = SAW path) |
| edis_from | **4** (SAW when the byte is ≥ 4) | FACT (code: `jnc` = unsigned ≥ 4); FACT runs in VET1.md §1 (00-03 no SAW; 04, 05, FF SAW) |
| output | **saw** on **hso:8** (alias spout) | FACT: entry 0x5486 (cmd 0x58 set / 0xC8 clear), 0x65EF `jb B2,R93` SAW branch, else 0x66E2 TFI branch |
| pips_per_cycle | `scalar.pipsc` byte **0xCA12** = 6 | FACT (`ldzbw R52,[Rf6+16]` 0x66E2, also 0x20C7, 0x70A6, 0x8548, 0x8832) |
| pips_per_rev | 3 | FACT (PIPsC / 2; the PIP floor and rev-limit tables index by PIPsC) |
| Spark word (reading) | RAM **0x023C**, word, signed, × 0.25 °BTDC, stored at 0x65EB **after** the clamp | FACT (`stw R50,[R6c+bc]`); clamp: min `ldsbw [0xCF66]` = 0, max `ldzbw [0xCF67]` = 200 (50 °), A9L Splclp/Spuclp aligned 0x65D1-0x65E8 |
| SAW width | 0x65FD-0x6605: 1540 µs − 6.4 µs per quarter-degree (`sml2w R50,f999; asrdw 8; ad2w 604`) | FACT |
| Fixed spark | **Undsp Rdc.2** → SAW 0x0504 = 1284 µs (10 °) (0x65F4-0x65F7) | FACT |
| Multi-spark | flag 0xCF7E = 0 | FACT (VET1.md §3) |

## 3. Cylinders, firing order, injectors (`[plant]`, `inj1..inj6`)

| Item | Value | Label / evidence |
|---|---|---|
| Cylinders | **6** | FACT: PIPsC 6; firing-order table length (below) |
| Firing order | **1-4-2-5-3-6** | FACT: ROM bytes **0xC8B3-0xC8B8 = 01 04 02 05 03 06**, read as `[Rf4 + seq + 0x54B]` at 0x70B7 and 0x7167 (seq wraps at PIPsC, 0x70A6) |
| Injector channel per cylinder | cylinder n → **hso:(n−1)**: cyl 1 HSO0, 2 HSO1, 3 HSO2, 4 HSO3, 5 HSO4, 6 HSO5 | FACT: 0x719E-0x71A9 `R8e = (cyl−1) × 0x16 + 0x5496`; entries 0x5496, 0x54AC, 0x54C2, 0x54D8, 0x54EE, 0x5504 carry set commands 0x10-0x15 (offset 3) and clear commands 0x00-0x05 (offset 14). Set order HSO0, 3, 1, 4, 2, 5 agrees with the catalogue run (hw-requirements) |
| Mode | **sequential**, one pulse per cylinder per cycle; **simultaneous** (all at once, R2E.3) while cranking (Rdc.7) or Re9.1 (0x703D-0x7043, A9L `Simultaneous` 0x709C) | FACT |
| Bank of each injector | **cylinders 1-3 bank 1, 4-6 bank 2** → `injector_banks = [0, 0, 0, 1, 1, 1]` (inj1..inj6 = hso:0..5) | FACT: per-cylinder bytes **0xC8AB-0xC8B0 = 00 00 00 02 02 02** (`[Rf4 + cyl + 0x542]`, 0x7466, 0x71AE) select Fuelpw **0x0320** (bank 1) or **0x0322** (bank 2) (`ldw R50,[R50+320]` 0x71B3, 0x75D8). Matches the engine file's `bank_of_cylinder [1,1,1,2,2,2]` |
| injector_cylinders | `[1, 1, 1, 1, 1, 1]` | FACT (one HSO entry per cylinder) |
| Bank fuel ↔ EGO | bank 1: Lambse1 **0x0324**, fuel 0x02E6; bank 2: Lambse2 **0x0326**, fuel 0x02E8 (`[R16+324]`, `[R16+2e6]` 0x8FE9-0x8FF9, R16 = 0 or 2) | FACT (A9L Lambse1/2 aligned 0x8BF4, 0x8C00). EGO1 → bank 1 / EGO2 → bank 2: INFERENCE (A9L's pairing; ANY1's run `ego_pairing`); FACT by runs `ego_11_200`, `ego_4_344` (section 14, 5b) |
| Pulse width | high time = (**2 × [0x0320 or 0x0322] + Pwoff [0x0302]**) × 2.4 µs | FACT: `shldw R50,1` (0x75E4) then `ad2w R7c,R50`; Pwoff added at 0x7531 (A9L `HSO_time += Pwoff` aligned); Pwoff = fn **0xC892**(Vbat 0x0329) × 0x0D06 (trace-2 F2). Crank: width from 0x0372 × 0xCB73 >> 13 (0x75EA-0x75F3). The 2.4 µs tick is ANY1's/A9L's (INFERENCE, same CPU) |
| Per-cylinder PW copy | 0x04E0 + 2 × seq (0x75DD) | FACT |
| Injector slopes | **[0xC3EA] = 12017** (above the breakpoint) and **[0xC3E8] = 11471** (below it); in use: 0x0176 = [0xC3EA] trimmed by 0x0418 (0x9093-0x90B5), 0x0174 = 0x0176 × [0xC3E8] / [0xC3EA] (0x90D4-0x90E3); breakpoint **[0xC382] = 363** (high word of the fuel) | FACT (code, bytes). A9L's unit 0.00171662 lb/h per count gives **20.63 lb/h above, 19.69 lb/h below** (INFERENCE, unit as ANY1 §11.1) |
| Slope rule (differs from ANY1/A9L) | above bp: PW = fuel / 0x0176; below bp: PW = fuel / 0x0174 − [0x017A], with [0x017A] = bp/0x0174 − bp/0x0176 (0x90E7-0x90F8; used 0x6EC8-0x6EE9). So PW is continuous at bp and **has no "low slope for the first part, high slope for the rest" split**: it is ANY1's model minus a constant bp·(1/low − 1/high) | FACT (code). **The plant's compiled-in injector model for `ford-cologne-4.0-ohv-1993` (engine.rs ENGINES, ANY1's 2.599/2.468 g/s, 4.877 mg) is ANY1's split; for VET1 the fuel it delivers per pulse will differ.** Resolved by run (section 14, item 6) as far as a band: open loop the plant's λ is what VET1 commands within 1.1 % at 20 °C, and the small hot pulses come out 2.2-2.7 % rich (section 11). The fuel word's unit in grams is not needed for that and is not traced |
| Stoichiometry | **14.64**: immediate **0xEA3D** = 14.64 × 4096 at 0x8FE5, × Lambse[bank] (`ml2w R34,[R16+324]` 0x8FE9) as the base-fuel divisor | FACT |
| Load divisor (displacement) | **[0xC386] = 7473**, Load 0x0312 = Archg 0x03D2 × 32768 / [0xC386] (0x8578-0x85A5, aligned ANY1 0x6E2A-0x6E5B) | FACT: the **same constant as ANY1's Engdisp [0xC4D2] = 7473** (3958 cm³ at A9L's scale, INFERENCE). VET1 shifts by 1, ANY1 by 3, so Archg's unit is ANY1's / 4 (INFERENCE) |

## 4. HSI lines (`signals`, `driven_hsi`)

HSI mask built at 0x82D9-0x82F7: base 0x81 (hsi 0, 7) | 0x40 if [0xCA02] ≠ 0 | 0x20 if [0xC0F6] ≠ 0 |
0x04 if [0xC100] ≠ 0. Bytes: 0xCA02 = 1, 0xC0F6 = 1, 0xC100 = 0 → mask **0xE1** (FACT). Dispatch
0x56D3-0x56E8: bit 7 → 0x51F0, bit 6 → 0x64DF, bit 5 → 0x6543, bit 2 → 0x6562 (FACT).

| Pin | Role | Label / evidence |
|---|---|---|
| hsi:0 | **pip** | FACT (handler 0x6003; aligned ANY1 0x531F) |
| hsi:2 | **bp** (unused): handler 0x6562 stores the edge period at 0x053C; [0xC100] = 0 keeps it out of the mask | FACT. Keep `signal.bp = hsi:2` for the format (ANY1 does the same) |
| hsi:4 | **A/C request** (Rca.4, debounced level; read in the WOT-A/C code 0xABE4/0xAC49 and idle 0x926A) | FACT that it is read; name INFERENCE (ANY1's hsi:4 A/C, code 539) |
| hsi:5 | **vss**: 0x6543 counts edges in Ra9 and time-stamps them at 0x025A/0x025E (A9L's VSS shape); speed byte **0x0257** = 0.9 × Hz (99 at 110 Hz, 135 at 150 Hz, trace-2 run) | FACT |
| hsi:6 | **cid**, **enabled** ([0xCA02] = 1): 0x64DF sets R4c = PIPsC × 32 = 192 and R4e = PIPsC × 16 = 96 ([0xCA03] = 0, [0xD7E5] = 0). On a rise (R83.6 set, 0x650A) it compares Synctr Rd1 with 192: equal sets R2E.6/R2E.4 (Synflg, Sync_up_fuel) and R93.0 (0x6539-0x653F), else Rd1 = 192 and R2E bits 4/6/7 clear. On a fall it compares Rd1 with 96 and on a mismatch sets Rd1 = 96 and clears them (0x650D-0x6515). So the line is a cam signal with both edges used, one crank revolution apart | FACT (code). **Unlike ANY1, VET1 has CID on.** The plant drives it (`[plant] driven_hsi` names `cid`; engine.rs `cid_edges`): high for one crank revolution, rising 20° after cylinder 1's TDC (INFERENCE: the sensor's place is hardware; any phase syncs, since the handler accepts the rise at whichever PIP). Runs `cid_none` (no CID: sequential fuel but R2E = 0x00, code 214 stored), `cid_wave` (a 12.5 Hz wave: R2E = 0xD0), `cid_engine` (the plant's CID: R2E = 0xD0, no stored code, MIL off) |
| hsi:7 | **idm**: handler 0x51F0; Tslpip compare with **Vpiptm [0xD8C4] = 875** at 0x5297-0x52A2 (aligned ANY1 0x4561-0x456C) | FACT (aligned); bench IDM 2 kHz (1250 states) by runs `koeo_no_idm`, `koeo_idm_1k`, `koeo_bench` (section 9) |
| hsi:1 | no KI line (no KI enable in the mask code) | FACT |
| hsi:3 | **not read**: the HSI level sample Rb is debounced into Rca (0x5910-0x592E) **without** ANY1's `xrw ...,8` STI inversion (VET1 `xrw R4c,0` at 0x5913, ANY1 `xrw R50,8` at 0x4C50), and no code tests Rca.3 or Rb bit 3 | FACT (linear listing; runs `koeo_hsi*_low`: grounding any HSI line gives no self-test). **STI is on ad11** (§9, corrected by run) |

`driven_hsi` = **["pip", "vss", "cid", "idm"]** (VET1 profile review; before it CID was left
undriven). With no CID the module fuels sequentially in firing order, HSO set order 0, 3, 1, 4,
2, 5, but Synflg and Fuel_in_sync stay clear (the signature-PIP path at 0x63D5 does not set
Synflg on VET1: run `cid_none`, R2E = 0x00 after 20 s at 1500 rpm) and it stores code 214 with
the MIL on. The plant's CID syncs it (run `cid_engine`). Where the cam sensor sits against
cylinder 1 is hardware; the plant's fuel is per bank per cycle, so the phase does not change
what the engine gets.

## 5. A/D channels (`signals`, `driven_ad`, `plant.inputs`)

Scan table at **0x5464** (FACT, bytes: channel, result address): 1 → 0x010A, 2 → 0x0106, 3 → 0x0108,
4 → 0x0116, 7 → 0x0118, 8 → 0x010C, 9 → 0x010E, 10 → 0x0112, 11 → 0x0114, 12 → 0x0110, end 0xFF.
Channel 6 (MAF) converted alone into 0x011A (0x6B85-0x6B8F, 0x6161). Not converted: 0, 5, 13, 14, 15.

| Ch | Role | Evidence | Label |
|---|---|---|---|
| 1 | **vcal** | divides MAF (`divw R4c,[0x010A]` 0x6BC3) and the battery scale (0x8090-0x8099), A9L aligned | FACT |
| 2 | **vpwr** | `ml2w R34,[0x0106]` 0x80BB → Vbat × 16 at **0x0329** (A9L aligned 0x808E-0x80CD); numerator 0x2800 0000 ([0xCA0E] = 10240), × [0xCA04] = 45868; at VCAL 512 and VPWR 512 counts this is 223 = 13.94 V → **vpwr_volts_per_count 0.02722** | FACT (calc from code and bytes; equals ANY1's run value) |
| 3 | **occ** | `sb2w R16,[0x0108]` 0x4646 (A9L OCC_Raw aligned) | FACT |
| 4 | **ego2** | [0x0116] filtered into 0x01DE, switch R2B.6 above 0xD5C0 (0x4FA1-0x4FB9), used when Reb.5; second sensor enabled by **[0xCA14] = 2** (0x8045-0x804E: Egofl2/Swtfl2 only when = 2) | FACT (two HEGOs) |
| 6 | **maf** | Vmaf 0x030E = [0x011A] × 0x2800 / VCAL (0x6BBB-0x6BCC) → **maf_vcal_ratio 10240**; curve pointer 0x031A starts at Rf0 + 0x22 = **0xBE22** (0x830C); airflow word **0x0310** (stored 0x6C19 after the interpolation) | FACT |
| 7 | **tp** | [0x0118], A9L TPS_Raw aligned 0x7CA5; TP above closed × 64 in 0x0090 | FACT |
| 8 | **ect** | [0x010C] → thermistor fn **0xC0E0** (inline at 0x7C01) → **Ra7**; range [0xD83A] = 40 .. [0xD83C] = 935 counts | FACT (code; run in trace-1: ad8 moves 0x00A7) |
| 9 | **act** | [0x010E] → fn 0xC0E0 (inline at 0x7BCC, `e0 02 31 00`) → **Ra8**; range [0xD82C]/[0xD82E] = 40/935; default [0xCB05] = 35 (70 °F), or ECT when [0xCA14] ≠ 0 | FACT |
| 10 | **nds** | [0x0112] ≥ 0x8000 (**512 counts**) sets Ndsflg Re3.7 = in drive (0x7F89-0x7F93) when trans type [0xCA0B] ≠ 0 (= 4); A9L Ndsflg/Dndsup aligned 0x7FA5-0x7FB0 | FACT → `nds_in_gear_counts` ≥ 512 (use 512), `nds_neutral_counts` < 512 (use 256, INFERENCE as ANY1) |
| 11 | **ego1** | [0x0114] filtered into Egobar1 0x01DC (A9L aligned 0x4F67-0x4F76), switch R2B.7 above 0x6AC0 (427 counts) or 0xD5C0 (855) when Rdf.1 | FACT. Note: 0x7FE8-0x7FF6 also classifies [0x0114] into four bands at 0x6B00/0x8BC0/0xD600 (subroutine 0x8135) and sets Rea.7 from it; what Rea.7 is (sensor-state flag) is not settled, see §9 |
| 12 | **evp** | [0x0110] filtered into KAM 0x07C0 at low RPM ([0xD546], 0x9D72-0x9D8A) and into 0x022A (0x9D9B-0x9DAA), beside the EGR code; 0x7CF1 path gated by [0xCA18] = 0 | FACT (use); name INFERENCE (EGR valve position, A9L's EVP zero-learn shape) |

`driven_ad` = ["vcal", "vpwr", "occ", "ego2", "maf", "tp", "ect", "act", "nds", "ego1", "evp"] (FACT,
the scan table plus ch6).

`plant.inputs`: vcal_counts 512 (INFERENCE, as ANY1); vpwr_volts_per_count 0.02722 (FACT calc);
nds 256 / 512 (above); maf_vcal_ratio 10240 (FACT); maf_zero_flow_counts 16 (INFERENCE, ANY1's
bench value; VET1's KOEO MAF limit is 20 counts, runs `koeo_maf_19`, `koeo_maf_20`); **ego_inverted = true** (FACT by runs `ego_11_*`, `ego_4_*`; statically: the same
A9L-aligned EGO code, trip 0xD5C0 and Egofl/Swtfl logic as ANY1, where it is FACT by run; VET1's
bank-1 trip is 0x6AC0 unless Rdf.1). The EGO input network: section 14, 5c.

## 6. Outputs (LSO, DUCE DCO, HSO)

Tick 0x576E-0x578B: `ldw R58,R46; ldb R2,R58; ldb R3,R59` (LSO = R46, BIDI SFR = R47) every 1 ms
(FACT). No port 0x092F write from R47 (FACT; catalogue: no BIDI pins).

| Pin | Image bit | Role | Label / evidence |
|---|---|---|---|
| hso:0..5 | | injectors cyl 1..6 | FACT (§3) |
| hso:8 | | SAW | FACT (§2) |
| hso:10 | | 1 ms software timer (`ldb Rd,2a` 0x5824, 0x2151) | FACT |
| **lso:5** | R46.5 | **STO / MIL**: A9L Sto_state aligned 0x417B/0x4183 ("LSO output line 5 (STO) ON (MIL)"); code bit stream 0x578E-0x5816 (Rd4 shift register, 400-tick cells, 5 in fast mode Rd6.4) | FACT |
| **lso:7** | R46.7 | **fuel pump relay**: on while Tslpip [0x012A] < **0x0400** (1 s) unless Rd9.0 (0x9A94-0x9AA5, aligned ANY1 0x827A-0x827D); forced on in the KOEO pump test 0x4481 (A9L 0x79BE aligned) | FACT |
| lso:6 | R46.6 | **WOT A/C cut-out**: 0xAC0E-0xAC4C aligned ANY1 0x9EF0-0x9F29 | FACT (code); name INFERENCE (as ANY1) |
| lso:1 | R46.1 | **3-4 shift solenoid** (automatic): 0xB7D6-0xB823 aligned ANY1 0x9B40-0x9B79 (ANY1's LSO 4 3-4 shift); toggled in the KOEO output test only when [0xCA0C] = 2 (0x4776-0x477C) | FACT (code, byte 0xCA0C = 2); name INFERENCE |
| lso:0 | R46.0 | **TAD**: set only at 0x2A47 in the routine 0x29C7, which returns at once while **[0xD7D4] = 0** (0x29C7-0x29CD); written at 0xAD48, 0xAD66, 0xAD84 in the routine 0xAD32, which returns at once while **[0xCA15] = 0** (0xAD32-0xAD38; the writes also need [0xCA16] = 1); cleared with every LSO at KOEO entry (0x467B, 0x4680); toggled by the KOEO output test once Re2.4 is set (0x4786-0x4789, Re2.4 set at 0x4739); read into the status word at 0x9240 only when [0xCA15] ≠ 0 | FACT (code, bytes): **never on while the engine runs** on this calibration. Name INFERENCE: 0x29CE reads [0xD7DE] where A9L's Upd_Air_mgmnt reads Niac (aligned A9L 0x65AA), the routine that drives A9L's AM2; GUFB-strategy-book.txt: "TAD - Thermactor Air Divert (AM2)". (The output test's toggle sits where A9L toggles Hi_fan, 0x4789 ↔ A9L 0x7B85: an earlier reading named it the high-speed fan.) |
| lso:4 | R46.4 | **TAB**: cleared at 0xAD96 on every pass while **[0xC0FA] ≠ 1** (0xAD8D-0xAD99; the ECT-band set at 0xAE0B, against [0xC11C]-[0xC11F] at 0xAD9B-0xADD8, lies behind it); the routine 0xB880 (set 0xB89C when Archg 0x03D2 ≥ [0xCAEC] or, cranking, R90 < [0xCAEE]; clear 0xB8A1) returns at once while **[0xCAEA] = 0**; toggled with LSO 5 and 6 in the KOEO output test (0x476C `xrw R46,70`); read into the status word at 0x9277 only when [0xCAEA] ≠ 0 | FACT (code, bytes): **never on while the engine runs** on this calibration. Name INFERENCE: 0xB880 is A9L's Upd_Thermactor (aligned A9L 0x6ADD; [0xCAEA] is A9L's Hpacl, the thermactor-present byte); GUFB-strategy-book.txt: "TAB - Thermactor Air Bypass (AM1)", the other line of the pair |
| lso:2, lso:3 | | no write site | FACT: **no EVR on an LSO** |
| **DCO0** (DUCE 0x0940/0x0942) | Rb2 | **ISC duty**: width = Rb2 × period / 32768 (0xA8A9 → 0xB919: `ml2w R34,[R32+b8a6]; shldw 1`, `stw R36,[R32+942]`), period table **0xB8A6** word 0 = **0x0682** (1666 DUCE cycles) | FACT (code); Rb2 = ISC duty, 0x8000 = 100 % (trace-3 §9); DCO0 = ISC valve INFERENCE (HWREF pin name, as ANTI) |
| DCO1 (0x0944/0x0946) | Rce | **EGR duty (EVR)**: 0x9F67 → 0xB919 with period 0x056C; Rce is A9L's EGR duty (EGR code 0x9AA9-0x9D13 aligned A9L 0x5264 Egren/Tsegre), enabled by **[0xD512] bit 0 = 1** (EGR on) | FACT (code, byte); pin name INFERENCE |
| DCO2 (0x0948/0x094A) | [0x011E] | **canister purge** INFERENCE: 0xAB17 → 0xB919, period 0x6C81 (about 10 Hz at 3.6 µs per DUCE cycle, INFERENCE); the duty is limited against Lambse1/2 and KAM cells 0x074E/0x0750 (0xAA8D-0xAB00) | FACT (code); role INFERENCE |
| DCO3 (0x094C/0x094E) | R47.5 | 0/0xFFFF from R47.5 only when [0xCA17] ≠ 0 (0xB476) or Re3.6 (byte [0xCA10] bit 0; DOL toggling while Rbe > 1, 0x5860-0x587C): **[0xCA17] = 0, [0xCA10] = 6 → not driven** | FACT |
| DCO4 (0x0950/0x0952) | R47.6 | 0/0xFFFF from R47.6 when [0xCA0C] = 2 (0xB45B-0xB470); R47.6 set/cleared at 0xB7A8/0xB7B3 with the VSS-delay curve 0xD791 (trace-3 §16) | FACT (code); role INFERENCE: **torque-converter clutch** (ANY1's TCC is gated by the same "= 2" switch [0xD71E]) |
| DCO5-7 | | periods 0x0AD9, never given a width | FACT (period table) |

HLOS: count 0x15B3 to 0x0961 behind keys 0xED/0xCB (0x5708-0x5768, 0x720E-0x7222), control 0x41 to
0x096A (FACT).

**Consequence for the engine capability (resolved).** The format had no DUCE pin and required
`am1`/`am2`. Commit "VET1 profile: DUCE outputs, an A/D self-test input, optional AM pair and
pump monitor" added the pin space `dco:N` (period word 0x0940 + 4N, high-time word 0x0942 + 4N;
duty = high time / (period + 1), FACT by run `duce_isc`: 0x0940 = 0x0681, 0x0942 = 1047 at
Rb2 = 20608), `isc` on an lso, hso or dco pin, `evr` on an lso or dco pin, and `am1`/`am2`
optional together. VET1's profile: isc = dco:0, evr = dco:1, canp = dco:2 and tcc = dco:4 (names
from the KOEO output-circuit codes 565 and 629, runs `koeo_occ_no_*`), no AM pair.

## 7. Readings (`[readings]`, `ram.*`)

| Role | VET1 | Label / evidence |
|---|---|---|
| rpm | **Ra4 (0x00A4)** word × 0.25 | FACT (aligned ANY1 Ra6, 63 sites; runs in trace-2: 10001 at 2500 rpm) |
| cranking | **Rdc.7** | FACT (A9L Cranking aligned 0x78B6-0x78EE) |
| underspeed | **Rdc.2** | FACT (0x7933-0x7938; SAW fixed at 0x65F4) |
| synced | **R2E.6** (Synflg: set by CID at 0x653C) | FACT. On VET1 it is set (CID on), unlike ANY1; the signature-PIP path at 0x63D5 also writes it, but with no CID it stays clear (run `cid_none`), so only CID sets it in practice |
| fuel_in_sync | **R2E.7** (set at 0x7022 after Sync_up_fuel R2E.4; A9L Fuel_in_sync aligned 0x6F91) | FACT: VET1 has a setter (ANY1 has none) |
| ect_f / act_f | **Ra7 / Ra8**, signed × 2 °F | FACT (code); 2 °F INFERENCE (A9L's thermistor bytes) |
| tcstrt | Ra6 (start ECT; A9L "Tcstrt > CtLow" aligned 0x9B04) | FACT |
| vbat | **0x0329** byte / 16 V | FACT |
| bp_inhg | **0x0757** byte × 0.125 inHg (high byte of the filtered 0x0756; inferred at WOT, 224 at power-up from [0xCB0A]) | FACT (trace-3 §16); scale INFERENCE |
| maf | **0x0310** word × 0.3168 kg/h | FACT address; unit INFERENCE (A9L's) |
| spark_adv | **0x023C** signed × 0.25 ° | FACT (§2) |
| pw_ms | sum [["fuelpw1", 2], ["pwoff", 1]] × 0.0024 ms with fuelpw1 = **0x0320**, fuelpw2 = **0x0322**, pwoff = **0x0302** | FACT (code §3; runs `pw_1500`, `pw_2500`: HSO 0's high time is 2 × 0x0320 + 0x0302 ticks) |
| lambse1 / lambse2 | **0x0324 / 0x0326** / 32768 | FACT (A9L aligned) |
| closed_loop | **"!ram.olflg"** with olflg = **R69.5** | FACT (§8) |
| load | **0x0312** / 32768 (A9L Load store aligned 0x85A5); Perload = **0x0314** (aligned ANY1 0x0348 at 0xB010) | FACT (addresses); scale INFERENCE |

## 8. Closed loop and phase (`[phase]`)

**Open-loop flag R69.5**: cleared at **0x8983** (`an2b R69,df`), set at **0x89DC** (`orb R69,20`) by
the first failing test (FACT). Chain, in ROM order, with ANY1's item at the same place (FACT
listing; ANY1 0x7326-0x7386):

| # | VET1 test (open loop if...) | ANY1 role | Label |
|---|---|---|---|
| 1 | `jb B0,R24` 0x8986: **WOT R24.0** | throttle, clear ram.wot | FACT. R24.0 = 1 with Rd0 = 1 at 0x799C when TP is more than [0xD516]+[0xD51A] = 30080/64 = 470 counts above closed (clears at 28800/64 = 450) and Rc3 > fn 0xCB36(RPM) (0x7940-0x799F) |
| 2 | `jnb B2,Reb` 0x8989: **Wrmego Reb.2** clear | warm_up, need ram.wrmego | FACT: Reb.2 cleared 0x88E5, set 0x88F2 from Check_Timers 0x788D (aligned ANY1 0x6362) |
| 3 | `jnb B6,R25` 0x898C: R25.6 clear | air, need ram.chkair | FACT (position); name INFERENCE (setters 0xA8DC/0xA8E8/0xA938, thermactor code) |
| 4 | `jb B0,R87` 0x898F: **R87.0** | limiter (ANY1 Hspflg/Fofflg) | FACT: R87.0 set at 0x8827 from the VSS latch R25.4 (0x87DB-0x882E, aligned ANY1 0x6F28-0x6F5B; enabled by Rc.5 = VSS on); speed limits [0xD51C..0xD51F] = 255, 255, 255, 255 (off) |
| 5 | `jb B1,Re1` 0x8992: **Re1.1** (half fuel) | limiter (ANY1 Fofflg) | FACT: Re1.1 set at 0x60CA when R60.0 (rev-limit half fuel) or R87.6 |
| 6 | `jb B1,Re5` 0x8995: **Re5.1** | lugging (ram.ldflg) | FACT (aligned ANY1 0x7269/0x728B: set at 0x8934, cleared 0x8912) |
| 7 | `jb B5,Raf` 0x8998: **Raf.5** | other (ram.count_over) | FACT: 0x8334-0x8394 compares counters 0x01A1-0x01A3, 0x01B2 with [0xD9C9..0xD9DA] as PIPsC asks (ANY1 Re1.5 shape), [0xCA3A] gate |
| 8 | `jb B5,Re8` 0x899B: **Re8.5** | other (ram.high_vss) | FACT: VSS 0x0257 > [0xC409] = 255 sets, < [0xC408] = 255 clears (0xB0B4-0xB0CB, aligned ANY1 0xA36A-0xA37D) |
| 9 | Re4.7 and [0x013C] ≥ **[0xC3A6] = 1** | high_load (hl_ect) | FACT. Re4.7 = Perload 0x0314 ≥ fn **0xC4EC**(ECT, signed X) (0xB006-0xB025), hysteresis [0xC3A8] = 1024. fn: (127, 40960), (35, 40960), (10, 30720), (−20, 22938), (−128, 22938) |
| 10 | Re4.6 and [0x013C] ≥ **[0xC3A7] = 64** | high_load (hl_rpm) | FACT. Re4.6 = Rdd.6 (Perload ≥ fn **0xC508**(Ra4): (65535, 14746), (16000, 14746), (12000, 22938), (8000, 29491), (0, 36045), hyst [0xC3A8]) and R26.2 (warm timer: ECT ≥ [0xC39C] = 80, hyst [0xC39E] = 5, timer 0x013E > [0xC39D] = 35; 0xAE60-0xAE91 aligned ANY1 0x7229-0x7249) |
| 11 | Re4.5 and [0x013C] ≥ **[0xC3B0] = 255** | low_load (ll_window) | FACT. Re4.5 = Rdd.5 (Load 0x0312 ≤ fn **0xC524**(Ra4) = flat 0, hyst [0xC3AE] = 0) and R29.0 (VSS ≥ [0xC3FF] = 255) and [0x0132] ≥ [0xC3FE] = 255 |
| — | timer **0x013C** cleared at 0xB0B0 when none of Re4.7/6/5 is set | hltmr | FACT (aligned ANY1 0xA363) |
| 12 | Ppctr **Raa** < Pipnum **[0xC407] = 1** | pips | FACT |
| 13 | Re4.2 and [0x0134] > **[0xCA9B] = 255** | closed_throttle (ctntmr_on, ctntmr) | FACT (Re4.2 setters 0xAF4D/0xAF65 aligned ANY1 0xA105/0xA11D) |
| 14 | [0x0136] > **[0xC3B1] = 255** | other (ct_count) | FACT |
| — | no Mfamul / table 0xCA48 test | (ANY1 0x7371) | FACT: absent |

After the chain: Reb.1 (HEGO fault from KAM 0x0744 and [0xCA14]) also keeps open loop (0x89DF-0x8A0F)
(FACT). The ledger reads it as the chain's last item (`clear = "ram.hego_fault"`).

Phase roles:

| Role | VET1 | Label |
|---|---|---|
| cranking / underspeed / rpmx4 | Rdc.7 / Rdc.2 / Ra4 | FACT |
| putmr | 0x0126 word | FACT (A9L Putmr aligned 0x2B68) |
| tkyon2 | **[0xD556] = 113** (word) | FACT (aligned ANY1 0x651C, same value) |
| ectcnt | 0x041C byte (8 samples) | FACT (A9L Ectcnt aligned 0x78C2; ANY1 0x650F/0x653D aligned 0x7C63/0x7C91) |
| tslpip | 0x012A word | FACT (aligned ANY1 0xA93A at 0xB93A) |
| pump_timeout / pump | immediate 0x0400 at 0x9A9B / R46.7 | FACT |
| vpiptm | [0xD8C4] = 875 | INFERENCE as ANY1 (aligned compare) |
| apt / wot | Rd0 (1 WOT, 0 part, 0xFF closed) / R24.0 | FACT (0x7963-0x79AC) |
| atmr1 / atmr2 / tcstrt | Rc0 / Rc1 / Ra6 | FACT (Check_Timers operands); Atmr2 name INFERENCE |
| olflg / wrmego | R69.5 / Reb.2 | FACT |
| chkair | R25.6 | INFERENCE (chain position) |
| cthigh / ctlow | **[0xCA00] = 75** / **[0xCA01] = 30** (× 2 °F) | FACT (0x788D, 0x7897) |
| cl_timers | **0xC396 × 5 = [20, 25, 1, 30, 1]** s (hot: Atmr1 ≥ 20; mid: Atmr1 ≥ 25 and Atmr2 ≥ 1; cold: Atmr1 ≥ 30 and Atmr2 ≥ 1) | FACT (bytes; the same compare structure as ANY1's [20, 50, 50, 50, 80]) |
| fn018 / startup_table | fn **0xC01A** (input Rc0) / table **0xC684** (8 × 10 startup Δλ) | FACT (trace-2 A4, T3) |
| vip | R2A (VIP_flags: b2 Vip_enable, b5 Self_test KOER, b6 No_start KOEO) | FACT (A9L aligned 0x2036/0x2053, 0x2B22, 0x2C2F) |
| clflg, egosss, egocl1, qclol, qtpclol | none | FACT as ANY1 (no closed-loop flag; Wrmego straight from the timers) |
| iscflg, fmem, warm_up, kam_error | 0x015D, Rde, R25.1, R28.7 | iscflg and fmem INFERENCE (ANY1's aligned at eight and nine sites); warm_up (0x3FC8/0x3FDD ↔ ANY1 0x35F5/0x360A) and kam_error (0x554D/0x5579 ↔ ANY1 0x47BF/0x47EB) FACT by alignment at the instruction |

Run thresholds (FACT, 0x78B3-0x793C, A9L 0x3786-0x37D8 aligned; Rfa = 0xD50C):

| Item | Address | Value |
|---|---|---|
| Crank entry (Cranking set below) | **0xD526** word | 720 = **180 rpm** |
| Crank exit (Rpmx4 above) | **0xD524** word | 920 = **230 rpm**, with Ectcnt ≥ 8 and Pipcnt Rab ≥ **[0xD520] = 2** |
| Underspeed set below | fn **0xD74E**(ECT Ra7, signed word) | (127, 320), (50, 320), (35, 800), (20, 1200), (−128, 1200): **80 rpm** at ≥ 100 °F, 200 rpm at 70 °F, **300 rpm** at ≤ 40 °F |
| Underspeed clear above | fn + **[0xD522] = 1120** (280 rpm) | 360 rpm hot, 580 rpm cold; held while Re9.1 ([0xC36C] = 0: never) |

(ANY1 has scalars 0xD46C/0xD46A/0xD466; VET1's underspeed set point is an ECT function, so
`scalar.undsp_on` would be `function.undsp_on`. The phase reads the module's own Rdc.2 through `ram.underspeed`, so it needs neither.)

## 9. Self-test (`[self_test]`, `[bench]`)

| Item | Value | Label |
|---|---|---|
| sto | **signal.sto on lso:5** (also the MIL in A9L's design) | FACT |
| Code table | CM table **0x2A56**, 79 BCD words (0x4F bits; `ldw R3a,[R30+2a56]` 0x2DA5, aligned ANY1 0x268D): 112 113 117 118 121 122 123 124 125 126 157 158 171 172 173 174 175 176 177 178 179 181 182 183 184 185 186 187 188 189 191 192 194 195 211 212 214 215 216 217 218 222 223 224 227 228 229 231 232 233 234 235 236 237 238 239 241 243 315 316 326 327 332 336 337 338 339 344 345 413 414 415 416 452 528 536 542 543 556 | FACT (bytes) |
| stored_codes | KAM bits **0x0758**.. (10 bytes), set at 0x4134-0x4149 (aligned ANY1 0x36EA-0x36FF) | FACT |
| fast_digit_order | **[2, 3, 1]**: digit sender 0x2C50; fast mode Rd6.0 rotates the hundreds digit to the end at 0x2C53-0x2C5E (`ldb R1a,R33; clrb R33; shlw R32,4; orb R32,R1a`), instruction for instruction ANY1's 0x250C-0x251A | FACT |
| vip | R2A | FACT |
| KOEO / KOER entry | KOEO: No_start R2A.6 with Cranking (0x2B0B-0x2B14, table 0x2DB8); KOER: Self_test R2A.5 set at 0x2B8E when Putmr ≥ 0x18 (6 s), the 1 s timer [0x020C] ≥ 4, Vip_enable R2A.2 (set once Putmr ≥ 0x10, 0x2AFF-0x2B08), and VSS byte 0x0257 ≤ [0xCA8A] = 4 when VSS is on (trans type [0xCA0B] = 4 skips the in-gear test); KOER table 0x2DD2 | FACT (code); runs: section 9 KOEO and KOER rows |
| Engine ID | Vip_code 0x5510 >> (… − PIPsC) at 0x2BC6-0x2BCE (A9L aligned): the 6-cylinder ID | FACT |
| sti | **ad11** (the EGO1 channel). A9L's Stiflg test sits at 0x2B0E (`jnb B7,Rea`), and Rea.7 is set at 0x7FF6 from subroutine 0x8135, which sorts [0x0114] into bands at 0x6B00, 0x8BC0 and 0xD600 and sets Rea.7 below 0x8BC0 (559 counts) | FACT (runs `koeo_hsi*_low`: no HSI line enters; `koeo_ad11_*`: self-test at 500 counts and below, none at 600 and above; `koeo_sti0`, `koeo_sti300`, `koeo_sti480_long` pass). Grounded counts 480: INFERENCE, in the request band 428-558 that does not also set the sensor-fault flag; the real line's level is hardware |
| octane | **port_in:0x0930.3** (Rcb.5): spark limit + [0xCFCE] = −384 (−3 °) when [0xCFB9] = 1 (0x2476-0x2483) | FACT (code); name INFERENCE |
| fpm | **ad4** (the EGO2 channel), not ANY1's port bit: [0xD55E] = 0 keeps port 0x0930 bit 3 (Rcb.5) from setting Re9.2 at 0x8075 (that bit is the octane input here). The KOEO pump check reads ad4 through 0x8135 (Reb.5 at 559 counts and above): 543 with it low and the pump on, 542 with it high and the pump off | FACT (runs `koeo_bench_try1`, `koeo_no_fpm`: 543; `koeo_ego2_1000`: 542; `koeo_bench`: none with ad4 following the pump; `koeo_fpm_hi3`, `koeo_d55e_1_fpm3`: the port bit). `[bench] fpm` on an A/D pin with `fpm_ad_counts = [480, 1000]` (INFERENCE levels) |
| boo (brake) | port_in:0x0930.4 (Rcb.6) → Re6.1 when [0xC9FF] = 1 (0x807B-0x8087, aligned ANY1 0x67E2-0x67EE) | FACT (code); name INFERENCE |
| power steering | port_in:0x0930.0 (Rcb.2) → R27.4 when [0xCA07] ≠ 0 (= 0: off) | FACT |
| occ_outputs | **fp (LSO 7), evr (DCO 1), canp (DCO 2), ss34 (LSO 1), tcc (DCO 4)**: the output-circuit test posts 556, 558, 565, 566 and 629 for each one OCC does not follow | FACT (runs `koeo_occ_no_*`, `koeo_bench`) |
| KOEO bench values | MAF 16 counts (159 at 20 and above, none at 19: `koeo_maf_*`); TP 176 (121 at 130 and 250 and above, none at 150-220: `koeo_tp_*`); NDS 256 (522 at 512: `koeo_nds_512`); EVP 96 (335 at 200 and 512, none at 40-150: `koeo_evp_*`); A/C on HSI 4 low (539 high: `koeo_ac_on`); IDM 2 kHz (226 with none or 1 kHz: `koeo_no_idm`, `koeo_idm_1k`); with them the bench passes 111, 10, 111 (`koeo_bench`) | FACT |
| KOEO under the engine plant | 226, 10, 111: the EDIS key-on heartbeat is not IDM (as ANY1). The plant mirrors the pump on ad4 (the bench's off level with the pump off, its EGO2 sensor with it on), so the pump step passes. Before the T4J1 profile review the plant held its EGO2 there whatever the pump did, and KOEO sent 542 too | FACT (test `vet1_koeo_with_the_engine_plant`) |
| KOER | STI grounded on ad11 with the engine idling warm: R2A.5 set, the idle raised, engine ID 30 sent (`koer_trace`, `koer_engine`). The built-in KOER routine runs to the end with the engine running and posts **172, 129, 536** (`koer_engine`, `koer_goose_late`). Each is a ROM test (runs `koer_*`, driver `tools/koer_trace.rs`): **129** (MAF change too small): VET1 arms the dynamic-response test (Rd7 bits 4 and 6 at 70.5 s after STI) and sends its one-pulse prompt at 70.75 s; 0x4BD9 then stores the baselines (RPM to 0x03A0, MAF A/D [0x011A] to 0x03A2) and 0x4C17 wants the MAF up by [0xD84E] = 6400 (100 counts), the RPM by [0xD848] = 1600 (400 rpm, else 538). The routine's goose, timed for ANY1's prompt, starts at 70.3 s, before the baselines; a goose 0.75 s after the prompt posts neither 129 nor 538 (`koer_goose_prompt`). **536** (brake not cycled): [0xC9FF] = 1 enables the brake input (port 0x0930 bit 4, Rcb.6) and its KOER check (R2B bits 4 and 5 at 0x4C65-0x4C75); the routine presses no brake, and the plant drives no brake switch; the bit high for 2 s, 10 s into KOER, clears it (`koer_brake`). **172** (bank 1 EGO not switching): STI is read on ad11, EGO1's channel; releasing STI ends KOER (R2A.5 clears, `koer_sti_release`), so EGO1 is held at the STI level for the whole test. How the real harness shares the line is hardware (UNKNOWN) | FACT (code, runs) |

## 10. Rev limits, idle target, other limits

| Item | Value | Label / evidence |
|---|---|---|
| PIP-period floor | **[0xBE1E] = 1282 ticks** (6500 rpm at 3 PIPs/rev) into 0x037C (0x8548-0x855D, aligned ANY1 0x6DCA-0x6DDF; 0xBE1C = 1923, 0xBE20 = 961 for PIPsC 4/8) | FACT |
| Rev limiter | pairs of RPM × 4 at **0xD776 + 4 × idx** (Rfc+0x10), turned into PIP periods by 33,333,333 / (RPM × 4) (0x8832: numerator words 0x83E4 = 0x01FC, 0x83EA = 0xA055, PIPsC-indexed); first word → 0x0392 (all-fuel cut Re1.0), second → 0x0390 (half fuel R60.0, every other injection, Re3.1 toggle at 0x716C-0x7175), cleared above 0x0390 + [0xD78E] = 118 ticks | FACT |
| idx selection (0x8781-0x87A8) | 0 if R94.4; 1 if R94.5 (ECT > [0xD76B] = 127 is never true); 2 in neutral; **3 in drive (Re3.7)** | FACT |
| Values | idx 0, 1: 7000/7000 rpm; **idx 2 (neutral): cut 5200, half fuel from 4000 (clears below about 3786)**; **idx 3 (drive): cut 5400, half fuel from 5250 (clears below about 4887)** | FACT (bytes 0xD776-0xD785, calc) |
| Speed limiter | [0xD51C..0xD51F] = 255 × 4: off | FACT |
| Desired idle | routine 0xA127-0xA2B2, aligned ANY1 0x916D-0x9225 (Update_Idle). In rpm/8: fn **0xBFE4**(ECT) [(127, 50), (119, 44), (109, 0), (75, 0), (35, 9), (10, 39), (−128, 39)] + fn **0xBFF4**(ACT) [(127, 0), (10, 0), (−10, 6)] + fn 0xD6FC(0x041F low-battery time) [(255, 19), (130, 19), (40, 0)] + [0xCAA2] = 0 if Atmr1 < [0xCAAD] = 0 + fn **0xCD6C**(Tcstrt) [(127, 6), (112, 25), (60, 25), (20, 56), (−128, 56)] if Atmr1 < **[0xCAAC] = 15 s**; Desnlo filter 0x0158 ([0xD578] = 4096); then base **[0xCA9E] = 100 (800 rpm) in neutral**, **[0xCAA0] = 90 (720 rpm) in drive**; drive clip [0xCAA6] = 119 (952 rpm); other adders 0 | FACT (bytes, code); rpm/8 unit INFERENCE (ANY1 §11.11). **Warm idle target: 800 rpm neutral, 720 rpm drive** |
| Failure-mode idle | ISC [0xCB02] = 13763, Dsdrpm [0xCB04] = 50 (800 rpm) (0xA0BA-0xA0CC, aligned ANY1 0x910D) | FACT (same as ANY1) |
| Lambda clamp | [0xC3C0] = 42598 (1.30), [0xC3C2] = 22938 (0.70) (0x8F90-0x8F9A aligned ANY1 0x78DE) | FACT |

## 11. Engine and vehicle

| Item | Value | Label |
|---|---|---|
| Engine | **ford-cologne-4.0-ohv-1993** fits: 6 cylinders, firing order 1-4-2-5-3-6, banks 1-3/4-6 (ROM bytes 0xC8B3, 0xC8AB, FACT), the same Engdisp 7473 (FACT bytes, 3958 cm³ INFERENCE), same Vpiptm, tkyon2, warm-timer, crank-limit structure as ANY1 | INFERENCE that it is the same engine (the ROM cannot name it); the application facts (1994 Explorer 4.0) say it is the 4.0 OHV. The 4.0 SOHC came in 1997 (outside the target year) |
| Engine file change | reused for VET1 (same engine); its name now says "strategies ANY1 and VET1" and its note gives VET1's ROM facts. No VET1 injector row: the injectors are the engine's hardware, VET1's high slope [0xC3EA] = 12017 is ANY1's (2.599 g/s), and open loop the plant's λ is what VET1 commands within 1.1 % at 20 °C, 1000-3500 rpm; the small hot pulses (2.3-3.6 ms at 88 °C, 1000-2000 rpm) come out 2.2-2.7 % rich (test `vet1_fuel_asked_is_fuel_delivered`, band 3 %). INFERENCE, not settled: the gap between VET1's rule below the breakpoint and the engine's two-slope split, or a hot fuel term outside Lambse (a 3.7 ms pulse at 20 °C is 1 % lean) | resolved for the band; the cause is open |
| Injectors | 19.69 / 20.63 lb/h (A9L unit) below/above the breakpoint | INFERENCE (unit) |
| Transmission | automatic: trans type **[0xCA0B] = 4** (> 3, A9L's manual codes are ≤ 3); [0xCA0C] = 2 enables the 3-4 shift solenoid (lso:1) and the converter clutch (DCO4) and the TP × speed tables 0xD026-0xD0BC, 0xBEE0, 0xBF44 (shift schedule, INFERENCE) | FACT (bytes, code); A4LD is INFERENCE (1994 Explorer automatic) |
| Vehicle file | `emulator/definitions/vehicles/ford-explorer-40-auto-1994.toml`: the A4LD's ratios 2.474/1.474/1.000/0.750 (FACT, sources in the file), tyre 235/75R15 (radius 0.367 m, INFERENCE), mass 1838 kg (INFERENCE, Limited trim's curb weight); final drive and drag area UNKNOWN (no source fetched). The engine plant does not read vehicle files | resolved as far as sources go |
| VSS scale | 0x0257 = 0.9 × Hz | FACT (trace-2 runs) |

## 12. Draft blocks (for the ledger; labels as above)

```toml
[signals]
vcal = ad:1   vpwr = ad:2   occ = ad:3   ego2 = ad:4   maf = ad:6   tp = ad:7
ect  = ad:8   act  = ad:9   nds = ad:10  ego1 = ad:11  evp = ad:12
pip = hsi:0   bp = hsi:2 (unused)   acc = hsi:4   vss = hsi:5   cid = hsi:6   idm = hsi:7
inj1..inj6 = hso:0..hso:5   saw = hso:8 (alias spout)
ss34 = lso:1   sto = lso:5 (alias mil)   wac = lso:6   fp = lso:7   tad = lso:0   tab = lso:4
octane = port_in:0x0930.3   boo = port_in:0x0930.4
# isc = DCO0, evr = DCO1, canp = DCO2 (INFERENCE), tcc = DCO4 (INFERENCE): no pin space yet

[plant]
injector_banks = [0, 0, 0, 1, 1, 1]      injector_cylinders = [1, 1, 1, 1, 1, 1]
driven_hsi = ["pip", "vss", "cid", "idm"]
driven_ad  = ["vcal","vpwr","occ","ego2","maf","tp","ect","act","nds","ego1","evp"]
pips_per_rev = 3
[plant.inputs]  vcal_counts 512, vpwr_volts_per_count 0.02722, nds_neutral_counts 256,
                nds_in_gear_counts 512, maf_vcal_ratio 10240, maf_zero_flow_counts 16, ego_inverted true
[plant.ignition] output "saw", selector "scalar.ign_type" (0xC9FE), edis_from 4, pips_per_cycle "scalar.pipsc" (0xCA12)

[readings]  rpm Ra4(0x00A4)  cranking Rdc.7  underspeed Rdc.2  synced R2E.6  fuel_in_sync R2E.7
            ect_f Ra7  act_f Ra8  vbat 0x0329  bp_inhg 0x0757  maf 0x0310  spark_adv 0x023C
            pw_ms (2*0x0320 + 0x0302)*2.4us  lambse1 0x0324  closed_loop !R69.5  load 0x0312
[self_test] sto lso:5, code_table 0x2A56 (79), stored_codes 0x0758, vip R2A, fast_digit_order [2,3,1]
[profile]   kam = ["0x0700..0x07FF"] (INFERENCE)
[application.all] engine = "ford-cologne-4.0-ohv-1993"
```

## 13. Open items of the static trace (each closed in section 14)

1. **DUCE outputs**: ISC (DCO0), EVR (DCO1) need a pin space the format and plant do not have; no
   AM1/AM2 pin exists. The `engine` capability cannot be declared as the format stands (same gap as
   ANTI).
2. **CID**: VET1 enables HSI6 CID; the plant drives none. Check that VET1 fuels and closes the loop
   with no CID, and find the CID phase that gives cylinder 1 if a CID model is added.
3. **STI line**: HSI3 is never read; find how VET1 enters KOEO/KOER (try HSI3 grounded, then ad11
   low, per §9) before the `[bench]` and `[self_test]` runs.
4. KOEO bench values (MAF limit, TP window, NDS, IDM pulse, A/C, OCC script outputs and steps, FPM
   off) and the KOEO/KOER code output.
5. Pulse width: confirm (2 × 0x0320 + 0x0302) × 2.4 µs equals the HSO0 high time; confirm EGO1 →
   bank 1 (cyl 1-3, Lambse1) by an EGO-pairing run; confirm ego_inverted and the 0x6AC0 bank-1 trip.
6. Injector model: VET1's slope rule (§3) is not ANY1's; the plant's compiled 4.0 OHV injector
   constants are ANY1's. Decide on per-strategy injector numbers and trace the fuel word's unit for
   the breakpoint (0x02E6 × 0x03D4 against [0xC382] = 363).
7. KAM keep range (0x0700..0x07FF) by the CM 512 run.
8. Phase: underspeed set point is a function of ECT (fn 0xD74E), not a scalar; Reb.1 (HEGO fault)
   also forces open loop after the chain; optional roles iscflg/fmem/warm_up/kam_error not traced.
9. Desired idle check by run (800 rpm neutral warm).
10. Vehicle file facts (1994 Explorer 4.0 automatic: gearbox, ratios, final drive, tyre, mass) need
    sources; none are in the ROM except the VSS 0.9/Hz count.

## 14. Runs that closed the open items

Each item of section 13, with what the runs found (logs in `runs/`).

| # | Item | Result | Runs |
|---|---|---|---|
| 1 | DUCE outputs | `dco:N` pins (section 6); isc dco:0, evr dco:1; no AM pair | `duce_isc`, `koeo_occ_no_*` |
| 2 | CID | the plant drives it (VET1 profile review): synced, no stored code (test `vet1_syncs_on_cid_with_no_codes`). Without it VET1 fuels sequentially in firing order but unsynced and stores 214 | `cid_none`, `cid_wave`, `cid_engine` |
| 3 | STI | ad11 below 559 counts (section 9); HSI 3 is never read | `koeo_hsi*_low`, `koeo_ad11_*`, `koeo_sti0`, `koeo_sti300`, `koeo_sti480*` |
| 4 | KOEO values | section 9; bench pass 111, 10, 111 | `koeo_*` |
| 5a | Pulse width | HSO 0's high time is 2 x 0x0320 + 0x0302 ticks: 2536 at 1500 rpm (2 x 1164 + 208), 1562 at 2500 | `pw_1500`, `pw_2500` |
| 5b | EGO pairing | EGO1 (ad11) moves Lambse1 alone, EGO2 (ad4) Lambse2 alone; 200 and 344 counts lean the bank, 1000 counts enrich it: `ego_inverted = true` | `ego_11_*`, `ego_4_*`, `ego_pairing` |
| 5c | EGO network | with the plant's stage line 1367 - 1137 x V a rich sensor reads about 400 counts, below the STI band edge: Rea.7 is set whenever bank 1 is rich, and EGO2 below 559 counts skips its filter, so bank 2 stays near λ 0.85 and the module enters KOER while running. The ledger gives the network 1071 - 480 x V (INFERENCE, hardware): 0.45 V at 855 counts, a 1.0 V sensor at 591 | `eng_ego_default`, `eng_ego_default_vip`, `eng_hot_start` |
| 6 | Injector model | no VET1 row (section 11). One more fix came out of this run: `[plant] injector_cylinders = [1, 1, 1, 1, 1, 1]` put the plant on its bank-fire path (each pulse weighted by its age over the last cycle), which gave each bank a λ ripple of about 10 % at the cylinder-event rate (0.71-0.85 at 2000 rpm, banks in antiphase). VET1's ledger leaves the key out (one cylinder per injector, the sequential path) | test `vet1_fuel_asked_is_fuel_delivered` |
| 7 | KAM keep range | 0x0700-0x07FF (and 0x0742-0x07C0) kept over a key cycle: KOEO 111; 0x0700-0x0701 kept: 512 (keep-alive memory lost). `0x0700..0x07FF` stays (INFERENCE above 0x07C0, FACT that it covers what VET1 uses) | `koeo_bench`, `koeo_kam_*` |
| 8 | Phase | the underspeed set point is fn 0xD74E of ECT; the phase reads the module's own Rdc.2, so no scalar is needed. Reb.1 (HEGO fault) is the chain's last item (`clear = "ram.hego_fault"`). iscflg 0x015D and fmem Rde by alignment (INFERENCE), warm_up R25.1 and kam_error R28.7 by alignment at the instruction (FACT). Wrmego (Reb.2) is cleared at 0x88E5 and set again at 0x88F2 on every pass; the phase tracker takes one sample out of closed loop as no change | test `vet1_phase_follows_a_hot_start` |
| 9 | Idle target | free and warm in neutral the engine idles at 795 rpm (median over 30 s), the module's target 800 | test `vet1_starts_idles_and_closes_the_loop` |
| 10 | Vehicle | file written (section 11) | |

**Code 214 and the MIL (FACT).** With no CID driven, VET1 stored one continuous-memory code,
214 (CID circuit), and lit the MIL on LSO 5. With the plant's CID it stores none and the MIL stays
off (test `vet1_syncs_on_cid_with_no_codes`, run `cid_engine`).

**Rev limit (run `revlimit_neutral`, test `vet1_rev_limit_in_neutral`).** Warm, in neutral, at full
throttle: 0x0392 = 1602 and 0x0390 = 2083 ticks (5200 and 4000 rpm at 3 PIPs per revolution);
half fuel (Re1.1, every other injection: with the firing order alternating banks, that is one
bank's pulses) from about 4060 rpm, the all-fuel cut (Re1.0) at the top, and the engine held at
5140-5350 rpm. The logs `revlimit_neutral`, `eng_hot_start`, `koer_engine` and `koeo_engine` were
taken again on the build of the VET1 profile review (`tools/rerun.py`): the routine's samples at
full throttle read 5170-5313 rpm. (Before the EGO network and injector fixes the same routine settled at 3790 rpm
after 5 s at the limit.)

**Idle air (FACT, listing and runs; VET1 profile review).** The idle-air demand chain:

- 0xA5F6-0xA77F sums Rdes into 0x014E (stored at 0xA77B, × 2): the base (0xA2C0-0xA34A, tables
  0xCE98/0xCE6E), the part-throttle term 0x0152 / 2, the KAM cell 0x07B6 + 2 × byte 0x015E, / 2 (0x07BA
  at idle in neutral, 0x015E = 2) and the integrator **0x0438** / 2. 0x0438 is `[R70+b8]` with R70 = 0x0480
  (`ldw R70,480` at 0x82A2); it accumulates the RPM error 0x0148 (`[R6a+c8]`, the offset sign-extended) × gain at 0xA69C-0xA6C4 and is
  clipped to [0xCA7C] = -2048 .. [0xCA7A] = 2048 (0xA6AC-0xA6BE). (An earlier reading named
  0x0538 as the integrator; 0x0538 is a spark-block input, trace-1.)
- 0xA780-0xA7A9: demand 0x0316 = (Rdes - fn 0xCE66(BP) × 16 - [0xCA7E] = 2058) × 239 / BP
  0x0757, with a floor of [0xCA80] = 20 (`jc` keeps values at or above it).
- 0xA7CB-0xA805: Rb2 = table 0xCEC2 (row fn 0xCD24 of 0x03DA, column fn 0xCD44 of 0x0316) × 128.
  Row 0 (the rows 0-3 idle reads, all equal) gives duty 0, 30.1, 39.8, 47.7, 55.1, 60.2, 64.8,
  73.0, 82.0, 99.6 % at demand 0, 66, 524, 1147, 1905, 2560, 3359, 6144, 7987, 9830: the
  calibration's inverse of its valve (no flow below 30 % duty, steep near the top).
- The KAM cell learns from the integrator at 0xA81A-0xA8A8 (one count per pass toward it).

With the plant's valve in proportion to its duty, every duty passed more air than the transfer
expects, so the module trimmed down (run `hot_start_linear`, coolant 90 °C, intake air 35 °C,
from the key alone): 0x0438 ran to about -1170 while Rdes fell from 4022 to 2118 and the demand
from 2095 to its floor (57-83); the first column then gives Rb2 2944-8832. Before CID was driven
this stopped the engine about 3.75 s after the loop closed (the reviewer's run: Rdes sliding from
4118 to 2112 over 20 s, not one step); with the plant's CID and top-up pulses it now holds about
800 rpm on the floor. The 36 s "idle dip" of the dyno start was, by the same trend, the floor reached later (INFERENCE: the
dip is gone with the curve below).

The fix is the plant's valve: `[plant] isc_flow` is the inverse of row 0 above (flow share =
demand / 9830 at each column's duty; full open stays the plant's valve; INFERENCE that the demand
counts air through the valve). With it (run `hot_start_valve`) the loop closes at about 20 s,
0x0438 trims up to about +1250 (within its clip) and moves into KAM 0x07BA (350 counts by 80 s),
the demand sits near 2400-2600 (Rb2 about 60 %) and the engine idles at 790-796 rpm; the dyno
start idles at 795 rpm with no dip (tests `vet1_hot_key_start_idles`,
`vet1_starts_idles_and_closes_the_loop`). The residual trim says the plant still needs about a
third more valve air at 800 rpm hot than the base expects; the module's own adaptation covers it.

**Cold warm-up (FACT, run `cold_warmup`, driver `tools/cold_warmup.py`).** From the key at −7 °C
with the warm-up at 10x the module holds its own idle target from about 25 s (800-850 rpm, the
error 0x014C under 60, 0x0438 at +900 inside its clip, 19-21 kg/h); the plant warms its coolant by
the air taken, so 80 °C comes at about 131 s and the cold-start routine's 120 s wait (L12) times
out at 77.2 °C.

**Top-up pulses (FACT, run).** Synced on CID, VET1 adds a short second pulse to a cylinder whose
fuel rose after its main pulse (a tip-in: 6.1 ms then 1.3 ms on HSO 4 about 20 ms apart at
850 rpm). The plant took only each injector's latest pulse, so on a throttle ramp from idle it
saw the top-ups alone, λ ran to 4 and the engine stalled. It now adds the main pulse when the
latest one is a top-up out of the injector's rhythm: less than half a cycle after it and less than
half the gap before it (engine.rs `measure`). Pulses in a steady rhythm (once a cycle, or the
simultaneous pulses of a crank) still count one at a time, so GUFB's and ANY1's tests and every
GUFB and ANY1 shot are unchanged (a first rule, any pulse within half a cycle, moved GUFB's crank
and 24 of its shots).
