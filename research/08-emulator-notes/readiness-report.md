# Emulator Readiness Report

**Last updated:** 2026-11-21  
**Scope:** Honest assessment of whether the research corpus supports starting an **8061/8065** software emulator that can eventually run **genuine** Ford EEC dumps.  
**Not in scope:** Shipping code, cycle-perfect M-Bus electrical models, full vehicle plant.

Related: [technical-notes.md](./technical-notes.md), [open-questions.md](./open-questions.md), [rom-load-and-bin-format.md](./rom-load-and-bin-format.md), [interrupt-and-timer-model.md](./interrupt-and-timer-model.md).

---

> **Update 2026-11-18:** Implementation started in [`../../emulator`](../../emulator) (Rust).
> - M0–M4 are done. M6 smoke passes on 112/113 public EEC-IV images.
> - M5 (HSI/HSO first model) and M7 (KOEO) are done for A9L: its self-test runs end to end and the STO codes decode (11 / 10 / 11 on a clean bench). Spec: [`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md).
> - Findings that correct this corpus: [implementation-findings.md](./implementation-findings.md). Notably, the 8061 does **not** clear PSW.I on vectoring.
>
> **Update 2026-11-21:** current milestone status is the table in [`../../emulator/README.md`](../../emulator/README.md).
> - A9L also runs with an engine simulator: KOER passes, closed loop holds λ 1.00, TFI and EDIS-4/6/8 ignition.
> - DCL/CART on the 8061 (off by default); every rate and KOER traced ([`../06-diagnostics/dcl-research/resolved/`](../06-diagnostics/dcl-research/resolved/README.md)).
> - Every A9L calibration lookup is defined in the GUFB ledger (137 of 139 census rows; the other two are RAM): [`../05-hardware-io/a9l-definition/`](../05-hardware-io/a9l-definition/README.md).
> - M8 (8065): V1 built ([`../../emulator/docs/plans/eec-v.md`](../../emulator/docs/plans/eec-v.md)): the 39 EEC-V images load and pass their code checksum; no 8065 interrupts yet (V2 planned).
> - Timing gaps between the emulator and the documents: [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §9.2 (D1-D19).

## Executive summary

**CPU-core work can start now.** Opcode map, addressing modes, PSW/zero-register/SP layout, reset PC (`0x2000`), classic 8-vector IRQ table, RETI/RETEI distinctions, FE signed prefix, and “do not implement 8096 BR/FF-as-RST” deltas are documented well enough for an instruction-accurate 8061 interpreter (milestones **M0–M1**).

**Running genuine dumps end-to-end is not yet unblocked.** Priority BOA calibrations (**1GAA / 1GAB / BABY**) have **no binaries** in `09-calibrations/roms/`. Peripheral depth (HSO command path, watchdog period, module-specific memory maps), full cycle tables, and golden traces remain incomplete. Use **timer-coupled instruction accuracy (T1)** rather than claiming T3 cycle accuracy. Public reference images are now in `09-calibrations/roms/public/`. They include a checksum-verified A9L (`dantob/0A9L/A9L.BIN`, sha256 `befde83d…`), ANTI (Escort RS Cosworth) and 100+ others. CPU conformance programs with real-hardware logs are in `09-calibrations/roms/test-programs/sfr-0x100/` (added 2026-11-18). Use these for early ROM bring-up; do not invent dump checksums.

---

## 1. What is known well enough to start a CPU core

| Area | Readiness | Primary corpus refs |
|------|-----------|---------------------|
| Register-to-register 16-bit model, zero reg @ `0` | **Ready** | `03-instruction-set/`, `02-processors/8061/` |
| Six addressing modes + encodings | **Ready** | `03-instruction-set/addressing-modes.md` |
| Opcode map (Ford 1991 + Cloud + OPDOC) | **Ready** | `03-instruction-set/tables.md`, `10-sources/8061_opcodes.txt`, pocket scans |
| ALU ops, shifts, mul/div + `FE` signed prefix | **Ready** (edge cases open) | `03-instruction-set/technical-notes.md` |
| PSW flags and conditional jumps | **Ready** (bit layout cited from Ford) | `03-instruction-set/` |
| SP @ `0x0010` (8061) / dual SP 8065 | **Ready** | `02-processors/*`, ISA notes |
| Reset PC = `0x2000` | **Ready** | Throughout |
| 8061 IRQ vectors `0x2010–0x201F` (8) | **Ready** | `03-instruction-set/interrupt-vector.md`, `02-processors/8061/interrupt-vector.md` |
| RETI (8061) vs RETEI (8065) | **Ready enough for first model** | interrupt-vector notes; validate against ROMs |
| `FF` = NOP, no `E3` BR | **Ready** | Conflicts log CF-FF; 8096 delta |
| Bank ops are **8065-only** | **Ready** | CF-BANK; `8065/emulator-deltas.md` |
| SAD as decode cross-check | **Ready** | `10-sources/SAD_Core.cpp`, `07-tools-and-community/disassembly-toolchain.md` |
| State time = XTAL÷3; timer tick = 12 states (2.4 µs @ 15 MHz) | **Ready** | CONFLICTS CF-TIMER; 8061 technical notes |
| Flat-memory abstraction (ignore M-Bus electrical) for v1 | **Ready / recommended** | `08-emulator-notes/technical-notes.md` §4.2; App. A extracted for optional co-sim |
| Little-endian words | **Strong inference** | SAD practice; verify on first real vector table |

**Verdict:** Implement **M0 fetch/decode** and **M1 ALU + register file + basic control flow** without waiting for more PDFs.

---

## 2. What is missing for running genuine dumps

### 2.1 Hard blockers for *this* corpus’s priority targets

| Missing item | Impact |
|--------------|--------|
| **No 1GAA / 1GAB / BABY binaries** under `09-calibrations/roms/` | Cannot validate GTAS\* load, checksum, EDIS-6 Cosworth paths against priority catches |
| **No sha256 / size of stock images** | Manifest empty by design — do not invent integrity data |
| **No public golden instruction traces** | Regression depends on unit tests + later hardware capture |

### 2.2 Soft blockers / high fidelity risk (can ship stubs)

| Item | Status | Interim approach |
|------|--------|------------------|
| Full per-opcode state table | Partial (pocket guide) | T1 coarse costs; refine later |
| Watchdog exact period / kick pattern | Partial (`write 0x05`) | Configurable period; disable in unit tests |
| IRQ push order / latency in states | Partial docs | Document assumptions; RE ISR prologues when dump available |
| HSO command bit encoding + CAM behavior | Partial / transcribed in places | Log CAM matches; expand with ROM RE |
| HSI FIFO depth / edge modes | FIFO 11 + holding register = 12 events (FACT, HWREF 5-3.7.5); 8061 edge: either direction, CONFLICT C27 ([`io-timing.md`](../05-hardware-io/io-timing.md) §2.3, §4.1) | Scripted PIP edges |
| ADC conversion time | Conflicting secondary numbers | Fixed delay + host-fed channels |
| Module-dependent KAM/RAM windows | A9L-centric maps dominant | Parameterize per profile (see CF-KAM) |
| 8065 ROMBANK + multi-bank image maps | Spec transcribed; unvalidated on multi-bank BIN | After 8061 solid |
| SFR power-on defaults | Incomplete | Zero + known exceptions; observe boot code |
| Companion chips (DUCE/CART/EBC) | Partial | Stub MMIO until dump pokes them |
| Full Software Manual / Arch. Manual mining | Large PDFs present; not fully extracted | Continue chapter extraction as needed |

### 2.3 Explicit non-goals for early milestones

- Cycle-perfect M-Bus slave PC / electrical AC
- Full thermodynamic engine plant
- OBD-II certification
- Motorola “slip spec” timing variants

---

## 3. Suggested implementation milestones

Aligned with [technical-notes.md](./technical-notes.md) §1.3 and expanded for clarity.

| ID | Name | Pass condition | Docs to lean on |
|----|------|----------------|-----------------|
| **M0** | Fetch / decode | Byte stream → instruction records for all addressing modes; unit tests vs SAD/opcode grid; illegal opcodes logged | `03-instruction-set/`, `SAD_Core.cpp` |
| **M1** | ALU + RALU + flags | Pure register-file programs (no peripheral wait) produce correct results and PSW; zero reg hardwired | `03-instruction-set/tables.md` |
| **M2** | Reset + control flow + stack | Reset @ `0x2000`; CALL/RET/PUSH/POP; PC walks through synthetic ROM | `02-processors/8061/` |
| **M3** | Interrupts | Mask/pending/priority; vector fetch; **RETI**; software INT/TRAP; nested policy documented | `interrupt-vector.md`, `interrupt-and-timer-model.md` |
| **M4** | Timers + watchdog | Master I/O timer advances with instruction state budget; WD kick @ `0x05` or disable switch | CF-TIMER, 8061 timer notes |
| **M5** | HSI / HSO stubs | Scripted PIP edges enter HSI FIFO; HSO CAM logs scheduled edges (injectors/SPOUT) | `05-hardware-io/`, interrupt-and-timer-model |
| **M6** | Load genuine dump | Headerless bin mapped (default base `0x2000`); vectors readable; run until first peripheral stall | `rom-load-and-bin-format.md`, `09-calibrations/rom-format.md` |
| **M7** | Self-test path | With known cal (e.g. A9L when available): KOEO progresses / STO activity under STI stimulus | `06-diagnostics/` |
| **M8** | 8065 banking | Multi-bank image, BANK*/ROMBANK, 40 vectors, RETEI, dual stack | `8065/emulator-deltas.md`, tables §5a–5c |
| **M9** | Trace validation | Compare against hardware J3/logic capture or recovered golden logs | open-questions B13 |

**Recommended order:** M0 → M1 → M2 → M3 → M4 → M6 (synthetic then real image) → M5 → M7 → M8 → M9.  
**Do not** block M0–M4 on missing BOA dumps or full cycle tables.

---

## 4. Test plan ideas (using dumps present — and substitutes)

### 4.1 What is actually present today

| Asset | Location | Use |
|-------|----------|-----|
| ROM binaries for 1GAA/1GAB/BABY | **None** | Acquisition only (physical J3 — see `11-j3-interface/`) |
| Public EEC-IV reference ROMs | **113 images** (80 with verified zero-sum checksum) + SFR+0x100 CPU test programs | `09-calibrations/roms/public/README.md` |
| Golden J3 bus traces | **2 short captures** (SD20 EEC-IV, VFA2 EEC-V; ROMs not public) | `11-j3-interface/captures/` |
| GUFB strategy text | `10-sources/pdfs/GUFB-strategy-book.txt` | Naming / adaptive narrative, not executable |
| GUFB XDF | `10-sources/GUFB.xdf` | Names and scales for A9L-class images (A9L is in `roms/public/`; the GUFB ledger follows the code where they disagree) |
| Opcode grid | `10-sources/8061_opcodes.txt` | Decode golden |
| SAD sources | `SAD_Core.cpp` / `.h` | Cross-check decoder |
| Pocket guide page images | `10-sources/EEC-IV_hbook/` | Human-verified encodings |
| Architecture / Software manuals | `10-sources/8065/*.pdf` | Banking, HSI/HSO depth, M-Bus |

### 4.2 Tests that do **not** need a vehicle dump

1. **Opcode decode matrix** — For each opcode in Ford map, assert length + mode against SAD or hand table.  
2. **ALU / flag vectors** — Hand-written machine code snippets in a test harness ROM (not a Ford image).  
3. **Zero register** — Reads always 0; writes ignored.  
4. **Addressing mode battery** — Direct / imm / indirect / auto-inc / short & long indexed.  
5. **FE prefix** — Signed mul/div sequences; on 8065, ALT stack vs SIGND disambiguation tests.  
6. **Synthetic IRQ** — Force pending bit; check vector address and RETI restore.  
7. **Timer math** — After N states, timer count == floor(N/12) (8061 model).  
8. **Load map smoke** — Synthetic 64 KiB image with known words at `0x2000` and `0x2010`.

### 4.3 Tests that need a genuine (or community) dump

1. **Vector table sanity** — LE word at each IRQ slot is even and lands in ROM.  
2. **Reset run-until-stall** — PC progresses; SP initialized by code; WD either kicked or disabled.  
3. **SAD agreement** — First N instructions from `0x2000` match SAD disassembly listing.  
4. **Checksum / self-test entry** — Strategy-specific; use A9L literature if testing GUFB-class.  
5. **KOEO** — Assert STI input → STO pulse train class behavior (timing tolerances documented).  
6. **PIP → HSO log** — Scripted RPM; expect non-empty HSO activity after init (strategy-dependent).  
7. **When 1GAA lands** — Record sha256 in MANIFEST; verify catch/VID strings; GTAS4 entry; refuse ANTI/GHAJ0 confusion.

### 4.4 Acquisition note for priority dumps

See [`../09-calibrations/roms/MANIFEST.md`](../09-calibrations/roms/MANIFEST.md): public URLs not found; private TwEECer 1GAA dumps historically existed; path is a J3 dump from an EMA-100 owner, or a J3 read of an EMA-100 if one is obtained (none is held). Until then, emulator development is **ISA-first**, dump-bring-up **opportunistic**.

---

## 5. Risk register (short)

| Risk | Likelihood | Mitigation |
|------|------------|------------|
| Implementing 8096 quirks on 8061 | High if using Intel books alone | Always apply 806x delta doc; `FF`=NOP |
| Wrong KAM size bricks adaptive tests | Medium | Parameterize; CF-KAM resolution |
| Over-claiming cycle accuracy | Medium | Ship T1; label T3 experimental |
| Waiting on BOA bins forever | High | Parallel A9L practice + synthetic ROMs |
| Undermined 8065 bank rules | Medium until BIN test | Table 6-6 implemented + multi-bank golden |

---

## 6. Recommendation

| Question | Answer |
|----------|--------|
| Start CPU core now? | **Yes** (M0–M3) |
| Claim “runs genuine dumps”? | **Not yet** — no priority bins in-repo; peripherals incomplete |
| Block on more manuals? | **No** for M0–M3; yes for deep HSO/8065 polish |
| Next research priority | Run SFR+0x100 tests vs logged hardware results; boot A9L; obtain BOA dump via J3 Bridge; finish HSO command tables; WD period; optional golden J3 trace |

**One-line readiness:** Instruction-accurate 8061 core is research-ready; dump-level system emulation is design-ready but dump- and peripheral-blocked.
