# Interrupts, Vectors, and Exception Entry

**Primary sources:** Ford Pocket Guide A6, B8–B9, C10; eectch98 Table 13–14; Wikipedia Intel 8061 (secondary).

---

## 1. Global enable (FACT)

- PSW bit **15 (I)** enables recognition of maskable interrupts.
- `DI` (FA): I ← 0  
- `EI` (FB): I ← 1  
- Reset: I = 0 on both 8061 and 8065.

---

## 2. 8061 interrupt architecture (FACT)

### 2.1 Sources and vectors

Eight channels, fixed vectors in low program memory of the reset bank:

| Priority | Source | Vector address | Mask/Pending bit |
|----------|--------|----------------|------------------|
| 7 (highest) | High-Speed Input #0 | `0x201E` | bit 7 |
| 6 | High-Speed Input #1 | `0x201C` | bit 6 |
| 5 | HSO Port Output Interrupt #1 | `0x201A` | bit 5 |
| 4 | External Interrupt | `0x2018` | bit 4 |
| 3 | HSI Port Input Data Available | `0x2016` | bit 3 |
| 2 | A/D End-Of-Conversion | `0x2014` | bit 2 |
| 1 | Master I/O Timer Overflow | `0x2012` | bit 1 |
| 0 (lowest) | HSO Port Output Interrupt #2 | `0x2010` | bit 0 |

**FACT:** Vector table sits just above reset entry `0x2000`. Typical layout:

```
2000:  reset / init entry
...
2010:  word vector HSO#2
2012:  word vector Timer OVF
...
201E:  word vector HSI#0
```

### 2.2 Registers

| Addr | Name | Role |
|------|------|------|
| `0008` | Interrupt Mask | 1 = enabled |
| `0009` | Interrupt Pending | 1 = pending; software can clear |
| `000A` | I/O Status | b4 = in ISR (1) vs base (0); b5 = priority high/low |

### 2.3 Entry micro-sequence (FACT — Ford Software Manual Ch.5 / Architecture §5-3.11 / pocket C10)

**Hardware auto-push is PC only (16-bit word). PSW is never auto-pushed.**

Ford pocket C10 “Interrupt Service” line (verbatim operation column):

```
Vector Read; SP ← SP-2; Stack ← PC; PC ← Interrupt Routine Addr.
States: 21 (internal stack) / 23 (external stack)
```

Full 8061 hardware sequence (Architecture Hardware Reference §5-3.11.1 + Software Manual interrupt ops):

1. **Sample point:** With PSW.I=1 and pending∩mask ≠ 0, controller notifies IR at beginning of an instruction cycle; service occurs after that instruction completes (except non-interruptible ops — see §2.5).
2. **F7 inject:** Instruction register **ignores** the next opcode fetched from the MBus and substitutes internal microcode **`F7`** (INT). PC is **not** incremented during the substitute. Program-fetched `F7` = **NOP** (pocket C13 note 4).
3. **Stack frame (only this):** `SP ← SP-2; Stack ← PC` — **16-bit return address only**. No PSW, no bank tag, no I/O Status on the software-visible stack.
4. **I/O Status (internal, not stacked):**  
   - Internally save current **bit 4** (Interrupt Status: 0=base, 1=already in ISR).  
   - Set **bit 4 ← 1** (servicing interrupt).  
   - Internally save current **bit 5**, then set **bit 5** to priority of serviced IRQ (1=High, 0=Low).
5. **PSW.I:** Cleared upon interrupt vectoring (**FACT** — Architecture Table 5-3 / PSW description). Note: the F7 narrative paragraph for 8061 emphasizes PC push + I/O Status; the PSW bit table is explicit about I clear. **8065** F7 text states I clear explicitly (see §3.3).
6. **Vector fetch:** Read little-endian **16-bit** start address from the selected vector word in `0x2010`–`0x201E`; load into PC.
7. **Pending clear:** When vectoring completes, clear the corresponding bit in Interrupt Pending (`0009`).
8. **State cost:** **21/23** states (internal/external stack) — pocket C10.

### 2.4 Exit: RETI (F1) on 8061 (FACT — pocket C9/C10 + Software Manual p.3-122/3-123)

Pocket C9 operation (8061-only †):

```
PC ← Stack; SP ← SP+2
I/O Status b4 ← 0                 ; leave interrupt-service indication
I/O Status b5 ← previous state    ; restore priority indicator (internally saved on entry)
```

Software Manual formal op:

```
(PC) ← ([SP]); (SP) ← (SP)+2
I/O Status.b5 ← 0
I/O Status.b4 ← restore previous state
```

