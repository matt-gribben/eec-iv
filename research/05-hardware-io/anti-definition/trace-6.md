# ANTI (GHAJ0) open items, group 3: fuel and transient consumers (trace-6)

Image `eecanalyzer/GHAJ0/ANTI.bin` (key v3-39262206ff495d80). Listing: `g3-list.py` (eec-dis, steps
over the 4 inline bytes of the lookup stubs, the 2 inline bytes of `call 0x40F8` and the 2 x R38
inline bytes of `call 0x40DF`) -> `g3-full.lst` (not kept); `g3-annot.py` resolves base-register operands
(R6a 0x180, R6c 0x280, R6e 0x380, R70 0x480, R72 0x580, R74 0x7C0, R76 0xDC53, Rf0..Rfe cal bases;
long-indexed forms are not sign-extended) -> `g3-full.ann` (not kept). Timer table decoder: `g3-timers.py`. Scripts are in `probes/`.
Runs: `g3-s1..s2`, `g3-ab1..ab11` (`.jsonl` in, `.out` out; the outputs were not kept), all with HSI2 100 Hz, 2 PIPs/rev,
the census inputs of `probes/part.jsonl` (`g3_mk.py`). Injector timing: `g3-inj.py`.

Labels: FACT (code, ROM bytes, run), INFERENCE (reason given).

A second pass re-ran eight claims (`probes/g3v-*.jsonl`, built by `v3_*.py`). §6 lists the verdicts;
corrections are marked **Checked:** in the text. The single-step scripts `g3v-hsi5d`, `g3v-hsi5e` and `g3v-hsi5f`
are too large to keep; `v3_hsi5*.py` write them again.

## 0. Shared facts found on the way

- **Timer table 0xBA73** (FACT, bytes + walker 0xBA09-0xBA70, called with `ldw R30,ba73` at 0xB999).
  Entry: ctrl byte (0 ends), RAM address word, then mask and register when ctrl.0. ctrl.3: count
  while the bit is clear (else while set); ctrl.1 word, else byte; ctrl.2 count down to 0, else up
  (saturating); rate ctrl.5 = 1/1024 s, ctrl.6 = 1/8 s, ctrl.7 = 1 s. Tick base: R38 =
  (Δtime << 7) / 0xCB73 (0xB9A9-0xB9B5); one timer tick is 2.4 µs (HSO 6 period 10416 ticks at
  40 Hz), so R38 counts 1/1024 s, R18 = 1/8 s, R1a = 1 s. 75 entries, full list from
  `python3 g3-timers.py ba73`. The ones used below:
  | Entry | Timer |
  |---|---|
  | 0xBA80 | 0x0141 byte, 1 s, while Rda.2 clear |
  | 0xBA76 | Rbe byte, 1 s, while Rda.7 clear |
  | 0xBAA1 / 0xBAA6 | 0x0139 byte, 1/8 s, up while Re7.7, down while Re7.6 |
  | 0xBAC2 | 0x012E word, 1/1024 s, always |
  | 0xBADB | 0x0140 byte, 1/8 s, always |
  | 0xBADE | 0x0134 byte, 1/8 s, while Rda.6 |
  | 0xBAE8 / 0xBAED | 0x0138 byte, 1 s, up while Re2.1, down while Re2.0 |
  | 0xBB8B / 0xBB8E | 0x03BE, 0x03C0 words, 1/1024 s, always |
- **Fault recorder.** `call 0x40F8` + 2 inline bytes (slot index, flag byte) and `call 0x40DF` +
  R38 pairs (R39 picks the failing pair) both end in 0x4102, which takes R2c.1 as the
  pass/fail bit for that slot (0x40DF sets R2c.1 for the R39-th pair only). FACT (code).
- **Table stub 0x78B0** (FACT, code): cell offset = R33 (row integer) x R34 (columns) + R31
  (column integer); R30 is the column, R32 the row. 0x78A1 shifts 4.4 bytes R30/R32 to 8.8 first.
