# p2-inputs: 1GAA 0x6000-0x6CFF, sensor inputs, the throttle air model, the inferred barometer

Fragment: [`p2-inputs.toml`](./p2-inputs.toml) (7 RAM, 8 curves, 4 axes, 3 tables, 63 scalars;
`check_fragment.sh`: loads, reverify 147 checks pass; with run `p2-inputs/undefined_check` none of
the package's lookups is undefined after the city drive). Glossary: no new axis or `x_name`
(RPM, ECT, BP, BP frequency, Relative throttle, Idle-air valve duty, TP air relative to full
throttle are all in `glossary.rs`), so `p2-inputs.glossary.tsv` is empty.

Every address is 1GAA's. Labels: **FACT** = 1GAA code, bytes or a cited run; **INFERENCE** with
its reason; **UNKNOWN**. Runs are in [`../runs/p2-inputs/`](../runs/p2-inputs/), each `.jsonl` with
its `.log`:

| Run | What it is |
|---|---|
| `city_lookups` | the city drive (lever OD), then `lookup_details` of every package lookup and `axis` on the three tables |
| `sensor_faults` | hot idle, then the ECT, ACT, TP and MAF connectors opened in turn (`fault X open`, the ledger signals' wire-fault levels): real faults, not holds |
| `switch_inputs` | hot idle, lever N to OD with the brake on, log points on the NDS change (0x665C) and the drive flag (0x6690) |
| `undefined_check` | the fragment appended, city drive, `undefined` |

## Method

The package's code was read from `align/a9l_1gaa.ann` and `any1_1gaa.ann` (every site aligns
with ANY1's at the address in each `src`), `xrefs` on every RAM word involved, and the inline
lookup arguments read from the bytes after each `call 0x619A/0x6119/0x6124/0x618F` (format: two
bytes, high nibble of the second picks Rf0 + 2n, low 12 bits the offset; then the input address).

**Filter time constants** (FACT). The filters 0x6203/0x620A call 0x6235, factor = dt x 65536 /
(word + dt), with dt the pass time 0x0142 (0xA2C7-0xA2D7: elapsed 2.4 us ticks x 128 / 52083 =
1/1024 s a count) or, with Re3.0 set first, 0x0440 (elapsed ticks / 407, also 1/1024 s). So
every time-constant word is in 1/1024 s. The timer table at 0xA391 (parsed: flag bit 5 = 1/1024 s,
bit 6 = 1/8 s, otherwise 1 s; bit 1 word; bit 0 conditional) gives the units of 0x03C6, 0x03C8,
0x0285, 0x014D (1/1024 s), Rc3 (1/8 s) and 0x026A/0x026B (1 s). Warm idle: 0x0142 = 22 (one pass
about 21 ms).

## Entries

### RAM (inputs of the curves and axes)

| id | addr | FACT / INFERENCE |
|---|---|---|
| tp | 0x00A4 | FACT: TP word [0x011E] (ad7; scan table 0x46C5) after the range test, or the failure values (0x64B8-0x64EA) |
| tp_closed | 0x00CC | FACT: [0xC002] at reset and with TP failed; lowered to the filtered TP 0x0100 above 450 rpm outside the self-test (0x6E42-0x6E63) |
| tp_rel | 0x00CE | FACT: max(TP - closed-throttle TP, 0) (0x64F0-0x64FB) |
| isc_duty | 0x00B2 | FACT: HSO 8 duty, 0x8000 = 100 % (0x96CD) |
| model_load | 0x0136 | FACT (arithmetic): see the air model below |
| model_load_ratio | 0x013A | FACT: model load / full-throttle row x 32768 (0x68CF-0x68D7) |
| am | 0x009E | FACT formula air charge x PIPsC / 8 x RPMx4 / 16384 (0x6D90-0x6DAC); the 1/1024 lb/min unit INFERENCE (A9L's 2^-24 lb air-charge unit through ANY1.md 11.2) |

### The throttle air model (0x67F7-0x68D7) and its lookups

FACT (code; run `city_lookups` for the reads, positions and cells):
- fn 0xC356 (RPM x 4, inline 0x67F7) gives the columns and fn 0xC31A (relative TP, inline 0x6804)
  the rows of tables 0xC3FE (0x6819, Rf2 + 0x112) and 0xC39A (0x6837, Rf2 + 0xAE), 10 x 10 each
  (the normaliser maximum is 9 x 256; 0xC39A ends at 0xC3FE, 0xC3FE at 0xC462).
- 0x0130 = (0xC39A cell - 0xC3FE cell x EGR rate [0x0228] / 40) << 8. [0x0228] is written by the
  EGR code (0x83D0, cleared 0x8213; p4a's area).
- fn 0xC386 (ISC duty Rb2, inline 0x6847, one column per 10 %) and fn 0xC372 (0x013A, inline
  0x6851, one row per 0.125) index table 0xC462 (11 x 9, Rf2 + 0x176, ends at 0xC4C5). Cell x 256
  to 0x0134, turned into a load by PIPsC x RPM and [0xC4D2] (0x686C-0x6887), filtered by
  [0xC2FE] into 0x0132.
- 0x0136 = min(0x0130 + 0x0132, 0xC39A full-throttle row x 256) (0x68A0-0x68C0, the row-9 read).
  0x0138 = its change per pass, 0x013A = 0x0136 / full-throttle value.
- Units. The inferred barometer 0x0129 = Load x 0x77AE / (fn 0xC33A x 0x0136 / 65536) / 256
  is 239 (29.9 inHg on ram.bp's unit) when Load equals 0x0136 at 100 F; the failed-MAF air
  charge (0x65EB-0x6614) is 0x0136 x Bp x engdisp / 7648 x 280 / (ACT + 230), and 7648 = 239 x 32.
  So 0x0136 is a Load (1/32768) at 239 Bp and 560 R, and a 0xC39A cell is Load / 128: FACT
  (arithmetic). 0xC462: 0x0134 = 16 x AM-equivalent (derivation in the table's `src`), so a cell is
  1/64 lb/min on AM's unit: INFERENCE (the unit); at full duty and low ratio 81 = 1.27 lb/min,
  near the ISC transfer's 1.35 lb/min at 100 % (function.isc_flow).
- Warm idle: 0x0130 4352, 0x0132 1718, 0x0136 6070 (0.185; Load 0.153), 0x013A 7848.
- Name of 0xC3FE ("load reduction for EGR"): mechanics FACT; that it models exhaust gas taking
  the place of fresh air is INFERENCE (`field_labels name`).
- Axes inverted from the curves' bytes at each whole index; the `axis` tool gives the same raw
  breakpoints for 0xC39A and 0xC3FE rows and columns and 0xC462 rows. For 0xC462's columns it
  found none (the argument is copied from the call result at 0x684E); the inline call 0x6847
  decides.

### Other curves

- **fn 0xC0C0** (drive_engage_delay, inline 0x6684 on ECT, signed X): FACT. With an automatic
  ([0xD6FF] > 3) and NDS high (Re7.7), R26.6 (drive selected, A9L's Dndsup) sets when Rc3 (time
  since the NDS change, 1/8 s) passes Y. Run `switch_inputs`: NDS change 10.565 s, R26.6 at
  10.772 s with Rc3 = 2 (Y at 194 F = 2 = 0.25 s). High NDS = drive also by KOEO 522 (GTAS4.md 8).
- **fn 0xC1DC** (bp_transfer, inline 0x69A6): GATED by [0xC2FA] = 0 (0x68DB): the BP sensor path
  is not in use, the barometer is inferred, so no real condition reaches it; defined from code and
  bytes. X = 0x065B9AAB / period ticks = Hz x 256 (106666667 x 2.4 us = 256); Y + 0x80 high byte
  to 0x0129 (1/8 inHg). Upper four pairs are A9L's Bapxfr bytes. Y unit INFERENCE (ram.bp's).
- **fn 0xC5F0** (limp_air_charge, inline 0x6622 on RPM): reached only with the TP failure flag
  Re0.2 and the MAF range fault Re7.3 both set. Run `sensor_faults`: TP and MAF connectors open,
  382 lookups, air charge 0x033A = 8389 (the curve's low-RPM value). FACT path; the g/cyl unit
  INFERENCE (A9L's 2^-24 lb). Observation, not traced further (outside this package's
  definitions): the engine stopped within 10 s of the second fault (RPM 0 at the end of the run).
- **fn 0xD4D8** (bp_spark_egr_mult, inline 0x67D1 on Bp): FACT; to 0x02FB, which scales the
  sea-level load-management spark table (0x8BA5) and the sea-level EGR table (0x82B7) by Y/128.
  128 everywhere.

### Scalars

Each `src` carries its code; the groups:

- **TP** (FACT): range [0xD754]/[0xD752] on [0x011E]; failure values [0xCCBE] above the default
  closed-throttle TP [0xC002], or the closed-throttle TP below AM [0xCCC0] (A9L's aligned failure
  code 0x3942-0x3965 has the same shape; run `sensor_faults`: TP open, Re0.2, TP = closed-throttle
  TP at idle). Throttle state 0x637A-0x63CB: closed at or below [0xD438], out of closed above
  [0xD438] + [0xD43C]; part at or below [0xD43E], WOT above [0xD43E] + [0xD43A]. [0xD4A4] filters
  the TP change into 0x0430. [0xCCC0]'s lb/min unit INFERENCE (AM's).
- **ECT / ACT** (FACT): the scan table puts ECT (ad8) at 0x0110 and ACT (ad9) at 0x0112. 0x63D2
  reads 0x0112 against [0xD74E]/[0xD74C] (ACT), 0x6407 reads 0x0110 against [0xD75C]/[0xD75A]
  (ECT). A9L's aligned names (Ectmax/Ectmin at 0x63D6) are swapped because A9L keeps ECT at 0x0112.
  Run `sensor_faults`: ECT open sets Re0 = 0x20 (bit 5) and Rab steps 2 F every 2.1 s
  ([0xC313] = 100 passes) to 180 F ([0xCCBC] = 90); ACT open sets bit 7 and ACT reads 150 F
  ([0xCCBB] = 75). [0xD4BC] = ECT filter.
- **MAF** (FACT): [0xD85E]/[0xD860] on [0x0120] (high test below [0xD862] RPM), fault Re7.3 held
  [0xC312] passes. Air charge source 0x6586-0x6633: throttle model when the MAF signal 0x0336 is
  above [0xC4D4] (hysteresis [0xC4D8]), when the MAF range fault is set, when Vbat is below
  [0xC4D6], or with Ree.2 (relative TP at or above [0xC4DA] at RPM at or below [0xC4DE],
  hystereses [0xC4DC], [0xC4E0]: 65530 and 0 rpm, so never). [0xC4E2] = 280 is 560 R, the
  model's reference air temperature (formula FACT, reading INFERENCE). The A9L proposal for
  [0xC4D4]/[0xC4D8] (Min_cl_ld, Min_ld_cl) does not fit the 1GAA code: they compare the MAF
  signal 0x0336 (Vmaf, 0x5C9E).
- **Inferred barometer** (FACT): window [0xC2FC] (model change), [0xC306] < RPM < [0xC304],
  [0xC30A] < relative TP < [0xC308], Load > [0xC300], ECT > [0xC302] (signed compare); filter
  [0xD4C6]. BP sensor path [0xD852] (shortest period, 2.4 us ticks) and [0xD864] (edge timeout,
  Baptmr 0x014D) GATED by [0xC2FA] = 0, defined from the code.
- **Tip-in** (FACT, 0x69E4-0x6AEE): the throttle opening rate 0x025C, built while TP rises by at
  least [0xC4EA] a pass or the load jumps [0xC4E6] over its average, held [0xCBFB]/[0xCBFA] after
  the rise while TP stays [0xCBFC] above its [0xCBFE]-filtered average, decaying through [0xCC00].
- **Drive switch** (FACT): fn 0xC0C0 and [0xCC6E] (0: neutral at once).
- **EGO** (FACT): [0xCCB6] s without a switch sets the KAM flags 0x0710.6 / .5.
- **Battery** (FACT formula): Vbat x 16 = VPWR x [0xCBF0] x [0xD6FA] x 8 / (VCAL x 2^32);
  [0xD4C2] filter. Names of the two scale words from that use (INFERENCE labels). A9L's aligned
  comment "Spdlim_a_off" for [0xCBF0] is a misaligned label.
- **RPM and speed filters** (FACT): [0xD4BE] (0x0108; [0xD774] in the self-test), [0xD4C8]
  (0x0242), [0xD4A2], [0xCC86] (RPM rate 0x03E2 into 0x0432, 0x03E0), [0xD4C4] (VSS into Ra8).
- **Heated-windscreen request** (mechanics FACT, role INFERENCE by A9L alignment, A9L Hwflag):
  0x03C8 counts only while the A/C request input keeps changing within [0xC006]; past [0xC008]
  Re6.1/Re6.0 set, which add neutral idle air ([0xCC72], 0x927B) and idle speed (0x910C); Re6.1
  clears after [0xCCA2] steady with the A/C off. Not run: the routine's `ac` step reports "this
  strategy has no A/C request input" (no A/C request role in the ledger for hsi:4).
- **[0xD432]** inj_channels = 2: divides Piplim (0x6D28), selects the second HSO list at 0x60EC.
  INFERENCE name: A9L's Cyl_wrap (8, eight sequential injectors) against 1GAA's two banks.

## Findings outside this package (for the ledger owner)

- **ram.fmem bits are swapped in the ledger** (FACT, run `sensor_faults`): bit 5 (tested at
  0x6404) is the **ECT** failure flag (ECT open sets Re0 = 0x20) and bit 7 (0x63CF) the **ACT**
  one (ACT open then gives 0xA0). The ledger says bit 7 = ECT, bit 5 = ACT.
- The `ect`/`act` signal and ram srcs cite the thermistor calls the wrong way round: 0x63E2
  converts 0x0112 (ad9, ACT) into Rac; 0x6417 converts 0x0110 (ad8, ECT) into Rab. The pins and
  RAM addresses themselves are right.
- 0x013A is also Perload when [0xCBEE] = 0 (0x6DF6-0x6E09); 1GAA has 2 (Load / Peak_load).

## Blockers

1. **[0xCE50] bp_copy_offset: role UNKNOWN.** 0x651D-0x6525 store the Bp word less [0xCE50] into
   0x02F8, and nothing reads 0x02F8: `xrefs` lists one write; the walked and linear listings have
   no other `[R74+78]`; no pointer to 0x02F8 found in code (the bytes F8 02 at 0x5754 sit in a
   word list of other values). Named mechanically, `name`, `scale` and `unit` INFERENCE. Would
   close it: a reader found by a run with `watch` on 0x02F8 `on: "read"` through every routine
   (not done), or the DCL/datalink tables if they read RAM by address.
2. **Heated-windscreen request ([0xC006], [0xC008], [0xCCA2])**: role by alignment only, not run
   (no A/C request role to drive in the routine). Which switch pulses the A/C request line on
   the BOA is UNKNOWN.
3. **Units carried from A9L** (INFERENCE, labelled): the air-charge unit 2^-24 lb (fn 0xC5F0's
   g/cyl, ram.am's lb/min, table 0xC462's lb/min, [0xCCC0]); the MAF signal volts of
   [0xC4D4]/[0xC4D8] (function.maf's x_scale); Bp's inHg (fn 0xC1DC Y, fn 0xD4D8 X, [0xCE50]).
4. **Gated, defined statically**: fn 0xC1DC, [0xD852], [0xD864] (BP sensor path, [0xC2FA] = 0).
5. Not a definition blocker: the engine stopped with the TP and MAF both open (run
   `sensor_faults`); not traced here.

## Shared with other packages

- `function.tp_rel_norm` (0xC31A, relative TP): the id for the curve other packages proposed as
  a row normaliser (0xC70B, 0xCA48, 0xC8B8, 0xD1C0, 0xD216 with `?`). Its input is ram.tp_rel; a
  table whose row argument comes from another call is not this curve.
- RAM defined here that other code reads: `ram.tp` (0x00A4), `ram.tp_closed` (0x00CC),
  `ram.tp_rel` (0x00CE), `ram.isc_duty` (0x00B2, idle packages), `ram.am` (0x009E, the axis
  am_trim's input), `ram.model_load` (0x0136, also read by the self-test at 0x2C8A and p1's
  fn 0xC33A note), `ram.model_load_ratio` (0x013A).
- [0xC4EA], [0xD432], [0xD864] and [0xCCA2] have read sites outside 0x6000-0x6CFF (listed in
  their `src`).
