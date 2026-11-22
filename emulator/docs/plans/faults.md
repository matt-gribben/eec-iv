# Fault-injection layer: design report

**Status:** design, 2026-11-19; not implemented. Builds after the EDIS E1-E3 branch merges (merged 2026-11-19, `f8a02eb`). Evidence (run scripts, probe output) is in [`evidence/`](./evidence/).

Scope: the fault layer only (core, session/API, routines, UI). The ignition switch and the Xbox controller come in only as interface notes (§2.8). Paths are relative to `/Users/matthew/Development/Personal/EEC-IV-Stuff`. Labels: **FACT** (with a file:line, a ROM/listing address, or a measured run), **INFERENCE**, **UNKNOWN**.

"Measured" means a run of the existing release `emulator/target/release/eec-bench` on `research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin`. Faults were applied with `set_ad`, `set_pip_rpm` and `set_hsi_wave`, so no code was changed. The scripts are in `evidence/faults/`. Every KOEO run used the bench plant with TP 176, NDS 704, EVP 96, KeyPwr 450, VCAL 512 and TAR 700. It ran 5 s, did a `key_cycle` (KAM kept), grounded STI and ran 60 s. "Running" runs used the bench plant, an 800 RPM PIP square wave, a 53.3 Hz IDM wave, ECT 124, ACT 565, MAF 150 and EGO 800, with the PIP started 5 s after the key cycle. "Settled" means the fault was applied 15 s after the PIP started. "At start" means it was applied at the moment the PIP started; the MAF runs were done this way.

---

## 0. Summary

**Architecture.** One `FaultSet`, owned beside the harness inputs, compiles into three overlays.

1. **Pin overlay (inputs)** inside the core, at the points where the module reads its pins:
   - the A/D sample (`periph.rs:559`);
   - the HSI edge path (`set_hsi_pins_at`, `periph.rs:404`);
   - the external input-port read (`bus.rs:92`).

   It works the same with the engine plant, the bench plant, no plant, and in all three run loops (`harness::run_seconds` harness.rs:145, `Session::advance` session.rs:998, UI `Machine::run` machine.rs:625).
2. **Load overlay (outputs)**: what each load actually receives (driver output after an open coil or a shorted driver). Plants read this view instead of the raw latches and HSO records. The module itself only sees an output fault if a plant model feeds it back (OCC, FPM, or engine behaviour).
3. **Plant-component faults**: things that are not wiring at the module, such as an EDIS coil open, VR sensor lost, a clogged injector, a stuck thermostat or a vacuum leak. They are handed to the plant. The EDIS branch's "SAW/SPOUT disconnected" is a load-overlay fault on an HSO channel. "Coil n open" and "VR lost" are plant-component faults.

**What the strategy does with a fault.** The runs separated three A9L mechanisms, so the UI must show "fault present" separately from "module noticed":

| Mechanism | When | Evidence |
|---|---|---|
| Inline substitution | Next A/D update, even key-on engine-off. TP is replaced outright; ECT goes through the strategy's filter | **FACT (measured)**: TP from 300 counts grounded gives TP (0xAA) = TPS_Min within 10 ms (19200 → 11264). ECT open settled: 0xB0 slides 98 → 83 in 0.3 s toward the ACT value (FilterX). ECT open engine-off ends at 0xB0 = 41 → 82 °F = ACT (565 counts ≈ 80 °F). engine-sim-a9l.md §6.1: "bad ECT uses ACT" |
| Filtered failure-mode flag (`Fmem_flags` 0xC5) + Continuous Memory code (KAM 0x7C4-0x7C8) | Only while not cranking and not in a start-up window; after a 2-3 pass filter | **FACT**: `Chk_Sensors` returns early while Cranking=1 (listing 73a0-73a6). Measured: ECT open 30 s key-on engine-off latched nothing (Ra1 = 0x84, Fmem 0, KAM 0). Settled engine: a TP ground of ≤ 30 ms latches nothing, ≥ 50 ms latches Tfmflag and 63. At start (fault present from the first PIP): nothing until 4.0-4.25 s after the PIP started; cause of this start-up gate UNKNOWN |
| KOEO hard code | During KOEO, from that moment's input | **FACT (measured)**: see §1.3 |

**Measured results** (all FACT, from runs):

| Fault (applied as) | Result |
|---|---|
| none | KOEO fast block `11 10 11` |
| ECT open (ch8 = 1023) | KOEO `51 10 11` |
| ECT short to ground (ch8 = 0) | KOEO `61 10 11` |
| TP short to ground (ch7 = 0) | KOEO `63 10 11` |
| TP short to VREF (ch7 = 1020) | KOEO `53 10 11` |
| ACT open (ch9 = 1023) | KOEO `54 10 11` |
| VPWR low (ch2 = 150) | KOEO `19 10 11` |
| MAF = 1023, engine off | KOEO `11 10 11`: MAF_Raw (0x124) stays 0, never converted without PIP |
| ECT open while running (settled), 10 s | Fmem_flags = 0x80, Fmem_monitor (0x382) = 0x0008, KAM 0x7C4 = 0x80 (code 51), ECT = ACT value. Healed 5 s later: Fmem 0 and monitor 0, KAM kept |
| …then PIP stopped dead at 800 RPM, key cycle, KOEO | `11 10 14 51`. Code 14 comes from the PIP stopping above 500 RPM, as engine.rs:597-601 says |
| TP grounded at start, 5 s | Fmem = 0x10, monitor = 0x0040, KAM 0x7C4 = 0x02 (63); TP (0xAA) = TPS_Min |
| TP grounded at start for 1, 2, 3 or 4 s, then healed | nothing latched (start-up gate) |
| TP grounded settled, watched every 50 ms | Filter counter 0x1B8 = 200 at 50 ms with Fmem 0; at 100 ms counter 255, Fmem 0x10 |
| TP grounded settled for 10/20/30 ms vs 50/80/120 ms, then healed | nothing vs KAM 0x7C4 = 0x02 and Fmem 0x10 |
| MAF 1000 at start, 10 s | Fmem = 0x08, KAM 0x7C8 = 0x20 (code 56) |
| MAF 40 at start, 10 s | Fmem = 0x08, KAM 0x7C8 = 0x10 (code 66) |
| PIP gap 0.15 s at 800 RPM | KAM 0x7C5 = 0x40 (code 14) |
| PIP gap 0.06 s | nothing |

---

## 1. Electrical truth

### 1.1 Module input model (shared by all A/D faults)

- **A/D**: 10-bit, counts = V_pin / V_ref × 1023. **FACT**: 10-bit (signal-characteristics.md, periph.rs:556-559). Channels 13-15 read analog ground (periph.rs comment at `ad_inputs`).
- **A/D reference is VREF (5.0 V nominal).** **INFERENCE (strong)**: A9L corrects only the absolute-voltage inputs, MAF and VPWR/KeyPwr, by VCAL (a fixed internal 2.5 V read on ch1) (**FACT**, engine-sim-a9l.md §6.2, §6.4, 0x3c01-3c50). The ratiometric ones (TP, EVP, ECT, ACT) are used raw (§6.1, §6.3). That pattern only makes sense if the A/D reference is the same VREF that feeds the 3-wire sensors and the thermistor pull-ups. Consequence for faults:
  - VREF drift does not move ratiometric counts;
  - it moves MAF, VPWR, HEGO and VCAL counts by 5.0/VREF;
  - VCAL then corrects MAF and VPWR but not HEGO.
