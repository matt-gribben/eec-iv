# ANTI (GHAJ0) open items, group 1: boost loop and HSI2 (trace-4)

Image ANTI.bin (strategy v3-39262206ff495d80). Listing: `g1-full.lst` (from `probes/g1-lst.py`, eec-dis 0x2000-0xBFFF
with the inline lookup arguments decoded; not kept). Runs: `probes/g1-*.jsonl` (the `.out` files were not kept); `g1-tab.py`
tabulates tagged reads, `g1-hso.py` gives HSO duty (share of time in state 0x1n over the last 1 s) and pulse
ticks (2.4 us). Every run drives HSI2. "Clean key-on" = HSI2 off at reset, 12 ms run, then the wave on. It is
meant to avoid a first short HSI2 period that the bench produces when the wave starts with the reset (see §1), but
it does not always do so (§10).

A second pass re-ran the main claims (`probes/g1v-*.jsonl`; generators `g1v-gen.py` and `g1v-gen2.py`). §10 lists
the verdicts. Where a claim did not hold, the text below is corrected and marked **Checked:**.

Short-index bases (FACT, 0x8AC5-0x8AE0): R6a 0x0180, R6c 0x0280, R6e 0x0380, R70 0x0480, R72 0x0580,
**R74 0x07C0** (0x740 + 0x80). So 0x0757 = [R74+97], 0x02F8 = [R6c+78], 0x041C = [R70+9c], 0x02F0 = [R6c+70],
0x0744 = [R74+84].

## 1. What HSI2 measures, and where BP 0x0757 comes from

