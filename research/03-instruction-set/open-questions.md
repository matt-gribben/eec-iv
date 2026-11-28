# Open Questions — Instruction Set

Items below are **UNKNOWN** or **conflicting** as of the 2026-08-03 research pass. Priority is relative to building a faithful 8061/8065 emulator.

---

## P0 — Emulator blockers

### Q1. What is pushed on interrupt / CALL when ROM banking is active (8065)? — **RESOLVED (FACT)**

**Resolution (2026-08-03 primary-manual pass):** Hardware stack frame is **only a 16-bit PC**. Bank is **not** stacked.

Evidence:
- Pocket C10 Interrupt Service: `SP←SP-2; Stack←PC; PC←vector` (no bank).
- CALL/SCALL same PC-only push (Software Manual instruction pages).
- Architecture §6-5.15.1: F7 stores PC on primary SP; vector is 16-bit start in **current** program bank.
- Architecture §6-5.13: PSW.MB holds program bank; ROMBANK+branch/CALL retarget; POPP restores MB (pins after next branch).
- Software Manual: PSW not auto-saved on call/interrupt/return → PUSHP required for bank image across ISR.

**Emulator rule:** Stack words = 16-bit PC offsets; on RET/RETEI, resume in bank implied by **current PSW.MB** (after any POPP). Per-bank vector tables required when expansion enabled.

**Residual:** Confirm production multi-bank bins follow Ford stub pattern (`PUSHP` / ROMBANK+JUMP / `POPP` / `RETEI`) via disassembly when dumps available.

### Q2. Odd-address word operations

**Issue:** What does silicon do on word/double access to odd addresses?

**Conflict:** MCS-96 docs often require even alignment; eectuning users report suspicion that some 8065 steppings mis-handle odd word mode.

**Next steps:** Directed test ROM on real hardware or high-fidelity bus trace; until then emulator should trap/log.

### Q3. Exact RETI side effects on I bit (8061) — **MOSTLY RESOLVED (FACT)**

**Resolution:** 8061 **RETI does not set PSW.I**. Operation is PC pop + I/O Status b4/b5 restore only (pocket C9; Software Manual p.3-122/3-123). 8065 **RETEI** is the instruction that sets I (`PSW.b15←1`).

**Recommended 8061 epilogue (Software Manual):** `DI` → `POPP` → `RETI` (no EI in the published template).

**Residual VERIFY (lower priority):** After PUSHP-as-first-instr (I already 0 from vectoring) + POPP + RETI, I remains 0 unless software EI elsewhere. Confirm A9L/GUFB ISR tails for `EI` placement and whether any ISR omits PUSHP. Architecture Table 5-3’s claim that 8061 RETI sets I is a **documentation error** (name stolen from RETEI).

### Q4. Composite flags N+Z and C+Z

**Issue:** Are bits 2 and 1 independently latched mirrors updated with every flag write, or purely combinatorial read-as?

**Why it matters:** POPP must restore them correctly; wrong model fails corner-case branches.

**Next steps:** Compare Ford vs Intel 8096 PSW diagrams; write flag-stress test once hardware available.

---

## P1 — Important for accuracy

### Q5. JNVT / JVT and VT clear-on-test

**Issue:** Classic MCS-96: some overflow-trap jumps clear VT when tested. Does 8061/8065 JVT/JNVT clear VT?

**Ford C7–C8:** Shows VT column with `0` for JNVT/JVT rows in one summary style — may mean “clears VT” or “result VT=0”. Ambiguous.

**Next steps:** Silicon test; check Software Manual.

### Q6. Unsigned JGTU / JLEU exact flag predicates

**Issue:** Ford C15 unsigned table lists specific Z/N/V/C/ST patterns for each desired relation after CMP. Need a clean boolean expression matching all rows (C+Z bit vs raw C and Z).

**Next steps:** Transcribe C15 tables fully into boolean tests; validate against SAD’s conditional pseudo-source.

### Q7. Interrupt sample points / non-interruptible instructions — **PARTIALLY RESOLVED**

**FACT:** Service after complete instruction; long mul/div complete first (MCS-96 family shape; no Ford contradiction found).

**FACT (8065 suppressed list — Architecture §6-5.15.1 / Software Manual):** No service during POPP, PUSHP, RET, RETEI, ROMBANK, DI, EI, SIGND/ALT (+ modified op), ROMBANK+CALL/SCALL (+ follower), ROMBANK+unconditional branch (+ follower), and certain master-timer low-word accesses.

