# Open Questions — Emulator Design

Items that **block** or **risk** a correct 8061/8065 dump-running emulator.  
See [sources.md](sources.md) for search provenance.

Legend: **BLOCKER** must resolve before claiming correctness · **HIGH** major fidelity risk · **MED** can ship with documented assumptions · **LOW** polish.

---

## B1. Complete 8061 instruction timing table (BLOCKER for cycle-accurate mode)

**Issue:** Public sources give average times and a few examples (add 0.8 µs, mul 5.2 µs @ 15 MHz) but not a full state-time table for every opcode × addressing mode × bus width.  
**Impact:** Fuel/spark HSO scheduling and interrupt jitter will drift vs hardware if wrong.  
**What to do:** Extract 8096 timing from Intel handbook (S8); instrument real ECU M-Bus with logic analyzer; compare to any recovered historical simulator (S17).  
**Interim:** Instruction-accurate + **timer-accurate** (advance I/O timer by fixed state count per instruction class) without claiming perfect cycles.  
**Status 2026-11-21:** still open. The emulator's coarse costs against the manuals: [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §9.2 (D2 and the other gaps D1-D19).

## B2. 8061 vs 8096 semantic deltas beyond opcode map (BLOCKER)

**Issue:** Most code is “transferable” (S1) but SFR map, interrupt entry, RETI vs 8096 POPF sequences, and undefined opcodes differ.  
**What to do:** Diff SAD/Ghidra 806x decode against Intel 8096; fuzz undefined opcodes on hardware or capture from ROMs (never emit vs trap).  
**Known facts:** No BR (`E3`); FF is NOP not RST; F1 is RETI/RETEI.

## B3. 8065 interrupt vector map (40 channels) (BLOCKER for 8065)

**Issue:** Wikipedia (S9) states 40 channels; S1 documents only classic 8-vector 8061 table. No complete public 8065 vector address list found in this research pass.  
**What to do:** Mine EEC-V bins + Software Manual (S4) + Custom IC doc (S3); SAD symbols for vector tables.  
**Status 2026-11-21:** transcribed from HWREF Table 6-20 in `../02-processors/8065/tables.md` §5b. The emulator's 8065 core (V1) does not take interrupts yet (`../../emulator/docs/plans/eec-v.md`, V2).

## B4. Register banking mechanics on 8065 (BLOCKER for multi-bank dumps)

**Status 2026-08-03:** Ford Table 6-6 truth table + external bank/ROMBANK rules transcribed in `02-processors/8065/tables.md` §5a–5c. Remaining: validate against multi-bank BIN; optional Step D errata mode.

**Issue:** BANK0–3 / ROMBANK opcodes exist (S1). Register space to 0x3FF in 4 banks (S9, S16 snippets). Exact:

- Which addresses are banked vs global (SFRs, SP)?
- Default bank after reset?
- Interaction of ROMBANK with PC and data accesses?

**What to do:** Primary Ford docs + multi-bank bin RE (eectuning “8065 bank swapping” thread S16).

## B5. External memory map variance across modules (HIGH)

**Issue:** S1 map (KAM at ~0x0A00, external RAM ~0x0100, console windows) is **A9L-centric / diagram-derived with OCR uncertainty**. Different companion chips change windows.  
**Impact:** Wrong KAM/RAM placement → strategy corruption or bogus adaptive learning.  
**What to do:** Per-calibration memory maps in `../09-calibrations/`; Custom IC Architecture (S3).

## B6. Watchdog kick protocol (HIGH)

