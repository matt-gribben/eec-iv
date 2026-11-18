**LSO, BIDI, STO and HSO for the KOEO milestone (8061 / A9L): research report**

Labels: FACT = cited; INFERENCE = derived, with the basis given; UNKNOWN = not established. "SW" is the Ford 8061 Software Manual and "HWREF" is the Custom-ICs Hardware Reference; both are cited by PDF page and Ford page number.

## 0. Findings that block the milestone

Read these first.

1. **The emulator's ADC/SBB Z rule stops A9L from ever outputting a code.**
   - **What happens:** `src/cpu.rs` sets ADC/SBB Z = previous Z AND (result == 0). A9L's STO bit timer at 347d–3484 does `sb3w R50,Rda,R8c; sbbb R56,R54; jne 34a2; cmpw R50,4e3; jgtu …`. With the ANDed rule, Z is 1 only when the whole 24-bit difference is exactly 0, so the `jne` is almost always taken. Sto_time slips into the past and STO freezes. In the emulator it freezes on at 102 ms with `Sto_working=1`.
   - **Ford contradicts itself.** SW Table 3-4 (PDF 56) says: "For "Add with Carry"(ADC) and "Subtract with Borrow"(SBB) instructions, this flag is set to the "Zero-Condition" of the result ANDed with the previous Z-Flag." The SBBB, SBBW and ADCB instruction pages (PDF 170, 60) say Z = "One if result is zero; else zero."
   - **A9L needs the result-only rule at all three of its Z-dependent SBB sites.** Each is the same 24-bit time compare: 23db→23e1 in Send_HSO_Cmd, 2660→2666 in the HSO queue walk, and 3481→3484 in STO. Each tests the low word with `cmpw` after the `jne`. That code only does anything if Z reflects the SBBB result alone. HW_Check (827d–8398) contains no ADC or SBB.
   - **Under the ANDed rule** the HSO paths are degraded rather than stalled: events are queued or run late. The STO path stalls completely.
   - **Verdict:** INFERENCE (strong) that 8061 SBB Z depends on the result only. For ADC it is UNKNOWN; A9L has no ADC site where Z decides a branch. The 53a3 `adcb` is followed by `cmpb`.
   - **Verified by emulation:** forcing Z = (result == 0) after every ADC/SBB makes A9L emit full KOEO code trains (section 2.4). Caveat: my fix was a post-step poke in a scratch harness and covered only the direct and immediate forms.
2. **The `0x0B => 0` HSI-sample stub means "STI grounded" from power-up for A9L, so KOEO starts at 12.9 ms.** STI is never read through the FIFO (section 2.3). For a normal key-on, 0B bit 3 must be 1.
3. **HSO interrupts: the "bit 5 → 0x201A" assumption is half right.** Section 3 has the details: channel 0xF must raise 0x2010, the queue is 12 deep, and bit 0 of 0A must reflect a full queue.

## 1. Where LSO and BIDI live and how they behave (Ford)

**No custom IC is involved.** Both ports are 8061 on-chip SFRs. FACT, SW Table 5-1 (PDF 235): "0002 LSO Port (Non-Bidirectional)" and "0003 Bidirectional I/O Port", for read and for write.

**LSO, SFR 0x02.** FACT, SW §5-14, p.5-22 (PDF 254); HWREF §5-3.9.1, p.5-30 (PDF 86).
- **Read/write:** "When a bit is set to "1", the corresponding output is set high; when a bit is set to "0", the corresponding output is set low." The port "can be directly written and read". Reads return the latch: "the actual output state on the pins cannot be read".
- **RMW is allowed:** "the 8061 design permits logical and arithmetic operations directly on the port contents", for example `XRB =^0F,2`.
- **Reset:** "the content of the LSO port is cleared and all outputs are set low." Table 5-7 (PDF 267) agrees: "LSO Port Cleared — All outputs set low."
- **Package:** the 40-pin package has only LSO6 and LSO7. HWREF pin table (PDF 63): "LSO0-LSO5 N.A." for 40-pin.

