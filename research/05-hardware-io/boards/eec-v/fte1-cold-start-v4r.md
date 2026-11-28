# FTE1 (CDAN4-1ade4466): the cold start, the catch rule and the after-start fuel (V4-R)

Research with runs, 2026-11-27, branch `eecv-v4` at 1f5d03b. Labels: FACT = code bytes or a run;
INFERENCE = reasoned (with what would confirm it); UNKNOWN = not found. Addresses are `bank:addr`; image
`research/09-calibrations/CDAN4-1ade4466/roms/FTE1.BIN`. Tools: `eec-bench` as the test suite built it
from the clean tree at 1f5d03b (13:57), copied to the scratchpad; listings from the `integration`
worktree's `eec-dis` (built 25 Nov) through an inline-argument aware wrapper (scratchpad `cs/sd.py`).
No tracked file was edited and nothing was committed. The prototype of section 6 lives in a scratch
copy of `emulator/` (scratchpad `proto/`, its own target folder), built at `-j 8` while a rerun of the
suite was executing tests (not compiling); it is a test of the model, not a proposal for the code as
written. Reading aids are those of `fte1-idle-air-v4r.md`. Open items 5.1, 5.2 and 8 of
`fte1-start-and-pump-v4r.md` and item 1 of `fte1-fuel-v4r.md` section 9 are the subject.

## Summary

1. **After-start fuel (issue 3) is traced.** Open-loop LAMBSE = (base table **1:2B12**, coolant x load) -
   (after-start table **1:2AC2**, coolant x time since the module left crank, word 0x1682 in 1/8 s), x
   0.953; cells are 1/128 lambda. The after-start term is gone at 100 s. Closed loop is held off for
   25 s (hot), 35 s, or 100 s (0 F and below) by function **1:56C6**; a warm engine in open loop uses
   table **1:2A72** (rpm x load) instead. Checked by run at 88, 20 and -20 C and by `poke_cal` (section 1).
2. **The cold crank fuel is film-building, by the ROM's own numbers (issue 1).** At -30 C the crank law
   supplies 36 times stoichiometric and the run law, a quarter of a second later, 3.4 times; the
   module's own film model starts at its equilibrium mass, not at 0 (8:6639); its
   equilibrium film is 5 times larger cold (table 1:2C3A). The plant has no film, so it reads the crank
   pulse as a flood (section 2, section 4).
3. **The -30 C crank that never catches is an emulator gap, not the mixture.** A pulse longer than
   349.5 ms (one turn of the 16-bit timer; below about -23 C) is closed by a software-timer retry that
   reads the 8065's HSO pin state at **byte 0x18**; the emulator returns RAM (0) there, so the
   injectors never close, and the plant's catch rule counts fuel only when one closes (section 3).
4. **The catch rule and the starter are what start FTE1 at 40 C and below today (issue 2), and A9L at
   every temperature run**; A9L for a second reason: it fires all eight injectors on every PIP while
   cranking and the plant counts one pulse per cycle (section 4, 5.2).
5. **Proposed model**: per-opening fuel accounting; a port film with a vapour share v(T), time
   constant tau(T) and unburned share u(T) as curves in the engine file's `[plant]`, replacing
   `cold_fuel_loss`; combustion while cranking, a starter torque curve from the engine file, catch on
   overrun, and the rich partial burn from the first firing (section 5).
6. **Prototype** (scratch copy, placeholder values): with all of it FTE1 starts on combustion at -30,
   -20, -7, 0, 20, 40, 60 and 90 C, warm starts unchanged; the catch and starter change without the
   film stops the starts at 40 C and below; the 20 C start is sensitive to the film values; A9L does
   not start until its crank fuel is counted (section 6). The film values need a source: none was
   readable here.

## 1. After-start and warm-up fuel: the open-loop LAMBSE (FACT, code and run)

The open-loop LAMBSE is computed in the fuel task at 8:509F-8:523B, once for both banks, into word
**0x03A4**; 8:555C then picks each bank's value and its source byte (0x13E6 / 0x13E7), and 8:520B /
8:5224 store the bank words 0x1322 / 0x1324. 0x8000 = lambda 1.0. Table cells are 1/128 lambda
(0x80 = 1.0).

### 1.1 The two open-loop laws

| Source byte | When | Law | Bytes |
|---|---|---|---|
| **4** (cold and after-start) | not (Ra8 bit 2 and R93 bit 2) | LAMBSE = (**base** x F_act - **after-start**) x M x [0x1320] / 256 x F_1714 | 8:50BE-8:516E |
| **5** (warm open loop) | Ra8 bit 2 and R93 bit 2 | LAMBSE = **warm table** x F_ect x F_act x M x [0x1320] / 256 x F_1714 | 8:5173-8:51E9 |

| Term | Address | Axes and values |
|---|---|---|
| Base | table **1:2B12** (`Rf4+0x56E`), 10 columns x 8 rows, bytes | column = byte function **1:2242** of the coolant byte R79 (2 F a count; blended with the air byte by 8:546B with weight 0, so coolant x 127/128): -10 (-20 F) and below -> column 0, 30 (60 F) -> 4, 45 (90 F) -> 6, 97 (194 F) and up -> 9. Row = word function **1:2286** of the load word 0x135C (0x8000 = 1.0; equal to 0x135A in every run): 0.1 -> row 0, 0.8 and up -> row 7 |
| After-start | table **1:2AC2** (`Rf4+0x51E`), 10 x 8, bytes | column as the base. Row = word function **1:21F8** of the word **0x1682**, the time since the module left crank in **1/8 s** (run: 8 counts a second): 8 (1 s) and below -> row 0, 16 (2 s) -> 1, 80 (10 s) -> 3, 320 (40 s) -> 6, 800 (100 s) and up -> 7. Row 7 is all 0: the term is gone 100 s after the start at any temperature |
| Warm table | table **1:2A72** (`Rf4+0x4CE`), 10 x 8, bytes | column = word function 1:297C of the rpm word 0x0182 (500 rpm -> 0, 1000 -> 2, 4000 -> 8, 5000 -> 9); row = word function 1:2994 of 0x135C (0.2 -> 0, 0.5 -> 3, 0.75 -> 6, 0.8 -> 7). 128 (1.0) at low load, 90-115 (0.70-0.90) at high load and speed: the table behind the 0.78-0.81 of fte1-fuel-v4r.md section 6 |
| F_act | byte function 1:29AC of the air byte R7A | flat 0x40 = 1.0 |
| F_ect (source 5 only) | byte function 1:2A28 of R79 | flat 0x80 = 1.0 |
| M | 8:52D7 | 0x80 = 1.0 by default. With byte 0xD2 bit 7 set (it reads 0xFF in every run), R93 bit 6 clear (R93 read 0x00, 0x02, 0x82 in the runs) and calibration byte 1:32F7 = 6 (above 3), both branches give the constant **0x7A = 0.953** (8:5365, 8:537B). With R93 bit 6 set the rpm function 1:29B8 is used instead while not (Ra8 bit 2 and R93 bit 2) (0.953 to 1200 rpm, 1.0 from 1300), else 0x7A again (8:5331-8:5384). Other cases: Rb6 bit 2 -> function 1:3412 of load; Ra0 bit 2 -> function 1:2A56 of word 0x1276; Ra2 bit 1 -> functions 1:29F0 / 1:2A0C with 1:4286 / 1:3D4A of byte 0x0855 |
| [0x1320] | 8:4F04-8:4F5B | set once from word function 1:2A36 of coolant (flat 0x0100 = 1.0; 1:26A8 with Rc2 bit 0, also flat), then stepped one count toward 0x0100 each time timer 0x1669 passes byte function 1:28F0 (flat 46). With these flat tables it is 1.0 (run: 256) |
| F_1714 | byte function 1:33CE of byte 0x1714 | flat 0x80 = 1.0 |
| Alternates | Rc2 bit 0 | base table 1:26DA instead (all 128) |