**Answer: HSI2 is a frequency MAP (manifold absolute pressure, boost) sensor. BP 0x0757 is that MAP read with the
engine stopped at key-on and held for the key cycle (Ford's BP-from-MAP strategy).** FACT (code and runs). The
physical sensor type is INFERENCE (a frequency MAP sensor, range 5-84 inHg abs).

- Mode byte **0xC4D8 = 1** ([Rf2+314]) selects it (FACT):
  - 0x7915: boost enabled by 0xC4EC = 1; 0x7920: if 0xC4D8 != 0 and Rab (HSI2 edge count) != 0, call 0x7E2F (MAP
    from the HSI2 period through 0xD2D2 into 0x02F8), 0x7ECE (BP capture) and 0x7D1A (0x02F8, or the filtered 0x041C
    when steady, through 0xC5C4 into 0x02F0). With 0xC4D8 = 0 the "measured" value 0x02F0 is MAF load 0x031C (0x791C).
  - 0x8537: only when 0xC4D8 = 0 does the code run 0x81A8 (the A9L-shape BP-sensor handler 0x8337 on HSI2 with
    curve 0xC0D2, enabled by 0xC1E4; else BP inferred from MAF at 0x829C) and the BP range check 0x8DF6. In ANTI
    neither runs.
- BP writers in MAP mode (FACT): 0x7EF5 and 0x7FF3 only (`stw R32,[R74+96]`). Sequence in 0x7ECE, run from the
  boost routine every pass, R66 = a 1 ms counter (incw at 0x572E; 1000/s in run g1-t1):
  - R66 <= 25: 0x041C = 0x02FA (previous 0x02F8).
  - 26 <= R66 < 2000 and R2d.4 clear: track peak 0x02FC = max(0x02F8); when |0x041C - 0x02FA| <= [0xD2C4] 77 set Rad.6
    and filter 0x041C (k 6554, 0x7F7C); 8 stable passes ([0x02F6]) or 2 unstable ([0x02F5]) end the sample.
  - End (0x7FA9): rejected (0x7FC9) if no stable sample, peak - 128 > 0x041C, or Rdc.2 (HSI2 fault). Else Rad.4 and
    BP word 0x0756 = 0x041C << 2 if that is > 0x8000 (0x041C 8192-16383, 16-32 inHg).
  - Rejected: 0x0756 keeps its KAM value when 0x0744.7 is set, else 0xD048 (239) << 8. Rad.5 (latched) and Rad.7.
  - R66 >= 5000 with Rad.7 (0x7EE8): Rad.5 set; if Rad.4, 0x0756 rewritten and the KAM flag 0x0744.7 set.
  - After Rad.5 nothing writes 0x0756; 0x7E2F then filters 0x02F8 into 0x041C (k [0xD8D8] 12288).
- Runs (FACT):
  - `g1-bp2`, clean key-on, HSI2 140/145/150/157 Hz: 0x0757 = 172/196/220/252 (= 0x02F8 / 64), Rad 0xF0, 0x0744.7 set
    after 6 s; then 900 rpm with HSI2 200 Hz: 0x0757 unchanged.
  - `g1-bp`: 115 and 130 Hz (0x041C << 2 < 0x8000) and 170/190 Hz (<< 2 overflows below 0x8000) give the default 239;
    230 Hz gives 0x0756 = 65376 (0x041C 32728 << 2 wraps above 0x8000), 0x0757 = 255.
  - Starting the wave together with reset (`g1-bp`, `g1-bp3`) often gives a first short period: 0x02FC peaks at
    24912-34596, the peak test rejects the sample and 0x0757 = 239. This is why every earlier census run read 239
    (and at 100 Hz the sample is below 0x8000 anyway).
- Engine started before the 5 s mark (FACT, `g1-start`, `g1-chk` s*): about 0.15 s after PIP edges begin, R66 and
  Rad are cleared (Rad 0xD0 -> 0x00, R66 -> 10); the capture then re-runs with R2d.4 set, goes straight to the end
  test (0x7F16 -> 0x7FA9) with no stable sample and rejects it. Started at 0.3/1/2.5/4 s: 0x0757 = 239 (the 145 Hz
  sample 196 is lost), whether HSI2 stays at 145 Hz or drops to 120 Hz. Started at 6 s (Rad.5 and 0x0744.7 set): 196
  kept. So BP = key-on MAP only when the key is on for 5 s or more before cranking; otherwise the retained 0x0756 if
  0x0744.7 is set, else 239.
- **Checked: what clears R66 and Rad at start** (FACT, single-step run `g1v-r66b`). There is no `clrw R66` or
  `clrb Rad`: the start runs a software restart. Path: 0x2B05 (R2a.6 set) -> 0x2B08 (Re8.7 set) -> 0x2B0B (Rda.7
  clear) -> 0x2B19 jump 0x5149. 0x5149 runs `di`, call 0x4629, `clrw R46`, then call 0x2032, the RAM clear loop
  0x203D-0x2046 (`stb R0,[R14++]` over 0x0016-0x0691), then the re-init at 0x2151. R66 went 2048 -> 0 inside that
  loop. Every start does this (R66 read 7803 in both the 2 s and 6 s starts of `g1v-bp`). BP survives a start at 6 s
  because 0x0744 and 0x0756 lie above 0x0691. What R2a.6 (set at 0x42C3) and Re8.7 (set at 0x87E6) mean is in
  trace-5 §8 (R2a.6 is the key-on background list; Re8.7 follows A/D 11).
- That 0x0744/0x0756 survive a key cycle (KAM) is INFERENCE: `key_cycle` needs a profile and was not run; `reset`
  clears them. The restart above stops at 0x0691, which supports it.
- Writers of 0x0756/0x0757, checked by a byte search of 0x2000-0xBFFF for the operands `74 96`, `74 97` and the long
  address 0x0757 (FACT): stores only at 0x7EF5, 0x7FF3 (MAP mode), 0x83FB, 0x8E0E/0x8E12 (BP-sensor mode); the
  0x0757 word at 0x5F68 is in an address table (data).
- Overboost cuts fuel (FACT, `g1-chk` ob*, WOT 4500 rpm): HSI2 200/220/230 Hz: HSO 0 pulses 9046 ticks, Reb 0x20;
  236/240 Hz (0x02F0 57987/60683 > 0xC584 24576 with the overboost test true): Reb 0x68 (Reb.3) and **no HSO 0
  commands**; 245-255 Hz the same (Reb 0x48). Spark 0x0238 stays 34, 0x0382 698. Reb.3 is read only at 0x3F1F
  (R2c.1 and the fault logger 0x40F8, which sets code bits at 0x0758+ and Rd6.7).
- **Checked: the overboost fuel cut** (FACT, listing and runs `g1v-cut`, `g1v-pk`, `g1v-obdiff`). Reb.3 alone does
  not cut fuel. The chain:
  1. Reb.3 (0x7D02, from 0xC584) -> 0x3F1F: `orb R2c,2`, which is R2c.1.
  2. `scall 0x40F8` with inline arguments 43,80 runs the fault logger for fault index 0x43. Its counter
     [0x017C + 0x43] = **0x01BF** counts up and saturates at 0xFF (0x4160-0x41A7). Past the threshold
     [Rfe + 0x1AA + 0x43] = **0xDD41** (250) the logger sets code bit 0x0760.3 and Rd6.7.
  3. 0x3F33-0x3F49: if the error 0x02E6 < [**0xC4F0**] (-4260, signed) and 0x01BF > [0xDD41], it sets **Reb.6**.
     0x3F63 clears Reb.6 once the error is above -4260 + [**0xC4EE**] (819).
  4. 0x60A8: Reb.6 sets Rae.0, the same flag the rev limit uses.
  5. 0x721E: Rae.0 sets Re5.2.
  6. 0x724C: `jb B2,Re5` skips the main injection's HSO scheduling (0x74E9 / 0x750E). The top-up path 0x72EF
     still runs and fires once the asked pulse 0x032A passes 1.099 times the pulse delivered before the cut
     (profile-trace.md section 8, corrected by run rev_limit); in the runs below HSO 0 got no commands.
  - Runs: at 240 Hz Reb 0x48 (bits 3 and 6), 0x01BF 255, Rae 0x11, no HSO 0 commands. With 0xDD41 = 255 or
    0xC4F0 = 0x8000, Reb stays 0x08 (Reb.3 only), Rae 0x10, and HSO 0 pulses 9046 ticks. With 0xC584's Y alone
    poked to 0xFFFF, Reb 0x00 and fuel runs. RAM diff 230 vs 245 Hz: Reb 0x00 -> 0x48, Rae 16 -> 17, Re5 24 -> 28,
    0x01BF 0 -> 255, 0x0760 0 -> 8, Rd6 0 -> 0x80.
- So running HSI2 reaches fuel by two paths: key-on BP, and the overboost cut.
- What HSI2's value feeds (FACT, every reader of 0x02F8, 0x041C, 0x02F0 listed in `g1-full.lst`): 0x02F8 -> 0x041C,
  0x02F0 and the key-on BP; 0x02F0 only in the boost controller (error 0x7C2E, accumulator 0x7C69 and 0xC53C,
  overboost 0x7CDF/0x7CFC); 0x041C also in the WOT comparison with BP at 0x8024 (Rad.2/Rad.3; Rad.2 also fails fault slot 0x0A at once, trace-6 §1 R2C.1). Rab is the edge count
  (cleared by each reader), not the period. Below overboost, running HSI2 reaches fuel and spark only through the key-on BP (next bullets: the start rule and the overboost cut).
- Sweep (FACT, `g1-sweep`, `g1-loop`):

| Condition | HSI2 Hz | 0x0757 | 0x02F0 | spark 0x0238 | HSO 0 pulse (ticks) | 0x02E0 |
|---|---|---|---|---|---|---|
| idle 900 | 115 / 140 / 160 / 180 / 200 / 230 / 255 | 234 | 3362 / 18114 / 28601 / 37890 / 46064 / 56162 / 65208 | 120 | 1522 | 0 |
| part 2500 | 100 ... 220 | 239 | 3294 ... 53098 | 124 | 1626 | 16712 ... 10824 |
| WOT 4500 | 100 ... 220 | 239 | 3294 ... 53098 | 33 | 9234 | 16712 ... 15232 |

- Key-on BP at part load (HSI2 180 Hz running, `g1-sweep` ko*): BP 172 / 196 / 234 / 252 -> idle-air demand 0x0320
  5241 / 4658 / 3901 / 3619, Rb0 25728 / 22784 / 20480 / 19584; spark 124, HSO 0 pulse 1638 and target 0x02E4 39248
  unchanged (0xC52A flat). FACT.
- The Conflict in README is settled: batch 2 was right that HSI2 feeds the pressure loop, and GHAJ0-ANTI.md §4 was
  right that HSI2 gives BP; both come from one MAP sensor. The `bp` pin row (hsi:2) should read "MAP (BP at key-on)".

## 2. Boost loop, closed (HSI2 140-220 Hz) and A/B pokes

- Fixed duty: error 0x02E6 = 0x02E4/2 - 0x02F0/2 > [0xC4DE] 5734 sets Reb.7 and duty [0xC4E2] 16712 (51 %), PI cleared
  (0x7B7A-0x7BE2). Part 2500 rpm: open at 100-150 Hz, closed from 160 Hz. WOT 4500 rpm: open to 180 Hz, closed from
  190 Hz (`g1-loop`).
- PI (FACT listing + runs): P = error x [0xC4FC] 819 (sml2w 0x7A45) -> 0x02E8; integral 0x02E2 += error x [0xC4F2] 156,
  limits [0xC4F6]/[0xC4F4] (1229 / -819, x 8) when TP > 0xC782(RPM), else [0xC4FA]/[0xC4F8] (0 / 0: no integral).
  Duty 0x02E0 = cell << 8 x 0xC51E(ACT) + 4 x (P + I) >> 2 terms, clamped 0..0x8000 (0x7AC9-0x7B37). [0xD446] != 0 fixes
  the target, [0xD448] != 0 fixes the duty (both 0).
- R24.0 = WOT: set with Rce = 1 when TP 0x0090 > [0xD880] 40000 (+ [0xD87C] 320 hysteresis), 0x8156-0x81A7. FACT.
- Base duty table: R38 = 0xC64E by default; **0xC71F** when R24.0 is set, Reb.1 is clear and 0x02DC != 0xFFFF
  (0x7AE6-0x7B01). 0xC71F is 9 x 11 = 99 bytes (row 0x02DC >> 5, as 0xC6BC; 11 columns; 0xC782 follows:
  0xC5E0 110 + 0xC64E 110 + 0xC6BC 99 + 0xC71F 99 ends at 0xC782). FACT.
- **Checked: 0xC71F is the WOT table only for the first ~8 s of boost** (FACT, listing and runs `g1v-acc`,
  `g1v-w3`, `g1v-boost`). 0x02DC is a boost-time accumulator (0x7C66-0x7C9A): it rises at WOT while 0x02F0 >
  [**0xC500**] 39322, else it decays. At WOT 4500 rpm and 200 Hz it climbs about 8160/s (7956 at 1 s, 65076 at
  8 s) and holds at 65535 from 9 s; at 140 Hz it falls to 0 within 3 s. After about 4 s of WOT (0x02DC 32436),
  0xC71F all 0 cut 0x02E0 26168 -> 9528 (HSO 6 75.6 -> 26.5 %) and 0xC64E all 0 did nothing. After 11 s
  (0x02DC 65535) the reverse: 0xC71F all 0 did nothing, and 0xC64E all 0 cut 0x02E0 24504 -> 9912 (74.3 ->
  29.7 %). So at sustained WOT boost 0xC64E is the base table too. The A/B rows below ran within the first seconds
  of WOT.
- Duty scale of a base cell: +40 cells moved 0x02E0 by 10240 = 40 x 256 at part throttle (A/B below), so one cell
  count is 256 / 32768 = 100/128 % duty with the ACT term at 1.0 (INFERENCE for the ACT term at other
  temperatures).
- HSO 6 duty from the output log matched 0x02E0 / 32768 in each closed-loop point (12052 = 36.8 % vs 36.2 %).

A/B, loop closed, HSI2 200 Hz, 3 s after the poke (`g1-ab`, `g1-gates` a):

| Poke | Part 2500: 0x02E4 / 0x02E0 / HSO 6 % | WOT 4500: 0x02E4 / 0x02EA / 0x02E0 / HSO 6 % |
|---|---|---|
| none | 39248 / 11176 / 33.5 | 49982 / 17152 / 25128 / 77.3 |
| 0xC5E0 +40 | 49248 / 11676 / 35.0 | 60450 / - / 16712 (fixed, Reb.7) / 50.4 |
| 0xC5E0 -40 | 29248 / 10676 / 32.0 | 39513 / - / 17924 / 58.9 |
| 0xC6BC all 128 | no change | 65535 / 32768 / 16712 (fixed) / 50.4 |
| 0xC6BC all 32 | no change | 23872 / 8192 / 7440 / 23.1 |
| 0xD2D2 Y x 0.75 | 0x02F0 46064 -> 34246; 11768 / 35.3 | 0x02F0 34246, error > 5734: 16712 / 50.4 |
| P gain 0xC4FC x 2 | 0x02E8 -341 -> -682; 10836 / 32.5 | 0x02E8 195 -> 391; 25324 / 78.0 |
| I gain 0xC4F2 x 2 | no change (part limits 0/0) | no change in 3 s (0x02E2 at limit 9832 = 1229 x 8) |
| I max 0xC4F6 -> 4000 | no change | 0x02E2 15503, 30800 / 92.1 |
| I max 4000 + I gain x 2 | | 0x02E2 +2340 in 0.5 s against +1160 |
| 0xC71F +40 | no change | 32768 / 100 |
| 0xC71F all 0 | no change | 10024 / 30.2 |
| 0xC64E +40 | 21416 / 64.8 | no change |

## 3. Units of 0x02F8, 0x02F0 and 0x02E4

- 0x02F8 = MAP in **1/512 inHg absolute**, INFERENCE from FACTs: BP byte 0x0757 = 0x02F8 / 64 (runs §1); the default BP
  0xD048 = 239 and the constant 0xEF (239) used as the BP ratio numerator (0xA5EE, 0xA684, 0xB082) mark 29.9 inHg x 8;
  the 0x8000 floor of the key-on sample is 16 inHg; A9L's Bp is 1/8 inHg (GUFB ram.bp). kPa gives no round unit
  (239 / 101.3 = 2.36).
- 0xD2D2 then reads 115 Hz -> 5.0 inHg, 156 Hz -> 31.0, 198 Hz -> 51.7, 255 Hz -> 84.0 inHg abs; sea level is about
  154 Hz (a clean key-on at 153 Hz gave BP 234).
- 0x02F0 = 0xC5C4(0x02F8): linear (2560, 3277) to (37888, 65208) = 897.55 x MAP(inHg) - 1211; **0x02E4 is in the same
  units** (the error subtracts them, 0x7C2E). So MAP(inHg) = (0x02E4 + 1211) / 897.55: part target 39248 = 45.1 inHg
  abs, WOT target 52220 = 59.5 inHg abs (2.0 bar abs, about 1 bar boost). INFERENCE (scale), FACT (arithmetic).

Inputs note: in `g1-gates` the `keyon()` blocks d, e and h did not reset A/D 6/7 and HSI5, so d ran part load
at the previous block's settings (target 26992, as trace-2's part run), e at 900 rpm with TP 380 / MAF 300, and h at
900 rpm with TP 920 / MAF 850 (WOT flag set, which is why 0xC71F was read there). The gates and mappings shown do not
depend on those inputs.