| Property | Value |
|----------|--------|
| Opcode | `F1` |
| States | **12** internal stack / **16** external (pocket C9; SW Manual agrees 12/16) |
| PSW.I | **Not written** by RETI |
| Pending test | **None** — next instruction at restored PC always runs before another IRQ is taken |
| vs RET (`F0`) | RET does **not** touch I/O Status b4/b5 |

**FACT:** 8061 RETI does **not** re-enable interrupts. Contrast with 8065 RETEI (below). Software Manual overview: *“the 8065 return from interrupt instruction re-enables interrupt service via PSW bit 15 … whereas, the 8061 instruction does not.”*

**CONFLICT (resolved for emulator):** Architecture Table 5-3 for 8061 mis-names RETI as “Return and Enable Interrupt” and claims it sets I. Prefer Software Manual operation formula + 8065 contrast + pocket C9 RETI row (I/O Status only). The enable name belongs to **RETEI** on 8065 (Architecture Table 6-7).

### 2.5 Software-required PUSHP/POPP frame (FACT)

**FACT (multiple places):** *“The microprocessor does not automatically save or restore the PSW during call, interrupt, or return operations.”* PUSHP/POPP exist for software to do so.

**FACT (Architecture §5-3.11.2):** PUSHP should be the **first** instruction of every interrupt routine; POPP restores flags; DI before POPP on 8061.

**Recommended epilogues (Software Manual POPP page):**

| Chip | Termination sequence |
|------|----------------------|
| **8061** | `DI` → `POPP` → `RETI` |
| **8065** | `POPP` → `RETEI` |

**8061 DI-before-POPP reason (FACT):** If I transitions 1→0 via POPP of a PSW with I=0 while I was 1 (e.g. after software `EI` for nesting), silicon may initialize or **fetch-and-ignore** the next opcode (often RETI) **without** incrementing PC — desyncs slave PCs on companion memories. `DI` then `POPP` is safe because DI clears I mid-POPP before the stack word is written into PSW.

**PUSHP/POPP timing (pocket C9/C10):**

| Op | Opcode | States (int/ext stack) |
|----|--------|-------------------------|
| PUSHP | F2 | 8 / 12 |
| POPP | F3 | 9 / 13 |

**Canonical 8061 ISR shape (FACT = Ford examples in Software Manual HSI / interrupt sections):**

```
ISR:
  PUSHP              ; F2 — save PSW (flags; I already cleared by vectoring)
  ... body ...
  DI                 ; FA — required before POPP on 8061
  POPP               ; F3
  RETI               ; F1 — restore PC + I/O Status only; I stays as POPP left it
```

**I-bit after 8061 ISR (INFERENCE + residual VERIFY):** After the recommended epilogue, if PUSHP sampled I=0 (post-vectoring), POPP restores I=0 and RETI does not set I → global enable remains off until some later `EI`. Nesting high-over-low is documented without requiring software EI in the low ISR (priority hardware). Emulators must implement RETI **without** auto-EI; production bins should be grepped for `EI` near ISR tails. See open-questions Q3 residual.

### 2.6 Non-interruptible / sample rules (FACT)

- Interrupts sampled between instructions (after complete instruction), not mid-op for ordinary ALU.
- **8061 DI latency:** Service not disabled until **after** the instruction following DI (or use DI-POPP special case).
- **8061 EI latency:** Service not enabled until **2nd** instruction after EI (not during EI, not during first follower).
- **8065** improves EI latency (service during first follower) and suppresses IRQs during POPP/PUSHP/RET/RETEI/ROMBANK/SIGND/ALT and ROMBANK+CALL sequences (full list §3.5).

---

## 3. 8065 interrupt architecture (FACT)

**Primary transcription:** Ford Hardware Reference **Table 6-20** (§6-5.15, p. 6-77) → full table in [`../02-processors/8065/tables.md`](../02-processors/8065/tables.md) §5b (transcribed 2026-08-03 from PDF page image).

### 3.1 Expansion

Up to **40 channels** (Ford Table 6-19/6-20):

- HSO interrupt pending/mask **words** at `0010`/`0012` (HSO codes `00`–`0F`, pri 0–15).  
- Additional pending/mask at `0014`/`0016` (HSO codes `10`–`1F`, pri 24–39: timed A/D start, alt-timer reset, counters, software IRQs).  
- I/O interrupt pending/mask at `0009`/`0008` for eight I/O-class sources (pri 16–23).  
- HSO codes `16`–`1F` are hardware-unassigned → software-available IRQs (vectors `n204C`–`n205E`).

