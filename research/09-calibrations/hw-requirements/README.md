# What hardware each public strategy uses

**Status:** survey of 2026-11-21 from main `8f1fc90`. Research only: no emulator source was changed.
Every public EEC-IV strategy key with 8061 code (52 of the 53) was run headless on the emulator, and
so was every member image (112 images, 47 runs each). P3M (8065 code in a 56 KB image) and the 8
EEC-V groups were run as far as the 8065 core goes, which is the foreground only.

**Labels**, as in the rest of the corpus: **FACT** (read from a run, the code or a cited source),
**INFERENCE** (reasoned from facts), **UNKNOWN** (not settled; the text says what would settle it),
**CONFLICT** (sources disagree; each side is given). One more label is used in the TSV:
**ROM-NOT-EXTRACTED**, for what the ROM decides in code this survey could not run (the
interrupt-driven outputs of P3M and the EEC-V groups on the 8065 core). It is not a wiring unknown;
section 5 says what would extract it.

**The rule kept here.** What the ROM decides is FACT from a run or the code, never UNKNOWN: which pins
it drives, how, and from which inputs. What is wired to a pin is outside the ROM: the relay, solenoid,
lamp, connector pin or part number. So every role name ("fuel pump", "ISC") is INFERENCE at best, and
the tables keep the behaviour and the name apart.

## Files

| File | What it is |
|---|---|
| [hw-requirements.md](./hw-requirements.md) | The readable master table (one row per EEC-IV key), the driver demand per strategy, and the 8065 table |
| [hw-requirements.tsv](./hw-requirements.tsv) | The master table in full. One row per strategy (52 EEC-IV keys, P3M, 8 EEC-V groups); every column has a `_label` column |
| [images.tsv](./images.tsv) | One row per image: injector and ignition channels, driver counts, and where a member image differs from its strategy's reference image |
| [strategies.md](./strategies.md) | Every TSV field per strategy, with its label |
| [compatibility.md](./compatibility.md) | Which strategies can run on which module: this survey's driver demand joined with the board catalogue's module families, the 4-to-6-cylinder answer, and EDIS-4/EDIS-6 pairings |
| `runs/whatif/` | Base-run reports of patched copies (type byte, guard byte, PIPsC) used by compatibility.md section 6; the patched images are not kept |
| `runs/base/` | The base-run part of every image's `hwscan` report (the full 47-run reports are about 50 MB; `tools/` rebuilds them) |
| `runs/static.txt`, `runs/eecv/`, `runs/list.tsv` | The static I/O census (`hwstatic`), the 8065 foreground runs (`hwscan65`), and the image list the runs used (image paths of their day, under `roms/public/`; `../roms/MOVED.tsv` maps each to its place beside its ledger) |
| `tools/` | The scanner crate (`hwscan`, `hwstatic`, `hwscan65`, `peek`, `rpmscan`) and the Python steps: `gen_list.py`, `parse.py`, `classify.py`, `report.py` |

## 1. Answers

All FACT from the runs unless labelled. Strategy ids are identity scheme 3 keys.

1. **Processor and layout.** Every EEC-IV key except P3M is 8061 code in one bank. The loader classifies them
   that way, and the catalogue agrees. (Reference images: 32 KB for GUFB/A9L, DC, LUX0 and T23B; 8 KB
   for aa; 56 KB for the rest.) P3M is 8065 code in a 56 KB single-bank image (bank 8). The
   EEC-V groups are 8065: CCAQA, CDAN4, CDAN6 and CQAB1 are 112 KB with banks 1 and 8 (CQAB1's file
   order is reversed); NGIC9, NGICA, RZASA and RZAU1 are 256 KB with banks 0, 1, 8 and 9.
2. **Ignition, every EEC-IV key.**
   - 46 keys drive a SPOUT-type output: one pulse per PIP with an idle duty of 0.45 or more, on HSO5
     (37 keys) or HSO8 (9 keys). Which ignition module that pin feeds is wiring.
   - 6 drive an EDIS SAW: in an image with no SPOUT-type pin, the widest once-per-PIP pulse, under
     4 ms at idle, whose width falls with speed. ANY1 uses HSO5; GHAJ0, VET1, both CZAW0 builds and
     CZAJL use HSO8. Widths at 800 / 2500 rpm: ANY1 1231 / 854 µs, GHAJ0 1181 / 950, VET1 1131 /
     1046, CZAW0 T4J1 1541 / 835, W4D2 1540 / 798, CZAJL DZA1 3544 / 1144 (with the multi-spark
     adder). The rule does not read the catalogue; the catalogue is compared afterwards.
   - Every channel agrees with [ignition-by-strategy.md](../ignition-by-strategy.md) for the 50 keys
     it gives one for. The SAW type is also confirmed from the code for GHAJ0 (0x5FFE-0x6007 sets
     the SAW flag when the type byte [0xCF36] is 4) and ANY1 (decode at 0x25E3-0x2613, [0xD712] = 4).
   - The two keys that file called UNKNOWN (dantob 91DA, 93DA) drive a SPOUT-type output on HSO5.
     They only run once a code is received on HSI7 (item 8).
   - **SPOUT duty is not the same in every family** (`ignition_pulse_by_speed`). It stays at 50 % at
     800 and 2500 rpm in the GUFB family, DC, LUX0, VP1, the LA3/T23B family, LA, LB2, T23A, aa,
     8SD, L2L, A1C, 0DDB and 87DA-93DA. It falls with speed in the HSO8 families (CBAZA, CBAZ0,
     AHACA, AHACB, GSALC, GSALI: 0.61-0.82 at idle, 0.20-0.37 at 2500 rpm, a high time of about
     1.2 or 3.0 ms) and in LHBL0/1/2, ELK1, BAN1, JOY0, SUB2, 300M, X1L, M0M2 and GURE on HSO5;
     C1A1 goes from 0.50 to 0.55. INFERENCE: those strategies time the SPOUT high time themselves, as
     a computer-controlled-dwell ignition module would need; which module each was built for is
     wiring (UNKNOWN).
