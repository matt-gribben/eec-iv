# RUTH (ATAFF) R2, group A: the fuel and air roles traced

Research with runs, 2026-11-27, branch `claude/busy-gauss-4n3rk0` at 8fcb448 (RUTH full build R2,
`emulator/docs/plans/ruth-full-build.md`). Labels: FACT = code bytes or a run; INFERENCE = reasoned,
with what would confirm it; UNKNOWN = not found, bounded by the code. Addresses are `bank:addr`; image
`research/09-calibrations/ATAFF/roms/RUTH.bin`; calibration bases and RAM bases as
`census-method.md` section 1.

Tools, all kept in `tools/`:

- `tools/r2_list.py`: a linear listing through `eec-dis` (built from this tree) that steps over
  the inline arguments (4 bytes after a function lookup, 2 after 8:7A23/7A88/7C08, 7 after 0:43CB),
  names the calibration byte or RAM address of every indexed operand, and marks the lines a run
  executed.
- `tools/r2_timers.py`: decodes the timer table 1:8394 (section 2.1).
- `tools/probes/probe_ruth_r2.rs`: a test to copy into `emulator/tests/`; it runs routine text
  on the engine plant with a step hook that records every executed `bank:pc`, every lookup with
  its input range, and RAM at each 20 ms poll. It reads only; it changes nothing in the module.

Scope: the 111 ledger entries of group A (`tools/r2_partition.py <ledger> A` at 8fcb448). Their
ledger entries now carry the result (name, input, unit where the code decides it, note, `src`).
The entries of other groups were not touched; section 14 lists what they may want from here.

## Summary

1. **111 entries: 45 FACT, 51 INFERENCE, 15 still UNKNOWN** (role or consumer not traced; each
   bounded in section 13). Run 1 does not reach 38 of the 111; runs 2 to 4 reach 5 of those, and 13 of the
   other 33 are shown switched off by RUTH's calibration (the list closes the note).
2. **EGR is not off; a module with blank keep-alive memory holds it off until the barometric
   pressure is learned.** R7C bit 6 is set at power-up when keep-alive memory is lost and cleared
   only by the learn routine 8:3311-8:33F6, which wants a warm, steady part-throttle cruise for
   about 110 s. Run 1 never gives it that. Run 2 does, and then reads the desired EGR table
   3732 times (section 3, section 5). The plant needs no new input for the desired EGR. It needs
   the **EGR pressure feedback** (A/D word 0x036C) for the flow side (1:2088, 1:4A6C, 1:4A9C).
3. **"TP-air ratio" is the inferred barometric pressure**, byte 0x089B in 1/8 inHg: default
   0xD8 = 27.0, limits 14 to 31.5, and the standard 0xEF = 29.875 appears as a constant at
   0:76D8 (section 3). Seven of the group's functions take it as X.
4. **Purge is switched off twice over for the simple strategy and runs at zero flow for the
   other.** 1:3794 = 01 selects the flow-based routines, so 1:4B96 and 1:4BA2 are never called;
   they and 1:4BC6 are flat 0 as well (section 12).
5. **The intake runner control (task 54) opens the runners above about 3275 rpm** at enough
   throttle (function 1:23C4) and drives bit 3 of the output image R9C. On the plant its monitor
   forces the command on from the first throttle opening, because there is no runner feedback
   (section 10).
6. **Desired idle is 725 rpm plus 8 rpm per count** of the adder sum (0:8418-0:8460); the adders
   are ECT, ACT, time at warm idle, time at low supply voltage and the start adder (section 4).
7. **The routine 0:8D93-0:9340 is an exhaust temperature model**, not an idle air controller:
   a steady-state table against RPM and load, multipliers, and filtered states in 1/8 °F that
   gate the warm fuel table, scale the HEGO delay and feed a catalyst protection table
   (section 7).
8. **The open-loop lambda word 0x15CC** is built from an after-start path (reason 4) or a warm
   table (reason 5); the crank fuel word 0x02CA from table 1:34F5 (section 8). The base fuel
   constant, the injector slope and the stoichiometric ratio were **not** traced (section 15).
9. **The timer table 1:8394 is decoded**: 225 timers at 0x16B8-0x17EA with their base (1/1024 s,
   1/8 s, 1 s), direction and the flag that runs them (section 2.1). This settles every
   "timer" input of the group and is useful to the other groups.
10. **Two reading rules** that earlier notes got wrong in places: a short-indexed offset is a
    signed byte (`[Re4+94]` is 0x1314, not 0x1414), and `cmp A,B` sets carry when A is at or
    above B (section 2.4).

## 1. Runs

All on the engine plant with the session's own start (PATS route (c), as `tests/ruth.rs`). None
writes the module's memory or holds a sensor; `hold` is the dyno.

| Run | Routine | What it shows |
|---|---|---|
| 1 | The five segments of `ruth_lookups_over_its_range_match_their_declarations` (-7 °C start, warm-up at 10x, idle, dyno sweep to 6500 rpm, rev limit, drive) | Reach and input range per lookup; coverage of 16876 addresses |
| 2a | 20 °C ambient, engine at 88 °C, start, `hold 2000`, `throttle 15`, 300 s | TP above closed 0x1AFE is under the learn window: R7C stays 0x40, no EGR |
| 2 | The same with `throttle 30`, 400 s | TP 0x35FE: the barometric word moves from 0xD800 to 0xC800 from 100 s, R7C goes to 0 by 120 s, R59 bit 6 sets, the EGR tables are read |
| 3 | Start at 88 °C, idle 30 s, `throttle 50` with holds at 2500, 3000, 3500, 4500, 2500 rpm, idle | Idle state, supply byte, model temperatures, runner command |
| 4 | Start at 88 °C, `throttle 60` with holds at 2500, 3600, 4500, 2500 rpm | The runner request bit against RPM |

The probe's default routine is run 1; the others are its `PROBE_ROUTINES` values as written in
the table (for run 2: `ambient 20;warmup 1;engine-temp 88;start;wait 5;hold 2000;throttle 30;wait 400`).

## 2. Shared mechanisms

### 2.1 The timer table 1:8394 (FACT)

0:7234-0:728F makes three elapsed-time words each pass: R3C = clock ticks x 128 / [Ree], R28 =
R3C / 128 and R2A = R28 / 8, each keeping its remainder (0x036A, 0x036B). 0:729D-0:7323 then
walks the table at 1:8394: groups of a flags byte and a count, each timer optionally followed by
4-byte conditions (flags, mask, RAM address). Flags: bit 1 word (else byte), bit 2 counts down,
bit 5 base R3C, bit 6 base R28, neither R2A; in a condition bit 3 = runs while the masked byte
is zero and bit 4 = another condition follows. Timers lie in table order from 0x16B8. The table
ends at 1:84B0, two bytes before the task table. `tools/r2_timers.py` prints all of it.

