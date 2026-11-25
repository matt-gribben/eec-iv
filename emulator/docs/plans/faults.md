# Fault-injection layer: design report

**Status:** design; not implemented. First written 2026-11-19 at `9a59d46`. Re-baselined 2026-11-22 against main `3452c32`, and extended with engine hardware faults (§1.5), module (ECU component) faults (§1.6) and ignition coil faults (§1.7). The build waits for the ignition switch (branch `ignition-switch`, read at `281e4aa`) and EDIS E4 S7 (branch `edis-e4`, read at `fa401e2`) to merge; §5 gives the order. What has merged since the first text is in §0.1. Evidence (run scripts, probe output) is in [`evidence/faults/`](./evidence/faults/).

Scope: the fault layer (core, session/API, routines, UI) and the four fault families it carries: wiring and pins, outputs and loads, engine hardware (including ignition coils), and module components. The ignition switch and the Xbox controller come in only as interface notes (§2.8). Paths are relative to `/Users/matthew/Development/Personal/EEC-IV-Stuff`. Line numbers are at main `3452c32` unless a branch and hash are given. Labels: **FACT** (with a file:line, a ROM/listing address, or a measured run), **INFERENCE**, **UNKNOWN** (hardware facts only, each with the measurement that would settle it).

"Measured" means a run of the release `emulator/target/release/eec-bench` on `research/09-calibrations/GUFB/roms/A9L.bin`. Faults were applied with `set_ad`, `set_pip_rpm`, `set_hsi_wave`, `poke_cal` and `write_ram`, so no code was changed.

- The first runs (2026-11-19) are in `evidence/faults/*.jsonl`. Every KOEO run used the bench plant with TP 176, NDS 704, EVP 96, KeyPwr 450, VCAL 512 and TAR 700. It ran 5 s, did a `key_cycle` (KAM kept), grounded STI and ran 60 s.
- "Running" runs used the bench plant, an 800 RPM PIP square wave, a 53.3 Hz IDM wave, ECT 124, ACT 565, MAF 150 and EGO 800. They ran 5 s, did a `key_cycle`, then started the PIP **at once** (`run_ect.jsonl:13-16`, `tpd_2.0.jsonl:13-16`, `tpe.jsonl:13-16`). So "at start" means at power-up, and the PIP and the fault began together. "Settled" means the fault was applied 15 s after the PIP started. The MAF runs were done "at start".
- The 2026-11-22 runs are in `evidence/faults/rebaseline/` (re-runs of the first scripts, the start-up gate, the pass count, EVP), `evidence/faults/engine/` (cylinder balance, `cb*.jsonl`) and `evidence/faults/module/` (P1-P8; `pre.txt` is the common prefix). The ignition coil probes are in `evidence/faults/coils/` (§1.7.6). The binary's mtime is 2026-11-22 02:31; the commit it was built from is UNKNOWN, because another session owns release builds. The probes depend only on ROM behaviour and the 8061 core, which no merge since `9a59d46` changed (INFERENCE). A rebuild from `3452c32` would settle it. P3b and P8 (verifier probes) have scripts but no saved output.
- The first runs still reproduce on that binary (FACT, re-run): base `11 10 11`; ECT open `51 10 11`; TP ground `63 10 11`; VPWR low `19 10 11`; running ECT open gives Fmem 0x80, monitor 0x0008, KAM 0x7C4 = 0x80 and then `11 10 14 51`; a 0.15 s PIP gap gives KAM 0x7C5 = 0x40.

---

## 0. Summary

**Four fault families.**

| Family | Examples | Where it acts | Section |
|---|---|---|---|
| Wiring and pins | ECT open, TP short to ground, PIP missing pulses, VREF drift | pin overlay in the core | §1.1-§1.3 |
| Outputs and loads | fuel-pump relay open, injector driver shorted | load overlay (what each load receives) | §1.4 |
| Engine hardware | ISC sticky or stuck, injector clogged or leaking, low compression, misfire, vacuum leak, stuck thermostat, weak fuel pump | plant (`PlantFaults`) | §1.5 |
| Engine hardware: ignition coils | TFI coil, TFI module (heat cut-out), cap, rotor and leads; EDIS-4/6/8 wasted-spark packs | plant: today's primary gate (`coil_open`) and a new per-cylinder burn gate | §1.7 |
| Module components | bad capacitors, regulator, drivers, ROM/RAM bits, crashes, crystal | their effects at pins, rails, memory and clock; not as circuits | §1.6 |

**Architecture.** One `FaultSet`, owned beside the harness inputs, compiles into four overlays.

1. **Pin overlay (inputs)** inside the core, at the points where the module reads its pins:
   - the A/D sample (`periph.rs:697`);
   - the HSI edge path (`set_hsi_pins_at`, `periph.rs:534`);
   - the external input-port read (`peek_mem`, `bus.rs:186-194`).

   It works the same with the engine plant, the bench plant and no plant, and in every run loop: `harness::run_seconds` (harness.rs:166), `Session::advance` (session.rs:1405), the DCL `Stepper::step_one` (session.rs:936), `BenchHost::run` (routine.rs:980) and the UI's `Machine::run` (ui/src/machine.rs:968). Every loop ends in `Periph::tick` (periph.rs:676) (FACT). On `ignition-switch` (281e4aa), `power::slot` (power.rs:440) wraps all of them and the module-off path ends in `Periph::tick_unpowered` (periph.rs:681), so the overlay must also run there (§2.1).
2. **Load overlay (outputs)**: what each load actually receives (driver output after an open coil or a shorted driver). Plants read this view instead of the raw latches, HSO records and edge rings. The module itself only sees an output fault if a plant model feeds it back (OCC, FPM, or engine behaviour).
3. **Plant faults**: things that are not wiring at the module. EDIS coil open and SAW/SPOUT disconnected already exist as `ignition::Faults` (§2.7). Engine hardware faults (§1.5) join them in `PlantFaults`.
4. **Module overlay**: forced memory bytes (bus), a crash or stopped clock (run loop), a module timebase, and a board limp-home model on the load view (§1.6, §2.3).

**What the strategy does with a fault.** The runs separated three A9L mechanisms, so the UI must show "fault present" separately from "module noticed":

| Mechanism | When | Evidence |
|---|---|---|
| Inline substitution | Next A/D update, even key-on engine-off. TP is replaced outright; ECT goes through the strategy's filter | **FACT (measured)**: TP from 300 counts grounded gives TP (0xAA) = TPS_Min within 10 ms (19200 → 11264). ECT open settled: 0xB0 slides 98 → 83 in 0.3 s toward the ACT value (FilterX). ECT open engine-off ends at 0xB0 = 41 → 82 °F = ACT (565 counts ≈ 80 °F). engine-sim-a9l.md §6.1: "bad ECT uses ACT" |
| Filtered failure-mode flag (`Fmem_flags` 0xC5) + Continuous Memory code (KAM 0x7C4-0x7C8) | Only after `Vip_enable` (4.0 s after power-up) and while not cranking; after a filter of 3 passes, about 20-22 ms apart | **FACT**: `Chk_Sensors` returns while `Vip_enable` = 0 (732e) and while Cranking = 1 (73a0-73a6). `Vip_enable` (R2a bit 2) is set once Putmr's high byte is ≥ 0x10, 4.0 s after power-up (6E51-6E5D). The filter sets on strictly greater than the threshold (7761). Measured: ECT open 30 s key-on engine-off latched nothing (Ra1 = 0x84, Fmem 0, KAM 0). Settled engine: a TP ground of ≤ 30 ms latches nothing, ≥ 50 ms latches Tfmflag and 63. Fault present from power-up: nothing until 4.0-4.25 s; PIP and fault applied 6 s after power-up: latched within 0.3 s (§1.2) |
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
| EVP (ch12) at 0 / 30 / 50 / 200 / 600 / 1023 | KOEO 31 / 31 / 32 / 34 / 34 / 35 (2026-11-22, `rebaseline/evp_*.jsonl`) |
| MAF = 1023, engine off | KOEO `11 10 11`: MAF_Raw (0x124) stays 0, never converted without PIP |
| ECT open while running (settled), 10 s | Fmem_flags = 0x80, Fmem_monitor (0x382) = 0x0008, KAM 0x7C4 = 0x80 (code 51), ECT = ACT value. Healed 5 s later: Fmem 0 and monitor 0, KAM kept |
| …then PIP stopped dead at 800 RPM, key cycle, KOEO | `11 10 14 51`. Code 14 comes from the PIP stopping above 500 RPM, as engine.rs:760-763 says |
| TP grounded at start, 5 s | Fmem = 0x10, monitor = 0x0040, KAM 0x7C4 = 0x02 (63); TP (0xAA) = TPS_Min |
| TP grounded at start for 1, 2, 3 or 4 s, then healed | nothing latched (the `Vip_enable` gate, §1.2) |
| PIP and TP ground applied 6 s after power-up (Putmr 6140, R2a = 0x04) | Fmem 0x10 and KAM 0x7C4 = 0x02 within 0.3 s (`rebaseline/gate_late_pip.jsonl`) |
| TP grounded settled, read every 5 ms | counter 0x1B8 = 100 at +25 ms; 200 at +45 ms with monitor 0; 255 at +65 ms with monitor 0x0040 at that same read (`rebaseline/pass_count.jsonl`) |
| TP grounded settled for 10/20/30 ms vs 50/80/120 ms, then healed | nothing vs KAM 0x7C4 = 0x02 and Fmem 0x10 |
| MAF 1000 at start, 10 s | Fmem = 0x08, KAM 0x7C8 = 0x20 (code 56) |
| MAF 40 at start, 10 s | Fmem = 0x08, KAM 0x7C8 = 0x10 (code 66) |
| PIP gap 0.15 s at 800 RPM | KAM 0x7C5 = 0x40 (code 14) |
| PIP gap 0.06 s | nothing |

Engine and module probes (cylinder balance, ROM and KAM corruption, watchdog, BP as a crystal error) are in §1.5.2 and §1.6.

### 0.1 What has landed since the first text (main `3452c32`)

