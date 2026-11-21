# Emulator Design Notes — 8061/8065 EEC-IV Dumps

**Topic:** `emulator-design`  
**Goal:** Specify a software emulator that can run genuine Ford EEC-IV/V ROM dumps on 8061/8065-class cores.  
**Scope:** Research and architecture only — no implementation code in this folder. The implementation is in [`../../emulator`](../../emulator/README.md).  
**Sources:** Cited as `S#` per [sources.md](sources.md).  
**Labels:** **FACT** · **INFERENCE** · **UNKNOWN**

---

## 1. Problem statement

### 1.1 What “running a dump” means

An EEC dump is not a freestanding application binary for a general-purpose OS. It is a **bare-metal engine control image** that:

1. Starts at a fixed reset vector in external program memory.
2. Configures on-chip SFRs (timers, HSI/HSO, ADC, interrupts, ports).
3. Continuously services **time-based I/O** (crank edges in, injector/spark edges out).
4. Uses a large **register file** as primary working storage (register-to-register ISA).
5. Depends on **Keep Alive Memory (KAM)** for adaptive state across key cycles.
6. Implements **self-test** (KOEO/KOER) and limp strategies (LOS) that exercise wide peripheral coverage.

A correct emulator therefore is a **system model** (CPU + memory map + event I/O), not only an instruction interpreter.

### 1.2 Target CPUs

| CPU | Role | Address model |
|-----|------|---------------|
| **Intel 8061** | Classic EEC-IV | 64 KB flat |
| **8065** | Enhanced (EEC-V and some late EEC-IV-class) | Banked, up to ~1 MB |
| **8096 / MCS-96** | Commercial cousin | Reference for ISA *semantics*, not pin/SFR/bus |

**FACT (S9, S10):** MCS-96 was commercialized *from* the 8061, not the other way around. Peripheral pin sharing, M-Bus, and I/O counts differ substantially.

**FACT (S1):** 8061 supplied by Intel, Toshiba (6127/6126), Motorola; Motorola timing “slips spec” slightly.

### 1.3 Success criteria (proposed)

| Milestone | Pass condition |
|-----------|----------------|
| M0 | Decode/execute pure register-file code sequences; unit tests for ALU/flags |
| M1 | Reset at `0x2000`; run ROM until first peripheral wait; RETI works |
| M2 | Master timer + watchdog + interrupt controller correct enough for init |
| M3 | HSI/HSO event path: scripted PIP produces HSO log activity |
| M4 | KOEO self-test progresses / STO pulses on known cal (e.g. A9L) |
| M5 | 8065 banking: multi-bank dump boots |
| M6 | Cycle/timer fidelity validated against hardware trace |

---

## 2. System architecture for the emulator

### 2.1 Logical blocks

```
┌──────────────────────────────────────────────────────────┐
│                     Host / test harness                   │
│  bin loader · scripts (PIP, ADC) · trace · GDB-like UI    │
└───────────────┬────────────────────────────▲─────────────┘
                │ inject edges / ADC          │ events, logs
┌───────────────▼────────────────────────────┴─────────────┐
│  Peripherals                                              │
│  Timer · HSI FIFO · HSO CAM · ADC · WD · LSO · ports      │
└───────────────┬────────────────────────────▲─────────────┘
                │ SFR R/W · IRQs              │
┌───────────────▼────────────────────────────┴─────────────┐
│  Interrupt controller  (mask, pending, priority, vectors) │
└───────────────┬──────────────────────────────────────────┘
                │
┌───────────────▼──────────────────────────────────────────┐
│  CPU core: PC, PSW, RALU, register file, decode/execute   │
└───────────────┬──────────────────────────────────────────┘
                │
┌───────────────▼──────────────────────────────────────────┐
│  Memory: ROM image(s) · ext RAM · KAM · optional banks    │
└──────────────────────────────────────────────────────────┘
```

### 2.2 What not to model in software v1

| Omit | Why |
|------|-----|
| M-Bus electrical timing, slave PC in ROM chips | Functional semantics = flat memory; bus detail only for FPGA/PRU co-sim (S18) |
| Analog front-end (sensor transfer curves) | Host supplies ADC codes |
| Power drivers (injector FETs, ignition) | Log digital HSO/LSO only |
| Full vehicle plant | Optional later; not needed for CPU correctness |
| Exact package pin capacitance / Motorola skew | Document only |

### 2.3 Related prior art