- **Crank flags** (FACT, code 0x80BF-0x8155): Rda.7 (crank) set at 0x8107 when RPM x 4 < [0xD88A]
  (200 = 50 rpm), with R94.7; cleared at 0x80E9 when RPM x 4 > 0xDAAA(ECT) (stored 0x03F6), 0x0416
  >= 8 and Raa >= [0xD886]. Rda.2 set at 0x8151 when RPM x 4 < 0xDAC2(ECT) (1200 = 300 rpm),
  cleared at 0x8147 above 0xDAC2 + [0xD888] (1900 = 475 rpm) with Rc1.3 clear.
  **Checked:** Rda.7 is also set at power-on and after the 0x5149 software restart by the init-bits table
  0xBF36 (entry 0xDA |= 0x84, walker 0x2056-0x2079), §2.
- **R2e.4/R2e.6** (cylinder-1 sync): set at 0x63E8 (signature-PIP ratio test, Rcf = [0xD876]) or
  0x6548; cleared at 0x6446/0x6521/0x653E. Bench PIP has no signature: R2e = 0 in every run (FACT
  run; sync role INFERENCE from the PIP-period ratio test).

## 1. Consumers

### 0x04B0, 0x04B2 (0xCB82 accumulator)

- 0x04B0: written at 0x311F (sum 0x04B8 / count 0x04BE) and cleared at 0x3166; never read from
  RAM (no other operand in the listing; `b0 04` occurs in the image only as calibration data words
  at 0xC812 and 0xDAC4-0xDCD8, no code reference). Its value goes
  on in R34 to the filter call 0x784E -> 0x04B2 (0x3123-0x312E). FACT.
- 0x04B2: read at 0x33E8 and 0x3417 in a test sequence (0x3335-0x342C, entered when R9b.4 and
  not R9b mask 0x2A, ...). Both tests need load 0x031C > [0xDC44]/[0xDC3E] (9830) and RPM x 4 >
  [0xDC46]/[0xDC40] (6000 = 1500 rpm), bytes 0x0189-0x018B = 0, and the other average non-zero:
  - 0x33EF: 0x03C2 / 0x04B2 > [0xDC43] + 1 (8) -> R39 = 4;
  - 0x3410: 0x04B2 / 0x03C2 > [0xDC3C] + 1 (4) -> R39 = 5 (scall 0x354C: R30 / R34, compare
    R42 + 1).
  - `call 0x40DF` at 0x342C with five slot pairs (0d,18) (0e,19) (0f,1a) (10,1b) (21,28): R39 =
    4 fails slot 0x10 (flag 0x1B), R39 = 5 fails slot 0x21 (flag 0x28). FACT (code, bytes).
- What the two averages are (FACT, code): the 0x30D6-0x3132 block runs when R27.3 is set. (trace-5 §2
  reads 0x30D6-0x30D9 differently: 0xCB82 is read on every pass except when R27.3 and R27.0 are both set,
  and R27.3 ends the averaging window. Neither reading was tested by a run; the ledger takes trace-5's and
  labels `used_when` INFERENCE.)
  R27.3 is set at 0x87FC when the state of word 0x0114 (A/D 11 x 64: `g3-ab8`, ad11 900 ->
  57600) changes (scall 0x88F5, state bit Re4.7). 0x88F5 bands: state 1 below 0x6B00 and in
  0x8BC0-0xD5FF, state 0 in 0x6B00-0x8BBF and from 0xD600; carry set from 0x8BC0. 0x03BE is a 1/1024 s
  timer (0xBB8B) cleared at each such event and filtered into 0x03C2; 0x04B2 is the filtered
  mean of 0xCB82 cell x 0xF000 / RPM over the same interval. Bank 2 (R27.0, word 0x0116 =
  A/D 4, 0x04B6/0x03C4) is checked the same way at 0x34F9-0x3528.
- Role: a HEGO switching-rate monitor (measured interval between EGO switches against the
  0xCB82 expectation), which fails a fault slot when the ratio is off either way. INFERENCE:
  0x0114/0x0116 behave as EGO voltages (two-level threshold at 0x8BC0, switch counters 0x024A
  via scall 0x88E3, `ego1` on ad11 in GHAJ0-ANTI.md).
- Runs: ad11 toggled 700/60 (`g3-ab2` E6) gives state 1 at both levels, so no switch event and
  0x04B0/0x04B2 stay 0. ad11 toggled 700/500 every 0.3 s for 9 s (`g3-ab9`): 0x03C2 = 308
  (0.30 s), 0x04B0 = 0x04B2 = 337, 0x04BE = 9 samples per interval. A/B with all 32 cells of
  0xCB82 = 255: 0x04B2 337 -> 1566, 0x03C2 unchanged (diff: 0x04B0-0x04BD only in the
  0x04xx block). FACT. The test itself (0x3335 entry) was not driven.

