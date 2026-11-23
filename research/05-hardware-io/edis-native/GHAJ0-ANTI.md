# GHAJ0/ANTI (EDIS-4, SAW on HSO 8): what the engine plant can take from it

**Strategy:** `v3-39262206` (one member). **Image:** `eecanalyzer/GHAJ0/ANTI.bin`.
Vehicle: INFERENCE, a late Escort RS Cosworth 2.0 turbo
([`../../09-calibrations/ignition-by-strategy.md`](../../09-calibrations/ignition-by-strategy.md)).
Method, tools and labels: [README.md](./README.md).
Lookup census and definition entries: [`../anti-definition/`](../anti-definition/README.md).

Base registers at run time (FACT): Rf0 = C000, Rf2 = C1C4, Rf4 = C79E, Rf6 = CF34, Rf8 = D31E,
Rfa = D872, Rfc = DADA, Rfe = DB54.

## 1. Ignition selection: a selector exists, with predicate "≥ 4"

| Item | Value | Label and evidence |
|---|---|---|
| Selector byte | **0xCF36** (`[Rf6+2]`) = 4 | FACT (ROM byte) |
| Decode | 0x5FFB-0x6007: `cmpb R53,4; jnc` clears or sets R93.2, so R93.2 = (byte ≥ 4) | FACT (listing) |
| SAW branch | 0x667E `jb B2,R93,6683`; otherwise `sjmp 6771`, the TFI branch (it reads PIPsC at 0x6771) | FACT (listing) |
| Predicate | **SAW when the byte is ≥ 4.** Poke test at 2500 rpm, 2 PIPs/rev, HSO 8: 00 gives 6000/6000 µs (50 %); 01-03 give 6564/5436 µs; 04, 05, FF give the SAW (1054 µs) | FACT (run) |
| Other users | The HSI7 handler 0x5170 tests the byte for 2 and for 4 | FACT (listing) |

## 2. PIPs per cycle and cylinders

PIPsC byte **0xCF4A** (`[Rf6+0x16]`) = 4: 2 PIPs per rev, 4 cylinders. FACT (byte; RPM-table
index 4 at 0x8CB6 in `../edis-research/cyl.tsv`; Ra4 = 8000 at 2000 rpm with 2 PIPs/rev).

## 3. SAW channel and encoding

| Item | Value | Label |
|---|---|---|
| Channel | **HSO 8**; table 0x5412 holds 0x58 (set ch8), the next entry 0xC8 (clear); `ldw R8e,5412` at 0x671F | FACT |
| Spark word | RAM 0x0238 (`[R6c+0xB8]`, R6c = 0x0280, short-indexed so 0xB8 is −0x48; first given as 0x0338: run `sparkword_anti`, ANY1.md §8.8), quarter-degrees, stored at 0x6660, **before** the min/max clamp at 0x6664-0x667B | FACT (`watch=6660`, listing) |
| Formula | 0x668C-0x6694, the same as ANY1's: 1540 − 25.6 µs per degree | FACT |
| Fixed 10° | Rda.2: 0x504 at 0x6683 | FACT |
| Clamps | floor 0x104 when R2d.1, else 0x44; ceiling 0x704 (0x6698-0x66B9). R2d.1 is set at 0x66DF when the +0x800 adder is applied: the floor is the multi-spark mode's | FACT |
| Multi-spark | flag **0xD324** (`[Rf8+6]`) = 0, so never added. Thresholds 0xD320 = 0x0000, 0xD322 = 0x7D00; Rda.7 gives the bare 0x800 when the flag is set | FACT |
| µs to ticks | `×0x6AAB` at 0x66F6 | FACT |
| Launch | PIPsC-indexed table 0x65E2 at 0x66EA | FACT |
| While cranking | 200 rpm: SAW 1284 µs (fixed 10°) | FACT (run, with HSI2 driven) |

## 4. The input ANTI was missing: HSI2 (the MAP sensor)

FACT (runs, 2026-11-21). With no edges on HSI2, ANTI sends no injector pulses: at 2 PIPs/rev,
ad6 = 0x200, 1500 and 2500 rpm, HSO 0-3 stay silent while the SAW runs (1027 and 1054 µs), and
its spark sits at 19° above 2500 rpm, as `ignition-by-strategy.md` recorded. With a square wave on
HSI2 it fuels:

| ad6 (MAF) | HSI2 | HSO 0 pulse | SAW at 2500 rpm |
|---|---|---|---|
| 0x100 | 100 or 159 Hz | 4.08 ms | 874 µs (26.0°) |
| 0x200 | 100 or 159 Hz | 13.5 ms | 950 µs (23.0°) |
| 0x300 | 100 or 159 Hz | 24.2 ms | 1130 µs (16.0°) |

- The HSI2 frequency (100 against 159 Hz) changed neither fuel nor spark at these points.
- HSI2 handler 0x65BA measures the period between edges (rising only, since 0xC4D8 = 1), counts in
  Rab and flags R60.6: A9L's BP handler shape.