| Work | Merge | What it gives this plan |
|---|---|---|
| EDIS E1-E3 | `f8a02eb` | `ignition.rs` with `Faults { spark_out_open, coil_open }` (ignition.rs:138-145), already wired as engine-setting fault switches (§2.7). HSO and HSI edge rings (`HsoEdgeRing` periph.rs:111-170; `hso_edges` :289, `hsi_edges` :292). N-cylinder geometry (`EngineGeometry`). `engine::IoMap` from the profile (engine.rs:134-170). No `hso_load_records`. VR lost deferred to E5 |
| Ledger 4a/ext, a9l-def | `5287289`, `8f1fc90`, `f11f35f` | GUFB `[signals]` (ledger.toml:4448-4501, with this plan's names as aliases), `[plant]`/`[plant.inputs]`, `[bench]`, `[self_test]` (`code_table`, `stored_codes`, `vip`), `[phase]` (`fmem`, `vip`). `scalar.fault_thresholds`, `scalar.fault_up_counts`, `scalar.min_pip_period` (ledger.toml:3788-3835). trace-4 §11 (filters) and §12 (OCC limits, fans) |
| Capability gates | ui-polish `7d3a207` and later | `CONSUMERS` (ledger.rs:114-144) and the gate lint (tests/ledger_format.rs:514, :548, :566-645). `a9l_guard` is gone |
| Controller C2 | `9051e87` | One shared apply point, `apply_engine_settings` (session.rs:3037). `Machine::engine_command(s, Origin)` logged with emulated `t_s` (ui/src/machine.rs:693-713). The UI keeps `Machine` (controller.md:3-10) |
| copy-details | `c134783` | Read-only `LookupDetails`/`Undefined` commands; UI shot 46. No effect on fault semantics |
| EP0 | `56f3ac5` | `defs.rs`, `cycle.rs`, `definitions/`. The plant does not read them yet (no `defs::` use in engine.rs or session.rs), so engine faults act on today's model until EP1 |
| PATS docs | `3452c32` | eec-v.md §3.7: `Capability::Pats` (planned), the PATS link on HSI4/HSO 0x0F. INFERENCE: a PATS-link fault becomes a profile-pin target, so the target map must stay profile-driven. Not in A9L scope |

---

## 1. What faults do: wiring, engine and module truth

### 1.1 Module input model (shared by all A/D faults)

- **A/D**: 10-bit, counts = V_pin / V_ref × 1023. **FACT**: 10-bit (signal-characteristics.md; the A/D result in `Periph::tick`, periph.rs:694-697). Channels ≥ 13 read 0 (periph.rs:697). The `ad_inputs` field is at periph.rs:237.
- **A/D reference is VREF (5.0 V nominal).** **INFERENCE (strong)**: A9L corrects only the absolute-voltage inputs, MAF and VPWR/KeyPwr, by VCAL (a fixed internal 2.5 V read on ch1) (**FACT**, engine-sim-a9l.md §6.2, §6.4, 0x3c01-3c50). The ratiometric ones (TP, EVP, ECT, ACT) are used raw (§6.1, §6.3). That pattern only makes sense if the A/D reference is the same VREF that feeds the 3-wire sensors and the thermistor pull-ups. Consequence for faults:
  - VREF drift does not move ratiometric counts;
  - it moves MAF, VPWR, HEGO and VCAL counts by 5.0/VREF;
  - VCAL then corrects MAF and VPWR but not HEGO.
- **Thermistor bias**: **FACT** (technical-notes.md §6.4): "NTC thermistors to SIG RTN; pulled up inside EEC (often toward VREF)". The bias resistor value for A9L is **UNKNOWN** (Q3). It is not needed for open, short or stuck faults. It is needed only for a series-resistance fault (corroded connector), so it becomes a parameter with a placeholder default shown as UNKNOWN. **INFERENCE**: it can be derived from the A9L table at 0x8DB0 plus a Ford thermistor R-T table, but that R-T table is not in the corpus.
- **Input protection / short to 12 V**: **INFERENCE**: a series resistor and a clamp to the 5 V rail, so a 12 V short reads full scale (1023). Whether the clamp current lifts VREF (and so moves every absolute channel) is **UNKNOWN** (Q4): it becomes a parameter, `backfeed`, off by default. signal-characteristics.md: VREF "do not short to B+".
- **An open signal wire floats to the module's input bias, which is UNKNOWN** (Q2) for every class except thermistors (pull-up to VREF, so open reads high).
  - Make `open_bias_v` a per-class parameter shown as UNKNOWN in responses. Defaults: thermistor 5.0 V (FACT-based), 3-wire and switch inputs 0 V, HEGO 0.45 V (INFERENCE / UNKNOWN).
  - For the codes, the exact count only matters relative to the limits. Anything above 935 counts behaves the same for ECT and ACT, and anything above 990 for TP (limits FACT, engine-sim-a9l.md §6.1, §6.3).
- **A 3-wire sensor has three different "opens"**:
  - signal wire open: reads `open_bias_v`;
  - VREF feed open: the wiper reads SIG RTN, so 0 V (INFERENCE);
  - SIG RTN open: the wiper reads VREF, so 5 V (INFERENCE).

  The fault kind carries `wire: signal | vref | return`.

### 1.2 Failure-mode and code mechanics in A9L (FACT, listing)

- **`Chk_Sensors` (732e)** runs the continuous checks. It returns if `Vip_enable` = 0. It also returns before the sensor checks when `Cranking` = 1 unless wiggle mode is on (73a0-73a6). Each check is `Compare(a,b)`, which flags an error if [a] > [b] unsigned (797a-797d). The result goes to `updTCodes` (76e0).
- **Start-up gate = `Vip_enable`** (R2a bit 2; R2a is the ledger's `ram.vip` "VIP_flags" 0x002A, ledger.toml:4204). It is set once the high byte of Putmr (0x134, 1/1024 s) is ≥ 0x10, that is 4.0 s after power-up (6E51-6E5D: `jb B2,R2a; ldw R42,Putmr; cmpb R43,10; jnc; orb R2a,4`). **FACT (listing, measured)**: with PIP and TP ground applied 6 s after power-up (Putmr 6140, R2a = 0x04), Fmem 0x10 and KAM 0x7C4 = 0x02 latched within 0.3 s. So the gate counts from power-up, not from the PIP.
- **`updTCodes(arg1, arg2, arg3)`**:
  - arg1 low 3 bits pick the KAM byte 0x7C4 + n; arg1 >> 3, minus 1, is the `Fmem_monitor` (0x382) bit; arg2 is the KAM bit mask; arg3 is the filter index.
  - Filter: counter [0x1AA + idx] += [0x8F31 + idx] per failing pass, clamped at 255. It sets the KAM bit and the monitor bit when the counter **exceeds** the threshold [0x8F1B + idx].
  - On a clean pass the counter decrements by 1, and the monitor bit clears when the counter falls below (threshold − Filhys 5) (0x8F59). The KAM bit stays.
  - **FACT (ROM bytes read; now ledger entries `scalar.fault_thresholds` 0x8F1B and `scalar.fault_up_counts` 0x8F31, ledger.toml:3805-3835, each with a probe; ROM 0x8F1B starts `c8 c8 fe c8`)**, threshold/increment by filter index:

    | Filter | Threshold / increment |
    |---|---|
    | PIP 14, BP 22, EGO1 41, EGO2 91 (idx 0x12), ECT, ACT, TP (both sides), FPM 95/96 | 200/100 |
    | MAF 56/66 | 200/20 |
    | IDM 18 (idx 0x15) | 200/50 |
    | Continuous 87 (idx 0x11) | 200/255 (one pass) |
    | Indices 2, 4, 6 (EGR/VSS group) | threshold 254 |

  - **Strictly greater, so 3 passes at 200/100 (FACT).** The bytes `98,30,3a` at 7761 compute R3a − R30, and `jc 778d` skips the set when the threshold R3a ≥ the counter R30 (C = 1 means no borrow, cpu.rs:6). R3a = [0x8E5A + i + 0xC1] = the threshold (0x8F1B), and R30 = C14FIL plus the up count (7759). Measured, 5 ms steps after a settled TP ground: counter 100 at +25 ms; 200 at +45 ms with monitor 0; 255 at +65 ms with monitor 0x0040. trace-4 §11 and the ledger's `scalar.fault_thresholds` src (ledger.toml:3815) say "reaches the threshold"; that should say "exceeds".
  - **Cadence: about 20 ms between passes** (this probe). The ledger's `scalar.fault_up_counts` evidence (probe p22) gives 46 passes/s, about 21.5 ms. The settled latch at 200/100 comes 45-65 ms after onset, depending on phase (FACT, measured).
- **`upd_flflg` (7677-7692)** maps monitor bits to `Fmem_flags` (0xC5). FACT from the argument bytes: 7679 `03,00,20`, 767e `0c,00,80`, 7683 `30,00,40`, 7688 `c0,00,10`, 768d `00,04,02`, 7692 `00,03,08`.

  | Monitor bits | Fmem_flags bit |
  |---|---|
  | 0-1 (ACT) | Afmflag 0x20 |
  | 2-3 (ECT) | Cfmflag 0x80 |
  | 4-5 (EVP/PFE, continuous) | Efmflag 0x40 |
  | 6-7 (TP) | Tfmflag 0x10 |
  | 8-9 (MAF) | Mfmflag 0x08 |
  | 10 (BP) | Bfmflag 0x02 |

  - The ledger's `[ram.fmem]` (ledger.toml:4214) records a conflict with ignition-switch.md, which says "b6 Efm (ECT)". The argument bytes settle it in this table's favour: b6 Efmflag is fed by monitor bits 4-5. Efmflag forces `Evp = EVP_Def` (386a, 3881-3885) and blocks the EVP update when Pfehp is set (3851-3865). The ledger label can then become FACT (phase F0).
  - KOER step 0 posts **98** if `Fmem_flags & 0xB8` (ECT, ACT, TP or MAF) is set (engine-sim-a9l.md §8.2).
- **Monitor bit to code.** From KOER step 0 (Sub77, list-2 entry 0; 7c03-7c37): b0 → 64, b1 → 54, b2 → 61, b3 → 51, b6 → 63, b7 → 53, b8 → 66, b9 → 56 (FACT). Step 0 posts nothing for b4/b5. Those are the continuous EVP/PFE checks: `updTCodes` at 758e (args `2a,80,03`: bit 4, KAM byte 2) after `Set_TC(31)`, and at 7596 (`32,08,07`: bit 5) after `Set_TC(35)`, both following `ChkSensor(Fiept,…)` at 757d (FACT; how `Set_TC` hands its code to `updTCodes` was not read). Monitor b10 is set by `updTCodes` at 7405 (args `59,08,01`); by the arg1 rule that is KAM 0x7C5 mask 0x08 = **22** (BP) (INFERENCE from the decode; not traced).
- **KAM bit to code table at 0x7143** (scanned MSB first; FACT, 70d3-70f4 plus the ROM bytes; the ledger's `self_test.code_table`):

  | KAM byte | b7 | b6 | b5 | b4 | b3 | b2 | b1 | b0 |
  |---|---|---|---|---|---|---|---|---|
  | 0x7C4 | 51 | 54 | 61 | 64 | 53 | – | 63 | 87 |
  | 0x7C5 | – | 14 | 18 | – | 22 | 91 | 41 | – |
  | 0x7C6 | 31 | 32 | 33 | 34 | 35 | – | – | – |
  | 0x7C7 | 29 | – | – | – | – | – | – | – |
  | 0x7C8 | 95 | 96 | 56 | 66 | 67 | – | – | – |

  The routine layer can therefore read Continuous Memory directly, without running KOEO (`expect stored 51`, §2.5).
- **KOER posts several codes (FACT, listing).** `SaveTCode` appends to `Serv_code_tab` 0x342, up to 0x13 (19) entries (7bb2-7bbf). Steps continue through `R38++` (7f0e-7f14); for example, Sub85 saves 45 and goes on (7d9f-7da8). Step 0 (Sub77, 7be0) with `Fmem & 0xB8` and Vdisfm = 0 posts 98, then one code per monitor bit, then sets R38 = 0x22 (7bf3-7c3b). 0x22 is the code-output step: Sub40 sets R3a = R38 × 2 (6f50-6f53) over the list-2 base 0x717E (6f07), so 0x22 → Sub99 (8079, "incr R38"), then 0x23 → Sub45 (6f83), which dumps the 0x342 table and posts 11 when it is empty.
- **Listing comment errors** (FACT, read from the operands):
  - 73b1 calls the `Ectmin > ECT_Raw` check "ECT open". It is the grounded check: code 61, monitor bit 2, which matches 779a ("bit 2 set = ECT grounded").
  - 7a00 calls code 81 "Idle Air Control"; its mask is R47 bit 4, which the header names `Iac`, "Air management".
  - 7c2c and 7c32 say "E56/E66 TPS…", but the operands are the MAF codes 56 and 66 (monitor bits 9 and 8).
  - 7764 and 7790 give the pseudo-code `if (R3a > R30)`, which is reversed: the set happens when R30 > R3a.
  - 386a says "use 128 as ACT", but 3881-3885 store `EVP_Def` into `Evp`.

### 1.3 Inputs: what each fault does, per signal (A9L)

In §1.3 and §1.4 cells, bare § numbers (§2, §6.x-§9.x) are engine-sim-a9l.md sections and §4.5 is hsi-sti-sto.md. Counts are 10-bit. "KOEO" is the hard code from Test1/Test2 (7870-7942). "Cont." is the Continuous Memory code from `Chk_Sensors`. "Inline" is the immediate substitution. Names are the ledger's canonical signal names (ledger.toml:4448-4501); this plan's older names are ledger aliases (`tps` → `tp`, `fp-relay` → `fp`, `saw` → `spout`).

| Signal (pin, class) | Valid (FACT) | Open | Short to ground | Short to 12 V | Short to VREF | In range but wrong | Notes |
|---|---|---|---|---|---|---|---|
| **ECT** (ad 8, thermistor; raw 0x112, value 0xB0) | 40-935; KOEO window 63-717 (hsi-sti-sto.md §4.5); KOER 63-235 | Pull-up to VREF, ≈1023 (exact UNKNOWN, any > 935 equivalent). KOEO **51** (measured), cont. **51** (measured), Cfmflag; inline: ECT filtered toward ACT (0xB0 98 → 83 in 0.3 s, measured), else 150 °F [0x9428] (§6.1) | 0. KOEO **61** (measured), cont. 61 (KAM 0x7C4 b5), Cfmflag, inline as for open | ≈1023 (clamp INFERENCE), same as open | 1023, same as open: indistinguishable at the pin | Out of KOEO window: **21** (ChkRngeTC 7886). Inside it, no rationality check found (UNKNOWN); effects are wrong fuel/spark/closed-loop timers (Tcstrt) | Series-resistance fault needs the UNKNOWN bias resistor |
| **ACT** (ad 9, thermistor) | 40-935; KOEO 63-717 | KOEO **54** (measured), cont. 54, Afmflag; inline: ACT := ECT or [0x9427] (§6.1) | **64** (CompareTC 78d7) | as open | as open | **24** out of window (78ea) | |
| **TP** (`tp`, alias `tps`; ad 7, 3-wire on VREF) | 40-990; KOEO 100-250 | signal: bias (UNKNOWN); VREF wire: 0 → 63; return wire: 1023 → 53 | 0. KOEO **63** (measured); running: Tfmflag, cont. 63, TP := TPS_Min (3942-3965, measured 0x2C00) | 1023 → **53** | 1020 → **53** (measured) | **23** out of KOEO window (795a); running: no code (UNKNOWN: no TP-vs-MAF rationality found); idle/WOT/accel-enrichment states wrong (§6.3) | Measured: TP := TPS_Min within 10 ms; settled, a ≤ 30 ms glitch latches nothing and ≥ 50 ms latches 63 |
| **MAF** (ad 6, 0-5 V absolute, VCAL-scaled; INFERENCE: powered from VPWR) | ≥ 75 counts running; ≤ 980 below 4500 RPM | bias (UNKNOWN); if < 75 → 66 | 0 → cont. **66** (measured with 40), Mfmflag, load from RPM/TP (Imfmflg, §6.2) | 1023 → cont. **56** (measured with 1000) | n/a (separate supply) | Gain/offset: silently wrong load and fuel (an "implausible" fault: no code found, UNKNOWN). VCAL 0 forces max airflow (§6.2) | **Not visible at KOEO engine-off**: MAF is converted only in the PIP handler (§6.0; measured MAF_Raw = 0, KOEO 11). KOEO 26/56 (78af-78c9) need PIP |
| **VPWR/KeyPwr** (`vpwr` pin; ad 2, divider: `[plant.inputs] vpwr_volts_per_count` 0.02737, ledger.toml:4548) | KOEO ≥ 200 counts (5.5 V) | 0 → **19** | 0 → **19** | clamp (cannot exceed the divided range) | n/a | Volts × 0.02737 per count (FACT §6.4); also moves injector dead time (`INJ_OFFSET`, engine.rs:175) | Measured: 150 counts → 19. This is the pin fault; the supply the module runs from is the `vpwr` **rail** (Rails table) |
| **HEGO1/2** (ad 0xB / 5, 0-1 V, high impedance; stage polarity INFERENCE: `ego_counts`, engine.rs:200-203, `1367 − 1137·V` clamped 0-1000; `[plant.inputs] ego_inverted`, ledger.toml:4553) | rich < 855 counts (FACT §7.1) | bias (UNKNOWN); default 0.45 V | 0 V → lean (1000 counts, inverted stage) → KOER step 6 fails → **41 / 91** | → rich (0) → KOER step 5 fails → **42 / 92** | n/a | Lazy or offset sensor: KOER 41/42; cont. **41/91** only after ≥ 240 s warm, > Vptcnt throttle cycles and < 8 crossings (7452-74dd) | Polarity is INFERENCE, so the codes for ground and B+ swap if the stage is not inverted (`EngineConfig::ego_inverted`, engine.rs:344) |
| **EVP** (ad 0xC, 3-wire) | closed 60-138 counts (KOEO) | as TP (signal bias UNKNOWN) | **31** (measured 0 and 30 counts) | **35** (measured 1023) | **35** | KOEO: 40 < counts < 60 → **32** (measured 50); 138 < counts < 985 → **34** (measured 200, 600). Continuous: 31 and 35 (monitor b4/b5, Efmflag, §1.2). No rise with EVR → **33** (KOER / cont., §9.2) | FACT (listing, ROM words, measured). KOEO call `ChkSensor` at 78f9, args `16,01,b4,90,b0,90,32,34` through `GetAddr` (798b-79a9). Limits ×64 left-justified: Evpmin 0x8F0A = 40, Vevpll 0x8F0E = 60, Vevphl 0x8F10 = 138, Evpmax 0x8F0C = 985 counts. Logic 7edd-7f02: below 60 → 31 if ≤ 40 else 32; above 138 → 34, or 35 if ≥ 985. Saved only while VIP_flags & 0x62 (7f05). Taken only with Vegrbp = 0 and Pfehp_flg = 0 (78f3-78f6); otherwise 7906 uses Veptll/Eptmin with 34/34. The exact boundaries between probe points are still to run (§4) |
| **NDS** (ad 0xA, switch on A/D) | 556-951 neutral | bias (UNKNOWN) | < 412 → A3C = 1 → KOEO **79** (7925) | ≥ 952 → in gear → KOEO **67** (791f) | ≥ 952 → 67 | | KOER aborts in gear (§8.1) |
| **SCCS** (`sccs`, ad 4; a ledger signal) | | raw targets and class from the ledger | | | | | The plant's `sccs_counts` 690 is INFERENCE. No A9L code traced |
| **OCC** (ad 3), **VCAL** (ad 1), **TAR** (ad 0) | internal | raw targets only | | | | VCAL 0: max airflow; TAR < 654: false accel enrichment (§6.7) | Internal to the module: raw `ad:N` only |
| **BP** (HSI2, frequency; INFERENCE: sensor fed from VREF) | 117-174 Hz, edges ≤ 154 ms apart | no edges → **22** (KOEO 788f-78a8; cont. 7403) | stuck low → 22 | stuck high → 22 | stuck → 22 | Wrong but in-range frequency (e.g. 140 Hz ≈ 23 inHg): no code, wrong altitude spark and fuel (§6.5). Measured: 199 Hz → 22; 127 Hz → no 22 (`module/p7_*`) | Bfmflag |
| **PIP** (HSI0, Hall via TFI) | 4 per rev; signature 35 % | stuck → no RPM, stall after 0.8 s (engine-sim-a9l.md §1.5); a dead stop above 500 RPM → **14** | stuck low | stuck high | | Missing pulses: a gap > 90 ms at ≥ 500 RPM → **14** (763d; measured 150 ms → 14, 60 ms → none). Edge filter FACT: a rising edge < `Min_pip_dly`/4 after the last accepted one is ignored (ledger `scalar.min_pip_period`, 291D-2928; engine-sim-a9l.md §1.3: 961 ticks, 2.306 ms; a high time < 240 ticks, 0.577 ms, is ignored). RPM and sync effect of single missing or extra pulses: ROM-decided, run as test 18. Signature lost (50 % duty): fuel never syncs (FACT, test `without_a_signature_pip_fuel_never_syncs`, tests/engine_a9l.rs:75) | |
| **IDM** (HSI7) | edge ≤ 130 ms at ≥ 500 RPM | → **18** (7659) | → 18 | → 18 | | Extra pulses: run with the IDM generator (test 22) | Continuous 18 needs about 205-240 ms with no rising edge (INFERENCE, §1.7.3). Below 500 RPM the check is skipped and Tslidm zeroed (763b → 7673, FACT), so an engine that stalls gives no 18. A PIP gap > 90 ms sets Idm_bypass (7646): 14, not 18. Coil faults: §1.7 |
| **VSS** (HSI6) | | no signal with the engine at ≥ 1500 RPM → continuous **29** (KAM 0x7C7 b7) | | | | wrong frequency: plant/strategy effects only | **29 is enabled on A9L** (FACT). 74e2 `b3,79,f9,00,42` is long-indexed (odd base byte 0x79, 16-bit offset 0x00F9), so it reads Vsssw at 0x8EDA + 0xF9 = **0x8FD3 = 1**, not 0x8ED3. Then Rpmx4 ≥ Vsmmin [0x8FD0] = 0x1770 (1500 RPM), Vsstmr ≥ Vsstim and Mph_FiltH ≤ Vssmn1 set the error (7528-754c; the Vstype, TRLOAD, load and neutral gates at 74ea-7520 were not re-read). Measured: held at 1500 RPM with 0 mph → 0x7C7 = 0x80; held at 1400 → nothing; 0x8FD3 poked to 0 → nothing (`coils/vss_hold`, `vss_1400`, `vss_off`). engine-sim-a9l.md:182-184, :615 and :634 say the opposite (§4) |
| **CID** (HSI5), **KI** (HSI1) | unused on A9L (FACT §2, §9.1) | no effect | | | | | Negative tests |
| **STI** (HSI3) | | open = normal | ground = self-test requested (KOEO at key-on, KOER when running ≥ 300 RPM) | | | | `sti ground` already exists; as a fault it can be intermittent |
| **FPM** (port 0x0930 b2) | follows the pump | reads 0 → **96** while the pump is on | 0 → 96 | 1 → **95** while the pump is off | | | (hsi-sti-sto.md §4.5) |

**Rails** (target `vref`, `vpwr`, `kapwr`):

| Rail fault | Effect |
|---|---|
| VREF feed open at the harness | TP → 0 (63), EVP → 0 (31), BP sensor unpowered → no edges (22); thermistors unchanged (internal pull-up). All INFERENCE on the harness topology |
| VREF shorted to ground | All 3-wire and thermistor channels read 0, so 61/64/63/31 plus 22. What the A/D does with its reference at 0 V is **UNKNOWN** (Q1). Model as those channels → 0 and label it. **On E7-class boards VREF is the logic 5 V** (FACT: schematic-xsk-e7rf-3458.md:51, J1-26 "tied straight to the regulated +5 V"), so a hard short there is a module-supply fault (`Collapse`, §1.6.4), not a pin fault. Whether A9L's SFI-MA12 board has separate VREF protection is UNKNOWN (Q16) |
| VREF drift (e.g. 5.5 V) | Ratiometric channels unchanged; MAF, VPWR, HEGO and VCAL counts × 5.0/VREF; VCAL corrects MAF and VPWR, not HEGO (INFERENCE from §1.1). Ripple from a dried capacitor is §1.6.4 |
| VPWR low, **pin** fault (`vpwr` ad2) | ad2 counts only: KOEO 19 below 200 counts (measured) |
| VPWR low, **rail** fault (the supply the module runs from) | Brown-out. **Built on `ignition-switch`** (281e4aa, d90e711): `ModulePower::gate` (power.rs:281) browns out when `view.vpwr < brownout_v` (:285); `BROWNOUT_V` = 8.0 (power.rs:34; INFERENCE, signal-characteristics.md:50, unsourced). The engine's `vpwr()` is `state.vbat` while the key supplies VPWR and 0 otherwise (branch engine.rs:1344-1345); it is not ad2. A `vpwr` rail fault reaches that view (§2.8); the ad2 pin fault does not. What A9L does after a dip: §1.6.4 |
| KAPWR interrupted | KAM lost at the next key-off → **continuous 15** at the next KOEO (`11 10 15`), with stored codes and adaptive values cleared (FACT, measured P3 equivalent: `check_KAM` finds the bad signature in the new power cycle, §1.6.2). It is not a hard 15. Implement it on the power layer's off edge (`ModulePower::power_down`, §2.8) and the legacy `key_cycle` callers, while the fault is active |

### 1.4 Outputs: what the load does and what the module can see

The 8061 reads back its own LSO latch, not the pin (`peek_sfr`, periph.rs:421-438: 0x02 → `self.lso` :423, 0x03 BIDI :426, 0x0B HSI :438). The strategy only learns of an output fault through a sense path that a plant model provides.

| Output (A9L pin: ledger `[signals]`; bench model `A9lBench::update`, harness.rs:95-116) | Load open (no current) | Driver shorted / load always on | What A9L can see |
|---|---|---|---|
| Fuel-pump relay (`fp`, LSO b7) | relay never closes, pump off (plant, INFERENCE) | pump always on (INFERENCE) | OCC unchanged when toggled → KOEO **87** (Test_IO 7a19). FPM: 0 while on → **96**, 1 while off → **95** (KOEO and cont.; §4.5, 7347-7394). Pump secondary open (relay clicks, pump dead): OCC changes, FPM 0 → 96 only |
| EVR (LSO b2, software PWM) | no EGR | EGR always on | KOEO **84** (OpenCChk 7a34, writes 0x80 to Egrdc d3). Plant (INFERENCE): EVP never rises → **33** (KOER / cont. trigger FACT §9.2) |
| CANP (BIDI b1, R47 b1) | | | KOEO **85** (OpenCChk 7a13) |
| AM1 (R47 b3) | no upstream air | | KOEO **82** (Test_IO 7a06 mask 0x08); KOER: which of 44/45/46 depends on the step (§8.2); untested, INFERENCE |
| AM2 (R47 b4) | | | KOEO **81** (Test_IO 7a00 mask 0x10) |
| ISC (LSO b3, 1 ms delta-sigma) | bypass air at leakage only, idle drops or stalls | high idle | **Not output-checked**: no Test_IO/OpenCChk on LSO b3 in 79f9-7a6b (FACT by absence). Plant effects only (INFERENCE): KOER **12/13** (§1.5.2) |
| Injectors 1-8 (HSO 6,7,0,1,4,2,3,8) | cylinder unfuelled: bank lean, torque loss | cylinder flooded: bank rich | **No injector monitoring**: no injector code in 0x7143, no HSO in any output check (FACT by absence). Closed loop trims the bank (INFERENCE). KOER cylinder balance reports **n0** (e.g. 30 for cylinder 3) after a throttle tip (§1.5.2) |
| SPOUT (`spout`, alias `saw`; HSO 5) | TFI LOS: spark at PIP rise, 10° (signal-characteristics.md; ignition-edis.md E1). Built as `ctl.faults.spark_out_open` (§2.7) | | Not seen directly; IDM continues. INFERENCE: with spark fixed at 10°, the KOER spark test (steps 15-17, needs ≥ 150 RPM rise) fails → KOER **18** (§1.5.2); untested. This is the KOER spark-test 18, not the continuous IDM 18 (KAM 0x7C5 b5, §1.7.3) |
| STO (LSO b5) | no codes on the tool; the module is unaware | MIL/STO stuck on | none |
| Fans (R47 b5/b6) | | | 88/83 checks exist (7a3d-7a69) but are **disabled on A9L** (FACT): Hedfhp [0x941D] = 0 and Fan_enble [0x941C] = 0 (ROM bytes `00 00`); poking the OCC limit words 0x8F80 and 0x8F88 to 0xFFFF posts nothing (trace-4 §12, run p23) |

**AM1/AM2 sit on two pins at once.** Physically, R47 is written whole to BIDI SFR 0x03 and R47 >> 2 to ext 0x092F (25f4-2607; INFERENCE). The bench OCC model reads 0x092F b1/b2 and BIDI b1; the engine reads `bidir_out` b3/b4. The ledger records this as a conflict: `am1`/`am2` on bidi:3/4 against `am1_port`/`am2_port` on port_out 0x092F.1/.2 (ledger.toml:4488-4494). A named `am1` fault must cover both the BIDI bit and port 0x092F.1 (`am2`: bidi:4 and 0x092F.2) (§2.3).

### 1.5 Engine hardware faults

Faults in the engine's mechanical, hydraulic and air-path hardware: the ISC valve, injectors, cylinders, the air path and exhaust, cooling, fuel supply and knock. They are plant faults (`PlantFaults`, §2.3). They are built in stages against engine-physics.md: first on today's mean-value model (phase **FE**), then given richer models by EP3 (breathing), EP4 (per-event combustion) and EP5 (knock), behind the same `FaultKind` (§5). Ignition coil, module, cap, rotor and lead faults are in §1.7.

#### 1.5.1 What today's plant can and cannot carry (FACT, `emulator/src/engine.rs`)

engine-physics.md §2 and the D6 row in ignition-switch cite older engine.rs lines; for example `physics` is now at :1033.

| Plant path | Today | What it means for engine faults |
|---|---|---|
| Fuel | `measure` (:964-1019) takes each injector's latest pulse, subtracts the dead time (:980), converts it to grams with the two-slope `injector_grams` (:379-382), and adds it to **its bank's** `fuel_step` (:996-999). The dead time is the ROM's own table (`injector_dead_time`, :191 → ledger.rs:767), read at the plant's `vbat` | **Per-cylinder fuel is lost.** A dead injector only leans its bank: λ = bank air ÷ (bank fuel · burned · stoich), :1081-1086. Closed loop then restores bank λ, and torque comes back with it, because torque uses only the mean λ (:1113, :1138). Combustion scales with total air (`air_g_cycle`, :1114), not with fuel. INFERENCE: once closed loop acts, an injector fault becomes nearly invisible. Engine faults need per-cylinder λ |
| Firing | `cyl_spark` holds each cylinder's latest firing, stamped in `apply_ignition` for `s.cyl` only, not the wasted-spark partner (:948-950). `fired` counts slots fresher than `fresh` = max(1.5 cycles, 0.1 s) (:1125, :1127). `f_spark` is the mean efficiency of the latest n/4 firings (at least one; :1128-1129) × fired/n (:1133) | After one missed event the slot is stale from 1.5 cycles after its last firing until the next firing at 2 cycles. Below 1800 RPM (1.5 cycles ≥ 0.1 s) a single miss therefore costs about half its real torque; between 1800 and 2400 RPM less; above 2400 RPM (2 cycles ≤ 0.1 s) nothing (arithmetic on :1125). Occasional misfire cannot be expressed. A dead coil works (`Faults::coil_open`) |
| Idle air | LSO duty, smoothed with τ 0.1 s (:1017), then `area = 0.01 + 0.10·isc_duty + 2.0·throttle^1.5` (:1048) | A valve-position state slots in between duty and area |
| MAF | `meter = cyl_air + manifold filling` (:1059-1062) | The meter sees **all** air. A vacuum leak needs a split between metered and unmetered air |
| Exhaust and EGO | Per-bank λ = air ÷ (fuel · burned · stoich), where `burned` is only the cold-fuel loss (:1080-1086). Per-bank λ ring. Thermactor air multiplies λ by (1 + `air_injection`) when AM1 and AM2 are both on (:1096-1099). Narrowband target 0.45 + 0.4·tanh (:1107), 60 ms lag (:1108) | An exhaust leak upstream of the HEGO can reuse the thermactor path. **λ has no spark term**: a misfire sends no O₂ to the EGO. Measured: every spark dead at 1500 RPM moves λ only 0.864 → 0.886, through fuelling (`coils/tfi_hold.out`). The misfire O₂ term is in §1.7.8 |
| EGR | No gas effect. EVP = 96 + 400·(EVR duty − 0.12) counts, from duty only (:1240) | Only the EVP side of an EGR fault can be modelled today |
| Coolant | `s.thermostat` is computed from ECT on every step (:1193) | A stuck thermostat overrides one variable |
| Battery | Mode-based target (:1204-1210) | Battery under load is handed to this plan by ignition-switch D6. Because the plant uses the ROM's own dead-time table, a low battery gives **no** λ error today (§1.5.3, fuel supply) |
| Crank | PIP and spark come from a uniform crank at `s.rpm` | No per-event crank speed. Firing-frequency ripple and misfire detection need EP4 |

#### 1.5.2 What A9L does in response (traced)

Listing `emulator/testdata/A9L_lst.txt`; ROM `research/09-calibrations/GUFB/roms/A9L.bin`. Decode note (FACT): the cal base R78 = 0x8EDA and indexed offsets are signed bytes, so [R78+0xD8] = 0x8EB2 (Vnmin) and [R78+0x18] = 0x8EF2 (Vcbpct). GetWord (7E3B) compares the 1/8 s byte timer R18 against **one byte** (`cmpb` at 7E44), so a "word" label read through GetWord means its low byte.

**Idle speed control and its KAM values.**

- Cited (a9l-tables-and-idle.md §6.5 and line 46): the loop is integral only on air (`Ipsibr`), with a ±25 RPM dead band, clamped to ±1638 = ±0.40 lb/min (Psibrm/Psibrn loaded at 5DB9/5DBD; units 1/4096 lb/min). A fast spark term, `Spkmul`, multiplies closed-throttle spark /128. Its 62/128 and 124/128 end points (fn92F2) were not re-read.
- **KAM learning (FACT, 5E4E-5EC3).** Gates: R1e = 1, that is Iscflg mode 1 (5E4E); Isctmr ≥ Updisc [9046] = 1 (5E5B); Hcamfg = 0 (5E5D); Ipsibr ≠ 0 (5E67); Kam_error = 0 (5E69); R1c ≥ Updatm [9047] = 3, "ISC KAM Update Rate" (5E78-5E7F). Each pass moves one count from Ipsibr into `KAM_isc[Isflag]` (0x7E4 + 2·Isflag), keeps the KIsksum checksum at 0x7EC in step, and clamps KAM to Psibrn [0x902C] = −1638 and Psibrm [0x902A] = +1638. Mode 1 means closed throttle, neutral, stopped, Daspot = 0 and RPM ≤ desired + Rpmctl (150 RPM) (a9l-tables-and-idle.md:590).
- **Consequence (INFERENCE, a9l-tables-and-idle.md:591).** A fault that holds RPM more than 150 above target keeps Iscflg = 2, for example an ISC stuck open or a large vacuum leak: the integral runs, but **nothing is learned into KAM**. A fault that pulls RPM low is learned, up to +1638.
- Throttle-plate leak (FACT, 5CE1): the strategy subtracts Ithbma [0x902E] = 0x08CD = 0.55 lb/min before fn9256. Below 10 % duty fn9256 asks for no air (cited, a9l-tables-and-idle.md §6.4); the plant's area (:1048) has no such dead zone.

**Adaptive fuel and closed loop per bank.**

- 90 cells per bank (0x9E00 map, Load rows × RPM columns, row 8 = idle by Isflag), KAM 0x0704 (bank 1) and 0x075A (bank 2). Kamrf = cell + 128, 256 = ×1.0. Limits Adp_ctl_min [0x9AEE] = 97 and Adp_ctl_max [0x9AEF] = 159, so ×0.879 to ×1.121. Rows 0-1 borrow idle cell 82 (row 8, column 2), so idle and light-load faults share one learned value (FACT, trace-2.md B12 and line 78).
- Clamp_Lamda 44FE (FACT): Lambse is clamped to Lammin [0x9AA4] λ 0.75 and Lammax [0x9AA2] λ 1.30. Total fuel authority is about ×0.68 to ×1.49 (INFERENCE, arithmetic). Beyond that, the bank's EGO stops switching.
- Continuous **41/91** sets when the EGO crossed fewer than Vegosw [8EFF] = 8 times, after ≥ 240 s warm (Vegotm [8F00] = 0xF0) and more than Vptcnt [8F01] = 10 throttle cycles (bytes FACT; logic cited, engine-sim-a9l.md §9.2).
- A9L has no adaptive-limit, injector, misfire or thermostat code (FACT by absence, table 0x7143, §1.2). Fuel-delivery faults surface only as 41/91 or as KOER EGO codes.

**KOER tests that react to engine hardware.**

| Test | Mechanism | Engine faults that trip it |
|---|---|---|
| Step 2, code **12** | FACT, Sub78 7C84: after GetWord(9E8A) (16 s), target [9E8C] = 1600 RPM; \|RPM_Filt1 − 1600\| > [9E8E] 250 RPM posts 12 (CompareTC 7C97), then Disable_isc and the test continues | ISC stuck or slow, ISC carboned, vacuum leak (RPM too high), weak cylinders |
| Step 4 skip | FACT, Sub80 7CC9: RPM_Filt1 ≤ Vnmin [8EB2] = 900 RPM → step 0x12. The EGO, thermactor, EGR and spark tests are skipped silently | A stuck-closed ISC hides every later test except 13 |
| Steps 5-6, **42/92**, **41/91** | Cited (engine-sim-a9l.md §8.2): a lean ramp to λ 1.30 must read lean; a rich ramp to 0.75 must read rich | Injector stuck open or leaking → 42/92. Large exhaust leak or misfire → 41/91 (INFERENCE) |
| Steps 7-10, **44/94/45/46** | Thermactor (cited) | An exhaust leak upstream of the HEGO can mimic upstream air → 45/46 (INFERENCE) |
| Steps 13-14, **31-35** | EVP window and rise (cited; KOER window values not re-read). The KOEO limits are FACT (§1.3) | EGR stuck (EVP side) |
| Steps 15-17, **18** | Spark 5° → 30° with ISC frozen; RPM must rise ≥ 150 (cited) | Many dead cylinders, or a heavy misfire (INFERENCE) |
| Steps 18-19, **13** | FACT, Sub95 7F62: after GetWord(9E90) (10 s), target [9E94] = 1000 RPM; \|RPM_Filt1 − 1000\| > [9E92] 250 RPM posts 13 | ISC stuck far from the 1000 RPM duty; a leak with the ISC floored |
| Step 3, **21** | FACT, Sub79 7CA3: ChkRngeTC(ECT_Raw, Viect4 [8F56] = 0x0FC0, Viect3 [8F54] = 0x3AC0), that is 63 and 235 counts (INFERENCE: ×64 left-justified). The ≈152 °F figure is cited | Thermostat stuck open in cold weather |

**Optional cylinder balance (FACT unless marked; listing 80A6-8227 and 30D8).**

1. **Gate.** Vcbflg = byte 0x8EF9 = 0x01 (80AC-80B0), so the test is armed. The listing's word label "Vcbdly 1b0" at 0x8EF8 is two bytes: Vcbdly 0xB0 and Vcbflg 0x01. The test waits for a throttle tip and return (Sub110 818A); with no tip it times out after 4 × 30 s (Sub111).
2. **Setup (81B5).** R30 = 0: R30 is the write index into Serv_code_tab (SaveTCode 7BB8-7BBD), so the balance results **overwrite the KOER codes** from slot 0. R34 = PIPsC, the cylinder count (8). Rviprpm = Viscn1 0xC2 = 1552 RPM (on the [9E94] scale). Lambse1/2 = Vlamcb λ 0.90, open loop.
3. **Timing.** Vcbdly 22 s; then for each cylinder: Visdl4 [8EFA] 6 s settle, Vcbtm1 [8EFC] 3 s baseline, the cut, Visdl5 [8EFB] 6 s settle, Vcbtm2 [8EFD] 3 s measurement. Total 22 + 8 × 18 = **166 s** after the throttle closes, with ISC frozen (Disable_isc, 80EA).
4. **Measurement.** Sub114 81F8: `Vcbn = K[PIPsC] / ((PIP time now − PIP time at start) ÷ PIP count)`, that is **mean RPM over 3 s**, not per-event speed.
5. **Cut.** At 30D8 (cited, not re-read): when Self_test is set and the cylinder from the firing-order table at Rf4+0x1E3 equals Vcutout, the injector is skipped. Vcutout = R34, counting 8 → 1 (811A, 814A).
6. **Verdict.** Sub106 8108-8117: threshold R36 = Vcbn_base × (1 − pct). Sub108 8137: if R36 ≤ Vcbn_cut, the drop was too small and code **n0** is posted (R34 << 4, SaveTCode 8142; 30 for cylinder 3). pct = Vcbpct [8EF2] 1.50 % on the first run; each repeat adds Vcbpad [8EF0] 1.0 %, clipped at Vcbclp [8EEE] 3.5 %.
7. **Result.** After cylinder 1, R30 = 0 gives **90** (SaveTCode1 0x90, 816B-816E). Opening the throttle mid-test gives **77** (Sub112 81D4) and no 90. The end restores Rviprpm and Lambse (814D-8161).
8. **The pass code is 90, not 99, for A9L.** No SaveTCode/CompareTC/ChkRngeTC call in the listing carries 0x99. This resolves the conflict in research/06-diagnostics/open-questions.md:12 for this strategy.
9. **Measured on today's plant (FACT, `engine/cb5.jsonl`).** Healthy A9L: KOER fast 11 at 70.9 s, tip at 96.0 s, throttle closed at 97.4 s; fast block `[90]` at 267.4 s (170 s after the throttle closed); Serv_code_tab 0x342 = 0x90; R2b = 0x22 (Rvip_cyl_bal set). The slow block read `[90, 70]`, but the run ended while it was still being output, so the trailing 70 is likely truncated (INFERENCE). cb3/cb4 waited only 130-150 s and ended before the test finished.
10. **Consequence (INFERENCE).** Cylinder balance works on a mean-value plant. Once a cut cylinder's torque share follows its health, a weak cylinder (compression, clogged injector, misfire) gives n0 with **no per-event crank model**.

#### 1.5.3 Catalogue

Phase keys: **FE** = the engine-fault build on today's mean-value model (after faults F3 and E4 S7, §5); **EP3**, **EP4**, **EP5** = engine-physics phases. Every "A9L response" below is INFERENCE from the traced mechanisms in §1.5.2 unless a cell says FACT. Spec text is the `parse_spec` form (§2.2).

**Idle air valve** (`Component(Isc)`). Plant change: one state `isc_pos` (0-1) between the smoothed duty (:1017) and `area` (:1048). With no fault, `isc_pos = isc_duty`, a plain assignment.

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Stuck at a position | `StuckAt{pos}` | RPM off target → Ipsibr to ±1638 → KAM learns only in mode 1 (RPM ≤ target + 150). Spkmul at its limit. KOER 12 unless the position gives 1350-1850 RPM; 13 unless it gives 750-1250 | FE | 34 |
| Stuck closed | `StuckAt{0}`: leakage only (0.01 area) | Low idle or stall. Learns up to +0.40 lb/min. KOER: 12, the step-4 skip, then 13 | FE | 34 |
| Stuck open | `StuckAt{1}` | High idle, Iscflg = 2, **no KAM learning**. Spark pulled by Spkmul. KOER 12 if RPM > 1850 | FE | 34 |
| Sticky (dead band) | `Sticky{deadband, slip: 0, tau_s: 0}`: `isc_pos` moves only when \|duty − pos\| > deadband, then to duty ∓ deadband (backlash) | The integral-only loop, its 25 RPM dead band and the backlash give limit-cycle hunting; Spkmul works against it. No code | FE | 34 |
| Stick-slip | `Sticky{deadband, slip > deadband}`: breaks free at `slip` and jumps to the duty | Larger, slower hunting; overshoot after each slip | FE | 34 |
| Slow | `Sticky{.., tau_s}`: a first-order lag after the existing 0.1 s | Dashpot and A/C feed-forward arrive late → RPM dips after the throttle closes (stall risk) | FE | 34 |
| Carboned | `FlowGain{factor < 1, offset}` on the valve term | Like a smaller valve: KAM learns up. ±0.40 lb/min absorbs about 20 % of the valve's 2.35 lb/min; beyond that, 12 at 1600 RPM | FE; EP3 as an orifice scaled on fn9256 | 34 |

**Injectors** (`Component(Injector(cyl))`, by **physical cylinder**). These name the cylinder (`cyl3 injector …`), separate from the HSO wire target `inj3` (§1.4). After E4 S7, one channel may feed several cylinders (`injector_cylinders`, bank-fire on ANY1), so hydraulic faults act **after** S7's per-channel ring splits grams to cylinders. Plant change: `measure` keeps grams per cylinder and sums them into `fuel_step[bank]`; `physics` computes λ_i per cylinder and torque = Σ w_i·f_λ(λ_i)/n in place of f_λ(mean λ); bank EGO λ = Σ air ÷ Σ burned fuel. With no fault this must reproduce today's numbers bit for bit (§1.5.5).

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Clogged | `Flow{factor < 1}` on that cylinder's grams | Bank lean → closed loop and KAM richen the **whole bank**: cylinder i stays lean while the others run rich. Balance n0 once the cut drops RPM by < 1.5 % | FE | 35 |
| Leaking | `Leak{amount}` (g/s): flow with or without a pulse, and while the pump runs with the engine stopped | Bank rich → KAM toward 97. Beyond ×0.68 → no switching → continuous 41/91; KOER lean test 42/92. Hot-soak flooding on a restart (plant only) | FE | 35 |
| Stuck open (dribble) | `StuckAt{1}` | As a large leak: KOER 42/92; cylinder λ_i < 0.5 makes no torque | FE | 35 |
| Stuck shut | `ComponentFailed` | Like `LoadOpen` on `injN`, but per physical cylinder (on bank-fire, one of the three). Balance n0 | FE | 35 |
| Slow opening | `DeadTime{extra_us}`: grams from (pw − dead − extra) | Lean at short pulses, none at WOT. Idle cell 82 (borrowed by rows 0-1) learns rich while mid-load cells stay near 128: a signature KAM pattern | FE | 35 |
| Poor atomisation | `Atomisation{loss}`: that cylinder's burned share reduced (the `cold_fuel_loss` term, :1080) | Seen as lean → bank richened, with unburnt HC | FE (approx.); EP4 (port film, slower burn) | 35 |

**Cylinders** (`Component(Cylinder(n))`, `Plug(n)`, `Lead(n)`). Plant change: a per-cylinder weight `w_i` (default 1) in the torque sum; a per-cylinder `burn_i` for the latest event (1 burned, 0 misfired) replaces the bare freshness count (:1127). This is the one burn gate: `Misfire` and the ignition faults of §1.7 (lead, cap, rotor, coil secondary) all feed it (§1.7.8). Misfire draws from an xorshift in `Clone` state seeded from `Fault.seed`, with no draw at all while no misfire fault is active.

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Low compression (rings, valve) | `Compression{factor}` → `w_i = factor`. Metered air unchanged (INFERENCE: blow-by returns through the PCV, after the MAF). EP4: leak-down as mass loss in the closed cycle, lower effective CR and IMEP | Mean RPM held by ISC and Spkmul; no code. Rough idle only with EP4. Balance: n0 when the cut drop falls below 1.5 % | FE (mean torque); EP4 (per event) | 36 |
| Head gasket between neighbours | Two `Compression` faults with a shared factor. Leak to coolant is out of scope | Two n0 codes | FE | 36 |
| Misfire (cause not modelled) | `Misfire{p, load_slope}` on `Cylinder(n)`, `Plug(n)` or `Lead(n)`: p_eff = clamp(p + load_slope·Load), drawn per event, that cylinder only; a missed event sends its fuel and air to the exhaust. Physical lead, cap and coil models are in §1.7 | IDM still pulses for plug and lead faults (IDM is on the primary side, INFERENCE, §1.7.5), so no continuous 18. Unburnt O₂ → EGO reads lean → bank richened (§1.7.8 term). KOER rich test may give 41/91 at high p; balance n0 at high p | FE (fraction); EP4 (per-event crank speed) | 36 |
| Coil primary open (TFI and EDIS) | Exists: `ctl.faults.coil_open` (§2.7); catalogue in §1.7.7 | TFI: no spark at all, engine dies. EDIS: that coil's pair lost, no IDM from it. Continuous 18 only for a whole TFI coil or pack with RPM held ≥ 500 (measured, §1.7.6) | F6 | 28, 63-66 |

**Air path, exhaust, cam.**

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Vacuum leak | `Leak{amount}` (mm²) on `Component(IntakeLeak)`: adds to `area` (:1048); metered = inflow × (area − leak)/area. EP3: an orifice with Ψ(pr) after the MAF (engine-physics.md §11) | Lean at idle, nothing at WOT. Idle cell 82 moves toward 159. The ISC closes to the 10 % floor → RPM high → Iscflg 2 (no ISC KAM). Beyond authority → 41/91; KOER 13 if 1000 RPM cannot be held | FE; EP3 | 37 |
| EGR stuck open | `StuckAt{pos}` on `Component(Egr)`: EVP = closed + span·pos. Gas effect (dilution, slow burn, idle misfire): EP3/EP4 | EVP above the window. At KOEO that is 34, or 35 at ≥ 985 counts (FACT limits, §1.3); the KOER window values are cited, not re-read. Rough idle and stall need EP3/EP4 | FE (EVP); EP3/EP4 (gas) | 37 |
| EGR stuck shut | `StuckAt{0}` | EVP never rises → KOER 33 and continuous 33 (cited) | FE | 37 |
| Restricted exhaust or blocked cat | `Restriction{kpa_at_ref}` per bank. FE: an extra k·ṁ² loss in `loss_bar` (:1141) plus a VE scale. EP3/EP4: exhaust pressure in VE (residual) and pumping | No code. Power loss at high flow; the MAF reads less air. KOER unaffected at 1600 RPM | FE (approx.); EP3 | 37 |
| Exhaust leak before the HEGO | `Leak{amount}` (share) per bank: extra O₂ ∝ share/(1 + ṁ/ṁ_ref), through the thermactor path (:1099) | Reads lean at idle → true λ rich → KAM up. Large leak: 41/91 in the KOER rich test; thermactor step 9 (45) may fail | FE | 37 |
| Cam out a tooth | `CamOffset{teeth}`. TFI (distributor on the cam): PIP and spark shift by 720°/teeth (40 teeth → 18°, INFERENCE; tooth count UNKNOWN, Q21). EDIS (crank VR): no spark shift. Breathing and dynamic CR: EP3/EP4 | TFI: `spark_landed` differs from `spark_adv` by the offset, unseen by the strategy (no code). Retarded spark → power loss | FE (ignition offset); EP3/EP4 (breathing) | 37 |

**Cooling.**

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Thermostat stuck open | `StuckAt{pos}` on `Component(Thermostat)`: overrides `s.thermostat` (:1193) | ECT low at road speed; open-loop enrichment and closed-loop entry delayed (cited). KOER **21** if ECT is above 235 counts (step 3). No thermostat code (FACT by absence) | FE | 38 |
| Thermostat stuck closed | `StuckAt{0}` | ECT rises until the grounded limit (raw < 40 counts → 61, Cfmflag; cited). Overheat damage out of scope | FE | 38 |

**Fuel supply and battery (handed over by ignition-switch D6).** Plant model (INFERENCE design): a rail pressure state from a regulator target (manifold-referenced, INFERENCE), a pump flow-vs-pressure curve scaled by voltage, and filter Δp ∝ flow²; injector grams × √(Δp/Δp_rated) (engine-physics.md §4.4), applied in S7's per-channel ring; a load-dependent battery (alternator against the load, with the starter and fuel pump as loads). **Today the plant's dead time is the ROM's table** (engine.rs:980 → :191 → ledger.rs:767, at the plant's `vbat`). A sagging battery or a wrong ROM table gives a real λ error only once the plant has its own injector dead-time curve against real volts. FE adds that curve as a plant parameter that defaults to the ROM table, so no-fault identity holds and there is no λ shift by default; EP1 supplies the real curve from the hardware layer (`injectors` in the definition files). All of these sit outside `EngineConfig` (E4 D3). EP0's `defs.rs` already has `fuel_regulator.base_pressure` and `injectors.rated_pressure` (defs.rs:1068, :1081, :1099-1100), but nothing reads `defs::` until EP1; until then a rail fault is a flow factor in the injector-grams path that E4 D12 rewrites (INFERENCE).

| Fault | Model | A9L response | Earliest | Test |
|---|---|---|---|---|
| Weak pump | `Flow{factor}` on `Component(FuelPump)` | Pressure falls at high flow → lean at WOT (open loop, no correction); part load: KAM up. FPM follows pump power, not pressure, so no 95/96 | FE | 39 |
| Regulator | `Pressure{kpa}` on `Component(FuelRegulator)` | High → rich everywhere, KAM down; low → lean, KAM up; outside ×0.68-×1.49 → 41/91 | FE | 39 |
| Clogged filter | `Restriction{kpa_at_ref}` on `Component(FuelFilter)` | Like a weak pump, worst at WOT | FE | 39 |
| Battery under load | The load model above, `Component(Battery)` | Vbat feeds the ROM's dead time (KeyPwr). A λ shift at low Vbat appears only when the plant's dead-time curve differs from the ROM table (EP1, or a non-default curve) | FE (load); EP1 (real curve) | 39 |

**Knock (EP5).** Faults: octane below spec (`Component(Fuel)`), carbon (`Compression{factor > 1}`), a hot spot. A9L's knock code is present but disabled: Kihp [0x947A] = 0 (FACT, re-read), tested at 2108, 2599, 6C96 and 7F8A, so spark does not react; the effects are plant only (KI, lost torque, damage counter). Knock-sensor faults (KI open or noisy) are pin faults on HSI1 and matter only for knock-enabled strategies (LA3, X1L; INFERENCE). Test 40.

#### 1.5.4 Per-cylinder effects: mean-value against EP4

| Effect | FE (mean-value, per-cylinder weights) | Needs EP4 (per-event cycle and torque spreader) |
|---|---|---|
| Torque share of a weak or dead cylinder | Yes: Σ w_i·burn_i·f_λ(λ_i)/n | Shape within the cycle |
| A9L cylinder balance (mean RPM over 3 s) | **Yes.** Today's plant already passes (90, measured); weights make n0 reachable | — |
| Per-cylinder λ with bank closed loop | Yes: fuel_i from S7's ring | Port film per cylinder |
| Misfire O₂ to the HEGO | Yes, as a fraction per step (the exhaust O₂ term, §2.3) | Event-by-event O₂ slugs |
| Idle roughness and crank-speed ripple | No: the crank is uniform | **Yes:** spreader → ω per event → PIP/CKP edge timing |
| Compression loss as charge loss, effective CR | No (weight only) | Yes |
| Cranking-speed variation (relative compression) | No | Yes, with Chen-Flynn at low speed |
| Knock per cylinder | No | EP5 on EP4 |

**EEC-V strategies** (INFERENCE from eec-v.md §3, the "Misfire monitor" row, and V2-V4). The misfire monitor needs per-event crank speed (EP4 feeding the PIP/36-1 edge times) and the 8065 running with interrupts (V2) on a profile (V4). Fuel-trim codes need only V2-V4 and FE's per-cylinder fuel. The coil-open fault becomes the misfire stimulus (FACT, eec-v.md:428).

#### 1.5.5 Rules for every engine fault

- **No-fault identity (acceptance).** With an empty `FaultSet` there is no new lag state in the arithmetic path (`isc_pos` is an assignment), no RNG draw, and no reordering of the λ and torque arithmetic. The per-cylinder sums reduce exactly to today's expressions when all weights are 1 and fuel is equal; where they cannot, the legacy expression stays on that branch. `tfi_golden`, `engine_a9l`, `edis_a9l`, `routines_a9l` and `ledger_gufb` stay byte-identical, as in E4 S7.
- **Parameters live in `PlantFaults`**, compiled from the `FaultSet`, not in `EngineConfig`, so `a9l-config.txt` does not move (E4 D3).
- **Validation.** Cylinder indices are checked against the engine geometry, and injector-of-cylinder against `injector_cylinders`. A kind that its phase does not support yet is refused, naming the phase (for example, the EGR gas effect before EP3).
- **Determinism.** Misfire and `Random` patterns are seeded from `Fault.seed` and held in `Clone` state, so snapshot, restore and replay are exact (test 23).

### 1.6 Module (ECU component) faults

Failures inside the module: capacitors, the regulator, drivers, input conditioning, solder joints, memory, the CPU and the crystal. They are **simulated by their effects** at pins, rails, memory and clock, not as circuits. Where a circuit fact decides the effect and is not known for A9L's board, it becomes a labelled parameter and an open question with the bench measurement that would settle it (§4).

#### 1.6.1 Which board each circuit fact comes from

| Source | Board | Use for A9L |
|---|---|---|
| XSK-E7RF-3458-A1 drawing | 1987 bank-fire module, 12 MHz, 8061 + 81C61, 2 injector stages | Circuit kinds only (INFERENCE when transferred). Not A9L's board |
| Cloud LOS text (eec-iv/families.md row B, :98) | A mother/daughter SD module, probably DA1 (INFERENCE) | LOS behaviour (FACT for that module) |
| S4 capacitor posts | Truck EFI-SD42 (1994) and EFI-SD47B (1992) | Capacitor values, not positions or rails |
| A9L ROM and listing | Runs on SFI-MA12 (families.md row D), which has **no traced schematic** | Everything the ROM decides (FACT) |
| A 104-pin EEC-V (8065) module, if one is obtained (none is held) | Any of the MLE family; part 96BP-12A650-AA is one reported number | Settles that board's own facts; only a proxy for an SFI-MA (A9L) board |

Board facts used below (FACT unless marked):

- **Regulator (E7):** a discrete linear 5 V regulator (Q1 2N6107, Q2/Q3, IC6 shunt reference). VREF = logic 5 V.
- **KAM (E7):** J1-1 KAPWR → hybrid HY4D → KA5V with 47 µF hold-up (C111) → 81C61 pin 7 and J3-3. "There is no separate KAM chip on this board" (schematic:60-62).
- **LOS (E7):** IC3/IC12 54157 multiplexers switch STO, BANK1, BANK2, FP and LUS/LPS/ISC-enable between the CPU and the LOS path. IC4 14538: one half "retriggered by the CPU (the watchdog)"; the other "triggered by PIP … times the LOS injector pulse (R52 30.1 k, C33 0.1 µF film)" (schematic:139-141). The LOS line also reaches J3-4 (:145). J1-54 is "CPU-OK/AMC" on LSO 6 (:113).
- **LOS outputs (Cloud):** "fixed pulse width, triggered by PIP" on both injector banks; fuel pump ON; STO ON; EGR, ISC, AM1/AM2 and other solenoids OFF. LOS pulse ≈ 3.0 ms (INFERENCE: 14538 T ≈ R·C, E7 only).
- **A9L's CPU_OK:** the listing header names LSO bit 6 "CPU_OK watchdog" (A9L_lst.txt:75); the code calls the toggle "toggle line 6 (LOS)" (2703). FACT for the software; INFERENCE for SFI-MA wiring.
- **Electrolytics (S4):** EFI-SD42 47 µF 16 V, 10 µF 63 V, 47 µF 16 V (families.md:199); "some boards have only two (47 µF 10 V and 3.3 µF 63 V)" (custom-ics.md:119). INFERENCE: the 63 V parts are on the VPWR input (load-dump rating) and the 10/16 V parts on 5 V rails. Positions UNKNOWN.
- **Brown-out "~8 V":** signal-characteristics.md:50, no source. The ignition-switch build treats it as an INFERENCE parameter (`brownout_v`).
- **81C65 (DUCE, EEC-V):** the HLOS count register is "a watchdog timer to default the circuits to the HLOS mode in case software fails to write to the HLOS count register" (custom-ics.md:134-136). 196.6 ms at 18 MHz (custom-ics.md); 235.9 ms at 15 MHz (silicon.md:784). HLOS outputs are "HLOS ISC" and "HLOS INJ PW", PIP-triggered. DUCE strategies write 0x0961 "several hundred times a second" (hw-requirements/README.md:112).

#### 1.6.2 What A9L checks and what it does (FACT from the listing unless marked)

| Mechanism | Addresses | Behaviour |
|---|---|---|
| ROM checksum `Do_Csum` | 7844-7867; range table 786a-786e | Word sum of 0x2000-0x9FFE must be 0. Non-zero → `SaveTCode1(15)`. `Chkbase` [786a] = 0 skips the test. Called **only** from `Do_KOEO` (7821) |
| KOEO entry | 780d-7843 | Skipped if `Disable_eolt` (R2c.5). Otherwise `HW_Check` (7813); then if `Disable_nostart` (R2a.4): `Set_STO` and `sjmp 781c` forever ("HANG - h/w error"); otherwise `Do_Csum` |
| `HW_Check` CPU tests | 827d-837c | Interrupts disabled (`di` 827d … `ei` 83d8), stack moved to 0x58. ALU, carry, `norm`, push/pop and indexed-fetch checks. Any failure → 837e `Disable_nostart` = 1 |
| `RAM_test` | 839a-83d9 (failure 83da → 837e) | Words 0x0100-0x08FE: back up, write AAAA, compare, write 5555, compare, restore. Covers KAM 0x700-0x7FF. Toggles CPU_OK and kicks the watchdog inside the loop (83aa-83b2). Registers 0x00-0xFF are **not** tested |
| `Disable_nostart` lifetime | set at 837e (h/w fault), 8472 (reboot during KOER), 847b (reboot during KOEO); `Reset_All` 2036-2053 | `Reset_All` saves R2a, clears 0x16-0x48A, then **restores the whole R2a byte if bit 5 or bit 6 was set**, otherwise leaves it 0 and sets `Power_up` (2048-2053). The 8440 reboot at the end of a self-test therefore sets `Disable_nostart` after every KOEO (measured P8: R2a = 0x14). A key cycle in the emulator zeroes RAM, so it clears there (INFERENCE); real power-up contents are UNKNOWN (Q24) |
| KAM signature `check_KAM` | 235d-23bb; List A slot 218c, its only tasklist entry | 0x700 = AA, 0x7B0 = C6, 0x7E2 = 75. If any differs: `Kam_error` = 1, rewrite the signature, `Vip_kam` = 1, `clear_KAM` (77a0), EVP default (0x7EE = A280), tables reset (`Sub121` 85d3), ISC KAM 0x7E4-0x7EB and `KIsksum` 0x7EC cleared, KAM flags 0x7C0 cleared. `Kam_error` is cleared at the start of every pass (2361) |
| Continuous 15 | 70c4-70ca | With `Vip_kam` = 1 the continuous section is 15 only. `Vip_kam` is in the `Reset_All` clear range, so the 15 lasts only for the power cycle in which `check_KAM` found the fault (measured P3: `11 10 15`; P3b: corrupted while running, then a key cycle → `11 10 11`) |
| KAM table checksum `Check_Kam_1` | 85a3-85d2, called at power-up 2094; failure → `Sub121` 85d3-85f4 (also called from 23a1) | Bytes 0x704-0x7AF (2 × 86) summed against `KCsuml` 0x702. **A difference of ±1 is accepted and the sum re-saved** (85c7-85cd). Otherwise every cell → 0x80, `KCsuml` = 0x5600, `Kwuctr` 0x7E0 = 0. No code (measured P4) |
| `Check_Kam_2` | 85f5-8628, power-up 2097 | Words 0x7E4-0x7EA against 0x7EC, ±1 tolerated, else zeroed. No code |
| Users of `Kam_error` | 5ca1, 5e69, 8545 | Idle KAM not used (5ca1) and not learned (5e69); the 8545 branch is taken. One background pass after a one-off corruption; every pass with a stuck signature bit |
| KAM code bytes 0x7C4-0x7C8 | table 0x7143 (§1.2) | No checksum. A one-off flipped bit gives a **phantom stored code** (measured P6: 0x7C4 b7 → `11 10 51`) |
| Watchdog and CPU_OK service | 26f2-2703 (`Sub3`, the continuation of `I_HSO_1` entered through the return address pushed at 2684); also 3151-3158, 2040, 83aa-83b2 | Kicks when the IO_Timer high byte − `Wd_time` ≥ 2, tested once per 1 ms ISR, so every 1 or 2 ISR periods (measured P2: 0.98-2.06 ms). No kick in the background loop. CPU_OK drops for about 2.6 µs per kick |
| No second time base | `eec-bench` `info` gives `"dcl": null` for A9L | Every time A9L measures comes from the CPU crystal. It sees a crystal error only through absolute windows (BP) and ROM tables in absolute units |

**Consequences (FACT unless marked):**

- **No ROM or RAM fault sets a code while the engine runs.** `Do_Csum` and `HW_Check` each have one call site, both in KOEO (7813, 7821). Only the functional effect shows.
- **A ROM fault gives a hard 15 at KOEO** (`15 10 11`) and the "hyper 5" pulse pair is suppressed (measured P1).
- **Any stuck RAM bit in 0x100-0x8FE fails `RAM_test`**, because AAAA and 5555 test every bit both ways. KOEO then posts **no code**: `Disable_nostart` = 1, STO held on, the task hangs at 781c-781f (measured P2 with the failure branch forced at 83BE; INFERENCE for a real stuck bit, which the emulator cannot make yet).
- **Watchdogs.** The emulator models the 8061 watchdog (`WATCHDOG_STATES` 49,152 = 9.83 ms, periph.rs:38; kick on any write to SFR 05, periph.rs:487-490; expiry → `cpu.reset()`, cpu.rs:646-649; `watchdog_resets` in the run response, session.rs:1464). It does not model the board's external watchdog or the LOS multiplexer. A9L services both from the 1 ms interrupt, so a hang in the background loop with the interrupt alive trips **neither** (P2: STO held on, CPU_OK still pulsing). Only a crash that stops the interrupt, or a stopped oscillator, trips them. The 8061 watchdog counts the master-timer chain, which runs from the CPU crystal (silicon.md §8), so a dead oscillator is caught only by the external RC monostable, which drives the board into LOS.

#### 1.6.3 The emulator today (module side, FACT)

| Item | Where | Consequence for faults |
|---|---|---|
| Memory | `Bus.mem: Box<[u8; 0x10000]>` (bus.rs:22). ROM writes are counted and ignored (bus.rs:223-226). `read8` (:144), `peek_mem` (:185), `write16` = two `write8` (:267-271). Fetch uses `peek8` (cpu.rs:157) | A forced byte in `mem` affects fetch and data alike; it holds against software writes if `write8` re-applies it |
| Direct `mem` writers | cpu.rs:139 (8065 SP); harness.rs:133 (key-cycle clear); session.rs:1247 (image export), :1666 (`write_ram`), :1678 (edits), :2883 (`write_rom`) | Re-apply memory faults after `key_cycle`, `reset` and `write_ram`. **The export must leave fault bytes out** |
| KAM | `harness::key_cycle` zeroes 0x0002..rom_start outside the profile's `kam` range, then `cpu.reset()` (harness.rs:128-137). Session `key_cycle` (session.rs:1353-1362). `reset` rebuilds from image + edits, so KAM is lost (session.rs:1317-1333) | KAM faults hook the off edge (§2.8) |
| Hardware RAM persistence | INFERENCE: on E7 the whole 81C61 is on KA5V, so all external RAM keeps power at key-off | No effect on A9L, because `Reset_All` clears 0x16-0x48A at boot |
| 8061 / 8065 watchdog | periph.rs:38, :487-490; cpu.rs:646-649; bus65.rs:82-88, 143-152, 200-211; cpu65.rs:598-603 | A crash that stops the ISR already gives a reset loop (measured P5) |
| External watchdog, LOS, HLOS | none (the "LOS" hits in src are TFI/EDIS ignition LOS) | A board model is needed (§2.3). HLOS for EEC-V is eec-v.md X3 |
| Clock | `STATES_PER_SECOND` = 5,000,000 (periph.rs:42), used as a constant in engine.rs, ignition.rs, harness.rs, routine.rs, details.rs, sto.rs (:22, :95), session.rs (about a dozen sites), dcl.rs and cart.rs | A crystal fault needs a timebase every one of these reads (§2.3). The CART has its own 4.9152 MHz crystal (`XTAL_HZ`, cart.rs:53-54), so DCL baud does not scale with the CPU crystal |
| A/D | `ad_result = if ch >= 13 {0} else {ad_inputs[ch] & 0x3FF}` (periph.rs:697) | Module-wide A/D faults hook at the same point as the pin overlay |

#### 1.6.4 Catalogue

Phase keys are in §5 (F1, F2, F3, M3, M4, M5). A measurement on an EEC-V 104-pin module settles that board, and an SFI-MA board is needed for the A9L figure. Every "A9L response" is INFERENCE unless marked FACT or measured.

**Supply and passives.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| Dried 5 V bulk capacitor → VREF ripple | `Rail(Vref)` `Ripple{volts_pp, hz}`, evaluated at each A/D sample as a pure function of `states`. Absolute-class channels get counts × 5/V(t); ratiometric channels are unchanged | VCAL corrects MAF and KeyPwr but is sampled at a different instant from MAF (MAF in the PIP handler), so ripple does not cancel: MAF load and fuel jitter, and VPWR dead-time jitter. HEGO is not corrected. Out-of-window channels give the §1.3 codes. No module code | F1 | 49; Q15 |
| Dried VPWR input capacitor | As above, plus `Module(Supply)` `BrownoutAt{volts}` raising the effective threshold | See brown-out | M3 | 51; Q14 |
| Dried KA5V hold-up (C111-type) | `Module(Kam)` `Corrupt{p_bit}` at each power-off edge (seeded), or `LossOnDip{below_v}` with a battery model | Signature byte hit → full KAM clear + continuous 15 in that power cycle only (P3, P3b); table byte hit → tables reset to 0x80 at power-up, no code (P4; a ±1 difference tolerated); code byte hit → phantom stored code (P6) | F2 (`Corrupt`); M3 (`LossOnDip`) | 44, 45, 46; Q17 |
| 5 V regulator drift | `Rail(Vref)` `RailVolts` (exists) | Ratiometric unchanged; MAF and VPWR × 5/VREF then VCAL-corrected; HEGO not (§1.1) | F1 | 2 |
| 5 V regulator collapse or VREF hard short | `Rail(Vref)` `Collapse`: module power off through the power gate (on an E7-class board, not "channels read 0") | Outputs drop (LSO 0, HSO low); TFI fires at base timing; injectors stop, so the engine stalls unless LOS is powered separately (on E7 the LOS logic shares the 5 V) | M3 | 52; Q16 |
| KAPWR open | `Rail(Kapwr)` (exists): KAM cleared at power-off | Continuous 15 at the next KOEO, adaptive values lost (§1.3) | F2 | 29 |
| Brown-out reset | `Rail(Vpwr)` `Dip{volts, ms}`, once or with a `Pattern`, through `ModulePower::gate` (`brownout_v`: on → off clears non-KAM RAM and `periph.reset()`; off → on `cpu.reset()`) | Power-up path: `Reset_All` 2032 clears 0x16-0x48A; `Check_Kam_1/2`; KAM kept, so no 15. Then `First_pip` init, Cranking = 1 and crank fuelling until RPM > 225, Ectcnt ≥ 8, Pipcnt ≥ 8 (ignition-switch.md §1.2). The 8061 has no reset-cause bit (silicon.md §8), so no code. A dip during a self-test that keeps RAM would restore R2a with `Disable_nostart` set (2048-2053) | M3 | 30; Q14; recovery time to run (§4) |

**Output drivers.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| Driver open | `Hso/Lso/Bidi` `LoadOpen` (exists) | §1.4 (OCC 8x, FPM 95/96; no injector monitoring) | F3 | 20, 21 |
| Driver shorted (C-E) | `DriverShorted` (exists) | §1.4 | F3 | 20 |
| Weak or slow driver | `DriverWeak{on_delay_us, off_delay_us}` on the load overlay: delays the load's edges. For injectors, an extra dead time | The strategy corrects dead time only from KeyPwr (`INJ_OFFSET`, FN 0x9B30), not from driver drop, so that cylinder runs lean; closed loop trims the bank; no code. Weak FP relay driver: the relay may not pull in → FPM 96 | M4 (delay); EP1 for dead time against volts | 53; Q18 |
| Partial on (leakage) | `DriverWeak` with an on-level fraction: plant only (a solenoid half on) | Plant effect only | M4 | 53 |
| Driver diagnostic pin (QDD, E7) | — | A9L reads no driver diagnostics; outputs are checked only through OCC | — | |

**Input conditioning.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| A/D gain or offset | `Module(Adc)` `Gain`/`Offset` on **all** channels at periph.rs:697 | VCAL-scaled channels (MAF, KeyPwr) cancel the gain; ratiometric channels, HEGO and NDS shift; out-of-window → §1.3 codes | F1 | 54 |
| A/D mux address line stuck | `Module(AdMux)` `BitStuck{bit, level}`: the selected channel becomes `(ch & !m) \| v` before the `ch >= 13` test | Pairs of channels alias; the code is that of whichever channel reads out of window. The per-bit map is computable (to run, §4) | F1 | 55 |
| One channel stuck or offset (input hybrid drift, leaking clamp) | `Ad(n)` with the existing kinds | §1.3 per signal | F1 | 12, 13 |
| PIP/IDM comparator threshold drift | `Hsi(n)` `DutyShift{fraction}` (moves both edges by ± fraction × period) and `Glitch{rate_hz, width_us}` (seeded) | Duty outside 45-55 % fails the signature clamp → fuel never syncs (FACT test). A glitch < 2.306 ms after a real rise is rejected; a later one is accepted as a PIP (filter FACT; downstream effect Q8). For EDIS the VR comparator is in the EDIS module (E2 plant) | F1 | 56; Q19 |
| HSI noise | `Hsi(n)` `Glitch`, or the existing `ExtraPulses`/`DropProbability` | As above; BP glitches move the BP frequency (22 outside 117-174 Hz) | F1 | 22 |

**Intermittents and leakage.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| Cracked solder joint | Any existing kind (`Open`, `LoadOpen`, `Collapse`, `Dip`) with `Pattern::RpmBand{lo, hi, slot, p_on}` (RPM from periph's own PIP edge rate, `hsi_edges[0].rate`, so it works with every plant) or `Pattern::Burst{mean_on, mean_off}` | Per target. Short opens are filtered (TP ≤ 30 ms latches nothing, measured). A VPWR joint gives brown-out resets; a VREF joint drops TP to 0 (63) and BP (22) | F1 (pattern); M3 (supply) | 57 |
| Coating or corrosion leakage | `Ad(n)` `Crosstalk{from: Node, coupling}`, Node = `Ad(m) \| Vref \| Ground \| Vbat`: counts_n += coupling × (counts_from − counts_n). Coupling is given directly, because source impedances are UNKNOWN | In-range shifts give no code (no rationality checks found). Examples: ACT toward VREF reads colder and richer, or 54 above 935; TP toward SIG RTN reads low, 63 below 40; STI toward SIG RTN requests self-test at key-on | F1 | 50; Q22 |

**Clock.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| Crystal wrong or off frequency (wrong part, overtone or spurious mode; ageing drift is ppm and negligible) | `Module(Clock)` `ClockScale{factor}`: module states per world second = 5e6·k | Every module time scales by 1/k in the world (1 ms tick, injector widths, STO timing); measured frequencies read ×1/k. BP leaves 117-174 Hz for k < 0.914 or k > 1.36 at 159 Hz → **22** (arithmetic; measured: 199 Hz, about k 0.8, gives 22; 127 Hz, about k 1.25, does not). IDM (18) and PIP (14) gaps are in the same ticks, so no code from the ratio. Ratio terms cancel; absolute-time terms (dead time, crank timers, RPM-indexed tables) shift, so the sign of each fuel and spark error is to trace (§4) | M5 | 48; Q23 |
| Crystal dead | `Module(Clock)` `ClockStop`: stop `cpu.step` and periph `tick`; the plant keeps running | The 8061 watchdog cannot fire (same clock). Outputs freeze at their last levels (latches hold; a pulse in progress never ends). The external RC watchdog times out → LOS | M4 | 61; Q20 |

**Memory, crash and limp-home.**

| Failure | Simulate | A9L response | Earliest | Test / open question |
|---|---|---|---|---|
| ROM byte corruption (EPROM charge loss, socket, bad flash) | `Module(Rom{bank, addr})` `ByteXor{mask}` or `BitStuck{bit, level}`, written into `mem` at install and restored on clear | KOEO hard **15**, no hyper pulse (FACT, measured P1). Running: no check. A code byte gives arbitrary execution, possibly a watchdog reset loop; a calibration byte changes the calibration silently (the status names it from the ledger) | F2 | 42 |
| RAM stuck bit (0x0100-0x08FF) | `Module(Ram{addr})` `BitStuck`, forced in `write8` and at install | KOEO: `RAM_test` fails at any address → no code, STO held on, KOEO hangs. Running (no check): 0x700/0x7B0/0x7E2 → `check_KAM` clears KAM on every pass, so no codes are kept and idle KAM is never used; 0x704-0x7AF → tables reset at every power-up (bit 0 tolerated); 0x7C4-0x7C8 → a permanent phantom code, visible only by reading KAM; stack region → crash → reset loop | F2 | 43, 45 |
| Register file (0x00-0xFF) stuck bit | Same kind, `Ram{addr < 0x100}` | Not covered by `RAM_test`. The CPU tests use R30-R3C and the stack at 0x58; a stuck bit there → `Disable_nostart` → KOEO hang | F2 | 58 |
| CPU crash, ISR dead | `Module(Cpu)` `Crash{IsrDead}`: interrupts masked | The 8061 watchdog resets every ~9.8 ms + boot. Measured P5 (only the ISR's `incb R5` at 2701 removed): **130 resets in 2 s**, LSO 0 between CPU_OK pulses. FP relay drops, so no fuel, base spark. In P5 CPU_OK still pulses; with a real dead ISR the pulses stop too, and past the RC timeout the board goes to LOS | F2 (`IsrDead`); M4 (LOS) | 47 |
| Background hang, ISR alive | `Crash{BackgroundHang}`: PC parked in a self-loop, interrupts on | Both watchdogs kept alive by the ISR; the 1 ms I/O runs but List A does not, so fuel and spark stay at their last values. P2 shows the same pattern. How it exits is to trace (§4) | F2 | 59 |
| CPU halt, clock running | `Crash{Halt}` | As `ClockStop`, but the timer runs, so the 8061 watchdog fires | M4 | 60 |
| External watchdog → LOS (EEC-IV boards) | Board model `BoardLos{timeout, inj_pw}` on the load view (§2.3) | LOS outputs: injector banks fixed width per PIP rise (E7 ≈ 3.0 ms, INFERENCE); FP and STO on; EGR, ISC, AM off. SPOUT undriven → TFI base timing or EDIS LOS (E2) | M4 | 62; Q16, Q20 |
| HLOS (81C65, EEC-V) | eec-v.md X3 countdown and HLOS state | The ROM decides the HLOS values: the strategy writes HLOS INJ PW, HLOS ISC and control (0x0962-0x096E; hw-requirements/strategies.md:40) | with eec-v X3 | Q23 |

**J3-4 on EEC-IV.** On E7 the LOS line reaches J3-4 (FACT, schematic:145). Its direction is UNKNOWN (Q20). The emulator shows it as a read-only "LOS" indicator, never a toggle.

### 1.7 Ignition coil faults

Faults in the ignition hardware after the module's spark output: the TFI coil, the TFI module, the cap, rotor and leads, and the EDIS-4/6/8 wasted-spark coil packs and EDIS module. They are plant faults (`PlantFaults`, §2.3). Hard faults are built on today's model (phases F6 and FE). Faults that act with a probability, or depend on cylinder pressure, wait for EP4 (§5). Evidence is in [`evidence/faults/coils/`](./evidence/faults/coils/). Line numbers are at main `3452c32` (the branch has not changed `src`).

#### 1.7.1 Two gates

Every coil fault falls into one of two groups.

| Gate | Faults | What happens | Where |
|---|---|---|---|
| **Primary gate**: the primary stops switching | open primary, dead coil driver, TFI module cut-out, whole pack | No spark and no IDM pulse for that coil | Built: `Faults::coil_open` (ignition.rs:137-145), checked at ignition.rs:388 (TFI) and :893 (EDIS) |
| **Burn gate**: the primary still switches, the plug does not burn | coil wire, lead, cap tower, rotor, tracking, weak coil, shorted turns | IDM keeps coming (INFERENCE, §1.7.5); only combustion fails | New: per cylinder, in the plant (§2.3). The same gate `Misfire` uses (§1.5.3) |

#### 1.7.2 What the plant does today (FACT)

| Item | Where | Behaviour |
|---|---|---|
| `Faults { spark_out_open, coil_open: u8 }` | ignition.rs:137-145 | bit n = coil n open (A = bit 0). The session refuses bits beyond the ignition's coil count (session.rs:3060-3066) |
| TFI fire gate | ignition.rs:387-402 | `coil_open & 1` → `misses += 1; return`: no `SparkEvent`, no IDM pulse. Otherwise one IDM pulse per firing (`idm_delay` 50 states, `idm_width` 2500 states; defaults ignition.rs:341) |
| EDIS fire gate | ignition.rs:886-911 | coil = `drive_order[k % (N/2)]` (:887-889). An open coil gives `misses += 1; return` (:893-896) before the `SparkEvent` (which carries `partner`, :902) and before the 512 µs IDM pulse (FACT [DAI], `idm_us` :633). On EDIS-4 the CTO pulse still counts for the missed event (:890-892) |
| Coil drive order and pairs | ignition.rs:508-515; test `coil_pairs_for_every_variant` (:1600-1616) | EDIS-4 A,B; EDIS-6 A,C,B (single source [MM]); EDIS-8 round robin. Pairs: EDIS-4 A = 1/4, B = 3/2; EDIS-6 A = 1/5, C = 4/3, B = 2/6; EDIS-8 A = 1/6, B = 3/5, C = 7/4, D = 2/8 |
| Burn record | engine.rs:647 `cyl_spark`, stamped in `apply_ignition` (:934) at :948-950 | Only `s.cyl` is stamped, not the partner. Torque counts fresh slots (§1.5.1) |
| λ and EGO | engine.rs:1080-1086 | No spark term: a misfire has no exhaust O₂ effect (§1.5.1) |

#### 1.7.3 What A9L sees

Listing `emulator/testdata/A9L_lst.txt`. A9L has IDM on HSI7.

| Item | Label | Evidence |
|---|---|---|
| An IDM rising edge resets Tslidm (0x1C4, 1/1024 s) while Idm_bypass = 0. Falling edges are ignored | FACT | engine-sim-a9l.md:150-153 (8485, 848f) |
| Continuous 18: with Rpmx4 ≥ Vlorpm (0x8ED4 = 2000, 500 RPM), `Compare(Tslidm, Vidmtm)` (0x8ED2 = 130 ticks, 127 ms), then `updTCodes(01,20,15)`: KAM 0x7C5 b5, filter index 0x15 at 200/50 | FACT | 7635-7661; ROM words; §1.2 |
| Below Vlorpm the check is skipped and Tslidm is zeroed (763b → 7673), with no `updTCodes` call | FACT | 7639-763b, 7673 |
| A PIP gap above Vpiptm (0x8ED6 = 90) sets Idm_bypass and zeroes Tslidm (7643-764d). Then 14 is logged and 18 is not, until Tslidm's high byte passes Vidmst (0x8ED0 = 0x10) | FACT | 763d-764d, 7666-7673 |
| IDM is used for nothing else: no fuel or spark fallback | FACT | engine-sim-a9l.md:159, 163 |
| The filter sets only when the counter exceeds 200, so 18 needs 5 failing passes (5 × 50 = 250). At 20-22 ms per pass (§1.2), it latches about 205-240 ms after the last IDM rising edge. A shorter IDM cut latches nothing | INFERENCE (strictly greater is FACT, 7761) | §1.2; test 22 |
| No count of IDM against spark events, so a missing pulse from one coil of N is invisible while the gap stays under 127 ms. At 500 RPM: EDIS-8 with one coil open gives a 60 ms gap; EDIS-4 gives 120 ms, just under the limit | FACT for EDIS-8 (measured `e8_hold`); INFERENCE for EDIS-4 (arithmetic); engine-sim-a9l.md:160 is INFERENCE in its source | §1.7.6 |
| A TFI coil opened at free idle: the engine stalls before 18 latches | FACT (measured `tfi_free`) | §1.7.6 |
| Secondary faults (burn gate) are never coded: IDM keeps coming | INFERENCE (§1.7.5) | |

**Two different 18s.** The continuous 18 above is IDM (KAM 0x7C5 b5). KOER 18 is the spark test (steps 15-17, §1.5.2). "No 18" in this section means the continuous code.

#### 1.7.4 What ANY1 sees (EDIS-6, type ≥ 4)

Addresses are in `research/09-calibrations/58665f2f/roms/ANY1.bin` (base 0x2000). The linear listing is `coils/any1.dis`, in the format of `eec-dis` (`src/bin/eec-dis.rs`).

**Bases (FACT).** R78 = 0x0480 (`ldw R78,480` at 0x2173). Short-indexed offsets are signed (decode.rs:384), so [R78+f4] = **0x0474**. R7e = Rfe + 0xFF = 0xD80F (0x25C6; ANY1.md:357); Rfe = 0xD710 (ANY1.md:8). The type byte [0xD712] = 4 gives R4f.4 (0x25E3-0x2613). Measured R4f = 0x10 at run time (`coils/any1.out`).

| Item | Label | Evidence |
|---|---|---|
| IDM handler 0x44CA (type ≥ 4 only). The path at 0x44F5 (R4f.5 clear, R89.7 clear; INFERENCE: the pulse end) decrements the PIP/IDM balance 0x0474 (stops at 0x80) and sets R4e.5, "IDM since the last PIP" | FACT (code) | 0x44E5-0x4507 |
| PIP handler 0x5523. While cranking (Re2.7, ANY1.md:247) it zeroes 0x0474-0x0477 and skips the check (0x552B-0x5532). It adds 1 to the balance per PIP (cap 0x7F, 0x5575-0x557A). The check runs only with R4f.4 (0x557C) | FACT | listing |
| With R4e.5 set it clears R4e.4/5 and counts good PIPs at 0x0483. Without IDM it clears the good count, sets R4e.4 on the first miss, and sets R4e.6 when the consecutive-miss count reaches [0xD7EA] × [0xD71F] / 2 = 2 × 6 / 2 = **6 PIPs in a row without IDM** | FACT | 0x5581-0x55C0; bytes [0xD7EA] = 2, [0xD71F] = 6 |
| Missing-IDM counter: `[0x0478 + idx]++` per PIP without IDM (saturates at 255). idx = ((Rd1 >> 4) mod [0xD71F]) >> 1 only when [0xD715] ≠ 0 and R2b.1. **[0xD715] = 0, so idx is always 0** | FACT (code, byte) | 0x55C3-0x55EA |
| Slots 0x0478-0x047B clear after ≥ 6 good PIPs in a row (0x559E/0x55A2) and on the fail path (0x34E5/0x34E9). Nothing reads them | FACT (search of every `[R78+f4..fb]`, `[R54+f8]` and absolute 0x474-0x47B access) | `coils/any1.dis` |
| The type-2 path (R4f.5) at 0x342F-0x34A3 sets codes 222/218/223/224. ANY1 skips it (0x342A `jb B5,R4f`, else `sjmp 34a8`) | FACT | 0x342A-0x342D; table 0x231A |
| The EDIS path 0x34A8-0x34F1 sets CM bit 37 = **code 212** (inline args 0x25,0x80 after `call 3669` at 0x34F1; table word 0x231A + 74 = 0x0212) | FACT (code, bytes) | below |
| Diagnostic IDM widths 1536/768/1025 µs are gated off in all 8 family members (0xD7DA-0xD7DF = 0). The 768 µs width counts per cylinder at 0x047C + cyl | FACT | ANY1.md:215 |
| KOEO with no IDM heartbeat → 226 | FACT (run) | ANY1.md:361 |
| Codes 215 (CM bit 39), 216 (40), 217 (41), 232 (50) and 238 (56) are **never set** on ANY1 | FACT (listing) | below; `coils/sites.txt` |

**The 212 path, 0x34A8-0x34F1 (FACT).**

- The signed-below arm is calibrated off. 0x34C5 compares the balance with [R7e+d6] = [0xD7E5] = 0x80 (−128) using `jlt`. A signed byte cannot be below −128.
- Balance ≤ 1 goes to 0x34F1: a pass, with no clear.
- Balance ≥ 2 with R4f.4 (0x34D0): if R4e.6 is clear the pass is good, with no clear. If R4e.6 is set, it clears R4e.6, sets the fail flag R4f.1 (0x34E2), then clears 0x0474/0x0475 and 0x0478-0x047B (0x34E5-0x34ED).
- R4f.0 hold-off: R4f.0 is set at 0x3409. While it is set the arm is bypassed and the slots are cleared. It ends when the high byte of [0x01D2] > [0xD7E9] = 0x10 (0x34AC-0x34C3).
- Filter (0x3687-0x36DB): +[0xD95A] = 50 per failing pass against [0xD90F] = 200, set only when the counter exceeds it (`cmpb R32,R30; jc 3709` at 0x36D8), so **5 failing passes**. It counts down by 1 per pass without a fail (0x36AE-0x36B3).

**Why 215/216/217/232/238 are never set (FACT).** The only writers of CM bits 0x0724-0x072D are 0x36FA (in the routine at 0x3669/0x3673) and 0x4690 (table 0x4646: bits 46-49 and 51). The routine at 0x3669 is reached from 32 `call 3669` and 2 `call 3657` sites with inline args (`coils/sites.txt`: bits 4-73, none of them 39-41, 50 or 56), and from the list setter at 0x3791 (called from 0x2C7A and 0x2F71; lists at 0x2C8E, 0x2C99, 0x2F9A, 0x2FA3 hold bits 14-25 and 30-35, codes 171-195).

**Consequences (INFERENCE, traced, not run).**

- One coil of three open: IDM is missing on 1 PIP in 3, so 6 in a row never happens, R4e.6 never sets, and there is **no 212**. The balance climbs to 0x7F and stays there.
- All primaries or the whole pack dead while running: R4e.6 sets after 6 PIPs and the next pass fails. 212 needs 5 failing passes, each needing 6 new missing PIPs above cranking speed (≥ 30 PIPs, 10 revs). A pack that dies at idle probably stalls first, so no 212, as on A9L. With the vehicle driving the engine it probably sets 212.
- A cut of ≥ 6 consecutive PIPs (80 ms at 1500 RPM) fails one pass. Five such cuts before the filter decays give 212.

**Code names.** The numbers are FACT from table 0x231A. edis.md:170 calls 215-217 and 238 per-coil codes on "later 3-digit strategies" and names 213. Nothing in the repo names 212.

#### 1.7.5 The module side of IDM (outside the ROM)

| Item | Label | Source |
|---|---|---|
| "If a coil primary opens or does not fire, the IDM signal is not emitted … The IDM signal is triggered by the flyback voltage of the coil being fired" | FACT [DAI] | research/10-sources/edis/dainst-edis-technical-info.txt:68-70 |
| TFI-era IDM: "The reduced voltage plateau 31 is the voltage during conduction in the primary coil or dwell"; buffer 21 "is responsive to the plateau 31" | FACT [P778] | research/10-sources/edis/US4661778-idm-patent.txt:24 |
| The module sets "coil turn-on for zero excess dwell" | FACT [P676] | research/10-sources/edis/US5014676-hdr-dis-module-patent.txt:38 |
| IDM "passes diagnostic information to engine control module 16 through a series of variable pulse width codes" | FACT [P676] | US5014676-hdr-dis-module-patent.txt:43 |
| IDM still pulses with the secondary open or tracking, because the primary still switches and gives flyback | INFERENCE | quotes above; Q28 |
| IDM pulse, current limit and dwell with shorted primary turns | UNKNOWN | Q25-Q27 |

#### 1.7.6 Measured runs (FACT)

On A9L.bin with the release `eec-bench` (mtime 2026-11-22 02:31; the commit it was built from is UNKNOWN, §0 header). Setup: 90 °C crank start, then 15 s running, then the fault through the engine command's `coil_open`. A forced EDIS-8 on A9L runs the module on LOS at 10° (`los: true`, `fired_adv: 10.0`). KAM 0x7C7 = 0x80 (29) was set before the fault in every run held at 1500 RPM: the dyno hold gives 1500 RPM with no road speed, which is the A9L VSS fault (§1.3 VSS row). Tests assert 0x7C5 b5 only.

| Run (`coils/`) | Fault | Result (difference only) |
|---|---|---|
| `tfi_hold` | TFI, `coil_open` 1, RPM held at 1500, 12 s | KAM 0x7C5: 0x00 → **0x20 (18)**. Tslidm 0x2FF0 (12.0 s). `misses` 1200 (100 events/s); `coil_fires` and `idm_pulses` stay at 1813. λ 0.864 → 0.886 |
| `tfi_free` | TFI, `coil_open` 1, free idle at 767 RPM | Stalled within 2 s (`mode: off`, 12 misses). KAM 0x7C4-0x7C8 all 0: **no 18** |
| `e8_hold` | EDIS-8, coil A (cylinders 1/6) open, held at 1500, 12 s | KAM unchanged, Tslidm 0. `coil_fires` [445, 744, 744, 744], `misses` 300, IDM 2677. **No code** |
| `e8_pack` | EDIS-8, `coil_open` 15 (all coils), held at 1500, 12 s | KAM 0x7C5 → **0x20 (18)**. Tslidm 0x2FEB. `misses` 1200, IDM frozen at 1777 |
| `e8_free` | EDIS-8, coil A open, free idle | 774 → about 623-638 RPM. λ 0.87 → 0.93, through fuelling only. KAM unchanged |
| `any1` (failed probe) | ANY1 | `plant engine` refused (it needs E4's profile). It read 0x0570-0x057B, the wrong address (0x0474 is right, §1.7.4). Only R4f = 0x10 is usable |

#### 1.7.7 Catalogue

**Primary gate** is today's `coil_open` path: no `SparkEvent`, no IDM. **Burn gate** keeps the `SparkEvent` and the IDM pulse, records the cylinder as not burned, and feeds the exhaust O₂ term (§1.7.8, §2.3). Phase keys are in §5. Spec text is the `parse_spec` form (§2.2). Coils count from 1 in specs (`coil1` = A), cylinders from 1.

**A. Single coil and distributor (TFI, A9L).** ANY1 is EDIS-only, so it has no column here.

| Fault | Model | IDM | A9L sees | Engine | Earliest | Test |
|---|---|---|---|---|---|---|
| Coil primary open | `Coil(1)` `ComponentFailed` → primary gate, all cylinders | none | Continuous 18 (0x7C5 b5) only if RPM is held ≥ 500 (measured `tfi_hold`); stalls at idle with no 18 (measured `tfi_free`; 763b → 7673) | dies (measured) | F6 (today's switch) | 63, 64 |
| TFI module driver dead | `TfiModule` `TfiModuleFailed{pip_too: false}` → primary gate; PIP continues | none | as above | dies | F6 | 63, 64 (through the module target) |
| TFI module dead, PIP too | `TfiModuleFailed{pip_too: true}` → primary gate plus the PIP `Dropout` overlay (F1) | none | 14 (0x7C5 b6) if the gap is > 90 ms at ≥ 500 RPM; Idm_bypass, so no 18 (FACT, 7643-764d) | dies | F6 with F1 | 68 |
| TFI module cuts out when hot | either kind above with `Pattern::Thermal{on_above_c, off_below_c, source}` (§2.2) | none while cut | 18 only if a cut lasts about 205-240 ms or more at ≥ 500 RPM (INFERENCE, §1.7.3) | cuts out hot, restarts cool | FE | 70 |
| Coil secondary open (coil tower, coil wire, or the cap centre) | `CoilWire` or `DistributorCap` `SecondaryOpen{gap_kv: None}` → burn gate, all cylinders | **yes** (INFERENCE, §1.7.5) | **nothing: no 18** | dies, no code | FE | 67 |
| One plug lead or cap tower open | `Lead(n)` or `CapTower(n)` `SecondaryOpen{gap_kv: None}` → burn gate for **that cylinder only** | yes | nothing (KOER cylinder balance n0 once the burn gate sets the torque share, §1.5.2) | one dead cylinder, rough; bank EGO lean once the O₂ term lands | FE | 69 |
| Lead or tower bridged by a gap | `SecondaryOpen{gap_kv: Some(kv)}`: required kV += gap_kv | yes | nothing | misfire at high load | EP4 | 71 |
| Insulation breakdown or tracking (coil, cap, rotor) | `Breakdown{kv_limit, spread_kv, temp_slope_kv_per_c, damp_kv}` → burn gate per event when V_req > V_avail (§2.3) | yes | nothing | load- and RPM-dependent misfire, worse hot or damp | EP4 | 71 |
| Rotor tracking to the shaft | `Rotor` `Breakdown` → burn gate, all cylinders | yes | nothing | like a weak coil on every cylinder | EP4 | 71 |
| Weak coil | `Coil(1)` `WeakSpark{energy_factor}`: V_avail × √energy_factor (INFERENCE); lean limit lowered | yes | nothing | misfire at high load or lean | EP4 | 72 |
| Primary shorted turns or low R | `PrimaryShort{r_ohms}` → energy factor from L'/L (INFERENCE: L ∝ N², R ∝ N); current limit reached sooner, so it acts as `WeakSpark`. IDM kept unless below `idm_min_factor` (UNKNOWN, Q27) | yes (INFERENCE) | nothing | misfire at high load or lean | EP4 | 72 |
| Cap crossfire (tower to tower) | `CapTower(n)` `Crossfire{to_cyl, p}`: the burn moves to `to_cyl` at the wrong angle | yes | nothing | misfire plus a mistimed burn | EP4 | (EP4) |

**B. EDIS wasted-spark packs (EDIS-4: 2 coils; EDIS-6: 3; EDIS-8: 4).**

- **Companion pair.** A coil fires cylinder k and its partner k + N/2 (`SparkEvent.partner`, ignition.rs:902) in series. A series fault on either lead stops the arc for **both** cylinders of the pair (INFERENCE: series circuit). So `Lead(n)` on EDIS acts on n and its partner, while `Misfire` on `Lead(n)` stays one cylinder (a statistical shortcut, §1.5.3).
- **Polarity.** Each coil fires one plug centre-negative and its companion centre-positive. Reverse polarity needs more voltage, so a weak pack misses first on the reverse-polarity cylinder (INFERENCE). Which tower is which, and the factor, are UNKNOWN (Q29, Q31).
- **Which cylinders a coil kills** follows the drive order and pairs in §1.7.2. EDIS-6's A,C,B order rests on one source (Q36).

| Fault | Model | IDM | A9L sees (forced EDIS) | ANY1 sees (EDIS-6) | Engine | Earliest | Test |
|---|---|---|---|---|---|---|---|
| Coil n primary open, or EDIS driver n dead | `Coil(n)` `ComponentFailed` → the existing `coil_open` bit | none for coil n | nothing (measured `e8_hold`; EDIS-4 gap 120 ms at 500 RPM, INFERENCE) | no 212 for 1 of 3 (INFERENCE, §1.7.4); the miss count goes to slot 0x0478, which nothing reads | that pair dead: 2 of N cylinders (measured `e8_free`) | F6 (today's switch) | 65, 73 |
| Whole pack (all coils) | `CoilPack` `ComponentFailed` → primary gate on every coil | none | 18 (0x7C5 b5) while held ≥ 500 RPM (measured `e8_pack`); at free idle a stall with no 18 (INFERENCE from `tfi_free`) | 212 (CM bit 37) only after 5 failing passes (INFERENCE, traced); probably a stall first at idle | dies, PIP continues | F6 | 66, 73 |
| EDIS module dead | `EdisModule` `ComponentFailed` → no PIP, no IDM. The same effect as VR lost (§2.7) | none | 14 at ≥ 500 RPM | not traced: with no PIP the 0x5523 check never runs (INFERENCE) | dies | F6, with the VR-lost decision (§4) | 28, 76 |
| One lead or pack tower open | `Lead(n)` `SecondaryOpen{gap_kv: None}` → burn gate on n **and its partner** | yes (INFERENCE) | nothing | nothing (IDM present) | that pair dead; the pack may then track inside (then `Breakdown`, INFERENCE) | FE | 69 |
| Coil or module cuts out when hot | any kind above with `Pattern::Thermal` | per kind | per kind | per kind | per kind | FE | 70 |
| Insulation breakdown or tracking | `Coil(n)` `Breakdown{…}` → per event, both plugs | yes | nothing | nothing | load- and RPM-dependent misfire on that pair; the reverse-polarity cylinder misses first (INFERENCE) | EP4 | 71 |
| Weak coil | `Coil(n)` `WeakSpark{energy_factor}` | yes | nothing | nothing | pair misfires lean or at high load | EP4 | 72 |
| Primary shorted turns or low R | `Coil(n)` `PrimaryShort{r_ohms}`: adaptive dwell shortens; energy as in A; overcurrent behaviour UNKNOWN (Q26) | yes, lower flyback (INFERENCE); threshold UNKNOWN (Q27) | nothing unless IDM drops out (then as primary open) | as A9L | pair misfires at high load | EP4 | 72 |

#### 1.7.8 Plant changes and strategy response

Today's plant cannot show the two main engine signs of a misfire: λ has no spark term, and torque counts freshness, not events (§1.5.1). The design is in §2.3 (ignition block).

| Change | Why | Phase |
|---|---|---|
| Burn gate per cylinder event, shared with `Misfire` | Secondary faults keep IDM and spark but lose combustion | FE |
| Exhaust O₂ term on the exhaust-side λ | λ ignores spark (measured `tfi_hold`), so "the strategy richens" cannot happen | FE; engine-physics.md §4.8 / EP4 refine it |
| Per-event torque accounting | A single miss costs about half its torque below 1800 RPM and nothing above 2400 RPM (§1.5.1) | FE |
| Wasted-spark partner in the series circuit | Uses `SparkEvent.partner` | FE |
| Module temperature for `Pattern::Thermal` | Heat cut-out | FE |
| Pressure at the spark (V_req), per-event crank speed, KOER cylinder balance per event, crossfire | Breakdown and weak-spark faults depend on cylinder pressure | EP4 |

**Expected strategy response** (INFERENCE until test 69 runs it). The bank's EGO reads lean, closed loop richens Lambse, and KAM adapts rich. With a dead cylinder the bank is then truly rich. Continuous 41/91 needs ≥ 240 s warm, more than Vptcnt throttle cycles and fewer than 8 EGO crossings (§1.5.2). A sensor held lean by a misfire could meet the crossing condition.

---

## 2. Software design

### 2.1 Why the faults sit at the core read points

- The run loops are separate (§0), and the UI does not go through `Session`.
- Plants rewrite their inputs continuously:
  - the engine writes every A/D channel every 1 ms (`EngineSim::drive_inputs`, engine.rs:1216);
  - `A9lBench` writes OCC and port 0x0930 before every instruction (harness.rs:95-116).

A fault patched into `ad_inputs` at command time is overwritten within a millisecond. A fault applied at the read points survives any plant and any loop, and costs one bit test per conversion or edge. Faults also have to survive `reset`, which rebuilds the `Cpu` (session.rs:1318), and `key_cycle`, which keeps `states` (harness.rs:129). So the authoritative `FaultSet` lives beside `Inputs`, and a compiled copy is installed in the periph.

**The power layer** (branch `ignition-switch` at 281e4aa). `ModulePower::power_down` (power.rs:325-338) clears RAM outside `kam` and calls `periph.reset()` (:332). `Periph::tick_unpowered` (periph.rs:681) runs `run_hsi_generators`/`run_hsi_schedule` while the module is off. Faults stored in `Periph` and left alone by `reset` therefore survive key-off, as designed. The overlay and the window-boundary check must **also run in `tick_unpowered`**.

### 2.2 Core types: new `emulator/src/faults.rs` (dependency-free, `Clone`, `PartialEq`)

```rust
pub type FaultId = u32;

/// Where a fault is. Named signals resolve through the TargetMap; raw pins need none.
#[derive(Clone, Debug, PartialEq)]
pub enum FaultTarget {
    Signal(String),            // ledger [signals] name or alias: "ect", "tp"/"tps", "pip", "inj3", "spout"/"saw", "fp"/"fp-relay"
    Ad(u8),                    // "ad:7"
    Hsi(u8),                   // "hsi:2"
    Hso(u8),                   // "hso:5"   (output: load overlay)
    Lso(u8),                   // "lso:3"   (output)
    Bidi(u8),                  // "bidi:1"  (output)
    Port { addr: u16, bit: Option<u8> }, // "port:0930" / "port:0930.2" (input) or 092F (output)
    Rail(Rail),                // "vref" | "vpwr" | "kapwr"
    Component(Component),      // plant (§1.5, §2.7)
    Module(ModulePart),        // module components (§1.6)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire { Signal, Vref, Return }

#[derive(Clone, Debug, PartialEq)]
pub enum Component {
    Coil(u8), Vr,                // "coil1" = coil A (from 1, like cylinders); TFI has coil1 only. Also "EDIS driver n" (§1.7, §2.7)
    Isc,                         // "isc"
    Injector(u8),                // "cyl3 injector": physical cylinder, 1-based; not the HSO wire (Signal("inj3"))
    Cylinder(u8),                // "cyl5": compression, head gasket
    Plug(u8), Lead(u8),          // misfire sources; Lead also takes the §1.7 secondary kinds (on EDIS, with its partner)
    IntakeLeak,                  // "intake-leak"
    Egr,                         // "egr"
    Thermostat,                  // "thermostat"
    Exhaust(u8),                 // "exhaust1": bank restriction
    ExhaustLeak(u8),             // "exhaust-leak1": bank, before the HEGO
    Cam,                         // "cam"
    FuelPump, FuelRegulator, FuelFilter, Battery,
    Fuel,                        // EP5: octane
    // Ignition (§1.7)
    CoilPack,                    // "coil-pack": every coil of an EDIS pack (primary gate)
    TfiModule,                   // "tfi-module": TFI only
    EdisModule,                  // "edis-module": EDIS only; failed = no PIP, no IDM (as Vr)
    CoilWire,                    // "coil-wire": TFI coil-to-cap lead
    DistributorCap,              // "cap": TFI, all towers
    CapTower(u8),                // "cap3": TFI, one tower (cylinder number)
    Rotor,                       // "rotor": TFI
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModulePart {
    Clock,                       // "clock"
    Rom { bank: u8, addr: u16 }, // "rom:9ff0" (bank 8 default for the 8061; the 8065 needs the bank)
    Ram { addr: u16 },           // "ram:07c4"; KAM addresses are RAM addresses
    Kam,                         // "kam": the whole profile KAM range
    Adc,                         // "adc": all channels
    AdMux,                       // "admux"
    Supply,                      // "supply": logic 5 V and reset behaviour
    Cpu,                         // "cpu"
}
pub enum Node { Ad(u8), Vref, Ground, Vbat }
pub enum CrashKind { IsrDead, BackgroundHang, Halt }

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
    Crosstalk { from: Node, coupling: f64 },  // Ad(n): leakage between pins
    // Frequency and pulse inputs
    Dropout,                              // no edges; line idles at its bias level
    StuckLevel { high: bool },
    MissingPulses { drop: u32, every: u32 },        // drop `drop` of every `every` pulses
    DropProbability { p: f64 },                     // seeded, per pulse
    ExtraPulses { every: u32, width_us: f64, delay_us: f64 },
    FrequencyScale { factor: f64 },       // generator-driven pins only (BP, VSS, bench PIP)
    DutyShift { fraction: f64 },          // Hsi(n): comparator threshold drift
    Glitch { rate_hz: f64, width_us: f64 },         // Hsi(n), seeded
    // Outputs (what the load receives)
    LoadOpen,                             // no current: load never energised
    DriverShorted,                        // load always energised
    DriverWeak { on_delay_us: f64, off_delay_us: f64 },
    // Rails
    RailVolts { volts: f64 },             // VREF drift
    Ripple { volts_pp: f64, hz: f64 },    // Rail(Vref|Vpwr)
    Collapse,                             // Rail(Vref): module off, through the power gate
    Dip { volts: f64, ms: f64 },          // Rail(Vpwr|Kapwr)
    // Plant components (§1.5)
    ComponentFailed,                      // coil open, VR lost, pump dead, injector stuck shut
    Flow { factor: f64 },                 // injector clogged (< 1 only), weak pump
    StuckAt { pos: f64 },                 // 0..1: ISC, EGR, thermostat, injector (1 = open)
    Sticky { deadband: f64, slip: f64, tau_s: f64 },  // slip ≥ deadband; slip = 0 means backlash only
    FlowGain { factor: f64, offset: f64 },            // carboned ISC
    Leak { amount: f64 },                 // g/s (injector), mm² (intake), share (exhaust leak)
    DeadTime { extra_us: f64 },
    Atomisation { loss: f64 },            // 0..1 unburned share for that cylinder
    Compression { factor: f64 },          // 0..1 (FE); > 1 allowed from EP5 (carbon)
    Misfire { p: f64, load_slope: f64 },  // per event, seeded
    Restriction { kpa_at_ref: f64 },      // exhaust, fuel filter
    CamOffset { teeth: i8 },
    Pressure { kpa: f64 },                // fuel regulator
    // Ignition (§1.7); ComponentFailed is the primary gate
    TfiModuleFailed { pip_too: bool },    // false: spark only; true: PIP dropout too (F1 overlay)
    SecondaryOpen { gap_kv: Option<f64> }, // burn gate; None never bridges (FE), Some bridges at V_req + gap_kv (EP4)
    Breakdown { kv_limit: f64, spread_kv: f64, temp_slope_kv_per_c: f64, damp_kv: f64 }, // EP4
    WeakSpark { energy_factor: f64 },     // 0..1; EP4
    PrimaryShort { r_ohms: f64 },         // against the plant's primary R (UNKNOWN default, Q25); EP4
    Crossfire { to_cyl: u8, p: f64 },     // CapTower only; EP4
    // Module (§1.6)
    BrownoutAt { volts: f64 },            // Module(Supply): overrides power.rs brownout_v
    ClockScale { factor: f64 },           // Module(Clock)
    ClockStop,                            // Module(Clock)
    ByteXor { mask: u8 },                 // Module(Rom|Ram): for Ram, a one-off flip at install
    BitStuck { bit: u8, level: bool },    // Module(Rom|Ram|AdMux)
    Corrupt { p_bit: f64 },               // Module(Kam): at each power-off edge, seeded
    LossOnDip { below_v: f64 },           // Module(Kam): needs a KAPWR model
    Crash { kind: CrashKind },            // Module(Cpu)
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
    RpmBand { lo: f64, hi: f64, slot: u64, p_on: f64 },  // cracked joint: active in an RPM band
    Burst { mean_on: u64, mean_off: u64 },        // seeded
    Thermal { on_above_c: f64, off_below_c: f64, source: HeatSource }, // §1.7: component targets on the engine plant only
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeatSource { Coolant, UnderHood }        // UnderHood: the module temperature model (§2.3)

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub id: FaultId,
    pub target: FaultTarget,
    pub kind: FaultKind,
    pub schedule: Schedule,
    pub seed: u64,          // always explicit in the log; default = id
    pub label: Option<String>,
    pub origin: Origin,     // Command | Routine(run id) | Ui | Pad: routines clear their own
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaultSet { faults: Vec<Fault>, next_id: FaultId }

impl FaultSet {
    pub fn add(&mut self, map: &TargetMap, spec: FaultSpec, now: u64, plant: PlantKind) -> Result<&Fault, String>;
    pub fn clear(&mut self, which: Clear) -> Vec<FaultId>;      // id | label | target | all | origin
    pub fn compile(&self, map: &TargetMap, clock_base: u64) -> Compiled;
    pub fn status(&self, map: &TargetMap, now: u64) -> Vec<FaultStatus>;  // pending/active/expired
}

pub struct Compiled { pub pins: PinFaults, pub loads: LoadFaults, pub plant: PlantFaults, pub module: ModuleFaults }

/// One shared spec parser for the session, routines and the UI ("ect open for 2").
pub fn parse_spec(text: &str) -> Result<FaultSpec, String>;

/// One shared apply point (the controller C2 pattern, §2.4): checks every value before writing any.
pub fn apply(set: &mut FaultSet, map: &TargetMap, spec: FaultSpec, now: u64, plant: PlantKind) -> Result<FaultId, String>;
```

Reconciled names: `Flow{factor}` is **< 1 only** for injectors (clogged); a leak flows with no pulse and is `Leak`. A plug lead is the existing `Lead(n)` for both the misfire and the §1.7 secondary kinds. `Misfire` stays the cause-free kind; the §1.7 kinds model the physical cause.

`Pattern::Thermal` is not a pure function of states, so it does not fit the periph `Window` (§2.3). It is refused on pin, load and module targets. On a component target the plant evaluates it each 1 ms step, with the hysteresis latch in the plant's `FaultRuntime` entry (`Clone` state), so snapshot and replay stay exact. The first text's Component examples `"inj3-flow"`, `"vacuum-leak"` and `"thermostat stuck"` become `cyl3 injector flow`, `intake-leak` and `thermostat stuck` (`StuckAt` on `Component(Thermostat)`).

**Target map.** There is already an `engine::IoMap` (engine.rs:134-170, `IoMap::a9l()` at :158) with five fields (`pip_hsi`, `idm_hsi`, `spark_hso`, `inj_hso`, `inj_bank`). Its Debug is the golden `tests/data/a9l-config.txt` (tests/ledger_gufb.rs:94-123), and E4 D3 forbids new fields in `EngineConfig`, `IoMap` and `A9lReadings`. So the fault map is a separate type, **`faults::TargetMap`**, built from data, not Rust constants:

- names, pins and aliases: `StrategyLedger.signals` (ledger `[signals]`, ledger.toml:4448-4501; `Signal` ledger.rs:503, parsed at :1304), with `ledger::Pin` (ledger.rs:191: Ad/Hsi/Hso/Lso/Bidi/PortIn/PortOut) in place of a new `Pin` enum. Rails are a separate `Rail` enum, since the ledger has no rail pins;
- plant-driven masks: `EngineProfile.driven_ad`/`driven_hsi`;
- spark channel: `[plant.ignition] output` (ledger.toml:4555-4556; E4 S6);
- injectors and banks: `EngineProfile.inj_hso`/`inj_bank`, plus `injector_cylinders` after E4;
- ISC, AM, EVR: `EngineProfile` `Pin`s after E4 S6 (`isc` lso or hso; `am1`/`am2` lso, bidi or port_out);
- bench lines: `BenchProfile`; STI/STO: `SelfTestProfile` (E4 F10 makes STO an `lso` or `hso` `Pin`);
- coils: `IgnitionKind::coils()` (ignition.rs:1045); cylinders: the engine geometry.

**Electrical class and open bias** (thermistor, ratiometric 3-wire, absolute with divider and VCAL, HEGO inverted, switch on A/D, frequency, pulse, load) are **new ledger data**, as per-signal keys or a `[faults]` section, each with a label. They need a gate: either a new `Capability::Faults`, or named targets under `labels` and code expectations under `self_test` (owner decision, §4). Either way every profile read gets a `CONSUMERS` row (ledger.rs:114-144) and a gate comment, checked by `consumers_match_the_gate_sites` and `every_profile_read_is_a_listed_consumer` (tests/ledger_format.rs:514, :548). "A9L, else generic" becomes "a ledger with signals, else raw `ad:N`/`hsi:N`/… and module targets only". Once PATS profiles exist, a PATS-link fault is a profile-pin target like any other.

```rust
pub struct TargetDef {
    pub name: String, pub aliases: Vec<String>,
    pub pin: ledger::Pin, pub class: Class, pub src: String,   // from the ledger entry
    pub expect: Vec<Expect>,                                   // §1.3 rows, labelled
}
pub enum Class {
    Thermistor, Ratiometric3Wire, Absolute { volts_per_count: f64, vcal_scaled: bool },
    Hego { inverted: bool }, SwitchAd, Frequency { vref_powered: bool }, Pulse,
    LowSideLoad { occ: bool }, HsoLoad, Internal,
}
pub struct TargetMap { pub targets: Vec<TargetDef>, pub vref: f64, pub open_bias_v: ClassBias,
                       pub cylinders: u8, pub coils: u8 }
impl TargetMap { pub fn from_profile(ledger: &StrategyLedger, prof: &EngineProfile) -> TargetMap; pub fn raw() -> TargetMap }
```

**From volts to counts.** Each named analog fault is evaluated in pin volts and passed through the class transfer:

- linear: counts = V/VREF × 1023;
- HEGO: `engine::ego_counts` (engine.rs:200-203; inverted: 1367 − 1137 V, clamped 0-1000), with `ego_inverted` from `[plant.inputs]` (ledger.toml:4553);
- VPWR: `[plant.inputs] vpwr_volts_per_count` 0.02737 (ledger.toml:4548).

The result is clamped to 0..1023. Raw `ad:N` targets take counts directly.

**Spec examples** (one grammar for the session, routines and the UI): `ect open for 2`, `tp short-ground`, `isc stuck 0.2`, `isc sticky 0.03 slip 0.06`, `cyl3 injector flow 0.5`, `cyl3 injector leak 0.3`, `cyl3 injector deadtime 300`, `cyl5 compression 0.4`, `cyl2 misfire 0.1 load 0.3`, `intake-leak 4`, `egr stuck open`, `exhaust1 restricted 20`, `exhaust-leak1 0.1`, `thermostat stuck 0`, `cam 1`, `fuel-pump flow 0.7`, `vref ripple 0.2V 120Hz`, `rom:9ff0 xor 01`, `ram:0400 bit 3 stuck 1`, `kam corrupt 0.001`, `cpu crash isr-dead`, `clock x0.8`, `act crosstalk vref 0.5`, `pip duty +0.1`, `coil1 open`, `coil-pack failed`, `lead3 open`, `coil-wire open`, `tfi-module failed pip-too`, `tfi-module failed when hot 95..85`, `coil2 breakdown kv 18 spread 2 temp 0.05`, `coil1 weak 0.4`.

### 2.3 Periph and bus changes (pin, load and module overlays)

```rust
// periph.rs
#[derive(Clone, Default)]
pub struct PinFaults {
    pub ad_mask: u16,
    pub ad: [AdChain; 16],        // small Vec of (Window, AdOp) per channel
    pub ad_module: Option<AdModule>,  // Adc gain/offset, AdMux, Ripple (§1.6)
    pub hsi_mask: u8,
    pub hsi: [HsiFault; 8],
}
#[derive(Clone)]
pub enum AdOp {
    Force(u16), Affine { mul_q16: i32, add: i32 }, Noise { amp: u16, seed: u64 },
    Hold { captured: Option<u16> }, Thermistor { series_ohms: f64, bias_ohms: f64 },
    Crosstalk { from: NodeSrc, coupling_q16: i32 },
}
#[derive(Clone, Copy)]
pub struct Window { start: u64, end: u64, period: u64, on: u64, slot: u64, p_on_q32: u32, seed: u64 }
impl Window { #[inline] pub fn active(&self, s: u64) -> bool { /* pure function of s */ } }

#[derive(Clone, Default)]
pub struct HsiFault { win: Window, force: Option<bool>, drop: DropRule, extra: Option<ExtraRule>,
                      duty_shift_q16: i32, glitch: Option<GlitchRule>,
                      freq_scale_q16: u32, pulse_n: u64, suppressing: bool }

#[derive(Clone, Default)]
pub struct LoadFaults { pub hso_open: u16, pub hso_on: u16, pub hso_delay: [(u32, u32); 16],
                        pub lso_open: u8, pub lso_on: u8,
                        pub bidi_open: u8, pub bidi_on: u8, pub ext: Vec<(u16, u8 /*open*/, u8 /*on*/)>,
                        pub windows: Vec<(Window, LoadBit)>, pub los: Option<BoardLos> }
```

Integration points (main `3452c32`):

| Where | Change |
|---|---|
| `Periph` struct (periph.rs:205) | Add `pin_faults`, `load_faults`, `hsi_driven: u8`, and load-side twins of **all three** module-side views the plants read: `hso_load_records: [HsoPinRecord; 10]` (beside `hso_records`), `hso_load_edges: [HsoEdgeRing; 10]` (beside `hso_edges`, :289; the spark decode reads edges, engine.rs:970, and E4 D11/D12 read the rate and an edge cursor) and `hso_load_pins: u16` (beside `hso_pins`; E4 D11's fallback) |
| A/D sample (periph.rs:694-697) | In order: mux fault (choose the channel); `ad_inputs`; the per-channel chain; `Crosstalk` (reads the other channel's driven value); module `Adc` gain and offset; `Ripple` on absolute-class channels; clamp 0..1023. With no fault: `let raw = self.ad_inputs[ch] & 0x3FF; self.ad_result = if ch >= 13 { 0 } else if self.pin_faults.ad_mask >> ch & 1 == 1 { self.pin_faults.ad_apply(ch, raw, self.states) } else { raw };`. Noise = `splitmix64(seed ^ ch << 56 ^ states)`, so it is a pure function of time and seed, never of call cadence |
| HSI: `hsi_pins` (:522), `set_hsi_pins` (:527), `set_hsi_pins_at` (:534), `timer_at` (:635), `run_hsi_schedule` (:640), `run_hsi_generators` (:655) | Split pin levels into **driven** (what the harness, plant schedule and generators set) and **seen** (after faults). `set_hsi_pins_at(new_driven, t)`: driven := new; seen := overlay(driven, edges, states); `changed = self.hsi_pins ^ seen`; the rest as today. Generators and the schedule toggle `hsi_driven`, not `hsi_pins`, and apply `freq_scale` to `half` while the window is active. Missing pulse: on a driven rising edge the rule says drop, so `suppressing = true` holds the seen bit until the driven falling edge (no polarity inversion). Extra pulse and `Glitch`: push `(at+delay, lvl)`, `(at+delay+w, !lvl)` into `hsi_schedule`, marked as fault edges that skip the counters. `DutyShift` moves both seen edges. Clearing a fault recomputes seen from driven: at most one edge, timed now. `set_hsi_pins_at` now also pushes into `hsi_edges` (:540-543): it records **seen** edges, the module-side rate (INFERENCE; decide in F1). Neither `ignition-switch` nor E4 changes `tick` or `set_hsi_pins_at` (FACT, `git diff main...ignition-switch`; ignition-switch D18: "no capture flag on `set_hsi_pins_at`"), so faults is the first to change them |
| `hsi_pins()` callers | Keep it as "seen" (SFR 0x0B and the captures). Add `hsi_driven()`. **Callers that merge levels switch to `hsi_driven()`**: session.rs:2942-2943 (`apply_inputs`) and ui/src/machine.rs:818-819. Other readers: session.rs:1501, :1554 (`inputs`) and UI tests |
| HSO pins (`set_hso_pin`, periph.rs:758; pushes `hso_edges` at :766, :772) | After the module record, update `hso_load_records[ch]`, `hso_load_edges[ch]` and `hso_load_pins` with `high_load = (high && !open) \|\| on`, delayed by `DriverWeak`. Open: no pulses reach the plant. Shorted: a constant high from activation |
| LSO / BIDI / ext outputs | A load-view form of `Pin::output_on(lso, bidi, bus)` (ledger.rs:261-268): `p.load_output_on(pin, bus)` = `(latch & !open) \| on` for active windows. One seam then covers the bench (harness.rs:112; ledger.rs:607, :613), FPM and E4 S7's AM read (`prof.am1.output_on(...)`). The latch and SFR readback stay as commanded (periph.rs:421-438) |
| Input ports (`peek_mem`, bus.rs:186-194; `set_input_port` :196; `input_ports` :34) | Overlay `(v & !force_mask) \| force_val` for faulted registered ports (FPM `port:0930.2`). `Bus` gets `pub port_faults: Vec<(u16, u8, u8, Window)>` |
| `Periph::reset` (periph.rs:367) | Leaves `pin_faults` and `load_faults` alone: the wiring is outside the chip, like generators |
| `tick` (periph.rs:676); `tick_unpowered` (branch periph.rs:681) | Window-boundary check (below), in both |

**Window boundaries must fire on time, not only on edges.** HSI seen levels and the load records are otherwise recomputed only when a driven or module edge arrives, so these would never take effect on time: `fault sti short-ground at 5` on a static pin; a stuck level on a stopped PIP; `DriverShorted` on an idle injector; `LoadOpen` starting mid-pulse. So `PinFaults`/`LoadFaults` keep `next_boundary: u64`, the earliest start, end or on/off change of any window. `tick` and `tick_unpowered` check `self.states >= next_boundary`, then:

- re-evaluate the seen HSI levels through `set_hsi_pins_at` with `timer_at(boundary)`, so the capture is tagged at the boundary;
- re-evaluate the load pins (`set_hso_pin`-style load update at `boundary`);
- recompute the next boundary.

`Random`, `RpmBand` and `Burst` patterns have a boundary at every slot. This costs one compare per tick.

**Runtime state survives reinstall.** `Hold.captured`, the HSI `pulse_n` and `suppressing`, the extra-pulse phase and the misfire and glitch RNG positions are state, not configuration. They live in a `FaultRuntime` map keyed by fault id inside `Periph` (and inside the plant for plant faults). `install(compiled)` replaces the configuration and keeps the runtime entries whose id is still present; it drops the rest. A reinstall (`fault_add`, `set_plant`, a power edge) therefore does not re-capture a stuck value or emit a spurious edge mid-pulse. After `reset`, the `Periph` is new and the runtime starts empty: a stuck value re-captures at the first conversion. That is the physical meaning of "frozen sensor" after a power-on reset, so it is accepted.

**Plants read the load view.** The simplest seam (INFERENCE): plant readers call `p.load_hso(ch)` (record, edges, pin) and `p.load_output_on(pin, bus)`, accessors that return the module view when no fault is installed. F3 then edits only those accessors and their call sites.

- `EngineSim::measure` (engine.rs:964): spark `SparkOut { record, edges }` (:970), injectors (:984-1000, record read :986), `self.bidi = p.bidir_out` (:1004), `lso_account` (:1022; called at :1006 and in `update` :1264-1266). **E4 S7 rewrites `measure`**: ISC from `hso_edges[ch].rate(now, 50 ms)` with a `hso_pins` fallback, bank-fire fuel from edge-ring cursors, AM via `Pin::output_on`. F3 follows that version.
- `attach` (engine.rs:774; `ignition.attach(&hso_records[..])` at :790, :831) seeds from the load view. Ignition-switch S3 splits off `sync_counters`, and `power_on(cpu)` re-syncs.
- `A9lBench::update` (harness.rs:95-116; masks with `occ_outputs` :64, reads `fpm_follows.output_on(..)` :112; ledger twins ledger.rs:594-615) reads the load view. An open coil then produces no OCC step, giving the KOEO 8x code, and a dead pump gives FPM 0 (96).

**Plant faults.**

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlantFaults {
    pub coil_open: u8, pub spark_out_open: bool, pub vr_lost: bool, pub pip_no_signature: bool,
    pub isc: Option<IscFault>,                 // StuckAt / Sticky / FlowGain
    pub cyl: Vec<CylFault>,                    // per physical cylinder: flow, leak, dead time, atomisation, compression, misfire
    pub ign: IgnFaults,                        // §1.7: burn gate, thermal cut-outs (below)
    pub intake_leak: f64, pub egr: Option<f64>, pub thermostat: Option<f64>,
    pub exhaust: Vec<ExhaustFault>, pub cam_offset: i8,
    pub fuel: Option<FuelSupplyFault>, pub battery: Option<BatteryFault>,
    pub windows: Vec<(Window, ComponentBit)>,
}
// harness.rs InputModel gains (defaulted, as ignition-switch S1 adds set_supply, vpwr, …):
fn set_plant_faults(&mut self, _f: &PlantFaults) {}
```

- `EngineSim` stores a copy and evaluates the windows at each 1 ms step (`step`, engine.rs:876).
- `ignition::Faults` (`ctl.faults`) is fed from `coil_open` and `spark_out_open` according to the §2.7 decision.
- `pip_no_signature` maps onto the existing `ctl.signature_pip` path (field engine.rs:534, read :922). It is an input to the scheduler; `ctl` is not overwritten, so clearing restores it.
- A component fault with no engine plant is refused at `add` ("coil2 needs the engine plant"). Ignition targets are also checked against the ignition kind: `TfiModule`, `CoilWire`, `DistributorCap`, `CapTower` and `Rotor` only on TFI; `CoilPack` and `EdisModule` only on EDIS; `Coil(n)` up to `IgnitionKind::coils()` (ignition.rs:1045); `Lead(n)` and `CapTower(n)` up to the cylinder count. A change of ignition kind that leaves a fault without its part reports it as inactive, as `coil_open` bits do today (ignition.rs:141-143).
- `set_plant_faults` is pushed at the same sites where ignition-switch D19 pushes `Supply`: session `plant`, UI `after_swap`, machine rebuilds.

**Ignition plant changes (§1.7).**

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IgnFaults {
    pub per_coil: Vec<CoilState>,        // energy factor, breakdown parameters, primary R (EP4)
    pub per_cyl: Vec<CylIgnState>,       // lead, cap tower: burn inhibit, gap_kv, breakdown
    pub all_cyl: Option<CylIgnState>,    // coil wire, cap, rotor (TFI): every cylinder
    pub reverse_polarity: Vec<bool>,     // per cylinder, from the pack wiring (UNKNOWN default, Q29)
    pub thermal: Vec<(FaultId, ThermalRule)>, // Pattern::Thermal, evaluated in the plant
}
```

1. **Primary gate.** Unchanged code (ignition.rs:388, :893). `Coil(n)` counts from 1 and sets mask bit n − 1 (coil A = bit 0). `PlantFaults.coil_open` is compiled from `Coil(n)` and `CoilPack` `ComponentFailed`, and from `TfiModule` `TfiModuleFailed` (bit 0). It reaches `ctl.faults` as §2.7 decides; under option (a) the engine setting's `coil_open` is an alias that adds or clears these faults. `pip_too` also installs a PIP `Dropout` in the pin overlay (F1). `EdisModule` failed writes `vr_lost`.
2. **Burn gate.** One gate per cylinder event, decided in `EngineSim::apply_ignition` (engine.rs:934) for each `SparkEvent` from `s.cyl`, `s.partner` and `s.coil`. `Misfire` (§1.5.3) and the §1.7 secondary kinds feed it. A non-burning event keeps its IDM edges (they were already scheduled), is not stamped as burned, and adds to a new counter `burn_misses[cyl]`. On EDIS a series fault on the lead of `s.cyl` or of `s.partner` stops the event.
   - FE: hard kinds only (`SecondaryOpen{gap_kv: None}`, `ComponentFailed` on a lead, tower, wire, cap or rotor), so no RNG draw.
   - EP4: the voltage test. V_avail = V_nom × √energy_factor × f(vbat, dwell), capped at kv_limit − temp_slope × (T − 20) − damp_kv × humidity. V_req = V_p(p_spark, gap) × (reverse ? `reverse_polarity_factor` : 1) + gap_kv + V_waste (the partner plug at exhaust pressure). It burns if V_req ≤ V_avail; with a spread, with probability 1 − Φ((V_req − V_avail)/σ), drawn from `splitmix64(seed ^ event k)`. p_spark is the cycle.rs pressure at the spark angle. The V_p form is INFERENCE (Paschen-like); its constants are UNKNOWN (Q30).
3. **Per-event torque accounting.** The burn record holds the outcome of each cylinder's latest *expected* event, taken from the crank. An expected event with no `SparkEvent` by its TDC (primary gate, SPOUT lost) counts as a miss, as does a burn-gate miss. Torque uses Σ burn_i in place of `fired` (:1127). This is the `burn_i` of §1.5.3. With no fault installed the legacy freshness count stays on that branch (§1.5.5).
4. **Exhaust O₂ term.** Per bank, m_b = burn misses ÷ expected events over the last cycle. It acts on the exhaust-side λ, beside the thermactor term (:1096-1099), not on `s.lambda`, which feeds torque: `lambda_exh = l / (1 − w·m_b)` (unburnt charge reads as excess air), with the divisor clamped at 0.25 and the result capped at λ 4 like the existing cap (:1083), so every cylinder dead (m_b = 1, w = 1, as in test 63) reads full lean and never divides by zero. w ∈ [0, 1] is UNKNOWN (Q35): a hot zirconia sensor partly re-equilibrates HC and O₂ on its electrode. With m_b = 0 the branch is skipped, so no-fault numbers do not move. It also applies to today's `coil_open` misses, so the coil-open λ figures (`e8_free`, `edis_a9l` λ assertions) will move (§3).
5. **Module temperature** for `HeatSource::UnderHood`: T_mod = ambient + k × (ECT − ambient) + run_heat, first order with τ about 5 min, scaled by `warmup_rate`. The form is INFERENCE; real TFI and EDIS module temperatures are UNKNOWN (Q33). `Coolant` uses ECT directly.

**Module overlay (§1.6).**

- **Memory faults** (bus.rs). `Bus` gains `mem_faults: Vec<MemForce { addr, and: u8, or: u8, xor: u8, orig: u8 }>` and a `mem_fault_any: bool` guard.
  - ROM (`ByteXor`/`BitStuck`): at install `orig = mem[a]`, then `mem[a] = ((orig ^ xor) & and) | or`; on clear restore `orig` and re-apply `edits` if one covers `a`. ROM writes are already ignored (bus.rs:223-226), so the value holds.
  - RAM `BitStuck`: in `write8`'s RAM arm (bus.rs:228-236), `if mem_fault_any { v = force(a, v) }`; at install, also force the current byte.
  - Re-apply after `harness::key_cycle` (harness.rs:133), the power layer's off edge, session `reset` (session.rs:1317-1333, after the edits loop) and `write_ram` (session.rs:1666).
  - Keep fault bytes out of `edits`, `undo_edits` and the image export (session.rs:1247): export from image + edits, not from `mem`.
  - KAM `Corrupt`: at each power-off edge, flip each bit of the KAM range with probability `p_bit`, from `splitmix64(seed ^ power_cycle)`. It hooks the same points as `kapwr` (§2.8).
- **Crash.** `IsrDead` masks interrupts; `BackgroundHang` parks the PC in a self-loop with interrupts on; `Halt` stops `cpu.step` while the timer runs.
- **Clock.** `Timebase { states_per_world_s: f64 }`, default `STATES_PER_SECOND`, passed to the plant (`InputModel::set_timebase`, defaulted). Every constant `SPS` user (engine.rs, ignition.rs, sto.rs, harness.rs:167, the session conversions, routine.rs:1000, details.rs) reads it. The CART keeps world time (cart.rs:66, :71). `run seconds` and plant physics use world seconds; fault schedules stay in session states, so replay is exact; a schedule written "at 5 s" is converted with the timebase in force when it is added, and the status reports both. `ClockStop`: the loops skip `cpu.step` and `periph.tick` but advance the plant and `states` through an idle path (ignition-switch's `tick_unpowered` with no timer and no watchdog).
- **Board LOS** (load view, off by default, installed by the profile as `[plant].los`, active for every run):

  ```rust
  pub struct BoardLos {
      pub cpu_ok: LoadBit,        // A9L: lso:6 (listing header line 75)
      pub timeout_states: u64,    // UNKNOWN (Q20); parameter, labelled
      pub inj_pw_states: u64,     // E7 INFERENCE 3.0 ms; SFI-MA UNKNOWN (Q16)
      pub routed: Vec<(LoadBit, LosLevel)>, // FP on, STO on, injectors = PIP pulse, ISC/EGR/AM off
  }
  ```

  Each LSO bit-6 edge retriggers the monostable. A9L's pulse is about 2.6 µs wide every 1-2 ms, so both edges must be seen in periph, not sampled at the run-command rate. On expiry the load view takes the LOS levels, the injector loads get `inj_pw` from each driven PIP rising edge (`hsi_driven`), and SPOUT counts as undriven. A9L keeps CPU_OK alive, so normal runs are unchanged.

**Clock base.**

- `Session` has no base yet: `now_s` = `periph.states` (session.rs:1253-1254), and reset rebuilds the CPU. So `Session` gains `clock_base: u64`, and `session_now = clock_base + cpu.states`. In `reset` (session.rs:1318), add the old `cpu.states` to `clock_base` before the rebuild. `key_cycle` keeps states; ignition-switch D23 makes power edges keep counting states, so they need no rebase.
- `compile(map, clock_base)` subtracts the base, so periph windows are in `cpu.states`.
- `load` clears the faults: a new image means a new module (controller C2: "a load starts a new log").
- The UI uses **`run_states`** (ui/src/machine.rs:420, advanced at :1027, reset only on load at :503) as its fault clock; C2 already uses it for `t_s` (:701). `generation` (:404, bumped at :555) is a change counter, not a clock.

### 2.4 Session / API (agents and LLMs, via `eec-bench` JSON)

New `Command` variants (session.rs:262), with `to_value` (:420), `changes_state` (:597), `name` (:649) and dispatch (`execute` :1129, match :1148):

```rust
FaultAdd { spec: FaultSpecValue },          // structured fields, or {"spec":"ect open for 2"}
FaultClear { which: Clear },                // {"id":3} | {"label":"x"} | {"target":"ect"} | {"all":true}
Faults,                                     // read-only: list with status
FaultTargets,                               // read-only: TargetMap with classes, kinds allowed, expectations
```

- **One apply point** (controller C2's pattern, `9051e87`, controller.md:3-10). `faults::apply(..)` is shared, as `session::apply_engine_settings` (session.rs:3037) is, and checks every value before writing any. `Session` calls it from `FaultAdd`; the UI calls it from `Machine::fault_command(spec, Origin)`, logged with `t_s` like `engine_command` (ui/src/machine.rs:693-713). There is no second validator. Routine writes stay unlogged (controller.md:10).
- `FaultAdd` and `FaultClear` change state and are logged with every resolved field: absolute `from`/`until` in session states, `seed` and `id`. A replay is then exact even when the user wrote "now" or left the seed out. `Faults` and `FaultTargets` are read-only.
- `State` (session.rs:896) gains `faults: FaultSet`, so snapshots carry it; on `ignition-switch` it also gains `power` and `phase` (S4), and faults sit beside them. `Session` gains `clock_base` and `map: TargetMap` (built at load from the ledger and profiles).
- `after_power` (session.rs:2888), `set_plant` (:1593) and the power-layer edges call `install_faults(st, map, clock_base)`: write `Compiled` into `cpu.bus.periph`/`bus` and call `plant.set_plant_faults`.
- `apply_inputs` (session.rs:2915) uses `hsi_driven()`.
- `inputs()` (session.rs:1531) adds `ad_seen` (per channel, the value a conversion now would give), `hsi_seen` vs `hsi_driven`, and `faulted_ad` / `faulted_hsi` masks.
- `engine_status` (session.rs:3120) adds `faults: [ids]`.
- **The `module` field** ("module noticed") reads, each through a new `CONSUMERS` name:
  - `self_test.stored_codes` (ram 0x7C4, count 5; ledger.rs:529-530, no consumer yet), decoded through `self_test.code_table` (scalar 0x7143; BCD bytes, 0x51 = code 51; ledger.toml:2955-2966);
  - Fmem, through the phase role `fmem` (`[phase] fmem`; `PhaseReadout` on `ignition-switch`, phase.rs:709, read :806) or a new self-test role;
  - Fmem_monitor, through a new `[ram.fmem_monitor]` 0x382 word (no ledger entry yet; F0).

  `A9lReadings` is not changed: its Debug is the golden `a9l-readings.txt` (ledger_gufb.rs:111), and ignition-switch D15 and E4 D3 freeze it.
- Bench crate: `COMMANDS` entries (bench/src/lib.rs:85) with field tables, so `help` documents them, and `parse_command` arms (:593). Tests go in the test module (from :916; `help_lists_every_command_and_field` :1068). New commands bump `variant()` (bench/tests/bench_a9l.rs:166) and `seen.len()` (49 now, :309), as ignition-switch S4 and copy-details did.

Validation (errors are values, as session.rs:27-28 promises):

- unknown target: the error lists names and suggests the nearest;
- kind not valid for the class, e.g. "FrequencyScale applies to generator-driven frequency inputs (bp, vss; pip only without the engine plant)", or "LoadOpen applies to outputs";
- parameters finite and in range (a `check` like `engine::Control::check`, engine.rs:502);
- at most 64 faults; `from` not in the past; `every ≥ 1`, `drop < every`;
- component targets need the engine plant; cylinder and coil indices within the geometry; named targets need a ledger with signals;
- `Rom` outside `image_first..=image_last`, `Ram` at or above `rom_start` or in SFR space 0x02-0x0F, are refused;
- a kind whose phase is not built yet is refused, naming the phase (`Collapse`/`Dip` before the ignition switch merges; `Crash{Halt}`, `ClockStop` before M4; the EGR gas effect before EP3).

Example exchange:

```json
{"cmd":"fault_add","target":"ect","kind":"open","for":20,"label":"ect-wire"}
{"ok":true,"cmd":"fault_add","id":1,"target":"ect","pin":"ad:8","class":"thermistor",
 "effect":{"counts":1023,"note":"pulled up to VREF; any count above 935 behaves the same (limit FACT 0x8eda)"},
 "from_s":12.0,"until_s":32.0,"seed":1,
 "expect":[{"when":"koeo","codes":[51],"label":"FACT 787a, measured"},
           {"when":"continuous","codes":[51],"fmem":"Cfmflag","label":"FACT 73b7/7681, measured; needs Vip_enable and Cranking=0"},
           {"when":"inline","effect":"ECT replaced by ACT, else 150 °F","label":"FACT engine-sim §6.1, measured"}]}
{"cmd":"faults"}
{"ok":true,"cmd":"faults","faults":[{"id":1,"target":"ect","kind":"open","status":"active",
 "seen_counts":1023,"module":{"fmem":false,"stored":[]}}]}
```

The `module` field is "module noticed" (FMEM bit, stored code), separate from `status` ("fault present"). An LLM can then poll for the strategy's reaction without knowing addresses.

### 2.5 Routine DSL (routine.rs)

New steps, parsed by the shared `faults::parse_spec` so that a routine cannot set what the command refuses (the same principle as `Control::check`, routine.rs:31-33):

```text
fault ect open                       # until cleared or the routine ends
fault tp short-ground for 2          # seconds
fault tp short-vref at 5 for 10      # starts 5 s from now
fault ect open intermittent 0.2/1.8 for 20     # on/off seconds
fault ect dropouts 30% slot 0.1 seed 7 for 20  # random, seeded
fault maf gain 0.8                   # implausible but in range
fault ego1 offset +0.2V
fault pip missing 1/8                # drop 1 of every 8 PIPs
fault pip extra every 16 width 50us
fault bp frequency x0.85
fault fp open                        # output
fault inj3 open
fault vref open
fault coil2 open                     # component: needs the engine plant
fault lead3 open                     # ignition secondary (§1.7): burn gate, IDM continues
fault tfi-module failed when hot 95..85   # Pattern::Thermal, °C on/off
fault isc sticky 0.03 slip 0.06      # engine hardware (§1.5)
fault cyl5 compression 0.4
fault kam corrupt 0.001              # module (§1.6)
fault ad:8 counts 1023 as f1         # raw target, labelled
clear fault f1 | clear fault ect | clear faults
expect code 51                       # in the latest KOEO stream, either side of the separator
expect code 51 hard | expect code 51 continuous | expect no code 51
expect stored 51                     # A9L KAM bit (Continuous Memory) without running KOEO
expect fmem ect | expect not fmem tp # Fmem_flags bits by name
```

- `Action` (routine.rs:208) gains `Fault(FaultSpec)`, `ClearFaults(Clear)`, `ExpectCode { code, side: Any|Hard|Continuous, present }`, `ExpectStored { code, present }` and `ExpectFmem { which, set }`.
- New `Signal`s (routine.rs:81) for flags: `fmem-ect`, `fmem-act`, `fmem-tp`, `fmem-maf`, `fmem-bp`, `fmem-evp`. These are module-only (`module_only`, routine.rs:149).
- `expect codes` stays an exact match on the latest fast block (routine.rs:855-867). `expect code` is the membership form: hard = before the "10" separator, continuous = after it.
- `uses_self_test` (routine.rs:881) includes `ExpectCode`, `ExpectStored` and `ExpectFmem`.
- `RoutineHost` (routine.rs:495) gains, each with a **default** (as ignition-switch S5 does for `set_key`, `phase` and `phase_history`):

  ```rust
  fn add_fault(&mut self, spec: &FaultSpec) -> Result<FaultId, String> { Err("faults are not available here".into()) }
  fn clear_faults(&mut self, which: &Clear) -> Vec<FaultId> { Vec::new() }
  fn stored_codes(&mut self) -> Option<Vec<u16>> { None }   // ledgers with self_test.stored_codes
  fn fmem_flags(&self) -> Option<u8> { None }
  ```

  Four implementors: `Session` (session.rs:2832), `BenchHost` (routine.rs:998), `Machine` (ui/src/machine.rs:1073) and `StubHost` (ui/src/copy_lint.rs:316).
- `needs_engine` (routine.rs:876, :893) returns true only for component faults. A KOEO fault routine runs on the bench.
- `RoutineRun::end` (routine.rs:620) clears faults with `Origin::Routine(this run)`, as it releases STI and restores the warm-up rate. `fault … keep` opts out. The existing `spark-out open|connected` and `coil A-D open|ok` lines (routine.rs:26-27) and their `faults_was` restore (:620, :628) become aliases of `fault spout open` and `fault coilN open` under the §2.7 decision.
- The `stop` step stays "engine off with the key On" (ignition-switch D5), so test 14's spin-down stays valid; ignition-switch adds `key off`.
- New built-in routines (`BUILTIN`, routine.rs:56-67, 10 routines today). The copy lint runs every built-in routine's log lines through `StubHost`, so they must pass it (INFERENCE from the stub host's role):
  - `fault-ect-open.routine` (KOEO 51);
  - `fault-tp-ground.routine` (running: a 20 ms glitch, substitution only; then 0.2 s, FMEM and stored 63);
  - `fault-pip-dropout.routine`;
  - `fault-fuel-pump.routine`;
  - `fault-injector.routine`;
  - `fault-cylinder-balance.routine` (FE: `cyl3 injector flow 0`, tip, wait ≥ 185 s, expect 30).

### 2.6 UI (emulator/ui)

The UI rules are enforced by code (ui-polish `7d3a207`, ui-tips `ce3dc26`): a glossary entry and tooltip for every term, the copy lint on every string, shots only from the headless harness, and the driven-signal rule. **User-injected faults are switches; strategy- or plant-driven values (FMEM, stored codes, LOS active, brown-out) are indicators**, never toggles.

- **`Machine`** (ui/src/machine.rs:367) gains `faults: FaultSet` and the `TargetMap`; `install_faults()` called from `after_swap` (:538) and `apply_inputs` (:778), using `hsi_driven()` at :818; and `fault_command(spec, Origin)`, which calls the shared `faults::apply` and logs with `t_s` from `run_states`. The UI keeps `Machine` (controller C2 Q1).
- **Faults view**: a tab in the Instruments window (instruments.rs: the tab is `tab: usize` at :42; `render` :274), mirrored as a bottom tab (`TABS`, panels/bottom.rs:20).
  - List rows: id, target → pin, kind, schedule, a **status** chip (pending/active/expired) and a **module** chip (FMEM bit, stored code). Clear and "clear all" buttons.
  - Add form: a target picker grouped Inputs / Outputs / Rails / Engine / Module (from `FaultTargets`); a kind picker filtered by class; parameters; schedule.
  - Presets as named data that controller C5's fault quick menu can read (controller.md:186, :350): ECT open, TP short to ground, PIP dropout, fuel-pump relay open, injector 3 open, VREF lost, ISC sticky, cylinder 5 low compression, KAM lost, coil 1 open, plug lead 3 open, TFI module cuts out hot. Also a free-text spec box using `parse_spec`.
- **Gauge badges**: `Gauge` (gauge.rs:10) gains `badge: Option<(String, u32)>`. Amber "FAULT" means a fault is active on a signal behind the gauge; red "FMEM" means the module flagged it. The gauge values come from `DashValues` (instruments.rs:399, built in `render_dash` at :511): Coolant ← ect; Volts ← vpwr; Load ← maf, tp; RPM ← pip; Spark ← spout, idm; AFR ← inj*, ego*, cylinder faults.
- **Lamps.** `DASH_LAMPS` (instruments.rs:390) is a `[&str; 10]`, lamp row :542; ignition-switch D7 keeps it, `ecu_mode` and CHECK ENGINE unchanged. An `FMEM` or `FAULTS n` lamp changes the array length and its tests (including the glossary, glossary.rs:1079), so it is an owner decision (§4). The alternative is a chip in the Faults view and beside the phase indicator. A read-only "LOS" indicator appears only when a board LOS model is installed.
- **Engine panel.** The fault-switch column already exists (`render_engine_controls` panels/engine.rs:235; faults column :290-296, :387; ui/src/controls.rs:338-340). Under §2.7 option (a) it stays and writes through `fault_command`.
- **Shots.** copy-details took shot 46 (shots.rs:618) and ignition-switch takes 47-51, so faults starts at **52**.

### 2.7 How the EDIS faults fit

E1-E3 built two fault switches as engine settings: `ignition::Faults { spark_out_open, coil_open }` (ignition.rs:138-145) is `EngineControls.faults` (engine.rs:539). It is set by `EngineSettings.spark_out_open`/`coil_open` through C2's `apply_engine_settings` (session.rs:3037, checks :3060-3066, writes :3108-3112), by the routine lines `spark-out open|connected` and `coil A-D open|ok` (routine.rs:26-27), and by the engine panel's switches (§2.6). The ignition reads it through `Moment.faults` (engine.rs:971) and `ignition.schedule(…, self.ctl.faults, …)` (engine.rs:927), not through a load view. `hso_load*` is not adopted anywhere (FACT: `git grep hso_load` is empty on main, `ignition-switch` and `edis-e4`).

| EDIS fault | Status | Proposal |
|---|---|---|
| SAW/SPOUT disconnected | Built as `ctl.faults.spark_out_open`. Test `pulling_the_saw_gives_los_at_ten_degrees_and_the_engine_keeps_running` (tests/edis_a9l.rs:201) | Owner decision. (a) `fault spout open` compiles to `PlantFaults` and writes `ctl.faults`; the engine command's two fields stay as aliases that add or clear a fault. (b) The HSO load view feeds `SparkOut`, and `spark_out_open` is retired. (a) keeps `edis_a9l` and the engine-panel switches unchanged and is smaller (INFERENCE) |
| Coil n open (TFI and EDIS) | Built as `ctl.faults.coil_open`, checked against the coil count (session.rs:3060-3066). The TFI gate is ignition.rs:388, the EDIS gate :893. Tests `an_open_coil_loses_its_cylinders` (edis_a9l.rs:258), `idm_per_firing_and_none_for_an_open_coil` (ignition.rs:1642) | A component fault (`Component(Coil(n))`, `CoilPack`, `TfiModule`) that writes the mask (§2.3, ignition block) |
| Secondary and breakdown faults (lead, cap, rotor, coil wire, tracking, weak coil) | Not built | The burn gate in the plant (§1.7, §2.3). Coils are driven by the TFI or EDIS module, not by a module pin, so every coil fault is a plant fault under **both** (a) and (b); the (a)/(b) choice only concerns SPOUT/SAW |
| EDIS module dead | Not built | `EdisModule` failed = no PIP and no IDM, the same effect as VR lost: it follows the VR-lost decision |
| VR lost | Deferred to E5 (ignition-edis.md:11) | Owner decision: a fault-layer component fault (`Component(Vr)`), or left in E5 |
| N cylinders | Profile `inj*` signals and `IgnitionKind::coils()` (ignition.rs:1045) | Targets are built from these |

### 2.8 Interface notes: ignition switch and controller

- **Ignition switch** (Off / Acc / On / Start; built on branch `ignition-switch`, `ignition-switch.md`; the line references below are from 281e4aa):
  - `src/power.rs`: `KeyPosition`, `ModulePower` (`new` :199), `gate` (:281), `power_down` (:325-338), `power_up`, `apply_key`, `slot` (:440). Faults are wiring and outlive key positions, so they persist through key-off (§2.1).
  - The power layer clears only the module's RAM outside KAM and its outputs at the off edge, so a fault held outside the module survives a key-off, a brown-out and a key-on.
  - **`kapwr` interrupted** hooks `ModulePower::power_down`, so KAM is cleared too while the fault is active, and the legacy `harness::key_cycle` in its four callers: session.rs:1360, routine.rs:1024 (`BenchHost`), ui/src/machine.rs:533 and src/bin/eec-run.rs:186. It must **not** be `ModulePower::new(kam: None)`: D9 defines `None` as "never powers off". KAM `Corrupt` hooks the same points.
  - **`vpwr` rail** faults (`Dip`, low volts, `Collapse` via the gate) reach `PlantView.vpwr` (from `InputModel::vpwr()`, branch harness.rs:40) or `Supply` (power.rs:148, :161), checked against `brownout_v` at power.rs:285. The ad2 pin fault does not.
  - **Brown-out, as built.** `ModulePower` checks the plant's VPWR every slot against `brownout_v`, default `BROWNOUT_V` = 8.0 V (INFERENCE, unsourced: `signal-characteristics.md:50`). It does so only when the strategy has a KAM range (the `key_cycle` capability); without one the module never powers off. Below the threshold the module powers off with `OffCause::Brownout { volts }`, and when VPWR returns it powers up from reset. Whether a real 8061 resets cleanly there is UNKNOWN (hardware). The plant's VPWR is the battery while the key gives VPWR, else 0. A `vpwr` fault is a lower plant VPWR, read at this check. The threshold has no session command yet: tests set it through `Session::power_mut`, unlogged, so a fault command for it would make such runs replayable.
  - **Battery, as built.** The mode-based battery is kept: 10.5 V cranking, 14.2 V charging above 500 RPM, 12.4 V at rest. The one change is that it charges only with the ignition on. The cranking 10.5 V stays above 8 V, so the stock battery never browns the module out.
  - **Deferred to this plan by D6**: the load-dependent battery (starter current against internal resistance and state of charge, engine.rs:1204-1210) and the fuel rail (bleed-down after key-off, pump relay open, §1.5.3). Both would move the G3 golden (`tests/ledger_gufb.rs`) and `a9l-config.txt`, so they live outside `EngineConfig`, and the rail acts in the injector fuel accounting that EDIS E4 rewrites.
  - New `InputModel` methods (branch harness.rs:37-60: `set_supply`, `vpwr`, `running`, `can_crank`, `power_on`, `engine`) are all defaulted; `set_plant_faults` and `set_timebase` are added the same way and pushed where D19 pushes `Supply`.
  - Start, crank and warm-up phases change when a fault is *noticed*: no `Chk_Sensors` before `Vip_enable` or while cranking (§1.2). The phase strip shows an `FMEM` badge from the strategy's failure-mode flags (0x00C5), so the phase and the FMEM indicator already sit together.
- **Controller.** UI and pad commands are stamped with emulated `t_s` (`run_states`), and the pad coalesces within 100 ms (`PAD_COALESCE_S`, ui/src/machine.rs:365). A fault command from the pad is **not** coalesced, as ignition-switch D4 does for key commands. Controller C5's fault quick menu reads the preset list (§2.6).

---

## 3. Tests

**Goldens faults must not move:** `tests/data/a9l-config.txt` and `a9l-readings.txt` (`ledger_gufb.rs:94-123`); `tfi_golden` `GOLDEN` and T33 as ignition-switch S3 left them; G3. `tfi_golden`, `engine_a9l`, `edis_a9l`, `routines_a9l` and `ledger_gufb` stay byte-identical with no faults installed.

**Unit, `faults.rs` (no ROM):**

1. `Window::active` exact at the `from`, `until`, `on` and `off` boundaries, in states. A `Random` pattern is identical for the same seed and differs for another.
2. Compile per class:
   - ECT open → `Force(1023)`; ground → `Force(0)`;
   - TP `Open{Vref}` → 0 and `Open{Return}` → 1023;
   - HEGO short to ground → `ego_counts(0.0, true)`;
   - `vref open` → TP 0, EVP 0, BP dropout, ECT/ACT untouched;
   - VREF 5.5 V → MAF, VPWR, HEGO and VCAL scaled by 5.0/5.5, TP unchanged.
3. Validation messages: wrong class, an unknown target with a suggestion, a component without the engine, a cylinder outside the geometry, a kind whose phase is not built, out-of-range parameters, the 64-fault limit.
4. `parse_spec` round-trips through `Command::to_value` and back, for wiring, engine and module specs.

**Periph (no ROM; in the test module at periph.rs:816-817):**

5. A/D overlay beats the plant: a model writes 512 before every instruction, a fault forces 1023, and the conversion is 1023. After clearing, the next conversion is 512, with no residue in `ad_inputs`.
6. `MissingPulses{1,8}` on a square wave: 7 of every 8 pulses are captured. Each dropped pulse is a whole pulse (seen level never inverted), and timer tags match the generator edges.
7. `ExtraPulses`: the glitch captures at the exact timer tags; extra pulses are not counted as pulses.
8. `StuckLevel` on a running generator, then clear: one edge, and the generator phase is unchanged (compare against `retune_keeps_the_phase_of_a_running_square_wave`, periph.rs:992).
9. Load overlay: `hso:6` open. The module `hso_records[6].sets` counts and `hso_load_records[6].sets` does not; `hso_load_edges[6]` stays empty; `hso_load_pins` bit 6 stays low. `DriverShorted` gives a constant high.
10. Noise determinism: the same seed gives an identical `ad_result` sequence over 10^5 conversions; changing the seed or the fault start changes it.
11. Faults survive `Periph::reset`.
11a. Boundaries fire on time: `sti short-ground at 1 for 2` on a static pin gives exactly two HSI3 edges, tagged with the timer at 1.0 s and 3.0 s. `LoadOpen` starting mid-injector-pulse closes the load record at the boundary.
11b. Reinstall keeps runtime: a `stuck` ECT captured at 300 counts stays 300 across a `fault_add` of an unrelated fault and across a key cycle, while the plant moves ECT.

**A9L integration (new `tests/faults_a9l.rs`, using the KAM-prerun pattern of `a9l_koeo_clean_pass_with_valid_kam`, tests/a9l_koeo.rs:26):**

12. **ECT open, KOEO**, through the fault layer:
    - with the bench plant: fast block `[51,10,11]` (measured via `set_ad`);
    - with the engine plant stopped, which owns ch8: same result, proving the overlay beats the plant.
13. ECT short to ground → `[61,10,11]`; ACT open → `[54,10,11]`; TP short to VREF → `[53,10,11]`; VPWR pin low → `[19,10,11]` (all measured).
14. **ECT open while running** (engine plant, warm idle):
    - within 10 s, `fmem_flags & 0x80`, KAM 0x7C4 b7, and 0xB0 equals the ACT-derived value;
    - clear: Fmem clears within 5 s and KAM is kept;
    - **stop through a spin-down** (`stop`, not a dead PIP, so no 14), key cycle, KOEO → `[11,10,51]`.

    The running result reproduces on the 2026-11-22 binary. The `mode_s` fix and crank-gate change (ignition-switch S3, built) shift start timing in runs that wait in Off, so re-check the margins.
15. ECT open key-on engine-off for 30 s: 0xB0 follows ACT; Fmem_flags = 0 and KAM clean (measured). This documents the "no continuous checks while cranking" rule.
16. **TP short to ground**:
    - KOEO → `[63,10,11]`;
    - settled, from 300 counts: within 10 ms, TP (0xAA) = TPS_Min (measured);
    - settled `for 0.02` → no Tfmflag and no stored 63; `for 0.1` → Tfmflag and stored 63 (measured: ≤ 30 ms nothing, ≥ 50 ms latched). Assert at these margins, not at the 45-65 ms edge;
    - fault present from power-up: no Tfmflag before Putmr reaches 4.0 s (`Vip_enable`, 6E51-6E5D); a PIP and fault started 6 s after power-up latch within 0.3 s (measured).
17. MAF, any fault, KOEO engine off → `[11,10,11]` (FACT negative). Running: short to ground → stored 66; B+ → stored 56 (measured with `set_ad`, fault present from power-up, PIP started at once; latched within 10 s).
18. **PIP missing pulses**:
    - `pip dropout for 0.15` at 800 RPM → stored 14; `for 0.06` → nothing (measured with `set_pip_rpm`);
    - `pip missing 1/8` and a single extra pulse with the engine plant: record RPM (0xAE), `synced` and stall. The result is ROM-decided; the first run records it, labelled (Q8).
19. **Injector 3 wire open** (`inj3 open`, engine plant, warm closed-loop idle): no stored code, no FMEM and KOEO `[11,10,11]` (the strategy cannot see it). The plant shows bank-1 λ lean and lower torque; closed-loop correction moves (INFERENCE, asserted as a direction only).
20. Fuel-pump relay open → KOEO list contains 87 and/or 96. Driver shorted → contains 95 and/or 87. Membership asserts, because the order is detection order (FACT 6f93) but untested.
21. EVR open → 84; CANP open → 85; AM1 → 82; AM2 → 81 (FACT masks; first runs confirm). EVP: ground → 31; 50 counts → 32; 200-600 → 34; 1023 → 35 (measured). Also run 39/41, 59/61, 137/139 and 984/986 counts to confirm the ROM boundaries.
22. IDM dropout `for 0.4` at ≥ 500 RPM → stored 18; `for 0.15` → nothing. The latch needs about 205-240 ms with no IDM rising edge (§1.7.3), so 0.2 s sits on the edge and is not used. BP dropout → KOEO 22 and stored 22. CID or KI faults → no change (negative).
23. **Determinism**:
    - snapshot; add intermittent, random and noise faults on ECT, PIP and MAF, and a misfire; run 20 s; record a RAM hash and the codes;
    - restore and rerun: identical;
    - replay the command log into a fresh session: identical;
    - repeat with a `reset` and a `key_cycle` in the middle: faults survive, schedules stay anchored to the session clock, results identical.
24. Plant change (`plant bench` → `engine`) reinstalls faults. `inputs` shows `ad` vs `ad_seen` and `hsi_driven` vs `hsi_seen`.
25. Routines:
    - parse errors for bad specs;
    - `fault` lines do not require the engine, `fault coil2 open` and engine-hardware faults do;
    - routine-added faults are cleared at the end, but not with `keep`;
    - `expect code 51 continuous`, `expect stored 51`, `expect fmem ect`;
    - every new built-in routine passes the copy lint through `StubHost`.
26. UI parity (ui/src/machine.rs tests, from :1099): the same ECT-open KOEO through `Machine` gives the same blocks as through `Session`.
27. Bench JSON: parse and help tests for `fault_add`, `fault_clear`, `faults` and `fault_targets` (bench/src/lib.rs test module from :916), including unknown-field suggestions; bump `variant()` (bench/tests/bench_a9l.rs:166) and `seen.len()` (49, :309).
28. EDIS: `fault spout open` → LOS at 10° after N reads, IDM continues; `fault coil2 open` → no IDM for that coil; `fault vr open` → no PIP (if VR lost is in this plan). Same results through `fault_add` as the existing `pulling_the_saw_gives_los_at_ten_degrees_and_the_engine_keeps_running` and `an_open_coil_loses_its_cylinders` (edis_a9l.rs:201, :258) and `idm_per_firing_and_none_for_an_open_coil` (ignition.rs:1642).

**Power layer (after the ignition switch merges):**

29. `kapwr open` across a key OFF on the power layer → KOEO `11 10 15` (continuous 15) with stored codes and adaptive cells cleared; a second key cycle with the fault cleared → `11 10 11`.
30. `vpwr` rail dip below `brownout_v` → brown-out and power-up path (ignition-switch T19 pattern); KAM kept, no 15. The ad2 pin fault alone does not brown out.
31. Faults survive a power edge and act in `tick_unpowered`: a `sti short-ground` window boundary during key-off fires on time.
32. KOER with ECT open (Fmem set) → 98, then 51 (7c00-7c1f), then the code dump (Sub45).

**Engine hardware (new `tests/engine_faults_a9l.rs` plus engine.rs units; phase FE):**

33. **Identity.** With no faults, the goldens above are unchanged. `isc stuck` at the current duty gives the same RPM trace within 1 RPM.
34. **ISC.** `stuck 0.20` → Ipsibr = +1638 within 60 s and KAM_isc[Isflag] rising. Stuck open → KAM_isc unchanged after 120 s of high idle, Iscflg = 2, Spkmul ≤ 64. KOER: stuck closed → `12 … 13` with no EGO codes (the step-4 skip); `carbon 0.4` → contains 12; `carbon 0.6` → KAM_isc > 0 after 120 s. Sticky and stick-slip: RPM peak-to-peak > 2 × the no-fault figure; period recorded and labelled on the first run. Slow: minimum RPM after a blip lower than with no fault.
35. **Injectors.** `cyl3 injector flow 0.5` → bank-1 KAM > 128 and λ_3 > 1.15 while bank λ ≈ 1. `flow 0` → balance `30` (cross-checks the ROM's cylinder number at 30D8 against the profile's `inj3`). `leak 0.3` or stuck open → bank KAM < 128 and KOER 42. `deadtime 300` → cell 82 above rows 4-6 by more than the no-fault spread. Atomisation → bank KAM > 128 with injector flow unchanged.
36. **Cylinders.** `cyl5 compression 0` → balance `50`, otherwise 90; sweep the factor for the n0 threshold (labelled on the first run). Head gasket → two n0 codes. `cyl2 misfire 1.0` → `20` and a lean bank-1 EGO; `misfire 0.1 load 0.3` → a seed-identical replay gives an identical RAM hash.
37. **Air and exhaust.** Small vacuum leak: cell 82 > 140, codes 11. Large leak: idle above target + 150 with KAM_isc unchanged; KOER 13. EGR stuck shut → 33; EGR stuck open → an EVP code. Exhaust restriction: WOT peak airflow and torque fall with k, idle unchanged. Exhaust leak → bank λ < 0.98 while the EGO switches. `cam 1` → `spark_landed − spark_adv` = −18° ± 1° on TFI, 0 on EDIS.
38. **Cooling.** Thermostat stuck open, cold ambient, 60 mph: ECT stays below 70 °C; KOER contains 21. Stuck closed: ECT passes 110 °C; record when Cfmflag sets.
39. **Fuel and battery.** Weak pump or clogged filter → WOT λ above commanded Lambse by > 5 %, codes 11. Regulator high/low → KAM direction follows the sign. Battery under load → Vbat follows the load during cranking. The λ shift at low Vbat is asserted only with a non-default plant dead-time curve (with the default ROM-table curve, λ is unchanged).
40. **Knock (EP5).** ON 85 on stock A9L at WOT 3000 RPM → KI > 0 and a rising damage counter, codes unchanged.
41. **Cylinder balance baseline.** Healthy → `90`, fast block about 170 s after the throttle closes (measured, `engine/cb5.jsonl`), guarding the 166 s timing. Routines wait ≥ 185 s after the tip, plus about 20 s if they read the slow block. Assert that Serv_code_tab's KOER codes are overwritten (R30 cleared in the setup).

**Module (new `tests/module_faults_a9l.rs`; each §1.6 probe becomes one):**

42. `rom:9ff0 xor 01` → KOEO hard 15 and no hyper block (P1).
43. `ram:0400 bit 3 stuck 1` → KOEO one "level" STO block, no codes, `watchdog_resets` = 0 (P2 pattern).
44. KAM `Corrupt` on the signature → continuous 15 (P3). Corruption caught while running, then a key cycle → no 15 (P3b).
45. One-off `ram:07c4 xor 80` → phantom 51 at the next KOEO (P6). `ram:07c4 bit 7 stuck 1` → KOEO hangs with no codes (`RAM_test`), and a KAM read shows the bit.
46. A KAM table byte, bit 4 → tables back to 0x80, `KCsuml` 0x5600, no code (P4); bit 0 → kept.
47. `cpu crash isr-dead` → `watchdog_resets` > 0 and the FP LSO drops (P5 pattern).
48. `clock x0.8` at KOEO → 22 (P7 arithmetic; measured as BP at 199 Hz).
49. `vref ripple` leaves TP counts unchanged and moves MAF counts.
50. `act crosstalk vref 0.5` → 54 at KOEO.
51. `supply brownout-at 10` with the `vpwr` rail held at 9.5 V → brown-out and the power-up path; the same supply with no fault does not brown out.
52. `vref collapse` while running → module off (LSO 0, HSO idle, injectors stop) and the engine stalls; clearing it runs the power-up path, KAM kept.
53. `inj3 weak on 300us` → the load record's edges lag the module record's by 300 µs; cylinder 3 (by the profile's channel map) runs lean; codes 11. An on-level fraction gives a partial load in the plant only.
54. `adc gain 1.1` → TP, ECT and EVP counts × 1.1 at the conversion; MAF and KeyPwr after VCAL correction unchanged. The KOEO result is recorded on the first run, labelled.
55. `admux bit 0 stuck 1` → channel 8 reads channel 9's input; the per-bit alias and code map is recorded on the first run, labelled.
56. `pip duty +0.2` (engine plant) → signature lost and fuel never syncs (as `without_a_signature_pip_fuel_never_syncs`). `pip glitch 5Hz 50us`: glitches under 2.306 ms after a real rise are not captured as PIPs; the RPM and sync effect is recorded on the first run, labelled (Q8).
57. `tp short-ground rpm 1500-2500`: no Tfmflag at idle; Tfmflag and stored 63 after a sweep through the band. A `Burst` pattern replays seed-identically.
58. A register-file stuck bit used by `HW_Check` (for example in R30-R3C) → KOEO hang, `Disable_nostart` set, no codes. Which register bits the CPU tests catch is recorded on the first run, labelled.
59. `cpu crash background-hang` → `watchdog_resets` = 0, CPU_OK still pulsing, outputs held at their last values; how it exits is recorded on the first run, labelled.
60. `cpu crash halt` → `watchdog_resets` > 0.
61. `clock stop` → `watchdog_resets` = 0, module outputs frozen, the plant keeps running; with a board LOS model installed, LOS after its timeout.
62. Board LOS installed: a normal run is unchanged (CPU_OK alive). `cpu crash isr-dead` → after the timeout, FP on, injectors a fixed width per PIP rise, ISC, EGR and AM off, the "LOS" indicator on. The timeout and width are labelled parameters (Q16, Q20).

**Ignition coils (new `tests/ignition_faults_a9l.rs`; §1.7).** Assert KAM 0x7C5 b5 (continuous 18) alone, never the whole KAM block: a hold at 1500 RPM with no road speed also stores 29 (0x7C7 = 0x80, §1.3 VSS row). Tests 63-66 can run now through the engine command's `coil_open`, and later through `fault_add`; their basis is the measured runs in `coils/`. Once the exhaust O₂ term (§2.3) lands, the λ figures of today's coil-open runs and any λ assertion in `edis_a9l.rs` move; update them on that commit, labelled, while the no-fault goldens stay byte-identical.

63. A9L TFI, held at 1500 RPM, `coil1 open` → 0x7C5 b5 within 15 s; `misses` > 0 and `idm_pulses` frozen (`tfi_hold`).
64. A9L TFI, free idle, `coil1 open` → stall within 2 s and 0x7C5 b5 clear (`tfi_free`; 763b → 7673).
65. A9L forced EDIS-8, held at 1500, `coil1 open` → 0x7C5 b5 clear, Tslidm (0x1C4) under 130 counts, `coil_fires[0]` frozen, `misses` a quarter of the events, cylinders 1 and 6 lost (`e8_hold`).
66. A9L forced EDIS-8, held at 1500, every coil (`coil_open` 15 today, `coil-pack failed` later) → 0x7C5 b5 (`e8_pack`).
67. TFI `coil-wire open`, held at 1500 → no combustion (`burn_misses` rising on every cylinder, torque 0), `idm_pulses` still rising, 0x7C5 b5 clear.
68. TFI `tfi-module failed pip-too`, held at 2000 RPM → 14 (0x7C5 b6), not 18 (Idm_bypass, 7643-764d).
69. `lead1 open` on A9L forced EDIS-8 → cylinders 1 and 6 (`SparkEvent.partner`) never burn, the other 6 do; IDM count equals coil firings; with the O₂ term, the bank EGO shifts lean and Lambse richens. On TFI, `lead3 open` → only cylinder 3 is lost. On an EDIS-6 profile (after E4) the pair is 1 and 5.
70. `Pattern::Thermal` on `tfi-module`, `warmup_rate` 50: `misses` = 0 below `on_above_c`, > 0 above it, and 0 again below `off_below_c`. A snapshot taken while latched restores latched.
71. (EP4) Seeded `coil1 breakdown` on EDIS-8: the miss rate rises strictly with MAP across 3 points; the same seed gives identical counters; the reverse-polarity cylinder of each pair has the higher rate.
72. (EP4) `coil1 weak 0.4`: the miss rate is higher at λ 1.3 than at λ 1.0 at equal MAP. `PrimaryShort` gives the same ordering.
73. ANY1 (after E4), held ≥ 1500 RPM: one coil open → CM 0x0728 b5 (bit 37, code 212) clear after 30 s and 0x0474 at 0x7F; the whole pack held → set after 5 failing passes. Read 0x0474/0x0475/0x0478 every 10 ms.
74. Specs and routines: `fault lead3 open`, `fault coil2 breakdown kv 18 spread 2 temp 0.05`, `fault tfi-module failed when hot 95..85` parse; a `Lead` beyond the cylinder count, `tfi-module` on EDIS and `coil-pack` on TFI are refused; a `Breakdown` before EP4 is refused, naming the phase.
75. Per-event torque accounting: an isolated miss on cylinder 3 once every 8 cycles (a test hook in the burn gate) → the torque loss is about 1/64 at both 1000 and 3000 RPM; today's freshness count shows about half that at 1000 and none at 3000.
76. `edis-module failed` (if the VR-lost decision keeps it in this plan) → no PIP, no IDM; A9L stores 14 at ≥ 500 RPM.

---

## 4. Open questions

**Answered or overtaken since the first text:**

| Q | Status | Answer |
|---|---|---|
| 5 Cadence, gate, ≥ or > | **Answered** | About 20-22 ms per pass; gate = `Vip_enable` 4.0 s after power-up; strictly greater, 3 passes (§1.2) |
| 6 EVP 32/34 | **Answered** | KOEO 31/32 low and 34/35 high; continuous 31/35 (§1.3, §1.2) |
| 7 KOER: first failure only, or several codes | **Answered** | Several: up to 19 in `Serv_code_tab`, then the Sub45 dump (§1.2) |
| 8 PIP edge filter | **Partly answered** | The filter is FACT (`Min_pip_dly`/4; 2.306 ms and 0.577 ms). The RPM and sync effect of a single missing or extra pulse is ROM-decided: run it as test 18 |
| 9 Persist across `load` | Unchanged | No (a new module); yes across reset, key cycle and power edges. Consistent with C2: "a load starts a new log" |
| 10 UI not on `Session` | **Answered (C2 Q1)** | Keep `Machine`, with the shared `faults::apply` and a UI log |
| 11 Fans 83/88 | **Answered** | Disabled: Hedfhp [0x941D] = 0, Fan_enble [0x941C] = 0 (§1.4) |
| 12 Timing with E1 | **Overtaken** | The profile landed as ledger data; the ignition reads `SparkOut{record, edges}` and its own `Faults`. The seam to agree on now is E4 S7's `measure` (§2.3) |
| 13 Wall-clock stamps | **Answered (C2)** | `t_s` from `run_states`; pad fault commands are not coalesced (§2.8) |

**Hardware UNKNOWNs, each with the measurement that settles it.** No module is held, so each stays UNKNOWN until a source or a module settles it. A 104-pin MLE-family EEC-V module (such as the reported part 96BP-12A650-AA, MLE-126) bounds A9L only by analogy; an SFI-MA12/13 board gives the A9L figure.

| Q | Question | Measurement |
|---|---|---|
| 1 | A/D reference = VREF? Decides what VREF drift and VREF-to-ground do to the counts | Unpowered: continuity between the processor's analog reference pin and the 5 V sensor-supply (VREF) connector pin |
| 2 | Input bias of an open signal wire (3-wire, HEGO, NDS, MAF) | Powered from a lab supply: read each signal pin open-circuit with a high-impedance DMM |
| 3 | Thermistor bias resistor (series-resistance faults only) | Unpowered: ohms from the ECT and ACT pins to VREF; or powered: open-circuit volts and short-circuit current |
| 4 | Does a 12 V short back-feed VREF? | Powered: 12 V through 1 kΩ onto one signal pin while logging VREF |
| 14 | Brown-out threshold and hysteresis (`brownout_v`, INFERENCE 8 V) | Bench PSU: ramp VPWR 14 → 4 V, scope VREF, J3-2 and J3-10 RESET; repeat with the VPWR input capacitor lifted |
| 15 | Ripple amplitude with a dried capacitor, and which rail each capacitor is on | Scope VCC at J3-2 and VREF at idle load, capacitor in and out; photo of the board |
| 16 | SFI-MA12 (A9L) board: separate VREF regulator or series element, reset generator, external watchdog timeout, which of the 8 SEFI stages LOS drives, LOS pulse width, capacitor positions | Photo or trace of an SFI-MA12/13 board; on any module, VREF against J3-2 under a 100 Ω VREF load |
| 17 | KA5V hold-up time; 81C61/62 RAM retention voltage (sets `LossOnDip.below_v`) | Remove KAPWR and scope KA5V (J3-3) decay; a datasheet, if found |
| 18 | Injector driver stage type (peak-and-hold or saturated; custom-ics.md:121) | Scope an injector pin with a 14 Ω load |
| 19 | PIP input comparator threshold and hysteresis | Signal generator into PIP, sweep amplitude and slew |
| 20 | External watchdog timeout; J3-4 LOS line direction | Time from holding J3-8 PAUSE low to the J3-4 change; scope J3-4 while holding RESET (J3-10) low |
| 21 | Engine hardware: real ISC valve flow and dead zone against fn9256; 302 cam sprocket tooth count; regulator reference and pressure; pump flow curve; injector dead time against volts | Vehicle or bench parts, not modules: a flow bench for the valve and injectors, a fuel-pressure gauge, the sprocket itself |
| 22 | Physical pin neighbours on the A9L 60-pin connector (`Crosstalk` defaults) | Photo of the connector; megger adjacent pins on a corroded module |
| 23 | A 104-pin MLE-family EEC-V module (such as the reported part 96BP-12A650-AA): is there an 81C65 (DUCE/HLOS), and what crystal? | Read the chip and can markings; feed a PIP and scope the injector, ISC and J3-4 pins (a blank flash should leave a DUCE board in HLOS) |
| 24 | Real power-up contents of R2a (a garbage R2a with bit 5 or 6 set keeps `Disable_nostart`) | Bench power-up with a logic analyser on the bus; low priority |

**Ignition coil UNKNOWNs (§1.7).** These are outside the ROM. Each can be settled on an EDIS-6 engine, pack and module (EDIS-4 items need an EDIS-4 pack and module); the TFI items need a TFI distributor and module.

| Q | Question | Measurement |
|---|---|---|
| 25 | Primary R and L of the EDIS-4/6 packs and the TFI E-core coil (`PrimaryShort` reference) | Milliohm meter and LCR meter at the pack or coil connector |
| 26 | EDIS module current limit and adaptive dwell against vbat; behaviour with a low-R primary | Current clamp on each coil feed, 1000-4000 RPM, 11-14.5 V |
| 27 | IDM with shorted primary turns: is the pulse still there, and how wide (`idm_min_factor`)? | A shunt across one primary to emulate low R; scope IDM next to the coil current |
| 28 | IDM with the secondary open (is it really kept?) | Pull one pack lead, with a spark gap to ground for safety; scope IDM and the primary flyback |
| 29 | Which tower of each pair fires centre-negative (`reverse_polarity` per cylinder) | Inductive kV probe polarity on each tower |
| 30 | Available and required kV at idle and WOT (`Breakdown` defaults, the V_p constants) | kV probe on the leads under load (dyno or road), logged against MAP |
| 31 | `reverse_polarity_factor` | The same probe on both plugs of one pair |
| 32 | Does a hot TFI or EDIS module lose spark only, or PIP too (`pip_too`)? | Heat-gun a known-bad module on the bench with a VR or Hall simulator; scope PIP, SPOUT/SAW and the coil |
| 33 | TFI and EDIS module temperature against ECT and ambient (`HeatSource::UnderHood` k and τ) | Thermocouple on the module body through warm-up, idle heat soak and a drive |
| 34 | IDM diagnostic width codes (P676) and what triggers the 768 µs width | Scope IDM under each fault above |
| 35 | EGO response to a misfire (O₂ weight w) | Pull one lead at warm idle; log EGO and Lambse (DCL or scope) |
| 36 | EDIS-6 drive order A,C,B (single source [MM]) and which pack tower fires which pair (edis.md §8); both decide which cylinders a coil fault kills | Inductive pickup on each lead against coil feed A, B and C on an EDIS-6 |

**ROM-decided items to trace or run** (not UNKNOWN; each is a listing read or a run):

- EVP boundaries between probe points (39/41, 59/61, 137/139, 984/986 counts; test 21).
- How `Set_TC` hands its code to `updTCodes` for monitor b4/b5; monitor b10's code (decoded as 22, not traced).
- n0 threshold against compression or flow factor (test 36, once FE exists).
- KOER step pointer: register 0x38 is reused as scratch (5E53); find the saved step index if a test needs step-level asserts.
- ECT counts at which a stuck-closed thermostat reaches the 40-count limit (the 0x8DB0 transfer at the hot end).
- The R1c operand of the Updatm gate at 5E7C.
- Cited, not re-read: Spkmul end points (fn92F2); the fn9256 10 % dead zone; the 30D8 cut; ≈152 °F for 235 counts; the ×64 scale of ECT_Raw; the KOER EVP window; closed-loop entry conditions (engine-sim-a9l.md §7.2).
- `AdMux` per-bit code map: copy each channel's value into its alias with `set_ad`.
- Brown-out recovery: time from the reset to the first injector and SPOUT HSO with the engine turning; whether the crank-fuel path runs.
- `ClockScale` absolute-time terms: list each ROM quantity in ms or RPM units (dead time FN 0x9B30, crank timers, RPM-indexed tables, `Min_pip_dly`) and the sign of each fuel and spark error.
- `BackgroundHang` exit: P2 stayed hung for 30 s; the 8440 reboot is reached from `Sub119` (8434) and 6e74.
- Second STI in one power cycle: after the end-of-test reboot `Disable_nostart` = 1 (P8), yet the second request did not hang at 781c. Trace whether `Do_KOEO` is reached (`Disable_eolt` R2c.5, tasklist selection 2174-2188).
- What posters say leaking capacitors did (S4 threads): symptom quotes were not fetched.
- **Resolved:** A9L code 29 is enabled. 74e2 reads Vsssw long-indexed at 0x8FD3 = 1, and the held runs store 29 (§1.3 VSS row, measured `coils/vss_*`). This contradicts engine-sim-a9l.md:182-184, :615 and :634, which read 0x8ED3 (= 0, the high byte of Vidmtm) and call 29 disabled; that file needs the same correction. Still to re-read: the Vstype, TRLOAD, load and neutral gates at 74ea-7520.
- A9L continuous-18 latch time: run IDM dropouts of 0.15 s and 0.4 s at 800 RPM to bound the 205-240 ms inference (test 22).
- ANY1 0x34A8 pass rate: how often the chain that ends at 0x34F1 runs. It follows the bit-36 (211) `call 3669` at 0x3425; its caller is not traced.
- ANY1 R4f.0: set at 0x3409 when [0x0146] > [0xD7D6]; its meaning is not traced. Settle this and the pass rate with test 73, or on main with `set_pip_rpm` plus an IDM wave that misses 1 pulse in 3, or all of them, reading 0x0474-0x047B, 0x004E and 0x0728 every 10 ms.
- ANY1 Rd1 wrap: Rd1 resets only when [0xD715] = 1 (0x547A-0x5487) or at 0x5662/0x57CC/0x57D5, so "slot index = coil" is unproven. Moot while [0xD715] = 0.
- ANY1 with no PIP (`edis-module failed`): which codes follow, if any.

**Owner decisions:**

- §2.7 option (a) or (b) for SPOUT/coil faults; INFERENCE: (a) is smaller.
- The gate for fault targets: a new `Capability::Faults`, or `labels` + `self_test`.
- An `FMEM`/`FAULTS n` lamp (changes `DASH_LAMPS`) or a chip.
- Whether VR lost belongs to faults or to E5. `EdisModule` failed (§1.7) has the same effect and follows the same decision.
- Sequencing against `v2-groundwork`, which owns `periph.rs`, `bus65.rs` and `cpu65.rs` (edis-e4 build-plan.md:1083); faults F1 edits periph.rs and bus.rs. Answered: EEC-V V2 went first (built 2026-11-25); F1's A/D overlay hooks `Periph::ad_sample` and its HSI overlay the edge detection that feeds the 8065 HSI FIFO.

## 5. Phases

Default order: after the ignition switch **and** E4 S7 merge. E4 edits no periph.rs (FACT, edis-e4 build-plan.md:1083), so F1 could run alongside E4 S2-S7 once the ignition switch has merged and v2-groundwork agrees.

| Phase | Content | Depends on |
|---|---|---|
| **F0** | Ledger data and gates: `[ram.fmem_monitor]` 0x382 with bit names (b0-b10, b4/b5 → 31/35); Fmem bit names to FACT (resolve the `[ram.fmem]` conflict); the `Vip_enable` bit in `ram.vip`; "exceeds" in `scalar.fault_thresholds`; per-signal class and bias with labels; the capability and `CONSUMERS` rows. No golden moves | main |
| **F1** | `faults.rs` types, `TargetMap`, compile, `parse_spec`, `apply`. Periph A/D and HSI overlay (driven/seen, the `hsi_edges` choice, the `tick_unpowered` boundary). Bus port overlay. Module input kinds: `Ripple`, `RailVolts` on absolute channels, `Adc`, `AdMux`, `Crosstalk`, `DutyShift`, `Glitch`, `Pattern::RpmBand`/`Burst`. Tests 1-11b, 49, 50, 54-57 | ignition-switch merged (`tick_unpowered`); v2-groundwork coordination (periph.rs) |
| **F2** | Session commands via `faults::apply`; `clock_base`; install at `after_power`, `set_plant` and power edges; `kapwr` in `power_down` and the four legacy `key_cycle` callers; the `vpwr` rail to `PlantView`; bench JSON and help. Module memory and crash faults: `Rom`, `Ram`, `Kam` `Corrupt`, `Crash{IsrDead, BackgroundHang}`; the status names the address from the ledger. Tests 12-18, 22-24, 27, 29, 31, 32, 42-47, 58, 59 | ignition-switch |
| **M3** | Supply faults through `ModulePower::gate`: `Dip`, `Collapse`, `BrownoutAt`, `Kam` `LossOnDip`. Tests 30, 51, 52 | F2 |
| **F3** | Load overlay accessors and twins (`hso_load_records`/`_edges`/`_pins`, `load_output_on`); A9lBench and engine readers; `PlantFaults` via a defaulted `InputModel::set_plant_faults`. Tests 19-21 | **E4 S7** |
| **F4** | Routine steps; defaulted `RoutineHost` methods on the four hosts; built-in fault routines through the copy lint. Tests 25, 74 | ignition-switch S5 |
| **F5** | UI: `Machine::fault_command(spec, Origin)` logged with `t_s`; Faults view; badges; the lamp decision; glossary; shots from 52; preset list for controller C5. Test 26 | ignition-switch S6-S7 (shots 47-51, `machine.rs` hunks) |
| **F6** | Ignition primary faults: reconcile `ctl.faults` with the fault layer (§2.7 option a or b); `Coil(n)`, `CoilPack` and `TfiModule` compiled into the primary mask, `pip_too` through F1's PIP `Dropout`; VR lost and `EdisModule` if they are not left to E5. Tests 28, 63-66 (runnable now on the engine setting), 68, 73 (ANY1 needs E4's profile), 76 | E4; F1 for `pip_too` |
| **FE** | Engine hardware faults on today's mean-value model (§1.5): `isc_pos`; per-cylinder fuel, λ, torque weights and burn; seeded misfire; injector flow, leak, dead time and atomisation; compression; intake leak; EGR (EVP side); exhaust restriction (approx.) and exhaust leak; cam offset (ignition); thermostat; the D6 hand-over (load-dependent battery, fuel rail, a plant dead-time curve parameter defaulting to the ROM table; EP1 supplies the real curve), all outside `EngineConfig`. Ignition hard faults (§1.7): the burn gate shared with misfire, secondary open on the coil wire, leads, cap towers, cap and rotor, the wasted-spark partner, per-event torque accounting, the exhaust O₂ term, `Pattern::Thermal` with the module temperature. Tests 33-39, 41, 67, 69, 70, 75 | F3 and E4 S7 |
| **M4** | `BoardLos`, `ClockStop`, `Crash{Halt}`, `DriverWeak` on the load view. Tests 53, 60-62 | F3; E2 for EDIS LOS |
| **EP3** (engine-physics) | Breathing versions of FE faults: vacuum leak as an orifice with Ψ(pr) after the MAF; EGR gas (orifice, dilution); exhaust restriction as exhaust pressure in VE and residual; carboned ISC as an orifice scaled on fn9256; cam timing in valve events | engine-physics EP3 |
| **EP4** (engine-physics) | Per-event versions: compression as charge loss and effective CR; misfire and roughness as crank-speed ripple in PIP/CKP edge times; port film per cylinder (atomisation); cranking-speed variation. Ignition faults that depend on probability or cylinder pressure (§1.7): `Breakdown`, `WeakSpark`, `PrimaryShort`, wasted-spark polarity, bridged gaps (`gap_kv`) and `Crossfire`, with V_req from the cycle.rs pressure at the spark; KOER cylinder balance per event. Tests 71, 72 | engine-physics EP4 |
| **EP5** (engine-physics) | Knock faults: octane, carbon (`Compression{factor > 1}`), hot spot; KI faults for knock-enabled strategies. Test 40 | engine-physics EP5 |
| **M5** | `ClockScale`: the timebase through every `STATES_PER_SECOND` user. The timebase is per machine since EEC-V V2-0 (`Periph::states_per_second`, set by `[machine] states_per_second` since V2d); `ClockScale` multiplies it. Test 48 | engine-physics EP1 (it touches the same plant code) |
| **EEC-V** | HLOS countdown and state (built: EEC-V V2g, `src/companion.rs`, `health::verdict` `hlos-entered`); misfire monitor stimulus; fuel-trim codes | eec-v.md X3; V2-V4; EP4 for the misfire monitor |
