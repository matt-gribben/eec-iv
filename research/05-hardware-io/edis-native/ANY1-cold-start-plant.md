# ANY1 (58665f2f): the three checks the cold-start plant moved, traced

Research with runs, 2026-11-27, branch `eecv-v4` at 3752246 (HEAD below), against `main` at bb48a9f
(the tree before the cold-start plant) and the commits between (4effc30, b7a459f, 69cffbe, ae9b449).
Labels: FACT = code bytes or a run; INFERENCE = reasoned (with what would confirm it); UNKNOWN = not
found. Image `research/09-calibrations/58665f2f/roms/ANY1.bin` (one bank; addresses are 0xNNNN).
Investigation only: no production code, engine file, ledger or test was changed.

Tools, all kept under [`tools/probes/`](./tools/probes/):

- `sd.py`: a listing through `eec-dis` that steps over the inline arguments of the function
  lookups (`python3 tools/probes/sd.py emulator/target/debug/eec-dis <image> <from> <to>`).
- `probe_any1_cs.rs`: four probes on ANY1's own engine (`probe_series`, `probe_hot_start`,
  `probe_first_saw`, `probe_routine`). Copy it to `emulator/tests/`, apply
  `engine-probe-ports.patch` (one read-only accessor), then
  `cd emulator && <options> cargo test --test probe_any1_cs <probe> -- --nocapture`. Options are
  environment variables; each run below gives its own. On bb48a9f the film switch and the port
  columns are stubbed out (the plant has neither).
- `runs/`: the trimmed logs the numbers below are read from, each with its command on line 1.

Experiments against fixes. The probe's plant switches (`PROBE_FILM=seconds`, `drain`, `u0`,
`PROBE_FILM_AT`, `PROBE_WARMUP`, `PROBE_STARTER_FREE`) are diagnostic experiments to separate
causes; none is proposed as a fix. No run here pokes the calibration, RAM or code of the module,
and no recommendation below does: each recommended check only observes (the plant's readings, RAM
and image bytes, as a datalogger would) and each plant item is a question of physical modelling.
One input in the tests themselves is not a real engine's: `cold-start.routine` warms the engine at
10x (`warmup 10`), which section 1 shows is part of what L15 measures.

Base registers used to read the listings (each checked against an address ANY1.md already holds):
R72 = 0x0080 (`[R72+f6]` is Dsdrpm 0x0176), R74 = 0x0180 (`[R74+d0]` is Aisf 0x0250),
R76 = 0x0280 (`[R76+e0]` is Lambse1 0x0360), Rf4 = 0xC4C6 (`Rf4+0x442` is table 0xC908),
Rf6 = 0xCBEA (`Rf6+0x112` is fn 0xCCFC), Rfa = 0xD44C (`[Rfa+0x18]` is 0xD464), Rfe = 0xD710
(`[Rfe+3]` is 0xD713).

