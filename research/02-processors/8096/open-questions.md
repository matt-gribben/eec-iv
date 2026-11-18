# Open questions — MCS-96 / 8096 context for 8061/8065

Items to resolve before treating MCS-96-derived behavior as gospel in a **cycle-accurate** 8061/8065 emulator. Each lists why it matters, current evidence, and a verification path.

---

## 1. Per-opcode state times on 8061

**Status:** UNKNOWN  
**Why it matters:** Strategy timing loops, HSO scheduling jitter, diagnostic KOEO/KOER timing.  
**Evidence:** Cloud gives aggregate “1–2 µs typical” and add/mul marketing numbers @ 15 MHz; Intel publishes full tables only for commercial parts (8096 marketing, 80C196 full tables).  
**Verify:** Logic analyzer on J3 (M-Bus) with known instruction sequences; compare against 8096 tables scaled by state definition; community RE timing docs if any.

---

## 2. State-time divisor on all 8061/8065 variants

**Status:** Likely /3 (Cloud + classic 8096), but not silicon-proven for every second source (Motorola “slip spec” rumor).  
**Why it matters:** Timer ticks every N states; wrong divisor breaks real-time I/O emulation.  
**Verify:** Measure CLKOUT or master timer period vs crystal on Intel vs Toshiba vs Motorola modules.

---

## 3. Prefetch queue depth and flush cost on 8061

**Status:** UNKNOWN for 8061; 80C196 documents 4-byte queue + 4-state reload.  
**Why it matters:** Branch timing, interrupt latency.  
**Verify:** M-Bus instruction stream traces around taken jumps.

---

## 4. Interrupt stack frame (exact push order)

**Status:** UNKNOWN for 8061  
**Why it matters:** Correct `RETI` / nested interrupt emulation.  
**Evidence:** MCS-96 software convention uses PUSHF/POPF around ISRs; hardware auto-stack contents for 8061 not in public Ford docs.  
**Verify:** Disassemble EEC interrupt prologues/epilogues across calibrations; single-step on hardware emulator.

---

## 5. Unsigned multiply/divide availability on 8061

**Status:** CONFLICT in Cloud  
**Evidence:** 1997 summary lists some MULU/DIVU as “not in 61”; later opcode maps show `ML*` / `DIV*` style entries for 8061/5.  
**Verify:** Frequency analysis of opcodes `4C–4F`, `6C–6F`, `8C–8F`, `FE`-prefix in ROM dumps; compare to 8096.

---

## 6. Opcode `FD` on 8061 vs 8065

**Status:** CONFLICT / ambiguous  
**Evidence:** Cloud Table 9: `FD` = NOP on 8096, unused or BANK3 on 8065 path. Table 10 end: `FD` NOP 8096 vs BANK3 8065.  
**Verify:** 8061-only vs 8065 calibrations; ensure emulator gates bank ops on CPU type.

---

## 7. Whether 8061 implements `BR` (E3) as illegal / NOP / trap

**Status:** Documented as 8096-only (nu on 8061)  
**Why it matters:** Unimplemented opcode behavior (trap vector?).  
**Verify:** Force E3 on hardware or observe unused opcode paths in ROM (should be absent).

---

## 8. PSW layout vs INT_MASK dual mapping

**Status:** 8096 packs INT_MASK in PSW low byte; Cloud 8061 shows separate INT_MASK @ 08H  
**Why it matters:** PUSHF/POPF semantics and EI/DI interaction.  
**Verify:** Disassemble flag save sequences in EEC ISRs; check if PUSHF alone saves masks.

---

## 9. HSI FIFO / HSO CAM exact depths and bitfields on 8061

**Status:** Cloud gives 11×24 FIFO and 12×24 CAM — community, not Intel  
**Why it matters:** Overflow conditions, command encoding bits for injectors/spark.  
**Verify:** Write patterns via strategy code + capture; compare multiple Cloud revisions; any Ford internal docs if surface.

---

## 10. ADC conversion time and sampling model on 8061

**Status:** Wikipedia “non-sampling”; channel count 13 (Cloud) vs 8 (8097)  
**Why it matters:** ECT/TPS/EGO read latency in strategy.  
**Verify:** Time AD complete interrupt from command write on hardware.

---

## 11. M-Bus protocol full state machine

**Status (2026-08-03):** Primary protocol + AC tables extracted into `../8061/technical-notes.md` §5 (Ford Architecture Manual Appendix A).  
**Why it matters:** Hardware ROM emulators (J3 pods, PRU projects).  
**Still verify:** Live J3 scope capture; 8065 Appendix E bank expansion if targeting multi-bank modules.

---

## 12. 8065 bank register file and I/O window exact map

**Status:** Wikipedia high-level (4 banks, SP at 20H); incomplete primary doc  
**Why it matters:** 8065 ROM emulation.  
**Verify:** Dedicated 8065 RE (see [`../8065/`](../8065/)); dump bank-switch instruction effects.

---

## 13. NMI / TRAP / unimplemented opcode vectors on 8061

**Status:** 8096 NMI → external 0000H (dev systems); TRAP → 2010H  
**8061:** UNKNOWN mapping for NMI/unimp  
**Verify:** Hardware + exception paths in ROM.

---

## 14. Second-source behavioral differences (Toshiba / Motorola)

**Status:** Cloud: Motorola “slip spec” and timing differences  
**Why it matters:** Emulator “golden” behavior may match Intel but not all ECUs.  
**Verify:** Comparative testing if multiple modules available.

---

## 15. How much of 80C196 WSR / extra opcodes ever appear in Ford code

**Status:** Expected **never** for EEC-IV 8061/65  
**Verify:** Scan dumps for `PUSHA`/`BMOV`/`IDLPD` encodings — should be zero; if nonzero, reassess CPU identification.

---

## Priority order for emulator project

1. Opcode presence/absence (#5, #6, #7) — **blocks correct decode**  
2. SP/SFR/vector bases (resolved at table level; confirm on dump)  
3. Interrupt frame (#4)  
4. Timer/HSI/HSO bitfields (#9)  
5. Cycle accuracy (#1–#3, #11)

---

## Related

- [technical-notes.md](technical-notes.md)  
- [8096-vs-8061-delta.md](8096-vs-8061-delta.md)  
- [sources.md](sources.md)  