## 4. Re6.4

- Set only at 0x8B38, in the power-up configuration (0x8B09-0x8B38): R42 = byte **0xD878** x 2; Rdf |= word table
  0x8AA6[R42]; Re6.4 = (R42 == 0x1C), i.e. **0xD878 == 14**. ANTI has 13. FACT (listing).
- Run `g1-gates` d (0xD878 poked to 14 before reset, part 2500 rpm, HSI2 200 Hz): Re6 0x71 (bit 4 set), the boost PWM
  moved to HSO 7 (28.6 %) and HSO 6 went steady; with 13: Re6 0x61, HSO 6 28.6 %. FACT. 0xD878 also selects the
  discrete outputs in 0xBE04 (13: HSO 7 from Re7.1 when [0x0419] != 0).

## 5. Rb0 (ISC duty word): its pin

- 0xB121: R34 = Rb0, R32 = 0, call 0xBC6B: width = Rb0 x [0xBBF8] (1736) / 32768 -> word 0x0450 and **0x0942**; the
  periodic routine 0x56B7-0x5703 writes period [0xBBF8]-1 = 1735 and the width to 0x0940/0x0942. 0x0940/0x0942 are the
  81C65 DUCE **DCO0** period and width registers (io-timing.md §2.10; HWREF names that pin "DCO0/HLOS ISC"). FACT.
