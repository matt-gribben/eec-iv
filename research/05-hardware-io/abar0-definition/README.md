# ABAR0 (EXIT) definition: Scorpio Cosworth 2.9 24V (BOB), EEC-V, automatic

Research note for `research/09-calibrations/ABAR0/ledger.toml`. Image: `research/09-calibrations/ABAR0/roms/EXIT.bin`
(112 KB, file slots bank 1 then bank 8, key v4-7e0aa9cc7544d2ae, VID `ABAR0G6.HEX` / `95GBHC` at 1:FF06,
"Copyright Ford Motor Co. 1994" at 1:FF63). Labels: FACT (a ROM byte, a trace or a run says it), INFERENCE (reasoned,
with its reasons), UNKNOWN. Addresses are `bank:addr`; RAM below 0x2000 is unbanked. Runs are the `probes/*.jsonl`
scripts (eec-bench `--script`, run from `probes/`; a session is deterministic, so running a script again gives its `.out`, which is not kept).

Word-direct rule (Hx-W, the emulator default `odd_bank`): a word access to an odd register n is RAM 0x100 + (n - 1),
so `Rd` as a word is 0x010C, `R9b` 0x019A, `Rb7` 0x01B6 and so on.

## 1. Layout and lineage

- FACT: two banks. Bank 8 is the boot bank (8:2000 `di; sjmp 2336`); its interrupt cells are `rombank 1; jump`
  trampolines to bank-1 handlers (8:2073-8:20A9), as CCAQA, CDAN4 and FTE1 (v2-groundwork README §a). Live handlers:
  HSO0-7 1:78CE-1:78F7, INT (p17) 8:20A5 -> 1:6E47 gated by Re0 bit 5, HSI0 (p18) 1:610F, the software timer (p30)
  1:61B2. Data bank 1 (`program`, p0-info).
- FACT: the background task list is the word table 1:608E (8:2336-8:235F, R5e an index up to 0x6E).
- FACT: base registers set at 8:22A9-8:22DF: R82 0x0280, R84 0x0380, R86 0x0480, R88 0x0680, R8a 0x0880,
  R8c 0x0980, R8e 0x0A80, R90 0x1080, R92 0x1180, R94 0x1280, R96 0x1380, R98 0x1480, R9a 0x1580, R9c 0x1680.
  Calibration bases (8:2060, bank 1): Rf0 0x2060, Rf2 0x2288, Rf4 0x24A0, Rf6 0x30C6, Rf8 0x35BC, Rfa 0x3B1E,
  Rfc 0x3F70, Rfe 0x55CE.
- FACT: lookup routines (`program`): byte curves 8:27AE/27B4/27B9/27BE, word curves 8:2811/2817/281C/2821, tables
  8:2901/2906/2913/2918 (and 8:514B). The curve stubs take four inline bytes (curve word: bits 15-13 pick Rf0 + 2n,
  bits 12-0 the offset; then the input's address), as RUTH's.
- INFERENCE (strong): EXIT is CDAN-lineage code with an EEC-IV style board: the cylinder count, bank bytes and
  firing table sit where FTE1's do (1:2E3F / 1:2E47 against FTE1's 1:2E5D / 1:2E65), its trouble records and code
  table work as FTE1's (§9), its PATS state machine is RUTH's and CDAN4's (§8); but its sensors are read on the
  8065's own A/D channels with a VCAL reference and its MAF scaling is A9L's (§4, §5).

## 2. Crystal

- FACT: with the emulator's default 5 MHz state rate and 3 PIP edges a revolution at 1000 rpm, the words 0x010C,
  0x0276, 0x0278 and 0x115A read 4800; at 6 MHz they read 4000 (runs p3-rpm, p4-rpmw). The rpm word is written at
  8:4218 (`stw R46,Rd`, 0x010C) from a division of the HSI0 period (8:41BE-8:4211).
- INFERENCE (strong): 18 MHz (states_per_second 6,000,000): the rpm word then reads rpm x 4, the convention of every
  EEC-V strategy traced (RUTH, FTE1), and the HSO tick is 32 states (5.33 us), which the injector offset arithmetic
  (§6) and the DCO periods assume.

## 3. Crank, cam, spark

- FACT: HSI mask 0xFD (8:22E6-8:22E9; only HSI1 off), edge mode 0x20 (8:22E9: HSI5 rising only).
- FACT: the HSI handler 1:6116 dispatches on the changed pins (R7d = (old ^ new) & mask): HSI6 -> 1:656A,
  HSI0 -> 1:67E9, HSI7 -> 1:662B, HSI2 -> 1:6B1C or 1:6B28 (by 1:30CD and 1:22B8), HSI5 rising -> time stamps
  0x1306/0x1304, HSI3 -> 1:65B3.
