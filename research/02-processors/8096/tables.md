# MCS-96 / 8096 tables (reference)

Sources: Intel AP-248 / 80C196KB User’s Guide / njohnson AP-248 digest; Tom Cloud EEC-IV notes for 8061 columns.  
**[MCS-96]** vs **[8061]** marked. Numbers not found publicly remain UNKNOWN.

---

## 1. Family members (commercial MCS-96 snapshot)

| Part class | ROM | A/D | Notes |
|------------|-----|-----|-------|
| 8095 / 8095BH | ROMless | Yes (8095/97) | Early; 48-pin variants |
| 8096 / 8096BH | ROMless | No A/D on 8096 | Generic “8096” in AP-248 |
| 8097 / 8097BH | ROMless | Yes | |
| 839x | Mask ROM | per suffix | |
| 879x | EPROM | per suffix | |
| 8098 | 8-bit bus version | | |
| 80C196KB family | various | enhanced | CHMOS; /2 state time |

---

## 2. Memory map comparison

### 2.1 Classic 8096 / 80C196-style **[MCS-96]**

| Address | Function |
|---------|----------|
| `0000–00FF` | Register file + SFRs |
| `0000–0001` | Zero register |
| `0018–0019` | Stack pointer (8096) |
| `001A–00FF` | General RAM (+ power-down top 16) |
| `1FFE–1FFF` | Port3 / Port4 external windows |
| `2000–2011` | Interrupt vectors (8 + software) |
| `2018` | Chip configuration byte (many parts) |
| `2080` | **Reset entry** |
| `2080–3FFF` | Optional internal ROM/EPROM |
| `4000–FFFF` | External memory |

### 2.2 8061 EEC sketch **[8061]** (Cloud)

