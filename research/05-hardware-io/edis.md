# EDIS (Electronic Distributorless Ignition System): module behaviour and the EEC-IV side

**Status:** research pass 2026-11-19. Claims are labelled FACT (with the source or code address),
INFERENCE (with the reasoning) or UNKNOWN. Sources are saved in
[`../10-sources/edis/`](../10-sources/edis/); the full reports, data and scan tools behind this
note are in [`edis-research/`](./edis-research/).

EDIS matters for this project for two reasons:

- Most European EEC-IV engines use it: Fiesta, Escort and Orion 1.6i, the Mondeo V6 and the Scorpio Cosworth 24V. That is FACT for the vehicles named in [MSX] and Wikipedia.
- The EMA-100 target (1GAA/1GAB/BABY) is EDIS-6. That is FACT for BOA conversions; see [`../09-calibrations/1GAA/technical-notes.md`](../09-calibrations/1GAA/technical-notes.md).

A9L, the strategy the emulator was built on, uses TFI, but it carries a dormant EDIS path (§7).

## Sources (higher rank wins a conflict)

| Key | Source | Rank |
|---|---|---|
| P874 | Ford US 4,922,874 (DeBiasi and Boyer, filed 1989). Defines PIP, SAW, the formula, the accumulator and the decode. `10-sources/edis/US4922874-edis-saw-patent.txt` | A1 |
| P676 | Ford US 5,014,676 (filed 1989). Pin list for the "high data rate DIS" module, the PIP definition, the SAW read point and repetitive spark. `10-sources/edis/US5014676-hdr-dis-module-patent.txt` | A1 |
| A9L | A9L disassembly `emulator/testdata/A9L_lst.txt`; real strategy code with an EDIS ("HIDRES") branch | A1 |
| GUFB | GUFB strategy book (`10-sources/pdfs/GUFB-strategy-book.txt`), "HIGH DATA RATE ELECTRONIC SPARK (HIDRES) SYSTEM", lines 23696-23895. It describes a "HESC module", INFERENCE: an early form of production EDIS (same wheel, 10° default, PIP and SAW transfer function) | A2 |
| BG, MM | Bowling and Grippo's EDIS-8 bench tests; MegaManual MS2 EDIS page | B |
| DAI | dainst / Perry EDIS page; it paraphrases P874 | B |
| ASL, MSX, VSP | Autosport Labs wiki; MS-Extra / MSnS EDIS pages; a Motor Age article | B |
| EECT | eectuning.org forum: an A9L-family EDIS conversion with measured SAW widths | C |

## 1. Crank wheel and sensor

- **FACT [P874]:** a 36-1 wheel. A tooth every 10°, with one missing.
- **FACT [P874]:** with cylinder 1 at the angle below, the sensor faces the missing tooth. [DAI], [ASL], [MM] and [VSP] agree.

  | Module | Missing tooth at |
  |---|---|
  | EDIS-4 | 90° BTDC |
  | EDIS-6 | 60° BTDC |
  | EDIS-8 | 50° BTDC |

- **FACT [P874]:** teeth are numbered down to each TDC (tooth k is 10k° BTDC).
- **FACT [BG/MM]:** a tooth is detected at the VR signal's negative-going zero crossing.
- **INFERENCE:** on EDIS-6 and EDIS-8 the gap falls inside the advance decode range: 50-57.5° on EDIS-6 and 40-50° on EDIS-8. The module must synthesise that marker, and how it does so is UNKNOWN (scope item 11). On EDIS-4 the gap (tooth 9) is outside the decode range.

## 2. PIP to the EEC

- **FACT [P676]:** "Synthesized PIP signal of 50% duty cycle with rising edge at 10 degrees BTDC of each cylinder."
  - [P874] and [GUFB] agree. [GUFB] gives the falling edge at 100° BTDC.
