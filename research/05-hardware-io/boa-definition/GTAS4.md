# GTAS4 (1GAA): the BOA's strategy, ported from ANY1 by matching code

**Image:** `research/09-calibrations/GTAS4/roms/1GAA.bin` (56 KB 8061, key `v3-dc30578a665ed111`,
checksum table 0x37E0). **Ledger:** `research/09-calibrations/GTAS4/ledger.toml`. **Proof:**
`emulator/tests/ledger_gtas4.rs`. Every address below is 1GAA's unless it says ANY1's.
Labels: **FACT** = code, bytes or a cited run on 1GAA; **INFERENCE** = reasoned, reason given;
**UNKNOWN**; **PLACEHOLDER** = a stand-in value, labelled where it is used.

The runs are eec-bench scripts in [`runs/`](./runs/) (`*.jsonl`, the first line says what each is
for), each with its log beside it (`*.log`); `tools/run.sh IMAGE runs/NAME.jsonl` re-takes one.
Runs named EXPERIMENT poke the calibration or hold an input to isolate a cause; none is a test's
method or a fix.

## 1. Method: 1GAA is ANY1's code at moved addresses

1GAA was said to be about 92 % like ANY1 (`58665f2f`, the corpus's full EDIS-6 ledger, research
[`../edis-native/ANY1.md`](../edis-native/ANY1.md)). The port is by matching code, with the
session's own tools:

- **Walked listings** of both images from eec-bench's program database
  ([`tools/listing.py`](./tools/listing.py): every block of every function the database walks,
  through `functions`, `function` and `disassemble`). ANY1: 9826 instructions (the same count as
  ANY1.md §8); 1GAA: 10463.
- **Alignment** ([`tools/align2.py`](./tools/align2.py): difflib matching blocks of instruction
  shapes, each image's base registers from `program`): **9720 of 1GAA's 10463 walked instructions
  align with ANY1's, in order** (93 %); 5751 of them are byte for byte the same instruction text,
  the rest differ only in a moved jump target, RAM offset or lookup-routine address. A linear
  disassembly of both code areas (`eec-dis` 0x2000-0xBFFF) aligns 16864 of 17661 instructions,
  which maps the inline-argument KOEO scripts the walk does not reach in ANY1.
- **What does not align.** On 1GAA's side, one run of 690 instructions at 0x2820-0x3130 is the
  continuous self-test and the KOEO script, which 1GAA's walk reaches through a jump table
  (function 0x2820, origin `table`) and ANY1's walk does not reach at all (ANY1.md §9.3 calls it
  "the script the walked listing does not reach"); the linear alignment pairs it with ANY1's.
  Otherwise only short runs differ: 1GAA 0x3728-0x3765 (21), 0x4462-0x4475 (the IDM handler's
  entry, §4), 0x745C-0x747A, 0x9CC3-0x9CD9; ANY1 0x21FA-0x224D (18), 0x9D86-0x9E0F (45) and a few
  of 3-13. FACT (alignment files).
- **Each ledger entry** names the 1GAA code that reads it and the ANY1 address it aligns with;
  [`tools/port_map.py`](./tools/port_map.py) lists every addressed ANY1 entry with the address
  the aligned 1GAA code uses and both images' values, and
  [`tools/census_pair.py`](./tools/census_pair.py) pairs the two images' `census` rows by aligned
  call site (124 of the 149 rows of ANY1's bench census find 1GAA's). Every reference is 1GAA's bytes
  (`reverify`: 69 checks pass; `ledger_gtas4.rs`).

**Base registers** (FACT, `program`): R72-R7C = 0x0180, 0x0280, 0x0380, 0x0480, 0x0580, 0x0780,
as ANY1. Rf0 = C000, Rf2 = C2EC, Rf4 = C4C6, Rf6 = CBEA, as ANY1; Rf8 = CE4E, Rfa = D42E,
Rfc = D6DE, Rfe = D6F2, each 0x1E below ANY1's. R7E = Rfe + 0xFF = 0xD7F1 (0x256E).
So calibration below 0xCC00 sits at ANY1's address, the Rf6 area from about 0xCC00 is 2-4 lower,
and everything from Rf8 up is 0x1E lower. Registers are ANY1's (every register operand of the
aligned code maps to itself); in RAM, 0x0120-0x0177 hold several variables 1-4 bytes lower than
ANY1's (Putmr 0x013E, Tslpip 0x0144, Ctntmr 0x0150, Lugtmr 0x0151, the closed-throttle count
0x0152, the load-window timer 0x0159, Atmr3 0x015A, Dsdrpm 0x0172, Iscflg 0x0173), the rest at
ANY1's address. FACT (operand map of the alignment).

## 2. Calibration switches against ANY1 (FACT, bytes; each read by aligned code)