- FACT: HSI0 (1:67E9): on the rising edge it starts A/D 6 (`ldb R4,6`), keeps the edge time, counts the PIP index
  Ra7 by 0x20 against [Rfa+4], and runs the MAF sample (1:6F59), fuel and spark (1:6969-1:6976); on the falling
  edge it measures the PIP duty ((high time << 6) / period - 0x80, 1:69AD-1:69C2) for the signature-PIP route.
- FACT: [Rf6+29] = 1:30EF = 06: the cylinder count (the HSI0 handler 1:6A22, the CID handler 1:6573, 8:2DC1).
  Firing order 1:2E47 = 01 04 02 05 03 06 (07 08 pad); bank bytes 1:2E3F = 00 00 00 02 02 02 00 00.
- FACT: HSI6 (1:656A): with 1:30D1 = 01 it re-phases Ra7 on the CID's rising edge only; with 00 both edges act (the
  low level sets the PIP counter to half a cycle) (corrected 2026-12-01, trace/p14.md; the earlier reading, a
  signature-PIP mode, was wrong). INFERENCE: CID from the cam sensor, as RUTH's and FTE1's.
- FACT: HSI7 (1:662B): times each pulse and sorts its width against limits at Rfe + 0x1E2 (an IDM-type monitor).
- FACT: the spark output is HSO8, set 0x28 in slot 0x11 and clear 0x08 in slot 0x13 (1:6D5B-1:6E06), RUTH's slots;
  the run e1-start shows the SAW pulses and the plant's EDIS-6 accepting them (`los` false, `synced` true).

## 4. Analogue inputs

- FACT: the background A/D list 1:59C4, three bytes a channel (channel, RAM word), FF end, walked at 8:26F6:
  0 -> 0x019C, 1 -> 0x01B6, 2 -> 0x01B2, 3 -> 0x019E, 4 -> 0x0398, 7 -> 0x01B8, 8 -> 0x01BC, 9 -> 0x01BA,
  10 -> 0x01C0, 11 -> 0x0390, 12 -> 0x01BE, 14 -> 0x0394, 15 -> 0x039C. Channel 6 is converted on each PIP into
  0x019A (§3). Channels 5 and 13 are not converted. The words are the 10-bit result left-justified (x 64).
- FACT: A/D 1 (0x01B6) divides the MAF (1:6F9A), the supply (8:2F5B) and the HEGO readings (8:5223): the module's
  reference, VCAL.
