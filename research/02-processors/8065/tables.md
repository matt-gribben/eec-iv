# 8065 tables

Tables synthesized for emulator/RE work. Prefer Ford manuals for contested cells. OCR from ScanSnap scans may garble individual digits — marked where uncertain.

---

## 1. Microprocessor feature comparison (Ford Table 1-2, condensed)

**Source:** EEC-IV Custom IC Architecture and Hardware Reference, Table 1-2 (OCR 2026-08-03).

| Feature | 8061 | 8063 | 8065 |
|---------|------|------|------|
| Package | 40-pin / 68-lead | 68-lead | 68-lead |
| Process | HMOS | HCMOS III | HCMOS III |
| Operating voltage | +5 V class | +5 V | +5 V |
| Basic operating modes | 1 | 2 | 2 |
| Max operating frequency (table) | ~15–18 MHz class | 18 MHz | **20 MHz** |
| On-board crystal oscillator | yes | yes | yes |
| General register file (bytes, table) | ~240 | 224 | **992** |
| Special function registers (count, table) | ~18 | 35 | **37** |
| Interrupts | 8 | 40 | **40** |
| Interrupt HW levels | 2 | 1 | 1 |
| Stack pointers | 1 | 2 | **2** |
| Dual-stack operations | no | yes | **yes** |
| Directly addressable memory | 64 KB | 64 KB | 64 KB |
| Mem expand (no external decoder) | — | 256 KB | **256 KB** |
| Mem expand (with 4→16 decoder) | — | 1 MB | **1 MB** |
| Instructions (table count) | ~93–99 class | 99 | 99 |
| Address modes | 6 | 6 | 6 |
| Watchdog | yes | yes | yes |
| Analog inputs | 13 (classic) | 16 | **16** |
| A/D conversion time (table, µs) | longer | 28.5 | **8.7** in Table 1-2; resolved as **174 states = 26.1 µs** @ 20 MHz (io-timing.md §5.1) |
| Sample/hold | — | yes | yes |
| Real-time started conversion | — | yes | yes |
| HSI inputs | 8 | 8 | 8 |
| HSI FIFO slots | 11 | 15 | **15** |
| HSO outputs non-expander | 10 | 10 | 10 |
| HSO outputs expander | — | 16 | **16** |
| HSO resolution (µs, table) | ~2.4 @ 15 MHz | 5.3 | **4.8** |
| HSO CAM / stack slots | 12 | 30 | **30** |
| Event counters | 0 | 4 | **4** |
| Bi-dir I/O non-expander | 2 | 2 | 2 |
| LSO non-expander | 8 | 8 | 8 |
| LSI via expander | — | 32 | 32 |
| LSO via expander | — | 32 | 32 |

---

## 2. Opcode deltas (8096 / 8061 / 8065)

**Sources:** Tom Cloud eectch98; Ford Software Manual.

| Op | 8096 | 8061 | 8065 | Notes |
|----|------|------|------|-------|
| `10` | — | — | **ROMBANK** | 2-byte: `10 nn` bank select prefix |
| `E3` | BR | — | — | not in 8061/5 |
| `F1` | — | **RETI** | **RETEI** | 8065 re-enables IRQs (PSW.15) |
| `F4` | — | — | **BANK0** | select on-chip RAM bank 0 |
| `F5` | — | — | **BANK1** | |
| `F6` | — | — | **BANK2** | |
| `F7` | TRAP | INT | INT | software trap |
| `FD` | NOP | — | **BANK3** | 8096 NOP slot reused |
| `FE` | signed prefix | SIGND | **SIGND / ALT** | context: mul/div vs stack |
| `FF` | RST | **NOP** | **NOP** | not system reset |

### Prefix / postfix machine formats (Ford Fig 3-4 summary)