- **Thermistor bias**: **FACT** (technical-notes.md §6.4): "NTC thermistors to SIG RTN; pulled up inside EEC (often toward VREF)". The bias resistor value for A9L is **UNKNOWN**: it is not in the corpus. It is not needed for open, short or stuck faults. It is needed only for a series-resistance fault (corroded connector), so it becomes a parameter with a placeholder default shown as UNKNOWN. **INFERENCE**: it can be derived from the A9L table at 0x8DB0 plus a Ford thermistor R-T table, but that R-T table is not in the corpus.
- **Input protection / short to 12 V**: **INFERENCE**: a series resistor and a clamp to the 5 V rail, so a 12 V short reads full scale (1023). Whether the clamp current lifts VREF (and so moves every absolute channel) is **UNKNOWN**: it becomes a parameter, `backfeed`, off by default. signal-characteristics.md: VREF "do not short to B+".
- **An open signal wire floats to the module's input bias, which is UNKNOWN** for every class except thermistors (pull-up to VREF, so open reads high).
  - Make `open_bias_v` a per-class parameter shown as UNKNOWN in responses. Defaults: thermistor 5.0 V (FACT-based), 3-wire and switch inputs 0 V, HEGO 0.45 V (INFERENCE / UNKNOWN).
  - For the codes, the exact count only matters relative to the limits. Anything above 935 counts behaves the same for ECT and ACT, and anything above 990 for TP (limits FACT, engine-sim-a9l.md §6.1, §6.3).
- **A 3-wire sensor has three different "opens"**:
  - signal wire open: reads `open_bias_v`;
  - VREF feed open: the wiper reads SIG RTN, so 0 V (INFERENCE);
  - SIG RTN open: the wiper reads VREF, so 5 V (INFERENCE).

  The fault kind carries `wire: signal | vref | return`.

### 1.2 Failure-mode and code mechanics in A9L (FACT, listing)

- **`Chk_Sensors` (732e)** runs the continuous checks. It returns if `Vip_enable` = 0. It also returns before the sensor checks when `Cranking` = 1 unless wiggle mode is on (73a0-73a6). Each check is `Compare(a,b)`, which flags an error if [a] > [b] unsigned (797a-797d). The result goes to `updTCodes` (76e0).
- **`updTCodes(arg1, arg2, arg3)`**:
  - arg1 low 3 bits pick the KAM byte 0x7C4 + n; arg1 >> 3, minus 1, is the `Fmem_monitor` (0x382) bit; arg2 is the KAM bit mask; arg3 is the filter index.
  - Filter: counter [0x1AA + idx] += [0x8F31 + idx] per failing pass, clamped at 255. It sets the KAM bit and the monitor bit when the counter reaches the threshold [0x8F1B + idx] (≥ or >, see below).
  - On a clean pass the counter decrements by 1, and the monitor bit clears when the counter falls below (threshold − Filhys 5) (0x8F59). The KAM bit stays.
  - **FACT (ROM bytes read)**, threshold/increment by filter index:

    | Filter | Threshold / increment |
    |---|---|
    | PIP 14, BP 22, EGO1 41, EGO2 91 (idx 0x12), ECT, ACT, TP (both sides), FPM 95/96 | 200/100 |
    | MAF 56/66 | 200/20 |
    | IDM 18 (idx 0x15) | 200/50 |
    | Continuous 87 (idx 0x11) | 200/255 (one pass) |
    | Indices 2, 4, 6 (EGR/VSS group) | threshold 254 |

  - Whether the set test is ≥ or > the threshold was not settled from the opcode (`cmpb R3a,R30; jc` at 7761). So it is 2 or 3 passes at 200/100.
  - **INFERENCE: 3 passes (strictly greater).** Measured: the TP counter read 200 with Fmem still 0 at 50 ms, then 255 with Fmem set at 100 ms. The 50 ms read could have landed mid-pass.
  - **Cadence: INFERENCE about ≤ 25 ms per pass**, since two passes fit within 50 ms (measured counter 0 → 200). The settled latch time for a 200/100 filter is therefore 30-50 ms (measured).
  - **Start-up gate: UNKNOWN cause.** With the fault present from the first PIP, nothing latched for 4.0-4.25 s.
- **`upd_flflg` (7677-7692)** maps monitor bits to `Fmem_flags` (0xC5):

  | Monitor bits | Fmem_flags bit |
  |---|---|
  | 0-1 (ACT) | Afmflag 0x20 |
  | 2-3 (ECT) | Cfmflag 0x80 |
  | 4-5 (EGR) | Efmflag 0x40 |
  | 6-7 (TP) | Tfmflag 0x10 |
  | 8-9 (MAF) | Mfmflag 0x08 |
  | 10 (BP) | Bfmflag 0x02 |

  KOER step 0 posts **98** if `Fmem_flags & 0xB8` (ECT, ACT, TP or MAF) is set (engine-sim-a9l.md §8.2).
- **KAM bit to code table at 0x7143** (scanned MSB first; FACT, 70d3-70f4 plus the ROM bytes):

  | KAM byte | b7 | b6 | b5 | b4 | b3 | b2 | b1 | b0 |
  |---|---|---|---|---|---|---|---|---|
  | 0x7C4 | 51 | 54 | 61 | 64 | 53 | – | 63 | 87 |
  | 0x7C5 | – | 14 | 18 | – | 22 | 91 | 41 | – |
  | 0x7C6 | 31 | 32 | 33 | 34 | 35 | – | – | – |
  | 0x7C7 | 29 | – | – | – | – | – | – | – |
  | 0x7C8 | 95 | 96 | 56 | 66 | 67 | – | – | – |

  The routine layer can therefore read Continuous Memory directly, without running KOEO (`expect stored 51`, §2.5).
- **Listing comment errors**: the comment at 73b1 calls the `Ectmin > ECT_Raw` check "ECT open". It is the grounded check: code 61, monitor bit 2, which matches 779a ("bit 2 set = ECT grounded"). The 7a00 comment calls code 81 "Idle Air Control"; its mask is R47 bit 4, which the header names `Iac`, "Air management". FACT: both read from the operands.

### 1.3 Inputs: what each fault does, per signal (A9L)

Counts are 10-bit. "KOEO" is the hard code from Test1/Test2 (7870-7942). "Cont." is the Continuous Memory code from `Chk_Sensors`. "Inline" is the immediate substitution.