**Issue:** Write to 0x05 kicks watchdog (S1). Period is “every 64K state times” class claim exists in MCS-96 literature but **exact 8061 overflow behavior and required kick pattern** not fully specified in S1.  
**Impact:** Emulator resets in loops if too aggressive; hangs if too loose.  
**Interim:** Configurable period; log kicks; option to disable for unit tests.  
**Status 2026-11-21:** period settled from Ford: 46,080-49,152 states on the 8061, 122,880-131,072 on the 8065, serviced by a reference to 0x05 ([`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.8). Whether a read services the 8061 watchdog: CONFLICT C26 there.

## B7. Interrupt entry/exit micro-sequence (HIGH)

**Issue:** S1 describes pending register, mask, priority encoder, vectors, software stack for PC/PSW — but not exact push order, whether interrupts are edge/level, nesting depth limits, or latency in state times.  
**8065 RETEI vs 8061 RETI** semantics need precise definition.  
**What to do:** Software Manual (S4); compare with MCS-96 interrupt chapter carefully for deltas; RE ISR prologues in A9L.  
**Status 2026-11-21:** mostly settled for the 8061: PC-only frame, vectoring keeps I, A9L ISRs are `pushp … di; popp; reti`, RETI runs one more instruction before the next interrupt ([implementation-findings.md](./implementation-findings.md) F1, F18). State-time latency is still coarse (21 states in the emulator).

## B8. HSO command encoding (HIGH)

**Issue:** 8-bit HSO command field selects channel and action; **bit-level command encoding table** not fully reproduced in S1 text extracts used here.  
**Impact:** Cannot correctly fire injectors/spark without command decode.  
**What to do:** Full eectch98 figures + Custom IC doc + RE of HSO setup routines in ROMs.  
**Status 2026-11-21:** 8061 command bits, interrupt rules and the 12-deep command file are FACT ([implementation-findings.md](./implementation-findings.md) F17; [`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4.4); 8065 HSO in [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.2, §3. Open: channels A-E written without bit 5 (hsi-sti-sto.md C19).

## B9. ADC conversion time and channel mux (MED)

**Issue:** 13-channel 10-bit successive approximation (S1). MCS-96 often ~88 state times; 8061 exact **UNKNOWN**. Non-sampling (S9) vs sample/hold on later parts.  
**Interim:** Fixed conversion delay + completion interrupt; return scripted sensor values.  
**Status 2026-11-21:** 176 states on the 8061, 174 on the 8065 (FACT, [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.6); A9L's register format in [implementation-findings.md](./implementation-findings.md) F3.

## B10. Signed multiply/divide prefix FE (MED)

**Issue:** FE prefixes signed mul/div (S1). Interaction with incomplete multi-byte sequences and interrupts mid-prefix **UNKNOWN**.  
**What to do:** Treat FE as sticky prefix for next arithmetic op; test against ROM code patterns.

## B11. Zero register write behavior (LOW)

**Issue:** Address 0 is always-zero (S9). Writes: ignored vs fault — **UNKNOWN**.  
**Interim:** Ignore writes; never raise exception (ROMs may not write).

## B12. M-Bus word transfer addressing (MED for HW co-sim only)

**Status (2026-08-03):** Resolved from Architecture Manual App. A — both DAR address bytes always loaded; STB toggles **A0 only** for adjacent byte; word high-byte **read** samples on IT↑/DI↓ (no second STB); one word per DAR load. See `../02-processors/8061/technical-notes.md` §5.  
**Impact:** Only if emulating bus slave in PRU/FPGA. Software flat-memory emu: irrelevant.

## B13. Golden traces / prior simulator artifacts (HIGH for validation)

**Issue:** EECTuning “Simulation of the EEC” (S17, 2007) claimed a solid 8061 core. Source/binaries not recovered this pass. No public logic-analyzer golden traces found.  
**What to do:** Archive recovery; build own traces from J3; use KOEO self-test pass as functional golden.  
**Status 2026-11-21:** two short J3 captures (SD20 EEC-IV, VFA2 EEC-V) are in `../11-j3-interface/captures/`; A9L's KOEO runs end to end in the emulator (F16). No golden trace has been compared yet (M9).

## B14. Vendor timing differences (LOW–MED)

**Issue:** Motorola 8061 “slip spec” / edge timing vs Intel/Toshiba (S1).  
**Interim:** Ignore for functional emu; document if cycle-matching a specific module.

## B15. Reset bank and “Memory Bank #8” wording (MED)

**Issue:** S1: “At Reset, PC = 0x2000 in Memory Bank #8”. For single-bank 8061 this may be leftover multi-bank terminology.  
**What to do:** Confirm 8061 has no ROM bank; 8065 reset bank ID from docs.

## B16. Full Custom IC / Software Manual text (BLOCKER for peripherals depth)

**Issue:** Full Architecture Manual PDF is present (`10-sources/8065/…534 pp`); App. A MBus **done**. Remaining chapters (HSI/HSO depth, Appendix E bank expansion, full DC specs) still partially unmined. Software Manual similarly large.  
**What to do:** Obtain complete PDFs into `../10-sources/pdfs/` and re-extract HSO command codes, bank registers, serial port.

## B17. Plant coupling requirements (MED — scope)

**Issue:** How much engine model is required before closed-loop fuel code is meaningful?  
**INFERENCE:** For strategy bring-up: scripted PIP + fixed TPS/ECT/MAF + HSO event log is enough. Full thermodynamics not required for CPU correctness.  
**Status 2026-11-21:** the emulator has an A9L engine and vehicle model; with it closed loop holds λ 1.00 and KOER passes (`../05-hardware-io/engine-sim-a9l.md`; `../../emulator/README.md`).

## B18. Endianness of multi-byte values (LOW — believed settled)

**Issue:** MCS-96 is little-endian for words.  
**FACT/INFERENCE:** Community dumps and SAD treat 806x as little-endian; verify on vector table words in known bins.  
**Status 2026-11-21:** settled: FACT, little-endian, including long-index and immediate words ([implementation-findings.md](./implementation-findings.md) F5).

---

## Conflicts between sources

| Topic | Claim A | Claim B | Prefer |
|-------|---------|---------|--------|
| State time base | 8061 XTAL÷3 (S1) | 80C196 XTAL÷2 (Intel 80C196) | **S1 for 8061** — different product |
| Internal “256 bytes RAM” | Chip has 256 B RAM (S1, S19) | Register file is the 256 B (S9, S19) | Same physical resource: register file + SFRs |
| Bank opcodes on 8061 | eectec10 mentions bank0–3 as 8061 extras | eectch98 assigns BANK* to **8065 only** | **S1 1998 (eectch98)** more careful |
| FF opcode | 8096 RST | 8061/5 NOP | **S1** — implement NOP |
| Vector base | 0x2010 (S1, S9) | 8096 uses 0x2000 region differently | Use **8061 table only** for EEC |

---

## Recommended verification order

1. Obtain complete S3 + S4 PDFs.  
2. Pick one well-known dump (e.g. A9L) and map with SAD.  
3. Implement ISA + register file + timer + RETI; run until first infinite wait on peripheral.  
4. Add HSI/HSO enough for PIP→SPOUT path on TFI strategy.  
5. Capture hardware M-Bus/timer trace for golden comparison.  
6. Expand to 8065 banking only after 8061 solid.