| Switch | 1GAA | ANY1.bin | Meaning |
|---|---|---|---|
| ignition type [0xD6F4] | 4 | 4 | SAW (EDIS) |
| PIPsC [0xD701] | 6 | 6 | six cylinders, 3 PIPs a revolution |
| gearbox [0xD700] | **2** | 0 | converter clutch and 3-4 shift solenoid driven and tested (§6) |
| EGR type [0xD494] | **1** | 2 | EGR on, pressure feedback (PFE) (§7) |
| brake input [0xCBED] | **1** | 0 | port 0x0930 bit 4 read into Rea.1 (§6) |
| driver switch [0xD4B0] | **1** | 0 | port 0x0930 bit 3 read into Re5.2, KOEO 576/577 (§6) |
| pump-monitor tests [0xD757] | **0** | 1 | the KOEO 542/543 and running checks of port 0x0930 bit 3 are off (§6) |
| CID [0xD6F7], knock [0xCEAA], BP sensor [0xC2FA], multi-spark [0xCE78] | 0 | 0 | off; Bp inferred at WOT |
| HEGOs [0xD702] | 2 | 2 | EGO1 on ad11, EGO2 on ad4 |
| thermactor and fan tests [0xD711], [0xCCA5], [0xCCAA] | 0 | 0 | none |
| VSS [0xC2EE] | 1 | 1 | on |

1GAA is therefore an **automatic** calibration with EGR, like ANY1's automatic members (KIP0,
LAG0, M3Y, RAT1) in its gearbox and unlike every ANY1 member in its EGR.

## 3. Ignition (FACT unless marked)

| Item | 1GAA | Evidence |
|---|---|---|
| selector | [0xD6F4] = 4, `[Rfe+2]`; decode 0x258B-0x25BB, SAW branch 0x5836 | aligned with ANY1 0x25E3-0x2613, 0x58CC (ANY1.md §1: 00-03 no SAW, 04 and up SAW) |
| PIPsC | [0xD701] = 6, 23 readers | aligned with ANY1's 0xD71F |
| SAW channel | HSO 5: the command table 0x4702 holds ANY1's bytes (0x55 set, 0xC5 clear), loaded at 0x58D7 | bytes; run eng_hot_start |
| SAW encoding | 1540 - 25.6 us per degree, 1284 us while cranking | ANY1's code (ANY1.md §3); run eng_hot_start: SAW 1085 us for the spark word 17.75 deg (1540 - 25.6 x 17.75 = 1085.6) |
| spark word | 0x0258, stored at 0x5818 before the clamp | ANY1 0x58AE |
| clamp | min signed byte [0xCE7A] = **-40 (-10 deg)**, max [0xCE7B] = 200 (50 deg), 0x581C-0x5833 | ANY1's min is 0 |

## 4. Pins ([signals])

The A/D scan table at **0x46C5** and the HSO command table at **0x4702** hold ANY1's bytes (ANY1's
0x4724 and 0x4762), so the pin map is ANY1's (ANY1.md §4, §8.2-§8.4): A/D 1 VCAL, 2 VPWR, 3 OCC,
4 EGO2, 6 MAF (converted alone, Vmaf = ad6 x 0x2800 / VCAL at 0x5C8D-0x5C95), 7 TP, 8 ECT, 9 ACT,
10 NDS, 11 EGO1, 12 the EGR feedback; HSI 0 PIP (0x5290), 1 KI (off), 2 BP (unused), 3 STI,
4 A/C, 5 VSS (0x48CB), 6 CID (off), 7 IDM (0x4462); HSO 1 TCC, 2 DOL, 4 KTS (off), 5 SAW, 6 and 7
the injector banks, 8 ISC (0x96CD), 9 STO (0x4A63-0x4A71), 10 the 1 ms timer; LSO 0 AM1, 2 EVR,
4 3-4 shift, 6 the WOT A/C cut-out and watchdog, 7 the pump (0x81DA-0x81EC); BIDI 1 purge
(0x4B18-0x4B30); port 0x092F bits 4 (AM2) and 5 (STO copy, 0x4B4F-0x4B58); port 0x0930 bits 1
(octane), 3 and 4 (§6). FACT for each by the aligned code; the role names carry ANY1's labels.
Curves: MAF 0xC02A (Rf0 + 0x2A at 0x20A2), thermistor 0xC2D8 (ANY1's and A9L's bytes), injector
offset 0xCB78 (call 0x67B9, x 0x0D06 at 0x67C9 into Pwoff 0x030E), ISC transfer 0xCCFA (inline call
0x9605 on the desired air 0x034A). 1GAA's ISC curve gives 20 % duty at zero air and 100 % at 5530
(1.35 lb/min on A9L's unit), ANY1's 0 and 9074.

**IDM** (FACT, code and runs). The handler 0x4462 adds two exits ANY1's lacks (Re2.2 set, or R4F
bits 0 and 3) and is otherwise ANY1's: at a rising edge it stores the time since the falling edge
(0x448C-0x4491), at the next falling edge it compares that low time with the width table
`[Rfe+0xAE]` = 0xD7A0 (0x44C1-0x44E4). The last entry, the KOEO heartbeat, is [0xD7AE] = **27 ticks
(65 us)** with tolerance [0xD7B4] = 25 (ANY1: 54 and 53); a match sets R2B.0 (0x44F2), which KOEO
tests for 226 (0x38F4). So 1GAA times the **low** part of each pulse: the IDM line rests high and
pulses low, as T4J1's ROM shows for the EDIS module. Runs: koeo_bench (the EDIS key-on pulse, 64 us
low every 262 ms) passes 226; koeo_idm_pulse_high (the same pulse high, the line resting low; a
scratch copy of the ledger) posts it. A 7.7 kHz square wave (65 us half period) trips the
watchdog (355 resets in 5 s): the pulse train is the only bench form that fits. Hence
`[plant.ignition] idm_inverted = true` and the bench's `koeo_idm_low_states` 320, as T4J1's and
ANTI's. Whether ANY1 times the low part too is not in question here (its 2 kHz square wave is
symmetrical).