Bases by run 2: 0x17CE (copied to Rc8) gains 10 per 10 s, so R2A is 1 s; 0x173A gains 80 per
10 s, so R28 is 1/8 s; R3C is then 1/1024 s (INFERENCE from the / 128).

The timers this group meets:

| Timer | Width, base | Runs | Used by |
|---|---|---|---|
| 0x16C4 | word, 1/1024 s | free; restarted at 8:E9ED | runner transition curves 1:239C-1:23F8 |
| 0x1722 | byte, 1/1024 s | free | step of 0x027A (1:3466) |
| 0x173A | word, 1/8 s | while R5F bit 7 (crank) is clear | 1:21CC, 1:5516 |
| 0x174E | byte, 1/8 s | free; cleared while R64 bit 6 is clear | 1:3B0C, 1:3B34, 1:3ADC |
| 0x175F | byte, 1/8 s | free; restarted at 9:667B | 1:2B0C, 1:2B28 |
| 0x1781 | byte, 1/8 s | while R6F bit 6 | 1:4BA2 |
| 0x1785 | byte, 1/8 s | up while R6D bit 7, down while R6D bit 6 | high-load time (1:3F68) |
| 0x1786 | word, 1 s | free; cleared in crank (0:8267) | 1:39BA |
| 0x1788 | word, 1 s | free; cleared in crank (8:5C11) | EGR delay 1:4AE4 |
| 0x1790 | word, 1 s | free; cleared while ECT is at or below 1:2388 | barometric learn |
| 0x17BB | byte, 1 s | free; cleared while R5F bit 3 is clear | warm flag R56 bit 2, purge |
| 0x17CE (Rc8) | byte, 1 s | while R5F bit 7 is clear | time since start |
| 0x17DC | byte, 1 s | up while R68 bit 1, down while R68 bit 0 | 1:4158 |
| 0x17DD | byte, 1 s | while R6F bit 6 | 1:4B96 |
| 0x17E1 | byte, 1 s | while R54 bit 7 | EGR ramp |
| 0x17E2 | byte, 1 s | up while 0x15C6 bit 0, down while 0x15C6 bit 1 | 1:4B82 |

### 2.2 Temperature bytes (INFERENCE, strong)

Rc5 (ECT) and Rc6 (ACT) are the thermistor curve 1:20C6 / 16. The ledger's thermistor entry
reads that curve as 1/8 °F, so the bytes are **2 °F per count**; trace-1 and trace-3 read them
as 1 °C per count (the CONFLICT in `README.md`). Three things in the ROM decide for 2 °F:

- The EGR multipliers go from 0 to 1.0 between 13 and 16 counts of ACT (1:497C) and between 800
  and 1024 of the word 0x0A7E = ACT x 64 (1:4986): 26 to 32 °F and 25 to 32 °F. As °C these
  would be 13 to 16 °C, which marks nothing; 32 °F is the freezing point.
- The temperature model subtracts 100 counts from ECT (0:8F28-0:8F2B). Ford's exhaust
  temperature model uses ECT - 200 °F (general knowledge, no fetched source).
- The curve itself: 898 at 1.93 V is 112 °F at 1/8 °F, near the real sensor; 56 °C is not
  (`ledger.toml` `function.thermistor` note).

The runs agree (plant at 88 °C, Rc5 = 0x5F = 190 °F) but are not independent: the plant inverts
the same curve under the same reading. What would confirm it: a Ford thermistor table for this
part, or a second code constant with a known physical meaning. This pass set `x_scale = 2`,
`x_unit = "°F"` on group A's ECT and ACT entries only.

The model's states are the bytes shifted: ECT << 8 >> 4, so **1/8 °F** (0x1152, 0x1164, 0x08CA...),
and 0x0A7E = ACT << 8 >> 2, so **1/32 °F** (0:8DD6-0:8DF9).

### 2.3 Other inputs settled here

| RAM | What | Evidence | Label |
|---|---|---|---|
| 0x089A / 0x089B | Inferred barometric pressure, word and high byte, 1/8 inHg in the byte | section 3 | INFERENCE (strong) |
| 0x0264 | TP air as a share of the wide-open TP air at this RPM, 32768 = 1.0 | 8:2F10-8:2F1D reads the TP air table at row 9 into 0x0359; 8:3006-8:301D divides 0x0260 by it. Runs: 0x8000 engine off, 0x24BD idle, 0x5A9B at 2000 rpm and 15 % | FACT |
| 0x1239 | Supply voltage, 16 counts per volt | 0xC8 key on, 0xE3 running (plant 12.5 V, 14.2 V); compared with 1:6700 = 0xA0 at 8:EACF and 9:824F | INFERENCE |
| 0x139B, 0x139C, 0x139D | Inferred manifold pressure, vacuum (barometric less that) and its filtered copy, 1/8 inHg | 8:2CEF-8:2D41, 0:783B-0:7847; run 3: 0x5F/0x79 at idle, 0xCC/0x0C at 2500 rpm and half throttle | INFERENCE |
| Rca | Throttle mode: 0xFF closed (TP at or below 1:482C), 0 part, 1 wide open (TP above 1:494C + 1:4830) | 8:292A-8:2965; runs 2 and 3 | FACT |
| 0x0286, 0x0287 | Idle state (1 = closed-loop idle) and idle cell index | 8:6B60-8:6B76, 8:67B1-8:67D0; run 3: 1 at idle, 0 off idle | FACT (values), INFERENCE (name) |
| 0x10A2, 0x10A5 | Base desired idle (rpm x 32) and the adder sum (8 rpm) | section 4 | FACT |
| 0x120C, 0x120E | Commanded lambda per bank | 9:7937-9:796A | INFERENCE |
| 0x15CC | Open-loop lambda word before the per-bank step | 9:7A6D | INFERENCE |
| 0x133E, 0x1326 | Desired EGR byte (1/8 %) and mass | 8:5DB4-8:5DCC | FACT (path), INFERENCE (unit) |
| 0x1332, 0x133C | Measured EGR mass and rate | 9:6A49, 0:7330-0:737C | INFERENCE |
| 0x036C, 0x133A, 0x08A0 | EGR pressure feedback: A/D word, filtered, learned zero | 9:6903-9:6983 | INFERENCE |
| 0x1152, 0x1154, 0x1164 | Outputs of the exhaust temperature model, 1/8 °F | section 7 | INFERENCE |
| 0x0A7E | Inferred ambient temperature, 1/32 °F | 0:8DD6-0:8DDE, 0:9311-0:9332, 1:4986 | INFERENCE |