| Effort | Relevance |
|--------|-----------|
| SAD disassembler (S13) | Best community oracle for instruction decode |
| Ghidra-EEC-806x (S15) | SLEIGH model for cross-check |
| EECTuning simulator thread (S17, 2007) | Prior claim of 8061 core; recover if possible |
| BeagleBone PRU M-Bus PROM emu (S18) | Complementary: replace memory hardware, keep real CPU |
| Intel ICE-96 / SBE-96 (S8) | Historical in-circuit tools for MCS-96 — docs on memory maps, not 8061-identical |

**INFERENCE:** No open, complete, production-grade 8061 system emulator is widely published today. Building one is greenfield against RE docs + dumps.

---

## 3. CPU core requirements

### 3.1 Programming model (FACT)

- **16-bit** machine with **register-to-register** RALU — no accumulator bottleneck (S1).
- Data types: bit, byte, word, double-word (S1).
- **Zero register** at `0x0000` enables absolute addressing via relative modes (S9).
- **Stack pointer** at `0x0010` (8061) / `0x0020` (8065) (S9).
- Six addressing modes (S1): direct, immediate, indirect, indexed (+ variants for 2- vs 3-operand ops).

### 3.2 Register file

| CPU | File range | Notes |
|-----|------------|-------|
| 8061 | `0x0012`–`0x00FF` | ~238 bytes GPR after SFRs + SP |
| 8065 | `0x0020`–`0x03FF`, **4 banks** | BANK0–3 opcodes (S1, S9) |

**FACT (S1, S19):** “256 bytes internal RAM” = register file space including SFRs, not a separate SRAM bank of the same size.

**Emulator requirement:** Byte, word (LE), and dword access with alignment rules matching MCS-96 (**UNKNOWN** exact unaligned behavior — **INFERENCE:** follow 8096: words even-aligned).

### 3.3 Program status / flags

Implement at least the classic MCS-96-style flags used by conditional jumps (S1 opcode list):

- C (carry), Z/equal (via condition codes), N/V/VT/ST sticky as applicable  
- Jumps: JE, JNE, JC, JNC, JGT, JGE, JLT, JLE, JGTU, JLEU, JV, JNV, JVT, JNVT, JST, JNST, JB/JNB bit tests  

**UNKNOWN:** Exact PSW bit layout for 8061 vs 8096 — confirm with S3/S4 or ISR push analysis.  
**Status 2026-11-21:** cited from Ford in `../03-instruction-set/tables.md` §3 (PSW bit fields).

### 3.4 Instruction set coverage

**Must implement for dump execution:**

1. Full arithmetic/logic set (2- and 3-operand forms).  
2. Shifts including double-word and NORML.  
3. Loads/stores with all addressing modes.  
4. Short/long jumps and calls, DJNZ, bit jumps.  
5. PUSH/POP word, PUSHP/POPP flags.  
6. RET, **RETI/RETEI (F1)** — **critical**.  
7. EI/DI, CLC/STC, CLRVT.  
8. FE signed prefix for mul/div.  
9. TRAP/INT (`F7`) behavior.  
10. 8065: ROMBANK, BANK0–3.

**Must NOT implement as 8096:**

- `E3` BR — absent on 8061/5 (S1).  
- `FF` RST — is **NOP** on 8061/5 (S1).  

**Opcode map:** [tables.md](tables.md) §6; raw grid in S1 Tables 11–12; local `../10-sources/8061_opcodes.txt`.

### 3.5 Addressing modes (emulator decode)

From S1 opcode map notation:

| Token | Meaning |
|-------|---------|
| `d` | Direct (register file / SFR address in operand) |
| `=` | Immediate |
| `@` | Indirect (register holds address) |
| `()` | Indexed (base reg + offset) |

**INFERENCE:** Memory operands outside `0x00`–`0xFF` go through external memory path (RAM/ROM/KAM). Direct mode on MCS-96 is often only low 256 — **verify** whether 8061 allows direct only in register file (standard MCS-96) .

### 3.6 Cycle accuracy needs

See also [interrupt-and-timer-model.md](interrupt-and-timer-model.md).

| Fidelity tier | Description | When required |
|---------------|-------------|-----------------|
| **T0 Instruction** | Correct results, ignore timing | Unit tests |
| **T1 Timer-coupled** | Each op burns approximate states; timer/HSO track | Boot + self-test |
| **T2 Event-accurate** | HSI/HSO match hardware within 1 timer tick | Fuel/spark validation |
| **T3 Cycle-accurate** | Per-opcode state table + bus waits | Hardware co-sim / race ECUs |