## 5. Fuel, injectors and limits

| Item | 1GAA | Evidence | Label |
|---|---|---|---|
| injection | bank fire: HSO 6 and 7 each once per revolution, back to back (25 Hz each at 1500 rpm) | run pw_1500 | FACT; three cylinders each INFERENCE |
| pulse | (2 x 0x035C + 0x030E) x 2.4 us | run pw_1500: 9547-9562 us against 9634 from the words read 0.1-0.2 s earlier | FACT (within 1 %) |
| banks and EGOs | HSO 6 is EGO1's bank (ad11), HSO 7 EGO2's (ad4) | run ego_pairing: EGO1 at 896 counts takes Lambse1 from 40960 to 32244 and 0x035C from 241 to 314; Lambse2 and 0x035E stay | FACT |
| EGO polarity | lean above 855 counts (`cmpw R14,d5c0` at 0x66A3, 0x66C6) | run ego_pairing (enriches on a high count) | FACT |
| low slope | [0xC54E] = 14009 (24.05 lb/h) | copied to 0x0314 (0x20BA, 0x7096-0x70A3), divisor at 0x79AC; probe inj_probe_slopes: halved, 0x035C 785 to 1045 | FACT; unit A9L's through ANY1 |
| high slope | [0xC54C] = 11534 (19.80 lb/h) | 0x0312 (0x20C3, 0x70A7-0x70B4), divisor at 0x79BA; halved, 0x035C 785 to 1314 | FACT; unit as above |
| split | at 1500 rpm and 10 % throttle, 260 counts on the low slope and 525-529 on the high | the two halving probes | calc |
| breakpoint | fn 0xCB58 of Vbat x 16: 13422 at 10 V and above (ANY1 17282 at 14 V) | inline call 0x799C; ANY1.md §11.1's rule | FACT (code); the mg unit INFERENCE |
| Load divisor | [0xC4D2] = 5541: 5541 x 0.0882816 x 6 = **2935.0 cm3**, the BOA's displacement exactly | 0x6DAF-0x6DC1; probe engdisp_probe: halved, Load 14983 to 29973 with Maf unchanged | FACT (code, probe); the cm3 scale INFERENCE (ANY1.md §11.2) |
| stoichiometry | the immediate 0x117C (14.64) at 0x7A2B | ANY1 0x7ABF (ANY1.md §11.13) | FACT |
| PIP floor | [0xC026] = 1225 ticks (6803 rpm) | 0x6D30-0x6D45, drop at 0x52D7-0x52E4 | FACT |
| half fuel | [0xC316] = 1344 (6200 rpm), hysteresis [0xC318] = 0 | run rev_6250: R2F = 0x05, HSO 6 only | FACT |
| fuel cut | [0xC314] = 1322 (6304 rpm) | run rev_6400: R2F = 0x09, no injection; rev_6100: both banks | FACT |
| speed limiter | [0xD440-0xD443] = 255: never acts | 0x6E79-0x6EC7 | FACT |
| cranking | entry below [0xD44E] = 400 (100 rpm), exit above [0xD44C] = 1600 (400 rpm) with Ectcnt 8 and [0xD446] = 2 PIPs; underspeed below [0xD448] = 1800 (450 rpm), clear above 1800 + [0xD44A] 600 (600 rpm) | run crank_thresholds: Re2 0xA4 to 380 rpm, cranking clear at 420 (0x6C), underspeed still set at 590, clear at 620 (0x69) and at 500, set again at 440 | FACT |

## 6. Gearbox and driver switches