- Run `g1-gates` e: Rb0 16000 -> 0x0942 847 (= 16000 x 1736 / 32768), 0x0940 1735; 0xD25E cells 255 -> Rb0 32640,
  0x0942 1729; cells 0 -> 0, 0. FACT. So Rb0 drives DCO0. That DCO0 is wired to the ISC valve is INFERENCE (HWREF pin
  name). Other channels of 0xBC6B: Rcc -> DCO1 (0xA730, period 1388), word 0x011E -> DCO2 (0xB336).

## 6. Gated boost-path lookups: gates and the runs that read them

| Lookup | Gate (FACT, listing) | Run that read it (FACT) |
|---|---|---|
| 0xC584 (word, RPM) | (a) overboost test 0x7CC1: RPM x 4 > [0xC4E8] 11000, TP > [0xC4EA] 19200, error < -[0xC4E6] 4260; Y < 0x02F0 sets Reb.3 -> R2c.1 and fault 0x43 (0x3F1F); the fuel cut follows from Reb.6 (§1). (b) Reb.1 (sensor fault Rdc.4/5/7): Y is the target (0x796A) | WOT 4500, HSI2 250 Hz: read 79 times, Reb 0x68 (bit 3); Y = 65535 (Y only, `g1v-pk`): Reb 0x00 |
| 0xC560 (word, signed Rc7) | HSI mask bit 1 (R0C.1 = HSI1 knock input on, from 0xD35F != 0), 0x799D | 0xD35F = 1: R0C 0xE7, read 504 times; Y 0x8000 flat -> 0x02DE 32768 |
| 0xD3DC (byte, RPM/32) | R60.7 (per PIP, 0x605C) and R61.6 (0xD35F != 0, ECT > [0xD352] 127, RPM x 4 > 3200, load > 16384; 0x6D0F-0x6D2B) and RPM x 4 < 20000 | 0xD35F = 1, 0xD352 = 0, WOT: R61 0x40, read 327 times |
| 0xD3E8 (8 x 10 table) | as 0xD3DC, plus knock accumulator 0x03EE >= 0xD3DC << 4; caps Rc7 + 1 | same run with 0x03EE written 0x7FFF: read 25-54 times; cells all 0 so Rc7 stays 0 |
| 0xC5A8 (word, RPM) | Rc9.7 and 0xD362 != 0 (0x79EC). Rc9.7 = off-chip port 0x0930 bit 3, debounced at 0x58F4-0x5929 | 0xD362 = 1, port 0x0930 = 0x08: Rc9 0x80, read 40 times (0xD5B8, same gate, read 31) |

