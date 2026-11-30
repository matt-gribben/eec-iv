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
  0x1406/0x1404, HSI3 -> 1:65B3.
- FACT: HSI0 (1:67E9): on the rising edge it starts A/D 6 (`ldb R4,6`), keeps the edge time, counts the PIP index
  Ra7 by 0x20 against [Rfa+4], and runs the MAF sample (1:6F59), fuel and spark (1:6969-1:6976); on the falling
  edge it measures the PIP duty ((high time << 6) / period - 0x80, 1:69AD-1:69C2) for the signature-PIP route.
- FACT: [Rf6+29] = 1:30EF = 06: the cylinder count (the HSI0 handler 1:6A22, the CID handler 1:6573, 8:2DC1).
  Firing order 1:2E47 = 01 04 02 05 03 06 (07 08 pad); bank bytes 1:2E3F = 00 00 00 02 02 02 00 00.
- FACT: HSI6 (1:656A): with 1:30D1 = 01 it re-phases Ra7 on its level (CID); with 00 the module would use the
  signature PIP instead. INFERENCE: CID from the cam sensor, as RUTH's and FTE1's.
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
  quotient clamped 0x79-0x86); A/D 0 is read with it into 0x0196. INFERENCE: A/D 3 is the throttle (a ratiometric
  sensor on the reference); A/D 0's role is UNKNOWN (driving it from 176 to 900 counts moved nothing at idle, run x1-ch0).
- FACT: A/D 8 (0x01BC) and A/D 9 (0x01BA) go through the word curve Rf0 + 0xB0 = 1:2110 (inline `B0 00` after
  8:281C at 8:318D and 8:3014), asr 3, into 0x142E and 0x1428. Out of range, A/D 8 sets the records 0x0906 / 0x0908
  (P0117 / P0118, 8:31DE) and A/D 9 0x0902 / 0x0904 (P0112 / P0113, 8:303F, 8:305C): ECT on 8, ACT on 9.
  The curve's Y / 8 runs -40 to 302 (°F, INFERENCE).
- FACT: A/D 11, 14, 4 and 15 (0x0390, 0x0394, 0x0398, 0x039C) are taken over VCAL by the loop 8:5158 (count
  2 x 1:30F0 = 4) into 0x0392, 0x0396, 0x039A, 0x039E (8:5219: x 0x0A00 / VCAL, clamp 0x1400). §7.
- FACT: A/D 7 (0x01B8) feeds the DUCE channel 7 directly: 0x146C = 0x8000 - (0.4 x word + 0x0CCC) (8:2D93-8:2DB2);
  its role is UNKNOWN. A/D 10 (0x01C0, read at 8:3595, 8:36DA) and A/D 12 (0x01BE, 8:60C5): roles UNKNOWN.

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
  DCO1 0x0164 (8:6CC5), DCO2 0x144A (8:AB07), DCO3 0x1264 (8:E556), DCO7 0x146C (8:2DAB).
- FACT: the idle air duty: 0x0104 = table 1:3550 byte x 256 x 1:263A (0x8000) >> 16 + 1:263C (0) (8:A092-8:A0C8):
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
- INFERENCE: A/D 11 and 14 are the upstream sensors of banks 1 and 2, A/D 4 and 15 the downstream ones.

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
  State 0x095A (0-4), answer 0x095C, timer 0x1710. The query is message 0x24 (8:70E8 -> 1:8A9D), sent as
  43 97 10 (run e3-scp: `wire` [67, 151, 16, 84]); 7F authorises (8:7068-8:7085, R68 bit 1 cleared); 00 in state 0
  or 3 immobilises (R68 bit 1 set, 8:70CF) with record 0x0A48 (P1260); 01 or 80 keeps the query going and, once the
  timer reaches 0x400, records 0x0A46 (U1451). RUTH's and CDAN4's design.
- FACT (run e3-scp): with the PATS module on the bus answering 7F, EXIT sends the query and then 61 93 10 81 7F to
  function 0x93; with no module R68 bit 1 is set on cranking and the engine gets no fuel (run e2-crank, R68 = 0xD2).

## 9. Trouble codes

- FACT: the code table 1:5878, 166 OBD-II words from P0106 to P1121 (U1451 at 1:59BE, P1260 at 1:59C0); a record
  0x0900 + 2n holds entry n (8:76A2-8:76AB and 8:8142-8:814B: word at [record - 0x900 + 0x5878]). The reporter is
  called with the record address as two inline bytes (`call 8:768F` then `06 09` = 0x0906, 8:31DE).

## 10. Open (in progress)

- Idle: EXIT runs on the BOB engine file and holds about 1400 rpm warm against its own desired idle byte 0x0280 =
  0x2E (736 rpm at 16 rpm a count, 8:9A9A-8:9AA4), spark 26-28 degrees, desired valve air 0x07E2. Not yet traced.
- Closed loop does not close at warm idle in 120 s (run e8-ego: HEGO 0.05 V lean, lambda 1.07); not yet traced.