- **Automatic** (FACT, bytes and runs): [0xD700] = 2 (`cmpb` with 2 at 0x3A03 and 0x3A4D in the OCC
  script, ANY1 0x3A70 and 0x3AB5). The converter clutch on HSO 1 (0x4AF6-0x4B0F) and the 3-4 shift
  solenoid on LSO 4 (0x9A7D-0x9AD5) are driven and their OCC tests run: run koeo_sti_only posts
  629 and 566 without the OCC model. That it is an A4LD-class box (1-2-3 hydraulic) is INFERENCE,
  as for ANY1's automatic members (ANY1.md §8.5). The stub's "manual and automatic" note is
  answered for this image: automatic.
- **Brake** (FACT code, INFERENCE name): [0xCBED] = 1, so port 0x0930 bit 4 sets Rea.1 (0x674B-0x6754),
  A9L's Biflg code. KOER's brake step passes with the routine's brake (run koer_engine, `switches`).
- **The port 0x0930 bit 3 switch** (FACT code and runs; role INFERENCE): in ANY1 this bit is the
  fuel-pump monitor. In 1GAA [0xD757] = 0 turns off both of its pump-monitor uses (the running
  check at 0x26F1 and the KOEO 542/543 step at 0x3972 each start `djnz` on that byte and skip on 0),
  and [0xD4B0] = 1 copies the debounced bit Rc7.5 into **Re5.2** (0x673B-0x6745; ANY1's 0 skips
  it). Re5.2 overrides the converter clutch (0x97E4, 0x9825) and the 3-4 shift below RPM x 4
  [0xD71C] (0x9A7D-0x9A84). KOEO step 0x3B0B (run only with [0xD4B0] non-zero) posts **577** when
  the switch is closed at the step's start (run koeo_bench_sw_closed); otherwise it sends a prompt,
  one slow pulse on STO (the call to 0x2439 at 0x3B18; at 9.96 s in run koeo_bench, absent in
  koeo_bench_sw_closed), and waits, and posts **576** when the switch has not closed by the end of
  its wait (run koeo_bench). Closed for 1 s after the prompt, KOEO passes (run koeo_bench_kd).
  INFERENCE: a switch of the driver's on the gearbox's behalf (a kickdown switch fits: it forces
  the 3-4 shift and the clutch, and the self-test asks for it); which switch it is is UNKNOWN, and
  576/577 have no description in the corpus (`research/06-diagnostics/code-descriptions.md`
  section 9). The ledger names the signal `trans_sw`. Since traced further: the kickdown switch
  ([GEARBOX.md](./GEARBOX.md) section 4; codes 576 and 577 are the kick-down switch's in the
  EEC-IV three-digit list, with a CONFLICT on which is which).

## 7. EGR: pressure feedback (PFE)