Tables as read (decimal, 1/128 lambda; columns left to right are cold to hot, rows top to bottom are
low to high load for the base and warm tables and early to late for the after-start table):

```
Base 1:2B12 (coolant x load)             After-start 1:2AC2 (coolant x time)      Warm 1:2A72 (rpm x load)
115 115 115 128 128 128 128 128 128 128   74 42 35 29 24 23 23 23 20 12   128 128 128 128 128 128 115 115 115 110
113 114 114 114 121 122 121 121 121 128   68 40 31 28 23 17 19 19 19 12   128 128 128 128 128 128 115 113 112 104
108 110 110 110 114 118 121 121 125 128   49 47 29 26 22 15 13 13 13  5   128 128 128 128 128 128 111 110 109  99
106 110 110 110 110 118 118 122 128 128   40 40 22 24 12 12 12 12 10  0   128 128 128 128 128 105 105 105 104  96
106 106 110 110 110 118 118 122 128 128   35 31 22 23 10 10 10 12 10  0   128 128 128 128 128 105 102 101 101  94
106 106 110 110 110 118 118 122 128 128   35 31 22 20 10  0  0  3  3  0   113 113 113 113 115 105 100  99  97  92
106 105 105 105 105 113 113 115 115 115   35 31 22 18 10  0  0  0  0  0   105 105 105 105 105 105 100  96  93  90
100 100 100 100 100 109 113 115 115 109    0  0  0  0  0  0  0  0  0  0   105 105 105 105 105 105 100  96  93  90
```

Values at the temperatures that matter (computed from the bytes with the ROM's interpolation; load 0.2;
before the 0.953 of M):

| Coolant C | Column | Base | After-start at 0-1 s / 2 s / 5 s / 10 s / 20 s / 40 s | Base - after-start as lambda at 0 / 2 / 10 / 40 s | With M (x 0.953) at 0 / 40 s |
|---|---|---|---|---|---|
| -30 | 0.0 | 113.0 | 74 / 68 / 54 / 40 / 35 / 35 | 0.305 / 0.352 / 0.570 / 0.609 | 0.29 / 0.58 |
| -20 | 0.8 | 113.8 | 48 / 46 / 47 / 40 / 32 / 32 | 0.511 / 0.533 / 0.577 / 0.641 | 0.49 / 0.61 |
| -7 | 1.96 | 114.0 | 35 / 31 / 30 / 23 / 22 / 22 | 0.615 / 0.646 / 0.713 / 0.716 | 0.59 / 0.68 |
| 0 | 2.59 | 114.0 | 32 / 29 / 28 / 23 / 23 / 20 | 0.645 / 0.662 / 0.710 / 0.737 | 0.61 / 0.70 |
| 20 | 4.5 | 121.5 | 24 / 20 / 19 / 12 / 10 / 5 | 0.766 / 0.793 / 0.855 / 0.910 | 0.73 / 0.87 |
| 40 | 6.38 | 121.0 | 23 / 19 / 15 / 12 / 11 / 0 | 0.766 / 0.797 / 0.852 / 0.945 | 0.73 / 0.90 |
| 90 | 8.96 | 127.7 | 12 / 12 / 7 / 0 / 0 / 0 | 0.901 / 0.901 / 0.994 / 0.998 | 0.86 / 0.95 |

Checks by run (FACT):
- 88 C: 0x1322 = 24400 on the first run pass (load 0.72: 100 counts x 244), 27572 (113), then 27816
  (114) to 3 s, 28060 (115) at 3.2 s, 28304 (116) at 4 s: every value is a whole count x 244 =
  256 x 0x7A / 0x80. 0.745, 0.841, 0.849, 0.864 of the start note are these.
- 20 C: 21716 (89), 22936 (94) at 1.5 s, 24400 (100) at 3 s; computed 101.3 at 17 counts and load 0.21.
- -20 C: 13664 (56), 14640 (60) at 2 s, 15616 (64) at 3 s.
- `poke_cal` of the first two rows of 1:2AC2 to 0: at 88 C the word goes from 27572 to 30988 (113 to
  127 counts) and the plant's lambda at 3 s from 0.835 to 0.929; at 20 C from 21716 to 27572 (89 to 113)
  and 0.943 to 1.133. The table is the after-start term.

### 1.2 When each law runs, and the end of open loop

| Flag | Rule | Bytes |
|---|---|---|
| Ra8 bit 2 ("warm-up time over") | set when word 0x14E2 is above 0x3E80 and 0x1682 has reached word function **1:56C6** of coolant (signed): 200 F and up -> 200 (**25 s**), 16 F to 180 F -> 280 (**35 s**), 0 F and below -> 800 (**100 s**); 88 C gives 30 s. Otherwise by a second copy of the delay, 8:30B1 on bytes 1:25A8-1:25AC: counter R7C at or above 27 with byte R78 at or above 0x5A (1:32ED), 35 between, and 100 (with R7D at or above 2) with R78 at or below 5 (1:32EE) | 8:57A6-8:57CF, 8:30B1-8:30D6 |
| R93 bit 2 ("warm") | byte timer 0x1713 above 5; the timer is held at 0 until the coolant byte reaches 0x5A (180 F), with hysteresis to 0x50 (160 F) | 8:57D2-8:57FE |
| Open or closed | 8:4F5F-8:509D gathers the open-loop demands into R95 bit 1 and R82; closed loop needs Ra8 bit 2 among them (8:500D), so **no closed loop before the 1:56C6 time** | 8:4FB1-8:509D |
| Closed loop | source byte 0, both bank words left to the HEGO limit-cycle code: per bank a jump and ramp from the switch state, limits 0x599A..0xA666 (0.70..1.30) at 8:5BA1 | 8:523D-8:52D6, 8:5819-8:58EF, 8:5982-8:5BB7 |