- ANTI's calibration closes the knock path twice (0xD35F = 0 and 0xD352 = 127, an ECT no signed byte exceeds) and the
  switch path once (0xD362 = 0). The writer of 0x03EE that adds knock signal was not found by direct addressing
  (only the subtract at 0x6C74 and the clear at 0x6D38); it is written indirectly (INFERENCE: the HSI1 handler).
- Sizes: 0xD3E8 is 8 x 10 = 80 bytes and ends at 0xD438 (a separate function); rows from 0xC140(load) 0..7, columns
  from 0xC124(RPM x 4) 0..9 (R30 is the column and R32 the row in the stub 0x78B0: `ml3b R36,R34,R33; ad2b R36,R31`).

## 7. 0xC20A (in 0xBE04, gate Re9.2): not boost; an ECT switch for HSO 4

- 0xBE75: R36 = 0xC1CC (1), R30 = 0xC1CD (2). 0xC1CD = 0: on; 1: off; else table when Re9.2. Table stub 0x789E (signed
  cells): column = Ra5 >> 1 (integer RPM / 2048), row = byte 0x031D >> 2 (integer load / 16384), 5 columns. Cell to
  0x03FA; cell > ECT Ra7 -> off (0xBEC1: HSO command 0x04 via the queue 0xBF1E when 0xC1CC = 1, else LSO bit 0
  clear; Re0.6 set); else on (0x14 / LSO bit 0 set; Re0.6 clear). FACT.