Times in section 1 are seconds after the probe's start step ended; the routine's own clock reads
0.70 s more on HEAD and 0.62 s more on bb48a9f (the start step's length).

## Summary

1. **Cold-start L15 (λ at loop closing): the check is on a ROM-made transient, and the old pass
   was 0.2 s of timing.** Verdict (a) for the check, with a (b) for the size of the plant's dip.
   - ANY1 itself asks for λ 0.961 at that moment, not 1.0: the open-loop Lambse is the warm-up
     table 0xC958 less the startup table 0xC908 (0x7428-0x74B2), 123/128 at 178 °F idle. Closing
     the loop does not move it: the controller starts from the open-loop value and ramps lean at
     about 0.04 λ/s (run), so the commanded mixture is below 1.0 for the first second (FACT).
   - The loop closes when Atmr2 (Rc1) reaches 80 s, and Atmr2 starts when ECT first passes 60 °F
     (0xA0A8, [0xD71C] = 30; Check_Timers 0x6362). At the routine's 10x warm-up that is 80.0 °C,
     within 20 ms of the routine's own `wait until ect >= 80` (FACT, run): a coincidence of the
     plant's warm-up rate, not a ROM link to 80 °C.
   - 80 °C is where the ECT byte steps 88 to 89, and each step of the ROM's desired idle air
     makes it cut the idle valve's air by a quarter (0x034A 201 to 152, duty 0.239 to 0.183): the
     base desired air moves one step of 46 in 2360, and the ROM takes 2171 of it as coming past
     the closed throttle ([0xCC40]). The plant's engine then loses 15 % of its air in 0.3 s and
     sags 754 to 689 rpm. This happens on bb48a9f as on HEAD (FACT, runs).
   - In that sag the mixture goes 3.3-3.6 % rich on both trees. bb48a9f: λ 0.959 to 0.927, back
     at 0.97 0.25 s after its lowest; HEAD: 0.977 to 0.942, back at 0.977 0.7 s after. The
     routine reads λ where
     `ect >= 80` ends: on bb48a9f 0.20 s after the loop closed, when its short dip was over
     (λ 0.974, pass); on HEAD 0.02 s after, inside the dip (0.942, fail). The film (4effc30) makes
     the dip longer and the engine reach 80 °C 0.2 s sooner; it did not create the dip.
   - ANY1 has a wall-film (transient fuel) compensation, 0x7FD5-0x8133, but it is switched off at
     closed-throttle idle (Rec.3 at 0x80A3; 0x0308:0x030A read 0 through the whole run), so nothing
     in the ROM cancels an idle-air transient (FACT).
   - At a 1x warm-up the same start closes the loop at 244 s and 24 °C with λ 1.053, lean of the
     commanded 0.977, and no sag (FACT, run): the rich reading belongs to the 10x routine.
2. **Underspeed entry: verdict (a).** The deleted assertion held on bb48a9f because the old plant
   held the engine at 500 rpm through the catch (an 80 N·m starter assist that cut out at 500 rpm,
   with the mixture unburnable by the old accounting). ANY1 clears Cranking on the fourth PIP
   counted with Ra6 above 300 rpm (0x639F-0x63B4; the count is cleared on every pass below it),
   sets Underspeed in that same pass (0x6406) and clears it on the next pass if Ra6 is above
   650 rpm (0x63C0-0x63FF): 14 ms on HEAD. On the new plant the engine passes 650 rpm at about the
   fourth PIP, and which side it lands is decided by one PIP: Ra6 2316 at 4effc30, 2320 at
   b7a459f and 1986 at 69cffbe (all under 2600, so the assertion still held there), 2784 at
   ae9b449, the only commit that crossed it. The run-up rate rests on the plant's compiled
   inertia (0.25 kg·m², UNKNOWN in the engine file).
3. **First SAW: verdict (c).** Until the handler of the first PIP's second edge sets R2d.4
   (0x54BD), every background pass loads "SAW low, now" on HSO 5 (0x6D7F-0x6D9C), about every
   8.2 ms. The first SAW of a crank from rest is cut short when a pass falls inside its 1284 µs:
   on HEAD the pass comes 472 ticks after the rise (1132.8 µs). On bb48a9f the first PIP edge came
   11 ms earlier (200 rpm from the first step) and the next pass fell after the SAW. The width
   register is 535 ticks (1284 µs) on both; no start value of the spark calculation is involved.

Which commit moved each (FACT, the three tests run on each commit's own tree):

| Commit | L15 | Ra6 when Cranking clears | First SAW |
|---|---|---|---|
| bb48a9f | pass, λ 0.974 at 94.24 s | 2016 (504 rpm) | 1284 µs |
| 4effc30 | fail, 94.06 s | 2316 (579 rpm) | 1132.8 µs |
| b7a459f | fail, 94.08 s | 2320 (580 rpm) | 1132.8 µs |
| 69cffbe | fail, 94.10 s | 1986 (496 rpm) | 1132.8 µs |
| 3752246 (ae9b449) | fail, λ 0.942 at 94.04 s | 2784 (696 rpm) | 1132.8 µs |

## 1. Cold-start L15: λ as the loop closes

`cold-start.routine`: −7 °C, warm-up 10x, start, `wait until ect >= 80` (L12),
`wait until closed-loop` (L14), `expect lambda 0.95..1.05` (L15).

```
cd emulator && cargo test --test engine_any1 routines_any1_cold_start -- --nocapture
PROBE_ROUTINE="ambient -7;engine-temp -7;warmup 10;start;wait 5;wait until ect >= 80 timeout 120;wait until closed-loop timeout 180;expect lambda 0.95..1.05" \
  cargo test --test probe_any1_cs probe_routine -- --nocapture
```

| Tree | L12 ends | L14 ends | λ at L15 (banks) | Lambse1 | rpm |
|---|---|---|---|---|---|
| bb48a9f | 94.22 s | 94.24 s | 0.9740, 0.9741 (pass) | 0.9793 | 712 |
| HEAD | 94.02 s | 94.04 s | 0.9423, 0.9410 (fail) | 0.9628 | 716 |

The routine's log prints λ to one decimal, so "1.0" before was 0.974 and "0.9" now is 0.942.

### 1.1 What ANY1 commands (FACT, listing and run)

**The open-loop Lambse**, 0x73B8-0x754A, stored to Lambse1 and Lambse2 at 0x751B / 0x751F:

| Path | When | Law | Bytes |
|---|---|---|---|
| cold and after-start | not (Wrmego Ref.2 and R26.2) | (table **0xC958** [fn 0xC22C of ECT, fn 0xC284 of Perload 0x0348] × fn 0xC7F4 of ACT (64) × 4 / 256 − table **0xC908** [fn 0xC22C of ECT, fn 0xC1F4 of Atmr1]) / 128, × the byte from 0x75E0 (0x80) and the word 0x0174, × [0xC514] = 256 | 0x7428-0x74B2 |
| warm open loop | Wrmego and R26.2 | table 0xC8B8 [fn 0xC7C4 of Ra6, fn 0xC7DC of Perload] × fn 0xC870 of ECT × fn 0xC7F4 of ACT | 0x74B4-0x750E |

R26.2 is ANY1.md §9.5's warm flag (ECT ≥ 160 °F for 35 s, 0x721D-0x7249). Both paths end at
0x7511, which sets Re3.4 and re-centres the closed-loop state (0x7523-0x7546).

At the moment in question (Rab 88-89, Atmr1 93, Perload 8442; run) the cold path is taken (Re3
0x10). From the bytes: column fn 0xC22C(88) = 117.5 / 16 = 7.34; row fn 0xC284(8442) = 25.2 / 16 =
1.58; table 0xC958 rows 1 and 2 hold 125 and 124 at columns 7 and 8, so the base is 124.4; the
startup row is fn 0xC1F4(93) = 104.8 / 16 = 6.55, where rows 6 and 7 hold 3 and 0 at column 7 and 0
at column 8, about 1. (124.4 − 1) / 128 = 0.964. The run reads Lambse 0.9609 (123 / 128) from 90.5 s
to the loop's closing, 0.9531 (122 / 128) before. So ANY1 asks for a mixture 4 % rich of
stoichiometric at 80 °C idle in open loop; row 1 of 0xC958 never exceeds 125 / 128.

**The switch to closed loop.** After the chain, 0x73A3-0x73B6: with R98.2 clear, the byte 0x027A
at or above [0xC4F1] = 0 and Ref.1 clear, Re3.4 is cleared and the closed-loop code at 0x754C runs
in place of the open-loop code at 0x73B8. Nothing on that path writes Lambse before the controller
(0x76EE) does: the only writes between are the calls of 0x76A8 (from 0x7598, 0x75A7 and 0x75B2),
which pulls a Lambse above 0x8000 down to 0x8000 and leaves one below it alone. Run: Re3 0x10 to
0x00 and Lambse1 0.9609, 0.9619, 0.9628, ... rising to 1.0096 at 94.48 s (1.16 s later), then the
jump back to 0.9636 as EGO1 switches. The commanded mixture is below 1.0 for the first second of
closed loop.

**When the loop closes.** Wrmego Ref.2 is set at 0x7215 when Check_Timers 0x6362 returns carry
clear. For a start below CTlow ([0xD714] = 30, 60 °F) it needs Atmr1 Rc0 ≥ [0xC4EF] = 50 and
Atmr2 Rc1 ≥ [0xC4F0] = 80 (0x6385-0x6393). Atmr2 is cleared once, at 0xA0B4, on the first pass with
Rab above [0xD71C] = 30 (0xA0A8-0xA0B4, latched by R24.6). Run: Rab passes 30 at 13.75 s, Rc1 reads
0x4F then 0x50 as R98 goes 0x05 to 0x01 and Ref 0x30 to 0x34, at 93.32 s on HEAD and 93.42 s on
bb48a9f. So the loop closes 80 s after the coolant passes 60 °F. The engine is at 80.0 °C then
only because the routine warms at 10x; at 1x it is at 24 °C (1.4).

**The transient fuel compensation, and why it does nothing here.** 0x7FD5-0x8133 (called from
0x791A) is a wall-film model, the code ANY1.md §9.6 aligned with A9L's 0x4FD9-0x4FEF:

| Step | Bytes | What |
|---|---|---|
| gate | 0x7FD9-0x7FE3 | nothing while Cranking Re2.7 or Underspeed Re2.2, or before Atmr1 reaches [0xC545] = 2 s |
| time constant | 0x7FEC-0x8022 | table 0xCAE8 [fn 0xC22C of the ECT/ACT blend, fn 0xC268 of Load / 16] × fn 0xCB38 of 0x0279 |
| equilibrium film | 0x8026-0x803C | table 0xCA98 [same axes] × [0xC543] = 6, halved. Row 0: 44, 36, 29, 24, 22, 19, 13, 9, 3, 3 against ECT; row 7: 195 ... 11 |
| first pass | 0x803F-0x806C | with R28.3 clear the film word 0x0250 is set to the equilibrium ([0xC544] bit 0) or 0; here [0xC544] = 0, so 0 |
| film | 0x806E-0x809D | 0x0250:0x024E += rate R9c × time since the last pass |
| gain | 0x80A1-0x80F3 | 0 when **Rec.3** is set; 0 when Iscflg 0x0177 is negative; 0 when Iscflg is non-zero and Ra6 is less than [0xC54A] = 600 (150 rpm) above Dsdrpm; 0 inside a dead band ([0xC546] = 3, [0xC548] = 8 / 256); else [0xC541] = 128 filling, [0xC542] = 70 emptying |
| rate | 0x80F7-0x811E | R9c = (equilibrium − film) × [0xC540] × 2 / time constant |
| fuel | 0x8121-0x812F | rate × gain × 0x78 into 0x0308:0x030A, added (halved) to each bank's base fuel at 0x7AD6 |

Rec.3 is set by 0x7B53-0x7BD0 (the closed-throttle branch that also makes the fuel multiplier
0x02E6). Run (`runs/cold-tfc-head.txt`): Rec reads 0x08 from 0.4 s after the start to the end of
the routine, 0x0308 and 0x030A read 0 on every sample, while R9c moves (201 at 1.4 s, a few counts
after). So ANY1 models the film but adds or removes no fuel for it with the throttle closed: at
idle the warm-up tables carry everything, and a change in idle air is not compensated. FACT (code
and run). Why Ford gated it so is not traced (UNKNOWN).

### 1.2 The sag is the ROM's idle-air step on the plant's idle valve (FACT, run and listing)

`runs/cold-isc-head.txt` (20 ms samples):

| t | Rab | Desmaf 0x0168 | valve air 0x034A | duty Rb2 | plant duty | MAF kg/h | rpm |
|---|---|---|---|---|---|---|---|
| 92.90 | 88 | 2360 | 201 | 7840 | 0.239 | 19.87 | 754 |
| 92.92 | 89 | 2360 | 201 | 7840 | 0.239 | 19.87 | 754 |
| 92.94 | 89 | 2314 | 152 | 5929 | 0.238 | 19.85 | 754 |
| 93.12 | 89 | 2314 | 152 | 5929 | 0.194 | 17.80 | 748 |
| 93.32 | 89 | 2314 | 152 | 5929 | 0.183 | 17.04 | 719 |
| 93.64 | 89 | 2314 | 154 | | 0.184 | 16.93 | 690 |

- 0x968C-0x96C4: valve air 0x034A = (Desmaf − [0xCC40]) × 0xEF / the byte [R7c+0x8F], floor
  [0xCC42] = 20. [0xCC40] = **2171**. 0x96C8: duty = fn 0xCCFC of 0x034A ((0, 0), (252, 9830),
  (819, 13107) ...), times fn 0xCD2C.
- Desmaf's base term is a byte table's result times a factor, quartered (0x9325-0x932B), and the
  sum is doubled at 0x9684; Daspot 0x016C, the integrator 0x02DC and the learned cells 0x0712-0x0716
  all read 0 here. One step of the base term is 46, 1.9 % of Desmaf, and 24 % of the 201 the valve
  is asked for. The same step follows Dsdrpm falling 48 to 47 at 87.88 s (0x034A 205 to 135).
- From 60 s on such a step comes about every 3 s at 10x (the plant's duty dips at 64.75, 67.5,
  70.75, 72.75, 75.5, 78.5, 81.75, 88.0 and 93.0 s), each followed by a sag of 60-90 rpm that takes
  about 2 s to recover (`probe_series`, `PROBE_T=140 PROBE_DT=0.25`). On bb48a9f the same steps and
  sags are there (`runs/cold-close-bb48a9f.txt`: duty 0.238 to 0.184, 754 to 687 rpm).
- By the ROM's own numbers the valve carries 201 of 2360 (8.5 %) of the idle air and a step is
  1.9 % of the engine's air. On the plant the engine's air falls 19.87 to 16.9 kg/h, 15 %, for a
  23 % cut in duty: the valve carries about two thirds of the plant's idle air. INFERENCE: the
  plant's split between the closed throttle and the idle valve is far from the one this
  calibration assumes, and that is what turns a 2 % step into a 65 rpm sag. It rests on reading
  [0xCC40] as A9L's closed-throttle air (the same subtraction before the same transfer function);
  the unit of Desmaf against a measured closed-plate flow for this throttle body would confirm it.
  This is the plant's idle-air model, the subject already named for L11.

### 1.3 What the plant does with it

`runs/cold-close-*.txt`. Bank 1 λ against Lambse1 through the sag at 93 s:

| Run | steady λ (Lambse 0.9609) | lowest λ | below 0.95 for | λ where the routine reads |
|---|---|---|---|---|
| bb48a9f | 0.959 | 0.927 at 93.38 s | 0.26 s (93.30-93.56) | 0.974 (93.62 s) |
| HEAD | 0.977 | 0.942 at 93.32 s | 0.36 s (93.20-93.56), back at 0.96 by 93.8 s | 0.942 (93.34 s) |
| HEAD, film in seconds from the start | 0.980 | 0.928 at 93.60 s | 0.7 s | 0.939 (93.36 s) |
| HEAD, `drain` from 88.6 s (no film: all fuel is the next charge's) | 0.958 | 0.942 at 93.14 s | 0.2 s (93.10-93.30) | 0.955-0.964 |
| HEAD, `u0` from 88.6 s (film, none of it lost) | 0.959 | 0.924 at 93.38 s | 0.7 s | 0.926 |

- **bb48a9f** read the mixture as the air flowing now over the fuel of the pulses that ended in the
  last cycle. Air falls first (19.81 to 18.92 kg/h by 93.38 s with the fuel still 0.39 g/s), so λ
  dips 3.3 % and is back as soon as the next pulses are counted.
- **HEAD without the film** (`drain`) dips 1.7 %: each charge meets the fuel injected up to a
  cycle before its intake (per-charge air, b7a459f, and fuel by opening, 4effc30).
- **The film adds about 2 % and makes it last.** At 80 °C v = 0.47 and tau = 0.57 s × 1000 / rpm,
  0.8 s at 720 rpm: when the injected fuel falls 9 % (PW1 416 to 378), 47 % of it follows at once
  and the 150 mg on the walls (2.5 cycles of fuel) keeps flowing at the old rate. `u0` shows the
  film's own dip, 3.6 %.
- **The film's unburned share hides part of it.** Steady, HEAD runs 1.7 % lean of Lambse
  ((1 − v) × u = 0.53 × 0.025), so the dip starts from 0.977 and bottoms at 0.942 where `u0`
  bottoms at 0.924.
- The engine reaches 80.0 °C 0.2 s sooner on HEAD (93.32 s against 93.54 s), so L12 ends inside
  the sag that the 88-to-89 step began at 92.92 s; on bb48a9f it ended as the sag's dip was over.

So the change that moved L15 is 4effc30 (the film, with fuel by opening): it failed there already
(table in the Summary). Per-charge air changed the shape of the no-film dip, not the verdict.

### 1.4 The same start at a real warm-up rate (FACT, run)

`runs/cold-close-head-warmup1.txt` (`PROBE_WARMUP=1`): Rab passes 30 at about 164 s, the loop
closes at 244.4 s with Atmr2 80, the coolant at 24.4 °C and 1375 rpm. λ is 1.053 against Lambse
0.9766 until then (the film's unburned share at 24 °C, (1 − 0.25) × 0.1), and the loop brings it
to 1.0 in 1.1 s, Lambse falling to 0.89. No idle-air step falls there. Through the open loop the
mixture is lean of what ANY1 asks: λ 1.031 against Lambse 0.836 at 39 s (−0.4 °C), 1.054 against
0.9375 at 139 s (12.6 °C), 1.053 against 0.977 at 244 s.

### 1.5 Verdict and recommendation

- **(a) for the check.** `expect lambda 0.95..1.05` on the first sample of closed loop tests the
  open-loop mixture at the instant of the switch, which ANY1 sets at 0.961, 1.1 % inside the band's
  edge, and in this routine it also lands 0.4 s after an idle-air step. It passed before by 0.2 s.
  Rewrite L14-L15 to test what closed loop does: `wait until closed-loop`, `wait 3`, then
  `expect lambda 0.95..1.05`. Run on HEAD: λ 0.984 / 0.985 at 97.04 s, pass
  (`PROBE_ROUTINE="...;wait until closed-loop timeout 180;wait 3;expect lambda 0.95..1.05"`); a
  0.2 s wait still fails (0.9497 / 0.9474). `routines_any1_cold_start` would then expect 4 passed
  and L11 failing. The routine is built in and shared with the other strategies, so its other
  tests need the same re-run. This rewrite only moves when the routine looks; it changes nothing
  in the module and holds no input. The routine's `warmup 10` stays an input no real engine has
  (it is what puts an ECT count every 3 s and the loop's closing at 80 °C); a check of the
  mixture at a real loop closing belongs in a 1x run (1.4), where it closes at 24 °C.
- **(b) for the size of the dip, two plant terms, neither a PLACEHOLDER at 80 °C.**
  1. The idle-air split (1.2): the plant gives the idle valve about eight times the authority the
     calibration assumes. With the calibration's split the step would be 2 % of the air and the
     mixture would not leave the band. This is the older idle-air question (L11); it is the cause
     of the sag on both trees.
  2. The film at idle. v(80 °C) and tau(80 °C) are sourced (S-COL96, measured at 1000 rpm and
     0.79 bar) and u from S-DAR97; none is a PLACEHOLDER at the temperatures the dip crosses
     (the -30 to 0 °C v and tau are, and the run passes through them in its first 15 s, long gone
     by 93 s with tau under 1 s). What is not sourced is their use at idle: 0.3 bar manifold
     pressure against the 0.79 bar of the measurement, and tau × 1000 / rpm below 1000 rpm, which
     the engine file itself marks unsourced. INFERENCE: a film half of whose fuel waits 0.8 s at a
     hot idle is too slow; ANY1's own equilibrium-film table gives a tenth of the cold film at
     this column (3-9 against 44 at row 0) but its unit is not traced, so it does not settle it.
- **Does a real 4.0 run λ 0.93 as the loop closes?** INFERENCE: not from this cause. ANY1 commands
  0.961 there, so a real engine is near 0.96 until the loop pulls it up; a further 3 % needs the
  15 % air step, which is the plant's. At a real warm-up rate the loop closes at 24 °C with no
  step near it (1.4). A wide-band trace of a cold start on this engine, or a datalog of Lambse and
  the idle duty through an ECT count, would confirm it.

Confidence: high for what ANY1 commands, when the loop closes, the idle-air step and the gating of
the compensation (listing and run agree); high that the old pass was timing (both trees dip, the
read moments differ by 0.2 s); medium for the two (b) terms, which rest on the reading of [0xCC40]
and on film figures measured away from idle.

## 2. Underspeed entry on the hot start

`phase_follows_any1_through_a_hot_start` (key_any1.rs): 85.6 °C, key Off 2 s, On 2 s, Start. The
deleted line asserted `rpmx4 <= undsp_on + undsp_hyst` (2600, 650 rpm) on the read where Cranking
clears.

```
cd emulator && cargo test --test key_any1 phase_follows_any1_through_a_hot_start -- --nocapture
cargo test --test probe_any1_cs probe_hot_start -- --nocapture              # 1 ms reads
PROBE_FILM=seconds cargo test --test probe_any1_cs probe_hot_start -- --nocapture
```

| Tree | Crank phase | Cranking clears | Ra6 then | Underspeed clears | Ra6 then |
|---|---|---|---|---|---|
| bb48a9f | 2.521 s | 2.797 s | 2016 (504 rpm) | 3.191 s (0.394 s later) | 2672 |
| 4effc30 | 2.536 s | 2.960 s | 2316 (579 rpm) | 2.974 s | 2620 |
| b7a459f | 2.536 s | 2.960 s | 2320 (580 rpm) | 2.974 s | 2632 |
| 69cffbe | 2.536 s | 2.994 s | 1986 (496 rpm) | 3.038 s | 2672 |
| HEAD, film in seconds (the probe's switch) | 2.536 s | 2.975 s | 1986 (496 rpm) | 3.019 s | 2672 |
| HEAD | 2.536 s | 3.020 s | 2784 (696 rpm) | 3.034 s (14 ms later) | 2784 |

### 2.1 ANY1's rule (FACT, listing 0x6399-0x640F, bytes as ANY1.md §11.5)

```
639c  Cranking Re2.7 set:
639f    Ra6 <= [0xD46A] = 1200          -> 63b9: Pipcnt Raf = 0; Underspeed stays set (6406)
63a5    Ectcnt 0x0269 < 8               -> Underspeed stays set
63ae    Raf < [0xD464] = 4              -> Underspeed stays set
63b4    else clear Re2.7                -> 6406: set Underspeed Re2.2 if it is clear
63c0  Cranking clear: Raf = 0
63c2    Ra6 < [0xD46C] = 320            -> set Re2.7 (crank again)
63e6    Ra6 < [0xD466] = 1200           -> 6406: set Underspeed
63f1    Ra6 <= 1200 + [0xD468] = 2600   -> leave Underspeed as it is
63fc    else clear Underspeed
```

Raf is incremented once per PIP in the PIP handler (0x5455, the only increment) and cleared by
every background pass that finds Ra6 at or below 1200. So Cranking clears on the fourth PIP after
the last pass that saw 300 rpm or less, about 1.33 turns of a six-cylinder above 300 rpm.
Underspeed is always set in the pass that clears Cranking, whatever the speed, and when Ra6 is
already above 2600 the next pass clears it. Nothing latches on entering above the exit: the only
effects are one pass of the Underspeed fuel multiplier (fn 0xCB46 of ECT at 0x79C7) and of the
compensation gate (0x7FDC). Run on HEAD: Re2 0x84, 0x04 at 1.001 s, 0x4E, then 0x4A at 1.015 s.

### 2.2 Why the old plant satisfied the assertion (FACT, bb48a9f code and run)

`runs/hot-start-bb48a9f.txt`. The old plant cranked at a fixed 200 rpm and, once it called the
engine caught (0.50 s), added a starter assist of 80 N·m below 500 rpm for 0.8 s
(`engine.rs` at bb48a9f, lines 2350 and 2414: `if engaged && s.rpm < 500.0 { 80.0 }`). With the
crank pulse (PW1 5054) counted by flow the mixture read λ 0.2-0.4 or above 2 and the torque was
−42 to −46 N·m on most samples, so the engine sat at 499-501 rpm on the assist from 0.66 s to past
1.0 s. Cranking cleared there (0.778 s, Ra6 2016), 150 rpm under the exit, and Underspeed lasted
until the engine ran up on the run-mode pulses. The old assertion pinned that plateau.

### 2.3 The new plant: the engine passes 650 rpm at about the fourth PIP (FACT, run)

`runs/hot-start-head.txt`, seconds after the Start edge:

| t | plant rpm | Ra6 | Raf | Re2 | |
|---|---|---|---|---|---|
| 0.12-0.50 | 205 | 0 | 0 | 84 | the starter alone; first PIP read 0.414 s |
| 0.760 | 254 | 883 | 0 | 84 | combustion overruns the starter (Run) |
| 0.845 | 371 | 989 | 1 | 84 | PIP; counted |
| 0.847 | 376 | 989 | 0 | 84 | a background pass still reads 989: Raf cleared |
| 0.850 | 383 | 1266 | 0 | 84 | this PIP's speed, 316 rpm |
| 0.893, 0.932, 0.965 | 471, 569, 661 | 1670, 2056, 2440 | 1, 2, 3 | 84 | |
| 0.993-0.996 | 735-744 | 2784 | 4 | 84 | fourth counted PIP |
| 1.001 | 760 | 2784 | 4 | 04 | Cranking clear, above 2600 |
| 1.015 | 798 | 2784 | 0 | 4A | Underspeed clear |

With the film in seconds (`runs/hot-start-head-seconds.txt`) the PIP that first reads above 300 rpm
comes at 0.848 s and Ra6 is updated (1236) before the background pass looks, so that PIP counts:
the fourth is at 0.971 s with Ra6 still 1986 from the PIP before, the engine at 634 rpm. On HEAD
the same PIP comes 3 ms earlier, a pass clears Raf with Ra6 still 989, and the count runs one PIP
later, to 0.993 s and 744 rpm. So between ae9b449 and the commit before it the engine's speed
differs by a few rpm and the reading by one PIP (40 ms, 100 rpm at this rate). The commits bear
it out: 2316, 2320 and 1986 on 4effc30, b7a459f and 69cffbe, each within 160 rpm of the exit.

The rate: 383 to 760 rpm in 0.151 s, about 2500 rpm/s, on 55-90 N·m net. The starter gives nothing
above its 246 rpm free speed, so the PLACEHOLDER `starter_free_rpm` does not enter. The torque
comes from charges drawn from a manifold still near atmospheric pressure, at λ 1.09 to 0.77 after
the hot film (v 0.47), with the cylinders joining as they are fuelled (69cffbe). The inertia is
the plant's compiled 0.25 kg·m²; the engine file's `inertia` is UNKNOWN with no source.

### 2.4 Verdict and recommendation

**(a).** The old assertion encoded the old plant's 500 rpm assist plateau, not a rule of ANY1.
ANY1 has no requirement that Underspeed begin below its exit (2.1). Do not restore it. The lines
kept already pin the ROM's rule (Cranking clears with every exit test met; Underspeed is set on
that read; it clears only above 2600). To pin the case the run now shows, add after them:

```
// Underspeed is set in the pass that clears Cranking (0x6406) and, begun above its exit, is
// cleared by the next pass (0x63C0-0x63FF).
if c.after.rpmx4 > l.undsp_on + l.undsp_hyst { assert!(warm_up.t - c.t <= 0.03); }
```

(14 ms on HEAD; 0.03 s allows two passes.) No Ra6 value at the clear should be pinned: it moves
by a PIP with a few rpm.

**Can a real hot start pass 650 rpm before Cranking clears?** INFERENCE: yes, when the run-up from
300 rpm exceeds about 2100 rpm/s (350 rpm in the 0.17 s that 1.33 turns take at the mean speed).
The plant's 2500 rpm/s is just over that and rests on the unsourced inertia, so the plant cannot
say which side a real 4.0 falls. A start trace of a real engine (PIP periods through the first
second, or the module's Underspeed flag) would settle it; so would a sourced crank and flywheel
inertia. Nothing in the ROM depends on the answer.

Confidence: high for the ROM rule and for the old plateau (code and run); high that the new value
is a one-PIP matter (two runs); low for whether the plant's run-up rate is the real engine's.

## 3. The first SAW of a crank from rest

`any1_cranks_with_a_ten_degree_saw` (edis_any1.rs): 85 °C, key on 1 s, Crank with no auto start.

```
cd emulator && cargo test --test edis_any1 any1_cranks_with_a_ten_degree_saw -- --nocapture
PROBE_T=0.5 cargo test --test probe_any1_cs probe_first_saw -- --nocapture
PROBE_PCS=54bd,6d82 PROBE_T=0.47 cargo test --test probe_any1_cs probe_first_saw -- --nocapture
```

`runs/first-saw-head.txt` and `runs/first-saw-bb48a9f.txt` (machine states from the crank's start,
5 states a µs; HSO times in 2.4 µs ticks):

| | bb48a9f | HEAD |
|---|---|---|
| last "SAW low" before the PIP | 1732584 (for time 36763) | 1773221 (for time 40149) |
| first PIP edge | 1753948, 0.3508 s, 200 rpm | 1809354, 0.3619 s, 208 rpm |
| 0x5951: width R5a against Rb8 | 535 against 38538 | 535 against 43155 |
| "SAW high" (command 0x15) | for time 38617 | for time 43234 |
| "SAW low" (0x05) from the PIP handler | for time 39152 (+535) | for time 43769 (+535) |
| next background "SAW low" | 1774605, for time 40265: after the fall | **1815905, for time 43706: 63 ticks before the fall** |
| SAW edges | 1754862 to 1761289: 6427 states, 1285 µs | 1810268 to 1815931: 5663 states, 1132.6 µs |

FACT (listing and run):

- **The width is 10° on both.** At 0x58D1 Underspeed gives the word 0x504 (1284 µs); 0x5944 makes
  it 535 ticks; the limit Rb8 at 0x5951 (the PIP interval the handler stored at 0x551B, here the
  16-bit time of the first edge itself) is far above it, so 0x5956 does not shorten it. The HSO
  commands for the rise and the fall are 535 ticks apart.
- **The background refresh.** 0x6D7F-0x6D9C, in the background loop (return to 0x21E2):
  `jb B4,R2d,6d9d`; else with interrupts off it takes the HSO 5 command at 0x476A (0xC5, SAW low;
  0x4762, SAW high, only if [0xD712] bit 1 is set and R98.0 clear, and [0xD712] is 4) and calls the
  loader 0x4824, which writes it for the timer plus 2. While R2d.4 is clear this runs on every
  pass: a command 0x05 every 3400-3550 ticks (8.2-8.5 ms) all through key-on.
- **R2d.4** is set only at 0x54BD (`orb R2d,10`, the one site), which the PIP handler first reaches
  on the PIP's second edge (run: 0x54BD first at 2050509, R2d 0x00 before; the passes at 1815783,
  1857152, 1897980, 1940561, 1981861 and 2023359 all find R2d 0x00 and reload "SAW low"; none
  after).
- So from the first PIP edge to the second (48 ms at 208 rpm) the background still writes "SAW
  low" every pass. The first SAW is high for 1284 µs of that. On HEAD the pass at 1815905 lands
  inside it and the SAW falls at tick 43706, 472 ticks after its rise: 472 × 2.4 = **1132.8 µs**.
  The handler's own fall command for 43769 then finds the line low. From the second PIP on, R2d.4
  is set and nothing touches the SAW but the handler.

**What the plant changed** is only when the first PIP edge arrives: 0.3508 s into the crank at
a fixed 200 rpm, 0.3619 s with the starter turning the crank up from rest (4effc30; the same
1132.8 µs on 4effc30, b7a459f, 69cffbe and HEAD). The background pass is at 0.3631-0.3632 s on both
trees. With an 8.2 ms pass and a 1.28 ms SAW about one start in six has a first SAW cut somewhere
(INFERENCE from the two periods; the pass phase against the first PIP is not controlled by
anything).

**Verdict (c):** the module really does this, and a real EDIS module would be handed a first SAW of
any width up to 1284 µs on about one crank in six; a shorter SAW reads as more advance (1132.8 µs
is 15.9° by 0x58DA's 25.6 µs per degree) for the one firing it times. The plant is right to show
it. Recommendation: keep `saws[1..]` at 1284 µs; for `saws[0]` either keep the pinned 1132.8 µs
with this cause in the comment in place of "Open:", or, since the value moves with any change in
start timing, assert `saws[0] <= 1284 + 2.5` and that a shorter one ends within one background
pass's reach. The comment's "which of the module's start values" has the answer: none; it is the
pre-sync SAW refresh at 0x6D7F.

Confidence: high (the cutting command, its loader and its gate are read from the run instruction
by instruction, and the bb48a9f run shows the same pass missing the SAW).

## Still open

1. **The plant's idle-air split against [0xCC40]** (1.2): the unit of Desmaf, what a closed 4.0
   throttle body passes, and why the plant's valve carries two thirds of the idle air where the
   calibration counts 8.5 %. It causes the sags of section 1 and is the likely root of L11
   (2059 rpm at the duty the ROM commands). Not traced here beyond the numbers.
2. **The film at idle** (1.5): v and tau at 0.3 bar and below 1000 rpm are extrapolated from one
   speed and load. ANY1's own tables 0xCA98 (equilibrium film) and 0xCAE8 (time constant) are a
   second calibration to compare, but their units are not traced (ledger `tf_ect_1`, `tf_ect_2`:
   "raw units, not traced").
3. **The plant runs 8-23 % lean of Lambse through the cold open loop at 1x** (1.4): the film's
   unburned share, which the engine file calls an upper bound. Whether ANY1's warm-up tables
   already include that loss (so the exhaust should read about what Lambse says) is not traced.
4. **Why the compensation is off at closed throttle** (Rec.3, 0x7B53-0x7BD0): the conditions are
   read, the roles of R25.3, R2b.4 and the byte 0x0279 are not named.
5. **The engine's inertia** (2.3): UNKNOWN in the engine file, 0.25 kg·m² compiled into
   `engine.rs`. The hot run-up rate and the side of 650 rpm rest on it. (A compiled engine constant
   is also against AGENTS.md rule 2.)
6. **The exact arithmetic of the base desired air** (1.2): the 46-count step is read from the run
   and the shape of 0x9325-0x932B; the table's axes and the factor were not followed.
7. `cold-start.routine` is built in and shared: the rewrite of L14-L15 has to be re-run on every
   strategy's routine tests before it is adopted.