So from the first run pass the module is on source 4; cold it stays there until the engine is warm
(180 F) or the loop closes after the 1:56C6 time; a warm engine goes to closed loop at 25-30 s (run:
1.0 at 31 s), or to source 5 when a demand holds it open.

### 1.3 The source byte's cases (8:555C-8:563B, per bank; R2a is 4 or 5 from above)

| Byte | Condition (first that holds) | LAMBSE |
|---|---|---|
| 9 | word 0x046A below [1:40D0], or R9d bit 4 set; and word 0x14DC at or above 0x6400 | 0x03A4 |
| 1 | the same first test with 0x14DC below 0x6400 | table 1:336B (`Rf6+0x81`, 7 columns) of functions 1:51F6 (rpm) and 1:5172 (load), x 256 |
| 1 | byte R7b below 0x18 and Rb6 bit 2 clear | 0x8000 (the term is compiled as 0x8000 - 0 / 0x18); R7b reads 0x18 in the runs, so not taken |
| 8 | Rbe bit 7 | the bank word at 0x0466 |
| 0x0C | R80 bit 3 | word 0x04F0 |
| 7 | byte 0x0425 bit 6, and byte 0x0426 has this bank's bit | 0x6CCD (0.85) for bit 0x20 (bank 1) / 0x10 (bank 2); else 0x9333 (1.15) for bit 0x80 / 0x40; neither bit: not this case |
| 2 | Rcf bit 4, and R95 bit 1 clear or word 0x03A6 below 0x03A4. **Never**: Rcf bit 4 is set only at 1:C713, behind `cmpb R0,0` / `je` (1:C70E), which always jumps | 0x03A6, which 8:548A then holds at 0x7333 (its ramp runs only with Rcf bit 4) |
| 4 or 5 | otherwise | 0x03A4 |
| 0 | closed loop (8:5243) | the bank's limit-cycle word |

Where the flags come from (FACT, bytes; the names INFERENCE):

| Case | Source |
|---|---|
| 9, 1 (table) | 0x046A is the working injector duty limit (8:5E48-8:5E77): the calibration's [1:40D0], less byte 0x0473 << 5 with Rb9 bit 1, 0 with Rad bit 3 or Rba bit 7, halved with R9d bit 4. R9d bit 4 is set in the PIP handler (1:6BA9-1:6BBC: period word R8D against word 0x083C, Ra0 bit 0, R9d bit 5, Rb1 bit 3, byte 0x14FA bit 6) and cleared at 1:6B5C. So these are the fuel-limiting states. 0x14DC = (word 0x08D0 + R42) << 2 (8:F4C5-8:F4EB) |
| 1 (0x8000) | R7b counts PIPs up to 0x18 (1:6D53) and is cleared at 8:6AA0 with Rba bit 7; the ramp it would drive is multiplied by the immediate 0 |
| 8 | Rbe bit 7 is set at 1:BC43, after the records 0x09BE, 0x09C2, 0x09C4 (DTC table 1:5942: **P1132, P1151, P1152**, HO2S lack of switching) are tested, and at 1:F1A1-1:F52C; cleared at 1:F650. The bank words 0x0466 come from 8:AD15-8:B18F and 1:BB82, 1:BC15: the HEGO monitor's forced mixture |
| 7 | byte 0x0425 is written at 30 sites from 1:E51E to 1:EDB0 and 0x0426 at 1:E623-1:F078, the same monitor region; which test sets bit 6 was not followed |
| 0x0C | R80 bit 3 is set by the state machine 8:6FF4-8:7023 (state 4 to 5 with Rc6 bit 3 and R8a bit 3 clear, R8b bit 3 set, timer 0x167E at 0); word 0x04F0 from 8:AE87 and 8:B1F1. Which test this is was not followed |

None was set in a start run: the byte read 0 in crank, 4 from the first run pass, 0 in closed loop.

## 2. The cold cranking fuel, and what the ROM itself says about where it goes

### 2.1 What is injected (FACT, code 8:5F1F-8:5FEB and runs)

Word function **1:28A0** (signed; x = coolant byte, 2 F a count): 127 and up -> 123, 95 -> 98, 50 -> 197,
40 -> 328, 20 -> 655, 10 -> 1229, 0 -> 1966, -10 and below -> 4915. The crank mass word is 0x132E =
function x speed term x pressure term x 8 / 64 (run: 705 at 90 C, 35019 at -30 C); the pulse is
0x132E x 0x5B8D >> 13 ticks plus the battery offset, held as a **24-bit** close time (1:7E95-1:7EAF).

| Coolant C | Function | 0x132E | Pulse ms | Fuel per cylinder per cycle | Cylinder air g (200 rpm) | Supplied air : fuel | As lambda |
|---|---|---|---|---|---|---|---|
| 90 | 100 | 705 | 10.8 | 27.0 mg | 0.33-0.38 | 13.1 | 0.90 |
| 20 | 426 | 3042 | 46.4 | 115 mg | 0.42-0.47 | 3.9 | 0.26 |
| 0 | 885 | 6305 | 96.2 | 238 mg | 0.48 | 2.0 | 0.14 |
| -7 | 1251 | 9283 | 141.6 | 351 mg | 0.49 | 1.4 | 0.095 |
| -20 | 2556 | 18211 | 277.9 | 688 mg | 0.52 | 0.75 | 0.051 |
| -30 | 4915 | 35019 | 534.3 | 1.32 g (the mass word 0x1364 saturates at 65535 = 886 mg) | 0.54 | 0.40 | 0.028 |