- Re9.2 (0x91F8-0x9205): call 0x8099 with bytes 0xC7C4 = [20, 60, 30, 210, 120]: start ECT Ra6 >= [0xCF38] 75 needs Rbe
  >= 20; Ra6 > [0xCF39] 33 needs Rbe >= 60 and Rbf >= 30; else Rbe >= 210 and Rbf >= 120. Rbe/Rbf count seconds since
  start (9 at 10 s, 29 at 30 s, 119 at 120 s in `g1-gates` h). So Re9.2 = time since start past a start-ECT limit. FACT.
- Size 5 x 5 = 25 bytes; 0xC223 (table.air_c223) starts right after. FACT.
- Runs: `g1-gates` h (Ra6 97: Re9.2 set between 10 and 30 s, 0xC20A read 4004 times, Re0.6 set); `g1-c20a` at 2500 rpm:
  cell 121 > ECT 97 -> HSO 4 commands 0x04; cells 0 -> 0x14; 0xC1CD = 0 -> 0x14. FACT. What HSO 4 drives is
  hardware: UNKNOWN (an ECT-, speed- and load-switched load such as a fan or pump is INFERENCE, weak).

## 8. R40 from the BP block (0xA5D8-0xA6EF)

- R40 = 0xD9D0(TP 0x0098) x 0xEF00 / (0xD9C6(0x0757) << 7): a TP-scheduled demand times the BP ratio 239 / f(BP). It is
  the set point of a loop whose feedback is 0x022C / 0x0742 (input word 0x0110 filtered at 0xA569-0xA592; 0x0742 is
  updated only below an RPM limit, a closed-position learn): R34 = max(0, R40 - [0xD8C2] x (0x022C - 0x0742) / 2) ->
  0x0228 (filter [0xD8B8]); R40 >> 2 - 0xDA28(0x0214) x 0xEF00 / 0x0756 -> 0x022A (filter [0xD8BA]) -> x [0xD8B2] +
  0x0742 / 2 -> 0x0226; with R69.2, 0x021C = 0x022C / 8 - 0x0226 / 8 and 0x0224 from 0xDDD2(BP) x 0xD9F8(0x0228). FACT
  (listing). 0xD9D0 is flat 0, so R40 = 0 in ANTI. The layout is A9L's EGR (EVP feedback) loop: INFERENCE.