3. **Injectors** (counts are per strategy key, from its reference image):
   - **Sequential**, one channel per cylinder, each set once per engine cycle: 22 keys. The 8-cylinder
     GUFB/DC family uses HSO 0-4 and 6-8, set in the order 0 3 7 2 4 1 8 6. The CBAZA, AHACA, AHACB,
     GSALC and CZAJL families and GSALI X2P use HSO 0-7 in the order 0 2 6 1 5 4 3 7. The 6-cylinder
     ones (CZAW0, CBAZ0 P5X0, GSALI, VET1) use HSO 0-5 in the order 0 3 1 4 2 5; GURE uses HSO 0, 1,
     2, 4, 6 and 7. GHAJ0 uses HSO 0-3 in the order 0 2 3 1.
     - INFERENCE: with HSO n feeding cylinder n+1, the HSO 0-7, 0-5 and 0-3 orders are the
       firing orders 1-3-7-2-6-5-4-8, 1-4-2-5-3-6 and 1-3-4-2.
     - The GUFB order is the 5.0 HO firing order 1-3-7-2-6-5-4-8 with HSO6, 0, 3, 7, 2, 4, 1, 8
       feeding cylinders 1, 3, 7, 2, 6, 5, 4, 8. FACT for A9L: the GUFB ledger's `inj1`-`inj8`
       (hso 6, 7, 0, 1, 4, 2, 3, 8, from InjTTab and the listing header, engine-sim-a9l.md §5.2)
       give exactly this. INFERENCE for the other GUFB-map keys.
   - **Bank fire**: 19 keys pulse HSO6 alone, or HSO6 and HSO7, once per revolution.
     - Two channels set together: ANY1, X1L, aa, ELK1 and BAN1.
     - Two channels alternating: M0M2, C1A1, SD8A (8SD) and 300M.
     - HSO6 alone: T23B, both LA3 keys, LA, LB2, the three T23A keys and both LHBL0 keys. LHBL0
       still has a second bank in its code: a ch7 bank descriptor beside the ch6 one, and a
       fire-pattern word (0x5555 on the bench, picked while RAM 0x0430 is 0) that skips every bank-1
       slot. HSO7 pulses only while cranking in the base run. FACT, boards catalogue
       `eec-iv/rom-demand.md` §2. The driver count for LHBL0 is therefore 2.
   - **Grouped**: 8 keys use two or three channels, each once per cycle at its own time, for 6 or 8
     cylinders. These are LHBL1, LHBL2, L2L, A1C, JOY0 and SUB2 (HSO6 and HSO7), and 91DA and 93DA
     (HSO 2, 6 and 7).
   - **Other patterns**: 87DA and 90DA set HSO2 once per revolution and HSO6/HSO7 once per cycle.
     0DDB sets HSO6 and HSO7 on every PIP.
   - **Cranking**: 20 keys fire every injector channel on every PIP while cranking; the rest keep
     their running pattern.
   - Injector drivers per key: 8 (15 keys), 6 (6), 4 (1), 3 (4), 2 (18), 1 (8). The count is the
     reference image's; GSALI (6) has a member image needing 8 (X2P), and the TSV names it.
4. **A second once-per-PIP output.** Besides the ignition pin, 19 keys send a narrow pulse
   (20-600 µs) on every PIP: on HSO9 in the CBAZ0 HUG2, CZAW0, CZAJL, AHACB, GURE and GSALI
   families, and on HSO4 in the LA3/T23B, LA, LB2, SD8A, L2L, 300M, A1C, JOY0 and SUB2 families.
   - Its width moves with engine speed, and with a 50 Hz square on HSI5 (`sq5`) on the AHACB keys
     (HSI5 is VSS by INFERENCE in the DUCE groups, edis-native README §2).
   - It is not the SAW: in the EDIS keys it is a separate pin.
   - What it drives is UNKNOWN (wiring). A tachometer or a module feedback line would fit
     (INFERENCE). ignition-by-strategy.md already noted the HSO4/HSO9 pulses as "other functions".
     A lead: A9L's channel table names HSO9 "KTS" (engine-sim-a9l.md §5.2), though A9L never
     drives it.