### 0x0312, 0x0314

- Written at 0x6C37 (0xD3D2 << 7 + [0xD356]) and 0x6C46 (0xD3AE + [0xD358]); 0x0314 also set
  to byte [0xDBAA] at 0x4B3B (init). FACT.
- Read only in the HSO helpers of HSO table 0x5402 (FACT, bytes: entries 55D7 00 59 0B5C 6C15 /
  55E9 00 C9 0B5C 6BDF): set channel 9 at 0x026A + (Rb6 x Rb8) x 0x0312 / 32768 (0x6BEC-0x6C10,
  a fraction of the measured period), clear it 0x0314 ticks later (0x6C15). So 0x0312 is the
  HSO 9 delay as a fraction of the period, 0x0314 its pulse width in 2.4 µs ticks. FACT (code).
- Gate: 0x6BA8 returns at once when byte [0xD35F] = 0, as in this calibration (FACT, byte).
  Run `g3-ab1` E5: poke 0xD35F = 1 at part load -> HSO commands 0x19 and 0x09 appear, none in
  the base run; each 0x19 -> 0x09 pair is 62 ticks apart (= 0x0314 = 62, 149 µs), one pulse every
  12 ms (once per PIP at 2500 rpm, 2 PIPs/rev). FACT. What sits on HSO 9: UNKNOWN (hardware).

### R2C.1

- Not a stored flag: it is the pass/fail bit handed to the fault recorder. Each test sets or
  clears it just before `call 0x40F8`/`0x40DF`; 0x4102-0x4160 reads it (jb B1,R2c at 0x413A), as
  do 0x2F16, 0x3A60, 0x43B0, 0x4440, 0x4486 and 0x484C. FACT (code).
- The census site: 0x804E-0x8076. R2C.1 = 1 when 0xD302(RPM) <= load 0x031C for longer than
  [0xDE12] (time base R66 in 0x02FE), or at once when Rad.2; then `call 0x40F8` slot 0x0A flag
  0x80. Load above the RPM-dependent ceiling (49152..57344) is a fault. FACT (code).

### R94.0

- Set at 0x85B5 when 0xC892(RPM) <= TP word R90, cleared below Y - [0xC7C2] (0x85BA-0x85C5).
  Read at 0x85CB: when R94.0 (or Re1.3, or R94.1) is set the VPWR test is skipped, so Re0.7 (set
  at 0x85C8) stays set; otherwise Re0.7 is cleared when VPWR byte 0x0337 < [0xC7BE]. Re0.7 picks
  the air-charge path at 0x85E4 (0x054A x [0xC7BA] / 0x3BC0 x 0x0756 ..., else 0x8611). FACT.
  With 0xC892 flat 65535 R94.0 is never set. Role: high-throttle override of the low-voltage
  fallback (INFERENCE from the operands).

### Re2.7, Re2.6, Re2.5 (with Rdb.6, Rdb.5) and Re7.7

FACT (code 0xB775-0xB858 and 0x92A5-0x9318, open-loop entry):
- Re2.7 = word 0x031E >= 0xC92A(ECT); cleared when 0x031E < Y - [0xC7D6] (0xB7BB-0xB7D0). The
  ledger note "0x031E <= Y sets Re2.7" has the comparison reversed.
- Rdb.6 = 0x031E >= 0xC946(RPM), hysteresis [0xC7D6] (0xB7DA-0xB7F2); Re2.6 = Rdb.6 and R26.2
  (0xB7F5-0xB7FB).
- Rdb.5 = load 0x031C <= 0xC962(RPM), cleared above Y + [0xC7D8] (0xB805-0xB81A); Re2.5 = Rdb.5
  and R29.0 (road speed 0x04EF > [0xC819]) and byte timer 0x0134 >= [0xC818] (0xB839-0xB84C).
- 0x0140 (1/8 s timer, always) is cleared at 0xB858 unless one of Re2.7/6/5 is set: time in the
  condition.