**FACT (S1):** State time = 3 oscillator periods on 8061.  
**FACT (S1):** Example times at 15 MHz: add ~0.8 µs; mul/div ~5.2 µs.  
**UNKNOWN:** Full per-opcode state table for 8061.

**INFERENCE:** Ship T1 with a coarse cost model (e.g. base + mem_access + branch_taken) derived from 8096 tables (S8), then refine with measurement. **Do not claim T3** without traces.

### 3.7 Undefined / illegal opcodes

**INFERENCE:** Treat unused encodings as NOP or hard fault under a debug flag. Capture frequency of illegal fetches from real dumps (should be rare outside data). Never invent new instructions.

---

## 4. Memory system

### 4.1 Address space (8061)

Primary reference: S1 memory map diagram (OCR-uncertain regions marked in [tables.md](tables.md)).

**Hard facts for emulator:**

- `0x0000` zero register  
- `0x0002`–`0x000F` SFRs  
- `0x0010` SP  
- `0x0012`–`0x00FF` registers  
- `0x2000` reset  
- `0x2010`–`0x201F` IRQ vectors  
- External program memory above `0x2000`

**Soft facts (module-dependent):**

- External RAM ~`0x0100`+  
- KAM ~`0x0A00` (512 B in S1 diagram)  
- Console windows `0x0C00`, `0x1000`, `0xC000`, `0xE000`

### 4.2 M-Bus (why it matters / why to abstract)

**Primary protocol + AC (2026-08-03):** Full Appendix A extraction lives in [`../02-processors/8061/technical-notes.md` §5](../02-processors/8061/technical-notes.md) (DI×IT modes, SPC/DAR, post-branch wait, Table A-6 15 MHz numbers). Software emu still abstracts to flat memory unless doing HW co-sim.

**FACT (S9, S1, S11):**

- 11-wire, 8-bit multiplexed memory bus.  
- Memory chips hold **slave program counter** and **data address register**.  
- Branches/resets reload slave PC; sequential instruction stream without re-addressing every byte.  
- Data R/W interrupts instruction stream then resumes without full PC rebroadcast.

**Emulator implications:**

| Approach | Pros | Cons |
|----------|------|------|
| Flat byte array | Simple; enough for almost all dump execution | Cannot validate bus-level tools |
| Cycle-accurate M-Bus FSM | Matches PRU/FPGA PROM emu (S18) | Large effort; **S3 App. A now available** as state-machine + AC reference |

**Recommendation:** Flat memory for CPU emulator. Separate optional **bus co-simulation** module later.

### 4.3 Banking (8065)

**FACT (S1):** Opcodes ROMBANK, BANK0–3.  
**FACT (S9):** Register file banks to `0x03FF`; I/O to `0x001F`; SP at `0x0020`.  
**UNKNOWN:** Exact banking of code vs data windows, reset bank, and whether SFRs are global.  
**Status 2026-11-21:** from Ford: Table 6-6 and the bank rules in `../02-processors/8065/tables.md` §5a-5c (SFRs exist only in register bank 0; reset in bank 8); built in the emulator's 8065 core (`../../emulator/docs/plans/eec-v.md` C4).

See [open-questions.md](open-questions.md) B4 and [rom-load-and-bin-format.md](rom-load-and-bin-format.md).

### 4.4 KAM

**FACT (S1):** Keep Alive Memory, battery-backed (KAPWR); historically 128 B mentioned for early KAM chips; S1 map shows ~512 B window — **generations differ**.  
**Contents:** Continuous codes, adaptive fuel tables, learned values.

**Emulator:** Separate host-persistent store; default empty; optional load/save.

### 4.5 Endianness

**INFERENCE (strong):** Little-endian word layout (MCS-96 convention; SAD community practice). Vectors stored low-byte first.

---

## 5. Peripherals: stub vs full model

Detail in [interrupt-and-timer-model.md](interrupt-and-timer-model.md) and [tables.md](tables.md) priority matrix.

### 5.1 Must fully model (P0)

1. **Register file + zero reg + SP**  
2. **Interrupt controller** (8 sources 8061)  
3. **Master I/O timer**  
4. **HSI FIFO** (at least PIP path)  
5. **HSO CAM** (at least log matches)  
6. **Watchdog** (or reliable disable)  
7. **RETI path**

