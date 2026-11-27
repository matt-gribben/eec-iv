# VET1 (50a1cbf8): the cold-start plant's three VET1 items traced

Research with runs, 2026-11-27, branch `eecv-v4` at 3752246. Labels: FACT = code bytes or a run;
INFERENCE = reasoned (with what would confirm it); UNKNOWN = not found. VET1 is an 8061 image with one
bank, so addresses are plain `0xNNNN` (`bank:addr` has no bank part here); image
`research/09-calibrations/50a1cbf8/roms/VET1.BIN`. Tools: `eec-dis` built from 3752246 (linear
listing; inline-argument calls decoded by hand as in `profile-trace.md` section 0);
`tools/cs_rom.py` (functions and tables from the image); `tools/cold_start_plant_probe.rs`, a test
file run in an emulator tree by `tools/cold_start_plant.sh` (logs `runs/csp_*.log`). "Before" is
main at bb48a9f; the commits between were run in a scratch worktree (4effc30, b7a459f, 69cffbe,
a4d2afd = the parent of ae9b449; 05305ed and 3752246 change no plant code after ae9b449). Machine
time is in states (5,000,000 a second in these runs). No file under `emulator/`, no engine file, no
ledger and no test was changed. The items are those of `emulator/docs/plans/ROADMAP.md`, "Cold-start
plant: built, not finished", points 2, 4 and 5 (VET1).

## Summary

1. **The one open-loop sample is the test's sampling instant, not the module leaving closed loop.**
   The sample is at 42.3 s after the dyno lets go (795.5 rpm, coolant 89.9 C, lambda 0.991 / 0.993)
   with the PC at **0xA8DF**: `an2b R25,bf` at **0xA8DC** has just cleared the chain's R25.6 and
   `orb R25,40` at **0xA8E8**, three instructions on, has not yet set it again, as happens on every
   pass. The module's
   own open-loop flag R69.5 is clear in that sample and is never set in the 30 s (0 states); the
   module's own test of R25.6 at 0x898C reads it set on all 1142 passes. The dashboard reading asks
   every chain item at the sampling instant, so it reads "open" for 0.080 % of the time (0.068 % on
   bb48a9f): of 1000 sampling grids 0.1 ms apart, 207 read at least one open sample on HEAD and 190
   on bb48a9f. The test's own grid read 0 before and 1 now. ae9b449 moved it. Verdict (c), the fault
   being in the reading, not the plant (section 1).
2. **The -30 C stall is lean, made by the film, and rests on the PLACEHOLDER v and tau and on
   holding tau in engine cycles below 1000 rpm.** VET1's ROM gives each port one 375.7 ms crank pulse
   (0.925 g, 20.7 times stoichiometric) and then runs LAMBSE 0.297-0.359 (2.8-3.4 times
   stoichiometric, tables 0xC6D4 less 0xC684). With v(-30) = 0.045 and tau = 8 s x 1000 / rpm (66
   engine cycles at any speed) the run pulses give 2.9 mg of vapour and the crank's film returns
   about 8.5 mg a cycle against 25 mg stoichiometric: lambda 2.0-2.4, past the plant's misfire limit
   of 1.6, no torque from 1.15 s, 0 rpm at 1.70 s, the stall flagged at 1.773 s. Spark, air and the
   module's pulses are as commanded. It starts with tau in seconds (a4d2afd, or `fuel_film_ref_rpm`
   removed), with tau 6 s, with v 0.07, or with tau in cycles only inside 1000-3000 rpm. **bb48a9f
   stalled too, at 1.778 s, for the opposite reason** (rich: lambda 0.24-0.31, at -20 C as well), so
   the "1.78 s" of the sweep is older than the film. Verdict (b) (section 2).
3. **The rev-limit sample with neither bit is the same sampling effect, in the PIP handler.** Re1.1
   and Re1.0 are cleared at **0x607C / 0x607F** on every PIP and one of them set again at **0x60BF /
   0x60CA**; the sample has the PC at **0x60B7**, between the two, with the half-fuel latch R60.0
   set and both PIP periods (1609, 1610) above the cut's 1602. At the end of the decision (0x60CD)
   one bit is set on every one of 2070 PIPs (HEAD) and 2091 (bb48a9f). Neither bit is set for
   0.49 % of the time on HEAD and 0.48 % on bb48a9f; 316 of 1000 grids read such a sample on HEAD,
   301 on bb48a9f. It is not a state between the hysteresis bands. Verdict (c) (section 3.1).