**BIDI, SFR 0x03.** FACT, SW §5-13, pp.5-20/5-21 (PDF 252–253).
- **Pins:** there are two quasi-bidirectional I/Os, bits 0 and 1. "Bits 2 thru 7 in the port are not used."
- **Write:** "Setting bit 0 or 1 to "1" will set the corresponding output high." Writes take "up to twelve machine states" to reach the pin. "Data written to the port is statically latched and cannot be read."
- **Read:** "To use either I/O as an input, the I/O's bit … must be set to "1"." "If a "0" is written … only zeros would be read." "When the port is read, bits 2 thru 7 are read as "ones"."
- **RMW warning:** RMW instructions "should not be used when the bidirectional I/O port is specified as the destination".
- **Reset:** "both I/Os … are set to the output mode with the outputs set low." Table 5-7: "111111XX — Set to output mode. Outputs set low."

**8065 differs.** FACT, SW PDF 25: in I/O-expander mode, "both I/Os of the bidirectional i/0 port and three of the eight LSO port outputs are re-configured…". Everything above is for the 8061.

**Polarity, in three layers:**
- **Bit to pin:** 1 = pin high. FACT, as quoted above.
- **Bit to lamp:** LSO bit 5 = 1 means the MIL is lit / the STO pulse is on. INFERENCE from A9L:
  - Set_STO @77ac does `orb R46,20`.
  - The MIL logic Sub116 (83dd–842d) calls Set_STO when a fault is filtered in or when cranking/not running with Millim ≠ 0.
  - In the STI-released emulator run, LSO5 = 1 stays steady at key-on/engine-off.
  - In the code trains, the counted digits are the 500 ms "1" slots.
- **Wire level:** a lit lamp means the STO wire is pulled to ground. INFERENCE from Standard Motor 1998: "connect the [voltmeter's positive] lead to the battery positive … Connect the negative lead to the STO (Self Test Output) terminal … count … the meter's needle sweeps". I have read no Ford driver schematic, so whether there is an inverting driver between LSO5 and the pin is UNKNOWN.
- **Limp mode:** in LOS the hardware forces "Self test output ON". FACT, Cloud eectch98 (text p.~53, LOS section).

## 2. A9L listing and emulation

### 2.1 Every write to LSO and BIDI

The port writes happen in one place, the HSO1 1 ms tick (I_HSO_1, 0x201A → 25b9). The strategy keeps image registers and copies them out once per tick:

```
25f4: orb  R47,1        ; BIDI IO0 forced to 1 = input mode
25f7: ldw  R50,R46      ; R46 = LSO image (IO_Port_State), R47 = BIDI/OCP image
25fe: ldb  R2,R50       ; LSO_Port = R46          <-- the only full LSO write
2601: ldb  R3,R51       ; BIDI = R47 (bits 0-1 used)
2604: shrb R51,2
2607: stb  R51,[R0+92f] ; R47 bits 2-6 -> off-chip port 0x092F bits 0-4
```

The other LSO accesses only touch bit 6 or change nothing:
- `xorb R2,40` at 26fb and again at 2703, around `incb R5`. This produces a short pulse on LSO6, the CPU_OK/LOS one-shot retrigger. The listing header says "WD LOS watchdog … also used for ACC cutoff".
- `orb R2,0` at 272c, a no-op RMW in I_HSI_0.

**R46 bit map** (listing header, FACT as community labels): 0 SCVAC, 1 DOL, 2 EVR, 3 ISC, 4 SCVNT, 5 Sto_state (MIL/STO), 6 WOT_AC, 7 Pump.

**Writers of R46 bit 5:**

| Address | Instruction | What it does |
|---|---|---|
| 3521 | `orb R46,20` | Code pulse on |
| 3527 | `an2b R46,df` | Code pulse off (when R52 bit 0 = 0) |
| 77af | in Set_STO | STO on |
| 77b7 | in Reset_STO | STO off |
| 7aef | `ldw R46,2000` | Clears all LSO outputs. This turns STO **off** and Fan on, which contradicts the "STO on" comment at 7172/79e7 |
| 7b78 | `xrw R46,1a71` | Toggles bit 5 among others (output-state test) |

The bit 5 that goes on the pin is the value of R46 at 25fe. A 3521-then-3527 pair inside the same tick never reaches the pin.