### 2.4 Reading rules

- **Short-indexed offsets are signed bytes.** `ldw R24,[Re4+94]` with Re4 = 0x1380 reads 0x1314.
  The base registers were confirmed by run (Rd2 = 0x0280 ... Rec = 0x1780). `r2_list.py` first
  got this wrong; the trace notes have it right. A long-indexed offset (base register byte odd)
  is 16 bits.
- **`cmp A,B` computes A - B.** `jc` is A at or above B (unsigned), `jnc` A below B, `jgtu` A
  above B, `jleu` A at or below B. Checked on run 4: at 8:EB82 `cmpw R3c,R7b; jc` falls through,
  setting the request bit, when TP (R7B) is above the threshold (R3C).

## 3. The barometric pressure and its learn (8:3311-8:33F6)

FACT (code and runs 2a, 2):

- At power-up with R58 bit 7 set (keep-alive memory lost) the routine sets R7C bit 6, clears the
  learn time 0x13EE and loads 0x089A = 1:3785 x 256 = 0xD800 (8:3326-8:3337).
- Each pass it learns only when: ECT above 1:2388 = 0x46 (140 °F), else the 1 s timer 0x1790
  restarts; no TP fault (R7C bit 2); R58 bit 1 clear; the TP air change 0x0262 below 1:238C;
  RPM above 1:2392 = 1000 and below 1:2390 = 3050; TP above closed above 1:2396 = 0x2580 and
  below 1:2394 = 0x8980; load 0x1314 above 1:238E = 0x2000; and 0x1790 above 1:238A = 100 s
  (8:333D-8:338A).
- The learn: 0x0256 = load x 0x77AE / (1:2410(ACT) x TP air 0x0260), filtered into 0x089A with
  1:2386 and limited to 1:2384 = 0x7000 .. 1:2382 = 0xFC00 (8:338C-8:33AE, 8:32E5-8:330B).
- R7C bit 6 clears once the learn time 0x13EE reaches 1:5202 = 0x0140 with no MAF or TP fault
  (8:33B0-8:33D8).

INFERENCE: the value is the barometric pressure in 1/8 inHg. Reasons: it is the ratio of the
measured air to the air the throttle predicts, the quantity a mass-air strategy uses for
altitude; the default 216 = 27.0, the limits 14.0 and 31.5; the constant 0xEF00 = 29.875 at
0:76D8 divided by this byte; and the altitude shape of its consumers (the second EGR table is
used from 24 to 27, the first from 28 up). What would confirm it: Ford's BP documentation for
this strategy family.

Run 2 settles at 0xC800 = 25.0 inHg at sea level. That is the plant's throttle air against
RUTH's TP air table, a point for R5 (section 15).

R7C is the sensor-fault byte the EGR enable tests: bit 7 set at 8:36B0 (ACT path), bit 5 at
8:3888 (ECT), bit 3 at 8:3267 (MAF), bit 2 at 8:47D5 (TP), bit 4 at 0:7A40 (EGR feedback block),
bit 6 as above.

## 4. Idle speed and idle air (0:8139-0:8476, 0:7F63-0:80C0, 8:6C53-8:6D27)

FACT:

- 0:81AA-0:8207: R44 = 1:2262(ECT) (or 1:2272 with R72 bit 2) + 1:2282(ACT) + 1:4158 (when R68
  bit 2) + 1:4B82, limited to 1:48CA = 63.
- 0:820C-0:8281: start adders: 1:37E8 while Rc8 is below 1:37F1; 1:3A20 while the 1 s timer
  0x1786 is below 1:39BA; 1:3A2E on its own gate. The sum goes to 0x10A5 through a filter on
  0x0274 (0:829D-0:82E9).
- 0:82F8-0:831B: 0x10A2 = 1:520A = 0x5AA0 (set B: 1:520C = 0x6400).
- 0:8418-0:8460: desired = 0x10A2 >> 4 + (0x10A5 << 4, limited) in rpm x 2. So the base is
  725 rpm (800 for set B) and one adder count is **8 rpm**. Run 3: 0x10A5 = 2 after 30 s, the
  engine at 0x0BB0 / 4 = 748 rpm against 741 asked.

Per entry:

| Entry | Result | Label |
|---|---|---|
| 1:2262 `idle_rpm_ect` | The ECT adder; 63 counts (504 rpm) at -20 °F, 23 (184 rpm) from 70 to 100 °F, 0 from 160 °F | FACT |
| 1:2272 `idle_rpm_ect_b` | Set B, chosen by R72 bit 2. 8:BA83-8:BA9F sets the bit while the keep-alive word 0x08A4 holds a count and its complement; 8:BA63-8:BA7C counts it to FF/00. 0x08A4 = 0 in every run. What loads the first pair was not found | INFERENCE (a limited-count idle set); gate FACT |
| 1:4158 `f_4158` | Adder against the 1 s timer 0x17DC, which runs while R68 bit 1: ECT above 150 °F, closed throttle, RPM below 800, R73 bit 4 clear (0:71B8-0:71E9). 0 to 120 s, 16 rpm from 140 s. Reached in runs 2 and 3 | FACT |
| 1:4B82 `f_4b82` | Adder against the 1 s timer 0x17E2, which runs up at closed throttle while the filtered supply byte 0x1107 is below 0xBC (11.75 V) and down once it is back above 0xC9 (12.56 V) (0:813A-0:818D). Up to 120 rpm after 180 s | FACT (path), INFERENCE (volts) |
| 1:39BA `f_39ba` | How long the start adder 1:3A20 lasts, against the start temperature byte 0x122C: 10 s, 30 s at 0 | FACT; the writer of 0x122C is open |
| 1:2D1C, 1:2CFC | Terms of the idle speed control summed at 8:6D23: against the RPM error 0x0284 and against its change 0x1370 - 0x0284 | INFERENCE |
| 1:3B0C, 1:3B34 | Weights against the time since R64 bit 6 set, of the idle air adder 0x109A = 1:3AF4(RPM) x weight + 1:3B1C(ACT) x weight (0:7F89-0:801E). R64 bit 6 comes from 8:CC7C-8:CCAA: the timer 0x171C (runs while R71 bit 6) past 1:3804, in a block that also drives R6A bit 6 and the output bit R9E bit 2 with a wide-open cut-out. Not reached: R71 bit 6 is never set | INFERENCE (air conditioning) |
| 1:3AC0, 1:3ADC | The alternative to 1:3B1C when 1:373D is non-zero; 1:373D = 00 | FACT (off) |
| 1:3B5C, 1:3B70 | Read only when 1:36F1 is non-zero (0:8055, 0:808B); 1:36F1 = 00 | FACT (off) |
| 1:4B38, 1:4B50 | In the gear-indexed idle block 8:6880-8:69FD, never entered; both flat 0 | FACT (no effect) |