5. **Two output designs**, matching the two DCL designs in
   [dcl-by-strategy.md](../../06-diagnostics/dcl-research/dcl-by-strategy.md):
   - **The DUCE design** (12 keys: CBAZA, CBAZ0 ×2, AHACA ×2, AHACB ×2, GHAJ0, VET1, CZAW0 ×2,
     CZAJL). These are exactly the "9600 group".
     - The code writes DUCE duty-cycle output 0 (period and width words at 0x0940/0x0942), and the
       width moves with A/D channel 7 in all 12 keys and with channel 8 in 10 of them (also with
       a square on HSI5 in most; VSS by INFERENCE in these groups). INFERENCE: this is idle air (ISC), because HWREF names that pin
       "DCO0/HLOS ISC".
     - DCO3's width is only ever 0x0000 or 0xFFFF, an on/off output.
     - It writes 0x0961 several hundred times a second, the DUCE's "HLOS count" CPU-OK timer.
     - It writes the HLOS key, ISC, injector-width and control registers at 0x0962-0x096E. FACT:
       the two key bytes the code writes, 0xED at 0x0962 and 0xCB at 0x096E, are the key values in
       HWREF Table 17-2. That table, read from a poor scan, is the source of the register names.
     - 9 of the 12 also write the VFS port at 0x0963 with values that move with the inputs. GHAJ0,
       VET1 and CZAW0 T4J1 do not. INFERENCE: a variable-force solenoid, e.g. an automatic
       transmission's pressure control.
   - **The 092F design** (26 keys: the GUFB, DC, LUX0, VP1, GURE, GSALC, GSALI, ANY1/X1L/M0M2/C1A1,
     LHBL, ELK1, BAN1 and KID2 families, and 0DDB). The port routine writes the BIDI image to the BIDI port,
     shifts it right by two and writes it to the off-chip port: `ldb R3,Rn; shrb Rn,2;
     stb Rn,[R0+92f]` (A9L at 0x2601-0x2607).
     - So BIDI image bits 2-7 leave the module on 0x092F bits 0-5. The 8061 BIDI port itself has
       only bits 0 and 1 (FACT: Software Manual Table 5-7, as `periph.rs` models it).
     - The 87DA, 91DA and 93DA families fill 0x092F from other registers.
   - **Neither** (EEC-IV): the LA3/T23B, LA, LB2, T23A, SD8A and aa families use only LSO, BIDI 0-1
     and HSO.
6. **LSO.**
   - LSO7 has the fuel-pump pattern in 46 keys: on at key-on, off after a timeout with no PIP, on
     again with PIP. A9L's FP is on that bit (FACT, ledger). On other keys the role is INFERENCE.
     In T23A and aa LSO7 is on early in key-on, then off, then on through crank and run. In the
     patched GUFB build it is switched only in variant runs. 300M never switches it.
   - LSO6 toggles at 190-700 Hz with almost no high or low time in 40 keys. A9L's listing header
     names that bit "ACC/WD" (ledger, INFERENCE). INFERENCE: it retriggers the external watchdog or
     limp-home timer. It is not counted as a driver.
     - In C1A1, 91DA and 93DA (and ANY1) the line also changes its resting level between windows,
       and the change moves with the inputs. It may double as a level output (INFERENCE); it is
       not counted.
     - 91DA toggles LSO2 and LSO3 the same way as well.
   - In the DUCE design LSO6 is an ordinary level output instead, and the HLOS count register does
     that job.
   - A9L's PWM bits reappear on the same bits in the GUFB, DC, LUX0, VP1 and GURE keys: LSO3 at
     about 156 Hz (ISC in the A9L ledger) and LSO1 (DOL).
   - In ANY1, X1L, M0M2 and C1A1, HSO8 is a fixed-frequency PWM at about 160 Hz whose duty moves
     with the A/D inputs (INFERENCE: ISC); HSO2 is a second PWM there, role UNKNOWN (wiring).
   - HSO8 is also a fixed-frequency output, held in some windows, in ELK1, JOY0, SUB2, LHBL1, LHBL2
     and 93DA (160 Hz, period about 6250 µs), 8SD (200 Hz) and aa (320 Hz); GHAJ0's HSO6 runs at
     40 Hz in the mid and high windows. The rate is the same at key-on, crank and every speed where
     the pin pulses (in the base or a variant run), so it is time-based, not PIP-based.
7. **HSI.** HSI0 is PIP in every key: it is the line driven, and spark and fuel follow it.
   - The masks the code writes differ by family (the `hsi_mask_lines` column).
   - A9L tests HSI3 as a level (STI: `jnb B3,R0b` at 0x3BFB). Holding HSI3 low or pulsing it
     reaches hundreds of new code addresses in most keys (1368 in A9L): INFERENCE, self-test
     entered.
   - HSI2 (BP/MAP frequency) moves fuel or spark in the keys that enable it.
   - VET1 leaves HSI2 out of its mask, as [edis-native](../../05-hardware-io/edis-native/README.md)
     found.