| Signal (pin, class) | Valid (FACT) | Open | Short to ground | Short to 12 V | Short to VREF | In range but wrong | Notes |
|---|---|---|---|---|---|---|---|
| **ECT** (ad 8, thermistor; raw 0x112, value 0xB0) | 40-935; KOEO window 63-717 (hsi-sti-sto.md §4.5); KOER 63-235 | Pull-up to VREF, ≈1023 (exact UNKNOWN, any > 935 equivalent). KOEO **51** (measured), cont. **51** (measured), Cfmflag; inline: ECT filtered toward ACT (0xB0 98 → 83 in 0.3 s, measured), else 150 °F [0x9428] (§6.1) | 0. KOEO **61** (measured), cont. 61 (KAM 0x7C4 b5), Cfmflag, inline as for open | ≈1023 (clamp INFERENCE), same as open | 1023, same as open: indistinguishable at the pin | Out of KOEO window: **21** (ChkRngeTC 7886). Inside it, no rationality check found (UNKNOWN); effects are wrong fuel/spark/closed-loop timers (Tcstrt) | Series-resistance fault needs the UNKNOWN bias resistor |
| **ACT** (ad 9, thermistor) | 40-935; KOEO 63-717 | KOEO **54** (measured), cont. 54, Afmflag; inline: ACT := ECT or [0x9427] (§6.1) | **64** (CompareTC 78d7) | as open | as open | **24** out of window (78ea) | |
| **TP** (ad 7, 3-wire on VREF) | 40-990; KOEO 100-250 | signal: bias (UNKNOWN); VREF wire: 0 → 63; return wire: 1023 → 53 | 0. KOEO **63** (measured); running: Tfmflag, cont. 63, TP := TPS_Min (3942-3965, measured 0x2C00) | 1023 → **53** | 1020 → **53** (measured) | **23** out of KOEO window (795a); running: no code (UNKNOWN: no TP-vs-MAF rationality found); idle/WOT/accel-enrichment states wrong (§6.3) | Measured: TP := TPS_Min within 10 ms; settled, a ≤ 30 ms glitch latches nothing and ≥ 50 ms latches 63 |
| **MAF** (ad 6, 0-5 V absolute, VCAL-scaled; INFERENCE: powered from VPWR) | ≥ 75 counts running; ≤ 980 below 4500 RPM | bias (UNKNOWN); if < 75 → 66 | 0 → cont. **66** (measured with 40), Mfmflag, load from RPM/TP (Imfmflg, §6.2) | 1023 → cont. **56** (measured with 1000) | n/a (separate supply) | Gain/offset: silently wrong load and fuel (an "implausible" fault: no code found, UNKNOWN). VCAL 0 forces max airflow (§6.2) | **Not visible at KOEO engine-off**: MAF is converted only in the PIP handler (§6.0; measured MAF_Raw = 0, KOEO 11). KOEO 26/56 (78af-78c9) need PIP |
| **VPWR/KeyPwr** (ad 2, divider 17.9 % INFERENCE, VCAL-scaled) | KOEO ≥ 200 counts (5.5 V) | 0 → **19** | 0 → **19** | clamp (cannot exceed the divided range) | n/a | Volts × 0.02737 per count (FACT §6.4); also moves injector dead time (`INJ_OFFSET`, engine.rs) | Measured: 150 counts → 19 |
| **HEGO1/2** (ad 0xB / 5, 0-1 V, high impedance; stage polarity INFERENCE: `ego_counts`, engine.rs) | rich < 855 counts (FACT §7.1) | bias (UNKNOWN); default 0.45 V | 0 V → lean (1000 counts, inverted stage) → KOER step 6 fails → **41 / 91** | → rich (0) → KOER step 5 fails → **42 / 92** | n/a | Lazy or offset sensor: KOER 41/42; cont. **41/91** only after ≥ 240 s warm, > Vptcnt throttle cycles and < 8 crossings (7452-74dd) | Polarity is INFERENCE, so the codes for ground and B+ swap if the stage is not inverted (`EngineConfig::ego_inverted`) |
| **EVP** (ad 0xC, 3-wire) | closed 60-138 | as TP | low → **32**? | high → **34**? | high | No rise with EVR → **33** (KOER / cont., §9.2) | 32 vs 34 per side is INFERENCE from the comments at 755c/78f9; needs a test |
| **NDS** (ad 0xA, switch on A/D) | 556-951 neutral | bias (UNKNOWN) | < 412 → A3C = 1 → KOEO **79** (7925) | ≥ 952 → in gear → KOEO **67** (791f) | ≥ 952 → 67 | | KOER aborts in gear (§8.1) |
| **OCC** (ad 3), **VCAL** (ad 1), **TAR** (ad 0) | internal | raw targets only | | | | VCAL 0: max airflow; TAR < 654: false accel enrichment (§6.7) | Internal to the module: raw `ad:N` only |
| **BP** (HSI2, frequency; INFERENCE: sensor fed from VREF) | 117-174 Hz, edges ≤ 154 ms apart | no edges → **22** (KOEO 788f-78a8; cont. 7403) | stuck low → 22 | stuck high → 22 | stuck → 22 | Wrong but in-range frequency (e.g. 140 Hz ≈ 23 inHg): no code, wrong altitude spark and fuel (§6.5) | Bfmflag |
| **PIP** (HSI0, Hall via TFI) | 4 per rev; signature 35 % | stuck → no RPM, stall after 0.8 s (§1.5); a dead stop above 500 RPM → **14** | stuck low | stuck high | | Missing pulses: a gap > 90 ms at ≥ 500 RPM → **14** (763d; measured 150 ms → 14, 60 ms → none). Single missing or extra pulses: strategy edge filter (§1.3); RPM effect UNKNOWN until tested. Signature lost (50 % duty): fuel never syncs (FACT, test `without_a_signature_pip_fuel_never_syncs`) | |
| **IDM** (HSI7) | edge ≤ 130 ms at ≥ 500 RPM | → **18** (7659) | → 18 | → 18 | | Extra pulses: UNKNOWN | |
| **VSS** (HSI6) | | no code: 29 disabled on A9L (FACT, Vsssw [0x8ed3] = 0) | | | | wrong frequency: plant/strategy effects only | |
| **CID** (HSI5), **KI** (HSI1) | unused on A9L (FACT §2, §9.1) | no effect | | | | | Negative tests |
| **STI** (HSI3) | | open = normal | ground = self-test requested (KOEO at key-on, KOER when running ≥ 300 RPM) | | | | `sti ground` already exists; as a fault it can be intermittent |
| **FPM** (port 0x0930 b2) | follows the pump | reads 0 → **96** while the pump is on | 0 → 96 | 1 → **95** while the pump is off | | | (hsi-sti-sto.md §4.5) |

**Rails** (target `vref`, `vpwr`, `kapwr`):

| Rail fault | Effect |
|---|---|
| VREF feed open at the harness | TP → 0 (63), EVP → 0 (low code), BP sensor unpowered → no edges (22); thermistors unchanged (internal pull-up). All INFERENCE on the harness topology |
| VREF shorted to ground | All 3-wire and thermistor channels read 0, so 61/64/63 plus 22. What the A/D does with its reference at 0 V is **UNKNOWN**. Model as those channels → 0 and label it |
| VREF drift (e.g. 5.5 V) | Ratiometric channels unchanged; MAF, VPWR, HEGO and VCAL counts × 5.0/VREF; VCAL corrects MAF and VPWR, not HEGO (INFERENCE from §1.1) |
| VPWR low | VPWR channel only. Module brown-out (≈ 8 V, signal-characteristics.md) is out of scope; threshold UNKNOWN |
| KAPWR interrupted | KAM lost at the next key-off → KOEO **15** (FACT, hsi-sti-sto.md §4.5: "a fresh KAM gives 15"). Implement as `key_cycle` clearing KAM while the fault is active |

### 1.4 Outputs: what the load does and what the module can see

The 8061 reads back its own LSO latch, not the pin (periph.rs:292-294). The strategy only learns of an output fault through a sense path that a plant model provides.

