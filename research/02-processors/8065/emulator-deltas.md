# Emulator deltas: 8065 beyond 8061

Checklist of behavior that a working **8061** emulator still lacks for **8065 / EEC-V** ROM dumps.

Priority: **P0** = will not boot multi-bank strategies; **P1** = boots but wrong timing/I/O; **P2** = polish / rare paths.

---

## P0 — Correctness / boot

| # | Item | 8061 baseline | 8065 requirement | Side effects / notes |
|---|------|---------------|------------------|----------------------|
| 1 | Register file size & layout | `0x12`–`0xFF`, SP@`0x10` | SFRs to `0x23`, SP@`0x20`, ASP@`0x22`, RAM through `0x3FF` in 4 banks | Strategies that touch `0x100+` as regs will corrupt if only 256B modeled |
| 2 | `BANKn` opcodes `F4`–`F6`,`FD` | N/A / NOP | Switch PSW b8–b9; change 8-bit direct register interpretation | Wrong bank → silent data corruption |
| 3 | Internal bank access algorithm | N/A | Implement Ford Table 6-6 truth table (8 vs 16-bit refs, word vs byte, stack) | **DONE** — see [tables.md](tables.md) §5a |
| 4 | External memory banking | Single 64KB | BS0–3 / bank register / PSW b10–13; up to 16×64KB | Image load must map multi-bank BINs |
| 5 | Reset bank + PC | PC=`0x2000` | PC=`0x2000` in **bank 8** default | Wrong bank → fetch garbage |
| 6 | `ROMBANK` (`10 nn`) | unused | Prefix latch; one-instr data bank override; branch bank update rules; +4 states | Heavy use in multi-bank strategies |
| 7 | Memory Expansion Enable | N/A | I/O status `0x000A` bit 4 | Without enable, BS pins / ROMBANK ineffective |
| 8 | Vector table | 8 vectors `2010`–`201F` | **40** vectors `n2010`–`n205F` (Table 6-20) | Full map in [tables.md](tables.md) §5b; per-bank copies required |
| 9 | `RETEI` (`F1`) | `RETI` | Return **and** set PSW interrupt enable | Missing enable → IRQ death |
| 10 | Dual stack + `ALT`/`FE` | one SP | ASP + contextual `FE` decode (ALT vs SIGND) | Mis-decode FE breaks mul/div or stack |

---

## P1 — I/O and timing (strategy fidelity)

| # | Item | Notes |
|---|------|-------|
| 11 | HSO CAM 30 + manual/auto load | Injector/spark schedules; 8061’s 12-slot CAM insufficient |
| 12 | Dual timers (24-bit master + 16-bit alt) | Degree-mode via HSI; HSO command reset |
| 13 | Event counters (4) | Steal CAM slots; secondary HSI clocks |
| 14 | HSO interrupt identity (up to 32 sources) | Pending/mask register pairs #1 and #2 |
| 15 | HSI FIFO 15 + edge/mode reg + 50% IRQ | Capture correctness for PIP/VSS/etc. |
| 16 | Dual ADC pipelines + arbitration | Immediate vs timed; byte-only result rules |
| 17 | I/O expander mode | Optional for modules that use external decoder |
| 18 | Watchdog + pause/reset interactions | KAM retention paths |
| 19 | Crystal/state-time parameter | per image: 18 MHz for P3M, CCAQA, CDAN4, CDAN6, CQAB1; 15-20 MHz for RZASA, NGIC9 ([io-timing.md](../../05-hardware-io/io-timing.md) §1.3.1, C21); HSO/HSI µs scale |
| 20 | Interrupt-suppressed instruction list | POPP, ROMBANK, SIGND, DI, ROMBANK+CALL… |
| 21 | Divide N-flag correct on 8065 | Behavioral delta vs 8061 |
| 22 | Companion MMIO (DUCE/CART/EBC) | PWM, SCP, HLOS — strategy may hang if missing |

---

## P2 — Accuracy / edge cases

| # | Item | Notes |
|---|------|-------|
| 23 | Step D odd-word bank access errata mode | Optional silicon match |
| 24 | Per-instruction ROMBANK legality/cycle tables | Software Manual per-opcode PREFIXES sections |
| 25 | HSI/HSO latency tables | Closed-loop spark/fuel phase |
| 26 | A/D conversion cycle count | 174 states (8.7 vs 26.1 µs resolved: io-timing.md §5.1); immediate/timed arbitration per HWREF Table 6-17 |
| 27 | KAVDD keep-alive semantics | On-chip RAM survive key-off |
| 28 | Single-bank 8065 modules | Expansion disabled path |
| 29 | 8063 subset mode | Rare |
| 30 | MBus wait-states on branches | Hardware-in-loop / bus-level emulators |

---

## Suggested implementation order

1. Expand address decode + SFR block to `0x0000`–`0x03FF` with 4 RAM banks and dual SP.  
2. Implement `BANKn` + PSW bank bits (internal only).  
3. Multi-bank external memory image + reset bank 8.  
4. `ROMBANK` prefix + mem-expand enable.  
5. IRQ controller 40 + `RETEI`.  
6. `ALT`/`FE` dual-stack.  
7. HSO redesign.  
8. HSI/ADC upgrades.  
9. DUCE/EBC stubs.  
10. Cycle timing calibration against known strategy loops.

---

## Test ROM ideas

| Test | Pass criteria |
|------|----------------|
| Reset fetch | First instructions from bank 8 `0x2000` match BIN |
| `BANKn` walk | Write unique patterns per bank; read back via 8-bit directs |
| Cross-bank data | Code in bank 8, table in bank 1 via `ROMBANK` load |
| ISR round-trip | Force HSO IRQ → vector → `RETEI` restores enable |
| `CALLALT` | Push/pop on ASP without clobbering SP stack |
| HSO pulse | Schedule pin toggle at T+N; observe at correct state count |
| ADC timed | HSO start → EOC pending → result channel tag |

---

## Related corpus paths

- [technical-notes.md](technical-notes.md)  
- [tables.md](tables.md)  
- [../../08-emulator-notes/](../../08-emulator-notes/)  
- [../8061/](../8061/)  
