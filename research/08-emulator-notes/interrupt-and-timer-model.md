# Interrupt and Timer Model (Emulator Spec)

Companion to [technical-notes.md](technical-notes.md). Focus: **what must be simulated** for strategy code that depends on time and events.

---

## 1. Design intent (FACT)

Ford’s 8061 co-processors exist so the CPU is not polling bit-banged edges for every crank tooth or injector edge (S1, S6). The emulator must therefore provide:

1. A **free-running master I/O timer** (16-bit).
2. **HSI** capture into a FIFO with interrupts.
3. **HSO** scheduled output transitions from a CAM with interrupts.
4. A **priority interrupt controller** with mask/pending and vector fetch.
5. Correct **RETI/RETEI** return path.

Without these, genuine ROMs will either hang in init, fail self-test, or never schedule fuel/spark.

---

## 2. Master I/O timer

### FACT (Architecture §5-3.6 — primary; Cloud consistent)

- 16-bit timer, readable at `0x0006`–`0x0007` (R/O); **not writable**.
- Shared time base for HSI and HSO.
- Clocked once every **12 machine states** (= 36 / f_xtal).
- At 15 MHz: **2.4 µs**/tick; at 18 MHz: **2.0 µs**/tick.
- Overflow `FFFF→0000` sets pending bit → vector `0x2012`.
- Reset clears timer to 0; pause mode does **not** stop it.

### Emulator model (FACT-backed)

```
state_time_ns = 3 * 1e9 / f_xtal_hz   // 8061: ÷3
timer_period_states = 12              // Architecture: 12 states per tick
every timer_period_states:
    master_timer = (master_timer + 1) & 0xFFFF
    if wrap: set pending TIMER_OVF
    hso_service(master_timer)         // full 12-slot CAM scan this tick
```

### Side effects for CPU core

- Any instruction may take N states → accumulate state budget → advance timer by floor(budget / period).
- **Do not** only advance timer on HSI/HSO API calls; background code loops depend on overflow IRQs.

---

## 3. HSI (High-Speed Input)

> **Update 2026-11-18:** superseded for the 8061 by [`../05-hardware-io/hsi-sti-sto.md`](../05-hardware-io/hsi-sti-sto.md) §4.1, which is sourced from the Ford Software Manual and HWREF and is implemented in the emulator. Corrections to the text below: on the 8061, 0x0C is an **enable mask only** and both edges always capture (per-pin edge selection is an 8065 feature); HSI0/HSI1 interrupts come straight from pins 0/1 and ignore 0x0C; the read order is time (0x0E word) then data (0x0D byte), and the 0x0D read releases the next entry.

### FACT (S1, S9)

- 8 input channels.
- On enabled transition: push **(timer, pin-state snapshot)** into FIFO (11 deep × 24-bit).
- Programmable for rising/falling per pin (via HSI mask `0x0C` and related controls).
- Interrupts:
  - HSI0 / HSI1 (highest priorities) — exact pin binding **partially documented**.
  - “HSI data available” (vector `0x2016`).
- Overflow sets I/O status bit; can interrupt when FIFO almost full / first entry (wording in S1).

### Emulator API (recommended host interface)

```
emu_hsi_edge(channel: 0..7, level: 0|1, at_timer: optional)
```

If `at_timer` omitted, use current master timer.

