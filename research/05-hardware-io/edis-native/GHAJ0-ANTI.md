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

## 4. The input ANTI was missing: HSI2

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
  Rab and flags R60.6: A9L's BP handler shape. INFERENCE: HSI2 is the BP sensor, and its absence
  puts ANTI in a no-fuel failure mode.
- Fuel and spark follow ad6: ANTI meters air by **MAF** (FACT for these runs).
- Competing INFERENCE: the definition census traces HSI2 into a closed-loop pressure controller
  (0x7915-0x7E2E) whose duty goes to HSO 6 or 7, so HSI2 may be the boost (MAP) sensor, not BP; 0x0757
  did not move in an HSI2 sweep. See [`../anti-definition/README.md`](../anti-definition/README.md#conflicts).

## 5. Pin map for the engine plant

| Signal | Pin | Label and evidence |
|---|---|---|
| `pip` | hsi:0 | FACT (dispatch bit 0 → 0x5FF8) |
| `idm` | hsi:7 | INFERENCE: handler 0x5170 measures `[R6e+0x32]` to the edge when the type byte is 4 |
| `bp` | hsi:2 | INFERENCE (§4); enabled by 0xC1E4 = 1 |
| `vss` | hsi:5 | INFERENCE (weak): filtered rising-edge period (0x654F), called on HSI bit 5 at 0x5671 (FACT, listing); not A9L's VSS shape; enabled by 0xC1C6 = 1. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `cid` | hsi:6 | INFERENCE: handler 0x64EB, called on HSI bit 6 at 0x566B (FACT, listing), counts against PIPsC × 32; enabled by 0xCF3A = 1. Not driven in these runs; injection was sequential regardless. Reverse of GUFB (A9L), which has CID on hsi:5 and VSS on hsi:6: see [README §2](./README.md#2-summary-table). |
| `ki` | hsi:1 | off (enable 0xD35F = 0) |
| HSI mask | 0xE5 (0, 2, 5, 6, 7) | FACT |
| `saw` | hso:8 | FACT |
| `inj1`…`inj4` | hso:0, hso:1, hso:2, hso:3; set in the order 0, 2, 3, 1 | FACT (run). INFERENCE: channel n is cylinder n + 1, which gives the 1-3-4-2 firing order |
| other HSO | ch6 at 40 Hz, 51 % duty, in some runs; ch4 and ch7 commanded low only | FACT that they run. ch6 carries the boost-controller duty 0x02E0 (FACT, run: [`../anti-definition/`](../anti-definition/README.md#conflicts)); that it drives the wastegate solenoid is INFERENCE. ch4, ch7: function UNKNOWN |
| A/D converted | 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15; not 0 or 5 | FACT |
| `maf` | ad:6 | FACT (Vmaf code 0x6D73-0x6D84; fuel and spark follow it) |
| `ect`, `act` | ad:8, ad:9 | FACT that both feed the thermistor curve (§6). INFERENCE that ad8 is ECT and ad9 is ACT: the curve is shared, so the runs cannot tell coolant from air; the split is A9L's layout (ch8 ECT, ch9 ACT) |
| `vpwr` | ad:2 | FACT (byte 0x0337: 0x6F at 0x100 counts, 0xDF at 0x200) |
| `vcal`, `tp`, `ego1` | ad:1, ad:7, ad:11 | INFERENCE (A9L layout) |
| `isc`, `evr`, `fp`, `am1`, `am2` | | UNKNOWN. LSO bits 5, 6 and 7 and BIDI bit 5 toggle in bench runs |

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
- A bench that drives HSI2: `[bench] bp` exists in the format, so this is a value to supply, not
  a format gap. The engine plant drives `bp` already (`driven_hsi`).
- Engine constants for a 2.0 turbo I4 (boost, intercooler): not modelled by the A9L plant; out
  of scope here.

## 8. Reproduce

```
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 2500 4 ad=6:200 freq=2:159
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 2500 3 poke=cf36:03
probe eec-iv/eecanalyzer/GHAJ0/ANTI.bin 2 1500 3 freq=2:159 fn=7794 fn=7807 vary=8:100:300
```