### 3.2 Full 8065 vector map (Ford Table 6-20)

Formula: priority *p* (0 highest … 39 lowest) → little-endian word at **`n(0x2010 + 2·p)`**.

| Pri | Vector | Source |
|-----|--------|--------|
| 0 | `n2010` | HSO pin #0 (code `00`) |
| 1 | `n2012` | HSO pin #1 |
| 2 | `n2014` | HSO pin #2 |
| 3 | `n2016` | HSO pin #3 |
| 4 | `n2018` | HSO pin #4 |
| 5 | `n201A` | HSO pin #5 |
| 6 | `n201C` | HSO pin #6 |
| 7 | `n201E` | HSO pin #7 |
| 8 | `n2020` | HSO pin #8 |
| 9 | `n2022` | HSO pin #9 |
| 10 | `n2024` | HSO expansion pin #A |
| 11 | `n2026` | HSO expansion pin #B |
| 12 | `n2028` | HSO expansion pin #C |
| 13 | `n202A` | HSO expansion pin #D |
| 14 | `n202C` | HSO expansion pin #E |
| 15 | `n202E` | HSO expansion pin #F |
| 16 | `n2030` | HSI FIFO 50% full |
| 17 | `n2032` | External INT pin |
| 18 | `n2034` | HSI pin #0 |
| 19 | `n2036` | HSI data available |
| 20 | `n2038` | HSI pin #1 |
| 21 | `n203A` | Immediate A/D done |
| 22 | `n203C` | Timed A/D done |
| 23 | `n203E` | Alternate I/O timer overflow |
| 24 | `n2040` | HSO timed A/D **started** (code `10`) |
| 25 | `n2042` | HSO alt timer **reset** (code `11`) |
| 26 | `n2044` | HSO start/stop counter #1 |
| 27 | `n2046` | HSO start/stop counter #2 |
| 28 | `n2048` | HSO start/stop counter #3 |
| 29 | `n204A` | HSO start/stop counter #4 |
| 30–39 | `n204C`…`n205E` | HSO codes `16`–`1F` (**software-available**) |