- [0xD494] = 1: Set_EGRFlags (0x2573-0x2588, ANY1 0x25CB-0x25E0, A9L's) sets Re6.6, the PFE
  branch. FACT.
- KOEO (FACT, code and runs): with Re6.6 the step at 0x3897 calls 0x3F95 with the input 0x0114
  (ad12) and the windows [0xD876] = 37760 (590 counts) to [0xD878] = 46080 (720): 327 at or below
  [0xD872] (40 counts), 335 between, 337 at or above [0xD874] (985). Run koeo_sti_only posts 335
  at 512 counts; run koeo_bench passes at 655.
- Running (FACT, code and runs): 0x31AD calls 0x3F95 on the PFE word **0x01E2**, a first-order
  filter of [0x0114] (0x36EE called from 0x3172; run pfe_word_writer: the writer at 0x3700), with
  the window [0xD87E] = 605 to [0xD880] = 900 counts: 326 below it, 336 above. With the plant's
  sonic-EVP model on the channel (96 counts at a closed valve) 1GAA stored 326 4.1 s after a hot
  start (run pfe_326_writer, the store at 0x3697 called from 0x31DC).
- KOER (FACT, code): the EGR step at 0x3F63-0x3F70 passes when the PFE word falls more than
  [0xD882] = 6400 (100 counts) below its value at the step's start (0x0218): the pressure the
  sensor sees falls as the valve opens.
- So the channel is a PFE sensor, not an EVP one. The ledger names it `pfe` (not the plant's `evp`
  model) and drives it with `[plant.inputs] follows`: 655 counts with the regulator off,
  falling linearly to 400 at full duty. FACT for the windows and the direction; **PLACEHOLDER** for
  655 (the middle of the KOEO window, inside the running one: no BOA PFE figure was found) and 400
  (the plant has no EGR flow). With it no code is stored at idle (run eng_hot_start) and KOER
  passes (run koer_engine: 332, insufficient EGR flow, with a rising law; 111 with the falling one).
  The plant's EGR does not change combustion, so the EGR spark adder 0xD170 is live in the module
  but its effect on the engine is not modelled.

## 8. Self-test

- **CM table** 0x22C2: ANY1's 75 BCD codes in ANY1's order (read at 0x2635, bits at
  0x3682-0x3697 into 0x0724 + n/8). FACT (bytes).
- **Fast-block digit order** second, third, first: the digit sender 0x24B4 (0x24B7-0x24C2) is
  ANY1's 0x250C-0x251A. FACT (run koeo_sti_only: the fast block read in this order is the slow
  block's 159, 121, 335).
- **KOEO with STI only** (run koeo_sti_only): 159, 121, 335, 522, 539, 226, 565, 556, 558, 629, 566,
  576, separator, 512. ANY1.bin sends 159, 121, 522, 539, 226, 565, 556 (ANY1.md §9.4); 1GAA adds
  the PFE window (335), EVR (558, which ANY1's bench passed with no step), the gearbox outputs (629,
  566) and the switch (576).
- **The KOEO bench** (run koeo_bench): STI grounded, A/C (HSI 4) held low, MAF 16 counts (below
  [0xD858] = 2560, 40 counts, at 0x3837; ANY1's limit is 20), TP 176, NDS 256, PFE 655, the EDIS
  key-on IDM pulse (§4), OCC (256 counts plus 48 per output on; the change limits [0xD8C2] =
  [0xD8C6] = 2304, 36 counts) on the pump, purge, EVR, converter clutch and 3-4 shift, and the
  KAM kept over a key cycle (without it 512). No pump-monitor mirror: 1GAA's monitor tests are off.
  KOEO then sends 576 alone; with the switch worked at the prompt it passes, 111, 111.
- **Under the engine plant** the built-in `koeo` routine stops early: its `codes-sent` signal is
  "a fast block with codes, then a slow block", and the key cycle's blip (a fast "10") followed
  by the switch step's prompt (a slow pulse) satisfies it before the codes come (run koeo_engine,
  7.4 s). The routine's rule, not the module; noted, not changed.
- **KOER** on the BOA (run koer_engine): the engine ID, then 111 with the built-in routine (brake,
  goose) and the PFE law of §7.

## 9. Key cycle and KAM

The reset clears 0x0024-0x06FF (0x2039-0x2046, ANY1's bytes); KAM is 0x0700-0x07FF (Bp 0x070F, the
CM bits 0x0724-0x072D). With a key cycle that keeps it, KOEO sends no 512 (run koeo_bench); without
it, 512 (run koeo_sti_only). Bp is reset to [0xCCC2] = 239 on a KAM fault (0x47A7). FACT.

## 10. Dashboard

ANY1's readings at 1GAA's addresses: Ra6 RPM x 4, Re2.7/Re2.2, R2E.6 (never set on the EDIS PIP),
Rab/Rac, Vbat 0x0366, Bp 0x070F, Maf 0x0338, the spark word 0x0258, the bank-1 pulse
(2 x 0x035C + 0x030E), Lambse1 0x0360, the open-loop flag R98.2 (inverted, with the chain), Load
0x0344, Lugtmr 0x0151, Dsdrpm 0x0172. Run eng_hot_start: 720 rpm, ECT 196 deg F with the plant's
coolant at 90.7 deg C, Vbat 14.25 V (plant 14.2), spark 18 deg (the EDIS fired 17.8), closed loop,
Load 0.153, Lugtmr 2. `ledger_gtas4.rs` checks each against the plant.

## 11. Phase and the closed-loop chain

ANY1's chain at 0x7289-0x72EC, aligned instruction by instruction with ANY1's 0x7323-0x7386
(every test pairs, same instruction, moved operands). 1GAA's values: CThigh
85 (170 deg F), CTlow 28 (56 deg F), timers [0xC4EC] = [20, 45, 0, 180, 60] s, Pipnum 60, the load
windows' limits 4, 4 and 4 (1/8 s) with the windows themselves effectively closed (fn 0xC770 flat
at Perload 0.98, fn 0xC78C at 1.0, fn 0xC7A8 at 0), hysteresis 66, warm ECT 90 (180 deg F) for 30 s,
low-load minimum speed 40 and closed-throttle time 200. The counter test Re1.5 is off ([0xD6E2] =
0) and the high-speed flag Rdd.7 cannot set ([0xC56C] = [0xC56D] = 255).

**One more chain item than ANY1's.** At 0x72D7-0x72E0 the loop opens while 0x0275 (A9L's Mfamul,
ramped at 0x71F4-0x7217 while Rec.0 is set) is non-zero and the lookup of table 0xCA48 made at
0x727E-0x7286 is non-zero. ANY1 leaves the test out because its table is all zero; 1GAA's 0xCA48
holds 127 in all 80 cells, so its lookup is never zero and the test is `0x0275 = 0` alone, a chain
item on stored values (FACT, bytes and code).

