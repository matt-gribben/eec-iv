# A9L engine simulator: what the strategy expects from the engine

Scope: inputs an engine/plant simulator must drive, and outputs it can measure, for the A9L strategy (GUFB, 1989-93 Mustang 5.0 SFI-MA, V8, TFI) running in the EEC-IV emulator.

Sources: `emulator/testdata/A9L_lst.txt` (cited by CPU address), the ROM `research/09-calibrations/roms/public/eec-iv/openeec-A9L/A9L.bin` (cited by CPU address; file offset = CPU − 0x2000), and earlier notes in `hsi-koeo-research/a9l-selftest.md`.

Labels:
- **FACT**: read from code or ROM bytes.
- **INFERENCE**: deduced, with the reason given.
- **UNKNOWN**: not established.

Timer units: 1 IO tick = 2.4 µs (12 states). Software timers count in 1/1024 s ("ms"), 1/8 s, or 1 s (timer list at 69b1).

Reading notes:
- Short indexed offsets in the listing are **signed** bytes, so `[R78+fa]` = 0x8eda − 6 = 0x8ed4.
- Words passed inline to Compare/ChkSensor that have bit 15 set are encoded addresses (GetAddr 798b): base register `Rf0 + 2·((hi>>4)&7)`, plus a 12-bit offset. For example 0x907c → [Rf2]+0x07c = 0x8ed6.
- SAD prints `jc`/`jnc` after `cmp` as ">" or "<" in its pseudo-C. The thresholds below were taken from the opcodes (`jc` = unsigned ≥), not from the comments.

---

## 0. Summary: what the simulator must generate

| Signal | What to generate | Section |
|---|---|---|
| PIP (HSI0) | **4 rising edges per crank rev**, evenly spaced at 90°. The rising edge is assumed to be 10° BTDC. Normal PIPs **50 % duty** (45-55 % accepted). **One PIP in 8 (cylinder 1, once per 720°) at 35 % duty** (30-40 %) as the signature. Strategy RPM: Rpmx4 (0xAE) = 25,000,000 / period_ticks | §1, §2 |
| Crank / run | Crank above 50 RPM. Cranking clears at > 225 RPM plus 8 PIPs. Undsp clears at > 300 RPM. Stall after 0.8 s with no PIP | §1.5 |
| CID (HSI5) | Not used by A9L; any static level | §2 |
| IDM (HSI7) | One rising edge per spark; any edge at least every 130 ms above 500 RPM, otherwise code 18 | §3 |
| VSS (HSI6) | Rising edges, Mph_Raw = 230.4·f. **INFERENCE**: 0.9 MPH per Hz (4000/mile) | §4 |
| BP (HSI2) | 159 Hz square wave (≈ 29.9 inHg) | §6.5 |
| STI (HSI3) | Open (1) for normal running; grounded for self-test | §8, §9 |
| A/D | VCAL 512; KeyPwr ≈ 510; TAR ≥ 654; TP ≈ 176; NDS ≈ 704 (neutral); EVP ≈ 96; ECT/ACT from the thermistor table; MAF from the transfer table; EGO toggling across 855 counts (high = lean, see §7.1) | §6, §9 |
| FPM / OCC | FPM = pump output; OCC tracks the actuator outputs (as in the KOEO model) | §9 |

| Output to measure (HSO log, cmd & 0x3F) | How | Section |
|---|---|---|
| Injector n | ON = 0x10 + ch, OFF = 0x00 + ch (INJ1 = ch6, … see §5.2). PW = (t_off − t_on) × 2.4 µs | §5.3 |
| Spark | SPOUT ch5 set (0x15) time. Advance A = 100 − 90·(t_SPOUT↑ − t_PIP↑)/T_PIP | §5.5 |

For KOER, an engine model also needs RPM response to ISC duty, RPM response to spark advance, EGO response to commanded λ and to air injection (AM1/AM2), and EVP response to EVR (§8.3).

---

## 1. PIP (HSI0)

### 1.1 Edges used

| Edge | Handler | What it does | Label |
|---|---|---|---|
| Rising (HSI_Data bit 0 now 1) | 27e5 → 280b | Period measurement, RPM request (New_rpm), Pipcnt/Ppctr/Synctr counting, MAF A/D sample (ch6, started at 27ca, stored at 28ae), spark/fuel scheduling (Sub36 6b09, MAF_calc 2d37, Sub4 2e5b, Sub5 2fc8) | FACT |
| Falling (bit 0 now 0) | 291a | High time PIPH_PW (0xBE) = falling − rising; signature-PIP test; SPOUT handling at underspeed | FACT |

- **FACT** (2537-255f): both edges come through the HSI FIFO. A9L's HSI_Mask is 0xC5 (PIP, BP, VSS, IDM). Each edge's time comes from the FIFO time tag (Event_time = HSI_Time − 2), not from when the handler runs.
- **FACT** (`hsi-sti-sto.md` C4/C5): pin HSI0 raises INT pending bit 7 (I_HSI_0 272b → Read_hsi). Whether that interrupt fires on one edge or both is UNKNOWN in silicon; the emulator defaults to both.
  - **INFERENCE**: if only rising edges interrupt, falling edges are still read from the FIFO at the next interrupt or 1 ms poll. Period and high-time arithmetic is unaffected; only the latency of the Undsp SPOUT-low command (§5.5) changes.
- **INFERENCE**: "rising" here means the HSI pin goes to logic 1. The ROM cannot show the electrical polarity of the TFI PIP at the connector. Model it as PIP high = vane window, rising edge at the reference angle.

### 1.2 Edges per revolution and RPM

- **FACT**: PIPsC [0x9e61] = 8, i.e. PIPs per 720° cycle. That is **4 PIP rising edges per crank revolution**.
- **FACT**: Update_rpm 3dac-3e16 computes `Rpmx4 = K / PIPHi_ETime`. PIPHi_ETime (0xBA, plus hi byte 0xBC) is the 24-bit rising-to-rising period in IO ticks. K comes from the tables at 3da0/3da6, indexed by PIPsC; for 8 cylinders K = 0x017D7840 = **25,000,000**.
  - **RPM = 6,250,000 / T_ticks = 60 / (4 · T_ticks · 2.4 µs)**.
  - Examples: 600 RPM → T = 10417 ticks (25.0 ms); 2000 RPM → 3125 ticks (7.5 ms).
- **FACT**: the RPM variable is **Rpmx4 at register 0xAE** (word, RPM × 4).
  - N_byte [0x29F] = Rpmx4/64, capped at 0xFF.
  - Filtered copies: RPM_Filt1 0x108 and RPM_Filt2 0x27C (Srolav3T at 3e28/3e35, constants 0x97f4/0x9804).
- **FACT**: RPM is recomputed in the background (List A slot 219e) only when New_rpm is set. New_rpm is set by an accepted rising edge (2819).

### 1.3 Edge filtering

| Check | Rule | Value | Label |
|---|---|---|---|
| Rising edge too soon (280b-2818) | If the period < Min_pip_dly (0x3C0), clear Last_HSI bit 0 and return. The edge is ignored, so the next falling edge also looks like "no change" | Min_pip_dly = [0x8c16] = **961 ticks = 2.306 ms** (3e64-3e6a: `[Rf0 + PIPsC − 4 + 0x12]`). That is an RPM ceiling of **6503 RPM** | FACT |
| Falling edge too soon (291a-2928) | After the first PIP, a high time < Min_pip_dly/4 sets Last_HSI bit 0 back to 1 and the edge is ignored (glitch filter) | 240 ticks = **0.577 ms** | FACT |
| First rising edge after power-up or stall | First_pip (R2D.4) = 0: initialises the injector RAM table times (27e5-2809). New_rpm is not set, so there is no RPM from that edge | | FACT |
| Pip_double (R4F.0) | Set from Double_edge (R2D.2). Double_edge is cleared at 282b when there is no CID, Synflg=0 and Mhpfd_neg=0 | Not a filter a simulator needs to trigger | FACT |

The other cylinder tables at 0x8c12/0x8c14 hold 1923/1282 ticks (4/6-cylinder values), not used here.

### 1.4 Duty cycle and signature PIP

A9L has no CID sensor (Hpcid [0x9e66] = 0). It finds cylinder 1 from a **narrow (signature) PIP** instead. See §2.

- **FACT**, falling-edge test at 2942-2953: let T = previous rising-to-rising period and Th = this PIP's high time. The PIP is a signature PIP when `65536·(T/2 − Th)/(T/2) > MHPFD`, with MHPFD [0x9e68] = 0x3333 (0.2). That reduces to **Th < 0.4·T**.
  - The test is skipped while Undsp = 1 (RPM < 300 hysteresis, §1.5).