- Use at 0x92BD-0x92E8: Re2.7 and 0x0140 >= 0xC8B2(road speed), or Re2.6 and 0x0140 >=
  0xC8BE(road speed), or Re2.5 and 0x0140 >= [0xC7DA] -> R69.5 (0x9318) -> open loop: Rdb.4
  set, λ words 0x04C6/0x04C8 = 0x8000, the open-loop λ path to 0x032E (0x934B). Also 0xB759:
  Re2.7 and 0x0140 >= 0xC8B2 sets R2e.0 (timer 0x0143 runs while R2e.0). So Re2.7/6/5 are the
  load conditions of power enrichment (open-loop entry after a road-speed-dependent delay).
  INFERENCE for the name "power enrichment"; the gating is FACT.
- Re7.7 = load 0x031C > 0xD382(RPM) (or R24.0 set), at 0xB782-0xB78B; cleared and 0x0139 capped
  when 0x0139 reaches [0xD326] (16) (0xB78E-0xB79B); below the threshold with R24.0 clear,
  0x0139 = 0 (byte [0xD325].0 = 1) or Re7.6 set. No bit test of Re7.7 in code (listing and raw
  search for `37 e7`/`3f e7`); its only reader is the timer walker (entry 0xBAA1): Re7.7 makes
  0x0139 count up in 1/8 s. 0x0139 then feeds 0xD58E (spark-limit weight, 0x23F2). So Re7.7 is
  "load above the threshold, timer not expired". FACT (code); 0x0139 = 16 in every running census
  state (run `g3-s1`), as 0xD382 is flat 0.

### R24.1 (engine stopped)

- Set at 0xB6E4 when RPM x 4 < 0xD438(0x0138) << 5 + [0xCF64] (200 = 50 rpm), cleared above
  + [0xCF66] (75 rpm). Read at 0xB70A: with ECT > [0xCF38], Rce.7 and !Re1.7 it sets Re2.2 and
  Re2.1 and clears Re2.0; 0x0138 is capped at [0xCFC9] + [0xCFCA] (clears Re2.1). Re2.1/Re2.0
  make 0x0138 count up/down in 1 s (timer entries 0xBAE8/0xBAED). Re2.2 adds 0xD438(0x0138) to
  the idle-air sum (0xA928) and gates 0x0138 <= [0xCFC9] at the open-loop entry (0x92F1).
  FACT (code).
- Run `g3-ab7` (idle 900 rpm, then PIP off 6 s, then 900 rpm): R24 0x40 -> 0x42, Re2 1 -> 6,
  0x0138 0 -> 5 after 6 s, back to 4 then 0 after restart (Re2 = 1). FACT. Role: hot-soak time
  since stop (INFERENCE).

### 0x04E6, 0x0236, 0x04E4 (transient fuel)

FACT (code 0x9E5D-0x9FEE):
- 0x04E6: target (0xCC52 cell x [0xC7F4] x 0xCBFA(RPM)); 0x0236: state that follows it at the rate
  R1c = (0x04E6 - 0x0236) << 8 / 0x04E4 (0x9F3C-0x9F4D), integrated with dt 0x0334 (0x9FBB-0x9FEE);
  0x04E4: time constant, 0xCCF2 or 0xCCA2 by the sign of 0x04E6 - 0x0236.
- Outputs: R96 = R1c (signed, 0x9FB8) and word 0x04D0 (scaled R1c, 0x9FB4). 0x04D0 >> 4 is
  added to the per-bank fuel [R4e+0x4EA] x 0x03DC at 0x6F16-0x6F2B (fuel pulse). At 0x9BF2-0x9C19,
  when 0x04D0 is non-zero and |R96| >= [0xC838], words 0x0752/0x0754 are cleared (FACT, code);
  that this holds off adaptive learning during transients is INFERENCE.
- Run `g3-ab6` (part, tip-in TP 380 -> 700, MAF 300 -> 600): 0x04E6 108 -> 170, 0x0236 37 -> 97
  (lagging), 0x04E4 96, R96 205-269, 0x04D0 944-1239, then decaying. FACT. Wall-film reading:
  INFERENCE.

### 0x0304 / 0xC223 result (0xA138, [Rf2+12])