**Priority:** Hardware-fixed 0 (highest, HSO#0) through 39 (lowest, HSO `1F` SWI). Single hardware priority level (vs 8061 two-level High/Low groups); software can structure multi-level via mask juggling.

**Note:** 8065 priority order is **not** the same as 8061 (8061 highest was HSI#0 @ `201E`; 8065 highest is HSO#0 @ `n2010`).

**FACT (Ford B9 / Architecture §6-5.13.4):** With memory expansion, **each ROM bank must contain a complete interrupt vector set**, plus at least a stub of each ISR.

### 3.3 Entry micro-sequence 8065 (FACT — Architecture §6-5.15.1)

Same F7 inject model as 8061, with differences:

1. Poll pending at beginning of each instruction cycle; service after cycle (except suppressed list).
2. F7: `SP ← SP-2; Stack ← PC` using **primary SP only** (`0020`/`0021`) — **never ASP**, even if foreground used ALT stack.
3. **Explicitly clear PSW.I (bit 15)** during F7.
4. Fetch 16-bit vector from `n2010`–`n205F` in the **current program memory bank** (implies per-bank vector tables).
5. Clear corresponding pending bit when vectoring completes.
6. **No 8061-style I/O Status b4/b5 priority restore** in the RETEI path (8065 single-level HW priority).

**Hardware stack frame remains 16-bit PC only** — bank is **not** stacked. Program bank lives in PSW.MB (bits 13–10); software must PUSHP to preserve it.

### 3.4 Exit: RETEI (F1) on 8065 (FACT — pocket C9 + Software Manual + Architecture §6-5.15.2)

```
PC ← ([SP]); SP ← SP+2
PSW.b15 ← 1                 ; re-enable interrupt service
```

| Property | Value |
|----------|--------|
| Opcode | `F1` (same encoding as 8061 RETI; **different semantics**) |
| States | 12 internal / 16 external |
| Meaning | Documented as **RET + EI** |
| Pending test | None — one instruction after RETEI always executes first |
| ALT | `FE F1` RETEIALT: pop PC via ASP, then I←1 |
| ROMBANK prefix | Allowed; selects bank for the return fetch path |

**IRQ suppression around exit (FACT):** No interrupt service during RETEI, its prefixes, **and the ensuing instruction**.

### 3.5 Interrupt-suppressed instructions (FACT — Software Manual + Architecture §6-5.15.1)

No service during / around:

| Instruction / sequence | Notes |
|------------------------|-------|
| POPP, PUSHP, RET, RETEI, ROMBANK | + instruction immediately following |
| DI, EI | During the op itself |
| SIGND / ALT | Prefix + modified instruction |
| ROMBANK + CALL/SCALL | + instruction after the CALL/SCALL |
| ROMBANK + unconditional branch | + ensuing instruction (allows PUSHP to save **old** MB) |
| Certain master-timer low-word reads/stores | Except LDSBW/LDZBW direct |

### 3.6 Banked CALL / ISR interaction (FACT — Architecture §6-5.13)

| Topic | Rule |
|-------|------|
| CALL/SCALL stack | `SP-=2; Stack←PC` only — **no bank bits on stack** |
| Program bank | PSW.MB bits 13–10; ROMBANK prefix can retarget branch/CALL |
| ROMBANK + unconditional branch | MB latch replaces PSW.MB **two instructions later** so the first follower can `PUSHP` the **previous** bank |
| POPP with expansion | Restores all PSW bits including MB **immediately**, but **bank-select output pins** update only after the **first branch** after POPP (normally RET/RETEI) |
| Per-bank ISR stub (recommended) | `PUSHP` ; `ROMBANK`+`JUMP`/`CALL` to body ; body ends with `POPP` ; stub ends `RETEI` |
| ALT on entry | Hardware always pushes PC on **primary SP**; ALT only via software stack ops |

### 3.7 Software interrupt

Pending bits for SWI sources allow strategy code to **pend** a software interrupt for deferred work — useful for breaking long foreground into prioritized pieces.

---

## 4. Stack frame conventions (FACT summary)

| Event | Auto stack traffic | Software must save |
|-------|--------------------|--------------------|
| Interrupt entry (8061/8065) | **PC only** (word) | PSW via PUSHP if flags/banks/I image needed |
| CALL / SCALL | **PC only** | Same if needed across call |
| RET | Pop PC | — |
| RETI (8061) | Pop PC; restore I/O Status b4/b5 | POPP before RETI if PUSHP used |
| RETEI (8065) | Pop PC; **set PSW.I** | POPP before RETEI if PUSHP used |

**8065 banked systems:** Stacked PC is **always 16-bit offset in the bank implied by PSW.MB at return time** (or after POPP restores MB, effective after next branch). SAD’s 20-bit addresses are an analysis convenience, not the hardware stack width.

**Canonical frames:**

```
; ---- 8061 ISR ----
  PUSHP
  ... work (optional EI for nesting; then DI before exit) ...
  DI
  POPP
  RETI

; ---- 8065 ISR ----
  PUSHP                 ; saves flags + MB + RB + I(=0)
  ... work ...
  POPP                  ; restores banks/flags; I typically 0 from entry image
  RETEI                 ; pops PC, forces I←1
```

**8065 ALT stack:** Hardware interrupt entry **always** uses primary SP. Software may switch work onto ASP via ALT-prefixed ops after entry.

---

## 5. Non-maskable / reset (FACT)

| Event | PC | Side effects |
|-------|-----|--------------|
| External reset | `0x2000` | SFR reset values (Ford A3/B3); 8065 ROM bank 8, RAM bank 0, PSW `6000`/`7F00` |
| Watchdog overflow | re-enter reset path | Timer restarted; documented state times 14 (watchdog) vs 12 (external) on C10 |
| INT opcode F7 as code | NOP | Not a user SWI |

Watchdog: must be written periodically at `0005` or CPU resets.

---

## 6. Interaction with HSI/HSO (emulator I/O)

Interrupts are the **primary** way strategies learn:

- Crank/cam edges (HSI FIFO data available / dedicated HSI#).  
- Injection/spark output completion (HSO CAM match).  
- A/D conversion done.  
- Time base (timer overflow).

Incorrect interrupt latency or priority in an emulator breaks closed-loop fuel/spark simulation even if ALU is perfect.

**Related:** [`../05-hardware-io/`](../05-hardware-io/) for HSI FIFO and HSO CAM programming.

---

## 7. Emulator checklist

- [ ] 8-source 8061 pending/mask/priority encoder  
- [ ] Vector fetch little-endian word  
- [ ] Push PC, clear I, set I/O status bits (8061)  
- [ ] RETI vs RETEI semantics  
- [ ] 8065 multi-register pending words  
- [ ] Per-bank vectors when expansion enabled  
- [ ] Watchdog → reset  
- [ ] Nested interrupt policy when software sets I inside ISR  
- [ ] State-time accounting for entry (~21–23) and RETI (12)
