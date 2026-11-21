# trace-4: census batch D (the gated lookups)

The 19 calibration lookups the census had left without an entry, plus the two traces the verifier
asked for (`function.spkmul_drive`, the knock-window scale). Every one is now a ledger entry in
`research/09-calibrations/GUFB/ledger.toml`, traced in the listing and checked by a run that opens
its gate. After this batch every census row has an entry except 0x003C and 0x0040, which are RAM.

Labels as in the other traces: **FACT** (code, ROM bytes, a run), **INFERENCE** (reasoned; the
reason is given), **CONFLICT** (two sources disagree; recorded in `conflict`).

## 0. Method

- Runs use a stock `eec-bench` built from this branch (no census hooks), except p18, which needs
  the census build (`census-build.patch`, README). Each probe file in `probes/` is the exact
  request script: `eec-bench <ROM> --script probes/<name>.jsonl`. p17b takes X3Z.BIN
  (`research/09-calibrations/roms/public/eec-iv/eecanalyzer/GUFB/X3Z.BIN`); p23 and p24 load the
  A9L image themselves; the others take the openeec A9L.bin.
- Each gate is opened by `poke_cal` on its calibration byte. The arms of a probe restore one
  snapshot, so every arm starts from the same engine state.
- `lookups` (the stock lookup record) shows whether a curve or table was read, with the input
  and the cursor. Timer sets and indexed arrays are not lookups, so they are proved by their
  effect on RAM or outputs (p18 by the census build's Check_Timers record).
- RAM bases: R72 = 0x180, R74 = 0x27E, R76 = 0x37A (read in p24's setup). So Lambse1 = 0x20A,
  Egrate = 0x16F, Lammul = 0x168, Injdly = 0x180, Mfamul = 0x272, Mult_bp311 = 0x200,
  Mph_FiltH = 0x2BD, Tsladv = 0x21E, Min_pip_dly = 0x3C0, Fmem_monitor = 0x382,
  C14FIL = 0x1AA + index, Sltmr = 0x139, Desmaf = 0x158, Ipsibr = 0x154.

## 1. Automatic transmission (TRLOAD >= 4): 0x8C26, 0x9CC8, 0x9390, 0x92D6

Listing (FACT):
- 3B48-3B97: with TRLOAD [9E5C] <= 3, Dndsup (R26.6) = Ndsflg at once. Above 3, Dndsup sets
  once Nddtim (Rcc, timer list 6A38: byte, 1/8 s) reaches fn8C26(ECT) (call 35AC: X signed,
  Y unsigned); after leaving drive it clears once Nddtim reaches Nddelt [9068] (0 in every member).
- 4A5D-4A82: TRLOAD >= 4, open loop, Dndsup rising while Neuflg is set: Lammul = fn9CC8(ECT)
  (ldsbw, SUWordLU). 469E-46AC: Lambse x Lammul >> 8, so 256 = 1.0.
- 59FA-5A0F, 5A5A: Isf_neut is clear only with Dndsup = 1 and TRLOAD > 3; then 5A64 takes
  Drv_aflw 0x9390 in place of Neu_aflw 0x939C.
- 5BDA-5BE3: **with TRLOAD = 3 and Dndsup = 1 the idle logic jumps to the dashpot branch**
  (5C28, Iscflg = -1). So in a manual car in gear the strategy never reaches RPM control, and
  5D02-5D17 (Dndsup selects 0x92D6) is reached only with TRLOAD != 3. The census note that "an
  idle run in drive would read 0x92D6" is wrong for every member (all have TRLOAD 3).

Runs (p12b stock, p12 with TRLOAD = 4; warm idle 40 s, then gear 1 at a 650 rpm dyno hold;
in gear the plant's NDS reads 980 counts, which sets Indflg and so Ndsflg):

| Arm | Result |
|---|---|
| p12b stock, gear 1, hold 700 | Dndsup 1, Iscflg -1 (dashpot, Spkmul from fn92CE); no 0x92D6 read |
| TRLOAD 4 | 0x8C26 (X 99), 0x9390 (X 46), 0x92D6 (X 344) read every pass; 0x9CC8 read once at engagement; Iscflg 1 |
| Nddtim | 1, 3, 7, 15, 31, 55 at 0.2, 0.5, 1, 2, 4, 7 s: 8 counts per s, so 1/8 s (FACT) |
| stock fn8C26 (Y 3) | Dndsup set between 0.2 and 0.5 s (3/8 s) |
| fn8C26 all Y = 40 | Dndsup still clear at 4 s, set by 7 s (5 s) |
| fn9CC8 all Y = 320 | Lammul 318 at 0.5 s, 305, 280, 256 by 4 s (stock 256 throughout) |
| fn92D6 all Y = 64 | Spkmul 127 -> 64 |
| fn9390 all Y = 150 | Desmaf 4966 -> 6438. Stock: A = fn9390(46) = 104, M = 64, 2·((104·64) >> 2) = 3328, + 1638 (Ipsibr at its clamp) = 4966. Poked: 2·((150·64) >> 2) + 1638 = 6438 |

## 2. Shift light (Tstrat = 1): 0x8C34, 0x8C50

Listing (FACT), Upd_ShiftL 6A7B-6ADC: only with Tstrat [9E5D] = 1 and not Apt.0. R14 =
fn8C34((int)ECT) (SUWordLU) + fn8C50(Load) (UUWordLu). Sltmr_flgs (Rec.6) is set while Rpmx4 >
[8C0C] (SPTRPM) or Rpmx4 > R14; Sltmr (0x139) then counts in 1/8 s; ShLight_On (R47.2) is on
while 12 < Sltmr <= 32 ([8C10], [8C11]) or Rpmx4 > [8C0E].

Runs p13 (Tstrat 1, 3rd gear, 2000 rpm hold, Rpmx4 8000, Load 8930, ECT 200 °F):

| Arm | R14 | R47.2 at 4 s |
|---|---|---|
| stock | 0 + fn8C50(8930) = 8521 | off |
| fn8C50 Y = 4000 | 4000 | on (Sltmr 7 at 1 s, 31 at 4 s) |
| fn8C50 Y = 7900 / 8100 | 7900 / 8100 | on / off |
| fn8C50 4000, fn8C34 Y = 3900 / 4100 | 7900 / 8100 | on / off |
| fn8C50 4000, fn8C34 Y = 8000 | 12000 | off |

So both curves are in Rpmx4 counts (0.25 rpm) and add (FACT).

## 3. Knock control: 0x979C, and the window scale of 0x9792 and WOPEN

Listing (FACT):
- 6E10-6E32: Knock_enabled (R4F.6) needs ECT > [946C], Rpmx4 > RPMMIN [9468], Load > LODNOK
  [946A] and Kihp [947A] != 0. **RPMMIN is 32000 (8000 rpm) in every member**, which is why the
  census poke of Kihp alone set nothing.
- 6D62-6D8F: with Knock_enabled, X = Rpmx4 >> 7 (32 rpm), entry 35B7; when Tsladv (timer list
  6A2D: word, ms) >= Y x 16, Tsladv -= Y x 16 and Spkadv of every cylinder gains one count.
- Sub39 6CE5-6D08: R50:R52 = PIPH_PW x Mkay; above 2^30 it saturates; else R52 = product >> 14,
  then x Htime_beta >> 15; KTS on time = Prev_PIP_time + that. Mkay (6BD5-6C0F, 0x8000 = 1.0,
  clamped 0.9 to 1.1) is the PIP period over twice the high time, so (PIPH_PW x Mkay) >> 14 is
  the PIP period and the window opens Htime_beta/32768 periods after the PIP.

Runs p19 (Kihp 1, RPMMIN 4000 = 1000 rpm; 2000 rpm hold; Tsladv read 25 times, 0.137 s apart):

| Arm | Knock_enabled | Tsladv |
|---|---|---|
| Kihp 1 only | clear | 0, no 0x979C read |
| enabled, stock (Y 28 at X 62: 448 ms) | set | saw-tooth, peak 452 |
| all Y = 255 (4080 ms) | set | climbs 130 per read (ms), 4038 then wraps to 86 |
| all Y = 8 (128 ms) | set | wraps every read, peak 150 |

Peaks pass Y x 16 by up to one background pass, because the test runs on the next new PIP.

Runs p20 (knock enabled as p19; 2000 rpm, PIP period PIPHi_ETime 3125 ticks of 2.4 us;
PIPH_PW 1562, Mkay 32769, so 2 x PIPH_PW x Mkay / 32768 = 3124). KTS on (HSO 9) phase =
HSO time mod 3125:

| Arm | Htime_beta | Predicted phase | Observed |
|---|---|---|---|
| stock (WOPEN 32768) | 32768 | reference | 2600, 2600, 2600 |
| fn9792 all Y = 64 | 40960 | 2600 + 781 - 3125 = 256 | 256, 256, 256 |
| WOPEN 24576 | 24576 | 2600 - 781 = 1819 | 1819, 1819, 1819 |
| WOPEN 16384 | 16384 | 2600 - 1562 = 1038 | 1038, 1349, 1377 |

The WOPEN 16384 arm matches at the first window and lands later afterwards; that delay is not
traced further. The other arms fix the scale: Y/256 and WOPEN/32768 of a PIP period (FACT).

## 4. High-speed flags (speed limiter B): 0x980D, 0x981B

Listing (FACT): Check_spd_lim 4141-41A0: with Vstype [8EA1] = 0 both flags clear. Slq2 sets
above limiter B on [9A88] and clears below off [9A89]; Hspflg (Re7.2) follows Slq2 unless Slq1
(limiter A [9A86]) is set. 57F9-5808: Saf -= fn980D(Mph_FiltH). 46C0-46E3: Lambse1 = Lambse x
(fn981B << 8) >> 16, so Y/256.

Runs p14 (4th gear, about 52 mph; limiter B poked 40/35):

| Arm | Hspflg | Saf | Lambse1 |
|---|---|---|---|
| stock | 0 | 164 | 32640 |
| limiter B 40/35 | 1; both curves read (X 53) | 165 | 32512 (= 32640 x 255/256) |
| + fn980D all Y = 40 | 1 | 124 | 32512 |
| + fn981B all Y = 128 | 1 | 164 | 16320 (x 0.5) |

Mph_FiltH read 51.79 when the plant reported 51.82 mph; the plant's speed sensor scaling is the
plant's own assumption, so the mph unit stays INFERENCE (as `ram.mph_filt`). GUFB.xdf scales both
X axes as X/2 mph: CONFLICT, recorded.

## 5. MFA tables: 0x9069, 0x9A4E

Listing (FACT):
- 4628-4676: with Mfa_on and Mfasw [8FDD] != 0: rows fn8D16(Perload) << 4 (axis `perload`),
  columns fn8CDE(Rpmx4), 10 columns; multiplier = 0x80 + ((cell x Mult_bp311 >> 8) x Mfamul x 4
  >> 8), clamped at 255, in place of 0x80 at 4690.
- 534E-539B: with Mfa_on (no Mfasw test): columns fn8D46(Rpmx4), rows fn8D32(Load), 4 columns;
  Egrate x (0x2000 - (cell x Mult_bp311 >> 8) x Mfamul) / 0x2000, floored at 0.
- 67E2-67F7: Mfamul ramps by Mfarmp [8FF8] = 13 per pass to 128 while Mfa_on.

Runs p16: the MFA window pokes of trace-1.md section 4.3 (Vstype 0, Mfasn 0xFFFF, Mfanlo 4000,
Mfanhi 12000, Mfall 0) and [8FD8] = 0, from the p11c road snapshot; reads at 40, 70, 100 s.

| Arm | at 70 s (Mfamul 128, Mult_bp311 128) |
|---|---|
| 0x9069 all cells 0 | Lambse1 31365 (x 1.0) |
| 0x9069 all cells 32 | Lambse1 39206 = 31365 x 160/128 |
| stock cells (128) | Lambse1 63500 (about x 2: the 255/128 clamp; MFA then dropped out) |
| 0x9A4E all cells 0 | Egrate 17 (no reduction) |
| 0x9A4E all cells 64 | Egrate 8 (17 x 0.5 = 8.5) |

GUFB.xdf calls both cells multipliers (X/128). The code adds 0x9069 to 1.0 and subtracts 0x9A4E
from 1.0: CONFLICT, recorded.

## 6. Lugging (Ldflg): 0x982A, 0x9846

Listing (FACT): Update_clolp 41A1-41E5 sets Ldflg (Re9.1) with Prld_ff (Perload >= LDMH +
LDMHH), not Apt.0, Ldel [97B2] < ECT < Ldeh [97B3] (signed), Lugtmr >= LDLTM [97B5] and Wmegol.
Sub13 45A7-45E7: multiplier = (fn982A(Rpmx4) x Mult_bp212A + fn9846(Rpmx4) x fn94F8(Bp)) >> 7
(low bytes), in place of 0x80 at 4690.

Every member has Ldel 127 (254 °F) above Ldeh 110 (220 °F): no ECT passes. Nine members also
have LDLTM 40 above the Lugtmr ceiling LUGTIM 32. Runs p15 poke Ldel 50, LDLTM 20 and LDMH
20000 (4th gear, 1000 rpm hold, 60 % throttle, after a 120 s warm idle):

| Arm | Lambse1 |
|---|---|
| stock | 27540 (no Ldflg) |
| gate open | 33134 = 27540 x 154/128 (fn982A(4000) = 154) |
| + fn982A all Y = 64 | 13770 = 27540 x 64/128 |
| + fn9846 all Y = 64 | 33134 (fn94F8(240) = 0 at sea level) |
| + fn9846 Y = 64 and fn94F8 all Y = 128 | 46904 = 27540 x (154 + 64)/128 |

## 7. MAF and TP failed together: 0x90E2

Listing (FACT): 3A8C-3A8F: in the failed-MAF path, Tfmflag (Rc5.4, TP failed) skips the TP x
RPM table and 3AF9-3B05 sets Archg = Archfg = fn90E2(Rpmx4), with no Bp term.

The engine plant drives every A/D channel, so p21 uses plant `none`: the A/D values of a warm
1200 rpm engine run, BP at 159.2 Hz on HSI 2, the fuel-pump monitor port 4, PIP at 1200 rpm, and
the MAF (6) and TP (7) channels set to 0.

| Arm | Rc5 | Read | Archg |
|---|---|---|---|
| MAF and TP good | 0 | neither | 9440 |
| MAF 0 | 0x08 | 0x9102 (row 0.70, column 3.5) | 7969 |
| MAF 0, TP 0 | 0x18 | 0x90E2 (X 4800) | 2810 = fn90E2(4800) |
| + all Y = 3000 / 1000 | 0x18 | 0x90E2 | 3000 / 1000 |

## 8. Fixed injector timing in neutral: 0x9ABD

Listing (FACT): Sub27 4CFD-4D16: not in drive and Cintsw [8FDE] != 0: Check_Timers(0x9ABD);
once elapsed, R3F = Cintv [8FDF] and Injdly is filtered towards Cintv x 256 (4D7C) instead of
the 0x9160 value. Check_Timers 374F-3785: CY = 1 until Atmr1 (and Atmr2) reach the band's bytes.

Runs p17 (A9L, hot start, neutral idle; Tcstrt 95, hot band):

| Arm | Injdly at Atmr1 25 / 55 / 70 / 85 / 100 |
|---|---|
| stock | 22528 throughout |
| Cintsw 1 (hot byte 75) | 22528, 22528, 22528, 29696, 29696 |
| Cintsw 1, hot byte 30 | 22528, 29696, 29696, 29696, 29696 |
| Cintsw 1, hot 30, Cintv 60 | 22528, 15360 (= 60 x 256) onwards |

Runs p17b (X3Z.BIN, unpoked: Cintsw 1, Cintv 0, all five bytes 0): Injdly 0 from Atmr1 25;
Cintsw 0: 19200 (the table); hot byte 50: 19200 at 25, 0 from 55. So X3Z's own calibration reads
this timer set.

## 9. Alternator control: 0x93E8

Listing (FACT): Upd_HiFan 62B5-6334. ECADHP [93E1] is 0 in every member. 6305 reloads R42
with Thrmhp [9E65]. With Thrmhp = 1 and Usaflg (Rca.7) clear the timers are skipped and the quals
at 6320 decide. Otherwise Check_Timers(0x93E8) runs: elapsed sets R47.6; not elapsed sets it too
unless Thrmhp = 0 (631B), when the quals decide (R47.6 cleared only with ECADI Rdf.2 and Ecadq1-3
all set). So the delays change the output only with Thrmhp = 0 (S0Z; the other nine have 1) and
ECADI set; no plant drives ECADI, so there is no effect probe.

Run p18 (census build, cruise at 52 mph): with ECADHP = 1 the census record holds
`3 93E8 6319 ... 2177` (Check_Timers with R30 = 0x93E8, return 6319, 2177 calls); the stock run
has no 0x93E8 row.

## 10. Minimum PIP period: 0x8C12

Listing (FACT): 3E55-3E6A copies the word at 0x8C12 + (PIPsC - 4) to Min_pip_dly (0x3C0);
Pip_inth 27D0 loads it; 291D-2928 ignore a PIP low edge that comes sooner than Min_pip_dly/4
after the PIP edge (not probed). 2.4 us per count: PIPHi_ETime is 3125 at 2000 rpm with 4 PIPs per
revolution (7.5 ms, run p20).

Runs p24 (poke, reset, warm start): Min_pip_dly 961 stock; [8C16] = 3125 gives 3125; [8C12] or
[8C14] poked gives 961 (PIPsC 8); PIPsC 6 with [8C14] = 3125 gives 3125.

## 11. Fault filters: 0x8F1B, 0x8F31

Listing (FACT): updTCodes 76E0-779F, called at 22 sites with index bytes 0-21 (third argument).
Threshold [0x8F1B + i], up count [0x8F31 + i]. On a pass that sees the fault, C14FIL[i]
(0x1AA + i) += up count (clamped 255) and the fault bit and KAM code are set once it reaches the
threshold; otherwise the filter loses 1. The monitor runs from Vip_enable (4 s after power-up,
6E51-6E5D).

Runs p22 (plant none, inputs as section 7, PIP 800 rpm, ECT channel 1023: index 9, ECT high,
Fmem_monitor bit 3). Reads at 4.0, 4.2, 4.4, 4.6, 5.0, 6, 8 s:

| Arm | C14FIL[9] | Fmem_monitor bit 3 |
|---|---|---|
| stock (up 100, threshold 200) | 0, then 255 | set from 4.2 s |
| up count [8F3A] = 1 | 0, 8, 18, 27, 46, 93, 186 | clear throughout |
| up 1, threshold [8F24] = 50 | 0, 8, 18, 27, 46, 94, 189 | set from the 94 read |

## 12. Output circuit checks: 0x8F7C

Listing (FACT): Sub71/Sub72 7AA1-7AD3 compare the OCC change with the word at 0x8F86 + the
signed second argument. Offsets used: -10 (7A00, code 81), -8 (7A06, 82), -6 (7A60, 83, only
with Hedfhp [941D] = 1), -4 (7A34, 84, only with Vegrbp clear), -2 (7A13, 85), 0 (7A19 and the
continuous check 7378, 87), +2 (7A48, 88, only with Fan_enble [941C] = 1). So the array is the
seven words 0x8F7C-0x8F89.

Runs p23 (bench plant, KOEO self-test, codes): stock 11. Each word poked to 0xFFFF: 0x8F7C 81,
0x8F7E 82, 0x8F82 84, 0x8F84 85, 0x8F86 87; 0x8F80 and 0x8F88 none (Hedfhp and Fan_enble are 0).
Every poked run also reports 15, the ROM checksum code, because the poke changes the checksum.

## 13. The gates over the ten members

Read from the ROM bytes of every `[members]` image (`openeec-a9l`, `dantob-a9l`, `kvitek-a9l`,
`a3m`, `a3m1`, `a3m2`, `a9m`, `d3d`, `s0z`, `x3z`):

| Gate | Nine members | X3Z | Opens |
|---|---|---|---|
| TRLOAD [9E5C] | 3 | 3 | 0x8C26, 0x9CC8, 0x9390, 0x92D6 (needs >= 4) |
| Tstrat [9E5D] | 0 | 0 | 0x8C34, 0x8C50 (needs 1) |
| Kihp [947A], RPMMIN [9468] | 0, 32000 | 0, 32000 | 0x979C (needs Kihp != 0 and RPM above RPMMIN/4) |
| Speed limiter B [9A88]/[9A89] | 255/255 | **190/170** | 0x980D, 0x981B above 190 on Mph_FiltH |
| Ldel/Ldeh [97B2]/[97B3] | 127/110 | 127/110 | 0x982A, 0x9846 (empty ECT window in all) |
| LDLTM [97B5] vs LUGTIM [943F] | 40 vs 32 | 8 vs 10 | second Ldflg block in nine members |
| MFA window (Mfanlo/Mfanhi, Mfall, Vsmpg, Mfasn) | 24000/7400, 32768, 254, 400 | 6000/28000, 23593, 0, 28000 | MFA mode (0x9A4E); blocked in nine members; X3Z's bytes are open, but MFA did not start in a 100 s X3Z road run (Rec.0 and Mfamul 0) |
| Mfasw [8FDD] | 1 | **0** | 0x9069 also needs it |
| Cintsw [8FDE], Cintv [8FDF] | 0, 116 | **1, 0** | 0x9ABD (X3Z reads it, run p17b) |
| ECADHP [93E1] | 0 | 0 | 0x93E8 |
| Thrmhp [9E65] | 1 (S0Z 0) | 1 | codes 81, 82 of the OCC array |
| Hedfhp [941D], Fan_enble [941C] | 0, 0 | 0, 0 | codes 83, 88 of the OCC array |

Tstrat, TRLOAD, ECADHP, Kihp, RPMMIN and Ldel/Ldeh are the same in all ten. Curves whose bytes
differ in X3Z: 0x982A and 0x9846 (64 throughout), 0x90E2, 0x9A4E (all 0). The fault arrays differ
in A3M, A3M1, A3M2, D3D, S0Z and X3Z.

## 14. After this batch

A stock engine run (idle, part throttle, WOT, closed throttle) lists 0 undefined tables and 0
undefined functions (`lookups`: every entry's `definition` set: 19 tables, 71 functions), and so
do the A9L and X3Z road runs of p11c's script and every arm of p12-p16, p19 and p21.