- Fuel and spark follow ad6: ANTI meters air by **MAF** (FACT for these runs).
- **HSI2 is a frequency MAP sensor, and BP is its key-on reading** (FACT, code and runs:
  [`../anti-definition/trace-4.md`](../anti-definition/trace-4.md) §1, §10). Byte 0xC4D8 = 1 selects
  this mode. 0xD2D2 turns the frequency into MAP 0x02F8 (115 Hz = 5 inHg abs, 255 Hz = 84 inHg abs,
  sea level about 154 Hz; the inHg scale is INFERENCE). Running, 0x02F8 is the measured value of the
  boost controller (0x7915-0x7E2E). With the engine stopped at key-on, 0x7ECE samples it and latches
  BP: 0x0757 = 0x02F8 / 64. The sample needs the key on for 5 s before the engine turns and a value of
  16-32 inHg; otherwise BP is the default byte 0xD048 = 239. Both views in the earlier conflict
  were half right; see [`../anti-definition/README.md`](../anti-definition/README.md#conflicts).
- Why 100 and 159 Hz gave the same fuel and spark: the key-on sample needs 0x041C << 2 above 0x8000
  without wrapping (16-32 inHg). In the runs 130 Hz was rejected, 140-157 Hz accepted and 158 Hz
  rejected, so both left BP at the default 239; and running,
  the frequency moves only the boost loop (HSO 6), not fuel or spark below overboost (trace-4 §1
  sweep).
- With no HSI2 edges the injectors stay silent; which test stops them was not traced.

## 5. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x5FF8) |
| `idm` | hsi:7 | INFERENCE: handler 0x5170 measures `[R6e+0x32]` to the edge when the type byte is 4 |
| `bp` | hsi:2 | MAP (BP at key-on). FACT (§4; [trace-4](../anti-definition/trace-4.md) §1): a frequency MAP sensor for the boost loop, sampled into BP 0x0757 at key-on. 0xC1E4 = 1 enables the A9L-style BP-sensor path, which 0xC4D8 = 1 skips. Sensor part UNKNOWN |
| `vss` | hsi:5 | INFERENCE: filtered rising-edge period (0x654F), called on HSI bit 5 at 0x5671 (FACT, listing); not A9L's VSS shape; enabled by 0xC1C6 = 1. Its value 0x04EF follows the frequency (49, 98, 197 at 55, 110, 220 Hz) and acts as road speed: at or below [0xCFB8] = 4 about 6.2 s after start the strategy enters the R2a.5 standstill latch, and above it the latch ends with a software restart ([trace-6](../anti-definition/trace-6.md) §2, [trace-7](../anti-definition/trace-7.md) §5); it also feeds the R87.0 speed limit (thresholds 0xD882-0xD885 = 255, never set). Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: handler 0x64EB, called on HSI bit 6 at 0x566B (FACT, listing), counts against PIPsC × 32; enabled by 0xCF3A = 1. Not driven in these runs; injection was sequential regardless. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `ki` | hsi:1 | off: 0xD35F = 0 leaves HSI mask bit 1 clear, and the knock window's ECT limit 0xD352 = 127 is never passed. With 0xD35F = 1 the mask bit sets and the knock lookups 0xC560, 0xD3DC, 0xD3E8 run (FACT, run: [trace-4](../anti-definition/trace-4.md) §6). Knock sensor role INFERENCE |
| HSI mask | 0xE5 (0, 2, 5, 6, 7) | FACT |
| `saw` | hso:8 | FACT |
| `inj1`…`inj4` | hso:0, hso:1, hso:2, hso:3; set in the order 0, 2, 3, 1 | FACT (run). INFERENCE: channel n is cylinder n + 1, which gives the 1-3-4-2 firing order |
| `hso:6` | boost duty | FACT (runs): carries the boost-controller duty 0x02E0 (0x02E0 / 32768 matched the measured duty at every closed-loop point; 51 % fixed while the loop is open, as with 100 Hz on HSI2). [trace-4](../anti-definition/trace-4.md) §2. That it drives the wastegate solenoid is INFERENCE |
| `hso:7` | boost duty when 0xD878 = 14; else a discrete output | FACT (run): byte 0xD878 = 14 sets Re6.4 and moves the boost PWM to HSO 7 (HSO 6 then steady). With 13, as here, 0xBE04 drives HSO 7 from Re7.1 when [0x0419] != 0. After the R2a.5 latch it is commanded low. [trace-4](../anti-definition/trace-4.md) §4. Function on the car UNKNOWN |
| `hso:4` | ECT-switched output | FACT (run): on when ECT >= table 0xC20A (load x RPM) once Re9.2 (time since start) is set, with byte 0xC1CD = 2 and 0xC1CC = 1 ([trace-4](../anti-definition/trace-4.md) §7). What it drives UNKNOWN; a fan or pump is INFERENCE (weak) |
| `hso:9` | pulse once per PIP | FACT (run): off while 0xD35F = 0; with it on, a pulse of 0x0314 ticks (0xD3AE) after a delay of 0x0312 (0xD3D2) x the period ([trace-6](../anti-definition/trace-6.md) §1). What it drives UNKNOWN |
| `isc` | DCO0 (DUCE 0x0940/0x0942) | FACT (run): the ISC duty word Rb0 sets the DCO0 width 0x0942 = Rb0 x 1736 / 32768, period 1735 ([trace-4](../anti-definition/trace-4.md) §5). That DCO0 drives the ISC valve is INFERENCE (HWREF pin name "DCO0/HLOS ISC") |
| `port_in:0x0930.3` | switch input | FACT (run): debounced into Rc9.7; with byte 0xD362 != 0 it selects the RPM-switch boost multiplier 0xC5A8 and spark adder 0xD5B8 (0xD362 = 0 here). What is wired to it UNKNOWN |
| A/D converted | 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15; not 0 or 5 | FACT |
| `maf` | ad:6 | FACT (Vmaf code 0x6D73-0x6D84; fuel and spark follow it) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§6). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT (byte 0x0337: 0x6F at 0x100 counts, 0xDF at 0x200) |
| `tp` | ad:7 | FACT (runs): the TP word R90 comes from ad7; out of range (0 or 1023) it sets the TP fault Rdc.4 and the substitute 0xD076(airflow) takes over; above 40320 counts it sets the WOT flag R24.0 ([trace-7](../anti-definition/trace-7.md) §6, [trace-5](../anti-definition/trace-5.md) §2) |
| `ego1` | ad:11 | INFERENCE: word 0x0114 = ad11 x 64 is classified into switch states, each switch sets R27.3 and is timed against the expected interval 0xCB82 (a switch-rate test, [trace-6](../anti-definition/trace-6.md) §1); Re8.7 follows ad11 |
| `vcal` | ad:1 | INFERENCE (A9L layout) |
| A/D 10 | ad:10 | Re8.6 follows it (run); selects Re1.7 when 0xCF43 is 1-5 (0 here). Function UNKNOWN |
| `evr`, `fp`, `am1`, `am2` | | UNKNOWN. LSO bits 5, 6 and 7 and BIDI bit 5 toggle in bench runs; LSO bit 5 toggles every 0.4 s in the R2a.5 latch |