### 5.2 Should model well (P1)

1. **ADC** with host-fed channels  
2. **LSO / bidirectional ports** (idle air, relays, etc.)  
3. **I/O status / overflow flags**  
4. **External interrupt**  

### 5.3 Stub acceptable (P2)

1. On-chip **serial / port expander** (S9: custom serial, not full UART)  
2. DCL / OBD-style streaming (unless testing diagnostics)  
3. Engineering **calibration console** windows  
4. DUCE / DARC companion chips on some 8065 systems (community mentions) — model only if dump pokes their addresses  

### 5.4 Actuator/sensor semantic mapping (for host scripts)

| Vehicle signal | Typical path into CPU | Emulator host action |
|----------------|----------------------|----------------------|
| PIP (crank/ign ref) | HSI | Edge generator vs RPM |
| SPOUT | HSO / dedicated out | Log pulse timing |
| Injectors | HSO | Log PW |
| TPS, ECT, ACT, MAF, O2 | ADC | Table or constant |
| VSS | HSI or other | Edges or stub |
| BOO, NDS, etc. | Ports | GPIO bits |
| Fuel pump, fans | LSO / ports | Log level |

---

## 6. Boot and reset

### 6.1 Hardware reset sequence (emulated)

**FACT (S1):** At reset, `PC = 0x2000`.

**INFERENCE — software reset duties:**

1. Clear or set default SFRs (**UNKNOWN** exact POR values — use 0 + documented exceptions).  
2. Clear pending interrupts; masks off until code enables.  
3. Empty HSI FIFO and HSO CAM.  
4. Timer = 0.  
5. Register file indeterminate or 0 (choose 0 for determinism).  
6. SP uninitialized until code loads it — **do not** invent SP.  
7. 8065: code/data bank IDs to documented defaults (**UNKNOWN** — use 0).  
8. Begin fetch/execute at `0x2000`.

### 6.2 Watchdog-induced reset

Same as hardware reset when WD overflows (S1). Count WD events in telemetry.

### 6.3 Soft entry points

Some tools jump to known addresses (console, flash programming bank). Emulator should allow `PC` override and `run_from(addr)` for harness tests without full reset.

### 6.4 Boot blockers commonly seen (INFERENCE from embedded practice + S1)

| Symptom | Likely cause |
|---------|--------------|
| Immediate WD reset | WD not kicked; fix WD model or disable |
| Tight spin reading status | HSI/ADC never ready — inject events |
| Checksum fail path | Image load base wrong or truncated bin |
| Wild PC | Stack/IRQ push wrong; bank wrong |

---

## 7. ROM load format

See dedicated [rom-load-and-bin-format.md](rom-load-and-bin-format.md).

**Summary requirements:**

- Accept raw headerless bins.  
- Default map starting at `0x2000` for size ≤ 56–64 KB images.  
- Support full 64 KB images.  
- Multi-bank: external load map, not guessed.  
- Validate vectors + SAD disassembly before long runs.  
- KAM separate from ROM.

---

## 8. Genuine dump structure (strategy / calibration)

### 8.1 Conceptual layout

```
[ vectors & reset glue ]
[ strategy code — shared algorithms ]
[ calibration scalars ]
[ calibration tables / transfer functions ]
[ unused / checksum / ID strings ]
```

Exact split is **strategy-family-specific** (GUFB, A9L, etc.). Emulator ignores labels; RE tools do not.

### 8.2 What ROMs assume exists

From S1 software discussion and general EEC-IV knowledge:

- Working register conventions (strategy-specific).  
- Periodic background loop + interrupt-driven spark/fuel.  
- Self-test modes via STI input and STO output.  
- Closed-loop fuel using HEGO and adaptive KAM.  
- LOS when critical sensors fail.

### 8.3 Recommended first test ROM

**A9L** (1989–93 Mustang 5.0 MAF 5-speed) — S1 focuses empirical data on A9L; richest public RE.  
Store under `../09-calibrations/` when available; see that tree for manifests.

---

## 9. Debugging hooks (emulator features)

### 9.1 Minimum debugger

| Feature | Purpose |
|---------|---------|
| Breakpoints on PC | Strategy step-through |
| Break on SFR write | Catch HSO/timer setup |
| Register file dump | Compare to ICE mental model |
| Memory R/W watchpoints | Catch stack smash / wrong bank |
| Instruction trace (ring buffer) | Post-mortem |
| IRQ log (entry/exit, source) | Priority bugs |
| HSO event log | Golden fuel/spark |
| HSI inject console | Drive PIP |
| State/time counters | Fidelity metrics |
| Snapshot/restore | Test cases |