## 9. 0xC902 full decode

- Stub 0x7768 sets Re8.5: X compared signed (`jge` at 0x779F), Y unsigned. The search compares the input with the X of
  the next pair and stops at the first X it is >= to. Curve: (255,64) (239,64) (160,43) (0,43) (0,43) (0,43); 0xC90E
  (the next curve, (127,50) (128,50) ...) follows at +12.
- So: 0x0757 160-255 interpolate correctly (signed -96..-1 stop at the right pair); 0-127 (signed >= -17) stop at pair 0
  and return 64; 128-159 (signed < -96) pass X 0, 0, 0, 127 and stop at 0xC90E's X 128 (-128), returning 0xC90E's Y.
- Run `g1-c902` (cranking 200 rpm, 0x0757 written; 0x0382 proportional to the result): 721 (64) for 255/247/239/127/100/
  50/0; 653/597/540/484 for 220/200/180/160; 563 (50) for 128-159; with 0xC90E's Y bytes poked to 100: 1126 (100). FACT.
  BP is 128-255 (§1), so 16-20 inHg BP misreads as 50 instead of 43.

## Ledger changes

In `research/09-calibrations/GHAJ0/ledger.toml`, citing this file:
- Replaced: `function.map_freq`, `function.boost_meas`, `function.boost_tgt_bp`, `function.crank_bp`,
  `table.boost_duty_base`, `table.boost_target`, `table.boost_mult`, `axis.boost_acc9`, `table.isc_duty` (note).
- New functions: `boost_limit_rpm` (0xC584), `boost_tgt_knock` (0xC560), `boost_tgt_rpm_sw` (0xC5A8),
  `knock_threshold` (0xD3DC). 0xD5B8 is entered once, as trace-5's `function.spark_limit_switch`.
- New tables: `boost_duty_wot` (0xC71F), `knock_count_cap` (0xD3E8, on the trace-7 axes `tf_row8` and
  `c223_col10`), `hso4_ect_on` (0xC20A, axes `hso4_load5` and `hso4_rpm5`).
- New scalars: 0xC4D8, 0xD048, 0xD878, 0xC4FC, 0xC4F2, 0xC4F6, 0xC4DE, 0xC500, 0xC4F0, 0xC4EE, 0xDD41, 0xD35F,
  0xD362. New RAM: `bp` (0x0757), `map`, `boost_meas`, `boost_target`, `boost_duty`, `isc_duty` (Rb0), `wot`
  (R24.0), `fault43_count` (0x01BF).
- The `[catalogue] notes` sentence on HSI2 now reads: HSI2 is a frequency MAP sensor; BP 0x0757 is MAP latched at
  key-on.

## Still open

- The adder of the knock accumulator 0x03EE: an indirect store; only the subtract (0x6C74) and the clear (0x6D38)
  are direct. That it is the HSI1 handler is INFERENCE.
- What reads Rad.3 (set at 0x7FFB). Rad.2 fails fault slot 0x0A at once (trace-6 §1); R92.7 is set by the load
  limit 0xD302 and turns the boost loop off (trace-5 §3).
- Rdc.5 and Rdc.7 (with Rdc.4 they set Reb.1, the 0xC584 fallback target): trace-7 §6 reads them as the ACT and ECT
  range faults from out-of-range runs; only bit 4 (TP) was re-run.
- KAM survival of 0x0744/0x0756 across a key cycle: needs a `key_cycle` profile. INFERENCE for now, better supported
  by the restart range (§1).
- Hardware (UNKNOWN by rule): what HSO 4, DCO0 (ISC by the HWREF pin name, INFERENCE) and port 0x0930 bit 3 connect
  to; the MAP sensor part.

## 10. Check (second pass)

