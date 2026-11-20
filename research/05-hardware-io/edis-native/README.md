# Native EDIS strategies: what the engine plant needs from them (EDIS plan phase E4)

**Status:** survey of 2026-11-21 from main `5287289`, static reading of walked listings plus
headless emulator runs. Labels as in the rest of the corpus: FACT, INFERENCE, UNKNOWN, CONFLICT.
The question: what must a native EDIS strategy's ledger give so that it can declare the
`engine` capability ([ledger-format.md](../../../emulator/docs/plans/ledger-format.md) §4.16 and
§6.1)? The proposed format change is in
[ignition-edis.md, "Proposal for E4"](../../../emulator/docs/plans/ignition-edis.md#proposal-for-e4-ignition-in-the-ledger-for-native-edis-strategies).

| Group | Representative image | Notes |
|---|---|---|
| ANY1 (8 members), EDIS-6 | `eecanalyzer/ANY1/ANY1.bin` | [ANY1.md](./ANY1.md) |
| GHAJ0/ANTI, EDIS-4 | `eecanalyzer/GHAJ0/ANTI.bin` | [GHAJ0-ANTI.md](./GHAJ0-ANTI.md) |
| VET1, EDIS-6 | `eecanalyzer/VET1/VET1.BIN` | [VET1.md](./VET1.md) |
| CZAW0 T4J1 and W4D2, EDIS-6 | `eecanalyzer/CZAW0/T4J1.BIN` (W4D2 where it differs) | [CZAW0.md](./CZAW0.md) |
| CZAJL/DZA1, EDIS-8 with multi-spark | `eecanalyzer/CZAJL/DZA1.bin` | [CZAJL-DZA1.md](./CZAJL-DZA1.md) |

## 1. Answers

1. **Three kinds of ignition selection, not two** (FACT, listings and poke runs):

   | Kind | Strategies | Byte | SAW when |
   |---|---|---|---|
   | Switch, "non-zero" | GUFB (A9L) | Hphidres 0x9449 | byte ≠ 0 |
   | Ignition-type byte, "≥ 4" | ANY1 0xD712, ANTI 0xCF36, VET1 0xC9FE (all = 4) | `[Rfe+2]` or `[Rf6+2]` | byte ≥ 4 (unsigned). 0 gives a 50 % duty output on the same pin; 1-3 give a second TFI-like output of other duty |
   | None: SAW in code | CZAW0 (T4J1, W4D2), CZAJL (DZA1) | none | always |

   The type byte is the one the corpus scan already called "Ign type"; that it is a "≥ 4"
   predicate is new (FACT: 0x00-0x03 give no SAW, 0x04, 0x05 and 0xFF all give it). The
   emulator's rule today (non-zero selects EDIS) gives the wrong answer for types 1-3. The TFI
   members of the same code families (C1A1 type 2, GSALI type 3, X1L type 1,
   `../../09-calibrations/ignition-by-strategy.md` table B) would read as EDIS under it.
2. **What proves SAW unconditional on CZAW0 and CZAJL** (FACT): the HSO pointer is loaded with
   the ch8 SAW table before every call of the spark routine, with no test in between; the routine
   tests only RAM state (cranking, fixed-spark, floor, high-RPM bits) and ROM thresholds, clamps
   and the multi-spark flag; no TFI branch exists next to it, unlike the three type-byte groups.
3. **PIPs per cycle:** every group has a PIPsC byte, read by the launch table and the RPM
   constants (FACT): ANY1 0xD71F = 6, ANTI 0xCF4A = 4, VET1 0xCA12 = 6, CZAW0 0xE6F6 = 6,
   DZA1 0xE560 = 8. `pips_per_cycle` needs no change.
4. **SAW encoding is the same everywhere** (FACT): 1540 − 25.6 µs per degree from a
   quarter-degree spark word, clamps 68-1796 µs (or a 260 µs floor in one mode), a fixed
   1284 µs (10°) mode, and a +2048 µs multi-spark adder under a flag and an RPM window on
   RPM × 4. HSO 5 on ANY1, HSO 8 on the others.
5. **Cranking** (FACT, runs at 200 rpm): every native strategy sends a 1284 µs SAW (10°) while
   cranking. DZA1, whose multi-spark flag is set, sends the bare 2048 µs enable code instead.
   A9L sends no SAW while cranking (`../edis.md` §3), so E3's "cranks on LOS" is A9L's
   behaviour, not theirs.
6. **Air metering: MAF on all five** (FACT): A/D 6, through A9L's Vmaf = MAF × 0x2800 / VCAL
   code, into a word curve with X falling from 0xFFFF. ANTI is MAF too: fuel and spark follow ad6.
7. **Thermistor:** one byte curve for ECT and ACT in each, with A9L's exact bytes (FACT).
8. **Injector dead time:** a byte curve against Vbat × 16, its Y scaled by 0x0D06 (2.4 µs builds)
   or 0x0FA0 (2.0 µs builds), i.e. 31.25 µs per count in both (FACT for the arithmetic;
   INFERENCE that it is the dead time, from A9L's identical injector offset).
9. **ANTI's missing input is HSI2** (FACT, runs): without edges there it sends no injector
   pulses (the "spark stuck at 19°" bench state). With 100 or 159 Hz it fuels on HSO 0-3 and its
   spark follows MAF. INFERENCE: HSI2 is the BP sensor.
10. **2.0 µs tick:** W4D2 and DZA1 need it (FACT). Today they run 1.2 × fast in the emulator, so
    no E4 proof on them is valid until the machine takes the tick from the profile.

## 2. Summary table

| | ANY1 | ANTI | VET1 | T4J1 / W4D2 | DZA1 |
|---|---|---|---|---|---|
| Cylinders, PIPs/rev | 6, 3 | 4, 2 | 6, 3 | 6, 3 | 8, 4 |
| PIPsC | 0xD71F | 0xCF4A | 0xCA12 | 0xE6F6 | 0xE560 |
| Selector | 0xD712 ≥ 4 | 0xCF36 ≥ 4 | 0xC9FE ≥ 4 | none | none |
| SAW | hso:5 | hso:8 | hso:8 | hso:8 | hso:8 |
| Timer tick | 2.4 µs | 2.4 µs | 2.4 µs | 2.4 / **2.0** µs | **2.0** µs |
| Multi-spark flag | 0xCE96 = 0 | 0xD324 = 0 | 0xCF7E = 0 | 0xEA50 = 0 | 0xE886 = 1 |
| Spark word (RAM) | 0x0358 | 0x0338 | 0x033C | 0x0654 | 0x0568 |
| RPM × 4 (RAM) | Ra6 | Ra4 | Ra4 | Raa | Raa |
| `maf.curve` | 0xC02A | 0xC020 | 0xBE22 | 0xD9A6 | 0xD814 |
| `thermistor.curve` | 0xC2D8 | 0xC1B0 | 0xC0E0 | 0xDBA6 | 0xD9FC |
| `injectors.dead_time` | 0xCB78 | 0xCD6C | 0xC892 | 0xE548 | 0xE3B4 |
| Injectors | hso 6, 7: bank fire, 2 for 6 cylinders | hso 0-3 | hso 0-5 | hso 0-5 | hso 0-7 |
| `idm` | hsi:7 | hsi:7 | hsi:7 | hsi:7 | hsi:7 |
| `bp` | hsi:2 | hsi:2 (needed to fuel) | **none** | hsi:2 | hsi:2 |
| `vss` | hsi:5 | hsi:5 | hsi:5 | hsi:5 | hsi:5 |
| `cid` | hsi:6, off | hsi:6 | hsi:6 | hsi:6 | hsi:6 |
| A/D not converted | 0, 5 | 0, 5 | 0, 5 | none | none |
| `isc`, `evr`, `am1`, `am2` | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN | UNKNOWN |

Labels per cell are in the strategy notes. In short: selector, PIPsC, SAW channel and encoding,
tick, the three curves and their inputs are FACT. `idm`, `bp`, `vss` and `cid` are INFERENCE from
handler shapes against A9L (the PIP line is FACT). Injector channels and their order are FACT;
which cylinder each feeds is INFERENCE.

## 3. What §6.1's `engine` row asks for that these strategies cannot give as written

| Requirement | Who cannot give it | Why |
|---|---|---|
| `[plant.ignition] selector` naming a byte | CZAW0, CZAJL | no such byte (FACT) |
| the selector meaning "non-zero" | ANY1, ANTI, VET1 | their byte means "≥ 4" (FACT) |
| signal `spout` | all five | the output is a SAW (GUFB's alias form works, but names a TFI output these never drive) |
| all twelve A/D signals, and `tar_counts` | ANY1, ANTI, VET1 | ad0 (TAR) and ad5 (EGO2) not converted (FACT) |
| signal `bp` (engine and bench) | VET1 | BP input disabled (FACT) |
| signals `isc`, `evr`, `am1`, `am2` | all five | not traced (UNKNOWN); no LSO/BIDI activity matches A9L's |
| one injector per signal, one pulse per cycle | ANY1 | bank fire, two channels each feeding three cylinders, once per revolution (FACT) |
| a 2.4 µs machine | W4D2, DZA1 | 2.0 µs builds (FACT); `hso_tick_us` reserved, not accepted |
| `bench` and `dashboard` | all five | their RAM roles and the KOEO bench model were not traced here, except RPM and spark |

## 4. Corrections to earlier notes

- **CONFLICT, ANY1 multi-spark flag address.** `../edis.md` §4 and
  `../../09-calibrations/ignition-by-strategy.md` give 0xD476. The code at 0x590B reads
  `[Rf8+0x2A]` with Rf8 = 0xCE6C at that instruction (FACT, watched), so the flag is **0xCE96**.
  Both bytes are 0 in all eight images, so "never added" stands.
- **ANTI's input.** The UNKNOWN "which input ANTI needs" is answered: edges on HSI2 (§1.9).
- **Thresholds in RPM.** The multi-spark RPM words compare against RPM × 4 (FACT: Raa = 7992 at
  2000 rpm on T4J1). CZAW0's 4000/4800 are 1000/1200 rpm; DZA1's 5000/5200 are 1250/1300 rpm.

## 5. Method

- Walked listings (`tools/lst1.rs`) for one image per group, read around the decode, SAW, HSI
  dispatch and mask code. Base registers from a 0.5 s run.
- `tools/probe.rs` runs an image headless with a PIP square wave (no GUI), optionally with
  pokes, A/D values and HSI frequencies. It reports HSO activity, the A/D channels converted,
  LSO/BIDI toggles and the injector order. `vary=CH:A:B` with `fn=` hooks on the Ford lookup
  loop lists the function tables whose input moves with one A/D channel; that tied the
  thermistor curve to ad8/ad9 and the dead-time curve to ad2.
- `tools/fdump.rs` prints the curves' pairs from the ROM.
- Emulator runs use the 2.4 µs tick for every image; DZA1 and W4D2 values are converted where
  given.
