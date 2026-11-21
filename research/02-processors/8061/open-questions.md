# Open questions — Intel 8061

Items to resolve for an instruction-accurate / eventually cycle-accurate emulator.  
Labels: **UNKNOWN**, **CONFLICT**, **VERIFY**.

---

## 1. M-Bus electrical protocol (CRITICAL for hardware ROM attach)

**Status (2026-08-03): MOSTLY RESOLVED from primary source** — Ford Architecture Manual **Appendix A (MBus Operations)** fully extracted into [technical-notes.md §5](technical-notes.md#5-m-bus-external-memory-interface) and [tables.md §17](tables.md#17-mbus-modes-and-electrical-timing-architecture-manual-appendix-a).

**Resolved (FACT):**

- Mode matrix DI×IT: Load DAR / Write data (0,0); Read data (1,0); Load SPC (0,1); Read program (1,1).
- Address order always **low then high**; two STB↓; program vs data address paths.
- Sequential instruction burst via SPC++; data interleaves via DAR without losing SPC.
- STB = de facto clock; sample primarily on STB↓; alternate sample edges on DI/IT for word high-byte.
- Word A0 toggle on STB during data R/W; DAR must be reloaded per word address.
- Post-branch one machine-state wait without STB (internal wait, not READY pin).
- PAUSE/RESET drive modes; ROM dump via MRESET+TSTB; /EPROMDIS tri-state.
- AC tables A-5…A-8 (12/15/18/20 MHz) with parameter definitions A-9.

**Still UNKNOWN / VERIFY:**

- Live **logic-analyzer capture** on J3 during reset + branch + data R/W to validate against App. A (module loading, real rise times).
- Per-module J3 bank-select (BS0/BS3) wiring vs 8065 memory-expansion sequences (Appendix E in manual — noted as “will contain”; may be incomplete in this scan).
- Whether any production module asserts a non-standard wait/ready path (pocket-guide EBC delays are software NOP, not a bus READY).
- Motorola/Toshiba second-source AC delta at 15/18 MHz (community rumor only).

**Next**: Scope J3 on live EEC (reset, SJMP/SCALL, LDW/STW external); optionally re-OCR Appendix E if present for banked 8065 MBus.

---

## 2. Wait states / external memory wait model

**Partially resolved (2026-08-03):** Architecture Manual describes MBus as **asynchronous** with **no continuous external clock** and **no READY/wait pin** analogous to 8096. The documented “wait” is an **internal one-state gap without STB** after the first opcode of a post-branch stream (pipeline prep for memory devices). Pocket-guide EBC access delays remain **software NOP** requirements, not a general bus wait-state machine.

**Still UNKNOWN:** Whether any companion (DUCE/EBC) can stretch cycles other than by missing the access window (fault) — no programmable wait count found in App. A.

---

## 3. Instruction pipeline / prefetch queue

**UNKNOWN for 8061** — 80C196 docs describe a 4-byte queue and slave PC reload costing ~4 states on taken branches. Ford instruction tables give **total state times including branch taken/not-taken**, but micro-architectural breakdown for 8061 is not yet extracted.

**Emulator impact**: Functional instruction-accurate model can use Ford ST columns; cycle-accurate bus-visible model needs queue behavior.

---

## 4. HSI FIFO depth and HSO CAM depth

| Source | HSI FIFO | HSO CAM |
|--------|----------|---------|
| **Architecture Manual §5-3.7 / §5-3.8** | **11 × 24-bit** FIFO stack | **12 × 24-bit** CAM stack + 24-bit hold |
| eectch98 / Wikipedia | 11-deep FIFO | 12-slot CAM |
| Ford pocket guide A4/A5 | Hold + FIFO stack (no depth on A4) | Command/time format; 8065 expanded elsewhere |

**RESOLVED (2026-08-03 HSO pass):** Treat **11 / 12** as **FACT** from Architecture Manual, not community-only. Emulator may still expose depths as constants for 8065 (30-slot) variants.

---

## 5. HSI capture rules

**PARTIAL** — Pocket guide A4 + Architecture HSI chapter:

- Transition mask `000C`: bit=1 enables channel.
- Sample register `000B` = live pin levels.
- Hold path: read **time** (`000E`/`000F`) **then** data (`000D`).
- Data-available interrupt when data falls into holding register from FIFO.

**UNKNOWN**:

- Exact edge polarity programmability on 8061 (8065 has explicit Edge/Mode register `001A`; 8061 map has only mask).
- What happens on simultaneous multi-channel edges (one FIFO entry with all 8 pins’ states — Wikipedia says yes).
- FIFO full / hold-register overwrite policy.

**Update 2026-11-21:** settled: 11 FIFO entries plus the holding register = 12 events, further loads ignored (FACT, HWREF 5-3.7.5; [`../../05-hardware-io/io-timing.md`](../../05-hardware-io/io-timing.md) §2.3). The 8061 captures any transition on an enabled pin (no edge register); whether HSI0/HSI1 interrupt on one edge or both is CONFLICT C27; two edges less than 16 states apart are still open (io-timing §12.1).

---

## 6. HSO command encoding + CAM match (mostly RESOLVED 2026-08-03)

**RESOLVED from Architecture §5-3.8** — see [tables.md §7](tables.md) and [technical-notes.md §6.4](technical-notes.md):

- Bit fields: channel nibble, S (level), T (Int #1), b7–b6 not stored.
- Channels `0`–`9` pins; `A`–`E` unassigned / Int #1 path; `F` = Int #2.
- No 8096-style A/D-start or Timer2-reset command codes on **8061**.
- Write order time→cmd; full-buffer overwrite; bit 0 buffer/stack full semantics + design-level D caveat.
- Carousel: 1 slot/state, 12-state resolution; pin batch after full scan; IRQ uncancellable; program time-tag one tick early.

**Still open / edge cases:**

- Exact silicon behavior of channels `0xA`–`0xE` when **T=0** (prose vs Fig 5-14 vs interrupt table wording slightly disagree).
- Whether multiple **matched** pin commands for the **same** channel in one scan leave last-decoded or undefined level.
- Pre–level-E field population fraction still using “buffer-only” status bit 0.
- Per-strategy HSO channel → injector/SPOUT pin map (not silicon — strategy/hardware).

---

## 7. A/D converter details

**FACT** (Ford):

- 10-bit successive approximation; 13 channels on full 68-pin (A0–A12); 40-pin only A7–A12.
- Conversion time = **176 machine states**.
- Write channel to `0004`; result in `0004`/`0005` (lo/hi) with channel echoed; full scale `0x3FF` at AVCC.
- EOC interrupt bit 2 / vector `0x2014`.

**UNKNOWN**:

- Sample-and-hold? Wikipedia calls 8061 ADC **non-sampling** vs later MCS-96 sampling ADCs — **VERIFY**.
- Exact start-conversion write protocol and busy bit (I/O Status bit 3 = A/D complete).
- Behavior if command written mid-conversion.

---

## 8. Watchdog

**FACT** (Ford A2–A3):

- Write to `0005` services watchdog.
- Interval ~46,080 machine states (min/max tabulated per crystal).
- Overflow reinitializes system (reset path).
- Reset value of timer `0000` (restarted).

**UNKNOWN**: Exact reset type (full external-reset equivalent vs partial); which SFRs re-initialize on watchdog vs /RESET.

**Update 2026-11-21:** the watchdog drives RESET low for 2 states, so it takes the external reset path (FACT, HWREF PDF 62, 100); period 46,080-49,152 states; whether a read of 0x05 services it is CONFLICT C26, and the reset-sequence length is CONFLICT C22 ([`../../05-hardware-io/io-timing.md`](../../05-hardware-io/io-timing.md) §2.8).

---

## 9. Interrupt entry/exit micro-sequence — **MOSTLY RESOLVED (2026-08-03)**

**FACT** (Software Manual + Architecture §5-3.11 + pocket C9–C10):

- Vectors at even addresses `2010`–`201E` (little-endian word pointers).
- **Auto stack frame = PC only** (`SP-=2; Stack←PC`). **PSW not auto-pushed.**
- Microcode path substitutes **F7**; program F7 = NOP.
- Entry also: save/set I/O Status b4 (in-ISR), save/set b5 (priority); clear PSW.I on vectoring; clear pending when vector taken.
- Entry cost **21/23** states (int/ext stack).
- `RETI` (`F1`): pop PC; I/O Status b4←0, b5←previous; **does not set I**; 12/16 states; no pending recheck.
- Software: `PUSHP` first in ISR; epilogue `DI` / `POPP` / `RETI`.
- Two-level priority: High (bits 7–5) can preempt Low (bits 4–0); same-level waits until current ISR ends + one base instruction.

**Residual VERIFY:**

- A9L/GUFB ISR disassembly: confirm `PUSHP`/`DI`/`POPP`/`RETI` and any `EI` placement after epilogue.
- Architecture Table 5-3 “RETI sets I” is **wrong** for 8061 — prefer pocket C9 / Software Manual.

---

## 10. Opcode conflicts between Cloud and Ford

| Claim (Cloud eectch98) | Ford pocket guide | Resolution |
|------------------------|-------------------|------------|
| `MULU`/`DIVU` “not in 8061” | `ML*`/`DIV*` exist as **unsigned** base; signed via `SIGND`/`S` prefix (`FE`) | **Prefer Ford** — Cloud confused naming |
| Bank opcodes on 8061 | `BANK0`–`BANK3`, `ROMBANK` shaded 8065-only | Agree |
| `BR` (E3) not in 8061 | Unassigned on map; 8096 has indirect BR | Agree |
| `FF` = NOP on 8061 (RST on 8096) | `FF` = NOP | Agree |
| `F1` = RETI | `F1` = RETI (8061) / RETEI (8065) | Agree |

---

## 11. Register file size wording

| Source | Statement |
|--------|-----------|
| Marketing / eectch98 | “256 bytes of RAM” |
| Wikipedia | 240-byte file `0010`–`00FF` |
| Ford A3 / H2 | Zero `0000`–`0001` + SFRs + SP `0010`–`0011` + general **`0012`–`00FF` (238)** |

**Resolution for emulator**: Implement full `0000`–`00FF` on-chip space with SFR side effects; treat zero register as hardwired 0; SP at `0010`; general RAM `0012`–`00FF`.

---

## 12. Serial I/O on 8061 die

**UNKNOWN / PARTIAL** — Wikipedia: custom serial port “port expander, not general-purpose UART.”  
Pocket guide places full UART/CART on **companion** chips (81C62 etc.), not in the 8061 A-page SFR map.

**INFERENCE**: Classic 8061 EECs use external CART/RAM-I/O for async serial; do not assume 8096-style on-chip UART SFRs.

**Update 2026-11-21:** the CART is on the 81C62 and 81C65, with its own 4.9152 MHz crystal (FACT, HWREF ch. 16; [`../../05-hardware-io/io-timing.md`](../../05-hardware-io/io-timing.md) §2.9).

---

## 13. 40-pin vs 68-pin feature cutdown

**FACT** (Ford):

- HSO5–HSO9 only on 40-pin? Wait — note says “Only HSO5–HSO9 available on **40-pin** IC” on A5 — re-read carefully: “ONLY HSO5 – HSO9 AVAILABLE ON 40-PIN IC CHIP” may mean only those five HSOs exist on 40-pin (reduced), **or** OCR confusion. **VERIFY** against pin diagram K3 (68-pin shows HSO0–HSO9).
- A/D: only A7–A12 on 40-pin.
- External interrupt input not available on 40-pin.

**VERIFY** 40-pin exact HSO count from Architecture Manual.

---

## 14. PSW layout confirmation

**FACT** (Ford A6):

| Bit | Name |
|-----|------|
| 15 | I (interrupt enable) |
| 14–8 | fixed 1s |
| 7 | Z |
| 6 | N |
| 5 | V |
| 4 | VT |
| 3 | C |
| 2 | N+Z |
| 1 | C+Z |
| 0 | ST |

Reset PSW = **`0x7F00`** (I=0, bits 14–8 = 1, flags clear).

**VERIFY** sticky bit (ST) update rules on all shifts vs 8096 docs.

---

## 15. Alignment traps

**FACT** (community + MCS-96): word operands must be even-aligned; double-word 4-byte aligned for some ops.

**UNKNOWN**: Does 8061 hardware trap / ignore LSBs / wrap? Simulator notes (pocket guide ELD) mention “invalid odd address for jump or word operand” as temporary breakpoint error — suggests tooling checks; hardware behavior **UNKNOWN**.

---

## 16. Crystal frequencies in production EECs

**FACT** (Ford timing table): 5, 7.5, 10, 12, 15, 18 MHz rows.  
**Community**: 12–18 MHz common; later Motorola 15/18 MHz bus-edge sensitivity.

**VERIFY** per module part number for emulator default (often 15 MHz for A9L-era).

**Update 2026-11-21:** each public image's crystal is read from its own code (12, 15 or 18 MHz; A9L 15 MHz): [`../../05-hardware-io/boards/eec-iv/rom-demand.md`](../../05-hardware-io/boards/eec-iv/rom-demand.md) §1, [`../../05-hardware-io/io-timing.md`](../../05-hardware-io/io-timing.md) §1.3.

---

## 17. SAE 820900 full text

**OPEN** — Full PDF still not free / not local (2026-08-03). Abstract + DOI + Mobilus metadata recovered under `01-eec-iv-system/sources.md` S3. Cloud’s 8 design goals must not be cited as SAE 820900 until body comparison. Next: SAE purchase, university library (DOI `10.4271/820900`), or ILL; possible proceedings pp. 59–69 (unverified secondary).

---

## 18. Architecture Manual page extraction

**Partial (2026-08-03):** Full **Appendix A (MBus Operations)** extracted — modes, machine cycles, PAUSE/RESET, AC Tables A-5…A-9. See technical-notes §5.

Still useful from the same ~229 MB / 534-page scan:

- HSI/HSO detailed operation (chapter 5/6 diagrams already partially OCR’d elsewhere)
- Microcode / instruction execution flow
- Full DC electrical specs (Vih/Vil beyond MBus AC)
- Appendix E 8065 memory-expansion MBus sequences (TOC promises; body may be stub)

---

## Priority order for next research passes

1. ~~M-Bus timing chapter (Architecture Manual)~~ **Done (App. A)** — remaining: live J3 capture.
2. HSI/HSO depth + multi-edge rules. **Depth done** (io-timing §2.2-2.3); multi-edge spacing open.
3. Interrupt entry stack frame from real ROM vectors / strategy prologues.
4. A/D start/busy protocol from strategy code (e.g. GUFB). **Done** for seven strategies (io-timing §5.3).
5. Watchdog service patterns in ROMs. **Done** (io-timing §2.8, §8.1).
6. Acquire SAE 820900.