| Output (A9L pin, FACT engine.rs `pins`, harness.rs:63-84) | Load open (no current) | Driver shorted / load always on | What A9L can see |
|---|---|---|---|
| Fuel-pump relay (LSO b7) | relay never closes, pump off (plant, INFERENCE) | pump always on (INFERENCE) | OCC unchanged when toggled → KOEO **87** (Test_IO 7a19). FPM: 0 while on → **96**, 1 while off → **95** (KOEO and cont.; §4.5, 7347-7394). Pump secondary open (relay clicks, pump dead): OCC changes, FPM 0 → 96 only |
| EVR (LSO b2, software PWM) | no EGR | EGR always on | KOEO **84** (OpenCChk 7a34, writes 0x80 to Egrdc d3). Plant (INFERENCE): EVP never rises → **33** (KOER / cont. trigger FACT §9.2) |
| CANP (BIDI b1, R47 b1) | | | KOEO **85** (OpenCChk 7a13) |
| AM1 (R47 b3 → ext 0x092F b1) | no upstream air | | KOEO **82** (Test_IO 7a06 mask 0x08); KOER: which of 44/45/46 depends on the step (§8.2); untested, INFERENCE |
| AM2 (R47 b4 → ext 0x092F b2) | | | KOEO **81** (Test_IO 7a00 mask 0x10) |
| ISC (LSO b3, 1 ms delta-sigma) | bypass air at leakage only, idle drops or stalls | high idle | **Not output-checked**: no Test_IO/OpenCChk on LSO b3 in 79f9-7a6b (FACT by absence). Plant effects only (INFERENCE): KOER **12/13** (§8.2) |
| Injectors 1-8 (HSO 6,7,0,1,4,2,3,8) | cylinder unfuelled: bank lean, torque loss | cylinder flooded: bank rich | **No injector monitoring**: no injector code in 0x7143, no HSO in any output check (FACT by absence). Closed loop trims the bank (INFERENCE). KOER cylinder balance would report **n0** (e.g. 30 for cylinder 3), but only after a throttle tip (§8.2 CB row) |
| SPOUT (HSO 5, TFI) | TFI LOS: spark at PIP rise, 10° (signal-characteristics.md; ignition-edis.md E1) | | Not seen directly; IDM continues. INFERENCE: with spark fixed at 10°, the KOER spark test (steps 15-17, needs ≥ 150 RPM rise) fails → **18** (§8.2); untested |
| SAW (HSO 5, EDIS) | EDIS reuses the last SAW, then LOS 10° after N reads (plan E2) | | as SPOUT |
| STO (LSO b5) | no codes on the tool; the module is unaware | MIL/STO stuck on | none |
| Fans (R47 b5/b6) | | | 88/83 checks exist (7a3d-7a69) but did not fire in the clean pass with an OCC model that has no fan term. INFERENCE: disabled on A9L (`Fan_enble`, `Hedfhp`) |

**INFERENCE**: physically, R47 is written whole to BIDI SFR 0x03 and R47 >> 2 to ext 0x092F (25f4-2607). The harness OCC model (0x092F b1/b2 and BIDI b1) and the engine (bidir_out b3/b4) read the same information from different places. The load overlay must cover both (§2.3).

---

## 2. Software design

### 2.1 Why the faults sit at the core read points

- The three run loops are separate, and the UI does not go through `Session`.
- Plants rewrite their inputs continuously:
  - the engine writes every A/D channel every 1 ms (`EngineSim::drive_inputs`, engine.rs:952);
  - `A9lBench` writes OCC and port 0x0930 before every instruction (harness.rs:63-84).

A fault patched into `ad_inputs` at command time is overwritten within a millisecond. A fault applied at the read points survives any plant and any loop, and costs one bit test per conversion or edge. Faults also have to survive `reset`, which rebuilds the `Cpu` (session.rs:929), and `key_cycle`, which keeps `states` (harness.rs:105). So the authoritative `FaultSet` lives beside `Inputs`, and a compiled copy is installed in the periph.

### 2.2 Core types: new `emulator/src/faults.rs` (dependency-free, `Clone`, `PartialEq`)

```rust
pub type FaultId = u32;

/// Where a fault is. Named signals resolve through an IoMap; raw pins need none.
#[derive(Clone, Debug, PartialEq)]
pub enum FaultTarget {
    Signal(String),            // "ect", "tps", "pip", "inj3", "saw", "fp-relay", ... (IoMap)
    Ad(u8),                    // "ad:7"
    Hsi(u8),                   // "hsi:2"
    Hso(u8),                   // "hso:5"   (output: load overlay)
    Lso(u8),                   // "lso:3"   (output)
    Bidi(u8),                  // "bidi:1"  (output)
    Port { addr: u16, bit: Option<u8> }, // "port:0930" / "port:0930.2" (input) or 092F (output)
    Rail(Rail),                // "vref" | "vpwr" | "kapwr"
    Component(Component),      // plant: "coil2", "vr", "thermostat", "inj3-flow", "vacuum-leak"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire { Signal, Vref, Return }

#[derive(Clone, Debug, PartialEq)]
pub enum FaultKind {
    // Wiring (analog and digital inputs)
    Open { wire: Wire },
    ShortGround,
    ShortBattery { volts: f64 },          // default 12.0, clamped at the A/D
    ShortVref,
    // Value (in pin volts for named analog signals; counts only for raw ad:N)
    Stuck,                                // freeze at the value seen when it activates
    Fixed { volts: f64 },
    FixedCounts { counts: u16 },          // raw ad:N only
    Offset { volts: f64 },
    Gain { factor: f64 },
    Noise { volts_pp: f64 },              // uniform, per conversion, seeded
    SeriesResistance { ohms: f64 },       // thermistors; needs the (UNKNOWN) bias resistor
    // Frequency and pulse inputs
    Dropout,                              // no edges; line idles at its bias level
    StuckLevel { high: bool },
    MissingPulses { drop: u32, every: u32 },        // drop `drop` of every `every` pulses
    DropProbability { p: f64 },                     // seeded, per pulse
    ExtraPulses { every: u32, width_us: f64, delay_us: f64 },
    FrequencyScale { factor: f64 },       // generator-driven pins only (BP, VSS, bench PIP)
    // Outputs (what the load receives)
    LoadOpen,                             // no current: load never energised
    DriverShorted,                        // load always energised
    // Rails and components
    RailVolts { volts: f64 },             // VREF drift
    ComponentFailed,                      // coil open, VR lost, pump dead, thermostat stuck...
    Flow { factor: f64 },                 // injector clogged (<1) or leaking (>1)
}

/// When it acts. Times are on the session clock (machine states since load; it does not
/// restart on reset), so a schedule survives reset and key cycle.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    pub from: u64,
    pub until: Option<u64>,
    pub pattern: Pattern,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Continuous,
    Periodic { on: u64, off: u64 },               // states
    Random { slot: u64, p_on: f64 },              // each slot on with p_on, from the seed
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub id: FaultId,
    pub target: FaultTarget,
    pub kind: FaultKind,
    pub schedule: Schedule,
    pub seed: u64,          // always explicit in the log; default = id
    pub label: Option<String>,
    pub origin: Origin,     // Command | Routine(run id) | Ui: routines clear their own
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaultSet { faults: Vec<Fault>, next_id: FaultId }

impl FaultSet {
    pub fn add(&mut self, map: &IoMap, spec: FaultSpec, now: u64, plant: PlantKind) -> Result<&Fault, String>;
    pub fn clear(&mut self, which: Clear) -> Vec<FaultId>;      // id | label | target | all | origin
    pub fn compile(&self, map: &IoMap, clock_base: u64) -> Compiled;
    pub fn status(&self, map: &IoMap, now: u64) -> Vec<FaultStatus>;  // pending/active/expired
}

pub struct Compiled { pub pins: PinFaults, pub loads: LoadFaults, pub plant: PlantFaults }

/// One shared spec parser for the session, routines and the UI ("ect open for 2").
pub fn parse_spec(text: &str) -> Result<FaultSpec, String>;
```