**R47 bit map:**
- bit 0 = BIDI IO0, the input `Psps_lvl` (power-steering pressure switch).
- bit 1 = BIDI IO1, the CANP output.
- bits 2–6 → 0x092F bits 0–4: ShLight, Sbs1/AM1, Iac/AM2, Fan, Hi_fan.

### 2.2 STO code generator

The routine is 3440–352a, run from the 1 ms tick.
- **Code source:** the code bit pattern is in Vip_code (Rd4). Leading zeros are stripped at 34da.
- **Slot lengths** (FACT, listing 34e8–34ff):
  - slow = 0x32DCD ticks = 0.5 s;
  - fast (Rd6 bit 4, "High_speed") = 0x823 = 5 ms;
  - "hyper" (R2c bit 4) = 0x341 = 2 ms.
  - One tick is 2.4 µs at 15 MHz.
- **Bit edges:** a bit edge is armed with HSO command 0x2A when it is within 3 ms (`cmpw R50,4e3`, 3486). The HSO1 tick is suppressed while `Sto_holdoff` is set (25ba).

### 2.3 How STI is read

- **The raw sample is the only read.** At 3bf8–3bfe: `orb R2b,20; jnb B3,Rb,3c01; an2b R2b,df`. So Stiflg (R2b bit 5) = NOT HSI_Sample bit 3. FACT, code.
- **The FIFO is never used for STI.** No HSI_Mask write sets bit 3: the writes are 0x87, 0x85, |0x20, |0x40 at 2101–211c and 2592–25ad. New_sti (R4e bit 5) is defined in the header but nothing reads it. FACT, grep.
- **A second, debounced copy exists but has no reader.** 26bd–26ec builds the word Input_image (Rde):
  - low byte = HSI_Sample;
  - high byte = (`[0x0930]` << 2) | (SFR03 & 3).
  - Rdf bits: bit 0 = Psps_lvl (IO0), bit 2 = Ecadi (`[930]` bit 0), bit 4 = Fpm, the fuel pump monitor (`[930]` bit 2).
  - Nothing reads Rde bit 3.
- **Polarity: Stiflg = 1 means a self-test is requested (STI grounded).** INFERENCE from the code, not the comments, which contradict each other:
  - KOEO entry at 6ec0→6f0c→6f12 requires Cranking = 1 and Stiflg = 1.
  - With No_start set, Stiflg = 0 at 6e63/6e7a leads to "EEC reset", which ends the test.
  - Tsstil, "time since Stiflg = 1", is commented "STI input line low timer".
  - Therefore grounded STI ⇔ 0B bit 3 = 0, if the input conditioning does not invert. Whether it inverts is UNKNOWN.
- **Confirmed by emulation:**
  - With 0B bit 3 = 0 (the current stub), KOEO is entered at 12.9 ms.
  - Forcing Stiflg = 0 ("released"), KOEO is never entered and LSO5 = 1 steady from 12.8 ms (Set_STO).

### 2.4 Emulated KOEO code output

Conditions: non-sticky SBB Z, 0B = 0, A/D = 0x200 on all channels, `[0930]` = 0, no PIP. These are bit-5 changes of SFR 02, decoded:
- reset → 0;
- 102 ms – 7.36 s: fast-code burst in 5 ms slots;
- from 11.43 s: slow codes with 500 ms on / 500 ms off, 2.0 s between digits and 4.0 s between codes. The codes are **22, 23, 34, 67, 77, 81, 8x …**

This is emulated behaviour, not checked against hardware. The code list depends on the default inputs (A/D, `[0930]`, BIDI).

Only HSO command 0x2A executed in both runs. 0x0F is never queued in A9L KOEO.

### 2.5 Other external addresses in A9L

| Address | Access | Meaning |
|---|---|---|
| `[0x092F]` | write | R47 >> 2, see section 4 |
| `[0x0930]` | read | 5 inputs, see section 4 |
| `[0x0D00]` | word read | Console present if the high byte = 0x2A (2789, 84b7). FACT, HWREF Table 2-4 (PDF 34): "0D00–0D7F Console Present Register (^2A = Console Present)" |
| `[0x0C80]` | read | Calibration console status register |
| `[0xC11A]` | read/write | Console "Calibration Interrupt Due Time" |
| `[0xC000]` | write | Console "Hardport Address" (Table 2-4) |