- **FACT**, normal PIPs (Mkay, Sub36 6bab-6c0f): Mkay (0xC0) = 0x8000 · T/(2·Th) is averaged over two PIPs and filtered 7/8 old + 1/8 new. It is clamped to 0x7333..0x8ccd (0.9..1.1), so normal duty is **45-55 %**, nominal 50 %. Mkay is updated only when the period and high time are steady to within Ssfctr [0x8c0a] = 0x148/65536 (0.5 %).
- **FACT**, signature correction (2961-297e): `PIPH_PW = Sigkal · Th / Mkay`.
  - Sigkal (0x33A) starts at 0xB6DB for 8 cylinders (20c1). It is adapted between Sigkll [0x8e60] = 0xA000 and Sigklu [0x8e62] = 0xD555 (6b11-6b8a).
- **INFERENCE**: Sigkal is the factor that turns a signature high time into an equivalent 50 % high time, so:
  - nominal signature duty is 0.5/(0xB6DB/0x8000) = **35 %**;
  - the adaptive range covers **30-40 %**.
- **Simulator rule**: give normal PIPs 50 % duty and one PIP in eight (cylinder 1's, once per 720°) **35 % duty**. All rising edges stay evenly spaced at 90° crank.

### 1.5 Cranking, run and stall thresholds (set_rpm_flgs 3786, every background pass)

| Flag / state | Condition (from opcodes) | Value | Label |
|---|---|---|---|
| Cranking (Ra1.7) **set** | Cranking=0 and Rpmx4 < [0x97c4] (37af-37b5) | Rpmx4 < 200 → **RPM < 50**. Also zeroes Ectcnt and Tcstrl and sets Crnk_trans | FACT |
| Cranking **cleared** | Rpmx4 > [0x97c2], **and** Ectcnt (0x265; `[R74+e7]` with R74 = 0x27E. Corrected 2026-11-21: this row said 0x365) ≥ 8, **and** Pipcnt (0xB4) ≥ [0x97bc] (378c-37a1) | RPM > **225**, plus **8 PIP rising edges** counted while RPM stays > 225 (Pipcnt is zeroed on every pass with RPM ≤ 225, 37a6) | FACT |
| Ectcnt | +1 per Update_AD pass once Putmr > TKYON2 [0x9482] = 0x71 (≈110 ms after reset), saturating at 8 (3910-392b) | Always met a few ms after 110 ms. It does not depend on time spent cranking | FACT |
| Undsp (Ra1.2) **set** | Cranking=1, or Rpmx4 < [0x97be] (37c6-37cf) | **RPM < 200** | FACT |
| Undsp **cleared** | Rpmx4 > [0x97be] + [0x97c0] = 1200 (37d1-37df) | **RPM > 300**. 200-300 RPM is hysteresis | FACT |
| Stall | Tslpip (0x13E, 1/1024 s since last accepted rising edge; zeroed by Set_ign_timers 8495 on New_pip) ≥ 0x333 (3dac-3db4) | **≥ 800 ms with no PIP** → Rpmx4 = 0, First_pip = 0, sync flags cleared, Inj_pip_cnt1/2 = 1 (3db6-3dc6). The SPOUT forcing at 3dcf-3dee is skipped because Tfi_dwell = Hphidres = 0 | FACT |
| Atmr1 (0xC8) | Seconds since Cranking = 0 (timer list 69b4) | Used by start-up/closed-loop logic (§7) | FACT |
| Atmr3 (0x14D) | Seconds since Undsp = 0 (69be) | | FACT |

**Simulator consequences**
- Cranking at 150-250 RPM is enough for start fuel. To leave crank mode, RPM must exceed 225 for at least 8 PIPs (2 revolutions).
- Idle must stay above 300 RPM, or Undsp makes SPOUT follow PIP directly (§5).
- To simulate a stall, stop PIP for more than 0.8 s.

### 1.6 Other PIP-rate thresholds a simulator will meet

- **FACT**: Sim_min (0x3C2) = [0x27c8] = 3200 ticks (7.68 ms, **1953 RPM**) for 8 cylinders (3e55-3e61). If the period ≤ Sim_min and Outinj [0x9ab1] bit 1 = 0, the Simultaneous flag (R2E.3) is cleared at 2856-285f. Outinj = 1 (sequential).
- **FACT**: code 14 (PIP erratic), continuous, at 7635-7651. If Rpmx4 ≥ Vlorpm [0x8ed4] = 0x7D0 (**500 RPM**) and Tslpip > Vpiptm [0x8ed6] = 0x5A (**90 ms**), it sets KAM bit 0x7C5.6 and Idm_bypass (R2C.0).
  - Index 10 in the code table at 0x7143 is code **14**. The table is scanned MSB first per byte (70e7 `shlb`).
  - **Do not drop PIP for more than 90 ms while RPM ≥ 500.**

## 2. CID (HSI5) and cylinder-1 identification

- **FACT**: Hpcid [0x9e66] = 0. HSI_Mask is built at 2101-211c from 0x87, then Kihp=0 gives 0x85, then +0x40 for VSS = **0xC5**. Bit 5 (CID) is never set. Read_hsi masks changed bits with HSI_Mask (2556-255c), so Cid_inth (29ce) is never called.
- **FACT**: nothing else tests HSI bit 5.
  - The only bit tests on Last_HSI (R90) are bits 0, 1, 4, 5, 6 and 7. The bit-5 tests are inside Cid_inth (29d7, 29ed).
  - HSI_Sample (Rb) is tested only for bit 0 (3537) and bit 3 (STI, 3bfb).
  - Input_image (Rde/Rdf) has no bit-5 test.
- **FACT**: in A9L, cylinder 1 is identified **only by the signature PIP** (falling-edge handler 2936-299b).
  1. Synctr (0xD1) += 0x20 on every accepted rising edge (2898), so it wraps to 0 every 8 PIPs.
  2. At a signature falling edge with Undsp = 0:
     - If Synctr == low byte of [0x9aa8] (0x0100 → **0x00**), set Sync_up_fuel (R2E.4) and Synflg (R2E.6). [0x9aac] = [0x9aa8] = 0x100, so Sync_up_fuel is kept (2981-298b). Synctr is then reset to 0.
     - Otherwise (2999), Synctr = 0 and Sync_up_fuel, Synflg and Fuel_in_sync are all cleared.
  3. So the **first** signature PIP only aligns Synctr. The **second** one, exactly 8 PIPs later, sets Sync_up_fuel.
  4. Fuel_in_sync (R2E.7) is set from Sync_up_fuel in the fuel scheduler (2f8b-2f96; see §5).
- **FACT**: sync is lost on:
  - stall (3dc6);
  - Undsp = 1 at a signature edge (293f → 2999);
  - a signature PIP seen when Synctr ≠ 0, i.e. a narrow PIP not exactly 8 PIPs after the previous one.
- **INFERENCE**: a normal PIP that happens to look narrow (Th < 0.4·T) also counts as a signature PIP and breaks sync. Keep normal PIP duty ≥ 45 %.
- **Simulator rule**:
  - CID needs no waveform. Leave HSI5 static; A9L ignores it.
  - **FACT, for the code path A9L never runs** (Cid_inth 29ce-2a14, Hp_cidsel [0x9e67] = 0). If a calibration enables CID, the strategy expects:
    - a **CID rising edge** (HSI5 → 1, handler 29f1) when Synctr = 0, i.e. after the cylinder-1 PIP rising edge and before the next PIP rising edge. This sets Sync_up_fuel on the second consistent occurrence;
    - a **CID falling edge** (29da) when Synctr = PIPsC<<4 = 0x80, i.e. **4 PIPs (360° crank) later**. Otherwise Synctr is forced to 0x80 and sync is dropped.
    
    So CID is a 50 % square wave, one cycle per cam revolution, high from cylinder 1's PIP for 360° crank. With Hp_cidsel ≠ 0 (29ed), only the falling edge is used, as the sync edge.
  - Cylinder 1 is marked by the **35 %-duty PIP**. Its rising edge should be the PIP for cylinder 1 (firing order 1-3-7-2-6-5-4-8).
  - **INFERENCE**: which cylinder the narrow PIP stands for comes from how the injector-delay table index lines up after sync (§5). Ford convention puts the narrow vane on cylinder 1.

## 3. IDM (HSI7)

- **FACT**: IDM is in the HSI mask (0xC5 bit 7). Idm_inth (8485) sets New_idm (R4E.4) only on a **rising** edge, i.e. Last_HSI bit 7 = 1 after the change. Falling edges are ignored.
- **FACT**: Set_ign_timers (848f, List A slot 21a6, every background pass):
  - New_pip → Tslpip = 0.
  - If Idm_bypass (R2C.0) = 0 and New_idm → Tslidm (0x1C4, 1/1024 s, timer list 69ff) = 0.
- **FACT**: continuous IDM check (7635-7673):
  - Only runs when Rpmx4 ≥ Vlorpm [0x8ed4] = 2000 (**RPM ≥ 500**).
  - If PIP is lost for > 90 ms, Idm_bypass is set and code 14 is logged instead (§1.6).
  - With Idm_bypass = 0, `Compare(Tslidm, Vidmtm)`: if Tslidm > Vidmtm [0x8ed2] = 0x82 (**130 ms**), call updTCodes(01,20,15). That sets KAM bit 0x7C5.5 = table index 11 = **code 18** (continuous memory; filter counter C14FIL+0x15).
  - Idm_bypass is cleared again when the high byte of Tslidm > Vidmst [0x8ed0] = 0x10 (Tslidm ≥ 0x1100, about 4.3 s).
- **FACT**: IDM is used for nothing else. New_idm and Tslidm are referenced only at 848b/849c-84a2 and 7646-7673.
- **INFERENCE**: since the check only requires *a* rising edge every 130 ms, the strategy does not count IDM edges against sparks.
  - On a real TFI, IDM is the coil-primary (tach) signal: one pulse per spark, so 4 per revolution.
  - A simulator should make one IDM rising edge per spark, e.g. at the SPOUT falling edge plus a few µs. At 500 RPM that is one edge every 30 ms, well inside 130 ms.
- **Static IDM while running ≥ 500 RPM gives code 18 in continuous memory** after the filter. Engine operation is not changed: there is no fuel or spark fallback tied to IDM in the code read here.
- **FACT**: KOER does not check IDM. Task List C (21fe-222c) runs Set_ign_timers but not Chk_Sensors (732e), and the IDM/PIP continuous check at 7635 sits in Chk_Sensors' flow (INFERENCE from its position in the listing). KOER code 18 comes from the spark-advance RPM test (§8.2), not from IDM.

## 4. VSS (HSI6)

- **FACT**: Vstype [0x8ea1] = 1, so VSS is in the mask (bit 6). Vss_inth (2a15) counts **rising edges only**:
  - Mphcnt (0xB2) += 1;
  - Tslmph (0x2BB, ms byte) = 0;
  - stores the edge time in Mphtiml1 (0x2BE/0x2C0).
- **FACT**: Update_MPH (3ce4, List A slot 219c):
  - `Mph_Raw (0x2B2) = 0x05B8D800 / ticks_per_pulse = 96,000,000 / T_ticks`, where T_ticks = (last edge time − previous sample's last edge time)/Mphcnt.
  - If Tslmph ≥ 255 ms, speed = 0.
  - If no edge arrived in the interval, the previous speed is held.
  - Filtered: Mph_Filt (0x2BC) via Srolav1T [0x97fa]; Mph_FiltA (0x2AC) via [0x9802].
- **FACT**: in Hz, Mph_Raw = 96e6 · 2.4e-6 · f = **230.4 · f_Hz**.
- **INFERENCE**: Mph_Filt is 8.8 fixed-point MPH. Strategy code compares only the high byte Mph_FiltH (0x2BD) against MPH calibrations: Vssmn1 = 10, HSS_retard table 980d, speed limiters. With MPH = Mph_Raw/256:
  - **MPH = 0.9 · f_Hz**, which is **4000 rising edges per mile**;
  - minimum speed seen is 3.5 MPH (one edge per 255 ms).
  - **UNKNOWN**: the physical sensor's pulses per mile. The ROM only fixes the 4000-per-mile scaling, given the 8.8 assumption.
- **FACT**: code 29 (VSS), continuous check at 74e2-754f, is **enabled on A9L**. (Corrected 2026-11-22; this note said "disabled" before.)
  - 74e2 is `b3,79,f9,00,42` = `ldb R42,[R78+00f9]`. Mode byte 0x79 has bit 0 set, so the offset is a **16-bit** 0x00F9, not the signed short −7. It reads Vsssw at 0x8eda + 0xf9 = **0x8fd3 = 1**, so `djnz` falls through and the test runs. The listing's "Vsssw" label on 0x8fd3 is correct.
  - Measured (eec-bench, `emulator/docs/plans/evidence/faults/coils/vss_*.out`): engine held at 1500 RPM in neutral with no road speed for 15 s stores 29 (KAM 0x7C7 = 0x80); at 1400 RPM, or with 0x8fd3 patched to 0, nothing is stored.
  - Vstype ≠ 0, and TRLOAD [0x9e5c] = 3 (< 4) selects the manual-transmission branch.
  - Conditions: closed throttle (Cl_thrtl Rd0.7), **and** Load ≤ Vsload [0x8f6e] = 0x0CCD, **and** Rpmx4 ≥ Vsmmin [0x8fd0] = 0x1770 (**1500 RPM**). That is a coast-down in gear.
  - If those hold for Vsstmr ≥ Vsstim [0x8fd4] = 0x18 (3 s) with Mph_FiltH ≤ Vssmn1 [0x8fd2] = **10 MPH**, the code is logged. Vsamin [0x8fce] = 0x2260 applies only to the auto-transmission (Ndsflg) branch.
  - **Simulator rule**: VSS = 0 is harmless for diagnostics. VSS still feeds speed-dependent logic (high-speed spark retard 980d, limiters, cruise), so drive it in proportion to road speed when simulating driving.

## 5. HSO outputs: injectors and SPOUT

### 5.1 Command encoding as the emulator logs it

- **FACT** (`periph.rs` 61-71, 349-353, 515-516): each `HsoEvent` holds:
  - `time` = the 16-bit master-timer value at which the CAM entry fired, in **IO ticks of 2.4 µs**. It wraps every 157 ms;
  - `cmd` = the command byte **& 0x3F**;
  - `state` = the machine-state count (0.2 µs) when it fired.
  
  Use `state` (÷12 for ticks) for any interval that may exceed 157 ms, e.g. cranking PIP periods or stall gaps.
- **FACT** (`periph.rs` hso_fire; listing 23bd-2456):
  - The strategy writes a table byte to 0x0D (2420). Low nibble = channel; bit 4 = 1 sets the pin, 0 clears it; bit 5 = interrupt.
  - Bits 6-7 are software flags. Bit 6 = do not track in HSOut_Flags; bit 7 = call the paired routine. The emulator logs `cmd & 0x3F`, so SPOUT 0x55/0xC5 appear as **0x15/0x05**.
- **FACT** (241b): the hardware time is set to computed − 1 tick. This cancels out in every difference below.
- **FACT** (2405-2410): an event that is late, or less than 12 ticks away, is sent at Reftime + 0xD.
- **FACT** (23e9): events more than 0x446 ticks (2.62 ms) ahead wait in the RAM queue HSOQ (0x2C5) and are loaded later from the 1 ms ISR. **Measure from fire times, not write times.**

### 5.2 Channel map

From InjTTab 22a6 (22-byte entries) and HSOTable 2284. **FACT**; matches the listing header.

| Output | HSO ch | ON (logged) | OFF (logged) |
|---|---|---|---|
| INJ3 | 0 | 0x10 | 0x00 |
| INJ4 | 1 | 0x11 | 0x01 |
| INJ6 | 2 | 0x12 | 0x02 |
| INJ7 | 3 | 0x13 | 0x03 |
| INJ5 | 4 | 0x14 | 0x04 |
| SPOUT | 5 | 0x15 (table byte 0x55, entry 2296) | 0x05 (0xC5, entry 229e) |
| INJ1 | 6 | 0x16 | 0x06 |
| INJ2 | 7 | 0x17 | 0x07 |
| INJ8 | 8 | 0x18 | 0x08 |
| KTS | 9 | 0x19 (0x59) | 0x09 (0xC9) |
| 1 ms software tick | 10 (0xA) | 0x2A, every 0x1A1 ticks (25bd) | |
| 5 ms software interrupt | 15 (0xF) | 0x0F, every 0x823 ticks (27a6-27bc) | |

- **FACT**: KTS is never driven on A9L. Sub38 (6c9f) returns at once because Kihp [0x947a] = 0.
- **INFERENCE**: injector ON = HSO pin set. Driver polarity at the connector is UNKNOWN.

### 5.3 Injector pulse width

- **FACT**: Sub6 (325a) sends ON. Sub8 (32fb-3308) and 3268 compute OFF = ON + `2·Fuelpw[port] + Pwoff`. Sub7 (3273/32a6) sends OFF.
  - Fuelpw1 = 0x206 (cylinders 1-4, port 0). Fuelpw2 = 0x208 (cylinders 5-8, port 2). Inj_opport [0x91b1..b8] = `00 00 00 00 02 02 02 02`.
  - Pwoff = 0x18E.
- **INFERENCE**: Fuelpw LSB = 2 ticks = **4.8 µs**. The header's "ms" is wrong: the only HSO use doubles it, and 2ea0-2ec8 puts Fuelpw×64/T and Pwoff×32/T in the same units.
- **FACT** (3c57-3c6c): Pwoff = Pwofs × 0x0D06/256 ticks. Pwofs (0x193) comes from the injector-offset-vs-Vbat function at 0x9b30. 1 Pwofs count = 31.25 µs.
- **Simulator measurement**: `PW_µs = (t_off − t_on) × 2.4`. The ROM's own value is `(2·[0x206 or 0x208] + [0x18E]) × 2.4 µs`, including the dead-time offset.

### 5.4 Injector timing and modes

- **FACT**: firing order Inj_order [0x91b9] = `1 3 7 2 6 5 4 8`.
- **FACT**: Outinj [0x9ab1] = 1 (sequential) and Cyl_wrap [0x9ab0] = 8.
- **FACT**: Simultaneous (all 8 at once) is used only while Cranking = 1, or if Outinj = 2 (2f99-2fb3).
- **FACT**, cranking:
  - Injection is triggered on the **PIP falling edge** (2fe0-2ffa, [0x9aae] = 1).
  - All 8 cylinders fire in one pass (3137-3163).
  - With Undsp = 1 the ON time is "now" (310b-3114).
- **FACT**, running: Sub5 (2fc8) runs on both PIP edges. Piplim = 4 (3e42-3e51). Each bank fires every 2 PIP edges, so one injection per PIP in firing order.
- **FACT**, synchronised timing (4d41-4d85, 2f06-2f28):
  - Injdly (0x180) comes from the Inj_time table at 0x9160 (10 × 8, RPM × load) in 4° units.
  - Injref [0x8ffa] = 1: timing refers to the **end** of injection.
  - Total_delay (0x36E/0x36F, units 1/32 PIP) = (Injdly + 10°)·2/360 − PW in 1/32-PIP units.
  - ON = Prev_PIP_time + ibeta·T/32 (Set_bank_inj 319a-31c3), with the firing-order slot × 0x20 checked against Synctr (3051-306a).
  - Table values are 0x58-0x74, i.e. end of injection about 352°-464° after the cylinder's TDC (INFERENCE on the reference point).
- **FACT**, without sync: Sync_up_fuel = 0 → ibeta = 0 (3036), so injection starts at the latest PIP rising edge.
  - **INFERENCE**: the engine still gets sequential, correctly sized pulses in firing order, but at an arbitrary cylinder phase. A signature PIP is needed for correct injection phasing, not for running.
  - Not traced yet: the exact unsynced bank skip pattern (302c-3031).

### 5.5 SPOUT and spark advance

- **FACT**: Hphidres [0x9449] = 0 (not EDIS) and Tfi_dwell [0x944a] = 0 (the TFI module controls dwell).
- **FACT**, advance:
  - Saftot (0x29A, deg × 4) = Saf + per-cylinder Spkadv + Tipret (2a87-2ae3).
  - Clipped to Splclp [0x943c] = 0 ... Spuclp [0x943d] = 0xB4 (**0-45°**).
  - Increases are limited to Spklim [0x9476] = 0x7AE per PIP (2b72-2b82).
- **FACT**, delay (2b4e-2b64, 2c01): `Next_spout_beta (0x2DA) = T·((360 + 40) − Saftot)·2/720` ticks, where 360 = [0x2a36] and 40 = 10° × 4. In degrees:

  **`delay_ticks = T · (100 − A_deg) / 90`**, with T = the latest PIP rise-to-rise period.

- **FACT**: Upd_Htime_Prev (2c6e) times **SPOUT high (0x15)** at Prev_PIP_time + delay. Add_SpoutLo (2c88) times **SPOUT low (0x05)** at that time + Spout_low_time.
  - Spout_low_time is at **0x248**, as the listing header says. It is stored at `[R74+ca]` with R74 = 0x27E, and the short offset 0xCA is signed (−0x36). An earlier version of this note said 0x348; that was wrong.
    - FACT (emulator run, 2026-11-19, A9L on the dyno at 1500 RPM): 0x348 stays 0 and 0x248 holds 2083-2084 ticks (5.0 ms), the PIP high time (PIPH_PW, stored at 2d1c).
  - It equals PIPH_PW, so SPOUT's high width copies the PIP's.
  - With Hphidres = 1 the EDIS path stores the SAW width in ticks there instead (2b30): 482 ticks = 1156.8 µs for Saftot 15° (FACT, same run). Add_SpoutLo then ends the SAW.
- **INFERENCE**: the **SPOUT rising edge** is the spark command. It is the only edge computed from advance, and the +10° constant assumes the PIP rising edge is 10° BTDC.
  - Electrical polarity is UNKNOWN. `signal-characteristics.md` (Outputs table) says the TFI fires on the phase-delayed SPOUT *falling* edge. That contradicts the code unless an inverting output driver sits between HSO ch5 and the pin. This contradiction is listed in §10.
  - For the simulator, use the HSO "set" event (0x15) as the spark time.
- **Simulator formula** (50 % normal PIPs):
  - `A_deg = 100 − 90·(t_SPOUT↑ − t_PIP↑(n)) / (t_PIP↑(n) − t_PIP↑(n−1))`
  - The spark is for the cylinder whose PIP rises next, at 10° BTDC.
  - Example: 800 RPM gives T = 7812 ticks. A = 20° gives SPOUT↑ 6944 ticks (16.67 ms) after the PIP rise.
- **FACT**, double-edge mode (2c21-2c31, 29bf-29c6, 2b97-2bfd):
  - Used when delay − PIPH_PW > 0x1F4 ticks, T > SPKSWL [0x9444] = 0x310, and Synflg = 1, i.e. only after signature-PIP sync.
  - Spark is then timed from the PIP **falling** edge using Mkay.
  - **INFERENCE**: with 50 % duty and Mkay = 0x8000 the result is the same as the formula above. Duty errors move the spark only in this mode.
- **FACT**, underspeed (Undsp = 1, i.e. RPM < 200 until > 300, and always while cranking):
  - PIP rise sends SPOUT high Immediate (28d8-28e1).
  - PIP fall sends SPOUT low Immediate (29ab-29bc).
  - **INFERENCE**: SPOUT ≈ PIP delayed by ISR latency, i.e. 10° BTDC base timing.
- **FACT** (2c3a-2c61): if an earlier SPOUT event is still queued, the new high is rescheduled after the pending low (Spout_pending).
- **How the simulator fires the coil (TFI)**, `emulator/src/ignition.rs` `TfiModel`:
  - The decode is the formula above, generalised to N cylinders: `A = (720/N + 10) − (720/N)·Δt/T`. At N = 8 it is the same arithmetic.
  - **LOS**: with no SPOUT edge for 1.5 PIP periods, the TFI fires at each PIP rise (10° BTDC). The behaviour is FACT for a TFI with SPOUT open; the 1.5-period threshold is a chosen default (UNKNOWN). The quiet time counts from the start of cranking, so A9L's own SPOUT (which follows PIP while under speed) is in place before LOS could fire.

### 5.6 The EDIS path (Hphidres = 1) and how the simulator reads the SAW

- **FACT** (listing, and emulator runs 2026-11-19): with Hphidres [0x9449] = 1, A9L sends a SAW on HSO 5 instead of SPOUT.
  - The width is `Sapw (0x29C) = 1540 − 25.6 × Saftot` µs, clipped to 68-1796 µs (2aea-2b1e), converted to ticks with `ml2w ×0x6AAB` (2b26).
  - It starts 30° of crank after the PIP rise (2b34-2b3d: the PIP period × 1/3, 1/4 or 1/6 from the table at 0x2A38 by PIPsC), i.e. 20° ATDC of the cylinder whose PIP it follows.
  - No SAW while Undsp = 1 (28cf-28d6), so an A9L-based EDIS car cranks on the module's LOS timing. The native EDIS strategies send a SAW while cranking (`edis-native/README.md` §1.5).
  - PIPsC [0x9E61] = 6 or 4 gives the same SAW at 3 or 2 PIPs per revolution, and A9L then reads the right RPM from that PIP rate (emulator, 800-6000 RPM, within 0.5 %). Its fuel calibration stays V8.
  - A9L sends the same SAW with or without a signature PIP (emulator, 800-6000 RPM: 1540 − 25.6 × Saftot either way, Saftot the same within one 0.25° step).
- **How the simulator fits an EDIS** (`emulator/src/engine.rs` `select_ignition`, `ignition.rs` `EdisModel`):
  - On every 1 ms step it reads Hphidres and PIPsC. Hphidres ≠ 0 gives an EDIS-N with N = PIPsC (4, 6 or 8; other values use 8). The engine's geometry follows N; the injectors stay the eight A9L channels on the V8's two banks of four (`IoMap::inj_bank`), so a synthetic EDIS-4 or EDIS-6 checks spark only. The engine command can force a kind instead.
  - The EDIS model reads the SAW from the HSO 5 edge ring: the high time between two read points (10° ATDC of consecutive cylinder events), counted in 4 µs, decoded as in `edis.md` §3.2. The decision fires the cylinder event after the read.
  - A9L's SAW (20° ATDC to at most 85° ATDC at 6000 RPM on EDIS-8) never spans the read point, so each SAW is read whole (FACT, from the timing above).
- **Results about A9L** (FACT, emulator runs, `emulator/tests/edis_a9l.rs`):
  - EDIS-8, dyno, 800-6000 RPM, closed and part throttle: the sparks land at Saftot within 0.19°, measured on the crank at each spark's machine state (not taken from the module's decided advance). The steady difference is one 4 µs count (0.156°) from the 1540 µs zero, or none when the 2.4 µs HSO tick rounds the width down. The SAW width equals 1540 − 25.6 × Saftot within 1.6 µs.
  - EDIS-6 and EDIS-4 (PIPsC 6 and 4): the same, within 0.16°, with each coil firing in turn.
  - A9L starts by itself on an EDIS, sending no SAW until it is out of underspeed.
  - With the SAW wire pulled at idle, A9L keeps running on the module's limp-home timing (about 650-725 RPM), and its Tslidm (0x1C4) peaks at 42, far below the 130 (Vidmtm) that logs code 18, so the IDM it sees is normal.
- **Results of the module model at its default parameters** (not FACTs about a real EDIS; see `edis.md` §3.4 and §10):
  - Every cranking firing is at 10° because the low-RPM LOS taper is off by default. [MM] says timing moves from near TDC up to 10° below about 400 rpm (single source, scope item 9); the model can follow it with `los_taper_rpm`.
  - With the SAW pulled, LOS comes at exactly the fifth missing read because `los_after` defaults to 5 ([DAI]; the sources conflict, scope item 5), and it ends at the first valid read (`los_exit_after` 1, no source).

## 6. Sensor transfer functions

### 6.0 Conventions

- **FACT** (Read_AD 222e, channel list 225f-2283): raw A/D words are stored as `counts × 64`, low nibble masked.

  | Ch | Signal | RAM | Ch | Signal | RAM |
  |---|---|---|---|---|---|
  | 0 | TAR | 0x120 | 7 | TP | 0x122 |
  | 1 | VCAL | 0x110 (SAD mislabels it "VSS_Raw") | 8 | ECT | 0x112 |
  | 2 | KeyPwr | 0x10C | 9 | ACT | 0x114 |
  | 3 | OCC | 0x10E | A | NDS | 0x11A |
  | 4 | SCCS | 0x118 | B | EGO1 | 0x11C |
  | 5 | EGO2 | 0x11E | C | EVP | 0x116 |

  MAF (ch6) is converted inside the PIP rising-edge handler (27ca/28a7-28ae) and stored at **0x124**. **A simulator must therefore produce PIPs for the MAF reading to update.**
- In the tables below, V = counts × 5/1023.
- **FACT**: Cloud's addresses are CPU − 0x2000. Cloud MAF 0x6DE2 = CPU 0x8DE2 (Maf_tfr = Rf0 + 0x1e2, 20a2). Cloud injector offset 0x7B30 = CPU 0x9B30.

### 6.1 ECT (ch8) and ACT (ch9): shared function Fn703A at 0x8DB0

- **FACT**: the input is the high byte of the raw word, i.e. counts/4 (38d4, 38a1).
- **FACT**: lookup is USByteLU (35b4): unsigned X, signed Y, linear interpolation.
- **FACT**: outputs are signed bytes in **2 °F units**:
  - **ECT → 0xB0**, after FilterX with factor [0x97ec] = 0x400;
  - **ACT → 0xB1**.
- **FACT**: ROM bytes at 0x8db0: `ff ec e8 ec e0 fb d1 0a b8 17 49 43 25 5a 14 6f 0d 7f 00 7f` (X, Y pairs).

| X (counts/4) | counts | V | Y | °F | °C |
|---|---|---|---|---|---|
| 255 | 1020 | 4.99 | −20 | −40 | −40 |
| 232 | 928 | 4.54 | −20 | −40 | −40 |
| 224 | 896 | 4.38 | −5 | −10 | −23 |
| 209 | 836 | 4.09 | 10 | 20 | −7 |
| 184 | 736 | 3.60 | 23 | 46 | 8 |
| 73 | 292 | 1.43 | 67 | 134 | 57 |
| 37 | 148 | 0.72 | 90 | 180 | 82 |
| 20 | 80 | 0.39 | 111 | 222 | 106 |
| 13 | 52 | 0.25 | 127 | 254 | 123 |
| 0 | 0 | 0 | 127 | 254 | 123 |

- **FACT, cross-check**: interpolating this table at Cloud's ACT points (tables.md §5.1) gives 3.52 V → 49.6 °F (Cloud 50) and 0.47 V → 212 °F (Cloud 212). The ×2 °F scaling is right.
- **FACT, validity**: 0x0A00 ≤ raw ≤ 0xE9C0, i.e. **40-935 counts**.
  - ECT limits at [0x8ed8]/[0x8eda]; ACT limits at [0x8ec2]/[0x8ec4].
  - Outside that range: bad ECT uses ACT, then default [0x9428] = 75 (150 °F). Bad ACT uses ECT or [0x9427].
- **FACT**: Tcstrt (0xAD) = ECT at start, averaged over 8 samples (3923-392b). It sets the warm-up and closed-loop timers (§7).
- **Simulator values**: warm 195 °F ≈ 124 counts (0.61 V); 170 °F ≈ 180 counts; 80 °F ≈ 565 counts; 70 °F ≈ 615 counts (3.0 V). These are by interpolation of the table above.

### 6.2 MAF (ch6): Do_MAF 2dc7, lookup 2ddc-2e21

- **FACT**: Vmaf (0x24E) = MAF_Raw × 0x2800 / VCAL_raw (0x110). This is ratiometric to VCAL: with VCAL = 2.5 V, **Vmaf = volts × 4096**.
  - If VCAL reads 0, the divide overflows and Vmaf is clamped to 0xFFFF, i.e. **maximum airflow**.
- **FACT**: **Maf (0x250)** is interpolated from Maf_tfr (0x8DE2), word pairs (X = Vmaf, Y) with X descending. It is computed on every PIP rising edge (290f → 2d37).
- **FACT**: the ROM curve is the same curve as Cloud's Mustang MAF table (tables.md §5.2). Every Cloud value equals (Y − 1) × 0.3168 to within rounding.
- **UNKNOWN**: the unit factor. Two candidates:
  - **Y/4 kg/h** (SAD/Cloud "÷4" function scale; 659 kg/h at the top);
  - **0.3168·Y kg/h** (Cloud's published kg/h; 835 kg/h at the top).
  
  The ratio between them is 1.267. Both columns are given. Compare the ROM's Maf (0x250) with the simulator's airflow in ROM units (Y), not in kg/h, until the load arithmetic is traced.
- **Update 2026-11-19, settled:** **0.3168·Y kg/h**. The load and fuel arithmetic is traced in `a9l-tables-and-idle.md` §4.1-4.2 (every constant is a power of two at this scale; Load 1.0 is a full cylinder of standard air). Emulation agrees: with the module's two-slope injector model inverted in the simulator, open-loop λ from the delivered fuel matches Lambse within 2 % from idle to WOT (`emulator/tests/engine_a9l.rs`, `open_loop_lambda_matches_lambse`). The earlier emulator setting of Y/4 only balanced because a single-slope injector under-counted the fuel.

| V | counts | Y | Y/4 (SAD scale) | Cloud kg/h |
|---|---|---|---|---|
| ≤ 0.571 | ≤ 117 | 43 | 10.75 | 13.307 |
| 0.750 | 153 | 59 | 14.75 | 18.377 |
| 0.884 | 181 | 75 | 18.75 | 23.446 |
| 1.091 | 223 | 103 | 25.75 | 32.318 |
| 1.182 | 242 | 116 | 29.0 | 36.437 |
| 1.321 | 270 | 141 | 35.25 | 44.358 |
| 1.468 | 300 | 171 | 42.75 | 53.863 |
| 1.574 | 322 | 197 | 49.25 | 62.101 |
| 1.691 | 346 | 230 | 57.5 | 72.557 |
| 1.803 | 369 | 260 | 65.0 | 82.062 |
| 1.890 | 387 | 285 | 71.25 | 89.983 |
| 1.989 | 407 | 316 | 79.0 | 99.805 |
| 2.154 | 441 | 379 | 94.75 | 119.766 |
| 2.316 | 474 | 449 | 112.25 | 141.945 |
| 2.450 | 501 | 509 | 127.25 | 160.955 |
| 2.582 | 528 | 576 | 144.0 | 182.184 |
| 2.694 | 551 | 637 | 159.25 | 201.511 |
| 2.910 | 595 | 768 | 192.0 | 243.017 |
| 3.149 | 644 | 933 | 233.25 | 295.296 |
| 3.355 | 686 | 1097 | 274.25 | 347.258 |
| 3.544 | 725 | 1260 | 315.0 | 399.22 |
| 3.886 | 795 | 1577 | 394.25 | 499.341 |
| 4.177 | 855 | 1881 | 470.25 | 595.661 |
| 4.443 | 909 | 2195 | 548.75 | 695.149 |
| ≥ 4.768 | ≥ 976 | 2637 | 659.25 | 835.193 |

- **FACT, range check (3a2a-3a43)**: the reading is valid if raw ≥ Vmamin 0x12C0 (**75 counts, 0.37 V**).
  - It is also checked against ≤ Maxmaf 0xF500 (980 counts), but only while RPM < Vmarpm 0x4650/4 (4500 RPM).
  - Otherwise Imfmflg (R26.0) is set and load falls back to the RPM/TP model.
- **Simulator values**: warm idle 0.7-0.8 V (about 150 counts, ~14 kg/h).

### 6.3 TP (ch7)

- **FACT** (3932-3965): there is no table. **TP (0xAA) = TPS_Raw** (counts × 64).
  - Valid range: 0x0A00-0xF780 (40-990 counts; Tapmin [0x8eca], Tapmax [0x8ec8]).
- **FACT**: TPS_Min (0x126) is the learned closed-throttle value.
  - Starting value [0x8c02] = 0x3E80 (**250 counts, 1.22 V**).
  - It ratchets down only while RPM > 450 (4130-413c).
- **FACT**, throttle state (Update_WOT 37f3; Apt in 0xD0):
  - **Closed throttle**: TP ≤ TPS_Min + Tp_Delta [0x97aa] = 0x200 (8 counts).
  - **WOT**: TP > TPS_Min + Wotbrkv [0x97b0] = 0x8AC0 (**555 counts**) + 5 counts hysteresis [0x97ac].
- **Simulator values**: closed 0.8-1.0 V (165-205 counts). For KOEO the TP pass window is 100-250 counts (earlier note), and 176 counts works. Hold TP still at idle so TPS_Min settles.

### 6.4 VPWR / KeyPwr (ch2) → Vbat (0x211)

- **FACT** (3c01-3c50): k = 0x28000000/VCAL_raw, clamped 0x4189..0x8DFD. Then `Vbat×16 = ((k·0xB32C)>>16) × KeyPwr_raw >> 21`, capped at 0xFF and filtered.
  - **FACT**: Vbat (byte) = volts × 16.
- **FACT**: at nominal VCAL, **V_batt ≈ counts × 0.02737**. So 14.0 V ≈ 512 counts. The KOEO code-19 limit (200 counts) is 5.5 V.
- **INFERENCE**: this corresponds to a 17.9 % divider and is ratiometric to VCAL.

### 6.5 BP (HSI2 frequency) → Bp (0x1FE)

- **FACT**: [0x947b] = 1, so the BP sensor is present (Update_AD 3983-3a18).
  - Full period P = 2 × (edge time span)/(edge count); odd counts are dropped.
  - Then **R34 = 106,666,667 / P = f_Hz × 256**.
  - Lookup Bapxfr at 0x8C78 (ROM `ff ff d1 f7 41 a2 d1 f7 56 8a 75 b8`, word pairs) gives Ibap (0x12F) = (Y + 0x80)>>8. This is filtered into Bap_Filtl (0x130) and **Bp (0x1FE, byte)**.

| f (Hz) | X | Y | Bp |
|---|---|---|---|
| ≥ 162.25 | 41537 | 63441 | 248 |
| 138.34 | 35414 | 47221 | 184 |
| ≤ 116.84 | 29912 | 30883 | 121 |

- **INFERENCE**: Bp is in 1/8 inHg. 159 Hz gives Bp ≈ 239 (29.9 inHg, sea level).
- **FACT, validity**: Baptmr ≤ Vbpmax [0x8f70] = 154 ms, and the half-period must be within 1200-1783 ticks (code 22, from the KOEO note).
- **Simulator value**: a **159 Hz 50 % square wave** on HSI2. BP is only a barometer on A9L, so keep it constant while running.

### 6.6 EGO1 (chB, 0x11C) and EGO2 (ch5, 0x11E)

There is no table; the raw value is compared against a single threshold (§7).

### 6.7 NDS (chA), SCCS (ch4), TAR (ch0), VCAL (ch1)

- **FACT**, NDS (3b09-3b5a): flags change only when consecutive samples differ by ≤ 10 counts.

  | Counts | Flags |
  |---|---|
  | ≥ 952 | Indflg=1, A3C=0 |
  | 556-951 | Indflg=0, A3C=0 (neutral/clutch, no A/C) |
  | 412-555 | Indflg=1, A3C=1 |
  | < 412 | A3C=1 |

  - TRLOAD = 3, so Ndsflg ("in gear") = Indflg.
  - **INFERENCE**: about 704 counts gives neutral or clutch pressed with A/C off.
- **FACT**, SCCS (5ee7) windows in counts: Off < 48; Coast 51-190; Accel 225-372; Resume 394-583; **no button 585-796**; On > 920; anything else sets SCCS_error.
  - **FACT** (5ec4-5ecb): this decode runs only when Vstype = 2. A9L has Vstype = 1, so **SCCS is ignored**. If a value is wanted, about 690 counts means "no button".
- **FACT**, TAR (3968-397f): Tar (0x29E) ≈ max(0, 654 − counts) × 0.37, so it is 0 for raw ≥ 654 counts.
  - **FACT** (3c87): accel enrichment is armed when Tar > Aetar [0x900a] = 20 and load is rising.
  - **Simulator value**: hold TAR at **≥ 654 counts** (e.g. 700). The emulator's default 512 counts gives Tar ≈ 53 and spurious accel enrichment.
  - **UNKNOWN**: what physically drives TAR on this module. INFERENCE: an internal TP differentiator.
- **FACT**, VCAL: used only as the ratiometric reference for MAF and VPWR. **Use 512 counts (2.5 V)**. Zero breaks MAF.

## 7. EGO switch point and closed-loop entry

### 7.1 Switch threshold

- **FACT** (3ba6-3be9): both sensors use one constant, **0xD5C0 = 855 counts (4.18 V at the A/D)**, with no hysteresis.
  - Raw < 855 sets Egofl1 (Rea.7) / Egofl2 (Rea.6) = 1.
  - Raw ≥ 855 sets the flag to 0.
  - Each change sets Swtfl1/Swtfl2 and increments the crossing counters Egosss (0x2A4) and 0x2A5/0x2A6, saturating at 255 (3ccf-3ce3).
- **FACT**, integrator (42cd-42f4 copies Egofl1/2 into Ree.1, then 443e-444a/44ad-44b9): Egofl = 1 makes **Lambse larger**. Fuel is divided by Lambse (4c6c), so larger Lambse means **less fuel**.
  - So the strategy treats **< 855 counts as rich** and **≥ 855 counts as lean**.
- **Conflict**: the SAD comment at 3bae says "4.17 V = Rich", and the flag names say the opposite of what the integrator does. The integrator direction is code, not comment, so it is preferred.
- **INFERENCE**: the ECU's EGO input stage inverts and amplifies the sensor signal, so a lean sensor (~0.1 V) reads high and a rich sensor (~0.8 V) reads low.
  - **UNKNOWN**: the gain and offset of that stage.
- **Simulator rule**:
  - Drive lean ≈ 950-1000 counts and rich ≈ 300-500 counts, toggled across 855.
  - Check the polarity empirically. Lambse1/2 (0x20A/0x20C) should oscillate around its centre and not run to Lammax/Lammin. If it runs away, the polarity is reversed.
- **FACT** (8246-8277): KOER filters each EGO (Egobar1/2) and sets Egoste1/2 when the filtered value is > 0xD5C0.

### 7.2 Closed-loop entry (Update_clolp 41a1-42b6 → Clflg 0x210 = 1)

All of these must hold. The rows are in the ROM's test order (4267-42a0, FACT, listing). The first test that fails jumps to 42b3, which sets Olflg (Ree.2) = 1 and Clflg = 0. When every test passes, 42a2-42ae clear Olflg, set Ol_cl_transition (Reb.0) if Olflg was set, and set Clflg = 1. These are Olflg's only writes (42b3 sets it, 42a8 clears it; FACT, grep of the listing for writes to Ree bit 2, indirect writes not excluded). So the first failing row is the reason the strategy takes for open loop, and the emulator reports it that way: the GUFB ledger's `[phase] chain` lists these rows in this order (`emulator/docs/plans/ledger-format.md` §4.17). **INFERENCE**: there is no direct minimum ECT or RPM. Warm-up enters only through the start-temperature timers in row 3.

| # | Code | Condition (passes when) | Values | Label |
|---|---|---|---|---|
| 1 | 4267 | Qclol (Ree.3) = 1: Load (0x25C) > Min_cl_ld [0x9a9a] = 0xA4 | Any running load | FACT / INFERENCE |
| 2 | 426a | Qtpclol (R29.2) = 1: TP ≤ TPS_Min + Openlpv [0x9a92] = 0x8AC0 | TP less than 555 counts above closed (not WOT) | FACT |
| 3 | 426d | **Wrmego** (Ref.2) latched: Check_Timers(0x9a8c) passes **and** Egosss ≥ EGOCL1 [0x9a98] = 1 (at least one EGO crossing) | Start ECT Tcstrt ≥ CThigh [0x9e5e] = 0x55 (**170 °F**) → Atmr1 ≥ [0x9a8c] = **60 s**. 56-170 °F → Atmr1 ≥ [0x9a8d] = **100 s** and Atmr2 ≥ [0x9a8e] (= 0). ≤ CtLow [0x9e5f] = 0x1C (**56 °F**) → Atmr1 ≥ [0x9a8f] (= 0) and Atmr2 ≥ [0x9a90] = 3 s, Atmr2 counting once ECT first exceeds TEMPFB [0x9e60] = 0x44 (**136 °F**). Atmr1 = seconds since Cranking cleared | FACT |
| 4 | 4270-4274 | Ppctr = Pipnum [0x9ad1] = 4 (`jne`) | At least 4 PIPs since the last decel event | FACT |
| 5 | 4276 | Chkair (R25.6) = 1: thermactor logic 61ca-62b4, Check_Timers(0x93ce) | Hot start Atmr1 ≥ 56 s, mid ≥ 95 s. Dropped during long closed-throttle decels and briefly after high power demand | FACT |
| 6 | 4279, 427c | Hspflg (Re7.2) = 0, then Ldflg (Re9.1) = 0 (two tests, in this order) | Not on the RPM/speed limiter; not lugging | FACT |
| 7 | 427f-428a | Only while APT (0xD0) bit 0 is set: Ctntmr (0x144) ≤ Niold [0x9048] = 0xFF (`jgtu`, unsigned) | APT is −1, 0 or 1, so bit 0 is set at closed throttle (−1 = 0xFF) and at WOT (1), and the test is skipped at part throttle. Ctntmr is a byte, so with stock Niold = 0xFF this row always passes | FACT |
| 8 | 428c-4293 | Mfa_on (Rec.0) = 0, or Mfasw [0x8fdd] = 0 (`jne`) | Stock Mfasw = 1 (byte at 8fdd), so while managed-fuel-air cruise (MFA) is on the loop opens | FACT |
| 9 | 4295-42a0 | Hltmr_Off (R29.0) = 1, or Hltmr (0x14C, 1/8 s) ≤ Ol_time [0x9aa0] (`jgtu`, unsigned) | Ol_time = 0x10 = 2 s in Hltmr's 1/8 s units: open loop after 2 s at high load | FACT |

- **Recipe for a quick closed loop**:
  1. Start hot: ECT ≤ 180 counts (≥ 170 °F) at crank.
  2. Idle at about 700 RPM with steady TP.
  3. Wait 60 s after Cranking clears.
  4. Toggle EGO across 855 counts at about 1 Hz, following the commanded fuel if possible.

## 8. KOER self-test

### 8.1 Entry (Do_SelfTest 6e49, 6ec0-6f02)

**FACT**: all of the following must hold:
- Cranking = 0 **and** Undsp = 0 (RPM > 300).
- Stiflg = 1 (STI grounded: HSI_Sample bit 3 = 0) **and** Tsstil ≥ 8 (STI low for ≥ **1 s**).
- Vip_enable = 1 (Putmr ≥ 4 s) **and** Putmr high byte ≥ 0x18 (≥ **6 s** since the last reset).
- Vstype = 1 (≠ 2), so the VSCDT branch is skipped. Then 6f02 sets Self_test and runs the KOER table at **0x717E** (List C, Bg_point 0x74).

**FACT**: aborts. While Self_test = 1, releasing STI reboots (8440). So does Ndsflg = 1 (in gear; TRLOAD = 3; 6e77-6e8b). **NDS must read neutral (556-951 counts) for all of KOER.**

**INFERENCE**: if STI is grounded at key-on, KOEO runs. Starting the engine then reboots the module with Disable_nostart set. Reset_All clears Putmr, so KOER can begin 6 s after that reboot, provided the engine is running above 300 RPM.

### 8.2 Sequence and what the engine must do

R38 = step index. Most waits count Vip_timer_ex in 1/8 s.

| Step | Routine | Engine requirement | Code if it fails |
|---|---|---|---|
| 0 | Sub77 7be0 | No sensor failure-mode flags (Fmem_flags & 0xB8). Strategy then sets Lambse = 0x7333 (λ 0.90), target Rviprpm = [0x9e8c] = 200 × 8 = **1600 RPM**, fixed spark Saf = Vipspk 0x78 (**30° BTDC**), knock off, EGR 0 | 98 |
| 1 | Sub41 6f65 | Engine ID: **4 STO pulses** (8 cylinders) | — |
| 2 | Sub78 7c84 | After [0x9e8a] = 0x80 (**16 s**), \|RPM_Filt1 − 1600\| ≤ 250 RPM. Then ISC is frozen (Disable_isc) | 12 |
| 3 | Sub79 7ca3 | Range checks (counts): **ECT 63-235** (≥ ~152 °F); **MAF 125-375** (0.61-1.83 V at ~1600 RPM); **TP 100-250**; **ACT 63-761** | 21 / 26 / 23 / 24 |
| 4 | Sub80 7cc9 | If RPM_Filt1 < Vnmin 0x0E10 (**900 RPM**), skip straight to step 0x12. The EGO, thermactor, EGR and spark tests are then skipped silently | — |
| 5 | Sub81 7ce5 | Lean ramp: Lambse += 0x333/s, up to λ 1.30. Each EGO must read **lean** (filtered > 855 counts) within 20 s | 42 (EGO1) / 92 (EGO2) |
| 6 | Sub82 7d11 | Rich ramp down to λ 0.75, then wait 10 s. Each EGO must read **rich** | 41 / 91 |
| 7-8 | Sub83/84 7d4a-7d68 | AM1 (LIO b3) and AM2 (LIO b4) on (air upstream). Both EGOs must read **lean within 10 s** even though fuel is at λ 0.75 | 44 / 94 |
| 9 | Sub85 7d91 | AM1 off, AM2 on (air downstream). If **both** EGOs still read lean after 10 s → fail | 45 |
| 10 | Sub86 7daa | Air bypassed. If both EGOs read lean after 3 s → fail | 46 |
| 13 | Sub89 7e4c | EVP in the closed-valve window (60-138 counts) | 31 / 32 / 34 / 35 |
| 14 | Sub90 7e8f | EVR duty ramps from 0x20 to 0x6D over about 8.6 s. **EVP must rise > 80 counts** (Vevpdl 0x1400) above its saved value | 33 |
| 15-17 | Sub91-93 7f15-7f53 | Spark 5° for 5 s (RPM saved), then 30° for 5 s, with ISC frozen. **RPM must rise ≥ 150 RPM** (Vsprpm 0x258/4) | 18 |
| 18-19 | Sub94/95 7f55 | Target 1000 RPM ([0x9e94] = 125 × 8), ISC re-enabled. After 10 s, \|RPM − 1000\| ≤ 250 | 13 |
| 20 | Sub96 7f7f | Goosw [0x8ee6] = 0: **no goose / dynamic-response test**. BOO (Bihp [0x93bb] = 0) and PSPS (Pspshp [0x93bc] = 0, Vpssw [0x8fa6] = 0) tests are skipped. **No brake, PSPS or throttle input is needed** | — |
| 22-23 | Sub99 → Sub45 | Code output, fast pass then slow pass, as in KOEO (11 = pass) | — |
| 24+ | Sub103/110 818a… | Vcbflg [0x8ef9] = 1: optional cylinder balance. It starts only after a throttle tip-in and return to closed throttle. Without a tip it times out (4 × 30 s) and exits through Sub119 8434 | — |
| (CB) | Sub104-108 | Target 1552 RPM, ISC frozen. Each cylinder 8..1 is cut via Vcutout (injector skipped at 30d8); RPM is measured from PIP periods over 3 s. **RPM must fall > ~1.5 %** (Vcbpct 0x1EC/32768; second run up to 3.5 %). Opening the throttle mid-test aborts | n0 for weak cylinder n; 90 = pass; 77 = abort |

**Notes**
- **FACT** (3417-342d): ISC is a delta-sigma PWM on LSO bit 3, updated every 1 ms. Duty ≈ Iscdty_hi/128.
  - **INFERENCE**: average LSO bit 3 over about 100 ms to get bypass-air duty.
- **FACT** (2ab7-2ac8): Saftot = Saf + per-cylinder adjustment. The KOER fixed 30° is visible in the HSO SPOUT timing (§5.5): at 1600 RPM, T = 3906 ticks and the delay = 3038 ticks.
- **INFERENCE**: total time from entry to code output is about 2 minutes.

### 8.3 Minimum plant model to pass KOER (code 11)

**Air and RPM**
- RPM responds to ISC duty: open loop bypass-air → RPM, so the strategy can hold 1600 and then 1000 RPM within ±250 RPM.
- RPM responds to spark: +25° (5° → 30°) must add ≥ 150 RPM with fixed air, e.g. a torque factor that rises with advance up to about 30-35°.
- MAF voltage tracks airflow: 125-375 counts at 1600 RPM idle-up.

**EGO model** (see §7.1 for polarity): λ = commanded λ_fuel, plus air injection.
- Commanded lean (λ 1.3) → reads lean.
- Commanded rich (λ 0.75) → reads rich.
- AM1 and AM2 both on → reads lean even at λ 0.75.
- AM2 off with AM1 on, or both off → follows the fuel again (rich).

**Other inputs**
- EVP rises with EVR duty (LSO bit 2 software PWM): e.g. EVP counts = 96 + 300 × max(0, duty − 0.15).
- Warm ECT (≤ 235 counts), NDS neutral, TP closed and steady, STI grounded throughout.

**There is no shortcut around the EGO and air model.** The step-4 skip needs RPM < 900, but step 2 has just required 1600 ± 250 RPM. Without a working idle-air model you get code 12 or 13. Without an EGO or air model you get 41/42/44/45/46 (and the 9x codes for bank 2).

## 9. Other inputs needed for a normal run

### 9.1 Inputs and suggested values

| Input | Use in A9L | Suggested simulator value | Label |
|---|---|---|---|
| KI (HSI1) | Kihp [0x947a] = 0, so not in HSI_Mask and knock is never enabled (28c1 reads Last_HSI.1 but Knock_enabled stays 0) | Static | FACT |
| BP (HSI2) | Barometer only (§6.5). Default [0x947c] = 239 (29.9 inHg) ≈ 158.9 Hz | **159 Hz, 50 % square wave**, both edges | FACT |
| STI (HSI3) | Read directly from HSI_Sample bit 3 (3bf8). 0 = grounded = self-test request | Normal running: **bit 3 = 1 (open)**. KOER: 0 | FACT |
| CID (HSI5) | Ignored (§2) | Static | FACT |
| VSS (HSI6) | §4 | 0 Hz when parked. 0.9 MPH per Hz (INFERENCE) | FACT / INFERENCE |
| IDM (HSI7) | §3 | One rising edge per spark | FACT |
| TAR (ch0) | Accel enrichment trigger (§6.7) | **≥ 654 counts** (e.g. 700) | FACT |
| VCAL (ch1) | Ratiometric reference for MAF and VPWR | **512** | FACT |
| KeyPwr (ch2) | Vbat = counts × 0.0274 V. Feeds the injector offset | **≈ 510 (14 V)** running; ≈ 450 (12.3 V) key on | FACT |
| OCC (ch3) | Output-circuit checks: KOEO, and continuous code 87 when the pump turns off (7369-737f) | Keep the KOEO model: base + step per active output (pump LSO b7, EVR LSO b2, AM1/AM2 LIO b3/b4, CANP LIO b1) | FACT |
| SCCS (ch4) | Ignored (Vstype ≠ 2) | Any value, e.g. 0 or 690 | FACT |
| EGO2 / EGO1 (ch5/chB) | §7 | Toggle across 855 counts | FACT / INFERENCE |
| MAF (ch6) | §6.2; read inside the PIP handler | ≥ 75 counts whenever running (code 66 below that) | FACT |
| TP (ch7) | §6.3 | **≈ 176 counts** closed (0.86 V) | FACT |
| ECT / ACT (ch8/9) | §6.1 | Warm ≈ 124 counts (195 °F); ACT ≈ 565 counts (80 °F) | FACT |
| NDS (chA) | Neutral/clutch + A/C decode (§6.7) | **≈ 704 counts** = neutral, A/C off. In gear ≈ 980 | FACT |
| EVP (chC) | EGR position; closed window 60-138 counts | **≈ 96** closed. Should rise with EVR duty (KOER code 33; continuous 33 if Egrdc ≥ 0x6D at low load and EVP never moves) | FACT |
| FPM ([0x0930] bit 2) | Pump monitor (7347-7394) | **= LSO bit 7** (pump on) | FACT |
| PSPS (LIO b0), BOO | Pspshp = 0, Bihp = 0: ignored | Any value | FACT |

### 9.2 Continuous codes that a running simulation can trigger

Each code is a KAM bit, mapped through the table at 0x7143 (scanned MSB first).

| Code | Trigger | Label |
|---|---|---|
| 14 | RPM ≥ 500 and no PIP for > 90 ms | FACT (763d) |
| 18 | RPM ≥ 500 and no IDM rising edge for > 130 ms | FACT (7659) |
| 22 | BP edge missing > 154 ms, or half-period outside 1200-1783 ticks (2.88-4.28 ms, i.e. 117-174 Hz) | FACT (73dc-7403) |
| 51 / 61, 54 / 64, 53 / 63 | ECT / ACT / TP raw outside 40-935 (TP 40-990) counts | FACT |
| 56 | MAF > 980 counts while RPM < 4500 | FACT (7408) |
| 66 | MAF < 75 counts while running | FACT (741b-7430) |
| 31 / 32 / 34 / 35 / 33 | EVP out of range, or no EVP response to EVR | FACT |
| 41 / 91 | ≥ 240 s warm (Atmr2 > Vegotm), more than 10 closed→part→closed throttle cycles (Vptcnt), EGO crossings < Vegosw 8 (7452-74dd) | FACT. Not traced yet: where the crossing count is reset |
| 87 / 95 / 96 | Fuel-pump circuit: OCC no change; FPM on while the pump is off for > 1 s; FPM off while the pump is on | FACT |
| 29 | Enabled (Vsssw [0x8fd3] = 1; read with a 16-bit offset) | FACT (corrected 2026-11-22; measured) |

### 9.3 Behaviour to model on outputs

- **Fuel pump** (LSO b7): feed FPM from it.
  - **INFERENCE** (standard Ford behaviour, not traced here; Update_fpump is at 50ee): a ~1-2 s prime at key-on, then off until PIPs arrive.
- **ISC** (LSO b3, 1 ms delta-sigma PWM): average it to get bypass air. Idle control closes the loop on RPM.
  - **FACT**: base target Nubase [0x904a] = Neu_rpm [0x904c] = 0x54 × 8 = **672 RPM**, before temperature and other additions.
  - Cloud's 0x704A + 0x2000 matches this.
- **EVR** (LSO b2), **CANP** (LIO b1), **AM1/AM2** (LIO b3/b4): drive OCC and, for KOER, EVP and EGO.

## 10. Surprises and open questions

**Surprises**
- The ROM file is **32,768 bytes** (CPU 0x2000-0x9FFF), not 56 KB.
- **EGO polarity**: the code treats raw < 855 counts (4.18 V at the A/D) as rich and ≥ 855 as lean. KOER's Egoste ("lean") = filtered > 855. This contradicts the SAD comment at 3bae. The ECU's input stage must invert or offset the sensor; its transfer function is UNKNOWN.
- **Listing mislabels**:
  - (Corrected 2026-11-19.) Spout_low_time is 0x248 and Dwell 0x23C, as the header says: `[R74+ca]` and `[R74+be]` with R74 = 0x27E and signed short offsets. An emulator run confirms 0x248; Dwell follows from the same arithmetic and was not checked at run time.
  - 0x110 is VCAL, not VSS.
  - Vsssw is read from the labelled 0x8fd3 (= 1) through a 16-bit offset, so VSS code 29 is enabled (corrected 2026-11-22; an earlier reading took the offset as signed short −7 and gave 0x8ed3).
  - The comments on the Cranking-clear test say "ECTCNT <= 8"; the code requires ≥ 8.
  - Fuelpw is in 4.8 µs units, not ms.
- **A9L has a dormant EDIS path** (§5.6): one calibration byte, Hphidres 0x9449, turns SPOUT into an EDIS SAW.
- **SPOUT edge sense**: the code times the HSO *set* edge from advance, while `signal-characteristics.md` says the TFI fires on SPOUT's falling edge. The polarity of the output stage is unresolved.
- **CID is completely unused**. Cylinder 1 comes only from the 35 %-duty signature PIP, and full sync needs two signature PIPs exactly 8 PIPs apart.
- **No goose test, and no BOO or PSPS test, in A9L KOER**. Cylinder balance runs only after a throttle tip at the end.
- **Cloud's calibration addresses = CPU − 0x2000** (checked: MAF 0x6DE2 → 0x8DE2, injector offset 0x7B30 → 0x9B30, idle 0x704A → 0x904A).
- **Cloud's MAF kg/h column = (Y − 1) × 0.3168**: the same curve as the ROM, but 1.267 × the ROM's Y/4. Settled 2026-11-19: 0.3168·Y kg/h is right (§6.2; `a9l-tables-and-idle.md` §4.1).
- **TAR must be held high** (≥ 654 counts). The emulator default (512) triggers accel enrichment.

**Open questions**
- Electrical polarity of PIP, SPOUT and the injector drivers at the connector. The ROM shows only the HSO set/clear sense.
- Physical VSS pulses per mile (ROM scaling implies 4000 if Mph_Filt is 8.8 MPH).
- (Settled 2026-11-19: the MAF Y unit, Load and Perload are traced in `a9l-tables-and-idle.md` §4.1-4.2.)
- The unsynced injector bank skip pattern (302c-3031).
- Where the EGO crossing counters for continuous codes 41/91 are reset.
- The exact baseline for the cylinder-balance RPM-drop threshold.