The idle air sum is 0x109E = R30 + 0x109A + 0x1306 + 0x1304 + 0x1302 (0:7F6B-0:7F83). 0x1306 is
1:2D3C of the time 0x16D2 plus 1:37FE while R57 bit 4 is set (0:8024-0:804F); R57 bit 4 is set
at 8:445F-8:447F from the word 0x02DC against 1:6488. It **is** set in the runs (0x02DC = 0x8000).
That entry belongs to another group; it looks like the power-steering pressure input reading
mid-scale on the plant.

## 5. EGR (8:5C0E-8:5E2C, 9:6892-9:6AC4)

FACT (code; run 2 for the desired side):

- **Enable**, R59 bit 6 (8:5C6C-8:5CC2). Off when any of: R8C bit 1; 1:2611 non-zero (00);
  1:483E = 2 (01); closed throttle (Rca bit 7); 0x0744 bit 1 (TP above 1:386E(RPM) + 1:3724,
  flat 32000 + 0x500); the part-throttle timer 0x17B0 above 1:483F (0xFF); 0x07B9 bit 5;
  cranking; R70 bit 0; any of R7C bits 7 to 2; or the 1 s timer 0x1788 below 1:4AE4 x 8.
  1:2612 non-zero or Raf bit 3 force it on.
- In run 1 the only gate that never opens is R7C bit 6 (section 3). In run 2 it opens at about
  110 s and 8:5CB0-8:5DB4 runs.
- **Desired EGR** (8:5CFD-8:5DCC): row = 1:2224(load), column 0x1344 (written 8:4D76).
  D = [1:499A cell x 1:4942(barometric) / 128 + 1:49EA cell x 1:4970(barometric) / 128] x
  1:4964(ECT) x 1:497C(ACT) x 1:4986(0x0A7E) x 8, x 0x17E1 / 1:483B (a ramp after enable while
  the start temperature is at or below 1:36EC), limited to 1:4ACC(0x0264), x 1:483C x 2 +
  1:483D -> 0x133E. Each table has an altitude adder table (1:2C5B, 1:2CAB) scaled by 1:4D24 -
  0x1454, which is 0 here. 0x1326 = air per event x D / (800 - D).
- In run 2 the desired EGR is 5, then 2, then 0: the load rises to 0.60 (row 6), where both
  tables are 0, and the barometric value 25.0 inHg selects the second table (1:4942 gives 0
  below 27).
- **Feedback** (task 51, 9:6892-9:6AC4): the A/D word 0x036C is filtered into 0x133A, its zero
  learned into the keep-alive words 0x08A0 (at closed throttle) and 0x08A2 (in crank); the
  difference, scaled, is the pressure word 0x1336. 1:4A6C(2 x 0x1336) x 1:2088(barometric) is the
  measured flow 0x1332; 1:4A9C(0x1326) is the pressure the desired mass should give; the error
  0x132C and the output word 0x1334 follow (9:6A75-9:6ABF). 0:7330-0:737C turns the flow into the
  rate bytes 0x133D/0x133C, which reduce the TP air (table 1:24FE) and scale the exhaust
  temperature (1:3BE8).

INFERENCE: 0x036C is a delta-pressure feedback EGR sensor (internal A/D channel 7 by
`ATAFF-v4r.md` line 89). It reads 0x8000 in every run, so 0x1336 never rises above 0 and the
three flow functions are not reached. What would confirm the sensor type: the pin map (group C).

Not resolved: the timer test at 9:6A03-9:6A0B (0x1754 against 1:261E) is read in the opposite
sense at 9:68C8; which state of 0x1754 the flow path needs was not followed.

## 6. Adaptive fuel cells (0:9A09-0:9A97, 0:9B73-0:9BA2)

FACT: 0:9A09-0:9A15 steps a random word at 0x035A (x 0x205 + 0x81). 1:2182(RPM) + 0x80 + a
random byte gives the column 0x1234 (0 to 9); 1:2162(load) (or 1:219E(air per event) when
1:263C is non-zero; it is 00) gives the row 0x1235 (0 to 7). At closed-loop idle (0x0286 = 1,
with 1:264E = 01) the row is 8 and the column is the idle state 0x0287. 0:9B73-0:9BA2 uses
row x 10 + column to index the sign table 1:2DE1 and the keep-alive table at 0x0B00. So the two
functions are the normalisers of a 10 x 9 adaptive fuel table, with dither between cells.

## 7. The exhaust temperature model (0:8D93-0:9340)

INFERENCE for the role, FACT for the paths. The census placed these 15 functions and table
1:3D72 in "the idle routine 0:8EAA"; nothing in it touches idle air.

- 0:8D93-0:8E09: at power-up with keep-alive memory lost (R58 bit 7), the states load from the
  sensors: 0x0A7E = ACT x 64, 0x08D0 = 0x08D2 = ACT x 16, 0x08CC = 0x08CA = 0x1160 = ECT x 16.
  With memory kept and ACT and ECT 1:2662 = 6 counts or more apart, 0:8E0B-0:8E9D instead cools
  each state toward ambient by 1:3D96(-(engine-off time 0x08E8 x 4 / a constant from 1:266A)).
  The second path is not reached: every run starts with blank memory.
- 0:8EAA-0:8F82: steady-state temperature = table 1:3D72 (columns 1:6370 RPM, rows 1:638C
  load) x 1:3BD4(0x118B) x 1:3BE8(EGR rate) + 1:3BF6(air) x (ECT - 100) / 4, weighted by the
  byte 0x0796 against (ECT + ACT) -> 0x1184. 1:3BC0(0x02B6) scales it into 0x1160.
- Two chains of filtered states follow, each through the filter 0:934C with a gain against air
  per event:

| Curve | Site | Serves |
|---|---|---|
| A 1:3C12 | 0:8FB0 | gain of state 0x08CA |
| B 1:3C62 | 0:8FEF | scales (0x08CC - ambient) into the loss 0x1174; 0x1170 = 0x08CA - 0x1174 |
| C 1:3C3A | 0:9019 | gain of state 0x08CC |
| D 1:3C7E | 0:90BD | 0x1188 and 0x1162 |
| E 1:3C9A | 0:90FB, 9:7C21 | 0x1156 |
| F 1:3CDE | 0:9153 | gain of state 0x08D0 |
| G 1:3D06 | 0:91AC | gain of 0x1166; 0x1164 comes from 0x08D0 and 0x1166 (0:91BF-0:91D0) |
| H 1:3D56 | 0:91E9 | 0x1176 and 0x1172 |
| I 1:3D2E | 0:9228 | gain of state 0x08D2 |