8. **A start gate on HSI7 in dantob 91DA and 93DA** (FACT, traced and run; 4 images). The PIP
   handler (93DA 3DAC at 0x289A) returns at once while RC5 bit 6 is set. The code at 0x2EC8 sets
   that bit only when all five hold (93DA 3DAC values):
   - a received-code flag (RA0 bit 4) is clear;
   - the enable byte [Rf0+0x15] (0x01) is non-zero (`cmpb R0,[Rf0+15]; je` at 0x2ECB);
   - engine speed RAC is below [Rf0+0xE] (0x07D0);
   - the word [Ra2+0x2E] is below [Rf0+0xC] (0x0618) (0x2ED7-0x2EDF);
   - a time-since-start counter [Ra2+0x54] is past [Rf0+0x14] (0x5A).

   When any of the first four fails, the code takes the path at 0x2EF3, which also sets RA0 bit 4
   (`orb Ra0,10` at 0x2EF6), so from then on the gate stays open. A calibration with the enable byte
   at 0 never gates.

   The HSI7 handler (0x2FE7; 0x3133-0x3187 in 91DA) builds that flag:
   - It times the intervals between rising edges: a 0 bit is 775-864 timer counts ([Rf0+8],
     [Rf0+0xA]) and a 1 bit twice that.
   - It shifts the bits into an 11-bit word and compares the word with [Rf0+0x10] = 0x09B (a second
     value, 0x764, sets another flag).

   With that code sent on HSI7 (variant `train7=09b:11:820`), all four images fuel and fire. INFERENCE:
   a vehicle-security code receiver.