- **One PIP per cylinder event, so N_cyl/2 per crank revolution:**

  | Module | PIPs per rev |
  |---|---|
  | EDIS-4 | 2 |
  | EDIS-6 | 3 |
  | EDIS-8 | 4 |

  - **FACT [P676]**, "each cylinder".
  - **FACT [BG]:** "four complete cycles ... for an EDIS-8 ... EDIS-6 will yield three ... EDIS-4 gives two".
  - **FACT [A9L]:** the degrees-per-PIP table at 0x2A32-0x2A36 (180°, 120° and 90°) is indexed by PIPsC (0x9E61).
  - **FACT [XDF]:** DEGPIP 0x9AAA "90 = 8 cylinder, 120 = 6 cylinder, 180 = 4 cylinder".
- **Correction.** Earlier notes said "EDIS synthesizes a PIP ... 2 pulses per revolution". That is right only for EDIS-4. The error traces to Cloud eectch98 line 5505, which contradicts itself in the next sentence. The notes are corrected in [technical-notes.md §4.2](./technical-notes.md), [signal-characteristics.md](./signal-characteristics.md) and [`../01-eec-iv-system/technical-notes.md`](../01-eec-iv-system/technical-notes.md).
- **FACT [EECT]:** EDIS PIP has no signature pulse. INFERENCE: sequential EDIS strategies need a CID (cam) input to find cylinder 1. A9L has Hpcid 0x9E66 and Hp_cidsel 0x9E67 for this.
- **CONFLICT: which crank angle the PIP edge marks.**

  | Source | Claim |
  |---|---|
  | Ford [P676], [P874], [GUFB] | Rising edge at 10° BTDC, 50% duty |
  | [BG]/[MM] | The falling edge marks a coil firing, with a dwell-dependent width |
  | [DAI] | PIP is emitted at TDC |

  Ranking favours Ford. INFERENCE: [BG]/[MM] describe the signal after an inverting input stage. Still UNKNOWN until scope item 1 is done.

## 3. SAW (Spark Angle Word)

### 3.1 Transfer function

- **FACT [P874]:** SAW_µs = 1536 − 25.6 × advance°. That gives 256 µs per 10° and a 4 µs resolution (0.156°). The valid range is 64-1792 µs, i.e. 57.5° BTDC to 10° ATDC.
- **FACT [A9L] 0x2AEA-0x2B1E and [GUFB] text:** the EEC computes **1540** − 25.6 × advance and clips to **68-1796 µs**. The constant 0x604 = 1540 appears in all 15 SAW-capable strategy groups in the public set (§8).
  - INFERENCE: the extra 4 µs (one module clock) allows for the module's counter truncation or the input delay.
- **FACT [A9L] 0x2B26:** the µs value is converted to HSO ticks with `ml2w ×0x6AAB` (2.4 µs ticks). Builds with a 2.0 µs tick use `×0x8000` instead (W4D2, DZA1).
- **Field check, FACT [EECT]:** 900.9 µs at about 20° and 563 µs at 36.5° on an A9L-family EEC with the EDIS flag set. Both fit the formula within a few degrees.

### 3.2 How the module decodes it (FACT [P874]; algorithm INFERENCE checked against the endpoints)

The SAW gates a 250 kHz (4 µs) clock into a counter that is read and cleared once per cylinder event. Decoded:

- count = floor(width / 4 µs)
- whole tens = count >> 6
- fraction = (count & 63) / 64
- target marker = 6 − whole tens
- fire at that marker plus fraction × the last tooth period

Checks against the endpoints:

| Width | Count | Result |
|---|---|---|
| 1536 µs | 384 | TDC |
| 64 µs | 16 | 57.5° BTDC |
| 1792 µs | 448 | 10° ATDC |

Under acceleration the fraction is timed with the previous tooth period, so a small timing error is expected.

### 3.3 When it is sent and when it is read