- 0xA0AD-0xA133 (FACT, code + `g3-ab1`, `g3-ab2`):
  - cell (R3e), scall 0xA138: + 0xC8CA(ECT) (flat 0), clamped 0..0xB4, to the high byte;
  - x 0.5 x [0xC1D0] (0x8000 = 0.5) + [0xC1CE] (0), clamped 0..0x2D00, << 2;
  - floor [0xC1D6] = 0 (`cmpw; jc` keeps R3e when >= [0xC1D6]: a minimum, not a cap);
  - first pass stores 0x0304, then filters 0x0304 with [0xD8E2] (0x784C);
  - 0x030A = ((0x0304 + 0x280) mod 0xB400) x 2 / [0xD874] (720).
  0xB400 = 46080 = 720 x 64: 0x0304 is a crank angle in 1/64 ° over the 720 ° cycle, and a cell
  count is 4 ° (cell 50 -> 12800 = 200 °). 0x030A is the same angle + 10 ° in 1/128 cycle (5.625 °).
  **Checked:** 0x0304 = cell x 256 is FACT (`g3v-c223`, five cases exact), and so are the clamp 0xB400, the wrap at
  0xA122 and the divisor [0xD874] = 720 at 0xA12F. The degree unit rests only on reasoning from these constants: no
  run ties 0x0304 to an injector or crank event, because R2e stays 0. So the unit is INFERENCE.
- Alternative paths 0xA075-0xA0A9 (R26.6 clear, [0xC1D3] non-zero and the 0x8099 start test, or
  Re9.3 and [0xC1D2] non-zero) take a fixed byte [0xC1D4]/[0xC1D8]; [0xC1D2] = [0xC1D3] = 0, so
  they never run here. 0xA06B is skipped while Rda.7 (0x98DE). The crank value 0x0304 = 11520
  (180 °) is the init store at 0x20AB: min([0xC800], [0xCF4A] x 0xB40).
- Consumer: 0x7033-0x70A9: 0x030A - R56 x [0xC1CA], with a slew limit, stored to the per-bank
  injection phase bytes 0x0246/0x0247 ([R4e+0x246]) when R2e.7, or first set when R2e.4 (sync).
- Runs: poke all cells 100 -> 0x0304 12800 -> 25600, 0x030A 37 -> 72 (`g3-ab1` E1, diff also
  0x03F0/0x03F2); column gradient 10 + 15k -> 19200 (column 4.31 from 0xC124 at 2500 rpm).
  Injector on-times did not move (`g3-ab5`, cells 5/50/100, 6 s): R2e = 0 and 0x0246/0x0247 = 0,
  so the phase path is closed without cylinder-1 sync. FACT.
- Name: injection timing (crank angle of the injection) vs load x RPM. INFERENCE: the 720 ° wrap,
  the per-bank phase bytes and the injector scheduler reading them; start or end of injection not
  told apart.

### 0xC223 size

- FACT (code + bytes): `ldzbw R34,a` at 0xA0C4 (10 columns); column = 0xC124(RPM) >> 4 as 4.4
  (0x78A1), its maximum Y 2304 = column 9.0; row = 0xCD42(load) byte, maximum Y 112 = row 7.0.
  So rows 0-7 x columns 0-9 = 80 cells, 0xC223-0xC272. Byte 0xC273 (0xFF) is only ever weighted 0.
- The ledger has the axes swapped: RPM (0xC124) is the 10-column axis, load (0xCD42) the 8-row
  axis (stub 0x78B0: R30 column, R32 row).

### Store of 0xCD5A at [R16+0x4EA]

- 0x98ED-0x9934 (FACT, code): R38 = 0x40, or 0xCD5A(ECT) when Rda.2; R1c = R40 x R38; per bank
  (R16 = 0, and 2 when [0xCF4B] bit 1): x adaptive word [R16+0x74E], x 0x042A, x λ [R16+0x32E]
  -> [R16+0x4EA] (0x04EA, 0x04EC). 0x04EA is the per-bank fuel the pulse calc 0x6F16 reads.
- Run `g3-ab4` (crank 200 rpm 3 s, then 290 rpm 1 s; Rda = 0x84, Rda.2 set): poke 0xCD5A all Y
  128 -> 0x04EA 2238 -> 4476 (x 128/64). FACT. No injector pulse in the last 300 output commands
  (about 0.2 s) of either run; the pulse calc 0x6F13 skips 0x04EA while Rda.7 is set (FACT, code),
  so the effect reaches an injector only with Rda.7 clear and Rda.2 set (300-475 rpm after crank
  exit). Not driven to the injector here.
