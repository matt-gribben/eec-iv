# ANTI (GHAJ0, EDIS-4) engine profile: static ROM trace

Image: `research/09-calibrations/GHAJ0/roms/ANTI.bin` (sha256 196bcc17…). Read-only trace for the
ANTI engine profile in the form of ANY1's (`58665f2f/ledger.toml` [signals] [readings] [self_test]
[bench] [plant] [plant.inputs] [plant.ignition] [phase] [profile]).

This is the static trace of the ANTI engine profile, corrected by the runs of section 11 (run
logs in `runs/`, the scripts that take them in `tools/`; `tools/runs.sh` re-takes every log). Where
a run settled or overturned a row, the row says so and section 11 gives the run.

Method. Linear listing with the inline-argument calls stepped over (`tools/full2.py` in this folder:
the lookup stubs 0x7768/0x776D/0x7770/0x7773/0x77DB/0x77E0/0x77E3/0x77E6 take 4 bytes; GetbytesR1a
0x41D0 takes 1, and its wrappers take their count: 0x4726 2 (SaveTCode), 0x473A 8 (range check),
0x444E 6, 0x41E9 2, 0x49E0 2; the fault recorder 0x40F8 takes 2), then aligned with the annotated
A9L listing (`emulator/testdata/A9L_lst.txt`) by `tools/align.py` (a copy of
`edis-native/tools/align.py` with ANTI's bases: R6a 0x180, R6c 0x280, R6e 0x380, R70 0x480, R72 0x580,
R74 0x7C0, R76 = Rfe + 0xFF = 0xDC53, Rf0..Rfe = C000 C1C4 C79E CF34 D31E D872 DADA DB54; short
indexes are sign-extended, so `[R6c+8c]` is 0x020C). 2647 of 13381 instructions align. The listing, the
alignment and their scripts were scratch files and are not kept. Labels: **FACT** = code, bytes or a cited
run; **INFERENCE** = reasoned, reason given. The static pass made no emulator run; section 11 has the runs.

---

## 0. Headline findings (read first)

1. **ANTI's self-test input (STI) is A/D channel 11, not an HSI line.** FACT (runs koeo_ad11_*:
   KOEO starts at power-up at 200-558 counts, not at 559 and above). Re8.7 is A9L's Stiflg
   (aligned 0x2B0B/0x2B1C/0x2B56 with A9L 0x6E63-0x6ED2). It is set at 0x87DC-0x87E6 when
   word 0x0114 (= ad11 × 64, scan table 0x53E0) is below 0x8BC0, i.e. **ad11 < 559 counts**, or when
   Rdd.1 is set (Rdd.1 is set at 0x5DE7 in the DCL/CART code that writes 0x0900/0x0902: a DCL
   self-test request, INFERENCE). Classifier 0x88F5: thresholds 0x6B00 / 0x8BC0 / 0xD600 = 428 / 559 /
   856 counts, the same as CBAZA's ZA0 (`CBAZA/ledger.toml` `[dcl] sti`). The HSI mask 0xE5 has no
   bit 3. STI on an A/D channel was added to the format for VET1 (commit c76956a); the ledger uses it.
2. **The "R2a.5 post-start standstill latch" in the ledger and README is KOER, A9L's Self_test bit.**
   FACT (alignment 0x2B1C ↔ A9L 0x6E77 "if (Self_test = 0) … normal strategy"; 0x5157 ↔ A9L 0x846C;
   0x6116 ↔ A9L 0x288B). The census entered it because the bench's default 512 counts on ad11 is
   below 559 = STI requested. Its "LSO bit 5 toggles every 0.4 s" is the STO (lso:5) sending codes, and
   the "0x5149 software restart" is A9L's self-test exit "Reboot system" (0x2B19 ↔ A9L 0x6E74 → 0x8440).
   `ram.r2a_5` and `scalar.r2a5_exit_speed` (0xCFB8) should be renamed (KOER running; KOER speed
   limit), and the README caveat re-read in that light. CONFLICT with the ledger's INFERENCE name.