- The first chain ends in **0x1152** (0:9094), the second in **0x1154** (0:92A3); 0x1164 is in
  the second.
- Consumers: 0x1152 is X of the HEGO delay multiplier 1:2290 and must pass 1:25E6 = 6800
  (850 °F) before the warm fuel flag R69 bit 5 can set (9:6CB8); 0x1154 gates the rear-sensor
  block (8:4FEE); 0x1164 is the row of the protection table 1:3EB4; 0x0A7E is X of the EGR
  multiplier 1:4986.
- Run 3, read as 1/8 °F: 0x1152 is 330 °F at 6 s, 709 °F after 30 s of idle and 1532 °F at
  4500 rpm; 0x1164 is 256 °F after 30 s of idle and 1584 °F at the end of the sweep.

Reasons for the reading: a steady-state table against RPM and load corrected for spark, EGR,
lambda and coolant, then first-order states with flow-dependent gains, a soak decay over the
engine-off time, a threshold of 850 °F before closed-loop style fuel, and a table that enriches
against the hotter state. That is the shape of Ford's inferred exhaust and catalyst temperature
model (general knowledge, no fetched source). Which state is the sensor, the flange gas or the
catalyst bed is not decided. What would confirm it: the writers of 0x118B's two words (spark,
group B) and of the byte 0x02B6 (93 to 128 in the runs, read here as lambda x 128).

## 8. Open-loop and crank fuel (9:6C0E-9:6D5C, 9:7030-9:70FF, 9:780E-9:7B20)

FACT (paths):

- 9:7934-9:796A: 9:7970 builds the open-loop word 0x15CC with a reason in R2A, then 9:7A72 runs
  once per bank and 0:43CB stores 0x120C and 0x120E.
- **After-start path, reason 4** (9:797A-9:79F5): (high byte of 0x06D5 x 1:35A4(ACT) x 4) -
  cell of 1:363E (column 1:233C of the start-temperature blend, row 1:21CC of the time since
  start), x 0x06D4 x 0x027A x 1:359C. 0x06D5 is the cell of 1:33C6 (temperature blend x load).
- **Warm path, reason 5** (9:79F7-9:7A63), when R69 bit 5 and R56 bit 2 are set: cell of 1:35EE
  (1:35BE RPM x 1:35D6 load) x 1:35B0(ECT) x 1:35A4(ACT) x 0x06D4 x 0x027A x 1:359C.
- R69 bit 5 (9:6CB8-9:6CE5): 0x1152 above 1:25E6 and the time since start 0x173A above
  1:5516(start temperature 0x02DF): 15 s hot, 150 s at 0 counts. R56 bit 2 (9:6CE8-9:6D15): ECT
  at or above 1:25E1 = 160 °F for longer than 1:25E2 = 0 s.
- 0x06D4 (9:785F-9:792F): 0x80; 1:352C(RPM) at closed throttle; 1:3544(RPM) at wide-open
  throttle when 0x1020 is at or above 1:352A; or, with R69 bit 1, 1:3564(RPM) x 1:4942(barometric)
  + 1:3580(RPM) x 1:4818(barometric).
- **R69 bit 1 cannot set in this calibration**: 9:6D4A-9:6D53 wants the high-load timer 0x1785
  at or above 1:32D8 = 40, and 0:7207-0:7214 caps that timer at 1:3EE6 = 16. So 1:3564, 1:3580
  and 1:4818 are off.
- 0x027A is a multiplier that steps 1 toward 0x0100 each time the timer 0x1722 passes
  1:3466(ECT) (9:70C8-9:70FB). Its start value 1:3362(ECT) is loaded only at 9:70BD, inside the
  branch for transmission types 4 and above (1:36F4 = 02). 0x027A = 0x0100 in runs 1 to 3, so
  1:3362, 1:3466 and 1:3474 do nothing in RUTH.
- 9:76A5-9:76FB (fuel per bank): 1:33A2(ECT) -> 0x06DA replaces 0x40 as a multiplier while
  underspeed (R5F bit 2) is set.
- **Crank fuel** (9:6C15-9:6C4E), in crank with TP above closed below 1:3E48: 0x02CA = cell of
  1:34F5 (columns 1:3E4A of 0x02D0, rows 1:3E6A of the temperature blend 0x06D7) x
  1:32CA(barometric) x 0x06DD x 1:34C8(ECT).
- **Protection** (9:7A72-9:7B20, per bank): with 1:3483 = 0 and the byte 0x0789 = 0, the cell of
  1:3EB4 (columns 1:63C2 ECT, rows 1:63DA of 0x1164), limited by 1:3E8A and 0x0778, is
  subtracted from 0x15CC. 0x0789 counts up at 0:29DB and is cleared at 9:741F; it is 0xFF in
  every run.

INFERENCE: 0x15CC is the open-loop lambda (the after-start table subtracts, the protection table
subtracts, the per-bank results are named in the purge code as the commanded lambda); 0x02D0 is
the count of PIP edges in crank (0 to 41 in the cold crank of run 1, 6 after a warm start; the
breakpoints 7, 13, 25, 49, 61 look like a count). What would confirm the cell units: the
division at 9:76C4-9:76FB traced to the injector pulse (section 15).

## 9. HEGO entries

| Entry | Result | Label |
|---|---|---|
| 1:2290 `hego_delay_mult2` | X = 0x1152, the first chain of the temperature model. Flat 64 (x 1.0) | FACT (input), INFERENCE (unit) |
| 1:2E9C `hego_bias_b1` | As the trace has it; reached 1598 times in run 1. The cell scale is not decided by this code | INFERENCE |
| 1:2F3C `t_2f3c` | Off: both sites sit behind `cmpw R77,[1:48FE]; jleu` with 1:48FE = 0xFFFC (8:4FCE), and behind 1:273A = 0. The routine is not entered in any run | FACT (off) |
| 1:2FAC `hego_delay_alt` | Needs 0x1577 bit 7, written only in the monitor block 8:D08F-8:DC2D; never set in the runs | UNKNOWN (which test), bounded |

## 10. The intake runner control (task 54, 8:E98F-8:EC3E, 8:F013)

FACT:

- 8:EAFD-8:EBA0: R28 = RPM + 1:235E x a rate term (1:235E = 0, so RPM), stored 0x15BE.
  0x15BA = 1:23C4(R28), 0x15BC = 1:23C4(R28 + 1:2354). TP above closed over 0x15BA sets R44
  bit 7 (stored 0x1143); it clears when TP is below 0x15BC and below 0x15BA - 1:234E.