- **Checked** (`g3v-cd5a`, the same drive with all Y = 32): 0x04EA 2238 -> 1119, so the multiplier is Y / 64.
  0x04EC stayed at 2238: [0xCF4B] = 1 (bit 1 clear), so the R16 = 2 pass at 0x9902-0x9906 never runs. The only
  writer of [R16+0x4EA] is 0x992F, and 2238 (0x08BE) is the power-on value of 0x04EC from the init-bits table
  0xBF36 (base 0x400 entries 0xEC:0xBE, 0xED:0x08). In this calibration only bank 1 is written.
- Name: run fuel multiplier vs ECT while Rda.2 (below 475 rpm after crank exit). INFERENCE for
  "after-crank".

## 2. Cranking names for the part and decel reads (0xCF04, 0xCE8A, 0xCEB2, 0xCD5A)

- Call sites (`lookup_details`, `g3-s1`): every read of 0xCF04 in every state returns to 0x9960
  (call 0x995D), the crank-fuel path 0x9935-0x99B5 that runs only when Rda.7 is set (`jb
  B7,Rda,9935` at 0x98DE). FACT.
- Read times: in `g3-s1` the decel and WOT runs read 0xCF04 only up to 0.519 s (the start); the
  part run reads it until 10.287 s. The difference is HSI5: `reset` keeps inputs, so decel and WOT
  had HSI5 running from the start, the part run started it at 10 s.
- `g3-ab10` (fresh idle each, 50 ms samples): RPM step alone: no change. HSI5 start alone or with
  the step: Ra4 reads 0 once, Rbe and 0x0141 go to 0, Rda = 0x84/0xA4 (Rda.7 and Rda.2 set) for
  about 0.15-0.2 s, R94 stays 0 (so not the 0x8107 stall path, which sets R94.7). `g3-ab11`:
  the same event zeroes the unconditional 1 s timers 0x0142 and 0x01D0 and restarts the start
  ECT/ACT sampling (0x0416 8 -> 1, 0x012A 9914 -> 128): the strategy restarts its run-time state
  when HSI5 edges begin. FACT (runs). The census part and decel scripts start HSI5 at 10 s, so their
  0xCF04/0xCE8A/0xCEB2/0xCD5A reads are this restart's crank instants plus the start.
- **Checked: the restart is the software restart 0x5149** (FACT, single-step `g3v-hsi5b`, runs `g3v-hsi5c`,
  `g3v-hsi5e`, `g3v-hsi5f`). Path 0x2B3F -> 0x2B19 -> jump 0x5149: `di`, SP = 0x694, call 0x2032 (clears RAM
  0x0016-0x0691), R2a.5 -> R2a.3/.4, jump 0x2151. The trigger at 0x2B1C-0x2B3F is R2a.5 set and Rc.5 set
  (R0C = 0xE5) and road speed byte 0x04EF > [**0xCFB8**] = 4. In `g3v-hsi5c` 0x04EF went 0 -> 5 at 0.1 s and R2a
  0x34 -> 0x18; a second HSI5 start gave no restart, because R2a.5 was clear. Every run reported zero watchdog
  resets. In `g3v-hsi5f` Rda goes 0x29 -> 0x00 at the RAM clear (pc 0x2040), then to 0x84 at 0x2076 (the
  init-bits walker). In `g3v-hsi5e` 0x8107/0x810A never execute, and 0x80C2 finds Rda.7 already set. So "not the
  0x8107 path" holds; the earlier reasons for it were weak (R94.7 is cleared every pass at 0x80BF, and the
  0x1F00 sentinel is invalid because the strategy writes 0 to 0x1F00 at 0x217B).
- **Checked:** 0x04EC and 0x0417 do not keep their values. Both lie inside the cleared range: 0x04EC is reloaded
  with 2238 from the init table, and 0x0417 is re-sampled from the same ACT input, so they read the same.
- R2a.5 entry (0x2B4B-0x2B88, FACT): Rda.7 clear; Rda.2 clear or Re8.7; 0x020C high byte >= 4; R2a.2; 0x012A
  high byte >= 0x18; R2a.3 clear; road speed <= [0xCFB8] when Rc.5. Then `orb R2a,20` and dispatch through
  [R3a + 0x2DC0]. trace-5 §8 gives the background list this selects; trace-7 §5 the A/B runs.
- So the cranking names hold. The 2500 rpm poke had no effect because the path does not run in
  steady part load; 0x0382 keeps its last crank value (721 in all states). FACT.
- 0x030F (the 0xCF04 column input) is the PIP count since crank start (see §4). Field fix:
  `table.crank_mult.used_when`.

