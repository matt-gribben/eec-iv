# 8061 interrupt model and vectors

Primary source: Ford *EEC-IV Custom Integrated Circuits Pocket Reference Guide* (Jan 1991), pages A3, A6.  
Supporting: eectch98 Table 13; Wikipedia 8061.

---

## Overview

**FACT**: The 8061 has an **8-source vectored priority interrupt system**.

- Pending register: `0009` (byte R/W)
- Mask register: `0008` (byte R/W)
- Global enable: PSW bit 15 (`I`)
- I/O Status `000A` bit 4 = “servicing interrupt” vs base-level program; bit 5 = priority level High/Low

**FACT**: Two priority **groups** (High / Low). Within a group, fixed order 7 (highest) → 0 (lowest).

---

## Vector table

Located in program memory at **`0x2010`–`0x201E`** (8 vectors × 2 bytes).

| Priority bit | Source | Priority group | Vector address |
|--------------|--------|----------------|----------------|
| 7 (highest) | High-Speed Input **#0** (HSI0 pin event) | **High** | **`0x201E`** |
| 6 | High-Speed Input **#1** (HSI1) | **High** | **`0x201C`** |
| 5 | HSO Port Output Interrupt **#1** | **High** | **`0x201A`** |
| 4 | External Interrupt | **Low** | **`0x2018`** |
| 3 | HSI Port Input Data Available | **Low** | **`0x2016`** |
| 2 | A/D End-Of-Conversion | **Low** | **`0x2014`** |
| 1 | Master I/O Timer Overflow | **Low** | **`0x2012`** |
| 0 (lowest) | HSO Port Output Interrupt **#2** | **Low** | **`0x2010`** |

**FACT** (Ford A6 note): External interrupt **not available on 40-pin** package.

**FACT** (memory map H2): Strategy region documents `0x2010`–`0x201F` as interrupt vectors; also calibration pointers nearby (`0x200C`–`0x2022` area special addresses).

**INFERENCE for dumps**: Valid 8061 strategy bins always contain a vector table at `0x2010` even if some sources unused (community: empty banks still need vectors present for hardware).

---

## Pending / mask bit assignment

**FACT** (Ford A6 + eectch98 Table 14 — consistent):

| Bit | Interrupt |
|-----|-----------|
| 7 | HSI0 |
| 6 | HSI1 |
| 5 | HSO output interrupt #1 |
| 4 | External interrupt |
| 3 | HSI data available |
| 2 | A/D complete |
| 1 | I/O timer overflow |
| 0 | HSO interrupt #2 |

- Write `1` to pending = software force (Ford notes write not recommended for some ops)
- Mask `1` = enabled

---

## I/O Status register (`000A`) interrupt-related bits

| Bit | R/W | Meaning |
|-----|-----|---------|
| 0 | R | HSO port CAM or output hold buffer full |
| 1 | R | HSI FIFO potential overflow |
| 2 | R | HSI input data available |
| 3 | R | A/D end-of-conversion |
| 4 | R/W | Interrupt status: 1 = servicing interrupt, 0 = base-level program |
| 5 | R/W | Interrupt priority level: 1 = High, 0 = Low |
| 6–7 | R | Unused, read as ones |

**FACT**: Only bits 4 and 5 are writable; writing not recommended (Ford).

---

## Interrupt entry (emulator model) — FACT (2026-08-03 primary pass)

**Sources:** Ford pocket C10 “Interrupt Service”; *EEC-IV Software Manual*; Architecture Hardware Reference §5-3.11.1.

**Auto stack traffic: PC only (16-bit).** PSW is **never** auto-pushed.

Pocket C10 operation:

```
Vector Read; SP ← SP-2; Stack ← PC; PC ← Interrupt Routine Addr.
States: 21 (internal stack) / 23 (external stack)
```

Full sequence:

1. Finish current instruction (sample after complete op; I=1 and pending∩mask).
2. IR substitutes next MBus opcode with microcode **`F7`** (PC not incremented). Program-fetched F7 = **NOP** (pocket C13 note 4).
3. `SP ← SP-2; Stack ← PC` — **only** auto-push.
4. Internally save I/O Status **b4**; set **b4 ← 1** (in ISR). Internally save **b5**; set **b5** to serviced priority (High=1 / Low=0).
5. Clear **PSW.I** on vectoring (Architecture PSW Table 5-3).
6. Fetch 16-bit vector word from `0x2010`–`0x201E` → PC.
7. Clear corresponding Interrupt Pending bit when vectoring complete.

**FACT:** Global `I` (PSW.15) gates recognition. `DI` / `EI` clear/set `I`.  
**FACT:** Software should `PUSHP` as first ISR instruction if any body instruction affects PSW flags.

---

## Interrupt exit

### `RETI` — opcode `F1` (8061-specific; not in 8096)

**FACT** (pocket C9 + Software Manual):

```
PC ← ([SP]); SP ← SP+2
I/O Status b4 ← 0              ; leave interrupt service indication
I/O Status b5 ← previous state ; restore priority indicator (entry saved internally)
```

| Item | Value |
|------|--------|
| States | **12** internal / **16** external stack |
| PSW.I | **Not modified** by RETI |
| Pending recheck | **No** — one instruction at restored PC always runs first |
| vs RET | RET does not touch I/O Status b4/b5 |

**Recommended ISR epilogue (Software Manual POPP page):** `DI` → `POPP` → `RETI`.  
DI-before-POPP avoids a silicon anomaly if I would fall 1→0 during POPP while slave PCs are live.

### `RETEI` (8065 only)

Same opcode `F1`, but **sets PSW.I ← 1**. 8061 does **not** have this side effect. Do not implement 8065 RETEI semantics in pure 8061 mode.

### Alternate stack (8065)

`RETEIALT` (`FE F1`) — **not 8061**.

---

## Software interrupt / TRAP

**FACT**: Opcode `F7` is **internally generated** by the interrupt controller path (microcode substitute).  
**FACT** (pocket C13 note 4): If fetched as a program opcode, execute as **NOP**.

eectch98 maps software interrupt to vector region commentary — treat carefully for 8065 SWI sources.

---

## Comparison: 8096 vectors (do not use for 8061)

| 8096 source | 8096 vector base |
|-------------|------------------|
| Timer overflow | 2000H |
| A/D | 2002H |
| HSI data | 2004H |
| HSO | 2006H |
| HSI.0 | 2008H |
| Software timers | 200AH |
| Serial | 200CH |
| Extint | 200EH |
| Software TRAP | 2010H |

**FACT**: 8061 vector **bases and sources differ**. Emulators must not reuse 8096 vector tables.

---

## Reset vs interrupt

| Event | PC | Notes |
|-------|-----|-------|
| External /RESET | `0x2000` | 12 states (Ford C10) |
| Watchdog reset | `0x2000` | 14 states (pocket C10); HWREF 5-4.1 gives 5 states for the 8061: CONFLICT C22, [io-timing.md](../../05-hardware-io/io-timing.md#10-conflicts); timer-related SFR restart |
| Interrupt | vector | 21/23 states service entry |

Reset PSW = `0x7F00` (interrupts disabled).

---

## Emulator checklist

1. Eight pending/mask bits with Ford mapping.
2. Two-level priority arbitration before vector select.
3. Vector fetch little-endian word from `0x2010 + 2*source` (**VERIFY** byte order in real bins — MCS-96 is typically low byte at even address).
4. Implement `RETI` side effects on I/O Status, not just PC pop.
5. Do not implement 8065 expanded 40-channel HSO interrupt maps on pure 8061 mode.
6. Gate all sources on PSW.I and individual mask bits.
7. Model HSI data-available vs HSI0/HSI1 pin interrupts as **distinct** sources.