## 6. Curves the plant inverts

| Role | Address | Reference pairs (ANTI.bin, FACT) |
|---|---|---|
| `maf.curve` | **0xC020** (Rf0 + 0x20, at 0x8B8B), word pairs | [65535, 2951], [20480, 2951], [18432, 2104], [17408, 1821], [15565, 1357], [14746, 1175], [13926, 1025], [13107, 892], [12288, 763], [11469, 649], [10650, 553], [9830, 468], [9011, 392], [8602, 358], [8192, 321], [7782, 290], [6963, 235], [6554, 210], [6144, 187], [5734, 163], [5325, 144], [4915, 128], [4096, 98], [3277, 70], [2458, 49], [1229, 26], [410, 21], [0, 0] |
| `thermistor.curve` | **0xC1B0** (byte lookup returning to 0x8452), ECT and ACT | [255, -20], [232, -20], [224, -5], [209, 10], [184, 23], [73, 67], [37, 90], [20, 111], [13, 127], [0, 127] (A9L's bytes) |
| `injectors.dead_time` | **0xCD6C** (inline argument 0x45CE at the call 0x889F; input 0x0337; × 0x0D06 at 0x88AF: 31.25 µs per count) | [255, 16], [240, 16], [224, 20], [208, 23], [160, 39], [128, 59], [112, 88], [0, 88] |

Scales and the dead-time role as for ANY1: INFERENCE beyond the bytes and the arithmetic.

## 7. What the §6.1 `engine` row asks for that ANTI cannot supply as written

- `selector` with A9L's meaning (the byte is "≥ 4").
- `tar`, `ego2` (ad0, ad5 not converted); `isc`, `evr`, `am1`, `am2` (UNKNOWN).
- A bench that drives HSI2 as a MAP sensor: `[bench] bp` exists in the format, so a frequency is a
  value to supply, not a format gap. The engine plant drives `bp` already (`driven_hsi`). For the
  key-on BP sample it must hold the sea-level frequency (about 154 Hz) for 5 s before cranking, and a
  boost model would move it with manifold pressure.
- Engine constants for a 2.0 turbo I4 (boost, intercooler): not modelled by the A9L plant; out
  of scope here.

## 8. Reproduce

```
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 2500 4 ad=6:200 freq=2:159
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 2500 3 poke=cf36:03
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 1500 3 freq=2:159 fn=7794 fn=7807 vary=8:100:300
```