9. **A/D.**
   - 43 of the 52 keys convert channel 15 as well as channels from 0-12.
   - The channel sets differ by family (`ad_channels`):
     - GHAJ0, VET1, ANY1, X1L, M0M2 and C1A1 leave out channels 0 and 5. For the EDIS keys this
       agrees with edis-native.
     - T23B, LA3, LA and LB2 convert only 3, 4 and 7-12; T23A only 7-12.
     - DC and LUX0 leave out 4; VP1, the LHBL keys, ELK1, A1C, BAN1 and SUB2 leave out 4 and 6;
       GSALC and GSALI leave out 5; L2L, 300M, 87DA and 90DA leave out 4, 5 and 6; 8SD leaves out
       0, 4 and 5, JOY0 0, 4, 5 and 6, and 0DDB 1, 4, 5 and 6.
   - Channel 6 (A9L's MAF channel) is converted 870-1,100 times a second in 17 keys: the GUFB
     family, CBAZA, CBAZ0, CZAW0, CZAJL, GURE, GSALC, GSALI, ANY1, X1L, M0M2 and C1A1. Elsewhere it
     is converted at 40-150 a second or not at all.
   - Which outputs each channel moves is in the `ad_effects` column. Channel names follow A9L's
     layout (INFERENCE for other keys).
10. **Transmission.** A 50 Hz square on HSI5 (`sq5`) moves LSO or 092F bits in the LHBL0/1/2,
   BAN1, A1C, SUB2 and AHACA keys (A1C and AHACA AKC0 are E4OD automatics in the catalogue). It
   moves the DUCE VFS port in CZAJL and AHACA. INFERENCE: HSI5 is a speed input there and those are
   shift-solenoid and pressure-control outputs. The line is VSS by INFERENCE in the EDIS/DUCE groups
   (edis-native README §2); in A9L HSI5 is CID and VSS is HSI6 (GUFB ledger, FACT), so in the
   LHBL, BAN1, A1C and SUB2 families the line's role is UNKNOWN (wiring). The TSV column is
   `hsi5_hsi6_effects`. The run sees the outputs move; which output is which solenoid is UNKNOWN
   (wiring).
11. **Members.** 11 keys have a member image whose outputs differ from the reference: GUFB, GUF1,
   GUFA, CBAZA, AHACA, AHACB, GSALC, GSALI, LHBL2, BAN1 and 87DA.
   - Most differences are LSO or BIDI levels under the same stimuli.
   - Real hardware differences: GSALI X2P (8 cylinders, 8 injectors) against M2Y (6), and GSALC W1M
     (6) against E1X (8).
   - The KID2 copies: KID2/diff/KID2 drives HSO6 only, BAN1 drives HSO6 and HSO7; KID2/LHBL0 differs
     from LHBL2 ALT0 in injector mode. 87DA 7DBC sets its injectors in a different order from 7DAC.
     300M and E290 have the same injector pattern.
   - Details are in `images.tsv`.
12. **Driver demand** (section 4, and table 2 of hw-requirements.md), as each calibration stands:
   - 1 to 8 injector drivers and one ignition output.
   - 0 to 4 PWM or pulse outputs (HSO PWM, LSO/092F PWM, DUCE DCO0, the VFS port, the extra PIP
     pulse).
   - 1 to 12 on/off outputs. These counts depend on how far the stimuli took each image: A9L and
     8LD show 12 because their self-test run (`low3`) switched every 092F bit, while A9P and the
     patched A9L show 4 under the same stimuli. The spread inside a family is coverage, not
     hardware.
   - The DUCE design: 4-8 injectors, 1 ignition, 1-4 PWM, 3-8 on/off.
   - The GUFB family: 8, 1, 2 (LSO1, LSO3), and 4-12 on/off.
   - The fewest: 91DA with no PWM output; aa, 87DA and 90DA with one on/off output (LSO7).
   - HSO pins that run at a fixed frequency in some windows and are held in others count as PWM
     (item 6).
13. **EEC-V and P3M** (FACT for what ran; the rest is in section 5). In 5 s the foreground:
   - enters HSO commands from start-up loops (the set differs by group; `other_hso`);
   - writes the HSI mask (C1 in CDAN4/CDAN6/CQAB1, CB in RZASA/RZAU1, FB in NGIC9/NGICA, E1 in
     CCAQA, A1 in P3M);
   - selects 11-16 A/D channels;
   - writes all four I/O-expander output bytes in every banked group except CCAQA.

   Without interrupts the watchdog resets the images 7-108 times in 5 s (CCAQA none; counts in
   `runs/eecv/`), so this is a census of start-up code. Injectors, spark and every
   interrupt-driven output are not run.

## 2. Cross-checks against the corpus

**Agreements (FACT):**

- **ignition-by-strategy.md:** every SPOUT and SAW channel agrees for the 50 keys it gives a channel
  for. Its 2 UNKNOWNs (91DA, 93DA) are resolved below.
- **edis-native README §2:**
  - Injector channels and patterns agree for all five groups: ANY1 HSO6/7 set together once per
    revolution; ANTI 0-3; VET1 0-5; T4J1 0-5; DZA1 0-7.
  - ANY1, ANTI and VET1 do not convert A/D 0 or 5; T4J1 and DZA1 convert everything.
  - VET1 has no BP.
  - DZA1's SAW includes the 2048 µs multi-spark adder: 3544 µs at idle after the 1.2 tick factor.
- **dcl-by-strategy.md:**
  - The DUCE users are exactly its 9600 group, and the 092F users include its 19200 group.
  - A9L touches only 092F and 0930, plus the 0D00 console test word.
- **GUFB ledger `[signals]`:**
  - HSO 0-4/6-8 injectors and HSO5 SPOUT; the ledger's `inj1`-`inj8` give the set order 0 3 7 2 4 1
    8 6 as the 1-3-7-2-6-5-4-8 firing order (item 3).
  - LSO 0-7, including LSO3 PWM (ISC), LSO5 MIL, LSO7 pump and LSO6 fast toggles (ACC/WD).
  - HSI mask lines 0, 2, 6 and 7 (0xC5), plus line 1 in the run, and the STI level test.
  - A/D 0-12 (and 15).
  - The 0930 read and the 092F write.

**CONFLICTs and corrections:**

- **The GUFB ledger's AM1/AM2 conflict** (BIDI bits 3/4 against 092F bits 1/2). FACT: A9L writes the
  same image byte to both, shifted by two for 092F (0x2601-0x2607). FACT (Software Manual Table 5-7):
  BIDI has pins for bits 0 and 1 only. So AM1/AM2 reach the outside on 092F bits 1/2. INFERENCE,
  strong: bits 3/4 of the BIDI latch drive nothing. A9L's shift light, fan and high fan (image bits
  2, 5, 6) are likewise 092F bits 0, 3, 4.
Corrections (FACT from the runs, superseding an UNKNOWN catalogue cell; the TSV's `corrections`
column):

- **91DA and 93DA ignition.** The catalogue and ignition-by-strategy.md table D say "UNKNOWN: HSI0
  enabled but no PIP processing". Resolved: a SPOUT-type output on HSO5, gated by the HSI7 code
  (item 8).