4. **The low edge fell because fuel now reaches a cylinder at its intake, cylinder by cylinder.** The
   all-fuel cut is a plain comparator with no hysteresis (set when this PIP period and the last are
   both under [0x0392] = 1602, 5201.8 rpm). After it lifts the engine coasts at 2454 rpm/s until
   fuel burns again: 6 PIPs on bb48a9f (fuel counted when the injector closed, the whole torque at
   once), 8 PIPs for the first cylinder and 12 for the third now (a 13.7 ms pulse, 426 degrees of
   crank, then the cylinder's intake). Troughs: 5147 rpm mean before, 5112 with the film off, 5104
   now. Verdict (a) for the edge; the film adds 8 rpm (section 3.2).

## 1. One open-loop sample (`vet1_starts_idles_and_closes_the_loop`)

### 1.1 Reproduced

| Tree | Loop closes after the dyno lets go | Open samples of the 300 counted | Run |
|---|---|---|---|
| bb48a9f | 16.75 s | 0 | `csp_bb48a9f_window.log` |
| 4effc30 | 16.5 s | 0 | scratch run |
| b7a459f | 16.5 s | 0 (two open samples outside the counted 300, at samples 48 and 92 of 500: PC 0x7896 and 0x5931, Reb = 0xA1) | scratch run |
| 69cffbe, a4d2afd | 16.5 s | 0 | scratch run |
| HEAD (ae9b449 on) | 16.5 s | **1** | `csp_head_window.log`; the stock test: "open loop in 1 of 300" |

The sample (FACT, `probe_closed_loop` on HEAD): sample 257 of 500, the 58th of the 300 counted,
42.3 s after `hold off`; engine 795.5 rpm, module 795.25; coolant 89.9 C; lambda 0.991 / 0.993;
**PC 0xA8DF**; R69 = 0x11 (bit 5, the open-loop flag, clear); R25 = 0x0C where every other sample
reads 0x4C (bit 6 clear); Reb = 0xA5 (Wrmego set); R24 = 0x42 (not WOT); Re1 = 0xA0 (no limiter);
timer 0x013C = 0; Ppctr Raa = 1.

### 1.2 What the ROM does (FACT, listing)

The chain of `profile-trace.md` section 8 tests R25.6 at **0x898C** (`jnb B6,R25,89dc`: open loop if
clear). R25.6 is written here:

```
a8dc: 71,bf,25     an2b  R25,bf          ; R25.6 cleared, every pass
a8df: 9b,f6,1b,00  cmpb  R0,[Rf6+1b]     ; [0xCA17] = 0
a8e3: d7,08        jne   a8ed            ; not taken ([0xCA17] is 0)
a8e5: 3d,b0,53     jb    B5,Rb0,a93b     ; Rb0.5: coolant above [0xCA45] = 127 and air above [0xCA42] = 127 (0xA8BC-0xA8C8): never
a8e8: 91,40,25     orb   R25,40          ; R25.6 set again
```

With [0xCA17] = 0 and thresholds of 127 the flag is set again on every pass, three instructions
after it was cleared. The same shape holds for the chain's Wrmego: `an2b Reb,fb` at **0x88E5**,
the timer test (call 0x788D), `orb Reb,4` at **0x88F2**. Both run in the background loop, after and
before the chain, so the chain never sees them clear; an interrupt taken inside the window
lengthens it (the HSO1 handler at 0x576E, vector 0x201A, is among the PCs seen).

Measured over the same 30 s, instruction by instruction (FACT, `probe_cl_window`):

| | HEAD | bb48a9f |
|---|---|---|
| Passes of the chain (0x898C) | 1142, one every 26.27 ms | 1142 |
| The chain's own read of R25.6 at 0x898C | set on all 1142 | set on all 1142 |
| R69.5 (open-loop flag) set | 0 states | 0 states |
| Reb.2 clear (0x88E8-0x88F2) | 0.0608 % of the time, longest 1479 us | 0.0515 %, longest 392 us |
| R25.6 clear (0xA8DF-0xA8E8) | 0.0188 %, longest 320 us | 0.0163 %, longest 85 us |
| Any chain item reading open | **0.0796 %** | **0.0677 %** |
| Expected open samples in 300 | 0.24 | 0.20 |
| 1000 grids of 300 samples, each 0.1 ms later: read 0 / 1 / 2 / more open | 793 / 184 / 22 / 1 | 810 / 172 / 17 / 1 |
| The test's own grid | 1 | 0 |

The same count on the commits between: 771 / 208 / 19 / 2 (4effc30), 799 / 185 / 16 / 0 (b7a459f),
825 / 154 / 17 / 4 (69cffbe and a4d2afd), the test's own grid 0 on each.

### 1.3 Why the reading says "open" (FACT, code)

The dashboard's `closed_loop` for a ledger with `closed_loop = "!ram.olflg"` is
`PhaseProfile::closed_loop` (`emulator/src/phase.rs`): the open-loop flag clear **and every chain
item passing at the instant of the read**. It was written so that a read between the module's clear
of R69.5 (0x8983) and its set (0x89DC) does not read "closed" while the module is in open loop. It
also reads "open" whenever a chain item is itself inside its own clear-and-set window, which the
module's chain never sees. The phase tracker already allows for this (`phase.rs`,
`one_sample_out_of_closed_loop_is_no_change`); the dashboard reading, which the test uses, does not.