- FACT: A/D 2 (0x01B2) is the supply: (0x2800 << 16 / VCAL) x 1:30D2 = 0xB32C (8:2F4D-8:2F7D), x the word, into the
  byte 0x1144 after a filter (8:2F9D). With VCAL at 512 counts the byte is counts x 0.4374, volts x 16 at
  0.02734 V a count (INFERENCE: A9L's 0.02737).
- FACT: A/D 3 (0x019E) is copied each pass into 0x01A0 and 0x01A2 and taken over VCAL (8:2D45-8:2D86, the
  quotient clamped 0x79-0x86); A/D 0 is read with it into 0x0196. Corrected 2026-12-01 (r-transmission.md section
  8): A/D 3 is the EPC solenoid's monitor (0x01A0 into 0x1256, read only by the EPC test 1:9629), not the
  throttle; the throttle is A/D 7 (the J1979 PID 11 byte 0x043C, run t9-tp); A/D 0 is the oil temperature.
- FACT: A/D 8 (0x01BC) and A/D 9 (0x01BA) go through the word curve Rf0 + 0xB0 = 1:2110 (inline `B0 00` after
  8:281C at 8:318D and 8:3014), asr 3, into 0x142E and 0x1428. Out of range, A/D 8 sets the records 0x0906 / 0x0908
  (P0117 / P0118, 8:31DE) and A/D 9 0x0902 / 0x0904 (P0112 / P0113, 8:303F, 8:305C): ECT on 8, ACT on 9.
  The curve's Y / 8 runs -40 to 302 (°F, INFERENCE).
- FACT: A/D 11, 14, 4 and 15 (0x0390, 0x0394, 0x0398, 0x039C) are taken over VCAL by the loop 8:5158 (count
  2 x 1:30F0 = 4) into 0x0392, 0x0396, 0x039A, 0x039E (8:5219: x 0x0A00 / VCAL, clamp 0x1400). §7.
- FACT: A/D 7 (0x01B8) feeds the DUCE channel 7 directly: 0x136C = 0x8000 - (0.4 x word + 0x0CCC) (8:2D93-8:2DB2);
  it is the throttle (r-transmission.md section 8); what DCO7 drives is UNKNOWN. A/D 10 (0x01C0, read at 8:3595, 8:36DA) and A/D 12 (0x01BE, 8:60C5): roles UNKNOWN.

## 5. MAF

- FACT: Vmaf = A/D 6 x 0x2800 / VCAL (1:6F93-1:6F9A); the pair list 1:208C (30 word pairs, 0x78 bytes, the boot
  pointer Rf0 + 0x2C at 8:2303) is walked by the HSI0 path itself (1:6FA6-1:6FE7) into 0x114A, then x the PIP period
  >> 9 into the air per event.
- FACT: the OBD MAF word is 0x114A x 45360 / 11453 (8:91E9-8:91FD) into 0x052E: g/s x 100 if 0x114A counts
  0.14257 kg/h (FTE1's conversion and unit; INFERENCE that the target is J1979's 0.01 g/s).

## 6. Outputs

- FACT: HSO interrupt mask 0x003F (8:22FA): six injector channels; the run x3-inj shows each of HSO0-5 opened (0x20+n)
  and closed (0x00+n) once a cycle at idle (about 2.95 ms). INFERENCE: channel = cylinder - 1 (FTE1's layout).
- FACT: DUCE: periods from the bank-8 table 8:E83A + 2n (rombank prefix, 1:64D3), widths from RAM 0x119C + 2n
  (1:64E3), written by 8:E8BF (duty word x period x 2 >> 16). Callers: DCO0 from the word 0x0104 (8:A254),
  DCO1 0x0164 (8:6CC5), DCO2 0x134A (8:AB07), DCO3 0x1264 (8:E556), DCO7 0x136C (8:2DAB).
- FACT: the idle air duty: 0x0104 = table 1:3550 byte x 256 x 1:263A (0x8000) >> 16 + 1:263C (0) (8:A092-8:A0C8;
  the inline bytes of the column curve at 8:A07E are 58 63 4C 11, trace/p09.md):
  1:3550 is 10 columns by 6 rows; columns from the word curve 1:341E on the desired valve air 0x114C (0, 123, 573,
  1516, 3031, 4055, 4628, 4874, 5489, then 65535), rows from 1:33FE on 0x1190. INFERENCE: DCO0 is the idle air
  valve (the DUCE's limp-home ISC takes DCO0's place); the air unit is 1/4096 lb/min (A9L's), so column 8 is
  1.34 lb/min at 91 % duty.
- FACT: the injector offset curve 1:2E26 (byte, input the supply byte 0x1144) gives a byte, x 1500 / 256 into the
  word 0x0298 in 5.33 us ticks (8:2FA1-8:2FB5): 31.25 us a count; 0.78 ms at 14 V. INFERENCE: it is added to each
  pulse (with it as the plant's dead time the warm open-loop mixture went from lambda 0.78 to 1.06-1.08, run e7-des).

## 7. HEGO

- FACT: the four readings over VCAL (§4) are counts x 2560 / VCAL counts, clamped at 5120; with VCAL at 512 that is
  volts x 1023 (1023 = 5 V). 0x0392 (A/D 11) or 0x0396 (A/D 14, when R57 bit 7 is set) against 1:24F4 = 0x01CD
  sets Rd6 bit 7 above it (8:5175-8:519A); 0x039A / 0x039E against the same limits set Rd7 bit 7 (8:51C7-8:51EC).
  0x01CD = 461 is 0.45 V: rich above, an upright network.
- FACT: bank 1's closed loop reads Rd6 (8:4E67) and bank 2's Rd7 (8:4E95). With R57 bit 7 clear, as it runs, Rd6 comes from A/D 11 (0x0392) and Rd7 from A/D 4 (0x039A); with it set, from A/D 14 and 15. FACT since 2026-12-01 (trace/p14.md section 13): the on-demand HEGO test 8:E986 reports P1131/P1132 on A/D 11 and P1151/P1152 on A/D 4, the fronts of banks 1 and 2, and the rear monitors P1137/P1138, P0136, P0141 on A/D 14 and P1157/P1158, P0156, P0161 on A/D 15; the plant drives the rear pair from its downstream lambda (`ego3`, `ego4`). The first profile had bank 2 on A/D 14, and bank 2 never trimmed.

## 8. PATS and the bus controller

- FACT: the bus controller helper 1:8A83 (0x0F00 address port, 0x0F01 data port), the transmit builder 1:7DAE
  (descriptor table 1:5CBC), the probe 1:7A7E: reset (0x42 = 0x80), 0x54 must read 2, write 0x50 = 0x10 and read it
  back, configure 0x10 = 6A, 0x11 = 93, 0x51/0x52 = 12, 0x47 = FF, 0x41 = F9, 0x42 = 72, then (0x53 & 0x70) = 0x70
  sets Re0 bit 5 and the I/O mask 0x06 (1:7B1B-1:7B20). Each missing bit of 0x53 counts in its own byte
  (0x0952-0x0954, 1:7AF3-1:7B16). This is CCAQA's probe (v2-groundwork CCAQA.md).
- Emulator: the EBC model read 0x53 as written (0), so the probe failed and the controller was reset 102 times in
  3 s (run e3-scp before the change). `src/scp.rs` now reads register 0x53 as 0x70 (INFERENCE: the two strategies'
  probes; what each bit means is UNKNOWN). After it the probe passes once (resets 1).
- FACT: PATS enable 1:2080 = 01 (8:700D; 00 sets the state to 1 and skips the machine, 8:2278 at boot).
  State 0x085A (0-4), answer 0x085C, timer 0x1610 (short-indexed offsets 0x80-0xFF are negative: [R8a+da] = 0x0880 - 0x26). The query is message 0x24 (8:70E8 -> 1:8A9D), sent as
  43 97 10 (run e3-scp: `wire` [67, 151, 16, 84]); 7F authorises (8:7068-8:7085, R68 bit 1 cleared); 00 in state 0
  or 3 immobilises (R68 bit 1 set, 8:70CF) with record 0x0A48 (P1260); 01 or 80 keeps the query going and, once the
  timer reaches 0x400, records 0x0A46 (U1451). RUTH's and CDAN4's design.
- FACT (run e3-scp): with the PATS module on the bus answering 7F, EXIT sends the query and then 61 93 10 81 7F to
  function 0x93; with no module R68 bit 1 is set on cranking and the engine gets no fuel (run e2-crank, R68 = 0xD2).

## 9. Trouble codes

- FACT: the code table 1:5878, 166 OBD-II words from P0106 to P1121 (U1451 at 1:59BE, P1260 at 1:59C0); a record
  0x0900 + 2n holds entry n (8:76A2-8:76AB and 8:8142-8:814B: word at [record - 0x900 + 0x5878]). The reporter is
  called with the record address as two inline bytes (`call 8:768F` then `06 09` = 0x0906, 8:31DE).
- Wire faults (run f1-ect): with the engine idling warm an open ECT wire (1023 counts) records 0x0908 = 0x28C1,
  P0118 pending, within 10 s; the range limits are 1:5600 / 1:560E = 265 F (P0112 / P0117) and 1:5602 = -38 F
  (P0113), so the curve's -40 F at an open line and 302 F at a short to ground land past them.
- The records, the scan link, the bus self-test and the KAM: `r-obd.md`. The definition: `r-definition.md`.
  The gearbox: `r-transmission.md`.

## 10. Idle air and desired idle

- FACT: the idle error is [0x0280] x 64 less the rpm word (8:9A9A-8:9AA4), so 0x0280 is the desired idle at
  16 rpm a count: 0x2E (736 rpm) warm with the range unread (D), 0x2D (720) in Park (runs e7-des, i22-read); the
  BOB's 730 rpm in neutral (S-WSM-BOB in the engine file).
- FACT: the desired valve air 0x114C goes through table 1:3550 (§6) into the duty 0x0104; warm it sits about
  0x07E2 (0.49 lb/min at 1/4096 lb/min, INFERENCE).
- Experiment (e6-idlexp, x1-x3, i9, i15: a copy of the engine file with the idle valve at EXIT's own 1.34 lb/min
  full flow, not kept): the plant's valve then passes what EXIT commands; the idle still sat near 1400 rpm, the
  road-speed fault of §12 being present then.

## 11. Dashboard roles

- FACT (code): crank flag Rdd bit 7 (set 8:2A03 below 1:3B58, cleared 8:29EF), underspeed Rdd bit 2 (8:2A3F,
  8:2A3B), the injector scheduler's crank pulse 0x029C while cranking (1:74A8): GUFB's layout of the same flags.
- INFERENCE: cylinder sync R68 bit 4 (set with bit 6 on a CID match 1:65A9-1:65AF, cleared 1:65A2 / 1:6923,
  tested by the sequential branch 1:73BD).
- FACT (run i2-spark): the spark word 0x0110 (R11), 0.25 degree, against the plant's fired advance at three holds.
- FACT (run i4-pw): the pulse is 2 x [0x110E] + [0x0298] ticks (2 x 617 + 146 = 1380 measured on HSO3); 0x110E and
  0x1110 are the two banks' words, taken by the bank byte (1:749E-1:74A3).
- INFERENCE: the lambda command per bank 0x1112 / 0x1114 (written 8:49EB, divides the fuel at 8:5445-8:5483),
  0x8000 = 1.0: 0.79 after a 20 C start rising to 0.95 (run i7-lam), about 0.97 and trimming per bank warm.
- INFERENCE (strong): Rcd bits 0-4 are J1979's fuel system status (8:92C4 copies them into the PID 03 byte,
  8:770D into the freeze frame); bit 1 (status 2) is closed loop: 0x01 after a cold start, 0x02 warm (runs i16-rcd,
  i21-vss).
- INFERENCE: barometric pressure 0x0257, the working copy of the kept 0x0837 (default 1:31F0), 239 = 29.875 inHg
  at 8 a count (run i10-bp; A9L's and FTE1's reference). No pressure sensor.
- INFERENCE: load 0x01A4 = air per intake << 15 / 1:24BC (8:43CC-8:43DA): 0.16 at the plant's warm idle.
- The readings match the plant within the test's limits (`emulator/tests/exit.rs`,
  `exit_idles_warm_in_closed_loop_and_its_readings_follow_the_plant`; run i22-read).

## 12. Road speed and the range sensor (with r-transmission.md)

- Corrected 2026-12-01 (section 12.1): the handler counts a road-speed pulse for every capture whose data byte has
  bit 5 set (1:616E, `jnb B5,R79`; R79 is the 0x0D byte read at 1:612F). HSI5 is in rising-edge mode (0x1A = 0x20,
  8:22E9), and in that mode the 8065 stores 1 only in the capture of the pin's own rise (HWREF 6-5.8.2, Table 6-9):
  one count a rise, whatever the waveform. The emulator stored the pin levels in every capture until then, which the
  first bullet below describes. Superseded: the HSI handler counts a road-speed pulse for every capture taken while
  HSI5 reads high (1:616E-1:61A2), whichever pin moved. The emulator's HSI pins rest high, so with nothing on HSI5 every PIP capture counted as road
  speed: the speed byte 0x1313 rose with engine speed and above 1:3B3C = 150 (hysteresis 145) EXIT set R55 bit 6,
  Re1 bit 6 (8:450F-8:456B) and the fuel-cut bit Rec bit 2 (1:6891-1:68A0): the surging idle with lambda 4 cuts of
  the first runs and the cut in every hold above about 1500 rpm (runs i18-cut, i19-cut). INFERENCE: the conditioned
  speed signal rests low and pulses high; the ledger holds it low (`bench.koeo_hsi_low`), a car standing still.
- FACT: A/D 10 is the range sensor (six windows 1:3F76, code 0x1269: 0E P, 0C R, 0A N, 08 D, 04 2, 02 1; run
  t5-range); unread it sits at 512 counts, D. The ledger holds it in Park (`plant.inputs.held`, 902 counts) until
  the plant has a gearbox for EXIT. A/D 0 is the oil temperature (0x1434), HSI3 the transmission speed sensor.
- With both: idle 1136 rpm warm in Park, closed loop on both banks, lambda 0.98-1.01 (run i21-vss).
- 2026-12-01: the car is the A4LDE automatic (`ford-scorpio-24v-auto-1995`): the range sensor comes from the
  gearbox's lever (the `held` Park stand-in is gone), and the plant drives HSI5 as a short pulse resting low
  (`[plant] vss_pulse_us`, r-transmission.md section 4), so the engine plant no longer needs
  `bench.koeo_hsi_low`; the bench (no engine) still holds the line low with it, a car standing still.
  Since section 12.1 the plant drives the sensor's square wave (no `vss_pulse_us`).

### 12.1 The road-speed word's single-read steps (2026-12-01)

Seen by two builders: 0x1312 stepped up 1-8 % for one read and was back a second later, in the 12 % cruise of
`tests/exit_trans.rs` while the converter clutch slipped (lock 0.88-0.97), and with EGR flowing.

- FACT (code): the HSI loop 1:6116-1:61AF reads the time 0x0E (1:6121), then the data byte 0x0D into R79
  (1:612F, the read that pops the FIFO), takes the changed enabled pins as (old R79 XOR R79) AND 0x0C into R7D
  (1:6132-1:6135) and dispatches on R7D bits 6, 0, 7, 2 and 3 (HSI3, the turbine, at 1:61A9). For road speed it
  tests R79 bit 5 itself (1:616E): set, it stamps the capture time ([R96+84] / [R96+88], 0x1304 / 0x1308) and adds
  one to R6E (1:619D). The speed task 8:3CAD takes R6E and the span since its last stamp (8:3CF2-8:3D10), makes the
  raw speed 0x130E = count / span (8:3E10, written 8:3E4A) and filters it into 0x1312 (written 8:3DA7). EXIT writes
  0x1A = 0x20 (8:22E9) and the mask 0x0C = 0xFD (8:22E6).
- FACT (run, the drive of the test, logpoints at 1:6171 and 8:3D14, `last_writer`): every step came with a capture
  that had R79 bit 5 set and R7D bit 5 clear, made by another pin while the plant's 1 us road-speed pulse was high:
  13 in 100 s: 9 HSI3 (turbine) edges, 3 HSI0 and 1 HSI7. Each one added a count: the task read
  n = 6 over a 5-pulse span (8889 ticks) against n = 5 steady, so 0x130E (8:3E4A) rose 20 % for one pass and the
  filtered 0x1312 (8:3DA7) 1.6-4 % (samples 46, 65, 77, 80). The slip moves the turbine edges against the road speed
  edges; locked, their phase is fixed and they rarely coincide.
- FACT (HWREF 6-5.8.2, PDF 161, Table 6-9): the FIFO's data byte stores 0 for a masked channel, the level for an
  either-edge channel, and for a rising-edge channel 1 only when a rising transition was detected in that capture's
  sample window. So on the module a capture made by HSI3 while HSI5 is held high has bit 5 = 0. The emulator stored
  the raw pin levels in every capture (`Hsi65::edge`): an emulator bug, not EXIT's behaviour.
- INFERENCE (C23, strengthened): the edge/mode polarity is the pocket guide's (1 = rising). With HWREF's figure
  (1 = either edge) EXIT's 0x20 would make HSI5 either-edge and the other pins rising-only, and its XOR dispatch
  would run the PIP handler twice a rise; with 1 = rising both of its tests work.
- Fix (2026-12-01): `Hsi65::edge` stores the data byte by mask and edge mode (unit tests
  `a_rising_edge_channel_reads_1_only_in_its_own_capture`, `coincident_edges_count_a_rising_edge_channel_once` in
  `tests/eec_v_ios.rs`). On the same drive no capture is miscounted and 0x1312 stays within 1 % of the plant from
  25 mph and 0.1 % in the cruise. The ledger's `[plant] vss_pulse_us = 1` PLACEHOLDER (a pulse shorter than the
  8065's 32-state minimum, HWREF 6-5.8.7, that only hid the bug) is gone: the plant drives the sensor's square wave.
- Remaining difference (INFERENCE, no effect on counts): the 8065 samples once per 32-state window and merges the
  edges of one window into one capture; the emulator makes one capture an edge. A rising-edge channel's 1 still goes
  to one capture.

## 13. Open items for the owner

- **2026-12-02, `trace/i1.md` (runs `trace/i1-probes/`):** the 5.5-degree idle spark in P is EXIT
  holding a fast idle (855 against 720 rpm) with its valve at the floor; in D on the brake the idle is
  720 and the spark 20.75. The plant's idle torque barely answers spark (its torque map's MBT 27.7
  against EXIT's 39.5, 0.87 of best torque at 5.5 degrees against EXIT's 0.55), and the plant has no
  alternator, gearbox pump or converter drag load in P; the friction fit of B3b was made at that 5.5
  degrees, so it carries both. Open, no plant change yet. The owner's 4500 rpm wide-open stutter is
  the converter clutch hunting for about 3 s after the 3-4 shift at 116 mph (EXIT's lock-up duty
  steps 79 -> 31 -> 52 -> 39 %, the rpm surging 4340-4615); no misfire. Traced (`i1.md` section 4):
  after an upshift EXIT's slip target is the road-speed-predicted turbine speed less the measured one.
  Until it has learned a ratio in every gear it predicts on its nominal 1:3FE0, 4.8 % high on this car,
  and slips the clutch about 210 rpm on purpose; once all four are learned (a gentle drive and a
  wide-open launch) it adopts 0x0826 = 15608 (in KAM) and the same 3-4 stays locked. The app now keeps
  KAM from one launch to the next (Clear KAM disconnects the battery). Open: whether the tyre radius or the VSS count should match the
  nominal; the plant clutch's placeholders, not needed to explain it.
- **2026-12-01, build B3b (`emulator/docs/plans/bob-plant-models.md`, "Build B3b record"; runs
  `trace/b3b-probes/`):** the BOB files take EXIT's two injector slopes, its unmetered air as an orifice
  (`unmetered_air_area`, 4.43e-6 m2), its closed plate from 1:2374 row 0 less that air (1.32e-5 m2; 1:3166's
  0.48 lb/min stands 14 % over it), its exhaust back-pressure 1:3D24, its wide-open row 9 split by the VIS's
  state, and the VIS as a vacuum chain driven by the ledger's output-only `runner` row; friction 0.70 bar from the
  published idle log. Warm idle in P: 858 rpm on 0.407 lb/min metered, lambda command 0.98, adaptive word 256,
  the valve at its floor against the desired 720 rpm (open). The paragraphs below are the state before.
- **2026-12-01, `trace/r1-air-charge.md`:** the injector slope below was read on the wrong unit and slope: 1:2514 =
  3.761 g/s below the breakpoint 1:24B8 (3.47 mg), 1:2512 = 2.557 g/s above it, 2^-21 lb/s. Its effect cancelled
  EXIT's unmetered air (1:24BA, 0.140 lb/min, 23 % of the charge at warm idle) that the plant does not pass.

- **Done 2026-12-01: the BOB engine files (`ford-cosworth-bob-2.9-24v.toml` and its VIS-switch variant) now
  take EXIT's own idle valve (1.34 lb/min), closed-plate allowance (1:3166 = 1966, 0.48 lb/min, subtracted from
  the desired idle air at 8:A057-8:A063 before the valve air 0x114C) and injector slope (R73 = 48627, 2.629 g/s;
  its input word 0x112E reads 0 at idle and at a WOT hold, so one slope at every load).** EXIT's mixture now
  follows its own command, including the decaying enrichment after the closed-loop flag (lambda command down
  to about 0.8 for some 10 s). The idle rose from about 1140 to about 1230 rpm against EXIT's 720-736: with the
  module's own air figures, the remaining difference is the file's friction (`[friction] a`, a prototype
  PLACEHOLDER) or the torque model, not traced. What follows is the state before that change:
  - idle valve full flow: the file's 2.38 lb/min is a PLACEHOLDER (the mean of four other engines); EXIT's table
    1:3550 with its column curve 1:341E gives 1.34 lb/min at 91 % duty (§6, INFERENCE on the 1/4096 lb/min unit);
  - injector flow: the file's 2.393 g/s is a PLACEHOLDER within 2.29-2.62 g/s; EXIT's run-time high slope R73
    (0x0172) = 48627 x 2^-23 lb/s = 2.63 g/s at warm idle (8:5520-8:554C, from 1:2514 = 17390 and a manifold
    term), and run i15-ratio found the plant 9 % leaner than EXIT's command with the file's figure (open loop).
    EXIT's slope moves with manifold pressure (a regulator not referenced to the manifold, INFERENCE), which the
    plant's injector model does not have;
  - with the closed loop working (§12) the mixture is corrected, but the idle stays near 1140 rpm against the
    module's 720-736: the file's closed-plate leak and friction placeholders are the remaining candidates.