| Form | Bytes | Effect |
|------|-------|--------|
| `FE` + mul/div | signed operation | 8065 asm uses `S` prefix spelling |
| `10 nn` + instr | ROMBANK | temporary bank for A-operand / branch rules |
| `10 nn` + `FE` + mul/div | dual prefix | ROMBANK before SIGND |
| `FE` + stack op | ALT | use ASP instead of SP |
| `10 nn` + `FE` + stack op | ROMBANK+ALT | bank + alternate stack |

### Stack instructions that accept ALT

`CALL`, `SCALL`, `RET`, `RETEI`, `PUSHW`/`PUSHP`, `POPW`/`POPP` (as listed in Software Manual §3-4).

---

## 3. 8065 on-chip memory map (register space)

**Source:** Ford §6-5.3 / pilot Table 2-5.

| Range | Size | Content |
|-------|------|---------|
| `0000`–`001F` | 32 B | SFRs / MMIO (expanded) |
| `0020`–`0021` | 2 B | Stack pointer (SP) |
| `0022`–`0023` | 2 B | Alternate stack pointer (ASP) |
| `0024`–`00FF` | 220 B | RAM bank #0 (general) |
| `0100`–`0101` | 2 B | Zero register (bank #1) |
| `0102`–`01FF` | 254 B | RAM bank #1 |
| `0200`–`0201` | 2 B | Zero register (bank #2) |
| `0202`–`02FF` | 254 B | RAM bank #2 |
| `0300`–`0301` | 2 B | Zero register (bank #3) |
| `0302`–`03FF` | 254 B | RAM bank #3 (often stack region) |

**Compare 8061:**

| Range | 8061 |
|-------|------|
| `0000`–`0001` | Zero |
| `0002`–`000F` | SFRs |
| `0010`–`0011` | SP |
| `0012`–`00FF` | Register file |

---

## 4. 8065 SFR address allocation (Table 6-5, qualitative)

**Source:** Ford Hardware Reference Table 6-5 (OCR labels; addresses partially lost in OCR — re-key from PDF images recommended).

Documented **register names** present on 8065 (order as printed, not guaranteed sequential):

- LSO port / bidirectional I/O / test mode status  
- A/D immediate result low/high  
- Master I/O timer low / middle / high  
- A/D timed result low/high  
- I/O interrupt mask / pending  
- **I/O Status / Memory Expansion register** (`0x000A` per prose)  
- HSI sample, transition mask, data holding, time holding  
- HSO interrupt pending #1 low/high  
- **Memory Bank Select Register**  
- HSO interrupt mask #1 low/high  
- HSO interrupt pending #2 / mask #2  
- Low-speed serial input bytes A–D (expander)  
- HSO state low/high  
- HSI edge/mode register  
- HSO used slot count / reset status  
- HSO time/count read low/high  
- HSO last slot used / slot select  
- SP low/high  
- ASP low/high  

**Known fixed addresses from prose (FACT):**

| Addr | Function |
|------|----------|
| `0004` | A/D immediate command / result low (byte rules) |
| `0005` | A/D immediate result high / related |
| `0007` | A/D timed command |
| `0008` | I/O interrupt mask (family) |
| `0009` | I/O interrupt pending (family) |
| `000A` | **I/O Status / Memory Expansion** (bit4 = mem expand enable) |
| `000F` | A/D timed result high (prose) |
| `0020`–`0023` | SP / ASP |

**TODO:** Complete absolute address column from clean Table 6-5 extract.

---

## 5. External / pilot second-generation map (per bank `n`)

**Source:** Ford Table 2-5 “EEC-IV Second Generation Memory Map (8065 Pilot)”.

| Range | Assignment |
|-------|------------|
| `n2060`–`nFFFF` | Program memory |
| `n2010`–`n205F` | Interrupt vectors |
| `n2000`–`n200F` | Program; **reset @ n2000** |
| `n1000`–`n1FFF` | Eng/cal console buffers |
| `n0400`–`n0FFF` | External RAM + RAM-I/O / CART / DUCE / EBC devices |
| on-chip `0000`–`03FF` | SFRs + RAM banks (same in each bank window) |

**Notes (Ford):**

1. Max address space **1 MB** = 16 × 64 KB banks; `n` ∈ `0`…`F`.
2. Default bank for banked operations: **bank 8**.
3. Peripheral decode depends on mask options (Table 2-6).
4. External RAM holes exist where on-chip I/O claims space.

### Classic 8061 interrupt vectors (for contrast)

| Priority | Source | Vector |
|----------|--------|--------|
| Highest | HSI #0 | `0x201E` |
| High | HSI #1 | `0x201C` |
| High | HSO int #1 | `0x201A` |
| Low | External | `0x2018` |
| Low | HSI data available | `0x2016` |
| Low | A/D EOC | `0x2014` |
| Low | Master I/O timer overflow | `0x2012` |
| Lowest | HSO int #2 | `0x2010` |

**8061 ≠ 8065:** On 8065 the **highest** priority is HSO pin #0 at `n2010` (opposite extreme of the 8061 ordering).

---

## 5a. Table 6-6 — 8065 RAM bank select logic truth table (FACT)

**Source:** Ford Hardware Reference §6-5.3, Table 6-6 (manual p. 6-18; PDF scan p. ~150).  
**Transcribed 2026-08-03** from rendered PDF page (OCR body empty; table body read from page image).

Legend: `0`/`1` = logic levels; shaded cells = **don't care**.

| Reference address | Reference type | PSW b9 | PSW b8 | Addr A9 | Addr A8 | Addr A0 | Stack instr. | Bank # selected |
|-------------------|----------------|--------|--------|---------|---------|---------|--------------|-----------------|
| **8-bit** (Note 1) | Byte direct; address pointers; shift-count addresses | 0 | 0 | — | — | — | — | **0** |
| | | 0 | 1 | — | — | — | — | **1** |
| | | 1 | 0 | — | — | — | — | **2** |
| | | 1 | 1 | — | — | — | — | **3** |
| **8-bit** | Word direct references | 0 | — | — | — | 0 | — | **0** |
| | | 0 | — | — | — | 1 | — | **1** |
| | | 1 | — | — | — | 0 | — | **2** |
| | | 1 | — | — | — | 1 | — | **3** |
| **16-bit** (Note 2) | Indirect, indexed, and stack references | — | — | 0 | 0 | — | — | **0** |
| | | — | — | 0 | 1 | — | — | **1** |
| | | — | — | 1 | 0 | — | — | **2** |
| | | — | — | 1 | 1 | — | — | **3** |
| (Note 3) | Stack **pointer** references | — | — | — | — | — | ✓ | **0** |

**Notes (Ford Table 6-6):**

1. Any 8-bit register-direct address (`Ra`/`Rb`/`Rd`), shift-count address, or address-pointer field in any instruction format.
2. Any 16-bit address including the 16-bit stack pointers (after SP/ASP themselves have been read).
3. On stack instructions (`PUSHP`, `CALL`, …) the CPU **always** references **RAM bank #0** for SP (`0020`–`0021`) or ASP (`0022`–`0023`). The pointer value is then treated as a 16-bit address for the stack body (A9/A8 select bank as above).
4. A8/A9 apply only to 16-bit addresses; A0 applies only to 8-bit register-direct word/double-word references.

### Emulator algorithm (synthesized from Table 6-6 + §6-5.3.3–6 prose)

```
select_ram_bank(ref):
  if ref is SP/ASP access during stack insn:
    return bank 0                          # always
  if ref is 8-bit byte-direct / pointer / shift-count:
    return PSW[9:8]                        # BANKn sets these
  if ref is 8-bit word-direct:
    pair = PSW[9]                          # 0 → banks 0/1; 1 → banks 2/3
    odd  = ref.A0                          # LSB of register address field
    return pair*2 + odd                    # 0,1,2,3
  if ref is 16-bit (indirect/indexed/stack body):
    if addr[15:10] != 0: external memory
    else return addr[9:8]                  # on-chip bank from EA
```

**Word-direct pairing (FACT prose §6-5.3.4):** banks 0+1 form one pair, banks 2+3 the other. PSW bit 9 selects the pair; instruction address bit A0 selects even/odd bank inside the pair. After bank select, A1–A7 index the word inside the bank.

**BANKn opcodes → PSW[9:8] (FACT):**

| Opcode | Mnemonic | PSW b9 | PSW b8 | Bank |
|--------|----------|--------|--------|------|
| `F4` | BANK0 | 0 | 0 | 0 |
| `F5` | BANK1 | 0 | 1 | 1 |
| `F6` | BANK2 | 1 | 0 | 2 |
| `FD` | BANK3 | 1 | 1 | 3 |

Reset clears PSW b8–b9 → RAM bank **0**.

**Step D errata (community, not Ford table):** some early 8065 silicon allegedly failed odd-address **word direct** bank access (`A0=1` rows above). Emulator option: trap or ignore those rows.

---

## 5b. Table 6-20 — full 40-vector IRQ map (FACT)

**Source:** Ford Hardware Reference §6-5.15, Table 6-20 (manual p. 6-77; PDF scan p. ~209).  
**Transcribed 2026-08-03** from rendered PDF page image.

**Rule:** Priority *p* (0 = highest … 39 = lowest) maps to vector word at  
`n(0x2010 + 2·p)` … `n(0x2011 + 2·p)` (little-endian: LO at even address).  
`n` = current **program bank** nibble (PSW MB3–MB0). With memory expansion, **every** program bank must hold a complete copy of this table.

| Pri | Vector LO | Vector HI | Source | Pend/mask bit | Register pair |
|-----|-----------|-----------|--------|---------------|---------------|
| 0 (highest) | `n2010` | `n2011` | HSO code `00` — HSO pin #0 | 0 | HSO INT PEND/MASK #1 word |
| 1 | `n2012` | `n2013` | HSO `01` — pin #1 | 1 | `0010` pend LO / `0011` pend HI |
| 2 | `n2014` | `n2015` | HSO `02` — pin #2 | 2 | mask #1: `0012` LO / `0013` HI |
| 3 | `n2016` | `n2017` | HSO `03` — pin #3 | 3 | (word R/W only; ROMs bit-test byte `0010`, see the note under Interrupt-related SFR addresses) |
| 4 | `n2018` | `n2019` | HSO `04` — pin #4 | 4 | |
| 5 | `n201A` | `n201B` | HSO `05` — pin #5 | 5 | |
| 6 | `n201C` | `n201D` | HSO `06` — pin #6 | 6 | |
| 7 | `n201E` | `n201F` | HSO `07` — pin #7 | 7 | |
| 8 | `n2020` | `n2021` | HSO `08` — pin #8 | 0 (HI byte) | same pend/mask #1 |
| 9 | `n2022` | `n2023` | HSO `09` — pin #9 | 1 | |
| 10 | `n2024` | `n2025` | HSO `0A` — expansion pin #A | 2 | |
| 11 | `n2026` | `n2027` | HSO `0B` — expansion pin #B | 3 | |
| 12 | `n2028` | `n2029` | HSO `0C` — expansion pin #C | 4 | |
| 13 | `n202A` | `n202B` | HSO `0D` — expansion pin #D | 5 | |
| 14 | `n202C` | `n202D` | HSO `0E` — expansion pin #E | 6 | |
| 15 | `n202E` | `n202F` | HSO `0F` — expansion pin #F | 7 | |
| 16 | `n2030` | `n2031` | HSI port FIFO **50% full** | 0 | I/O INT PEND `0009` |
| 17 | `n2032` | `n2033` | External INT pin | 1 | I/O INT MASK `0008` |
| 18 | `n2034` | `n2035` | HSI pin #0 interrupt | 2 | (byte R/W only) |
| 19 | `n2036` | `n2037` | HSI port data available | 3 | |
| 20 | `n2038` | `n2039` | HSI pin #1 interrupt | 4 | |
| 21 | `n203A` | `n203B` | Immediate A/D conversion done | 5 | |
| 22 | `n203C` | `n203D` | Timed A/D conversion done | 6 | |
| 23 | `n203E` | `n203F` | Alternate I/O timer overflow | 7 | |
| 24 | `n2040` | `n2041` | HSO `10` — timed A/D conversion **started** | 0 | HSO INT PEND/MASK #2 |
| 25 | `n2042` | `n2043` | HSO `11` — alt I/O timer **reset** | 1 | pend: `0014` LO / `0015` HI |
| 26 | `n2044` | `n2045` | HSO `12` — start/stop counter #1 | 2 | mask: `0016` LO / `0017` HI |
| 27 | `n2046` | `n2047` | HSO `13` — start/stop counter #2 | 3 | (word R/W only) |
| 28 | `n2048` | `n2049` | HSO `14` — start/stop counter #3 | 4 | |
| 29 | `n204A` | `n204B` | HSO `15` — start/stop counter #4 | 5 | |
| 30 | `n204C` | `n204D` | HSO `16` — **software-available** | 6 | |
| 31 | `n204E` | `n204F` | HSO `17` — software-available | 7 | |
| 32 | `n2050` | `n2051` | HSO `18` — software-available | 0 (HI) | same pend/mask #2 |
| 33 | `n2052` | `n2053` | HSO `19` — software-available | 1 | |
| 34 | `n2054` | `n2055` | HSO `1A` — software-available | 2 | |
| 35 | `n2056` | `n2057` | HSO `1B` — software-available | 3 | |
| 36 | `n2058` | `n2059` | HSO `1C` — software-available | 4 | |
| 37 | `n205A` | `n205B` | HSO `1D` — software-available | 5 | |
| 38 | `n205C` | `n205D` | HSO `1E` — software-available | 6 | |
| 39 (lowest) | `n205E` | `n205F` | HSO `1F` — software-available | 7 | |

**FACT (Table 6-19 / §6-5.15):** 32 of 40 sources are HSO command codes `00`–`1F` (bit 7 of HSO command = interrupt enable). Codes `16`–`1F` are unassigned by hardware and are free for software-pended IRQs. The remaining 8 are classic I/O-class sources (including new FIFO-50% and dual A/D EOC).

**Hardware priority:** single level, fixed 0…39 (unlike 8061’s two-level high/low). Software can synthesize multi-level priority by mask juggling.

**Vectoring microcode (FACT §6-5.15.1):** substitute opcode `F7` on MBus; push PC on SP@`0020`; clear PSW.I (bit 15); fetch vector word from current program bank; clear corresponding pending bit.

**Per-bank requirement (FACT):** each program bank must contain the full vector set. Every bank of every public EEC-V image does ([v2-groundwork/README.md](./v2-groundwork/README.md) §a; CCAQA-c1, CDAN4-c1, CDAN6-c1, CQAB1-c1, RZASA-c1, NGIC9-c1, NGICA2Z-c1).

**Stub form in the EEC-V ROMs (FACT):** the stub is not `PUSHP` + `ROMBANK`/`JUMP` + `POPP`/`RETEI`. Every banked family uses a bare `rombank n; jump` stub (`10 0n E7 lo hi`, e.g. CDAN4 8:2073 `10 01 E7 77 5F`, NGIC9 0:2060 `10 08 E7 87 14`) in the banks that do not hold the handler. The handler's own bank vectors straight to it or through a plain `jump`/`sjmp`. In the two-bank families (CCAQA, CDAN4, CDAN6, CQAB1) the p17 stub is a gate, `jb B5,Rxx,+1; retei`, before the jump. PUSHP is the handler's first instruction, and POPP is in the handler (CDAN4-80, CDAN6-90, CCAQA-17, CQAB1-04, -05, -07, RZASA-10, -12, NGIC9-05, -06, -82, NGICA2Z-13, -15; [v2-groundwork/README.md](./v2-groundwork/README.md) §a, §g.3 #1). INFERENCE from the ROMBANK window rule in §5c: the PUSHP runs while PSW.MB still names the interrupted bank, so POPP + RETEI return there (CDAN4-16, NGIC9-09). Unused priorities point at a lone RETEI in the two-bank families. In RZASA and NGIC they go through the same stubs to `pushp; popp; retei` (RZASA 1:DF06 in CBR2, 1:DF96 in MPON; NGIC 8:34EC), which README "Two words" calls the default stub (RZASA-10, -11, NGIC9-c1).

### Interrupt-related SFR addresses (FACT Table 6-5 / 6-20)

| Addr | Access | Function |
|------|--------|----------|
| `0008` | byte | I/O interrupt **mask** |
| `0009` | byte | I/O interrupt **pending** |
| `000A` | byte R; bit4 W | I/O Status / **Memory Expansion Enable** |
| `0010`–`0011` | **word** only (Table 6-20); ROMs bit-test byte `0010` (note below) | HSO interrupt pending #1 (codes `00`–`0F`) |
| `0011` | **byte** | **Memory Bank Select Register** (`ROM_BANK_CTL`) — **aliased** with pend #1 high when word-accessed |
| `0012`–`0013` | word only | HSO interrupt mask #1 |
| `0014`–`0015` | word only | HSO interrupt pending #2 (codes `10`–`1F`) |
| `0016`–`0017` | word only | HSO interrupt mask #2 |

**Byte reads of `0010` in the ROMs:** CDAN4, CDAN6, CQAB1 and RZASA bit-test HSO pending #1 by byte in reachable ISR code: `jb Bn,R10` (FACT: CDAN4 and CDAN6 1:7F83 `3F 10 05`, CQAB1 1:7FD1 `3F 10 05`, RZASA 0:5EF1 `3F 10 05`). The code only works if such a read returns the real low byte of pending #1 (INFERENCE: if it returned 0xFF, the 8061 rule for a byte read of a word-only location, the per-channel calls behind these tests would never run). What the 8065 returns for a byte read of `0010` is UNKNOWN (silicon). Claims CDAN4-53, -79, CDAN6-85, -86, CQAB1-63, RZASA-30; [v2-groundwork/README.md](./v2-groundwork/README.md) §f H9, §h.1 #3, §g.3 #2.

**CONFLICT / dual-map note:** Table 6-5 places **Memory Bank Select** at `0011` (byte) while Table 6-20 places HSO pend #1 high byte at `0011` (word access only). Emulator must dispatch by access width: word@`0010` → pend #1; byte@`0011` → bank-select nibble pair (data LO / stack HI per Fig 6-27). A byte read @`0010` must return the low byte of pend #1 for the ROMs above to work (INFERENCE; silicon UNKNOWN).

---

## 5c. External bank selection summary (FACT §6-5.13)

| Bank select group | Storage | Controls BS0–BS3 for |
|-------------------|---------|----------------------|
| Program | PSW bits 13–10 (MB3–MB0) | Instruction fetch |
| Data | Memory Bank Select reg `0011` **LO nibble** | External “A” operand (indirect/indexed) |
| Stack | Memory Bank Select reg `0011` **HI nibble** | External stack body |
| Temporary | ROMBANK prefix latch (write-only via `10 nn`) | One following data insn; or branch bank switch |

- Memory expansion enable = **bit 4** of `000A`.  
- Reset: expand disabled; PSW = `6000` → program bank **8** (BS3 high, BS0–2 low).  
- No automatic bank rollover at `FFFF`.  
- ROMBANK second byte: bits 3–0 = bank select pattern (4-bank one-hot vs 16-bank binary via external decoder); bits 7–4 don't-care.  
- ROMBANK + taken **conditional** branch: latch → PSW program bank at end of branch.  
- ROMBANK + **unconditional** branch: latch → PSW program bank **one instruction after** the branch (window for `PUSHP` to save old bank).  
- +4 machine states, +2 bytes when ROMBANK used.

---

## 6. PSW bits of special interest (8065)

**Source:** Ford prose (OCR).

| Bit(s) | Function |
|--------|----------|
| 15 | Interrupt enable (set by EI / RETEI; cleared on vectoring / DI / reset) |
| 10–13 | **Program bank select** |
| 8–9 | **RAM bank select** (set by BANKn) |
| others | Classic flags (C, V, N, Z, ST, VT, …) — same family |

---

## 7. Companion memory / peripheral part numbers

| Part | Type |
|------|------|
| 8361 | 8K×8 MROM + 128×8 RAM |
| 8762 | 16K×8 EPROM |
| 8763 | 32K×8 EPROM |
| 87C66 | 56K×8 EPROM (+ bank select) |
| 87F66 | 56K×8 EEPROM (+ bank select) |
| 6303 | 128×8 SRAM |
| 81C61 | 2K×8 RAM + 5-bit I/O |
| 81C62 | 2K×8 RAM + I/O + CART |
| 81C65 | 2K×8 RAM + CART + **DUCE** |
| 81C66 | 2K×8 RAM + **EBC** + **DUCE** |
| FX-61 | MBus interface expander |

---

## 8. Clock / timing quick reference

| Parameter | Value | Source |
|-----------|-------|--------|
| State time | 3 × oscillator period | Family architecture |
| MBus rate | ~1/3 CPU clock (community) | BeagleBoard PRU thread |
| 8061 HSO res @ 15 MHz | 2.4 µs (12 states) | Classic literature |
| 8065 HSO res @ 20 MHz | 4.8 µs | Ford table |
| 8065 HSI res @ 20 MHz | 4.8 µs | Ford prose |
| ROMBANK overhead | +4 machine states, +2 bytes | Software Manual |
| Community EEC-V clock | 24 MHz | eectuning (CONFLICT C21) |
| EEC-V clock from the ROMs | 18 MHz (P3M, CCAQA FACT; CDAN4, CDAN6, CQAB1 INFERENCE). RZASA 15-20 MHz (INFERENCE from the DUCE oscillator range; open, README §d). NGIC9 and NGICA2Z: 15-20 MHz by the same DUCE argument, but two time constants both assume a 4 µs tick, i.e. 24 MHz (INFERENCE, strong: NGIC9 8:E926 / NGICA2Z 8:E932 `divw R40,7a12`, 8:52F9 `ml2w R24,431b`), above the 20 MHz maximum. Open (CONFLICT C21) | [io-timing.md](../../05-hardware-io/io-timing.md) §1.3.1; [v2-groundwork/README.md](./v2-groundwork/README.md) §d (NGICA2Z-66, -67) |
| Manual max (8065 table) | 20 MHz | Ford Table 1-2 |

---

## 9. Emulator default constants (suggested)

| Symbol | Suggested default | Notes |
|--------|-------------------|-------|
| `CPU_TYPE` | `8065` | |
| `XTAL_HZ` | 20_000_000 or 24_000_000 | configurable |
| `STATES_PER_OSC` | 3 | |
| `RESET_PC` | `0x2000` | |
| `RESET_BANK` | `8` | if multi-bank |
| `SP_ADDR` | `0x0020` | not 0x0010 |
| `ASP_ADDR` | `0x0022` | |
| `SFR_END` | `0x0023` | |
| `RAM_BANK_END` | `0x03FF` | |
| `IRQ_COUNT` | 40 | |
| `HSO_CAM_SLOTS` | 30 | |
| `HSI_FIFO_DEPTH` | 15 | |
| `MEM_EXPAND` | module-dependent | bit4 @ 0x000A |