| Claim | Verdict | Evidence |
|---|---|---|
| §1: BP 0x0757 is the HSI2 MAP reading latched at key-on, = 0x02F8 / 64; running HSI2 never changes it; a start before 5 s loses the sample (239), a start at 6 s keeps it; 0xC4D8 = 1 selects MAP mode | Confirmed. One caveat: the clean key-on does not reliably avoid the first short period | `g1v-bp`, `g1v-bp2`: 150/152/155/157 Hz gave 0x02F8 14132/14716/15604/16171 and 0x0757 220/229/243/252. 200 and 225 Hz running left 0x0757 unchanged. 158 and 162 Hz (0x02F8 above 16383, so << 2 wraps below 0x8000) gave 239. Start at 2 s: 239, 0x0744 = 0; at 6 s: 220, 0x0744 = 0x80. 0xC4D8 = 0: 0x02F0 = 0x031C (9558), BP 239. Neither indirect clear loop reaches 0x0756: 0x2032 clears 0x0016-0x0691, 0x41B2 clears 0x0758-0x07B3. With the 12 ms delay 152 and 155 Hz were rejected (0x02FC peak 34596 / 31198); with 20 ms, 157 Hz was |
| §2: base duty 0xC64E at part throttle, 0xC71F at WOT | Weakened | 0xC71F only while 0x02DC < 0xFFFF, about the first 8 s of WOT boost; then 0xC64E (§2) |
| §1: overboost cuts fuel; Reb.3 is the cut; the instruction not found | Weakened, then resolved | The cut is Reb.6 -> Rae.0 -> Re5.2 (§1). Reb.3 without Reb.6 does not cut |
| Still open: the writer that clears R66 and Rad | Resolved | The software restart 0x5149 -> RAM clear 0x2032 (§1) |
| §4: Re6.4 only at 0x8B38 when 0xD878 == 14; it moves the boost PWM to HSO 7 | Confirmed | `g1v-cfg`: 13 gave Re6 0x21, HSO 6 33.5 % and HSO 7 100 %; 14 gave Re6 0x71, HSO 7 33.5 % and HSO 6 100 % (steady). 12 gave Re6 0x61 and HSO 6 52.6 %, another output configuration not covered here. The other Re6 bit-4 hits are misaligned data (0x4522, 0x5EFC) |
| §5: Rb0 -> 0x0942 = Rb0 x 1736 / 32768, period 1735 (DCO0) | Confirmed | `g1v-cfg`: Rb0 15360 -> 813, 20480 -> 1085, cells 128 -> Rb0 16384 -> 868. The DCO0 name rests on repo documentation (hw-requirements.md: GHAJ0 uses DCO0, DUCE at 0x0940-0x096E), not on the ROM |
| §9: 0xC902 decode | Confirmed | Bytes FF 40 EF 40 A0 2B 00 2B 00 2B 00 2B, then 7F 32 80 32. `g1v-c902` at 200 rpm: 0x0382 721 at BP 255/127/60; 597 at 200; 506 at 170; 484 at 160; 563 at 159/150/140/128. `g1v-pk`: 0xC90F and 0xC911 = 80 gave 901 at BP 140 (721 x 80 / 64); 597 at 200 unchanged |
| §2: P gain 0xC4FC, I gain 0xC4F2, limits 0xC4F6/0xC4F4; R24.0 is the WOT flag | Confirmed | 0x7A45 `sml2w [Rf2+338]` (Rf2 = 0xC1C4) = 0xC4FC; 0x7A8D [Rf2+32E] = 0xC4F2; 0x7A70-0x7A84 pick the limits by TP R90 against 0xC782(0x00A4). `g1v-boost`: P x 2 took 0x02E8 83 -> 167; 0xC4F6 = 4000 took 0x02E2 9832 -> 11632 and HSO 6 74.3 -> 78.9 %. R24 0x65 at WOT, 0x60 at part. The limit-select gate (0xC782) was not tested by a run |

Not re-checked: the §6 gated lookups (0xC560, 0xD3DC, 0xD3E8, 0xC5A8/0xD5B8), §7 (0xC20A and Re9.2), the §3 units
(INFERENCE; the arithmetic agrees with the 0xC5C4 points (0,0), (2560,3277) and (37888,65208)) and the §8 R40 loop.
The all-0xFF poke of 0xC584 in `g1v-ob` overwrote its X values and is not cited; nor is a poke of 0xC782 that
changed nothing.