3. **The plant must hold ad11 ≥ 559 counts unless it asks for a self-test.** FACT (code): with the
   engine stopped (Rda.7, set at power-on by the init list 0xBF36, entry 0xDA |= 0x84) and Re8.7, the
   module enters KOEO at 0x2B92-0x2B9E with no timer; running, KOER after 1 s of STI with Putmr ≥ 6 s.
   So the HEGO model on ad11 must output in 559-1023 counts: 559-855 reads rich, ≥ 856 lean
   (`ego_inverted = true`, as ANY1). INFERENCE for the rich/lean naming (A9L's comment "Set Mixture
   Rich" on Re4.7 at 0x87F1, where R16 = 1 for 559-855).
4. **ISC is on a DUCE channel (DCO0, 0x0940/0x0942).** FACT (trace-4 §5 run). The `dco:` pin space
   was added for VET1 (commit c76956a). The DUCE write routine 0xBC6B (channel byte offset in R32)
   is called for DCO0 with Rb0 (0xB121, ISC), DCO1 with Rcc (0xA730, in the EGR routine: EVR) and
   DCO2 with 0x011E (0xB336: canister purge, KOEO 565) (run duce_idle: periods 1735, 1387, 27776).
5. **Stoichiometry 14.64** FACT-bytes: `ldw R34,ea3d` at 0x991B, then `ml2w R34,[R16+32e]` (× Lambse):
   0xEA3D / 4096 = 14.640. The base fuel factor 0x04EA = (KAM adaptive 0x074E × … × 0x042A) /
   (14.64 × Lambse) (0x9909-0x992F). The stoich reading of the constant is INFERENCE (it equals ANY1's
   14.64 and sits where A9L's Sub21 multiplies by 2^16/14.64).
6. **Displacement from the ROM: about 1988 cm³** (4 × 496.9). [0xC7BA] = 5629 is A9L's Engdisp
   (`divw R3c,[Rf4+1c]` at 0x8E3B ↔ A9L 0x4066). ANTI computes Load = Archg × 2^15 / Engdisp and
   AM = Archg × PIPsC × Rpmx4 / 2^15 (0x8E17-0x8E44), where A9L shifts by 3 in both (2^13, 2^17); so
   ANTI's Archg is A9L's / 4 and Engdisp keeps A9L's unit, 0.0882816 cm³ per cylinder per count
   (ANY1.md §11.2): 5629 × 0.0882816 × 4 = 1987.7 cm³. The YB is 1993 cm³ (general knowledge): 0.3 %.
   FACT (bytes, code); the cm³ scale INFERENCE.
7. `scalar.ign_type` (0xCF36) is in `edis-native/drafts/GHAJ0.toml` but **not in the GHAJ0 ledger**;
   [plant.ignition] selector needs it moved in.
8. **ad4 is the fuel-pump monitor's channel** (Re9.5 = ad4 ≥ 559 counts), not an EGO2 in this
   calibration (one HEGO, [0xCF4B] = 1). **Corrected by run:** the KOEO step 0x44C9 (542/543) and
   the running check 0x2E64 run only when byte **[0xDB8B] = 1**; ANTI has 0, so KOEO never tests ad4
   (runs koeo_no_fpm, koeo_fpm_high: 111). The KOER step at **0x4F1C** is not gated: with the pump
   on (R46.7) and Re9.5 clear it sets R92.3, and KOER sends **543** (run koer_engine_fpm_low: 172,
   538, 543). These are every read of Re9.5 in the image (`jb`/`jnb B5,Re9` at 0x2E73 and 0x2EA6
   under the gate at 0x2E64, 0x44E2 and 0x44F6 under 0x44C9, and 0x4F1C; no byte or word read of
   Re9 or Re8 elsewhere). So the plant drives ad4 from the pump ([bench] fpm, fpm_follows "fp", fpm_ad_counts
   [480, 1000], the levels INFERENCE), and KOER sends 172 and 538 only (run koer_engine). OCC on an HSO pin (561 on hso:6) was added to the format for T4J1 (commit 6b8afa6).
9. **Closed loop has a second gate after the chain:** the loop runs (and Rdb.4 clears) only with
   R69.5 clear, Re9.1 clear (no learned HEGO fault, KAM 0x0744.1) and **[0x024C] ≥ [0xC7C9] = 1**
   (§4; corrected by run: `cmpb; jnc 934b` takes the open path when the count is *below* 1, and the
   loop closed in run cl_probe only once 0x024A-0x024C had counted to 1).

---

## 1. Ignition (all FACT unless marked)

| Item | Value | Evidence |
|---|---|---|
| selector | byte **0xCF36** ([Rf6+2]) = 4 | 0x5FFE-0x6007 `cmpb R53,4; jnc` sets R93.2 = (byte ≥ 4); SAW branch 0x667E `jb B2,R93`. GHAJ0-ANTI.md §1 (poke runs 00-03 no SAW, 04/05/FF SAW) |
| edis_from | **4** | same |
| output | **saw** on **hso:8** | table 0x5412 (0x58 set / 0xC8 clear), `ldw R8e,5412` at 0x671F; GHAJ0-ANTI.md §3 |
| pips_per_cycle | `scalar.pipsc` **0xCF4A** = 4 (2 PIPs/rev) | `ldzbw R14,[Rf6+16]` at 0x8DC6, `[Rf6+16]` at 0x8E1B (AM), 0x64EB (CID) |
| cylinders | **4** | PIPsC 4 |
| SAW encoding | 1540 µs − 25.6 µs/° : `sml2w R50,f999; asrdw 8; ad2w 604` at 0x668C-0x6694; floor 0x44 (0x104 in multi-spark), ceiling 0x704 (0x6698-0x66B9) | listing |
| fixed 10° | `ldw R50,504` (1284 µs) while Rda.2 (underspeed) at 0x6683 | listing |
| spark word | **0x0238** (`stw R50,[R6c+b8]` at 0x6660, A9L Saftot), signed quarter-degrees, **before** the clamp | listing ↔ A9L 0x2AC8 |
| spark clamp | min = signed byte **0xD32C** = 0 (0°), max = unsigned byte **0xD32D** = 220 (55°), 0x6664-0x667B; signed word compares | bytes, listing (ANY1's clamp shape, §11.4) |
| launch table | PIPsC-indexed 0x65E2 at 0x66EA | GHAJ0-ANTI.md §3 |
| firing order | channel order of injection **0, 2, 3, 1** (FACT, run, GHAJ0-ANTI.md §5) → **1-3-4-2** if channel n is cylinder n+1 | INFERENCE (mapping); 1-3-4-2 is the YB's order (general knowledge) |

## 2. Injectors

| Item | Value | Label / evidence |
|---|---|---|
| channels | **hso:0-3**, one per cylinder, **sequential** | FACT (run, GHAJ0-ANTI.md §5); InjTTab 0x5442-0x54F2 (8 × 22-byte entries, A9L 0x27EB shape) |
| sync | CID handler **0x64EB** (on HSI bit 6, called at 0x566E) counts PIPs (Rcf) against PIPsC × 32 / 2 and sets **R2e.6 and R2e.4** (`orb R2e,50` at 0x6548) when the count matches; cleared at 0x6521/0x653E. R2e.6 = A9L Synflg (0x604A). [0xCF3B] = 0 selects this branch, [0xDB57] = 0 | FACT (code); that CID is a once-per-cycle cam edge INFERENCE |
| fuel per injection | Fuelpw **0x032A** (+2 per bank index: `[R4e+32a]`, A9L Fuelpw1 at 0x7003 ↔ A9L 0x2EDD); each injector's high time is **2 × 0x032A + 0x0306** ticks of 2.4 µs, 0x0306 the dead time | FACT (runs pw_1500, pw_2500: 2515 = 2 × 1121 + 273, 1617 = 2 × 672 + 273) |
| slopes in use | fuel below the breakpoint divides by **0x0176**, at or above it by **0x0174** with offset **0x017A** (0x6F4F-0x6F5F: `ldw R4c,[0176]; cmpw R52,[C7B6]; jnc 6f63`, else `ldw R4c,[0174]; ldw R56,[017A]`). So 0x0176 is the low slope and 0x0174 the high slope (A9L Low_slope/Hi_slope order) | FACT (code) |
| calibrated slopes | low **[0xC804] = 18707**, high **[0xC802] = 18707**; 0x0176 = [0xC804] × factor(0x0414) via 0xA03A (0x99D1-0x99F2); 0x0174 = 0x0176 × [0xC802] / [0xC804] (0x9A11-0x9A1E); 0x017A = bp/0x0174 − bp/0x0176 terms (0x99F6-0x9A33) = 0 | FACT (bytes, code) |
| breakpoint | **[0xC7B6] = 0**: fuel is always ≥ 0, so the code always takes the high slope 0x0174 and offset 0x017A = 0; with [0xC802] = [0xC804] the two slopes are equal, so ANTI is in effect one slope | FACT |
| slope trim 0x0414 | product of table 0xCEEB (Rf4+0x74D; ECT/ACT blend × start ECT) and table 0xCED2 (Rf4+0x734; fn 0xCE72 of 0x0141, fn 0xCE5A of AM R98) at 0x90B3-0x9108: ANY1's 0x0310 hot-air trim in another shape | FACT (code); role INFERENCE |
| flow | 18707 × 0.00171662 = **32.1 lb/h** on A9L's unit | INFERENCE: the unit is A9L's; ANY1's check (§11.1) must be redone on ANTI's sequential pattern with a run (open) |
| dead time | fn **0xCD6C** of Vbat 0x0337 (× 0x0D06 at 0x88AF) | FACT (GHAJ0-ANTI.md §6) |
| fuel factor | 0x04EA = adaptive 0x074E × … / (0xEA3D × Lambse1) (0x9909-0x992F); fuel = 0x04EA × Archg-like 0x03DC (0x6F16-0x6F1B) | FACT (code) |

## 3. Pins ([signals])

A/D scan table **0x53E0** (FACT, bytes; walker 0x53AF-0x53DA ↔ A9L Read_AD 0x2232): ch1 → 0x010A,
ch2 → 0x0106, ch3 → 0x0108, ch4 → 0x0116, ch7 → 0x0118, ch8 → 0x010C, ch9 → 0x010E, ch10 → 0x0112,
ch11 → 0x0114, ch12 → 0x0110. ch6 (MAF) is read on its own at 0x6D3D-0x6D47 into 0x011A.

| Signal | Pin | Label / evidence |
|---|---|---|
| vcal | ad:1 | FACT: Vmaf = 0x011A × 0x2800 / [0x010A] at 0x6D73-0x6D84 (↔ A9L 0x2DC7) |
| vpwr | ad:2 | FACT: 0x0106 → Vbat byte **0x0337** (0x887B, 0x889B ↔ A9L Vbat 0x3C44); 0xDF at 512 counts (GHAJ0-ANTI.md §5): 1/16 V, INFERENCE as ANY1 |
| occ | ad:3 | FACT: 0x0108 is A9L's OCC_Raw (0x45E5/0x45F4 ↔ A9L 0x7ABF-0x7ACB) |
| fpm (ego2 slot) | ad:4 | FACT (code): 0x0116 runs through the classifier 0x88F5 at 0x8808-0x8813, which sets **Re9.5 when ad4 ≥ 559 counts**. KOEO step 0x44C9-0x44FD turns the pump on (R46.7, Rd7.0 holds it) and sends **543** if Re9.5 is clear, then off and sends **542** if Re9.5 is set: ad4 is the **fuel-pump monitor**. The EGO2 path (Egofl2 Re4.6, 0x8816-0x8839) is used only with two HEGOs; No_hegos **[0xCF4B] = 1** (bit 1 clear, 0x9694-0x9698 ↔ A9L 0x42E4). **Format gap:** `bench.fpm` must be a port_in pin (`ledger.rs:4471-4476`) **Run (§11):** the KOEO step and the running check are gated by [0xDB8B] = 1 (0x44C9, 0x2E64) and ANTI has 0; the KOER step 0x4F1C (`jb B5,Re9` / `jnb B7,R46` → R92.3, code 543) is not, and KOER reads it (run koer_engine_fpm_low) |
| maf | ad:6 | FACT |
| tp | ad:7 | FACT: 0x0118 = A9L TPS_Raw (0x84EF ↔ A9L 0x3932), into Ra2 |
| ect | ad:8 | FACT (code): 0x010C → thermistor fn 0xC1B0 (0x843B-0x8452) → **Ra7**; KOEO tests 0x010C with codes **117/118/116** (0x4328-0x4341), the ECT codes. Settles GHAJ0-ANTI.md's INFERENCE split |
| act | ad:9 | FACT (code): 0x010E → fn 0xC1B0 (0x8406-0x8416) → **Ra8**; KOEO tests 0x010E with **112/113/114** (0x439D-0x43B3), the ACT codes |
| ad10 | ad:10 | FACT: 0x0112 ≥ 0x8000 sets Re8.6 (0x86D3-0x86E2), used only when [0xCF43] (TRLOAD) is 1-5; [0xCF43] = 0. Not an NDS here |
| sti / ego1 | ad:11 | FACT: §0.1. Also HEGO 1 (Egofl1 Re4.7, 0x87EE ↔ A9L 0x3BB0) |
| evp | ad:12 | FACT: 0x0110 (0x41EF, 0xA56D, 0xA587); KOEO check 0x43BE-0x43C4 (`call 4aa2` + 10 bytes: 0x0110, limits 0xF158/0xF154, codes 335, 327/337 inside 0x4AA2) only when Rdf.4. Answers README open item "which pin 0x0110 is". EGR is calibrated out ([0xD894] = 0) |
| pip | hsi:0 | FACT (dispatch 0x565F → 0x5FF8) |
| ki | hsi:1 | FACT: handler gated by [0xD35F] = 0 (0x5680); unused |
| bp (MAP) | hsi:2 | FACT: 0x5677 → 0x65BA (A9L Bap_inth); frequency MAP, BP latched at key-on (trace-4) |
| acc | hsi:4 (level only) | FACT: Rc8 is the HSI level image (0x590E-0x5929 ↔ A9L Input_image); KOEO code **539** when Rc8.4 (0x43EC-0x43EF). Name from code 539 INFERENCE. Not in the interrupt mask |
| vss | hsi:5 | FACT: 0x5671 → 0x654F (filtered period); 0x04EF = 49/98/197 at 55/110/220 Hz (trace-1 runs) |
| cid | hsi:6 | FACT: 0x566B → 0x64EB; mask bit set ([0xCF3A] = 1) |
| idm | hsi:7 | FACT: 0x5665 → 0x5170 (A9L Idm_inth). With the type byte 4 it measures the edge-to-edge time into 0x02D0 (0x519B-0x51A0) and matches it against the pattern words at **0xDC06** [213, 1493, 427, 853, 640, 1067, 427, 40] with tolerance **[0xDC18] = 41** ticks (0x51D9-0x51FE, scall 0x53A1); a match of the last word (40 ticks ≈ 96 µs) sets **Rd8.1 and Rd8.2** (`orb Rd8,6` at 0x5207). KOEO **226** when **[0xDC24] = 1** ≠ 0 (`[R76+d1]`, short index: 0xDC53 − 0x2F) and Rd8.1 clear (0x4410-0x4419). The wave that passes: open (run) **Run (§11):** the bench's EDIS key-on pulse (64 µs every 262 ms) passes; with no wave or a 100-tick pulse KOEO posts 226 (runs koeo_raw_default, koeo_no_idm); either polarity passes (runs koeo_idm_rest_low, idle_idm_rest_*) |
| inj1-4 | hso:0-3 | FACT (run) |
| hso:4 | ECT-switched output (table 0xC20A) | FACT (trace-4 §7); actuator UNKNOWN |
| boost | hso:6 | FACT: duty 0x02E0, 40 Hz (period 10416 ticks); wastegate INFERENCE. KOEO OCC **561** drives it: 0x45BB writes 0x8000 then 0 to the word 0x02E0 (args `61 05 e0 02 06`) and checks the OCC change against [0xDDB0] = 2304 (36 counts) when [0xC4EC] ≠ 0 |
| hso:7 | Re7.1 discrete (config [0xD878] = 13), KOEO OCC code **552** when [0x0419] ≠ 0 | FACT (0xBE04; OCC args at 0x4516) |
| saw | hso:8 | FACT |
| hso:9 | pulse per PIP, off ([0xD35F] = 0) | FACT (trace-6 §1) |
| isc | DUCE DCO0 0x0940/0x0942 | FACT (trace-4 §5); see §0.4 |
| lso:0 | Rde.5 when Rdf.5 (config 13 path 0xBF01-0xBF1A); KOEO OCC **563** | FACT (code); 563 is Ford's high-fan code: fan INFERENCE |
| lso:1 | Re6.7 (0xB601-0xB608; Re6.7 from fn 0xC4B4/0xC490 of timer 0x0420); KOEO OCC **551** when Rdf.7 | FACT (code); actuator UNKNOWN |
| lso:2, lso:3 | Rde.6 / Rde.5 only when [0xD878] = 4 (0xBE0B-0xBE26) | FACT; not driven at config 13 |
| sto (mil) | **lso:5** | FACT: Sto_state R46.5 (0x41C1/0x41C9, 0x57BF/0x57C5 ↔ A9L 0x77AF "LSO output line 5 (STO) ON (MIL)"); R46 → LSO port at 0x5733-0x573A (`ldw R58,R46; xrw R58,0; ldb R2,R58; ldb R3,R59`) |
| lso:6 | set 0xB432 / cleared 0xB44B (Rae.6, Rea.7, timers 0x03EA/0x033E against [0xD004]/[0xD00E]) | FACT (code); A/C cut-out (WAC) INFERENCE |
| fp | **lso:7** | FACT: on while Tslpip 0x012E < 0x400 (1 s) (0xA297-0xA2A8; ↔ A9L Pump 0x79BE); on at power-up (init list 0xBF36: 0x46 \|= 0x80); KOEO OCC **556** limit 36 counts ([0xDDAA] = 2304) |
| dol | bidi:5 | FACT: toggled at 0x5868 with 0x094E (DUCE) and Dol_count Rbc; DOL INFERENCE (A9L's DOL count 0xA292) |
| port_in:0x0930.0 | Rc9.2 → R27.4 when [0xCF3F] ≠ 0 (0 here); KOEO 519 | FACT (0x58F4-0x5908 image, 0x87C9-0x87D2, 0x43F4-0x43FD); power steering switch FACT by alignment (R27.4 ↔ A9L Powsfg at 0x4EE4) |
| port_in:0x0930.3 | Rc9.5/Rc9.7; KOEO **341** when [0xD362] ≠ 0 (0 here) | FACT; octane/boost switch INFERENCE |
| not converted | ad0, ad5, ad13-15 (ad15 per GHAJ0-ANTI.md is converted elsewhere: open) | FACT (scan table) |

## 4. Dashboard readings ([readings])

| Role | ANTI | Label / evidence |
|---|---|---|
| rpm | **Ra4** word × 0.25 | FACT (↔ A9L Rpmx4 at 0x8D93; GHAJ0-ANTI.md §2 Ra4 = 8000 at 2000 rpm) |
| cranking | **Rda.7** | FACT (0x8107 ↔ A9L Cranking 0x37B5) |
| underspeed | **Rda.2** | FACT (0x63CB ↔ A9L Undsp) |
| synced | **R2e.6** | FACT (code §2; ↔ A9L Synflg). Needs CID edges; the bench PIP alone leaves it 0 (trace-6 §0, run) |
| fuel_in_sync | R2e.7 tested at 0x7018 (↔ A9L Fuel_in_sync) | FACT (run cl_probe: R2E = 0xD0 on the plant with CID); the setter not found in the linear listing |
| ect_f / act_f | **Ra7 / Ra8**, signed × 2 °F | FACT (code §3); scale INFERENCE (A9L) |
| vbat | **0x0337** byte / 16 V | FACT (address); scale INFERENCE |
| bp_inhg | **0x0757** × 0.125 inHg (high byte of 0x0756) | FACT (address); scale INFERENCE |
| map | 0x02F8 (MAP from HSI2, trace-4) | FACT; 1/512 inHg INFERENCE |
| maf | **0x031A** (stw at 0x6DD1 after the 0xC020 interpolation) × 0.3168 kg/h | FACT (address); scale INFERENCE |
| spark_adv | **0x0238** signed × 0.25° | FACT |
| load | **0x031C** / 32768 (↔ A9L Load 0x406F) | FACT; scale INFERENCE |
| perload | 0x031E (compared with fn 0xC92A/0xC946) | FACT (address) |
| lambse1 | **0x032E** / 32768 (↔ A9L Lambse1); lambse2 0x0330 (copied from 1 with one HEGO, 0x96B9-0x96BD) | FACT |
| closed_loop | Two levels (FACT, code). **R69.5** is the chain's open-loop flag: cleared at 0x92A2, set at 0x9318 by the first failing test, set at power-up (init list: 0x69 \|= 0x20). After the chain, 0x931B-0x9336 build **Re9.1** (HEGO unusable): set when KAM 0x0744.1 is set and No_hegos = 1 (or = 2 with 0x0744.0). 0x9339-0x9349 run the closed-loop path 0x94BA only when R69.5 and Re9.1 are clear and **[0x024C] < [0xC7C9] = 1**; else 0x934B sets **Rdb.4** and fixes the trims (0x0446/0x0448 = 0x8000). 0x94C7 clears Rdb.4 once the closed-loop path runs (not in KOER with R9a.4). So the reading is **!Rdb.4** (effective closed loop), with R69.5 as the phase's olflg. 0x024C is the third of the byte counters 0x024A-0x024C that 0x88E3 increments (from 0x8835 on an EGO2 event when No_hegos = 2); with one HEGO it may never move. Its clear and its role: open **Corrected by run:** the count test is `jnc 934b`, open while 0x024C is *below* [0xC7C9] = 1; in run cl_probe 0x024A-0x024C reached 1 at 15 s and R69.5, Rdb.4 cleared at 25 s. The dashboard reads !R69.5 and the phase adds Re9.1 and the count as chain items, so the two agree (tests/ledger_anti.rs) |
| pw_ms | (2 × 0x032A + 0x0306) × 2.4 µs | FACT (runs pw_1500, pw_2500) |
| lugtmr | **0x0139** (↔ A9L Lugtmr 0x41D0) | FACT |
| tp | Ra2 (TP), R90 (TP − Rca) | FACT (0x8522-0x8530) |
| target AFR | Lambse1 × 14.64 | §0.5 |

## 5. Self-test ([self_test], [bench])

| Item | Value | Label |
|---|---|---|
| sto, mil | lso:5 (R46.5) | FACT §3. One sink: the same bit is the lamp per A9L's comment, INFERENCE |
| sti | ad:11 < 559 counts (Re8.7), or DCL Rdd.1 | FACT §0.1 (runs koeo_ad11_*) |
| vip | **R2a**: .2 Vip_enable (Putmr ≥ 4 s, 0x2AF9-0x2B02), .3 Disable_running, .4 Disable_nostart, .5 Self_test (KOER), .6 No_start (KOEO, set 0x42C3) | FACT (alignment, code) |
| KOEO entry | engine stopped (Rda.7) and Re8.7, R2a.4 clear: 0x2B4B → 0x2B92-0x2B9E, step table **0x2DAC** (0x42A1, 0x42EB, 0x4328, 0x439B, 0x4508, 0x44C9, 0x44EB, 0x2BDE code output, 0x4676, 0x4697) | FACT |
| KOER entry | running, not underspeed, Re8.7 held: STI timer **0x020C** (1/1024 s while Re8.7, timer table 0xBAB7) high byte ≥ 4 (1 s), Vip_enable, Putmr 0x012A high byte ≥ 0x18 (6 s), R2a.3 clear, [0xCF43] < 3 path, and with VSS enabled (Rc.5) **0x04EF ≤ [0xCFB8] = 4** (0x2B56-0x2B88); step table **0x2DC0** (26 entries: 0x4759 init, 0x2BC0 engine ID, …, 0x2BDE code output at entry 21) | FACT |
| KOER exit | STI released (Re8.7 and R9a.5 clear) or 0x04EF > [0xCFB8] → reboot 0x5149, which sets R2a.3/.4 (0x515A-0x5166) | FACT |
| engine ID | 0x2BC0: Vip_code = (0x5510 − PIPsC) >> … (A9L 0x6F65) | FACT (code); 2 pulses for 4 cyl INFERENCE |
| goose | Rd7.1 (A9L Goose, 0x2BD2) | FACT (alignment) |
| code format | **3-digit BCD words**: SaveTCode **0x4726** + 2 inline bytes (`call 41d0` count 2), stored at [R30+0x0352] (list 0x0352, 20 words, 0x472A-0x4739); 0x0111 pass (0x2BE6), 0x0000 end | FACT |
| fast digit order | **[2, 3, 1]**: digit sender 0x2C42: in fast mode Rd4.0 `ldb R1a,R33; clrb R33; shlw R32,4; orb R32,R1a` (0x2C45-0x2C50), ANY1's 0x250F rotation | FACT (code) |
| STO cell | slow 0x190, fast 5, or 2 with R2c.4 (0x57A9-0x57BB) | FACT (code); units open |
| code_table | **0x2A4C**, 81 BCD words, index = KAM bit (0x2D99 `ldw R3a,[R30+2a4c]`, bound `cmpw R42,51` at 0x2D86) | FACT. Codes: 112 113 117 118 121 122 123 124 125 126 128 157 158 171 172 173 174 175 176 177 178 179 181 182 183 184 185 186 187 188 189 191 192 194 195 211 212 214 215 216 217 218 222 223 224 227 228 229 231 232 233 234 235 236 237 238 239 241 243 326 327 332 336 337 338 339 352 353 413 414 415 416 452 523 528 536 542 543 556 612 615. Reference words: [274, 275, 279, 280, 289, 290, 291, 292, 293, 294, 296, 343, 344, 369, 370, 371, 372, 373, 374, 375, 376, 377, 385, 386, 387, 388, 389, 390, 391, 392, 393, 401, 402, 404, 405, 529, 530, 532, 533, 534, 535, 536, 546, 547, 548, 551, 552, 553, 561, 562, 563, 564, 565, 566, 567, 568, 569, 577, 579, 806, 807, 818, 822, 823, 824, 825, 850, 851, 1043, 1044, 1045, 1046, 1106, 1315, 1320, 1334, 1346, 1347, 1366, 1554, 1557] |
| stored_codes | KAM bitmap **0x0758-0x0762** (`ldb R32,[R30+758]` at 0x2D74, bit n → byte n/8) | FACT |
| KAM | **0x0694-0x07FF**: the reset clears 0x0016-0x0691 (0x2039-0x2046) and SP starts at 0x0694 (0x214B), so 0x0692-0x0693 hold the first return address, not KAM. The lowest KAM operand is A9L's KAM table **Ktmtb100 at [R32+0x694]** (0x9D73, 0x9D9E ↔ A9L 0x495F "KAM Table 1"), with Ktmtb200 at 0x06EA, KLpct at 0x0752/0x0754, KCsuml 0x0748, flags 0x0744, BP 0x0756, adaptive 0x074E, codes 0x0758-0x0762 | FACT that those operands are KAM by A9L's names; the range end 0x07FF INFERENCE. KAM signature 0xAA check 0x54F9-0x5517 sets **Kam_error R28.7** and **Vip_kam Rd6.6** (code 512, 0x2D63-0x2D67) (FACT, ↔ A9L 0x2361-0x2392). Run with/without the key cycle: open |
| KOEO codes (inline at 0x4726 calls) | 2BE6:111 431A:511 4359:126 43E7:522 43EF:539 43FD:519 440B:341 4419:226 44BD:614 44C4:613 44E5:543 44F9:542 4777:998 4782:112 4789:113 4790:117 4797:118 479E:122 47A5:123 47AC:158 47B3:157 47BE:222 47C5:218 47CC:223 47D3:224 48D2:173 48D9:137 490C:172 4913:136 494C:314 4953:311 496C:313 4A35:213 4A96:332 4BCE:538 4BD8:129 4BE0:167 4BEB:225 4C08:536 4C21:521 4C29:543 4DF8:090 4E84:538 | FACT (bytes) |
| KOEO MAF | ch6 read directly at 0x436D-0x438C (A/D << 6): below [0xDC90] = 640 (**10 counts**) passes; 640 up to [0xDC96] = 62720 → **159**; ≥ 62720 (980 counts) → **158** | FACT: bench MAF < 10 counts |
| KOEO A/C | HSI 4 high → 539 | FACT: bench holds HSI 4 low |
| KOEO IDM | 226 unless Rd8.1 (set at 0x5207, §3 idm row) | FACT (gate) |
| KOEO MAP | with HSI2 in the mask (Rc.2): 126 if [0x0137] > [0xDC9C] = 154; else range check of **0x053C** between **[0xDC8A] = 1430 and [0xDC8C] = 4320**, code 126 (0x434C-0x4360) | FACT (code, bytes); what 0x053C is (the HSI2 period or MAP) and so the bench frequency: open **Run (§11):** 152 Hz passes, 90 Hz posts 126 (runs koeo_bench, koeo_bp_90hz) |
| KOEO ECT | 0x444E(A, B, code) sends code when [A] > [B]; encoded operands decoded by 0x4495 (bit 15 set: base register (hi & 0x70) >> 3 → Rf0..Rfe, plus the low 12 bits). ECT word 0x010C: **117** if below [0xDB8E] = 2560 (40 counts); **118** if above [0xDB90] = 59840 (935 counts); **116** if outside **[0xDBFE] = 4032 .. [0xDBFC] = 45888 (63-717 counts)** (0x473A range check) | FACT (code, bytes) |
| KOEO ACT | word 0x010E: **112** below [0xDB80] = 2560 (40 counts); **113** above [0xDB82] = 59840 (935); **114** outside [0xDBF6] = 0 .. [0xDBF4] = 65280 (never) | FACT |
| KOEO TP | 122/123 come from the fault bits 0x01D4.6/.7 (0x479B-0x47A5), set by the continuous range tests; no separate KOEO TP window found | FACT (code); which test sets the bits: open |
| KOEO FPM | ad4 ≥ 559 counts with the pump on (else **543**), < 559 with it off (else **542**) (0x44C9-0x44FD); runs only when [0xDB8B] = 1, and ANTI has 0 | FACT |
| KOER FPM | 0x4F1C: Re9.5 clear (ad4 < 559) with the pump on (R46.7) sets R92.3 → **543**; not gated by [0xDB8B] | FACT (code, run koer_engine_fpm_low) |
| bench fpm | signal.fpm, follows fp, **[480, 1000]** counts: the monitor mirrors the pump relay (LSO 7), as VET1's and T4J1's | INFERENCE (the levels are hardware) |
| KOEO 613/614 | 0x44BA-0x44C4: **614** when Rc9.5 (port 0x0930 bit 3), **613** when Rc9.4 is clear (port 0x0930 bit 2) | FACT (code); names UNKNOWN (Ford's 6xx are transmission/octane codes) |
| OCC outputs | 0x459F/0x45BB + 5 inline bytes (code, mask, SFR or RAM word, limit index → [0xDB54 + 0x256 + idx]): **556** fuel pump R46.7 → lso:7 (limit 2304 = 36 counts); **561** boost duty word 0x02E0 → hso:6 when [0xC4EC] ≠ 0 (0xFF01: on) (limit 2304); **552** Re7.1 → hso:7 when [0x0419] ≠ 0 (limit 0); **551** Re6.7 → lso:1 when Rdf.7 (limit 0); **564** Rde.6 when Rdf.6; **563** Rde.5 → lso:0 when Rdf.5 (limits 0) | FACT (bytes). **Format gap:** `bench.occ_outputs` accepts only lso/bidi/port pins (`ledger.rs:4466`); 561 needs the OCC to follow hso:6 **Corrected by run:** **565** (canister purge, DCO2) comes from the DUCE output test 0x4643 (scalls 0x4527, 0x4552; inline code and DUCE offset 4); 551, 563 and 564 need Rdf bits 7, 5 and 6 (clear: Rdf = 0x18 in run duce_idle), 558 (EVR on DCO1, scall 0x454B) runs only with Rdf.4 clear (`jb B4,Rdf` at 0x4548; set here), and 552 needs [0x0419] ≠ 0. Runs koeo_occ_no_*: 556, 561, 565 |

## 6. [plant] / [plant.inputs]

| Item | Value | Label |
|---|---|---|
| injector_banks / cylinders | four channels hso:0-3, sequential, one cylinder each | FACT (run) / INFERENCE (cylinder per channel) |
| driven_hsi | pip, bp (MAP frequency, **must have edges or no fuel**), vss, cid (for R2e.6), idm | FACT (mask 0xE5); idm/cid needs: open **Run (§11):** CID syncs the module (R2E = 0xD0) and IDM passes with the plant's EDIS |
| driven_ad | vcal, vpwr, occ, fpm (ad4), maf, tp, ect, act, ad10, ego1/sti, evp | FACT (scan table) |
| pips_per_rev | 2 | FACT |
| maf_vcal_ratio | **10240** (0x2800 at 0x6D77) | FACT |
| vcal_counts | 512 | INFERENCE (as ANY1) |
| vpwr_volts_per_count | 0.02722 | INFERENCE (0xDF at 512 counts, as ANY1) |
| ego_inverted | true; with STI open the EGO lives in **559-1023** on ad11: 559-855 rich, ≥ 856 lean. With STI requested (below 559) the classifier still switches: < 428 rich, 428-558 lean, so a KOER that passes needs the EGO switching across 428 while STI holds ad11 below 559. **Corrected by run:** the plant's STI holds ad11 at one level for the whole KOER, so the EGO test sends **172** (run koer_engine: 172, 538), as T4J1's does on its shared EGO1/STI line | FACT (classifier 0x88F5) / INFERENCE (polarity naming) |
| fpm | driven from the pump: 480 counts off, 1000 on ([bench] fpm_ad_counts, fpm_follows "fp"); only KOER reads it (0x4F1C, §0.8) | FACT (runs koeo_no_fpm, koeo_fpm_high, koer_engine, koer_engine_fpm_low) / INFERENCE (the levels) |
| maf_zero_flow_counts | < 10 for KOEO ([0xDC90] = 640) | FACT (limit) |
| MAP/BP | HSI2 ≈ 154 Hz sea level; key-on sample needs key on ≥ 5 s before PIP and 140-157 Hz (trace-4 §10); else BP = [0xD048] = 239 (29.9 inHg). The plant holds the bench's 152 Hz throughout (it has no manifold-pressure or boost output): the sample latches BP 229 with 0x0744.7 set and every start keeps it (run key_on_engine) | FACT (runs) |
| nds | none: [0xCF43] = 0, ad10 unused | FACT |

## 7. Phase ([phase]) and closed loop

| Role | ANTI | Label |
|---|---|---|
| cranking set | Ra4 < **[0xD88A] = 200** (50 rpm), 0x8101-0x8107 | FACT |
| cranking clear | Ra4 > **fn 0xDAAA(ECT)** = 1100 flat (275 rpm; stored 0x03F6), **Ectcnt 0x0416 ≥ 8**, **Pipcnt Raa ≥ [0xD886] = 4** (0x80C5-0x80E9) | FACT |
| underspeed set | Ra4 < **fn 0xDAC2(ECT)** = 1200 flat (300 rpm), and always while cranking (0x8125-0x8151) | FACT |
| underspeed clear | Ra4 > 1200 + **[0xD888] = 700** = 1900 (475 rpm) and Rc1.3 clear (0x8136-0x8147) | FACT |
| tkyon2 | **[0xD8C0] = 113** (word, 1/1024 s like Putmr: 0.11 s): Putmr 0x012A vs it before the start-temperature averaging (0x84B6-0x84BE, `cmpw` word to word) | FACT |
| ectcnt | **0x0416** (counts to 8) | FACT (0x80DB, 0x84AD-0x84DB). The A9L alignment's "Ectcnt" at 0x84E8 (0x0417) is the start ACT |
| tcstrt | **Ra6** (start ECT, 0x84E5); start ACT 0x0417 | FACT |
| putmr / tslpip | **0x012A** / **0x012E** (1/1024 s timers, table 0xBA73) | FACT |
| pump_timeout / pump | 0x400 (1 s), the immediate of `cmpw R14,400` at 0xA29E (bytes 0xA29F-0xA2A0; the ledger names the high byte 0xA2A0 = 4 at 1/4 s, since a word read at the odd address is not the operand) / **R46.7** | FACT |
| atmr1 / atmr2 | **Rbe** (1 s while not cranking, 0xBA76) / **Rbf** (Atmr2_On R24.6) | FACT (↔ A9L 0x65DE-0x6634) |
| apt / wot | Rce / **R24.0** | FACT (0x922B, 0xB683 alignment) |
| wrmego | **Re9.2**: cleared at 0x91F8 and set at 0x9205 each pass when Check_Timers **0x8099** carries, table **[Rf4+0x26] = 0xC7C4 = [20, 60, 30, 210, 120]** | FACT |
| cthigh / ctlow | **[0xCF38] = 75** (150 °F) / **[0xCF39] = 33** (66 °F): Ra6 ≥ 75 → Atmr1 ≥ 20 s; 33 < Ra6 < 75 → Atmr1 ≥ 60 and Atmr2 ≥ 30; Ra6 ≤ 33 → Atmr1 ≥ 210 and Atmr2 ≥ 120 | FACT |
| ppctr / pipnum | **Ra9** / **[0xC821] = 4** | FACT (0x60F6-0x60FF) |
| olflg | **R69.5** | FACT |
| ldflg | **Re3.1** (set 0x9247: Prld_ff Re3.0, not Apt, ECT in [0xC7CE]..[0xC7CF] = 0..127, Lugtmr ≥ [0xC7D0] = 40, Re9.2) | FACT |
| iscflg | 0x015B | FACT (alignment 0x9B3A ↔ A9L Iscflg) |
| vpiptm | **[0xDC1A] = 875** (word, same value as ANY1's 0xD7D4): the IDM handler compares Tslpip 0x012E with it at 0x5217-0x521B (sets R60.5) | FACT (code, bytes); the Vpiptm role INFERENCE (ANY1's pairing) |
| fmem | **Rdc** (byte 0x00DC): bit 5 holds ACT (0x8403 `jb B5,Rdc` skips the ad9 update to Ra8), bit 7 holds ECT (0x8438 `jb B7,Rdc` skips the ad8 update to Ra7), the bits ANY1's Fmem_flags Re0 has at 0x6465/0x649A; 0 at hot idle (run fmem_idle). **Corrected:** not Re0, whose bits are Hwflgl (.0/.1, 0xA96E), Powon/Powoff (.3/.2, 0x4EE7/0x4EEC), KOEO steps (.4/.5), the HSO 4 output off (.6, set 0xBED1, cleared 0xBEAC) and low Vbat (.7, 0x85DE): Re0 reads 0x40 at hot idle | FACT (code, run) |
| warm_up | **R25.1**: set at 0x4023 when not underspeed, start ECT Ra6 ≤ [0xDB84] = 60 (120 °F) and ECT Ra7 ≥ [0xDC04] = 83 (166 °F) | FACT (code, bytes); role INFERENCE (A9L Warm_up R25.1)  |
| kam_error | **R28.7** (0x54F9 cleared, 0x5517 set on a bad KAM signature) | FACT (↔ A9L Kam_error 0x2361/0x2382) |
| startup_table | **table.ol_enrich 0xCAC2** (8 × 10): rows fn **0xC0EA**(Rbe = Atmr1) [(255,112) (60,96) (28,80) (4,32) (0,0)], columns fn 0xC118 (ECT/ACT blend); subtracted from the open-loop λ at 0x9402 | FACT (GHAJ0 ledger entries `table.ol_enrich`, `function.ols_col_rbe`; trace-3 §1, trace-7 §1) |
| fn018 | **function.ols_col_rbe 0xC0EA** | FACT (as above) |
| after-start end | no row of 0xCAC2 is all zero (row 7 = [13, 13, 10, 6, 6, 0, 0, 0, 0, 0]): the whole-row rule finds no end, as on ANY1 (§11.6) → no AfterStart phase | FACT (bytes) |

**Closed-loop chain 0x92A2-0x9318** (FACT, listing; R69.5 cleared at 0x92A2, set at 0x9318; compares are
byte compares, `jc` taken when a ≥ b):

| Addr | Loop stays closed when | Chain item |
|---|---|---|
| 0x92A5 | R24.0 clear | throttle, clear ram.wot |
| 0x92A8 | Re9.2 set | warm_up, need wrmego |
| 0x92AB | R25.6 set | air, need chkair (R25.6, set 0xB164/0xB21D: name INFERENCE) |
| 0x92AE | R87.0 clear | limiter (VSS limit, thresholds 0xD882-0xD885 = 255, never set) |
| 0x92B1 | Rae.1 clear | limiter (the rev limit's cylinder-pair cut, §8) |
| 0x92B4 | Re3.1 clear | lugging, clear ldflg |
| 0x92B7 | Rd8.7 clear | other (the coil-fault cut, §8; never set as calibrated. **Corrected:** with PIPsC 4 it reads 0x01A2 and 0x01A3 only; 0x01A4 / [0xDD26] / [0xCF6E] are read only for PIPsC above 4) |
| 0x92BA | Rc1.5 clear | other, high VSS: set 0xB867 when 0x04EF > [0xC823] = 255, cleared < [0xC822] = 255: never |
| 0x92BD | while **Re2.7**: fn **0xC8B2**(0x04EF) > timer **0x0140** (`jleu` fails) | high_load (Perload 0x031E ≥ fn 0xC92A(ECT) = 62259 flat, hysteresis [0xC7D6] = 983; 0xB7B1-0xB7D0) |
| 0x92CD | while **Re2.6**: fn **0xC8BE**(0x04EF) > 0x0140 | high_load (Rdb.6: Perload ≥ fn 0xC946(Ra4) [52429 ≤ 2250 rpm … 24576 ≥ 6500 rpm], same hysteresis, and R26.2; 0xB7D3-0xB7FB) |
| 0x92DD | while **Re2.5**: 0x0140 < **[0xC7DA] = 4** | low_load (Rdb.5: Load 0x031C ≤ fn 0xC962(Ra4) = 0 flat → never; R29.0 VSS ≥ [0xC819] = 40; 0x0134 ≥ [0xC7DC]…; 0xB7FE-0xB84C) |
| 0x92EA | Ra9 ≥ [0xC821] = 4 | pips |
| 0x92F1 | while Re2.2: [0x0138] ≤ **[0xCFC9] = 255** | other (never fails) |
| 0x92FF | [0x013A] ≤ **[0xC7DB] = 255** | other (never fails) |
| 0x9309 | not (Iscflg 0x015B = 1 and Ra7 < **[0xC7CB] = 50**) | other (closed-throttle cold) |

Timer 0x0140 (1/8 s, always, entry 0xBADB) is cleared at 0xB858 when none of Re2.7/.6/.5 is set.
fn 0xC8B2 and fn 0xC8BE are flat 4 (0.5 s): the loop opens 0.5 s into a high-load window. These two
limits are functions of road speed, not stored values. Flat in ANTI.bin, so the ledger names each
function's first Y byte (0xC8B3, 0xC8BF) as a scalar, which is exact here.

## 8. Limits

| Item | Value | Label |
|---|---|---|
| PIP floor | Min_pip_dly 0x038C = [Rf0 + 0x1A + (PIPsC − 4)] = **[0xC01A] = 1667 ticks** (4.0 ms) = **7500 rpm** at 2 PIPs/rev (0x8DC6-0x8DDB ↔ A9L 0x3E55-0x3E6A); shorter PIPs dropped at 0x603B-0x6040 | FACT |
| rev limit thresholds | 0x03A2 / 0x03A0 / 0x03A4 = 50,000,000 / rpm×4 (constant 762:61568 at 0x8C62/0x8C68 for PIPsC 4, 0x909C) of words [Rfc + 0x10 + 4·state] / [Rfc + 0x12 + 4·state] (0x9017-0x9040); state 0 R94.4, 1 R94.5, 3 Re1.7, else **2** | FACT |
| words (DAEA…) | state 0: 28000/28000; 1: 28000/28000; **2 (0xDAF2): 27200/28000**; 3: 28000/28000; hysteresis [0xDB02] = 0 | FACT (bytes) |
| fuel cut (Rae.0) | both PIP periods < 0x03A2: **6800 rpm** (state 2) (0x60AB-0x60B7); also forced by R87.3 or Reb.6 (overboost). Rae.0 is read only at 0x721E: it sets Re5.2, and 0x724C skips the **main injection** (0x74E9 / 0x750E) and keeps the start time in the cylinder's slot 0x0262 + [R8e+5] (0x7266). The **top-up path 0x72EF** still runs: queued at each PIP by 0x64B8 while R2e.6 (Synflg) and Re6.0 are set (0x61E4 queues it only with Re6.0 clear) (Re6.0 set at 0x99C2 when [0xC7A8] = 1 is not 0), it compares the asked pulse 0x032A with the pulse delivered at that firing position, 0x04D2-0x04D9, written at 0x7665 (0x761E) on the main path only and so **frozen at the cut**. When 0x032A × 32768 / delivered reaches [0xC7B4] = 36012 (**1.099**) (0x7353-0x73BC) it takes the excess, at least 0x04CA = [0xC7B2] 262 × 0xCB73 >> 16 = **208** (0x99C5-0x99CD; 0x73C6), fits it to the time left (0x73D9: a pulse that would overrun becomes the time left, 0x7417-0x7426, or none when that is below 0x04CA; 0x04E8 read 0x00A5-0x00BA in the run) and schedules it at the kept start (0x7324-0x734E, HSO through 0x553F). Rae.0 does **not** open the loop (0x92B1 tests Rae.1), so while the EGO reads lean Lambse falls and 0x032A climbs past the threshold | FACT (code, bytes); **Run (§11 row 9, run rev_limit):** at 7100 rpm no pulse on HSO 0-3 for 0.3-0.4 s (0x032A below the threshold), then from 0x032A 0x01F3 against 0x04D2 0x01C5 (Lambse 0.976 → 0.836, loop closed) one top-up a cycle on every injector, 1.43 ms against 2.82 ms full (with the plant's MAP, boost B4: 1.43 ms against 5.66 ms: the width is the time left, 0x04E8 = 177 below the least width, not the load); the main path never taken, every kept injection topped up; the plant's fuel 0.73 g/s against 1.85. How long the cut stays total depends on how fast Lambse moves on the dyno hold (a run result, not a calibration value). The overboost runs (trace-4) saw no HSO 0 commands |
| R60.0 | set when both PIP periods are below 0x03A0 (**7000 rpm**), cleared when both are above 0x03A4 = 0x03A0 + [0xDB02] = 0x03A0 (0x6085-0x60A2) | FACT (code, bytes) |
| cylinder-pair cut (Rae.1) | set at 0x60C2 only when the Rae.0 test fails (0x60B7 jumps past it) and R60.0 or R87.6 is set (0x60BC-0x60BF). R87.6 needs road speed past [0xD882] = 255 (0x9051-0x9087): never. With [0xDB02] = 0, R60.0 sets and clears at one period, so Rae.1 needs a PIP period at or above 0x03A2 while R60.0 is still set, that is one period at or below 0x03A0 followed by one at or above 0x03A2: in state 2 (1785 / 1838 ticks) a 3 % jump in one PIP; in states 0, 1, 3 (one threshold) it lasts one PIP as the speed falls through 7000 rpm. Its effect: at 0x71F4-0x71FD it toggles Re1.1 on every injection (flipped while Rae.1 is set, flipped back after; nothing ties it to the CID), and 0x721B skips the main injection with Re1.1 set (Re5.2), which in the order HSO 0, 2, 3, 1 lands on every other injection: **one pair opposite in the firing order**, HSO 0 and 3 (cylinders 1 and 4) or HSO 2 and 1 (cylinders 2 and 3), whichever injection first saw Rae.1; at 0x92B1 it opens the loop. The top-up path (fuel-cut row) gives the cut pair a pulse only when the open-loop 0x032A passes 1.099 times its frozen pulse: on the fixed 152 Hz MAP it did not (HSO 0 and 3 stopped), with the plant's MAP it does (1308 against 1092) | FACT (code); **Run (§11):** with [0xDB02] poked to 100 (0x03A4 = 1885 ticks) Rae.1 holds at 6700 rpm after 7100 rpm, HSO 0 and 3 stop, HSO 1 and 2 pulse, R69.5 and Rdb.4 set; at 6500 rpm all four fuel. Stock, at a steady 7100 rpm Rae.1 stays clear |
| coil-fault cut (Rd8.7) | 0x8BB3-0x8C13, when [0xCF70] = 1: compares the fault counters of codes 215 (0x01A2) and 216 (0x01A3) (0x017C + code index, the counters 0x40F8 keeps) with their store limits [0xDD24] = [0xDD25] = 100 (and 217 (0x01A4) when PIPsC is above 4, 238 (0x01B3) when it is 8); past one it stores the coil's cylinder pair ([0xCF68] = 0x0401 coil A, [0xCF6A] = 0x0302 coil B) at **0x0474** ([R70 + 0xF4], the short offset signed: 0x0480 − 12) and sets Rd8.7; the scheduler (0x7203-0x7210) cuts the injectors of those cylinders, 0x92B7 opens the loop, 0x9559 takes the open-loop multiplier 0xDDFA and 0xA2C1 holds EGR off. The counters climb when 0x3D43-0x3D6C (type byte 3 or 4, CID in the HSI mask) finds the coil's miss count 0x02C8 + coil (bumped at 0x6308 for a spark with no IDM edge since the last, Rd8.4) past [0xDD36], by the step [0xDD75] / [0xDD76]. As calibrated **never**: [0xDD36] = 255 (a byte count never passes it) and both steps are 0 (0x4128 skips the count) | FACT (code, bytes); **Run (§11):** stock, an open coil sets nothing; with [0xDD36] = 0 and both steps 10 an open coil A stores 215 and cuts HSO 0 and 3, coil B stores 216 and cuts HSO 1 and 2 |
| VSS limiter | R87.0, thresholds 0xD882-0xD885 = 255 (off) | FACT (README) |
| spark clamp | 0..55° (§1) | FACT |

## 9. Idle target (0xA8E8-0xABD2, A9L Update_Idle aligned 0xA93F-0xA9E8 ↔ A9L 0x596D-0x5A0F)

R40 (rpm/8) = fn **0xC0B4**(ECT Ra7) [(127,0) (75,0) (65,13) (55,50) (−128,50): 0 above 150 °F, +400 rpm
below 110 °F] + fn **0xC0C4**(ACT) [0] (capped at [0xD8CA] = 19) + fn 0xDA58(0x03EC) [0] + fn 0xD438(0x0138)
[0, while Re2.2] + Bzzrpm **[0xCFD0] = 0** while Atmr1 < [0xCFDD] = 2 s + fn **0xD0FC**(Ra6 start ECT)
[(127,13) (90,13) (33,38) (−128,38): +104 rpm hot … +304 rpm cold] while Atmr1 < Tkdtm **[0xCFDC] = 22 s**;
/2 through Desnlo 0x0156 (filter [0xD8DE]); + **Nubase [0xCFCC] = 109** (neutral branch: R26.6 clear or
TRLOAD ≤ 3; else Neu_rpm [0xCFCE] = 86); + [0xCFD2] = 13 or [0xCFD4] = 13 when Rae.5; + [0xCFA8] = 0 with
Rde.5/Rdf.5. Dsdrpm **0x015A** (byte, rpm/16) stored at 0xABD2.
Warm, free-running target: **109 × 8 = 872 rpm** (+104 rpm while Rae.5). FACT (bytes, code); the
rpm/8 unit is A9L's (its Nubase 84 = 672 rpm), INFERENCE. **Run (§11):** the warm idle in neutral settles at a median of 872 rpm (run eng_hot_start, tests/engine_anti.rs).

## 10. Engine and vehicle facts for the definition files

- **Engine (new file needed; no engine/1 file is a YB):** 4 cylinders (PIPsC), firing order 1-3-4-2
  (INFERENCE §1), about 1988 cm³ from Engdisp (§0.6), stoichiometry 14.64 (§0.5), one injector slope
  18707 (≈ 32.1 lb/h on A9L's unit, INFERENCE), sequential injection, rev limit 6800 rpm (the main injection skipped, the top-up path
  still fuelling about half once the loop has gone rich, §8; R60.0 at 7000 rpm), PIP floor 7500 rpm, warm idle about 872 rpm, turbocharged (boost loop to about 1 bar,
  trace-4; plant has no boost model). Bore/stroke/rod etc. are not in the ROM: Cosworth YB
  (YBP small-turbo, T25) 90.82 × 76.95 mm = 1993 cm³ is general knowledge and needs sourcing.
- **Vehicle:** Escort RS Cosworth (ledger [application.all], FACT from S-MS/S-XA/S-WP-ESC); the ROM
  gives no gear ratios. VSS 0x04EF ≈ 0.893 per Hz (runs 49/98/197 at 55/110/220 Hz); mph needs
  pulses per mile (vehicle fact).
- [application.all] needs an `engine = { v = "<new id>" }` key like ANY1's.

## 11. Runs that closed the open items

All on `eec-bench` with the GHAJ0 ledger beside the image (`tools/runs.sh`; logs in `runs/`), or
in `emulator/tests/engine_anti.rs` and `tests/ledger_anti.rs`. FACT unless marked.

| Open item | Run | Result |
|---|---|---|
| 1. KOEO bench to 111 | koeo_raw_default (no profile, ad11 480, MAP 154 Hz) | KOEO at power-up; list 0x0352 = 226, 565, 556, 565, 561 (no IDM, OCC follows nothing) |
| | koeo_bench (the ledger's [bench]) | **111, 10, 111**: STI 480 counts on ad11, A/C low, the EDIS key-on IDM pulse on HSI 7, MAP 152 Hz, MAF 8 counts, OCC following fp, boost (HSO 6) and canp (DCO2) |
| | koeo_occ_no_fp / _boost / _canp | 556 / 561 / 565 565 |
| | koeo_no_idm, koeo_ac_high, koeo_bp_90hz | 226, 539, 126 |
| | koeo_maf_10, koeo_ect_40, koeo_ect_20, koeo_act_20 | 159, 116, 117, 112 (the windows of §5) |
| | koeo_no_fpm, koeo_fpm_high | 111 both: the pump-monitor step is gated by [0xDB8B] = 1 (0x44C9) and ANTI has 0; so is the running check 0x2E64 |
| | koer_engine_fpm_low | the bench's on level set to 480 (below 559): KOER sends 172, 538 and **543** (the ungated step 0x4F1C); with [480, 1000] it sends 172 and 538 (koer_engine) |
| 2. KOEO and KOER entry | koeo_ad11_200 … _900 | KOEO at power-up for 200, 427, 429, 558 counts; none at 559, 700, 900 (R2A 0x44 against 0x04) |
| | koer_engine | hot idle, STI grounded: R2A.5 set (KOER), slow block 10, **20** (the four-cylinder engine ID), 10, then 172 and 538 (STI holds the EGO channel; the goose not given) |
| 3. KAM | tests/ledger_anti.rs anti_key_cycle_keeps_kam | 0x0694-0x07FF kept, 0x0016-0x0691 cleared, no KAM fault (R28.7), BP flag 0x0744.7 kept |
| 4. Rdf | duce_idle | Rdf = 0x18 at idle (bits 3, 4): 551, 563, 564 and the LSO 0 path off; 558 skipped by Rdf.4 |
| 5. STO units, digit order | koeo_bench | the session's STO decoder reads 111, 10, 111 with fast order [2, 3, 1] |
| 6. CID, Fuel_in_sync | cl_probe | the plant's CID (high one crank revolution, rising 20° after cylinder 1's TDC) sets R2E = 0xD0 (Synflg, Sync_up_fuel, Fuel_in_sync) |
| 7. Fuelpw unit, injector flow | pw_1500, pw_2500 | each injector high 2 × 0x032A + 0x0306 ticks (2515 = 2 × 1121 + 273; 1617 = 2 × 672 + 273); set order HSO 0, 2, 3, 1 |
| | tests/engine_anti.rs anti_fuel_asked_is_fuel_delivered | the module's fuel is 0x04EA (= constant / Lambse: 0x04EA × Lambse is 2238 at every point) × the charge word 0x03DC, plus the transient term 0x04D0 × 4096 (0x6F16-0x6F2B). 0x03DC per gram of MAF air per intake is 9470-10680 between the points (11220 at hot idle): the module's own charge model. Corrected by it λ / Lambse is the same at four points within 0.5 % (1500 rpm within 3.5 %), so one linear slope; the plant's 3.75 g/s (INFERENCE) puts the mean at 1, every point within 6.5 %. The slope trim 0x0414 reads 0 (0x0174 = 0x0176 = 23539) |
| 8. Desired idle | eng_hot_start, tests | the warm idle settles at a median of 872 rpm (Nubase 109 × 8) |
| 9. Rev limit, Rae.1 | tests/engine_anti.rs anti_rev_limit_on_the_dyno (the plant's 6400 rpm limit raised; run rev_limit, which counts the scheduler's paths: main 0x724F, kept 0x7266, top-up 0x734E) | 6700 rpm: no cut, the main path, 2.82 ms pulses, 1.85 g/s; 7100: Rae.0, Re5.2 and R60.0 set, not Rae.1 (the Rae.0 path skips it, §8): **no pulse** on HSO 0-3 for 0.3-0.4 s while 0x032A is below 1.099 × the frozen 0x04D2, then one **top-up** a cycle on every injector (237 kept, 237 topped up, main 0), 1.43 ms, 0.73 g/s; 6900: Rae.0 without R60.0, the same top-up (1.47 ms, 0.74 g/s), 0x04D2 still frozen; back at 6700 the cut clears and the main path fuels |
| | tests/engine_anti.rs anti_rae1_cuts_one_cylinder_pair_with_its_hysteresis_poked ([0xDB02] = 100, calibration changed for the run; run rae1_poked; was anti_rae1_cuts_cylinders_1_and_4_with_its_hysteresis_poked) | 6700 rpm after 7100: Rae.1 set, Rae.0 clear, Re1.1 toggling, R69.5 and Rdb.4 set, one pair opposite in the firing order off the main path. On the bench's fixed 152 Hz MAP: HSO 0 and 3 (cylinders 1 and 4) not pulsing. With the plant's MAP (boost B4): HSO 2 and 1 cut, each given a 1.5 ms top-up (the open-loop 0x032A 1308 is 1.2 times their frozen 1092 / 1075) against 6.85 ms on HSO 0 and 3. Which pair is the toggle's start, not the ROM's; 6500 rpm: R60.0 clear, all four on the main path |
| Rd8.7 | tests/engine_anti.rs anti_an_open_coil_cuts_its_pair_only_with_the_gates_poked (one coil open at 1500 rpm on the dyno, 16 s; run open_coil_poked) | stock: 0x01A2 stays 0, Rd8.7 clear, no code; with [0xDD36] = 0, [0xDD75] = [0xDD76] = 10: coil A stores 215, Rd8.7 set, 0x0474 = 0x0401, HSO 0 and 3 stop; coil B stores 216, 0x0474 = 0x0302, HSO 1 and 2 stop |
| 10. Closed loop | cl_probe, eng_hot_start | Wrmego (Re9.2) at 20 s, the EGO count 0x024C at 1 at 15 s, R69.5 and Rdb.4 clear at 25 s; λ settles at 1.0 with Lambse 1.19 at hot idle (the charge word above) |
| 11. Format | | STI on ad, OCC on hso and the dco pin space were added for VET1 and T4J1; this profile adds only that EGO2 and NDS are optional (`ledger.rs`, ledger-format.md). ANTI's pump monitor uses the bench fpm as VET1's and T4J1's, but on a channel that is not EGO2's, so the plant writes its on level too (`engine.rs`, generic on the ledger). The road-speed chain limits are flat: their first Y bytes are scalars |
| 12. HSI2 / MAP | key_on_engine | 152 Hz from key-on: BP 0x0757 = 229 with 0x0744.7 set, kept by the start and a stall; MAP 0x02F8 stays 14716 (the plant has no manifold-pressure output) |
| | hold_4000, wot_dyno, tests anti_without_boost_logs_underboost_352 | with no turbo, above the underboost gates (Rpmx4 > [0xC4E8] = 11000 and R90 > [0xC4EA] = 19200) the boost error stays past [0xC4E6] = 4260: fault 0x42 (Reb.2, 0x7D0E; logged at 0x3F2F) stores **code 352** within 10 s at 4000 rpm, half throttle, and within 6 s of WOT at 3500 rpm. At WOT ANTI asks λ 0.94 at this (no-boost) load |
| 13. Engine and vehicle | WebFetch of S-WIKI pages | engine `ford-cosworth-yb-2.0-turbo` (1993 cm³ FACT, bore and stroke the Pinto 2.0's INFERENCE, 16 valves, turbo FACT), vehicle `ford-escort-rs-cosworth-1994` (1275 kg, MT-75 FACT; ratios, axle, tyres UNKNOWN) |

Other findings of the runs:

- **Cold start.** From the starter ANTI starts on the plant at 40 °C and above, not at 20 °C or below
  (runs cold_start_*): just after the crank exit the transient term 0x04D0 adds about twice the base
  fuel (run cold_start_m7: 0x04D0 7293 against 0x04EA × 0x03DC = 4407 × 2583), fuel a real port's
  wall film takes up; the plant has no wall film (only a cold-fuel loss), so it floods at λ 0.12-0.26
  and stalls. Hot starts (key or dyno) and dyno starts at 20 °C run.
- **IDM polarity.** ANTI times edge to edge, so either polarity passes; the ledger keeps the EDIS
  line resting high, as T4J1's ROM decides for the EDIS module.

## Still open

- The cold closed-throttle chain test at 0x9309 (Iscflg 0x015B = 1 and ECT below [0xC7CB] = 50) is
  not in the ledger's chain: the format has no equality guard, so the phase reads it as `other`.
- The charge word 0x03DC against the MAF air (above): its writer is 0x6F0D (from 0x03C8, stored at
  0x6ED7 after the filter 0x6DF5, and the filters 0x6DF1); which terms move it is not traced.
- The cold closed-throttle test and the format: chain guards are bit flags only (`when` / `unless`), so
  a guard on a byte value (Iscflg = 1) has no form yet.
- The plant: no wall film (cold starts), no turbocharger and no MAP output (code 352 above the
  underboost gates, no boost at WOT).
- Hardware (UNKNOWN by rule): what HSO 4, HSO 7, HSO 9, LSO 0, LSO 1, LSO 6 and BIDI 5 drive on the
  car; the MAP sensor part; the EGO input network.