## 3. Pokes with no effect

- 0xC124 has three consumers (FACT, code): column of 0xC223 (0xA0B4); column of the KAM adaptive
  fuel grid (0x9D7F-0x9E12: index = load row (0xC0F8 high byte) x 10 + RPM column, remapped by
  bytes 0xCDE2, cells 0x0694+ and 0x06EA+, 2 x 2 interpolated by 0x78B0 on registers, + 0x80 ->
  0x0750 and 0x074E, adaptive multipliers, 0x0100 = 1.0 (init 0x4805)); column of table 0xD3E8
  (0x6C78, gated by R61.6, RPM x 4 < [0xD34E], 0x03EE; caps Rc7). It had no effect because 0xC223
  is flat (all 80 cells 50) and the KAM cells are neutral on the bench.
  Runs: gradient in 0xC223, then 0xC124 Y = 0 (Y words only): 0x0304 19200 -> 2560, 0x030A 55 ->
  8 (`g3-ab2` E2b). KAM ramp written to 0x0694..0x073F, then 0xC124 Y = 0: 0x074E/0x0750 208 ->
  195, 0x04EA 1862 -> 1745 (`g3-ab2` E3b). FACT. (The trace-3 poke "C124 Y 0" also zeroed X;
  `g3-ab1` E2b shows that run walks off the curve.)
- 0xC9D2 (word curve, flat 128): read only at WOT (`g3-s1`: 362 reads in WOT, none elsewhere).
  Run `g3-ab3`: WOT, Y 128 -> 256: 0x032E/0x0330 25344 -> 50432, 0x04EA 2893 -> 1454, and the
  fuel pulse words 0x0160-0x016B change (diff). FACT: a multiplier on the open-loop λ word at WOT;
  larger λ, less fuel.

## 4. Input variables

| Var | Answer | Label |
|---|---|---|
| 0x0139 | Byte timer, 1/8 s: counts up while Re7.7 (load above 0xD382(RPM)), down while Re7.6; Re7.7 drops when it reaches [0xD326] = 16 (2 s); zeroed below the threshold ([0xD325].0 = 1). Time at high load, capped 2 s. 16 in every running state. | FACT (table 0xBAA1, code 0xB775-0xB7AE, runs) |
| 0x0141 | Byte timer, 1 s, counts while Rda.2 is clear: seconds since crank exit (above 475 rpm). Zeroed by the 0x5149 restart at 10.1 s in the part run (14 at 25 s, 25 in decel, `g3-ab10`). Feeds 0xD092 (spark ceiling row, idle-air column) and 0xCE72 (0xCED2 column). | FACT (table 0xBA80, runs `g3-s1`, `g3-ab7`) |
| 0x012E | Word timer, 1/1024 s, always counting; cleared in the PIP handler (0x6022, 0x644F) and at 0xBC8C. Time since the last PIP: 1023 after 1 s with PIP off, 6139 after 6 s, 0 at part. Readers: 0xA852 (< 0x800 = 2 s: start ISC duty), 0x8C6E (< 0x333), 0x5217 ([0xDC1A]), 0x2F44, 0x3C53, 0xA29A. | FACT (table 0xBAC2, code, `g3-ab7`) |
| 0x0417 | Byte: ACT at start. 0x84A5-0x84E8: for the first 8 samples (0x0416 < 8, after [0xD8C0] of timer 0x012A) ECT and ACT are summed into 0x0410/0x0412; then Ra6 = mean ECT and 0x0417 = mean ACT high bytes, held. 41 in every run (ACT 41 at ad9 560). Row of 0xCEEB via 0xCE3E. | FACT (code, runs) |
| 0x030F | Byte: PIP count since crank start. 0x030E is incremented per PIP (0x60D1-0x60D9, saturating 255); 0x91D7-0x91EE copies 0x030E to 0x030F while Rda.7 (crank) or [0xC7A3] = 0, else holds; R94.7 with 0x0418 <= [0xC7A1] reloads both with [0xC7A2] (0x91B6-0x91D5). 26 after 4 s at 200 rpm, 255 running. Column of 0xCF04 via 0xCE8A. | FACT (code, runs) |

## 5. Unresolved

- Fault slots 0x10/0x21 (EGO switch-rate test) and 0x0A (load ceiling) are slot indices of the 0x4102 recorder;
  their trouble-code numbers need the code table, which was not traced. The test entry (0x3335) was not driven.