## 3. HSO command format (8061)

FACT, SW §5-12, Fig 5-9, p.5-17 (PDF 249) and pp.5-18, 5-27, 5-28 (PDF 250, 259, 260).

**Registers:**
- 0x0D = command, byte, write-only.
- 0x0E/0x0F = time tag, word, write-only.
- Load order: "the time-tag word first should be written … and then the command data byte". The transfer to the stack happens after both are written.

**Command byte bits:**
- **Bits 0–3, channel:** "Output select codes 0 thru 9 specify which output channel (HSO0 thru HSO9)". "Output select codes ^A thru ^E are unassigned and have no effect on the outputs but will generate "Output Interrupt #1" (high priority) if written to the port." "Output select code ^F is used to generate "Output Interrupt #2"(low priority) in the absence of any output change."
- **Bit 4, S:** 1 = set output high, 0 = set it low.
- **Bit 5, I:** "specifies whether or not an output change-of-state will be accompanied with "Output Interrupt #1"." "Both interrupt #1 and #2 can be generated with the same HSO command (e.g., command = ^2F)."
- **Bits 6–7:** "not used, and if written, have no affect". A9L stores its own flags in them (e.g. commands 0x55 and 0xC5), so the model should mask them off.

**Vectors** (Table 5-6): Output Int #1 is 0x201A, priority 5, mask/pending bit 5. Output Int #2 is 0x2010, priority 0, bit 0. "HSO PORT OUTPUT INTERRUPT #2 … generated by the HSO port when high-speed output channel 15 is selected … used by the FORD Calibration Console for timing purposes."

**Stack:**
- "It takes twelve 24-bit words to fill the stack."
- I/O status bit 0 = "output holding buffer and output stack full".
- Interrupts in stack entries "cannot be cancelled".
- Commands should be written at least 2 timer counts ahead.
- Reset clears the holding buffer and pins. The stack is "Indeterminate" (Table 5-7).

**Verdict on the emulator's assumption** ("bit 5 → HSO1 / 0x201A"):
- **Bit 5 raises 0x201A:** confirmed. A9L's 0x2A is a channel-A software tick that lands on 0x201A.
- **Channel 0xF must raise 0x2010 with or without bit 5:** missing. A9L uses 0x0F at 2779, 27bc and 84d4.
- **Codes A–E without bit 5:** UNKNOWN. Fig 5-9 says bit 5 is required ("if coded in a command with bit 5 set"), while the text on 5-18 and 5-27 says it is not.
- **Stack depth:** 12 per Ford; the emulator uses 8.
- **Full flag:** the emulator never sets 0A bit 0 (HSO_OVF), although A9L tests it in many places.

**8065 is different.** On the 8065, bit 7 enables 32 separate HSO interrupts (SW PDF 320). None of the above applies to the 8065.

## 4. External memory-mapped I/O (HWREF)