**After-start.** Row 7 of the startup table 0xC908 is all zero, reached at Atmr1 110 s by fn 0xC1F4,
so 1GAA has an after-start phase (ANY1.bin has none, ANY1.md §11.6). `ledger_gtas4.rs`: PowerUp,
Prime, KeyOn, Crank, AfterStart, ClosedLoop after a hot key start.

## 12. Definition

| Entry | 1GAA | Proof |
|---|---|---|
| spark tables | 0xD080 base, 0xD0D0 load management (sea level), 0xD120 (altitude), 0xD170 EGR adder: 8 x 10, one call site 0x8C8A-0x8C99, 80 bytes apart | `lookups`: each read with 10 columns; probe spark_probe_d0d0: every cell of 0xD0D0 +4 counts moves the spark word +2.0 deg (0.5 deg a count) with Lugtmr 2 and the barometer factor 0x02FB 128 |
| blend | base + (LOM - base) x Lugtmr / [0xCE69] = 2; fn 0xCF5A (lug load) is 0, so the base table is out of use once the engine runs | code 0x8BD3-0x8BEB, 0xA150-0xA17D |
| open-loop lambda 0xC958 | 8 x 10, rows Perload, columns ECT; fn 0xC7F4 64 everywhere | probe fuel_probe_c958: +8 counts, Lambse1 +2048 (1/128 lambda a count) in open loop |
| startup enrichment 0xC908 | 8 x 10, rows Atmr1, columns ECT; subtracted at 0x73F2 | probe fuel_probe_c908: +8, Lambse1 -2048 |
| transient fuel 0xCAE8, 0xCA98 | 8 x 10, rows Load, columns ECT | `lookups`: column 7.4375 at the moment the open-loop table's ECT column is 7.4375. The `axis` tool names fn 0xC238 (RPM) for 0xCAE8's column, which gives 6.0 at 2500 rpm: its pick from the RAM position is wrong here, and the code (inline fn 0xC22C at 0x7F50, ANY1 0x7FF3) decides |
| injector slope trim 0xC6F2 | 5 x 5, rows AM, columns Atmr3 | code 0x7088 |
| axes | RPM [700, 900, 1200, 1500, 1900, 2200, 2500, 4000, 5000, 5500]; Load and Perload [0.2, 0.3, 0.4, 0.5, 0.625, 0.75, 0.875, 1.0]; ECT [-30 ... 240] deg F in 30s; Atmr1 [0, 3, 8, 14, 25, 53.3, 81.7, 110] s; AM [0, 2048, 3072, 4096, 8192]; Atmr3 [10, 15, 20, 40, 60] | from the normalisers' bytes; `axis` on 0xD0D0 gives the RPM and Load axes to 1e-3 (run axes) |

## 13. The engine plant: the BOA engine and the Scorpio