**Residual:** Exact 8061-only suppressed list beyond DI/EI latency notes; max disable latency on silicon.

### Q8. F7 INT when executed vs when internally generated — **RESOLVED (FACT)**

**Resolution:** Interrupt controller causes IR to **ignore MBus opcode and substitute microcode F7**. Program-fetched F7 executes as **NOP** (pocket C13 note 4; Architecture §5-3.11.1). Emulator may model entry as a distinct control path with the documented side effects rather than literally decoding F7 from memory.

### Q9. ROMBANK prefix scope — **PARTIALLY RESOLVED**

**FACT:** ROMBANK is legal before listed branch/CALL/RET/RETEI family ops; for unconditional branch, MB latch commits **two instructions later** so first follower can PUSHP old bank. Conditional: commit only if taken. Does not prefix most data ops (invalid list in Software Manual).

**Residual:** Full interaction matrix for data-bank vs program-bank on every address mode (Table 6-16 still needs clean transcription — see 8065 open-questions T4).

### Q10. ALT stack and interrupts — **RESOLVED (FACT)**

**Resolution:** During interrupt vectoring, PC is **always** pushed on the stack referenced by **primary SP** (`0020`/`0021` on 8065). ALT only affects software stack instructions that are ALT-prefixed. Architecture §6-5 stack ops note.

---

## P2 — Completeness

### Q11. OEM assembler pseudo-ops

**Missing:** Full list of Ford Cross-Assembler directives (SECTION, BANK, HSO macros, etc.).

**Mostly resolved 2026-11-28:** SWMAN chapter 10 lists every pseudo-op (Table 10-2, p. 10-7) and the special characters (Table 10-4); see `technical-notes.md` §8.3. Still open: the pseudo-ops' detailed semantics (scale and sign arguments of `DB`/`DW`/`EQU`, `USING`), which only the *Cross-Assembler User’s Guide* gives; it is not public (searched 2026-11-28).

### Q12. NORM unavailable on 8065?

**Ford** marks NORM with † (8061 only). Confirm no 8065 opcode alias and no strategy dependence on NORM for 8065 bins.

### Q13. Exact state times for every mode

**Have:** Representative Ford summary numbers.  
**Want:** Complete internal/external ST matrix digitized from C4–C10 for cycle-accurate core.
**Update 2026-11-21:** the Software Manual ch. 3 state times (internal/external operand, internal/external stack, taken branches, shift counts, SIGND + 4) are encoded in the io-timing profiler (`../05-hardware-io/io-timing/tools/iotiming`), which recounts emulator runs with them. The emulator itself still uses one cost per instruction form (gap D2, [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §9.2).

### Q14. Pipeline / prefetch queue depth on 8061

**Intel 8096:** 4-byte queue; jumps flush.  
**8061 M-Bus:** Slave PC design may differ in visible timing.

**Impact:** Logic-analyzer debugging vs pure functional emu.

### Q15. Software Manual “relational operators” and compiler output

Ford C15 discusses source-level `>`, `>=` mapping to jumps — confirms C/PLM-like compilers existed. Recover compiler calling conventions?

---

## Conflicting claims log

| Topic | Source A | Source B | Resolution |
|-------|----------|----------|------------|
| Opcode FF | 8096 = RST (Intel) | 8061/5 = NOP (Ford, eectch98) | **Use Ford** for EEC |
| Opcode F1 | absent on 8096 | RETI/RETEI on 806x | **Use Ford** |
| BR E3 | 8096 has it | 806x unassigned | **No BR** on EEC |
| Register file size | “256 bytes RAM” casual | 0012–00FF + SFRs; 8065 to 03FF banked | Prefer **Ford maps** |
| 8065 interrupt count | “40 channels” (Wiki) | Detailed B8 list | Wiki ≈ Ford; implement from **B8** |
| State clock | 8096 NMOS: 3 osc/state; 80C196: 2 osc/state | 8061/5: 3 osc/state (Ford) | **3×XTAL** for EEC cores |

---

## Suggested verification order for emulator

1. Single-step ALU ops + flags against handmade vectors (no interrupts).  
2. Addressing mode matrix including R0 absolute.  
3. Stack CALL/RET/PUSH/POP depth tests.  
4. 8061 interrupt inject + RETI.  
5. 8065 BANK/ROMBANK + dual stack.  
6. FE signed mul/div + ALT.  
7. HSI/HSO-triggered IRQs with timer crystal model.  
8. Multi-bank strategy boot to idle loop on real bin.