**Address allocation.** FACT, HWREF Table 2-1 (PDF 27); Table 2-4 "Second generation memory map" (PDF 34, p.2-10); Table 2-6 (PDF 36, p.2-12). In Table 2-6, `nn` is 09 for mask option A, 12 for C and 0F for D.
- **Table 2-4 entries:** "0900–09FF Reserved for I/O and CART Expansion"; "^0930 — Hardware Calibration Select Port"; "^092F — Bidirectional Off-Chip I/O Port".
- **Table 2-6 entries:** nn40–nn7F = DUCE/HLOS/VFS; nn30–31 = ROM port (8762/8763 option #0); nn2F = Off-Chip Port on 81C61 RAM-I/O / 81C62 RAM/CART; nn20–29 = CART; nn1F = Execute Enable Register.

**0x092F, the off-chip port.** FACT, HWREF §14-4.11 (PDF 316).
- It has five quasi-bidirectional I/O lines.
- "Data written … cannot be read." To read a line, write 1 to it first. Unused bits read as 1.
- In standby, "all port I/O circuits are initialized to "1"".

**0x0930/0x0931, the EPROM ROM port.** FACT, HWREF §10-5 (PDF 277) and the pin table.
- Inputs RP0–RP4 appear on MB0–MB4.
- "Each Input Is TTL compatible and has an internal pull-up."
- A0 is ignored.
- Bits 5–7 are UNKNOWN.

**0x0940–0x097F is an I/O chip: the DUCE** inside the 81C65 RAM/CART/DUCE or 81C66 RAM/EBC/DUCE. FACT, HWREF Table 17-2 (PDF 406, p.17-8):
- **Register layout:** "All address locations contain word values unless indicated otherwise." "All DCO holding registers are at even addresses, and all DCO working registers are at odd addresses."
  - nn40–nn5F: per channel, Period Hold, Period Work, Width Hold, Width Work.
  - nn60 Spare Hold; nn61 HLOS Count (locked); nn62 HLOS First Key (= ^ED); nn63 VFS hold #1 (byte); nn64 HLOS ISC Period; nn66 ISC Width; nn68 HLOS Width.
  - nn6A HLOS/DUCE Control (byte, locked); nn6B DUCE Output Register (byte, read); nn6C Default Output (byte, locked).
  - nn6E Second Key (= ^CB); nn6F VFS hold #0; nn72/nn73 HLOS width copy/work.
- **Keys:** "HLOS keys are cleared on any data read or write of any address between ^0900 thru ^09FF" other than a key register. FACT, §17-3.7.1 (PDF 412).
- **Access spacing:** "Each software access of these locations must be spaced at least 20 DUCE states apart." DRAM reads are pipelined: the second read returns the first register's value (Fig 17-24).
- **Control register 0x96A:** bit 0 = DME (enable mode); bit 3 = HLOS Mode Status, read-only, "When the DUCE is in the HLOS mode, this bit is set"; bit 5 reads 0. FACT, Table 17-4 (PDF 416–417).

**CBAZA (ZA0.BIN) uses the DUCE exactly as documented.** Disassembly at 4ffb–500d and 571a–5782:
```
stb 0xED -> [0962]; stb 0xCB -> [096E]; stw 0x15B3 -> [0961]   ; keyed write of HLOS Count (DUCE CPU-OK timer), next to incb R5
ldb R50,[096A]; jnb B3,R50 …                                     ; test HLOS-mode status
stw [R54++] from 0x0940 x16                                      ; DCO0-7 period-hold / width-hold (period = table-1)
stb [0963]; keys; stw 0x0941 -> [096A]                           ; VFS hold, control = 0x41 (DME + VFS1 enable)
```
So the "odd word store" at 0x0961 writes the 16-bit HLOS Count register. INFERENCE: a word access to any DUCE address moves the whole register, with no A0 toggle. The current A0-toggle model also writes 0x15 into 0x0960 (Spare Hold), which is wrong. Byte-access semantics on word registers are UNKNOWN.

**0xC000, 0xE002 and 0x0D00.**
- **FACT, Tables 2-2/2-3/2-4:**
  - C000–C1FF = Calibration Console scratchpad RAM, with C000 "Hardport Address" and C001 "Softport Address".
  - E000–EFFF = "Engineering Console Utility Memory"; F000–FFFF = "Engineering Console Register Buffer".
  - 1000–1FFF = "Engineering Console Status Buffer".
- **CBAZA's 0xE002 probe** (d744–d768): read the word, complement it, write it, compare, restore. If the write took and `[1F1C]` = 0xF2, it calls 0x1F1C. Before that, if the high byte of `[0D00]` = 0x3B, it calls 0x1000. INFERENCE: these are development-console hooks.
- **Correct emulator behaviour:**
  - E002 stays non-writable ROM, so the probe fails.
  - 0x0D01 must not read 0x2A or 0x3B.
  - Writes to C000 are ignored.

## 5. Emulator model spec

**SFR 0x02, LSO**
- 8-bit read/write latch. Reset 0x00. RMW allowed.
- Bit 5 = STO/MIL for A9L. INFERENCE: 1 = lamp on / STO pulled low.
- **Observing STO:** log every change of bit 5 of the 02 latch with a timestamp. In A9L every such change comes from 25fe once per 1 ms tick, so no other instruction moves the pin. Mask out bit 6, which pulses every watchdog service.
- **Decoding:** count 1-slots. Slow slot = 500 ms; inter-digit gap 2 s; inter-code gap 4 s. A fast-code burst (5 ms slots) comes first.

**SFR 0x03, BIDI**
- The latch holds only bits 0–1. Reset = 0b00, outputs low. The emulator currently uses 0xFF; change it.
- Read = `0xFC | (latch & ext & 0x03)`. External drive can only pull a line low, and only when its latch bit is 1.
- Optional: a 12-state settling delay.
- Harness inputs: IO0 = A9L power-steering pressure switch.

**0x092F, off-chip port (81C61/81C62 modules)**
- 5-bit latch. Write-only, so data written cannot be read back.
- Read = `0xE0 | (latch & ext & 0x1F)`. Reset/standby latch = 0x1F.
- A9L uses it as output only: ShLight, AM1, AM2, Fan, HiFan.

**0x0930/0x0931, ROM port**
- Read-only, A0 ignored.
- Bits 0–4 = harness inputs, defaulting to 1 (pull-ups). Bits 5–7: UNKNOWN; suggest returning 1 and labelling it.
- Writes are ignored.
- A9L reads bit 0 = Ecadi and bit 2 = Fpm. The default changes which KOEO codes appear; my runs used 0.

**0x0940–0x097F, DUCE (only for strategies that touch it)**
- 64 × 16-bit registers, indexed by byte address. Word read/write = whole register, with no A0 toggle.
- Key latch: ED at 962 and CB at 96E unlock one write to a locked register. Any other 09xx access relocks.
- 0x96A reads with bit 3 = 0 (not in HLOS) and bit 5 = 0.
- Optional: one-deep read pipeline, and HLOS Count timeout.

**Console addresses**
- 0x0D00–0x0D7F reads 0x00 (or 0xFF); never 0x2A or 0x3B.
- Writes to 0xC000 and 0xE002 are ignored. Keep the whole 2000–FFFF window as ROM.

**HSO**
- Store `cmd & 0x3F`. Queue depth 12; set 0A bit 0 when full.
- On execution:
  - ch ≤ 9: set pin = bit 4; if bit 5, pend bit 5 (0x201A).
  - ch A–E: pend bit 5 if bit 5 is set. Whether bit 5 is needed is UNKNOWN; A9L always sets it.
  - ch F: pend bit 0 (0x2010), and bit 5 as well if bit 5 is set.

**HSI sample, SFR 0x0B**
- Must be a harness input. For A9L, bit 3 = STI with 1 = idle and 0 = self-test requested. INFERENCE; see 2.3.
- Default to 0x08 for a normal key-on (PIP, VSS and the other bits per the HSI work).

**CPU**
- ADC/SBB: Z = (result == 0). Note in the code that this contradicts Ford Table 3-4.

## 6. Still UNKNOWN

- Whether STI and the other HSI inputs are inverted between the vehicle connector and the 8061 pin.
- The LSO5 → STO driver circuit (no schematic read).
- ROM-port bits 5–7.
- DUCE byte access to word registers.
- Whether HSO codes A–E interrupt without bit 5.
- The ADC Z rule.
- What the true default levels of `[0930]` and BIDI IO0 are on a real A9L harness.

## Scratch files (all read-only; nothing under EEC-IV-Stuff was changed)

- Probe harness (path dependency on the emulator crate; it does the Z fix-up and STI override): `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/probe/src/main.rs`
- Run logs:
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/run_grounded.txt`
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/run_nonsticky.txt`
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/run_nonsticky_long.txt`
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/run_released.txt`
- Page renders:
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/p254-254.png` (LSO format)
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/sw-249.png` (HSO Fig 5-9)
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/sw-260.png` (Table 5-6)
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/hw-036.png` (HWREF Table 2-6)
  - `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/hw-406.png` (DUCE Table 17-2)
- Text extracts: `/private/tmp/claude-501/-Users-matthew-Development-Personal/99cdd05f-a3e6-4179-b671-7a7e95dde777/scratchpad/research-lso/*.txt`