| Address | Function |
|---------|----------|
| `0000–00FF` | On-chip registers / SFRs |
| `0000–0001` | Zero register |
| `0010–0011` | Stack pointer |
| `0012–00FF` | General register file |
| `0100+` | External RAM / KAM / console windows (module-dependent) |
| `2000` | **Reset PC** (bank #8 noted) |
| `2010–201F` | Interrupt vectors |
| `2000–FFFF` | Program / external (module map varies; strategy ROM in low 32–40K typical) |

---

## 3. SFR map — 8096 classic **[MCS-96]**

Read vs write differ for several addresses. Condensed from AP-248 / njohnson digest:

| Addr | READ | WRITE |
|------|------|-------|
| `00–01` | ZERO | ZERO (ignored) |
| `02–03` | AD_RESULT | AD_COMMAND / HSI_MODE (split) |
| `04–05` | HSI_TIME | HSO_TIME |
| `06` | HSI_STATUS | HSO_COMMAND |
| `07` | SBUF (Rx) | SBUF (Tx) |
| `08` | INT_MASK | INT_MASK |
| `09` | INT_PENDING | INT_PENDING |
| `0A–0B` | TIMER1 | WATCHDOG (0A write) / TIMER1 |
| `0C–0D` | TIMER2 | (reserved / T2 on some) |
| `0E` | PORT0 | BAUD_RATE |
| `0F` | PORT1 | PORT1 |
| `10` | PORT2 | PORT2 |
| `11` | SP_STAT | SP_CON |
| `15` | IOS0 | IOC0 |
| `16` | IOS1 | IOC1 |
| `17` | — | PWM_CONTROL |
| `18–19` | SP | SP |

80C196KB adds WSR windows (0/14/15), INT_MASK1, IOC2, etc. — **not classic 8096**.

### 3.1 8061 SFR sketch **[8061]** (Cloud Table 14)

| Addr | READ | WRITE |
|------|------|-------|
| `00–01` | ZERO | R/O |
| `02` | Low-speed I/O uni | |
| `03` | I/O bidirectional | |
| `04–05` | A/D LO/HI | A/D channel / watchdog |
| `06–07` | I/O timer | R/O |
| `08` | INT MASK | INT MASK |
| `09` | INT STATUS | |
| `0A` | IO STATUS | IO STATUS |
| `0B` | HSI sample | R/O |
| `0C` | HSI input mask | HSI input mask |
| `0D` | HSI data hold | HSO command hold |
| `0E–0F` | HSI time hold | HSO time hold |
| `10–11` | STACK POINTER | STACK POINTER |
| `12–FF` | Register file | Register file |

**INT_MASK bit meanings [8061]** (Cloud): bit7 HSI0 … bit0 HSO int2 — **not** the same as 8096 vector priority order.

---

## 4. Interrupt vectors

### 4.1 8096 **[MCS-96]**

| Priority | Source | Vector address |
|----------|--------|----------------|
| (trap) | Software TRAP | `2010H` |
| 7 high | External interrupt | `200EH` |
| 6 | Serial port | `200CH` |
| 5 | Software timers | `200AH` |
| 4 | HSI.0 | `2008H` |
| 3 | HSO | `2006H` |
| 2 | HSI data available | `2004H` |
| 1 | A/D complete | `2002H` |
| 0 low | Timer overflow | `2000H` |

### 4.2 8061 **[8061]** (Cloud Table 13)

| Priority | Source | Vector |
|----------|--------|--------|
| Highest | HSI #0 | `201EH` |
| High | HSI #1 | `201CH` |
| High | HSO output int #1 | `201AH` |
| Low | External interrupt | `2018H` |
| Low | HSI data available | `2016H` |
| Low | A/D end of conversion | `2014H` |
| Low | Master I/O timer overflow | `2012H` |
| Lowest | HSO output int #2 | `2010H` |

Reset PC = `2000H`.

---

## 5. PSW flags **[MCS-96]**

| Bit (status) | Flag | Meaning |
|--------------|------|---------|
| | Z | Result zero |
| | N | Negative / sign |
| | V | Overflow |
| | VT | Overflow trap (sticky) |
| | C | Carry / borrow / shift |
| | ST | Sticky shift bit |
| | I | Global interrupt enable |

8096 packs **INT_MASK** in PSW low byte (so PUSHF saves mask). 8061 has separate INT_MASK SFR — treat as **part-specific**.

---

## 6. Addressing mode encoding notes **[MCS-96] [TRANSFER]**

| Mode | Assembler form | Notes |
|------|----------------|-------|
| Register-direct | `ADD AX,BX` | Fastest |
| Immediate | `ADD AX,#1234H` | One imm max |
| Indirect | `LD AX,[BX]` | Addr in word reg |
| Indirect+ | `LD AX,[BX]+` | ++1 or ++2 |
| Short index | `LD AX,12[BX]` | 8-bit signed off |
| Long index | `LD AX,TABLE[BX]` | 16-bit off |
| Absolute (pseudo) | `LD AX,1234H[0]` | Uses zero reg |

Opcode length tables (80C196): 2-op ADD direct = 3 bytes / opcode `64`; 3-op ADD direct = 4 bytes / `44`; long-index forms up to 6–7 bytes.

---

## 7. Opcode map highlights

### 7.1 Difference opcodes (Cloud Table 9)

| OP | 8096 | 8061 | 8065 |
|----|------|------|------|
| `10` | — | — | ROMBANK |
| `E3` | BR | — | — |
| `F1` | — | RETI | RETEI |
| `F4` | — | — | BANK0 |
| `F5` | — | — | BANK1 |
| `F6` | — | — | BANK2 |
| `FD` | NOP | — | BANK3 |
| `FF` | RST | NOP | NOP |

### 7.2 Representative 8096 / shared encodings **[MCS-96]**

(From 80C196 length/opcode tables — classic set largely identical encoding)

| Mnemonic | Direct opc (example) | Notes |
|----------|----------------------|-------|
| SKIP | `00` | 2-byte skip |
| CLR | `01` | word clear |
| SJMP | `20–27` | 11-bit offset in opc |
| SCALL | `28–2F` | |
| JBC | `30–37` | bit clear jumps |
| JBS | `38–3F` | bit set jumps |
| AND 3op | `40–43` | mode in low bits |
| ADD 3op | `44–47` | |
| SUB 3op | `48–4B` | |
| MULU 3op | `4C–4F` | unsigned word |
| ADD 2op | `64–67` | |
| OR | `80–83` | |
| XOR | `84–87` | |
| CMP | `88–8B` | |
| DIVU | `8C–8F` | |
| LD | `A0–A3` | |
| ADDC | `A4–A7` | |
| ST | `C0/C2/C3` | |
| PUSH | `C8–CB` | |
| POP | `CC–CF` | |
| DJNZ | `E0` | |
| LJMP | `E7` | |
| LCALL | `EF` | |
| RET | `F0` | |
| PUSHF | `F2` | |
| POPF | `F3` | |
| CLRC | `F8` | |
| SETC | `F9` | |
| DI | `FA` | |
| EI | `FB` | |
| CLRVT | `FC` | |
| NOP | `FD` | 8096 |
| PREFIX | `FE` | signed mul/div |
| RST | `FF` | **8096 only** |

Full 8061 rename map: Cloud Tables 10–12; local copy notes in `../../10-sources/8061_opcodes.txt`.

---

## 8. Instruction state times (80C196KB proxy) **[MCS-96]**

**Caveat:** 80C196 is faster than classic 8096; use as **relative** cost model only for 8061.

Selected times (states; register-file operands; 16-bit bus, no waits):

| Instr | Direct | Imm | Ind (int/ext) | Long idx (int/ext) |
|-------|--------|-----|---------------|---------------------|
| ADD 2op | 4 | 5 | 6/8 | 7/9 |
| ADD 3op | 5 | 6 | 7/10 | 8/11 |
| MULU 2op | 14 | 15 | 16/19 | 18/21 |
| DIVU | 24 | 25 | 26/29 | 28/31 |
| LD | 4 | 5 | 5/8 | 7/10 |
| SJMP | 7 | | | |
| Cond jump not taken/taken | 4/8 | | | |
| JBC/JBS | 5/9 | | | |
| LCALL (int stack) | 11 | | | |
| RET (int stack) | 11 | | | |
| PUSHF | 6 | | | |
| NOP | 2 | | | |
| EI/DI | 2 | | | |

Classic 8096: Timer1 = every **8 states**; state = **3 OSC**.

---

## 9. HSI / HSO channel comparison

| Feature | 8096 **[MCS-96]** | 8061 **[8061]** |
|---------|-------------------|-----------------|
| HSI pins | 4 | 8 |
| HSI FIFO | 8 events (typical) | 11 × 24-bit (Cloud) |
| HSO pins | 6 (2 shared with HSI) | 10 dedicated |
| HSO CAM | 8 pending | 12 × 24-bit (Cloud) |
| Time base | Timer1 / Timer2 | Master I/O timer |
| Shared pins | HSI.2/3 ↔ HSO.4/5 | Separated |

---

## 10. Clock / performance snapshot

| CPU | OSC example | State | 16-bit ADD | 16×16 MUL |
|-----|-------------|-------|------------|-----------|
| 8096 | 12 MHz | 250 ns (/3) | ~1.0 µs | ~6.5 µs |
| 80C196KB | 12 MHz | 167 ns (/2) | faster | 14 states mulu class |
| 8061 (Cloud) | 15 MHz | /3 | 0.8 µs | 5.2 µs |

Exact 8061 per-opcode states: **UNKNOWN** (public).

---

## 11. 8096 pin summary (68-pin class) **[MCS-96]**

Categories only (full pin table: njohnson / Intel handbooks):

- Power: VCC, VSS×2, VPD, VREF, ANGND, VPP (EPROM)
- Clock: XTAL1, XTAL2, CLKOUT (=fOSC/3)
- Control: RESET, NMI, EA, READY, BUSWIDTH, INST, ALE/ADV, RD, WR, BHE
- Bus: AD0–AD15 (Ports 3/4)
- HSI.0–3, HSO.0–5
- Ports 0–2, PWM, serial TXD/RXD, EXTINT

**8061 pinout is not this map** — see Cloud Table 4 (HSO0–9, HSI0–7, MB0–7, DI/IT/ST, etc.).

---

## Related

- Narrative: [technical-notes.md](technical-notes.md)
- Delta: [8096-vs-8061-delta.md](8096-vs-8061-delta.md)