- 1:23C4: 65472 up to 3200 rpm, 19200 at 3275, 12800 at 3500, 11200 from 5000. So the request
  appears from about **3275 rpm** with TP above closed over 19200, falling to 11200.
- 8:EBF1-8:EC2E: the command R45 bit 1 (stored 0x1140) is set when R44 bit 7 is set, or when
  the monitor state 0x15C4 has bit 1 (forced on), and held clear when 0x15C4 has bit 0, in crank
  or with a fault word 0x0942/0x0944 bit 7.
- 8:F013-8:F030: with 1:2358 = 00, R9C bit 3 = the command bit. R9C is an output image byte
  (read 8:2977, written 8:2A0B).
- 8:EA3B-8:EA6D: while the command is clear, 0x1653 = 0x1654 = low byte of 1:239C(t) and
  0x15C2 = 1:23E0(t); while set, 1:23B0(t) and 1:23F8(t). t is the timer 0x16C4 (1/1024 s),
  restarted when the command changes. So 0x1653 moves 0 -> 128 in 154 counts after actuation
  and 128 -> 0 between 205 and 307 counts after release; 0x15C2 moves 0x8000 <-> 0xC000.
  In monitor states 1 to 4 fixed values are written instead (state 2: 0x80, 0x80).
- 0:8C9F-0:8D26: 0x1653 and 0x1654 weight three spark adder tables (1:47B0, 1:47CE, 1:47EC) into
  0x1656, 0x1658, 0x165A; 8:59EE reads 0x15C2 in the fuel routine.

Runs 3 and 4: for the first 6 s (idle) the command is clear and R9C bit 3 = 0. At the first
throttle opening 0x1141 gains bit 6, 0x15C4 becomes 2, and the command and R9C bit 3 stay set for
the rest of the run, at every speed; 0x15C0 = 2 writes 0x80 to the weights. The request bit
itself behaves: clear at 2500 rpm, set at 3600 and 4500 rpm (TP 0x6C62 against 0x3197, 0x2DD4).

INFERENCE: the commanded state (R9C bit 3 = 1) is "runners open": it is asked for at high speed
and throttle. Which pin R9C bit 3 reaches and which level moves the actuator is hardware
(UNKNOWN here; group C has the output map). The monitor forces the output because the plant
returns no runner position (the monitor reads one input, `README.md`).

## 11. Air charge (8:2C70-8:2D92, 8:2F10-8:2FD0, 0:3402-0:3462)

| Entry | Result | Label |
|---|---|---|
| 1:3108 `t_3108`, 1:30D8 `t_30d8`, 1:305C `f_305c` | 0x1513 = cell(1:3108); 0x0340 = cell(1:30D8) x 1:305C(barometric) >> 5. The air sample routine forms R97 = 0x034A x R8B / (0x1513 x R8B + 0x0340 x 256) (0:3421-0:3462): the slope and intercept of the manifold filling model against RPM | INFERENCE |
| 1:302E `f_302e`, 1:315A `tpair_corr_weight` | X = 0x1454 (through its copy 0x1474). 0x1454 is written only at 8:E796 when 1:4D32 is non-zero; 1:4D32 = 00 and the word is 0 in every run. 1:302E is flat 0 as well | FACT (off) |
| 1:3138 `f_3138` | 0x0356 = 0x200 + Y(ACT) + 1:3144(ECT); 0:3402-0:340A multiplies the charge word 0x0302 by it >> 9 | INFERENCE (temperature correction) |
| 1:24FE `tp_air_sub` | Cell x EGR rate 0x133C / 10 x 64, subtracted from the TP air (8:2F26-8:2F4E). The rate is 0 in every run | FACT |
| 1:2562 `t_2562` | Cell (columns: idle-air output 0x0172; rows: 0x0264) -> 0x025E; 0x025C = its share per intake event. No reader of either word was found | UNKNOWN (consumer) |

The same routine writes the inferred manifold pressure 0x139B and vacuum 0x139C from 1:3108's
cell, the air charge R8B, 1:2410(ACT) and the EGR rate (8:2CEF-8:2D41).

## 12. Purge (9:8211-9:8239, 9:82D2-9:8360, 9:8649-9:8B00)

FACT:

- 9:8212: `cmpb R0,[1:3794]; je 8227`. 1:3794 = 01, so the flow-based routines run (9:83D7,
  9:84B4, 9:84FD, 9:8649, 9:8BA5) and the simple routine 9:82D2 is never called (not executed in
  any run).
- In 9:82D2 the duty is 1:4BC6(air per event) x 1:4B96(0x17DD) x 1:4BA2(0x1781); 1:4BC6 is
  flat 0, which jumps past the other two (9:8315-9:8318), and both of them are flat 0.
- In 9:8649: 0x16A2 is the mean of the banks' commanded lambda 0x120C/0x120E; 1:4C96 or 1:4CB2
  give the gain 0x16A6 (both flat 655). 1:4C1E and 1:4C3A give the steps 0x1514 and 0x1516 that
  raise and lower the ramp word 0x111C (9:8960-9:899C). 1:4C56 or 1:4C76 give the flow request
  R42 when R60 bit 4 is set, bit 4 of 0x16AA is clear and the warm timer 0x17BB is above
  1:663E = 25 s (9:89A0-9:89DE); not reached in runs 1 to 3. Table 1:4CCE (all cells 128, row
  from 1:4BFE, flat 0) multiplies the flow (9:8ACF).

INFERENCE: the names "ramp" and "flow request"; the purge output itself and R6F bits 5 to 7 were
not followed. In the runs 0x1112 (the flow word) is non-zero only for one sample (run 3, 36 s)
and 0x111C stays 0.

## 13. Thresholds, flags and the blocks left open