### 1.4 The plant's part

None beyond timing (INFERENCE). ae9b449 changes the film's time constant at idle from 0.57 s to
0.57 x 1000 / 795 = 0.72 s, which moves the engine speed by fractions of an rpm, the PIP interrupts
by microseconds and with them where the background loop is at each 0.1 s. Evidence: the window is
the same share of the time on every commit, about one grid in five reads an open sample on each, and
b7a459f already had two such samples outside the counted 300. What would refute it: a commit on
which the share of the time, not the grid's luck, changes.

### 1.5 Verdict and recommendation

**(c)** The ROM does something real (it clears and sets R25.6 and Reb.2 on every pass) that the
check did not allow for; the plant is not involved and the module never left closed loop.

- Restore `open == 0`, read so the instant cannot decide it. Either count a sample open only if it
  still reads open 2 ms later (the longest window measured is 1.48 ms, a pass is 26 ms), or check
  the module's own flag on every sample (`peek8(0x0069) & 0x20 == 0`: R69.5 alone can read "closed"
  falsely but never "open") together with a phase history that holds no OpenLoop after ClosedLoop.
- Generic and better, in the system: give the dashboard reading the tracker's rule, or let a chain
  item's `src` say that the module rewrites it every pass. As it stands the ledger's note on
  `ram.olflg` ("this flag clear with every [phase] chain item passing") is exact only outside those
  windows. The same holds for `ram.half_fuel` (section 3.1).

Confidence: high. It rests on the PC and flags of the sample, the listing, and the instruction-level
count on both trees.

## 2. The -30 C stall

### 2.1 Reproduced

A free key start (`key start`, released when the plant runs), coolant and air at the temperature
given, as `fte1_key_start` does it (FACT, `probe_cold`, logs `csp_<tree>_cold_<T>.log`):

| Coolant C | bb48a9f | a4d2afd (film, tau in seconds) | HEAD (tau in engine cycles) |
|---|---|---|---|
| 20, 0, -7 | runs | runs | runs |
| -20 | **stalls at 1.703 s** (rich) | runs | runs (lambda peaks at 1.57, torque dips to 79 N*m at 1.05 s) |
| -25 | **stalls at 1.741 s** (rich) | runs | runs (lambda 1.84, no torque 1.10-1.30 s, dip to 558 rpm at 1.45 s) |
| -27 | **stalls at 1.759 s** (rich) | runs | **stalls at 1.757 s** (lean) |
| -30 | **stalls at 1.778 s** (rich) | runs (1788 rpm at 4 s) | **stalls at 1.773 s** (lean) |