- **GHAJ0 fuel metering.** The catalogue says UNKNOWN ("a MAF-shaped curve ... moved only 16 RAM
  bytes"). edis-native says MAF, from A/D 6 driving fuel and spark once HSI2 is fed. This survey's
  runs agree with edis-native: with HSI2 fed, A/D 6 low or high moves fuel and spark (`ad_effects`).

Conflicts (sources disagree; the TSV's `conflicts` column):

- **GHAJ0 ignition.** The catalogue marks it CONFLICT: EDIS-4 SAW on HSO8 against "single coil per
  cylinder". The runs show a narrow pulse per PIP on HSO8 whose width falls with speed, and the code
  selects SAW from the type byte (item 2). That supports the EDIS side.
- **X1L fuel metering.** The catalogue marks it CONFLICT: "Alpha-N Strategy" [OE-X1L] against a
  MAF-shaped curve. The runs: A/D 6 is converted about 1,070 times a second, the rate of the MAF keys
  (item 9), and A/D 6 low or high moves fuel, HSO2 and spark. INFERENCE: X1L meters air with a MAF
  on A/D 6.
- **GUFB AM1/AM2** (below) and the three **T23A** keys' cylinder count (below).
- **SPOUT duty against ignition-by-strategy.md §C.** That file says the SPOUT width "scales with the
  period". The runs show it does in the 50 % families only; in the families listed in item 2 the
  duty falls with speed.
- **T23A (PE) cylinders.** The catalogue gives 4 (by displacement, INFERENCE) against 8 (from a code
  constant, INFERENCE), and the ROM does not settle it alone.
  - FACT (`rpmscan`): PE's engine-speed word is 0x017D7840 / PIP period in timer counts. That equals
    rpm × PIPs per revolution: 2.0 per rpm at 2 PIPs/rev.
  - Its single injector channel fires on every second PIP.
  - This survey ran it at 2 PIPs/rev (4 cylinders); every output scales consistently.
  - A headless sweep of PC1 at 2, 3, 4, 5 and 6 PIPs/rev (up to 450 PIPs a second at the top of the
    drive) found no fuel or spark cut, so a rev limiter does not settle it.
  - INFERENCE favouring 4: the code fires the single injector channel on every 2nd PIP, and keeps
    that cadence when driven at 4 PIPs/rev (the 4-PIP sweep run). Every 4-cylinder key (the LA3
    family, LA, LB2, M0M2, C1A1, 8SD) fires its bank channel on every 2nd PIP, one injection per
    revolution at 2 PIPs/rev. Every 8-cylinder bank-fire key fires on every 4th PIP (LHBL0, BAN1,
    ELK1, 300M) or every 8th (A1C, L2L, JOY0, LHBL1/2). FACT for the cadences (runs).
  - PC1's code computes the speed word as R70 = 0x017D7840 / R4C (0x3D23-0x3D2E). The nearby
    compare `cmpw R70,0x708` is 900 rpm at 4 cylinders or 450 rpm at 8, so it does not decide.
  - Still open in the strict sense. It would be settled by tracing a calibration speed threshold
    against that word's scale, e.g. a crank-to-run speed or a table axis in rpm.
- **LA and L2L cylinders** (catalogue UNKNOWN; the TSV cells now carry these INFERENCE values).
  The `rpmscan` scale alone does not settle a cylinder count: known engines sit on different
  scales (A9L, M0M2, X1L, A1C, C3P1 4.0 counts per rpm at their PIP rates; aa 2.0; 8SD and LA3_MAF
  3.2).
  - **LA: 4.** INFERENCE from the LA3 family match: the same 12 MHz tick, the same speed-word scale at
    2 PIPs/rev, and HSO6 alone on every 2nd PIP, the 4-cylinder cadence above.
  - **L2L: 8.** INFERENCE from the PIP-counted injector cycle: its two channels each fire once per 8
    PIPs, the A1C pattern, which is once per cycle of an 8-cylinder engine at 4 PIPs/rev.
- **HSI5 and HSI6 roles.** A9L has CID on HSI5 and VSS on HSI6 (GUFB ledger, FACT). edis-native puts
  VSS on HSI5 and CID on HSI6 in the EDIS/DUCE groups (INFERENCE there). This survey names neither
  line by role outside those groups; the TSV's `hsi5_hsi6_effects` column gives what each moves.
  GHAJ0's `sq6: spark` is on the line edis-native calls CID.
- **LHBL0 injector channels against the boards catalogue.** The runs see HSO6 alone (and HSO7
  while cranking); the boards catalogue finds a ch7 bank descriptor and the fire pattern that skips
  it (item 3). The driver count uses the code: 2.
- **ignition-by-strategy.md's narrow HSO4/HSO9 pulses.** It called them "other functions". They are
  a second once-per-PIP output in 19 keys, needing a driver of their own (item 4).

## 3. Method

### 3.1 Images

- `tools/gen_list.py` lists every member of every ledger: key, image, PIPs per revolution, tick
  factor, and the stimulus added to every run.
- PIPs per revolution is cylinders / 2:
  - from the run-time PIPsC index in `05-hardware-io/edis-research/cyl.tsv` where there is one;
  - otherwise from the catalogue's cylinder cell;
  - for LA and the PE MAF images, from the family match (section 2).
- HUG2, W4D2 and DZA1 are 2.0 µs-tick builds (catalogue). Their PIP period is lengthened by the tick
  factor, 1.2, so the strategy sees the intended speed: the emulator's timer counts every 2.4 µs,
  and the strategy reads each count as 2.0 µs. Every time they report is divided by 1.2.

### 3.2 Drive and stimuli (`tools/src/main.rs`)

- **One 11 s drive per run:**
  - key on with no PIP, 0-3 s;
  - crank at 200 rpm, 3-4 s;
  - 800 rpm, 4-7 s;
  - 2500 rpm, 7-9 s;
  - 4500 rpm, 9-11 s.
- **Measurement windows:** key-on early 0.2-1.0 s, key-on late 2.4-3.0 s, crank 3.4-4.0 s, idle
  5.5-7.0 s, mid 8.0-9.0 s, high 10-11 s.
- **Base inputs:**
  - PIP on HSI0 (50 % duty);
  - a 159 Hz square on HSI2 (the BP frequency A9L accepts; a 2.0 µs build gets 159/1.2);
  - other HSI lines high;
  - every A/D channel at 0x200.
- **The 46 variants** (47 runs with the base run):
  - `sqL` (50 Hz on line L) for L = 1 and 3-7, and `lowL` (line L held low) for L = 1-7;
  - `nobp`;
  - `adC=040` and `adC=3c0` for C = 0-15.
- **Tools for the hand traces:** `cidL` (a cam signal), `p930=HEX` (the 0x0930 input port) and
  `trainL=CODE:BITS:TICKS` (a pulse-interval code).

### 3.3 Recorded per run

Decoding each instruction before it executes gives, for each run:

- the HSO command bytes written to the CAM, with their PCs;
- the HSO pin edges;
- LSO and BIDI writes (PC, value, time);
- A/D channels started;
- HSI masks written;
- reads of the HSI sample register 0x0B, and the bits a `jb` on it tests;
- every data access to 0x0100-0x1FFF. For 0x0900-0x0FFF it also keeps the PCs and the values
  written.

Variant runs also report the code addresses they reach that the base run does not, and the reverse.

### 3.4 Classification rules (`tools/classify.py`, `tools/report.py`)

**HSO pin.**
- Rates are taken in the idle and mid windows; 4500 rpm can hit a limiter and is reported apart.
- Engine-synchronous, when sets per PIP sit at 1, 2, 1/cylinders or 1/(PIPs per rev) at idle,
  without a fixed per-second rate:
  - one per PIP with idle duty ≥ 0.45 is "SPOUT-type";
  - one per PIP narrower than 2 ms is "narrow";
  - SAW: in an image with no SPOUT-type pin, the widest high pulse that comes once per PIP, if it
    is under 4 ms at idle (DZA1's multi-spark SAW is 3.5 ms). This uses the run only; the
    catalogue's SAW channel is compared afterwards;
  - once per cycle or once per revolution, 0.5-150 ms wide, is an injector.
- Fixed frequency, when sets per second stay within 20 % at idle, mid and high: a PWM, with its
  frequency and duty.
- Also fixed frequency: a pin that pulses in some base-run windows and is held in others, at 10 or
  more sets a second, steady within 20 % in every window where it pulses, with that rate seen (in
  the base or a variant run) in at least two window classes with different PIP rates (key-on,
  crank, idle, mid, high).

**Injector order.** The order in which the channels are first set in the idle window, written from
the lowest channel.

**Port bits.**
- More than 10 toggles a second in a running window is a PWM.
- An LSO bit above 150 Hz in every running window, with a high fraction under 0.05 or over 0.95
  in at least two of them, is fast toggling (watchdog-type). Two windows, not three, because a line
  whose resting level changes inside a window shows a middling high fraction there.
- Otherwise the level in each window is reported. A bit "switched in another run" is one the code set
  to both levels in some variant.

**Sensitivity.** A variant "moves" an output when one of these changes between it and the base run:
- injector width by more than 5 %;
- ignition-pulse phase by more than 0.01 PIP, or its width by more than 3 %;
- a PWM duty by more than 0.05;
- a port bit's high fraction by more than 0.25;
- a value written in 0x0900-0x0FFF.

**HSI line reacts.** Its variant reaches 5 or more new code addresses, or moves an output.

### 3.5 Static census (`tools/src/bin/hwstatic.rs`)

Over the emulator's code walk (`identity::code_map`), it lists:

- every instruction that writes LSO, BIDI, the A/D command, the HSI mask, the HSO command and 0x092F;
- every instruction that reads 0x0930, 0x0B and 0x0D;
- the immediates loaded into those SFRs;
- the `jb` tests on the HSI sample register.

`report.py` uses it to find the shift-by-two 092F routine.

### 3.6 Traced by hand

- **91DA and 93DA.**
  - `peek` (`chg=`) followed the gate variables: 0x03D2 is a saturating start-up timer from the
    table-driven timer routine at 0x57CD, and 0x03AC counts seconds.
  - `eec-dis` listings of 0x2EC8, 0x289A and 0x2FE7 gave the gate and the code receiver.
  - The code value 0x09B is the same in all four images: [Rf0+0x10] with Rf0 = 0x8E00 (93DA) or
    0x8790 (91DA).
- **The 092F shift.** `eec-dis` at every static 0x092F writer: 16 strategies, plus the GUFB, DC, VP1
  and KID2 families, share the routine; 87DA, 91DA and 93DA do not.
- **DUCE register rows.** Read from HWREF Table 17-2 (`pdftotext` of the hardware reference). FACT:
  the HLOS key values written agree with the table's. INFERENCE: the names of the other rows, given
  the scan quality.

### 3.7 8065 (`tools/src/bin/hwscan65.rs`)

- A 5 s foreground run with the expander echo responder (as `eec-run --lsi-echo`) and a PIP square.
- State is compared before and after every instruction: LSO, BIDI, expander bytes, HSI mask, HSO CAM
  entries, HSO pins and A/D channel.
- The 0x0900-0x0FFF use is cited from dcl-by-strategy.md §4 and eec-v.md §3.5.

## 4. Driver demand rule

INFERENCE throughout: one driver per output the code switches. The outputs themselves are FACT.

- **Injector drivers:** the injector channels.
- **Ignition outputs:** the SPOUT or SAW pin. The narrow once-per-PIP pin of item 4 is listed in
  brackets and counted under PWM/pulse.
- **PWM/pulse outputs:**
  - HSO fixed-frequency pins (including those held in some windows), PIP-synchronous or irregular
    pins;
  - LSO, BIDI 0-1 and 092F bits with PWM;
  - DUCE DCOs with a width other than 0 and 0xFFFF;
  - the VFS port when its value moves with the inputs.
- **On/off outputs:**
  - LSO, BIDI 0-1 and 092F bits the code switches in any run;
  - HSO pins only held, or pulsing without a steady rate in some windows only;
  - DCOs at 0 or 0xFFFF that move.
- **Not counted:** the fast-toggle (watchdog-type) lines; constant bits; BIDI latch bits 2-7 in the
  DUCE design.
- **Per strategy** the counts are the reference image's. Where a member image needs more injector or
  ignition drivers, the TSV cell names it (GSALI: X2P needs 8). LHBL0 counts 2 injector drivers
  from the code (item 3).
- **Caveat:** an output the strategy uses only under conditions none of the 47 runs reached (for
  example A9L's canister purge on BIDI1) is not counted. The counts are a lower bound for each
  calibration.

## 5. Open

**Decided by the ROM, but not run or traced.** The owner's rule says these are not UNKNOWN in
substance: the code decides them, and this survey did not get them out of it.

- **P3M and all 8 EEC-V groups:** injectors, spark, PWM outputs, HSI decoding and DCL. These need
  8065 interrupts, timers and HSO CAM in the emulator (eec-v.md phase V2), or static tracing of each
  group's HSO command tables (for P3M: what R28, R79 and R82 hold). The table's interrupt-driven
  columns are labelled ROM-NOT-EXTRACTED, not UNKNOWN: the code decides them.
  - What a static pass of P3M found (FACT, `eec-dis` linear listing of bank 8): the HSO command
    register 0x0D is written at 0x20E1, 0x21C1, 0x4046, 0x4195, 0x42A2, 0x42BB, 0x59BC, 0x5A30 and
    0xA301, each after a write of the HSO time register 0x0E.
  - Four of those load immediates: 0x96 at 0x21C1, 0x4195 and 0x42BB, and 0x97 at 0xA301
    (channels 6 and 7 with the set bit, if the 8065 keeps the 8061 command layout: INFERENCE). The
    other five take the command from RAM: R28 at 0x20E1, R79 at 0x4046 and 0x59BC, R82 at 0x42A2 and
    0x5A30. The channel set is only known once those are traced.
  - `identity::code_map` and `hwstatic` walk 8061 code only, so the static census does not cover
    P3M.
- **T23A cylinders** (section 2; INFERENCE favours 4).
- **P3M cylinders.** Not extracted; INFERENCE 8 from the vehicle ("Thunderbird 5.0").

**Outside the ROM** (UNKNOWN, with what would settle each):

- What each pin drives: the role of every non-A9L LSO, BIDI, 092F, DUCE and HSO output, the narrow
  HSO4/HSO9 PIP pulse, and the VFS port. Settled by a wiring diagram or pinout for each vehicle
  (EVTM), or by probing a module's connector against its board.
- Which connector pin each HSO, LSO, HSI or A/D line reaches, and which driver part sits behind it.
  Settled by board photographs or a module teardown per hardware code.
- Whether a given module has the DUCE or the 0x092F port chip fitted, and that chip's part number.
  The code shows which one each strategy expects (item 5); a box with another one is UNKNOWN.
  Settled by the box's part list or board photographs.

## 6. Reproduce

```sh
# from the repo root; CARGO_TARGET_DIR outside the tree
cd research/09-calibrations/hw-requirements/tools && cargo build --release && cd -
python3 research/09-calibrations/hw-requirements/tools/gen_list.py > list.tsv
$T/hwscan run list.tsv research/09-calibrations out 15      # 47 runs per image
$T/hwstatic list.tsv research/09-calibrations > static.txt
$T/hwscan65 research/09-calibrations CDAN4/roms/BBS4.BIN 5   # each 8065 image
python3 research/09-calibrations/hw-requirements/tools/classify.py out static.txt list.tsv cls.json
python3 research/09-calibrations/hw-requirements/tools/report.py cls.json <eecv dir> research/09-calibrations/hw-requirements
```

`$T` is `$CARGO_TARGET_DIR/release`. A run of one image with chosen variants:
`hwscan one <image> <pips/rev> <tick> [variant ...|full]`. The full matrix took about 100 minutes on
16 cores.