**FIFO pop path:** CPU reads HSI holding registers (`0x0B`, `0x0D`, `0x0E`–`0x0F` per S1 map) — exact multi-read sequence **must match silicon**. FACT (HWREF 5-3.7.4, PDF 81; SM 5-14): read the time word 0x0E first, then the data byte 0x0D; the data read pops the entry, and nothing moves into the holding registers until both are read. See [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.3.

### Plant coupling

- **PIP** (Profile Ignition Pickup) is the dominant HSI consumer for RPM and spark reference (S1 software sections).
- For TFI: ~50% duty square wave; SEFI signature PIP uses short tooth for cylinder #1 (S1).
- Emulator should inject PIP edges at scripted RPM profiles for golden tests.

### Stub level

| Level | Behavior |
|-------|----------|
| L0 | FIFO always empty; no IRQs — only pure ALU tests |
| L1 | Software poke injects events; data-available IRQ |
| L2 | Continuous PIP generator + mask logic + overflow |
| L3 | All 8 channels + dual-edge + exact FIFO interrupt modes |

**Target for dump bring-up:** L2.

---

## 4. HSO (High-Speed Output)

### FACT (Architecture §5-3.8 — primary; Cloud; pocket A5)

- 10 output channels (HSO0–9).
- **Hold buffer** (cmd `@0x0D`, time `@0x0E`/`0x0F`) + **12 × 24-bit CAM stack**.
- Write order: **time word then command byte**. Both required to start hold→CAM transfer.
- Carousel: **one CAM word per machine state**; full scan **12 states** = one master timer tick → HSO resolution = timer tick.
- On match: free slot; collect pin updates; **apply all pin changes after full 12-slot scan** for that tick.
- Command byte: `ch = cmd&0xF`, `S = (cmd>>4)&1`, `T = (cmd>>5)&1`; bits 7–6 discarded.
  - `ch 0–9`: set pin ch to S; if T, raise HSO Int #1.
  - `ch A–E`: no pin; Int #1 path (see processor notes for T=0 nuance).
  - `ch F`: HSO Int #2 only; T can also raise Int #1 (`0x3F` example).
- **No** 8096-style A/D-start / Timer2-reset command codes on 8061.
- I/O Status bit 0: 1 if hold full **or** CAM full (post design-level E). Write while full **overwrites hold**.
- Pending **IRQ cannot be cancelled**; pending **pin** level can be cancelled by opposite-S command.
- Time-tag programming: schedule **one tick early** of desired edge; ≥2 ticks lead time from hold load.
- Reset: CAM+hold clear; pins low. Pause: HSO continues.

Detail tables: [`../02-processors/8061/tables.md`](../02-processors/8061/tables.md) §7.

### Emulator model (FACT-backed)

```
struct HsoEntry { u16 time; u8 cmd; bool valid; }
HsoEntry hold; bool hold_valid;
HsoEntry cam[12];

// status bit0 = hold_valid || (count(cam.valid)==12)   // post-level-E

on write HSO_TIME(w):
    hold.time = w   // does not commit alone
on write HSO_CMD(b):
    if hold_valid && cam_full: overwrite hold only
    hold.cmd = b & 0x3F   // b7-6 not stored
    hold_valid = true
    // async: move hold into first free cam[] when available; clear hold_valid

on each master timer tick:   // or 12× per-state steps
    pending_pins[10] = unchanged
    for i in 0..11:
        if cam[i].valid && cam[i].time == master_timer:
            decode cam[i].cmd → pin level and/or irq1/irq2
            cam[i].valid = false
    apply all pending_pins atomically
    set interrupt pending bits for irq1/irq2
```

### Plant coupling

- Injector PW = two edges (ON then OFF); SPOUT/SAW = timed edges (Architecture + community RE).
- Host should log `(timer, channel, level, irq_flags)` as **golden event stream**.

### Stub level

| Level | Behavior |
|-------|----------|
| L0 | Accept writes; no output |
| L1 | CAM match; log events; IRQs; bit 0 full |
| L2 | Drive virtual pin state; time-then-cmd; overwrite policy |
| L3 | Per-state carousel + 1-tick latency + lead-time rules |

**Target for dump bring-up:** L1–L2.

---

## 5. Interrupt controller

### FACT (S1)

- 8 sources (8061).
- Pending register bits set on events.
- Mask register `0x08` enables recognition.
- Two-level priority hierarchy + sequential priority within levels (S1).
- Vector table at `0x2010`–`0x201F` (see [tables.md](tables.md)).
- EI / DI instructions; flags in PSW (push/pop via PUSHP/POPP).

### Emulator service sequence (FACT — Ford Software Manual / Architecture / pocket C10)

When interrupts enabled (PSW.I=1) and pending∩mask ≠ 0, **after** current instruction completes (unless suppressed):

1. Select highest-priority source (8061: High group preempts Low; within group fixed order).
2. Substitute next opcode fetch with microcode **F7** (do not increment PC for the ignored fetch).
3. **Push PC only:** `SP -= 2; mem16[SP] = PC`. **Do not push PSW.**
4. 8061: internally save I/O Status b4/b5; set b4=1; set b5=priority of this IRQ.
5. Clear **PSW.I**.
6. `PC = mem16[vector]` (little-endian); then **clear** that source’s pending bit.
7. Charge **21** states (on-chip stack) or **23** (external stack).

On **RETI** (8061, opcode `F1`):

1. `PC = mem16[SP]; SP += 2`.
2. Restore I/O Status b4 from entry save; b5 ← previous (pocket: b4←0 / b5←previous — implement from Architecture + pocket together).
3. **Do not** set PSW.I.
4. Charge 12/16 states; **do not** immediately re-sample pending (one user instruction first).

On **RETEI** (8065, opcode `F1`):

1. `PC = mem16[SP]; SP += 2` (primary SP unless ALT prefix).
2. **PSW.I ← 1**.
3. No 8061 I/O Status b4/b5 dance.
4. Suppress IRQ during RETEI + following instruction.

**Software frame (not hardware):** Real ISRs use `PUSHP` … `POPP` around the body. Emulator must execute those as normal instructions; do not invent auto-PUSHP.

### Nesting

**FACT (8061):** High-level IRQ can preempt Low-level ISR; same-level waits until current ISR completes and **one base-level instruction** runs.  
**FACT (8065):** Single HW priority level 0–39; software nesting via mask + EI during ISR (mask self before re-enable). Depth limited by stack RAM only.

---

## 6. A/D converter (interrupt source)

### FACT (S1)

- 13 channels, 10-bit SAR.
- Write channel to `0x04`; result in `0x04`/`0x05` (careful: `0x05` also watchdog on write).
- Completion → pending A/D IRQ (`0x2014`).

### Emulator model

- Fixed `conversion_states`: 176 states on the 8061, 174 on the 8065 (FACT, HWREF Table 5-4 / 6-8 note 6; [`../05-hardware-io/io-timing.md`](../05-hardware-io/io-timing.md) §2.6). The earlier provisional 88 was an MCS-96 figure.
- Host supplies `adc_values[13]` (TPS, ECT, ACT, MAF, etc.).
- On complete: set result registers + pending.

**Note:** Result high bits share address with watchdog write — implement read/write paths carefully (S1 map).

---

## 7. Watchdog

### FACT (S1)

- 16-bit counter incremented every state time.
- Overflow → system re-init (reset).
- User must periodically write to prevent overflow (register `0x05` write).

### Emulator

- Configurable enable.
- On overflow: assert reset sequence (PC=0x2000, clear peripherals to power-on defaults — **UNKNOWN** exact SFR reset values).

---

## 8. External interrupt

### FACT

- Pin EXTINT; vector `0x2018`.
- J3 exposes EXTINT for tools.

### Emulator

- Host API `emu_extint(edge)`.
- Often unused in pure ROM tests; implement for completeness.

---

## 9. Timing accuracy requirements by use case

| Use case | Timer | HSI | HSO | Instruction cycles |
|----------|-------|-----|-----|--------------------|
| Opcode unit tests | Off | Off | Off | Irrelevant |
| Boot to idle loop | Coarse | Optional | Optional | Soft |
| KOEO self-test | Medium | Medium | Medium | Soft–medium |
| Closed-loop fuel at idle | **Hard µs** | **Hard** | **Hard** | Medium |
| Transient spark accuracy | **Hard** | **Hard** | **Hard** | Hard |
| Hardware M-Bus co-sim | N/A | N/A | N/A | Bus-cycle hard |

**INFERENCE:** Prefer **timer-accurate event model** over full pipeline-accurate CPU as first milestone. Many strategies care that HSO fires at timer value T, not that a given ADD took exactly 4 states.

---

## 10. Test hooks for this subsystem

1. Force `master_timer` and single-step HSO CAM match.  
2. Inject N HSI edges; verify FIFO depth and overflow bit.  
3. Mask all IRQs; confirm pending sticks.  
4. Unmask; single IRQ; check vector fetch address.  
5. Nested HSI0 during HSO ISR — document actual behavior once known.  
6. Record golden sequence: PIP @ 1000 RPM → expected SPOUT phase (strategy-specific; needs cal).

See also [open-questions.md](open-questions.md) B3, B7, B8.