- **Engine file** `emulator/definitions/engines/ford-cosworth-boa-2.9-24v.toml`: it had no
  `[plant]` figures for the injectors, thermostat, throttle counts, stoichiometry, model ceiling or
  cam phase, so the engine plant could not run it. Added from 1GAA where the ROM holds them
  (injectors: the low slope 14009 = 3.030 g/s, the high 11534 = 2.495 g/s on A9L's 2^-21 lb/s,
  the breakpoint 3.788 mg scaled from ANY1's by the two breakpoint curves) and as the other engine
  files' stand-ins elsewhere (thermostat 89/100 deg C, TP 176/900, max 7000 rpm, cid 20 deg), each
  labelled. The displacement 2.935 L is the file's own; 1GAA's Load divisor gives 2935.0 cm3 (§5).
- **ISC transfer for the plant** (`[plant] isc_flow`): the module's curve as shares of the engine
  file's valve (2.38 lb/min, a PLACEHOLDER): 100 % duty passes 0.567 of it, 1GAA's own
  1.35 lb/min.
- **Vehicle**: `ford-scorpio-24v-auto-1991` (the 1991-94 Scorpio / Granada 24V with the A4LD,
  `definitions/transmissions/a4ld.toml`) since the gearbox work ([GEARBOX.md](./GEARBOX.md)); it
  replaced the stand-in `ford-scorpio-24v-mt75-1995` (the 1995-98 body converted to an MT-75
  manual), which stays as the manual sibling for the module in a manual car. The solenoid roles
  (`tcc`, `ss34`) are the transmission file's; `[plant.transmission] connector` names them.
- **Runs on the BOA** (run eng_hot_start, `ledger_gtas4.rs`): a hot start catches on the first
  crank, after-start in open loop (lambda 0.88), then closed loop with lambda within 1 % of 1 at
  720 rpm (Dsdrpm 45: Nubase [0xCC58] = 91 in rpm / 8, halved), the idle valve at 35 %, no
  stored code. MAP reads 21 kPa at that idle: the plant's breathing on the file's placeholder
  idle valve and leak, not traced here.
- **Hardware file** `emulator/definitions/hardware/scorpio-cosworth-boa-ema100-1991.toml`: what the
  modules answer is written in, each INFERENCE for the car with the module's FACT as its source:
  injection bank fire on two channels of three (was "sequential", from BOB), two HEGOs, no knock
  sensor, an idle-air bypass valve on a 160 Hz duty, and EGR fitted (was "not fitted", from a page
  saying EGR came with BOB: both BOA modules run PFE EGR, CONFLICT resolved for the modules).
- **Build file** `emulator/definitions/builds/t4j1-on-boa.toml` (T4J1 as the BOA's stand-in "until
  the 1GAA dump exists") is left as it is: the BOA now has its own strategies' ledgers, so the
  stand-in is not needed; whether to drop it is the owner's call.

## 14. ANY1-vs-BOA.md against the image

[`../edis-native/ANY1-vs-BOA.md`](../edis-native/ANY1-vs-BOA.md) was written before any BOA image
existed. Its rows, now answered by 1GAA (and BABY, BABY.md):

| Axis | ANY1-vs-BOA.md said | 1GAA shows | Label |
|---|---|---|---|
| module and CPU | 8061 INFERENCE, size UNKNOWN | 8061, one 56 KB bank, checksum 0x2000-0xDFFE at 0x37E0 | FACT |
| strategy family | UNKNOWN (ANY1's or the European ANTI/VET1 layout) | ANY1's: 93 % of the walked code aligns in order (§1) | FACT |
| cylinders and PIPs | six, EDIS-6 | PIPsC 6, 3 PIPs a revolution | FACT |
| ignition selection, SAW | selector UNKNOWN; SAW encoding INFERENCE | ANY1's type byte (>= 4), SAW on HSO 5, ANY1's encoding | FACT |
| IDM | UNKNOWN | ANY1's handler and table; the KOEO heartbeat 27 ticks (65 us, ANY1 130 us), timed on the low part; the diagnostic gates off | FACT |
| air metering, barometer | MAF INFERENCE; BP UNKNOWN | MAF on ad6 (its own curve); Bp inferred at WOT | FACT |
| injection | UNKNOWN; CONFLICT between ANY1 (bank fire) and CZAW0/T4J1 (sequential) | bank fire, two channels once per revolution, as ANY1: the CONFLICT goes to ANY1, and the hardware file's "sequential" (INFERENCE from BOB) does not hold for BOA's EEC-IV | FACT |
| gearbox | automatic only (WP-V6) | automatic: ANY1's automatic members' switch value and outputs | FACT (code); A4LD INFERENCE |
| exhaust oxygen | UNKNOWN | two HEGOs, ANY1's channels | FACT |
| EGR | "EGR likely" (one forum post) | on, with pressure feedback (§7) | FACT |
| thermactor | UNKNOWN | no test, as ANY1 | FACT |
| self-test | 2- or 3-digit UNKNOWN | ANY1's 3-digit codes, CM table and fast-block order | FACT |
| PATS | none (field report) | no PATS code identified | INFERENCE |

## 15. Open items

- UNKNOWN: which driver switch port 0x0930 bit 3 is (§6), and the words of codes 576 and 577.
- PLACEHOLDER: the PFE rest level and its fall (§7); the BOA engine file's thermostat, TP counts,
  model ceiling and cam phase (§13); the MAF's resting output (16 counts, below 1GAA's 40-count
  KOEO limit).
- INFERENCE carried from ANY1 (each labelled in the ledger): the A9L units of the MAF, Bp, Load,
  injector slopes and ISC X axis; the names of Chkair, Hspflg, Ldflg, Putmr, Atmr2, Iscflg, Fmem,
  Warm_up, Kam_error, Vpiptm, TKYON2, Mfamul; the tables' names where ANY1 had them INFERENCE.
- Wired since: the automatic gearbox in the plant (§13, [GEARBOX.md](./GEARBOX.md)); the driver
  switch is the kickdown switch (GEARBOX.md section 4). The routine signal `codes-sent` no longer
  takes the key cycle's lone separator and the prompt for the codes (2026-12-01), and the declared
  prompt is answered by the built-in `koeo` routine (§16.5): it passes on the car and the bench.
- Not traced: the KOER EGR step's duty. The DCL link is traced and declared since (fragments/p7-dcl.notes.md).

## 16. Wire faults, stored codes and the lamp (2026-12-01)

The definition-of-done work (`emulator/docs/agent-tools.md` section 6): the analogue inputs wired
for the faults framework, the stored codes declared, the lamp traced. Runs in
[`runs/faults/`](./runs/faults/) (BABY's the same scripts under `runs/faults/baby/`, the same
results); every raw-count hold in them is an EXPERIMENT to find a code, not a test's method.

### 16.1 The codes each input's range test sets (FACT, runs)

KOEO on the bench with the channel held at 0 and 1023 counts from the key cycle
(`koeo_<input>_<counts>`), and 60 s running warm with the channel held, then KOEO, whose fast
block carries the continuous codes after the separator (`run_<input>_<counts>`):

| Input | 0 counts | 1023 counts | Running (continuous) |
|---|---|---|---|
| ECT (ad8) | 117 | 118 | 117 / 118 |
| ACT (ad9) | 112 | 113 | 112 / 113 |
| TP (ad7) | 122 | 123 | 122 / 123 |
| MAF (ad6) | none (KOEO wants it low) | 158 | 157 / 158 |
| PFE (ad12) | 327 | 337 | 326 and 327 / 337 |
| NDS (ad10) | none (neutral) | 522 (drive) | none / none: 522 is a KOEO test |
| EGO1 (ad11), EGO2 (ad4) | none | none | none in 60 s at idle or 180 s at 2500 rpm on the dyno (`cruise_ego*`) |
| VPWR (ad2) | 513 | none | not run |
| VCAL (ad1) | none | none | not run |
| OCC (ad3) | the five output circuits' codes | the same | not run |

### 16.2 The wiring in the ledger

Each external input carries `class`, `open`, `short_ground`, `short_vref` and `expect`
(`faults.md` sections 1.1 and 2.3; `tools/wire_signals.py`): ECT and ACT thermistors (pulled up to
VREF: open reads full scale); TP ratiometric and PFE ratiometric (INFERENCE: three-wire on VREF);
MAF absolute; NDS the new class `switch` (GEARBOX.md section 10: an open line reads drive). The
open level of a non-thermistor input is INFERENCE, low: Ford's strategy book gives the MAF's open
circuit as its below-minimum code (two-digit 66). EGO1/EGO2: class absolute; the input stage
inverts (1GAA reads lean above 855 counts and enriches on a high count, §5), so a short to signal
return reads high and a short to VREF low (INFERENCE); their open level is UNKNOWN and they have no
`expect`, since no code was found (§16.1): **blocker**, the oxygen-sensor monitor that would post
172/173/176/177 (all in the CM table) is not traced. VCAL, VPWR and OCC are inside the module (the
2.5 V reference, the battery feed's divider, the output-circuit check): no harness wire of their
own to fault, so they carry no wiring. Every wire fault with an `expect` sets its code, through the
faults layer and the routine step `expect fault-codes`
(`emulator/bench/tests/boa_complete.rs`, `each_wire_fault_sets_its_code`).

### 16.3 Stored codes (capability `obd`)

The CM bits are entry n of the code table 0x22C2 at bit n % 8 of 0x0724 + n / 8 (FACT, run
`faults/stored_bits`: 118 and 157, entries 3 and 12, set 0x0724 bit 3 and 0x0725 bit 4, written by
`stb R1b,[R18+724]` at 0x3697): `[self_test] stored_layout = "bits"`.

### 16.4 The lamp (blocker: the harness decides)

R47.7, the self-test output bit, is copied to HSO 9 (0x4A63-0x4A71) and to port 0x092F bit 5
(0x4B4F-0x4B58), both in the same 1 ms interrupt routine (0x4910), so the two sinks switch together.
Running with a continuous fault the bit is held on (run `faults/mil_running_ect_open`: R47 0x09
before, 0x89 two seconds after the ECT went open, a `level` block on STO): a lamp's behaviour.
Which of the two pins drives the dashboard lamp and which the self-test connector is decided by the
module's board and the car's harness, not by the code, and the emulator records no port writes to
decode from (`self_test.sto` on a `port_out` pin is refused), so `self_test.mil` is not declared.
The signal `sto` keeps the alias `mil`.

### 16.5 KOEO on the car

With the routine fix (`codes-sent` needs a fast block holding a code), KOEO under the engine plant
runs to the codes: 576 with nobody at the pedal, a pass with the pedal floored at the prompt (run
`gearbox/koeo_engine_kickdown`). The ledger now declares the prompt (`[self_test] prompt`: a slow
one-pulse block, answered by the kickdown control for 1.5 s), and the built-in `koeo` routine's
`answer prompts` step works the declared control as a technician would: the built-in `koeo` passes
(111) on the car and on the bench, `koer` passes on the car (`emulator/tests/boa_selftest.rs`;
`boa_trans.rs`, `koeo_on_the_car_passes_with_the_kickdown_worked_at_the_prompt`).

The complete definition (every lookup, scalar and flag, the DCL link, the pins) is
[COMPLETE.md](./COMPLETE.md).