### 9.2 Trace format (proposal)

```
# t_state pc op disasm | irq? | timer | notes
000001234 0x2345 AD2W R20,R22 |      | 0x1002 |
000001240 0x2348 RETI         | exit | 0x1003 | HSO1
```

Optional binary CBOR/protobuf later; start with text for diffability.

### 9.3 Integration with existing RE tools

- Export traces annotated with SAD symbols if `_dir`/map available.  
- Allow “run until PC in set” for known self-test routines.  
- Do not require Ghidra at runtime.

### 9.4 Host assertion API

```
assert_hso_pulse(channel, min_pw, max_pw, within_timer_range)
assert_irq_count(source, min, max)
assert_pc_reached(addr, timeout_states)
```

---

## 10. Test strategy

### 10.1 Pyramid

```
        /  hardware golden  \     rare, high value
       /  strategy scenarios \    PIP RPM sweeps, KOEO
      /   peripheral unit     \   FIFO, CAM, ADC, WD
     /    instruction unit     \  every opcode × mode
    /___________________________\
```

### 10.2 Instruction unit tests

- Build from opcode map: for each op, set register file, execute, check result + flags.  
- Cross-check against independent decoder (SAD/Ghidra).  
- Special cases: FE prefix, bit jumps, NORML, DIV by zero (**UNKNOWN** 8061 behavior — test and document).

### 10.3 Peripheral unit tests

See [interrupt-and-timer-model.md](interrupt-and-timer-model.md) §10.

### 10.4 Strategy-level tests

| Test | Method | Pass |
|------|--------|------|
| Vector integrity | Static | Vectors point into ROM |
| Boot N states | Run 1e6–1e8 states | No illegal op storm; PC stays mapped |
| WD service | Trace writes to 0x05 | Periodic kicks or disabled WD |
| PIP @ fixed RPM | Inject edges | HSO log non-empty after init |
| KOEO | Drive STI pattern | STO activity / code stream (needs diag model) |
| Checksum | Let ROM compute | Matches expected or documented fail path |

### 10.5 Golden traces

**FACT:** No public golden M-Bus/timer traces found this research pass.  
**Prior art:** S17 claimed simulation; recover.  

**Plan:**

1. Capture J3 bus + key I/O on a real A9L with logic analyzer during KOEO.  
2. Record `(time, event)` for PIP and SPOUT on running engine or stimulator.  
3. Store under `../10-sources/traces/` (future) with module ID and XTAL.  
4. Emulator replays HSI and compares HSO within tolerance (e.g. ±1–2 timer ticks).

### 10.6 Differential testing

If historical simulator binary recovered: run same bin, compare register snapshots at barriers.  
If only hardware: snapshot KAM and selected ext RAM via J3 tools between steps (coarse).

### 10.7 Fuzzing

- Randomize ADC and edge timing; assert no emulator crash.  
- Mutate ROM bytes in cal region only; ensure strategy still boots (optional).  
- Avoid fuzzing as primary correctness proof.

---

## 11. Accuracy vs performance

| Concern | Guidance |
|---------|----------|
| Desktop speed | T1 model should run multi-real-time on modern CPUs easily |
| Interpreter vs dynarec | Interpreter first; JIT only if needed for multi-ECU farm |
| Timer advance | Batch timer ticks after each instruction’s state budget |
| HSO CAM | Soft scan of 12 entries each tick is fine |
| Logging | Ring buffer; disable heavy traces in bulk tests |

---

## 12. Implementation phases (spec only)

### Phase A — Skeleton

- Memory image + loaders  
- Register file, PC, SP, PSW  
- Decode table from S1/SAD  
- Execute ALU/branch subset  
- Unit tests  

### Phase B — Control flow of real ROMs

- Full ISA including RETI  
- Interrupt controller stub  
- Timer + WD  
- Run A9L from reset with IRQs masked logging  

### Phase C — Event I/O

- HSI/HSO models  
- ADC stub  
- Host PIP script  
- HSO golden log  

### Phase D — Diagnostics & cal

- STI/STO behavior  
- KAM persistence  
- Checksum paths  

### Phase E — 8065