- **FACT [P874], [P676]:** the module reads the accumulator in a window of about 10 µs at about **10° ATDC**. The value read is used for the next firing. A SAW that spans the read point is split (INFERENCE: it then gives the wrong advance).
- **FACT [A9L] 0x2B34-0x2B3D, [GUFB]:** the EEC starts the SAW **30° after the PIP rising edge** (20° ATDC). It is timed as a fraction of the PIP period: 1/6, 1/4 or 1/3 for 4, 6 or 8 cylinders, table at 0x2A38. The same table exists in every SAW strategy in the public set (§8).
- **FACT [A9L], arithmetic and emulator run (2026-11-19):** A9L's SAW never spans the 10° ATDC read point. It starts at 20° ATDC and is at most 1796 µs long, so at 6000 RPM it ends by about 85° ATDC; the next read point is 100° ATDC on EDIS-8 (130° on EDIS-6, 190° on EDIS-4). Each SAW is therefore read whole.
- **FACT [A9L], emulator run:** A9L stores the SAW width in ticks in Spout_low_time (0x248) at 2b30, and Add_SpoutLo ends the pulse from it. (`engine-sim-a9l.md` §5.5 had this address as 0x348; corrected there.)
- **INFERENCE:** latency from the PIP that started the calculation to the spark it controls is about two cylinder events.
- **UNKNOWN:** a low-RPM branch in ANY1 and VET1 starts the SAW just after the PIP falling edge instead. It is not traced. [BG]/[MM] say SAW should start "a short period after the falling edge of the PIP".

### 3.4 Missing or invalid SAW (LOS)

- **FACT, all sources:** limp-home (LOS) timing is 10° BTDC.
- How LOS is entered is a conflict. The count is UNKNOWN (scope item 5):

  | Source | Rule |
  |---|---|
  | [P874] | One invalid SAW reuses the last valid one; continued invalid SAWs go to the 10° default |
  | [GUFB] | The SAW line stuck high or low for more than one PIP period, or a width out of range, means 10° |
  | [DAI] | No SAW within 5 cylinder events |
  | [MM] | About half a second |

- **FACT [GUFB], [A9L] 0x28CF:** A9L, and the HESC system the GUFB book describes, send no SAW during crank and underspeed. A9L-based EDIS conversions therefore crank on LOS timing. The native EDIS strategies do not: they send a SAW while cranking (FACT, runs; §4 and [`edis-native/README.md`](./edis-native/README.md) §1.5).
- **FACT [MM]:** with no SAW below about 400 rpm, timing moves from near TDC up to 10°. Single source.

## 4. Multi-spark (repetitive spark)

- **FACT [P676]:** 2048 ±64 µs is the code that enables it, typically sent while cranking. Afterwards the EEC adds or removes a +2048 µs offset on the SAW to turn the mode on or off.
  - It applies below about 1200 rpm, with up to four sparks per event, ending by TDC.
  - A +2048 SAW without the prior code, or above 1200 rpm, is an error.
- **FACT, code:** the +0x800 (+2048 µs) adder exists, under a calibration flag and RPM hysteresis, in:
  - ANTI (flag 0xD324);
  - ANY1 (0xCE96; CONFLICT: this note gave 0xD476 until 2026-11-21, but the code reads `[Rf8+0x2A]` with Rf8 = 0xCE6C; both bytes are 0, see [`edis-native/ANY1.md`](./edis-native/ANY1.md));
  - VET1 (0xCF7E);
  - CZAW0 (0xEA50, thresholds 4000/4800 on RPM × 4, i.e. 1000/1200 rpm);
  - CZAJL/DZA1 (0xE886 = 1: enabled; thresholds 5000/5200 on Raa = RPM × 4, i.e. 1250/1300 rpm).

  DZA1 was observed sending 2048 + 1470 µs at 900 RPM.