- Whether 0x0304 is start or end of injection: the phase path needs cylinder-1 sync (R2e.4), which the bench PIP
  does not give.
- 0x0312 as the delay fraction of the period: code reading only, not run-tested (0x0312 = 31130 = 0 + [0xD356]).
- What the R2a.5 mode is for: the dispatch through table 0x2DC0 was not traced. A test or stationary mode is
  INFERENCE, so it is not named.
- What HSO 9 drives (hardware, UNKNOWN); the output is off while [0xD35F] = 0.

Resolved since the first pass: the restart when HSI5 starts (§2); the batch-3 row and column swap (trace-7 §1 checks
every table read through 0x78A1/0x78B0).

## 6. Check (second pass)

| Claim | Verdict | Evidence |
|---|---|---|
| 0x78B0: R30 column, R32 row; 0xC223 is 8 x 10 with RPM on the columns and load on the rows | Confirmed | 0x78B0 `ml3b R36,R34,R33; ad2b R36,R31`. 0xA0AD gives 0xC124 on 0x00A4 to R30 (>> 4); 0xA0BA gives 0xCD42 on 0x031C to R32; `ldzbw R34,a` at 0xA0C4. `g3v-c223` (cells 1..80, flat normalisers): every case matched cell = row x 10 + column (c5r3 9216, transposed 11264; c0r1 2816 against 512; c7r2 7168 against 15104; c2r6 16128 against 5888) |
| 0x0304 in 1/64 ° on 720 °, 4 ° per cell | Weakened | §1: arithmetic FACT, the degree unit INFERENCE |
| Re2.7 when 0x031E >= 0xC92A(ECT); the old notes had the compare reversed | Confirmed | 0xB7BB `cmpw R38,[0x031E]; jgtu skip; orb Re2,80`; 0xB7DA the same for Rdb.6. `g3v-re27` (0x031E 10594): 0xC92A Y = 0 took Re2 0x19 -> 0x99 within 0.3 s; 0x0140 went 0 -> 2 at 0.3 s and 26 at 3.3 s (1/8 s). The open-loop entry that follows is code reading only (R69 = 0x30 and Rdb = 0x1A already set at part load) |
| 0x0312/0x0314: HSO 9 delay and width, gated by [0xD35F], 62-tick pulse per PIP | Confirmed | `g3v-hso9`: 0x19 -> 0x09 pairs 62 ticks apart, sets 12.0 ms apart (5000 ticks, once per PIP at 2500 rpm). 0xD3AE Y = 200 gave 0x0314 = 252 and 252-tick pulses (Y + [0xD358] = 52). 0x0312 as a delay fraction not run-tested |
| 0xCD5A store writes 0x04EA/0x04EC | Weakened | Only 0x04EA in this calibration (§1) |
| 0x04B0/0x04B2 data flow; slots 0x10 and 0x21 | Confirmed | `g3v-ego` (A/D 11 700/500 every 0.5 s): 0x03C2 = 519, 0x04B2 = 337 (as at 0.3 s); at 5000 rpm 0x04B2 = 162, about half, as cell x 0xF000 / RPM. Bytes at 0x342F: 0d 18 0e 19 0f 1a 10 1b 21 28; 0x40DF sets R2c.1 only on the pass where `djnz R39` reaches 0, 0x4199 clears it at the end of every 0x4102 call. "0x04B0 never read from RAM" is a listing-absence claim (only 0x311F and 0x3166 reference it) |
| Timer rates: 0x0139 1/8 s capped 16; 0x0141 1 s; 0x012E 1/1024 s | Confirmed | `g3v-timers`: 0x0141 14 -> 19 over 5 s; 0x0139 8 at 1.0 s, 16 at 2.5 s (stops at [0xD326]); PIP off 2 s: 0x012E = 2017 |
| The HSI5 restart: cause not traced; not the 0x8107 path; 0x04EC and 0x0417 keep their values | Weakened: cause resolved, detail refuted | §2 |

Also confirmed: 0xC9D2 at WOT with Y = 64 (0.5): 0x032E 25344 -> 12800 and 0x04EA 2893 -> 5730 (`g3v-c9d2`), a
multiplier on the λ word; R2C.1 is the pass/fail input to the fault recorder (read 0x413A, cleared 0x4199).