Fuel: FACT (run, word 0x1364 x 2^-25 lb; at -30 C the pulse x the injector slopes). Air: FACT at 90 and
20 C (the start note's runs); the colder rows scale the 20 C figure by air density (INFERENCE).

### 2.2 The module does not expect that fuel to burn (FACT bytes; the reading INFERENCE)

1. **Its own run fuel is far leaner than its crank fuel at the same coolant.** On the first run pass at
   -30 C the open-loop law of section 1 asks for lambda 0.29 (3.4 times stoichiometric); a quarter of a
   second earlier the crank law asked for 36 times. At -7 C: 0.59 against 0.095. At 20 C: 0.73 against
   0.26. At 90 C: 0.86 against 0.90. The crank and run laws meet when warm and part by a factor of 10
   at -30 C. A module that expected the crank fuel to reach the charge could not also run the engine on
   a twelfth of it one cycle later.
2. **Its fuel film model starts full.** The transient fuel task keeps a film mass (0x025C:0x025E) that
   it moves toward an equilibrium mass (0x0260:0x0262) and adds or takes fuel accordingly (1:7682-1:779D).
   On its first pass (Ra9 bit 7 clear) it does not start the film at 0: it copies the equilibrium mass
   into it (8:6639-8:6659). Run, 20 C: both words read 0 to 2.0 s after the start edge and the
   equilibrium value at 2.5 s, 1.6 s after the module left crank; what holds the first pass back that
   long was not traced. The calibration's own statement is that the port film is already laid when the
   film model begins; the crank fuel and the first run pulses are what laid it.
3. **The equilibrium film is several times larger cold.** Table **1:2C3A** (`Rf4+0x696`, 10 x 8; column =
   byte function 1:2BCE of coolant: -40 F -> 0, 80 F -> 3, 120 F -> 5, 240 F -> 9; row = word function
   1:2BDA of load: 0 -> 0, 0.6 -> 6, 0.8 -> 7), x 3 x word function 1:2C22 of rpm:

   ```
   row 4 (load 0.4): 106  93  71  56  45  39  29  23  21  20
   row 7 (load 0.8): 213 186 141 113  90  78  57  46  42  40
   ```
   5.3 times as much at -40 F as at 240 F; 2.3 times as much at 30 C (column 3.1) as at 80 C (column
   6.9). The per-event gain by coolant, word function 1:2BFA, is 2990 at 250 F, 3482 at 180 F, 5857 at
   120 F, 10650 at 40 F and 14008 at 0 F (4.7 times). The rate tables are 1:2D7A with 1:2CDA (emptying)
   and 1:2D2A with 1:2C8A (filling), through 8:6722 (corrected 2026-11-27 from the reverse by
   fte1-plant-regressions-v4r.md section 1.4, which also reads word 0x0272 as the film time constant in
   1/256 s). The film words' unit was not derived
   (**INFERENCE** that it is the fuel mass scale of 1:77A5: run at 20 C idle, equilibrium 2.79e6 against
   4.0e6 for one injection, 0.7 of an injection). Confirming it: integrate 0x0256:0x0258 over a throttle
   step against the change of 0x025C.

So the ROM's design, read from its own numbers: a cold crank pulse is mostly wall film; a few per cent
of it has to evaporate to give a charge that fires; and running then needs only the after-start law
because the film is in place.

### 2.3 Sources for the physics (cited; none is FTE1-specific)

- [CE] Cragoe and Eisinger, "Fuel Requirements for Engine-Starting", SAE 270001 (1927), abstract
  (https://saemobilus.sae.org/papers/fuel-requirements-engine-starting-270001): starting is specified
  as possible "with a 1 to 1 mixture supplied at the lowest temperature" (about **5 % evaporated**) and
  in 10 revolutions "with a 2 to 1 mixture" (about **15 % evaporated**); the vapour mixture at the first
  explosion is "practically always the same (about 20 to 1 air-fuel ratio)". FACT that the abstract says
  so (page fetched); the paper's curves are behind a paywall and were not read.
- [SC] Santoso and Cheng, "Mixture Preparation and Hydrocarbon Emissions Behaviors in the First Cycle of
  SI Engine Cranking", SAE 2002-01-2805, abstract
  (https://sae.org/publications/technical-papers/content/2002-01-2805/): the share of the injected fuel
  that reaches the charge in the first cycle falls with coolant temperature and with the amount
  injected. From a search summary of the abstract only (not read): INFERENCE until read.
- [CV] Cipollone, Villante and Sughayyer, "On-line identification of fuel dynamics for a model-based
  injection control", SAE 2005-01-0064 (read in full, pages 1-4): Aquino's film model, df/dt = x i/T -
  f/tau, fuel to the cylinder = (1 - x) i/T + f/tau; "the mass of the fuel-film on the intake walls in
  cold engine conditions (coolant at 30 C) is about 4 times that experienced in hot engine conditions
  (coolant at 80 C)". FACT (text).
- Aquino, SAE 810494, and Curtis et al., SAE 961186 (a film model with in-cylinder films, to 290 K): as
  `emulator/docs/plans/engine-physics.md` section 4.4 cites them; not re-read.

Against [CE]: FTE1 supplies [CE]'s two reference mixtures, 2 : 1 at 0 C and 1 : 1 at about -13 C, and
0.4 : 1 at -30 C. [CE] gives no temperature for them (the 5 % and 15 % points are the fuel's), so this
shows only that the crank function is of the classic starting-rule size (INFERENCE). Against [CV]:
FTE1's own film table gives 2.3 times between 30 C and 80 C where [CV] says about 4.

## 3. The -30 C crank that never catches (FACT, code and run): an emulator gap, register 0x18

| Step | Finding | Evidence |
|---|---|---|
| The pulse | 534 ms = 100,190 ticks: longer than the 16-bit timer's 65,536 ticks (349.5 ms). The ROM holds the close time in 24 bits (word [0x0216 + 2n], byte [0x0236 + n]) | 1:7E95-1:7EAF |
| A close too far away | when the close is more than 0xFFFF ticks ahead the ROM writes no close; it queues HSO command **0x9F** (code 0x1F with the interrupt bit: a software timer) 10,000 ticks (53 ms) ahead, once (R8D bit 5) | 1:7F03-1:7F4B |
| The retry | the 0x1F handler 1:7FEA -> 1:7F6B clears R8D bit 5 and re-runs the close for each injector n whose bit n of **byte 0x18 is set** and whose bit n of byte 0x10 (HSO pending) is clear: `jnb Bn,R18` / `jb Bn,R10`, n = 7..0 | 1:7F6B-1:7FD5 |
| Register 0x18 | the 8065's HSO output state (io-timing.md section 7.1; HWREF Table 6-5), which that note already lists as byte-read by CDAN4. The emulator returns the RAM byte: `bus65.rs` `sfr65_peek8`, the `_ => self.mem[a]` arm (about line 1195). It reads **0** throughout | run: byte 0x18 = 0 for 3 s of cranking |
| Effect | the retry sees no injector open, never closes one, and the next batch's open lands on pins already high. Injector commands at -30 C: 0xA0 at 0.413 s, 1.013 s, 1.613 s...; **no 0x00**; 0x9F once after each; `hso_pins` = 0xFF. The same at -24, -26, -28 C; at -22 C (343 ms) the close is written (0.756 s) | runs |
| Why the plant never leaves Crank | `fuel_since_crank` adds an injector's high time only when the pin clears (`periph.rs` 887, `engine.rs` 2014 and 2088), so with no close it stays 0 and `fired` is never true (`engine.rs` 1836). The mixture reading (0.034) is the injectors flowing all the time | code, run |
| Check | the same run with the host writing the HSO pin byte to RAM 0x18 every 2 ms: 0x9F repeats every 53 ms (0.468, 0.521, 0.575, 0.628 s), **0x00 at 0.9485 s** (535 ms after the open), and the plant catches at 0.95 s | run |

So the -30 C case is not the mixture and not the ROM. Generic fix: `sfr65_peek8` returns the low byte of
the HSO pin state for 0x18 (the periph's `hso_pins`), for every 8065 strategy. The same read at 1:7E41
(`ldb R4b,R18`) decides, for a run pulse shorter than 0x96 units, whether the injector is still open:
with 0 it always takes the "closed" branch. Run with the register reading the pins: FTE1's 20 C and
-20 C starts move in the third digit (1121 / 1198 rpm at 2 / 3 s both ways; lambda 0.832 against 0.834),
and RUTH (also an 8065) starts at -7, 20 and 88 C both ways, up to 60 rpm apart in the first 2 s and
the same from 5 s. Word reads of 0x18 return RAM as well (`sfr65_read16`). After the fix a -30 C start still fails on today's plant, for the reason of section 4: lambda 0.03,
no torque, 500 rpm on the starter, stall at 1.95 s (run, with the host-fed register).

## 4. What the plant does with it (emulator/src/engine.rs at 1f5d03b; FACT, code and runs)

| Line | What | Problem |
|---|---|---|
| 484-496 | `cold_fuel_loss` 0.3, `cold_fuel_ref_c` -7, `warm_fuel_c` 80, `crank_rpm` 200 (470), `stall_rpm` 400, `ego_warmup_s`, `torque_per_gram`, `fmep_bar` set in `EngineConfig`'s constructor | engine values in code, not in a file |
| 2215-2223 | every gram injected is charged to the charge it was injected for, less a share that is linear in coolant from 0 at 80 C to 30 % at -7 C and constant below | no film: the crank pulse of section 2 reads as lambda 0.31 at 20 C, 0.13 at 0 C, 0.06 at -20 C. The loss does not grow below -7 C |
| 1163-1172 | `mixture_efficiency`: no torque outside lambda 0.5..1.6 until 1 s after the catch | right for a vapour mixture; it is being fed the supplied mixture |
| 1835-1840 | Crank becomes Run 0.5 s into the crank when any injector has closed and any spark has fired | the mixture is not asked |
| 1846-1848 | in Crank the speed is pinned at `crank_rpm` | combustion cannot raise it; only the mode change can |
| 2296-2298 | combustion counts only in Run | so "the engine fired" cannot be seen while cranking |
| 2349-2350, 2413-2414 | 80 N m of starter below 500 rpm for 0.8 s of Run and while the key holds Start | 500 rpm with no combustion: above FTE1's 225 rpm run threshold and its 300 / 350 rpm underspeed band |

Baseline starts on the committed tree (run, key held until running; coolant = ambient, 20 C at most):

| Coolant C | Catch s | Lambda while cranking | First positive torque | rpm at 1 / 2 / 3 s | Lambda at 3 s | Result |
|---|---|---|---|---|---|---|
| 90 | 0.50 | 0.84 | 0.50 s | 732 / 839 / 844 | 0.85 | starts on combustion |
| 20 | 0.50 | 0.31-0.18 | 1.20 s | 500 / 1121 / 1198 | 0.94 | starter to 500 rpm, the module leaves crank on that speed, run fuel fires |
| 0 | 0.55 | 0.17-0.13 | about 1.3 s | 499 / 1233 / 1200 | 0.82 | the same |
| -7 | 0.60 | 0.13-0.10 | about 1.3 s | 499 / 1326 / 1275 | 0.85 | the same |
| -20 | 0.70 | 0.075-0.064 | between 1.5 and 2.0 s | 499 / 1440 / 1428 | 0.68 | the same |
| -30 | never | 0.034 (injectors never close) | | 200 | | section 3 |

**The same rule is what starts A9L (FACT, run).** On this plant A9L's cranking mixture reads *lean*:
lambda 4.0 (the reading's cap) at 88 C, 3.7 at 40 C, 3.2 at 20 C, 1.9 at 0 C, 1.7 at -7 C, 1.0 at
-20 C, 0.67 at -30 C; the catch comes at 0.55 s at every temperature, and at 20 C and above the engine
is at 569-687 rpm at 1 s with the mixture outside the burn window, so on the starter. Both built-in
cold-start routines pass. The cause is the plant's count of A9L's crank pulses (section 5.2). It
matters for section 5: a catch rule that asks for a burnable mixture changes A9L's start too.

## 5. What the plant is missing, and the model proposed

Four things, in the order they should be built. The first two are errors of fact in today's plant and
emulator; the last two are the model.

### 5.1 Register 0x18 (section 3)

`bus65.rs` `sfr65_peek8`: byte 0x18 = the low byte of the HSO pin state. Generic to the 8065. Without
it no start below about -23 C can be judged at all.

### 5.2 Fuel is counted per opening, not per "latest pulse" (FACT, run and code)

While cranking A9L opens **all eight injectors on every PIP** (run: a crank held by the prototype's
catch gate, 200 rpm; injector channels 0-4 and 6-8 each open every 75 ms, 31 times in 2.3 s, 3.2-3.4 ms
wide at 88 C and 15.3-15.6 ms at -7 C): eight pulses per injector per engine cycle. `sequential_grams`
(engine.rs 1954-1965, 2052-2057) takes "the latest closed opening's fuel" as the fuel per cycle, and its
comment says simultaneous crank pulses "count one at a time". So A9L's crank fuel is charged at about
one eighth (INFERENCE: from the rule and the commands; not checked by changing the count): the lean
reading of section 4. FTE1 fires one batch per cycle, so its count is right. With a film (5.3) the
natural accounting is by event: each closed opening adds its grams to its port when it closes, whatever
the rhythm; the charge is drawn from the port. That removes the special cases (top-up, bank fire, near
static) rather than adding one. This is a precondition of 5.3 and 5.4: on the prototype, which keeps
today's count, A9L does not start (section 6).

### 5.3 A port fuel film with a vapour share (replaces `cold_fuel_loss`)

Per bank now, per cylinder with EP4 (engine-physics.md section 4.4 already plans Aquino's film per
port; this is that step with the cold terms it lacks). State: film mass F (g). For fuel arriving at the
port at rate i (g/s) at coolant temperature T:

```
out      = F / tau(T)                       film leaving the wall
vapour   = v(T) * i + (1 - u(T)) * out      what joins the charge and burns
dF/dt    = (1 - v(T)) * i - out
unburned = u(T) * out                       liquid past the rings and out of the exhaust
lambda   = cylinder air / (vapour * stoich)
```

Steady state: burned share = 1 - (1 - v) u. That is today's `burned` (engine.rs 2216), so one mechanism
gives both the crank behaviour and the steady cold loss, and `cold_fuel_loss`, `cold_fuel_ref_c` and
`warm_fuel_c` go.

| Parameter | Meaning | Where | Value and label |
|---|---|---|---|
| `fuel_vapour_share` v(T) | share of an injected pulse that reaches the charge as vapour in the cycle it is injected | engine file `[plant]`, a curve against coolant C, with `label` and `src` like the injector slopes | **needs a sourced curve** ([SC]'s figures or [CE]'s curves; neither was readable here). Until then INFERENCE. 1.0 at and above the warm temperature |
| `fuel_film_tau` tau(T) | film time constant, s | the same | engine-physics.md section 4.4: 0.1 s warm to 1-3 s cold (INFERENCE there too) |
| `fuel_film_unburned` u(T) | share of the film's outflow that does not burn | the same | chosen so (1 - v) u is the steady cold loss; today's stand-in is 0.3 at -7 C falling to 0 at 80 C |
| none given | v = 1, no film, no loss | | a profile without the keys runs as a warm engine does today, and says so in the plant's parameter list |

No value belongs in Rust: `EngineConfig` reads them through `defs.rs` as it reads `injector_flow`
(AGENTS.md rule 2). They are properties of the engine and its fuel, not of a strategy: the same curve
must serve A9L's 5.0 and FTE1's 4.6 unless their engine files say otherwise.

Two checks the ROM gives (checks, not the plant's law; AGENTS.md research rule 4):

| Coolant C | v for a first-cycle vapour lambda of 1.6 / 1.0 / 0.5 (from section 2.1) | (1 - v) u from the steady open-loop LAMBSE (section 1, 40 s value x 0.953, taking the vapour mixture as 0.95) |
|---|---|---|
| 90 | 0.56 / 0.90 / 1 | 0 |
| 20 | 0.16 / 0.26 / 0.53 | 0.09 |
| 0 | 0.085 / 0.14 / 0.27 | 0.26 |
| -7 | 0.059 / 0.095 / 0.19 | 0.28 |
| -20 | 0.032 / 0.051 / 0.10 | 0.36 |
| -30 | 0.018 / 0.028 / 0.056 | 0.39 |

A second calibration's window (INFERENCE: A9L's supplied crank mixture as the plant reads it, without
the plant's loss, divided by eight): lambda 0.06 at -30 C, 0.09 at -20, 0.15 at -7, 0.17 at 0, 0.32 at
20, 0.40 at 40 and about 0.48 at 88 C, against FTE1's 0.028, 0.051, 0.095, 0.14, 0.26 and 0.90. The two
agree within a factor of 2 cold and part warm, where A9L's would sit on the plant's 0.5 rich limit: so
counting A9L's pulses (5.2) may not by itself make A9L's warm start pass a mixture gate. That has to be
run.

A sourced v(T) that falls outside the first column's window at some temperature would mean FTE1 does
not start there on the first cycle, which is a finding, not a reason to move the curve. The second
column says today's 0.3 at -7 C is close for FTE1 (0.28) and that the loss keeps growing below -7 C
where the plant's stops.

### 5.4 The catch needs combustion; the starter is a torque curve

1. One torque balance in Crank and in Run: speed integrates combustion + starter - losses in both
   (engine.rs 2338-2351 and 2409-2415 already do it for Run; 1846-1848's pin goes).
2. The starter is a torque that falls with speed: `[plant] starter_stall_torque` (N m at the crank) and
   `starter_free_rpm` (engine speed at which it gives nothing), engaged while the key holds Start.
   Cranking speed is then where it meets friction; `crank_rpm` (engine.rs 470) goes. The 80 N m, the
   500 rpm and the 0.8 s of Run (2349-2350, 2413-2414) go. The values are starter and ring-gear facts:
   **UNKNOWN**, to be sourced per engine file; the plant's 200 rpm fixes one point of the line.
3. Crank becomes Run when combustion has taken the engine past the starter's free speed (the engine
   overruns the starter). The 0.5 s and "any injector, any spark" (1835-1840) go.
4. `mixture_efficiency` (1163) is fed the vapour mixture and loses its `running` argument: the partial
   burn between lambda 0.3 and 0.5 applies from the first firing. The hard limit "at the catch" was
   there because the supplied mixture was being judged.

1 to 3 without 5.3 stop FTE1's starts at -7, 0, 20 and 40 C (section 6, variants R + 4 and R + 2 + 4;
60 C starts with a dip to 233 rpm, 90 C is unchanged): the start note's warning, now a run.

## 6. Prototype (scratch copy; FACT = these runs, with these values; the values are not proposals)

The scratch copy adds, switched by environment variables so one binary gives every variant: (R) register
0x18; (1) the film of 5.3 on the existing per-bank fuel rate; (2) the catch asks for a vapour mixture
inside `mixture_efficiency`'s window; (4) the starter's 80 N m falls in a line from `crank_rpm` to 0 at
300 rpm; (8) the rich partial burn from the catch. With everything off the binary gives the baseline to
the digit (20 C: 500 / 1121 / 1198 rpm; 90 C: 732 / 839 / 844).

Prototype values (**PLACEHOLDER**, chosen inside section 5.3's first-cycle window; not sourced):
v = 0.02 at -30 C, 0.04 at -18, 0.07 at -7, 0.10 at 0, 0.25 at 20, 0.45 at 40, 0.7 at 60, 1.0 at 80;
tau = 8, 5, 3, 2, 1, 0.6, 0.4, 0.25 s at the same points; u = 0.33.

| Variant | -30 C | -20 C | -7 C | 0 C | 20 C | 40 C | 60 C | 90 C |
|---|---|---|---|---|---|---|---|---|
| Baseline | never catches | starter start, torque after 1.5 s | starter, 1.3 s | starter, 1.2 s | starter, 1.2 s | | | fires at the catch |
| R alone | catches 0.95 s, **stalls** | as baseline | | | as baseline | | | |
| R + 4 (starter curve alone) | | | **stalls** | **stalls** | **stalls** | **stalls** | starts, 233 rpm at 1 s | starts |
| R + 2 + 4 (catch and starter, no film) | | | **never catches** (lambda 0.13) | **never catches** (0.17) | **never catches** (0.24) | catches, **stalls** | starts, 233 rpm at 1 s | starts |
| R + 1 + 2 (film and catch; old starter) | starts, catch 1.0 s | starts | starts | starts | starts | starts | starts | starts |
| R + 1 + 2 + 4 | starts | starts | starts | starts | **stalls at the handover** | starts | dips to 414 rpm | starts |
| **R + 1 + 2 + 4 + 8** (all of section 5 but 5.2) | starts | starts | starts | starts | starts | starts | starts | starts |

The full variant, key held until running (catch = plant; "leaves crank" = R9b bit 7 clears):

| Coolant C | Catch s | Vapour lambda at the catch | First positive torque s | Module leaves crank s | rpm at 1 / 2 / 3 / 5 / 10 s | Lambda at 1 / 2 / 5 / 10 / 40 s | At 40 s |
|---|---|---|---|---|---|---|---|
| -30 | 0.96 | 1.38 to 1.62 | 1.10 | 1.30 | 282 / 1330 / 1824 / 2189 / 1566 | 1.60 / 1.29 / 0.87 / 0.62 / 0.80 | 1236 rpm, open loop (source 4) |
| -20 | 0.70 | 1.41 | 0.70 | 1.00 | 591 / 1234 / 1388 / 1490 / 1239 | 2.86 / 1.32 / 0.94 / 0.71 / 0.86 | 1187 rpm, source 4 |
| -7 | 0.56 | 1.39 | 0.60 | 0.80 | 1234 / 1272 / 1277 / 1270 / 1204 | 1.33 / 0.97 / 0.88 / 0.86 / 1.07 | 1089 rpm, closed loop |
| 0 | 0.52 | 1.35 | 0.55 | 0.75 | 1264 / 1203 / 1225 / 1225 / 1193 | 1.14 / 0.90 / 0.88 / 0.89 / 1.02 | 1039 rpm, closed loop |
| 20 | 0.50 | 0.90 | 0.50 | 0.80 | 710 / 1171 / 1187 / 1194 / 1146 | 0.55 / 0.84 / 0.97 / 1.03 / 0.99 | 1008 rpm, closed loop |
| 40 | 0.50 | 1.03 | 0.50 | 0.80 | 928 / 1065 / 1096 / 1107 / 1080 | 0.75 / 0.86 / 0.94 / 0.97 | |
| 60 | 0.50 | 0.81 | 0.50 | 0.85 | 740 / 944 / 978 / 1034 / 989 | 0.72 / 0.77 / 0.86 / 0.89 | |
| 90 | 0.50 | 0.84 | 0.50 | 0.85 | 688 / 839 / 845 / 821 / 859 | 0.70 / 0.82 / 0.87 / 0.92 / 1.00 | 823 rpm, closed loop |

Against the baseline at 0 C and above the start itself does not regress: 90 C differs by under 0.01
lambda from 2 s (baseline 0.835 / 0.874 / 0.921 / 1.007 at 2 / 5 / 10 / 40 s) and the module leaves
crank 0.05 s later (it now waits for the engine's own speed); 20 C reaches closed loop at 40 s as
before. Stored codes after 45 s at -20, 20 and 90 C: P1000 only, as the baseline. What changes is that
every start fires at the catch and the module leaves crank on combustion speed, where at 40 C and below
it used to leave on starter speed. The warm-up is not the same: at 20 C the prototype runs leaner in
open loop (1.03 / 1.06 / 1.12 at 10 / 20 / 30 s against 1.00 / 1.03 / 1.08), because the placeholder
(1 - v) u is 0.25 there against today's 0.21 and the ROM's 0.09 (section 5.3). Not run on the
prototype: the start note's three transmission sequences, the test suite.

What the prototype also showed (FACT, runs):

- **The 20 C start is sensitive to the film values once the starter stops carrying it.** With variant
  R + 1 + 2 + 4 it starts with v(20) = 0.15 or tau(20) = 2 s or 4 s, and stalls with v = 0.25 or 0.35
  at tau = 1 s and with tau = 0.3 s. The stall is rich, at the handover: the engine fires at the catch
  (lambda 0.90, +37 to +69 N m, 735 rpm at 0.7 s), then the module's first run pulses, sized from its
  stale crank air charge (start note 5.4), land on top of the film: lambda 0.48 falling to 0.29, no
  torque under the catch's hard 0.5 limit, 230 rpm, stop. With the partial rich burn (8) it rides
  through (710 rpm at 1 s). The film's outflow is per second while the air is per revolution, so a
  slowing engine goes richer: a tau that depends on air flow would damp this (INFERENCE; [CV] lists
  speed and load among what the film depends on).
- **A9L does not start on the prototype.** With the catch gate its cranking mixture (counted at one
  eighth, 5.2) never enters the window at 20 C and 88 C, and at -7 C and -20 C it catches after 4 to 6 s
  and stalls. With the film alone (1) the -7 C start stalls and both built-in cold-start routines fail
  (they pass with everything off). The film has nothing in it at the catch because the crank fuel was
  not counted. So 5.2 comes first, and the film values must be judged on A9L and FTE1 together.
- Not run: RUTH, VET1, ANY1, T4J1, ANTI on the prototype; the transmission routines; a held key (the
  starter curve with `hold`).

## 7. Expected start behaviour once sections 5.1 to 5.4 are built

FACT only for the prototype's values (section 6). For the build, with sourced values: INFERENCE.

| Coolant C | Expected | Depends on |
|---|---|---|
| 90 | as today: fires on the first batch (vapour lambda about 0.84), 840 rpm at 2 s, closed loop at 28-31 s | nothing new (v = 1) |
| 20 | fires on the first batch at about lambda 0.9-1.0, where today it is carried by the starter for 0.7 s; a rich dip to about 0.55 at the handover; 1150-1200 rpm at 2 s; closed loop at about 35 s | v(20), tau(20); the handover (start note 5.4) is now the tightest moment of the start |
| 0 | fires in the first cycle, about 1200 rpm from 1 s, lambda 0.9 by 2 s, closed loop at about 35 s | v(0) inside 0.085-0.27 |
| -7 | the same, catch about 0.6 s | v(-7) inside 0.059-0.19 |
| -20 | fires in the first or second cycle; lean (above 1.3) for the first 2 s while the film builds, then rich (0.7) as it returns; 1200-1500 rpm; open loop (source 4) for 100 s | v(-20), tau(-20): a longer tau gives a longer lean stumble |
| -30 | needs 5.1 first. Then: one whole 534 ms batch before any fuel is counted, catch at about 1.0 s, a slow run-up (282 rpm at 1 s), 1300-2200 rpm by 2-5 s on the fast idle, open loop for 100 s | v(-30) inside 0.018-0.056; with a sourced v below that window, several batches before it fires, as a real engine at -30 C cranks for seconds |

## 8. Proposed changes

| # | Where | Change | Label |
|---|---|---|---|
| 1 | `emulator/src/bus65.rs` `sfr65_peek8` | byte 0x18 reads the HSO pin state's low byte | FACT (section 3: code, run, and the check run) |
| 2 | `emulator/src/engine.rs` 1954-2085 (`measure`, `sequential_grams`) | fuel by closed opening into the port (5.2); A9L's eight crank pulses per cycle counted | FACT that it is under-counted; the event form is a design choice |
| 3 | `engine.rs` 2215-2223, `EngineConfig` 363-370 and 490-492, `defs.rs` `[plant]` | the film of 5.3; `cold_fuel_loss`, `cold_fuel_ref_c`, `warm_fuel_c` leave the code; three curves in the engine file | model FACT in the prototype; values need a source |
| 4 | `engine.rs` 1163-1172, 1835-1848, 2296-2298, 2349-2350, 2413-2414, 470 | 5.4: combustion while cranking, starter torque curve from the engine file, catch on overrun, rich partial burn from the first firing | prototype FACT for 2 + 4 + 8; the starter values UNKNOWN |
| 5 | ledger and definition | declare the three tables of section 1 (1:2B12, 1:2AC2, 1:2A72) with their axis functions, and the crank function 1:28A0, with this note as `src`; a `[phase]` after-start timer from word 0x1682 (1/8 s) and the closed-loop delay 1:56C6 | FACT |
| 6 | tests | FTE1 free starts at -30, -20, -7, 0, 20, 90 C asserting positive combustion torque before the module leaves crank; A9L's cold-start routines unchanged; the handover's lowest speed at 20 C | |

Order: 1, 2, then 3 and 4 in one step (the start note's rule holds: section 6, variants 4 and 6).
Not proposed: any change to FTE1's ledger values for the start, any plant constant fitted to FTE1.

## 9. Open

**Closed by the cold-start plant step (2026-11-27, branch `eecv-v4`, commits 4effc30, b7a459f and the
re-pins after them):** changes 2, 3 and 4 of section 8 are built (engine-physics.md sections 4.4 and 6.1).
Fuel is counted by opening into each cylinder's port, so A9L's eight crank pulses per cycle count (its
held crank now reads the fuel it injects, 1.00x, where it read 0.13x); a port film with v(T), tau(T)
and u(T) curves in every engine file replaces `cold_fuel_loss`; the starter is a torque line from the
engine file, the crank follows the torque balance, and Crank becomes Run when combustion takes the
engine past the starter's free speed; `mixture_efficiency` reads the vapour mixture from the first
firing. A bank's mixture is its charges' own air and fuel. Two plant conventions this exposed:

- FTE1 re-phases its event index on the **falling** edge of the cam signal (1:64D3-1:650A calls 1:707B
  on any HSI6 change; with 1:32EF = 01 it re-phases when the pin reads low, FACT). With the plant's cam
  signal rising 20 degrees after cylinder 1's compression TDC, FTE1's injectors closed 567 degrees before
  their cylinders' intake BDC, about a cycle later than A9L (185), VET1 (235), T4J1 (153), ANTI (333) and
  RUTH (178); the extra cycle of port lag read a warm tip-in at lambda 1.70 and stalled the drive-away.
  The engine file's new `cid_rise` gives the 4.6 380 (its fall where the others' rise is): 207 degrees,
  and both transmission sequences pass.
  Correction (2026-11-28, `research/05-hardware-io/ataff-definition/r7-decel-stall.md` section 3): RUTH's
  178 was read in its first 75 s at closed throttle, where its angle is 0 by a register left holding the
  stacked PSW (9:806D, 9:81F7), not a calibrated value; its calibrated 276 degrees ended a cycle late with
  the rise at 20, and the Duratec file now gives 380 too (about 255 degrees at a warm cruise).
- FTE1 fires its first crank batch promptly only above about 199 rpm of cranking: on the plant at 197 rpm
  the first batch came at 1.05 s (the tenth PIP), at 199 rpm on the second PIP as section 2.1 describes
  (run sweep of the starter's free speed). The instruction was not found (open below).

Values, sources and the start table are in the step's report; film-sources.md holds the readings.
Free key starts now fire before the module leaves crank at -30 to 90 C on FTE1, A9L, ANY1, VET1, T4J1,
ANTI and RUTH (sweep at -30, -20, -7, 0, 10, 20, 30, 40, 88 and 90 C, every one idling after). Torque is
per cylinder: each cylinder burns its own latest charge. With the banks' mean lambda a cut bank (VET1's
half fuel, every other injection) took the mean past the misfire limit and gave no torque at all, and
ANTI at 20 C flooded on its second crank batch; both are gone with the per-cylinder burn.

Still open:

- v(T) and tau(T) below 30 C are PLACEHOLDER (chosen inside the FTE1 and A9L first-cycle window), and
  the starter's free speed is PLACEHOLDER (set so each engine cranks at about 200 rpm on the plant):
  the full text of [SC], Curtis et al. SAE 961186, Lang 2004 or [CE]'s curves, and a starter's
  torque-speed curve, would replace them. Colechin's warm film (v 0.47, tau 0.57 s at 80 C) is used as
  measured at 0.79 bar; its dependence on manifold pressure and speed is not sourced.
- The film's time constant is now held in engine cycles from Colechin's 1000 rpm (engine file
  `fuel_film_ref_rpm`; Locatelli 2004's reading of Simons' per-cycle retention, 1000-3000 rpm). With it the
  T4J1 tip-out after the WOT pull and ANY1's hot restart after a 60 s soak both run, as they did before this
  step. ANY1's hot restart, traced on the way (run, HSO CAM writes from the scheduler at 0x4824-0x4872):
  after a stall with the key on, the restart's first crank pulse (due after the second PIP, as on a first
  start) is not sent, and after the eighth PIP one opening of 46 ms (two crank pulses' fuel, 2 x 22.3 ms
  plus one dead time) goes out; which code holds the first pulse back is not traced. The fuel left in the
  ports at the stop (nothing sourced takes it away over a hot soak) fires the engine first.
- Moved with the film in cycles and not traced: VET1 leaves closed loop for one of 300 idle samples;
  FTE1's exhaust lambda swings 0.004 in closed loop at 2000 rpm against 0.019 before, so the catalyst
  comparison fails; VET1 at -30 C stalls 1.78 s after starting (not a required temperature); ANY1's
  cold-start L15 still reads lambda 0.9 as the loop closes.
- ANY1's first SAW of a crank from rest is 1132.8 us where every later one is 1284 (10 degrees); before
  this step the crank began at 200 rpm and the first was 1284. Which start value sets it is not traced.
- What gates FTE1's first crank batch near 199 rpm of cranking (sweep above).
- A9L (and VET1, ANY1, ANTI, T4J1, RUTH) cranking at 20 C and -7 C against the plant's count: done for
  A9L and FTE1 (held cranks, 1.00x); the others not compared pulse by pulse.
- The film words' unit (section 2.2 item 3) and the rate tables' time scale (1:2D7A, 1:2CDA, 1:2D2A,
  1:2C8A through 8:6722 and 1:76FC-1:7795): read, not converted to seconds.
- Which monitor tests set byte 0x0425 bit 6 (source 7) and R80 bit 3 (source 0x0C), and the meaning of
  word 0x14DC (section 1.3).
- What delays the film model's first pass to 1.6 s after the module leaves crank (section 2.2).
- Byte 0xD2 (reads 0xFF; it selects the constant 0.953 of section 1.1) and bytes R78 / R7C of the
  second closed-loop delay (8:30B1): R78 follows the coolant byte at the start (34 at 20 C) and R7C
  counts about one a second (INFERENCE from one run).
- Register 0x18 on the other 8065 strategies (only FTE1 and RUTH were run), and its word read.
- The handover's stale air charge (start note 5.4) is now what limits the 20-60 C start; the
  manifold volume (4.6 L in the engine file, 4.0 L in `EngineConfig`, engine.rs 472) and inertia are
  placeholders that set how hard it bites.
- LJC1 not checked.