- **FACT, code and run (2026-11-21):** when the flag is set and the strategy's cranking bit is set, the SAW is exactly 0x800 (2048 µs): DZA1 sends it at 200 rpm. With the flag clear, every native EDIS strategy sends the fixed 10° SAW (1284 µs) while cranking ([`edis-native/README.md`](./edis-native/README.md)).
- **Conflicts:**
  - RPM limit: 1000, 1200 or 1800 depending on the source.
  - Spark count: 3 or 4.
  - Whether the module's counter wraps bit 9 [P676] or saturates [P874].
  - Support per module part number: [MSX] marks EDIS-4 91AB-12K072-AA as supporting it; EDIS-6 90GB-12K072-AB is UNKNOWN.

## 5. Dwell

- **FACT [P676], [P874], [ASL]:** the module sets dwell itself, using primary current limiting at about 6-6.5 A [VSP].
- **FACT [A9L] 0x2848:** with HIDRES the EEC skips its own dwell calculation.

## 6. Cranking and sync

- **FACT [DAI], [P874]:** the module first syncs on the missing tooth, and resyncs if it loses count.
- **INFERENCE:** there is no PIP and no spark before the first gap, so the worst case is a little over one revolution. The exact behaviour is UNKNOWN (scope item 9).

## 7. IDM and CTO

- **FACT [DAI]:**
  - The module emits a **512 µs IDM pulse per coil firing**. It is triggered by the coil's flyback, so a coil that does not fire gives no IDM.
  - Key on with the engine stopped, it emits **64 µs every 262.144 ms**. INFERENCE: both values are counts of the 4 µs clock.
- **FACT [P676]:** IDM also carries diagnostic information as "a series of variable pulse width codes". The widths are UNKNOWN.
- **CTO (clean tach out):** EDIS-4 only, on pin 11 (FACT [DAI]). On EDIS-6 and EDIS-8, pin 11 is a coil drive.
- **EEC side, FACT [GUFB]:** a PIP/IDM timeout test.

  | Name | Address | Value | Meaning |
  |---|---|---|---|
  | VIDMTM | 0x8ED2 | 130 ms | IDM fault timeout |
  | VLORPM | 0x8ED4 | 500 rpm | minimum rpm for the test |
  | IDMLVL / IDMUP | 0x8F30 / 0x8F46 | (not given) | fault threshold and upcount |

  This leads to code 18. Later 3-digit strategies report per-coil faults (codes 215-217 and 238) and 213 "SPOUT or SAW circuit". On A9L, IDM is on HSI7.

## 8. Coils and wasted spark

- **FACT [DAI]:** coils fire cylinder pairs 360° apart in the cycle (opposite in the firing order).

  | Module | Coil pins | Drive order |
  |---|---|---|
  | EDIS-4 | 10, 12 | A, B |
  | EDIS-6 | 10, 11, 12 | A, C, B (FACT [MM], single source) |
  | EDIS-8 | 8, 9, 11, 12 | round robin (FACT [BG]) |

- **Pairs:**

  | Engine | Firing order | Pairs | Label |
  |---|---|---|---|
  | EDIS-4 | 1-3-4-2 | 1/4, 2/3 | INFERENCE |
  | EDIS-6 (Cologne / BOA) | 1-4-2-5-3-6 | 1/5, 4/3, 2/6 | INFERENCE; check the BOA 2.9 24V order |
  | EDIS-8 | 1-3-7-2-6-5-4-8 | 1/6, 3/5, 7/4, 2/8 | FACT [DAI] |

  Which pack tower fires which pair on a given car is UNKNOWN.

## 9. Which public strategies drive EDIS

The full table, method and data are in
[`../09-calibrations/ignition-by-strategy.md`](../09-calibrations/ignition-by-strategy.md).

**Native EDIS strategies.** Each emits one SAW pulse per PIP in the emulator, with the width following the strategy's spark:

| Group | Cylinders | SAW channel | Notes |
|---|---|---|---|
| GHAJ0/ANTI | 4 | HSO 8 | Needs edges on HSI2 (INFERENCE: its BP sensor) to fuel; without them its spark sticks at 19° above 2500 RPM |
| ANY1 (8 catch codes) | 6 | HSO 5 | Primary EDIS-6 test image |
| VET1 | 6 | HSO 8 | |
| CZAW0 T4J1 / W4D2 | 6 | HSO 8 | W4D2 is the 2.0 µs-tick build |
| CZAJL/DZA1 | 8 | HSO 8 | Multi-spark enabled; 2.0 µs-tick build |

What the engine plant needs from each of them (selector, PIPsC, pins, curves) is in
[`edis-native/`](./edis-native/README.md). FACT (2026-11-21): ANY1, ANTI and VET1 select SAW with an
ignition-type byte when it is ≥ 4; CZAW0 and CZAJL have no selector.

**Dormant EDIS path, TFI by calibration.** The SAW routine is present but switched off by a calibration byte: about 30 images in 10 groups. Flipping the byte gives a SAW in the emulator, tested on A9L, M0M2 and C1A1.

On A9L the byte is **Hphidres 0x9449**. With it set to 1, the SAW equals 1540 − 25.6 × Saftot to within 1 µs on HSO 5, from 800 to 6000 RPM. With PIPsC 0x9E61 set to 4, 6 or 8, the same SAW comes out at 2, 3 or 4 PIPs per rev. That gives a synthetic EDIS-4, EDIS-6 and EDIS-8 on the best-understood strategy (spark only; fuel calibration stays V8).

Further FACTs about A9L from running it against the emulator's EDIS model (2026-11-19, `emulator/tests/edis_a9l.rs`):

- A9L sends the same SAW with and without a signature PIP (800-6000 RPM: 1540 − 25.6 × Saftot either way, and Saftot the same within one 0.25° step), so an EDIS PIP (no signature) does not change its spark output.
- With PIPsC = 6 or 4 and the PIP at 3 or 2 per rev, A9L's own RPM reading is right within 0.5 % from 800 to 6000 RPM.
- A9L sends no SAW while cranking (FACT, listing 0x28CF), so the module is on LOS for the whole crank.

Results of the emulator's module model at its default parameters (not FACTs about a real EDIS):

- The model fires every cranking spark at 10°, and A9L still starts. This is the default with the low-RPM taper off. It conflicts with [MM] (§3.4: below about 400 rpm with no SAW, timing moves from near TDC up to 10°), which the model can follow with `los_taper_rpm` set; which is right is scope item 9.
- LOS comes after five missing reads because `los_after` defaults to 5 ([DAI]); the count is scope item 5.

The decode itself is the model of §3.2 with the UNKNOWN parameters at their defaults; these runs check A9L's side, not a real module.

## 10. Open questions that need a scope on a real car

Preferred bench: a BOA EDIS-6 (90GB-12K072-AB), recording VR±, PIP, SAW, IDM, coils A/B/C and a primary current clamp.

1. The PIP edge against crank angle (Ford's 10° BTDC rise at 50% duty, or [BG]'s fall at spark), in LOS and at several advances.
2. PIP and SAW electrical levels, thresholds and pull-ups.
3. The SAW read point: sweep the SAW start phase and find the dead zone (expected near 10° ATDC).
4. Latency: step the SAW and see which spark changes.
5. LOS entry and exit counts.
6. Width handling at the edges: below 64 µs, 1792-2048 µs, 2048 ±64 µs, above 3840 µs. Does bit 9 wrap or saturate?
7. Multi-spark on this module: supported or not, RPM cutoff, spark count, IDM per burst.
8. IDM polarity, width, the KOEO heartbeat, and the fault width codes.
9. Cranking: teeth or revolutions to the first PIP and spark, and no-SAW timing below 400 rpm.
10. Dwell against rpm and battery voltage.
11. EDIS-6 gap marker: sweep the advance from 50° to 57.5° and look for errors on coil A.
12. BOA specifics: EEC pins for PIP/SAW/IDM, tower-to-cylinder mapping, whether 1GAA/BABY send the multi-spark code, and how they use IDM. The last two need the J3 dump.