- **Done 2026-12-01: the throttle.** EXIT reads its throttle on A/D 7, not A/D 3 (r-transmission.md section 8). With
  it at closed throttle the warm idle in Park is about 840 rpm (desired 720-736), the
  closed loop holds lambda 1 with a command near 1.06-1.10 (the plant gives about 8 % more fuel than EXIT expects
  at this pulse: an open item for the engine file's idle fuelling). The 1140-1230 rpm idles above were EXIT
  reading a half-open throttle.
- **Generic mechanisms built 2026-12-01** (r-transmission.md §6; the pump monitor on LSI A bit 6 is not mapped
  yet, it can use `[plant.inputs] monitors`). Before: a pin kind for the expander's output bits
  (shift solenoids A-C, the warning lamp on R61 bit 1) and its input bits (the pump monitor on LSI A bit 6, the
  solenoid monitors), expander inputs that follow an output driver inverted, and a gearbox-driven speed on an HSI
  pin. Until then the gearbox's on-board tests (P0750, P0755, P0760, P0743, P1747) fail on the plant.
- **Done 2026-12-01: the phase profile** (`[phase]`, trace/p17.md section 4), proved by tests/exit_complete.rs.
- **Done 2026-12-01 (build B3a, `emulator/docs/plans/bob-plant-models.md` 1b and 1d): the throttle.**
  - `tp_wot` is 959 counts (was the plant's stand-in 900), INFERENCE inside the 938-980 window EXIT's own limits
    leave (default closed 275 at 1:2062 + 662 at 1:3B2A; P0123 above 980 at 1:5682). The built-in `flood-clear`
    now passes on EXIT: the clear-flood phase, no crank pulse, not running (tests/exit.rs
    `exit_clears_a_flood_on_the_bob_engine`); with 900 EXIT fuelled the crank and the engine started.
  - The files take `[induction.throttle_area]`: table 1:2374 inverted through the file's own pumping at its
    choked cells (the curve's `src`). The plant's `throttle^1.5` passed about 3 times EXIT's area from 50 to
    400 counts; the file now gives EXIT's charge within 3 % on the choked cells of each row
    (`the_bob_files_throttle_passes_exits_own_throttle_air`) and within a few % at most cells of rows 200-400.
  - Still open (B3b): on r6-bp's drive (235 counts, about 2100 rpm) EXIT reads 0x01A4 0.57 against its model's
    0x024C 0.52, and the kept pressure still runs to 31.0 inHg. The causes measured: EXIT adds its unmetered-air
    term 0x0114 (93 counts, 3 %) to the meter's air, which the plant has no path for (R1); and between rows 200
    and 300 EXIT interpolates the charge linearly where the plant interpolates the area, about 10 % apart at 235
    counts, some 3 points of it from the file's efficiency curve standing 8 % over EXIT's own wide-open row at
    2000 rpm (decision 1). `exit_infers_standard_pressure_on_a_drive` is written and ignored until B3b.
  - The `src` of the curve takes a full cylinder as one of standard air. Run on the plant at the same point,
    0x0120 less 0x0114 is 3061 counts against the plant's 0.5524 of a standard-air cylinder (3061 / 5541 =
    0.5524), so the metered part of 0x0120 is in that unit (INFERENCE, one operating point).

## 14. The complete definition (2026-12-01)

- Sixteen trace packages (`trace/p01.md` to `trace/p16.md`, each with its fragment `pNN.toml`, worklist and
  probes) and the coordinator's `trace/p17.md` name every table, curve, scalar and flag the code reads by what it
  does, with axes on named RAM and units; `tools/merge.py` merged them into the ledger (`trace/BRIEF.md` is the
  method). Two generic program-database fixes came first (`emulator/tests/program_exit.rs`): the wide walk had
  missed about 6000 instructions of the A/D pass and the gearbox scheduler (a branch past a ROMBANK prefix) and the
  spark task 1:A293-1:A7B5 (a sandbox with the base registers at 0), and the RAM base registers R82-R9C were not
  resolved.
- After every built-in routine and two automatic drives, `undefined` and `read_heat` with `undefined: true` are
  empty (tests/exit_complete.rs). Zero-weight reads past a table's last row are defined as such (trace/p17.md
  section 2).
- Every analogue input but the internal reference VCAL carries its class, open and short levels and its code;
  each wire fault sets its code on the plant (tests/exit_complete.rs). New signals: the DPFE (A/D 12), the rear
  HEGOs, the EGR regulator (DCO1), purge (DCO2), fans (DCO4, DCO5), the intake valve (LSO A bit 4), the MIL, the A/D
  toggle, the air pump bit, the HEGO heaters (HSO11, HSO15) and their monitors (LSI C bits 4-7), the pump relay and
  feed monitors (LSI A bit 6, LSI B bit 5), the purge monitor (LSI D bit 6), the A/C clutch (HSO13), the fuel-used
  pulse (HSO10), and the switches: brake, A/C demand, A/C pressure, the mode switch's winter and performance
  contacts, the low-range input, the power steering switch.
- The switch on LSI B bit 7 (section 9 of r-transmission.md) is the winter contact of a Performance / Normal / Winter
  mode switch (P1768), active low (trace/p10.md section 7, INFERENCE strong); held at rest EXIT starts in 1st.
- The pump monitors (P0230-P0232) and the purge monitor (P0443) are wired (trace/p08.md sections 2-3) and no longer
  set on the plant; the HEGO heater codes (P0135, P0141, P0155, P0161) were the plant reading HSO 10-15 as low
  (fixed generically).
- Blockers (what the trace could not settle) are listed at the end of each package note and in the report; the
  main ones: the units of the air charge rate 0x0102, the torque model and the line pressure; the load on DCO7,
  HSO7, HSO14 and what the A/D toggle switches; the DPFE has no plant model; the -7 C start floods on the plant
  (EXIT commands its calibration's crank pulse, trace/p06.md). The flood clear, which needed a TP reading above 937
  counts at key-on (the default closed reading 275 + 662), passes since the engine file's `tp_wot` is 959 (§13).