- Banking opcodes  
- Expanded SFRs/IRQs  
- Multi-bank bins  

### Phase F — Hardening

- Hardware traces  
- Timing table refinement  
- Optional M-Bus co-sim  

---

## 13. Relationship to hardware PROM replacement

S18 describes using BeagleBone PRUs to **emulate ROM on the M-Bus**, leaving the real 8061 as CPU and moving “strategy” to a host. That architecture is complementary:

| | Software CPU emu (this doc) | M-Bus memory emu (S18) |
|--|----------------------------|-------------------------|
| Runs dumps without ECU silicon | Yes | No (needs real CPU) |
| Validates ISA RE | Yes | Indirect |
| Real I/O timing to engine | Needs plant model | Uses real drivers |
| Safety for dyno | Simulated only | Live vehicle risk |

Long-term research corpus may want **both**.

---

## 14. Cross-links into corpus

| Need | Go to |
|------|-------|
| Core silicon facts | `../02-processors/8061/`, `../02-processors/8065/` |
| Opcode deep dive | `../03-instruction-set/` |
| Address maps per module | `../04-memory-map/` |
| Pin/I/O electrical | `../05-hardware-io/` |
| KOEO/KOER protocols | `../06-diagnostics/` |
| SAD, Moates, community | `../07-tools-and-community/` |
| A9L and bins | `../09-calibrations/` |
| PDFs | `../10-sources/` |

---

## 15. Risk register

| Risk | Severity | Mitigation |
|------|----------|------------|
| Wrong HSO command decode | High | Block on S3/S1 full extract; RE setup code |
| 8065 IRQ map | **Resolved** (Table 6-20 in `8065/tables.md`) | Implement 40-vector encoder |
| Memory map per-module drift | Medium | Per-cal load maps |
| Cycle table wrong | Medium | Timer-accurate first |
| No golden traces | Medium | Build capture rig; KOEO soft golden |
| Legal/bin copyright | Process | Research use; no redistribute dumps in public docs |
| Scope creep (full plant) | Process | Enforce milestones M0–M4 |

---

## 16. Summary recommendations

1. **Treat 8061 as the first target**; 8065 only after banking/IRQ docs solidify.  
2. **Model the event system (timer/HSI/HSO/IRQ) as carefully as the ALU** — dumps are I/O engines.  
3. **Abstract M-Bus** unless co-simulating hardware.  
4. **Use SAD + A9L** as decode and strategy oracles.  
5. **Obtain complete Ford Custom IC + Software Manual PDFs** — largest remaining primary gap.  
6. **Define success as timer-event fidelity + self-test progress**, not x86-style cycle-perfect CPU.  
7. **Track every UNKNOWN** in [open-questions.md](open-questions.md); do not invent datasheet numbers.

---

## Appendix A — Glossary (emulator-focused)

| Term | Meaning |
|------|---------|
| HSI | High-Speed Input capture unit |
| HSO | High-Speed Output compare/CAM unit |
| KAM | Keep Alive Memory (battery-backed) |
| KAPWR | Keep-alive power rail |
| KOEO / KOER | Key On Engine Off / Running self-tests |
| LOS | Limited Operation Strategy (limp) |
| M-Bus | Ford multiplexed memory bus with slave PC |
| PAT | (if used in strategy docs) pattern / pulse — confirm in strategy lit |
| PIP | Profile Ignition Pickup |
| PSW | Program status word / flags |
| RALU | Register arithmetic logic unit |
| SFR | Special function register |
| SPOUT | Spark output to TFI/EDIS |
| STI / STO | Self-test input / output |
| Strategy / Calibration | Code vs data portions of the tune |
| TFI / EDIS | Ignition modules outside CPU |

---

## Appendix B — Research method notes (this pass)

- Web searches: 15+ query variants (8061/8065, M-Bus, banking, HSI/HSO, emulator, SAD, SAE 820900, instruction timing).  
- Primary PDFs read: eectch98, eectec10 (local copies under `../10-sources/`).  
- Wikipedia 8061/MCS-96/Ford EEC fetched for orientation.  
- GitHub: SAD, OpenEEC Useful-Docs, Ghidra-806x.  
- BeagleBoard PRU thread for hardware-adjacent design.  
- EECTuning deep threads: partial (search snippets; full page fetch often blocked).  
- **Not obtained this pass:** complete Custom IC Architecture text, SAE 820900 body, hardware golden traces, archived 2007 simulator.