| Entry | What is known | Label |
|---|---|---|
| 1:5516 `t32_fn_5516` | Section 8: the delay before R69 bit 5 | FACT |
| 1:3F68 `load_thr_rpm_r6d` | Load above Y sets R6D bit 7, else bit 6; they run the high-load timer 0x1785 up and down, capped at 16 (0:71F2-0:721A) | FACT |
| 1:494C `tp_rpm_threshold` | The wide-open TP threshold (section 2.3, Rca) | FACT |
| 1:2B0C, 1:2B28 | The 1/8 s delay after R73 bit 4 changes before R66 bit 2 sets; R73 bit 4 on the manual side follows the idle state 0x0286 (9:65FD-9:6678). Set B needs R6D bit 1 = 0x150E bit 6 | INFERENCE |
| 1:4A3A, 1:4A44 | 0x13A4 = 1:4A44(air) x 0xEF00 / (barometric x 128) / 2 (0:76BE-0:76EA), read at 0:7720 and 0:7825 | INFERENCE (pressure correction); what 0x13A4 is compared with is open |
| 1:32FA, 1:3316, 1:3346 | Load thresholds that set R68 bit 7, R60 bit 7 (then R68 bit 6) and R60 bit 6 | UNKNOWN (consumers) |
| 1:36C0 | TP threshold, flat 32000, sets 0x03AB bit 7 | UNKNOWN (consumer) |
| 1:2C4F, 1:2C45 | X is the filtered manifold vacuum 0x139D; the block 0:7400-0:7930 around them tests R8A/R8B and the fault word 0x0744 | UNKNOWN (what it monitors) |
| 1:2D5C, 1:2D74, 1:2D98, 1:2DB0, 1:2DC8 | The evaporative-system block 8:7F24-8:8A00; the last three are not reached | UNKNOWN (monitor, group C) |
| 1:2AE8, 1:2BE4 | Both feed 9:81F7. 1:2BE4 **is** reached (3116 lookups in run 1): 9:80D6 takes its path whenever R5C bit 0 is clear; the trace's "switched off by 1:2602" was wrong | UNKNOWN (9:81F7 not followed) |
| 1:2FAC | Section 9 | UNKNOWN |
| 1:2562 | Section 11 | UNKNOWN (consumer) |

## 14. Corrections to earlier notes, and points for the other groups

- `trace-1.md` G1: the outputs are the adaptive cell indexes, not "terms"; the census name
  "idle routine 0:8EAA" is the temperature model.
- `trace-1.md` C4: 1:2BE4 is not switched off (section 13).
- `README.md` "CONFLICT, temperature unit": this note argues for 2 °F per count (section 2.2).
  Group A's entries were changed; the ECT and ACT axes and entries of groups B, C and D still
  say °C.
- Every entry whose X is the byte 0x089B ("TP-air ratio") is against barometric pressure.
- Group B: 0x1653/0x1654 are the runner weights of the spark adders at 0:8C9F; 0x1454 (task 73,
  off) is the row input of the air charge tables; the words 0x029E and 0x121E feed the model's
  spark multiplier.
- Group C: R9C bit 3 is the runner command; R9E bit 2 is driven by the block at 8:CC7C-8:CD20
  with R71 bit 6 as its request; 0x036C is the EGR feedback; 0x02DC against 1:6488 sets R57
  bit 4, which adds idle air and is set on the plant.

## Proposed new entries

```toml
[ram.baro]
name   = "Inferred barometric pressure"
addr   = "0x089B"
width  = "byte"
signed = false
scale  = 0.125
unit   = "inHg"
label  = "INFERENCE"
src    = "r2-fuel-air.md section 3: high byte of the keep-alive word 0x089A, learned at 8:3311-8:33F6; default 1:3785 = 0xD8"

[ram.baro_not_learned]
name  = "Barometric pressure not learned"
addr  = "0x007C"
bit   = 6
label = "FACT"
src   = "r2-fuel-air.md section 3: set 8:3329 with keep-alive memory lost, cleared 8:33D5; holds EGR off at 8:5CAA"

[ram.throttle_mode]
name   = "Throttle mode (0xFF closed, 0 part, 1 wide open)"
addr   = "0x00CA"
width  = "byte"
signed = true
scale  = 1
unit   = ""
label  = "FACT"
src    = "r2-fuel-air.md section 2.3: 8:292A-8:2965; runs 2 and 3"

[ram.time_since_start]
name   = "Time since start"
addr   = "0x00C8"
width  = "byte"
signed = false
scale  = 1
unit   = "s"
label  = "FACT"
src    = "r2-fuel-air.md section 2.1: the register copy of timer 0x17CE (0:7295, 0:7329), 1 s base, runs while R5F bit 7 is clear; run 2"

[ram.idle_base_rpm]
name   = "Desired idle, base"
addr   = "0x10A2"
width  = "word"
signed = false
scale  = 0.03125
unit   = "rpm"
label  = "FACT"
src    = "r2-fuel-air.md section 4: 0:831B from 1:520A (set B 1:520C); >> 4 gives rpm x 2 at 0:8418"

[ram.idle_adder]
name   = "Desired idle adder sum"
addr   = "0x10A5"
width  = "byte"
signed = false
scale  = 8
unit   = "rpm"
label  = "FACT"
src    = "r2-fuel-air.md section 4: 0:82A8/0:82E9; << 4 in rpm x 2 at 0:843A"

[ram.idle_state]
name   = "Idle state (1 = closed-loop idle)"
addr   = "0x0286"
width  = "byte"
signed = true
scale  = 1
unit   = ""
label  = "INFERENCE"
src    = "r2-fuel-air.md section 2.3: 8:6B60-8:6B76; run 3"

[ram.supply_volts]
name   = "Supply voltage"
addr   = "0x1239"
width  = "byte"
signed = false
scale  = 0.0625
unit   = "V"
label  = "INFERENCE"
src    = "r2-fuel-air.md section 2.3: 0xE3 at the plant's 14.2 V; limits 1:48CC, 1:48CD, 1:6700"

[ram.rel_tp_air]
name   = "TP air relative to wide-open air"
addr   = "0x0264"
width  = "word"
signed = false
scale  = 0.000030517578125
unit   = ""
label  = "FACT"
src    = "r2-fuel-air.md section 2.3: 8:3006-8:301D"

[ram.egr_desired]
name   = "Desired EGR"
addr   = "0x133E"
width  = "byte"
signed = false
scale  = 0.125
unit   = "%"
label  = "INFERENCE"
src    = "r2-fuel-air.md section 5: 8:5DB4; 800 = 100 % at 8:5DC0"

[ram.egr_enabled]
name  = "EGR enabled"
addr  = "0x0059"
bit   = 6
label = "FACT"
src   = "r2-fuel-air.md section 5: 8:5CBD/8:5CC2; run 2"

[ram.egr_feedback]
name   = "EGR pressure feedback (A/D)"
addr   = "0x036C"
width  = "word"
signed = false
scale  = 1
unit   = ""
label  = "INFERENCE"
src    = "r2-fuel-air.md section 5: 9:6903-9:6983"

[ram.exhaust_temp]
name   = "Inferred exhaust temperature"
addr   = "0x1152"
width  = "word"
signed = true
scale  = 0.125
unit   = "°F"
label  = "INFERENCE"
src    = "r2-fuel-air.md section 7: 0:9094; run 3"

[ram.catalyst_temp]
name   = "Inferred catalyst temperature"
addr   = "0x1164"
width  = "word"
signed = true
scale  = 0.125
unit   = "°F"
label  = "INFERENCE"
src    = "r2-fuel-air.md section 7: 0:91D0; run 3"

[ram.open_loop_lambda]
name   = "Open-loop lambda word"
addr   = "0x15CC"
width  = "word"
signed = false
scale  = 1
unit   = ""
label  = "INFERENCE"
src    = "r2-fuel-air.md section 8: 9:7A6D; scale not traced"

[ram.runner_request]
name  = "Intake runner open request"
addr  = "0x1143"
bit   = 7
label = "FACT"
src   = "r2-fuel-air.md section 10: 8:EB87/8:EBA0; run 4"

[ram.runner_command]
name  = "Intake runner command (output image R9C bit 3)"
addr  = "0x009C"
bit   = 3
label = "FACT"
src   = "r2-fuel-air.md section 10: 8:F021/8:F029"

[scalar.idle_base]
name      = "Desired idle, base"
addr      = "1:0x520A"
width     = "word"
signed    = false
scale     = 0.03125
unit      = "rpm"
reference = 23200
label     = "FACT"
src       = "r2-fuel-air.md section 4: 0:82F8 -> 0x10A2; 725 rpm"

[scalar.idle_adder_limit]
name      = "Desired idle adder limit"
addr      = "1:0x48CA"
width     = "byte"
signed    = false
scale     = 8
unit      = "rpm"
reference = 63
label     = "FACT"
src       = "r2-fuel-air.md section 4: 0:81E9, 0:8207"

[scalar.purge_strategy]
name      = "Purge strategy select (1 = flow based)"
addr      = "1:0x3794"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 1
label     = "FACT"
src       = "r2-fuel-air.md section 12: 9:8212"

[scalar.baro_default]
name      = "Barometric pressure default"
addr      = "1:0x3785"
width     = "byte"
signed    = false
scale     = 0.125
unit      = "inHg"
reference = 216
label     = "INFERENCE"
src       = "r2-fuel-air.md section 3: 8:3332"

[scalar.high_load_time_gate]
name      = "Hot high-load lambda: high-load time needed"
addr      = "1:0x32D8"
width     = "byte"
signed    = false
scale     = 0.125
unit      = "s"
reference = 40
label     = "FACT"
src       = "r2-fuel-air.md section 8: 9:6D4E; above the timer's cap 1:3EE6 = 16, so the branch is off"

[scalar.runner_polarity]
name      = "Intake runner output polarity"
addr      = "1:0x2358"
width     = "byte"
signed    = false
scale     = 1
unit      = ""
reference = 0
label     = "FACT"
src       = "r2-fuel-air.md section 10: 8:F018"
```