**I/O map** (in `faults.rs` until E1's per-strategy plant profile lands, then read from the profile):

```rust
pub struct SignalDef {
    pub name: &'static str, pub aliases: &'static [&'static str],
    pub pin: Pin, pub class: Class, pub source: &'static str,   // e.g. "engine.rs pins::ECT; listing 225f"
    pub expect: &'static [Expect],                              // §1.3 rows, labelled
}
pub enum Pin { Ad(u8), Hsi(u8), Hso(u8), Lso(u8), Bidi(u8), PortIn(u16, u8), PortOut(u16, u8), Rail(Rail) }
pub enum Class {
    Thermistor, Ratiometric3Wire, Absolute { divider: f64, vcal_scaled: bool },
    Hego { inverted: bool }, SwitchAd, Frequency { vref_powered: bool }, Pulse,
    LowSideLoad { occ: bool }, HsoLoad, Internal,
}
pub struct IoMap { pub signals: Vec<SignalDef>, pub vref: f64, pub open_bias_v: ClassBias }
impl IoMap { pub fn a9l() -> IoMap; pub fn generic() -> IoMap /* raw targets only */ }
```

The A9L map comes from `engine::pins` (engine.rs:31-62), `harness::a9l_pins` and §1.3/§1.4:

- inputs: `ect` ad8, `act` ad9, `tps` ad7, `maf` ad6, `vpwr` ad2, `ego1` ad11, `ego2` ad5, `evp` ad12, `nds` ad10, `pip` hsi0, `bp` hsi2, `sti` hsi3, `cid` hsi5, `vss` hsi6, `idm` hsi7, `fpm` port 0930.2;
- outputs: `inj1..inj8` hso 6,7,0,1,4,2,3,8, `spout` hso5, `fp-relay` lso7, `evr` lso2, `isc` lso3, `sto` lso5, `canp` bidi1, `am1` port 092F.1, `am2` port 092F.2.

N-cylinder injectors and the `saw` alias come from E1's profile.

**From volts to counts.** Each named analog fault is evaluated in pin volts and passed through the class transfer:

- linear: counts = V/VREF × 1023;
- HEGO: `engine::ego_counts` (inverted: 1367 − 1137 V);
- VPWR: the divider.

The result is clamped to 0..1023. Raw `ad:N` targets take counts directly.

### 2.3 Periph and bus changes (the pin and load overlays)

```rust
// periph.rs
#[derive(Clone, Default)]
pub struct PinFaults {
    pub ad_mask: u16,
    pub ad: [AdChain; 16],        // small Vec of (Window, AdOp) per channel
    pub hsi_mask: u8,
    pub hsi: [HsiFault; 8],
}
#[derive(Clone)]
pub enum AdOp {
    Force(u16), Affine { mul_q16: i32, add: i32 }, Noise { amp: u16, seed: u64 },
    Hold { captured: Option<u16> }, Thermistor { series_ohms: f64, bias_ohms: f64 },
}
#[derive(Clone, Copy)]
pub struct Window { start: u64, end: u64, period: u64, on: u64, slot: u64, p_on_q32: u32, seed: u64 }
impl Window { #[inline] pub fn active(&self, s: u64) -> bool { /* pure function of s */ } }

#[derive(Clone, Default)]
pub struct HsiFault { win: Window, force: Option<bool>, drop: DropRule, extra: Option<ExtraRule>,
                      freq_scale_q16: u32, pulse_n: u64, suppressing: bool }

#[derive(Clone, Default)]
pub struct LoadFaults { pub hso_open: u16, pub hso_on: u16, pub lso_open: u8, pub lso_on: u8,
                        pub bidi_open: u8, pub bidi_on: u8, pub ext: Vec<(u16, u8 /*open*/, u8 /*on*/)>,
                        pub windows: Vec<(Window, LoadBit)> }
```

Integration points:

| Where | Change |
|---|---|
| `Periph` struct (periph.rs:104) | Add `pub pin_faults: PinFaults`, `pub load_faults: LoadFaults`, `hsi_driven: u8`, `pub hso_load_records: [HsoPinRecord; 10]`, `hso_load_pins: u16` |
| A/D sample (periph.rs:559) | `let raw = self.ad_inputs[ch] & 0x3FF; self.ad_result = if ch >= 13 { 0 } else if self.pin_faults.ad_mask >> ch & 1 == 1 { self.pin_faults.ad_apply(ch, raw, self.states) } else { raw };` Noise = `splitmix64(seed ^ ch << 56 ^ states)`, so it is a pure function of time and seed, never of call cadence |
| HSI (periph.rs:398-433, 505-533) | Split pin levels into **driven** (what the harness, plant schedule and generators set) and **seen** (after faults). `set_hsi_pins_at(new_driven, t)`: driven := new; seen := overlay(driven, edges, states); `changed = self.hsi_pins ^ seen`; the rest as today. `run_hsi_generators` (517) toggles `hsi_driven`, not `hsi_pins`, and applies `freq_scale` to `half` while the window is active. `run_hsi_schedule` (505) likewise. Missing pulse: on a driven rising edge the rule says drop, so `suppressing = true` holds the seen bit until the driven falling edge (no polarity inversion). Extra pulse: push `(at+delay, lvl)`, `(at+delay+w, !lvl)` into `hsi_schedule`, marked as fault edges that skip the counters. Clearing a fault recomputes seen from driven: at most one edge, timed now |
| `hsi_pins()` (periph.rs:393) | Keep it as "seen" (SFR 0x0B and the captures). Add `hsi_driven()`. **Callers that merge levels must switch to `hsi_driven()`**: session.rs:1760-1761 and machine.rs:531-532 |
| HSO pins (`set_hso_pin`, periph.rs:617) | After the module record, update `hso_load_records[ch]` with `high_load = (high && !open) \|\| on`. Open: no pulses reach the plant. Shorted: a constant high from activation |
| LSO / BIDI / ext outputs | Accessors `lso_load()`, `bidi_load()`, `ext_load(&Bus, addr)` = `(latch & !open) \| on` for active windows. The latch and SFR readback stay as commanded (periph.rs:292-294) |
| Input ports (bus.rs:92-100, `peek_mem`) | Overlay `(v & !force_mask) \| force_val` for faulted registered ports (FPM `port:0930.2`). `Bus` gets `pub port_faults: Vec<(u16, u8, u8, Window)>` |

`Periph::reset` (periph.rs:243) leaves `pin_faults` and `load_faults` alone: the wiring is outside the chip, like generators.

**Window boundaries must fire on time, not only on edges.** HSI seen levels and the load records are otherwise recomputed only when a driven or module edge arrives. Without a fix, these would never take effect on time:

- `fault sti short-ground at 5` on a static pin;
- a stuck level on a stopped PIP;
- `DriverShorted` on an idle injector;
- `LoadOpen` starting mid-pulse.

So `PinFaults`/`LoadFaults` keep `next_boundary: u64`, the earliest start, end or on/off change of any window. `tick` (periph.rs:538) checks `self.states >= next_boundary`, then:

- re-evaluates the seen HSI levels through `set_hsi_pins_at` with `timer_at(boundary)`, so the capture is tagged at the boundary;
- re-evaluates the load pins (`set_hso_pin`-style load update at `boundary`);
- recomputes the next boundary.

Random patterns have a boundary at every slot. This costs one compare per tick.

**Runtime state survives reinstall.** These fields are state, not configuration:

- `Hold.captured`;
- the HSI `pulse_n` and `suppressing`;
- the extra-pulse phase.

They live in a `FaultRuntime` map keyed by fault id inside `Periph`. `install(compiled)` replaces the configuration and keeps the runtime entries whose id is still present; it drops the rest. A reinstall (`fault_add`, `set_plant`, `after_power` on key cycle) therefore does not re-capture a stuck value or emit a spurious edge mid-pulse. After `reset`, the `Periph` is new and the runtime starts empty: a stuck value re-captures at the first conversion. That is the physical meaning of "frozen sensor" after a power-on reset, so it is accepted.

**Plants read the load view.**

- `EngineSim::measure` (engine.rs:715): `p.hso_records[SPOUT]` (718) and `p.hso_records[ch]` for injectors (746) become `p.hso_load_records`. `self.bidi = p.bidir_out` (765) becomes `p.bidi_load()`. `lso_account` (782) and its caller in `update` (engine.rs:998-1000) use `p.lso_load()`.
- `attach` (612) seeds its counters from the load records. E1 rewrites these functions, so this step is "read via `load_*`" in the new ignition/injector code. E2's SAW decode then gets "SAW disconnected" for free.
- `A9lBench::update` (harness.rs:63-84): `lso`, `bidi`, `ext` come from the load view. An open coil then produces no OCC step, giving the KOEO 8x code, and a dead pump gives FPM 0 (96).

**Plant-component faults.**

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlantFaults {
    pub coil_open: u8, pub vr_lost: bool, pub pip_no_signature: bool,
    pub inj_flow: Vec<f64>, pub thermostat: Option<f64 /*stuck opening*/>, pub vacuum_leak: f64,
    pub windows: Vec<(Window, ComponentBit)>,
}
// harness.rs InputModel gains (default no-op):
fn set_plant_faults(&mut self, _f: &PlantFaults) {}
```

- `EngineSim` stores a copy and evaluates the windows at each 1 ms step (engine.rs `step`, 639).
- `pip_no_signature` maps onto the existing `ctl.signature_pip` path (engine.rs:402, 701). It is an input to the scheduler; `ctl` is not overwritten, so clearing restores it.
- E2's `ignition.rs` reads `coil_open` and `vr_lost`.
- A component fault with no engine plant is refused at `add` ("coil2 needs the engine plant").

**Clock.**

- `Session` gains `clock_base: u64`, and `session_now = clock_base + cpu.states`. In `reset` (session.rs:929), add the old `cpu.states` to `clock_base` before the rebuild. `key_cycle` keeps states, so no change is needed there.
- `compile(map, clock_base)` subtracts the base, so periph windows are in `cpu.states`.
- `load` clears the faults: a new image means a new module.
- The UI `Machine` does the same with its `generation` rebase (machine.rs:398-418).

### 2.4 Session / API (agents and LLMs, via `eec-bench` JSON)

New `Command` variants (session.rs:230), with `to_value` (313), `changes_state` (433), `name` (472) and dispatch (793):

```rust
FaultAdd { spec: FaultSpecValue },          // structured fields, or {"spec":"ect open for 2"}
FaultClear { which: Clear },                // {"id":3} | {"label":"x"} | {"target":"ect"} | {"all":true}
Faults,                                     // read-only: list with status
FaultTargets,                               // read-only: IoMap with classes, kinds allowed, expectations
```

- `FaultAdd` and `FaultClear` change state and are logged with every resolved field: absolute `from`/`until` in session states, `seed` and `id`. A replay is then exact even when the user wrote "now" or left the seed out. `Faults` and `FaultTargets` are read-only.
- `State` (session.rs:702) gains `faults: FaultSet`, so snapshots carry it. `Session` gains `clock_base` and `map: IoMap` (chosen at load: A9L, else generic).
- `after_power` (session.rs:1713) and `set_plant` (1180) call `install_faults(st, map, clock_base)`: write `Compiled` into `cpu.bus.periph`/`bus` and call `plant.set_plant_faults`.
- `apply_inputs` (1733) uses `hsi_driven()`.
- `inputs()` (1118) adds:
  - `ad_seen`: per channel, the value a conversion now would give;
  - `hsi_seen` vs `hsi_driven`;
  - `faulted_ad` / `faulted_hsi` masks.
- `engine_status` (1798) adds `faults: [ids]`.
- The `a9l_readings` response gains `fmem_flags` (0xC5) decoded to names, `fmem_monitor` (0x382) and `stored_codes` (the KAM table, §1.2). These are FACT addresses, guarded by `a9l_guard`.
- Bench crate: add `COMMANDS` entries (bench/src/lib.rs:85) with field tables, so `help` documents them, and `parse_command` arms (469). Tests go beside lib.rs:752-769.

Validation (errors are values, as session.rs:27-28 promises):

- unknown target: the error lists names and suggests the nearest;
- kind not valid for the class, e.g. "FrequencyScale applies to generator-driven frequency inputs (bp, vss; pip only without the engine plant)", or "LoadOpen applies to outputs";
- parameters finite and in range (a `check` like `engine::Control::check`, engine.rs:370);
- at most 64 faults; `from` not in the past by more than 0 s; `every ≥ 1`, `drop < every`;
- component targets need the engine plant; A9L names need the A9L map.

Example exchange:

```json
{"cmd":"fault_add","target":"ect","kind":"open","for":20,"label":"ect-wire"}
{"ok":true,"cmd":"fault_add","id":1,"target":"ect","pin":"ad:8","class":"thermistor",
 "effect":{"counts":1023,"note":"pulled up to VREF; any count above 935 behaves the same (limit FACT 0x8eda)"},
 "from_s":12.0,"until_s":32.0,"seed":1,
 "expect":[{"when":"koeo","codes":[51],"label":"FACT 787a, measured"},
           {"when":"continuous","codes":[51],"fmem":"Cfmflag","label":"FACT 73b7/7681, measured; needs Cranking=0"},
           {"when":"inline","effect":"ECT replaced by ACT, else 150 °F","label":"FACT engine-sim §6.1, measured"}]}
{"cmd":"faults"}
{"ok":true,"cmd":"faults","faults":[{"id":1,"target":"ect","kind":"open","status":"active",
 "seen_counts":1023,"module":{"fmem":false,"stored":[]}}]}
```

The `module` field is "module noticed" (FMEM bit, stored code), separate from `status` ("fault present"). An LLM can then poll for the strategy's reaction without knowing addresses.

### 2.5 Routine DSL (routine.rs)

New steps, parsed by the shared `faults::parse_spec` so that a routine cannot set what the command refuses (the same principle as `Control::check`, routine.rs:30-32):

```text
fault ect open                       # until cleared or the routine ends
fault tps short-ground for 2         # seconds
fault tps short-vref at 5 for 10     # starts 5 s from now
fault ect open intermittent 0.2/1.8 for 20     # on/off seconds
fault ect dropouts 30% slot 0.1 seed 7 for 20  # random, seeded
fault maf gain 0.8                   # implausible but in range
fault ego1 offset +0.2V
fault pip missing 1/8                # drop 1 of every 8 PIPs
fault pip extra every 16 width 50us
fault bp frequency x0.85
fault fp-relay open                  # output
fault inj3 open
fault vref open
fault coil2 open                     # component: needs the engine plant
fault ad:8 counts 1023 as f1         # raw target, labelled
clear fault f1 | clear fault ect | clear faults
expect code 51                       # in the latest KOEO stream, either side of the separator
expect code 51 hard | expect code 51 continuous | expect no code 51
expect stored 51                     # A9L KAM bit (Continuous Memory) without running KOEO
expect fmem ect | expect not fmem tp # Fmem_flags bits by name
```

- `Action` (routine.rs:189) gains `Fault(FaultSpec)`, `ClearFaults(Clear)`, `ExpectCode { code, side: Any|Hard|Continuous, present }`, `ExpectStored { code, present }` and `ExpectFmem { which, set }`.
- New `Signal`s (routine.rs:74) for flags: `fmem-ect`, `fmem-act`, `fmem-tp`, `fmem-maf`, `fmem-bp`, `fmem-egr`. These are module-only (`module_only`, routine.rs:130).
- `expect codes` stays an exact match on the latest fast block (routine.rs:745-757). `expect code` is the membership form: hard = before the "10" separator, continuous = after it.
- `RoutineHost` (routine.rs:440) gains:

  ```rust
  fn add_fault(&mut self, spec: &FaultSpec) -> Result<FaultId, String>;
  fn clear_faults(&mut self, which: &Clear) -> Vec<FaultId>;
  fn stored_codes(&mut self) -> Option<Vec<u16>>;   // A9L only
  fn fmem_flags(&self) -> Option<u8>;
  ```

  Three implementors: `BenchHost` (routine.rs:838/866), `Session` (session.rs:1663) and UI `Machine` (machine.rs:730).
- `needs_engine` (routine.rs:766-780) returns true only for component faults. A KOEO fault routine must run on the bench.
- `RoutineRun::end` clears faults with `Origin::Routine(this run)`, as it releases STI and restores the warm-up rate. `fault … keep` opts out.
- New built-in routines (routine.rs:50-60 `BUILTIN`):
  - `fault-ect-open.routine` (KOEO 51);
  - `fault-tps-ground.routine` (running: a 20 ms glitch, substitution only; then 0.2 s, FMEM and stored 63);
  - `fault-pip-dropout.routine`;
  - `fault-fuel-pump.routine`;
  - `fault-injector.routine`.

### 2.6 UI (emulator/ui)

- **`Machine`** (machine.rs:293) gains:
  - `faults: FaultSet`, `clock_base` and the IoMap from `labels`;
  - `install_faults()` called from `after_swap` (398) and `apply_inputs` (492), using `hsi_driven()` at machine.rs:531;
  - `add_fault`/`clear_faults`, which call the same core `FaultSet::add`/`parse_spec`, so there is no second validator.

  Longer term the UI should drive a `Session` (see open questions).
- **Faults view**: a tab in the Instruments window, beside the dashboard (instruments.rs; view selection near `Sel` at 26 and `render` at 164), mirrored as a bottom tab (panels/bottom.rs:26 `TabBar`).
  - List rows: id, target → pin, kind, schedule, a **status** chip (pending/active/expired) and a **module** chip (FMEM bit, stored code, from `a9l_readings`). Clear and "clear all" buttons.
  - Add form: a target picker grouped Inputs / Outputs / Rails / Components (from `FaultTargets`); a kind picker filtered by class; parameters; schedule.
  - Presets: ECT open, TPS short to ground, PIP dropout, fuel-pump relay open, injector 3 open, VREF lost. Also a free-text spec box using `parse_spec`.
- **Gauge badges**: `Gauge` (gauge.rs:10) gains `badge: Option<(String, u32)>`. Amber "FAULT" means a fault is active on a signal behind the gauge. Red "FMEM" means the module flagged it. The mapping in `render_dash` (instruments.rs:223-247): Coolant ← ect; Volts ← vpwr; Load ← maf, tps; RPM ← pip; Spark ← spout/saw, idm; AFR ← inj*, ego*.
- **Lamps**: add "FMEM" (any of 0xB8) and "FAULTS n" to the lamp row (instruments.rs:249-255).
- The engine panel (panels/engine.rs:67) gets a compact "faults on this engine" strip, where E1-E3 wanted fault switches.

### 2.7 How the EDIS branch's faults fit

| ignition-edis.md fault | General fault |
|---|---|
| SAW or SPOUT disconnected | `fault saw open` / `fault spout open`: `LoadOpen` on the profile's HSO channel. The ignition model reads `hso_load_records`, so the LOS logic of E1/E2 triggers unchanged |
| Coil n open | `Component(Coil(n))` `ComponentFailed`: no spark, no IDM pulse for that pair (E2 table "Per-coil open fault") |
| VR lost | `Component(Vr)` `ComponentFailed`: EDIS sees no 36-1, so no PIP |
| "fault switches as engine settings" (plan §UI) | Drop this. The `engine` command does not grow fault fields; the engine panel's switches call `fault_add` / `fault_clear`, so they are logged, replayable and visible to routines |
| N cylinders | `inj1..injN` and `coil1..coilN/2` come from E1's geometry/profile; the IoMap is built from it |

### 2.8 Interface notes for the other two requests (not designed here)

- **Ignition switch** (Off / Acc / On / Start; built on branch `ignition-switch`, `ignition-switch.md`):
  - Faults are wiring and outlive key positions, so they persist through key-off. The power layer (`src/power.rs`, `ModulePower`) clears only the module's RAM outside KAM and its outputs at the off edge, so a fault held outside the module survives a key-off, a brown-out and a key-on.
  - `kapwr` interrupted is applied by the key-off path (KAM lost, then 15).
  - **Brown-out, as built.** `ModulePower` checks the plant's VPWR every slot against `brownout_v`, default `BROWNOUT_V` = 8.0 V (INFERENCE, unsourced: `signal-characteristics.md:50`). It does so only when the strategy has a KAM range (the `key_cycle` capability); without one the module never powers off. Below the threshold the module powers off with `OffCause::Brownout { volts }`, and when VPWR returns it powers up from reset. Whether a real 8061 resets cleanly there is UNKNOWN (hardware). The plant's VPWR is the battery while the key gives VPWR, else 0. A `vpwr` fault is a lower plant VPWR, read at this check. The threshold has no session command yet: tests set it through `Session::power_mut`, unlogged, so a fault command for it would make such runs replayable.
  - **Battery, as built.** The mode-based battery is kept: 10.5 V cranking, 14.2 V charging above 500 RPM, 12.4 V at rest. The one change is that it charges only with the ignition on. The cranking 10.5 V stays above 8 V, so the stock battery never browns the module out.
  - **Deferred to the fault build (this plan)** (ignition-switch D6): the load-dependent battery (starter current against internal resistance and state of charge) and the fuel rail (bleed-down after key-off, pump relay open). Both would move the G3 golden (`tests/ledger_gufb.rs`) and `a9l-config.txt`, and the rail acts in the injector fuel accounting that EDIS E4 rewrites.
  - Start, crank and warm-up phases change when a fault is *noticed*: no `Chk_Sensors` while cranking (§1.2). The phase strip shows an `FMEM` badge from the strategy's failure-mode flags (0x00C5), so the phase and the FMEM indicator already sit together.
- **Xbox controller**: bind preset faults (for example, D-pad or a chord) to the same `fault_add`/`fault_clear` calls. Controller input arrives in wall-clock time, so each command must be stamped with the emulated time at which it was applied. Otherwise a replay is not exact.

---

## 3. Tests

**Unit, `faults.rs` (no ROM):**

1. `Window::active` exact at the `from`, `until`, `on` and `off` boundaries, in states. A `Random` pattern is identical for the same seed and differs for another.
2. Compile per class:
   - ECT open → `Force(1023)`; ground → `Force(0)`;
   - TPS `Open{Vref}` → 0 and `Open{Return}` → 1023;
   - HEGO short to ground → `ego_counts(0.0, true)`;
   - `vref open` → TP 0, EVP 0, BP dropout, ECT/ACT untouched;
   - VREF 5.5 V → MAF, VPWR, HEGO and VCAL scaled by 5.0/5.5, TP unchanged.
3. Validation messages: wrong class, an unknown target with a suggestion, a component without the engine, out-of-range parameters, the 64-fault limit.
4. `parse_spec` round-trips through `Command::to_value` and back.

**Periph (no ROM; beside periph.rs:672 tests):**

5. A/D overlay beats the plant: a model writes 512 before every instruction, a fault forces 1023, and the conversion is 1023. After clearing, the next conversion is 512, with no residue in `ad_inputs`.
6. `MissingPulses{1,8}` on a square wave: 7 of every 8 pulses are captured. Each dropped pulse is a whole pulse (seen level never inverted), and timer tags match the generator edges.
7. `ExtraPulses`: the glitch captures at the exact timer tags; extra pulses are not counted as pulses.
8. `StuckLevel` on a running generator, then clear: one edge, and the generator phase is unchanged (compare against `retune_keeps_the_phase…`, periph.rs:791).
9. Load overlay: `hso:6` open. The module `hso_records[6].sets` counts and `hso_load_records[6].sets` does not. `DriverShorted` gives a constant high.
10. Noise determinism: the same seed gives an identical `ad_result` sequence over 10^5 conversions; changing the seed or the fault start changes it.
11. Faults survive `Periph::reset`.
11a. Boundaries fire on time: `sti short-ground at 1 for 2` on a static pin gives exactly two HSI3 edges, tagged with the timer at 1.0 s and 3.0 s. `LoadOpen` starting mid-injector-pulse closes the load record at the boundary.
11b. Reinstall keeps runtime: a `stuck` ECT captured at 300 counts stays 300 across a `fault_add` of an unrelated fault and across a key cycle (`after_power`), while the plant moves ECT.

**A9L integration (new `tests/faults_a9l.rs`, using the KAM-prerun pattern of tests/a9l_koeo.rs:26):**

12. **ECT open, KOEO**, through the fault layer:
    - with the bench plant: fast block `[51,10,11]` (measured today via `set_ad`);
    - with the engine plant stopped, which owns ch8: same result, proving the overlay beats the plant.
13. ECT short to ground → `[61,10,11]`; ACT open → `[54,10,11]`; TPS short to VREF → `[53,10,11]`; VPWR low → `[19,10,11]` (all measured).
14. **ECT open while running** (engine plant, warm idle):
    - within 10 s, `fmem_flags & 0x80`, KAM 0x7C4 b7, and 0xB0 equals the ACT-derived value;
    - clear: Fmem clears within 5 s and KAM is kept;
    - **stop through a spin-down** (`stop`, not a dead PIP, so no 14), key cycle, KOEO → `[11,10,51]`.
15. ECT open key-on engine-off for 30 s: 0xB0 follows ACT; Fmem_flags = 0 and KAM clean (measured). This documents the "no continuous checks while cranking" rule.
16. **TPS short to ground**:
    - KOEO → `[63,10,11]`;
    - settled, from 300 counts: within 10 ms, TP (0xAA) = TPS_Min (measured);
    - settled `for 0.02` → no Tfmflag and no stored 63; `for 0.1` → Tfmflag and stored 63 (measured: ≤ 30 ms nothing, ≥ 50 ms latched). Assert at these margins, not at the 30-50 ms edge;
    - from engine start (fault already present when the PIP starts): no Tfmflag for the first 4.0 s; latched by 4.25 s (measured start-up gate). This guards the cause, which is UNKNOWN.
17. MAF, any fault, KOEO engine off → `[11,10,11]` (FACT negative). Running: short to ground → stored 66; B+ → stored 56 (measured with `set_ad`, fault present from engine start; latched within 10 s).
18. **PIP missing pulses**:
    - `pip dropout for 0.15` at 800 RPM → stored 14; `for 0.06` → nothing (measured with `set_pip_rpm`);
    - `pip missing 1/8` with the engine plant: record RPM (0xAE), `synced` and stall. The expectation is UNKNOWN, so the first run sets it, labelled.
19. **Injector 3 open** (engine plant, warm closed-loop idle): no stored code, no FMEM and KOEO `[11,10,11]` (the strategy cannot see it). The plant shows bank-1 λ lean and lower torque; `lambse`/closed-loop correction moves (INFERENCE, asserted as a direction only).
20. Fuel-pump relay open → KOEO list contains 87 and/or 96. Driver shorted → contains 95 and/or 87. Membership asserts, because the order is detection order (FACT 6f93) but untested.
21. EVR open → 84; CANP open → 85; AM1 → 82; AM2 → 81 (FACT masks; first runs confirm). Test EVP low and high to settle 32 vs 34.
22. IDM dropout `for 0.2` at ≥ 500 RPM → stored 18. BP dropout → KOEO 22 and stored 22. CID or KI faults → no change (negative).
23. **Determinism**:
    - snapshot; add intermittent, random and noise faults on ECT, PIP and MAF; run 20 s; record a RAM hash and the codes;
    - restore and rerun: identical;
    - replay the command log into a fresh session: identical;
    - repeat with a `reset` and a `key_cycle` in the middle: faults survive, schedules stay anchored to the session clock, results identical.
24. Plant change (`plant bench` → `engine`) reinstalls faults. `inputs` shows `ad` vs `ad_seen` and `hsi_driven` vs `hsi_seen`.
25. Routines:
    - parse errors for bad specs;
    - `fault` lines do not require the engine, `fault coil2 open` does;
    - routine-added faults are cleared at the end, but not with `keep`;
    - `expect code 51 continuous`, `expect stored 51`, `expect fmem ect`.
26. UI parity (ui machine.rs tests, about 1009): the same ECT-open KOEO through `Machine` gives the same blocks as through `Session`.
27. Bench JSON: parse and help tests for `fault_add`, `fault_clear`, `faults` and `fault_targets` (bench/src/lib.rs:752-769 pattern), including unknown-field suggestions.
28. EDIS (after E2): `fault saw open` → LOS at 10° after N reads, IDM continues; `fault coil2 open` → no IDM for that coil; `fault vr open` → no PIP.

---

## 4. Open questions

1. **A/D reference = VREF?** INFERENCE from the VCAL pattern. It decides what VREF drift and VREF-to-ground do to the counts. It also decides whether "VREF shorted to ground" collapses every conversion.
2. **Input bias of an open signal wire** for 3-wire sensors, HEGO, NDS and MAF: UNKNOWN. The defaults are labelled; a hardware measurement or schematic would settle them.
3. **Thermistor bias resistor on A9L** (needed only for series-resistance faults): UNKNOWN. A Ford R-T table would allow a derivation.
4. **Short to 12 V**: is it clamped only, or does it back-feed VREF?
5. **`Chk_Sensors` cadence and the start-up gate.**
   - Settled, a 200/100 filter latched between 30 and 50 ms, so passes are about ≤ 25 ms apart (INFERENCE). The task period should be read from the tasklist at 2151.
   - With the fault present from the first PIP, nothing latched for about 4 s. Candidates are a run timer (Atmr1, "seconds since exiting crank"), `Vip_enable`, or a filter reset at the crank-to-run change. UNKNOWN.
   - Also settle 2 vs 3 passes (≥ or > at 7761).
6. **EVP**: does low give 32 and high give 34 (ChkSensor argument order at 755c/78f9)? To be settled by test 21.
7. Does KOER stop at the first failing step, or post several codes?
8. The strategy's PIP edge filter against single missing or extra pulses (engine-sim-a9l.md §1.3): what RPM and sync do.
9. Should faults persist across `load`? Proposal: no (a new module); yes across reset and key cycle.
10. **The UI does not use `Session`.** The faults stay consistent only because both front ends call `faults.rs`. Moving the UI onto `Session` would remove the duplicated `Inputs`/plant logic (session.rs:637 vs machine.rs:106).
11. Fans (83/88) are assumed disabled on A9L from the clean pass. Read `Fan_enble` [Rf6+74] and `Hedfhp` [Rf6+75] to confirm.
12. **Timing with E1.** Until E1's plant profile lands, the A9L IoMap is Rust-side, and the HSO load-view plumbing has to follow E1's rewrite of `measure`. Agree with that branch that the ignition and injector code reads `hso_load_records`.
13. The gamepad and UI clicks are wall-clock events. Stamp them with session time in the log so a replay is exact (§2.8).

## 5. Suggested phases

| Phase | Content |
|---|---|
| F1 | `faults.rs` types, IoMap::a9l, compile, `parse_spec`; periph A/D and HSI overlay (driven/seen split); bus port overlay; unit and periph tests 1-11b |
| F2 | Session commands, clock base, install on power/plant, bench JSON and help; A9L tests 12-18, 22-24, 27 |
| F3 | Load overlay plus plant readers (engine `measure`, `A9lBench`), `PlantFaults`; tests 19-21. Coordinate with E1 |
| F4 | Routine steps, host trait, built-in fault routines; test 25 |
| F5 | UI Faults view, gauge badges, lamps, `Machine` integration; test 26 |
| F6 | EDIS targets once E2 lands; test 28 |