Times are from the key. On bb48a9f the plant read lambda 0.24-0.31 after the catch (below its rich
limit: no torque), held 500 rpm through the old catch's first second and stalled when it ended. So
VET1 did not start at -30 C before the film, starts with it at a4d2afd (4effc30 to 69cffbe were not
run cold), and ae9b449 is the commit that brought the stall back, now lean. (The 1.78 s of the sweep is bb48a9f's figure to the
digit; HEAD's is 1.773 s.)

### 2.2 What the ROM delivers at -30 C (FACT: listing, bytes, run `csp_head_cold_-30.log`)

| Item | Value | Evidence |
|---|---|---|
| Coolant byte Ra7 | -10 or -11 (2 F a count) | run |
| Crank pulse | high time = [0x0372] x 0xCB73 >> 13 ticks of 2.4 us while Rdc.7 | 0x75E7-0x75F3: `jnb B7,Rdc,75f6; ldw R50,[R0+372]; ml2w R50,cb73; shrdw R50,d` |
| [0x0372] | function **0xC4B2** of coolant ((0, 19661), (-10, 26214), (-20, 37356)) x table 0xC9E2 (all 64 / 64), then a further step at 0x903F-0x9043 (`[R74+94]`, call 0x9804) not traced: the run's 24568 is 0.90-0.94 of the function's value | 0x902A-0x9039 (trace-2 F15, T6); run: 24568 at -30 C, 22112 at -25, 19655 at -20, 12626 at -7, 8565 at 0, 3992 at 20 |
| The pulse at -30 C | 24568 x 52083 >> 13 = 156,199 ticks = 374.9 ms; measured **375.7 ms** on all six injectors at once, open 0.410 s after the key, closed at 0.786 s | run (`inj1 closed at 0.7856 s after 375.70 ms`) |
| Crank pulses before the module leaves crank | **one** for each injector: 5.55 g, 0.925 g a port | run |
| Air a cylinder at the crank | 24.4 kg/h at 207 rpm: 0.655 g, stoichiometric fuel 44.7 mg | run; so the crank pulse is **20.7 times stoichiometric** |
| Leaves crank (Rdc.7 clear) | by 0.90 s, module speed 296 rpm (exit above [0xD524] = 920 = 230 rpm) | run; `profile-trace.md` section 8 |
| Run fuel | LAMBSE 0x0324 = (cell of **0xC6D4** - cell of **0xC684** x [0x015A] / 256) / 128; column by coolant (function 0xC048: -10 counts and below is column 0), base row by Perload 0x0314 (function 0xC08C), after-start row by Atmr1 Rc0 (function 0xC01A: 0 s row 0, 6 s row 2, 15 s row 3) | 0x8A6A-0x8AD7 (`sb2b R3f,R3b` at 0x8AC6, x [0x015A] at 0x8AD0); trace-2 A4, T3 |
| Column 0 | base 128, 124, 123, 122, 118, 111, 105, 102 (rows 0-7); after-start 64, 54, 47, 35, 23, 15, 8, 1 | bytes (`cs_rom.py`) |
| Check by run | [0x015A] = 256. Perload 32862 (row 7): (102 - 64) / 128 = 0.297, read **0.297**. Perload 20324 (row 5.2): (109.8 - 64) / 128 = 0.358, read **0.359** | run. So **2.8 to 3.4 times stoichiometric** in the first second |
| Run pulses | sequential, one a cylinder a cycle from 0.97 s: 71.6, 68.5, 49.3, 39.3, 39.3, 37.8, 35.4, 33.5, 31.1, 30.4, 29.3, 27.4 ms as Fuelpw 0x0320 falls 13520 to 5561 with the load (0.70 to 0.43); later top-up pulses of 3.8 to 21 ms as Fuelpw rises again | run. High time = 2 x Fuelpw + Pwoff ticks (`profile-trace.md` section 3): 2 x 5561 x 2.4 us = 26.7 ms + offset, read 27.4 |
| Spark | 9.8 degrees while cranking, 23.9 from 1.03 s | run |
| Idle air | DUCE 0 at 99-100 %; 46-90 kg/h, manifold 0.47-0.81 of barometric | run |

The module sends the fuel its own tables ask for, with spark and with the idle-air valve wide open.

### 2.3 What the plant makes of it (FACT run; the budget is INFERENCE from the engine file's values)

At -30 C the engine file gives v = 0.045, tau = 8.0 s (both PLACEHOLDER) and u = 0.36, and with
`fuel_film_ref_rpm = 1000` the plant uses tau x 1000 / rpm: 66.7 engine cycles at any speed (40 s
of cranking at 200 rpm, 8.9 s at 900 rpm).

| Time from the key | What happens |
|---|---|
| 0.41-0.79 s | the crank pulse flows; 4.5 % of it is vapour (41.6 mg a port against 44.7 stoichiometric), the rest (0.88 g a port) is film |
| 0.70 s | first combustion (19.9 N*m); the catch at 0.772 s, 247 rpm |
| 0.80-1.05 s | the charges still draw the crank pulse's vapour: lambda 1.0-1.6, torque to 174 N*m, 1108 rpm at 1.08 s |
| 1.10 s | lambda 1.97 / 2.21: the crank vapour is used up |
| 1.15-1.70 s | **combustion 0** (26.9 N*m at 1.10 s), lambda 2.0-2.4; net -51 N*m; 0 rpm at 1.70 s |
| 1.773 s | the plant's stall rule (Run for 1.0 s and under 400 rpm) turns the engine off |

The budget at 1.20 s (906 rpm, 60.0 kg/h: 0.368 g of air a cylinder, 25.1 mg stoichiometric; the
plant burns nothing leaner than lambda 1.6, so it needs 15.7 mg of vapour): the 27.4 ms pulse is
about 65 mg, of which 4.5 % = 2.9 mg is vapour; the film of at most 0.88 g returns 1 / 66.7 of
itself a cycle, 13.2 mg, of which 64 % burns, 8.5 mg; together about 11.4 mg, lambda 2.2. Read:
2.07 / 1.96. With tau in seconds the same film returns more per cycle as the engine slows (the
cycle gets longer), so a lean engine recovers; in cycles it returns the same 1 / 66.7 at any speed,
so it does not.

A/B at -30 C, one switch each (FACT, `csp_head_cold_ab_<n>.log`). **These are experiments to isolate
the cause, not fixes**: each replaces an engine-file curve by a constant or changes the plant's rule
in the probe. Only the held key (n = 12) is something a driver does. The module's memory and
calibration are untouched in all of them:

| Switch | Result |
|---|---|
| none | stalls at 1.773 s |
| tau in seconds (`fuel_film_ref_rpm` removed; n = 1) | runs, 1788 rpm at 4 s |
| tau in cycles only from 1000 to 3000 rpm, seconds at those ends outside (n = 2) | runs, 2054 rpm |
| tau 7 s (n = 3) | stalls at 1.772 s |
| tau 6 s, 5 s, 2 s (n = 4, 5, 6) | runs |
| v 0.06 (n = 7) | stalls at 1.753 s |
| v 0.07, 0.10 (n = 8, 9) | runs |
| u 0.3 (n = 10) | stalls |
| u 0.2 (n = 11) | runs |
| key held in Start for 6 s (n = 12) | stalls at 1.773 s, the starter holds about 200 rpm, combustion returns and the engine runs from 2.2 s (2030 rpm at 5.7 s) |
| film off | never catches (the crank pulse is 20.7 times stoichiometric) |

### 2.4 Verdict and recommendation

**(b)** The stall is lean and is made by the film taking the run fuel. It is not spark, not air and
not the module. It rests on three things the engine file itself marks as unsourced: v(-30) = 0.045
(PLACEHOLDER), tau(-30) = 8 s (PLACEHOLDER), and the use of tau x 1000 / rpm below 1000 rpm
(`fuel_film_ref_rpm` src: "Applied at every speed, below 1000 rpm and above 3000 rpm too
(unsourced)"; its source read 1000-3000 rpm on a warm engine). The last is what moved it (ae9b449).
The placeholder window was chosen from FTE1's and A9L's crank fuel; VET1's ROM is a third case with
half FTE1's crank fuel (20.7 against 36 times stoichiometric) and the same run fuel (3.4 times), and
it falls just outside: any one of tau 6 s, v 0.07 or u 0.2 starts it.

Do not tune a value to make VET1 start. What would settle it, in order:

1. A source for the film's speed dependence below 1000 rpm and while cranking. Until there is one,
   hold tau in cycles only inside the range its source covers (1000-3000 rpm) and in seconds at the
   range's ends outside it. That is a sourced bound, not a fit; the A/B above starts at -30 C with
   it. It must be re-run on the two cases ae9b449 was made for (T4J1's tip-out after the WOT pull at
   5500 rpm, where tau would be a third, not a fifth, of its 1000 rpm value, and ANY1's hot restart):
   not run here.
2. Measured v and tau below 0 C (`film-sources.md`: Lang 2004, Curtis SAE 961186, Shayler).
3. VET1's ROM as a constraint on the placeholders next to FTE1's and A9L's: through VET1's handover
   at -30 C (one 0.925 g crank pulse a port, then 65-170 mg run pulses at LAMBSE 0.30-0.36) the
   vapour lambda has to stay under the plant's 1.6. Whether VET1 has a film model of its own, as
   FTE1 has at 8:6639, whose equilibrium and rate at -30 C would bound tau, is not traced.

A key start at -30 C belongs in VET1's tests once this is decided; none covers it today. It
should be the free key start of section 2.1 and nothing else: the vehicle soaked (the routine's
`ambient` and `engine-temp` both at -30 C, which is a cold-soaked car or a climatic cell, and is said
so in the test), the key turned and released when the engine runs, the result read from the engine
speed and the module's RAM as a datalogger would. No table is poked and no input is held.

Confidence: high that the stall is lean and film-made and that ae9b449 moved it (runs on three
trees, one-switch A/Bs); medium on the recommendation 1, which rests on one run. Refuted if a
sourced film at -30 C has v under 0.05 and a return under 1 / 66 a cycle at 900 rpm: then VET1's
after-start law would not run this engine and the ROM-side trace would be the place to look.

## 3. The rev limit in neutral (`vet1_rev_limit_in_neutral`)

### 3.1 The sample with neither bit

Reproduced (FACT, `probe_rev`, the test's own 80 samples; `csp_<tree>_rev.log`):

| Tree | Speed on the 0.1 s grid | Re1.0 (all fuel) + Re1.1 (half) + neither |
|---|---|---|
| bb48a9f | 5139-5352 rpm | 57 + 23 + 0 |
| 4effc30, b7a459f | 3752-4280, 3756-4317 rpm (the test fails) | 0 + 59 + 21, 0 + 60 + 20 |
| 69cffbe, a4d2afd | 5097-5260 rpm | 22 + 58 + 0 |
| HEAD (ae9b449 on) | 5093-5263 rpm | 28 + 51 + **1** |

The sample (HEAD): sample 12, 1.3 s into the 8 s, 5185.3 rpm, **PC 0x60B7**, Re1 = 0xC0, R60 = 0x99
(bit 0, the half-fuel latch, set), this PIP period 1609 and the last 1610.

The ROM (FACT, listing; the PIP handler, once a PIP):

```
607c: 71,fd,e1     an2b  Re1,fd          ; half fuel cleared
607f: 71,fe,e1     an2b  Re1,fe          ; all-fuel cut cleared
6082: a3,6e,b4,50  ldw   R50,[R6e+b4]    ; the PIP period before this one (0x0334: short offsets are signed); R4c is this one
6086: 98,00,4e     cmpb  R4e,R0          ; period over 65535 ticks: latch off, no bit
6090: 8b,6e,10,4c  cmpw  R4c,[R6e+10]    ; both periods under [0x0390] = 2083 (4000 rpm):
6096: 8b,6e,10,50  cmpw  R50,[R6e+10]
609c: 91,01,60     orb   R60,1           ;   latch R60.0 set
60a1: 8b,6e,14,4c  cmpw  R4c,[R6e+14]    ; both over [0x0394] = 2083 + [0xD78E] 118 = 2201 (3786 rpm):
60ad: 71,fe,60     an2b  R60,fe          ;   latch cleared
60b0: 3b,87,0c     jb    B3,R87,60bf
60b3: 8b,6e,12,4c  cmpw  R4c,[R6e+12]    ; both periods under [0x0392] = 1602 (5201.8 rpm):
60b9: 8b,6e,12,50  cmpw  R50,[R6e+12]
60bf: 91,01,e1     orb   Re1,1           ;   all-fuel cut
60c4: 3e,87,03     jb    B6,R87,60ca
60c7: 30,60,03     jnb   B0,R60,60cd     ; else, with the latch (or R87.6):
60ca: 91,02,e1     orb   Re1,2           ;   half fuel
60cd: ...                                ; decided
```

The injection scheduler uses them at 0x716C-0x719B: with Re1.1 it toggles Re3.1 on each injection
and skips those with it set, with Re1.0 it skips every one (`orb Re7,4` at 0x719B, `jb B2,Re7,71de`
at 0x71C4).

So both bits are clear from 0x607F until 0x60BF or 0x60CA, on every PIP. The sample at 0x60B7 is
inside that. It is not a state between the bands: the latch was set and both periods were above
1602, so 0x60CA set Re1.1 a few instructions later. Measured (FACT):

| | HEAD | bb48a9f | a4d2afd |
|---|---|---|---|
| PIPs in the 8 s; Re1 at 0x60CD: cut / half / neither | 2070: 662 / 1408 / **0** | 2091: 1437 / 654 / **0** | 2069: 597 / 1472 / **0** |
| Neither bit set | 0.490 % of the time (about 19 us of each 3.86 ms PIP; longest 61 us) | 0.479 % | 0.491 % |
| Expected in 80 samples | 0.39 | 0.38 | 0.39 |
| 1000 grids of 80, each 0.1 ms later: 0 / 1 / 2 / more | 684 / 256 / 51 / 9 | 699 / 255 / 38 / 8 | 674 / 265 / 53 / 8 |
| The test's own grid | 1 | 0 | 0 |

On 4effc30 and b7a459f the 20 samples with neither bit are a real state: the engine never reached
the cut and hung in the half-fuel band, crossing 2201 ticks (3786 rpm) where the latch clears
(R60 = 0x98 in those samples). That was the half-fuel torque of those two commits (none at all),
gone with 69cffbe.

**Verdict (c)**, as section 1: the module clears and sets the bits on every PIP and the check reads
them at an arbitrary instant. Recommendation: restore `cuts + half == 80` with a read that cannot
land in the handler: a sample with neither bit is read again 0.2 ms later (the longest window is
61 us), or half fuel is counted from the latch R60.0 (set at 0x609C, cleared only at 0x608B and
0x60AD) where Re1.0 is clear. Confidence: high.

### 3.2 The low edge (5139, then 5111 without the film, 5097 with it)

The whole speed range, not only the grid's 80 samples (FACT, `probe_rev`):

| Tree | Lowest-highest | Troughs min / mean / max | Peaks min / mean / max | Cut episodes in 8 s |
|---|---|---|---|---|
| bb48a9f | 5133-5434 | 5133 / 5147 / 5204 | 5204 / 5303 / 5434 | 63 (127 ms each) |
| a4d2afd (tau in seconds) | 5096-5262 | 5096 / 5107 / 5116 | 5238 / 5248 / 5262 | 37 (216 ms) |
| HEAD | 5088-5264 | 5088 / 5104 / 5113 | 5250 / 5257 / 5264 | 39 (205 ms) |
| HEAD, film removed at the limit (an experiment, not a fix) | 5105-5264 | 5105 / 5112 / 5169 | 5249 / 5256 / 5264 | 44 (182 ms) |

The ROM's part (FACT, section 3.1's listing): the all-fuel cut has no hysteresis and no timer. It
is set on a PIP whose period and the one before are both under 1602 ticks and is off on the first
PIP with a period of 1602 or more, 5201.8 rpm. In neutral the limits are index 2 of 0xD776 (20800
and 16000 = 5200 and 4000 rpm x 4). So how far the speed falls below 5202 rpm is the plant's: the
deceleration without fuel times the time until fuel burns again.

One PIP at a time after the cut lifts (FACT, `csp_head_rev.log`, `csp_bb48a9f_rev.log`,
`csp_head_rev_film_off.log`; net torque in N*m):

| PIPs after the decision | bb48a9f | HEAD, film off | HEAD |
|---|---|---|---|
| 0 (period 1602 or 1603) | 5193.7 rpm, -64.7 | 5192.7 rpm, -64.7 | 5189.4 rpm, -64.7 |
| 1-2 | -64.6 | -64.6; the first injector opens | -64.6; the first injector opens |
| 5-6 | -64.5 | it closes (13.7 ms, 3.55 PIP periods, 426 degrees of crank) | it closes |
| 6 | **+112.2** at once (reported lambda 2.49, fuel 1.40 g/s), 5150.5 rpm | -64.4 | -64.4 |
| 8 | +123.1 | **-30.0** (the first cylinder), 5119.0 rpm | **-32.1**, 5115.5 rpm |
| 10 | +31.5 (lambda 0.83) | +4.4 | +0.2 |
| 12 | +30.9 | +38 (three cylinders: half fuel) | +32.8, then 34.0, 35.2, 36.2 ... 38.0 over 16 more PIPs |

- The coast is 2454 rpm/s (5189.4 to 5122.9 rpm in 27.1 ms at -64.5 N*m).
- bb48a9f counted an injector's fuel for its whole bank when the injector closed, 6 PIPs (23 ms)
  after the decision, and its torque came in one step (and larger at one third of the fuel than at
  all of it: the banks' mean lambda passing the best mixture, which is also why its peaks reach
  5434 rpm). 5194 - 2454 x 0.023 = 5137 against the 5133-5147 read.
- From 4effc30 the fuel is counted into the port when the injector closes and drawn at that
  cylinder's intake (bottom dead centre), 2 PIPs later, and from 69cffbe each cylinder gives its own
  torque: the first at 8 PIPs (31 ms), then one every 2 PIPs (with half fuel every other injection
  is skipped, and the three fuelled cylinders are one bank: 1-4-2-5-3-6). 5193 - 2454 x 0.031 - 7
  (the two PIPs at -30 N*m) = 5110 against the 5105-5112 read with the film off.
- The warm film (v 0.47, tau 0.57 s x 1000 / 5200 = 0.11 s) has half drained during the cut, so the
  first charges after it are leaner (the bank reads lambda 1.45 where it reads 1.25 with no film)
  and give less torque for about 16 PIPs: 8 rpm more (troughs 5104 against 5112).

**Verdict (a)** for the edge. The old 5100 held because the old plant burned fuel the moment an
injector closed, for all its bank's cylinders. The ROM fixes only the 5201.8 rpm; the trough is
that less the coast over the delay, and the delay now has the pulse's length and the intake in it.
Recommendation: keep an edge near 5050 but state it from the trace, not from the run: 5202 rpm less
2454 rpm/s over 8 to 12 PIPs of 3.86 ms (76 to 114 rpm) is 5088-5126, so `lo > 5050` leaves about
40 rpm. The upper edge can come down: the peaks are 5264 now (5434 before, off the grid).
Confidence: high on the mechanism (PIP-by-PIP runs on both trees); the figures move with the
plant's inertia, which the engine file leaves UNKNOWN (0.25 kg*m2 from the coast above).

## 4. What the recommendations do and do not touch

Every recommended check observes: it reads the engine speed, the plant's mixture and the module's
RAM (R69, R25, Reb, Re1, R60, the PIP periods) and the image's bytes, as a datalogger or a dyno
operator would. None changes the module's calibration, RAM or code, and none holds a plant input at
a value an engine would not have. The existing tests' conditions are kept and are a dyno cell's:
`started_hot` starts the engine on the dyno at 700 rpm with the coolant set to 88 C, and the cold
start sets coolant and air to the soak temperature. The only plant change proposed (section 2.4
item 1) is physical modelling: the range of speed over which the film's measured time constant is
scaled. The film switches of sections 2.3 and 3.2 are experiments.

All runs are on 3752246 (this worktree was moved from bb48a9f to 3752246 before the first run) or
on the older commit named.

## 5. Runs

```
# HEAD (any checkout): every log of this note, about 3 minutes after the build
research/05-hardware-io/vet1-definition/tools/cold_start_plant.sh emulator research/05-hardware-io/vet1-definition/runs/csp_head
# an older tree
git worktree add --detach /tmp/vet1-before bb48a9f
research/05-hardware-io/vet1-definition/tools/cold_start_plant.sh /tmp/vet1-before/emulator research/05-hardware-io/vet1-definition/runs/csp_bb48a9f window rev cold
# one probe by hand, with the probe copied to emulator/tests/zz_vet1_cs.rs
cd emulator && VET1_T=-30 VET1_EVERY=50 VET1_PULSES=1 cargo test --test zz_vet1_cs probe_cold -- --nocapture
cd emulator && VET1_PIPS=0.3 cargo test --test zz_vet1_cs probe_rev -- --nocapture
# calibration bytes and listings
python3 research/05-hardware-io/vet1-definition/tools/cs_rom.py research/09-calibrations/50a1cbf8/roms/VET1.BIN
cd emulator && cargo build --release --bin eec-dis && ./target/release/eec-dis ../research/09-calibrations/50a1cbf8/roms/VET1.BIN a8b3 30
# the stock tests
cd emulator && cargo test --test engine_vet1 vet1_starts_idles_and_closes_the_loop -- --nocapture
cd emulator && cargo test --test engine_vet1 vet1_rev_limit_in_neutral -- --nocapture
```

Logs: `csp_head_window.log`, `csp_head_window_instr.log`, `csp_head_rev.log`,
`csp_head_rev_film_off.log`, `csp_head_rev_film_sec.log`, `csp_head_cold_<T>.log`,
`csp_head_cold_ab_<n>.log` (n as in section 2.3), and the same names under `csp_bb48a9f_` and
`csp_a4d2afd_`. The rows for 4effc30, b7a459f and 69cffbe were run in the scratch worktree with the
probe as it stood then; their logs are not kept (the script reproduces them).

## Still open

- Which reading the dashboard's `closed_loop` should be (section 1.5), and the same question for
  every ledger whose chain names a flag the module rewrites on every pass: only VET1's three
  (Reb.2, R25.6, Re1.1) were looked at.
- Whether VET1 has a transient-fuel or film model of its own, and what it holds at -30 C
  (section 2.4 item 3). Not traced.
- Whether VET1 repeats the crank pulse on a longer crank and after how many PIPs: one pulse an
  injector was seen in the 0.78 s before the catch, and a second crank with the key held
  (`csp_head_cold_ab_12.log`); the scheduler's rule is not traced.
- v(T) and tau(T) below 0 C and the film's speed dependence below 1000 rpm: PLACEHOLDER and
  unsourced, as the engine file says. The range rule of section 2.4 is run for VET1 at -30 C only.
- The multiplier [0x015A] of the after-start term: it read 256 in this run where function
  0xC5FA gives 154 for this coolant (trace-2 F12 reads it "once, cold, at start"); when it is
  loaded and stepped is not traced. With 256 the two checks of section 2.2 fit to 0.001.
- The plant counts a pulse's fuel when the injector closes. At the limiter the pulse is 426 degrees
  of crank, so part of it reaches an open valve earlier; the 8 PIPs of section 3.2 may be long by
  up to the pulse (INFERENCE; nothing sourced).
- The old plant's torque at lambda 2.49 (section 3.2) is read from the run only; its code is gone.