A timer block is not proposed as entries: `tools/r2_timers.py` prints the 225 timers, and the
ledger format has no kind for a conditional timer. If one is wanted, a `[timer]` kind holding
address, width, base and the run flag would carry it generically.

## Still open

1. **Fuel scaling.** The base fuel constant, the injector slope and offset, and the
   stoichiometric ratio were not traced. The anchor is 9:76A5-9:76FB: fuel per bank
   [R26+0x032A] = 0x06BE x (0x40 or 0x06DA) x the adaptive cell [R26+0x0890] x 0x06B6 /
   (commanded lambda [R26+0x120C] + trim [R26+0x159A]). The writers of 0x06B6 and 0x06BE and the
   step from that word to the injector time are the next trace.
2. **Transient fuel** was traced in trace-1 and has no open entry in this group; it was not
   looked at again.
3. **Units not decided by this pass**: the cells of the open-loop tables (0x15CC's scale), the
   HEGO bias cell, the desired EGR cell before its factors, air per event 0x0170, the idle
   control terms 0x1372/0x1374.
4. **Writers not found**: the start temperature bytes 0x122C and 0x02DF; the keep-alive pair
   0x08A4 that selects set B; the byte 0x0796 and the lambda byte 0x02B6 of the temperature
   model; the word 0x0366; the conditions at 9:73F2-9:741C that clear 0x0789.
5. **The 15 UNKNOWN entries** of section 13.
6. **R5 (plant against the ROM)**: the barometric learn settles at 25.0 inHg at sea level, so
   the plant's throttle air is about 16 % under RUTH's TP air table at 2000 rpm and 30 %
   throttle. With that value the first EGR table is weighted 0 and the altitude table 1.0. The
   throttle model or the TP scale should be checked before EGR flow is believed.

### Plant inputs R4 must add to reach what is unreached

| Input | Reaches | Why it is needed |
|---|---|---|
| EGR pressure feedback (A/D word 0x036C, internal channel 7): a voltage that follows the valve command | 1:2088, 1:4A6C, 1:4A9C; a non-zero EGR rate for 1:24FE and 1:3BE8 | The word reads 0x8000 always, so the measured flow is 0 |
| Intake runner position feedback that follows R9C bit 3 | 1:23B0, 1:23F8, and the normal use of 1:239C, 1:23E0 | Without it the monitor state 0x15C4 = 2 forces the command on |
| An air conditioning request (the input behind R71 bit 6) | 1:3B0C, 1:3B34 | R64 bit 6 is never set |
| Keep-alive memory kept across a key-off, and an engine-off time | 1:3D96 (soak decay); EGR without the 110 s learn | Every run starts with R58 bit 7 set |
| No new input, a longer routine: a warm cruise at 1000 to 3050 rpm, TP above closed 0x2580 to 0x8980, for 120 s or more | The EGR desired side: 1:499A, 1:4970, 1:4986, 1:4ACC (and 1:4158 with 140 s of warm idle) | Run 1 never holds the learn window |
| The evaporative leak test's inputs (fuel tank pressure; group C to say which) | 1:2D98, 1:2DB0, 1:2DC8 | The test does not start |
| A downstream oxygen sensor is **not** needed | 1:2F3C stays off | Off by 1:48FE and 1:273A |

Not reachable on RUTH's calibration whatever the plant does (FACT): 1:219E (1:263C = 00);
1:3AC0, 1:3ADC (1:373D = 00); 1:3B5C, 1:3B70 (1:36F1 = 00); 1:3564, 1:3580, 1:4818 (timer cap);
1:4B96, 1:4BA2 (1:3794 = 01); 1:2F3C (1:48FE); 1:4B38, 1:4B50 (the automatic idle block; flat 0).
Reachable only with inputs outside the engine: 1:2272 (the keep-alive pair 0x08A4), 1:2B28 and
1:3474 (0x150E bit 6), 1:2FAC (0x1577 bit 7), 1:3EB4 with 1:63DA (0x0789 cleared), 1:2C45,
1:4C56, 1:4C76.
